//! Writes a small synthetic project as the build of file version 3 held it (PR #394, commit 28e33aa), before the one
//! rule vocabulary (decision 0129, workstream 2): a dataflow whose fields say how they add up under `add_up`, a
//! workflow with a step that saves that dataflow, and a reserves table whose thickness, area, length, width and dip
//! have no rule and are totalled by block because of their names. Run once, by that build's own writer, to make the
//! file the step from version 3 is tested on.
//!
//! The table is one strip: block B10 with seam U on benches 110 and 100 (3 m and 2 m over 1,000 m2) and seam L (1.5 m
//! over 1,200 m2), 100 m long, 50 m wide, dipping 4 degrees; block B2 with seam U (4 m over 3,000 m2), 120 m long,
//! 30 m wide, dipping 8 degrees. Each row's volume is its thickness times its area.

use std::sync::Arc;

use serde_json::json;
use zd_core::{Attributes, Body, Change, Dataflow, Project, RunId, Table, Workflow};
use zd_io::{ProjectStore, Snapshot, ZdpStore};

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder to write into"));
    std::fs::create_dir_all(&out).unwrap();
    let dataflow = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "add_up": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "add_up": { "by": "sum" }, "from": "thickness" },
            { "name": "area", "kind": "area", "add_up": { "by": "max" }, "from": "plan_area" },
            { "name": "length", "kind": "length", "add_up": { "by": "max" }, "from": "attribute", "attribute": "length" },
            { "name": "width", "kind": "length", "add_up": { "by": "max" }, "from": "attribute", "attribute": "width" },
            { "name": "dip", "kind": "other", "add_up": { "by": "max" }, "from": "attribute", "attribute": "dip" },
            { "name": "rd", "kind": "density", "add_up": { "by": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "add_up": { "by": "mass", "density": "rd" }, "from": "attribute", "attribute": "ash" },
            { "name": "ash_cutoff", "kind": "setting", "add_up": { "by": "min" }, "from": "parameter", "column": "ash_cutoff" },
            { "name": "min_parting", "kind": "setting", "add_up": { "by": "max" }, "from": "parameter", "column": "min_parting" }
        ],
        "steps": [{ "step": "initialise" }]
    });
    let flow: Dataflow = serde_json::from_value(dataflow.clone()).expect("the dataflow");
    flow.check().expect("the dataflow holds together");
    let workflow: Workflow = serde_json::from_value(json!({
        "steps": [
            { "id": 1, "note": "The site's fields", "action": { "kind": "command", "command": "dataflow.save", "settings": { "name": "Flow", "content": dataflow }, "inputs": {} } },
            { "id": 2, "action": { "kind": "pause" } }
        ]
    }))
    .expect("the workflow");
    let words = |name: &str, v: [&str; 4]| json!({ "name": name, "kind": "text", "values": v });
    let numbers = |name: &str, unit: &str, v: [f64; 4]| json!({ "name": name, "unit": unit, "kind": "number", "values": v });
    let with = |mut column: serde_json::Value, key: &str, value: serde_json::Value| {
        column[key] = value;
        column
    };
    let table: Table = serde_json::from_value(json!({
        "columns": [
            words("case", ["Base", "Base", "Base", "Base"]),
            words("strip", ["1", "1", "1", "1"]),
            words("block", ["B10", "B10", "B10", "B2"]),
            words("seam", ["U", "U", "L", "U"]),
            words("bench", ["110", "100", "", ""]),
            with(numbers("ROM\\Coal\\volume", "m3", [3_000.0, 2_000.0, 1_800.0, 12_000.0]), "rule", json!({ "by": "sum" })),
            numbers("ROM\\Coal\\thickness", "m", [3.0, 2.0, 1.5, 4.0]),
            numbers("ROM\\Coal\\area", "m2", [1_000.0, 1_000.0, 1_200.0, 3_000.0]),
            numbers("ROM\\Coal\\length", "m", [100.0, 100.0, 100.0, 120.0]),
            numbers("ROM\\Coal\\width", "m", [50.0, 50.0, 50.0, 30.0]),
            numbers("ROM\\Coal\\dip", "deg", [4.0, 4.0, 4.0, 8.0]),
            with(numbers("ROM\\Coal\\rd", "t/m3", [1.4, 1.4, 1.5, 1.6]), "rule", json!({ "by": "weighted_by", "field": "volume" })),
            with(numbers("dip", "deg", [4.0, 4.0, 4.0, 8.0]), "made", json!("entered")),
            with(numbers("ROM\\Coal\\reach", "m", [10.0, 10.0, 10.0, 20.0]), "made", json!("entered"))
        ],
        "levels": [
            { "name": "strip", "positions": ["1"] },
            { "name": "block", "positions": ["B2", "B10"] },
            { "name": "seam", "positions": ["U", "L"] },
            { "name": "bench", "positions": ["110", "100"] }
        ]
    }))
    .expect("the table");
    let create = |name: &str, body: Body| Change::Create { name: name.into(), layer: "results".into(), attributes: Attributes::new(), body };
    let mut project = Project::new();
    project
        .apply(RunId::new(), vec![create("Flow", Body::Dataflow(Arc::new(flow))), create("Pit", Body::Workflow(Arc::new(workflow))), create("Reserves", Body::Table(Arc::new(table)))])
        .unwrap();
    let file = out.join("rules-version-3.zdp");
    let _ = std::fs::remove_file(&file);
    ZdpStore::create(&file).save(&Snapshot::of(&project), "[]", true).unwrap();
    let folder = out.join("rules-version-3-folder");
    let _ = std::fs::remove_dir_all(&folder);
    ProjectStore::create(&folder).unwrap().save(&project, "[]").unwrap();
    println!("wrote {} and {}", file.display(), folder.display());
}
