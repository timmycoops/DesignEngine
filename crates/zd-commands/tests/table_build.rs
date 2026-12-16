//! Building a table (decision 0117, the Build Plan's "Build a table plan", workstream 1a): an empty table, its fields laid
//! out before any data, its inputs and steps as two lists, and Run running the steps in order as one undo.
//!
//! The reserves case is strip 3's blocks B1 and B2, 100 m by 50 m each, at mine coordinates, as `table_take_in.rs` has
//! them: 70,000 m³ of coal and 110,000 m³ of waste in situ. Interrogate's case is a 10 m by 10 m block in one seam, flat,
//! 2 m thick, RD 1.5 and ash 20 %: its 2.5D column is 200 m³.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{AttrValue, Attributes, Body, Change, ChangeKind, ColumnKind, ColumnValues, ObjectId, Project, RunId, RunStep, Solid, Table, TableIn, TriMesh};
use zd_io::ProjectStore;

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;

/// Volumes of boxes add exactly, and a flat seam's grids are exact; this, relative, covers the sums' rounding.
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

fn total(t: &Table, name: &str) -> f64 {
    match &t.column(name).unwrap_or_else(|| panic!("no column {name}")).values {
        ColumnValues::Number(v) => v.iter().flatten().sum(),
        ColumnValues::Text(_) => panic!("{name} is words"),
    }
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= TOLERANCE * b.abs().max(1.0), "{what}: {a} against {b}");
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

const STACK: [&str; 5] = ["OB", "U", "U-L", "L", "below L"];

/// Strip 3's blocks B1 at x 0 and B2 at x 100, on the design layer `blocks`.
fn blocks(s: &mut Session) {
    for (b, x) in [("B1", 0.0), ("B2", 100.0)] {
        let tag = |mut a: serde_json::Value| {
            a["strip"] = json!(3.0);
            a["block"] = json!(b);
            a
        };
        box_solid(s, &format!("3_{b}_OB"), x, (20.0, 30.0), tag(json!({ "horizon": "OB", "material": "waste", "seam": "U" })));
        box_solid(s, &format!("3_{b}_U"), x, (16.0, 20.0), tag(json!({ "horizon": "U", "material": "coal", "seam": "U", "rd": 1.4, "ash": 10.0 })));
        box_solid(s, &format!("3_{b}_U-L"), x, (15.0, 16.0), tag(json!({ "horizon": "U-L", "material": "waste", "seam": "L" })));
        box_solid(s, &format!("3_{b}_L"), x, (12.0, 15.0), tag(json!({ "horizon": "L", "material": "coal", "seam": "L", "rd": 1.5, "ash": 20.0 })));
    }
}

fn dataflow(s: &mut Session) -> ObjectId {
    let table = created(&s.run("parameters.save", json!({ "name": "assumptions", "csv": "when material,rd (t/m3)\nwaste,2.3\n" })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "in_situ" }],
        "parameters": [table],
    });
    let mut d: zd_core::Dataflow = serde_json::from_value(content).unwrap();
    zd_commands::builtin::with_starter_formulas(&mut d);
    created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": serde_json::to_value(d).unwrap() })).unwrap())[0]
}

/// The reserves case, its blocks taken into a table with its dataflow: the session, the table and the dataflow.
fn reserves_case() -> (Session, ObjectId, ObjectId) {
    let mut s = session();
    blocks(&mut s);
    let flow = dataflow(&mut s);
    let record = s.run("table.take_in", json!({ "name": "Base", "layers": ["blocks"], "dataflow": flow, "stack": STACK })).unwrap();
    let id = created(&record).into_iter().find(|id| matches!(s.project().object(*id).unwrap().body, Body::Table(_))).unwrap();
    (s, id, flow)
}

#[test]
fn a_new_table_is_empty_and_named_so_names_never_clash() {
    let mut s = session();
    let first = created(&s.run("table.new", json!({})).unwrap())[0];
    let second = created(&s.run("table.new", json!({})).unwrap())[0];
    assert_eq!(s.project().object(first).unwrap().name, "New table 1");
    assert_eq!(s.project().object(second).unwrap().name, "New table 2");
    let t = table(&s, first);
    assert_eq!((t.columns.len(), t.rows(), t.inputs.len(), t.steps.len()), (0, 0, 0, 0));
    assert_eq!(t.setup(), None, "an empty table has no dataflow");
    // A name given is taken as it is, unless something has it already.
    let e = s.run("table.new", json!({ "name": "new TABLE 1" })).unwrap_err().to_string();
    assert!(e.contains("already something called new TABLE 1"), "{e}");
    let named = created(&s.run("table.new", json!({ "name": "Haul by strip" })).unwrap())[0];
    assert_eq!(s.project().object(named).unwrap().name, "Haul by strip");
    // Run on a table with no steps runs nothing.
    assert!(s.run_table(first, &[]).unwrap().is_empty());
}

#[test]
fn fields_are_laid_out_before_any_data_and_keep_their_rules() {
    let mut s = session();
    let id = created(&s.run("table.new", json!({})).unwrap())[0];
    s.run("table.add_field", json!({ "table": id, "name": "strip", "words": true, "kind": "source" })).unwrap();
    s.run("table.add_field", json!({ "table": id, "name": "coal", "unit": "t", "rule": { "by": "sum" }, "basis": "in_situ" })).unwrap();
    s.run("table.add_field", json!({ "table": id, "name": "comment", "words": true, "kind": "entered" })).unwrap();
    let t = table(&s, id);
    let names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["strip", "coal", "comment"]);
    assert_eq!(t.rows(), 0);
    let coal = t.column("coal").unwrap();
    assert_eq!((coal.unit.as_str(), coal.kind, coal.basis), ("t", ColumnKind::Written, Some(zd_core::Basis::InSitu)));
    assert!(coal.rule.is_some());
    assert_eq!(t.column("strip").unwrap().kind, ColumnKind::Source);
    assert!(matches!(t.column("comment").unwrap().values, ColumnValues::Text(_)));
    // Refused: a name twice, no name, words that add up, a calculated field (that's a formula's).
    for (params, said) in [
        (json!({ "table": id, "name": "coal" }), "already has a field coal"),
        (json!({ "table": id, "name": " " }), "give the field a name"),
        (json!({ "table": id, "name": "seam", "words": true, "rule": { "by": "sum" } }), "words have no basis"),
        (json!({ "table": id, "name": "ratio", "kind": "calculated" }), "put it on with a formula"),
    ] {
        let e = s.run("table.add_field", params).unwrap_err().to_string();
        assert!(e.contains(said), "{e}");
    }
    // On a table with rows, a field added is empty in each.
    let csv = created(&s.run("table.import", json!({ "name": "Blocks", "csv": "block,vol (m3)\nB1,100\nB2,250\n" })).unwrap())[0];
    s.run("table.add_field", json!({ "table": csv, "name": "ash", "unit": "%" })).unwrap();
    let t = table(&s, csv);
    assert_eq!(t.rows(), 2);
    assert!(matches!(&t.column("ash").unwrap().values, ColumnValues::Number(v) if v == &[None, None]));
}

#[test]
fn a_csv_read_in_is_the_table_s_input_and_its_rows_exactly() {
    let mut s = session();
    let id = created(&s.run("table.import", json!({ "name": "Blocks", "csv": "block,vol (m3)\nB1,100\nB2,250\n" })).unwrap())[0];
    let t = table(&s, id);
    assert!(matches!(&t.inputs[..], [TableIn::Csv(c)] if c.columns == ["block", "vol"] && c.read_unix_ms > 0), "{:?}", t.inputs);
    assert!(t.steps.is_empty());
    assert_eq!(t.rows(), 2);
    near(total(&t, "vol"), 350.0, "the CSV's volume");
    // No steps: Run changes nothing, and the rows are the CSV's.
    assert!(s.run_table(id, &[]).unwrap().is_empty());
    assert_eq!(table(&s, id), t);
}

#[test]
fn take_in_makes_a_solids_input_and_a_reserves_step() {
    let (s, id, flow) = reserves_case();
    let t = table(&s, id);
    assert!(matches!(&t.inputs[..], [TableIn::Solids(input)] if input.own_layer.is_some() && input.taken_from.is_some()));
    assert!(matches!(&t.steps[..], [RunStep::Reserves(r)] if r.dataflow == flow));
    assert_eq!(t.setup().unwrap().dataflow, flow, "read as one setup, as the views read it");
}

#[test]
fn run_runs_the_steps_as_run_again_did_number_for_number() {
    // Today's Run again: the setup's run, from the log.
    let (mut before, a, _) = reserves_case();
    let p = zd_commands::builtin::rerun_params(before.project(), before.log(), a, &[]).unwrap();
    before.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    // Run: the steps.
    let (mut after, b, _) = reserves_case();
    let ran = after.run_table(b, &[]).unwrap();
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0].command, "reserves.run", "the reserves step is the reserves run, logged as it always was");
    let (x, y) = (table(&before, a), table(&after, b));
    assert_eq!(x.rows(), y.rows());
    assert_eq!(x.columns.len(), y.columns.len());
    for c in &x.columns {
        assert_eq!(Some(&c.values), y.column(&c.name).map(|d| &d.values), "{} the same", c.name);
    }
    near(total(&y, "Insitu\\Coal\\volume"), 70_000.0, "coal in situ");
    near(total(&y, "Insitu\\Waste\\volume"), 110_000.0, "waste in situ");
}

#[test]
fn steps_are_kept_in_an_order_that_works() {
    let (mut s, id, flow) = reserves_case();
    let script = created(&s.run("script.save", json!({ "name": "coal share", "source": "def run(t):\n    return t\n" })).unwrap())[0];
    s.run("table.add_step", json!({ "table": id, "step": { "kind": "script", "script": script } })).unwrap();
    let kinds = |s: &Session| table(s, id).steps.iter().map(RunStep::kind_words).collect::<Vec<_>>();
    assert_eq!(kinds(&s), ["the reserves dataflow", "a script"]);
    // A second reserves dataflow, a row dataflow before the reserves one, and objects of the wrong kind are refused.
    let refused = [
        (json!({ "table": id, "step": { "kind": "reserves", "dataflow": flow, "stack": STACK } }), "one reserves dataflow at most"),
        (json!({ "table": id, "step": { "kind": "script", "script": flow } }), "isn't a script"),
        (json!({ "table": id, "step": { "kind": "rows", "dataflow": flow } }), "isn't a row dataflow"),
        (json!({ "table": id, "step": { "kind": "interrogate", "model": flow } }), "isn't one"),
        (json!({ "table": id, "step": { "kind": "script", "script": script }, "at": 5 }), "a step goes at 2 at most"),
    ];
    for (params, said) in refused {
        let e = s.run("table.add_step", params).unwrap_err().to_string();
        assert!(e.contains(said), "{e}");
    }
    s.run("table.move_step", json!({ "table": id, "from": 1, "to": 0 })).unwrap();
    assert_eq!(kinds(&s), ["a script", "the reserves dataflow"]);
    s.run("table.remove_step", json!({ "table": id, "at": 0 })).unwrap();
    assert_eq!(kinds(&s), ["the reserves dataflow"]);
    let e = s.run("table.remove_step", json!({ "table": id, "at": 3 })).unwrap_err().to_string();
    assert!(e.contains("has no step 4"), "{e}");
    s.run("table.set_step", json!({ "table": id, "at": 0, "step": { "kind": "reserves", "dataflow": flow, "stack": ["OB", "U", "U-L", "L"] } })).unwrap();
    assert_eq!(table(&s, id).setup().unwrap().stack.len(), 4);
}

#[test]
fn a_script_after_the_reserves_dataflow_runs_on_its_rows_and_the_whole_run_is_one_undo() {
    let (mut s, id, _) = reserves_case();
    let share = "def run(t):\n    v = t[\"Insitu\\\\Coal\\\\volume\"]\n    whole = t.total(\"Insitu\\\\Coal\\\\volume\")\n    return t.with_column(\"coal_share\", [x / whole if x != None else None for x in v], adds=\"sum\")\n";
    let script = created(&s.run("script.save", json!({ "name": "coal share", "source": share })).unwrap())[0];
    s.run("table.add_step", json!({ "table": id, "step": { "kind": "script", "script": script } })).unwrap();
    let empty = table(&s, id);
    let ran = s.run_table(id, &[]).unwrap();
    let commands: Vec<&str> = ran.iter().map(|r| r.command.as_str()).collect();
    assert_eq!(commands, ["reserves.run", "table.script"]);
    let t = table(&s, id);
    near(total(&t, "coal_share"), 1.0, "every row's share of the coal");
    assert_eq!(t.steps, empty.steps, "the run keeps its steps");
    // One undo takes both runs off.
    s.undo().unwrap();
    assert_eq!(table(&s, id), empty);
    // Run again: the same numbers, the script's column written again.
    s.run_table(id, &[]).unwrap();
    s.run_table(id, &[]).unwrap();
    near(total(&table(&s, id), "coal_share"), 1.0, "run twice, the same");
}

#[test]
fn a_step_refused_takes_back_the_steps_before_it() {
    let (mut s, id, _) = reserves_case();
    // A script that gives back other rows than it was given is refused after the reserves run has gone in.
    let sorted = "def run(t):\n    return t.sort(\"Insitu\\\\Coal\\\\volume\", descending=True).with_column(\"x\", [1] * len(t))\n";
    let script = created(&s.run("script.save", json!({ "name": "sorted", "source": sorted })).unwrap())[0];
    s.run("table.add_step", json!({ "table": id, "step": { "kind": "script", "script": script } })).unwrap();
    let empty = table(&s, id);
    let e = s.run_table(id, &[]).unwrap_err().to_string();
    assert!(e.contains("Base step 2 (a script) was refused, so nothing it ran is kept"), "{e}");
    assert_eq!(table(&s, id), empty, "the reserves run taken back off");
}

#[test]
fn a_tables_lists_seen_as_one_setup_and_put_back_are_the_same_lists() {
    let (mut s, id, _) = reserves_case();
    s.run_table(id, &[]).unwrap();
    let ran = table(&s, id);
    // What a reserves run and `table.save_setup` see, the lists as one setup: put on an empty table, the same lists.
    // (A setup in an older file is rewritten into the lists as the file opens, decision 0129: zd-io tests that.)
    let mut again = Table::default();
    again.set_setup(ran.setup().unwrap());
    assert_eq!((again.inputs, again.steps), (ran.inputs.clone(), ran.steps.clone()));
}

// Interrogate as a step: a seam model of one seam, flat and 2 m thick, on a 25 m grid.

/// A fresh, empty folder under the temp directory; removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zd-table-build-{tag}-{}-{}", std::process::id(), RunId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const GE: f64 = 500_000.0;
const GN: f64 = 7_000_000.0;
const STEP: f64 = 25.0;

/// A flat grid in Vulcan's plain layout, 13 by 9 nodes on the 25 m lattice.
fn flat(z: f32) -> Vec<u8> {
    let (cols, rows) = (13usize, 9usize);
    let mut out = b"SYNTHETIC SEAM GRID             ".to_vec();
    for v in [GE, GE + (cols - 1) as f64 * STEP, GN, GN + (rows - 1) as f64 * STEP] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [(cols * rows) as i32, 0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [STEP as f32, STEP as f32] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [cols as i32, rows as i32] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for _ in 0..cols * rows {
        out.extend_from_slice(&z.to_be_bytes());
        out.extend_from_slice(&1i32.to_be_bytes());
    }
    out
}

/// Seam `cl`: roof RL 92, floor RL 90, RD 1.5, ash 20 %.
fn write_model(dir: &Path) {
    for (name, bytes) in [("grncl.srg", flat(92.0)), ("grncl.sfg", flat(90.0)), ("grncl.rdg", flat(1.5)), ("grncl.asg", flat(20.0))] {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    std::fs::write(dir.join("stack.csv"), "horizon,parent,material,working,roof,floor,rd,as\ncl,,coal,yes,grncl.srg,grncl.sfg,grncl.rdg,grncl.asg\n").unwrap();
}

/// A 10 m square block of the whole seam, off the lattice's nodes.
fn block() -> TriMesh {
    let (x, y, w) = (GE + 60.0, GN + 40.0, 10.0);
    let vertices = (0..8).map(|i| [x + (i & 1) as f64 * w, y + (i >> 1 & 1) as f64 * w, if i >> 2 & 1 == 1 { 92.0 } else { 90.0 }]).collect();
    let triangles = vec![[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    TriMesh::new(vertices, triangles)
}

fn number(s: &Session, id: ObjectId, name: &str) -> Option<f64> {
    match s.project().object(id).unwrap().attributes.get(name) {
        Some(AttrValue::Number(n)) => Some(*n),
        _ => None,
    }
}

#[test]
fn interrogate_is_a_step_on_the_table_s_own_solids() {
    let t = TempDir::new("interrogate");
    write_model(&t.0);
    let mut project = Project::new();
    let attributes: Attributes = [("seam".to_string(), AttrValue::Text("cl".into()))].into_iter().collect();
    project.apply(RunId::new(), vec![Change::Create { name: "1_A_cl".into(), layer: "blocks".into(), attributes, body: Body::Solid(Solid::new(block()).unwrap()) }]).unwrap();
    let path = t.0.join("pit.zdproj");
    ProjectStore::create(&path).unwrap().save(&project, "[]").unwrap();
    let mut s = Session::open(&path).unwrap();
    let design = s.project().objects().next().unwrap().id;
    let model = s.run("seam.build_model", json!({ "definition": t.0.join("stack.csv").to_string_lossy(), "layer": "geology" })).unwrap().outputs[0].id;
    // Taken in with no dataflow, Interrogate its one step.
    let record = s.run("table.take_in", json!({ "name": "Coal", "layers": ["blocks"], "interrogate": { "model": model } })).unwrap();
    let id = created(&record).into_iter().find(|id| matches!(s.project().object(*id).unwrap().body, Body::Table(_))).unwrap();
    let own = created(&record).into_iter().find(|i| *i != id).unwrap();
    let tb = table(&s, id);
    assert!(matches!(&tb.steps[..], [RunStep::Interrogate(_)]));
    assert_eq!(tb.setup(), None, "no dataflow");
    assert!(!s.project().object(id).unwrap().attributes.contains_key("levels"), "no dataflow, no levels named");
    assert_eq!(tb.rows(), 1, "a row a solid, before it runs");
    let ran = s.run_table(id, &[]).unwrap();
    let commands: Vec<&str> = ran.iter().map(|r| r.command.as_str()).collect();
    assert_eq!(commands, ["solid.interrogate", "table.read_solids"], "its rows read again from its solids after Interrogate");
    near(number(&s, own, "column_volume").unwrap(), 200.0, "10 m by 10 m by 2 m");
    near(number(&s, own, "rd").unwrap(), 1.5, "the seam's RD");
    near(number(&s, own, "as").unwrap(), 20.0, "the seam's ash");
    assert_eq!(number(&s, design, "rd"), None, "the design's own solid is left as it was");
    // The table's row: the solid's own volume and what Interrogate wrote.
    let row = table(&s, id);
    let cell = |name: &str| match &row.column(name).unwrap().values {
        ColumnValues::Number(v) => v[0].unwrap(),
        _ => panic!("{name} is words"),
    };
    near(cell("volume"), 200.0, "its volume");
    near(cell("column_volume"), 200.0, "its column");
    near(cell("rd"), 1.5, "its RD");
    near(cell("as"), 20.0, "its ash");
    s.undo().unwrap();
    assert_eq!(number(&s, own, "rd"), None, "one undo");
    assert_eq!(table(&s, id), tb, "the table as it was");
    // A table with Interrogate and no solids is refused.
    let empty = created(&s.run("table.new", json!({})).unwrap())[0];
    s.run("table.add_step", json!({ "table": empty, "step": { "kind": "interrogate", "model": model } })).unwrap();
    let e = s.run_table(empty, &[]).unwrap_err().to_string();
    assert!(e.contains("no solids to interrogate"), "{e}");
}

#[test]
fn the_front_screen_lists_every_table_with_its_levels_rows_inputs_steps_and_last_run() {
    let (mut s, id, _) = reserves_case();
    let empty = created(&s.run("table.new", json!({})).unwrap())[0];
    let listed = |s: &Session| zd_commands::builtin::tables_list(s.project(), s.log());
    let before = listed(&s);
    let names: Vec<&str> = before.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Base", "New table 1"], "every table, in the project's order");
    assert_eq!((before[0].rows, before[0].last_run_unix_ms), (0, None), "taken in, not yet run");
    assert_eq!(before[0].inputs, ["solids"]);
    assert_eq!(before[0].steps, ["the reserves dataflow"]);
    assert!(before[1].inputs.is_empty() && before[1].steps.is_empty() && before[1].levels.is_empty());
    s.run_table(id, &[]).unwrap();
    let after = listed(&s);
    assert!(after[0].rows > 0);
    assert!(after[0].last_run_unix_ms.is_some(), "its run counted");
    assert!(!after[0].levels.is_empty(), "its levels, top down");
    assert_eq!(after[1].id, empty);
}

#[test]
fn run_says_what_it_will_run_before_anything_runs() {
    let (mut s, id, _) = reserves_case();
    let script = created(&s.run("script.save", json!({ "name": "same", "source": "def run(t):\n    return t\n" })).unwrap())[0];
    s.run("table.add_step", json!({ "table": id, "step": { "kind": "script", "script": script } })).unwrap();
    let planned = zd_commands::table_run_steps(s.project(), s.log(), id, &[]).unwrap();
    let commands: Vec<(&str, Option<usize>)> = planned.iter().map(|p| (p.command.as_str(), p.step)).collect();
    assert_eq!(commands, [("reserves.run", Some(0)), ("table.script", Some(1))]);
    assert_eq!(planned[1].what, "a script");
    // Only some blocks: the reserves dataflow alone.
    let only = zd_commands::table_run_steps(s.project(), s.log(), id, &["Pit".into()]).unwrap();
    assert_eq!(only.iter().map(|p| p.command.as_str()).collect::<Vec<_>>(), ["reserves.run"]);
    // Solids and no dataflow: Interrogate, then the rows read again from the solids; none to interrogate, refused first.
    let empty = created(&s.run("table.new", json!({})).unwrap())[0];
    assert!(zd_commands::table_run_steps(s.project(), s.log(), empty, &[]).unwrap().is_empty(), "nothing to run");
    s.run("table.add_input", json!({ "table": empty, "input": { "kind": "solids", "layers": ["blocks"], "solids_layer": "more solids" } })).unwrap();
    let rows = zd_commands::table_run_steps(s.project(), s.log(), empty, &[]).unwrap();
    assert_eq!(rows.iter().map(|p| p.command.as_str()).collect::<Vec<_>>(), ["table.read_solids"]);
    assert_eq!(rows[0].step, None, "Run's own, not a step of the list");
}

#[test]
fn the_reserves_template_on_a_new_table_gives_make_a_table_s_numbers() {
    // Make a table: the blocks taken in with the dataflow, then run.
    let (mut made, a, _) = reserves_case();
    made.run_table(a, &[]).unwrap();
    // The Reserves template (workstream 2c): a new table, the same blocks as its input, the reserves dataflow added as a
    // step and made its own, then Run.
    let mut s = session();
    blocks(&mut s);
    let flow = dataflow(&mut s);
    let id = created(&s.run("table.new", json!({ "name": "Base" })).unwrap())[0];
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "solids", "layers": ["blocks"] } })).unwrap();
    s.run("table.add_step", json!({ "table": id, "step": { "kind": "reserves", "dataflow": flow, "stack": STACK } })).unwrap();
    s.run("table.own_recipe", json!({ "table": id })).unwrap();
    let ran = s.run_table(id, &[]).unwrap();
    assert_eq!(ran.iter().map(|r| r.command.as_str()).collect::<Vec<_>>(), ["reserves.run"]);
    let (x, y) = (table(&made, a), table(&s, id));
    assert_eq!(x.rows(), y.rows(), "a row a block, seam and bench, as Make a table made: the solids' own rows gave way");
    // Every figure the same; its audit names its own copy of the dataflow, as Make a table's own recipe did.
    for c in x.columns.iter().filter(|c| !c.name.starts_with(r"Summary\Audit")) {
        assert_eq!(Some(&c.values), y.column(&c.name).map(|d| &d.values), "{} the same", c.name);
    }
    near(total(&y, r"Insitu\Coal\volume"), 70_000.0, "coal in situ");
    near(total(&y, r"Insitu\Waste\volume"), 110_000.0, "waste in situ");
    let view = zd_commands::builtin::table_build_view(s.project(), s.log(), id).unwrap();
    assert_eq!(view.inputs[0].rows, y.rows(), "Build says its solids gave the run's rows, not none");
}

#[test]
fn interrogate_reads_the_table_s_coal_solids_and_leaves_its_waste() {
    let t = TempDir::new("interrogate-coal");
    write_model(&t.0);
    let mut project = Project::new();
    for (name, material) in [("1_A_cl", "coal"), ("1_A_ob", "waste")] {
        let attributes: Attributes = [("seam".to_string(), AttrValue::Text("cl".into())), ("material".to_string(), AttrValue::Text(material.into()))].into_iter().collect();
        project.apply(RunId::new(), vec![Change::Create { name: name.into(), layer: "blocks".into(), attributes, body: Body::Solid(Solid::new(block()).unwrap()) }]).unwrap();
    }
    let path = t.0.join("pit.zdproj");
    ProjectStore::create(&path).unwrap().save(&project, "[]").unwrap();
    let mut s = Session::open(&path).unwrap();
    let model = s.run("seam.build_model", json!({ "definition": t.0.join("stack.csv").to_string_lossy(), "layer": "geology" })).unwrap().outputs[0].id;
    let id = created(&s.run("table.new", json!({ "name": "Coal" })).unwrap())[0];
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "solids", "layers": ["blocks"] } })).unwrap();
    s.run("table.add_step", json!({ "table": id, "step": { "kind": "interrogate", "model": model } })).unwrap();
    let plan = zd_commands::table_run_steps(s.project(), s.log(), id, &[]).unwrap();
    assert_eq!(plan[0].params["solids"].as_array().map(Vec::len), Some(1), "the coal block only");
    s.run_table(id, &[]).unwrap();
    let layer = s.project().layer_named("Coal solids").unwrap().id;
    let own = |name: &str| s.project().objects().find(|o| o.name == name && o.layer == layer).map(|o| o.id).unwrap();
    near(number(&s, own("1_A_cl"), "rd").unwrap(), 1.5, "the coal block, its seam's RD");
    assert_eq!(number(&s, own("1_A_ob"), "rd"), None, "the waste block is never written the seam's qualities");
    // Waste alone is refused before anything runs.
    let waste = created(&s.run("table.new", json!({ "name": "Waste" })).unwrap())[0];
    s.run("table.add_input", json!({ "table": waste, "input": { "kind": "solids", "layers": ["blocks"], "filter": { "material": "waste" } } })).unwrap();
    s.run("table.add_step", json!({ "table": waste, "step": { "kind": "interrogate", "model": model } })).unwrap();
    let e = s.run_table(waste, &[]).unwrap_err().to_string();
    assert!(e.contains("none of its 1 solids is coal"), "{e}");
}

#[test]
fn a_reserves_step_takes_the_table_s_levels_by_name_and_says_what_differs() {
    // Decision 0118, decision 5: levels named first, then a reserves dataflow whose levels are pit › strip › block ›
    // seam › bench. Strip, Block and Seam take its spelling; Zone is none of its, said; pit it writes, said.
    let mut s = session();
    blocks(&mut s);
    let flow = dataflow(&mut s);
    let id = created(&s.run("table.new", json!({ "name": "Base" })).unwrap())[0];
    s.run("table.levels", json!({ "table": id, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }, { "name": "Zone" }] })).unwrap();
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "solids", "layers": ["blocks"] } })).unwrap();
    let record = s.run("table.add_step", json!({ "table": id, "step": { "kind": "reserves", "dataflow": flow, "stack": STACK } })).unwrap();
    let said = &record.messages[0];
    assert!(said.contains("its dataflow's levels pit › strip › block › seam › bench"), "{said}");
    assert!(said.contains("the table's Strip as strip, Block as block, Seam as seam by its spelling"), "{said}");
    assert!(said.contains("Zone is none of its, so a run leaves it empty"), "{said}");
    assert!(said.contains("it writes pit, bench too"), "{said}");
    assert_eq!(table(&s, id).level_names(), ["strip", "block", "seam", "Zone"]);
    s.run_table(id, &[]).unwrap();
    let t = table(&s, id);
    assert_eq!(t.level_names(), ["strip", "block", "seam", "Zone"], "the run keeps the table's levels");
    let mut nodes = t.node_names();
    nodes.sort();
    assert_eq!(nodes, ["B1_L", "B1_U", "B2_L", "B2_U"], "strip 3's two blocks, coal and waste on each seam's leaf, strip 3 shared");
    near(total(&t, "Insitu\\Coal\\volume"), 70_000.0, "the coal");
    // Its schema as text (decision 0118 ws4), every field the run wrote with its folders, reads back as no change.
    let text = zd_commands::builtin::schema_text(&t);
    assert!(text.starts_with("levels: strip › block › seam › Zone\n") && text.contains("Insitu\\Coal\\volume: m3, adds, a step"), "{text}");
    let same = zd_commands::builtin::schema_from_text(&t, id, &text).unwrap();
    assert!(same.take_out.is_empty(), "{:?}", same.take_out);
    let (next, said) = zd_commands::builtin::apply_schema(&t, &same).unwrap();
    assert!(said.is_empty(), "{said:?}");
    // Every column as it was, by name; only their order put levels first, as an Apply does.
    assert_eq!(next.columns.len(), t.columns.len());
    assert!(t.columns.iter().all(|c| next.column(&c.name) == Some(c)));
    assert_eq!(zd_commands::builtin::schema_text(&next), text);
    assert!(t.column("Zone").is_some_and(|c| c.kind == zd_core::ColumnKind::Source), "a level the dataflow writes none of keeps its words column, empty");
}

#[test]
fn a_reserves_run_again_says_the_blocks_off_a_fixed_list_and_keeps_them() {
    // 0119 decision 4: the reserves checked against the table's own lists. Block fixed to B1 alone; B2's leaves are off.
    let (mut s, id, _) = reserves_case();
    s.run_table(id, &[]).unwrap();
    let t = table(&s, id);
    let rows = t.rows();
    let block = t.levels.iter().position(|l| l.name.eq_ignore_ascii_case("block")).expect("a block level");
    let mut levels = t.levels.clone();
    levels[block].positions = vec!["B1".into()];
    levels[block].fixed = true;
    s.run("table.levels", json!({ "table": id, "levels": levels })).unwrap();
    let ran = s.run_table(id, &[]).unwrap();
    let notes: Vec<&zd_commands::Note> = ran.iter().flat_map(|r| &r.notes).filter(|n| n.code == Some(zd_commands::Code::PositionsOffList)).collect();
    assert_eq!(notes.len(), 1, "{:?}", ran.iter().flat_map(|r| &r.notes).map(|n| &n.text).collect::<Vec<_>>());
    let t = table(&s, id);
    let name = &t.levels[block].name;
    let b2 = t.level_words()[block].iter().filter(|w| *w == "B2").count();
    assert!(b2 > 0 && notes[0].text.ends_with(&format!("{name}: B2 isn't on its list, {b2} rows")), "{}", notes[0].text);
    assert_eq!(t.rows(), rows, "the run goes on: every leaf kept");
    assert_eq!(t.levels[block].positions, ["B1"], "never added to a fixed list");
    assert!(!zd_commands::table_ready::table_ready(&t, 0).ready);
}

/// A view asked for a table that's been deleted names it and what deleted it, and a table whose parameter table has been
/// deleted lists that by the name it had last, before and after the project is opened again.
#[test]
fn views_name_a_deleted_table_and_what_deleted_it() {
    use zd_commands::builtin::{case_state, setup_view, table_build_view};
    let (mut s, id, flow) = reserves_case();
    // Its settings listed on the table itself: the dataflow's own, then one that's deleted.
    let own = s.project().object(id).unwrap().clone();
    let Body::Table(t) = &own.body else { unreachable!() };
    let mut setup = t.setup().unwrap();
    let Body::Dataflow(d) = &s.project().object(setup.dataflow).unwrap().body else { panic!("{flow}") };
    let mut tables = d.parameters.clone();
    let factors = created(&s.run("parameters.save", json!({ "name": "Wet factors", "csv": "when material,wet\nwaste,1.1\n" })).unwrap())[0];
    tables.push(factors);
    setup.tables = Some(tables);
    s.run("table.setup", json!({ "table": id, "setup": setup })).unwrap();
    s.run("object.delete", json!({ "object": factors })).unwrap();

    let named = |s: &Session| {
        let read = setup_view(s.project(), s.log(), id).unwrap().tables.pop().unwrap().table;
        assert_eq!((read.name.as_str(), read.missing), ("Wet factors (deleted since)", true));
        let state = case_state(s.project(), s.log(), id).unwrap();
        assert!(state.dataflows[0].tables.contains(&"Wet factors (deleted since)".to_string()), "{:?}", state.dataflows[0].tables);
        assert_eq!(s.names_since(&[factors, id, ObjectId::new()]), [Some("Wet factors (deleted since)".to_string()), None, None]);
    };
    named(&s);

    // The table itself.
    s.run("object.delete", json!({ "object": id })).unwrap();
    let says = "the table 'Base' isn't in the project any more: object.delete deleted it";
    assert_eq!(s.live(id).unwrap_err().to_string(), says);
    assert_eq!(s.name_the_gone(table_build_view(s.project(), s.log(), id).unwrap_err()).to_string(), says);
    assert_eq!(s.table_report(id, 600).unwrap_err().to_string(), says);
    s.undo().unwrap();
    assert_eq!(s.live(id).unwrap().name, "Base");

    let dir = std::env::temp_dir().join(format!("zd-views-gone-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("pit.zdp");
    s.save(&path).unwrap();
    named(&Session::open(&path).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
}
