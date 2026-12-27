//! Calculated columns (the Build Plan's "Tables and scripts plan", decision 6, `docs/decisions/0099-tables-and-scripts.md`):
//! a column worked out from each row of a table by a formula, as a reserves dataflow's formula steps are (0077), the row
//! handed over as a formula's unit is: `def formula(row, p): row.strip_ratio = row["Insitu\\Waste\\volume"] / …`.
//!
//! A formula reads the row's numbers by their columns, its words, and the parameter tables the column names, a row's
//! parameters the first row of them that fits its words and numbers, as a row dataflow's are (`row_units`, decision
//! 0129, workstream 4). It's checked as formulas are, every problem on its line, and
//! traced on one row line by line. A group's value is worked again on the group's own inputs, each added up by its rule
//! (a ratio's way), or worked on each row and then added up (summed, the largest, the smallest, or weighted by a column).

use std::sync::Arc;

use serde::Serialize;
use zd_core::{CalculatedColumn, FieldRule, ColumnValues, ObjectId, ParameterTable, Table};
use zd_script::{ColumnInput, Declared, FieldDecl, Formula, Problem, ScriptValue, UnitInput};

use crate::builtin::{FormulaTraceView, TraceLineView};
use crate::builtin::FormulaProblem;
use crate::reserves_view::add_up_column;
use crate::row_units;

/// The project's objects a calculated column reads, by id: its parameter tables and the scripts it loads.
pub type ParameterLookup<'a> = &'a dyn ReadById;

/// Where a calculated column's parameter tables and scripts are read from: the project, what a run reads (each recorded
/// as an input), or any function from an id to its object.
pub trait ReadById {
    fn held(&self, id: ObjectId) -> Option<Arc<zd_core::Object>>;

    /// The name it had last where it's gone, to say which it was (decision 0059).
    fn last_name(&self, _id: ObjectId) -> Option<String> {
        None
    }
}

impl<F: Fn(ObjectId) -> Option<Arc<zd_core::Object>>> ReadById for F {
    fn held(&self, id: ObjectId) -> Option<Arc<zd_core::Object>> {
        self(id)
    }
}

impl ReadById for zd_core::Project {
    fn held(&self, id: ObjectId) -> Option<Arc<zd_core::Object>> {
        self.object(id).cloned()
    }

    fn last_name(&self, id: ObjectId) -> Option<String> {
        self.last_name(id).map(String::from)
    }
}

impl ReadById for crate::Inputs<'_> {
    fn held(&self, id: ObjectId) -> Option<Arc<zd_core::Object>> {
        self.object(id).ok().cloned()
    }

    fn last_name(&self, id: ObjectId) -> Option<String> {
        self.project().last_name(id).map(String::from)
    }
}

/// The names a calculated column's formula is given: every number column of the table, and the column itself, which it
/// sets; every word column as a label; and its parameter tables' columns.
pub fn declared(table: &Table, column: &CalculatedColumn, parameters: &[Arc<ParameterTable>]) -> Declared {
    let mut fields: Vec<FieldDecl> = table
        .columns
        .iter()
        .filter(|c| matches!(c.values, ColumnValues::Number(_)))
        .map(|c| FieldDecl::number(&c.name, &c.unit))
        .collect();
    fields.push(FieldDecl::number(&column.name, &column.unit));
    let labels = table.columns.iter().filter(|c| matches!(c.values, ColumnValues::Text(_))).map(|c| c.name.clone()).collect();
    let mut params: Vec<FieldDecl> = Vec::new();
    for t in parameters {
        for c in &t.columns {
            if !params.iter().any(|p| p.name == c.name) {
                params.push(if c.text { FieldDecl::text(&c.name) } else { FieldDecl::number(&c.name, &c.unit) });
            }
        }
    }
    Declared { fields, labels, parameters: params, libraries: Default::default(), lookups: Default::default() }
}

/// A calculated column ready to work out: its formula compiled against the table, its parameter tables, and the
/// table's columns it reads.
pub struct Calc<'a> {
    pub column: &'a CalculatedColumn,
    formula: Formula,
    parameters: Vec<Arc<ParameterTable>>,
    /// The number columns its formula reads, read off its source: only those are handed over.
    reads: Vec<String>,
    /// The columns its parameter tables' rows filter on: what a row is matched on.
    keys: std::collections::HashSet<String>,
}

/// Its parameter tables, by the ids it names; one gone is said by the name it had last.
pub fn parameter_tables(column: &CalculatedColumn, lookup: ParameterLookup<'_>) -> Result<Vec<Arc<ParameterTable>>, String> {
    column
        .parameters
        .iter()
        .map(|&id| match lookup.held(id).map(|o| o.body.clone()) {
            Some(zd_core::Body::ParameterTable(t)) => Ok(t),
            _ => Err(match lookup.last_name(id) {
                Some(name) => format!("it reads {name}, a parameter table since deleted"),
                None => "it reads a parameter table since deleted".to_string(),
            }),
        })
        .collect()
}

/// The formula compiled against the table: every problem with its line, any one refusing it.
pub fn compile<'a>(table: &Table, column: &'a CalculatedColumn, lookup: ParameterLookup<'_>) -> Result<Calc<'a>, Vec<Problem>> {
    let parameters = parameter_tables(column, lookup).map_err(|e| vec![Problem { message: e, line: None, unit: None }])?;
    let mut names = declared(table, column, &parameters);
    names.libraries = crate::builtin::libraries_of(&|id| lookup.held(id), &column.scripts).map_err(|e| vec![Problem { message: e, line: None, unit: None }])?;
    let named = crate::builtin::lookups_by_id(&|id| lookup.held(id), &column.lookups, &column.lookup_names).map_err(|e| vec![Problem { message: e, line: None, unit: None }])?;
    names.lookups = Arc::new(zd_script::Lookups { own: parameters.clone(), named });
    let formula = Formula::compile(&column.script, names)?;
    let numbers: Vec<&str> = table.columns.iter().filter(|c| matches!(c.values, ColumnValues::Number(_))).map(|c| c.name.as_str()).collect();
    // The columns it names by dot, and those in brackets (`row["ROM ratio"]`), as a row dataflow's formula step reads them.
    let mut reads: Vec<String> = formula.fields_read().into_iter().filter(|f| numbers.contains(&f.as_str())).collect();
    for n in &numbers {
        if row_units::names_in_quotes(&column.script, n) && !reads.iter().any(|r| r == n) {
            reads.push(n.to_string());
        }
    }
    // A name read in a way the source scan can't see (built up in a loop): every number column, to be safe.
    if reads.is_empty() || row_units::reads_names_worked_out(&column.script) {
        reads = numbers.iter().map(|n| n.to_string()).collect();
    }
    let keys = row_units::filter_keys(&parameters);
    Ok(Calc { column, formula, parameters, reads, keys })
}

/// The unit a row is handed over as: the numbers it reads, its words, and its parameters, matched on its words and
/// numbers.
fn row_unit(table: &Table, calc: &Calc<'_>, row: usize) -> UnitInput {
    let fields = row_units::row_fields(table, row, &|c| matches!(c.values, ColumnValues::Text(_)) || calc.reads.contains(&c.name));
    row_units::unit_of(fields, row_units::parameters_for(&calc.parameters, &row_units::row_attributes(table, row, Some(&calc.keys))))
}

/// A group handed over as one unit: each number it reads added up over the group by its rule, each word where every row
/// has the same, and the parameters for the words and numbers every row of the group shares.
fn group_unit(table: &Table, calc: &Calc<'_>, rows: &[usize]) -> UnitInput {
    let mut fields: Vec<(&str, ScriptValue)> = Vec::new();
    for name in &calc.reads {
        fields.push((name.as_str(), add_up_column(table, name, rows).map_or(ScriptValue::None, ScriptValue::Number)));
    }
    for c in &table.columns {
        if let ColumnValues::Text(v) = &c.values {
            let mut all = rows.iter().map(|&r| v[r].as_deref().unwrap_or(""));
            let first = all.next().unwrap_or("");
            let same = !first.is_empty() && all.all(|w| w == first);
            fields.push((c.name.as_str(), if same { ScriptValue::Text(first.to_string()) } else { ScriptValue::None }));
        }
    }
    row_units::unit_of(fields, row_units::parameters_for(&calc.parameters, &row_units::group_attributes(table, rows, Some(&calc.keys))))
}

fn number(v: Option<&ScriptValue>) -> Option<f64> {
    match v {
        Some(ScriptValue::Number(x)) if x.is_finite() => Some(*x),
        _ => None,
    }
}

/// What working a column out said: rows the formula stopped on, by the first's row and line, and how many.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CalcSaid {
    pub column: String,
    pub stopped: usize,
    pub first: Option<String>,
}

/// The column worked out on each of `rows` (the rest none), and what stopped it where it stopped: a row the formula
/// stops on (a division by an empty coal, words where a number is) has no value, said, and the rest go on. Rows are run
/// a batch at a time, and only a batch the formula stops in a row at a time, so many such rows stay quick.
pub fn leaf_values(table: &Table, calc: &Calc<'_>, rows: &[usize], label: &dyn Fn(usize) -> String) -> (Vec<Option<f64>>, CalcSaid) {
    let mut values = vec![None; table.rows()];
    let mut said = CalcSaid { column: calc.column.name.clone(), ..Default::default() };
    let input = ColumnInput { units: rows.iter().map(|&r| row_unit(table, calc, r)).collect(), ..Default::default() };
    let (sets, stopped) = row_units::run_in_batches(&calc.formula, &input);
    for s in sets {
        values[rows[s.unit]] = number(s.get(&calc.column.name));
    }
    said.stopped = stopped.len();
    said.first = stopped.first().map(|(u, p)| row_units::stopped_words(&label(rows[*u]), p));
    (values, said)
}

/// The table with the calculated columns `wanted` names worked out on every row and written on a copy as numbers, for a
/// command that reads a table's columns by name (a schedule's process fields, rate fields and `where`s, decision 0120)
/// to read them as the grid shows them; none where it names none. A name a written column already has is left to that
/// column. One whose formula won't compile is refused, naming it; the rows a formula stops on have no value, said with
/// the first, as the grid says them.
pub fn with_worked_out(table: &Table, wanted: &dyn Fn(&str) -> bool, lookup: ParameterLookup<'_>) -> Result<(Option<Table>, Vec<String>), String> {
    let calcs: Vec<&CalculatedColumn> = table.calculated.iter().filter(|c| wanted(&c.name) && table.column(&c.name).is_none()).collect();
    if calcs.is_empty() {
        return Ok((None, Vec::new()));
    }
    let levels = zd_core::leaves::levels(table);
    let label = |r: usize| {
        let words: Vec<String> = levels
            .iter()
            .filter_map(|l| match table.column(l).map(|c| &c.values) {
                Some(ColumnValues::Text(v)) => v[r].clone().filter(|w| !w.is_empty()),
                _ => None,
            })
            .collect();
        if words.is_empty() { format!("row {}", r + 1) } else { words.join(" › ") }
    };
    let rows: Vec<usize> = (0..table.rows()).collect();
    let mut out = table.clone();
    let mut said = Vec::new();
    for c in calcs {
        let calc = compile(table, c, lookup).map_err(|p| format!("{}: {}", c.name, p.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("; ")))?;
        let (values, stops) = leaf_values(table, &calc, &rows, &label);
        if stops.stopped > 0 {
            said.push(format!("{}: no value on {} row{}, first {}", c.name, stops.stopped, if stops.stopped == 1 { "" } else { "s" }, stops.first.unwrap_or_default()));
        }
        // With its own rule, for what totals it: a path's pieces by their coal, say.
        out.columns.push(zd_core::TableColumn { rule: Some(c.rule.clone()).filter(|r| *r != FieldRule::FromInputs), ..zd_core::TableColumn::number(&c.name, &c.unit, values) });
        out.calculated.retain(|k| k.name != c.name);
    }
    Ok((Some(out), said))
}

/// A group's value: worked again on its own inputs, or its rows' values added up by the column's rule.
pub fn group_value(table: &Table, calc: &Calc<'_>, rows: &[usize], values: &[Option<f64>]) -> Option<f64> {
    match &calc.column.rule {
        FieldRule::FromInputs => {
            if rows.is_empty() {
                return None;
            }
            let input = ColumnInput { units: vec![group_unit(table, calc, rows)], ..Default::default() };
            calc.formula.run(&input, &[0]).ok().and_then(|sets| number(sets.first().and_then(|s| s.get(&calc.column.name))))
        }
        rule => zd_core::table_model::total(table, &calc.column.name, rule, values, rows),
    }
}

/// The formula traced on one row (decision 6, as 0077's formulas are): the row as it found it, the lines that ran with
/// their values, what it read and set, what it printed, and where it stopped. Nothing is kept.
pub fn trace_row(table: &Table, calc: &Calc<'_>, row: usize, label: &str) -> FormulaTraceView {
    let input = ColumnInput { units: vec![row_unit(table, calc, row)], ..Default::default() };
    let before = calc
        .reads
        .iter()
        .map(|n| match table.column(n).map(|c| &c.values) {
            Some(ColumnValues::Number(v)) => (n.clone(), v[row]),
            _ => (n.clone(), None),
        })
        .collect();
    let trace = calc.formula.trace(&input, 0);
    let show = |v: &ScriptValue| v.to_string();
    FormulaTraceView {
        block: label.to_string(),
        unit: calc.column.name.clone(),
        fits: true,
        before,
        lines: trace.lines.into_iter().map(|l| TraceLineView { line: l.line, text: l.text, values: l.values }).collect(),
        reads: trace.events.iter().filter_map(|e| match e {
            zd_script::Event::Read { what, value } => Some((what.clone(), show(value))),
            _ => None,
        }).collect(),
        sets: trace.sets.iter().map(|(k, v)| (k.clone(), show(v))).collect(),
        said: trace.said,
        stopped: trace.stopped.map(|p| FormulaProblem { message: p.message, line: p.line }),
    }
}

/// What a calculated column's formula may use, for its editor and Copy for AI: the table's numbers with their units,
/// its words, and the parameters with theirs (words marked). Names only, never a value.
#[derive(Debug, Clone, Serialize)]
pub struct CalcNames {
    pub fields: Vec<(String, String)>,
    pub labels: Vec<String>,
    pub parameters: Vec<(String, String, bool)>,
}

/// A calculated column checked: its problems, each on its line, and the names it may use.
#[derive(Debug, Clone, Serialize)]
pub struct CalcCheck {
    pub problems: Vec<FormulaProblem>,
    pub names: CalcNames,
}

pub fn check(table: &Table, column: &CalculatedColumn, lookup: ParameterLookup<'_>) -> CalcCheck {
    let parameters = parameter_tables(column, lookup).unwrap_or_default();
    let d = declared(table, column, &parameters);
    let names = CalcNames {
        fields: d.fields.iter().filter(|f| f.name != column.name).map(|f| (f.name.clone(), f.unit.clone())).collect(),
        labels: d.labels.clone(),
        parameters: d.parameters.iter().map(|p| (p.name.clone(), p.unit.clone(), p.kind == zd_script::Kind::Text)).collect(),
    };
    let mut problems = match compile(table, column, lookup) {
        Ok(_) => Vec::new(),
        Err(p) => p.into_iter().map(|p| FormulaProblem { message: p.message, line: p.line }).collect(),
    };
    if problems.is_empty() && !row_units::sets_on_the_row(&column.script, &column.name) {
        problems.push(FormulaProblem { message: format!("the formula never sets `{0}`, so the column has no value: set it, `{0} = …`", row_units::on_the_row(&column.name)), line: None });
    }
    CalcCheck { problems, names }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table_grid::{Cell, GridAsk, grid_with};
    use zd_core::TableColumn;
    use zd_core::FieldRule;

    /// Two blocks of strip 1 at 100 m³ of waste over 10 t of coal and 300 over 50, ash 10 and 20; B3 of strip 2 with no
    /// coal at all.
    fn made_up() -> Table {
        let w = |v: &[&str]| v.iter().map(|s| Some(s.to_string())).collect::<Vec<_>>();
        let n = |v: &[f64]| v.iter().map(|&x| Some(x)).collect::<Vec<_>>();
        Table {
            columns: vec![
                TableColumn::text("strip", w(&["1", "1", "2"])),
                TableColumn::text("block", w(&["B1", "B2", "B3"])),
                TableColumn::text("seam", w(&["U", "U", "L"])),
                TableColumn::adding("Insitu\\Waste\\volume", "m3", FieldRule::AddsUp, n(&[100.0, 300.0, 50.0])),
                TableColumn::adding("Insitu\\Coal\\tonnes", "t", FieldRule::AddsUp, n(&[10.0, 50.0, 0.0])),
                TableColumn::number("Insitu\\Coal\\ash", "%", n(&[10.0, 20.0, 15.0])),
            ],
            calculated: Vec::new(),
            objects: false,
            ..Default::default()
        }
        .with_levels_from_words()
    }

    fn calc(name: &str, script: &str, adds: zd_core::FieldRule) -> CalculatedColumn {
        CalculatedColumn { name: name.into(), unit: String::new(), script: script.into(), rule: adds, parameters: Vec::new(), scripts: Vec::new(), lookups: Vec::new(), lookup_names: Vec::new() }
    }

    const RATIO: &str = "def formula(row):\n    row.strip_ratio = row[\"Insitu\\\\Waste\\\\volume\"] / row[\"Insitu\\\\Coal\\\\tonnes\"]\n";

    fn none(_: ObjectId) -> Option<Arc<zd_core::Object>> {
        None
    }

    fn numbers(cells: &[Option<Cell>]) -> Vec<Option<f64>> {
        cells.iter().map(|c| match c {
            Some(Cell::Number(x)) => Some(*x),
            _ => None,
        }).collect()
    }

    /// Strip 1's waste over its coal again, the coal named as the formula runs beside the waste written out: 400 / 60.
    #[test]
    fn a_column_named_as_the_formula_runs_is_read() {
        let mut t = made_up();
        let script = "def formula(row):\n    what = \"tonnes\"\n    row.strip_ratio = row[\"Insitu\\\\Waste\\\\volume\"] / row[\"Insitu\\\\Coal\\\\\" + what]\n";
        t.calculated.push(calc("strip_ratio", script, zd_core::FieldRule::FromInputs));
        let g = grid_with(&t, &GridAsk { group: vec!["strip".into()], columns: vec!["strip_ratio".into()], ..Default::default() }, &none).unwrap();
        let strip = g.rows.iter().find(|r| r.label == "1").expect("strip 1");
        assert_eq!(numbers(&strip.cells)[0], Some(400.0 / 60.0));
    }

    #[test]
    fn a_ratio_adds_up_from_the_group_s_own_inputs_not_its_rows() {
        let mut t = made_up();
        t.calculated.push(calc("strip_ratio", RATIO, zd_core::FieldRule::FromInputs));
        let g = grid_with(&t, &GridAsk { group: vec!["strip".into()], open: vec![vec!["1".into()]], columns: vec!["strip_ratio".into()], ..Default::default() }, &none).unwrap();
        let ratios: Vec<(String, Option<f64>)> = g.rows.iter().map(|r| (r.label.clone(), numbers(&r.cells)[0])).collect();
        // Strip 1: 400 / 60 = 6.67, not the average 8 of its blocks' 10 and 6. B3 has no coal: no value, said.
        assert_eq!(ratios[1].0, "1");
        assert!((ratios[1].1.unwrap() - 400.0 / 60.0).abs() < 1e-12, "{ratios:?}");
        assert_eq!((ratios[2].1, ratios[3].1), (Some(10.0), Some(6.0)));
        assert_eq!(ratios[4], ("2".into(), None), "strip 2 has no coal");
        assert!((ratios[0].1.unwrap() - 450.0 / 60.0).abs() < 1e-12, "the total from its own inputs: {:?}", ratios[0]);
        assert_eq!(g.columns[0].kind, zd_core::ColumnKind::Calculated);
        assert_eq!(g.said.len(), 1);
        assert_eq!(g.said[0].split(" (line").next(), Some("strip_ratio: no value on 1 row, 2 B3 L"), "{:?}", g.said);
        assert!(g.said[0].contains("(line 2: "), "{:?}", g.said);
    }

    #[test]
    fn a_test_on_each_row_is_added_up_by_its_rule() {
        let mut t = made_up();
        let low = "def formula(row):\n    ash = row[\"Insitu\\\\Coal\\\\ash\"]\n    row.low_ash = row[\"Insitu\\\\Coal\\\\tonnes\"] if ash < 12 else 0\n";
        t.calculated.push(calc("low_ash", low, zd_core::FieldRule::AddsUp));
        t.calculated.push(calc("ash_by_tonnes", "def formula(row):\n    row.ash_by_tonnes = row[\"Insitu\\\\Coal\\\\ash\"]\n", zd_core::FieldRule::WeightedBy(zd_core::WeightBy::field("Insitu\\Coal\\tonnes"))));
        t.calculated.push(calc("most_ash", "def formula(row):\n    row.most_ash = row[\"Insitu\\\\Coal\\\\ash\"]\n", zd_core::FieldRule::Same(zd_core::SameTotal::Largest)));
        let g = grid_with(&t, &GridAsk { group: vec!["strip".into()], columns: vec!["low_ash".into(), "ash_by_tonnes".into(), "most_ash".into()], ..Default::default() }, &none).unwrap();
        let strip1 = numbers(&g.rows[1].cells);
        // 10 t under 12 % and 0; ash by tonnes (10 × 10 + 20 × 50) / 60; the largest 20.
        assert_eq!(strip1[0], Some(10.0));
        assert!((strip1[1].unwrap() - 1_100.0 / 60.0).abs() < 1e-12);
        assert_eq!(strip1[2], Some(20.0));
    }

    #[test]
    fn a_row_s_parameters_are_the_first_row_that_fits_its_words() {
        let mut t = made_up();
        let prices = Arc::new(ParameterTable::from_csv("when seam,price ($/t)\nU,80\n,60\n").unwrap());
        let id = ObjectId::new();
        let object = Arc::new(zd_core::Object { id, revision: 1, name: "prices".into(), layer: zd_core::LayerId::new(), provenance: zd_core::RunId::new(), attributes: Default::default(), body: zd_core::Body::ParameterTable(prices) });
        let lookup = |asked: ObjectId| (asked == id).then(|| object.clone());
        let mut value = calc("value", "def formula(row, p):\n    row.value = row[\"Insitu\\\\Coal\\\\tonnes\"] * p.price\n", zd_core::FieldRule::AddsUp);
        value.parameters = vec![id];
        t.calculated.push(value);
        let g = grid_with(&t, &GridAsk { columns: vec!["value".into()], ..Default::default() }, &lookup).unwrap();
        // U at $80: 800 + 4,000; L at the default $60 on no coal: 0.
        assert_eq!(numbers(&g.rows[0].cells)[0], Some(4_800.0));
        assert_eq!(numbers(&g.rows[3].cells)[0], Some(0.0));
    }

    /// A parameter row that filters on a number fits a row by that number, as it fits a unit of a block column
    /// (decision 0129, workstream 4): bench 4's rows lose 0.4 m, the rest 0.1 m. A group worked from its own inputs is
    /// matched on a number only where every one of its rows holds the same: strip 1, benches 3 and 4, takes the 0.1 m
    /// of any bench; strip 2, bench 4 alone, takes 0.4 m; the whole table 0.1 m.
    #[test]
    fn a_row_s_parameters_fit_its_numbers_and_a_group_s_only_what_every_row_shares() {
        let mut t = made_up();
        t.columns.push(TableColumn::number("bench", "", vec![Some(3.0), Some(4.0), Some(4.0)]));
        let losses = Arc::new(ParameterTable::from_csv("when bench,loss (m)\n4,0.4\n,0.1\n").unwrap());
        let id = ObjectId::new();
        let object = Arc::new(zd_core::Object { id, revision: 1, name: "losses".into(), layer: zd_core::LayerId::new(), provenance: zd_core::RunId::new(), attributes: Default::default(), body: zd_core::Body::ParameterTable(losses) });
        let lookup = |asked: ObjectId| (asked == id).then(|| object.clone());
        let mut loss = calc("loss", "def formula(row, p):\n    row.loss = p.loss\n", zd_core::FieldRule::FromInputs);
        loss.parameters = vec![id];
        t.calculated.push(loss);
        let g = grid_with(&t, &GridAsk { group: vec!["strip".into()], open: vec![vec!["1".into()], vec!["2".into()]], columns: vec!["loss".into()], ..Default::default() }, &lookup).unwrap();
        let got: Vec<(String, Option<f64>)> = g.rows.iter().map(|r| (r.label.clone(), numbers(&r.cells)[0])).collect();
        assert_eq!(got.iter().map(|(_, v)| *v).collect::<Vec<_>>(), [Some(0.1), Some(0.1), Some(0.1), Some(0.4), Some(0.4), Some(0.4)], "the table, strip 1, its B1 (bench 3) and B2 (bench 4), strip 2, its B3 (bench 4): {got:?}");
        assert_eq!((got[1].0.as_str(), got[4].0.as_str()), ("1", "2"));
        // And traced on a row, the same row of the table is read.
        let c = compile(&t, &t.calculated[0], &lookup).unwrap();
        assert_eq!(trace_row(&t, &c, 1, "1 B2 U").sets, [("loss".to_string(), "0.4".to_string())]);
    }

    /// A column named with spaces, a folder or a # is set in brackets, its backslashes doubled as a formula writes them:
    /// checked with nothing to say, and worked out, 10 and 50 t at 0.9 wet (decision 0099).
    #[test]
    fn a_column_s_name_may_have_spaces_a_folder_or_a_hash() {
        for (name, set) in [("wet tonnes", r#"row["wet tonnes"]"#), ("wet tonnes", "row['wet tonnes']"), ("Costs\\wet tonnes", r#"row["Costs\\wet tonnes"]"#), ("Truck # t", r#"row["Truck # t"]"#)] {
            let mut t = made_up();
            let c = calc(name, &format!("def formula(row):\n    {set} = row[\"Insitu\\\\Coal\\\\tonnes\"] * 0.9  # wet\n"), zd_core::FieldRule::AddsUp);
            let said: Vec<String> = check(&t, &c, &none).problems.into_iter().map(|p| p.message).collect();
            assert!(said.is_empty(), "{name}: {said:?}");
            t.calculated.push(c);
            let g = grid_with(&t, &GridAsk { columns: vec![name.into()], ..Default::default() }, &none).unwrap();
            assert!((numbers(&g.rows[0].cells)[0].unwrap() - 54.0).abs() < 1e-12, "{name}: {:?}", g.rows[0]);
        }
        // Never set, it's told how to: in brackets. A test of it (`==`), or its name in a comment, doesn't set it.
        for script in ["def formula(row):\n    x = 1\n", "def formula(row):\n    x = 1 if row[\"wet tonnes\"] == 1 else 0\n", "def formula(row):\n    x = 1  # row[\"wet tonnes\"] = 1\n"] {
            let said = check(&made_up(), &calc("wet tonnes", script, zd_core::FieldRule::AddsUp), &none).problems;
            assert_eq!(said.len(), 1, "{script}");
            assert_eq!(said[0].message, r#"the formula never sets `row["wet tonnes"]`, so the column has no value: set it, `row["wet tonnes"] = …`"#);
        }
    }

    /// A formula that names one column by dot and another in brackets is given both: 100 t at 0.9 wet and 200 at 0.8 are
    /// 90 and 160, and 250 worked row by row and added up.
    #[test]
    fn a_formula_is_given_the_columns_it_names_in_brackets_beside_those_by_dot() {
        for bracketed in ["row[\"wet share\"]", "row['wet share']", "row[ \"wet share\" ]"] {
            let mut t = Table {
                columns: vec![
                    TableColumn::text("block", vec![Some("B1".into()), Some("B2".into())]),
                    TableColumn::adding("tonnes", "t", FieldRule::AddsUp, vec![Some(100.0), Some(200.0)]),
                    TableColumn::number("wet share", "", vec![Some(0.9), Some(0.8)]),
                ],
                ..Default::default()
            }
            .with_levels_from_words();
            t.calculated.push(calc("wet", &format!("def formula(row):\n    row.wet = row.tonnes * {bracketed}\n"), zd_core::FieldRule::AddsUp));
            let g = grid_with(&t, &GridAsk { columns: vec!["wet".into()], ..Default::default() }, &none).unwrap();
            assert!(g.said.is_empty(), "{:?}", g.said);
            let got: Vec<f64> = g.rows.iter().map(|r| numbers(&r.cells)[0].unwrap()).collect();
            for (a, b) in got.iter().zip([250.0, 90.0, 160.0]) {
                assert!((a - b).abs() < 1e-12, "{got:?}");
            }
        }
    }

    #[test]
    fn a_formula_is_checked_and_traced_as_the_dataflow_s_are() {
        let t = made_up();
        let wrong = calc("strip_ratio", "def formula(row):\n    row.strip_ratio = row.Insitu_volume\n", zd_core::FieldRule::FromInputs);
        let checked = check(&t, &wrong, &none);
        assert_eq!(checked.problems.len(), 1);
        assert_eq!(checked.problems[0].line, Some(2));
        let never = calc("strip_ratio", "def formula(row):\n    x = 1\n", zd_core::FieldRule::FromInputs);
        assert!(check(&t, &never, &none).problems[0].message.contains("never sets `row.strip_ratio`"));
        assert!(check(&t, &calc("strip_ratio", RATIO, zd_core::FieldRule::FromInputs), &none).problems.is_empty());
        assert!(checked.names.fields.iter().any(|(n, u)| n == "Insitu\\Coal\\tonnes" && u == "t"));
        assert_eq!(checked.names.labels, ["strip", "block", "seam"]);

        let ratio = calc("strip_ratio", RATIO, zd_core::FieldRule::FromInputs);
        let c = compile(&t, &ratio, &none).unwrap();
        let traced = trace_row(&t, &c, 1, "1 B2 U");
        assert_eq!(traced.sets, [("strip_ratio".to_string(), "6".to_string())]);
        assert_eq!(traced.lines.iter().map(|l| l.line).collect::<Vec<_>>(), [2]);
        assert!(traced.stopped.is_none());
        let stopped = trace_row(&t, &c, 2, "2 B3 L");
        assert!(stopped.stopped.is_some_and(|p| p.line == Some(2)), "division by zero on B3");
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    use zd_core::TableColumn;

    /// Across batches: 600 rows, every third with no coal. Those 200 stop, said once with the first; the other 400 each
    /// have their own waste over coal, rows before and after a stop alike.
    #[test]
    fn rows_a_formula_stops_on_leave_the_rest_their_values() {
        let n = 600;
        let rows: Vec<usize> = (0..n).collect();
        let t = Table {
            columns: vec![
                TableColumn::text("block", rows.iter().map(|r| Some(format!("B{r}"))).collect()),
                TableColumn::number("waste", "m3", rows.iter().map(|&r| Some(r as f64 + 1.0)).collect()),
                TableColumn::number("coal", "m3", rows.iter().map(|&r| if r % 3 == 2 { None } else { Some(2.0) }).collect()),
            ],
            calculated: Vec::new(),
            objects: false,
            ..Default::default()
        };
        let c = CalculatedColumn { name: "ratio".into(), unit: String::new(), script: "def formula(row):\n    row.ratio = row.waste / row.coal\n".into(), rule: zd_core::FieldRule::AddsUp, parameters: Vec::new(), scripts: Vec::new(), lookups: Vec::new(), lookup_names: Vec::new() };
        let none = |_: ObjectId| -> Option<Arc<zd_core::Object>> { None };
        let calc = compile(&t, &c, &none).unwrap();
        let (values, said) = leaf_values(&t, &calc, &rows, &|r| format!("B{r}"));
        assert_eq!(said.stopped, 200);
        assert!(said.first.as_deref().unwrap_or("").starts_with("B2 (line 2: "), "{:?}", said.first);
        for r in rows {
            let want = if r % 3 == 2 { None } else { Some((r as f64 + 1.0) / 2.0) };
            assert_eq!(values[r], want, "row {r}");
        }
    }
}
