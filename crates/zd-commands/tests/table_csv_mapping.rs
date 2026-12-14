//! Reading a CSV through a mapping (decision 0124, the Build Plan's "CSV mapping plan", workstream 1): each column a
//! level, a field, the row's name or left out, guessed with its reason, previewed before anything is read, and kept with
//! the input so Refresh reads it the same way.
//!
//! The file is one pit, strips 1 to 3, blocks B1 to B4 in each, seams U and L in each block: 24 rows, a row a leaf. Coal
//! volume is 1000 × strip + 100 × block + 10 (U) or 20 (L) m³, so U holds 27,120 m³ and L 27,240 m³, 54,360 m³ in all. U
//! is RD 1.4 and 10 % ash, L RD 1.6 and 20 % ash, so ash weighted by tonnes (volume × RD) is
//! (27,120 × 1.4 × 10 + 27,240 × 1.6 × 20) / (27,120 × 1.4 + 27,240 × 1.6) = 1,251,360 / 81,552 %. Sums and averages are
//! checked to 1e-9, relative.

use serde_json::json;
use zd_commands::builtin::{ColumnSeen, csv_preview};
use zd_commands::{RunRecord, Session};
use zd_core::{Body, ChangeKind, ColumnAs, ColumnValues, FieldRule, ObjectId, Table, TableIn, WeightBy};

const TOLERANCE: f64 = 1e-9;
const COAL: f64 = 54_360.0;
const ASH: f64 = 1_251_360.0 / 81_552.0;

fn blocks_csv() -> String {
    let mut csv = String::from("Pit,STRIP,BLOCK,SEAM,Block name,Coal vol (m3),RD,Ash (%),Waste vol (bcm),Comment\n");
    for s in 1..=3 {
        for b in 1..=4 {
            for (seam, add, rd, ash) in [("U", 10, 1.4, 10.0), ("L", 20, 1.6, 20.0)] {
                let comment = if s == 2 && b == 3 && seam == "U" { "check the roof" } else { "" };
                csv.push_str(&format!("Pit A,{s},B{b},{seam},{s}_B{b}_{seam},{},{rd},{ash},500,{comment}\n", 1000 * s + 100 * b + add));
            }
        }
    }
    csv
}

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn new_table(s: &mut Session) -> ObjectId {
    created(&s.run("table.new", json!({})).unwrap())[0]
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

/// A field added up over every row by its own rule, as the table totals it.
fn total(t: &Table, name: &str) -> f64 {
    let c = t.column(name).unwrap_or_else(|| panic!("no column {name}"));
    let ColumnValues::Number(v) = &c.values else { panic!("{name} is words") };
    let rows: Vec<usize> = (0..t.rows()).collect();
    zd_core::table_model::total(t, name, c.rule.as_ref().unwrap_or_else(|| panic!("{name} has no rule")), v, &rows).unwrap()
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= TOLERANCE * b.abs().max(1.0), "{what}: {a} against {b}");
}

fn mapping_of(t: &Table) -> zd_core::CsvMapping {
    match t.inputs.iter().find(|i| matches!(i, TableIn::Csv(_))) {
        Some(TableIn::Csv(c)) => c.mapping.clone().expect("kept with the input"),
        _ => panic!("no CSV input"),
    }
}

fn column<'a>(p: &'a [ColumnSeen], name: &str) -> &'a ColumnSeen {
    p.iter().find(|c| c.column == name).unwrap_or_else(|| panic!("no column {name}"))
}

struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new(name: &str, text: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zd-csv-mapping-{}-{}", std::process::id(), zd_core::RunId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        TempFile(path)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().to_string()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

#[test]
fn a_csv_into_a_new_table_makes_its_levels_and_rules_from_the_guess() {
    let mut s = session();
    let id = new_table(&mut s);
    let record = s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": blocks_csv(), "name": "blocks" } })).unwrap();
    let said = &record.messages[0];
    assert!(said.contains("24 rows from blocks") && said.contains("new levels: pit › strip › block › seam") && said.contains("the row's name from Block name"), "{said}");
    let t = table(&s, id);
    let levels: Vec<&str> = t.levels.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(levels, ["pit", "strip", "block", "seam"], "the levels a mine names, top down");
    assert_eq!(t.levels[1].positions, ["1", "2", "3"]);
    assert_eq!(t.levels[2].positions, ["B1", "B2", "B3", "B4"]);
    assert_eq!(t.levels[3].positions, ["U", "L"]);
    assert_eq!(t.rows(), 24);
    let names: std::collections::BTreeSet<String> = t.node_names().into_iter().collect();
    assert_eq!(names.len(), 24, "a node a row");
    assert_eq!(words(&t, "name")[0].as_deref(), Some("1_B1_U"));
    assert_eq!(words(&t, "strip")[23].as_deref(), Some("3"), "a number read as a level's word");
    // Coal and waste add up; RD is weighted by volume, a coal volume first; ash by volume × RD, as the file has no tonnes.
    near(total(&t, "Imported\\Coal vol"), COAL, "coal volume");
    near(total(&t, "Imported\\Waste vol"), 24.0 * 500.0, "waste");
    assert_eq!(t.column("Imported\\RD").unwrap().rule, Some(FieldRule::WeightedBy(WeightBy::field("Imported\\Coal vol"))));
    assert_eq!(t.column("Imported\\Ash").unwrap().rule, Some(FieldRule::WeightedBy(WeightBy::times("Imported\\Coal vol", "Imported\\RD"))));
    near(total(&t, "Imported\\Ash"), ASH, "ash weighted by tonnes");
    assert!(matches!(t.column("Imported\\Comment").unwrap().values, ColumnValues::Text(_)), "words, no rule, under Imported as every field new to the table");
    assert!(t.column("Block name").is_none(), "read as the row's name");
    // The guess is kept with the input.
    let m = mapping_of(&t);
    assert_eq!(m.columns.len(), 10);
    assert_eq!(m.levels, ["pit", "strip", "block", "seam"]);
}

#[test]
fn the_preview_says_each_guess_and_counts_the_nodes_before_anything_is_read() {
    let csv = blocks_csv();
    let p = csv_preview(&Table::default(), &csv, None, None).unwrap();
    assert_eq!(p.rows, 24);
    assert!(column(&p.columns, "STRIP").reason.contains("numbers, 3 different in 24 rows, named like a level"), "{}", column(&p.columns, "STRIP").reason);
    assert!(column(&p.columns, "Block name").reason.contains("all 24 different: the row's name"));
    assert!(column(&p.columns, "Ash").reason.contains("a %: weighted by volume × RD (Coal vol × RD)"), "{}", column(&p.columns, "Ash").reason);
    assert!(column(&p.columns, "RD").reason.contains("a density: weighted by volume (Coal vol)"));
    assert!(column(&p.columns, "Coal vol").reason.contains("numbers in m3: adds up"));
    assert!(p.columns.iter().all(|c| !c.by_you), "the guess, as given");
    let nodes: Vec<(&str, usize)> = p.levels.iter().map(|l| (l.level.as_str(), l.nodes)).collect();
    assert_eq!(nodes, [("pit", 1), ("strip", 3), ("block", 12), ("seam", 24)]);
    assert!(p.levels.iter().all(|l| l.new && l.without == 0));
    assert_eq!(p.leaves, 24);
    assert!(p.checks.is_empty(), "{:?}", p.checks);
    // The tree: the pit holds every row and all its coal, then strip 1, then its block B1.
    assert_eq!(p.tree.len(), 1 + 3 + 12 + 24);
    assert_eq!((p.tree[0].word.as_str(), p.tree[0].rows), ("Pit A", 24));
    near(p.tree[0].total.unwrap(), COAL, "the pit's coal");
    assert_eq!((p.tree[1].depth, p.tree[1].word.as_str(), p.tree[1].rows), (1, "1", 8));
    near(p.tree[1].total.unwrap(), 4.0 * 2_000.0 + 200.0 * 10.0 + 4.0 * 30.0, "strip 1's coal");
    assert_eq!(p.total_of, Some(("Imported\\Coal vol".to_string(), "m3".to_string())));
    assert_eq!(&p.headers[..5], ["pit", "strip", "block", "seam", "name"]);
    assert_eq!(p.first_rows.len(), 8);
    assert_eq!(p.first_rows[0][5].as_deref(), Some("1110"), "1000 + 100 + 10");

    // SEAM a field and no row's name: the blocks' two rows share a leaf, said and not stopped.
    let mut m = p.mapping.clone();
    for c in &mut m.columns {
        match c.column.as_str() {
            "SEAM" => c.becomes = ColumnAs::Field { name: "seam word".into(), unit: String::new(), rule: None, words: true },
            "Block name" => c.becomes = ColumnAs::LeaveOut,
            _ => {}
        }
    }
    m.levels.retain(|l| l != "seam");
    let p = csv_preview(&Table::default(), &csv, Some(&m), None).unwrap();
    assert!(column(&p.columns, "SEAM").by_you && column(&p.columns, "Block name").by_you);
    assert_eq!(p.leaves, 12);
    let shared = p.checks.iter().find(|c| c.words.contains("more than one row")).expect("rows sharing a leaf said");
    assert!(!shared.stops && shared.words.starts_with("12 leaves have more than one row"), "{}", shared.words);
}

#[test]
fn into_a_table_with_levels_a_column_fills_its_level_and_a_word_fills_one_the_file_has_not() {
    let mut s = session();
    let id = new_table(&mut s);
    s.run("table.levels", json!({ "table": id, "levels": [{ "name": "pit" }, { "name": "strip" }, { "name": "block" }, { "name": "seam" }] })).unwrap();
    let csv = "STRIP_NO,BLK,SEAM,Coal vol (m3),Ash (%),Junk\n1,B1,U,100,10,x\n1,B1,L,300,20,y\n2,B1,U,100,30,\n";
    let p = csv_preview(&table(&s, id), csv, None, None).unwrap();
    assert!(column(&p.columns, "STRIP_NO").reason.contains("the table's level strip, named like it"), "{}", column(&p.columns, "STRIP_NO").reason);
    assert!(matches!(&column(&p.columns, "BLK").guess, ColumnAs::Level { level } if level == "block"));
    assert!(p.checks.iter().any(|c| !c.stops && c.words.starts_with("nothing in the file fills pit")), "{:?}", p.checks);
    // Pit typed once for the file; Junk left out; the coal in folders, ash weighted by the volume beside it.
    let mut m = p.mapping.clone();
    m.words.insert("pit".into(), "Pit B".into());
    for c in &mut m.columns {
        match c.column.as_str() {
            "Junk" => c.becomes = ColumnAs::LeaveOut,
            "Coal vol" => c.becomes = ColumnAs::Field { name: "Imported\\Coal\\volume".into(), unit: "m3".into(), rule: Some(FieldRule::AddsUp), words: false },
            "Ash" => c.becomes = ColumnAs::Field { name: "Imported\\Coal\\ash".into(), unit: "%".into(), rule: Some(FieldRule::WeightedBy(WeightBy::field("volume"))), words: false },
            _ => {}
        }
    }
    let p = csv_preview(&table(&s, id), csv, Some(&m), None).unwrap();
    assert!(p.checks.is_empty(), "{:?}", p.checks);
    let record = s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": csv, "mapping": m } })).unwrap();
    assert!(record.messages[0].contains("left out: Junk") && !record.messages[0].contains("new level"), "{:?}", record.messages);
    let t = table(&s, id);
    assert_eq!(words(&t, "pit"), vec![Some("Pit B".to_string()); 3]);
    assert!(t.column("Junk").is_none() && t.column("Coal vol").is_none());
    near(total(&t, "Imported\\Coal\\volume"), 500.0, "coal");
    near(total(&t, "Imported\\Coal\\ash"), (100.0 * 10.0 + 300.0 * 20.0 + 100.0 * 30.0) / 500.0, "ash weighted by the volume beside it");
}

#[test]
fn a_level_the_file_has_and_the_table_has_not_is_a_field_until_made_one_then_goes_in_its_place() {
    let mut s = session();
    let id = new_table(&mut s);
    s.run("table.levels", json!({ "table": id, "levels": [{ "name": "strip" }, { "name": "seam" }] })).unwrap();
    let csv = "STRIP,BLOCK,SEAM,Coal vol (m3)\n1,B1,U,100\n1,B2,U,200\n1,B2,L,50\n";
    let p = csv_preview(&table(&s, id), csv, None, None).unwrap();
    let block = column(&p.columns, "BLOCK");
    assert!(matches!(block.guess, ColumnAs::Field { .. }) && block.reason.contains("the table has no block level"), "{}", block.reason);
    let mut m = p.mapping.clone();
    m.columns.iter_mut().find(|c| c.column == "BLOCK").unwrap().becomes = ColumnAs::Level { level: "block".into() };
    m.levels = vec!["strip".into(), "block".into(), "seam".into()];
    let p = csv_preview(&table(&s, id), csv, Some(&m), None).unwrap();
    assert!(p.levels.iter().any(|l| l.level == "block" && l.new && l.nodes == 2));
    let record = s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": csv, "mapping": m } })).unwrap();
    assert!(record.messages[0].contains("new level: block"), "{:?}", record.messages);
    let levels: Vec<String> = table(&s, id).levels.iter().map(|l| l.name.clone()).collect();
    assert_eq!(levels, ["strip", "block", "seam"], "after the level above it in the mapping");
}

#[test]
fn what_stops_a_read_is_refused_with_nothing_written() {
    let mut s = session();
    let id = new_table(&mut s);
    let csv = "STRIP,BLOCK,Coal vol (m3),Ash (%)\n1,B1,100,10\n1,B2,200,12\n";
    let p = csv_preview(&table(&s, id), csv, None, None).unwrap();
    let with = |column: &str, becomes: ColumnAs| {
        let mut m = p.mapping.clone();
        m.columns.iter_mut().find(|c| c.column == column).unwrap().becomes = becomes;
        m
    };
    let refused = |s: &mut Session, m: zd_core::CsvMapping| s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": csv, "mapping": m } })).unwrap_err().to_string();
    let e = refused(&mut s, with("BLOCK", ColumnAs::Level { level: "strip".into() }));
    assert!(e.contains("strip is filled by both STRIP and BLOCK"), "{e}");
    let e = refused(&mut s, with("Coal vol", ColumnAs::LeaveOut));
    assert!(e.contains("Ash is weighted by Imported\\Coal vol, which isn't read"), "{e}");
    let e = refused(&mut s, with("Ash", ColumnAs::Field { name: "strip".into(), unit: String::new(), rule: None, words: false }));
    assert!(e.contains("a level of the table"), "{e}");
    let mut gone = p.mapping.clone();
    gone.columns.push(zd_core::CsvColumnAs { column: "Waste vol".into(), becomes: ColumnAs::LeaveOut });
    let e = refused(&mut s, gone);
    assert!(e.contains("the mapping reads Waste vol, which the file hasn't got"), "{e}");
    assert_eq!(table(&s, id).rows(), 0, "nothing read");
    assert!(table(&s, id).inputs.is_empty());
}

#[test]
fn refresh_reads_the_file_through_its_kept_mapping_and_says_columns_new_and_gone() {
    let mut s = session();
    let id = new_table(&mut s);
    let file = TempFile::new("blocks.csv", &blocks_csv());
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "path": file.path() } })).unwrap();
    // The file now has a dip, no waste, and strip 3 mined out.
    let text: String = blocks_csv().lines().filter(|l| !l.starts_with("Pit A,3,")).map(|l| format!("{}\n", l.replace(",500,", ",").replace(",Waste vol (bcm),", ",") + ",5")).collect();
    let text = text.replacen("Comment,5", "Comment,Dip (deg)", 1);
    std::fs::write(&file.0, text).unwrap();
    let record = s.run("table.refresh_input", json!({ "table": id, "at": 0 })).unwrap();
    let said = &record.messages[0];
    assert!(said.contains("new in the file, left out until mapped: Dip") && said.contains("gone from the file: Waste vol"), "{said}");
    let t = table(&s, id);
    assert_eq!(t.rows(), 16);
    assert!(t.column("Dip").is_none(), "left out until it's mapped");
    near(total(&t, "Imported\\Coal vol"), COAL - (4.0 * 6_000.0 + 200.0 * 10.0 + 4.0 * 30.0), "strips 1 and 2");
    assert!(numbers_empty(&t, "Imported\\Waste vol"), "the field stays, empty, for the mapping to take off");
}

fn numbers_empty(t: &Table, name: &str) -> bool {
    matches!(&t.column(name).unwrap().values, ColumnValues::Number(v) if v.iter().all(Option::is_none))
}

#[test]
fn a_mapping_changed_reads_the_file_again_and_takes_off_the_fields_only_it_brought() {
    let mut s = session();
    let id = new_table(&mut s);
    let file = TempFile::new("blocks.csv", &blocks_csv());
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "path": file.path() } })).unwrap();
    // A pick isn't how a mapped input fills its levels.
    let e = s.run("table.input_levels", json!({ "table": id, "at": 0, "levels": { "seam": "Comment" } })).unwrap_err().to_string();
    assert!(e.contains("Its mapping"), "{e}");
    let mut m = mapping_of(&table(&s, id));
    for c in &mut m.columns {
        match c.column.as_str() {
            "Comment" => c.becomes = ColumnAs::LeaveOut,
            "Waste vol" => c.becomes = ColumnAs::Field { name: "Waste\\volume".into(), unit: "bcm".into(), rule: Some(FieldRule::AddsUp), words: false },
            _ => {}
        }
    }
    let record = s.run("table.csv_mapping", json!({ "table": id, "at": 0, "mapping": m })).unwrap();
    let said = &record.messages[0];
    assert!(said.contains("taken off, as no input fills them now: Imported\\Waste vol, Imported\\Comment"), "{said}");
    let t = table(&s, id);
    assert!(t.column("Imported\\Comment").is_none() && t.column("Imported\\Waste vol").is_none());
    near(total(&t, "Waste\\volume"), 12_000.0, "waste, renamed into a folder");
    assert_eq!(t.rows(), 24, "the same rows, read again");
    assert_eq!(mapping_of(&t), m, "the new mapping kept");
}

/// The app's preview for a table of the project (ws2): a file about to be added by its path, then the input read again
/// through its kept mapping; an input given as text, or one that isn't a CSV, says why it can't be mapped.
#[test]
fn the_preview_for_a_table_reads_a_new_file_or_an_input_through_its_kept_mapping() {
    let dir = std::env::temp_dir().join(format!("zd-csv-map-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("blocks.csv");
    std::fs::write(&path, blocks_csv()).unwrap();
    let path = path.to_string_lossy().to_string();
    let mut s = session();
    let id = new_table(&mut s);
    let fresh = zd_commands::builtin::csv_preview_for(s.project(), Some(id), Some(&path), None, None).unwrap();
    let chain: Vec<(&str, usize)> = fresh.levels.iter().map(|l| (l.level.as_str(), l.nodes)).collect();
    assert_eq!(chain, [("pit", 1), ("strip", 3), ("block", 12), ("seam", 24)]);
    // Read in with Comment left out; the kept mapping is what the input opens with.
    let mut mapping = fresh.mapping.clone();
    for c in &mut mapping.columns {
        if c.column == "Comment" {
            c.becomes = ColumnAs::LeaveOut;
        }
    }
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "path": path, "mapping": mapping } })).unwrap();
    let kept = zd_commands::builtin::csv_preview_for(s.project(), Some(id), None, Some(0), None).unwrap();
    let comment = column(&kept.columns, "Comment");
    assert!(matches!(comment.becomes, ColumnAs::LeaveOut) && comment.by_you, "Comment stays left out, set by you");
    assert!(kept.levels.iter().all(|l| !l.new), "the levels are the table's now");
    // A mapping given in place of the kept one is the one previewed.
    let given = zd_commands::builtin::csv_preview_for(s.project(), Some(id), None, Some(0), Some(&fresh.mapping)).unwrap();
    assert!(matches!(column(&given.columns, "Comment").becomes, ColumnAs::Field { .. }));
    // A CSV given as text, and rows by hand, can't be mapped from a file.
    s.run("table.add_input", json!({ "table": id, "input": { "kind": "csv", "csv": blocks_csv(), "name": "pasted" } })).unwrap();
    let text = zd_commands::builtin::csv_preview_for(s.project(), Some(id), None, Some(1), None).unwrap_err();
    assert!(text.contains("given as text"), "{text}");
    assert!(zd_commands::builtin::csv_preview_for(s.project(), Some(id), None, Some(9), None).unwrap_err().contains("has no input 10"));
    std::fs::remove_dir_all(&dir).ok();
}

/// Import a table (ws3): previewed into a new table with no table given, then `table.import` with the mapping makes the
/// table with its levels, fields under Imported and the CSV kept as its mapped input; without a mapping it reads as it
/// did before 0124, every column by its header, no mapping kept.
#[test]
fn import_a_table_reads_through_the_mapping_and_without_one_as_before() {
    let dir = std::env::temp_dir().join(format!("zd-csv-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("blocks.csv");
    std::fs::write(&path, blocks_csv()).unwrap();
    let path = path.to_string_lossy().to_string();
    let mut s = session();
    let p = zd_commands::builtin::csv_preview_for(s.project(), None, Some(&path), None, None).unwrap();
    let chain: Vec<(&str, usize, bool)> = p.levels.iter().map(|l| (l.level.as_str(), l.nodes, l.new)).collect();
    assert_eq!(chain, [("pit", 1, true), ("strip", 3, true), ("block", 12, true), ("seam", 24, true)]);
    let record = s.run("table.import", json!({ "path": path, "mapping": p.mapping })).unwrap();
    assert!(record.messages[0].contains("new levels: pit › strip › block › seam"), "{:?}", record.messages);
    let id = created(&record)[0];
    assert_eq!(s.project().object(id).unwrap().name, "blocks", "named for the file");
    let t = table(&s, id);
    assert_eq!(t.level_names(), ["pit", "strip", "block", "seam"]);
    assert_eq!(t.rows(), 24);
    near(total(&t, "Imported\\Coal vol"), COAL, "coal volume");
    near(total(&t, "Imported\\Ash"), ASH, "ash by volume × RD");
    assert_eq!(mapping_of(&t), p.mapping, "the mapping kept with its input");
    // Without a mapping, as before: every column a field by its header, no levels.
    let plain = created(&s.run("table.import", json!({ "name": "As before", "csv": blocks_csv() })).unwrap())[0];
    let t = table(&s, plain);
    assert!(t.column("Coal vol").is_some() && t.column("Block name").is_some() && t.column("Imported\\Coal vol").is_none(), "the headers as they were");
    assert!(matches!(&t.inputs[..], [TableIn::Csv(c)] if c.mapping.is_none()), "read as before 0124, no mapping kept");
    std::fs::remove_dir_all(&dir).ok();
}

/// One rule vocabulary (decision 0129): a CSV's column named for a block's own measure, with no unit to go by, is
/// guessed as its by-block rule and says so; the planner sees it in the mapping and can change it. The table then
/// totals from the rule what it totalled from the name: B1's two seams 3 m and 2 m stack to 5 m.
#[test]
fn a_csv_s_measure_with_no_unit_is_guessed_by_block_and_says_so() {
    let csv = "strip,block,seam,volume (m3),thickness,dip,cover\n1,B1,U,3000,3,4,7\n1,B1,L,2000,2,4,8\n1,B2,U,8000,4,8,9\n";
    let p = csv_preview(&Table::default(), csv, None, None).unwrap();
    let guess = |name: &str| column(&p.columns, name);
    assert!(matches!(&guess("thickness").guess, ColumnAs::Field { rule: Some(r), .. } if *r == FieldRule::stacked()));
    assert_eq!(guess("thickness").reason, "a block's thickness, by name: stacked down a block");
    assert!(matches!(&guess("dip").guess, ColumnAs::Field { rule: Some(r), .. } if *r == FieldRule::block_by_area()));
    assert!(matches!(&guess("cover").guess, ColumnAs::Field { rule: None, .. }));
    assert!(guess("cover").reason.contains("no rule yet"), "{}", guess("cover").reason);
}
