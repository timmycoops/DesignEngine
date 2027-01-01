//! `schedule.run` (decision 0100, amended 6 December; its setup, decision 0120): a schedule of a table that is ready for
//! one, from its setup tables (`zd_sched::inputs`): processes, rates, calendars, and optionally equipment, downtime and
//! dependencies.
//! The check before a run (`zd_sched::check`) must pass first. It writes five new tables on the schedule's layer: the
//! event log (`<name> events`), the periods cut from it (`<name> by month`, `by quarter`, `by year`, each with a bar chart
//! a process saved on it for Analyse), and `<name> by leaf` (when each leaf was dug, on the scheduled table's levels and
//! with its attributes, so the view colours its blocks by period as it colours them by any field). The scheduled table is
//! only read: a schedule follows the chain (objects, the reserves table, its fields, then the schedule by process) and
//! writes back into nothing above it.
//!
//! The dependencies table's rules link the tasks (D1: process order, down the stack, along the strip, blocks level, across strips, blast
//! units, holds and links by hand, each with its lag); with none, the three of S1. Each task is worked whole by one
//! unit; no targets and no blend.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Body, Change, ObjectId, ObjectKind, Table};
use zd_sched::calendar::when;
use zd_sched::periods::event_log;
use zd_sched::{SetupTables, TruckShare, amount};

use super::schedule_held::SetupParts;
use crate::setup_numbers::{ForBlocks, for_blocks, on_blocks, on_its_rows};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The layer a schedule's tables go on unless another is named.
pub const SCHEDULES_LAYER: &str = "Schedules";

/// The attribute naming the schedule a table is of, and the one naming which of its tables it is (`output`; runs before
/// 0130, S3 wrote `events`, `by month`, `by quarter`, `by year` and `by leaf`).
pub const SCHEDULE_ATTRIBUTE: &str = "schedule";
pub const SCHEDULE_TABLE_ATTRIBUTE: &str = "schedule table";
/// Which of a schedule's tables its output is (0130, decision 7): a row a process on a block, the one table a run
/// writes. Its periods are cut from it when shown.
pub const OUTPUT_TABLE: &str = "output";
/// What its table of the dumps it filled is (0139): beside its output, not part of it.
pub const DUMPS_TABLE: &str = "dumps";
/// On that table, the tasks left with nowhere to tip and their BCM (DH2): `3\t120000`.
pub(crate) const NOWHERE_ATTRIBUTE: &str = "nowhere to tip";
/// The same tasks by process and the scheduled table's rows, from 1 (0140): a line a process, `Waste dig\t1-4,9`.
pub(crate) const NOWHERE_ROWS_ATTRIBUTE: &str = "nowhere to tip rows";

/// Rows by process as an attribute keeps them, runs of them as ranges.
fn rows_in_words(tasks: impl Iterator<Item = (usize, u32)>, processes: &[zd_sched::Process]) -> String {
    let mut by: Vec<std::collections::BTreeSet<u32>> = vec![Default::default(); processes.len()];
    tasks.for_each(|(p, row)| {
        by[p].insert(row);
    });
    let ranges = |rows: &std::collections::BTreeSet<u32>| {
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for &r in rows {
            match runs.last_mut() {
                Some((_, to)) if *to + 1 == r => *to = r,
                _ => runs.push((r, r)),
            }
        }
        runs.into_iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(",")
    };
    processes.iter().zip(&by).filter(|(_, rows)| !rows.is_empty()).map(|(p, rows)| format!("{}\t{}", p.name, ranges(rows))).collect::<Vec<_>>().join("\n")
}

/// A process's rows read back.
pub(crate) fn rows_from_words(kept: &str, process: &str) -> std::collections::HashSet<u32> {
    let Some((_, rows)) = kept.lines().filter_map(|l| l.split_once('\t')).find(|(p, _)| *p == process) else { return Default::default() };
    let range = |w: &str| {
        let (a, b) = w.split_once('-').unwrap_or((w, w));
        Some(a.parse::<u32>().ok()?..=b.parse::<u32>().ok()?)
    };
    rows.split(',').filter_map(range).flatten().collect()
}
/// What runs before S3 wrote beside the output, the event log as it was then: brought up on open, a run writes none.
pub const OLDER_RESULT_TABLES: [&str; 5] = ["events", "by month", "by quarter", "by year", "by leaf"];
/// The attribute on the output keeping each unit's clock as the run counted it (0130, S3), so its periods are cut
/// later by the operating hours the run used, whatever the calendars say by then.
pub const UNIT_CLOCKS_ATTRIBUTE: &str = "unit clocks";
/// The attribute giving the revision of the scheduled table a run read (decision 0123, SS3): a run on an older table
/// is said by the check and the list.
pub const SCHEDULED_REVISION_ATTRIBUTE: &str = "scheduled revision";
/// The attribute giving the id of the table a run scheduled: a run on another table than the schedule's now is said too.
pub const SCHEDULED_TABLE_ATTRIBUTE: &str = "scheduled table";

/// The attribute on the output keeping what the stays on each paths row came to in the run (0133), for the path to say
/// beside its line.
pub const PATH_STAYS_ATTRIBUTE: &str = "path stays";
/// The attribute on the output keeping a mark of each unit's path as the run read it (0133, decision 9), so the dates it
/// dug are known to be of another path once one changes.
pub const PATHS_RAN_ATTRIBUTE: &str = "paths ran";
/// The same for the rest of what the dates hang on: each table of the setup, and the parameter tables it reads.
pub const SETUP_RAN_ATTRIBUTE: &str = "setup ran";
/// The attribute on the output keeping the leaves of each blast its joined words would say wrongly, `B1+B2` on `U+M`
/// where B2 has no M (0152): its row of the output and each leaf's words, by the run's levels. Not there where none would.
pub const BLAST_LEAVES_ATTRIBUTE: &str = "blast leaves";
/// What the run's trucks did (0136), as `zd_sched::TruckRun::words`: its periods are cut by what each task was dug.
pub const TRUCKS_RAN_ATTRIBUTE: &str = "trucks ran";

/// The attribute on the output keeping the deadheads its units walked (0141), as [`DeadheadRan`]s: they dig nothing, so none
/// is a row of the output. Not there for a run with none.
pub const DEADHEADS_ATTRIBUTE: &str = "deadheads";

/// A deadhead a unit walked in a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeadheadRan {
    pub unit: String,
    /// Its row in the Paths table as the run read it, from 1.
    pub row: usize,
    /// When it set off and got there, in clock hours from the schedule's start, and the operating hours it took.
    pub start: f64,
    pub finish: f64,
    pub hours: f64,
}

/// The deadheads a run's output keeps; none for one from before them.
pub(crate) fn deadheads_ran(output: &zd_core::Object) -> Vec<DeadheadRan> {
    match output.attributes.get(DEADHEADS_ATTRIBUTE) {
        Some(zd_core::AttrValue::Text(w)) => serde_json::from_str(w).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// What a unit's deadheads came to, for the run's record: how many, their hours and the first; and where it was held at
/// one, what above it was never dug.
fn deadheads_said(ready: &zd_sched::Prepared, unit: usize, done: &zd_sched::Sequenced) -> Vec<String> {
    let name = &ready.fleet.units[unit].name;
    let mine: Vec<&zd_sched::Walked> = done.walks.iter().filter(|w| w.unit == unit).collect();
    let mut out = Vec::new();
    if let Some(first) = mine.first() {
        let hours = amount(mine.iter().map(|w| w.hours).sum());
        out.push(match mine.len() {
            1 => format!("{name}: a deadhead of {hours} operating hours from {}", when(ready.line.at(first.start))),
            n => format!("{name}: {n} deadheads, {hours} operating hours in all, the first from {}", when(ready.line.at(first.start))),
        });
    }
    out.extend(done.held.iter().filter(|h| h.unit == unit).map(|h| match h.task {
        Some(t) => format!("{name}: never got past the deadhead on paths row {}: {} above it was never dug, so {name} dug nothing below it", h.row, ready.plan.task_words(t)),
        None => format!("{name}: never got past the deadhead on paths row {}: its hours end before it could walk", h.row),
    }));
    out
}

/// What the stays on a paths row came to in a run: the clock hours its unit waited in its groups, and the groups it left
/// before they were mined out and those it gave up its stay in, by name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RowStays {
    /// The row in the Paths table, from 1, and the unit.
    pub row: usize,
    pub unit: String,
    pub waited: f64,
    pub left: Vec<String>,
    pub broken: Vec<String>,
}

fn stays_of(ready: &zd_sched::Prepared, waits: &[zd_sched::StayWait]) -> Vec<RowStays> {
    let mut out: Vec<RowStays> = Vec::new();
    for w in waits {
        let step = &ready.reach.steps[w.unit][w.step];
        let piece = &step.pieces[w.piece];
        let Some(row) = step.from[piece.start] else { continue };
        let unit = &ready.fleet.units[w.unit].name;
        let at = out.iter().position(|r| r.row == row && r.unit == *unit).unwrap_or_else(|| {
            out.push(RowStays { row, unit: unit.clone(), ..RowStays::default() });
            out.len() - 1
        });
        out[at].waited += w.to - w.from;
        match w.end {
            zd_sched::StayEnd::WentOn | zd_sched::StayEnd::MinedOut => {}
            zd_sched::StayEnd::Left => out[at].left.push(piece.name.clone()),
            zd_sched::StayEnd::Broken => out[at].broken.push(piece.name.clone()),
        }
    }
    out
}

/// What a unit's stays came to, for the run's record: how long it waited in all, where it waited longest, the groups it
/// left before they were mined out, and those it gave up its stay in. None for a unit that never waited.
fn waits_said(ready: &zd_sched::Prepared, unit: usize, waits: &[zd_sched::StayWait]) -> Option<String> {
    let mine: Vec<&zd_sched::StayWait> = waits.iter().filter(|w| w.unit == unit).collect();
    let longest = mine.iter().copied().reduce(|a, b| if b.to - b.from > a.to - a.from { b } else { a })?;
    let name = |w: &zd_sched::StayWait| ready.reach.steps[unit][w.step].pieces[w.piece].name.clone();
    let named = |end: zd_sched::StayEnd| {
        let mut names: Vec<String> = Vec::new();
        for n in mine.iter().filter(|w| w.end == end).map(|w| name(w)) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        let more = if names.len() > 5 { format!(" and {} more", names.len() - 5) } else { String::new() };
        names.truncate(5);
        (!names.is_empty()).then(|| format!("{}{more}", names.join(", ")))
    };
    let total: f64 = mine.iter().map(|w| w.to - w.from).sum();
    let mut said = format!("{}: waited {} clock hours in the groups it stays in", ready.fleet.units[unit].name, amount(total));
    if total > 0.0 {
        said.push_str(&format!(", {} time{}, longest {} h in {} from {}", mine.len(), if mine.len() == 1 { "" } else { "s" }, amount(longest.to - longest.from), name(longest), when(ready.line.at(longest.from))));
    }
    if let Some(n) = named(zd_sched::StayEnd::Left) {
        said.push_str(&format!("; left before mined out: {n}"));
    }
    if let Some(n) = named(zd_sched::StayEnd::Broken) {
        said.push_str(&format!("; gave up its stay in {n}, as it and the other units would have waited on each other for ever"));
    }
    Some(said)
}

/// The output (0130, decision 7) of a run: the event log with each task's operating start and finish (SS4), so periods are
/// cut from it when shown, a task across an edge split as the run counted.
pub(crate) fn output_table(ready: &zd_sched::Prepared, done: &zd_sched::Sequenced) -> Table {
    let events = &done.events;
    let mut output = event_log(&ready.plan, &ready.fleet, events, &ready.line);
    // Each task's path line (0130 S5), after its rates row: empty where its process is open to every unit.
    let at = output.columns.iter().position(|c| c.name == "Rates row").map_or(output.columns.len(), |k| k + 1);
    output.columns.insert(at, zd_sched::paths::path_column(&ready.reach, events));
    zd_sched::paths::name_path_lines(&ready.reach, events, &mut output);
    // The first task after a deadhead says so: until then its unit was walking, not waited for.
    if let Some(zd_core::ColumnValues::Text(why)) = output.columns.iter_mut().find(|c| c.name == "Why").map(|c| &mut c.values) {
        for w in &done.walks {
            let next = events.iter().enumerate().filter(|(_, e)| e.unit == w.unit && e.start >= w.finish).min_by(|a, b| a.1.start.total_cmp(&b.1.start));
            if let Some(said) = next.and_then(|(k, _)| why[k].as_mut()) {
                said.push_str(&format!("; after a {} h deadhead", amount(w.hours)));
            }
        }
    }
    output.columns.extend(zd_sched::periods::operating_columns(events, &ready.clocks));
    // The group and label of the line each task was dug on (0133), where a line has either.
    output.columns.extend(zd_sched::paths::piece_columns(&ready.reach, events));
    // The trucks each task was loaded into and how long its unit waited for them (0136), where it has any.
    if let Some(h) = ready.haulage.as_deref() {
        output.columns.extend(zd_sched::trucks::truck_columns(h, events));
    }
    // The dump block each piece went to (0139), where it has any.
    if let Some(d) = ready.dumps.as_deref().filter(|_| events.iter().any(|e| e.tip.is_some() || e.stood > 0.0)) {
        output.columns.extend(zd_sched::dumps::dump_columns(d, events));
    }
    output
}

/// What a planner put on a run's output kept on the next one (0153): its formulas, how its columns add up, its ranges,
/// views, charts and checks. Said of each formula it can't keep: a run is never stopped by one.
pub(crate) fn keep_put_on(output: &mut Table, earlier: &Table) -> Vec<String> {
    for c in &mut output.columns {
        if let Some(old) = earlier.column(&c.name).filter(|o| matches!(o.values, zd_core::ColumnValues::Number(_)) == matches!(c.values, zd_core::ColumnValues::Number(_))) {
            c.rule = old.rule.clone().or(c.rule.take());
            c.basis = old.basis.or(c.basis);
        }
    }
    (output.ranges, output.views, output.charts, output.checks) = (earlier.ranges.clone(), earlier.views.clone(), earlier.charts.clone(), earlier.checks.clone());
    let (mut left, mut said) = (Vec::new(), Vec::new());
    for c in &earlier.calculated {
        if output.column(&c.name).is_some() {
            said.push(format!("The formula {} was taken off the output: the run now writes a column of that name", c.name));
        } else {
            left.push(c.clone());
        }
    }
    // One weighted by another goes on after it, whichever order they're in.
    loop {
        let before = left.len();
        left.retain(|c| {
            output.calculated.push(c.clone());
            let fits = output.check_rules().is_ok();
            if !fits {
                output.calculated.pop();
            }
            !fits
        });
        if left.len() == before {
            break;
        }
    }
    for c in left {
        output.calculated.push(c.clone());
        let why = output.check_rules().err().unwrap_or_default();
        output.calculated.pop();
        said.push(format!("The formula {} was taken off the output: {why}", c.name));
    }
    // In the order they were put on.
    let at = |n: &str| earlier.calculated.iter().position(|c| c.name == n);
    output.calculated.sort_by_key(|c| at(&c.name));
    said
}

/// How a run's dumps filled, written beside its output (0139): `earlier`, the last run's, revised, or gone where this one
/// has none.
pub(crate) fn filled_change(ready: &zd_sched::Prepared, done: &zd_sched::Sequenced, name: &str, schedule: Option<ObjectId>, layer: &str, earlier: Option<&Arc<zd_core::Object>>) -> Result<Option<Change>, CommandError> {
    let Some(d) = ready.dumps.as_deref().filter(|_| !done.fills.is_empty()) else {
        return Ok(earlier.map(|o| Change::Delete { id: o.id, base: o.revision }));
    };
    let filled = d.table(&ready.plan, &done.fills);
    filled.check().map_err(|e| CommandError::Invalid(format!("the dumps' output is out of shape: {e}")))?;
    let text = |w: String| zd_core::AttrValue::Text(w);
    let nowhere: std::collections::HashSet<usize> = done.nowhere.iter().copied().collect();
    let dug: f64 = done.events.iter().filter(|e| nowhere.contains(&e.task)).map(|e| e.quantity).sum();
    let left = done.nowhere.iter().map(|&t| ready.plan.tasks[t].quantity).sum::<f64>() - dug;
    let mut attributes = zd_core::Attributes::default();
    attributes.insert(SCHEDULE_ATTRIBUTE.into(), text(name.to_string()));
    attributes.insert(SCHEDULE_TABLE_ATTRIBUTE.into(), text(DUMPS_TABLE.into()));
    attributes.insert(NOWHERE_ATTRIBUTE.into(), text(format!("{}\t{}", done.nowhere.len(), left.max(0.0))));
    if !done.nowhere.is_empty() {
        let tasks = done.nowhere.iter().map(|&t| (ready.plan.tasks[t].process, ready.plan.tasks[t].row as u32 + 1));
        attributes.insert(NOWHERE_ROWS_ATTRIBUTE.into(), text(rows_in_words(tasks, &ready.plan.processes)));
    }
    attributes.extend(schedule.map(|id| (zd_core::recipe::OWNER.to_string(), text(id.to_string()))));
    let body = Body::Table(Arc::new(filled));
    Ok(Some(match earlier {
        Some(o) => Change::Revise { id: o.id, base: o.revision, name: None, layer: None, attributes: Some(attributes), body: Some(body) },
        None => Change::Create { name: format!("{name} dumps filled"), layer: layer.to_string(), attributes, body },
    }))
}

/// What an output is of: the schedule by name and, where it's one of the project's, by id; the table scheduled; and the
/// setup it was run from, in the project as it stood.
pub(crate) struct OutputOf<'a> {
    pub name: &'a str,
    pub table_object: &'a zd_core::Object,
    pub project: &'a zd_core::Project,
    pub setup: &'a zd_core::Schedule,
    pub schedule: Option<ObjectId>,
}

/// What a run's output says of itself: the schedule it's of (`schedule`) and that it's its output (`schedule table`), so a
/// schedule is found by name, and what it was run from.
pub(crate) fn output_attributes(of: &OutputOf<'_>, ready: &zd_sched::Prepared, done: &zd_sched::Sequenced, trucks: Option<&zd_sched::TruckRun>) -> zd_core::Attributes {
    let text = |w: String| zd_core::AttrValue::Text(w);
    let unit_names: Vec<String> = ready.fleet.units.iter().map(|u| u.name.clone()).collect();
    let mut attributes = zd_core::Attributes::default();
    attributes.insert(SCHEDULE_ATTRIBUTE.into(), text(of.name.to_string()));
    attributes.insert(SCHEDULE_TABLE_ATTRIBUTE.into(), text(OUTPUT_TABLE.into()));
    attributes.insert(SCHEDULED_REVISION_ATTRIBUTE.into(), zd_core::AttrValue::Number(f64::from(of.table_object.revision)));
    attributes.insert(SCHEDULED_TABLE_ATTRIBUTE.into(), text(of.table_object.id.to_string()));
    attributes.insert(PATHS_RAN_ATTRIBUTE.into(), text(super::schedule_path_tasks::paths_ran(&unit_names, &ready.reach)));
    attributes.insert(SETUP_RAN_ATTRIBUTE.into(), text(super::schedule_path_tasks::setup_ran(of.project, of.setup)));
    let stays = stays_of(ready, &done.waits);
    if !stays.is_empty() {
        attributes.insert(PATH_STAYS_ATTRIBUTE.into(), text(serde_json::to_string(&stays).unwrap_or_default()));
    }
    if !done.walks.is_empty() {
        let walked: Vec<DeadheadRan> = done.walks.iter().map(|w| DeadheadRan { unit: unit_names[w.unit].clone(), row: w.row, start: w.start, finish: w.finish, hours: w.hours }).collect();
        attributes.insert(DEADHEADS_ATTRIBUTE.into(), text(serde_json::to_string(&walked).unwrap_or_default()));
    }
    attributes.insert(UNIT_CLOCKS_ATTRIBUTE.into(), text(zd_sched::clocks_words(&unit_names, &ready.clocks)));
    let uneven = uneven_blasts(&ready.plan, &done.events);
    if !uneven.is_empty() {
        attributes.insert(BLAST_LEAVES_ATTRIBUTE.into(), text(serde_json::to_string(&uneven).unwrap_or_default()));
    }
    if let Some(t) = trucks {
        attributes.insert(TRUCKS_RAN_ATTRIBUTE.into(), text(t.words()));
    }
    // A schedule's output is its own (0130, decision 1): out of the Library, deleted with it.
    if let Some(id) = of.schedule {
        attributes.insert(zd_core::recipe::OWNER.into(), text(id.to_string()));
    }
    attributes
}

/// The blasts whose leaves aren't every pairing of their words, by their rows of the output, each leaf's words.
fn uneven_blasts(plan: &zd_sched::Plan, events: &[zd_sched::Event]) -> Vec<(u32, Vec<Vec<String>>)> {
    let pairings = |parts: &[(usize, f64)]| -> usize {
        (0..plan.levels.len()).map(|k| parts.iter().map(|&(r, _)| plan.words[r][k].as_str()).collect::<std::collections::BTreeSet<_>>().len()).product()
    };
    let leaves = |parts: &[(usize, f64)]| parts.iter().map(|&(r, _)| plan.words[r].clone()).collect();
    events.iter().enumerate().map(|(row, e)| (row as u32, &plan.tasks[e.task].parts)).filter(|(_, parts)| parts.len() > 1 && pairings(parts) != parts.len()).map(|(row, parts)| (row, leaves(parts))).collect()
}

pub struct RunSchedule;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunScheduleParams {
    /// A schedule (0120, workstream 2): the tables it names, its name and its layer. Run again, its tables are revised.
    #[serde(default)]
    pub schedule: Option<ObjectId>,
    /// The table scheduled: ready for a schedule as to its levels, names and positions. Given, it takes the schedule's
    /// place.
    #[serde(default)]
    pub table: Option<ObjectId>,
    /// The setup tables (0120): processes, rates and calendars; equipment and downtime when there are any.
    #[serde(default)]
    pub processes: Option<ObjectId>,
    #[serde(default, alias = "fleet")]
    pub rates: Option<ObjectId>,
    /// The equipment paths (0130 S5), if any: where each unit goes and in what order.
    #[serde(default)]
    pub paths: Option<ObjectId>,
    /// The sorts (0133), if any, that a path line's order may name.
    #[serde(default)]
    pub sorts: Option<ObjectId>,
    #[serde(default)]
    pub equipment: Option<ObjectId>,
    #[serde(default, alias = "calendar")]
    pub calendars: Option<ObjectId>,
    #[serde(default)]
    pub downtime: Option<ObjectId>,
    #[serde(default)]
    pub dependencies: Option<ObjectId>,
    /// The sets of dependencies and the shared names they read (0134), if any.
    #[serde(default)]
    pub sets: Option<ObjectId>,
    #[serde(default)]
    pub names: Option<ObjectId>,
    #[serde(default)]
    pub groups: Option<ObjectId>,
    /// The truck fleets and their cycle times (0136), if any, and whether they limit the run: the schedule's own switch
    /// where it isn't said.
    #[serde(default)]
    pub trucks: Option<ObjectId>,
    #[serde(default)]
    pub cycles: Option<ObjectId>,
    /// The dumps, what goes to them and what opens them (0139), if any.
    #[serde(default)]
    pub dumps: Option<ObjectId>,
    #[serde(default)]
    pub tips: Option<ObjectId>,
    #[serde(default)]
    pub releases: Option<ObjectId>,
    /// The roads its waste is hauled on and how fast its trucks go by grade (0139), if any.
    #[serde(default)]
    pub roads: Option<ObjectId>,
    #[serde(default)]
    pub speeds: Option<ObjectId>,
    #[serde(default)]
    pub truck_limit: Option<bool>,
    /// How they're shared when there aren't enough: `soonest`, the waste needed soonest first, or `evenly`; the schedule's
    /// own where it isn't said, else soonest.
    #[serde(default)]
    pub truck_share: Option<String>,
    /// The schedule's name, which its tables' names start with: the schedule's own, else Schedule.
    #[serde(default)]
    pub name: Option<String>,
    /// The layer its tables go on: the schedule's, else Schedules.
    #[serde(default)]
    pub layer: Option<String>,
}

/// What a run reads: the params' tables, or else its schedule's.
struct Picked {
    name: String,
    layer: String,
    table: ObjectId,
    processes: ObjectId,
    rates: ObjectId,
    calendars: ObjectId,
    paths: Option<ObjectId>,
    sorts: Option<ObjectId>,
    equipment: Option<ObjectId>,
    downtime: Option<ObjectId>,
    dependencies: Option<ObjectId>,
    sets: Option<ObjectId>,
    names: Option<ObjectId>,
    groups: Option<ObjectId>,
    trucks: Option<ObjectId>,
    cycles: Option<ObjectId>,
    dumps: Option<ObjectId>,
    tips: Option<ObjectId>,
    releases: Option<ObjectId>,
    roads: Option<ObjectId>,
    speeds: Option<ObjectId>,
    truck_limit: bool,
    truck_share: TruckShare,
    /// A schedule's run revises its earlier tables; a run of loose tables makes new ones.
    again: bool,
    /// The schedule run, whose own its tables are (0130); none for a run of loose tables.
    schedule: Option<ObjectId>,
}

fn picked(inputs: &Inputs<'_>, p: &RunScheduleParams) -> Result<Picked, CommandError> {
    let schedule = match p.schedule {
        Some(id) => {
            let o = inputs.object(id)?;
            match &o.body {
                Body::Schedule(s) => Some((o.name.clone(), s.clone())),
                _ => return Err(CommandError::WrongKind { id, expected: ObjectKind::Schedule, found: o.kind() }),
            }
        }
        None => None,
    };
    let name = p.name.clone().map(|n| n.trim().to_string()).or_else(|| schedule.as_ref().map(|(n, _)| n.clone())).unwrap_or_else(|| "Schedule".into());
    let of = |given: Option<ObjectId>, theirs: fn(&zd_core::Schedule) -> Option<ObjectId>| given.or_else(|| schedule.as_ref().and_then(|(_, s)| theirs(s)));
    let needs = |id: Option<ObjectId>, what: &str| id.ok_or_else(|| CommandError::Invalid(format!("{name} has no {what} picked")));
    let layer = p.layer.clone().or_else(|| schedule.as_ref().map(|(_, s)| s.layer.clone()).filter(|l| !l.is_empty())).unwrap_or_else(|| SCHEDULES_LAYER.into());
    Ok(Picked {
        table: needs(of(p.table, |s| s.table), "table to schedule")?,
        processes: needs(of(p.processes, |s| s.processes), "processes table")?,
        rates: needs(of(p.rates, |s| s.rates), "rates table")?,
        calendars: needs(of(p.calendars, |s| s.calendars), "calendars table")?,
        paths: of(p.paths, |s| s.paths),
        sorts: of(p.sorts, |s| s.sorts),
        equipment: of(p.equipment, |s| s.equipment),
        downtime: of(p.downtime, |s| s.downtime),
        dependencies: of(p.dependencies, |s| s.dependencies),
        sets: of(p.sets, |s| s.sets),
        names: of(p.names, |s| s.names),
        groups: of(p.groups, |s| s.groups),
        trucks: of(p.trucks, |s| s.trucks),
        cycles: of(p.cycles, |s| s.cycles),
        dumps: of(p.dumps, |s| s.dumps),
        tips: of(p.tips, |s| s.tips),
        releases: of(p.releases, |s| s.releases),
        roads: of(p.roads, |s| s.roads),
        speeds: of(p.speeds, |s| s.speeds),
        truck_limit: p.truck_limit.unwrap_or_else(|| schedule.as_ref().is_some_and(|(_, s)| s.truck_limit)),
        truck_share: match &p.truck_share {
            Some(w) => share_from(w)?,
            None => schedule.as_ref().map(|(_, s)| share_of(s)).unwrap_or_default(),
        },
        again: schedule.is_some(),
        schedule: p.schedule,
        name,
        layer,
    })
}

/// Days in words, to a tenth: `0.5 days`, `1 day`, `12 days`.
pub(super) fn days_said(days: f64) -> String {
    let d = (days * 10.0).round() / 10.0;
    format!("{d} {}", if d == 1.0 { "day" } else { "days" })
}

/// How a schedule's trucks are shared, as it holds it.
pub(crate) fn share_of(s: &zd_core::Schedule) -> TruckShare {
    TruckShare::from_word(&s.truck_share).unwrap_or_default()
}

/// How a schedule holds it: the usual way, needed soonest, as nothing.
pub(crate) fn share_kept(share: TruckShare) -> &'static str {
    if share == TruckShare::default() { "" } else { share.word() }
}

/// The same from a word a person or a script gave.
pub(crate) fn share_from(word: &str) -> Result<TruckShare, CommandError> {
    TruckShare::from_word(word).ok_or_else(|| CommandError::Invalid(format!("trucks shared {word:?}: soonest or evenly")))
}

fn attr_is(a: &zd_core::Attributes, key: &str, value: &str) -> bool {
    matches!(a.get(key), Some(zd_core::AttrValue::Text(t)) if t == value)
}

/// The tables a schedule reads, as they are in the project.
#[derive(Clone, Copy)]
pub(crate) struct Given<'a> {
    pub table: &'a Table,
    pub processes: &'a Table,
    pub rates: &'a Table,
    pub paths: Option<&'a Table>,
    pub sorts: Option<&'a Table>,
    pub equipment: Option<&'a Table>,
    pub calendars: &'a Table,
    pub downtime: Option<&'a Table>,
    pub dependencies: Option<&'a Table>,
    pub sets: Option<&'a Table>,
    pub names: Option<&'a Table>,
    pub groups: Option<&'a Table>,
    /// Where the leaves are in plan and the project's strings, when a Groups row asks.
    pub places: Option<&'a zd_sched::Places>,
    /// The project's parameter tables by name, for setup cells naming a parameter's column (0122, D2b).
    pub params: Option<&'a zd_sched::Params>,
    /// The truck fleets and cycle times (0136), and whether they limit it.
    pub trucks: Option<&'a Table>,
    pub cycles: Option<&'a Table>,
    /// The dumps, what goes to them and what opens them (0139).
    pub dumps: Option<&'a Table>,
    pub tips: Option<&'a Table>,
    pub releases: Option<&'a Table>,
    /// The roads and truck speeds (0139), and where the roads, the blocks and the dumps are.
    pub roads: Option<&'a Table>,
    pub speeds: Option<&'a Table>,
    pub ground: Option<&'a Arc<zd_sched::roads::Ground>>,
    /// Where the leaves' solids are along their strips, for a rolling ramp (0142).
    pub strips: Option<&'a Arc<zd_sched::StripGround>>,
    pub dump_strips: Option<&'a Arc<zd_sched::StripGround>>,
    pub truck_limit: bool,
    pub truck_share: TruckShare,
}

/// The project's parameter tables by name, for setup cells like `Area settings › lag_days` (0122, D2b).
pub(crate) fn params_for<'a>(objects: impl IntoIterator<Item = &'a zd_core::Object>) -> zd_sched::Params {
    zd_sched::Params::new(
        objects
            .into_iter()
            .filter_map(|o| match &o.body {
                Body::ParameterTable(t) => Some((o.name.clone(), t.clone())),
                _ => None,
            })
            .collect(),
    )
}

/// Whether a Groups table has a row placed in plan (inside a string, split by lines).
pub(crate) fn groups_in_plan(groups: &Table) -> bool {
    groups.columns.iter().filter(|c| c.name.eq_ignore_ascii_case("how")).any(|c| match &c.values {
        zd_core::ColumnValues::Text(v) => v.iter().flatten().any(|w| matches!(w.trim().to_ascii_lowercase().as_str(), "inside" | "split lines" | "split")),
        _ => false,
    })
}

/// The project's strings in plan, for groups made inside a string or split by lines.
pub(crate) fn plan_strings<'a>(objects: impl IntoIterator<Item = &'a zd_core::Object>, layer_of: &dyn Fn(&zd_core::Object) -> String) -> Vec<zd_sched::PlanString> {
    objects
        .into_iter()
        .filter_map(|o| match &o.body {
            Body::String(p) => Some(zd_sched::PlanString { name: o.name.clone(), layer: layer_of(o), closed: p.closed, points: p.vertices.iter().map(|v| [v[0], v[1]]).collect() }),
            _ => None,
        })
        .collect()
}

/// Where the scheduled table's leaves are in plan: each leaf's solids' extent together, none for a leaf with no solid.
pub(crate) fn leaf_extents<'a>(objects: impl IntoIterator<Item = &'a zd_core::Object>, table_object: &zd_core::Object, table: &Table) -> Vec<Option<[f64; 4]>> {
    let level_names = zd_core::leaves::levels(table);
    let words = table.level_words();
    let mut row_of: std::collections::HashMap<Vec<String>, usize> = std::collections::HashMap::new();
    let by_name: Vec<Vec<String>> = level_names.iter().map(|l| table.level_names().iter().position(|k| k == l).map(|k| words[k].clone()).unwrap_or_else(|| vec![String::new(); table.rows()])).collect();
    for r in 0..table.rows() {
        row_of.entry(by_name.iter().map(|w| w[r].clone()).collect()).or_insert(r);
    }
    let leaves = zd_core::leaves::TableLeaves::new(table, &table_object.attributes, &std::collections::BTreeMap::new());
    let mut extents: Vec<Option<[f64; 4]>> = vec![None; table.rows()];
    for o in objects {
        let Body::Solid(s) = &o.body else { continue };
        let Some(r) = leaves.leaf(&o.attributes).and_then(|l| row_of.get(&l).copied()) else { continue };
        let Some(b) = s.mesh().bounds() else { continue };
        extents[r] = Some(match extents[r] {
            None => [b.min[0], b.min[1], b.max[0], b.max[1]],
            Some(e) => [e[0].min(b.min[0]), e[1].min(b.min[1]), e[2].max(b.max[0]), e[3].max(b.max[1])],
        });
    }
    extents
}

/// The tables with their calculated columns worked out, where any are: each setup table's every one, the scheduled
/// table's those the setup names. What a formula stopped on in the scheduled table is said.
pub(crate) struct Worked {
    pub table: Option<Table>,
    processes: Option<Table>,
    rates: Option<Table>,
    pub paths: Option<Table>,
    sorts: Option<Table>,
    equipment: Option<Table>,
    calendars: Option<Table>,
    downtime: Option<Table>,
    pub dependencies: Option<Table>,
    sets: Option<Table>,
    names: Option<Table>,
    groups: Option<Table>,
    trucks: Option<Table>,
    cycles: Option<Table>,
    dumps: Option<Table>,
    tips: Option<Table>,
    pub(super) releases: Option<Table>,
    pub roads: Option<Table>,
    speeds: Option<Table>,
    /// The formulas its rates and cycle times have for each block (0155).
    pub for_blocks: Vec<ForBlocks>,
    pub said: Vec<String>,
}

impl Worked {
    pub fn tables<'a>(&'a self, g: Given<'a>) -> SetupTables<'a> {
        SetupTables {
            table: self.table.as_ref().unwrap_or(g.table),
            processes: self.processes.as_ref().unwrap_or(g.processes),
            rates: self.rates.as_ref().unwrap_or(g.rates),
            paths: self.paths.as_ref().or(g.paths),
            sorts: self.sorts.as_ref().or(g.sorts),
            equipment: self.equipment.as_ref().or(g.equipment),
            calendars: self.calendars.as_ref().unwrap_or(g.calendars),
            downtime: self.downtime.as_ref().or(g.downtime),
            dependencies: self.dependencies.as_ref().or(g.dependencies),
            sets: self.sets.as_ref().or(g.sets),
            names: self.names.as_ref().or(g.names),
            groups: self.groups.as_ref().or(g.groups),
            places: g.places,
            params: g.params,
            trucks: self.trucks.as_ref().or(g.trucks),
            cycles: self.cycles.as_ref().or(g.cycles),
            dumps: self.dumps.as_ref().or(g.dumps),
            tips: self.tips.as_ref().or(g.tips),
            releases: self.releases.as_ref().or(g.releases),
            roads: self.roads.as_ref().or(g.roads),
            speeds: self.speeds.as_ref().or(g.speeds),
            ground: g.ground,
            strips: g.strips,
            dump_strips: g.dump_strips,
            truck_limit: g.truck_limit,
            truck_share: g.truck_share,
        }
    }
}

/// The calculated columns worked out first, so the schedule reads the numbers the grids show. The setup tables' own
/// (a unit's count a formula, a calendar's hours a lookup into a parameter table) on every row, a row a formula gives
/// nothing refused, not read as an empty cell; then those of the scheduled table the setup names (a process's field, a
/// rate's field, a `where`) on every leaf. A refusal names the scheduled table as `{table}`.
pub(crate) fn work_out(g: Given<'_>, lookup: crate::table_calc::ParameterLookup<'_>) -> Result<Worked, String> {
    let mut w = work_out_setup(g, lookup)?;
    (w.table, w.said) = work_out_table(g.table, &columns_named(g, &w), &w.for_blocks, lookup)?;
    Ok(w)
}

/// The setup tables' part of [`work_out`], the scheduled table left as it is.
pub(crate) fn work_out_setup(g: Given<'_>, lookup: crate::table_calc::ParameterLookup<'_>) -> Result<Worked, String> {
    let some_of = |t: &Table, what: &str, wanted: &dyn Fn(&str) -> bool| -> Result<Option<Table>, String> {
        let cant = |e: String| format!("a calculated column of the {what} table can't be worked out. {e}");
        let filled = on_its_rows(t, what, lookup)?;
        let (worked, said) = crate::table_calc::with_worked_out(filled.as_ref().unwrap_or(t), wanted, lookup).map_err(cant)?;
        if !said.is_empty() {
            return Err(cant(said.join("; ")));
        }
        Ok(worked.or(filled))
    };
    let own = |t: &Table, what: &str| some_of(t, what, &|_| true);
    let cycles = g.cycles.map(|t| own(t, "cycles")).transpose()?.flatten();
    let tips = g.tips.map(|t| own(t, "tips")).transpose()?.flatten();
    let releases = g.releases.map(|t| own(t, "releases")).transpose()?.flatten();
    // Of the dumps' own columns, their room and those the lines, the releases and the cycle times name.
    let naming: Vec<&Table> = [tips.as_ref().or(g.tips), releases.as_ref().or(g.releases), cycles.as_ref().or(g.cycles)].into_iter().flatten().collect();
    let of_dumps = names_in_setup(&naming, g.params);
    let dumps = g.dumps.map(|t| some_of(t, "dumps", &|n| n.eq_ignore_ascii_case("room") || of_dumps.contains(&n.to_lowercase()))).transpose()?.flatten();
    let rates = own(g.rates, "rates")?;
    let for_blocks = for_blocks(|part| match part {
        "rates" => Some(rates.as_ref().unwrap_or(g.rates)),
        "cycles" => cycles.as_ref().or(g.cycles),
        _ => None,
    }, lookup)?;
    Ok(Worked {
        table: None,
        processes: own(g.processes, "processes")?,
        rates,
        for_blocks,
        paths: g.paths.map(|t| own(t, "paths")).transpose()?.flatten(),
        sorts: g.sorts.map(|t| own(t, "sorts")).transpose()?.flatten(),
        equipment: g.equipment.map(|t| own(t, "equipment")).transpose()?.flatten(),
        calendars: own(g.calendars, "calendars")?,
        downtime: g.downtime.map(|t| own(t, "downtime")).transpose()?.flatten(),
        dependencies: g.dependencies.map(|t| own(t, "dependencies")).transpose()?.flatten(),
        sets: g.sets.map(|t| own(t, "sets")).transpose()?.flatten(),
        names: g.names.map(|t| own(t, "names")).transpose()?.flatten(),
        groups: g.groups.map(|t| own(t, "groups")).transpose()?.flatten(),
        trucks: g.trucks.map(|t| own(t, "trucks")).transpose()?.flatten(),
        cycles,
        dumps,
        tips,
        releases,
        roads: g.roads.map(|t| own(t, "roads")).transpose()?.flatten(),
        speeds: g.speeds.map(|t| own(t, "speeds")).transpose()?.flatten(),
        said: Vec::new(),
    })
}

/// The scheduled table's calculated columns a setup names, lower case, from its tables worked out.
pub(crate) fn columns_named(g: Given<'_>, w: &Worked) -> std::collections::BTreeSet<String> {
    let mut setup = vec![w.processes.as_ref().unwrap_or(g.processes), w.rates.as_ref().unwrap_or(g.rates)];
    if let Some(d) = w.paths.as_ref().or(g.paths) {
        setup.push(d);
    }
    if let Some(d) = w.dependencies.as_ref().or(g.dependencies) {
        setup.push(d);
    }
    if let Some(d) = w.groups.as_ref().or(g.groups) {
        setup.push(d);
    }
    // A set's pits and a name's places are filter words, so may name one.
    setup.extend(w.sets.as_ref().or(g.sets));
    setup.extend(w.names.as_ref().or(g.names));
    // A cycle time may be a field, and its place names some.
    setup.extend(w.cycles.as_ref().or(g.cycles));
    // So may the waste a dump line takes, the RL it goes by, and what opens a dump.
    setup.extend(w.tips.as_ref().or(g.tips));
    setup.extend(w.releases.as_ref().or(g.releases));
    let mut named = names_in_setup(&setup, g.params);
    // Those a paths row or a sort orders, groups or picks by, set in words of their own (`cv down`, `waste / coal up`).
    named.extend(zd_sched::paths::fields_named(w.paths.as_ref().or(g.paths), w.sorts.as_ref().or(g.sorts)).iter().map(|n| n.to_lowercase()));
    g.table.calculated.iter().map(|c| c.name.to_lowercase()).filter(|n| named.contains(n)).collect()
}

/// The scheduled table's part of [`work_out`]: the table with those columns worked out and one for each formula for a block
/// (none where it has none of them), and what a formula stopped on.
pub(crate) fn work_out_table(table: &Table, named: &std::collections::BTreeSet<String>, for_blocks: &[ForBlocks], lookup: crate::table_calc::ParameterLookup<'_>) -> Result<(Option<Table>, Vec<String>), String> {
    let (mut worked, mut said) = crate::table_calc::with_worked_out(table, &|n| named.contains(&n.to_lowercase()), lookup).map_err(|e| format!("a calculated column of {{table}} can't be worked out. {e}"))?;
    if !for_blocks.is_empty() {
        said.extend(on_blocks(worked.get_or_insert_with(|| table.clone()), for_blocks, lookup)?);
    }
    Ok((worked, said))
}

fn table_of<'a>(inputs: &'a Inputs<'_>, id: ObjectId, what: &str) -> Result<(&'a Arc<zd_core::Object>, &'a Arc<Table>), CommandError> {
    let object = inputs.object(id)?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::Invalid(format!("the {what} {} isn't a table", object.name))),
    }
}

/// Every name the setup may give a column of the scheduled table by, lower case: each word of the processes, rates and
/// dependencies tables (a process's field, a rate that's a field's name), the names each `where` filters on, and the
/// filters of each parameter table a cell names (`Area settings › n`).
fn names_in_setup(tables: &[&Table], params: Option<&zd_sched::Params>) -> std::collections::BTreeSet<String> {
    let mut names = std::collections::BTreeSet::new();
    for t in tables {
        for c in &t.columns {
            let zd_core::ColumnValues::Text(cells) = &c.values else { continue };
            for cell in cells.iter().flatten().map(|w| w.trim()).filter(|w| !w.is_empty()) {
                let named = cell.rsplit_once(':').map_or(cell, |(_, v)| v);
                if let (Some(p), Some(r)) = (params, zd_sched::ParamRef::read(named))
                    && let Some((_, t)) = p.named(&r.table)
                {
                    names.extend(t.filters.iter().map(|f| f.to_lowercase()));
                }
                names.insert(cell.to_lowercase());
                // The column a cell moves (`Dig rate × 1.1`, 0137).
                names.extend(zd_sched::moved::moved(cell).map(|(name, _)| name.to_lowercase()));
                // The RL a dump line goes by (`low to low: RL`, 0139).
                names.extend(cell.split_once(':').filter(|(w, _)| w.trim().eq_ignore_ascii_case("low to low")).map(|(_, f)| f.trim().to_lowercase()));
                if cell.contains(':')
                    && let Ok(filter) = zd_core::filter_from_words(cell)
                {
                    names.extend(filter.keys().map(|k| k.to_lowercase()));
                }
            }
        }
    }
    names
}

/// Whether a table can be scheduled as to its structure: levels, names and positions, the lines of Ready for a
/// schedule a schedule follows. Which fields are worked is the processes table's to say.
pub fn structure_not_ready(table: &Table) -> Vec<String> {
    let ready = crate::table_ready::table_ready(table, 0);
    ready
        .lines
        .iter()
        .filter(|l| !l.ok && matches!(l.line, crate::table_ready::ReadyLine::Levels | crate::table_ready::ReadyLine::Nodes | crate::table_ready::ReadyLine::Positions))
        .map(|l| format!("{}: {}", l.title, l.said))
        .collect()
}

impl Command for RunSchedule {
    type Params = RunScheduleParams;
    const NAME: &'static str = "schedule.run";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Schedule a table from its setup: processes linked to its fields, rates that say which unit may do which task where, calendars and downtime; a task a process on each leaf or blast unit, linked by the dependencies' rules; writes the event log and tables by month, quarter, year and leaf",
            inputs: vec![
                Field::object("table", ObjectKind::Table, "The table scheduled, ready for a schedule"),
                Field::object("processes", ObjectKind::Table, "Processes: process, order, digs, field (any number field), on"),
                Field::object("rates", ObjectKind::Table, "Rates: unit (a unit or class), process, where, rate an operating hour (or a field)"),
                Field::object("paths", ObjectKind::Table, "Paths, if any (0130 S5): unit (or class), line, process, place, advance: where each unit goes and in what order; group, groups by, stay, claim, pick, label and note where a line uses them (0133); deadhead, a walk between lines and how long it takes, like 36 h (0141)"),
                Field::object("sorts", ObjectKind::Table, "Sorts, if any (0133): sort, by: a name a path line's order may use and what it goes by"),
                Field::object("equipment", ObjectKind::Table, "Equipment, if any: unit, class, calendar, arrives, leaves, count (a factor on its hours)"),
                Field::object("calendars", ObjectKind::Table, "Calendars: calendar, from, hours a day, availability, utilisation, count (a factor on its units' hours)"),
                Field::object("downtime", ObjectKind::Table, "Downtime, if any: who (a calendar, class or unit), from, to, hours, reason"),
                Field::object("dependencies", ObjectKind::Table, "Dependencies, if any: a row a rule (process order, down the stack, along the strip, blocks level, across strips, blast unit, hold, link, before), with on, processes, where, group, horizon, order, within, at, lag, until, from, to; before (0134) finishes the place in from before the one in to starts, `strip: +1` there the next strip there is, `seam: to Upper` everything down to it; set and note where a row uses them"),
                Field::object("sets", ObjectKind::Table, "Sets of dependencies, if any (0134): set, pits: the pits that go by a set's rules; a rule in no set is for every pit"),
                Field::object("names", ObjectKind::Table, "Shared names, if any (0134): name, where: one name for what pits call by different words, a row a place, in the deposit's order from the top down"),
                Field::object("groups", ObjectKind::Table, "Groups, if any (0122): a row a way to group the leaves (range, inside, every, length, split lines, field), with grouping, group, how, value, where, order; each grouping read by the rules as a level"),
                Field::object("trucks", ObjectKind::Table, "Trucks, if any (0136): fleet, from (a date), trucks, calendar, waste (BCM a load), coal (t a load): how many there are from a day on"),
                Field::object("cycles", ObjectKind::Table, "Cycle times, if any (0136): unit (or class), process, where, from, to, minutes (or a field of the table): a truck's whole cycle, the first row that fits; processes say what they load in `truck load` (waste, coal or no), equipment the fleet a unit loads in `truck fleet` and its place in line in `truck priority`; `dump` where a time is for waste to one dump (0139)"),
                Field::object("dumps", ObjectKind::Table, "Dumps, if any (0139): a table of dump blocks, its levels their names, each block's room in `room` or its volume, filled in the table's order from the bottom lift up"),
                Field::object("tips", ObjectKind::Table, "What goes to the dumps (0139): process, where, dumps, from, to, pick (shortest, order or low to low), swell, note; a line a row, the first that takes the waste and has room going first; waste no line names isn't followed"),
                Field::object("releases", ObjectKind::Table, "What opens a dump (0139): dump, after (a place in the scheduled table, `strip: same` or `strip: +1` counted from the dump's own), process, after dump, lag, from, ramp, up, note; every row that fits a dump must be met. A row with a ramp keeps one in the dumps instead (0142): its name in `ramp`, its way up in `up` (`blocks 1 to 7`, `blocks 5 to 2, then back 3 to 5`, `from block 1 east, at 10 %`), for the dumps and strips in `dump`"),
                Field::object("roads", ObjectKind::Table, "Roads, if any (0139): road (a string's name), from, to (the days it's open), limit (km/h), resistance (rolling, %): with the speeds, a waste load's cycle time to a dump is worked out by the quickest way there loaded and back empty; a typed cycle time still wins"),
                Field::object("speeds", ObjectKind::Table, "Truck speeds, if any (0139): fleet (empty, every one), grade (%, down below zero), loaded, empty (km/h), a row a grade; the trucks table gives each fleet its fixed minutes and site factor"),
            ],
            params: vec![
                Field::new("schedule", FieldType::Text, "A schedule: its tables, name and layer, its earlier tables revised"),
                Field::new("name", FieldType::Text, "The schedule's name"),
                Field::new("layer", FieldType::Text, "The layer its tables go on"),
                Field::new("truck_limit", FieldType::Text, "Whether the trucks limit it: true or false; the schedule's own where it isn't said"),
                Field::new("truck_share", FieldType::Text, "Who has them when there aren't enough, after coal: soonest (the waste needed soonest first) or evenly; the schedule's own where it isn't said"),
            ],
            outputs: vec![
                Field::object("output", ObjectKind::Table, "The output schedule: a row a unit on a task, or on each dump block its waste went to, what it did, its hours, rate, when it started and finished and why; its periods cut from it when shown"),
                Field::object("dumps", ObjectKind::Table, "With dumps, a row a dump block: its room, what was tipped in it, when it opened, was started and was full, and why where it wasn't used"),
            ],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let picked = picked(inputs, p)?;
        let name = picked.name.as_str();
        if name.is_empty() {
            return Err(CommandError::Invalid("the schedule needs a name".into()));
        }
        let (table_object, table) = table_of(inputs, picked.table, "table scheduled")?;
        let (_, processes) = table_of(inputs, picked.processes, "processes table")?;
        let (_, rates) = table_of(inputs, picked.rates, "rates table")?;
        let (_, calendars) = table_of(inputs, picked.calendars, "calendars table")?;
        let paths = picked.paths.map(|id| table_of(inputs, id, "paths table").map(|(_, t)| t)).transpose()?;
        let sorts = picked.sorts.map(|id| table_of(inputs, id, "sorts table").map(|(_, t)| t)).transpose()?;
        let equipment = picked.equipment.map(|id| table_of(inputs, id, "equipment table").map(|(_, t)| t)).transpose()?;
        let downtime = picked.downtime.map(|id| table_of(inputs, id, "downtime table").map(|(_, t)| t)).transpose()?;
        let dependencies = picked.dependencies.map(|id| table_of(inputs, id, "dependencies table").map(|(_, t)| t)).transpose()?;
        let sets = picked.sets.map(|id| table_of(inputs, id, "sets table").map(|(_, t)| t)).transpose()?;
        let names = picked.names.map(|id| table_of(inputs, id, "names table").map(|(_, t)| t)).transpose()?;
        let groups = picked.groups.map(|id| table_of(inputs, id, "groups table").map(|(_, t)| t)).transpose()?;

        let trucks = picked.trucks.map(|id| table_of(inputs, id, "trucks table").map(|(_, t)| t)).transpose()?;
        let cycles = picked.cycles.map(|id| table_of(inputs, id, "cycles table").map(|(_, t)| t)).transpose()?;
        let dumps = picked.dumps.map(|id| table_of(inputs, id, "dumps table").map(|(_, t)| t)).transpose()?;
        let tips = picked.tips.map(|id| table_of(inputs, id, "tips table").map(|(_, t)| t)).transpose()?;
        let releases = picked.releases.map(|id| table_of(inputs, id, "releases table").map(|(_, t)| t)).transpose()?;
        let roads = picked.roads.map(|id| table_of(inputs, id, "roads table").map(|(_, t)| t)).transpose()?;
        let speeds = picked.speeds.map(|id| table_of(inputs, id, "truck speeds table").map(|(_, t)| t)).transpose()?;

        let not_ready = inputs.setups().not_ready(table);
        if !not_ready.is_empty() {
            return Err(CommandError::Invalid(format!("{} isn't ready for a schedule. {}", table_object.name, not_ready.join(". "))));
        }

        let started = std::time::Instant::now();
        let parts = SetupParts {
            table: table.clone(),
            processes: processes.clone(),
            rates: rates.clone(),
            paths: paths.cloned(),
            sorts: sorts.cloned(),
            equipment: equipment.cloned(),
            calendars: calendars.clone(),
            downtime: downtime.cloned(),
            dependencies: dependencies.cloned(),
            sets: sets.cloned(),
            names: names.cloned(),
            groups: groups.cloned(),
            trucks: trucks.cloned(),
            cycles: cycles.cloned(),
            dumps: dumps.cloned(),
            tips: tips.cloned(),
            releases: releases.cloned(),
            roads: roads.cloned(),
            speeds: speeds.cloned(),
            truck_limit: picked.truck_limit,
            truck_share: picked.truck_share,
            blend: Default::default(),
        };
        let checked = inputs.setups().check(inputs.project(), table_object, &parts, inputs).map_err(|e| CommandError::Invalid(format!("{name}: {}", e.replace("{table}", &table_object.name))))?;
        let calc_said = checked.said.clone();
        let check = &checked.check;
        if !check.ready() {
            let stops = if calc_said.is_empty() { String::new() } else { format!(" ({})", calc_said.join("; ")) };
            return Err(CommandError::Invalid(format!("{name} can't run until its setup is checked. {}{stops}", check.refusal())));
        }
        let ready = check.prepared.as_ref().expect("a check that passes prepares the run");
        let (plan, fleet, line, clocks) = (&ready.plan, &ready.fleet, &ready.line, &ready.clocks);
        let haulage = ready.haulage.as_deref();
        let mut done = zd_sched::sequence_with(plan, &ready.reach, clocks, line, haulage, ready.truck_limit, ready.dumps.as_deref());
        let trucks_ran = haulage.map(|h| zd_sched::TruckRun::new(h, ready.truck_limit, std::mem::take(&mut done.far)));
        let events = &done.events;
        if events.is_empty() {
            let held: Vec<String> = (0..fleet.units.len()).flat_map(|u| deadheads_said(ready, u, &done)).collect();
            return Err(CommandError::Invalid(if held.is_empty() { format!("{name}: no unit could do any task in its hours") } else { format!("{name}: no unit could do any task. {}", held.join(". ")) }));
        }
        let end = events.iter().map(|e| e.finish).fold(0.0, f64::max);
        let ms = started.elapsed().as_secs_f64() * 1000.0;

        let mut output = output_table(ready, &done);
        output.check().map_err(|e| CommandError::Invalid(format!("the output is out of shape: {e}")))?;

        let setup = zd_core::Schedule {
            table: Some(picked.table),
            processes: Some(picked.processes),
            rates: Some(picked.rates),
            calendars: Some(picked.calendars),
            equipment: picked.equipment,
            downtime: picked.downtime,
            dependencies: picked.dependencies,
            sets: picked.sets,
            names: picked.names,
            groups: picked.groups,
            trucks: picked.trucks,
            cycles: picked.cycles,
            dumps: picked.dumps,
            tips: picked.tips,
            releases: picked.releases,
            roads: picked.roads,
            speeds: picked.speeds,
            truck_limit: picked.truck_limit,
            truck_share: share_kept(picked.truck_share).into(),
            ..Default::default()
        };
        // Every process's work adds back to the table's total: taken from it, never worked out again.
        let ran = OutputOf { name, table_object, project: inputs.project(), setup: &setup, schedule: picked.schedule };
        let attributes = output_attributes(&ran, ready, &done, trucks_ran.as_ref());
        let mine = |o: &&std::sync::Arc<zd_core::Object>, what: &str| {
            matches!(o.body, Body::Table(_)) && attr_is(&o.attributes, SCHEDULE_ATTRIBUTE, name) && attr_is(&o.attributes, SCHEDULE_TABLE_ATTRIBUTE, what)
        };
        let earlier = inputs.objects().find(|o| mine(o, OUTPUT_TABLE));
        let kept_said = match earlier.filter(|_| picked.again).map(|o| &o.body) {
            Some(Body::Table(t)) => keep_put_on(&mut output, t),
            _ => Vec::new(),
        };
        let mut changes = vec![match earlier.filter(|_| picked.again) {
            // A schedule run again writes its output's next revision: one undo puts the last run back.
            Some(o) => Change::Revise { id: o.id, base: o.revision, name: None, layer: None, attributes: Some(attributes), body: Some(Body::Table(Arc::new(output))) },
            None => Change::Create { name: format!("{name} {OUTPUT_TABLE}"), layer: picked.layer.clone(), attributes, body: Body::Table(Arc::new(output)) },
        }];
        // The tables a run before S3 wrote go when it runs again: the output holds all they did.
        if picked.again {
            changes.extend(inputs.objects().filter(|o| OLDER_RESULT_TABLES.iter().any(|w| mine(o, w))).map(|o| Change::Delete { id: o.id, base: o.revision }));
        }
        // What went in each dump, beside it (0139); the last run's goes with a run that has none.
        let earlier = inputs.objects().find(|o| mine(o, DUMPS_TABLE)).filter(|_| picked.again);
        changes.extend(filled_change(ready, &done, name, picked.schedule, &picked.layer, earlier)?);
        let mut outcome = Outcome::new(changes);
        let dug = events.iter().map(|e| e.task).collect::<std::collections::HashSet<_>>().len();
        let mut lines = vec![format!(
            "{name}: {} tasks on {} units, {} to {} ({}; {ms:.0} ms)",
            amount(dug as f64),
            fleet.units.len(),
            when(line.at(0.0)),
            when(line.at(end)),
            plan.links_said(),
        )];
        lines.extend(Some(plan.needed_said().trim().to_string()).filter(|s| !s.is_empty()));
        lines.extend(calc_said);
        lines.extend(kept_said);
        // A formula that reads a dug date has it from the run before, so a run never goes round in circles (0152).
        for (id, run) in &checked.runs {
            let of = inputs.project().object(*id).map_or("a scenario", |o| o.name.as_str());
            lines.push(match run {
                Some(n) => format!("Its formulas read {of}'s run {n}, as it stood before this one"),
                None => format!("Its formulas read {of}'s last run, and it hadn't been run yet"),
            });
        }
        if plan.ramps.any() {
            lines.push(plan.ramps.said(plan));
            let dug = super::schedule_case_ramps::dug_by(plan, events);
            let trapped = zd_sched::no_way_out(&plan.ramps, &dug);
            let first = trapped.first().and_then(|&r| dug[r]).map_or_else(String::new, |d| format!(" The first is on {}.", when(line.at(d[0]))));
            lines.push(format!("A way out for trucks: {}{first}", zd_sched::no_way_out_said(plan, &trapped)));
        }
        for (k, process) in plan.processes.iter().enumerate() {
            let did: f64 = events.iter().filter(|e| plan.tasks[e.task].process == k).map(|e| e.quantity).sum();
            let unit = &plan.units[k];
            let agrees = if (did - plan.totals[k]).abs() <= 1e-9 * plan.totals[k].abs().max(1.0) { "equal to the table's total".to_string() } else { format!("the table holds {}", amount(plan.totals[k])) };
            lines.push(format!("{}: {} {unit} from {}, {agrees}", process.name, amount(did), process.field));
        }
        if let Some(&first) = done.undone.first() {
            let n = amount(done.undone.len() as f64);
            // With nowhere to tip, that's what stopped it, not the units' hours.
            lines.push(match done.nowhere.first() {
                Some(&stuck) => format!("{n} tasks not done, {} of them with nowhere to tip and what waits for those behind them: first {}", amount(done.nowhere.len() as f64), plan.task_words(stuck)),
                None => format!("{n} tasks not done: no unit could finish them in its hours, first {}", plan.task_words(first)),
            });
        }
        // Each unit's hours to the schedule's end, from rostered to worked.
        for (u, unit) in fleet.units.iter().enumerate() {
            let worked: f64 = events.iter().filter(|e| e.unit == u).map(|e| e.worked).sum();
            let h = clocks[u].hours_to(end);
            if worked <= 0.0 {
                lines.push(format!("{}: never used ({} operating hours to the end)", unit.name, amount(h.operating)));
                lines.extend(deadheads_said(ready, u, &done));
                continue;
            }
            let share = if h.operating > 0.0 { worked / h.operating * 100.0 } else { 0.0 };
            lines.push(format!(
                "{}: {} h rostered, {} lost to downtime, {} available, {} operating, {} worked ({share:.0} % of operating)",
                unit.name,
                amount(h.rostered),
                amount(h.lost),
                amount(h.available),
                amount(h.operating),
                amount(worked)
            ));
            lines.extend(waits_said(ready, u, &done.waits));
            lines.extend(deadheads_said(ready, u, &done));
        }
        if let (Some(h), Some(ran)) = (haulage, &trucks_ran) {
            lines.extend(trucks_said(h, ran, fleet, events, end));
        }
        if let Some(free) = done.free_end {
            let late = (end - free) / 24.0;
            let by = if late.abs() < 0.05 { "the same day as".to_string() } else { format!("{} {} than", days_said(late.abs()), if late > 0.0 { "later" } else { "sooner" }) };
            lines.push(format!("It ends {by} it would with no truck limit, on {}", when(line.at(free))));
        }
        if let Some(d) = ready.dumps.as_deref() {
            lines.extend(dumps_said(d, &done, ready, end));
        }
        for &u in &done.short {
            let short_of = match (ready.truck_limit, ready.dumps.is_some()) {
                (true, true) => "short of trucks or somewhere to tip",
                (false, true) => "with nowhere to tip",
                _ => "short of trucks",
            };
            lines.push(format!("{}: passed over tasks it would have left unfinished, {short_of}, when it or they left", fleet.units[u].name));
        }
        outcome.said(lines);
        Ok(outcome)
    }
}

/// What went to the dumps: how much of their room is taken, what waited for one, and what never found one.
fn dumps_said(d: &zd_sched::Dumps, done: &zd_sched::Sequenced, ready: &zd_sched::Prepared, end: f64) -> Vec<String> {
    if done.fills.is_empty() {
        return Vec::new();
    }
    let (room, loose): (f64, f64) = (d.needs(&ready.plan).1, done.fills.iter().map(|f| f.loose).sum());
    let used = done.fills.iter().filter(|f| f.first.is_some()).count();
    let mut lines = vec![format!("Dumps: {} m³ tipped in {} of {} dump blocks, {:.0} % of their {} m³", amount(loose), amount(used as f64), amount(d.room.len() as f64), if room > 0.0 { loose / room * 100.0 } else { 0.0 }, amount(room))];
    for (u, unit) in ready.fleet.units.iter().enumerate() {
        let stood: f64 = done.events.iter().filter(|e| e.unit == u).map(|e| e.stood).sum();
        if stood > 0.0 {
            lines.push(format!("{}: stood {} operating hours with nowhere to tip", unit.name, amount(stood)));
        }
    }
    if d.ramps().any() {
        let stuck = d.no_way_up(&done.fills);
        let first = stuck.first().and_then(|&b| done.fills[b].first).map_or_else(String::new, |h| format!(" The first was on {}.", when(ready.line.at(h))));
        lines.push(format!("A way up the dumps for trucks: {}{first}", d.no_way_up_said(&stuck)));
    }
    if let Some(&first) = done.nowhere.first() {
        let what = ready.plan.task_words(first);
        let n = done.nowhere.len();
        lines.push(format!("{} task{} had nowhere to tip when it ended on {}, first {what}", amount(n as f64), if n == 1 { "" } else { "s" }, when(ready.line.at(end))));
    }
    lines
}

/// Each fleet's truck hours to the schedule's end, and what each unit waited for them, in a line each.
fn trucks_said(h: &zd_sched::Haulage, ran: &zd_sched::TruckRun, fleet: &zd_sched::inputs::Fleet, events: &[zd_sched::Event], end: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for (f, trucks) in h.fleets.iter().enumerate() {
        let on = || events.iter().filter_map(|e| e.haul.filter(|x| x.fleet == f).map(|x| (e, x)));
        let used: f64 = on().map(|(e, x)| e.worked * x.trucks).sum();
        let there = trucks.clock.op_at(end);
        if used <= 0.0 {
            lines.push(format!("{}: never used ({} truck hours to the end)", trucks.name, amount(there)));
            continue;
        }
        let share = if there > 0.0 { used / there * 100.0 } else { 0.0 };
        if !ran.limited {
            lines.push(format!("{}: {} truck hours wanted of {} ({share:.0} %); the truck limit is off", trucks.name, amount(used), amount(there)));
            continue;
        }
        lines.push(format!("{}: {} truck hours used of {} ({share:.0} %)", trucks.name, amount(used), amount(there)));
        for (u, unit) in fleet.units.iter().enumerate() {
            let waited: f64 = on().filter(|(e, _)| e.unit == u).map(|(e, _)| e.waited).sum();
            if waited > 0.0 {
                lines.push(format!("{}: waited {} operating hours for {}", unit.name, amount(waited), trucks.name));
            }
        }
    }
    lines
}
