//! Levels are the structure, fields sit inside it (decision 0118, the Build Plan's "Levels and fields plan", workstream
//! 1a): a table's levels named before any data, each owning its words column; inputs filling them by name, case
//! ignored, or by a column picked; the field lists leaving levels out.
//!
//! The solids are strip 3's blocks B1 and B2, 100 m by 50 m, four horizons each (OB, U, U-L, L), as `table_inputs.rs`
//! has them: eight solids tagged `strip` (the number 3), `block` and `horizon`, so the known answer is eight nodes named
//! 3_B1_OB to 3_B2_L, each once. Nothing here is a volume: counts and words are exact.

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, ColumnValues, ObjectId, Table};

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

fn words(t: &Table, name: &str) -> Vec<Option<String>> {
    match &t.column(name).unwrap_or_else(|| panic!("no column {name}")).values {
        ColumnValues::Text(v) => v.clone(),
        ColumnValues::Number(_) => panic!("{name} is numbers"),
    }
}

/// The words of a column, empty ones as "".
fn plain(t: &Table, name: &str) -> Vec<String> {
    words(t, name).into_iter().map(Option::unwrap_or_default).collect()
}

fn box_solid(s: &mut Session, name: &str, x: f64, z: (f64, f64), attributes: serde_json::Value) {
    let (x0, x1, y0, y1) = (x, x + 100.0, 0.0, 50.0);
    let vertices: Vec<[f64; 3]> = (0..8)
        .map(|i| [E + if i & 1 == 1 { x1 } else { x0 }, N + if i >> 1 & 1 == 1 { y1 } else { y0 }, if i >> 2 & 1 == 1 { z.1 } else { z.0 }])
        .collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": name, "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
    s.run("test.tag", json!({ "object": id, "attributes": attributes })).unwrap();
}

/// Strip 3's eight solids on the design layer `blocks`: `strip` a number, `block` and `horizon` words.
fn blocks(s: &mut Session) {
    for (b, x) in [("B1", 0.0), ("B2", 100.0)] {
        for (h, z) in [("OB", (20.0, 30.0)), ("U", (16.0, 20.0)), ("U-L", (15.0, 16.0)), ("L", (12.0, 15.0))] {
            box_solid(s, &format!("3_{b}_{h}"), x, z, json!({ "strip": 3.0, "block": b, "horizon": h }));
        }
    }
}

/// A mapping that reads every column of the CSV as a field of its own name (decision 0124), as a CSV was read before
/// 0124: the levels are then set by hand.
fn as_fields(csv: &str) -> serde_json::Value {
    let columns: Vec<serde_json::Value> = csv
        .lines()
        .next()
        .unwrap()
        .split(',')
        .map(|h| match h.split_once(" (") {
            Some((name, unit)) => json!({ "column": name, "as": "field", "name": name, "unit": unit.trim_end_matches(')') }),
            None => json!({ "column": h, "as": "field", "name": h }),
        })
        .collect();
    json!({ "columns": columns })
}

fn levels(names: &[&str]) -> serde_json::Value {
    json!(names.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>())
}

fn field_names(s: &Session, id: ObjectId) -> Vec<String> {
    let t = table(s, id);
    zd_commands::reserves_view::table_model(s.project(), &t).fields.into_iter().map(|f| f.name).collect()
}

#[test]
fn levels_are_named_before_any_data_and_an_input_fills_them_by_name() {
    let mut s = session();
    blocks(&mut s);
    let id = created(&s.run("table.new", json!({ "name": "Strip 3" })).unwrap())[0];
    // A new table takes levels from nothing: each its words column, empty, and none of them a field.
    let record = s.run("table.levels", json!({ "table": id, "levels": levels(&["Strip", "Block", "Seam"]) })).unwrap();
    assert!(record.messages[0].contains("Strip › Block › Seam") && record.messages[0].contains("Strip, Block, Seam new, empty in 0 rows"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.level_names(), ["Strip", "Block", "Seam"]);
    assert_eq!((t.rows(), t.columns.len()), (0, 3));
    assert!(field_names(&s, id).is_empty(), "a level is never a field");

    // The solids fill Strip and Block by name, case ignored (the number 3 as the word 3); nothing fills Seam.
    let record = s.run("table.add_input", json!({ "table": id, "input": { "kind": "solids", "layers": ["blocks"] } })).unwrap();
    assert!(record.messages[0].contains("levels Strip ← strip, Block ← block, Seam isn't in it (8 rows without one)"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.rows(), 8);
    assert_eq!(plain(&t, "Strip"), vec!["3"; 8]);
    assert_eq!(plain(&t, "Block"), [vec!["B1"; 4], vec!["B2"; 4]].concat());
    assert_eq!(plain(&t, "Seam"), vec![""; 8]);
    assert!(t.column("strip").is_none() && t.column("block").is_none(), "an attribute of a level's name is that level, not a field beside it");
    let fields = field_names(&s, id);
    assert!(fields.contains(&"horizon".to_string()) && !fields.iter().any(|f| ["Strip", "Block", "Seam"].contains(&f.as_str())), "{fields:?}");
    let build = zd_commands::builtin::table_build_view(s.project(), s.log(), id).unwrap();
    let fills: Vec<(String, usize, usize)> = build.inputs[0].levels.iter().map(|f| (f.level.clone(), f.filled, f.without)).collect();
    assert_eq!(fills, [("Strip".into(), 8, 0), ("Block".into(), 8, 0), ("Seam".into(), 0, 8)]);
    assert!(build.inputs[0].picks);

    // Seam picked from horizon: filled now, and the pick kept, so reading the solids again fills it the same way.
    let record = s.run("table.input_levels", json!({ "table": id, "at": 0, "levels": { "Seam": "horizon" } })).unwrap();
    assert!(record.messages[0].contains("Seam ← horizon: 8 of 8 rows filled"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(plain(&t, "Seam"), ["OB", "U", "U-L", "L", "OB", "U", "U-L", "L"]);
    let mut names = t.node_names();
    names.sort();
    assert_eq!(names, ["3_B1_L", "3_B1_OB", "3_B1_U", "3_B1_U-L", "3_B2_L", "3_B2_OB", "3_B2_U", "3_B2_U-L"], "eight nodes, each named once");
    s.run("table.read_solids", json!({ "table": id })).unwrap();
    let t = table(&s, id);
    assert_eq!(plain(&t, "Seam"), ["OB", "U", "U-L", "L", "OB", "U", "U-L", "L"], "the pick fills it on every read");
    assert_eq!(plain(&t, "horizon"), plain(&t, "Seam"), "the field picked stays filled too");
    let build = zd_commands::builtin::table_build_view(s.project(), s.log(), id).unwrap();
    assert_eq!(build.inputs[0].levels[2].from.as_deref(), Some("horizon"));

    // Refused: a pick for a level the table hasn't got, from a field it hasn't got, or from another level.
    let e = s.run("table.input_levels", json!({ "table": id, "at": 0, "levels": { "Bench": "horizon" } })).unwrap_err().to_string();
    assert!(e.contains("no level Bench"), "{e}");
    let e = s.run("table.input_levels", json!({ "table": id, "at": 0, "levels": { "Seam": "seam_name" } })).unwrap_err().to_string();
    assert!(e.contains("no field seam_name"), "{e}");
    let e = s.run("table.input_levels", json!({ "table": id, "at": 0, "levels": { "Seam": "Block" } })).unwrap_err().to_string();
    assert!(e.contains("Block is a level too"), "{e}");
}

#[test]
fn a_level_takes_a_words_field_of_its_name_and_one_of_numbers_is_refused() {
    let mut s = session();
    let id = created(&s.run("table.new", json!({})).unwrap())[0];
    let csv = "strip,block,coal (t)\n1,B1,10\n1,B2,20\n2,B3,30\n";
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": csv, "name": "export", "mapping": as_fields(csv) } })).unwrap();
    // `block` is words: the level Block takes it, keeping its name; `strip` came as numbers, so it can't be a level yet.
    let e = s.run("table.levels", json!({ "table": id, "levels": levels(&["Strip", "Block"]) })).unwrap_err().to_string();
    assert!(e.contains("the level Strip is the field strip, which holds numbers"), "{e}");
    assert!(table(&s, id).levels.is_empty(), "refused whole: nothing set");
    let record = s.run("table.levels", json!({ "table": id, "levels": levels(&["Block"]) })).unwrap();
    assert!(!record.messages[0].contains("new"), "no column made: {:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.level_names(), ["block"]);
    assert_eq!(t.columns.len(), 4, "input, strip, block, coal: nothing added");
    assert_eq!(field_names(&s, id), ["input", "strip", "coal"]);
    // No levels at all, or one named twice: refused, said.
    s.run("table.levels", json!({ "table": id, "levels": [] })).unwrap_err();
    let e = s.run("table.levels", json!({ "table": id, "levels": levels(&["block", "Block"]) })).unwrap_err().to_string();
    assert!(e.contains("named twice"), "{e}");
}

#[test]
fn a_level_taken_out_keeps_its_words_as_a_field_and_rows_typed_in_fill_levels_by_name() {
    let mut s = session();
    let id = created(&s.run("table.new", json!({})).unwrap())[0];
    s.run("table.levels", json!({ "table": id, "levels": levels(&["Strip", "Block", "Seam"]) })).unwrap();
    let record = s.run("table.add_rows", json!({ "table": id, "rows": [
        { "STRIP": 4, "block": "B1", "Seam": "U", "coal": 1200.0 },
        { "STRIP": 4, "block": "B1", "Seam": "L", "coal": 800.0 },
    ] })).unwrap();
    assert!(record.messages[0].contains("levels Strip ← STRIP, Block ← block, Seam"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(plain(&t, "Strip"), ["4", "4"]);
    assert_eq!(plain(&t, "Block"), ["B1", "B1"]);
    assert_eq!(t.node_names(), ["U", "L"], "the strip and block every node shares are left out of its name");
    assert!(t.column("STRIP").is_none());
    // Seam taken out: its words stay, now a words field of the table.
    s.run("table.levels", json!({ "table": id, "levels": levels(&["Strip", "Block"]) })).unwrap_err();
    s.run("table.levels", json!({ "table": id, "levels": levels(&["Strip", "Seam"]) })).unwrap();
    s.run("table.levels", json!({ "table": id, "levels": levels(&["Seam"]) })).unwrap();
    let t = table(&s, id);
    assert_eq!(t.level_names(), ["Seam"]);
    assert_eq!(plain(&t, "Strip"), ["4", "4"], "kept");
    assert_eq!(field_names(&s, id), ["input", "Strip", "Block", "coal"], "the levels taken out are fields again");
}

/// Five blocks from an export: strip a number, block and seam words, ash weighted by coal, a note on one row.
fn export(s: &mut Session) -> ObjectId {
    let id = created(&s.run("table.new", json!({ "name": "Export" })).unwrap())[0];
    let csv = "strip,block,seam,ash,coal,note\n1,B1,U,10,100,wet\n1,B2,U,14,300,\n2,B3,L,12,200,\n";
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": csv, "name": "export", "mapping": as_fields(csv) } })).unwrap();
    s.run("table.fields", json!({ "table": id, "fields": [{ "name": "coal", "rule": { "by": "sum" } }, { "name": "ash", "rule": { "by": "weighted_by", "field": "coal" } }] })).unwrap();
    id
}

fn columns(t: &Table) -> Vec<String> {
    t.columns.iter().map(|c| c.name.clone()).collect()
}

#[test]
fn one_schema_change_renames_makes_levels_orders_and_takes_out_with_the_rules_following() {
    let mut s = session();
    let id = export(&mut s);
    let before = table(&s, id);
    // One Apply from the sheet: strip and block moved up to be the levels Strip and Block (strip made words), coal
    // renamed with a unit and basis, ash renamed with the weight following, a new field cv, the note taken out.
    let record = s
        .run("table.schema", json!({ "table": id,
            "levels": [{ "name": "Strip", "was": "strip" }, { "name": "Block", "was": "block" }],
            "fields": [
                { "name": "Coal (t)", "was": "coal", "unit": "t", "basis": "in_situ" },
                { "name": "Ash", "was": "ash", "unit": "%" },
                { "name": "cv" },
            ],
            "take_out": ["note"] }))
        .unwrap();
    let said = &record.messages[0];
    for part in ["renamed strip → Strip, block → Block, coal → Coal (t), ash → Ash", "new cv", "2 fields set", "taken out note (1 value lost)", "Strip made words to be a level"] {
        assert!(said.contains(part), "{part:?} not in {said:?}");
    }
    let t = table(&s, id);
    assert_eq!(t.level_names(), ["Strip", "Block"]);
    assert_eq!(plain(&t, "Strip"), ["1", "1", "2"], "the strip numbers kept as words");
    assert_eq!(columns(&t), ["input", "Strip", "Block", "Coal (t)", "Ash", "cv", "seam"], "input, the levels, the fields as listed, the rest");
    assert_eq!(t.column("Ash").unwrap().rule, Some(zd_core::FieldRule::WeightedBy(zd_core::WeightBy::field("Coal (t)"))));
    assert_eq!((t.column("Coal (t)").unwrap().unit.as_str(), t.column("Coal (t)").unwrap().basis), ("t", Some(zd_core::Basis::InSitu)));
    // Ash weighted by coal, known: (10 × 100 + 14 × 300 + 12 × 200) / 600 = 12.666… %, to 1e-12.
    let all: Vec<usize> = (0..t.rows()).collect();
    assert!((zd_commands::reserves_view::add_up_column(&t, "Ash", &all).unwrap() - 7600.0 / 600.0).abs() < 1e-12);
    assert_eq!(field_names(&s, id), ["input", "Coal (t)", "Ash", "cv", "seam"], "the levels are never fields");
    // One run, one undo: the table as it was.
    s.undo().unwrap();
    assert_eq!(table(&s, id), before);
}

#[test]
fn a_schema_change_is_checked_whole_first_and_one_refusal_writes_nothing() {
    let mut s = session();
    let id = export(&mut s);
    let before = table(&s, id);
    let refused = |s: &mut Session, schema: serde_json::Value| {
        let mut p = schema;
        p["table"] = json!(id);
        let e = s.run("table.schema", p).unwrap_err().to_string();
        assert_eq!(table(s, id), before, "nothing written: {e}");
        e
    };
    // A name twice; two fields swapping names; a field taken out that a weight reads, even beside a good rename.
    assert!(refused(&mut s, json!({ "fields": [{ "name": "ash" }, { "name": "ash" }] })).contains("ash is named twice"));
    let e = refused(&mut s, json!({ "fields": [{ "name": "ash", "was": "coal" }, { "name": "coal", "was": "ash" }] }));
    assert!(e.contains("rename them in two goes"), "{e}");
    let e = refused(&mut s, json!({ "fields": [{ "name": "Seam", "was": "seam" }], "take_out": ["coal"] }));
    assert!(e.contains("ash"), "the weight that reads coal is named: {e}");
    // A field row naming a level; words made numbers where a word isn't one (seam U); input renamed.
    let e = refused(&mut s, json!({ "levels": [{ "name": "block" }], "fields": [{ "name": "block" }] }));
    assert!(e.contains("named twice") || e.contains("is a level"), "{e}");
    refused(&mut s, json!({ "fields": [{ "name": "seam", "words": false }] }));
    let e = refused(&mut s, json!({ "fields": [{ "name": "source", "was": "input" }] }));
    assert!(e.contains("keeps its name"), "{e}");
    // Words given a weight; a calculated field made by naming its kind.
    refused(&mut s, json!({ "fields": [{ "name": "seam", "rule": { "by": "weighted_by", "field": "coal" } }] }));
    refused(&mut s, json!({ "fields": [{ "name": "yield", "kind": "calculated" }] }));
    // Levels all taken away: their words are fields again, said.
    s.run("table.schema", json!({ "table": id, "levels": [{ "name": "block" }] })).unwrap();
    let record = s.run("table.schema", json!({ "table": id, "levels": [] })).unwrap();
    assert!(record.messages[0].contains("block no longer levels") || record.messages[0].contains("block no longer a level"), "{:?}", record.messages);
    assert!(table(&s, id).levels.is_empty());
}

#[test]
fn the_sheet_s_change_as_the_app_sends_it_is_taken_whole() {
    let mut s = session();
    let id = export(&mut s);
    s.run("table.schema", json!({ "table": id, "levels": [{ "name": "Strip", "was": "strip" }, { "name": "Block", "was": "block" }, { "name": "Seam", "was": "seam" }] })).unwrap();
    // As `schemaChange` in app/src/panels/schemaRows.ts makes it (its test "a rename, a new field, …"): Seam moved down
    // to be a field, coal renamed, ash set air dried, cv added with its rule, the note taken out; every field by name.
    let record = s
        .run("table.schema", json!({ "table": id,
            "levels": [{ "name": "Strip" }, { "name": "Block" }],
            "fields": [
                { "name": "input" },
                { "name": "Seam", "words": true },
                { "name": "Coal", "was": "coal", "no_basis": true },
                { "name": "ash", "basis": "air_dried" },
                { "name": "cv", "words": false, "unit": "MJ/kg", "kind": "entered", "rule": { "by": "sum" } },
            ],
            "take_out": ["note"] }))
        .unwrap();
    assert!(record.messages[0].contains("Seam no longer a level"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.level_names(), ["Strip", "Block"]);
    assert_eq!(plain(&t, "Seam"), ["U", "U", "L"], "its words kept as a field");
    assert_eq!(columns(&t), ["input", "Strip", "Block", "Seam", "Coal", "ash", "cv"]);
    assert_eq!(t.column("ash").unwrap().basis, Some(zd_core::Basis::AirDried));
    // Ash still weighted by coal under its new name: (10 × 100 + 14 × 300 + 12 × 200) / 600 = 12.666… %, to 1e-12.
    let all: Vec<usize> = (0..t.rows()).collect();
    assert!((zd_commands::reserves_view::add_up_column(&t, "ash", &all).unwrap() - 7600.0 / 600.0).abs() < 1e-12);
    assert!(t.column("note").is_none());
}

#[test]
fn the_schema_as_text_reads_back_as_no_change_and_an_edit_is_one_change() {
    let mut s = session();
    let id = export(&mut s);
    s.run("table.schema", json!({ "table": id, "levels": [{ "name": "Strip", "was": "strip" }, { "name": "Block", "was": "block" }], "fields": [{ "name": "ash", "unit": "%", "basis": "air_dried" }] })).unwrap();
    let t = table(&s, id);
    let text = zd_commands::builtin::schema_text(&t);
    assert_eq!(
        text,
        ["levels: Strip › Block", "input: words, the input", "ash: %, air dried, weighted by coal, the input", "seam: words, the input", "coal: adds, the input", "note: words, the input"].join("\n")
    );
    // Read back as it was written: a change that changes nothing.
    let same = zd_commands::builtin::schema_from_text(&t, id, &text).unwrap();
    let (next, said) = zd_commands::builtin::apply_schema(&t, &same).unwrap();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(next, t);

    // Edited as a planner or an AI would: Block renamed Panel, seam moved up to be a level, coal renamed with a unit and
    // basis, cv added typed in, the note's line gone. One change, one undo.
    let edited = "# levels first\nlevels: Strip › Panel (was Block) › seam\ninput: words, the input\nash: %, air dried, weighted by Coal (t), the input\n\nCoal (t): was coal, t, in situ, adds, the input\ncv: MJ/kg, typed in\n";
    let params = zd_commands::builtin::schema_from_text(&t, id, edited).unwrap();
    assert_eq!(params.take_out, ["note"]);
    let record = s.run("table.schema", serde_json::to_value(&params).unwrap()).unwrap();
    assert!(record.messages[0].contains("taken out note (1 value lost)"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(t.level_names(), ["Strip", "Panel", "seam"]);
    assert_eq!(columns(&t), ["input", "Strip", "Panel", "seam", "ash", "Coal (t)", "cv"]);
    assert_eq!(t.column("cv").unwrap().kind, zd_core::ColumnKind::Entered);
    // Ash weighted by coal under its new name, known: (10 × 100 + 14 × 300 + 12 × 200) / 600 = 12.666… %, to 1e-12.
    let all: Vec<usize> = (0..t.rows()).collect();
    assert!((zd_commands::reserves_view::add_up_column(&t, "ash", &all).unwrap() - 7600.0 / 600.0).abs() < 1e-12);
    s.undo().unwrap();
    assert_eq!(table(&s, id).level_names(), ["Strip", "Block"], "one undo");

    // A line that can't be read is refused by its number, and nothing is sent.
    let t = table(&s, id);
    for (text, said) in [
        ("levels: Strip › Block\nash weighted by coal", "line 2: ash weighted by coal has no colon"),
        ("levels: Strip\ncoal: t, kg", "line 2: coal: kg isn't a basis, a rule or what fills it, and its unit is t already"),
        ("seam: words, t", "line 1: seam holds words: words have no unit"),
        ("yield: %, a formula", "line 1: yield: a calculated field is made with its formula"),
        ("coal: adds, adds", "line 1: coal has a rule twice"),
    ] {
        let e = zd_commands::builtin::schema_from_text(&t, id, text).err().unwrap_or_default();
        assert!(e.starts_with(said), "{e:?} for {text:?}");
    }
}

/// A level's default word on a table no reserves dataflow fills (decision 0129, workstream 3): set and cleared on the
/// table, kept by a change that doesn't give it, written in the schema text after the level (`Block (else None yet)`)
/// and read back from it, a level without one in the text having none.
#[test]
fn a_level_s_default_word_is_set_on_the_table_kept_unless_given_and_written_in_the_schema_text() {
    let mut s = session();
    let id = export(&mut s);
    s.run("table.levels", json!({ "table": id, "levels": [{ "name": "block", "default": "None yet" }] })).unwrap();
    let defaults = |s: &Session| table(s, id).level_defaults();
    assert_eq!(defaults(&s), [("block".to_string(), "None yet".to_string())]);
    assert_eq!(zd_commands::reserves_view::table_model(s.project(), &table(&s, id)).defaults_from, None, "no reserves dataflow: set on the table");
    // A change that doesn't give it keeps it: positions set, a level added below, the schema's fields changed.
    s.run("table.levels", json!({ "table": id, "levels": [{ "name": "block" }, { "name": "seam", "positions": ["L", "U"], "fixed": true }] })).unwrap();
    s.run("table.schema", json!({ "table": id, "levels": [{ "name": "Block", "was": "block" }, { "name": "seam" }], "fields": [{ "name": "ash", "unit": "%" }] })).unwrap();
    assert_eq!(defaults(&s), [("Block".to_string(), "None yet".to_string())], "kept through a rename too");

    // The schema text writes it after the level's list, and reads back as no change.
    let t = table(&s, id);
    let text = zd_commands::builtin::schema_text(&t);
    assert_eq!(text.lines().next(), Some("levels: Block (else None yet) › seam [L, U]"));
    let same = zd_commands::builtin::schema_from_text(&t, id, &text).unwrap();
    let (next, said) = zd_commands::builtin::apply_schema(&t, &same).unwrap();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(next, t);

    // Edited in the text: seam given one after its list, Block renamed with its own kept. The change says each default
    // word it set.
    let edited = text.replacen("levels: Block (else None yet) › seam [L, U]", "levels: Panel (else None yet) (was Block) › seam [L, U] (else Unseamed)", 1);
    let params = zd_commands::builtin::schema_from_text(&t, id, &edited).unwrap();
    let record = s.run("table.schema", serde_json::to_value(&params).unwrap()).unwrap();
    assert!(record.messages[0].contains("seam's default word Unseamed"), "{:?}", record.messages);
    assert_eq!(defaults(&s), [("Panel".to_string(), "None yet".to_string()), ("seam".to_string(), "Unseamed".to_string())]);
    let swapped = zd_commands::builtin::schema_from_text(&table(&s, id), id, "levels: Cut (was Panel) (else West) › seam").unwrap();
    // Either order of the two brackets reads the same.
    let levels = swapped.levels.unwrap();
    assert_eq!((levels[0].name.as_str(), levels[0].was.as_deref(), levels[0].default.as_deref()), ("Cut", Some("Panel"), Some("West")));
    assert_eq!(levels[1].default.as_deref(), Some(""), "the text is the whole schema: a level without one has none");

    // Blank clears it, in the text (left out) or given blank; one undo each.
    let t = table(&s, id);
    let cleared = zd_commands::builtin::schema_text(&t).replacen(" (else Unseamed)", "", 1);
    let record = s.run("table.schema", serde_json::to_value(zd_commands::builtin::schema_from_text(&t, id, &cleared).unwrap()).unwrap()).unwrap();
    assert!(record.messages[0].contains("seam has no default word"), "{:?}", record.messages);
    s.run("table.levels", json!({ "table": id, "levels": [{ "name": "Panel", "default": " " }, { "name": "seam" }] })).unwrap();
    assert!(defaults(&s).is_empty());
    s.undo().unwrap();
    assert_eq!(defaults(&s), [("Panel".to_string(), "None yet".to_string())]);
}

/// The seam marked on a level of another name goes through the schema text and back (decision 0159), and a level renamed in
/// the text keeps it.
#[test]
fn the_seam_s_mark_is_written_in_the_schema_text() {
    let mut s = session();
    let id = s.run("table.import", json!({ "name": "Plies", "csv": "Strip,Ply,coal (t)\nS1,U,100\nS1,L,200\n" })).unwrap().outputs[0].id;
    s.run("table.levels", json!({ "table": id, "levels": [{ "name": "Strip" }, { "name": "Ply", "seam": true }] })).unwrap();
    let t = table(&s, id);
    let text = zd_commands::builtin::schema_text(&t);
    assert_eq!(text.lines().next(), Some("levels: Strip › Ply (the seam)"));
    let same = zd_commands::builtin::schema_from_text(&t, id, &text).unwrap();
    assert_eq!(zd_commands::builtin::apply_schema(&t, &same).unwrap().0, t);
    let put = |s: &mut Session, text: &str| {
        let params = zd_commands::builtin::schema_from_text(&table(s, id), id, text).unwrap();
        s.run("table.schema", serde_json::to_value(params).unwrap()).unwrap();
        table(s, id)
    };
    let renamed = put(&mut s, &text.replacen("Ply (the seam)", "Split (was Ply)", 1));
    assert_eq!((renamed.levels[1].name.as_str(), renamed.seam_level()), ("Split", Some(1)));
    // Left out of the text, it's off.
    let off = put(&mut s, &text.replacen("Ply (the seam)", "Split", 1));
    assert_eq!(off.seam_level(), None);
}
