//! What the schedule did, on any row (the Build Plan's "Table calculations plan", TC3, decision 0152), worked out by hand.
//!
//! Strip S1 of blocks B1 and B2, seam U over L, each leaf 10,000 BCM of waste and 5,000 t of coal, round the clock from
//! 1 January 2027: EX1 at 1,000 BCM/h and LD1 at 500 t/h, so every task is 10 h. EX1 digs B1 U at 0 h, B2 U at 10, B1 L at 20
//! once its coal above is out, and B2 L at 30; LD1 follows each by 10 h and is done at 50 h, 02:00 on 3 January. At twice
//! the rates, the scenario Fast, it's 25 h: 01:00 on 2 January. Dates are to the minute and amounts to 1e-6.

use serde_json::{Value, json};
use zd_commands::table_grid::{Cell, Grid, GridAsk, grid_with};
use zd_commands::{RunRecord, Session};
use zd_core::{Body, ObjectId, Table};

const WASTE: &str = "Scheduled\\Waste\\volume";
const COAL: &str = "Scheduled\\Coal\\tonnes";

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("not a table") };
    (**t).clone()
}

fn levels(s: &mut Session, id: ObjectId, names: &[&str]) {
    let levels: Vec<Value> = names.iter().map(|n| if *n == "Seam" { json!({ "name": n, "positions": ["U", "L"], "fixed": true }) } else { json!({ "name": n }) }).collect();
    s.run("table.levels", json!({ "table": id, "levels": levels })).unwrap();
}

const LEAVES: &str = "S1,B1,U,10000,5000\nS1,B1,L,10000,5000\nS1,B2,U,10000,5000\nS1,B2,L,10000,5000\n";

/// The strip above with the scenarios LOM and Fast, neither run.
fn mine(s: &mut Session) -> ObjectId {
    let t = import(s, "Blocks", &format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t)\n{LEAVES}"));
    levels(s, t, &["Strip", "Block", "Seam"]);
    let processes = import(s, "Processes", &format!("process,field,order,digs\nWaste dig,{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"));
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let equipment = import(s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    for (name, waste, coal) in [("LOM", 1000, 500), ("Fast", 2000, 1000)] {
        let rates = import(s, &format!("{name} rates"), &format!("unit,process,rate\nEX1,Waste dig,{waste}\nLD1,Coal dig,{coal}\n"));
        s.run("schedule.new", json!({ "name": name, "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    }
    t
}

fn run(s: &mut Session, name: &str) -> RunRecord {
    let id = named(s, name);
    s.run("schedule.run", json!({ "schedule": id })).unwrap()
}

fn said(r: &RunRecord) -> String {
    r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n")
}

/// A column put on by its one line, worked out again on a group's own rows.
fn put(s: &mut Session, t: ObjectId, name: &str, line: &str, words: bool) -> Result<RunRecord, String> {
    s.run("table.calculate", json!({ "table": t, "column": { "name": name, "script": line, "words": words, "rule": { "by": "from_inputs" } } })).map_err(|e| e.to_string())
}

fn grid(s: &Session, t: ObjectId, group: &[&str], columns: &[&str]) -> Grid {
    let all = |v: &[&str]| v.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let open = s.project();
    grid_with(&table(s, t), &GridAsk { group: all(group), columns: all(columns), ..Default::default() }, open).unwrap()
}

/// Each row's cells as words: the total first where it's grouped.
fn cells(g: &Grid) -> Vec<Vec<String>> {
    let one = |c: &Option<Cell>| match c {
        Some(Cell::Text(w)) => w.clone(),
        Some(Cell::Number(x)) => format!("{}", (x * 1e6).round() / 1e6),
        None => String::new(),
    };
    g.rows.iter().map(|r| r.cells.iter().map(one).collect()).collect()
}

/// The leaves' values of one column, in the table's order.
fn leaves(s: &Session, t: ObjectId, column: &str) -> Vec<String> {
    let (worked, _) = zd_commands::table_calc::with_worked_out(&table(s, t), &|n| n == column, s.project()).unwrap();
    match &worked.unwrap().column(column).unwrap().values {
        zd_core::ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        zd_core::ColumnValues::Number(v) => v.iter().map(|x| x.map_or(String::new(), |x| format!("{}", (x * 1e6).round() / 1e6))).collect(),
    }
}

#[test]
fn each_block_has_its_dates_and_digger_from_two_scenarios_side_by_side() {
    let mut s = session();
    let t = mine(&mut s);
    run(&mut s, "LOM");
    run(&mut s, "Fast");
    put(&mut s, t, "waste_start", r#"schedule("LOM", process="Waste dig").start()"#, true).unwrap();
    put(&mut s, t, "coal_out", r#"schedule("LOM", process="Coal dig").finish()"#, true).unwrap();
    put(&mut s, t, "fast_out", r#"schedule("Fast", process="Coal dig").finish()"#, true).unwrap();
    put(&mut s, t, "digger", r#"schedule("LOM", process="Waste dig").unit()"#, true).unwrap();
    put(&mut s, t, "both", r#"schedule("LOM").unit()"#, true).unwrap();
    put(&mut s, t, "coal_dug", r#"schedule("LOM", process="Coal dig").done()"#, false).unwrap();
    put(&mut s, t, "hours", r#"schedule("LOM", process=["Coal dig", "Waste dig"]).hours()"#, false).unwrap();
    // Tonnes and BCM don't add up: none worked out, and the grid says why.
    put(&mut s, t, "all", r#"schedule("LOM").done()"#, false).unwrap();
    let g = grid(&s, t, &[], &["all"]);
    assert!(g.said.iter().any(|w| w.contains("done adds Waste dig's m3 to Coal dig's t")), "{:?}", g.said);
    assert!(cells(&g).concat().iter().all(String::is_empty));
    // In the table's rows: B1 U, B1 L, B2 U, B2 L.
    assert_eq!(leaves(&s, t, "waste_start"), ["2027-01-01 00:00", "2027-01-01 20:00", "2027-01-01 10:00", "2027-01-02 06:00"]);
    assert_eq!(leaves(&s, t, "coal_out"), ["2027-01-01 20:00", "2027-01-02 16:00", "2027-01-02 06:00", "2027-01-03 02:00"]);
    assert_eq!(leaves(&s, t, "fast_out"), ["2027-01-01 10:00", "2027-01-01 20:00", "2027-01-01 15:00", "2027-01-02 01:00"]);
    assert_eq!(leaves(&s, t, "digger"), ["EX1"; 4]);
    assert_eq!(leaves(&s, t, "both"), ["EX1, LD1"; 4]);
    assert_eq!(leaves(&s, t, "coal_dug"), ["5000"; 4]);
    assert_eq!(leaves(&s, t, "hours"), ["20"; 4]);
    // A block is from its first start to its last finish, and what was done on it added up; the strip's the same.
    let g = grid(&s, t, &["Block"], &["waste_start", "coal_out", "fast_out", "digger", "coal_dug", "hours"]);
    assert_eq!(
        cells(&g),
        [
            ["2027-01-01 00:00", "2027-01-03 02:00", "2027-01-02 01:00", "EX1", "20000", "80"],
            ["2027-01-01 00:00", "2027-01-02 16:00", "2027-01-01 20:00", "EX1", "10000", "40"],
            ["2027-01-01 10:00", "2027-01-03 02:00", "2027-01-02 01:00", "EX1", "10000", "40"],
        ]
    );
    assert!(g.said.is_empty(), "{:?}", g.said);
}

#[test]
fn a_run_again_moves_the_dates_and_nothing_was_copied() {
    let mut s = session();
    let t = mine(&mut s);
    // Put on before there's a run: no dates yet, which is said once, not refused.
    put(&mut s, t, "coal_out", r#"schedule("LOM", process="Coal dig").finish()"#, true).unwrap();
    put(&mut s, t, "waste_out", r#"schedule("LOM", process="Waste dig").finish()"#, true).unwrap();
    put(&mut s, t, "coal_dug", r#"schedule("LOM", process="Coal dig").done()"#, false).unwrap();
    assert_eq!(leaves(&s, t, "coal_out"), [""; 4]);
    assert_eq!(leaves(&s, t, "coal_dug"), [""; 4]);
    assert_eq!(grid(&s, t, &[], &["coal_out", "waste_out"]).said, ["LOM hasn't been run yet, so it has no dates"]);
    run(&mut s, "LOM");
    assert_eq!(leaves(&s, t, "coal_out")[3], "2027-01-03 02:00");
    // Twice as fast, and the table untouched: its dates are the new run's. Undone, they're the one before.
    let (rates, before) = (named(&s, "LOM rates"), s.project().object(t).unwrap().revision);
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "rate"], "rows": [["EX1", "Waste dig", "2000"], ["LD1", "Coal dig", "1000"]] })).unwrap();
    run(&mut s, "LOM");
    assert_eq!(leaves(&s, t, "coal_out")[3], "2027-01-02 01:00");
    assert_eq!(s.project().object(t).unwrap().revision, before);
    assert!(grid(&s, t, &[], &["coal_out"]).said.is_empty());
    s.undo();
    assert_eq!(leaves(&s, t, "coal_out")[3], "2027-01-03 02:00");
}

#[test]
fn a_date_put_on_the_scheduled_table_doesnt_make_its_run_old_and_a_changed_value_does() {
    let mut s = session();
    let t = mine(&mut s);
    run(&mut s, "LOM");
    let old = |s: &Session| {
        let v = zd_commands::builtin::schedule_setup(s.project(), named(s, "LOM")).unwrap();
        v.check.iter().filter(|c| c.part == "table" && !c.ok).map(|c| c.said.clone()).collect::<Vec<_>>()
    };
    put(&mut s, t, "coal_out", r#"schedule("LOM", process="Coal dig").finish()"#, true).unwrap();
    put(&mut s, t, "waste_out", r#"schedule("LOM", process="Waste dig").finish()"#, true).unwrap();
    assert!(old(&s).is_empty(), "{:?}", old(&s));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block", "positions": ["B2", "B1"], "fixed": true }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    assert_eq!(old(&s).len(), 1);
    assert_eq!(grid(&s, t, &[], &["coal_out"]).said, ["Blocks has changed since LOM last ran: run LOM again to match them"]);
}

/// A chart, a view and a check saved, changed and taken off after a run read nothing a run reads (decision 0159): the run is
/// still on the table as it is. A value changed among them makes it old, and a view saved after doesn't hide that.
#[test]
fn a_chart_a_view_or_a_check_saved_doesnt_make_its_run_old() {
    let mut s = session();
    let t = mine(&mut s);
    run(&mut s, "LOM");
    let old = |s: &Session| zd_commands::builtin::schedule_setup(s.project(), named(s, "LOM")).unwrap().check.iter().filter(|c| c.part == "table" && !c.ok).count();
    let field = table(&s, t).columns.iter().find(|c| matches!(c.values, zd_core::ColumnValues::Number(_))).unwrap().name.clone();
    s.run("table.save_chart", json!({ "table": t, "name": "By strip", "kind": "bars", "fields": [field], "along": "Strip" })).unwrap();
    put(&mut s, t, "coal_out", r#"schedule("LOM", process="Coal dig").finish()"#, true).unwrap();
    s.run("table.save_view", json!({ "table": t, "name": "Strips", "group": ["Strip"], "columns": [field] })).unwrap();
    s.run("table.save_check", json!({ "table": t, "name": "All there", "kind": "no_rows", "when": { "Strip": "9" } })).unwrap_or_else(|e| panic!("{e}"));
    for (what, name) in [("chart", "By strip"), ("view", "Strips"), ("check", "All there")] {
        s.run(&format!("table.remove_{what}"), json!({ "table": t, what: name })).unwrap();
    }
    assert_eq!(old(&s), 0);
    assert!(grid(&s, t, &[], &["coal_out"]).said.is_empty());
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block", "positions": ["B2", "B1"], "fixed": true }, { "name": "Seam" }] })).unwrap();
    s.run("table.save_view", json!({ "table": t, "name": "Strips", "group": ["Strip"], "columns": [field] })).unwrap();
    assert_eq!(old(&s), 1);
}

#[test]
fn a_coarser_table_takes_its_leaves_a_finer_one_shares_and_one_with_no_level_is_refused() {
    let mut s = session();
    mine(&mut s);
    run(&mut s, "LOM");
    // A row a block, its level in another case: both seams' coal, from the first start to the last finish.
    let blocks = import(&mut s, "Block costs", "strip,block,cost\ns1,b1,10\ns1,b2,12\ns1,b9,5\n,,1\n");
    put(&mut s, blocks, "coal_out", r#"schedule("LOM", process="Coal dig").finish()"#, true).unwrap();
    put(&mut s, blocks, "coal_dug", r#"schedule("LOM", process="Coal dig").done()"#, false).unwrap();
    assert_eq!(leaves(&s, blocks, "coal_out"), ["2027-01-02 16:00", "2027-01-03 02:00", "", ""]);
    // B9 isn't in the schedule, so none was dug there; a row with no block is nowhere.
    assert_eq!(leaves(&s, blocks, "coal_dug"), ["10000", "10000", "0", ""]);
    // A row a ply: each has its seam's date, and the coal dug is the seam's, not each ply's.
    let plies = import(&mut s, "Plies", "Strip,Block,Seam,Ply\nS1,B1,U,U1\nS1,B1,U,U2\nS1,B1,L,L1\n");
    put(&mut s, plies, "coal_out", r#"schedule("LOM", process="Coal dig").finish()"#, true).unwrap();
    put(&mut s, plies, "coal_dug", r#"schedule("LOM", process="Coal dig").done()"#, false).unwrap();
    assert_eq!(leaves(&s, plies, "coal_out"), ["2027-01-01 20:00", "2027-01-01 20:00", "2027-01-02 16:00"]);
    assert_eq!(leaves(&s, plies, "coal_dug"), ["", "", "5000"]);
    assert_eq!(cells(&grid(&s, plies, &["Seam"], &["coal_dug"])).concat(), ["10000", "5000", "5000"], "the plies together are their seam's");
    // Nothing to match on.
    let fleet = import(&mut s, "Fleet", "truck,load\n793F,220\n");
    let e = put(&mut s, fleet, "out", r#"schedule("LOM").finish()"#, true).unwrap_err();
    assert!(e.contains("this table has none of the levels LOM is scheduled by (Strip, Block, Seam)"), "{e}");
}

/// Drilled a shot at a time. B1's two seams and B2's U are one shot and B2's L its own, so the shot's words, B1+B2 on U+L,
/// say a leaf it hasn't: B2 L has its own drilling's date. At 1,000 m/h, the shot's 30,000 is 30 h and B2 L's 10 h.
#[test]
fn a_blast_over_several_blocks_and_seams_is_on_each_of_its_leaves_and_no_other() {
    let mut s = session();
    let t = import(&mut s, "Blocks", &format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t),Shot,Horizon\nS1,B1,U,10000,5000,S,1\nS1,B1,L,10000,5000,S,1\nS1,B2,U,10000,5000,S,1\nS1,B2,L,10000,5000,S,2\n"));
    levels(&mut s, t, &["Strip", "Block", "Seam"]);
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs,by\nDrill,{WASTE},0.5,no,blast unit\nWaste dig,{WASTE},1,yes,\nCoal dig,{COAL},2,yes,\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nDR1,Drill,1000\nEX1,Waste dig,1000\nLD1,Coal dig,500\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nDR1,Site\nEX1,Site\nLD1,Site\n");
    let deps = import(&mut s, "Dependencies", "rule,group,horizon\nprocess order,,\nblast unit,Shot,Horizon\n");
    s.run("schedule.new", json!({ "name": "LOM", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "dependencies": deps })).unwrap();
    run(&mut s, "LOM");
    let log = table(&s, named(&s, "LOM output"));
    let zd_core::ColumnValues::Text(blocks) = &log.column("Block").unwrap().values else { panic!() };
    assert!(blocks.iter().flatten().any(|b| b == "B1+B2"), "{blocks:?}");
    put(&mut s, t, "drilled", r#"schedule("LOM", process="Drill").finish()"#, true).unwrap();
    put(&mut s, t, "metres", r#"schedule("LOM", process="Drill").done()"#, false).unwrap();
    let drilled = leaves(&s, t, "drilled");
    assert_eq!(drilled[0], drilled[1]);
    assert_eq!(drilled[0], drilled[2]);
    assert_ne!(drilled[0], drilled[3], "{drilled:?}");
    // The shot's metres are its three leaves' together, so none of them alone; B2 L's are its own.
    assert_eq!(leaves(&s, t, "metres"), ["", "", "", "10000"]);
    assert_eq!(cells(&grid(&s, t, &[], &["metres"])).concat()[..1], ["40000"], "every leaf together has them all");
}

#[test]
fn what_cant_be_read_is_said_when_its_put_on_and_a_renamed_scenario_is_still_read() {
    let mut s = session();
    let t = mine(&mut s);
    run(&mut s, "LOM");
    let e = put(&mut s, t, "x", r#"schedule("LOW", process="Coal dig").finish()"#, true).unwrap_err();
    assert!(e.contains("can't read LOW's last run: the project has no scenario of that name (did you mean `LOM`?)"), "{e}");
    let e = put(&mut s, t, "x", r#"schedule("LOM", process="Coal dug").finish()"#, true).unwrap_err();
    assert!(e.contains("LOM has no process Coal dug (did you mean `Coal dig`?)"), "{e}");
    put(&mut s, t, "coal_out", r#"schedule("LOM", process="coal DIG").finish()"#, true).unwrap();
    let lom = named(&s, "LOM");
    s.run("object.rename", json!({ "object": lom, "name": "Base" })).unwrap();
    assert_eq!(leaves(&s, t, "coal_out")[3], "2027-01-03 02:00");
    s.run("object.delete", json!({ "object": lom })).unwrap();
    assert_eq!(grid(&s, t, &[], &["coal_out"]).said, ["coal_out: it reads the last run of LOM, a scenario since deleted"]);
}

/// Four columns in one step, as the form puts them on: one undo takes them off, and one wrong keeps them all off.
#[test]
fn several_columns_go_on_in_one_step() {
    let mut s = session();
    let t = mine(&mut s);
    run(&mut s, "LOM");
    let read = zd_commands::table_calc::scenarios_to_read(s.project());
    assert_eq!(read.iter().map(|r| (r.name.as_str(), r.run)).collect::<Vec<_>>(), [("LOM", Some(1)), ("Fast", None)]);
    assert_eq!(read[0].processes, [("Waste dig".to_string(), "m3".to_string()), ("Coal dig".to_string(), "t".to_string())]);
    assert_eq!(read[1].processes, read[0].processes, "the same units before its first run, from the fields they dig");
    let column = |name: &str, line: &str| json!({ "name": name, "script": line, "words": true, "rule": { "by": "from_inputs" } });
    let (start, finish) = (column("coal_start", r#"schedule("LOM", process="Coal dig").start()"#), column("coal_finish", r#"schedule("LOM", process="Coal dig").finish()"#));
    let wrong = column("digger", r#"schedule("LOM", process="Coal dug").unit()"#);
    let e = s.run("table.calculate", json!({ "table": t, "column": start, "also": [finish, wrong] })).unwrap_err().to_string();
    assert!(e.contains("digger: line"), "{e}");
    assert!(table(&s, t).calculated.is_empty());
    s.run("table.calculate", json!({ "table": t, "column": start, "also": [finish] })).unwrap();
    assert_eq!(table(&s, t).calculated.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["coal_start", "coal_finish"]);
    assert_eq!(leaves(&s, t, "coal_finish")[3], "2027-01-03 02:00");
    s.undo();
    assert!(table(&s, t).calculated.is_empty());
}

/// An AI asked for a calculated column is given the scenarios by name, with their processes and units.
#[test]
fn the_ai_brief_names_the_scenarios_and_their_processes() {
    let mut s = session();
    let t = mine(&mut s);
    let brief = |s: &Session, kind: &str| zd_commands::builtin::brief(s.project(), &serde_json::from_value(json!({ "kind": kind, "table": t })).unwrap()).unwrap();
    let b = brief(&s, "calculated");
    assert!(b.contains("- `LOM`, not run yet: `Waste dig` (m3), `Coal dig` (t)"), "{:?}", b.lines().filter(|l| l.contains("LOM") || l.contains("Scenarios")).collect::<Vec<_>>());
    run(&mut s, "LOM");
    assert!(brief(&s, "calculated").contains("- `LOM`: `Waste dig` (m3), `Coal dig` (t)"));
    assert!(!brief(&s, "table").contains("## Scenarios"), "a table script reads none");
}

/// The Objects table's solids: a solid of B1 U and one of no block.
#[test]
fn a_solid_has_its_blocks_dates_on_the_objects_table() {
    let mut s = session();
    mine(&mut s);
    let corners: Vec<[f64; 3]> = (0..8).map(|i| [500_000.0 + 10.0 * f64::from(i & 1), 7_500_000.0 + 10.0 * f64::from(i >> 1 & 1), 10.0 * f64::from(i >> 2 & 1)]).collect();
    let faces = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    for name in ["one", "two"] {
        s.run("solid.from_mesh", json!({ "name": name, "layer": "blocks", "vertices": corners, "triangles": faces })).unwrap();
    }
    let one = named(&s, "one");
    let cells: Vec<Value> = [("strip", "S1"), ("block", "B1"), ("seam", "U")].iter().map(|(a, v)| json!({ "object": one, "attribute": a, "value": v })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    s.run("table.calculate", json!({ "objects": true, "column": { "name": "coal_out", "script": r#"schedule("LOM", process="Coal dig").finish()"#, "words": true, "rule": { "by": "from_inputs" } } })).unwrap();
    let solids = zd_commands::objects_own::solids(s.project());
    let (_, said, runs) = zd_commands::objects_own::calculated_values(s.project(), &solids);
    assert!(said.is_empty() && runs.len() == 1 && runs[0].contains("LOM"), "not run yet, said once: {said:?} {runs:?}");
    run(&mut s, "LOM");
    let (values, said, runs) = zd_commands::objects_own::calculated_values(s.project(), &solids);
    assert!(said.is_empty() && runs.is_empty(), "{said:?} {runs:?}");
    let zd_core::ColumnValues::Text(out) = &values["coal_out"].values else { panic!("words") };
    let of = |name: &str| out[solids.iter().position(|&o| o == named(&s, name)).unwrap()].as_deref();
    assert_eq!((of("one"), of("two")), (Some("2027-01-01 20:00"), None));
}

/// A rate that reads a dug date has the run before's: run twice, the second says so, and it's not out of date after.
#[test]
fn a_rate_that_reads_its_own_scenarios_date_uses_the_run_before_and_says_which() {
    let mut s = session();
    let t = mine(&mut s);
    // Ten hours a block till a block's waste is known to start after noon on 1 January, then half the rate.
    put(&mut s, t, "dig_rate", "def formula(row, p):\n    began = schedule(\"LOM\", process=\"Waste dig\").start()\n    row.dig_rate = 500 if began and began > \"2027-01-01 12:00\" else 1000\n", false).unwrap();
    let rates = named(&s, "LOM rates");
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "rate"], "rows": [["EX1", "Waste dig", "dig_rate"], ["LD1", "Coal dig", "500"]] })).unwrap();
    let first = run(&mut s, "LOM");
    assert!(said(&first).contains("Its formulas read LOM's last run, and it hadn't been run yet"), "{}", said(&first));
    put(&mut s, t, "coal_out", r#"schedule("LOM", process="Coal dig").finish()"#, true).unwrap();
    assert_eq!(leaves(&s, t, "coal_out")[3], "2027-01-03 02:00");
    // B1 L began at 20 h and B2 L at 30 h, so each now takes 20 h: EX1 on B1 L 20 to 40, B2 L 40 to 60, its coal out at 70.
    let second = run(&mut s, "LOM");
    assert!(said(&second).contains("Its formulas read LOM's run 1, as it stood before this one"), "{}", said(&second));
    assert_eq!(leaves(&s, t, "coal_out")[3], "2027-01-03 22:00");
}

/// A large mine's 140,220 leaves with a run over every one: how long each column takes to work out.
#[test]
#[ignore = "timing: 140,220 rows; run with --release"]
fn timing_a_schedule_on_a_large_mine() {
    let n = 140_220;
    let mut csv = format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t)\n");
    for i in 0..n {
        csv.push_str(&format!("S{},B{},M{},10000,5000\n", i / 1_000, i / 10 % 100, i % 10));
    }
    let mut s = session();
    let t = import(&mut s, "Blocks", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nWaste dig,{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,100000\nLD1,Coal dig,50000\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    s.run("schedule.new", json!({ "name": "LOM", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let at = std::time::Instant::now();
    run(&mut s, "LOM");
    println!("the run: {} ms", at.elapsed().as_millis());
    for (name, line, words) in [
        ("plain", "row.Strip", true),
        ("coal_out", r#"schedule("LOM", process="Coal dig").finish()"#, true),
        ("digger", r#"schedule("LOM").unit()"#, true),
        ("coal_dug", r#"schedule("LOM", process="Coal dig").done()"#, false),
    ] {
        put(&mut s, t, name, line, words).unwrap();
        let at = std::time::Instant::now();
        let worked = leaves(&s, t, name);
        let one = at.elapsed().as_millis();
        assert!(worked.iter().all(|w| !w.is_empty()), "{name}");
        let at = std::time::Instant::now();
        let g = grid(&s, t, &["Strip"], &[name]);
        println!("{name}: {n} rows in {one} ms, {} strips in {} ms", g.rows.len() - 1, at.elapsed().as_millis());
    }
    assert_eq!(cells(&grid(&s, t, &[], &["coal_dug"]))[0][0], "701100000");
}
