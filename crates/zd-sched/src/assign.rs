//! How fast a unit does a task (decision 0120, decisions 3 and 4; 0130 S5): for a unit and a task, the first rates row
//! that fits (its `unit` the unit or its class, its process the task's, its `where` keeping the task's leaf) gives the
//! rate; a rate of zero, or a field rate empty on the leaf, forbids it. Where it goes and in what order is its path. Each row's `where` is
//! worked out once over the scheduled table's rows, so a task is looked up, never filtered again.

use chrono::NaiveDate;
use zd_core::leaves::rows_fitting;
use zd_core::{ColumnValues, Table};

use crate::inputs::{Fleet, RateOf};
use crate::params::ParamRef;
use crate::tasks::{Plan, Task};

/// What the first row that fits gives a unit on a task: where it changes on a date, the first it may dig at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// An operating hour, in the process field's unit.
    pub rate: f64,
    /// The rates row, from 1.
    pub row: usize,
    /// Where it changes on a date, its place among a path's dated rates ([`crate::paths::Reach::dated`]).
    pub dated: Option<u32>,
}

/// A rate from a day on, zero where the unit may not dig there then.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateFrom {
    /// None from the start.
    pub from: Option<NaiveDate>,
    pub rate: f64,
    /// The rates row, from 1.
    pub row: usize,
}

/// The rates rows worked out against the scheduled table.
#[derive(Debug, Clone)]
pub struct Assign {
    /// For each rates row, whether its `where` keeps each of the table's rows.
    keeps: Vec<Vec<bool>>,
    /// For each rates row with a field rate, the field's values by the table's row.
    field_rates: Vec<Option<Vec<Option<f64>>>>,
    /// The rows of one unit, process and place, by the day each is the rate from: one row where nothing changes on a date.
    by_date: Vec<Vec<usize>>,
    /// For each unit and process, which of those name it, in the order the table first lists them.
    rows_of: Vec<Vec<Vec<usize>>>,
}

impl Assign {
    /// Each row's `where` and field rate read against the table: a `where` naming a column the table hasn't, or a rate
    /// naming a field that isn't one of numbers, is refused, naming the row.
    pub fn new(table: &Table, plan: &Plan, fleet: &Fleet) -> Result<Assign, String> {
        let find = |name: &str| table.column(name).or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)));
        let mut keeps = Vec::with_capacity(fleet.rows.len());
        let mut field_rates = Vec::with_capacity(fleet.rows.len());
        for r in &fleet.rows {
            if let Some(key) = r.when.keys().find(|k| !k.eq_ignore_ascii_case("range") && find(k).is_none()) {
                return Err(format!("rates row {}: where names {key}, which the table hasn't", r.row));
            }
            let mut keep = vec![false; table.rows()];
            for i in rows_fitting(table, &r.when) {
                keep[i] = true;
            }
            keeps.push(keep);
            field_rates.push(match &r.rate {
                RateOf::Hourly(_) => None,
                // A rate of zero says the unit may not, however it's moved.
                RateOf::Field(name) => match crate::moved::column_moved(table, name).map(|(c, m)| (&c.values, m)) {
                    Some((ColumnValues::Number(v), m)) if m.is_none() => Some(v.clone()),
                    Some((ColumnValues::Number(v), m)) => {
                        let moved: Vec<Option<f64>> = v.iter().map(|x| x.map(|x| if x == 0.0 { 0.0 } else { m.of(x) })).collect();
                        // Below zero it would only stop the unit digging there, with nothing said; typed, it's refused.
                        let below = moved.iter().zip(v).filter(|(new, old)| new.is_some_and(|x| x < 0.0) && old.is_some_and(|x| x > 0.0)).count();
                        if below > 0 {
                            return Err(format!("rates row {}: {name} takes the rate below zero on {below} row{} of the table", r.row, if below == 1 { "" } else { "s" }));
                        }
                        Some(moved)
                    }
                    Some((ColumnValues::Text(_), _)) => return Err(format!("rates row {}: the rate field {name} holds words, not numbers", r.row)),
                    None => return Err(format!("rates row {}: the rate names {name}, which isn't a number, a field of the table, a parameter's column or a formula after =", r.row)),
                },
            });
        }
        // A formula or a parameter that gives nothing on a block it's for would only stop the unit digging there, with nothing said.
        for task in &plan.tasks {
            let blank = |(i, r): (usize, &crate::inputs::RateRow)| r.process == task.process && keeps[i][task.row] && worked_out(&r.rate) && field_rates[i].as_ref().is_some_and(|v: &Vec<Option<f64>>| v[task.row].is_none());
            if let Some((_, r)) = fleet.rows.iter().enumerate().find(|&x| blank(x))
                && let RateOf::Field(cell) = &r.rate
            {
                let t = plan.tasks.iter().position(|t| std::ptr::eq(t, task)).expect("one of them");
                return Err(format!("rates row {}: {cell} gives no rate for {}", r.row, plan.task_words(t)));
            }
        }
        // A date takes over from the row above of the same unit, process and place. Of two from one day the first is read.
        let mut by_date: Vec<Vec<usize>> = Vec::new();
        for (i, r) in fleet.rows.iter().enumerate() {
            let same = |j: usize| fleet.rows[j].process == r.process && fleet.rows[j].who.eq_ignore_ascii_case(&r.who) && fleet.rows[j].when == r.when;
            match by_date.iter_mut().find(|rows| same(rows[0])) {
                Some(rows) if rows.iter().any(|&j| fleet.rows[j].from == r.from) => {}
                Some(rows) => rows.push(i),
                None => by_date.push(vec![i]),
            }
        }
        by_date.iter_mut().for_each(|rows| rows.sort_by_key(|&i| fleet.rows[i].from));
        let rows_of = (0..fleet.units.len())
            .map(|u| (0..plan.processes.len()).map(|p| by_date.iter().enumerate().filter(|(_, rows)| fleet.rows[rows[0]].process == p && fleet.units[u].is(&fleet.rows[rows[0]].who)).map(|(i, _)| i).collect()).collect())
            .collect();
        Ok(Assign { keeps, field_rates, by_date, rows_of })
    }

    /// Whether the rates row at `i` (its place in the fleet's rows) keeps the table's row `row` by its `where`.
    pub fn keeps(&self, i: usize, row: usize) -> bool {
        self.keeps.get(i).and_then(|k| k.get(row)).copied().unwrap_or(false)
    }

    /// Whether any row names this unit on this process.
    pub fn names(&self, unit: usize, process: usize) -> bool {
        !self.rows_of[unit][process].is_empty()
    }

    /// A rates row's rate on a leaf; zero where it gives none.
    fn rate(&self, fleet: &Fleet, i: usize, row: usize) -> f64 {
        let rate = match &fleet.rows[i].rate {
            RateOf::Hourly(x) => *x,
            RateOf::Field(_) => self.field_rates[i].as_ref().and_then(|v| v[row]).unwrap_or(0.0),
        };
        if rate.is_finite() { rate.max(0.0) } else { 0.0 }
    }

    /// The first row that fits a unit on a task, if it ever lets the unit do it.
    pub fn fit(&self, fleet: &Fleet, unit: usize, task: &Task) -> Option<Fit> {
        let rows = self.rows_of[unit][task.process].iter().map(|&g| &self.by_date[g]).find(|rows| self.keeps[rows[0]][task.row])?;
        if let [i] = rows[..]
            && fleet.rows[i].from.is_none()
        {
            let rate = self.rate(fleet, i, task.row);
            return (rate > 0.0).then_some(Fit { rate, row: fleet.rows[i].row, dated: None });
        }
        self.by_day(fleet, unit, task).into_iter().find(|r| r.rate > 0.0).map(|r| Fit { rate: r.rate, row: r.row, dated: None })
    }

    /// A unit's rate on a task from each day it changes: empty where it never does. Before a place's first date, the rows
    /// below it that fit are read, and with none the unit may not dig there yet.
    pub fn by_day(&self, fleet: &Fleet, unit: usize, task: &Task) -> Vec<RateFrom> {
        let mut out = Vec::new();
        let mut before: Option<NaiveDate> = None;
        for rows in self.rows_of[unit][task.process].iter().map(|&g| &self.by_date[g]).filter(|rows| self.keeps[rows[0]][task.row]) {
            if out.is_empty() && rows.len() == 1 && fleet.rows[rows[0]].from.is_none() {
                return Vec::new();
            }
            let first = fleet.rows[rows[0]].from;
            out.extend(rows.iter().filter(|&&i| before.is_none_or(|b| fleet.rows[i].from.is_none_or(|d| d < b))).map(|&i| RateFrom { from: fleet.rows[i].from, rate: self.rate(fleet, i, task.row), row: fleet.rows[i].row }));
            match (first, before) {
                (None, _) => break,
                (Some(d), b) => before = Some(b.map_or(d, |b| b.min(d))),
            }
        }
        out.sort_by_key(|r| r.from);
        out
    }
}

/// Whether a rate is worked out for each block by a formula or read from a parameter, and not a field of the table's own.
fn worked_out(rate: &RateOf) -> bool {
    matches!(rate, RateOf::Field(cell) if cell.starts_with('=') || ParamRef::read(cell).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inputs::{RateRow, Unit};
    use crate::tasks::plan_tasks;
    use crate::tasks::tests::{dig_processes, strip_table};

    fn unit(name: &str, class: &str) -> Unit {
        Unit { name: name.into(), class: class.into(), calendar: String::new(), arrives: None, leaves: None, count: 1.0 }
    }

    fn row(n: usize, who: &str, process: usize, wh: &str, rate: RateOf) -> RateRow {
        RateRow { row: n, who: who.into(), process, where_words: wh.into(), when: zd_core::filter_from_words(wh).unwrap(), from: None, rate }
    }

    /// Two strips of three blocks. EX1's own row keeps it on strip 2 at 1,200 BCM/h; its class's row gives the rest at
    /// 1,000; EX2 has only its class's row. B3 is kept from EX2 by a zero rate.
    #[test]
    fn the_first_row_that_fits_gives_the_rate_and_a_zero_forbids() {
        let table = strip_table(2, 3);
        let plan = plan_tasks(&table, &dig_processes()).unwrap();
        let fleet = Fleet {
            units: vec![unit("EX1", "PC5500"), unit("EX2", "PC5500")],
            rows: vec![
                row(1, "EX1", 0, "strip: 2", RateOf::Hourly(1200.0)),
                row(2, "EX2", 0, "block: B3", RateOf::Hourly(0.0)),
                row(3, "pc5500", 0, "", RateOf::Hourly(1000.0)),
            ],
        };
        let assign = Assign::new(&table, &plan, &fleet).unwrap();
        let task = |words: &str| &plan.tasks[(0..plan.tasks.len()).find(|&t| plan.task_words(t) == words).unwrap()];
        let fit = |u: usize, words: &str| assign.fit(&fleet, u, task(words));
        assert_eq!(fit(0, "Waste dig on 2 › B1 › U"), Some(Fit { rate: 1200.0, row: 1, dated: None }));
        assert_eq!(fit(0, "Waste dig on 1 › B1 › U"), Some(Fit { rate: 1000.0, row: 3, dated: None }));
        assert_eq!(fit(1, "Waste dig on 1 › B3 › U"), None, "a zero rate keeps EX2 off B3");
        assert_eq!(fit(1, "Waste dig on 1 › B2 › U").map(|f| f.row), Some(3));
        assert_eq!(fit(0, "Coal dig on 1 › B1 › U"), None, "no row names a PC5500 on coal");
        assert!(assign.names(0, 0) && !assign.names(0, 1));
    }

    #[test]
    fn a_rate_may_be_a_field_and_a_where_must_name_the_table_s_columns() {
        let mut table = strip_table(1, 2);
        let n = table.rows();
        table.columns.push(zd_core::TableColumn::number("Dig rate", "m³/h", (0..n).map(|i| (i > 0).then_some(500.0 + i as f64)).collect()));
        let plan = plan_tasks(&table, &dig_processes()).unwrap();
        let fleet = Fleet { units: vec![unit("EX1", "")], rows: vec![row(1, "EX1", 0, "", RateOf::Field("dig rate".into()))] };
        let assign = Assign::new(&table, &plan, &fleet).unwrap();
        assert_eq!(assign.fit(&fleet, 0, &plan.tasks[0]), None, "the field is empty on the first leaf");
        let second = plan.tasks.iter().find(|t| t.row == 1 && t.process == 0).unwrap();
        assert_eq!(assign.fit(&fleet, 0, second).map(|f| f.rate), Some(501.0));
        let bad = Fleet { units: fleet.units.clone(), rows: vec![row(4, "EX1", 0, "strp: 1", RateOf::Hourly(1.0))] };
        assert_eq!(Assign::new(&table, &plan, &bad).unwrap_err(), "rates row 4: where names strp, which the table hasn't");
        let bad = Fleet { units: fleet.units.clone(), rows: vec![row(2, "EX1", 0, "", RateOf::Field("Seam".into()))] };
        assert!(Assign::new(&table, &plan, &bad).unwrap_err().contains("holds words"));
    }
}
