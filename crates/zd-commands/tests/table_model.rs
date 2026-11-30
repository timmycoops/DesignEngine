//! A table's nodes and fields through the commands (decision 0111, workstream 1): levels and their positions, a
//! field's rule, basis and unit, a fraction set, the nodes next to each, all kept through a save and reopen.

use serde_json::json;
use zd_commands::{RunRecord, Session};
use zd_core::{Basis, Body, ChangeKind, ColumnKind, FieldRule, ObjectId, SameTotal, Table, WeightBy};

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    (**t).clone()
}

/// Two strips (S3, S4: a level is a words column) of three blocks, each block's coal in three horizons, read from a CSV: 18 nodes, 1,000 m³ a node at
/// RD 1.40, the ash rising 1 % a node.
fn blocks_csv() -> String {
    let mut csv = String::from("strip,block,seam,volume (m3),tonnes (t),ash (%)\n");
    let mut ash = 10.0;
    for s in ["S3", "S4"] {
        for b in ["B1", "B2", "B3"] {
            for h in ["OB", "U", "L"] {
                csv.push_str(&format!("{s},{b},{h},1000,1400,{ash}\n"));
                ash += 1.0;
            }
        }
    }
    csv
}

#[test]
fn levels_fields_and_a_fraction_set_set_by_command_and_kept_through_a_save() {
    let mut s = Session::with_builtins();
    let id = created(&s.run("table.import", json!({ "name": "Blocks", "csv": blocks_csv() })).unwrap())[0];
    let t = table(&s, id);
    // An import is the table's input: its columns Source, its levels kept from its words in order.
    assert!(t.columns.iter().all(|c| c.kind == ColumnKind::Source));
    assert_eq!(t.level_names(), vec!["strip", "block", "seam"]);
    assert_eq!(t.positions("seam").unwrap(), ["OB", "U", "L"]);
    assert_eq!(t.node_names()[4], "S3_B2_U");

    // Blocks in a site's own order, west to east as B3, B2, B1.
    let levels = json!([{ "name": "strip" }, { "name": "block", "positions": ["B3", "B2", "B1"] }, { "name": "seam" }]);
    let said = s.run("table.levels", json!({ "table": id, "levels": levels })).unwrap();
    assert!(said.notes.iter().any(|n| n.text.contains("Blocks's levels: strip › block › seam")), "{:?}", said.notes);
    let t = table(&s, id);
    assert_eq!(t.positions("block").unwrap(), ["B3", "B2", "B1"]);
    let tree = zd_commands::reserves_view::tree(&t);
    assert_eq!(tree.children[0].children.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["B3", "B2", "B1"], "the tree follows the positions");

    // Ash weighted by the tonnes on an air-dried basis: 18 nodes of 1,400 t, ash 10 to 27 %, average 18.5 %.
    let ash = json!({ "name": "ash", "rule": { "by": "weighted_by", "field": "tonnes" }, "basis": "air_dried" });
    let tonnes = json!({ "name": "tonnes", "basis": "air_dried" });
    s.run("table.fields", json!({ "table": id, "fields": [ash, tonnes] })).unwrap();
    let t = table(&s, id);
    assert_eq!(t.column("ash").unwrap().rule, Some(FieldRule::WeightedBy(WeightBy::field("tonnes"))));
    assert_eq!(t.column("ash").unwrap().basis, Some(Basis::AirDried));
    let all: Vec<usize> = (0..t.rows()).collect();
    assert!((zd_commands::reserves_view::add_up_column(&t, "ash", &all).unwrap() - 18.5).abs() < 1e-12);
    // Refused, named, and nothing written: a weight that doesn't add up, a field the table hasn't.
    let refused = s.run("table.fields", json!({ "table": id, "fields": [{ "name": "volume", "rule": { "by": "weighted_by", "field": "ash" } }] })).unwrap_err();
    assert!(refused.to_string().contains("volume can't be weighted by ash: a weight has to add up"), "{refused}");
    assert!(s.run("table.fields", json!({ "table": id, "fields": [{ "name": "cv" }] })).unwrap_err().to_string().contains("Blocks has no field cv"));
    s.run("table.fields", json!({ "table": id, "fields": [{ "name": "volume", "rule": { "by": "same", "total": "largest" } }] })).unwrap();
    assert_eq!(table(&s, id).column("volume").unwrap().rule, Some(FieldRule::Same(SameTotal::Largest)));
    s.undo();
    assert_eq!(table(&s, id).column("volume").unwrap().rule, Some(FieldRule::AddsUp), "undone as one");

    // A fraction set, empty until filled.
    let set = json!({ "name": "Wash", "cuts": [1.4, 1.6], "qualities": ["ash", "cv"] });
    let said = s.run("table.fraction_set", json!({ "table": id, "set": set, "basis": "air_dried" })).unwrap();
    assert!(said.notes.iter().any(|n| n.text.contains("fraction set Wash added, 3 fractions from F1.40 to S1.60")), "{:?}", said.notes);
    let t = table(&s, id);
    assert_eq!(t.fraction_sets.len(), 1);
    assert_eq!(t.column("Wash\\1.40-1.60\\cv").unwrap().rule, Some(FieldRule::WeightedBy(WeightBy::field("tonnes"))));

    // The nodes next to 3_B2_U, with B3 before B2 along the strip now.
    let next = zd_commands::reserves_view::neighbours(s.project(), &t);
    let mid = next.iter().find(|n| n.node == "S3_B2_U").unwrap();
    assert_eq!((mid.above.as_deref(), mid.below.as_deref(), mid.next.as_deref(), mid.before.as_deref()), (Some("S3_B2_OB"), Some("S3_B2_L"), Some("S3_B1_U"), Some("S3_B3_U")));

    // Saved and opened again: levels, rules, bases, kinds and the fraction set as they were, nothing to convert.
    let dir = std::env::temp_dir().join(format!("zd-table-model-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("table model.zdp");
    s.save(&path).unwrap();
    let opened = Session::open(&path).unwrap();
    assert!(opened.open_notes().is_empty(), "{:?}", opened.open_notes());
    assert_eq!(table(&opened, id), table(&s, id));
    drop(opened);
    let _ = std::fs::remove_dir_all(&dir);
}
