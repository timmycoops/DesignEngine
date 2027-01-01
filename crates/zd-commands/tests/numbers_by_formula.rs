//! Any number of a schedule's setup by formula, by place, by date or from a parameter (the Build Plan's "Table calculations
//! plan", TC5, decision 0155), worked out by hand on the pit the formula tests share: sixteen blocks, 9,640 kBCM of waste and
//! 1,261 kt of coal, one digger on each, down the strips, round the clock from 1 January 2027. Coal is dug at 12,000 t a day.
//! At 30,000 BCM a day the last coal is out on 24 November; at 34,000 less 20 for each kBCM a block has over 420, on 28 November.
//! Hours are to 1e-6, and dates to the minute the output writes them to.

#[path = "common/formula_pit.rs"]
mod formula_pit;

use chrono::{NaiveDate, NaiveDateTime};
use formula_pit::{COAL, WASTE, pit, put, session, table};
use serde_json::json;
use zd_commands::builtin::{schedule_number, schedule_run_state};
use zd_commands::{NumberView, RunRecord, Session};
use zd_core::{Body, ColumnValues, ObjectId, Table, TableColumn};

const BY_WASTE: &str = "=(34000 - 20 * (row.waste / 1000 - 420)) / 24";

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

/// The pit scheduled, EX1 on waste at these rates rows (`where, from, rate`) and LD1 on coal at 500 t an hour.
fn scheduled(s: &mut Session, waste: &[[&str; 3]]) {
    let t = put(s, "Blocks", &pit());
    let processes = import(s, "Processes", "process,field,order,digs\nWaste dig,waste,1,yes\nCoal dig,coal,2,yes\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let equipment = import(s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    let rates = import(s, "Rates", "unit,process,where,from,rate\nEX1,Waste dig,,,1250\n");
    s.run("schedule.new", json!({ "name": "LOM", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    set_rates(s, waste);
}

fn set_rates(s: &mut Session, waste: &[[&str; 3]]) {
    let mut rows: Vec<[&str; 5]> = waste.iter().map(|[place, from, rate]| ["EX1", "Waste dig", *place, *from, *rate]).collect();
    rows.push(["LD1", "Coal dig", "", "", "500"]);
    let rates = named(s, "Rates");
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "where", "from", "rate"], "rows": rows })).unwrap();
}

fn run(s: &mut Session) -> Result<RunRecord, String> {
    let id = named(s, "LOM");
    s.run("schedule.run", json!({ "schedule": id })).map_err(|e| e.to_string())
}

/// The run's output: process, start and finish in hours from 1 January, and rate, in the order dug.
fn dug(s: &Session) -> Vec<(String, f64, f64, f64)> {
    let output = s.project().objects().find(|o| o.name == "LOM output").expect("run");
    let Body::Table(t) = &output.body else { panic!("a table") };
    let words = |n: &str| match &t.column(n).unwrap_or_else(|| panic!("no {n} among {:?}", t.columns.iter().map(|c| &c.name).collect::<Vec<_>>())).values {
        ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect::<Vec<_>>(),
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap_or(f64::NAN).to_string()).collect(),
    };
    let hours = |w: &str| (NaiveDateTime::parse_from_str(w, "%Y-%m-%d %H:%M").unwrap() - NaiveDate::from_ymd_opt(2027, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap()).num_minutes() as f64 / 60.0;
    let (process, start, finish, rate) = (words("Process"), words("Start"), words("Finish"), words("Rate"));
    (0..t.rows()).map(|r| (process[r].clone(), hours(&start[r]), hours(&finish[r]), rate[r].parse().unwrap())).collect()
}

fn last_coal_day(s: &Session) -> String {
    let end = dug(s).iter().map(|d| d.2).fold(0.0, f64::max);
    (NaiveDate::from_ymd_opt(2027, 1, 1).unwrap() + chrono::Duration::days((end / 24.0) as i64)).to_string()
}

/// The dates by hand, in hours: each block's waste after the last at the rate it has when it starts, and its coal after both.
fn by_hand(rate: impl Fn(usize, f64) -> f64) -> Vec<(f64, f64, f64, f64)> {
    let (mut w, mut c) = (0.0f64, 0.0f64);
    (0..16)
        .map(|i| {
            let (start, r) = (w, rate(i, w));
            w += WASTE[i] * 1000.0 / r;
            let coal = w.max(c);
            c = coal + COAL[i] * 1000.0 / 500.0;
            (start, w, c, r)
        })
        .collect()
}

/// The run against the dates by hand, every block: to the minute an output writes, and its rate to 1e-6.
fn is_by_hand(s: &Session, hand: &[(f64, f64, f64, f64)]) {
    let out = dug(s);
    let of = |p: &str| out.iter().filter(|d| d.0 == p).cloned().collect::<Vec<_>>();
    let (waste, coal) = (of("Waste dig"), of("Coal dig"));
    assert_eq!((waste.len(), coal.len()), (16, 16));
    for (i, (start, finish, coal_out, rate)) in hand.iter().enumerate() {
        let near = |a: f64, b: f64| (a - b).abs() <= 1.0 / 60.0 + 1e-6;
        assert!(near(waste[i].1, *start) && near(waste[i].2, *finish) && near(coal[i].2, *coal_out), "block {i}: {:?} {:?}, by hand {start} {finish} {coal_out}", waste[i], coal[i]);
        assert!((waste[i].3 - rate).abs() < 1e-6, "block {i}: {} by hand {rate}", waste[i].3);
    }
}

#[test]
fn a_rate_by_formula_moves_the_last_coal_from_24_to_28_november() {
    let mut s = session();
    scheduled(&mut s, &[["", "", "1250"]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|_, _| 1250.0));
    assert_eq!(last_coal_day(&s), "2027-11-24");
    set_rates(&mut s, &[["", "", BY_WASTE]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|i, _| (34000.0 - 20.0 * (WASTE[i] - 420.0)) / 24.0));
    assert_eq!(last_coal_day(&s), "2027-11-28");
}

#[test]
fn a_rate_by_place_and_a_formula_in_one_place_only() {
    let mut s = session();
    scheduled(&mut s, &[["strip: 1-2", "", "=32000 / 24"], ["strip: 3", "", "=28000 / 24"], ["", "", "=26000 / 24"]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|i, _| [32000.0, 32000.0, 28000.0, 26000.0][i / 4] / 24.0));
}

#[test]
fn a_rate_by_date_is_the_one_in_force_when_a_block_is_started() {
    let june = 151.0 * 24.0;
    let mut s = session();
    // Out of date order, as they may be typed: a date takes over whatever row it's on.
    scheduled(&mut s, &[["", "2027-06-01", "1500"], ["", "", "1250"]]);
    run(&mut s).unwrap();
    let hand = by_hand(|_, at| if at >= june { 1500.0 } else { 1250.0 });
    is_by_hand(&s, &hand);
    assert!(hand.iter().any(|h| h.3 == 1250.0) && hand.iter().any(|h| h.3 == 1500.0), "both are used");
    // A date in one place only leaves the rest as they were.
    set_rates(&mut s, &[["strip: 4", "2027-06-01", "1500"], ["", "", "1250"]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|i, at| if i >= 12 && at >= june { 1500.0 } else { 1250.0 }));
    // And by date and by formula together.
    set_rates(&mut s, &[["", "", "1250"], ["", "2027-06-01", BY_WASTE]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|i, at| if at >= june { (34000.0 - 20.0 * (WASTE[i] - 420.0)) / 24.0 } else { 1250.0 }));
}

#[test]
fn a_unit_with_no_rate_yet_starts_on_the_day_it_has_one() {
    let mut s = session();
    scheduled(&mut s, &[["", "2027-02-01", "1250"]]);
    run(&mut s).unwrap();
    let out = dug(&s);
    assert_eq!(out[0].1, 31.0 * 24.0, "not till 1 February");
    assert!((out.iter().map(|d| d.2).fold(0.0, f64::max) - (by_hand(|_, _| 1250.0)[15].2 + 31.0 * 24.0)).abs() < 0.05);
    // Stood down for March: the block being dug is finished, and the next waits for April.
    set_rates(&mut s, &[["", "", "1250"], ["", "2027-03-01", "0"], ["", "2027-04-01", "1250"]]);
    run(&mut s).unwrap();
    let starts: Vec<f64> = dug(&s).iter().filter(|d| d.0 == "Waste dig").map(|d| d.1).collect();
    assert!(starts.iter().all(|h| !(59.0 * 24.0..90.0 * 24.0).contains(h)), "{starts:?}");
    assert!(starts.contains(&(90.0 * 24.0)), "{starts:?}");
}

#[test]
fn a_rate_from_a_parameter_is_read_for_each_block() {
    let mut s = session();
    let rates: zd_core::ParameterTable = serde_json::from_value(json!({
        "filters": ["strip"],
        "columns": [{ "name": "waste rate", "unit": "BCM/h" }],
        "rows": [{ "when": { "strip": "1-2" }, "values": { "waste rate": 1400.0 } }, { "when": {}, "values": { "waste rate": 1100.0 } }],
    }))
    .unwrap();
    s.run("test.put", json!({ "name": "Site rates", "parameters": rates })).unwrap();
    scheduled(&mut s, &[["", "", "Site rates › waste rate"]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|i, _| if i < 8 { 1400.0 } else { 1100.0 }));
    set_rates(&mut s, &[["", "", "Site rates › waste rate × 1.1"]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|i, _| if i < 8 { 1540.0 } else { 1210.0 }));
    set_rates(&mut s, &[["", "", "=lookup(\"Site rates\", \"waste rate\", row) * 1.1"]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|i, _| if i < 8 { 1540.0 } else { 1210.0 }));
    set_rates(&mut s, &[["", "", "Site rates › coal rate"]]);
    let e = run(&mut s).unwrap_err();
    assert!(e.contains("rates row 1") && e.contains("Site rates has no column coal rate (it has waste rate)"), "{e}");
}

#[test]
fn a_changed_table_a_formula_looks_up_is_read_by_the_next_run() {
    let mut s = session();
    put(&mut s, "Dig rates", &Table { columns: vec![TableColumn::text("unit", vec![Some("EX1".into())]), TableColumn::number("rate", "", vec![Some(1250.0)])], ..Default::default() });
    scheduled(&mut s, &[["", "", "=lookup(\"Dig rates\", \"rate\", unit=\"EX1\")"]]);
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|_, _| 1250.0));
    let id = named(&s, "Dig rates");
    s.run("table.set_rows", json!({ "table": id, "columns": ["unit", "rate"], "rows": [["EX1", "1500"]] })).unwrap();
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|_, _| 1500.0));
}

#[test]
fn a_rate_that_reads_its_own_dates_has_the_run_befores_and_says_which() {
    let mut s = session();
    scheduled(&mut s, &[["", "", "1250"]]);
    run(&mut s).unwrap();
    // Blocks the last run dug from 1 June are dug at 1,500.
    let june = 151.0 * 24.0;
    set_rates(&mut s, &[["", "", "=1500 if schedule(\"LOM\", process=\"Waste dig\").start() >= \"2027-06-01\" else 1250"]]);
    let before = by_hand(|_, _| 1250.0);
    let r = run(&mut s).unwrap();
    let said = r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n");
    let hand = by_hand(|i, _| if before[i].0 >= june { 1500.0 } else { 1250.0 });
    is_by_hand(&s, &hand);
    assert!(said.contains("run 1") || said.contains("last run"), "{said}");
    // Run once more, it goes by that run's dates: still one pass, never round and round.
    run(&mut s).unwrap();
    is_by_hand(&s, &by_hand(|i, _| if hand[i].0 >= june { 1500.0 } else { 1250.0 }));
}

#[test]
fn what_a_rate_cant_be_is_refused_naming_the_row() {
    let mut s = session();
    scheduled(&mut s, &[["", "", "1250"]]);
    for (rate, says) in [
        ("=\"fast\"", "rates row 1: rate: its formula gives words, not a number"),
        ("=row.waste / 1000 - 500", "rates row 1: rate: its formula gives less than zero on 3 rows of the table"),
        ("=1250 if row.strip != \"2\" else None", "rates row 1: =1250 if row.strip != \"2\" else None gives no rate for Waste dig on 2 › B1"),
        ("=lookup(\"No such\", \"rate\")", "can't look up No such: the project has no table of that name"),
        ("=row.wast", "wast"),
    ] {
        set_rates(&mut s, &[["", "", rate]]);
        let e = run(&mut s).unwrap_err();
        assert!(e.contains(says), "{rate}: {e}");
    }
}

#[test]
fn any_other_number_of_the_setup_is_worked_out_on_its_own_row() {
    let mut s = session();
    put(&mut s, "Site hours", &Table { columns: vec![TableColumn::text("roster", vec![Some("7 on".into())]), TableColumn::number("hours", "h", vec![Some(20.0)])], ..Default::default() });
    scheduled(&mut s, &[["", "", "1250"]]);
    let calendars = named(&s, "Calendars");
    let set = |s: &mut Session, hours: &str, availability: &str| {
        s.run("table.set_rows", json!({ "table": calendars, "columns": ["calendar", "from", "hours", "availability", "utilisation"], "rows": [["Site", "2027-01-01", hours, availability, "100"]] })).unwrap();
    };
    // 20 hours at 80 %: 16 a day, so everything takes half as long again. The second reads the first.
    set(&mut s, "=lookup(\"Site hours\", \"hours\", roster=\"7 on\")", "=row.hours * 4");
    run(&mut s).unwrap();
    let end = dug(&s).iter().map(|d| d.2).fold(0.0, f64::max);
    assert!((end - by_hand(|_, _| 1250.0)[15].2 * 1.5).abs() < 0.05, "{end}");
    // The table keeps the formula it was given.
    assert!(matches!(&table(&s, calendars).column("availability").unwrap().values, ColumnValues::Text(v) if v[0].as_deref() == Some("=row.hours * 4")));
    set(&mut s, "=row.availability / 4", "=row.hours * 4");
    let e = run(&mut s).unwrap_err();
    assert!(e.contains("calendars row 1: hours: its formula reads itself, or one that reads it"), "{e}");
}

#[test]
fn a_lag_and_a_hold_by_formula_are_worked_out_on_their_rule() {
    let mut s = session();
    let settings = Table { columns: vec![TableColumn::text("what", vec![Some("dry".into())]), TableColumn::number("days", "d", vec![Some(2.0)])], ..Default::default() };
    put(&mut s, "Settings", &settings);
    scheduled(&mut s, &[["", "", "1250"]]);
    let rules = named(&s, "LOM dependencies");
    let set = |s: &mut Session, lag: &str, until: &str| {
        s.run("table.set_rows", json!({ "table": rules, "columns": names_of(s, rules), "rows": [rule_row(s, rules, &[("rule", "process order"), ("lag", lag)]), rule_row(s, rules, &[("rule", "hold"), ("until", until)])] })).unwrap();
    };
    // Two days from each block's waste to its coal, and nothing before 11 January.
    set(&mut s, "=str(lookup(\"Settings\", \"days\", what=\"dry\")) + \" days\"", "=\"2027-01-11\"");
    run(&mut s).unwrap();
    let (mut w, mut c, mut hand) = (240.0f64, 0.0f64, Vec::new());
    for i in 0..16 {
        let start = w;
        w += WASTE[i] * 1000.0 / 1250.0;
        c = (w + 48.0).max(c) + COAL[i] * 2.0;
        hand.push((start, w, c, 1250.0));
    }
    is_by_hand(&s, &hand);
}

fn names_of(s: &Session, t: ObjectId) -> Vec<String> {
    table(s, t).columns.iter().map(|c| c.name.clone()).filter(|n| n != zd_core::INPUT_COLUMN).collect()
}

fn rule_row(s: &Session, t: ObjectId, cells: &[(&str, &str)]) -> Vec<String> {
    names_of(s, t).iter().map(|n| cells.iter().find(|(c, _)| c == n).map(|(_, w)| w.to_string()).unwrap_or_default()).collect()
}

#[test]
fn a_changed_lookup_makes_the_run_old_and_put_back_it_isnt() {
    let mut s = session();
    put(&mut s, "Dig rates", &Table { columns: vec![TableColumn::text("unit", vec![Some("EX1".into())]), TableColumn::number("rate", "", vec![Some(1250.0)])], ..Default::default() });
    scheduled(&mut s, &[["", "", "=lookup(\"Dig rates\", \"rate\", unit=\"EX1\")"]]);
    run(&mut s).unwrap();
    let changed = |s: &Session| schedule_run_state(s.setups(), s.project(), named(s, "LOM")).unwrap().changed.into_iter().map(|c| c.said).collect::<Vec<_>>();
    assert!(changed(&s).is_empty(), "{:?}", changed(&s));
    let id = named(&s, "Dig rates");
    for (rate, says) in [("1500", vec!["Dig rates has changed since".to_string()]), ("1250", Vec::new())] {
        s.run("table.set_rows", json!({ "table": id, "columns": ["unit", "rate"], "rows": [["EX1", rate]] })).unwrap();
        assert_eq!(changed(&s), says);
    }
}

#[test]
fn what_a_cell_would_give_is_shown_before_its_written() {
    let mut s = session();
    scheduled(&mut s, &[["", "", "1250"]]);
    let id = named(&s, "LOM");
    let of = |s: &Session, place: &str, cell: &str| schedule_number(s.project(), id, "rates", 0, "rate", place, cell).unwrap();
    let gives = |v: &NumberView| v.gives.iter().map(|(w, x)| (w.clone(), x.clone().unwrap_or_default())).collect::<Vec<_>>();
    let pairs = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
    // The first block of each strip has 420, 500, 590 and 690 kBCM of waste: 34,000, 32,400, 30,600 and 28,600 a day.
    let v = of(&s, "", "=34000 - 20 * (row.waste / 1000 - 420)");
    assert_eq!((gives(&v), v.level.as_str()), (pairs(&[("1", "34000"), ("2", "32400"), ("3", "30600"), ("4", "28600")]), "strip"));
    assert_eq!(gives(&of(&s, "strip: 2-3", "waste × 0.001")), pairs(&[("2", "500"), ("3", "590")]));
    // In one strip, it's shown by its blocks.
    let v = of(&s, "strip: 4", "900");
    assert_eq!((gives(&v), v.level.as_str()), (pairs(&[("B1", "900"), ("B2", "900"), ("B3", "900"), ("B4", "900")]), "block"));
    assert!(of(&s, "", "=row.wast").refused.is_some_and(|e| e.starts_with("`row.wast` isn't a field of the table")), "{:?}", of(&s, "", "=row.wast").refused);
    assert!(of(&s, "", "=-1").refused.is_some_and(|e| e.contains("less than zero")));
    assert!(of(&s, "", "fast").refused.is_some_and(|e| e.contains("isn't a number, a field of the table")));
    // It names the run it reads: none yet, then the first.
    let reads = "=1500 if schedule(\"LOM\").start() else 1250";
    assert_eq!(of(&s, "", reads).runs, [("LOM".to_string(), None)]);
    run(&mut s).unwrap();
    let v = of(&s, "strip: 1", reads);
    assert_eq!((v.runs.clone(), gives(&v)), (vec![("LOM".to_string(), Some(1))], pairs(&[("B1", "1500"), ("B2", "1500"), ("B3", "1500"), ("B4", "1500")])));
    // One on its own row: 20 hours of which 80 %.
    let hours = schedule_number(s.project(), id, "calendars", 0, "hours", "", "=25 * 0.8").unwrap();
    assert_eq!(gives(&hours), pairs(&[("", "20")]));
}

/// A large mine's 140,220 leaves dug by two units: the waste rate typed, then the same by formula on every block, each run twice,
/// and what the cell gives as it's typed.
#[test]
#[ignore = "timing: 140,220 rows; run with --release"]
fn timing_a_rate_by_formula_on_a_large_mine() {
    let mut csv = String::from("strip,block,seam,waste (m3),coal (t)\n");
    for i in 0..140_220 {
        csv.push_str(&format!("S{},B{},M{},10000,5000\n", i / 1_000, i / 10 % 100, i % 10));
    }
    let mut s = session();
    let t = import(&mut s, "Blocks", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "strip" }, { "name": "block" }, { "name": "seam" }] })).unwrap();
    let processes = import(&mut s, "Big processes", "process,field,order,digs\nWaste dig,waste,1,yes\nCoal dig,coal,2,yes\n");
    let calendars = import(&mut s, "Big calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let equipment = import(&mut s, "Big equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    let rates = import(&mut s, "Big rates", "unit,process,rate\nEX1,Waste dig,20000\nLD1,Coal dig,10000\n");
    s.run("schedule.new", json!({ "name": "Big", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Big");
    let mut finishes = Vec::new();
    for rate in ["20000", "=row.waste * 2"] {
        s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "rate"], "rows": [["EX1", "Waste dig", rate], ["LD1", "Coal dig", "10000"]] })).unwrap();
        for again in ["first", "again"] {
            let at = std::time::Instant::now();
            s.run("schedule.run", json!({ "schedule": id })).unwrap();
            println!("{rate}, run {again}: {} ms", at.elapsed().as_millis());
        }
        finishes.push(zd_commands::builtin::schedule_results(s.project(), id).unwrap().unwrap().end_hour);
        let at = std::time::Instant::now();
        let v = schedule_number(s.project(), id, "rates", 0, "rate", "", rate).unwrap();
        println!("{rate}, what it gives: {} ms on {} strips", at.elapsed().as_millis(), v.gives.len());
    }
    assert_eq!(finishes[0], finishes[1]);
}
