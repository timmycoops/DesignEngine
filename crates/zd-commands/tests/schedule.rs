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
    assert_eq!(created(&r).len(), 5, "the event log, three period tables and the table by leaf");
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("Base: 20 tasks on 2 units, 2027-01-30 00:00 to 2027-02-05 20:34"), "{said}");
    // 120 operating hours at 17.5 a day (all rostered hours operate here); each unit worked 100 of them.
    assert!(said.contains("EX1: 120 h rostered, 0 lost to downtime, 120 available, 120 operating, 100 worked (83 % of operating)"), "{said}");
    assert!(said.contains("31 links: 10 process order, 5 down the stack, 16 along the strip"), "{said}");
    assert!(said.contains("Waste dig: 100,000 m3 from Scheduled\\Waste\\volume, equal to the table's total"), "{said}");
    assert!(said.contains("Coal dig: 50,000 t from Scheduled\\Coal\\tonnes, equal to the table's total"), "{said}");

    let log = by_name(&s, "Base events");
    assert_eq!(log.rows(), 20);
    assert_eq!(words(&log, "Block")[..4], ["B1", "B2", "B1", "B1"]);
    assert_eq!(words(&log, "Finish").last().unwrap(), "2027-02-05 20:34");

    let months = by_name(&s, "Base by month");
    assert_eq!(words(&months, "Period"), vec!["2027-01", "2027-02"]);
    let waste = numbers(&months, "Done\\Waste dig");
    let coal = numbers(&months, "Done\\Coal dig");
    assert!((waste[0] - 35_000.0).abs() < 1e-6 && (waste[1] - 65_000.0).abs() < 1e-6, "{waste:?}");
    assert!((coal[0] - 12_500.0).abs() < 1e-6 && (coal[1] - 37_500.0).abs() < 1e-6, "{coal:?}");
    for kind in ["by month", "by quarter", "by year"] {
        let t = by_name(&s, &format!("Base {kind}"));
        let w: f64 = numbers(&t, "Done\\Waste dig").iter().sum();
        let c: f64 = numbers(&t, "Done\\Coal dig").iter().sum();
        assert!((w - 100_000.0).abs() <= TOLERANCE * 100_000.0 && (c - 50_000.0).abs() <= TOLERANCE * 50_000.0, "{kind}: {w} BCM, {c} t");
    }
    // The reserves table is only read.
    assert_eq!(s.project().object(ids.table).unwrap().revision, before);

    // Each period table carries a bar chart a process for Analyse.
    let months = by_name(&s, "Base by month");
    assert_eq!(months.charts.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Waste dig", "Coal dig"]);
}

/// Colour by period (S2): the by-leaf table matched to block solids as the view matches any table's, by the solids'
/// level attributes. January is the first 35 hours: B1 U (done 20 h) and B2 U (30 h) are month 1; B1 L (40 h) and B5 L
/// (120 h) month 2. By block, a block is its last leaf's: B1 (L at 40 h) and B2 (L at 50 h) are month 2, U and L alike.
#[test]
fn the_blocks_are_coloured_by_the_month_they_were_dug() {
    use zd_core::{AttrValue, Attributes};
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    // S1's names for the rates and calendars tables still read.
    s.run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "fleet": ids.rates, "calendar": ids.calendars, "name": "Base" })).unwrap();
    let leaf = s.project().objects().find(|o| o.name == "Base by leaf").unwrap().clone();
    let Body::Table(t) = &leaf.body else { panic!("not a table") };
    assert_eq!(leaf.attributes.get("schedule"), Some(&AttrValue::Text("Base".into())), "each table says its schedule");
    assert_eq!(leaf.attributes.get("schedule table"), Some(&AttrValue::Text("by leaf".into())));
    let solid = |block: &str, seam: &str| {
        let mut a = Attributes::new();
        a.insert("strip".into(), AttrValue::Text("S1".into()));
        a.insert("block".into(), AttrValue::Text(block.into()));
        a.insert("seam".into(), AttrValue::Text(seam.into()));
        a
    };
    let solids = [solid("B1", "U"), solid("B2", "U"), solid("B1", "L"), solid("B5", "L"), solid("B9", "U")];
    let ids: Vec<ObjectId> = solids.iter().map(|_| ObjectId::new()).collect();
    let by_leaf = zd_commands::reserves_view::values_by_solid(t, &leaf.attributes, "Month number", false, ids.iter().copied().zip(solids.iter()));
    let months: Vec<f64> = by_leaf.iter().map(|(_, v)| *v).collect();
    assert_eq!(months, [1.0, 1.0, 2.0, 2.0], "B9 isn't in the schedule, so it isn't coloured");
    let by_block = zd_commands::reserves_view::values_by_solid(t, &leaf.attributes, "Month number", true, ids.iter().copied().zip(solids.iter()));
    assert_eq!(by_block.iter().map(|(_, v)| *v).collect::<Vec<_>>(), [2.0, 2.0, 2.0, 2.0], "B1 and B2 each finish with their L in February");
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
    let rates = import(&mut s, "Big fleet", "unit,process,where,rate,priority\nEX3,Waste dig,seam: U,1500,1\nPC5500,Waste dig,seam: M; strip: S1,1800,1\nPC5500,Waste dig,,1800,2\nEX3,Waste dig,,1500,2\nLoader,Coal dig,,900,1\n");
    let calendars = import(&mut s, "Calendars", "from,hours,availability,utilisation\n2027-01-30,22,88,85\n2028-01-01,22,90,86\n");
    let downtime = import(&mut s, "Downtime", "who,from,to,hours,reason\nPC5500,2027-12-24,2027-12-27,,Christmas\nLoader,2027-02-01,2027-02-28,6,Wet\n");
    let started = std::time::Instant::now();
    let r = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "rates": rates, "equipment": equipment, "calendars": calendars, "downtime": downtime, "name": "Pit" }))
        .unwrap();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    println!("{said}\nwhole command, tables written: {ms:.0} ms");
    assert!(said.contains("Pit: 6,000 tasks on 5 units"), "{said}");
    assert!(said.contains("equal to the table's total"), "{said}");
    let log = by_name(&s, "Pit events");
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
    let rates = import(&mut s, "Rates", "unit,process,where,rate,priority\nEX1,Waste dig,strip: S1,1000,1\nEX2,Waste dig,strip: S2,1000,1\nPC5500,Waste dig,,1000,2\nLoader,Coal dig,,500,\nEX1,Drill,,10,\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours,availability\nFleet,2027-01-01,24,50\n");
    let downtime = import(&mut s, "Downtime", "who,from,to,reason\nFleet,2027-01-01,2027-01-01,Stand down\n");
    let r = s
        .run("schedule.run", json!({ "table": table, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "downtime": downtime, "name": "Home" }))
        .unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("Home: 8 tasks on 3 units, 2027-01-01 00:00 to 2027-01-06 04:00"), "{said}");
    assert!(said.contains("EX1: 124 h rostered, 24 lost to downtime, 50 available, 50 operating, 20 worked (40 % of operating)"), "{said}");
    assert!(said.contains("LD1: 124 h rostered, 24 lost to downtime, 50 available, 50 operating, 40 worked (80 % of operating)"), "{said}");
    let log = by_name(&s, "Home events");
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
}
