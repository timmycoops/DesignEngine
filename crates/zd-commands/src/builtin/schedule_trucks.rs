//! What the Trucks page reads (decision 0136, TH2): what each cycles row gives a time to, the blocks with none, what each
//! unit loads and the trucks that keep it busy, and whether the run is still what's set. Beside it, the schedule with no
//! limit, worked out to hold a limited run against. Nothing is written.

use serde::Serialize;
use zd_core::{ObjectId, Project};
use zd_sched::calendar::when;
use zd_sched::periods::{PeriodKind, TaskSpans};
use zd_sched::where_tasks;

use super::schedule_held::SetupCache;
use super::schedule_path_tasks::changed_since;
use super::schedule_results::output_of;
use super::schedule_setup::{checked_as_is, checked_setup};

/// The Trucks page of a scenario, beyond its tables and its run.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TrucksPageView {
    /// Whether its trucks and cycle times read as tables; the check says why not.
    pub read: bool,
    pub fleets: Vec<String>,
    /// Each unit's loading of each process it digs into trucks, in the fleet's order.
    pub loading: Vec<LoadingView>,
    pub rows: Vec<RowFitsView>,
    pub missing: Vec<NoTimeView>,
    /// What has changed since the run, none where it's as it ran or hasn't been run.
    pub stale: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LoadingView {
    pub unit: String,
    pub process: String,
    /// `waste` (its quantities BCM) or `coal` (tonnes).
    pub load: &'static str,
    pub fleet: Option<String>,
    pub priority: f64,
    /// What it digs and its loads an operating hour, its average cycle in minutes and the trucks that keep it busy.
    pub rate: f64,
    pub loads: Option<f64>,
    pub minutes: Option<f64>,
    pub trucks: Option<f64>,
}

/// The blocks a cycles row gives a time to, and its shortest and longest.
#[derive(Debug, Clone, Serialize)]
pub struct RowFitsView {
    /// Its row in the table, from 1.
    pub row: usize,
    pub blocks: usize,
    pub least: Option<f64>,
    pub most: Option<f64>,
}

/// Blocks of a process with no cycle time.
#[derive(Debug, Clone, Serialize)]
pub struct NoTimeView {
    pub process: String,
    /// The day it's missing from, none from the start.
    pub from: Option<String>,
    pub units: Vec<String>,
    pub blocks: usize,
    /// Where they are in filter words, for a row's `where`; none where words can't say it.
    pub place: Option<String>,
}

/// What a scenario's Trucks page shows, whether or not its check passes. Refused where a part it needs isn't picked.
pub fn schedule_trucks_page(held: &SetupCache, project: &Project, id: ObjectId) -> Result<TrucksPageView, String> {
    let (o, table_object, t, checked) = checked_as_is(held, project, id, None)?;
    let Some(ready) = &checked.check.prepared else { return Ok(TrucksPageView::default()) };
    let (plan, fleet, reach) = (&*ready.plan, &*ready.fleet, &ready.reach);
    let unit = |u: usize| fleet.units[u].name.clone();
    let units: Vec<String> = (0..fleet.units.len()).map(unit).collect();
    let stale = output_of(project, &o.name).filter(|_| !units.is_empty()).and_then(|(x, _)| changed_since(project, o, x, table_object, reach, &units, 0));
    let Some(h) = &ready.trucks_read else { return Ok(TrucksPageView { stale, ..TrucksPageView::default() }) };
    let loading = h.loading(plan, reach).into_iter().map(|l| LoadingView {
        unit: unit(l.unit),
        process: plan.processes[l.process].name.clone(),
        load: l.load.word(),
        fleet: l.fleet.map(|f| h.fleets[f].name.clone()),
        priority: l.priority,
        rate: l.rate,
        loads: l.loads,
        minutes: l.minutes,
        trucks: l.trucks(),
    });
    let missing = h.no_times(plan, reach).into_iter().map(|m| {
        let mut leaves: Vec<usize> = m.tasks.iter().map(|&t| plan.tasks[t].row).collect();
        leaves.sort_unstable();
        leaves.dedup();
        NoTimeView {
            process: plan.processes[m.process].name.clone(),
            from: (m.from > ready.line.start).then(|| m.from.to_string()),
            units: m.units.into_iter().map(unit).collect(),
            blocks: leaves.len(),
            place: where_tasks(&t, plan, &m.tasks),
        }
    });
    Ok(TrucksPageView {
        read: true,
        fleets: h.fleets.iter().map(|f| f.name.clone()).collect(),
        loading: loading.collect(),
        rows: h.row_fits(plan, reach).into_iter().map(|r| RowFitsView { row: r.row, blocks: r.blocks, least: r.minutes.map(|m| m.0), most: r.minutes.map(|m| m.1) }).collect(),
        missing: missing.collect(),
        stale,
    })
}

/// A scenario's schedule with no truck limit, by month.
#[derive(Debug, Clone, Serialize)]
pub struct NoLimitView {
    /// When it ends, `2028-01-12 06:00`, and as clock hours from the schedule's start.
    pub end: String,
    pub end_hour: f64,
    /// Tasks no unit could finish in its hours.
    pub undone: usize,
    pub labels: Vec<String>,
    /// Each month's first clock hour.
    pub edges: Vec<f64>,
    pub processes: Vec<String>,
    /// What each process did in each month: `done[process][month]`.
    pub done: Vec<Vec<f64>>,
    pub ms: f64,
}

/// A scenario run as it's set with its truck limit off, whether or not it's on, to hold its own run against. Refused while
/// its check doesn't pass, naming why.
pub fn schedule_no_limit(held: &SetupCache, project: &Project, id: ObjectId) -> Result<NoLimitView, String> {
    let started = std::time::Instant::now();
    let (_, _, _, ready) = checked_setup(held, project, id)?;
    let plan = &*ready.plan;
    let ran = zd_sched::sequence(plan, &ready.reach, &ready.clocks, &ready.line);
    let (events, end) = (&ran.events, ran.end());
    let of = |f: &dyn Fn(&zd_sched::Event) -> usize| events.iter().map(|e| f(e) as u32).collect::<Vec<u32>>();
    let hours = |f: &dyn Fn(&zd_sched::Event) -> f64| events.iter().map(f).collect::<Vec<f64>>();
    let (unit, process, leaf) = (of(&|e| e.unit), of(&|e| plan.tasks[e.task].process), of(&|e| plan.tasks[e.task].row));
    let (start, finish, worked, done) = (hours(&|e| e.start), hours(&|e| e.finish), hours(&|e| e.worked), hours(&|e| plan.tasks[e.task].quantity));
    let spans = TaskSpans { unit: &unit, process: &process, leaf: &leaf, start: &start, finish: &finish, done: &done, hours: &worked, trucks: None };
    let months = zd_sched::kind_edges(PeriodKind::Month, &ready.line, end);
    let clocks: Vec<_> = ready.clocks.iter().cloned().map(Some).collect();
    let cut = zd_sched::cut(spans, plan.processes.len(), clocks.len(), &months.edges, end, &clocks);
    Ok(NoLimitView {
        end: when(ready.line.at(end)),
        end_hour: end,
        undone: ran.undone.len(),
        labels: months.labels,
        edges: months.edges,
        processes: plan.processes.iter().map(|p| p.name.clone()).collect(),
        done: cut.done,
        ms: started.elapsed().as_secs_f64() * 1e3,
    })
}
