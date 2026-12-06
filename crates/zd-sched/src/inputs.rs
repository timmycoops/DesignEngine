//! The setup tables a schedule reads besides the scheduled table (decision 0120), each a plain table of the project (a
//! CSV read in, typed, or written by a script), its columns found by name, case ignored:
//!
//! - **Processes**: `process`, `order` (on a leaf a process waits for those of a lower order; equal orders don't wait on
//!   each other), `digs` (yes or no; empty is yes), `field` (the link: any number field of the scheduled table; empty
//!   while it's being built) and `on` (yes or no; empty is yes).
//! - **Equipment** (optional): `unit`, `class`, `calendar`, `arrives` and `leaves` (dates, both days in). Units are taken
//!   in the order listed, the order free units choose in. With none, the units are the names the rates table gives, on
//!   the only calendar.
//! - **Rates**: `unit` (a unit or a class), `process`, `where` (a filter, `strip: 1-5; seam: U`; empty is everywhere),
//!   `rate` (an operating hour in the process field's unit, or a number field's name for a rate a leaf) and `priority`
//!   (1 first; empty is 1). The first row that fits a unit and a task gives its rate and priority.
//! - **Calendars**: `calendar` (its name; no column, one calendar), `from` (a date), `hours` (rostered a day),
//!   `availability` and `utilisation` (%, empty 100) and `count` (the machines each unit on it stands for from that
//!   date, a whole number; empty 1). Rows may come in any order: each calendar's are sorted by date, a date given twice
//!   refused. A unit whose calendar counts more than one becomes that many machines, `EX1 #1`, `EX1 #2`, each on its own
//!   clock, the second working only while the count is 2 or more.
//! - **Downtime** (optional): `who` (a calendar, class or unit), `from`, `to`, `hours` (lost a day; empty the whole day)
//!   and `reason`.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use zd_core::{ColumnValues, Table, TableColumn};

use crate::calendar::{Calendar, CalendarRow, Downtime};

/// A process: made in the schedule, linked to a field of the scheduled table.
#[derive(Debug, Clone, PartialEq)]
pub struct Process {
    pub name: String,
    /// The table's field it works, by name; empty until it's linked.
    pub field: String,
    /// Its place in the process order on a leaf.
    pub order: f64,
    /// Whether it follows the block order along the strip.
    pub digs: bool,
    /// Whether this schedule works it.
    pub on: bool,
}

impl Process {
    /// A process switched on and linked: what the tests and simple callers make.
    pub fn new(name: &str, field: &str, order: f64, digs: bool) -> Process {
        Process { name: name.into(), field: field.into(), order, digs, on: true }
    }
}

/// A unit of equipment.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub name: String,
    /// Its fleet type; empty when it has none.
    pub class: String,
    /// Its calendar's name.
    pub calendar: String,
    pub arrives: Option<NaiveDate>,
    pub leaves: Option<NaiveDate>,
    /// The equipment's unit this is a machine of, when its calendar counts more than one; empty when it's the unit.
    pub of: String,
    /// Which of its unit's machines, from 1.
    pub machine: u32,
}

impl Unit {
    /// Whether a rates or downtime row's `unit` names this unit (or the unit it's a machine of) or its class.
    pub fn is(&self, who: &str) -> bool {
        let named = |n: &str| !n.is_empty() && n.eq_ignore_ascii_case(who);
        named(&self.name) || named(&self.of) || named(&self.class)
    }

    /// The equipment's unit: its own name, or the name of the unit it's a machine of.
    pub fn unit(&self) -> &str {
        if self.of.is_empty() { &self.name } else { &self.of }
    }
}

/// A rate: a number an operating hour, or a number field of the scheduled table, a rate a leaf.
#[derive(Debug, Clone, PartialEq)]
pub enum RateOf {
    Hourly(f64),
    Field(String),
}

/// A row of the rates table.
#[derive(Debug, Clone, PartialEq)]
pub struct RateRow {
    /// Its row in the rates table, from 1.
    pub row: usize,
    /// A unit or a class.
    pub who: String,
    /// The process, its place in the processes worked.
    pub process: usize,
    /// The filter as typed, and read.
    pub where_words: String,
    pub when: BTreeMap<String, String>,
    pub rate: RateOf,
    /// 1 first.
    pub priority: f64,
}

/// The units and the rates rows: who may do what, where, and how fast.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fleet {
    pub units: Vec<Unit>,
    pub rows: Vec<RateRow>,
}

impl Fleet {
    /// The names of the units, in order.
    pub fn names(&self) -> Vec<String> {
        self.units.iter().map(|u| u.name.clone()).collect()
    }

    /// A fleet of units on one calendar, each at one rate on each process everywhere: `(unit, process, rate)`.
    pub fn simple(calendar: &str, rates: &[(&str, usize, f64)]) -> Fleet {
        let mut fleet = Fleet::default();
        for (i, (unit, process, rate)) in rates.iter().enumerate() {
            if !fleet.units.iter().any(|u| u.name == *unit) {
                fleet.units.push(Unit { name: unit.to_string(), class: String::new(), calendar: calendar.into(), arrives: None, leaves: None, of: String::new(), machine: 1 });
            }
            fleet.rows.push(RateRow { row: i + 1, who: unit.to_string(), process: *process, where_words: String::new(), when: BTreeMap::new(), rate: RateOf::Hourly(*rate), priority: 1.0 });
        }
        fleet
    }
}

/// The calendars by name, in the order first listed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Calendars {
    pub list: Vec<Calendar>,
}

impl Calendars {
    pub fn named(&self, name: &str) -> Option<&Calendar> {
        self.list.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }
}

fn column<'a>(table: &'a Table, what: &str, name: &str) -> Result<&'a TableColumn, String> {
    optional(table, name).ok_or_else(|| format!("the {what} table has no {name} column"))
}

fn optional<'a>(table: &'a Table, name: &str) -> Option<&'a TableColumn> {
    table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name))
}

/// A column's cells as words, numbers written as they read.
fn words(c: &TableColumn) -> Vec<String> {
    match &c.values {
        ColumnValues::Text(v) => v.iter().map(|w| w.as_deref().unwrap_or("").trim().to_string()).collect(),
        ColumnValues::Number(v) => v.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
    }
}

/// A column's cells as numbers: a words column's cells read as numbers where they are.
fn numbers(c: &TableColumn) -> Vec<Option<f64>> {
    match &c.values {
        ColumnValues::Number(v) => v.clone(),
        ColumnValues::Text(v) => v.iter().map(|w| w.as_deref().and_then(|w| w.trim().trim_end_matches('%').trim().parse::<f64>().ok())).collect(),
    }
}

fn words_or_empty(table: &Table, name: &str) -> Vec<String> {
    optional(table, name).map(words).unwrap_or_else(|| vec![String::new(); table.rows()])
}

fn yes(word: &str) -> Option<bool> {
    match word.trim().to_ascii_lowercase().as_str() {
        "" | "yes" | "y" | "true" | "1" => Some(true),
        "no" | "n" | "false" | "0" => Some(false),
        _ => None,
    }
}

fn date(word: &str, what: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(word.trim(), "%Y-%m-%d").map_err(|_| format!("{what}: {word:?} isn't a date like 2027-01-30"))
}

fn maybe_date(word: &str, what: &str) -> Result<Option<NaiveDate>, String> {
    if word.trim().is_empty() { Ok(None) } else { date(word, what).map(Some) }
}

/// A percentage cell as a fraction: empty is 100 %.
fn share(x: Option<f64>, word: &str, what: &str) -> Result<f64, String> {
    match x {
        Some(x) if (0.0..=100.0).contains(&x) => Ok(x / 100.0),
        None if word.trim().is_empty() => Ok(1.0),
        _ => Err(format!("{what} is {word:?}, a percentage from 0 to 100")),
    }
}

/// The processes table read: a row a process, names unique, each with an order. A process may have no field yet; the
/// check says so and a run is refused until it's linked or switched off.
pub fn processes_from_table(table: &Table) -> Result<Vec<Process>, String> {
    let names = words(column(table, "processes", "process")?);
    let orders = numbers(column(table, "processes", "order")?);
    let fields = words_or_empty(table, "field");
    let digs = words_or_empty(table, "digs");
    let on = words_or_empty(table, "on");
    let mut out: Vec<Process> = Vec::with_capacity(names.len());
    for (r, name) in names.iter().enumerate() {
        let row = r + 1;
        if name.is_empty() {
            return Err(format!("processes row {row} has no process name"));
        }
        if out.iter().any(|p| p.name.eq_ignore_ascii_case(name)) {
            return Err(format!("the process {name} is listed twice"));
        }
        let order = orders[r].filter(|x| x.is_finite()).ok_or_else(|| format!("the process {name} has no order number"))?;
        let digs = yes(&digs[r]).ok_or_else(|| format!("the process {name}: digs is {:?}, yes or no", digs[r]))?;
        let on = yes(&on[r]).ok_or_else(|| format!("the process {name}: on is {:?}, yes or no", on[r]))?;
        out.push(Process { name: name.clone(), field: fields[r].clone(), order, digs, on });
    }
    if out.is_empty() {
        return Err("the processes table has no rows".into());
    }
    Ok(out)
}

/// The calendars table read: each calendar's rows sorted by date (a date given twice refused), hours a day from 0 to 24,
/// a count of machines a whole number (empty 1). With no `calendar` column it's one calendar with no name.
pub fn calendars_from_table(table: &Table) -> Result<Calendars, String> {
    let names = words_or_empty(table, "calendar");
    let from = words(column(table, "calendars", "from")?);
    let hours = numbers(column(table, "calendars", "hours")?);
    let avail_words = words_or_empty(table, "availability");
    let util_words = words_or_empty(table, "utilisation");
    let count_words = words_or_empty(table, "count");
    let avail = optional(table, "availability").map(numbers).unwrap_or_else(|| vec![None; table.rows()]);
    let util = optional(table, "utilisation").map(numbers).unwrap_or_else(|| vec![None; table.rows()]);
    let counts = optional(table, "count").map(numbers).unwrap_or_else(|| vec![None; table.rows()]);
    // Each calendar's rows with the table's row each came from, in the order first listed.
    let mut rows: Vec<(String, Vec<(usize, CalendarRow)>)> = Vec::new();
    for r in 0..table.rows() {
        let row = r + 1;
        let what = format!("calendars row {row}");
        let from = date(&from[r], &what)?;
        let h = hours[r].ok_or_else(|| format!("{what}: no hours"))?;
        let availability = share(avail[r], &avail_words[r], &format!("{what}: availability"))?;
        let utilisation = share(util[r], &util_words[r], &format!("{what}: utilisation"))?;
        let count = match counts[r] {
            Some(x) if x >= 0.0 && x.fract() == 0.0 && x <= 1000.0 => x as u32,
            None if count_words[r].is_empty() => 1,
            _ => return Err(format!("{what}: count is {:?}, a whole number of machines", count_words[r])),
        };
        let at = match rows.iter().position(|(n, _)| n.eq_ignore_ascii_case(&names[r])) {
            Some(at) => at,
            None => {
                rows.push((names[r].clone(), Vec::new()));
                rows.len() - 1
            }
        };
        rows[at].1.push((row, CalendarRow { from, hours: h, availability, utilisation, count }));
    }
    if rows.is_empty() {
        return Err("the calendars table has no rows".into());
    }
    let mut list = Vec::with_capacity(rows.len());
    for (name, mut dated) in rows {
        dated.sort_by_key(|(row, r)| (r.from, *row));
        if let Some(w) = dated.windows(2).find(|w| w[0].1.from == w[1].1.from) {
            let called = if name.is_empty() { "the calendar".to_string() } else { format!("the calendar {name}") };
            return Err(format!("{called} gives {} twice, rows {} and {}", w[0].1.from, w[0].0, w[1].0));
        }
        list.push(Calendar::new(&name, dated.into_iter().map(|(_, r)| r).collect())?);
    }
    Ok(Calendars { list })
}

/// The downtime table read: each row to a calendar, class or unit, from and to a day, hours lost a day or the whole day.
pub fn downtime_from_table(table: &Table) -> Result<Vec<Downtime>, String> {
    let who = words(column(table, "downtime", "who")?);
    let from = words(column(table, "downtime", "from")?);
    let to = words(column(table, "downtime", "to")?);
    let hours = optional(table, "hours").map(numbers).unwrap_or_else(|| vec![None; table.rows()]);
    let hours_words = words_or_empty(table, "hours");
    let reason = words_or_empty(table, "reason");
    let mut out = Vec::new();
    for r in 0..table.rows() {
        let what = format!("downtime row {}", r + 1);
        if who[r].is_empty() {
            return Err(format!("{what} says no calendar, class or unit"));
        }
        let (a, b) = (date(&from[r], &what)?, date(&to[r], &what)?);
        if b < a {
            return Err(format!("{what}: {b} is before {a}"));
        }
        let h = match hours[r] {
            Some(h) if (0.0..=24.0).contains(&h) => Some(h),
            None if hours_words[r].is_empty() => None,
            _ => return Err(format!("{what}: hours is {:?}, 0 to 24 a day or empty for the whole day", hours_words[r])),
        };
        out.push(Downtime { who: who[r].clone(), from: a, to: b, hours: h, reason: reason[r].clone() });
    }
    Ok(out)
}

/// The equipment table read: units unique, each a calendar of the calendars (or the only one when its cell is empty).
pub fn equipment_from_table(table: &Table, calendars: &Calendars) -> Result<Vec<Unit>, String> {
    let names = words(column(table, "equipment", "unit")?);
    let class = words_or_empty(table, "class");
    let calendar = words_or_empty(table, "calendar");
    let arrives = words_or_empty(table, "arrives");
    let leaves = words_or_empty(table, "leaves");
    let mut units: Vec<Unit> = Vec::new();
    for (r, name) in names.iter().enumerate() {
        let what = format!("equipment row {}", r + 1);
        if name.is_empty() {
            return Err(format!("{what} has no unit"));
        }
        if units.iter().any(|u| u.name.eq_ignore_ascii_case(name)) {
            return Err(format!("the unit {name} is listed twice"));
        }
        let cal = only_calendar(&calendar[r], calendars).map_err(|e| format!("{name}: {e}"))?;
        let (arrives, leaves) = (maybe_date(&arrives[r], &what)?, maybe_date(&leaves[r], &what)?);
        if let (Some(a), Some(l)) = (arrives, leaves)
            && l < a
        {
            return Err(format!("{name} leaves on {l}, before it arrives on {a}"));
        }
        units.push(Unit { name: name.clone(), class: class[r].clone(), calendar: cal, arrives, leaves, of: String::new(), machine: 1 });
    }
    if units.is_empty() {
        return Err("the equipment table has no rows".into());
    }
    Ok(units)
}

/// A calendar by name, or the only one when no name is given.
fn only_calendar(name: &str, calendars: &Calendars) -> Result<String, String> {
    if name.is_empty() {
        return match calendars.list.as_slice() {
            [one] => Ok(one.name.clone()),
            _ => Err("no calendar is named, and there are several".into()),
        };
    }
    calendars.named(name).map(|c| c.name.clone()).ok_or_else(|| format!("its calendar {name} isn't in the calendars"))
}

/// The rates table read against the processes worked (those switched off are passed over, as are their rows) and the
/// equipment: every `unit` a unit or a class of it, every rate a number of zero or more or a field's name, every `where`
/// read. With no equipment the units are the names the rows give, in order, on the only calendar.
pub fn fleet_from_table(table: &Table, processes: &[Process], off: &[String], equipment: Option<Vec<Unit>>, calendars: &Calendars) -> Result<Fleet, String> {
    let who = words(column(table, "rates", "unit")?);
    let procs = words(column(table, "rates", "process")?);
    let rate_words = words(column(table, "rates", "rate")?);
    let rates = numbers(column(table, "rates", "rate")?);
    let wheres = words_or_empty(table, "where");
    let priority_words = words_or_empty(table, "priority");
    let priorities = optional(table, "priority").map(numbers).unwrap_or_else(|| vec![None; table.rows()]);
    let given = equipment.is_some();
    let mut units = equipment.unwrap_or_default();
    let mut rows = Vec::new();
    for r in 0..table.rows() {
        let row = r + 1;
        let what = format!("rates row {row}");
        if who[r].is_empty() {
            return Err(format!("{what} has no unit or class"));
        }
        if off.iter().any(|o| o.eq_ignore_ascii_case(&procs[r])) {
            continue;
        }
        let process = processes.iter().position(|p| p.name.eq_ignore_ascii_case(&procs[r])).ok_or_else(|| format!("{what}: {:?} isn't a process", procs[r]))?;
        if given {
            if !units.iter().any(|u| u.is(&who[r])) {
                return Err(format!("{what}: {} is no unit or class of the equipment", who[r]));
            }
        } else if !units.iter().any(|u| u.name.eq_ignore_ascii_case(&who[r])) {
            let cal = only_calendar("", calendars).map_err(|_| format!("{what}: with several calendars, an equipment table says each unit's"))?;
            units.push(Unit { name: who[r].clone(), class: String::new(), calendar: cal, arrives: None, leaves: None, of: String::new(), machine: 1 });
        }
        let rate = match rates[r] {
            Some(x) if x.is_finite() && x >= 0.0 => RateOf::Hourly(x),
            Some(_) => return Err(format!("{what}: the rate is below zero")),
            None if rate_words[r].is_empty() => return Err(format!("{what}: no rate")),
            None => RateOf::Field(rate_words[r].clone()),
        };
        let when = zd_core::filter_from_words(&wheres[r]).map_err(|e| format!("{what}: where {e}"))?;
        let priority = match priorities[r] {
            Some(x) if x.is_finite() => x,
            None if priority_words[r].is_empty() => 1.0,
            _ => return Err(format!("{what}: priority is {:?}, a number", priority_words[r])),
        };
        rows.push(RateRow { row, who: who[r].clone(), process, where_words: wheres[r].clone(), when, rate, priority });
    }
    if units.is_empty() {
        return Err("the rates table has no rows".into());
    }
    Ok(Fleet { units: machines(units, calendars), rows })
}

/// Each unit as many machines as its calendar counts at most, `EX1 #1`, `EX1 #2`, in the unit's place in the order; a
/// unit its calendar never counts above one stays as it is.
pub fn machines(units: Vec<Unit>, calendars: &Calendars) -> Vec<Unit> {
    let mut out = Vec::with_capacity(units.len());
    for u in units {
        let most = calendars.named(&u.calendar).map_or(1, Calendar::most);
        if most <= 1 {
            out.push(u);
            continue;
        }
        for k in 1..=most {
            out.push(Unit { name: format!("{} #{k}", u.name), of: u.name.clone(), machine: k, ..u.clone() });
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn table(columns: Vec<TableColumn>) -> Table {
        Table { columns, ..Table::default() }
    }

    pub(crate) fn text(name: &str, words: &[&str]) -> TableColumn {
        TableColumn::text(name, words.iter().map(|w| Some(w.to_string())).collect())
    }

    #[test]
    fn the_setup_tables_are_read_by_name_case_ignored() {
        let processes = processes_from_table(&table(vec![
            text("Process", &["Drill", "Charge", "Waste dig"]),
            text("Field", &["Scheduled\\Drill\\metres", "", "ROM\\Waste\\volume"]),
            TableColumn::number("Order", "", vec![Some(1.0), Some(2.0), Some(3.0)]),
            text("Digs", &["no", "no", ""]),
            text("On", &["", "no", "yes"]),
        ]))
        .unwrap();
        assert_eq!((processes[0].digs, processes[2].digs), (false, true), "an empty cell digs");
        assert_eq!((processes[1].field.as_str(), processes[1].on), ("", false), "a process may wait for its link");
        let calendars = calendars_from_table(&table(vec![
            text("Calendar", &["Fleet", "Draglines", "Fleet"]),
            text("from", &["2027-01-30", "2027-01-30", "2027-03-01"]),
            TableColumn::number("hours", "h", vec![Some(17.5), Some(24.0), Some(20.0)]),
            text("availability", &["90", "", "88%"]),
        ]))
        .unwrap();
        assert_eq!(calendars.list.len(), 2);
        assert_eq!(calendars.named("fleet").unwrap().rows()[1].availability, 0.88);
        assert_eq!(calendars.named("Draglines").unwrap().rows()[0].utilisation, 1.0);
        let units = equipment_from_table(
            &table(vec![text("unit", &["DL1", "EX1"]), text("class", &["Dragline", "PC5500"]), text("calendar", &["Draglines", "Fleet"]), text("arrives", &["", "2027-07-01"])]),
            &calendars,
        )
        .unwrap();
        assert_eq!(units[1].arrives, NaiveDate::from_ymd_opt(2027, 7, 1));
        let worked: Vec<Process> = processes.iter().filter(|p| p.on).cloned().collect();
        let fleet = fleet_from_table(
            &table(vec![
                text("unit", &["DL1", "PC5500", "pc5500", "EX1"]),
                text("process", &["Waste dig", "Waste dig", "Drill", "Charge"]),
                text("where", &["strip: 1-3; seam: L", "", "", ""]),
                text("rate", &["1800", "1000", "Insitu\\Drill\\rate", "50"]),
                TableColumn::number("priority", "", vec![None, Some(2.0), None, None]),
            ]),
            &worked,
            &["Charge".to_string()],
            Some(units),
            &calendars,
        )
        .unwrap();
        assert_eq!(fleet.rows.len(), 3, "the row for Charge, switched off, is passed over");
        assert_eq!(fleet.rows[0].when.get("seam").map(String::as_str), Some("L"));
        assert_eq!((fleet.rows[1].priority, fleet.rows[0].priority), (2.0, 1.0));
        assert_eq!(fleet.rows[2].rate, RateOf::Field("Insitu\\Drill\\rate".into()));
        assert!(fleet.units[1].is("pc5500"));
        let downtime = downtime_from_table(&table(vec![text("who", &["Fleet"]), text("from", &["2027-12-24"]), text("to", &["2027-12-27"]), text("reason", &["Christmas"])])).unwrap();
        assert_eq!(downtime[0].hours, None, "no hours column is the whole day");
    }

    #[test]
    fn with_no_equipment_the_rates_name_the_units_on_the_only_calendar() {
        let processes = vec![Process::new("A", "x", 1.0, true)];
        let calendars = calendars_from_table(&table(vec![text("from", &["2027-01-01"]), TableColumn::number("hours", "", vec![Some(10.0)])])).unwrap();
        let rates = table(vec![text("unit", &["EX1", "EX2", "EX1"]), text("process", &["A", "A", "a"]), TableColumn::number("rate", "", vec![Some(1.0), Some(2.0), Some(3.0)])]);
        let fleet = fleet_from_table(&rates, &processes, &[], None, &calendars).unwrap();
        assert_eq!(fleet.names(), ["EX1", "EX2"]);
        assert_eq!(fleet.units[0].calendar, "");
    }

    /// Rows read in after the rest come last in the table; each calendar's are sorted by date. EX1's calendar counts 1,
    /// then 2 from 1 February, then 0 from 1 March: it's two machines, the rates and downtime naming EX1 fit both, and
    /// LD1 on a calendar never above one stays as it is.
    #[test]
    fn rows_in_any_order_are_sorted_and_a_count_makes_machines() {
        let cals = calendars_from_table(&table(vec![
            text("calendar", &["Dig", "Load", "Dig", "Dig"]),
            text("from", &["2027-01-01", "2027-01-01", "2027-03-01", "2027-02-01"]),
            TableColumn::number("hours", "", vec![Some(24.0); 4]),
            TableColumn::number("count", "", vec![None, None, Some(0.0), Some(2.0)]),
        ]))
        .unwrap();
        let dig = cals.named("dig").unwrap();
        let froms: Vec<String> = dig.rows().iter().map(|r| format!("{} {}", r.from, r.count)).collect();
        assert_eq!(froms, ["2027-01-01 1", "2027-02-01 2", "2027-03-01 0"]);
        assert_eq!((dig.most(), cals.named("Load").unwrap().most()), (2, 1));
        let units = equipment_from_table(&table(vec![text("unit", &["EX1", "LD1"]), text("class", &["PC5500", ""]), text("calendar", &["Dig", "Load"])]), &cals).unwrap();
        let p = vec![Process::new("A", "x", 1.0, true)];
        let rates = table(vec![text("unit", &["EX1", "LD1"]), text("process", &["A", "A"]), TableColumn::number("rate", "", vec![Some(1.0), Some(1.0)])]);
        let fleet = fleet_from_table(&rates, &p, &[], Some(units), &cals).unwrap();
        assert_eq!(fleet.names(), ["EX1 #1", "EX1 #2", "LD1"]);
        let second = &fleet.units[1];
        assert_eq!((second.unit(), second.machine, fleet.units[2].unit(), fleet.units[2].machine), ("EX1", 2, "LD1", 1));
        assert!(second.is("ex1") && second.is("EX1 #2") && second.is("PC5500") && !second.is("EX1 #1") && !second.is(""));
    }

    #[test]
    fn a_table_that_can_t_be_read_is_refused_naming_the_row() {
        let p = table(vec![text("process", &["A", "a"]), TableColumn::number("order", "", vec![Some(1.0), Some(2.0)])]);
        assert_eq!(processes_from_table(&p).unwrap_err(), "the process a is listed twice");
        let p = vec![Process::new("A", "x", 1.0, true)];
        let cal = calendars_from_table(&table(vec![text("calendar", &["F", "G"]), text("from", &["2027-01-01", "2027-01-01"]), TableColumn::number("hours", "", vec![Some(10.0), Some(10.0)])])).unwrap();
        let rates = |who: &str, process: &str, rate: &str, wh: &str| table(vec![text("unit", &[who]), text("process", &[process]), text("rate", &[rate]), text("where", &[wh])]);
        assert!(fleet_from_table(&rates("EX1", "B", "1", ""), &p, &[], None, &cal).unwrap_err().contains("isn't a process"));
        assert!(fleet_from_table(&rates("EX1", "A", "1", ""), &p, &[], None, &cal).unwrap_err().contains("with several calendars"));
        let units = vec![Unit { name: "EX1".into(), class: "PC5500".into(), calendar: "F".into(), arrives: None, leaves: None, of: String::new(), machine: 1 }];
        assert!(fleet_from_table(&rates("DL1", "A", "1", ""), &p, &[], Some(units.clone()), &cal).unwrap_err().contains("no unit or class"));
        assert!(fleet_from_table(&rates("EX1", "A", "-1", ""), &p, &[], Some(units.clone()), &cal).unwrap_err().contains("below zero"));
        assert!(fleet_from_table(&rates("EX1", "A", "1", "strip 1-5"), &p, &[], Some(units), &cal).unwrap_err().contains("needs a name and a colon"));
        let bad = table(vec![text("calendar", &["F", "G", "f"]), text("from", &["2027-02-01", "2027-02-01", "2027-02-01"]), TableColumn::number("hours", "", vec![Some(10.0); 3])]);
        assert_eq!(calendars_from_table(&bad).unwrap_err(), "the calendar F gives 2027-02-01 twice, rows 1 and 3");
        let bad = table(vec![text("from", &["2027-01-01"]), TableColumn::number("hours", "", vec![Some(10.0)]), text("utilisation", &["120"])]);
        assert!(calendars_from_table(&bad).unwrap_err().contains("percentage from 0 to 100"));
        let bad = table(vec![text("from", &["2027-01-01", "2027-01-02"]), TableColumn::number("hours", "", vec![Some(10.0); 2]), text("count", &["2", "1.5"])]);
        assert_eq!(calendars_from_table(&bad).unwrap_err(), "calendars row 2: count is \"1.5\", a whole number of machines");
        assert!(equipment_from_table(&table(vec![text("unit", &["EX1"]), text("calendar", &["H"])]), &cal).unwrap_err().contains("isn't in the calendars"));
        let bad = table(vec![text("who", &["Fleet"]), text("from", &["2027-02-01"]), text("to", &["2027-01-01"])]);
        assert!(downtime_from_table(&bad).unwrap_err().contains("is before"));
    }
}
