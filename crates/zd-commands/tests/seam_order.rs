//! A table's seams listed top down by every block's own order, whichever strip comes first (decision 0111, amended
//! 30 December 2026), and by its solids where it has them (31 December). By hand: strip 1 is at the subcrop with only OB and L, strip 2 has OB, U and L, each an hour's dig, so
//! strip 2 goes OB, U, L from hours 2, 3 and 4.

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::schedule_setup;
use zd_core::{Body, ColumnValues, ObjectId, Table};

const SUBCROP: &str = "Strip,Block,Seam,Volume (m3)\nS1,B1,OB,1000\nS1,B1,L,1000\nS2,B1,OB,1000\nS2,B1,U,1000\nS2,B1,L,1000\n";
const TITLE: &str = "Seams in order down the pit";

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("not a table") };
    (**t).clone()
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

/// The reserves and a schedule on them that only goes down the stack.
fn scheduled() -> (Session, ObjectId, ObjectId) {
    scheduled_on(SUBCROP)
}

fn scheduled_on(reserves: &str) -> (Session, ObjectId, ObjectId) {
    scheduled_named("Seam", reserves)
}

/// As [`scheduled`], the seam level called `seam`.
fn scheduled_named(seam: &str, reserves: &str) -> (Session, ObjectId, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let t = import(&mut s, "Reserves", &reserves.replacen("Seam", seam, 1));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": seam }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nDig,Volume,1,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let deps = import(&mut s, "Dependencies", "rule\ndown the stack\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "dependencies": deps })).unwrap();
    let id = named(&s, "Base");
    (s, t, id)
}

/// The order the run dug strip 2 in.
fn dug_in_strip_2(s: &mut Session, id: ObjectId) -> Vec<String> {
    dug_in_strip_2_by(s, id, "Seam")
}

fn dug_in_strip_2_by(s: &mut Session, id: ObjectId, level: &str) -> Vec<String> {
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let out = table(s, named(s, "Base output"));
    let words = |n: &str| match &out.columns.iter().find(|c| c.name.eq_ignore_ascii_case(n)).unwrap().values {
        ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect::<Vec<_>>(),
        _ => panic!("{n} isn't words"),
    };
    let ColumnValues::Number(start) = &out.columns.iter().find(|c| c.name.eq_ignore_ascii_case("start hour")).unwrap().values else { panic!("no start hour") };
    let (strip, seam) = (words("Strip"), words(level));
    let mut rows: Vec<usize> = (0..out.rows()).filter(|&r| strip[r] == "S2").collect();
    rows.sort_by(|&a, &b| start[a].unwrap().total_cmp(&start[b].unwrap()));
    rows.into_iter().map(|r| seam[r].clone()).collect()
}

#[test]
fn the_seam_above_is_dug_first_though_the_first_strip_hasnt_got_it() {
    let (mut s, t, id) = scheduled();
    assert_eq!(table(&s, t).positions("Seam").unwrap(), ["OB", "U", "L"]);
    assert_eq!(dug_in_strip_2(&mut s, id), ["OB", "U", "L"]);
    assert!(schedule_setup(s.project(), id).unwrap().check.iter().all(|l| l.title != TITLE), "nothing to say of a list in order");
}

#[test]
fn a_list_made_the_old_way_is_said_in_the_check_and_put_right_from_the_blocks() {
    let (mut s, t, id) = scheduled();
    let set = |s: &mut Session, seams: &[&str]| s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": seams }] })).unwrap();
    set(&mut s, &["OB", "L", "U"]);
    assert_eq!(dug_in_strip_2(&mut s, id), ["OB", "L", "U"], "a saved list is kept as it is, wrong or not");
    let view = schedule_setup(s.project(), id).unwrap();
    let line = view.check.iter().find(|l| l.title == TITLE).expect("said in the check");
    assert!(!line.ok && !line.refuses && view.ready, "said, never in the way");
    assert_eq!(line.said, "The Seam list of Reserves has L above U, and its blocks have U on top, so what's above what is wrong. In Levels… on Reserves, pick Seam, then As the data brings them.");
    // What As the data brings them orders by: OB, L and U are first, third and second down the blocks.
    let model = zd_commands::reserves_view::table_model(s.project(), &table(&s, t));
    assert_eq!(model.first_at[2], [Some(0), Some(2), Some(1)]);
    assert_eq!(model.first_at[0], [Some(0), Some(2)], "any other level by its first row, as it was");
    // A planner's own order is theirs: nothing said.
    set(&mut s, &["L", "U", "OB"]);
    assert!(schedule_setup(s.project(), id).unwrap().check.iter().all(|l| l.title != TITLE));
}

/// A box solid of a leaf from one RL up to another, with the leaf's words as its attributes.
fn leaf_solid(s: &mut Session, strip: &str, seam: &str, z: (f64, f64)) {
    let vertices: Vec<[f64; 3]> = (0..8).map(|k| [if k & 1 == 1 { 100.0 } else { 0.0 }, if k & 2 == 2 { 50.0 } else { 0.0 }, if k & 4 == 4 { z.1 } else { z.0 }]).collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let run = s.run("solid.from_mesh", json!({ "name": format!("{strip} {seam}"), "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap();
    let cells: Vec<_> = [("Strip", strip), ("Block", "B1"), ("Seam", seam)].iter().map(|(k, v)| json!({ "object": run.outputs[0].id, "attribute": k, "value": v })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
}

#[test]
fn a_list_the_solids_have_the_other_way_is_said_and_put_right_whatever_order_the_rows_are_in() {
    // Rows as words sort, L, OB, U; by the solids the stack is OB, U, L in both strips. The rows bring them L, OB, U, so by
    // them there's nothing wrong.
    const SORTED: &str = "Strip,Block,Seam,Volume (m3)\nS1,B1,L,1000\nS1,B1,OB,1000\nS1,B1,U,1000\nS2,B1,L,1000\nS2,B1,OB,1000\nS2,B1,U,1000\n";
    let (mut s, t, id) = scheduled_on(SORTED);
    assert_eq!(table(&s, t).positions("Seam").unwrap(), ["L", "OB", "U"]);
    let said = |s: &Session| schedule_setup(s.project(), id).unwrap().check.into_iter().find(|l| l.title == TITLE);
    assert!(said(&s).is_none(), "no solids, so nothing to go by but the rows");
    for strip in ["S1", "S2"] {
        for (seam, z) in [("OB", (20.0, 60.0)), ("U", (15.0, 20.0)), ("L", (0.0, 5.0))] {
            leaf_solid(&mut s, strip, seam, z);
        }
    }
    let line = said(&s).expect("said in the check");
    assert!(!line.ok && !line.refuses, "said, never in the way");
    assert_eq!(line.said, "The Seam list of Reserves has L above OB, and the solids have OB on top in 2 blocks (1 more pair is the wrong way round too), so what's above what is wrong. In Levels… on Reserves, pick Seam, then As the data brings them.");
    assert_eq!(dug_in_strip_2(&mut s, id), ["L", "OB", "U"], "a saved list is kept as it is, wrong or not");
    // As the data brings them puts L, OB and U third, first and second.
    let object = s.project().object(t).unwrap();
    let model = zd_commands::reserves_view::table_model_of(s.project(), object, &table(&s, t));
    assert_eq!(model.first_at[2], [Some(2), Some(0), Some(1)]);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["OB", "U", "L"] }] })).unwrap();
    assert!(said(&s).is_none(), "in order by the solids, though the rows have L first");
    assert_eq!(dug_in_strip_2(&mut s, id), ["OB", "U", "L"]);
}

/// The same pit with its seams called plies (decision 0159). Not marked, nothing says they stack: each is its own block
/// and they're dug as their words sort. Marked, it's OB, U then L, as the pit whose level is called Seam.
#[test]
fn a_seam_level_by_another_name_is_marked_and_dug_down_the_stack() {
    let (mut s, t, id) = scheduled_named("Ply", SUBCROP);
    assert_eq!(dug_in_strip_2_by(&mut s, id, "Ply"), ["L", "OB", "U"]);
    let ready = |s: &Session| zd_commands::table_ready::schedule_ready(s.project(), t).unwrap();
    let levels = |s: &Session| ready(s).lines.iter().find(|l| l.line == zd_commands::table_ready::ReadyLine::Levels).unwrap().clone();
    assert!(levels(&s).ok && levels(&s).said.contains("No level is the seam, so nothing is dug down a stack: where one is, mark it on Levels…"), "{}", levels(&s).said);
    let run = s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Ply", "positions": ["L", "OB", "U"], "seam": true }] })).unwrap();
    assert!(run.messages[0].contains("Ply is the seam"), "{:?}", run.messages);
    assert_eq!(table(&s, t).positions("Ply").unwrap(), ["OB", "U", "L"], "a list nobody ordered goes by the blocks");
    assert!(!levels(&s).said.contains("No level is the seam"), "{}", levels(&s).said);
    assert_eq!(dug_in_strip_2_by(&mut s, id, "Ply"), ["OB", "U", "L"]);
    let out = table(&s, named(&s, "Base output"));
    assert_eq!(out.seam_level().map(|k| out.levels[k].name.as_str()), Some("Ply"), "the output's too");
    // Set again without the mark, it's kept; said not the seam, it's off.
    let set = |s: &mut Session, ply: serde_json::Value| s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, ply] })).unwrap();
    set(&mut s, json!({ "name": "Ply", "positions": ["U", "OB", "L"] }));
    assert_eq!((table(&s, t).seam_level(), table(&s, t).positions("Ply").unwrap().join(" ")), (Some(2), "U OB L".into()), "a planner's own order is theirs");
    set(&mut s, json!({ "name": "Ply", "positions": ["OB", "U", "L"], "seam": false }));
    assert_eq!(table(&s, t).seam_level(), None);
}
