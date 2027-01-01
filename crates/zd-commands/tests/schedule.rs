//! `schedule.run` end to end (decision 0100, amended 6 December; its setup, 0120): CSVs read in as tables (the reserves
//! table, processes, rates, calendars, and equipment and downtime where a case has them), the reserves table given its
//! levels, then scheduled.
//!
//! The case worked out by hand (as in `zd-sched`'s sequence test): strip S1 of five blocks, seam U over L, each leaf
//! 10,000 BCM of waste and 5,000 t of coal; an excavator at 1,000 BCM/h and a loader at 500 t/h; from 30 January 2027
//! at 17.5 hours a day. The last coal is done 120 operating hours in, 20:34 on 5 February. Totals are exact: every
//! quantity is the table's own, split at a month's edge by operating hours either side (a period's share to 1e-6, clock
//! times being kept to a billionth of an hour; each total to 1e-9, relative).

use serde_json::json;
use zd_commands::{RunRecord, Session};
use zd_core::{Body, ChangeKind, ColumnValues, ObjectId, Table};

const TOLERANCE: f64 = 1e-9;

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    let r = s.run("table.import", json!({ "name": name, "csv": csv })).unwrap();
    created(&r)[0]
}

fn table(s: &Session, id: ObjectId) -> Table {
    match &s.project().object(id).unwrap().body {
        Body::Table(t) => (**t).clone(),
        other => panic!("not a table: {other:?}"),
    }
}

fn by_name(s: &Session, name: &str) -> Table {
    let o = s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no object {name}"));
    table(s, o.id)
}

fn numbers(t: &Table, name: &str) -> Vec<f64> {
    match &t.column(name).unwrap_or_else(|| panic!("no column {name}")).values {
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap_or(0.0)).collect(),
        ColumnValues::Text(_) => panic!("{name} is words"),
    }
}

fn words(t: &Table, name: &str) -> Vec<String> {
    match &t.column(name).unwrap_or_else(|| panic!("no column {name}")).values {
        ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        ColumnValues::Number(_) => panic!("{name} is numbers"),
    }
}

/// A reserves table of `strips` strips of `blocks` blocks, each with `seams` seams, every leaf `waste` BCM and `coal` t.
fn reserves_csv(strips: usize, blocks: usize, seams: &[&str], waste: f64, coal: f64) -> String {
    let mut csv = String::from("Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t)\n");
    for s in 1..=strips {
        for b in 1..=blocks {
            for seam in seams {
                csv.push_str(&format!("S{s},B{b},{seam},{waste},{coal}\n"));
            }
        }
    }
    csv
}

struct Ids {
    table: ObjectId,
    processes: ObjectId,
    rates: ObjectId,
    calendars: ObjectId,
}

fn tables(s: &mut Session, reserves: &str, seams: &[&str]) -> Ids {
    let table = import(s, "Reserves", reserves);
    s.run("table.levels", json!({ "table": table, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": seams, "fixed": true }] })).unwrap();
    let processes = import(s, "Processes", "process,field,order,digs\nWaste dig,Scheduled\\Waste\\volume,1,yes\nCoal dig,Scheduled\\Coal\\tonnes,2,yes\n");
    let rates = import(s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\nLD1,Coal dig,500\n");
    let calendars = import(s, "Calendars", "from,hours\n2027-01-30,17.5\n");
    Ids { table, processes, rates, calendars }
}

#[test]
fn a_strip_is_scheduled_as_worked_out_by_hand_and_adds_back_to_the_table() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    let before = s.project().object(ids.table).unwrap().revision;
    let r = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "name": "Base" }))
        .unwrap();
    assert_eq!(created(&r).len(), 1, "the output alone (0130, S3)");
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("Base: 20 tasks on 2 units, 2027-01-30 00:00 to 2027-02-05 20:34"), "{said}");
    // 120 operating hours at 17.5 a day (all rostered hours operate here); each unit worked 100 of them.
    assert!(said.contains("EX1: 120 h rostered, 0 lost to downtime, 120 available, 120 operating, 100 worked (83 % of operating)"), "{said}");
    assert!(said.contains("31 links: 10 process order, 5 down the stack, 16 along the strip"), "{said}");
    assert!(said.contains("Waste dig: 100,000 m3 from Scheduled\\Waste\\volume, equal to the table's total"), "{said}");
    assert!(said.contains("Coal dig: 50,000 t from Scheduled\\Coal\\tonnes, equal to the table's total"), "{said}");

    let log = by_name(&s, "Base output");
    assert_eq!(log.rows(), 20);
    assert_eq!(words(&log, "Block")[..4], ["B1", "B2", "B1", "B1"]);
    assert_eq!(words(&log, "Finish").last().unwrap(), "2027-02-05 20:34");

    // Each unit's clock is kept with it, a line a unit, and each task's operating start and finish.
    let output = s.project().objects().find(|o| o.name == "Base output").unwrap();
    assert_eq!(output.attributes.get("schedule table"), Some(&zd_core::AttrValue::Text("output".into())));
    let Some(zd_core::AttrValue::Text(clocks)) = output.attributes.get("unit clocks") else { panic!("no clocks kept") };
    assert_eq!(clocks.lines().map(|l| l.split('\t').next().unwrap()).collect::<Vec<_>>(), ["EX1", "LD1"]);
    // 120 operating hours, to the billionth of an hour clock times are kept to.
    assert!((numbers(&log, "Operating finish").last().unwrap() - 120.0).abs() < 1e-6);
    // The reserves table is only read.
    assert_eq!(s.project().object(ids.table).unwrap().revision, before);
}

#[test]
fn a_table_not_ready_or_a_setup_that_fails_its_check_is_refused_and_nothing_is_made() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 2, &["U"], 100.0, 50.0), &["U"]);
    let objects = s.project().objects().count();
    let rates = import(&mut s, "Loader only", "unit,process,rate\nLD1,Coal dig,500\n");
    let e = s.run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": rates, "calendars": ids.calendars })).unwrap_err();
    assert!(e.to_string().contains("Every task has a unit that may do it: Waste dig: 2 tasks no unit may do, first S1 › B1 › U."), "{e}");
    assert_eq!(s.project().objects().count(), objects + 1, "only the rates table read in");
    let processes = import(&mut s, "Unlinked", "process,field,order\nWaste dig,,1\nCoal dig,Scheduled\\Coal\\tonnes,2\n");
    let e = s.run("schedule.run", json!({ "table": ids.table, "processes": processes, "rates": ids.rates, "calendars": ids.calendars })).unwrap_err();
    assert!(e.to_string().contains("Waste dig isn't linked to a field."), "{e}");

    // A row whose seam isn't on the Fixed list: the table isn't ready.
    let bad = import(&mut s, "Off list", "Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t)\nS1,B1,U,1,1\nS1,B2,X,1,1\n");
    s.run("table.levels", json!({ "table": bad, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    let e = s.run("schedule.run", json!({ "table": bad, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars })).unwrap_err();
    assert!(e.to_string().contains("isn't ready for a schedule"), "{e}");
}

/// A pit-sized case for the timing: 20 strips of 50 blocks, three seams, waste and coal on every leaf: 6,000 tasks, three
/// excavators and two loaders. Printed: tasks, links, milliseconds.
#[test]
fn a_pit_of_six_thousand_tasks_schedules_in_well_under_a_second() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(20, 50, &["U", "M", "L"], 40_000.0, 12_000.0), &["U", "M", "L"]);
    let equipment = import(&mut s, "Equipment", "unit,class\nEX1,PC5500\nEX2,PC5500\nEX3,PC4000\nLD1,Loader\nLD2,Loader\n");
    let rates = import(&mut s, "Big fleet", "unit,process,where,rate\nEX3,Waste dig,,1500\nPC5500,Waste dig,,1800\nLoader,Coal dig,,900\n");
    let paths = import(&mut s, "Big fleet paths", "unit,line,process,place\nEX3,1,Waste dig,seam: U\nPC5500,1,Waste dig,seam: M; strip: S1\nPC5500,2,Waste dig,\nEX3,2,Waste dig,\n");
    let calendars = import(&mut s, "Calendars", "from,hours,availability,utilisation\n2027-01-30,22,88,85\n2028-01-01,22,90,86\n");
    let downtime = import(&mut s, "Downtime", "who,from,to,hours,reason\nPC5500,2027-12-24,2027-12-27,,Christmas\nLoader,2027-02-01,2027-02-28,6,Wet\n");
    let started = std::time::Instant::now();
    let r = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": rates, "paths": paths, "equipment": equipment, "calendars": calendars, "downtime": downtime, "name": "Pit" }))
        .unwrap();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    println!("{said}\nwhole command, tables written: {ms:.0} ms");
    assert!(said.contains("Pit: 6,000 tasks on 5 units"), "{said}");
    assert!(said.contains("equal to the table's total"), "{said}");
    let log = by_name(&s, "Pit output");
    let waste: f64 = numbers(&log, "Done\\Waste dig").iter().sum();
    assert!((waste - 3_000.0 * 40_000.0).abs() <= TOLERANCE * waste);
}

/// The setup in full on a small case worked by hand: two strips of two blocks, seam U, each leaf 10,000 BCM and 5,000 t.
/// One calendar of 24 hours a day at 50 % availability (12 operating hours a day, half an hour for each of the clock),
/// with 1 January lost to all of it. EX1's home is strip S1 and EX2's S2, each class-mate's strip second; the loader
/// loads anywhere. Nothing starts before 2 January (24 h). Each excavator digs its own strip's two blocks, 20 clock
/// hours each (24–44, 44–64). The loader takes S1 B1 at 44, S1 B2 at 64 (first in the table's order), then S2 B1 (released
/// at 44, so it waited 40 h) and S2 B2, finishing at 124 h, 04:00 on 6 January. EX1 to then: 124 h rostered, 24 lost,
/// (124 − 24) × 50 % = 50 available and operating, 20 worked.
#[test]
fn units_keep_to_their_home_strips_and_work_their_own_hours() {
    let mut s = session();
    let table = import(&mut s, "Reserves", &reserves_csv(2, 2, &["U"], 10_000.0, 5_000.0));
    s.run("table.levels", json!({ "table": table, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs,on\nDrill,,0,no,no\nWaste dig,Scheduled\\Waste\\volume,1,yes,\nCoal dig,Scheduled\\Coal\\tonnes,2,yes,\n");
    let equipment = import(&mut s, "Equipment", "unit,class,calendar\nEX1,PC5500,Fleet\nEX2,PC5500,Fleet\nLD1,Loader,Fleet\n");
    let rates = import(&mut s, "Rates", "unit,process,where,rate\nEX1,Waste dig,strip: S1,1000\nEX2,Waste dig,strip: S2,1000\nPC5500,Waste dig,,1000\nLoader,Coal dig,,500\nEX1,Drill,,10\n");
    let paths = import(&mut s, "Paths", "unit,line,process,place\nEX1,1,Waste dig,strip: S1\nEX2,1,Waste dig,strip: S2\nPC5500,2,Waste dig,\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours,availability\nFleet,2027-01-01,24,50\n");
    let downtime = import(&mut s, "Downtime", "who,from,to,reason\nFleet,2027-01-01,2027-01-01,Stand down\n");
    let r = s
        .run("schedule.run", json!({ "table": table, "processes": processes, "rates": rates, "paths": paths, "equipment": equipment, "calendars": calendars, "downtime": downtime, "name": "Home" }))
        .unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("Home: 8 tasks on 3 units, 2027-01-01 00:00 to 2027-01-06 04:00"), "{said}");
    assert!(said.contains("EX1: 124 h rostered, 24 lost to downtime, 50 available, 50 operating, 20 worked (40 % of operating)"), "{said}");
    assert!(said.contains("LD1: 124 h rostered, 24 lost to downtime, 50 available, 50 operating, 40 worked (80 % of operating)"), "{said}");
    let log = by_name(&s, "Home output");
    let (units, strips, starts) = (words(&log, "Unit"), words(&log, "Strip"), words(&log, "Start"));
    for i in 0..log.rows() {
        if units[i] != "LD1" {
            assert_eq!(strips[i], if units[i] == "EX1" { "S1" } else { "S2" }, "{} left home", units[i]);
        }
    }
    assert!(starts.iter().all(|w| w.as_str() >= "2027-01-02 00:00"), "nothing on the day lost: {starts:?}");
    let why = words(&log, "Why");
    assert!(why.iter().any(|w| w.contains("waited 40.0 h for a unit")), "{why:?}");
    assert_eq!(numbers(&log, "Rates row")[0], 1.0, "EX1's own row gave its rate");
    assert_eq!(words(&log, "Path")[0], "line 1: strip: S1", "and its path line 1 put it there");
    assert!(why[0].contains("path line 1"), "the why names the path line: {}", why[0]);
}

/// Strips S1 and S2 of two blocks, U over L, 10,000 BCM and 5,000 t a leaf, a calendar of 24 hours a day, with its
/// calculated columns put on as in the grid.
fn lookup_case(s: &mut Session, dig_rates: &str) -> Ids {
    lookup_case_by(s, dig_rates, r#"def formula(row):
    row.ex1_dig = lookup("Dig rates", "bcm_per_hour", strip=row.Strip)
"#)
}

fn lookup_case_by(s: &mut Session, dig_rates: &str, dig: &str) -> Ids {
    let table = import(s, "Reserves", &reserves_csv(2, 2, &["U", "L"], 10_000.0, 5_000.0));
    s.run("table.levels", json!({ "table": table, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    s.run("parameters.save", json!({ "name": "Dig rates", "csv": dig_rates })).unwrap();
    let rom = r#"def formula(row):
    row.rom_t = row["Scheduled\\Coal\\tonnes"] * 1.25
"#;
    s.run("table.calculate", json!({ "table": table, "column": { "name": "ex1_dig", "unit": "BCM/h", "script": dig, "rule": { "by": "same", "total": "largest" } } })).unwrap();
    s.run("table.calculate", json!({ "table": table, "column": { "name": "rom_t", "unit": "t", "script": rom, "rule": { "by": "sum" } } })).unwrap();
    let processes = import(s, "Processes", "process,field,order,digs\nWaste dig,Scheduled\\Waste\\volume,1,yes\nCoal dig,rom_t,2,yes\n");
    let rates = import(s, "Rates", "unit,process,where,rate\nEX1,Waste dig,,ex1_dig\nLD1,Coal dig,rom_t: >6000,625\n");
    let calendars = import(s, "Calendars", "from,hours\n2027-01-01,24\n");
    Ids { table, processes, rates, calendars }
}

/// Rates from a lookup (0120): the rate column is a calculated column of the table, each leaf's rate looked up in a
/// parameter table, and the schedule reads it as the grid shows it. Worked by hand: Dig rates gives EX1 1,000 BCM/h on
/// S1 and 500 on S2, so EX1 works 4 × 10 + 4 × 20 = 120 h. Coal dig is linked to a calculated column too (ROM tonnes,
/// 1.25 × the coal: 6,250 t a leaf, 50,000 t in all), and LD1's row keeps to leaves where it is over 6,000 (all eight)
/// at 625 t/h: 8 × 10 = 80 h. Exact: every rate and quantity divides evenly.
#[test]
fn rates_and_fields_from_calculated_columns_are_read_as_the_grid_shows_them() {
    let mut s = session();
    let ids = lookup_case(&mut s, "when strip,bcm_per_hour\nS1,1000\nS2,500\n");
    let before = s.project().object(ids.table).unwrap().revision;
    let r = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "name": "Base" }))
        .unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("Base: 16 tasks on 2 units"), "{said}");
    assert!(said.contains("Waste dig: 80,000 m3 from Scheduled\\Waste\\volume, equal to the table's total"), "{said}");
    assert!(said.contains("Coal dig: 50,000 t from rom_t, equal to the table's total"), "{said}");
    let unit_line = |u: &str| said.lines().find(|l| l.starts_with(&format!("{u}: "))).unwrap_or_else(|| panic!("no line for {u}: {said}")).to_string();
    assert!(unit_line("EX1").contains(", 120 worked ("), "{}", unit_line("EX1"));
    assert!(unit_line("LD1").contains(", 80 worked ("), "{}", unit_line("LD1"));

    // Each waste dig took its strip's rate from the lookup.
    let log = by_name(&s, "Base output");
    let (process, strip, rate) = (words(&log, "Process"), words(&log, "Strip"), numbers(&log, "Rate"));
    for i in 0..log.rows() {
        let want = match (process[i].as_str(), strip[i].as_str()) {
            ("Waste dig", "S1") => 1_000.0,
            ("Waste dig", _) => 500.0,
            _ => 625.0,
        };
        assert!((rate[i] - want).abs() <= TOLERANCE * want, "{} on {}: {}", process[i], strip[i], rate[i]);
    }
    // The table is only read: its calculated columns stay formulas.
    let after = s.project().object(ids.table).unwrap();
    assert_eq!(after.revision, before);
    let Body::Table(t) = &after.body else { panic!("not a table") };
    assert!(t.column("ex1_dig").is_none() && t.calculated.len() == 2);
}

/// The same rates looked up by passing the row (0122, D2b): `lookup("Dig rates", "bcm_per_hour", row)` fits the
/// table's `strip` filter from the row's own Strip (case aside) and its `seam` filter from its Seam, so the rows given by
/// strip and seam give EX1 1,000 BCM/h on S1 and 500 on S2's U and L alike: 120 h, as the keys given by hand give.
#[test]
fn a_lookup_passed_the_row_reads_the_table_s_filters_from_it() {
    let mut s = session();
    let dig = "def formula(row):
    row.ex1_dig = lookup(\"Dig rates\", \"bcm_per_hour\", row)
";
    let ids = lookup_case_by(&mut s, "when strip,when seam,bcm_per_hour
S1,,1000
S2,U,500
S2,L,500
", dig);
    let r = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "name": "Base" }))
        .unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("
");
    let ex1 = said.lines().find(|l| l.starts_with("EX1: ")).unwrap_or_else(|| panic!("no line for EX1: {said}"));
    assert!(ex1.contains(", 120 worked ("), "{ex1}");
}

/// A lookup that finds no row for S2 (no default) leaves S2's leaves with no rate: EX1 may not dig them, the check
/// refuses the run, and says why, naming the column and the first leaf it stopped on.
#[test]
fn a_lookup_with_no_row_for_a_leaf_is_said_with_the_tasks_no_unit_may_do() {
    let mut s = session();
    let ids = lookup_case(&mut s, "when strip,bcm_per_hour\nS1,1000\n");
    let e = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "name": "Base" }))
        .unwrap_err()
        .to_string();
    assert!(e.contains("Waste dig: 4 tasks no unit may do, first S2 › B1 › U"), "{e}");
    assert!(e.contains("ex1_dig: no value on 4 rows, first S2 › B1 › U"), "{e}");
}

/// The calendar as a table updated from CSV (0120): five strips of one block, seam U, 10,000 BCM a leaf, EX1 at 1,000
/// BCM/h on the calendar Dig, 24 hours a day, so each strip is 10 h and the strips don't wait on each other. Worked by
/// hand, each run's end:
///
/// - Read in: count 1 (no count column), EX1 digs the five one after another, 50 h, 02:00 on 3 January.
/// - Update and add: a file giving Dig a count of 1 from 1 January and 2 from 2 January, the new date first. The new
///   row lands last, after the calendar Other, and the reader sorts it. The count is a factor on EX1's hours: 24
///   operating hours on 1 January, then 48 a day, so the other 26 take 13 clock hours, done at 37 h, 13:00 on 2 January.
/// - Replace the calendars it names: Dig becomes one row, 20 hours a day counting 2 from the start, 40 operating hours
///   a day; Other's row is left as it is. 50 operating hours is 30 clock hours, 06:00 on 2 January.
/// - Replace the whole table: one row, Dig at 24 hours counting 1; Other is taken out. 50 h again.
/// - The equipment's own count a formula, a lookup into the parameter table Fleet plan by unit: EX1 2.5, so 60
///   operating hours a day and 50 take 20 h, 20:00 on 1 January. The equipment table stays a formula.
#[test]
fn a_calendar_read_from_csv_counts_by_date_and_a_unit_s_count_may_be_a_formula() {
    use zd_commands::builtin::{RecordsMode, RecordsTarget, RemoveRows, UpdateRecordsParams};
    let mut s = session();
    let reserves = import(&mut s, "Reserves", &reserves_csv(5, 1, &["U"], 10_000.0, 5_000.0));
    s.run("table.levels", json!({ "table": reserves, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nWaste dig,Scheduled\\Waste\\volume,1,yes\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Dig\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nDig,2027-01-01,24\nOther,2027-01-01,10\n");
    let run = |s: &mut Session, name: &str| {
        let r = s
            .run("schedule.run", json!({ "table": reserves, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "name": name }))
            .unwrap();
        r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n")
    };
    let read = |csv: &str, mode: RecordsMode, remove: Option<RemoveRows>| UpdateRecordsParams {
        target: RecordsTarget::Table { table: calendars },
        csv: csv.into(),
        key: vec!["calendar".into(), "from".into()],
        mode,
        add: true,
        remove,
    };

    let said = run(&mut s, "One");
    assert!(said.contains("One: 5 tasks on 1 units, 2027-01-01 00:00 to 2027-01-03 02:00"), "{said}");

    let r = s.run("table.update_records", serde_json::to_value(read("calendar,from,hours,count\nDig,2027-01-02,24,2\nDig,2027-01-01,24,1\n", RecordsMode::Update, None)).unwrap()).unwrap();
    let notes: Vec<String> = r.notes.iter().map(|n| n.text.clone()).collect();
    assert_eq!(notes, ["1 of 2 records matched 1 rows; 1 value changed", "1 row added, 0 taken out"]);
    let cal = table(&s, calendars);
    assert_eq!(words(&cal, "from"), ["2027-01-01", "2027-01-01", "2027-01-02"], "the new row lands last");
    let said = run(&mut s, "Two");
    assert!(said.contains("Two: 5 tasks on 1 units, 2027-01-01 00:00 to 2027-01-02 13:00"), "{said}");
    let log = by_name(&s, "Two output");
    assert_eq!(words(&log, "Start")[3], "2027-01-02 03:00", "S4 starts as S3 ends: 4 h of S3 on 1 January, 3 the next day");

    let r = s.run("table.update_records", serde_json::to_value(read("calendar,from,hours,count\nDig,2027-01-01,20,2\n", RecordsMode::Replace, Some(RemoveRows::Within("calendar".into())))).unwrap()).unwrap();
    assert!(r.notes.iter().any(|n| n.text == "0 rows added, 1 taken out"), "{:?}", r.notes);
    let cal = table(&s, calendars);
    assert_eq!((words(&cal, "calendar"), numbers(&cal, "hours")), (vec!["Dig".to_string(), "Other".to_string()], vec![20.0, 10.0]), "Other is left as it was");
    let said = run(&mut s, "Three");
    assert!(said.contains("Three: 5 tasks on 1 units, 2027-01-01 00:00 to 2027-01-02 06:00"), "{said}");

    s.run("table.update_records", serde_json::to_value(read("calendar,from,hours,count\nDig,2027-01-01,24,1\n", RecordsMode::Replace, Some(RemoveRows::All))).unwrap()).unwrap();
    assert_eq!(table(&s, calendars).rows(), 1);
    let said = run(&mut s, "Four");
    assert!(said.contains("Four: 5 tasks on 1 units, 2027-01-01 00:00 to 2027-01-03 02:00"), "{said}");

    // A date given twice in one calendar is refused, naming both rows.
    s.run("table.update_records", serde_json::to_value(UpdateRecordsParams { key: vec!["calendar".into(), "from".into(), "hours".into()], ..read("calendar,from,hours,count\nDig,2027-01-01,12,1\n", RecordsMode::Update, None) }).unwrap()).unwrap();
    let e = s
        .run("schedule.run", json!({ "table": reserves, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "name": "Five" }))
        .unwrap_err()
        .to_string();
    assert!(e.contains("the calendar Dig gives 2027-01-01 twice, rows 1 and 2"), "{e}");

    // The row of 12 hours taken out again (keyed by its hours too), so the formula's runs read one row a date.
    let one = read("calendar,from,hours,count\nDig,2027-01-01,24,1\n", RecordsMode::Replace, Some(RemoveRows::All));
    s.run("table.update_records", serde_json::to_value(UpdateRecordsParams { key: vec!["calendar".into(), "from".into(), "hours".into()], ..one }).unwrap()).unwrap();
    assert_eq!(table(&s, calendars).rows(), 1);
    let plan = created(&s.run("parameters.save", json!({ "name": "Fleet plan", "csv": "when unit,machines\nEX1,2.5\n" })).unwrap())[0];
    let count = r#"def formula(row):
    row.count = lookup("Fleet plan", "machines", unit=row.unit)
"#;
    s.run("table.calculate", json!({ "table": equipment, "column": { "name": "count", "unit": "", "script": count, "rule": { "by": "sum" } } })).unwrap();
    let said = run(&mut s, "Counted");
    assert!(said.contains("Counted: 5 tasks on 1 units, 2027-01-01 00:00 to 2027-01-01 20:00"), "{said}");
    let Body::Table(t) = &s.project().object(equipment).unwrap().body else { panic!("not a table") };
    assert!(t.column("count").is_none() && t.calculated.len() == 1, "the equipment's count stays a formula");

    // A unit the lookup has no row for has no count: refused, not read as 1.
    s.run("parameters.save", json!({ "table": plan, "name": "Fleet plan", "csv": "when unit,machines\nEX2,2\n" })).unwrap();
    let e = s
        .run("schedule.run", json!({ "table": reserves, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "name": "Six" }))
        .unwrap_err()
        .to_string();
    assert!(e.contains("Six: a calculated column of the equipment table can't be worked out. count: no value on 1 row, first EX1 › Dig (line 2: no row of Fleet plan gives machines for unit EX1)"), "{e}");
}

/// A schedule as an object (0120, workstream 2), worked by hand on five strips of one 10,000 BCM block, seam U:
///
/// - `schedule.new` makes it, its own five setup tables (the dependencies the three rules) and, the project having none,
///   a site calendar (one row, Site at 24 hours from 1 January 2027) and a site downtime for any schedule to share
///   (0130); its check says the processes table has no rows.
/// - Rows written as the setup page writes them: Waste dig linked to the waste volume; EX1, a PC5500 counted 2, on
///   Site; the class's rate 1,000 BCM/h. The check passes: 50 h of work against EX1's 17,520 h in the first year (24 ×
///   365 × 2). Run by the schedule, 48 operating hours a day: done in 25 h, 01:00 on 2 January.
/// - EX1 counted 1 and run again: the same five tables revised, 50 h, 02:00 on 3 January; one undo puts the run before
///   back.
/// - Saved and opened again, the schedule reads the same tables.
#[test]
fn a_schedule_is_made_with_its_setup_tables_edited_checked_and_run_again_in_place() {
    let mut s = session();
    let reserves = import(&mut s, "Reserves", &reserves_csv(5, 1, &["U"], 10_000.0, 5_000.0));
    s.run("table.levels", json!({ "table": reserves, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    let r = s.run("schedule.new", json!({ "name": "Base", "table": reserves, "start": "2027-01-01" })).unwrap();
    assert_eq!(created(&r).len(), 14, "the schedule and its thirteen tables");
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    let view = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    let names: Vec<String> = view.parts.iter().map(|p| p.name.clone().unwrap_or_default()).collect();
    assert_eq!(names, ["Reserves", "Base processes", "Base equipment", "Base rates", "Base paths", "Site calendar", "Site downtime", "Base dependencies", "Base sets", "Base names", "Base groups", "Base sorts", "Base periods", "Base fields", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", ""], "its tables, nothing to blend with (0135), no trucks (0136), no dumps or costs (0139), no levers or cases (0137), no reports (0138) and no starting surface yet");
    let deps = view.tables.iter().find(|t| t.part == "dependencies").unwrap();
    assert_eq!(deps.rows.iter().map(|r| r[0].as_str()).collect::<Vec<_>>(), ["process order", "down the stack", "along the strip"], "the three rules a schedule has with none");
    let cal = view.tables.iter().find(|t| t.part == "calendars").unwrap();
    assert_eq!(cal.rows, [["Site", "2027-01-01", "24", "", "", "", ""]]);
    assert!(!view.ready && view.check.iter().any(|l| !l.ok && l.said.contains("the processes table has no rows")), "{:?}", view.check);
    assert_eq!(view.tasks, 0, "no tasks till the check can make them");

    let part = |view: &zd_commands::builtin::ScheduleSetupView, p: &str| view.tables.iter().find(|t| t.part == p).unwrap().id;
    let write = |s: &mut Session, table: ObjectId, columns: &[&str], rows: Vec<Vec<&str>>| {
        s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
    };
    write(&mut s, part(&view, "processes"), &["process", "order", "digs", "field", "by", "on"], vec![vec!["Waste dig", "1", "yes", "Scheduled\\Waste\\volume", "", ""]]);
    write(&mut s, part(&view, "equipment"), &["unit", "class", "calendar", "arrives", "leaves", "count"], vec![vec!["EX1", "PC5500", "Site", "", "", "2"]]);
    write(&mut s, part(&view, "rates"), &["unit", "process", "where", "rate"], vec![vec!["PC5500", "Waste dig", "", "1000"]]);
    let view = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    assert!(view.ready, "{:?}", view.check);
    assert_eq!(view.tasks, 5, "a task a block of five strips");
    let cap = &view.capacity[0];
    assert_eq!((cap.process.as_str(), cap.units.clone()), ("Waste dig", vec!["EX1".to_string()]));
    assert!((cap.work - 50.0).abs() <= TOLERANCE * 50.0 && (cap.hours - 17_520.0).abs() <= TOLERANCE * 17_520.0, "{cap:?}");
    assert_eq!(view.unit_hours.len(), 1);
    // The dependencies' three rules, each by its row; one block a strip, so none links anything.
    let rules: Vec<(Option<usize>, &str, usize)> = view.rules.iter().map(|r| (r.row, r.name.as_str(), r.links)).collect();
    assert_eq!(rules, [(Some(1), "process order", 0), (Some(2), "down the stack", 0), (Some(3), "along the strip", 0)]);

    let r = s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("Base: 5 tasks on 1 units, 2027-01-01 00:00 to 2027-01-02 01:00"), "{said}");
    let output = s.project().objects().find(|o| o.name == "Base output").unwrap().id;
    let objects = s.project().objects().count();
    let results = zd_commands::builtin::schedule_setup(s.project(), id).unwrap().results;
    let whats: Vec<&str> = results.iter().map(|r| r.what.as_str()).collect();
    assert_eq!(whats, ["output"], "the setup view lists its run's output");
    assert_eq!(results[0].id, output);

    write(&mut s, part(&view, "equipment"), &["unit", "class", "calendar", "arrives", "leaves", "count"], vec![vec!["EX1", "PC5500", "Site", "", "", "1"]]);
    let r = s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("Base: 5 tasks on 1 units, 2027-01-01 00:00 to 2027-01-03 02:00"), "{said}");
    assert_eq!(s.project().objects().count(), objects, "run again, its output is revised, none made");
    assert_eq!(r.outputs.iter().filter(|o| o.change == ChangeKind::Revised).count(), 1, "its output");
    assert_eq!(words(&table(&s, output), "Finish").last().unwrap(), "2027-01-03 02:00");
    s.undo();
    assert_eq!(words(&table(&s, output), "Finish").last().unwrap(), "2027-01-02 01:00", "one undo puts the run before back");

    // Refused: a number column given words, a column left out, a calculated one given.
    let e = s.run("table.set_rows", json!({ "table": part(&view, "equipment"), "columns": ["unit", "class", "calendar", "arrives", "leaves", "count"], "rows": [["EX1", "", "Site", "", "", "two"]] })).unwrap_err().to_string();
    assert!(e.contains("row 1: count is \"two\", a number"), "{e}");
    let e = s.run("table.set_rows", json!({ "table": part(&view, "equipment"), "columns": ["unit"], "rows": [["EX1"]] })).unwrap_err().to_string();
    assert!(e.contains("give every column: class is missing"), "{e}");
    let e = s.run("table.set_rows", json!({ "table": reserves, "columns": ["Strip"], "rows": [] })).unwrap_err().to_string();
    assert!(e.contains("give every column"), "{e}");

    // A schedule with no dependencies table (as every one before D1) gets one made: the three rules, picked, one undo.
    let e = s.run("schedule.make_part", json!({ "schedule": id, "part": "dependencies" })).unwrap_err().to_string();
    assert!(e.contains("Base reads Base dependencies as its dependencies already"), "{e}");
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dependencies": null } })).unwrap();
    let r = s.run("schedule.make_part", json!({ "schedule": id, "part": "dependencies" })).unwrap();
    assert_eq!(r.messages[0], "Base: made Base dependencies, its own, and picked it as its dependencies");
    let view = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    let deps = view.tables.iter().find(|t| t.part == "dependencies").unwrap();
    assert_eq!((deps.name.as_str(), deps.rows.len(), deps.own_rows), ("Base dependencies", 3, true), "the one taken off went with it, so its name is free");

    // Its tables picked again: equipment taken off, the rates naming the unit.
    s.run("schedule.set", json!({ "schedule": id, "parts": { "equipment": null } })).unwrap();
    let Body::Schedule(sch) = &s.project().object(id).unwrap().body else { panic!("not a schedule") };
    let sch = (**sch).clone();
    assert_eq!(sch.equipment, None);

    let dir = std::env::temp_dir().join(format!("zd-schedule-{}-{}", std::process::id(), zd_core::RunId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Schedule test.zdp");
    s.save(&path).unwrap();
    let again = Session::open(&path).unwrap();
    let Body::Schedule(read) = &again.project().object(id).unwrap().body else { panic!("not a schedule") };
    assert_eq!(**read, sch, "saved and opened again, it reads the same tables");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Results tab's view (S2) of the hand-worked strip made as a schedule: read back from its tables, it says what the
/// hand says. 20 tasks to 20:34 on 5 February (120 operating hours); January (30 and 31, 35 operating hours) has 35,000
/// BCM and 12,500 t, February the rest; the excavator worked 100 of its 120 operating hours over 10 tasks; B1 U and B2 U
/// were finished in January, the other eight leaves in February. A task's words come back one at a time.
#[test]
fn the_results_tab_reads_back_what_the_run_wrote() {
    let mut s = session();
    let reserves = import(&mut s, "Reserves", &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0));
    s.run("table.levels", json!({ "table": reserves, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    s.run("schedule.new", json!({ "name": "Base", "table": reserves, "start": "2027-01-30" })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    assert!(zd_commands::builtin::schedule_results(s.project(), id).unwrap().is_none(), "not run yet");
    let view = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    let part = |p: &str| view.tables.iter().find(|t| t.part == p).unwrap().id;
    let write = |s: &mut Session, table: ObjectId, columns: &[&str], rows: Vec<Vec<&str>>| {
        s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
    };
    write(&mut s, part("processes"), &["process", "order", "digs", "field", "by", "on"], vec![vec!["Waste dig", "1", "yes", "Scheduled\\Waste\\volume", "", ""], vec!["Coal dig", "2", "yes", "Scheduled\\Coal\\tonnes", "", ""]]);
    write(&mut s, part("equipment"), &["unit", "class", "calendar", "arrives", "leaves", "count"], vec![vec!["EX1", "", "Site", "", "", ""], vec!["LD1", "", "Site", "", "", ""]]);
    write(&mut s, part("rates"), &["unit", "process", "where", "rate"], vec![vec!["EX1", "Waste dig", "", "1000"], vec!["LD1", "Coal dig", "", "500"]]);
    write(&mut s, part("calendars"), &["calendar", "from", "hours", "availability", "utilisation", "count", "note"], vec![vec!["Site", "2027-01-30", "17.5", "", "", "", ""]]);
    s.run("schedule.run", json!({ "schedule": id })).unwrap();

    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    assert_eq!((r.start.as_str(), r.end.as_str()), ("2027-01-30", "2027-02-05 20:34"));
    assert_eq!(r.levels, ["Strip", "Block", "Seam"]);
    assert_eq!(r.units, ["EX1", "LD1"]);
    assert_eq!(r.tasks.start.len(), 20);
    assert_eq!(r.leaves.len(), 10);
    assert_eq!(r.leaves[r.tasks.leaf[0] as usize], ["S1", "B1", "U"]);
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6;
    // 120 operating hours at 17.5 a day: 6 days (144 clock hours) and 15 operating hours, 20.57 clock hours.
    assert!(near(r.end_hour, 144.0 + 15.0 * 24.0 / 17.5), "{}", r.end_hour);
    let names: Vec<&str> = r.processes.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Waste dig", "Coal dig"]);
    assert!(near(r.processes[0].done, 100_000.0) && r.processes[0].in_table == Some(100_000.0), "{:?}", r.processes[0]);
    assert!(near(r.processes[1].done, 50_000.0) && r.processes[1].in_table == Some(50_000.0));
    assert_eq!(r.processes[0].field, "Scheduled\\Waste\\volume");
    let ex1 = &r.unit_hours[0];
    assert!(near(ex1.worked, 100.0) && near(ex1.operating, 120.0) && ex1.tasks == 10, "{ex1:?}");

    let months = &r.periods[1];
    assert_eq!(months.what, "by month");
    assert_eq!(months.labels, ["2027-01", "2027-02"]);
    assert_eq!(months.edges, [0.0, 48.0], "February starts two days in");
    assert!(near(months.done[0][0], 35_000.0) && near(months.done[0][1], 65_000.0), "{:?}", months.done);
    assert!(near(months.done[1][0], 12_500.0) && near(months.done[1][1], 37_500.0));
    assert!(near(months.worked[0][0], 35.0) && near(months.operating[0][1], 85.0), "{:?} {:?}", months.worked, months.operating);
    assert_eq!(months.dug, [2, 8]);
    assert_eq!(r.periods.iter().map(|p| p.what.as_str()).collect::<Vec<_>>(), ["by day", "by month", "by quarter", "by year"]);
    assert_eq!(r.periods[3].dug, [10]);
    // The quarter and the year hold what the months do, cut from the same output (0130, S3).
    for p in &r.periods {
        assert!(near(p.done[0].iter().sum(), 100_000.0) && near(p.done[1].iter().sum(), 50_000.0), "{}: {:?}", p.what, p.done);
    }
    assert_eq!(r.output, r.results[0].id);
    assert!(r.by_operating_hours && r.reporting_said.is_none());
    // Every period it could be reported by, those it is ticked, and how many the run makes: 30 January into 5 February is a
    // 6-hour piece and two shifts a day, seven days, the week to 31 January and the next, two months, a quarter and a year.
    let listed: Vec<(&str, bool)> = r.reporting.iter().map(|g| (g.period, g.ticked)).collect();
    assert_eq!(listed, [("shift", false), ("day", true), ("week", false), ("month", true), ("quarter", false), ("year", true)]);
    assert_eq!((r.reporting[1].count, r.reporting[1].to.as_str(), r.reporting[2].count, r.reporting[3].count, r.reporting[4].count), (7, "6 months", 2, 2, 1));
    assert_eq!(r.periods.iter().map(|p| p.ticked).collect::<Vec<_>>(), [true, true, false, true]);
    // Shifts for two days, then left: 12-hour shifts changing at 6 am and 6 pm. The first, midnight to 6 am, is 6 clock hours
    // of 17.5 operating hours a day: 4.375 h of B1 U's waste at 1,000 m3 an hour; the 6 am-6 pm shift 8.75 h, B1 U's last
    // 5.625 h and B2 U's first 3.125 h. What's done after the last, whole to 6 am on 1 February, is in none of them: 54 h at
    // 17.5 of 24 is 39.375 h and 39,375 m3 of 100,000.
    write(&mut s, part("periods"), &["period", "length", "to"], vec![vec!["year", "", ""], vec!["shift", "12", "2 days"]]);
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    assert_eq!(r.periods.iter().map(|p| (p.what.as_str(), p.ticked)).collect::<Vec<_>>(), [("by shift", true), ("by month", false), ("by quarter", false), ("by year", true)]);
    let shifts = &r.periods[0];
    assert_eq!(shifts.labels, ["2027-01-30 00:00", "2027-01-30 06:00", "2027-01-30 18:00", "2027-01-31 06:00", "2027-01-31 18:00"]);
    assert_eq!((shifts.until, shifts.to[4].as_str()), (54.0, "2027-02-01 06:00"));
    assert!(near(shifts.done[0][0], 4_375.0) && near(shifts.done[0][1], 8_750.0), "{:?}", shifts.done[0]);
    assert!(near(shifts.done[0].iter().sum(), 39_375.0), "{:?}", shifts.done[0]);
    assert!(near(shifts.operating[0][0], 4.375) && near(shifts.operating[0][1], 8.75) && near(shifts.operating[0].iter().sum(), 39.375));
    for list in [&shifts.done, &shifts.worked, &shifts.operating, &shifts.deadhead] {
        assert!(list.iter().all(|r| r.len() == 5));
    }
    assert!(shifts.dug.len() == 5 && shifts.dug.iter().sum::<usize>() < 10);
    assert!(near(r.unit_hours[0].operating, 120.0), "the whole run's, whatever it's reported by");
    // A month given a length is said, and the usual used meanwhile.
    write(&mut s, part("periods"), &["period", "length", "to"], vec![vec!["month", "2", ""]]);
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    assert!(r.reporting_said.as_deref().is_some_and(|w| w.contains("a month has no length")), "{:?}", r.reporting_said);
    assert_eq!((r.periods[0].what.as_str(), r.periods[0].labels[0].as_str()), ("by day", "2027-01-30"), "the usual meanwhile");

    let first = zd_commands::builtin::schedule_task(s.project(), id, 0).unwrap();
    assert_eq!((first.unit.as_str(), first.process.as_str(), first.why.as_str()), ("EX1", "Waste dig", "at the start"));
    assert_eq!(first.words, ["S1", "B1", "U"]);
    assert_eq!((first.done, first.done_unit.as_str(), first.rate), (Some(10_000.0), "m3", Some(1000.0)));
    assert!(zd_commands::builtin::schedule_task(s.project(), id, 20).is_err());
}

/// A scenario's reporting fields (0130, S4), worked by hand: the strip of five blocks with seam U holding 6,000 t of
/// coal at 10 % ash yielding 4,800 t of product, and L 4,000 t at 20 % yielding 2,400 t. Carried by Coal dig, the coal
/// adds to 50,000 t, its ash weighted by tonnes is 14 % (the leaves averaged would say 15 %), and the yield worked out
/// again from the product and coal carried is 0.72 (the leaves' yields averaged would say 0.70). January's ash is its
/// coal tasks' ash weighted by the tonnes each dug before 1 February, a task across the edge shared by its hours (the
/// calendar is the same every day, so operating hours go with clock hours). A field no part of a leaf carries, a
/// process the run hasn't and a table changed since the run are each said.
#[test]
fn reporting_fields_are_carried_by_their_process_and_totalled_by_their_rule() {
    let mut s = session();
    let mut csv = String::from("Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t),Scheduled\\Coal\\ash (%),Scheduled\\Coal\\product (t),Scheduled\\Coal\\yield,Scheduled\\Coal\\thickness (m)\n");
    for b in 1..=5 {
        csv.push_str(&format!("S1,B{b},U,10000,6000,10,4800,0.8,3\nS1,B{b},L,10000,4000,20,2400,0.6,2\n"));
    }
    let reserves = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": reserves, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let rules = json!([
        { "name": "Scheduled\\Coal\\tonnes", "rule": { "by": "sum" } },
        { "name": "Scheduled\\Coal\\product", "rule": { "by": "sum" } },
        { "name": "Scheduled\\Coal\\ash", "rule": { "by": "weighted_by", "field": "tonnes" } },
        { "name": "Scheduled\\Coal\\yield", "rule": { "by": "ratio", "of": "Scheduled\\Coal\\product", "per": "Scheduled\\Coal\\tonnes" } },
        { "name": "Scheduled\\Coal\\thickness", "rule": { "by": "block", "total": "stacked" } },
    ]);
    s.run("table.fields", json!({ "table": reserves, "fields": rules })).unwrap();
    s.run("schedule.new", json!({ "name": "Base", "table": reserves, "start": "2027-01-30" })).unwrap();
    let id = named(&s, "Base");
    let view = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    let part = |p: &str| view.tables.iter().find(|t| t.part == p).unwrap().id;
    let write = |s: &mut Session, table: ObjectId, columns: &[&str], rows: Vec<Vec<&str>>| {
        s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
    };
    write(&mut s, part("processes"), &["process", "order", "digs", "field", "by", "on"], vec![vec!["Waste dig", "1", "yes", "Scheduled\\Waste\\volume", "", ""], vec!["Coal dig", "2", "yes", "Scheduled\\Coal\\tonnes", "", ""]]);
    write(&mut s, part("equipment"), &["unit", "class", "calendar", "arrives", "leaves", "count"], vec![vec!["EX1", "", "Site", "", "", ""], vec!["LD1", "", "Site", "", "", ""]]);
    write(&mut s, part("rates"), &["unit", "process", "where", "rate"], vec![vec!["EX1", "Waste dig", "", "1000"], vec!["LD1", "Coal dig", "", "500"]]);
    write(&mut s, part("calendars"), &["calendar", "from", "hours", "availability", "utilisation", "count", "note"], vec![vec!["Site", "2027-01-30", "17.5", "", "", "", ""]]);
    s.run("schedule.run", json!({ "schedule": id })).unwrap();

    // None picked: each process's quantity and nothing more, nothing said.
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    assert!(r.fields.is_empty() && r.fields_said.is_empty() && r.fields_part == Some(part("fields")), "{:?}", r.fields_said);
    assert!(r.periods.iter().all(|p| p.fields.is_empty()));

    fn fields<'a>(rows: Vec<[&'a str; 3]>) -> Vec<Vec<&'a str>> {
        rows.into_iter().map(|r| r.to_vec()).collect()
    }
    write(&mut s, part("fields"), &["field", "process", "as"], fields(vec![
        ["Scheduled\\Coal\\tonnes", "Coal dig", "Coal"],
        ["Scheduled\\Coal\\ash", "Coal dig", "Ash"],
        ["Scheduled\\Coal\\yield", "coal dig", "Yield"],
    ]));
    let t0 = std::time::Instant::now();
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    eprintln!("results view with three reporting fields over {} tasks: {:?}", r.tasks.start.len(), t0.elapsed());
    assert!(r.fields_said.is_empty(), "{:?}", r.fields_said);
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1.0);
    let names: Vec<(&str, &str, &str)> = r.fields.iter().map(|f| (f.name.as_str(), f.unit.as_str(), f.process.as_str())).collect();
    assert_eq!(names, [("Coal", "t", "Coal dig"), ("Ash", "%", "Coal dig"), ("Yield", "", "Coal dig")]);
    assert!(near(r.fields[0].total.unwrap(), 50_000.0), "{:?}", r.fields[0].total);
    assert!(near(r.fields[1].total.unwrap(), 14.0), "weighted by tonnes, not 15: {:?}", r.fields[1].total);
    assert!(near(r.fields[2].total.unwrap(), 0.72), "worked out again, not 0.70: {:?}", r.fields[2].total);

    // The lines: a coal task carries its leaf's tonnes and shows its leaf's ash and yield; a waste task none.
    let coal = r.processes.iter().position(|p| p.name == "Coal dig").unwrap() as u32;
    let first_coal = r.tasks.process.iter().position(|p| *p == coal).unwrap();
    let first_waste = r.tasks.process.iter().position(|p| *p != coal).unwrap();
    let seam = |t: usize| r.leaves[r.tasks.leaf[t] as usize][2].clone();
    let (t, ash, y) = if seam(first_coal) == "U" { (6_000.0, 10.0, 0.8) } else { (4_000.0, 20.0, 0.6) };
    assert_eq!((r.fields[0].each[first_coal], r.fields[1].each[first_coal], r.fields[2].each[first_coal]), (Some(t), Some(ash), Some(y)));
    assert_eq!((r.fields[0].each[first_waste], r.fields[1].each[first_waste]), (None, None));

    // Every set of periods: the coal field is what Coal dig did in each, and the ash weighted back over them is 14 %.
    for p in &r.periods {
        for (k, x) in p.fields[0].iter().enumerate() {
            assert!(near(x.unwrap_or(0.0), p.done[coal as usize][k]), "{} {k}: {x:?} against {}", p.what, p.done[coal as usize][k]);
        }
        let (tonnes, ash): (f64, f64) = p.fields[0].iter().zip(&p.fields[1]).fold((0.0, 0.0), |(a, b), (t, x)| (a + t.unwrap_or(0.0), b + t.unwrap_or(0.0) * x.unwrap_or(0.0)));
        assert!(near(tonnes, 50_000.0) && near(ash / tonnes, 14.0), "{}: {tonnes} t at {}", p.what, ash / tonnes);
    }
    // January by hand: each coal task's share before hour 48, its tonnes and ash.
    let months = r.periods.iter().find(|p| p.what == "by month").unwrap();
    assert_eq!(months.edges, [0.0, 48.0]);
    let (mut jan_t, mut jan_ash) = (0.0, 0.0);
    for t in (0..r.tasks.start.len()).filter(|t| r.tasks.process[*t] == coal) {
        let (a, b) = (r.tasks.start[t], r.tasks.finish[t]);
        let share = ((48.0 - a) / (b - a)).clamp(0.0, 1.0);
        let ash = if seam(t) == "U" { 10.0 } else { 20.0 };
        jan_t += share * r.tasks.done[t];
        jan_ash += share * r.tasks.done[t] * ash;
    }
    assert!(near(months.fields[0][0].unwrap(), jan_t) && near(jan_t, months.done[coal as usize][0]), "{:?} {jan_t}", months.fields[0]);
    assert!(near(months.fields[1][0].unwrap(), jan_ash / jan_t), "{:?} against {}", months.fields[1], jan_ash / jan_t);

    // What can't be reported is said, the rest still shown.
    write(&mut s, part("fields"), &["field", "process", "as"], fields(vec![
        ["Scheduled\\Coal\\ash", "Coal dig", "Ash"],
        ["Scheduled\\Coal\\thickness", "Coal dig", ""],
        ["Scheduled\\Coal\\ash", "Wash", "Ash washed"],
        ["Scheduled\\Coal\\cv", "Coal dig", ""],
    ]));
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    assert_eq!(r.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Ash"]);
    assert_eq!(r.fields_said.len(), 3, "{:?}", r.fields_said);
    assert!(r.fields_said[0].contains("a block's own measure"), "{}", r.fields_said[0]);
    assert!(r.fields_said[1].starts_with("Ash washed: this run has no process Wash"), "{}", r.fields_said[1]);
    assert_eq!(r.fields_said[2], "Scheduled\\Coal\\cv: Reserves has no field of numbers Scheduled\\Coal\\cv");
    write(&mut s, part("fields"), &["field", "process", "as"], fields(vec![["Scheduled\\Coal\\ash", "", ""]]));
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    assert!(r.fields_said[0].contains("names no process"), "{:?}", r.fields_said);

    // The table changed after the run: its fields are read as it is now, and that's said.
    write(&mut s, part("fields"), &["field", "process", "as"], fields(vec![["Scheduled\\Coal\\ash", "Coal dig", ""]]));
    s.run("table.fields", json!({ "table": reserves, "fields": [{ "name": "Scheduled\\Coal\\ash", "unit": "% ad" }] })).unwrap();
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    assert_eq!(r.fields.len(), 1);
    assert!(r.fields_said.iter().any(|w| w.starts_with("Reserves has changed since this run")), "{:?}", r.fields_said);
}

/// A dependencies table (D1) read in and run: the hand-worked strip cut to four blocks of seam U, the coal a day after
/// its block's waste (the process order's lag), B3 held to 10 February. The first coal starts 24 clock hours after B1's
/// waste is done; B3's waste starts on 10 February at midnight, 264 clock hours in; the run says each rule's links.
/// A link by hand from B4's waste back to B1's makes a loop with along the strip, and the run is refused naming both.
#[test]
fn a_dependencies_table_lags_holds_and_refuses_a_loop() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 4, &["U"], 10_000.0, 5_000.0), &["U"]);
    let deps = import(&mut s, "Dependencies", "rule,lag,where,until\nprocess order,1 day,,\ndown the stack,,,\nalong the strip,,,\nhold,,block: B3,2027-02-10\n");
    let r = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "dependencies": deps, "name": "Base" }))
        .unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("10 links: 4 process order, 0 down the stack, 6 along the strip, 2 tasks held (hold)"), "{said}");
    let log = by_name(&s, "Base output");
    let row = |process: &str, block: &str| (0..log.rows()).find(|&r| words(&log, "Process")[r] == process && words(&log, "Block")[r] == block).unwrap();
    let (b1_waste, b1_coal) = (row("Waste dig", "B1"), row("Coal dig", "B1"));
    let gap = numbers(&log, "Start hour")[b1_coal] - numbers(&log, "Finish hour")[b1_waste];
    assert!((gap - 24.0).abs() <= 1e-6, "{gap}");
    assert_eq!(words(&log, "Why")[b1_coal], "1 day after Waste dig on S1 › B1 › U (process order)");
    let b3 = row("Waste dig", "B3");
    assert!((numbers(&log, "Start hour")[b3] - 264.0).abs() <= 1e-6, "{}", numbers(&log, "Start hour")[b3]);
    assert_eq!(words(&log, "Why")[b3], "held to 2027-02-10 00:00 (hold)");
    assert!(said.contains("equal to the table's total"), "{said}");

    let looped = import(&mut s, "Looped", "rule,processes,from,to\nalong the strip,,,\nlink,Waste dig,block: B4,block: B1\n");
    let e = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "dependencies": looped, "name": "Loop" }))
        .unwrap_err()
        .to_string();
    assert!(e.contains("Dependencies link the tasks, with no loop: dependencies make a loop"), "{e}");
    assert!(e.contains("Switch off or change one of along the strip, link."), "{e}");
}

/// The pit-sized case with D1's rules: drilling by blast unit (each block's seam its own), across strips at L, and the
/// three rules: 9,000 tasks. Printed: tasks, links, milliseconds.
#[test]
fn a_pit_with_blast_units_and_across_strips_schedules_in_well_under_a_second() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(20, 50, &["U", "M", "L"], 40_000.0, 12_000.0), &["U", "M", "L"]);
    let processes = import(&mut s, "Drill and dig", "process,field,order,digs,by\nDrill,Scheduled\\Waste\\volume,0.5,no,blast unit\nWaste dig,Scheduled\\Waste\\volume,1,yes,\nCoal dig,Scheduled\\Coal\\tonnes,2,yes,\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nDR1,Drill,6000\nEX1,Waste dig,1800\nEX2,Waste dig,1800\nLD1,Coal dig,900\n");
    let deps = import(&mut s, "Dependencies", "rule,at\nprocess order,\ndown the stack,\nalong the strip,\nacross strips,L\nblast unit,\n");
    let started = std::time::Instant::now();
    let r = s
        .run("schedule.run", json!({ "table": ids.table, "processes": processes, "rates": rates, "calendars": ids.calendars, "dependencies": deps, "name": "Pit" }))
        .unwrap();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    println!("{said}\nwhole command, tables written: {ms:.0} ms");
    assert!(said.contains("Pit: 9,000 tasks on 4 units"), "{said}");
    assert!(said.contains("across strips"), "{said}");
}

/// A box solid of a leaf, x and y in plan, RL 0 to 10, with the leaf's words as its attributes.
fn leaf_solid(s: &mut Session, strip: &str, block: &str, x: (f64, f64), y: (f64, f64)) {
    let vertices: Vec<[f64; 3]> = (0..8).map(|i| [if i & 1 == 1 { x.1 } else { x.0 }, if i >> 1 & 1 == 1 { y.1 } else { y.0 }, if i >> 2 & 1 == 1 { 10.0 } else { 0.0 }]).collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": format!("{strip} {block}"), "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
    let cells: Vec<_> = [("Strip", strip), ("Block", block), ("Seam", "U")].iter().map(|(k, v)| json!({ "object": id, "attribute": k, "value": v })).collect();
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
}

/// Groups (0122) end to end: four strips of three blocks of seam U, each a box solid, strip i at y 50(i-1) to 50i. A
/// closed string round strips 1 and 2 makes them Area North by their blocks' centres, the rest South by a range. Across
/// strips kept within Area links strip 2 to strip 1 and strip 4 to strip 3, never 3 to 2: by hand, 12 process order
/// (coal after waste on each leaf), 16 along the strip (2 a strip a process), 6 across strips (two pairs of strips,
/// three blocks each, the U coal holding the next strip's U waste): 34 links. Groups made for a schedule by
/// `schedule.make_part` start empty; a polygon not in the project is refused naming its row.
#[test]
fn groups_split_a_pit_north_and_south_by_a_polygon_and_the_rules_keep_within_them() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(4, 3, &["U"], 10_000.0, 5_000.0), &["U"]);
    for i in 1..=4 {
        for j in 1..=3 {
            let (x, y) = (100.0 * (j - 1) as f64, 50.0 * (i - 1) as f64);
            leaf_solid(&mut s, &format!("S{i}"), &format!("B{j}"), (x, x + 100.0), (y, y + 50.0));
        }
    }
    s.run("string.create", json!({ "name": "Pit A north", "layer": "areas", "closed": true, "points": [[-10.0, -10.0, 0.0], [310.0, -10.0, 0.0], [310.0, 100.0, 0.0], [-10.0, 100.0, 0.0]] })).unwrap();
    let groups = import(&mut s, "Groups", "grouping,group,how,value\nArea,North,inside,Pit A north\nArea,South,range,\n");
    let deps = import(&mut s, "Dependencies", "rule,within\nprocess order,\nalong the strip,\nacross strips,Area\n");
    let run = |s: &mut Session, groups: ObjectId, name: &str| {
        s.run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "dependencies": deps, "groups": groups, "name": name }))
    };
    let r = run(&mut s, groups, "Split").unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("34 links: 12 process order, 16 along the strip, 6 across strips"), "{said}");
    let log = by_name(&s, "Split output");
    let row = |process: &str, strip: &str, block: &str| (0..log.rows()).find(|&r| words(&log, "Process")[r] == process && words(&log, "Strip")[r] == strip && words(&log, "Block")[r] == block).unwrap();
    assert!(words(&log, "Why")[row("Waste dig", "S2", "B1")].contains("S1 › B1"), "{}", words(&log, "Why")[row("Waste dig", "S2", "B1")]);

    let nowhere = import(&mut s, "Groups nowhere", "grouping,group,how,value\nArea,North,inside,Nowhere\n");
    let e = run(&mut s, nowhere, "Nowhere").unwrap_err().to_string();
    assert!(e.contains("Groups made: groups row 1: no string or layer named \"Nowhere\" to be inside"), "{e}");

    let made = created(&s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "dependencies": deps })).unwrap());
    let schedule = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    assert_eq!(by_name(&s, "Base groups").rows(), 0, "made with the schedule, empty: {made:?}");
    let view = zd_commands::builtin::schedule_setup(s.project(), schedule).unwrap();
    let line = view.check.iter().find(|l| l.title == "Groups made").unwrap();
    assert_eq!((line.ok, line.said.as_str()), (true, "no rows, so each block is its own group."));
    s.run("schedule.set", json!({ "schedule": schedule, "parts": { "groups": groups } })).unwrap();
    let view = zd_commands::builtin::schedule_setup(s.project(), schedule).unwrap();
    let line = view.check.iter().find(|l| l.title == "Groups made").unwrap();
    assert_eq!(line.said, "Area: 2 groups on 12 leaves.");
}

/// Ranged parameters end to end (0122, D2b): the same pit, North inside the string and South the rest, with across
/// strips' lag read from Area settings for the waiting task, filtered on the grouping Area: S2 waits 2 days on S1
/// (North's row), S4 4 days on S3 (South's), and each why names the row read. A cell naming a table the project hasn't is
/// refused before a run, named.
#[test]
fn a_lag_from_a_parameter_table_is_read_for_each_area_and_named_in_the_why() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(4, 3, &["U"], 10_000.0, 5_000.0), &["U"]);
    for i in 1..=4 {
        for j in 1..=3 {
            let (x, y) = (100.0 * (j - 1) as f64, 50.0 * (i - 1) as f64);
            leaf_solid(&mut s, &format!("S{i}"), &format!("B{j}"), (x, x + 100.0), (y, y + 50.0));
        }
    }
    s.run("string.create", json!({ "name": "Pit A north", "layer": "areas", "closed": true, "points": [[-10.0, -10.0, 0.0], [310.0, -10.0, 0.0], [310.0, 100.0, 0.0], [-10.0, 100.0, 0.0]] })).unwrap();
    s.run("parameters.save", json!({ "name": "Area settings", "csv": "when Area,lag_days (days)\nNorth,2\nSouth,4\n" })).unwrap();
    let groups = import(&mut s, "Groups", "grouping,group,how,value\nArea,North,inside,Pit A north\nArea,South,range,\n");
    let deps = import(&mut s, "Dependencies", "rule,within,lag\nprocess order,,\nalong the strip,,\nacross strips,Area,Area settings › lag_days\n");
    let run = |s: &mut Session, deps: ObjectId, name: &str| {
        s.run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "dependencies": deps, "groups": groups, "name": name }))
    };
    run(&mut s, deps, "Lags").unwrap();
    let log = by_name(&s, "Lags output");
    let why = |process: &str, strip: &str| {
        let r = (0..log.rows()).find(|&r| words(&log, "Process")[r] == process && words(&log, "Strip")[r] == strip && words(&log, "Block")[r] == "B1").unwrap();
        words(&log, "Why")[r].clone()
    };
    let north = why("Waste dig", "S2");
    assert!(north.contains("2 days after Coal dig on S1 › B1 › U (across strips; Area settings row 1, Area: North)"), "{north}");
    let south = why("Waste dig", "S4");
    assert!(south.contains("4 days after Coal dig on S3 › B1 › U (across strips; Area settings row 2, Area: South)"), "{south}");

    let wrong = import(&mut s, "Dependencies wrong", "rule,within,lag\nacross strips,Area,Haulage › lag_days\n");
    let e = run(&mut s, wrong, "Wrong").unwrap_err().to_string();
    assert!(e.contains("dependencies row 1: lag: no parameter table named Haulage (the project has Area settings)"), "{e}");
}

/// The Groups card (0122, D2c) on the same pit: its plan has the twelve blocks, each 100 by 50 m where its solid is, and
/// the polygon a row names; Area's groups are North (rows 1, six leaves) and South (row 2, six). Put in group on S3 and
/// S4's B2 and B3 writes `strip: S3, S4; block: B2, B3` ahead of Area's rows, so those four go East and South keeps two;
/// a pick of whole runs is said short (`strip: S2-S4; block: B1-B3`); a pick that isn't a rectangle is a row a strip. A
/// schedule with no Groups table is given one. The run's tables carry Area as a column. The setup view lists the
/// project's parameter tables for the grids' lists.
#[test]
fn blocks_picked_on_the_plan_are_put_in_a_group_in_the_fewest_words() {
    use zd_commands::builtin::schedule_groups;
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(4, 3, &["U"], 10_000.0, 5_000.0), &["U"]);
    for i in 1..=4 {
        for j in 1..=3 {
            let (x, y) = (100.0 * (j - 1) as f64, 50.0 * (i - 1) as f64);
            leaf_solid(&mut s, &format!("S{i}"), &format!("B{j}"), (x, x + 100.0), (y, y + 50.0));
        }
    }
    s.run("string.create", json!({ "name": "Pit A north", "layer": "areas", "closed": true, "points": [[-10.0, -10.0, 0.0], [310.0, -10.0, 0.0], [310.0, 100.0, 0.0], [-10.0, 100.0, 0.0]] })).unwrap();
    s.run("parameters.save", json!({ "name": "Area settings", "csv": "when Area,lag_days (days),n (blocks)\nNorth,2,5\nSouth,4,3\n" })).unwrap();
    let groups = import(&mut s, "Groups", "grouping,group,how,value\nArea,North,inside,Pit A north\nArea,South,range,\n");
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "groups": groups })).unwrap();
    let schedule = s.project().objects().find(|o| o.name == "Base").unwrap().id;

    let view = schedule_groups(s.project(), schedule).unwrap();
    assert_eq!(view.refused, None);
    assert_eq!((view.strip, view.block, view.blocks.len()), (0, 1, 12));
    let at = view.blocks.iter().position(|b| b == &["S3", "B2"]).unwrap();
    assert_eq!(view.extents[at], Some([100.0, 100.0, 200.0, 150.0]), "S3 B2's solid, exactly");
    assert_eq!(view.strings.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Pit A north"]);
    let area = &view.groupings[0];
    assert_eq!((area.name.as_str(), area.groups.clone(), area.counts), ("Area", vec!["North".to_string(), "South".to_string()], [2, 12, 0]));
    assert_eq!(view.row_leaves, [6, 6]);
    let group_of = |v: &zd_commands::builtin::ScheduleGroupsView, strip: &str, block: &str| {
        let b = v.blocks.iter().position(|x| x == &[strip, block]).unwrap() as u32;
        let leaf = v.leaf_block.iter().position(|&x| x == b).unwrap();
        let g = &v.groupings[0];
        (g.groups[g.leaf_group[leaf] as usize].clone(), g.leaf_row[leaf])
    };
    assert_eq!(group_of(&view, "S1", "B1"), ("North".to_string(), 1));
    assert_eq!(group_of(&view, "S4", "B3"), ("South".to_string(), 2));

    let put = |s: &mut Session, group: &str, blocks: &[[&str; 2]]| s.run("schedule.put_in_group", json!({ "schedule": schedule, "grouping": "Area", "group": group, "blocks": blocks }));
    let r = put(&mut s, "East", &[["S3", "B2"], ["S3", "B3"], ["S4", "B2"], ["S4", "B3"]]).unwrap();
    assert_eq!(r.messages[0], "Groups: Area East is strip: S3, S4; block: B2, B3, 4 blocks (row 1, ahead of the grouping's other rows, so it wins there)");
    let g = by_name(&s, "Groups");
    assert_eq!(words(&g, "group"), ["East", "North", "South"]);
    assert_eq!(words(&g, "value")[0], "strip: S3, S4; block: B2, B3");
    let view = schedule_groups(s.project(), schedule).unwrap();
    assert_eq!(view.row_leaves, [4, 6, 2]);
    assert_eq!(group_of(&view, "S3", "B2"), ("East".to_string(), 1));
    assert_eq!(group_of(&view, "S3", "B1"), ("South".to_string(), 3));

    let r = put(&mut s, "Middle", &[["S2", "B1"], ["S2", "B2"], ["S2", "B3"], ["S3", "B1"], ["S3", "B2"], ["S3", "B3"], ["S4", "B1"], ["S4", "B2"], ["S4", "B3"]]).unwrap();
    assert!(r.messages[0].contains("Area Middle is strip: S2-S4; block: B1-B3, 9 blocks (row 1"), "{}", r.messages[0]);
    s.undo().unwrap();
    let r = put(&mut s, "Steps", &[["S1", "B1"], ["S2", "B2"]]).unwrap();
    assert!(r.messages[0].contains("Area Steps is strip: S1; block: B1 and strip: S2; block: B2, 2 blocks"), "{}", r.messages[0]);
    assert_eq!(words(&by_name(&s, "Groups"), "group")[..2], ["Steps", "Steps"]);
    // Only the horizons picked, where they're not all of a block's.
    let r = s.run("schedule.put_in_group", json!({ "schedule": schedule, "grouping": "Area", "group": "Lower", "leaves": [["S1", "B1", "U"], ["S1", "B2", "U"]] })).unwrap();
    assert!(r.messages[0].contains("Area Lower is strip: S1; block: B1, B2, 2 pieces"), "a block of one seam is picked whole: {}", r.messages[0]);
    s.undo().unwrap();
    let e = s.run("schedule.put_in_group", json!({ "schedule": schedule, "grouping": "Area", "group": "Lower", "leaves": [["S1", "B1", "U"]], "blocks": [["S1", "B1"]] })).unwrap_err().to_string();
    assert!(e.contains("the blocks or the horizons, not both"), "{e}");
    let e = put(&mut s, "Nowhere", &[["S9", "B1"]]).unwrap_err().to_string();
    assert!(e.contains("Reserves: it has no block S9 › B1"), "{e}");
    let e = s.run("schedule.put_in_group", json!({ "schedule": schedule, "grouping": "Strip", "group": "X", "blocks": [["S1", "B1"]] })).unwrap_err().to_string();
    assert!(e.contains("Strip is a level of Reserves"), "{e}");

    // A schedule with no Groups table is given one, picked, in the same undo.
    s.run("schedule.new", json!({ "name": "Bare", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "groups": groups })).unwrap();
    let bare = s.project().objects().find(|o| o.name == "Bare").unwrap().id;
    s.run("schedule.set", json!({ "schedule": bare, "parts": { "groups": null } })).unwrap();
    let r = s.run("schedule.put_in_group", json!({ "schedule": bare, "grouping": "Area", "group": "North", "blocks": [["S1", "B1"]] })).unwrap();
    assert!(r.messages[0].starts_with("Bare: made Bare groups; Area North is strip: S1; block: B1"), "{}", r.messages[0]);
    assert_eq!(words(&by_name(&s, "Bare groups"), "how"), ["range"]);

    // The run's tables carry the grouping as a column; the setup view lists the parameter tables.
    s.run("schedule.set", json!({ "schedule": schedule, "parts": { "equipment": null, "downtime": null, "dependencies": null } })).unwrap();
    s.run("schedule.run", json!({ "schedule": schedule })).unwrap();
    let log = by_name(&s, "Base output");
    let r = (0..log.rows()).find(|&r| words(&log, "Strip")[r] == "S1" && words(&log, "Block")[r] == "B1").unwrap();
    assert_eq!(words(&log, "Area")[r], "Steps");
    assert!(words(&log, "Area").contains(&"East".to_string()));
    // The Results view's leaves are the table's levels; the groupings the output carries after them are not (0130, S3).
    let r = zd_commands::builtin::schedule_results(s.project(), schedule).unwrap().unwrap();
    assert_eq!(r.levels, ["Strip", "Block", "Seam"]);
    let setup = zd_commands::builtin::schedule_setup(s.project(), schedule).unwrap();
    let p = setup.params.iter().find(|p| p.name == "Area settings").unwrap();
    assert_eq!(p.filters, ["Area"]);
    assert_eq!(p.columns.iter().map(|c| (c.name.as_str(), c.unit.as_str())).collect::<Vec<_>>(), [("lag_days", "days"), ("n", "blocks")]);
}

/// The Groups card's plan at the large mine's size (0122, D2c): 160 strips of 700 blocks, two seams, 224,000 leaves,
/// Area by range and Mining group every 5. Run with `cargo test --release -p zd-commands --test schedule -- --ignored
/// timing_the_groups_plan --nocapture`; it prints the milliseconds and the view's size as JSON.
#[test]
#[ignore]
fn timing_the_groups_plan_at_the_large_mine_s_size() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(160, 700, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    let groups = import(&mut s, "Groups", "grouping,group,how,value\nArea,North,range,strip: S1-S80\nArea,South,range,\nMining group,,every,5\n");
    s.run("schedule.new", json!({ "name": "Big", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "groups": groups })).unwrap();
    let schedule = s.project().objects().find(|o| o.name == "Big").unwrap().id;
    let started = std::time::Instant::now();
    let view = zd_commands::builtin::schedule_groups(s.project(), schedule).unwrap();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    let bytes = serde_json::to_string(&view).unwrap().len();
    assert_eq!((view.blocks.len(), view.leaf_block.len()), (112_000, 224_000));
    assert_eq!(view.groupings[1].counts[0], 160 * 140, "every 5 on 700 blocks is 140 groups a strip");
    println!("groups plan: 224,000 leaves, 112,000 blocks, two groupings: {ms:.0} ms, {:.1} MB as JSON", bytes as f64 / 1e6);
}

/// Paths at the large mine's size (0130 S5): 100 strips of 350 blocks, two seams, 140,000 tasks. Four excavators, each
/// a path of four lines, a quarter of the strips each, starting a quarter apart, EX2 and EX4 walking their strips high
/// first; the coal open to two loaders. Times the check, the run and the paths view. Run with `cargo test --release -p
/// zd-commands --test schedule -- --ignored timing_paths --nocapture`.
#[test]
#[ignore]
fn timing_paths_at_the_large_mine_s_size() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(100, 350, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    let equipment = import(&mut s, "Equipment", "unit,class\nEX1,PC\nEX2,PC\nEX3,PC\nEX4,PC\nLD1,Loader\nLD2,Loader\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nPC,Waste dig,1500\nLoader,Coal dig,900\n");
    let quarters = ["S1-S25", "S26-S50", "S51-S75", "S76-S100"];
    let backwards = ["S25-S1", "S50-S26", "S75-S51", "S100-S76"];
    let mut csv = String::from("unit,line,process,place\n");
    for u in 0..4 {
        for line in 0..4 {
            let q = (u + line) % 4;
            let span = if u % 2 == 1 { backwards[q] } else { quarters[q] };
            csv.push_str(&format!("EX{},{},Waste dig,strip: {span}\n", u + 1, line + 1));
        }
    }
    let paths = import(&mut s, "Paths", &csv);
    s.run("schedule.new", json!({ "name": "Big", "table": ids.table, "processes": ids.processes, "rates": rates, "paths": paths, "equipment": equipment, "calendars": ids.calendars })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Big").unwrap().id;

    let started = std::time::Instant::now();
    let setup = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    let check_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(setup.ready, "{:?}", setup.check);
    let started = std::time::Instant::now();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let run_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    let view = zd_commands::builtin::schedule_paths(s.setups(), s.project(), id).unwrap();
    let view_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(view.lines.len(), 16);
    let waste = view.processes.iter().find(|p| p.process == "Waste dig").unwrap();
    assert_eq!((waste.gap, waste.shared), (0, 70_000), "every waste block on all four paths");
    let out = by_name(&s, "Big output");
    assert_eq!(out.rows(), 140_000);
    // The same check with no paths rows, for what the paths add.
    s.run("table.set_rows", json!({ "table": paths, "columns": ["unit", "line", "process", "place", "advance"], "rows": [] })).unwrap();
    let started = std::time::Instant::now();
    assert!(zd_commands::builtin::schedule_setup(s.project(), id).unwrap().ready);
    let open_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!("paths at 140,000 tasks, 16 lines: check {check_ms:.0} ms (no paths {open_ms:.0} ms), run {run_ms:.0} ms, paths view {view_ms:.0} ms");
    // By name (0130, S7): the scenario's tables named for a table script, its output found, and cut into months.
    let started = std::time::Instant::now();
    let names = zd_commands::builtin::scenario_table_names(s.project());
    let names_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(names.iter().any(|(n, _)| n == "Big › Output schedule"), "{names:?}");
    let started = std::time::Instant::now();
    assert_eq!(zd_commands::builtin::part_named(s.project(), "big", "output").unwrap().1.rows(), 140_000);
    let output_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    let months = zd_commands::builtin::named_periods(s.project(), "Big", "month").unwrap();
    let months_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(!months.labels.is_empty());
    println!("by name at 140,000 tasks: scenario tables named {names_ms:.2} ms, output found {output_ms:.2} ms, cut into months {months_ms:.0} ms");
}

/// The equipment window's edits at the large mine's size (0131): 100 strips of 350 blocks, two seams, 140,000 tasks. EX1
/// digs its quarter in a list written out of order, EX2 across the strips, EX3 and EX4 as written; a stroke takes 300
/// blocks off EX3's line by hand, and a ragged pick of 2,000 blocks is one line for LD1 with the rest of its range left
/// out. Times the stroke, the pick, the check, the run, EX1's path order and the pit by units (S6c). Run with `cargo test --release -p
/// zd-commands --test schedule -- --ignored timing_the_equipment --nocapture`.
#[test]
#[ignore]
fn timing_the_equipment_window_s_edits_at_the_large_mine_s_size() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(100, 350, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    let equipment = import(&mut s, "Equipment", "unit,class\nEX1,PC\nEX2,PC\nEX3,PC\nEX4,PC\nLD1,Loader\nLD2,Loader\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nPC,Waste dig,1500\nLoader,Coal dig,900\n");
    let csv = "unit,line,process,place,order\nEX1,1,Waste dig,\"strip: S13-S25, S1-S12\",\nEX2,1,Waste dig,strip: S26-S50,\"block, strip\"\nEX3,1,Waste dig,strip: S51-S75,\nEX4,1,Waste dig,strip: S76-S100,\nPC,2,Waste dig,,\n";
    let paths = import(&mut s, "Paths", csv);
    s.run("schedule.new", json!({ "name": "Big", "table": ids.table, "processes": ids.processes, "rates": rates, "paths": paths, "equipment": equipment, "calendars": ids.calendars })).unwrap();
    let id = named(&s, "Big");

    let off: Vec<Vec<String>> = (0..300).map(|k| vec![format!("S{}", 51 + k % 25), format!("B{}", 1 + k / 25 * 7)]).collect();
    let started = std::time::Instant::now();
    s.run("schedule.path_line_blocks", json!({ "schedule": id, "row": 3, "take_off": off })).unwrap();
    let stroke_ms = started.elapsed().as_secs_f64() * 1000.0;
    let picked: Vec<Vec<String>> = (0..2000).map(|k| vec![format!("S{}", 1 + k / 40), format!("B{}", 1 + k % 40 + (k / 40) % 3)]).collect();
    let started = std::time::Instant::now();
    let r = s.run("schedule.add_to_path", json!({ "schedule": id, "unit": "LD1", "process": "Coal dig", "blocks": picked })).unwrap();
    let pick_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(r.messages[0].contains("left out, 2,000 blocks"), "{}", r.messages[0]);
    s.run("schedule.add_to_path", json!({ "schedule": id, "unit": "Loader", "process": "Coal dig", "line": 2, "blocks": (1..=100).flat_map(|i| (1..=350).map(move |j| vec![format!("S{i}"), format!("B{j}")])).collect::<Vec<_>>() })).unwrap();

    let started = std::time::Instant::now();
    let setup = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    let check_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(setup.ready, "{:?}", setup.check);
    let started = std::time::Instant::now();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let run_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(by_name(&s, "Big output").rows(), 140_000);
    let started = std::time::Instant::now();
    let view = zd_commands::builtin::schedule_paths(s.setups(), s.project(), id).unwrap();
    let view_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(view.lines.iter().find(|l| l.row == 3).unwrap().left, 600, "300 blocks of two seams");
    let started = std::time::Instant::now();
    let order = zd_commands::builtin::schedule_path_order(s.setups(), s.project(), id, "EX1").unwrap();
    let order_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    let map = zd_commands::builtin::schedule_path_map(s.setups(), s.project(), id, None).unwrap();
    let map_ms = started.elapsed().as_secs_f64() * 1000.0;
    // Another edit to the paths, then the page read again: the tasks aren't made a second time (0133, PP1).
    let made = s.setups().made();
    s.run("schedule.path_line_blocks", json!({ "schedule": id, "row": 3, "take_off": [["S60", "B200"]] })).unwrap();
    let started = std::time::Instant::now();
    zd_commands::builtin::schedule_setup_logged(s.setups(), s.project(), s.log(), id).unwrap();
    let again_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(s.setups().made(), made);
    println!("equipment window at 140,000 tasks: stroke of 300 blocks {stroke_ms:.0} ms, pick of 2,000 blocks as one line {pick_ms:.0} ms, check {check_ms:.0} ms, run {run_ms:.0} ms, paths view {view_ms:.0} ms, EX1's order {order_ms:.0} ms ({}), the pit by units {map_ms:.0} ms ({}), the setup page after another edit {again_ms:.0} ms", order.said, map.said);
}

/// The Schedule side plays a run on its table's solids (0123, SS1): two strips of three blocks of seam U, each a box solid
/// on the blocks layer with its Strip, Block and Seam, and one more block, S9 B1, that the table hasn't. Run, each of the
/// six is found as the leaf of the same words, S9 B1 isn't listed, and the one layer is named once. Before a run, nothing.
#[test]
fn a_run_s_leaves_are_found_on_its_table_s_solids_for_the_view_to_play() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(2, 3, &["U"], 10_000.0, 5_000.0), &["U"]);
    for i in 1..=2 {
        for j in 1..=3 {
            let (x, y) = (100.0 * (j - 1) as f64, 50.0 * (i - 1) as f64);
            leaf_solid(&mut s, &format!("S{i}"), &format!("B{j}"), (x, x + 100.0), (y, y + 50.0));
        }
    }
    leaf_solid(&mut s, "S9", "B1", (0.0, 100.0), (500.0, 550.0));
    let equipment = import(&mut s, "Equipment", "unit,calendar
EX1,Site
LD1,Site
");
    let calendars = import(&mut s, "Site calendar", "calendar,from,hours
Site,2027-01-30,17.5
");
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    let before = zd_commands::builtin::schedule_solid_leaves(s.project(), id).unwrap();
    assert!(before.ids.is_empty() && before.layers.is_empty(), "no run, nothing to play");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();

    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().expect("run");
    let found = zd_commands::builtin::schedule_solid_leaves(s.project(), id).unwrap();
    assert_eq!(found.ids.len(), 6, "S9 B1 isn't in the table");
    for (solid, &leaf) in found.ids.iter().zip(&found.leaf) {
        let o = s.project().objects().find(|o| o.id.to_string() == *solid).unwrap();
        assert_eq!(r.leaves[leaf as usize].join(" "), format!("{} U", o.name), "{} is the leaf of its own words", o.name);
    }
    let blocks = s.project().objects().find(|o| o.name == "S1 B1").unwrap().layer.to_string();
    assert_eq!(found.layers, [blocks]);

    // Coloured by a number a leaf (Groups, and Compare's days sooner or later): the same solids, one whose words are in
    // another case of letters with them, and none for a leaf with no number.
    leaf_solid(&mut s, "s1", "b1", (0.0, 100.0), (600.0, 650.0));
    let found = zd_commands::builtin::schedule_solid_leaves(s.project(), id).unwrap();
    let coloured = |values: &[f64]| zd_commands::builtin::leaf_values_by_solid(s.project(), id, values).unwrap();
    let rows: Vec<f64> = (0..6).map(f64::from).collect();
    let mut played: Vec<String> = found.ids.clone();
    let mut painted: Vec<String> = coloured(&rows).iter().map(|(o, _)| o.to_string()).collect();
    played.sort();
    painted.sort();
    assert_eq!((painted.len(), painted), (7, played));
    let of = |name: &str| coloured(&rows).into_iter().find(|(o, _)| s.project().object(*o).unwrap().name == name).map(|(_, x)| x);
    assert_eq!((of("S1 B1"), of("s1 b1"), of("S2 B3")), (Some(0.0), Some(0.0), Some(5.0)));
    assert_eq!(coloured(&[f64::NAN, 1.0, 2.0, 3.0, 4.0, 5.0]).len(), 5, "S1 B1's two have none");
}

/// Copy (0123, decision 4; 0130, decision 9): the copy schedules the same table with a copy of each part the original
/// owns, named for it, and reads the same calendar, so a change to the copy's rates leaves the original's as they were;
/// it has no run until it's run, then finishes when the original did (same setup, same answer). One undo takes the copy
/// and its tables away; a name taken is refused.
#[test]
fn a_copied_schedule_has_its_own_setup_tables_and_runs_to_the_same_finish() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    let calendars = import(&mut s, "Site calendar", "calendar,from,hours\nSite,2027-01-30,17.5\n");
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let base = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    s.run("schedule.run", json!({ "schedule": base })).unwrap();
    let objects = s.project().objects().count();

    let r = s.run("schedule.copy", json!({ "schedule": base, "name": "Faster" })).unwrap();
    assert_eq!(created(&r).len(), 12, "its eleven own parts and the schedule; the calendar and downtime shared");
    let copy = s.project().objects().find(|o| o.name == "Faster").unwrap().id;
    let setup = |s: &Session, id| zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    let part = |v: &zd_commands::builtin::ScheduleSetupView, p: &str| v.parts.iter().find(|x| x.part == p).unwrap().clone();
    let (b, c) = (setup(&s, base), setup(&s, copy));
    assert_eq!(part(&b, "table").id, part(&c, "table").id, "the same table scheduled");
    assert_ne!(part(&b, "rates").id, part(&c, "rates").id, "its own rates table");
    assert_eq!(part(&c, "rates").name.as_deref(), Some("Faster rates"));
    assert_eq!(part(&b, "calendars").id, part(&c, "calendars").id, "the same calendar, shared");
    assert_eq!(part(&b, "downtime").id, part(&c, "downtime").id, "the same downtime, shared");
    assert!(zd_commands::builtin::schedule_results(s.project(), copy).unwrap().is_none(), "no run of its own yet");

    let rates = part(&c, "rates").id.unwrap();
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "rate"], "rows": [["EX1", "Waste dig", "2000"], ["LD1", "Coal dig", "500"]] })).unwrap();
    assert_eq!(numbers(&table(&s, ids.rates), "rate"), [1000.0, 500.0], "the original's rates as they were");
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "rate"], "rows": [["EX1", "Waste dig", "1000"], ["LD1", "Coal dig", "500"]] })).unwrap();
    s.run("schedule.run", json!({ "schedule": copy })).unwrap();
    let end = |s: &Session, id| zd_commands::builtin::schedule_results(s.project(), id).unwrap().unwrap().end;
    assert_eq!(end(&s, copy), end(&s, base));

    let e = s.run("schedule.copy", json!({ "schedule": base, "name": "faster" })).unwrap_err().to_string();
    assert!(e.contains("there's already something called faster"), "{e}");
    for _ in 0..4 {
        s.undo().unwrap();
    }
    assert_eq!(s.project().objects().count(), objects, "the copy and its tables gone");
}

/// Six box solids, two strips of three blocks of seam U, and three units: EX1 and EX2 of class PC, LD1. Paths (0130 S5):
/// EX1 digs waste on strip S1 first (paths row 1, line 1), EX2 on S2 first (row 2, line 1), and class PC anywhere after
/// (row 3, line 2); the coal is open, LD1 its only rate.
fn reach_case(s: &mut Session) -> ObjectId {
    let ids = tables(s, &reserves_csv(2, 3, &["U"], 10_000.0, 5_000.0), &["U"]);
    for i in 1..=2 {
        for j in 1..=3 {
            let (x, y) = (100.0 * (j - 1) as f64, 50.0 * (i - 1) as f64);
            leaf_solid(s, &format!("S{i}"), &format!("B{j}"), (x, x + 100.0), (y, y + 50.0));
        }
    }
    let equipment = import(s, "Equipment", "unit,class,calendar\nEX1,PC,Site\nEX2,PC,Site\nLD1,,Site\n");
    let calendars = import(s, "Site calendar", "calendar,from,hours\nSite,2027-01-30,17.5\n");
    let rates = import(s, "Pit rates", "unit,process,where,rate\nEX1,Waste dig,strip: S1,1200\nEX2,Waste dig,strip: S2,1200\nPC,Waste dig,,1000\nLD1,Coal dig,,500\n");
    let paths = import(s, "Pit paths", "unit,line,process,place,advance\nEX1,1,Waste dig,strip: S1,\nEX2,1,Waste dig,strip: S2,\nPC,2,Waste dig,,\n");
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": rates, "paths": paths, "equipment": equipment, "calendars": calendars })).unwrap();
    s.project().objects().find(|o| o.name == "Base").unwrap().id
}

/// The solids a reach shows, by name, each with its level.
fn reached(s: &Session, view: &zd_commands::builtin::ReachView) -> Vec<(String, u8)> {
    let mut out: Vec<(String, u8)> = view.ids.iter().zip(&view.level).map(|(id, &l)| (s.project().objects().find(|o| o.id.to_string() == *id).unwrap().name.clone(), l)).collect();
    out.sort();
    out
}

/// A row or a unit shown on the pit (0123, SS3; 0130 S5), against the paths worked out by hand: rates row 1 keeps strip
/// S1's three blocks, rates row 3 (class PC, no where) all six. Paths row 1 puts EX1 on S1's three; paths row 3 (class
/// PC, line 2) takes all six: S2's for EX1 and S1's for EX2, each the other's line 1. EX1 is first choice on S1
/// (line 1) and after EX2 on S2 (its line 2, where EX2's line 1 is); EX2 the other way round; LD1 first choice on all six
/// for the coal, open to it. A row or unit the setup hasn't is refused by name.
#[test]
fn a_rates_row_a_paths_row_and_a_unit_are_shown_on_the_blocks_they_reach() {
    let mut s = session();
    let id = reach_case(&mut s);
    let reach = |s: &Session, row: Option<usize>, unit: Option<&str>| zd_commands::builtin::schedule_reach(s.setups(), s.project(), id, row, None, unit);
    let path = |s: &Session, row: usize| zd_commands::builtin::schedule_reach(s.setups(), s.project(), id, None, Some(row), None);
    let s1 = vec![("S1 B1".to_string(), 2u8), ("S1 B2".into(), 2), ("S1 B3".into(), 2)];
    let row1 = reach(&s, Some(1), None).unwrap();
    assert_eq!(reached(&s, &row1), s1);
    assert_eq!(row1.leaves, [3, 0]);
    assert!(row1.said.starts_with("rates row 1 (EX1, Waste dig, strip: S1): 3 leaves"), "{}", row1.said);
    let row3 = reach(&s, Some(3), None).unwrap();
    assert_eq!(row3.leaves, [6, 0]);
    assert!(row3.said.contains("everywhere"), "{}", row3.said);

    let p1 = path(&s, 1).unwrap();
    assert_eq!(reached(&s, &p1), s1);
    assert!(p1.said.starts_with("EX1, path line 1: "), "{}", p1.said);
    let p3 = path(&s, 3).unwrap();
    assert_eq!(p3.leaves, [6, 0], "line 2 takes S2 for EX1 and S1 for EX2");
    assert_eq!(path(&s, 9).unwrap_err(), "the paths table has no row 9");

    let ex1 = reach(&s, None, Some("ex1")).unwrap();
    assert_eq!(reached(&s, &ex1), [("S1 B1", 2), ("S1 B2", 2), ("S1 B3", 2), ("S2 B1", 1), ("S2 B2", 1), ("S2 B3", 1)].map(|(n, l)| (n.to_string(), l)));
    assert_eq!(ex1.leaves, [3, 3]);
    assert_eq!(ex1.said, "EX1: first choice on 3 leaves, after another unit on 3; 6 solids shown");
    let ex2 = reach(&s, None, Some("EX2")).unwrap();
    assert_eq!(reached(&s, &ex2), [("S1 B1", 1), ("S1 B2", 1), ("S1 B3", 1), ("S2 B1", 2), ("S2 B2", 2), ("S2 B3", 2)].map(|(n, l)| (n.to_string(), l)));
    assert_eq!(reach(&s, None, Some("LD1")).unwrap().leaves, [6, 0]);

    assert_eq!(reach(&s, Some(9), None).unwrap_err(), "the rates table has no row 9");
    assert_eq!(reach(&s, None, Some("EX9")).unwrap_err(), "Base has no unit EX9");
    assert!(reach(&s, None, None).is_err());
}

/// A dependencies row shown on the pit (0132, P2), on the reach case's two strips of three blocks of seam U, against the
/// links worked out by hand. Along the strip (row 3) holds B2 and B3 of each strip back, on B1 and B2: four leaves strong,
/// the two B1s pale. Down the stack (row 2) links nothing with one seam. A hold on B3 (row 4) holds both B3s. Switched
/// off, along the strip shows nothing; a row the table hasn't is refused by name.
#[test]
fn a_dependencies_row_is_shown_on_the_blocks_it_holds_back_and_those_they_wait_for() {
    let mut s = session();
    let id = reach_case(&mut s);
    let deps = zd_commands::builtin::schedule_setup(s.project(), id).unwrap().parts.iter().find(|p| p.part == "dependencies").unwrap().id.unwrap();
    let rule = |s: &Session, row: usize| zd_commands::builtin::schedule_rule_reach(s.setups(), s.project(), id, row);

    let along = rule(&s, 3).unwrap();
    assert_eq!(reached(&s, &along), [("S1 B1", 1), ("S1 B2", 2), ("S1 B3", 2), ("S2 B1", 1), ("S2 B2", 2), ("S2 B3", 2)].map(|(n, l)| (n.to_string(), l)));
    assert_eq!(along.leaves, [4, 2]);
    assert_eq!(along.said, "dependencies row 3 (along the strip): 4 leaves wait by it, on 2 more; 6 solids shown");
    let stack = rule(&s, 2).unwrap();
    assert!(stack.ids.is_empty());
    assert_eq!(stack.said, "dependencies row 2 (down the stack) links nothing on Reserves");

    let columns: Vec<String> = table(&s, deps).columns.iter().map(|c| c.name.clone()).collect();
    let row_of = |cells: &[(&str, &str)]| -> Vec<String> { columns.iter().map(|c| cells.iter().find(|(k, _)| k == c).map_or("", |x| x.1).to_string()).collect() };
    let rows = [row_of(&[("rule", "process order")]), row_of(&[("rule", "down the stack")]), row_of(&[("rule", "along the strip"), ("on", "no")]), row_of(&[("rule", "hold"), ("where", "block: B3"), ("until", "2027-03-01")])];
    s.run("table.set_rows", json!({ "table": deps, "columns": columns, "rows": rows })).unwrap();
    let hold = rule(&s, 4).unwrap();
    assert_eq!(reached(&s, &hold), [("S1 B3", 2), ("S2 B3", 2)].map(|(n, l)| (n.to_string(), l)));
    assert_eq!(hold.said, "dependencies row 4 (hold): holds 2 leaves back; 2 solids shown");
    let off = rule(&s, 3).unwrap();
    assert!(off.ids.is_empty());
    assert_eq!(off.said, "dependencies row 3 (along the strip) is switched off: it holds nothing back");
    assert_eq!(rule(&s, 9).unwrap_err(), "Base's dependencies have no rule on row 9");
}

/// The release logic (0134) of the reach case's two strips of three blocks, waste then coal on each, against the steps
/// worked out by hand: along a strip B1's waste is released first, then B1's coal with B2's waste, B2's coal with B3's
/// waste, B3's coal: four steps. The rules make 14 links (6 coal after waste, 2 strips × 2 processes × 2 along), all
/// needed. With along the strip left out, all the waste then all the coal: two steps on 6 links, and nothing written.
/// It needs no unit: with the rates emptied the check refuses a run and the release logic is the same.
#[test]
fn the_release_logic_is_played_before_any_unit_and_a_rule_left_out_to_try() {
    use zd_commands::builtin::{schedule_release, schedule_release_why};
    let mut s = session();
    let id = reach_case(&mut s);
    let generation = s.project().generation();
    let view = |s: &Session, off: &[usize], have| schedule_release(s.setups(), s.project(), id, off, have);
    let all = view(&s, &[], None).unwrap();
    assert_eq!((all.tasks, all.steps, all.made, all.needed, all.stopped), (12, 4, 14, 14, 0));
    assert_eq!((all.processes.clone(), all.released.clone()), (vec!["Waste dig".to_string(), "Coal dig".to_string()], vec![vec![2, 2, 2, 0], vec![0, 2, 2, 2]]));
    assert_eq!(all.lines.iter().map(|l| (l.made, l.needed, l.links, l.left_out)).collect::<Vec<_>>(), [(6, 6, true, false), (0, 0, true, false), (8, 8, true, false)]);
    let steps_of = |v: &zd_commands::builtin::ReleaseView, name: &str| {
        let solid = s.project().objects().find(|o| o.name == name).unwrap().id.to_string();
        let k = all.ids.as_ref().unwrap().iter().position(|x| *x == solid).unwrap();
        let leaf = all.leaf[k] as usize;
        (v.leaf_from[leaf]..v.leaf_from[leaf + 1]).map(|t| (v.step[t as usize], v.process[t as usize])).collect::<Vec<_>>()
    };
    assert_eq!((steps_of(&all, "S1 B1"), steps_of(&all, "S2 B3")), (vec![(0, 0), (1, 1)], vec![(2, 0), (3, 1)]));

    // Asked again by one that has the solids, they aren't sent.
    let again = view(&s, &[2], Some(all.generation)).unwrap();
    assert!(again.ids.is_none() && again.leaf.is_empty());
    assert_eq!((again.steps, again.made, again.released.clone()), (2, 6, vec![vec![6, 0], vec![0, 6]]));
    assert!(again.lines[2].left_out && again.lines[2].made == 0);
    assert_eq!(steps_of(&again, "S2 B3"), [(0, 0), (1, 1)]);
    assert_eq!(s.project().generation(), generation, "nothing written");
    assert_eq!(view(&s, &[7], None).unwrap_err(), "dependency 8 can't be left out to try");

    // As bytes: the four lists, the rest as JSON, then the lengths.
    let bytes = all.packed().unwrap();
    let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
    let tail = bytes.len() - 20;
    let lengths: Vec<usize> = (0..5).map(|k| u32_at(tail + 4 * k)).collect();
    assert_eq!(lengths[..4], [all.leaf.len(), all.leaf_from.len(), all.step.len(), all.process.len()]);
    let from = 4 * lengths[..4].iter().sum::<usize>();
    assert_eq!(from + lengths[4], tail);
    assert_eq!((0..lengths[2]).map(|k| u32_at(4 * (lengths[0] + lengths[1] + k)) as u32).collect::<Vec<_>>(), all.step);
    let head: serde_json::Value = serde_json::from_slice(&bytes[from..tail]).unwrap();
    assert_eq!((head["steps"].as_u64(), head["ids"].as_array().map(Vec::len)), (Some(4), Some(6)));

    // B2's coal waits for its own waste and B1's coal; its waste lets go its coal and B3's waste.
    let why = schedule_release_why(s.setups(), s.project(), id, named(&s, "S1 B2"), &[]).unwrap();
    assert_eq!(why.iter().map(|w| (w.task.as_str(), w.step, w.waits.len(), w.covered, w.lets_go)).collect::<Vec<_>>(), [("Waste dig on S1 › B2 › U", 1, 1, 0, 2), ("Coal dig on S1 › B2 › U", 2, 2, 0, 1)]);
    let mut waited: Vec<(&str, &str)> = why[1].waits.iter().map(|w| (w.task.as_str(), w.rule.as_str())).collect();
    waited.sort();
    assert_eq!(waited, [("Coal dig on S1 › B1 › U", "along the strip"), ("Waste dig on S1 › B2 › U", "process order")]);

    // No rates: a run is refused, the release logic is as it was.
    let rates = reads(&s, id, "rates");
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "where", "rate"], "rows": [] })).unwrap();
    assert!(!zd_commands::builtin::schedule_setup(s.project(), id).unwrap().ready);
    let bare = schedule_release(s.setups(), s.project(), id, &[], None).unwrap();
    assert_eq!((bare.step, bare.lines), (all.step.clone(), all.lines.clone()));
}

/// The Tables part (0123, SS3): a starting surface picked (a table refused there), kept by a copy; a run records the
/// table's revision, so an edit to the table after it is said by the check (never refused) until it runs again; and a
/// copy pointed at another table runs on that table's leaves only, the original's results as they were.
#[test]
fn a_schedule_s_tables_its_surface_a_run_on_an_older_table_and_a_copy_on_another_table() {
    let mut s = session();
    let id = reach_case(&mut s);
    let table = zd_commands::builtin::schedule_setup(s.project(), id).unwrap().parts.iter().find(|p| p.part == "table").unwrap().id.unwrap();

    let vertices = [[0.0, 0.0, 10.0], [300.0, 0.0, 10.0], [300.0, 100.0, 10.0], [0.0, 100.0, 10.0]];
    let surface = created(&s.run("surface.from_mesh", json!({ "name": "Survey 2026", "layer": "surveys", "vertices": vertices, "triangles": [[0, 1, 2], [0, 2, 3]] })).unwrap())[0];
    let r = s.run("schedule.set", json!({ "schedule": id, "parts": { "surface": surface } })).unwrap();
    assert!(r.messages[0].contains("starting surface: Survey 2026"), "{:?}", r.messages);
    let part = |s: &Session, id, p: &str| zd_commands::builtin::schedule_setup(s.project(), id).unwrap().parts.iter().find(|x| x.part == p).unwrap().clone();
    assert_eq!(part(&s, id, "surface").name.as_deref(), Some("Survey 2026"));
    let e = s.run("schedule.set", json!({ "schedule": id, "parts": { "surface": table } })).unwrap_err().to_string();
    assert!(e.to_lowercase().contains("surface"), "a table isn't a surface: {e}");

    // A run, then the table edited: said, not refused; run again, gone.
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let older = |s: &Session| zd_commands::builtin::schedule_setup(s.project(), id).unwrap().check.into_iter().find(|l| l.part == "table");
    assert!(older(&s).is_none(), "run on the table as it is");
    s.run("object.set_attributes", json!({ "cells": [{ "object": table, "attribute": "note", "value": "survey moved" }] })).unwrap();
    let line = older(&s).expect("the run is on an older table");
    assert!(!line.ok && !line.refuses, "said, never refused");
    assert!(line.said.contains("Run again to schedule it as it is"), "{}", line.said);
    assert!(zd_commands::builtin::schedule_setup(s.project(), id).unwrap().ready, "it may still run");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    assert!(older(&s).is_none(), "run again, on the table as it is now");

    // A copy keeps the surface; pointed at another table (strip S7 of two blocks), it schedules those leaves only.
    s.run("schedule.copy", json!({ "schedule": id, "name": "Next" })).unwrap();
    let next = s.project().objects().find(|o| o.name == "Next").unwrap().id;
    assert_eq!(part(&s, next, "surface").id, Some(surface));
    let other = import(&mut s, "Reserves 2027", "Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t)\nS7,B1,U,8000,4000\nS7,B2,U,8000,4000\n");
    s.run("table.levels", json!({ "table": other, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    s.run("schedule.set", json!({ "schedule": next, "parts": { "table": other } })).unwrap();
    let rates = part(&s, next, "rates").id.unwrap();
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "where", "rate"], "rows": [["PC", "Waste dig", "", "1000"], ["LD1", "Coal dig", "", "500"]] })).unwrap();
    s.run("schedule.run", json!({ "schedule": next })).unwrap();
    let leaves = |s: &Session, id| zd_commands::builtin::schedule_results(s.project(), id).unwrap().unwrap().leaves.iter().map(|w| w.join(" ")).collect::<Vec<_>>();
    assert_eq!(leaves(&s, next), ["S7 B1 U", "S7 B2 U"]);
    assert_eq!(leaves(&s, id).len(), 6, "the original's results as they were");
    // Pointed back at the first table, its run is said to be on the other.
    s.run("schedule.set", json!({ "schedule": next, "parts": { "table": table } })).unwrap();
    let line = zd_commands::builtin::schedule_setup(s.project(), next).unwrap().check.into_iter().find(|l| l.part == "table").expect("said");
    assert!(line.said.contains("last ran on Reserves 2027, not Reserves"), "{}", line.said);
}

/// Trace (0123, SS4), worked by hand: one strip of five blocks, seams U and L, each leaf 10,000 BCM of waste and
/// 5,000 t of coal; EX1 digs waste at 1,000 BCM/h and LD1 coal at 500 t/h, on a 17.5 h day from 30 January, so January
/// is 35 operating hours. EX1's waste goes B1 U, B2 U, B1 L, B2 L at 10 h each: three whole and half of B2 L in
/// January, 35,000 BCM, the half split at the month's edge by operating hours (5,000 either side). LD1's coal starts 10 h
/// in, B1 U, B2 U, B1 L: 25 h, 12,500 t, B1 L split 2,500 either side. February has the rest: 65,000 BCM and 37,500 t.
/// Each leaf's tasks dig what the table holds; a picked block's leaf shows its tasks and who may dig it.
#[test]
fn a_period_s_figure_traces_to_its_tasks_split_at_the_month_s_edge_and_a_picked_block_to_its_leaf() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    leaf_solid(&mut s, "S1", "B2", (100.0, 200.0), (0.0, 50.0));
    let equipment = import(&mut s, "Equipment", "unit,calendar
EX1,Site
LD1,Site
");
    let calendars = import(&mut s, "Site calendar", "calendar,from,hours
Site,2027-01-30,17.5
");
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let trace = |s: &Session, k: usize, p: &str| zd_commands::builtin::schedule_period_trace(s.project(), id, "by month", k, p).unwrap();

    let jan = trace(&s, 0, "Waste dig");
    assert_eq!((jan.period.as_str(), jan.unit.as_str()), ("2027-01", "m3"));
    assert!((jan.in_period_table - 35_000.0).abs() < TOLERANCE * 35_000.0, "{}", jan.in_period_table);
    let in_jan: Vec<(String, f64)> = jan.tasks.iter().map(|t| (t.words.join(" "), t.in_period)).collect();
    let by_hand = [("S1 B1 U", 10_000.0), ("S1 B2 U", 10_000.0), ("S1 B1 L", 10_000.0), ("S1 B2 L", 5_000.0)];
    assert_eq!(in_jan.len(), 4, "{in_jan:?}");
    for ((w, x), (hw, hx)) in in_jan.iter().zip(by_hand) {
        assert_eq!(w, hw);
        assert!((x - hx).abs() < 1e-6, "{w}: {x} against {hx} by hand");
    }
    assert_eq!(jan.leaves.len(), 4);
    assert!(jan.leaves.iter().all(|l| (l.in_table - 10_000.0).abs() < 1e-9 && (l.scheduled - 10_000.0).abs() < 1e-9 && l.rows == 1));
    assert!(jan.checks[0].ok && jan.checks[1].ok, "{:?}", jan.checks);
    assert!(jan.checks.iter().any(|c| !c.ok && c.step == "Every leaf has its solids"), "only S1 B2 U has a solid");

    let coal = trace(&s, 0, "Coal dig");
    assert!((coal.in_period_table - 12_500.0).abs() < 1e-6 && coal.tasks.len() == 3, "{} on {} tasks", coal.in_period_table, coal.tasks.len());
    assert!((coal.tasks[2].in_period - 2_500.0).abs() < 1e-6, "B1 L's coal split at the edge");
    let feb_waste = trace(&s, 1, "Waste dig");
    let feb_coal = trace(&s, 1, "Coal dig");
    assert!((feb_waste.tasks.iter().map(|t| t.in_period).sum::<f64>() - 65_000.0).abs() < 1e-6 && (feb_coal.tasks.iter().map(|t| t.in_period).sum::<f64>() - 37_500.0).abs() < 1e-6);
    assert!(feb_waste.checks[0].ok && feb_coal.checks[0].ok, "February agrees with its period table");
    assert!(zd_commands::builtin::schedule_period_trace(s.project(), id, "by month", 2, "Waste dig").is_err(), "two months only");

    // A picked block: S1 B2 U's leaf, its rows, its two tasks, and who may dig it.
    let solid = s.project().objects().find(|o| o.name == "S1 B2").unwrap().id;
    let leaf = zd_commands::builtin::schedule_leaf_trace(s.project(), id, solid).unwrap().expect("in the table");
    assert_eq!((leaf.words.join(" "), leaf.rows, leaf.solids.len()), ("S1 B2 U".to_string(), 1, 1));
    let figures: Vec<(String, f64, f64, usize)> = leaf.processes.iter().map(|p| (p.process.clone(), p.in_table, p.scheduled, p.tasks.len())).collect();
    assert_eq!(figures, [("Waste dig".to_string(), 10_000.0, 10_000.0, 1), ("Coal dig".to_string(), 5_000.0, 5_000.0, 1)]);
    assert_eq!(leaf.processes[0].tasks[0].unit, "EX1");
    assert!(leaf.checks.iter().all(|c| c.ok), "{:?}", leaf.checks);
    let diggers = zd_commands::builtin::schedule_diggers(s.setups(), s.project(), id, solid).unwrap().expect("in the table");
    let who: Vec<(String, String, usize, bool)> = diggers.iter().map(|d| (d.process.clone(), d.unit.clone(), d.row, d.first)).collect();
    assert_eq!(who, [("Waste dig".to_string(), "EX1".to_string(), 1, true), ("Coal dig".to_string(), "LD1".to_string(), 2, true)]);
}

/// Who may dig a block, first choice and after (SS4; 0130 S5), on the reach case: S2 B1's waste is EX2's first (its path
/// line 1, rates row 2), then EX1's on its line 2 (the class row, rates row 3); its coal LD1's, open to it (rates row 4).
#[test]
fn who_may_dig_a_block_lists_each_unit_by_path_line_first_choice_marked() {
    let mut s = session();
    let id = reach_case(&mut s);
    let solid = s.project().objects().find(|o| o.name == "S2 B1").unwrap().id;
    let who: Vec<(String, String, usize, bool)> = zd_commands::builtin::schedule_diggers(s.setups(), s.project(), id, solid).unwrap().unwrap().iter().map(|d| (d.process.clone(), d.unit.clone(), d.row, d.first)).collect();
    assert_eq!(who, [("Waste dig".to_string(), "EX2".to_string(), 2, true), ("Waste dig".to_string(), "EX1".to_string(), 3, false), ("Coal dig".to_string(), "LD1".to_string(), 4, true)]);
    let lines: Vec<(f64, Option<usize>)> = zd_commands::builtin::schedule_diggers(s.setups(), s.project(), id, solid).unwrap().unwrap().iter().map(|d| (d.line, d.path_row)).collect();
    assert_eq!(lines, [(1.0, Some(2)), (2.0, Some(3)), (1.0, None)]);
}

/// A schedule whose table is deleted says which table it was: on its setup page beside the part, in the check before a
/// run, and where a view of its blocks is refused. The same once the project is saved and opened again, when only the run
/// log has the name; put back by undo, nothing is said.
#[test]
fn a_schedule_names_the_table_it_scheduled_once_that_is_deleted() {
    use zd_commands::builtin::{schedule_groups, schedule_setup_logged};
    let mut s = session();
    let id = reach_case(&mut s);
    let part = |s: &Session, p: &str| schedule_setup_logged(s.setups(), s.project(), s.log(), id).unwrap().parts.into_iter().find(|x| x.part == p).unwrap();
    let table = part(&s, "table");
    let (table, name) = (table.id.unwrap(), table.name.unwrap());
    s.run("object.delete", json!({ "object": table })).unwrap();

    let says = |s: &Session, gone: &str| {
        let page = schedule_setup_logged(s.setups(), s.project(), s.log(), id).unwrap();
        let part = page.parts.iter().find(|p| p.part == "table").unwrap();
        assert_eq!((part.name.as_deref(), part.gone), (Some(name.as_str()), true));
        assert!(!page.ready);
        assert!(page.check.iter().any(|l| l.said.contains(&format!("A table to schedule ({name} deleted since) still to pick"))), "{:?}", page.check);
        let refused = s.why_no_schedule_view(id, schedule_groups(s.project(), id).unwrap_err());
        assert_eq!(refused, format!("Base's table is gone: {gone} isn't in the project any more: object.delete deleted it"));
    };
    says(&s, &format!("the table '{name}'"));

    let dir = std::env::temp_dir().join(format!("zd-schedule-gone-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("pit.zdp");
    s.save(&path).unwrap();
    says(&Session::open(&path).unwrap(), &format!("'{name}'"));
    std::fs::remove_dir_all(&dir).unwrap();

    // There again: the part as it was, and a view's own refusal left as it is.
    s.undo().unwrap();
    assert_eq!((part(&s, "table").name, part(&s, "table").gone), (Some(name.clone()), false));
    assert_eq!(s.why_no_schedule_view(id, "no such period".into()), "no such period");
}

/// A calculated column of one of a schedule's own tables whose parameter table is deleted: the check before a run says
/// which it was, and so does a run, which is refused.
#[test]
fn a_schedule_names_the_parameter_table_its_column_lost() {
    let mut s = session();
    let id = reach_case(&mut s);
    let page = |s: &Session| zd_commands::builtin::schedule_setup_logged(s.setups(), s.project(), s.log(), id).unwrap();
    let rates = page(&s).parts.into_iter().find(|p| p.part == "rates").unwrap().id.unwrap();
    let factors = created(&s.run("parameters.save", json!({ "name": "Wet factors", "csv": "when unit,wet\n,0.9\n" })).unwrap())[0];
    let column = json!({ "name": "wet rate", "script": "def formula(row, p):\n    row[\"wet rate\"] = row.rate * p.wet\n", "rule": { "by": "sum" }, "parameters": [factors] });
    s.run("table.calculate", json!({ "table": rates, "column": column })).unwrap();
    assert!(page(&s).ready, "{:?}", page(&s).check);

    s.run("object.delete", json!({ "object": factors })).unwrap();
    let says = "wet rate: it reads Wet factors, a parameter table since deleted";
    assert!(page(&s).check.iter().any(|l| !l.ok && l.said.contains(says)), "{:?}", page(&s).check);
    let refused = s.run("schedule.run", json!({ "schedule": id })).unwrap_err().to_string();
    assert!(refused.contains(says), "{refused}");
    s.undo().unwrap();
    assert!(page(&s).ready);
}

fn owner(s: &Session, id: ObjectId) -> Option<ObjectId> {
    zd_core::recipe::owner_of(&s.project().object(id).unwrap().attributes)
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn listed(s: &Session) -> Vec<String> {
    zd_commands::builtin::tables_list(s.project(), s.log()).into_iter().map(|t| t.name).collect()
}

fn reads(s: &Session, schedule: ObjectId, part: &str) -> ObjectId {
    let view = zd_commands::builtin::schedule_setup(s.project(), schedule).unwrap();
    view.parts.iter().find(|p| p.part == part).unwrap().id.unwrap()
}

/// A scenario owns its parts and shares its inputs (0130, decisions 1, 2 and 9), on the hand-worked strip:
///
/// - Base given the project's processes, rates and calendar takes the processes and rates as its own and reads the
///   calendar as an input; the Library lists the reserves table, the calendar and the site downtime made with it, none
///   of Base's own.
/// - Second, given no calendar, reads the one Base reads, said; Third given Base's processes gets a copy of its own and
///   Base keeps its table. A calendar that's Base's rates is refused, as is a downtime that's a schedule's part.
/// - Base's run writes its output, its own, out of the Library. Base deleted takes its five parts (no equipment table)
///   and its output with it, said, and leaves the calendar Second reads; one undo brings all eight back.
#[test]
fn a_scenario_owns_its_parts_shares_its_inputs_and_takes_its_own_with_it_when_deleted() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    let r = s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars })).unwrap();
    assert_eq!(r.messages[0], "made the schedule Base and its own equipment, paths, dependencies, sets, names, groups, sorts, periods, fields tables; processes: Processes now its own; rates: Rates now its own; downtime Site downtime, made for any schedule to share");
    let base = named(&s, "Base");
    // No equipment table: the rates name the units (as the hand-worked strip).
    s.run("schedule.set", json!({ "schedule": base, "parts": { "equipment": null } })).unwrap();
    assert_eq!((owner(&s, ids.processes), owner(&s, ids.rates)), (Some(base), Some(base)));
    assert_eq!((owner(&s, ids.calendars), owner(&s, ids.table)), (None, None), "inputs belong to no schedule");
    assert_eq!(listed(&s), ["Reserves", "Calendars", "Site downtime"], "the Library lists inputs, not a scenario's own");

    let r = s.run("schedule.new", json!({ "name": "Second", "table": ids.table })).unwrap();
    assert!(r.messages[0].ends_with("; calendars Calendars as 1 other schedule does; downtime Site downtime as 1 other schedule does"), "{}", r.messages[0]);
    let second = named(&s, "Second");
    assert_eq!(reads(&s, second, "calendars"), ids.calendars);

    let r = s.run("schedule.new", json!({ "name": "Third", "table": ids.table, "processes": ids.processes })).unwrap();
    assert!(r.messages[0].contains("processes: a copy of Processes, Base's own"), "{}", r.messages[0]);
    let third = named(&s, "Third");
    let thirds = reads(&s, third, "processes");
    assert_ne!(thirds, ids.processes);
    assert_eq!((owner(&s, thirds), reads(&s, base, "processes")), (Some(third), ids.processes), "Base keeps its own");
    assert_eq!(table(&s, thirds).rows(), table(&s, ids.processes).rows());

    let e = s.run("schedule.set", json!({ "schedule": second, "parts": { "calendars": ids.rates } })).unwrap_err().to_string();
    assert!(e.contains("Rates is Base's own: the calendars is an input any schedule may share"), "{e}");
    let e = s.run("schedule.new", json!({ "name": "Fourth", "table": ids.table, "downtime": thirds })).unwrap_err().to_string();
    assert!(e.contains("is Third's own"), "{e}");
    let e = s.run("schedule.copy", json!({ "schedule": base, "name": "Fourth", "calendars": thirds })).unwrap_err().to_string();
    assert!(e.contains("is Third's own"), "{e}");

    s.run("schedule.run", json!({ "schedule": base })).unwrap();
    let results: Vec<ObjectId> = vec![named(&s, "Base output")];
    assert!(results.iter().all(|&r| owner(&s, r) == Some(base)), "a run's output is the schedule's own");
    assert_eq!(listed(&s), ["Reserves", "Calendars", "Site downtime"]);

    let objects = s.project().objects().count();
    let r = s.run("object.delete", json!({ "object": base })).unwrap();
    assert!(r.messages.iter().any(|m| m == "Base: its 11 own tables deleted with it"), "{:?}", r.messages);
    assert_eq!(s.project().objects().count(), objects - 12);
    assert!(s.project().object(ids.processes).is_none() && s.project().object(results[0]).is_none());
    assert!(s.project().object(ids.calendars).is_some(), "the calendar Second reads stays");
    s.undo().unwrap();
    assert_eq!(s.project().objects().count(), objects, "one undo brings all eight back");
    assert_eq!(owner(&s, ids.processes), Some(base));
}

/// `schedule.set` on a part a scenario owns (0130, decision 1): the table given becomes its own, and the one it owned
/// before goes in the same run, since nothing else may read it; one undo puts both back. `schedule.make_part` makes a
/// calendar for any schedule to share, a site calendar, not the scenario's own.
#[test]
fn a_part_changed_takes_the_table_it_owned_before_with_it_and_a_calendar_made_is_shared() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars })).unwrap();
    let base = named(&s, "Base");
    let faster = import(&mut s, "Faster rates", "unit,process,rate\nEX1,Waste dig,2000\nLD1,Coal dig,500\n");
    let r = s.run("schedule.set", json!({ "schedule": base, "parts": { "rates": faster } })).unwrap();
    assert_eq!(r.messages[0], "Base: rates: Faster rates now its own; Rates taken out with it");
    assert!(s.project().object(ids.rates).is_none());
    assert_eq!((owner(&s, faster), reads(&s, base, "rates")), (Some(base), faster));
    s.undo().unwrap();
    assert_eq!((owner(&s, faster), reads(&s, base, "rates")), (None, ids.rates), "one undo: the old rates back, the new one no one's");

    s.run("schedule.set", json!({ "schedule": base, "parts": { "calendars": null } })).unwrap();
    assert!(s.project().object(ids.calendars).is_some(), "an input taken off stays in the project");
    let r = s.run("schedule.make_part", json!({ "schedule": base, "part": "calendars" })).unwrap();
    assert_eq!(r.messages[0], "Base: made Site calendar, for any schedule to share, and picked it as its calendars");
    assert_eq!(owner(&s, reads(&s, base, "calendars")), None);
}

/// A project saved before 0130 (0130, decision 12): two schedules read one processes table and nothing is owned. As it
/// opens, Base (first in the project's order) takes its parts and its run's five tables as its own, and Second gets a
/// copy of the processes it shared; each said with what opening converted, one undo each. The Library then lists only
/// the inputs, Base runs again to the same finish, and the file saved and opened again converts nothing more.
#[test]
fn a_project_from_before_scenarios_owned_their_parts_is_brought_up_as_it_opens() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars })).unwrap();
    let base = named(&s, "Base");
    s.run("schedule.set", json!({ "schedule": base, "parts": { "equipment": null } })).unwrap();
    s.run("schedule.run", json!({ "schedule": base })).unwrap();
    let end = |s: &Session| zd_commands::builtin::schedule_results(s.project(), base).unwrap().unwrap().end;
    let finish = end(&s);
    // Second given Base's rates gets a copy of its own, made as Second was.
    s.run("schedule.new", json!({ "name": "Second", "table": ids.table, "rates": ids.rates })).unwrap();
    let second = named(&s, "Second");

    // As a file from before 0130 holds it: no owners, and Second reading Base's processes.
    let disown = |s: &mut Session| {
        let cells: Vec<serde_json::Value> = s.project().objects().filter(|o| zd_core::recipe::owner_of(&o.attributes).is_some_and(|w| w == base || w == second)).map(|o| json!({ "object": o.id, "attribute": "owner", "value": null })).collect();
        s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    };
    disown(&mut s);
    let made = named(&s, "Second processes");
    s.run("schedule.set", json!({ "schedule": second, "parts": { "processes": ids.processes } })).unwrap();
    s.run("object.delete", json!({ "object": made })).unwrap();
    disown(&mut s);
    assert_eq!(reads(&s, second, "processes"), ids.processes);
    assert!(listed(&s).contains(&"Processes".to_string()) && listed(&s).contains(&"Base output".to_string()), "before, the Library lists them all");

    let dir = std::env::temp_dir().join(format!("zd-owned-{}-{}", std::process::id(), zd_core::RunId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Older.zdp");
    s.save(&path).unwrap();
    let started = std::time::Instant::now();
    let mut opened = Session::open(&path).unwrap();
    let ms = started.elapsed().as_secs_f64() * 1e3;
    let said = opened.converted().join("\n");
    assert!(said.contains("Base: its processes, rates, paths, dependencies, sets, names, groups, sorts, periods, fields tables its own; the 1 table its runs wrote its own, as the project opened"), "{said}");
    assert!(said.contains("Second: its rates, paths, equipment, dependencies, sets, names, groups, sorts, periods, fields tables its own; its own copy of what another schedule owns: processes (a copy of Processes), as the project opened"), "{said}");
    assert_eq!(owner(&opened, ids.processes), Some(base));
    let seconds = reads(&opened, second, "processes");
    assert_ne!(seconds, ids.processes);
    assert_eq!(owner(&opened, seconds), Some(second));
    assert_eq!(opened.project().object(seconds).unwrap().name, "Second processes");
    assert_eq!(listed(&opened), ["Reserves", "Calendars", "Site downtime"]);
    opened.run("schedule.run", json!({ "schedule": base })).unwrap();
    assert_eq!(end(&opened), finish, "the same setup, the same finish");
    println!("opened and brought up 2 schedules (13 tables taken, 1 copied) in {ms:.1} ms");

    let again_path = dir.join("Brought up.zdp");
    opened.save(&again_path).unwrap();
    let again = Session::open(&again_path).unwrap();
    assert!(again.converted().iter().all(|c| !c.contains("as the project opened (scenarios own")), "{:?}", again.converted());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Schedule side's tree (0130, S2): Base and Wet season dig from the reserves and read the site calendar, Wet season
/// a wet calendar in its place once copied; Area settings is named in Base's dependencies. The tree lists each
/// scenario's parts in the setup's order, its own and its inputs, and each input with the scenarios that read it, the
/// deposit first; a parameter table no cell names is read by none. No check is run.
#[test]
fn the_tree_lists_each_scenario_s_parts_and_each_input_with_who_reads_it() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    let wet = import(&mut s, "Wet calendar", "calendar,from,hours\nSite,2027-01-30,12\n");
    s.run("parameters.save", json!({ "name": "Area settings", "csv": "lag_days (days)\n2\n" })).unwrap();
    s.run("parameters.save", json!({ "name": "Unused", "csv": "n\n1\n" })).unwrap();
    let deps = import(&mut s, "Deps", "rule,lag\nprocess order,Area settings › lag_days\n");
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars, "dependencies": deps })).unwrap();
    let base = named(&s, "Base");
    s.run("schedule.copy", json!({ "schedule": base, "name": "Wet season", "calendars": wet })).unwrap();

    let tree = zd_commands::builtin::schedule_tree(s.setups(), s.project());
    let names: Vec<&str> = tree.scenarios.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["Base", "Wet season"]);
    let parts: Vec<(&str, Option<&str>, bool)> = tree.scenarios[0].parts.iter().map(|p| (p.part.as_str(), p.name.as_deref(), p.owned)).collect();
    assert_eq!(
        parts,
        [
            ("table", Some("Reserves"), false),
            ("dumps", None, false),
            ("surface", None, false),
            ("calendars", Some("Calendars"), false),
            ("downtime", Some("Site downtime"), false),
            ("processes", Some("Processes"), true),
            ("equipment", Some("Base equipment"), true),
            ("rates", Some("Rates"), true),
            ("paths", Some("Base paths"), true),
            ("dependencies", Some("Deps"), true),
            ("sets", Some("Base sets"), true),
            ("names", Some("Base names"), true),
            ("groups", Some("Base groups"), true),
            ("sorts", Some("Base sorts"), true),
            ("periods", Some("Base periods"), true),
            ("fields", Some("Base fields"), true),
            ("products", None, true),
            ("prices", None, true),
            ("feed", None, true),
            ("plant", None, true),
            ("stockpiles", None, true),
            ("trucks", None, true),
            ("cycles", None, true),
            ("tips", None, true),
            ("releases", None, true),
            ("roads", None, true),
            ("speeds", None, true),
            ("costs", None, true),
            ("levers", None, true),
            ("cases", None, true),
            ("reports", None, true),
            ("washability", None, false),
        ]
    );
    let inputs: Vec<(&str, &str, Vec<&str>)> = tree.inputs.iter().map(|i| (i.role.as_str(), i.name.as_str(), i.readers.iter().map(String::as_str).collect())).collect();
    assert_eq!(
        inputs,
        [
            ("deposit", "Reserves", vec!["Base", "Wet season"]),
            ("calendars", "Calendars", vec!["Base"]),
            ("calendars", "Wet calendar", vec!["Wet season"]),
            ("downtime", "Site downtime", vec!["Base", "Wet season"]),
            ("parameters", "Area settings", vec!["Base", "Wet season"]),
            ("parameters", "Unused", vec![]),
        ]
    );
}

/// A scenario renamed (0130, S2) takes its own tables with it: Base's parts named for Wet season, its run's output
/// marked with the new name so its results are still found, in one undo; a name another object has is refused, and an
/// owned table renamed by hand keeps its name.
#[test]
fn a_scenario_renamed_takes_its_parts_and_results_with_it() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars })).unwrap();
    let base = named(&s, "Base");
    s.run("schedule.set", json!({ "schedule": base, "parts": { "equipment": null } })).unwrap();
    s.run("schedule.run", json!({ "schedule": base })).unwrap();
    let finish = zd_commands::builtin::schedule_results(s.project(), base).unwrap().unwrap().end;

    let e = s.run("object.rename", json!({ "object": base, "name": "calendars" })).unwrap_err().to_string();
    assert!(e.contains("there's already something called calendars"), "{e}");
    let r = s.run("object.rename", json!({ "object": base, "name": "Wet season" })).unwrap();
    assert_eq!(r.messages[0], "renamed Base as Wet season, and its 9 own tables with it", "paths, dependencies, sets, names, groups, sorts, periods, fields and its output; Processes and Rates keep their names");
    assert!(s.project().objects().any(|o| o.name == "Wet season dependencies") && s.project().objects().any(|o| o.name == "Wet season output"));
    assert!(s.project().objects().any(|o| o.name == "Processes"), "a part not named for it keeps its name");
    let results = zd_commands::builtin::schedule_setup(s.project(), base).unwrap().results;
    assert_eq!(results.len(), 1, "its output still found by its name");
    assert_eq!(zd_commands::builtin::schedule_results(s.project(), base).unwrap().unwrap().end, finish);
    s.undo().unwrap();
    assert!(s.project().objects().any(|o| o.name == "Base output") && s.project().object(base).unwrap().name == "Base", "one undo puts all back");
}

/// A project whose schedule was run before 0130, S3 (decision 12): its event log, three period tables and table by leaf,
/// no clocks kept. As it opens, the event log becomes its output, named for it, its units' clocks kept from the setup
/// (which still checks), and the other four go, said with what opening converted, one undo. Its months then are the
/// hand-worked strip's, cut from the output: 35,000 BCM and 12,500 t in January. Saved and opened again, nothing more.
#[test]
fn a_project_run_before_one_output_is_brought_up_as_it_opens() {
    use zd_core::AttrValue;
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    s.run("schedule.new", json!({ "name": "Base", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars })).unwrap();
    let base = named(&s, "Base");
    s.run("schedule.set", json!({ "schedule": base, "parts": { "equipment": null } })).unwrap();
    s.run("schedule.run", json!({ "schedule": base })).unwrap();

    // As a file from before S3 holds it: the event log, its period tables and its table by leaf.
    let log = named(&s, "Base output");
    s.run("object.rename", json!({ "object": log, "name": "Base events" })).unwrap();
    let mut cells = vec![json!({ "object": log, "attribute": "schedule table", "value": "events" }), json!({ "object": log, "attribute": "unit clocks", "value": null })];
    for what in ["by month", "by quarter", "by year", "by leaf"] {
        let t = import(&mut s, &format!("Base {what}"), "Period\n2027-01\n");
        cells.push(json!({ "object": t, "attribute": "schedule", "value": "Base" }));
        cells.push(json!({ "object": t, "attribute": "schedule table", "value": what }));
        cells.push(json!({ "object": t, "attribute": "owner", "value": base.to_string() }));
    }
    s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    assert!(zd_commands::builtin::results_older(s.project(), base));
    let objects = s.project().objects().count();

    let dir = std::env::temp_dir().join(format!("zd-output-{}-{}", std::process::id(), zd_core::RunId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Older.zdp");
    s.save(&path).unwrap();
    let started = std::time::Instant::now();
    let mut opened = Session::open(&path).unwrap();
    let ms = started.elapsed().as_secs_f64() * 1e3;
    let said = opened.converted().join("\n");
    assert!(
        said.contains("Base: its event log Base events is its output, named Base output; Base by month, Base by quarter, Base by year, Base by leaf removed, cut from the output when shown, as the project opened (one output a scenario, 0130)"),
        "{said}"
    );
    println!("opened and brought up 1 schedule (1 output kept, 4 tables removed) in {ms:.1} ms");
    assert_eq!(opened.project().objects().count(), objects - 4);
    let output = opened.project().object(log).unwrap();
    assert_eq!(output.name, "Base output");
    assert_eq!(output.attributes.get("schedule table"), Some(&AttrValue::Text("output".into())));
    assert!(matches!(output.attributes.get("unit clocks"), Some(AttrValue::Text(w)) if w.starts_with("EX1\t")));
    let r = zd_commands::builtin::schedule_results(opened.project(), base).unwrap().unwrap();
    assert_eq!(r.results.iter().map(|t| t.what.as_str()).collect::<Vec<_>>(), ["output"]);
    let months = r.periods.iter().find(|p| p.what == "by month").unwrap();
    assert_eq!(months.labels, ["2027-01", "2027-02"]);
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6;
    assert!(near(months.done[0][0], 35_000.0) && near(months.done[1][0], 12_500.0) && r.by_operating_hours, "{:?}", months.done);
    opened.undo().unwrap();
    assert_eq!(opened.project().objects().count(), objects, "one undo puts the five back");
    opened.redo().unwrap();

    let again_path = dir.join("Brought up.zdp");
    opened.save(&again_path).unwrap();
    let again = Session::open(&again_path).unwrap();
    assert!(again.converted().iter().all(|c| !c.contains("one output a scenario")), "{:?}", again.converted());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A project from before equipment paths (0130 S5): the reach case as it was set up then, the order in the rates'
/// priorities (EX1's strip S1 and EX2's S2 at 1, the PC class anywhere at 2, the loader at 1), and no Paths part. As it
/// opens, the priorities become path lines (four rows, line = the priority's rank), the priority column comes off the
/// rates, and it's said with what opening converted, one undo. Its run then matches, event for event, the same case with
/// its paths written by hand. A second schedule whose rates had one priority gets an empty Paths table, every unit
/// digging where its rates allow, as before. Saved and opened again, nothing more.
#[test]
fn a_project_from_before_paths_has_its_rates_priorities_made_path_lines_as_it_opens() {
    // The case with its paths written by hand, for the answer.
    let mut by_hand = session();
    let hand = reach_case(&mut by_hand);
    by_hand.run("schedule.run", json!({ "schedule": hand })).unwrap();
    let hand_out = by_name(&by_hand, "Base output");

    let mut s = session();
    let id = reach_case(&mut s);
    let rates = reads(&s, id, "rates");
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "where", "rate", "priority"], "rows": [["EX1", "Waste dig", "strip: S1", "1200", "1"], ["EX2", "Waste dig", "strip: S2", "1200", "1"], ["PC", "Waste dig", "", "1000", "2"], ["LD1", "Coal dig", "", "500", "1"]] })).unwrap();
    let paths = reads(&s, id, "paths");
    s.run("schedule.set", json!({ "schedule": id, "parts": { "paths": null } })).unwrap();
    if s.project().object(paths).is_some() {
        s.run("object.delete", json!({ "object": paths })).unwrap();
    }
    let ids = tables(&mut s, &reserves_csv(1, 2, &["U"], 10_000.0, 5_000.0), &["U"]);
    let one = import(&mut s, "One priority", "unit,process,where,rate,priority\nEX1,Waste dig,,1000,1\nLD1,Coal dig,,500,1\n");
    s.run("schedule.new", json!({ "name": "Second", "table": ids.table, "processes": ids.processes, "rates": one, "calendars": ids.calendars })).unwrap();
    let second = named(&s, "Second");
    let second_paths = reads(&s, second, "paths");
    s.run("schedule.set", json!({ "schedule": second, "parts": { "paths": null } })).unwrap();
    if s.project().object(second_paths).is_some() {
        s.run("object.delete", json!({ "object": second_paths })).unwrap();
    }
    assert!(zd_commands::builtin::paths_older(s.project(), id) && zd_commands::builtin::paths_older(s.project(), second));
    let objects = s.project().objects().count();

    let dir = std::env::temp_dir().join(format!("zd-paths-{}-{}", std::process::id(), zd_core::RunId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Older.zdp");
    s.save(&path).unwrap();
    let started = std::time::Instant::now();
    let mut opened = Session::open(&path).unwrap();
    let ms = started.elapsed().as_secs_f64() * 1e3;
    let said = opened.converted().join("\n");
    println!("opened and made paths for 2 schedules in {ms:.1} ms");
    assert!(said.contains("Base: made Base paths from its rates' priorities: 4 rows on 2 lines; priority taken off Pit rates, as the project opened (equipment paths, 0130)"), "{said}");
    assert!(said.contains("Second: made Second paths, empty: every unit digs wherever its rates allow, in the table's order, as its rates' one priority had it; priority taken off One priority"), "{said}");
    assert_eq!(opened.project().objects().count(), objects + 2);
    let made = table(&opened, reads(&opened, id, "paths"));
    assert_eq!(words(&made, "unit"), ["EX1", "EX2", "PC", "LD1"]);
    assert_eq!(numbers(&made, "line"), [1.0, 1.0, 2.0, 1.0]);
    assert_eq!(words(&made, "place"), ["strip: S1", "strip: S2", "", ""]);
    assert!(table(&opened, rates).column("priority").is_none(), "priority taken off the rates");
    assert_eq!(table(&opened, reads(&opened, second, "paths")).rows(), 0);

    opened.run("schedule.run", json!({ "schedule": id })).unwrap();
    let out = by_name(&opened, "Base output");
    for c in ["Unit", "Strip", "Block", "Process", "Start", "Finish"] {
        assert_eq!(words(&out, c), words(&hand_out, c), "{c}: the same run as the paths written by hand");
    }
    assert_eq!(words(&out, "Path")[0], "line 1: strip: S1");

    // One undo each puts a schedule back as it was.
    opened.undo().unwrap();
    for _ in 0..2 {
        opened.undo().unwrap();
    }
    assert_eq!(opened.project().objects().count(), objects, "both conversions undone");
    assert!(table(&opened, rates).column("priority").is_some());
    for _ in 0..3 {
        opened.redo().unwrap();
    }

    let again_path = dir.join("Brought up.zdp");
    opened.save(&again_path).unwrap();
    let again = Session::open(&again_path).unwrap();
    assert!(again.converted().iter().all(|c| !c.contains("equipment paths")), "{:?}", again.converted());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Making paths from rates says where the order could move (0130 S5): with the class row first at priority 2 and each
/// unit's own strip row after it at 1, the first row that fits EX1 on S1 (and EX2 on S2) is the class row, though a
/// later one is better; its path line follows the better, and the 6 tasks that is (3 waste blocks a unit) are said.
#[test]
fn making_paths_from_rates_says_the_tasks_a_better_later_row_moves() {
    let mut s = session();
    let id = reach_case(&mut s);
    let rates = reads(&s, id, "rates");
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "where", "rate", "priority"], "rows": [["PC", "Waste dig", "", "1000", "2"], ["EX1", "Waste dig", "strip: S1", "1200", "1"], ["EX2", "Waste dig", "strip: S2", "1200", "1"], ["LD1", "Coal dig", "", "500", "1"]] })).unwrap();
    let paths = reads(&s, id, "paths");
    s.run("table.set_rows", json!({ "table": paths, "columns": ["unit", "line", "process", "place", "advance"], "rows": [] })).unwrap();
    let r = s.run("schedule.paths_from_rates", json!({ "schedule": id })).unwrap();
    assert!(r.messages[0].contains("4 rows on 2 lines; for 6 tasks a later rates row had a better priority than the first that fits, and its path line follows the better (first EX1 on "), "{}", r.messages[0]);
    assert_eq!(numbers(&table(&s, paths), "line"), [2.0, 1.0, 1.0, 1.0]);
    let e = s.run("schedule.paths_from_rates", json!({ "schedule": id })).unwrap_err().to_string();
    assert!(e.contains("has paths already in Pit paths"), "{e}");
}

/// Paths made and read back (0130 S5) on the reach case: Add to path writes S1 B2 and S1 B3 picked for LD1 as one row in
/// the fewest words (`strip: S1; block: B2, B3`), on its next line (1, as it had none); the paths view then says LD1's line
/// takes those two blocks' coal (2 tasks, 10,000 t, 20 h at 500 t/h), the coal no longer open, and four coal tasks on no
/// path, the check refusing the run until they're on one. Undo puts it back.
#[test]
fn blocks_picked_are_added_to_a_path_and_the_paths_view_says_what_each_line_takes() {
    let mut s = session();
    let id = reach_case(&mut s);
    let view = zd_commands::builtin::schedule_paths(s.setups(), s.project(), id).unwrap();
    assert_eq!(view.lines.len(), 3);
    assert_eq!((view.lines[0].who.as_str(), view.lines[0].tasks, view.lines[0].quantity), ("EX1", 3, 30_000.0));
    assert!((view.lines[0].hours - 25.0).abs() <= 1e-9, "30,000 BCM at 1,200 an hour: {}", view.lines[0].hours);
    assert_eq!(view.lines[2].units, ["EX1", "EX2"], "the class row is both units'");
    assert_eq!(view.lines[2].tasks, 6);
    let coal = view.processes.iter().find(|p| p.process == "Coal dig").unwrap();
    assert!(coal.open && coal.gap == 0, "{coal:?}");
    let waste = view.processes.iter().find(|p| p.process == "Waste dig").unwrap();
    assert_eq!((waste.shared, waste.gap), (6, 0), "every waste block is on a line 1 and the class line 2");

    let r = s.run("schedule.add_to_path", json!({ "schedule": id, "unit": "LD1", "process": "Coal dig", "blocks": [["S1", "B2"], ["S1", "B3"]] })).unwrap();
    assert_eq!(r.messages[0], "Pit paths: LD1's line 1 for Coal dig is strip: S1; block: B2, B3, 2 blocks");
    let view = zd_commands::builtin::schedule_paths(s.setups(), s.project(), id).unwrap();
    let ld1 = view.lines.iter().find(|l| l.who == "LD1").unwrap();
    assert_eq!((ld1.tasks, ld1.quantity, ld1.hours), (2, 10_000.0, 20.0));
    let coal = view.processes.iter().find(|p| p.process == "Coal dig").unwrap();
    assert!(!coal.open && coal.gap == 4 && coal.gap_quantity == 20_000.0, "{coal:?}");
    let check = zd_commands::builtin::schedule_setup(s.project(), id).unwrap().check;
    let gap = check.iter().find(|l| l.said.contains("on no path")).expect("the gap said");
    assert!(gap.refuses, "{gap:?}");
    s.undo().unwrap();
    assert!(zd_commands::builtin::schedule_paths(s.setups(), s.project(), id).unwrap().processes.iter().find(|p| p.process == "Coal dig").unwrap().open);
}

/// Timing at the large mine's size (0125: 140,220 tasks): 100 strips of 350 blocks, two seams, 140,000 tasks. The run
/// writes one output; the Results view cuts it into months, quarters, years and the default reporting periods (shifts to
/// six months, days to two years) each time it's shown. Run with `--ignored --nocapture`, in release for the numbers.
#[test]
#[ignore]
fn timing_the_output_cut_into_periods_at_the_large_mine_s_size() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(100, 350, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    s.run("schedule.new", json!({ "name": "Big", "table": ids.table, "processes": ids.processes, "rates": ids.rates, "calendars": ids.calendars })).unwrap();
    let id = named(&s, "Big");
    s.run("schedule.set", json!({ "schedule": id, "parts": { "equipment": null } })).unwrap();
    let started = std::time::Instant::now();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let run_ms = started.elapsed().as_secs_f64() * 1000.0;
    let output = by_name(&s, "Big output");
    assert_eq!(output.rows(), 140_000);
    let started = std::time::Instant::now();
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().unwrap();
    let view_ms = started.elapsed().as_secs_f64() * 1000.0;
    let bytes = serde_json::to_string(&r).unwrap().len();
    let periods: Vec<String> = r.periods.iter().map(|p| format!("{} {}", p.labels.len(), p.what)).collect();
    for p in &r.periods {
        let w: f64 = p.done[0].iter().sum();
        assert!((w - 70_000.0 * 10_000.0).abs() <= TOLERANCE * w, "{}: {w}", p.what);
    }
    let clocks = match s.project().objects().find(|o| o.name == "Big output").unwrap().attributes.get("unit clocks") {
        Some(zd_core::AttrValue::Text(w)) => w.len(),
        _ => 0,
    };
    println!("140,000 tasks: run and output written {run_ms:.0} ms; Results view cut into {} in {view_ms:.0} ms, {:.1} MB as JSON; clocks kept in {clocks} bytes", periods.join(", "), bytes as f64 / 1e6);

    // Two reporting fields (S4), each carried by its process and cut by the same shares.
    let sum = json!({ "by": "sum" });
    s.run("table.fields", json!({ "table": ids.table, "fields": [{ "name": "Scheduled\\Coal\\tonnes", "rule": sum }, { "name": "Scheduled\\Waste\\volume", "rule": sum }] })).unwrap();
    let rows = vec![vec!["Scheduled\\Coal\\tonnes", "Coal dig", "Coal"], vec!["Scheduled\\Waste\\volume", "Waste dig", "Waste"]];
    s.run("table.set_rows", json!({ "table": reads(&s, id, "fields"), "columns": ["field", "process", "as"], "rows": rows })).unwrap();
    let started = std::time::Instant::now();
    let r = zd_commands::builtin::schedule_results(s.project(), id).unwrap().unwrap();
    let fields_ms = started.elapsed().as_secs_f64() * 1000.0;
    let bytes = serde_json::to_string(&r).unwrap().len();
    assert!(r.fields_said.iter().all(|w| w.contains("has changed since this run")), "{:?}", r.fields_said);
    for p in &r.periods {
        let coal: f64 = p.fields[0].iter().flatten().sum();
        assert!((coal - 70_000.0 * 5_000.0).abs() <= TOLERANCE * coal, "{}: {coal}", p.what);
    }
    println!("with two reporting fields: Results view {fields_ms:.0} ms, {:.1} MB as JSON", bytes as f64 / 1e6);
}

/// The solid a project names, by name.
fn solid_named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name && matches!(o.body, zd_core::Body::Solid(_))).unwrap().id
}

/// A line edited on the pit (0131, decisions 5 and 6) on the reach case: EX1's line 1 is `strip: S1`. S2 B1 put on and
/// S1 B3 taken off in one stroke goes in its add and leave out by key, the place as typed, and the line takes S1 B1, B2
/// and S2 B1 (3 tasks). Who may dig S1 B3 says EX1's line leaves it off by hand. Putting S1 B3 back and taking S2 B1 off
/// again clears both. The Paths table, made before the window, gets `add` and `leave out` before `advance`. One undo a
/// stroke.
#[test]
fn a_line_edited_on_the_pit_keeps_its_place_and_its_changes_by_hand() {
    let mut s = session();
    let id = reach_case(&mut s);
    let paths = reads(&s, id, "paths");
    let r = s.run("schedule.path_line_blocks", json!({ "schedule": id, "row": 1, "put_on": [["S2", "B1"]], "take_off": [["S1", "B3"]] })).unwrap();
    assert_eq!(r.messages[0], "Pit paths: EX1's line 1: 1 block put on, 1 block taken off; by hand now +1 −1");
    let t = table(&s, paths);
    let names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).filter(|n| *n != zd_core::INPUT_COLUMN).collect();
    assert_eq!(names, ["unit", "line", "process", "place", "add", "leave out", "advance"]);
    assert_eq!(words(&t, "place")[0], "strip: S1");
    assert_eq!((words(&t, "add")[0].as_str(), words(&t, "leave out")[0].as_str()), ("S2_B1 @ S2 › B1", "S1_B3 @ S1 › B3"));
    let view = zd_commands::builtin::schedule_paths(s.setups(), s.project(), id).unwrap();
    let ex1 = &view.lines[0];
    assert_eq!((ex1.tasks, ex1.added, ex1.left), (3, 1, 1), "{ex1:?}");
    let who = zd_commands::builtin::schedule_diggers(s.setups(), s.project(), id, solid_named(&s, "S1 B3")).unwrap().unwrap();
    assert!(who.iter().any(|d| d.unit == "EX1" && d.left_out && d.path_row == Some(1)), "{who:?}");
    let who = zd_commands::builtin::schedule_diggers(s.setups(), s.project(), id, solid_named(&s, "S2 B1")).unwrap().unwrap();
    assert!(who.iter().any(|d| d.unit == "EX1" && d.added && d.line == 1.0), "{who:?}");

    s.run("schedule.path_line_blocks", json!({ "schedule": id, "row": 1, "put_on": [["S1", "B3"]] })).unwrap();
    let r = s.run("schedule.path_line_blocks", json!({ "schedule": id, "row": 1, "take_off": [["S2", "B1"]] })).unwrap();
    assert!(r.messages[0].ends_with("by hand now +0 −0"), "{}", r.messages[0]);
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(words(&table(&s, paths), "leave out")[0], "S1_B3 @ S1 › B3", "one undo a stroke");
    let e = s.run("schedule.path_line_blocks", json!({ "schedule": id, "row": 1, "put_on": [["S9", "B1"]] })).unwrap_err().to_string();
    assert!(e.contains("has no block S9 › B1"), "{e}");
    let e = s.run("schedule.path_line_blocks", json!({ "schedule": id, "row": 9, "put_on": [["S1", "B1"]] })).unwrap_err().to_string();
    assert!(e.contains("paths have no row 9"), "{e}");
}

/// A pick made one line (0131, decision 7): five of the six blocks picked for LD1's coal, all but S1 B2, is the range
/// round them, `strip: S1, S2; block: B1-B3`, with S1 B2 left out; the line takes the five (5 tasks, 25,000 t).
#[test]
fn a_pick_is_one_line_the_range_round_it_with_the_rest_left_out() {
    let mut s = session();
    let id = reach_case(&mut s);
    let blocks = json!([["S1", "B1"], ["S1", "B3"], ["S2", "B1"], ["S2", "B2"], ["S2", "B3"]]);
    let r = s.run("schedule.add_to_path", json!({ "schedule": id, "unit": "LD1", "process": "Coal dig", "blocks": blocks })).unwrap();
    assert_eq!(r.messages[0], "Pit paths: LD1's line 1 for Coal dig is strip: S1, S2; block: B1-B3, 1 inside it left out, 5 blocks");
    let view = zd_commands::builtin::schedule_paths(s.setups(), s.project(), id).unwrap();
    let ld1 = view.lines.iter().find(|l| l.who == "LD1").unwrap();
    assert_eq!((ld1.tasks, ld1.quantity, ld1.left), (5, 25_000.0, 1));
    assert_eq!(ld1.leave_out, ["S1_B2 @ S1 › B2"]);
}

/// Quick edits (0131, decision 14) on the reach case. The class line 2 (everywhere) split per strip is `strip: S1` on line
/// 2 and `strip: S2` on line 3; EX1's line 1 keeps one strip already and is refused. EX1's path copied to LD1 comes after
/// LD1's last line (it has none: line 1). Written `strip: S2, S1`, a split goes S2 first.
#[test]
fn a_line_split_per_strip_and_a_path_copied() {
    let mut s = session();
    let id = reach_case(&mut s);
    let paths = reads(&s, id, "paths");
    let r = s.run("schedule.split_path_line", json!({ "schedule": id, "row": 3 })).unwrap();
    assert_eq!(r.messages[0], "Pit paths: PC's line 2 split into 2 lines, a strip each (S1, S2), lines 2 to 3");
    let t = table(&s, paths);
    assert_eq!(words(&t, "place"), ["strip: S1", "strip: S2", "strip: S1", "strip: S2"]);
    assert_eq!(numbers(&t, "line"), [1.0, 1.0, 2.0, 3.0]);
    let e = s.run("schedule.split_path_line", json!({ "schedule": id, "row": 1 })).unwrap_err().to_string();
    assert!(e.contains("EX1's line 1 keeps one strip already, S1"), "{e}");
    let r = s.run("schedule.copy_path", json!({ "schedule": id, "from": "EX1", "to": "LD1" })).unwrap();
    assert_eq!(r.messages[0], "Pit paths: EX1's path copied to LD1: 1 row from line 1");
    assert_eq!(words(&table(&s, paths), "unit").last().unwrap(), "LD1");

    s.undo().unwrap();
    s.undo().unwrap();
    let rows = json!([["EX1", "1", "Waste dig", "strip: S1", ""], ["EX2", "1", "Waste dig", "strip: S2", ""], ["PC", "2", "Waste dig", "strip: S2, S1", ""]]);
    s.run("table.set_rows", json!({ "table": paths, "columns": ["unit", "line", "process", "place", "advance"], "rows": rows })).unwrap();
    s.run("schedule.split_path_line", json!({ "schedule": id, "row": 3 })).unwrap();
    assert_eq!(&words(&table(&s, paths), "place")[2..], ["strip: S2", "strip: S1"]);

    // A line that stays in its groups (0133): each line it's split into stays and is labelled as it was, and so is a
    // copy. Its note stays with the first of them.
    let columns = ["unit", "line", "process", "place", "group", "stay", "label", "note"];
    s.run("table.set_rows", json!({ "table": paths, "columns": ["unit", "line", "process", "place", "advance", "group", "stay", "label", "note"], "rows": [["PC", "1", "Waste dig", "strip: S1, S2", "", "Block", "48 h", "Main", "North first"]] })).unwrap();
    s.run("schedule.split_path_line", json!({ "schedule": id, "row": 1 })).unwrap();
    s.run("schedule.copy_path", json!({ "schedule": id, "from": "PC", "to": "EX1" })).unwrap();
    let t = table(&s, paths);
    let row = |r: usize| columns.map(|c| if c == "line" { String::new() } else { words(&t, c)[r].clone() });
    let hand = |unit: &str, strip: &str, note: &str| [unit, "", "Waste dig", strip, "Block", "48 h", "Main", note].map(String::from);
    let first = "North first";
    assert_eq!((0..4).map(row).collect::<Vec<_>>(), [hand("PC", "strip: S1", first), hand("PC", "strip: S2", ""), hand("EX1", "strip: S1", first), hand("EX1", "strip: S2", "")]);
}

/// A line saved as a range (0131, decision 8): EX1's line 1 saved as North puts North on the scheduled table and the line
/// names it by id, read back by name; the line takes what it did (S1's three blocks). A name taken is refused.
#[test]
fn a_line_saved_as_a_named_range_names_it() {
    let mut s = session();
    let id = reach_case(&mut s);
    let r = s.run("schedule.save_path_range", json!({ "schedule": id, "row": 1, "name": "North" })).unwrap();
    assert!(r.messages[0].starts_with("Pit paths: EX1's line 1 names North now, saved on "), "{}", r.messages[0]);
    assert!(r.messages[0].ends_with(": strip: S1, 3 leaves"), "{}", r.messages[0]);
    let view = zd_commands::builtin::schedule_paths(s.setups(), s.project(), id).unwrap();
    assert_eq!((view.lines[0].place_said.as_str(), view.lines[0].tasks), ("range: North", 3));
    assert!(view.lines[0].place.starts_with("range: ") && view.lines[0].place != "range: North", "kept by id");
    let e = s.run("schedule.save_path_range", json!({ "schedule": id, "row": 2, "name": "north" })).unwrap_err().to_string();
    assert!(e.contains("has a range north already"), "{e}");
}

/// A unit's path on the pit (0131, decision 10): EX1 digs S1's three blocks on line 1, then S2's on line 2 (the class
/// line), so its solids show 1 to 6 in that order, rows 1 then 3.
#[test]
fn a_unit_s_path_is_numbered_on_the_solids_in_its_order() {
    let mut s = session();
    let id = reach_case(&mut s);
    let v = zd_commands::builtin::schedule_path_order(s.setups(), s.project(), id, "EX1").unwrap();
    let names: Vec<String> = v.ids.iter().map(|i| s.project().objects().find(|o| o.id.to_string() == *i).unwrap().name.clone()).collect();
    assert_eq!(names, ["S1 B1", "S1 B2", "S1 B3", "S2 B1", "S2 B2", "S2 B3"]);
    assert_eq!(v.order, [1, 2, 3, 4, 5, 6]);
    assert_eq!(v.row, [Some(1), Some(1), Some(1), Some(3), Some(3), Some(3)]);
    assert_eq!(v.said, "EX1's path: 6 tasks on 2 lines; 6 solids shown");
    // The route runs over each solid's top middle: S1 B1 is x 0-100, y 0-50, up to RL 10; S2 B3 x 200-300, y 50-100.
    assert_eq!((v.at[0], v.at[5]), ([50.0, 25.0, 10.0], [250.0, 75.0, 10.0]));
    assert!(zd_commands::builtin::schedule_path_order(s.setups(), s.project(), id, "EX9").unwrap_err().contains("has no unit EX9"));
}

/// Who takes what on the pit (0131, S6c, decision 10), against the paths worked out by hand: for Waste dig, EX1's line 1
/// keeps S1 and the class line (PC, line 2) keeps all six for EX1 and EX2, so every block is shared by both, none on no
/// path, the first choice listed first: EX1 on S1, EX2 on S2. Coal dig no paths row names, so it's open: LD1, the only unit with a coal rate, takes all six. Each solid
/// carries its words and its top middle. A process the schedule hasn't is refused by name.
#[test]
fn the_pit_by_who_takes_what_shares_and_open_processes() {
    let mut s = session();
    let id = reach_case(&mut s);
    let waste = zd_commands::builtin::schedule_path_map(s.setups(), s.project(), id, None).unwrap();
    assert_eq!((waste.process.as_str(), waste.open), ("Waste dig", false));
    assert_eq!(waste.units, ["EX1", "EX2", "LD1"]);
    assert_eq!(waste.ids.len(), 6);
    assert!(waste.task.iter().all(|&t| t));
    // First choice first: EX1 on S1 (its line 1, EX2's line 2), EX2 on S2.
    let name = |i: &String| s.project().objects().find(|o| o.id.to_string() == *i).unwrap().name.clone();
    for (i, t) in waste.ids.iter().zip(&waste.takers) {
        assert_eq!(t, if name(i).starts_with("S1") { &[0, 1] } else { &[1, 0] }, "{}", name(i));
    }
    assert_eq!(waste.said, "Waste dig: 6 solids with a task; 6 shared, 0 on no path");
    let k = waste.ids.iter().position(|i| s.project().objects().find(|o| o.id.to_string() == *i).unwrap().name == "S2 B3").unwrap();
    assert_eq!((&waste.words[k][..], waste.to_block), (&["S2".to_string(), "B3".into(), "U".into()][..], 2));
    assert_eq!(waste.at[k], [250.0, 75.0, 10.0]);
    let coal = zd_commands::builtin::schedule_path_map(s.setups(), s.project(), id, Some("coal DIG")).unwrap();
    assert_eq!((coal.process.as_str(), coal.open), ("Coal dig", true));
    assert!(coal.takers.iter().all(|t| t == &[2]), "{:?}", coal.takers);
    assert!(coal.said.contains("open to every unit with a rate"), "{}", coal.said);
    let e = zd_commands::builtin::schedule_path_map(s.setups(), s.project(), id, Some("Haul")).unwrap_err();
    assert!(e.contains("has no process Haul"), "{e}");
}

/// A scenario and its parts by name (0130, S7): the case worked out by hand, scenario Base run, then Wet copied from it.
/// Base found by its name in any case; its rates by `rates` or `Rates`, its reporting periods by their words, its output
/// by `output`; a part it hasn't, a scenario there isn't and a run not made yet each said. The output cut into months by
/// name holds the months the Results tab has (35,000 and 65,000 m3 of waste; EX1 35 h in January). A table script reads
/// `Base › Output schedule` by the scenario's name and the part's, and the AI script brief lists every scenario's tables
/// so, not by the names the engine gave them.
#[test]
fn a_scenario_s_parts_and_its_output_are_found_by_name() {
    use zd_commands::builtin::{BriefFor, ScriptKind, brief, named_periods, named_scenario, named_scenarios, part_named, scenario_named, scenario_table_names};
    let mut s = session();
    let reserves = import(&mut s, "Reserves", &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0));
    s.run("table.levels", json!({ "table": reserves, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    s.run("schedule.new", json!({ "name": "Base", "table": reserves, "start": "2027-01-30" })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    let view = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    let part = |p: &str| view.tables.iter().find(|t| t.part == p).unwrap().id;
    let write = |s: &mut Session, table: ObjectId, columns: &[&str], rows: Vec<Vec<&str>>| {
        s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
    };
    write(&mut s, part("processes"), &["process", "order", "digs", "field", "by", "on"], vec![vec!["Waste dig", "1", "yes", "Scheduled\\Waste\\volume", "", ""], vec!["Coal dig", "2", "yes", "Scheduled\\Coal\\tonnes", "", ""]]);
    write(&mut s, part("equipment"), &["unit", "class", "calendar", "arrives", "leaves", "count"], vec![vec!["EX1", "", "Site", "", "", ""], vec!["LD1", "", "Site", "", "", ""]]);
    write(&mut s, part("rates"), &["unit", "process", "where", "rate"], vec![vec!["EX1", "Waste dig", "", "1000"], vec!["LD1", "Coal dig", "", "500"]]);
    write(&mut s, part("calendars"), &["calendar", "from", "hours", "availability", "utilisation", "count", "note"], vec![vec!["Site", "2027-01-30", "17.5", "", "", "", ""]]);

    // Not run yet: no output, and said so.
    let base = named_scenario(s.project(), "base", true).unwrap();
    assert_eq!((base.id, base.output.is_none(), base.ready), (id, true, Some(true)), "{:?}", base.check);
    assert!(part_named(s.project(), "Base", "output").unwrap_err().contains("Base has no output schedule yet: run it"));
    assert!(named_periods(s.project(), "Base", "month").unwrap_err().contains("run it"));
    let parts: Vec<(&str, bool)> = base.parts.iter().map(|p| (p.part.as_str(), p.owned)).collect();
    assert_eq!(parts[0], ("table", false), "the deposit first, an input");
    assert!(parts.contains(&("calendars", false)) && parts.contains(&("rates", true)) && parts.contains(&("periods", true)), "{parts:?}");
    assert_eq!(base.parts.iter().find(|p| p.part == "rates").unwrap().words, "Rates");

    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();

    // Parts by their key or the app's words, any case.
    let (o, t, key) = part_named(s.project(), "BASE", "Rates").unwrap();
    assert_eq!((key, t.rows(), o.id), ("rates", 2, part("rates")));
    assert_eq!(part_named(s.project(), "Base", "rates").unwrap().0.id, part("rates"));
    assert_eq!(part_named(s.project(), "Base", "Reporting periods").unwrap().2, "periods");
    assert_eq!(part_named(s.project(), "Base", "deposit").unwrap().0.id, reserves);
    let (output, rows, _) = part_named(s.project(), "Base", "Output schedule").unwrap();
    assert_eq!(rows.rows(), 20, "a row a unit on a task");
    assert_eq!(part_named(s.project(), "base", "output").unwrap().0.id, output.id);
    assert!(part_named(s.project(), "Base", "haulage").unwrap_err().starts_with("Base has no part haulage: its parts are Deposit, Dumps, Starting surface"));
    assert_eq!(scenario_named(s.project(), "Dry").unwrap_err(), "the project has no scenario named Dry: it has Base, Wet");
    assert!(part_named(s.project(), "Wet", "output").unwrap_err().contains("Wet has no output schedule yet"), "a copy isn't run");
    let wet_rates = part_named(s.project(), "Wet", "rates").unwrap().0.id;
    assert_ne!(wet_rates, part("rates"), "Wet's rates are its own");

    let all = named_scenarios(s.project());
    assert_eq!(all.iter().map(|v| (v.name.as_str(), v.output.as_ref().map(|o| o.rows))).collect::<Vec<_>>(), [("Base", Some(20)), ("Wet", None)]);
    assert!(all.iter().all(|v| v.ready.is_none() && v.check.is_empty()), "a list runs no check");

    // The output cut into periods by name, as the Results tab has them.
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6;
    let months = named_periods(s.project(), "Base", "by Month").unwrap();
    assert_eq!((months.what.as_str(), months.labels.clone()), ("by month", vec!["2027-01".to_string(), "2027-02".to_string()]));
    let waste = &months.processes["Waste dig"];
    assert!(waste.unit == "m3" && near(waste.values[0], 35_000.0) && near(waste.values[1], 65_000.0), "{waste:?}");
    assert!(near(months.processes["Coal dig"].values[1], 37_500.0));
    assert!(near(months.worked["EX1"][0], 35.0) && near(months.operating["EX1"][1], 85.0));
    assert_eq!(months.dug, [2, 8]);
    assert_eq!(named_periods(s.project(), "Base", "years").unwrap().dug, [10]);
    assert_eq!(named_periods(s.project(), "Base", "daily").unwrap().labels[0], "2027-01-30");
    assert!(named_periods(s.project(), "Base", "fortnight").unwrap_err().contains("say shift, day, week, month, quarter or year"));
    assert_eq!(named_periods(s.project(), "Base", "shift").unwrap_err(), "Base isn't reported by shift: tick it in its reporting periods");

    // Each scenario's own tables and output named by the scenario and the part.
    let names: Vec<String> = scenario_table_names(s.project()).into_iter().map(|(n, _)| n).collect();
    assert!(names.contains(&"Base › Rates".to_string()) && names.contains(&"Base › Output schedule".to_string()) && names.contains(&"Wet › Rates".to_string()), "{names:?}");
    assert!(!names.contains(&"Wet › Output schedule".to_string()) && !names.iter().any(|n| n.ends_with("Calendars")), "inputs aren't a scenario's own");

    // A table script reads Base's output by those words: waste by month, 100,000 m3 in all.
    let script = "def run(t):\n    o = table(\"Base › Output schedule\")\n    return o.where(Process=\"Waste dig\").group([\"Unit\"])\n";
    let ran = s.run("table.script", json!({ "table": reserves, "source": script, "name": "Waste by unit" })).unwrap();
    let made = table(&s, created(&ran)[0]);
    assert_eq!(words(&made, "Unit"), ["EX1"]);
    assert!(near(numbers(&made, "Done\\Waste dig")[0], 100_000.0) && near(numbers(&made, "Hours")[0], 100.0), "{:?}", made.columns.iter().map(|c| &c.name).collect::<Vec<_>>());

    // The AI script brief: a table script's other tables by the scenario's words, not the engine's names; a part's own
    // brief says whose part it is.
    let b = brief(s.project(), &BriefFor { kind: Some(ScriptKind::Table), table: Some(reserves), ..BriefFor::default() }).unwrap();
    let others = b.lines().find(|l| l.starts_with("Other tables")).unwrap();
    assert!(others.contains("`Reserves`") && !others.contains("Base"), "{others}");
    let scenario_line = b.lines().find(|l| l.starts_with("Each scenario's tables")).unwrap();
    assert!(scenario_line.contains("`Base › Output schedule`") && scenario_line.contains("`Wet › Rates`") && scenario_line.contains("`Start hour`"), "{scenario_line}");
    let b = brief(s.project(), &BriefFor { kind: Some(ScriptKind::Calculated), table: Some(wet_rates), ..BriefFor::default() }).unwrap();
    assert!(b.contains("The table `Wet › Rates`, a part of the scenario `Wet` (`table(\"Wet › Rates\")` in a table script): 2 rows."), "{}", b.lines().find(|l| l.starts_with("The table")).unwrap_or_default());
}

/// Every view of a schedule from what the session keeps, against the same view made afresh.
fn kept_as_fresh(s: &Session, id: ObjectId, after: &str) {
    use zd_commands::builtin::{SetupCache, schedule_path_map, schedule_path_order, schedule_paths, schedule_reach, schedule_release, schedule_release_why, schedule_rule_reach, schedule_setup_logged};
    // The release logic with its lists, all but how long it took.
    let released = |held: &SetupCache, off: &[usize]| schedule_release(held, s.project(), id, off, None).map(|v| json!([v.ids, v.leaf, v.leaf_from, v.step, v.process, v.released, v.lines, v.made, v.needed]));
    let first = s.project().objects().find(|o| matches!(o.body, Body::Solid(_))).unwrap().id;
    let views = |held: &SetupCache| -> Vec<Result<serde_json::Value, String>> {
        let json = |v: Result<serde_json::Value, serde_json::Error>| v.unwrap();
        vec![
            schedule_setup_logged(held, s.project(), s.log(), id).map(|v| json(serde_json::to_value(v))),
            schedule_paths(held, s.project(), id).map(|v| json(serde_json::to_value(v))),
            schedule_path_map(held, s.project(), id, None).map(|v| json(serde_json::to_value(v))),
            schedule_path_order(held, s.project(), id, "EX1").map(|v| json(serde_json::to_value(v))),
            schedule_reach(held, s.project(), id, None, Some(1), None).map(|v| json(serde_json::to_value(v))),
            schedule_rule_reach(held, s.project(), id, 2).map(|v| json(serde_json::to_value(v))),
            released(held, &[]),
            released(held, &[0]),
            schedule_release_why(held, s.project(), id, first, &[0]).map(|v| json(serde_json::to_value(v))),
        ]
    };
    // Twice from what's kept: once as it's made or found, once found again.
    let fresh: Vec<_> = (0..9).map(|k| views(&SetupCache::default())[k].clone()).collect();
    assert_eq!(views(s.setups()), fresh, "after {after}");
    assert_eq!(views(s.setups()), fresh, "asked again after {after}");
}

/// What a session keeps of a schedule's check never outlives what it was made from: on a pit whose setup reads a polygon
/// (Area North), a lag from a parameter table and a rate from a calculated column with a lookup, every view from what's
/// kept is the view made afresh, after each kind of change a check reads. An edit to the paths, undone or not, makes the
/// tasks no second time; one to anything else a check reads does. A revision number that comes round again (an edit
/// undone, then another made) isn't taken for the first. A run records the same inputs whether it found the setup kept
/// or made it.
#[test]
fn a_setup_kept_is_the_setup_made_afresh_whatever_changes() {
    let mut s = session();
    let table = import(&mut s, "Reserves", &reserves_csv(4, 3, &["U"], 10_000.0, 5_000.0));
    s.run("table.levels", json!({ "table": table, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    s.run("parameters.save", json!({ "name": "Dig rates", "csv": "when Strip,bcm_per_hour\nS1-S2,1000\nS3-S4,500\n" })).unwrap();
    s.run("parameters.save", json!({ "name": "Area settings", "csv": "when Area,lag_days (days)\nNorth,2\nSouth,4\n" })).unwrap();
    let dig = "def formula(row):\n    row.dig = lookup(\"Dig rates\", \"bcm_per_hour\", strip=row.Strip)\n";
    s.run("table.calculate", json!({ "table": table, "column": { "name": "dig", "unit": "BCM/h", "script": dig, "rule": { "by": "same", "total": "largest" } } })).unwrap();
    for i in 1..=4 {
        for j in 1..=3 {
            let (x, y) = (100.0 * (j - 1) as f64, 50.0 * (i - 1) as f64);
            leaf_solid(&mut s, &format!("S{i}"), &format!("B{j}"), (x, x + 100.0), (y, y + 50.0));
        }
    }
    s.run("string.create", json!({ "name": "Pit A north", "layer": "areas", "closed": true, "points": [[-10.0, -10.0, 0.0], [310.0, -10.0, 0.0], [310.0, 100.0, 0.0], [-10.0, 100.0, 0.0]] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nWaste dig,Scheduled\\Waste\\volume,1,yes\nCoal dig,Scheduled\\Coal\\tonnes,2,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,where,rate\nEX1,Waste dig,,dig\nEX2,Waste dig,,900\nLD1,Coal dig,,500\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let equipment = import(&mut s, "Equipment", "unit,class,calendar\nEX1,PC,Site\nEX2,PC,Site\nLD1,,Site\n");
    let groups = import(&mut s, "Groups", "grouping,group,how,value\nArea,North,inside,Pit A north\nArea,South,range,\n");
    let deps = import(&mut s, "Dependencies", "rule,within,lag\nprocess order,,\nalong the strip,,\nacross strips,Area,Area settings › lag_days\n");
    let paths = import(&mut s, "Paths", "unit,line,process,place\nEX1,1,Waste dig,strip: S1\nEX2,1,Waste dig,strip: S2\nEX1,2,Waste dig,\n");
    s.run("schedule.new", json!({ "name": "Kept", "table": table, "processes": processes, "rates": rates, "calendars": calendars, "equipment": equipment, "groups": groups, "dependencies": deps, "paths": paths })).unwrap();
    let id = named(&s, "Kept");
    let (table, rates, deps) = (reads(&s, id, "table"), reads(&s, id, "rates"), reads(&s, id, "dependencies"));
    let (paths, groups) = (reads(&s, id, "paths"), reads(&s, id, "groups"));
    assert!(zd_commands::builtin::schedule_setup(s.project(), id).unwrap().ready, "{:?}", zd_commands::builtin::schedule_setup(s.project(), id).unwrap().check);

    // The first run makes the tasks, the second finds them: both record what they read, formulas' lookups too.
    let read = |r: &RunRecord| r.inputs.iter().map(|o| o.id).collect::<std::collections::BTreeSet<_>>();
    let first = s.run("schedule.run", json!({ "schedule": id })).unwrap();
    assert_eq!(s.setups().made(), 1);
    assert!(read(&first).contains(&named(&s, "Dig rates")), "a lookup's table is an input");
    let second = s.run("schedule.run", json!({ "schedule": id })).unwrap();
    assert_eq!(s.setups().made(), 1, "found, not made again");
    assert!(read(&second).is_superset(&read(&first)));
    kept_as_fresh(&s, id, "two runs");
    assert_eq!(s.setups().made(), 1, "a run writes nothing the check reads");

    let path_rows = |place: &str| json!({ "table": paths, "columns": ["unit", "line", "process", "place"], "rows": [["EX2", "1", "Waste dig", place], ["EX1", "1", "Waste dig", ""]] });
    s.run("table.set_rows", path_rows("strip: S3")).unwrap();
    kept_as_fresh(&s, id, "an edit to the paths");
    s.undo().unwrap();
    kept_as_fresh(&s, id, "that edit undone");
    // The same revision number as the edit undone, with other rows in it.
    s.run("table.set_rows", path_rows("strip: S4")).unwrap();
    kept_as_fresh(&s, id, "another edit at the revision undone");
    s.run("table.set_rows", path_rows("strp: 9")).unwrap();
    kept_as_fresh(&s, id, "a place that names no column");
    s.undo().unwrap();
    kept_as_fresh(&s, id, "it undone");
    // The same for a path in groups that stays, picks by a value or by the nearest block, and goes by a sort (0133).
    let staying = |order: &str, pick: &str| json!({ "schedule": id, "unit": "EX1", "lines": [{ "process": "Waste dig", "order": order, "group": "strip", "stay": "yes", "pick": pick, "label": "Main" }] });
    s.run("schedule.set_path", staying("", "lowest Scheduled\\Coal\\tonnes")).unwrap();
    kept_as_fresh(&s, id, "a path that stays and picks the lowest");
    s.run("schedule.set_path", staying("", "nearest")).unwrap();
    kept_as_fresh(&s, id, "one that picks the nearest");
    s.run("schedule.save_sort", json!({ "schedule": id, "name": "Back", "by": "strip down" })).unwrap();
    s.run("schedule.set_path", staying("Back", "")).unwrap();
    kept_as_fresh(&s, id, "one that goes by a sort");
    s.run("schedule.save_sort", json!({ "schedule": id, "name": "Back", "by": "block, strip down" })).unwrap();
    kept_as_fresh(&s, id, "that sort changed");
    s.undo().unwrap();
    kept_as_fresh(&s, id, "it undone");
    assert_eq!(s.setups().made(), 1, "no edit to the paths or their sorts makes the tasks again");

    // Everything else a check reads, a change at a time. Each makes the tasks again.
    let polygon = named(&s, "Pit A north");
    let block = named(&s, "S3 B1");
    let changes: Vec<(&str, &str, serde_json::Value)> = vec![
        ("a rate", "table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "where", "rate"], "rows": [["EX1", "Waste dig", "", "dig"], ["EX2", "Waste dig", "strip: S1-S3", "700"], ["LD1", "Coal dig", "", "500"]] })),
        ("the lookup a calculated column reads", "parameters.save", json!({ "name": "Dig rates", "table": named(&s, "Dig rates"), "csv": "when Strip,bcm_per_hour\nS1-S2,1100\nS3-S4,450\n" })),
        ("the lag's parameter table", "parameters.save", json!({ "name": "Area settings", "table": named(&s, "Area settings"), "csv": "when Area,lag_days (days)\nNorth,1\nSouth,9\n" })),
        ("the calculated column's formula", "table.calculate", json!({ "table": table, "column": { "name": "dig", "unit": "BCM/h", "script": dig.replace("row.dig = ", "row.dig = 2 * "), "rule": { "by": "same", "total": "largest" } } })),
        ("a dependency", "table.set_rows", json!({ "table": deps, "columns": ["rule", "within", "lag"], "rows": [["process order", "", ""], ["across strips", "Area", "Area settings › lag_days"]] })),
        ("a set of dependencies used", "schedule.save_set", json!({ "schedule": id, "name": "Usual", "pits": "Area: North" })),
        ("a shared name", "schedule.save_name", json!({ "schedule": id, "name": "Top seam", "places": ["seam: U"] })),
        ("the polygon renamed, so the groups name nothing", "object.rename", json!({ "object": polygon, "name": "Pit A south" })),
        ("the groups", "table.set_rows", json!({ "table": groups, "columns": ["grouping", "group", "how", "value"], "rows": [["Area", "North", "inside", "Pit A south"], ["Area", "South", "range", ""]] })),
        ("a block moved out of the polygon's side", "object.transform", json!({ "objects": [named(&s, "S2 B1")], "transform": { "kind": "move", "by": [0.0, 500.0, 0.0] } })),
    ];
    for (what, command, params) in changes {
        let made = s.setups().made();
        s.run(command, params).unwrap_or_else(|e| panic!("{what}: {e}"));
        kept_as_fresh(&s, id, what);
        assert!(s.setups().made() > made, "{what} makes the tasks again");
        s.undo().unwrap();
        kept_as_fresh(&s, id, &format!("{what}, undone"));
        s.redo().unwrap();
        kept_as_fresh(&s, id, &format!("{what}, done again"));
    }

    // Solids are read for the pit's views: one renamed to another block's words, then gone.
    s.run("object.set_attributes", json!({ "cells": [{ "object": block, "attribute": "Block", "value": "B9" }] })).unwrap();
    kept_as_fresh(&s, id, "a solid off its leaf");
    s.run("object.delete", json!({ "object": block })).unwrap();
    kept_as_fresh(&s, id, "a solid deleted");
}

/// A calendars and a downtime table open plain (decision 0147): known by the schedule that reads them, or by their
/// columns when none does. The rows are the table's as written, and a downtime row may be for any calendar, class or unit
/// of the schedules that read it. A reserves table, a schedule's own part and any other CSV aren't plain.
#[test]
fn a_calendars_or_downtime_table_is_plain_and_any_other_is_not() {
    use zd_commands::builtin::{plain_table, tables_list};
    let mut s = session();
    let csv = |s: &mut Session, name: &str, csv: &str| created(&s.run("table.import", json!({ "name": name, "csv": csv })).unwrap())[0];
    let dug = csv(&mut s, "Dug", "block,coal\nB1,100\nB2,200\n");
    let roster = csv(&mut s, "Roster", "calendar,from,hours,availability\nSite,2027-01-01,24,85\nTrucks,2027-01-01,20,80\n");
    let lost = csv(&mut s, "Days lost", "who,from,to,hours,reason\nSite,2027-04-02,2027-04-05,,Easter\n");
    let units = csv(&mut s, "Units", "unit,class,calendar\nEX1,Digger,Site\nEX2,Digger,Site\n");
    let part = |s: &Session, id| plain_table(s.project(), id).map(|p| p.table.part);
    // No schedule yet: by their columns, with nobody to name.
    assert_eq!((part(&s, roster).as_deref(), part(&s, lost).as_deref()), (Some("calendars"), Some("downtime")));
    assert_eq!((part(&s, dug), part(&s, units)), (None, None));
    assert!(plain_table(s.project(), lost).unwrap().who.is_empty());

    s.run("schedule.new", json!({ "name": "Base", "table": dug, "equipment": units, "calendars": roster, "downtime": lost })).unwrap();
    let days = plain_table(s.project(), lost).unwrap();
    assert_eq!(days.who, ["Site", "Trucks", "Digger", "EX1", "EX2"], "calendars, then classes, then units, each once");
    assert_eq!(days.readers.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Base"]);
    assert_eq!(days.table.rows, [["Site", "2027-04-02", "2027-04-05", "", "Easter"]]);
    assert!(days.table.own_rows);
    assert_eq!(part(&s, dug), None, "the table it digs is never plain");
    let list: Vec<(String, Option<&str>)> = tables_list(s.project(), s.log()).into_iter().map(|t| (t.name, t.plain)).collect();
    assert_eq!(list, [("Dug".to_string(), None), ("Roster".to_string(), Some("calendars")), ("Days lost".to_string(), Some("downtime"))]);
}
