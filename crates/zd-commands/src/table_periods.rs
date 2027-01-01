//! A table's rows by when they were dug (the Build Plan's "Table calculations plan", TC4,
//! `docs/decisions/0153-results-by-period.md`): each row split into the parts a scenario's last run dug in each month,
//! quarter or year, and what it never dug. A column that adds up is shared out as the block was dug, every other is the
//! block's own, and the formulas are worked out again on each part, so a month is added up as any other group is.
//!
//! Which digging a column is shared out by: the processes that dig that field; else the one the scenario's Reporting
//! fields carry it with; else the one that digs a formula worked out from it, so the in situ coal behind a dug ROM coal goes
//! with the coal (decision 0159); else the hours every digging process worked on the block. The app never guesses which.

use std::collections::HashMap;
use std::sync::Arc;

use zd_core::{Body, ByPeriod, ColumnValues, Every, FieldRule, ObjectId, Table, TableColumn};
use zd_sched::PeriodKind;
use zd_sched::periods::PeriodEdges;
use zd_script::{NO_PLACE, NOT_DUG, RunTask, SplitTasks};

use crate::calc_order::weights_of;
use crate::calc_schedule::run_on_rows;
use crate::table_calc::{ParameterLookup, Worked};

/// The group of what the run never dug.
pub const NOT_DUG_SAID: &str = "Not dug";

/// How near a block is to all dug before it's all dug: the rounding of the amounts its tasks add up to.
const ALL_OF_IT: f64 = 1e-9;

/// The rows of a table as a run dug them: what splits them, before any is split.
pub(crate) struct Periods<'a> {
    whole: &'a Table,
    pub scenario: ObjectId,
    name: String,
    /// `months`, as what its groups are called together.
    plural: &'static str,
    /// What the parts are grouped by: `Month`, or `Month dug` where the table has a column of that name.
    pub column: String,
    labels: Vec<String>,
    split: Arc<SplitTasks>,
    tasks: Vec<RunTask>,
    processes: Vec<Process>,
    /// The process the scenario's Reporting fields carry a field with, both in lower case.
    carried: Vec<(String, String)>,
    /// The columns read by a field that's a formula, and the processes digging that field, which dig them with it.
    read_by: Vec<(String, u32)>,
    on: OnRows,
    pub said: Option<String>,
}

/// A process of the run, and what it digs.
struct Process {
    name: String,
    field: String,
    digs: bool,
    /// How much of its field is at each place; none where the table hasn't that field.
    quantity: Option<Vec<f64>>,
}

/// Which tasks are on which rows.
enum OnRows {
    /// The table is the run's own output: a row a task.
    Each,
    /// By place, each with the part of the task that's there.
    Places { place_of: Vec<u32>, from: Vec<u32>, on: Vec<(u32, f64)> },
}

/// What shares a column out.
#[derive(Clone, PartialEq)]
enum By {
    /// The hours every digging process worked on the block.
    Hours,
    /// What these processes dug of it.
    Dug(Vec<u32>),
}

/// The parts of a table's rows, a table themselves: the columns needed, and its formulas.
pub(crate) struct Parts {
    pub table: Table,
    /// The row each part is of, and the period it was dug in or [`NOT_DUG`].
    pub of: Arc<Vec<u32>>,
    pub period: Arc<Vec<u32>>,
    /// Each part's share of its row by the hours worked: another run's share of it too.
    pub share: Arc<Vec<f64>>,
    /// Whether each is the whole of its row, dug in the one period: its formulas are the row's own.
    pub full: Vec<bool>,
    pub split: Arc<SplitTasks>,
    pub scenario: ObjectId,
    /// The columns shared out by the hours worked on blocks more than one process dug.
    pub by_hours: Vec<String>,
}

fn period_kind(every: Every) -> PeriodKind {
    match every {
        Every::Month => PeriodKind::Month,
        Every::Quarter => PeriodKind::Quarter,
        Every::Year => PeriodKind::Year,
    }
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// A column with other values, its rule, unit and basis its own.
fn with_values(c: &TableColumn, values: ColumnValues) -> TableColumn {
    TableColumn { name: c.name.clone(), unit: c.unit.clone(), rule: c.rule.clone(), basis: c.basis, kind: c.kind, values }
}

/// The columns beside one its rule totals it by.
pub(crate) fn totalled_by(c: &TableColumn) -> Vec<String> {
    let area = matches!(c.rule, Some(FieldRule::ByBlock(_))).then_some("area");
    c.rule.iter().flat_map(weights_of).chain(area).map(|w| Table::named_beside(&c.name, w)).collect()
}

/// Whether a table is a run's own output, a row a task of it.
fn is_output(table: &Table, log: &Table) -> bool {
    let same = |n: &str| table.column(n).zip(log.column(n)).is_some_and(|(a, b)| a.values == b.values);
    table.rows() == log.rows() && ["Process", "Unit", "Start hour"].into_iter().all(same)
}

/// What a run's rows are split at.
pub(crate) enum SplitAt<'e> {
    Every(Every),
    /// Periods of a page's own, by when each starts in clock hours from the run's first midnight, and its name.
    Edges(&'e PeriodEdges),
}

impl<'a> Periods<'a> {
    pub fn of(table: &'a Table, by: ByPeriod, lookup: ParameterLookup<'_>) -> Result<Periods<'a>, String> {
        Periods::split_at(table, by.scenario, SplitAt::Every(by.every), lookup)
    }

    pub fn split_at(table: &'a Table, scenario_id: ObjectId, at: SplitAt<'_>, lookup: ParameterLookup<'_>) -> Result<Periods<'a>, String> {
        let project = lookup.project().ok_or("rows are split by when they were dug in a project, which has the scenario")?;
        let scenario = lookup.held(scenario_id).ok_or("the scenario these rows are split by has since been deleted: pick another, or show them not by period")?;
        let Body::Schedule(setup) = &scenario.body else { return Err(format!("{} isn't a scenario, so it has no run to split rows by", scenario.name)) };
        let name = scenario.name.clone();
        let Some(output) = lookup.run_of(scenario_id) else { return Err(format!("{name} hasn't been run yet, so none of its blocks has a date: run it, then split by when they were dug")) };
        let Body::Table(log) = &output.body else { return Err(format!("{}, the last run of {name}, isn't a table", output.name)) };
        let (title, plural, edges) = match at {
            SplitAt::Every(every) => {
                let plural = match every {
                    Every::Month => "months",
                    Every::Quarter => "quarters",
                    Every::Year => "years",
                };
                (period_kind(every).title(), plural, crate::builtin::run_edges(&output, log, period_kind(every))?)
            }
            SplitAt::Edges(e) => ("Period", "periods", e.clone()),
        };
        let split = crate::builtin::run_split(project, scenario_id, &output, log, &edges.edges);
        let labels = edges.labels;

        let set_up = crate::builtin::scenario_processes(project, setup);
        let process = |p: &String| {
            let of = set_up.iter().find(|s| same_name(&s.name, p));
            Process { name: p.clone(), field: of.map_or(String::new(), |s| s.field.trim().to_string()), digs: of.is_some_and(|s| s.digs), quantity: None }
        };
        let own = is_output(table, log);
        let (tasks, mut processes, on, said);
        if own {
            let did = crate::calc_schedule::tasks_of(log);
            processes = did.processes.iter().map(process).collect::<Vec<_>>();
            (tasks, on, said) = (did.tasks, OnRows::Each, None);
        } else {
            let run = run_on_rows(table, scenario_id, &scenario, lookup)?.ok_or_else(|| format!("{name} hasn't been run yet"))?;
            processes = run.did.processes.iter().map(process).collect::<Vec<_>>();
            quantities(table, &mut processes, &run.place_of, run.places, lookup);
            on = put(&run.did.tasks, &processes, run.place_of, run.places, &run.placed, &run.elsewhere);
            (tasks, said) = (run.did.tasks, run.said);
        }
        if processes.iter().all(|p| !p.digs) {
            processes.iter_mut().for_each(|p| p.digs = true);
        }
        let carried = crate::builtin::report_fields(project, scenario_id).unwrap_or_default().into_iter().map(|f| (f.field.trim().to_lowercase(), f.process.trim().to_lowercase())).collect();
        let taken = |n: &str| table.columns.iter().map(|c| &c.name).chain(table.calculated.iter().map(|c| &c.name)).any(|c| c.eq_ignore_ascii_case(n));
        let column = if taken(title) { format!("{title} dug") } else { title.to_string() };
        let read_by = if own { Vec::new() } else { read_by_dug(table, &processes, lookup) };
        Ok(Periods { whole: table, scenario: scenario_id, name, plural, column, labels, split: Arc::new(split), tasks, processes, carried, read_by, on, said })
    }

    fn label(&self, period: u32) -> &str {
        if period == NOT_DUG { NOT_DUG_SAID } else { &self.labels[period as usize] }
    }

    /// Each period in order, with the parts dug in it; what the run never dug is in none.
    pub fn each(&self, parts: &Parts) -> Vec<(String, Vec<usize>)> {
        let mut under: Vec<(String, Vec<usize>)> = self.labels.iter().map(|l| (l.clone(), Vec::new())).collect();
        for (i, p) in parts.period.iter().enumerate().filter(|(_, p)| **p != NOT_DUG) {
            under[*p as usize].1.push(i);
        }
        under
    }

    /// What shares a column out: the digging processes of that field, or any of it where none digs it; else the process
    /// its Reporting field names; else the one that digs a formula that reads it, where that's only one.
    fn shared_by(&self, column: &str) -> By {
        if matches!(self.on, OnRows::Each) {
            return By::Hours;
        }
        let all = || (0u32..).zip(&self.processes);
        let of = |digs: bool| all().filter(|(_, p)| (p.digs || !digs) && !p.field.is_empty() && same_name(&p.field, column)).map(|(k, _)| k).collect::<Vec<_>>();
        let named = |process: &str| all().filter(|(_, p)| same_name(&p.name, process)).map(|(k, _)| k).collect::<Vec<_>>();
        let carried = || self.carried.iter().find(|(f, _)| same_name(f, column)).map(|(_, p)| named(p)).unwrap_or_default();
        let with_formula = || {
            let mut by: Vec<u32> = self.read_by.iter().filter(|(f, _)| same_name(f, column)).map(|(_, k)| *k).collect();
            by.sort_unstable();
            by.dedup();
            if by.len() == 1 { by } else { Vec::new() }
        };
        let by = [of(true), of(false), carried(), with_formula()].into_iter().find(|s| !s.is_empty());
        by.map_or(By::Hours, By::Dug)
    }

    /// These rows split into their parts, with the columns `needed` names; `every_task` where a formula reads what every
    /// process did, so a period only drilled in has its part too.
    pub fn parts(&self, rows: &[usize], needed: &dyn Fn(&str) -> bool, every_task: bool) -> Parts {
        let held: Vec<&TableColumn> = self.whole.columns.iter().filter(|c| needed(&c.name)).collect();
        let mut kinds = vec![By::Hours];
        let adds = |c: &TableColumn| c.rule == Some(FieldRule::AddsUp) && matches!(c.values, ColumnValues::Number(_));
        let kind_of: Vec<Option<usize>> = held
            .iter()
            .map(|c| {
                adds(c).then(|| {
                    let by = self.shared_by(&c.name);
                    kinds.iter().position(|k| *k == by).unwrap_or_else(|| {
                        kinds.push(by);
                        kinds.len() - 1
                    })
                })
            })
            .collect();

        let (mut of, mut period, mut shares) = (Vec::with_capacity(rows.len()), Vec::with_capacity(rows.len()), vec![Vec::with_capacity(rows.len()); kinds.len()]);
        let mut at_place: HashMap<u32, Dug> = HashMap::new();
        let (mut in_doubt, mut full) = (false, Vec::with_capacity(rows.len()));
        for &r in rows {
            let mut put = |dug: &Dug| {
                in_doubt |= dug.in_doubt;
                for (k, p) in dug.periods.iter().enumerate() {
                    of.push(r as u32);
                    period.push(*p);
                    full.push(dug.full);
                    shares.iter_mut().enumerate().for_each(|(kind, s)| s.push(dug.shares[kind * dug.periods.len() + k]));
                }
            };
            match &self.on {
                OnRows::Each => put(&self.split_task(r as u32)),
                OnRows::Places { place_of, from, on } => {
                    let p = place_of[r];
                    let tasks = if p == NO_PLACE { &[][..] } else { &on[from[p as usize] as usize..from[p as usize + 1] as usize] };
                    put(at_place.entry(p).or_insert_with(|| self.dug_at(p, tasks, &kinds, every_task)));
                }
            }
        }

        let word = |p: &u32| Some(self.label(*p).to_string());
        let mut columns = vec![TableColumn::text(&self.column, period.iter().map(word).collect())];
        columns.extend(held.iter().zip(&kind_of).map(|(c, kind)| {
            let values = match (&c.values, kind) {
                (ColumnValues::Number(v), Some(k)) => ColumnValues::Number(of.iter().zip(&shares[*k]).map(|(&r, s)| v[r as usize].map(|x| x * s)).collect()),
                (ColumnValues::Number(v), None) => ColumnValues::Number(of.iter().map(|&r| v[r as usize]).collect()),
                (ColumnValues::Text(v), _) => ColumnValues::Text(of.iter().map(|&r| v[r as usize].clone()).collect()),
            };
            with_values(c, values)
        }));
        let by_hours = held.iter().zip(&kind_of).filter(|(_, k)| in_doubt && **k == Some(0)).map(|(c, _)| c.name.clone()).collect();
        let table = Table { columns, calculated: self.whole.calculated.clone(), levels: self.whole.levels.clone(), objects: self.whole.objects, ..Default::default() };
        Parts { table, of: Arc::new(of), period: Arc::new(period), share: Arc::new(shares.swap_remove(0)), full, split: self.split.clone(), scenario: self.scenario, by_hours }
    }

    /// A row of the run's own output: its own task, all of it dug.
    fn split_task(&self, task: u32) -> Dug {
        let (periods, shares): (Vec<u32>, Vec<f64>) = self.split.of(task).iter().copied().unzip();
        Dug { full: shares == [1.0], periods, shares, in_doubt: false }
    }

    /// How much of its field a process has at a place: none where that isn't known, or there's none of it.
    fn quantity(&self, process: u32, place: u32) -> Option<f64> {
        self.processes[process as usize].quantity.as_ref().map(|q| q[place as usize]).filter(|q| *q > 0.0)
    }

    /// The periods a place was dug in, and each kind's share in each.
    fn dug_at(&self, place: u32, tasks: &[(u32, f64)], kinds: &[By], every_task: bool) -> Dug {
        let of_kind: Vec<HashMap<u32, f64>> = {
            let hours = self.by_hours(place, tasks);
            kinds.iter().map(|k| if let By::Dug(by) = k { self.by_dug(by, place, tasks).unwrap_or_else(|| hours.clone()) } else { hours.clone() }).collect()
        };
        let drilled = tasks.iter().filter(|_| every_task).flat_map(|(t, _)| self.split.of(*t)).map(|(p, _)| *p);
        let mut periods: Vec<u32> = of_kind.iter().flat_map(|k| k.iter().filter(|(_, s)| **s > 0.0).map(|(p, _)| *p)).chain(drilled).collect();
        periods.sort_unstable();
        periods.dedup();
        if periods.is_empty() {
            periods.push(NOT_DUG);
        }
        let shares: Vec<f64> = of_kind.iter().flat_map(|k| periods.iter().map(|p| k.get(p).copied().unwrap_or(0.0))).collect();
        // Blocks dug by several processes, over several periods: which of them a column goes with matters.
        let mut digging: Vec<u32> = tasks.iter().map(|(t, _)| self.tasks[*t as usize].process).filter(|p| self.processes[*p as usize].digs).collect();
        digging.sort_unstable();
        digging.dedup();
        Dug { in_doubt: digging.len() > 1 && periods.len() > 1, full: periods.len() == 1 && shares.iter().all(|s| *s == 1.0), periods, shares }
    }

    /// The part of a place's field a process has dug, from what its tasks there did; none where how much there is isn't
    /// known.
    fn part_dug(&self, process: u32, place: u32, tasks: &[(u32, f64)]) -> Option<f64> {
        let there = self.quantity(process, place)?;
        let done: f64 = tasks.iter().map(|(t, w)| (&self.tasks[*t as usize], w)).filter(|(t, _)| t.process == process).map(|(t, w)| t.done * w).sum();
        let part = done / there;
        Some(if part >= 1.0 - ALL_OF_IT { 1.0 } else { part.max(0.0) })
    }

    /// Shares by what some processes dug of a place; none where none of them has anything there.
    fn by_dug(&self, by: &[u32], place: u32, tasks: &[(u32, f64)]) -> Option<HashMap<u32, f64>> {
        let dug = |t: &u32, w: &f64| self.tasks[*t as usize].done * w;
        let here: Vec<(u32, f64)> = tasks.iter().copied().filter(|(t, _)| by.contains(&self.tasks[*t as usize].process)).collect();
        let parts: Vec<f64> = by
            .iter()
            .filter_map(|&p| {
                let any = here.iter().any(|(t, _)| self.tasks[*t as usize].process == p);
                // Dug, and how much there is isn't known: all of it.
                self.part_dug(p, place, tasks).or_else(|| any.then_some(1.0))
            })
            .collect();
        if parts.is_empty() {
            return None;
        }
        let amounts = here.iter().map(|(t, w)| (*t, dug(t, w))).collect::<Vec<_>>();
        Some(self.shared_out(&amounts, parts.iter().sum::<f64>() / parts.len() as f64))
    }

    /// Shares by the hours every digging process worked on a place, as much of it dug as they've dug of theirs.
    fn by_hours(&self, place: u32, tasks: &[(u32, f64)]) -> HashMap<u32, f64> {
        let digs = |t: &u32| self.processes[self.tasks[*t as usize].process as usize].digs;
        let hours: Vec<(u32, f64)> = tasks.iter().filter(|(t, _)| digs(t)).map(|(t, w)| (*t, self.tasks[*t as usize].hours * w)).collect();
        let parts: Vec<f64> = (0u32..).zip(&self.processes).filter(|(_, p)| p.digs).filter_map(|(k, _)| self.part_dug(k, place, tasks)).collect();
        let part = if parts.is_empty() { 1.0 } else { parts.iter().sum::<f64>() / parts.len() as f64 };
        self.shared_out(&hours, part)
    }

    /// The part dug shared over the periods by each task's weight, and the rest not dug.
    fn shared_out(&self, weights: &[(u32, f64)], part: f64) -> HashMap<u32, f64> {
        let all: f64 = weights.iter().map(|(_, w)| w).sum();
        let part = if weights.is_empty() { 0.0 } else { part };
        let mut out = HashMap::new();
        for (t, w) in weights {
            let w = if all > 0.0 { w / all } else { 1.0 / weights.len() as f64 };
            for (p, s) in self.split.of(*t) {
                *out.entry(*p).or_insert(0.0) += w * s;
            }
        }
        // All in one period is all of it, to the last digit.
        if out.len() == 1 {
            out.values_mut().for_each(|s| *s = 1.0);
        }
        out.values_mut().for_each(|s| *s *= part);
        if part < 1.0 {
            out.insert(NOT_DUG, 1.0 - part);
        }
        out
    }

    /// What's to be said of the split: the run out of date, the columns shared out by hours, and every one whose periods
    /// don't add up to the whole, `totals` being each adding column's name, its periods' sum and its whole.
    pub fn notes(&self, parts: &Parts, shown: &dyn Fn(&str) -> bool, totals: &[(String, f64, f64)]) -> Vec<String> {
        let mut out: Vec<String> = self.said.iter().cloned().collect();
        let hours: Vec<&str> = parts.by_hours.iter().map(String::as_str).filter(|n| shown(n)).collect();
        if let Some((first, rest)) = hours.split_first() {
            let more = if rest.is_empty() { String::new() } else { format!(" and {} more", rest.len()) };
            out.push(format!("{first}{more}: shared over the {} by the hours worked on each block, since no process of {} digs {}. Name the process it goes with under {}'s Reporting fields", self.plural, self.name, if rest.is_empty() { "it" } else { "them" }, self.name));
        }
        for (name, periods, whole) in totals {
            let off = periods - whole;
            let more = if off > 0.0 { "more" } else { "less" };
            out.push(format!(
                "{name}: the {} add up to {} and the whole is {}, {} {more}. Its formula gives a part of a block something other than that part of the block's own",
                self.plural,
                figure(*periods),
                figure(*whole),
                figure(off.abs())
            ));
        }
        out
    }
}

/// A figure as it's read: whole with its thousands marked, or to four figures where it's small.
fn figure(x: f64) -> String {
    if x.abs() >= 1_000.0 || x == x.trunc() { zd_sched::amount(x) } else { format!("{:.*}", if x.abs() >= 1.0 { 2 } else { 4 }, x) }
}

/// The periods a place was dug in, [`NOT_DUG`] last, and each kind's share of it in each: kind by kind.
struct Dug {
    periods: Vec<u32>,
    shares: Vec<f64>,
    /// All of it in the one period.
    full: bool,
    in_doubt: bool,
}

/// Every column of values read by a digging process's field where that's a formula, through the formulas it reads too.
fn read_by_dug(table: &Table, processes: &[Process], lookup: ParameterLookup<'_>) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for (k, p) in (0u32..).zip(processes).filter(|(_, p)| p.digs && !p.field.is_empty()) {
        if table.columns.iter().any(|c| same_name(&c.name, &p.field)) || !table.calculated.iter().any(|c| same_name(&c.name, &p.field)) {
            continue;
        }
        let worked = Worked::out(table, &|n| same_name(n, &p.field), &[], &|_| String::new(), lookup);
        out.extend(table.columns.iter().filter(|c| worked.reads_by_name(&c.name)).map(|c| (c.name.clone(), k)));
    }
    out
}

/// How much of each process's field is at each place, a formula's worked out first.
fn quantities(table: &Table, processes: &mut [Process], place_of: &[u32], places: usize, lookup: ParameterLookup<'_>) {
    let fields: Vec<String> = processes.iter().map(|p| p.field.clone()).filter(|f| !f.is_empty()).collect();
    let worked = crate::table_calc::with_worked_out(table, &|n| fields.iter().any(|f| same_name(f, n)), lookup).ok().and_then(|(t, _)| t);
    let table = worked.as_ref().unwrap_or(table);
    for p in processes.iter_mut().filter(|p| !p.field.is_empty()) {
        let Some(ColumnValues::Number(v)) = table.columns.iter().find(|c| same_name(&c.name, &p.field)).map(|c| &c.values) else { continue };
        let mut at = vec![0.0; places];
        v.iter().zip(place_of).filter(|(_, p)| **p != NO_PLACE).for_each(|(x, p)| at[*p as usize] += x.unwrap_or(0.0));
        p.quantity = Some(at);
    }
}

/// The tasks by place, each with the part of it there: a blast's by how much of its field each of its blocks has.
fn put(tasks: &[RunTask], processes: &[Process], place_of: Vec<u32>, places: usize, placed: &[(u32, u32)], elsewhere: &[bool]) -> OnRows {
    let there = |p: u32, t: u32| processes[tasks[t as usize].process as usize].quantity.as_ref().map_or(0.0, |q| q[p as usize]);
    let (mut count, mut all) = (vec![0u32; tasks.len()], vec![0.0; tasks.len()]);
    for &(p, t) in placed {
        count[t as usize] += 1;
        all[t as usize] += there(p, t);
    }
    let weight = |p: u32, t: u32| {
        let k = t as usize;
        match (count[k], elsewhere[k], all[k] > 0.0) {
            (1, false, _) => 1.0,
            // Some of it is on blocks this table hasn't: what's here is what these have of it.
            (_, true, true) if tasks[k].done > 0.0 => (there(p, t) / tasks[k].done).min(1.0),
            (_, _, true) => there(p, t) / all[k],
            (n, ..) => 1.0 / f64::from(n),
        }
    };
    let mut from = vec![0u32; places + 1];
    placed.iter().for_each(|&(p, _)| from[p as usize + 1] += 1);
    (0..places).for_each(|p| from[p + 1] += from[p]);
    let (mut next, mut on) = (from.clone(), vec![(0u32, 0.0); placed.len()]);
    for &(p, t) in placed {
        on[next[p as usize] as usize] = (t, weight(p, t));
        next[p as usize] += 1;
    }
    OnRows::Places { place_of, from, on }
}

/// What the parts need of the table's own columns: those asked for and what totals them, its levels and names, and
/// everything its formulas read.
pub(crate) fn needed<'b>(table: &'b Table, worked: &'b Worked<'_>, asked: &'b dyn Fn(&str) -> bool) -> impl Fn(&str) -> bool + 'b {
    let weighed: Vec<String> = table.columns.iter().filter(|c| asked(&c.name)).flat_map(totalled_by).collect();
    let mut always = table.level_names();
    always.extend(zd_core::leaves::levels(table));
    always.extend(["name", "case", "area"].map(String::from));
    // A formula's name that a column of values has is left to that column.
    always.extend(table.calculated.iter().map(|c| c.name.clone()));
    move |n: &str| asked(n) || always.iter().any(|a| a == n) || weighed.iter().any(|w| w == n) || worked.reads(n)
}
