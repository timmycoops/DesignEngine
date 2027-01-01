//! The pit the formula tests share (the Build Plan's "Table calculations plan"): four strips of four blocks. Coal 1,261 kt
//! and waste 9,640 kBCM; coal sells at 104 $/t till July 2027 and 94 after, so revenue is 125,534 $k; waste at 7.20 $/BCM
//! and coal at 30 $/t cost 107,238 $k, leaving a margin of 18,296 $k.

#![allow(dead_code)]

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zd_commands::table_grid::{Cell, Grid, GridAsk, grid_with};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, FieldRule, ObjectId, ParameterTable, Table, TableColumn, TableLevel, WeightBy};

/// Sums of sixteen blocks' money in $k: exact but for rounding.
pub const TOLERANCE: f64 = 1e-9;

pub struct Put;

#[derive(Serialize, Deserialize)]
pub struct PutParams {
    name: String,
    #[serde(default)]
    table: Option<Table>,
    #[serde(default)]
    parameters: Option<ParameterTable>,
}

impl Command for Put {
    type Params = PutParams;
    const NAME: &'static str = "test.put";

    fn spec(&self) -> CommandSpec {
        CommandSpec { name: Self::NAME, summary: "put a table", inputs: Vec::new(), params: Vec::new(), outputs: Vec::new() }
    }

    fn run(&self, _: &Inputs<'_>, p: &PutParams) -> Result<Outcome, CommandError> {
        let body = match (&p.table, &p.parameters) {
            (Some(t), _) => Body::Table(Arc::new(t.clone())),
            (None, Some(t)) => Body::ParameterTable(Arc::new(t.clone())),
            _ => return Err(CommandError::Invalid("a table".into())),
        };
        Ok(Outcome::new(vec![Change::CreateAs { id: ObjectId::new(), name: p.name.clone(), layer: "tables".into(), attributes: Attributes::new(), body }]))
    }
}

pub fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, Put);
    Session::new(registry)
}

pub fn put(s: &mut Session, name: &str, table: &Table) -> ObjectId {
    let record = s.run("test.put", json!({ "name": name, "table": table })).unwrap();
    record.outputs.iter().find(|o| o.change == ChangeKind::Created).unwrap().id
}

pub fn words(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|w| (!w.is_empty()).then(|| w.to_string())).collect()
}

pub fn thousands(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().map(|x| Some(*x * 1_000.0)).collect()
}

pub const COAL: [f64; 16] = [78.0, 82.0, 75.0, 70.0, 80.0, 84.0, 77.0, 71.0, 83.0, 86.0, 78.0, 72.0, 84.0, 88.0, 80.0, 73.0];
pub const WASTE: [f64; 16] = [420.0, 440.0, 460.0, 510.0, 500.0, 520.0, 560.0, 610.0, 590.0, 620.0, 660.0, 720.0, 690.0, 730.0, 770.0, 840.0];
pub const ASH: [f64; 16] = [16.2, 15.4, 17.8, 21.5, 16.8, 15.9, 18.6, 23.1, 17.1, 16.4, 19.2, 24.4, 17.5, 16.9, 20.3, 25.2];
/// The day each block's coal is out: strip 2's B4 on 20 May, strip 3's B2 on 1 July, the day the price drops.
pub const OUT: [&str; 16] = [
    "2027-01-20", "2027-02-05", "2027-02-21", "2027-03-09", "2027-03-25", "2027-04-10", "2027-04-30", "2027-05-20", "2027-06-10", "2027-07-01", "2027-07-22", "2027-08-12", "2027-09-02", "2027-09-23", "2027-10-14",
    "2027-11-04",
];

pub fn pit() -> Table {
    let strips: Vec<String> = (0..16).map(|i| (i / 4 + 1).to_string()).collect();
    let blocks: Vec<String> = (0..16).map(|i| format!("B{}", i % 4 + 1)).collect();
    Table {
        columns: vec![
            TableColumn::text("strip", strips.into_iter().map(Some).collect()),
            TableColumn::text("block", blocks.into_iter().map(Some).collect()),
            TableColumn::adding("coal", "t", FieldRule::AddsUp, thousands(&COAL)),
            TableColumn::adding("waste", "BCM", FieldRule::AddsUp, thousands(&WASTE)),
            TableColumn::adding("ash", "%", FieldRule::WeightedBy(WeightBy { field: "coal".into(), times: None }), ASH.iter().map(|x| Some(*x)).collect()),
            TableColumn::text("coal_out", words(&OUT)),
        ],
        levels: vec![TableLevel::new("strip"), TableLevel::new("block")],
        ..Default::default()
    }
}

/// What things cost, a row each, and the price from each date, both plain tables of rows.
pub fn costs() -> Table {
    Table { columns: vec![TableColumn::text("what", words(&["waste", "coal"])), TableColumn::number("rate", "$", vec![Some(7.2), Some(30.0)])], ..Default::default() }
}

pub fn prices() -> Table {
    Table { columns: vec![TableColumn::text("from", words(&["2027-01-01", "2027-07-01", "2028-01-01"])), TableColumn::number("thermal", "$/t", vec![Some(104.0), Some(94.0), Some(98.0)])], ..Default::default() }
}

pub fn column(name: &str, script: &str, rule: Value) -> Value {
    json!({ "name": name, "script": script, "rule": rule })
}

pub fn sum() -> Value {
    json!({ "by": "sum" })
}

pub fn again() -> Value {
    json!({ "by": "from_inputs" })
}

pub const REVENUE: &str = r#"row.coal * lookup("Prices", "thermal", on=row.coal_out) / 1000"#;
pub const COST: &str = r#"(row.waste * lookup("Costs", "rate", what="waste") + row.coal * lookup("Costs", "rate", what="coal")) / 1000"#;

/// The pit with revenue, cost and margin put on by their formulas, each a line.
pub fn planned() -> (Session, ObjectId) {
    let mut s = session();
    put(&mut s, "Costs", &costs());
    put(&mut s, "Prices", &prices());
    let id = put(&mut s, "Blocks", &pit());
    for (name, script, rule) in [("revenue", REVENUE, sum()), ("cost", COST, sum()), ("margin", "row.revenue - row.cost", again()), ("strip_ratio", "=row.waste / row.coal", again())] {
        s.run("table.calculate", json!({ "table": id, "column": column(name, script, rule) })).unwrap();
    }
    (s, id)
}

pub fn table(s: &Session, id: ObjectId) -> Table {
    match &s.project().object(id).unwrap().body {
        Body::Table(t) => (**t).clone(),
        _ => panic!("a table"),
    }
}

pub fn grid(s: &Session, id: ObjectId, columns: &[&str], open: bool) -> Grid {
    let open = if open { (1..=4).map(|k| vec![k.to_string()]).collect() } else { Vec::new() };
    let ask = GridAsk { group: vec!["strip".into()], open, columns: columns.iter().map(|c| c.to_string()).collect(), ..Default::default() };
    grid_with(&table(s, id), &ask, s.project()).unwrap()
}

pub fn number(c: &Option<Cell>) -> f64 {
    match c {
        Some(Cell::Number(x)) => *x,
        other => panic!("a number, not {other:?}"),
    }
}

pub fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= TOLERANCE * b.abs().max(1.0), "{what}: {a} against {b}");
}

pub fn refused(s: &mut Session, id: ObjectId, name: &str, script: &str) -> String {
    s.run("table.calculate", json!({ "table": id, "column": column(name, script, sum()) })).unwrap_err().to_string()
}
