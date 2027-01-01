//! Checks on a table (decision 0117, the Build a table plan, workstream 4): kept by name, each change one undo, saved in
//! the `.zdp`, and worked out whenever shown: no rows like these, a total within a tolerance, every block balances.
//!
//! The table: strips 1 to 3, strip 1 one row in seam U (100 t at 10 % ash), strip 2 two (U 120 t at 12 %, L 80 t at
//! 16 %), strip 3 one (U 300 t at 20 %), ash weighted by tonnes. Ash over 15 % is two rows (strip 2 L and strip 3);
//! the tonnes add to 600 t, 1.69 % more than 590 t; strip 2's ash is (120 × 12 + 80 × 16) / 200 = 13.6 %, not the
//! rows' 14 %. Each row is a block whose in situ volume is 10, 20, 30 and 40 m³.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::table_checks::{CheckOutcome, CheckResult, check_rows, table_checks};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, FieldRule, ObjectId, Table, TableColumn, TableLevel, WeightBy};
use zd_io::ProjectStore;

/// Sums of a few tonnes and their weighted averages: exact but for rounding.
const TOLERANCE: f64 = 1e-9;

struct PutTable;

#[derive(Serialize, Deserialize)]
struct PutTableParams {
    name: String,
    table: Table,
}

impl Command for PutTable {
    type Params = PutTableParams;
    const NAME: &'static str = "test.put_table";

    fn spec(&self) -> CommandSpec {
        CommandSpec { name: Self::NAME, summary: "put a table", inputs: Vec::new(), params: Vec::new(), outputs: Vec::new() }
    }

    fn run(&self, _: &Inputs<'_>, p: &PutTableParams) -> Result<Outcome, CommandError> {
        Ok(Outcome::new(vec![Change::CreateAs { id: ObjectId::new(), name: p.name.clone(), layer: "tables".into(), attributes: Attributes::new(), body: Body::Table(Arc::new(p.table.clone())) }]))
    }
}

fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, PutTable);
    Session::new(registry)
}

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= TOLERANCE * b.abs().max(1.0), "{what}: {a} against {b}");
}

fn words(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|w| Some(w.to_string())).collect()
}

fn numbers(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().map(|x| Some(*x)).collect()
}

/// The table the module's note sets out.
fn strips() -> Table {
    Table {
        columns: vec![
            TableColumn::text("strip", words(&["1", "2", "2", "3"])),
            TableColumn::text("seam", words(&["U", "U", "L", "U"])),
            TableColumn::adding("tonnes", "t", FieldRule::AddsUp, numbers(&[100.0, 120.0, 80.0, 300.0])),
            TableColumn::adding("ash", "%", FieldRule::WeightedBy(WeightBy { field: "tonnes".into(), times: None }), numbers(&[10.0, 12.0, 16.0, 20.0])),
            TableColumn::adding("Insitu\\Coal\\volume", "m³", FieldRule::AddsUp, numbers(&[10.0, 20.0, 30.0, 40.0])),
        ],
        levels: vec![TableLevel::new("strip"), TableLevel { name: "seam".into(), default: None, positions: vec!["U".into(), "L".into()], fixed: false, seam: None }],
        ..Default::default()
    }
}

/// What a run keeps of where each block's material ended: every block whole, split between ROM and spoil.
fn balanced_ends() -> BTreeMap<String, BTreeMap<String, f64>> {
    [("1 › U", 10.0), ("2 › U", 20.0), ("2 › L", 30.0), ("3 › U", 40.0)]
        .into_iter()
        .map(|(block, v)| (format!("Base › {block}"), BTreeMap::from([("ROM".to_string(), v * 0.75), ("Spoil".to_string(), v * 0.25)])))
        .collect()
}

fn put_as(s: &mut Session, name: &str, table: Table) -> ObjectId {
    created(&s.run("test.put_table", json!({ "name": name, "table": table })).unwrap())[0]
}

fn put(s: &mut Session, table: Table) -> ObjectId {
    put_as(s, "Strips", table)
}

fn table(s: &Session, id: ObjectId) -> Table {
    match &s.project().object(id).unwrap().body {
        Body::Table(t) => (**t).clone(),
        other => panic!("not a table: {other:?}"),
    }
}

fn result(s: &Session, id: ObjectId, name: &str) -> CheckResult {
    table_checks(s.project(), id).unwrap().into_iter().find(|c| c.check.name == name).unwrap_or_else(|| panic!("no check {name}"))
}

#[test]
fn no_rows_like_these_lists_the_rows_that_fit() {
    let mut s = session();
    let id = put(&mut s, strips());
    s.run("table.save_check", json!({ "table": id, "name": "High ash", "kind": "no_rows", "when": { "ash": ">15" } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Very high ash", "kind": "no_rows", "when": { "ash": ">25" } })).unwrap();

    let high = result(&s, id, "High ash");
    assert_eq!(high.outcome, CheckOutcome::Fails);
    assert_eq!(high.rows, 2);
    assert_eq!(high.said, "2 rows fit ash: >15");
    let very = result(&s, id, "Very high ash");
    assert_eq!(very.outcome, CheckOutcome::Passes);
    assert_eq!((very.rows, very.said.as_str()), (0, "no rows fit ash: >25"));

    // Its rows: strip 2 L and strip 3, with the ash that put them in.
    let rows = check_rows(s.project(), id, "high ash", 100).unwrap();
    assert_eq!(rows.count, 2);
    assert_eq!(rows.columns, vec!["ash".to_string()]);
    let shown: Vec<(&str, Option<f64>)> = rows.rows.iter().map(|r| (r.label.as_str(), r.values[0])).collect();
    assert_eq!(shown, vec![("2 L", Some(16.0)), ("3 U", Some(20.0))]);
    assert!(check_rows(s.project(), id, "Low ash", 100).unwrap_err().contains("Strips has no check Low ash"));
}

#[test]
fn a_total_against_a_number_says_both_and_the_difference() {
    let mut s = session();
    let id = put(&mut s, strips());
    s.run("table.save_check", json!({ "table": id, "name": "All tonnes", "kind": "total", "field": "tonnes", "against": { "number": 600.0 } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Against budget", "kind": "total", "field": "tonnes", "against": { "number": 590.0 }, "within": { "amount": 1.0, "percent": true } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Budget by tonnes", "kind": "total", "field": "tonnes", "against": { "number": 590.0 }, "within": { "amount": 10.0, "percent": false } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Strip 2 ash", "kind": "total", "field": "ash", "when": { "strip": "2" }, "against": { "number": 14.0 }, "within": { "amount": 0.5, "percent": false } })).unwrap();

    // Exactly 600 t at no tolerance.
    let all = result(&s, id, "All tonnes");
    assert_eq!(all.outcome, CheckOutcome::Passes);
    assert_eq!(all.said, "tonnes 600 t against 600 t: the same");
    assert_eq!((all.rows, all.unit.as_str()), (4, "t"));

    // 600 against 590 is 10 t, 1.69 % more: over 1 %, but within 10 t.
    let budget = result(&s, id, "Against budget");
    assert_eq!(budget.outcome, CheckOutcome::Fails);
    near(budget.ours.unwrap(), 600.0, "ours");
    near(budget.theirs.unwrap(), 590.0, "theirs");
    assert_eq!(budget.said, "tonnes 600 t against 590 t: 10 t more (1.69 %), more than 1 %");
    let by_tonnes = result(&s, id, "Budget by tonnes");
    assert_eq!(by_tonnes.outcome, CheckOutcome::Passes, "10 t off is within 10 t: {}", by_tonnes.said);

    // Strip 2's ash weighted by tonnes is 13.6 %, 0.4 off 14: within 0.5. The rows' average would say 14, exactly.
    let ash = result(&s, id, "Strip 2 ash");
    near(ash.ours.unwrap(), 13.6, "strip 2 ash by tonnes");
    assert_eq!(ash.outcome, CheckOutcome::Passes);
    assert_eq!(ash.said, "ash 13.6 % against 14 %: 0.4 % less (2.86 %), within 0.5 %");
    assert_eq!(ash.rows, 2);
}

#[test]
fn a_total_against_another_table_finds_the_difference_exactly() {
    let mut s = session();
    let id = put(&mut s, strips());
    let mut changed = strips();
    if let zd_core::ColumnValues::Number(v) = &mut changed.columns[2].values {
        v[3] = Some(290.0);
    }
    let other = put_as(&mut s, "Strips 50m", changed);
    s.run("table.save_check", json!({ "table": id, "name": "Against 50m", "kind": "total", "field": "tonnes", "against": { "table": other }, "within": { "amount": 1.0, "percent": true } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Strip 3 against 50m", "kind": "total", "field": "tonnes", "when": { "strip": "3" }, "against": { "table": other, "when": { "strip": "3" } }, "within": { "amount": 1.0, "percent": true } })).unwrap();

    // 600 t against 590 t: exactly the 10 t changed, 1.69 %, over 1 %.
    let r = result(&s, id, "Against 50m");
    assert_eq!(r.outcome, CheckOutcome::Fails);
    near(r.ours.unwrap() - r.theirs.unwrap(), 10.0, "the row changed by 10 t");
    assert_eq!(r.said, "tonnes 600 t against Strips 50m's 590 t: 10 t more (1.69 %), more than 1 %");
    // Strip 3 alone, 300 against 290: 3.45 %.
    let r = result(&s, id, "Strip 3 against 50m");
    near(r.theirs.unwrap(), 290.0, "strip 3 on the other table");
    assert!(r.said.contains("(3.45 %)"), "{}", r.said);

    // The other table renamed: still found by its id, and named as it is now.
    s.run("object.rename", json!({ "object": other, "name": "Fifty" })).unwrap();
    let r = result(&s, id, "Against 50m");
    assert!(r.said.contains("Fifty's 590 t"), "{}", r.said);

    // A field of words, or a table that isn't one, is refused on save.
    let e = s.run("table.save_check", json!({ "table": id, "name": "x", "kind": "total", "field": "tonnes", "against": { "table": other, "field": "seam" } })).unwrap_err().to_string();
    assert!(e.contains("Fifty has no field of numbers seam to hold the total against"), "{e}");
    let e = s.run("table.save_check", json!({ "table": id, "name": "x", "kind": "total", "field": "seam", "against": { "number": 1.0 } })).unwrap_err().to_string();
    assert!(e.contains("Strips has no field of numbers seam to add up"), "{e}");
    let e = s.run("table.save_check", json!({ "table": id, "name": "x", "kind": "total", "field": "tonnes" })).unwrap_err().to_string();
    assert!(e.contains("a total needs a number or another table"), "{e}");
    let e = s.run("table.save_check", json!({ "table": id, "name": "x", "kind": "total", "field": "tonnes", "against": { "number": 1.0, "table": other } })).unwrap_err().to_string();
    assert!(e.contains("one of them"), "{e}");

    // The other table deleted: the check can't tell, and says why.
    s.run("object.delete", json!({ "object": other })).unwrap();
    let r = result(&s, id, "Against 50m");
    assert_eq!(r.outcome, CheckOutcome::CantTell);
    assert_eq!(r.said, "no table Strips 50m to hold it against", "named as it was when the check was saved");
}

#[test]
fn every_block_balances_against_its_in_situ_volume() {
    let mut s = session();
    // No run has moved anything: nothing to balance.
    let unrun = put(&mut s, strips());
    s.run("table.save_check", json!({ "table": unrun, "name": "Balances", "kind": "balances", "when": { "seam": "U" } })).unwrap();
    assert!(table(&s, unrun).checks[0].when.is_empty(), "every block, whatever the words");
    let r = result(&s, unrun, "Balances");
    assert_eq!(r.outcome, CheckOutcome::CantTell);
    assert_eq!(r.said, "no run has moved material on it yet, so there's nothing to balance");

    // Every block whole, what a run adds below the model not counted.
    let mut t = strips();
    t.ends = balanced_ends();
    t.ends.get_mut("Base › 3 › U").unwrap().insert("underburden: below the model".into(), 5.0);
    let id = put(&mut s, t.clone());
    s.run("table.save_check", json!({ "table": id, "name": "Balances", "kind": "balances" })).unwrap();
    let r = result(&s, id, "Balances");
    assert_eq!(r.outcome, CheckOutcome::Passes, "{}", r.said);
    assert_eq!(r.said, "all 4 blocks balance");

    // A block 1 m³ short: it fails, naming the block, and its rows are that block's.
    t.ends.get_mut("Base › 2 › L").unwrap().insert("ROM".into(), 21.5);
    let short = put_as(&mut s, "Short", t);
    s.run("table.save_check", json!({ "table": short, "name": "Balances", "kind": "balances" })).unwrap();
    let r = result(&s, short, "Balances");
    assert_eq!(r.outcome, CheckOutcome::Fails);
    assert_eq!(r.said, "1 block of 4 doesn't balance, the worst Base › 2 › L by 1 m³ (less ended than was in situ)");
    let rows = check_rows(s.project(), short, "Balances", 100).unwrap();
    assert_eq!(rows.rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["2 L"]);
    assert_eq!(rows.columns, vec!["Insitu\\Coal\\volume".to_string()]);
}

#[test]
fn checks_are_saved_by_name_each_one_undo_and_follow_ranges() {
    let mut s = session();
    let id = put(&mut s, strips());
    s.run("range.save", json!({ "table": id, "name": "Near", "words": { "strip": "1-2" } })).unwrap();
    let near_id = table(&s, id).ranges[0].id;
    let r = s.run("table.save_check", json!({ "table": id, "name": "Near high ash", "kind": "no_rows", "when": { "range": "Near", "ash": ">15" } })).unwrap();
    assert!(r.notes.iter().any(|n| n.text == "saved check Near high ash (no rows like these) on Strips"), "{:?}", r.notes);
    assert_eq!(table(&s, id).checks[0].when.get("range"), Some(&near_id.to_string()), "a range kept by id");
    assert_eq!(result(&s, id, "Near high ash").rows, 1, "strip 2 L only");
    assert_eq!(result(&s, id, "Near high ash").check.when.get("range").map(String::as_str), Some("Near"), "shown by name");

    // Renamed, the check follows it; deleting it is refused while the check uses it.
    s.run("range.rename", json!({ "table": id, "range": "Near", "name": "Close" })).unwrap();
    assert_eq!(result(&s, id, "Near high ash").rows, 1);
    let refused = s.run("range.delete", json!({ "table": id, "range": "Close" })).unwrap_err().to_string();
    assert!(refused.contains("check Near high ash"), "{refused}");

    // Another table's check on this table's range: refused too, naming it.
    let other = put_as(&mut s, "Other", strips());
    s.run("table.save_check", json!({ "table": other, "name": "Close tonnes", "kind": "total", "field": "tonnes", "against": { "table": id, "when": { "range": "Close" } } })).unwrap();
    let c = &table(&s, other).checks[0];
    assert!(matches!(&c.against, Some(zd_core::CheckAgainst::Table { when, .. }) if when.get("range") == Some(&near_id.to_string())), "{c:?}");
    near(result(&s, other, "Close tonnes").theirs.unwrap(), 300.0, "strips 1 and 2 on Strips");
    s.run("table.remove_check", json!({ "table": id, "check": "Near high ash" })).unwrap();
    let refused = s.run("range.delete", json!({ "table": id, "range": "Close" })).unwrap_err().to_string();
    assert!(refused.contains("Other's check Close tonnes"), "{refused}");
    s.undo();

    // Changed by name: one revision, the same id; undone, back as it was.
    let before = table(&s, id).checks[0].clone();
    s.run("table.save_check", json!({ "table": id, "check": "near HIGH ash", "name": "Near high ash", "kind": "no_rows", "when": { "ash": ">18" } })).unwrap();
    let after = table(&s, id).checks[0].clone();
    assert_eq!(after.id, before.id, "the same check, changed");
    assert_eq!(result(&s, id, "Near high ash").rows, 1, "strip 3 only");
    s.undo();
    assert_eq!(table(&s, id).checks[0], before, "one undo puts it back");

    // Refused: a name taken, no rows like these with no words, a total with no field, a tolerance below 0.
    let no = |s: &mut Session, p: serde_json::Value| s.run("table.save_check", p).unwrap_err().to_string();
    let e = no(&mut s, json!({ "table": id, "name": "near high ASH", "kind": "balances" }));
    assert!(e.contains("has a check near high ASH already"), "{e}");
    let e = no(&mut s, json!({ "table": id, "name": "x", "kind": "no_rows" }));
    assert!(e.contains("needs the words that pick them"), "{e}");
    let e = no(&mut s, json!({ "table": id, "name": "x", "kind": "total", "against": { "number": 1.0 } }));
    assert!(e.contains("a total needs a field"), "{e}");
    let e = no(&mut s, json!({ "table": id, "name": "x", "kind": "total", "field": "tonnes", "against": { "number": 1.0 }, "within": { "amount": -1.0, "percent": false } }));
    assert!(e.contains("give 0 or more"), "{e}");
    let e = no(&mut s, json!({ "table": id, "name": "x", "kind": "no_rows", "when": { "range": "Far" } }));
    assert!(e.contains("Far"), "{e}");

    // Removed, one undo.
    let r = s.run("table.remove_check", json!({ "table": id, "check": "Near high ash" })).unwrap();
    assert!(r.notes.iter().any(|n| n.text == "check Near high ash taken off Strips"), "{:?}", r.notes);
    assert!(table(&s, id).checks.is_empty());
    s.undo();
    assert_eq!(table(&s, id).checks.len(), 1);
}

#[test]
fn a_field_gone_says_it_cant_tell() {
    let mut s = session();
    let id = put(&mut s, strips());
    s.run("table.save_check", json!({ "table": id, "name": "Tonnes", "kind": "total", "field": "tonnes", "against": { "number": 600.0 } })).unwrap();
    let mut t = table(&s, id);
    t.columns.retain(|c| c.name != "tonnes");
    t.columns.retain(|c| c.name != "ash");
    let gone = put_as(&mut s, "Gone", t);
    let r = result(&s, gone, "Tonnes");
    assert_eq!(r.outcome, CheckOutcome::CantTell);
    assert_eq!(r.said, "the table has no field tonnes");

    // A field with no rule to add it up by: refused on save, and a check whose field lost its rule says so.
    let mut t = strips();
    t.columns[2].rule = None;
    let bare = put_as(&mut s, "Bare", t.clone());
    let e = s.run("table.save_check", json!({ "table": bare, "name": "Tonnes", "kind": "total", "field": "tonnes", "against": { "number": 600.0 } })).unwrap_err().to_string();
    assert!(e.contains("tonnes has no rule to add it up by"), "{e}");
    t.checks = table(&s, id).checks;
    let lost = put_as(&mut s, "Lost", t);
    let r = result(&s, lost, "Tonnes");
    assert_eq!(r.outcome, CheckOutcome::CantTell);
    assert_eq!(r.said, "tonnes has no rule to add it up by: give it one on Build's fields");
}

#[test]
fn checks_are_kept_in_the_project_file() {
    let mut s = session();
    let id = put(&mut s, strips());
    let other = put_as(&mut s, "Other", strips());
    s.run("table.save_check", json!({ "table": id, "name": "High ash", "kind": "no_rows", "when": { "ash": ">15" } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Against Other", "kind": "total", "field": "tonnes", "against": { "table": other }, "within": { "amount": 0.1, "percent": true } })).unwrap();
    let dir = std::env::temp_dir().join(format!("zd-checks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("checks.zdp");
    ProjectStore::create(&path).unwrap().save(s.project(), "[]").unwrap();
    let opened = Session::open(&path).unwrap();
    assert_eq!(table(&opened, id).checks, table(&s, id).checks);
    let outcomes: Vec<CheckOutcome> = table_checks(opened.project(), id).unwrap().iter().map(|c| c.outcome).collect();
    assert_eq!(outcomes, [CheckOutcome::Fails, CheckOutcome::Passes]);

    // A table saved before checks opens with none.
    let older: Table = serde_json::from_value(json!({ "columns": [{ "name": "strip", "kind": "text", "values": ["1"] }] })).unwrap();
    assert!(older.checks.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Tables list (4b) says how many checks a table keeps, names those failing, and counts those that can't tell.
#[test]
fn the_tables_list_names_a_table_s_failing_checks() {
    let mut s = session();
    let id = put(&mut s, strips());
    let quiet = put_as(&mut s, "Quiet", strips());
    s.run("table.save_check", json!({ "table": id, "name": "High ash", "kind": "no_rows", "when": { "ash": ">15" } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Very high ash", "kind": "no_rows", "when": { "ash": ">25" } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Balances", "kind": "balances" })).unwrap();
    let listed = zd_commands::builtin::tables_list(s.project(), s.log());
    let row = listed.iter().find(|t| t.id == id).unwrap();
    assert_eq!((row.checks, row.checks_failing.clone(), row.checks_cant_tell), (3, vec!["High ash".to_string()], 1));
    let row = listed.iter().find(|t| t.id == quiet).unwrap();
    assert_eq!((row.checks, row.checks_failing.len(), row.checks_cant_tell), (0, 0, 0));
}
