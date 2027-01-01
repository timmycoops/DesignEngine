//! A template holds the table's structure (decision 0160): a pit's table saved, an empty table in another project built from it, and
//! that pit's blocks, which call their strip Panel and their seam Ply, matched to it as they're taken in.
//!
//! The pit: strips 1 to 4, one block each, 100 m by 50 m, OB from RL 20 to 30 (waste, 50,000 m³) over the L seam from RL 12 to 15
//! (coal, 15,000 m³ at RD 1.5, 22,500 t, 12 % ash). Coal is lost 4 % by seam, so 86,400 t of the 90,000 t are mined, and the strip
//! ratio is 200,000 / 86,400 BCM a tonne. Volumes and tonnes are to 1e-9 of themselves.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use zd_commands::builtin::{TemplatePart, library_add_preview, library_save, take_in_changes, template_holds, template_reads, templates_on};
use zd_commands::table_measures::table_measures;
use zd_commands::{RunRecord, Session};
use zd_core::recipe::owner_of;
use zd_core::{Body, ChangeKind, ColumnValues, ObjectId, RunStep, Table, attribute_ci, attribute_word};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn said(record: &RunRecord) -> String {
    record.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join(" | ")
}

fn box_solid(s: &mut Session, name: &str, x: f64, z: (f64, f64), attributes: Value) -> ObjectId {
    let (x0, x1, y0, y1) = (x, x + 100.0, 0.0, 50.0);
    let vertices: Vec<[f64; 3]> =
        (0..8).map(|i| [E + if i & 1 == 1 { x1 } else { x0 }, N + if i >> 1 & 1 == 1 { y1 } else { y0 }, if i >> 2 & 1 == 1 { z.1 } else { z.0 }]).collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": name, "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
    let cells: Vec<Value> = attributes.as_object().unwrap().iter().map(|(k, v)| json!({ "object": id, "attribute": k, "value": v })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    id
}

/// The pit's eight blocks, each thing they say under the name this site has for it: strip, block, seam, material and ash.
fn pit(s: &mut Session, names: [&str; 5]) -> Vec<ObjectId> {
    let [strip, block, seam, material, ash] = names;
    let mut ids = Vec::new();
    for k in 1..=4 {
        let x = (k as f64 - 1.0) * 100.0;
        ids.push(box_solid(s, &format!("{k}_B1_OB"), x, (20.0, 30.0), json!({ "horizon": "OB", material: "waste", seam: "L", strip: k as f64, block: "B1" })));
        ids.push(box_solid(s, &format!("{k}_B1_L"), x, (12.0, 15.0), json!({ "horizon": "L", material: "coal", seam: "L", "rd": 1.5, ash: 12.0, strip: k as f64, block: "B1" })));
    }
    ids
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    (**t).clone()
}

fn new_table(s: &mut Session, name: &str) -> ObjectId {
    created(&s.run("table.new", json!({ "name": name })).unwrap())[0]
}

/// The first site's table: its levels, its dataflow on its solids, a loss by seam, a formula on it, a measure and a view.
fn first(s: &mut Session) -> ObjectId {
    let solids = pit(s, ["strip", "block", "seam", "material", "ash"]);
    let assumptions = created(&s.run("parameters.save", json!({ "name": "assumptions", "csv": "when material,rd (t/m3)\nwaste,2.3\n" })).unwrap())[0];
    s.run("parameters.save", json!({ "name": "Losses", "csv": "when seam,loss (%)\nL,4\n" })).unwrap();
    let content = json!({
        "levels": [{ "attribute": "strip" }, { "attribute": "block" }, { "attribute": "seam" }],
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "final" }],
        "parameters": [assumptions],
    });
    let flow = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": content })).unwrap())[0];
    let t = new_table(s, "North");
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "strip" }, { "name": "block" }, { "name": "seam", "positions": ["L"], "fixed": true }] })).unwrap();
    s.run("table.add_input", json!({ "table": t, "input": { "kind": "solids", "solids": solids } })).unwrap();
    s.run("table.add_step", json!({ "table": t, "step": { "kind": "reserves", "dataflow": flow, "stack": ["OB", "L"] } })).unwrap();
    s.run("table.own_recipe", json!({ "table": t })).unwrap();
    s.run_table(t, &[]).unwrap();
    for c in [
        json!({ "name": "Mined", "unit": "t", "script": "row[\"Imported\\\\Coal\\\\tonnes\"] * (1 - lookup(\"Losses\", \"loss\", row) / 100)", "rule": { "by": "sum" } }),
        json!({ "name": "Ratio", "unit": "BCM/t", "script": "row[\"Imported\\\\Waste\\\\volume\"] / row[\"Mined\"]", "rule": { "by": "from_inputs" }, "measure": true }),
    ] {
        s.run("table.calculate", json!({ "table": t, "column": c })).unwrap();
    }
    s.run("table.save_view", json!({ "table": t, "name": "By strip", "group": ["strip"], "columns": ["Mined", "Ratio"] })).unwrap();
    t
}

fn measure(s: &Session, t: ObjectId, name: &str) -> f64 {
    let all = table_measures(s.project(), &table(s, t));
    let m = all.iter().find(|m| m.column.name == name).unwrap_or_else(|| panic!("no {name}"));
    m.whole.unwrap_or_else(|| panic!("{name}: {:?}", m.said))
}

fn near(got: f64, wanted: f64, what: &str) {
    assert!((got - wanted).abs() <= 1e-9 * wanted.abs(), "{what}: {got}, not {wanted}");
}

/// Every column by name with its values, a number's to the bit; but what says when it ran.
fn columns(t: &Table) -> BTreeMap<String, Vec<String>> {
    t.columns
        .iter()
        .filter(|c| c.name != "input" && !c.name.starts_with("Summary\\Audit"))
        .map(|c| {
            let values = match &c.values {
                ColumnValues::Number(v) => v.iter().map(|x| x.map_or(String::new(), |x| format!("{:x}", x.to_bits()))).collect(),
                ColumnValues::Text(v) => v.iter().map(|x| x.clone().unwrap_or_default()).collect(),
            };
            (c.name.clone(), values)
        })
        .collect()
}

struct Lib(std::path::PathBuf);

impl Lib {
    fn new(name: &str) -> Lib {
        let dir = std::env::temp_dir().join(format!("zd-template-structure-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Lib(dir)
    }

    fn path(&self) -> String {
        self.0.join("site.zdlib").to_string_lossy().to_string()
    }
}

impl Drop for Lib {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

const SOUTH: [&str; 5] = ["Panel", "Cut", "Ply", "Type", "raw_ash"];

#[test]
fn an_empty_table_is_built_from_a_template_and_another_pit_s_blocks_matched_to_it() {
    let lib = Lib::new("whole");
    let mut s = session();
    let north = first(&mut s);
    near(measure(&s, north, "Ratio"), 200_000.0 / 86_400.0, "the first pit's strip ratio");
    let holds = template_holds(s.project(), north).unwrap();
    assert!(holds.holds[0].starts_with("the levels strip › block › seam and "), "{:?}", holds.holds);
    assert!(holds.left.is_empty(), "{:?}", holds.left);
    library_save(s.project(), &lib.path(), north, None, "Site plan", "").unwrap();

    let mut other = session();
    let solids = pit(&mut other, SOUTH);
    let south = new_table(&mut other, "South");
    let library = zd_io::read_library(lib.path()).unwrap();
    let preview = library_add_preview(other.project(), south, &library, "Site plan", None, &BTreeMap::new(), &[]).unwrap();
    assert_eq!(preview.parts, [TemplatePart::Structure, TemplatePart::Dataflow, TemplatePart::Formulas, TemplatePart::Analysis]);
    assert!(preview.fields.iter().all(|f| f.to.is_some()) && preview.keys.iter().all(|k| k.to.is_some()), "nothing to match: the table has the template's own names {preview:?}");

    // What it reads off the blocks, and what these have of it by name.
    let reads = template_reads(other.project(), &library, "Site plan", &solids, None, &BTreeMap::new()).unwrap();
    let found: Vec<(&str, Option<&str>, usize)> = reads.reads.iter().map(|r| (r.name.as_str(), r.from.as_deref(), r.blocks)).collect();
    assert_eq!(found, [("strip", None, 0), ("block", None, 0), ("seam", None, 0), ("material", None, 0), ("horizon", Some("horizon"), 8), ("rd", Some("rd"), 4), ("ash", None, 0)]);
    assert!(reads.attributes.contains(&"Panel".to_string()) && !reads.interrogates);

    let record = other.run("library.add", json!({ "table": south, "library": lib.path(), "item": "Site plan", "reads": { "ash": "raw_ash" } })).unwrap();
    assert!(said(&record).contains("the levels strip › block › seam and"), "{}", said(&record));
    let t = table(&other, south);
    assert_eq!(t.level_names(), ["strip", "block", "seam"]);
    assert_eq!((t.levels[2].positions.clone(), t.levels[2].fixed, t.rows()), (vec!["L".to_string()], true, 0));
    assert_eq!(t.column("Imported\\Coal\\tonnes").unwrap().unit, "t");
    let fills = json!({ "strip": "Panel", "block": "Cut", "seam": "Ply", "material": "Type" });
    let record = other.run("table.add_input", json!({ "table": south, "input": { "kind": "solids", "solids": solids, "levels": fills } })).unwrap();
    assert!(said(&record).contains("seam ← Ply"), "{}", said(&record));
    other.run_table(south, &[]).unwrap();

    near(measure(&other, south, "Ratio"), 200_000.0 / 86_400.0, "the second pit's strip ratio");
    let (a, b) = (table(&s, north), table(&other, south));
    assert_eq!(columns(&a), columns(&b), "the same fields, and the same pit gives the same numbers, to the bit");
    assert_eq!(a.level_names(), b.level_names());
    // The design's solids are as they were; the table's own say what fills each level under its name.
    let design = other.project().object(solids[0]).unwrap();
    assert!(attribute_ci(&design.attributes, "strip").is_none() && attribute_ci(&design.attributes, "Panel").is_some());
    let own = b.own_layer().unwrap();
    assert_eq!(other.project().objects().filter(|o| o.layer == own && attribute_ci(&o.attributes, "strip").map(attribute_word) == attribute_ci(&o.attributes, "Panel").map(attribute_word)).count(), 8);
    // Its dataflow and parameter table are its own, its losses the project's to share, and the template is noted on it.
    let flow = b.reserves_step().unwrap();
    assert_eq!(owner_of(&other.project().object(flow.dataflow).unwrap().attributes), Some(south));
    assert!(other.project().objects().any(|o| o.name == "Losses" && owner_of(&o.attributes).is_none()));
    assert_eq!(templates_on(&other.project().object(south).unwrap().attributes)[0].item, "Site plan");
}

/// The design changed: a block's strip renamed and one cut again are found, and come in matched as the first were.
#[test]
fn blocks_taken_in_again_are_matched_as_the_first_were() {
    let lib = Lib::new("again");
    let mut s = session();
    let north = first(&mut s);
    library_save(s.project(), &lib.path(), north, None, "Site plan", "").unwrap();
    let mut other = session();
    let solids = pit(&mut other, SOUTH);
    let south = new_table(&mut other, "South");
    other.run("library.add", json!({ "table": south, "library": lib.path(), "item": "Site plan", "reads": { "ash": "raw_ash" } })).unwrap();
    other.run("table.add_input", json!({ "table": south, "input": { "kind": "solids", "layers": ["blocks"], "levels": { "strip": "Panel", "block": "Cut", "seam": "Ply", "material": "Type" } } })).unwrap();
    other.run_table(south, &[]).unwrap();
    let changes = take_in_changes(other.project(), other.log(), south, None).unwrap();
    assert_eq!((changes.same, changes.design.len(), changes.added.len()), (8, 0, 0), "matched, they're the design's still");

    other.run("object.set_attributes", json!({ "cells": [{ "object": solids[7], "attribute": "Panel", "value": 5.0 }] })).unwrap();
    let new = box_solid(&mut other, "6_B1_L", 500.0, (12.0, 15.0), json!({ "horizon": "L", "Type": "coal", "Ply": "L", "rd": 1.5, "raw_ash": 12.0, "Panel": 6.0, "Cut": "B1" }));
    let changes = take_in_changes(other.project(), other.log(), south, None).unwrap();
    assert_eq!((changes.same, changes.design.len(), changes.added.len(), changes.both.len(), changes.table_changed.len()), (7, 1, 1, 0, 0));
    let d = &changes.design[0];
    other.run("table.take_in_again", json!({ "table": south, "add": [new], "replace": [[d.own, d.design]] })).unwrap();
    other.run_table(south, &[]).unwrap();
    let t = table(&other, south);
    let Some(ColumnValues::Text(strips)) = t.column("strip").map(|c| &c.values) else { panic!("strips") };
    let strips: std::collections::BTreeSet<&str> = strips.iter().flatten().map(String::as_str).collect();
    assert_eq!(strips.into_iter().collect::<Vec<_>>(), ["1", "2", "3", "4", "5", "6"], "strip 4 has its waste still");
    near(measure(&other, south, "Ratio"), 200_000.0 / (86_400.0 + 21_600.0), "another 22,500 t, 4 % lost");
    // Matched to something else after: its own solids are, for its next run.
    let record = other.run("table.input_levels", json!({ "table": south, "at": 0, "levels": { "block": "Panel" } })).unwrap();
    assert!(said(&record).contains("block ← Panel: on 9 of 9 solids"), "{}", said(&record));
    // And its Inputs sheet says what fills each, as its dataflow will read them.
    let view = zd_commands::builtin::table_build_view(other.project(), other.log(), south).unwrap();
    let fills: Vec<(&str, Option<&str>, usize, usize)> = view.inputs[0].levels.iter().map(|f| (f.level.as_str(), f.from.as_deref(), f.filled, f.without)).collect();
    assert_eq!(fills, [("strip", Some("Panel"), 9, 0), ("block", Some("Panel"), 9, 0), ("seam", Some("Ply"), 9, 0), ("material", Some("Type"), 9, 0)]);
    assert!(view.inputs[0].picks && view.inputs[0].columns.iter().any(|c| c == "Cut"));
    other.run_table(south, &[]).unwrap();
    let t = table(&other, south);
    assert_eq!(t.column("block").map(|c| &c.values), t.column("strip").map(|c| &c.values));
    // A solid edited by hand on the table's layer is the table's change, whatever is matched after it.
    let own = other.project().objects().find(|o| Some(o.layer) == t.own_layer() && o.name == "1_B1_L").unwrap().id;
    other.run("object.set_attributes", json!({ "cells": [{ "object": own, "attribute": "rd", "value": 1.4 }] })).unwrap();
    other.run("table.input_levels", json!({ "table": south, "at": 0, "levels": { "block": "Cut" } })).unwrap();
    let changes = take_in_changes(other.project(), other.log(), south, None).unwrap();
    assert_eq!((changes.same, changes.design.len(), changes.both.len(), changes.table_changed.len()), (8, 0, 0, 1));
}

/// The table that has its solids already, and the refusals.
#[test]
fn a_table_with_its_solids_takes_a_template_and_one_with_its_own_rows_doesn_t() {
    let lib = Lib::new("solids");
    let mut s = session();
    let north = first(&mut s);
    library_save(s.project(), &lib.path(), north, None, "Site plan", "").unwrap();
    let mut other = session();
    let solids = pit(&mut other, SOUTH);
    let south = new_table(&mut other, "South");
    other.run("table.add_input", json!({ "table": south, "input": { "kind": "solids", "solids": solids } })).unwrap();
    assert_eq!(table(&other, south).rows(), 8);
    other.run("library.add", json!({ "table": south, "library": lib.path(), "item": "Site plan", "reads": { "ash": "raw_ash" } })).unwrap();
    assert!(matches!(table(&other, south).steps.as_slice(), [RunStep::Reserves(_)]));
    other.run("table.input_levels", json!({ "table": south, "at": 0, "levels": { "strip": "Panel", "block": "Cut", "seam": "Ply", "material": "Type" } })).unwrap();
    other.run_table(south, &[]).unwrap();
    near(measure(&other, south, "Ratio"), 200_000.0 / 86_400.0, "the strip ratio");

    let refused = |s: &mut Session, name: &str, p: Value| s.run(name, p).unwrap_err().to_string();
    let add = |t: ObjectId, more: Value| {
        let mut p = json!({ "table": t, "library": lib.path(), "item": "Site plan" });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        p
    };
    let e = refused(&mut other, "library.add", add(south, json!({ "parts": ["structure"] })));
    assert!(e.contains("South has its dataflow and fields already"), "{e}");
    let csv = other.run("table.import", json!({ "name": "Typed", "csv": "strip,coal (t)\n1,5\n" })).unwrap().outputs[0].id;
    let e = refused(&mut other, "library.add", add(csv, json!({ "parts": ["structure"] })));
    assert!(e.contains("rows"), "{e}");
    let empty = new_table(&mut other, "West");
    let e = refused(&mut other, "library.add", add(empty, json!({ "reads": { "strip": "Panel" } })));
    assert!(e.contains("strip is filled as its solids are taken in"), "{e}");
    let e = refused(&mut other, "library.add", add(empty, json!({ "reads": { "cv": "CV" } })));
    assert!(e.contains("no field of Reserves reads cv"), "{e}");
    other.run("library.add", add(empty, json!({}))).unwrap();
    let take = |levels: Value| json!({ "table": empty, "input": { "kind": "solids", "solids": solids, "levels": levels } });
    let e = refused(&mut other, "table.add_input", take(json!({ "strip": "Pannel" })));
    assert!(e.contains("none of the solids has Pannel, to fill strip"), "{e}");
    let e = refused(&mut other, "table.add_input", take(json!({ "bench": "Panel" })));
    assert!(e.contains("West has no level bench"), "{e}");
}

const GE: f64 = 400_000.0;
const GN: f64 = 7_000_000.0;

/// A flat grid in Vulcan's plain layout, 13 by 9 nodes on a 25 m lattice.
fn flat(z: f32) -> Vec<u8> {
    let (cols, rows, step) = (13usize, 9usize, 25.0);
    let mut out = b"SYNTHETIC SEAM GRID             ".to_vec();
    for v in [GE, GE + (cols - 1) as f64 * step, GN, GN + (rows - 1) as f64 * step] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [(cols * rows) as i32, 0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [step as f32, step as f32] {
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

/// Seam `cl`, roof RL 92, floor RL 90, RD 1.5, ash 20 %, its ash grid under `ash` here; and two 10 m square blocks of the whole
/// seam, 200 m³ and 300 t each, in strips 1 and 2, which name their strip and seam as `strip` and `seam` say.
fn seam_pit(s: &mut Session, dir: &std::path::Path, ash: &str, strip: &str, seam: &str) -> ObjectId {
    for (name, z) in [("grncl.srg", 92.0), ("grncl.sfg", 90.0), ("grncl.rdg", 1.5), ("grncl.asg", 20.0)] {
        std::fs::write(dir.join(name), flat(z)).unwrap();
    }
    std::fs::write(dir.join("stack.csv"), format!("horizon,parent,material,working,roof,floor,rd,{ash}\ncl,,coal,yes,grncl.srg,grncl.sfg,grncl.rdg,grncl.asg\n")).unwrap();
    for k in 1..=2 {
        let (x, y, w) = (GE + 40.0 * k as f64 + 20.0, GN + 40.0, 10.0);
        let vertices: Vec<[f64; 3]> = (0..8).map(|i| [x + (i & 1) as f64 * w, y + (i >> 1 & 1) as f64 * w, if i >> 2 & 1 == 1 { 92.0 } else { 90.0 }]).collect();
        let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        let id = created(&s.run("solid.from_mesh", json!({ "name": format!("{k}_cl"), "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
        let cells: Vec<Value> = [("horizon", json!("cl")), ("material", json!("coal")), (seam, json!("cl")), (strip, json!(k as f64))].into_iter().map(|(a, v)| json!({ "object": id, "attribute": a, "value": v })).collect();
        s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    }
    s.run("seam.build_model", json!({ "definition": dir.join("stack.csv").to_string_lossy(), "layer": "geology" })).unwrap().outputs[0].id
}

/// A pit interrogated on its own seam model: the template's qualities read from it, one under another name, and a row dataflow
/// whose name this project has taken, its fields followed. Two blocks of 300 t at 20 % ash, hauled 2 km: 1,200 t.km.
#[test]
fn a_template_interrogates_the_new_pit_s_own_model_and_keeps_its_row_dataflow() {
    let (lib, geology) = (Lib::new("model"), Lib::new("model-south"));
    let mut s = session();
    let model = seam_pit(&mut s, &lib.0, "as", "strip", "seam");
    let content = json!({
        "levels": [{ "attribute": "strip" }, { "attribute": "seam" }],
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "as" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "final" }],
    });
    let flow = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": content })).unwrap())[0];
    let distances = json!({ "name": "haul distances", "csv": "when strip,distance (km)\n,2\n" });
    let held = created(&s.run("parameters.save", distances.clone()).unwrap())[0];
    let rows = json!({
        "rows": true,
        "fields": [{ "name": "tkm", "kind": "other", "rule": { "by": "sum" }, "from": "worked" }],
        "units": { "tkm": "t.km" },
        "steps": [{ "step": "haul", "formula": { "script": "def formula(row, p):\n    row.tkm = row[\"Imported\\\\Coal\\\\tonnes\"] * p.distance\n" } }],
        "parameters": [held],
    });
    let haul = created(&s.run("dataflow.save", json!({ "name": "Haulage", "content": rows })).unwrap())[0];
    // Another that reads the first's.
    let costs = json!({
        "rows": true,
        "fields": [{ "name": "cost", "kind": "other", "rule": { "by": "sum" }, "from": "worked" }],
        "steps": [{ "step": "cost", "formula": { "script": "def formula(row, p):\n    row.cost = row[\"Haulage\\\\tkm\"] * 0.1\n" } }],
    });
    let costs = created(&s.run("dataflow.save", json!({ "name": "Costs", "content": costs })).unwrap())[0];
    let t = new_table(&mut s, "North");
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "strip" }, { "name": "seam" }] })).unwrap();
    s.run("table.add_input", json!({ "table": t, "input": { "kind": "solids", "layers": ["blocks"] } })).unwrap();
    for step in [json!({ "kind": "interrogate", "model": model }), json!({ "kind": "reserves", "dataflow": flow, "model": model }), json!({ "kind": "rows", "dataflow": haul }), json!({ "kind": "rows", "dataflow": costs })] {
        s.run("table.add_step", json!({ "table": t, "step": step })).unwrap();
    }
    s.run("table.own_recipe", json!({ "table": t })).unwrap();
    s.run_table(t, &[]).unwrap();
    let tkm = table(&s, t).columns.iter().find(|c| c.name.ends_with("\\tkm")).expect("the row dataflow's field").name.clone();
    let script = format!("row[{}] / 1000", json!(tkm));
    s.run("table.calculate", json!({ "table": t, "column": { "name": "Haul", "unit": "kt.km", "script": script, "rule": { "by": "sum" } } })).unwrap();
    library_save(s.project(), &lib.path(), t, None, "Site plan", "").unwrap();

    let mut other = session();
    let theirs = seam_pit(&mut other, &geology.0, "ash_ad", "Panel", "Ply");
    other.run("parameters.save", distances).unwrap();
    other.run("dataflow.save", json!({ "name": "Haulage", "content": { "rows": true, "fields": [{ "name": "x", "kind": "other", "rule": { "by": "sum" }, "from": "worked" }], "steps": [{ "step": "haul", "formula": { "script": "def formula(row, p):\n    row.x = 1\n" } }] } })).unwrap();
    let south = new_table(&mut other, "South");
    let solids: Vec<ObjectId> = other.project().objects().filter(|o| matches!(o.body, Body::Solid(_))).map(|o| o.id).collect();
    let library = zd_io::read_library(lib.path()).unwrap();
    let asked = BTreeMap::from([("strip".to_string(), "Panel".to_string()), ("as".to_string(), "ash_ad".to_string())]);
    let reads = template_reads(other.project(), &library, "Site plan", &solids, Some(theirs), &asked).unwrap();
    let found: Vec<(&str, Option<&str>, bool)> = reads.reads.iter().map(|r| (r.name.as_str(), r.from.as_deref(), r.interrogated)).collect();
    assert_eq!(found, [("strip", Some("Panel"), false), ("seam", None, false), ("material", Some("material"), false), ("horizon", Some("horizon"), false), ("rd", Some("rd"), true), ("as", Some("ash_ad"), true)]);
    assert!(reads.interrogates);

    let add = |model: Value| json!({ "table": south, "library": lib.path(), "item": "Site plan", "model": model, "reads": { "as": "ash_ad" } });
    let record = other.run("library.add", add(Value::Null)).unwrap();
    assert!(said(&record).contains("no seam model was named"), "{}", said(&record));
    other.undo().unwrap();
    other.run("library.add", add(json!(theirs))).unwrap();
    other.run("table.add_input", json!({ "table": south, "input": { "kind": "solids", "solids": solids, "levels": { "strip": "Panel", "seam": "Ply" } } })).unwrap();
    other.run_table(south, &[]).unwrap();
    let b = table(&other, south);
    assert!(matches!(b.steps.as_slice(), [RunStep::Interrogate(i), RunStep::Reserves(r), RunStep::Rows(_), RunStep::Rows(_)] if i.model == theirs && r.model == Some(theirs)), "{:?}", b.steps);
    let sum = |t: &Table, name: &str| -> f64 {
        let Some(ColumnValues::Number(v)) = t.column(name).map(|c| &c.values) else { panic!("no {name} in {:?}", t.columns.iter().map(|c| &c.name).collect::<Vec<_>>()) };
        v.iter().flatten().sum()
    };
    near(sum(&b, "Imported\\Coal\\tonnes"), 600.0, "two blocks of 200 m³ at RD 1.5");
    near(sum(&b, "Imported\\Coal\\ash"), 40.0, "20 % on each");
    // The row dataflow goes by a name of its own, one set of its fields, and the formula reads them.
    let fields: Vec<&String> = b.columns.iter().map(|c| &c.name).filter(|n| n.ends_with("\\tkm")).collect();
    assert_eq!(fields.len(), 1, "{fields:?}");
    assert_eq!((tkm.as_str(), fields[0].as_str()), ("Haulage\\tkm", "Haulage (2)\\tkm"), "Haulage is taken here");
    near(sum(&b, fields[0]), 1_200.0, "600 t over 2 km");
    near(sum(&b, "Costs\\cost"), 120.0, "the next row dataflow reads it there, at 0.1 a t.km");
    let haul = b.calculated.iter().find(|c| c.name == "Haul").unwrap();
    assert!(haul.script.contains(&fields[0].replace('\\', "\\\\")), "{}", haul.script);
    // A newer revision with a formula changed: only that one is, and it reads this table's field still.
    s.run("table.calculate", json!({ "table": t, "column": { "name": "Haul", "unit": "kt.km", "script": format!("row[{}] / 500", json!(tkm)), "rule": { "by": "sum" } } })).unwrap();
    library_save(s.project(), &lib.path(), t, None, "Site plan", "").unwrap();
    let record = other.run("library.update", json!({ "object": south, "library": lib.path() })).unwrap();
    assert!(!said(&record).contains("levels"), "{}", said(&record));
    let b = table(&other, south);
    let haul = b.calculated.iter().find(|c| c.name == "Haul").unwrap();
    assert!(haul.script.contains(&fields[0].replace('\\', "\\\\")) && haul.script.contains("/ 500"), "{}", haul.script);
}

/// A table whose rows are a file's: its template gives a blank table its levels and fields, and a file of theirs fills them by name.
#[test]
fn a_csv_table_s_template_gives_a_blank_table_its_levels_and_fields() {
    let lib = Lib::new("csv");
    let mut s = session();
    let a = s.run("table.import", json!({ "name": "North", "csv": "strip,seam,coal (t),ash (%)\nS1,U,100,20\nS1,L,300,16\n" })).unwrap().outputs[0].id;
    s.run("table.levels", json!({ "table": a, "levels": [{ "name": "strip" }, { "name": "seam", "default": "U" }] })).unwrap();
    s.run("table.fields", json!({ "table": a, "fields": [{ "name": "ash", "rule": { "by": "weighted_by", "field": "coal" } }] })).unwrap();
    s.run("table.calculate", json!({ "table": a, "column": { "name": "ash_t", "unit": "t", "script": "row.coal * row.ash / 100", "rule": { "by": "sum" } } })).unwrap();
    library_save(s.project(), &lib.path(), a, None, "Coal list", "").unwrap();
    let mut other = session();
    let b = new_table(&mut other, "South");
    other.run("library.add", json!({ "table": b, "library": lib.path(), "item": "Coal list" })).unwrap();
    let t = table(&other, b);
    assert_eq!((t.level_names(), t.rows()), (vec!["strip".to_string(), "seam".to_string()], 0));
    assert_eq!(t.levels[1].default.as_deref(), Some("U"));
    assert_eq!(t.column("ash").unwrap().rule, table(&s, a).column("ash").unwrap().rule);
    other.run("table.add_input", json!({ "table": b, "input": { "kind": "csv", "csv": "strip,seam,coal (t),ash (%)\nS7,U,200,10\nS7,L,400,15\n" } })).unwrap();
    let t = table(&other, b);
    assert_eq!(t.rows(), 2);
    assert_eq!(t.columns.iter().filter(|c| c.name == "ash" || c.name == "coal").count(), 2, "filled, not added beside");
    let g = zd_commands::table_grid::grid_with(&t, &zd_commands::table_grid::GridAsk { columns: vec!["ash_t".into()], ..Default::default() }, other.project()).unwrap();
    assert!(matches!(g.rows[0].cells.as_slice(), [Some(zd_commands::table_grid::Cell::Number(x))] if (x - 80.0).abs() < 1e-9), "200 t at 10 % and 400 t at 15 %: {:?}", g.rows[0].cells);
}
