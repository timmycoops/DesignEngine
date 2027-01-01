//! Ranged parameters (decision 0122, decisions 8 to 11; D2b): any number in the schedule's setup may come from a
//! parameter table, read for each record on its own. A cell holds a number, or a table and a column,
//! `Area settings › lag_days` (`>` reads as `›`), and each leaf takes that column's value from the first row of the table
//! its words fit: its levels, its fields, its groupings (0122) and the table's named ranges (`range: North`, 0113). So a
//! group size or a lag by area is one row of one table, and changing that row changes only its area.
//!
//! What's read is traced: a read names its table, row and the words that row filters on, `Area settings row 2, Area:
//! South`, and a leaf no row gives a value for is refused, naming the leaf.

use std::sync::Arc;

use zd_core::leaves::rows_fitting;
use zd_core::{ParamValue, ParameterTable, Table};

use crate::moved::{Move, moved};

/// A parameter's column, as a setup cell names it: `Area settings › lag_days`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamRef {
    pub table: String,
    pub column: String,
}

impl ParamRef {
    /// A cell naming a table and a column, `Area settings › lag_days` or `Area settings > lag_days`; none for anything
    /// else (a number, a comparison like `>6000` with nothing before it).
    pub fn read(cell: &str) -> Option<ParamRef> {
        let cell = cell.trim();
        // A formula's `>` compares (0155).
        if cell.starts_with('=') {
            return None;
        }
        let (table, column) = cell.split_once('›').or_else(|| cell.split_once('>'))?;
        let (table, column) = (table.trim(), column.trim());
        (!table.is_empty() && !column.is_empty()).then(|| ParamRef { table: table.to_string(), column: column.to_string() })
    }

    /// As a cell says it: `Area settings › lag_days`.
    pub fn words(&self) -> String {
        format!("{} › {}", self.table, self.column)
    }
}

/// A number in the setup: typed in the cell, or a parameter's column read for each record.
#[derive(Debug, Clone, PartialEq)]
pub enum Num {
    Given(f64),
    Param(ParamRef),
}

impl Num {
    /// A cell read as a number or a parameter's column; `what` names it when it's neither.
    pub fn read(cell: &str, what: &str) -> Result<Num, String> {
        if let Some(p) = ParamRef::read(cell) {
            return Ok(Num::Param(p));
        }
        match cell.trim().parse::<f64>() {
            Ok(x) if x.is_finite() => Ok(Num::Given(x)),
            _ => Err(format!("{what} is {:?}: a number, or a parameter's column like Area settings › n", cell.trim())),
        }
    }

    /// As a cell says it.
    pub fn words(&self) -> String {
        match self {
            Num::Given(x) => x.to_string(),
            Num::Param(p) => p.words(),
        }
    }
}

/// The project's parameter tables a schedule may read, by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Params {
    pub tables: Vec<(String, Arc<ParameterTable>)>,
}

impl Params {
    pub fn new(tables: Vec<(String, Arc<ParameterTable>)>) -> Params {
        Params { tables }
    }

    /// A table by its name as written, else case aside.
    pub fn named(&self, name: &str) -> Option<(&str, &ParameterTable)> {
        let name = name.trim();
        self.tables
            .iter()
            .find(|(n, _)| n == name)
            .or_else(|| self.tables.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)))
            .map(|(n, t)| (n.as_str(), t.as_ref()))
    }

    /// A parameter's column read for every leaf of the table: each leaf's first row that fits and gives the column. A
    /// table not in the project, a column it hasn't, or a filter naming nothing the table has (a level, a field, a
    /// grouping made already, or `range`) is refused.
    pub fn read(&self, table: &Table, p: &ParamRef) -> Result<ParamRead, String> {
        let Some((name, t)) = self.named(&p.table) else {
            let names: Vec<&str> = self.tables.iter().map(|(n, _)| n.as_str()).collect();
            return Err(format!(
                "no parameter table named {}{}",
                p.table,
                if names.is_empty() { " (the project has none)".to_string() } else { format!(" (the project has {})", names.join(", ")) }
            ));
        };
        // One by that very name, else the one the cell moves (`lag_days × 1.1`, 0137).
        let found = t.column(&p.column).map(|c| (c, Move::NONE)).or_else(|| moved(&p.column).and_then(|(name, m)| t.column(name).map(|c| (c, m))));
        let Some((column, by)) = found else {
            return Err(format!("{name} has no column {} (it has {})", p.column, t.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")));
        };
        let has = |k: &str| k.eq_ignore_ascii_case("range") || table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(k));
        if let Some(f) = t.filters.iter().find(|f| !has(f)) {
            return Err(format!("{name} filters on {f}, which isn't a level, field or grouping of the table (a grouping made by Groups rows above it counts)"));
        }
        let n = table.rows();
        let mut row_of: Vec<Option<u32>> = vec![None; n];
        let mut left = n;
        for (i, row) in t.rows.iter().enumerate() {
            if left == 0 {
                break;
            }
            let given = row.values.get(&column.name).or_else(|| row.values.iter().find(|(k, _)| k.eq_ignore_ascii_case(&column.name)).map(|(_, v)| v));
            if given.is_none() {
                continue;
            }
            let fitting = if row.when.values().all(|v| v.trim().is_empty()) { (0..n).collect() } else { rows_fitting(table, &row.when) };
            for leaf in fitting {
                if row_of[leaf].is_none() {
                    row_of[leaf] = Some(i as u32);
                    left -= 1;
                }
            }
        }
        let values = t.rows.iter().map(|row| row.values.iter().find(|(k, _)| k.eq_ignore_ascii_case(&column.name)).map(|(_, v)| if let ParamValue::Number(x) = v { ParamValue::Number(by.of(*x)) } else { v.clone() }));
        let values: Vec<Option<ParamValue>> = values.collect();
        if !by.is_none()
            && let Some(row) = values.iter().position(|v| matches!(v, Some(ParamValue::Text(_))))
        {
            return Err(format!("{} moves words: {name} row {} gives {} as words, not a number", p.words(), row + 1, column.name));
        }
        Ok(ParamRead { param: ParamRef { table: name.to_string(), column: column.name.clone() }, unit: column.unit.clone(), row_of, values })
    }

    /// A row in words for a trace: `Area settings row 2, Area: South`.
    pub fn row_said(&self, table: &str, row: usize) -> String {
        let Some((name, t)) = self.named(table) else { return format!("{table} row {}", row + 1) };
        let filters: Vec<String> = t.rows.get(row).map(|r| r.when.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| format!("{k}: {v}")).collect()).unwrap_or_default();
        if filters.is_empty() { format!("{name} row {}", row + 1) } else { format!("{name} row {}, {}", row + 1, filters.join("; ")) }
    }
}

/// A parameter's column read for every leaf.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamRead {
    /// The table and column, named as the project has them.
    pub param: ParamRef,
    /// The column's unit.
    pub unit: String,
    /// Each leaf's row of the table (from 0), none where no row gives it.
    row_of: Vec<Option<u32>>,
    /// Each row's value in the column.
    values: Vec<Option<ParamValue>>,
}

impl ParamRead {
    /// A leaf's value and the row (from 0) that gave it.
    pub fn at(&self, leaf: usize) -> Option<(&ParamValue, usize)> {
        let row = self.row_of.get(leaf).copied().flatten()? as usize;
        self.values[row].as_ref().map(|v| (v, row))
    }

    /// A leaf's value as a number and its row, or why there's none: no row gives it, or it's words. `leaf` names the
    /// leaf in words.
    pub fn number(&self, leaf: usize, said: impl Fn() -> String) -> Result<(f64, usize), String> {
        match self.at(leaf) {
            Some((ParamValue::Number(x), row)) => Ok((*x, row)),
            Some((ParamValue::Text(w), row)) => Err(format!("{} row {} gives {} as {w:?}, words, not a number", self.param.table, row + 1, self.param.column)),
            None => Err(self.none_for(&said())),
        }
    }

    /// A leaf's value as words (a number written as it reads) and its row, or why there's none.
    pub fn word(&self, leaf: usize, said: impl Fn() -> String) -> Result<(String, usize), String> {
        match self.at(leaf) {
            Some((ParamValue::Number(x), row)) => Ok((x.to_string(), row)),
            Some((ParamValue::Text(w), row)) => Ok((w.clone(), row)),
            None => Err(self.none_for(&said())),
        }
    }

    fn none_for(&self, leaf: &str) -> String {
        format!("no row of {} gives {} for {leaf}", self.param.table, self.param.column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::tests::strip_table;
    use zd_core::{ParameterRow, TableColumn, ValueColumn};

    pub(crate) fn area_settings() -> ParameterTable {
        let row = |area: &str, n: Option<f64>, lag: f64| ParameterRow {
            when: if area.is_empty() { Default::default() } else { [("Area".to_string(), area.to_string())].into() },
            values: n.map(|n| ("n".to_string(), ParamValue::Number(n))).into_iter().chain([("lag_days".to_string(), ParamValue::Number(lag))]).collect(),
        };
        ParameterTable {
            filters: vec!["Area".into()],
            columns: vec![ValueColumn::number("n", ""), ValueColumn::number("lag_days", "days")],
            rows: vec![row("North", Some(5.0), 2.0), row("South", Some(3.0), 4.0), row("", None, 1.0)],
        }
    }

    #[test]
    fn cells_read_as_numbers_or_a_parameter_s_column() {
        assert_eq!(ParamRef::read("Area settings › lag_days"), Some(ParamRef { table: "Area settings".into(), column: "lag_days".into() }));
        assert_eq!(ParamRef::read(" Area settings > n "), Some(ParamRef { table: "Area settings".into(), column: "n".into() }));
        assert_eq!(ParamRef::read(">6000"), None, "a comparison is no parameter");
        assert_eq!(ParamRef::read("5"), None);
        assert_eq!(Num::read("5", "every").unwrap(), Num::Given(5.0));
        assert_eq!(Num::read("Area settings › n", "every").unwrap().words(), "Area settings › n");
        assert!(Num::read("five", "every").unwrap_err().starts_with("every is \"five\": a number, or a parameter's column"));
    }

    /// Two strips of three blocks, strip 1 North and strip 2 South: each leaf takes its area's row, and a column the
    /// first rows leave empty falls to the last.
    #[test]
    fn each_leaf_reads_the_first_row_its_words_fit() {
        let mut table = strip_table(2, 3);
        let n = table.rows();
        let strip = crate::inputs::words(table.column("Strip").unwrap());
        table.columns.push(TableColumn::text("Area", (0..n).map(|i| Some(if strip[i] == "1" { "North" } else { "South" }.to_string())).collect()));
        let params = Params::new(vec![("Area settings".into(), Arc::new(area_settings()))]);
        let n_read = params.read(&table, &ParamRef::read("area settings › N").unwrap()).unwrap();
        assert_eq!(n_read.param.words(), "Area settings › n", "named as the project has it");
        let first_south = (0..n).find(|&i| strip[i] == "2").unwrap();
        assert_eq!(n_read.number(0, String::new).unwrap(), (5.0, 0));
        assert_eq!(n_read.number(first_south, String::new).unwrap(), (3.0, 1));
        let lag = params.read(&table, &ParamRef::read("Area settings › lag_days").unwrap()).unwrap();
        assert_eq!((lag.number(first_south, String::new).unwrap(), lag.unit.as_str()), ((4.0, 1), "days"));
        assert_eq!(params.row_said("Area settings", 1), "Area settings row 2, Area: South");

        // A leaf no row fits is said, naming it.
        table.columns.last_mut().unwrap().values = zd_core::ColumnValues::Text(vec![Some("East".into()); n]);
        let n_read = params.read(&table, &ParamRef::read("Area settings › n").unwrap()).unwrap();
        assert_eq!(n_read.number(0, || "1 › B1 › U".into()).unwrap_err(), "no row of Area settings gives n for 1 › B1 › U");
        let lag = params.read(&table, &ParamRef::read("Area settings › lag_days").unwrap()).unwrap();
        assert_eq!(lag.number(0, String::new).unwrap(), (1.0, 2), "the last row, its filters blank, gives the rest");
    }

    #[test]
    fn a_table_column_or_filter_the_project_or_table_hasn_t_is_refused() {
        let table = strip_table(1, 2);
        let params = Params::new(vec![("Area settings".into(), Arc::new(area_settings()))]);
        let read = |cell: &str| params.read(&table, &ParamRef::read(cell).unwrap()).unwrap_err();
        assert_eq!(read("Haulage › km"), "no parameter table named Haulage (the project has Area settings)");
        assert_eq!(read("Area settings › size"), "Area settings has no column size (it has n, lag_days)");
        assert!(read("Area settings › n").starts_with("Area settings filters on Area, which isn't a level, field or grouping"));
    }
}
