//! Trace (decision 0123, SS4): where a schedule's numbers come from, traced down to the solids. One kind of number lives in
//! one place: the solid holds its shape and what it measures, the scheduled table the leaf's quantities (the reserves of
//! record), the run what was dug from the leaf, when and by which unit. A picked solid shows its leaf and the leaf's tasks;
//! a period's figure traces to the tasks in it (split at the period's edges by the unit's operating hours, as the run
//! splits them), each task's leaf, the leaf's rows in the table and its solids, each step checked against the one above.
//! Nothing is written on a solid. A run's event log carries each task's operating start and finish, so a period's
//! figure splits its tasks at the edges from the period table's operating hours, with no clock worked out again; a run
//! from before that has its clocks worked out from the setup as it stands.
//!
//! What a trace reads is kept in a [`TraceCache`] against the project's generation (the run's results, the event log,
//! the scheduled table's rows by leaf, its solids by leaf, the setup checked), so a second trace, pick or read of the
//! results of an unchanged project reads nothing again.

#![allow(clippy::needless_range_loop)]

use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;
use zd_core::{Body, ColumnValues, Object, ObjectId, Project, Table};

use super::schedule_results::{ScheduleResultsView, schedule_results};
use super::schedule_held::SetupCache;
use super::schedule_setup::{DiggerView, checked_setup, diggers_of};

/// A task on a leaf.
#[derive(Debug, Clone, Serialize)]
pub struct TraceTaskView {
    /// Its row in the event log.
    pub index: usize,
    pub process: String,
    pub unit: String,
    pub words: Vec<String>,
    /// What the whole task dug, in the process's unit.
    pub done: f64,
    /// What it dug in the period traced (all of it outside a period trace).
    pub in_period: f64,
    pub start: String,
    pub finish: String,
    /// Clock hours from the schedule's start, for what was dug at the date.
    pub start_hour: f64,
    pub finish_hour: f64,
    /// Why it started when it did, as the event log says.
    pub why: String,
}

/// How many tasks some rows are, in words: a waste task has a row for every dump block it went to (0139), which is said.
fn tasks_said(rows: &[TraceTaskView]) -> String {
    let tasks = rows.iter().map(|t| (&t.process, &t.words)).collect::<std::collections::BTreeSet<_>>().len();
    let pieces = if tasks < rows.len() { format!(", in {} pieces by the dump each went to,", rows.len()) } else { String::new() };
    format!("{tasks} task{}{pieces}", plural(tasks))
}

/// A leaf's figure for one process: the table's field, what the run's tasks dug of it, and those tasks.
#[derive(Debug, Clone, Serialize)]
pub struct LeafProcessView {
    pub process: String,
    pub field: String,
    pub unit: String,
    /// The leaf's field in the scheduled table, its rows added.
    pub in_table: f64,
    /// What the run's tasks for this process dug on the leaf.
    pub scheduled: f64,
    pub tasks: Vec<TraceTaskView>,
}

/// A solid of a leaf, as it measures.
#[derive(Debug, Clone, Serialize)]
pub struct TraceSolidView {
    pub id: String,
    pub name: String,
    pub volume: f64,
}

/// A step's check: what it compares and whether the two agree.
#[derive(Debug, Clone, Serialize)]
pub struct TraceCheckView {
    pub step: String,
    pub ok: bool,
    pub said: String,
}

/// A leaf in full: its words, its rows in the table, its solids, and each process's figure and tasks.
#[derive(Debug, Clone, Serialize)]
pub struct LeafTraceView {
    pub schedule: String,
    pub table: ObjectId,
    pub table_name: String,
    pub levels: Vec<String>,
    pub words: Vec<String>,
    pub rows: usize,
    /// The table's `volume` for the leaf, its rows added; none where the table has no volume.
    pub table_volume: Option<f64>,
    pub solids: Vec<TraceSolidView>,
    pub processes: Vec<LeafProcessView>,
    pub checks: Vec<TraceCheckView>,
}

/// A leaf in a period trace: what its tasks dug in the period, and the leaf's whole figure.
#[derive(Debug, Clone, Serialize)]
pub struct PeriodLeafView {
    pub words: Vec<String>,
    pub in_period: f64,
    /// Every task of the process on the leaf, the whole schedule.
    pub scheduled: f64,
    pub in_table: f64,
    pub rows: usize,
    pub solids: Vec<TraceSolidView>,
    pub table_volume: Option<f64>,
    pub ok: bool,
}

/// A period's figure for a process, traced down.
#[derive(Debug, Clone, Serialize)]
pub struct PeriodTraceView {
    pub schedule: String,
    pub table_name: String,
    pub levels: Vec<String>,
    pub what: String,
    pub period: String,
    pub from: String,
    pub to: String,
    pub process: String,
    pub field: String,
    pub unit: String,
    /// The period table's figure.
    pub in_period_table: f64,
    pub tasks: Vec<TraceTaskView>,
    pub leaves: Vec<PeriodLeafView>,
    pub checks: Vec<TraceCheckView>,
    pub ms: f64,
}

fn table_of(project: &Project, id: ObjectId) -> Option<&Table> {
    match &project.object(id)?.body {
        Body::Table(t) => Some(t),
        _ => None,
    }
}

fn numbers(t: &Table, name: &str) -> Vec<f64> {
    match t.column(name).map(|c| &c.values) {
        Some(ColumnValues::Number(v)) => v.iter().map(|x| x.unwrap_or(0.0)).collect(),
        _ => vec![0.0; t.rows()],
    }
}

fn words(t: &Table, name: &str) -> Vec<String> {
    match t.column(name).map(|c| &c.values) {
        Some(ColumnValues::Text(v)) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        Some(ColumnValues::Number(v)) => v.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
        None => vec![String::new(); t.rows()],
    }
}

fn low(w: &str) -> String {
    w.trim().to_lowercase()
}

fn key_of(words: &[String]) -> Vec<String> {
    words.iter().map(|w| low(w)).collect()
}

/// Two figures agree to a part in a million, or a thousandth of a unit.
fn agree(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-3_f64.max(1e-6 * a.abs().max(b.abs()))
}

fn amount(x: f64) -> String {
    zd_sched::amount(x)
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn leaves_word(n: usize) -> &'static str {
    if n == 1 { "leaf" } else { "leaves" }
}

/// The table's rows kept, every column cut to them.
fn rows_of(t: &Table, keep: &[usize]) -> Table {
    let mut out = t.clone();
    for c in &mut out.columns {
        c.values = match &c.values {
            ColumnValues::Number(v) => ColumnValues::Number(keep.iter().map(|&r| v[r]).collect()),
            ColumnValues::Text(v) => ColumnValues::Text(keep.iter().map(|&r| v[r].clone()).collect()),
        };
    }
    out
}

/// The scheduled table, its levels in the run's order, and each leaf's rows by its words.
struct Scheduled {
    id: ObjectId,
    name: String,
    object: Arc<Object>,
    /// The run's levels, as the table's columns are named.
    levels: Vec<String>,
    /// Where each run level is among the table's own levels.
    order: Vec<Option<usize>>,
    rows: HashMap<Vec<String>, Vec<usize>>,
    /// Field per process, from the processes table.
    fields: HashMap<String, String>,
}

fn scheduled(project: &Project, id: ObjectId, run_levels: &[String]) -> Result<Scheduled, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let tid = s.table.ok_or_else(|| format!("{} has no table picked", o.name))?;
    let object = project.object(tid).ok_or_else(|| format!("{}'s table is gone", o.name))?.clone();
    let Body::Table(table) = &object.body else { return Err(format!("{} isn't a table", object.name)) };
    let table_levels = zd_core::leaves::levels(table);
    let order: Vec<Option<usize>> = run_levels.iter().map(|l| table_levels.iter().position(|x| x.eq_ignore_ascii_case(l))).collect();
    let levels: Vec<String> = run_levels.iter().zip(&order).map(|(l, k)| k.map_or_else(|| l.clone(), |k| table_levels[k].clone())).collect();
    let cols: Vec<Vec<String>> = levels.iter().map(|l| words(table, l)).collect();
    let mut rows: HashMap<Vec<String>, Vec<usize>> = HashMap::new();
    for r in 0..table.rows() {
        rows.entry(cols.iter().map(|c| low(&c[r])).collect()).or_default().push(r);
    }
    let mut fields = HashMap::new();
    if let Some(p) = s.processes.and_then(|p| table_of(project, p)) {
        let worked = crate::table_calc::with_worked_out(p, &|_| true, project).ok().and_then(|(w, _)| w).unwrap_or_else(|| p.clone());
        for p in zd_sched::inputs::processes_from_table(&worked).unwrap_or_default() {
            fields.insert(p.name.clone(), p.field.clone());
        }
    }
    let name = object.name.clone();
    Ok(Scheduled { id: tid, name, object, levels, order, rows, fields })
}

impl Scheduled {
    fn table(&self) -> &Table {
        match &self.object.body {
            Body::Table(t) => t,
            _ => unreachable!("checked when read"),
        }
    }

    /// A solid's leaf as the run's words are keyed (trimmed, lower case), and as written.
    fn leaf_of(&self, table_levels: &[String], defaults: &[(String, String)], solid: &Object) -> (Vec<String>, Vec<String>) {
        let w = zd_core::leaves::leaf_of(table_levels, defaults, &solid.attributes);
        let shown: Vec<String> = self.order.iter().map(|k| k.map(|k| w[k].clone()).unwrap_or_default()).collect();
        (key_of(&shown), shown)
    }

    /// Each leaf's figure for each field asked, its rows added, the table's calculated fields worked out on those rows only.
    fn leaf_fields(&self, project: &Project, leaves: &[Vec<String>], fields: &[String]) -> Result<HashMap<Vec<String>, HashMap<String, f64>>, String> {
        let keep: Vec<usize> = leaves.iter().flat_map(|w| self.rows.get(w).cloned().unwrap_or_default()).collect();
        let part = rows_of(self.table(), &keep);
        let wanted = |n: &str| fields.iter().any(|f| f.eq_ignore_ascii_case(n));
        let worked = crate::table_calc::with_worked_out(&part, &wanted, project)?.0.unwrap_or(part);
        let cols: Vec<(String, Vec<f64>)> = fields
            .iter()
            .map(|f| {
                let name = worked.columns.iter().find(|c| c.name.eq_ignore_ascii_case(f)).map(|c| c.name.clone()).unwrap_or_else(|| f.clone());
                (f.clone(), numbers(&worked, &name))
            })
            .collect();
        let mut out: HashMap<Vec<String>, HashMap<String, f64>> = HashMap::new();
        let mut at = 0;
        for w in leaves {
            let n = self.rows.get(w).map_or(0, Vec::len);
            let mine = out.entry(w.clone()).or_default();
            for (f, v) in &cols {
                *mine.entry(f.clone()).or_default() += v[at..at + n].iter().sum::<f64>();
            }
            at += n;
        }
        Ok(out)
    }

    /// The table's own solids by their leaf, as the view matches them.
    fn solids_by_leaf(&self, project: &Project) -> HashMap<Vec<String>, Vec<ObjectId>> {
        let table_levels = zd_core::leaves::levels(self.table());
        let defaults = zd_core::leaves::level_defaults(self.table());
        let case = zd_core::leaves::case_of(&self.object.attributes);
        let own = self.table().own_layer();
        let mut out: HashMap<Vec<String>, Vec<ObjectId>> = HashMap::new();
        for o in project.objects() {
            if !matches!(o.body, Body::Solid(_)) || own.is_some_and(|l| l != o.layer) || zd_core::leaves::case_of(&o.attributes) != case {
                continue;
            }
            out.entry(self.leaf_of(&table_levels, &defaults, o).0).or_default().push(o.id);
        }
        out
    }
}

/// A solid as it measures.
fn solid_view(project: &Project, id: ObjectId) -> Option<TraceSolidView> {
    let o = project.object(id)?;
    let Body::Solid(s) = &o.body else { return None };
    Some(TraceSolidView { id: o.id.to_string(), name: o.name.clone(), volume: s.volume() })
}

/// The run's event log, read once.
struct Log {
    process: Vec<String>,
    unit: Vec<String>,
    leaf: Vec<Vec<String>>,
    /// Each row's leaf keyed (trimmed, lower case).
    key: Vec<Vec<String>>,
    start: Vec<String>,
    finish: Vec<String>,
    start_h: Vec<f64>,
    finish_h: Vec<f64>,
    why: Vec<String>,
    /// Each task's start and finish in its unit's operating hours, for a run from SS4 on.
    op: Option<(Vec<f64>, Vec<f64>)>,
    done: HashMap<String, (String, Vec<f64>)>,
}

fn log_of(project: &Project, id: ObjectId, levels: &[String]) -> Result<Log, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let (_, log) = super::schedule_results::output_of(project, &o.name).ok_or_else(|| format!("{} hasn't been run", o.name))?;
    let cols: Vec<Vec<String>> = levels.iter().map(|l| words(log, &zd_sched::periods::level_column_in(log, l))).collect();
    let done = log
        .columns
        .iter()
        .filter_map(|c| c.name.strip_prefix("Done\\").map(|p| (p.to_string(), (c.unit.clone(), numbers(log, &c.name)))))
        .collect();
    let leaf: Vec<Vec<String>> = (0..log.rows()).map(|r| cols.iter().map(|c| c[r].clone()).collect()).collect();
    let (os, of) = (zd_sched::periods::OPERATING_START, zd_sched::periods::OPERATING_FINISH);
    Ok(Log {
        process: words(log, "Process"),
        unit: words(log, "Unit"),
        key: leaf.iter().map(|w| key_of(w)).collect(),
        leaf,
        start: words(log, "Start"),
        finish: words(log, "Finish"),
        start_h: numbers(log, "Start hour"),
        finish_h: numbers(log, "Finish hour"),
        why: words(log, "Why"),
        op: (log.column(os).is_some() && log.column(of).is_some()).then(|| (numbers(log, os), numbers(log, of))),
        done,
    })
}

impl Log {
    fn rows(&self) -> usize {
        self.process.len()
    }

    fn task(&self, r: usize, in_period: f64) -> TraceTaskView {
        let p = &self.process[r];
        TraceTaskView {
            index: r,
            process: p.clone(),
            unit: self.unit[r].clone(),
            words: self.leaf[r].clone(),
            done: self.done.get(p).map_or(0.0, |(_, v)| v[r]),
            in_period,
            start: self.start[r].clone(),
            finish: self.finish[r].clone(),
            start_hour: self.start_h[r],
            finish_hour: self.finish_h[r],
            why: self.why[r].clone(),
        }
    }
}

/// What a schedule's traces read, for one generation of the project, each read when first asked for.
struct Held {
    schedule: ObjectId,
    generation: u64,
    view: Option<Arc<ScheduleResultsView>>,
    sch: Option<Arc<Scheduled>>,
    log: Option<Arc<Log>>,
    solids: Option<Arc<HashMap<Vec<String>, Vec<ObjectId>>>>,
}

/// A run as read for a trace: its results, the table it schedules and its event log.
type RunRead = (Arc<ScheduleResultsView>, Arc<Scheduled>, Arc<Log>);

/// What traces, picks and the results screen read of a schedule's run, kept until the project changes (its generation)
/// or another schedule is asked about. The app holds one; each call checks it against the project it's given.
#[derive(Default)]
pub struct TraceCache {
    held: Option<Held>,
}

impl TraceCache {
    fn held(&mut self, project: &Project, id: ObjectId) -> &mut Held {
        let generation = project.generation();
        if !self.held.as_ref().is_some_and(|h| h.schedule == id && h.generation == generation) {
            self.held = Some(Held { schedule: id, generation, view: None, sch: None, log: None, solids: None });
        }
        self.held.as_mut().expect("just set")
    }

    /// The run's results, as the results screen reads them; none before a run.
    pub fn results(&mut self, project: &Project, id: ObjectId) -> Result<Option<Arc<ScheduleResultsView>>, String> {
        let h = self.held(project, id);
        if h.view.is_none() {
            h.view = schedule_results(project, id)?.map(Arc::new);
        }
        Ok(h.view.clone())
    }

    fn run(&mut self, project: &Project, id: ObjectId) -> Result<Option<RunRead>, String> {
        let Some(view) = self.results(project, id)? else { return Ok(None) };
        let h = self.held(project, id);
        if h.sch.is_none() {
            h.sch = Some(Arc::new(scheduled(project, id, &view.levels)?));
        }
        if h.log.is_none() {
            h.log = Some(Arc::new(log_of(project, id, &view.levels)?));
        }
        Ok(Some((view, h.sch.clone().expect("set"), h.log.clone().expect("set"))))
    }

    fn solids(&mut self, project: &Project, id: ObjectId, sch: &Scheduled) -> Arc<HashMap<Vec<String>, Vec<ObjectId>>> {
        let h = self.held(project, id);
        h.solids.get_or_insert_with(|| Arc::new(sch.solids_by_leaf(project))).clone()
    }

    /// Who may dig the leaf a solid is, as the schedule's check reads its setup now; none for a solid not in its table.
    pub fn diggers(&self, setups: &SetupCache, project: &Project, id: ObjectId, solid: ObjectId) -> Result<Option<Vec<DiggerView>>, String> {
        let (_, _, table, ready) = checked_setup(setups, project, id)?;
        let so = project.object(solid).ok_or_else(|| format!("no object {solid}"))?;
        Ok(diggers_of(&ready, &table, so))
    }

    /// A picked solid's leaf in the schedule's table, and what the run did on it; none before a run or for a solid not
    /// in the table.
    pub fn leaf_trace(&mut self, project: &Project, id: ObjectId, solid: ObjectId) -> Result<Option<LeafTraceView>, String> {
        let Some((view, sch, log)) = self.run(project, id)? else { return Ok(None) };
        let so = project.object(solid).ok_or_else(|| format!("no object {solid}"))?;
        if !matches!(so.body, Body::Solid(_)) || sch.table().own_layer().is_some_and(|l| l != so.layer) {
            return Ok(None);
        }
        let table_levels = zd_core::leaves::levels(sch.table());
        let (key, shown) = sch.leaf_of(&table_levels, &zd_core::leaves::level_defaults(sch.table()), so);
        let rows = sch.rows.get(&key).map_or(0, Vec::len);
        let mine: Vec<usize> = (0..log.rows()).filter(|&r| log.key[r] == key).collect();
        if rows == 0 && mine.is_empty() {
            return Ok(None);
        }
        let solids: Vec<TraceSolidView> = self.solids(project, id, &sch).get(&key).map(|ids| ids.iter().filter_map(|&s| solid_view(project, s)).collect()).unwrap_or_default();

        let mut fields: Vec<String> = view.processes.iter().filter_map(|p| sch.fields.get(&p.name).cloned()).collect();
        let has_volume = sch.table().column("volume").is_some();
        if has_volume {
            fields.push("volume".into());
        }
        let figures = sch.leaf_fields(project, std::slice::from_ref(&key), &fields)?.remove(&key).unwrap_or_default();

        let mut processes = Vec::new();
        let mut checks = Vec::new();
        for p in &view.processes {
            let field = sch.fields.get(&p.name).cloned().unwrap_or_default();
            let in_table = figures.get(&field).copied().unwrap_or(0.0);
            let tasks: Vec<TraceTaskView> = mine.iter().filter(|&&r| log.process[r] == p.name).map(|&r| log.task(r, log.done.get(&p.name).map_or(0.0, |(_, v)| v[r]))).collect();
            let scheduled: f64 = tasks.iter().map(|t| t.done).sum();
            if in_table == 0.0 && tasks.is_empty() {
                continue;
            }
            let ok = agree(in_table, scheduled);
            checks.push(TraceCheckView {
                step: format!("{}: the tasks dig the leaf's {field}", p.name),
                ok,
                said: if ok {
                    format!("{} dig {} {}, the table's {field}.", tasks_said(&tasks), amount(scheduled), p.unit)
                } else {
                    format!("the tasks dig {} {} but the table holds {} {}: {} {} apart.", amount(scheduled), p.unit, amount(in_table), p.unit, amount((scheduled - in_table).abs()), p.unit)
                },
            });
            processes.push(LeafProcessView { process: p.name.clone(), field, unit: p.unit.clone(), in_table, scheduled, tasks });
        }
        let table_volume = has_volume.then(|| figures.get("volume").copied().unwrap_or(0.0));
        let measured: f64 = solids.iter().map(|s| s.volume).sum();
        if let Some(v) = table_volume {
            let ok = agree(v, measured);
            checks.push(TraceCheckView {
                step: "The solids measure the leaf's volume".into(),
                ok,
                said: if ok {
                    format!("{} solid{} measure {} m3, the table's volume.", solids.len(), plural(solids.len()), amount(measured))
                } else {
                    format!("the solids measure {} m3 but the table holds {} m3: read the solids again.", amount(measured), amount(v))
                },
            });
        }
        Ok(Some(LeafTraceView { schedule: view.name.clone(), table: sch.id, table_name: sch.name.clone(), levels: sch.levels.clone(), words: shown, rows, table_volume, solids, processes, checks }))
    }

    /// Each task's share of what it dug that falls in a period, by its unit's operating hours, as the period tables split
    /// it: from the log's operating start and finish against the period's edges in operating hours (the running sum of
    /// the period table's operating hours), or, for a run from before SS4, from the clocks of the setup as it stands.
    #[allow(clippy::too_many_arguments)]
    fn shares(&self, setups: &SetupCache, project: &Project, id: ObjectId, view: &ScheduleResultsView, log: &Log, pk: usize, period: usize, process: &str) -> Result<Vec<f64>, String> {
        let pv = &view.periods[pk];
        let last = period + 1 == pv.labels.len();
        let (from_h, to_h) = (pv.edges[period], if last { f64::INFINITY } else { pv.edges[period + 1] });
        let instant = |r: usize| if log.start_h[r] >= from_h && log.start_h[r] < to_h { 1.0 } else { 0.0 };
        // A run its trucks held up is split by the hours each task was dug (0136), as its periods are.
        let output = super::schedule_results::output_of(project, &view.name);
        if let Some(trucks) = output.and_then(|(o, t)| super::schedule_results::KeptTrucks::of(o, t)).filter(|t| t.run.limited) {
            let (o, t) = output.expect("just read");
            let (tasks, hours) = (&view.tasks, super::schedule_results::numbers(t, "Hours"));
            let spans = zd_sched::periods::TaskSpans { unit: &tasks.unit, process: &tasks.process, leaf: &tasks.leaf, start: &tasks.start, finish: &tasks.finish, done: &tasks.done, hours: &hours, trucks: Some(trucks.tasks()) };
            let clocks = super::schedule_results::unit_clocks(project, id, o, &view.units);
            let mut shares = vec![0.0; log.rows()];
            zd_sched::periods::each_share(spans, &pv.edges, &clocks, |r| log.process[r] == process, |r, k, share| {
                if k == period {
                    shares[r] = share;
                }
            });
            return Ok(shares);
        }
        if let Some((os, of)) = &log.op {
            let edges: HashMap<&str, (f64, f64)> = view
                .units
                .iter()
                .enumerate()
                .filter(|&(u, _)| u < pv.operating.len())
                .map(|(u, name)| {
                    let before: f64 = pv.operating[u][..period].iter().sum();
                    (name.as_str(), (before, if last { f64::INFINITY } else { before + pv.operating[u][period] }))
                })
                .collect();
            return Ok((0..log.rows())
                .map(|r| {
                    let Some(&(x0, x1)) = edges.get(log.unit[r].as_str()).filter(|_| log.process[r] == process) else { return 0.0 };
                    let (a, b) = (os[r], of[r]);
                    if b - a <= 0.0 { instant(r) } else { ((b.min(x1) - a.max(x0)) / (b - a)).max(0.0) }
                })
                .collect());
        }
        let (_, _, _, ready) = checked_setup(setups, project, id)?;
        let unit_at: HashMap<&str, usize> = ready.fleet.units.iter().enumerate().map(|(k, u)| (u.name.as_str(), k)).collect();
        Ok((0..log.rows())
            .map(|r| {
                if log.process[r] != process {
                    return 0.0;
                }
                let (a, b) = (log.start_h[r], log.finish_h[r]);
                match unit_at.get(log.unit[r].as_str()).map(|&u| &ready.clocks[u]) {
                    Some(clock) => {
                        let span = clock.op_at(b) - clock.op_at(a);
                        let (x, y) = (a.max(from_h), b.min(to_h));
                        if span <= 0.0 {
                            instant(r)
                        } else if y > x {
                            (clock.op_at(y) - clock.op_at(x)) / span
                        } else {
                            0.0
                        }
                    }
                    None => ((b.min(to_h) - a.max(from_h)) / (b - a).max(1e-9)).clamp(0.0, 1.0),
                }
            })
            .collect())
    }

    /// A period's figure for a process traced down: the tasks in it, each leaf, its rows in the table and its solids.
    pub fn period_trace(&mut self, setups: &SetupCache, project: &Project, id: ObjectId, what: &str, period: usize, process: &str) -> Result<PeriodTraceView, String> {
        let started = std::time::Instant::now();
        let (view, sch, log) = self.run(project, id)?.ok_or("the schedule hasn't been run")?;
        let pk = view.periods.iter().position(|p| p.what == what).ok_or_else(|| format!("no table {what}"))?;
        let pv = &view.periods[pk];
        let process_at = view.processes.iter().position(|p| p.name == process).ok_or_else(|| format!("no process {process}"))?;
        if period >= pv.labels.len() {
            return Err(format!("{what} has {} period{}", pv.labels.len(), plural(pv.labels.len())));
        }
        let in_period_table = pv.done[process_at][period];
        let (unit, done) = log.done.get(process).cloned().unwrap_or_default();
        let shares = self.shares(setups, project, id, &view, &log, pk, period, process)?;
        let mut tasks: Vec<TraceTaskView> = (0..log.rows()).filter(|&r| shares[r] > 0.0).map(|r| log.task(r, done[r] * shares[r])).collect();
        tasks.sort_by(|a, b| a.start_hour.total_cmp(&b.start_hour));
        let tasks_sum: f64 = tasks.iter().map(|t| t.in_period).sum();

        // The leaves the period touched, each with every task of the process on it.
        let mut order: Vec<Vec<String>> = Vec::new();
        let mut shown: HashMap<Vec<String>, Vec<String>> = HashMap::new();
        let mut in_period: HashMap<Vec<String>, f64> = HashMap::new();
        for t in &tasks {
            let key = key_of(&t.words);
            if !in_period.contains_key(&key) {
                order.push(key.clone());
                shown.insert(key.clone(), t.words.clone());
            }
            *in_period.entry(key).or_default() += t.in_period;
        }
        let mut scheduled_on: HashMap<Vec<String>, f64> = HashMap::new();
        for r in 0..log.rows() {
            if log.process[r] == process && in_period.contains_key(&log.key[r]) {
                *scheduled_on.entry(log.key[r].clone()).or_default() += done[r];
            }
        }
        let field = sch.fields.get(process).cloned().unwrap_or_default();
        let has_volume = sch.table().column("volume").is_some();
        let mut fields = vec![field.clone()];
        if has_volume {
            fields.push("volume".into());
        }
        let figures = sch.leaf_fields(project, &order, &fields)?;
        let by_leaf = self.solids(project, id, &sch);
        let leaves: Vec<PeriodLeafView> = order
            .iter()
            .map(|k| {
                let f = figures.get(k).cloned().unwrap_or_default();
                let in_table = f.get(&field).copied().unwrap_or(0.0);
                let scheduled = scheduled_on.get(k).copied().unwrap_or(0.0);
                let solids: Vec<TraceSolidView> = by_leaf.get(k).map(|ids| ids.iter().filter_map(|&s| solid_view(project, s)).collect()).unwrap_or_default();
                let table_volume = has_volume.then(|| f.get("volume").copied().unwrap_or(0.0));
                let measured: f64 = solids.iter().map(|s| s.volume).sum();
                let ok = agree(in_table, scheduled) && !solids.is_empty() && table_volume.is_none_or(|v| agree(v, measured));
                PeriodLeafView { words: shown[k].clone(), in_period: in_period[k], scheduled, in_table, rows: sch.rows.get(k).map_or(0, Vec::len), solids, table_volume, ok }
            })
            .collect();

        let mut checks = Vec::new();
        let ok = agree(tasks_sum, in_period_table);
        checks.push(TraceCheckView {
            step: format!("{} {}: the tasks in it", pv.labels[period], process),
            ok,
            said: if ok {
                format!("{} dig {} {} in the period, the period table's figure.", tasks_said(&tasks), amount(tasks_sum), unit)
            } else {
                format!("the tasks dig {} {} but the period table says {} {}.", amount(tasks_sum), unit, amount(in_period_table), unit)
            },
        });
        let off: Vec<&PeriodLeafView> = leaves.iter().filter(|l| !agree(l.in_table, l.scheduled)).collect();
        checks.push(TraceCheckView {
            step: format!("Each leaf: its tasks dig its {field} in {}", sch.name),
            ok: off.is_empty(),
            said: if off.is_empty() {
                format!("{} {}: each one's tasks, over the whole schedule, dig what the table holds.", leaves.len(), leaves_word(leaves.len()))
            } else {
                format!("{} of {} leaves differ, first {}.", off.len(), leaves.len(), off[0].words.join(" › "))
            },
        });
        if has_volume {
            let off: Vec<&PeriodLeafView> = leaves.iter().filter(|l| l.table_volume.is_some_and(|v| !agree(v, l.solids.iter().map(|s| s.volume).sum()))).collect();
            let n: usize = leaves.iter().map(|l| l.solids.len()).sum();
            checks.push(TraceCheckView {
                step: "Each leaf: its solids measure its volume".into(),
                ok: off.is_empty(),
                said: if off.is_empty() {
                    format!("{} solid{} in the view, each leaf's measuring the table's volume.", n, plural(n))
                } else {
                    format!("{} of {} leaves measure other than the table, first {}: read the solids again.", off.len(), leaves.len(), off[0].words.join(" › "))
                },
            });
        }
        let none: Vec<&PeriodLeafView> = leaves.iter().filter(|l| l.solids.is_empty()).collect();
        if !none.is_empty() {
            checks.push(TraceCheckView {
                step: "Every leaf has its solids".into(),
                ok: false,
                said: format!("{} {} no solid in the view, first {}.", none.len(), if none.len() == 1 { "leaf has" } else { "leaves have" }, none[0].words.join(" › ")),
            });
        }

        Ok(PeriodTraceView {
            schedule: view.name.clone(),
            table_name: sch.name.clone(),
            levels: sch.levels.clone(),
            what: what.into(),
            period: pv.labels[period].clone(),
            from: pv.from[period].clone(),
            to: pv.to[period].clone(),
            process: process.into(),
            field,
            unit,
            in_period_table,
            tasks,
            leaves,
            checks,
            ms: started.elapsed().as_secs_f64() * 1000.0,
        })
    }
}

/// A picked solid's leaf in the schedule's table, and what the run did on it, read afresh (the app keeps a [`TraceCache`]).
pub fn schedule_leaf_trace(project: &Project, id: ObjectId, solid: ObjectId) -> Result<Option<LeafTraceView>, String> {
    TraceCache::default().leaf_trace(project, id, solid)
}

/// A period's figure for a process traced down, read afresh (the app keeps a [`TraceCache`]).
pub fn schedule_period_trace(project: &Project, id: ObjectId, what: &str, period: usize, process: &str) -> Result<PeriodTraceView, String> {
    TraceCache::default().period_trace(&SetupCache::default(), project, id, what, period, process)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_agree_to_a_part_in_a_million() {
        assert!(agree(57_721.3, 57_721.3 + 0.0005));
        assert!(agree(1e9, 1e9 + 500.0));
        assert!(!agree(1e9, 1e9 + 5000.0));
        assert!(!agree(100.0, 100.01));
    }

    #[test]
    fn rows_kept_cut_every_column() {
        let t = Table {
            columns: vec![zd_core::TableColumn::number("x", "m3", vec![Some(1.0), Some(2.0), Some(3.0)]), zd_core::TableColumn::text("b", vec![Some("a".into()), None, Some("c".into())])],
            ..Table::default()
        };
        let part = rows_of(&t, &[2, 0]);
        assert_eq!(numbers(&part, "x"), vec![3.0, 1.0]);
        assert_eq!(words(&part, "b"), vec!["c".to_string(), "a".to_string()]);
    }
}
