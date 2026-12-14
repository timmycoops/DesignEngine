//! Writes a small synthetic project as the build of file version 4 held it (PR #395, commit 32beeea), before levels
//! came from one place (decision 0129, workstream 3): tables whose levels' default words are in a `levels` attribute,
//! and tables with rows that were told no levels. Run once, by that build's own writer, to make the files the step
//! from version 4 is tested on.
//!
//! - `Flow`: a dataflow whose levels are pit (default `West`), strip, block and seam.
//! - `Reserves`: a table a reserves run made, of case Base. Its levels are pit, strip, block and seam, and its
//!   `levels` attribute says `pit=West;strip;block;seam`. Strip 1 block B1 holds seam U (1,000 m3) and L (500 m3);
//!   strip 2 block B1 holds seam U (2,000 m3).
//! - `Taken in`: a table taken in with `Flow` and never run: its solids input, the dataflow as its step, the same
//!   `levels` attribute, and no columns or levels.
//! - `Summary`: a table a script wrote, told no levels: strip and seam written, a comment entered, tonnes.
//! - `LOM events`: a schedule's event log, told no levels: who (Unit), what (Process) and where (strip, block) before
//!   its first quantity, then when and why.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;
use zd_core::{AttrValue, Attributes, Body, Change, Dataflow, ObjectId, Project, ReservesStep, RunId, RunStep, SolidsIn, Table, TableIn};
use zd_io::{ProjectStore, Snapshot, ZdpStore};

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder to write into"));
    std::fs::create_dir_all(&out).unwrap();
    let flow: Dataflow = serde_json::from_value(json!({
        "levels": [{ "attribute": "pit", "default": "West" }, { "attribute": "strip" }, { "attribute": "block" }, { "attribute": "seam" }],
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" }
        ],
        "steps": [{ "step": "initialise" }]
    }))
    .expect("the dataflow");
    flow.check().expect("the dataflow holds together");
    let words = |name: &str, v: &[&str]| json!({ "name": name, "kind": "text", "values": v.iter().map(|w| if w.is_empty() { serde_json::Value::Null } else { json!(w) }).collect::<Vec<_>>() });
    let numbers = |name: &str, unit: &str, v: &[Option<f64>]| json!({ "name": name, "unit": unit, "kind": "number", "rule": { "by": "sum" }, "values": v });
    let entered = |mut column: serde_json::Value| {
        column["made"] = json!("entered");
        column
    };
    let reserves: Table = serde_json::from_value(json!({
        "columns": [
            words("case", &["Base", "Base", "Base"]),
            words("pit", &["West", "West", "West"]),
            words("strip", &["1", "1", "2"]),
            words("block", &["B1", "B1", "B1"]),
            words("seam", &["U", "L", "U"]),
            numbers("ROM\\Coal\\volume", "m3", &[Some(1_000.0), Some(500.0), Some(2_000.0)])
        ],
        "levels": [
            { "name": "pit", "positions": ["West"] },
            { "name": "strip", "positions": ["1", "2"] },
            { "name": "block", "positions": ["B1"] },
            { "name": "seam", "positions": ["U", "L"] }
        ]
    }))
    .expect("the reserves table");
    let flow_id = ObjectId::new();
    let mut taken = Table::default();
    taken.inputs.push(TableIn::Solids(SolidsIn::default()));
    taken.steps.push(RunStep::Reserves(ReservesStep { dataflow: flow_id, add_ons: None, tables: None, model: None, stack: vec!["U".into(), "L".into()], parameters: None, sources: BTreeMap::new() }));
    let summary: Table = serde_json::from_value(json!({
        "columns": [
            words("strip", &["2", "10", "2"]),
            words("seam", &["U", "U", "L"]),
            entered(words("comment", &["", "check", ""])),
            numbers("Insitu\\tonnes", "t", &[Some(1.0), Some(2.0), Some(3.0)])
        ]
    }))
    .expect("the script's table");
    let events: Table = serde_json::from_value(json!({
        "columns": [
            words("Unit", &["EX1", "EX1", "EX2"]),
            words("Process", &["Coal dig", "Waste dig", "Coal dig"]),
            words("strip", &["1", "1", "2"]),
            words("block", &["B1", "B1", "B1"]),
            numbers("Done\\Coal dig", "t", &[Some(1_400.0), None, Some(2_800.0)]),
            numbers("Done\\Waste dig", "bcm", &[None, Some(9_000.0), None]),
            words("Start", &["2027-01-01 06:00", "2027-01-02 06:00", "2027-01-01 06:00"]),
            words("Finish", &["2027-01-02 06:00", "2027-01-05 18:00", "2027-01-03 06:00"]),
            words("Why", &["first", "after Coal dig on 1 › B1 (process order)", "first"])
        ]
    }))
    .expect("the event log");
    let text = |pairs: &[(&str, &str)]| -> Attributes { pairs.iter().map(|(k, v)| (k.to_string(), AttrValue::Text(v.to_string()))).collect() };
    let levels = "pit=West;strip;block;seam";
    let create = |name: &str, attributes: Attributes, body: Body| Change::Create { name: name.into(), layer: "results".into(), attributes, body };
    let mut project = Project::new();
    project
        .apply(
            RunId::new(),
            vec![
                Change::CreateAs { id: flow_id, name: "Flow".into(), layer: "results".into(), attributes: Attributes::new(), body: Body::Dataflow(Arc::new(flow)) },
                create("Reserves", text(&[("levels", levels), ("case", "Base")]), Body::Table(Arc::new(reserves))),
                create("Taken in", text(&[("levels", levels)]), Body::Table(Arc::new(taken))),
                create("Summary", Attributes::new(), Body::Table(Arc::new(summary))),
                create("LOM events", text(&[("schedule", "LOM"), ("schedule table", "events")]), Body::Table(Arc::new(events))),
            ],
        )
        .unwrap();
    let file = out.join("levels-version-4.zdp");
    let _ = std::fs::remove_file(&file);
    ZdpStore::create(&file).save(&Snapshot::of(&project), "[]", true).unwrap();
    let folder = out.join("levels-version-4-folder");
    let _ = std::fs::remove_dir_all(&folder);
    ProjectStore::create(&folder).unwrap().save(&project, "[]").unwrap();
    println!("wrote {} and {}", file.display(), folder.display());
}
