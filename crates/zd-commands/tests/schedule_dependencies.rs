//! One place before another, sets and shared names (decision 0134, DP2) through the commands and the views, on a mine of
//! two pits with different names. Every case is worked out by hand.

use serde_json::json;
use zd_commands::builtin::{schedule_name_uses, schedule_release, schedule_rule_reach, schedule_setup};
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
