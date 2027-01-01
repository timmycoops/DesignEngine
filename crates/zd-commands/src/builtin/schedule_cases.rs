//! A scenario's cases and levers run (decision 0137): the scenario as it is, each case, and each lever at its low and its
//! high, side by side. `schedule.run_cases` keeps what each came to, its figures by month and not its whole schedule, in
//! two tables of the scenario's own; the scenario's output is never touched.
//!
//! Each run is the scenario's setup tables with the case's changes made in them ([`super::schedule_case_rows`]), checked and
//! run as `schedule.run` would, so it digs what a copy of the scenario with those changes typed in would, every task to the
//! last digit. What the changes don't reach is the scenario's own check, not made again; and where they reach only its
//! blend, its own run isn't either. Its coal is then blended as the scenario's is ([`super::schedule_case_product`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Attributes, Body, Change, ColumnValues, Object, ObjectId, ObjectKind, Project, Schedule, Table, TableColumn, TableIn};
use zd_sched::calendar::when;
use zd_sched::costs::{Per, measure};
use zd_sched::paths::Mark;
use zd_sched::periods::{PeriodEdges, PeriodKind, RunColumns};
use zd_sched::{Params, Sequenced, TruckRun, side_by_side};

use super::schedule::{SCHEDULE_ATTRIBUTE, SCHEDULE_TABLE_ATTRIBUTE, SCHEDULES_LAYER, days_said, output_table};
use super::schedule_blend::blended_by;
use super::schedule_case_made::as_if_run;
use super::schedule_case_picks::{ChangeSaid, Saying, ready_to_use};
use super::schedule_case_ramps::{CASE_RAMPS_TABLE, RampFigures, dug_by, kept_ramps, ramp_figures, ramps_table};
use super::schedule_case_product::{CaseProduct, add_product, is_blended, product_marks};
use super::schedule_case_rows::{CaseChange, CaseRows, LeverRows, Trial, TrialLookup, cases_from_table, change, levers_from_table};
use super::schedule_case_swaps::{USE, made_in_order, used_object, whole_part};
use super::schedule_costs::add_costs;
use super::schedule_fields::{TasksCarrying, carried, report_fields};
use super::schedule_held::{Base, ReadySetup, SetupCache, SetupParts};
use super::schedule_path_edits::words_table;
use super::schedule_path_tasks::setup_ran;
use super::schedule_results::{numbers, result_tables, words};
use super::schedule_setup::{owned_by, set_part, setup_parts};
use super::schedule_tree::names_parameter_table;
use crate::table_measures::on_a_run;
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// Which of a scenario's tables hold its cases' runs, a row a run, and their figures, a row a run a month.
pub const CASE_RUNS_TABLE: &str = "case runs";
pub const CASE_MONTHS_TABLE: &str = "case months";
/// What the scenario was when they were run, to say when it has changed since.
const CASES_READ_ATTRIBUTE: &str = "cases read";
/// The most runs at once.
pub const MOST_CASE_RUNS: usize = 200;
/// How many of the first months early coal, waste and strip ratio are over.
pub(super) const EARLY_MONTHS: usize = 12;
const WAITING: &str = "Waiting for trucks";
/// What a run's product is kept by: which answer it is, or why there's none; and in its months, its worth.
const BLEND_ANSWER: &str = "Blend";
const NOT_BLENDED: &str = "Not blended";
const SHORT: &str = "Short of the least wanted";
const WORTH: &str = "Product worth";
const PRODUCT: &str = "Product\\";

/// What a run is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseKind {
    /// The scenario as it is.
    Base,
    Case,
    /// A lever at its low, and at its high.
    Low,
    High,
}

impl CaseKind {
    pub(super) fn word(self) -> &'static str {
        match self {
            CaseKind::Base => "base",
            CaseKind::Case => "case",
            CaseKind::Low => "low",
            CaseKind::High => "high",
        }
    }

    fn from_word(w: &str) -> Option<CaseKind> {
        [CaseKind::Base, CaseKind::Case, CaseKind::Low, CaseKind::High].into_iter().find(|k| k.word() == w)
    }
}

/// A quantity by month: what a process did, or a reporting field.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseSeries {
    pub name: String,
    pub unit: String,
    pub months: Vec<Option<f64>>,
}

/// One of the scheduled table's measures (0156) on a run: each month's, and what its first twelve months come to, worked on
/// their totals.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseMeasure {
    pub name: String,
    pub unit: String,
    pub months: Vec<Option<f64>>,
    pub early: Option<f64>,
}

/// What a run came to.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CaseFigures {
    /// Its first day, and when it ends: in words, and in clock hours from that day's midnight.
    pub start: String,
    pub finish: String,
    pub finish_hour: f64,
    pub tasks: usize,
    pub undone: usize,
    /// Operating hours its units waited for trucks.
    pub waited: f64,
    /// Its months, and the day each starts.
    pub months: Vec<String>,
    pub from: Vec<String>,
    /// What each process did in each, then its reporting fields.
    pub done: Vec<CaseSeries>,
    pub fields: Vec<CaseSeries>,
    /// The hours its units waited for trucks in each.
    pub waiting: Vec<f64>,
    /// What its coal makes, where the scenario has a blend; or why it couldn't be blended.
    pub product: Option<CaseProduct>,
    pub not_blended: Option<String>,
    /// What each cost with a rate came to in each month, $ (0139); or why its costs can't be worked out.
    pub costs: Vec<CaseSeries>,
    pub not_costed: Option<String>,
    /// The measures of the table it schedules, in its order; or why they can't be worked out.
    pub measures: Vec<CaseMeasure>,
    pub not_measured: Option<String>,
    /// What its rolling ramps came to (0142); none where it has none.
    pub ramps: Option<RampFigures>,
}

/// A run: what it's of, its changes in words, and what it came to or why it couldn't be run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseRun {
    pub kind: CaseKind,
    /// The case or the lever; the scenario's name for the scenario as it is.
    pub name: String,
    /// What each change did, a line each: `Rates: rate 1000 to 1100 on 3 rows`.
    pub said: Vec<String>,
    pub refused: Option<String>,
    pub figures: Option<CaseFigures>,
    /// The changes it was of, to know the same run by.
    #[serde(skip)]
    mark: String,
}

/// A scenario ready to be tried with changes.
pub(super) struct Tried<'a> {
    held: &'a SetupCache,
    pub(super) project: &'a Project,
    pub(super) schedule: &'a Arc<Object>,
    pub(super) table_object: &'a Arc<Object>,
    rest: Arc<Vec<Arc<Object>>>,
    pub(super) parts: SetupParts,
    params: Arc<Params>,
    base: Arc<Base>,
    ready: ReadySetup,
    /// The scheduled table with every calculated column worked out, for its reporting fields.
    worked: Arc<Table>,
    /// The scenario run as it is, once, for every case that changes nothing a schedule reads.
    as_is: OnceLock<Result<Arc<(Ran, CaseFigures)>, String>>,
    /// The periods its cases are blended by; none where they aren't.
    pub(super) blend_by: Option<String>,
}

/// A whole run of a setup.
pub(super) struct Ran {
    pub(super) ready: ReadySetup,
    pub(super) done: Sequenced,
    pub(super) trucks: Option<TruckRun>,
    /// The scheduled table worked out again, where a change reaches its formulas.
    worked: Option<Table>,
    /// The table it dug from where that's another (CL5), with every calculated column worked out.
    pub(super) table: Option<(Arc<Object>, Arc<Table>)>,
}

impl<'a> Tried<'a> {
    pub(super) fn new(held: &'a SetupCache, project: &'a Project, id: ObjectId) -> Result<Tried<'a>, String> {
        let schedule = project.object(id).ok_or_else(|| format!("no object {id}"))?;
        let Body::Schedule(s) = &schedule.body else { return Err(format!("{} isn't a schedule", schedule.name)) };
        let named = |e: String| format!("{}: {e}", schedule.name);
        let parts = setup_parts(project, &schedule.name, s)?;
        let table_object = project.object(s.table.expect("read above")).expect("read above");
        let not_ready = held.not_ready(&parts.table);
        if !not_ready.is_empty() {
            return Err(format!("{} isn't ready for a schedule. {}", table_object.name, not_ready.join(". ")));
        }
        let checked = held.check(project, table_object, &parts, project).map_err(|e| named(e.replace("{table}", &table_object.name)))?;
        let ready = ReadySetup::to_run(checked).map_err(|refusal| named(format!("nothing can be tried until its setup is checked. {refusal}")))?;
        let base = held.base_of(&parts).ok_or_else(|| named("its setup changed as it was read: try again".into()))?;
        Ok(Tried { held, project, schedule, table_object, rest: held.rest(project), params: held.params(project), base, ready, worked: held.worked_out(&parts.table, project), as_is: OnceLock::new(), blend_by: is_blended(project, s).then(|| blended_by(project, id)), parts })
    }

    /// The setup with these changes made in its tables, one after another, and what each did in words.
    pub(super) fn trial(&self, changes: &[CaseChange]) -> Result<(Trial, Vec<String>), String> {
        let mut trial = Trial::new(self.parts.clone(), (*self.params).clone());
        let mut said = vec![String::new(); changes.len()];
        for k in made_in_order(changes) {
            let c = &changes[k];
            let which = if c.change.trim().is_empty() { String::new() } else { format!("{}: ", c.change.trim()) };
            said[k] = change(self.held, &mut trial, self.project, &self.rest, c).and_then(|said| ready_to_use(self.held, &trial, c).map(|()| said)).map_err(|e| format!("{which}{e}"))?;
        }
        Ok((trial, said))
    }

    /// Whether a trial digs what the scenario as it is does: it changes nothing, or only what its blend reads.
    fn digs_the_same(&self, trial: &Trial) -> bool {
        trial.swapped.is_empty() && trial.parts.dig_the_same(&self.parts)
    }

    /// The scenario run with these changes made; as it is with none.
    pub(super) fn run(&self, changes: &[CaseChange]) -> Result<Ran, String> {
        self.run_trial(&self.trial(changes)?.0)
    }

    /// A setup already changed, checked and run.
    pub(super) fn run_trial(&self, trial: &Trial) -> Result<Ran, String> {
        if self.digs_the_same(trial) {
            return self.run_ready(self.ready.clone(), None);
        }
        let lookup = TrialLookup { project: self.project, swapped: &trial.swapped };
        let table_object = trial.used.get("table").unwrap_or(self.table_object);
        let checked = self.held.check_changed(self.project, table_object, &self.base, &trial.parts, &trial.params, &lookup).map_err(|e| e.replace("{table}", &table_object.name))?;
        let ready = ReadySetup::to_run(Arc::new(checked))?;
        if !Arc::ptr_eq(&trial.parts.table, &self.parts.table) {
            let table = trial.parts.table.clone();
            let worked = crate::table_calc::with_worked_out(&table, &|_| true, &lookup).ok().and_then(|(w, _)| w).map_or(table, Arc::new);
            return Ok(Ran { table: Some((table_object.clone(), worked)), ..self.run_ready(ready, None)? });
        }
        let reached = self.parts.table.calculated.iter().any(|c| trial.swapped.keys().any(|p| c.reads_parameters(*p)));
        let worked = if reached { crate::table_calc::with_worked_out(&self.parts.table, &|_| true, &lookup).ok().and_then(|(w, _)| w) } else { None };
        self.run_ready(ready, worked)
    }

    fn run_ready(&self, ready: ReadySetup, worked: Option<Table>) -> Result<Ran, String> {
        let haulage = ready.haulage.as_deref();
        let mut done = zd_sched::sequence_with(&ready.plan, &ready.reach, &ready.clocks, &ready.line, haulage, ready.truck_limit, ready.dumps.as_deref());
        let trucks = haulage.map(|h| TruckRun::new(h, ready.truck_limit, std::mem::take(&mut done.far)));
        if done.events.is_empty() {
            return Err("no unit could do any task in its hours".into());
        }
        Ok(Ran { ready, done, trucks, worked, table: None })
    }

    /// A trial's run and its figures, all but its product: the scenario's own where that's what it digs.
    fn ran(&self, trial: &Trial) -> Result<Arc<(Ran, CaseFigures)>, String> {
        let run = || {
            let ran = self.run_trial(trial)?;
            let figures = self.figures(&ran);
            Ok(Arc::new((ran, figures)))
        };
        if self.digs_the_same(trial) { self.as_is.get_or_init(run).clone() } else { run() }
    }

    /// What a run came to, by month.
    pub(super) fn figures(&self, ran: &Ran) -> CaseFigures {
        let (ready, plan) = (&ran.ready, &ran.ready.plan);
        let end = ran.done.end();
        let edges = zd_sched::kind_edges(PeriodKind::Month, &ready.line, end);
        let columns = RunColumns::new(ready, &ran.done.events);
        let spans = columns.spans(ran.trucks.as_ref());
        let clocks: Vec<_> = ready.clocks.iter().cloned().map(Some).collect();
        let cut = zd_sched::cut(spans, plan.processes.len(), clocks.len(), &edges.edges, end, &clocks);
        let waited = zd_sched::cut_trucks(spans, clocks.len(), &edges.edges, end, &clocks).map(|t| t.waited).unwrap_or_default();
        let all = |v: Vec<f64>| v.into_iter().map(Some).collect::<Vec<_>>();
        let done = plan.processes.iter().zip(&plan.units).zip(cut.done).map(|((p, unit), v)| CaseSeries { name: p.name.clone(), unit: unit.clone(), months: all(v) }).collect();

        let fields = report_fields(self.project, self.schedule.id).unwrap_or_default();
        let reported = if fields.is_empty() {
            Default::default()
        } else {
            let row: Vec<Option<usize>> = columns.leaf.iter().map(|l| Some(*l as usize)).collect();
            let names: Vec<String> = plan.processes.iter().map(|p| p.name.clone()).collect();
            let process_field = plan.processes.iter().map(|p| (p.name.to_lowercase(), p.field.clone())).collect();
            let (object, table, worked) = match &ran.table {
                Some((o, worked)) => (o, if let Body::Table(t) = &o.body { t } else { worked }, &**worked),
                None => (self.table_object, &self.parts.table, ran.worked.as_ref().unwrap_or(&self.worked)),
            };
            carried(fields, TasksCarrying { table_name: &object.name, table, worked, processes: &names, process_field: &process_field, process: &columns.process, done: &columns.done, row: &row })
        };
        let fields = reported.views.iter().zip(&reported.carried).map(|(v, c)| CaseSeries {
            name: v.name.clone(),
            unit: v.unit.clone(),
            months: zd_sched::fields::period_values(c.how, &zd_sched::cut_amounts(spans, &c.parts, &edges.edges, &clocks)),
        });
        CaseFigures {
            start: ready.line.start.to_string(),
            finish: when(ready.line.at(end)),
            finish_hour: end,
            tasks: ran.done.events.iter().map(|e| e.task).collect::<std::collections::HashSet<_>>().len(),
            undone: ran.done.undone.len(),
            waited: ran.done.events.iter().map(|e| e.waited).sum(),
            fields: fields.collect(),
            waiting: (0..edges.edges.len()).map(|k| waited.iter().map(|u| u[k]).sum()).collect(),
            product: None,
            not_blended: None,
            costs: Vec::new(),
            not_costed: None,
            measures: Vec::new(),
            not_measured: None,
            ramps: if plan.ramps.any() { ramp_figures(plan, &dug_by(plan, &ran.done.events), &edges.ends) } else { None },
            months: edges.labels,
            from: edges.from,
            done,
        }
    }

    /// A run and what it came to, or why it couldn't be run.
    fn case(&self, kind: CaseKind, name: &str, changes: &[CaseChange]) -> CaseRun {
        self.case_and(kind, name, changes, |_| ()).0
    }

    /// The same, with something more read off the run before it's let go.
    pub(super) fn case_and<T>(&self, kind: CaseKind, name: &str, changes: &[CaseChange], also: impl FnOnce(&Ran) -> T) -> (CaseRun, Option<T>) {
        let mark = mark_of(changes);
        let done = self.trial(changes).and_then(|(trial, said)| {
            let ran = self.ran(&trial)?;
            let mut figures = ran.1.clone();
            // A schedule whose coal can't be blended, or whose costs can't be read, is still a schedule: it says why it has none.
            let costed = trial.parts.part("costs").is_some_and(|t| t.rows() > 0);
            let scheduled = trial.used.get("table").unwrap_or(self.table_object);
            let measured = matches!(&scheduled.body, Body::Table(t) if t.measures().next().is_some());
            if self.blend_by.is_some() || costed || measured {
                let project = as_if_run(self, &trial, &ran.0);
                let project = project.as_ref().map_err(Clone::clone);
                if costed {
                    figures.not_costed = project.clone().and_then(|p| add_costs(p, self.schedule.id, &mut figures)).err();
                }
                if measured {
                    let edges = zd_sched::kind_edges(PeriodKind::Month, &ran.0.ready.line, ran.0.done.end());
                    figures.not_measured = project.clone().and_then(|p| add_measures(p, self.schedule.id, &edges, &mut figures)).err();
                }
                if let Some(by) = &self.blend_by {
                    figures.not_blended = project.and_then(|p| add_product(p, self.schedule.id, by, &mut figures)).err();
                }
            }
            Ok((also(&ran.0), figures, said))
        });
        match done {
            Ok((more, figures, said)) => (CaseRun { kind, name: name.into(), figures: Some(figures), said, refused: None, mark }, Some(more)),
            Err(e) => (CaseRun { kind, name: name.into(), figures: None, said: Vec::new(), refused: Some(e), mark }, None),
        }
    }
}

/// Its table's measures on what it dug, by month and over its first twelve.
fn add_measures(project: &Project, id: ObjectId, months: &PeriodEdges, figures: &mut CaseFigures) -> Result<(), String> {
    let dug = on_a_run(project, id, months, |dug| (dug.each(), dug.in_first(EARLY_MONTHS)))?;
    let (each, early) = dug.unwrap_or_default();
    figures.measures = each.into_iter().zip(early).map(|(m, early)| CaseMeasure { name: m.name, unit: m.unit, months: m.each, early }).collect();
    Ok(())
}

fn mark_of(changes: &[CaseChange]) -> String {
    changes.iter().map(CaseChange::mark).collect::<Vec<_>>().join("\n")
}

/// A scenario run with each of these sets of changes, side by side, nothing written: a case with one of its changes taken
/// out, say, or each change alone. One that can't be run says why and holds up none of the others.
pub fn schedule_try_changes(held: &SetupCache, project: &Project, id: ObjectId, sets: &[Vec<CaseChange>]) -> Result<Vec<CaseRun>, String> {
    let tried = Tried::new(held, project, id)?;
    if sets.len() > MOST_CASE_RUNS {
        return Err(format!("{}: {} runs at once, more than {MOST_CASE_RUNS}", tried.schedule.name, sets.len()));
    }
    let kind = |changes: &[CaseChange]| if changes.is_empty() { CaseKind::Base } else { CaseKind::Case };
    Ok(side_by_side(sets.len(), |i| tried.case(kind(&sets[i]), "", &sets[i])))
}

/// The output a scenario would have with these changes made, every task as `schedule.run` writes it; nothing is written.
pub fn schedule_case_output(held: &SetupCache, project: &Project, id: ObjectId, changes: &[CaseChange]) -> Result<Table, String> {
    let tried = Tried::new(held, project, id)?;
    let ran = tried.run(changes).map_err(|e| format!("{}: {e}", tried.schedule.name))?;
    Ok(output_table(&ran.ready, &ran.done))
}

/// A part of a scenario as a table.
fn part_table(project: &Project, id: Option<ObjectId>) -> Option<&Table> {
    project.object(id?).and_then(|o| if let Body::Table(t) = &o.body { Some(&**t) } else { None })
}

/// The scenario's levers and cases as their tables have them now.
pub(super) fn rows_of(project: &Project, s: &Schedule) -> Result<(Vec<LeverRows>, Vec<CaseRows>), String> {
    let levers = part_table(project, s.levers).map(levers_from_table).transpose()?.unwrap_or_default();
    let cases = part_table(project, s.cases).map(cases_from_table).transpose()?.unwrap_or_default();
    Ok((levers, cases))
}

/// What every case's figures hang on besides its own changes: a line a table, its id and a mark of what it says, with the
/// revision of the table scheduled and any parameter table its cases name.
fn read_marks(project: &Project, rest: &[Arc<Object>], id: ObjectId, s: &Schedule) -> String {
    let mut lines: Vec<String> = setup_ran(project, s).lines().map(String::from).collect();
    lines.extend(s.table.and_then(|id| project.object(id)).map(|o| format!("{}\trevision {}", o.id, o.revision)));
    lines.extend([s.paths, s.sorts, s.fields, s.groups].into_iter().filter_map(|id| table_mark(project, id)));
    let own: Vec<Body> = [s.levers, s.cases].into_iter().filter_map(|id| project.object(id?)).map(|o| o.body.clone()).collect();
    for o in rest {
        let Body::ParameterTable(p) = &o.body else { continue };
        if own.iter().any(|t| names_parameter_table(t, o.id, &o.name)) && !lines.iter().any(|l| l.starts_with(&o.id.to_string())) {
            let mut mark = Mark::default();
            mark.word(&serde_json::to_string(&**p).unwrap_or_default());
            lines.push(format!("{}\t{}", o.id, mark.hex()));
        }
    }
    lines.push(format!("trucks\t{} {}", s.truck_limit, s.truck_share));
    if is_blended(project, s) {
        lines.extend(product_marks(project, s, &blended_by(project, id)));
    }
    lines.extend(table_mark(project, s.costs));
    lines.join("\n")
}

/// A table's id and a mark of all it says, a line.
fn table_mark(project: &Project, id: Option<ObjectId>) -> Option<String> {
    let o = project.object(id?)?;
    let Body::Table(t) = &o.body else { return None };
    let (columns, rows) = words_table(t);
    let mut mark = Mark::default();
    columns.iter().chain(rows.iter().flatten()).for_each(|w| mark.word(w));
    t.calculated.iter().for_each(|c| (mark.word(&c.name), mark.word(&c.script)).0);
    Some(format!("{}\t{}", o.id, mark.hex()))
}

/// What tells a run's changes, in its mark, from what they use in place of the scenario's own (CL5).
const USES: &str = "\nuses\t";

/// What a scenario's cases use in place of its own, each with a mark of what it says: kept with the runs that use it, so a
/// change to it puts those out of date and no other.
struct Used<'a> {
    rest: &'a [Arc<Object>],
    marks: HashMap<(Option<&'static str>, ObjectId), String>,
}

impl<'a> Used<'a> {
    /// `read` is what every case reads: only what a used table reads besides is marked, as a scenario that used it would.
    fn new(project: &Project, rest: &'a [Arc<Object>], id: ObjectId, s: &Schedule, read: &str) -> Used<'a> {
        let every: BTreeSet<&str> = read.lines().collect();
        let mark = |(c, o): (CaseChange, &Arc<Object>)| {
            let part = whole_part(&c);
            let lines: Vec<String> = match (part, &o.body) {
                (Some(part), _) => {
                    let mut with = s.clone();
                    let _ = set_part(&mut with, part, Some(o.id));
                    let table = (part == "table").then(|| format!("{}\trevision {}", o.id, o.revision));
                    let washed = if part == "washability" { product_marks(project, &with, &blended_by(project, id)) } else { Vec::new() };
                    setup_ran(project, &with).lines().map(String::from).chain(table).chain(washed).collect()
                }
                (None, Body::Schedule(other)) => [other.paths, other.sorts, other.groups].into_iter().filter_map(|id| table_mark(project, id)).collect(),
                _ => Vec::new(),
            };
            let mut mark = Mark::default();
            lines.iter().filter(|l| !every.contains(l.as_str())).for_each(|l| mark.word(l));
            ((part, o.id), mark.hex())
        };
        Used { rest, marks: used_by(project, rest, s).into_iter().map(mark).collect() }
    }

    /// What each change uses, by name, with its mark; one that isn't there any more is marked so.
    fn of(&self, changes: &[CaseChange]) -> Vec<(String, String)> {
        let uses = changes.iter().filter(|c| c.how.trim().eq_ignore_ascii_case(USE));
        uses.map(|c| match used_object(self.rest, c) {
            Some(o) => (o.name.clone(), self.marks.get(&(whole_part(c), o.id)).map(|m| format!("{} {m}", o.id)).unwrap_or_default()),
            None => (c.to.trim().to_string(), "gone".into()),
        })
        .collect()
    }

    /// A run's mark: its changes, and what they use as it is now.
    fn mark(&self, changes: &[CaseChange]) -> String {
        let uses: Vec<String> = self.of(changes).into_iter().map(|(_, m)| m).collect();
        if uses.is_empty() { mark_of(changes) } else { format!("{}{USES}{}", mark_of(changes), uses.join("; ")) }
    }

    /// The first of what its changes use that isn't as it was when a run with this mark was made; none where the changes
    /// themselves are others.
    fn changed(&self, mark: &str, changes: &[CaseChange]) -> Option<String> {
        let (its, was) = mark.split_once(USES)?;
        let was: Vec<&str> = was.split("; ").collect();
        (its == mark_of(changes)).then(|| self.of(changes).into_iter().zip(was).find(|((_, now), was)| now != was).map(|((name, _), _)| name))?
    }
}

/// What a scenario's cases and levers use in place of its own, each once: the change that says so, and the table or the
/// scenario it names.
pub(super) fn used_by<'a>(project: &Project, rest: &'a [Arc<Object>], s: &Schedule) -> Vec<(CaseChange, &'a Arc<Object>)> {
    let Ok((levers, cases)) = rows_of(project, s) else { return Vec::new() };
    let all = levers.into_iter().flat_map(|l| l.low.into_iter().chain(l.high)).chain(cases.into_iter().flat_map(|c| c.changes));
    let mut out: Vec<(CaseChange, &Arc<Object>)> = Vec::new();
    for c in all {
        let Some(o) = used_object(rest, &c) else { continue };
        if !out.iter().any(|(d, x)| x.id == o.id && whole_part(d) == whole_part(&c)) {
            out.push((c, o));
        }
    }
    out
}

/// `schedule.run_cases`: a scenario as it is, every case and every lever low and high, run side by side.
pub struct RunCases;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunCasesParams {
    pub schedule: ObjectId,
    /// Runs every one again; otherwise one whose changes and scenario are as they were keeps its figures.
    #[serde(default)]
    pub again: bool,
}

impl Command for RunCases {
    type Params = RunCasesParams;
    const NAME: &'static str = "schedule.run_cases";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Run a scenario's cases, and its levers low and high, side by side with the scenario as it is: what each came to by month. The scenario's setup and its output are only read; one whose changes can't be made says why and holds up none of the others",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The scenario, with a Levers or a Cases table")],
            params: vec![Field::new("again", FieldType::Text, "true runs every one again; otherwise one with nothing changed since keeps its figures")],
            outputs: vec![
                Field::object("runs", ObjectKind::Table, "A row a run: the case or lever, its changes, when it ends, tasks not done, hours waited for trucks, or why it couldn't be run"),
                Field::object("months", ObjectKind::Table, "A row a run a month: what each process did, its reporting fields, the hours waited for trucks and what's standing in rolling ramps at its end"),
                Field::object("ramps", ObjectKind::Table, "Where any has a rolling ramp, a row a strip of each run's: when it stands from and until, what's waiting in it and what stays for good"),
            ],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let started = std::time::Instant::now();
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(s) = &o.body else { return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() }) };
        let blended = is_blended(inputs.project(), s);
        for (_, id) in s.parts().into_iter().filter(|(part, _)| blended || !zd_core::BLEND_PARTS.contains(part)) {
            let _ = inputs.object(id);
        }
        let project = inputs.project();
        for (_, used) in used_by(project, &inputs.setups().rest(project), s) {
            let _ = inputs.object(used.id);
        }
        let invalid = |e: String| CommandError::Invalid(format!("{}: {e}", o.name));
        let (levers, cases) = rows_of(project, s).map_err(invalid)?;
        let mut jobs: Vec<(CaseKind, &str, &[CaseChange])> = vec![(CaseKind::Base, &o.name, &[])];
        jobs.extend(cases.iter().map(|c| (CaseKind::Case, c.name.as_str(), c.changes.as_slice())));
        jobs.extend(levers.iter().flat_map(|l| [(CaseKind::Low, l.name.as_str(), l.low.as_slice()), (CaseKind::High, l.name.as_str(), l.high.as_slice())]).filter(|j| !j.2.is_empty()));
        if jobs.len() == 1 {
            return Err(invalid("it has no cases and no levers to try yet".into()));
        }
        if jobs.len() > MOST_CASE_RUNS {
            return Err(invalid(format!("{} runs at once, more than {MOST_CASE_RUNS}", jobs.len())));
        }

        let setups = inputs.setups();
        let read = read_marks(project, &setups.rest(project), p.schedule, s);
        let rest = setups.rest(project);
        let used = Used::new(project, &rest, p.schedule, s, &read);
        let before = kept_runs(project, &o.name).filter(|(marks, _)| !p.again && *marks == read).map(|(_, runs)| runs).unwrap_or_default();
        let kept: Vec<Option<&CaseRun>> = jobs.iter().map(|(kind, name, changes)| before.iter().find(|r| r.kind == *kind && r.name == *name && r.figures.is_some() && r.mark == used.mark(changes))).collect();
        let to_run: Vec<usize> = (0..jobs.len()).filter(|&i| kept[i].is_none()).collect();
        let mut ran: BTreeMap<usize, CaseRun> = BTreeMap::new();
        if !to_run.is_empty() {
            let tried = Tried::new(setups, project, p.schedule).map_err(CommandError::Invalid)?;
            inputs.progress(0, to_run.len(), "runs");
            let done = side_by_side(to_run.len(), |i| {
                inputs.stop_if_cancelled()?;
                let (kind, name, changes) = jobs[to_run[i]];
                let run = CaseRun { mark: used.mark(changes), ..tried.case(kind, name, changes) };
                inputs.step();
                Ok::<_, CommandError>((to_run[i], run))
            });
            ran = done.into_iter().collect::<Result<_, _>>()?;
        }
        let runs: Vec<CaseRun> = (0..jobs.len()).map(|i| ran.remove(&i).or_else(|| kept[i].cloned()).expect("run or kept")).collect();
        if let Some(e) = &runs[0].refused {
            return Err(invalid(e.clone()));
        }

        let earlier = result_tables(inputs.objects(), &o.name);
        let layer = if s.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { s.layer.clone() };
        // The ramps' table is there from the first run with any, and then says what the last had.
        let ramped = runs.iter().filter_map(|r| r.figures.as_ref()).any(|f| f.ramps.is_some()) || earlier.iter().any(|r| r.what == CASE_RAMPS_TABLE);
        let changes = [(CASE_RUNS_TABLE, runs_table(&runs)), (CASE_MONTHS_TABLE, months_table(&runs))].into_iter().chain(ramped.then(|| (CASE_RAMPS_TABLE, ramps_table(&runs)))).map(|(what, table)| {
            let text = |w: &str| AttrValue::Text(w.to_string());
            let attributes: Attributes = [(SCHEDULE_ATTRIBUTE, text(&o.name)), (SCHEDULE_TABLE_ATTRIBUTE, text(what)), (CASES_READ_ATTRIBUTE, text(&read))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
            let (attributes, body) = (owned_by(o.id, attributes), Body::Table(Arc::new(table)));
            match earlier.iter().find(|r| r.what == what).and_then(|r| project.object(r.id)) {
                Some(e) => Change::Revise { id: e.id, base: e.revision, name: None, layer: None, attributes: Some(attributes), body: Some(body) },
                None => Change::Create { name: format!("{} {what}", o.name), layer: layer.clone(), attributes, body },
            }
        });
        let mut outcome = Outcome::new(changes.collect());
        outcome.said(said(&o.name, &runs, to_run.len(), started.elapsed().as_secs_f64() * 1e3));
        Ok(outcome)
    }
}

/// The runs in a line each: when the scenario ends, and each other against it.
fn said(name: &str, runs: &[CaseRun], ran: usize, ms: f64) -> Vec<String> {
    let base = runs[0].figures.as_ref().expect("refused above");
    let kept = if ran < runs.len() { format!(", {} kept with nothing changed since", runs.len() - ran) } else { String::new() };
    let mut out = vec![format!("{name}: {ran} run{}{kept} ({ms:.0} ms); as it is it ends {}{}", if ran == 1 { "" } else { "s" }, base.finish, base.not_blended.as_ref().map(|e| format!("; not blended: {e}")).unwrap_or_default())];
    out.extend(runs[1..].iter().map(|r| {
        let what = match r.kind {
            CaseKind::Low | CaseKind::High => format!("{}, {}", r.name, r.kind.word()),
            _ => r.name.clone(),
        };
        match (&r.figures, &r.refused) {
            (Some(f), _) => format!("{what}: {}{}{}", against(f, base), product_against(f, base), cost_against(f, base)),
            (None, e) => format!("{what} not run: {}", e.as_deref().unwrap_or_default()),
        }
    }));
    out
}

fn against(f: &CaseFigures, base: &CaseFigures) -> String {
    if f.undone != base.undone {
        return format!("ends {} with {} tasks not done, against {}", f.finish, f.undone, base.undone);
    }
    match days_later(f, base) {
        Some(d) if d.abs() >= 0.05 => format!("ends {}, {} {}", f.finish, days_said(d.abs()), if d > 0.0 { "later" } else { "sooner" }),
        _ => format!("ends {}, the same day", f.finish),
    }
}

/// How much more a run's coal makes than the scenario's as it is, in its first twelve months.
fn product_against(f: &CaseFigures, base: &CaseFigures) -> String {
    match (early_product(f), early_product(base), &f.not_blended) {
        (Some(a), Some(b), _) if (a - b).abs() >= 0.5 => format!("; {} t {} product in its first {EARLY_MONTHS} months", zd_sched::amount((a - b).abs()), if a > b { "more" } else { "less" }),
        (_, _, Some(e)) => format!("; not blended: {e}"),
        _ => String::new(),
    }
}

/// How much more a run costs than the scenario as it is, in its first twelve months, to the $.
fn cost_against(f: &CaseFigures, base: &CaseFigures) -> String {
    match (early_cost(f), early_cost(base), &f.not_costed) {
        (Some(a), Some(b), _) if (a - b).abs() >= 0.5 => format!("; ${} {} in its first {EARLY_MONTHS} months", zd_sched::amount((a - b).abs()), if a > b { "more" } else { "less" }),
        (_, _, Some(e)) => format!("; not costed: {e}"),
        _ => String::new(),
    }
}

fn early_cost(f: &CaseFigures) -> Option<f64> {
    (!f.costs.is_empty()).then(|| f.costs.iter().flat_map(|s| s.months.iter().take(EARLY_MONTHS)).flatten().sum())
}

fn early_product(f: &CaseFigures) -> Option<f64> {
    f.product.as_ref().map(|p| p.made.iter().flat_map(|s| s.months.iter().take(EARLY_MONTHS)).flatten().sum())
}

/// The days a run ends after another; none where one leaves tasks undone the other does, as it may end sooner for digging less.
fn days_later(f: &CaseFigures, base: &CaseFigures) -> Option<f64> {
    if f.undone != base.undone {
        return None;
    }
    let day = |f: &CaseFigures| f.start.parse::<NaiveDate>().ok();
    let (a, b) = (day(f)?, day(base)?);
    Some((a - b).num_days() as f64 + (f.finish_hour - base.finish_hour) / 24.0)
}

/// Its columns of words. `Changes` is what they did, `Made of` the changes themselves ([`CaseChange::mark`]), to know a run by.
const RUN_WORDS: [&str; 11] = ["Kind", "Name", "Changes", "Refused", "Start", "Finish", "Made of", BLEND_ANSWER, NOT_BLENDED, "Not costed", "Not measured"];
/// What both tables call a measure's column, before its name: its first twelve months by run, and each month's.
const MEASURE: &str = "Measure\\";
/// What the months table calls a cost's column, before its name.
const COST: &str = "Cost\\";
/// And what's standing in ramps at a month's end, before its process.
const IN_RAMPS: &str = "In ramps\\";
const NO_WAY_OUT: &str = "No way out";

/// The runs as a table, a row each.
fn runs_table(runs: &[CaseRun]) -> Table {
    let text = |name: &str, of: &dyn Fn(&CaseRun) -> String| TableColumn::text(name, runs.iter().map(|r| Some(of(r)).filter(|w| !w.is_empty())).collect());
    let number = |name: &str, unit: &str, of: &dyn Fn(&CaseFigures) -> f64| TableColumn::number(name, unit, runs.iter().map(|r| r.figures.as_ref().map(of)).collect());
    let figures = |of: fn(&CaseFigures) -> &str| move |r: &CaseRun| r.figures.as_ref().map(|f| of(f).to_string()).unwrap_or_default();
    let [kind, name, said, refused, start, finish, mark, answer, not_blended, not_costed, not_measured] = RUN_WORDS;
    let mut columns = vec![
        text(kind, &|r| r.kind.word().into()),
        text(name, &|r| r.name.clone()),
        text(said, &|r| r.said.join("\n")),
        text(refused, &|r| r.refused.clone().unwrap_or_default()),
        text(start, &figures(|f| &f.start)),
        text(finish, &figures(|f| &f.finish)),
        number("Finish hour", "h", &|f| f.finish_hour),
        number("Tasks", "", &|f| f.tasks as f64),
        number("Undone", "", &|f| f.undone as f64),
        number(WAITING, "h", &|f| f.waited),
        text(mark, &|r| r.mark.clone()),
    ];
    if runs.iter().filter_map(|r| r.figures.as_ref()).any(|f| f.product.is_some() || f.not_blended.is_some()) {
        let of = |r: &CaseRun, of: fn(&CaseFigures) -> Option<&String>| r.figures.as_ref().and_then(of).cloned().unwrap_or_default();
        columns.push(text(answer, &|r| of(r, |f| f.product.as_ref().map(|p| &p.answer))));
        columns.push(text(not_blended, &|r| of(r, |f| f.not_blended.as_ref())));
        columns.push(TableColumn::number(SHORT, "t", runs.iter().map(|r| r.figures.as_ref()?.product.as_ref().map(|p| p.short)).collect()));
    }
    if runs.iter().filter_map(|r| r.figures.as_ref()).any(|f| f.not_costed.is_some()) {
        columns.push(text(not_costed, &|r| r.figures.as_ref().and_then(|f| f.not_costed.clone()).unwrap_or_default()));
    }
    if runs.iter().filter_map(|r| r.figures.as_ref()).any(|f| f.not_measured.is_some()) {
        columns.push(text(not_measured, &|r| r.figures.as_ref().and_then(|f| f.not_measured.clone()).unwrap_or_default()));
    }
    for (name, unit) in measure_names(runs.iter().filter_map(|r| r.figures.as_ref())) {
        let early = runs.iter().map(|r| r.figures.as_ref()?.measures.iter().find(|m| m.name == name)?.early);
        columns.push(TableColumn::number(&format!("{MEASURE}{name}"), unit, early.collect()));
    }
    if runs.iter().filter_map(|r| r.figures.as_ref()).any(|f| f.ramps.is_some()) {
        columns.push(TableColumn::number(NO_WAY_OUT, "", runs.iter().map(|r| r.figures.as_ref()?.ramps.as_ref().map(|x| x.no_way_out as f64)).collect()));
    }
    Table { columns, inputs: vec![TableIn::ByHand], ..Table::default() }
}

/// The measures any of these runs has, each once with its unit.
fn measure_names<'a>(runs: impl Iterator<Item = &'a CaseFigures>) -> Vec<(&'a str, &'a str)> {
    let mut names: Vec<(&str, &str)> = Vec::new();
    for m in runs.flat_map(|f| &f.measures) {
        if !names.iter().any(|(n, _)| *n == m.name) {
            names.push((&m.name, &m.unit));
        }
    }
    names
}

/// Every run's months as a table. A column a process, a reporting field and a cost any of them has.
fn months_table(runs: &[CaseRun]) -> Table {
    let with: Vec<(&CaseRun, &CaseFigures)> = runs.iter().filter_map(|r| r.figures.as_ref().map(|f| (r, f))).collect();
    let rows: Vec<(&CaseRun, &CaseFigures, usize)> = with.iter().flat_map(|(r, f)| (0..f.months.len()).map(move |k| (*r, *f, k))).collect();
    let text = |name: &str, of: &dyn Fn(&(&CaseRun, &CaseFigures, usize)) -> String| TableColumn::text(name, rows.iter().map(|r| Some(of(r))).collect());
    let mut columns = vec![text("Kind", &|r| r.0.kind.word().into()), text("Name", &|r| r.0.name.clone()), text("Month", &|r| r.1.months[r.2].clone()), text("From", &|r| r.1.from[r.2].clone())];
    type Of = fn(&CaseFigures) -> &[CaseSeries];
    let product: Of = |f| f.product.as_ref().map_or(&[], |p| &p.made);
    let in_ramps: Of = |f| f.ramps.as_ref().map_or(&[], |r| &r.waiting);
    for (prefix, of) in [("Done\\", (|f| &f.done) as Of), ("Field\\", |f| &f.fields), (PRODUCT, product), (COST, |f| &f.costs), (IN_RAMPS, in_ramps)] {
        let mut names: Vec<(&str, &str)> = Vec::new();
        for s in with.iter().flat_map(|(_, f)| of(f)) {
            if !names.iter().any(|(n, _)| *n == s.name) {
                names.push((&s.name, &s.unit));
            }
        }
        for (name, unit) in names {
            let values = rows.iter().map(|(_, f, k)| of(f).iter().find(|s| s.name == name).and_then(|s| s.months[*k])).collect();
            columns.push(TableColumn::number(&format!("{prefix}{name}"), unit, values));
        }
    }
    for (name, unit) in measure_names(with.iter().map(|(_, f)| *f)) {
        let values = rows.iter().map(|(_, f, k)| f.measures.iter().find(|m| m.name == name).and_then(|m| m.months[*k])).collect();
        columns.push(TableColumn::number(&format!("{MEASURE}{name}"), unit, values));
    }
    let worth = |f: &CaseFigures, k: usize| f.product.as_ref().and_then(|p| p.worth.get(k).copied().flatten());
    if with.iter().any(|(_, f)| worth(f, 0).is_some()) {
        columns.push(TableColumn::number(WORTH, "$", rows.iter().map(|(_, f, k)| worth(f, *k)).collect()));
    }
    columns.push(TableColumn::number(WAITING, "h", rows.iter().map(|(_, f, k)| Some(f.waiting[*k])).collect()));
    Table { columns, inputs: vec![TableIn::ByHand], ..Table::default() }
}

/// The runs a scenario's tables hold, and the marks of what they read; none where it has never run them.
fn kept_runs(project: &Project, name: &str) -> Option<(String, Vec<CaseRun>)> {
    let found = result_tables(project.objects(), name);
    let table = |what: &str| found.iter().find(|r| r.what == what).and_then(|r| project.object(r.id)).and_then(|o| if let Body::Table(t) = &o.body { Some((o, &**t)) } else { None });
    let ((o, runs), (_, months)) = (table(CASE_RUNS_TABLE)?, table(CASE_MONTHS_TABLE)?);
    let Some(AttrValue::Text(marks)) = o.attributes.get(CASES_READ_ATTRIBUTE) else { return None };
    let [kinds, names, said, refused, start, finish, mark, answer, not_blended, not_costed, not_measured] = RUN_WORDS.map(|c| words(runs, c));
    let [hour, tasks, undone, waited, short] = ["Finish hour", "Tasks", "Undone", WAITING, SHORT].map(|c| numbers(runs, c));
    let (month_kinds, month_names, labels, from, waiting) = (words(months, "Kind"), words(months, "Name"), words(months, "Month"), words(months, "From"), numbers(months, WAITING));
    let series = |prefix: &str, rows: &[usize]| -> Vec<CaseSeries> {
        let mine = months.columns.iter().filter_map(|c| c.name.strip_prefix(prefix).map(|n| (n, c)));
        mine.filter_map(|(name, c)| {
            let ColumnValues::Number(v) = &c.values else { return None };
            let values: Vec<Option<f64>> = rows.iter().map(|&r| v[r]).collect();
            // A process or a field this run hadn't has nothing in any month of it.
            values.iter().any(Option::is_some).then(|| CaseSeries { name: name.into(), unit: c.unit.clone(), months: values })
        })
        .collect()
    };
    // Every one is kept, a month with no value too: a run whose measure can't be worked out on any still has it.
    let measured = |run: usize, rows: &[usize]| -> Vec<CaseMeasure> {
        let mine = runs.columns.iter().filter_map(|c| if let ColumnValues::Number(v) = &c.values { c.name.strip_prefix(MEASURE).map(|n| (n, c, v)) } else { None });
        mine.map(|(name, c, early)| {
            let months = months.column(&c.name).and_then(|m| if let ColumnValues::Number(v) = &m.values { Some(rows.iter().map(|&r| v[r]).collect()) } else { None });
            CaseMeasure { name: name.into(), unit: c.unit.clone(), months: months.unwrap_or_else(|| vec![None; rows.len()]), early: early[run] }
        })
        .collect()
    };
    let ramps = table(CASE_RAMPS_TABLE);
    let no_way_out = runs.column(NO_WAY_OUT).and_then(|c| if let ColumnValues::Number(v) = &c.values { Some(v) } else { None });
    let worth = months.column(WORTH).and_then(|c| if let ColumnValues::Number(v) = &c.values { Some(v) } else { None });
    let out = (0..runs.rows()).filter_map(|r| {
        let kind = CaseKind::from_word(&kinds[r])?;
        let rows: Vec<usize> = (0..months.rows()).filter(|&m| month_kinds[m] == kinds[r] && month_names[m] == names[r]).collect();
        let figures = refused[r].is_empty().then(|| CaseFigures {
            start: start[r].clone(),
            finish: finish[r].clone(),
            finish_hour: hour[r],
            tasks: tasks[r] as usize,
            undone: undone[r] as usize,
            waited: waited[r],
            months: rows.iter().map(|&m| labels[m].clone()).collect(),
            from: rows.iter().map(|&m| from[m].clone()).collect(),
            done: series("Done\\", &rows),
            fields: series("Field\\", &rows),
            waiting: rows.iter().map(|&m| waiting[m]).collect(),
            product: (!answer[r].is_empty()).then(|| CaseProduct { answer: answer[r].clone(), made: series(PRODUCT, &rows), worth: worth.map(|v| rows.iter().map(|&m| v[m]).collect::<Vec<_>>()).filter(|w| w.iter().any(Option::is_some)).unwrap_or_default(), short: short[r] }),
            not_blended: Some(not_blended[r].clone()).filter(|w| !w.is_empty()),
            costs: series(COST, &rows),
            not_costed: Some(not_costed[r].clone()).filter(|w| !w.is_empty()),
            measures: measured(r, &rows),
            not_measured: Some(not_measured[r].clone()).filter(|w| !w.is_empty()),
            ramps: no_way_out.and_then(|v| v[r]).zip(ramps.as_ref()).map(|(n, (_, t))| RampFigures { waiting: series(IN_RAMPS, &rows), no_way_out: n as usize, ..kept_ramps(t, kind, &names[r]) }),
        });
        Some(CaseRun { kind, name: names[r].clone(), said: said[r].lines().map(String::from).collect(), refused: Some(refused[r].clone()).filter(|w| !w.is_empty()), figures, mark: mark[r].clone() })
    });
    Some((marks.clone(), out.collect()))
}

/// What a run is judged by: the days it ends after the scenario as it is (none where it leaves other tasks undone), the
/// coal, waste and strip ratio of its first twelve months, the hours its units waited for trucks, and, where its coal is
/// blended, the product of those months and what it's worth; and where it has costs, those of the months and what they are a BCM of waste.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CaseMeasures {
    pub later: Option<f64>,
    pub coal: Option<f64>,
    pub waste: Option<f64>,
    pub ratio: Option<f64>,
    pub waited: f64,
    pub product: Option<f64>,
    pub worth: Option<f64>,
    pub cost: Option<f64>,
    pub a_bcm: Option<f64>,
    /// The most coal standing in rolling ramps at a month's end, and the coal left under the last ones, in the whole run; and
    /// the pieces dug with no way out, where it has a ramp.
    pub in_ramps: f64,
    pub left: f64,
    pub no_way_out: Option<f64>,
    /// The scheduled table's own measures (0156) over those months. Where it has any, they're what a planner judges by, and
    /// the built-in strip ratio isn't shown.
    pub own: Vec<OwnMeasure>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OwnMeasure {
    pub name: String,
    pub unit: String,
    pub value: Option<f64>,
}

impl CaseMeasures {
    pub fn own(&self, name: &str) -> Option<f64> {
        self.own.iter().find(|m| m.name == name)?.value
    }
}

/// A run as the Cases page shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseRunView {
    #[serde(flatten)]
    pub run: CaseRun,
    pub measures: Option<CaseMeasures>,
    /// Whether its changes are other than those it was run with, or what they use in place of the scenario's own isn't as it was.
    pub changed: bool,
    /// Which of what they use that is, by name (CL5).
    pub used_changed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseView {
    pub name: String,
    pub changes: Vec<CaseChange>,
    /// What each change does to the setup as it is now, or why it can't be made any more.
    pub said: Vec<ChangeSaid>,
    pub run: Option<CaseRunView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeverView {
    pub name: String,
    pub low_changes: Vec<CaseChange>,
    pub high_changes: Vec<CaseChange>,
    pub low_said: Vec<ChangeSaid>,
    pub high_said: Vec<ChangeSaid>,
    pub low: Option<CaseRunView>,
    pub high: Option<CaseRunView>,
}

/// A scenario's levers and cases as their tables have them, and what each came to when they were last run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScheduleCasesView {
    pub name: String,
    pub base: Option<CaseRunView>,
    pub levers: Vec<LeverView>,
    pub cases: Vec<CaseView>,
    /// What has changed in the scenario since, by name; none where nothing has, or they've never been run.
    pub changed: Option<String>,
    /// How many runs its cases and levers are with the scenario as it is, and how many of them aren't of what's set now.
    pub runs: usize,
    pub to_run: usize,
    /// Which processes the coal and the waste of the measures are.
    pub coal: Vec<String>,
    pub waste: Vec<String>,
    /// The levers with the most say first, for each measure: by the most either end moves it. One of the table's own is
    /// `own:` and its name.
    pub ranked: BTreeMap<String, Vec<String>>,
    /// Whether its cases are blended, so are judged by their product too; and whether that has prices.
    pub blended: bool,
    pub priced: bool,
    /// Whether any run has costs, and whether any has a rolling ramp.
    pub costed: bool,
    pub ramped: bool,
}

impl CaseFigures {
    /// Its processes, each with its unit.
    pub(super) fn processes_done(&self) -> impl Iterator<Item = (&str, &str)> {
        self.done.iter().map(|p| (p.name.as_str(), p.unit.as_str()))
    }
}

/// Which processes dig coal and which dig waste, of those `done` names with their units: as they say they load trucks, else, of
/// those that dig, by their unit. `no` says only that it loads no trucks: a dragline's waste is still waste.
pub(super) fn coal_and_waste<'a>(project: &Project, s: &Schedule, done: impl IntoIterator<Item = (&'a str, &'a str)>) -> (Vec<String>, Vec<String>) {
    let Some(t) = part_table(project, s.processes) else { return Default::default() };
    let worked = crate::setup_numbers::worked(t, "processes", project).ok().flatten();
    let t = worked.as_ref().unwrap_or(t);
    let digs: Vec<zd_sched::Process> = zd_sched::inputs::processes_from_table(t).unwrap_or_default();
    let column = |n: &str| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(n)).map(|c| words(t, &c.name)).unwrap_or_else(|| vec![String::new(); t.rows()]);
    let (names, loads) = (column("process"), column(zd_sched::trucks::LOAD_COLUMN));
    let mut out = (Vec::new(), Vec::new());
    for (name, unit) in done {
        let load = names.iter().position(|n| n.trim().eq_ignore_ascii_case(name)).map_or("", |r| loads[r].trim()).to_lowercase();
        let by_unit = || match unit.trim().to_lowercase().as_str() {
            "t" | "tonnes" => "coal",
            "bcm" | "m3" | "m³" => "waste",
            _ => "",
        };
        let dug = digs.iter().any(|d| d.digs && d.name.eq_ignore_ascii_case(name));
        match if matches!(load.as_str(), "" | "no") && dug { by_unit() } else { load.as_str() } {
            "coal" => out.0.push(name.to_string()),
            "waste" => out.1.push(name.to_string()),
            _ => {}
        }
    }
    out
}

pub(super) fn measures(f: &CaseFigures, base: &CaseFigures, coal: &[String], waste: &[String]) -> CaseMeasures {
    let early = |of: &[String]| (!of.is_empty()).then(|| f.done.iter().filter(|s| of.contains(&s.name)).flat_map(|s| s.months.iter().take(EARLY_MONTHS)).flatten().sum::<f64>());
    let (waste_of, cost) = (waste, early_cost(f));
    let ramps = f.ramps.as_ref();
    let (in_ramps, left) = ramps.map_or((0.0, 0.0), |r| (r.most_waiting(coal), r.left_of(coal)));
    let (coal, waste) = (early(coal), early(waste));
    let worth = f.product.as_ref().filter(|p| !p.worth.is_empty()).map(|p| p.worth.iter().take(EARLY_MONTHS).flatten().sum());
    CaseMeasures { later: days_later(f, base), coal, waste, ratio: coal.zip(waste).filter(|(c, _)| *c > 0.0).map(|(c, w)| w / c), waited: f.waited, product: early_product(f), worth, cost, a_bcm: cost.zip(waste_bcm(f, waste_of)).filter(|(_, w)| *w > 0.0).map(|(c, w)| c / w), in_ramps, left, no_way_out: ramps.map(|r| r.no_way_out as f64), own: f.measures.iter().map(|m| OwnMeasure { name: m.name.clone(), unit: m.unit.clone(), value: m.early }).collect() }
}

/// The waste of a run's first twelve months in BCM, whatever its processes count it in; none where one isn't a volume.
fn waste_bcm(f: &CaseFigures, waste: &[String]) -> Option<f64> {
    f.done.iter().filter(|s| waste.contains(&s.name)).map(|s| {
        let (_, one) = measure(&s.unit).filter(|(per, _)| *per == Per::Bcm)?;
        Some(one * s.months.iter().take(EARLY_MONTHS).flatten().sum::<f64>())
    })
    .sum()
}

/// A scenario's levers and cases with what they came to (0137). Nothing is run: a figure from before a change is given with
/// what changed.
pub fn schedule_cases(held: &SetupCache, project: &Project, id: ObjectId) -> Result<ScheduleCasesView, String> {
    cases_view(held, project, id, true)
}

/// The same without what each change would do to the setup now, which takes the setup to work out.
pub(super) fn cases_as_run(held: &SetupCache, project: &Project, id: ObjectId) -> Result<ScheduleCasesView, String> {
    cases_view(held, project, id, false)
}

fn cases_view(held: &SetupCache, project: &Project, id: ObjectId, saying: bool) -> Result<ScheduleCasesView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let (levers, cases) = rows_of(project, s).map_err(|e| format!("{}: {e}", o.name))?;
    let (marks, runs) = kept_runs(project, &o.name).unwrap_or_default();
    let base = runs.iter().find(|r| r.kind == CaseKind::Base).and_then(|r| r.figures.clone());
    let (coal, waste) = base.as_ref().map(|b| coal_and_waste(project, s, b.processes_done())).unwrap_or_default();
    let rest = held.rest(project);
    let used = Used::new(project, &rest, id, s, &read_marks(project, &rest, id, s));
    let of = |kind: CaseKind, name: &str, changes: &[CaseChange]| {
        let run = runs.iter().find(|r| r.kind == kind && (kind == CaseKind::Base || r.name == name))?;
        let measures = run.figures.as_ref().zip(base.as_ref()).map(|(f, b)| measures(f, b, &coal, &waste));
        Some(CaseRunView { run: run.clone(), measures, changed: run.mark != used.mark(changes), used_changed: used.changed(&run.mark, changes) })
    };
    let changed = (!runs.is_empty()).then(|| changed_from(held, project, o, s, &marks)).flatten();
    // What a change does is said only where there's a setup to make it in.
    let saying = saying.then(|| Saying::new(held, project, &o.name, s).ok()).flatten();
    let say = |changes: &[CaseChange]| saying.as_ref().map(|s| s.of(changes)).unwrap_or_default();
    let levers: Vec<LeverView> = levers.into_iter().map(|l| LeverView { low_said: say(&l.low), high_said: say(&l.high), low: of(CaseKind::Low, &l.name, &l.low).filter(|_| !l.low.is_empty()), high: of(CaseKind::High, &l.name, &l.high).filter(|_| !l.high.is_empty()), name: l.name, low_changes: l.low, high_changes: l.high }).collect();
    let as_is = of(CaseKind::Base, "", &[]);
    let cases: Vec<CaseView> = cases.into_iter().map(|c| CaseView { said: say(&c.changes), run: of(CaseKind::Case, &c.name, &c.changes), name: c.name, changes: c.changes }).collect();
    let ends = levers.iter().flat_map(|l| [(&l.low, l.low_changes.is_empty()), (&l.high, l.high_changes.is_empty())]).filter(|(_, none)| !none).map(|(r, _)| r);
    let each: Vec<bool> = cases.iter().map(|c| &c.run).chain(ends).map(|r| r.as_ref().is_none_or(|r| r.changed)).collect();
    let kept = runs;
    let runs = if each.is_empty() { 0 } else { each.len() + 1 };
    let to_run = if as_is.is_none() || changed.is_some() { runs } else { each.iter().filter(|x| **x).count() };
    let ranked = as_is.as_ref().and_then(|b| b.measures.as_ref()).map(|b| ranked(&levers, b)).unwrap_or_default();
    Ok(ScheduleCasesView {
        name: o.name.clone(),
        base: as_is,
        blended: is_blended(project, s),
        priced: s.prices.and_then(|id| project.object(id)).is_some_and(|o| matches!(&o.body, Body::Table(t) if t.rows() > 0)),
        costed: costed(&kept),
        ramped: kept.iter().filter_map(|r| r.figures.as_ref()).any(|f| f.ramps.is_some()),
        cases,
        levers,
        changed,
        runs,
        to_run,
        coal,
        waste,
        ranked,
    })
}

fn costed(runs: &[CaseRun]) -> bool {
    runs.iter().filter_map(|r| r.figures.as_ref()).any(|f| !f.costs.is_empty())
}

/// The levers for each measure, the one that moves it most first; one that moves it not at all, or wasn't run, left out.
/// A blend is solved to its own rounding, so under a millionth of what's made, of what it's worth or of what it costs, is not at all.
fn ranked(levers: &[LeverView], base: &CaseMeasures) -> BTreeMap<String, Vec<String>> {
    type Of<'a> = &'a dyn Fn(&CaseMeasures) -> Option<f64>;
    let measures: [(&str, Of); 12] = [("later", &|m| m.later), ("coal", &|m| m.coal), ("waste", &|m| m.waste), ("ratio", &|m| m.ratio), ("waited", &|m| Some(m.waited)), ("product", &|m| m.product), ("worth", &|m| m.worth), ("cost", &|m| m.cost), ("a_bcm", &|m| m.a_bcm), ("in_ramps", &|m| Some(m.in_ramps)), ("left", &|m| Some(m.left)), ("no_way_out", &|m| m.no_way_out)];
    let by = |name: &str, of: Of| {
        let least = if ["product", "worth", "cost", "a_bcm"].contains(&name) { of(base).map_or(0.0, |b| b.abs() * 1e-6) } else { 0.0 };
        let moves = |l: &LeverView| [&l.low, &l.high].into_iter().flatten().filter_map(|r| of(r.measures.as_ref()?).zip(of(base))).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        let mut most: Vec<(f64, &str)> = levers.iter().map(|l| (moves(l), l.name.as_str())).filter(|(m, _)| *m > 1e-9_f64.max(least)).collect();
        most.sort_by(|a, b| b.0.total_cmp(&a.0));
        most.into_iter().map(|(_, n)| n.to_string()).collect()
    };
    let own = base.own.iter().map(|m| (format!("own:{}", m.name), by("own", &|x: &CaseMeasures| x.own(&m.name))));
    measures.into_iter().map(|(name, of)| (name.to_string(), by(name, of))).chain(own).collect()
}

/// What the runs read that isn't as it was, by name.
fn changed_from(held: &SetupCache, project: &Project, o: &Object, s: &Schedule, marks: &str) -> Option<String> {
    let now = read_marks(project, &held.rest(project), o.id, s);
    if now == marks {
        return None;
    }
    let split = |m: &str| m.lines().filter_map(|l| l.split_once('\t').map(|(a, b)| (a.to_string(), b.to_string()))).collect::<Vec<_>>();
    let (then, now) = (split(marks), split(&now));
    let other = now.iter().find(|l| !then.contains(l)).or_else(|| then.iter().find(|l| !now.contains(l)));
    let name = other.and_then(|(id, _)| ObjectId::parse(id)).and_then(|id| project.object(id).map(|o| o.name.clone()).or_else(|| project.last_name(id).map(String::from)));
    Some(name.unwrap_or_else(|| format!("{}'s setup", o.name)))
}
