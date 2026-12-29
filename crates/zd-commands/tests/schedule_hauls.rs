//! A scenario's cycle times worked out from roads drawn in the project (decision 0139, DH3), through the commands and against
//! an answer worked out by hand. Minutes are held to a billionth and hours to a millionth.
//!
//! Pit strips S1 and S2, a block of 90,000 BCM each, 660 m along the bench at RL 0 from the foot of the haul road. The road
//! goes up 24 m at 8 % over 300 m, then 200 m flat; the dumps are 360 m on from its end at RL 24. A truck goes 32 km/h loaded
//! and 40 empty on the flat, 14 up the ramp loaded and 34 down it empty, with 4.5 minutes fixed and a site factor of 0.85:
//! 1,220 m of flat is 2.2875 and 1.83 minutes, the ramp 1.285714 and 0.529412, so 5.932626 + 4.5 over 0.85 is 12.273678.
//! At 1,000 BCM/h and 90 BCM a load, that keeps 2.2729 trucks busy.

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{CaseChange, HaulLegView, schedule_case_output, schedule_dumps_page, schedule_haul_route, schedule_hauls_best, schedule_hauls_page, schedule_setup, schedule_tree};
use zd_core::{Body, ColumnValues, ObjectId, Table};

const WASTE: &str = "Scheduled\\Waste\\volume";
const HAND: f64 = (60.0 * (1.22 / 32.0 + 0.3 / 14.0 + 1.22 / 40.0 + 0.3 / 34.0) + 4.5) / 0.85;
const TRUCKS: [&str; 8] = ["fleet", "from", "trucks", "calendar", "waste", "coal", "fixed minutes", "site factor"];
const ROADS: [&str; 5] = ["road", "from", "to", "limit", "resistance"];
const SPEEDS: [&str; 4] = ["fleet", "grade", "loaded", "empty"];

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn table(s: &Session, name: &str) -> Table {
    let Body::Table(t) = &s.project().object(named(s, name)).unwrap().body else { panic!("{name} isn't a table") };
    (**t).clone()
}

fn numbers(t: &Table, column: &str) -> Vec<f64> {
    match &t.column(column).unwrap_or_else(|| panic!("no {column}")).values {
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap_or(f64::NAN)).collect(),
        ColumnValues::Text(_) => panic!("{column} is words"),
    }
}

fn words(t: &Table, column: &str) -> Vec<String> {
    match &t.column(column).unwrap_or_else(|| panic!("no {column}")).values {
        ColumnValues::Text(v) => v.iter().map(|x| x.clone().unwrap_or_default()).collect(),
        ColumnValues::Number(_) => panic!("{column} is numbers"),
    }
}

fn near(got: &[f64], hand: &[f64], within: f64) {
    assert!(got.len() == hand.len() && got.iter().zip(hand).all(|(a, b)| (a - b).abs() <= within), "{got:?} against {hand:?} by hand");
}

fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    let rows: Vec<Vec<&str>> = rows.iter().map(|r| (0..columns.len()).map(|k| r.get(k).copied().unwrap_or_default()).collect()).collect();
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
}

/// A box 100 m square and 10 m high, its middle in plan at `x` and its floor at `z`, with its words.
fn solid(s: &mut Session, layer: &str, x: f64, z: f64, words: &[(&str, &str)]) {
    let v: Vec<[f64; 3]> = (0..8).map(|i| [x - 50.0 + if i & 1 == 1 { 100.0 } else { 0.0 }, if i >> 1 & 1 == 1 { 50.0 } else { -50.0 }, z + if i >> 2 & 1 == 1 { 10.0 } else { 0.0 }]).collect();
    let t = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let name = format!("{layer} {}", words.iter().map(|w| w.1).collect::<Vec<_>>().join(" "));
    let made = s.run("solid.from_mesh", json!({ "name": name, "layer": layer, "vertices": v, "triangles": t })).unwrap().outputs[0].id;
    let cells: Vec<_> = words.iter().map(|(k, w)| json!({ "object": made, "attribute": k, "value": w })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
}

fn road(s: &mut Session, name: &str, points: &[[f64; 3]]) {
    s.run("string.create", json!({ "name": name, "layer": "Roads", "points": points })).unwrap();
}

/// The mine above as the scenario Base, with trucks enough. Its dumps have one level, the strip, which every pit block has too.
fn mine() -> (Session, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let t = import(&mut s, "Reserves", &format!("Strip,Block,{WASTE} (m3)\nS1,B1,90000\nS2,B1,90000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }] })).unwrap();
    let d = import(&mut s, "Spoil", "Strip,room (m3)\nS1,300000\nS2,300000\n");
    s.run("table.levels", json!({ "table": d, "levels": [{ "name": "Strip" }] })).unwrap();
    for strip in ["S1", "S2"] {
        solid(&mut s, "Pit", -660.0, 0.0, &[("Strip", strip), ("Block", "B1")]);
        solid(&mut s, "Dumps", 860.0, 14.0, &[("Strip", strip)]);
    }
    road(&mut s, "Haul road", &[[0.0, 0.0, 0.0], [300.0, 0.0, 24.0], [500.0, 0.0, 24.0]]);
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs,truck load\nWaste dig,{WASTE},1,yes,waste\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let trucks = import(&mut s, "Trucks", &format!("{}\n793F,,10,,90,,4.5,0.85\n", TRUCKS.join(",")));
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    assert!(!s.project().objects().any(|o| o.name == "Base roads"), "made when asked for, not with every scenario");
    for part in ["tips", "roads", "speeds"] {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d, "trucks": trucks } })).unwrap();
    let (tips, roads, speeds) = (named(&s, "Base where waste goes"), named(&s, "Base roads"), named(&s, "Base truck speeds"));
    rows(&mut s, tips, &["process", "where", "dumps", "from", "to", "pick", "swell", "note"], &[&["Waste dig"]]);
    rows(&mut s, roads, &ROADS, &[&["Haul road"]]);
    rows(&mut s, speeds, &SPEEDS, &[&["", "-8", "34", "34"], &["", "0", "32", "40"], &["", "8", "14", "14"]]);
    (s, id)
}

fn run(s: &mut Session, id: ObjectId) -> String {
    s.run("schedule.run", json!({ "schedule": id })).unwrap().messages.join("\n")
}

/// What the check says of the roads.
fn said(s: &Session, id: ObjectId) -> String {
    let view = schedule_setup(s.project(), id).unwrap();
    view.check.iter().find(|l| l.title == "Roads and worked-out cycle times").unwrap_or_else(|| panic!("{:?}", view.check)).said.clone()
}

#[test]
fn a_cycle_time_is_worked_out_from_the_road_drawn() {
    let (mut s, id) = mine();
    assert_eq!(said(&s, id), "1 road, 500 m. They take every block of waste to a dump.");
    run(&mut s, id);
    let out = table(&s, "Base output");
    assert_eq!(words(&out, "Cycle from"), ["Roads", "Roads"]);
    near(&numbers(&out, "Cycle time"), &[HAND; 2], 1e-9);
    near(&[HAND], &[12.273678], 1e-6);
    near(&numbers(&out, "Trucks wanted"), &[1000.0 * HAND / 60.0 / 90.0; 2], 1e-9);

    // Two trucks and the limit on, it digs what they carry: 2 × 60 / 12.2737 loads of 90 BCM an hour.
    let trucks = named(&s, "Trucks");
    rows(&mut s, trucks, &TRUCKS, &[&["793F", "", "2", "", "90", "", "4.5", "0.85"]]);
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": true })).unwrap();
    run(&mut s, id);
    near(&numbers(&table(&s, "Base output"), "Finish hour")[1..], &[180_000.0 / (120.0 / HAND * 90.0)], 1e-6);

    // A typed time still wins where a row fits: 10 minutes for strip S2.
    s.run("schedule.make_part", json!({ "schedule": id, "part": "cycles" })).unwrap();
    let cycles = named(&s, "Base cycle times");
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "", "strip: S2", "", "", "10"]]);
    run(&mut s, id);
    let out = table(&s, "Base output");
    assert_eq!(words(&out, "Cycle from"), ["Roads", "Typed"]);
    near(&numbers(&out, "Cycle time"), &[HAND, 10.0], 1e-9);

    // Saved and opened, it's the same; a copy has its own roads and speeds.
    let file = std::env::temp_dir().join(format!("zd-hauls-{}.zdp", std::process::id()));
    s.save(&file).unwrap();
    let mut opened = Session::open(&file).unwrap();
    run(&mut opened, id);
    assert_eq!(table(&opened, "Base output"), out);
    drop(opened);
    std::fs::remove_file(&file).unwrap();
    s.run("schedule.copy", json!({ "schedule": id, "name": "Copy" })).unwrap();
    let copy = named(&s, "Copy");
    run(&mut s, copy);
    assert_eq!(table(&s, "Copy output").columns, out.columns);
    let tree = schedule_tree(s.setups(), s.project());
    let part = |p: &str| tree.scenarios.iter().find(|x| x.name == "Copy").unwrap().parts.iter().find(|x| x.part == p).unwrap().clone();
    assert_eq!((part("roads").name.as_deref(), part("speeds").name.as_deref(), part("roads").owned), (Some("Copy roads"), Some("Copy speeds"), true));
}

/// The Hauls page: the road 500 m long and 8 % at its steepest; 2,000 loads of 90 BCM, each lifted 24 m; and the way one went, bench,
/// ramp, road and lift, whose minutes are the cycle the run used.
#[test]
fn the_page_has_the_run_s_loads_and_the_way_each_went() {
    let (mut s, id) = mine();
    let page = schedule_hauls_page(s.setups(), s.project(), id).unwrap();
    assert!(page.read && page.run.is_none() && page.stale.is_none());
    assert_eq!((page.roads.len(), page.roads[0].metres, page.roads[0].steepest, page.roads[0].meets.len()), (1, 500.0, 8.0, 0));
    assert!(schedule_haul_route(s.setups(), s.project(), id, "EX1", 12.0).unwrap_err().contains("hasn't been run"));
    run(&mut s, id);
    let ran = schedule_hauls_page(s.setups(), s.project(), id).unwrap().run.unwrap();
    let month = &ran.periods[0];
    assert_eq!((ran.units.as_slice(), month.what, month.labels.len()), (&["EX1".to_string()][..], "month", 1));
    near(&[ran.worked, ran.typed, month.loads[0][0], month.climbed[0][0]], &[2000.0, 0.0, 2000.0, 2000.0], 1e-6);
    near(&[month.hours[0][0], month.climb[0][0]], &[2000.0 * HAND / 60.0, 48_000.0], 1e-6);

    let way = |s: &Session, hour: f64| schedule_haul_route(s.setups(), s.project(), id, "ex1", hour);
    let r = way(&s, 12.0).unwrap();
    assert_eq!((r.unit.as_str(), r.fleet.as_str(), r.at.as_str(), r.typed, r.why.as_deref()), ("EX1", "793F", "2027-01-01 00:00", None, None));
    near(&[r.cycle, r.worked.unwrap(), r.fixed, r.factor, r.trucks], &[HAND, HAND, 4.5, 0.85, 1000.0 * HAND / 5400.0], 1e-9);
    let leg = |l: &HaulLegView| (l.on, l.road.clone(), [l.metres, l.rise, l.loaded.unwrap(), l.empty.unwrap()]);
    let hand = [("bench", [660.0, 0.0, 39.6 / 32.0, 39.6 / 40.0]), ("road", [300.0, 24.0, 18.0 / 14.0, 18.0 / 34.0]), ("road", [200.0, 0.0, 12.0 / 32.0, 12.0 / 40.0]), ("dump", [360.0, 0.0, 21.6 / 32.0, 21.6 / 40.0])];
    assert!(r.legs.len() == 4 && r.back.is_empty(), "{:?}", r.legs);
    for (got, (on, numbers)) in r.legs.iter().map(leg).zip(hand) {
        assert_eq!((got.0, got.1.as_deref()), (on, (on == "road").then_some("Haul road")));
        near(&got.2, &numbers, 1e-9);
    }
    assert_eq!((r.legs[0].points[0], *r.legs[3].points.last().unwrap()), ([-660.0, 0.0, 0.0], [860.0, 0.0, 24.0]));
    // After its last load it hauls nothing more.
    assert_eq!(way(&s, 1e4).unwrap().at, "");

    // A dump moved up the road since isn't what it ran by, though its setup is the same: 24 m of it is still the lift's level.
    let dumps: Vec<ObjectId> = ["Dumps S1", "Dumps S2"].iter().map(|n| named(&s, n)).collect();
    s.run("object.transform", json!({ "objects": dumps, "transform": { "kind": "move", "by": [100.0, 0.0, 0.0] } })).unwrap();
    assert!(way(&s, 12.0).unwrap_err().contains("has moved since the run"));
    s.undo().unwrap();
    // Nor is one whose road has: the climb of each load isn't known of it either.
    let haul = named(&s, "Haul road");
    s.run("object.transform", json!({ "objects": [haul], "transform": { "kind": "move", "by": [0.0, 100.0, 0.0] } })).unwrap();
    assert!(way(&s, 12.0).unwrap_err().starts_with("Haul road has changed since: run it again"));
    let old = schedule_hauls_page(s.setups(), s.project(), id).unwrap();
    assert!(old.stale.is_some() && old.run.unwrap().periods[0].climbed[0][0] == 0.0);
}

/// A typed time is said with the row it's from, beside what the road would make it; with no roads there's no way to draw.
#[test]
fn a_typed_time_is_said_beside_the_way() {
    let (mut s, id) = mine();
    s.run("schedule.make_part", json!({ "schedule": id, "part": "cycles" })).unwrap();
    let cycles = named(&s, "Base cycle times");
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "", "strip: S2", "", "", "10"]]);
    run(&mut s, id);
    let ran = schedule_hauls_page(s.setups(), s.project(), id).unwrap().run.unwrap();
    near(&[ran.worked, ran.typed, ran.periods[0].hours[0][0]], &[1000.0, 1000.0, 1000.0 * (HAND + 10.0) / 60.0], 1e-6);
    let r = schedule_haul_route(s.setups(), s.project(), id, "EX1", 100.0).unwrap();
    assert_eq!((r.typed, r.legs.len()), (Some(1), 4));
    near(&[r.cycle, r.worked.unwrap()], &[10.0, HAND], 1e-9);

    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "", "", "", "", "10"]]);
    s.run("schedule.set", json!({ "schedule": id, "parts": { "roads": null, "speeds": null } })).unwrap();
    run(&mut s, id);
    let page = schedule_hauls_page(s.setups(), s.project(), id).unwrap();
    assert!(!page.read && page.roads.is_empty() && page.run.unwrap().typed > 1999.0);
    let r = schedule_haul_route(s.setups(), s.project(), id, "EX1", 0.0).unwrap();
    assert!(r.legs.is_empty() && r.worked.is_none() && r.why.unwrap().contains("no roads"));
}

/// The road moved is another haul: the page says so, and the next run works it out. 100 m further on, the bench is 100 m longer and
/// the lift 100 m shorter, so nothing changes; 100 m to the side, each end is √(660² + 100²) and √(360² + 100²).
#[test]
fn a_road_moved_since_the_run_is_said_and_worked_out_again() {
    let (mut s, id) = mine();
    run(&mut s, id);
    let stale = |s: &Session| schedule_dumps_page(s.setups(), s.project(), id).unwrap().stale;
    assert_eq!(stale(&s), None);
    let haul = named(&s, "Haul road");
    s.run("object.transform", json!({ "objects": [haul], "transform": { "kind": "move", "by": [0.0, 100.0, 0.0] } })).unwrap();
    assert!(stale(&s).unwrap().contains("Haul road has changed since"), "{:?}", stale(&s));
    run(&mut s, id);
    let flat = (0.66f64.hypot(0.1) + 0.2 + 0.36f64.hypot(0.1)) * (1.0 / 32.0 + 1.0 / 40.0);
    near(&numbers(&table(&s, "Base output"), "Cycle time"), &[(60.0 * (flat + 0.3 / 14.0 + 0.3 / 34.0) + 4.5) / 0.85; 2], 1e-9);
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(stale(&s), None, "the road and the run put back");
    // No string of that name, and the check says which.
    let roads = named(&s, "Base roads");
    rows(&mut s, roads, &ROADS, &[&["Old road"]]);
    let e = s.run("schedule.run", json!({ "schedule": id })).unwrap_err().to_string();
    assert!(e.contains("Old road"), "{e}");
}

/// Two solids of a strip, one in the pit and one in the dumps, are each taken where they are. A dump raised to RL 60, no road
/// near its level, can't be reached: strip S2's load goes to the other, and with neither reached the digger has nowhere to tip.
#[test]
fn a_dump_no_road_comes_to_takes_nothing_by_truck() {
    let (mut s, id) = mine();
    let dumps: Vec<ObjectId> = ["Dumps S1", "Dumps S2"].iter().map(|n| named(&s, n)).collect();
    s.run("object.transform", json!({ "objects": [dumps[0]], "transform": { "kind": "move", "by": [0.0, 0.0, 36.0] } })).unwrap();
    assert_eq!(said(&s, id), "1 road, 500 m. No road comes to 1 dump block: S1.");
    run(&mut s, id);
    assert_eq!(words(&table(&s, "Base output"), "Dump to"), ["S2", "S2"]);
    assert_eq!(words(&table(&s, "Base dumps filled"), "Why")[0], "Open, and no road comes to it.");
    s.run("object.transform", json!({ "objects": [dumps[1]], "transform": { "kind": "move", "by": [0.0, 0.0, 36.0] } })).unwrap();
    assert!(said(&s, id).contains("No road takes 2 waste tasks to any dump they may go to"), "{}", said(&s, id));
    let e = s.run("schedule.run", json!({ "schedule": id })).unwrap_err().to_string();
    assert!(e.contains("no unit could do any task"), "{e}");
}

/// A case that changes a road, a speed, or a fleet's own numbers digs what the scenario set up that way does, to the last digit.
#[test]
fn a_case_of_the_hauls_is_the_scenario_set_up_that_way() {
    let of = |part: &str, column: &str, to: &str| CaseChange { part: part.into(), place: "row: 1".into(), column: column.into(), how: "to".into(), to: to.into(), ..CaseChange::default() };
    type Typed = (&'static str, &'static [&'static str], &'static [&'static [&'static str]]);
    let all: [(CaseChange, Typed, f64); 4] = [
        (of("Roads", "limit", "10"), ("Base roads", &ROADS, &[&["Haul road", "", "", "10"]]), (60.0 * (1.02 / 32.0 + 1.02 / 40.0 + 1.0 / 10.0) + 4.5) / 0.85),
        (of("Truck speeds", "empty", "17"), ("Base truck speeds", &SPEEDS, &[&["", "-8", "34", "17"], &["", "0", "32", "40"], &["", "8", "14", "14"]]), HAND + 60.0 * 0.3 / 34.0 / 0.85),
        (of("trucks", "fixed minutes", "6.2"), ("Trucks", &TRUCKS, &[&["793F", "", "10", "", "90", "", "6.2", "0.85"]]), HAND + 2.0),
        (of("trucks", "site factor", "1"), ("Trucks", &TRUCKS, &[&["793F", "", "10", "", "90", "", "4.5", "1"]]), HAND * 0.85),
    ];
    for (change, (name, columns, typed), hand) in all {
        let what = format!("{change:?}");
        let (s, id) = mine();
        let case = schedule_case_output(s.setups(), s.project(), id, &[change]).unwrap_or_else(|e| panic!("{what}: {e}"));
        near(&numbers(&case, "Cycle time"), &[hand; 2], 1e-9);
        let (mut t, tid) = mine();
        let at = named(&t, name);
        rows(&mut t, at, columns, typed);
        run(&mut t, tid);
        assert_eq!(case.columns, table(&t, "Base output").columns, "{what}");
    }
}

/// The mine from 28 January, with typed times: dump S1 is 10 minutes from anywhere and holds one strip; S2 is 12 from pit strip
/// S1 and 30 from S2. S1 is dug first, 1,000 loads in 90 hours, and fills the near dump; S2's 1,000 go the 30 minutes: 40,000 minutes. Over
/// the whole run S1 would go to the far dump and leave the near one for S2, 22,000. In January alone only S2's first 6 hours
/// have loads to swap with, 6,000 BCM or 1,000 / 15 of them, that save 20 minutes for 2; in February the near dump is full and nothing can leave it.
#[test]
fn the_run_s_hauls_are_set_against_the_best() {
    let (mut s, id) = mine();
    s.run("schedule.make_part", json!({ "schedule": id, "part": "cycles" })).unwrap();
    let (cycles, spoil, calendars) = (named(&s, "Base cycle times"), named(&s, "Spoil"), named(&s, "Calendars"));
    const CYCLES: [&str; 7] = ["unit", "process", "where", "from", "to", "minutes", "dump"];
    rows(&mut s, cycles, &CYCLES, &[&["", "", "", "", "", "10", "strip: S1"], &["", "", "strip: S1", "", "", "12"], &["", "", "", "", "", "30"]]);
    rows(&mut s, spoil, &["Strip", "room"], &[&["S1", "112500"], &["S2", "300000"]]);
    rows(&mut s, calendars, &["calendar", "from", "hours"], &[&["Site", "2027-01-28", "24"]]);
    let best = |s: &Session| schedule_hauls_best(s.setups(), s.project(), id);
    assert!(best(&s).unwrap_err().contains("hasn't been run"));
    run(&mut s, id);
    let b = best(&s).unwrap();
    assert_eq!((b.loads, b.labels.len()), (2, 2));
    near(&b.hours, &[12_000.0 / 60.0, 28_000.0 / 60.0], 1e-6);
    near(&b.least, &[12_000.0 / 60.0 - 20.0, 28_000.0 / 60.0], 1e-6);
    near(&[b.months.hours, b.months.least, b.months.floor], &[40_000.0 / 60.0, 40_000.0 / 60.0 - 20.0, 40_000.0 / 60.0 - 20.0], 1e-6);
    let whole = b.whole.unwrap();
    near(&[whole.hours, whole.least, whole.floor], &[40_000.0 / 60.0, 22_000.0 / 60.0, 22_000.0 / 60.0], 1e-6);
    let moves: Vec<_> = whole.moves.iter().map(|m| (m.place.as_str(), m.from.as_str(), m.to.as_str())).collect();
    assert_eq!((moves, whole.more), (vec![("S2", "S2", "S1"), ("S1", "S1", "S2")], 0));
    near(&[whole.moves[0].bcm, whole.moves[0].saved, whole.moves[1].bcm, whole.moves[1].saved], &[90_000.0, 20_000.0 / 60.0, 90_000.0, -2_000.0 / 60.0], 1e-6);
    near(&[b.months.moves[0].bcm, b.months.moves[0].saved, b.months.moves[1].saved], &[6_000.0, 200.0 / 9.0, -20.0 / 9.0], 1e-6);

    // Read from the run, it's refused once anything it hangs on is other than it was.
    rows(&mut s, cycles, &CYCLES, &[&["", "", "", "", "", "11"]]);
    assert!(best(&s).unwrap_err().ends_with("run it again to set its hauls against the best"));
}

/// Two strips the same way along the road from two dumps the same way on: there's nothing to share better, and a dump moved since says so.
#[test]
fn hauls_with_nothing_to_better_are_the_best() {
    let (mut s, id) = mine();
    run(&mut s, id);
    let b = schedule_hauls_best(s.setups(), s.project(), id).unwrap();
    near(&[b.months.hours, b.months.least, b.whole.unwrap().least], &[2000.0 * HAND / 60.0; 3], 1e-6);
    assert!(b.months.moves.is_empty());
    let dumps: Vec<ObjectId> = ["Dumps S1", "Dumps S2"].iter().map(|n| named(&s, n)).collect();
    s.run("object.transform", json!({ "objects": dumps, "transform": { "kind": "move", "by": [100.0, 0.0, 0.0] } })).unwrap();
    assert!(schedule_hauls_best(s.setups(), s.project(), id).unwrap_err().contains("has moved since the run"));
}
