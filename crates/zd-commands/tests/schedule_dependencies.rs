//! One place before another, sets and shared names (decision 0134, DP2) through the commands and the views, on a mine of
//! two pits with different names. Every case is worked out by hand.

use serde_json::json;
use zd_commands::builtin::{schedule_loop, schedule_name_stacks, schedule_name_uses, schedule_names_on_pit, schedule_places, schedule_release, schedule_rule_reach, schedule_setup};
use zd_commands::{RunRecord, Session};
use zd_core::{Body, ColumnValues, ObjectId, Table};

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn part_table<'a>(s: &'a Session, id: ObjectId, part: &str) -> Option<(ObjectId, &'a Table)> {
    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { panic!("not a schedule") };
    let pid = sc.parts().into_iter().find(|(k, _)| *k == part)?.1;
    match &s.project().object(pid)?.body {
        Body::Table(t) => Some((pid, t)),
        _ => None,
    }
}

fn cells(s: &Session, id: ObjectId, part: &str, column: &str) -> Vec<String> {
    let t = part_table(s, id, part).unwrap_or_else(|| panic!("no {part}")).1;
    match t.columns.iter().find(|c| c.name == column).map(|c| &c.values) {
        Some(ColumnValues::Text(w)) => w.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        _ => vec![String::new(); t.rows()],
    }
}

/// North: strips 1, 2, 3 and 5 of one block, seams U over M over L (no M on strip 3). South: strips S10 and S20 of one
/// block, VU1, VU2 and VL. Waste then coal on each leaf, ten hours a task.
fn two_pits(s: &mut Session, deps: &str) -> ObjectId {
    let mut csv = String::from("Pit,Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t)\n");
    for (pit, strip, seams) in [("North", "1", "U M L"), ("North", "2", "U M L"), ("North", "3", "U L"), ("North", "5", "U M L"), ("South", "S10", "VU1 VU2 VL"), ("South", "S20", "VU1 VU2 VL")] {
        seams.split(' ').for_each(|seam| csv.push_str(&format!("{pit},{strip},B1,{seam},10000,5000\n")));
    }
    let t = import(s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "VU1", "VU2", "M", "L", "VL"], "fixed": true }] })).unwrap();
    let processes = import(s, "Processes", "process,field,order,digs\nWaste dig,Scheduled\\Waste\\volume,1,yes\nCoal dig,Scheduled\\Coal\\tonnes,2,yes\n");
    let rates = import(s, "Rates", "unit,process,where,rate\nEX1,Waste dig,,1000\nEX2,Waste dig,,1000\nLD1,Coal dig,,500\n");
    let equipment = import(s, "Equipment", "unit,class,calendar\nEX1,PC,Site\nEX2,PC,Site\nLD1,,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let deps = import(s, "Dependencies", deps);
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "dependencies": deps, "start": "2027-01-01" })).unwrap();
    named(s, "Base")
}

fn save_name(s: &mut Session, id: ObjectId, name: &str, places: &[&str]) -> RunRecord {
    s.run("schedule.save_name", json!({ "schedule": id, "name": name, "places": places })).unwrap()
}

fn check_said(s: &Session, id: ObjectId, part: &str) -> (bool, String) {
    let v = schedule_setup(s.project(), id).unwrap();
    let l = v.check.iter().find(|l| l.part == part).unwrap_or_else(|| panic!("no {part} line: {:?}", v.check));
    (l.ok, l.said.clone())
}

/// Lower finished on a strip before Upper on the next, in both pits by their own names, and a run that keeps to it. By
/// hand: North links 1 to 2, 2 to 3 and 3 to 5, South S10 to S20: four pairs, a link each, as coal is after waste and
/// the stack is in order. No unit starts a strip before the coal of the one before is out.
#[test]
fn one_line_holds_two_pits_by_their_own_names_and_a_run_keeps_to_it() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,from,to\nprocess order,,\ndown the stack,,\nbefore,seam: Lower,strip: +1; seam: Upper\n");
    let (ok, said) = check_said(&s, id, "dependencies");
    assert!(!ok && said.contains("no Seam is Lower, and it isn't a shared name of one"), "{said}");

    save_name(&mut s, id, "Upper", &["pit: North; seam: U", "pit: South; seam: VU1-VU2"]);
    let r = save_name(&mut s, id, "Lower", &["seam: L, VL"]);
    assert_eq!(r.messages[0], "Base: made the shared name Lower, 1 place");
    let (ok, said) = check_said(&s, id, "names");
    assert!(ok, "{said}");
    assert_eq!(said, "2 names: Upper on 8 leaves, Lower on 6 leaves.");
    let (ok, said) = check_said(&s, id, "dependencies");
    assert!(ok && said.contains("4 before"), "{said}");

    let v = schedule_release(s.setups(), s.project(), id, &[], None).unwrap();
    assert_eq!(v.lines[2].says, "Seam Lower finished before Strip +1, Seam Upper starts".replace("Seam", "seam").replace("Strip", "strip"));
    assert_eq!((v.lines[2].made, v.lines[2].needed), (4, 4));
    // Both places whole on the pit: six Lower less each pit's last, and Upper on every strip but each pit's first.
    let reach = schedule_rule_reach(s.setups(), s.project(), id, 3).unwrap();
    assert_eq!(reach.leaves, [5, 4], "{}", reach.said);

    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let Body::Table(out) = &s.project().object(named(&s, "Base output")).unwrap().body else { unreachable!() };
    let col = |c: &str| match &out.columns.iter().find(|x| x.name == c).unwrap_or_else(|| panic!("no {c}")).values {
        ColumnValues::Text(w) => w.iter().map(|w| w.clone().unwrap_or_default()).collect::<Vec<_>>(),
        ColumnValues::Number(x) => x.iter().map(|x| x.unwrap_or_default().to_string()).collect(),
    };
    let (strip, start, finish) = (col("Strip"), col("Start"), col("Finish"));
    let edge = |of: &str, last: bool| {
        let mut times: Vec<&String> = (0..out.rows()).filter(|&r| strip[r] == of).map(|r| if last { &finish[r] } else { &start[r] }).collect();
        times.sort();
        (if last { times.last() } else { times.first() }).unwrap().to_string()
    };
    for (a, b) in [("1", "2"), ("2", "3"), ("3", "5"), ("S10", "S20")] {
        assert!(edge(a, true) <= edge(b, false), "{b} starts at {} before {a} finishes at {}", edge(b, false), edge(a, true));
    }
}

/// A gap filled is said on the check and on the line: with no M on strip 3, its U stands for it.
#[test]
fn a_gap_filled_is_said_on_its_line() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,from,to\nprocess order,,\ndown the stack,,\nbefore,pit: North; seam: M,strip: +1; seam: U\n");
    let (ok, said) = check_said(&s, id, "dependencies");
    assert!(ok && said.contains("1 block without what before finishes: the next one up stands for it."), "{said}");
    let v = schedule_release(s.setups(), s.project(), id, &[], None).unwrap();
    assert_eq!((v.lines[2].gaps.up, v.lines[2].gaps.down, v.lines[2].made), (1, 0, 3));
    let v = schedule_release(s.setups(), s.project(), id, &[2], None).unwrap();
    assert_eq!((v.lines[2].gaps.up, v.lines[2].made), (0, 0));
    // The stack left out: every M task holds every U task of the next strip, coal and waste. The line's own links are
    // made again: with process order still on, coal holds waste, one a pair.
    let v = schedule_release(s.setups(), s.project(), id, &[0], None).unwrap();
    assert_eq!(v.lines[2].made, 3 * 4);
}

/// Sets and names made, renamed, moved and deleted, a rename followed everywhere in one undo, and one in use not deleted.
#[test]
fn sets_and_names_are_renamed_with_what_names_them_and_not_deleted_in_use() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,set,from,to,at,note\nprocess order,,,,,\ndown the stack,,,,,\nbefore,Dragline,seam: to Upper,strip: +1; seam: Upper-Lower,,keep the coal exposed\nacross strips,Truck,,,Upper,\n");
    save_name(&mut s, id, "Upper", &["pit: North; seam: U", "pit: South; seam: VU1, VU2"]);
    save_name(&mut s, id, "Lower", &["seam: L, VL"]);
    let r = s.run("schedule.save_set", json!({ "schedule": id, "name": "Dragline", "pits": "North" })).unwrap();
    assert_eq!(r.messages[0], "Base: made the set Dragline, used by North");
    s.run("schedule.save_set", json!({ "schedule": id, "name": "Truck", "pits": "South" })).unwrap();
    let (ok, said) = check_said(&s, id, "dependencies");
    assert!(ok, "{said}");

    let uses = schedule_name_uses(s.project(), id).unwrap();
    let of = |kind: &str, name: &str| uses.iter().find(|u| u.kind == kind && u.name == name).unwrap().uses.clone();
    assert_eq!(of("set", "Truck"), ["the rule across strips (dependencies row 4)"]);
    assert_eq!(of("name", "Upper"), ["the rule before (dependencies row 3)", "the rule across strips (dependencies row 4)"]);
    let e = s.run("schedule.delete_set", json!({ "schedule": id, "name": "truck" })).unwrap_err().to_string();
    assert!(e.contains("Truck is in use, so it isn't deleted: the rule across strips (dependencies row 4)"), "{e}");
    let e = s.run("schedule.delete_name", json!({ "schedule": id, "name": "Upper" })).unwrap_err().to_string();
    assert!(e.contains("Upper is in use, so it isn't deleted"), "{e}");

    let r = s.run("schedule.save_name", json!({ "schedule": id, "was": "upper", "name": "Top seam" })).unwrap();
    assert_eq!(r.messages[0], "Base: the shared name Upper is now Top seam, 2 places, and the 3 places that name it");
    s.run("schedule.save_set", json!({ "schedule": id, "was": "Dragline", "name": "DL" })).unwrap();
    assert_eq!(cells(&s, id, "dependencies", "from")[2], "seam: to Top seam");
    assert_eq!(cells(&s, id, "dependencies", "to")[2], "strip: +1; seam: Top seam-Lower");
    assert_eq!(cells(&s, id, "dependencies", "at")[3], "Top seam");
    assert_eq!(cells(&s, id, "dependencies", "set"), ["", "", "DL", "Truck"]);
    assert_eq!(cells(&s, id, "dependencies", "note")[2], "keep the coal exposed");
    assert!(check_said(&s, id, "dependencies").0, "{}", check_said(&s, id, "dependencies").1);
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(cells(&s, id, "names", "name"), ["Upper", "Upper", "Lower"]);
    assert_eq!(cells(&s, id, "dependencies", "from")[2], "seam: to Upper");

    // Moved in the deposit's order, its places kept.
    s.run("schedule.save_name", json!({ "schedule": id, "name": "Middle", "places": ["seam: M"], "above": "Lower" })).unwrap();
    assert_eq!(cells(&s, id, "names", "name"), ["Upper", "Upper", "Middle", "Lower"]);
    s.run("schedule.save_name", json!({ "schedule": id, "name": "Lower", "above": "Upper" })).unwrap();
    assert_eq!(cells(&s, id, "names", "name"), ["Lower", "Upper", "Upper", "Middle"]);
    let said = check_said(&s, id, "names").1;
    assert!(said.contains("The other way up from the names' order: "), "{said}");
    s.run("schedule.save_name", json!({ "schedule": id, "name": "Lower", "above": "" })).unwrap();
    assert_eq!(cells(&s, id, "names", "name"), ["Upper", "Upper", "Middle", "Lower"]);
    s.run("schedule.delete_name", json!({ "schedule": id, "name": "Middle" })).unwrap();
    assert_eq!(cells(&s, id, "names", "name"), ["Upper", "Upper", "Lower"]);

    for (command, given, why) in [
        ("schedule.save_name", json!({ "schedule": id, "name": "same", "places": ["seam: U"] }), "reads it as its own word"),
        ("schedule.save_name", json!({ "schedule": id, "name": "Rider" }), "say where Rider is"),
        ("schedule.save_name", json!({ "schedule": id, "name": "Upper", "above": "Rider" }), "there's no shared name of that"),
        ("schedule.save_name", json!({ "schedule": id, "was": "Upper", "name": "lower" }), "has a shared name lower already"),
        ("schedule.save_set", json!({ "schedule": id, "was": "Truck", "name": "Dragline" }), "has a set named Dragline already"),
        ("schedule.save_set", json!({ "schedule": id, "name": "Between pits" }), "it's where the rules in no set are"),
    ] {
        let e = s.run(command, given).unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
    }

    // A copy has its own, and what's wrong with a set is said on its own line.
    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();
    let wet = named(&s, "Wet");
    assert_ne!(part_table(&s, wet, "sets").unwrap().0, part_table(&s, id, "sets").unwrap().0);
    s.run("schedule.save_set", json!({ "schedule": wet, "name": "Truck", "pits": "South, North" })).unwrap();
    let (ok, said) = check_said(&s, wet, "sets");
    assert!(!ok && said.contains("sets row 2: North uses Dragline already"), "{said}");
    assert!(check_said(&s, id, "dependencies").0);
}

/// A page of dependencies written at once, as the pad saves it (DP3): a set's lines in the place its own had, every other
/// row as it was, one undo.
#[test]
fn a_set_s_lines_are_written_at_once_and_the_others_are_left() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,from,to\nprocess order,,\ndown the stack,,\nbefore,pit: North; seam: L,strip: +1; seam: U\n");
    for (name, pits) in [("Dragline", "North"), ("Truck", "South")] {
        s.run("schedule.save_set", json!({ "schedule": id, "name": name, "pits": pits })).unwrap();
    }
    let write = |s: &mut Session, set: &str, lines: serde_json::Value| s.run("schedule.set_dependencies", json!({ "schedule": id, "set": set, "lines": lines }));
    let r = write(&mut s, "dragline", json!([
        { "rule": "before", "from": "seam: M", "to": "strip: +1; seam: U", "note": "Middle out first" },
        { "rule": "before", "from": "seam: L", "to": "strip: +1; seam: M", "lag": "2 days" },
    ])).unwrap();
    assert_eq!(r.messages[0], "Base: Dragline's dependencies written, 2 lines");
    write(&mut s, "Truck", json!([{ "rule": "before", "from": "seam: VL", "to": "strip: +1; seam: VU1" }])).unwrap();
    assert_eq!(cells(&s, id, "dependencies", "set"), ["", "", "", "Dragline", "Dragline", "Truck"]);

    // Fewer lines, in the same place: Truck's row and those for every pit stay.
    let r = write(&mut s, "Dragline", json!([{ "Rule": "before", "from": "seam: L", "to": "strip: +1; seam: U", "on": false, "set": "Dragline" }])).unwrap();
    assert_eq!(r.messages[0], "Base: Dragline's dependencies written, 1 line in place of 2");
    assert_eq!(cells(&s, id, "dependencies", "set"), ["", "", "", "Dragline", "Truck"]);
    assert_eq!(cells(&s, id, "dependencies", "from"), ["", "", "pit: North; seam: L", "seam: L", "seam: VL"]);
    assert_eq!(cells(&s, id, "dependencies", "on"), ["", "", "", "no", ""]);
    assert_eq!(cells(&s, id, "dependencies", "note"), [""; 5]);
    s.undo().unwrap();
    assert_eq!(cells(&s, id, "dependencies", "note"), ["", "", "", "Middle out first", "", ""]);

    // Those for every pit; and a set left with none.
    let r = write(&mut s, "", json!([{ "rule": "process order" }, { "rule": "down the stack" }])).unwrap();
    assert_eq!(r.messages[0], "Base: the dependencies for every pit written, 2 lines in place of 3");
    write(&mut s, "Dragline", json!([])).unwrap();
    assert_eq!(cells(&s, id, "dependencies", "rule"), ["process order", "down the stack", "before"]);
    let (ok, said) = check_said(&s, id, "dependencies");
    assert!(ok && said.contains("1 before"), "{said}");

    for (set, lines, why) in [
        ("Shovel", json!([]), "Base has no set named Shovel: make it first"),
        ("Dragline", json!([]), "Base has none of Dragline's dependencies to take away"),
        ("Truck", json!([{ "rule": "before", "seam": "VL" }]), "Truck's dependencies, line 1: seam isn't a column of the dependencies"),
        ("Truck", json!([{ "rule": "before" }, { "rule": "before", "set": "Dragline" }]), "Truck's dependencies, line 2: it's of the set Dragline"),
    ] {
        let e = write(&mut s, set, lines).unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
    }
}

/// A scenario with no dependencies table goes by three rules. A set's first lines are put after those, written out, so no
/// pit loses them; those for every pit take their place.
#[test]
fn the_three_rules_stay_when_a_set_s_lines_are_a_scenario_s_first() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule\nprocess order\n");
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dependencies": null } })).unwrap();
    assert!(part_table(&s, id, "dependencies").is_none());
    s.run("schedule.save_set", json!({ "schedule": id, "name": "Dragline", "pits": "North" })).unwrap();
    let line = json!([{ "rule": "before", "from": "seam: L", "to": "strip: +1; seam: U" }]);
    s.run("schedule.set_dependencies", json!({ "schedule": id, "set": "Dragline", "lines": line })).unwrap();
    assert_eq!(cells(&s, id, "dependencies", "rule"), ["process order", "down the stack", "along the strip", "before"]);
    assert_eq!(cells(&s, id, "dependencies", "set"), ["", "", "", "Dragline"]);
    s.undo().unwrap();
    assert!(part_table(&s, id, "dependencies").is_none());
    let r = s.run("schedule.set_dependencies", json!({ "schedule": id, "lines": line })).unwrap();
    assert_eq!(r.messages[0], "Base: the dependencies for every pit written, 1 line");
    assert_eq!(cells(&s, id, "dependencies", "rule"), ["before"]);
}

/// A solid a leaf of `two_pits`, by its words.
fn solid(s: &mut Session, words: [&str; 4]) -> ObjectId {
    let name = words.join(" ");
    let vertices = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 10.0]];
    let id = s.run("solid.from_mesh", json!({ "name": name, "layer": "Blocks", "vertices": vertices, "triangles": [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]] })).unwrap().outputs[0].id;
    let cells: Vec<serde_json::Value> = ["pit", "strip", "block", "seam"].iter().zip(words).map(|(k, w)| json!({ "object": id, "attribute": k, "value": w })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    id
}

/// Two lines each the other way round are a loop: refused, both rows named, and its blocks and each line's are still there
/// to show. By hand: L on strip 1 before U on strip 2, and U on strip 2 before U on strip 1. Down the stack holds strip
/// 1's L after its U, so the loop goes through U, M and L of strip 1 and U of strip 2: M between them on the stack.
#[test]
fn a_loop_names_its_lines_and_shows_its_blocks() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let deps = "rule,from,to\nprocess order,,\ndown the stack,,\nbefore,pit: North; strip: 1; seam: L,pit: North; strip: 2; seam: U\n";
    let id = two_pits(&mut s, deps);
    let mut leaves = Vec::new();
    for words in [["North", "1", "B1", "U"], ["North", "1", "B1", "M"], ["North", "1", "B1", "L"], ["North", "2", "B1", "U"], ["North", "2", "B1", "L"], ["South", "S10", "B1", "VU1"]] {
        leaves.push(solid(&mut s, words).to_string());
    }
    assert!(schedule_loop(s.setups(), s.project(), id).unwrap().is_none());
    s.run("schedule.set_dependencies", json!({ "schedule": id, "lines": [
        { "rule": "process order" },
        { "rule": "down the stack" },
        { "rule": "before", "from": "pit: North; strip: 1; seam: L", "to": "pit: North; strip: 2; seam: U" },
        { "rule": "before", "from": "pit: North; strip: 2; seam: U", "to": "pit: North; strip: 1; seam: U" },
    ] })).unwrap();
    let (ok, said) = check_said(&s, id, "dependencies");
    assert!(!ok && said.starts_with("dependencies make a loop"), "{said}");
    let l = schedule_loop(s.setups(), s.project(), id).unwrap().expect("a loop");
    assert_eq!(l.rows, [1, 2, 3, 4]);
    let mut shown = l.reach.ids.clone();
    shown.sort();
    let mut want = leaves[..4].to_vec();
    want.sort();
    assert_eq!(shown, want);
    // A line in it still shows its own two places.
    let line = schedule_rule_reach(s.setups(), s.project(), id, 4).unwrap();
    assert_eq!(line.leaves, [1, 1], "{}", line.said);
}

/// Picked solids as places, the table's own words; none for a solid it hasn't, and read while the check doesn't pass.
#[test]
fn picked_solids_are_places_in_the_table() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,from,to\nbefore,seam: Nowhere,seam: U\n");
    let (a, b) = (solid(&mut s, ["north", "1", "B1", "u"]), solid(&mut s, ["North", "4", "B1", "U"]));
    assert_eq!(schedule_places(s.project(), id, &[b, a]).unwrap(), [vec![], ["North", "1", "B1", "U"].map(String::from).to_vec()]);
}

/// Every name written at once: a name given another word for the same places is followed where it's used, one still in
/// use isn't taken away, a planner's own column stays with its place, and it's one undo.
#[test]
fn every_name_is_written_at_once_and_a_rename_followed() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,from,to\nprocess order,,\ndown the stack,,\nbefore,seam: Lower,strip: +1; seam: to Upper\n");
    let write = |s: &mut Session, names: &[(&str, &str)]| s.run("schedule.set_names", json!({ "schedule": id, "names": names.iter().map(|(name, place)| json!({ "name": name, "place": place })).collect::<Vec<_>>() }));
    let r = write(&mut s, &[("Upper", "pit: North; seam: U"), ("Upper", "pit: South; seam: VU1-VU2"), ("Lower", "seam: L, VL")]).unwrap();
    assert_eq!(r.messages[0], "Base: 2 shared names written, 3 places");
    let (ok, said) = check_said(&s, id, "names");
    assert!(ok && said == "2 names: Upper on 8 leaves, Lower on 6 leaves.", "{said}");
    let (names_id, t) = part_table(&s, id, "names").unwrap();
    let rows: Vec<Vec<String>> = (0..t.rows()).map(|r| vec![cells(&s, id, "names", "name")[r].clone(), cells(&s, id, "names", "where")[r].clone(), format!("from log {r}")]).collect();
    s.run("table.set_rows", json!({ "table": names_id, "columns": ["name", "where", "note"], "rows": rows })).unwrap();

    // The places in another order and spacing are the same places; a name new beside it isn't it.
    let r = write(&mut s, &[("Middle", "pit: North; seam: M"), ("Top", "seam: VU1-VU2; pit: South"), ("Top", "pit:North; seam:U"), ("Lower", "seam: L, VL")]).unwrap();
    assert_eq!(r.messages[0], "Base: 3 shared names written, 4 places; Upper is now Top, and the one place that names it");
    assert_eq!(cells(&s, id, "dependencies", "to")[2], "strip: +1; seam: to Top");
    assert_eq!(cells(&s, id, "names", "name"), ["Middle", "Top", "Top", "Lower"]);
    assert_eq!(cells(&s, id, "names", "note"), ["", "from log 1", "from log 0", "from log 2"]);
    s.undo().unwrap();
    assert_eq!(cells(&s, id, "names", "name"), ["Upper", "Upper", "Lower"]);
    assert_eq!(cells(&s, id, "dependencies", "to")[2], "strip: +1; seam: to Upper");

    let refused = |r: Result<RunRecord, zd_commands::CommandError>| r.unwrap_err().to_string();
    let e = refused(write(&mut s, &[("Upper", "pit: North; seam: U")]));
    assert!(e.contains("Lower is in use, so it isn't taken away: the rule before (dependencies row 3)"), "{e}");
    let e = refused(write(&mut s, &[("Upper", "pit: North; seam: U"), ("Lower", "")]));
    assert!(e.contains("names row 2: say where Lower is"), "{e}");
    let e = refused(write(&mut s, &[("a, b", "seam: U")]));
    assert!(e.contains("names row 1: ") && e.contains("can't be a name"), "{e}");
}

/// The picture says what each pit stacks, and the names it suggests, taken, leave nothing without one. By hand: both pits
/// stack three seams and no partings, so South's are matched to North's top down.
#[test]
fn suggested_names_taken_leave_nothing_without_one() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,from,to\nprocess order,,\ndown the stack,,\n");
    let v = schedule_name_stacks(s.setups(), s.project(), id).unwrap();
    let l = &v.levels[0];
    assert_eq!((l.level.as_str(), l.agree, l.unnamed, l.stretches.len()), ("Seam", false, 11 + 6, 2));
    let places: Vec<(&str, &str)> = l.suggested.iter().map(|x| (x.name.as_str(), x.place.as_str())).collect();
    assert_eq!(places, [("U", "pit: North; seam: U"), ("U", "pit: South; seam: VU1"), ("M", "pit: North; seam: M"), ("M", "pit: South; seam: VU2"), ("L", "pit: North; seam: L"), ("L", "pit: South; seam: VL")]);
    assert_eq!(l.stretches[1].words[0].place, "pit: South; seam: VU1");
    let names: Vec<_> = l.suggested.iter().map(|x| json!({ "name": x.name, "place": x.place })).collect();
    s.run("schedule.set_names", json!({ "schedule": id, "names": names })).unwrap();
    let v = schedule_name_stacks(s.setups(), s.project(), id).unwrap();
    assert!(v.refused.is_empty() && v.levels[0].unnamed == 0 && v.levels[0].suggested.is_empty());
    assert_eq!(v.names.iter().map(|n| (n.name.as_str(), n.leaves)).collect::<Vec<_>>(), [("U", 6), ("M", 5), ("L", 6)]);
    assert!(check_said(&s, id, "names").0);
    // A row that can't be read is said by its row, and the rest are drawn.
    let table = part_table(&s, id, "names").unwrap().0;
    s.run("table.set_rows", json!({ "table": table, "columns": ["name", "where"], "rows": [["U", "seam: U"], ["same", "seam: VU1"], ["M", "seam: Q"], ["L", "seam: L"]] })).unwrap();
    let v = schedule_name_stacks(s.setups(), s.project(), id).unwrap();
    assert_eq!(v.refused.iter().map(|r| r.0).collect::<Vec<_>>(), [2, 3]);
    assert_eq!(v.names.len(), 2);
}

/// The page's notes are kept with their rows, one on a row of its own too, and read as no name.
#[test]
fn a_note_on_the_names_is_kept() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,from,to\nprocess order,,\n");
    let names = json!([{ "name": "", "place": "", "note": "From the 2026 model" }, { "name": "Upper", "place": "pit: North; seam: U", "note": "Top ply only" }, { "name": "Upper", "place": "pit: South; seam: VU1" }]);
    s.run("schedule.set_names", json!({ "schedule": id, "names": names })).unwrap();
    assert_eq!(cells(&s, id, "names", "note"), ["From the 2026 model", "Top ply only", ""]);
    let v = schedule_name_stacks(s.setups(), s.project(), id).unwrap();
    assert_eq!((v.names.len(), v.names[0].leaves, v.refused.len()), (1, 4 + 2, 0));
    // Nothing at all is still refused.
    assert!(s.run("schedule.set_names", json!({ "schedule": id, "names": [{ "name": "", "place": "" }] })).is_err());
}

/// A level's names on the pit: each solid's name, and the ones that want one.
#[test]
fn names_and_places_without_one_are_on_the_pit() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let id = two_pits(&mut s, "rule,from,to\nprocess order,,\n");
    let (u, m, v) = (solid(&mut s, ["North", "1", "B1", "U"]), solid(&mut s, ["North", "1", "B1", "M"]), solid(&mut s, ["South", "S10", "B1", "VU1"]));
    save_name(&mut s, id, "Middle", &["pit: North; seam: M"]);
    save_name(&mut s, id, "Upper", &["pit: North; seam: U"]);
    let p = schedule_names_on_pit(s.setups(), s.project(), id, "seam").unwrap();
    let of = |x: ObjectId| p.ids.iter().position(|i| *i == x.to_string()).map(|i| p.of[i]);
    assert_eq!((p.names.as_slice(), of(m), of(u), of(v)), (["Middle".to_string(), "Upper".to_string()].as_slice(), Some(0), Some(1), Some(-1)));
    // Named: three M and four U; the rest: four L and South's six.
    assert_eq!(p.leaves, [3 + 4, 4 + 6]);
    assert!(schedule_names_on_pit(s.setups(), s.project(), id, "Bench").is_err());
}
