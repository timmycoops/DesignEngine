//! Ranges (Table model workstream 3, decision 0113): named filters kept on a table, used by name in its Input, its row
//! dataflows, its steps and its grid; converted from the filters kept before as a project opens; carried by Copy table,
//! Compare and the library.
//!
//! A made-up pit: strips 1 to 8, one block each, 100 m by 50 m, OB from RL 20 to 30 (waste, 50,000 m³) over the L seam
//! from RL 12 to 15 (coal, 15,000 m³ at RD 1.5, so 22,500 t). Haulage, a row dataflow, gives each coal row the
//! tonne-kilometres at 2 km on strips 1 to 3 and 3 km on 4 to 6: 45,000 t.km a block on 1 to 3, 67,500 on 4 to 6.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::builtin::{case_state, changed_since, library_save, rerun_params, table_compare, table_ranges};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, ColumnValues, ObjectId, Table};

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

fn reserves(s: &mut Session) -> ObjectId {
    let table = created(&s.run("parameters.save", json!({ "name": "assumptions", "csv": "when material,rd (t/m3)\nwaste,2.3\n" })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "final" }],
        "parameters": [table],
    });
    created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": content })).unwrap())[0]
}

const COAL_TONNES: &str = "Imported\\Coal\\tonnes";

const HAUL: &str = r#"def formula(row, p):
    row.distance = p.distance
    row.tkm = row["Imported\\Coal\\tonnes"] * p.distance
"#;

fn haulage(s: &mut Session, when: serde_json::Value) -> ObjectId {
    let distances = created(&s.run("parameters.save", json!({ "name": "haul distances", "csv": "when strip,distance (km)\n1-3,2\n4-6,3\n,5\n" })).unwrap())[0];
    let content = json!({
        "rows": true,
        "fields": [
            { "name": "distance", "kind": "other", "rule": { "by": "same", "total": "largest" }, "from": "worked" },
            { "name": "tkm", "kind": "other", "rule": { "by": "sum" }, "from": "worked" },
        ],
        "units": { "distance": "km", "tkm": "t.km" },
        "steps": [{ "step": "haul", "formula": { "script": HAUL, "when": when } }],
        "parameters": [distances],
    });
    created(&s.run("dataflow.save", json!({ "name": "Haulage", "content": content })).unwrap())[0]
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    (**t).clone()
}

fn numbers(t: &Table, name: &str) -> Vec<Option<f64>> {
    let Some(c) = t.column(name) else { panic!("no column {name}") };
    let ColumnValues::Number(v) = &c.values else { panic!("numbers") };
    v.clone()
}

/// Every number column's values, bit for bit.
fn every_number(t: &Table) -> Vec<(String, Vec<Option<u64>>)> {
    t.columns
        .iter()
        .filter_map(|c| match &c.values {
            ColumnValues::Number(v) => Some((c.name.clone(), v.iter().map(|x| x.map(f64::to_bits)).collect())),
            ColumnValues::Text(_) => None,
        })
        .collect()
}

fn total(t: &Table, name: &str) -> f64 {
    numbers(t, name).into_iter().flatten().sum()
}

fn case(s: &mut Session) -> ObjectId {
    let ids = pit(s);
    let flow = reserves(s);
    created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Base" })).unwrap())[0]
}

fn with_rows(s: &mut Session, id: ObjectId, rows: serde_json::Value, filter: Option<serde_json::Value>) {
    let mut setup = serde_json::to_value(table(s, id).setup().unwrap()).unwrap();
    setup["row_dataflows"] = rows;
    if let Some(f) = filter {
        setup["blocks"]["filter"] = f;
    }
    s.run("table.setup", json!({ "table": id, "setup": setup })).unwrap();
}

fn run_again(s: &mut Session, id: ObjectId) {
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
}

fn words(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Why each of a table's dataflows is out of date, by name: empty where all are up to date.
fn why(s: &Session, id: ObjectId) -> Vec<(String, Vec<String>)> {
    case_state(s.project(), s.log(), id).unwrap().dataflows.into_iter().filter(|d| !d.up_to_date).map(|d| (d.name, d.why)).collect()
}

#[test]
fn ranges_hold_what_their_words_or_nodes_pick_and_a_rename_follows() {
    let mut s = session();
    let id = case(&mut s);
    let rows = table(&s, id).rows();
    assert_eq!(rows, 8, "a leaf a strip, OB and L in it");

    // Words: strips 1 to 3, three leaves; East but strip 2, two.
    let r = s.run("range.save", json!({ "table": id, "name": "East", "words": { "strip": "1-3" } })).unwrap();
    assert!(said(&r).contains("saved East on Base: strip: 1-3, 3 leaves now"), "{}", said(&r));
    s.run("range.save", json!({ "table": id, "name": "East coal", "words": { "range": "east", "strip": "!2" } })).unwrap();
    let t = table(&s, id);
    let east = t.ranges.iter().find(|r| r.name == "East").unwrap().id;
    let coal = t.ranges.iter().find(|r| r.name == "East coal").unwrap();
    assert_eq!(coal.words.get("range"), Some(&east.to_string()), "kept by id");
    let held = zd_core::leaves::rows_fitting(&t, &words(&[("range", "East coal")]));
    assert_eq!(held, zd_core::leaves::rows_fitting(&t, &words(&[("strip", "1, 3")])), "the range holds what its words keep");
    assert_eq!(held.len(), 2);
    assert!((held.iter().map(|&i| numbers(&t, COAL_TONNES)[i].unwrap()).sum::<f64>() - 2.0 * 22_500.0).abs() < 1e-6, "45,000 t of coal");

    // Picked nodes: strip 2 by its place, and a strip the table hasn't, kept and listed.
    let key = &t.node_keys()[0];
    let place: Vec<String> = zd_core::ranges::path_of(key);
    let strip2 = format!("2 @ {} › 2", place[0]);
    let r = s.run("range.save", json!({ "table": id, "name": "Picked", "nodes": [strip2, format!("9 @ {} › 9", place[0])] })).unwrap();
    assert!(said(&r).contains("1 leaf now") && said(&r).contains("1 of the nodes picked aren't in Base now"), "{}", said(&r));
    let views = table_ranges(s.project(), id).unwrap();
    let picked = views.iter().find(|v| v.name == "Picked").unwrap();
    assert_eq!((picked.nodes.len(), picked.missing.len()), (1, 1));

    // A rename follows everywhere it's named by id; a delete of one in use is refused, naming where.
    s.run("range.rename", json!({ "table": id, "range": "East", "name": "Eastern" })).unwrap();
    let views = table_ranges(s.project(), id).unwrap();
    assert_eq!(views.iter().find(|v| v.name == "East coal").unwrap().words.get("range").map(String::as_str), Some("Eastern"));
    let refused = s.run("range.delete", json!({ "table": id, "range": "Eastern" })).unwrap_err().to_string();
    assert!(refused.contains("Eastern is used by range East coal"), "{refused}");
    // Coming back to itself is refused; a name taken is refused.
    let refused = s.run("range.save", json!({ "table": id, "range": "Eastern", "name": "Eastern", "words": { "range": "East coal" } })).unwrap_err().to_string();
    assert!(refused.contains("Eastern names East coal, which comes back to Eastern"), "{refused}");
    let refused = s.run("range.save", json!({ "table": id, "name": "picked", "words": { "strip": "4" } })).unwrap_err().to_string();
    assert!(refused.contains("has a range picked already"), "{refused}");
    // Deleted once nothing uses it; one undo puts it back.
    s.run("range.delete", json!({ "table": id, "range": "East coal" })).unwrap();
    s.run("range.delete", json!({ "table": id, "range": "Eastern" })).unwrap();
    assert_eq!(table(&s, id).ranges.len(), 1);
    s.undo();
    assert_eq!(table(&s, id).ranges.len(), 2);
}

#[test]
fn old_filters_become_ranges_as_a_project_opens_and_every_number_stays() {
    let mut s = session();
    let id = case(&mut s);
    let haul = haulage(&mut s, json!({}));
    // As before ranges: the Input by words, Haulage's range by the same words.
    with_rows(&mut s, id, json!([{ "dataflow": haul, "range": { "strip": "1-6" } }]), Some(json!({ "strip": "1-6" })));
    run_again(&mut s, id);
    let before = every_number(&table(&s, id));
    assert!((total(&table(&s, id), "Haulage\\tkm") - 337_500.0).abs() < 1e-6);
    assert_eq!(table(&s, id).rows(), 6, "strips 1 to 6 taken");

    let dir = std::env::temp_dir().join(format!("zd-ranges-{}-open", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("ranges.zdp");
    s.save(&path).unwrap();
    let mut s = Session::open(&path).unwrap();
    let notes = s.converted().to_vec();
    assert!(notes.iter().any(|n| n.starts_with("Base: its filters made ranges, Input (strip: 1-6)")), "{notes:?}");
    let t = table(&s, id);
    assert_eq!(t.ranges.len(), 1, "the same words kept once");
    let input = t.ranges[0].id.to_string();
    let setup = &t.setup().unwrap();
    assert_eq!(setup.blocks.filter.get("range"), Some(&input));
    let row = setup.row_dataflows.iter().find(|r| r.dataflow != ObjectId::new()).unwrap();
    assert_eq!(row.range.get("range"), Some(&input));
    assert_eq!(why(&s, id), Vec::<(String, Vec<String>)>::new(), "nothing out of date: the ranges hold the rows the words did");
    assert!(changed_since(s.project(), s.log(), id).unwrap().is_empty());

    // Run again on the ranges: every number the same, bit for bit.
    run_again(&mut s, id);
    assert_eq!(every_number(&table(&s, id)), before, "every number the same");

    // Saved and opened again: nothing more to convert.
    s.save(&path).unwrap();
    let again = Session::open(&path).unwrap();
    assert!(!again.converted().iter().any(|n| n.contains("ranges")), "{:?}", again.converted());
    drop(again);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_step_names_a_range_and_changing_the_range_puts_the_table_out_of_date() {
    let mut s = session();
    let id = case(&mut s);
    let haul = haulage(&mut s, json!({}));
    with_rows(&mut s, id, json!([{ "dataflow": haul }]), None);
    // The table owns Haulage (0111), so its step can name the table's ranges.
    s.run("table.own_recipe", json!({ "table": id })).unwrap();
    s.run("range.save", json!({ "table": id, "name": "Near", "words": { "strip": "1-3" } })).unwrap();
    let Body::Dataflow(d) = &s.project().object(haul).unwrap().body else { panic!("a dataflow") };
    let mut content = serde_json::to_value(&**d).unwrap();
    content["steps"][0]["formula"]["when"] = json!({ "range": "Near" });
    s.run("dataflow.save", json!({ "dataflow": haul, "name": "Haulage", "content": content.clone() })).unwrap();
    let Body::Dataflow(d) = &s.project().object(haul).unwrap().body else { panic!("a dataflow") };
    let near = table(&s, id).ranges[0].id;
    assert_eq!(d.steps[0].formula.as_ref().unwrap().when.get("range"), Some(&near.to_string()), "kept by id");

    run_again(&mut s, id);
    assert!((total(&table(&s, id), "Haulage\\tkm") - 3.0 * 45_000.0).abs() < 1e-6, "only strips 1 to 3: 135,000 t.km");
    assert_eq!(why(&s, id), Vec::<(String, Vec<String>)>::new());

    // Near changed: the table is out of date, naming it.
    s.run("range.save", json!({ "table": id, "range": "Near", "name": "Near", "words": { "strip": "1-2" } })).unwrap();
    // One out of date (0115, 5c-2): the table's, its row steps with it.
    assert_eq!(why(&s, id), vec![("Reserves".to_string(), vec!["range Near changed".to_string()]), ("Haulage".to_string(), vec!["it runs with Base, which is out of date".to_string()])]);
    run_again(&mut s, id);
    assert!((total(&table(&s, id), "Haulage\\tkm") - 2.0 * 45_000.0).abs() < 1e-6, "90,000 t.km");
    assert_eq!(why(&s, id), Vec::<(String, Vec<String>)>::new());

    // In use: a delete is refused, naming the step. A step naming a range the table hasn't is refused on save.
    let refused = s.run("range.delete", json!({ "table": id, "range": "Near" })).unwrap_err().to_string();
    assert!(refused.contains("Near is used by Haulage's step haul"), "{refused}");
    content["steps"][0]["formula"]["when"] = json!({ "range": "Far" });
    let refused = s.run("dataflow.save", json!({ "dataflow": haul, "name": "Haulage", "content": content })).unwrap_err().to_string();
    assert!(refused.contains("there's no range Far on this table"), "{refused}");
}

#[test]
fn copy_compare_and_the_library_carry_ranges() {
    let mut s = session();
    let id = case(&mut s);
    s.run("table.own_recipe", json!({ "table": id })).unwrap();
    s.run("range.save", json!({ "table": id, "name": "Near", "words": { "strip": "1-3" } })).unwrap();
    s.run("range.save", json!({ "table": id, "name": "Near coal", "words": { "range": "Near", "strip": "!2" } })).unwrap();
    // A view and a chart on Near (decision 0117, workstream 3), carried as the ranges are.
    let field = table(&s, id).columns.iter().find(|c| matches!(c.values, ColumnValues::Number(_)) && c.rule.is_some()).unwrap().name.clone();
    s.run("table.save_view", json!({ "table": id, "name": "Near by strip", "when": { "range": "Near" }, "group": ["strip"] })).unwrap();
    s.run("table.save_chart", json!({ "table": id, "name": "Near bars", "kind": "bars", "when": { "range": "Near" }, "fields": [field], "along": "strip" })).unwrap();
    // And a check on Near (workstream 4).
    s.run("table.save_check", json!({ "table": id, "name": "Near none huge", "kind": "no_rows", "when": { "range": "Near", field.as_str(): ">1e15" } })).unwrap();
    // Run again keeps them, as it keeps the ranges.
    let (views, charts, checks) = (table(&s, id).views, table(&s, id).charts, table(&s, id).checks);
    s.run_table(id, &[]).unwrap();
    assert_eq!((table(&s, id).views, table(&s, id).charts, table(&s, id).checks), (views, charts, checks), "a run keeps its views, charts and checks");

    // Copy table copies them; Compare lists a range that differs first.
    let copy = created(&s.run("table.copy", json!({ "table": id, "name": "Copy" })).unwrap()).into_iter().find(|&c| matches!(s.project().object(c).unwrap().body, Body::Table(_))).unwrap();
    assert_eq!(table(&s, copy).ranges, table(&s, id).ranges, "the same ranges, the same ids");
    assert_eq!((table(&s, copy).views, table(&s, copy).charts), (table(&s, id).views, table(&s, id).charts), "the same views and charts");
    assert_eq!(table(&s, copy).checks, table(&s, id).checks, "the same checks");
    s.run("range.save", json!({ "table": copy, "range": "Near", "name": "Near", "words": { "strip": "1-2" } })).unwrap();
    let c = table_compare(s.project(), id, copy).unwrap();
    assert_eq!(c.recipe.first().map(String::as_str), Some("range Near: strip: 1-3 against strip: 1-2"), "{:?}", c.recipe);
    assert!(!c.recipe.iter().any(|r| r.starts_with("chart") || r.starts_with("view") || r.starts_with("check")), "{:?}", c.recipe);
    s.run("table.save_chart", json!({ "table": copy, "chart": "Near bars", "name": "Near bars", "kind": "bars", "when": { "range": "Near" }, "fields": [field], "along": "block" })).unwrap();
    s.run("table.save_view", json!({ "table": copy, "name": "Copy's own" })).unwrap();
    let c = table_compare(s.project(), id, copy).unwrap();
    assert!(c.recipe.iter().any(|r| r == "chart Near bars set differently"), "{:?}", c.recipe);
    assert!(c.recipe.iter().any(|r| r == "view Copy's own only in Copy"), "{:?}", c.recipe);
    s.run("table.save_check", json!({ "table": copy, "check": "Near none huge", "name": "Near none huge", "kind": "no_rows", "when": { field.as_str(): ">1e15" } })).unwrap();
    s.run("table.save_check", json!({ "table": copy, "name": "Against the first", "kind": "total", "field": field, "against": { "table": id } })).unwrap();
    let c = table_compare(s.project(), id, copy).unwrap();
    assert!(c.recipe.iter().any(|r| r == "check Near none huge set differently"), "{:?}", c.recipe);
    assert!(c.recipe.iter().any(|r| r == "check Against the first only in Copy"), "{:?}", c.recipe);

    // Saved to the library and added to another table, `strip` mapped to `strip`, a word on `ply` left out.
    let dir = std::env::temp_dir().join(format!("zd-ranges-{}-library", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let lib = dir.join("site.zdlib").to_string_lossy().into_owned();
    let near_coal = table(&s, id).ranges.iter().find(|r| r.name == "Near coal").unwrap().id;
    library_save(s.project(), &lib, id, Some(near_coal), "Near coal", "the near strips' coal").unwrap();
    let near = table(&s, id).ranges.iter().find(|r| r.name == "Near").unwrap().id;
    library_save(s.project(), &lib, id, Some(near), "Near", "").unwrap();
    let other = case_again(&mut s);
    s.run("library.add", json!({ "table": other, "library": lib, "item": "Near" })).unwrap();
    let r = s.run("library.add", json!({ "table": other, "library": lib, "item": "Near coal" })).unwrap();
    assert!(said(&r).contains("as its range Near coal"), "{}", said(&r));
    let t = table(&s, other);
    let added = t.ranges.iter().find(|r| r.name == "Near coal").unwrap();
    let near_there = t.ranges.iter().find(|r| r.name == "Near").unwrap().id;
    assert_eq!(added.words.get("range"), Some(&near_there.to_string()), "the range it names found by name in this table");
    assert_eq!(zd_core::ranges::range_rows(&t, added).len(), 2);

    // A whole recipe carries its ranges: added to a third table, it has Near and Near coal, Near coal naming its Near.
    library_save(s.project(), &lib, id, None, "Base recipe", "").unwrap();
    let third = case_again(&mut s);
    s.run("library.add", json!({ "table": third, "library": lib, "item": "Base recipe" })).unwrap();
    let t = table(&s, third);
    let names: Vec<&str> = t.ranges.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Near", "Near coal"]);
    assert_eq!(t.ranges[1].words.get("range"), Some(&t.ranges[0].id.to_string()));
    // And its view and chart, their words naming this table's Near by its id.
    assert_eq!(t.views.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["Near by strip"]);
    assert_eq!(t.charts.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Near bars"]);
    assert_eq!(t.views[0].when.get("range"), Some(&t.ranges[0].id.to_string()));
    assert_eq!(t.charts[0].when.get("range"), Some(&t.ranges[0].id.to_string()));
    assert_eq!(zd_commands::table_chart::saved_chart(s.project(), third, "Near bars").unwrap().categories, ["1", "2", "3"]);
    // And its check, naming this table's Near by its id, and passing here.
    assert_eq!(t.checks.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Near none huge"]);
    assert_eq!(t.checks[0].when.get("range"), Some(&t.ranges[0].id.to_string()));
    assert_eq!(zd_commands::table_checks::table_checks(s.project(), third).unwrap()[0].outcome, zd_commands::table_checks::CheckOutcome::Passes);
    // A check against another table is carried by that table's name, found here by it.
    library_save(s.project(), &lib, copy, None, "Copy recipe", "").unwrap();
    let fourth = case_again(&mut s);
    s.run("library.add", json!({ "table": fourth, "library": lib, "item": "Copy recipe" })).unwrap();
    let t = table(&s, fourth);
    let against = t.checks.iter().find(|c| c.name == "Against the first").unwrap();
    assert!(matches!(&against.against, Some(zd_core::CheckAgainst::Table { table, .. }) if *table == id), "{against:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A second table on the same blocks, by its own run.
fn case_again(s: &mut Session) -> ObjectId {
    let flow = s.project().objects().find(|o| o.name == "Reserves").unwrap().id;
    let ids: Vec<ObjectId> = s.project().objects().filter(|o| matches!(o.body, Body::Solid(_))).map(|o| o.id).collect();
    created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Other" })).unwrap())[0]
}
