//! Ready for a schedule (decision 0117, the Build a table plan, workstream 5): four lines a table must pass for a
//! schedule to map it, each saying what's missing; worked out whenever shown, never changing data.
//!
//! The table: pit P, strips 1 and 2, blocks B1 and B2 on strip 1 and B1 on strip 2, seam U on each, so three nodes
//! named 1_B1_U, 1_B2_U and 2_B1_U. In situ coal 100, 120 and 300 t (in situ basis), waste 400, 500 and 600 m³, coal
//! volume 80, 90 and 200 m³; ash weighted by the coal tonnes, RD by the coal volume. Each line is broken in turn and
//! said; all four passing, it's ready, and says whether it has `Scheduled\` fields.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::table_ready::{ReadyLine, ScheduleReady, schedule_ready, table_ready};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, Session};
use zd_core::{Attributes, Basis, Body, Change, ChangeKind, FieldRule, ObjectId, Table, TableColumn, TableLevel, WeightBy};

fn words(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|w| Some(w.to_string())).collect()
}

fn numbers(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().map(|x| Some(*x)).collect()
}

fn weighted(field: &str, times: Option<&str>) -> FieldRule {
    FieldRule::WeightedBy(WeightBy { field: field.into(), times: times.map(str::to_string) })
}

/// The table the module's note sets out: ready.
fn blocks() -> Table {
    let mut coal = TableColumn::adding("Insitu\\Coal\\tonnes", "t", FieldRule::AddsUp, numbers(&[100.0, 120.0, 300.0]));
    coal.basis = Some(Basis::InSitu);
    Table {
        columns: vec![
            TableColumn::text("pit", words(&["P", "P", "P"])),
            TableColumn::text("strip", words(&["1", "1", "2"])),
            TableColumn::text("block", words(&["B1", "B2", "B1"])),
            TableColumn::text("seam", words(&["U", "U", "U"])),
            coal,
            TableColumn::adding("Insitu\\Coal\\volume", "m³", FieldRule::AddsUp, numbers(&[80.0, 90.0, 200.0])),
            TableColumn::adding("Insitu\\Coal\\ash", "%", weighted("tonnes", None), numbers(&[10.0, 12.0, 20.0])),
            TableColumn::adding("Insitu\\Coal\\rd", "t/m3", weighted("volume", None), numbers(&[1.25, 1.33, 1.5])),
            TableColumn::adding("Insitu\\Waste\\volume", "m³", FieldRule::AddsUp, numbers(&[400.0, 500.0, 600.0])),
        ],
        levels: ["pit", "strip", "block", "seam"].iter().map(|l| TableLevel::new(l)).collect(),
        ..Default::default()
    }
}

fn line(r: &ScheduleReady, which: ReadyLine) -> &zd_commands::table_ready::ReadyCheck {
    r.lines.iter().find(|l| l.line == which).unwrap()
}

fn column_mut<'a>(t: &'a mut Table, name: &str) -> &'a mut TableColumn {
    t.columns.iter_mut().find(|c| c.name == name).unwrap()
}

#[test]
fn a_table_with_all_four_is_ready() {
    let r = table_ready(&blocks(), 0);
    assert!(r.ready, "{r:#?}");
    assert!(r.missing.is_empty());
    assert_eq!(r.said, "ready, with no Scheduled fields");
    assert_eq!(line(&r, ReadyLine::Levels).said, "pit › strip › block along each strip by name, in natural order (B2 before B10), seam down the stack");
    assert_eq!(line(&r, ReadyLine::Nodes).said, "all 3 nodes named once");
    assert_eq!(line(&r, ReadyLine::Quantities).said, "Coal by tonnes (in situ) or volume, Waste by volume");
    assert_eq!(line(&r, ReadyLine::Quantities).fields, ["Insitu\\Coal\\tonnes", "Insitu\\Coal\\volume", "Insitu\\Waste\\volume"]);
    // Ash by the coal tonnes; RD, a density, by the coal volume, is no quality and left to its own rule.
    assert_eq!(line(&r, ReadyLine::Qualities).said, "1 quality carried by tonnes");

    // What a run writes of its losses and summaries is an account of the material, never more of it to dig, basis or none.
    let mut t = blocks();
    t.columns.push(TableColumn::adding("Loss\\Roof\\tonnes", "t", FieldRule::AddsUp, numbers(&[1.0, 2.0, 3.0])));
    t.columns.push(TableColumn::adding("Summary\\Out of model\\tonnes", "t", FieldRule::AddsUp, numbers(&[0.0, 0.0, 0.0])));
    let with = table_ready(&t, 0);
    assert_eq!(line(&with, ReadyLine::Quantities).said, line(&r, ReadyLine::Quantities).said);
    assert!(with.ready, "{with:#?}");

    // A schedule quantity: ready, and no more to say.
    let mut t = blocks();
    t.columns.push(TableColumn::adding("Scheduled\\Dig\\volume", "m³", FieldRule::AddsUp, numbers(&[400.0, 500.0, 600.0])));
    let r = table_ready(&t, 0);
    assert_eq!((r.said.as_str(), r.schedule_fields.as_slice()), ("ready", ["Scheduled\\Dig\\volume".to_string()].as_slice()));

    // The block level's positions, where kept, are its order.
    let mut t = blocks();
    t.levels[2].positions = vec!["B2".into(), "B1".into()];
    assert!(table_ready(&t, 0).lines[0].said.contains("along each strip by its positions"));
}

#[test]
fn levels_need_a_strip_and_a_block_above_the_seam() {
    let mut t = blocks();
    t.levels = ["strip", "seam"].iter().map(|l| TableLevel::new(l)).collect();
    let r = table_ready(&t, 0);
    let l = line(&r, ReadyLine::Levels);
    assert!(!l.ok && !r.ready);
    assert_eq!(l.said, "needs a strip level and a block level above the seam: it has only strip");
    // Strip 1's two blocks are now both 1_U: the names line says so too.
    assert_eq!(r.missing, ["levels", "names"]);
    assert_eq!(r.said, "2 missing: levels, names");

    t.levels = ["seam"].iter().map(|l| TableLevel::new(l)).collect();
    assert_eq!(table_ready(&t, 0).lines[0].said, "needs a strip level and a block level above the seam: it has nothing above seam");

    t.levels = Vec::new();
    t.columns.retain(|c| c.name.contains('\\'));
    assert!(table_ready(&t, 0).lines[0].said.starts_with("no levels"));

    // No seam level: the last level is the block, along the one above it.
    let mut t = blocks();
    t.levels.pop();
    let r = table_ready(&t, 0);
    assert!(r.ready, "{r:#?}");
    assert_eq!(line(&r, ReadyLine::Levels).said, "pit › strip › block along each strip by name, in natural order (B2 before B10). No level is the seam, so nothing is dug down a stack: where one is, mark it on Levels…");
}

#[test]
fn every_node_named_once_lists_the_rows_that_repeat_or_have_none() {
    let mut t = blocks();
    *column_mut(&mut t, "block") = TableColumn::text("block", words(&["B1", "B1", "B1"]));
    let r = table_ready(&t, 0);
    let l = line(&r, ReadyLine::Nodes);
    assert!(!l.ok);
    assert_eq!(l.said, "1 row is named twice: 1_B1_U (rows 1 and 2)");
    assert_eq!(l.rows, [0, 1]);
    assert_eq!(r.said, "1 missing: names");
    // The grid opens on the first node named twice: its word at each level.
    let when: Vec<(&str, &str)> = l.when.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    assert_eq!(when, [("block", "B1"), ("pit", "P"), ("seam", "U"), ("strip", "1")]);

    // Where the table has a name field, by its name alone.
    let mut named = blocks();
    named.columns.push(TableColumn::text("name", words(&["A", "B", "A"])));
    let l = table_ready(&named, 0).lines[1].clone();
    assert_eq!(l.said, "1 row is named twice: A (rows 1 and 3)");
    assert_eq!(l.when.into_iter().collect::<Vec<_>>(), [("name".to_string(), "A".to_string())]);

    // A row with no words at any level has no name.
    let mut t = blocks();
    for name in ["pit", "strip", "block", "seam"] {
        let c = column_mut(&mut t, name);
        if let zd_core::ColumnValues::Text(v) = &mut c.values {
            v[2] = None;
        }
    }
    let l = table_ready(&t, 0).lines[1].clone();
    assert_eq!((l.ok, l.said.as_str(), l.rows.as_slice()), (false, "1 row has no name: 3", [2].as_slice()));
    assert!(l.when.is_empty(), "no node named twice, so nothing to open on");

    // No rows at all.
    assert!(table_ready(&Table::default(), 0).lines[1].said.starts_with("no rows yet"));
}

#[test]
fn what_can_be_dug_is_called_what_the_table_calls_it_and_tonnes_need_a_basis() {
    let mut t = blocks();
    column_mut(&mut t, "Insitu\\Coal\\tonnes").basis = None;
    let r = table_ready(&t, 0);
    let l = line(&r, ReadyLine::Quantities);
    assert!(!l.ok);
    assert_eq!(l.said, "Insitu\\Coal\\tonnes has no basis: set it on Fields… (in situ, air dried or as received)");
    assert_eq!(r.said, "1 missing: quantities");

    let mut t = blocks();
    t.columns.retain(|c| c.name != "Insitu\\Waste\\volume");
    let l = table_ready(&t, 0).lines[3].clone();
    assert_eq!((l.ok, l.said.as_str()), (true, "Coal by tonnes (in situ) or volume"), "one material is enough: another is another process");

    // A model with other materials has its own names, in its own order.
    let mut t = blocks();
    column_mut(&mut t, "Insitu\\Waste\\volume").name = "Insitu\\Overburden\\volume".into();
    let mut ore = TableColumn::adding("Insitu\\Ore\\tonnes", "t", FieldRule::AddsUp, numbers(&[10.0, 20.0, 30.0]));
    ore.basis = Some(Basis::AirDried);
    t.columns.push(ore);
    assert_eq!(table_ready(&t, 0).lines[3].said, "Coal by tonnes (in situ) or volume, Overburden by volume, Ore by tonnes (air dried)");
    column_mut(&mut t, "Insitu\\Ore\\tonnes").basis = None;
    let l = table_ready(&t, 0).lines[3].clone();
    assert_eq!((l.ok, l.fields[0].as_str()), (false, "Insitu\\Ore\\tonnes"), "the one to put right first");

    // A CSV's own names: coal_t and waste_bcm, by unit, basis and the word.
    let mut t = blocks();
    t.columns.retain(|c| !c.name.contains('\\'));
    let mut coal = TableColumn::adding("coal_t", "t", FieldRule::AddsUp, numbers(&[100.0, 120.0, 300.0]));
    coal.basis = Some(Basis::AirDried);
    t.columns.push(coal);
    t.columns.push(TableColumn::adding("waste_bcm", "m3", FieldRule::AddsUp, numbers(&[400.0, 500.0, 600.0])));
    let r = table_ready(&t, 0);
    assert!(r.ready, "{r:#?}");
    assert_eq!(line(&r, ReadyLine::Quantities).said, "coal_t (air dried), waste_bcm");

    // A reserves table's in situ field before another stage's.
    let mut t = blocks();
    let mut rom = TableColumn::adding("ROM\\Coal\\tonnes", "t", FieldRule::AddsUp, numbers(&[90.0, 110.0, 280.0]));
    rom.basis = Some(Basis::AsReceived);
    t.columns.insert(0, rom);
    assert_eq!(table_ready(&t, 0).lines[3].fields[0], "Insitu\\Coal\\tonnes");
    // Its in situ tonnes with no basis are said, never stood in for by ROM's that have one (found on the demo, 5b).
    column_mut(&mut t, "Insitu\\Coal\\tonnes").basis = None;
    let l = table_ready(&t, 0).lines[3].clone();
    assert!(!l.ok);
    assert_eq!(l.said, "Insitu\\Coal\\tonnes has no basis: set it on Fields… (in situ, air dried or as received)");
    assert_eq!(l.fields, ["Insitu\\Coal\\tonnes", "Insitu\\Coal\\volume", "Insitu\\Waste\\volume"]);

    // Tonnes that don't add up can't be dug: coal goes by its volume, and with nothing that adds up there's nothing.
    let mut t = blocks();
    column_mut(&mut t, "Insitu\\Coal\\tonnes").rule = None;
    assert_eq!(table_ready(&t, 0).lines[3].said, "Coal by volume, Waste by volume");
    t.columns.retain(|c| !c.name.ends_with("volume"));
    let l = table_ready(&t, 0).lines[3].clone();
    assert!(!l.ok && l.said.starts_with("nothing to dig: "));
}

#[test]
fn qualities_are_carried_by_tonnes() {
    // Ash by area.
    let mut t = blocks();
    t.columns.push(TableColumn::adding("Insitu\\Coal\\area", "m2", FieldRule::AddsUp, numbers(&[50.0, 60.0, 70.0])));
    column_mut(&mut t, "Insitu\\Coal\\ash").rule = Some(weighted("area", None));
    let r = table_ready(&t, 0);
    let l = line(&r, ReadyLine::Qualities);
    assert!(!l.ok);
    assert_eq!(l.said, "Insitu\\Coal\\ash weighted by Insitu\\Coal\\area, an area, not tonnes");
    assert_eq!(l.fields, ["Insitu\\Coal\\ash"]);
    assert_eq!(r.said, "1 missing: qualities");

    // Ash by volume alone isn't by tonnes; by volume × RD it is.
    let mut t = blocks();
    column_mut(&mut t, "Insitu\\Coal\\ash").rule = Some(weighted("volume", None));
    assert_eq!(table_ready(&t, 0).lines[4].said, "Insitu\\Coal\\ash weighted by Insitu\\Coal\\volume, a volume with no density, not tonnes");
    column_mut(&mut t, "Insitu\\Coal\\ash").rule = Some(weighted("volume", Some("rd")));
    assert!(table_ready(&t, 0).ready);

    // A field in % with no rule, or one that adds up.
    let mut t = blocks();
    column_mut(&mut t, "Insitu\\Coal\\ash").rule = None;
    assert_eq!(table_ready(&t, 0).lines[4].said, "Insitu\\Coal\\ash no rule to carry it: weight it by tonnes on Build's Fields…");
    column_mut(&mut t, "Insitu\\Coal\\ash").rule = Some(FieldRule::AddsUp);
    assert_eq!(table_ready(&t, 0).lines[4].said, "Insitu\\Coal\\ash adds up: a quality is weighted by tonnes");

    // A yield %, worked out again from the totals, is no quality to weigh.
    let mut t = blocks();
    t.columns.push(TableColumn::adding("yield", "%", FieldRule::Ratio { of: "product".into(), per: "tonnes".into() }, numbers(&[80.0, 80.0, 80.0])));
    assert!(table_ready(&t, 0).ready);

    // A centroid in m weighted by volume is no quality; an approximate CSN weighted by area is one, named.
    let mut t = blocks();
    t.columns.push(TableColumn::adding("Insitu\\Coal\\centroid_x", "m", weighted("volume", None), numbers(&[1.0, 2.0, 3.0])));
    assert!(table_ready(&t, 0).ready);
    t.columns.push(TableColumn::adding("Insitu\\Coal\\area", "m2", FieldRule::AddsUp, numbers(&[50.0, 60.0, 70.0])));
    t.columns.push(TableColumn::adding("Insitu\\Coal\\csn", "", FieldRule::Approximate(WeightBy { field: "area".into(), times: None }), numbers(&[4.0, 5.0, 6.0])));
    assert_eq!(table_ready(&t, 0).lines[4].fields, ["Insitu\\Coal\\csn"]);

    // Two lines out: both said, in order.
    let mut t = blocks();
    t.levels = vec![TableLevel::new("seam")];
    column_mut(&mut t, "Insitu\\Coal\\ash").rule = None;
    let r = table_ready(&t, 0);
    assert_eq!(r.said, "3 missing: levels, names, qualities");
}

struct PutTable;

#[derive(Serialize, Deserialize)]
struct PutTableParams {
    name: String,
    table: Table,
}

impl Command for PutTable {
    type Params = PutTableParams;
    const NAME: &'static str = "test.put_table";

    fn spec(&self) -> CommandSpec {
        CommandSpec { name: Self::NAME, summary: "put a table", inputs: Vec::new(), params: Vec::new(), outputs: Vec::new() }
    }

    fn run(&self, _: &Inputs<'_>, p: &PutTableParams) -> Result<Outcome, CommandError> {
        Ok(Outcome::new(vec![Change::CreateAs { id: ObjectId::new(), name: p.name.clone(), layer: "tables".into(), attributes: Attributes::new(), body: Body::Table(Arc::new(p.table.clone())) }]))
    }
}

#[test]
fn a_failing_check_is_said_beside_it_and_the_tables_list_carries_it() {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, PutTable);
    let mut s = Session::new(registry);
    let put = |s: &mut Session, name: &str, t: Table| s.run("test.put_table", json!({ "name": name, "table": t })).unwrap().outputs.iter().find(|o| o.change == ChangeKind::Created).unwrap().id;
    let ready = put(&mut s, "Blocks", blocks());
    let mut short = blocks();
    short.levels = vec![TableLevel::new("seam")];
    let not = put(&mut s, "Short", short);
    s.run("table.save_check", json!({ "table": ready, "name": "High ash", "kind": "no_rows", "when": { "Insitu\\Coal\\ash": ">15" } })).unwrap();

    let r = schedule_ready(s.project(), ready).unwrap();
    assert!(r.ready);
    assert_eq!((r.checks_failing, r.said.as_str()), (1, "ready, with no Scheduled fields; 1 check fails"));

    let listed = zd_commands::builtin::tables_list(s.project(), s.log());
    let row = |id| listed.iter().find(|t| t.id == id).unwrap();
    assert_eq!((row(ready).schedule_ready, row(ready).schedule_said.as_str()), (true, "ready, with no Scheduled fields; 1 check fails"));
    assert_eq!((row(not).schedule_ready, row(not).schedule_missing.clone(), row(not).schedule_said.as_str()), (false, vec!["levels".to_string(), "names".to_string()], "2 missing: levels, names"));

    // Never changes the table.
    let before = s.project().object(ready).unwrap().revision;
    schedule_ready(s.project(), ready).unwrap();
    assert_eq!(s.project().object(ready).unwrap().revision, before);
}
