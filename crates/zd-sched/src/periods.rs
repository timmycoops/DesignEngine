//! The event log, the record of a schedule (decision 0100, decision 4), and period tables cut from it without a rerun.
//!
//! The event log is a row a unit working a task: the unit, the process, the leaf's word at each level, what it did (a
//! `Done\<process>` column a process, in that field's unit, adding up), its operating hours and rate, when it started and
//! finished, and why it started then. A period table is a row a month, quarter or year: what each process did, each
//! unit's hours worked in it (`Hours\<unit>`) and its operating hours to the schedule's end (`Operating\<unit>`), an event split across a period's edge by its unit's operating hours either side. Both
//! add back to the table's totals. Times are clock hours from the schedule's start (0120).

use chrono::{Datelike, Duration, NaiveDate};
use zd_core::analyse::ChartKind;
use zd_core::table_model::SameTotal;
use zd_core::{FieldRule, ObjectId, Table, TableChart, TableColumn, TableLevel};

use crate::calendar::{Timeline, UnitClock, when};
use crate::inputs::Fleet;
use crate::deps::Lag;
use crate::sequence::{Event, Release, Why};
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

    /// A period's name as a column's: `Month`.
    pub fn title(self) -> &'static str {
        match self {
            PeriodKind::Month => "Month",
            PeriodKind::Quarter => "Quarter",
            PeriodKind::Year => "Year",
        }
    }

    fn months(self) -> u32 {
        match self {
            PeriodKind::Month => 1,
            PeriodKind::Quarter => 3,
            PeriodKind::Year => 12,
        }
    }

    fn next(self, d: NaiveDate) -> NaiveDate {
        d.checked_add_months(chrono::Months::new(self.months())).expect("a date in range")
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

/// What released a task, in a planner's words: `after Blast on 1 › B1 (process order)`, `4 days after Coal dig on 3 › B1
/// › U (across strips; Area settings row 2, Area: South)` where the lag was read from a parameter.
fn release_words(plan: &Plan, line: &Timeline, task: usize, at: f64, by: Release) -> String {
    match by {
        Release::Start => "at the start".into(),
        Release::Held { rule } => match plan.hold_from(task) {
            Some(from) => format!("held to {} ({}; {from})", when(line.at(at)), plan.rules[rule].name),
            None => format!("held to {} ({})", when(line.at(at)), plan.rules[rule].name),
        },
        Release::After { task: u, rule } => {
            let wait = plan.tasks[task].waits_on.iter().find(|w| w.on == u && w.rule == rule);
            let lag = wait.map_or(Lag::None, |w| w.lag);
            let name = match wait.and_then(|w| plan.lag_from(w)) {
                Some(from) => format!("{}; {from}", plan.rules[rule].name),
                None => plan.rules[rule].name.clone(),
            };
            match lag {
                Lag::None => format!("after {} ({name})", plan.task_words(u)),
                Lag::Hours(_) => format!("{} after {} ({name})", lag.words(), plan.task_words(u)),
                Lag::Share(_) => format!("with {} {} ({name})", plan.task_words(u), lag.words()),
            }
        }
    }
}

/// Why an event started when it did, in a planner's words, naming the rule that held it.
pub fn why_words(plan: &Plan, line: &Timeline, e: &Event) -> String {
    match e.why {
        Why::Released(by) => release_words(plan, line, e.task, e.start, by),
        Why::Waited { released, by } => {
            let from = match by {
                Release::Start => "released at the start".to_string(),
                _ => format!("released {} {}", when(line.at(released)), release_words(plan, line, e.task, released, by)),
            };
            format!("{from}; waited {:.1} h for a unit", e.start - released)
        }
    }
}

/// The event log: a row an event, in the order placed.
pub fn event_log(plan: &Plan, fleet: &Fleet, events: &[Event], line: &Timeline) -> Table {
    let n = events.len();
    let mut columns = vec![
        TableColumn::text("Unit", events.iter().map(|e| Some(fleet.units[e.unit].name.clone())).collect()),
        TableColumn::text("Process", events.iter().map(|e| Some(plan.processes[plan.tasks[e.task].process].name.clone())).collect()),
    ];
    for (k, level) in plan.levels.iter().enumerate() {
        columns.push(TableColumn::text(level, events.iter().map(|e| Some(plan.level_word(e.task, k)).filter(|w| !w.is_empty())).collect()));
    }
    // Each grouping a column of words after the levels (0122), so the event log groups and filters by Area as by strip.
    for (g, grouping) in plan.groups.list.iter().enumerate() {
        if plan.levels.iter().any(|l| l.eq_ignore_ascii_case(&grouping.name)) {
            continue;
        }
        columns.push(TableColumn::text(&grouping.name, events.iter().map(|e| Some(plan.group_word(e.task, g)).filter(|w| !w.is_empty())).collect()));
    }
    for p in 0..plan.processes.len() {
        let values = events.iter().map(|e| (plan.tasks[e.task].process == p).then_some(plan.tasks[e.task].quantity)).collect();
        columns.push(done_column(plan, p, values));
    }
    columns.push(TableColumn::adding("Hours", "h", FieldRule::AddsUp, events.iter().map(|e| Some(e.hours())).collect()));
    columns.push(TableColumn::number("Rate", "an hour", events.iter().map(|e| Some(e.rate)).collect()));
    columns.push(TableColumn::number("Rates row", "", events.iter().map(|e| Some(e.rate_row as f64)).collect()));
    columns.push(TableColumn::text("Start", events.iter().map(|e| Some(when(line.at(e.start)))).collect()));
    columns.push(TableColumn::text("Finish", events.iter().map(|e| Some(when(line.at(e.finish)))).collect()));
    columns.push(TableColumn::number("Start hour", "h", events.iter().map(|e| Some(e.start)).collect()));
    columns.push(TableColumn::number("Finish hour", "h", events.iter().map(|e| Some(e.finish)).collect()));
    columns.push(TableColumn::text("Why", events.iter().map(|e| Some(why_words(plan, line, e))).collect()));
    debug_assert!(columns.iter().all(|c| c.values.len() == n));
    // Its levels, written as every table's are (decision 0129, workstream 3): who did it, what it did and where, the
    // words columns before the first quantity. When it happened and why are fields: an event has one of each.
    let levels = columns.iter().take_while(|c| !c.name.contains('\\')).map(|c| TableLevel::new(&c.name)).collect();
    let mut log = Table { columns, ..Table::default() };
    log.start_levels(levels);
    log
}

/// The names of the event log's two columns giving each task's start and finish in its unit's operating hours from the
/// schedule's start (decision 0123, SS4): with each period's operating hours, a task splits at a period's edges as the
/// period tables split it, with no clock worked out again.
pub const OPERATING_START: &str = "Operating start";
pub const OPERATING_FINISH: &str = "Operating finish";

/// Each event's start and finish in its unit's operating hours, as two columns for the event log.
pub fn operating_columns(events: &[Event], clocks: &[UnitClock]) -> [TableColumn; 2] {
    [
        TableColumn::number(OPERATING_START, "h", events.iter().map(|e| Some(clocks[e.unit].op_at(e.start))).collect()),
        TableColumn::number(OPERATING_FINISH, "h", events.iter().map(|e| Some(clocks[e.unit].op_at(e.finish))).collect()),
    ]
}

/// A period table: a row a period from the schedule's start to the period its last task finishes in.
pub fn period_table(plan: &Plan, fleet: &Fleet, events: &[Event], line: &Timeline, clocks: &[UnitClock], kind: PeriodKind) -> Table {
    let end = events.iter().map(|e| e.finish).fold(0.0, f64::max);
    let mut starts = vec![kind.start_of(line.start)];
    loop {
        let next = kind.next(*starts.last().expect("a period"));
        if line.hours_at(next) >= end {
            break;
        }
        starts.push(next);
    }
    let edges: Vec<f64> = starts.iter().map(|d| line.hours_at(*d)).collect();
    let periods = starts.len();
    let processes = plan.processes.len();
    let units = fleet.units.len();
    let mut done = vec![vec![0.0; periods]; processes];
    let mut hours = vec![vec![0.0; periods]; units];
    for e in events {
        let p = plan.tasks[e.task].process;
        let clock = &clocks[e.unit];
        // The event's operating hours as its unit's clock counts them, so the pieces add back to its quantity exactly.
        let span = clock.op_at(e.finish) - clock.op_at(e.start);
        let mut k = edges.partition_point(|x| *x <= e.start).max(1) - 1;
        if span <= 0.0 {
            done[p][k] += plan.tasks[e.task].quantity;
            continue;
        }
        while k < periods && edges[k] < e.finish {
            let to = if k + 1 < periods { edges[k + 1] } else { f64::INFINITY };
            let (a, b) = (e.start.max(edges[k]), e.finish.min(to));
            let overlap = if b > a { clock.op_at(b) - clock.op_at(a) } else { 0.0 };
            if overlap > 0.0 {
                done[p][k] += plan.tasks[e.task].quantity * overlap / span;
                hours[e.unit][k] += e.worked * overlap / span;
            }
            k += 1;
        }
    }
    let last_day = |k: usize| kind.next(starts[k]) - Duration::days(1);
    let labels: Vec<String> = starts.iter().map(|d| kind.label(*d)).collect();
    let mut columns = vec![
        TableColumn::text("Period", labels.iter().cloned().map(Some).collect()),
        TableColumn::text("From", (0..periods).map(|k| Some(starts[k].max(line.start).to_string())).collect()),
        TableColumn::text("To", (0..periods).map(|k| Some(last_day(k).to_string())).collect()),
    ];
    for (p, values) in done.into_iter().enumerate() {
        columns.push(done_column(plan, p, values.into_iter().map(Some).collect()));
    }
    for (u, values) in hours.into_iter().enumerate() {
        columns.push(TableColumn::adding(&format!("Hours\\{}", fleet.units[u].name), "h", FieldRule::AddsUp, values.into_iter().map(Some).collect()));
    }
    // Each unit's operating hours in the period, to the schedule's end: worked over operating is how busy it was.
    for (u, unit) in fleet.units.iter().enumerate() {
        let clock = &clocks[u];
        let values = (0..periods)
            .map(|k| {
                let to = if k + 1 < periods { edges[k + 1].min(end) } else { end };
                Some((clock.op_at(to) - clock.op_at(edges[k])).max(0.0))
            })
            .collect();
        columns.push(TableColumn::adding(&format!("Operating\\{}", unit.name), "h", FieldRule::AddsUp, values));
    }
    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    // A bar chart a process, drawn by Analyse as any saved chart (S2): what each period did.
    let charts = (0..processes)
        .map(|p| TableChart {
            id: ObjectId::new(),
            name: plan.processes[p].name.clone(),
            kind: ChartKind::Bars,
            when: Default::default(),
            fields: vec![done_name(plan, p)],
            along: Some("Period".into()),
            step: None,
            by: None,
            count_rows: false,
        })
        .collect();
    Table { columns, levels: vec![TableLevel::fixed("Period", &label_refs)], charts, ..Table::default() }
}

/// The schedule by leaf (S2): a row a leaf the schedule worked, on the scheduled table's own levels and positions, so the
/// view colours each block's solids by when it was dug as it colours them by any field. Its start and finish, the month,
/// quarter and year it finished in as words (`2027-03`, `2027 Q1`, `2027`) and as a number counted from the schedule's
/// first (`Month number` 1 is the first month), and what each process did on it. A block's numbers are its leaves'
/// largest (the last of it dug), its start hour their smallest.
pub fn leaf_table(plan: &Plan, events: &[Event], line: &Timeline) -> Table {
    let mut rows: Vec<usize> = Vec::new();
    let mut at: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut span: Vec<(f64, f64)> = Vec::new();
    let mut done: Vec<Vec<Option<f64>>> = vec![Vec::new(); plan.processes.len()];
    for e in events {
        let task = &plan.tasks[e.task];
        // A blast unit's task is each of its leaves', its quantity theirs.
        for &(row, quantity) in &task.parts {
            let k = *at.entry(row).or_insert_with(|| {
                rows.push(row);
                span.push((f64::INFINITY, f64::NEG_INFINITY));
                for d in done.iter_mut() {
                    d.push(None);
                }
                rows.len() - 1
            });
            span[k] = (span[k].0.min(e.start), span[k].1.max(e.finish));
            let cell = &mut done[task.process][k];
            *cell = Some(cell.unwrap_or(0.0) + quantity);
        }
    }
    // Leaves in the table's order, as the tasks are.
    let mut first_rank: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for t in &plan.tasks {
        for &(row, _) in &t.parts {
            first_rank.entry(row).or_insert(t.rank);
        }
    }
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|&k| first_rank.get(&rows[k]).copied().unwrap_or(usize::MAX));
    let pick = |v: &[Option<f64>]| order.iter().map(|&k| v[k]).collect::<Vec<_>>();

    let mut columns = Vec::new();
    for (l, level) in plan.levels.iter().enumerate() {
        columns.push(TableColumn::text(level, order.iter().map(|&k| Some(plan.words[rows[k]][l].clone()).filter(|w| !w.is_empty())).collect()));
    }
    for grouping in &plan.groups.list {
        if plan.levels.iter().any(|l| l.eq_ignore_ascii_case(&grouping.name)) {
            continue;
        }
        columns.push(TableColumn::text(&grouping.name, order.iter().map(|&k| Some(grouping.words[rows[k]].clone()).filter(|w| !w.is_empty())).collect()));
    }
    let starts: Vec<Option<f64>> = span.iter().map(|s| Some(s.0)).collect();
    let finishes: Vec<Option<f64>> = span.iter().map(|s| Some(s.1)).collect();
    columns.push(TableColumn::text("Start", order.iter().map(|&k| Some(when(line.at(span[k].0)))).collect()));
    columns.push(TableColumn::text("Finish", order.iter().map(|&k| Some(when(line.at(span[k].1)))).collect()));
    columns.push(TableColumn::adding("Start hour", "h", FieldRule::Same(SameTotal::Smallest), pick(&starts)));
    columns.push(TableColumn::adding("Finish hour", "h", FieldRule::Same(SameTotal::Largest), pick(&finishes)));
    for kind in PeriodKind::ALL {
        let first = kind.start_of(line.start);
        // The day a leaf's last work was done on: a finish on a day's last moment is that day's, not the next.
        let day = |k: usize| line.at((span[k].1 - 1e-6).max(span[k].0)).date();
        let name = kind.title();
        columns.push(TableColumn::text(name, order.iter().map(|&k| Some(kind.label(kind.start_of(day(k))))).collect()));
        let number = |k: usize| {
            let (a, b) = (first, kind.start_of(day(k)));
            let months = (b.year() - a.year()) * 12 + b.month() as i32 - a.month() as i32;
            Some((months / kind.months() as i32 + 1) as f64)
        };
        columns.push(TableColumn::adding(&format!("{name} number"), "", FieldRule::Same(SameTotal::Largest), order.iter().map(|&k| number(k)).collect()));
    }
    for (p, values) in done.iter().enumerate() {
        columns.push(done_column(plan, p, pick(values)));
    }
    Table { columns, levels: plan.level_defs.clone(), ..Table::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Calendar;
    use crate::calendar::tests::{day, row};
    use crate::sequence::tests::{excavator_and_loader, run};
    use crate::tasks::plan_tasks;
    use crate::tasks::tests::{dig_processes, strip_table};
    use zd_core::ColumnValues;

    /// The hand-worked strip on one calendar of `hours` a day from 30 January 2027.
    fn hand_worked(hours: f64) -> (Plan, Fleet, Vec<Event>, Timeline, Vec<UnitClock>) {
        let table = strip_table(1, 5);
        let plan = plan_tasks(&table, &dig_processes()).unwrap();
        let fleet = excavator_and_loader();
        let cal = Calendar::new("", vec![row(day(2027, 1, 30), hours)]).unwrap();
        let clocks: Vec<UnitClock> = fleet.units.iter().map(|_| UnitClock::new(day(2027, 1, 30), &cal, &[], None, None, 1.0)).collect();
        let events = run(&table, &plan, &fleet, &clocks);
        (plan, fleet, events, Timeline { start: day(2027, 1, 30) }, clocks)
    }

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
        let (plan, fleet, events, line, clocks) = hand_worked(17.5);
        let months = period_table(&plan, &fleet, &events, &line, &clocks, PeriodKind::Month);
        assert_eq!(words(&months, "Period"), vec!["2027-01", "2027-02"]);
        assert_eq!(words(&months, "From"), vec!["2027-01-30", "2027-02-01"]);
        assert_eq!(words(&months, "To"), vec!["2027-01-31", "2027-02-28"]);
        // Clock times are kept to a billionth of an hour, so a split at an edge is exact to 1e-6 (BCM, t or h); the
        // pieces of each event add back to it exactly.
        let close = |got: Vec<f64>, want: &[f64]| got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(close(numbers(&months, "Done\\Waste dig"), &[35_000.0, 65_000.0]), "{:?}", numbers(&months, "Done\\Waste dig"));
        assert!(close(numbers(&months, "Done\\Coal dig"), &[12_500.0, 37_500.0]));
        assert!(close(numbers(&months, "Hours\\EX1"), &[35.0, 65.0]));
        assert!(close(numbers(&months, "Hours\\LD1"), &[25.0, 75.0]));
        // Both units are on the one calendar: January's two days are 35 operating hours, and February's to the end (the
        // last coal at 120 h) 85. The excavator worked 100 of its 120, the loader all 120.
        assert!(close(numbers(&months, "Operating\\EX1"), &[35.0, 85.0]), "{:?}", numbers(&months, "Operating\\EX1"));
        assert!(close(numbers(&months, "Operating\\LD1"), &[35.0, 85.0]));
        assert!((numbers(&months, "Done\\Waste dig").iter().sum::<f64>() - 100_000.0).abs() < 1e-9);
        let years = period_table(&plan, &fleet, &events, &line, &clocks, PeriodKind::Year);
        assert_eq!(words(&years, "Period"), vec!["2027"]);
        assert_eq!(numbers(&years, "Done\\Coal dig"), vec![50_000.0]);

        let log = event_log(&plan, &fleet, &events, &line);
        assert_eq!(log.rows(), 20);
        assert_eq!(numbers(&log, "Done\\Waste dig").iter().filter(|x| !x.is_nan()).sum::<f64>(), 100_000.0);
        // The last coal is done 120 h in: 35 h in January, then 17.5 h a day, so 85 h is 4 days and 15 h into Feb 5.
        assert_eq!(words(&log, "Finish").last().unwrap(), "2027-02-05 20:34");
        assert_eq!(words(&log, "Strip")[0], "1");
        // 20 operating hours waiting at 17.5 a day is 27.4 clock hours.
        assert!(words(&log, "Why")[7].contains("waited 27.4 h for a unit"), "{}", words(&log, "Why")[7]);
        assert_eq!(numbers(&log, "Hours").iter().sum::<f64>(), 200.0, "operating hours, not clock hours");
        // Its levels are written on it (decision 0129, workstream 3): who, what and where, the plan's own levels; when
        // and why are fields, or every event's start would be a position.
        assert_eq!(log.level_names(), vec!["Unit", "Process", "Strip", "Block", "Seam"]);
        assert_eq!(log.levels[0].positions, vec!["EX1", "LD1"]);
        assert!(["Start", "Finish", "Why"].iter().all(|c| log.column(c).is_some() && !log.is_level(c)));
        log.check().unwrap();
    }

    /// The same strip by leaf, January being the first 35 h: B1 U is done at 20 h and B2 U at 30 h (January, month 1);
    /// B1 L at 40 h, B2 L at 50 h and B5 L at 120 h (February, month 2). The leaves keep the table's levels and order, and each process's work on each.
    #[test]
    fn a_leaf_says_when_it_was_dug_on_the_table_s_own_levels() {
        let (plan, fleet, events, line, clocks) = hand_worked(17.5);
        let leaves = leaf_table(&plan, &events, &line);
        assert_eq!(leaves.rows(), 10);
        assert_eq!(leaves.level_names(), vec!["Strip", "Block", "Seam"]);
        assert!(leaves.levels[2].fixed, "the seam keeps its Fixed list");
        assert_eq!(words(&leaves, "Block")[..3], ["B1", "B1", "B2"]);
        assert_eq!(words(&leaves, "Seam")[..2], ["U", "L"]);
        assert!((numbers(&leaves, "Finish hour")[0] - 20.0 * 24.0 / 17.5).abs() < 1e-9, "20 operating hours in, as clock hours");
        assert_eq!(words(&leaves, "Month"), ["2027-01", "2027-02", "2027-01", "2027-02", "2027-02", "2027-02", "2027-02", "2027-02", "2027-02", "2027-02"]);
        assert_eq!(numbers(&leaves, "Month number")[9], 2.0);
        assert_eq!(numbers(&leaves, "Quarter number")[9], 1.0);
        assert_eq!(numbers(&leaves, "Done\\Coal dig"), vec![5_000.0; 10]);
        let months = period_table(&plan, &fleet, &events, &line, &clocks, PeriodKind::Month);
        assert_eq!(months.charts.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Waste dig", "Coal dig"]);
        assert!(months.charts.iter().all(|c| c.check().is_ok()));
    }

    /// Each grouping is a column of words after the levels in the event log and by leaf (0122, D2c): on one strip of five
    /// blocks, every 2 makes B1-B2, B1-B2, B3-B4, B3-B4, B5 down the blocks, and the Area range puts all ten leaves in North.
    #[test]
    fn the_run_s_tables_carry_each_grouping_as_a_column() {
        use crate::groups::{Places, group_rows_from_table, work_out};
        use crate::inputs::tests::{table, text};
        let t = strip_table(1, 5);
        let rows = group_rows_from_table(&table(vec![
            text("grouping", &["Area", "Mining group"]),
            text("group", &["North", ""]),
            text("how", &["range", "every"]),
            text("value", &["strip: 1", "2"]),
        ]))
        .unwrap();
        let groups = work_out(&t, &rows, &Places::default()).unwrap();
        let plan = crate::tasks::plan_tasks_setup(&t, &dig_processes(), &crate::deps::default_rules(), &groups, &crate::params::Params::default()).unwrap();
        let fleet = excavator_and_loader();
        let cal = Calendar::new("", vec![row(day(2027, 1, 30), 24.0)]).unwrap();
        let clocks: Vec<UnitClock> = fleet.units.iter().map(|_| UnitClock::new(day(2027, 1, 30), &cal, &[], None, None, 1.0)).collect();
        let events = run(&t, &plan, &fleet, &clocks);
        let line = Timeline { start: day(2027, 1, 30) };
        let leaves = leaf_table(&plan, &events, &line);
        assert_eq!(words(&leaves, "Area"), vec!["North"; 10]);
        let by_block: Vec<(String, String)> = words(&leaves, "Block").into_iter().zip(words(&leaves, "Mining group")).collect();
        for (block, group) in &by_block {
            let want = match block.as_str() {
                "B1" | "B2" => "B1-B2",
                "B3" | "B4" => "B3-B4",
                _ => "B5",
            };
            assert_eq!(group, want, "{block}");
        }
        let log = event_log(&plan, &fleet, &events, &line);
        let at = |name: &str| log.columns.iter().position(|c| c.name == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(at("Seam") < at("Area") && at("Area") < at("Mining group") && at("Mining group") < at(r"Done\Waste dig"), "the groupings come after the levels");
        for (block, group) in words(&log, "Block").into_iter().zip(words(&log, "Mining group")) {
            assert_eq!(group, by_block.iter().find(|(b, _)| *b == block).unwrap().1, "{block}");
        }
    }
}
