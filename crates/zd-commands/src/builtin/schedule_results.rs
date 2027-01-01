//! What a schedule's Results tab shows (decision 0100, S2; 0120; 0130, S3): read from the one output its last run wrote,
//! its periods (each one the scenario is reported by, 0154) cut from it when shown, by the operating
//! hours its units' clocks counted, with the scenario's reporting fields (S4) cut by the same shares. The tasks go as columns of numbers (a unit, a process, a leaf, a start and a finish
//! each) for the Gantt; a task's words and why it started then are read one at a time, as the Gantt is hovered.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use chrono::{Duration, NaiveDateTime};
use serde::Serialize;
use zd_core::{AttrValue, Attributes, Body, ColumnValues, ObjectId, Project, Table};
use zd_sched::periods::{Cut, Grain, PeriodEdges, ReportingRow, TaskSpans, Until, level_column_in, level_said};
use zd_sched::{Timeline, UnitClock};

use super::schedule::{OLDER_RESULT_TABLES, OUTPUT_TABLE, SCHEDULE_ATTRIBUTE, SCHEDULE_TABLE_ATTRIBUTE, UNIT_CLOCKS_ATTRIBUTE};
use super::schedule_held::SetupCache;
use super::schedule_setup::ResultTableView;
use crate::table_measures::{MeasuresDug, on_a_run};

/// The tables a schedule's run wrote: its output, and any a run before S3 wrote (events, by month, by quarter, by
/// year, by leaf) not yet brought up. `objects` are the project's, its solids left out or not.
pub(crate) fn result_tables<'a>(objects: impl IntoIterator<Item = &'a std::sync::Arc<zd_core::Object>>, schedule: &str) -> Vec<ResultTableView> {
    let text = |a: &Attributes, key: &str| match a.get(key) {
        Some(AttrValue::Text(t)) => Some(t.clone()),
        _ => None,
    };
    let order: Vec<&str> = std::iter::once(OUTPUT_TABLE).chain(OLDER_RESULT_TABLES).collect();
    let mut results: Vec<ResultTableView> = objects
        .into_iter()
        .filter(|r| matches!(r.body, Body::Table(_)) && text(&r.attributes, SCHEDULE_ATTRIBUTE).as_deref() == Some(schedule))
        .filter_map(|r| text(&r.attributes, SCHEDULE_TABLE_ATTRIBUTE).map(|what| ResultTableView { what, id: r.id, name: r.name.clone() }))
        .collect();
    results.sort_by_key(|r| order.iter().position(|w| *w == r.what).unwrap_or(order.len()));
    results
}

/// A schedule's results.
#[derive(Debug, Clone, Serialize)]
pub struct ScheduleResultsView {
    pub id: ObjectId,
    pub name: String,
    /// The schedule's first day, `2027-01-30`: clock hour 0 is its midnight.
    pub start: String,
    /// When its last task finished, `2027-02-05 20:34`, and as clock hours from the start.
    pub end: String,
    pub end_hour: f64,
    /// The scheduled table's levels, as each task's words are.
    pub levels: Vec<String>,
    /// The units, in the fleet's order.
    pub units: Vec<String>,
    pub processes: Vec<ProcessDoneView>,
    /// Each unit's hours worked and its operating hours to the end, over the whole schedule.
    pub unit_hours: Vec<UnitDoneView>,
    /// The run cut into each period it's reported by, finest first, and into months, quarters and years whether it is or not
    /// (`ticked`), as pages that go by them always have them.
    pub periods: Vec<PeriodsView>,
    /// Every period it could be reported by, finest first, and how many of each the run makes.
    pub reporting: Vec<ReportingView>,
    /// Why the scenario's reporting periods table can't be read, its default used meanwhile; none when it reads.
    pub reporting_said: Option<String>,
    /// Whether the table it schedules has measures of its own (0156), shown in place of the strip ratio worked out here.
    pub measured: bool,
    /// Whether the periods split a task by its units' clocks as the run counted them: false for an output from before
    /// clocks were kept whose setup no longer checks, split by clock hours.
    pub by_operating_hours: bool,
    /// Its reporting fields (S4), beyond what each process did and the strip ratio, each carried by a process's tasks.
    pub fields: Vec<super::schedule_fields::ReportFieldView>,
    /// What of its reporting fields can't be read, or that the table has changed since the run.
    pub fields_said: Vec<String>,
    /// Its reporting fields part, none until one is made.
    pub fields_part: Option<ObjectId>,
    /// Its trucks (0136), where the run had any.
    pub trucks: Option<TrucksRanView>,
    /// The deadheads its units walked (0141), in the order they set off.
    pub deadheads: Vec<super::schedule::DeadheadRan>,
    pub tasks: TasksView,
    /// Each leaf's words at each level, a task's `leaf` an index into these.
    pub leaves: Vec<Vec<String>>,
    /// The output, a row a task.
    pub output: ObjectId,
    pub results: Vec<ResultTableView>,
}

/// What a process did, and what the scheduled table holds of it.
#[derive(Debug, Clone, Serialize)]
pub struct ProcessDoneView {
    pub name: String,
    pub unit: String,
    pub done: f64,
    /// The field's total in the scheduled table, as the run read it; none where it can't be read now.
    pub in_table: Option<f64>,
    pub field: String,
    /// Whether it digs ground, by the scenario's processes now. None counts as digging, as an empty cell does: where it
    /// isn't among them, or where none of the run's processes is down as digging, since something dug the blocks.
    pub digs: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnitDoneView {
    pub unit: String,
    pub worked: f64,
    pub operating: f64,
    /// Those of them it spent walking deadheads (0141).
    pub deadhead: f64,
    pub tasks: usize,
}

/// A period a scenario is or could be reported by: as its table's row would say it, and how many the run makes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportingView {
    pub period: &'static str,
    pub length: f64,
    /// How far it runs, `6 months`; empty for the whole schedule.
    pub to: String,
    pub ticked: bool,
    pub count: usize,
}

/// The output cut into periods, as columns: a row a period.
#[derive(Debug, Clone, Serialize)]
pub struct PeriodsView {
    /// `by shift`, `by day`, `by week`, `by month`, `by quarter` or `by year`.
    pub what: String,
    /// Whether the scenario is reported by them.
    pub ticked: bool,
    /// The clock hour they run to: the schedule's end, or where its shifts, days or weeks stop. What's done after is in
    /// none of them.
    pub until: f64,
    pub labels: Vec<String>,
    pub from: Vec<String>,
    pub to: Vec<String>,
    /// Each period's first clock hour (the start's for the first).
    pub edges: Vec<f64>,
    /// What each process did in each period: `done[process][period]`.
    pub done: Vec<Vec<f64>>,
    /// Each unit's hours worked and operating hours in each period: `[unit][period]`.
    pub worked: Vec<Vec<f64>>,
    pub operating: Vec<Vec<f64>>,
    /// Each unit's operating hours walking deadheads (0141), the same way: neither worked nor waiting.
    pub deadhead: Vec<Vec<f64>>,
    /// How many leaves were finished in each period.
    pub dug: Vec<usize>,
    /// Each reporting field's value in each period, by its rule: `fields[field][period]`.
    pub fields: Vec<Vec<Option<f64>>>,
    /// Its trucks (0136), where it has any: `[fleet][period]`, and what each unit waited for them, `waited[unit][period]`.
    pub trucks: Option<PeriodTrucksView>,
}

/// The trucks of a period: the hours each fleet had, used and was short of, how many would have kept every unit going
/// (none in a period they work no hours), and the operating hours each unit waited.
#[derive(Debug, Clone, Serialize)]
pub struct PeriodTrucksView {
    /// How many trucks each fleet had, on average.
    pub trucks: Vec<Vec<Option<f64>>>,
    pub there: Vec<Vec<f64>>,
    pub used: Vec<Vec<f64>>,
    pub short: Vec<Vec<f64>>,
    pub wanted: Vec<Vec<Option<f64>>>,
    pub waited: Vec<Vec<f64>>,
}

/// A run's truck fleets, and whether they limited it or were only counted.
#[derive(Debug, Clone, Serialize)]
pub struct TrucksRanView {
    pub limited: bool,
    /// Who had them when there weren't enough, after coal: `soonest` or `evenly`.
    pub share: &'static str,
    pub fleets: Vec<String>,
}

/// What a run's output keeps of its trucks, a row a task as its other columns.
pub(crate) struct KeptTrucks {
    pub run: zd_sched::TruckRun,
    fleet: Vec<Option<usize>>,
    place: Vec<usize>,
    wanted: Vec<f64>,
}

impl KeptTrucks {
    /// None for a run with no trucks.
    pub(crate) fn of(output: &zd_core::Object, log: &Table) -> Option<KeptTrucks> {
        let Some(AttrValue::Text(w)) = output.attributes.get(super::schedule::TRUCKS_RAN_ATTRIBUTE) else { return None };
        let run = zd_sched::TruckRun::from_words(w)?;
        let fleet = words(log, zd_sched::trucks::FLEET).iter().map(|n| run.fleets.iter().position(|f| f.name == *n)).collect();
        // Where they went by what's needed soonest each task has a place of its own; else its priority's.
        let place = if run.limited && run.share == zd_sched::TruckShare::Soonest {
            numbers(log, zd_sched::trucks::IN_LINE).iter().map(|x| (x.max(1.0) - 1.0) as usize).collect()
        } else {
            numbers(log, zd_sched::trucks::PLACE).iter().map(|x| run.places.iter().position(|p| p == x).unwrap_or(0)).collect()
        };
        Some(KeptTrucks { fleet, place, wanted: numbers(log, zd_sched::trucks::WANTED), run })
    }

    pub(crate) fn tasks(&self) -> zd_sched::TaskTrucks<'_> {
        zd_sched::TaskTrucks { run: &self.run, fleet: &self.fleet, place: &self.place, wanted: &self.wanted }
    }
}

/// Every task the run placed, a column each, in the event log's order.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TasksView {
    pub unit: Vec<u32>,
    pub process: Vec<u32>,
    pub leaf: Vec<u32>,
    pub start: Vec<f64>,
    pub finish: Vec<f64>,
    /// What each task dug, in its process's unit (SS4: the event log in the dock, what was dug at the date).
    pub done: Vec<f64>,
}

impl TasksView {
    /// How many tasks some rows are: a waste task has a row for every dump block it went to (0139).
    pub(super) fn count(&self, rows: impl Iterator<Item = usize>) -> usize {
        rows.map(|k| (self.process[k], self.leaf[k])).collect::<std::collections::HashSet<_>>().len()
    }
}

/// One task of the event log in words, as the Gantt says it on hover.
#[derive(Debug, Clone, Serialize)]
pub struct TaskWordsView {
    pub unit: String,
    pub process: String,
    pub words: Vec<String>,
    pub done: Option<f64>,
    pub done_unit: String,
    pub hours: Option<f64>,
    pub rate: Option<f64>,
    pub start: String,
    pub finish: String,
    pub why: String,
}

fn table_of(project: &Project, id: ObjectId) -> Option<&Table> {
    match &project.object(id)?.body {
        Body::Table(t) => Some(t),
        _ => None,
    }
}

pub(crate) fn numbers(t: &Table, name: &str) -> Vec<f64> {
    match t.column(name).map(|c| &c.values) {
        Some(ColumnValues::Number(v)) => v.iter().map(|x| x.unwrap_or(0.0)).collect(),
        _ => vec![0.0; t.rows()],
    }
}

pub(crate) fn words(t: &Table, name: &str) -> Vec<String> {
    match t.column(name).map(|c| &c.values) {
        Some(ColumnValues::Text(v)) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        Some(ColumnValues::Number(v)) => v.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
        None => vec![String::new(); t.rows()],
    }
}

/// The names after a prefix of the columns that start with it, in order: `Done\Waste dig` → `Waste dig`.
fn named<'a>(t: &'a Table, prefix: &str) -> Vec<(&'a str, &'a str)> {
    t.columns.iter().filter_map(|c| c.name.strip_prefix(prefix).map(|n| (n, c.name.as_str()))).collect()
}

/// The field each process reads, from the schedule's processes table, and its total in the scheduled table.
fn table_totals(held: Option<&SetupCache>, project: &Project, id: ObjectId) -> HashMap<String, (String, Option<f64>, bool)> {
    let mut totals = HashMap::new();
    let Some(Body::Schedule(s)) = project.object(id).map(|o| &o.body) else { return totals };
    // As they're kept where nothing asked for is calculated: a scheduled table is too wide to copy for a total.
    fn worked<'a>(t: &'a Table, wanted: &dyn Fn(&str) -> bool, project: &Project) -> Cow<'a, Table> {
        crate::table_calc::with_worked_out(t, wanted, project).ok().and_then(|(w, _)| w).map_or(Cow::Borrowed(t), Cow::Owned)
    }
    let Some(processes) = s.processes.and_then(|p| table_of(project, p)).map(|t| worked(t, &|_| true, project)) else { return totals };
    let Ok(processes) = zd_sched::inputs::processes_from_table(&processes) else { return totals };
    let fields = |n: &str| processes.iter().any(|p| p.field.eq_ignore_ascii_case(n));
    let scheduled = s.table.and_then(|t| match (&project.object(t)?.body, held) {
        // Kept: on a large mine's rows a calculated field takes most of a second, and a report asks again at each change.
        (Body::Table(t), Some(held)) => Some(Cow::Owned(held.worked_out(t, project))),
        (Body::Table(t), None) => Some(match worked(t, &fields, project) {
            Cow::Borrowed(_) => Cow::Borrowed(t),
            Cow::Owned(w) => Cow::Owned(Arc::new(w)),
        }),
        _ => None,
    });
    for p in &processes {
        let total = scheduled.as_ref().and_then(|t| {
            let c = t.columns.iter().find(|c| c.name == p.field).or_else(|| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&p.field)))?;
            match &c.values {
                ColumnValues::Number(v) => Some(v.iter().flatten().sum()),
                ColumnValues::Text(_) => None,
            }
        });
        totals.insert(p.name.to_lowercase(), (p.field.clone(), total, p.digs));
    }
    totals
}

/// A schedule's output: a run's from S3 on, else the event log a run before it wrote, not yet brought up.
pub(crate) fn output_of<'a>(project: &'a Project, schedule: &str) -> Option<(&'a zd_core::Object, &'a Table)> {
    let results = result_tables(project.objects(), schedule);
    [OUTPUT_TABLE, "events"].iter().find_map(|what| {
        let r = results.iter().find(|r| r.what == *what)?;
        let o = project.object(r.id)?;
        match &o.body {
            Body::Table(t) => Some((&**o, &**t)),
            _ => None,
        }
    })
}

/// The schedule's first day, from a task's start in words (to the minute) and in clock hours from that day's midnight.
pub(crate) fn first_day(log: &Table) -> Option<chrono::NaiveDate> {
    let starts = words(log, "Start");
    let hours = numbers(log, "Start hour");
    let r = (0..log.rows()).min_by(|a, b| hours[*a].total_cmp(&hours[*b]))?;
    let at = NaiveDateTime::parse_from_str(&starts[r], "%Y-%m-%d %H:%M").ok()?;
    let midnight = at - Duration::seconds((hours[r] * 3_600.0).round() as i64);
    Some((midnight + Duration::hours(12)).date())
}

/// Each unit's clock, in `units`' order: as the run kept them, else as the setup gives them now (an output from before
/// clocks were kept, its setup checking still), else none and periods split by clock hours.
pub(crate) fn unit_clocks(project: &Project, id: ObjectId, output: &zd_core::Object, units: &[String]) -> Vec<Option<UnitClock>> {
    let kept: Vec<(String, UnitClock)> = match output.attributes.get(UNIT_CLOCKS_ATTRIBUTE) {
        Some(AttrValue::Text(w)) => zd_sched::clocks_from_words(w),
        _ => match super::schedule_setup::checked_setup(&super::schedule_held::SetupCache::default(), project, id) {
            Ok((_, _, _, ready)) => ready.fleet.units.iter().map(|u| u.name.clone()).zip(ready.clocks.iter().cloned()).collect(),
            Err(_) => Vec::new(),
        },
    };
    units.iter().map(|u| kept.iter().find(|(n, _)| n == u).map(|(_, c)| c.clone())).collect()
}

/// The scenario's reporting periods: its own table's rows, else the default; why its table doesn't read, if it doesn't.
pub(crate) fn reporting_rows(project: &Project, id: ObjectId) -> (Vec<ReportingRow>, Option<String>) {
    let Some(Body::Schedule(s)) = project.object(id).map(|o| &o.body) else { return (zd_sched::periods::default_reporting(), None) };
    let Some(t) = s.periods.and_then(|t| table_of(project, t)) else { return (zd_sched::periods::default_reporting(), None) };
    match zd_sched::periods::reporting_from_table(t) {
        Ok(rows) => (rows, None),
        Err(e) => (zd_sched::periods::default_reporting(), Some(e)),
    }
}

/// A set of periods and the output cut into them, as the view has them.
fn periods_view((what, ticked, until): (&str, bool, f64), p: PeriodEdges, c: Cut, deadhead: Vec<Vec<f64>>, fields: Vec<Vec<Option<f64>>>, trucks: Option<zd_sched::TruckCut>) -> PeriodsView {
    let trucks = trucks.map(|t| PeriodTrucksView { trucks: t.trucks, there: t.there, used: t.used, short: t.short, wanted: t.wanted, waited: t.waited });
    PeriodsView { what: what.into(), ticked, until, labels: p.labels, from: p.from, to: p.to, edges: p.edges, done: c.done, worked: c.worked, operating: c.operating, deadhead, dug: c.dug, fields, trucks }
}

/// A schedule's last run read from its output, for its views and its reports (0138) to cut into periods the one way.
pub(crate) struct RunRead<'a> {
    pub output: &'a zd_core::Object,
    pub levels: Vec<String>,
    /// In the fleet's order.
    pub units: Vec<String>,
    pub processes: Vec<ProcessDoneView>,
    pub tasks: TasksView,
    /// Each task's hours worked.
    pub hours: Vec<f64>,
    pub leaves: Vec<Vec<String>>,
    /// Its first day; none where no task says when it started.
    pub first: Option<chrono::NaiveDate>,
    pub end: String,
    pub end_hour: f64,
    pub clocks: Vec<Option<UnitClock>>,
    pub trucks: Option<KeptTrucks>,
    pub deadheads: Vec<super::schedule::DeadheadRan>,
    pub reported: super::schedule_fields::Reported,
    /// Every reporting field's parts in one list, to be cut in one pass.
    parts: Vec<Vec<f64>>,
}

/// A run cut into a set of periods: what was done, each reporting field's parts (`parts[field][part][period]`), its trucks.
pub(crate) struct RunCut {
    pub cut: Cut,
    pub parts: Vec<Vec<Vec<f64>>>,
    pub trucks: Option<zd_sched::TruckCut>,
}

impl RunRead<'_> {
    pub fn spans(&self) -> TaskSpans<'_> {
        let t = &self.tasks;
        TaskSpans { unit: &t.unit, process: &t.process, leaf: &t.leaf, start: &t.start, finish: &t.finish, done: &t.done, hours: &self.hours, trucks: self.trucks.as_ref().map(KeptTrucks::tasks) }
    }

    /// Each unit's hours walking deadheads in each period, `[unit][period]`.
    pub fn deadhead_hours(&self, edges: &[f64]) -> Vec<Vec<f64>> {
        let walks: Vec<(usize, f64, f64)> = self.deadheads.iter().filter_map(|d| Some((self.units.iter().position(|u| *u == d.unit)?, d.start, d.finish))).collect();
        zd_sched::periods::deadhead_hours(&walks, self.units.len(), edges, &self.clocks)
    }

    pub fn cut_into(&self, edges: &[f64]) -> RunCut {
        let spans = self.spans();
        let mut cut = zd_sched::cut_amounts(spans, &self.parts, edges, &self.clocks).into_iter();
        RunCut {
            cut: zd_sched::cut(spans, self.processes.len(), self.units.len(), edges, self.end_hour, &self.clocks),
            parts: self.reported.carried.iter().map(|f| cut.by_ref().take(f.parts.len()).collect()).collect(),
            trucks: zd_sched::cut_trucks(spans, self.units.len(), edges, self.end_hour, &self.clocks),
        }
    }
}

/// What's in the last of a cut's periods left out of it, the whole of the rest of a run whose periods stop before it does.
fn without_the_rest(c: &mut RunCut, deadhead: &mut [Vec<f64>]) {
    fn last<T>(rows: &mut [Vec<T>]) {
        rows.iter_mut().for_each(|r| {
            r.pop();
        });
    }
    c.cut.dug.pop();
    [&mut c.cut.done, &mut c.cut.worked, &mut c.cut.operating].into_iter().for_each(|r| last(r));
    c.parts.iter_mut().for_each(|f| last(f));
    last(deadhead);
    if let Some(t) = &mut c.trucks {
        [&mut t.trucks, &mut t.wanted].into_iter().for_each(|r| last(r));
        [&mut t.there, &mut t.used, &mut t.short, &mut t.waited].into_iter().for_each(|r| last(r));
    }
}

/// A run's units in the fleet's order, as it kept their clocks; any only in its tasks after.
fn units_of(output: &zd_core::Object, log_units: &[String]) -> Vec<String> {
    let mut units: Vec<String> = match output.attributes.get(UNIT_CLOCKS_ATTRIBUTE) {
        Some(AttrValue::Text(w)) => w.lines().filter_map(|l| l.split_once('\t').map(|(n, _)| n.to_string())).collect(),
        _ => Vec::new(),
    };
    for u in log_units {
        if !units.contains(u) {
            units.push(u.clone());
        }
    }
    units
}

/// The periods of one length a run falls in, from its output.
pub(crate) fn run_edges(output: &zd_core::Object, log: &Table, kind: zd_sched::PeriodKind) -> Result<PeriodEdges, String> {
    let start = first_day(log).ok_or_else(|| format!("{} doesn't say when its tasks start", output.name))?;
    Ok(zd_sched::kind_edges(kind, &zd_sched::Timeline { start }, numbers(log, "Finish hour").into_iter().fold(0.0, f64::max)))
}

/// Each of a run's tasks' share in each period it was dug in, split at an edge as the Schedule pages split it (0153): what a
/// table's rows are split by.
pub(crate) fn run_split(project: &Project, id: ObjectId, output: &zd_core::Object, log: &Table, edges: &[f64]) -> zd_script::SplitTasks {
    let log_units = words(log, "Unit");
    let units = units_of(output, &log_units);
    let at: HashMap<&str, u32> = units.iter().enumerate().map(|(k, u)| (u.as_str(), k as u32)).collect();
    let unit: Vec<u32> = log_units.iter().map(|u| at.get(u.as_str()).copied().unwrap_or(0)).collect();
    let none = vec![0u32; log.rows()];
    let (from, to, hours) = (numbers(log, "Start hour"), numbers(log, "Finish hour"), numbers(log, "Hours"));
    let trucks = KeptTrucks::of(output, log);
    let spans = TaskSpans { unit: &unit, process: &none, leaf: &none, start: &from, finish: &to, done: &hours, hours: &hours, trucks: trucks.as_ref().map(|t| t.tasks()) };
    let mut split = zd_script::SplitTasks { from: Vec::with_capacity(log.rows() + 1), shares: Vec::with_capacity(log.rows()) };
    zd_sched::periods::each_share(spans, edges, &unit_clocks(project, id, output, &units), |_| true, |task, period, share| {
        // The tasks come in their order.
        split.from.resize(task + 1, split.shares.len() as u32);
        split.shares.push((period as u32, share));
    });
    split.from.resize(log.rows() + 1, split.shares.len() as u32);
    split
}

/// A schedule's last run; none until it's run.
pub(crate) fn run_read<'a>(held: Option<&SetupCache>, project: &'a Project, id: ObjectId) -> Result<Option<RunRead<'a>>, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(_) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let Some((output, log)) = output_of(project, &o.name) else { return Ok(None) };

    let log_units = words(log, "Unit");
    let units = units_of(output, &log_units);
    let done_cols = named(log, "Done\\");
    let process_names: Vec<String> = done_cols.iter().map(|(n, _)| n.to_string()).collect();
    // The scheduled table's levels, as the log's word columns between Process and the first Done name them; the
    // groupings after them (0122) are not levels. All of them where the table can't be read.
    let levels: Vec<String> = {
        let at = |name: &str| log.columns.iter().position(|c| c.name == name);
        let from = at("Process").map_or(0, |k| k + 1);
        let to = log.columns.iter().position(|c| c.name.starts_with("Done\\")).unwrap_or(from);
        let words: Vec<String> = log.columns[from..to.max(from)].iter().map(|c| level_said(&c.name).to_string()).collect();
        let Body::Schedule(sch) = &o.body else { unreachable!("a schedule") };
        let table_levels = sch.table.and_then(|t| table_of(project, t)).map(zd_core::leaves::levels).unwrap_or_default();
        let kept: Vec<String> = words.iter().filter(|w| table_levels.iter().any(|l| l.eq_ignore_ascii_case(w))).cloned().collect();
        if kept.is_empty() { words } else { kept }
    };

    // The tasks: a leaf an index into the leaves met, in the log's order.
    let unit_at: HashMap<&str, u32> = units.iter().enumerate().map(|(k, u)| (u.as_str(), k as u32)).collect();
    let process_at: HashMap<&str, u32> = process_names.iter().enumerate().map(|(k, p)| (p.as_str(), k as u32)).collect();
    let level_words: Vec<Vec<String>> = levels.iter().map(|l| words(log, &level_column_in(log, l))).collect();
    let log_processes = words(log, "Process");
    let mut leaves: Vec<Vec<String>> = Vec::new();
    let mut leaf_at: HashMap<Vec<String>, u32> = HashMap::new();
    let mut tasks = TasksView { start: numbers(log, "Start hour"), finish: numbers(log, "Finish hour"), ..TasksView::default() };
    for r in 0..log.rows() {
        tasks.unit.push(unit_at.get(log_units[r].as_str()).copied().unwrap_or(0));
        tasks.process.push(process_at.get(log_processes[r].as_str()).copied().unwrap_or(0));
        let leaf: Vec<String> = level_words.iter().map(|w| w[r].clone()).collect();
        let k = *leaf_at.entry(leaf.clone()).or_insert_with(|| {
            leaves.push(leaf);
            (leaves.len() - 1) as u32
        });
        tasks.leaf.push(k);
    }
    let done_by: Vec<Vec<f64>> = done_cols.iter().map(|(_, col)| numbers(log, col)).collect();
    tasks.done = (0..log.rows()).map(|r| done_by.get(tasks.process[r] as usize).map_or(0.0, |v| v[r])).collect();
    let end_hour = tasks.finish.iter().copied().fold(0.0, f64::max);
    let end = words(log, "Finish").into_iter().zip(&tasks.finish).filter(|(_, f)| **f >= end_hour).map(|(w, _)| w).next().unwrap_or_default();

    // What each process did, against the table's total.
    let totals = table_totals(held, project, id);
    let mut processes: Vec<ProcessDoneView> = done_cols
        .iter()
        .map(|(name, col)| {
            let c = log.column(col).expect("named from the log");
            let (field, in_table, digs) = totals.get(&name.to_lowercase()).cloned().map_or_else(Default::default, |(f, t, d)| (f, t, Some(d)));
            ProcessDoneView { name: name.to_string(), unit: c.unit.clone(), done: numbers(log, col).iter().sum(), in_table, field, digs }
        })
        .collect();
    if processes.iter().all(|p| p.digs != Some(true)) {
        processes.iter_mut().for_each(|p| p.digs = None);
    }

    let first = first_day(log);
    let clocks = unit_clocks(project, id, output, &units);
    let hours = numbers(log, "Hours");
    let trucks = KeptTrucks::of(output, log);
    let reported = super::schedule_fields::reported(project, id, output, &levels, &leaves, &tasks, &process_names);
    let parts = reported.carried.iter().flat_map(|c| c.parts.iter().cloned()).collect();
    let deadheads = super::schedule::deadheads_ran(output);
    Ok(Some(RunRead { output, deadheads, levels, units, processes, tasks, hours, leaves, first, end, end_hour, clocks, trucks, reported, parts }))
}

/// The periods a page shows a run by, when the last of them ends, and whether that's before the run does: the rest is then
/// cut off as one more and left out.
fn page_edges(row: &ReportingRow, line: &Timeline, end: f64) -> (PeriodEdges, f64, bool) {
    let p = zd_sched::periods::grain_edges(row, line, end);
    let until = p.ends.last().map_or(end, |e| e.min(end));
    (p, until, until < end)
}

/// The measures of the table a scenario schedules (0156), on what its last run dug in each period of one of its pages:
/// `by month`, as [`PeriodsView::what`] has it. Empty where the table has none, or it hasn't been run.
pub fn schedule_measures(project: &Project, id: ObjectId, what: &str) -> Result<MeasuresDug, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let grain = Grain::ALL.into_iter().find(|g| g.by() == what).ok_or_else(|| format!("a run isn't shown {what}"))?;
    let Some((_, log)) = output_of(project, &o.name) else { return Ok(MeasuresDug::default()) };
    let Some(start) = first_day(log) else { return Ok(MeasuresDug::default()) };
    let end = numbers(log, "Finish hour").into_iter().fold(0.0, f64::max);
    let row = reporting_rows(project, id).0.into_iter().find(|r| r.grain == grain).unwrap_or_else(|| zd_sched::periods::usual_row(grain));
    let (mut p, until, stops) = page_edges(&row, &Timeline { start }, end);
    let shown = p.edges.len();
    if stops {
        p.edges.push(until);
        p.labels.push(String::new());
    }
    let dug = on_a_run(project, id, &p, |dug| {
        let mut measures = dug.each();
        measures.iter_mut().for_each(|m| m.each.truncate(shown));
        MeasuresDug { measures, said: dug.said.clone() }
    });
    Ok(dug?.unwrap_or_default())
}

/// The Results tab's view of a schedule; none until it's run.
pub fn schedule_results(project: &Project, id: ObjectId) -> Result<Option<ScheduleResultsView>, String> {
    let Some(run) = run_read(None, project, id)? else { return Ok(None) };
    let o = project.object(id).expect("read");
    let results = result_tables(project.objects(), &o.name);
    let start = run.first.map(|d| d.to_string()).unwrap_or_default();
    let by_operating_hours = run.clocks.iter().all(Option::is_some);
    // The periods, cut from the output now.
    let (rows, reporting_said) = reporting_rows(project, id);
    let (mut periods, mut reporting) = (Vec::new(), Vec::new());
    if let Some(first) = run.first {
        let line = Timeline { start: first };
        for grain in Grain::ALL {
            let ticked = rows.iter().find(|r| r.grain == grain);
            let row = ticked.copied().unwrap_or_else(|| zd_sched::periods::usual_row(grain));
            let (p, until, stops) = page_edges(&row, &line, run.end_hour);
            reporting.push(ReportingView { period: grain.word(), length: row.length, to: row.to.map(Until::words).unwrap_or_default(), ticked: ticked.is_some(), count: p.edges.len() });
            if ticked.is_none() && grain.may_stop() {
                continue;
            }
            let edges: Vec<f64> = p.edges.iter().copied().chain(stops.then_some(until)).collect();
            let (mut c, mut deadhead) = (run.cut_into(&edges), run.deadhead_hours(&edges));
            if stops {
                without_the_rest(&mut c, &mut deadhead);
            }
            let fields = run.reported.carried.iter().zip(&c.parts).map(|(f, parts)| zd_sched::fields::period_values(f.how, parts)).collect();
            periods.push(periods_view((grain.by(), ticked.is_some(), until), p, c.cut, deadhead, fields, c.trucks));
        }
    }
    let RunRead { output, deadheads, levels, units, processes, tasks, hours, leaves, end, end_hour, trucks, reported, .. } = run;
    let fields_part = match &o.body {
        Body::Schedule(s) => s.fields,
        _ => None,
    };
    let whole = periods.iter().find(|p| p.what == Grain::Year.by());
    let unit_hours = units
        .iter()
        .enumerate()
        .map(|(u, name)| {
            let mine = || tasks.unit.iter().enumerate().filter(move |(_, x)| **x as usize == u).map(|(r, _)| r);
            let operating = whole.map_or(0.0, |p| p.operating[u].iter().sum());
            let deadhead = deadheads.iter().filter(|d| d.unit == *name).map(|d| d.hours).sum();
            UnitDoneView { unit: name.clone(), worked: mine().map(|r| hours[r]).sum(), operating, deadhead, tasks: tasks.count(mine()) }
        })
        .collect();

    Ok(Some(ScheduleResultsView {
        id,
        name: o.name.clone(),
        start,
        end,
        end_hour,
        levels,
        units,
        processes,
        unit_hours,
        periods,
        reporting,
        reporting_said,
        measured: crate::table_measures::has_measures(project, id),
        by_operating_hours,
        fields: reported.views,
        fields_said: reported.said,
        fields_part,
        trucks: trucks.map(|t| TrucksRanView { limited: t.run.limited, share: t.run.share.word(), fleets: t.run.fleets.into_iter().map(|f| f.name).collect() }),
        deadheads,
        tasks,
        leaves,
        output: output.id,
        results,
    }))
}

/// One task of a schedule's output in words: its row, as the Gantt's `index`.
pub fn schedule_task(project: &Project, id: ObjectId, index: usize) -> Result<TaskWordsView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let (_, log) = output_of(project, &o.name).ok_or_else(|| format!("{} hasn't been run", o.name))?;
    if index >= log.rows() {
        return Err(format!("the output has {} rows, not {}", log.rows(), index + 1));
    }
    let at = |name: &str| words(log, name).swap_remove(index);
    let number = |name: &str| match log.column(name).map(|c| &c.values) {
        Some(ColumnValues::Number(v)) => v[index],
        _ => None,
    };
    let process = at("Process");
    let done_col = format!("Done\\{process}");
    let levels: Vec<String> = {
        let from = log.columns.iter().position(|c| c.name == "Process").map_or(0, |k| k + 1);
        let to = log.columns.iter().position(|c| c.name.starts_with("Done\\")).unwrap_or(from);
        log.columns[from..to.max(from)].iter().map(|c| c.name.clone()).collect()
    };
    Ok(TaskWordsView {
        unit: at("Unit"),
        words: levels.iter().map(|l| at(l)).collect(),
        done: number(&done_col),
        done_unit: log.column(&done_col).map(|c| c.unit.clone()).unwrap_or_default(),
        hours: number("Hours"),
        rate: number("Rate"),
        start: at("Start"),
        finish: at("Finish"),
        why: at("Why"),
        process,
    })
}

/// Which of the scheduled table's solids each leaf of a run is, for the Schedule side to play it in the view (0123, SS1):
/// a solid's id, the index of its leaf among the results' `leaves`, and the layers those solids are on. A solid the run
/// never reached isn't listed. Nothing is written on a solid: the view looks the run up by id.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SolidLeavesView {
    pub ids: Vec<String>,
    pub leaf: Vec<u32>,
    /// The layers the matched solids are on, each once, in the order first met.
    pub layers: Vec<String>,
}

/// The run's leaves found on the scheduled table's solids, matched by the words a solid's attributes give the levels, as
/// the view colours any table's solids (case-blind, a level's default for a solid without it). Empty with no run.
pub fn schedule_solid_leaves(project: &Project, id: ObjectId) -> Result<SolidLeavesView, String> {
    schedule_results(project, id)?.map_or_else(|| Ok(SolidLeavesView::default()), |view| solid_leaves_of(project, id, &view))
}

/// As [`schedule_solid_leaves`], by results already read.
pub fn solid_leaves_of(project: &Project, id: ObjectId, view: &ScheduleResultsView) -> Result<SolidLeavesView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let t = s.table.and_then(|t| project.object(t)).ok_or_else(|| format!("{} has no table picked", o.name))?;
    let Body::Table(table) = &t.body else { return Err(format!("{} isn't a table", t.name)) };
    let levels = zd_core::leaves::levels(table);
    let defaults = zd_core::leaves::level_defaults(table);
    let case = zd_core::leaves::case_of(&t.attributes);
    // The results' levels in the table's order: a solid's words put in the order the run wrote them.
    let order: Vec<Option<usize>> = view.levels.iter().map(|l| levels.iter().position(|x| x.eq_ignore_ascii_case(l))).collect();
    let low = |w: &str| w.trim().to_lowercase();
    let at: HashMap<Vec<String>, u32> = view.leaves.iter().enumerate().map(|(k, words)| (words.iter().map(|w| low(w)).collect(), k as u32)).collect();
    let mut out = SolidLeavesView::default();
    for solid in project.objects().filter(|o| matches!(o.body, Body::Solid(_))) {
        if zd_core::leaves::case_of(&solid.attributes) != case {
            continue;
        }
        let words = zd_core::leaves::leaf_of(&levels, &defaults, &solid.attributes);
        let key: Vec<String> = order.iter().map(|k| k.map(|k| low(&words[k])).unwrap_or_default()).collect();
        if let Some(&k) = at.get(&key) {
            out.ids.push(solid.id.to_string());
            out.leaf.push(k);
            let layer = solid.layer.to_string();
            if !out.layers.contains(&layer) {
                out.layers.push(layer);
            }
        }
    }
    Ok(out)
}
