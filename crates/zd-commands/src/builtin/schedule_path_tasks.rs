//! A unit's path written out task by task (decision 0133, decisions 6, 7 and 9): a line's tasks, or the whole path's, in
//! the order the unit goes after them, in runs, each with what it was sorted by and the dates it was dug in the last run,
//! which are said to be out of date once a path it ran on has changed; a line with another order, for a sort to be seen
//! before it's saved; and how many tasks each group of a grouping would take, before that is.

use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Body, ColumnValues, Object, ObjectId, Project, Schedule, Table};
use zd_sched::paths::{Mark, directed};
use zd_sched::{Plan, Reach, Step};

use super::schedule::{PATHS_RAN_ATTRIBUTE, SCHEDULE_ATTRIBUTE, SETUP_RAN_ATTRIBUTE, share_of};
use super::schedule_held::SetupCache;
use super::schedule_path_edits::words_table;
use super::schedule_results::output_of;
use super::schedule_setup::{checked_setup, ran_on};
use super::schedule_tree::names_parameter_table;

/// A path written out: the tasks of a unit's line, or of its whole path, in the order it goes after them.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathTasksView {
    pub tasks: usize,
    pub quantity: f64,
    pub hours: f64,
    /// The process's unit, where the tasks are all of one.
    pub unit: String,
    /// The levels below those every leaf shares, which a task's words are of.
    pub levels: Vec<String>,
    /// What the line goes by besides its levels, a column each, with its unit.
    pub by: Vec<(String, String)>,
    /// None where the tasks go one here and one there.
    pub runs: Vec<PathRunView>,
    /// The first of its tasks, as many as were asked for.
    pub rows: Vec<PathTaskView>,
    /// Whether the schedule has run, how many of the tasks that run dug, and why its dates may not be this path's: none
    /// while nothing they hang on has changed since.
    pub ran: bool,
    pub dug: usize,
    pub stale: Option<String>,
}

/// Tasks one after another in a group of a line, or on one strip where it has no groups.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathRunView {
    pub name: String,
    pub line: f64,
    /// Its first task's place in what's written out, from 0.
    pub start: usize,
    pub tasks: usize,
    pub quantity: f64,
    pub hours: f64,
    /// What its group was put in order by, where it was.
    pub total: Option<f64>,
    /// How many of its tasks the last run dug, from the first one's start to the last one's finish.
    pub dug: usize,
    pub from: String,
    pub to: String,
}

/// What a task was sorted by: a number, or its group's or field's word.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(untagged)]
pub enum SortedBy {
    Number(f64),
    Word(String),
    Nothing,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PathTaskView {
    pub line: f64,
    pub words: Vec<String>,
    pub process: String,
    pub quantity: f64,
    pub hours: f64,
    pub by: Vec<SortedBy>,
    /// Its leaves' solids.
    pub solids: Vec<String>,
    /// When the last run dug it, and which unit did; none where it wasn't dug.
    pub dug: Option<TaskDugView>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TaskDugView {
    pub unit: String,
    pub start: String,
    pub finish: String,
}

/// An order not saved yet, for a sort to be seen before it is: tried on a line in place of its own, or on all of a
/// process's tasks where no line is named.
#[derive(Debug, Clone, Deserialize)]
pub struct TriedOrder {
    pub process: String,
    pub order: String,
}

/// The tasks the last run dug, by process and place, as its output has them.
pub(super) struct Dug<'a> {
    units: &'a [Option<String>],
    starts: &'a [Option<String>],
    finishes: &'a [Option<String>],
    hours: [&'a [Option<f64>]; 2],
    /// Each task's rows: a waste task has one for every dump block it went to (0139).
    row_of: HashMap<u64, [usize; 2]>,
    /// Each row's task, as `row_of` has it.
    keys: Vec<u64>,
}

fn key_of<'w>(process: &str, words: impl Iterator<Item = &'w str>) -> u64 {
    let mut h = DefaultHasher::new();
    process.hash(&mut h);
    words.for_each(|w| w.hash(&mut h));
    h.finish()
}

impl<'a> Dug<'a> {
    pub(super) fn read(output: &'a Table, plan: &Plan) -> Option<Dug<'a>> {
        let words = |name: &str| match output.column(name).map(|c| &c.values) {
            Some(ColumnValues::Text(v)) => Some(v.as_slice()),
            _ => None,
        };
        let numbers = |name: &str| match output.column(name).map(|c| &c.values) {
            Some(ColumnValues::Number(v)) => Some(v.as_slice()),
            _ => None,
        };
        let processes = words("Process")?;
        let levels = plan.levels.iter().map(|l| words(&zd_sched::periods::level_column_in(output, l))).collect::<Option<Vec<_>>>()?;
        let said = |w: &'a Option<String>| w.as_deref().unwrap_or_default();
        let hours = [numbers("Start hour")?, numbers("Finish hour")?];
        let mut row_of: HashMap<u64, [usize; 2]> = HashMap::with_capacity(output.rows());
        let mut keys = Vec::with_capacity(output.rows());
        for r in 0..output.rows() {
            let key = key_of(said(&processes[r]), levels.iter().map(|l| said(&l[r])));
            keys.push(key);
            let ends = row_of.entry(key).or_insert([r, r]);
            if hours[0][r] < hours[0][ends[0]] {
                ends[0] = r;
            }
            if hours[1][r] >= hours[1][ends[1]] {
                ends[1] = r;
            }
        }
        Some(Dug { units: words("Unit")?, starts: words("Start")?, finishes: words("Finish")?, hours, row_of, keys })
    }

    /// The clock hour each of the plan's tasks was finished; none for one not dug, or dug only in part. `output` is what it
    /// was read from.
    pub(super) fn finished(&self, output: &Table, plan: &Plan) -> Vec<Option<f64>> {
        let mut done = vec![0.0; output.rows()];
        let quantity = super::schedule_dumps::done_of(output);
        (0..output.rows()).for_each(|r| done[self.of_row(r)[0]] += quantity[r]);
        let whole = |rows: &[usize; 2], t: usize| done[rows[0]] >= plan.tasks[t].quantity * (1.0 - 1e-9);
        (0..plan.tasks.len()).map(|t| self.rows(plan, t).filter(|rows| whole(rows, t)).and_then(|rows| self.hours[1][rows[1]])).collect()
    }

    /// The rows a task was started and finished on.
    pub(super) fn rows(&self, plan: &Plan, task: usize) -> Option<[usize; 2]> {
        let tk = &plan.tasks[task];
        let process = &plan.processes[tk.process].name;
        let key = match tk.parts.as_slice() {
            [_] => key_of(process, plan.words[tk.row].iter().map(String::as_str)),
            _ => {
                let words: Vec<String> = (0..plan.levels.len()).map(|lv| plan.level_word(task, lv)).collect();
                key_of(process, words.iter().map(String::as_str))
            }
        };
        self.row_of.get(&key).copied()
    }

    /// The same of the task a row is a piece of.
    pub(super) fn of_row(&self, row: usize) -> [usize; 2] {
        self.row_of[&self.keys[row]]
    }

    fn said(&self, [first, last]: [usize; 2]) -> TaskDugView {
        let of = |v: &[Option<String>], row: usize| v[row].clone().unwrap_or_default();
        TaskDugView { unit: of(self.units, first), start: of(self.starts, first), finish: of(self.finishes, last) }
    }
}

/// Everything else a schedule's dates hang on besides its table and its paths, with a mark of what each says: its
/// processes, units, rates, calendars, downtime and dependencies, the groups the rates, cycle times and dependencies name (another
/// made for a path is the path's), the parameter tables any of them reads, and what the table's own formulas read.
fn setup_marks<'a>(project: &'a Project, s: &Schedule) -> Vec<(&'a Object, String)> {
    let parts: Vec<(&str, &Object, &Table)> = s
        .parts()
        .into_iter()
        .filter(|(part, _)| !["table", "paths", "sorts", "periods", "fields"].contains(part) && !zd_core::BLEND_PARTS.contains(part) && !zd_core::COST_PARTS.contains(part) && !zd_core::CASE_PARTS.contains(part) && !zd_core::REPORT_PARTS.contains(part))
        .filter_map(|(part, id)| project.object(id).and_then(|o| if let Body::Table(t) = &o.body { Some((part, &**o, &**t)) } else { None }))
        .collect();
    let said: Vec<(Vec<String>, Vec<Vec<String>>)> = parts.iter().map(|(.., t)| words_table(t)).collect();
    let rules: String = parts.iter().zip(&said).filter(|((part, ..), _)| ["rates", "dependencies", "cycles", "tips", "releases"].contains(part)).flat_map(|(_, (_, rows))| rows.iter().flatten()).flat_map(|w| [w.to_lowercase(), "\n".into()]).collect();
    let mut out: Vec<(&Object, String)> = Vec::new();
    for ((part, o, t), (columns, rows)) in parts.iter().zip(&said) {
        let grouping = (*part == "groups").then(|| columns.iter().position(|c| c.eq_ignore_ascii_case("grouping"))).flatten();
        let mut mark = Mark::default();
        columns.iter().for_each(|c| mark.word(c));
        for row in rows.iter().filter(|r| grouping.is_none_or(|g| rules.contains(&r[g].trim().to_lowercase()))) {
            row.iter().for_each(|w| mark.word(w));
        }
        // The same trucks limiting it or only counted are two schedules (0136).
        if *part == "trucks" {
            mark.word(if s.truck_limit { "limit" } else { "count" });
            // Shared evenly is what a run was before there was a choice, so it says no more than one did then.
            if s.truck_limit && share_of(s) == zd_sched::TruckShare::Soonest {
                mark.word("soonest");
            }
        }
        t.calculated.iter().for_each(|c| (mark.word(&c.name), mark.word(&c.script)).0);
        out.push((o, mark.hex()));
    }
    let formulas = s.table.and_then(|id| project.object(id)).and_then(|o| if let Body::Table(t) = &o.body { Some(&t.calculated) } else { None });
    let of_columns = |t: &Table| t.calculated.iter().flat_map(|c| c.parameters.iter().chain(&c.scripts).chain(&c.lookups)).copied().collect::<Vec<_>>();
    // What the table's formulas read, then the setup's own, typed in its cells or calculated, and what the tables they look up
    // read in turn (0155).
    let mut look: Vec<ObjectId> = formulas.into_iter().flatten().flat_map(|c| c.parameters.iter().chain(&c.scripts).chain(&c.lookups)).copied().collect();
    look.extend(parts.iter().flat_map(|(.., t)| of_columns(t).into_iter().chain(crate::setup_numbers::reads(project, t))));
    let mut read: BTreeSet<ObjectId> = BTreeSet::new();
    while let Some(id) = look.pop() {
        if let (true, Some(Body::Table(t))) = (read.insert(id), project.object(id).map(|o| &o.body)) {
            look.extend(of_columns(t));
        }
    }
    // The strings its roads name (0139): moved, and every haul on them is another.
    let roads: Vec<String> = parts.iter().filter(|(part, ..)| *part == "roads").flat_map(|(.., t)| zd_sched::roads::road_names(t)).collect();
    for o in project.objects() {
        let said = match &o.body {
            Body::String(p) if roads.iter().any(|r| r.eq_ignore_ascii_case(o.name.trim())) => Ok(format!("{:?}", (p.closed, &p.vertices))),
            Body::ParameterTable(p) if read.contains(&o.id) || parts.iter().any(|(_, x, _)| names_parameter_table(&x.body, o.id, &o.name)) => serde_json::to_string(&**p),
            Body::Script(x) if read.contains(&o.id) => serde_json::to_string(&**x),
            // A table looked up, but one of the schedule's own, said above, or what its runs write.
            Body::Table(t) if read.contains(&o.id) && s.table != Some(o.id) && !parts.iter().any(|(_, x, _)| x.id == o.id) && !o.attributes.contains_key(SCHEDULE_ATTRIBUTE) => {
                out.push((o, values_mark(t)));
                continue;
            }
            _ => continue,
        };
        let mut mark = Mark::default();
        mark.word(&said.unwrap_or_default());
        out.push((o, mark.hex()));
    }
    out
}

/// A mark of a table's values and its formulas: its numbers by their bits, as one looked up may be as long as the reserves.
fn values_mark(t: &Table) -> String {
    let mut mark = Mark::default();
    for c in &t.columns {
        mark.word(&c.name);
        match &c.values {
            zd_core::ColumnValues::Number(v) => v.iter().for_each(|x| mark.add(x.map_or(u64::MAX, f64::to_bits))),
            zd_core::ColumnValues::Text(v) => v.iter().for_each(|w| mark.word(w.as_deref().unwrap_or_default())),
        }
    }
    t.calculated.iter().for_each(|c| (mark.word(&c.name), mark.word(&c.script)).0);
    mark.hex()
}

/// The same as a run's output keeps it: a line a table, its id and its mark.
pub(crate) fn setup_ran(project: &Project, s: &Schedule) -> String {
    setup_marks(project, s).into_iter().map(|(o, m)| format!("{}\t{m}", o.id)).collect::<Vec<_>>().join("\n")
}

/// Something a run's dates hang on that has changed since.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunChange {
    /// The table, or the scenario whose setup it is; none where it's gone or the run says nothing of it.
    pub id: Option<ObjectId>,
    /// In a planner's words: `Base rates has changed since`.
    pub said: String,
}

/// What a run's dates hang on that has changed since, in words: the paths as it read them (`unit`'s own first), then its
/// table, then the rest of its setup. None where they're all still what it dug by.
pub(crate) fn changed_since(project: &Project, schedule: &Object, output: &Object, table: &Object, reach: &Reach, units: &[String], u: usize) -> Option<String> {
    changes_since(project, schedule, output, Some(table), Some((reach, units, Some(u)))).into_iter().next().map(|c| c.said)
}

/// Every one of them. `paths` are the paths as the setup reads them now, with the units and the one asked about, if one is; none
/// where it doesn't read, which is a change too.
pub(crate) fn changes_since(project: &Project, schedule: &Object, output: &Object, table: Option<&Object>, paths: Option<(&Reach, &[String], Option<usize>)>) -> Vec<RunChange> {
    let kept = |name: &str| match output.attributes.get(name) {
        Some(AttrValue::Text(w)) => Some(w.lines().filter_map(|l| l.split_once('\t')).collect::<Vec<(&str, &str)>>()),
        _ => None,
    };
    let own = |said: String| RunChange { id: Some(schedule.id), said };
    let (Some(ran), Some(setup)) = (kept(PATHS_RAN_ATTRIBUTE), kept(SETUP_RAN_ATTRIBUTE)) else {
        return vec![RunChange { id: None, said: "this run is from before the app kept what it dug by".into() }];
    };
    let mut out = Vec::new();
    let Body::Schedule(s) = &schedule.body else { return out };
    if let Some((reach, units, u)) = paths {
        let (ran, now) = (ran.into_iter().collect::<HashMap<_, _>>(), reach.path_marks());
        let changed: Vec<usize> = (0..units.len()).filter(|&k| ran.get(units[k].as_str()) != Some(&now[k].as_str())).collect();
        let path = |said: String| RunChange { id: s.paths, said };
        match changed.as_slice() {
            [] => {}
            _ if let Some(u) = u.filter(|u| changed.contains(u)) => out.push(path(format!("{}'s path has changed since", units[u]))),
            [k] => out.push(path(format!("{}'s path has changed since", units[*k]))),
            [k, rest @ ..] => out.push(path(format!("the paths of {} and {} other unit{} have changed since", units[*k], rest.len(), if rest.len() == 1 { "" } else { "s" }))),
        }
    }
    if let Some(table) = table
        && ran_on(&output.attributes).is_some_and(|(id, revision)| id != table.id.to_string() || !table.reads_as_at(revision))
    {
        out.push(RunChange { id: Some(table.id), said: format!("{} has changed since", table.name) });
    }
    let marks = setup_marks(project, s);
    // A table, parameter table or script the run said nothing of is newly read: what reads it is said where that's a change to
    // the run, and a new formula on the table scheduled is none (0156).
    let said_of = |o: &Object| setup.iter().any(|(id, _)| *id == o.id.to_string()) || s.parts().iter().any(|(_, id)| *id == o.id) || !matches!(o.body, Body::Table(_) | Body::ParameterTable(_) | Body::Script(_));
    for (o, _) in marks.iter().filter(|(o, m)| !setup.contains(&(o.id.to_string().as_str(), m.as_str())) && said_of(o)) {
        out.push(RunChange { id: Some(o.id), said: format!("{} has changed since", o.name) });
    }
    // One it read that it doesn't now: put aside for another, or deleted.
    let gone = |id: &str| !marks.iter().any(|(o, _)| o.id.to_string() == id);
    if setup.iter().any(|(id, _)| gone(id)) {
        out.push(own(format!("{}'s setup has changed since", schedule.name)));
    }
    if paths.is_none() && out.is_empty() {
        out.push(own(format!("{}'s setup has changed since: it doesn't read as it is now", schedule.name)));
    }
    out
}

/// What each unit's path came to in a run, for its output to keep: a line a unit, its name and its path's mark.
pub(crate) fn paths_ran(units: &[String], reach: &Reach) -> String {
    units.iter().zip(reach.path_marks()).map(|(u, m)| format!("{u}\t{m}")).collect::<Vec<_>>().join("\n")
}

/// A unit's line written out (`row`, any of its rows in the Paths table, from 1), or its whole path where none is named;
/// `tried` puts another order in place of the line's own. Refused while the check doesn't pass, for a unit the equipment
/// hasn't, and for an order naming something the table hasn't.
pub fn schedule_path_tasks(held: &SetupCache, project: &Project, id: ObjectId, unit: &str, row: Option<usize>, tried: Option<&TriedOrder>, most: usize) -> Result<PathTasksView, String> {
    let (o, table_object, t, ready) = checked_setup(held, project, id)?;
    let (plan, fleet) = (&ready.plan, &ready.fleet);
    let u = fleet.units.iter().position(|x| x.name.eq_ignore_ascii_case(unit.trim())).ok_or_else(|| format!("{} has no unit {unit}", o.name))?;

    // The table with what the order names on it: its calculated columns worked out, its groupings.
    let orders: Vec<String> = match tried {
        Some(line) => line.order.split(',').map(str::trim).filter(|w| !w.is_empty()).map(str::to_string).collect(),
        None => ready.reach.rows.iter().filter(|r| Some(r.row) == row).flat_map(|r| r.order.clone()).collect(),
    };
    let names: Vec<String> = orders.iter().map(|w| directed(w).0).collect();
    let grouped = (tried.is_some() || !names.is_empty()).then(|| {
        let calculated = names.iter().flat_map(|n| n.split(" / ")).any(|n| t.calculated.iter().any(|c| c.name.eq_ignore_ascii_case(n.trim())));
        if tried.is_some() || calculated { plan.groups.on(&held.worked_out(&t, project)) } else { plan.groups.on(&t) }
    });

    let (reach, row) = match (tried, &grouped) {
        (Some(line), Some(on)) => {
            let process = plan.processes.iter().position(|p| p.name.eq_ignore_ascii_case(line.process.trim())).ok_or_else(|| format!("{} has no process {}", o.name, line.process))?;
            let mut rows = ready.reach.rows.clone();
            let at = row.and_then(|n| rows.iter().find(|r| r.row == n)).map(|r| (r.who.clone(), r.line));
            match &at {
                Some((who, line)) => rows.iter_mut().filter(|r| r.who.eq_ignore_ascii_case(who) && r.line == *line).for_each(|r| (r.order, r.order_from) = (orders.clone(), Vec::new())),
                None => rows = vec![zd_sched::PathRow { row: 1, who: fleet.units[u].name.clone(), line: 1.0, process, order: orders.clone(), advance: true, ..Default::default() }],
            }
            let reach = Reach::of_unit(on, plan, fleet, &ready.assign, rows, u).map_err(|e| e.split_once(": ").filter(|(at, _)| at.starts_with("paths row")).map_or(e.clone(), |(_, why)| why.to_string()))?;
            (Some(reach), at.map_or(Some(1), |_| row))
        }
        _ => (None, row),
    };
    let reach = reach.as_ref().unwrap_or(&ready.reach);
    let steps: Vec<&Step> = reach.steps[u].iter().filter(|s| row.is_none_or(|r| s.rows.contains(&r))).collect();

    let shared = (0..plan.levels.len().saturating_sub(1)).take_while(|&lv| plan.words.iter().all(|w| w[lv] == plan.words[0][lv])).count();
    let mut out = PathTasksView { levels: plan.levels[shared..].to_vec(), ..PathTasksView::default() };

    // What the line shown goes by; a whole path's lines each go by their own, so it lists none.
    struct By<'t> {
        name: String,
        values: Vec<Option<f64>>,
        words: Option<&'t [Option<String>]>,
    }
    let column = |on: &'_ Table, name: &str| on.columns.iter().position(|c| c.name.eq_ignore_ascii_case(name));
    let mut by: Vec<By> = Vec::new();
    if let (Some(n), Some(on)) = (row, &grouped)
        && let Some(r) = reach.rows.iter().find(|r| r.row == n)
    {
        let field = &plan.processes[r.process].field;
        for name in names.iter().filter(|n| !n.eq_ignore_ascii_case(field) && !plan.levels.iter().any(|l| l.eq_ignore_ascii_case(n))) {
            let Some(values) = zd_sched::paths::order_values(on, plan, name) else { continue };
            let c = column(on, name).map(|k| &on.columns[k]);
            out.by.push((name.clone(), c.map(|c| c.unit.clone()).unwrap_or_default()));
            by.push(By { name: name.clone(), values, words: c.and_then(|c| if let ColumnValues::Text(v) = &c.values { Some(v.as_slice()) } else { None }) });
        }
    }
    debug_assert!(by.iter().zip(&out.by).all(|(a, b)| a.name == b.0));

    let output = tried.is_none().then(|| output_of(project, &o.name)).flatten();
    let dug = output.and_then(|(_, t)| Dug::read(t, plan));
    if let (Some((x, _)), true) = (output, dug.is_some()) {
        let units: Vec<String> = fleet.units.iter().map(|u| u.name.clone()).collect();
        (out.ran, out.stale) = (true, changed_since(project, o, x, table_object, &ready.reach, &units, u));
    }

    let mut leaves: Vec<Vec<usize>> = Vec::new();
    let mut units = BTreeSet::new();
    // Each run's first and last output rows, by hour.
    let mut ends: Vec<Option<[usize; 2]>> = Vec::new();
    for step in steps {
        let pieces = step.pieces.iter().any(|p| !p.name.is_empty());
        let mut last: Option<(usize, &str)> = None;
        for (k, &task) in step.tasks.iter().enumerate() {
            // A line shows what its own rows put on it, as the path counts it; a process open to every unit is the path's.
            if row.is_some() && step.from[k].is_none() {
                continue;
            }
            let tk = &plan.tasks[task];
            let hours = tk.quantity / step.fits[k].rate;
            let piece = pieces.then(|| (step.piece_of[k], &step.pieces[step.piece_of[k]])).filter(|(_, p)| !p.name.is_empty());
            let key = piece.map_or((usize::MAX, plan.words[tk.row][shared].as_str()), |(i, p)| (i, p.name.as_str()));
            if last != Some(key) {
                out.runs.push(PathRunView { name: key.1.to_string(), line: step.line, start: out.tasks, total: piece.and_then(|(_, p)| p.total), ..PathRunView::default() });
                ends.push(None);
                last = Some(key);
            }
            let run = out.runs.last_mut().expect("a run begun");
            (run.tasks, run.quantity, run.hours) = (run.tasks + 1, run.quantity + tk.quantity, run.hours + hours);
            (out.tasks, out.quantity, out.hours) = (out.tasks + 1, out.quantity + tk.quantity, out.hours + hours);
            units.insert(tk.process);
            let at = dug.as_ref().and_then(|d| d.rows(plan, task).map(|r| (d, r)));
            if let Some((d, r)) = at {
                (run.dug, out.dug) = (run.dug + 1, out.dug + 1);
                let end = ends.last_mut().expect("a run's").get_or_insert(r);
                if d.hours[0][r[0]] < d.hours[0][end[0]] {
                    end[0] = r[0];
                }
                if d.hours[1][r[1]] > d.hours[1][end[1]] {
                    end[1] = r[1];
                }
            }
            if out.rows.len() < most {
                let sorted = by.iter().map(|b| match b.words {
                    Some(w) => w[tk.row].clone().filter(|w| !w.is_empty()).map_or(SortedBy::Nothing, SortedBy::Word),
                    None => b.values[tk.row].map_or(SortedBy::Nothing, SortedBy::Number),
                });
                leaves.push(tk.parts.iter().map(|p| p.0).collect());
                out.rows.push(PathTaskView {
                    line: step.line,
                    words: (shared..plan.levels.len()).map(|lv| plan.level_word(task, lv)).collect(),
                    process: plan.processes[tk.process].name.clone(),
                    quantity: tk.quantity,
                    hours,
                    by: sorted.collect(),
                    solids: Vec::new(),
                    dug: at.map(|(d, r)| d.said(r)),
                });
            }
        }
    }
    if let Some(d) = &dug {
        for (run, end) in out.runs.iter_mut().zip(&ends) {
            if let Some([a, b]) = end {
                (run.from, run.to) = (d.starts[*a].clone().unwrap_or_default(), d.finishes[*b].clone().unwrap_or_default());
            }
        }
    }
    // Sorted task by task, a run is a task or two and says nothing the rows don't.
    if out.runs.len() * 3 > out.tasks * 2 {
        out.runs.clear();
    }
    if let (Some(&p), 1) = (units.first(), units.len()) {
        out.unit = plan.units[p].clone();
    }
    let mut of: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, l) in leaves.iter().enumerate() {
        l.iter().for_each(|&leaf| of.entry(leaf).or_default().push(k));
    }
    for solid in held.solid_leaves(project, table_object, &t, plan).iter() {
        for &k in of.get(&solid.leaf).into_iter().flatten() {
            out.rows[k].solids.push(solid.id.clone());
        }
    }
    Ok(out)
}

/// How many of a process's tasks each of these places takes, read top down, the first that keeps a task having it, and
/// how many none does: a grouping seen before it's saved. Refused for a place that doesn't read, naming which.
pub fn schedule_split(held: &SetupCache, project: &Project, id: ObjectId, process: &str, places: &[String]) -> Result<(Vec<usize>, usize), String> {
    let (o, _, t, ready) = checked_setup(held, project, id)?;
    let plan = &ready.plan;
    let p = plan.processes.iter().position(|x| x.name.eq_ignore_ascii_case(process.trim())).ok_or_else(|| format!("{} has no process {process}", o.name))?;
    let t: &Table = &plan.groups.on(&held.worked_out(&t, project));
    let mut first = vec![usize::MAX; t.rows()];
    for (k, place) in places.iter().enumerate() {
        let when = zd_core::filter_from_words(place).map_err(|e| format!("group {}: {e}", k + 1))?;
        for r in zd_core::leaves::rows_fitting(t, &when) {
            first[r] = first[r].min(k);
        }
    }
    let (mut takes, mut none) = (vec![0; places.len()], 0);
    for tk in plan.tasks.iter().filter(|k| k.process == p) {
        match takes.get_mut(first[tk.row]) {
            Some(n) => *n += 1,
            None => none += 1,
        }
    }
    Ok((takes, none))
}
