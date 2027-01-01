//! A scenario's report worked out once (decision 0138): the same rows, periods and totals whether they're read on the page, in
//! the workbook, on the Report sheet or in Python. Nothing is written and nothing is run.
//!
//! A row says how it's made: added, the sum of rows, one row over another, or weighted by a row. Those are worked out here from
//! the rows they name, in each period and over the whole run, so a formula in a workbook gives the figure beside it.

use std::collections::HashMap;

use chrono::NaiveDate;
use serde::Serialize;
use zd_core::{Body, Object, ObjectId, Project, Rgb, Schedule};
use zd_sched::costs::CostPart;
use zd_sched::fields::Carry;
use zd_sched::periods::PeriodEdges;
use zd_sched::{ReportBy, Timeline, YearStart, report_edges};

use super::schedule_blend::{same, schedule_blend_state};
use super::schedule_blend_view::schedule_blend_view;
use super::schedule_cases::coal_and_waste;
use super::schedule_costs::{CostCut, Costing};
use super::schedule_held::SetupCache;
use super::schedule_named::part_words;
use super::schedule_path_tasks::{RunChange, changes_since};
use super::schedule_case_ramps::{RampFigures, ramp_figures};
use super::schedule_ramps::{RunTasks, dug_in_run};
use super::schedule_report_cases::{ReportCases, cases_of};
use super::schedule_report_gantt::{PictureAt, ReportGantt, gantt_of, pictures_of};
use super::schedule_report_rows::{ReportRows, ReportSection, reports_from_table};
use super::schedule_results::{RunCut, RunRead, output_of, reporting_rows, run_read};
use super::schedule_setup::{checked_as_is, checked_plan, part_of};
use crate::table_measures::{MeasureDug, has_measures, on_a_run};
use super::solid_colours::{NamesAsked, Settled, name_colours};

/// The most pits a report has rows for: a table whose top level has more names than this isn't laid out by pit.
const MOST_PITS: usize = 30;

/// How near two figures that should be one are, as a share of the larger, and in the figure's own unit below that.
const SAME_SHARE: f64 = 1e-9;
const SAME_AMOUNT: f64 = 1e-3;

/// How a row's figures are made, in each period and in its total.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum RowMade {
    /// Its own in each period; its total is they added.
    Adds,
    /// These rows added.
    Sum { of: Vec<String> },
    /// `times` one row over another; none where there's nothing to divide by.
    Over { of: String, per: String, times: f64 },
    /// Its own in each period; its total is weighted by a row.
    Weighted { by: String },
    /// Its own in each period, with no total that means anything.
    Alone,
    /// One of the scheduled table's measures (0156): its formula on each period's totals, and on the whole run's.
    Measured,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportRow {
    /// What another row names it by.
    pub id: String,
    /// The heading it's under.
    pub group: String,
    pub name: String,
    pub unit: String,
    #[serde(flatten)]
    pub made: RowMade,
    /// A figure a period; none where there's none to give.
    pub values: Vec<Option<f64>>,
    pub total: Option<f64>,
    /// Whether it's there only for another to be worked out from, as a quality's weight is.
    pub behind: bool,
}

/// Periods with the rows of one sheet of the report.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ReportSheet {
    pub labels: Vec<String>,
    /// Each period's first and last day.
    pub from: Vec<String>,
    pub to: Vec<String>,
    /// The year each is in; none for one that runs across two.
    pub years: Vec<Option<String>>,
    pub rows: Vec<ReportRow>,
}

/// A section with nothing behind it, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeftOut {
    pub section: ReportSection,
    /// As the page heads it: `By strip` where the table's top level is a strip.
    pub words: String,
    pub why: String,
}

/// A figure the top of a report says, and the row of its physicals it's the total of.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Headline {
    pub what: String,
    pub row: String,
}

/// Two figures that should agree.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportCheck {
    pub said: String,
    pub unit: String,
    pub got: f64,
    pub want: f64,
    /// Whether `want` is the most it may be, not what it must be.
    pub at_most: bool,
    /// How far apart they may be.
    pub within: f64,
    pub ok: bool,
    /// The rows each figure is the totals of, for a workbook to add up again; none for one that's only the run's own.
    pub got_of: Option<RowsOf>,
    pub want_of: Option<RowsOf>,
}

/// Rows of one sheet of a report whose totals make a figure: some added, some taken off.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RowsOf {
    pub sheet: SheetOf,
    pub add: Vec<String>,
    pub less: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetOf {
    Physicals,
    Pits,
    Equipment,
    Costs,
}

/// Something the run was made from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportRead {
    /// Its part of the setup, in the app's words.
    pub part: &'static str,
    pub id: ObjectId,
    pub name: String,
}

/// The colours a report's processes and its Gantt's places have on their fields' legends (decision 0140).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ReportColours {
    pub processes: Vec<(String, Rgb)>,
    /// By the first of the Gantt's levels, in the order they're first dug.
    pub places: Vec<(String, Rgb)>,
    #[serde(skip)]
    pub settled: Settled,
}

impl ReportColours {
    fn of(project: &Project, run: &RunRead<'_>, gantt: Option<&ReportGantt>) -> ReportColours {
        let processes: Vec<String> = run.processes.iter().map(|p| p.name.clone()).collect();
        let places = gantt.map(ReportGantt::places).unwrap_or_default();
        let mut asked = vec![NamesAsked { field: "Process".into(), words: processes.clone() }];
        asked.extend(gantt.and_then(|g| g.levels.first()).map(|level| NamesAsked { field: level.clone(), words: places.clone() }));
        let (each, settled) = name_colours(&project.display().colours, &asked);
        let mut each = each.into_iter();
        let mut with = |names: Vec<String>| names.into_iter().zip(each.next().unwrap_or_default()).collect();
        ReportColours { processes: with(processes), places: with(places), settled }
    }

    /// A process's, as `#rrggbb`.
    pub(crate) fn process(&self, name: &str) -> Option<String> {
        self.processes.iter().find(|(n, _)| n == name).map(|(_, c)| hex(*c))
    }
}

/// `#rrggbb`.
pub(crate) fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// A scenario's report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScheduleReportView {
    pub scenario: String,
    pub report: String,
    /// Its sections in order, those left out not among them.
    pub sections: Vec<ReportSection>,
    pub left_out: Vec<LeftOut>,
    /// `months then quarters`, and `July`.
    pub by: &'static str,
    pub year_starts: &'static str,
    /// The run's first day, and when its last task finished.
    pub start: String,
    pub end: String,
    pub tasks: usize,
    /// What the run's dates hang on that has changed since it was made: empty while it's as its setup is.
    pub changed: Vec<RunChange>,
    /// What a reader should know of the figures: a blend that's out of date, a field that can't be read.
    pub said: Vec<String>,
    /// Waste, coal, the table's measures (the strip ratio where it has none), product and yield, those it has.
    pub headline: Vec<Headline>,
    pub physicals: ReportSheet,
    /// The same by month, for charts, which need periods of one length, and by year.
    pub by_month: ReportSheet,
    pub by_year: ReportSheet,
    /// By the table's level called Pit, else by its top level, which `pits_by` names in lower case.
    pub pits: ReportSheet,
    pub pits_by: String,
    pub equipment: ReportSheet,
    pub trucks: ReportSheet,
    /// Its rolling ramps strip by strip (0142); what's standing in them is at each month's end. None where the report hasn't them.
    pub ramps: Option<RampFigures>,
    /// The colours its charts and its Gantt have: the solids', from their legends.
    pub colours: ReportColours,
    /// What it cost by its Costs table (0139), and that over its waste and its coal; no rows where no cost has a rate.
    pub costs: ReportSheet,
    /// Each unit's strips, the days its pictures are of, and its cases: those the report has.
    pub gantt: Option<ReportGantt>,
    pub pictures: Vec<PictureAt>,
    pub cases: Option<ReportCases>,
    pub checks: Vec<ReportCheck>,
    pub read: Vec<ReportRead>,
}

/// Which report, and any of what it's by put aside for another: a report seen by quarters before it's saved so.
#[derive(Debug, Clone, Default)]
pub struct ReportAsk {
    /// By its name, any case; empty is the first, or a new report's where the scenario has none.
    pub name: String,
    pub by: Option<String>,
    pub year_starts: Option<String>,
    /// The pit as the app drew it at the report's days; a report made without the app has none.
    pub pictures: PicturesTaken,
}

/// Pictures of the pit, taken by the app at the days a report asks for.
#[derive(Debug, Clone, Default)]
pub struct PicturesTaken {
    pub each: Vec<PictureTaken>,
    /// What its colours are.
    pub key: Vec<PictureLook>,
    /// Why there are none, where the app could take none.
    pub none: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PictureTaken {
    /// The run's clock hour it's of.
    pub hour: f64,
    /// A JPEG or a PNG.
    pub file: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct PictureLook {
    pub words: String,
    /// `#rrggbb`.
    pub colour: String,
    /// The legend it's a row of; empty for one on its own.
    pub of: String,
}

impl PicturesTaken {
    /// The picture of each of a report's days. Why there's none to show, where one of them has none that can be read.
    pub(crate) fn of(&self, days: &[PictureAt]) -> Result<Vec<&[u8]>, String> {
        if let Some(why) = &self.none {
            return Err(why.clone());
        }
        if self.each.is_empty() {
            return Err("only the app can take them, from its Report sheet".into());
        }
        let one = |d: &PictureAt| {
            let p = self.each.iter().find(|p| (p.hour - d.hour).abs() < 1e-6).ok_or("the run isn't the one they were taken of")?;
            picture_kind(&p.file).map(|_| p.file.as_slice()).ok_or("one of them isn't a picture that can be read")
        };
        days.iter().map(one).collect::<Result<_, &str>>().map_err(String::from)
    }
}

/// What a picture's file is, by how it starts.
pub(crate) fn picture_kind(file: &[u8]) -> Option<&'static str> {
    if file.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpeg")
    } else if file.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else {
        None
    }
}

/// Whether a scenario's run is as its setup is now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunState {
    pub ran: bool,
    pub changed: Vec<RunChange>,
}

fn schedule_of(project: &Project, id: ObjectId) -> Result<(&Object, &Schedule), String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    match &o.body {
        Body::Schedule(s) => Ok((o, s)),
        _ => Err(format!("{} isn't a schedule", o.name)),
    }
}

/// What a scenario's run hangs on that has changed since it was made, each named.
pub fn schedule_run_state(held: &SetupCache, project: &Project, id: ObjectId) -> Result<RunState, String> {
    let (o, s) = schedule_of(project, id)?;
    let Some((output, _)) = output_of(project, &o.name) else { return Ok(RunState { ran: false, changed: Vec::new() }) };
    let table = s.table.and_then(|t| project.object(t)).map(|t| &**t);
    // A setup with a part gone, or one that doesn't check, has no paths to set beside the run's.
    let checked = checked_as_is(held, project, id, None).ok().map(|(.., checked)| checked);
    let ready = checked.as_ref().and_then(|c| c.check.prepared.as_ref());
    let units: Vec<String> = ready.map(|r| r.fleet.units.iter().map(|u| u.name.clone()).collect()).unwrap_or_default();
    Ok(RunState { ran: true, changed: changes_since(project, o, output, table, ready.map(|r| (&r.reach, units.as_slice(), None))) })
}

/// A scenario's reports, by name, in its table's order; none where it has no table of them.
pub fn schedule_reports(project: &Project, id: ObjectId) -> Result<Vec<ReportRows>, String> {
    let (_, s) = schedule_of(project, id)?;
    match s.reports.and_then(|t| project.object(t)).map(|o| &o.body) {
        Some(Body::Table(t)) => reports_from_table(t),
        _ => Ok(Vec::new()),
    }
}

/// The report asked for, with what it's by.
fn asked(project: &Project, id: ObjectId, scenario: &str, ask: &ReportAsk) -> Result<ReportRows, String> {
    let mut reports = schedule_reports(project, id)?;
    if reports.is_empty() {
        reports.push(ReportRows::first());
    }
    let name = ask.name.trim();
    let at = if name.is_empty() { Some(0) } else { reports.iter().position(|r| r.name.eq_ignore_ascii_case(name)) };
    let names = || reports.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(", ");
    let mut report = reports[at.ok_or_else(|| format!("{scenario} has no report {name}: it has {}", names()))?].clone();
    if let Some(w) = &ask.by {
        report.by = ReportBy::read(w).ok_or_else(|| format!("a report isn't by {w:?}: {}", ReportBy::ALL.map(ReportBy::words).join(", ")))?;
    }
    if let Some(w) = &ask.year_starts {
        report.year = YearStart::read(w).ok_or_else(|| format!("a year starts in January or July, not {w:?}"))?;
    }
    Ok(report)
}

/// The days a report wants pictures of the pit at, for the app to take them; none where it has no pictures in it.
pub fn schedule_report_days(held: &SetupCache, project: &Project, id: ObjectId, ask: &ReportAsk) -> Result<Vec<PictureAt>, String> {
    let (o, _) = schedule_of(project, id)?;
    let report = asked(project, id, &o.name, ask)?;
    if !report.sections.contains(&ReportSection::Pictures) {
        return Ok(Vec::new());
    }
    let Some(run) = run_read(Some(held), project, id)? else { return Ok(Vec::new()) };
    Ok(run.first.map(|start| pictures_of(&run, &Timeline { start }, report.year)).unwrap_or_default())
}

/// A scenario's report worked out from its last run and its last blend. Refused where it hasn't been run.
pub fn schedule_report(held: &SetupCache, project: &Project, id: ObjectId, ask: &ReportAsk) -> Result<ScheduleReportView, String> {
    let (o, s) = schedule_of(project, id)?;
    let report = asked(project, id, &o.name, ask)?;
    let not_run = || format!("{} hasn't been run, so there's nothing to report: run it first", o.name);
    let run = run_read(Some(held), project, id)?.ok_or_else(not_run)?;
    let line = Timeline { start: run.first.ok_or_else(not_run)? };

    let mut said = run.reported.said.clone();
    let product = product_of(project, id, s, &line, &mut said)?;
    // A plant may run on past the pit.
    let end = product.as_ref().map_or(run.end_hour, |p| p.until().max(run.end_hour));
    let (reporting, reporting_said) = reporting_rows(project, id);
    let kinds = Kinds::of(project, s, &run, &mut said);
    let sheets = Sheets { run: &run, kinds: &kinds, product: product.as_ref(), line, year: report.year, measured: has_measures(project, id) };
    let by = |by: ReportBy| report_edges(by, report.year, &reporting, &line, end);
    if let Some(grain) = report.by.short() {
        said.extend(reporting_said.map(|e| format!("{e}; the usual reporting periods are used")));
        if !reporting.iter().any(|r| r.grain == grain) {
            said.push(format!("{} isn't reported by {}, so the usual are used: tick it in its reporting periods", o.name, grain.word()));
        }
    }

    let edges = by(report.by);
    let cut = run.cut_into(&edges.edges);
    let pits_by = pits_by(&run.levels);
    let places = Places::of(&run, &kinds);
    // Its table's measures, on what was dug in each period, then at each pit.
    let named = places.as_ref().map_or(&[][..], |p| &p.names);
    let level = run.levels.get(pit_level(&run.levels)).map_or("", String::as_str);
    let measures = on_a_run(project, id, &edges, |dug| (dug.each(), dug.at_each(level, named), dug.said.clone()))?;
    let (measures, pit_measures, measures_said) = measures.unwrap_or_default();
    said.extend(measures_said);
    let physicals = sheets.physicals(&edges, &cut, &measures);
    let of = |by: ReportBy, p: PeriodEdges| -> Result<ReportSheet, String> {
        if by == report.by {
            return Ok(physicals.clone());
        }
        Ok(sheets.physicals(&p, &run.cut_into(&p.edges), &on_a_run(project, id, &p, |dug| dug.each())?.unwrap_or_default()))
    };
    let (by_month, by_year) = (of(ReportBy::Months, by(ReportBy::Months))?, of(ReportBy::Years, by(ReportBy::Years))?);
    let split = sheets.split(&edges, places.as_ref().ok());
    let pits = places.as_ref().map(|p| sheets.pits(&edges, p, &split.pits, &pit_measures)).unwrap_or_default();
    let equipment = sheets.equipment(&edges, &cut, &split.units);
    let trucks = sheets.trucks(&edges, &cut);
    let costing = Costing::of(project, s, &run);
    let priced = costing.as_ref().ok().and_then(Option::as_ref).filter(|c| c.priced());
    let costs = priced.map(|c| sheets.costs(&edges, c, c.cut(&run, &edges.edges))).unwrap_or_default();
    if let Some(c) = priced.filter(|_| report.sections.contains(&ReportSection::Costs)) {
        said.extend(c.said());
    }

    let asks = |section: ReportSection| report.sections.contains(&section);
    let ramps = asks(ReportSection::Ramps).then(|| ramps_of(held, project, id, &run, &by(ReportBy::Months)));
    let gantt = asks(ReportSection::Gantt).then(|| gantt_of(&run, &line));
    let cases = asks(ReportSection::Cases).then(|| cases_of(held, project, id));
    let pictures = if asks(ReportSection::Pictures) { pictures_of(&run, &line, report.year) } else { Vec::new() };
    let why_not = |section: ReportSection| -> Option<String> {
        match section {
            ReportSection::ByPit => places.as_ref().err().cloned(),
            ReportSection::Trucks => trucks.rows.is_empty().then(|| "the run had no trucks".to_string()),
            ReportSection::Ramps => ramps.as_ref().and_then(|r| r.as_ref().err().cloned()),
            ReportSection::Costs => match &costing {
                Err(e) => Some(e.clone()),
                Ok(None) => Some("the scenario has none".into()),
                Ok(Some(_)) => costs.rows.is_empty().then(|| "none of them has a rate yet".to_string()),
            },
            ReportSection::Gantt => gantt.as_ref().and_then(|g| g.as_ref().err().cloned()),
            ReportSection::Pictures => ask.pictures.of(&pictures).err(),
            ReportSection::Cases => cases.as_ref().and_then(|c| c.as_ref().err().cloned()),
            _ => None,
        }
    };
    let left_out: Vec<LeftOut> = report.sections.iter().filter_map(|&section| why_not(section).map(|why| LeftOut { section, words: section.heading(&pits_by), why })).collect();
    let mut checks = sheets.checks(&physicals, &pits, &pits_by, &equipment);
    checks.extend(priced.and_then(|c| costs_check(&costs, c.total())));
    let named = |id: &str| Some(id.to_string());
    let mut headline = vec![(WASTE.to_string(), sheets.total_of(WASTE)), (COAL.to_string(), sheets.total_of(COAL)), ("Strip ratio".to_string(), named("strip ratio"))];
    headline.extend(measures.iter().map(|m| (m.name.clone(), Some(measure_id(&m.name)))));
    headline.extend([(PRODUCT.to_string(), named("products")), ("Yield".to_string(), named("yield"))]);
    let headline = headline.into_iter().filter_map(|(what, row)| Some(Headline { what, row: row.filter(|id| physicals.rows.iter().any(|r| r.id == *id))? })).collect();
    let read = s.parts().into_iter().filter(|(part, _)| !zd_core::CASE_PARTS.contains(part) && !zd_core::REPORT_PARTS.contains(part));
    let read = read.filter_map(|(part, _)| part_of(s, part).and_then(|id| project.object(id)).map(|t| ReportRead { part: part_words(part), id: t.id, name: t.name.clone() })).collect();
    let gantt = gantt.and_then(Result::ok);
    Ok(ScheduleReportView {
        colours: ReportColours::of(project, &run, gantt.as_ref()),
        scenario: o.name.clone(),
        report: report.name,
        sections: report.sections.into_iter().filter(|s| !left_out.iter().any(|l| l.section == *s)).collect(),
        left_out,
        by: report.by.words(),
        year_starts: report.year.words(),
        start: line.start.to_string(),
        end: run.end.clone(),
        // A waste task is a row for every dump block it went to (0139).
        tasks: run.tasks.count(0..run.tasks.start.len()),
        changed: schedule_run_state(held, project, id)?.changed,
        said,
        headline,
        physicals,
        by_month,
        by_year,
        pits,
        pits_by,
        equipment,
        trucks,
        ramps: ramps.and_then(Result::ok),
        costs,
        gantt,
        pictures,
        cases: cases.and_then(Result::ok),
        checks,
        read,
    })
}

/// What a run's rolling ramps came to, by the dates it was dug on. The ramps are the setup's as it is now: the report says where
/// that has changed since the run.
fn ramps_of(held: &SetupCache, project: &Project, id: ObjectId, run: &RunRead<'_>, months: &PeriodEdges) -> Result<RampFigures, String> {
    let (_, _, plan) = checked_plan(held, project, id)?;
    let dug = dug_in_run(&plan, RunTasks { levels: &run.levels, leaves: &run.leaves, processes: &run.processes, tasks: &run.tasks });
    ramp_figures(&plan, &dug, &months.ends).ok_or_else(|| "the scenario has none".into())
}

/// A run's tasks as a workbook lists them: each a row, what it's of an index into its names.
pub(crate) struct ReportTasks {
    pub levels: Vec<String>,
    pub units: Vec<String>,
    pub processes: Vec<TaskProcess>,
    pub leaves: Vec<Vec<String>>,
    /// The run's first day, as Excel counts days.
    pub first_day: f64,
    pub unit: Vec<u32>,
    pub process: Vec<u32>,
    pub leaf: Vec<u32>,
    /// Clock hours from the first day.
    pub start: Vec<f64>,
    pub finish: Vec<f64>,
    pub hours: Vec<f64>,
    pub done: Vec<f64>,
    pub fields: Vec<TaskField>,
}

pub(crate) struct TaskProcess {
    pub name: String,
    pub unit: String,
    /// What it dug of the whole run.
    pub done: f64,
}

/// A reporting field, each task's own value; none on a task that doesn't carry it.
pub(crate) struct TaskField {
    pub name: String,
    pub unit: String,
    pub each: Vec<Option<f64>>,
}

/// The tasks of a scenario's last run. Refused where it hasn't been run.
pub(crate) fn schedule_report_tasks(held: &SetupCache, project: &Project, id: ObjectId) -> Result<ReportTasks, String> {
    let (o, _) = schedule_of(project, id)?;
    let not_run = || format!("{} hasn't been run, so there's nothing to report: run it first", o.name);
    let run = run_read(Some(held), project, id)?.ok_or_else(not_run)?;
    let first = run.first.ok_or_else(not_run)?;
    let t = run.tasks;
    Ok(ReportTasks {
        levels: run.levels,
        units: run.units,
        processes: run.processes.into_iter().map(|p| TaskProcess { name: p.name, unit: p.unit, done: p.done }).collect(),
        leaves: run.leaves,
        first_day: crate::schedule_report_xlsx::serial(first),
        unit: t.unit,
        process: t.process,
        leaf: t.leaf,
        start: t.start,
        finish: t.finish,
        hours: run.hours,
        done: t.done,
        fields: run.reported.views.into_iter().zip(run.reported.carried).map(|(v, c)| TaskField { name: v.name, unit: v.unit, each: c.each }).collect(),
    })
}

/// When the run a scenario's output is of was made, from the project's log; none where the log doesn't say.
pub fn schedule_ran_at(project: &Project, log: &[crate::LogEntry], id: ObjectId) -> Option<u64> {
    let (output, _) = output_of(project, &project.object(id)?.name)?;
    log.iter().rev().find_map(|e| match e {
        crate::LogEntry::Run(r) if r.refused.is_none() && r.outputs.iter().any(|o| o.id == output.id) => Some(r.started_unix_ms),
        _ => None,
    })
}

/// What a run's processes are to a report: waste, coal or neither.
struct Kinds {
    /// Indices into the run's processes, and whether each kind's are all of one unit, so can be added.
    waste: Vec<usize>,
    coal: Vec<usize>,
    waste_adds: bool,
    coal_adds: bool,
    /// For each reporting field whose weight is what its process dug, that process.
    weighed_by_dug: Vec<Option<usize>>,
    /// For each reporting field, whether a task may have some of what it's a ratio of and none of what it's per, so that its total
    /// can't be weighted from its values.
    over: Vec<bool>,
}

pub(crate) const WASTE: &str = "Waste";
pub(crate) const COAL: &str = "Coal";
const OTHER: &str = "Other work";
/// The heading the scheduled table's own measures are under.
pub(crate) const MEASURES: &str = "Measures";
pub(crate) const PRODUCT: &str = "Product";
pub(crate) const WAITED: &str = "Waited for trucks";
const COSTS: &str = "Cost";
const COST_OVER: &str = "Unit costs";
/// The row every cost adds up to.
pub(crate) const COST_TOTAL: &str = "cost total";

impl Kinds {
    fn of(project: &Project, s: &Schedule, run: &RunRead<'_>, said: &mut Vec<String>) -> Kinds {
        let (coal, waste) = coal_and_waste(project, s, run.processes.iter().map(|p| (p.name.as_str(), p.unit.as_str())));
        let at = |names: &[String]| -> Vec<usize> { (0..run.processes.len()).filter(|&p| names.contains(&run.processes[p].name)).collect() };
        let (waste, coal) = (at(&waste), at(&coal));
        let adds = |of: &[usize]| of.windows(2).all(|w| same(run.processes[w[0]].unit.trim(), run.processes[w[1]].unit.trim()));
        let (waste_adds, coal_adds) = (adds(&waste), adds(&coal));
        for (what, ok) in [("waste", waste_adds), ("coal", coal_adds)] {
            if !ok {
                said.push(format!("its {what} processes are in different units, so there's no total of them and no strip ratio"));
            }
        }
        let dug_by = |f: usize| {
            let (view, carried) = (&run.reported.views[f], &run.reported.carried[f]);
            let p = run.processes.iter().position(|p| p.name.eq_ignore_ascii_case(&view.process)).filter(|_| carried.how == Carry::Divided)?;
            let same_as_dug = carried.parts[1].iter().zip(&run.tasks.done).zip(&run.tasks.process).all(|((w, done), q)| if *q as usize == p { (w - done).abs() <= SAME_SHARE * done.abs() } else { *w == 0.0 });
            same_as_dug.then_some(p)
        };
        let weighed_by_dug = (0..run.reported.views.len()).map(dug_by).collect();
        let over = run.reported.carried.iter().map(|c| c.how == Carry::Divided && c.parts[0].iter().zip(&c.parts[1]).any(|(a, b)| *b == 0.0 && *a != 0.0)).collect();
        Kinds { waste, coal, waste_adds, coal_adds, weighed_by_dug, over }
    }

    fn group(&self, p: usize) -> &'static str {
        if self.waste.contains(&p) { WASTE } else if self.coal.contains(&p) { COAL } else { OTHER }
    }
}

/// Which of a table's levels a report is by pit at: the one called Pit, else the top one.
fn pit_level(levels: &[String]) -> usize {
    levels.iter().position(|l| l.trim().eq_ignore_ascii_case("pit")).unwrap_or(0)
}

/// That level's name in lower case, and `pit` for a table with none.
pub(crate) fn pits_by(levels: &[String]) -> String {
    levels.get(pit_level(levels)).map_or_else(|| "pit".into(), |l| l.trim().to_lowercase())
}

/// The levels of the table a scenario schedules, top down; none where it can't be read.
pub(crate) fn scheduled_levels(project: &Project, id: ObjectId) -> Vec<String> {
    let table = schedule_of(project, id).ok().and_then(|(_, s)| s.table).and_then(|t| project.object(t));
    table.and_then(|o| if let Body::Table(t) = &o.body { Some(zd_core::leaves::levels(t)) } else { None }).unwrap_or_default()
}

/// The pits of a run: the level they're named at, and each leaf's.
struct Places {
    names: Vec<String>,
    of_leaf: Vec<usize>,
}

impl Places {
    /// By the level called a pit, else the table's top level. Why not, where that doesn't lay a report out.
    fn of(run: &RunRead<'_>, kinds: &Kinds) -> Result<Places, String> {
        let level = pit_level(&run.levels);
        let called = run.levels.get(level).ok_or("its table has no levels")?;
        let mut names: Vec<String> = Vec::new();
        let mut at: HashMap<&str, usize> = HashMap::new();
        let of_leaf = run.leaves.iter().map(|words| {
            *at.entry(words[level].as_str()).or_insert_with(|| {
                names.push(words[level].clone());
                names.len() - 1
            })
        });
        let of_leaf = of_leaf.collect();
        match names.len() {
            _ if kinds.waste.is_empty() && kinds.coal.is_empty() => Err("no process of it digs waste or coal".into()),
            0 | 1 => Err(format!("all of it is in one {}", called.to_lowercase())),
            n if n > MOST_PITS => Err(format!("it has no level called Pit, and its top level, {called}, has {n} names")),
            _ => Ok(Places { names, of_leaf }),
        }
    }
}

/// What was made of the run's coal in each period it was blended by.
struct Product {
    names: Vec<String>,
    periods: Vec<Blended>,
}

struct Blended {
    from: f64,
    to: f64,
    made: Vec<f64>,
    /// Tonnes the plant took, those it rejected and the water it added.
    fed: f64,
    rejects: f64,
    water: f64,
}

impl Product {
    /// When the last of it is made.
    fn until(&self) -> f64 {
        self.periods.iter().filter(|p| p.fed > 0.0).map(|p| p.to).fold(0.0, f64::max)
    }

    /// An amount put on other periods, a blend's own spread evenly over it, as its coal is washed.
    fn over(&self, p: &PeriodEdges, of: impl Fn(&Blended) -> f64) -> Vec<Option<f64>> {
        let share = |b: &Blended, k: usize| (p.ends[k].min(b.to) - p.edges[k].max(b.from)).max(0.0) / (b.to - b.from);
        (0..p.edges.len()).map(|k| Some(self.periods.iter().map(|b| of(b) * share(b, k)).sum())).collect()
    }
}

/// A scenario's last blend, by the answer its Blend page counts: what the plant can run, the best at its table's own densities,
/// or the most the coal allows. None where it isn't blended.
fn product_of(project: &Project, id: ObjectId, s: &Schedule, line: &Timeline, said: &mut Vec<String>) -> Result<Option<Product>, String> {
    let state = schedule_blend_state(project, id)?;
    if s.blend == "off" || !state.blended {
        if s.blend != "off" && s.products.is_some() {
            said.push("its coal hasn't been blended since it had products, so there's no product here: blend it first".into());
        }
        return Ok(None);
    }
    if let Some(why) = &state.changed {
        said.push(format!("the products are from an older blend: {why}"));
    }
    let view = schedule_blend_view(project, id)?;
    let hour = |day: &str, on: i64| day.parse::<NaiveDate>().map(|d| (d - line.start).num_days() as f64 * 24.0 + 24.0 * on as f64).map_err(|e| format!("{day}: {e}"));
    let periods = view.periods.iter().map(|p| {
        let made = p.made.iter().map(|m| match (&m.plan, &m.plant) {
            (Some(plan), _) => plan.tonnes,
            (None, Some(plant)) => plant.tonnes,
            _ => m.tonnes,
        });
        let mut b = Blended { from: hour(&p.from, 0)?, to: hour(&p.to, 1)?, made: made.collect(), fed: 0.0, rejects: 0.0, water: 0.0 };
        for c in &p.coal {
            // With a feed rate what isn't washed yet is on its pile; with none, it's what no product took.
            let (fed, rejects, water) = match (&c.plan, &c.plant) {
                (Some(plan), _) if view.rated => (plan.start + c.tonnes - plan.end, plan.rejects, plan.water),
                (Some(plan), _) => (c.tonnes - plan.not_placed, plan.rejects, plan.water),
                (None, Some(plant)) => (c.tonnes - plant.not_placed, plant.rejects, plant.water),
                _ => (c.tonnes - c.not_placed, c.rejects, c.water),
            };
            (b.fed, b.rejects, b.water) = (b.fed + fed, b.rejects + rejects, b.water + water);
        }
        Ok(b)
    });
    let periods = periods.collect::<Result<Vec<_>, String>>()?;
    Ok((!periods.is_empty()).then(|| Product { names: view.products.iter().map(|p| p.name.clone()).collect(), periods }))
}

/// What each pit and each unit dug, `[pit][kind][period]` (waste, then coal) and `[unit][process][period]`.
struct Split {
    pits: Vec<[Vec<f64>; 2]>,
    units: Vec<Vec<Vec<f64>>>,
}

/// The report's sheets, from a run read once.
struct Sheets<'a> {
    run: &'a RunRead<'a>,
    kinds: &'a Kinds,
    product: Option<&'a Product>,
    line: Timeline,
    year: YearStart,
    /// Whether the scheduled table has measures of its own, which are then reported in place of a strip ratio of the app's.
    measured: bool,
}

impl Sheets<'_> {
    /// A sheet of these periods and rows, the rows made from others worked out.
    fn sheet(&self, p: &PeriodEdges, mut rows: Vec<ReportRow>) -> ReportSheet {
        work_out(&mut rows, p.edges.len());
        let year = |t: f64| self.year.year(self.line.at(t).date());
        // An hour before it ends is still in it.
        let years = p.edges.iter().zip(&p.ends).map(|(a, b)| Some(year(*a)).filter(|y| *y == year((b - 1.0).max(*a)))).collect();
        ReportSheet { labels: p.labels.clone(), from: p.from.clone(), to: p.to.clone(), years, rows }
    }

    fn physicals(&self, p: &PeriodEdges, cut: &RunCut, measures: &[MeasureDug]) -> ReportSheet {
        let mut rows = Vec::new();
        for (group, of, adds, total) in [(WASTE, &self.kinds.waste, self.kinds.waste_adds, "Total waste"), (COAL, &self.kinds.coal, self.kinds.coal_adds, "Total coal")] {
            for &q in of {
                rows.push(row(done_id(q), group, &self.run.processes[q].name, &self.run.processes[q].unit, RowMade::Adds, some(&cut.cut.done[q])));
            }
            if of.len() > 1 && adds {
                rows.push(row(total_id(group), group, total, &self.run.processes[of[0]].unit, RowMade::Sum { of: of.iter().map(|&q| done_id(q)).collect() }, Vec::new()));
            }
            if group == COAL
                && !self.measured
                && let Some((waste, coal)) = self.total_of(WASTE).zip(self.total_of(COAL))
            {
                let unit = format!("{}/{}", self.run.processes[self.kinds.waste[0]].unit, self.run.processes[of[0]].unit);
                rows.push(row("strip ratio".into(), COAL, "Strip ratio", &unit, RowMade::Over { of: waste, per: coal, times: 1.0 }, Vec::new()));
            }
            self.fields(group, cut, &mut rows);
        }
        rows.extend(measures.iter().map(|m| measure_row(measure_id(&m.name), MEASURES, m)));
        for q in (0..self.run.processes.len()).filter(|&q| self.kinds.group(q) == OTHER) {
            rows.push(row(done_id(q), OTHER, &self.run.processes[q].name, &self.run.processes[q].unit, RowMade::Adds, some(&cut.cut.done[q])));
        }
        self.fields(OTHER, cut, &mut rows);
        if let Some(product) = self.product {
            let made: Vec<String> = product.names.iter().map(|n| format!("product {n}")).collect();
            for (k, name) in product.names.iter().enumerate() {
                rows.push(row(made[k].clone(), PRODUCT, name, "t", RowMade::Adds, product.over(p, |b| b.made[k])));
            }
            rows.push(row("products".into(), PRODUCT, "Total product", "t", RowMade::Sum { of: made }, Vec::new()));
            rows.push(row("fed".into(), PRODUCT, "Coal to the plant", "t", RowMade::Adds, product.over(p, |b| b.fed)));
            rows.push(row("yield".into(), PRODUCT, "Yield", "%", RowMade::Over { of: "products".into(), per: "fed".into(), times: 100.0 }, Vec::new()));
            rows.push(row("rejects".into(), PRODUCT, "Rejects", "t", RowMade::Adds, product.over(p, |b| b.rejects)));
            if product.periods.iter().any(|b| b.water != 0.0) {
                rows.push(row("water".into(), PRODUCT, "Water added", "t", RowMade::Adds, product.over(p, |b| b.water)));
            }
        }
        self.sheet(p, rows)
    }

    /// The row a kind's total is: its one process's own, or their sum; none where they can't be added.
    fn total_of(&self, group: &str) -> Option<String> {
        let (of, adds) = if group == WASTE { (&self.kinds.waste, self.kinds.waste_adds) } else { (&self.kinds.coal, self.kinds.coal_adds) };
        match of.as_slice() {
            [] => None,
            [q] => Some(done_id(*q)),
            _ => adds.then(|| total_id(group)),
        }
    }

    /// The reporting fields carried by a group's processes: one that adds up as it is, a quality with its weight, a ratio with
    /// what it's of and per.
    fn fields(&self, group: &str, cut: &RunCut, rows: &mut Vec<ReportRow>) {
        for (f, view) in self.run.reported.views.iter().enumerate() {
            let q = self.run.processes.iter().position(|p| p.name.eq_ignore_ascii_case(&view.process));
            if q.map_or(OTHER, |q| self.kinds.group(q)) != group {
                continue;
            }
            let (id, parts, carried) = (format!("field {}", view.name), &cut.parts[f], &self.run.reported.carried[f]);
            if carried.how == Carry::Adds {
                rows.push(row(id, group, &view.name, &view.unit, RowMade::Adds, some(&parts[0])));
                continue;
            }
            let part = |what: &str, k: usize| ReportRow { behind: true, ..row(format!("{what} {}", view.name), group, &format!("{}: its {what}", view.name), "", RowMade::Adds, some(&parts[k])) };
            let over = self.kinds.over[f];
            let (made, behind) = match self.kinds.weighed_by_dug[f] {
                Some(q) if !over => (RowMade::Weighted { by: done_id(q) }, Vec::new()),
                None if !over => (RowMade::Weighted { by: format!("weight {}", view.name) }, vec![part("weight", 1)]),
                _ => (RowMade::Over { of: format!("sum {}", view.name), per: format!("weight {}", view.name), times: 1.0 }, vec![part("sum", 0), part("weight", 1)]),
            };
            rows.push(row(id, group, &view.name, &view.unit, made, zd_sched::fields::period_values(carried.how, parts)));
            rows.extend(behind);
        }
    }

    /// What each pit and unit dug, in one pass over the tasks.
    fn split(&self, p: &PeriodEdges, places: Option<&Places>) -> Split {
        let (run, n) = (self.run, p.edges.len());
        let kind_of: Vec<Option<usize>> = (0..run.processes.len()).map(|q| if self.kinds.waste.contains(&q) { Some(0) } else if self.kinds.coal.contains(&q) { Some(1) } else { None }).collect();
        let mut out = Split { pits: vec![[vec![0.0; n], vec![0.0; n]]; places.map_or(0, |p| p.names.len())], units: vec![vec![vec![0.0; n]; run.processes.len()]; run.units.len()] };
        let t = &run.tasks;
        zd_sched::periods::each_share(run.spans(), &p.edges, &run.clocks, |_| true, |r, k, share| {
            let (q, done) = (t.process[r] as usize, t.done[r] * share);
            out.units[t.unit[r] as usize][q][k] += done;
            if let (Some(places), Some(kind)) = (places, kind_of[q]) {
                out.pits[places.of_leaf[t.leaf[r] as usize]][kind][k] += done;
            }
        });
        out
    }

    fn pits(&self, p: &PeriodEdges, places: &Places, dug: &[[Vec<f64>; 2]], measures: &[Vec<MeasureDug>]) -> ReportSheet {
        let mut rows = Vec::new();
        for (k, (name, [waste, coal])) in places.names.iter().zip(dug).enumerate() {
            let mut of = |kind: &str, of: &[usize], adds: bool, v: &[f64]| {
                let id = format!("{kind} {name}");
                (!of.is_empty() && adds).then(|| rows.push(row(id.clone(), name, kind, &self.run.processes[of[0]].unit, RowMade::Adds, some(v)))).map(|()| id)
            };
            let waste = of(WASTE, &self.kinds.waste, self.kinds.waste_adds, waste);
            let coal = of(COAL, &self.kinds.coal, self.kinds.coal_adds, coal);
            rows.extend(measures.get(k).into_iter().flatten().enumerate().map(|(n, m)| measure_row(format!("measure {n} {name}"), name, m)));
            if !self.measured
                && let Some((waste, coal)) = waste.zip(coal)
            {
                let unit = format!("{}/{}", self.run.processes[self.kinds.waste[0]].unit, self.run.processes[self.kinds.coal[0]].unit);
                rows.push(row(format!("strip ratio {name}"), name, "Strip ratio", &unit, RowMade::Over { of: waste, per: coal, times: 1.0 }, Vec::new()));
            }
        }
        self.sheet(p, rows)
    }

    fn equipment(&self, p: &PeriodEdges, cut: &RunCut, dug: &[Vec<Vec<f64>>]) -> ReportSheet {
        let mut rows = Vec::new();
        let walked = self.run.deadhead_hours(&p.edges);
        for (u, unit) in self.run.units.iter().enumerate() {
            let did: Vec<usize> = (0..self.run.processes.len()).filter(|&q| dug[u][q].iter().any(|x| *x != 0.0)).collect();
            for &q in &did {
                rows.push(row(format!("{unit} {}", done_id(q)), unit, &self.run.processes[q].name, &self.run.processes[q].unit, RowMade::Adds, some(&dug[u][q])));
            }
            let id = |what: &str| format!("{unit} {what}");
            rows.push(row(id("operating"), unit, "Operating hours", "h", RowMade::Adds, some(&cut.cut.operating[u])));
            rows.push(row(id("worked"), unit, "Hours worked", "h", RowMade::Adds, some(&cut.cut.worked[u])));
            // A deadhead is neither worked nor charged for, so it's said on its own.
            if self.run.deadheads.iter().any(|d| d.unit == *unit) {
                rows.push(row(id("deadhead"), unit, "Deadhead hours", "h", RowMade::Adds, some(&walked[u])));
            }
            rows.push(row(id("share"), unit, "Share of its hours worked", "%", RowMade::Over { of: id("worked"), per: id("operating"), times: 100.0 }, Vec::new()));
        }
        self.sheet(p, rows)
    }

    /// Its fleets, then the units that waited for them; no rows for a run with no trucks.
    fn trucks(&self, p: &PeriodEdges, cut: &RunCut) -> ReportSheet {
        let mut rows = Vec::new();
        if let (Some(kept), Some(t)) = (&self.run.trucks, &cut.trucks) {
            for (f, fleet) in kept.run.fleets.iter().enumerate() {
                let (name, id) = (&fleet.name, |what: &str| format!("{} {what}", fleet.name));
                rows.push(row(id("trucks"), name, "Trucks it has", "", RowMade::Alone, t.trucks[f].clone()));
                rows.push(row(id("wanted"), name, "Trucks wanted", "", RowMade::Alone, t.wanted[f].clone()));
                rows.push(row(id("there"), name, "Truck hours there", "h", RowMade::Adds, some(&t.there[f])));
                rows.push(row(id("used"), name, "Truck hours used", "h", RowMade::Adds, some(&t.used[f])));
                rows.push(row(id("share"), name, "Share of them used", "%", RowMade::Over { of: id("used"), per: id("there"), times: 100.0 }, Vec::new()));
                rows.push(row(id("short"), name, "Truck hours short", "h", RowMade::Adds, some(&t.short[f])));
            }
            let mut waits = Vec::new();
            for (unit, waited) in self.run.units.iter().zip(&t.waited).filter(|(_, w)| w.iter().any(|x| *x > 0.0)) {
                waits.push(format!("{unit} waited"));
                rows.push(row(format!("{unit} waited"), WAITED, unit, "h", RowMade::Adds, some(waited)));
            }
            if waits.len() > 1 {
                rows.push(row("waited".into(), WAITED, "All of them", "h", RowMade::Sum { of: waits }, Vec::new()));
            }
        }
        self.sheet(p, rows)
    }

    /// Each cost, their total, and what it is a BCM of waste, a tonne of coal and, for the haul alone, a BCM trucked.
    fn costs(&self, p: &PeriodEdges, c: &Costing, cut: CostCut) -> ReportSheet {
        let id = |name: &str| format!("cost of {name}");
        let mut rows: Vec<ReportRow> = c.lines.iter().zip(&cut.cost).map(|(l, v)| row(id(&l.name), COSTS, &l.name, "$", RowMade::Adds, some(v))).collect();
        let each = |keep: &dyn Fn(CostPart) -> bool| c.lines.iter().filter(|l| keep(l.part)).map(|l| id(&l.name)).collect::<Vec<_>>();
        rows.push(row(COST_TOTAL.into(), COSTS, "Total cost", "$", RowMade::Sum { of: each(&|_| true) }, Vec::new()));
        let moving = each(&|p| matches!(p, CostPart::Haul | CostPart::Dump));
        if !moving.is_empty() {
            rows.push(ReportRow { behind: true, ..row("cost moving".into(), COST_OVER, "Hauling and dumping", "$", RowMade::Sum { of: moving }, Vec::new()) });
            rows.push(row("cost share".into(), COST_OVER, "Hauling and dumping, share of the total", "%", RowMade::Over { of: "cost moving".into(), per: COST_TOTAL.into(), times: 100.0 }, Vec::new()));
        }
        for (of, by, unit, amount) in [("Cost a BCM of waste", "Waste", "BCM", &cut.waste), ("Cost a tonne of coal", "Coal", "t", &cut.coal)] {
            if amount.iter().any(|x| *x > 0.0) {
                let per = format!("cost {} dug", by.to_lowercase());
                rows.push(ReportRow { behind: true, ..row(per.clone(), COST_OVER, &format!("{by} dug"), unit, RowMade::Adds, some(amount)) });
                rows.push(row(format!("cost a {}", unit.to_lowercase()), COST_OVER, of, &format!("$/{unit}"), RowMade::Over { of: COST_TOTAL.into(), per, times: 1.0 }, Vec::new()));
            }
        }
        if cut.hauled.iter().any(|x| *x > 0.0) {
            rows.push(ReportRow { behind: true, ..row("cost hauled".into(), COST_OVER, "Hauling that waste", "$", RowMade::Adds, some(&cut.hauled)) });
            rows.push(ReportRow { behind: true, ..row("cost trucked".into(), COST_OVER, "Waste trucked", "BCM", RowMade::Adds, some(&cut.trucked)) });
            rows.push(row("cost haul a bcm".into(), COST_OVER, "Haul a BCM trucked", "$/BCM", RowMade::Over { of: "cost hauled".into(), per: "cost trucked".into(), times: 1.0 }, Vec::new()));
        }
        self.sheet(p, rows)
    }

    /// What should agree: the periods, the pits and the units with the run, the run with its table, hours worked with those
    /// there were, and what the plant took with what came out of it.
    fn checks(&self, physicals: &ReportSheet, pits: &ReportSheet, pits_by: &str, equipment: &ReportSheet) -> Vec<ReportCheck> {
        let total = |sheet: &ReportSheet, id: &str| sheet.rows.iter().find(|r| r.id == id).and_then(|r| r.total);
        let mut out = Vec::new();
        for (q, p) in self.run.processes.iter().enumerate() {
            if let Some(in_table) = p.in_table {
                out.push(ReportCheck::agree(format!("{}: what was dug against the table", p.name), &p.unit, p.done, in_table));
            }
            if let Some(t) = total(physicals, &done_id(q)) {
                out.push(ReportCheck { got_of: RowsOf::adding(SheetOf::Physicals, vec![done_id(q)]), ..ReportCheck::agree(format!("{}: the periods against what was dug", p.name), &p.unit, t, p.done) });
            }
            let of: Vec<String> = self.run.units.iter().map(|u| format!("{u} {}", done_id(q))).filter(|id| total(equipment, id).is_some()).collect();
            let by_unit = of.iter().filter_map(|id| total(equipment, id)).sum();
            out.push(ReportCheck { got_of: RowsOf::adding(SheetOf::Equipment, of), ..ReportCheck::agree(format!("{}: the units against what was dug", p.name), &p.unit, by_unit, p.done) });
        }
        for (kind, of, adds) in [(WASTE, &self.kinds.waste, self.kinds.waste_adds), (COAL, &self.kinds.coal, self.kinds.coal_adds)] {
            if !pits.rows.is_empty() && !of.is_empty() && adds {
                let rows = || pits.rows.iter().filter(|r| r.name == kind && r.made == RowMade::Adds);
                let by_pit = rows().filter_map(|r| r.total).sum();
                let check = ReportCheck::agree(format!("{kind}: every {pits_by} added up, against what was dug"), &self.run.processes[of[0]].unit, by_pit, of.iter().map(|&q| self.run.processes[q].done).sum());
                out.push(ReportCheck { got_of: RowsOf::adding(SheetOf::Pits, rows().map(|r| r.id.clone()).collect()), ..check });
            }
        }
        for unit in self.run.units.iter().zip(&self.run.clocks).filter(|(_, c)| c.is_some()).map(|(u, _)| u) {
            if let Some((worked, operating)) = total(equipment, &format!("{unit} worked")).zip(total(equipment, &format!("{unit} operating"))) {
                let check = ReportCheck::agree(format!("{unit}: hours worked against its operating hours"), "h", worked, operating);
                let of = |what: &str| RowsOf::adding(SheetOf::Equipment, vec![format!("{unit} {what}")]);
                out.push(ReportCheck { at_most: true, ok: worked <= operating + check.within, got_of: of("worked"), want_of: of("operating"), ..check });
            }
        }
        if let Some(fed) = total(physicals, "fed") {
            let of = |id: &str| total(physicals, id).unwrap_or(0.0);
            let check = ReportCheck::agree("Coal to the plant against its products and rejects, less water added".into(), "t", of("products") + of("rejects") - of("water"), fed);
            let there = |ids: &[&str]| ids.iter().filter(|id| physicals.rows.iter().any(|r| r.id == **id)).map(|id| id.to_string()).collect::<Vec<_>>();
            let made = RowsOf { sheet: SheetOf::Physicals, add: there(&["products", "rejects"]), less: there(&["water"]) };
            out.push(ReportCheck { got_of: Some(made), want_of: RowsOf::adding(SheetOf::Physicals, there(&["fed"])), ..check });
        }
        out
    }
}

/// The costs by period against what every task came to.
fn costs_check(costs: &ReportSheet, all: f64) -> Option<ReportCheck> {
    let total = costs.rows.iter().find(|r| r.id == COST_TOTAL)?.total?;
    Some(ReportCheck { got_of: RowsOf::adding(SheetOf::Costs, vec![COST_TOTAL.into()]), ..ReportCheck::agree("Costs: the periods against the run".into(), "$", total, all) })
}

impl ReportCheck {
    pub(crate) fn agree(said: String, unit: &str, got: f64, want: f64) -> ReportCheck {
        let within = SAME_AMOUNT.max(SAME_SHARE * want.abs());
        ReportCheck { said, unit: unit.into(), got, want, at_most: false, within, ok: (got - want).abs() <= within, got_of: None, want_of: None }
    }
}

impl RowsOf {
    fn adding(sheet: SheetOf, add: Vec<String>) -> Option<RowsOf> {
        Some(RowsOf { sheet, add, less: Vec::new() })
    }
}

fn measure_id(name: &str) -> String {
    format!("measure {name}")
}

fn measure_row(id: String, group: &str, m: &MeasureDug) -> ReportRow {
    ReportRow { total: m.whole, ..row(id, group, &m.name, &m.unit, RowMade::Measured, m.each.clone()) }
}

fn done_id(process: usize) -> String {
    format!("done {process}")
}

fn total_id(group: &str) -> String {
    format!("total {}", group.to_lowercase())
}

fn some(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().copied().map(Some).collect()
}

fn row(id: String, group: &str, name: &str, unit: &str, made: RowMade, values: Vec<Option<f64>>) -> ReportRow {
    ReportRow { id, group: group.into(), name: name.into(), unit: unit.into(), made, values, total: None, behind: false }
}

/// The rows made from others worked out from them, period by period, then every total. A row's others may come after it, but a
/// sum's are never sums, nor what a ratio is of a ratio.
fn work_out(rows: &mut [ReportRow], periods: usize) {
    let at: HashMap<String, usize> = rows.iter().enumerate().map(|(k, r)| (r.id.clone(), k)).collect();
    let added = |v: &[Option<f64>]| v.iter().flatten().sum::<f64>();
    let over = |a: f64, b: f64, times: f64| (b != 0.0).then_some(times * a / b);
    for k in 0..rows.len() {
        if let RowMade::Sum { of } = &rows[k].made {
            let of: Vec<usize> = of.iter().map(|id| at[id]).collect();
            rows[k].values = (0..periods).map(|p| Some(of.iter().map(|&r| rows[r].values[p].unwrap_or(0.0)).sum())).collect();
        }
    }
    for k in 0..rows.len() {
        let of = |id: &String| &rows[at[id]].values;
        let (values, total) = match &rows[k].made {
            RowMade::Adds | RowMade::Sum { .. } => (None, Some(added(&rows[k].values))),
            RowMade::Over { of: a, per: b, times } => {
                let each = of(a).iter().zip(of(b)).map(|(a, b)| over(a.unwrap_or(0.0), b.unwrap_or(0.0), *times)).collect();
                (Some(each), over(added(of(a)), added(of(b)), *times))
            }
            RowMade::Weighted { by } => {
                let weighted = rows[k].values.iter().zip(of(by)).map(|(v, w)| v.unwrap_or(0.0) * w.unwrap_or(0.0)).sum::<f64>();
                (None, over(weighted, added(of(by)), 1.0))
            }
            RowMade::Alone => (None, None),
            RowMade::Measured => (None, rows[k].total),
        };
        rows[k].total = total;
        if let Some(values) = values {
            rows[k].values = values;
        }
    }
}
