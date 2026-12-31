//! A rolling ramp (decision 0142) through the commands, on solids: three strips of three blocks and three benches, each
//! block 100 m along and 100 m across and each bench 10 m, so a ramp from block 1 east at 10 % is down a bench a block.
//! By hand a strip keeps three pieces standing: block 1's benches 2 and 3, and block 2's bench 3.

use serde_json::json;
use zd_commands::Session;
use std::sync::Arc;

use zd_commands::builtin::{CaseChange, DugIn, schedule_case_output, schedule_dump_choices, schedule_dumps_page, schedule_haul_route, schedule_hauls_best, schedule_ramp_options, schedule_try_changes, schedule_ramp_ground, schedule_release, schedule_release_why, schedule_results, schedule_rule_reach, schedule_setup, schedule_setup_logged, schedule_way_out};
use zd_core::{Body, ColumnValues, ObjectId, Table};

const DEPS: &str = "rule,ramp,down\ndown the stack,,\nrolling ramp,West,\"from block B1 east, at 10 %\"\n";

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

/// A piece of the pit.
fn piece(s: &mut Session, strip: usize, block: usize, bench: usize) {
    let at = [(block - 1) as f64 * 100.0, strip as f64 * 100.0, -(bench as f64) * 10.0];
    slab(s, "Pit", at, [("Strip", format!("S{strip}")), ("Block", format!("B{block}")), ("Horizon", format!("H{bench}"))]);
}

/// A box 100 m square and 10 m high from its lowest corner, named by its words.
fn slab(s: &mut Session, layer: &str, [x, y, z]: [f64; 3], words: [(&str, String); 3]) {
    let v: Vec<[f64; 3]> = (0..8).map(|i| [x + if i & 1 == 1 { 100.0 } else { 0.0 }, y + if i >> 1 & 1 == 1 { 100.0 } else { 0.0 }, z + if i >> 2 & 1 == 1 { 10.0 } else { 0.0 }]).collect();
    let t = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    // The pit's are called by their numbers.
    let name = words.iter().map(|(_, w)| if layer == "Pit" { &w[1..] } else { w }).collect::<Vec<_>>().join(" ");
    let made = s.run("solid.from_mesh", json!({ "name": name, "layer": layer, "vertices": v, "triangles": t })).unwrap().outputs[0].id;
    let cells: Vec<_> = words.iter().map(|(k, w)| json!({ "object": made, "attribute": k, "value": w })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
}

fn mine(solids: bool, deps: &str) -> (Session, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let mut csv = String::from("Strip,Block,Horizon,Volume (m3)\n");
    for (strip, block, bench) in (0..27).map(|i| (i / 9 + 1, i / 3 % 3 + 1, i % 3 + 1)) {
        csv.push_str(&format!("S{strip},B{block},H{bench},100000\n"));
        if solids {
            piece(&mut s, strip, block, bench);
        }
    }
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Horizon" }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nDig,Volume,1,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let deps = import(&mut s, "Dependencies", deps);
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "dependencies": deps })).unwrap();
    let id = named(&s, "Base");
    (s, id)
}

fn said(s: &Session, id: ObjectId, title: &str) -> (bool, String) {
    let v = schedule_setup(s.project(), id).unwrap();
    let l = v.check.iter().find(|l| l.title.starts_with(title)).unwrap_or_else(|| panic!("no {title}: {:?}", v.check));
    (l.ok, l.said.clone())
}

#[test]
fn a_ramp_at_a_grade_is_read_from_the_solids_and_a_run_keeps_it_standing() {
    let (mut s, id) = mine(true, DEPS);
    let (ok, ramps) = said(&s, id, "Rolling ramps");
    assert!(ok && ramps.starts_with("rolling ramp West: 9 pieces left standing in 3 strips, 10 % at its steepest, on strip S1, its tallest step 10 m."), "{ramps}");
    assert!(ramps.contains("Left under the last ramps, with no strip after them to dig past: 300,000 m3 of Dig."), "{ramps}");
    let (ok, way) = said(&s, id, "A way out for trucks");
    assert!(ok, "{way}");

    let messages = s.run("schedule.run", json!({ "schedule": id })).unwrap().messages.join("\n");
    assert!(messages.contains("rolling ramp West: 9 pieces") && messages.contains("A way out for trucks: "), "{messages}");
    // 24 of the 27 are dug: the last strip's ramp has no task. Each other strip's goes after the next one's own digging.
    let out = table(&s, "Base output");
    assert_eq!(out.rows(), 24);
    let word = |c: &str| match &out.column(c).unwrap().values {
        ColumnValues::Text(v) => v.iter().map(|x| x.clone().unwrap_or_default()).collect::<Vec<_>>(),
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap_or_default().to_string()).collect(),
    };
    let hour = |c: &str| match &out.column(c).unwrap().values {
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap()).collect::<Vec<f64>>(),
        ColumnValues::Text(_) => panic!("{c} is words"),
    };
    let (strip, block, bench, start, finish) = (word("Strip"), word("Block"), word("Horizon"), hour("Start hour"), hour("Finish hour"));
    let at = |k: [&str; 3]| (0..out.rows()).find(|&r| [&strip[r], &block[r], &bench[r]] == k).unwrap_or_else(|| panic!("{k:?} isn't dug"));
    for (s, next) in [("S1", "S2"), ("S2", "S3")] {
        for b in ["B2", "B3"] {
            assert!(finish[at([next, b, "H2"])] <= start[at([s, "B1", "H2"])], "{s}'s ramp went before block {b} of {next}");
        }
        assert!(finish[at([next, "B3", "H3"])] <= start[at([s, "B2", "H3"])]);
    }
}

/// One digger works the first strip a block at a time, right down each, until its blocks are kept level.
#[test]
fn blocks_kept_level_are_dug_so_and_say_what_they_link() {
    // Each horizon below the first waits for the one above it in each block beside: 4 pairs of a strip's blocks, 2 horizons.
    let (mut s, id) = mine(false, "rule,within\ndown the stack,\nblocks level,1 horizon\n");
    let v = schedule_release(s.setups(), s.project(), id, &[], None).unwrap();
    assert_eq!((v.lines[1].says.as_str(), v.lines[1].made, v.lines[1].gaps.loops), ("Along each strip, no block more than 1 horizon below the ones beside it", 24, 0));
    assert_eq!(schedule_rule_reach(s.setups(), s.project(), id, 2).unwrap().said, "dependencies row 2 (blocks level): 18 leaves wait by it, on 9 more; 0 solids shown");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let out = table(&s, "Base output");
    let words = |c: &str| match &out.column(c).unwrap().values {
        ColumnValues::Text(v) => v.iter().map(|x| x.clone().unwrap()).collect::<Vec<_>>(),
        ColumnValues::Number(_) => panic!("{c} is numbers"),
    };
    let hours = |c: &str| match &out.column(c).unwrap().values {
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap()).collect::<Vec<f64>>(),
        ColumnValues::Text(_) => panic!("{c} is words"),
    };
    let (strip, block, bench, start, finish) = (words("Strip"), words("Block"), words("Horizon"), hours("Start hour"), hours("Finish hour"));
    assert_eq!(out.rows(), 27);
    let n = |w: &str| w[1..].parse::<i32>().unwrap();
    for a in 0..27 {
        for b in (0..27).filter(|&b| strip[a] == strip[b] && (n(&block[a]) - n(&block[b])).abs() == 1 && n(&bench[a]) == n(&bench[b]) + 1) {
            assert!(finish[b] <= start[a] + 1e-9, "{} {} {} was dug before {} {}", strip[a], block[a], bench[a], block[b], bench[b]);
        }
    }

    // Strip 1's block 1 right down before its block 2 starts: horizons 2 and 3 of block 1 can't wait for block 2.
    let (s, id) = mine(false, "rule,within,from,to\ndown the stack,,,\nblocks level,1 horizon,,\nbefore,,strip: S1; block: B1; horizon: H3,strip: S1; block: B2; horizon: H1\n");
    let v = schedule_release(s.setups(), s.project(), id, &[], None).unwrap();
    assert_eq!((v.lines[1].made, v.lines[1].gaps.loops), (22, 2));
    let said = schedule_setup(s.project(), id).unwrap().check.iter().map(|l| l.said.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("left 2 links out, as they would loop with the other rules, which come first."), "{said}");
}

#[test]
fn a_changed_grade_or_a_solid_gone_is_read_again() {
    let (mut s, id) = mine(true, DEPS);
    assert!(said(&s, id, "Rolling ramps").1.contains("9 pieces"));
    let deps = named(&s, "Dependencies");
    s.run("table.set_rows", json!({ "table": deps, "columns": ["rule", "ramp", "down"], "rows": [["down the stack", "", ""], ["rolling ramp", "West", "from block B1 east, at 20 %"]] })).unwrap();
    // 20 m down by the end of block 1, 40 by block 2's: only block 1's bench 3 stands.
    assert!(said(&s, id, "Rolling ramps").1.contains("3 pieces left standing in 3 strips"), "{}", said(&s, id, "Rolling ramps").1);
    let gone = named(&s, "2 3 1");
    s.run("object.delete", json!({ "object": gone })).unwrap();
    let (ok, e) = said(&s, id, "Dependencies");
    assert!(!ok && e.contains("S2 › B3 › H1 has none in the project: say the blocks it goes down instead"), "{e}");
    s.undo().unwrap();
    assert!(said(&s, id, "Rolling ramps").1.contains("3 pieces left standing"));
    // With no solids at all a grade has nothing to go by, and the line in blocks still works.
    let (s, id) = mine(false, DEPS);
    let (ok, e) = said(&s, id, "Dependencies");
    assert!(!ok && e.contains("dependencies row 2: rolling ramp West: which way is east needs the blocks' solids"), "{e}");
}

#[test]
fn release_logic_and_the_pit_show_the_ramp_and_what_it_waits_for() {
    let (s, id) = mine(true, DEPS);
    let v = schedule_release(s.setups(), s.project(), id, &[], None).unwrap();
    assert_eq!(v.lines[1].says, "rolling ramp West: what it leaves standing in each strip waits for the next strip dug down to there");
    assert!(v.lines[1].made > 0);
    // Six pieces wait (strips 1 and 2) on what strips 2 and 3 dig: six pieces each, all down to a bench ramp ground is on.
    let reach = schedule_rule_reach(s.setups(), s.project(), id, 2).unwrap();
    assert_eq!(reach.leaves, [6, 12], "{}", reach.said);
    // Strip 3's three have no strip after them: marked on their own, and picked, they say so.
    assert_eq!(reach.level.iter().filter(|l| **l == 3).count(), 3);
    assert!(reach.said.contains("6 leaves wait by it, on 12 more, and 3 stay with no strip after them"), "{}", reach.said);
    let why = schedule_release_why(s.setups(), s.project(), id, named(&s, "3 1 2"), &[]).unwrap();
    assert_eq!((why.len(), why[0].stays.as_deref()), (1, Some("rolling ramp West")));
    assert!(schedule_release_why(s.setups(), s.project(), id, named(&s, "2 1 2"), &[]).unwrap().iter().all(|w| w.stays.is_none() && !w.waits.is_empty()));
    // The line's figures: nine pieces in three strips, 10 m down each 100 m.
    let v = schedule_setup_logged(s.setups(), s.project(), &[], id).unwrap();
    let ramp = v.rules[1].ramp.as_ref().unwrap();
    assert_eq!((ramp.strips, ramp.pieces, ramp.stays, ramp.on.as_str(), ramp.filled), (3, 9, 3, "S1", 0));
    assert!((ramp.grade.unwrap() - 10.0).abs() < 1e-9 && (ramp.step.unwrap() - 10.0).abs() < 1e-9);
    assert!(v.rules[0].ramp.is_none());
}

/// Step 3 by hand, in the project's coordinates (tolerance 1 mm). On strip 1 block 3's last bench is dug at RL -20: along
/// to block 2, a bench up to block 1, and off that end to the surface a block on. Strip 1 is y 100 to 200.
#[test]
fn the_way_out_is_drawn_from_the_blocks_floors_by_step_and_by_the_run() {
    let (mut s, id) = mine(true, DEPS);
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3);
    let steps = DugIn::Steps(&[]);
    let w = schedule_way_out(s.setups(), s.project(), id, steps, 2.0).unwrap().unwrap();
    assert!(w.digging.iter().all(|d| d.1));
    assert!(w.digging.iter().any(|d| near(d.0, [250.0, 150.0, -20.0])), "{:?}", w.digging);
    for leg in [[[250.0, 150.0, -20.0], [150.0, 150.0, -20.0]], [[150.0, 150.0, -20.0], [50.0, 150.0, -10.0]], [[50.0, 150.0, -10.0], [-50.0, 150.0, 0.0]]] {
        assert_eq!(w.legs.iter().filter(|l| near(l[0], leg[0]) && near(l[1], leg[1])).count(), 1, "{leg:?} in {:?}", w.legs);
    }
    // Ramp ground: three pieces a strip, each from its strip's first step; the last strip's has no end.
    let g = schedule_ramp_ground(s.setups(), s.project(), id, steps).unwrap().unwrap();
    assert_eq!((g.ids.len(), g.strips.len()), (9, 3));
    assert_eq!(g.strips.iter().map(|x| (x.strip.as_str(), x.until.is_some())).collect::<Vec<_>>(), [("S1", true), ("S2", true), ("S3", false)]);

    // By a run: one digger, 100 h a piece, so at each hour one block is dug, always with a way out.
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let run = Arc::new(schedule_results(s.project(), id).unwrap().unwrap());
    let mut ways = 0;
    for k in 0..24 {
        let w = schedule_way_out(s.setups(), s.project(), id, DugIn::Run(&run), 100.0 * k as f64 + 50.0).unwrap().unwrap();
        assert_eq!((w.digging.len(), w.digging[0].1), (1, true), "hour {}", 100 * k + 50);
        ways += w.legs.len();
    }
    assert!(ways > 24);
    assert_eq!(schedule_way_out(s.setups(), s.project(), id, DugIn::Run(&run), 2_400.0).unwrap().unwrap(), Default::default());
    let g = schedule_ramp_ground(s.setups(), s.project(), id, DugIn::Run(&run)).unwrap().unwrap();
    assert_eq!((g.ids.len(), g.strips[0].from), (9, 0.0));
    // The last piece dug anywhere is the last of strip 2's ramp or of strip 3's own digging, so strip 1's ends before that.
    assert!(g.strips[0].until.unwrap() < 2_400.0 && g.strips[2].until.is_none());
    // No ramp, nothing to draw.
    let (s, id) = mine(true, "rule\ndown the stack\n");
    assert_eq!(schedule_way_out(s.setups(), s.project(), id, steps, 0.0).unwrap(), None);
    assert_eq!(schedule_ramp_ground(s.setups(), s.project(), id, steps).unwrap(), None);
}

/// Hauled up the ramp (RR4): a road at RL 0 along 150 m west of the pit, a dump at each end of it, trucks at 30 km/h loaded and 60 empty
/// on the flat, 10 and 30 up and down 10 %, and 3 minutes fixed. S1's block 3 is dug to its floor last, off the bottom of the ramp: 300
/// m up it at 0.8 minutes a 100 m, 100 m of ground at 0.3 and 1,000 m of road at 0.4 is 6.7 minutes and the 3. Every load's
/// way, dump and share of the best are worked out again from the run's own dates, and come to the cycle the run used, to a billionth.
#[test]
fn a_run_s_loads_go_up_the_ramp_and_are_read_back_the_same() {
    let (mut s, id) = mine(true, DEPS);
    let rows = |s: &mut Session, name: &str, columns: &str, row: &[&str]| {
        let columns: Vec<&str> = columns.split(',').collect();
        let cells: Vec<Vec<&str>> = row.iter().map(|r| r.split(',').collect()).collect();
        let t = named(s, name);
        s.run("table.set_rows", json!({ "table": t, "columns": columns, "rows": cells })).unwrap();
    };
    rows(&mut s, "Processes", "process,field,order,digs,truck load", &["Dig,Volume,1,yes,waste"]);
    let d = import(&mut s, "Spoil", "Dump,room (m3)\nD1,5000000\nD2,5000000\n");
    s.run("table.levels", json!({ "table": d, "levels": [{ "name": "Dump" }] })).unwrap();
    for (name, y) in [("D1", -850.0), ("D2", 1350.0)] {
        let v: Vec<[f64; 3]> = (0..8).map(|i| [if i & 1 == 1 { -100.0 } else { -200.0 }, y + if i >> 1 & 1 == 1 { 50.0 } else { -50.0 }, if i >> 2 & 1 == 1 { 0.0 } else { -10.0 }]).collect();
        let t = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        let made = s.run("solid.from_mesh", json!({ "name": name, "layer": "Dumps", "vertices": v, "triangles": t })).unwrap().outputs[0].id;
        s.run("object.set_attributes", json!({ "cells": [{ "object": made, "attribute": "Dump", "value": name }] })).unwrap();
    }
    s.run("string.create", json!({ "name": "Top road", "layer": "Roads", "points": [[-150.0, 1350.0, 0.0], [-150.0, -850.0, 0.0]] })).unwrap();
    let trucks = import(&mut s, "Trucks", "fleet,from,trucks,calendar,waste,coal,fixed minutes,site factor\n793F,,20,,100,,3,\n");
    for part in ["tips", "roads", "speeds"] {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d, "trucks": trucks } })).unwrap();
    rows(&mut s, "Base where waste goes", "process,where,dumps,from,to,pick,swell,note", &["Dig,,,,,,,"]);
    rows(&mut s, "Base roads", "road,from,to,limit,resistance", &["Top road,,,30,"]);
    rows(&mut s, "Base truck speeds", "fleet,grade,loaded,empty", &[",-10,30,30", ",0,30,60", ",10,10,20"]);
    let (ok, roads) = said(&s, id, "Roads and worked-out");
    assert!(ok && roads.contains("Loads also go up the rolling ramps, then over the ground to a road at that level."), "{roads}");

    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let out = table(&s, "Base output");
    let words = |c: &str| match &out.column(c).unwrap_or_else(|| panic!("no {c}")).values {
        ColumnValues::Text(v) => v.iter().map(|x| x.clone().unwrap_or_default()).collect::<Vec<_>>(),
        ColumnValues::Number(_) => panic!("{c} is numbers"),
    };
    let numbers = |c: &str| match &out.column(c).unwrap_or_else(|| panic!("no {c}")).values {
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap()).collect::<Vec<f64>>(),
        ColumnValues::Text(_) => panic!("{c} is words"),
    };
    let (strip, block, bench) = (words("Strip"), words("Block"), words("Horizon"));
    let (start, finish, cycle) = (numbers("Start hour"), numbers("Finish hour"), numbers("Cycle time"));
    assert_eq!(out.rows(), 24);
    let mut ramped = 0;
    for r in 0..out.rows() {
        let middle = (start[r] + finish[r]) / 2.0;
        let way = schedule_haul_route(s.setups(), s.project(), id, "EX1", middle).unwrap();
        assert!((way.worked.unwrap() - cycle[r]).abs() < 1e-9, "{} {} {}: {:?} against {}", strip[r], block[r], bench[r], way.worked, cycle[r]);
        ramped += usize::from(way.legs[0].on == "ramp");
        let from = schedule_dump_choices(s.setups(), s.project(), id, "EX1", middle, 9).unwrap();
        let used = from.choices.iter().find(|c| c.state == "used").unwrap();
        assert!((used.minutes.unwrap() - cycle[r]).abs() < 1e-9 && from.choices.iter().all(|c| c.minutes.unwrap() > used.minutes.unwrap() - 1e-9), "{:?}", from.choices);
        if [&strip[r], &block[r], &bench[r]] == ["S1", "B3", "H3"] {
            assert!((cycle[r] - 9.7).abs() < 1e-9, "{}", cycle[r]);
            assert_eq!(way.legs.iter().map(|l| (l.on, l.metres.round(), l.rise.round())).collect::<Vec<_>>(), [("ramp", 300.0, 30.0), ("ground", 100.0, 0.0), ("road", 1000.0, 0.0)]);
        }
    }
    assert!(ramped >= 20, "{ramped} of 24 went up a ramp");
    // Room for all in both, so each went to its nearest: nothing to better.
    let best = schedule_hauls_best(s.setups(), s.project(), id).unwrap().whole.unwrap();
    assert!((best.hours - best.least).abs() < 1e-6 && best.moves.is_empty(), "{} and {}", best.hours, best.least);
}

/// The mine with dumps behind it of the same shape turned over: three strips of three blocks and three lifts, a BCM making a
/// cube. The pit's ramp leaves 300,000 BCM and the dumps' 300,000 m³, so what's dug just fits.
fn dumped(solids: bool, up: &str) -> (Session, ObjectId) {
    let (mut s, id) = mine(true, DEPS);
    let mut csv = String::from("Strip,Block,Lift,room (m3)\n");
    for (strip, block, lift) in (0..27).map(|i| (i / 9 + 1, i / 3 % 3 + 1, i % 3 + 1)) {
        csv.push_str(&format!("D{strip},B{block},L{lift},100000\n"));
        if solids {
            slab(&mut s, "Dumps", [(block - 1) as f64 * 100.0, -1000.0 + strip as f64 * 100.0, lift as f64 * 10.0], [("Strip", format!("D{strip}")), ("Block", format!("B{block}")), ("Lift", format!("L{lift}"))]);
        }
    }
    let d = import(&mut s, "Spoil", &csv);
    s.run("table.levels", json!({ "table": d, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Lift" }] })).unwrap();
    let tips = import(&mut s, "Tips", "process,pick,swell\nDig,order,1\n");
    let releases = import(&mut s, "Releases", &format!("dump,ramp,up\n,Haul road,\"{up}\"\n"));
    let processes = named(&s, "Processes");
    s.run("table.set_rows", json!({ "table": processes, "columns": ["process", "field", "order", "digs", "truck load"], "rows": [["Dig", "Volume", "1", "yes", "waste"]] })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d, "tips": tips, "releases": releases } })).unwrap();
    (s, id)
}

#[test]
fn a_ramp_up_the_dumps_is_read_from_their_solids_and_a_run_leaves_it_open() {
    let (mut s, id) = dumped(true, "from block B1 east, at 10 %");
    let page = schedule_dumps_page(s.setups(), s.project(), id).unwrap();
    let ramp = page.releases[0].ramp.clone().expect("a ramp");
    assert_eq!((ramp.strips, ramp.pieces, ramp.stays), (3, 9, 3));
    assert!((ramp.grade.unwrap() - 10.0).abs() < 1e-9 && (ramp.step.unwrap() - 10.0).abs() < 1e-9, "{ramp:?}");
    assert_eq!((page.room, page.over_ramps, page.ramp_up.as_deref()), (2_400_000.0, 300_000.0, Some("blocks B1 to B3")));

    let said = s.run("schedule.run", json!({ "schedule": id })).unwrap().messages.join("\n");
    assert!(said.contains("A way up the dumps for trucks: ") && !said.contains("no way up"), "{said}");
    assert!(said.contains("Dumps: 2,400,000 m³ tipped in 24 of 27 dump blocks, 100 % of their 2,400,000 m³"), "{said}");
    let page = schedule_dumps_page(s.setups(), s.project(), id).unwrap();
    let run = page.run.unwrap();
    let left: Vec<&str> = run.blocks.name.iter().zip(&run.blocks.first).filter(|(_, f)| f.is_empty()).map(|(n, _)| n.as_str()).collect();
    assert_eq!(left, ["D3 › B1 › L2", "D3 › B1 › L3", "D3 › B2 › L3"]);
    assert!(run.blocks.why.iter().filter(|w| !w.is_empty()).all(|w| w.contains("Left open over ramp Haul road")), "{:?}", run.blocks.why);

    // A case that moves the ramp is the scenario written that way, to the last digit.
    let change = CaseChange { part: "releases".into(), place: "ramp: Haul road".into(), column: "up".into(), how: "to".into(), to: "blocks B3 to B1".into(), ..CaseChange::default() };
    let case = schedule_case_output(s.setups(), s.project(), id, &[change]).unwrap();
    let (mut other, id) = dumped(true, "blocks B3 to B1");
    other.run("schedule.run", json!({ "schedule": id })).unwrap();
    assert_eq!(case.columns, table(&other, "Base output").columns);
}

/// A solid moved or gone is read again, and without solids a grade says to name the blocks.
#[test]
fn a_dump_s_ramp_goes_by_its_solids_as_they_are() {
    let (mut s, id) = dumped(true, "from block B1 east, at 10 %");
    let open = |s: &Session| schedule_dumps_page(s.setups(), s.project(), id).unwrap().releases.first().and_then(|r| r.ramp.clone()).map(|r| r.pieces);
    assert_eq!(open(&s), Some(9));
    let releases = named(&s, "Releases");
    s.run("table.set_rows", json!({ "table": releases, "columns": ["dump", "ramp", "up"], "rows": [["", "Haul road", "from block B1 east, at 20 %"]] })).unwrap();
    assert_eq!(open(&s), Some(3), "20 m up by block 1's end, 40 by block 2's: only block 1's top lift is left open");
    let gone = named(&s, "D2 B3 L1");
    s.run("object.delete", json!({ "object": gone })).unwrap();
    assert_eq!(open(&s), None);
    let v = schedule_setup(s.project(), id).unwrap();
    assert!(v.check.iter().any(|l| !l.ok && l.said.contains("D2 › B3 › L1") && l.said.contains("goes up")), "{:?}", v.check);
    s.undo().unwrap();
    assert_eq!(open(&s), Some(3));

    let (s, id) = dumped(false, "from block B1 east, at 10 %");
    let v = schedule_setup(s.project(), id).unwrap();
    assert!(v.check.iter().any(|l| !l.ok && l.said.contains("releases row 1: ramp Haul road: which way is east needs")), "{:?}", v.check);
    let (s, id) = dumped(false, "blocks B1 to B3");
    assert_eq!(schedule_dumps_page(s.setups(), s.project(), id).unwrap().releases[0].ramp.as_ref().map(|r| (r.pieces, r.grade)), Some((9, None)));
}

#[test]
fn a_ramp_line_is_kept_by_the_table_its_rows_are_written_to() {
    let (mut s, id) = mine(true, "rule\ndown the stack\n");
    s.run("schedule.set_dependencies", json!({ "schedule": id, "set": "", "lines": [{ "rule": "down the stack" }, { "rule": "rolling ramp", "ramp": "West", "down": "blocks B1 to B3" }] })).unwrap();
    assert!(said(&s, id, "Rolling ramps").1.contains("9 pieces"), "{}", said(&s, id, "Rolling ramps").1);
    s.undo().unwrap();
    assert!(!schedule_setup(s.project(), id).unwrap().check.iter().any(|l| l.title == "Rolling ramps"));
}

/// Timings on a project file named by ZD_RAMPS_FILE: counts and timings, and what's refused with ZD_RAMPS_SAID set, for a
/// made-up mine and never a client's. ZD_RAMPS_DOWN is the ways down to try, one after another, split by `|`.
/// `cargo test -p zd-commands --release --test schedule_ramps -- --ignored --nocapture`.
#[test]
#[ignore = "a timing on a big file, run by hand"]
fn timing_a_ramp_on_a_big_mine() {
    use std::time::Instant;
    let Ok(path) = std::env::var("ZD_RAMPS_FILE") else { return };
    let words = std::env::var("ZD_RAMPS_SAID").is_ok();
    let downs = std::env::var("ZD_RAMPS_DOWN").unwrap_or_else(|_| "blocks 1 to 7".into());
    let started = Instant::now();
    let mut s = Session::open(&path).unwrap();
    println!("opened in {:.1} s", started.elapsed().as_secs_f64());
    let id = s.project().objects().find(|o| matches!(o.body, Body::Schedule(_))).unwrap().id;
    // With ZD_RAMPS_BY_NAME the last level's positions go by name first, for a mine whose seams are named top down.
    if std::env::var("ZD_RAMPS_BY_NAME").is_ok() {
        s.run("schedule.set_dependencies", json!({ "schedule": id, "set": "", "lines": [{ "rule": "down the stack" }, { "rule": "rolling ramp", "ramp": "West", "down": downs.split('|').next() }] })).unwrap();
        let v = schedule_setup_logged(s.setups(), s.project(), &[], id).unwrap();
        println!("as its levels are:{}", v.check.iter().filter(|l| words && !l.ok).map(|l| format!(" {}", l.said)).collect::<String>());
        let (of, mut levels) = {
            let Body::Schedule(x) = &s.project().object(id).unwrap().body else { unreachable!() };
            let Body::Table(t) = &s.project().object(x.table.unwrap()).unwrap().body else { unreachable!() };
            (x.table.unwrap(), t.levels.clone())
        };
        levels.last_mut().unwrap().positions.sort();
        s.run("table.levels", json!({ "table": of, "levels": levels })).unwrap();
    }
    let check = |s: &Session, what: &str| {
        let started = Instant::now();
        let v = schedule_setup_logged(s.setups(), s.project(), &[], id).unwrap();
        println!("{what}: checked in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
        for l in v.check.iter().filter(|l| words && (l.part == "dependencies" || !l.ok)) {
            println!("  {} [{}] {}", l.title, l.ok, l.said.chars().take(700).collect::<String>());
        }
    };
    let usual = [json!({ "rule": "process order" }), json!({ "rule": "down the stack" }), json!({ "rule": "along the strip" })];
    check(&s, "as it is");
    for down in downs.split('|') {
        // The same three lines written with another lag, then with the ramp: what the ramp alone adds.
        let mut lines = usual.to_vec();
        lines[2]["lag"] = json!("1 h");
        s.run("schedule.set_dependencies", json!({ "schedule": id, "set": "", "lines": lines })).unwrap();
        check(&s, "with no ramp");
        let mut lines = usual.to_vec();
        lines.push(json!({ "rule": "rolling ramp", "ramp": "West", "down": down }));
        s.run("schedule.set_dependencies", json!({ "schedule": id, "set": "", "lines": lines })).unwrap();
        check(&s, down);
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        // Its options: every first block tried, twice as the page does, then a case for each of the first few that fit.
        for _ in 0..2 {
            let at = Instant::now();
            let o = schedule_ramp_options(s.setups(), s.project(), id, None).unwrap();
            println!("  its options {:.0} ms ({} tried, {} fit)", ms(at), o.starts.len(), o.starts.iter().filter(|x| x.refused.is_none()).count());
        }
        let o = schedule_ramp_options(s.setups(), s.project(), id, None).unwrap();
        let fit: Vec<_> = o.starts.iter().filter(|x| x.refused.is_none() && !x.own).collect();
        let sets: Vec<Vec<CaseChange>> = fit.iter().step_by((fit.len() / 8).max(1)).take(8).map(|x| vec![CaseChange { part: "dependencies".into(), place: o.place.clone(), column: "down".into(), how: "to".into(), to: x.to.clone(), ..CaseChange::default() }]).collect();
        if !sets.is_empty() {
            let at = Instant::now();
            let runs = schedule_try_changes(s.setups(), s.project(), id, &sets).unwrap();
            println!("  {} cases {:.0} ms ({} run, {} with ramp figures)", sets.len(), ms(at), runs.iter().filter(|r| r.figures.is_some()).count(), runs.iter().filter(|r| r.figures.as_ref().is_some_and(|f| f.ramps.is_some())).count());
        }
        // On the pit: the logic, the ramp ground, then the way out at steps right through it.
        let at = Instant::now();
        match schedule_release(s.setups(), s.project(), id, &[], None) {
            Err(e) => println!("  no logic{}", if words { format!(": {e}") } else { String::new() }),
            Ok(v) => {
                print!("  the logic {:.0} ms ({} steps)", ms(at), v.steps);
                let at = Instant::now();
                let g = schedule_ramp_ground(s.setups(), s.project(), id, DugIn::Steps(&[])).unwrap().unwrap();
                println!(", ramp ground {:.0} ms ({} solids in {} strips)", ms(at), g.ids.len(), g.strips.len());
                let (mut worst, mut most) = (0.0f64, [0, 0, 0]);
                for k in 0..40 {
                    let at = Instant::now();
                    let w = schedule_way_out(s.setups(), s.project(), id, DugIn::Steps(&[]), (v.steps * k / 40) as f64).unwrap().unwrap();
                    worst = worst.max(ms(at));
                    let none = w.digging.iter().filter(|d| !d.1).count();
                    most = [most[0].max(w.digging.len()), most[1].max(w.legs.len()), most[2].max(none)];
                }
                println!("  the way out at 40 steps: {worst:.0} ms at most; at most {} dug at once, {} legs, {} with no way out", most[0], most[1], most[2]);
            }
        }
        lines[2]["lag"] = json!("2 h");
        s.run("schedule.set_dependencies", json!({ "schedule": id, "set": "", "lines": lines })).unwrap();
        check(&s, "that ramp again, another line changed");
    }
}
