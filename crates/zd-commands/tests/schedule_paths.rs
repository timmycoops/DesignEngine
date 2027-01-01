//! Paths by commands (decision 0133): a unit's path written whole, the planner's own sorts and groups saved, renamed and
//! deleted, and what the groups a unit stays in came to in a run. Every case is worked out by hand.

use serde_json::json;
use zd_commands::builtin::{PathTasksView, SortedBy, TriedOrder, schedule_line_fields, schedule_name_uses, schedule_path_tasks, schedule_path_words, schedule_paths, schedule_setup, schedule_split};
use zd_commands::{RunRecord, Session};
use zd_core::{Body, ColumnValues, ObjectId, Table};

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
    match &s.project().object(id).unwrap().body {
        Body::Table(t) => (**t).clone(),
        _ => panic!("not a table"),
    }
}

/// A part of a schedule, its cells as words, empty where a cell is or where it has no such column.
fn part(s: &Session, schedule: ObjectId, part: &str, column: &str) -> Vec<String> {
    let Body::Schedule(sc) = &s.project().object(schedule).unwrap().body else { panic!("not a schedule") };
    let id = sc.parts().into_iter().find(|(k, _)| *k == part).unwrap_or_else(|| panic!("no {part}")).1;
    words(&table(s, id), column)
}

fn words(t: &Table, column: &str) -> Vec<String> {
    match t.columns.iter().find(|c| c.name == column).map(|c| &c.values) {
        Some(ColumnValues::Text(w)) => w.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        Some(ColumnValues::Number(x)) => x.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
        None => vec![String::new(); t.rows()],
    }
}

/// Strips S1 to S`strips` of blocks B1 to B`blocks`, seams U over L, 10,000 BCM of waste and 5,000 t of coal a leaf, with
/// a column more where given. EX1 (class PC) digs waste at 1,000 BCM/h and LD1 coal at 500 t/h, ten hours a task, round
/// the clock from 1 January 2027, on a schedule Base with these dependencies.
fn pit(s: &mut Session, strips: usize, blocks: usize, more: Option<(&str, &dyn Fn(usize) -> String)>, deps: &str) -> ObjectId {
    let mut csv = String::from("Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t)");
    csv.push_str(&more.map(|(n, _)| format!(",{n}\n")).unwrap_or("\n".into()));
    let mut leaf = 0;
    for i in 1..=strips {
        for j in 1..=blocks {
            for seam in ["U", "L"] {
                csv.push_str(&format!("S{i},B{j},{seam},10000,5000{}\n", more.map(|(_, of)| format!(",{}", of(leaf))).unwrap_or_default()));
                leaf += 1;
            }
        }
    }
    let t = import(s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let processes = import(s, "Processes", "process,field,order,digs\nWaste dig,Scheduled\\Waste\\volume,1,yes\nCoal dig,Scheduled\\Coal\\tonnes,2,yes\n");
    let rates = import(s, "Rates", "unit,process,where,rate\nEX1,Waste dig,,1000\nLD1,Coal dig,,500\n");
    let equipment = import(s, "Equipment", "unit,class,calendar\nEX1,PC,Site\nLD1,,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let deps = import(s, "Dependencies", deps);
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "dependencies": deps, "start": "2027-01-01" })).unwrap();
    named(s, "Base")
}

/// What a unit dug in a run, in order: each task's strip, block and seam.
fn dug(s: &Session, unit: &str) -> Vec<String> {
    let out = table(s, named(s, "Base output"));
    let col = |c: &str| words(&out, c);
    let (who, start, strip, block, seam) = (col("Unit"), col("Start"), col("Strip"), col("Block"), col("Seam"));
    let mut rows: Vec<usize> = (0..out.rows()).filter(|&r| who[r] == unit).collect();
    rows.sort_by(|&a, &b| start[a].cmp(&start[b]));
    rows.into_iter().map(|r| format!("{} {} {}", strip[r], block[r], seam[r])).collect()
}

fn run(s: &mut Session, id: ObjectId) -> RunRecord {
    s.run("schedule.run", json!({ "schedule": id })).unwrap()
}

/// EX1 waits for LD1 to take the coal off each L, so with nothing said it goes to S2 while it waits: S1 U, S2 U, S1 L,
/// S2 L, no hour lost. Told to stay in each strip it digs S1 U from 0 to 10 h, waits for the coal from 10 to 20, digs S1 L
/// to 30, then S2 the same: 20 h waited, twice, the first of 10 h in S1 from 10:00. The path says so beside its line, and
/// the output has the strip and the label of each task it dug, and neither column for a path that says neither.
#[test]
fn a_unit_told_to_stay_waits_and_the_run_the_output_and_the_path_say_so() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\nprocess order\ndown the stack\n");
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig" }] })).unwrap();
    let r = run(&mut s, id);
    assert_eq!(dug(&s, "EX1"), ["S1 B1 U", "S2 B1 U", "S1 B1 L", "S2 B1 L"]);
    assert!(!r.messages.iter().any(|m| m.contains("waited")), "{:?}", r.messages);
    let out = table(&s, named(&s, "Base output"));
    assert!(!out.columns.iter().any(|c| c.name == "Path group" || c.name == "Path label"));

    s.run("schedule.set_path", json!({ "schedule": id, "unit": "ex1", "lines": [{ "process": "Waste dig", "group": "strip", "stay": "yes", "label": "Main" }] })).unwrap();
    let r = run(&mut s, id);
    assert_eq!(dug(&s, "EX1"), ["S1 B1 U", "S1 B1 L", "S2 B1 U", "S2 B1 L"]);
    let said = r.messages.join("\n");
    assert!(said.contains("EX1: waited 20 clock hours in the groups it stays in, 2 times, longest 10 h in S1 from 2027-01-01 10:00"), "{said}");
    let out = table(&s, named(&s, "Base output"));
    let (who, group, label, strip) = (words(&out, "Unit"), words(&out, "Path group"), words(&out, "Path label"), words(&out, "Strip"));
    for r in 0..out.rows() {
        let hand = if who[r] == "EX1" { (strip[r].as_str(), "Main") } else { ("", "") };
        assert_eq!((group[r].as_str(), label[r].as_str()), hand);
    }
    let view = schedule_paths(s.setups(), s.project(), id).unwrap();
    let line = &view.lines[0];
    assert_eq!((line.group.as_str(), line.groups, line.first_groups.clone()), ("strip", 2, vec!["S1".to_string(), "S2".into()]));
    assert_eq!(line.stays.iter().map(|w| (w.row, w.unit.as_str(), w.waited, w.left.len(), w.broken.len())).collect::<Vec<_>>(), [(1, "EX1", 20.0, 0, 0)]);

    // Six hours at most: it leaves S1 at 16 h with its L not dug, and the run names the strip.
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "group": "strip", "stay": "6 h" }] })).unwrap();
    let r = run(&mut s, id);
    assert!(r.messages.join("\n").contains("left before mined out: S1"), "{:?}", r.messages);
}

/// The planner's own sort and grouping, eight leaves with ash 8, 7, none, 5 on S1 and 4, 3, 2, 1 on S2, every task ready
/// from the start. Quality is Poor over 5, Good under 4, the rest Middle; the sort Mine goes Quality as its rows are
/// written, then ash up: 7 8, 1 2 3, 4 5 and the one with none. Walked down it's the other way round, the one with none
/// still last of its group.
#[test]
fn a_path_goes_by_the_planner_s_own_sort_and_groups() {
    let mut s = session();
    let ash = |i: usize| ["8", "7", "", "5", "4", "3", "2", "1"][i].to_string();
    let id = pit(&mut s, 2, 2, Some(("ash", &ash)), "rule\nprocess order\n");
    let r = s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Quality", "rows": [{ "group": "Poor", "how": "range", "value": "ash: >5" }, { "group": "Good", "how": "range", "value": "ash: <4" }, { "group": "Middle", "how": "range" }] })).unwrap();
    assert_eq!(r.messages[0], "Base: made the grouping Quality, 3 rows");
    let r = s.run("schedule.save_sort", json!({ "schedule": id, "name": "Mine", "by": "Quality, ash ↑" })).unwrap();
    assert_eq!(r.messages[0], "Base: made the sort Mine, by Quality, ash ↑");
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "order": "Mine", "group": "Quality", "stay": "yes" }] })).unwrap();
    run(&mut s, id);
    assert_eq!(dug(&s, "EX1"), ["S1 B1 L", "S1 B1 U", "S2 B2 L", "S2 B2 U", "S2 B1 L", "S2 B1 U", "S1 B2 L", "S1 B2 U"]);
    let view = schedule_paths(s.setups(), s.project(), id).unwrap();
    assert_eq!(view.lines[0].order, ["Mine"], "the line says the sort's name, not what it goes by");
    assert_eq!(view.lines[0].first_groups, ["Poor", "Good", "Middle"]);

    s.run("schedule.save_sort", json!({ "schedule": id, "name": "Mine", "by": "ash down" })).unwrap();
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "order": "Mine" }] })).unwrap();
    run(&mut s, id);
    assert_eq!(dug(&s, "EX1"), ["S1 B1 U", "S1 B1 L", "S1 B2 L", "S2 B1 U", "S2 B1 L", "S2 B2 U", "S2 B2 L", "S1 B2 U"]);
}

/// Three blocks in a row 100 m apart, all ready: picking the nearest, EX1 goes B1, B2, B3. B3's solid moved to 90 m the
/// other side of B1 it goes B1, B3, B2, and the tasks aren't made again to find that out. With no solid it's refused.
#[test]
fn the_nearest_block_follows_its_solid() {
    let mut s = session();
    let id = pit(&mut s, 1, 3, None, "rule\nprocess order\n");
    let line = json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "place": "seam: U", "pick": "nearest" }, { "process": "Waste dig" }] });
    s.run("schedule.set_path", line).unwrap();
    let e = s.run("schedule.run", json!({ "schedule": id })).unwrap_err().to_string();
    assert!(e.contains("pick nearest needs the blocks' places in plan, and none of the table's blocks has a solid in the project"), "{e}");
    for j in 1..=3 {
        let x = 100.0 * (j - 1) as f64;
        block(&mut s, &format!("B{j}"), x);
    }
    run(&mut s, id);
    assert_eq!(dug(&s, "EX1")[..3], ["S1 B1 U", "S1 B2 U", "S1 B3 U"]);
    let made = s.setups().made();
    let b3 = named(&s, "S1 B3");
    s.run("object.transform", json!({ "objects": [b3], "transform": { "kind": "move", "by": [-290.0, 0.0, 0.0] } })).unwrap();
    run(&mut s, id);
    assert_eq!(dug(&s, "EX1")[..3], ["S1 B1 U", "S1 B3 U", "S1 B2 U"]);
    assert_eq!(s.setups().made(), made, "a block moved makes no task again");
}

/// Block `name` of strip S1's seam U, a box 100 by 50 by 10 m from `x`.
fn block(s: &mut Session, name: &str, x: f64) {
    let vertices: Vec<[f64; 3]> = (0..8).map(|i| [if i & 1 == 1 { x + 100.0 } else { x }, if i >> 1 & 1 == 1 { 50.0 } else { 0.0 }, if i >> 2 & 1 == 1 { 10.0 } else { 0.0 }]).collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = s.run("solid.from_mesh", json!({ "name": format!("S1 {name}"), "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap().outputs[0].id;
    let cells: Vec<_> = [("Strip", "S1"), ("Block", name), ("Seam", "U")].iter().map(|(k, v)| json!({ "object": id, "attribute": k, "value": v })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
}

/// A unit's path written whole stands where its lines stood, and every other unit's is as it was; a column of the
/// planner's own is kept where the line gives it; a note goes with its line; lines with no number count on from the one
/// before. One undo puts the old path back. No lines takes the path away. A name that's no column is refused.
#[test]
fn a_unit_s_path_is_written_whole() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\nprocess order\n");
    let set = |s: &mut Session, unit: &str, lines: serde_json::Value| s.run("schedule.set_path", json!({ "schedule": id, "unit": unit, "lines": lines }));
    set(&mut s, "EX1", json!([{ "process": "Waste dig", "place": "strip: S1" }, { "process": "Waste dig" }])).unwrap();
    set(&mut s, "LD1", json!([{ "process": "Coal dig" }])).unwrap();
    let col = |s: &Session, c: &str| part(s, id, "paths", c);
    assert_eq!((col(&s, "unit"), col(&s, "line")), (vec!["EX1".into(), "EX1".into(), "LD1".into()], vec!["1".into(), "2".into(), "1".to_string()]));

    let lines = json!([{ "process": "Waste dig", "place": "strip: S2", "note": "South first", "line": "1" }, { "process": "Waste dig", "place": "strip: S1", "line": "1", "leave_out": "S1/B1/L" }, { "process": "Waste dig", "group": "strip", "stay": "2 days" }]);
    let r = set(&mut s, "EX1", lines).unwrap();
    assert_eq!(r.messages[0], "Base paths: EX1's path written, 3 lines in place of 2");
    assert_eq!(col(&s, "unit"), ["EX1", "EX1", "EX1", "LD1"]);
    assert_eq!(col(&s, "line"), ["1", "1", "2", "1"]);
    assert_eq!(col(&s, "note"), ["South first", "", "", ""]);
    assert_eq!((col(&s, "stay"), col(&s, "leave out")), (vec!["".into(), "".into(), "2 days".into(), "".into()], vec!["".into(), "S1/B1/L".into(), "".into(), "".to_string()]));
    s.undo().unwrap();
    assert_eq!((col(&s, "unit"), col(&s, "place")), (vec!["EX1".into(), "EX1".into(), "LD1".into()], vec!["strip: S1".into(), "".into(), "".to_string()]));

    let e = set(&mut s, "EX1", json!([{ "process": "Waste dig" }, { "proces": "Waste dig" }])).unwrap_err().to_string();
    assert!(e.contains("EX1's line 2: proces isn't a column of the paths"), "{e}");
    let r = set(&mut s, "EX1", json!([])).unwrap();
    assert_eq!(r.messages[0], "Base paths: EX1 has no path now: its 2 lines taken away");
    assert_eq!(col(&s, "unit"), ["LD1"]);
}

/// A note under a unit's last line is kept on a row of its own with the unit and the next line's number, as the pad writes
/// it, and says nothing to dig: the path's one line has every task (2 strips of 2 seams), and the schedule runs. The
/// table's words read whatever the check says: S1 and S2, B1, U and L, and the two blocks.
#[test]
fn a_note_after_a_path_s_last_line_digs_nothing() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\nprocess order\n");
    let set = |s: &mut Session, lines: serde_json::Value| s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": lines })).unwrap();
    set(&mut s, json!([{ "process": "Waste dig", "note": "All of it" }, { "note": "Then the ramp\nask the surveyor" }]));
    assert_eq!((part(&s, id, "paths", "line"), part(&s, id, "paths", "note")), (vec!["1".into(), "2".into()], vec!["All of it".into(), "Then the ramp\nask the surveyor".to_string()]));
    let view = schedule_paths(s.setups(), s.project(), id).unwrap();
    assert_eq!(view.lines.iter().map(|l| (l.row, l.tasks)).collect::<Vec<_>>(), [(1, 4)]);
    run(&mut s, id);
    assert_eq!(dug(&s, "EX1").len(), 4);

    set(&mut s, json!([{ "process": "Haul" }]));
    assert!(schedule_paths(s.setups(), s.project(), id).unwrap_err().contains("\"Haul\" isn't a process"));
    let w = schedule_path_words(s.project(), id).unwrap();
    assert_eq!(w.levels, ["Strip", "Block", "Seam"]);
    assert_eq!(w.words, [vec!["S1", "S2"], vec!["B1"], vec!["U", "L"]]);
    assert_eq!(w.blocks, [vec![0, 0], vec![1, 0]]);
}

/// What a line can be filtered by, worked by hand: strips S1 and S2 of two blocks, seams U and L, waste 10,000 BCM
/// everywhere, `ash` 8 to 1 down the table with the third blank. The waste is the same on every task, so it isn't
/// offered, nor is a level. The values are only those of the line's own tasks, low first, exact: strip S2 under 4 has
/// three, 1, 2 and 3.
#[test]
fn a_line_is_filtered_by_the_fields_its_tasks_differ_in() {
    let mut s = session();
    let ash = |i: usize| ["8", "7", "", "5", "4", "3", "2", "1"][i].to_string();
    let id = pit(&mut s, 2, 2, Some(("ash", &ash)), "rule\nprocess order\n");
    let rows = json!([{ "group": "Poor", "how": "range", "value": "ash: >4" }, { "group": "Good", "how": "range" }]);
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Quality", "rows": rows })).unwrap();
    let ask = |place: &str, field: Option<&str>| schedule_line_fields(s.setups(), s.project(), id, "waste DIG", place, field).unwrap();
    let all = ask("", Some("ASH"));
    assert_eq!((all.tasks, all.values.clone()), (8, vec![1.0, 2.0, 3.0, 4.0, 5.0, 7.0, 8.0]), "the blank has no value");
    assert_eq!(all.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["ash", "Quality"]);
    assert_eq!(all.fields[0].range, Some([1.0, 8.0]));
    assert_eq!(all.fields[1].words, [("Poor".to_string(), 3), ("Good".to_string(), 5)]);

    let some = ask("strip: S2; ash: <4", Some("ash"));
    assert_eq!((some.tasks, some.fields.len(), some.values.clone()), (3, 1, vec![1.0, 2.0, 3.0]), "all three are Good");
    assert!(schedule_line_fields(s.setups(), s.project(), id, "Haul", "", None).unwrap_err().contains("has no process Haul"));
}

/// A calculated column is offered to a filter as its formula has it now: kept between one choice and the next, and worked
/// out again once the parameter it reads or its own formula changes. By hand: S1 costs 10 and S2 20, then 30 and 20, then
/// twice that.
#[test]
fn a_calculated_field_offered_to_a_filter_follows_its_parameter_and_its_formula() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\nprocess order\n");
    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
    let table = sc.table.unwrap();
    let range = |s: &Session| schedule_line_fields(s.setups(), s.project(), id, "Waste dig", "", None).unwrap().fields.iter().find(|f| f.name == "cost").and_then(|f| f.range);
    let costs = s.run("parameters.save", json!({ "name": "Costs", "csv": "when strip,cost\nS1,10\nS2,20\n" })).unwrap().outputs[0].id;
    let formula = |s: &mut Session, by: &str| {
        let script = format!("def formula(row):\n    row.cost = {by} * lookup(\"Costs\", \"cost\", strip=row.Strip)\n");
        s.run("table.calculate", json!({ "table": table, "column": { "name": "cost", "script": script, "rule": { "by": "sum" } } })).unwrap();
    };
    formula(&mut s, "1");
    assert_eq!((range(&s), range(&s)), (Some([10.0, 20.0]), Some([10.0, 20.0])));
    s.run("parameters.save", json!({ "table": costs, "name": "Costs", "csv": "when strip,cost\nS1,30\nS2,20\n" })).unwrap();
    assert_eq!(range(&s), Some([20.0, 30.0]), "the parameter changed");
    formula(&mut s, "2");
    assert_eq!(range(&s), Some([40.0, 60.0]), "the formula changed");
    s.undo().unwrap();
    assert_eq!(range(&s), Some([20.0, 30.0]), "and undone");
}

/// A table whose own formula reads a parameter table: that table changed after a run, the dates are said to be of the one
/// before, though neither the scheduled table nor a path has another revision; undone, they're this one's.
#[test]
fn a_parameter_the_table_s_formulas_read_puts_the_dates_out_of_date() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\nprocess order\n");
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig" }] })).unwrap();
    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
    let table = sc.table.unwrap();
    let costs = s.run("parameters.save", json!({ "name": "Costs", "csv": "when strip,cost\nS1,10\nS2,20\n" })).unwrap().outputs[0].id;
    let script = "def formula(row):\n    row.cost = lookup(\"Costs\", \"cost\", strip=row.Strip)\n";
    s.run("table.calculate", json!({ "table": table, "column": { "name": "cost", "script": script, "rule": { "by": "sum" } } })).unwrap();
    run(&mut s, id);
    assert_eq!(listed(&s, id, "EX1", None, None).stale, None);
    s.run("parameters.save", json!({ "table": costs, "name": "Costs", "csv": "when strip,cost\nS1,30\nS2,20\n" })).unwrap();
    assert_eq!(listed(&s, id, "EX1", None, None).stale.as_deref(), Some("Costs has changed since"));
    s.undo().unwrap();
    assert_eq!(listed(&s, id, "EX1", None, None).stale, None);
}

/// A line in groups by a value, split into a line a strip, walks the strips as it did: S2's ash is the higher, so ash
/// down goes S2 then S1.
#[test]
fn a_line_grouped_by_a_value_is_split_in_the_order_it_walked() {
    let mut s = session();
    let ash = |i: usize| ["1", "2", "3", "4"][i].to_string();
    let id = pit(&mut s, 2, 1, Some(("ash", &ash)), "rule\nprocess order\n");
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "group": "strip", "order": "ash down" }] })).unwrap();
    s.run("schedule.split_path_line", json!({ "schedule": id, "row": 1 })).unwrap();
    assert_eq!(part(&s, id, "paths", "place"), ["strip: S2", "strip: S1"]);
}

/// A grouping renamed is followed by everything that names it, in one undo: a path line's place, order and group, the
/// sort that goes by it, a rate's where, two rules and another grouping made on it, and the parameter table a lag is read
/// from. The run comes to the same dates. Deleting one in use is refused saying where, and so are a name taken and one
/// a path line would misread.
#[test]
fn a_grouping_renamed_is_followed_everywhere_and_one_in_use_is_not_deleted() {
    let mut s = session();
    let id = pit(&mut s, 4, 2, None, "rule,where,within,lag\nprocess order,,,\nacross strips,Area: North,\"Area, any\",Area settings > lag_days\n");
    s.run("parameters.save", json!({ "name": "Area settings", "csv": "when Area,lag_days (days)\nNorth,2\nSouth,4\n" })).unwrap();
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Area", "rows": [{ "group": "North", "how": "range", "value": "strip: S1-S2" }, { "group": "South", "how": "range" }] })).unwrap();
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Stage", "rows": [{ "group": "One", "how": "range", "value": "Area: North; block: B1" }, { "group": "Two", "how": "range" }] })).unwrap();
    s.run("schedule.save_sort", json!({ "schedule": id, "name": "Back", "by": "Area down, strip" })).unwrap();
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "place": "area: North; block: B1", "order": "Back" }, { "process": "Waste dig", "order": "Area ↓, strip", "group": "Strip / Area" }] })).unwrap();
    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
    let rates = sc.rates.unwrap();
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "where", "rate"], "rows": [["EX1", "Waste dig", "Area: North", "1000"], ["EX1", "Waste dig", "", "900"], ["LD1", "Coal dig", "", "500"]] })).unwrap();
    let check = schedule_setup(s.project(), id).unwrap();
    assert!(check.ready, "{:?}", check.check);
    run(&mut s, id);
    let before = dug(&s, "EX1");

    let e = s.run("schedule.delete_grouping", json!({ "schedule": id, "name": "Area" })).unwrap_err().to_string();
    assert!(e.contains("Area is in use, so it isn't deleted: EX1's line 1, EX1's line 2, the sort Back, rates row 1, the rule across strips (dependencies row 2) and 2 more"), "{e}");
    let rename = |to: &str| json!({ "schedule": id, "was": "area", "name": to });
    for (to, why) in [("Stage", "Base has a grouping named Stage already"), ("back", "Base has a sort named back already"), ("Seam", "Seam is a level or a field of the table already"), ("A, B", "can't be a name"), ("Dig down", "reads as a way round")] {
        let e = s.run("schedule.save_grouping", rename(to)).unwrap_err().to_string();
        assert!(e.contains(why), "{to}: {e}");
    }

    let r = s.run("schedule.save_grouping", rename("Zone")).unwrap();
    assert_eq!(r.messages[0], "Base: the grouping Area is now Zone, 2 rows, and the 9 places that name it");
    let all = |s: &Session| {
        let of = |p: &str, c: &str| part(s, id, p, c);
        let Body::ParameterTable(t) = &s.project().object(named(s, "Area settings")).unwrap().body else { unreachable!() };
        let filters: Vec<String> = t.filters.iter().cloned().chain(t.rows.iter().flat_map(|r| r.when.keys().cloned())).collect();
        vec![of("paths", "place"), of("paths", "order"), of("paths", "group"), of("sorts", "by"), of("rates", "where"), of("dependencies", "where"), of("dependencies", "within"), of("groups", "grouping"), of("groups", "value"), filters]
    };
    let hand: Vec<Vec<&str>> = vec![
        vec!["Zone: North; block: B1", ""],
        vec!["Back", "Zone ↓, strip"],
        vec!["", "Strip / Zone"],
        vec!["Zone down, strip"],
        vec!["Zone: North", "", ""],
        vec!["", "Zone: North"],
        vec!["", "Zone, any"],
        vec!["Zone", "Zone", "Stage", "Stage"],
        vec!["strip: S1-S2", "", "Zone: North; block: B1", ""],
        vec!["Zone", "Zone", "Zone"],
    ];
    assert_eq!(all(&s), hand);
    let check = schedule_setup(s.project(), id).unwrap();
    assert!(check.ready, "{:?}", check.check);
    run(&mut s, id);
    assert_eq!(dug(&s, "EX1"), before, "the same schedule by another name");
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(all(&s).concat().iter().filter(|w| w.contains("Zone")).count(), 0, "one undo puts every place back");

    // A copy of the scenario reads the same parameter table with its own Area: renamed here, that one's lag would find
    // no filter, so it's refused naming the copy.
    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();
    let e = s.run("schedule.save_grouping", rename("Zone")).unwrap_err().to_string();
    assert!(e.contains("Area settings filters by Area, and Wet reads it too with its own Area"), "{e}");
}

/// A sort renamed is followed by the lines that name it, its way round kept; one in use isn't deleted, one that isn't is.
/// One that goes by nothing the table has is refused. A sort copied with its scenario is the copy's own.
#[test]
fn a_sort_is_renamed_copied_and_deleted_with_its_scenario() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\nprocess order\n");
    let save = |s: &mut Session, p: serde_json::Value| s.run("schedule.save_sort", p);
    for (by, why) in [("cv down", "Rich goes by cv, which isn't a level or a field of the table, or a grouping"), (" , ", "Rich says nothing to go by")] {
        let e = save(&mut s, json!({ "schedule": id, "name": "Rich", "by": by })).unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
    }
    save(&mut s, json!({ "schedule": id, "name": "Rich", "by": "Scheduled\\Waste\\volume / Scheduled\\Coal\\tonnes down, strip" })).unwrap();
    let e = save(&mut s, json!({ "schedule": id, "name": "Both", "by": "rich, block" })).unwrap_err().to_string();
    assert!(e.contains("Both can't go by rich, a sort itself"), "{e}");
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "order": "Rich ↓, block" }] })).unwrap();
    let e = s.run("schedule.delete_sort", json!({ "schedule": id, "name": "Rich" })).unwrap_err().to_string();
    assert!(e.contains("Rich is in use, so it isn't deleted: EX1's line 1"), "{e}");

    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();
    let wet = named(&s, "Wet");
    let r = save(&mut s, json!({ "schedule": id, "name": "Best first", "was": "Rich" })).unwrap();
    assert!(r.messages[0].ends_with(", and the one place that names it"), "{}", r.messages[0]);
    assert_eq!((part(&s, id, "paths", "order"), part(&s, id, "sorts", "sort")), (vec!["Best first ↓, block".to_string()], vec!["Best first".to_string()]));
    assert_eq!((part(&s, wet, "paths", "order"), part(&s, wet, "sorts", "sort")), (vec!["Rich ↓, block".to_string()], vec!["Rich".to_string()]), "the copy has its own");

    // Saved and opened again, the sort and the line naming it are as they were, nothing converted.
    let dir = std::env::temp_dir().join(format!("zd-sorts-{}-{}", std::process::id(), zd_core::RunId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Pit.zdp");
    s.save(&path).unwrap();
    let opened = Session::open(&path).unwrap();
    assert!(opened.converted().is_empty(), "{:?}", opened.converted());
    assert_eq!((part(&opened, id, "sorts", "sort"), part(&opened, id, "paths", "order")), (vec!["Best first".to_string()], vec!["Best first ↓, block".to_string()]));
    drop(opened);
    let _ = std::fs::remove_dir_all(&dir);

    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig" }] })).unwrap();
    s.run("schedule.delete_sort", json!({ "schedule": id, "name": "best first" })).unwrap();
    assert!(part(&s, id, "sorts", "sort").is_empty());
    let e = s.run("schedule.delete_sort", json!({ "schedule": id, "name": "Best first" })).unwrap_err().to_string();
    assert!(e.contains("Base has no sort named Best first"), "{e}");
}

/// A line's words stay words whatever was there first: a label 7, then North; a stay left empty, then yes; by the
/// command that writes a path, and by the table's rows written whole.
#[test]
fn a_column_of_words_takes_words_after_a_number() {
    let mut s = session();
    let id = pit(&mut s, 2, 2, None, "rule\nprocess order\ndown the stack\nalong the strip\n");
    let line = |label: &str| json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "group": "strip", "label": label }] });
    s.run("schedule.set_path", line("7")).unwrap();
    s.run("schedule.set_path", line("North")).unwrap();
    assert_eq!(part(&s, id, "paths", "label"), ["North"]);
    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
    let paths = sc.paths.unwrap();
    let columns: Vec<String> = table(&s, paths).columns.iter().map(|c| c.name.clone()).filter(|c| c != zd_core::INPUT_COLUMN && c != "stay").chain(["stay".to_string()]).collect();
    let row = |stay: &str| vec![columns.iter().map(|c| match c.as_str() { "unit" => "EX1", "line" => "1", "process" => "Waste dig", "group" => "strip", "stay" => stay, _ => "" }.to_string()).collect::<Vec<_>>()];
    s.run("table.set_rows", json!({ "table": paths, "columns": columns, "rows": row("") })).unwrap();
    s.run("table.set_rows", json!({ "table": paths, "columns": columns, "rows": row("yes") })).unwrap();
    assert_eq!(part(&s, id, "paths", "stay"), ["yes"]);
}

fn listed(s: &Session, id: ObjectId, unit: &str, row: Option<usize>, tried: Option<&str>) -> PathTasksView {
    let tried = tried.map(|order| TriedOrder { process: "Waste dig".into(), order: order.into() });
    schedule_path_tasks(s.setups(), s.project(), id, unit, row, tried.as_ref(), 100).unwrap()
}

fn places(v: &PathTasksView) -> Vec<String> {
    v.rows.iter().map(|r| r.words.join(" ")).collect()
}

/// A line written out, the planner's sort and grouping of `a_path_goes_by_the_planner_s_own_sort_and_groups`: sorted by
/// Mine it goes 7 8, 1 2 3, 4 5 and the one with none, in runs a strip (S1, S2, S1), each task with its group and its ash.
/// A sort not saved yet says the same before it is, on the line it's tried on and with no line at all. Grouped by Quality,
/// the runs are Poor, Good and Middle, and a sort tried there goes within each, the
/// groups in the order it meets them. The split counts 2 over 5, 3 under 4 and
/// 3 in neither. Cut short, the whole is still counted.
#[test]
fn a_line_is_written_out_in_order_and_a_sort_is_seen_before_it_s_saved() {
    let mut s = session();
    let ash = |i: usize| ["8", "7", "", "5", "4", "3", "2", "1"][i].to_string();
    let id = pit(&mut s, 2, 2, Some(("ash", &ash)), "rule\nprocess order\n");
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig" }] })).unwrap();
    let split = |s: &Session, places: &[&str]| schedule_split(s.setups(), s.project(), id, "waste dig", &places.iter().map(|p| p.to_string()).collect::<Vec<_>>());
    assert_eq!(split(&s, &["ash: >5", "ash: <4", ""]).unwrap(), (vec![2, 3, 3], 0));
    assert_eq!(split(&s, &["ash: >5", "ash: <4"]).unwrap(), (vec![2, 3], 3));
    assert!(split(&s, &["ash: >5", "nonsense"]).unwrap_err().starts_with("group 2: "));

    let rows = json!([{ "group": "Poor", "how": "range", "value": "ash: >5" }, { "group": "Good", "how": "range", "value": "ash: <4" }, { "group": "Middle", "how": "range" }]);
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Quality", "rows": rows })).unwrap();
    let order = ["S1 B1 L", "S1 B1 U", "S2 B2 L", "S2 B2 U", "S2 B1 L", "S2 B1 U", "S1 B2 L", "S1 B2 U"];
    let tried = listed(&s, id, "ex1", Some(1), Some("Quality, ash ↑"));
    assert_eq!(places(&tried), order);
    assert_eq!(listed(&s, id, "EX1", None, Some("Quality, ash ↑")), tried, "with no line, all of the process's tasks");
    s.run("schedule.save_sort", json!({ "schedule": id, "name": "Mine", "by": "Quality, ash ↑" })).unwrap();
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "order": "Mine" }] })).unwrap();
    let mine = listed(&s, id, "EX1", Some(1), None);
    assert_eq!(mine, tried, "saved, the line is what was seen");
    assert_eq!(mine.by.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["Quality", "ash"]);
    assert_eq!(mine.rows[0].by, [SortedBy::Word("Poor".into()), SortedBy::Number(7.0)]);
    assert_eq!(mine.rows[7].by, [SortedBy::Word("Middle".into()), SortedBy::Nothing]);
    assert_eq!(mine.runs.iter().map(|r| (r.name.as_str(), r.start, r.tasks)).collect::<Vec<_>>(), [("S1", 0, 2), ("S2", 2, 4), ("S1", 6, 2)]);
    assert_eq!((mine.tasks, mine.quantity, mine.hours, mine.unit.as_str(), mine.ran), (8, 80_000.0, 80.0, "m3", false));
    let short = schedule_path_tasks(s.setups(), s.project(), id, "EX1", Some(1), None, 3).unwrap();
    assert_eq!((short.rows.len(), short.tasks, short.runs.len()), (3, 8, 3));

    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "place": "strip: S2" }, { "process": "Waste dig", "group": "Quality" }] })).unwrap();
    let rest = listed(&s, id, "EX1", Some(2), None);
    assert_eq!(rest.runs.iter().map(|r| (r.name.as_str(), r.line, r.tasks)).collect::<Vec<_>>(), [("Poor", 2.0, 2), ("Middle", 2.0, 2)], "line 1 has S2, and with it every Good");
    assert_eq!(places(&listed(&s, id, "EX1", Some(2), Some("ash ↑"))), ["S1 B2 L", "S1 B2 U", "S1 B1 L", "S1 B1 U"], "it meets 5 first, so Middle is dug before 7 and 8, its blank with it");
    let whole = listed(&s, id, "EX1", None, None);
    assert_eq!(whole.rows.iter().map(|r| r.line).collect::<Vec<_>>(), [1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0]);
    let e = schedule_path_tasks(s.setups(), s.project(), id, "EX1", Some(1), Some(&TriedOrder { process: "Waste dig".into(), order: "sulphur ↑".into() }), 9).unwrap_err();
    assert!(e.starts_with("order names sulphur, which isn't a level of the table"), "{e}");
}

/// The dates a line was dug, from the run worked by hand in `a_unit_told_to_stay_waits_…`: EX1 stays in each strip, so it
/// digs S1 U from 0 to 10 h, waits for the coal, S1 L from 20 to 30, S2 U to 40 and S2 L from 50 to 60. S1 is dug from 1
/// January 00:00 to 2 January 06:00. The dates are this path's while the path is the one that ran: a label or a note
/// leaves them, another order or a line of another unit's doesn't, and says whose; an undo puts them back; the table
/// changed is said too. A task the run didn't dig has no date.
#[test]
fn each_task_has_the_date_it_was_dug_until_a_path_changes() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\nprocess order\ndown the stack\n");
    let path = |s: &mut Session, unit: &str, line: serde_json::Value| s.run("schedule.set_path", json!({ "schedule": id, "unit": unit, "lines": [line] })).unwrap();
    path(&mut s, "EX1", json!({ "process": "Waste dig", "group": "strip", "stay": "yes" }));
    let before = listed(&s, id, "EX1", Some(1), None);
    assert!(!before.ran && before.rows.iter().all(|r| r.dug.is_none()));
    run(&mut s, id);
    let dates = |v: &PathTasksView| v.rows.iter().map(|r| r.dug.as_ref().map(|d| format!("{} {} to {}", d.unit, d.start, d.finish)).unwrap_or_default()).collect::<Vec<_>>();
    let ran = listed(&s, id, "EX1", Some(1), None);
    assert_eq!(places(&ran), ["S1 B1 U", "S1 B1 L", "S2 B1 U", "S2 B1 L"]);
    assert_eq!(dates(&ran), ["EX1 2027-01-01 00:00 to 2027-01-01 10:00", "EX1 2027-01-01 20:00 to 2027-01-02 06:00", "EX1 2027-01-02 06:00 to 2027-01-02 16:00", "EX1 2027-01-03 02:00 to 2027-01-03 12:00"]);
    assert_eq!((ran.ran, ran.dug, ran.stale.clone()), (true, 4, None));
    assert_eq!(ran.runs.iter().map(|r| (r.name.as_str(), r.dug, r.from.as_str(), r.to.as_str())).collect::<Vec<_>>(), [("S1", 2, "2027-01-01 00:00", "2027-01-02 06:00"), ("S2", 2, "2027-01-02 06:00", "2027-01-03 12:00")]);

    path(&mut s, "EX1", json!({ "process": "Waste dig", "group": "strip", "stay": "yes", "label": "Main", "note": "All of it" }));
    assert_eq!(listed(&s, id, "EX1", None, None).stale, None, "a label digs nothing else");
    path(&mut s, "EX1", json!({ "process": "Waste dig", "group": "strip", "stay": "yes", "order": "strip down" }));
    let turned = listed(&s, id, "EX1", Some(1), None);
    assert_eq!(turned.stale.as_deref(), Some("EX1's path has changed since"));
    assert_eq!(dates(&turned)[0], "EX1 2027-01-02 06:00 to 2027-01-02 16:00", "S2 U first, with the date it was dug");
    assert_eq!(listed(&s, id, "LD1", None, None).stale.as_deref(), Some("EX1's path has changed since"));
    s.undo().unwrap();
    assert_eq!(listed(&s, id, "EX1", None, None).stale, None);
    path(&mut s, "LD1", json!({ "process": "Coal dig" }));
    assert_eq!(listed(&s, id, "EX1", None, None).stale, None, "coal open to all, or given to LD1 whole: the same tasks");
    path(&mut s, "LD1", json!({ "process": "Coal dig", "place": "strip: S2" }));
    assert_eq!(listed(&s, id, "EX1", None, None).stale.as_deref(), Some("LD1's path has changed since"));

    // No hours after the first day, and no stay: U is dug in S1 to 10 h and in S2 to 20 h, and neither L can be finished.
    path(&mut s, "LD1", json!({ "process": "Coal dig" }));
    path(&mut s, "EX1", json!({ "process": "Waste dig" }));
    let calendars = named(&s, "Calendars");
    s.run("table.set_rows", json!({ "table": calendars, "columns": ["calendar", "from", "hours"], "rows": [["Site", "2027-01-01", "24"], ["Site", "2027-01-02", "0"]] })).unwrap();
    run(&mut s, id);
    let left = listed(&s, id, "EX1", Some(1), None);
    assert_eq!((left.stale.clone(), left.dug, left.rows.iter().map(|r| r.dug.is_some()).collect::<Vec<_>>()), (None, 2, vec![true, false, true, false]));

    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
    let table = sc.table.unwrap();
    // A new column is none of what the run read (0152); one of the table's own changed may be.
    let twice = |s: &mut Session, by: u32| s.run("table.calculate", json!({ "table": table, "column": { "name": "twice", "script": format!("def formula(row):\n    row.twice = {by}\n"), "rule": { "by": "sum" } } })).map(|_| ()).unwrap();
    twice(&mut s, 2);
    assert_eq!(listed(&s, id, "EX1", None, None).stale, None);
    twice(&mut s, 3);
    assert_eq!(listed(&s, id, "EX1", None, None).stale.as_deref(), Some("Reserves has changed since"));
    s.undo().unwrap();
    s.undo().unwrap();

    // The hours it digs, by a calendar: changed, the dates are said to be another's, and undone they're not. A group made
    // for a path changes no date until a rule or a rate goes by it.
    s.run("table.set_rows", json!({ "table": calendars, "columns": ["calendar", "from", "hours"], "rows": [["Site", "2027-01-01", "12"]] })).unwrap();
    assert_eq!(listed(&s, id, "EX1", None, None).stale.as_deref(), Some("Calendars has changed since"));
    s.undo().unwrap();
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Side", "rows": [{ "group": "West", "how": "range", "value": "strip: S1" }] })).unwrap();
    assert_eq!(listed(&s, id, "EX1", None, None).stale, None);
}

/// Where each sort and grouping is used, in the words a delete is refused in: the sort by the line that goes by it, the
/// grouping by the sort and by a line's place. One no line names is used nowhere. An undo gives back what was.
#[test]
fn where_a_sort_and_a_grouping_are_used_is_what_a_delete_is_refused_by() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\nprocess order\n");
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Side", "rows": [{ "group": "West", "how": "range", "value": "strip: S1" }, { "group": "East", "how": "range" }] })).unwrap();
    s.run("schedule.save_sort", json!({ "schedule": id, "name": "East first", "by": "Side down" })).unwrap();
    let uses = |s: &Session| schedule_name_uses(s.project(), id).unwrap().into_iter().map(|u| (u.kind, u.name, u.uses.join("; "))).collect::<Vec<_>>();
    assert_eq!(uses(&s), [("sort", "East first".to_string(), String::new()), ("grouping", "Side".into(), "the sort East first".into())]);
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "place": "Side: West", "order": "East first" }] })).unwrap();
    assert_eq!(uses(&s), [("sort", "East first".to_string(), "EX1's line 1".to_string()), ("grouping", "Side".into(), "EX1's line 1; the sort East first".into())]);
    let refused = s.run("schedule.delete_grouping", json!({ "schedule": id, "name": "Side" })).unwrap_err().to_string();
    assert!(refused.contains("EX1's line 1, the sort East first"), "{refused}");
    s.undo().unwrap();
    assert_eq!(uses(&s)[0].2, "");
}

/// EX1 digs S1's two seams by 20 h, walks 36 h and digs S2's from 56 to 76 h; the 36 h are its own and nothing is dug in
/// them, so S1 and S2 are all the output has. It works 40 of its 76 operating hours and walks 36, all in January. The
/// path keeps the line, the check says it, and the first task after it says why it started when it did.
#[test]
fn a_deadhead_on_a_path_is_walked_and_its_hours_kept() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule\ndown the stack\n");
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [
        { "process": "Waste dig", "place": "strip: S1" },
        { "deadhead": "1.5 days", "note": "Walk to S2" },
        { "process": "Waste dig", "place": "strip: S2" },
    ] })).unwrap();
    assert_eq!(part(&s, id, "paths", "deadhead"), ["", "1.5 days", ""]);
    assert_eq!(part(&s, id, "paths", "process"), ["Waste dig", "", "Waste dig"]);
    let r = run(&mut s, id);
    assert!(r.messages.join("\n").contains("EX1: a deadhead of 36 operating hours from 2027-01-01 20:00"), "{:?}", r.messages);
    assert_eq!(dug(&s, "EX1"), ["S1 B1 U", "S1 B1 L", "S2 B1 U", "S2 B1 L"]);
    let out = table(&s, named(&s, "Base output"));
    let (who, strip, seam, start, why) = (words(&out, "Unit"), words(&out, "Strip"), words(&out, "Seam"), words(&out, "Start hour"), words(&out, "Why"));
    let first = (0..out.rows()).find(|&r| who[r] == "EX1" && strip[r] == "S2" && seam[r] == "U").unwrap();
    assert_eq!(start[first], "56");
    assert!(why[first].ends_with("; after a 36 h deadhead"), "{}", why[first]);
    assert_eq!(why.iter().filter(|w| w.contains("deadhead")).count(), 1);

    let v = zd_commands::builtin::schedule_results(s.project(), id).unwrap().unwrap();
    assert_eq!(v.deadheads.iter().map(|d| (d.unit.as_str(), d.row, d.start, d.finish, d.hours)).collect::<Vec<_>>(), [("EX1", 2, 20.0, 56.0, 36.0)]);
    let ex1 = v.unit_hours.iter().find(|u| u.unit == "EX1").unwrap();
    assert_eq!((ex1.worked, ex1.deadhead, ex1.tasks), (40.0, 36.0, 4));
    assert_eq!(v.unit_hours.iter().find(|u| u.unit == "LD1").unwrap().deadhead, 0.0);
    let months = zd_commands::builtin::named_periods(s.project(), "Base", "month").unwrap();
    assert_eq!((&months.deadhead["EX1"], &months.deadhead["LD1"]), (&vec![36.0], &vec![0.0]));

    let view = schedule_setup(s.project(), id).unwrap();
    assert!(format!("{view:?}").contains("EX1: 1 deadhead, 36 operating hours."));

    // Without it the same path has no walk, and the output keeps none.
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "place": "strip: S1" }, { "process": "Waste dig", "place": "strip: S2" }] })).unwrap();
    run(&mut s, id);
    let v = zd_commands::builtin::schedule_results(s.project(), id).unwrap().unwrap();
    assert!(v.deadheads.is_empty());
    assert!(!s.project().object(named(&s, "Base output")).unwrap().attributes.contains_key("deadheads"));
}

/// S1's L waits for S2's U, which is below the deadhead: EX1 digs S1's U and is held there, and the run says by what.
#[test]
fn a_unit_held_at_a_deadhead_is_said_with_the_block() {
    let mut s = session();
    let id = pit(&mut s, 2, 1, None, "rule,from,to\ndown the stack,,\nbefore,strip: S2; seam: U,strip: S1; seam: L\n");
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "place": "strip: S1" }, { "deadhead": "36 h" }, { "process": "Waste dig", "place": "strip: S2" }] })).unwrap();
    let said = run(&mut s, id).messages.join("\n");
    assert!(said.contains("EX1: never got past the deadhead on paths row 2: ") && said.contains("S1 › B1 › L") && said.contains("above it was never dug"), "{said}");
    assert_eq!(dug(&s, "EX1"), ["S1 B1 U"]);

    // One that can't be read stops the run, naming its row.
    s.run("schedule.set_path", json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig" }, { "deadhead": "a while" }] })).unwrap();
    let e = s.run("schedule.run", json!({ "schedule": id })).unwrap_err().to_string();
    assert!(e.contains("paths row 2: deadhead is \"a while\", how long the walk takes, like 36 h or 2 days"), "{e}");
}
