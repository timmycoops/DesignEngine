//! What a schedule's check made of its setup, kept so the next view asks for it instead of making it again.
//!
//! A check works out the scheduled table's calculated columns, makes its tasks and links them, and reads the rates
//! against them; on a mine of 140,000 leaves that is over a second, and an edit to a unit's path changes none of it. So
//! the part that doesn't read the paths is kept ([`zd_sched::CheckBase`]) with the last paths checked on it, and beside
//! it which leaf each of the project's solids is.
//!
//! What's kept is used only where everything it was made from is the very object the project holds now: its tables, the
//! parameter tables, each object its formulas read, the solids. They're compared by identity and not by revision, as a
//! revision number comes round again after an undo. A setup whose formulas can't be worked out is never kept.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use zd_core::{Body, ColumnValues, Object, ObjectId, Project, Table};
use zd_sched::roads::{Ground, RoadString, road_names};
use zd_sched::{Check, CheckBase, Params, PathTables, Places, Plan, Prepared, RampBlocks, RampStart, ReleaseLogic, SetupTables, Stacks, StripGround, Task, TruckShare, release_logic, tasks_without};

use super::in_parallel;
use super::schedule_ramps::DugIn;
use super::schedule_results::ScheduleResultsView;
use super::schedule::{Given, columns_named, groups_in_plan, leaf_extents, params_for, plan_strings, structure_not_ready, work_out_setup, work_out_table};
use crate::table_calc::{ParameterLookup, ReadById};

/// How many setups are kept: two scenarios looked at in turn.
const KEPT: usize = 2;
/// How many ramps the blocks are kept of.
const KEPT_RAMPS: usize = 8;
/// How many tables' readiness is kept: a scenario's own and those its cases could use.
const TABLES_KEPT: usize = 8;
/// How many tables' solids, and how many grounds.
const LEAVES_KEPT: usize = 4;

/// The scheduled table, as an object and as it's read, and what its pits stack.
pub(crate) type KeptStacks = (Arc<Object>, Arc<Table>, Arc<Stacks>);

/// The tables a schedule reads, held.
#[derive(Clone)]
pub(crate) struct SetupParts {
    pub table: Arc<Table>,
    pub processes: Arc<Table>,
    pub rates: Arc<Table>,
    pub paths: Option<Arc<Table>>,
    pub sorts: Option<Arc<Table>>,
    pub equipment: Option<Arc<Table>>,
    pub calendars: Arc<Table>,
    pub downtime: Option<Arc<Table>>,
    pub dependencies: Option<Arc<Table>>,
    pub sets: Option<Arc<Table>>,
    pub names: Option<Arc<Table>>,
    pub groups: Option<Arc<Table>>,
    pub trucks: Option<Arc<Table>>,
    pub cycles: Option<Arc<Table>>,
    pub dumps: Option<Arc<Table>>,
    pub tips: Option<Arc<Table>>,
    pub releases: Option<Arc<Table>>,
    pub roads: Option<Arc<Table>>,
    pub speeds: Option<Arc<Table>>,
    pub truck_limit: bool,
    pub truck_share: TruckShare,
    /// What the blender reads (`BLEND_PARTS`) and what it costs (`COST_PARTS`), for a case to change (0137, CL4). A schedule reads none of them.
    pub blend: HashMap<&'static str, Arc<Table>>,
}

impl SetupParts {
    /// One of its tables by its part's name; none where it has none, or there's no such part.
    pub(crate) fn part(&self, part: &str) -> Option<&Arc<Table>> {
        match part {
            "table" => Some(&self.table),
            "processes" => Some(&self.processes),
            "rates" => Some(&self.rates),
            "calendars" => Some(&self.calendars),
            "paths" => self.paths.as_ref(),
            "sorts" => self.sorts.as_ref(),
            "equipment" => self.equipment.as_ref(),
            "downtime" => self.downtime.as_ref(),
            "dependencies" => self.dependencies.as_ref(),
            "sets" => self.sets.as_ref(),
            "names" => self.names.as_ref(),
            "groups" => self.groups.as_ref(),
            "trucks" => self.trucks.as_ref(),
            "cycles" => self.cycles.as_ref(),
            "dumps" => self.dumps.as_ref(),
            "tips" => self.tips.as_ref(),
            "releases" => self.releases.as_ref(),
            "roads" => self.roads.as_ref(),
            "speeds" => self.speeds.as_ref(),
            other => self.blend.get(other),
        }
    }

    /// Another table in a part's place.
    pub(crate) fn put(&mut self, part: &str, table: Table) {
        let table = Arc::new(table);
        match part {
            "processes" => self.processes = table,
            "rates" => self.rates = table,
            "calendars" => self.calendars = table,
            "paths" => self.paths = Some(table),
            "sorts" => self.sorts = Some(table),
            "equipment" => self.equipment = Some(table),
            "downtime" => self.downtime = Some(table),
            "dependencies" => self.dependencies = Some(table),
            "sets" => self.sets = Some(table),
            "names" => self.names = Some(table),
            "groups" => self.groups = Some(table),
            "trucks" => self.trucks = Some(table),
            "cycles" => self.cycles = Some(table),
            "tips" => self.tips = Some(table),
            "releases" => self.releases = Some(table),
            "roads" => self.roads = Some(table),
            "speeds" => self.speeds = Some(table),
            other => {
                let part = zd_core::BLEND_PARTS.into_iter().chain(zd_core::COST_PARTS).find(|p| *p == other).unwrap_or_else(|| unreachable!("no setup table {other}"));
                self.blend.insert(part, table);
            }
        }
    }

    /// A table held already in a part's place, the one scheduled too.
    pub(crate) fn put_held(&mut self, part: &str, table: Arc<Table>) {
        match part {
            "table" => self.table = table,
            "dumps" => self.dumps = Some(table),
            "calendars" => self.calendars = table,
            "downtime" => self.downtime = Some(table),
            "washability" => drop(self.blend.insert("washability", table)),
            other => unreachable!("no other table is used for {other}"),
        }
    }

    fn given<'a>(&'a self, places: Option<&'a Places>, params: &'a Params) -> Given<'a> {
        Given {
            table: &self.table,
            processes: &self.processes,
            rates: &self.rates,
            paths: self.paths.as_deref(),
            sorts: self.sorts.as_deref(),
            equipment: self.equipment.as_deref(),
            calendars: &self.calendars,
            downtime: self.downtime.as_deref(),
            dependencies: self.dependencies.as_deref(),
            sets: self.sets.as_deref(),
            names: self.names.as_deref(),
            groups: self.groups.as_deref(),
            places,
            params: Some(params),
            trucks: self.trucks.as_deref(),
            cycles: self.cycles.as_deref(),
            dumps: self.dumps.as_deref(),
            tips: self.tips.as_deref(),
            releases: self.releases.as_deref(),
            roads: self.roads.as_deref(),
            speeds: self.speeds.as_deref(),
            ground: None,
            strips: None,
            dump_strips: None,
            truck_limit: self.truck_limit,
            truck_share: self.truck_share,
        }
    }

    /// Whether a schedule reads the very same of both: what differs, if anything, only the blender does.
    pub(crate) fn dig_the_same(&self, o: &SetupParts) -> bool {
        self.same_but_paths(o) && same_table(&self.paths, &o.paths) && same_table(&self.sorts, &o.sorts)
    }

    /// Whether every table but the paths and their sorts is the very table of another setup.
    fn same_but_paths(&self, o: &SetupParts) -> bool {
        Arc::ptr_eq(&self.table, &o.table)
            && Arc::ptr_eq(&self.processes, &o.processes)
            && Arc::ptr_eq(&self.rates, &o.rates)
            && Arc::ptr_eq(&self.calendars, &o.calendars)
            && same_table(&self.equipment, &o.equipment)
            && same_table(&self.downtime, &o.downtime)
            && same_table(&self.dependencies, &o.dependencies)
            && same_table(&self.sets, &o.sets)
            && same_table(&self.names, &o.names)
            && same_table(&self.groups, &o.groups)
            && same_table(&self.trucks, &o.trucks)
            && same_table(&self.cycles, &o.cycles)
            && same_table(&self.dumps, &o.dumps)
            && same_table(&self.tips, &o.tips)
            && same_table(&self.releases, &o.releases)
            && same_table(&self.roads, &o.roads)
            && same_table(&self.speeds, &o.speeds)
            && self.truck_limit == o.truck_limit
            && self.truck_share == o.truck_share
    }
}

fn same_table_part(a: &SetupParts, b: &SetupParts, part: &str) -> bool {
    same_table(&a.part(part).cloned(), &b.part(part).cloned())
}

fn same_table(a: &Option<Arc<Table>>, b: &Option<Arc<Table>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// Whether two setups' roads, blocks and dumps are in the very same places.
fn same_ground<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// Whether two sets of parameter tables are the same tables under the same names.
fn same_params(a: &Params, b: &Params) -> bool {
    a.tables.len() == b.tables.len() && a.tables.iter().zip(&b.tables).all(|((n, t), (m, u))| n == m && Arc::ptr_eq(t, u))
}

/// An object as it was read. Held weakly, so what's kept holds no old geometry; while it's held, no other object can
/// have its address.
type Seen = Weak<Object>;

fn still(seen: &Seen, now: &Arc<Object>) -> bool {
    std::ptr::eq(seen.as_ptr(), Arc::as_ptr(now))
}

/// Everything formulas looked up, in the order asked, and what each was then (none where there was no such object).
type LookedUp = Vec<(Asked, Option<Seen>)>;

/// What a formula asked for: an object by its id, or a scenario's last run by the scenario's (decision 0152), so a first
/// run is noticed too.
#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Object(ObjectId),
    RunOf(ObjectId),
}

impl Asked {
    fn of(self, lookup: ParameterLookup<'_>) -> Option<Arc<Object>> {
        match self {
            Asked::Object(id) => lookup.held(id),
            Asked::RunOf(id) => lookup.run_of(id),
        }
    }
}

fn same_read(a: &LookedUp, b: &LookedUp) -> bool {
    let same = |x: &Option<Seen>, y: &Option<Seen>| match (x, y) {
        (Some(x), Some(y)) => x.ptr_eq(y),
        (None, None) => true,
        _ => false,
    };
    a.len() == b.len() && a.iter().zip(b).all(|((i, x), (j, y))| i == j && same(x, y))
}

/// The same things looked up again. Asked through the reader given, so a run that uses what was kept still records what
/// it read.
fn read_again(read: &LookedUp, lookup: ParameterLookup<'_>) -> LookedUp {
    read.iter().map(|&(asked, _)| (asked, asked.of(lookup).as_ref().map(Arc::downgrade))).collect()
}

/// The scenarios among what was read whose last runs were, once each, with each run as it was.
fn runs_among<'a>(read: impl Iterator<Item = &'a (Asked, Option<Seen>)>) -> Vec<(ObjectId, Option<u32>)> {
    let mut out: Vec<(ObjectId, Option<u32>)> = Vec::new();
    for (asked, seen) in read {
        if let Asked::RunOf(id) = asked
            && out.iter().all(|(o, _)| o != id)
        {
            out.push((*id, seen.as_ref().and_then(Weak::upgrade).map(|o| o.revision)));
        }
    }
    out
}

/// Reads for formulas, noting each object they ask for.
struct Noting<'a> {
    from: ParameterLookup<'a>,
    read: RefCell<LookedUp>,
}

impl<'a> Noting<'a> {
    fn new(from: ParameterLookup<'a>) -> Noting<'a> {
        Noting { from, read: RefCell::default() }
    }

    fn note(&self, asked: Asked) -> Option<Arc<Object>> {
        let found = asked.of(self.from);
        self.read.borrow_mut().push((asked, found.as_ref().map(Arc::downgrade)));
        found
    }
}

impl ReadById for Noting<'_> {
    fn held(&self, id: ObjectId) -> Option<Arc<Object>> {
        self.note(Asked::Object(id))
    }

    fn run_of(&self, scenario: ObjectId) -> Option<Arc<Object>> {
        self.note(Asked::RunOf(scenario))
    }

    fn last_name(&self, id: ObjectId) -> Option<String> {
        self.from.last_name(id)
    }

    fn project(&self) -> Option<&Project> {
        self.from.project()
    }
}

/// A setup checked: the check, and what a formula stopped on in the scheduled table.
pub(crate) struct Checked {
    pub check: Check,
    pub said: Vec<String>,
    /// The scenarios whose last runs its formulas read, each with the run as it stood: none where it hadn't been run.
    pub runs: Vec<(ObjectId, Option<u32>)>,
}

/// A setup checked as far as its tasks and units, read as what a run would use.
#[derive(Clone)]
pub(crate) struct ReadySetup(Arc<Checked>);

impl ReadySetup {
    /// What there is to show of it: none where the check couldn't get that far. It may still refuse a run, over a task no
    /// unit may do or its trucks, so what runs it asks `to_run`.
    pub fn of(checked: Arc<Checked>) -> Option<ReadySetup> {
        checked.check.prepared.is_some().then_some(ReadySetup(checked))
    }

    /// To run: refused, as `schedule.run` refuses it, for anything its check does.
    pub fn to_run(checked: Arc<Checked>) -> Result<ReadySetup, String> {
        // What a formula stopped on is often why.
        let stops = if checked.said.is_empty() { String::new() } else { format!(" ({})", checked.said.join("; ")) };
        let refusal = format!("{}{stops}", checked.check.refusal());
        let ready = checked.check.ready();
        ReadySetup::of(checked).filter(|_| ready).ok_or(refusal)
    }
}

impl Deref for ReadySetup {
    type Target = Prepared;

    fn deref(&self) -> &Prepared {
        self.0.check.prepared.as_ref().expect("made only of a check that has it")
    }
}

/// A plan's release logic with some rules left out to try, and the tasks it's of where the rules of places are linked
/// again without them (0134): none where they're the plan's own.
#[derive(Clone)]
pub(crate) struct Released {
    pub logic: Arc<ReleaseLogic>,
    linked: Option<Arc<Vec<Task>>>,
}

impl Released {
    /// The tasks its needed links are of.
    pub fn tasks<'a>(&'a self, plan: &'a Plan) -> &'a [Task] {
        self.linked.as_ref().map_or(&plan.tasks, |t| t.as_slice())
    }
}

/// Paths and their sorts and the check they gave.
struct PathsChecked {
    paths: Option<Arc<Table>>,
    sorts: Option<Arc<Table>>,
    /// The solids it took the blocks' places from, for a line that picks the nearest; none where no line does.
    placed: Option<Arc<Vec<SolidLeaf>>>,
    checked: Arc<Checked>,
}

/// A setup's base with everything it was made from.
pub(crate) struct Base {
    /// Its tables, the paths and sorts left out.
    parts: SetupParts,
    params: Arc<Params>,
    places: Option<Arc<Places>>,
    /// Where its roads, blocks and dumps are, for its cycle times to be worked out from (0139).
    ground: Option<Arc<Ground>>,
    strips: Option<Arc<StripGround>>,
    dump_strips: Option<Arc<StripGround>>,
    /// The scheduled table's calculated columns the setup names, and the formulas its rates and cycle times have a block.
    named: BTreeSet<String>,
    for_blocks: Vec<crate::setup_numbers::ForBlocks>,
    /// What the setup tables' formulas read, and the scheduled table's.
    setup_read: LookedUp,
    table_read: LookedUp,
    /// The scheduled table with those columns worked out, where it has any.
    worked: Option<Table>,
    said: Vec<String>,
    base: CheckBase,
    /// The paths last checked on it.
    checked: Mutex<Option<PathsChecked>>,
}

/// What of the project a check reads besides its tables, for one generation of it.
#[derive(Clone)]
struct Survey {
    generation: u64,
    params: Arc<Params>,
    /// Every solid, in the project's order: the same list for as long as the solids are the same.
    solids: Arc<Vec<Seen>>,
    /// Everything else, in the project's order: a few dozen objects on a mine of 280,000 solids.
    rest: Arc<Vec<Arc<Object>>>,
}

/// A solid of a table: the leaf it is, and the middle of its box in plan, at its top, and its floor.
#[derive(Clone)]
pub(crate) struct SolidLeaf {
    pub id: String,
    pub solid: ObjectId,
    pub leaf: usize,
    pub top: [f64; 3],
    pub floor: f64,
}

/// Each solid of a table, with its leaf and where it is.
fn solid_leaves_of(project: &Project, table_object: &Object, t: &Table, of: &[String], words: &[Vec<String>]) -> Vec<SolidLeaf> {
    super::schedule_setup::table_solids(project, table_object, t, of, words)
        .into_iter()
        .map(|(id, leaf)| {
            let (top, floor) = super::schedule_paths::middle(project, id);
            SolidLeaf { id: id.to_string(), solid: id, leaf, top, floor }
        })
        .collect()
}

/// Each row's word at each of the table's levels.
fn words_by_row(t: &Table) -> Vec<Vec<String>> {
    let by = t.level_words();
    (0..t.rows()).map(|r| by.iter().map(|l| l[r].clone()).collect()).collect()
}

/// Each row of a table's solids' top and floor, worked out there and then: [`SetupCache::heights`] with nothing kept, for a
/// table not on a schedule. None worked out where the table has no seams to put in order.
pub(crate) fn heights_of(project: &Project, table_object: &Object, t: &Table) -> Vec<Option<[f64; 2]>> {
    if !t.levels.iter().any(|l| zd_core::table_model::is_seam_level(&l.name)) {
        return Vec::new();
    }
    tops_and_floors(&solid_leaves_of(project, table_object, t, &t.level_names(), &words_by_row(t)), t.rows())
}

struct KeptLeaves {
    solids: Arc<Vec<Seen>>,
    table: Seen,
    levels: Vec<String>,
    leaves: Arc<Vec<SolidLeaf>>,
}

/// The middle in plan of each row's solids, together where it has several: at the highest top, or the lowest floor.
pub(super) fn middles(solids: &[SolidLeaf], rows: usize, top: bool) -> Vec<Option<[f64; 3]>> {
    let mut sums = vec![([0.0f64; 3], 0usize); rows];
    for s in solids {
        let (sum, n) = &mut sums[s.leaf];
        let z = match (top, *n) {
            (true, 0) => s.top[2],
            (false, 0) => s.floor,
            (true, _) => sum[2].max(s.top[2]),
            (false, _) => sum[2].min(s.floor),
        };
        (*sum, *n) = ([sum[0] + s.top[0], sum[1] + s.top[1], z], *n + 1);
    }
    sums.into_iter().map(|(s, n)| (n > 0).then(|| [s[0] / n as f64, s[1] / n as f64, s[2]])).collect()
}

/// The highest top and the lowest floor of each row's solids; none for a row with none.
pub(crate) fn tops_and_floors(solids: &[SolidLeaf], rows: usize) -> Vec<Option<[f64; 2]>> {
    let mut heights: Vec<Option<[f64; 2]>> = vec![None; rows];
    for s in solids {
        let h = &mut heights[s.leaf];
        *h = Some(h.map_or([s.top[2], s.floor], |h| [h[0].max(s.top[2]), h[1].min(s.floor)]));
    }
    heights
}

/// A table with every calculated column worked out, and what their formulas read.
struct KeptWorked {
    table: Arc<Table>,
    read: LookedUp,
    worked: Arc<Table>,
}

/// Where a scenario's roads, blocks and dumps are, and what of the project it was read from.
struct KeptGround {
    solids: Arc<Vec<Seen>>,
    /// The scheduled table and the dumps.
    tables: [Option<Seen>; 2],
    ground: Arc<Ground>,
}

/// Where a table's leaves are along their strips, and what of the project it was read from: the scheduled table and the
/// dumps, and whether it's the dumps'.
struct KeptStrips {
    solids: Arc<Vec<Seen>>,
    tables: [Option<Seen>; 2],
    of_dumps: bool,
    ground: Option<Arc<StripGround>>,
}

/// The tables that say which blocks a ramp's pits have.
const RAMP_PARTS: [&str; 5] = ["table", "processes", "dependencies", "sets", "names"];

/// The blocks a rolling ramp could go along, and what they were read from.
struct KeptRamp {
    generation: u64,
    tables: Vec<Option<Arc<Table>>>,
    groups: Option<Arc<Table>>,
    params: Params,
    row: usize,
    blocks: Result<Arc<RampBlocks>, String>,
}

struct KeptPlaces {
    solids: Arc<Vec<Seen>>,
    table: Seen,
    places: Arc<Places>,
}

#[derive(Default)]
struct Held {
    /// The last used first.
    bases: Vec<Arc<Base>>,
    survey: Option<Survey>,
    /// The solids of the tables last asked about: a scenario's own and its dumps, and those a case could use.
    leaves: Vec<Arc<KeptLeaves>>,
    grounds: Vec<Arc<KeptGround>>,
    strips: Vec<Arc<KeptStrips>>,
    /// The ramps last moved, the last asked about first.
    ramps: Vec<Arc<KeptRamp>>,
    places: Option<Arc<KeptPlaces>>,
    worked: Option<Arc<KeptWorked>>,
    /// Why tables can't be scheduled, the last asked about first.
    not_ready: Vec<(Arc<Table>, Vec<String>)>,
    /// The release logic last worked out with rules left out to try: of which plan, and which rules.
    released: Option<(Weak<Plan>, Vec<usize>, Released)>,
    /// When each leaf is dug, last worked out: of which plan, and by which steps or run.
    dug: Option<(Weak<Plan>, KeptDugIn, Arc<Vec<zd_sched::Dug>>)>,
    /// What a schedule's pits stack, last worked out: at which generation of the project, and for which schedule.
    stacks: Option<(u64, ObjectId, KeptStacks)>,
    /// How many bases have been made.
    made: usize,
    /// The solids last measured, as the survey had them.
    measured: Option<(Arc<Vec<Seen>>, Arc<Measured>)>,
}

/// What [`Held::dug`] was worked out by.
enum KeptDugIn {
    Steps(Vec<usize>),
    Run(Weak<ScheduleResultsView>),
}

impl KeptDugIn {
    fn is(&self, by: DugIn<'_>) -> bool {
        match (self, by) {
            (KeptDugIn::Steps(o), DugIn::Steps(off)) => o == off,
            (KeptDugIn::Run(r), DugIn::Run(run)) => std::ptr::eq(r.as_ptr(), Arc::as_ptr(run)),
            _ => false,
        }
    }
}

/// What each of a project's solids is, in its order: coal, waste or neither, and its volume of record.
pub struct Measured {
    pub material: Vec<Option<zd_core::Material>>,
    pub volume: Vec<f64>,
}

/// What checks of a project's schedules made, kept until what they read changes. A session holds one, shared with the
/// runs it starts; the views take it, and an empty one makes everything afresh.
#[derive(Default)]
pub struct SetupCache {
    held: Mutex<Held>,
}

/// Nothing is worked out under a lock, so one a panic left holds what it did before.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Where the solid of each row of a table is; none for a row with no solid.
type SolidPlaces = Vec<Option<[f64; 3]>>;

impl SetupCache {
    /// How many times a schedule's tasks have been made: an edit to a path adds none.
    pub fn made(&self) -> usize {
        lock(&self.held).made
    }

    /// The project's objects looked over once a generation: its solids, and what isn't one.
    fn survey(&self, project: &Project) -> Survey {
        let generation = project.generation();
        let last = lock(&self.held).survey.clone();
        if let Some(s) = last.as_ref().filter(|s| s.generation == generation) {
            return s.clone();
        }
        let then: &[Seen] = last.as_ref().map_or(&[], |s| &s.solids);
        let (mut rest, mut solids, mut same) = (Vec::new(), 0usize, true);
        for o in project.objects() {
            if matches!(o.body, Body::Solid(_)) {
                same &= then.get(solids).is_some_and(|s| still(s, o));
                solids += 1;
            } else {
                rest.push(o.clone());
            }
        }
        same &= solids == then.len();
        let params = params_for(rest.iter().map(|o| &**o));
        let next = Survey {
            generation,
            params: match &last {
                Some(s) if same_params(&s.params, &params) => s.params.clone(),
                _ => Arc::new(params),
            },
            solids: match &last {
                Some(s) if same => s.solids.clone(),
                _ => Arc::new(project.objects().filter(|o| matches!(o.body, Body::Solid(_))).map(Arc::downgrade).collect()),
            },
            rest: Arc::new(rest),
        };
        lock(&self.held).survey = Some(next.clone());
        next
    }

    /// Every object of the project that isn't a solid, in its order: its tables, schedules, parameters and strings.
    pub(crate) fn rest(&self, project: &Project) -> Arc<Vec<Arc<Object>>> {
        self.survey(project).rest
    }

    /// Where the leaves are in plan and the project's strings, for a Groups table that asks.
    fn places(&self, project: &Project, survey: &Survey, table_object: &Arc<Object>, table: &Table) -> Arc<Places> {
        let layer_of = |o: &Object| project.layer(o.layer).map(|l| l.name.clone()).unwrap_or_default();
        let strings = plan_strings(survey.rest.iter().map(|o| &**o), &layer_of);
        let last = lock(&self.held).places.clone();
        let extents = match last.as_ref().filter(|p| Arc::ptr_eq(&p.solids, &survey.solids) && still(&p.table, table_object)) {
            Some(p) if p.places.strings == strings => return p.places.clone(),
            Some(p) => p.places.extents.clone(),
            None => leaf_extents(project.objects().map(|o| &**o), table_object, table),
        };
        let places = Arc::new(Places { extents, strings });
        lock(&self.held).places = Some(Arc::new(KeptPlaces { solids: survey.solids.clone(), table: Arc::downgrade(table_object), places: places.clone() }));
        places
    }

    /// A setup checked as a run checks it: what was kept of it where that still holds, the rest made. Refused where a
    /// formula can't be worked out, naming the scheduled table as `{table}`.
    pub(crate) fn check(&self, project: &Project, table_object: &Arc<Object>, parts: &SetupParts, lookup: ParameterLookup<'_>) -> Result<Arc<Checked>, String> {
        let survey = self.survey(project);
        let places = parts.groups.as_deref().is_some_and(groups_in_plan).then(|| self.places(project, &survey, table_object, &parts.table));
        let given = parts.given(places.as_deref(), &survey.params);

        // The setup tables are small, so their calculated columns are worked out each time: a base hangs on what they read.
        let noting = Noting::new(lookup);
        let mut worked = work_out_setup(given, &noting)?;
        let setup_read = noting.read.into_inner();
        let ground = self.ground(project, table_object, parts, worked.roads.as_ref());
        let strips = self.strip_ground(project, table_object, parts, worked.dependencies.as_ref());
        let dump_strips = self.dump_strip_ground(project, table_object, parts, worked.releases.as_ref());
        let given = Given { ground: ground.as_ref(), strips: strips.as_ref(), dump_strips: dump_strips.as_ref(), ..given };
        let named = columns_named(given, &worked);

        let bases = lock(&self.held).bases.clone();
        let kept = bases.into_iter().find(|b| {
            b.parts.same_but_paths(parts)
                && b.named == named
                && b.for_blocks == worked.for_blocks
                && same_params(&b.params, &survey.params)
                && b.places == places
                && same_ground(&b.ground, &ground)
                && same_ground(&b.strips, &strips)
                && same_ground(&b.dump_strips, &dump_strips)
                && same_read(&b.setup_read, &setup_read)
                && same_read(&b.table_read, &read_again(&b.table_read, lookup))
        });
        let base = match kept {
            Some(b) => b,
            None => {
                let noting = Noting::new(lookup);
                let (table, said) = work_out_table(&parts.table, &named, &worked.for_blocks, &noting)?;
                worked.table = table;
                let base = CheckBase::new(worked.tables(given));
                lock(&self.held).made += 1;
                Arc::new(Base {
                    parts: SetupParts { paths: None, sorts: None, ..parts.clone() },
                    params: survey.params.clone(),
                    places: places.clone(),
                    ground: ground.clone(),
                    strips: strips.clone(),
                    dump_strips: dump_strips.clone(),
                    named,
                    for_blocks: worked.for_blocks.clone(),
                    setup_read,
                    table_read: noting.read.into_inner(),
                    worked: worked.table.take(),
                    said,
                    base,
                    checked: Mutex::default(),
                })
            }
        };
        {
            let mut held = lock(&self.held);
            held.bases.retain(|b| !Arc::ptr_eq(b, &base));
            held.bases.insert(0, base.clone());
            held.bases.truncate(KEPT);
        }

        // The solids aren't looked over under the lock: what was checked is taken out and put back.
        let last = lock(&base.checked).take();
        if let Some(last) = last.filter(|l| same_table(&l.paths, &parts.paths) && same_table(&l.sorts, &parts.sorts)) {
            let as_placed = match (&last.placed, last.checked.check.prepared.as_ref()) {
                (Some(then), Some(p)) => Arc::ptr_eq(then, &self.solid_leaves(project, table_object, &parts.table, &p.plan)),
                (Some(_), None) => false,
                (None, _) => true,
            };
            if as_placed {
                let checked = last.checked.clone();
                *lock(&base.checked) = Some(last);
                return Ok(checked);
            }
        }
        let placed = RefCell::new(None);
        let centres = |plan: &Plan| {
            let (at, leaves) = self.centres(project, table_object, &parts.table, plan);
            *placed.borrow_mut() = Some(leaves);
            at
        };
        let given = worked.tables(given);
        let check = base.base.check(base.worked.as_ref().unwrap_or(&parts.table), PathTables { paths: given.paths, sorts: given.sorts, centres: Some(&centres) });
        let checked = Arc::new(Checked { check, said: base.said.clone(), runs: runs_among(base.setup_read.iter().chain(&base.table_read)) });
        *lock(&base.checked) = Some(PathsChecked { paths: parts.paths.clone(), sorts: parts.sorts.clone(), placed: placed.into_inner(), checked: checked.clone() });
        Ok(checked)
    }

    /// The middle in plan of each row's solids, together where a leaf has several, and those solids.
    fn centres(&self, project: &Project, table_object: &Arc<Object>, table: &Table, plan: &Plan) -> (Vec<Option<[f64; 2]>>, Arc<Vec<SolidLeaf>>) {
        let leaves = self.solid_leaves(project, table_object, table, plan);
        let mut sums = vec![([0.0f64; 2], 0usize); table.rows()];
        for s in leaves.iter() {
            let (sum, n) = &mut sums[s.leaf];
            (sum[0], sum[1], *n) = (sum[0] + s.top[0], sum[1] + s.top[1], *n + 1);
        }
        (sums.into_iter().map(|(s, n)| (n > 0).then_some([s[0] / n as f64, s[1] / n as f64])).collect(), leaves)
    }

    /// Where a scenario's roads, blocks and dumps are, where it has roads and dumps: the strings its roads name, each block at
    /// its solids' floor and each dump block at its solids' top, in the middle of them in plan. The same one for as long as
    /// none of them changes. `roads` are its roads with their formulas worked out, where they have any.
    fn ground(&self, project: &Project, table_object: &Arc<Object>, parts: &SetupParts, roads: Option<&Table>) -> Option<Arc<Ground>> {
        let roads = roads.or(parts.roads.as_deref())?;
        let dumps = parts.dumps.as_ref()?;
        let survey = self.survey(project);
        let named = road_names(roads);
        let strings: Vec<RoadString> = survey
            .rest
            .iter()
            .filter_map(|o| match &o.body {
                Body::String(p) if named.iter().any(|n| n.eq_ignore_ascii_case(o.name.trim())) => Some(RoadString { name: o.name.clone(), closed: p.closed, points: p.vertices.clone() }),
                _ => None,
            })
            .collect();
        let dumps_object = survey.rest.iter().find(|o| matches!(&o.body, Body::Table(t) if Arc::ptr_eq(t, dumps)));
        let of = [Some(table_object), dumps_object];
        let kept = lock(&self.held).grounds.clone();
        let mut there = kept.iter().filter(|k| {
            Arc::ptr_eq(&k.solids, &survey.solids)
                && k.tables.iter().zip(of).all(|(then, now)| match (then, now) {
                    (Some(then), Some(now)) => still(then, now),
                    (None, None) => true,
                    _ => false,
                })
        });
        let last = there.clone().next();
        if let Some(k) = there.find(|k| k.ground.strings == strings) {
            return Some(k.ground.clone());
        }
        let (blocks, dumps) = match last {
            Some(k) => (k.ground.blocks.clone(), k.ground.dumps.clone()),
            None => self.places_of(project, table_object, &parts.table, dumps_object.map(|o| (o, dumps))),
        };
        let ground = Arc::new(Ground { strings, blocks, dumps });
        let mut held = lock(&self.held);
        held.grounds.insert(0, Arc::new(KeptGround { solids: survey.solids.clone(), tables: of.map(|o| o.map(Arc::downgrade)), ground: ground.clone() }));
        held.grounds.truncate(LEAVES_KEPT);
        Some(ground)
    }

    /// Where the leaves' solids are along their strips, where a line of the dependencies is a rolling ramp (0142): the same
    /// one for as long as neither the solids nor the table changes. `dependencies` is theirs with formulas worked out.
    fn strip_ground(&self, project: &Project, table_object: &Arc<Object>, parts: &SetupParts, dependencies: Option<&Table>) -> Option<Arc<StripGround>> {
        let rules = dependencies.or(parts.dependencies.as_deref())?.columns.iter().find(|c| c.name.eq_ignore_ascii_case("rule"))?;
        let ColumnValues::Text(rules) = &rules.values else { return None };
        if !rules.iter().flatten().any(|r| r.trim().eq_ignore_ascii_case(zd_sched::RuleKind::RollingRamp.words())) {
            return None;
        }
        self.along_strips(project, table_object, parts, false)
    }

    /// The same for the dump blocks, where a release is a ramp up the dumps. `releases` is theirs with formulas worked out.
    fn dump_strip_ground(&self, project: &Project, table_object: &Arc<Object>, parts: &SetupParts, releases: Option<&Table>) -> Option<Arc<StripGround>> {
        parts.dumps.as_ref()?;
        let ramps = releases.or(parts.releases.as_deref())?.columns.iter().find(|c| c.name.eq_ignore_ascii_case("ramp"))?;
        let ColumnValues::Text(ramps) = &ramps.values else { return None };
        ramps.iter().flatten().any(|r| !r.trim().is_empty()).then(|| self.along_strips(project, table_object, parts, true)).flatten()
    }

    /// Where the solids of a setup's blocks, or of its dumps', are along their strips.
    fn along_strips(&self, project: &Project, table_object: &Arc<Object>, parts: &SetupParts, of_dumps: bool) -> Option<Arc<StripGround>> {
        let survey = self.survey(project);
        let dumps = parts.dumps.as_ref().and_then(|d| Some((survey.rest.iter().find(|o| matches!(&o.body, Body::Table(t) if Arc::ptr_eq(t, d)))?, d)));
        let of = [Some(table_object), dumps.map(|d| d.0)];
        let same = |k: &&Arc<KeptStrips>| k.of_dumps == of_dumps && Arc::ptr_eq(&k.solids, &survey.solids) && k.tables.iter().zip(of).all(|(then, now)| then.as_ref().zip(now).map_or(then.is_none() && now.is_none(), |(t, n)| still(t, n)));
        if let Some(k) = lock(&self.held).strips.iter().find(same) {
            return k.ground.clone();
        }
        let [dug, tipped] = self.pit_and_dumps(project, table_object, &parts.table, dumps);
        let (table, dug) = if of_dumps { (dumps?.1, tipped) } else { (&parts.table, dug) };
        let levels = table.level_names();
        let at = if of_dumps { levels.len().checked_sub(3).map(|k| (k, k + 1)) } else { zd_sched::tasks::strip_and_block(&levels).ok() };
        let middle: Vec<Option<[f64; 2]>> = middles(&dug, table.rows(), false).into_iter().map(|m| m.map(|m| [m[0], m[1]])).collect();
        let (heights, mut of_leaf) = (tops_and_floors(&dug, table.rows()), vec![Vec::new(); table.rows()]);
        for s in &dug {
            of_leaf[s.leaf].push(s.solid);
        }
        let reach = |r: usize, way: [f64; 2]| {
            let solids = of_leaf[r].iter().filter_map(|&id| match project.object(id).map(|o| &o.body) {
                Some(Body::Solid(s)) => Some(s.mesh()),
                _ => None,
            });
            solids.flat_map(|m| m.vertices.iter()).map(|v| v[0] * way[0] + v[1] * way[1]).fold(None, |e: Option<[f64; 2]>, x| Some(e.map_or([x, x], |e| [e[0].min(x), e[1].max(x)])))
        };
        let along = |ways: &[Option<[f64; 2]>]| in_parallel(&ways.iter().copied().enumerate().collect::<Vec<_>>(), |&(r, w)| reach(r, w?));
        let ground = at.filter(|_| !dug.is_empty()).and_then(|at| StripGround::along(table, at, &middle, &heights, along)).map(Arc::new);
        let mut held = lock(&self.held);
        held.strips.insert(0, Arc::new(KeptStrips { solids: survey.solids.clone(), tables: of.map(|o| o.map(Arc::downgrade)), of_dumps, ground: ground.clone() }));
        held.strips.truncate(2 * KEPT);
        ground
    }

    /// The blocks the rolling ramp at a row (from 1) of a setup's dependencies could go along. A scenario's cases each ask
    /// for the same ones, so the last few are kept.
    pub(crate) fn ramp_blocks(&self, project: &Project, parts: &SetupParts, params: &Params, lookup: ParameterLookup<'_>, row: usize) -> Result<Arc<RampBlocks>, String> {
        let generation = self.survey(project).generation;
        let tables: Vec<Option<Arc<Table>>> = RAMP_PARTS.iter().map(|p| parts.part(p).cloned()).collect();
        let same = |a: &Option<Arc<Table>>, b: &Option<Arc<Table>>| a.as_ref().map(Arc::as_ptr) == b.as_ref().map(Arc::as_ptr);
        let is = |k: &&Arc<KeptRamp>| k.generation == generation && k.row == row && same(&k.groups, &parts.groups) && k.tables.iter().zip(&tables).all(|(a, b)| same(a, b)) && same_params(&k.params, params);
        if let Some(k) = lock(&self.held).ramps.iter().find(is) {
            return k.blocks.clone();
        }
        let blocks = self.on_a_ramp(project, parts, params, lookup, false, |s| zd_sched::ramp_blocks(s, row).map(Arc::new));
        let kept = KeptRamp { generation, tables, groups: parts.groups.clone(), params: params.clone(), row, blocks: blocks.clone() };
        let mut held = lock(&self.held);
        held.ramps.insert(0, Arc::new(kept));
        held.ramps.truncate(KEPT_RAMPS);
        blocks
    }

    /// The rolling ramp at a row of a setup's dependencies tried from every block of its pits, both ways.
    pub(crate) fn ramp_starts(&self, project: &Project, parts: &SetupParts, params: &Params, lookup: ParameterLookup<'_>, row: usize) -> Result<(RampBlocks, Vec<RampStart>), String> {
        self.on_a_ramp(project, parts, params, lookup, true, |s| zd_sched::ramp_starts(s, row))
    }

    /// Something worked out of a ramp on a setup's tables with their formulas worked out, on its solids where it needs them.
    fn on_a_ramp<T>(&self, project: &Project, parts: &SetupParts, params: &Params, lookup: ParameterLookup<'_>, on_solids: bool, then: impl FnOnce(SetupTables<'_>) -> Result<T, String>) -> Result<T, String> {
        let survey = self.survey(project);
        let object = survey.rest.iter().find(|o| matches!(&o.body, Body::Table(t) if Arc::ptr_eq(t, &parts.table)));
        let places = object.filter(|_| parts.groups.as_deref().is_some_and(groups_in_plan)).map(|o| self.places(project, &survey, o, &parts.table));
        let given = parts.given(places.as_deref(), params);
        let mut worked = work_out_setup(given, lookup)?;
        let strips = object.filter(|_| on_solids).and_then(|o| self.strip_ground(project, o, parts, worked.dependencies.as_ref()));
        worked.table = work_out_table(&parts.table, &columns_named(given, &worked), &worked.for_blocks, lookup).map_err(|e| e.replace("{table}", object.map_or("its table", |o| &o.name)))?.0;
        then(worked.tables(Given { strips: strips.as_ref(), ..given }))
    }

    /// Each block's place at its floor, and each dump block's at its top.
    fn places_of(&self, project: &Project, table_object: &Arc<Object>, table: &Arc<Table>, dumps: Option<(&Arc<Object>, &Arc<Table>)>) -> (SolidPlaces, SolidPlaces) {
        let [dug, tipped] = self.pit_and_dumps(project, table_object, table, dumps);
        (middles(&dug, table.rows(), false), dumps.map_or_else(Vec::new, |(_, t)| middles(&tipped, t.rows(), true)))
    }

    /// The solids of a table's blocks and of its dumps', each with its leaf.
    fn pit_and_dumps(&self, project: &Project, table_object: &Arc<Object>, table: &Arc<Table>, dumps: Option<(&Arc<Object>, &Arc<Table>)>) -> [Vec<SolidLeaf>; 2] {
        let leaves = |o: &Arc<Object>, t: &Arc<Table>| {
            self.solid_leaves_by(project, o, t, &t.level_names(), || std::borrow::Cow::Owned(words_by_row(t)))
        };
        let dug = leaves(table_object, table);
        let Some((dumps_object, dumps_table)) = dumps else { return [dug.to_vec(), Vec::new()] };
        let tipped = leaves(dumps_object, dumps_table);
        // One solid is a block or a dump, not both. A table that took its solids in has them on its own layer; of the rest, a
        // solid both tables' levels find is the table's whose levels name more of what it says of itself, and the pit's where
        // they name as much: `strip` alone finds a dump cut in strips, and every block of the pit's strips too.
        let on = |t: &Table, id: ObjectId| t.own_layer().is_none_or(|l| project.object(id).is_some_and(|o| o.layer == l));
        let names = |t: &Table, id: ObjectId| {
            let levels = t.level_names();
            project.object(id).map_or(0, |o| levels.iter().filter(|l| o.attributes.keys().any(|k| k.eq_ignore_ascii_case(l))).count())
        };
        let both: HashSet<ObjectId> = {
            let dug: HashSet<ObjectId> = dug.iter().filter(|s| on(table, s.solid)).map(|s| s.solid).collect();
            tipped.iter().map(|s| s.solid).filter(|id| on(dumps_table, *id) && dug.contains(id)).collect()
        };
        let a_dump = |id: ObjectId| names(dumps_table, id) > names(table, id);
        [
            dug.iter().filter(|s| on(table, s.solid) && !(both.contains(&s.solid) && a_dump(s.solid))).cloned().collect(),
            tipped.iter().filter(|s| on(dumps_table, s.solid) && (!both.contains(&s.solid) || a_dump(s.solid))).cloned().collect(),
        ]
    }

    /// The base kept of a setup just checked, for others like it to be checked on; none once two more setups have been.
    pub(crate) fn base_of(&self, parts: &SetupParts) -> Option<Arc<Base>> {
        lock(&self.held).bases.iter().find(|b| b.parts.same_but_paths(parts)).cloned()
    }

    /// A setup like one already checked, with some of its tables or parameters changed (0137): checked as
    /// [`SetupCache::check`] checks it, remaking only what the change reaches, and not kept, so trying fifty cases doesn't
    /// push out the scenario on screen. `params` are the project's with any changed in place, as `lookup` gives them.
    pub(crate) fn check_changed(&self, project: &Project, table_object: &Arc<Object>, base: &Base, parts: &SetupParts, params: &Params, lookup: ParameterLookup<'_>) -> Result<Checked, String> {
        let places = parts.groups.as_deref().is_some_and(groups_in_plan).then(|| self.places(project, &self.survey(project), table_object, &parts.table));
        let given = parts.given(places.as_deref(), params);
        let noting = Noting::new(lookup);
        let mut worked = work_out_setup(given, &noting)?;
        let setup_read = noting.read.into_inner();
        let ground = self.ground(project, table_object, parts, worked.roads.as_ref());
        let strips = self.strip_ground(project, table_object, parts, worked.dependencies.as_ref());
        let dump_strips = self.dump_strip_ground(project, table_object, parts, worked.releases.as_ref());
        let given = Given { ground: ground.as_ref(), strips: strips.as_ref(), dump_strips: dump_strips.as_ref(), ..given };
        let named = columns_named(given, &worked);

        let same_table = Arc::ptr_eq(&parts.table, &base.parts.table) && named == base.named && worked.for_blocks == base.for_blocks && same_read(&base.table_read, &read_again(&base.table_read, lookup));
        let (given, said) = if same_table {
            (Given { table: base.worked.as_ref().unwrap_or(&parts.table), ..given }, base.said.clone())
        } else {
            let (table, said) = work_out_table(&parts.table, &named, &worked.for_blocks, lookup)?;
            worked.table = table;
            (given, said)
        };
        let tables = worked.tables(given);
        // What the tasks and their links are made of. A formula that reads something else may change any of it.
        let same_plan = same_table
            && Arc::ptr_eq(&parts.processes, &base.parts.processes)
            && ["dependencies", "sets", "names", "groups"].iter().all(|p| same_table_part(parts, &base.parts, p))
            && same_read(&base.setup_read, &setup_read)
            && same_params(&base.params, params)
            && base.places == places
            && same_ground(&base.strips, &strips);
        let made = match (same_plan, base.parts.same_but_paths(parts) && same_ground(&base.ground, &ground) && same_ground(&base.dump_strips, &dump_strips)) {
            (true, true) => None,
            (true, false) => Some(CheckBase::again(tables, &base.base)),
            _ => Some(CheckBase::new(tables)),
        };
        let centres = |plan: &Plan| self.centres(project, table_object, &parts.table, plan).0;
        let check = made.as_ref().unwrap_or(&base.base).check(tables.table, PathTables { paths: tables.paths, sorts: tables.sorts, centres: Some(&centres) });
        Ok(Checked { check, said, runs: Vec::new() })
    }

    /// The project's parameter tables by name, as a check reads them.
    pub(crate) fn params(&self, project: &Project) -> Arc<Params> {
        self.survey(project).params
    }

    /// The scheduled table's solids and the leaf each is, matched by their words as the play matches them; a solid of
    /// another case or no leaf of the table left out.
    pub(crate) fn solid_leaves(&self, project: &Project, table_object: &Arc<Object>, t: &Table, plan: &Plan) -> Arc<Vec<SolidLeaf>> {
        self.solid_leaves_by(project, table_object, t, &plan.levels, || std::borrow::Cow::Borrowed(&plan.words))
    }

    /// Each row of a table's solids' top and floor, for its seams' order down the pit (0111).
    pub(crate) fn heights(&self, project: &Project, table_object: &Arc<Object>, t: &Table) -> Vec<Option<[f64; 2]>> {
        tops_and_floors(&self.solid_leaves_by(project, table_object, t, &t.level_names(), || std::borrow::Cow::Owned(words_by_row(t))), t.rows())
    }

    /// As [`SetupCache::solid_leaves`] with no plan: the table's levels and each leaf's word at each, asked for where the
    /// leaves aren't kept.
    pub(crate) fn solid_leaves_by<'w>(&self, project: &Project, table_object: &Arc<Object>, t: &Table, of: &[String], words: impl FnOnce() -> std::borrow::Cow<'w, [Vec<String>]>) -> Arc<Vec<SolidLeaf>> {
        let survey = self.survey(project);
        let last = lock(&self.held).leaves.clone();
        if let Some(l) = last.into_iter().find(|l| Arc::ptr_eq(&l.solids, &survey.solids) && still(&l.table, table_object) && l.levels == of) {
            return l.leaves.clone();
        }
        let leaves: Arc<Vec<SolidLeaf>> = Arc::new(solid_leaves_of(project, table_object, t, of, &words()));
        let kept = Arc::new(KeptLeaves { solids: survey.solids, table: Arc::downgrade(table_object), levels: of.to_vec(), leaves: leaves.clone() });
        let mut held = lock(&self.held);
        // Those of solids or a table that have gone are never asked for again.
        held.leaves.retain(|l| Arc::ptr_eq(&l.solids, &kept.solids) && !still(&l.table, table_object));
        held.leaves.insert(0, kept);
        held.leaves.truncate(LEAVES_KEPT);
        leaves
    }

    /// What every solid is, in the project's order: its volume added up over its triangles once, till a solid changes. On a
    /// large mine that's most of a recolour.
    pub fn measured(&self, project: &Project) -> Arc<Measured> {
        let solids = self.survey(project).solids;
        if let Some((_, measured)) = lock(&self.held).measured.as_ref().filter(|(of, _)| Arc::ptr_eq(of, &solids)) {
            return measured.clone();
        }
        let of: Vec<&Arc<Object>> = project.objects().filter(|o| matches!(o.body, Body::Solid(_))).collect();
        let measured = Arc::new(Measured { material: of.iter().map(|o| super::solid_values::material_of(o)).collect(), volume: super::solid_values::volumes(&of) });
        lock(&self.held).measured = Some((solids, measured.clone()));
        measured
    }

    /// The table with every calculated column worked out, kept for the table last asked about: on a large mine's rows it
    /// takes most of a second, and a line's filter asks at each choice. As it's written where one can't be worked out.
    pub(crate) fn worked_out(&self, table: &Arc<Table>, lookup: ParameterLookup<'_>) -> Arc<Table> {
        if table.calculated.is_empty() {
            return table.clone();
        }
        let last = lock(&self.held).worked.clone();
        if let Some(k) = last.filter(|k| Arc::ptr_eq(&k.table, table) && same_read(&k.read, &read_again(&k.read, lookup))) {
            return k.worked.clone();
        }
        let noting = Noting::new(lookup);
        let worked = crate::table_calc::with_worked_out(table, &|_| true, &noting).ok().and_then(|(w, _)| w).map_or_else(|| table.clone(), Arc::new);
        lock(&self.held).worked = Some(Arc::new(KeptWorked { table: table.clone(), read: noting.read.into_inner(), worked: worked.clone() }));
        worked
    }

    /// The release logic of a plan's tasks with the rules at `off` left out, kept for the last asked; the plan's own with
    /// none. The tasks are the plan's, and so are their links but those of one place before another, made again where a rule
    /// left out may have been holding part of a place. Refused where those would be too many.
    pub(crate) fn released(&self, plan: &Arc<Plan>, off: &[usize]) -> Result<Released, String> {
        if off.is_empty() {
            return Ok(Released { logic: plan.release.clone(), linked: None });
        }
        if let Some((p, o, logic)) = &lock(&self.held).released
            && std::ptr::eq(p.as_ptr(), Arc::as_ptr(plan))
            && o == off
        {
            return Ok(logic.clone());
        }
        let linked = tasks_without(plan, off)?.map(Arc::new);
        // What's left holds nothing the whole plan doesn't, and that has no loop.
        let logic = Arc::new(release_logic(linked.as_ref().map_or(&plan.tasks, |t| t.as_slice()), plan.rules.len(), off).expect("nothing a plan with no loop doesn't hold"));
        let released = Released { logic, linked };
        lock(&self.held).released = Some((Arc::downgrade(plan), off.to_vec(), released.clone()));
        Ok(released)
    }

    /// When each leaf is dug by a plan's release logic or a run, kept as the way out is asked for step after step.
    pub(super) fn dug(&self, plan: &Arc<Plan>, by: DugIn<'_>, make: impl FnOnce() -> Result<Vec<zd_sched::Dug>, String>) -> Result<Arc<Vec<zd_sched::Dug>>, String> {
        if let Some((p, of, dug)) = &lock(&self.held).dug
            && std::ptr::eq(p.as_ptr(), Arc::as_ptr(plan))
            && of.is(by)
        {
            return Ok(dug.clone());
        }
        let dug = Arc::new(make()?);
        let of = match by {
            DugIn::Steps(off) => KeptDugIn::Steps(off.to_vec()),
            DugIn::Run(run) => KeptDugIn::Run(Arc::downgrade(run)),
        };
        lock(&self.held).dug = Some((Arc::downgrade(plan), of, dug.clone()));
        Ok(dug)
    }

    /// What a schedule's pits stack, kept while the project stays as it is: the Names page draws it, then the pit by it.
    pub(crate) fn stacked(&self, project: &Project, id: ObjectId, make: impl FnOnce() -> Result<KeptStacks, String>) -> Result<KeptStacks, String> {
        let generation = project.generation();
        if let Some((g, of, kept)) = &lock(&self.held).stacks
            && *g == generation
            && *of == id
        {
            return Ok(kept.clone());
        }
        let made = make()?;
        lock(&self.held).stacks = Some((generation, id, made.clone()));
        Ok(made)
    }

    /// Why a table can't be scheduled ([`structure_not_ready`]), kept for the tables last asked about.
    pub(crate) fn not_ready(&self, table: &Arc<Table>) -> Vec<String> {
        if let Some((_, said)) = lock(&self.held).not_ready.iter().find(|(t, _)| Arc::ptr_eq(t, table)) {
            return said.clone();
        }
        let said = structure_not_ready(table);
        let kept = &mut lock(&self.held).not_ready;
        kept.insert(0, (table.clone(), said.clone()));
        kept.truncate(TABLES_KEPT);
        said
    }
}
