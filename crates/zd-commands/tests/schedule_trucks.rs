//! A scenario limited by its trucks through the commands (decision 0136, TH1), against answers worked out by hand. Tonnes
//! are held to a thousandth of a tonne and hours to a millionth.
//!
//! One block of 40,000 t dug by one loader at 1,000 t/h round the clock from 31 January 2027: 40 h. A truck carries 100 t on a
//! 30 minute cycle, so the loader keeps 5 busy. There are 4 till 2 February and 5 from then: it digs 0.8 × 24 = 19.2 h on
//! 31 January, 19.2 h on 1 February and the last 1.6 h at its full rate, done at 49.6 h. January has 19,200 t, where its
//! hours alone would give 40,000 × 24 / 49.6 = 19,355.

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{schedule_path_tasks, schedule_no_limit, schedule_period_trace, schedule_results, schedule_setup, schedule_steady_trucks, schedule_trucks_page, schedule_trucks_total, schedule_try_fleet};
use zd_core::{AttrValue, Body, ColumnValues, ObjectId, Table};

const COAL: &str = "Scheduled\\Coal\\tonnes";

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

fn number(t: &Table, column: &str) -> f64 {
    match &t.column(column).unwrap_or_else(|| panic!("no {column}")).values {
        ColumnValues::Number(v) => v[0].unwrap(),
        ColumnValues::Text(_) => panic!("{column} is words"),
    }
}

fn near(got: f64, hand: f64, within: f64) {
    assert!((got - hand).abs() <= within, "{got} against {hand} by hand");
}

fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
}

/// The mine above as the scenario Base, its truck tables made and filled, the limit still off.
fn mine(s: &mut Session) -> ObjectId {
    let t = import(s, "Reserves", &format!("Strip,Block,Seam,{COAL} (t)\nS1,B1,U,40000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs,truck load\nCoal dig,{COAL},1,yes,coal\n"));
    let rates = import(s, "Rates", "unit,process,rate\nLD1,Coal dig,1000\n");
    let equipment = import(s, "Equipment", "unit,calendar\nLD1,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-01-31,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(s, "Base");
    assert!(!s.project().objects().any(|o| o.name == "Base trucks"), "made when asked for, not with every scenario");
    s.run("schedule.make_part", json!({ "schedule": id, "part": "trucks" })).unwrap();
    s.run("schedule.make_part", json!({ "schedule": id, "part": "cycles" })).unwrap();
    let (trucks, cycles) = (named(s, "Base trucks"), named(s, "Base cycle times"));
    rows(s, trucks, &["fleet", "from", "trucks", "calendar", "waste", "coal"], &[&["793F", "", "4", "", "", "100"], &["793F", "2027-02-02", "5", "", "", ""]]);
    rows(s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "Coal dig", "", "", "", "30"]]);
    id
}

fn limit(s: &mut Session, id: ObjectId, on: bool) {
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": on })).unwrap();
}

fn run(s: &mut Session, id: ObjectId) -> String {
    s.run("schedule.run", json!({ "schedule": id })).unwrap().messages.join("\n")
}

#[test]
fn a_scenario_is_limited_by_its_trucks_and_cut_by_the_hours_it_dug() {
    let mut s = session();
    let id = mine(&mut s);
    limit(&mut s, id, true);
    let view = schedule_setup(s.project(), id).unwrap();
    assert!(view.ready && view.truck_limit, "{:?}", view.check);
    let said = run(&mut s, id);
    assert!(said.contains("793F: 200 truck hours used of 200 (100 %)") && said.contains("LD1: waited 10 operating hours for 793F"), "{said}");

    let out = table(&s, "Base output");
    near(number(&out, "Finish hour"), 49.6, 1e-6);
    near(number(&out, "Hours"), 40.0, 1e-9);
    near(number(&out, "Trucks wanted"), 5.0, 1e-9);
    near(number(&out, "Truck hours"), 200.0, 1e-9);
    near(number(&out, "Waiting for trucks"), 9.6, 1e-6);
    near(number(&out, "Cycle time"), 30.0, 0.0);

    let r = schedule_results(s.project(), id).unwrap().unwrap();
    assert!(r.trucks.as_ref().is_some_and(|t| t.limited && t.fleets == ["793F"]));
    let months = r.periods.iter().find(|p| p.what == "by month").unwrap();
    near(months.done[0][0], 19_200.0, 1e-3);
    near(months.done[0][1], 20_800.0, 1e-3);
    near(months.worked[0][0], 19.2, 1e-6);
    let t = months.trucks.as_ref().unwrap();
    // January: 4 trucks for a day, all used; the 4.8 h waited would have used 24 more. 120 truck hours is 5 trucks.
    for (got, hand) in [(t.there[0][0], 96.0), (t.used[0][0], 96.0), (t.short[0][0], 24.0), (t.wanted[0][0].unwrap(), 5.0), (t.waited[0][0], 4.8), (t.used[0][1], 104.0), (t.waited[0][1], 4.8)] {
        near(got, hand, 1e-6);
    }

    // For Compare: 4 trucks, then 5, every one of their 200 hours used, and 9.6 h waited.
    let total = schedule_trucks_total(s.project(), id).unwrap().unwrap();
    let t = total.trucks.unwrap();
    assert_eq!((total.end.as_str(), t.limited, t.share, t.fleets[0].name.as_str(), t.fleets[0].least, t.fleets[0].most), (r.end.as_str(), true, "soonest", "793F", 4.0, 5.0));
    for (got, hand) in [(t.fleets[0].there, 200.0), (t.fleets[0].used, 200.0), (t.waited, 9.6)] {
        near(got, hand, 1e-6);
    }

    // A figure traced down is the period's.
    let trace = schedule_period_trace(s.project(), id, "by month", 0, "Coal dig").unwrap();
    near(trace.in_period_table, 19_200.0, 1e-3);
    near(trace.tasks[0].in_period, 19_200.0, 1e-3);
    assert!(trace.checks[0].ok, "{:?}", trace.checks);
}

/// The blender is fed what was dug in each month: with one product anything makes, January's is its 19,200 t.
#[test]
fn the_blender_is_fed_as_the_trucks_let_it_be_dug() {
    let mut s = session();
    let id = mine(&mut s);
    limit(&mut s, id, true);
    run(&mut s, id);
    let (f, p, w) = (import(&mut s, "F", "process\nCoal dig\n"), import(&mut s, "P", "product,rank,quality,at least,at most\nThermal,1,ash,,42\n"), import(&mut s, "W", "Seam,density,mass,ash\nU,1.4,60,8\n,,40,50\n"));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "feed": f, "products": p, "washability": w } })).unwrap();
    s.run("schedule.blend", json!({ "schedule": id })).unwrap();
    let made = table(&s, "Base blend products");
    let ColumnValues::Number(t) = &made.column("Tonnes").unwrap().values else { panic!("numbers") };
    near(t[0].unwrap(), 19_200.0, 0.1);
    near(t[1].unwrap(), 20_800.0, 0.1);
}

/// Off, it's the schedule it was with no trucks, to the bit, the trucks it wanted counted beside it. Switched on it says the
/// run is out of date; the tables aren't read by a scenario that has none.
#[test]
fn with_the_limit_off_the_schedule_is_as_it_was() {
    let mut s = session();
    let id = mine(&mut s);
    let said = run(&mut s, id);
    assert!(said.contains("793F: 200 truck hours wanted of 160 (125 %); the truck limit is off"), "{said}");
    let counted = table(&s, "Base output");
    let months = |s: &Session| schedule_results(s.project(), id).unwrap().unwrap().periods.into_iter().find(|p| p.what == "by month").unwrap();
    let t = months(&s).trucks.unwrap();
    // January: 24 h digging on 5 trucks is 120 hours of the 96 there are.
    near(t.used[0][0], 120.0, 1e-6);
    near(t.short[0][0], 24.0, 1e-6);
    near(t.waited[0][0], 0.0, 0.0);

    let stale = |s: &Session| schedule_path_tasks(s.setups(), s.project(), id, "LD1", None, None, 100).unwrap().stale;
    assert_eq!(stale(&s), None);
    limit(&mut s, id, true);
    assert_eq!(stale(&s).as_deref(), Some("Base trucks has changed since"));
    limit(&mut s, id, false);
    assert_eq!(stale(&s), None);

    s.run("schedule.set", json!({ "schedule": id, "parts": { "trucks": null, "cycles": null } })).unwrap();
    assert!(!s.project().objects().any(|o| o.name == "Base trucks"), "its own, so gone with it");
    run(&mut s, id);
    let plain = table(&s, "Base output");
    let kept: Vec<_> = counted.columns.iter().take(plain.columns.len()).collect();
    assert_eq!(kept, plain.columns.iter().collect::<Vec<_>>());
    assert_eq!(counted.columns.len(), plain.columns.len() + 7);
    let o = s.project().object(named(&s, "Base output")).unwrap();
    assert!(!matches!(o.attributes.get("trucks ran"), Some(AttrValue::Text(_))));
    assert!(schedule_results(s.project(), id).unwrap().unwrap().trucks.is_none());
}

/// A grouping a cycle time's place names is followed when it's renamed, and changing it marks the run as old.
#[test]
fn a_grouping_named_by_a_cycle_time_is_followed() {
    let mut s = session();
    let id = mine(&mut s);
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Side", "rows": [{ "group": "East", "how": "range", "value": "block: B1" }] })).unwrap();
    let cycles = named(&s, "Base cycle times");
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "", "Side: East", "", "", "30"], &["", "", "", "", "", "60"]]);
    run(&mut s, id);
    near(number(&table(&s, "Base output"), "Cycle time"), 30.0, 0.0);
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Ramp", "was": "Side" })).unwrap();
    let ColumnValues::Text(places) = &table(&s, "Base cycle times").column("where").unwrap().values.clone() else { panic!("words") };
    assert_eq!(places[0].as_deref(), Some("Ramp: East"));

    run(&mut s, id);
    let stale = |s: &Session| schedule_path_tasks(s.setups(), s.project(), id, "LD1", None, None, 100).unwrap().stale;
    assert_eq!(stale(&s), None);
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Ramp", "was": "Ramp", "rows": [{ "group": "East", "how": "range", "value": "block: B9" }] })).unwrap();
    assert_eq!(stale(&s).as_deref(), Some("Base groups has changed since"));
    run(&mut s, id);
    near(number(&table(&s, "Base output"), "Cycle time"), 60.0, 0.0);
}

/// A block with no cycle time stops a limited run and is named; a copy has trucks of its own and the same switch.
#[test]
fn a_block_with_no_cycle_time_stops_the_run_and_a_copy_has_its_own_trucks() {
    let mut s = session();
    let id = mine(&mut s);
    limit(&mut s, id, true);
    s.run("schedule.copy", json!({ "schedule": id, "name": "More trucks" })).unwrap();
    let copy = named(&s, "More trucks");
    let Body::Schedule(c) = &s.project().object(copy).unwrap().body else { panic!("a schedule") };
    assert!(c.truck_limit && c.trucks.is_some_and(|t| t != named(&s, "Base trucks")));
    let cycles = c.cycles.unwrap();
    assert_ne!(cycles, named(&s, "Base cycle times"));

    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "Coal dig", "seam: L", "", "", "30"]]);
    let e = s.run("schedule.run", json!({ "schedule": copy })).unwrap_err().to_string();
    assert!(e.contains("Coal dig: 1 task with no cycle time (LD1): strip: S1; block: B1."), "{e}");
    limit(&mut s, copy, false);
    run(&mut s, copy);
    // Turned on for a run of it by hand, over its own switch.
    assert!(s.run("schedule.run", json!({ "schedule": copy, "truck_limit": true })).is_err());
    run(&mut s, id);
}

/// The Trucks page of the mine above: 10 loads an hour on 30 minutes keep 5 trucks busy, and with no limit it's done at 40 h,
/// 24,000 t of it in January, where 4 trucks dug 19,200.
#[test]
fn the_trucks_page_has_what_each_row_fits_and_the_schedule_with_no_limit() {
    let mut s = session();
    let id = mine(&mut s);
    limit(&mut s, id, true);
    let page = |s: &Session| schedule_trucks_page(s.setups(), s.project(), id).unwrap();
    let p = page(&s);
    assert!(p.read && p.missing.is_empty() && p.stale.is_none() && p.fleets == ["793F"], "{p:?}");
    let l = &p.loading[0];
    assert_eq!((l.unit.as_str(), l.process.as_str(), l.load, l.fleet.as_deref()), ("LD1", "Coal dig", "coal", Some("793F")));
    for (got, hand) in [(l.rate, 1000.0), (l.loads.unwrap(), 10.0), (l.minutes.unwrap(), 30.0), (l.trucks.unwrap(), 5.0)] {
        near(got, hand, 1e-9);
    }
    assert_eq!((p.rows.len(), p.rows[0].row, p.rows[0].blocks, p.rows[0].least), (1, 1, 1, Some(30.0)));

    run(&mut s, id);
    let before = s.project().generation();
    let free = schedule_no_limit(s.setups(), s.project(), id).unwrap();
    near(free.end_hour, 40.0, 1e-6);
    assert_eq!((free.labels.len(), free.undone, free.processes[0].as_str(), free.end.as_str()), (2, 0, "Coal dig", "2027-02-01 16:00"));
    near(free.done[0][0], 24_000.0, 1e-3);
    near(free.done[0][1], 16_000.0, 1e-3);
    assert_eq!(s.project().generation(), before, "nothing written");
    assert_eq!(page(&s).stale, None);

    // A number changed: the run isn't what's set. A cycle time taken out: the block is named with the limit on or off.
    let trucks = named(&s, "Base trucks");
    rows(&mut s, trucks, &["fleet", "from", "trucks", "calendar", "waste", "coal"], &[&["793F", "", "6", "", "", "100"]]);
    assert_eq!(page(&s).stale.as_deref(), Some("Base trucks has changed since"));
    let cycles = named(&s, "Base cycle times");
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "Coal dig", "seam: L", "", "", "30"]]);
    for on in [false, true] {
        limit(&mut s, id, on);
        let p = page(&s);
        let m = &p.missing[0];
        assert_eq!((m.process.as_str(), m.blocks, m.place.as_deref(), m.from.as_deref()), ("Coal dig", 1, Some("strip: S1; block: B1"), None));
        assert!(m.units == ["LD1"] && p.rows[0].blocks == 0 && p.loading[0].trucks.is_none(), "{p:?}");
    }
    // One read from a table that doesn't read says no more than that.
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "Coal dig", "", "", "", "-5"]]);
    assert!(!page(&s).read);
}

/// Two strips of 16,000 BCM of waste, EX1 on one and EX2 on the other at 1,000 BCM/h and 5 trucks each, and 4,000 t of coal
/// behind each on LD1 at 500 t/h and 2 trucks, round the clock from 31 January. With no limit the waste is done at 16 h, the
/// coal at 24 and 32. On 5 trucks sent to what's needed soonest, EX1 has them to 16 h, then EX2 what the coal leaves, 3 of
/// its 5 to 24 h (4.8 h dug), and all 5 for its other 11.2 h: done at 35.2 and its coal at 43.2, 11.2 h or 0.5 days later.
/// January is its first 24 h: 20,800 BCM, 4,000 t and every one of its 120 truck hours. Shared evenly it ends at 48.
#[test]
fn trucks_go_to_the_waste_needed_soonest_and_the_fewest_are_found() {
    const WASTE: &str = "Scheduled\\Waste\\volume";
    let mut s = session();
    let t = import(&mut s, "Reserves", &format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t)\nS1,B1,U,16000,4000\nS2,B1,U,16000,4000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs,truck load\nWaste dig,{WASTE},1,yes,waste\nCoal dig,{COAL},2,yes,coal\n"));
    let rates = import(&mut s, "Rates", "unit,process,where,rate\nEX1,Waste dig,strip: S1,1000\nEX2,Waste dig,strip: S2,1000\nLD1,Coal dig,,500\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar,fewest trucks\nEX1,Site,\nEX2,Site,3\nLD1,Site,\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-31,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    let (trucks, cycles) = (import(&mut s, "Fleets", "fleet,trucks,waste,coal\n793F,5,100,100\n"), import(&mut s, "Cycles", "process,minutes\nWaste dig,30\nCoal dig,24\n"));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "trucks": trucks, "cycles": cycles }, "truck_limit": true })).unwrap();
    let view = schedule_setup(s.project(), id).unwrap();
    assert_eq!(view.truck_share, "soonest", "a new scenario's");
    assert!(view.check.iter().any(|l| l.said.contains("then the waste needed soonest") && l.said.contains("Fewest worth running with: EX2 3.")), "{:?}", view.check);

    let said = run(&mut s, id);
    assert!(said.contains("It ends 0.5 days later than it would with no truck limit, on 2027-02-01 08:00"), "{said}");
    let out = table(&s, "Base output");
    let all = |c: &str| match &out.column(c).unwrap_or_else(|| panic!("no {c}")).values {
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap()).collect::<Vec<_>>(),
        ColumnValues::Text(_) => panic!("{c} is words"),
    };
    // In the order placed: EX1, EX2, then the coal.
    for (column, hand) in [("Finish hour", [16.0, 35.2, 24.0, 43.2]), ("Needed by hour", [16.0, 24.0, 24.0, 32.0]), ("Place in line", [3.0, 4.0, 1.0, 2.0]), ("Truck priority", [2.0, 2.0, 1.0, 1.0])] {
        for (got, hand) in all(column).into_iter().zip(hand) {
            near(got, hand, 1e-6);
        }
    }
    let ColumnValues::Text(by) = &out.column("Needed by").unwrap().values else { panic!("words") };
    assert_eq!(by[1].as_deref(), Some("2027-02-01 00:00"));

    // Read back from the output, a month is cut as it dug.
    let r = schedule_results(s.project(), id).unwrap().unwrap();
    assert!(r.trucks.as_ref().is_some_and(|t| t.limited && t.share == "soonest"));
    let months = r.periods.iter().find(|p| p.what == "by month").unwrap();
    let t = months.trucks.as_ref().unwrap();
    for (got, hand) in [(months.done[0][0], 20_800.0), (months.done[0][1], 11_200.0), (months.done[1][0], 4_000.0), (t.used[0][0], 120.0), (t.waited[1][0], 19.2), (t.waited[0][0], 0.0), (t.waited[1][1], 0.0)] {
        near(got, hand, 1e-3);
    }

    // The fewest held all the way, asked with nothing written: 10 at once with no limit; 8 do as well (9.6 h dug by 16, done
    // at 22.4, before its coal at 24).
    let before = s.project().generation();
    let found = schedule_steady_trucks(s.setups(), s.project(), id, "", "", &[0.0, 0.5], &[]).unwrap();
    assert_eq!((found.busiest, found.fleet.as_str(), found.no_limit.as_str()), (10, "793F", "2027-02-01 08:00"));
    assert_eq!(found.fewest.iter().map(|w| w.trucks).collect::<Vec<_>>(), [Some(8), Some(5)]);
    assert!(found.said()[2].contains("Within 0.5 days: 5 trucks all the way"), "{:?}", found.said());
    // Shared evenly instead, asked for alone: at the start each digger wants 5, so it takes all 10. A number that's far too few
    // is run when it's asked for.
    let even = schedule_steady_trucks(s.setups(), s.project(), id, "", "evenly", &[0.0], &[3]).unwrap();
    assert_eq!((even.share, even.fewest[0].trucks, even.tried[0].trucks), ("evenly", Some(10), 3));
    assert!(schedule_steady_trucks(s.setups(), s.project(), id, "", "nearest", &[0.0], &[]).is_err());
    assert_eq!(s.project().generation(), before);
    let e = schedule_steady_trucks(s.setups(), s.project(), id, "797", "", &[3.0], &[]).unwrap_err();
    assert!(e.contains("it has no fleet 797: 793F"), "{e}");
    assert!(schedule_steady_trucks(s.setups(), s.project(), id, "", "", &[-1.0], &[]).is_err());

    // Tried at 5 and 8 beside no limit: 5 end 11.2 h later, and a sixth sooner by 1.6 h, as EX2 stands on the one left to 16 h, has 4
    // of its 5 to 24 (6.4 h dug) and all for 9.6 more, its coal done at 41.6. 8 end with no limit, and a ninth does nothing.
    let t = schedule_try_fleet(s.setups(), s.project(), id, "", "", &[5, 8]).unwrap();
    assert_eq!((t.fleet.as_str(), t.share, t.months, t.no_limit.finish.as_str(), t.no_limit.trucks), ("793F", "soonest", 2, "2027-02-01 08:00", None));
    for (x, (later, sooner)) in t.tries.iter().zip([(11.2, 1.6), (0.0, 0.0)]) {
        near(x.later * 24.0, later, 1e-6);
        near(x.sooner.unwrap() * 24.0, sooner, 1e-6);
        near(x.coal.unwrap(), 8_000.0, 1e-3);
    }
    assert_eq!(t.tries[0].finish, r.end, "as the run on 5");
    let e = schedule_try_fleet(s.setups(), s.project(), id, "", "", &[1; 10]).unwrap_err();
    assert!(e.contains("try 1 to 9 numbers of trucks at once, not 10"), "{e}");
    assert_eq!(s.project().generation(), before);

    // Shared evenly it's another schedule, so the one run is out of date till it's run again.
    let stale = |s: &Session| schedule_path_tasks(s.setups(), s.project(), id, "LD1", None, None, 100).unwrap().stale;
    assert_eq!(stale(&s), None);
    let said = s.run("schedule.set", json!({ "schedule": id, "truck_share": "evenly" })).unwrap().messages.join(" ");
    assert!(said.contains("trucks to coal, then waste shared evenly"), "{said}");
    assert!(stale(&s).is_some());
    let said = run(&mut s, id);
    assert!(!said.contains("with no truck limit") && stale(&s).is_none(), "{said}");
    assert!(table(&s, "Base output").column("Needed by").is_none());
    near(schedule_results(s.project(), id).unwrap().unwrap().end_hour, 48.0, 1e-6);
    let e = s.run("schedule.set", json!({ "schedule": id, "truck_share": "nearest" })).unwrap_err().to_string();
    assert!(e.contains("soonest or evenly"), "{e}");
}

/// The size of the large made-up mine: 100 strips of 700 blocks and 2 seams, 280,000 tasks, 12 diggers and 4 loaders on two
/// fleets, with the limit off, on with enough trucks and on with two thirds of them, each way of sharing them; then the fewest
/// steady trucks found. Timings only: run by hand in release.
#[test]
#[ignore = "a timing"]
fn timing_a_large_mine_on_its_trucks() {
    let mut s = session();
    let mut csv = format!("Strip,Block,Seam,Scheduled\\Waste\\volume (m3),{COAL} (t),haul (min)\n");
    for i in 1..=100 {
        for j in 1..=700 {
            for (k, seam) in ["U", "L"].iter().enumerate() {
                csv.push_str(&format!("S{i},B{j},{seam},{},{},{}\n", 8_000 + (i * 37 + j * 11) % 4_000, 3_000 + (i * 13 + j * 7 + k) % 2_000, 18 + (i + j / 50) % 20));
            }
        }
    }
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs,truck load\nWaste dig,Scheduled\\Waste\\volume,1,yes,waste\nCoal dig,{COAL},2,yes,coal\n"));
    let units: Vec<(String, &str, usize)> = (1..=12).map(|n| (format!("EX{n}"), "Waste dig", 900 + n * 50)).chain((1..=4).map(|n| (format!("LD{n}"), "Coal dig", 1_100 + n * 60))).collect();
    let rates: String = units.iter().map(|(u, p, r)| format!("{u},{p},{r}\n")).collect();
    let equipment: String = units.iter().enumerate().map(|(k, (u, ..))| format!("{u},Site,{},\n", if k % 3 == 0 { "Small" } else { "Big" })).collect();
    let rates = import(&mut s, "Rates", &format!("unit,process,rate\n{rates}"));
    let equipment = import(&mut s, "Equipment", &format!("unit,calendar,truck fleet,leaves\n{equipment}"));
    let calendars = import(&mut s, "Calendars", "calendar,from,hours,availability,utilisation\nSite,2027-01-01,24,85,80\nHaul,2027-01-01,24,88,82\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    for part in ["trucks", "cycles"] {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    let (trucks, cycles) = (named(&s, "Base trucks"), named(&s, "Base cycle times"));
    rows(&mut s, cycles, &["unit", "process", "where", "from", "to", "minutes"], &[&["", "", "", "", "", "haul"]]);
    let mut finish = Vec::new();
    let mut shared = "soonest";
    for (what, on, big, small, share) in [("off", false, "60", "60", "soonest"), ("on, enough", true, "400", "400", "soonest"), ("on, short", true, "22", "11", "soonest"), ("on, short, evenly", true, "22", "11", "evenly")] {
        if share == shared {
            rows(&mut s, trucks, &["fleet", "from", "trucks", "calendar", "waste", "coal"], &[&["Big", "", big, "Haul", "120", "180"], &["Small", "", small, "Haul", "90", "130"]]);
        }
        let now = schedule_setup(s.project(), id).unwrap().truck_limit;
        if now != on {
            limit(&mut s, id, on);
        }
        if share != shared {
            s.run("schedule.set", json!({ "schedule": id, "truck_share": share })).unwrap();
            shared = share;
        }
        let started = std::time::Instant::now();
        let said = run(&mut s, id);
        let ran = started.elapsed().as_millis();
        let started = std::time::Instant::now();
        let r = schedule_results(s.project(), id).unwrap().unwrap();
        let shown = started.elapsed().as_millis();
        let o = s.project().object(named(&s, "Base output")).unwrap();
        let kept = match o.attributes.get("trucks ran") { Some(AttrValue::Text(w)) => w.len(), _ => 0 };
        println!("trucks {what}: run {ran} ms, results {shown} ms, {} kept, {}", kept, said.lines().filter(|l| l.contains(" tasks on ") || l.starts_with("Big") || l.starts_with("Small")).collect::<Vec<_>>().join(" | "));
        finish.push(r.end_hour);
    }
    assert!(finish[1] == finish[0] && finish[2] > finish[0] && finish[3] > finish[0], "{finish:?}");
    // What the Trucks page asks beside its tables, on the run just made: read again after each edit, and once a run.
    let started = std::time::Instant::now();
    let page = schedule_trucks_page(s.setups(), s.project(), id).unwrap();
    let read = started.elapsed().as_millis();
    let free = schedule_no_limit(s.setups(), s.project(), id).unwrap();
    println!("trucks page: {read} ms, no limit {:.0} ms", free.ms);
    assert!(page.read && page.missing.is_empty() && page.rows.len() == 1 && free.end_hour == finish[0]);
    // The other fleet with enough, so what's found is this one's.
    rows(&mut s, trucks, &["fleet", "from", "trucks", "calendar", "waste", "coal"], &[&["Big", "", "22", "Haul", "120", "180"], &["Small", "", "60", "Haul", "90", "130"]]);
    for share in ["evenly", "soonest"] {
        if share == "soonest" {
            s.run("schedule.set", json!({ "schedule": id, "truck_share": share })).unwrap();
        }
        let found = schedule_steady_trucks(s.setups(), s.project(), id, "Big", "", &[7.0, 30.0], &[]).unwrap();
        println!("steady trucks, {share}: {:.0} ms, {} numbers tried, {}", found.ms, found.tried.len(), found.said().join(" | "));
    }

    let tried = schedule_try_fleet(s.setups(), s.project(), id, "Big", "", &[18, 20, 22, 24, 26]).unwrap();
    println!("a fleet tried at five numbers: {:.0} ms", tried.ms);
    let started = std::time::Instant::now();
    assert!(schedule_trucks_total(s.project(), id).unwrap().is_some_and(|t| t.trucks.is_some()));
    println!("its total for Compare: {} ms", started.elapsed().as_millis());

    // Three of them leaving short of trucks, each on its day: the run is worked out again for each it would leave unfinished.
    let own = named(&s, "Equipment");
    let leaving = [("EX2", "2030-06-30"), ("EX6", "2036-03-31"), ("LD3", "2041-12-31")];
    let of = |u: &str| leaving.iter().find(|l| l.0 == u).map_or("", |l| l.1);
    let cells: Vec<Vec<String>> = units.iter().enumerate().map(|(k, (u, ..))| vec![u.clone(), "Site".into(), if k % 3 == 0 { "Small" } else { "Big" }.into(), of(u).into()]).collect();
    s.run("table.set_rows", json!({ "table": own, "columns": ["unit", "calendar", "truck fleet", "leaves"], "rows": cells })).unwrap();
    let started = std::time::Instant::now();
    let said = run(&mut s, id);
    println!("trucks on, short, three leaving: run {} ms, {}", started.elapsed().as_millis(), said.lines().filter(|l| l.contains("passed over") || l.contains("not done")).collect::<Vec<_>>().join(" | "));
}
