//! Equipment paths in the commands (decision 0130, S5): `schedule.paths_from_rates` turns a schedule's rates priorities
//! into path lines (run on open for a schedule made before paths, and on asking), `schedule.add_to_path` writes picked
//! blocks as a line of a unit's path, and [`schedule_paths`] says what each line, unit and process covers.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Body, Change, INPUT_COLUMN, ObjectId, ObjectKind, Project, Table};

use super::schedule::SCHEDULES_LAYER;
use super::schedule_held::SetupCache;
use super::schedule_setup::{SETUP_PARTS, checked_setup, checked_setup_with, owned_by, part_rows_written, setup_table, table_object, words_of};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The columns a Paths table is written with, as words.
fn path_columns() -> Vec<String> {
    SETUP_PARTS.iter().find(|(k, _)| *k == "paths").expect("a paths part").1.iter().map(|c| c.trim_end_matches('#').to_string()).collect()
}

/// Whether a schedule was made before paths (0130 S5): it reads rates and has no Paths part. What
/// `schedule.paths_from_rates` brings up as the project opens.
pub fn paths_older(project: &Project, id: ObjectId) -> bool {
    matches!(project.object(id).map(|o| &o.body), Some(Body::Schedule(s)) if s.paths.is_none() && s.rates.is_some())
}

/// A table's written columns and its rows as words, calculated columns and the input column left out.
fn words_table(t: &Table) -> (Vec<String>, Vec<Vec<String>>) {
    let columns: Vec<String> = t.columns.iter().filter(|c| c.name != INPUT_COLUMN && !t.calculated.iter().any(|k| k.name == c.name)).map(|c| c.name.clone()).collect();
    let rows = (0..t.rows()).map(|r| columns.iter().map(|c| t.column(c).map(|k| words_of(&k.values, r)).unwrap_or_default()).collect()).collect();
    (columns, rows)
}

/// `schedule.paths_from_rates`: a schedule's rates priorities made path lines (0130 S5). Each rates row becomes a paths
/// row (its unit or class, its process, its `where` as the place), its line the rank of its priority, so rows of one
/// priority share a line and a run goes as it did; where every row has the same priority the Paths table is made empty,
/// each unit digging wherever its rates allow in the table's order, as they did. The priority column is taken off the
/// rates. Where a later rates row fitting a task had a better priority than the first that fits (which set the order
/// before), the path follows the better one, and how many tasks that is is said. One undo.
pub struct PathsFromRates;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathsFromRatesParams {
    pub schedule: ObjectId,
}

impl Command for PathsFromRates {
    type Params = PathsFromRatesParams;
    const NAME: &'static str = "schedule.paths_from_rates";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make a schedule's rates priorities its equipment paths: a path line a rates row, lines in priority order, the priority column taken off the rates",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![],
            outputs: vec![Field::object("paths", ObjectKind::Table, "Its Paths table")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(s) = &o.body else {
            return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() });
        };
        let rates_o = s.rates.map(|id| table_object(inputs, id)).transpose()?.ok_or_else(|| CommandError::Invalid(format!("{} has no rates table to make paths from", o.name)))?;
        let Body::Table(rates) = &rates_o.body else { unreachable!("a table") };
        let paths_o = s.paths.and_then(|id| inputs.object(id).ok());
        if let Some(Body::Table(t)) = paths_o.map(|x| &x.body)
            && (0..t.rows()).any(|r| t.columns.iter().any(|c| !words_of(&c.values, r).trim().is_empty()))
        {
            return Err(CommandError::Invalid(format!("{} has paths already in {}: edit them there", o.name, paths_o.map(|x| x.name.as_str()).unwrap_or_default())));
        }

        let (columns, rows) = words_table(rates);
        let at = |name: &str| columns.iter().position(|c| c.eq_ignore_ascii_case(name));
        let prio_at = at("priority");
        let mut priorities = Vec::with_capacity(rows.len());
        for (r, row) in rows.iter().enumerate() {
            let w = prio_at.map(|k| row[k].trim()).unwrap_or("");
            priorities.push(match w {
                "" => 1.0,
                w => w.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| CommandError::Invalid(format!("{}: rates row {}'s priority {w:?} isn't a number", rates_o.name, r + 1)))?,
            });
        }
        let mut distinct = priorities.clone();
        distinct.sort_by(f64::total_cmp);
        distinct.dedup();
        let cell = |row: &[String], name: &str| at(name).map(|k| row[k].clone()).unwrap_or_default();
        let path_rows: Vec<Vec<String>> = if distinct.len() > 1 {
            rows.iter()
                .zip(&priorities)
                .map(|(row, pr)| {
                    let line = distinct.iter().position(|d| d == pr).expect("listed") + 1;
                    let given = [("unit", cell(row, "unit")), ("line", line.to_string()), ("process", cell(row, "process")), ("place", cell(row, "where"))];
                    path_columns().iter().map(|c| given.iter().find(|(k, _)| k == c).map(|(_, v)| v.clone()).unwrap_or_default()).collect()
                })
                .collect()
        } else {
            Vec::new()
        };

        // Where the old order and the paths could differ: a later rates row fitting a task with a better priority than
        // the first that fits, which gave the task its priority before.
        let mut differ = String::new();
        if distinct.len() > 1 {
            // These rates are none of the project's, so they're checked apart from what the session keeps.
            let stripped = Arc::new(without_priority(rates));
            match checked_setup_with(&SetupCache::default(), inputs.project(), o.id, Some((stripped, None))) {
                Ok((_, _, _, ready)) => {
                    let (plan, fleet, assign) = (&ready.plan, &ready.fleet, &ready.assign);
                    let mut count = 0usize;
                    let mut first = None;
                    for (u, unit) in fleet.units.iter().enumerate() {
                        for (t, task) in plan.tasks.iter().enumerate() {
                            let Some(fit) = assign.fit(fleet, u, task) else { continue };
                            let given = priorities[fit.row - 1];
                            let best = fleet.rows.iter().enumerate().filter(|(i, r)| unit.is(&r.who) && r.process == task.process && assign.keeps(*i, task.row)).map(|(_, r)| priorities[r.row - 1]).fold(f64::INFINITY, f64::min);
                            if best < given {
                                count += 1;
                                first.get_or_insert_with(|| format!("{} on {}", unit.name, plan.task_words(t)));
                            }
                        }
                    }
                    if count > 0 {
                        differ = format!("; for {} task{} a later rates row had a better priority than the first that fits, and its path line follows the better (first {})", zd_sched::amount(count as f64), if count == 1 { "" } else { "s" }, first.unwrap_or_default());
                    }
                }
                Err(e) => differ = format!("; not compared with the old order, as its setup doesn't check: {e}"),
            }
        }

        let mut changes = Vec::new();
        let paths_table = setup_table(SETUP_PARTS.iter().find(|(k, _)| *k == "paths").expect("a paths part").1, &path_rows.iter().map(|r| r.iter().map(String::as_str).collect()).collect::<Vec<_>>());
        let paths_name = match paths_o {
            Some(x) => {
                changes.push(Change::revise_body(x, Body::Table(Arc::new(paths_table))));
                x.name.clone()
            }
            None => {
                let base = format!("{} paths", o.name);
                let taken = |n: &str| inputs.objects().any(|x| x.name.eq_ignore_ascii_case(n));
                let name = std::iter::once(base.clone()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken(n)).expect("a free name");
                let id = ObjectId::new();
                let layer = if s.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { s.layer.clone() };
                let mut next = (**s).clone();
                next.paths = Some(id);
                changes.push(Change::CreateAs { id, name: name.clone(), layer, attributes: owned_by(o.id, Default::default()), body: Body::Table(Arc::new(paths_table)) });
                changes.push(Change::revise_body(o, Body::Schedule(Arc::new(next))));
                name
            }
        };
        let mut said = if path_rows.is_empty() {
            format!("made {paths_name}, empty: every unit digs wherever its rates allow, in the table's order, as its rates' one priority had it")
        } else {
            format!("made {paths_name} from its rates' priorities: {} rows on {} lines{differ}", path_rows.len(), distinct.len())
        };
        if prio_at.is_some() {
            changes.push(Change::revise_body(rates_o, Body::Table(Arc::new(without_priority(rates)))));
            said.push_str(&format!("; priority taken off {}", rates_o.name));
        }
        Ok(Outcome::new(changes).message(format!("{}: {said}", o.name)))
    }
}

/// A rates table with its priority column taken off: the order a unit goes in is its path now.
fn without_priority(rates: &Table) -> Table {
    let mut next = rates.clone();
    next.columns.retain(|c| !c.name.eq_ignore_ascii_case("priority"));
    next
}

/// `schedule.add_to_path` (0130 S5): picked blocks made a line of a unit's path, in the fewest filter words that keep
/// exactly them, as Put in group writes them; a row a run of strips sharing their blocks, each on the line given (the
/// unit's next line when none is). A schedule with no Paths table is given one. One undo.
pub struct AddToPath;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddToPathParams {
    pub schedule: ObjectId,
    /// The unit or class whose path it goes on.
    pub unit: String,
    /// The process.
    pub process: String,
    /// The line; none puts it after the unit's last.
    #[serde(default)]
    pub line: Option<f64>,
    /// Whether the unit may go on past a task on it not yet released; none is yes.
    #[serde(default)]
    pub advance: Option<bool>,
    /// The blocks, each its words from the table's top level down to its block level.
    pub blocks: Vec<Vec<String>>,
}

impl Command for AddToPath {
    type Params = AddToPathParams;
    const NAME: &'static str = "schedule.add_to_path";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Add picked blocks to a unit's path: a line in the fewest words that keep exactly them",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("unit", FieldType::Text, "The unit or class"),
                Field::new("process", FieldType::Text, "The process"),
                Field::new("line", FieldType::Number { unit: "" }, "The line; none after the unit's last"),
                Field::new("blocks", FieldType::Text, "The blocks, each its words down to its block level"),
            ],
            outputs: vec![Field::object("paths", ObjectKind::Table, "The Paths table, rows added")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(s) = &o.body else {
            return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() });
        };
        let (unit, process) = (p.unit.trim(), p.process.trim());
        if unit.is_empty() || process.is_empty() {
            return Err(CommandError::Invalid("name the unit and the process the blocks go on the path for".into()));
        }
        if p.blocks.is_empty() {
            return Err(CommandError::Invalid("pick the blocks to add to the path".into()));
        }
        let table_id = s.table.ok_or_else(|| CommandError::Invalid(format!("{} has no table picked", o.name)))?;
        let table_o = table_object(inputs, table_id)?;
        let Body::Table(table) = &table_o.body else { unreachable!("a table") };
        let levels = table.level_names();
        let (strip, block) = zd_sched::tasks::strip_and_block(&levels).map_err(CommandError::Invalid)?;
        // One line: the range round the pick, the blocks inside it not picked left out (0131); rows of words where the
        // pick spans two words of a level above the strip.
        let one = zd_sched::paths::pick_as_line(table, &levels, strip, block, &p.blocks).map_err(|e| CommandError::Invalid(format!("{}: {e}", table_o.name)))?;
        let (places, leave) = match one {
            Some((place, leave)) => (vec![place], leave),
            None => (zd_sched::paths::blocks_in_words(table, &levels, strip, block, &p.blocks).map_err(|e| CommandError::Invalid(format!("{}: {e}", table_o.name)))?, Vec::new()),
        };

        let paths_o = s.paths.and_then(|id| inputs.object(id).ok());
        let (mut columns, mut rows) = match paths_o.map(|x| &x.body) {
            Some(Body::Table(t)) => words_table(t),
            _ => (path_columns(), Vec::new()),
        };
        if !leave.is_empty() && !columns.iter().any(|c| c.eq_ignore_ascii_case("leave out") || c.eq_ignore_ascii_case("leave_out")) {
            let k = columns.iter().position(|c| c.eq_ignore_ascii_case("advance")).unwrap_or(columns.len());
            columns.insert(k, "leave out".into());
            for r in &mut rows {
                r.insert(k, String::new());
            }
        }
        let at = |name: &str| columns.iter().position(|c| c.eq_ignore_ascii_case(name));
        let line = match p.line {
            Some(x) if x.is_finite() => x,
            Some(_) => return Err(CommandError::Invalid("the line is a number, 1 first".into())),
            None => {
                let mine = rows.iter().filter(|r| at("unit").is_some_and(|k| r[k].trim().eq_ignore_ascii_case(unit))).filter_map(|r| at("line").and_then(|k| r[k].trim().parse::<f64>().ok()));
                mine.fold(0.0f64, f64::max).floor() + 1.0
            }
        };
        let advance = match p.advance {
            Some(false) => "no",
            _ => "",
        };
        for place in &places {
            let cells = [("unit", unit.to_string()), ("line", zd_sched::paths::words_of(line)), ("process", process.to_string()), ("place", place.clone()), ("leave out", leave.join(", ")), ("leave_out", leave.join(", ")), ("advance", advance.to_string())];
            rows.push(columns.iter().map(|c| cells.iter().find(|(k, _)| c.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()).unwrap_or_default()).collect());
        }
        let picked = p.blocks.len();
        let out = if leave.is_empty() { String::new() } else { format!(", {} inside it left out", leave.len()) };
        let said = format!("{unit}'s line {} for {process} is {}{out}, {} block{}", zd_sched::paths::words_of(line), places.join(" and "), zd_sched::amount(picked as f64), if picked == 1 { "" } else { "s" });
        match paths_o {
            Some(x) => {
                let Body::Table(t) = &x.body else { return Err(CommandError::Invalid(format!("{}'s paths {} isn't a table", o.name, x.name))) };
                let next = part_rows_written("paths", t, &columns, &rows).map_err(|e| CommandError::Invalid(format!("{}: {e}", x.name)))?;
                Ok(Outcome::new(vec![Change::revise_body(x, Body::Table(Arc::new(next)))]).message(format!("{}: {said}", x.name)))
            }
            None => {
                let base = format!("{} paths", o.name);
                let taken = |n: &str| inputs.objects().any(|x| x.name.eq_ignore_ascii_case(n));
                let name = std::iter::once(base.clone()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken(n)).expect("a free name");
                let id = ObjectId::new();
                let layer = if s.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { s.layer.clone() };
                let mut next = (**s).clone();
                next.paths = Some(id);
                let spec = SETUP_PARTS.iter().find(|(k, _)| *k == "paths").expect("a paths part").1;
                let table = setup_table(spec, &rows.iter().map(|r| r.iter().map(String::as_str).collect()).collect::<Vec<_>>());
                let changes = vec![Change::CreateAs { id, name: name.clone(), layer, attributes: owned_by(o.id, Default::default()), body: Body::Table(Arc::new(table)) }, Change::revise_body(o, Body::Schedule(Arc::new(next)))];
                Ok(Outcome::new(changes).message(format!("{}: made {name}; {said}", o.name)))
            }
        }
    }
}

/// A line of a path and what it takes (0130 S5).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathLineView {
    /// Its row in the Paths table, from 1.
    pub row: usize,
    /// The unit or class it's for, and the units that are.
    pub who: String,
    pub units: Vec<String>,
    pub line: f64,
    pub process: String,
    pub place: String,
    /// Its place with each range it names by name, for a person to read (0113).
    pub place_said: String,
    /// The levels it walks first, and the nodes taken onto it and left off it by hand, by key (0131).
    pub order: Vec<String>,
    pub add: Vec<String>,
    pub leave_out: Vec<String>,
    /// The leaves taken on by hand that its place doesn't keep, those its place keeps left off, and the nodes named by
    /// hand that no leaf of the table is under now.
    pub added: usize,
    pub left: usize,
    pub gone: Vec<String>,
    pub advance: bool,
    /// The tasks it takes (those a line above doesn't), their quantity in the process's unit, and the operating hours
    /// at each unit's rate.
    pub tasks: usize,
    pub quantity: f64,
    pub hours: f64,
    /// Whether the lines above it on a unit's path take everything its place keeps.
    pub held_above: bool,
    /// What its tasks are in groups by (0133), how many, and the first few in the order they're dug.
    pub group: String,
    pub groups: usize,
    pub first_groups: Vec<String>,
    /// What its stays came to in the last run, a unit each; empty where no unit waited.
    pub stays: Vec<super::schedule::RowStays>,
}

/// What a unit's path takes of a process.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathUnitView {
    pub unit: String,
    pub process: String,
    pub tasks: usize,
    pub quantity: f64,
    pub hours: f64,
}

/// What the paths cover of a process: open to every unit when no row names it; the tasks two paths or more share and
/// those on no path, each with where in the fewest words.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathProcessView {
    pub process: String,
    pub unit: String,
    pub open: bool,
    pub shared: usize,
    pub shared_where: String,
    pub gap: usize,
    pub gap_quantity: f64,
    pub gap_where: String,
}

/// A schedule's paths worked out against its table (0130 S5): each line, each unit, each process.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathsView {
    pub lines: Vec<PathLineView>,
    pub units: Vec<PathUnitView>,
    pub processes: Vec<PathProcessView>,
    /// The deadheads walked in the last run (0141).
    pub deadheads: Vec<PathDeadheadView>,
}

/// A deadhead a unit walked in the last run: its row in the Paths table, from 1, and when it set off and got there.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathDeadheadView {
    pub row: usize,
    pub unit: String,
    pub from: String,
    pub to: String,
}

/// What a schedule's paths cover, as its check reads its setup now. Refused while the check doesn't pass, naming why.
pub fn schedule_paths(held: &SetupCache, project: &Project, id: ObjectId) -> Result<PathsView, String> {
    let (o, _, t, ready) = checked_setup(held, project, id)?;
    let (plan, fleet, reach) = (&ready.plan, &ready.fleet, &ready.reach);
    let mut view = PathsView::default();
    let where_of = |tasks: &[usize]| -> String {
        let levels = t.level_names();
        let Ok((strip, block)) = zd_sched::tasks::strip_and_block(&levels) else { return String::new() };
        let words = t.level_words();
        let mut blocks: Vec<Vec<String>> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for &k in tasks {
            let b: Vec<String> = (0..=block).map(|lv| words[lv][plan.tasks[k].row].clone()).collect();
            if seen.insert(b.clone()) {
                blocks.push(b);
            }
        }
        if blocks.is_empty() { String::new() } else { zd_sched::paths::blocks_in_words(&t, &levels, strip, block, &blocks).map(|w| w.join(" and ")).unwrap_or_default() }
    };
    let covered: Vec<(usize, usize)> = reach.covered();
    let output = super::schedule_results::result_tables(held.rest(project).iter(), &o.name).into_iter().find(|r| r.what == super::schedule::OUTPUT_TABLE).and_then(|r| project.object(r.id));
    let when = |hour: f64| zd_sched::calendar::when(ready.line.at(hour));
    view.deadheads = output.map(|out| super::schedule::deadheads_ran(out)).unwrap_or_default().into_iter().map(|d| PathDeadheadView { row: d.row, unit: d.unit, from: when(d.start), to: when(d.finish) }).collect();
    let ran: Vec<super::schedule::RowStays> = output
        .and_then(|out| match out.attributes.get(super::schedule::PATH_STAYS_ATTRIBUTE) {
            Some(zd_core::AttrValue::Text(w)) => serde_json::from_str(w).ok(),
            _ => None,
        })
        .unwrap_or_default();
    for (i, r) in reach.rows.iter().enumerate() {
        let place_said = zd_sched::paths::place_said(&r.place, &t.ranges);
        let mut line = PathLineView {
            row: r.row,
            who: r.who.clone(),
            line: r.line,
            process: plan.processes[r.process].name.clone(),
            place: r.place.clone(),
            place_said,
            order: r.order_written.clone(),
            add: r.add.clone(),
            leave_out: r.leave_out.clone(),
            added: reach.added[i].len(),
            left: reach.left[i].len(),
            gone: reach.gone.iter().filter(|g| g.0 == r.row).map(|g| g.1.clone()).collect(),
            advance: r.advance,
            group: r.group.clone(),
            stays: ran.iter().filter(|s| s.row == r.row).cloned().collect(),
            ..PathLineView::default()
        };
        for (u, steps) in reach.steps.iter().enumerate() {
            if !fleet.units[u].is(&r.who) {
                continue;
            }
            line.units.push(fleet.units[u].name.clone());
            for (s, step) in steps.iter().enumerate() {
                if covered.contains(&(u, s)) && step.rows.contains(&r.row) {
                    line.held_above = true;
                }
                if step.rows.contains(&r.row) && line.groups == 0 {
                    let named = || step.pieces.iter().filter(|p| !p.name.is_empty());
                    line.groups = named().count();
                    line.first_groups = named().take(4).map(|p| p.name.clone()).collect();
                }
                for (k, &task) in step.tasks.iter().enumerate().filter(|(k, _)| step.from[*k] == Some(r.row)) {
                    line.tasks += 1;
                    line.quantity += plan.tasks[task].quantity;
                    line.hours += plan.tasks[task].quantity / step.fits[k].rate;
                }
            }
        }
        view.lines.push(line);
    }
    for (u, steps) in reach.steps.iter().enumerate() {
        for (p, process) in plan.processes.iter().enumerate() {
            let mut each = PathUnitView { unit: fleet.units[u].name.clone(), process: process.name.clone(), ..PathUnitView::default() };
            for step in steps {
                for (k, &task) in step.tasks.iter().enumerate().filter(|(_, task)| plan.tasks[**task].process == p) {
                    each.tasks += 1;
                    each.quantity += plan.tasks[task].quantity;
                    each.hours += plan.tasks[task].quantity / step.fits[k].rate;
                }
            }
            if each.tasks > 0 {
                view.units.push(each);
            }
        }
    }
    for (p, process) in plan.processes.iter().enumerate() {
        let mine: Vec<usize> = (0..plan.tasks.len()).filter(|&k| plan.tasks[k].process == p).collect();
        let shared: Vec<usize> = mine.iter().copied().filter(|&k| reach.holders[k].len() > 1).collect();
        let gap: Vec<usize> = mine.iter().copied().filter(|&k| reach.holders[k].is_empty()).collect();
        view.processes.push(PathProcessView {
            process: process.name.clone(),
            unit: plan.units[p].clone(),
            open: reach.open[p],
            shared: shared.len(),
            shared_where: where_of(&shared),
            gap: gap.len(),
            gap_quantity: gap.iter().map(|&k| plan.tasks[k].quantity).sum(),
            gap_where: where_of(&gap),
        });
    }
    Ok(view)
}

/// A unit's path on the scheduled table's solids (0131, decision 10): each solid its place in the unit's order (from 1,
/// the first of its tasks the path reaches), the line and paths row that put it there, and whether it was taken on by
/// hand. Solids the path doesn't reach are left out. Listed in the path's order, so the route runs down the list.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathOrderView {
    pub unit: String,
    pub ids: Vec<String>,
    pub order: Vec<u32>,
    pub line: Vec<f64>,
    pub row: Vec<Option<usize>>,
    pub added: Vec<bool>,
    /// Each solid's place for the route (S6c): the middle of its box in plan, at its top, in mine grid coordinates.
    pub at: Vec<[f64; 3]>,
    /// The tasks on its path, and how many the solids shown hold.
    pub tasks: usize,
    pub said: String,
}

/// A solid's place for a route or a label on the pit: the middle of its box in plan, at its top; none for an object that
/// isn't a solid. With it, the level of its floor.
pub(crate) fn middle(project: &Project, id: ObjectId) -> ([f64; 3], f64) {
    let Some(Body::Solid(s)) = project.object(id).map(|o| &o.body) else { return ([0.0; 3], 0.0) };
    s.mesh().bounds().map(|b| ([(b.min[0] + b.max[0]) / 2.0, (b.min[1] + b.max[1]) / 2.0, b.max[2]], b.min[2])).unwrap_or_default()
}

/// The pit coloured by who takes what (0131, S6c, decision 10): every solid of the scheduled table, its leaf's words, and
/// for one process whether its leaf has a task, and which units' paths take that task. A process no paths row names is
/// open: every unit with a rate takes it anywhere.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathMapView {
    /// The fleet in its order, and the processes.
    pub units: Vec<String>,
    pub processes: Vec<String>,
    /// The process the map is of, and whether no paths row names it.
    pub process: String,
    pub open: bool,
    pub ids: Vec<String>,
    /// Each solid's leaf, its words from the table's top level down, and how many of them name its block (the words a
    /// pick or an edit on the pit gives `schedule.add_to_path` and `schedule.path_line_blocks`).
    pub words: Vec<Vec<String>>,
    pub to_block: usize,
    /// Whether its leaf has a task for the process, and the units (by place in `units`) whose paths take it, by the line
    /// they take it on, the first choice first.
    pub task: Vec<bool>,
    pub takers: Vec<Vec<u16>>,
    /// Its place for a route or a label: the middle of its box in plan, at its top.
    pub at: Vec<[f64; 3]>,
    pub said: String,
}

/// The pit by who takes what for a process (the first process when none is named), as the check reads the setup now.
/// Refused while the check doesn't pass, and for a process the schedule hasn't.
pub fn schedule_path_map(held: &SetupCache, project: &Project, id: ObjectId, process: Option<&str>) -> Result<PathMapView, String> {
    let (o, table_object, t, ready) = checked_setup(held, project, id)?;
    let (plan, fleet, reach) = (&ready.plan, &ready.fleet, &ready.reach);
    let names: Vec<String> = plan.processes.iter().map(|p| p.name.clone()).collect();
    let p = match process.map(str::trim).filter(|w| !w.is_empty()) {
        Some(w) => names.iter().position(|n| n.eq_ignore_ascii_case(w)).ok_or_else(|| format!("{} has no process {w}", o.name))?,
        None => 0,
    };
    // Each leaf's takers by the line they take it on (a unit once, at its first line), the first choice first.
    let (mut task, mut by_line) = (vec![false; plan.words.len()], vec![Vec::<(f64, u16)>::new(); plan.words.len()]);
    for (k, tk) in plan.tasks.iter().enumerate() {
        if tk.process != p {
            continue;
        }
        for &(leaf, _) in &tk.parts {
            task[leaf] = true;
            by_line[leaf].extend(reach.holders[k].iter().map(|&(u, step, _)| (reach.steps[u][step].line, u as u16)));
        }
    }
    let takers: Vec<Vec<u16>> = by_line
        .into_iter()
        .map(|mut v| {
            v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let mut seen = BTreeSet::new();
            v.into_iter().filter(|&(_, u)| seen.insert(u)).map(|(_, u)| u).collect()
        })
        .collect();
    let mut out = PathMapView { units: fleet.units.iter().map(|u| u.name.clone()).collect(), processes: names.clone(), process: names.get(p).cloned().unwrap_or_default(), to_block: plan.block + 1, open: reach.open.get(p).copied().unwrap_or(false), ..PathMapView::default() };
    let (mut shared, mut none, mut solids) = (0usize, 0usize, 0usize);
    for solid in held.solid_leaves(project, table_object, &t, plan).iter() {
        let leaf = solid.leaf;
        out.ids.push(solid.id.clone());
        out.words.push(plan.words[leaf].clone());
        out.task.push(task[leaf]);
        out.takers.push(takers[leaf].clone());
        out.at.push(solid.top);
        if task[leaf] {
            solids += 1;
            match takers[leaf].len() {
                0 => none += 1,
                1 => {}
                _ => shared += 1,
            }
        }
    }
    out.said = format!(
        "{}: {} solids with a task{}; {} shared, {} on no path",
        out.process,
        zd_sched::amount(solids as f64),
        if out.open { ", open to every unit with a rate (no path names it)" } else { "" },
        zd_sched::amount(shared as f64),
        zd_sched::amount(none as f64)
    );
    Ok(out)
}

/// A unit's path in its order on the table's solids, as its check reads its setup now. Refused while the check doesn't
/// pass, naming why, and for a unit the equipment hasn't.
pub fn schedule_path_order(held: &SetupCache, project: &Project, id: ObjectId, unit: &str) -> Result<PathOrderView, String> {
    let (o, table_object, t, ready) = checked_setup(held, project, id)?;
    let (plan, fleet, reach) = (&ready.plan, &ready.fleet, &ready.reach);
    let u = fleet.units.iter().position(|x| x.name.eq_ignore_ascii_case(unit.trim())).ok_or_else(|| format!("{} has no unit {unit}", o.name))?;
    // Each leaf's first place on the path: its number, line, paths row and whether it was taken on by hand.
    type Place = (u32, f64, Option<usize>, bool);
    let mut first: Vec<Option<Place>> = vec![None; plan.words.len()];
    let mut n = 0u32;
    for step in &reach.steps[u] {
        for (k, &task) in step.tasks.iter().enumerate() {
            n += 1;
            let from = step.from[k];
            let by_hand = from.and_then(|row| reach.rows.iter().position(|r| r.row == row)).is_some_and(|i| reach.added[i].contains(&plan.tasks[task].row));
            for &(leaf, _) in &plan.tasks[task].parts {
                first[leaf].get_or_insert((n, step.line, from, by_hand));
            }
        }
    }
    // A solid shown: its place on the path, id, line, paths row, whether by hand, and its top middle.
    type Shown = (u32, String, f64, Option<usize>, bool, [f64; 3]);
    let mut shown: Vec<Shown> = Vec::new();
    for solid in held.solid_leaves(project, table_object, &t, plan).iter() {
        if let Some((k, line, row, by_hand)) = first[solid.leaf] {
            shown.push((k, solid.id.clone(), line, row, by_hand, solid.top));
        }
    }
    shown.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut out = PathOrderView { unit: fleet.units[u].name.clone(), tasks: n as usize, ..PathOrderView::default() };
    for (k, solid, line, row, by_hand, at) in shown {
        out.ids.push(solid);
        out.order.push(k);
        out.line.push(line);
        out.row.push(row);
        out.added.push(by_hand);
        out.at.push(at);
    }
    let by_hand = out.added.iter().filter(|&&a| a).count();
    out.said = format!("{}'s path: {} tasks on {} lines; {} solids shown{}", out.unit, zd_sched::amount(n as f64), reach.steps[u].iter().filter(|s| !s.tasks.is_empty()).count(), out.ids.len(), if by_hand > 0 { format!(", {by_hand} taken on by hand") } else { String::new() });
    Ok(out)
}
