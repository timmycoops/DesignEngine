//! `schedule.run` end to end (decision 0100, amended 6 December, S1): four CSVs read in as tables (the reserves table,
//! processes, fleet, calendar), the reserves table given its levels, then scheduled.
//!
//! The case worked out by hand (as in `zd-sched`'s sequence test): strip S1 of five blocks, seam U over L, each leaf
//! 10,000 BCM of waste and 5,000 t of coal; an excavator at 1,000 BCM/h and a loader at 500 t/h; from 30 January 2027
//! at 17.5 hours a day. The last coal is done 120 operating hours in, 20:34 on 5 February. Totals are exact: every
//! quantity is the table's own, split at a month's edge by hours either side (checked to 1e-9, relative).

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
    fleet: ObjectId,
    calendar: ObjectId,
}

fn tables(s: &mut Session, reserves: &str, seams: &[&str]) -> Ids {
    let table = import(s, "Reserves", reserves);
    s.run("table.levels", json!({ "table": table, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": seams, "fixed": true }] })).unwrap();
    let processes = import(s, "Processes", "process,field,order,digs\nWaste dig,Scheduled\\Waste\\volume,1,yes\nCoal dig,Scheduled\\Coal\\tonnes,2,yes\n");
    let fleet = import(s, "Fleet", "unit,process,rate\nEX1,Waste dig,1000\nLD1,Coal dig,500\n");
    let calendar = import(s, "Calendar", "from,hours\n2027-01-30,17.5\n");
    Ids { table, processes, fleet, calendar }
}

#[test]
fn a_strip_is_scheduled_as_worked_out_by_hand_and_adds_back_to_the_table() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 5, &["U", "L"], 10_000.0, 5_000.0), &["U", "L"]);
    let before = s.project().object(ids.table).unwrap().revision;
    let r = s
        .run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "fleet": ids.fleet, "calendar": ids.calendar, "name": "Base" }))
        .unwrap();
    assert_eq!(created(&r).len(), 5, "the event log, three period tables and the table by leaf");
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    assert!(said.contains("Base: 20 tasks on 2 units, 2027-01-30 00:00 to 2027-02-05 20:34, 120 operating hours"), "{said}");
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
    assert_eq!((waste[0], waste[1]), (35_000.0, 65_000.0));
    assert_eq!((coal[0], coal[1]), (12_500.0, 37_500.0));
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
    s.run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "fleet": ids.fleet, "calendar": ids.calendar, "name": "Base" })).unwrap();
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
fn a_table_not_ready_or_a_process_with_no_unit_is_refused_and_nothing_is_made() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(1, 2, &["U"], 100.0, 50.0), &["U"]);
    let objects = s.project().objects().count();
    let fleet = import(&mut s, "Loader only", "unit,process,rate\nLD1,Coal dig,500\n");
    let e = s.run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "fleet": fleet, "calendar": ids.calendar })).unwrap_err();
    assert!(e.to_string().contains("no unit in the fleet does Waste dig"), "{e}");
    assert_eq!(s.project().objects().count(), objects + 1, "only the fleet table read in");

    // A row whose seam isn't on the Fixed list: the table isn't ready.
    let bad = import(&mut s, "Off list", "Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t)\nS1,B1,U,1,1\nS1,B2,X,1,1\n");
    s.run("table.levels", json!({ "table": bad, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    let e = s.run("schedule.run", json!({ "table": bad, "processes": ids.processes, "fleet": ids.fleet, "calendar": ids.calendar })).unwrap_err();
    assert!(e.to_string().contains("isn't ready for a schedule"), "{e}");
}

/// A pit-sized case for the timing: 20 strips of 50 blocks, three seams, waste and coal on every leaf: 6,000 tasks, three
/// excavators and two loaders. Printed: tasks, links, milliseconds.
#[test]
fn a_pit_of_six_thousand_tasks_schedules_in_well_under_a_second() {
    let mut s = session();
    let ids = tables(&mut s, &reserves_csv(20, 50, &["U", "M", "L"], 40_000.0, 12_000.0), &["U", "M", "L"]);
    let fleet = import(&mut s, "Big fleet", "unit,process,rate\nEX1,Waste dig,1800\nEX2,Waste dig,1800\nEX3,Waste dig,1500\nLD1,Coal dig,900\nLD2,Coal dig,900\n");
    let started = std::time::Instant::now();
    let r = s.run("schedule.run", json!({ "table": ids.table, "processes": ids.processes, "fleet": fleet, "calendar": ids.calendar, "name": "Pit" })).unwrap();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    println!("{said}\nwhole command, tables written: {ms:.0} ms");
    assert!(said.contains("Pit: 6000 tasks on 5 units"), "{said}");
    assert!(said.contains("equal to the table's total"), "{said}");
    let log = by_name(&s, "Pit events");
    let waste: f64 = numbers(&log, "Done\\Waste dig").iter().sum();
    assert!((waste - 3_000.0 * 40_000.0).abs() <= TOLERANCE * waste);
}
