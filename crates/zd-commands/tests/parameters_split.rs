//! A parameter's rows are ranges, and one big table splits into several with their own columns (decision 0157).
//!
//! A made-up pit: strips 1 to 8, one block each, 100 m by 50 m (5,000 m² in plan), OB from RL 20 to 30 (waste, 50,000 m³)
//! over the L seam from RL 12 to 15 (coal, 15,000 m³). Roof loss is 0.20 m in strips 4 to 6 and 0.10 m elsewhere, floor
//! loss 0.05 m everywhere, so the coal lost is 1,250 m³ a block in strips 4 to 6 and 750 m³ in the other five: 7,500 m³.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::builtin::parameter_rows::{parameter_rows, parameters_for_solid, range_of_solids};
use zd_commands::builtin::parameters_split::split_suggestion;
use zd_commands::builtin::{case_state, changed_since, rerun_params};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, ColumnValues, ObjectId, ParamValue, ParameterTable, Table};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;

struct Tag;

#[derive(Serialize, Deserialize)]
struct TagParams {
    object: ObjectId,
    attributes: Attributes,
}

impl Command for Tag {
    type Params = TagParams;
    const NAME: &'static str = "test.tag";

    fn spec(&self) -> CommandSpec {
        CommandSpec { name: Self::NAME, summary: "tag", inputs: Vec::new(), params: Vec::new(), outputs: Vec::new() }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &TagParams) -> Result<Outcome, CommandError> {
        let object = inputs.object(p.object)?;
        let mut attributes = object.attributes.clone();
        attributes.extend(p.attributes.clone());
        Ok(Outcome::new(vec![Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: Some(attributes), body: None }]))
    }
}

fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, Tag);
    Session::new(registry)
}

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn said(record: &RunRecord) -> String {
    record.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join(" | ")
}

fn box_solid(s: &mut Session, name: &str, x: f64, z: (f64, f64), attributes: serde_json::Value) -> ObjectId {
    let (x0, x1, y0, y1) = (x, x + 100.0, 0.0, 50.0);
    let vertices: Vec<[f64; 3]> = (0..8)
        .map(|i| [E + if i & 1 == 1 { x1 } else { x0 }, N + if i >> 1 & 1 == 1 { y1 } else { y0 }, if i >> 2 & 1 == 1 { z.1 } else { z.0 }])
        .collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": name, "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
    s.run("test.tag", json!({ "object": id, "attributes": attributes })).unwrap();
    id
}

const STACK: [&str; 2] = ["OB", "L"];

fn pit(s: &mut Session) -> Vec<ObjectId> {
    let mut ids = Vec::new();
    for strip in 1..=8 {
        let x = (strip as f64 - 1.0) * 100.0;
        let tag = |mut a: serde_json::Value| {
            a["strip"] = json!(strip as f64);
            a["block"] = json!("B1");
            a
        };
        ids.push(box_solid(s, &format!("{strip}_B1_OB"), x, (20.0, 30.0), tag(json!({ "horizon": "OB", "material": "waste", "seam": "L" }))));
        ids.push(box_solid(s, &format!("{strip}_B1_L"), x, (12.0, 15.0), tag(json!({ "horizon": "L", "material": "coal", "seam": "L", "rd": 1.5, "ash": 12.0 }))));
    }
    ids
}

const LOSS: &str = "def formula(unit, p):\n    if unit.material == \"coal\":\n        unit.lost = (p.roof_loss + p.floor_loss) * 5000\n        unit.wet = p.mad\n";

/// Rows top down: waste's density, the roof loss in strips 4 to 6, then everywhere else.
const ASSUMPTIONS: &str = "when material,when strip,rd (t/m3),roof_loss (m),floor_loss (m),mad (%)\nwaste,,2.3,,,\ncoal,4-6,,0.2,,\n,,,0.1,0.05,2.5\n";

/// The reserves table Base, its parameters its own, and the parameters' id.
fn case(s: &mut Session) -> (ObjectId, ObjectId, Vec<ObjectId>) {
    let ids = pit(s);
    let assumptions = created(&s.run("parameters.save", json!({ "name": "assumptions", "csv": ASSUMPTIONS })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "lost", "kind": "other", "rule": { "by": "sum" }, "from": "worked" },
            { "name": "wet", "kind": "other", "rule": { "by": "weighted_by", "field": "volume" }, "from": "worked" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "loss", "formula": { "script": LOSS } }, { "step": "final" }],
        "parameters": [assumptions],
    });
    let flow = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": content })).unwrap())[0];
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Base" })).unwrap())[0];
    s.run("table.own_recipe", json!({ "table": id })).unwrap();
    let setup = table(s, id).setup().unwrap();
    let Body::Dataflow(d) = &s.project().object(setup.dataflow).unwrap().body else { panic!("a dataflow") };
    let own = setup.tables.unwrap_or_else(|| d.parameters.clone())[0];
    (id, own, ids)
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    (**t).clone()
}

fn parameters(s: &Session, id: ObjectId) -> ParameterTable {
    let Body::ParameterTable(t) = &s.project().object(id).unwrap().body else { panic!("a parameter table") };
    (**t).clone()
}

/// The coal lost to waste, a strip at a time.
fn lost(s: &Session, id: ObjectId) -> Vec<f64> {
    let t = table(s, id);
    let c = t.column("ROM\\Waste\\lost").expect("the coal lost");
    let ColumnValues::Number(v) = &c.values else { panic!("numbers") };
    v.iter().map(|x| x.unwrap_or(0.0)).collect()
}

/// Every number of the table, bit for bit.
fn every_number(t: &Table) -> BTreeMap<String, Vec<Option<u64>>> {
    t.columns.iter().filter_map(|c| if let ColumnValues::Number(v) = &c.values { Some((c.name.clone(), v.iter().map(|x| x.map(f64::to_bits)).collect())) } else { None }).collect()
}

fn run_again(s: &mut Session, id: ObjectId) {
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
}

fn why(s: &Session, id: ObjectId) -> Vec<String> {
    case_state(s.project(), s.log(), id).unwrap().dataflows.into_iter().flat_map(|d| d.why).collect()
}

fn words(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn save(s: &mut Session, id: ObjectId, name: &str, t: &ParameterTable) -> Result<RunRecord, CommandError> {
    s.run("parameters.save", json!({ "table": id, "name": name, "content": t }))
}

const BY_HAND: [f64; 8] = [750.0, 750.0, 750.0, 1250.0, 1250.0, 1250.0, 750.0, 750.0];

fn near(a: &[f64], b: &[f64]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6), "{a:?} isn't {b:?}");
}

#[test]
fn a_split_keeps_every_value_and_the_table_up_to_date() {
    let mut s = session();
    let (id, own, _) = case(&mut s);
    near(&lost(&s, id), &BY_HAND);
    run_again(&mut s, id);
    assert_eq!(why(&s, id), Vec::<String>::new());
    let before = every_number(&table(&s, id));

    // Suggested by what they're for.
    let suggested = split_suggestion(s.project(), own).unwrap();
    let names: Vec<(&str, usize)> = suggested.parts.iter().map(|p| (p.name.as_str(), p.columns.len())).collect();
    assert_eq!(names, [("Other", 1), ("Losses", 2), ("Moisture", 1)]);

    let parts = json!([{ "name": "Losses", "columns": ["roof_loss", "floor_loss"] }, { "name": "Density", "columns": ["rd"] }, { "name": "Moisture", "columns": ["mad"] }]);
    let r = s.run("parameters.split", json!({ "table": own, "parts": parts })).unwrap();
    assert!(said(&r).contains("split assumptions into Losses, Density, Moisture: every value the same"), "{}", said(&r));
    let made = created(&r);
    assert_eq!(made.len(), 2, "the table itself is the first part");
    // Each its own rows and the filters they use.
    let losses = parameters(&s, own);
    assert_eq!((losses.columns.len(), losses.rows.len(), losses.filters.clone()), (2, 2, vec!["material".to_string(), "strip".to_string()]));
    let density = parameters(&s, made[0]);
    assert_eq!((density.columns.len(), density.rows.len(), density.filters.clone()), (1, 1, vec!["material".to_string()]));
    assert!(parameters(&s, made[1]).filters.is_empty(), "moisture is for everywhere");

    // Not out of date, and the same bit for bit once run.
    assert_eq!(why(&s, id), Vec::<String>::new(), "nothing it reads changed");
    run_again(&mut s, id);
    assert_eq!(every_number(&table(&s, id)), before, "every number of the table");
    assert_eq!(why(&s, id), Vec::<String>::new());

    // One value of a part changed puts it out of date, naming the part.
    let mut moisture = parameters(&s, made[1]);
    moisture.rows[0].values.insert("mad".into(), ParamValue::Number(3.0));
    save(&mut s, made[1], "Moisture", &moisture).unwrap();
    assert_eq!(why(&s, id), vec!["Moisture changed".to_string()]);
}

/// The table's first run read the originals, before its recipe was its own: a split of its own copy still changes nothing it
/// reads, and a value changed in a part after does.
#[test]
fn a_split_before_the_table_runs_again_leaves_it_up_to_date() {
    let mut s = session();
    let (id, own, _) = case(&mut s);
    let changed = |s: &Session| changed_since(s.project(), s.log(), id).unwrap();
    assert!(changed(&s).is_empty(), "{:?}", changed(&s));
    s.run("parameters.split", json!({ "table": own })).unwrap();
    assert!(changed(&s).is_empty(), "{:?}", changed(&s));
    assert_eq!(why(&s, id), Vec::<String>::new());
    let mut first = parameters(&s, own);
    let c = first.columns[0].name.clone();
    first.rows.iter_mut().find(|r| r.values.contains_key(&c)).unwrap().values.insert(c, ParamValue::Number(9.0));
    let name = s.project().object(own).unwrap().name.clone();
    save(&mut s, own, &name, &first).unwrap();
    assert_eq!(changed(&s).others, [name]);
}

#[test]
fn one_undo_puts_a_split_back_and_a_part_changed_since_is_said() {
    let mut s = session();
    let (id, own, _) = case(&mut s);
    run_again(&mut s, id);
    let (was, tables) = (parameters(&s, own), s.project().objects().count());
    s.run("parameters.split", json!({ "table": own })).unwrap();
    assert_eq!(s.project().objects().count(), tables + 2);
    // Split, and a part edited before the next run: the table it ran on reads differently now.
    let losses = s.project().objects().find(|o| o.name == "Losses").unwrap().id;
    let mut t = parameters(&s, losses);
    t.rows[0].values.insert("roof_loss".into(), ParamValue::Number(0.3));
    save(&mut s, losses, "Losses", &t).unwrap();
    assert!(!why(&s, id).is_empty(), "a value changed");
    s.undo();
    assert_eq!(why(&s, id), Vec::<String>::new());
    s.undo();
    assert_eq!((parameters(&s, own), s.project().objects().count()), (was, tables));
    assert_eq!(why(&s, id), Vec::<String>::new());
}

#[test]
fn a_split_that_would_lose_a_value_or_a_name_is_refused() {
    let mut s = session();
    let (id, own, _) = case(&mut s);
    let split = |s: &mut Session, parts: serde_json::Value| s.run("parameters.split", json!({ "table": own, "parts": parts })).unwrap_err().to_string();
    let e = split(&mut s, json!([{ "name": "Losses", "columns": ["roof_loss", "floor_loss"] }, { "name": "Density", "columns": ["rd"] }]));
    assert!(e.contains("mad is in no part"), "{e}");
    let e = split(&mut s, json!([{ "name": "A", "columns": ["roof_loss", "floor_loss", "mad"] }, { "name": "B", "columns": ["rd", "mad"] }]));
    assert!(e.contains("mad is in A and B"), "{e}");
    let e = split(&mut s, json!([{ "name": "A", "columns": ["roof_loss", "floor_loss", "mad"] }, { "name": "a", "columns": ["rd"] }]));
    assert!(e.contains("two parts are named a"), "{e}");

    // A column looked up by the table's name stays with the name.
    let name = s.project().object(own).unwrap().name.clone();
    let script = format!("def formula(row, p):\n    row.depth = lookup(\"{name}\", \"roof_loss\", row, default=0)\n");
    s.run("table.calculate", json!({ "table": id, "column": { "name": "depth", "unit": "m", "script": script, "rule": { "by": "same", "total": "largest" } } })).unwrap();
    let e = split(&mut s, json!([{ "name": "Losses", "columns": ["roof_loss", "floor_loss"] }, { "name": "The rest", "columns": ["rd", "mad"] }]));
    assert!(e.contains("roof_loss is read by the name") && e.contains("Base › depth"), "{e}");
    let suggested = split_suggestion(s.project(), own).unwrap();
    assert_eq!(suggested.parts.iter().find(|p| p.name == name).unwrap().columns, ["roof_loss"]);
    s.run("parameters.split", json!({ "table": own })).unwrap();
    assert_eq!(s.project().object(own).unwrap().name, name, "the part read by name is the table itself");
}

#[test]
fn a_row_is_for_a_named_range_or_picked_blocks() {
    let mut s = session();
    let (id, own, ids) = case(&mut s);
    // Deep by words, and two blocks picked: strips 1 and 8.
    s.run("range.save", json!({ "table": id, "name": "Deep", "words": { "strip": "4-6" } })).unwrap();
    let place = zd_core::ranges::path_of(&table(&s, id).node_keys()[0])[0].clone();
    s.run("range.save", json!({ "table": id, "name": "Ends", "nodes": [format!("1 @ {place} › 1"), format!("8 @ {place} › 8")] })).unwrap();

    let mut t = parameters(&s, own);
    t.filters.push("range".into());
    t.rows[1].when = words(&[("material", "coal"), ("range", "Deep")]);
    let mut ends = t.rows[1].clone();
    ends.when = words(&[("range", "Ends")]);
    ends.values.insert("roof_loss".into(), ParamValue::Number(0.5));
    t.rows.insert(1, ends);
    let name = s.project().object(own).unwrap().name.clone();
    save(&mut s, own, &name, &t).unwrap();
    let deep = table(&s, id).ranges.iter().find(|r| r.name == "Deep").unwrap().id;
    assert_eq!(parameters(&s, own).rows[2].when.get("range"), Some(&deep.to_string()), "kept by id");

    // 0.55 m over 5,000 m² at both ends, 1,250 m³ in Deep, 750 m³ in between.
    run_again(&mut s, id);
    near(&lost(&s, id), &[2750.0, 750.0, 750.0, 1250.0, 1250.0, 1250.0, 750.0, 2750.0]);

    // A rename follows, a change to the range puts the table out of date, a delete is refused with the row named.
    s.run("range.rename", json!({ "table": id, "range": "Deep", "name": "Deep strips" })).unwrap();
    assert_eq!(why(&s, id), Vec::<String>::new());
    let e = s.run("range.delete", json!({ "table": id, "range": "Deep strips" })).unwrap_err().to_string();
    assert!(e.contains(&format!("Deep strips is used by {name} row 3")), "{e}");
    s.run("range.save", json!({ "table": id, "range": "Deep strips", "name": "Deep strips", "words": { "strip": "4-5" } })).unwrap();
    assert_eq!(why(&s, id), vec!["range Deep strips changed".to_string()]);
    run_again(&mut s, id);
    near(&lost(&s, id), &[2750.0, 750.0, 750.0, 1250.0, 1250.0, 750.0, 750.0, 2750.0]);

    // A range the table hasn't is refused, never read as no row.
    let mut bad = parameters(&s, own);
    bad.rows[1].when = words(&[("range", "Shallow")]);
    let e = save(&mut s, own, &name, &bad).unwrap_err().to_string();
    assert!(e.contains("row 2: there's no range Shallow on this table"), "{e}");

    // A calculated column reads the row by its range too, through p and by name.
    let script = format!("def formula(row, p):\n    row.twice = p.roof_loss + lookup(\"{name}\", \"roof_loss\", row)\n");
    s.run("table.calculate", json!({ "table": id, "column": { "name": "twice", "unit": "m", "script": script, "rule": { "by": "same", "total": "largest" }, "parameters": [own] } })).unwrap();
    let worked = zd_commands::table_calc::with_worked_out(&table(&s, id), &|n| n == "twice", s.project()).unwrap().0.unwrap();
    let ColumnValues::Number(v) = &worked.column("twice").unwrap().values else { panic!("numbers") };
    // Rows with a material to them read coal's row by their range alone where it says no material: the ends.
    assert!((v[0].unwrap() - 1.0).abs() < 1e-9 && (v[7].unwrap() - 1.0).abs() < 1e-9 && (v[1].unwrap() - 0.2).abs() < 1e-9, "{v:?}");

    // The value a picked block takes, and the row it's from: strip 1's coal takes the roof loss of Ends, its floor loss
    // of everywhere, the rows above leaving it blank.
    let picked = parameters_for_solid(s.project(), &[own], None, ids[1]).unwrap();
    let from = |c: &str| picked.gives.get(c).map(|g| g.row);
    assert_eq!(from("roof_loss"), Some(1));
    assert_eq!(from("floor_loss"), Some(3));
}

#[test]
fn a_rows_blocks_are_counted_and_picked_blocks_make_a_range() {
    let mut s = session();
    let (id, own, ids) = case(&mut s);
    s.run("range.save", json!({ "table": id, "name": "Deep", "words": { "strip": "4-6" } })).unwrap();
    let row = |when: &[(&str, &str)]| zd_core::ParameterRow { when: words(when), values: BTreeMap::new() };
    let mut t = parameters(&s, own);
    t.rows = vec![row(&[("range", "Deep")]), row(&[("strip", "1-2")]), row(&[]), row(&[("material", "coal"), ("strip", "4")]), row(&[("range", "Nowhere")])];
    let counted = parameter_rows(s.project(), own, &t, &words(&[("strip", "5")])).unwrap();
    assert_eq!((counted.table.as_deref(), counted.counted.as_str()), (Some("Base"), "block"));
    assert_eq!(counted.blocks, [Some(3), Some(2), Some(8), None, Some(0)], "material is a piece's, not a column of the table");
    assert_eq!(counted.touches, [true, false, true, false, false]);
    assert_eq!(counted.said, ["row 5: there's no range Nowhere on this table"]);

    // Strips 4 to 6, coal and waste picked: one range that keeps exactly those blocks.
    let ranges = range_of_solids(s.project(), own, &ids[6..12]).unwrap();
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    assert_eq!(zd_core::leaves::rows_fitting(&table(&s, id), &zd_core::filter_from_words(&ranges[0]).unwrap()), [3, 4, 5], "{ranges:?}");
    assert!(range_of_solids(s.project(), own, &[]).unwrap_err().to_string().contains("pick the blocks"));
}

/// The names of a table's own parameters, as its Parameters sheet lists them.
fn listed(s: &Session, id: ObjectId) -> Vec<String> {
    zd_commands::builtin::table_recipe(s.project(), id).unwrap().into_iter().filter(|o| o.kind == "parameter table" && o.owned).map(|o| o.name).collect()
}

/// A new parameter of one column and one row for everywhere, blank or holding a value.
fn one_column(name: &str, unit: &str, value: Option<f64>) -> serde_json::Value {
    let values = value.map_or(json!({}), |v| json!({ name: v }));
    json!({ "filters": [], "columns": [{ "name": name, "unit": unit }], "rows": [{ "when": {}, "values": values }] })
}

#[test]
fn a_new_parameter_is_the_tables_own_and_changes_no_number_until_it_holds_one() {
    let mut s = session();
    let (id, own, _) = case(&mut s);
    let before = every_number(&table(&s, id));
    let steps = s.undo_steps();
    let swell = created(&s.run("parameters.save", json!({ "name": " Swell ", "content": one_column("swell", "m", None), "belongs_to": id, "folder": "Extra" })).unwrap())[0];
    let first = s.project().object(own).unwrap().name.clone();
    assert_eq!(listed(&s, id), vec![first.clone(), "Swell".to_string()], "read last");
    let of = zd_commands::builtin::table_recipe(s.project(), id).unwrap().into_iter().find(|o| o.id == swell).unwrap();
    assert_eq!((of.folder.as_deref(), of.rows, of.columns), (Some("Extra"), Some(1), Some(1)));
    assert_eq!(why(&s, id), Vec::<String>::new(), "blank, it changes nothing");
    run_again(&mut s, id);
    assert_eq!(every_number(&table(&s, id)), before);
    assert_eq!(why(&s, id), Vec::<String>::new());

    // A second, blank too, before the table runs again; then the first is given 0.10 m everywhere: it's what's said.
    s.run("parameters.save", json!({ "name": "Haul", "content": one_column("km", "km", None), "belongs_to": id })).unwrap();
    assert_eq!(why(&s, id), Vec::<String>::new());
    let mut t = parameters(&s, swell);
    t.rows[0].values.insert("swell".into(), ParamValue::Number(0.1));
    save(&mut s, swell, "Swell", &t).unwrap();
    assert_eq!(why(&s, id), vec!["Swell changed".to_string()]);

    // Read by the table's formula on the next run: 0.10 m over 5,000 m2 is 500 m3 more a block.
    let flow = table(&s, id).setup().unwrap().dataflow;
    let o = s.project().object(flow).unwrap().clone();
    let Body::Dataflow(d) = &o.body else { panic!("a dataflow") };
    let mut content = serde_json::to_value(&**d).unwrap();
    content["steps"][1]["formula"]["script"] = json!(LOSS.replace("p.floor_loss)", "p.floor_loss + p.swell)"));
    s.run("dataflow.save", json!({ "dataflow": flow, "name": o.name, "content": content })).unwrap();
    run_again(&mut s, id);
    near(&lost(&s, id), &BY_HAND.map(|v| v + 500.0));
    assert_eq!(why(&s, id), Vec::<String>::new());

    // Everything put back, one undo a run.
    while s.undo_steps() > steps + 1 {
        s.undo().unwrap();
    }
    assert_eq!(listed(&s, id).len(), 2);
    s.undo().unwrap();
    assert_eq!(listed(&s, id), vec![first], "one undo takes a new one off");
    assert_eq!(every_number(&table(&s, id)), before);
}

#[test]
fn a_new_parameter_never_takes_a_value_an_older_one_gives() {
    let mut s = session();
    let (id, own, _) = case(&mut s);
    // A copy of the one there gives nothing it doesn't.
    let t = parameters(&s, own);
    s.run("parameters.save", json!({ "name": "A copy", "content": t, "belongs_to": id })).unwrap();
    assert_eq!(why(&s, id), Vec::<String>::new());
    // Another with a roof loss of its own is read after: said, as it's new, and the numbers stay when the table runs.
    s.run("parameters.save", json!({ "name": "Deep roof", "content": one_column("roof_loss", "m", Some(0.9)), "belongs_to": id })).unwrap();
    assert_eq!(why(&s, id), vec!["Deep roof changed".to_string()]);
    run_again(&mut s, id);
    near(&lost(&s, id), &BY_HAND);
    assert_eq!(why(&s, id), Vec::<String>::new());

    // A table with a list of its own (an item added from a library gives it one) reads it after that list, and is no more
    // out of date for a blank one.
    let mut p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    p.tables = Some(vec![own]);
    (p.table, p.previous) = (None, None);
    let mut p = serde_json::to_value(&p).unwrap();
    p["name"] = json!("Listed");
    let id = created(&s.run("reserves.run", p).unwrap())[0];
    assert_eq!(table(&s, id).setup().unwrap().tables, Some(vec![own]));
    assert_eq!(why(&s, id), Vec::<String>::new());
    let blank = created(&s.run("parameters.save", json!({ "name": "Blank", "content": one_column("x", "", None), "belongs_to": id })).unwrap())[0];
    assert_eq!(table(&s, id).setup().unwrap().tables, Some(vec![own, blank]));
    assert_eq!(why(&s, id), Vec::<String>::new());
    run_again(&mut s, id);
    near(&lost(&s, id), &BY_HAND);
}

#[test]
fn a_new_parameter_on_a_table_with_no_dataflow_is_listed_looked_up_and_copied_with_it() {
    let mut s = session();
    let id = created(&s.run("table.import", json!({ "name": "Plan", "csv": "strip,tonnes\n1,100\n2,300\n" })).unwrap())[0];
    let content = json!({ "filters": ["strip"], "columns": [{ "name": "km", "unit": "km" }], "rows": [{ "when": { "strip": "2" }, "values": { "km": 4.0 } }, { "when": {}, "values": { "km": 2.5 } }] });
    s.run("parameters.save", json!({ "name": "Haul", "content": content, "belongs_to": id })).unwrap();
    assert_eq!(listed(&s, id), vec!["Haul".to_string()]);

    // 100 t over 2.5 km and 300 t over 4 km.
    let script = "def formula(row, p):\n    row.tkm = row.tonnes * lookup(\"Haul\", \"km\", row)\n";
    s.run("table.calculate", json!({ "table": id, "column": { "name": "tkm", "unit": "t.km", "script": script, "rule": { "by": "sum" } } })).unwrap();
    let worked = zd_commands::table_calc::with_worked_out(&table(&s, id), &|n| n == "tkm", s.project()).unwrap().0.unwrap();
    let ColumnValues::Number(v) = &worked.column("tkm").unwrap().values else { panic!("numbers") };
    assert!((v[0].unwrap() - 250.0).abs() < 1e-9 && (v[1].unwrap() - 1200.0).abs() < 1e-9, "{v:?}");

    // One nothing reads goes with a copy of the table too.
    s.run("parameters.save", json!({ "name": "Spare", "content": one_column("x", "", None), "belongs_to": id })).unwrap();
    let record = s.run("table.copy", json!({ "table": id, "name": "Plan B" })).unwrap();
    let copy = created(&record).into_iter().find(|&o| matches!(s.project().object(o).unwrap().body, Body::Table(_))).unwrap();
    assert_eq!(listed(&s, copy).len(), 2);
    assert_eq!(listed(&s, id).len(), 2);
}

#[test]
fn a_new_parameter_with_a_name_taken_or_no_table_is_refused() {
    let mut s = session();
    let (id, own, ids) = case(&mut s);
    s.run("parameters.save", json!({ "name": "Swell", "content": one_column("swell", "m", None), "belongs_to": id })).unwrap();
    let mut refused = |params: serde_json::Value| s.run("parameters.save", params).unwrap_err().to_string();
    let content = one_column("x", "", None);
    let e = refused(json!({ "name": "swell", "content": content, "belongs_to": id }));
    assert!(e.contains("there's a parameter named Swell already: give this one another name"), "{e}");
    let e = refused(json!({ "name": "  ", "content": content, "belongs_to": id }));
    assert!(e.contains("the parameter needs a name"), "{e}");
    let e = refused(json!({ "table": own, "name": "x", "content": content, "belongs_to": id }));
    assert!(e.contains("stays with the table it belongs to"), "{e}");
    refused(json!({ "name": "x", "content": content, "belongs_to": ids[0] }));
}

#[test]
fn a_new_parameter_on_a_table_whose_dataflow_was_copied_since_it_ran_is_said_by_its_name() {
    let mut s = session();
    let (id, _, _) = case(&mut s);
    // A copy of the table: its last run read the originals, its own dataflow and parameters are copies of them.
    let record = s.run("table.copy", json!({ "table": id, "name": "Copied" })).unwrap();
    let copy = created(&record).into_iter().find(|&o| matches!(s.project().object(o).unwrap().body, Body::Table(_))).unwrap();
    let ran = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", json!({ "dataflow": ran.dataflow, "blocks": ran.blocks, "stack": STACK, "layer": "reserves", "name": "Shares" })).unwrap();
    let shares = s.project().objects().find(|o| o.name == "Shares").unwrap().id;
    s.run("table.own_recipe", json!({ "table": shares })).unwrap();
    for id in [copy, shares] {
        let clean = why(&s, id);
        let name = format!("Swell {}", s.project().object(id).unwrap().name);
        let swell = created(&s.run("parameters.save", json!({ "name": name, "content": one_column("swell", "m", None), "belongs_to": id })).unwrap())[0];
        assert_eq!(why(&s, id), clean, "blank");
        let mut t = parameters(&s, swell);
        t.rows[0].values.insert("swell".into(), ParamValue::Number(0.1));
        save(&mut s, swell, &name, &t).unwrap();
        if clean.is_empty() {
            assert_eq!(why(&s, id), vec![format!("{name} changed")]);
        }
    }
    assert_eq!(why(&s, shares), vec!["Swell Shares changed".to_string()]);
}
