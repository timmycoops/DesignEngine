//! A level's positions are the record (decision 0119, the Build Plan's "Positions plan", workstream 1): typed as a list,
//! a range or a pasted column, or taken from data; a Fixed level's list never added to, the rows off it said by level
//! and word with their rows, on an input read, rows typed in and the Ready for a schedule line; an Open level as before.
//!
//! The solids are strip 3's blocks B1 and B2, 100 m by 50 m, four horizons each (OB, U, U-L, L), as `table_levels.rs`
//! has them, so the known answer is eight rows, all on lists of Strip 3 and 4 and Block B1 to B3. Nothing here is a
//! volume: counts and words are exact.

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::table_ready::{ReadyLine, table_ready};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, ObjectId, OffList, Table, TableLevel, positions_from_text};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;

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

fn table(s: &Session, id: ObjectId) -> Table {
    match &s.project().object(id).unwrap().body {
        Body::Table(t) => (**t).clone(),
        other => panic!("not a table: {other:?}"),
    }
}

fn box_solid(s: &mut Session, name: &str, x: f64, z: (f64, f64), attributes: serde_json::Value) -> ObjectId {
    box_on(s, "blocks", name, x, z, attributes)
}

fn box_on(s: &mut Session, layer: &str, name: &str, x: f64, z: (f64, f64), attributes: serde_json::Value) -> ObjectId {
    let (x0, x1, y0, y1) = (x, x + 100.0, 0.0, 50.0);
    let vertices: Vec<[f64; 3]> = (0..8)
        .map(|i| [E + if i & 1 == 1 { x1 } else { x0 }, N + if i >> 1 & 1 == 1 { y1 } else { y0 }, if i >> 2 & 1 == 1 { z.1 } else { z.0 }])
        .collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": name, "layer": layer, "vertices": vertices, "triangles": triangles })).unwrap())[0];
    s.run("test.tag", json!({ "object": id, "attributes": attributes })).unwrap();
    id
}

/// Strip 3's eight solids on the design layer `blocks`: `strip` a number, `block` and `horizon` words.
fn blocks(s: &mut Session) {
    for (b, x) in [("B1", 0.0), ("B2", 100.0)] {
        for (h, z) in [("OB", (20.0, 30.0)), ("U", (16.0, 20.0)), ("U-L", (15.0, 16.0)), ("L", (12.0, 15.0))] {
            box_solid(s, &format!("3_{b}_{h}"), x, z, json!({ "strip": 3.0, "block": b, "horizon": h }));
        }
    }
}

fn positions(t: &Table, level: &str) -> Vec<String> {
    t.levels.iter().find(|l| l.name == level).unwrap_or_else(|| panic!("no level {level}")).positions.clone()
}

#[test]
fn positions_are_typed_as_a_list_a_range_or_a_column_pasted_from_excel() {
    let p = |text: &str| positions_from_text(text).unwrap();
    assert_eq!(p("1-5"), ["1", "2", "3", "4", "5"]);
    // A range keeps the first's zero padding, with or without the prefix after the hyphen, and runs down as typed.
    let b: Vec<String> = (1..=12).map(|n| format!("B{n:02}")).collect();
    assert_eq!(p("B01-B12"), b);
    assert_eq!(p("B01 - 12"), b);
    assert_eq!(p("S5-S3"), ["S5", "S4", "S3"]);
    assert_eq!(p("B9-B11"), ["B9", "B10", "B11"], "no padding asked for, none given");
    // Words set off by commas or semicolons, and a column pasted from Excel, blanks skipped.
    assert_eq!(p(" U, M ;L ,, "), ["U", "M", "L"]);
    assert_eq!(p("B1\r\nB2\r\nB3\r\n\r\n"), ["B1", "B2", "B3"]);
    assert_eq!(p("Pit A\tPit B"), ["Pit A", "Pit B"]);
    // A hyphen between words that aren't one prefix and a number is part of the word: a parting, two prefixes.
    assert_eq!(p("U, U-L, L"), ["U", "U-L", "L"]);
    assert_eq!(p("A1-B3"), ["A1-B3"]);
    assert_eq!(p("RL-10"), ["RL-10"]);
    // Refused, naming the word or the range: a word twice, a range past 10,000.
    assert_eq!(positions_from_text("1-3, 2").unwrap_err(), "2 is listed twice");
    assert!(positions_from_text("1-20000").unwrap_err().contains("1-20000 is 20000 positions"));
    assert_eq!(p("1-10000").len(), 10_000);
    assert!(p(" ,\n").is_empty());
}

#[test]
fn a_fixed_list_is_the_record_and_rows_off_it_are_said_never_added() {
    let mut s = session();
    blocks(&mut s);
    let id = created(&s.run("table.new", json!({ "name": "Strip 3" })).unwrap())[0];
    // Typed before any data: Strip 3 and 4, Block B1 to B3 (a range), both Fixed; Seam Open.
    let block = positions_from_text("B1-B3").unwrap();
    let record = s
        .run("table.levels", json!({ "table": id, "levels": [
            { "name": "Strip", "positions": ["3", "4"], "fixed": true },
            { "name": "Block", "positions": block, "fixed": true },
            { "name": "Seam" },
        ] }))
        .unwrap();
    assert!(record.messages[0].contains("fixed: Strip (2), Block (3)"), "{:?}", record.messages);
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "solids", "layers": ["blocks"] } })).unwrap();
    let record = s.run("table.input_levels", json!({ "table": id, "at": 0, "levels": { "Seam": "horizon" } })).unwrap();
    assert!(!record.messages[0].contains("off a fixed"), "every row on its lists: {:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.rows(), 8);
    assert!(t.off_lists().is_empty());
    // Strip 4 and B3 have no rows yet: kept, empty nodes a schedule can name before the design reaches them.
    assert_eq!(positions(&t, "Strip"), ["3", "4"]);
    assert_eq!(positions(&t, "Block"), ["B1", "B2", "B3"]);
    // The Levels dialog says each position's rows: B3 and Strip 4 no rows yet.
    let view = zd_commands::reserves_view::table_model(s.project(), &t);
    assert_eq!(view.rows_at[..2], [vec![8, 0], vec![4, 4, 0]]);
    let ready = table_ready(&t, 0);
    let line = ready.lines.iter().find(|l| l.line == ReadyLine::Positions).unwrap();
    assert!(line.ok, "{}", line.said);
    assert_eq!(line.said, "every row on the fixed lists of Strip, Block");
    assert_eq!(ready.lines.len(), 5);

    // Two more solids taken in again, a slip, B1O for B10, and one with no block: their rows kept, said, never added to
    // Block's list.
    let typo = box_on(&mut s, "more", "3_B1O_OB", 200.0, (20.0, 30.0), json!({ "strip": 3.0, "block": "B1O", "horizon": "OB" }));
    let none = box_on(&mut s, "more", "3_none_OB", 300.0, (20.0, 30.0), json!({ "strip": 3.0, "horizon": "OB" }));
    s.run("table.take_in_again", json!({ "table": id, "add": [typo, none] })).unwrap();
    let record = s.run("table.read_solids", json!({ "table": id })).unwrap();
    assert!(record.messages[0].contains("off a fixed level's list (0119), kept as they are: Block: B1O isn't on its list, 1 row; Block: 1 row has none"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.rows(), 10, "no row dropped");
    let off = t.off_lists();
    let typo = t.level_words()[1].iter().position(|w| w == "B1O").unwrap();
    let blank = t.level_words()[1].iter().position(String::is_empty).unwrap();
    assert_eq!(off, [OffList { level: "Block".into(), word: "B1O".into(), rows: vec![typo] }, OffList { level: "Block".into(), word: String::new(), rows: vec![blank] }]);
    // The model the app shows keeps the list as typed: nothing new on Block, the Open Seam takes its words as before.
    let view = zd_commands::reserves_view::table_model(s.project(), &t);
    assert_eq!(view.levels[1].positions, ["B1", "B2", "B3"]);
    assert!(view.levels[1].fixed);
    assert_eq!(view.off_lists, off);
    assert!(!view.new_positions.iter().any(|(l, _)| l == "Block"), "{:?}", view.new_positions);
    assert_eq!(view.levels[2].positions, ["OB", "U", "U-L", "L"]);
    // Ready for a schedule fails on it, the Grid opened on the slip's rows.
    let ready = table_ready(&t, 0);
    let line = ready.lines.iter().find(|l| l.line == ReadyLine::Positions).unwrap();
    assert!(!line.ok);
    assert_eq!(line.said, "Block: B1O isn't on its list, 1 row; Block: 1 row has none");
    assert_eq!(line.when, [("Block".to_string(), "B1O".to_string())].into_iter().collect());
    let mut rows = vec![typo, blank];
    rows.sort_unstable();
    assert_eq!(line.rows, rows);
    assert!(ready.missing.contains(&"positions".to_string()), "{:?}", ready.missing);

    // Fixed at the source, the table's own solid made B3 and read again: only the row with none is left off.
    let more = s.project().layer_named("more").unwrap().id;
    let solid = s.project().objects().find(|o| o.name == "3_B1O_OB" && o.layer != more).unwrap().id;
    s.run("test.tag", json!({ "object": solid, "attributes": { "block": "B3" } })).unwrap();
    s.run("table.read_solids", json!({ "table": id })).unwrap();
    let t = table(&s, id);
    assert_eq!(t.off_lists_said().as_deref(), Some("Block: 1 row has none"));

    // A table.schema change keeps a level Fixed through a rename, and can make it Open.
    s.run("table.schema", json!({ "table": id, "levels": [{ "name": "Strip" }, { "name": "Panel", "was": "Block" }, { "name": "Seam" }] })).unwrap();
    let t = table(&s, id);
    assert!(t.levels[1].fixed && t.levels[1].name == "Panel");
    assert_eq!(positions(&t, "Panel"), ["B1", "B2", "B3"]);
    s.run("table.schema", json!({ "table": id, "levels": [{ "name": "Strip" }, { "name": "Panel", "fixed": false }, { "name": "Seam" }] })).unwrap();
    let t = table(&s, id);
    assert!(!t.levels[1].fixed);
    assert!(t.off_lists().iter().all(|o| o.level == "Strip"), "an Open level is never off its list");
    let view = zd_commands::reserves_view::table_model(s.project(), &t);
    assert_eq!(view.levels[1].positions, ["B1", "B2", "B3"], "an Open level takes no blank word as a position");
}

#[test]
fn rows_typed_in_are_checked_against_the_fixed_lists_too() {
    let mut s = session();
    let id = created(&s.run("table.new", json!({})).unwrap())[0];
    s.run("table.levels", json!({ "table": id, "levels": [{ "name": "Seam", "positions": ["U", "M", "L"], "fixed": true }] })).unwrap();
    let record = s.run("table.add_rows", json!({ "table": id, "rows": [{ "seam": "U", "coal": 10.0 }, { "seam": "LL", "coal": 5.0 }, { "seam": "LL", "coal": 6.0 }] })).unwrap();
    assert!(record.messages[0].contains("off a fixed level's list (0119), kept as they are: Seam: LL isn't on its list, 2 rows"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.rows(), 3);
    assert_eq!(positions(&t, "Seam"), ["U", "M", "L"]);
}

#[test]
fn a_table_saved_before_0119_opens_with_every_level_open() {
    let old: TableLevel = serde_json::from_value(json!({ "name": "Strip", "positions": ["1", "2"] })).unwrap();
    assert!(!old.fixed);
    assert_eq!(serde_json::to_value(&old).unwrap(), json!({ "name": "Strip", "positions": ["1", "2"] }), "an Open level is saved as before");
    assert_eq!(serde_json::to_value(TableLevel::fixed("Seam", &["U"])).unwrap(), json!({ "name": "Seam", "positions": ["U"], "fixed": true }));
}
