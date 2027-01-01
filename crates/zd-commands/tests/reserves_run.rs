//! `reserves.run` through the registry (decision 0072, workstream 2b): a made-up strip of two blocks at mine coordinates,
//! 100 m by 50 m each, with known answers.
//!
//! | horizon | RL      | material | B1 m³  | B2                                  | RD            | ash |
//! |---------|---------|----------|--------|-------------------------------------|---------------|-----|
//! | OB      | 20 - 30 | waste    | 50,000 | 50,000                              | 2.3 (a row)   |     |
//! | U       | 16 - 20 | coal     | 20,000 | benches 18 and 16, 10,000 m³ each   | 1.4; 1.4, 1.6 | 10  |
//! | U-L     | 15 - 16 | waste    | 5,000  | 5,000                               | 2.3 (a row)   |     |
//! | L       | 12 - 15 | coal     | 15,000 | 15,000                              | 1.5           | 20  |
//!
//! Since decision 0074 the results are a reserves table: a row a leaf (case, pit, strip, block, seam, bench), the waste
//! above a seam on the seam's leaf (OB on U's, U-L on L's), and a column a field under its folder, `Insitu\Coal\volume`.
//! B1 has two leaves, U and L; B2 four, U unbenched (holding OB), U's benches 18 and 16, and L.

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::builtin::{RunReservesParams, StepKind, Unsaved, column_trace, rerun_params, reserves_preview, table_column, units_at_step};
use zd_commands::{Code, Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session, Severity};
use zd_core::{Attributes, Body, Change, ChangeKind, ColumnValues, ObjectId, Table};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;

/// Volumes from Manifold-free boxes add exactly; shares and averages to this, relative.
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

/// The strip's blocks, B1 at x 0 and B2 at x 100; `case` tags each when given.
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
    }
    ids
}

fn dataflow(s: &mut Session, steps: &[&str]) -> ObjectId {
    let steps: Vec<serde_json::Value> = steps.iter().map(|s| json!({ "step": s })).collect();
    flow(s, json!(steps), "when material,when seam,rd (t/m3),ash_cutoff (%)\nwaste,,2.3,\n,,,35\n")
}

/// A dataflow of the usual fields, these steps (with any settings) and a parameter table from this CSV.
fn flow(s: &mut Session, steps: serde_json::Value, csv: &str) -> ObjectId {
    let table = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": csv })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "length", "kind": "length", "rule": { "by": "block", "total": "own" }, "from": "attribute", "attribute": "length" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
            { "name": "ash_cutoff", "kind": "setting", "rule": { "by": "same", "total": "smallest" }, "from": "parameter", "column": "ash_cutoff" },
        ],
        "steps": steps,
        "parameters": [table],
    });
    created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0]
}

/// A dataflow's content given the starter formulas after `initialise`, as `dataflow_starter` gives them (decision 0077,
/// 7c): limits and defaults, size filled in, and the densities where it has moistures.
fn starter(content: serde_json::Value) -> serde_json::Value {
    let mut d: zd_core::Dataflow = serde_json::from_value(content).unwrap();
    zd_commands::builtin::with_starter_formulas(&mut d);
    serde_json::to_value(d).unwrap()
}

/// A parameter table's name not yet taken in the project (Table setup plan, decision 4: one name, one table): `base`, else
/// `base 2`, `base 3`.
fn free_name(project: &zd_core::Project, base: &str) -> String {
    let taken = |n: &str| project.objects().any(|o| o.name == n);
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|k| format!("{base} {k}")).find(|n| !taken(n)).expect("a free name")
}

fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, Tag);
    Session::new(registry)
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    (**t).clone()
}

fn texts(t: &Table, name: &str) -> Vec<Option<String>> {
    let ColumnValues::Text(v) = &t.column(name).unwrap().values else { panic!("words") };
    v.clone()
}

fn numbers(t: &Table, name: &str) -> Vec<Option<f64>> {
    let ColumnValues::Number(v) = &t.column(name).unwrap().values else { panic!("numbers") };
    v.clone()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE * b.abs().max(1.0)
}

/// The leaf of a block, seam and bench.
fn leaf(t: &Table, block: &str, seam: &str, bench: Option<&str>) -> usize {
    let (blocks, seams, benches) = (texts(t, "block"), texts(t, "seam"), texts(t, "bench"));
    (0..t.rows()).find(|&i| blocks[i].as_deref() == Some(block) && seams[i].as_deref() == Some(seam) && benches[i].as_deref() == bench).expect("a leaf")
}

/// A field's value on a leaf, by its folder path; none where the leaf has none or no leaf has the column.
fn value(t: &Table, at: usize, path: &str) -> Option<f64> {
    t.column(path).and_then(|c| match &c.values {
        ColumnValues::Number(v) => v[at],
        _ => None,
    })
}

/// A column summed over every leaf.
fn total(t: &Table, path: &str) -> f64 {
    t.column(path).map_or(0.0, |c| match &c.values {
        ColumnValues::Number(v) => v.iter().flatten().sum(),
        _ => 0.0,
    })
}

const COAL: &str = "Insitu\\Coal";
const WASTE: &str = "Insitu\\Waste";

fn at(folder: &str, field: &str) -> String {
    format!("{folder}\\{field}")
}

#[test]
fn each_block_s_horizons_and_benches_are_written_in_situ_with_their_own_values() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    println!("{}", record.messages.join("\n"));
    let made = created(&record);
    assert_eq!(made.len(), 1, "one table, Base");
    assert_eq!(s.project().object(made[0]).unwrap().name, "Reserves Base");
    let t = table(&s, made[0]);
    assert_eq!(t.rows(), 6, "B1's U and L; B2's U, its benches 18 and 16, and L");
    assert!(record.messages[0].starts_with("2 of 2 blocks ran through initialise, fill_size, limits, in_situ, join_benches; 180000.0 m3 in"), "{}", record.messages[0]);
    assert_eq!(record.messages[1], "Reserves Base: 2 blocks, 6 leaves");
    let levels: Vec<&str> = t.columns.iter().take(6).map(|c| c.name.as_str()).collect();
    assert_eq!(levels, ["case", "pit", "strip", "block", "seam", "bench"], "the default levels");
    assert_eq!(texts(&t, "pit")[0].as_deref(), Some("Pit"), "no pit attribute: the level's default");

    // B1's U leaf: its coal and the overburden above it, side by side.
    let u = leaf(&t, "B1", "U", None);
    let coal = |f: &str| value(&t, u, &at(COAL, f)).unwrap();
    assert!(close(coal("volume"), 20_000.0) && close(coal("thickness"), 4.0) && close(coal("area"), 5_000.0));
    assert!(close(coal("rd"), 1.4) && close(coal("tonnes"), 28_000.0) && close(coal("ash"), 10.0) && close(coal("ash_cutoff"), 35.0));
    assert!(close(value(&t, u, &at(WASTE, "volume")).unwrap(), 50_000.0) && close(value(&t, u, &at(WASTE, "tonnes")).unwrap(), 115_000.0));
    assert!(close(value(&t, u, &at(WASTE, "rd")).unwrap(), 2.3), "waste RD from the parameter row");
    assert!(t.column(&at(WASTE, "ash")).is_none(), "no waste has an ash, so no column");

    // B2's U benches, each with its own RD and tonnes: in situ comes before the join. B2's OB on U unbenched.
    let (top, bottom, unbenched) = (leaf(&t, "B2", "U", Some("18")), leaf(&t, "B2", "U", Some("16")), leaf(&t, "B2", "U", None));
    assert!(unbenched < top && top < bottom, "top down");
    assert!(close(value(&t, top, &at(COAL, "volume")).unwrap(), 10_000.0) && close(value(&t, top, &at(COAL, "rd")).unwrap(), 1.4) && close(value(&t, top, &at(COAL, "tonnes")).unwrap(), 14_000.0));
    assert!(close(value(&t, bottom, &at(COAL, "tonnes")).unwrap(), 16_000.0) && value(&t, bottom, &at(WASTE, "volume")).is_none());
    assert!(close(value(&t, unbenched, &at(WASTE, "volume")).unwrap(), 50_000.0) && value(&t, unbenched, &at(COAL, "volume")).is_none());

    // Imported: each block as read; everything adds up to the blocks either way.
    assert!(close(total(&t, "Imported\\Coal\\volume"), 70_000.0) && close(total(&t, "Imported\\Waste\\volume"), 110_000.0));
    assert!(close(total(&t, &at(COAL, "volume")) + total(&t, &at(WASTE, "volume")), 180_000.0));
    let missing: Vec<&str> = record.notes.iter().filter(|n| n.code == Some(Code::ReservesValueMissing)).map(|n| n.text.as_str()).collect();
    assert_eq!(missing, ["9 in situ pieces with no length: no block attribute or parameter row gave it", "4 in situ pieces with no ash: no block attribute or parameter row gave it"], "these blocks were never measured");
    assert!(record.notes.iter().all(|n| n.severity < Severity::Warning), "{:?}", record.notes);
    // How each column adds up goes with it, for any summary.
    assert_eq!(t.column(&at(COAL, "ash")).unwrap().rule, Some(zd_core::FieldRule::by_tonnes("rd")));
    assert_eq!(t.column(&at(COAL, "thickness")).unwrap().rule, Some(zd_core::FieldRule::stacked()), "a thickness is stacked down a block, not added across leaves");
}

/// The levels are the dataflow's: here pit, strip, block and seam, no bench, each block in pit West, so B2's U benches
/// share one leaf, 20,000 m³ at RD 1.5 by volume; a block with no strip and no default is left out, said.
#[test]
fn the_levels_set_the_columns_and_the_leaves() {
    let mut s = session();
    let mut ids = blocks(&mut s, None);
    ids.push(box_solid(&mut s, "stray", 300.0, (12.0, 15.0), json!({ "block": "B9", "horizon": "L", "material": "coal", "seam": "L", "rd": 1.5 })));
    let table_id = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": "when material,rd (t/m3),underburden_thickness (m)\nwaste,2.3,\n,,0\n" })).unwrap())[0];
    let content = json!({
        "levels": [{ "attribute": "pit", "default": "West" }, { "attribute": "strip" }, { "attribute": "block" }, { "attribute": "seam" }],
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "in_situ" }],
        "parameters": [table_id],
    });
    let flow = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0];
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let levels: Vec<&str> = t.columns.iter().take(5).map(|c| c.name.as_str()).collect();
    assert_eq!(levels, ["case", "pit", "strip", "block", "seam"]);
    assert_eq!(t.rows(), 4, "B1 and B2, U and L each");
    assert!(texts(&t, "pit").iter().all(|p| p.as_deref() == Some("West")));
    let blocks = texts(&t, "block");
    let u2 = (0..t.rows()).find(|&i| blocks[i].as_deref() == Some("B2") && texts(&t, "seam")[i].as_deref() == Some("U")).unwrap();
    assert!(close(value(&t, u2, &at(COAL, "volume")).unwrap(), 20_000.0) && close(value(&t, u2, &at(COAL, "rd")).unwrap(), 1.5));
    let stopped: Vec<&str> = record.notes.iter().filter(|n| n.code == Some(Code::ReservesBlockStopped)).map(|n| n.text.as_str()).collect();
    assert_eq!(stopped, ["1 solid with no strip and no default for it left out: stray"]);
    assert_eq!(texts(&t, "Summary\\Audit\\left out")[0].as_deref(), Some("1 solid not placed on the levels"), "kept on the table");
}

#[test]
fn a_step_s_own_rows_are_read_first_and_cases_get_a_table_each() {
    let mut s = session();
    let mut ids = blocks(&mut s, None);
    ids.extend(blocks(&mut s, Some("50m")));
    let flow = dataflow(&mut s, &["initialise", "in_situ"]);
    let own = json!({ "filters": ["seam"], "columns": [{ "name": "ash_cutoff", "unit": "%" }], "rows": [{ "when": { "seam": "U" }, "values": { "ash_cutoff": 30.0 } }] });
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "parameters": own })).unwrap();
    let made = created(&record);
    let names: Vec<String> = made.iter().map(|&id| s.project().object(id).unwrap().name.clone()).collect();
    assert_eq!(names, ["Reserves 50m", "Reserves Base"]);
    let t = table(&s, made[1]);
    assert!(close(value(&t, leaf(&t, "B1", "U", None), &at(COAL, "ash_cutoff")).unwrap(), 30.0), "the step's row for U");
    assert!(close(value(&t, leaf(&t, "B1", "L", None), &at(COAL, "ash_cutoff")).unwrap(), 35.0), "the dataflow's table for L");
    assert_eq!(texts(&table(&s, made[0]), "case")[0].as_deref(), Some("50m"));
}

#[test]
fn a_block_that_can_t_run_is_left_out_with_why_and_the_rest_go_on() {
    let mut s = session();
    let mut ids = blocks(&mut s, None);
    // A horizon the stack doesn't have, in B1.
    ids.push(box_solid(&mut s, "3_B1_X", 0.0, (10.0, 12.0), json!({ "strip": 3.0, "block": "B1", "horizon": "X", "material": "waste" })));
    let flow = dataflow(&mut s, &["initialise", "in_situ"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    assert!(record.messages[0].starts_with("1 of 2 blocks ran"), "{}", record.messages[0]);
    let stopped: Vec<&str> = record.notes.iter().filter(|n| n.code == Some(Code::ReservesBlockStopped)).map(|n| n.text.as_str()).collect();
    assert_eq!(stopped, ["1 block left out: 3_B1_X: its horizon 'X' isn't in the stack (OB, U, U-L, L, below L)"]);
    let t = table(&s, created(&record)[0]);
    assert!(texts(&t, "block").iter().all(|b| b.as_deref() == Some("B2")));
    // The note goes with the run; the table says it too, on every row, for whoever reads it later.
    assert!(texts(&t, "Summary\\Audit\\left out").iter().all(|w| w.as_deref() == Some("1 of 2 blocks left out")));
}

#[test]
fn a_table_run_again_with_no_block_running_says_why() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ"]);
    let run = |s: &mut Session, more: serde_json::Value| {
        let mut p = json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        s.run("reserves.run", p)
    };
    let made = created(&run(&mut s, json!({})).unwrap())[0];
    let before = table(&s, made);
    // Benches named with no floor to put them in order: a solid of each block, so neither runs.
    let cells: Vec<_> = [ids[0], ids[4]].iter().map(|id| json!({ "object": id, "attribute": "bench", "value": 20.0 })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    let e = run(&mut s, json!({ "table": made })).unwrap_err().to_string();
    assert!(e.contains("ran, so nothing was run again: 2 blocks left out: ") && e.contains("has a bench, 20, but no bench_floor to put it in order"), "{e}");
    assert_eq!(table(&s, made), before, "refused, the table is as it was");
}

#[test]
fn a_step_this_build_doesn_t_have_or_no_stack_is_refused() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "product"]);
    let err = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap_err();
    assert!(err.to_string().contains("names a step product, which this build doesn't have; it has initialise, in_situ, join_benches, working_sections, rom, final"), "{err}");
    let flow = dataflow(&mut s, &["initialise"]);
    let err = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "layer": "reserves" })).unwrap_err();
    assert!(err.to_string().contains("no stack order"), "{err}");
}

#[test]
fn the_preview_shows_a_block_s_column_after_each_step() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let project = s.project();
    let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
    let path = ["Pit".to_string(), "3".to_string(), "B2".to_string()];
    let views = reserves_preview(&get, &p, "Base", &path).unwrap();
    let steps: Vec<&str> = views.iter().map(|v| v.step.as_str()).collect();
    assert_eq!(steps, ["as input", "initialise", "fill_size", "limits", "in_situ", "join_benches"], "the starter formulas after initialise");
    let horizons = |i: usize| views[i].units.iter().map(|u| u.horizon.clone()).collect::<Vec<_>>();
    assert_eq!(horizons(1), ["OB", "U", "U", "U-L", "L", "underburden"], "sorted, U's benches together, underburden below L");
    assert_eq!(horizons(5), ["OB", "U", "U-L", "L", "underburden"], "U's benches joined");
    let u = &views[5].units[1];
    assert_eq!(u.joined, [("18".to_string(), 0.5), ("16".to_string(), 0.5)]);
    assert!(close(u.values["rd"], 1.5) && close(u.values["volume"], 20_000.0));
}

/// Open its column (decision 0075, 5b): a bench of a reserves table opens its block's column, run again with the table's
/// own run's settings from the log. B2's units keep their ids through the steps but for U's two benches, which
/// `join_benches` takes away and makes one new unit of, and the underburden `initialise` adds; each step says what it
/// did to this column alone. A strip is above a column and refused; a block revised since is named as changed.
#[test]
fn a_table_s_bench_opens_its_block_s_column_step_by_step() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let params = json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" });
    let record = s.run("reserves.run", params.clone()).unwrap();
    let id = created(&record)[0];
    let node: Vec<String> = ["Pit", "3", "B2", "U", "18"].map(String::from).to_vec();
    let opened = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
    assert_eq!(opened.column, ["Pit", "3", "B2"]);
    assert_eq!((opened.case.as_str(), opened.dataflow.as_str()), ("Base", "Reserves"));
    assert_eq!(opened.dataflow_id, flow, "the saved dataflow, where its formulas are edited");
    assert!(opened.changed.is_empty(), "{:?}", opened.changed);
    // Its inputs (decision 0084): B2's five block solids top down, and the run's own stack, no seam model.
    assert_eq!(opened.blocks, ["3_B2_OB", "3_B2_U_18", "3_B2_U_16", "3_B2_U-L", "3_B2_L"]);
    assert_eq!((opened.model.as_deref(), opened.horizons), (None, STACK.len()));

    // The same column as the preview gives, step for step.
    let p: RunReservesParams = serde_json::from_value(params).unwrap();
    let project = s.project();
    let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
    let preview = reserves_preview(&get, &p, "Base", &opened.column).unwrap();
    let steps: Vec<&str> = opened.steps.iter().map(|v| v.step.as_str()).collect();
    assert_eq!(steps, ["as input", "initialise", "fill_size", "limits", "in_situ", "join_benches"]);
    for (a, b) in opened.steps.iter().zip(&preview) {
        assert_eq!(a.units.len(), b.units.len());
        for (u, w) in a.units.iter().zip(&b.units) {
            assert_eq!((u.id, &u.horizon, &u.bench), (w.id, &w.horizon, &w.bench));
            assert!(u.values.iter().all(|(k, v)| v.to_bits() == w.values[k].to_bits() || (v.is_nan() && w.values[k].is_nan())), "{k:?}", k = a.step);
        }
    }

    // Ids: input OB, U 18, U 16, U-L, L; underburden new at initialise; U's benches gone at join_benches, one new U.
    let ids_at = |i: usize| opened.steps[i].units.iter().map(|u| (u.id, u.horizon.clone(), u.bench.clone())).collect::<Vec<_>>();
    let input = ids_at(0);
    assert_eq!(input.iter().map(|(_, h, b)| format!("{h} {}", b.clone().unwrap_or_default())).collect::<Vec<_>>(), ["OB ", "U 18", "U 16", "U-L ", "L "]);
    let initialised = ids_at(1);
    assert_eq!(&initialised[..5], &input[..], "initialise keeps every unit, in order");
    assert!(initialised[5].1 == "underburden" && !input.iter().any(|(id, ..)| *id == initialised[5].0), "the underburden is a new unit");
    let joined = ids_at(5);
    let kept: Vec<u32> = [0, 3, 4].map(|i| input[i].0).to_vec();
    assert_eq!(joined.iter().filter(|(id, ..)| kept.contains(id)).count(), 3, "OB, U-L and L keep their ids");
    assert!(!joined.iter().any(|(id, ..)| *id == input[1].0 || *id == input[2].0), "U's benches are gone after the join");
    let u = &opened.steps[5].units[1];
    assert!(!input.iter().any(|(id, ..)| *id == u.id) && u.joined == [("18".to_string(), 0.5), ("16".to_string(), 0.5)]);
    assert!(close(u.values["volume"], 20_000.0) && close(u.values["rd"], 1.5));

    // What each step said, of this column only: one underburden of 5,000 m² x 10 m.
    assert!(opened.steps[0].said.is_empty() && opened.steps[5].said.is_empty(), "{:?}", opened.steps[0].said);
    assert_eq!(opened.steps[1].said, ["1 unit underburden added below the last coal, out of model, 50000.0 m3"]);

    // A strip is above a column.
    let err = table_column(s.project(), s.log(), id, &["Pit".to_string(), "3".to_string()], &Unsaved::default()).unwrap_err();
    assert!(err.to_string().contains("pick a pit, strip, block or below it"), "{err}");

    // A block revised since the table was made is named, and the column runs on it as it is now.
    let l = ids[ids.len() - 1];
    s.run("test.tag", json!({ "object": l, "attributes": { "ash": 25.0 } })).unwrap();
    let opened = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
    assert_eq!(opened.changed, ["3_B2_L"]);
    let l_unit = opened.steps[0].units.iter().find(|u| u.horizon == "L").unwrap();
    assert!(close(l_unit.values["ash"], 25.0));
}

// Decision 0073, workstream 3a: small volumes, initialise's checks, underburden and quality defaults.

const STEPS_3A: [&str; 3] = ["small_volumes", "initialise", "in_situ"];

fn notes_of(record: &RunRecord, code: Code) -> Vec<String> {
    record.notes.iter().filter(|n| n.code == Some(code)).map(|n| n.text.clone()).collect()
}

/// Waste under 6,000 m³ is a small volume: each block's U-L (5,000 m³) is set aside and written as such, never in situ.
/// The step's setting names the parameter column: here `smallest`, a site's own name.
#[test]
fn small_volumes_are_set_aside_and_written_never_dropped() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let steps = json!([{ "step": "small_volumes", "settings": { "min_volume": "smallest" } }, { "step": "initialise" }, { "step": "in_situ" }]);
    let flow = flow(&mut s, steps, "when material,rd (t/m3),smallest (m3),underburden_thickness (m)
waste,2.3,6000,
,,,0
");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    for block in ["B1", "B2"] {
        let l = leaf(&t, block, "L", None);
        assert!(close(value(&t, l, "Small volume\\Waste\\volume").unwrap(), 5_000.0), "U-L on L's leaf as a small volume");
        assert!(value(&t, l, &at(WASTE, "volume")).is_none(), "and not in situ");
    }
    let written = total(&t, &at(COAL, "volume")) + total(&t, &at(WASTE, "volume")) + total(&t, "Small volume\\Waste\\volume");
    assert!(close(written, 180_000.0), "every block written once, in situ or as a small volume");
    assert_eq!(notes_of(&record, Code::ReservesSmallVolume), ["2 units set aside as small volumes, 10000.0 m3"]);
}

/// Each column's last unit is L coal, so 10 m of underburden goes under it, 5,000 m² x 10 m = 50,000 m³ a block, out of
/// the model: never written, not in the balance. 0 m turns it off; real waste below L means none is added.
#[test]
fn underburden_goes_below_the_last_coal_out_of_the_model() {
    let mut s = session();
    let mut ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &STEPS_3A);
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let project = s.project();
    let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
    let views = reserves_preview(&get, &p, "Base", &["Pit".to_string(), "3".to_string(), "B1".to_string()]).unwrap();
    let ub = views[2].units.last().unwrap();
    assert_eq!((ub.horizon.as_str(), ub.material.as_str()), ("underburden", "waste"));
    assert!(close(ub.values["volume"], 50_000.0) && close(ub.values["thickness"], 10.0) && close(ub.values["rd"], 2.3), "{:?}", ub.values);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    assert_eq!(notes_of(&record, Code::ReservesUnderburden), ["2 units underburden added below the last coal, out of model, 100000.0 m3"]);
    assert!(record.messages[0].contains("180000.0 m3 in, every column balanced to 0.0e0"), "{}", record.messages[0]);
    let t = table(&s, created(&record)[0]);
    assert!(close(total(&t, &at(COAL, "volume")) + total(&t, &at(WASTE, "volume")), 180_000.0), "the underburden never written");
    assert_eq!(t.rows(), 6);

    // Real waste below L in B1: none added there.
    ids.push(box_solid(&mut s, "3_B1_below L", 0.0, (5.0, 12.0), json!({ "strip": 3.0, "block": "B1", "horizon": "below L", "material": "waste" })));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    assert_eq!(notes_of(&record, Code::ReservesUnderburden), ["1 unit underburden added below the last coal, out of model, 50000.0 m3"]);
}

/// Ash limits 5 to 10 % and a default of 12 % for coal, 60 % for waste: L's 20 % is outside and takes 12; U's 10 % is
/// on the limit and stays, limits being inclusive; waste takes 60 outright. Coal thicker than 3.5 m is named.
#[test]
fn qualities_take_their_limits_and_defaults_and_sizes_are_checked() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let csv = "when material,rd (t/m3),ash_min (%),ash_max (%),ash_default (%),max_thickness (m)
waste,2.3,,,60,
coal,,5,10,12,3.5
";
    let flow = flow(&mut s, json!(STEPS_3A.map(|s| json!({ "step": s }))), csv);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    assert!(close(value(&t, leaf(&t, "B1", "L", None), &at(COAL, "ash")).unwrap(), 12.0), "outside its limits");
    assert!(close(value(&t, leaf(&t, "B1", "U", None), &at(COAL, "ash")).unwrap(), 10.0), "on its limit, kept");
    assert!(close(value(&t, leaf(&t, "B1", "U", None), &at(WASTE, "ash")).unwrap(), 60.0), "waste takes its default");
    // Said by the starter's limits formula (decision 0077, 7c), as the Rust said it before.
    let mut said = notes_of(&record, Code::ReservesFormulaSaid);
    said.sort();
    assert_eq!(said, ["2 units printed by limits: ash: coal outside its limits given its default, 30000.0 m3", "6 units printed by limits: ash: waste given its default, 210000.0 m3"], "the underburden too, as Spry");
    assert_eq!(notes_of(&record, Code::ReservesOutOfRange), ["1 block thicker than max_thickness: 3_B1_U"]);
}

// Decision 0073, workstream 3b: moisture, Preston-Sanders and the in situ basis.

/// The plan's hand check: RD 1.45, Mad 3 %, Mis 8 % gives 1.45 × 0.97 ÷ (1 + 1.45 × 0.05 − 0.08) = 1.4065 ÷ 0.9925. On
/// the formula library's function, moistures in percent, which is the one a run's `densities` formula calls.
#[test]
fn preston_sanders_by_hand() {
    let dis = zd_script::library::in_situ_rd(1.45, 3.0, 8.0);
    assert!(close(dis, 1.4065 / 0.9925) && (dis - 1.4171).abs() < 5e-5, "{dis}");
}

/// The usual fields, the moistures and the worked densities, every step to in situ, and a table from this CSV.
fn moist_flow(s: &mut Session, csv: &str) -> ObjectId {
    let table = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": csv })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
            { "name": "mad", "kind": "moisture", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "mad" },
            { "name": "rd_is", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "worked" },
            { "name": "rd_rom", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "worked" },
            { "name": "mis", "kind": "moisture", "rule": { "by": "weighted_by", "field": "volume", "times": "rd_is" }, "from": "attribute", "attribute": "mis" },
            { "name": "mrom", "kind": "moisture", "rule": { "by": "weighted_by", "field": "volume", "times": "rd_rom" }, "from": "parameter", "column": "mrom" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "in_situ" }],
        "parameters": [table],
    });
    created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0]
}

/// Coal at Mad 3 %, Mis 8 %, Mrom 10 %; waste RD 2.3 in situ as given. B1's U, RD 1.4: in situ density
/// 1.4 × 0.97 ÷ (1 + 1.4 × 0.05 − 0.08) = 1.358 ÷ 0.99, so 20,000 m³ is 27,434.3 t in situ against 28,000 t air dried;
/// its ash of 10 % air dried is 10 × 0.92 ÷ 0.97 in situ; its ROM density the in situ × 0.92 ÷ 0.90. B2's U benches each
/// on their own RD. OB 50,000 m³ at 2.3 is 115,000 t either way.
#[test]
fn coal_is_written_on_the_in_situ_basis_by_preston_sanders() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = moist_flow(&mut s, "when material,rd (t/m3),mad (%),mis (%),mrom (%),underburden_thickness (m)\nwaste,2.3,,,,0\ncoal,,3,8,10,\n");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let dis = |rd: f64| rd * 0.97 / (1.0 + rd * 0.05 - 0.08);
    let u = leaf(&t, "B1", "U", None);
    let coal = |f: &str| value(&t, u, &at(COAL, f)).unwrap();
    // Air-dried tonnes Spry's way (decision 0077, point 5): the in situ tonnes × (100 − Mis) ÷ (100 − Mad), not volume × RD.
    assert!(close(coal("rd_is"), 1.358 / 0.99) && close(coal("tonnes"), 20_000.0 * 1.358 / 0.99) && close(coal("tonnes_ad"), 20_000.0 * 1.358 / 0.99 * 92.0 / 97.0));
    assert!(close(coal("ash_is"), 10.0 * 0.92 / 0.97) && close(coal("rd_rom"), dis(1.4) * 0.92 / 0.90));
    for (bench, rd) in [("18", 1.4), ("16", 1.6)] {
        let b = leaf(&t, "B2", "U", Some(bench));
        assert!(close(value(&t, b, &at(COAL, "tonnes")).unwrap(), 10_000.0 * dis(rd)), "bench {bench}");
    }
    assert!(close(value(&t, u, &at(WASTE, "tonnes")).unwrap(), 115_000.0) && close(value(&t, u, &at(WASTE, "rd_rom")).unwrap(), 2.3));
    assert_eq!(t.column(&at(COAL, "ash_is")).unwrap().rule, Some(zd_core::FieldRule::by_tonnes(&at(COAL, "rd_is"))));
}

/// The notebook's formula cells (decision 0081): `densities` traced on B1's U (RD 1.4, Mad 3 %, Mis 8 %) sets rd_is to
/// Preston-Sanders' 1.358 ÷ 0.99 on a line that ran. A built-in step has no lines to trace. Edited and not saved (rd_is
/// doubled, the filter coal only), the cell gives the edited value and OB isn't taken, with no lines run; the worked
/// examples it now fails are said, not refused, though saving it is; the saved dataflow still gives 1.358 ÷ 0.99.
#[test]
fn a_notebook_traces_a_formula_cell_saved_or_as_edited() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = moist_flow(&mut s, "when material,rd (t/m3),mad (%),mis (%),mrom (%),underburden_thickness (m)\nwaste,2.3,,,,0\ncoal,,3,8,10,\n");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let node: Vec<String> = ["Pit", "3", "B1", "U"].map(String::from).to_vec();
    let opened = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
    let at = opened.steps.iter().position(|c| c.step == "densities").unwrap();
    let cell = &opened.steps[at];
    assert_eq!(cell.kind, StepKind::Formula);
    assert!(cell.source.as_deref().is_some_and(|f| f.contains("in_situ_rd(")) && cell.rule.is_empty() && cell.reads.is_empty());
    assert_eq!(cell.fits.len(), opened.steps[at - 1].units.len(), "no filter: every unit");
    // The fields it reads, off its source (decision 0084): RD and the moistures, not the densities it only sets.
    assert_eq!(cell.fields_read[..3], ["rd", "mad", "mis"], "{:?}", cell.fields_read);
    assert!(!cell.fields_read.iter().any(|f| f.starts_with("rd_")), "{:?}", cell.fields_read);
    let unit_id =|c: &zd_commands::builtin::StepView, h: &str| c.units.iter().find(|u| u.horizon == h).unwrap().id;
    let u = unit_id(&opened.steps[at - 1], "U");
    let rd_is = 1.358 / 0.99;
    let trace = column_trace(s.project(), s.log(), id, &node, at, u, &Unsaved::default()).unwrap();
    let set = |t: &zd_commands::builtin::FormulaTraceView| t.sets.iter().find(|(k, _)| k == "rd_is").map(|(_, v)| v.parse::<f64>().unwrap());
    assert!(trace.fits && set(&trace).is_some_and(|v| close(v, rd_is)), "{:?}", trace.sets);
    assert!(trace.lines.iter().any(|l| l.text.contains("in_situ_rd(")), "the line that worked it ran");
    let initialise = opened.steps.iter().position(|c| c.step == "initialise").unwrap();
    let err = column_trace(s.project(), s.log(), id, &node, initialise, u, &Unsaved::default()).unwrap_err();
    assert!(err.to_string().contains("initialise is built in, not a formula"), "{err}");

    // Edited, not saved: rd_is doubled and the filter coal only. Its worked examples now fail: the column runs anyway,
    // each failing example said (Tim, 17 November), where saving it is still refused.
    let Body::Dataflow(saved) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    let mut edited = (**saved).clone();
    let densities = edited.steps.iter_mut().find(|st| st.step == "densities").unwrap().formula.as_mut().unwrap();
    densities.script = densities.script.replace("rd_is = in_situ_rd(", "rd_is = 2 * in_situ_rd(");
    densities.when = [("material".to_string(), "coal".to_string())].into_iter().collect();
    let edited = std::sync::Arc::new(edited);
    let opened_edited = table_column(s.project(), s.log(), id, &node, &Unsaved::flow(edited.clone())).unwrap();
    assert!(opened_edited.edited && !opened.edited && opened.failing.is_empty());
    assert!(!opened_edited.failing.is_empty() && opened_edited.failing.iter().all(|f| f.starts_with("the formula step densities, test ")), "{:?}", opened_edited.failing);
    let refused = s.run("dataflow.save", json!({ "name": "Reserves", "content": &*edited })).unwrap_err();
    assert!(refused.to_string().contains("the formula step densities, test "), "saving it is still refused: {refused}");
    let after = |o: &zd_commands::builtin::ColumnSteps| o.steps[at].units.iter().find(|u| u.horizon == "U").unwrap().values["rd_is"];
    assert!(close(after(&opened_edited), 2.0 * rd_is) && close(after(&opened), rd_is));
    assert_eq!(opened_edited.steps[at].fits, [u, unit_id(&opened_edited.steps[at - 1], "L")], "U and L are B1's coal");
    let ob = unit_id(&opened_edited.steps[at - 1], "OB");
    let skipped = column_trace(s.project(), s.log(), id, &node, at, ob, &Unsaved::flow(edited.clone())).unwrap();
    assert!(!skipped.fits && skipped.lines.is_empty(), "{:?}", skipped.lines.len());
    let again = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
    assert!(close(after(&again), rd_is), "the saved dataflow is as it was");
}

/// A Move step's reads (decisions 0081, 0115): the starter `dilution` on the loss column reads each coal unit's dilution
/// settings, A's from the assumptions' row 3 (any coal) and B's from row 2 (coal, B), table 0; the starter small volumes
/// step, with no `min_volume` column, reads none.
#[test]
fn a_notebook_says_which_row_each_move_step_setting_came_from() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, dilution_steps(), &dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let opened = table_column(s.project(), s.log(), id, &["Pit".to_string(), "1".to_string(), "B1".to_string()], &Unsaved::default()).unwrap();
    assert_eq!(opened.tables, ["assumptions"]);
    let cell = opened.steps.iter().find(|c| c.step == "dilution").unwrap();
    assert_eq!(cell.kind, StepKind::Allocation);
    assert!(cell.source.as_deref().is_some_and(|src| src.contains("def allocate(column, p):")));
    let coal = |seam: &str| cell.units.iter().find(|u| u.material == "coal" && u.seam == seam && u.became.is_none()).unwrap().id;
    let read = |unit: u32, column: &str| cell.reads.iter().find(|r| r.unit == unit && r.column == column).cloned();
    for (seam, row) in [("A", 2), ("B", 1)] {
        for (column, value) in [("roof_dilution", 0.05), ("floor_dilution", 0.1), ("edge_dilution", 0.02), ("other_dilution", 1.0)] {
            let r = read(coal(seam), column).unwrap_or_else(|| panic!("{seam} reads {column}: {:?}", cell.reads));
            assert_eq!((r.value, r.table, r.row), (Some(value), Some(0), Some(row)), "{seam} {column}");
        }
    }

    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["small_volumes", "initialise"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let opened = table_column(s.project(), s.log(), created(&record)[0], &["Pit".to_string(), "3".to_string(), "B1".to_string()], &Unsaved::default()).unwrap();
    let small = opened.steps.iter().find(|c| c.step == "set_aside_small_volumes").unwrap();
    assert!(small.kind == StepKind::Allocation && small.reads.is_empty(), "{:?}", small.reads);
    assert!(opened.steps[0].reads.is_empty() && opened.steps[0].kind == StepKind::Input);
}

/// Coal with no in situ moisture can't be put on the in situ basis: its block stops, said with what's missing.
#[test]
fn coal_with_no_in_situ_moisture_stops_its_block() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = moist_flow(&mut s, "when material,when seam,rd (t/m3),mad (%),mis (%),underburden_thickness (m)\nwaste,,2.3,,,0\ncoal,L,,3,8,\ncoal,U,,3,,\n");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    assert!(record.messages[0].starts_with("0 of 2 blocks ran"), "{}", record.messages[0]);
    let stopped = record.notes.iter().find(|n| n.code == Some(Code::ReservesBlockStopped)).unwrap();
    // The starter's densities formula stops it (decision 0077, 7c), with its line.
    assert!(stopped.text.contains("Pit/3/B1 at densities: line 13: coal with no mis on 3_B1_U"), "{}", stopped.text);
}

// Decision 0073, workstream 3c: working sections, a hand-worked column.

/// One block, 100 m by 50 m (5,000 m²), top down:
///
/// | horizon | m    | m³     | what happens                                                                        |
/// |---------|------|--------|-------------------------------------------------------------------------------------|
/// | OB      | 10   | 50,000 | waste                                                                               |
/// | A       | 2    | 10,000 | starts a section                                                                    |
/// | A-B     | 0.3  | 1,500  | under 1 m: B's 7,500 m³ × 0.5 = 3,750 covers 1,500, so it joins as parting dilution |
/// | B       | 1.5  | 7,500  | section A-B, 3.8 m                                                                  |
/// | B-C     | 5    | 25,000 | over 1 m: a break                                                                   |
/// | C       | 0.4  | 2,000  | alone, 0.4 m ≤ 0.45 m: thin loss                                                    |
/// | C-D     | 0.2  | 1,000  | waste                                                                               |
/// | D       | 3    | 15,000 | ash 40 % over the 30 % cut-off: discarded, a break                                  |
/// | D-E     | 0.25 | 1,250  | waste                                                                               |
/// | E       | 2    | 10,000 | section E                                                                           |
/// | E-F     | 0.9  | 4,500  | under 1 m, but F's 2,500 × 0.5 = 1,250 doesn't cover 4,500: stays waste             |
/// | F       | 0.5  | 2,500  | section F, 0.5 m > 0.45 m                                                           |
/// | below F | 3.95 | 19,750 | real waste below: no underburden                                                    |
fn section_column(s: &mut Session) -> Vec<ObjectId> {
    let rows: [(&str, f64, f64, &str, &str, f64); 13] = [
        ("OB", 40.0, 50.0, "waste", "A", f64::NAN),
        ("A", 38.0, 40.0, "coal", "A", 10.0),
        ("A-B", 37.7, 38.0, "waste", "B", f64::NAN),
        ("B", 36.2, 37.7, "coal", "B", 12.0),
        ("B-C", 31.2, 36.2, "waste", "C", f64::NAN),
        ("C", 30.8, 31.2, "coal", "C", 15.0),
        ("C-D", 30.6, 30.8, "waste", "D", f64::NAN),
        ("D", 27.6, 30.6, "coal", "D", 40.0),
        ("D-E", 27.35, 27.6, "waste", "E", f64::NAN),
        ("E", 25.35, 27.35, "coal", "E", 11.0),
        ("E-F", 24.45, 25.35, "waste", "F", f64::NAN),
        ("F", 23.95, 24.45, "coal", "F", 11.0),
        ("below F", 20.0, 23.95, "waste", "", f64::NAN),
    ];
    rows.iter()
        .map(|&(h, z0, z1, material, seam, ash)| {
            let mut a = json!({ "strip": 1.0, "block": "B1", "horizon": h, "material": material, "seam": seam });
            if material == "coal" {
                a["rd"] = json!(1.4);
                a["ash"] = json!(ash);
            }
            box_solid(s, &format!("1_B1_{h}"), 0.0, (z0, z1), a)
        })
        .collect()
}

const SECTION_STACK: [&str; 13] = ["OB", "A", "A-B", "B", "B-C", "C", "C-D", "D", "D-E", "E", "E-F", "F", "below F"];

const SECTION_CSV: &str = "when material,when seam,rd (t/m3),min_parting (m),ws_strip_ratio,min_coal_thickness (m),insitu_ash_cutoff (%),ws_split\nwaste,,2.3,,,,,\ncoal,,,1,0.5,0.45,30,\n";

fn section_steps() -> serde_json::Value {
    json!([{ "step": "initialise" }, { "step": "join_benches" }, { "step": "working_sections" }])
}

#[test]
fn working_sections_form_by_the_seam_rules_in_spry_order() {
    let mut s = session();
    let ids = section_column(&mut s);
    let flow = flow(&mut s, section_steps(), SECTION_CSV);
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let views = {
        let project = s.project();
        let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
        reserves_preview(&get, &p, "Base", &["Pit".to_string(), "1".to_string(), "B1".to_string()]).unwrap()
    };
    let last = views.last().unwrap();
    let labels: Vec<(String, Option<String>, Option<String>)> = last.units.iter().map(|u| (u.horizon.clone(), u.section.clone(), u.became.clone())).collect();
    let expect = |h: &str, section: Option<&str>, became: Option<&str>| (h.to_string(), section.map(str::to_string), became.map(str::to_string));
    assert_eq!(
        labels,
        [
            expect("OB", Some("1 waste A"), None),
            expect("A", Some("2 coal A-B"), None),
            expect("A-B", Some("2 coal A-B"), Some("dilution (parting)")),
            expect("B", Some("2 coal A-B"), None),
            expect("B-C", Some("3 waste C"), None),
            expect("C", None, Some("thinloss (thin)")),
            // Thin C is set aside, so the waste either side of it is one run, as Spry puts thin loss in its waste.
            expect("C-D", Some("3 waste D"), None),
            expect("D", Some("3 waste D"), Some("discarded (high in situ ash)")),
            expect("D-E", Some("3 waste E"), None),
            expect("E", Some("4 coal E"), None),
            expect("E-F", Some("5 waste F"), None),
            expect("F", Some("6 coal F"), None),
            expect("below F", Some("7 waste"), None),
        ]
    );

    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    // Each seam's leaf: its coal in a working section with the section's number and name, the parting in A-B on B's
    // leaf as working section waste, thin C and discarded D under Loss.
    let seam = |s: &str| leaf(&t, "B1", s, None);
    let ws = |s: &str, f: &str| value(&t, seam(s), &format!("Working section\\Coal\\{f}"));
    let name = |s: &str| texts(&t, "Working section\\name")[seam(s)].clone();
    let id = |s: &str| texts(&t, "Working section\\id")[seam(s)].clone();
    assert!(close(ws("A", "volume").unwrap(), 10_000.0) && close(ws("B", "volume").unwrap(), 7_500.0));
    assert!(close(value(&t, seam("B"), "Working section\\Waste\\volume").unwrap(), 1_500.0), "the parting, on B's leaf");
    assert_eq!((name("A"), id("A"), name("B")), (Some("A-B".into()), Some("2".into()), Some("A-B".into())));
    assert_eq!((name("E"), id("E"), name("F"), id("F")), (Some("E".into()), Some("4".into()), Some("F".into()), Some("6".into())));
    assert!(close(ws("E", "volume").unwrap(), 10_000.0) && close(ws("F", "volume").unwrap(), 2_500.0));
    assert!(close(value(&t, seam("C"), "Loss\\Thin\\volume").unwrap(), 2_000.0) && ws("C", "volume").is_none());
    assert!(close(value(&t, seam("D"), "Loss\\High insitu ash\\volume").unwrap(), 15_000.0) && ws("D", "volume").is_none());
    assert!(record.messages[0].contains("every column balanced to 0.0e0"), "{}", record.messages[0]);
    let said: Vec<String> = record.notes.iter().filter(|n| n.code == Some(Code::ReservesDefaulted)).map(|n| n.text.clone()).collect();
    assert!(said.iter().any(|t| t == "3 units coal formed into working sections, 31500.0 m3"), "{said:?}");
}

/// A seam's benches left unjoined (`join_benches` off, so a later step can work bench by bench): B2's U in two 2 m
/// benches lies ply on ply with no parting between, and the two form one working section, U, as joined they would: each
/// bench's 10,000 m³ in it under the same section, B1's unbenched U 20,000 m³, and every column balanced. Before, two
/// plies meeting stopped the run with an engine error.
#[test]
fn a_seam_s_benches_unjoined_form_one_working_section() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = flow(&mut s, json!([{ "step": "initialise" }, { "step": "working_sections" }]), "when material,when seam,rd (t/m3),min_parting (m),ws_strip_ratio,min_coal_thickness (m)\nwaste,,2.3,,,\ncoal,,,0.5,0.5,0.3\n");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let ws = |at: usize| value(&t, at, "Working section\\Coal\\volume");
    let id = |at: usize| texts(&t, "Working section\\id")[at].clone();
    let (top, bottom) = (leaf(&t, "B2", "U", Some("18")), leaf(&t, "B2", "U", Some("16")));
    assert!(close(ws(top).unwrap(), 10_000.0) && close(ws(bottom).unwrap(), 10_000.0), "{:?} {:?}", ws(top), ws(bottom));
    assert_eq!(id(top), id(bottom), "one section");
    assert_eq!(texts(&t, "Working section\\name")[top].as_deref(), Some("U"));
    assert!(close(ws(leaf(&t, "B1", "U", None)).unwrap(), 20_000.0));
    assert!(record.messages[0].contains("every column balanced to 0.0e0"), "{}", record.messages[0]);
}

/// Forced splits: A named A1 and B named B1 split section A-B into A, with the parting (which goes with the ply above),
/// and B.
#[test]
fn a_forced_split_puts_the_parting_with_the_ply_above() {
    let mut s = session();
    let ids = section_column(&mut s);
    let csv = format!("{SECTION_CSV},A,,,,,,A1\n,B,,,,,,B1\n");
    let flow = flow(&mut s, section_steps(), &csv);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let (seams, names) = (texts(&t, "seam"), texts(&t, "Working section\\name"));
    let at_seam = |s: &str| (0..t.rows()).find(|&i| seams[i].as_deref() == Some(s)).unwrap();
    assert_eq!(names[at_seam("A")].as_deref(), Some("A"));
    // B's leaf holds the parting, which went with A above it, and B's own coal.
    assert_eq!(names[at_seam("B")].as_deref(), Some("A; B"));
    // Each section's volume, from the preview: A with the parting 11,500 m³, B 7,500.
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let views = {
        let project = s.project();
        let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
        reserves_preview(&get, &p, "Base", &["Pit".to_string(), "1".to_string(), "B1".to_string()]).unwrap()
    };
    let in_section = |name: &str| views.last().unwrap().units.iter().filter(|u| u.section.as_deref() == Some(name)).map(|u| u.values["volume"]).sum::<f64>();
    assert!(close(in_section("2 coal A"), 11_500.0) && close(in_section("3 coal B"), 7_500.0));
}

/// A coal ply no row gives a min_coal_thickness can't be judged: its block stops, said.
#[test]
fn a_section_rule_no_row_gives_stops_the_block() {
    let mut s = session();
    let ids = section_column(&mut s);
    let csv = "when material,rd (t/m3),min_parting (m),ws_strip_ratio\nwaste,2.3,,\ncoal,,1,0.5\n";
    let flow = flow(&mut s, section_steps(), csv);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let stopped = record.notes.iter().find(|n| n.code == Some(Code::ReservesBlockStopped)).unwrap();
    assert!(stopped.text.contains("1_B1_A has no min_coal_thickness"), "{}", stopped.text);
}

// Decision 0074, workstream 4b: ROM loss, a hand-worked column.

/// A block's length on its own (no strip) is the longer side of the smallest rectangle round it in plan: 80 m for an 80 m by 20 m footprint
/// turned 30° at mine coordinates, whatever its corners.
#[test]
fn a_block_s_length_is_the_long_side_of_its_smallest_rectangle() {
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let corner = |u: f64, v: f64, z: f64| [E + u * c - v * s, N + u * s + v * c, z];
    let vertices = vec![corner(0.0, 0.0, 0.0), corner(80.0, 0.0, 0.0), corner(80.0, 20.0, 0.0), corner(0.0, 20.0, 0.0), corner(40.0, 10.0, 5.0)];
    let mesh = zd_core::TriMesh::new(vertices, vec![[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4], [0, 2, 1], [0, 3, 2]]);
    let length = zd_commands::builtin::block_length(&mesh);
    assert!((length - 80.0).abs() < 1e-9, "{length}");
}

const LOSS_STACK: [&str; 5] = ["OB", "A", "A-B", "B", "below B"];

/// One block, 100 m by 50 m (5,000 m², 100 m long): OB 10 m, A coal 2 m, A-B 5 m (a break), B coal 3 m, waste below.
fn loss_column(s: &mut Session) -> Vec<ObjectId> {
    let rows: [(&str, f64, f64, &str, &str); 5] =
        [("OB", 40.0, 50.0, "waste", "A"), ("A", 38.0, 40.0, "coal", "A"), ("A-B", 33.0, 38.0, "waste", "B"), ("B", 30.0, 33.0, "coal", "B"), ("below B", 26.0, 30.0, "waste", "")];
    let ids = rows
        .iter()
        .map(|&(h, z0, z1, material, seam)| {
            let mut a = json!({ "strip": 1.0, "block": "B1", "horizon": h, "material": material, "seam": seam });
            if material == "coal" {
                a["rd"] = json!(1.4);
                a["ash"] = json!(10.0);
            }
            box_solid(s, &format!("1_B1_{h}"), 0.0, (z0, z1), a)
        })
        .collect::<Vec<_>>();
    // The block's geometry measured onto it, as the dataflow reads it (decision 0074).
    s.run("solid.measure", json!({ "solids": ids })).unwrap();
    ids
}

fn loss_csv(roof: f64, floor: f64) -> String {
    format!(
        "when material,rd (t/m3),min_parting (m),ws_strip_ratio,min_coal_thickness (m),roof_loss (m),floor_loss (m),edge_loss (m),other_loss (%)\nwaste,2.3,,,,,,,\ncoal,,1,0.5,0.5,{roof},{floor},0.05,2\n"
    )
}

fn loss_steps() -> serde_json::Value {
    json!([{ "step": "initialise" }, { "step": "join_benches" }, { "step": "working_sections" }, { "step": "rom_loss" }])
}

/// Roof 0.1 m, floor 0.2 m, edge 0.05 m, other 2 %. A (10,000 m³): roof 500 m³ into OB, edge 0.05 × 100 m × 2 m = 10
/// m³ and other 200 m³ into OB, floor 1,000 m³ into A-B; 8,290 m³ left. B (15,000 m³): roof 500 m³, edge 15 m³ and
/// other 300 m³ into A-B, floor 1,000 m³ into the waste below; 13,185 m³ left.
#[test]
fn rom_loss_takes_roof_floor_edge_and_other_loss_into_the_waste_beside() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, loss_steps(), &loss_csv(0.1, 0.2));
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let views = {
        let project = s.project();
        let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
        reserves_preview(&get, &p, "Base", &["Pit".to_string(), "1".to_string(), "B1".to_string()]).unwrap()
    };
    let last = views.last().unwrap();
    assert_eq!(last.step, "loss");
    let pieces: Vec<(String, Option<String>, Option<String>, f64)> = last.units.iter().map(|u| (u.horizon.clone(), u.became.clone(), u.rom.clone(), u.values["volume"])).collect();
    let want = |h: &str, became: Option<&str>, rom: Option<&str>, v: f64| (h.to_string(), became.map(str::to_string), rom.map(str::to_string), v);
    let expected = [
        want("OB", None, None, 50_000.0),
        want("A", Some("loss (roof)"), Some("1 waste A"), 500.0),
        want("A", Some("loss (edge)"), Some("1 waste A"), 10.0),
        want("A", Some("loss (other)"), Some("1 waste A"), 200.0),
        want("A", None, None, 8_290.0),
        want("A", Some("loss (floor)"), Some("3 waste B"), 1_000.0),
        want("A-B", None, None, 25_000.0),
        want("B", Some("loss (roof)"), Some("3 waste B"), 500.0),
        want("B", Some("loss (edge)"), Some("3 waste B"), 15.0),
        want("B", Some("loss (other)"), Some("3 waste B"), 300.0),
        want("B", None, None, 13_185.0),
        want("B", Some("loss (floor)"), Some("5 waste"), 1_000.0),
        want("below B", None, None, 20_000.0),
    ];
    assert_eq!(pieces.len(), expected.len(), "{pieces:?}");
    for (got, want) in pieces.iter().zip(&expected) {
        assert_eq!((&got.0, &got.1, &got.2), (&want.0, &want.1, &want.2), "{got:?}");
        assert!(close(got.3, want.3), "{got:?} against {want:?}");
    }

    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert!(record.messages[0].contains("every column balanced to 0.0e0"), "{}", record.messages[0]);
    let t = table(&s, created(&record)[0]);
    let loss = |seam: &str, kind: &str| value(&t, leaf(&t, "B1", seam, None), &format!("Loss\\{kind}\\volume")).unwrap_or(0.0);
    assert!(close(loss("A", "Roof"), 500.0) && close(loss("A", "Floor"), 1_000.0) && close(loss("A", "Edge"), 10.0) && close(loss("A", "Other"), 200.0));
    assert!(close(loss("B", "Roof"), 500.0) && close(loss("B", "Floor"), 1_000.0) && close(loss("B", "Edge"), 15.0) && close(loss("B", "Other"), 300.0));
    let said = notes_of(&record, Code::ReservesDefaulted);
    assert!(said.iter().any(|n| n == "2 units roof loss, 1000.0 m3") && said.iter().any(|n| n == "2 units other loss, 500.0 m3"), "{said:?}");
}

/// Roof 1 m and floor 1.5 m: A (10,000 m³) can't give 5,000 + 7,500 m³, so it is all thin loss, written under Loss\Thin;
/// B (15,000 m³) gives its roof loss into A-B, the nearest waste above, with A's.
#[test]
fn a_section_short_of_its_loss_is_thin_loss() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, loss_steps(), &loss_csv(1.0, 1.5));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let a = leaf(&t, "B1", "A", None);
    assert!(close(value(&t, a, "Loss\\Thin\\volume").unwrap(), 10_000.0) && value(&t, a, "Loss\\Roof\\volume").is_none());
    let b = leaf(&t, "B1", "B", None);
    assert!(close(value(&t, b, "Loss\\Roof\\volume").unwrap(), 5_000.0) && close(value(&t, b, "Loss\\Floor\\volume").unwrap(), 7_500.0));
    let said = notes_of(&record, Code::ReservesDefaulted);
    assert!(said.iter().any(|n| n == "1 unit coal in a working section short of its roof and floor loss, thin loss, 10000.0 m3"), "{said:?}");
}

/// Two coal sections touching (A and B split by name, the parting with A): nothing is lost across their boundary
/// unless `loss_between_coal` says so, and then A's floor loss goes into B.
#[test]
fn no_loss_across_a_coal_boundary_unless_asked() {
    let mut s = session();
    let ids = section_column(&mut s);
    let csv = "when material,when seam,rd (t/m3),min_parting (m),ws_strip_ratio,min_coal_thickness (m),insitu_ash_cutoff (%),ws_split,roof_loss (m),floor_loss (m),edge_loss (m),other_loss (%),loss_between_coal\nwaste,,2.3,,,,,,,,,,\ncoal,A,,1,0.5,0.45,30,A1,0.1,0.1,0,0,\ncoal,B,,1,0.5,0.45,30,B1,0.1,0.1,0,0,\ncoal,,,1,0.5,0.45,30,,0.1,0.1,0,0,\n";
    let steps = json!([{ "step": "initialise" }, { "step": "join_benches" }, { "step": "working_sections" }, { "step": "rom_loss" }]);
    let flow_off = flow(&mut s, steps.clone(), csv);
    let record = s.run("reserves.run", json!({ "dataflow": flow_off, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let at_seam = |t: &Table, s: &str| (0..t.rows()).find(|&i| texts(t, "seam")[i].as_deref() == Some(s)).unwrap();
    assert!(value(&t, at_seam(&t, "A"), "Loss\\Floor\\volume").is_none(), "A's floor is B, coal");
    assert!(value(&t, at_seam(&t, "B"), "Loss\\Roof\\volume").is_none(), "B's roof is A, coal");
    assert!(close(value(&t, at_seam(&t, "A"), "Loss\\Roof\\volume").unwrap(), 500.0), "A's roof is OB");

    // Asked on A's row: A's floor loss, 0.1 m over 5,000 m² = 500 m³ off the bottom of section A (its parting), goes into
    // section B, coal; B's own row doesn't ask, so B's roof still takes nothing from A.
    let yes = csv.replace("0.1,0.1,0,0,\ncoal,B", "0.1,0.1,0,0,yes\ncoal,B");
    let flow_on = flow(&mut s, steps, &yes);
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow_on, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let views = {
        let project = s.project();
        let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
        reserves_preview(&get, &p, "Base", &["Pit".to_string(), "1".to_string(), "B1".to_string()]).unwrap()
    };
    let into_b: Vec<(String, f64)> = views.last().unwrap().units.iter().filter(|u| u.rom.as_deref() == Some("3 coal B")).map(|u| (u.became.clone().unwrap_or_default(), u.values["volume"])).collect();
    assert_eq!(into_b.len(), 1, "{into_b:?}");
    assert_eq!(into_b[0].0, "loss (floor)");
    assert!(close(into_b[0].1, 500.0));
    assert!(views.last().unwrap().units.iter().all(|u| u.rom.as_deref() != Some("2 coal A")), "nothing from B into A");
}

// Decision 0074, workstream 4c: ROM dilution and the ROM ash cut-off, on the loss column.

/// The loss column's parameters with dilution and a ROM ash cut-off: losses `l` (roof, floor, edge, other), dilution `d`
/// (roof, floor, edge m, other %), waste ash 80 by default, and B's cut-off.
fn dilution_csv(l: [f64; 4], d: [f64; 4], b_cutoff: &str) -> String {
    format!(
        "when material,when seam,rd (t/m3),ash_default (%),min_parting (m),ws_strip_ratio,min_coal_thickness (m),roof_loss (m),floor_loss (m),edge_loss (m),other_loss (%),roof_dilution (m),floor_dilution (m),edge_dilution (m),other_dilution (%),rom_ash_cutoff (%)\nwaste,,2.3,80,,,,,,,,,,,,\ncoal,B,,,1,0.5,0.5,{},{},{},{},{},{},{},{},{b_cutoff}\ncoal,,,,1,0.5,0.5,{},{},{},{},{},{},{},{},\n",
        l[0], l[1], l[2], l[3], d[0], d[1], d[2], d[3], l[0], l[1], l[2], l[3], d[0], d[1], d[2], d[3]
    )
}

fn dilution_steps() -> serde_json::Value {
    json!([{ "step": "initialise" }, { "step": "join_benches" }, { "step": "working_sections" }, { "step": "rom_loss" }, { "step": "rom_dilution" }, { "step": "rom_ash_cutoff" }])
}

fn preview_of(s: &Session, flow: ObjectId, ids: &[ObjectId], stack: &[&str]) -> Vec<zd_commands::builtin::StepView> {
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow, "blocks": ids, "stack": stack, "layer": "reserves" })).unwrap();
    let project = s.project();
    let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
    reserves_preview(&get, &p, "Base", &["Pit".to_string(), "1".to_string(), "B1".to_string()]).unwrap()
}

/// A ROM section's volume from the preview: what was sent to it, and its own units not sent away or set aside.
fn rom_volume(view: &zd_commands::builtin::StepView, section: &str) -> f64 {
    view.units
        .iter()
        .filter(|u| match &u.rom {
            Some(r) => r == section,
            None => u.section.as_deref() == Some(section) && u.became.as_deref().is_none_or(|b| b.starts_with("dilution (parting)")),
        })
        .map(|u| u.values["volume"])
        .sum()
}

/// No loss; dilution roof 0.05 m, floor 0.1 m, edge 0.02 m, other 1 %. OB gives A its roof dilution 250 m³, edge
/// 0.02 × 100 m × 2 m = 4 m³ and other 100 m³; A-B gives A its floor dilution 500 m³ off its top and B its roof 250 m³,
/// edge 6 m³ and other 150 m³ off its bottom; the waste below gives B its floor 500 m³. ROM A 10,854 m³, ROM B 15,906 m³.
#[test]
fn rom_dilution_cuts_each_waste_interval_for_the_coal_either_side() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, dilution_steps(), &dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    let views = preview_of(&s, flow, &ids, &LOSS_STACK);
    let last = views.last().unwrap();
    assert!(close(rom_volume(last, "2 coal A"), 10_854.0), "{}", rom_volume(last, "2 coal A"));
    assert!(close(rom_volume(last, "4 coal B"), 15_906.0), "{}", rom_volume(last, "4 coal B"));
    let pieces: Vec<(String, String, f64)> =
        last.units.iter().filter(|u| u.became.as_deref().is_some_and(|b| b.starts_with("dilution"))).map(|u| (u.horizon.clone(), u.became.clone().unwrap(), u.values["volume"])).collect();
    let want = [
        ("OB", "dilution (roof)", 250.0),
        ("OB", "dilution (edge)", 4.0),
        ("OB", "dilution (other)", 100.0),
        ("A-B", "dilution (floor)", 500.0),
        ("A-B", "dilution (roof)", 250.0),
        ("A-B", "dilution (edge)", 6.0),
        ("A-B", "dilution (other)", 150.0),
        ("below B", "dilution (floor)", 500.0),
    ];
    let mut got = pieces.clone();
    got.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut want: Vec<(String, String, f64)> = want.iter().map(|(h, b, v)| (h.to_string(), b.to_string(), *v)).collect();
    want.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    assert_eq!(got.len(), want.len(), "{pieces:?}");
    for (g, w) in got.iter().zip(&want) {
        assert_eq!((&g.0, &g.1), (&w.0, &w.1));
        assert!(close(g.2, w.2), "{g:?} against {w:?}");
    }

    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert!(record.messages[0].contains("every column balanced to 0.0e0"), "{}", record.messages[0]);
    let t = table(&s, created(&record)[0]);
    // Each dilution on the leaf of the waste it was taken from: OB on A's, A-B on B's.
    let d = |seam: &str, kind: &str| value(&t, leaf(&t, "B1", seam, None), &format!("Dilution\\{kind}\\Waste\\volume")).or_else(|| value(&t, leaf(&t, "B1", seam, None), &format!("Dilution\\{kind}\\volume"))).unwrap_or(0.0);
    assert!(close(d("A", "Roof"), 250.0) && close(d("A", "Edge"), 4.0) && close(d("A", "Other"), 100.0));
    assert!(close(d("B", "Floor"), 500.0) && close(d("B", "Roof"), 250.0) && close(d("B", "Edge"), 6.0) && close(d("B", "Other"), 150.0));
}

/// A-B (25,000 m³) asked for A's floor dilution 3 m (15,000 m³) and B's roof 2.5 m (12,500 m³): 27,500 m³. Each is
/// shared out by 25,000 ÷ 27,500, and the losses sent into A-B (A's floor loss and B's roof loss, 500 m³ each) go back to
/// their coal; said.
#[test]
fn a_waste_too_thin_for_its_dilution_shares_it_out_and_returns_its_losses() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, dilution_steps(), &dilution_csv([0.1, 0.1, 0.0, 0.0], [2.5, 3.0, 0.0, 0.0], ""));
    let views = preview_of(&s, flow, &ids, &LOSS_STACK);
    let last = views.last().unwrap();
    let into = |section: &str, kind: &str| last.units.iter().filter(|u| u.rom.as_deref() == Some(section) && u.became.as_deref() == Some(kind)).map(|u| u.values["volume"]).sum::<f64>();
    assert!(close(into("2 coal A", "dilution (floor)"), 15_000.0 * 25_000.0 / 27_500.0));
    assert!(close(into("4 coal B", "dilution (roof)"), 12_500.0 * 25_000.0 / 27_500.0));
    assert!(close(into("3 waste B", "loss (floor)") + into("3 waste B", "loss (roof)"), 0.0), "the losses sent into A-B are back");
    assert!(close(into("1 waste A", "loss (roof)"), 500.0), "A's roof loss into OB stays");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert_eq!(notes_of(&record, Code::ReservesOutOfRange), ["1 short of their dilution (dilution shared out, losses sent there returned): 1_B1_A-B (25000.0 of 27500.0 m3 asked)"]);
    assert!(notes_of(&record, Code::ReservesDefaulted).iter().any(|n| n == "2 units returned where it lay, 1000.0 m3"), "{:?}", notes_of(&record, Code::ReservesDefaulted));
}

/// B's ROM ash with its dilution (906 m³ of waste at RD 2.3 and 80 % ash with 15,000 m³ of coal at 1.4 and 10 %) is
/// 376,704 ÷ 23,083.8 = 16.32 %, over its 15 % cut-off: B is rejected, its coal high ROM ash loss and its dilution back
/// to waste. A, with no cut-off, keeps its ROM.
#[test]
fn the_rom_ash_cut_off_rejects_a_section_once() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, dilution_steps(), &dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], "15"));
    let views = preview_of(&s, flow, &ids, &LOSS_STACK);
    let last = views.last().unwrap();
    assert!(close(rom_volume(last, "4 coal B"), 0.0), "B rejected");
    assert!(last.units.iter().all(|u| u.rom.as_deref() != Some("4 coal B")), "its dilution back to waste");
    assert!(close(rom_volume(last, "2 coal A"), 10_854.0), "A as it was");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert_eq!(notes_of(&record, Code::ReservesOutOfRange), ["1 ROM section over its ash cut-off, rejected: 1_B1_B section B (16.32 over 15.00)"]);
    let t = table(&s, created(&record)[0]);
    assert!(close(value(&t, leaf(&t, "B1", "B", None), "Loss\\High ROM ash\\volume").unwrap(), 15_000.0));
}

// Decision 0082, workstream 1: a built-in step's workings, the arithmetic the notebook shows, line by line.

/// A unit's id in a cell by its horizon and material, the first not yet set aside or cut.
fn unit_in(cell: &zd_commands::builtin::StepView, horizon: &str) -> u32 {
    cell.units.iter().find(|u| u.horizon == horizon && u.became.is_none()).unwrap_or_else(|| panic!("no {horizon} in {}", cell.step)).id
}

/// The workings a step wrote for a unit, by what was worked out.
fn worked<'a>(cell: &'a zd_commands::builtin::StepView, unit: u32, what: &str) -> Vec<&'a zd_commands::builtin::Working> {
    cell.workings.iter().filter(|w| w.unit == unit && w.what == what).collect()
}

/// `working_sections` on the hand-worked section column: each test the step made, with its numbers and what followed.
#[test]
fn working_sections_write_each_test_with_its_numbers() {
    let mut s = session();
    let ids = section_column(&mut s);
    let flow = flow(&mut s, section_steps(), SECTION_CSV);
    let views = preview_of(&s, flow, &ids, &SECTION_STACK);
    let at = views.iter().position(|c| c.step == "working_sections").unwrap();
    let (before, cell) = (&views[at - 1], &views[at]);
    let line = |horizon: &str, what: &str| {
        let lines = worked(cell, unit_in(before, horizon), what);
        assert_eq!(lines.len(), 1, "{what} on {horizon}: {:?}", cell.workings);
        (lines[0].sum.clone(), lines[0].then.clone().unwrap_or_default(), lines[0].value)
    };
    // A-B: 0.3 m, under B's and A's 1 m, then B's 7,500 m³ × 0.5 = 3,750 covers its 1,500 m³.
    let (sum, then, _) = line("A-B", "parting");
    assert_eq!((sum.as_str(), then.as_str()), ("thickness 0.3 m ≤ min_parting 1 m (the larger of the plies' either side)", "may join the plies either side, by the strip ratio"));
    let (sum, then, value) = line("B", "strip ratio");
    assert_eq!(sum, "B coal 7,500 m³ × ws_strip_ratio 0.5 = 3,750 m³ ≥ parting 1,500 m³");
    assert_eq!((then.as_str(), value), ("B coal joins the section, with the parting", Some(3_750.0)));
    assert_eq!(line("A-B", "strip ratio").0, sum, "the parting carries the same line");
    // B-C: 5 m, a break. E-F: F's 1,250 doesn't cover 4,500.
    assert_eq!(line("B-C", "parting").1, "a break: the plies either side start new groups");
    let (sum, then, _) = line("E-F", "strip ratio");
    assert_eq!(sum, "F coal 2,500 m³ × ws_strip_ratio 0.5 = 1,250 m³ < parting 4,500 m³");
    assert_eq!(then, "the section closes and the next starts at F coal; the parting stays waste");
    // Sections by thickness: A-B 3.8 m kept, C 0.4 m thin.
    assert_eq!(line("A", "section thickness"), ("3.8 m, partings in, > min_coal_thickness 0.45 m".into(), "a working section".into(), None));
    assert_eq!(line("C", "section thickness"), ("0.4 m, partings in, ≤ min_coal_thickness 0.45 m".into(), "thin loss: its coal set aside, its partings waste".into(), None));
    // D discarded for its in situ ash, and the waste round it a break.
    assert!(line("D", "discarded").1.starts_with("high in situ ash"));
    assert_eq!(line("D-E", "parting").0, "holds discarded coal");
    // The parting in section A-B is its dilution.
    assert_eq!(line("A-B", "working section"), ("number 2, coal, A-B".into(), "a parting in a coal section: parting dilution".into(), None));
}

/// A number as a working shows it: thousands marked, no trailing zeros.
#[test]
fn workings_mark_thousands_and_drop_trailing_zeros() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, loss_steps(), &loss_csv(0.1, 0.2));
    let views = preview_of(&s, flow, &ids, &LOSS_STACK);
    // Every figure in every line reads plainly: no long decimals from float sums, thousands marked.
    for w in views.iter().flat_map(|c| &c.workings) {
        assert!(!w.sum.contains("000000") && !w.sum.contains("99999"), "{}", w.sum);
        assert!(!w.sum.contains(".0 ") && !w.sum.contains("10000"), "{}", w.sum);
    }
}

// Decision 0074: block geometry measured onto the blocks; the dataflow reads it.

/// A 100 m by 50 m block from RL 38 to 40 at mine coordinates: 10,000 m³ over 5,000 m², 2 m thick, 100 m long and 50 m
/// wide, its centroid in its middle.
#[test]
fn solid_measure_writes_each_block_s_geometry_onto_it() {
    let mut s = session();
    let id = box_solid(&mut s, "block", 0.0, (38.0, 40.0), json!({ "strip": 1.0 }));
    let record = s.run("solid.measure", json!({ "solids": [id] })).unwrap();
    assert!(record.messages[0].starts_with("measured 1 block: 10000.0 m3 over 5000.0 m2 in plan"), "{}", record.messages[0]);
    let a = &s.project().object(id).unwrap().attributes;
    let n = |k: &str| match a.get(k) {
        Some(zd_core::AttrValue::Number(v)) => *v,
        other => panic!("{k}: {other:?}"),
    };
    assert!(close(n("volume"), 10_000.0) && close(n("plan_area"), 5_000.0) && close(n("thickness"), 2.0));
    assert!(close(n("length"), 100.0) && close(n("width"), 50.0));
    assert!(close(n("centroid_x"), E + 50.0) && close(n("centroid_y"), N + 25.0) && close(n("centroid_z"), 39.0));
    assert!(close(n("dip"), 0.0) && close(n("true_thickness"), 2.0), "flat: true thickness is the vertical");
    assert!(a.get("strip").is_some(), "the block keeps what it had");
}

/// A block 100 m by 50 m in plan, 2 m thick vertically, its floor and roof dipping 10° to the east: 10,000 m³ over
/// 5,000 m², dip 10°, true thickness 2 × cos 10° = 1.96962 m, the vertical kept beside it.
#[test]
fn solid_measure_gives_dip_and_true_thickness() {
    let mut s = session();
    let slope = 10f64.to_radians().tan();
    let vertices: Vec<[f64; 3]> = (0..8)
        .map(|i| {
            let x = if i & 1 == 1 { 100.0 } else { 0.0 };
            let y = if i >> 1 & 1 == 1 { 50.0 } else { 0.0 };
            let floor = 30.0 - x * slope;
            [E + x, N + y, if i >> 2 & 1 == 1 { floor + 2.0 } else { floor }]
        })
        .collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": "dipping", "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
    s.run("solid.measure", json!({ "solids": [id] })).unwrap();
    let a = &s.project().object(id).unwrap().attributes;
    let n = |k: &str| match a.get(k) {
        Some(zd_core::AttrValue::Number(v)) => *v,
        other => panic!("{k}: {other:?}"),
    };
    assert!(close(n("volume"), 10_000.0) && close(n("plan_area"), 5_000.0) && close(n("thickness"), 2.0));
    assert!(close(n("dip"), 10.0), "{}", n("dip"));
    assert!(close(n("true_thickness"), 2.0 * 10f64.to_radians().cos()) && (n("true_thickness") - 1.96962).abs() < 1e-5);
}

/// A bench between two levels, flat top and bottom, takes its seam's dip from the block's other benches of that seam (the
/// same `benched_from` and `block`): beside the 10° bench above, the flat 2 m box measures 10° and 2 × cos 10° true. On
/// its own, with only level faces, it dips 0.
#[test]
fn a_bench_between_two_levels_dips_as_its_seam() {
    let mut s = session();
    let slope = 10f64.to_radians().tan();
    let vertices: Vec<[f64; 3]> = (0..8)
        .map(|i| {
            let x = if i & 1 == 1 { 100.0 } else { 0.0 };
            let y = if i >> 1 & 1 == 1 { 50.0 } else { 0.0 };
            let floor = 30.0 - x * slope;
            [E + x, N + y, if i >> 2 & 1 == 1 { floor + 2.0 } else { floor }]
        })
        .collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let dipping = created(&s.run("solid.from_mesh", json!({ "name": "bench 30", "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
    s.run("test.tag", json!({ "object": dipping, "attributes": { "benched_from": "seam U", "block": "B1" } })).unwrap();
    let flat = box_solid(&mut s, "bench 20", 0.0, (20.0, 22.0), json!({ "benched_from": "seam U", "block": "B1" }));
    let alone = box_solid(&mut s, "alone", 200.0, (20.0, 22.0), json!({ "block": "B2" }));
    s.run("solid.measure", json!({ "solids": [dipping, flat, alone] })).unwrap();
    let n = |id: ObjectId, k: &str| match s.project().object(id).unwrap().attributes.get(k) {
        Some(zd_core::AttrValue::Number(v)) => *v,
        other => panic!("{k}: {other:?}"),
    };
    assert!(close(n(flat, "dip"), 10.0) && close(n(flat, "true_thickness"), 2.0 * 10f64.to_radians().cos()), "{}", n(flat, "dip"));
    assert!(close(n(dipping, "dip"), 10.0));
    assert!(close(n(alone, "dip"), 0.0) && close(n(alone, "true_thickness"), 2.0));
}

/// The loss column with edge loss but no measure: edge loss has no length to run along, so the block stops, said.
#[test]
fn edge_loss_on_an_unmeasured_block_stops_it() {
    let mut s = session();
    let rows: [(&str, f64, f64, &str, &str); 5] =
        [("OB", 40.0, 50.0, "waste", "A"), ("A", 38.0, 40.0, "coal", "A"), ("A-B", 33.0, 38.0, "waste", "B"), ("B", 30.0, 33.0, "coal", "B"), ("below B", 26.0, 30.0, "waste", "")];
    let ids: Vec<ObjectId> = rows
        .iter()
        .map(|&(h, z0, z1, material, seam)| {
            let mut a = json!({ "strip": 1.0, "block": "B1", "horizon": h, "material": material, "seam": seam });
            if material == "coal" {
                a["rd"] = json!(1.4);
            }
            box_solid(&mut s, &format!("1_B1_{h}"), 0.0, (z0, z1), a)
        })
        .collect();
    let flow = flow(&mut s, loss_steps(), &loss_csv(0.1, 0.2));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let stopped = record.notes.iter().find(|n| n.code == Some(Code::ReservesBlockStopped)).unwrap();
    assert!(stopped.text.contains("1_B1_A has no length: measure the blocks (solid.measure) or give one in a parameter row"), "{}", stopped.text);
}

/// A length that looks wrong, from an odd solid, corrected in the parameters: a minimum equal to the maximum forces the
/// default, so A's edge loss runs along 120 m, not its measured 100: 0.05 × 120 × 2 = 12 m³.
#[test]
fn a_parameter_row_corrects_a_measured_length() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let csv = loss_csv(0.1, 0.2).replace("other_loss (%)\n", "other_loss (%),length_min (m),length_max (m),length_default (m)\n").replace(",2\n", ",2,120,120,120\n").replace("waste,2.3,,,,,,,\n", "waste,2.3,,,,,,,,,,\n");
    let flow = flow(&mut s, loss_steps(), &csv);
    let views = preview_of(&s, flow, &ids, &LOSS_STACK);
    let edge: f64 = views.last().unwrap().units.iter().filter(|u| u.horizon == "A" && u.became.as_deref() == Some("loss (edge)")).map(|u| u.values["volume"]).sum();
    assert!(close(edge, 12.0), "{edge}");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let said = notes_of(&record, Code::ReservesFormulaSaid);
    assert!(said.iter().any(|n| n == "2 units printed by limits: length: coal forced to its default, 25000.0 m3"), "{said:?}");
}

/// A block whose volume attribute isn't its solid's (measured, then cut again) is named; the run reads what it carries.
#[test]
fn a_block_whose_measured_volume_isn_t_its_solid_s_is_named() {
    let mut s = session();
    let ids = loss_column(&mut s);
    s.run("test.tag", json!({ "object": ids[1], "attributes": { "volume": 9_000.0 } })).unwrap();
    let table_id = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": "when material,rd (t/m3),underburden_thickness (m)\nwaste,2.3,\n,,0\n" })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "attribute", "attribute": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "attribute", "attribute": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "in_situ" }],
        "parameters": [table_id],
    });
    let flow = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0];
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert_eq!(notes_of(&record, Code::ReservesOutOfRange), ["1 block whose volume isn't its solid's (measured before it was cut again?): 1_B1_A"]);
    let t = table(&s, created(&record)[0]);
    assert!(close(value(&t, leaf(&t, "B1", "A", None), "Insitu\\Coal\\volume").unwrap(), 9_000.0), "the data table's volume");
}

// Decision 0074, workstream 4d: ROM calculations, final, Scheduled, clean coal and out-of-model volume.

fn final_steps() -> serde_json::Value {
    json!([
        { "step": "initialise" }, { "step": "join_benches" }, { "step": "working_sections" }, { "step": "rom_loss" },
        { "step": "rom_dilution" }, { "step": "rom_ash_cutoff" }, { "step": "rom" }, { "step": "final" }
    ])
}

/// The reserves table's value on a seam's leaf of the loss column (B1, unbenched): a folder path, else 0.
fn at_seam(t: &Table, seam: Option<&str>, path: &str) -> f64 {
    let seams = texts(t, "seam");
    (0..t.rows()).find(|&i| seams[i].as_deref() == seam).and_then(|i| value(t, i, path)).unwrap_or(0.0)
}

/// Dilution only, as the 4c column: ROM coal A 10,854 m³ on A's leaf (its coal, OB's 250 + 4 + 100 m³ and A-B's 500 m³),
/// B 15,906 m³ on B's; ROM waste what's left of each waste on its own leaf, OB 49,646 m³ on A's, A-B 24,094 m³ on B's. The
/// waste below B, the last coal, isn't mined (decision 0077, point 7, Spry's way): B's 500 m³ of floor dilution comes from
/// it and the 19,500 m³ left is underburden, netted off `Summary\Out of model`. ROM coal and waste are the blocks'
/// 120,000 m³ less it. Scheduled the same; clean coal the
/// coal alone, 10,000 and 15,000 m³. ROM tonnes on the density's basis here, no ROM density in this dataflow: A's
/// 10,000 × 1.4 + 854 × 2.3 = 15,964.2 t.
#[test]
fn final_writes_rom_coal_and_waste_where_they_end_and_scheduled_beside_them() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert!(record.messages[0].contains("every column balanced to 0.0e0"), "{}", record.messages[0]);
    let t = table(&s, created(&record)[0]);
    let rom = |seam: Option<&str>, m: &str| at_seam(&t, seam, &format!("ROM\\{m}\\volume"));
    assert!(close(rom(Some("A"), "Coal"), 10_854.0) && close(rom(Some("B"), "Coal"), 15_906.0), "{} {}", rom(Some("A"), "Coal"), rom(Some("B"), "Coal"));
    assert!(close(rom(Some("A"), "Waste"), 49_646.0) && close(rom(Some("B"), "Waste"), 24_094.0) && close(rom(None, "Waste"), 0.0));
    assert!(close(total(&t, "Summary\\Out of model\\volume"), -19_500.0), "the waste below the last coal, netted");
    assert!(close(total(&t, "ROM\\Coal\\volume") + total(&t, "ROM\\Waste\\volume"), 120_000.0 - 19_500.0), "ROM is the blocks but the waste below the last coal");
    assert_eq!(notes_of(&record, Code::ReservesUnderburden).iter().filter(|n| n.contains("below the last coal")).count(), 1, "said as underburden");
    assert!(close(total(&t, "Scheduled\\Coal\\volume"), total(&t, "ROM\\Coal\\volume")) && close(total(&t, "Scheduled\\Waste\\volume"), total(&t, "ROM\\Waste\\volume")));
    assert!(close(at_seam(&t, Some("A"), "ROM\\Clean coal\\volume"), 10_000.0) && close(at_seam(&t, Some("B"), "ROM\\Clean coal\\volume"), 15_000.0));
    assert!(close(at_seam(&t, Some("A"), "ROM\\Coal\\tonnes"), 10_000.0 * 1.4 + 854.0 * 2.3));
    assert_eq!(texts(&t, "ROM\\section")[(0..t.rows()).find(|&i| texts(&t, "seam")[i].as_deref() == Some("B")).unwrap()].as_deref(), Some("B"));
}

/// What each step wrote (decision 0084), as the Dataflow tab shows under each step: the 4c column with dilution only, run
/// to `final`. The column as input writes Imported, every block, 120,000 m³; `final` writes ROM coal A and B, 10,854 +
/// 15,906 m³. Every folder's writes, added up over the steps, are the reserves table's total for it, and every folder the
/// table holds a volume for was written by a step: nothing written that the table hasn't, nothing in it from nowhere.
#[test]
fn each_step_s_writes_add_up_to_the_reserves_table_folder_by_folder() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let t = table(&s, id);
    let opened = table_column(s.project(), s.log(), id, &["Pit".to_string(), "1".to_string(), "B1".to_string()], &Unsaved::default()).unwrap();

    // The column as input: Imported, coal (A, B) and waste (OB, A-B, below B), each block as read.
    let input = &opened.steps[0].writes;
    let folders: Vec<(&str, usize)> = input.iter().map(|w| (w.folder.as_str(), w.units.len())).collect();
    assert_eq!(folders.len(), 2, "{folders:?}");
    assert!(folders.contains(&("Imported\\Waste", 3)) && folders.contains(&("Imported\\Coal", 2)), "{folders:?}");
    assert!(close(input.iter().map(|w| w.volume).sum(), 120_000.0));

    // dilution, as the 4c column: roof 250 m³ to A off OB and 250 m³ to B off A-B; floor 500 m³ to A off A-B and
    // 500 m³ to B off the waste below; edge 4 + 6 m³; other 100 + 150 m³. Each folder two units, the coal it went to.
    let dilution = opened.steps.iter().find(|c| c.step == "dilution").unwrap();
    for (folder, v) in [("Dilution\\Roof", 500.0), ("Dilution\\Floor", 1_000.0), ("Dilution\\Edge", 10.0), ("Dilution\\Other", 250.0)] {
        let w = dilution.writes.iter().find(|w| w.folder == folder).unwrap_or_else(|| panic!("{folder}: {:?}", dilution.writes));
        assert!(close(w.volume, v) && w.units.len() == 2, "{folder}: {} m³, {} units", w.volume, w.units.len());
    }
    assert!(opened.steps.iter().filter(|c| ["initialise", "join_benches", "loss", "rom"].contains(&c.step.as_str())).all(|c| c.writes.is_empty()), "steps that write nothing here");
    // What each built-in step reads of the units (decision 0084): dilution its thickness, volume, area and length (edge
    // dilution runs along the block); final the volume and the quality; the column as input nothing.
    let read = |step: &str| opened.steps.iter().find(|c| c.step == step).unwrap().fields_read.clone();
    // A Move step's script says what it reads (0115): no fields are listed for it, as for a formula's own.
    assert!(read("dilution").is_empty() && read("loss").is_empty());
    assert_eq!(read("final"), ["volume", "ash"]);
    assert_eq!(read("initialise"), ["thickness", "area"]);
    assert!(opened.steps[0].fields_read.is_empty() && read("rom").is_empty());

    // final: ROM coal, A's and B's.
    let last = opened.steps.iter().find(|c| c.step == "final").unwrap();
    let rom_coal = last.writes.iter().find(|w| w.folder == "ROM\\Coal").unwrap_or_else(|| panic!("{:?}", last.writes));
    assert!(close(rom_coal.volume, 10_854.0 + 15_906.0), "{}", rom_coal.volume);

    // Every folder's writes over the steps are the table's total for it (one block, so the table is this column's).
    let mut written: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    for cell in &opened.steps {
        for w in &cell.writes {
            *written.entry(w.folder.clone()).or_default() += w.volume;
        }
    }
    for (folder, v) in &written {
        let path = format!("{folder}\\volume");
        assert!(close(total(&t, &path), *v), "{path}: table {} written {v}", total(&t, &path));
    }
    // And no volume in the table that no step wrote (the summary is the table's own, worked from the folders).
    let unwritten: Vec<&str> = t
        .columns
        .iter()
        .map(|c| c.name.as_str())
        .filter(|n| n.ends_with("\\volume") && !n.starts_with("Summary\\"))
        .filter(|n| !written.contains_key(n.trim_end_matches("\\volume")) && total(&t, n) != 0.0)
        .collect();
    assert!(unwritten.is_empty(), "{unwritten:?}");
}

/// Floor loss 0.2 m alone: A's 1,000 m³ goes into A-B, written in ROM waste on A-B's leaf (B's), its first unit; B's goes
/// into the waste below, and is ROM waste on its leaf, coal lost. ROM coal A 9,000 m³ and B 14,000 m³; ROM waste on B's
/// leaf A-B's 25,000 + A's 1,000 m³. The 20,000 m³ of waste below B, the last coal, is underburden, not mined.
#[test]
fn a_loss_is_rom_waste_where_it_went() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0, 0.2, 0.0, 0.0], [0.0; 4], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    assert!(close(at_seam(&t, Some("A"), "ROM\\Coal\\volume"), 9_000.0) && close(at_seam(&t, Some("B"), "ROM\\Coal\\volume"), 14_000.0));
    assert!(close(at_seam(&t, Some("B"), "ROM\\Waste\\volume"), 26_000.0) && close(at_seam(&t, None, "ROM\\Waste\\volume"), 1_000.0));
    assert!(close(total(&t, "ROM\\Coal\\volume") + total(&t, "ROM\\Waste\\volume"), 120_000.0 - 20_000.0));
}

/// No waste below B: 10 m of underburden goes under it, and B's floor dilution of 0.1 m (500 m³) comes from it. ROM coal B
/// takes it, 15,500 m³, and it's reported as out-of-model volume on B's leaf; the rest of the underburden is never
/// written. B, the lowest record, is where it's accounted (Tim, 22 November: "just the lowest record but with ROM waste
/// component"): its balance's coal from outside is the 500 m³, the block balances, and no record is without a seam.
#[test]
fn underburden_taken_into_rom_is_out_of_model_volume() {
    let mut s = session();
    let ids: Vec<ObjectId> = loss_column(&mut s).into_iter().take(4).collect();
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0; 4], [0.0, 0.1, 0.0, 0.0], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    assert!(close(at_seam(&t, Some("B"), "ROM\\Coal\\volume"), 15_500.0));
    assert!(close(at_seam(&t, Some("B"), "Summary\\Out of model\\volume"), 500.0));
    assert!(close(total(&t, "ROM\\Coal\\volume") + total(&t, "ROM\\Waste\\volume"), 100_000.0 + 500.0), "the blocks and the underburden taken");
    assert!(notes_of(&record, Code::ReservesUnderburden).iter().any(|n| n == "1 unit underburden taken into ROM coal, out of model, 500.0 m3"), "{:?}", notes_of(&record, Code::ReservesUnderburden));
    assert!(texts(&t, "seam").iter().all(|w| w.as_deref().is_some_and(|w| !w.is_empty())), "no record without a seam: {:?}", texts(&t, "seam"));
    assert!(close(at_seam(&t, Some("B"), "Summary\\Balance\\Coal\\from_outside"), 500.0), "from outside on the lowest record");
    for part in ["Coal", "Waste", "Total"] {
        let off = total(&t, &format!("Summary\\Balance\\{part}\\unaccounted_rom"));
        assert!(off.abs() < 1e-6, "{part}: the block balances, off {off}");
    }
}

/// Section A-B (A ash 10 %, B ash 12 %, the parting between): with aggregate_sections yes, A's and B's ROM coal carry the
/// section's ash; without, their own.
#[test]
fn aggregate_sections_puts_the_section_s_quality_on_its_coal() {
    let mut s = session();
    let ids = section_column(&mut s);
    let csv = |yes: &str| format!("when material,rd (t/m3),ash_default (%),min_parting (m),ws_strip_ratio,min_coal_thickness (m),insitu_ash_cutoff (%),roof_loss (m),floor_loss (m),edge_loss (m),other_loss (%),roof_dilution (m),floor_dilution (m),edge_dilution (m),other_dilution (%),aggregate_sections\nwaste,2.3,80,,,,,,,,,,,,,\ncoal,,,1,0.5,0.45,30,0,0,0,0,0,0,0,0,{yes}\n");
    let flow_own = flow(&mut s, final_steps(), &csv(""));
    let record = s.run("reserves.run", json!({ "dataflow": flow_own, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let (a, b) = (at_seam(&t, Some("A"), "ROM\\Coal\\ash"), at_seam(&t, Some("B"), "ROM\\Coal\\ash"));
    assert!(close(a, 10.0), "{a}");
    let flow_agg = flow(&mut s, final_steps(), &csv("yes"));
    let record = s.run("reserves.run", json!({ "dataflow": flow_agg, "blocks": ids, "stack": SECTION_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let (a2, b2) = (at_seam(&t, Some("A"), "ROM\\Coal\\ash"), at_seam(&t, Some("B"), "ROM\\Coal\\ash"));
    assert!(close(a2, b2) && a2 > 10.0 && a2 < 80.0, "{a2} {b2}, own {a} {b}");
    assert!(close(at_seam(&t, Some("A"), "ROM\\Clean coal\\ash"), at_seam(&t, Some("B"), "ROM\\Clean coal\\ash")) && at_seam(&t, Some("A"), "ROM\\Clean coal\\ash") < 12.0, "clean coal its coal's own average");
}

/// Clean coal at its section's average, by tonnes (decision 0077, 7c part 2; Tim: qualities are weighed by tonnes). One
/// section of A (2 m, 10,000 m³, RD 1.3, ash 10 %) and B (1.5 m, 7,500 m³, RD 1.6, ash 20 %) joined over a 0.3 m parting:
/// with `clean_coal_average` yes, each ply's clean coal carries (10 × 13,000 + 20 × 12,000) ÷ 25,000 = 14.8 %, not the
/// 14.29 % a volume average would give; without, its own.
#[test]
fn clean_coal_takes_its_section_s_average_by_tonnes() {
    let mut s = session();
    let rows: [(&str, f64, f64, &str, &str, f64, f64); 5] =
        [("OB", 40.0, 50.0, "waste", "A", 0.0, 0.0), ("A", 38.0, 40.0, "coal", "A", 1.3, 10.0), ("A-B", 37.7, 38.0, "waste", "B", 0.0, 0.0), ("B", 36.2, 37.7, "coal", "B", 1.6, 20.0), ("below B", 30.0, 36.2, "waste", "", 0.0, 0.0)];
    let ids: Vec<ObjectId> = rows
        .iter()
        .map(|&(h, z0, z1, material, seam, rd, ash)| {
            let mut a = json!({ "strip": 1.0, "block": "B1", "horizon": h, "material": material, "seam": seam });
            if material == "coal" {
                a["rd"] = json!(rd);
                a["ash"] = json!(ash);
            }
            box_solid(&mut s, &format!("1_B1_{h}"), 0.0, (z0, z1), a)
        })
        .collect();
    s.run("solid.measure", json!({ "solids": ids })).unwrap();
    let stack = ["OB", "A", "A-B", "B", "below B"];
    let csv = |yes: &str| format!("when material,rd (t/m3),ash_default (%),min_parting (m),ws_strip_ratio,min_coal_thickness (m),roof_loss (m),floor_loss (m),edge_loss (m),other_loss (%),roof_dilution (m),floor_dilution (m),edge_dilution (m),other_dilution (%),clean_coal_average\nwaste,2.3,80,,,,,,,,,,,,\ncoal,,,1,0.5,0.45,0,0,0,0,0,0,0,0,{yes}\n");
    let clean = |s: &mut Session, yes: &str| {
        let flow = flow(s, final_steps(), &csv(yes));
        let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": stack, "layer": "reserves" })).unwrap();
        let t = table(s, created(&record)[0]);
        (at_seam(&t, Some("A"), "ROM\\Clean coal\\ash"), at_seam(&t, Some("B"), "ROM\\Clean coal\\ash"))
    };
    let (a, b) = clean(&mut s, "");
    assert!(close(a, 10.0) && close(b, 20.0), "each its own: {a} {b}");
    let (a, b) = clean(&mut s, "yes");
    let by_tonnes = (10.0 * 13_000.0 + 20.0 * 12_000.0) / 25_000.0;
    assert!(close(a, by_tonnes) && close(b, by_tonnes), "{a} {b} against {by_tonnes}");
}

/// The loss column's dataflow with moistures, every step to `final`: coal at Mad 3 %, Mis 8 %, Mrom 10 %, A-B giving A
/// 0.1 m of floor dilution. Saved as `Reserves`.
fn rom_moist_flow(s: &mut Session) -> ObjectId {
    rom_moist_flow_from(s, ROM_MOIST_CSV)
}

const ROM_MOIST_CSV: &str = "when material,rd (t/m3),ash_default (%),mad (%),mis (%),mrom (%),min_parting (m),ws_strip_ratio,min_coal_thickness (m),roof_loss (m),floor_loss (m),edge_loss (m),other_loss (%),roof_dilution (m),floor_dilution (m),edge_dilution (m),other_dilution (%)\nwaste,2.3,80,,,,,,,,,,,,,,\ncoal,,,3,8,10,1,0.5,0.5,0,0,0,0,0,0.1,0,0\n";

/// The same dataflow reading these assumptions.
fn rom_moist_flow_from(s: &mut Session, csv: &str) -> ObjectId {
    let table_id = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": csv })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
            { "name": "mad", "kind": "moisture", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "mad" },
            { "name": "rd_is", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "worked" },
            { "name": "rd_rom", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "worked" },
            { "name": "mis", "kind": "moisture", "rule": { "by": "weighted_by", "field": "volume", "times": "rd_is" }, "from": "attribute", "attribute": "mis" },
            { "name": "mrom", "kind": "moisture", "rule": { "by": "weighted_by", "field": "volume", "times": "rd_rom" }, "from": "parameter", "column": "mrom" },
        ],
        "steps": [
            { "step": "initialise" }, { "step": "in_situ" }, { "step": "join_benches" }, { "step": "working_sections" }, { "step": "rom_loss" },
            { "step": "rom_dilution" }, { "step": "rom_ash_cutoff" }, { "step": "rom" }, { "step": "final" }
        ],
        "parameters": [table_id],
    });
    created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0]
}

/// Coal at Mad 3 %, Mis 8 %, Mrom 10 %; A-B gives A 500 m³ of floor dilution. The dilution, with no moisture of its own,
/// takes A's (said), so its ROM density is 2.3 × 0.92 ÷ 0.90; A's ROM tonnes are its coal's 10,000 m³ at its in situ
/// density × 0.92 ÷ 0.90 and the dilution's 500 m³ at that, and A's ash on the ROM basis is its air-dried ash
/// × 0.90 ÷ 0.97.
#[test]
fn rom_gives_dilution_its_coal_s_moisture_and_works_rom_tonnes() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = rom_moist_flow(&mut s);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let dis = 1.4 * 0.97 / (1.0 + 1.4 * 0.05 - 0.08);
    let tonnes = 10_000.0 * dis * 0.92 / 0.90 + 500.0 * 2.3 * 0.92 / 0.90;
    let got = at_seam(&t, Some("A"), "ROM\\Coal\\tonnes");
    assert!(close(got, tonnes), "{got} against {tonnes}");
    // Said by the starter's rom_qualities formula (decision 0077, 7c part 2).
    let said = notes_of(&record, Code::ReservesFormulaSaid);
    for m in ["mad", "mis", "mrom"] {
        assert!(said.iter().any(|n| n.ends_with(&format!("dilution and partings given their coal's {m}, 1000.0 m3")) || n.contains(&format!("given their coal's {m}"))), "{m}: {said:?}");
    }
    assert!(at_seam(&t, Some("A"), "ROM\\Coal\\ash_rom").is_finite() && at_seam(&t, Some("A"), "ROM\\Coal\\ash_rom") > 0.0);
}

/// Coal in seam A given an Mrom of 10 %, coal in B none: B's leaf holds 15,500 m³ of ROM coal and no ROM tonnes, so a
/// total of ROM tonnes, and the strip ratio on it, would count A alone against both seams' waste. That's warned of with
/// the leaves and their volume, and kept on the table; A's tonnes are as they are with every Mrom given.
#[test]
fn coal_with_a_volume_and_no_rom_tonnes_is_warned_of_and_kept_on_the_table() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let csv = ROM_MOIST_CSV.replace("when material,", "when material,when seam,").replace("\nwaste,", "\nwaste,,").replace("\ncoal,,,3,8,10,", "\ncoal,A,,,3,8,10,");
    let flow = rom_moist_flow_from(&mut s, &format!("{csv}coal,,,,3,8,,1,0.5,0.5,0,0,0,0,0,0.1,0,0\n"));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let dis = 1.4 * 0.97 / (1.0 + 1.4 * 0.05 - 0.08);
    let a = at_seam(&t, Some("A"), "ROM\\Coal\\tonnes");
    assert!(close(a, 10_000.0 * dis * 0.92 / 0.90 + 500.0 * 2.3 * 0.92 / 0.90), "{a}");
    let seams = texts(&t, "seam");
    let b = (0..t.rows()).find(|&i| seams[i].as_deref() == Some("B")).unwrap();
    assert!(close(value(&t, b, "ROM\\Coal\\volume").unwrap(), 15_500.0) && value(&t, b, "ROM\\Coal\\tonnes").is_none());
    let said = notes_of(&record, Code::ReservesNoTonnes);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("ROM\\Coal 1 of 2 leaves (15500.0 m3)") && said[0].contains("Scheduled\\Coal 1 of 2 leaves (15500.0 m3)"), "{}", said[0]);
    assert!(texts(&t, "Summary\\Audit\\tonnes").iter().all(|w| w.as_deref().is_some_and(|w| w.contains("ROM\\Coal 1 of 2 leaves"))));
}

/// No coal given an Mrom at all: no leaf has a ROM density, and ROM coal's tonnes are by the in situ density (A's
/// 10,000 m³ of coal at its in situ density and 500 m³ of dilution at 2.3). That's said, and kept on the table; with every
/// Mrom given nothing is.
#[test]
fn rom_tonnes_by_the_in_situ_density_for_want_of_an_mrom_are_said() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = rom_moist_flow_from(&mut s, &ROM_MOIST_CSV.replace(",3,8,10,", ",3,8,,"));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let dis = 1.4 * 0.97 / (1.0 + 1.4 * 0.05 - 0.08);
    let a = at_seam(&t, Some("A"), "ROM\\Coal\\tonnes");
    assert!(close(a, 10_000.0 * dis + 500.0 * 2.3), "{a}");
    let said = notes_of(&record, Code::ReservesNoTonnes);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("no leaf has a rd_rom, so tonnes are by the in situ density in ") && said[0].contains("ROM\\Coal"), "{}", said[0]);
    assert!(texts(&t, "Summary\\Audit\\tonnes")[0].as_deref().is_some_and(|w| w.contains("in situ density")));

    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = rom_moist_flow(&mut s);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert!(notes_of(&record, Code::ReservesNoTonnes).is_empty());
    assert!(table(&s, created(&record)[0]).column("Summary\\Audit\\tonnes").is_none());
}

/// A box in plan `u0..u1` along and `v0..v1` across, turned `deg` at mine coordinates, from RL 30 to 32.
fn turned_box(s: &mut Session, name: &str, deg: f64, (u0, u1): (f64, f64), (v0, v1): (f64, f64), attributes: serde_json::Value) -> ObjectId {
    let (c, sn) = (deg.to_radians().cos(), deg.to_radians().sin());
    let vertices: Vec<[f64; 3]> = (0..8)
        .map(|i| {
            let u = if i & 1 == 1 { u1 } else { u0 };
            let v = if i >> 1 & 1 == 1 { v1 } else { v0 };
            [E + u * c - v * sn, N + u * sn + v * c, if i >> 2 & 1 == 1 { 32.0 } else { 30.0 }]
        })
        .collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": name, "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
    s.run("test.tag", json!({ "object": id, "attributes": attributes })).unwrap();
    id
}

/// Length is along the strip, width across it (Tim, 15 November 2026). Strip 1 is three blocks 50 m along and 80 m across,
/// turned 30°: each is 50 m long and 80 m wide, though 80 m is its longer side. A fourth block in another pit's strip 1,
/// 200 m away, isn't part of that strip: on its own, as is a block with no strip, its longer side is its length.
#[test]
fn length_is_along_the_strip_and_width_across_it() {
    let mut s = session();
    let strip: Vec<ObjectId> = (0..3)
        .map(|k| turned_box(&mut s, &format!("B{k}"), 30.0, (50.0 * k as f64, 50.0 * (k + 1) as f64), (0.0, 80.0), json!({ "strip": 1.0, "block": format!("B{k}") })))
        .collect();
    let other_pit = turned_box(&mut s, "other", 30.0, (0.0, 50.0), (200.0, 280.0), json!({ "pit": "North", "strip": 1.0 }));
    let loose = turned_box(&mut s, "loose", 30.0, (0.0, 50.0), (400.0, 480.0), json!({}));
    let mut ids = strip.clone();
    ids.extend([other_pit, loose]);
    let record = s.run("solid.measure", json!({ "solids": ids })).unwrap();
    assert!(record.messages[0].contains("length along each of 2 strips and width across; 1 block with no strip measured on its own"), "{}", record.messages[0]);
    let n = |id: ObjectId, k: &str| match s.project().object(id).unwrap().attributes.get(k) {
        Some(zd_core::AttrValue::Number(v)) => *v,
        other => panic!("{k}: {other:?}"),
    };
    for id in strip {
        assert!((n(id, "length") - 50.0).abs() < 1e-9 && (n(id, "width") - 80.0).abs() < 1e-9, "{} {}", n(id, "length"), n(id, "width"));
    }
    for id in [other_pit, loose] {
        assert!((n(id, "length") - 80.0).abs() < 1e-9 && (n(id, "width") - 50.0).abs() < 1e-9, "{} {}", n(id, "length"), n(id, "width"));
    }
}

/// No waste below B: B's 0.2 m floor loss (1,000 m³) goes into the underburden, which has no leaf, so it's ROM waste on
/// B's own leaf; no leaf without a seam is written.
#[test]
fn a_loss_into_the_underburden_is_rom_waste_on_its_own_leaf() {
    let mut s = session();
    let ids: Vec<ObjectId> = loss_column(&mut s).into_iter().take(4).collect();
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0, 0.2, 0.0, 0.0], [0.0; 4], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    assert!(texts(&t, "seam").iter().all(Option::is_some), "{:?}", texts(&t, "seam"));
    assert!(close(at_seam(&t, Some("B"), "ROM\\Coal\\volume"), 14_000.0));
    assert!(close(at_seam(&t, Some("B"), "ROM\\Waste\\volume"), 25_000.0 + 1_000.0 + 1_000.0), "A-B's own, A's floor loss into it and B's own floor loss: {}", at_seam(&t, Some("B"), "ROM\\Waste\\volume"));
    assert!(close(total(&t, "ROM\\Coal\\volume") + total(&t, "ROM\\Waste\\volume"), 100_000.0));
}

/// A reserves table carries its levels and their defaults, so each block's solid is matched to the leaf the run put it
/// on (decision 0075): every block of the loss column, which has no `pit`, lands on a leaf the table holds, under Pit.
#[test]
fn a_table_s_leaves_are_matched_to_their_solids() {
    use zd_commands::reserves_view::{breakdown, case_of, leaf_of, level_defaults, levels};
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0; 4], [0.0; 4], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let object = s.project().object(id).unwrap().clone();
    assert!(!object.attributes.contains_key("levels"), "a level's default word is on the level, not in an attribute (0129)");
    let t = table(&s, id);
    assert_eq!(t.levels[0].default.as_deref(), Some("Pit"), "the dataflow's default, written by the run");
    assert!(t.levels[1..].iter().all(|l| l.default.is_none()));
    let (levels, defaults) = (levels(&t), level_defaults(&t));
    assert_eq!(levels, ["pit", "strip", "block", "seam", "bench"]);
    for &b in &ids {
        let solid = s.project().object(b).unwrap();
        let leaf = leaf_of(&levels, &defaults, &solid.attributes);
        assert_eq!(leaf[0], "Pit", "the default where a block has none");
        assert_eq!(case_of(&solid.attributes), "Base");
        assert!(breakdown(&t, &leaf, &[]).is_ok(), "{leaf:?} is a leaf of the table");
    }
    // The block's breakdown: its seams across, its ROM coal and waste the blocks' 120,000 m³ less the 20,000 m³ of waste
    // below the last coal, which is netted off the out-of-model volume.
    let b = breakdown(&t, &["Pit".into(), "1".into(), "B1".into()], &[]).unwrap();
    let total = |f: &str| b.fields.iter().find(|x| x.column == f).and_then(|x| x.values[0]).unwrap_or(0.0);
    assert!(close(total("ROM\\Coal\\volume") + total("ROM\\Waste\\volume"), 100_000.0));
    assert!(close(total("Summary\\Out of model\\volume"), -20_000.0));
}

/// The Dataflow tab run live on a parameter table as edited, not saved (decision 0082, points 4 and 5): roof dilution
/// 0.05 m made 0.10 m doubles each coal's roof dilution, 250 m³ to 500 m³ each, 1,000 m³ in all, and says the table it
/// stood in for; the project keeps its saved table and the saved run still gives 500 m³. A table edited past its own
/// check is refused with its name, and the column is run on nothing half-made.
#[test]
fn a_column_runs_on_a_parameter_table_as_edited_and_the_project_keeps_the_saved_one() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let node = ["Pit", "1", "B1"].map(String::from).to_vec();
    let Body::Dataflow(d) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    let table = d.parameters[0];
    let revision = s.project().object(table).unwrap().revision;
    let roof = |c: &zd_commands::builtin::ColumnSteps| c.steps.iter().flat_map(|v| &v.writes).filter(|w| w.folder == r"Dilution\Roof").map(|w| w.volume).sum::<f64>();

    let edited = zd_core::ParameterTable::from_csv(&dilution_csv([0.0; 4], [0.10, 0.1, 0.02, 1.0], "")).unwrap();
    let unsaved = Unsaved { dataflow: None, tables: vec![(table, std::sync::Arc::new(edited))] };
    let live = table_column(s.project(), s.log(), id, &node, &unsaved).unwrap();
    assert!(close(roof(&live), 1_000.0), "{}", roof(&live));
    assert!(live.edited && live.unsaved == ["assumptions"], "{:?}", live.unsaved);
    // Where a setting read is edited (decision 0082, point 7): each table read, by id.
    assert_eq!((live.tables.clone(), live.table_ids.clone()), (vec!["assumptions".to_string()], vec![Some(table)]));

    let saved = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
    assert!(close(roof(&saved), 500.0) && !saved.edited && saved.unsaved.is_empty());
    assert_eq!(s.project().object(table).unwrap().revision, revision, "nothing kept");

    // A table edited past its own check: refused with its name.
    let mut broken = zd_core::ParameterTable::from_csv(&dilution_csv([0.0; 4], [0.10, 0.1, 0.02, 1.0], "")).unwrap();
    broken.columns.push(broken.columns[0].clone());
    let err = table_column(s.project(), s.log(), id, &node, &Unsaved { dataflow: None, tables: vec![(table, std::sync::Arc::new(broken))] }).unwrap_err();
    assert!(err.to_string().starts_with("assumptions as edited: "), "{err}");
}

// Decision 0082, workstream 4: workings for the rest of the built-in steps.

/// `final` on the 4c column (dilution only, roof 0.05 m, floor 0.1 m, edge 0.02 m, other 1 %): A's coal, 10,000 m³, goes
/// to ROM coal on its own leaves; the roof dilution cut for A, 250 m³, on A's; every ROM coal line added up is the
/// table's 10,854 + 15,906 m³; A's clean coal is its 10,000 m³; OB's ROM waste is what dilution left, 50,000 − 250 − 4 −
/// 100 = 49,646 m³, on its own leaves; the 19,500 m³ below B, model waste below the last coal, is netted off out of
/// model. To 1e-9 relative.
#[test]
fn final_writes_where_each_unit_goes_for_the_notebook() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let opened = table_column(s.project(), s.log(), created(&record)[0], &["Pit".to_string(), "1".to_string(), "B1".to_string()], &Unsaved::default()).unwrap();
    let at = opened.steps.iter().position(|c| c.step == "final").unwrap();
    let (before, cell) = (&opened.steps[at - 1], &opened.steps[at]);
    let one = |unit: u32, what: &str| {
        let lines = worked(cell, unit, what);
        assert_eq!(lines.len(), 1, "{what} on {unit}: {:?}", cell.workings);
        lines[0].clone()
    };
    let a = unit_in(before, "A");
    let rom = one(a, "ROM coal");
    assert!(close(rom.value.unwrap(), 10_000.0) && rom.sum == "A coal", "{rom:?}");
    assert_eq!(rom.then.as_deref(), Some("ROM\\Coal and Scheduled\\Coal, section 2 coal A on its own leaves"));
    let roof = before.units.iter().find(|u| u.horizon == "OB" && u.became.as_deref() == Some("dilution (roof)")).unwrap().id;
    let r = one(roof, "ROM coal");
    assert!(close(r.value.unwrap(), 250.0), "{r:?}");
    assert_eq!(r.then.as_deref(), Some("ROM\\Coal and Scheduled\\Coal, section 2 coal A, on A coal's leaves"));
    let all: f64 = cell.workings.iter().filter(|w| w.what == "ROM coal").map(|w| w.value.unwrap()).sum();
    assert!(close(all, 10_854.0 + 15_906.0), "{all}");
    let clean = one(a, "clean coal");
    assert!(close(clean.value.unwrap(), 10_000.0) && clean.then.as_deref() == Some("ROM\\Clean coal"), "{clean:?}");
    let ob = one(unit_in(before, "OB"), "ROM waste");
    assert!(close(ob.value.unwrap(), 49_646.0), "{ob:?}");
    assert_eq!(ob.then.as_deref(), Some("ROM\\Waste and Scheduled\\Waste, on its own leaves"));
    let below = one(unit_in(before, "below B"), "out of model");
    assert!(close(below.value.unwrap(), -19_500.0), "{below:?}");
    assert_eq!(below.then.as_deref(), Some("not mined: taken as underburden, netted off Summary\\Out of model"));
}

/// `join_benches` and `in_situ` on B2's column: U's benches 18 and 16, 10,000 m³ each, join into one unit of 20,000 m³,
/// each bench's share 0.5, said on both benches and the unit they made; `in_situ` writes each unit's volume to its folder
/// (this dataflow has no in situ density), and the underburden, outside the model, isn't written.
#[test]
fn join_benches_and_in_situ_write_their_workings_for_the_notebook() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let project = s.project();
    let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
    let views = reserves_preview(&get, &p, "Base", &["Pit".to_string(), "3".to_string(), "B2".to_string()]).unwrap();
    let at = views.iter().position(|v| v.step == "join_benches").unwrap();
    let benches: Vec<u32> = views[at - 1].units.iter().filter(|u| u.horizon == "U").map(|u| u.id).collect();
    let joined = views[at].units.iter().find(|u| u.horizon == "U").unwrap().id;
    assert_eq!(benches.len(), 2);
    for unit in [benches[0], benches[1], joined] {
        let lines = worked(&views[at], unit, "join");
        assert_eq!(lines.len(), 1, "{unit}: {:?}", views[at].workings);
        assert_eq!(lines[0].sum, "U bench 18 10,000 m³ + bench 16 10,000 m³");
        assert!(close(lines[0].value.unwrap(), 20_000.0));
        assert_eq!(lines[0].then.as_deref(), Some("one unit, U (2 benches), each bench's in situ share kept to write it back: 18 0.5, 16 0.5"));
    }

    let at = views.iter().position(|v| v.step == "in_situ").unwrap();
    for u in &views[at - 1].units {
        let lines = worked(&views[at], u.id, "in situ");
        assert_eq!(lines.len(), 1, "{}: {:?}", u.horizon, views[at].workings);
        if u.horizon == "underburden" {
            assert_eq!((lines[0].value, lines[0].then.as_deref()), (None, Some("not written")));
        } else {
            assert!(close(lines[0].value.unwrap(), u.values["volume"]), "{}", u.horizon);
            assert_eq!(lines[0].then.as_deref(), Some(if u.material == "coal" { "Insitu\\Coal" } else { "Insitu\\Waste" }));
        }
    }
}

/// `in_situ` with the starter densities: each coal unit's in situ tonnes are its volume × its rd_is; U's (RD 1.4, Mad 3 %,
/// Mis 8 %) at 1.358 ÷ 0.99 t/m³, said 1.3717. To 1e-9 relative.
#[test]
fn in_situ_writes_each_unit_s_tonnes_for_the_notebook() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = moist_flow(&mut s, "when material,rd (t/m3),mad (%),mis (%),mrom (%),underburden_thickness (m)\nwaste,2.3,,,,0\ncoal,,3,8,10,\n");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let opened = table_column(s.project(), s.log(), created(&record)[0], &["Pit".to_string(), "3".to_string(), "B1".to_string()], &Unsaved::default()).unwrap();
    let at = opened.steps.iter().position(|c| c.step == "in_situ").unwrap();
    let coal: Vec<&zd_commands::builtin::UnitView> = opened.steps[at - 1].units.iter().filter(|u| u.material == "coal").collect();
    assert!(!coal.is_empty());
    for u in coal {
        let lines = worked(&opened.steps[at], u.id, "in situ tonnes");
        assert_eq!(lines.len(), 1, "{}: {:?}", u.horizon, opened.steps[at].workings);
        assert!(close(lines[0].value.unwrap(), u.values["volume"] * u.values["rd_is"]), "{}: {:?}", u.horizon, lines[0]);
        if u.horizon == "U" {
            assert!(close(u.values["rd_is"], 1.358 / 0.99));
            assert!(lines[0].sum.ends_with("rd_is 1.3717 t/m³"), "{}", lines[0].sum);
        }
    }
}

// Decision 0085: a reserves table's blocks run again into it, a block, a strip or every block.

/// Waste RD 2.3 run into the table, then the assumptions saved with waste RD 2.5. B1 run again: the same table, its next
/// revision, as many rows; B1's waste written at 2.5 and B2's left at 2.3. B1's column is read against the run again
/// (nothing changed since) and B2's against the first run (the assumptions changed since). Every block run again: B2 at
/// 2.5 too, and nothing changed for either. An undo puts B2 back at 2.3.
#[test]
fn a_table_s_blocks_run_again_into_it_a_block_or_all() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let csv = |rd: f64| format!("when material,rd (t/m3),mad (%),mis (%),mrom (%),underburden_thickness (m)\nwaste,{rd},,,,0\ncoal,,3,8,10,\n");
    let flow = moist_flow(&mut s, &csv(2.3));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let before = table(&s, id);
    let revision = s.project().object(id).unwrap().revision;
    let Body::Dataflow(d) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    let assumptions = d.parameters[0];
    s.run("parameters.save", json!({ "table": assumptions, "name": "assumptions", "csv": csv(2.5) })).unwrap();

    // The waste RDs written for a block, by its rows.
    let waste_rd = |t: &Table, block: &str| -> Vec<f64> {
        let blocks = texts(t, "block");
        (0..t.rows()).filter(|&r| blocks[r].as_deref() == Some(block)).filter_map(|r| value(t, r, &at(WASTE, "rd"))).collect()
    };
    let column = |block: &str| ["Pit", "3", block].map(String::from).to_vec();
    let changed = |s: &Session, block: &str| table_column(s.project(), s.log(), id, &column(block), &Unsaved::default()).unwrap().changed;
    assert!(waste_rd(&before, "B1").iter().chain(&waste_rd(&before, "B2")).all(|&rd| close(rd, 2.3)));
    assert_eq!(changed(&s, "B2"), ["assumptions"], "the assumptions changed since the table was made");

    let p = rerun_params(s.project(), s.log(), id, &column("B1")).unwrap();
    let again = s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    assert!(created(&again).is_empty(), "no new table");
    let after = table(&s, id);
    assert_eq!(s.project().object(id).unwrap().revision, revision + 1);
    assert_eq!(after.rows(), before.rows());
    let (b1, b2) = (waste_rd(&after, "B1"), waste_rd(&after, "B2"));
    assert!(!b1.is_empty() && b1.iter().all(|&rd| close(rd, 2.5)), "{b1:?}");
    assert!(!b2.is_empty() && b2.iter().all(|&rd| close(rd, 2.3)), "{b2:?}");
    assert!(changed(&s, "B1").is_empty(), "B1 read against the run again: {:?}", changed(&s, "B1"));
    assert_eq!(changed(&s, "B2"), ["assumptions"], "B2 still read against the first run");
    // A seam of B1 is read against B1's run too.
    let seam = ["Pit", "3", "B1", "U"].map(String::from).to_vec();
    assert!(table_column(s.project(), s.log(), id, &seam, &Unsaved::default()).unwrap().changed.is_empty());

    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    let all = table(&s, id);
    assert!(waste_rd(&all, "B2").iter().all(|&rd| close(rd, 2.5)) && changed(&s, "B2").is_empty() && changed(&s, "B1").is_empty());
    assert_eq!(all.rows(), before.rows());

    s.undo().unwrap();
    assert!(waste_rd(&table(&s, id), "B2").iter().all(|&rd| close(rd, 2.3)), "an undo puts the table back");
}

/// A block that isn't in the table's case, or under nothing there, is refused with what was asked.
#[test]
fn running_again_under_nothing_is_refused() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = moist_flow(&mut s, "when material,rd (t/m3),mad (%),mis (%),mrom (%),underburden_thickness (m)\nwaste,2.3,,,,0\ncoal,,3,8,10,\n");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let p = rerun_params(s.project(), s.log(), id, &["Pit".to_string(), "9".to_string()]).unwrap();
    let err = s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap_err();
    assert!(err.to_string().contains("no blocks of case Base under Pit › 9 to run again into"), "{err}");
}

// Decision 0086, workstream 1: the reserves table's summary, its balance of coal and waste through the stages.

/// The 4c column run through every step to `final`, in situ written, as a table; with a balance column added up over
/// the whole column (one block).
fn balance_of(csv: &str) -> (Table, fn(&Table, &str) -> f64) {
    let mut s = session();
    let ids = loss_column(&mut s);
    let steps = json!([
        { "step": "initialise" }, { "step": "in_situ" }, { "step": "join_benches" }, { "step": "working_sections" }, { "step": "rom_loss" },
        { "step": "rom_dilution" }, { "step": "rom_ash_cutoff" }, { "step": "rom" }, { "step": "final" }
    ]);
    let flow = flow(&mut s, steps, csv);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    (t, balance_total)
}

/// A balance column added up over every leaf.
fn balance_total(t: &Table, path: &str) -> f64 {
    total(t, &format!("Summary\\Balance\\{path}"))
}

/// Dilution only (roof 0.05 m, floor 0.1 m, edge 0.02 m, other 1 %): coal 25,000 m³ and waste 95,000 m³ imported and in
/// situ; to coal, the dilution, A's 250 + 500 + 4 + 100 and B's 250 + 500 + 6 + 150 = 1,760 m³; nothing to waste; ROM coal
/// 25,000 + 1,760 = 26,760 m³ (the table's 10,854 + 15,906); the 19,500 m³ below B, the last coal, not mined; ROM waste
/// 95,000 − 1,760 − 19,500 = 73,740 m³; Scheduled as ROM; and every check zero. To 1e-9 relative.
#[test]
fn the_balance_follows_coal_and_waste_through_dilution() {
    let (t, b) = balance_of(&dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    for (path, want) in [
        ("Coal\\imported", 25_000.0),
        ("Coal\\insitu", 25_000.0),
        ("Coal\\to_coal", 1_760.0),
        ("Coal\\to_waste", 0.0),
        ("Coal\\rom", 26_760.0),
        ("Coal\\scheduled", 26_760.0),
        ("Waste\\imported", 95_000.0),
        ("Waste\\insitu", 95_000.0),
        ("Waste\\to_coal", 1_760.0),
        ("Waste\\not_mined", 19_500.0),
        ("Waste\\rom", 73_740.0),
        ("Total\\imported", 120_000.0),
        ("Total\\not_mined", 19_500.0),
        ("Total\\rom", 100_500.0),
    ] {
        assert!(close(b(&t, path), want), "{path}: {} not {want}", b(&t, path));
    }
    assert!(close(b(&t, "Coal\\rom"), total(&t, "ROM\\Coal\\volume")) && close(b(&t, "Waste\\rom"), total(&t, "ROM\\Waste\\volume")));
    for part in ["Coal", "Waste", "Total"] {
        for check in ["unaccounted_insitu", "unaccounted_rom", "unaccounted_scheduled"] {
            assert!(b(&t, &format!("{part}\\{check}")).abs() < 1e-6, "{part} {check}: {}", b(&t, &format!("{part}\\{check}")));
        }
    }
}

/// Losses only (roof 0.1 m, floor 0.2 m over 5,000 m²): to waste A's 500 + 1,000 and B's 500 + 1,000 = 3,000 m³, coal's
/// and waste's the same move; ROM coal 25,000 − 3,000 = 22,000 m³; ROM waste 95,000 + 3,000 − 20,000 not mined = 78,000
/// m³; every check zero.
#[test]
fn the_balance_follows_coal_lost_to_waste() {
    let (t, b) = balance_of(&dilution_csv([0.1, 0.2, 0.0, 0.0], [0.0; 4], ""));
    for (path, want) in [("Coal\\to_waste", 3_000.0), ("Waste\\to_waste", 3_000.0), ("Coal\\rom", 22_000.0), ("Waste\\not_mined", 20_000.0), ("Waste\\rom", 78_000.0)] {
        assert!(close(b(&t, path), want), "{path}: {} not {want}", b(&t, path));
    }
    assert!(close(b(&t, "Coal\\to_waste"), (["Roof", "Floor", "Edge", "Other", "Thin", "High ROM ash"].iter().map(|k| total(&t, &format!("Loss\\{k}\\volume"))).sum::<f64>())), "to waste is every loss");
    for part in ["Coal", "Waste", "Total"] {
        assert!(b(&t, &format!("{part}\\unaccounted_rom")).abs() < 1e-6, "{part}");
    }
}

/// Clean coal sits under ROM; ROM and Scheduled waste carry no qualities; the ratios add up as ratios of sums (the strip
/// ratio over the column is its ROM waste over its ROM coal tonnes, not an average of leaves' ratios); the audit says
/// the run, its dataflow and its parameter tables with their revisions.
#[test]
fn clean_coal_is_under_rom_and_the_summary_has_ratios_and_an_audit() {
    let (t, _) = balance_of(&dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    let names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"ROM\\Clean coal\\volume") && !names.iter().any(|n| n.starts_with("Clean coal\\")));
    assert!(!names.iter().any(|n| (n.starts_with("ROM\\Waste\\") || n.starts_with("Scheduled\\Waste\\")) && (n.ends_with("\\ash") || n.ends_with("_rom") && !n.ends_with("rd_rom"))), "{names:?}");
    let all: Vec<usize> = (0..t.rows()).collect();
    let strip = zd_commands::reserves_view::add_up_column(&t, "Summary\\Ratios\\strip_ratio", &all).unwrap();
    assert!(close(strip, total(&t, "ROM\\Waste\\volume") / total(&t, "ROM\\Coal\\tonnes")), "{strip}");
    let yield_ = zd_commands::reserves_view::add_up_column(&t, "Summary\\Ratios\\clean_coal_yield", &all).unwrap();
    assert!(close(yield_, total(&t, "ROM\\Clean coal\\tonnes") / total(&t, "ROM\\Coal\\tonnes")), "{yield_}");
    let audit = |name: &str| texts(&t, &format!("Summary\\Audit\\{name}"))[0].clone().unwrap_or_default();
    assert!(audit("run").ends_with(" UTC") && audit("dataflow") == "Reserves r1" && audit("parameters") == "assumptions r1", "{} | {} | {}", audit("run"), audit("dataflow"), audit("parameters"));
    assert!(t.column("Summary\\Audit\\left out").is_none(), "nothing was left out, so nothing is said");
}

/// A dataflow with no in situ step writes no Insitu: the balance checks ROM against what came in, coal 25,000 m³ plus
/// its 1,760 m³ of dilution, and leaves the in situ columns out rather than say a gap that isn't there.
#[test]
fn the_balance_without_an_in_situ_step_checks_rom_against_what_came_in() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = flow(&mut s, final_steps(), &dilution_csv([0.0; 4], [0.05, 0.1, 0.02, 1.0], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    assert!(t.column("Summary\\Balance\\Coal\\insitu").is_none() && t.column("Summary\\Balance\\Coal\\unaccounted_insitu").is_none());
    assert!(close(balance_total(&t, "Coal\\rom"), 26_760.0));
    for part in ["Coal", "Waste", "Total"] {
        assert!(balance_total(&t, &format!("{part}\\unaccounted_rom")).abs() < 1e-6, "{part}");
    }
}

// Decision 0086, workstream 3: a block's width, dip and centroid in the starter dataflow.

/// The starter dataflow reads each block's width, dip and centroid as solid.measure wrote them: width a length, dip and
/// width a column's largest, the centroid by volume.
#[test]
fn the_starter_reads_each_block_s_width_dip_and_centroid() {
    let model = zd_core::SeamModel {
        folder: String::new(),
        density: "rd".into(),
        tolerance: 0.0,
        lattice: zd_core::Lattice { origin: [0.0; 2], cell_size: [1.0; 2], cols: 1, rows: 1 },
        no_seam: None,
        z_range: None,
        horizons: Vec::new(),
        issues: Vec::new(),
    };
    let (_, flow) = zd_commands::builtin::dataflow_starter(&model);
    let field = |name: &str| flow.fields.iter().find(|f| f.field.name == name).unwrap_or_else(|| panic!("no {name}"));
    for (name, add_up) in [("width", "block"), ("dip", "block"), ("centroid_x", "weighted_by"), ("centroid_y", "weighted_by"), ("centroid_z", "weighted_by")] {
        let f = field(name);
        assert_eq!(serde_json::to_value(&f.field.rule).unwrap()["by"], add_up, "{name}");
        assert_eq!(serde_json::to_value(&f.source).unwrap()["attribute"], name, "{name} read from the block");
    }
}

/// The 4c column's blocks, 100 m by 50 m and flat, measured and run with width, dip and centroid fields: OB, from RL 40
/// to 50, 50 m wide, dipping 0°, its centroid at RL 45; A, RL 38 to 40, at RL 39. Dip and width are written with no
/// add-up rule, as thickness is (the Reserves table tab adds them up by block), the centroid by volume.
#[test]
fn a_run_writes_each_block_s_width_dip_and_centroid() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let table_id = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": dilution_csv([0.0; 4], [0.0; 4], "") })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "length", "kind": "length", "rule": { "by": "block", "total": "own" }, "from": "attribute", "attribute": "length" },
            { "name": "width", "kind": "length", "rule": { "by": "block", "total": "by_area" }, "from": "attribute", "attribute": "width" },
            { "name": "dip", "kind": "other", "rule": { "by": "block", "total": "by_area" }, "from": "attribute", "attribute": "dip" },
            { "name": "centroid_z", "kind": "other", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "centroid_z" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "in_situ" }],
        "parameters": [table_id],
    });
    let flow = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0];
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let seams = texts(&t, "seam");
    let ob = (0..t.rows()).find(|&i| value(&t, i, &at(WASTE, "volume")).is_some_and(|v| close(v, 50_000.0)) && seams[i].as_deref() == Some("A")).expect("OB's leaf");
    assert!(close(value(&t, ob, &at(WASTE, "width")).unwrap(), 50.0) && value(&t, ob, &at(WASTE, "dip")).unwrap().abs() < 1e-9);
    assert!(close(value(&t, ob, &at(WASTE, "centroid_z")).unwrap(), 45.0));
    let a = (0..t.rows()).find(|&i| value(&t, i, &at(COAL, "volume")).is_some_and(|v| close(v, 10_000.0))).expect("A's leaf");
    assert!(close(value(&t, a, &at(COAL, "centroid_z")).unwrap(), 39.0));
    let col = |name: &str| t.column(&at(WASTE, name)).unwrap();
    let by_area = Some(zd_core::FieldRule::block_by_area());
    assert!(col("dip").rule == by_area && col("width").rule == by_area && col("centroid_z").rule == Some(zd_core::FieldRule::by_volume()), "a width and a dip a block's own, averaged by area");
    assert_eq!((col("dip").unit.as_str(), col("centroid_z").unit.as_str()), ("deg", "m"));
}

/// What the Reserves table's Main fields shows beside each folder's tonnes (app review brief, 17 Nov, item 2): the
/// density those tonnes are on. ROM and Scheduled on the ROM density, any other folder with an in situ density on it,
/// else on the RD (`densityOfTonnes` in `app/src/panels/reservesTable.ts` picks the same). On every leaf of the loss
/// column run to `final` with moistures, volume × that density is the folder's tonnes to 1e-9, and the air-dried tonnes
/// are volume × `tonnes_ad_per_m3`.
#[test]
fn every_folder_s_tonnes_are_its_volume_by_the_density_main_fields_shows() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = rom_moist_flow(&mut s);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let folders: Vec<String> = t.columns.iter().filter_map(|c| c.name.strip_suffix(r"\tonnes").map(str::to_string)).collect();
    assert!(folders.len() >= 6, "{folders:?}");
    let mut checked = 0;
    let at = |folder: &str, f: &str| format!(r"{folder}\{f}");
    for folder in &folders {
        let has = |f: &str| t.column(&at(folder, f)).is_some();
        let rom = folder.starts_with("ROM\\") || folder.starts_with("Scheduled\\");
        let density = if rom && has("rd_rom") { "rd_rom" } else if has("rd_is") { "rd_is" } else { "rd" };
        for i in 0..t.rows() {
            let (Some(v), Some(tonnes)) = (value(&t, i, &at(folder, "volume")), value(&t, i, &at(folder, "tonnes"))) else { continue };
            let d = value(&t, i, &at(folder, density)).unwrap_or_else(|| panic!("{folder} {density} on leaf {i}"));
            assert!((v * d - tonnes).abs() <= 1e-9 * tonnes.abs().max(1.0), "{folder}: {v} x {density} {d} against {tonnes}");
            if let (Some(ad), Some(per)) = (value(&t, i, &at(folder, "tonnes_ad")), value(&t, i, &at(folder, "tonnes_ad_per_m3"))) {
                assert!((v * per - ad).abs() <= 1e-9 * ad.abs().max(1.0), "{folder}: air dried");
            }
            checked += 1;
        }
    }
    assert!(checked > 10, "{checked} leaves checked");
}

/// A project saved before the rename (app review brief, 17 Nov, item 2): its dataflow has `rd_adt` where the starter now
/// has `tonnes_ad_per_m3`. Opened, the dataflow is renamed by a `dataflow.save` run, said in the open notes and waiting to
/// be saved, and it gives the same reserves table as the dataflow saved with the new name.
#[test]
fn a_dataflow_saved_with_rd_adt_opens_renamed_and_gives_the_same_table() {
    let dir = std::env::temp_dir().join(format!("zd-reserves-renamed-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("older.zdp");
    let mut s = session();
    let ids = loss_column(&mut s);
    let flow = rom_moist_flow(&mut s);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let now = table(&s, created(&record)[0]);
    let Body::Dataflow(d) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    let older: serde_json::Value = serde_json::from_str(&serde_json::to_string(&**d).unwrap().replace("tonnes_ad_per_m3", "rd_adt")).unwrap();
    let old = created(&s.run("dataflow.save", json!({ "name": "Reserves older", "content": older })).unwrap())[0];
    s.save(&path).unwrap();
    drop(s);

    let mut t = Session::open(&path).unwrap();
    assert!(t.open_notes().iter().any(|n| n.starts_with("Reserves older: a field renamed as the project opened (rd_adt is now tonnes_ad_per_m3)")), "{:?}", t.open_notes());
    assert!(t.has_unsaved_work(), "the rename is a run, to be saved");
    let Body::Dataflow(d) = &t.project().object(old).unwrap().body else { panic!("a dataflow") };
    assert!(!serde_json::to_string(&**d).unwrap().contains("rd_adt"));
    let record = t.run("reserves.run", json!({ "dataflow": old, "blocks": ids, "stack": LOSS_STACK, "layer": "older" })).unwrap();
    let after = table(&t, created(&record)[0]);
    assert_eq!(after.columns.iter().map(|c| &c.name).collect::<Vec<_>>(), now.columns.iter().map(|c| &c.name).collect::<Vec<_>>());
    for c in &now.columns {
        if let (ColumnValues::Number(a), ColumnValues::Number(b)) = (&c.values, &after.column(&c.name).unwrap().values) {
            for (x, y) in a.iter().zip(b) {
                assert!(match (x, y) { (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(1.0), (None, None) => true, _ => false }, "{}", c.name);
            }
        }
    }
    drop(t);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Any table as a grid (Tables and scripts plan, decision 1): grouped by the table's own levels with every group open,
/// each group's subtotal is the Breakdown's node at the same words, field by field, both being `add_up_column` over the
/// same leaves.
#[test]
fn the_grid_s_subtotals_are_the_breakdown_s_nodes() {
    use zd_commands::reserves_view::{breakdown, levels};
    use zd_commands::table_grid::{Cell, GridAsk, RowKind, grid};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let group: Vec<String> = levels(&t).into_iter().take(4).collect();
    assert_eq!(group, ["pit", "strip", "block", "seam"]);
    // Every group open: each path of the tree, found by opening level by level.
    let mut open: Vec<Vec<String>> = Vec::new();
    for _ in 0..group.len() {
        let g = grid(&t, &GridAsk { group: group.clone(), open: open.clone(), ..Default::default() }).unwrap();
        open = g.rows.iter().filter(|r| r.kind == RowKind::Group).map(|r| r.path.clone()).collect();
    }
    let g = grid(&t, &GridAsk { group: group.clone(), open: open.clone(), ..Default::default() }).unwrap();
    assert_eq!(g.rows.iter().filter(|r| r.kind == RowKind::Leaf).count(), 6, "every leaf shown under its seam");
    let mut checked = 0;
    for row in g.rows.iter().filter(|r| r.kind != RowKind::Leaf) {
        let b = breakdown(&t, &row.path, &[]).unwrap();
        for (c, cell) in g.columns.iter().zip(&row.cells) {
            let Some(field) = b.fields.iter().find(|f| f.column == c.name && f.words.is_none()) else { continue };
            let mine = match cell {
                Some(Cell::Number(x)) => Some(*x),
                _ => None,
            };
            assert_eq!(mine, field.values[0], "{} at {:?}", c.name, row.path);
            checked += 1;
        }
    }
    assert!(checked > 100, "{checked} subtotals checked");
    // B2's U benches under their seam, labelled by what isn't grouped: the bench, or for B2's unbenched U, which has
    // nothing of its own left, its full words, never a row number.
    let under_u: Vec<&str> = g.rows.iter().filter(|r| r.kind == RowKind::Leaf && r.path == ["Pit", "3", "B2", "U"]).map(|r| r.label.as_str()).collect();
    assert_eq!(under_u, ["Pit 3 B2 U", "18", "16"]);
    // Grouped by every level, bench too: each bench is the leaf itself, no group over a row repeating it, and no
    // label is a row number.
    let mut all = group.clone();
    all.push("bench".into());
    let mut open_all: Vec<Vec<String>> = Vec::new();
    for _ in 0..all.len() {
        let g = grid(&t, &GridAsk { group: all.clone(), open: open_all.clone(), ..Default::default() }).unwrap();
        open_all = g.rows.iter().filter(|r| r.kind == RowKind::Group).map(|r| r.path.clone()).collect();
    }
    let g = grid(&t, &GridAsk { group: all, open: open_all, ..Default::default() }).unwrap();
    let benches: Vec<(&str, usize)> = g.rows.iter().filter(|r| r.kind == RowKind::Leaf && r.path == ["Pit", "3", "B2", "U"]).map(|r| (r.label.as_str(), r.depth)).collect();
    assert_eq!(benches, [("18", 5), ("16", 5), ("(none)", 5)], "the benches are the leaves, at the bench depth, none last");
    assert_eq!(g.rows.iter().filter(|r| r.kind == RowKind::Leaf).count(), 6, "every leaf once");
    assert!(g.rows.iter().all(|r| !r.label.starts_with("row ")), "no row numbers");
}

/// The blocks as a table (decision 1): a row a solid, its own volume summed, RD added up by volume over the blocks that
/// have one, and tonnes by it. By material: coal 70,000 m³ and 28,000 + 14,000 + 16,000 + 2 × 22,500 = 103,000 t;
/// waste 110,000 m³ with no RD.
#[test]
fn the_blocks_as_a_table_add_up_their_volumes_and_tonnes() {
    use zd_commands::table_grid::{Cell, GridAsk, grid, objects_table};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let t = objects_table(s.project(), &ids, Some("rd"));
    assert_eq!(t.rows(), 9, "B1 four horizons; B2 five, its U as two benches");
    // Worked out to be shown, never stored: its levels are named as its words columns but its name (decision 0129,
    // workstream 3), with no list of positions kept.
    let words: Vec<String> = t.columns.iter().filter(|c| matches!(c.values, ColumnValues::Text(_)) && c.name != "name").map(|c| c.name.clone()).collect();
    assert!(words.len() >= 4 && words[..2] == ["layer", "kind"], "{words:?}");
    assert_eq!(t.level_names(), words);
    assert!(t.levels.iter().all(|l| l.positions.is_empty() && !l.fixed));
    let names: Vec<&str> = t.columns.iter().take(6).map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["name", "layer", "kind", "volume", "tonnes", "strip"]);
    let g = grid(&t, &GridAsk { group: vec!["material".into()], columns: vec!["volume".into(), "tonnes".into(), "rd".into()], ..Default::default() }).unwrap();
    let n = |c: &Option<Cell>| match c {
        Some(Cell::Number(x)) => Some(*x),
        _ => None,
    };
    let rows: Vec<(&str, Option<f64>, Option<f64>)> = g.rows.iter().map(|r| (r.label.as_str(), n(&r.cells[0]), n(&r.cells[1]))).collect();
    assert_eq!(rows.len(), 3);
    assert!(close(rows[0].1.unwrap(), 180_000.0) && close(rows[0].2.unwrap(), 103_000.0), "{rows:?}");
    let coal = g.rows.iter().find(|r| r.label == "coal").unwrap();
    assert!(close(n(&coal.cells[0]).unwrap(), 70_000.0) && close(n(&coal.cells[1]).unwrap(), 103_000.0));
    assert!(close(n(&coal.cells[2]).unwrap(), 103_000.0 / 70_000.0), "RD by volume");
    let waste = g.rows.iter().find(|r| r.label == "waste").unwrap();
    assert!(close(n(&waste.cells[0]).unwrap(), 110_000.0) && waste.cells[1].is_none() && waste.cells[2].is_none());
    // Strip is a number on every block: a column of numbers, nothing to group by.
    assert!(!g.groups.contains(&"strip".to_string()) && g.groups.contains(&"block".to_string()));
}

/// Every block at a step (Tables and scripts plan, decision 10): each column of the table's case run to a step, its
/// units a table. As input, the strip's 9 blocks, 180,000 m³; after `join_benches`, B2's two U benches are one unit of
/// 20,000 m³, and each column has its underburden (50,000 m³ from the model), 10 units and 280,000 m³. Unit for unit,
/// the same as each block's column opened on its own (Open its column) at the same step.
#[test]
fn every_block_at_a_step_is_each_column_s_units_at_it() {
    use zd_commands::builtin::units_at_step;
    use zd_commands::table_grid::{Cell, GridAsk, RowKind, grid};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let unsaved = Unsaved::default();

    let input = units_at_step(s.project(), s.log(), id, 0, &unsaved).unwrap();
    assert_eq!(input.step, "as input");
    assert_eq!(input.upper, ["pit", "strip", "block"]);
    assert_eq!((input.columns, input.stopped.len(), input.table.rows()), (2, 0, 9));
    // Shown as a grid, never stored: its levels are named as its words columns, the block's levels first, and so the
    // grid's (decision 0129, workstream 3).
    assert_eq!(input.table.level_names()[..3], ["pit", "strip", "block"]);
    assert!(input.table.level_names().contains(&"seam".to_string()) && !input.table.is_level("name"));
    let by_block = grid(&input.table, &GridAsk { group: vec!["block".into()], columns: vec!["volume".into()], ..Default::default() }).unwrap();
    assert_eq!(by_block.levels, input.table.level_names());
    let volumes: Vec<(&str, Option<Cell>)> = by_block.rows.iter().map(|r| (r.label.as_str(), r.cells[0].clone())).collect();
    assert_eq!(volumes, [("All", Some(Cell::Number(180_000.0))), ("B1", Some(Cell::Number(90_000.0))), ("B2", Some(Cell::Number(90_000.0)))]);

    let opened = table_column(s.project(), s.log(), id, &["Pit".into(), "3".into(), "B2".into()], &unsaved).unwrap();
    let last = opened.steps.len() - 1;
    assert_eq!(opened.steps[last].step, "join_benches");
    let joined = units_at_step(s.project(), s.log(), id, last, &unsaved).unwrap();
    assert_eq!(joined.step, "join_benches");
    // B2's U benches are one unit now, and each column has the underburden under its last coal, 50,000 m³ added from the
    // model (0077, decision 7): five units a block.
    assert_eq!(joined.table.rows(), 10, "B2's U benches joined, an underburden a column");
    let g = grid(&joined.table, &GridAsk { group: vec!["block".into(), "seam".into()], open: vec![vec!["B2".into()]], columns: vec!["volume".into(), "rd".into()], ..Default::default() }).unwrap();
    assert!(matches!(g.rows[0].cells[0], Some(Cell::Number(v)) if close(v, 180_000.0 + 2.0 * 50_000.0)), "the blocks and two underburdens");
    // B2's U: its OB and the joined coal, 70,000 m³; the coal alone at RD 1.5 by volume.
    let u = g.rows.iter().find(|r| r.kind == RowKind::Group && r.path == ["B2", "U"]).unwrap();
    assert!(matches!(u.cells[0], Some(Cell::Number(v)) if close(v, 70_000.0)), "{:?}", u.cells);

    // Unit for unit, each block's column at the same step.
    for block in ["B1", "B2"] {
        let column = table_column(s.project(), s.log(), id, &["Pit".into(), "3".into(), block.into()], &unsaved).unwrap();
        let mut theirs: Vec<(String, f64)> = column.steps[last].units.iter().map(|u| (format!("{} {}", u.horizon, u.bench.clone().unwrap_or_default()).trim().to_string(), u.values["volume"])).collect();
        let ColumnValues::Text(blocks) = &joined.table.column("block").unwrap().values else { panic!("words") };
        let ColumnValues::Text(horizons) = &joined.table.column("horizon").unwrap().values else { panic!("words") };
        let ColumnValues::Text(benches) = &joined.table.column("bench").unwrap().values else { panic!("words") };
        let ColumnValues::Number(volume) = &joined.table.column("volume").unwrap().values else { panic!("numbers") };
        let mut mine: Vec<(String, f64)> = (0..joined.table.rows())
            .filter(|&r| blocks[r].as_deref() == Some(block))
            .map(|r| (format!("{} {}", horizons[r].clone().unwrap_or_default(), benches[r].clone().unwrap_or_default()).trim().to_string(), volume[r].unwrap()))
            .collect();
        theirs.sort_by(|a, b| a.0.cmp(&b.0));
        mine.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(mine, theirs, "{block}");
    }
    // Past the last step is refused.
    assert!(units_at_step(s.project(), s.log(), id, last + 1, &unsaved).is_err());
}

/// A value in a column the planner entered, on a block's seam leaf (no bench), as words, for the assertions below.
fn entered_at(t: &Table, column: &str, block: &str, seam: &str) -> Option<String> {
    let r = leaf(t, block, seam, None);
    match &t.column(column)?.values {
        ColumnValues::Text(v) => v[r].clone(),
        ColumnValues::Number(v) => v[r].map(|x| x.to_string()),
    }
}

/// Entered columns (Tables and scripts plan, decisions 2 and 3): a comment and a period typed on three leaves stay on
/// those leaves when B1 runs again, found by each leaf's key; a word column entered is no level. With B1's L and U-L
/// blocks taken away, B1 has no L leaf: its period is said with its value, not kept, and never dropped silently.
#[test]
fn entered_values_are_kept_by_their_leaf_when_the_table_runs_again() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let t = table(&s, id);
    let (b1u, b1l, b2l) = (leaf(&t, "B1", "U", None), leaf(&t, "B1", "L", None), leaf(&t, "B2", "L", None));
    s.run("table.enter", json!({ "table": id, "column": "comment", "cells": [{ "row": b1u, "value": "dragline first" }, { "row": b2l, "value": "check the floor" }] })).unwrap();
    let said = s.run("table.enter", json!({ "table": id, "column": "period", "unit": "", "cells": [{ "row": b1l, "value": 2.0 }] })).unwrap();
    assert_eq!(said.messages, ["Reserves Base: 1 value entered in period"]);
    let t = table(&s, id);
    assert_eq!(t.column("comment").unwrap().kind, zd_core::ColumnKind::Entered);
    assert_eq!(zd_commands::reserves_view::levels(&t), ["pit", "strip", "block", "seam", "bench"], "a comment is no level");

    let column = |block: &str| ["Pit", "3", block].map(String::from).to_vec();
    // The table's latest revision is the entry, not a run: its column still opens on the run that wrote it.
    assert!(table_column(s.project(), s.log(), id, &column("B2"), &Unsaved::default()).unwrap().changed.is_empty());
    let p = rerun_params(s.project(), s.log(), id, &column("B1")).unwrap();
    assert_eq!(p.previous, Some(record.run), "read against the reserves run, not the entry");
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    let t = table(&s, id);
    assert_eq!(entered_at(&t, "comment", "B1", "U").as_deref(), Some("dragline first"));
    assert_eq!(entered_at(&t, "comment", "B2", "L").as_deref(), Some("check the floor"));
    assert_eq!(entered_at(&t, "period", "B1", "L").as_deref(), Some("2"));
    assert_eq!(entered_at(&t, "comment", "B1", "L"), None);

    // B1's L and the waste above it gone: B1 has no L leaf, so its period has nowhere to go.
    for name in ["3_B1_L", "3_B1_U-L"] {
        let block = ids.iter().copied().find(|&b| s.project().object(b).unwrap().name == name).unwrap();
        s.run("object.delete", json!({ "object": block })).unwrap();
    }
    let p = rerun_params(s.project(), s.log(), id, &column("B1")).unwrap();
    let again = s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    let lost: Vec<&str> = again.notes.iter().filter(|n| n.code == Some(Code::ReservesEnteredLost)).map(|n| n.text.as_str()).collect();
    assert_eq!(lost, ["1 entered value on leaves this run no longer makes, not kept: Base Pit 3 B1 L: period = 2"]);
    let t = table(&s, id);
    assert_eq!(entered_at(&t, "comment", "B1", "U").as_deref(), Some("dragline first"), "the rest kept");
}

/// A number a run wrote is never typed over (decision 3): entering in a written column is refused, as are words in a
/// column of numbers and taking a written column out. An entered column comes out, and one undo puts it back.
#[test]
fn a_written_column_is_never_typed_over() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let err = s.run("table.enter", json!({ "table": id, "column": "Insitu\\Coal\\volume", "cells": [{ "row": 0, "value": 1.0 }] })).unwrap_err();
    assert!(err.to_string().contains("written by the run"), "{err}");
    s.run("table.enter", json!({ "table": id, "column": "period", "cells": [{ "row": 0, "value": 3.0 }] })).unwrap();
    let err = s.run("table.enter", json!({ "table": id, "column": "period", "cells": [{ "row": 1, "value": "soon" }] })).unwrap_err();
    assert!(err.to_string().contains("holds numbers"), "{err}");
    let err = s.run("table.enter", json!({ "table": id, "column": "period", "cells": [{ "row": 99, "value": 1.0 }] })).unwrap_err();
    assert!(err.to_string().contains("not a row 100"), "{err}");
    assert!(s.run("table.remove_column", json!({ "table": id, "column": "block" })).unwrap_err().to_string().contains("written by the run"));
    s.run("table.remove_column", json!({ "table": id, "column": "period" })).unwrap();
    assert!(table(&s, id).column("period").is_none());
    s.undo();
    assert!(table(&s, id).column("period").is_some(), "one undo puts it back");
}

/// Blocks' attributes typed in the grid (decision 4): three cells on two blocks in one run, each block revised once, its
/// mesh and volume as they were; the table's run says two blocks changed since; one undo puts both back. A solid's own
/// volume isn't an attribute to type.
#[test]
fn attributes_typed_in_the_grid_revise_their_blocks_only() {
    use zd_commands::builtin::changed_since;
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    assert!(changed_since(s.project(), s.log(), id).unwrap().is_empty());
    let (a, b) = (ids[1], ids[ids.len() - 1]);
    let before: Vec<_> = [a, b].iter().map(|&o| s.project().object(o).unwrap().clone()).collect();
    let run = s
        .run("object.set_attributes", json!({ "cells": [{ "object": a, "attribute": "rd", "value": 1.45 }, { "object": a, "attribute": "note", "value": "resampled" }, { "object": b, "attribute": "ash", "value": null }] }))
        .unwrap();
    assert_eq!(run.messages, ["2 values set, 1 taken away on 2 objects"]);
    for (o, was) in [a, b].iter().zip(&before) {
        let now = s.project().object(*o).unwrap();
        assert_eq!(now.revision, was.revision + 1);
        let (Body::Solid(x), Body::Solid(y)) = (&now.body, &was.body) else { panic!("solids") };
        assert!(x.mesh().vertices == y.mesh().vertices && x.mesh().triangles == y.mesh().triangles && x.volume() == y.volume(), "the mesh and volume as they were");
    }
    let a_now = &s.project().object(a).unwrap().attributes;
    assert_eq!(a_now.get("rd"), Some(&zd_core::AttrValue::Number(1.45)));
    assert_eq!(a_now.get("note"), Some(&zd_core::AttrValue::Text("resampled".into())));
    assert!(!s.project().object(b).unwrap().attributes.contains_key("ash"));
    let changed = changed_since(s.project(), s.log(), id).unwrap();
    assert_eq!((changed.blocks, changed.others.len(), changed.gone), (2, 0, 0));
    s.undo();
    for (o, was) in [a, b].iter().zip(&before) {
        assert_eq!(s.project().object(*o).unwrap().attributes, was.attributes, "one undo puts both back");
    }
    assert!(s.run("object.set_attributes", json!({ "cells": [{ "object": a, "attribute": "volume", "value": 1.0 }] })).unwrap_err().to_string().contains("the object's own"));
}

/// Update records into objects (Tables and scripts plan, decision 5): a CSV matched on block and horizon. B1's U takes
/// an RD and a note, B2's L row is blank so changes nothing, and B9 is in the file only. The report before the run says
/// exactly what the run writes; one undo puts it back.
#[test]
fn a_csv_updates_blocks_matched_on_their_key() {
    use zd_commands::builtin::{RecordsMode, RecordsTarget, UpdateRecordsParams, match_records};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let csv = "block,horizon,rd (t/m3),note\nB1,U,1.45,resampled\nB2,L,,\nB9,U,1.5,x\n";
    let p = UpdateRecordsParams { target: RecordsTarget::Objects { objects: ids.clone() }, csv: csv.into(), key: vec!["block".into(), "horizon".into()], mode: RecordsMode::Update, add: false, remove: None };
    let (report, changes) = match_records(s.project(), &p).unwrap();
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!((report.rows, report.matched, report.targets, report.target_only), (3, 2, 2, 7));
    assert_eq!((report.file_only.clone(), report.changed, changes.len()), (vec!["B9 U".to_string()], 2, 1));
    let said: Vec<(String, String, Option<String>, Option<String>)> = report.changes.iter().map(|c| (c.record.clone(), c.column.clone(), c.old.clone(), c.new.clone())).collect();
    assert_eq!(said, [("3_B1_U".into(), "rd".into(), Some("1.4".into()), Some("1.45".into())), ("3_B1_U".into(), "note".into(), None, Some("resampled".into()))]);

    let run = s.run("table.update_records", serde_json::to_value(&p).unwrap()).unwrap();
    assert_eq!(run.messages, ["2 of 3 records matched 2 objects; 2 values changed", "1 record in the file only: B9 U"]);
    let u = ids.iter().copied().find(|&b| s.project().object(b).unwrap().name == "3_B1_U").unwrap();
    let a = s.project().object(u).unwrap().attributes.clone();
    assert_eq!((a.get("rd"), a.get("note")), (Some(&zd_core::AttrValue::Number(1.45)), Some(&zd_core::AttrValue::Text("resampled".into()))));
    s.undo();
    assert_eq!(s.project().object(u).unwrap().attributes.get("rd"), Some(&zd_core::AttrValue::Number(1.4)), "one undo");
}

/// A key wider than one block (decision 5): `block` alone matches each horizon of the block, 4 of B1's and 5 of B2's;
/// `strip` written `03` matches the blocks' strip 3, a number read as one.
#[test]
fn a_record_s_key_matches_every_object_that_has_it() {
    use zd_commands::builtin::{RecordsMode, RecordsTarget, UpdateRecordsParams, match_records};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let by = |csv: &str, key: &[&str]| UpdateRecordsParams { target: RecordsTarget::Objects { objects: ids.clone() }, csv: csv.into(), key: key.iter().map(|k| k.to_string()).collect(), mode: RecordsMode::Update, add: false, remove: None };
    let (report, _) = match_records(s.project(), &by("block,period\nB1,1\nB2,2\n", &["block"])).unwrap();
    assert_eq!((report.matched, report.targets, report.target_only, report.changed), (2, 9, 0, 9));
    let (report, _) = match_records(s.project(), &by("strip,zone\n03,east\n", &["strip"])).unwrap();
    assert_eq!((report.matched, report.targets, report.changed), (1, 9, 9));
    // Refused, every reason said, nothing written: a key twice, a key not in the file, a solid's own volume.
    let (report, changes) = match_records(s.project(), &by("block,volume\nB1,1\nB1,2\n", &["block", "seam"])).unwrap();
    assert!(changes.is_empty());
    assert_eq!(report.refused, ["the file has no column seam to match on", "1 key is in the file more than once: B1", "volume is the object's own, not an attribute the file can set"]);
    let err = s.run("table.update_records", serde_json::to_value(by("block,volume\nB1,1\nB1,2\n", &["block"])).unwrap()).unwrap_err();
    assert!(err.to_string().contains("more than once"), "{err}");
}

/// Update records into a reserves table (decision 5): matched on block and seam, a period in months and a comment made
/// entered columns; B7 in the file only. Replace clears what the file leaves out; a unit that isn't the column's, and a
/// column the run wrote, are refused.
#[test]
fn a_csv_updates_a_table_s_entered_columns_on_its_leaves() {
    use zd_commands::builtin::{RecordsMode, RecordsTarget, UpdateRecordsParams, match_records};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let into = |csv: &str, mode: RecordsMode| UpdateRecordsParams { target: RecordsTarget::Table { table: id }, csv: csv.into(), key: vec!["block".into(), "seam".into()], mode, add: false, remove: None };
    let first = into("block,seam,period (months),comment\nB1,U,2,dragline first\nB2,L,3,\nB7,U,1,\n", RecordsMode::Update);
    let (report, _) = match_records(s.project(), &first).unwrap();
    assert_eq!((report.matched, report.targets, report.target_only, report.changed), (2, 2, 4, 3));
    assert_eq!(report.file_only, ["B7 U"]);
    assert_eq!(report.changes[0].record, "Pit 3 B1 U");
    s.run("table.update_records", serde_json::to_value(&first).unwrap()).unwrap();
    let t = table(&s, id);
    let period = t.column("period").unwrap();
    assert_eq!((period.unit.as_str(), period.kind), ("months", zd_core::ColumnKind::Entered));
    assert_eq!(entered_at(&t, "period", "B1", "U").as_deref(), Some("2"));
    assert_eq!(entered_at(&t, "period", "B2", "L").as_deref(), Some("3"));
    assert_eq!(entered_at(&t, "comment", "B1", "U").as_deref(), Some("dragline first"));

    let (report, _) = match_records(s.project(), &into("block,seam,period (months)\nB1,U,5\n", RecordsMode::Replace)).unwrap();
    let said: Vec<(String, Option<String>, Option<String>)> = report.changes.iter().map(|c| (c.record.clone(), c.old.clone(), c.new.clone())).collect();
    assert_eq!(said, [("Pit 3 B1 U".into(), Some("2".into()), Some("5".into())), ("Pit 3 B2 L".into(), Some("3".into()), None)], "replace clears what the file leaves out");

    let (report, _) = match_records(s.project(), &into("block,seam,period (days)\nB1,U,1\n", RecordsMode::Update)).unwrap();
    assert_eq!(report.refused, ["the file's period is in days, the table's in months"]);
    let (report, _) = match_records(s.project(), &into("block,seam,Insitu\\Coal\\volume\nB1,U,1\n", RecordsMode::Update)).unwrap();
    assert!(report.refused[0].contains("written by the run"), "{:?}", report.refused);
    // Rows are added or taken out only in a table whose rows are its own (read from CSV or typed in), never a run's.
    let adding = UpdateRecordsParams { add: true, ..into("block,seam,period (months)\nB9,U,1\n", RecordsMode::Update) };
    let (report, changes) = match_records(s.project(), &adding).unwrap();
    assert!(changes.is_empty() && report.refused[0].contains("rows come from its run or its solids"), "{:?}", report.refused);
}

/// A calculated column on a reserves table (Tables and scripts plan, decision 6): B1's strip ratio from its own inputs,
/// its waste over its coal, (50,000 + 5,000) m³ over (28,000 + 22,500) t. A name a column of values has, and a formula
/// that doesn't compile, are refused with why; Run again keeps the column; taken out, one undo puts it back.
#[test]
fn a_calculated_column_is_put_on_a_table_and_kept_through_run_again() {
    use zd_commands::table_grid::{Cell, GridAsk, grid};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let script = "def formula(row):\n    row.strip_ratio = row[\"Insitu\\\\Waste\\\\volume\"] / row[\"Insitu\\\\Coal\\\\tonnes\"]\n";
    let column = json!({ "name": "strip_ratio", "unit": "m3/t", "script": script, "rule": { "by": "from_inputs" } });
    let put = s.run("table.calculate", json!({ "table": id, "column": column })).unwrap();
    assert_eq!(put.messages, ["Reserves Base: the calculated column strip_ratio put on"]);
    let ratio_of = |s: &Session, block: &str| {
        let g = grid(&table(s, id), &GridAsk { group: vec!["block".into()], columns: vec!["strip_ratio".into()], ..Default::default() }).unwrap();
        g.rows.iter().find(|r| r.label == block).and_then(|r| match r.cells[0] {
            Some(Cell::Number(x)) => Some(x),
            _ => None,
        })
    };
    assert!(close(ratio_of(&s, "B1").unwrap(), 55_000.0 / 50_500.0), "{:?}", ratio_of(&s, "B1"));

    let clash = s.run("table.calculate", json!({ "table": id, "column": { "name": "block", "script": script, "rule": { "by": "sum" } } })).unwrap_err();
    assert!(clash.to_string().contains("a column of the table's values already"), "{clash}");
    let bad = s.run("table.calculate", json!({ "table": id, "column": { "name": "x", "script": "def formula(row):\n    row.x = row.no_such\n", "rule": { "by": "sum" } } })).unwrap_err();
    assert!(bad.to_string().contains("line 2"), "{bad}");

    let column_words = |block: &str| ["Pit", "3", block].map(String::from).to_vec();
    let p = rerun_params(s.project(), s.log(), id, &column_words("B1")).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    assert_eq!(table(&s, id).calculated.len(), 1, "Run again keeps it");
    assert!(close(ratio_of(&s, "B1").unwrap(), 55_000.0 / 50_500.0));

    s.run("table.remove_column", json!({ "table": id, "column": "strip_ratio" })).unwrap();
    assert!(table(&s, id).calculated.is_empty());
    s.undo();
    assert_eq!(table(&s, id).calculated.len(), 1, "one undo puts it back");
}

/// A calculated column that loads a project script (decision 9): the strip ratio worked by `ratio` in the script
/// `waste`, bound by name when it's put on the table and read by id, B1's 55,000 / 50,500 as before.
#[test]
fn a_calculated_column_loads_a_project_script() {
    use zd_commands::table_calc::ParameterLookup;
    use zd_commands::table_grid::{Cell, GridAsk, grid_with};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let made = s.run("script.save", json!({ "name": "waste", "source": "def ratio(waste, coal):\n    return waste / coal\n" })).unwrap();
    let script = created(&made)[0];
    let formula = "load(\"waste\", \"ratio\")\ndef formula(row):\n    row.strip_ratio = ratio(row[\"Insitu\\\\Waste\\\\volume\"], row[\"Insitu\\\\Coal\\\\tonnes\"])\n";
    s.run("table.calculate", json!({ "table": id, "column": { "name": "strip_ratio", "script": formula, "rule": { "by": "from_inputs" } } })).unwrap();
    let t = table(&s, id);
    assert_eq!(t.calculated[0].scripts, [script], "bound by name, kept by id");
    let project = s.project();
    let lookup = |o: ObjectId| project.object(o).cloned();
    let lookup: ParameterLookup<'_> = &lookup;
    let g = grid_with(&t, &GridAsk { group: vec!["block".into()], columns: vec!["strip_ratio".into()], ..Default::default() }, lookup).unwrap();
    let b1 = g.rows.iter().find(|r| r.label == "B1").unwrap();
    assert!(matches!(b1.cells[0], Some(Cell::Number(x)) if close(x, 55_000.0 / 50_500.0)), "{:?} {:?}", b1.cells, g.said);
}

// Table scripts (Tables and scripts plan, decisions 7 and 11, 0099): a task, a dataflow step, the same script each way.

/// A table script's numbers by name, on its row `r`.
fn script_value(t: &Table, r: usize, name: &str) -> Option<f64> {
    numbers(t, name)[r]
}

/// The test pit's table grouped by block in a table script: every number of each block's row equals the Reserves table's
/// block node in the Breakdown, added up by the same rules (volume summed, RD by volume, ash by tonnes), to 1e-9.
#[test]
fn a_table_script_grouped_by_block_equals_the_breakdown_s_blocks() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let t = table(&s, id);
    let script = "def run(t):\n    print(len(t), \"leaves\")\n    return t.group([\"pit\", \"strip\", \"block\"])\n";
    let ran = s.run("table.script", json!({ "table": id, "source": script, "name": "By block" })).unwrap();
    let by_block = table(&s, created(&ran)[0]);
    assert_eq!(texts(&by_block, "block"), [Some("B1".into()), Some("B2".into())]);
    assert_eq!(s.project().object(created(&ran)[0]).unwrap().name, "By block");
    assert!(ran.notes.iter().any(|n| n.text == format!("script said: {} leaves", t.rows())), "{:?}", ran.notes);
    let mut compared = 0;
    for r in 0..by_block.rows() {
        let node = ["Pit".to_string(), "3".to_string(), texts(&by_block, "block")[r].clone().unwrap()];
        let b = zd_commands::reserves_view::breakdown(&t, &node, &[]).unwrap();
        for f in b.fields.iter().filter(|f| f.words.is_none()) {
            let (Some(want), Some(got)) = (f.values[0], script_value(&by_block, r, &f.column)) else { continue };
            assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{} {}: {got} against {want}", node[2], f.column);
            compared += 1;
        }
    }
    assert!(compared > 20, "{compared} numbers compared");
    // The run read the table it ran on.
    assert!(ran.inputs.iter().any(|i| i.id == id));
}

/// Columns put on the table it ran on: entered, one undo, kept by key; a table whose rows it sorted, or a run's number it
/// changed, is refused before anything is written.
#[test]
fn a_table_script_puts_columns_on_its_own_table_or_is_refused() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap())[0];
    let before = table(&s, id);
    let share = "def run(t):\n    v = t[\"Insitu\\\\Coal\\\\volume\"]\n    whole = t.total(\"Insitu\\\\Coal\\\\volume\")\n    return t.with_column(\"coal_share\", [x / whole if x != None else None for x in v], adds=\"sum\")\n";
    s.run("table.script", json!({ "table": id, "source": share, "into": "columns" })).unwrap();
    let after = table(&s, id);
    assert_eq!(after.rows(), before.rows());
    let column = after.column("coal_share").unwrap();
    assert_eq!(column.kind, zd_core::ColumnKind::Entered);
    let shares: f64 = numbers(&after, "coal_share").iter().flatten().sum();
    assert!((shares - 1.0).abs() < 1e-12, "every leaf's share of the coal adds to 1: {shares}");
    s.undo().unwrap();
    assert!(table(&s, id).column("coal_share").is_none(), "one undo takes it off");

    let sorted = "def run(t):\n    return t.sort(\"Insitu\\\\Coal\\\\volume\", descending=True).with_column(\"x\", [1] * len(t))\n";
    let e = s.run("table.script", json!({ "table": id, "source": sorted, "into": "columns" })).unwrap_err().to_string();
    assert!(e.contains("it sorted, filtered or grouped the rows"), "{e}");
    let over = "def run(t):\n    return t.with_column(\"Insitu\\\\Coal\\\\volume\", [0] * len(t))\n";
    let e = s.run("table.script", json!({ "table": id, "source": over, "into": "columns" })).unwrap_err().to_string();
    assert!(e.contains("which the run wrote"), "{e}");
    let wrong = "def run(t):\n    return t.group(\"panel\")\n";
    let e = s.run("table.script", json!({ "table": id, "source": wrong })).unwrap_err().to_string();
    assert!(e.contains("line 2") && e.contains("no column panel"), "{e}");
    assert_eq!(table(&s, id), before, "nothing written by a refusal");
}

/// A script of the project run on a table, reading another table by name and a parameter: the run names the script, the
/// table it read and the parameter table among its inputs.
#[test]
fn a_project_script_reads_another_table_and_a_parameter() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Ours" })).unwrap())[0];
    let other = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Theirs" })).unwrap())[0];
    let tolerance = created(&s.run("parameters.save", json!({ "name": "check", "csv": "tolerance (m3)\n0.5\n" })).unwrap())[0];
    let source = "def run(t, p):\n    j = t.group(\"block\").join(table(\"Theirs\").group(\"block\"), on=\"block\", prefix=\"theirs \")\n    d = [abs(a - b) > p.tolerance for a, b in zip(j[\"Insitu\\\\Coal\\\\volume\"], j[\"theirs Insitu\\\\Coal\\\\volume\"])]\n    return j.with_column(\"differs\", [\"yes\" if x else \"no\" for x in d]).select([\"block\", \"differs\"])\n";
    let script = created(&s.run("script.save", json!({ "name": "reconcile", "source": source })).unwrap())[0];
    let ran = s.run("table.script", json!({ "table": id, "script": script, "parameters": [tolerance] })).unwrap();
    let made = table(&s, created(&ran)[0]);
    assert_eq!(texts(&made, "differs"), [Some("no".into()), Some("no".into())], "the same blocks the same way");
    assert_eq!(s.project().object(created(&ran)[0]).unwrap().name, "Ours reconcile");
    for read in [id, other, tolerance, script] {
        assert!(ran.inputs.iter().any(|i| i.id == read), "{read} among the inputs");
    }
}

/// A dataflow's table script step, after final: its column written on the case's table by the run, worked on the whole
/// table again when one block runs again; placed before final, or failing to compile, the dataflow isn't saved; one that
/// stops is said and its column left off, the table still made.
#[test]
fn a_dataflow_s_table_script_step_writes_its_columns_after_final() {
    let mut s = session();
    let ids: Vec<ObjectId> = loss_column(&mut s).into_iter().collect();
    let share = "def run(t):\n    v = t[\"ROM\\\\Coal\\\\volume\"]\n    whole = t.total(\"ROM\\\\Coal\\\\volume\")\n    return t.with_column(\"rom_share\", [x / whole if x != None else None for x in v], adds=\"sum\")\n";
    let mut steps = final_steps();
    steps.as_array_mut().unwrap().push(json!({ "step": "shares", "table": { "script": share } }));
    let flow = flow(&mut s, steps, &dilution_csv([0.0; 4], [0.0; 4], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let t = table(&s, id);
    let column = t.column("rom_share").expect("the step's column");
    assert_eq!(column.kind, zd_core::ColumnKind::Written, "the run's own");
    let shares: f64 = numbers(&t, "rom_share").iter().flatten().sum();
    assert!((shares - 1.0).abs() < 1e-12, "{shares}");
    assert!(record.notes.iter().any(|n| n.text.ends_with("shares wrote rom_share")), "{:?}", record.notes);

    // Before final, or not Starlark that compiles: the dataflow isn't saved.
    let Body::Dataflow(saved) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    let saved = (**saved).clone();
    let with = |at: Option<usize>, step: zd_core::DataflowStep| {
        let mut d = saved.clone();
        d.steps.retain(|s| s.table.is_none());
        match at {
            Some(i) => d.steps.insert(d.steps.iter().position(|s| s.step == "final").unwrap() - i, step),
            None => d.steps.push(step),
        }
        d
    };
    let early = with(Some(0), zd_core::DataflowStep::table_script("shares", share));
    let e = s.run("dataflow.save", json!({ "name": "early", "content": early })).unwrap_err().to_string();
    assert!(e.contains("comes after a table script step"), "{e}");
    let broken = with(None, zd_core::DataflowStep::table_script("shares", "def run(t):\n    return t.group(\n"));
    let e = s.run("dataflow.save", json!({ "name": "broken", "content": broken })).unwrap_err().to_string();
    assert!(e.contains("the table script step shares"), "{e}");
    let built_in_name = with(None, zd_core::DataflowStep::table_script("rom", share));
    let e = s.run("dataflow.save", json!({ "name": "named", "content": built_in_name })).unwrap_err().to_string();
    assert!(e.contains("listed twice") || e.contains("built-in step's name"), "{e}");

    // A step that stops on this table: said, its column left off, the table made.
    let mut stops = final_steps();
    stops.as_array_mut().unwrap().push(json!({ "step": "stops", "table": { "script": "def run(t):\n    return t.group(\"panel\")\n" } }));
    let flow = flow_named(&mut s, "stops", stops);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    assert!(t.rows() > 0);
    assert!(notes_of(&record, Code::ReservesTableScriptStopped).iter().any(|n| n.contains("the table script step stops stopped") && n.contains("no column panel")), "{:?}", record.notes);
}

/// A mine's own checks in a table script step after final (0101, workstream 3): waste split 60 % to dragline and 40 % to
/// truck and shovel, the first waste leaf's truck volume planted 100 m³ short, and pre-strip on that leaf only. The check
/// is 0 on every leaf but that one's -100, which alone is named; every other waste leaf is said to have no pre-strip and
/// counted; the columns are the run's own.
#[test]
fn a_mine_s_checks_run_as_a_step_after_final() {
    let mut s = session();
    let ids: Vec<ObjectId> = loss_column(&mut s).into_iter().collect();
    let checks = r#"
def run(t):
    w = t["ROM\\Waste\\volume"]
    first = [i for i in range(len(w)) if w[i] != None and w[i] > 0][0]
    drag = [x * 0.6 if x != None else None for x in w]
    truck = [x * 0.4 - (100 if i == first else 0) if x != None else None for i, x in enumerate(w)]
    prestrip = [5 if i == first else None for i in range(len(w))]
    t = t.with_column("drag", drag, unit="m3", adds="sum").with_column("truck", truck, unit="m3", adds="sum")
    t = t.with_column("prestrip", prestrip, unit="m3", adds="sum")
    check("waste processes", "drag", "truck", equals="ROM\\Waste\\volume", tolerance=0.01)
    required("prestrip", material="waste")
    return t
"#;
    let mut steps = final_steps();
    steps.as_array_mut().unwrap().push(json!({ "step": "checks", "table": { "script": checks } }));
    let flow = flow(&mut s, steps, &dilution_csv([0.0; 4], [0.0; 4], ""));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let waste = numbers(&t, "ROM\\Waste\\volume");
    let with_waste: Vec<usize> = (0..t.rows()).filter(|&r| waste[r].is_some_and(|x| x > 0.0)).collect();
    assert!(with_waste.len() >= 2, "the loss column has {} waste leaves", with_waste.len());
    let first = with_waste[0];

    let difference = numbers(&t, "Summary\\Checks\\waste processes\\difference");
    for r in 0..t.rows() {
        let want = if r == first { -100.0 } else { 0.0 };
        match difference[r] {
            Some(d) => assert!((d - want).abs() < 1e-9, "leaf {r}: {d} for {want}"),
            None => assert!(waste[r].is_none(), "leaf {r} has waste but no difference"),
        }
    }
    let out: f64 = numbers(&t, "Summary\\Checks\\waste processes\\leaves out").iter().flatten().sum();
    assert_eq!(out, 1.0, "one leaf out");
    let column = t.column("Summary\\Checks\\waste processes\\difference").unwrap();
    assert_eq!(column.kind, zd_core::ColumnKind::Written, "the run's own");
    assert_eq!(column.unit, "m3");

    let missing: f64 = numbers(&t, "Summary\\Checks\\prestrip on waste\\leaves missing").iter().flatten().sum();
    assert_eq!(missing, (with_waste.len() - 1) as f64, "every waste leaf but the first");

    let said = notes_of(&record, Code::TableCheckOut);
    assert_eq!(said.len(), 2, "{said:?}");
    let leaf = |r: usize| ["strip", "block", "seam"].iter().filter_map(|l| texts(&t, l)[r].clone()).collect::<Vec<_>>().join(" ");
    let check = said.iter().find(|n| n.contains("check waste processes")).expect("the check said");
    assert!(check.contains("checks: check waste processes: 1 leaf out by more than 0.01") && check.contains(&format!("{} by -100", leaf(first))), "{check}");
    for &r in &with_waste[1..] {
        assert!(!check.contains(&format!("{} by", leaf(r))), "only the first is out: {check}");
    }
    let required = said.iter().find(|n| n.contains("required prestrip on waste")).expect("required said");
    assert!(required.contains(&format!("{} waste {} with no prestrip", with_waste.len() - 1, if with_waste.len() == 2 { "leaf" } else { "leaves" })), "{required}");
}

/// A dataflow of the loss column's fields with these steps, saved under its own name.
fn flow_named(s: &mut Session, _name: &str, steps: serde_json::Value) -> ObjectId {
    flow(s, steps, &dilution_csv([0.0; 4], [0.0; 4], ""))
}

/// One block run again (0085): the table script step works on the whole table again, so the shares still add to 1.
#[test]
fn a_table_script_step_runs_on_the_whole_table_when_a_block_runs_again() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let share = "def run(t):\n    v = t[\"Insitu\\\\Coal\\\\volume\"]\n    whole = t.total(\"Insitu\\\\Coal\\\\volume\")\n    return t.with_column(\"coal_share\", [x / whole if x != None else None for x in v], adds=\"sum\")\n";
    let steps = json!([{ "step": "initialise" }, { "step": "in_situ" }, { "step": "join_benches" }, { "step": "rom" }, { "step": "final" }, { "step": "shares", "table": { "script": share } }]);
    let flow = flow(&mut s, steps, "when material,when seam,rd (t/m3),ash_cutoff (%)\nwaste,,2.3,\n,,,35\n");
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap())[0];
    let p = rerun_params(s.project(), s.log(), id, &["Pit".to_string(), "3".to_string(), "B1".to_string()]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    let t = table(&s, id);
    let shares: f64 = numbers(&t, "coal_share").iter().flatten().sum();
    assert!((shares - 1.0).abs() < 1e-12, "worked on every row, not B1's alone: {shares}");
}

/// Word fields (Waste allocation plan, decision 2, workstream 1). The strip's blocks with no bench level, so B2's two U
/// benches (18 and 16, 10,000 m³ each) share one leaf: a formula sets `process` Dragline on bench 18 and Poststrip on
/// bench 16 (none on B1's unbenched U); a later formula reads each unit's own to work its dragline volume. The leaf's
/// process reads `Dragline; Poststrip`, its dragline volume 10,000 m³; a word from a block attribute and one from a
/// parameter column are carried; the notebook shows each unit's words; a number set on a word field stops the block.
#[test]
fn word_fields_are_set_by_formulas_and_written_by_leaf() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let assumptions = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": "when material,rd (t/m3),method\nwaste,2.3,Strip\ncoal,,Strip\n" })).unwrap())[0];
    let set = "def formula(unit):\n    if unit.bench == \"18\":\n        unit.process = \"Dragline\"\n    elif unit.bench != None:\n        unit.process = \"Poststrip\"\n";
    let read = "def formula(unit):\n    unit.dragline_volume = unit.volume if unit.process == \"Dragline\" else 0\n";
    let content = |set: &str| {
        json!({
            "levels": [{ "attribute": "pit", "default": "Pit" }, { "attribute": "strip" }, { "attribute": "block" }, { "attribute": "seam" }],
            "fields": [
                { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
                { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
                { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
                { "name": "dragline_volume", "kind": "other", "rule": { "by": "sum" }, "from": "worked" },
            ],
            "words": [
                { "name": "process", "from": "worked" },
                { "name": "method", "from": "parameter", "column": "method" },
                { "name": "cut_as", "from": "attribute", "attribute": "horizon" },
            ],
            "steps": [
                { "step": "initialise" },
                { "step": "set_process", "formula": { "script": set } },
                { "step": "dragline_volume", "formula": { "script": read } },
                { "step": "in_situ" },
            ],
            "parameters": [assumptions],
        })
    };
    let flow = created(&s.run("dataflow.save", json!({ "name": "Words", "content": content(set) })).unwrap())[0];
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap())[0];
    let t = table(&s, id);
    let row = |block: &str, seam: &str| (0..t.rows()).find(|&r| texts(&t, "block")[r].as_deref() == Some(block) && texts(&t, "seam")[r].as_deref() == Some(seam)).expect("the leaf");
    let (b2, b1) = (row("B2", "U"), row("B1", "U"));
    assert_eq!(texts(&t, "Insitu\\Coal\\process")[b2].as_deref(), Some("Dragline; Poststrip"));
    assert_eq!(texts(&t, "Insitu\\Coal\\process")[b1], None, "B1's U has no bench, so no process");
    assert!((value(&t, b2, "Insitu\\Coal\\dragline_volume").unwrap() - 10_000.0).abs() < TOLERANCE, "bench 18's own volume");
    assert!(value(&t, b1, "Insitu\\Coal\\dragline_volume").unwrap().abs() < TOLERANCE);
    assert_eq!(texts(&t, "Insitu\\Coal\\method")[b2].as_deref(), Some("Strip"), "from the parameter column");
    assert_eq!(texts(&t, "Insitu\\Coal\\cut_as")[b2].as_deref(), Some("U"), "from the block's attribute");
    assert_eq!(texts(&t, "Imported\\Coal\\cut_as")[b2].as_deref(), Some("U"), "carried from the start");
    assert!(t.column("Imported\\Coal\\process").is_none(), "worked, so no leaf has one as imported");

    // The notebook's view of the column after the formula: each unit's own words.
    let p: RunReservesParams = serde_json::from_value(json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let project = s.project();
    let get = |id| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
    let views = reserves_preview(&get, &p, "Base", &["Pit".to_string(), "3".to_string(), "B2".to_string()]).unwrap();
    let after = views.iter().find(|v| v.step == "set_process").expect("the step's view");
    let words: Vec<Option<&str>> = after.units.iter().filter(|u| u.horizon == "U").map(|u| u.words.get("process").map(String::as_str)).collect();
    assert!(words.contains(&Some("Dragline")) && words.contains(&Some("Poststrip")), "{words:?}");

    // A number on a word field: said, and the block stopped.
    let numbered = created(&s.run("dataflow.save", json!({ "name": "Numbered", "content": content("def formula(unit):\n    unit.process = 3\n") })).unwrap())[0];
    let record = s.run("reserves.run", json!({ "dataflow": numbered, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    assert!(record.notes.iter().any(|n| n.text.contains("holds words")), "{:?}", record.notes);
}

/// A dataflow of the loss column's fields with schedule fields (Waste allocation plan, decision 5), a formula after
/// `rom` on OB, and an allocation table giving its settings (decision 8): every number the formula uses read from a row.
fn schedule_flow(s: &mut Session, name: &str, script: &str, allocation: &str) -> ObjectId {
    let assumptions = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": dilution_csv([0.0; 4], [0.0; 4], "") })).unwrap())[0];
    let allocation = created(&s.run("parameters.save", json!({ "name": format!("{name} allocation"), "csv": allocation })).unwrap())[0];
    let schedule = |n: &str| json!({ "name": format!("Waste\\Dragline\\{n}"), "kind": "other", "rule": { "by": "sum" }, "from": "worked" });
    let mut steps = final_steps();
    let at = steps.as_array().unwrap().iter().position(|s| s["step"] == "final").unwrap();
    steps.as_array_mut().unwrap().insert(at, json!({ "step": "dragline", "formula": { "when": { "horizon": "OB" }, "script": script } }));
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "length", "kind": "length", "rule": { "by": "block", "total": "own" }, "from": "attribute", "attribute": "length" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
            { "name": "ash_cutoff", "kind": "setting", "rule": { "by": "same", "total": "smallest" }, "from": "parameter", "column": "ash_cutoff" },
            schedule("Prime Volume"), schedule("Rehandle Volume"), schedule("Total Volume"), schedule("Swelled Volume"),
            { "name": "Waste\\Drill and Blast\\Volume", "kind": "other", "rule": { "by": "sum" }, "from": "worked" },
        ],
        "words": [{ "name": "Waste\\Dragline\\Method", "from": "worked" }],
        "steps": steps,
        "parameters": [assumptions, allocation],
    });
    created(&s.run("dataflow.save", json!({ "name": name, "content": starter(content) })).unwrap())[0]
}

const DRAGLINE: &str = r#"def formula(unit, p):
    prime = unit.volume * p.dragline_share
    unit["Waste\\Dragline\\Prime Volume"] = prime
    unit["Waste\\Dragline\\Rehandle Volume"] = prime * p.rehandle
    unit["Waste\\Dragline\\Total Volume"] = prime * (1 + p.rehandle)
    unit["Waste\\Dragline\\Swelled Volume"] = prime * (1 + p.swell)
    unit["Waste\\Dragline\\Method"] = p.method
    unit.place_onto("Waste\\Drill and Blast\\Volume", unit.volume - prime, seam=p.blast_seam)
"#;

/// Schedule fields (Waste allocation plan, decision 5, workstream 2). The loss column's OB (50,000 m³, ROM waste on seam
/// A's leaf) is 80 % dragline by its allocation row, with 20 % rehandle and a swell of 0.3: `Scheduled\Waste\Dragline`
/// on A's leaf holds Prime Volume 40,000 m³, Rehandle 8,000, Total 48,000 and Swelled 52,000, its Method Strip, and
/// nothing of them anywhere but Scheduled. The rest of OB, 10,000 m³, blasts with seam B's horizon: placed onto B's leaf,
/// `Scheduled\Waste\Drill and Blast\Volume` reads 10,000 there and none on A's. The notebook's `final` says where it
/// went. Placed onto a seam the block hasn't, it lands nowhere: said, never written. A level that isn't one below the
/// column stops the block.
#[test]
fn schedule_fields_are_written_under_scheduled_by_process_and_placed_onto_a_leaf() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let allocation = |seam: &str| format!("when horizon,dragline_share,rehandle,swell,blast_seam,method\nOB,0.8,0.2,0.3,{seam},Strip\n");
    let flow = schedule_flow(&mut s, "Schedule", DRAGLINE, &allocation("B"));
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let at = |seam: &str, path: &str| at_seam(&t, Some(seam), path);
    for (name, want) in [("Prime Volume", 40_000.0), ("Rehandle Volume", 8_000.0), ("Total Volume", 48_000.0), ("Swelled Volume", 52_000.0)] {
        let path = format!("Scheduled\\Waste\\Dragline\\{name}");
        assert!((at("A", &path) - want).abs() < 1e-9, "{name}: {} for {want}", at("A", &path));
        assert!(at("B", &path).abs() < 1e-9, "{name} on B's leaf");
        assert_eq!(t.column(&path).unwrap().unit, "m3", "{name}'s unit from its name");
    }
    assert!((at("A", "ROM\\Waste\\volume") - 50_000.0).abs() < 1e-9, "the ROM waste the dragline's share is of");
    let elsewhere: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).filter(|n| (n.contains("Dragline") || n.contains("Drill and Blast")) && !n.starts_with("Scheduled\\")).collect();
    assert!(elsewhere.is_empty(), "schedule fields under Scheduled only: {elsewhere:?}");
    let seams = texts(&t, "seam");
    let row = |seam: &str| (0..t.rows()).find(|&r| seams[r].as_deref() == Some(seam)).unwrap();
    assert_eq!(texts(&t, "Scheduled\\Waste\\Dragline\\Method")[row("A")].as_deref(), Some("Strip"));
    assert_eq!(texts(&t, "Scheduled\\Waste\\Dragline\\Method")[row("B")], None);
    assert!((at("B", "Scheduled\\Waste\\Drill and Blast\\Volume") - 10_000.0).abs() < 1e-9, "the blast on its horizon's leaf");
    assert!(at("A", "Scheduled\\Waste\\Drill and Blast\\Volume").abs() < 1e-9, "not on its own");
    let total: f64 = numbers(&t, "Scheduled\\Waste\\Drill and Blast\\Volume").iter().flatten().sum();
    assert!((total - 10_000.0).abs() < 1e-9, "placed once: {total}");
    // The balance is the stages' volumes: schedule fields don't change it.
    for part in ["Coal", "Waste", "Total"] {
        let off: f64 = numbers(&t, &format!("Summary\\Balance\\{part}\\unaccounted_scheduled")).iter().flatten().map(|x| x.abs()).sum();
        assert!(off < 1e-6, "{part} scheduled off by {off}");
    }

    // The notebook: `final` says where the placed volume went.
    let views = preview_of(&s, flow, &ids, &LOSS_STACK);
    let last = views.iter().find(|v| v.step == "final").expect("final's view");
    assert!(last.workings.iter().any(|w| w.what == "placed" && w.value == Some(10_000.0) && w.then.as_deref() == Some("Scheduled\\Waste\\Drill and Blast\\Volume, on the leaf seam B")), "{:?}", last.workings.iter().filter(|w| w.what == "placed").collect::<Vec<_>>());

    // Onto a seam the block has nothing scheduled on: said, never written.
    let nowhere = schedule_flow(&mut s, "Nowhere", DRAGLINE, &allocation("Z"));
    let record = s.run("reserves.run", json!({ "dataflow": nowhere, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert!(record.notes.iter().any(|n| n.text.contains("Waste\\Drill and Blast\\Volume placed onto seam Z, a leaf with nothing scheduled on it: not written") && n.text.contains("1_B1_OB")), "{:?}", record.notes);
    let t = table(&s, created(&record)[0]);
    let total: f64 = numbers(&t, "Scheduled\\Waste\\Drill and Blast\\Volume").iter().flatten().sum();
    assert!(total.abs() < 1e-9, "nothing written: {total}");
    assert!(t.rows() > 0 && texts(&t, "seam").iter().all(|s| s.as_deref() != Some("Z")), "no leaf made for it");

    // A level that isn't one below the column stops the block, named.
    let zone = schedule_flow(&mut s, "Zone", &DRAGLINE.replace("seam=p.blast_seam", "zone=p.blast_seam"), &allocation("B"));
    let record = s.run("reserves.run", json!({ "dataflow": zone, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert!(record.notes.iter().any(|n| n.text.contains("zone=B, but zone isn't a level below the column (seam, bench)")), "{:?}", record.notes);
}


/// One block, 100 m by 50 m (5,000 m²): `ob` m of overburden over A coal 2 m over 4 m of waste below, which isn't
/// mined (model waste below the last coal).
fn allocation_column(s: &mut Session, ob: f64) -> Vec<ObjectId> {
    let rows: [(&str, f64, f64, &str, &str); 3] = [("OB", 42.0, 42.0 + ob, "waste", "A"), ("A", 40.0, 42.0, "coal", "A"), ("below A", 36.0, 40.0, "waste", "")];
    let ids = rows
        .iter()
        .map(|&(h, z0, z1, material, seam)| {
            let mut a = json!({ "strip": 1.0, "block": "B1", "horizon": h, "material": material, "seam": seam });
            if material == "coal" {
                a["rd"] = json!(1.4);
                a["ash"] = json!(10.0);
            }
            box_solid(s, &format!("1_B1_{h}"), 0.0, (z0, z1), a)
        })
        .collect::<Vec<_>>();
    s.run("solid.measure", json!({ "solids": ids })).unwrap();
    ids
}

const ALLOCATION_STACK: [&str; 3] = ["OB", "A", "below A"];

/// A dataflow with an allocation step after `rom`: its schedule fields (a prime volume a process, and the dragline's
/// rehandle), the word fields `process` and `zone`, and a parameter table of the allocation's own settings.
fn allocation_flow(s: &mut Session, name: &str, script: &str, settings: &str) -> (ObjectId, ObjectId) {
    let assumptions = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": dilution_csv([0.0; 4], [0.0; 4], "") })).unwrap())[0];
    let settings = created(&s.run("parameters.save", json!({ "name": format!("{name} settings"), "csv": settings })).unwrap())[0];
    let schedule = |n: &str| json!({ "name": format!("Waste\\{n}"), "kind": "other", "rule": { "by": "sum" }, "from": "worked" });
    let mut steps = final_steps();
    let at = steps.as_array().unwrap().iter().position(|s| s["step"] == "final").unwrap();
    steps.as_array_mut().unwrap().insert(at, json!({ "step": "allocate", "allocation": { "script": script } }));
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
            schedule("Topsoil\\Prime Volume"), schedule("Freedig\\Prime Volume"), schedule("Wedge\\Prime Volume"), schedule("Excavator\\Prime Volume"),
            schedule("Cast\\Prime Volume"), schedule("Dozer Push\\Prime Volume"), schedule("Dragline\\Prime Volume"), schedule("Dragline\\Rehandle Volume"),
        ],
        "words": [{ "name": "process", "from": "worked" }, { "name": "zone", "from": "worked" }],
        "steps": steps,
        "parameters": [assumptions, settings],
    });
    (created(&s.run("dataflow.save", json!({ "name": name, "content": starter(content) })).unwrap())[0], settings)
}

/// Spry's loose ground and wedge, every thickness from the column's own parameter row (decision 8): topsoil then freedig
/// off the top of each waste over coal, a wedge off its bottom, the rest Excavator, each a prime volume of its process.
const LOOSE_GROUND: &str = r#"def allocate(column, p):
    for u in column.waste():
        below = column.after(u)
        if below == None or below.material != "coal":
            u.process = "Excavator"
            u["Waste\\Excavator\\Prime Volume"] = u.volume
            continue
        topsoil, freedig, rest = u.split_thickness(p.topsoil_thickness, p.freedig_thickness)
        excavator, wedge = rest.split_thickness(rest.thickness - p.wedge_thickness)
        for piece, process in [(topsoil, "Topsoil"), (freedig, "Freedig"), (excavator, "Excavator"), (wedge, "Wedge")]:
            piece.process = process
            piece["Waste\\" + process + "\\Prime Volume"] = piece.volume
"#;

/// Allocation steps (Waste allocation plan, workstream 3, decisions 1, 3, 4 and 8). OB, 30 m over A coal (150,000 m³):
/// topsoil 0.5 m, freedig 4.5 m and a 3 m wedge from the settings row give Topsoil 2,500 m³, Freedig 22,500, Wedge
/// 15,000 and Excavator 110,000 under `Scheduled\Waste` on A's leaf, adding to its 150,000 of ROM waste; the waste
/// below A, never mined, is no unit of the allocation's. The notebook's cell is the allocation, its splits worked and
/// each setting traced to the settings table's row; traced, the column's lines ran. The row changed to 1 m of topsoil,
/// the same script gives Topsoil 5,000 and Excavator 107,500.
#[test]
fn an_allocation_step_splits_the_column_and_fills_each_process_from_the_parameter_rows() {
    let mut s = session();
    let ids = allocation_column(&mut s, 30.0);
    let row = |topsoil: f64| format!("topsoil_thickness (m),freedig_thickness (m),wedge_thickness (m)\n{topsoil},4.5,3\n");
    let (flow, settings) = allocation_flow(&mut s, "Allocation", LOOSE_GROUND, &row(0.5));
    let run = |s: &mut Session| {
        let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap();
        created(&record)[0]
    };
    let id = run(&mut s);
    let t = table(&s, id);
    let at = |path: &str| at_seam(&t, Some("A"), path);
    for (process, want) in [("Topsoil", 2_500.0), ("Freedig", 22_500.0), ("Wedge", 15_000.0), ("Excavator", 110_000.0)] {
        let got = at(&format!("Scheduled\\Waste\\{process}\\Prime Volume"));
        assert!((got - want).abs() <= 1e-9 * want, "{process}: {got} for {want}");
    }
    let primes: f64 = ["Topsoil", "Freedig", "Wedge", "Excavator"].iter().map(|p| at(&format!("Scheduled\\Waste\\{p}\\Prime Volume"))).sum();
    assert!((at("ROM\\Waste\\volume") - 150_000.0).abs() < 1e-9 && (primes - 150_000.0).abs() < 1e-9, "the primes add back to ROM waste: {primes}");
    let a_row = texts(&t, "seam").iter().position(|s| s.as_deref() == Some("A")).unwrap();
    assert_eq!(texts(&t, "Scheduled\\Waste\\process")[a_row].as_deref(), Some("Topsoil; Freedig; Excavator; Wedge"));

    // The notebook: the allocation's cell, its splits worked, each setting traced to its table and row.
    let node: Vec<String> = ["Pit", "1", "B1"].map(String::from).to_vec();
    let opened = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
    let k = opened.steps.iter().position(|c| c.step == "allocate").unwrap();
    let cell = &opened.steps[k];
    assert_eq!(cell.kind, StepKind::Allocation);
    assert!(cell.source.as_deref().is_some_and(|src| src.contains("split_thickness")));
    assert_eq!(cell.units.len(), opened.steps[k - 1].units.len() + 3, "OB in four pieces");
    assert!(cell.workings.iter().any(|w| w.what == "split" && w.sum.contains("thickness 0.5, 4.5")), "{:?}", cell.workings);
    let table_at = opened.tables.iter().position(|n| n == "Allocation settings").unwrap();
    let read = cell.reads.iter().find(|r| r.column == "topsoil_thickness").expect("the topsoil read traced");
    assert_eq!((read.table, read.row, read.value), (Some(table_at), Some(0), Some(0.5)));
    assert_eq!(opened.table_ids[table_at], Some(settings));
    let trace = column_trace(s.project(), s.log(), id, &node, k, cell.units[0].id, &Unsaved::default()).unwrap();
    assert!(trace.stopped.is_none() && trace.lines.iter().any(|l| l.text.starts_with("topsoil, freedig, rest = u.split_thickness")), "{:?}", trace.stopped);
    assert!(trace.reads.iter().any(|(k, v)| k == "p.topsoil_thickness" && v == "0.5"), "{:?}", trace.reads);

    // The row changed, not the script.
    s.run("parameters.save", json!({ "table": settings.to_string(), "name": "Allocation settings", "csv": row(1.0) })).unwrap();
    let again = run(&mut s);
    let t = table(&s, again);
    for (process, want) in [("Topsoil", 5_000.0), ("Freedig", 22_500.0), ("Wedge", 15_000.0), ("Excavator", 107_500.0)] {
        let got = at_seam(&t, Some("A"), &format!("Scheduled\\Waste\\{process}\\Prime Volume"));
        assert!((got - want).abs() <= 1e-9 * want, "{process} with 1 m of topsoil: {got} for {want}");
    }
}

/// The dragline system: zone counts, thicknesses and each zone's method factors from parameter rows, the factors looked
/// up by zone; the script holds the order and the logic.
const DRAGLINE_SYSTEM: &str = r#"def allocate(column, p):
    for u in column.waste():
        below = column.after(u)
        if below == None or below.material != "coal" or u.thickness < p.min_burden:
            u.process = "Excavator"
            u["Waste\\Excavator\\Prime Volume"] = u.volume
            continue
        zones = int(p.zones)
        top = max(u.thickness - p.system_max, 0)
        pieces = u.split_thickness(*([top] + [p.zone_thickness] * (zones - 1)))
        if pieces[0] != None:
            pieces[0].process = "Excavator"
            pieces[0]["Waste\\Excavator\\Prime Volume"] = pieces[0].volume
        for k, zone in enumerate(pieces[1:]):
            n = zones - k
            zone.zone = "Zone %d" % n
            f = lambda name: lookup("Method factors", name, zone=n)
            cast, dozer, dragline = zone.split_shares([f("cast"), f("dozer"), f("dragline")])
            for piece, process in [(cast, "Cast"), (dozer, "Dozer Push"), (dragline, "Dragline")]:
                if piece != None:
                    piece.process = process
                    piece["Waste\\" + process + "\\Prime Volume"] = piece.volume
            prime = dragline.volume
            dragline["Waste\\Dragline\\Rehandle Volume"] = prime * f("dragline_total") / f("dragline") * f("adjust") - prime
"#;

/// The plan's dragline case (workstream 3): 60 m of waste over A coal, 300,000 m³; a system maximum of 50 m in two
/// zones of 25 m, a minimum burden of 10 m. The top 10 m is Excavator, 50,000 m³. Zone 1, the bottom 25 m (125,000 m³):
/// cast 0.2, dozer 0.3, dragline 0.5 with a total factor 0.7, so Cast 25,000, Dozer Push 37,500, Dragline 62,500 and
/// rehandle 62,500 × 0.7 ÷ 0.5 − 62,500 = 25,000. Zone 2, the 25 m above: dragline 1, total 1.5, so Dragline 125,000 and
/// rehandle 62,500. On A's leaf: Dragline 187,500, its rehandle 87,500, zones `Zone 2; Zone 1`; the primes add to the
/// 300,000 of ROM waste.
#[test]
fn a_dragline_system_splits_its_zones_by_method_factors_looked_up_by_zone() {
    let mut s = session();
    let ids = allocation_column(&mut s, 60.0);
    created(&s.run("parameters.save", json!({ "name": "Method factors", "csv": "when zone,cast,dozer,dragline,dragline_total,adjust\n1,0.2,0.3,0.5,0.7,1\n2,0,0,1,1.5,1\n" })).unwrap());
    let system = "min_burden (m),system_max (m),zones,zone_thickness (m)\n10,50,2,25\n";
    let (flow, _) = allocation_flow(&mut s, "Dragline", DRAGLINE_SYSTEM, system);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let at = |path: &str| at_seam(&t, Some("A"), path);
    for (field, want) in [
        ("Excavator\\Prime Volume", 50_000.0),
        ("Cast\\Prime Volume", 25_000.0),
        ("Dozer Push\\Prime Volume", 37_500.0),
        ("Dragline\\Prime Volume", 187_500.0),
        ("Dragline\\Rehandle Volume", 87_500.0),
    ] {
        let got = at(&format!("Scheduled\\Waste\\{field}"));
        assert!((got - want).abs() <= 1e-9 * want, "{field}: {got} for {want}");
    }
    let primes: f64 = ["Excavator", "Cast", "Dozer Push", "Dragline"].iter().map(|p| at(&format!("Scheduled\\Waste\\{p}\\Prime Volume"))).sum();
    assert!((primes - 300_000.0).abs() < 1e-9 && (at("ROM\\Waste\\volume") - 300_000.0).abs() < 1e-9, "the primes add to ROM waste: {primes}");
    let a_row = texts(&t, "seam").iter().position(|s| s.as_deref() == Some("A")).unwrap();
    assert_eq!(texts(&t, "Scheduled\\Waste\\zone")[a_row].as_deref(), Some("Zone 2; Zone 1"));
}

/// Where an allocation step may sit and what it may do (decisions 1 and 4; 0115): anywhere before final, its
/// script defining `allocate`; a split asking for more than the unit holds stops the block, said with the unit.
#[test]
fn an_allocation_step_sits_before_final_and_a_bad_split_stops_the_block() {
    let mut s = session();
    let ids = allocation_column(&mut s, 30.0);
    let assumptions = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": dilution_csv([0.0; 4], [0.0; 4], "") })).unwrap())[0];
    let flow_with = |steps: serde_json::Value| {
        json!({
            "fields": [
                { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
                { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
                { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            ],
            "steps": steps,
            "parameters": [assumptions],
        })
    };
    let alloc = |script: &str| json!({ "step": "allocate", "allocation": { "script": script } });
    let early = s.run("dataflow.save", json!({ "name": "Early", "content": flow_with(json!([{ "step": "initialise" }, alloc("def allocate(column):
    pass
"), { "step": "rom" }, { "step": "final" }])) }));
    assert!(early.is_ok(), "a Move step may sit before rom since 0115: {early:?}");
    let late = s.run("dataflow.save", json!({ "name": "Late", "content": flow_with(json!([{ "step": "initialise" }, { "step": "rom" }, { "step": "final" }, alloc("def allocate(column):
    pass
")])) })).unwrap_err();
    assert!(late.to_string().contains("the allocation step allocate sits after final: a Move step goes before the final writes"), "{late}");
    let wrong = s.run("dataflow.save", json!({ "name": "Wrong", "content": flow_with(json!([{ "step": "initialise" }, { "step": "rom" }, alloc("def formula(unit):\n    pass\n"), { "step": "final" }])) })).unwrap_err();
    assert!(wrong.to_string().contains("the allocation step allocate: an allocation step defines its function as `def allocate(column, p):`"), "{wrong}");
    let greedy = "def allocate(column):\n    column.waste()[0].split_thickness(40)\n";
    let flow = created(&s.run("dataflow.save", json!({ "name": "Greedy", "content": flow_with(json!([{ "step": "initialise" }, { "step": "rom" }, alloc(greedy), { "step": "final" }])) })).unwrap())[0];
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap();
    let said = serde_json::to_string(&record.notes).unwrap();
    assert!(said.contains("split_thickness asks 40 m of A waste, which is 30 m thick"), "{said}");
}

/// A dragline system reading its factors off a grid (Waste allocation plan, decision 6): the share and total factor by
/// method, the nearest dip and between the zone thicknesses either side.
const DRAGLINE_GRID: &str = r#"def allocate(column, p):
    for u in column.waste():
        below = column.after(u)
        if below == None or below.material != "coal" or u.thickness < p.min_burden:
            u.process = "Excavator"
            u["Waste\\Excavator\\Prime Volume"] = u.volume
            continue
        top, zone = u.split_thickness(max(u.thickness - p.system_max, 0))
        if top != None:
            top.process = "Excavator"
            top["Waste\\Excavator\\Prime Volume"] = top.volume
        thickness = zone.thickness
        f = lambda name: lookup("Dragline factors", name, method=p.method, dip=nearest(p.dip), zone_thickness=between(thickness))
        share = f("dragline")
        dragline, dozer = zone.split_shares([share, 1 - share])
        dragline.process = "Dragline"
        dragline["Waste\\Dragline\\Prime Volume"] = dragline.volume
        dragline["Waste\\Dragline\\Rehandle Volume"] = dragline.volume * f("dragline_total") / share - dragline.volume
        dozer.process = "Dozer Push"
        dozer["Waste\\Dozer Push\\Prime Volume"] = dozer.volume
"#;

/// The plan's several keys case (workstream 4), end to end: 60 m of waste over A coal (300,000 m³), a 50 m one-zone
/// system at a dip of 12°. The factors grid has dips 5 and 15 and zone thicknesses 40 and 60: nearest 15, and 50 m
/// halfway between, so the dragline share is 0.4 + 0.5 x (0.6 - 0.4) = 0.5 and the total factor 0.6 + 0.5 x 0.2 = 0.7,
/// worked by hand. The zone's 250,000 m³: Dragline 125,000 with rehandle 125,000 x 0.7 / 0.5 - 125,000 = 50,000, Dozer
/// Push 125,000; the top 10 m Excavator 50,000. The primes add to the 300,000 of ROM waste.
#[test]
fn a_dragline_system_reads_its_factors_nearest_on_dip_and_between_on_zone_thickness() {
    let mut s = session();
    let ids = allocation_column(&mut s, 60.0);
    let grid = "when method,dip (deg),zone_thickness (m),dragline,dragline_total\n1 zone,5,40,0.5,0.7\n1 zone,5,60,0.7,0.9\n1 zone,15,40,0.4,0.6\n1 zone,15,60,0.6,0.8\n";
    created(&s.run("parameters.save", json!({ "name": "Dragline factors", "csv": grid })).unwrap());
    let system = "min_burden (m),system_max (m),dip (deg),method\n10,50,12,1 zone\n";
    let (flow, _) = allocation_flow(&mut s, "Grid", DRAGLINE_GRID, system);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let at = |path: &str| at_seam(&t, Some("A"), path);
    for (field, want) in [("Excavator\\Prime Volume", 50_000.0), ("Dragline\\Prime Volume", 125_000.0), ("Dragline\\Rehandle Volume", 50_000.0), ("Dozer Push\\Prime Volume", 125_000.0)] {
        let got = at(&format!("Scheduled\\Waste\\{field}"));
        assert!((got - want).abs() <= 1e-9 * want, "{field}: {got} for {want}");
    }
    let primes: f64 = ["Excavator", "Dragline", "Dozer Push"].iter().map(|p| at(&format!("Scheduled\\Waste\\{p}\\Prime Volume"))).sum();
    assert!((primes - 300_000.0).abs() < 1e-9, "the primes add to ROM waste: {primes}");
}

const STARTER_STACK: [&str; 6] = ["WEATH", "OB", "A", "AB", "B", "below B"];

/// One block, 100 m by 50 m (5,000 m²): weathered 8 m over fresh overburden 42 m, the waste interval over A coal 2 m a
/// run of two horizons; AB, a 2 m parting; B coal 3 m; waste below B, which isn't mined.
fn starter_column(s: &mut Session) -> Vec<ObjectId> {
    let rows: [(&str, f64, f64, &str, &str); 6] =
        [("WEATH", 92.0, 100.0, "waste", "A"), ("OB", 50.0, 92.0, "waste", "A"), ("A", 48.0, 50.0, "coal", "A"), ("AB", 46.0, 48.0, "waste", "B"), ("B", 43.0, 46.0, "coal", "B"), ("below B", 39.0, 43.0, "waste", "")];
    let ids = rows
        .iter()
        .map(|&(h, z0, z1, material, seam)| {
            let mut a = json!({ "strip": 1.0, "block": "B1", "horizon": h, "material": material, "seam": seam });
            if material == "coal" {
                a["rd"] = json!(1.4);
                a["ash"] = json!(10.0);
            }
            box_solid(s, &format!("1_B1_{h}"), 0.0, (z0, z1), a)
        })
        .collect::<Vec<_>>();
    s.run("solid.measure", json!({ "solids": ids })).unwrap();
    ids
}

/// Add waste allocation (Waste allocation plan, workstream 5) on a dataflow, run on the two-horizon column with the
/// starter's default rows: topsoil 0.5 m, freedig 4.5 m, a 40 m system of two zones over at least 10 m of burden at a
/// dip of 12°, partings to 3 m, a 2 m wedge, drilled where 3 m or more, rehandle 0 and swell 1.25 but the dragline's.
///
/// - The interval over A, WEATH and OB, 50 m (250,000 m³): Topsoil 2,500 m³ and Freedig 22,500 off WEATH's top; the
///   system takes 40 m of the 45 m left from the bottom, across OB, in two 20 m zones. Zone 1 (100,000): Cast 20,000,
///   Dozer Push 20,000, Dragline 60,000 with rehandle 60,000 × 0.8 ÷ 0.6 − 60,000 = 20,000. Zone 2: Dragline 90,000 with
///   rehandle 90,000 × 1.2 ÷ 0.9 − 90,000 = 30,000, Poststrip 10,000. The 5 m left, WEATH's last 3 m and OB's top 2 m,
///   isn't over coal: Excavator 25,000. Blasted from WEATH, its 225,000 of drill and blast on A's leaf.
/// - AB, 2 m between A and B: Partings 10,000, ripped (under 3 m).
/// - Coal: mining A 10,000 and B 15,000; each section's volume exposed on the waste above it, on its leaf.
/// - Every leaf's primes add to its scheduled waste and its coal mining to its coal (the checks' differences 0); every
///   waste leaf has a process.
#[test]
fn add_waste_allocation_fills_each_process_on_a_waste_interval_of_two_horizons() {
    let mut s = session();
    let ids = starter_column(&mut s);
    let assumptions = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": dilution_csv([0.0; 4], [0.0; 4], "") })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
        ],
        "steps": final_steps(),
        "parameters": [assumptions],
    });
    let flow = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0];
    let (tables, into) = s.add_waste_allocation(flow).unwrap();
    assert_eq!((tables.len(), into), (5, flow));
    // One list of steps (0115, 5c-1): the allocation's steps are the dataflow's own, before final, the check after it.
    let Body::Dataflow(main) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    assert!(main.add_ons.is_empty(), "no add-on listed");
    let at = |name: &str| main.steps.iter().position(|st| st.step == name).unwrap_or_else(|| panic!("{name}"));
    assert!(at("rom") < at("dragline_system") && at("dragline_system") < at("final") && at("final") < at("waste_checks"));
    let again = s.add_waste_allocation(flow).unwrap_err();
    assert!(again.to_string().contains("already: waste allocation is added once"), "{again}");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STARTER_STACK, "layer": "reserves" })).unwrap();
    let said = serde_json::to_string(&record.notes).unwrap();
    assert!(!said.contains("left out"), "{said}");
    let t = table(&s, created(&record)[0]);
    let at = |seam: &str, path: &str| at_seam(&t, Some(seam), path);
    let want = [
        ("A", "Waste\\Topsoil\\Prime Volume", 2_500.0),
        ("A", "Waste\\Freedig\\Prime Volume", 22_500.0),
        ("A", "Waste\\Cast\\Prime Volume", 20_000.0),
        ("A", "Waste\\Dozer Push\\Prime Volume", 20_000.0),
        ("A", "Waste\\Dragline\\Prime Volume", 150_000.0),
        ("A", "Waste\\Dragline\\Rehandle Volume", 50_000.0),
        ("A", "Waste\\Dragline\\Total Volume", 200_000.0),
        ("A", "Waste\\Dragline\\Swelled Volume", 250_000.0),
        ("A", "Waste\\Poststrip\\Prime Volume", 10_000.0),
        ("A", "Waste\\Excavator\\Prime Volume", 25_000.0),
        ("A", "Waste\\Excavator\\Swelled Volume", 31_250.0),
        ("A", "Waste\\Drill and Blast\\Volume", 225_000.0),
        ("A", "Coal\\Mining\\Volume", 10_000.0),
        ("A", "Coal\\Exposed\\Volume", 10_000.0),
        ("B", "Waste\\Partings\\Prime Volume", 10_000.0),
        ("B", "Coal\\Mining\\Volume", 15_000.0),
        ("B", "Coal\\Exposed\\Volume", 15_000.0),
    ];
    for (seam, field, value) in want {
        let got = at(seam, &format!("Scheduled\\{field}"));
        assert!((got - value).abs() <= 1e-9 * value, "{seam} {field}: {got} for {value}");
    }
    assert_eq!(at("B", "Scheduled\\Waste\\Drill and Blast\\Volume"), 0.0, "AB is ripped");
    assert!((at("A", "Scheduled\\Waste\\volume") - 250_000.0).abs() < 1e-9 && (at("B", "Scheduled\\Waste\\volume") - 10_000.0).abs() < 1e-9);
    // The checks: every difference 0, no leaf out or missing a process.
    let checks: Vec<&zd_core::TableColumn> = t.columns.iter().filter(|c| c.name.starts_with("Summary\\Checks\\")).collect();
    assert!(checks.iter().any(|c| c.name == "Summary\\Checks\\waste processes\\difference"), "{:?}", checks.iter().map(|c| &c.name).collect::<Vec<_>>());
    for c in checks {
        if let zd_core::ColumnValues::Number(v) = &c.values {
            assert!(v.iter().flatten().all(|x| x.abs() <= 1e-6), "{}: {v:?}", c.name);
        }
    }
    let a_row = texts(&t, "seam").iter().position(|s| s.as_deref() == Some("A")).unwrap();
    assert_eq!(texts(&t, "Scheduled\\Waste\\process")[a_row].as_deref(), Some("Topsoil; Freedig; Excavator; Dragline; Poststrip; Cast; Dozer Push"), "top down: zone 2 above zone 1");
}

/// What fills a table, kept with it (Table setup plan, decision 1). B1 and B2's blocks are every solid on the `blocks`
/// layer, so the table's setup picks them by that layer, with the run's dataflow and stack. A third block, B3, added to
/// the layer afterwards is taken up by Run again from the setup: its OB, 50,000 m³ (100 m by 50 m by 10 m), is in the
/// table's Imported waste. Its rows for B1 and B2 are as they were.
#[test]
fn a_reserves_table_holds_its_setup_and_run_again_takes_up_a_new_block() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "final"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let made = table(&s, id);
    let setup = made.setup().clone().expect("a new table holds its setup");
    let blocks_layer = s.project().object(ids[0]).unwrap().layer;
    assert_eq!(setup.dataflow, flow);
    assert_eq!(setup.blocks, zd_core::BlockPick { layers: vec![blocks_layer], ..Default::default() }, "every solid on the layer: picked by it");
    assert_eq!(setup.stack, STACK.map(String::from).to_vec());
    assert_eq!(zd_commands::builtin::setup_of(s.project(), id).unwrap(), setup);

    let waste = |t: &Table| -> f64 { (0..t.rows()).filter_map(|i| value(t, i, "Imported\\Waste\\volume")).sum() };
    let before = waste(&made);
    box_solid(&mut s, "3_B3_OB", 200.0, (20.0, 30.0), json!({ "strip": 3.0, "block": "B3", "horizon": "OB", "material": "waste", "seam": "U" }));
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    assert_eq!(p.blocks.len(), ids.len() + 1, "the new block on the layer is taken up");
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    let again = table(&s, id);
    assert!((waste(&again) - before - 50_000.0).abs() < 1e-6, "{} against {before}", waste(&again));
    assert_eq!(again.setup(), Some(setup), "Run again keeps the setup");
}

/// A run on some of a layer's blocks picks exactly those: B1's alone. `table.setup` saves a setup the table then runs
/// (here its blocks by the layer with a filter of strip 3, block B2); one that picks no blocks, names a dataflow that
/// isn't one, or orders columns by nothing is refused, and the table is as it was.
#[test]
fn a_setup_is_saved_on_a_table_and_what_it_picks_is_run() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "final"]);
    let b1: Vec<ObjectId> = ids.iter().copied().filter(|id| s.project().object(*id).unwrap().name.starts_with("3_B1")).collect();
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": b1, "stack": STACK, "layer": "reserves" })).unwrap())[0];
    let setup = table(&s, id).setup().unwrap();
    assert_eq!((setup.blocks.layers.len(), setup.blocks.ids.len()), (0, b1.len()), "some of a layer's blocks: exactly these");

    let layer = s.project().object(ids[0]).unwrap().layer;
    let mut b2 = setup.clone();
    b2.blocks = zd_core::BlockPick { layers: vec![layer], filter: [("block".to_string(), "B2".to_string())].into(), ids: Vec::new() };
    let saved = s.run("table.setup", json!({ "table": id, "setup": b2 })).unwrap();
    assert!(saved.messages[0].contains("5 blocks from 1 layer"), "{:?}", saved.messages);
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    assert_eq!(p.blocks.len(), 5, "B2's OB, two U benches, U-L and L");

    let mut none = setup.clone();
    none.blocks = zd_core::BlockPick { layers: vec![layer], filter: [("block".to_string(), "B9".to_string())].into(), ids: Vec::new() };
    assert!(s.run("table.setup", json!({ "table": id, "setup": none })).unwrap_err().to_string().contains("picks no blocks"));
    let mut wrong = setup.clone();
    wrong.dataflow = id;
    assert!(s.run("table.setup", json!({ "table": id, "setup": wrong })).is_err());
    let mut unordered = setup.clone();
    unordered.stack.clear();
    assert!(s.run("table.setup", json!({ "table": id, "setup": unordered })).unwrap_err().to_string().contains("seam model, or by a stack"));
    assert_eq!(table(&s, id).setup().unwrap().blocks.filter.get("block").map(String::as_str), Some("B2"), "refusals leave it as saved");
}

/// Add-on dataflows (Table setup plan, decision 2, workstream 2). One Waste allocation add-on, made once, listed by two
/// tables' setups over the two-horizon column: each has Topsoil 2,500 m³ on A's leaf. The add-on's loose ground edited
/// once, to take topsoil and freedig together as topsoil (5 m): both tables, run again from their setups, have Topsoil
/// 25,000 m³ and no Freedig, the rest as it was; the main dataflow's revision is untouched.
#[test]
fn two_tables_share_one_add_on_and_an_edit_to_it_reaches_both() {
    let mut s = session();
    let ids = starter_column(&mut s);
    let assumptions = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": dilution_csv([0.0; 4], [0.0; 4], "") })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
            { "name": "dip", "kind": "other", "rule": { "by": "block", "total": "by_area" }, "from": "attribute", "attribute": "dip" },
            { "name": "width", "kind": "length", "rule": { "by": "block", "total": "by_area" }, "from": "attribute", "attribute": "width" },
        ],
        "steps": final_steps(),
        "parameters": [assumptions],
    });
    let main = created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0];
    let tables: Vec<ObjectId> = zd_commands::builtin::waste_allocation_tables().into_iter().map(|(name, csv)| created(&s.run("parameters.save", json!({ "name": name, "csv": csv })).unwrap())[0]).collect();
    let add_on = created(&s.run("dataflow.save", json!({ "name": "Waste allocation", "content": zd_commands::builtin::waste_allocation_add_on(tables[0]) })).unwrap())[0];
    let main_revision = s.project().object(main).unwrap().revision;
    let made: Vec<ObjectId> = ["r1", "r2"]
        .iter()
        .map(|layer| created(&s.run("reserves.run", json!({ "dataflow": main, "add_ons": [add_on], "blocks": ids, "stack": STARTER_STACK, "layer": layer })).unwrap())[0])
        .collect();
    let topsoil = |s: &Session, t: ObjectId, process: &str| at_seam(&table(s, t), Some("A"), &format!("Scheduled\\Waste\\{process}\\Prime Volume"));
    for &t in &made {
        assert_eq!(table(&s, t).setup().unwrap().add_ons, Some(vec![add_on]), "the table lists the add-on");
        assert!((topsoil(&s, t, "Topsoil") - 2_500.0).abs() < 1e-9 && (topsoil(&s, t, "Freedig") - 22_500.0).abs() < 1e-9);
    }
    let audit = texts(&table(&s, made[0]), "Summary\\Audit\\dataflow").into_iter().flatten().next().unwrap_or_default();
    assert!(audit.contains("Reserves r") && audit.contains("+ Waste allocation r"), "the audit names the add-on: {audit}");

    // The add-on's loose ground edited once.
    let Body::Dataflow(a) = &s.project().object(add_on).unwrap().body else { panic!("a dataflow") };
    let mut edited = (**a).clone();
    let loose = edited.steps.iter_mut().find(|st| st.step == "loose_ground").unwrap().allocation.as_mut().unwrap();
    let was = r#"[("Topsoil", p.topsoil_thickness), ("Freedig", p.freedig_thickness)]"#;
    assert!(loose.script.contains(was));
    loose.script = loose.script.replace(was, r#"[("Topsoil", p.topsoil_thickness + p.freedig_thickness)]"#);
    s.run("dataflow.save", json!({ "dataflow": add_on.to_string(), "name": "Waste allocation", "content": edited })).unwrap();
    for &t in &made {
        let p = rerun_params(s.project(), s.log(), t, &[]).unwrap();
        s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
        assert!((topsoil(&s, t, "Topsoil") - 25_000.0).abs() < 1e-9 && topsoil(&s, t, "Freedig").abs() < 1e-9, "{}", topsoil(&s, t, "Topsoil"));
        assert!((topsoil(&s, t, "Excavator") - 25_000.0).abs() < 1e-9 && (topsoil(&s, t, "Dragline") - 150_000.0).abs() < 1e-9, "the rest as it was");
    }
    assert_eq!(s.project().object(main).unwrap().revision, main_revision, "the main dataflow untouched");
}

/// What an add-on is and isn't: run on its own it's refused; one with a built-in step isn't saved; a main dataflow
/// listing a dataflow that isn't an add-on isn't saved; one listing an add-on whose step is named as one of its own isn't
/// either.
#[test]
fn an_add_on_runs_only_with_a_main_dataflow() {
    let mut s = session();
    let ids = starter_column(&mut s);
    let tables: Vec<ObjectId> = zd_commands::builtin::waste_allocation_tables().into_iter().map(|(name, csv)| created(&s.run("parameters.save", json!({ "name": name, "csv": csv })).unwrap())[0]).collect();
    let settings = tables[0];
    let add_on = created(&s.run("dataflow.save", json!({ "name": "Waste allocation", "content": zd_commands::builtin::waste_allocation_add_on(settings) })).unwrap())[0];
    let alone = s.run("reserves.run", json!({ "dataflow": add_on, "blocks": ids, "stack": STARTER_STACK, "layer": "r" })).unwrap_err();
    assert!(alone.to_string().contains("is an add-on: it runs with a main dataflow"), "{alone}");
    let mut built_in = zd_commands::builtin::waste_allocation_add_on(settings);
    built_in.steps.insert(0, zd_core::DataflowStep::on("rom"));
    let refused = s.run("dataflow.save", json!({ "name": "Bad", "content": built_in })).unwrap_err();
    assert!(refused.to_string().contains("rom is a built-in step"), "{refused}");
    let assumptions = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": dilution_csv([0.0; 4], [0.0; 4], "") })).unwrap())[0];
    let main = |add_ons: Vec<ObjectId>, own: Option<&str>| {
        let mut steps = final_steps();
        if let Some(name) = own {
            let at = steps.as_array().unwrap().len() - 1;
            steps.as_array_mut().unwrap().insert(at, json!({ "step": name, "allocation": { "script": "def allocate(column):\n    pass\n" } }));
        }
        json!({
            "fields": [
                { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
                { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            ],
            "steps": steps,
            "parameters": [assumptions],
            "add_ons": add_ons,
        })
    };
    let other = created(&s.run("dataflow.save", json!({ "name": "Other", "content": main(Vec::new(), None) })).unwrap())[0];
    let not_add_on = s.run("dataflow.save", json!({ "name": "M", "content": main(vec![other], None) })).unwrap_err();
    assert!(not_add_on.to_string().contains("Other is a main dataflow, not an add-on"), "{not_add_on}");
    let clash = s.run("dataflow.save", json!({ "name": "M", "content": main(vec![add_on], Some("loose_ground")) })).unwrap_err();
    assert!(clash.to_string().contains("Waste allocation's step loose_ground has the name of a step already run"), "{clash}");
    s.run("dataflow.save", json!({ "name": "M", "content": main(vec![add_on], None) })).unwrap();
}

/// Two blocks of strip 1, each 100 m by 50 m (5,000 m²): `ob` m of overburden over A coal 2 m over 4 m of waste below
/// (not mined); B1 at x 0, B2 at x 100. With `dips`, each block's dip set after it's measured.
fn two_blocks(s: &mut Session, obs: [f64; 2], dips: Option<[f64; 2]>) -> Vec<ObjectId> {
    let mut ids = Vec::new();
    for (k, (block, x)) in [("B1", 0.0), ("B2", 100.0)].into_iter().enumerate() {
        for (h, z0, z1, material, seam) in [("OB", 42.0, 42.0 + obs[k], "waste", "A"), ("A", 40.0, 42.0, "coal", "A"), ("below A", 36.0, 40.0, "waste", "")] {
            let mut a = json!({ "strip": 1.0, "block": block, "horizon": h, "material": material, "seam": seam });
            if material == "coal" {
                a["rd"] = json!(1.4);
                a["ash"] = json!(10.0);
            }
            ids.push(box_solid(s, &format!("1_{block}_{h}"), x, (z0, z1), a));
        }
    }
    s.run("solid.measure", json!({ "solids": ids })).unwrap();
    if let Some(dips) = dips {
        for (k, &id) in ids.iter().enumerate() {
            s.run("test.tag", json!({ "object": id, "attributes": { "dip": dips[k / 3] } })).unwrap();
        }
    }
    ids
}

/// A main dataflow for the starter: the measures and qualities, the built-in stages, the assumptions.
fn starter_main(s: &mut Session) -> ObjectId {
    let assumptions = created(&s.run("parameters.save", json!({ "name": free_name(s.project(), "assumptions"), "csv": dilution_csv([0.0; 4], [0.0; 4], "") })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
        ],
        "steps": final_steps(),
        "parameters": [assumptions],
    });
    created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": starter(content) })).unwrap())[0]
}

/// A value on block `block`'s seam A leaf.
fn on_block(t: &Table, block: &str, path: &str) -> f64 {
    let (blocks, seams) = (texts(t, "block"), texts(t, "seam"));
    (0..t.rows()).find(|&i| blocks[i].as_deref() == Some(block) && seams[i].as_deref() == Some("A")).and_then(|i| value(t, i, path)).unwrap_or(0.0)
}

/// Sources per table and the measured dip (Table setup plan, decision 3, workstream 3). B1's 40 m of OB at a measured dip
/// of 5°, B2's 60 m at 15°; no loose ground or wedge, a 60 m system of up to two zones: B1 two 20 m zones, B2 two of 30.
/// The site's factors grid has the dragline's share 0.4 at dip 0 and 0.5 at dip 20 with no thickness, rising 0.3 by 60 m
/// of zone, the rest poststrip, the total factor 0.2 over the share. By hand: B1, nearest dip 0 at 20 m, 0.4 + 0.1 = 0.5,
/// Dragline 100,000 m³ of its 200,000, rehandle 40,000; B2, nearest dip 20 at 30 m, 0.5 + 0.15 = 0.65, Dragline 195,000
/// of 300,000, rehandle 60,000. The table set to take dip from a design dip of 25° (a parameter column) instead: B1 reads
/// dip 20, 0.6, Dragline 120,000; B2 as before. The dataflow is untouched.
#[test]
fn each_column_reads_its_own_measured_dip_and_a_table_may_take_a_design_dip() {
    let mut s = session();
    let ids = two_blocks(&mut s, [40.0, 60.0], Some([5.0, 15.0]));
    created(&s.run("parameters.save", json!({ "name": "Waste allocation settings", "csv": "topsoil_thickness (m),freedig_thickness (m),min_drill_thickness (m),min_burden (m),system_max (m),max_zones,partings_max_thickness (m),wedge_thickness (m),check_tolerance (m3),design_dip (deg)\n0,0,3,10,60,2,3,0,0.01,25\n" })).unwrap());
    let mut grid = String::from("when method,when zone,dip (deg),width (m),coal_thickness (m),zone_thickness (m),cast,dozer_push,dragline,poststrip,dragline_total\n");
    for zone in [1, 2] {
        for (dip, base) in [(0, 0.4), (20, 0.5)] {
            for width in [0, 200] {
                for coal in [0, 20] {
                    for (thickness, rise) in [(0, 0.0), (60, 0.3)] {
                        let share: f64 = base + rise;
                        grid.push_str(&format!("2 zone,{zone},{dip},{width},{coal},{thickness},0,0,{share},{},{}\n", 1.0 - share, share + 0.2));
                    }
                }
            }
        }
    }
    created(&s.run("parameters.save", json!({ "name": "Dragline factors", "csv": grid })).unwrap());
    let main = starter_main(&mut s);
    s.add_waste_allocation(main).unwrap();
    let main_revision = s.project().object(main).unwrap().revision;
    let id = created(&s.run("reserves.run", json!({ "dataflow": main, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap())[0];
    let t = table(&s, id);
    let dragline = |t: &Table, b: &str| on_block(t, b, "Scheduled\\Waste\\Dragline\\Prime Volume");
    for (block, prime, rehandle, poststrip) in [("B1", 100_000.0, 40_000.0, 100_000.0), ("B2", 195_000.0, 60_000.0, 105_000.0)] {
        assert!((dragline(&t, block) - prime).abs() <= 1e-9 * prime, "{block}: {}", dragline(&t, block));
        assert!((on_block(&t, block, "Scheduled\\Waste\\Dragline\\Rehandle Volume") - rehandle).abs() <= 1e-9 * rehandle, "{block} rehandle");
        assert!((on_block(&t, block, "Scheduled\\Waste\\Poststrip\\Prime Volume") - poststrip).abs() <= 1e-9 * poststrip, "{block} poststrip");
    }

    // The table takes a design dip; the dataflow is as it was.
    let mut setup = t.setup().clone().unwrap();
    setup.sources.insert("dip".into(), zd_core::FieldSource::Parameter { column: "design_dip".into() });
    s.run("table.setup", json!({ "table": id, "setup": setup })).unwrap();
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    let t = table(&s, id);
    assert!((dragline(&t, "B1") - 120_000.0).abs() <= 1e-9 * 120_000.0, "B1 at the design dip: {}", dragline(&t, "B1"));
    assert!((dragline(&t, "B2") - 195_000.0).abs() <= 1e-9 * 195_000.0, "B2 as before: {}", dragline(&t, "B2"));
    assert_eq!(s.project().object(main).unwrap().revision, main_revision, "the dataflow untouched");
    let mut wrong = t.setup().clone().unwrap();
    wrong.sources.insert("dipp".into(), zd_core::FieldSource::Worked);
    let saved = s.run("table.setup", json!({ "table": id, "setup": wrong })).unwrap_err();
    assert!(saved.to_string().contains("the setup gives a source for dipp, a field Reserves and its add-ons haven't"), "{saved}");
    let mut p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    p.sources.insert("dipp".into(), zd_core::FieldSource::Worked);
    let refused = s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap_err();
    assert!(refused.to_string().contains("the setup says where dipp comes from, and Reserves has no field dipp"), "{refused}");
}

/// Each column chooses its own zones (Table setup plan, decision 3): the starter's defaults, a 40 m system of up to two
/// zones, two needing 30 m and one 10 m. B1's 25 m of OB, less 5 m of loose ground, is a 20 m system of one zone: Cast
/// 20,000 m³, Dozer Push 20,000, Dragline 60,000, its method `1 zone`. B2's 60 m, less 5, is a 40 m system of two 20 m
/// zones and 15 m of Excavator (75,000): Dragline 60,000 + 90,000 = 150,000, Poststrip 10,000, method `2 zone`, zones
/// `Zone 2; Zone 1`.
#[test]
fn each_column_chooses_its_zones_by_its_own_thickness() {
    let mut s = session();
    let ids = two_blocks(&mut s, [25.0, 60.0], None);
    let main = starter_main(&mut s);
    s.add_waste_allocation(main).unwrap();
    let made = created(&s.run("reserves.run", json!({ "dataflow": main, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap())[0];
    let t = table(&s, made);
    let at = |b: &str, process: &str| on_block(&t, b, &format!("Scheduled\\Waste\\{process}\\Prime Volume"));
    for (b, process, want) in [("B1", "Cast", 20_000.0), ("B1", "Dozer Push", 20_000.0), ("B1", "Dragline", 60_000.0), ("B2", "Dragline", 150_000.0), ("B2", "Poststrip", 10_000.0), ("B2", "Excavator", 75_000.0)] {
        assert!((at(b, process) - want).abs() <= 1e-9 * want, "{b} {process}: {}", at(b, process));
    }
    assert_eq!(at("B1", "Poststrip"), 0.0, "one zone, no poststrip");
    let words = |b: &str, column: &str| {
        let (blocks, seams, w) = (texts(&t, "block"), texts(&t, "seam"), texts(&t, column));
        (0..t.rows()).find(|&i| blocks[i].as_deref() == Some(b) && seams[i].as_deref() == Some("A")).and_then(|i| w[i].clone())
    };
    assert_eq!(words("B1", "Scheduled\\Waste\\method").as_deref(), Some("1 zone"));
    assert_eq!(words("B1", "Scheduled\\Waste\\zone").as_deref(), Some("Zone 1"));
    assert_eq!(words("B2", "Scheduled\\Waste\\method").as_deref(), Some("2 zone"));
    assert_eq!(words("B2", "Scheduled\\Waste\\zone").as_deref(), Some("Zone 2; Zone 1"));
}

/// Parameter tables per table (Table setup plan, decision 4, workstream 4). The dataflow reads `assumptions`, waste RD
/// 2.3. A case's own table, `Case waste`, gives waste RD 2.5 and a note no step reads. The reserves table's setup set to
/// read the case's table first, then the assumptions: run again, its waste RD is 2.5 and the dataflow is untouched. Read
/// by: the assumptions are read by the dataflow (p, table 1 of 1) and the table (p, table 2 of 2), their `rd` shadowed by
/// the case's table; the case's table is read by the table alone (p, table 1 of 2), its `rd` read, its note by nothing.
#[test]
fn a_table_reads_its_own_parameter_tables_and_read_by_says_who_reads_each_column() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let csv = |rd: f64| format!("when material,rd (t/m3),mad (%),mis (%),mrom (%),underburden_thickness (m)\nwaste,{rd},,,,0\ncoal,,3,8,10,\n");
    let flow = moist_flow(&mut s, &csv(2.3));
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap())[0];
    let Body::Dataflow(d) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    let assumptions = d.parameters[0];
    let flow_revision = s.project().object(flow).unwrap().revision;
    let case = created(&s.run("parameters.save", json!({ "name": "Case waste", "csv": "when material,rd (t/m3),note\nwaste,2.5,from the 50 m case\n" })).unwrap())[0];
    let waste_rd = |t: &Table| -> Vec<f64> { (0..t.rows()).filter_map(|r| value(t, r, &at(WASTE, "rd"))).collect() };
    assert!(waste_rd(&table(&s, id)).iter().all(|&rd| close(rd, 2.3)));

    let mut setup = table(&s, id).setup().unwrap();
    setup.tables = Some(vec![case, assumptions]);
    s.run("table.setup", json!({ "table": id, "setup": setup })).unwrap();
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    let rds = waste_rd(&table(&s, id));
    assert!(!rds.is_empty() && rds.iter().all(|&rd| close(rd, 2.5)), "the case's table read first: {rds:?}");
    assert_eq!(s.project().object(flow).unwrap().revision, flow_revision, "the dataflow untouched");

    let base = zd_commands::builtin::read_by(s.project(), assumptions).unwrap();
    let how: Vec<(String, String, String)> = base.readers.iter().map(|r| (r.kind.clone(), r.name.clone(), r.how.clone())).collect();
    assert_eq!(how, [("dataflow".to_string(), "Reserves".to_string(), "p, table 1 of 1".to_string()), ("table".to_string(), "Reserves Base".to_string(), "p, table 2 of 2".to_string())]);
    let rd = base.columns.iter().find(|c| c.column == "rd").unwrap();
    assert_eq!(rd.shadowed_by, ["Case waste"]);
    assert!(rd.read_by.contains(&"Reserves".to_string()), "{:?}", rd.read_by);
    let underburden = base.columns.iter().find(|c| c.column == "underburden_thickness").unwrap();
    assert!(!underburden.read_by.is_empty() && underburden.shadowed_by.is_empty(), "a built-in step's setting, the case's table without it");
    let theirs = zd_commands::builtin::read_by(s.project(), case).unwrap();
    assert_eq!(theirs.readers.iter().map(|r| r.how.as_str()).collect::<Vec<_>>(), ["p, table 1 of 2"]);
    let col = |name: &str| theirs.columns.iter().find(|c| c.column == name).unwrap().clone();
    assert_eq!(col("rd").read_by, ["Reserves Base"]);
    assert!(col("note").read_by.is_empty(), "no step, field or script reads the note");
}

/// One name, one parameter table (decision 4): a second `Method factors` is refused, naming the first, as is renaming
/// another table to it. A looked-up table renamed after its dataflow is saved is still read under the name the script
/// uses: run again, the dragline gives the same 187,500 m³, and the audit names the table by its new name.
#[test]
fn a_looked_up_table_is_read_after_a_rename_and_names_are_unique() {
    let mut s = session();
    let ids = allocation_column(&mut s, 60.0);
    let factors = created(&s.run("parameters.save", json!({ "name": "Method factors", "csv": "when zone,cast,dozer,dragline,dragline_total,adjust\n1,0.2,0.3,0.5,0.7,1\n2,0,0,1,1.5,1\n" })).unwrap())[0];
    let taken = s.run("parameters.save", json!({ "name": "Method factors", "csv": "when zone,cast\n1,0.1\n" })).unwrap_err();
    assert!(taken.to_string().contains(&format!("a parameter table named Method factors is there already ({factors})")), "{taken}");
    let system = "min_burden (m),system_max (m),zones,zone_thickness (m)\n10,50,2,25\n";
    let (flow, settings) = allocation_flow(&mut s, "Dragline", DRAGLINE_SYSTEM, system);
    let renamed = s.run("object.rename", json!({ "object": settings, "name": "Method factors" })).unwrap_err();
    assert!(renamed.to_string().contains("a parameter table named Method factors is there already"), "{renamed}");

    let run = |s: &mut Session| created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap())[0];
    let first = run(&mut s);
    let dragline = |s: &Session, t: ObjectId| at_seam(&table(s, t), Some("A"), "Scheduled\\Waste\\Dragline\\Prime Volume");
    assert!((dragline(&s, first) - 187_500.0).abs() < 1e-9);
    s.run("object.rename", json!({ "object": factors, "name": "Dragline method factors" })).unwrap();
    let again = run(&mut s);
    assert!((dragline(&s, again) - 187_500.0).abs() < 1e-9, "read under the name the script uses: {}", dragline(&s, again));
    let audit = texts(&table(&s, again), "Summary\\Audit\\parameters").into_iter().flatten().next().unwrap_or_default();
    assert!(audit.contains("Dragline method factors r") && audit.contains("(looked up)"), "the audit names it as it's called now: {audit}");
    let read = zd_commands::builtin::read_by(s.project(), factors).unwrap();
    assert!(read.readers.iter().any(|r| r.name == "Dragline" && r.how == "by name"), "{:?}", read.readers);
    assert!(read.columns.iter().find(|c| c.column == "dragline_total").unwrap().read_by.contains(&"Dragline".to_string()));
}

/// The Setup tab's view of a table (Table setup plan, decision 5, workstream 5). A table run by the starter with Waste
/// allocation added: run on its blocks' one layer (all six picked), its dataflow `Reserves` and the dataflow's add-on;
/// the add-on's allocations between `rom` and `final`, its checks last, each said to come from it; the dataflow's tables
/// first, then the add-on's; `dip` from the block's measure. Edited as the tab edits it, each the table's next revision:
/// its own parameter tables (`Case waste` first, its `rd` read, the assumptions' then given by it first), and a design
/// dip from a parameter column, marked its own. An add-on that's a main dataflow, a parameter table that isn't one and a
/// source for a field the dataflow hasn't are each refused, the table as it was.
#[test]
fn the_setup_tab_shows_what_fills_a_table_and_saves_each_edit() {
    let mut s = session();
    let ids = two_blocks(&mut s, [40.0, 60.0], None);
    let main = starter_main(&mut s);
    let (_, add_on) = s.add_waste_allocation(main).unwrap();
    assert_eq!(add_on, main, "waste allocation is the dataflow's own steps (0115, 5c-1)");
    let id = created(&s.run("reserves.run", json!({ "dataflow": main, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap())[0];
    let view = zd_commands::builtin::setup_view(s.project(), s.log(), id).unwrap();
    assert!(view.problems.is_empty(), "{:?}", view.problems);
    assert_eq!((view.dataflow.name.as_str(), view.own_add_ons, view.own_tables), ("Reserves", false, false));
    assert!(view.add_ons.is_empty(), "one list: no add-ons");
    assert_eq!((view.blocks.layers.len(), view.blocks.named, view.blocks.picked), (1, 0, 6));
    let step = |name: &str| view.steps.iter().position(|st| st.step == name).unwrap_or_else(|| panic!("{name}"));
    let (dragline, rom, fin) = (step("dragline_system"), step("rom"), step("final"));
    assert!(rom < dragline && dragline < fin, "the allocations between rom and final");
    assert_eq!((view.steps[dragline].kind.as_str(), view.steps[dragline].from.as_str()), ("allocation", "Reserves"));
    assert_eq!((view.steps[fin].kind.as_str(), view.steps[fin].from.as_str()), ("built-in", "Reserves"));
    let last = view.steps.last().unwrap();
    assert_eq!((last.kind.as_str(), last.from.as_str()), ("table script", "Reserves"));
    assert_eq!((view.tables[0].from.as_str(), view.tables[0].table.name.as_str()), ("dataflow", "assumptions"));
    assert!(view.tables.iter().all(|t| t.from == "dataflow") && view.tables.len() > 1, "{:?}", view.tables.iter().map(|t| (&t.table.name, &t.from)).collect::<Vec<_>>());
    let dip = view.fields.iter().find(|f| f.name == "dip").unwrap();
    assert_eq!((dip.from.as_str(), dip.own.is_none()), ("Reserves", true));
    assert!(matches!(dip.source, zd_core::FieldSource::Attribute { .. }), "{:?}", dip.source);
    let method = view.fields.iter().find(|f| f.name == "method").unwrap();
    assert!(method.words && method.from == "Reserves");

    // The tab's edits: its own parameter tables, a design dip.
    let revision = s.project().object(id).unwrap().revision;
    let case = created(&s.run("parameters.save", json!({ "name": "Case waste", "csv": "when material,rd (t/m3)\nwaste,2.5\n" })).unwrap())[0];
    let mut setup = view.setup.clone();
    setup.tables = Some(vec![case, view.tables[0].table.id]);
    setup.sources.insert("dip".into(), zd_core::FieldSource::Parameter { column: "design_dip".into() });
    s.run("table.setup", json!({ "table": id, "setup": setup })).unwrap();
    assert_eq!(s.project().object(id).unwrap().revision, revision + 1, "one edit, the table's next revision");
    let view = zd_commands::builtin::setup_view(s.project(), s.log(), id).unwrap();
    assert!(view.own_tables && view.problems.is_empty(), "{:?}", view.problems);
    assert_eq!((view.tables[0].table.name.as_str(), view.tables[0].from.as_str(), view.tables[0].read.clone()), ("Case waste", "table", vec!["rd".to_string()]));
    assert!(view.tables[1].shadowed.contains(&("rd".to_string(), "Case waste".to_string())), "{:?}", view.tables[1].shadowed);
    assert_eq!(view.fields.iter().find(|f| f.name == "dip").unwrap().own, Some(zd_core::FieldSource::Parameter { column: "design_dip".into() }));

    // Refused, the table as it was.
    let revision = s.project().object(id).unwrap().revision;
    let refuse = |s: &mut Session, change: &dyn Fn(&mut zd_core::TableSetup)| {
        let mut wrong = view.setup.clone();
        change(&mut wrong);
        s.run("table.setup", json!({ "table": id, "setup": wrong })).unwrap_err().to_string()
    };
    assert!(refuse(&mut s, &|w| w.add_ons = Some(vec![main])).contains("Reserves is a main dataflow, not an add-on"));
    assert!(refuse(&mut s, &|w| w.tables = Some(vec![add_on])).contains("Reserves isn't a parameter table"));
    assert!(refuse(&mut s, &|w| {
        w.sources.insert("dipp".into(), zd_core::FieldSource::Worked);
    })
    .contains("a source for dipp"));
    assert_eq!(s.project().object(id).unwrap().revision, revision);
}

/// Calculated columns on the Objects table (Table setup plan, decision 9, workstream 6). On the starter's two blocks, a
/// column `coal_tonnes`, volume by RD, is put on the Objects table, which makes its own table to hold it; worked out, A's
/// 100 × 50 × 2 m = 10,000 m³ at 1.4 is 14,000 t; the OB, with no RD, none. A second, `ash_twice`, is mapped to the field
/// `ash` by the table's own source (block attribute `ash_twice`): run again, each coal leaf's Imported ash is 20, its own
/// 10 doubled, taken as an attribute is; nothing is stored on the blocks, and the audit names the Objects table. A name the
/// Objects table has (`volume`) is refused; undone, the Objects table's own goes with its first column.
#[test]
fn a_calculated_column_on_the_objects_table_is_worked_when_shown_and_taken_as_a_field() {
    let mut s = session();
    let ids = two_blocks(&mut s, [40.0, 60.0], None);
    let main = starter_main(&mut s);
    let id = created(&s.run("reserves.run", json!({ "dataflow": main, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap())[0];
    let column = |name: &str, script: &str| json!({ "name": name, "unit": "", "script": script, "rule": { "by": "sum" } });
    let made = s.run("table.calculate", json!({ "objects": true, "column": column("coal_tonnes", "def formula(row):\n    row.coal_tonnes = row.volume * row.rd\n") })).unwrap();
    assert_eq!(created(&made).len(), 1, "the Objects table's own made with the first");
    let own = zd_commands::objects_own::objects_own(s.project()).unwrap().id;
    let refused = s.run("table.calculate", json!({ "objects": true, "column": column("volume", "def formula(row):\n    row.volume = 1\n") })).unwrap_err();
    assert!(refused.to_string().contains("volume is a column of the table's values already"), "{refused}");

    let solids = zd_commands::objects_own::solids(s.project());
    let (values, said, _) = zd_commands::objects_own::calculated_values(s.project(), &solids);
    let named = |n: &str| solids.iter().position(|&i| s.project().object(i).unwrap().name == n).unwrap();
    let zd_core::ColumnValues::Number(tonnes) = &values["coal_tonnes"].values else { panic!("numbers") };
    assert!((tonnes[named("1_B1_A")].unwrap() - 14_000.0).abs() < 1e-9);
    assert_eq!(tonnes[named("1_B1_OB")], None, "no RD, no tonnes");
    assert!(said.iter().any(|c| c.column == "coal_tonnes" && c.stopped == 4), "{said:?}");
    let grid = zd_commands::table_grid::grid_with(&zd_commands::objects_own::objects_table_with(s.project(), &solids, Some("rd")), &Default::default(), &|i| s.project().object(i).cloned()).unwrap();
    assert!(grid.columns.iter().any(|c| c.name == "coal_tonnes"), "the grid shows it");

    s.run("table.calculate", json!({ "objects": true, "column": column("ash_twice", "def formula(row):\n    row.ash_twice = row.ash * 2\n") })).unwrap();
    let mut setup = table(&s, id).setup().unwrap();
    setup.sources.insert("ash".into(), zd_core::FieldSource::Attribute { attribute: "ash_twice".into() });
    s.run("table.setup", json!({ "table": id, "setup": setup })).unwrap();
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    let t = table(&s, id);
    for b in ["B1", "B2"] {
        assert!((on_block(&t, b, "Imported\\Coal\\ash") - 20.0).abs() < 1e-12, "{b}: {}", on_block(&t, b, "Imported\\Coal\\ash"));
    }
    assert!(ids.iter().all(|&i| s.project().object(i).unwrap().attributes.get("ash_twice").is_none()), "nothing stored on the blocks");
    let audit = texts(&t, "Summary\\Audit\\parameters").into_iter().flatten().next().unwrap_or_default();
    assert!(audit.contains("Objects r2 (calculated columns)"), "{audit}");

    for _ in 0..4 {
        s.undo();
    }
    assert!(s.project().object(own).is_none(), "the Objects table's own goes with its first column");
}

/// Object scripts (Table setup plan, decision 10, workstream 6). The four blocks run on by their layer, filtered to strip
/// 3: `process` set from the horizon (words) and `discard` from the ash (a number). Each block it changes is revised once,
/// in one undo; a reserves table made before says its 4 blocks changed since. Setting `volume`, or a block it stops on, is
/// refused and nothing is written. A table script reads `table("Objects")`, and runs on the Objects table itself.
#[test]
fn an_object_script_sets_attributes_on_blocks_in_one_undo() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = moist_flow(&mut s, "when material,rd (t/m3),mad (%),mis (%),mrom (%),underburden_thickness (m)\nwaste,2.3,,,,0\ncoal,,3,8,10,\n");
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap())[0];
    let revisions: Vec<u32> = ids.iter().map(|&i| s.project().object(i).unwrap().revision).collect();
    let script = "def formula(row):\n    row.process = \"dragline\" if row.horizon == \"OB\" else \"loader\"\n    if row.material == \"coal\":\n        row.discard = 1 if row.ash > 12 else 0\n";
    s.run("object.script", json!({ "layers": ["blocks"], "filter": { "strip": "3" }, "source": script })).unwrap();
    let word = |s: &Session, i: ObjectId, k: &str| s.project().object(i).unwrap().attributes.get(k).cloned();
    for (k, &i) in ids.iter().enumerate() {
        let o = s.project().object(i).unwrap();
        assert_eq!(o.revision, revisions[k] + 1, "{} revised once", o.name);
        let horizon = zd_core::attribute_word(o.attributes.get("horizon").unwrap());
        assert_eq!(word(&s, i, "process"), Some(zd_core::AttrValue::Text(if horizon == "OB" { "dragline" } else { "loader" }.into())));
    }
    let coal = ids.iter().copied().find(|&i| s.project().object(i).unwrap().name == "3_B1_U").unwrap();
    assert_eq!(word(&s, coal, "discard"), Some(zd_core::AttrValue::Number(0.0)), "ash 10, kept");
    let changed = zd_commands::builtin::changed_since(s.project(), s.log(), id).unwrap();
    assert_eq!(changed.blocks, ids.len(), "{changed:?}");
    s.undo();
    assert!(ids.iter().all(|&i| word(&s, i, "process").is_none()), "one undo");

    let before: Vec<u32> = ids.iter().map(|&i| s.project().object(i).unwrap().revision).collect();
    let own = s.run("object.script", json!({ "objects": ids, "source": "def formula(row):\n    row.volume = 1\n" })).unwrap_err();
    assert!(own.to_string().contains("sets volume, which is the block's own"), "{own}");
    let stops = s.run("object.script", json!({ "objects": ids, "source": "def formula(row):\n    row.half = row.volume / 0\n" })).unwrap_err();
    assert!(stops.to_string().contains("nothing was written"), "{stops}");
    assert_eq!(ids.iter().map(|&i| s.project().object(i).unwrap().revision).collect::<Vec<_>>(), before);

    // Table scripts on the Objects table: by name, and run on it.
    let sums = "def run(t, p):\n    o = table(\"Objects\")\n    return o.where(material=\"coal\").group([\"block\"])\n";
    let made = created(&s.run("table.script", json!({ "table": id, "source": sums })).unwrap())[0];
    let volume = |t: &Table| match &t.column("volume").unwrap().values {
        ColumnValues::Number(v) => v.iter().flatten().sum::<f64>(),
        _ => panic!("numbers"),
    };
    let coal_volume: f64 = ids
        .iter()
        .filter_map(|&i| s.project().object(i))
        .filter(|o| zd_core::attribute_word(o.attributes.get("material").unwrap()) == "coal")
        .map(|o| match &o.body {
            Body::Solid(solid) => solid.volume(),
            _ => 0.0,
        })
        .sum();
    assert!((volume(&table(&s, made)) - coal_volume).abs() < 1e-6, "{} {coal_volume}", volume(&table(&s, made)));
    let on_it = created(&s.run("table.script", json!({ "objects": true, "source": "def run(t, p):\n    return t.group([\"block\"])\n" })).unwrap())[0];
    assert_eq!(table(&s, on_it).rows(), 2, "B1 and B2");
    let refused = s.run("table.script", json!({ "objects": true, "into": "columns", "source": "def run(t, p):\n    return t\n" })).unwrap_err();
    assert!(refused.to_string().contains("an object script (object.script) sets attributes"), "{refused}");
}

/// The blocks of `ids` as a CSV with a site's own column names (Tables and scripts plan, decision 12): a row a piece, its
/// keys and values, the volume its solid's and the thickness its volume over its 100 × 50 m footprint.
fn blocks_as_csv(s: &Session, ids: &[ObjectId]) -> String {
    let mut csv = String::from("Piece,Strip,Blk,Horizon,Seam_Name,Mat,RD_ad,Ash,Vol (m3),Thk_m,Order\n");
    let order = |h: &str| ALLOCATION_STACK.iter().position(|k| *k == h).unwrap();
    for &id in ids {
        let o = s.project().object(id).unwrap();
        let Body::Solid(solid) = &o.body else { panic!("a solid") };
        let word = |k: &str| o.attributes.get(k).map(zd_core::attribute_word).unwrap_or_default();
        let h = word("horizon");
        csv.push_str(&format!("{},{},{},{h},{},{},{},{},{},{},{}\n", o.name, word("strip"), word("block"), word("seam"), word("material"), word("rd"), word("ash"), solid.volume(), solid.volume() / 5000.0, order(&h)));
    }
    csv
}

/// A dataflow from any table (Tables and scripts plan, decision 12, workstream 9). The starter's two blocks run from their
/// solids; then the same blocks as a CSV with a site's own names (`Seam_Name`, `Mat`, `Vol (m3)`, `Thk_m`, `RD_ad`) read
/// by `table.import` and run through a mapping: every Imported, Insitu and ROM total is the solids' own, to 1e-9 of it.
/// The run says its volumes are imported (`reserves.imported_volumes`), the table's audit says where from, and the report
/// marks it. With no stack, the file's order column puts the horizons in order, the same again. Saved as the table's
/// setup, Run again reads the table, and the Setup tab shows its 6 rows.
#[test]
fn a_dataflow_runs_on_a_table_through_a_mapping_and_says_its_volumes_are_imported() {
    let mut s = session();
    let ids = two_blocks(&mut s, [40.0, 60.0], None);
    let main = starter_main(&mut s);
    let solids = created(&s.run("reserves.run", json!({ "dataflow": main, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves", "name": "From solids" })).unwrap())[0];
    let imported = created(&s.run("table.import", json!({ "name": "Deswik export", "csv": blocks_as_csv(&s, &ids) })).unwrap())[0];
    // A CSV read as it is is told no levels: it takes those its words columns name, written on it (decision 0129,
    // workstream 3). Its strip and its numbers are fields.
    assert_eq!(table(&s, imported).level_names(), ["Piece", "Blk", "Horizon", "Seam_Name", "Mat"]);
    assert!(!s.project().object(imported).unwrap().attributes.contains_key("levels"));
    let map = json!({ "volume": "Vol", "thickness": "Thk_m", "columns": { "strip": "Strip", "block": "Blk", "horizon": "Horizon", "seam": "Seam_Name", "material": "Mat", "rd": "RD_ad", "ash": "Ash", "name": "Piece" } });
    let ran = s.run("reserves.run", json!({ "dataflow": main, "input": { "table": imported, "map": map }, "stack": ALLOCATION_STACK, "layer": "reserves", "name": "From the table" })).unwrap();
    assert!(ran.notes.iter().any(|n| n.code == Some(Code::ImportedVolumes) && n.text.contains("Deswik export r1")), "{:?}", ran.notes);
    let from_table = created(&ran)[0];
    let (a, b) = (table(&s, solids), table(&s, from_table));
    let mut compared = 0;
    for c in a.columns.iter().filter(|c| c.rule == Some(zd_core::FieldRule::AddsUp) && ["Imported\\", "Insitu\\", "ROM\\"].iter().any(|f| c.name.starts_with(f))) {
        let (x, y) = (total(&a, &c.name), total(&b, &c.name));
        assert!((x - y).abs() <= 1e-9 * x.abs().max(1.0), "{}: {x} from solids, {y} from the table", c.name);
        compared += 1;
    }
    assert!(compared >= 6, "{compared} columns compared");
    assert!(total(&a, "ROM\\Coal\\tonnes") > 0.0);
    let audit = texts(&b, "Summary\\Audit\\input").into_iter().flatten().next().unwrap_or_default();
    assert_eq!(audit, "imported from Deswik export r1: volumes not of record");
    assert!(a.column("Summary\\Audit\\input").is_none(), "solids are the volume of record: nothing to say");
    let figures = zd_commands::report::reserves_figures("From the table", &b);
    assert_eq!(figures.imported.as_deref(), Some("imported from Deswik export r1: volumes not of record"));

    // No stack: the file's order column puts the horizons in order.
    let mut by_order = map.clone();
    by_order["order"] = json!("Order");
    let ordered = created(&s.run("reserves.run", json!({ "dataflow": main, "input": { "table": imported, "map": by_order }, "layer": "reserves", "name": "By order" })).unwrap())[0];
    assert!((total(&table(&s, ordered), "ROM\\Coal\\tonnes") - total(&a, "ROM\\Coal\\tonnes")).abs() <= 1e-9 * total(&a, "ROM\\Coal\\tonnes"));

    // Kept as the table's setup: Run again reads the table, and the Setup tab shows it.
    let p = rerun_params(s.project(), s.log(), from_table, &[]).unwrap();
    assert!(p.blocks.is_empty() && p.input.as_ref().map(|i| i.table) == Some(imported));
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    assert!((total(&table(&s, from_table), "ROM\\Coal\\tonnes") - total(&a, "ROM\\Coal\\tonnes")).abs() <= 1e-9 * total(&a, "ROM\\Coal\\tonnes"));
    let view = zd_commands::builtin::setup_view(s.project(), s.log(), from_table).unwrap();
    let input = view.input.unwrap();
    assert_eq!((input.table.name.as_str(), input.rows), ("Deswik export", 6));
    assert!(view.problems.is_empty(), "{:?}", view.problems);
}

/// A mapping that can't hold is refused before it runs, naming what's missing (decision 12): no volume column, a column
/// the table hasn't, a row with no volume, a horizon the stack hasn't, a piece with no material; and `table.setup`
/// refuses the same mapping, the table as it was.
#[test]
fn a_mapping_that_cant_hold_is_refused_before_it_runs() {
    let mut s = session();
    let ids = two_blocks(&mut s, [40.0, 60.0], None);
    let main = starter_main(&mut s);
    let csv = blocks_as_csv(&s, &ids);
    let imported = created(&s.run("table.import", json!({ "name": "Export", "csv": csv })).unwrap())[0];
    let run = |s: &mut Session, map: serde_json::Value, stack: &[&str]| s.run("reserves.run", json!({ "dataflow": main, "input": { "table": imported, "map": map }, "stack": stack, "layer": "reserves" })).unwrap_err().to_string();
    let base = json!({ "volume": "Vol", "thickness": "Thk_m", "columns": { "strip": "Strip", "block": "Blk", "horizon": "Horizon", "seam": "Seam_Name", "material": "Mat", "rd": "RD_ad", "ash": "Ash" } });
    let mut no_volume = base.clone();
    no_volume["volume"] = json!("");
    assert!(run(&mut s, no_volume, &ALLOCATION_STACK).contains("the mapping names no volume column"));
    let mut missing = base.clone();
    missing["volume"] = json!("Volume");
    assert!(run(&mut s, missing, &ALLOCATION_STACK).contains("reads the volume from Volume, a column Export hasn't"));
    let mut words = base.clone();
    words["volume"] = json!("Blk");
    assert!(run(&mut s, words, &ALLOCATION_STACK).contains("Export's Blk, mapped as the volume, holds words"));
    assert!(run(&mut s, base.clone(), &["OB", "A"]).contains("Export r1's horizons below A aren't in the stack (OB, A)"));
    // A file with no column of materials mapped: each piece says it has none.
    let no_material_csv = csv.replace(",Mat,", ",Kind,");
    let no_material = created(&s.run("table.import", json!({ "name": "No material", "csv": no_material_csv })).unwrap())[0];
    let mut unmapped = base.clone();
    unmapped["columns"].as_object_mut().unwrap().remove("material");
    let refused = s.run("reserves.run", json!({ "dataflow": main, "input": { "table": no_material, "map": unmapped }, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap_err();
    assert!(refused.to_string().contains("has no material: map the column that says coal or waste to material"), "{refused}");
    // A row with its volume left blank.
    let gap_csv: String = csv
        .lines()
        .enumerate()
        .map(|(i, l)| if i == 2 { l.split(',').enumerate().map(|(k, c)| if k == 8 { "" } else { c }).collect::<Vec<_>>().join(",") } else { l.to_string() })
        .collect::<Vec<_>>()
        .join("\n");
    let gap = created(&s.run("table.import", json!({ "name": "A gap", "csv": gap_csv })).unwrap())[0];
    let no_volume_row = s.run("reserves.run", json!({ "dataflow": main, "input": { "table": gap, "map": base }, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap_err();
    assert!(no_volume_row.to_string().contains("has no volume in Vol"), "{no_volume_row}");

    // A setup's mapping not yet whole is kept for the Setup tab to finish, said there, and Run again refuses it.
    let made = created(&s.run("reserves.run", json!({ "dataflow": main, "blocks": ids, "stack": ALLOCATION_STACK, "layer": "reserves" })).unwrap())[0];
    let mut setup = table(&s, made).setup().unwrap();
    setup.input = Some(zd_core::TableInput { table: imported, map: zd_core::InputMap { volume: "Volume".into(), ..Default::default() } });
    let saved = s.run("table.setup", json!({ "table": made, "setup": setup })).unwrap();
    assert!(saved.messages[0].contains("the mapping not yet whole"), "{:?}", saved.messages);
    let view = zd_commands::builtin::setup_view(s.project(), s.log(), made).unwrap();
    assert!(view.problems.iter().any(|p| p.contains("a column Export hasn't")), "{:?}", view.problems);
    let p = rerun_params(s.project(), s.log(), made, &[]).unwrap();
    let refused = s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap_err();
    assert!(refused.to_string().contains("a column Export hasn't"), "{refused}");
    let not_a_table = s.run("table.setup", json!({ "table": made, "setup": { "dataflow": main, "blocks": {}, "stack": ALLOCATION_STACK, "input": { "table": main, "map": { "volume": "Vol" } } } })).unwrap_err();
    assert!(not_a_table.to_string().contains("is a Dataflow, not a Table"), "{not_a_table}");
}

/// The AI script brief (decision 0104, points 1 and 2). For an object script on the starter's two blocks: the reference,
/// what to write and its limits, every column of the Objects table with whether it's words or a number, its meaning where
/// the engine knows it (`true_thickness` is vertical × cos dip, `seam` takes waste below) and how many rows have it; the
/// parameter tables with their columns; the script and the ask. Never a number from the blocks, and the words a column
/// holds only when asked. A formula's brief reads the dataflow as edited, its fields with where each starts; a fix brief
/// lists the problems with their lines.
#[test]
fn a_brief_names_every_column_with_its_meaning_and_the_words_only_when_asked() {
    use zd_commands::builtin::{BriefAsk, BriefFor, ScriptKind, brief};
    let mut s = session();
    let _ = two_blocks(&mut s, [40.0, 60.0], None);
    let main = starter_main(&mut s);
    let ask = |kind, words| BriefFor { kind: Some(kind), words, source: "def formula(row, p):\n    row.process = \"dragline\"\n".into(), ..Default::default() };
    let b = brief(s.project(), &ask(ScriptKind::Object, false)).unwrap();
    assert!(b.starts_with(zd_script::REFERENCE.trim().lines().next().unwrap()), "the reference first");
    assert!(b.contains("## What to write") && b.contains("never sets name, layer, kind, volume or tonnes"));
    let read = &b[b.find("## What it can read").unwrap()..b.find("## Parameter tables").unwrap()];
    assert!(read.contains("| `true_thickness` | number |") && read.contains("vertical × cos dip"), "{read}");
    assert!(read.contains("| `seam` | words |") && read.contains("waste takes the seam below it"));
    assert!(read.contains("6 of 6"), "how many rows have it");
    assert!(!read.contains("1.4") && !read.contains("100000"), "no value of a block: {read}");
    assert!(!b.contains("The words each word column holds"), "words only when asked");
    let with = brief(s.project(), &ask(ScriptKind::Object, true)).unwrap();
    assert!(with.contains("- `horizon`: A, OB, below A"), "{}", &with[with.find("The words each").unwrap()..]);
    assert!(b.contains("## Parameter tables") && b.contains("`assumptions"), "the parameter tables by name");
    assert!(b.contains("row.process = \"dragline\"") && b.contains("Answer with the whole script in one ```python block"));

    let Body::Dataflow(d) = &s.project().object(main).unwrap().body else { panic!("a dataflow") };
    let mut edited = (**d).clone();
    edited.fields.push(serde_json::from_value(json!({ "name": "strip_ratio", "kind": "other", "rule": { "by": "same", "total": "largest" }, "from": "worked" })).unwrap());
    let f = brief(s.project(), &BriefFor { kind: Some(ScriptKind::Formula), dataflow: Some(main), content: Some(edited), ..Default::default() }).unwrap();
    assert!(f.contains("| `strip_ratio` |") && f.contains("worked by a step"), "the dataflow as edited");
    assert!(f.contains("| `rd` |") && f.contains("block attribute `rd`"));
    let fix = brief(s.project(), &BriefFor { kind: Some(ScriptKind::Object), ask: BriefAsk::Fix, problems: vec![(Some(2), "`row.thicknes` isn't a name".into())], ..Default::default() }).unwrap();
    assert!(fix.contains("## The check found\n- line 2: `row.thicknes` isn't a name"));
    assert!(brief(s.project(), &BriefFor::default()).is_err(), "a kind is asked for");
}

/// Checking and trying a script without writing anything (decision 0104, point 4). An object script with a misspelt
/// name is refused on line 2, naming the field it meant; one that holds, tried on the blocks' layer, says the blocks it
/// would change and what it would set, and nothing is revised. A calculated column tried on A's coal row of the Objects
/// table sets 14,000 t (10,000 m³ at 1.4); a table script tried on the Objects table gives its rows; a formula is checked
/// against the dataflow as edited; a library's problem is on its line.
#[test]
fn a_script_is_checked_and_tried_without_writing_anything() {
    use zd_commands::builtin::{BriefFor, ScriptKind, check_script, try_script};
    let mut s = session();
    let ids = two_blocks(&mut s, [40.0, 60.0], None);
    let main = starter_main(&mut s);
    let revisions: Vec<u32> = ids.iter().map(|&i| s.project().object(i).unwrap().revision).collect();
    let on = |kind, source: &str| BriefFor { kind: Some(kind), source: source.into(), layers: vec!["blocks".into()], ..Default::default() };

    let bad = check_script(s.project(), &on(ScriptKind::Object, "def formula(row, p):\n    row.process = \"dragline\" if row.thicknes > 8 else \"truck\"\n")).unwrap();
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert_eq!(bad[0].line, Some(2));
    assert!(bad[0].message.contains("did you mean `thickness`"), "{}", bad[0].message);
    let tried = try_script(s.project(), &on(ScriptKind::Object, "def formula(row, p):\n    if row.material == \"waste\":\n        row.process = \"dragline\"\n"), 0).unwrap();
    assert!(tried.problems.is_empty() && tried.said[0].contains("4 changed"), "{:?}", tried.said);
    assert!(tried.said.iter().any(|l| l.contains("1_B1_OB: process = \"dragline\"")), "{:?}", tried.said);
    assert_eq!(ids.iter().map(|&i| s.project().object(i).unwrap().revision).collect::<Vec<_>>(), revisions, "nothing written");

    let coal = zd_commands::objects_own::solids(s.project()).iter().position(|&i| s.project().object(i).unwrap().name == "1_B1_A").unwrap();
    let calc = BriefFor { kind: Some(ScriptKind::Calculated), objects: true, name: "coal_t".into(), source: "def formula(row):\n    row.coal_t = row.volume * row.rd\n".into(), ..Default::default() };
    let tried = try_script(s.project(), &calc, coal).unwrap();
    assert!(tried.said.iter().any(|l| l == "sets coal_t = 14000"), "{:?}", tried.said);

    let table = BriefFor { kind: Some(ScriptKind::Table), objects: true, source: "def run(t, p):\n    return t.where(material=\"coal\").select([\"block\", \"volume\"])\n".into(), ..Default::default() };
    let tried = try_script(s.project(), &table, 0).unwrap();
    assert!(tried.said.iter().any(|l| l.starts_with("Objects script: 2 rows, 2 columns")), "{:?}", tried.said);
    assert!(tried.said.iter().any(|l| l == "columns: block, volume"), "{:?}", tried.said);
    assert_eq!(s.project().objects().filter(|o| matches!(o.body, Body::Table(_))).count(), 0, "no table made");

    let Body::Dataflow(d) = &s.project().object(main).unwrap().body else { panic!("a dataflow") };
    let formula = BriefFor { kind: Some(ScriptKind::Formula), content: Some((**d).clone()), name: "doubled".into(), source: "def formula(unit, p):\n    unit.ash = unit.ashh * 2\n".into(), ..Default::default() };
    let problems = check_script(s.project(), &formula).unwrap();
    assert!(problems.iter().any(|p| p.line == Some(2) && p.message.contains("ashh")), "{problems:?}");
    let library = BriefFor { kind: Some(ScriptKind::Library), name: "helpers".into(), source: "def twice(x):\n    return x *\n".into(), ..Default::default() };
    assert!(!check_script(s.project(), &library).unwrap().is_empty());
}

// Decision 0115, workstream 5a: `move` in a step, on the loss column (5,000 m² in plan): every move kept on the table
// with its block, where it went, its BCM and tonnes, its step, line and parameter rows, and where the material ended.

const MOVE_STEP: &str = r#"def allocate(column, p):
    units = column.units
    ob = [u for u in units if u.material == "waste" and u.seam == "A"][0]
    a = [u for u in units if u.material == "coal" and u.seam == "A"][0]
    ab = [u for u in units if u.material == "waste" and u.seam == "B"][0]
    column.move(a, "loss", kind="roof", into=ob, thickness=p.roof_loss_moved)
    column.move(a, "loss", kind="floor", into=ab, thickness=p.floor_loss_moved, end="bottom")
    column.move(ob, "dilution", kind="roof", into=a, thickness=p.roof_dilution_moved, end="bottom")
"#;

/// The built-in loss and dilution set to nothing; the step moves A's roof loss of 0.2 m into OB (1,000 m³), its floor
/// loss of 0.1 m into A-B (500 m³), and 0.1 m of OB's bottom into A as roof dilution (500 m³, 1,150 t at 2.3). ROM coal A
/// is then 8,500 m³ of coal (11,900 t at 10 % ash) and the dilution: 9,000 m³, 13,050 t at 211,000 / 13,050 = 16.1686 %
/// ash. Where the column's 120,000 m³ ended adds back to it, and all of it is kept through a save and reopen.
#[test]
fn a_step_moves_material_and_the_table_keeps_each_move_and_where_it_ended() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let (flow, _) = allocation_flow(&mut s, "Move", MOVE_STEP, "roof_loss_moved (m),floor_loss_moved (m),roof_dilution_moved (m)\n0.2,0.1,0.1\n");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    assert!(record.messages[0].contains("every column balanced"), "{}", record.messages[0]);
    let id = created(&record)[0];
    let t = table(&s, id);
    assert!(close(at_seam(&t, Some("A"), "ROM\\Coal\\volume"), 9_000.0), "{}", at_seam(&t, Some("A"), "ROM\\Coal\\volume"));
    let ash = 211_000.0 / 13_050.0;
    assert!(close(at_seam(&t, Some("A"), "ROM\\Coal\\ash"), ash), "{} against {ash}", at_seam(&t, Some("A"), "ROM\\Coal\\ash"));

    // Each move, in the order made.
    let got: Vec<(&str, &str, Option<&str>, f64, Option<f64>, &str, Option<u32>)> =
        t.moves.iter().map(|m| (m.from.as_str(), m.to.as_str(), m.into.as_deref(), m.bcm, m.tonnes, m.step.as_str(), m.line)).collect();
    let want = [
        ("1_B1_A", "loss (roof) into 1 waste A", Some("1_B1_OB"), 1_000.0, Some(1_400.0), "allocate", Some(6)),
        ("1_B1_A", "loss (floor) into 3 waste B", Some("1_B1_A-B"), 500.0, Some(700.0), "allocate", Some(7)),
        ("1_B1_OB", "dilution (roof) into 2 coal A", Some("1_B1_A"), 500.0, Some(1_150.0), "allocate", Some(8)),
    ];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(&want) {
        assert_eq!((g.0, g.1, g.2, g.5, g.6), (w.0, w.1, w.2, w.5, w.6));
        assert!(close(g.3, w.3) && close(g.4.unwrap(), w.4.unwrap()), "{g:?} against {w:?}");
    }
    assert!(t.moves.iter().all(|m| m.column == "Base › Pit › 1 › B1"), "{:?}", t.moves[0].column);
    // The parameter rows read by the time of each move: the roof loss's for the first, all three by the dilution.
    assert_eq!(t.moves[0].read, "Move settings r1 row 1: roof_loss_moved");
    assert_eq!(t.moves[2].read, "Move settings r1 row 1: roof_loss_moved; Move settings r1 row 1: floor_loss_moved; Move settings r1 row 1: roof_dilution_moved");
    assert_eq!(zd_commands::builtin::table_moves(s.project(), id, Some("1_b1_a")).unwrap().len(), 3, "off A, or into it");

    // Where the material ended: what's left where it lay, the losses and the dilution, adding back to 120,000 m³.
    let b = zd_commands::builtin::table_balance(s.project(), id).unwrap();
    assert!(close(b.total, 120_000.0), "{b:?}");
    for (k, v) in [("loss (roof)", 1_000.0), ("loss (floor)", 500.0), ("dilution (roof)", 500.0), ("ground", 118_000.0)] {
        assert!(close(b.ends[k], v), "{k}: {:?}", b.ends);
    }
    assert_eq!((b.columns, b.moves), (1, 3));

    // Saved and opened again: the moves and ends as they were.
    let dir = std::env::temp_dir().join(format!("zd-moves-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("moves.zdp");
    s.save(&path).unwrap();
    let opened = Session::open(&path).unwrap();
    let back = table(&opened, id);
    assert_eq!((&back.moves, &back.ends), (&t.moves, &t.ends));
    drop(opened);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Recipe and the Balance view read the moves (decision 0115, 5d): the Move step's cell holds the three moves it made
/// in the column and where the column stood after it, the step before's ends being the block before (120,000 m³ all in
/// the ground) and its own the block after (118,000 m³ left, 1,000 roof loss, 500 floor loss, 500 roof dilution). Under a
/// node of the table's tree, with or without the case, the moves are counted, listed up to a limit and added up by step
/// and destination; a strip the column isn't on has none and no ends.
#[test]
fn the_recipe_and_the_balance_view_read_a_step_s_moves() {
    use zd_commands::builtin::{column_under, table_balance_under, table_moves_under};
    let mut s = session();
    let ids = loss_column(&mut s);
    let (flow, _) = allocation_flow(&mut s, "Move", MOVE_STEP, "roof_loss_moved (m),floor_loss_moved (m),roof_dilution_moved (m)
0.2,0.1,0.1
");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let id = created(&record)[0];
    let words = |w: &[&str]| w.iter().map(|x| x.to_string()).collect::<Vec<_>>();

    let opened = table_column(s.project(), s.log(), id, &words(&["Pit", "1", "B1"]), &Unsaved::default()).unwrap();
    let at = opened.steps.iter().position(|c| c.step == "allocate").expect("the Move step's cell");
    let cell = &opened.steps[at];
    assert_eq!(cell.moves, table(&s, id).moves, "the step's moves are the table's: it's the only Move step");
    assert!(opened.steps.iter().enumerate().all(|(i, c)| i == at || c.moves.is_empty()), "no other step moves");
    let before = &opened.steps[at - 1].ends;
    assert_eq!(before.len(), 1, "{before:?}");
    assert!(close(before["ground"], 120_000.0), "{before:?}");
    for (k, v) in [("ground", 118_000.0), ("loss (roof)", 1_000.0), ("loss (floor)", 500.0), ("dilution (roof)", 500.0)] {
        assert!(close(cell.ends[k], v), "{k}: {:?}", cell.ends);
    }
    assert!(close(cell.ends.values().sum::<f64>(), 120_000.0));
    let json = serde_json::to_value(cell).unwrap();
    assert_eq!(json["moves"].as_array().map(Vec::len), Some(3), "sent with the cell");
    assert!(serde_json::to_value(&opened.steps[0]).unwrap().get("moves").is_none(), "none sent for a step that moves nothing");

    // Under a node: the pit, the strip with the case first, the block's seam below it; another strip none.
    assert!(column_under("Base › Pit › 1 › B1", &[]));
    assert!(column_under("Base › Pit › 1 › B1", &words(&["pit", "1"])));
    assert!(column_under("Base › Pit › 1 › B1", &words(&["Base", "Pit", "1"])));
    assert!(column_under("Base › Pit › 1 › B1", &words(&["Pit", "1", "B1", "A"])));
    assert!(!column_under("Base › Pit › 1 › B1", &words(&["Pit", "2"])));
    let under = table_moves_under(s.project(), id, &words(&["Pit"]), 2).unwrap();
    assert_eq!((under.count, under.moves.len()), (3, 2), "counted, listed up to the limit");
    let groups: Vec<(&str, &str, usize, f64, Option<f64>)> = under.groups.iter().map(|g| (g.step.as_str(), g.to.as_str(), g.count, g.bcm, g.tonnes)).collect();
    let want = [("allocate", "loss (roof)", 1, 1_000.0, 1_400.0), ("allocate", "loss (floor)", 1, 500.0, 700.0), ("allocate", "dilution (roof)", 1, 500.0, 1_150.0)];
    assert_eq!(groups.len(), want.len(), "{groups:?}");
    for (g, w) in groups.iter().zip(&want) {
        assert_eq!((g.0, g.1, g.2), (w.0, w.1, w.2));
        assert!(close(g.3, w.3) && close(g.4.unwrap(), w.4), "{g:?} against {w:?}");
    }
    let balance = table_balance_under(s.project(), id, &words(&["Pit", "1"])).unwrap();
    assert!(close(balance.total, 120_000.0) && balance.columns == 1 && balance.moves == 3, "{balance:?}");
    let elsewhere = table_moves_under(s.project(), id, &words(&["Pit", "2"]), 10).unwrap();
    assert_eq!((elsewhere.count, elsewhere.groups.len()), (0, 0));
    let none = table_balance_under(s.project(), id, &words(&["Pit", "2"])).unwrap();
    assert_eq!((none.columns, none.moves, none.total), (0, 0, 0.0));
}

/// A move asking for more than the unit holds stops the block, said with the unit, and nothing is trimmed.
#[test]
fn a_move_asking_for_more_than_is_there_stops_the_block() {
    let mut s = session();
    let ids = loss_column(&mut s);
    let (flow, _) = allocation_flow(&mut s, "Greedy move", MOVE_STEP, "roof_loss_moved (m),floor_loss_moved (m),roof_dilution_moved (m)\n3,0,0\n");
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": LOSS_STACK, "layer": "reserves" })).unwrap();
    let said = serde_json::to_string(&record.notes).unwrap();
    assert!(said.contains("move asks 3 m of A coal, which holds 2 m"), "{said}");
}

// Decision 0115, workstream 5b showed the starter Move steps give the built-in steps' tables to 1e-9 on these columns,
// the demo, PIT B and the large mine (`testdata/synthetic/starter_steps_match.py`); 5c-1 took the built-in steps out,
// so the tests above, written for them, run the starter steps and give the same known answers.


#[test]
fn a_pivot_s_totals_are_the_breakdown_s_nodes() {
    use zd_commands::reserves_view::breakdown;
    use zd_commands::table_pivot::{PivotAsk, pivot};
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "in_situ", "join_benches"]);
    let record = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let t = table(&s, created(&record)[0]);
    let pit = breakdown(&t, &["Pit".into()], &[]).unwrap();
    let mut checked = 0;
    for f in pit.fields.iter().filter(|f| f.words.is_none() && f.values[0].is_some()) {
        let rule = t.column(&f.column).and_then(|c| c.rule.clone());
        if rule.is_none() {
            continue;
        }
        let p = pivot(&t, &PivotAsk { node: vec!["Pit".into()], down: "seam".into(), across: "strip".into(), field: f.column.clone(), ..Default::default() }).unwrap();
        // The whole is the pit's node; each column's total is its strip's node.
        assert_eq!(p.total, pit.fields.iter().find(|g| g.column == f.column).unwrap().values[0], "{} total", f.column);
        for (k, strip) in p.columns.iter().enumerate() {
            let b = breakdown(&t, &["Pit".into(), strip.clone()], &[]).unwrap();
            let node = b.fields.iter().find(|g| g.column == f.column && g.words.is_none()).and_then(|g| g.values[0]);
            assert_eq!(p.column_totals[k], node, "{} in strip {strip}", f.column);
        }
        // A field that adds up: each row's and column's cells sum to its total.
        if p.adds_up {
            for (r, row) in p.cells.iter().enumerate() {
                let sum: f64 = row.iter().flatten().sum();
                assert!(close(sum, p.row_totals[r].unwrap_or(0.0)), "{} seam {}", f.column, p.rows[r]);
            }
        }
        checked += 1;
    }
    assert!(checked > 20, "{checked} fields checked");
}

/// One way to run a column (decision 0129, workstream 4): a step that stops a column stops it wherever the column is
/// run, with the Run's sentence. A formula can't lose ground: one that halves U's coal, edited in and not saved on a
/// table whose own run was sound, is refused on the first unit it sets the volume of. The units at a step, Open its
/// column and a traced formula cell each stop there; at the step before, both columns are there. Saved and run, the
/// Run says the same of both columns.
#[test]
fn a_step_that_stops_a_column_stops_it_in_every_preview_with_the_run_s_sentence() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "final"]);
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap())[0];
    let node: Vec<String> = ["Pit", "3", "B1"].map(String::from).to_vec();
    let opened = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
    let initialise = opened.steps.iter().position(|c| c.step == "initialise").unwrap();
    let formula = (initialise + 1..opened.steps.len()).find(|&i| opened.steps[i].kind == StepKind::Formula).expect("a starter formula after initialise");
    let unit = opened.steps[formula - 1].units.iter().find(|u| u.horizon == "U").unwrap().id;

    let Body::Dataflow(saved) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    let mut edited = (**saved).clone();
    let halve: zd_core::DataflowStep = serde_json::from_value(json!({ "step": "halve", "formula": { "when": { "material": "coal", "seam": "U" }, "script": "def formula(unit):\n    unit.volume = unit.volume / 2\n" } })).unwrap();
    let at = edited.steps.iter().position(|st| st.step == "initialise").unwrap() + 1;
    edited.steps.insert(at, halve);
    let steps = edited.steps.len();
    let edited = Unsaved::flow(std::sync::Arc::new(edited));
    let stops = |block: &str, solid: &str| format!("Pit/3/{block} at halve: it sets volume on {solid}: the volume is of record, and moving material is a built-in step's work");

    // The units at a step: both columns stop at `halve`; at `initialise`, before it, neither has.
    let after = units_at_step(s.project(), s.log(), id, steps, &edited).unwrap();
    assert_eq!(after.stopped, [stops("B1", "3_B1_U"), stops("B2", "3_B2_U_18")]);
    assert_eq!(after.table.rows(), 0, "a stopped column's units aren't in the table");
    let before = units_at_step(s.project(), s.log(), id, at, &edited).unwrap();
    assert!(before.stopped.is_empty() && before.table.rows() > 0);
    // Open its column, and a formula cell traced after the step.
    let err = table_column(s.project(), s.log(), id, &node, &edited).unwrap_err();
    assert_eq!(err.to_string(), CommandError::Invalid(stops("B1", "3_B1_U")).to_string());
    let err = column_trace(s.project(), s.log(), id, &node, formula + 1, unit, &edited).unwrap_err();
    assert_eq!(err.to_string(), CommandError::Invalid(stops("B1", "3_B1_U")).to_string());
    // As saved, with nothing edited, every column runs on.
    assert!(units_at_step(s.project(), s.log(), id, steps - 1, &Unsaved::default()).unwrap().stopped.is_empty());

    // Saved and run, the Run stops both columns with the same sentences.
    let Some(halved) = &edited.dataflow else { panic!("the edited dataflow") };
    let other = created(&s.run("dataflow.save", json!({ "name": "Halved", "content": &**halved })).unwrap())[0];
    let ran = s.run("reserves.run", json!({ "dataflow": other, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Halved run" }));
    let said = match &ran {
        Ok(record) => record.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n"),
        Err(refused) => refused.to_string(),
    };
    assert!(said.contains(&stops("B1", "3_B1_U")) && said.contains(&stops("B2", "3_B2_U_18")), "{said}");
}

/// A preview reads the table's setup as it is now (decision 0129, workstream 4). The table's run gave waste the
/// assumptions' RD of 2.3. Its setup is then given a row of its own, waste at 2.5: Open its column shows B1's OB at
/// 2.5 without a run, and says the setup has changed since the table was made, naming what. Run again, the table is
/// from the setup as it is and nothing has changed since.
#[test]
fn a_preview_reads_the_setup_as_it_is_now_and_says_what_changed_since_the_run() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "final"]);
    let id = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Reserves Base" })).unwrap())[0];
    let node: Vec<String> = ["Pit", "3", "B1"].map(String::from).to_vec();
    let ob_rd = |s: &Session| {
        let opened = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
        let rd = opened.steps.last().unwrap().units.iter().find(|u| u.horizon == "OB").unwrap().values["rd"];
        (rd, opened.changed)
    };
    assert_eq!(ob_rd(&s), (2.3, Vec::<String>::new()));

    let mut setup = table(&s, id).setup().unwrap();
    setup.parameters = Some(zd_core::ParameterTable::from_csv("when material,rd (t/m3)\nwaste,2.5\n").unwrap());
    s.run("table.setup", json!({ "table": id, "setup": setup })).unwrap();
    assert_eq!(ob_rd(&s), (2.5, vec!["Reserves Base's setup (its own parameter rows)".to_string()]));
    // The units at a step read the same setup: B1's and B2's OB, each at 2.5.
    let units = units_at_step(s.project(), s.log(), id, 1, &Unsaved::default()).unwrap();
    let rd = numbers(&units.table, "rd");
    assert!(rd.contains(&Some(2.5)) && !rd.contains(&Some(2.3)), "every waste unit of both blocks: {rd:?}");

    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    assert_eq!(ob_rd(&s), (2.5, Vec::<String>::new()));
}

/// A reserves table made before tables kept a setup is given one as its file opens (decision 0129, workstream 4):
/// the file the build of version 5 wrote (`zd-io/tests/data/setup-version-5.zdp`), opened by a session. `Reserves`
/// (every block of strip 3, a comment entered since its run) and `Reserves B1` (B1's four solids) each hold the
/// settings of the run that made them, with nothing said to have changed since; and as a project opens, each takes its
/// own copies of the dataflow and its assumptions. Run again from that setup, `Reserves` holds what it held, every
/// number to 1e-9 of itself, with its comment.
#[test]
fn a_table_given_its_setup_as_its_file_opened_runs_again_to_what_it_held() {
    let dir = std::env::temp_dir().join(format!("zd-setup-from-the-log-{}-{}", std::process::id(), ObjectId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("setups.zdp");
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../zd-io/tests/data/setup-version-5.zdp"), &path).unwrap();
    {
        let mut s = Session::open(&path).unwrap();
        assert_eq!(s.converted().iter().filter(|l| l.starts_with("2 reserves tables made before tables kept a setup hold the settings of the run that made them")).count(), 1, "{:?}", s.converted());
        let named = |s: &Session, name: &str| s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id;
        let (id, b1, flow) = (named(&s, "Reserves"), named(&s, "Reserves B1"), named(&s, "Flow"));
        let held = table(&s, id);
        for (table, blocks) in [(id, 9), (b1, 4)] {
            let setup = zd_commands::builtin::setup_of(s.project(), table).unwrap();
            assert_eq!((setup.blocks.ids.len(), setup.blocks.layers.len(), setup.stack.len()), (blocks, 0, STACK.len()));
            assert_ne!(setup.dataflow, flow, "its own copy of the dataflow, made as the project opened");
            assert_eq!(rerun_params(s.project(), s.log(), table, &[]).unwrap().blocks.len(), blocks);
        }
        // Open its column reads that setup, and nothing has changed since the run that made the table.
        let node: Vec<String> = ["Pit", "3", "B1"].map(String::from).to_vec();
        let opened = table_column(s.project(), s.log(), id, &node, &Unsaved::default()).unwrap();
        assert_eq!((opened.blocks.len(), opened.changed.clone()), (4, Vec::<String>::new()));

        let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
        s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
        let again = table(&s, id);
        assert_eq!(again.rows(), held.rows());
        let mut compared = 0;
        for c in &held.columns {
            match (&c.values, again.column(&c.name).map(|c| &c.values)) {
                (ColumnValues::Number(was), Some(ColumnValues::Number(now))) => {
                    for (a, b) in was.iter().zip(now) {
                        assert!(match (a, b) {
                            (Some(a), Some(b)) => close(*b, *a),
                            (None, None) => true,
                            _ => false,
                        }, "{}: {a:?} then {b:?}", c.name);
                        compared += 1;
                    }
                }
                (ColumnValues::Text(was), Some(ColumnValues::Text(now))) if !c.name.starts_with("Summary\\Audit") => assert_eq!(was, now, "{}", c.name),
                (_, None) => panic!("{} is gone", c.name),
                _ => {}
            }
        }
        assert!(compared > 100, "{compared} numbers compared");
        assert_eq!(texts(&again, "comment")[0].as_deref(), Some("checked"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The run that last wrote a table is not one undone (decision 0129, workstream 4, as the file's step from version 5
/// finds it). The table is run, run again, the second run undone, and a comment entered: its revision is the entry's,
/// and the run behind it is the first, not the one undone.
#[test]
fn the_run_behind_a_table_is_not_one_undone_before_values_were_entered() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s, &["initialise", "final"]);
    let first = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves" })).unwrap();
    let id = created(&first)[0];
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    assert_eq!(p.previous, Some(first.run));
    let second = s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
    assert_eq!(rerun_params(s.project(), s.log(), id, &[]).unwrap().previous, Some(second.run));
    assert_eq!(s.undo(), Some(second.run));
    s.run("table.enter", json!({ "table": id, "column": "comment", "words": true, "cells": [{ "row": 0, "value": "checked" }] })).unwrap();
    assert_eq!(rerun_params(s.project(), s.log(), id, &[]).unwrap().previous, Some(first.run));
}
