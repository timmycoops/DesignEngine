//! Writes a small synthetic project as the build of file version 5 held it (PR #396, commit a472442), with reserves
//! tables that hold no setup, as a table made before tables kept one did (decision 0103): what filled each was worked
//! out from the run log each time it was asked for. Run once, by that build's own commands and writer, to make the
//! files the step from version 5 is tested on (decision 0129, workstream 4), and to keep what that build's own reader
//! made of each table's settings (`setup-version-5-read.json`), which the step must give again.
//!
//! The runs are real: strip 3's blocks B1 and B2 on the layer `blocks` (nine solids, each 100 m by 50 m), a dataflow
//! `Flow` of two steps, and
//!
//! - `Reserves`: every block, run under a stack; then a comment entered on its first row, so the run its revision
//!   came from is the entering, not the reserves run.
//! - `Reserves B1`: B1's four solids only, so its blocks are not every solid on their layer.
//! - `Trial`: a third run, undone: its table is not in the project, its run still in the log.
//! - `Reserves kept`: every block again, its setup left as the run wrote it.
//!
//! The project is then written again with `Reserves` and `Reserves B1` holding no inputs and no steps, each object
//! under its own id, at its own revision and from the run that revision came from, beside the same run log. Its layers are made again by name,
//! so the setup `Reserves kept` holds picks the layer `blocks` of the project written.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, ObjectId, Project};
use zd_io::{ProjectStore, Snapshot, ZdpStore};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;
const STACK: [&str; 5] = ["OB", "U", "U-L", "L", "below L"];

/// Writes attributes onto an object, as a design tool would.
struct Tag;

#[derive(Debug, Serialize, Deserialize)]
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

/// Strip 3's blocks: B1 at x 0 (OB 10 m, U 4 m, U-L 1 m, L 3 m) and B2 at x 100 (the same, its U in two 2 m benches).
fn blocks(s: &mut Session) -> (Vec<ObjectId>, Vec<ObjectId>) {
    let (mut all, mut b1) = (Vec::new(), Vec::new());
    for (b, x) in [("B1", 0.0), ("B2", 100.0)] {
        let tag = |mut a: serde_json::Value| {
            a["strip"] = json!(3.0);
            a["block"] = json!(b);
            a
        };
        let mut ids = vec![box_solid(s, &format!("3_{b}_OB"), x, (20.0, 30.0), tag(json!({ "horizon": "OB", "material": "waste", "seam": "U" })))];
        if b == "B1" {
            ids.push(box_solid(s, &format!("3_{b}_U"), x, (16.0, 20.0), tag(json!({ "horizon": "U", "material": "coal", "seam": "U", "rd": 1.4, "ash": 10.0 }))));
        } else {
            for (floor, rd) in [(18.0, 1.4), (16.0, 1.6)] {
                let a = tag(json!({ "horizon": "U", "material": "coal", "seam": "U", "rd": rd, "ash": 10.0, "bench": floor, "bench_floor": floor, "bench_top": floor + 2.0 }));
                ids.push(box_solid(s, &format!("3_{b}_U_{floor}"), x, (floor, floor + 2.0), a));
            }
        }
        ids.push(box_solid(s, &format!("3_{b}_U-L"), x, (15.0, 16.0), tag(json!({ "horizon": "U-L", "material": "waste", "seam": "L" }))));
        ids.push(box_solid(s, &format!("3_{b}_L"), x, (12.0, 15.0), tag(json!({ "horizon": "L", "material": "coal", "seam": "L", "rd": 1.5, "ash": 20.0 }))));
        if b == "B1" {
            b1 = ids.clone();
        }
        all.extend(ids);
    }
    (all, b1)
}

/// A dataflow of the usual fields and two steps, with its parameter table.
fn dataflow(s: &mut Session) -> ObjectId {
    let csv = "when material,when seam,rd (t/m3),ash_cutoff (%)\nwaste,,2.3,\n,,,35\n";
    let table = created(&s.run("parameters.save", json!({ "name": "assumptions", "csv": csv })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
            { "name": "ash_cutoff", "kind": "setting", "rule": { "by": "same", "total": "smallest" }, "from": "parameter", "column": "ash_cutoff" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "final" }],
        "parameters": [table],
    });
    let mut d: zd_core::Dataflow = serde_json::from_value(content).unwrap();
    zd_commands::builtin::with_starter_formulas(&mut d);
    created(&s.run("dataflow.save", json!({ "name": "Flow", "content": serde_json::to_value(d).unwrap() })).unwrap())[0]
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder to write into"));
    std::fs::create_dir_all(&out).unwrap();
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, Tag);
    let mut s = Session::new(registry);
    let (all, b1) = blocks(&mut s);
    let flow = dataflow(&mut s);
    let run = |s: &mut Session, name: &str, blocks: &[ObjectId]| created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": blocks, "stack": STACK, "layer": "reserves", "name": name })).unwrap())[0];
    let reserves = run(&mut s, "Reserves", &all);
    s.run("table.enter", json!({ "table": reserves, "column": "comment", "words": true, "cells": [{ "row": 0, "value": "checked" }] })).unwrap();
    let one = run(&mut s, "Reserves B1", &b1);
    run(&mut s, "Trial", &all);
    s.undo().expect("the trial undone");
    run(&mut s, "Reserves kept", &all);
    let log = serde_json::to_string(s.log()).unwrap();

    // The same objects, each under its own id and the run its revision came from; the two tables with no setup.
    let mut project = Project::new();
    for o in s.project().objects() {
        let body = match &o.body {
            Body::Table(t) if o.id == reserves || o.id == one => {
                let mut t = (**t).clone();
                t.inputs.clear();
                t.steps.clear();
                Body::Table(Arc::new(t))
            }
            // A setup kept picks its blocks by their layer: the layer of that name in the project written.
            Body::Table(t) => {
                let mut t = (**t).clone();
                if let Some(mut setup) = t.setup() {
                    for layer in &mut setup.blocks.layers {
                        let name = &s.project().layer(*layer).expect("the layer picked").name;
                        *layer = project.layer_named(name).expect("its solids are written first").id;
                    }
                    t.set_setup(setup);
                }
                Body::Table(Arc::new(t))
            }
            body => body.clone(),
        };
        let layer = s.project().layer(o.layer).expect("its layer").name.clone();
        project.apply(o.provenance, vec![Change::CreateAs { id: o.id, name: o.name.clone(), layer, attributes: o.attributes.clone(), body }]).unwrap();
        // At the revision it had, so what a run in the log read is still what the project holds.
        for base in 1..o.revision {
            project.apply(o.provenance, vec![Change::Revise { id: o.id, base, name: None, layer: None, attributes: Some(o.attributes.clone()), body: None }]).unwrap();
        }
    }
    let file = out.join("setup-version-5.zdp");
    let _ = std::fs::remove_file(&file);
    ZdpStore::create(&file).save(&Snapshot::of(&project), &log, true).unwrap();
    let folder = out.join("setup-version-5-folder");
    let _ = std::fs::remove_dir_all(&folder);
    ProjectStore::create(&folder).unwrap().save(&project, &log).unwrap();

    // What this build's own reader makes of each table's settings, from the file just written: the setup the run log
    // gives, and the blocks it picks.
    let opened = Session::open(&file).unwrap();
    let mut read = serde_json::Map::new();
    for name in ["Reserves", "Reserves B1", "Reserves kept"] {
        let o = opened.project().objects().find(|o| o.name == name).expect("the table");
        let Body::Table(t) = &o.body else { panic!("{name} is a table") };
        let setup = zd_commands::builtin::setup_of(opened.project(), opened.log(), o.id).unwrap();
        let picked = setup.blocks.resolve_in(opened.project().objects(), &zd_core::Ranges::of(t));
        read.insert(name.to_string(), json!({ "held": t.has_setup(), "setup": setup, "blocks": picked }));
    }
    std::fs::write(out.join("setup-version-5-read.json"), serde_json::to_string_pretty(&read).unwrap()).unwrap();
    println!("wrote {}, {} and what this build reads of them", file.display(), folder.display());
}
