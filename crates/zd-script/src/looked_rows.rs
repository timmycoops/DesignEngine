//! Any table looked up by a formula (the Build Plan's "Table calculations plan", TC1,
//! `docs/decisions/0150-formulas-read-anything.md`): `lookup("Costs", "cost", strip=row.strip)` on a table of rows, and
//! `on=` a date for the row in force that day, on it or on a parameter table.
//!
//! A parameter table's rows are rules read top down, so its first row that fits is the one; a table's rows are things, so
//! a key is the cell's own word or number, and rows that fit and don't agree are refused, never one of them taken.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use zd_core::{AttrValue, Attributes, ColumnValues, ParamValue, ParameterTable, Table};

use crate::lookups::{keys_words, script_value};
use crate::{RowSets, ScriptValue, dates};

/// The columns a date is looked for in, in order, where the formula doesn't say which.
const DATED: [&str; 3] = ["from", "date", "start"];

/// Rows by their words in some columns: made the first time those are looked up by, so many rows that each look one up
/// don't read the whole table each time.
type Index = Arc<HashMap<Vec<String>, Vec<u32>>>;

/// A table of rows a formula looks up, every column it reads there already worked out.
pub struct RowsTable {
    table: Arc<Table>,
    /// Those of its columns formulas gave.
    worked: Vec<String>,
    /// An index a set of columns.
    by: Mutex<Vec<(Vec<usize>, Index)>>,
    /// Its rows as `rows(of=…)` reads them, made the first time it does.
    sets: OnceLock<Arc<RowSets>>,
}

impl fmt::Debug for RowsTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RowsTable").field("rows", &self.table.rows()).finish()
    }
}

/// A cell as it's matched: its word, case and the spaces round it aside, or its number as it's written.
pub(crate) fn cell(values: &ColumnValues, row: usize) -> Option<String> {
    match values {
        ColumnValues::Text(v) => v[row].as_deref().map(str::trim).filter(|w| !w.is_empty()).map(str::to_lowercase),
        ColumnValues::Number(v) => v[row].map(number_word),
    }
}

fn number_word(x: f64) -> String {
    // 0 and -0 are one number.
    format!("{}", if x == 0.0 { 0.0 } else { x })
}

fn key_word(v: &AttrValue) -> String {
    match v {
        AttrValue::Number(x) => number_word(*x),
        AttrValue::Text(t) => t.trim().to_lowercase(),
        other => format!("{other:?}").to_lowercase(),
    }
}

/// The date a lookup is read on: its minutes and its words, and the column that holds the rows' dates where it's named.
pub(crate) struct On {
    pub at: i64,
    pub words: String,
    pub dated: Option<String>,
}

/// Which column holds the dates, of a table's names: the one named, or the first of from, date and start it has.
fn dated<'a>(name: &str, on: &On, names: &[&'a str]) -> Result<&'a str, String> {
    let find = |w: &str| names.iter().copied().find(|n| n.eq_ignore_ascii_case(w));
    match &on.dated {
        Some(d) => find(d).ok_or_else(|| format!("{name} has no column {d} to read dates from{}", crate::check::did_you_mean(d, names.iter().copied()))),
        None => DATED.iter().find_map(|d| find(d)).ok_or_else(|| format!("{name} has no column of dates named from, date or start: say which holds them, dated=\"…\"")),
    }
}

/// A row's date in minutes: an empty cell is in force from the start; words that aren't a date are refused.
fn row_date(name: &str, column: &str, row: usize, words: Option<&str>) -> Result<i64, String> {
    match words.map(str::trim).filter(|w| !w.is_empty()) {
        None => Ok(i64::MIN),
        Some(w) => dates::minutes_of(w).map(|(m, _)| m).ok_or_else(|| format!("{name} row {}: {column} is {w:?}, not a date like 2027-01-30", row + 1)),
    }
}

/// The rows whose date is the latest on or before the day, of these with theirs.
fn in_force(rows: Vec<(usize, i64)>, at: i64) -> Vec<usize> {
    let latest = rows.iter().map(|(_, d)| *d).filter(|d| *d <= at).max();
    rows.into_iter().filter(|(_, d)| Some(*d) == latest).map(|(r, _)| r).collect()
}

/// What was asked for, in words: `seam U, on 2027-05-20`.
fn asked(keys: &Attributes, on: Option<&On>) -> String {
    match on {
        None => keys_words(keys),
        Some(on) if keys.is_empty() => format!("on {}", on.words),
        Some(on) => format!("{}, on {}", keys_words(keys), on.words),
    }
}

impl RowsTable {
    /// A table with its columns formulas gave, by name.
    pub fn new(table: Arc<Table>, worked: Vec<String>) -> Self {
        RowsTable { table, worked, by: Mutex::default(), sets: OnceLock::new() }
    }

    pub(crate) fn sets(&self) -> Arc<RowSets> {
        let made = || {
            let not_here = self.table.calculated.iter().map(|c| c.name.clone()).filter(|n| self.table.column(n).is_none()).collect();
            Arc::new(RowSets::new(self.table.clone(), self.table.own_order(), self.worked.clone(), not_here))
        };
        self.sets.get_or_init(made).clone()
    }

    fn names(&self) -> Vec<&str> {
        self.table.columns.iter().map(|c| c.name.as_str()).collect()
    }

    fn at(&self, name: &str) -> Option<usize> {
        let columns = &self.table.columns;
        columns.iter().position(|c| c.name == name).or_else(|| columns.iter().position(|c| c.name.eq_ignore_ascii_case(name)))
    }

    pub(crate) fn has(&self, column: &str) -> bool {
        self.at(column).is_some()
    }

    /// What a row handed over whole is matched on: the table's levels, or its columns of words where it has none.
    pub(crate) fn matched_on(&self) -> Vec<String> {
        let levels = self.table.level_names();
        if !levels.is_empty() {
            return levels;
        }
        self.table.columns.iter().filter(|c| matches!(c.values, ColumnValues::Text(_))).map(|c| c.name.clone()).collect()
    }

    /// The rows whose cells in `columns` are `words`, in order.
    fn rows_with(&self, columns: &[usize], words: &[String]) -> Vec<u32> {
        if columns.is_empty() {
            return (0..self.table.rows() as u32).collect();
        }
        // Made with the lock held: rows are worked on every core, and each would make its own otherwise.
        let mut by = self.by.lock().expect("an index");
        let held = by.iter().find(|(c, _)| c == columns).map(|(_, i)| i.clone());
        let index = held.unwrap_or_else(|| {
            let mut index: HashMap<Vec<String>, Vec<u32>> = HashMap::new();
            for row in 0..self.table.rows() {
                let word: Option<Vec<String>> = columns.iter().map(|&c| cell(&self.table.columns[c].values, row)).collect();
                if let Some(word) = word {
                    index.entry(word).or_default().push(row as u32);
                }
            }
            let index = Arc::new(index);
            by.push((columns.to_vec(), index.clone()));
            index
        });
        drop(by);
        index.get(words).cloned().unwrap_or_default()
    }

    /// The value of `column` on the rows whose own cells are the keys, and the first of them; `on` a date, those in force
    /// that day. None of them, or some that don't agree, is refused.
    pub(crate) fn look_up(&self, name: &str, column: &str, keys: &Attributes, on: Option<&On>) -> Result<(usize, ScriptValue), String> {
        let missing = |what: &str, c: &str| format!("{name} has no column {c}{what}{}", crate::check::did_you_mean(c, self.names().into_iter()));
        let value = self.at(column).ok_or_else(|| missing("", column))?;
        let mut by: Vec<(usize, String)> = keys.iter().map(|(k, v)| self.at(k).map(|c| (c, key_word(v))).ok_or_else(|| missing(" to match", k))).collect::<Result<_, _>>()?;
        by.sort();
        let (columns, words): (Vec<usize>, Vec<String>) = by.into_iter().unzip();
        let given = |row: usize| match &self.table.columns[value].values {
            ColumnValues::Number(v) => v[row].map(ScriptValue::Number),
            ColumnValues::Text(v) => v[row].clone().filter(|w| !w.trim().is_empty()).map(ScriptValue::Text),
        };
        let mut rows: Vec<usize> = self.rows_with(&columns, &words).into_iter().map(|r| r as usize).filter(|&r| given(r).is_some()).collect();
        if let Some(on) = on {
            let d = dated(name, on, &self.names())?;
            let ColumnValues::Text(v) = &self.table.columns[self.at(d).expect("found by name")].values else {
                return Err(format!("{name}'s {d} holds numbers, not dates"));
            };
            rows = in_force(rows.into_iter().map(|r| row_date(name, d, r, v[r].as_deref()).map(|m| (r, m))).collect::<Result<_, _>>()?, on.at);
        }
        let Some((&first, rest)) = rows.split_first() else {
            return Err(format!("no row of {name} gives {column} for {}", asked(keys, on)));
        };
        let value = given(first).expect("kept above");
        if let Some(other) = rest.iter().filter_map(|&r| given(r)).find(|v| *v != value) {
            return Err(format!("{} rows of {name} fit {} and don't agree on {column} ({value}, {other}): give more keys, so one row fits", rows.len(), asked(keys, on)));
        }
        Ok((first, value))
    }
}

/// A parameter table's value in force on a day: of the rows that fit the keys and hold the column, the one with the
/// latest date on or before it, the first of them where two share a date. Its dates are a filter or a column of words.
pub(crate) fn parameter_on(name: &str, t: &ParameterTable, column: &str, keys: &Attributes, on: &On) -> Result<(usize, ScriptValue), String> {
    let names: Vec<&str> = t.filters.iter().map(String::as_str).chain(t.columns.iter().map(|c| c.name.as_str())).collect();
    let d = dated(name, on, &names)?;
    let held = |values: &std::collections::BTreeMap<String, ParamValue>, c: &str| values.iter().find(|(k, _)| k.eq_ignore_ascii_case(c)).map(|(_, v)| v.clone());
    let mut rows = Vec::new();
    for (i, row) in t.rows.iter().enumerate() {
        if held(&row.values, column).is_none() {
            continue;
        }
        let mut row = row.clone();
        let on_day = row.when.iter().find(|(k, _)| k.eq_ignore_ascii_case(d)).map(|(_, w)| w.clone());
        row.when.retain(|k, _| !k.eq_ignore_ascii_case(d));
        if !row.fits(keys) {
            continue;
        }
        let words = match on_day {
            Some(w) => Some(w),
            None => match held(&row.values, d) {
                Some(ParamValue::Text(w)) => Some(w),
                Some(ParamValue::Number(_)) => return Err(format!("{name}'s {d} holds numbers, not dates")),
                None => None,
            },
        };
        rows.push((i, row_date(name, d, i, words.as_deref())?));
    }
    let row = *in_force(rows, on.at).first().ok_or_else(|| format!("no row of {name} gives {column} for {}", asked(keys, Some(on))))?;
    Ok((row, script_value(&held(&t.rows[row].values, column).expect("kept above"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnInput, Declared, Event, FieldDecl, Formula, LookedUp, Lookups, UnitInput, values};
    use zd_core::TableColumn;

    /// What a strip costs a tonne, and a price by product from a date: thermal 104 $/t from the start, 94 from June.
    fn tables() -> Arc<Lookups> {
        let w = |v: &[&str]| v.iter().map(|s| (!s.is_empty()).then(|| s.to_string())).collect::<Vec<_>>();
        let n = |v: &[f64]| v.iter().map(|&x| Some(x)).collect::<Vec<_>>();
        let costs = Table { columns: vec![TableColumn::text("strip", w(&["1", "2", "2"])), TableColumn::text("digger", w(&["EX1", "EX1", "DL1"])), TableColumn::number("cost", "$/t", n(&[31.0, 28.0, 19.0]))], ..Default::default() }.with_levels_from_words();
        let prices = Table { columns: vec![TableColumn::text("product", w(&["thermal", "thermal", "coking"])), TableColumn::text("from", w(&["", "2027-06-01", ""])), TableColumn::number("price", "$/t", n(&[104.0, 94.0, 210.0]))], ..Default::default() };
        let rules = ParameterTable::from_csv("when product,when from,price ($/t)\nthermal,,104\nthermal,2027-06-01,94\n,,80\n").unwrap();
        let rows = |t| LookedUp::Rows(Arc::new(RowsTable::new(Arc::new(t), Vec::new())));
        Arc::new(Lookups { own: Vec::new(), named: vec![("Costs".into(), rows(costs)), ("Prices".into(), rows(prices)), ("Price rules".into(), LookedUp::Parameters(Arc::new(rules)))], ..Default::default() })
    }

    fn worked(expression: &str) -> Result<ScriptValue, String> {
        let declared = Declared { fields: vec![FieldDecl::number("x", ""), FieldDecl::number("strip_no", "")], labels: vec!["strip".into(), "digger".into(), "dug".into(), "never".into()], lookups: tables(), ..Default::default() };
        let f = Formula::compile(&format!("def formula(row, p):\n    row.x = {expression}\n"), declared).map_err(|p| p[0].message.clone())?;
        let text = |w: &str| ScriptValue::Text(w.into());
        let unit = UnitInput { fields: values([("strip", text("2")), ("digger", text("DL1")), ("dug", text("2027-07-01 06:00")), ("strip_no", ScriptValue::Number(1.0))]), block: values([]), parameters: values([]), section: None, rom_coal: None };
        let ran = f.run(&ColumnInput { units: vec![unit], ..Default::default() }, &[0]).map_err(|p| p.message)?;
        Ok(ran[0].get("x").cloned().unwrap_or(ScriptValue::None))
    }

    fn number(expression: &str) -> f64 {
        match worked(expression) {
            Ok(ScriptValue::Number(x)) => x,
            other => panic!("{expression}: {other:?}"),
        }
    }

    /// A row found by its own cells: strip 2's dragline at 19 $/t, strip 1 by its number at 31, the whole row's levels at
    /// 19. Strip 2 alone has two costs, and is refused with both, never the first taken.
    #[test]
    fn a_row_of_any_table_is_found_by_its_own_words() {
        assert_eq!(number(r#"lookup("Costs", "cost", strip=row.strip, digger="dl1")"#), 19.0);
        assert_eq!(number(r#"lookup("Costs", "cost", strip=row.strip_no)"#), 31.0);
        assert_eq!(number(r#"lookup("Costs", "cost", row)"#), 19.0);
        assert_eq!(number(r#"lookup("Costs", "cost", strip="9", default=0)"#), 0.0);
        let stops = |e: &str| worked(e).unwrap_err();
        assert_eq!(stops(r#"lookup("Costs", "cost", strip="2")"#), "2 rows of Costs fit strip 2 and don't agree on cost (28, 19): give more keys, so one row fits");
        assert_eq!(stops(r#"lookup("Costs", "cost", strip="2", default=0)"#), stops(r#"lookup("Costs", "cost", strip="2")"#), "a default is for no row, not for two");
        assert_eq!(stops(r#"lookup("Costs", "cost", strip="9")"#), "no row of Costs gives cost for strip 9");
        assert_eq!(stops(r#"lookup("Costs", "price", strip="1")"#), "Costs has no column price");
        assert_eq!(stops(r#"lookup("Costs", "cost", strips="1")"#), "Costs has no column strips to match (did you mean `strip`?)");
    }

    /// The price in force on a day, on a table of rows and on a parameter table alike: $104 on 20 May, $94 on 1 June
    /// itself and on 1 July. An empty date is in force from the start.
    #[test]
    fn a_price_is_the_one_in_force_that_day() {
        for table in ["Prices", "Price rules"] {
            for (day, price) in [("2027-05-20", 104.0), ("2027-05-31 23:59", 104.0), ("2027-06-01", 94.0), ("2027-07-01", 94.0)] {
                assert_eq!(number(&format!(r#"lookup("{table}", "price", product="thermal", on="{day}")"#)), price, "{table} on {day}");
            }
            assert_eq!(number(&format!(r#"lookup("{table}", "price", product="thermal", on=row.dug, dated="from")"#)), 94.0);
            assert_eq!(number(&format!(r#"lookup("{table}", "price", product="thermal", on=row.never, default=7)"#)), 7.0, "not dug, so no day to read it on");
            assert!(worked(&format!(r#"lookup("{table}", "price", product="thermal", on="June")"#)).unwrap_err().contains("reads a date like"));
        }
        assert!(worked(r#"lookup("Costs", "cost", strip="1", on="2027-05-20")"#).unwrap_err().starts_with("Costs has no column of dates"));
    }

    /// 20 May to 1 July 2027 is 42 days, and from 6 am 41.75; 14 days on from 20 May is 3 June.
    #[test]
    fn dates_are_counted_and_moved_in_a_formula() {
        assert_eq!(number(r#"days("2027-05-20", "2027-07-01")"#), 42.0);
        assert_eq!(number(r#"days("2027-07-01", "2027-05-20")"#), -42.0);
        assert_eq!(number(r#"days("2027-05-20 06:00", "2027-07-01")"#), 41.75);
        assert_eq!(number(r#"1 if add_days("2027-05-20", 14) == "2027-06-03" else 0"#), 1.0);
        assert_eq!(number(r#"1 if add_days("2027-05-20", 0.5) == "2027-05-20 12:00" else 0"#), 1.0);
        assert_eq!(number(r#"1 if month(row.dug) == "2027-07" else 0"#), 1.0);
        assert_eq!(number("year(row.dug)"), 2_027.0);
        assert!(worked("days(row.never, row.dug)").unwrap_err().contains("no date here"));
    }

    /// A lookup traced says its table, its row, its keys and the day it was read on.
    #[test]
    fn a_lookup_on_a_day_says_which_row_it_read() {
        let declared = Declared { fields: vec![FieldDecl::number("x", "")], lookups: tables(), ..Default::default() };
        let f = Formula::compile("def formula(row):\n    row.x = lookup(\"Prices\", \"price\", product=\"thermal\", on=\"2027-07-01\")\n", declared).unwrap();
        let unit = UnitInput { fields: values([]), block: values([]), parameters: values([]), section: None, rom_coal: None };
        let traced = f.trace(&ColumnInput { units: vec![unit], ..Default::default() }, 0);
        assert!(traced.events.contains(&Event::Read { what: "lookup Prices row 2: price (product thermal, on 2027-07-01)".into(), value: ScriptValue::Number(94.0) }), "{:?}", traced.events);
    }
}
