//! Take in again (Table model workstream 4, decision 0114): a table's own solids set beside the design cut again, in five
//! groups by block name; what's picked applied as one undo; a table made before 0110 taking its blocks in; a solid saying
//! its table and node.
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

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::builtin::{changed_since, rerun_params, solid_table, tables_following_a_layer, take_in_changes, TakeInChanges};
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

/// Writes ROM coal tonnes on a table's rows whose levels are the words given, as a run with a ROM stage does.
struct Rom;

#[derive(Serialize, Deserialize)]
struct RomParams {
    table: ObjectId,
    levels: std::collections::BTreeMap<String, String>,
    tonnes: f64,
}

impl Command for Rom {
    type Params = RomParams;
    const NAME: &'static str = "test.rom";

    fn spec(&self) -> CommandSpec {
        CommandSpec { name: Self::NAME, summary: "ROM", inputs: Vec::new(), params: Vec::new(), outputs: Vec::new() }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &RomParams) -> Result<Outcome, CommandError> {
        let object = inputs.object(p.table)?;
        let Body::Table(t) = &object.body else { panic!("a table") };
        let mut next = (**t).clone();
        let on = |i: usize| p.levels.iter().all(|(l, w)| matches!(t.column(l).map(|c| &c.values), Some(ColumnValues::Text(v)) if v[i].as_deref() == Some(w)));
        let values = ColumnValues::Number((0..t.rows()).map(|i| on(i).then_some(p.tonnes)).collect());
        let mut column = t.columns.iter().find(|c| matches!(c.values, ColumnValues::Number(_))).expect("a number column").clone();
        column.name = "ROM\\Coal\\tonnes".into();
        column.values = values;
        next.columns.push(column);
        Ok(Outcome::new(vec![Change::revise_body(object, Body::Table(Arc::new(next)))]))
    }
}

fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, Rom);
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

fn by_name(s: &Session, layer: LayerId, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.layer == layer && o.name == name).unwrap_or_else(|| panic!("{name} on its layer")).id
}

fn shift(s: &mut Session, id: ObjectId, dx: f64) {
    s.run("object.transform", json!({ "objects": [id], "transform": { "kind": "move", "by": [dx, 0.0, 0.0] } })).unwrap();
}

fn names(items: &[zd_commands::builtin::TakeItem]) -> Vec<&str> {
    items.iter().map(|i| i.name.as_str()).collect()
}

fn groups(c: &TakeInChanges) -> [Vec<&str>; 5] {
    [names(&c.added), names(&c.gone), names(&c.design), names(&c.table_changed), names(&c.both)]
}

#[test]
fn take_in_again_sorts_the_blocks_into_five_groups_and_applies_what_is_picked() {
    let mut s = session();
    blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let id = take_in(&mut s, flow, "Strip 3", "copy");
    run(&mut s, id);
    let (design, own) = (layer(&s, "blocks"), layer(&s, "Strip 3 solids"));
    let c = take_in_changes(s.project(), s.log(), id, None).unwrap();
    assert_eq!((c.same, c.layers.clone()), (8, vec!["blocks".to_string()]), "just taken in: all eight the same");

    // The design cut again: B2's L gone, a B3 U added, B1's OB moved 1 m. On the table, B1's U moved 1 m. Both moved B2's U.
    let b2_l = by_name(&s, design, "3_B2_L");
    s.run("object.delete", json!({ "object": b2_l })).unwrap();
    box_solid(&mut s, "3_B3_U", 200.0, (16.0, 20.0), json!({ "strip": 3.0, "block": "B3", "horizon": "U", "material": "coal", "seam": "U", "rd": 1.4, "ash": 10.0 }));
    let ob = by_name(&s, design, "3_B1_OB");
    shift(&mut s, ob, 1.0);
    let own_u = by_name(&s, own, "3_B1_U");
    shift(&mut s, own_u, 1.0);
    let (d_b2u, o_b2u) = (by_name(&s, design, "3_B2_U"), by_name(&s, own, "3_B2_U"));
    shift(&mut s, d_b2u, 1.0);
    shift(&mut s, o_b2u, 2.0);

    let c = take_in_changes(s.project(), s.log(), id, None).unwrap();
    assert_eq!(groups(&c), [vec!["3_B3_U"], vec!["3_B2_L"], vec!["3_B1_OB"], vec!["3_B1_U"], vec!["3_B2_U"]]);
    assert_eq!(c.same, 4);
    assert!(close(c.added[0].design_volume.unwrap(), 20_000.0) && close(c.gone[0].table_volume.unwrap(), 15_000.0), "{:?}", (&c.added, &c.gone));
    // A design cut again doesn't put the table out of date: only its own solid moved does.
    assert_eq!(changed_since(s.project(), s.log(), id).unwrap().blocks, 2, "B1's U and B2's U, the table's own");

    // Applied as picked: B3's U in, B1's OB replaced by the design's, B2's L off; the table's own edits kept.
    let r = s
        .run("table.take_in_again", json!({ "table": id, "add": [c.added[0].design], "replace": [[c.design[0].own, c.design[0].design]], "remove": [c.gone[0].own] }))
        .unwrap();
    assert!(r.messages.join(" ").contains("1 block taken in, 1 replaced by the design's, 1 taken off"), "{:?}", r.messages);
    assert_eq!(solids_on(&s, own).len(), 8);
    assert!(Arc::ptr_eq(&mesh(&s, by_name(&s, own, "3_B1_OB")), &mesh(&s, ob)), "the design's mesh, shared");
    let c = take_in_changes(s.project(), s.log(), id, None).unwrap();
    assert_eq!(groups(&c), [vec![], vec![], vec![], vec!["3_B1_U"], vec!["3_B2_U"]], "the table's own edits stay as the table has them");
    assert_eq!(c.same, 6);

    // Run: 75,000 m³ of coal (B2's L gone, B3's U in), 110,000 m³ of waste.
    run(&mut s, id);
    assert_in_situ(&table(&s, id), COAL - 15_000.0 + 20_000.0, WASTE);

    // Taking B2's U as the design has it, then one undo each back.
    s.run("table.take_in_again", json!({ "table": id, "replace": [[c.both[0].own, c.both[0].design]] })).unwrap();
    assert_eq!(groups(&take_in_changes(s.project(), s.log(), id, None).unwrap())[4], Vec::<&str>::new());
    s.undo();
    s.undo();
    s.undo();
    let c = take_in_changes(s.project(), s.log(), id, None).unwrap();
    assert_eq!(groups(&c), [vec!["3_B3_U"], vec!["3_B2_L"], vec!["3_B1_OB"], vec!["3_B1_U"], vec!["3_B2_U"]], "undone: as before");
}

#[test]
fn a_table_taken_in_by_move_moves_what_it_takes_in_again() {
    let mut s = session();
    blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let id = take_in(&mut s, flow, "Strip 3", "move");
    let design = layer(&s, "blocks");
    assert!(solids_on(&s, design).is_empty());
    let b3 = box_solid(&mut s, "3_B3_U", 200.0, (16.0, 20.0), json!({ "strip": 3.0, "block": "B3", "horizon": "U", "material": "coal", "seam": "U", "rd": 1.4, "ash": 10.0 }));
    let c = take_in_changes(s.project(), s.log(), id, None).unwrap();
    assert!(c.moved);
    assert_eq!(groups(&c)[0], vec!["3_B3_U"]);
    // Every one moved in left the design by that move: none is listed as gone, so none is taken off.
    assert!(c.gone.is_empty());
    s.run("table.take_in_again", json!({ "table": id, "add": [b3] })).unwrap();
    assert!(solids_on(&s, design).is_empty(), "moved off the design layer");
    assert_eq!(s.project().object(b3).unwrap().layer, layer(&s, "Strip 3 solids"));
}

#[test]
fn a_table_following_a_layer_takes_its_blocks_in_once_and_its_numbers_stay() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let made = s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Old" })).unwrap();
    let id = created(&made)[0];
    let before = table(&s, id);
    assert_eq!(tables_following_a_layer(s.project()), vec!["Old".to_string()]);
    assert!(s.run("table.take_in_again", json!({ "table": id })).unwrap_err().to_string().contains("follows a design layer"));

    let r = s.run("table.take_blocks_in", json!({ "table": id })).unwrap();
    assert!(r.messages.join(" ").contains("8 blocks copied onto Old solids"), "{:?}", r.messages);
    let own = layer(&s, "Old solids");
    let copies = solids_on(&s, own);
    assert_eq!(copies.len(), 8);
    for c in &copies {
        let name = &s.project().object(*c).unwrap().name;
        let d = by_name(&s, layer(&s, "blocks"), name);
        assert!(Arc::ptr_eq(&mesh(&s, *c), &mesh(&s, d)), "{name} shares its block's mesh");
    }
    let setup = table(&s, id).setup().unwrap();
    assert_eq!((setup.own_layer, setup.taken_from.as_ref().map(|f| f.layers.clone())), (Some(own), Some(vec![layer(&s, "blocks")])));
    assert!(tables_following_a_layer(s.project()).is_empty());
    assert_eq!(take_in_changes(s.project(), s.log(), id, None).unwrap().same, 8, "taken in: all eight the same");

    // Run again on its own: the same numbers, bit for bit; a design block deleted then changes nothing.
    run(&mut s, id);
    let after = table(&s, id);
    for c in before.columns.iter().filter(|c| matches!(c.values, ColumnValues::Number(_))) {
        assert_eq!(after.column(&c.name).map(|x| &x.values), Some(&c.values), "{} the same", c.name);
    }
    s.run("object.delete", json!({ "object": ids[0] })).unwrap();
    assert!(changed_since(s.project(), s.log(), id).unwrap().is_empty());
    assert!(s.run("table.take_blocks_in", json!({ "table": id })).unwrap_err().to_string().contains("its own already"));
}

#[test]
fn a_table_s_own_solid_says_its_table_and_node() {
    let mut s = session();
    let ids = blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let id = take_in(&mut s, flow, "Strip 3", "copy");
    let own = by_name(&s, layer(&s, "Strip 3 solids"), "3_B2_L");
    let found = solid_table(s.project(), own).unwrap();
    assert_eq!((found.table, found.name.as_str()), (id, "Strip 3"));
    assert_eq!(found.node, ["Pit", "3", "B2", "L"]);
    assert!(solid_table(s.project(), ids[0]).is_none(), "a design block is no table's");
}

/// The ROM tonnes a solid's Properties say (decision 0148): its leaf's, 15,000 m³ at 1.5 t/m³ on B2's L, for the only coal
/// solid there; none for the waste beside it on the leaf, before a run has any, or once a second coal solid shares it.
#[test]
fn a_table_s_own_coal_solid_says_its_rom_tonnes_only_when_they_are_its_own() {
    const ROM: f64 = 15_000.0 * 1.5;
    let mut s = session();
    blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let id = take_in(&mut s, flow, "Strip 3", "copy");
    let own = layer(&s, "Strip 3 solids");
    let (coal, waste) = (by_name(&s, own, "3_B2_L"), by_name(&s, own, "3_B2_U-L"));
    let rom = |s: &Session, solid| solid_table(s.project(), solid).unwrap().rom_t;
    run(&mut s, id);
    assert_eq!(rom(&s, coal), None, "no ROM column yet");

    s.run("test.rom", json!({ "table": id, "levels": { "block": "B2", "seam": "L" }, "tonnes": ROM })).unwrap();
    assert_eq!(rom(&s, coal), Some(ROM));
    assert_eq!(rom(&s, waste), None, "waste on the same leaf");
    assert_eq!(rom(&s, by_name(&s, own, "3_B1_L")), None, "another block's leaf holds none");

    s.run("test.tag", json!({ "object": waste, "attributes": { "material": "coal" } })).unwrap();
    assert_eq!((rom(&s, coal), rom(&s, waste)), (None, None), "two coal solids on the leaf");
}

/// Blocks nobody measured run all the same (decision 0161): the table's run measures its own solids first, only those with no
/// volume, and one cut again in the design is measured again, never read by its old shape.
#[test]
fn a_run_measures_the_blocks_with_no_volume_and_one_cut_again_afresh() {
    let mut s = session();
    blocks(&mut s, None);
    let flow = dataflow(&mut s);
    let Body::Dataflow(d) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
    let mut d = (**d).clone();
    for (field, attribute) in [("volume", "volume"), ("thickness", "true_thickness")] {
        d.fields.iter_mut().find(|f| f.field.name == field).unwrap().source = zd_core::FieldSource::Attribute { attribute: attribute.into() };
    }
    s.run("dataflow.save", json!({ "dataflow": flow, "name": "Reserves", "content": serde_json::to_value(d).unwrap() })).unwrap();
    let id = take_in(&mut s, flow, "Strip 3", "copy");
    let (design, own) = (layer(&s, "blocks"), layer(&s, "Strip 3 solids"));
    let commands = |r: &[RunRecord]| r.iter().map(|r| r.command.clone()).collect::<Vec<_>>();
    let measured = |r: &[RunRecord]| r.iter().find(|r| r.command == "solid.measure").map_or(0, |r| r.outputs.len());

    let before = s.undo_steps();
    let ran = s.run_table(id, &[]).unwrap();
    assert_eq!((commands(&ran), measured(&ran)), (vec!["solid.measure".to_string(), "reserves.run".to_string()], 8));
    assert_eq!(s.undo_steps(), before + 1, "one undo");
    assert_in_situ(&table(&s, id), COAL, WASTE);
    assert!(s.project().object(by_name(&s, design, "3_B1_OB")).unwrap().attributes.get("volume").is_none(), "the design's own solids are left as they are");
    let c = take_in_changes(s.project(), s.log(), id, None).unwrap();
    assert_eq!((c.same, groups(&c)), (8, [vec![], vec![], vec![], vec![], vec![]]), "measuring isn't an edit");
    let again = s.run_table(id, &[]).unwrap();
    assert_eq!(commands(&again), vec!["reserves.run".to_string()], "every block has its volume: none measured twice");

    // B1's overburden cut again 10 m higher, 100,000 m³ not 50,000: taken in, and measured by its new shape.
    let ob = by_name(&s, design, "3_B1_OB");
    s.run("object.delete", json!({ "object": ob })).unwrap();
    let ob = box_solid(&mut s, "3_B1_OB", 0.0, (20.0, 40.0), json!({ "strip": 3.0, "block": "B1", "horizon": "OB", "material": "waste", "seam": "U" }));
    s.run("table.take_in_again", json!({ "table": id, "replace": [[by_name(&s, own, "3_B1_OB"), ob]] })).unwrap();
    let ran = s.run_table(id, &[]).unwrap();
    assert_eq!(measured(&ran), 1, "{:?}", commands(&ran));
    assert_in_situ(&table(&s, id), COAL, WASTE + 50_000.0);

    // A volume someone wrote is theirs: left as it is.
    let u = by_name(&s, own, "3_B2_U");
    s.run("test.tag", json!({ "object": u, "attributes": { "volume": 19_000.0 } })).unwrap();
    assert_eq!(measured(&s.run_table(id, &[]).unwrap()), 0);
    assert_in_situ(&table(&s, id), COAL - 1_000.0, WASTE + 50_000.0);
}
