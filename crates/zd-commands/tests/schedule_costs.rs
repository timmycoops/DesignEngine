//! What a scenario costs (decision 0139, DH5), through the commands and against an answer worked out by hand, to a thousandth of a $.
//!
//! Strips S1 and S2, a block each of 90,000 BCM and 10,000 t. EX1 digs waste at 1,000 BCM/h and LD1 coal at 500 t/h, so 90 and 20
//! hours a strip. A truck takes 90 BCM in 12 minutes or 200 t in 30: 1,000 loads and 200 truck hours of waste a strip, 50 loads and
//! 25 hours of coal. Each block's waste swells by a quarter to 112,500 m³ and goes to the dump strip of its own name.
//!
//! | Cost | Rate | Of | $ |
//! |---|---|---|---|
//! | Truck haul, waste | 460 | 400 truck hours | 184,000 |
//! | Truck haul, coal | 300 | 50 truck hours | 15,000 |
//! | Digger | 1,500 | 180 h | 270,000 |
//! | Loader | 400 | 40 h | 16,000 |
//! | Drill and blast | 0.75 | 180,000 BCM | 135,000 |
//! | Dozers on the dump | 0.2 | 225,000 m³ | 45,000 |
//!
//! 665,000 in all: 3.6944 a BCM, 33.25 a tonne, and the haul 1.0222 a BCM trucked.

mod workbook;

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{CaseChange, CostsPageView, ReportAsk, ReportSection, schedule_cases, schedule_costs_page, schedule_report, schedule_run_state, schedule_try_changes, schedule_tree};
use zd_core::{Body, ColumnValues, ObjectId, Table};

use workbook::Book;

const COSTS: [&str; 7] = ["cost", "per", "who", "process", "where", "rate", "part"];
const BY_HAND: [f64; 6] = [184_000.0, 15_000.0, 270_000.0, 16_000.0, 135_000.0, 45_000.0];
const CASES: [&str; 7] = ["case", "change", "part", "where", "column", "how", "to"];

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

fn words(t: &Table, column: &str) -> Vec<String> {
    match &t.column(column).unwrap_or_else(|| panic!("no {column}")).values {
        ColumnValues::Text(v) => v.iter().map(|x| x.clone().unwrap_or_default()).collect(),
        ColumnValues::Number(v) => v.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
    }
}

fn near(got: &[f64], hand: &[f64]) {
    assert!(got.len() == hand.len() && got.iter().zip(hand).all(|(a, b)| (a - b).abs() <= 1e-3), "{got:?} against {hand:?} by hand");
}

fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    let rows: Vec<Vec<&str>> = rows.iter().map(|r| (0..columns.len()).map(|k| r.get(k).copied().unwrap_or_default()).collect()).collect();
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
}

/// The mine above as the scenario Base, not run, with no costs.
fn mine() -> (Session, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let t = import(&mut s, "Reserves", "Strip,Block,waste (bcm),coal (t)\nS1,B1,90000,10000\nS2,B1,90000,10000\n");
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }] })).unwrap();
    let d = import(&mut s, "Spoil", "Strip,room (m3)\nS1,300000\nS2,300000\n");
    s.run("table.levels", json!({ "table": d, "levels": [{ "name": "Strip" }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs,truck load\nPrestrip,waste,1,yes,waste\nCoal,coal,2,yes,coal\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Prestrip,1000\nLD1,Coal,500\n");
    let equipment = import(&mut s, "Equipment", "unit,class,calendar\nEX1,Digger,Site\nLD1,Loader,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-29,24\n");
    let trucks = import(&mut s, "Trucks", "fleet,from,trucks,calendar,waste,coal\n793F,,20,,90,200\n");
    let cycles = import(&mut s, "Cycles", "process,minutes\nPrestrip,12\nCoal,30\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    assert!(!s.project().objects().any(|o| o.name == "Base costs"), "made when asked for, not with every scenario");
    s.run("schedule.make_part", json!({ "schedule": id, "part": "tips" })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d, "trucks": trucks, "cycles": cycles } })).unwrap();
    let tips = named(&s, "Base where waste goes");
    rows(&mut s, tips, &["process", "where", "dumps", "from", "to", "pick", "swell", "note"], &[&["Prestrip", "strip: S1", "strip: S1", "", "", "", "1.25"], &["Prestrip", "strip: S2", "strip: S2", "", "", "", "1.25"]]);
    (s, id)
}

fn run(s: &mut Session, id: ObjectId) {
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
}

/// The costs made for the scenario, with the rates above typed.
fn priced(s: &mut Session, id: ObjectId) -> ObjectId {
    s.run("schedule.make_part", json!({ "schedule": id, "part": "costs" })).unwrap();
    let costs = named(s, "Base costs");
    let t = table(s, "Base costs");
    let typed: Vec<Vec<String>> = (0..t.rows()).map(|r| COSTS.map(|c| if c == "rate" { ["460", "300", "1500", "400", "0.75", "0.2"][r].to_string() } else { words(&t, c)[r].clone() }).to_vec()).collect();
    let typed: Vec<Vec<&str>> = typed.iter().map(|r| r.iter().map(String::as_str).collect()).collect();
    rows(s, costs, &COSTS, &typed.iter().map(Vec::as_slice).collect::<Vec<_>>());
    costs
}

fn page(s: &Session, id: ObjectId) -> CostsPageView {
    schedule_costs_page(s.setups(), s.project(), id).unwrap()
}

fn totals(v: &CostsPageView) -> Vec<f64> {
    v.lines.iter().map(|l| l.total).collect()
}

/// The same costs with two rates by formula, one off a table of fuel: 400 truck hours at 460 $ and 180 digger hours at 1,500 $.
#[test]
fn a_cost_by_formula_is_worked_out_on_its_row_and_one_that_cant_be_says_so() {
    let (mut s, id) = mine();
    import(&mut s, "Fuel", "what,price\nDiesel,1.6\n");
    run(&mut s, id);
    let costs = priced(&mut s, id);
    let t = table(&s, "Base costs");
    let with = |s: &mut Session, truck: &str| {
        let typed: Vec<Vec<String>> = (0..t.rows()).map(|r| COSTS.map(|c| if c == "rate" { [truck, "300", "=15 * 100", "400", "0.75", "0.2"][r].to_string() } else { words(&t, c)[r].clone() }).to_vec()).collect();
        let typed: Vec<Vec<&str>> = typed.iter().map(|r| r.iter().map(String::as_str).collect()).collect();
        rows(s, costs, &COSTS, &typed.iter().map(Vec::as_slice).collect::<Vec<_>>());
    };
    with(&mut s, "=200 * lookup(\"Fuel\", \"price\", what=\"Diesel\") + 140");
    near(&totals(&page(&s, id)), &BY_HAND);
    with(&mut s, "=lookup(\"Oil\", \"price\")");
    let refused = page(&s, id).refused.unwrap_or_default();
    assert!(refused.contains("costs row 1: rate: can't look up Oil"), "{refused}");
}

#[test]
fn rates_against_a_run_are_what_it_cost() {
    let (mut s, id) = mine();
    run(&mut s, id);
    let none = page(&s, id);
    assert!(none.lines.is_empty() && none.run.is_none() && none.refused.is_none());

    // A new table has the lines this mine has, and no rate made up.
    s.run("schedule.make_part", json!({ "schedule": id, "part": "costs" })).unwrap();
    let t = table(&s, "Base costs");
    assert_eq!(words(&t, "cost"), ["Truck haul, waste", "Truck haul, coal", "Digger", "Loader", "Drill and blast", "Dozers on the dump"]);
    assert_eq!(words(&t, "per"), ["truck hour", "truck hour", "unit hour", "unit hour", "BCM", "m³ tipped"]);
    assert_eq!(words(&t, "part"), ["haul", "haul", "load", "load", "other", "dump"]);
    assert_eq!(words(&t, "rate"), [""; 6]);
    let unpriced = page(&s, id);
    assert_eq!(unpriced.said[0], "Truck haul, waste has no rate yet for 400 truck hours (costs row 1)");
    assert_eq!((unpriced.said.len(), unpriced.run.unwrap().total), (6, 0.0));
    s.undo().unwrap();

    // Typed, it's costed at once: the run isn't old and its output isn't touched.
    let before = s.project().object(named(&s, "Base output")).unwrap().revision;
    priced(&mut s, id);
    let v = page(&s, id);
    near(&totals(&v), &BY_HAND);
    assert_eq!((v.stale.clone(), v.said.len(), s.project().object(named(&s, "Base output")).unwrap().revision), (None, 0, before));
    assert!(schedule_run_state(s.setups(), s.project(), id).unwrap().changed.is_empty());
    let quantities: Vec<f64> = v.lines.iter().flat_map(|l| l.rows.iter().map(|r| r.quantity)).collect();
    near(&quantities, &[400.0, 50.0, 180.0, 40.0, 180_000.0, 225_000.0]);
    let ran = v.run.unwrap();
    near(&[ran.total, ran.waste, ran.coal, ran.trucked], &[665_000.0, 180_000.0, 20_000.0, 180_000.0]);

    // The run starts 29 January and is cut by month: 72 of the first strip's 90 hours are in January, and all of it adds back.
    let month = &ran.periods[0];
    assert_eq!(month.what, "month");
    near(&month.cost[2][..1], &[72.0 * 1500.0]);
    near(&month.trucked[..1], &[72_000.0]);
    near(&month.hauled[..1], &[72.0 * 1000.0 / 90.0 * 0.2 * 460.0]);
    for p in &ran.periods {
        near(&p.cost.iter().map(|l| l.iter().sum()).collect::<Vec<f64>>(), &BY_HAND);
        near(&[p.hauled.iter().sum(), p.waste.iter().sum(), p.coal.iter().sum()], &[184_000.0, 180_000.0, 20_000.0]);
    }
    let dumps: Vec<(&str, f64, Option<f64>, f64)> = ran.dumps.iter().map(|d| (d.dump.as_str(), d.bcm.round(), d.minutes.map(|m| (m * 1e6).round() / 1e6), d.haul.round())).collect();
    assert_eq!(dumps, [("S1", 90_000.0, Some(12.0), 92_000.0), ("S2", 90_000.0, Some(12.0), 92_000.0)]);
}

#[test]
fn a_table_that_does_not_read_costs_nothing_and_stops_nothing() {
    let (mut s, id) = mine();
    let costs = priced(&mut s, id);
    let before = page(&s, id);
    assert!(before.run.is_none() && before.lines.len() == 6, "its costs, before there's a run to count");
    rows(&mut s, costs, &COSTS, &[&["Blast", "hole", "", "", "", "1"]]);
    run(&mut s, id);
    let v = page(&s, id);
    assert!(v.refused.unwrap().contains("costs row 1: per is \"hole\"") && v.run.is_none());
    let report = schedule_report(s.setups(), s.project(), id, &ReportAsk::default()).unwrap();
    assert!(report.left_out.iter().any(|l| l.section == ReportSection::Costs && l.why.contains("costs row 1")), "{:?}", report.left_out);
    // One that fits nothing in the run says so.
    rows(&mut s, costs, &COSTS, &[&["Digger", "unit hour", "Digger", "", "strip: S2", "1500"], &["Graders", "unit hour", "Grader", "", "", "200"]]);
    let v = page(&s, id);
    near(&totals(&v), &[135_000.0, 0.0]);
    assert_eq!(v.said, ["nothing in the run is costed by Graders (costs row 2)"]);
}

/// A case's costs are those of the scenario set up that way, and a rate changed makes its cases old but not its run.
#[test]
fn a_case_says_what_it_would_cost() {
    let (mut s, id) = mine();
    run(&mut s, id);
    let costs = priced(&mut s, id);
    let change = |part: &str, place: &str, column: &str, to: &str| CaseChange { part: part.into(), place: place.into(), column: column.into(), how: "to".into(), to: to.into(), ..CaseChange::default() };
    let dearer = change("costs", "cost: Digger", "rate", "2000");
    let nearer = change("cycles", "process: Prestrip", "minutes", "9");
    let tried = schedule_try_changes(s.setups(), s.project(), id, &[vec![], vec![dearer], vec![nearer]]).unwrap();
    let cost = |k: usize| tried[k].figures.as_ref().unwrap_or_else(|| panic!("{:?}", tried[k])).costs.iter().map(|c| c.months.iter().flatten().sum()).collect::<Vec<f64>>();
    near(&cost(0), &BY_HAND);
    near(&cost(1), &[BY_HAND[0], BY_HAND[1], 360_000.0, BY_HAND[3], BY_HAND[4], BY_HAND[5]]);
    near(&cost(2), &[138_000.0, BY_HAND[1], BY_HAND[2], BY_HAND[3], BY_HAND[4], BY_HAND[5]]);
    assert_eq!(tried[0].figures.as_ref().unwrap().finish_hour, tried[1].figures.as_ref().unwrap().finish_hour);

    s.run("schedule.make_part", json!({ "schedule": id, "part": "cases" })).unwrap();
    let cases = named(&s, "Base cases");
    rows(&mut s, cases, &CASES, &[&["Nearer dump", "", "cycles", "process: Prestrip", "minutes", "to", "9"]]);
    let said = s.run("schedule.run_cases", json!({ "schedule": id })).unwrap().messages.join("\n");
    assert!(said.contains("Nearer dump: ") && said.contains("$46,000 less in its first 12 months"), "{said}");
    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert!(view.costed && view.changed.is_none(), "{:?}", view.changed);
    let m = view.cases[0].run.as_ref().unwrap().measures.clone().unwrap();
    near(&[m.cost.unwrap(), m.a_bcm.unwrap()], &[619_000.0, 619_000.0 / 180_000.0]);

    // Kept and read back the same; then a rate changed.
    let file = std::env::temp_dir().join(format!("zd-costs-{}.zdp", std::process::id()));
    s.save(&file).unwrap();
    let opened = Session::open(&file).unwrap();
    assert_eq!(schedule_cases(opened.setups(), opened.project(), id).unwrap(), view);
    near(&totals(&page(&opened, id)), &BY_HAND);
    drop(opened);
    std::fs::remove_file(&file).unwrap();
    rows(&mut s, costs, &COSTS, &[&["Digger", "unit hour", "Digger", "", "", "1000"]]);
    assert_eq!(schedule_cases(s.setups(), s.project(), id).unwrap().changed.as_deref(), Some("Base costs"));
    assert_eq!(page(&s, id).stale, None);

    // A copy has its own.
    s.run("schedule.copy", json!({ "schedule": id, "name": "Copy" })).unwrap();
    let tree = schedule_tree(s.setups(), s.project());
    let part = tree.scenarios.iter().find(|x| x.name == "Copy").unwrap().parts.iter().find(|p| p.part == "costs").unwrap().clone();
    assert_eq!((part.name.as_deref(), part.owned), (Some("Copy costs"), true));
}

#[test]
fn a_report_has_its_costs() {
    let (mut s, id) = mine();
    run(&mut s, id);
    let report = |s: &Session| schedule_report(s.setups(), s.project(), id, &ReportAsk::default()).unwrap();
    let left = |s: &Session| report(s).left_out.into_iter().find(|l| l.section == ReportSection::Costs).map(|l| l.why);
    assert_eq!(left(&s).as_deref(), Some("the scenario has none"));
    s.run("schedule.make_part", json!({ "schedule": id, "part": "costs" })).unwrap();
    assert_eq!(left(&s).as_deref(), Some("none of them has a rate yet"));
    s.undo().unwrap();
    priced(&mut s, id);
    let v = report(&s);
    let of = |id: &str| v.costs.rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no {id}")).total.unwrap();
    near(&v.costs.rows.iter().filter(|r| r.group == "Cost").map(|r| r.total.unwrap()).collect::<Vec<_>>(), &[&BY_HAND[..], &[665_000.0]].concat());
    near(&[of("cost a bcm"), of("cost a t"), of("cost haul a bcm"), of("cost share")], &[665_000.0 / 180_000.0, 33.25, 184_000.0 / 180_000.0, 100.0 * 244_000.0 / 665_000.0]);
    let check = v.checks.iter().find(|c| c.said.starts_with("Costs: ")).unwrap();
    assert!(check.ok && check.want == 665_000.0, "{check:?}");
    let html = s.schedule_report_page(id, &ReportAsk::default(), 600).unwrap();
    for words in ["It costs $665,000, $3.69 a BCM of waste.", "<h2>Costs</h2>", "Dozers on the dump", "Haul a BCM trucked"] {
        assert!(html.contains(words), "no {words}");
    }
    let book = Book::read(&s.schedule_report_workbook(id, &ReportAsk::default(), 0).unwrap());
    assert!(book.names.contains(&"Costs".to_string()), "{:?}", book.names);
    book.formulas_hold();
}

/// 100,000 blocks of waste and coal under them, 200,000 tasks, on eight diggers and four loaders with trucks.
#[test]
#[ignore = "timing"]
fn time_the_costs_of_a_large_mine() {
    use std::time::Instant;
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let mut csv = String::from("Strip,Block,waste (bcm),coal (t)\n");
    (1..=250).for_each(|strip| (1..=400).for_each(|b| csv.push_str(&format!("S{strip},B{b},5000,600\n"))));
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs,truck load\nPrestrip,waste,1,yes,waste\nCoal,coal,2,yes,coal\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nDigger,Prestrip,2000\nLoader,Coal,900\n");
    let units: String = (1..=8).map(|u| format!("EX{u},Digger,Site\n")).chain((1..=4).map(|u| format!("LD{u},Loader,Site\n"))).collect();
    let equipment = import(&mut s, "Equipment", &format!("unit,class,calendar\n{units}"));
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let trucks = import(&mut s, "Trucks", "fleet,from,trucks,calendar,waste,coal\n793F,,80,,90,200\n");
    let cycles = import(&mut s, "Cycles", "process,minutes\nPrestrip,20\nCoal,25\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.set", json!({ "schedule": id, "parts": { "trucks": trucks, "cycles": cycles } })).unwrap();
    s.run("schedule.make_part", json!({ "schedule": id, "part": "costs" })).unwrap();
    let costs = named(&s, "Base costs");
    rows(&mut s, costs, &COSTS, &[&["Haul", "truck hour", "", "", "", "460"], &["Digger", "unit hour", "Digger", "", "", "1500"], &["Loader", "unit hour", "Loader", "", "", "400"], &["Blast", "BCM", "", "all waste", "strip: S1-S125", "0.75"], &["Blast", "BCM", "", "all waste", "", "0.9"]]);
    run(&mut s, id);
    for turn in ["first", "again"] {
        let at = Instant::now();
        let v = page(&s, id);
        println!("page, {turn}, {} ms", at.elapsed().as_millis());
        near(&totals(&v)[3..], &[1.65 * 125.0 * 400.0 * 5000.0]);
    }
    let at = Instant::now();
    let dearer = CaseChange { part: "costs".into(), place: "row: 1".into(), column: "rate".into(), how: "to".into(), to: "500".into(), ..CaseChange::default() };
    let tried = schedule_try_changes(s.setups(), s.project(), id, &vec![vec![dearer]; 4]).unwrap();
    assert!(tried.iter().all(|t| t.figures.as_ref().is_some_and(|f| f.costs.len() == 4)));
    println!("four cases with costs, {} ms", at.elapsed().as_millis());
    rows(&mut s, costs, &COSTS, &[]);
    let at = Instant::now();
    schedule_try_changes(s.setups(), s.project(), id, &vec![vec![CaseChange { part: "trucks".into(), place: "row: 1".into(), column: "trucks".into(), how: "to".into(), to: "80".into(), ..CaseChange::default() }]; 4]).unwrap();
    println!("four with none, {} ms", at.elapsed().as_millis());
}
