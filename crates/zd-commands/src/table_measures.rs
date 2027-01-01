//! A table's measures worked on what a scenario's run dug (the Build Plan's "Table calculations plan", TC6,
//! `docs/decisions/0156-measures.md`): a number a planner writes once on the table, by its own fields, and every page that
//! tells a run's results reads from here. It's worked on the totals of each period, and of the whole run, never averaged
//! from blocks or from months. The app gives it no meaning: a strip ratio counts rehandle where its formula does.

use std::collections::HashMap;

use serde::Serialize;
use zd_core::{Body, CalculatedColumn, ColumnValues, ObjectId, Project, Table};
use zd_script::NOT_DUG;
use zd_sched::periods::PeriodEdges;

use crate::table_calc::{On, Worked};
use crate::table_periods::{Parts, Periods, SplitAt, needed};

/// One of a table's measures on a run: a figure a period, and the whole of what was dug.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MeasureDug {
    pub name: String,
    pub unit: String,
    pub each: Vec<Option<f64>>,
    pub whole: Option<f64>,
}

/// A table's measures over a run's periods, and what's to be said of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MeasuresDug {
    pub measures: Vec<MeasureDug>,
    pub said: Vec<String>,
}

/// The parts of a table's rows a run dug, with its measures ready to work on any of them.
pub(crate) struct Dug<'a> {
    parts: &'a Parts,
    worked: &'a Worked<'a>,
    measures: Vec<&'a CalculatedColumn>,
    /// The parts dug in each period.
    by_period: Vec<(String, Vec<usize>)>,
    pub said: Vec<String>,
}

impl Dug<'_> {
    /// Each measure on the totals of these parts; none where there are none of them.
    fn on(&self, parts: &[usize]) -> Vec<Option<f64>> {
        self.measures.iter().map(|m| self.worked.group_number(&m.name, parts)).collect()
    }

    /// Each measure on all that was dug in the first `periods`; every one of them where it's as many as there are.
    pub fn in_first(&self, periods: usize) -> Vec<Option<f64>> {
        let parts: Vec<usize> = (0..self.parts.period.len()).filter(|&i| self.parts.period[i] != NOT_DUG && (self.parts.period[i] as usize) < periods).collect();
        self.on(&parts)
    }

    /// Every measure, a figure a period and the whole.
    pub fn each(&self) -> Vec<MeasureDug> {
        let whole = self.in_first(self.by_period.len());
        let each = self.by_period.iter().map(|(_, p)| self.on(p)).collect();
        self.with(each, whole)
    }

    fn with(&self, each: Vec<Vec<Option<f64>>>, whole: Vec<Option<f64>>) -> Vec<MeasureDug> {
        let of = |(k, m): (usize, &&CalculatedColumn)| MeasureDug { name: m.name.clone(), unit: m.unit.clone(), each: each.iter().map(|p| p[k]).collect(), whole: whole[k] };
        self.measures.iter().enumerate().map(of).collect()
    }

    /// Every measure on what was dug at each word of a level, `words` in any case; none of a word no part has.
    pub fn at_each(&self, level: &str, words: &[String]) -> Vec<Vec<MeasureDug>> {
        let low = |w: &str| w.trim().to_lowercase();
        let at: HashMap<String, usize> = words.iter().enumerate().map(|(k, w)| (low(w), k)).collect();
        let column = self.parts.table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(level)).map(|c| &c.values);
        let of: Vec<Option<usize>> = match column {
            Some(ColumnValues::Text(v)) => v.iter().map(|w| at.get(&low(w.as_deref().unwrap_or(""))).copied()).collect(),
            _ => vec![None; self.parts.period.len()],
        };
        let n = self.by_period.len();
        let (mut each, mut whole) = (vec![vec![Vec::new(); n]; words.len()], vec![Vec::new(); words.len()]);
        for (i, k) in of.iter().enumerate() {
            if let Some(k) = k.filter(|_| self.parts.period[i] != NOT_DUG) {
                each[k][self.parts.period[i] as usize].push(i);
                whole[k].push(i);
            }
        }
        each.iter().zip(&whole).map(|(each, whole)| self.with(each.iter().map(|p| self.on(p)).collect(), self.on(whole))).collect()
    }
}

/// The table a scenario schedules.
pub(crate) fn scheduled_table(project: &Project, scenario: ObjectId) -> Option<&Table> {
    let Body::Schedule(s) = &project.object(scenario)?.body else { return None };
    match &project.object(s.table?)?.body {
        Body::Table(t) => Some(t),
        _ => None,
    }
}

/// Whether the table a scenario schedules has measures of its own.
pub(crate) fn has_measures(project: &Project, scenario: ObjectId) -> bool {
    scheduled_table(project, scenario).is_some_and(|t| t.measures().next().is_some())
}

/// The measures of the table a scenario schedules, ready to work on what its last run dug in these periods. None where the
/// table has none, or the scenario hasn't been run.
pub(crate) fn on_a_run<T>(project: &Project, scenario: ObjectId, edges: &PeriodEdges, read: impl FnOnce(&Dug<'_>) -> T) -> Result<Option<T>, String> {
    let Some(table) = scheduled_table(project, scenario).filter(|t| t.measures().next().is_some()) else { return Ok(None) };
    if crate::table_calc::ReadById::run_of(project, scenario).is_none() {
        return Ok(None);
    }
    let wanted = |n: &str| table.measures().any(|m| m.name == n);
    let every: Vec<usize> = (0..table.rows()).collect();
    let whole = Worked::totals(table, &wanted, &every, project);
    let periods = Periods::split_at(table, scenario, SplitAt::Edges(edges), project)?;
    let parts = periods.parts(&every, &needed(table, &whole, &|_| false), whole.reads_a_run());
    let all: Vec<usize> = (0..parts.of.len()).collect();
    let worked = Worked::on_parts(&parts, &wanted, On::totals_of(&all), &|i| format!("row {}", parts.of[i] + 1), project, &whole);
    let by_period = periods.each(&parts);
    let mut said = worked.notes();
    said.extend(periods.notes(&parts, &|_| true, &[]));
    let mut dug = Dug { parts: &parts, worked: &worked, measures: table.measures().collect(), by_period, said };
    let untotalled: Vec<Option<String>> = table.measures().map(|m| no_total(table, m)).collect();
    if untotalled.iter().any(Option::is_some) {
        let whole = dug.in_first(dug.by_period.len());
        dug.said.extend(untotalled.into_iter().zip(whole).zip(&dug.measures).filter(|((_, whole), _)| whole.is_none()).filter_map(|((why, _), m)| Some(format!("{}: {}", m.name, why?))));
    }
    Ok(Some(read(&dug)))
}

/// One of a table's measures as the table's own page lists it, with what the whole table comes to.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TableMeasure {
    pub column: CalculatedColumn,
    pub whole: Option<f64>,
    /// Why there's no figure.
    pub said: Option<String>,
}

/// The first field a measure reads that has no total, by its own formula or through others worked from their inputs: it has no
/// rule, so there's nothing for the measure to work on. Asked only where a measure comes to nothing.
fn no_total(table: &Table, measure: &CalculatedColumn) -> Option<String> {
    let (mut look, mut seen) = (vec![measure], vec![measure.name.as_str()]);
    while let Some(c) = look.pop() {
        let reads = |n: &str| zd_core::formula_reads(&c.script, n);
        if let Some(f) = table.columns.iter().find(|f| f.rule.is_none() && matches!(f.values, ColumnValues::Number(_)) && reads(&f.name)) {
            return Some(format!("{} has no rule yet: say how it adds up, or it won't total", f.name));
        }
        for d in table.calculated.iter().filter(|d| d.rule == zd_core::FieldRule::FromInputs && reads(&d.name)) {
            if !seen.contains(&d.name.as_str()) {
                seen.push(&d.name);
                look.push(d);
            }
        }
    }
    None
}

/// A table's measures, each on the totals of all its rows.
pub fn table_measures(project: &Project, table: &Table) -> Vec<TableMeasure> {
    let every: Vec<usize> = (0..table.rows()).collect();
    let worked = Worked::totals(table, &|n| table.measures().any(|m| m.name == n), &every, project);
    let of = |c: &CalculatedColumn| {
        let whole = worked.group_number(&c.name, &every);
        let said = worked.why_not(&c.name).map(String::from).or_else(|| if whole.is_none() { no_total(table, c) } else { None });
        TableMeasure { column: c.clone(), whole, said }
    };
    table.measures().map(of).collect()
}
