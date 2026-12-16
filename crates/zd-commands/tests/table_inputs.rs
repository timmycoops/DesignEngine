//! A table's inputs (decision 0117, the Build Plan's "Build a table plan", workstream 1b): solids, a CSV and rows by hand
//! added to a table already made, a row a solid where there's no reserves dataflow, a CSV read again on Refresh, and an
//! input taken off with its rows.
//!
//! The solids are strip 3's blocks B1 and B2, 100 m by 50 m, four horizons each, as `table_take_in.rs` has them: eight
//! solids, 180,000 m³ in all, 70,000 m³ of it coal. Volumes of boxes add exactly; sums are checked to 1e-9, relative.

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, ColumnKind, ColumnValues, FieldRule, ObjectId, Table, TableIn};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;
const TOLERANCE: f64 = 1e-9;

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

fn table(s: &Session, id: ObjectId) -> Table {
    match &s.project().object(id).unwrap().body {
        Body::Table(t) => (**t).clone(),
        other => panic!("not a table: {other:?}"),
    }
}

fn numbers(t: &Table, name: &str) -> Vec<Option<f64>> {
    match &t.column(name).unwrap_or_else(|| panic!("no column {name}")).values {
        ColumnValues::Number(v) => v.clone(),
        ColumnValues::Text(_) => panic!("{name} is words"),
    }
}

fn words(t: &Table, name: &str) -> Vec<Option<String>> {
    match &t.column(name).unwrap_or_else(|| panic!("no column {name}")).values {
        ColumnValues::Text(v) => v.clone(),
        ColumnValues::Number(_) => panic!("{name} is numbers"),
    }
}

fn total(t: &Table, name: &str) -> f64 {
    numbers(t, name).iter().flatten().sum()
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= TOLERANCE * b.abs().max(1.0), "{what}: {a} against {b}");
}

/// How many rows say they came from `label`.
fn from(t: &Table, label: &str) -> usize {
    words(t, "input").iter().filter(|w| w.as_deref() == Some(label)).count()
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

/// Strip 3's eight solids on the design layer `blocks`.
fn blocks(s: &mut Session) -> Vec<ObjectId> {
    let mut ids = Vec::new();
    for (b, x) in [("B1", 0.0), ("B2", 100.0)] {
        let tag = |mut a: serde_json::Value| {
            a["strip"] = json!(3.0);
            a["block"] = json!(b);
            a
        };
        ids.push(box_solid(s, &format!("3_{b}_OB"), x, (20.0, 30.0), tag(json!({ "horizon": "OB", "material": "waste" }))));
        ids.push(box_solid(s, &format!("3_{b}_U"), x, (16.0, 20.0), tag(json!({ "horizon": "U", "material": "coal", "rd": 1.4 }))));
        ids.push(box_solid(s, &format!("3_{b}_U-L"), x, (15.0, 16.0), tag(json!({ "horizon": "U-L", "material": "waste" }))));
        ids.push(box_solid(s, &format!("3_{b}_L"), x, (12.0, 15.0), tag(json!({ "horizon": "L", "material": "coal", "rd": 1.5 }))));
    }
    ids
}

/// An empty table with strip 3's solids added: the session and the table.
fn solids_table() -> (Session, ObjectId) {
    let mut s = session();
    blocks(&mut s);
    let id = created(&s.run("table.new", json!({ "name": "Strip 3" })).unwrap())[0];
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "solids", "layers": ["blocks"] } })).unwrap();
    (s, id)
}

/// A fresh file under the temp directory, removed when dropped.
struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new(name: &str, text: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zd-table-inputs-{}-{}", std::process::id(), zd_core::RunId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        TempFile(path)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().to_string()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

#[test]
fn solids_added_to_an_empty_table_are_a_row_each() {
    let (s, id) = solids_table();
    let t = table(&s, id);
    assert_eq!(t.rows(), 8, "a row a solid");
    near(total(&t, "volume"), 180_000.0, "every solid's volume");
    let coal: f64 = numbers(&t, "volume").iter().zip(words(&t, "material")).filter(|(_, m)| m.as_deref() == Some("coal")).filter_map(|(v, _)| *v).sum();
    near(coal, 70_000.0, "the coal's");
    assert!(t.columns.iter().all(|c| c.kind == ColumnKind::Source), "all from its input");
    assert_eq!(from(&t, "solids"), 8);
    assert!(matches!(&numbers(&t, "rd")[..], [None, Some(_), None, Some(_), ..]), "an attribute only some solids have is empty in the others");
    // Copied onto a layer of its own: the design's solids as they were.
    let own = t.own_layer().unwrap();
    assert_eq!(s.project().objects().filter(|o| o.layer == own).count(), 8);
    assert_eq!(s.project().objects().filter(|o| s.project().layer(o.layer).unwrap().name == "blocks").count(), 8);
    assert_eq!(t.setup(), None, "no dataflow");
    assert!(t.level_names().is_empty(), "no levels guessed from its words fields: Levels… sets them");
}

#[test]
fn a_csv_a_table_s_fields_were_laid_out_for_fills_them_and_brings_the_rest() {
    let mut s = session();
    let id = created(&s.run("table.new", json!({})).unwrap())[0];
    s.run("table.add_field", json!({ "table": id, "name": "block", "words": true, "kind": "source" })).unwrap();
    s.run("table.add_field", json!({ "table": id, "name": "coal", "unit": "t", "rule": { "by": "sum" } })).unwrap();
    let record = s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": "block,coal (t),ash (%)\nB1,1200,10.5\nB2,800,\n", "name": "export" } })).unwrap();
    assert!(record.messages[0].contains("2 rows from export") && record.messages[0].contains("a field it brought added at the end: Imported\\ash"), "{:?}", record.messages);
    let t = table(&s, id);
    let names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["input", "block", "coal", "Imported\\ash"], "the schema's order kept, the new field at the end, under Imported (0124)");
    near(total(&t, "coal"), 2_000.0, "the CSV's coal");
    assert!(t.column("coal").unwrap().rule.is_some(), "the field keeps its rule");
    assert_eq!(words(&t, "block"), [Some("B1".into()), Some("B2".into())]);
    // Words into a field of numbers are refused; a second CSV of the same name is named apart.
    let e = s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": "coal\nlots\n" } })).unwrap_err().to_string();
    assert!(e.contains("the field coal holds numbers, and the input's coal is words"), "{e}");
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": "block,coal (t)\nB3,500\n", "name": "export" } })).unwrap();
    let t = table(&s, id);
    assert_eq!((from(&t, "export"), from(&t, "export 2")), (2, 1));
    near(total(&t, "coal"), 2_500.0, "both CSVs' coal");
}

#[test]
fn rows_typed_in_are_added_after_and_kept_when_the_solids_are_read_again() {
    let (mut s, id) = solids_table();
    // A value typed against a solid's row, by an entered field, and a row typed in whole.
    s.run("table.add_field", json!({ "table": id, "name": "comment", "words": true, "kind": "entered" })).unwrap();
    let names = words(&table(&s, id), "name");
    let at = names.iter().position(|n| n.as_deref() == Some("3_B1_U")).unwrap();
    s.run("table.enter", json!({ "table": id, "column": "comment", "words": true, "cells": [{ "row": at, "value": "check the roof" }] })).unwrap();
    s.run("table.add_rows", json!({ "table": id, "rows": [{ "name": "stockpile", "volume": 5000.0, "material": "coal" }] })).unwrap();
    let t = table(&s, id);
    assert_eq!(t.rows(), 9);
    assert_eq!(from(&t, "by hand"), 1);
    assert!(matches!(t.inputs.last(), Some(TableIn::ByHand)));
    near(total(&t, "volume"), 185_000.0, "the solids and the stockpile");
    // Run with no steps reads the solids again: every row and value typed in stays.
    s.run_table(id, &[]).unwrap();
    let t = table(&s, id);
    assert_eq!(t.rows(), 9);
    let at = words(&t, "name").iter().position(|n| n.as_deref() == Some("3_B1_U")).unwrap();
    assert_eq!(words(&t, "comment")[at].as_deref(), Some("check the roof"), "kept by the solid's name");
    near(total(&t, "volume"), 185_000.0, "the same");
    // Typed words into a field of numbers are refused.
    let e = s.run("table.add_rows", json!({ "table": id, "rows": [{ "volume": "big" }] })).unwrap_err().to_string();
    assert!(e.contains("the field volume holds numbers"), "{e}");
}

#[test]
fn a_solid_edited_on_the_table_s_layer_is_read_on_run_and_the_design_never_is() {
    let (mut s, id) = solids_table();
    let own = table(&s, id).own_layer().unwrap();
    let mine = s.project().objects().find(|o| o.layer == own && o.name == "3_B2_L").unwrap().id;
    let design = s.project().objects().find(|o| o.layer != own && o.name == "3_B2_L").unwrap().id;
    s.run("test.tag", json!({ "object": mine, "attributes": { "rd": 1.55 } })).unwrap();
    s.run("test.tag", json!({ "object": design, "attributes": { "rd": 9.0 } })).unwrap();
    s.run_table(id, &[]).unwrap();
    let t = table(&s, id);
    let at = words(&t, "name").iter().position(|n| n.as_deref() == Some("3_B2_L")).unwrap();
    assert_eq!(numbers(&t, "rd")[at], Some(1.55));
    assert!(!numbers(&t, "rd").contains(&Some(9.0)), "the design is read only by Take in again");
}

#[test]
fn refresh_reads_a_csv_again_and_keeps_the_other_inputs_rows() {
    let (mut s, id) = solids_table();
    let file = TempFile::new("survey.csv", "name,volume (m3)\nstockpile A,4000\nstockpile B,1000\n");
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "path": file.path() } })).unwrap();
    let t = table(&s, id);
    assert_eq!((from(&t, "solids"), from(&t, "survey")), (8, 2));
    near(total(&t, "volume"), 185_000.0, "solids and survey");
    // The file changes; Run doesn't read it, Refresh does.
    std::fs::write(&file.0, "name,volume (m3)\nstockpile A,3000\n").unwrap();
    s.run_table(id, &[]).unwrap();
    near(total(&table(&s, id), "volume"), 185_000.0, "Run never reads an input again");
    let at = table(&s, id).inputs.iter().position(|i| matches!(i, TableIn::Csv(_))).unwrap();
    s.run("table.refresh_input", json!({ "table": id, "at": at })).unwrap();
    let t = table(&s, id);
    assert_eq!((from(&t, "solids"), from(&t, "survey")), (8, 1));
    near(total(&t, "volume"), 183_000.0, "the survey's new figure");
    // Solids are refreshed by Take in again; rows typed in have nothing to read.
    let e = s.run("table.refresh_input", json!({ "table": id, "at": 0 })).unwrap_err().to_string();
    assert!(e.contains("Take in again"), "{e}");
    // Taken off, its rows go with it; the solids taken in stay on the table's layer.
    let record = s.run("table.remove_input", json!({ "table": id, "at": at })).unwrap();
    assert!(record.messages[0].contains("a CSV taken off, and its 1 row"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.rows(), 8);
    let record = s.run("table.remove_input", json!({ "table": id, "at": 0 })).unwrap();
    assert!(record.messages[0].contains("its solids stay on Strip 3 solids"), "{:?}", record.messages);
    assert_eq!(table(&s, id).rows(), 0);
}

#[test]
fn a_table_imported_from_a_csv_refreshes_whole() {
    let mut s = session();
    let file = TempFile::new("blocks.csv", "block,vol (m3)\nB1,100\nB2,250\n");
    let id = created(&s.run("table.import", json!({ "path": file.path() })).unwrap())[0];
    std::fs::write(&file.0, "block,vol (m3)\nB1,120\nB2,250\nB3,30\n").unwrap();
    s.run("table.refresh_input", json!({ "table": id, "at": 0 })).unwrap();
    let t = table(&s, id);
    assert_eq!(t.rows(), 3);
    assert!(t.column("input").is_none(), "one input, no column saying so");
    near(total(&t, "vol"), 400.0, "the file as it is now");
}

#[test]
fn what_a_reserves_table_can_t_take_is_refused_in_plain_words() {
    let mut s = session();
    blocks(&mut s);
    let table_id = created(&s.run("parameters.save", json!({ "name": "assumptions", "csv": "when material,rd (t/m3)\nwaste,2.3\n" })).unwrap())[0];
    let content = json!({
        "fields": [{ "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" }, { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" }],
        "steps": [{ "step": "initialise" }, { "step": "in_situ" }],
        "parameters": [table_id],
    });
    let mut d: zd_core::Dataflow = serde_json::from_value(content).unwrap();
    zd_commands::builtin::with_starter_formulas(&mut d);
    let flow = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": serde_json::to_value(d).unwrap() })).unwrap())[0];
    let record = s.run("table.take_in", json!({ "name": "Base", "layers": ["blocks"], "dataflow": flow, "stack": ["OB", "U", "U-L", "L", "below L"] })).unwrap();
    let id = created(&record).into_iter().find(|id| matches!(s.project().object(*id).unwrap().body, Body::Table(_))).unwrap();
    for (params, said) in [
        (json!({ "table": id, "input": { "kind": "csv", "csv": "a\n1\n" } }), "made by its reserves dataflow from its solids"),
        (json!({ "table": id, "input": { "kind": "solids", "layers": ["blocks"] } }), "has its solids already: Take in again"),
    ] {
        let e = s.run("table.add_input", params).unwrap_err().to_string();
        assert!(e.contains(said), "{e}");
    }
    let e = s.run("table.add_rows", json!({ "table": id, "rows": [{ "a": 1 }] })).unwrap_err().to_string();
    assert!(e.contains("made by its reserves dataflow"), "{e}");
    let e = s.run("table.remove_input", json!({ "table": id, "at": 0 })).unwrap_err().to_string();
    assert!(e.contains("take the reserves dataflow out first"), "{e}");
    // Solids added to a table that has a reserves dataflow are read by it on Run, not made rows.
    let other = created(&s.run("table.new", json!({})).unwrap())[0];
    s.run("table.add_step", json!({ "table": other, "step": { "kind": "reserves", "dataflow": flow, "stack": ["OB", "U", "U-L", "L", "below L"] } })).unwrap();
    s.run("table.add_input", json!({ "table": other, "input": { "kind": "solids", "layers": ["blocks"], "solids_layer": "other solids" } })).unwrap();
    assert_eq!(table(&s, other).rows(), 0);
    s.run_table(other, &[]).unwrap();
    near(total(&table(&s, other), "Insitu\\Coal\\volume"), 70_000.0, "its run reads them");
}

#[test]
fn the_build_tab_reads_each_input_with_its_rows_and_each_step_in_words() {
    let (mut s, id) = solids_table();
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": "name,volume (m3)\nstockpile,100\n", "name": "survey" } })).unwrap();
    s.run("table.add_rows", json!({ "table": id, "rows": [{ "name": "pad", "volume": 5.0 }] })).unwrap();
    let view = zd_commands::builtin::table_build_view(s.project(), s.log(), id).unwrap();
    let inputs: Vec<(&str, &str, usize, &str)> = view.inputs.iter().map(|i| (i.kind.as_str(), i.label.as_str(), i.rows, i.refresh.as_str())).collect();
    assert_eq!(inputs, [("solids", "solids", 8, "solids"), ("a CSV", "survey", 1, ""), ("rows by hand", "by hand", 1, "")]);
    assert_eq!(view.inputs[0].detail, "8 solids on Strip 3 solids, taken in from blocks");
    assert_eq!(view.inputs[1].detail, "pasted in");
    assert_eq!(view.rows, 10);
    assert!(view.steps.is_empty());
}

/// One rule vocabulary (decision 0129): a total by block is a rule on the column, never read from its name. So a
/// column made from a solid's measured attribute, or typed in, starts with the by-block rule of its name, and the
/// table totals as it did when names were matched: two solids of one block 10 m and 4 m thick stack to 14 m.
#[test]
fn a_blocks_own_measure_from_a_solid_or_typed_in_starts_with_its_by_block_rule() {
    let mut s = session();
    box_solid(&mut s, "U", 0.0, (20.0, 30.0), json!({ "block": "B1", "thickness": 10.0, "length": 100.0, "dip": 4.0, "rd": 1.4 }));
    box_solid(&mut s, "L", 0.0, (16.0, 20.0), json!({ "block": "B1", "thickness": 4.0, "length": 100.0, "dip": 4.0, "rd": 1.5 }));
    let id = created(&s.run("table.new", json!({ "name": "Measures" })).unwrap())[0];
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "solids", "layers": ["blocks"] } })).unwrap();
    let t = table(&s, id);
    let rule = |t: &Table, name: &str| t.column(name).unwrap_or_else(|| panic!("no {name}")).rule.clone();
    assert_eq!(rule(&t, "thickness"), Some(FieldRule::stacked()));
    assert_eq!(rule(&t, "length"), Some(FieldRule::block_own()));
    assert_eq!(rule(&t, "dip"), Some(FieldRule::block_by_area()));
    assert_eq!(rule(&t, "rd"), None, "any other attribute has no rule yet");
    let by_rule = |name: &str| {
        let c = t.column(name).unwrap();
        let ColumnValues::Number(v) = &c.values else { panic!("{name} holds words") };
        zd_core::table_model::total(&t, name, c.rule.as_ref().unwrap(), v, &[0, 1])
    };
    assert_eq!((by_rule("thickness"), by_rule("length"), by_rule("dip")), (Some(14.0), Some(100.0), Some(4.0)));
    // A field typed in under a measure's name starts the same way.
    s.run("table.enter", json!({ "table": id, "column": "Waste\\width", "unit": "m", "cells": [{ "row": 0, "value": 50.0 }] })).unwrap();
    let t = table(&s, id);
    assert_eq!(rule(&t, "Waste\\width"), Some(FieldRule::block_by_area()));
}
