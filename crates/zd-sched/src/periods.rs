//! The output schedule, the record of a schedule (decision 0100, decision 4; one a scenario since 0130, S3), and the
//! periods cut from it whenever shown, without a rerun.
//!
//! The event log is a row a unit working a task: the unit, the process, the leaf's word at each level, what it did (a
//! `Done\<process>` column a process, in that field's unit, adding up), its operating hours and rate, when it started and
//! finished, and why it started then. A period is cut from it when shown ([`cut`]): what each process did, each unit's
//! hours worked and its operating hours to the schedule's end, a task split across a period's edge by its unit's
//! operating hours either side. Both add back to the table's totals. Times are clock hours from the schedule's start
//! (0120). Periods are months, quarters and years, or any a scenario is reported by, each a list of its own
//! ([`grain_edges`], 0154).

use chrono::{Datelike, Duration, NaiveDate};
use zd_core::{FieldRule, Table, TableColumn, TableLevel};

use crate::calendar::{Timeline, UnitClock, when};
use crate::inputs::Fleet;
use crate::deps::Lag;
use crate::sequence::{Event, Release, Why};
use crate::setup::Prepared;
use crate::tasks::Plan;
use crate::trucks::{TaskTrucks, TruckRun};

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
        Why::NextDump if e.stood > 0.0 => format!("the same task, its last dump full; {:.1} h with nowhere to tip", e.stood),
        Why::NextDump => "the same task, its last dump full".into(),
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

/// The names an output keeps for its own columns, whichever of them a run writes: a level or grouping of the scheduled
/// table called one of these is written as [`level_column`] says.
const OWN_COLUMNS: [&str; 31] = [
    "Unit", "Process", "Hours", "Rate", "Rates row", "Start", "Finish", "Start hour", "Finish hour", "Why", "Path", "Path group", "Path label",
    OPERATING_START, OPERATING_FINISH, "Cycle time", "Cycles row", "Waste line",
    crate::trucks::FLEET, crate::trucks::PLACE, crate::trucks::WANTED, crate::trucks::HOURS, crate::trucks::WAITED, crate::trucks::CYCLE_BY,
    crate::trucks::IN_LINE, crate::trucks::NEEDED, crate::trucks::NEEDED_HOUR,
    crate::dumps::DUMP_TO, crate::dumps::DUMP_ROW, crate::dumps::LOOSE, crate::dumps::STOOD,
];

const LEVEL_MARK: &str = " (level)";

fn is_own(name: &str) -> bool {
    OWN_COLUMNS.iter().any(|o| o.eq_ignore_ascii_case(name.trim()))
}

/// The output's column for a level or grouping of the scheduled table: its own name, or `Unit (level)` where the output
/// has a column of that name itself, so a table may call its levels anything.
pub fn level_column(level: &str) -> String {
    if is_own(level) { format!("{level}{LEVEL_MARK}") } else { level.to_string() }
}

/// The level or grouping an output's column is of: [`level_column`] the other way.
pub fn level_said(column: &str) -> &str {
    column.strip_suffix(LEVEL_MARK).filter(|l| is_own(l)).unwrap_or(column)
}

/// A level's column in an output, one written before levels were marked among them.
pub fn level_column_in(log: &Table, level: &str) -> String {
    let marked = level_column(level);
    if log.column(&marked).is_some() { marked } else { level.to_string() }
}

/// The event log: a row an event, in the order placed.
pub fn event_log(plan: &Plan, fleet: &Fleet, events: &[Event], line: &Timeline) -> Table {
    let n = events.len();
    let mut columns = vec![
        TableColumn::text("Unit", events.iter().map(|e| Some(fleet.units[e.unit].name.clone())).collect()),
        TableColumn::text("Process", events.iter().map(|e| Some(plan.processes[plan.tasks[e.task].process].name.clone())).collect()),
    ];
    for (k, level) in plan.levels.iter().enumerate() {
        columns.push(TableColumn::text(&level_column(level), events.iter().map(|e| Some(plan.level_word(e.task, k)).filter(|w| !w.is_empty())).collect()));
    }
    // Each grouping a column of words after the levels (0122), so the event log groups and filters by Area as by strip.
    for (g, grouping) in plan.groups.list.iter().enumerate() {
        if plan.levels.iter().any(|l| l.eq_ignore_ascii_case(&grouping.name)) {
            continue;
        }
        columns.push(TableColumn::text(&level_column(&grouping.name), events.iter().map(|e| Some(plan.group_word(e.task, g)).filter(|w| !w.is_empty())).collect()));
    }
    for p in 0..plan.processes.len() {
        let values = events.iter().map(|e| (plan.tasks[e.task].process == p).then_some(e.quantity)).collect();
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
    // The seam is the scheduled table's, whatever it's called (decision 0159).
    let seam = |name: &str| plan.level_defs.iter().find(|l| l.name == name).and_then(|l| l.seam);
    let levels = columns.iter().take_while(|c| !c.name.contains('\\')).map(|c| TableLevel { seam: seam(&c.name), ..TableLevel::new(&c.name) }).collect();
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

/// How fine a reporting period is (decision 0130, S3; 0125, point 3), finest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grain {
    Shift,
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

impl Grain {
    pub const ALL: [Grain; 6] = [Grain::Shift, Grain::Day, Grain::Week, Grain::Month, Grain::Quarter, Grain::Year];

    /// As a run cut into them is called: `by day`.
    pub fn by(self) -> &'static str {
        match self {
            Grain::Shift => "by shift",
            Grain::Day => "by day",
            Grain::Week => "by week",
            Grain::Month => "by month",
            Grain::Quarter => "by quarter",
            Grain::Year => "by year",
        }
    }

    /// Whether its periods may stop before the schedule does: a month, quarter or year runs all of it.
    pub fn may_stop(self) -> bool {
        matches!(self, Grain::Shift | Grain::Day | Grain::Week)
    }

    /// A planner's word for it, one or many: `shift`, `days`, `Month`.
    pub fn read(word: &str) -> Option<Grain> {
        let w = word.trim().to_lowercase();
        let w = w.strip_suffix('s').unwrap_or(&w);
        Some(match w {
            "shift" => Grain::Shift,
            "day" => Grain::Day,
            "week" => Grain::Week,
            "month" => Grain::Month,
            "quarter" => Grain::Quarter,
            "year" => Grain::Year,
            _ => return None,
        })
    }

    pub fn word(self) -> &'static str {
        match self {
            Grain::Shift => "shift",
            Grain::Day => "day",
            Grain::Week => "week",
            Grain::Month => "month",
            Grain::Quarter => "quarter",
            Grain::Year => "year",
        }
    }

    fn kind(self) -> Option<PeriodKind> {
        match self {
            Grain::Month => Some(PeriodKind::Month),
            Grain::Quarter => Some(PeriodKind::Quarter),
            Grain::Year => Some(PeriodKind::Year),
            _ => None,
        }
    }
}

impl From<PeriodKind> for Grain {
    fn from(k: PeriodKind) -> Grain {
        match k {
            PeriodKind::Month => Grain::Month,
            PeriodKind::Quarter => Grain::Quarter,
            PeriodKind::Year => Grain::Year,
        }
    }
}

/// How far a row of reporting periods runs: to a date, or a time after the schedule's start (`6 months`, `2 years`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Until {
    Date(NaiveDate),
    After(u32, Grain),
}

impl Until {
    /// As a table says it: `6 months`, `2027-07-01`.
    pub fn words(self) -> String {
        match self {
            Until::Date(d) => d.to_string(),
            Until::After(n, g) => format!("{n} {}{}", g.word(), if n == 1 { "" } else { "s" }),
        }
    }

    fn hours(self, line: &Timeline) -> f64 {
        match self {
            Until::Date(d) => line.hours_at(d),
            Until::After(n, g) => line.hours_at(add(line.start, n, g)),
        }
    }
}

/// A period a scenario is reported by (decision 0154): its grain, its length (a shift's hours, else how many of the grain
/// make one period: 2 weeks a fortnight) and how far it runs, where that's short of the schedule's end. A run is cut
/// into each on its own ([`grain_edges`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReportingRow {
    pub grain: Grain,
    pub length: f64,
    pub to: Option<Until>,
}

/// The columns of a reporting periods table, in order.
pub const REPORTING_COLUMNS: [&str; 3] = ["period", "length", "to"];

/// A period as it's first ticked: 12-hour shifts, days and weeks for the first 6 months, the rest over the whole schedule.
pub fn usual_row(grain: Grain) -> ReportingRow {
    ReportingRow { grain, length: if grain == Grain::Shift { 12.0 } else { 1.0 }, to: grain.may_stop().then_some(Until::After(6, Grain::Month)) }
}

/// What a scenario with no table of its own is reported by: days for the first 6 months, months and years.
pub fn default_reporting() -> Vec<ReportingRow> {
    [Grain::Day, Grain::Month, Grain::Year].map(usual_row).to_vec()
}

/// The default rows as a table's words: period, length, to.
pub fn default_reporting_words() -> Vec<[&'static str; 3]> {
    vec![["day", "", "6 months"], ["month", "", ""], ["year", "", ""]]
}

/// What the blender and a case's product go by unless told otherwise: months for five years, then years, as a plan that
/// far off isn't blended a month at a time.
pub fn months_then_years() -> Vec<ReportingRow> {
    vec![ReportingRow { to: Some(Until::After(5, Grain::Year)), ..usual_row(Grain::Month) }, usual_row(Grain::Year)]
}

/// A reporting periods table read: a row a period it's reported by, finest first. A row with no period is passed over, and
/// so is how far a month, quarter or year runs: each runs the whole schedule (a table from before 0154 may say).
pub fn reporting_from_table(table: &Table) -> Result<Vec<ReportingRow>, String> {
    let period = crate::inputs::words_or_empty(table, "period");
    let length = crate::inputs::words_or_empty(table, "length");
    let to = crate::inputs::words_or_empty(table, "to");
    let mut rows = Vec::new();
    for r in 0..table.rows() {
        let word = period[r].trim();
        if word.is_empty() {
            continue;
        }
        let row = r + 1;
        let grain = Grain::read(word).ok_or_else(|| format!("reporting periods row {row}: {word:?} isn't shift, day, week, month, quarter or year"))?;
        let given = length[r].trim().trim_end_matches('h').trim();
        let length = match given {
            "" => if grain == Grain::Shift { 12.0 } else { 1.0 },
            w => w.parse::<f64>().ok().filter(|x| *x > 0.0).ok_or_else(|| format!("reporting periods row {row}: its length {w:?} isn't a number above zero"))?,
        };
        if grain == Grain::Shift && (length > 24.0 || (24.0 / length).fract().abs() > 1e-9) {
            return Err(format!("reporting periods row {row}: a shift of {length} h doesn't fit a day evenly: 6, 8, 12 or 24 h"));
        }
        if grain.kind().is_some() && length != 1.0 {
            return Err(format!("reporting periods row {row}: a {} has no length: use month, quarter or year", grain.word()));
        }
        if matches!(grain, Grain::Day | Grain::Week) && length.fract() != 0.0 {
            return Err(format!("reporting periods row {row}: a length of {length} {}s isn't a whole number", grain.word()));
        }
        let to = match to[r].trim() {
            _ if !grain.may_stop() => None,
            "" => None,
            w => Some(until(w).ok_or_else(|| format!("reporting periods row {row}: to {w:?} isn't a date like 2027-07-01 or a time after the start like 6 months"))?),
        };
        if rows.iter().any(|x: &ReportingRow| x.grain == grain) {
            return Err(format!("reporting periods row {row}: {} is there already, and each is there once", grain.word()));
        }
        rows.push(ReportingRow { grain, length, to });
    }
    rows.sort_by_key(|r| r.grain);
    if rows.is_empty() {
        return Err("the reporting periods table has no rows: tick a period".into());
    }
    Ok(rows)
}

fn until(w: &str) -> Option<Until> {
    if let Ok(d) = NaiveDate::parse_from_str(w, "%Y-%m-%d") {
        return Some(Until::Date(d));
    }
    let (n, unit) = w.split_once(' ')?;
    let n: u32 = n.trim().parse().ok()?;
    let g = Grain::read(unit)?;
    (g != Grain::Shift && g != Grain::Quarter).then_some(Until::After(n, g))
}

/// The periods a set of rows cuts a schedule into, from its start to its end: each period's first clock hour, its name
/// and when it runs from and to, as a planner reads them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PeriodEdges {
    pub edges: Vec<f64>,
    pub labels: Vec<String>,
    pub from: Vec<String>,
    pub to: Vec<String>,
    /// The clock hour each ends at.
    pub ends: Vec<f64>,
}

fn add(d: NaiveDate, n: u32, g: Grain) -> NaiveDate {
    match g {
        Grain::Day => d + Duration::days(i64::from(n)),
        Grain::Week => d + Duration::weeks(i64::from(n)),
        Grain::Month => d.checked_add_months(chrono::Months::new(n)).expect("a date in range"),
        Grain::Quarter => d.checked_add_months(chrono::Months::new(3 * n)).expect("a date in range"),
        Grain::Year => d.checked_add_months(chrono::Months::new(12 * n)).expect("a date in range"),
        Grain::Shift => d,
    }
}

/// The next edge of a row's periods after clock hour `t`.
fn next_edge(row: &ReportingRow, line: &Timeline, t: f64) -> f64 {
    let day = line.at(t).date();
    match row.grain {
        // Shifts change at 6 am and on every `length` hours from there (6 pm for 12-hour shifts).
        Grain::Shift => {
            let base = line.hours_at(day) + 6.0 - 24.0;
            let k = ((t - base) / row.length).floor() + 1.0;
            base + k * row.length
        }
        Grain::Day => line.hours_at(day) + 24.0 * row.length,
        // Weeks start on a Monday, `length` of them a period counted from the first.
        Grain::Week => {
            // The Monday may be before the start, so counted back from the day itself.
            let into = f64::from(day.weekday().num_days_from_monday());
            line.hours_at(day) + 24.0 * (7.0 * row.length - into)
        }
        g => {
            let kind = g.kind().expect("a month, quarter or year");
            line.hours_at(kind.next(kind.start_of(day)))
        }
    }
}

fn label(row: &ReportingRow, line: &Timeline, t: f64) -> String {
    let at = line.at(t);
    match row.grain {
        Grain::Shift => when(at),
        Grain::Day => at.date().to_string(),
        Grain::Week => {
            let w = at.date().iso_week();
            format!("{}-W{:02}", w.year(), w.week())
        }
        g => g.kind().expect("a month, quarter or year").label(at.date()),
    }
}

/// The periods `rows` cut a schedule starting `line.start` and ending `end` clock hours in into. A row runs from where
/// the one above stopped to its `to`, its first period cut short to its grain's next edge (a month starting on the 30th
/// runs two days); the last row, or one past its `to` with none below, runs to the end.
pub fn period_edges(rows: &[ReportingRow], line: &Timeline, end: f64) -> PeriodEdges {
    let mut out = PeriodEdges::default();
    let mut t = 0.0;
    for (i, row) in rows.iter().enumerate() {
        let last = i + 1 == rows.len();
        let limit = match row.to {
            _ if last => f64::INFINITY,
            None => f64::INFINITY,
            Some(to) => to.hours(line),
        };
        while t < limit && (t < end || out.edges.is_empty()) {
            let next = next_edge(row, line, t).min(limit);
            out.edges.push(t);
            out.ends.push(next);
            out.labels.push(label(row, line, t));
            let at = line.at(t);
            out.from.push(if row.grain == Grain::Shift { when(at) } else { at.date().to_string() });
            out.to.push(if row.grain == Grain::Shift { when(line.at(next)) } else { (line.at(next).date() - Duration::days(1)).to_string() });
            t = next;
        }
        if t >= end && !out.edges.is_empty() {
            break;
        }
    }
    out
}

/// The periods one of a scenario's reporting periods cuts a schedule into: from its start to the end, or to where the row
/// stops if that's first, the last of them whole.
pub fn grain_edges(row: &ReportingRow, line: &Timeline, end: f64) -> PeriodEdges {
    let stop = row.to.map_or(end, |to| to.hours(line).min(end));
    period_edges(&[ReportingRow { to: None, ..*row }], line, stop)
}

/// A month, quarter or year from the start to the end.
pub fn kind_edges(kind: PeriodKind, line: &Timeline, end: f64) -> PeriodEdges {
    period_edges(&[ReportingRow { grain: kind.into(), length: 1.0, to: None }], line, end)
}

/// The output's tasks as columns of numbers, a row a task: its unit, process and leaf (indices), its start and finish
/// in clock hours, what it did in its process's unit and its hours worked.
#[derive(Debug, Clone, Copy)]
pub struct TaskSpans<'a> {
    pub unit: &'a [u32],
    pub process: &'a [u32],
    pub leaf: &'a [u32],
    pub start: &'a [f64],
    pub finish: &'a [f64],
    pub done: &'a [f64],
    pub hours: &'a [f64],
    /// The trucks they were loaded into (0136), if any: one kept waiting for them is split by the hours it was dug.
    pub trucks: Option<crate::trucks::TaskTrucks<'a>>,
}

impl TaskSpans<'_> {
    /// The hours a task was dug between two clock hours in it: its unit's operating hours, less those it waited for trucks;
    /// clock hours where its unit's clock wasn't kept.
    fn dug(&self, clocks: &[Option<UnitClock>], r: usize, a: f64, b: f64) -> f64 {
        match clocks.get(self.unit[r] as usize).and_then(Option::as_ref) {
            Some(c) => self.trucks.and_then(|t| t.dug(r, c, a, b)).unwrap_or_else(|| c.op_at(b) - c.op_at(a)),
            None => b - a,
        }
    }
}

/// The output cut into periods: what each process did in each period (`done[process][period]`), each unit's hours
/// worked and operating hours in it, and how many leaves were finished in it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cut {
    pub done: Vec<Vec<f64>>,
    pub worked: Vec<Vec<f64>>,
    pub operating: Vec<Vec<f64>>,
    pub dug: Vec<usize>,
}

/// A run's tasks as columns, before it's kept as an output.
#[derive(Debug, Clone, Default)]
pub struct RunColumns {
    pub unit: Vec<u32>,
    pub process: Vec<u32>,
    /// Each task's row of the scheduled table.
    pub leaf: Vec<u32>,
    pub start: Vec<f64>,
    pub finish: Vec<f64>,
    pub done: Vec<f64>,
    pub hours: Vec<f64>,
    fleet: Vec<Option<usize>>,
    place: Vec<usize>,
    wanted: Vec<f64>,
}

impl RunColumns {
    pub fn new(ready: &Prepared, events: &[Event]) -> RunColumns {
        let plan = &*ready.plan;
        let of = |f: &dyn Fn(&Event) -> usize| events.iter().map(|e| f(e) as u32).collect::<Vec<u32>>();
        let hours = |f: &dyn Fn(&Event) -> f64| events.iter().map(f).collect::<Vec<f64>>();
        RunColumns {
            unit: of(&|e| e.unit),
            process: of(&|e| plan.tasks[e.task].process),
            leaf: of(&|e| plan.tasks[e.task].row),
            start: hours(&|e| e.start),
            finish: hours(&|e| e.finish),
            done: hours(&|e| e.quantity),
            hours: hours(&|e| e.worked),
            fleet: events.iter().map(|e| e.haul.map(|h| h.fleet)).collect(),
            place: events.iter().map(|e| e.haul.map_or(0, |h| h.place)).collect(),
            wanted: hours(&|e| e.haul.map_or(0.0, |h| h.trucks)),
        }
    }

    /// To cut by period, with the trucks it was held to where they limited it.
    pub fn spans<'a>(&'a self, trucks: Option<&'a TruckRun>) -> TaskSpans<'a> {
        let trucks = trucks.map(|run| TaskTrucks { run, fleet: &self.fleet, place: &self.place, wanted: &self.wanted });
        TaskSpans { unit: &self.unit, process: &self.process, leaf: &self.leaf, start: &self.start, finish: &self.finish, done: &self.done, hours: &self.hours, trucks }
    }
}

/// A run cut into periods before it's kept as an output: as [`cut`] cuts the output, with the trucks it was held to where
/// they limited it.
pub fn cut_run(ready: &Prepared, events: &[Event], trucks: Option<&TruckRun>, edges: &[f64], end: f64) -> Cut {
    let clocks: Vec<_> = ready.clocks.iter().cloned().map(Some).collect();
    cut(RunColumns::new(ready, events).spans(trucks), ready.plan.processes.len(), clocks.len(), edges, end, &clocks)
}

/// Cuts the tasks at the periods' edges (0125, point 2; 0130, S3): a task across an edge is shared by its unit's
/// operating hours either side, less any it waited for trucks (0136), so dated downtime takes its share and the pieces add back to the task exactly. A unit
/// with no clock kept (an output from before clocks were kept) shares by clock hours. Each unit's operating hours run
/// to the schedule's end. A leaf is finished in the period its last task ends in, a finish on an edge the earlier one's.
pub fn cut(tasks: TaskSpans<'_>, processes: usize, units: usize, edges: &[f64], end: f64, clocks: &[Option<UnitClock>]) -> Cut {
    let periods = edges.len();
    let mut done = vec![vec![0.0; periods]; processes];
    let mut worked = vec![vec![0.0; periods]; units];
    let clock = |u: usize| clocks.get(u).and_then(Option::as_ref);
    let mut last_finish: Vec<f64> = Vec::new();
    for r in 0..tasks.start.len() {
        let (u, p) = (tasks.unit[r] as usize, tasks.process[r] as usize);
        let (start, finish) = (tasks.start[r], tasks.finish[r]);
        let leaf = tasks.leaf[r] as usize;
        if leaf >= last_finish.len() {
            last_finish.resize(leaf + 1, f64::NEG_INFINITY);
        }
        last_finish[leaf] = last_finish[leaf].max(finish);
        if periods == 0 || p >= processes {
            continue;
        }
        let span = tasks.dug(clocks, r, start, finish);
        let mut k = edges.partition_point(|x| *x <= start).max(1) - 1;
        if span <= 0.0 {
            done[p][k] += tasks.done[r];
            continue;
        }
        while k < periods && edges[k] < finish {
            let to = if k + 1 < periods { edges[k + 1] } else { f64::INFINITY };
            let (a, b) = (start.max(edges[k]), finish.min(to));
            let overlap = if b > a { tasks.dug(clocks, r, a, b) } else { 0.0 };
            if overlap > 0.0 {
                done[p][k] += tasks.done[r] * overlap / span;
                if u < units {
                    worked[u][k] += tasks.hours[r] * overlap / span;
                }
            }
            k += 1;
        }
    }
    let operating = (0..units)
        .map(|u| {
            (0..periods)
                .map(|k| match clock(u) {
                    Some(c) => {
                        let to = if k + 1 < periods { edges[k + 1].min(end) } else { end };
                        (c.op_at(to) - c.op_at(edges[k])).max(0.0)
                    }
                    None => 0.0,
                })
                .collect()
        })
        .collect();
    let mut dug = vec![0; periods];
    for f in last_finish.into_iter().filter(|f| f.is_finite()) {
        if periods > 0 {
            dug[edges.partition_point(|x| *x < f).max(1) - 1] += 1;
        }
    }
    Cut { done, worked, operating, dug }
}

/// Each unit's operating hours walking deadheads in each period (0141), `[unit][period]`: a walk, its unit and the clock
/// hours it was from and to, shared across an edge as a task is, so its pieces add back to it.
pub fn deadhead_hours(walks: &[(usize, f64, f64)], units: usize, edges: &[f64], clocks: &[Option<UnitClock>]) -> Vec<Vec<f64>> {
    let mut out = vec![vec![0.0; edges.len()]; units];
    for &(u, start, finish) in walks.iter().filter(|w| w.0 < units) {
        for (k, &edge) in edges.iter().enumerate() {
            let (a, b) = (if k == 0 { start } else { start.max(edge) }, edges.get(k + 1).map_or(finish, |to| finish.min(*to)));
            if b > a {
                out[u][k] += clocks.get(u).and_then(Option::as_ref).map_or(b - a, |c| c.op_at(b) - c.op_at(a));
            }
        }
    }
    out
}

/// The part of each task dug in each period, a task across an edge split by its unit's operating hours: `to` is given the
/// task, the period and the part, for the tasks `takes` keeps.
pub fn each_share(tasks: TaskSpans<'_>, edges: &[f64], clocks: &[Option<UnitClock>], takes: impl Fn(usize) -> bool, mut to: impl FnMut(usize, usize, f64)) {
    let periods = edges.len();
    if periods == 0 {
        return;
    }
    for r in (0..tasks.start.len()).filter(|r| takes(*r)) {
        let (start, finish) = (tasks.start[r], tasks.finish[r]);
        let span = tasks.dug(clocks, r, start, finish);
        let mut k = edges.partition_point(|x| *x <= start).max(1) - 1;
        if span <= 0.0 {
            to(r, k, 1.0);
            continue;
        }
        while k < periods && edges[k] < finish {
            let end = if k + 1 < periods { edges[k + 1] } else { f64::INFINITY };
            let (a, b) = (start.max(edges[k]), finish.min(end));
            let overlap = if b > a { tasks.dug(clocks, r, a, b) } else { 0.0 };
            if overlap > 0.0 {
                to(r, k, overlap / span);
            }
            k += 1;
        }
    }
}

/// Amounts each task carries (`amounts[set][task]`, a reporting field's parts, 0130 S4) cut into periods as [`cut`] cuts
/// what it dug: a task across an edge shared by its unit's operating hours either side. `amounts[set][period]` back.
pub fn cut_amounts(tasks: TaskSpans<'_>, amounts: &[Vec<f64>], edges: &[f64], clocks: &[Option<UnitClock>]) -> Vec<Vec<f64>> {
    let mut out = vec![vec![0.0; edges.len()]; amounts.len()];
    each_share(tasks, edges, clocks, |r| amounts.iter().any(|a| a[r] != 0.0), |r, k, share| {
        for (o, a) in out.iter_mut().zip(amounts) {
            o[k] += a[r] * share;
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{Calendar, Downtime};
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

    /// The tasks as the output keeps them, a column each, for [`cut`].
    struct Spans {
        unit: Vec<u32>,
        process: Vec<u32>,
        leaf: Vec<u32>,
        start: Vec<f64>,
        finish: Vec<f64>,
        done: Vec<f64>,
        hours: Vec<f64>,
    }

    impl Spans {
        fn of(plan: &Plan, events: &[Event]) -> Spans {
            let leaf = |e: &Event| plan.tasks[e.task].parts.iter().map(|(l, _)| *l).max().unwrap_or(0) as u32;
            Spans {
                unit: events.iter().map(|e| e.unit as u32).collect(),
                process: events.iter().map(|e| plan.tasks[e.task].process as u32).collect(),
                leaf: events.iter().map(leaf).collect(),
                start: events.iter().map(|e| e.start).collect(),
                finish: events.iter().map(|e| e.finish).collect(),
                done: events.iter().map(|e| e.quantity).collect(),
                hours: events.iter().map(|e| e.hours()).collect(),
            }
        }

        fn spans(&self) -> TaskSpans<'_> {
            TaskSpans { unit: &self.unit, process: &self.process, leaf: &self.leaf, start: &self.start, finish: &self.finish, done: &self.done, hours: &self.hours, trucks: None }
        }
    }

    fn end_of(events: &[Event]) -> f64 {
        events.iter().map(|e| e.finish).fold(0.0, f64::max)
    }

    /// The hand-worked strip from 30 January at 17.5 hours a day: January holds the first 35 hours. By then the
    /// excavator has dug B1 U, B2 U and B1 L whole and half of B2 L (30–40 h): 35,000 BCM. The loader has loaded B1 U
    /// and B2 U whole and half of B1 L (30–40 h): 12,500 t. February has the rest: 65,000 BCM and 37,500 t. The same
    /// figures the by-month table gave before S3, now cut from the output when shown.
    #[test]
    fn a_month_s_edge_splits_an_event_by_its_hours_either_side() {
        let (plan, fleet, events, line, clocks) = hand_worked(17.5);
        let end = end_of(&events);
        let months = kind_edges(PeriodKind::Month, &line, end);
        assert_eq!(months.labels, vec!["2027-01", "2027-02"]);
        assert_eq!(months.from, vec!["2027-01-30", "2027-02-01"]);
        assert_eq!(months.to, vec!["2027-01-31", "2027-02-28"]);
        assert_eq!(months.edges, vec![0.0, 48.0]);
        let kept: Vec<Option<UnitClock>> = clocks.iter().cloned().map(Some).collect();
        let s = Spans::of(&plan, &events);
        let cut_months = cut(s.spans(), plan.processes.len(), fleet.units.len(), &months.edges, end, &kept);
        // Clock times are kept to a billionth of an hour, so a split at an edge is exact to 1e-6 (BCM, t or h); the
        // pieces of each event add back to it exactly.
        let close = |got: &[f64], want: &[f64]| got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(close(&cut_months.done[0], &[35_000.0, 65_000.0]), "{:?}", cut_months.done[0]);
        assert!(close(&cut_months.done[1], &[12_500.0, 37_500.0]));
        assert!(close(&cut_months.worked[0], &[35.0, 65.0]));
        assert!(close(&cut_months.worked[1], &[25.0, 75.0]));
        // Both units are on the one calendar: January's two days are 35 operating hours, and February's to the end (the
        // last coal at 120 h) 85. The excavator worked 100 of its 120, the loader all 120.
        assert!(close(&cut_months.operating[0], &[35.0, 85.0]), "{:?}", cut_months.operating[0]);
        assert!(close(&cut_months.operating[1], &[35.0, 85.0]));
        assert!((cut_months.done[0].iter().sum::<f64>() - 100_000.0).abs() < 1e-9);
        // B1 U is done at 20 h and B2 U at 30 h (January); the other eight leaves in February.
        assert_eq!(cut_months.dug, vec![2, 8]);
        let years = kind_edges(PeriodKind::Year, &line, end);
        assert_eq!(years.labels, vec!["2027"]);
        let cut_years = cut(s.spans(), plan.processes.len(), fleet.units.len(), &years.edges, end, &kept);
        assert_eq!(cut_years.done[1], vec![50_000.0]);
        // With no clocks kept, a task is shared by clock hours: January's 48 clock hours of the excavator's 35 operating
        // hours worth of B2 L split otherwise, but the totals still add back.
        let none = cut(s.spans(), plan.processes.len(), fleet.units.len(), &months.edges, end, &[]);
        assert!((none.done[0].iter().sum::<f64>() - 100_000.0).abs() < 1e-9);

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

    /// Each period a scenario is reported by is its own list over the run (0154). On ten years from 30 January 2027: 181
    /// days to 30 July; 121 months, January 2027 cut short and January 2037 with them; 11 calendar years.
    #[test]
    fn each_reporting_period_cuts_the_whole_run_on_its_own() {
        let line = Timeline { start: day(2027, 1, 30) };
        let end = line.hours_at(day(2037, 1, 30));
        let of: Vec<PeriodEdges> = default_reporting().iter().map(|r| grain_edges(r, &line, end)).collect();
        assert_eq!(of.iter().map(|p| p.labels.len()).collect::<Vec<_>>(), [181, 121, 11]);
        assert_eq!((of[0].labels[0].as_str(), of[0].to.last().unwrap().as_str()), ("2027-01-30", "2027-07-29"));
        assert_eq!(of[0].ends.last(), Some(&line.hours_at(day(2027, 7, 30))));
        assert!(of[1..].iter().all(|p| *p.ends.last().unwrap() >= end));
        assert_eq!((of[1].from[1].as_str(), of[2].labels[10].as_str()), ("2027-02-01", "2037"));
        // Shifts to the same day: the first 6 hours to 6 am, then two a day, the last of them whole, on to 6 am.
        let shifts = grain_edges(&usual_row(Grain::Shift), &line, end);
        assert_eq!(shifts.labels.len(), 1 + 2 * 181);
        assert_eq!(shifts.labels[..3], ["2027-01-30 00:00", "2027-01-30 06:00", "2027-01-30 18:00"]);
        assert_eq!(shifts.ends.last(), Some(&(line.hours_at(day(2027, 7, 30)) + 6.0)));
        // A run done before they stop has none after it.
        assert_eq!(grain_edges(&usual_row(Grain::Day), &line, 60.0).labels, ["2027-01-30", "2027-01-31", "2027-02-01"]);
        // Months for five years then years, as the blender goes by: 2027-01 to 2032-01, cut at 30 January, then 2032 to 2037.
        let blend = period_edges(&months_then_years(), &line, end);
        assert_eq!((blend.labels.len(), blend.labels[61].as_str(), blend.from[61].as_str()), (61 + 6, "2032", "2032-01-30"));
    }

    /// A task across a shift change is split by its unit's operating hours either side, downtime taking its share: a
    /// unit on 24 h days, down 3-9 am on 1 March (6 of its 24 hours lost, spread over the day), works a 30-hour task
    /// from midnight. The 00:00-06:00 piece is 6 clock hours of 18 operating hours a day, 4.5 h; the 06:00-18:00
    /// shift 9 h; then 18:00 to 06:00 4.5 h of the 1st and 6 h of the 2nd... until the work is done.
    #[test]
    fn a_task_across_a_shift_change_splits_by_operating_hours() {
        let cal = Calendar::new("", vec![row(day(2027, 3, 1), 24.0)]).unwrap();
        let down = Downtime { who: String::new(), from: day(2027, 3, 1), to: day(2027, 3, 1), hours: Some(6.0), reason: "service".into() };
        let clock = UnitClock::new(day(2027, 3, 1), &cal, &[&down], None, None, 1.0);
        let finish = clock.time_after(0.0, 30.0).unwrap();
        assert!((finish - 36.0).abs() < 1e-9, "18 h on the 1st, then 12 more: {finish}");
        let line = Timeline { start: day(2027, 3, 1) };
        let shifts = period_edges(&[ReportingRow { grain: Grain::Shift, length: 12.0, to: None }], &line, finish);
        assert_eq!(shifts.edges, vec![0.0, 6.0, 18.0, 30.0]);
        let spans = TaskSpans { unit: &[0], process: &[0], leaf: &[0], start: &[0.0], finish: &[finish], done: &[3_000.0], hours: &[30.0], trucks: None };
        let c = cut(spans, 1, 1, &shifts.edges, finish, &[Some(clock)]);
        // Operating hours in each: 4.5, 9, 4.5 + 6 = 10.5, then 6 to 36 h: 6. Each piece of 30 hours is 100 BCM an hour.
        let want = [450.0, 900.0, 1_050.0, 600.0];
        assert!(c.done[0].iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6), "{:?}", c.done[0]);
        assert!((c.worked[0].iter().sum::<f64>() - 30.0).abs() < 1e-9);
        assert_eq!(c.dug, vec![0, 0, 0, 1]);
        // A reporting field's parts are cut the same way (0130, S4): 1,200 t of coal at 15 % ash carried by the task.
        let clock = UnitClock::new(day(2027, 3, 1), &cal, &[&down], None, None, 1.0);
        let parts = cut_amounts(spans, &[vec![1_200.0 * 15.0], vec![1_200.0]], &shifts.edges, &[Some(clock)]);
        let tonnes = [180.0, 360.0, 420.0, 240.0];
        assert!(parts[1].iter().zip(tonnes).all(|(a, b)| (a - b).abs() < 1e-6), "{:?}", parts[1]);
        assert!(parts[0].iter().zip(&parts[1]).all(|(a, b)| (a / b - 15.0).abs() < 1e-9), "ash stays 15 % in every shift");
    }

    /// A reporting periods table is read row by row, a row's words checked: a shift must fit a day, a month has no
    /// length, `to` is a date or a time after the start.
    #[test]
    fn a_reporting_periods_table_is_read_and_its_mistakes_said() {
        use crate::inputs::tests::{table, text};
        let rows = |p: &[&str], l: &[&str], t: &[&str]| reporting_from_table(&table(vec![text("period", p), text("length", l), text("to", t)]));
        let got = rows(&["shifts", "Week", "month", "year"], &["8", "2", "", ""], &["3 months", "2028-01-01", "4 years", ""]).unwrap();
        assert_eq!(got.iter().map(|r| r.grain).collect::<Vec<_>>(), [Grain::Shift, Grain::Week, Grain::Month, Grain::Year]);
        assert_eq!(got[2].to, None, "a month runs the whole schedule, whatever an older table says");
        assert_eq!(rows(&["year", "day"], &["", ""], &["", ""]).unwrap()[0].grain, Grain::Day, "finest first");
        assert!(rows(&["day", "month", "days"], &["", "", ""], &["", "", ""]).unwrap_err().contains("row 3: day is there already"));
        assert_eq!(got[0], ReportingRow { grain: Grain::Shift, length: 8.0, to: Some(Until::After(3, Grain::Month)) });
        assert_eq!(got[1], ReportingRow { grain: Grain::Week, length: 2.0, to: Some(Until::Date(day(2028, 1, 1))) });
        assert_eq!(got[3].to, None);
        let words: Vec<String> = default_reporting_words().iter().map(|r| r[0].to_string()).collect();
        assert_eq!(words, ["day", "month", "year"]);
        assert!(rows(&["shift"], &["7"], &[""]).unwrap_err().contains("doesn't fit a day"));
        assert!(rows(&["month"], &["2"], &[""]).unwrap_err().contains("has no length"));
        assert!(rows(&["fortnight"], &[""], &[""]).unwrap_err().contains("isn't shift, day"));
        assert!(rows(&["day"], &[""], &["soon"]).unwrap_err().contains("isn't a date"));
        assert!(rows(&[""], &[""], &[""]).unwrap_err().contains("no rows"));
        // Fortnights from a Wednesday: the first runs to the Monday after next, then a fortnight each.
        let line = Timeline { start: day(2027, 1, 6) };
        let p = period_edges(&got[1..2], &line, 24.0 * 40.0);
        assert_eq!(p.labels[..2], ["2027-W01", "2027-W03"]);
        assert_eq!(p.edges[..3], [0.0, 24.0 * 12.0, 24.0 * 26.0]);
    }

    /// Each grouping is a column of words after the levels in the output (0122, D2c): on one strip of five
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
        let log = event_log(&plan, &fleet, &events, &line);
        let at = |name: &str| log.columns.iter().position(|c| c.name == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(at("Seam") < at("Area") && at("Area") < at("Mining group") && at("Mining group") < at(r"Done\Waste dig"), "the groupings come after the levels");
        assert_eq!(words(&log, "Area"), vec!["North"; log.rows()]);
        for (block, group) in words(&log, "Block").into_iter().zip(words(&log, "Mining group")) {
            let want = match block.as_str() {
                "B1" | "B2" => "B1-B2",
                "B3" | "B4" => "B3-B4",
                _ => "B5",
            };
            assert_eq!(group, want, "{block}");
        }
    }
}
