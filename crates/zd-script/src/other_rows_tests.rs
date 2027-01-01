//! `rows(…)` on a small table whose answers are worked out by hand: two strips of blocks, held out of order.

use std::sync::Arc;

use zd_core::{FieldRule, Table, TableColumn, TableLevel};

use crate::{ColumnInput, Declared, Event, FieldDecl, Formula, Here, LookedUp, Lookups, RowSets, RowsTable, ScriptValue, TableRows, UnitInput, values};

fn words(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|w| (!w.is_empty()).then(|| w.to_string())).collect()
}

fn known(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().map(|x| (!x.is_nan()).then_some(*x)).collect()
}

/// Strip 1: B1 10 t at 20 %, B2 30 t at 12 %, B10 waste (its coal blank, no ash). Strip 2: B1 40 t at 15 %, B2 20 t at
/// 20 %. Held as B10, B2, B1, then strip 2; in its own order B1, B2, B10.
fn blocks() -> Table {
    Table {
        columns: vec![
            TableColumn::text("strip", words(&["1", "1", "1", "2", "2"])),
            TableColumn::text("block", words(&["B10", "B2", "B1", "B1", "B2"])),
            TableColumn::adding("coal", "t", FieldRule::AddsUp, known(&[f64::NAN, 30.0, 10.0, 40.0, 20.0])),
            TableColumn::number("ash", "%", known(&[f64::NAN, 12.0, 20.0, 15.0, 20.0])),
            TableColumn::text("out", words(&["", "2027-02-01", "2027-01-05", "2027-10-01", "2027-03-01"])),
        ],
        levels: vec![TableLevel::new("strip"), TableLevel::new("block")],
        ..Default::default()
    }
}

fn sets(t: Table) -> Arc<RowSets> {
    let order = t.own_order();
    Arc::new(RowSets::new(Arc::new(t), order, Vec::new(), vec!["margin".into()]))
}

fn formula(line: &str, words: bool) -> Formula {
    let trucks = Table { columns: vec![TableColumn::text("strip", self::words(&["1", "1", "2"])), TableColumn::number("trucks", "", known(&[3.0, 4.0, 5.0]))], ..Default::default() };
    let rates = zd_core::ParameterTable::from_csv("when seam,rate ($/t)\nU,80\n").unwrap();
    let named = vec![("Fleet".to_string(), LookedUp::Rows(Arc::new(RowsTable::new(Arc::new(trucks), Vec::new())))), ("Rates".to_string(), LookedUp::Parameters(Arc::new(rates)))];
    let x = if words { FieldDecl::text("x") } else { FieldDecl::number("x", "") };
    let declared = Declared { fields: vec![FieldDecl::number("coal", "t"), x], parameters: vec![FieldDecl::number("ahead", "")], lookups: Arc::new(Lookups { own: Vec::new(), named, ..Default::default() }), ..Default::default() };
    Formula::compile(&format!("def formula(row, p):\n    row.x = {line}\n"), declared).unwrap()
}

fn unit() -> UnitInput {
    UnitInput { fields: values([]), block: values([]), parameters: values([("ahead", ScriptValue::Number(2.0))]), section: None, rom_coal: None }
}

fn run(line: &str, words: bool, here: Here) -> Result<ScriptValue, String> {
    let input = ColumnInput { units: vec![unit()], rows: Some(TableRows { sets: sets(blocks()), here: vec![here] }), ..Default::default() };
    formula(line, words).run(&input, &[0]).map(|s| s[0].get("x").cloned().unwrap_or(ScriptValue::None)).map_err(|p| p.message)
}

/// A line on each row in the table's own order: strip 1's B1, B2 and B10, strip 2's B1 and B2. A blank is NaN.
fn each(line: &str) -> Vec<f64> {
    [2, 1, 0, 3, 4].map(|r| match run(line, false, Here::Row(r)).unwrap_or_else(|e| panic!("{line}: {e}")) {
        ScriptValue::Number(x) => x,
        _ => f64::NAN,
    }).to_vec()
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x.is_nan() && y.is_nan()) || (x - y).abs() < 1e-12)
}

#[test]
fn rows_are_picked_along_the_table_s_own_order() {
    let none = f64::NAN;
    for (line, want) in [
        ("rows().total(\"coal\")", [100.0; 5]),
        ("rows(upto=True).total(\"coal\")", [10.0, 40.0, 40.0, 80.0, 100.0]),
        ("rows(next=2).total(\"coal\")", [30.0, 40.0, 60.0, 20.0, 0.0]),
        ("rows(next=p.ahead).total(\"coal\")", [30.0, 40.0, 60.0, 20.0, 0.0]),
        ("rows(last=2).total(\"coal\")", [10.0, 40.0, 30.0, 40.0, 60.0]),
        ("rows(last=1, next=1).total(\"coal\")", [40.0, 30.0, 40.0, 60.0, 20.0]),
        ("rows(last=0).count()", [0.0; 5]),
        ("rows(within=\"strip\").total(\"coal\")", [40.0, 40.0, 40.0, 60.0, 60.0]),
        ("rows(within=\"strip\", next=1).total(\"coal\")", [30.0, 0.0, 0.0, 20.0, 0.0]),
        ("rows(within=[\"block\", \"strip\"]).count()", [1.0; 5]),
        ("rows(within=\"block\").count()", [2.0, 2.0, 1.0, 2.0, 2.0]),
        ("rows(upto=True).first(\"coal\")", [10.0; 5]),
        ("rows(last=2).last(\"ash\")", [20.0, 12.0, none, 15.0, 20.0]),
    ] {
        assert!(same(&each(line), &want), "{line}: {:?}", each(line));
    }
}

/// By ash, least first: strip 1 B2 12, strip 2 B1 15, then the two at 20 in the table's own order, and the blank last,
/// whichever way it goes.
#[test]
fn an_order_puts_blanks_last_and_ties_as_the_table_has_them() {
    let none = f64::NAN;
    assert!(same(&each("rows(by=\"ash up\").place()"), &[3.0, 1.0, 5.0, 2.0, 4.0]));
    assert!(same(&each("rows(by=\"ash\").place()"), &[3.0, 1.0, 5.0, 2.0, 4.0]));
    assert!(same(&each("rows(by=\"ash down\").place()"), &[1.0, 4.0, 5.0, 3.0, 2.0]));
    assert!(same(&each("rows(by=\"ash up\", upto=True).total(\"coal\")"), &[80.0, 30.0, 100.0, 70.0, 100.0]));
    assert!(same(&each("rows(by=\"out down\", within=\"strip\").place()"), &[2.0, 1.0, 3.0, 1.0, 2.0]), "dates as they sort");
    // Of those the filter keeps: one left out has no place, and steps from where it would stand.
    assert!(same(&each("rows(where=\"ash: <20\", by=\"ash up\").place()"), &[none, 1.0, none, 2.0, none]));
    assert!(same(&each("rows(where=\"ash: <20\", upto=True).total(\"coal\")"), &[0.0, 30.0, 30.0, 70.0, 70.0]));
    assert!(same(&each("rows(where=\"ash: <20\", next=1).total(\"coal\")"), &[30.0, 40.0, 40.0, 0.0, 0.0]));
}

#[test]
fn what_is_read_of_them() {
    let none = f64::NAN;
    for (line, want) in [
        // (30 × 12 + 40 × 15) / 70.
        ("rows(where=\"ash: <18\").average(\"ash\", by=\"coal\")", 960.0 / 70.0),
        ("rows(where=\"strip: 2; out: <=2027-03-01\").total(\"coal\")", 20.0),
        ("rows().average(\"ash\")", 67.0 / 4.0),
        ("rows().most(\"ash\")", 20.0),
        ("rows().least(\"ash\")", 12.0),
        // The waste block's coal is none, as its own row reads it.
        ("rows().least(\"coal\")", 0.0),
        // No rows: none of it, and nothing to average.
        ("rows(where=\"ash: >90\").total(\"coal\")", 0.0),
        ("rows(where=\"ash: >90\").average(\"ash\")", none),
        ("rows(where=\"ash: >90\").most(\"coal\")", none),
        ("rows(where=\"strip: 1; block: B10\").average(\"ash\", by=\"coal\")", none),
    ] {
        assert!(same(&each(line), &[want; 5]), "{line}: {:?}", each(line));
    }
    let at = |line: &str| run(line, true, Here::Row(3)).unwrap();
    assert_eq!((at("rows().most(\"out\")"), at("rows().least(\"out\")"), at("rows(upto=True).first(\"block\")")), (ScriptValue::Text("2027-10-01".into()), ScriptValue::Text("2027-01-05".into()), ScriptValue::Text("B1".into())));
}

/// Of another table, by what both have: strip 1's 7 trucks and strip 2's 5.
#[test]
fn another_table_s_rows_are_found_by_what_both_have() {
    assert!(same(&each("rows(of=\"Fleet\", within=\"strip\").total(\"trucks\")"), &[7.0, 7.0, 7.0, 5.0, 5.0]));
    assert!(same(&each("rows(of=\"fleet\").count()"), &[3.0; 5]));
    let group = |line: &str, rows: &[u32]| run(line, false, Here::Group(rows.into()));
    assert_eq!(group("rows(of=\"Fleet\", within=\"strip\").total(\"trucks\")", &[0, 1, 2]), Ok(ScriptValue::Number(7.0)));
    assert!(group("rows(within=\"strip\").count()", &[0, 3]).unwrap_err().contains("aren't all in one strip"));
    assert_eq!(group("rows(within=\"strip\").total(\"coal\")", &[3, 4]), Ok(ScriptValue::Number(60.0)));
}

#[test]
fn what_cannot_be_read_is_said() {
    let said = |line: &str| run(line, false, Here::Row(0)).unwrap_err();
    for (line, want) in [
        ("rows().total(\"cole\")", "the rows have no column cole (did you mean `coal`?)"),
        ("rows().total(\"margin\")", "didn't say it reads margin of other rows"),
        ("rows(by=\"ashes down\").place()", "the rows have no column ashes"),
        ("rows(where=\"ahs: <18\").count()", "the rows have no column ahs"),
        ("rows(where=\"ash <18\").count()", "needs a name and a colon"),
        ("rows().total(\"strip\")", "strip holds words, and total reads numbers"),
        ("rows(upto=True, last=2).count()", "give one"),
        ("rows(next=1.5).count()", "next= is how many rows, a whole number, not 1.5"),
        ("rows(last=-1).count()", "last= is how many rows"),
        ("rows(within=3).count()", "within= names a column"),
        ("rows(of=\"Fleet\", next=1).count()", "can't be asked of another"),
        ("rows(of=\"Fleet\").place()", "can't be asked of another"),
        ("rows(of=\"Fleet\", within=\"block\").count()", "the rows have no column block"),
        ("rows(of=\"Rates\").count()", "Rates is a parameter table"),
        ("rows(of=\"Nowhere\").count()", "no table named Nowhere is read here"),
        ("rows(within=\"ash\").count()", "this row has no ash, so no rows are within it"),
    ] {
        assert!(said(line).contains(want), "{line}: {}", said(line));
    }
    for line in ["rows(upto=True).count()", "rows(next=2).count()", "rows(by=\"ash up\").place()"] {
        assert!(run(line, false, Here::Group([1, 2].into())).unwrap_err().contains("are from one row, and this is a group"), "{line}");
    }
    // Where there's no table of rows, as a dataflow's formula.
    let input = ColumnInput { units: vec![unit()], ..Default::default() };
    assert!(formula("rows().count()", false).run(&input, &[0]).unwrap_err().message.contains("from a calculated column's formula"));
}

/// The trace says which rows, how many, and what they gave.
#[test]
fn a_trace_says_which_rows_were_read() {
    let input = ColumnInput { units: vec![unit()], rows: Some(TableRows { sets: sets(blocks()), here: vec![Here::Row(1)] }), ..Default::default() };
    let reads = |line: &str| {
        let t = formula(line, false).trace(&input, 0);
        assert!(t.stopped.is_none(), "{line}: {:?}", t.stopped);
        t.events.into_iter().filter_map(|e| if let Event::Read { what, value } = e { Some(format!("{what} = {value}")) } else { None }).collect::<Vec<_>>()
    };
    assert_eq!(reads("rows(within=\"strip\", by=\"ash up\", upto=True).total(\"coal\")"), ["rows strip 1, by ash up, up to this row (1 row): total coal = 30"]);
    assert_eq!(reads("rows(where=\"ash: <20\").average(\"ash\", by=\"coal\")")[0].split(" = ").next(), Some("rows ash <20 (2 rows): average ash by coal"));
    assert_eq!(reads("rows(of=\"Fleet\").count()"), ["rows of Fleet (3 rows): count = 3"]);
    assert_eq!(reads("rows(next=4).count() + rows().count()"), ["rows the next 4 (3 rows): count = 3", "every row (5 rows): count = 5"]);
}

/// A filter of its own on every row of a big table is stopped, said, not left to run for hours.
#[test]
fn a_filter_a_row_on_a_big_table_is_stopped() {
    let n = 20_000;
    let t = Table { columns: vec![TableColumn::number("x", "", (0..n).map(|i| Some(f64::from(i))).collect())], ..Default::default() };
    let input = ColumnInput { units: vec![unit()], rows: Some(TableRows { sets: sets(t), here: vec![Here::Row(5)] }), ..Default::default() };
    let f = formula("[rows(where=\"x: <%d\" % k).count() for k in range(101)][-1]", false);
    let said = f.run(&input, &[0]).unwrap_err().message;
    assert!(said.contains("stopped after 100 different ways of picking rows"), "{said}");
    // One made already is read again and again.
    let again = formula("[rows(where=\"x: <9\").count() for k in range(300)][-1]", false).run(&input, &[0]).unwrap();
    assert_eq!(again[0].get("x"), Some(&ScriptValue::Number(9.0)));
}
