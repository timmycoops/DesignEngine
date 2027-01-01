//! Formulas that read anything (the Build Plan's "Table calculations plan", TC1,
//! `docs/decisions/0150-formulas-read-anything.md`): one formula reading others, words and dates as answers, other tables
//! looked up, and how a cell was worked out, all through the grid and `table.calculate` as the app uses them.
//!
//! The pit: four strips of four blocks. Coal 1,261 kt and waste 9,640 kBCM, so a strip ratio of 9,640 / 1,261 = 7.645,
//! where an average of the blocks' own ratios says 7.681. Coal sells at 104 $/t till July 2027 and 94 after: 700 kt is out
//! by then, so revenue is 700 × 104 + 561 × 94 = 125,534 $k. Waste at 7.20 $/BCM and coal at 30 $/t cost 107,238 $k,
//! leaving a margin of 18,296 $k.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zd_commands::table_calc::{bound, check, check_typed, trace, with_worked_out};
use zd_commands::table_grid::{Cell, Grid, GridAsk, grid_with, rows_under};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, Session};
use zd_core::{Attributes, Body, CalculatedColumn, Change, ChangeKind, ColumnValues, FieldRule, ObjectId, ParameterTable, Table, TableColumn, TableLevel, WeightBy};

/// Sums of sixteen blocks' money in $k: exact but for rounding.
const TOLERANCE: f64 = 1e-9;

struct Put;

#[derive(Serialize, Deserialize)]
struct PutParams {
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

fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, Put);
    Session::new(registry)
}

fn put(s: &mut Session, name: &str, table: &Table) -> ObjectId {
    let record = s.run("test.put", json!({ "name": name, "table": table })).unwrap();
    record.outputs.iter().find(|o| o.change == ChangeKind::Created).unwrap().id
}

fn words(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|w| (!w.is_empty()).then(|| w.to_string())).collect()
}

fn thousands(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().map(|x| Some(*x * 1_000.0)).collect()
}

const COAL: [f64; 16] = [78.0, 82.0, 75.0, 70.0, 80.0, 84.0, 77.0, 71.0, 83.0, 86.0, 78.0, 72.0, 84.0, 88.0, 80.0, 73.0];
const WASTE: [f64; 16] = [420.0, 440.0, 460.0, 510.0, 500.0, 520.0, 560.0, 610.0, 590.0, 620.0, 660.0, 720.0, 690.0, 730.0, 770.0, 840.0];
const ASH: [f64; 16] = [16.2, 15.4, 17.8, 21.5, 16.8, 15.9, 18.6, 23.1, 17.1, 16.4, 19.2, 24.4, 17.5, 16.9, 20.3, 25.2];
/// The day each block's coal is out: strip 2's B4 on 20 May, strip 3's B2 on 1 July, the day the price drops.
const OUT: [&str; 16] = [
    "2027-01-20", "2027-02-05", "2027-02-21", "2027-03-09", "2027-03-25", "2027-04-10", "2027-04-30", "2027-05-20", "2027-06-10", "2027-07-01", "2027-07-22", "2027-08-12", "2027-09-02", "2027-09-23", "2027-10-14",
    "2027-11-04",
];

fn pit() -> Table {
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
fn costs() -> Table {
    Table { columns: vec![TableColumn::text("what", words(&["waste", "coal"])), TableColumn::number("rate", "$", vec![Some(7.2), Some(30.0)])], ..Default::default() }
}

fn prices() -> Table {
    Table { columns: vec![TableColumn::text("from", words(&["2027-01-01", "2027-07-01", "2028-01-01"])), TableColumn::number("thermal", "$/t", vec![Some(104.0), Some(94.0), Some(98.0)])], ..Default::default() }
}

fn column(name: &str, script: &str, rule: Value) -> Value {
    json!({ "name": name, "script": script, "rule": rule })
}

fn sum() -> Value {
    json!({ "by": "sum" })
}

fn again() -> Value {
    json!({ "by": "from_inputs" })
}

const REVENUE: &str = r#"row.coal * lookup("Prices", "thermal", on=row.coal_out) / 1000"#;
const COST: &str = r#"(row.waste * lookup("Costs", "rate", what="waste") + row.coal * lookup("Costs", "rate", what="coal")) / 1000"#;

/// The pit with revenue, cost and margin put on by their formulas, each a line.
fn planned() -> (Session, ObjectId) {
    let mut s = session();
    put(&mut s, "Costs", &costs());
    put(&mut s, "Prices", &prices());
    let id = put(&mut s, "Blocks", &pit());
    for (name, script, rule) in [("revenue", REVENUE, sum()), ("cost", COST, sum()), ("margin", "row.revenue - row.cost", again()), ("strip_ratio", "=row.waste / row.coal", again())] {
        s.run("table.calculate", json!({ "table": id, "column": column(name, script, rule) })).unwrap();
    }
    (s, id)
}

fn table(s: &Session, id: ObjectId) -> Table {
    match &s.project().object(id).unwrap().body {
        Body::Table(t) => (**t).clone(),
        _ => panic!("a table"),
    }
}

fn grid(s: &Session, id: ObjectId, columns: &[&str], open: bool) -> Grid {
    let open = if open { (1..=4).map(|k| vec![k.to_string()]).collect() } else { Vec::new() };
    let ask = GridAsk { group: vec!["strip".into()], open, columns: columns.iter().map(|c| c.to_string()).collect(), ..Default::default() };
    grid_with(&table(s, id), &ask, s.project()).unwrap()
}

fn number(c: &Option<Cell>) -> f64 {
    match c {
        Some(Cell::Number(x)) => *x,
        other => panic!("a number, not {other:?}"),
    }
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= TOLERANCE * b.abs().max(1.0), "{what}: {a} against {b}");
}

fn refused(s: &mut Session, id: ObjectId, name: &str, script: &str) -> String {
    s.run("table.calculate", json!({ "table": id, "column": column(name, script, sum()) })).unwrap_err().to_string()
}

/// A margin reads revenue and cost, which read other tables and a date: each block's, each strip's and the pit's.
#[test]
fn a_formula_reads_others_and_any_table() {
    let (s, id) = planned();
    let g = grid(&s, id, &["revenue", "cost", "margin", "strip_ratio"], true);
    assert!(g.said.is_empty(), "{:?}", g.said);
    let pit: Vec<f64> = g.rows[0].cells.iter().map(number).collect();
    for (got, (want, what)) in pit.iter().zip([(125_534.0, "revenue"), (107_238.0, "cost"), (18_296.0, "margin"), (9_640.0 / 1_261.0, "strip ratio")]) {
        near(*got, want, what);
    }
    // Strip 2's B4, out on 20 May, at 104 $/t; strip 3's B2, out on 1 July itself, at 94.
    let block = |strip: &str, label: &str| g.rows.iter().find(|r| r.path == [strip] && r.label == label).unwrap();
    near(number(&block("2", "B4").cells[0]), 71.0 * 104.0, "strip 2 B4");
    near(number(&block("3", "B2").cells[0]), 86.0 * 94.0, "strip 3 B2");
    // A strip's margin is its own revenue less its own cost: 305 × 104 - (1,830 × 7.2 + 305 × 30).
    near(number(&g.rows[1].cells[2]), 305.0 * 104.0 - 1_830.0 * 7.2 - 305.0 * 30.0, "strip 1");
    // Left off the screen, what it reads is still worked out.
    near(number(&grid(&s, id, &["margin"], false).rows[0].cells[0]), 18_296.0, "margin alone");
}

/// The order they're put on, or stand in, doesn't matter; a formula weighted by another is averaged by it.
#[test]
fn the_order_is_worked_out_and_a_formula_can_be_a_weight() {
    let mut t = pit();
    let calc = |name: &str, script: &str, rule: FieldRule| {
        let c = CalculatedColumn { name: name.into(), unit: String::new(), script: script.into(), words: false, rule, parameters: vec![], scripts: vec![], lookups: vec![], lookup_names: vec![] };
        bound(&zd_core::Project::default(), &c).unwrap()
    };
    // Written last first: d reads c, c reads b, b reads coal. Per strip (b = 0.9 coal) ash by b is ash by coal.
    t.calculated = vec![
        calc("d", "row.c * 2", FieldRule::AddsUp),
        calc("c", "row.b + 1", FieldRule::AddsUp),
        calc("ash_by_b", "row.ash", FieldRule::WeightedBy(WeightBy { field: "b".into(), times: None })),
        calc("b", "row.coal * 0.9", FieldRule::AddsUp),
    ];
    t.check_rules().unwrap();
    let ask = GridAsk { columns: vec!["d".into(), "ash_by_b".into()], ..Default::default() };
    let g = grid_with(&t, &ask, &|_| None).unwrap();
    assert!(g.said.is_empty(), "{:?}", g.said);
    near(number(&g.rows[0].cells[0]), 2.0 * (1_261_000.0 * 0.9 + 16.0), "a chain of three");
    let by_coal = COAL.iter().zip(ASH).map(|(c, a)| c * a).sum::<f64>() / 1_261.0;
    near(number(&g.rows[0].cells[1]), by_coal, "ash by a formula's tonnes");
    // And for what reads a table's columns by name: only the one asked for is written, its chain worked out with it.
    let (w, said) = with_worked_out(&t, &|n| n == "d", &|_| None).unwrap();
    let w = w.unwrap();
    assert!(said.is_empty() && w.column("c").is_none() && w.calculated.len() == 3);
    let ColumnValues::Number(d) = &w.column("d").unwrap().values else { panic!("numbers") };
    near(d[0].unwrap(), 2.0 * (78_000.0 * 0.9 + 1.0), "the first block");
    // A weight that gives a ratio can't be one.
    t.calculated[3].rule = FieldRule::FromInputs;
    assert!(t.check_rules().unwrap_err().contains("a weight has to add up"));
}

/// Two that read each other are refused as the second is put on, both named; so are three in a ring, and one reading
/// itself. On a table that has them already they've no value, each said, and the rest of the table stands.
#[test]
fn formulas_that_read_each_other_are_refused_by_name() {
    let (mut s, id) = planned();
    let said = refused(&mut s, id, "cost", "row.margin * 2");
    assert!(said.contains("cost and margin read each other") || said.contains("margin and cost read each other"), "{said}");
    assert!(refused(&mut s, id, "double", "row.double * 2").contains("double reads itself"), "one line");
    let mut t = table(&s, id);
    let calc = |name: &str, script: &str| CalculatedColumn { name: name.into(), script: format!("def formula(row):\n    row.{name} = {script}\n"), ..t.calculated[0].clone() };
    let ring = [calc("a", "row.b"), calc("b", "row.c"), calc("c", "row.a"), calc("after", "row.a + 1")];
    t.calculated.extend(ring);
    let g = grid_with(&t, &GridAsk { columns: vec!["a".into(), "after".into(), "margin".into()], ..Default::default() }, s.project()).unwrap();
    assert!(g.said.iter().any(|w| w.starts_with("a: a reads b, b reads c and c reads a")), "{:?}", g.said);
    assert!(g.said.iter().any(|w| w.starts_with("after: it reads a, which can't be worked out")), "{:?}", g.said);
    assert_eq!((&g.rows[0].cells[0], &g.rows[0].cells[1]), (&None, &None));
    near(number(&g.rows[0].cells[2]), 18_296.0, "the margin stands");
}

/// As its editor checks it, the column taken off the table under the name it had: a ring it would close is said before
/// it's saved, and a slip on the line typed, not the line it's written out on.
#[test]
fn an_edit_is_checked_as_typed() {
    let (s, id) = planned();
    let mut t = table(&s, id);
    let mut revenue = t.calculated.iter().find(|c| c.name == "revenue").unwrap().clone();
    t.calculated.retain(|c| c.name != "revenue");
    revenue.script = "row.margin + row.cost".into();
    let said = check_typed(&t, &revenue, s.project());
    assert!(said.problems.iter().any(|p| p.message.contains("read each other")), "{:?}", said.problems);
    revenue.script = "row.coal * 104\n    + row.cole".into();
    let said = check_typed(&t, &revenue, s.project());
    assert!(said.problems.iter().any(|p| p.message.contains("cole") && p.line == Some(2)), "{:?}", said.problems);
}

/// A waste block's coal is blank in a table: none of it, as the table's totals take it, so its cost still counts. Three
/// blocks: 10 kt and 50 kBCM, 60 kBCM with the coal blank, 20 kt with the waste blank: at 100 $/t and 5 $/BCM, 1,000 -
/// 250, 0 - 300 and 2,000 - 0 $k, 2,450 in all. An ash that's blank isn't 0: that block has no value, said in words, and
/// the group says how many.
#[test]
fn a_blank_tonnage_is_none_of_it_and_a_blank_ash_is_not_known() {
    let mut s = session();
    let n = |v: [f64; 3]| v.iter().map(|&x| (x >= 0.0).then_some(x * 1_000.0)).collect::<Vec<_>>();
    let t = Table {
        columns: vec![
            TableColumn::text("strip", words(&["1", "1", "1"])),
            TableColumn::text("block", words(&["B1", "B2", "B3"])),
            TableColumn::adding("coal", "t", FieldRule::AddsUp, n([10.0, -1.0, 20.0])),
            TableColumn::adding("waste", "BCM", FieldRule::AddsUp, n([50.0, 60.0, -1.0])),
            TableColumn::number("ash", "%", vec![Some(15.0), None, Some(18.0)]),
        ],
        levels: vec![TableLevel::new("strip"), TableLevel::new("block")],
        ..Default::default()
    };
    let id = put(&mut s, "Blocks", &t);
    for (name, script) in [("margin", "(row.coal * 100 - row.waste * 5) / 1000"), ("over", "row.ash - 10")] {
        s.run("table.calculate", json!({ "table": id, "column": column(name, script, sum()) })).unwrap();
    }
    let g = grid(&s, id, &["margin", "over"], false);
    near(number(&g.rows[0].cells[0]), 2_450.0, "every block's cost counted");
    near(number(&g.rows[0].cells[1]), 13.0, "5 and 8, the blank ash left out");
    assert_eq!(g.said.len(), 1, "{:?}", g.said);
    assert!(g.said[0].starts_with("over: no value on 1 row, 1 B2 (something it reads is blank there"), "{:?}", g.said);
    let t = table(&s, id);
    let over = t.calculated.iter().find(|c| c.name == "over").unwrap();
    let how = trace(&t, over, &[0, 1, 2], "All", s.project()).unwrap();
    assert_eq!(how.said, ["worked out on each of 3 rows, 1 of them with no value, then added up"]);
}

/// A formula may give words or a date. What it gives is found by trying it; a strip shows a word only where its blocks
/// all have the same; another formula reads it.
#[test]
fn a_formula_gives_words_and_dates() {
    let (mut s, id) = planned();
    let class = r#""high ash" if row.ash > 20 else "low ash""#;
    let as_numbers = s.run("table.calculate", json!({ "table": id, "column": column("ash_class", class, again()) })).unwrap_err().to_string();
    assert!(as_numbers.contains("gives words, and ash_class holds numbers"), "{as_numbers}");
    let mut words = |name: &str, script: &str, rule: Value| {
        let mut c = column(name, script, rule);
        c["words"] = json!(true);
        s.run("table.calculate", json!({ "table": id, "column": c })).map(|_| ()).map_err(|e| e.to_string())
    };
    words("ash_class", class, json!({ "by": "same", "total": "largest" })).unwrap();
    words("railed", "add_days(row.coal_out, 14)", json!({ "by": "same", "total": "largest" })).unwrap();
    words("month", "month(row.coal_out)", again()).unwrap();
    assert!(words("no", "row.coal * 2", sum()).unwrap_err().contains("gives numbers, and no holds words"));
    s.run("table.calculate", json!({ "table": id, "column": column("clean", r#"row.coal if row.ash_class == "low ash" else 0"#, sum()) })).unwrap();
    let g = grid(&s, id, &["ash_class", "railed", "clean", "month"], true);
    assert!(g.said.is_empty(), "{:?}", g.said);
    assert!(g.columns[0].text && !g.groups.contains(&"ash_class".to_string()));
    let first = &g.rows[2].cells;
    assert_eq!((&first[0], &first[1], &first[3]), (&Some(Cell::Text("low ash".into())), &Some(Cell::Text("2027-02-03".into())), &Some(Cell::Text("2027-01".into()))));
    assert_eq!(g.rows[1].cells[0], None, "strip 1's B4 is high ash and the rest aren't");
    // Blocks under 20 % ash: every one but each strip's B4 and strip 4's B3 (20.3 %).
    near(number(&g.rows[0].cells[2]), (1_261.0 - 70.0 - 71.0 - 72.0 - 73.0 - 80.0) * 1_000.0, "coal of the low ash blocks");
}

/// A table looked up has its own formulas worked out; two tables whose formulas look each other up are refused, both
/// named; one since deleted is said by name.
#[test]
fn a_looked_up_table_brings_its_own_formulas() {
    let (mut s, id) = planned();
    let costs = s.project().objects().find(|o| o.name == "Costs").unwrap().id;
    s.run("table.calculate", json!({ "table": costs, "column": column("with_overheads", "row.rate * 1.1", again()) })).unwrap();
    s.run("table.calculate", json!({ "table": id, "column": column("waste_cost", r#"row.waste * lookup("Costs", "with_overheads", what="waste") / 1000"#, sum()) })).unwrap();
    near(number(&grid(&s, id, &["waste_cost"], false).rows[0].cells[0]), 9_640.0 * 7.2 * 1.1, "waste with overheads");
    // Costs now looks Blocks up for the same column: a ring across the two.
    let ring = r#"lookup("Blocks", "waste_cost", strip="1", block="B1") * 0 + row.rate"#;
    let said = s.run("table.calculate", json!({ "table": costs, "column": column("with_overheads", ring, again()) }));
    let g = match said {
        Err(e) => vec![e.to_string()],
        Ok(_) => grid(&s, id, &["waste_cost"], false).said,
    };
    assert!(g.iter().any(|w| w.contains("Blocks › waste_cost") && w.contains("Costs › with_overheads") && w.contains("read each other")), "{g:?}");
    s.run("object.delete", json!({ "object": costs })).unwrap();
    assert!(grid(&s, id, &["cost"], false).said[0].contains("it looks up Costs, a table since deleted"));
    assert!(refused(&mut s, id, "x", r#"lookup("Nowhere", "rate")"#).contains("can't look up Nowhere: the project has no table of that name"));
}

/// How a cell was worked: a block's margin shows the two formulas it read and their values; the pit's ratio its own
/// waste and coal; a summed one that it was added up.
#[test]
fn any_cell_shows_how_it_was_worked() {
    let (s, id) = planned();
    let t = table(&s, id);
    let of = |name: &str| t.calculated.iter().find(|c| c.name == name).unwrap();
    let said = trace(&t, of("margin"), &[7], "2 B4", s.project()).unwrap();
    assert_eq!(said.reads.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["revenue", "cost"]);
    assert_eq!(said.reads[0].1, "7384");
    let (rows, blocks) = (rows_under(&t, &BTreeMap::new(), &["strip".into()], &["2".into()]), 4);
    assert_eq!(rows, [4, 5, 6, 7]);
    let ratio = trace(&t, of("strip_ratio"), &rows, "strip 2", s.project()).unwrap();
    assert_eq!(ratio.reads, [("waste".to_string(), "2190000".to_string()), ("coal".to_string(), "312000".to_string())]);
    near(ratio.sets[0].1.parse().unwrap(), 2_190.0 / 312.0, "strip 2's ratio");
    let cost = trace(&t, of("cost"), &rows, "strip 2", s.project()).unwrap();
    assert_eq!(cost.said, [format!("worked out on each of {blocks} rows, then added up")]);
    near(cost.sets[0].1.parse().unwrap(), 2_190.0 * 7.2 + 312.0 * 30.0, "strip 2's cost");
}

/// The engine knows nothing of a mine: a fleet's trucks by the same calls.
#[test]
fn a_table_of_trucks_works_the_same() {
    let mut s = session();
    let trucks = Table { columns: vec![TableColumn::text("truck", words(&["T1", "T2"])), TableColumn::adding("hours", "h", FieldRule::AddsUp, vec![Some(10.0), Some(30.0)]), TableColumn::text("model", words(&["big", "small"]))], ..Default::default() };
    let models = Table { columns: vec![TableColumn::text("model", words(&["big", "small"])), TableColumn::number("litres an hour", "L/h", vec![Some(200.0), Some(120.0)])], ..Default::default() };
    put(&mut s, "Models", &models);
    let id = put(&mut s, "Trucks", &trucks);
    s.run("table.calculate", json!({ "table": id, "column": column("fuel used", r#"row.hours * lookup("Models", "litres an hour", model=row.model)"#, sum()) })).unwrap();
    s.run("table.calculate", json!({ "table": id, "column": column("fuel_an_hour", r#"row["fuel used"] / row.hours"#, again()) })).unwrap();
    let g = grid_with(&table(&s, id), &GridAsk { columns: vec!["fuel_an_hour".into()], ..Default::default() }, s.project()).unwrap();
    near(number(&g.rows[0].cells[0]), 5_600.0 / 40.0, "the fleet, not the average of 200 and 120");
}

/// Renamed while another formula reads it, or set by another's formula, a column is refused; an older formula written
/// out in full is kept as it was typed.
#[test]
fn a_formula_keeps_to_its_own_column() {
    let (mut s, id) = planned();
    let renamed = s.run("table.calculate", json!({ "table": id, "replaces": "revenue", "column": column("income", REVENUE, sum()) })).unwrap_err().to_string();
    assert!(renamed.contains("margin's formula reads revenue"), "{renamed}");
    let both = "def formula(row):\n    row.x = 1\n    row.cost = 2\n";
    assert!(refused(&mut s, id, "x", both).contains("sets row.cost, which has a formula of its own"));
    let long = "def formula(row, p):\n    coal = row.coal\n    row.x = coal * 2  # as typed\n";
    s.run("table.calculate", json!({ "table": id, "column": column("x", long, sum()) })).unwrap();
    let t = table(&s, id);
    assert_eq!(t.calculated.iter().find(|c| c.name == "x").unwrap().script, long);
    assert_eq!(t.calculated.iter().find(|c| c.name == "margin").unwrap().script, "def formula(row, p):\n    row.margin = row.revenue - row.cost\n");
    let names = check(&t, t.calculated.iter().find(|c| c.name == "margin").unwrap(), s.project()).names;
    assert!(names.fields.iter().any(|(n, _)| n == "revenue") && names.calculated.contains(&"cost".to_string()));
}

/// Timing (`cargo test --release -p zd-commands --test table_formulas -- --ignored --nocapture`): a mine of 140,220
/// blocks, each column alone by strip, then a margin through the three formulas it reads. Prints times; the sums are
/// checked against the blocks added up here.
#[test]
#[ignore = "timing: 140,220 rows; run with --release"]
fn timing_a_large_mine() {
    let n = 140_220;
    let at = |f: &dyn Fn(usize) -> f64| (0..n).map(|i| Some(f(i))).collect::<Vec<_>>();
    let text = |f: &dyn Fn(usize) -> String| (0..n).map(|i| Some(f(i))).collect::<Vec<_>>();
    let coal = |i: usize| 1_000.0 + (i % 97) as f64;
    let waste = |i: usize| 7_000.0 + (i % 331) as f64;
    let mut s = session();
    put(&mut s, "Costs", &costs());
    put(&mut s, "Prices", &prices());
    let haul = Table { columns: vec![TableColumn::text("name", text(&|i| format!("N{i}"))), TableColumn::number("haul", "$/t", at(&|i| (i % 7) as f64))], ..Default::default() };
    put(&mut s, "Hauls", &haul);
    let blocks = Table {
        columns: vec![
            TableColumn::text("strip", text(&|i| (i / 1_000).to_string())),
            TableColumn::text("name", text(&|i| format!("N{i}"))),
            TableColumn::adding("coal", "t", FieldRule::AddsUp, at(&coal)),
            TableColumn::adding("waste", "BCM", FieldRule::AddsUp, at(&waste)),
            TableColumn::text("coal_out", text(&|i| OUT[i % 16].to_string())),
        ],
        levels: vec![TableLevel::new("strip")],
        ..Default::default()
    };
    let id = put(&mut s, "Blocks", &blocks);
    let haulage = r#"row.coal * lookup("Hauls", "haul", name=row.name) / 1000"#;
    for (name, script) in [("plain", "row.waste / 1000"), ("revenue", REVENUE), ("cost", COST), ("haulage", haulage), ("margin", "row.revenue - row.cost - row.haulage")] {
        let t = std::time::Instant::now();
        s.run("table.calculate", json!({ "table": id, "column": column(name, script, sum()) })).unwrap();
        let put_on = t.elapsed().as_millis();
        let t = std::time::Instant::now();
        let g = grid(&s, id, &[name], false);
        println!("{name}: put on in {put_on} ms, {n} rows by strip in {} ms", t.elapsed().as_millis());
        assert!(g.said.is_empty(), "{:?}", g.said);
        if name == "margin" {
            let price = |i: usize| if OUT[i % 16] < "2027-07-01" { 104.0 } else { 94.0 };
            let want: f64 = (0..n).map(|i| (coal(i) * (price(i) - 30.0 - (i % 7) as f64) - waste(i) * 7.2) / 1_000.0).sum();
            near(number(&g.rows[0].cells[0]), want, "the mine's margin");
        }
    }
}
