//! A rolling ramp (decision 0142) through the commands, on solids: three strips of three blocks and three benches, each
//! block 100 m along and 100 m across and each bench 10 m, so a ramp from block 1 east at 10 % is down a bench a block.
//! By hand a strip keeps three pieces standing: block 1's benches 2 and 3, and block 2's bench 3.

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{schedule_release, schedule_rule_reach, schedule_setup, schedule_setup_logged};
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

/// A piece as a box, with its words.
fn piece(s: &mut Session, strip: usize, block: usize, bench: usize) {
    let (x, y, z) = ((block - 1) as f64 * 100.0, strip as f64 * 100.0, -(bench as f64) * 10.0);
    let v: Vec<[f64; 3]> = (0..8).map(|i| [x + if i & 1 == 1 { 100.0 } else { 0.0 }, y + if i >> 1 & 1 == 1 { 100.0 } else { 0.0 }, z + if i >> 2 & 1 == 1 { 10.0 } else { 0.0 }]).collect();
    let t = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let made = s.run("solid.from_mesh", json!({ "name": format!("{strip} {block} {bench}"), "layer": "Pit", "vertices": v, "triangles": t })).unwrap().outputs[0].id;
    let cells: Vec<_> = [("Strip", format!("S{strip}")), ("Block", format!("B{block}")), ("Horizon", format!("H{bench}"))].iter().map(|(k, w)| json!({ "object": made, "attribute": k, "value": w })).collect();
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
        lines[2]["lag"] = json!("2 h");
        s.run("schedule.set_dependencies", json!({ "schedule": id, "set": "", "lines": lines })).unwrap();
        check(&s, "that ramp again, another line changed");
    }
}
