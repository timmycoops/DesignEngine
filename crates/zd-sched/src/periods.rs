//! The event log, the record of a schedule (decision 0100, decision 4), and period tables cut from it without a rerun.
//!
//! The event log is a row a unit working a task: the unit, the process, the leaf's word at each level, what it did (a
//! `Done\<process>` column a process, in that field's unit, adding up), its hours, when it started and finished, and why
//! it started then. A period table is a row a month, quarter or year: what each process did and each unit's hours in it,
//! an event split across a period's edge by its operating hours either side. Both add back to the table's totals.

use chrono::{Datelike, Duration, NaiveDate};
use zd_core::{FieldRule, Table, TableColumn, TableLevel};

use crate::calendar::{Clock, when};
use crate::inputs::Fleet;
use crate::sequence::{Event, Why};
use crate::tasks::Plan;

/// How long a period is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodKind {
    Month,
    Quarter,
    Year,
}

impl PeriodKind {
    pub const ALL: [PeriodKind; 3] = [PeriodKind::Month, PeriodKind::Quarter, PeriodKind::Year];

    /// As a table's name ends: `by month`.
    pub fn words(self) -> &'static str {
        match self {
            PeriodKind::Month => "by month",
            PeriodKind::Quarter => "by quarter",
            PeriodKind::Year => "by year",
        }
    }

    /// The first day of the period a day falls in.
    fn start_of(self, d: NaiveDate) -> NaiveDate {
        let m = match self {
            PeriodKind::Month => d.month(),
            PeriodKind::Quarter => (d.month() - 1) / 3 * 3 + 1,
            PeriodKind::Year => 1,
        };
        NaiveDate::from_ymd_opt(d.year(), m, 1).expect("the first of a month")
    }

    fn next(self, d: NaiveDate) -> NaiveDate {
        let months = match self {
            PeriodKind::Month => 1,
            PeriodKind::Quarter => 3,
            PeriodKind::Year => 12,
        };
        d.checked_add_months(chrono::Months::new(months)).expect("a date in range")
    }

    fn label(self, d: NaiveDate) -> String {
        match self {
            PeriodKind::Month => format!("{}-{:02}", d.year(), d.month()),
            PeriodKind::Quarter => format!("{} Q{}", d.year(), (d.month() - 1) / 3 + 1),
            PeriodKind::Year => d.year().to_string(),
        }
    }
}

fn done_name(plan: &Plan, p: usize) -> String {
    format!("Done\\{}", plan.processes[p].name)
}

fn done_column(plan: &Plan, p: usize, values: Vec<Option<f64>>) -> TableColumn {
    let mut c = TableColumn::adding(&done_name(plan, p), &plan.units[p], FieldRule::AddsUp, values);
    c.basis = plan.bases[p];
    c
}

/// Why an event started when it did, in a planner's words.
pub fn why_words(plan: &Plan, clock: &Clock, e: &Event) -> String {
    match e.why {
        Why::Start => "at the start".into(),
        Why::After(t) => format!("after {}", plan.task_words(t)),
        Why::Unit { released, by } => {
            let from = match by {
                Some(t) => format!("released {} after {}", when(clock.at(released)), plan.task_words(t)),
                None => "released at the start".into(),
            };
            format!("{from}; waited {:.1} h for a unit", e.start - released)
        }
    }
}

/// The event log: a row an event, in the order placed.
pub fn event_log(plan: &Plan, fleet: &Fleet, events: &[Event], clock: &Clock) -> Table {
    let n = events.len();
    let mut columns = vec![
        TableColumn::text("Unit", events.iter().map(|e| Some(fleet.units[e.unit].clone())).collect()),
        TableColumn::text("Process", events.iter().map(|e| Some(plan.processes[plan.tasks[e.task].process].name.clone())).collect()),
    ];
    for (k, level) in plan.levels.iter().enumerate() {
        columns.push(TableColumn::text(level, events.iter().map(|e| Some(plan.words[plan.tasks[e.task].row][k].clone()).filter(|w| !w.is_empty())).collect()));
    }
    for p in 0..plan.processes.len() {
        let values = events.iter().map(|e| (plan.tasks[e.task].process == p).then_some(plan.tasks[e.task].quantity)).collect();
        columns.push(done_column(plan, p, values));
    }
    columns.push(TableColumn::adding("Hours", "h", FieldRule::AddsUp, events.iter().map(|e| Some(e.hours())).collect()));
    columns.push(TableColumn::text("Start", events.iter().map(|e| Some(when(clock.at(e.start)))).collect()));
    columns.push(TableColumn::text("Finish", events.iter().map(|e| Some(when(clock.at(e.finish)))).collect()));
    columns.push(TableColumn::number("Start hour", "h", events.iter().map(|e| Some(e.start)).collect()));
    columns.push(TableColumn::number("Finish hour", "h", events.iter().map(|e| Some(e.finish)).collect()));
    columns.push(TableColumn::text("Why", events.iter().map(|e| Some(why_words(plan, clock, e))).collect()));
    debug_assert!(columns.iter().all(|c| c.values.len() == n));
    Table { columns, ..Table::default() }
}

/// A period table: a row a period from the schedule's start to the period its last task finishes in.
pub fn period_table(plan: &Plan, fleet: &Fleet, events: &[Event], clock: &Clock, kind: PeriodKind) -> Table {
    let end = events.iter().map(|e| e.finish).fold(0.0, f64::max);
    let mut starts = vec![kind.start_of(clock.start())];
    loop {
        let next = kind.next(*starts.last().expect("a period"));
        if clock.hours_at(next) >= end {
            break;
        }
        starts.push(next);
    }
    let edges: Vec<f64> = starts.iter().map(|d| clock.hours_at(*d)).collect();
    let periods = starts.len();
    let processes = plan.processes.len();
    let units = fleet.units.len();
    let mut done = vec![vec![0.0; periods]; processes];
    let mut hours = vec![vec![0.0; periods]; units];
    for e in events {
        let p = plan.tasks[e.task].process;
        let span = e.finish - e.start;
        let mut k = edges.partition_point(|x| *x <= e.start).max(1) - 1;
        while k < periods && edges[k] < e.finish {
            let to = if k + 1 < periods { edges[k + 1] } else { f64::INFINITY };
            let overlap = e.finish.min(to) - e.start.max(edges[k]);
            if overlap > 0.0 {
                done[p][k] += plan.tasks[e.task].quantity * overlap / span;
                hours[e.unit][k] += overlap;
            }
            k += 1;
        }
    }
    let last_day = |k: usize| kind.next(starts[k]) - Duration::days(1);
    let labels: Vec<String> = starts.iter().map(|d| kind.label(*d)).collect();
    let mut columns = vec![
        TableColumn::text("Period", labels.iter().cloned().map(Some).collect()),
        TableColumn::text("From", (0..periods).map(|k| Some(starts[k].max(clock.start()).to_string())).collect()),
        TableColumn::text("To", (0..periods).map(|k| Some(last_day(k).to_string())).collect()),
    ];
    for (p, values) in done.into_iter().enumerate() {
        columns.push(done_column(plan, p, values.into_iter().map(Some).collect()));
    }
    for (u, values) in hours.into_iter().enumerate() {
        columns.push(TableColumn::adding(&format!("Hours\\{}", fleet.units[u]), "h", FieldRule::AddsUp, values.into_iter().map(Some).collect()));
    }
    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    Table { columns, levels: vec![TableLevel::fixed("Period", &label_refs)], ..Table::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Calendar;
    use crate::sequence::sequence;
    use crate::tasks::plan_tasks;
    use crate::tasks::tests::{dig_processes, strip_table};
    use zd_core::ColumnValues;

    fn numbers(t: &Table, name: &str) -> Vec<f64> {
        match &t.column(name).unwrap_or_else(|| panic!("no {name}")).values {
            ColumnValues::Number(v) => v.iter().map(|x| x.unwrap_or(f64::NAN)).collect(),
            ColumnValues::Text(_) => panic!("{name} is words"),
        }
    }

    fn words(t: &Table, name: &str) -> Vec<String> {
        match &t.column(name).unwrap().values {
            ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
            ColumnValues::Number(_) => panic!("{name} is numbers"),
        }
    }

    /// The hand-worked strip from 30 January at 17.5 hours a day: January holds the first 35 hours. By then the
    /// excavator has dug B1 U, B2 U and B1 L whole and half of B2 L (30–40 h): 35,000 BCM. The loader has loaded B1 U
    /// and B2 U whole and half of B1 L (30–40 h): 12,500 t. February has the rest: 65,000 BCM and 37,500 t.
    #[test]
    fn a_month_s_edge_splits_an_event_by_its_hours_either_side() {
        let plan = plan_tasks(&strip_table(1, 5), &dig_processes()).unwrap();
        let fleet = crate::sequence::tests::excavator_and_loader();
        let events = sequence(&plan, &fleet).unwrap();
        let cal = Calendar::new(vec![(NaiveDate::from_ymd_opt(2027, 1, 30).unwrap(), 17.5)]).unwrap();
        let clock = cal.clock(120.0).unwrap();
        let months = period_table(&plan, &fleet, &events, &clock, PeriodKind::Month);
        assert_eq!(words(&months, "Period"), vec!["2027-01", "2027-02"]);
        assert_eq!(words(&months, "From"), vec!["2027-01-30", "2027-02-01"]);
        assert_eq!(words(&months, "To"), vec!["2027-01-31", "2027-02-28"]);
        assert_eq!(numbers(&months, "Done\\Waste dig"), vec![35_000.0, 65_000.0]);
        assert_eq!(numbers(&months, "Done\\Coal dig"), vec![12_500.0, 37_500.0]);
        assert_eq!(numbers(&months, "Hours\\EX1"), vec![35.0, 65.0]);
        assert_eq!(numbers(&months, "Hours\\LD1"), vec![25.0, 75.0]);
        let years = period_table(&plan, &fleet, &events, &clock, PeriodKind::Year);
        assert_eq!(words(&years, "Period"), vec!["2027"]);
        assert_eq!(numbers(&years, "Done\\Coal dig"), vec![50_000.0]);

        let log = event_log(&plan, &fleet, &events, &clock);
        assert_eq!(log.rows(), 20);
        assert_eq!(numbers(&log, "Done\\Waste dig").iter().filter(|x| !x.is_nan()).sum::<f64>(), 100_000.0);
        // The last coal is done 120 h in: 35 h in January, then 17.5 h a day, so 85 h is 4 days and 15 h into Feb 5.
        assert_eq!(words(&log, "Finish").last().unwrap(), "2027-02-05 20:34");
        assert_eq!(words(&log, "Strip")[0], "1");
        assert!(words(&log, "Why")[7].contains("waited 20.0 h for a unit"), "{}", words(&log, "Why")[7]);
    }
}
