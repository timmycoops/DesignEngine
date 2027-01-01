//! The schedule's setup and the check before a run (decision 0120, decision 6). The check reads the setup tables against
//! the scheduled table and says, a line a part, what's wrong in a planner's words; a run is refused while a line that
//! refuses fails. What it read, it hands to the run, so a run and its check never read the setup two ways.

use std::sync::Arc;

use chrono::NaiveDate;
use zd_core::{ColumnValues, Table};

use crate::assign::Assign;
use crate::paths::{self, Reach};
use crate::sorts;
use crate::calendar::{Downtime, Timeline, UnitClock};
use crate::inputs::{self, Calendars, Fleet, Process};
use crate::deps::{Rule, default_rules, rules_from_table};
use crate::groups::{self, Groups, Places};
use crate::params::Params;
use crate::before::Gaps;
use crate::names::name_rows_from_table;
use crate::sets::set_rows_from_table;
use crate::dumps::{DumpTables, Dumps};
use crate::roads::{Ground, RoadTables};
use crate::trucks::{Haulage, TruckShare, TruckTables, fleet_names};
use crate::ramps::{StripGround, no_way_out_said};
use crate::way_out::no_way_out;
use crate::tasks::{Looped, Naming, Plan, plan_tasks_checked, refused_by_dependencies};

/// The tables a schedule reads.
#[derive(Debug, Clone, Copy)]
pub struct SetupTables<'a> {
    pub table: &'a Table,
    pub processes: &'a Table,
    pub rates: &'a Table,
    /// The equipment paths (0130 S5), if any: with none, every unit digs wherever its rates allow, in the table's order.
    pub paths: Option<&'a Table>,
    /// The planner's own sorts (0133), if any, which a path line's `order` may name.
    pub sorts: Option<&'a Table>,
    pub equipment: Option<&'a Table>,
    pub calendars: &'a Table,
    pub downtime: Option<&'a Table>,
    /// The dependencies, if any: with none, the three rules (process order, down the stack, along the strip).
    pub dependencies: Option<&'a Table>,
    /// The sets of dependencies and the shared names they read (0134), if any.
    pub sets: Option<&'a Table>,
    pub names: Option<&'a Table>,
    /// The groups (0122), if any: with none, a block is its own group.
    pub groups: Option<&'a Table>,
    /// Where the leaves are in plan and the project's strings, for groups made inside a string or split by lines.
    pub places: Option<&'a Places>,
    /// The project's parameter tables, for setup cells naming a parameter's column (0122, D2b).
    pub params: Option<&'a Params>,
    /// The truck fleets and their cycle times (0136), if any, and whether they limit the schedule.
    pub trucks: Option<&'a Table>,
    pub cycles: Option<&'a Table>,
    pub truck_limit: bool,
    /// How they're shared when there aren't enough.
    pub truck_share: TruckShare,
    /// The dumps, where waste goes and what each waits for (0139), if any: with no dumps, or nothing saying what goes to
    /// them, nothing is tipped.
    pub dumps: Option<&'a Table>,
    pub tips: Option<&'a Table>,
    pub releases: Option<&'a Table>,
    /// The roads and truck speeds (0139), if any, and where the roads, the blocks and the dumps are: with them, a load's cycle to
    /// a dump is worked out wherever the cycles table doesn't give one.
    pub roads: Option<&'a Table>,
    pub speeds: Option<&'a Table>,
    pub ground: Option<&'a Arc<Ground>>,
    /// Where the leaves' solids are along their strips, for a rolling ramp (0142), if it has one.
    pub strips: Option<&'a Arc<StripGround>>,
    /// The same for the dump blocks', for a ramp up the dumps.
    pub dump_strips: Option<&'a Arc<StripGround>>,
}

/// The part of the setup a check line is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Processes,
    Equipment,
    Rates,
    Paths,
    Sorts,
    Calendars,
    Downtime,
    Dependencies,
    Sets,
    Names,
    Groups,
    Trucks,
    Cycles,
    Dumps,
    Tips,
    Releases,
    Roads,
    Speeds,
}

impl Part {
    pub fn word(self) -> &'static str {
        match self {
            Part::Processes => "processes",
            Part::Equipment => "equipment",
            Part::Rates => "rates",
            Part::Paths => "paths",
            Part::Sorts => "sorts",
            Part::Calendars => "calendars",
            Part::Downtime => "downtime",
            Part::Dependencies => "dependencies",
            Part::Sets => "sets",
            Part::Names => "names",
            Part::Groups => "groups",
            Part::Trucks => "trucks",
            Part::Cycles => "cycles",
            Part::Dumps => "dumps",
            Part::Tips => "tips",
            Part::Releases => "releases",
            Part::Roads => "roads",
            Part::Speeds => "speeds",
        }
    }
}

/// A line of the check.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckLine {
    pub part: Part,
    pub title: &'static str,
    pub ok: bool,
    /// Whether a run is refused while it fails; the lines that only say something never refuse.
    pub refuses: bool,
    pub said: String,
}

/// What the check read, ready for a run. The tasks, the fleet and the rates are shared with the [`CheckBase`] they came
/// from: on a large mine they are most of what a check makes.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub plan: Arc<Plan>,
    pub fleet: Arc<Fleet>,
    pub assign: Arc<Assign>,
    /// Each unit's path worked out: what it may dig and in what order.
    pub reach: Reach,
    pub line: Timeline,
    pub clocks: Vec<UnitClock>,
    /// Its trucks (0136), where it has fleets and cycle times that read, and whether they limit it.
    pub haulage: Option<Arc<Haulage>>,
    /// Its trucks as their tables read, though a unit has no fleet or a block no cycle time: what the Trucks page shows.
    pub trucks_read: Option<Arc<Haulage>>,
    pub truck_limit: bool,
    /// Its dumps (0139), where it has them and says what goes to them.
    pub dumps: Option<Arc<Dumps>>,
}

/// A process's capacity in the first year: its hours of work at the fastest unit that may do each task, against the
/// operating hours of the units that may do any of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Capacity {
    pub process: String,
    pub work: f64,
    pub units: Vec<String>,
    pub hours: f64,
}

/// A rule of the dependencies and how many links it made (tasks held for a hold, blast units for the blast unit rule).
#[derive(Debug, Clone, PartialEq)]
pub struct RuleLinks {
    /// Its row in the dependencies table, from 1; none for the three a schedule has without one.
    pub row: Option<usize>,
    pub rule: &'static str,
    pub name: String,
    pub on: bool,
    pub links: usize,
    /// How many of them are needed, and the names of the rules that cover the rest (0134).
    pub needed: usize,
    pub by: Vec<String>,
    /// The gaps it filled: blocks without the seam it names, strips without the group.
    pub gaps: Gaps,
}

/// The check: its lines, and what a run needs when nothing refuses. Capacity, and each unit's operating hours in the
/// first year, once the check gets that far.
#[derive(Debug, Clone)]
pub struct Check {
    pub lines: Vec<CheckLine>,
    pub prepared: Option<Prepared>,
    /// The tasks linked, whether or not a unit may do them.
    pub plan: Option<Arc<Plan>>,
    /// The loop the dependencies make, where that's why the tasks aren't linked.
    pub looped: Option<Arc<Looped>>,
    /// The schedule's groupings, read whether or not the tasks are linked.
    pub groups: Arc<Groups>,
    pub capacity: Vec<Capacity>,
    pub unit_hours: Vec<(String, f64)>,
    /// Each rule's links, once the tasks are linked.
    pub rules: Vec<RuleLinks>,
}

impl Check {
    /// Whether a run may go ahead.
    pub fn ready(&self) -> bool {
        self.lines.iter().all(|l| l.ok || !l.refuses)
    }

    /// Why a run is refused, every failing line in a sentence.
    pub fn refusal(&self) -> String {
        self.lines.iter().filter(|l| !l.ok && l.refuses).map(|l| format!("{}: {}", l.title, l.said)).collect::<Vec<_>>().join(" ")
    }
}

/// A quantity as a planner reads it: whole numbers with thousands marked.
pub fn amount(x: f64) -> String {
    let whole = x.round() as i64;
    let digits = whole.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if whole < 0 { format!("-{out}") } else { out }
}

fn line(part: Part, title: &'static str, result: Result<String, String>) -> CheckLine {
    match result {
        Ok(said) => CheckLine { part, title, ok: true, refuses: true, said },
        Err(said) => CheckLine { part, title, ok: false, refuses: true, said },
    }
}

fn waits(part: Part, title: &'static str) -> CheckLine {
    CheckLine { part, title, ok: false, refuses: true, said: "waits for the lines above".into() }
}

/// A list of names in words: `LD1 and LD2`, `EX1, EX2 and EX3`.
pub(crate) fn and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The processes worked (switched on) with their links checked against the table, and the names of those switched off.
pub(crate) fn linked(table: &Table, all: &[Process]) -> Result<(Vec<Process>, Vec<String>, String), String> {
    let mut problems = Vec::new();
    for p in all.iter().filter(|p| p.on) {
        if p.field.is_empty() {
            problems.push(format!("{} isn't linked to a field.", p.name));
            continue;
        }
        let column = table.column(&p.field).or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&p.field)));
        match column.map(|c| &c.values) {
            None => problems.push(format!("{}: the table has no field {}.", p.name, p.field)),
            Some(ColumnValues::Text(_)) => problems.push(format!("{}: {} holds words, not quantities.", p.name, p.field)),
            Some(ColumnValues::Number(_)) => {}
        }
    }
    let worked: Vec<Process> = all.iter().filter(|p| p.on).cloned().collect();
    if worked.is_empty() {
        problems.push("every process is switched off.".into());
    }
    if !problems.is_empty() {
        return Err(problems.join(" "));
    }
    let off: Vec<String> = all.iter().filter(|p| !p.on).map(|p| p.name.clone()).collect();
    let mut said = worked.iter().map(|p| format!("{} → {}", p.name, p.field)).collect::<Vec<_>>().join(" · ");
    if !off.is_empty() {
        said.push_str(&format!(" ({} switched off)", and(&off)));
    }
    Ok((worked, off, said))
}

/// Each rule of a plan with its links.
fn rule_links(plan: Option<&Plan>) -> Vec<RuleLinks> {
    let Some(p) = plan else { return Vec::new() };
    let of = |(i, r): (usize, &Rule)| {
        let need = &p.release.rules[i];
        RuleLinks { row: r.row, rule: r.kind.words(), name: r.name.clone(), on: r.on, links: p.links[i], needed: need.needed, by: need.by.iter().map(|&(c, _)| p.rules[c].name.clone()).collect(), gaps: p.gaps[i] }
    };
    p.rules.iter().enumerate().map(of).collect()
}

/// The downtime a unit has: of its calendar, its class or its name.
fn own<'a>(downtime: &'a [Downtime], unit: &crate::inputs::Unit) -> Vec<&'a Downtime> {
    downtime.iter().filter(|d| d.who.eq_ignore_ascii_case(&unit.calendar) || unit.is(&d.who)).collect()
}

/// A process's unit as written after a quantity: ` t`, ` m³`.
fn unit_words(plan: &Plan, p: usize) -> String {
    let u = &plan.units[p];
    if u.is_empty() { String::new() } else { format!(" {u}") }
}

/// Where some tasks are, in the fewest filter words that keep their blocks; none where the table has no strip and block
/// levels or the words can't say them.
pub fn where_tasks(table: &Table, plan: &Plan, tasks: &[usize]) -> Option<String> {
    let levels = table.level_names();
    let (strip, block) = crate::tasks::strip_and_block(&levels).ok()?;
    let words = table.level_words();
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for &t in tasks {
        let r = plan.tasks[t].row;
        let b: Vec<String> = (0..=block).map(|k| words[k][r].clone()).collect();
        if seen.insert(b.clone()) {
            blocks.push(b);
        }
    }
    paths::blocks_in_words(table, &levels, strip, block, &blocks).ok().map(|w| w.join(" and "))
}

/// What the paths cover, in a sentence a process: each unit's tasks, those two paths or more share, and lines the lines
/// above them hold already.
fn paths_said(plan: &Plan, fleet: &Fleet, reach: &Reach, table: &Table) -> String {
    if !reach.any() {
        return "no paths, so each unit digs wherever its rates allow, in the table's order.".into();
    }
    let mut out = Vec::new();
    for (p, process) in plan.processes.iter().enumerate() {
        if reach.open[p] {
            out.push(format!("{}: no path rows, so each unit with a rate digs it anywhere, in the table's order.", process.name));
            continue;
        }
        let mine = |u: usize| reach.steps[u].iter().map(|st| st.tasks.iter().filter(|&&t| plan.tasks[t].process == p).count()).sum::<usize>();
        let each: Vec<String> = (0..fleet.units.len()).filter_map(|u| Some(mine(u)).filter(|&n| n > 0).map(|n| format!("{} {}", fleet.units[u].name, amount(n as f64)))).collect();
        let shared: Vec<usize> = (0..plan.tasks.len()).filter(|&t| plan.tasks[t].process == p && reach.holders[t].len() > 1).collect();
        let mut said = format!("{}: {}", process.name, if each.is_empty() { "no unit".to_string() } else { format!("{} tasks", each.join(", ")) });
        if !shared.is_empty() {
            said.push_str(&format!("; {} shared by two paths or more ({})", amount(shared.len() as f64), where_tasks(table, plan, &shared).unwrap_or_default()));
        }
        out.push(format!("{said}."));
    }
    for (u, unit) in fleet.units.iter().enumerate() {
        let walks = reach.walks_of(u);
        if !walks.is_empty() {
            out.push(format!("{}: {} deadhead{}, {} operating hours.", unit.name, walks.len(), if walks.len() == 1 { "" } else { "s" }, amount(walks.iter().map(|w| w.hours).sum())));
        }
    }
    for (u, s) in reach.covered() {
        let step = &reach.steps[u][s];
        out.push(format!("{}'s line {} digs nothing the lines above it don't.", fleet.units[u].name, paths::words_of(step.line)));
    }
    out.join(" ")
}

const LINKED: &str = "Every process is linked to a field";
const CALENDARS: &str = "Calendars and downtime read";
const FLEET: &str = "Every unit has a calendar; every rates row names a unit or class";
const TASKS: &str = "Every task has a unit that may do it";
const PATHS: &str = "What the paths cover";
const SORTS: &str = "The sorts read";
const DEPS: &str = "Dependencies link the tasks, with no loop";
const GROUPS: &str = "Groups made";
const NAMES: &str = "Shared names";
const RAMPS: &str = "Rolling ramps";
const WAY_OUT: &str = "A way out for trucks, dug as it's released";
const IDLE: &str = "Units no row gives a task";
const CAPACITY: &str = "Capacity, the first year";
const TRUCKS: &str = "Trucks and cycle times";
const DUMPS: &str = "Dumps and what goes to them";
const ROADS: &str = "Roads and worked-out cycle times";

/// Where each row of the scheduled table is in plan, asked for once its tasks are made.
pub type Centres<'a> = dyn Fn(&Plan) -> Vec<Option<[f64; 2]>> + 'a;

/// What of a setup is read on a [`CheckBase`]: the paths and the sorts they name, and where the scheduled table's rows
/// are in plan (the middle of each one's solids, none for one with no solid), asked only when a line picks the nearest.
#[derive(Clone, Copy, Default)]
pub struct PathTables<'a> {
    pub paths: Option<&'a Table>,
    pub sorts: Option<&'a Table>,
    pub centres: Option<&'a Centres<'a>>,
}

/// The check before a run, with no solids to say where its blocks are: a line that picks the nearest is refused.
pub fn check(s: SetupTables<'_>) -> Check {
    CheckBase::new(s).check(s.table, PathTables { paths: s.paths, sorts: s.sorts, centres: None })
}

/// The part of the check that doesn't read the paths: the processes, fleet, calendars and groups, the tasks and their
/// links, and the rates against them. Kept, an edit to a path is checked again without making any of it again.
#[derive(Debug, Clone)]
pub struct CheckBase {
    /// The check's lines before the paths are read.
    lines: Vec<CheckLine>,
    processes: Result<(Vec<Process>, Vec<String>, String), String>,
    calendars: Result<Calendars, String>,
    downtime: Result<Vec<Downtime>, String>,
    fleet: Result<Arc<Fleet>, (Part, String)>,
    /// The table with its groupings on it as levels; none where it has none.
    with_groups: Option<Arc<Table>>,
    /// Those groupings; none where it has none, or they can't be made.
    groups: Arc<Groups>,
    plan: Result<Arc<Plan>, (Part, String)>,
    looped: Option<Arc<Looped>>,
    /// None where the plan or the fleet stops it.
    assign: Result<Option<Arc<Assign>>, (Part, String)>,
    /// None where there are no trucks tables or something above stops them being read.
    haulage: Option<Result<Arc<Haulage>, (Part, String)>>,
    truck_limit: bool,
    /// None where nothing goes to a dump or something above stops them being read.
    dumps: Option<Result<Arc<Dumps>, (Part, String)>>,
    /// Why nothing does, where it looks as if it's meant to.
    no_dumps: Option<(Part, &'static str)>,
    /// Why no cycle time is worked out, where it has roads.
    no_hauls: Option<(Part, &'static str)>,
}

/// A schedule's first day: the earliest of the calendars its units use.
fn first_day(fleet: &Fleet, cals: &Calendars) -> NaiveDate {
    fleet.units.iter().filter_map(|u| cals.named(&u.calendar)).map(|c| c.start()).min().expect("every unit has a calendar")
}

/// The table with a column for each cell that names a parameter's, read for each block; none where none does. One that can't
/// be read is left off and why kept.
fn read_for_blocks(table: &Table, cells: std::collections::BTreeSet<String>, params: &Params, unread: &mut Vec<(String, String)>) -> Option<Table> {
    let mut out: Option<Table> = None;
    for cell in cells {
        let Some(p) = crate::params::ParamRef::read(&cell).filter(|_| crate::moved::column_moved(table, &cell).is_none()) else { continue };
        let read = params.read(table, &p).and_then(|read| {
            (0..table.rows()).map(|leaf| if read.at(leaf).is_none() { Ok(None) } else { read.number(leaf, String::new).map(|x| Some(x.0)) }).collect::<Result<Vec<_>, _>>()
        });
        match read {
            Ok(values) => out.get_or_insert_with(|| table.clone()).columns.push(zd_core::TableColumn::number(&cell, "", values)),
            Err(e) => unread.push((cell, e)),
        }
    }
    out
}

impl CheckBase {
    /// Everything of a check but its paths and sorts, which `s` may give and are left unread.
    pub fn new(s: SetupTables<'_>) -> CheckBase {
        CheckBase::of(s, None)
    }

    /// As [`CheckBase::new`], with the groups, tasks and links of a check already made: right only where `s` has the same
    /// table, processes, groups, dependencies, sets, names, places and parameters `kept` was made from. On a large mine
    /// they are most of a check, and a case that moves a rate, a calendar or a fleet changes none of them (0137).
    pub fn again(s: SetupTables<'_>, kept: &CheckBase) -> CheckBase {
        CheckBase::of(s, Some(kept))
    }

    fn of(s: SetupTables<'_>, kept: Option<&CheckBase>) -> CheckBase {
        let kept = kept.filter(|k| k.plan.is_ok());
        let mut lines = Vec::new();
        let processes = inputs::processes_from_table(s.processes).and_then(|all| linked(s.table, &all));
        let calendars = inputs::calendars_from_table(s.calendars);
        let downtime = s.downtime.map_or(Ok(Vec::new()), inputs::downtime_from_table);
        lines.push(line(Part::Processes, LINKED, processes.as_ref().map(|p| p.2.clone()).map_err(Clone::clone)));

        // The fleet needs the processes and the calendars.
        let fleet: Result<Arc<Fleet>, (Part, String)> = match (&processes, &calendars) {
            (Ok((worked, off, _)), Ok(cals)) => {
                let equipment = match s.equipment.map(|t| inputs::equipment_from_table(t, cals)) {
                    Some(Err(e)) => Err((Part::Equipment, e)),
                    Some(Ok(units)) => Ok(Some(units)),
                    None => Ok(None),
                };
                equipment.and_then(|units| inputs::fleet_from_table(s.rates, worked, off, units, cals).map(Arc::new).map_err(|e| (Part::Rates, e)))
            }
            _ => Err((Part::Rates, String::new())),
        };

        // Calendars and downtime: read, and every downtime row naming a calendar, class or unit, or the plant.
        let cal_line = match (&calendars, &downtime) {
            (Err(e), _) => Err((Part::Calendars, e.clone())),
            (_, Err(e)) => Err((Part::Downtime, e.clone())),
            (Ok(cals), Ok(down)) => {
                let trucks = s.trucks.map(fleet_names).unwrap_or_default();
                let stray: Vec<String> = match &fleet {
                    Ok(f) => down.iter().filter(|d| cals.named(&d.who).is_none() && !d.who.eq_ignore_ascii_case(crate::blend_inputs::PLANT_WHO) && !f.units.iter().any(|u| u.is(&d.who)) && !trucks.iter().any(|t| t.eq_ignore_ascii_case(&d.who))).map(|d| d.who.clone()).collect(),
                    Err(_) => Vec::new(),
                };
                if stray.is_empty() {
                    let names: Vec<String> = cals.list.iter().map(|c| if c.name.is_empty() { "one".to_string() } else { c.name.clone() }).collect();
                    Ok(format!("{} calendar{} ({}); {} downtime row{}.", names.len(), if names.len() == 1 { "" } else { "s" }, names.join(", "), down.len(), if down.len() == 1 { "" } else { "s" }))
                } else {
                    Err((Part::Downtime, format!("downtime names {}, no calendar, class or unit.", and(&stray))))
                }
            }
        };
        lines.push(match cal_line {
            Ok(said) => line(Part::Calendars, CALENDARS, Ok(said)),
            Err((part, e)) => line(part, CALENDARS, Err(e)),
        });

        // The groups, worked out before the tasks are linked.
        let no_places = Places::default();
        let no_params = Params::default();
        let grouped: Result<Arc<Groups>, String> = match (kept, s.groups) {
            (Some(k), _) => Ok(k.groups.clone()),
            (_, None) => Ok(Arc::default()),
            (_, Some(t)) => groups::group_rows_from_table(t).and_then(|rows| groups::work_out_with(s.table, &rows, s.places.unwrap_or(&no_places), s.params.unwrap_or(&no_params))).map(Arc::new),
        };
        if s.groups.is_some() {
            lines.push(match &grouped {
                Ok(g) if g.list.is_empty() => line(Part::Groups, GROUPS, Ok("no rows, so each block is its own group.".into())),
                Ok(g) => line(Part::Groups, GROUPS, Ok(format!("{}.", g.said(s.table)))),
                Err(e) => line(Part::Groups, GROUPS, Err(e.clone())),
            });
        }
        let with_groups = match kept {
            Some(k) => k.with_groups.clone(),
            None => grouped.as_ref().ok().filter(|g| !g.list.is_empty()).map(|g| Arc::new(g.on(s.table))),
        };
        // What's read for each block from a parameter, groupings among what its rows fit by (0155).
        let mut unread: Vec<(String, String)> = Vec::new();
        let named = [(Some(s.rates), "rate"), (s.cycles, "minutes")].into_iter().filter_map(|(t, c)| t.map(|t| inputs::words_or_empty(t, c))).flatten().collect();
        let with_groups = match read_for_blocks(with_groups.as_deref().unwrap_or(s.table), named, s.params.unwrap_or(&no_params), &mut unread) {
            Some(t) => Some(Arc::new(t)),
            None => with_groups,
        };
        let said_why = |e: String| unread.iter().find(|(cell, _)| e.contains(cell.as_str())).map_or(e.clone(), |(_, why)| format!("{}: {why}", e.split(':').next().unwrap_or_default()));
        let table = with_groups.as_deref().unwrap_or(s.table);

        // The plan and the assignment.
        let rules = s.dependencies.map_or_else(|| Ok(default_rules()), rules_from_table);
        let naming = s.names.map_or(Ok(Vec::new()), name_rows_from_table).and_then(|names| Ok(Naming { names, sets: s.sets.map_or(Ok(Vec::new()), set_rows_from_table)?, ground: s.strips.cloned() }));
        // What refused a plan is said on the page it's put right on.
        let whose = |e: &str| match () {
            _ if e.starts_with("names") => Part::Names,
            _ if e.starts_with("sets") => Part::Sets,
            _ if refused_by_dependencies(e) => Part::Dependencies,
            _ => Part::Processes,
        };
        let mut looped = None;
        let plan = match (&processes, &rules, &grouped, &naming) {
            _ if kept.is_some() => kept.expect("just seen").plan.clone(),
            (Err(_), ..) => Err((Part::Processes, String::new())),
            (_, _, Err(_), _) => Err((Part::Groups, String::new())),
            (_, Err(e), ..) => Err((Part::Dependencies, e.clone())),
            (.., Err(e)) => Err((whose(e), e.clone())),
            (Ok((worked, ..)), Ok(rules), Ok(g), Ok(naming)) => plan_tasks_checked(s.table, worked, rules, g, s.params.unwrap_or(&no_params), naming).map(Arc::new).map_err(|(e, l)| {
                looped = l.map(Arc::new);
                (whose(&e), e)
            }),
        };
        if let Ok(plan) = &plan
            && !plan.names.list.is_empty()
        {
            let against = if plan.names_against.is_empty() { String::new() } else { format!(" The other way up from the names' order: {}.", and(&plan.names_against)) };
            lines.push(line(Part::Names, NAMES, Ok(format!("{}.{against}", plan.names.said()))));
        }
        lines.push(match &plan {
            Ok(plan) if s.dependencies.is_none() => line(Part::Dependencies, DEPS, Ok(format!("no dependencies table, so the three rules: {}.{}", plan.links_said(), plan.needed_said()))),
            Ok(plan) => line(Part::Dependencies, DEPS, Ok(format!("{}.{}", plan.links_said(), plan.needed_said()))),
            Err((part @ (Part::Dependencies | Part::Sets | Part::Names), e)) => line(*part, DEPS, Err(e.clone())),
            Err(_) => waits(Part::Dependencies, DEPS),
        });
        if let Ok(plan) = &plan
            && plan.ramps.any()
        {
            lines.push(line(Part::Dependencies, RAMPS, Ok(plan.ramps.said(plan))));
            // The order it's released in, before any equipment: a run says it by its own dates.
            let trapped = no_way_out(&plan.ramps, &plan.dug(|t| plan.release.step.get(t).map(|&s| [f64::from(s), f64::from(s) + 1.0])));
            lines.push(CheckLine { part: Part::Dependencies, title: WAY_OUT, ok: trapped.is_empty(), refuses: false, said: no_way_out_said(plan, &trapped) });
        }
        let assign = match (&plan, &fleet) {
            (Ok(plan), Ok(fleet)) => Assign::new(table, plan, fleet).map(|a| Some(Arc::new(a))).map_err(|e| (Part::Rates, said_why(e))),
            _ => Ok(None),
        };
        lines.push(match (&fleet, &assign) {
            (Err((_, e)), _) if e.is_empty() => waits(Part::Rates, FLEET),
            (Err((part, e)), _) => line(*part, FLEET, Err(e.clone())),
            (_, Err((part, e))) => line(*part, FLEET, Err(e.clone())),
            (Ok(f), Ok(_)) => {
                let cals: std::collections::BTreeSet<String> = f.units.iter().map(|u| u.calendar.to_lowercase()).collect();
                let counted: Vec<String> = f.units.iter().filter(|u| u.count != 1.0).map(|u| format!("{} ×{}", u.name, u.count)).collect();
                let counted = if counted.is_empty() { String::new() } else { format!(" ({})", counted.join(", ")) };
                let (n, c) = (f.units.len(), cals.len());
                line(Part::Equipment, FLEET, Ok(format!("{n} unit{}{counted} on {c} calendar{}; {} rates rows.", if n == 1 { "" } else { "s" }, if c == 1 { "" } else { "s" }, f.rows.len())))
            }
        });

        // The dumps, once something says what goes to them.
        let tips = s.tips.filter(|t| t.rows() > 0);
        let dumps = match (s.dumps, tips, &processes, &plan, &fleet, &calendars) {
            (Some(dumps), Some(tips), Ok((_, off, _)), Ok(plan), Ok(fleet), Ok(cals)) => {
                let tables = DumpTables { dumps, tips, releases: s.releases, processes: s.processes, strips: s.dump_strips.map(|g| g.as_ref()) };
                Some(Dumps::read(tables, table, plan, off, first_day(fleet, cals)).map(Arc::new))
            }
            _ => None,
        };
        let no_dumps = match (s.dumps, tips) {
            (Some(_), None) => Some((Part::Tips, "It has dumps and no line says what goes to them, so nothing is tipped.")),
            (None, Some(_)) => Some((Part::Dumps, "It says where waste goes and has no dumps, so nothing is tipped.")),
            _ => None,
        };

        // The trucks: with the limit on, both tables are needed; with it off, they're read once there are both.
        let roads = match (s.roads.filter(|t| t.rows() > 0), s.speeds.filter(|t| t.rows() > 0), s.ground) {
            (Some(roads), Some(speeds), Some(ground)) => Some(RoadTables { roads, speeds, ground }),
            _ => None,
        };
        let no_hauls = match (s.roads.filter(|t| t.rows() > 0), roads, s.trucks.filter(|t| t.rows() > 0)) {
            (Some(_), None, _) => Some((Part::Speeds, "It has roads and no truck speeds, so no cycle time is worked out.")),
            (Some(_), _, None) => Some((Part::Trucks, "It has roads and no trucks to go on them, so no cycle time is worked out.")),
            _ => None,
        };
        let earlier = kept.and_then(|k| k.haulage.as_ref()?.as_ref().ok()).and_then(|h| h.hauls.as_ref());
        let haulage = match (s.trucks, s.cycles.filter(|c| roads.is_none() || c.rows() > 0)) {
            (Some(trucks), cycles) if (cycles.is_some() || roads.is_some()) && (s.truck_limit || trucks.rows() > 0 && (roads.is_some() || cycles.is_some_and(|c| c.rows() > 0))) => match (&processes, &plan, &fleet, &calendars, &downtime) {
                (Ok((_, off, _)), Ok(plan), Ok(fleet), Ok(cals), Ok(down)) => {
                    let tables = TruckTables { trucks, cycles, processes: s.processes, equipment: s.equipment, dumps: s.dumps, share: s.truck_share, roads, kept: earlier };
                    let read = Haulage::read(tables, table, plan, off, fleet, cals, down, first_day(fleet, cals));
                    Some(read.map_err(|(part, e)| (part, if part == Part::Cycles { said_why(e) } else { e })).map(|h| if let Some(Ok(d)) = &dumps { h.tipping(d, plan) } else { h }).map(Arc::new))
                }
                _ => None,
            },
            (None, _) if s.truck_limit => Some(Err((Part::Trucks, "the truck limit is on and there's no trucks table: give the fleets, or switch the limit off.".into()))),
            (_, None) if s.truck_limit => Some(Err((Part::Cycles, "the truck limit is on and there's no cycles table: give the cycle times, or switch the limit off.".into()))),
            _ => None,
        };

        CheckBase { lines, processes, calendars, downtime, fleet, with_groups, groups: grouped.unwrap_or_default(), plan, looped, assign, haulage, truck_limit: s.truck_limit, dumps, no_dumps, no_hauls }
    }

    /// The check with these paths: the lines a run and the setup page read, and what a run needs when nothing refuses.
    /// `scheduled` is the table the base was made from.
    pub fn check(&self, scheduled: &Table, given: PathTables<'_>) -> Check {
        let CheckBase { processes, calendars, downtime, fleet, plan, .. } = self;
        let mut lines = self.lines.clone();
        let table = self.with_groups.as_deref().unwrap_or(scheduled);

        // The paths, read once the fleet and the plan are.
        let reach: Result<Option<Reach>, (Part, String)> = match (processes, plan, fleet, &self.assign) {
            (Ok((worked, off, _)), Ok(plan), Ok(fleet), Ok(Some(assign))) => match given.paths {
                None => Ok(Some(Reach::everywhere(table, plan, fleet, assign))),
                Some(t) => given
                    .sorts
                    .map_or_else(|| Ok(Vec::new()), |s| sorts::sorts_from_table(s).and_then(|all| sorts::named_apart(all, table)))
                    .map_err(|e| (Part::Sorts, e))
                    .and_then(|sorts| paths::paths_from_table(t, &sorts, worked, off, fleet).and_then(|rows| Reach::new(table, plan, fleet, assign, rows)?.walking(fleet, &paths::deadheads_from_table(t, fleet)?)).map_err(|e| (Part::Paths, e)))
                    .and_then(|mut reach| {
                        if reach.picks_nearest() {
                            reach.centres = given.centres.map(|of| of(plan)).unwrap_or_default();
                            if reach.centres.iter().all(Option::is_none) {
                                return Err((Part::Paths, "pick nearest needs the blocks' places in plan, and none of the table's blocks has a solid in the project".to_string()));
                            }
                        }
                        Ok(Some(reach))
                    }),
            },
            _ => Ok(None),
        };
        if let Err((part, e)) = &reach {
            lines.push(line(*part, if *part == Part::Sorts { SORTS } else { PATHS }, Err(e.clone())));
        }

        let (Ok(plan), Ok(fleet), Ok(Some(assign)), Ok(Some(reach)), Ok(cals), Ok(down)) = (plan, fleet, &self.assign, reach, calendars, downtime) else {
            // A plan the table can't give is said on the tasks line; the rest wait.
            match plan {
                Err((part, e)) if !e.is_empty() && !matches!(part, Part::Dependencies | Part::Sets | Part::Names) => lines.push(line(*part, TASKS, Err(e.clone()))),
                _ => lines.push(waits(Part::Rates, TASKS)),
            }
            return Check { lines, prepared: None, plan: plan.as_ref().ok().cloned(), looped: self.looped.clone(), groups: self.groups.clone(), capacity: Vec::new(), unit_hours: Vec::new(), rules: rule_links(plan.as_ref().ok().map(|p| &**p)) };
        };
        if plan.tasks.is_empty() {
            lines.push(line(Part::Processes, TASKS, Err("no leaf holds a quantity above zero in any process's field.".into())));
            return Check { lines, prepared: None, plan: Some(plan.clone()), looped: None, groups: self.groups.clone(), capacity: Vec::new(), unit_hours: Vec::new(), rules: rule_links(Some(plan)) };
        }

        // Every task with a unit whose path reaches it, and each task's fastest rate there.
        let units = fleet.units.len();
        let mut best = vec![0.0f64; plan.tasks.len()];
        let mut gives = vec![false; units];
        let mut on = vec![vec![false; plan.processes.len()]; units];
        for (t, task) in plan.tasks.iter().enumerate() {
            for &(u, s, k) in &reach.holders[t] {
                best[t] = best[t].max(reach.steps[u][s].fits[k].rate);
                gives[u] = true;
                on[u][task.process] = true;
            }
        }
        let mut orphans = Vec::new();
        for (p, process) in plan.processes.iter().enumerate() {
            let none: Vec<usize> = (0..plan.tasks.len()).filter(|&t| plan.tasks[t].process == p && best[t] <= 0.0).collect();
            let Some(&first) = none.first() else { continue };
            let leaf = plan.task_words(first);
            let leaf = leaf.split_once(" on ").map_or(leaf.clone(), |(_, l)| l.to_string());
            let n = none.len();
            let tasks = format!("{} task{}", amount(n as f64), if n == 1 { "" } else { "s" });
            // On a process with paths, a task a unit has a rate for but no path reaches is on no path: said where.
            let rated = none.iter().any(|&t| (0..units).any(|u| assign.fit(fleet, u, &plan.tasks[t]).is_some()));
            if reach.open[p] || !rated {
                orphans.push(format!("{}: {tasks} no unit may do, first {leaf}.", process.name));
            } else {
                let quantity: f64 = none.iter().map(|&t| plan.tasks[t].quantity).sum();
                orphans.push(format!("{}: {tasks} on no path ({}{}): {}.", process.name, amount(quantity), unit_words(plan, p), where_tasks(scheduled, plan, &none).unwrap_or(format!("first {leaf}"))));
            }
        }
        lines.push(if orphans.is_empty() {
            line(Part::Rates, TASKS, Ok(format!("{} tasks, each with a unit that may do it.", amount(plan.tasks.len() as f64))))
        } else {
            line(Part::Rates, TASKS, Err(orphans.join(" ")))
        });

        lines.push(CheckLine { part: Part::Paths, title: PATHS, ok: true, refuses: false, said: paths_said(plan, fleet, &reach, scheduled) });

        let idle: Vec<String> = (0..units).filter(|&u| !gives[u]).map(|u| fleet.units[u].name.clone()).collect();
        lines.push(CheckLine {
            part: Part::Rates,
            title: IDLE,
            ok: true,
            refuses: false,
            said: if idle.is_empty() { "every unit has work it may do.".into() } else { format!("{} would never work: no task on {} path has a rate for {}.", and(&idle), if idle.len() == 1 { "its" } else { "their" }, if idle.len() == 1 { "it" } else { "them" }) },
        });

        // Its trucks: with the limit on anything missing refuses a run; with it off it's only said.
        // With roads and no limit they still say which dump is nearest, though something else has no time.
        let place = |tasks: &[usize]| where_tasks(scheduled, plan, tasks).unwrap_or_else(|| format!("first {}", plan.task_words(tasks[0])));
        let haulage = self.haulage.as_ref().map(|h| h.clone().and_then(|h| h.missing(plan, fleet, &reach, place).map(|()| h)));
        let by_roads = self.haulage.as_ref().and_then(|h| h.as_ref().ok()).filter(|h| h.hauls.is_some());
        if let Some(h) = &haulage {
            lines.push(match h {
                Ok(h) => {
                    let limited = match (self.truck_limit, h.share) {
                        (false, _) => "The truck limit is off, so they're only counted.",
                        (true, TruckShare::Soonest) => "The trucks limit the schedule, coal first, then the waste needed soonest.",
                        (true, TruckShare::Evenly) => "The trucks limit the schedule, coal first, then waste shared evenly.",
                    };
                    let fewest = h.fewest_said(fleet).map_or_else(String::new, |s| format!(" {s}"));
                    CheckLine { part: Part::Trucks, title: TRUCKS, ok: true, refuses: self.truck_limit, said: format!("{limited} {}{fewest}", h.said(plan)) }
                }
                Err((part @ (Part::Roads | Part::Speeds), e)) => line(*part, ROADS, Err(e.clone())),
                Err((part, e)) => CheckLine { part: *part, title: TRUCKS, ok: false, refuses: self.truck_limit, said: if self.truck_limit { e.clone() } else if by_roads.is_some() { format!("{e} The truck limit is off, so a run goes ahead and doesn't count those.") } else { format!("{e} The truck limit is off, so a run goes ahead without them.") } },
            });
        }
        if let Some((ok, said)) = by_roads.and_then(|h| h.roads_said(plan, self.dumps.as_ref().and_then(|d| d.as_deref().ok()), place)) {
            lines.push(CheckLine { part: Part::Roads, title: ROADS, ok, refuses: false, said });
        } else if let Some((part, said)) = self.no_hauls {
            lines.push(CheckLine { part, title: ROADS, ok: false, refuses: false, said: said.into() });
        }

        // Its dumps: once something goes to them, whatever doesn't read refuses a run.
        match (&self.dumps, self.no_dumps) {
            (Some(Ok(d)), _) => lines.push(line(Part::Dumps, DUMPS, Ok(d.said(plan)))),
            (Some(Err((part, e))), _) => lines.push(line(*part, DUMPS, Err(e.clone()))),
            (None, Some((part, said))) => lines.push(CheckLine { part, title: DUMPS, ok: true, refuses: false, said: said.into() }),
            (None, None) => {}
        }

        // Each unit's clock from the schedule's start.
        let start = first_day(fleet, cals);
        let clocks: Vec<UnitClock> = fleet.units.iter().map(|u| UnitClock::new(start, cals.named(&u.calendar).expect("read with its calendar"), &own(down, u), u.arrives, u.leaves, u.count)).collect();

        // Capacity: each process's hours of work at the fastest unit that may do each task, against its units' operating
        // hours in the first year.
        let year = 24.0 * 365.0;
        let mut cap = Vec::new();
        let mut capacity = Vec::new();
        let mut shared = false;
        for (p, process) in plan.processes.iter().enumerate() {
            let work: f64 = (0..plan.tasks.len()).filter(|&t| plan.tasks[t].process == p && best[t] > 0.0).map(|t| plan.tasks[t].quantity / best[t]).sum();
            let who: Vec<usize> = (0..units).filter(|&u| on[u][p]).collect();
            shared |= who.iter().any(|&u| on[u].iter().filter(|x| **x).count() > 1);
            let hours: f64 = who.iter().map(|&u| clocks[u].op_at(year)).sum();
            let names: Vec<String> = who.iter().map(|&u| fleet.units[u].name.clone()).collect();
            capacity.push(Capacity { process: process.name.clone(), work, units: names.clone(), hours });
            cap.push(if who.is_empty() {
                format!("{}: {} h of work and no unit.", process.name, amount(work))
            } else {
                format!("{}: {} h of work; {} give{} {} h in the first year.", process.name, amount(work), and(&names), if names.len() == 1 { "s" } else { "" }, amount(hours))
            });
        }
        if shared {
            cap.push("A unit on two processes is counted in each.".into());
        }
        lines.push(CheckLine { part: Part::Rates, title: CAPACITY, ok: true, refuses: false, said: cap.join(" ") });

        let unit_hours = fleet.units.iter().zip(&clocks).map(|(u, c)| (u.name.clone(), c.op_at(year))).collect();
        let prepared = Prepared { plan: plan.clone(), fleet: fleet.clone(), assign: assign.clone(), reach, line: Timeline { start }, clocks, trucks_read: self.haulage.as_ref().and_then(|h| h.as_ref().ok().cloned()), haulage: haulage.and_then(Result::ok).or_else(|| by_roads.filter(|_| !self.truck_limit).cloned()), truck_limit: self.truck_limit, dumps: self.dumps.as_ref().and_then(|d| d.as_ref().ok().cloned()) };
        let rules = rule_links(Some(&prepared.plan));
        Check { lines, plan: Some(prepared.plan.clone()), prepared: Some(prepared), looped: None, groups: self.groups.clone(), capacity, unit_hours, rules }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inputs::tests::{table, text};
    use crate::tasks::tests::strip_table;
    use zd_core::TableColumn;

    fn processes(coal_field: &str) -> Table {
        table(vec![
            text("process", &["Waste dig", "Coal dig", "Charge"]),
            TableColumn::number("order", "", vec![Some(1.0), Some(2.0), Some(0.0)]),
            text("field", &["Scheduled\\Waste\\volume", coal_field, ""]),
            text("on", &["", "", "no"]),
        ])
    }

    fn rates(coal_where: &str) -> Table {
        table(vec![
            text("unit", &["PC5500", "LD1", "DR1"]),
            text("process", &["Waste dig", "Coal dig", "Waste dig"]),
            text("where", &["", coal_where, "strip: 9"]),
            TableColumn::number("rate", "", vec![Some(1000.0), Some(500.0), Some(100.0)]),
        ])
    }

    fn equipment() -> Table {
        table(vec![text("unit", &["EX1", "EX2", "LD1", "DR1"]), text("class", &["PC5500", "PC5500", "", ""]), text("calendar", &["Fleet", "Fleet", "Fleet", "Fleet"])])
    }

    fn calendars() -> Table {
        table(vec![text("calendar", &["Fleet"]), text("from", &["2027-01-01"]), TableColumn::number("hours", "", vec![Some(20.0)]), text("availability", &["50"])])
    }

    fn downtime(who: &str) -> Table {
        table(vec![text("who", &[who]), text("from", &["2027-12-25"]), text("to", &["2027-12-25"])])
    }

    /// Two strips of three blocks: 12 leaves, waste and coal on each, 24 tasks. The loader may only load strip 1, so
    /// strip 2's six coal tasks have no unit; with no where they all have one. Capacity: 120,000 BCM at 1,000 BCM/h is
    /// 120 h of work; EX1 and EX2 give 2 × 365 × 20 × 50 % = 7,300 h (less Christmas Day, 10 h each: 7,280).
    #[test]
    fn the_check_says_what_stops_a_run_and_what_it_only_notes() {
        let t = strip_table(2, 3);
        let (p, r, e, c, d) = (processes("Scheduled\\Coal\\tonnes"), rates("strip: 1"), equipment(), calendars(), downtime("Fleet"));
        let s = SetupTables { table: &t, processes: &p, rates: &r, paths: None, sorts: None, equipment: Some(&e), calendars: &c, downtime: Some(&d), dependencies: None, sets: None, names: None, groups: None, places: None, params: None, trucks: None, cycles: None, truck_limit: false, truck_share: Default::default(), dumps: None, tips: None, releases: None, roads: None, speeds: None, ground: None, strips: None, dump_strips: None };
        let check = check(s);
        let said = |title: &str| check.lines.iter().find(|l| l.title == title).unwrap().clone();
        assert!(said("Every process is linked to a field").said.ends_with("(Charge switched off)"));
        assert!(said("Calendars and downtime read").ok);
        let tasks = said("Every task has a unit that may do it");
        assert!(!tasks.ok && tasks.said == "Coal dig: 6 tasks no unit may do, first 2 › B1 › U.", "{}", tasks.said);
        let idle = said("Units no row gives a task");
        assert!(idle.ok && !idle.refuses && idle.said.starts_with("DR1 would never work"), "{}", idle.said);
        assert!(said("Capacity, the first year").said.starts_with("Waste dig: 120 h of work; EX1 and EX2 give 7,280 h in the first year."), "{}", said("Capacity, the first year").said);
        assert!(!check.ready());
        assert!(check.refusal().starts_with("Every task has a unit that may do it: Coal dig: 6 tasks"));

        let r = rates("");
        let check = super::check(SetupTables { rates: &r, ..s });
        assert!(check.ready(), "{}", check.refusal());
        assert!(check.prepared.is_some());
    }

    #[test]
    fn a_process_not_linked_or_a_stray_name_is_said_and_the_rest_wait() {
        let t = strip_table(1, 2);
        let (p, r, e, c, d) = (processes(""), rates(""), equipment(), calendars(), downtime("Fleet"));
        let check = check(SetupTables { table: &t, processes: &p, rates: &r, paths: None, sorts: None, equipment: Some(&e), calendars: &c, downtime: Some(&d), dependencies: None, sets: None, names: None, groups: None, places: None, params: None, trucks: None, cycles: None, truck_limit: false, truck_share: Default::default(), dumps: None, tips: None, releases: None, roads: None, speeds: None, ground: None, strips: None, dump_strips: None });
        assert_eq!(check.lines[0].said, "Coal dig isn't linked to a field.");
        assert!(check.lines.iter().skip(2).all(|l| l.said == "waits for the lines above"));
        assert!(check.prepared.is_none());

        let (p, d) = (processes("Scheduled\\Coal\\tonnes"), downtime("Fleeet"));
        let check = super::check(SetupTables { table: &t, processes: &p, rates: &r, paths: None, sorts: None, equipment: Some(&e), calendars: &c, downtime: Some(&d), dependencies: None, sets: None, names: None, groups: None, places: None, params: None, trucks: None, cycles: None, truck_limit: false, truck_share: Default::default(), dumps: None, tips: None, releases: None, roads: None, speeds: None, ground: None, strips: None, dump_strips: None });
        assert_eq!((check.lines[1].part, check.lines[1].said.as_str()), (Part::Downtime, "downtime names Fleeet, no calendar, class or unit."));
        let p = processes("Seam");
        let check = super::check(SetupTables { table: &t, processes: &p, rates: &r, paths: None, sorts: None, equipment: Some(&e), calendars: &c, downtime: None, dependencies: None, sets: None, names: None, groups: None, places: None, params: None, trucks: None, cycles: None, truck_limit: false, truck_share: Default::default(), dumps: None, tips: None, releases: None, roads: None, speeds: None, ground: None, strips: None, dump_strips: None });
        assert_eq!(check.lines[0].said, "Coal dig: Seam holds words, not quantities.");
    }
}
