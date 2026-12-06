//! The tables a schedule reads besides the reserves table, each a plain table of the project (a CSV read in, or typed),
//! its columns found by name, case ignored:
//!
//! - **Processes**: `process` (its name), `field` (the table's quantity field it works, `Scheduled\Coal\tonnes`),
//!   `order` (a number: on a leaf a process waits for those of a lower order; equal orders don't wait on each other)
//!   and `digs` (yes or no: a digging process follows the block order along the strip; drilling and charging may run
//!   ahead). With no `digs` column, or an empty cell, a process digs.
//! - **Fleet**: `unit`, `process` and `rate` (an hour, in the process field's unit): a row a unit and process, a unit on
//!   as many rows as it has processes. Units are taken in the order first listed, which is the order free units choose.
//! - **Calendar**: `from` (a date, `2027-01-30`) and `hours` (operating hours a day from that date): the first row is the
//!   schedule's start, every unit works the same hours.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use zd_core::{ColumnValues, Table, TableColumn};

use crate::calendar::Calendar;

/// A process: what works a quantity field of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Process {
    pub name: String,
    /// The table's field it works, by name.
    pub field: String,
    /// Its place in the process order on a leaf.
    pub order: f64,
    /// Whether it follows the block order along the strip.
    pub digs: bool,
}

/// A unit's rate on a process, in the process field's unit an hour.
#[derive(Debug, Clone, PartialEq)]
pub struct Rate {
    pub unit: usize,
    pub process: usize,
    pub rate: f64,
}

/// The units and their rates.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fleet {
    /// The units' names, in the order first listed.
    pub units: Vec<String>,
    pub rates: Vec<Rate>,
}

impl Fleet {
    /// A unit's rate on a process, if it does it.
    pub fn rate(&self, unit: usize, process: usize) -> Option<f64> {
        self.rates.iter().find(|r| r.unit == unit && r.process == process).map(|r| r.rate)
    }
}

fn column<'a>(table: &'a Table, what: &str, name: &str) -> Result<&'a TableColumn, String> {
    table
        .columns
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("the {what} table has no {name} column"))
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
        ColumnValues::Text(v) => v.iter().map(|w| w.as_deref().and_then(|w| w.trim().parse::<f64>().ok())).collect(),
    }
}

fn yes(word: &str) -> Option<bool> {
    match word.trim().to_ascii_lowercase().as_str() {
        "" | "yes" | "y" | "true" | "1" => Some(true),
        "no" | "n" | "false" | "0" => Some(false),
        _ => None,
    }
}

/// The processes table read: a row a process, names unique, each with a field and an order.
pub fn processes_from_table(table: &Table) -> Result<Vec<Process>, String> {
    let names = words(column(table, "processes", "process")?);
    let fields = words(column(table, "processes", "field")?);
    let orders = numbers(column(table, "processes", "order")?);
    let digs = column(table, "processes", "digs").ok().map(words);
    let mut out: Vec<Process> = Vec::with_capacity(names.len());
    for (r, name) in names.iter().enumerate() {
        let row = r + 1;
        if name.is_empty() {
            return Err(format!("processes row {row} has no process name"));
        }
        if out.iter().any(|p| p.name.eq_ignore_ascii_case(name)) {
            return Err(format!("the process {name} is listed twice"));
        }
        if fields[r].is_empty() {
            return Err(format!("the process {name} names no field"));
        }
        let order = orders[r].filter(|x| x.is_finite()).ok_or_else(|| format!("the process {name} has no order number"))?;
        let digs = match &digs {
            Some(d) => yes(&d[r]).ok_or_else(|| format!("the process {name}: digs is {:?}, yes or no", d[r]))?,
            None => true,
        };
        out.push(Process { name: name.clone(), field: fields[r].clone(), order, digs });
    }
    if out.is_empty() {
        return Err("the processes table has no rows".into());
    }
    Ok(out)
}

/// The fleet table read against the processes: every process named is one of them, every rate above zero, a unit and
/// process listed once.
pub fn fleet_from_table(table: &Table, processes: &[Process]) -> Result<Fleet, String> {
    let units = words(column(table, "fleet", "unit")?);
    let procs = words(column(table, "fleet", "process")?);
    let rates = numbers(column(table, "fleet", "rate")?);
    let mut fleet = Fleet::default();
    for (r, unit) in units.iter().enumerate() {
        let row = r + 1;
        if unit.is_empty() {
            return Err(format!("fleet row {row} has no unit"));
        }
        let process = processes
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(&procs[r]))
            .ok_or_else(|| format!("fleet row {row}: {unit} does {:?}, which isn't a process", procs[r]))?;
        let rate = rates[r].filter(|x| x.is_finite() && *x > 0.0).ok_or_else(|| format!("fleet row {row}: {unit} on {} has no rate above zero", processes[process].name))?;
        let u = match fleet.units.iter().position(|n| n.eq_ignore_ascii_case(unit)) {
            Some(u) => u,
            None => {
                fleet.units.push(unit.clone());
                fleet.units.len() - 1
            }
        };
        if fleet.rate(u, process).is_some() {
            return Err(format!("{unit} on {} is listed twice", processes[process].name));
        }
        fleet.rates.push(Rate { unit: u, process, rate });
    }
    if fleet.units.is_empty() {
        return Err("the fleet table has no rows".into());
    }
    Ok(fleet)
}

/// The calendar table read: dates in order, hours a day from 0 to 24.
pub fn calendar_from_table(table: &Table) -> Result<Calendar, String> {
    let from = words(column(table, "calendar", "from")?);
    let hours = numbers(column(table, "calendar", "hours")?);
    let mut rows: BTreeMap<NaiveDate, f64> = BTreeMap::new();
    let mut last: Option<NaiveDate> = None;
    for (r, word) in from.iter().enumerate() {
        let row = r + 1;
        let date = NaiveDate::parse_from_str(word, "%Y-%m-%d").map_err(|_| format!("calendar row {row}: {word:?} isn't a date like 2027-01-30"))?;
        if last.is_some_and(|l| date <= l) {
            return Err(format!("calendar row {row}: {word} isn't after the row before"));
        }
        last = Some(date);
        let h = hours[r].ok_or_else(|| format!("calendar row {row}: no hours"))?;
        rows.insert(date, h);
    }
    Calendar::new(rows.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(columns: Vec<TableColumn>) -> Table {
        Table { columns, ..Table::default() }
    }

    fn text(name: &str, words: &[&str]) -> TableColumn {
        TableColumn::text(name, words.iter().map(|w| Some(w.to_string())).collect())
    }

    #[test]
    fn processes_fleet_and_calendar_are_read_by_name_case_ignored() {
        let processes = processes_from_table(&table(vec![
            text("Process", &["Drill", "Waste dig"]),
            text("Field", &["Scheduled\\Drill\\metres", "Scheduled\\Waste\\volume"]),
            TableColumn::number("Order", "", vec![Some(1.0), Some(2.0)]),
            text("Digs", &["no", ""]),
        ]))
        .unwrap();
        assert_eq!((processes[0].digs, processes[1].digs), (false, true), "an empty cell digs");
        let fleet = fleet_from_table(
            &table(vec![text("unit", &["Drill 1", "EX1"]), text("process", &["drill", "Waste dig"]), TableColumn::number("rate", "", vec![Some(60.0), Some(1000.0)])]),
            &processes,
        )
        .unwrap();
        assert_eq!(fleet.units, vec!["Drill 1", "EX1"]);
        assert_eq!(fleet.rate(1, 1), Some(1000.0));
        let calendar = calendar_from_table(&table(vec![text("from", &["2027-01-30", "2027-03-01"]), TableColumn::number("hours", "h", vec![Some(17.5), Some(20.0)])])).unwrap();
        assert_eq!(calendar.start(), NaiveDate::from_ymd_opt(2027, 1, 30).unwrap());
    }

    #[test]
    fn a_table_that_can_t_be_read_is_refused_naming_the_row() {
        let p = table(vec![text("process", &["A", "a"]), text("field", &["x", "y"]), TableColumn::number("order", "", vec![Some(1.0), Some(2.0)])]);
        assert_eq!(processes_from_table(&p).unwrap_err(), "the process a is listed twice");
        let p = processes_from_table(&table(vec![text("process", &["A"]), text("field", &["x"]), TableColumn::number("order", "", vec![Some(1.0)])])).unwrap();
        let fleet = table(vec![text("unit", &["EX1"]), text("process", &["B"]), TableColumn::number("rate", "", vec![Some(1.0)])]);
        assert!(fleet_from_table(&fleet, &p).unwrap_err().contains("which isn't a process"));
        let fleet = table(vec![text("unit", &["EX1"]), text("process", &["A"]), TableColumn::number("rate", "", vec![Some(0.0)])]);
        assert!(fleet_from_table(&fleet, &p).unwrap_err().contains("no rate above zero"));
        let cal = table(vec![text("from", &["2027-02-01", "2027-01-01"]), TableColumn::number("hours", "", vec![Some(10.0), Some(10.0)])]);
        assert!(calendar_from_table(&cal).unwrap_err().contains("isn't after the row before"));
        let cal = table(vec![text("from", &["30/01/2027"]), TableColumn::number("hours", "", vec![Some(10.0)])]);
        assert!(calendar_from_table(&cal).unwrap_err().contains("isn't a date"));
        assert!(processes_from_table(&table(vec![text("process", &["A"])])).unwrap_err().contains("no field column"));
    }
}
