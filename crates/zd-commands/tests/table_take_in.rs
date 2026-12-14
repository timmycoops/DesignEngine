//! `table.take_in` (the Build Plan's "Table model", point 4 and its first slice): a table takes its solids in from the
//! design, copied or moved onto its own layer, and reads only those. Cutting the design again changes nothing in it.
//!
//! The strip is two blocks at mine coordinates, 100 m by 50 m each, with known answers:
//!
//! | horizon | RL      | material | each block m³ |
//! |---------|---------|----------|---------------|
//! | OB      | 20 - 30 | waste    | 50,000        |
//! | U       | 16 - 20 | coal     | 20,000        |
//! | U-L     | 15 - 16 | waste    | 5,000         |
//! | L       | 12 - 15 | coal     | 15,000        |
//!
//! So the table holds 70,000 m³ of coal and 110,000 m³ of waste in situ.

use std::io::Read;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::builtin::{changed_since, rerun_params};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, ColumnValues, LayerId, ObjectId, Table};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;

/// Volumes of boxes add exactly; this, relative, covers the sums' rounding.
const TOLERANCE: f64 = 1e-9;

const COAL: f64 = 70_000.0;
const WASTE: f64 = 110_000.0;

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

/// Strip 3's blocks B1 at x 0 and B2 at x 100, on the design layer `blocks`; `case` tags each when given.
fn blocks(s: &mut Session, case: Option<&str>) -> Vec<ObjectId> {
    let mut ids = Vec::new();
    for (b, x) in [("B1", 0.0), ("B2", 100.0)] {
        let tag = |mut a: serde_json::Value| {
            a["strip"] = json!(3.0);
            a["block"] = json!(b);
            if let Some(c) = case {
                a["case"] = json!(c);
            }
            a
        };
        ids.push(box_solid(s, &format!("3_{b}_OB"), x, (20.0, 30.0), tag(json!({ "horizon": "OB", "material": "waste", "seam": "U" }))));
        ids.push(box_solid(s, &format!("3_{b}_U"), x, (16.0, 20.0), tag(json!({ "horizon": "U", "material": "coal", "seam": "U", "rd": 1.4, "ash": 10.0 }))));
        ids.push(box_solid(s, &format!("3_{b}_U-L"), x, (15.0, 16.0), tag(json!({ "horizon": "U-L", "material": "waste", "seam": "L" }))));
        ids.push(box_solid(s, &format!("3_{b}_L"), x, (12.0, 15.0), tag(json!({ "horizon": "L", "material": "coal", "seam": "L", "rd": 1.5, "ash": 20.0 }))));
    }
    ids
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

/// Takes the design's blocks into a new table, `how` copy or move; the table's id.
fn take_in(s: &mut Session, flow: ObjectId, name: &str, how: &str) -> ObjectId {
    let record = s.run("table.take_in", json!({ "name": name, "layers": ["blocks"], "how": how, "dataflow": flow, "stack": STACK })).unwrap();
    println!("{}", record.messages.join("\n"));
    let tables: Vec<ObjectId> = created(&record).into_iter().filter(|&id| matches!(s.project().object(id).unwrap().body, Body::Table(_))).collect();
    assert_eq!(tables.len(), 1, "one table made");
    tables[0]
}

/// Runs a table on its own solids, into it.
fn run(s: &mut Session, table: ObjectId) -> RunRecord {
    let p = rerun_params(s.project(), s.log(), table, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(p).unwrap()).unwrap()
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    (**t).clone()
}

fn total(t: &Table, path: &str) -> f64 {
    t.column(path).map_or(0.0, |c| match &c.values {
        ColumnValues::Number(v) => v.iter().flatten().sum(),
        _ => 0.0,
    })
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE * b.abs().max(1.0)
}

fn layer(s: &Session, name: &str) -> LayerId {
    s.project().layer_named(name).unwrap_or_else(|| panic!("the layer {name}")).id
}

fn solids_on(s: &Session, layer: LayerId) -> Vec<ObjectId> {
    s.project().objects().filter(|o| o.layer == layer && matches!(o.body, Body::Solid(_))).map(|o| o.id).collect()
}

fn mesh(s: &Session, id: ObjectId) -> Arc<zd_core::TriMesh> {
    let Body::Solid(solid) = &s.project().object(id).unwrap().body else { panic!("a solid") };
    solid.mesh_arc().clone()
}

fn assert_in_situ(t: &Table, coal: f64, waste: f64) {
    let (c, w) = (total(t, "Insitu\\Coal\\volume"), total(t, "Insitu\\Waste\\volume"));
    assert!(close(c, coal), "coal {c} m³, not {coal}");
    assert!(close(w, waste), "waste {w} m³, not {waste}");
}

#[test]
fn a_copied_table_reads_its_own_solids_and_the_design_cut_again_changes_nothing() {
    let mut s = session();
    let design = blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let id = take_in(&mut s, flow, "Strip 3", "copy");

    // Its own layer holds a copy of each block, named as the block, sharing the block's mesh; the design is as it was.
    let own = layer(&s, "Strip 3 solids");
    let copies = solids_on(&s, own);
    assert_eq!(copies.len(), design.len());
    for &d in &design {
        let o = s.project().object(d).unwrap();
        assert_eq!((o.revision, o.layer), (2, layer(&s, "blocks")), "the design block is left as it was");
        let copy = copies.iter().find(|&&c| s.project().object(c).unwrap().name == o.name).expect("a copy named as the block");
        assert!(Arc::ptr_eq(&mesh(&s, d), &mesh(&s, *copy)), "{}'s copy shares its mesh", o.name);
        assert_eq!(s.project().object(*copy).unwrap().attributes, o.attributes, "and its attributes");
    }
    let setup = table(&s, id).setup().expect("a setup");
    assert_eq!((setup.own_layer, setup.blocks.layers.clone()), (Some(own), vec![own]), "it reads its own layer alone");
    assert_eq!(table(&s, id).rows(), 0, "empty until it runs");

    let record = run(&mut s, id);
    println!("{}", record.messages.join("\n"));
    assert_in_situ(&table(&s, id), COAL, WASTE);
    assert!(record.inputs.iter().filter(|i| design.contains(&i.id)).count() == 0, "no design block read");
    assert!(changed_since(s.project(), s.log(), id).unwrap().is_empty());

    // The design cut again: a block moved 1 km east, one deleted, a new one on the design layer.
    s.run("object.transform", json!({ "objects": [design[0]], "transform": { "kind": "move", "by": [1000.0, 0.0, 0.0] } })).unwrap();
    s.run("object.delete", json!({ "object": design[1] })).unwrap();
    box_solid(&mut s, "3_B3_U", 200.0, (16.0, 20.0), json!({ "strip": 3.0, "block": "B3", "horizon": "U", "material": "coal", "seam": "U", "rd": 1.4, "ash": 10.0 }));
    assert!(changed_since(s.project(), s.log(), id).unwrap().is_empty(), "the table isn't out of date: the design isn't its own");
    run(&mut s, id);
    assert_in_situ(&table(&s, id), COAL, WASTE);
}

#[test]
fn the_table_s_own_solids_are_edited_and_copied_as_any_and_read_on_its_next_run() {
    let mut s = session();
    blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let id = take_in(&mut s, flow, "Strip 3", "copy");
    run(&mut s, id);
    let own = layer(&s, "Strip 3 solids");
    let named = |s: &Session, n: &str| s.project().objects().find(|o| o.layer == own && o.name == n).unwrap().id;

    // One of its solids edited: out of date for that block alone.
    let b1_u = named(&s, "3_B1_U");
    s.run("object.transform", json!({ "objects": [b1_u], "transform": { "kind": "move", "by": [1.0, 0.0, 0.0] } })).unwrap();
    let changed = changed_since(s.project(), s.log(), id).unwrap();
    assert_eq!((changed.blocks, changed.gone), (1, 0), "{changed:?}");

    // A copy of B1's L seam (15,000 m³ of coal) onto its own layer joins the table on the next run.
    s.run("object.copy", json!({ "objects": [named(&s, "3_B1_L")] })).unwrap();
    assert_eq!(solids_on(&s, own).len(), 9);
    run(&mut s, id);
    assert_in_situ(&table(&s, id), COAL + 15_000.0, WASTE);
}

#[test]
fn a_moved_table_takes_the_design_s_solids_and_undo_puts_them_back() {
    let mut s = session();
    let design = blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let blocks_layer = layer(&s, "blocks");
    let id = take_in(&mut s, flow, "Strip 3", "move");
    let own = layer(&s, "Strip 3 solids");
    assert!(solids_on(&s, blocks_layer).is_empty(), "the design layer empties");
    let mut moved = solids_on(&s, own);
    moved.sort();
    let mut was = design.clone();
    was.sort();
    assert_eq!(moved, was, "the same solids, a revision on");
    run(&mut s, id);
    assert_in_situ(&table(&s, id), COAL, WASTE);

    s.undo();
    s.undo();
    assert!(s.project().object(id).is_none(), "the table goes with its take-in");
    assert_eq!(solids_on(&s, blocks_layer).len(), design.len(), "the solids back on the design layer");
    assert!(s.project().layer_named("Strip 3 solids").is_none(), "and the table's layer gone");
}

#[test]
fn a_table_with_its_own_layer_refuses_the_design_s_solids() {
    let mut s = session();
    let design = blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let id = take_in(&mut s, flow, "Strip 3", "copy");

    // A run into it with a design block.
    let mut p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    p.blocks.push(design[0]);
    let e = s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap_err().to_string();
    assert!(e.contains("isn't one of Strip 3's own solids"), "{e}");

    // A setup pointed at the design layer, or with its own layer dropped.
    let mut setup = table(&s, id).setup().unwrap();
    setup.blocks.layers = vec![layer(&s, "blocks")];
    let e = s.run("table.setup", json!({ "table": id, "setup": setup })).unwrap_err().to_string();
    assert!(e.contains("reads only the solids on Strip 3 solids"), "{e}");
    let mut setup = table(&s, id).setup().unwrap();
    setup.own_layer = None;
    assert!(s.run("table.setup", json!({ "table": id, "setup": setup })).is_err());

    // A second take-in onto a layer that exists, and a move off another table's own layer.
    let e = s.run("table.take_in", json!({ "name": "Strip 3", "layers": ["blocks"], "dataflow": flow, "stack": STACK })).unwrap_err().to_string();
    assert!(e.contains("the layer Strip 3 solids is taken"), "{e}");
    let e = s.run("table.take_in", json!({ "name": "Other", "layers": ["Strip 3 solids"], "how": "move", "dataflow": flow, "stack": STACK })).unwrap_err().to_string();
    assert!(e.contains("one of Strip 3's own solids"), "{e}");
    // Copying another table's solids is fine: two tables from one take-in.
    let other = take_in(&mut s, flow, "Other", "copy");
    assert_ne!(other, id);
}

#[test]
fn solids_of_several_cases_go_into_a_table_each_and_one_case_is_the_table_s() {
    let mut s = session();
    blocks(&mut s, Some("50m roads"));
    box_solid(&mut s, "3_B9_U", 400.0, (16.0, 20.0), json!({ "strip": 3.0, "block": "B9", "horizon": "U", "material": "coal", "seam": "U", "rd": 1.4, "ash": 10.0 }));
    let flow = dataflow(&mut s);
    let e = s.run("table.take_in", json!({ "name": "Both", "layers": ["blocks"], "dataflow": flow, "stack": STACK })).unwrap_err().to_string();
    assert!(e.contains("2 cases (50m roads, Base)"), "{e}");
    let id = take_in_filtered(&mut s, flow, "Roads", "case", "50m roads");
    assert_eq!(zd_core::leaves::case_of(&s.project().object(id).unwrap().attributes), "50m roads");
    run(&mut s, id);
    assert_in_situ(&table(&s, id), COAL, WASTE);
}

fn take_in_filtered(s: &mut Session, flow: ObjectId, name: &str, attribute: &str, word: &str) -> ObjectId {
    let record = s.run("table.take_in", json!({ "name": name, "layers": ["blocks"], "filter": { attribute: word }, "dataflow": flow, "stack": STACK })).unwrap();
    created(&record).into_iter().find(|&id| matches!(s.project().object(id).unwrap().body, Body::Table(_))).unwrap()
}

/// Bytes of mesh vertices in a saved `.zdp`.
fn vertex_bytes(path: &std::path::Path) -> u64 {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut bytes = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        if entry.name().is_ok_and(|n| n.ends_with("-vertices.parquet")) {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).unwrap();
            bytes += buf.len() as u64;
        }
    }
    bytes
}

#[test]
fn copies_cost_no_file_space_and_come_back_as_the_table_s_own() {
    let dir = std::env::temp_dir().join(format!("zd-take-in-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let before = dir.join("before.zdp");
    s.save(&before).unwrap();
    let id = take_in(&mut s, flow, "Strip 3", "copy");
    run(&mut s, id);
    let after = dir.join("after.zdp");
    s.save(&after).unwrap();
    let (b, a) = (vertex_bytes(&before), vertex_bytes(&after));
    println!("mesh vertices: {b} bytes before, {a} after taking 8 copies in");
    assert!(b > 0 && a <= b + b / 20, "a shared mesh is written once: {b} bytes before, {a} after");

    let opened = Session::open(&after).unwrap();
    let own = layer(&opened, "Strip 3 solids");
    assert_eq!(solids_on(&opened, own).len(), 8);
    let Body::Table(t) = &opened.project().object(id).unwrap().body else { panic!("a table") };
    assert_eq!(t.setup().as_ref().and_then(|s| s.own_layer), Some(own), "its own layer comes back with it");
    assert_in_situ(t, COAL, WASTE);
    drop(opened);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Past one mesh group (1,000 meshes a group in the `.zdp`): 600 blocks and their 600 copies saved as 600 meshes, and on
/// opening the copies share their blocks' meshes again, so the file opens (it was refused: the open planned 1,200 meshes
/// in two groups against the one the file holds) and saves again as it was.
#[test]
fn a_project_with_more_copies_than_one_mesh_group_opens_and_saves_again() {
    let dir = std::env::temp_dir().join(format!("zd-take-in-many-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    for i in 0..600 {
        box_solid(&mut s, &format!("3_B{i}_U"), 100.0 * i as f64, (16.0, 20.0), json!({ "strip": 3.0, "block": format!("B{i}"), "horizon": "U", "material": "coal", "seam": "U", "rd": 1.4, "ash": 10.0 }));
    }
    let flow = dataflow(&mut s);
    take_in(&mut s, flow, "Many", "copy");
    let path = dir.join("many.zdp");
    s.save(&path).unwrap();
    let mut opened = Session::open(&path).unwrap();
    let own = layer(&opened, "Many solids");
    let design = layer(&opened, "blocks");
    let copies = solids_on(&opened, own);
    assert_eq!((copies.len(), solids_on(&opened, design).len()), (600, 600));
    let shared = copies.iter().filter(|&&c| {
        let name = &opened.project().object(c).unwrap().name;
        let block = opened.project().objects().find(|o| o.layer == design && &o.name == name).unwrap().id;
        Arc::ptr_eq(&mesh(&opened, c), &mesh(&opened, block))
    });
    assert_eq!(shared.count(), 600, "every copy shares its block's mesh again");
    let again = dir.join("again.zdp");
    opened.save(&again).unwrap();
    assert_eq!(vertex_bytes(&again), vertex_bytes(&path), "saved again as it was");
    drop(opened);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Levels from one place (decision 0129, workstream 3): a table taken in with a dataflow has the dataflow's levels on
/// it at once, each with its default word, and no `levels` attribute; its first run says nothing of new positions;
/// each run brings the dataflow's default words to the table and says a change; and where the two lists of levels
/// differ the run says so, naming both, and goes on. The volumes are the boxes' throughout, to 1e-9 relative.
#[test]
fn a_table_s_levels_are_its_own_from_the_take_in_and_follow_its_dataflow_at_each_run() {
    use zd_core::TableLevel;
    let mut s = session();
    blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let id = take_in(&mut s, flow, "Strip 3", "copy");
    let names = ["pit", "strip", "block", "seam", "bench"];
    let t = table(&s, id);
    assert_eq!(t.levels, [TableLevel::new("pit").with_default(Some("Pit")), TableLevel::new("strip"), TableLevel::new("block"), TableLevel::new("seam"), TableLevel::new("bench")]);
    assert_eq!((t.columns.len(), s.project().object(id).unwrap().attributes.contains_key("levels")), (0, false), "levels only: no columns before a run, no attribute");

    // The first run fills them: no solid names a pit, so each is placed in the pit's default word.
    let record = run(&mut s, id);
    assert!(!record.messages.iter().any(|m| m.contains("new position") || m.contains("differ") || m.contains("default word")), "{:?}", record.messages);
    let t = table(&s, id);
    assert_in_situ(&t, COAL, WASTE);
    assert_eq!(t.level_names(), names);
    assert_eq!((t.levels[0].default.as_deref(), t.levels[0].positions.clone()), (Some("Pit"), vec!["Pit".to_string()]));
    let pits = |t: &Table| match &t.column("pit").unwrap().values {
        ColumnValues::Text(v) => v.iter().flatten().cloned().collect::<std::collections::BTreeSet<String>>().into_iter().collect::<Vec<_>>(),
        ColumnValues::Number(_) => panic!("pit holds numbers"),
    };
    assert_eq!(pits(&t), ["Pit"]);

    // The dataflow places the blocks, so the pit's default word is the dataflow's: changed on the table it is
    // refused, pointing there; left out or given as it is, it stays.
    let as_levels = |default: Option<&str>| {
        let mut levels: Vec<serde_json::Value> = names.iter().map(|n| json!({ "name": n })).collect();
        if let Some(d) = default {
            levels[0]["default"] = json!(d);
        }
        json!({ "table": id, "levels": levels })
    };
    let e = s.run("table.levels", as_levels(Some("East"))).unwrap_err().to_string();
    assert!(e.contains("pit's default word is its reserves dataflow's, which places the blocks: change it in the dataflow's levels"), "{e}");
    let e = s.run("table.schema", json!({ "table": id, "levels": names.iter().map(|n| json!({ "name": n, "default": "" })).collect::<Vec<_>>() })).unwrap_err().to_string();
    assert!(e.contains("pit's default word is its reserves dataflow's"), "{e}");
    s.run("table.levels", as_levels(None)).unwrap();
    s.run("table.levels", as_levels(Some("Pit"))).unwrap();
    assert_eq!(table(&s, id).levels[0].default.as_deref(), Some("Pit"));
    let model = zd_commands::reserves_view::table_model(s.project(), &table(&s, id));
    assert_eq!(model.defaults_from, Some(("Reserves".to_string(), names.iter().map(|n| n.to_string()).collect())));

    // The dataflow's default word changed: the next run places the blocks in it, brings it to the table and says so.
    let step_flow = table(&s, id).reserves_step().unwrap().dataflow;
    let saved = |s: &Session| match &s.project().object(step_flow).unwrap().body {
        Body::Dataflow(d) => ((**d).clone(), s.project().object(step_flow).unwrap().name.clone()),
        other => panic!("not a dataflow: {other:?}"),
    };
    let (mut d, flow_name) = saved(&s);
    d.levels[0].default = Some("West".into());
    s.run("dataflow.save", json!({ "dataflow": step_flow, "name": flow_name, "content": d })).unwrap();
    let record = run(&mut s, id);
    let said = format!("Strip 3: a level's default word is from {flow_name}, which places its blocks: pit: West (was Pit)");
    assert!(record.messages.contains(&said), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!((t.levels[0].default.as_deref(), pits(&t)), (Some("West"), vec!["West".to_string()]));
    assert_in_situ(&t, COAL, WASTE);
    // Run again with nothing changed: nothing more to say of it.
    let record = run(&mut s, id);
    assert!(!record.messages.iter().any(|m| m.contains("default word") || m.contains("differ")), "{:?}", record.messages);

    // The dataflow's levels no longer the table's: bench gone from it, a stage added. The run says both lists and what
    // it does with each, as a warning, and goes on: the table keeps its levels, and the volumes are the same.
    let (mut d, _) = saved(&s);
    d.levels.retain(|l| l.attribute != "bench");
    d.levels.push(zd_core::Level::new("stage"));
    s.run("dataflow.save", json!({ "dataflow": step_flow, "name": flow_name, "content": d })).unwrap();
    let record = run(&mut s, id);
    let differ = record.notes.iter().find(|n| n.code == Some(zd_commands::Code::LevelsDiffer)).unwrap_or_else(|| panic!("no levels note in {:?}", record.messages));
    assert_eq!(
        differ.text,
        format!("Strip 3: its levels and {flow_name}'s differ: the table's are pit › strip › block › seam › bench, the dataflow's pit › strip › block › seam › stage; stage is written as a words field, not a level; bench gets no words from the run")
    );
    let t = table(&s, id);
    assert_eq!(t.level_names(), names);
    assert!(t.column("stage").is_some() && !t.is_level("stage"));
    assert_in_situ(&t, COAL, WASTE);
}
