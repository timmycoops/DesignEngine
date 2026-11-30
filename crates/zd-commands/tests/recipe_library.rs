//! A table's own recipe and the library (decision 0111, workstream 2, the Build Plan's "Recipe and library plan").
//!
//! A made-up pit: strips 1 to 4, one block each, 100 m by 50 m, OB from RL 20 to 30 (waste, 50,000 m³ at RD 2.3 from the
//! assumptions, 115,000 t) over the L seam from RL 12 to 15 (coal, 15,000 m³ at RD 1.5). Two tables run on one dataflow
//! and one assumptions table, as projects made before this workstream did.

use std::collections::BTreeMap;

use serde_json::json;
use zd_commands::builtin::{library_add_preview, library_changes, library_save, rerun_params, table_compare, table_recipe};
use zd_commands::{RunRecord, Session};
use zd_core::recipe::{IN_LIBRARY, LIBRARY_ITEM, LIBRARY_REVISION, Library, LibraryBody, LibraryItem, owner_of};
use zd_core::{AttrValue, Body, ChangeKind, ColumnValues, ObjectId, ParameterTable, Table};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;
const STACK: [&str; 2] = ["OB", "L"];

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn said(record: &RunRecord) -> String {
    record.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join(" | ")
}

fn box_solid(s: &mut Session, name: &str, x: f64, z: (f64, f64), attributes: serde_json::Value) -> ObjectId {
    let (x0, x1, y0, y1) = (x, x + 100.0, 0.0, 50.0);
    let vertices: Vec<[f64; 3]> = (0..8)
        .map(|i| [E + if i & 1 == 1 { x1 } else { x0 }, N + if i >> 1 & 1 == 1 { y1 } else { y0 }, if i >> 2 & 1 == 1 { z.1 } else { z.0 }])
        .collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": name, "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
    let cells: Vec<serde_json::Value> = attributes.as_object().unwrap().iter().map(|(k, v)| json!({ "object": id, "attribute": k, "value": v })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    id
}

fn pit(s: &mut Session) -> Vec<ObjectId> {
    let mut ids = Vec::new();
    for strip in 1..=4 {
        let x = (strip as f64 - 1.0) * 100.0;
        let strip = strip as f64;
        ids.push(box_solid(s, &format!("{strip}_B1_OB"), x, (20.0, 30.0), json!({ "horizon": "OB", "material": "waste", "seam": "L", "strip": strip, "block": "B1" })));
        ids.push(box_solid(s, &format!("{strip}_B1_L"), x, (12.0, 15.0), json!({ "horizon": "L", "material": "coal", "seam": "L", "rd": 1.5, "ash": 12.0, "strip": strip, "block": "B1" })));
    }
    ids
}

/// The reserves dataflow, reading its waste RD from `assumptions`.
fn reserves(s: &mut Session) -> ObjectId {
    let table = created(&s.run("parameters.save", json!({ "name": "assumptions", "csv": "when material,rd (t/m3)\nwaste,2.3\n" })).unwrap())[0];
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "add_up": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "add_up": { "by": "sum" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "add_up": { "by": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "add_up": { "by": "mass", "density": "rd" }, "from": "attribute", "attribute": "ash" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "final" }],
        "parameters": [table],
    });
    created(&s.run("dataflow.save", json!({ "name": "Reserves", "content": content })).unwrap())[0]
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    (**t).clone()
}

/// Every number column's values, bit for bit.
fn numbers(t: &Table) -> Vec<(String, Vec<Option<u64>>)> {
    t.columns
        .iter()
        .filter_map(|c| match &c.values {
            ColumnValues::Number(v) => Some((c.name.clone(), v.iter().map(|x| x.map(f64::to_bits)).collect())),
            ColumnValues::Text(_) => None,
        })
        .collect()
}

fn total(t: &Table, name: &str) -> f64 {
    let Some(c) = t.column(name) else { panic!("no column {name}") };
    let ColumnValues::Number(v) = &c.values else { panic!("numbers") };
    v.iter().flatten().sum()
}

fn run_again(s: &mut Session, id: ObjectId) {
    let p = rerun_params(s.project(), s.log(), id, &[]).unwrap();
    s.run("reserves.run", serde_json::to_value(&p).unwrap()).unwrap();
}

/// Two tables on one dataflow and one assumptions table, as before this workstream: their ids and the dataflow's.
fn two_tables(s: &mut Session) -> (ObjectId, ObjectId, ObjectId) {
    let ids = pit(s);
    let flow = reserves(s);
    let a = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Base" })).unwrap())[0];
    let b = created(&s.run("reserves.run", json!({ "dataflow": flow, "blocks": ids, "stack": STACK, "layer": "reserves", "name": "Roads 50m" })).unwrap())[0];
    (a, b, flow)
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("zd-recipe-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const WASTE_TONNES: &str = "Imported\\Waste\\tonnes";

#[test]
fn tables_sharing_a_recipe_get_their_own_on_open_and_their_numbers_stay() {
    let mut s = Session::with_builtins();
    let (a, b, flow) = two_tables(&mut s);
    let shared = table(&s, a).setup.unwrap().dataflow;
    assert_eq!(shared, table(&s, b).setup.unwrap().dataflow, "both run on one dataflow, as before");
    let before = (numbers(&table(&s, a)), numbers(&table(&s, b)));
    assert_eq!(total(&table(&s, a), WASTE_TONNES), 4.0 * 50_000.0 * 2.3, "115,000 t of waste a block at RD 2.3");

    let dir = temp("open");
    let path = dir.join("two tables.zdp");
    s.save(&path).unwrap();
    let mut s = Session::open(&path).unwrap();
    let notes = s.converted().to_vec();
    assert!(notes.iter().any(|n| n.starts_with("Base: its own recipe, 2 copied for it")), "{notes:?}");
    assert!(notes.iter().any(|n| n.starts_with("Roads 50m: its own recipe, 2 copied for it")), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("2 shared dataflows and parameter tables kept in the project's library") && n.contains("Reserves") && n.contains("assumptions")), "{notes:?}");
    let (ta, tb) = (table(&s, a), table(&s, b));
    let (fa, fb) = (ta.setup.as_ref().unwrap().dataflow, tb.setup.as_ref().unwrap().dataflow);
    assert!(fa != flow && fb != flow && fa != fb, "each its own dataflow");
    let owner = |id: ObjectId| owner_of(&s.project().object(id).unwrap().attributes);
    assert_eq!((owner(fa), owner(fb)), (Some(a), Some(b)));
    let original = &s.project().object(flow).unwrap().attributes;
    assert_eq!(original.get(IN_LIBRARY), Some(&AttrValue::Text("yes".into())), "the shared original kept in the project's library");
    // Each copy reads its own assumptions.
    let Body::Dataflow(da) = &s.project().object(fa).unwrap().body else { panic!() };
    let Body::Dataflow(db) = &s.project().object(fb).unwrap().body else { panic!() };
    let (pa, pb) = (da.parameters[0], db.parameters[0]);
    assert!(pa != pb && owner(pa) == Some(a) && owner(pb) == Some(b));
    assert_eq!(s.project().object(pa).unwrap().name, "assumptions (Base)");

    // Running both again gives the same numbers, bit for bit.
    run_again(&mut s, a);
    run_again(&mut s, b);
    assert_eq!((numbers(&table(&s, a)), numbers(&table(&s, b))), before, "every number the same after the copies");

    // Base's own waste RD changed: only Base moves.
    s.run("parameters.save", json!({ "table": pa, "name": "assumptions (Base)", "csv": "when material,rd (t/m3)\nwaste,2.5\n" })).unwrap();
    run_again(&mut s, a);
    run_again(&mut s, b);
    assert!((total(&table(&s, a), WASTE_TONNES) - 4.0 * 50_000.0 * 2.5).abs() < 1e-6);
    assert_eq!(numbers(&table(&s, b)), before.1, "Roads 50m didn't move");

    // Saved and opened again: nothing more to convert.
    s.save(&path).unwrap();
    let again = Session::open(&path).unwrap();
    assert!(again.converted().is_empty(), "{:?}", again.converted());
    drop(again);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Site mining factors: 10 rows by strip and seam, 2 by ply.
const FACTORS: &str = "when strip,when seam,when ply,roof loss (m),recovery (%)\n,L,,0.10,95\n,OB,,0,100\n1,L,,0.15,92\n2,L,,0.15,92\n3,L,,0.10,95\n4,L,,0.10,95\n1,OB,,0,100\n2,OB,,0,100\n3,OB,,0,100\n4,OB,,0,100\n,L,L2a,0.05,90\n,L,L2b,0.05,90\n";

#[test]
fn add_from_library_maps_keys_and_lists_the_rows_it_cannot_map() {
    let mut s = Session::with_builtins();
    let (a, _, _) = two_tables(&mut s);
    s.run("table.own_recipe", json!({ "table": a })).unwrap();
    let factors = created(&s.run("parameters.save", json!({ "name": "factors to save", "csv": FACTORS })).unwrap())[0];
    let Body::ParameterTable(t) = &s.project().object(factors).unwrap().body else { panic!() };
    let dir = temp("add");
    let lib_path = dir.join("site.zdlib");
    let mut lib = Library::default();
    lib.add(LibraryItem { name: "Site mining factors".into(), note: "the site's".into(), revision: 0, saved: String::new(), body: LibraryBody::ParameterTable { table: (**t).clone() } });
    zd_io::write_library(&lib_path, &lib).unwrap();

    // Previewed first (the app's Add from library, 0112): strip and seam found by name, ply mapped to nothing, its two
    // rows listed as left out; nothing changed.
    let revision = s.project().object(a).unwrap().revision;
    let unmapped: BTreeMap<String, Option<String>> = [("ply".to_string(), None)].into();
    let preview = library_add_preview(s.project(), a, &lib, "Site mining factors", None, &unmapped).unwrap();
    assert_eq!((preview.revision, preview.kind.as_str(), preview.rows_in), (1, "parameter table", 10));
    assert_eq!(preview.rows_left, vec!["ply=L2a".to_string(), "ply=L2b".to_string()]);
    assert_eq!(preview.keys.iter().map(|k| (k.key.as_str(), k.to.as_deref())).collect::<Vec<_>>(), vec![("strip", Some("strip")), ("seam", Some("seam")), ("ply", None)]);
    assert!(preview.choices.iter().any(|c| c == "strip") && preview.choices.iter().any(|c| c == "seam"));
    assert_eq!(s.project().object(a).unwrap().revision, revision, "a preview changes nothing");

    let record = s.run("library.add", json!({ "table": a, "library": lib_path.to_string_lossy(), "item": "Site mining factors", "map": { "ply": null } })).unwrap();
    let words = said(&record);
    assert!(words.contains("Site mining factors rev 1 added 10 rows as its own parameter table"), "{words}");
    assert!(words.contains("2 rows keyed by something this table hasn't, left out (ply=L2a; ply=L2b)"), "{words}");
    let setup = table(&s, a).setup.unwrap();
    let added = *setup.tables.as_ref().unwrap().last().unwrap();
    let o = s.project().object(added).unwrap();
    assert_eq!(owner_of(&o.attributes), Some(a));
    assert_eq!(o.attributes.get(LIBRARY_ITEM), Some(&AttrValue::Text("Site mining factors".into())));
    let Body::ParameterTable(copy) = &o.body else { panic!() };
    assert_eq!((copy.rows.len(), copy.filters.clone()), (10, vec!["strip".to_string(), "seam".to_string()]));
    // The table's recipe as its Parameters lists it: every object its own, the added one noting the item and revision.
    let recipe = table_recipe(s.project(), a).unwrap();
    assert!(recipe.iter().all(|o| o.owned), "{recipe:?}");
    let noted = recipe.iter().find(|o| o.id == added).unwrap();
    assert_eq!((noted.kind.as_str(), noted.library_item.as_deref(), noted.library_revision), ("parameter table", Some("Site mining factors"), Some(1)));
    assert!(recipe.iter().any(|o| o.kind == "dataflow"));
    assert!(s.run("library.add", json!({ "table": a, "library": lib_path.to_string_lossy(), "item": "Nothing" })).unwrap_err().to_string().contains("the library has no Nothing"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn update_from_library_takes_the_library_rows_and_keeps_the_table_s_own() {
    let mut s = Session::with_builtins();
    let (a, _, _) = two_tables(&mut s);
    let dir = temp("update");
    let lib_path = dir.join("site.zdlib").to_string_lossy().to_string();
    let rev1 = "when seam,roof loss (m)\nU,0.10\nL,0.05\nOB,0\n";
    let saved = created(&s.run("parameters.save", json!({ "name": "factors", "csv": rev1 })).unwrap())[0];
    let Body::ParameterTable(t1) = s.project().object(saved).unwrap().body.clone() else { panic!() };
    let mut lib = Library::default();
    let item = |t: &ParameterTable| LibraryItem { name: "Mining factors".into(), note: String::new(), revision: 0, saved: String::new(), body: LibraryBody::ParameterTable { table: t.clone() } };
    lib.add(item(&t1));
    zd_io::write_library(&lib_path, &lib).unwrap();
    s.run("library.add", json!({ "table": a, "library": lib_path, "item": "Mining factors" })).unwrap();
    let copy = *table(&s, a).setup.unwrap().tables.unwrap().last().unwrap();

    // The library's rev 2 changes U; the table changes L.
    s.run("parameters.save", json!({ "table": saved, "name": "factors", "csv": "when seam,roof loss (m)\nU,0.12\nL,0.05\nOB,0\n" })).unwrap();
    let Body::ParameterTable(t2) = s.project().object(saved).unwrap().body.clone() else { panic!() };
    lib.add(item(&t2));
    zd_io::write_library(&lib_path, &lib).unwrap();
    let name = s.project().object(copy).unwrap().name.clone();
    s.run("parameters.save", json!({ "table": copy, "name": name, "csv": "when seam,roof loss (m)\nU,0.10\nL,0.07\nOB,0\n" })).unwrap();

    let (changes, _) = library_changes(s.project(), copy, &zd_io::read_library(&lib_path).unwrap()).unwrap();
    assert_eq!((changes.from, changes.to), (1, 2));
    assert_eq!(changes.library, vec!["seam=U changed"]);
    assert_eq!(changes.local, vec!["seam=L"]);
    let record = s.run("library.update", json!({ "object": copy, "library": lib_path })).unwrap();
    assert!(said(&record).contains("rev 1 to 2, 1 row from the library, 1 of its own kept"), "{}", said(&record));
    let o = s.project().object(copy).unwrap();
    assert_eq!(o.attributes.get(LIBRARY_REVISION), Some(&AttrValue::Number(2.0)));
    let Body::ParameterTable(now) = &o.body else { panic!() };
    let value = |seam: &str| serde_json::to_value(&now.rows.iter().find(|r| r.when.get("seam").map(String::as_str) == Some(seam)).unwrap().values.values().next().unwrap()).unwrap();
    assert_eq!((value("U"), value("L")), (json!(0.12), json!(0.07)), "the library's U and the table's own L");
    s.undo();
    let Body::ParameterTable(back) = &s.project().object(copy).unwrap().body else { panic!() };
    assert_eq!(back.rows.len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copied_table_has_the_same_numbers_and_compare_lists_the_recipe_first() {
    let mut s = Session::with_builtins();
    let (a, _, _) = two_tables(&mut s);
    s.run("table.own_recipe", json!({ "table": a })).unwrap();
    let copy = created(&s.run("table.copy", json!({ "table": a, "name": "Base copy" })).unwrap()).into_iter().find(|&id| matches!(s.project().object(id).unwrap().body, Body::Table(_))).unwrap();
    assert_eq!(numbers(&table(&s, copy)), numbers(&table(&s, a)));
    let (sa, sc) = (table(&s, a).setup.unwrap(), table(&s, copy).setup.unwrap());
    assert!(sa.dataflow != sc.dataflow);
    assert_eq!(owner_of(&s.project().object(sc.dataflow).unwrap().attributes), Some(copy));
    assert_eq!(s.project().object(copy).unwrap().attributes.get(zd_core::recipe::COPIED_FROM), Some(&AttrValue::Text(a.to_string())));
    let same = table_compare(s.project(), a, copy).unwrap();
    assert!(same.recipe.is_empty() && same.totals.is_empty(), "{same:?}");

    // The copy's waste RD to 2.5 and run: the recipe difference first, then the waste tonnes.
    let Body::Dataflow(d) = &s.project().object(sc.dataflow).unwrap().body else { panic!() };
    let assumptions = d.parameters[0];
    let name = s.project().object(assumptions).unwrap().name.clone();
    s.run("parameters.save", json!({ "table": assumptions, "name": name, "csv": "when material,rd (t/m3)\nwaste,2.5\n" })).unwrap();
    run_again(&mut s, copy);
    let diff = table_compare(s.project(), a, copy).unwrap();
    assert_eq!(diff.recipe, vec!["assumptions: material=waste, rd 2.3 → 2.5"]);
    assert!(diff.totals.iter().any(|t| t.field == WASTE_TONNES && (t.a.unwrap() - 460_000.0).abs() < 1e-6 && (t.b.unwrap() - 500_000.0).abs() < 1e-6), "{:?}", diff.totals);
}

#[test]
fn a_recipe_saved_to_the_library_and_added_to_another_table_runs_the_same() {
    let mut s = Session::with_builtins();
    let (a, b, _) = two_tables(&mut s);
    s.run("table.own_recipe", json!({ "table": a })).unwrap();
    let dir = temp("save");
    let lib_path = dir.join("site.zdlib").to_string_lossy().to_string();
    assert_eq!(library_save(s.project(), &lib_path, a, None, "Coal reserves", "the site's").unwrap(), 1);
    assert_eq!(library_save(s.project(), &lib_path, a, None, "Coal reserves", "again").unwrap(), 2, "the next revision");
    let lib = zd_io::read_library(&lib_path).unwrap();
    let LibraryBody::Recipe { flow, levels, .. } = &lib.item("Coal reserves", None).unwrap().body else { panic!("a recipe") };
    assert_eq!(flow.tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["assumptions"], "named without the table");
    assert!(levels.contains(&"strip".to_string()));
    let before = numbers(&table(&s, b));
    let record = s.run("library.add", json!({ "table": b, "library": lib_path, "item": "Coal reserves" })).unwrap();
    assert!(said(&record).contains("Coal reserves rev 2 added as its recipe"), "{}", said(&record));
    let flow_b = table(&s, b).setup.unwrap().dataflow;
    assert_eq!(owner_of(&s.project().object(flow_b).unwrap().attributes), Some(b));
    run_again(&mut s, b);
    assert_eq!(numbers(&table(&s, b)), before, "the recipe from the library runs the same");
    let _ = std::fs::remove_dir_all(&dir);
}
