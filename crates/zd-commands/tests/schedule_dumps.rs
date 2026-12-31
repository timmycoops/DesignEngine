//! A scenario's waste to its dumps through the commands (decision 0139, DH1), against answers worked out by hand. Volumes are
//! held to a thousandth of a cube and hours to a millionth.
//!
//! Three pit strips of 100,000, 60,000 and 40,000 BCM, dug by one digger at 1,000 BCM/h round the clock from 1 January 2027.
//! Dump strip 1 has two lifts of 100,000 m³ and is open; dump strip 2, one of 100,000 m³, opens once pit strip 2 is dug.
//! A BCM makes 1.25 m³. Strip 1 fills the first lift with 80,000 BCM by 80 h and puts 20,000 in the second by 100 h; strip 2
//! puts its 60,000 BCM, 75,000 m³, on that, just filling it, by 160 h; which opens dump strip 2 for the last 40,000 by 200 h.

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{CaseChange, DumpChoicesView, schedule_case_output, schedule_case_played, schedule_dump_choices, schedule_dump_rise, schedule_dumps_page, schedule_case_swaps, schedule_period_trace, schedule_path_tasks, schedule_report, schedule_results, schedule_setup, schedule_task, schedule_tree, schedule_try_changes, ReportAsk};
use zd_core::{Body, ColumnValues, ObjectId, Table};

const WASTE: &str = "Scheduled\\Waste\\volume";
const TIPS: [&str; 8] = ["process", "where", "dumps", "from", "to", "pick", "swell", "note"];
const RELEASES: [&str; 9] = ["dump", "after", "process", "after dump", "lag", "from", "ramp", "up", "note"];

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn found(s: &Session, name: &str) -> Option<ObjectId> {
    s.project().objects().find(|o| o.name == name).map(|o| o.id)
}

fn named(s: &Session, name: &str) -> ObjectId {
    found(s, name).unwrap_or_else(|| panic!("no {name}"))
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

/// A table's rows, the last cells of each left out where they're empty.
fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    let rows: Vec<Vec<&str>> = rows.iter().map(|r| (0..columns.len()).map(|k| r.get(k).copied().unwrap_or_default()).collect()).collect();
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
}

fn levels(s: &mut Session, table: ObjectId, levels: &[&str]) {
    let levels: Vec<_> = levels.iter().map(|l| json!({ "name": l })).collect();
    s.run("table.levels", json!({ "table": table, "levels": levels })).unwrap();
}

/// The mine above as the scenario Base, its dumps picked and its lines and releases made and filled.
fn mine() -> (Session, ObjectId) {
    mine_called("Block", "Lift")
}

/// The same with the pit's and the dumps' second levels called something else.
fn mine_called(block: &str, lift: &str) -> (Session, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let t = import(&mut s, "Reserves", &format!("Strip,{block},{WASTE} (m3)\nS1,B1,100000\nS2,B1,60000\nS3,B1,40000\n"));
    levels(&mut s, t, &["Strip", block]);
    let d = import(&mut s, "Spoil", &format!("Strip,{lift},room (m3)\nS1,L1,100000\nS1,L2,100000\nS2,L1,100000\n"));
    levels(&mut s, d, &["Strip", lift]);
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nWaste dig,{WASTE},1,yes\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    assert!(found(&s, "Base where waste goes").is_none(), "made when asked for, not with every scenario");
    s.run("schedule.make_part", json!({ "schedule": id, "part": "tips" })).unwrap();
    s.run("schedule.make_part", json!({ "schedule": id, "part": "releases" })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d } })).unwrap();
    let (tips, releases) = (named(&s, "Base where waste goes"), named(&s, "Base dump releases"));
    rows(&mut s, tips, &TIPS, &[&["Waste dig", "", "", "", "", "", ""]]);
    rows(&mut s, releases, &RELEASES, &[&["strip: S2", "strip: same", "", "", "", ""]]);
    (s, id)
}

fn run(s: &mut Session, id: ObjectId) -> String {
    s.run("schedule.run", json!({ "schedule": id })).unwrap().messages.join("\n")
}

#[test]
fn waste_fills_the_dumps_and_the_run_says_where_each_part_went() {
    let (mut s, id) = mine();
    let view = schedule_setup(s.project(), id).unwrap();
    assert!(view.ready, "{:?}", view.check);
    let line = view.check.iter().find(|l| l.part == "dumps").unwrap();
    assert!(line.ok && line.said.contains("250,000 m³") && line.said.contains("300,000 m³"), "{}", line.said);
    let said = run(&mut s, id);
    assert!(said.contains("Base: 3 tasks on 1 units") && said.contains("Dumps: 250,000 m³ tipped in 3 of 3 dump blocks, 83 % of their 300,000 m³") && said.contains("Waste dig: 200,000 m3") && said.contains("equal to the table's total"), "{said}");

    let out = table(&s, "Base output");
    assert_eq!(words(&out, "Strip"), ["S1", "S1", "S2", "S3"]);
    assert_eq!(words(&out, "Dump to"), ["S1 › L1", "S1 › L2", "S1 › L2", "S2 › L1"]);
    near(&numbers(&out, "Finish hour"), &[80.0, 100.0, 160.0, 200.0], 1e-6);
    near(&numbers(&out, "Tipped"), &[100_000.0, 25_000.0, 75_000.0, 50_000.0], 1e-3);
    near(&numbers(&out, "Done\\Waste dig"), &[80_000.0, 20_000.0, 60_000.0, 40_000.0], 1e-3);

    let filled = table(&s, "Base dumps filled");
    assert_eq!(words(&filled, "Full"), ["2027-01-04 08:00", "2027-01-07 16:00", ""]);
    assert_eq!(words(&filled, "Opened")[2], "2027-01-07 16:00");
    near(&numbers(&filled, "Tipped"), &[100_000.0, 100_000.0, 50_000.0], 1e-3);

    // The figures by day, a month traced and a path's tasks all count strip 1 as the one task it is.
    let r = schedule_results(s.project(), id).unwrap().unwrap();
    assert_eq!((r.tasks.start.len(), r.unit_hours[0].tasks), (4, 3), "strip 1's one task is in two pieces");
    let total: f64 = r.periods.iter().find(|p| p.what == "by month").unwrap().done[0].iter().sum();
    near(&[total], &[200_000.0], 1e-3);
    let month = schedule_period_trace(s.project(), id, "by month", 0, "Waste dig").unwrap();
    assert!(month.checks[..2].iter().all(|c| c.ok) && month.checks.iter().any(|c| c.said.starts_with("3 tasks, in 4 pieces by the dump each went to, dig 200,000")), "{:?}", month.checks);
    let tasks = schedule_path_tasks(s.setups(), s.project(), id, "EX1", None, None, 10).unwrap();
    let first = tasks.rows[0].dug.as_ref().unwrap();
    assert_eq!((tasks.dug, first.start.as_str(), first.finish.as_str(), &tasks.stale), (3, "2027-01-01 00:00", "2027-01-05 04:00", &None));

    // Its tree has the dumps as an input it reads; a copy reads the same ones, with its own lines.
    let tree = schedule_tree(s.setups(), s.project());
    assert!(tree.inputs.iter().any(|i| i.role == "dumps" && i.name == "Spoil" && i.readers == ["Base"]));
    s.run("schedule.copy", json!({ "schedule": id, "name": "Copy" })).unwrap();
    let copy = named(&s, "Copy");
    run(&mut s, copy);
    assert_eq!(table(&s, "Copy output"), out);
    let again = std::env::temp_dir().join(format!("zd-dumps-{}.zdp", std::process::id()));
    s.save(&again).unwrap();
    let opened = Session::open(&again).unwrap();
    assert_eq!((table(&opened, "Base output"), table(&opened, "Base dumps filled")), (out, filled));
    drop(opened);
    std::fs::remove_file(&again).unwrap();

    // Run again its tables are revised, not made again; without dumps the second goes, and nothing says where waste went.
    let kept = named(&s, "Base dumps filled");
    run(&mut s, id);
    assert_eq!(named(&s, "Base dumps filled"), kept);
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": null, "tips": null, "releases": null } })).unwrap();
    let said = run(&mut s, id);
    assert!(!said.contains("Dumps:") && found(&s, "Base dumps filled").is_none());
    let bare = table(&s, "Base output");
    assert!(bare.column("Dump to").is_none());
    near(&numbers(&bare, "Finish hour"), &[100.0, 160.0, 200.0], 1e-6);
    s.undo().unwrap();
    assert!(found(&s, "Base dumps filled").is_some(), "one undo puts both back");
}

/// A view without how long it took to work out.
fn untimed(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(m) => {
            m.retain(|k, _| k != "ms" && !k.ends_with("_ms") && k != "ran_at");
            m.values_mut().for_each(untimed);
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(untimed),
        _ => {}
    }
}

/// What every view of a run says, its objects by name rather than id, and when it was run and how long it took left out.
fn seen(s: &Session, id: ObjectId) -> serde_json::Value {
    let p = s.project();
    let task = |k| serde_json::to_value(schedule_task(p, id, k).unwrap()).unwrap();
    let mut all = json!({
        "results": schedule_results(p, id).unwrap().unwrap(),
        "tasks": [task(0), task(3)],
        "traced": schedule_period_trace(p, id, "by month", 0, "Waste dig").unwrap(),
        "path": schedule_path_tasks(s.setups(), p, id, "EX1", None, None, 10).unwrap(),
        "dumps": schedule_dumps_page(s.setups(), p, id).unwrap(),
        "rise": schedule_dump_rise(p, id).unwrap(),
        "report": schedule_report(s.setups(), p, id, &ReportAsk::default()).unwrap(),
    });
    untimed(&mut all);
    let said = p.objects().fold(all.to_string(), |w, o| w.replace(&o.id.to_string(), &o.name));
    serde_json::from_str(&said).unwrap()
}

/// Where two views first differ, for a failure to say.
fn apart(a: &serde_json::Value, b: &serde_json::Value, at: String) -> Option<String> {
    use serde_json::Value::{Array, Object};
    match (a, b) {
        (Object(x), Object(y)) if x.keys().eq(y.keys()) => x.iter().find_map(|(k, v)| apart(v, &y[k], format!("{at}.{k}"))),
        (Array(x), Array(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().find_map(|(k, (v, w))| apart(v, w, format!("{at}[{k}]"))),
        _ => (a != b).then(|| format!("{at}: {a} against {b}")),
    }
}

/// A level called what a run's own columns are, in the pit or the dumps, is no trouble: every view says what it does of
/// the same mine with its levels called Cutback and Tier, but for those two names.
#[test]
fn a_level_may_be_called_what_the_output_s_own_columns_are() {
    let (mut s, id) = mine_called("Cutback", "Tier");
    run(&mut s, id);
    let plain = seen(&s, id).to_string();
    let pairs = [("Unit", "Full"), ("Process", "Why"), ("Start", "Last load"), ("Finish", "Opened"), ("Hours", "Tipped"), ("Rate", "First load"), ("Why", "Dump to"), ("Path", "Unit"), ("unit", "full"), ("Dump to", "Process"), ("Tipped", "Start")];
    for (block, lift) in pairs {
        let (mut s, id) = mine_called(block, lift);
        run(&mut s, id);
        let want = plain.replace("Cutback", block).replace("cutback", &block.to_lowercase()).replace("Tier", lift).replace("tier", &lift.to_lowercase());
        assert_eq!(apart(&seen(&s, id), &serde_json::from_str(&want).unwrap(), format!("{block} and {lift}")), None);
        let out = table(&s, "Base output");
        assert_eq!((words(&out, &format!("{block} (level)")), &out.level_names()[3..]), (vec!["B1".to_string(); 4], &[format!("{block} (level)")][..]));
    }
}

/// The Dumps page of the mine started on 29 January, so its first 72 h are January's: 72,000 BCM, 90,000 m³, all in the
/// bottom lift, the one dump block open by then with 10,000 m³ of its room left. By the end, at 200 h, all three are open,
/// 300,000 m³ less the 250,000 in them.
#[test]
fn the_dumps_page_says_what_goes_where_and_the_room_open_each_month() {
    let (mut s, id) = mine();
    let calendars = named(&s, "Calendars");
    rows(&mut s, calendars, &["calendar", "from", "hours"], &[&["Site", "2027-01-29", "24"]]);
    let page = |s: &Session| schedule_dumps_page(s.setups(), s.project(), id).unwrap();
    let p = page(&s);
    assert!(p.read && p.run.is_none() && p.stale.is_none() && p.unsent.is_empty());
    assert_eq!((p.levels.join(" "), p.blocks, p.unheld), ("Strip Lift".to_string(), 3, 2));
    near(&[p.room, p.needs], &[300_000.0, 250_000.0], 1e-3);
    let [line] = p.lines.as_slice() else { panic!("one line") };
    assert_eq!((line.row, line.tasks, line.first, line.blocks), (1, 3, 3, 3));
    near(&[line.bcm, line.loose, line.room], &[200_000.0, 250_000.0, 300_000.0], 1e-3);
    let [release] = p.releases.as_slice() else { panic!("one release") };
    assert_eq!((release.row, release.blocks, release.tasks, release.dumps, release.places), (1, 1, 1, 0, 1));
    assert_eq!(release.said, [("S2 › L1".to_string(), "Waste dig on S2 › B1".to_string())]);

    run(&mut s, id);
    let p = page(&s);
    assert!(p.stale.is_none(), "{:?}", p.stale);
    let r = p.run.unwrap();
    assert_eq!((r.groups.clone(), r.units.clone(), r.nowhere), (vec!["S1".to_string(), "S2".into()], vec!["EX1".to_string()], Some((0, 0.0))));
    assert_eq!(r.level, "Strip", "the level whose legend has the dumps' colours");
    let month = &r.periods[0];
    assert_eq!((month.what, month.labels.len()), ("month", 2));
    near(&month.bcm.concat(), &[72_000.0, 88_000.0, 0.0, 40_000.0], 1e-3);
    near(&month.loose.concat(), &[90_000.0, 110_000.0, 0.0, 50_000.0], 1e-3);
    near(&month.open, &[10_000.0, 50_000.0], 1e-3);
    near(&month.stood[0], &[0.0, 0.0], 1e-6);
    for p in &r.periods {
        near(&[p.bcm.concat().iter().sum(), p.loose.concat().iter().sum()], &[200_000.0, 250_000.0], 1e-3);
    }
    assert_eq!((r.blocks.name.join(", ").as_str(), r.blocks.group.as_slice()), ("S1 › L1, S1 › L2, S2 › L1", &[0, 0, 1][..]));

    // A cube a BCM of 1.6: dump strip 1 is full at 125 h with 25,000 BCM of pit strip 2 dug, so 35,000 of it and all of
    // strip 3 are left, and dump strip 2 says what it waited for. Waste with no line is said, with where it is.
    let tips = named(&s, "Base where waste goes");
    rows(&mut s, tips, &TIPS, &[&["Waste dig", "strip: S1-S2", "", "", "", "", "1.6"]]);
    assert!(page(&s).stale.unwrap().contains("where waste goes has changed since"));
    run(&mut s, id);
    let p = page(&s);
    let r = p.run.unwrap();
    assert_eq!(r.nowhere.map(|n| (n.0, (n.1 / 1e3).round())), Some((1, 35.0)));
    assert_eq!(r.blocks.why[2], "Not open: Waste dig on S2 › B1 isn't done (releases row 1).");
    let [none] = p.unsent.as_slice() else { panic!("strip 3's") };
    assert_eq!((none.process.as_str(), none.tasks, none.place.as_deref()), ("Waste dig", 1, Some("strip: S3; block: B1")));
    near(&[none.bcm, p.needs], &[40_000.0, 256_000.0], 1e-3);
}

/// Where the digger could tip through the run, with dump strip 2 opening a day after pit strip 2 is dug: it stands from
/// 160 h to 184 h.
#[test]
fn a_digger_s_dumps_at_an_hour_say_which_were_open_and_why_the_rest_were_not() {
    let (mut s, id) = mine();
    let releases = named(&s, "Base dump releases");
    rows(&mut s, releases, &RELEASES, &[&["strip: S2", "strip: same", "", "", "1 day", ""]]);
    assert!(schedule_dump_choices(s.setups(), s.project(), id, "EX1", 0.0, 9).unwrap_err().contains("hasn't been run"));
    run(&mut s, id);
    let at = |s: &Session, hour: f64| schedule_dump_choices(s.setups(), s.project(), id, "ex1", hour, 9).unwrap();
    let said = |v: &DumpChoicesView| v.choices.iter().map(|c| format!("{} {} {:.0}: {}", c.dump, c.state, c.left, c.why.clone().unwrap_or_default())).collect::<Vec<_>>();
    let v = at(&s, 10.0);
    assert_eq!((v.at.as_str(), v.task.as_str(), v.standing, v.open, v.shut), ("2027-01-01 00:00", "Waste dig on S1 › B1", false, 1, 2));
    assert_eq!(said(&v), ["S1 › L1 used 100000: ", "S1 › L2 shut 100000: S1 › L1 wasn't full until 2027-01-04 08:00, the one below it", "S2 › L1 shut 100000: Waste dig on S2 › B1 wasn't done until 2027-01-07 16:00 (releases row 1)"]);
    let v = at(&s, 120.0);
    assert_eq!(said(&v)[..2], ["S1 › L2 used 75000: ", "S1 › L1 shut 0: Full"], "strip 1's 25,000 m³ is in it");
    let v = at(&s, 170.0);
    assert!(v.standing && v.open == 0 && v.at == "2027-01-08 02:00" && v.task == "Waste dig on S3 › B1");
    assert_eq!(said(&v)[2], "S2 › L1 shut 100000: Settling until 2027-01-08 16:00 (releases row 1)");
    assert_eq!(at(&s, 190.0).choices[0].state, "used");
    let v = at(&s, 300.0);
    assert!(v.task.is_empty() && v.choices.is_empty());
    let r = schedule_dumps_page(s.setups(), s.project(), id).unwrap().run.unwrap();
    near(&r.periods[0].stood[0], &[24.0], 1e-6);
    // Only the nearest few are given, and all are counted.
    let v = schedule_dump_choices(s.setups(), s.project(), id, "EX1", 10.0, 1).unwrap();
    assert_eq!((v.choices.len(), v.shut), (2, 2));
    rows(&mut s, releases, &RELEASES, &[&["strip: S2", "strip: same", "", "", "2 days", ""]]);
    assert!(schedule_dump_choices(s.setups(), s.project(), id, "EX1", 10.0, 9).unwrap_err().contains("run it again"));
}

/// The dumps' solids are found by their words, and each load fills its part of its block's room; a case of 1.6 to the BCM
/// is played with its own loads, never the scenario's.
#[test]
fn the_dumps_rise_by_what_was_tipped_in_them_and_a_case_s_by_its_own() {
    let (mut s, id) = mine();
    let mut solids = Vec::new();
    for (strip, lift, x) in [("S1", "L1", 0.0), ("S2", "L1", 100.0), ("S7", "L1", 200.0)] {
        let v: Vec<[f64; 3]> = (0..8).map(|i| [x + if i & 1 == 1 { 100.0 } else { 0.0 }, if i >> 1 & 1 == 1 { 100.0 } else { 0.0 }, if i >> 2 & 1 == 1 { 10.0 } else { 0.0 }]).collect();
        let t = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        let made = s.run("solid.from_mesh", json!({ "name": format!("{strip} {lift}"), "layer": "dumps", "vertices": v, "triangles": t })).unwrap().outputs[0].id;
        let cells: Vec<_> = [("Strip", strip), ("Lift", lift)].iter().map(|(k, w)| json!({ "object": made, "attribute": k, "value": w })).collect();
        s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
        solids.push(made.to_string());
    }
    assert!(schedule_dump_rise(s.project(), id).unwrap().ids.is_empty(), "no run, nothing to play");
    run(&mut s, id);
    let v = schedule_dump_rise(s.project(), id).unwrap();
    let mut found: Vec<(String, u32)> = v.ids.iter().map(ToString::to_string).zip(v.block).collect();
    found.sort_by_key(|f| f.1);
    assert_eq!(found, [(solids[0].clone(), 0), (solids[1].clone(), 2)], "S7 isn't a dump of the table");
    assert_eq!((v.layers.len(), v.to), (1, vec![0, 1, 1, 2]));
    assert_eq!((v.units.len(), v.unit), (1, vec![0; 4]), "one digger sent them all");
    near(&v.start, &[0.0, 80.0, 100.0, 160.0], 1e-6);
    near(&v.finish, &[80.0, 100.0, 160.0, 200.0], 1e-6);
    near(&v.share, &[1.0, 0.25, 0.75, 0.5], 1e-9);

    s.run("schedule.make_part", json!({ "schedule": id, "part": "cases" })).unwrap();
    let cases = named(&s, "Base cases");
    let Body::Table(t) = &s.project().object(cases).unwrap().body else { panic!("cases") };
    let columns: Vec<String> = t.columns.iter().map(|c| c.name.clone()).collect();
    let row: Vec<&str> = columns.iter().map(|c| match c.as_str() { "case" => "Swells", "part" => "tips", "column" => "swell", "how" => "to", "to" => "1.6", _ => "" }).collect();
    s.run("table.set_rows", json!({ "table": cases, "columns": columns, "rows": [row] })).unwrap();
    let played = schedule_case_played(s.setups(), s.project(), id, "Swells").unwrap();
    let v = schedule_dump_rise(&played, id).unwrap();
    near(&v.finish, &[62.5, 100.0, 125.0], 1e-6);
    near(&v.share, &[1.0, 0.6, 0.4], 1e-9);
    assert_eq!(schedule_dumps_page(s.setups(), &played, id).unwrap().run.unwrap().nowhere.unwrap().0, 2);
}

fn of(part: &str, place: &str, column: &str, how: &str, to: &str) -> CaseChange {
    CaseChange { part: part.into(), place: place.into(), column: column.into(), how: how.into(), to: to.into(), ..CaseChange::default() }
}

/// A case's change to the dumps digs what the scenario set up that way does, to the last digit; and by hand: waste that
/// swells to 1.6 fills dump strip 1 with 125,000 BCM, before pit strip 2 is dug and opens the other, so it stops there; 24 h more before dump strip 2 opens
/// ends it at 224 h; other dumps, a block of 400,000 m³ and one of a cube, take it all by 200 h.
#[test]
fn a_case_of_the_dumps_is_the_scenario_set_up_that_way() {
    type Typed = Box<dyn Fn(&mut Session, ObjectId)>;
    let tips = |row: &'static [&'static str]| -> Typed { Box::new(move |s, _| rows(s, named(s, "Base where waste goes"), &TIPS, &[row])) };
    let releases = |row: &'static [&'static str]| -> Typed { Box::new(move |s, _| rows(s, named(s, "Base dump releases"), &RELEASES, &[row])) };
    let all: Vec<(CaseChange, Typed, f64, usize)> = vec![
        (of("tips", "", "swell", "to", "1.6"), tips(&["Waste dig", "", "", "", "", "", "1.6"]), 125.0, 3),
        (of("Where waste goes", "", "pick", "to", "order"), tips(&["Waste dig", "", "", "", "", "order", ""]), 200.0, 4),
        (of("Dump releases", "dump: strip: S2", "lag", "to", "1 day"), releases(&["strip: S2", "strip: same", "", "", "1 day", ""]), 224.0, 4),
        (of("releases", "", "from", "to", "2027-01-11"), releases(&["strip: S2", "strip: same", "", "", "", "2027-01-11"]), 280.0, 4),
        (of("dumps", "", "", "use", "One dump"), Box::new(|s, id| drop(s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": named(s, "One dump") } })).unwrap())), 200.0, 4),
    ];
    let with_another = || {
        let (mut s, id) = mine();
        let one = import(&mut s, "One dump", "Strip,Lift,room (m3)\nS2,L1,1\nS1,L1,400000\n");
        levels(&mut s, one, &["Strip", "Lift"]);
        (s, id)
    };
    let (s, id) = with_another();
    let swaps = schedule_case_swaps(s.setups(), s.project(), id).unwrap();
    assert_eq!(swaps.iter().map(|w| (w.part.as_str(), w.now.as_str(), w.choices.clone())).collect::<Vec<_>>(), [("dumps", "Spoil", vec!["One dump".to_string()])], "only tables of dumps are offered, never the reserves");
    let sets: Vec<Vec<CaseChange>> = all.iter().filter(|(c, ..)| c.place != "dump: strip: S2").map(|(c, ..)| vec![c.clone()]).collect();
    assert!(schedule_try_changes(s.setups(), s.project(), id, &sets).unwrap().iter().all(|f| f.figures.is_some()));
    for (mut change, typing, end, pieces) in all {
        // A cell with a colon of its own is named by its row.
        if change.place.matches(':').count() > 1 {
            change.place = "row: 1".into();
        }
        let what = format!("{change:?}");
        let case = schedule_case_output(s.setups(), s.project(), id, &[change]).unwrap_or_else(|e| panic!("{what}: {e}"));
        let (mut t, tid) = with_another();
        typing(&mut t, tid);
        run(&mut t, tid);
        let hand = table(&t, "Base output");
        assert_eq!(case.columns, hand.columns, "{what}");
        near(&numbers(&hand, "Finish hour")[pieces - 1..], &[end], 1e-6);
    }
}

/// The dumps' own columns may be worked out: room at 90 % of what's drawn. A line that names a grouping follows its name.
#[test]
fn room_may_be_a_formula_and_a_line_name_a_grouping() {
    let (mut s, id) = mine();
    let drawn = import(&mut s, "Drawn", "Strip,Lift,volume (m3)\nS1,L1,200000\nS1,L2,200000\n");
    levels(&mut s, drawn, &["Strip", "Lift"]);
    s.run("table.calculate", json!({ "table": drawn, "column": { "name": "room", "unit": "m³", "script": "def formula(row):\n    row.room = row.volume * 0.9\n", "rule": { "by": "sum" } } })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": drawn, "releases": null } })).unwrap();
    // Named on the run's own groups: the first two strips to the bottom lift, the last wherever there's room.
    let groups = schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == "groups").unwrap().id.unwrap();
    rows(&mut s, groups, &["grouping", "group", "how", "value", "where", "order"], &[&["Area", "North", "range", "strip: S1-S2"], &["Area", "South", "range", ""]]);
    let lines = named(&s, "Base where waste goes");
    rows(&mut s, lines, &TIPS, &[&["", "area: North", "lift: L1", "", "", "", ""], &["", "", "", "", "", "", ""]]);
    run(&mut s, id);
    let filled = table(&s, "Base dumps filled");
    near(&numbers(&filled, "Room"), &[180_000.0, 180_000.0], 1e-3);
    // 200,000 m³ from the North, 180,000 in the bottom lift; the rest on the next line, with the South's 50,000.
    near(&numbers(&filled, "Tipped"), &[180_000.0, 70_000.0], 1e-3);
    s.run("schedule.save_grouping", json!({ "schedule": id, "was": "Area", "name": "Region" })).unwrap();
    assert_eq!(words(&table(&s, "Base where waste goes"), "where")[0], "Region: North");
    run(&mut s, id);
    assert_eq!(table(&s, "Base dumps filled"), filled);
}

/// Trucks to each dump by its own time: 20 minutes to dump strip 1's bottom lift and 10 to its top, so the shorter haul is
/// taken once there's a top to tip on; with 10 to dump strip 2 as well. A 100 BCM truck on 20 minutes moves 300 BCM/h, so
/// a digger on 1,000 wants 3⅓ of them, and on 10 minutes 1⅔: 80 h × 3⅓ + 120 h × 1⅔ is 466⅔ truck hours.
#[test]
fn trucks_go_by_the_haul_to_the_dump_each_load_goes_to() {
    let (mut s, id) = mine();
    for part in ["trucks", "cycles"] {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    let (trucks, cycles, processes, equipment) = (named(&s, "Base trucks"), named(&s, "Base cycle times"), named(&s, "Processes"), named(&s, "Equipment"));
    rows(&mut s, trucks, &["fleet", "from", "trucks", "calendar", "waste", "coal"], &[&["Trucks", "2027-01-01", "10", "Site", "100", "100"]]);
    rows(&mut s, processes, &["process", "field", "order", "digs", "truck load"], &[&["Waste dig", WASTE, "1", "yes", "waste"]]);
    rows(&mut s, equipment, &["unit", "calendar", "truck fleet"], &[&["EX1", "Site", "Trucks"]]);
    let times = ["unit", "process", "where", "dump", "from", "to", "minutes"];
    rows(&mut s, cycles, &times, &[&["", "", "", "strip: S1; lift: L1", "", "", "20"], &["", "", "", "", "", "", "10"]]);
    let said = run(&mut s, id);
    assert!(said.contains("Dumps: 250,000 m³"), "{said}");
    let out = table(&s, "Base output");
    assert_eq!(words(&out, "Dump to"), ["S1 › L1", "S1 › L2", "S1 › L2", "S2 › L1"]);
    let hours: f64 = numbers(&out, "Truck hours").iter().sum();
    near(&[hours], &[80.0 * 10.0 / 3.0 + 120.0 * 5.0 / 3.0], 1e-6);
}

/// What can't be right is refused before a run, naming the table and the row.
#[test]
fn a_scenario_s_dumps_are_checked_before_it_runs() {
    let (mut s, id) = mine();
    let refused = |s: &mut Session, words: &str| {
        let e = s.run("schedule.run", json!({ "schedule": id })).unwrap_err().to_string();
        assert!(e.contains(words), "{e}\nnot: {words}");
    };
    let (tips, releases) = (named(&s, "Base where waste goes"), named(&s, "Base dump releases"));
    rows(&mut s, tips, &TIPS, &[&["Waste dig", "", "strip: S7", "", "", "", ""]]);
    refused(&mut s, "row 1");
    rows(&mut s, tips, &TIPS, &[&["Waste dig", "", "", "", "", "", ""]]);
    rows(&mut s, releases, &RELEASES, &[&["strip: S2", "", "", "strip: S1", "", ""], &["strip: S1", "", "", "strip: S2", "", ""]]);
    refused(&mut s, "wait for each other");
    let e = s.run("schedule.make_part", json!({ "schedule": id, "part": "dumps" })).unwrap_err().to_string();
    assert!(e.contains("no setup part"), "{e}");
}

/// The dumps a release can pair by name: every one, or those with a pit strip, in words the release reads.
#[test]
fn a_release_pairs_the_dumps_that_have_a_pit_strip_of_their_name() {
    let (mut s, id) = mine();
    let pairs = |s: &Session| schedule_dumps_page(s.setups(), s.project(), id).unwrap().pairs.map(|p| (p.level, p.dumps));
    assert_eq!(pairs(&s), Some(("strip".into(), String::new())));
    for (strips, said) in [("Out,S1,S2,S3,Far", "strip: S1-S3"), ("S1,Out,S2,S3", "strip: S1, S2-S3")] {
        let csv: String = strips.split(',').map(|w| format!("{w},L1,400000\n")).collect();
        let d = import(&mut s, "More spoil", &format!("Strip,Lift,room (m3)\n{csv}"));
        levels(&mut s, d, &["Strip", "Lift"]);
        s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d } })).unwrap();
        assert_eq!(pairs(&s), Some(("strip".into(), said.into())));
        let releases = named(&s, "Base dump releases");
        rows(&mut s, releases, &RELEASES, &[&[said, "strip: same"]]);
        let page = schedule_dumps_page(s.setups(), s.project(), id).unwrap();
        assert!(page.read && page.releases[0].blocks == 3 && page.releases[0].tasks == 3 && page.unheld == strips.split(',').count() - 3, "{said}: {:?}", page.releases);
        rows(&mut s, releases, &RELEASES, &[]);
        s.run("object.delete", json!({ "objects": [d] })).ok();
    }
    // No level alike, no pair.
    let d = import(&mut s, "Other spoil", "Heap,Lift,room (m3)\nH1,L1,400000\n");
    levels(&mut s, d, &["Heap", "Lift"]);
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d } })).unwrap();
    assert_eq!(pairs(&s), None);
}

/// Timing, run by hand in release: 100,000 blocks into 10,000 dump blocks, each strip released by the pit strip of its name.
#[test]
#[ignore = "timing"]
fn time_the_page_on_a_large_mine() {
    use std::time::Instant;
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let mut dig = format!("Strip,Block,{WASTE} (m3)\n");
    let mut dump = String::from("Strip,Block,Lift,room (m3)\n");
    for strip in 1..=250 {
        (1..=400).for_each(|b| dig.push_str(&format!("S{strip},B{b},5000\n")));
        for b in 1..=20 {
            (1..=2).for_each(|l| dump.push_str(&format!("S{strip},B{b},L{l},80000\n")));
        }
    }
    // Out of the pit, last: where waste goes while the strips it follows are still being dug.
    dump.push_str("Out,B1,L1,900000000\n");
    let t = import(&mut s, "Reserves", &dig);
    levels(&mut s, t, &["Strip", "Block"]);
    let d = import(&mut s, "Spoil", &dump);
    levels(&mut s, d, &["Strip", "Block", "Lift"]);
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nWaste dig,{WASTE},1,yes\n"));
    let units: Vec<String> = (1..=8).map(|u| format!("EX{u}")).collect();
    let rates = import(&mut s, "Rates", &format!("unit,process,rate\n{}", units.iter().map(|u| format!("{u},Waste dig,2000\n")).collect::<String>()));
    let equipment = import(&mut s, "Equipment", &format!("unit,calendar\n{}", units.iter().map(|u| format!("{u},Site\n")).collect::<String>()));
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    for part in ["tips", "releases"] {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d } })).unwrap();
    let (tips, releases) = (named(&s, "Base where waste goes"), named(&s, "Base dump releases"));
    rows(&mut s, tips, &TIPS, &[&["Waste dig"]]);
    rows(&mut s, releases, &RELEASES, &[&["strip: S2-S250", "strip: -1"]]);
    let at = Instant::now();
    let said = run(&mut s, id);
    println!("run {} ms: {}", at.elapsed().as_millis(), said.lines().next().unwrap_or_default());
    assert!(said.contains("100,000 tasks") || said.contains("100000 tasks"), "{said}");
    for turn in ["first", "again"] {
        let at = Instant::now();
        let page = schedule_dumps_page(s.setups(), s.project(), id).unwrap();
        println!("page, {turn}, {} ms: {} dump blocks", at.elapsed().as_millis(), page.blocks);
        let end = page.run.unwrap().end_hour;
        let at = Instant::now();
        let v = schedule_dump_choices(s.setups(), s.project(), id, "EX1", end / 2.0, 6).unwrap();
        println!("choices, {turn}, {} ms: {} open, {} shut", at.elapsed().as_millis(), v.open, v.shut);
    }
    let at = Instant::now();
    schedule_dump_rise(s.project(), id).unwrap();
    println!("rise {} ms", at.elapsed().as_millis());
}

/// Coal held in m³ isn't waste once its process says it loads coal: a line left empty passes it over, one naming it doesn't.
/// Too little room, and the run says there was nowhere to tip rather than that its units ran out of hours.
#[test]
fn coal_in_cubes_stays_out_of_the_dumps_and_no_room_is_said_as_that() {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let t = import(&mut s, "Reserves", "Strip,Block,waste (m3),coal (m3)\nS1,B1,8000,1000\nS2,B1,8000,1000\n");
    levels(&mut s, t, &["Strip", "Block"]);
    let d = import(&mut s, "Spoil", "Strip,Lift,room (m3)\nS1,L1,15000\n");
    levels(&mut s, d, &["Strip", "Lift"]);
    let processes = import(&mut s, "Processes", "process,field,order,digs,truck load\nWaste dig,waste,1,yes,waste\nCoal dig,coal,2,yes,coal\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\nEX1,Coal dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.make_part", json!({ "schedule": id, "part": "tips" })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d } })).unwrap();
    let tips = named(&s, "Base where waste goes");
    rows(&mut s, tips, &TIPS, &[&[""]]);
    // 16,000 BCM of waste makes 20,000 m³ for 15,000 of room; the first strip's 8,000 makes 10,000 and none of its coal does.
    let said = run(&mut s, id);
    near(&[numbers(&table(&s, "Base dumps filled"), "Tipped").iter().sum()], &[15_000.0], 1e-3);
    assert!(said.contains("with nowhere to tip and what waits") && !said.contains("in its hours"), "{said}");
    near(&[numbers(&table(&s, "Base output"), "Done\\Coal dig").iter().filter(|x| x.is_finite()).sum()], &[1_000.0], 1e-6);

    rows(&mut s, tips, &TIPS, &[&["Coal dig"]]);
    run(&mut s, id);
    near(&[numbers(&table(&s, "Base dumps filled"), "Tipped").iter().sum()], &[2_500.0], 1e-3);
}
