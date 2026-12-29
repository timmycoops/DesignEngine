//! A scenario's waste to its dumps through the commands (decision 0139, DH1), against answers worked out by hand. Volumes are
//! held to a thousandth of a cube and hours to a millionth.
//!
//! Three pit strips of 100,000, 60,000 and 40,000 BCM, dug by one digger at 1,000 BCM/h round the clock from 1 January 2027.
//! Dump strip 1 has two lifts of 100,000 m³ and is open; dump strip 2, one of 100,000 m³, opens once pit strip 2 is dug.
//! A BCM makes 1.25 m³. Strip 1 fills the first lift with 80,000 BCM by 80 h and puts 20,000 in the second by 100 h; strip 2
//! puts its 60,000 BCM, 75,000 m³, on that, just filling it, by 160 h; which opens dump strip 2 for the last 40,000 by 200 h.

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{CaseChange, schedule_case_output, schedule_case_swaps, schedule_period_trace, schedule_path_tasks, schedule_results, schedule_setup, schedule_tree, schedule_try_changes};
use zd_core::{Body, ColumnValues, ObjectId, Table};

const WASTE: &str = "Scheduled\\Waste\\volume";
const TIPS: [&str; 8] = ["process", "where", "dumps", "from", "to", "pick", "swell", "note"];
const RELEASES: [&str; 7] = ["dump", "after", "process", "after dump", "lag", "from", "note"];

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
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let t = import(&mut s, "Reserves", &format!("Strip,Block,{WASTE} (m3)\nS1,B1,100000\nS2,B1,60000\nS3,B1,40000\n"));
    levels(&mut s, t, &["Strip", "Block"]);
    let d = import(&mut s, "Spoil", "Strip,Lift,room (m3)\nS1,L1,100000\nS1,L2,100000\nS2,L1,100000\n");
    levels(&mut s, d, &["Strip", "Lift"]);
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
