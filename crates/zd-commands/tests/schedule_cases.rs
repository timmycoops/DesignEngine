//! A scenario's cases and levers through the commands (decision 0137, CL1). First a pit limited by its trucks worked out by
//! hand, tonnes to a thousandth and hours to a millionth; then a pit with every kind of table, where each case's whole output
//! is compared with the same scenario's once the case's changes are typed in: equal to the last digit, no tolerance.

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{CaseChange, CaseKind, CasePlace, CaseRunView, schedule_case_numbers, schedule_case_output, schedule_case_places, schedule_case_played, schedule_case_swaps, schedule_cases, schedule_changes_said, schedule_compare_cases, schedule_results, schedule_setup, schedule_try_changes};
use zd_core::{Body, ColumnValues, ObjectId, Table};

const COAL: &str = "Scheduled\\Coal\\tonnes";
const WASTE: &str = "Scheduled\\Waste\\volume";

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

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

fn words(t: &Table) -> (Vec<String>, Vec<Vec<String>>) {
    let cell = |v: &ColumnValues, r: usize| match v {
        ColumnValues::Number(v) => v[r].map(|x| x.to_string()).unwrap_or_default(),
        ColumnValues::Text(v) => v[r].clone().unwrap_or_default(),
    };
    (t.columns.iter().map(|c| c.name.clone()).collect(), (0..t.rows()).map(|r| t.columns.iter().map(|c| cell(&c.values, r)).collect()).collect())
}

fn near(got: f64, hand: f64, within: f64) {
    assert!((got - hand).abs() <= within, "{got} against {hand} by hand");
}

fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
}

fn part(s: &mut Session, id: ObjectId, part: &str) -> ObjectId {
    s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == part).unwrap().id.unwrap()
}

/// A part's own table, made where the scenario has none.
fn own(s: &mut Session, id: ObjectId, name: &str) -> ObjectId {
    let had = schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == name).unwrap().id;
    had.unwrap_or_else(|| part(s, id, name))
}

const CASES: [&str; 7] = ["case", "change", "part", "where", "column", "how", "to"];
const LEVERS: [&str; 7] = ["lever", "part", "where", "column", "how", "low", "high"];

fn run_cases(s: &mut Session, id: ObjectId) -> String {
    s.run("schedule.run_cases", json!({ "schedule": id })).unwrap().messages.join("\n")
}

fn of(part: &str, place: &str, column: &str, how: &str, to: &str) -> CaseChange {
    CaseChange { part: part.into(), place: place.into(), column: column.into(), how: how.into(), to: to.into(), ..CaseChange::default() }
}

/// One block of 40,000 t dug by one loader at 1,000 t/h round the clock from 31 January 2027. A truck carries 100 t on a
/// 30 minute cycle, so the loader keeps 5 busy; there are 4 till 2 February and 5 from then, and it ends at 49.6 h having
/// waited 9.6 (the mine of `schedule_trucks.rs`).
fn mine(s: &mut Session) -> ObjectId {
    let t = import(s, "Reserves", &format!("Strip,Block,Seam,{COAL} (t)\nS1,B1,U,40000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs,truck load\nCoal dig,{COAL},1,yes,coal\n"));
    let rates = import(s, "Rates", "unit,process,rate\nLD1,Coal dig,1000\n");
    let equipment = import(s, "Equipment", "unit,calendar\nLD1,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-01-31,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(s, "Base");
    let (trucks, cycles) = (part(s, id, "trucks"), part(s, id, "cycles"));
    rows(s, trucks, &["fleet", "from", "trucks", "calendar", "waste", "coal"], &[&["793F", "", "4", "", "", "100"], &["793F", "2027-02-02", "5", "", "", ""]]);
    rows(s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "Coal dig", "", "", "", "30"]]);
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": true })).unwrap();
    id
}

/// A rate and a cycle time by formula, moved by a case: a 24 minute cycle needs 4 trucks, so it's 40 h, as it is with the 30 typed.
#[test]
fn a_case_moves_a_number_that_is_a_formula() {
    let mut s = session();
    let id = mine(&mut s);
    let (rates, cycles) = (named(&s, "Rates"), own(&mut s, id, "cycles"));
    rows(&mut s, rates, &["unit", "process", "rate"], &[&["LD1", "Coal dig", "=40 * 25"]]);
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "Coal dig", "", "", "", &format!("=row[r\"{COAL}\"] / 40000 * 30")]]);
    let finish = |s: &Session, changes: &[CaseChange]| schedule_try_changes(s.setups(), s.project(), id, &[changes.to_vec()]).unwrap().remove(0);
    let (as_it_is, quicker, slower) = (finish(&s, &[]), finish(&s, &[of("cycles", "", "minutes", "by %", "-20")]), finish(&s, &[of("rates", "", "rate", "by %", "-50")]));
    near(as_it_is.figures.as_ref().unwrap().finish_hour, 49.6, 1e-6);
    near(quicker.figures.as_ref().unwrap().finish_hour, 40.0, 1e-6);
    near(slower.figures.as_ref().unwrap().finish_hour, 80.0, 1e-6);
}

/// By hand, each against the 49.6 h it takes as it is:
///
/// - A dig rate 10 % up digs no sooner, the trucks being what holds it: 800 t/h on 4 trucks, then 1,000 on 5. It would dig
///   in 36.363636 h, so it waits 13.236364.
/// - One truck more, 5 then 6, keeps it going: 40 h, 9.6 h (0.4 days) sooner, none waited. A 24 minute cycle needs 4: the same.
/// - One truck fewer, 3 then 4: 600 t/h for 48 h is 28,800 t, and 11,200 at 800 t/h is 14 h more: 62 h, 12.4 h later.
/// - The rate up with the truck too: 1,000 t/h on 5 trucks for 40 h, all of it.
/// - A change to a loader there isn't stops its own case, named, and no other.
#[test]
fn cases_and_levers_come_to_what_they_would_by_hand() {
    let mut s = session();
    let id = mine(&mut s);
    assert!(s.run("schedule.run_cases", json!({ "schedule": id })).unwrap_err().to_string().contains("Base: it has no cases and no levers to try yet"));
    let (levers, cases) = (part(&mut s, id, "levers"), part(&mut s, id, "cases"));

    // What a new Levers table starts with: the calendar works all its hours already, so only the low is tried, and one truck
    // is 15 % of five.
    assert_eq!(
        words(&table(&s, "Base levers")).1,
        [
            ["Coal dig rate", "rates", "", "rate", "by %", "-10", "10"],
            ["Site utilisation", "calendars", "", "utilisation", "by", "-5", ""],
            ["Site availability", "calendars", "", "availability", "by", "-5", ""],
            ["793F trucks", "trucks", "", "trucks", "by", "-1", "1"],
            ["Cycle times", "cycles", "", "minutes", "by %", "-10", "10"],
        ]
    );
    rows(&mut s, levers, &LEVERS, &[&["Rate", "Rates", "", "rate", "by %", "", "10"], &["Trucks", "trucks", "", "trucks", "by", "-1", "1"], &["Cycle", "cycles", "process: Coal dig", "minutes", "by %", "-20", ""]]);
    rows(
        &mut s,
        cases,
        &CASES,
        &[
            &["Both", "Faster loader", "rates", "unit: LD1", "rate", "by %", "10"],
            &["Both", "A truck more", "trucks", "", "trucks", "by", "1"],
            &["No limit", "", "settings", "", "truck limit", "to", "off"],
            &["Gone", "Second loader", "rates", "unit: LD2", "rate", "to", "900"],
            &["As it is", "", "", "", "", "", ""],
        ],
    );
    let said = run_cases(&mut s, id);
    assert!(said.starts_with("Base: 9 runs (") && said.contains("as it is it ends 2027-02-02 01:36"), "{said}");
    assert!(said.contains("Gone not run: Second loader: no row of Rates is unit: LD2 now"), "{said}");
    assert!(said.contains("As it is: ends 2027-02-02 01:36, the same day"), "{said}");

    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert_eq!((view.changed.clone(), view.coal.clone(), view.waste.len()), (None, vec!["Coal dig".to_string()], 0));
    let check = |r: &Option<CaseRunView>, finish: f64, waited: f64| {
        let r = r.as_ref().unwrap();
        let (f, m) = (r.run.figures.as_ref().unwrap_or_else(|| panic!("{:?}", r.run)), r.measures.as_ref().unwrap());
        near(f.finish_hour, finish, 1e-6);
        near(f.waited, waited, 1e-6);
        near(m.later.unwrap(), (finish - 49.6) / 24.0, 1e-6);
        near(m.coal.unwrap(), 40_000.0, 1e-3);
        assert!(!r.changed);
    };
    check(&view.base, 49.6, 9.6);
    let lever = |name: &str| view.levers.iter().find(|l| l.name == name).unwrap();
    check(&lever("Rate").high, 49.6, 49.6 - 40.0 / 1.1);
    check(&lever("Trucks").high, 40.0, 0.0);
    check(&lever("Trucks").low, 62.0, 22.0);
    check(&lever("Cycle").low, 40.0, 0.0);
    assert!(lever("Rate").low.is_none() && lever("Cycle").high.is_none(), "an end left empty isn't run");
    assert_eq!(view.ranked["later"], ["Trucks", "Cycle"], "the rate changes nothing: the trucks hold it");
    assert_eq!(view.ranked["waited"], ["Trucks", "Cycle", "Rate"], "12.4 h, 9.6 h and 3.6 h");
    let case = |name: &str| view.cases.iter().find(|c| c.name == name).unwrap();
    check(&case("Both").run, 40.0, 40.0 - 40.0 / 1.1);
    check(&case("No limit").run, 40.0, 0.0);
    check(&case("As it is").run, 49.6, 9.6);
    assert_eq!(case("Both").run.as_ref().unwrap().run.said, ["Rates: rate 1000 to 1100", "Trucks: trucks on 2 rows, the first 4 to 5"]);
    let gone = case("Gone").run.as_ref().unwrap();
    assert!(gone.run.figures.is_none() && gone.measures.is_none() && gone.run.refused.is_some());
    assert_eq!(case("Gone").changes[0].row, Some(4), "the row to put right");

    // By month: January is its first day, 19,200 t as it is and 24,000 with the truck.
    let months = |r: &Option<CaseRunView>| r.as_ref().unwrap().run.figures.clone().unwrap();
    let base = months(&view.base);
    assert_eq!((base.months.len(), base.from.clone(), base.done[0].unit.as_str()), (2, vec!["2027-01-31".to_string(), "2027-02-01".into()], "t"));
    near(base.done[0].months[0].unwrap(), 19_200.0, 1e-3);
    near(base.waiting[0], 4.8, 1e-6);
    near(months(&lever("Trucks").high).done[0].months[0].unwrap(), 24_000.0, 1e-3);
}

/// Running them writes two tables of the scenario's own and nothing else: no output where it had none, none changed where
/// it had one, and its results are still its results. What hasn't changed isn't run again; what has is said.
#[test]
fn the_scenario_s_own_run_is_left_alone_and_only_what_changed_is_run_again() {
    let mut s = session();
    let id = mine(&mut s);
    let cases = part(&mut s, id, "cases");
    let one = |to: &'static str| -> Vec<&'static str> { vec!["More", "", "trucks", "", "trucks", "by", to] };
    let two = ["Rate", "", "rates", "", "rate", "to", "900"];
    rows(&mut s, cases, &CASES, &[&one("1"), &two]);
    run_cases(&mut s, id);
    assert!(!s.project().objects().any(|o| o.name == "Base output"));
    assert!(schedule_results(s.project(), id).unwrap().is_none(), "a scenario with only its cases run hasn't been run");

    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let before = s.project().object(named(&s, "Base output")).unwrap().revision;
    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert_eq!(view.changed, None, "a run of its own changes nothing they read");
    let said = run_cases(&mut s, id);
    assert!(said.starts_with("Base: 0 runs, 3 kept with nothing changed since"), "{said}");
    assert_eq!(schedule_cases(s.setups(), s.project(), id).unwrap(), view, "read back as they were run");
    assert_eq!(s.project().object(named(&s, "Base output")).unwrap().revision, before);
    assert!(schedule_results(s.project(), id).unwrap().is_some());

    // A case's own change: it alone is out of date, and it alone is run.
    rows(&mut s, cases, &CASES, &[&one("2"), &two]);
    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert_eq!((view.changed, view.cases[0].run.as_ref().unwrap().changed, view.cases[1].run.as_ref().unwrap().changed), (None, true, false));
    assert!(run_cases(&mut s, id).starts_with("Base: 1 run, 2 kept"));

    // The scenario's: every one is out of date, by the table's name.
    let rates = reads(&s, id, "rates");
    rows(&mut s, rates, &["unit", "process", "where", "rate"], &[&["LD1", "Coal dig", "", "1200"]]);
    assert_eq!(schedule_cases(s.setups(), s.project(), id).unwrap().changed.as_deref(), Some("Rates"));
    assert!(run_cases(&mut s, id).starts_with("Base: 3 runs ("));
    let again = s.run("schedule.run_cases", json!({ "schedule": id, "again": true })).unwrap().messages.join("\n");
    assert!(again.starts_with("Base: 3 runs ("), "{again}");

    // A copy has its own, and a scenario deleted takes them with it.
    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();
    let wet = named(&s, "Wet");
    assert_eq!(schedule_cases(s.setups(), s.project(), wet).unwrap().cases.len(), 2);
    assert_ne!(reads(&s, wet, "cases"), cases);
    run_cases(&mut s, wet);
    s.run("object.delete", json!({ "object": wet })).unwrap();
    assert!(!s.project().objects().any(|o| o.name.starts_with("Wet")));
}

fn reads(s: &Session, id: ObjectId, part: &str) -> ObjectId {
    schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == part).unwrap().id.unwrap()
}

/// A pit that reads something of every kind: 6 strips of 4 blocks, U over L, quantities that differ from leaf to leaf; a rate
/// from a calculated column that looks one up, another typed, a lag from a parameter table, a group by range, paths, a sort,
/// downtime, two calendars, a unit that arrives late, and trucks that hold it.
fn pit() -> (Session, ObjectId) {
    let mut s = session();
    let mut csv = format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t),{ASH} (%)\n", ASH = "Scheduled\\Coal\\ash");
    for i in 0..48usize {
        csv.push_str(&format!("S{},B{},{},{},{},{}\n", i / 8 + 1, i / 2 % 4 + 1, ["U", "L"][i % 2], 9_000 + (i * 7919) % 4_001, 3_000 + (i * 104_729) % 2_503, 8 + i % 7));
    }
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    s.run("parameters.save", json!({ "name": "Dig rates", "csv": "when Strip,bcm_per_hour\nS1-S3,1010\nS4-S6,730\n" })).unwrap();
    s.run("parameters.save", json!({ "name": "Area settings", "csv": "when Area,lag_days (days)\nNorth,1\nSouth,3\n" })).unwrap();
    s.run("parameters.save", json!({ "name": "Unread", "csv": "n\n1\n" })).unwrap();
    let dig = "def formula(row):\n    row.dig = lookup(\"Dig rates\", \"bcm_per_hour\", strip=row.Strip)\n";
    s.run("table.calculate", json!({ "table": t, "column": { "name": "dig", "unit": "BCM/h", "script": dig, "rule": { "by": "same", "total": "largest" } } })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs,truck load,on\nWaste dig,{WASTE},1,yes,waste,yes\nCoal dig,{COAL},2,yes,coal,yes\n"));
    let rates = import(&mut s, "Rates", "unit,process,where,rate\nEX1,Waste dig,,dig\nEX2,Waste dig,strip: S1-S4,900\nEX2,Waste dig,,870\nLD1,Coal dig,,510\nLD1,Waste dig,,0\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours,availability,utilisation\nSite,2027-01-20,24,90,80\nLoaders,2027-01-20,20,,\n");
    let equipment = import(&mut s, "Equipment", "unit,class,calendar,arrives,count\nEX1,PC,Site,,\nEX2,PC,Site,2027-01-23,\nLD1,,Loaders,,1\n");
    let downtime = import(&mut s, "Downtime", "who,from,to,why\nEX1,2027-01-25,2027-01-27,Service\n");
    let groups = import(&mut s, "Groups", "grouping,group,how,value\nArea,North,range,strip: S1-S3\nArea,South,range,\n");
    let deps = import(&mut s, "Dependencies", "rule,within,lag\nprocess order,,\ndown the stack,,\nalong the strip,,12 h\nacross strips,Area,Area settings › lag_days\n");
    let paths = import(&mut s, "Paths", "unit,line,process,place\nEX1,1,Waste dig,strip: S1-S3\nEX2,1,Waste dig,strip: S4-S6\nEX1,2,Waste dig,\nEX2,2,Waste dig,\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "calendars": calendars, "equipment": equipment, "downtime": downtime, "groups": groups, "dependencies": deps, "paths": paths })).unwrap();
    let id = named(&s, "Base");
    let (trucks, cycles) = (part(&mut s, id, "trucks"), part(&mut s, id, "cycles"));
    rows(&mut s, trucks, &["fleet", "from", "trucks", "calendar", "waste", "coal"], &[&["793F", "", "7", "Site", "90", "200"]]);
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "Waste dig", "", "", "", "27"], &["LD1", "Coal dig", "", "", "", "33"]]);
    let fields = reads(&s, id, "fields");
    rows(&mut s, fields, &["field", "process", "as"], &[&["Scheduled\\Coal\\ash", "Coal dig", "Ash"], &[COAL, "Coal dig", "Coal"]]);
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": COAL, "rule": { "by": "sum" } }, { "name": "Scheduled\\Coal\\ash", "rule": { "by": "weighted_by", "field": "tonnes" } }] })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": true })).unwrap();
    let view = schedule_setup(s.project(), id).unwrap();
    assert!(view.ready, "{:?}", view.check);
    others(&mut s, id);
    (s, id)
}

/// What a case could use in place of the pit's own (CL5): a survey with strip 6 gone, a strip 7 and other quantities; a night
/// roster; a wet season; and a scenario that digs the other end first, by a sort that goes by a grouping of its own.
fn others(s: &mut Session, id: ObjectId) {
    let mut csv = format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t),{ASH} (%)\n", ASH = "Scheduled\\Coal\\ash");
    for i in 0..48usize {
        csv.push_str(&format!("S{},B{},{},{},{},{}\n", [1, 2, 3, 4, 5, 7][i / 8], i / 2 % 4 + 1, ["U", "L"][i % 2], 8_000 + (i * 6151) % 3_001, 2_800 + (i * 7919) % 2_003, 9 + i % 5));
    }
    let t = import(s, "Resurvey", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let dig = "def formula(row):\n    row.dig = 640 + 90 * (row.Block == \"B1\")\n";
    s.run("table.calculate", json!({ "table": t, "column": { "name": "dig", "unit": "BCM/h", "script": dig, "rule": { "by": "same", "total": "largest" } } })).unwrap();
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": COAL, "rule": { "by": "sum" } }, { "name": "Scheduled\\Coal\\ash", "rule": { "by": "weighted_by", "field": "tonnes" } }] })).unwrap();
    import(s, "Night roster", "calendar,from,hours,availability,utilisation\nSite,2027-01-20,12,88,70\nLoaders,2027-01-20,11,,\nDays,2027-01-20,10,,\n");
    import(s, "Wet season", "who,from,to,why\nPC,2027-01-24,2027-01-31,Rain\nLD1,2027-02-02,2027-02-03,Rain\n");
    s.run("schedule.copy", json!({ "schedule": id, "name": "Other end first" })).unwrap();
    let other = named(s, "Other end first");
    let (paths, sorts, groups) = (reads(s, other, "paths"), own(s, other, "sorts"), reads(s, other, "groups"));
    rows(s, paths, &["unit", "line", "process", "place", "order"], &[&OTHER_END[0], &["EX2", "1", "Waste dig", "strip: S1-S3", ""], &OTHER_END[1], &["EX2", "2", "Waste dig", "", ""]]);
    rows(s, sorts, &["sort", "by"], &[&["Unused", "block"], &["Back first", "Half, block down"]]);
    rows(s, groups, &["grouping", "group", "how", "value"], &[&["Area", "North", "range", "strip: S1-S3"], &HALF[0], &["Area", "South", "range", ""], &HALF[1]]);
}

/// EX1's path in that scenario, and the grouping its sort goes by.
const OTHER_END: [[&str; 5]; 2] = [["EX1", "1", "Waste dig", "strip: S4-S6", "Back first"], ["EX1", "2", "Waste dig", "", ""]];
const HALF: [[&str; 4]; 2] = [["Half", "Far", "range", "strip: S5-S6"], ["Half", "Near", "range", ""]];

/// A part of a scenario set to another table, as picked on the Setup page.
fn picked(part: &'static str, name: &'static str) -> Typed {
    Box::new(move |s, id| {
        let table = named(s, name);
        s.run("schedule.set", json!({ "schedule": id, "parts": { (part): table } })).unwrap();
    })
}

/// Cells of a part typed over, as a planner would: (row from 1, column, words); a row past the end is a new one.
fn typed(s: &mut Session, id: ObjectId, part: &str, cells: &[(usize, &str, &str)]) {
    let table = reads(s, id, part);
    let Body::Table(t) = &s.project().object(table).unwrap().body else { panic!("a table") };
    let (columns, mut rows) = words(t);
    for (row, column, to) in cells {
        while rows.len() < *row {
            rows.push(vec![String::new(); columns.len()]);
        }
        let c = columns.iter().position(|c| c == column).unwrap_or_else(|| panic!("no {column} in {part}"));
        rows[row - 1][c] = to.to_string();
    }
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
}

type Typed = Box<dyn Fn(&mut Session, ObjectId)>;

/// Every kind of change, named, and the same typed into the setup.
fn every_kind() -> Vec<(&'static str, Vec<CaseChange>, Vec<Typed>)> {
    let cells = |part: &'static str, cells: &'static [(usize, &'static str, &'static str)]| -> Typed { Box::new(move |s, id| typed(s, id, part, cells)) };
    let parameters = |name: &'static str, csv: &'static str| -> Typed {
        Box::new(move |s, _| {
            let table = named(s, name);
            s.run("parameters.save", json!({ "name": name, "table": table, "csv": csv })).unwrap();
        })
    };
    vec![
        ("none", vec![], vec![]),
        ("a typed rate by a per cent", vec![of("rates", "unit: EX2", "rate", "by %", "10")], vec![cells("rates", &[(2, "rate", "990"), (3, "rate", "957")])]),
        ("a rate that's a column", vec![of("Rates", "unit: EX1", "rate", "by %", "-12.5")], vec![cells("rates", &[(1, "rate", "dig × 0.875")])]),
        ("that rate at its table", vec![of("Dig rates", "strip: S4-S6", "bcm_per_hour", "by", "120")], vec![parameters("Dig rates", "when Strip,bcm_per_hour\nS1-S3,1010\nS4-S6,850\n")]),
        ("rows by number", vec![of("rates", "row: 2, 3", "rate", "to", "1200")], vec![cells("rates", &[(2, "rate", "1200"), (3, "rate", "1200")])]),
        ("a calendar", vec![of("calendars", "calendar: Site", "utilisation", "by", "5"), of("calendars", "calendar: Loaders", "availability", "by", "-15")], vec![cells("calendars", &[(1, "utilisation", "85"), (2, "availability", "85")])]),
        ("an earlier start", vec![of("calendars", "", "from", "by", "-3")], vec![cells("calendars", &[(1, "from", "2027-01-17"), (2, "from", "2027-01-17")])]),
        ("a unit sooner, and two of another", vec![of("equipment", "unit: EX2", "arrives", "by", "-2"), of("equipment", "unit: LD1", "count", "by", "1")], vec![cells("equipment", &[(2, "arrives", "2027-01-21"), (3, "count", "2")])]),
        ("a unit parked", vec![of("equipment", "unit: EX2", "count", "to", "0")], vec![cells("equipment", &[(2, "count", "0")])]),
        (
            "a unit like another",
            vec![of("equipment", "unit: EX2", "", "add like", "EX9")],
            vec![
                cells("equipment", &[(4, "unit", "EX9"), (4, "class", "PC"), (4, "calendar", "Site"), (4, "arrives", "2027-01-23")]),
                cells("rates", &[(6, "unit", "EX9"), (6, "process", "Waste dig"), (6, "where", "strip: S1-S4"), (6, "rate", "900"), (7, "unit", "EX9"), (7, "process", "Waste dig"), (7, "rate", "870")]),
                cells("paths", &[(5, "unit", "EX9"), (5, "line", "1"), (5, "process", "Waste dig"), (5, "place", "strip: S4-S6"), (6, "unit", "EX9"), (6, "line", "2"), (6, "process", "Waste dig")]),
            ],
        ),
        ("a path", vec![of("paths", "unit: EX1; line: 1", "place", "to", "strip: S2-S5")], vec![cells("paths", &[(1, "place", "strip: S2-S5")])]),
        ("a lag typed", vec![of("dependencies", "rule: along the strip", "lag", "by %", "50")], vec![cells("dependencies", &[(3, "lag", "18 h")])]),
        ("a lag from a table", vec![of("dependencies", "rule: across strips", "lag", "by", "0.5")], vec![cells("dependencies", &[(4, "lag", "Area settings › lag_days + 0.5")])]),
        ("that lag at its table", vec![of("area settings", "area: South", "lag_days", "to", "5")], vec![parameters("Area settings", "when Area,lag_days (days)\nNorth,1\nSouth,5\n")]),
        ("a group", vec![of("groups", "group: North", "value", "to", "strip: S1-S2")], vec![cells("groups", &[(1, "value", "strip: S1-S2")])]),
        ("trucks and cycles", vec![of("trucks", "fleet: 793F", "trucks", "by", "-2"), of("Cycle times", "process: Waste dig", "minutes", "by %", "10")], vec![cells("trucks", &[(1, "trucks", "5")]), cells("cycles", &[(1, "minutes", "29.7")])]),
        ("a process off", vec![of("processes", "process: Coal dig", "on", "to", "no")], vec![cells("processes", &[(2, "on", "no")])]),
        ("downtime", vec![of("downtime", "who: EX1", "to", "by", "4")], vec![cells("downtime", &[(1, "to", "2027-01-31")])]),
        ("the trucks not a limit", vec![of("settings", "", "truck limit", "to", "off")], vec![Box::new(|s, id| drop(s.run("schedule.set", json!({ "schedule": id, "truck_limit": false })).unwrap()))]),
        ("the trucks shared evenly", vec![of("settings", "", "truck share", "to", "evenly")], vec![Box::new(|s, id| drop(s.run("schedule.set", json!({ "schedule": id, "truck_share": "evenly" })).unwrap()))]),
        ("another reserves table", vec![of("table", "", "", "use", "Resurvey")], vec![picked("table", "Resurvey")]),
        ("another roster", vec![of("Calendars", "", "", "use", "night roster")], vec![picked("calendars", "Night roster")]),
        ("other downtime", vec![of("downtime", "", "", "use", "Wet season")], vec![picked("downtime", "Wet season")]),
        ("a unit on another calendar", vec![of("equipment", "unit: EX1", "calendar", "to", "Loaders")], vec![cells("equipment", &[(1, "calendar", "Loaders")])]),
        (
            "another path",
            vec![of("paths", "unit: EX1", "", "use", "Other end first")],
            vec![Box::new(|s, id| {
                let (paths, sorts, groups) = (reads(s, id, "paths"), own(s, id, "sorts"), reads(s, id, "groups"));
                rows(s, paths, &["unit", "line", "process", "place", "order"], &[&OTHER_END[0], &OTHER_END[1], &["EX2", "1", "Waste dig", "strip: S4-S6", ""], &["EX2", "2", "Waste dig", "", ""]]);
                rows(s, sorts, &["sort", "by"], &[&["Back first", "Half, block down"]]);
                rows(s, groups, &["grouping", "group", "how", "value"], &[&["Area", "North", "range", "strip: S1-S3"], &["Area", "South", "range", ""], &HALF[0], &HALF[1]]);
            })],
        ),
        // The utilisation is the night roster's, though its row comes first.
        (
            "all of it",
            vec![of("calendars", "calendar: Site", "utilisation", "by", "5"), of("calendars", "", "", "use", "Night roster"), of("table", "", "", "use", "Resurvey"), of("rates", "unit: EX1", "rate", "by %", "10")],
            vec![picked("table", "Resurvey"), Box::new(|s, id| {
                let night = named(s, "Night roster");
                s.run("schedule.set", json!({ "schedule": id, "parts": { "calendars": night } })).unwrap();
                typed(s, id, "calendars", &[(1, "utilisation", "75")]);
            }), cells("rates", &[(1, "rate", "dig × 1.1")])],
        ),
        (
            "one after another",
            vec![of("rates", "unit: EX1", "rate", "by %", "10"), of("rates", "unit: EX1", "rate", "by", "-20"), of("Dig rates", "", "bcm_per_hour", "by %", "10"), of("dependencies", "row: 4", "lag", "to", "2 days")],
            vec![cells("rates", &[(1, "rate", "dig × 1.1 - 20")]), parameters("Dig rates", "when Strip,bcm_per_hour\nS1-S3,1111\nS4-S6,803\n"), cells("dependencies", &[(4, "lag", "2 days")])],
        ),
    ]
}

/// Every kind of change, each case's output against the output of the scenario with the same changes typed in and run:
/// every task, every column, to the last digit, and its figures by month against that run's results. All run on one
/// scenario, one after another, so none leaves anything behind for the next.
#[test]
fn a_case_digs_what_the_scenario_with_its_changes_typed_in_digs() {
    let all = every_kind();

    let (s, id) = pit();
    let sets: Vec<Vec<CaseChange>> = all.iter().map(|(_, c, _)| c.clone()).collect();
    let figures = schedule_try_changes(s.setups(), s.project(), id, &sets).unwrap();
    let mut finishes = std::collections::BTreeSet::new();
    for ((what, changes, typing), case) in all.iter().zip(&figures) {
        let mine = schedule_case_output(s.setups(), s.project(), id, changes).unwrap_or_else(|e| panic!("{what}: {e}"));
        let (mut t, tid) = pit();
        typing.iter().for_each(|f| f(&mut t, tid));
        t.run("schedule.run", json!({ "schedule": tid })).unwrap_or_else(|e| panic!("{what}, typed in: {e}"));
        let hand = table(&t, "Base output");
        assert_eq!(mine.columns.len(), hand.columns.len(), "{what}");
        for (a, b) in mine.columns.iter().zip(&hand.columns) {
            assert!(a == b, "{what}: {} differs", a.name);
        }

        let r = schedule_results(t.project(), tid).unwrap().unwrap();
        let months = r.periods.iter().find(|p| p.what == "by month").unwrap();
        let f = case.figures.as_ref().unwrap_or_else(|| panic!("{what}: {:?}", case.refused));
        assert_eq!((f.tasks, &f.months), (hand.rows(), &months.labels), "{what}");
        for (p, process) in r.processes.iter().enumerate() {
            let mine = f.done.iter().find(|d| d.name == process.name).unwrap();
            mine.months.iter().zip(&months.done[p]).for_each(|(a, b)| near(a.unwrap(), *b, 1e-6));
        }
        assert_eq!(f.fields.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), r.fields.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), "{what}");
        for (a, b) in f.fields.iter().zip(&months.fields) {
            for (a, b) in a.months.iter().zip(b) {
                assert_eq!(a.is_some(), b.is_some(), "{what}");
                near(a.unwrap_or(0.0), b.unwrap_or(0.0), 1e-6);
            }
        }
        finishes.insert(f.finish_hour.to_bits());
    }
    assert!(finishes.len() > all.len() / 2, "the changes change it: {} finishes of {}", finishes.len(), all.len());
    assert_eq!(s.setups().made(), 1, "the scenario checked once, none of its cases kept");
}

/// A cell that moves what it names comes to the number moved, held to that number worked out another way: a rate from a field by
/// its lookup's table 10 % up, a lag from a parameter table by the days typed, and a cycle time from a field by a calculated
/// column 2.5 times it. Every task finishes at the same hour, within a millionth.
#[test]
fn a_cell_that_moves_what_it_names_is_that_number_moved() {
    let (mut s, id) = pit();
    let t = named(&s, "Reserves");
    let ash = "Scheduled\\Coal\\ash";
    s.run("table.calculate", json!({ "table": t, "column": { "name": "minutes", "unit": "min", "script": "def formula(row):\n    row.minutes = row[\"Scheduled\\\\Coal\\\\ash\"] * 2.5\n", "rule": { "by": "same", "total": "largest" } } })).unwrap();
    let pairs = [
        (of("rates", "unit: EX1", "rate", "by %", "10"), vec![of("Dig rates", "", "bcm_per_hour", "by %", "10")]),
        (of("dependencies", "row: 4", "lag", "by", "0.5"), vec![of("Area settings", "area: North", "lag_days", "to", "1.5"), of("Area settings", "area: South", "lag_days", "to", "3.5")]),
        (of("cycles", "", "minutes", "by %", "150"), vec![of("cycles", "", "minutes", "to", "minutes")]),
    ];
    let hours = |changes: &[CaseChange]| {
        let out = schedule_case_output(s.setups(), s.project(), id, changes).unwrap();
        let ColumnValues::Number(v) = &out.column("Finish hour").unwrap().values else { panic!("hours") };
        v.iter().map(|x| x.unwrap()).collect::<Vec<f64>>()
    };
    let named_ash = of("cycles", "", "minutes", "to", ash);
    let as_it_is = [hours(&[]), hours(std::slice::from_ref(&named_ash))];
    for (k, (moved, other)) in pairs.into_iter().enumerate() {
        let moved = if k == 2 { vec![named_ash.clone(), moved] } else { vec![moved] };
        let (a, b) = (hours(&moved), hours(&other));
        assert!(a.len() == b.len() && a != as_it_is[usize::from(k == 2)], "{moved:?} changes something");
        a.iter().zip(&b).for_each(|(a, b)| near(*a, *b, 1e-6));
    }
}

/// What a case can't do is refused in words that say what to put right.
#[test]
fn a_change_that_can_t_be_made_says_why() {
    let (mut s, id) = pit();
    let off = import(&mut s, "Off list", &format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t)\nS1,B1,U,1,1\nS1,B2,X,1,1\n"));
    s.run("table.levels", json!({ "table": off, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    let cases: Vec<(CaseChange, &str)> = vec![
        (of("rates", "digger: EX1", "rate", "by", "1"), "Rates has no column digger (it has unit, process, where, rate"),
        (of("rates", "unit: EX7", "rate", "by", "1"), "no row of Rates is unit: EX7 now"),
        (of("rates", "row: 9", "rate", "by", "1"), "no row of Rates is row: 9 now"),
        (of("rates", "", "speed", "by", "1"), "Rates has no column speed"),
        (of("rates", "", "", "by", "1"), "it doesn't say which column it changes"),
        (of("rates", "", "rate", "by", "ten"), "by \"ten\" isn't a number"),
        (of("rates", "", "rate", "by %", "-150"), "by -150 % would take it below zero"),
        (of("rates", "", "rate", "times", "2"), "how is \"times\": to, by, by %, add like or use"),
        (of("rates", "", "unit", "by", "1"), "unit is \"EX1\", words, so it can't be moved"),
        (of("equipment", "unit: EX1", "arrives", "by", "1"), "arrives is empty there, so there's no number to move"),
        (of("equipment", "class: PC", "", "add like", "EX9"), "add like needs one unit to go by, and where keeps 2"),
        (of("equipment", "unit: EX1", "", "add like", "LD1"), "the equipment has LD1 already"),
        (of("rates", "unit: EX1", "", "add like", "EX9"), "add like is for equipment"),
        (of("table", "", WASTE, "by %", "5"), "Deposit can't be changed in a case: what comes from a design comes in as another table, with use"),
        (of("prices", "", "price", "by %", "5"), "the scenario has no Prices to change"),
        (of("sets", "name: Usual", "on", "to", "no"), "Sets"),
        (of("Haulage", "", "n", "by", "1"), "there's no part or parameter table Haulage"),
        (of("Unread", "", "n", "by", "1"), "nothing in the schedule reads Unread"),
        (of("Dig rates", "", "speed", "by", "1"), "Dig rates has no column speed (it has bcm_per_hour)"),
        (of("table", "", "", "use", "Nope"), "there's no table Nope"),
        (of("table", "", "", "use", "Night roster"), "Waste dig: the table has no field Scheduled\\Waste\\volume"),
        (of("table", "", "", "use", "Off list"), "Off list isn't ready for a schedule. "),
        (of("calendars", "", "", "use", "Wet season"), "Wet season has no column calendar, so it isn't Calendars"),
        (of("calendars", "", "", "use", ""), "it doesn't say which table to use for Calendars"),
        (of("calendars", "calendar: Site", "", "use", "Night roster"), "a swap is of the whole of it, not only where calendar: Site"),
        (of("calendars", "", "hours", "use", "Night roster"), "a swap is of the whole of it, not its hours"),
        (of("rates", "", "", "use", "Night roster"), "or another scenario's path, not another Rates"),
        (of("paths", "unit: EX1", "", "use", "Nope"), "there's no scenario Nope"),
        (of("paths", "unit: LD1", "", "use", "Other end first"), "Other end first has no path for LD1"),
        (of("paths", "unit: EX1; line: 1", "", "use", "Other end first"), "a path is swapped for a unit, not only where line is so"),
        (of("settings", "", "truck limit", "to", "maybe"), "the truck limit is \"maybe\": on or off"),
        // One that's made but leaves a setup its check refuses says what the check does.
        (of("rates", "", "rate", "to", "digg"), "digg"),
        (of("rates", "unit: EX1", "rate", "by", "-900"), "dig - 900 takes the rate below zero on 24 rows of the table"),
        (of("rates", "unit: EX2", "rate", "by", "-900"), "Rates: rate 870 to -30 is below zero"),
        (of("trucks", "", "trucks", "by", "-40"), "Trucks: trucks 7 to -33 is below zero"),
        (of("trucks", "", "trucks", "to", "-1"), "Trucks: trucks 7 to -1 is below zero"),
        (of("dependencies", "rule: along the strip", "lag", "by", "-13"), "Dependencies: lag 12 h to -1 h is below zero"),
        (of("calendars", "calendar: Site", "availability", "by", "11"), "Calendars: availability 90 to 101 is above 100 %"),
        // What only refuses a run, the rest of the setup reading well: its trucks, and work no unit may do.
        (of("trucks", "", "trucks", "to", "some"), "trucks is \"some\", how many there are, 0 or more"),
        (of("cycles", "process: Coal dig", "minutes", "to", ""), "cycles row 2: no minutes"),
        (of("rates", "unit: LD1; process: Coal dig", "rate", "to", "0"), "Coal dig: 48 tasks no unit may do"),
        (of("equipment", "", "count", "to", "0"), ""),
    ];
    let sets: Vec<Vec<CaseChange>> = cases.iter().map(|(c, _)| vec![c.clone()]).collect();
    let runs = schedule_try_changes(s.setups(), s.project(), id, &sets).unwrap();
    for ((change, says), run) in cases.iter().zip(&runs) {
        let said = run.refused.as_deref().unwrap_or_else(|| panic!("{change:?} ran"));
        assert!(said.contains(says) && !said.is_empty(), "{change:?}: {said}");
        assert_eq!(run.kind, CaseKind::Case);
    }
}

/// A case is refused where the scenario with its change typed in is, and only there: with the truck limit off, trucks that
/// and cycle times that can't be read are no matter to either. Nothing is run on a scenario its own check refuses.
#[test]
fn a_case_is_refused_as_the_scenario_would_be() {
    let (mut s, id) = pit();
    let no_time = of("cycles", "process: Coal dig", "minutes", "to", "");
    let off = of("settings", "", "truck limit", "to", "off");
    let runs = schedule_try_changes(s.setups(), s.project(), id, &[vec![no_time.clone()], vec![no_time, off.clone()], vec![off]]).unwrap();
    assert!(runs[0].refused.is_some() && runs[0].figures.is_none());
    let finish = |k: usize| runs[k].figures.as_ref().unwrap().finish_hour;
    assert_eq!(finish(1), finish(2), "without a limit its trucks change nothing");
    typed(&mut s, id, "cycles", &[(2, "minutes", "")]);
    let own = s.run("schedule.run", json!({ "schedule": id })).unwrap_err().to_string();
    assert!(own.contains(runs[0].refused.as_deref().unwrap()), "{own}");
    let none = schedule_try_changes(s.setups(), s.project(), id, &[vec![]]).unwrap_err();
    assert!(none.contains("nothing can be tried until its setup is checked") && none.contains("no minutes"), "{none}");
}

/// What the Cases page picks from: every number of the setup a change may be made to, each picked and moved with nothing
/// refused, and the rows it may be made to, held to the rows of the table by hand. What a change does is said as a run says it.
#[test]
fn a_number_is_picked_with_the_rows_it_may_be_made_to() {
    let (mut s, id) = pit();
    let numbers = schedule_case_numbers(s.setups(), s.project(), id).unwrap();
    let parts: Vec<&str> = numbers.iter().map(|n| n.part.as_str()).collect();
    assert_eq!(parts, ["rates", "equipment", "calendars", "downtime", "trucks", "cycles", "dependencies", "processes", "Dig rates", "Area settings", "settings"], "Unread isn't read, so it isn't offered");
    let of_part = |part: &str| numbers.iter().find(|n| n.part == part).unwrap();
    let names = |part: &str| of_part(part).numbers.iter().map(|&c| of_part(part).columns[c].as_str()).collect::<Vec<_>>();
    assert_eq!(names("rates"), ["rate"]);
    assert_eq!(names("calendars"), ["hours", "availability", "utilisation", "count"], "a count the table hasn't yet too");
    assert_eq!(names("Dig rates"), ["bcm_per_hour"]);
    assert_eq!(of_part("settings").rows, [["on", "soonest"]]);
    assert_eq!(of_part("Dig rates").rows, [["S1-S3", "1010"], ["S4-S6", "730"]]);

    let places = |s: &Session, part: &str, row: usize| schedule_case_places(s.setups(), s.project(), id, part, row).unwrap();
    let place = |place: &str, on: &[&str], rows: &[usize]| CasePlace { place: place.into(), on: on.iter().map(|w| w.to_string()).collect(), rows: rows.to_vec() };
    assert_eq!(
        places(&s, "rates", 1),
        [place("unit: EX2; process: Waste dig; where: strip: S1-S4", &["EX2", "Waste dig", "strip: S1-S4"], &[1]), place("unit: EX2", &["EX2"], &[1, 2]), place("process: Waste dig", &["Waste dig"], &[0, 1, 2, 4]), place("", &[], &[0, 1, 2, 3, 4])],
        "its unit named as well as its place"
    );
    assert_eq!(places(&s, "rates", 0)[0], place("unit: EX1", &["EX1"], &[0]), "by as few words as say it");
    assert_eq!(places(&s, "equipment", 0), [place("unit: EX1", &["EX1"], &[0]), place("class: PC", &["PC"], &[0, 1]), place("", &[], &[0, 1, 2])]);
    assert_eq!(places(&s, "trucks", 0), [place("fleet: 793F", &["793F"], &[0])], "one row is all of them");
    assert_eq!(places(&s, "Dig rates", 1).iter().map(|p| p.rows.clone()).collect::<Vec<_>>(), [vec![1], vec![0, 1]]);
    assert!(schedule_case_places(s.setups(), s.project(), id, "rates", 9).unwrap_err().contains("no row 10"));

    // Every number there is, on every place offered for every row: it moves, or it's an empty one, a rate of 0 or words.
    let mut tried = 0;
    for n in &numbers {
        for (row, &c) in (0..n.rows.len()).flat_map(|r| n.numbers.iter().map(move |c| (r, c))) {
            for p in places(&s, &n.part, row) {
                assert!(p.rows.contains(&row));
                let one = |how: &str, to: &str| schedule_changes_said(s.setups(), s.project(), id, &[of(&n.part, &p.place, &n.columns[c], how, to)]).unwrap().remove(0);
                let cells: Vec<&str> = p.rows.iter().map(|&r| n.rows[r][c].as_str()).collect();
                // An empty availability is 100 %, the most there is.
                let step = if ["availability", "utilisation"].contains(&n.columns[c].as_str()) { "-1" } else { "1" };
                let said = if n.part == "settings" { one("to", ["off", "evenly"][c]) } else if n.columns[c] == "on" { one("to", "no") } else if n.columns[c] == "calendar" { one("to", "Loaders") } else { one("by", step) };
                match said.refused {
                    None => assert!(said.said.is_some()),
                    Some(e) => assert!(cells.contains(&"") && e.contains("empty there"), "{} {:?} {}: {e}", n.part, p, n.columns[c]),
                }
                tried += 1;
            }
        }
    }
    assert!(tried > 60, "{tried}");

    // Said one after another, one that can't be made holding up none after it; and in the view as the table has them.
    let two = [of("rates", "unit: EX7", "rate", "by", "1"), of("trucks", "", "trucks", "by", "1"), of("trucks", "", "trucks", "by", "1")];
    let said = schedule_changes_said(s.setups(), s.project(), id, &two).unwrap();
    assert_eq!(said[0].refused.as_deref(), Some("no row of Rates is unit: EX7 now"));
    assert_eq!((said[1].said.as_deref(), said[2].said.as_deref()), (Some("Trucks: trucks 7 to 8"), Some("Trucks: trucks 8 to 9")));
    let (levers, cases) = (part(&mut s, id, "levers"), part(&mut s, id, "cases"));
    rows(&mut s, levers, &LEVERS, &[&["Trucks", "trucks", "", "trucks", "by", "-1", "1"], &["Up only", "cycles", "", "minutes", "by %", "", "10"]]);
    rows(&mut s, cases, &CASES, &[&["Two more", "", "trucks", "", "trucks", "by", "2"], &["Gone", "", "rates", "unit: EX7", "rate", "by", "1"]]);
    let view = |s: &Session| schedule_cases(s.setups(), s.project(), id).unwrap();
    let v = view(&s);
    assert_eq!((v.runs, v.to_run), (6, 6), "the scenario as it is, two cases and three ends, none run");
    assert_eq!(v.levers[0].low_said[0].said.as_deref(), Some("Trucks: trucks 7 to 6"));
    assert_eq!(v.cases[1].said[0].refused, said[0].refused);
    run_cases(&mut s, id);
    assert_eq!(view(&s).to_run, 0, "one that can't be made has been tried");
    rows(&mut s, cases, &CASES, &[&["Two more", "", "trucks", "", "trucks", "by", "3"], &["New", "", "", "", "", "", ""]]);
    assert_eq!((view(&s).runs, view(&s).to_run), (6, 2));
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": false })).unwrap();
    assert_eq!(view(&s).to_run, 6, "the scenario changed, so all of them");
}

/// By hand, on the mine of one block, which ends at 49.6 h as it is (above): the bridge from it to a rate 10 % up and a truck
/// more. The rate moves nothing, the trucks holding it; the truck then ends it at 40 h, 9.6 h sooner. By itself the truck gives
/// the same 9.6, taken back out it costs them, and the rate is worth nothing either way. Days to a millionth of an hour.
#[test]
fn two_cases_are_bridged_change_by_change() {
    let mut s = session();
    let id = mine(&mut s);
    let cases = part(&mut s, id, "cases");
    rows(
        &mut s,
        cases,
        &CASES,
        &[
            &["Both", "Faster loader", "rates", "unit: LD1", "rate", "by %", "10"],
            &["Both", "A truck more", "trucks", "", "trucks", "by", "1"],
            &["No limit", "Faster loader", "rates", "unit: LD1", "rate", "by %", "10"],
            &["No limit", "Off", "settings", "", "truck limit", "to", "off"],
            &["Second loader", "Its rate", "rates", "unit: LD1", "rate", "to", "0"],
            &["Second loader", "LD2", "equipment", "unit: LD1", "", "add like", "LD2"],
            &["Second loader", "Its own rate", "rates", "unit: LD2", "rate", "to", "800"],
            &["Same again", "", "Rates", "unit: LD1", "rate", "by %", "10"],
            &["Same again", "", "trucks", "", "trucks", "by", "1"],
            &["Gone", "", "rates", "unit: LD7", "rate", "to", "900"],
        ],
    );
    let compare = |s: &Session, a: &str, b: &str| schedule_compare_cases(s.setups(), s.project(), id, a, b, true).unwrap();
    let hours = |c: &zd_commands::builtin::CasesCompared, k: usize| c.runs[k].run.figures.as_ref().unwrap().finish_hour;

    let c = compare(&s, "", "both");
    near(hours(&c, 0), 49.6, 1e-6);
    near(hours(&c, 1), 40.0, 1e-6);
    let steps: Vec<(Vec<usize>, f64)> = c.bridge.iter().map(|b| (b.differences.clone(), hours(&c, b.to) - hours(&c, b.from))).collect();
    assert_eq!(steps.iter().map(|s| s.0.clone()).collect::<Vec<_>>(), [[0], [1]]);
    near(steps[0].1, 0.0, 1e-6);
    near(steps[1].1, -9.6, 1e-6);
    assert_eq!((c.bridge[0].from, c.bridge[1].to), (0, 1), "it starts on the first and lands on the second");
    assert_eq!(c.differences.iter().map(|d| (d.name.as_str(), d.off)).collect::<Vec<_>>(), [("Faster loader", false), ("A truck more", false)]);
    assert_eq!(c.differences[0].said, ["Rates: rate 1000 to 1100"]);
    for (d, (alone, out)) in c.differences.iter().zip([(0.0, 0.0), (-9.6, 9.6)]) {
        near(hours(&c, d.alone) - hours(&c, 0), alone, 1e-6);
        near(hours(&c, d.out) - hours(&c, 1), out, 1e-6);
    }
    assert_eq!(c.runs.len(), 4, "each run once: neither, both, and either alone");
    near(c.dug[0][0].unwrap(), 49.6, 1e-6);
    near(c.dug[1][0].unwrap(), 40.0, 1e-6);
    near(c.runs[1].measures.as_ref().unwrap().later.unwrap(), -0.4, 1e-6);

    // The faster loader is in both, so only what differs is a step: the truck out, then the limit off. With no limit it digs
    // 1,100 t/h all the way: 36.363636 h.
    let c = compare(&s, "Both", "No limit");
    assert_eq!(c.differences.iter().map(|d| (d.name.as_str(), d.off)).collect::<Vec<_>>(), [("A truck more", true), ("Off", false)]);
    c.bridge.iter().zip([(40.0, 49.6), (49.6, 40_000.0 / 1_100.0)]).for_each(|(b, (from, to))| {
        near(hours(&c, b.from), from, 1e-6);
        near(hours(&c, b.to), to, 1e-6);
    });
    near(hours(&c, c.differences[0].out), 40_000.0 / 1_100.0, 1e-6);

    // LD1 with no rate leaves nobody to dig, so that step is made with the one after, which adds a loader; and LD2's rate can't
    // be set without it, nor can it be taken out from under its rate.
    let c = compare(&s, "", "Second loader");
    assert_eq!(c.bridge.iter().map(|b| b.differences.clone()).collect::<Vec<_>>(), [vec![0, 1, 2]]);
    assert_eq!((c.bridge[0].from, c.bridge[0].to), (0, 1));
    near(hours(&c, 1), 50.0, 1e-6);
    let why = |k: usize| c.runs[k].run.refused.clone().unwrap_or_default();
    assert_eq!(why(c.differences[2].alone), "Its own rate: no row of Rates is unit: LD2 now");
    assert_eq!(why(c.differences[1].out), "Its own rate: no row of Rates is unit: LD2 now");
    assert!(!why(c.differences[0].alone).is_empty());

    // The same changes under no name, and a case against itself, are no steps at all.
    for (a, b) in [("Both", "Same again"), ("Both", "Both"), ("", "")] {
        let c = compare(&s, a, b);
        assert!(c.differences.is_empty() && c.bridge.is_empty(), "{a} to {b}");
        assert_eq!(hours(&c, c.runs.len() - 1), hours(&c, 0));
    }
    let refused = |a: &str, b: &str| schedule_compare_cases(s.setups(), s.project(), id, a, b, true).unwrap_err();
    assert_eq!(refused("", "Gone"), "Base, Gone: no row of Rates is unit: LD7 now");
    assert_eq!(refused("Nope", ""), "Base has no case Nope");
}

/// Every kind of change made a case, then played, and made a scenario of its own and run: each output is the case's own, every
/// task and every column to the last digit. The scenario it came from, its inputs and the parameter tables are left as they were.
#[test]
fn a_case_made_a_scenario_or_played_digs_the_same() {
    let (mut s, id) = pit();
    let all: Vec<_> = every_kind().into_iter().filter(|(_, c, _)| !c.is_empty()).collect();
    let cases = part(&mut s, id, "cases");
    let written: Vec<Vec<&str>> = all.iter().flat_map(|(name, changes, _)| changes.iter().map(move |c| vec![*name, "", c.part.as_str(), c.place.as_str(), c.column.as_str(), c.how.as_str(), c.to.as_str()])).collect();
    s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": written })).unwrap();
    let before: Vec<(ObjectId, u32)> = s.project().objects().map(|o| (o.id, o.revision)).collect();
    let mut made = 0;
    for (what, changes, _) in &all {
        let case = schedule_case_output(s.setups(), s.project(), id, changes).unwrap();
        let same = |t: &Table, how: &str| {
            assert_eq!(t.columns.len(), case.columns.len(), "{what}, {how}");
            t.columns.iter().zip(&case.columns).for_each(|(a, b)| assert!(a == b, "{what}, {how}: {} differs", a.name));
        };

        let generation = s.project().generation();
        let played = schedule_case_played(s.setups(), s.project(), id, what).unwrap_or_else(|e| panic!("{what}: {e}"));
        let output = played.objects().find(|o| o.name == "Base output").unwrap_or_else(|| panic!("{what}: no output"));
        let Body::Table(t) = &output.body else { panic!("a table") };
        same(t, "played");
        let r = schedule_results(&played, id).unwrap().unwrap();
        assert_eq!(r.tasks.start.len(), case.rows(), "{what}");
        assert_eq!(s.project().generation(), generation, "nothing is saved");

        let name = format!("Plan of {what}");
        let run = s.run("schedule.make_case_scenario", json!({ "schedule": id, "case": what, "name": name }));
        // A formula of the reserves table reads its rates by the table itself, which every scenario shares.
        if changes.iter().any(|c| c.part == "Dig rates") {
            let e = run.unwrap_err().to_string();
            assert!(e.contains(&format!("{what} changes Dig rates, which a formula in Reserves reads")), "{e}");
            continue;
        }
        run.unwrap_or_else(|e| panic!("{what}: {e}"));
        let new = named(&s, &name);
        s.run("schedule.run", json!({ "schedule": new })).unwrap_or_else(|e| panic!("{what}, made: {e}"));
        // Its reasons name the table they read, its own copy where the case changes a parameter table: the one word that's its own.
        let mut output = table(&s, &format!("{name} output"));
        for c in output.columns.iter_mut().filter(|c| c.name == "Why") {
            if let ColumnValues::Text(v) = &mut c.values {
                v.iter_mut().flatten().for_each(|w| *w = w.replace(&format!("Area settings, {name}"), "Area settings"));
            }
        }
        same(&output, "made a scenario");
        assert!(schedule_setup(s.project(), new).unwrap().parts.iter().find(|p| p.part == "cases").unwrap().id.is_none(), "{what}: the cases stay with Base");
        made += 1;
    }
    assert_eq!(made, all.len() - 2);
    for (id, revision) in before {
        assert_eq!(s.project().object(id).unwrap().revision, revision, "{} is as it was", s.project().object(id).unwrap().name);
    }

    // What every scenario shares is copied for the one that changes it, and its cells name the copy.
    let name = "Plan of that lag at its table";
    assert!(words(&table(&s, &format!("{name} dependencies"))).1.iter().flatten().any(|w| w == &format!("Area settings, {name} › lag_days")));
    assert_ne!(reads(&s, named(&s, "Plan of a calendar"), "calendars"), reads(&s, id, "calendars"));
    assert_eq!(reads(&s, named(&s, "Plan of a path"), "calendars"), reads(&s, id, "calendars"));

    // What a case uses is picked, not copied, but where the case changes it too.
    assert_eq!(reads(&s, named(&s, "Plan of another roster"), "calendars"), named(&s, "Night roster"));
    let all = named(&s, "Plan of all of it");
    assert_eq!(reads(&s, all, "table"), named(&s, "Resurvey"));
    assert!(![named(&s, "Night roster"), reads(&s, id, "calendars")].contains(&reads(&s, all, "calendars")));

    let refused = |s: &mut Session, case: &str, name: &str| s.run("schedule.make_case_scenario", json!({ "schedule": id, "case": case, "name": name })).unwrap_err().to_string();
    assert!(refused(&mut s, "a path", "base").contains("there's already something called base"));
    assert!(refused(&mut s, "", "New").contains("as it is it's a scenario already"));
    assert!(refused(&mut s, "Nope", "New").contains("Base has no case Nope"));
    assert!(refused(&mut s, "a path", " ").contains("give the scenario a name"));
}

/// Fifty cases of a pit the size of the large mine, 280,000 tasks: how long side by side, against one run. Run with `cargo test --release -p
/// zd-commands --test schedule_cases -- --ignored timing --nocapture`.
#[test]
#[ignore]
fn timing_fifty_cases_at_the_large_mine_s_size() {
    let mut s = session();
    let mut csv = format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t)\n");
    for i in 0..140_000usize {
        csv.push_str(&format!("S{},B{},{},{},{}\n", i / 700 + 1, i / 2 % 350 + 1, ["U", "L"][i % 2], 9_000 + (i * 7919) % 4_001, 3_000 + (i * 104_729) % 2_503));
    }
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs,truck load\nWaste dig,{WASTE},1,yes,waste\nCoal dig,{COAL},2,yes,coal\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nPC,Waste dig,1500\nLoader,Coal dig,900\n");
    let equipment = import(&mut s, "Equipment", "unit,class,calendar\nEX1,PC,Site\nEX2,PC,Site\nEX3,PC,Site\nEX4,PC,Site\nLD1,Loader,Site\nLD2,Loader,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours,availability,utilisation\nSite,2027-01-01,24,90,80\n");
    s.run("schedule.new", json!({ "name": "Big", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Big");
    let (trucks, cycles) = (part(&mut s, id, "trucks"), part(&mut s, id, "cycles"));
    rows(&mut s, trucks, &["fleet", "from", "trucks", "calendar", "waste", "coal"], &[&["793F", "", "40", "Site", "90", "200"]]);
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "", "", "", "", "30"]]);
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": true })).unwrap();
    let timed = |s: &mut Session, what: &str, command: &str, params: serde_json::Value| {
        let started = std::time::Instant::now();
        let said = s.run(command, params).unwrap().messages[0].clone();
        println!("{what}: {:.1} s ({said})", started.elapsed().as_secs_f64());
    };
    timed(&mut s, "one run, checked first", "schedule.run", json!({ "schedule": id }));
    timed(&mut s, "one run", "schedule.run", json!({ "schedule": id }));

    let cases = part(&mut s, id, "cases");
    let write = |s: &mut Session, of: &dyn Fn(usize) -> [String; 5]| {
        let all: Vec<Vec<String>> = (0..50).map(|k| [vec![format!("Case {k}"), String::new()], of(k).to_vec()].concat()).collect();
        s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": all })).unwrap();
    };
    let row = |w: [&str; 4], to: String| [w[0].to_string(), w[1].into(), w[2].into(), w[3].into(), to];
    write(&mut s, &|k| match k % 3 {
        0 => row(["rates", "process: Waste dig", "rate", "by %"], (k as i64 - 25).to_string()),
        1 => row(["trucks", "", "trucks", "by"], (k as i64 - 25).to_string()),
        _ => row(["calendars", "", "utilisation", "by"], format!("-{}", k as f64 / 4.0)),
    });
    timed(&mut s, "50 cases of rates, trucks and hours, with the scenario", "schedule.run_cases", json!({ "schedule": id }));
    timed(&mut s, "the same with nothing changed", "schedule.run_cases", json!({ "schedule": id }));
    write(&mut s, &|k| row(["dependencies", "rule: along the strip", "lag", "to"], format!("{} h", k + 1)));
    timed(&mut s, "50 cases of a lag, each making its links again", "schedule.run_cases", json!({ "schedule": id }));
    let started = std::time::Instant::now();
    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    println!("the view: {:.0} ms, {} cases", started.elapsed().as_secs_f64() * 1e3, view.cases.len());

    let three = [["C", "Rate", "rates", "process: Waste dig", "rate", "by %", "10"], ["C", "Trucks", "trucks", "", "trucks", "by", "6"], ["C", "Hours", "calendars", "", "utilisation", "by", "3"]];
    s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": three })).unwrap();
    let c = schedule_compare_cases(s.setups(), s.project(), id, "", "C", true).unwrap();
    println!("compared, three changes: {:.1} s, {} runs", c.ms / 1e3, c.runs.len());
    let started = std::time::Instant::now();
    schedule_case_played(s.setups(), s.project(), id, "C").unwrap();
    println!("a case readied to play: {:.1} s", started.elapsed().as_secs_f64());

    // Whole swaps (CL5): another reserves table of the same size, and another calendar.
    let survey = import(&mut s, "Resurvey", &csv);
    s.run("table.levels", json!({ "table": survey, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    import(&mut s, "Night roster", "calendar,from,hours,availability,utilisation\nSite,2027-01-01,20,90,80\n");
    s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": [["Survey", "", "table", "", "", "use", "Resurvey"]] })).unwrap();
    timed(&mut s, "a case on another reserves table, with the scenario", "schedule.run_cases", json!({ "schedule": id }));
    s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": [["Survey", "", "table", "", "", "use", "Resurvey"], ["Nights", "", "calendars", "", "", "use", "Night roster"]] })).unwrap();
    timed(&mut s, "a case on another calendar, the rest kept", "schedule.run_cases", json!({ "schedule": id }));
}

/// By hand, on the mine of one block (above), 40,000 t at 1,000 t/h with its trucks no limit, 40 h as it is. Another reserves
/// table has 25,000 t in that block and 6,000 t in one the scenario's hasn't: 31 h, the first dug by 25 h and the other one
/// said as elsewhere. A calendar of 12 hours a day is half the hours: 80 h; both, 62 h. Hours to a millionth.
#[test]
fn another_table_comes_to_what_it_would_by_hand() {
    let mut s = session();
    let id = mine(&mut s);
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": false })).unwrap();
    let survey = import(&mut s, "Resurvey", &format!("Strip,Block,Seam,{COAL} (t)\nS1,B1,U,25000\nS1,B2,U,6000\n"));
    s.run("table.levels", json!({ "table": survey, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let half = import(&mut s, "Half days", "calendar,from,hours\nSite,2027-01-31,12\n");
    let cases = part(&mut s, id, "cases");
    let table = ["Survey", "", "table", "", "", "use", "Resurvey"];
    let written: [&[&str]; 4] = [&table, &["Half", "", "calendars", "", "", "use", "Half days"], &["Both", "The survey", "table", "", "", "use", "Resurvey"], &["Both", "Half days", "calendars", "", "", "use", "Half days"]];
    rows(&mut s, cases, &CASES, &written);
    run_cases(&mut s, id);
    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    for (case, hand) in view.cases.iter().zip([31.0, 80.0, 62.0]) {
        let run = &case.run.as_ref().unwrap().run;
        near(run.figures.as_ref().unwrap_or_else(|| panic!("{:?}", run.refused)).finish_hour, hand, 1e-6);
    }
    assert_eq!(view.cases[0].said[0].said.as_deref(), Some("Deposit: Resurvey in place of Reserves"));

    let c = schedule_compare_cases(s.setups(), s.project(), id, "", "Survey", true).unwrap();
    near(c.dug[0][0].unwrap(), 40.0, 1e-6);
    near(c.dug[1][0].unwrap(), 25.0, 1e-6);
    assert_eq!((c.dug[1].len(), c.elsewhere), (1, [0, 1]));

    // A change to a table only some cases use puts those out of date, by its name, and no other; one to a table none uses does nothing.
    let changed = |s: &Session| {
        let v = schedule_cases(s.setups(), s.project(), id).unwrap();
        assert_eq!(v.changed, None, "the scenario itself is as it was");
        let each: Vec<Option<String>> = v.cases.iter().map(|c| c.run.as_ref().unwrap()).map(|r| (assert_eq!(r.changed, r.used_changed.is_some()), r.used_changed.clone()).1).collect();
        assert_eq!(v.to_run, each.iter().flatten().count());
        each
    };
    let names = |n: [&str; 3]| n.map(|n| (!n.is_empty()).then(|| n.to_string())).to_vec();
    assert_eq!(changed(&s), names(["", "", ""]));
    import(&mut s, "Spare days", "calendar,from,hours\nSite,2027-01-31,6\n");
    assert_eq!(changed(&s), names(["", "", ""]));
    rows(&mut s, half, &["calendar", "from", "hours"], &[&["Site", "2027-01-31", "6"]]);
    assert_eq!(changed(&s), names(["", "Half days", "Half days"]));
    assert!(run_cases(&mut s, id).starts_with("Base: 2 runs, 2 kept"));
    let half_now = schedule_cases(s.setups(), s.project(), id).unwrap();
    near(half_now.cases[1].run.as_ref().unwrap().run.figures.as_ref().unwrap().finish_hour, 160.0, 1e-6);
    s.run("table.set_rows", json!({ "table": survey, "columns": ["Strip", "Block", "Seam", COAL], "rows": [["S1", "B1", "U", "25000"], ["S1", "B2", "U", "7000"]] })).unwrap();
    assert_eq!(changed(&s), names(["Resurvey", "", "Resurvey"]));

    // One deleted holds back only the cases that use it.
    s.run("object.delete", json!({ "object": half })).unwrap();
    assert_eq!(changed(&s), names(["Resurvey", "Half days", "Resurvey"]));
    run_cases(&mut s, id);
    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    let refused: Vec<Option<String>> = view.cases.iter().map(|c| c.run.as_ref().unwrap().run.refused.clone()).collect();
    assert_eq!(refused, [None, Some("there's no table Half days".into()), Some("Half days: there's no table Half days".into())]);
}

/// Another scenario's path: a change to it there puts the cases that use it out of date, by its name. Its lines go by their own
/// sort, so one here of the same name that says something else refuses the case, and one that says the same is left as it is.
/// The swap goes before a change to the path it takes out. The swaps there are to pick are those that could be made.
#[test]
fn another_scenario_s_path_brings_what_it_goes_by() {
    let (mut s, id) = pit();
    let swap = of("paths", "unit: EX1", "", "use", "Other end first");
    let said = |s: &Session, c: &[CaseChange]| schedule_changes_said(s.setups(), s.project(), id, c).unwrap().pop().unwrap();
    assert_eq!(said(&s, std::slice::from_ref(&swap)).said.as_deref(), Some("Paths: EX1's from Other end first, 2 lines in place of 2, with its sort Back first and grouping Half"));
    let line = of("paths", "unit: EX1; line: 1", "place", "to", "strip: S2-S5");
    assert_eq!(said(&s, &[line.clone(), swap.clone()]).refused.as_deref(), Some("an earlier change is to EX1's path: put this one before it"));
    assert!(said(&s, &[swap.clone(), line]).said.is_some());

    let cases = part(&mut s, id, "cases");
    rows(&mut s, cases, &CASES, &[&["Other end", "", "paths", "unit: EX1", "", "use", "Other end first"]]);
    run_cases(&mut s, id);
    let changed = |s: &Session| schedule_cases(s.setups(), s.project(), id).unwrap().cases[0].run.as_ref().unwrap().used_changed.clone();
    assert_eq!(changed(&s), None);
    let other = named(&s, "Other end first");
    typed(&mut s, other, "sorts", &[(2, "by", "Half, block up")]);
    assert_eq!(changed(&s).as_deref(), Some("Other end first"));

    let sorts = own(&mut s, id, "sorts");
    rows(&mut s, sorts, &["sort", "by"], &[&["back first", "half, block up"]]);
    assert_eq!(said(&s, std::slice::from_ref(&swap)).said.as_deref(), Some("Paths: EX1's from Other end first, 2 lines in place of 2, with its grouping Half"));
    rows(&mut s, sorts, &["sort", "by"], &[&["Back first", "block"]]);
    assert_eq!(said(&s, std::slice::from_ref(&swap)).refused.as_deref(), Some("Other end first's path goes by its sort Back first, which is another here: give one of them another name"));

    let swaps = schedule_case_swaps(s.setups(), s.project(), id).unwrap();
    let said: Vec<(&str, &str, &str, Vec<&str>)> = swaps.iter().map(|w| (w.part.as_str(), w.unit.as_str(), w.now.as_str(), w.choices.iter().map(String::as_str).collect())).collect();
    assert_eq!(
        said,
        [
            ("table", "", "Reserves", vec!["Resurvey"]),
            ("calendars", "", "Calendars", vec!["Night roster"]),
            ("downtime", "", "Downtime", vec!["Wet season"]),
            ("paths", "", "4 lines", vec!["Other end first"]),
            ("paths", "EX1", "2 lines", vec!["Other end first"]),
            ("paths", "EX2", "2 lines", vec!["Other end first"]),
        ]
    );

    // With no path of its own a unit can still take one, after those there are.
    let paths = reads(&s, id, "paths");
    rows(&mut s, paths, &["unit", "line", "process", "place"], &[&["EX2", "1", "Waste dig", ""]]);
    let swaps = schedule_case_swaps(s.setups(), s.project(), id).unwrap();
    assert_eq!(swaps.iter().filter(|w| w.part == "paths").map(|w| (w.unit.as_str(), w.now.as_str())).collect::<Vec<_>>(), [("", "1 line"), ("EX2", "1 line"), ("EX1", "")]);
    rows(&mut s, sorts, &["sort", "by"], &[&["", ""]]);
    let said = schedule_changes_said(s.setups(), s.project(), id, &[swap]).unwrap().remove(0);
    assert_eq!(said.said.as_deref(), Some("Paths: EX1's from Other end first, 2 lines in place of 0, with its sort Back first and grouping Half"));
}

/// A set of dependencies switched off, every line of it, and one line off: the same as those lines typed no, to the last digit.
#[test]
fn a_set_or_a_line_of_dependencies_is_switched_off() {
    let made = || {
        let (mut s, id) = pit();
        let deps = reads(&s, id, "dependencies");
        rows(&mut s, deps, &["rule", "within", "lag", "set"], &[&["process order", "", "", ""], &["down the stack", "", "", "Slow"], &["along the strip", "", "60 h", "Slow"], &["across strips", "Area", "Area settings › lag_days", ""]]);
        let sets = own(&mut s, id, "sets");
        rows(&mut s, sets, &["set", "pits"], &[&["Slow", "Area: North, South"]]);
        (s, id)
    };
    let (s, id) = made();
    let mut finishes = vec![schedule_case_output(s.setups(), s.project(), id, &[]).unwrap()];
    for (place, off) in [("set: Slow", vec![2, 3]), ("rule: along the strip", vec![3])] {
        let mine = schedule_case_output(s.setups(), s.project(), id, &[of("dependencies", place, "on", "to", "no")]).unwrap_or_else(|e| panic!("{place}: {e}"));
        let (mut t, tid) = made();
        let deps = reads(&t, tid, "dependencies");
        let (mut columns, mut lines) = words(match &t.project().object(deps).unwrap().body { Body::Table(t) => t, _ => panic!("a table") });
        columns.push("on".into());
        lines.iter_mut().enumerate().for_each(|(r, l)| l.push(if off.contains(&(r + 1)) { "no".into() } else { String::new() }));
        t.run("table.set_rows", json!({ "table": deps, "columns": columns, "rows": lines })).unwrap();
        t.run("schedule.run", json!({ "schedule": tid })).unwrap();
        let hand = table(&t, "Base output");
        assert!(mine.columns.iter().zip(&hand.columns).all(|(a, b)| a == b), "{place}");
        assert!(finishes.iter().all(|f| f.columns != mine.columns), "{place} changes it");
        finishes.push(mine);
    }
}
