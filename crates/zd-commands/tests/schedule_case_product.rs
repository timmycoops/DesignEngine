//! What each case's coal makes (decision 0137, CL4), against answers worked out by hand and against the scenario's own blend
//! with the same changes typed in. Tonnes by hand are held to 0.1 t, the solver's rounding; a case against the scenario to a
//! part in a thousand million, as both are the same blend and only their adding up differs.

use serde_json::json;
use zd_commands::builtin::{CaseChange, CaseFigures, CaseProduct, schedule_blend_view, schedule_case_numbers, schedule_case_places, schedule_cases, schedule_changes_said, schedule_compare_cases, schedule_setup, schedule_try_changes};
use zd_commands::Session;
use zd_core::{Body, ObjectId, Table};

const COAL: &str = "Scheduled\\Coal\\tonnes";
const CURVES: &str = "Seam,density,mass,ash\nU,1.4,60,8\n,,40,50\nL,1.4,50,12\n,,50,40\n";
const PRODUCTS: &str = "product,rank,quality,at least,at most\nCoking,1,ash,,10\nThermal,2,ash,,42\n";
const CASES: [&str; 7] = ["case", "change", "part", "where", "column", "how", "to"];
const LEVERS: [&str; 7] = ["lever", "part", "where", "column", "how", "low", "high"];

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

/// A table's rows set by some of its columns, its others left empty.
fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    let Body::Table(t) = &s.project().object(table).unwrap().body else { panic!("a table") };
    let others: Vec<String> = t.columns.iter().map(|c| c.name.clone()).filter(|c| !columns.contains(&c.as_str())).collect();
    let all: Vec<&str> = columns.iter().copied().chain(others.iter().map(String::as_str)).collect();
    let rows: Vec<Vec<&str>> = rows.iter().map(|r| r.iter().copied().chain(others.iter().map(|_| "")).collect()).collect();
    s.run("table.set_rows", json!({ "table": table, "columns": all, "rows": rows })).unwrap();
}

fn part_id(s: &Session, id: ObjectId, part: &str) -> Option<ObjectId> {
    schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == part).unwrap().id
}

fn part(s: &mut Session, id: ObjectId, part: &str) -> ObjectId {
    if part_id(s, id, part).is_none() {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    part_id(s, id, part).unwrap()
}

fn of(part: &str, place: &str, column: &str, how: &str, to: &str) -> CaseChange {
    CaseChange { part: part.into(), place: place.into(), column: column.into(), how: how.into(), to: to.into(), ..CaseChange::default() }
}

fn near(got: f64, want: f64, within: f64) {
    assert!((got - want).abs() <= within, "{got} is not {want}, within {within}");
}

/// `leaves` as the scenario Base, dug by `units` loaders of 500 t/h each round the clock from 30 January 2027, two days
/// before the month ends, its feed, products and washability given.
fn mine(s: &mut Session, leaves: &str, units: usize) -> ObjectId {
    let t = import(s, "Reserves", &format!("Strip,Block,Seam,{COAL} (t)\n{leaves}"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs\nCoal dig,{COAL},1,yes\n"));
    let of_units = |head: &str, row: &str| (1..=units).fold(format!("{head}\n"), |csv, k| csv + &row.replace('#', &k.to_string()) + "\n");
    let rates = import(s, "Rates", &of_units("unit,process,rate", "LD#,Coal dig,500"));
    let equipment = import(s, "Equipment", &of_units("unit,calendar", "LD#,Site"));
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-01-30,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(s, "Base");
    let (f, p, w) = (import(s, "F", "process\nCoal dig\n"), import(s, "P", PRODUCTS), import(s, "Washability", CURVES));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "feed": f, "products": p, "washability": w } })).unwrap();
    id
}

fn priced(s: &mut Session, id: ObjectId, csv: &str) {
    let prices = import(s, "Pr", csv);
    s.run("schedule.set", json!({ "schedule": id, "parts": { "prices": prices }, "made_by": "price" })).unwrap();
}

/// The mine of `schedule_blend.rs`, on one loader of twice the rate: January has 36 kt of U and 12 of L, February 12 of each.
fn small() -> (Session, ObjectId) {
    let mut s = session();
    let id = mine(&mut s, "S1,B1,U,36000\nS1,B1,L,24000\nS1,B2,U,12000\n", 1);
    let rates = part(&mut s, id, "rates");
    rows(&mut s, rates, &["unit", "process", "rate"], &[&["LD1", "Coal dig", "1000"]]);
    (s, id)
}

fn product(f: &CaseFigures) -> &CaseProduct {
    f.product.as_ref().unwrap_or_else(|| panic!("no product: {:?}", f.not_blended))
}

fn tries(s: &Session, id: ObjectId, sets: &[Vec<CaseChange>]) -> Vec<CaseFigures> {
    schedule_try_changes(s.setups(), s.project(), id, sets).unwrap().into_iter().map(|r| r.figures.unwrap_or_else(|| panic!("{:?}", r.refused))).collect()
}

/// U floats 60 % at 8 % ash and L 50 % at 12 %, and what sinks of L is 40 %. As it is January's coking is its 27.6 kt of
/// floats at 8.87 % and 1.04 of L's sinks, 28.64 kt at 10 %; February's 13.2 and 0.08.
///
/// - At 9 %: January's floats hold 244.8 of ash (in tens of tonnes), so x of the sinks: 244.8 + 40x = 9 (27.6 + x), 0.116129
///   kt, 27.716129 in all. February's floats are over 9 % already: 7.2 of U and y of L, 57.6 + 12y = 9 (7.2 + y), y = 2.4: 9.6 kt.
/// - It digs the same, so nothing else about it differs.
///
/// By price with both sold as thermal at $150 the 48 and 24 kt are worth $7.2 and $3.6 million; a fifth off is still over
/// coking's $100, so it's a fifth less money for the same coal.
#[test]
fn a_spec_and_a_price_come_to_what_they_would_by_hand() {
    let (mut s, id) = small();
    let tighter = vec![of("products", "product: Coking", "at most", "to", "9")];
    let runs = tries(&s, id, &[vec![], tighter.clone()]);
    let coking = |f: &CaseFigures| product(f).made[0].months.iter().map(|x| x.unwrap()).collect::<Vec<_>>();
    for (f, want) in runs.iter().zip([[28_640.0, 13_280.0], [27_716.129, 9_600.0]]) {
        assert_eq!((product(f).answer.as_str(), product(f).made.len(), product(f).worth.len()), ("ideal", 2, 0));
        coking(f).iter().zip(want).for_each(|(g, w)| near(*g, w, 0.1));
        assert_eq!((&f.done, f.finish_hour, &f.months), (&runs[0].done, 72.0, &runs[0].months), "what it digs is as it was");
    }

    priced(&mut s, id, "product,price\nCoking,100\nThermal,150\n");
    let runs = tries(&s, id, &[vec![], vec![of("prices", "product: Thermal", "price", "by %", "-20")]]);
    for (f, want) in runs.iter().zip([[7_200_000.0, 3_600_000.0], [5_760_000.0, 2_880_000.0]]) {
        product(f).worth.iter().zip(want).for_each(|(g, w)| near(g.unwrap(), w, 20.0));
        near(product(f).made[1].months[0].unwrap(), 48_000.0, 0.1);
    }

    // As levers: what each moves, the most first, and kept as it was found.
    let (levers, cases) = (part(&mut s, id, "levers"), part(&mut s, id, "cases"));
    rows(&mut s, levers, &LEVERS, &[&["Thermal price", "prices", "product: Thermal", "price", "by %", "-20", "10"], &["Dig rate", "rates", "", "rate", "by %", "-50", ""]]);
    rows(&mut s, cases, &CASES, &[&["Tight", "", "products", "product: Coking", "at most", "to", "9"], &["No such cut", "", "plant", "", "density", "to", "1.5"]]);
    let said = s.run("schedule.run_cases", json!({ "schedule": id })).unwrap().messages.join("\n");
    let v = schedule_cases(s.setups(), s.project(), id).unwrap();
    let base = v.base.as_ref().unwrap();
    near(base.measures.as_ref().unwrap().product.unwrap(), 72_000.0, 0.1);
    near(base.measures.as_ref().unwrap().worth.unwrap(), 10_800_000.0, 20.0);
    assert_eq!(v.ranked["worth"], ["Thermal price"], "{:?}", v.ranked);
    assert_eq!(v.levers[0].low.as_ref().unwrap().run.figures.as_ref(), Some(&runs[1]), "kept as it was found");
    assert_eq!(v.cases[1].run.as_ref().unwrap().run.refused.as_deref(), Some("the scenario has no Plant to change"));
    assert!(said.contains("Thermal price, low: ends 2027-02-02 00:00, the same day"), "{said}");

    // Another price typed in, and they say so; the blend turned off, and there's no product to say.
    assert_eq!((v.changed, v.to_run), (None, 0));
    let prices = part(&mut s, id, "prices");
    rows(&mut s, prices, &["product", "price"], &[&["Coking", "100"], &["Thermal", "155"]]);
    let v = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert_eq!((v.changed.as_deref(), v.to_run), (Some("Pr"), v.runs));
    s.run("schedule.set", json!({ "schedule": id, "blend": "off" })).unwrap();
    assert!(tries(&s, id, &[vec![]])[0].product.is_none());
}

/// Other washability and another reserves table (CL5), by hand on the same mine at 10 % ash (tonnes, ash in tens of tonnes).
///
/// - U floating at 6 % and not 8: January's floats are 21.6 kt of U and 6 of L, 201.6 of ash, so x of L's sinks at 40 %:
///   201.6 + 40x = 10 (27.6 + x), 2.48, 30.08 kt in all. February's are 7.2 and 6, 115.2, and 0.56: 13.76 kt. It digs the same.
/// - A table of 30 kt of U alone, dug in 30 h of January: 18 kt of floats at 8 % and x of its sinks at 50 %:
///   144 + 50x = 10 (18 + x), 0.9: 18.9 kt.
#[test]
fn other_coal_and_other_curves_come_to_what_they_would_by_hand() {
    let (mut s, id) = small();
    let curves = import(&mut s, "Cleaner", "Seam,density,mass,ash\nU,1.4,60,6\n,,40,50\nL,1.4,50,12\n,,50,40\n");
    let survey = import(&mut s, "Resurvey", &format!("Strip,Block,Seam,{COAL} (t)\nS1,B1,U,30000\n"));
    s.run("table.levels", json!({ "table": survey, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let swaps = [of("washability", "", "", "use", "Cleaner"), of("table", "", "", "use", "Resurvey")];
    let runs = tries(&s, id, &[vec![], vec![swaps[0].clone()], vec![swaps[1].clone()]]);
    for (f, want) in runs[1..].iter().zip([vec![30_080.0, 13_760.0], vec![18_900.0]]) {
        let coking = &product(f).made[0].months;
        assert_eq!(coking.len(), want.len());
        coking.iter().zip(want).for_each(|(g, w)| near(g.unwrap(), w, 0.1));
    }
    assert_eq!((&runs[1].done, runs[1].finish_hour), (&runs[0].done, 72.0));
    near(runs[2].finish_hour, 30.0, 1e-6);

    // Run as cases, the curves changed put the one that uses them out of date by name.
    let cases = part(&mut s, id, "cases");
    rows(&mut s, cases, &CASES, &[&["Cleaner coal", "", "washability", "", "", "use", "Cleaner"], &["Survey", "", "table", "", "", "use", "Resurvey"]]);
    s.run("schedule.run_cases", json!({ "schedule": id })).unwrap();
    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert_eq!(view.changed, None);
    assert!(view.cases.iter().zip(&runs[1..]).all(|(c, f)| c.run.as_ref().unwrap().run.figures.as_ref() == Some(f)), "kept as they were found");
    rows(&mut s, curves, &["Seam", "density", "mass", "ash"], &[&["U", "1.4", "60", "7"], &["", "", "40", "50"], &["L", "1.4", "50", "12"], &["", "", "50", "40"]]);
    let view = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert_eq!(view.cases.iter().map(|c| c.run.as_ref().unwrap().used_changed.as_deref()).collect::<Vec<_>>(), [Some("Cleaner"), None]);
    assert_eq!((view.changed, view.to_run), (None, 1));
}

/// A pit that runs into April: 6 strips of 4 blocks, U over L, two loaders; its plant washes slower than they dig, so it runs on
/// past the pit, on its own calendar, off its own piles; its products are made by price, one price from a parameter table
/// by a calculated column.
fn pit(rate: &str) -> (Session, ObjectId) {
    let mut s = session();
    let leaves: String = (0..48usize).map(|i| format!("S{},B{},{},{}\n", i / 8 + 1, i / 2 % 4 + 1, ["U", "L"][i % 2], 20_000 + (i * 104_729) % 15_013)).collect();
    let id = mine(&mut s, &leaves, 2);
    priced(&mut s, id, "product,from,price,quality,base,off per 1\nCoking,,180,ash,10,4\nThermal,,95,,,\nThermal,2027-03-01,105,,,\n");
    let calendars = part(&mut s, id, "calendars");
    rows(&mut s, calendars, &["calendar", "from", "hours", "availability", "utilisation"], &[&["Site", "2027-01-30", "24", "90", "95"], &["Plant", "2027-01-30", "24", "90", "80"]]);
    let plant = part(&mut s, id, "plant");
    rows(&mut s, plant, &["density", "shortest campaign", "most changes", "products a wash", "feed rate", "calendar", "wash cost"], &[&["1.45", "1", "4", "1", rate, "Plant", "5"], &["1.6", "", "", "", "", "", ""]]);
    if !rate.is_empty() {
        let piles = part(&mut s, id, "stockpiles");
        rows(&mut s, piles, &["pile", "kind", "start", "room", "trains"], &[&["U", "ROM", "15000", "", ""], &["Coking", "Product", "", "", "300000"]]);
    }
    (s, id)
}

/// Cells of a part typed over, as a planner would: (row from 1, column, words).
fn typed(s: &mut Session, id: ObjectId, name: &str, cells: &[(usize, &str, &str)]) {
    let table = part(s, id, name);
    let Body::Table(t) = &s.project().object(table).unwrap().body else { panic!("a table") };
    let t: Table = (**t).clone();
    let columns: Vec<String> = t.columns.iter().map(|c| c.name.clone()).collect();
    let word = |c: &zd_core::TableColumn, r: usize| match &c.values {
        zd_core::ColumnValues::Number(v) => v[r].map(|x| x.to_string()).unwrap_or_default(),
        zd_core::ColumnValues::Text(v) => v[r].clone().unwrap_or_default(),
    };
    let mut rows: Vec<Vec<String>> = (0..t.rows()).map(|r| t.columns.iter().map(|c| word(c, r)).collect()).collect();
    for (row, column, to) in cells {
        rows[row - 1][columns.iter().position(|c| c == column).unwrap_or_else(|| panic!("no {column} in {name}"))] = to.to_string();
    }
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
}

/// What the scenario's Blend page counts, by its periods: each product's tonnes, and what they're worth.
fn counted(s: &Session, id: ObjectId) -> (Vec<Vec<f64>>, Vec<f64>) {
    let v = schedule_blend_view(s.project(), id).unwrap();
    let made = (0..v.products.len()).map(|k| v.periods.iter().map(|p| p.made[k].plan.as_ref().map_or(p.made[k].tonnes, |m| m.tonnes)).collect()).collect();
    let worth = v.periods.iter().map(|p| p.made.iter().map(|m| m.plan.as_ref().map_or(m.value, |x| x.value)).sum::<f64>() - p.washing.as_ref().map_or(0.0, |w| w.plan.unwrap_or(w.ideal))).collect();
    (made, worth)
}

type Typed = &'static [(&'static str, &'static [(usize, &'static str, &'static str)])];

/// Every kind of change that reaches the blend, and the same typed into the setup.
fn every_kind() -> Vec<(&'static str, Vec<CaseChange>, Typed)> {
    vec![
        ("none", vec![], &[]),
        ("a spec", vec![of("products", "product: Coking", "at most", "by %", "-5")], &[("products", &[(1, "at most", "9.5")])]),
        ("a price on every date", vec![of("prices", "product: Thermal", "price", "by %", "20")], &[("prices", &[(2, "price", "114"), (3, "price", "126")])]),
        ("a price from a date", vec![of("Prices", "product: Thermal; from: 2027-03-01", "price", "to", "190")], &[("prices", &[(3, "price", "190")])]),
        ("what comes off for ash", vec![of("prices", "quality: ash", "off per 1", "by", "-8")], &[("prices", &[(1, "off per 1", "-4")])]),
        ("the feed rate", vec![of("plant", "", "feed rate", "by %", "-10")], &[("plant", &[(1, "feed rate", "720")])]),
        ("a density and the wash cost", vec![of("plant", "density: 1.6", "density", "by", "-0.1"), of("plant", "", "wash cost", "to", "9")], &[("plant", &[(2, "density", "1.5"), (1, "wash cost", "9")])]),
        ("a pile and the trains", vec![of("stockpiles", "pile: U", "start", "by", "10000"), of("stockpiles", "", "trains", "by %", "-30")], &[("stockpiles", &[(1, "start", "25000"), (2, "trains", "210000")])]),
        ("a dig rate", vec![of("rates", "unit: LD1", "rate", "by %", "30")], &[("rates", &[(1, "rate", "650")])]),
        ("the plant's hours", vec![of("calendars", "calendar: Plant", "utilisation", "by", "5")], &[("calendars", &[(2, "utilisation", "85")])]),
        ("a dig rate and a spec", vec![of("rates", "", "rate", "by", "-60"), of("products", "product: Thermal", "at most", "to", "30")], &[("rates", &[(1, "rate", "440"), (2, "rate", "440")]), ("products", &[(2, "at most", "30")])]),
    ]
}

/// Each kind on one scenario, its product by month against that scenario's Blend page with the change typed in, run and
/// blended by month: the plan the plant can run on its hours and piles, on past the pit.
#[test]
fn a_case_makes_what_the_scenario_with_its_changes_typed_in_makes() {
    let all = every_kind();
    let (mut s, id) = pit("800");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    s.run("schedule.blend", json!({ "schedule": id, "by": "month" })).unwrap();
    let figures = tries(&s, id, &all.iter().map(|k| k.1.clone()).collect::<Vec<_>>());
    let mut different = std::collections::BTreeSet::new();
    for ((what, _, cells), f) in all.iter().zip(&figures) {
        let (mut t, tid) = pit("800");
        cells.iter().for_each(|(part, cells)| typed(&mut t, tid, part, cells));
        t.run("schedule.run", json!({ "schedule": tid })).unwrap();
        t.run("schedule.blend", json!({ "schedule": tid, "by": "month" })).unwrap();
        let (made, worth) = counted(&t, tid);
        let mine = product(f);
        assert_eq!(mine.answer, "plan", "{what}");
        for (a, b) in mine.made.iter().map(|m| &m.months).chain([&mine.worth]).zip(made.iter().chain([&worth])) {
            assert!(a.len() == f.months.len() && a.len() >= b.len(), "{what}: {} months of {}", a.len(), b.len());
            a.iter().map(|x| x.unwrap()).enumerate().for_each(|(k, x)| near(x, b.get(k).copied().unwrap_or(0.0), 1e-9 * worth.iter().sum::<f64>().max(1.0)));
        }
        different.insert(mine.worth.iter().map(|x| x.unwrap()).sum::<f64>().to_bits());
        assert!(f.done.iter().chain(&f.fields).all(|s| s.months.len() == f.months.len()) && f.waiting.len() == f.months.len());
    }
    assert!(different.len() >= all.len() - 1, "the changes change it: {} of {}", different.len(), all.len());
    assert!(figures[0].done[0].months.last().unwrap().is_none(), "the plant runs on past the pit: {:?}", figures[0].months);
}

/// By quarter, with no hours to run the plant by: what the quarter makes is spread over its months by their days, 2, 28 and 31
/// of 61, and every quarter's months add up to it.
#[test]
fn a_quarter_is_spread_over_its_months() {
    let (mut s, id) = pit("");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    s.run("schedule.blend", json!({ "schedule": id, "by": "quarter" })).unwrap();
    let f = tries(&s, id, &[vec![]]).remove(0);
    let (made, worth) = counted(&s, id);
    for (mine, hand) in product(&f).made.iter().map(|m| &m.months).chain([&product(&f).worth]).zip(made.iter().chain([&worth])) {
        for (k, days) in [2.0, 28.0, 31.0].iter().enumerate() {
            near(mine[k].unwrap(), hand[0] * days / 61.0, 1e-9 * hand[0].abs().max(1.0));
        }
        near(mine.iter().flatten().sum(), hand.iter().sum(), 1e-9 * hand.iter().sum::<f64>().max(1.0));
    }
}

/// A case whose coal can't be blended is still scheduled, and says why it makes nothing; and one made a scenario, run and
/// blended makes what the case did.
#[test]
fn a_case_that_cant_be_blended_says_why_and_one_made_a_scenario_makes_the_same() {
    let (mut s, id) = pit("800");
    let runs = tries(&s, id, &[vec![], vec![of("plant", "density: 1.6", "density", "to", "5")], vec![of("products", "", "at most", "to", "2")]]);
    assert_eq!(runs[1].not_blended.as_deref(), Some("plant row 2: density is 5: from 1 to 3, like 1.45"));
    assert!(runs[1].product.is_none() && runs[1].done == tries(&s, id, &[vec![]])[0].done.iter().map(|d| zd_commands::builtin::CaseSeries { months: d.months[..runs[1].months.len()].to_vec(), ..d.clone() }).collect::<Vec<_>>());
    near(product(&runs[2]).made.iter().flat_map(|m| &m.months).flatten().sum(), 0.0, 0.1);

    let cases = part(&mut s, id, "cases");
    rows(&mut s, cases, &CASES, &[&["Better", "", "prices", "product: Thermal", "price", "by %", "20"], &["Better", "", "plant", "", "feed rate", "by %", "10"], &["Better", "", "rates", "", "rate", "by %", "10"]]);
    s.run("schedule.run_cases", json!({ "schedule": id })).unwrap();
    let v = schedule_cases(s.setups(), s.project(), id).unwrap();
    let case = v.cases[0].run.as_ref().unwrap().run.figures.clone().unwrap();
    s.run("schedule.make_case_scenario", json!({ "schedule": id, "case": "Better", "name": "Better plan" })).unwrap();
    let made = named(&s, "Better plan");
    s.run("schedule.run", json!({ "schedule": made })).unwrap();
    s.run("schedule.blend", json!({ "schedule": made })).unwrap();
    let (tonnes, worth) = counted(&s, made);
    for (mine, hand) in product(&case).made.iter().map(|m| &m.months).chain([&product(&case).worth]).zip(tonnes.iter().chain([&worth])) {
        near(mine.iter().flatten().sum(), hand.iter().sum(), 1e-9 * hand.iter().sum::<f64>().max(1.0));
    }

    // Compared: three changes in turn add up to the difference, of what's made and of what it's worth.
    let c = schedule_compare_cases(s.setups(), s.project(), id, "", "Better", true).unwrap();
    // Asked for without it, the same schedules and no product yet.
    let first = schedule_compare_cases(s.setups(), s.project(), id, "", "Better", false).unwrap();
    assert!(first.to_blend && !c.to_blend && first.dug == c.dug);
    assert!(first.runs.iter().zip(&c.runs).all(|(a, b)| a.run.figures.as_ref().unwrap().product.is_none() && a.measures.as_ref().unwrap().later == b.measures.as_ref().unwrap().later));
    let measures: [fn(&zd_commands::builtin::CaseMeasures) -> Option<f64>; 2] = [|m| m.product, |m| m.worth];
    for of in measures {
        let at = |k: usize| of(c.runs[k].measures.as_ref().unwrap()).unwrap();
        near(c.bridge.iter().map(|b| at(b.to) - at(b.from)).sum(), at(1) - at(0), 1e-6 * at(0));
    }
    // Every tonne is made in the first twelve months either way, so what differs is what it's worth.
    let worth = |k: usize| c.runs[k].measures.as_ref().unwrap().worth.unwrap();
    assert!(worth(1) > worth(0));
}

/// The levers a scenario with a blend starts with, and every number of its products, prices, plant and piles: it moves on every
/// row offered, but one that's empty.
#[test]
fn a_blend_s_numbers_are_levers() {
    let (mut s, id) = pit("800");
    let levers = part(&mut s, id, "levers");
    let v = schedule_cases(s.setups(), s.project(), id).unwrap();
    let names: Vec<&str> = v.levers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names[names.len() - 5..], ["Plant feed rate", "Coking ash at most", "Thermal ash at most", "Coking price", "Thermal price"], "{names:?}");
    assert!(v.levers.iter().flat_map(|l| l.low_said.iter().chain(&l.high_said)).all(|x| x.refused.is_none()), "{:?}", v.levers);
    assert_eq!(v.levers.last().unwrap().high_said[0].said.as_deref(), Some("Prices: price on 2 rows, the first 95 to 104.5"));
    let _ = levers;

    let numbers = schedule_case_numbers(s.setups(), s.project(), id).unwrap();
    let mut tried = 0;
    for n in numbers.iter().filter(|n| ["products", "prices", "plant", "stockpiles"].contains(&n.part.as_str())) {
        for (row, &c) in (0..n.rows.len()).flat_map(|r| n.numbers.iter().map(move |c| (r, c))) {
            for p in schedule_case_places(s.setups(), s.project(), id, &n.part, row).unwrap() {
                let said = schedule_changes_said(s.setups(), s.project(), id, &[of(&n.part, &p.place, &n.columns[c], "by", "1")]).unwrap().remove(0);
                let none = p.rows.iter().all(|&r| n.rows[r][c].is_empty());
                assert_eq!(said.refused.is_some(), none, "{} {p:?} {}: {said:?}", n.part, n.columns[c]);
                tried += 1;
            }
        }
    }
    assert!(tried > 40, "{tried}");
    let refused = |c: CaseChange| schedule_changes_said(s.setups(), s.project(), id, &[c]).unwrap().remove(0).refused.unwrap_or_default();
    assert_eq!(refused(of("prices", "product: Coking", "price", "by", "-500")), "Prices: price 180 to -320 is below zero");
}

/// Cases of a big mine's coal, 48,000 leaves of 12 seams in 4 pits, five qualities and four products: how long side by side with
/// the blend off, on perfect cuts, and by a plant with hours and piles. Run with `cargo test --release -p zd-commands --test
/// schedule_case_product -- --ignored timing --nocapture`.
#[test]
#[ignore = "a timing"]
fn timing_cases_of_a_big_mine_blended() {
    let mut s = session();
    let mut csv = format!("Pit,Strip,Block,Seam,{COAL} (t)\n");
    for (pit, strip, block, seam) in (0..4).flat_map(|p| (0..25).flat_map(move |s| (0..40).flat_map(move |b| (0..12).map(move |m| (p, s, b, m))))) {
        csv.push_str(&format!("P{pit},S{strip},B{block},M{seam},{}\n", 3_000 + (pit * 37 + strip * 101 + block * 13 + seam * 271) % 2_000));
    }
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nCoal dig,{COAL},1,yes\n"));
    let rates = import(&mut s, "Rates", &format!("unit,process,where,rate\n{}", (0..4).map(|p| format!("LD{p},Coal dig,pit: P{p},1100\n")).collect::<String>()));
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nLD0,Site\nLD1,Site\nLD2,Site\nLD3,Site\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    let mut curves = "Pit,Seam,density,mass,ash,vm,cv,sulphur,phos\n".to_string();
    for (p, m, f) in (0..4).flat_map(|p| (0..12).flat_map(move |m| (0..12).map(move |f| (p, m, f)))) {
        let x = f64::from(f);
        let to = if f == 11 { String::new() } else { format!("{:.2}", 1.3 + 0.05 * x) };
        let mass = if f == 0 { 20.0 + f64::from(m) } else { (80.0 - f64::from(m)) / 11.0 };
        let (pit, seam) = if f == 0 { (format!("P{p}"), format!("M{m}")) } else { Default::default() };
        curves.push_str(&format!("{pit},{seam},{to},{mass},{},{},{},{},{}\n", 4.0 + f64::from(p) * 0.7 + f64::from(m) * 0.3 + x * 6.5, 30.0 - x, 33.0 - x * 2.1, 0.4 + 0.05 * x, 0.02 + 0.004 * x));
    }
    let products = "product,rank,quality,at least,at most,efficiency\nHard coking,1,ash,,8.5,97\nHard coking,,vm,26,,\nHard coking,,phos,,0.03,\nSemi soft,2,ash,,10,97\nPCI,3,ash,,14,97\nPCI,,sulphur,,0.55,\nThermal,4,ash,,28,98\nThermal,,cv,22,,\n";
    let (f, p, w) = (import(&mut s, "F", "process,source,feed group\nCoal dig,\"Pit, Seam\",Seam\n"), import(&mut s, "P", products), import(&mut s, "W", &curves));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "feed": f, "products": p, "washability": w }, "blend": "off" })).unwrap();
    let cases = part(&mut s, id, "cases");
    let timed = |s: &mut Session, what: &str| {
        for (kind, change) in [("ash limits", ["products", "product: Hard coking", "at most", "by %"]), ("dig rates", ["rates", "", "rate", "by %"])] {
            let all: Vec<Vec<String>> = (0..10).map(|k| [vec![format!("Case {k}"), String::new()], change.map(String::from).to_vec(), vec![format!("{}", f64::from(k) - 4.5)]].concat()).collect();
            s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": all })).unwrap();
            let started = std::time::Instant::now();
            let said = s.run("schedule.run_cases", json!({ "schedule": id })).unwrap().messages[0].clone();
            println!("{what}, 10 cases of {kind} with the scenario: {:.1} s ({said})", started.elapsed().as_secs_f64());
            let v = schedule_cases(s.setups(), s.project(), id).unwrap();
            assert!(v.cases.iter().all(|c| c.run.as_ref().unwrap().run.figures.as_ref().unwrap().not_blended.is_none()));
        }
    };
    timed(&mut s, "blend off");
    s.run("schedule.set", json!({ "schedule": id, "blend": "automatic" })).unwrap();
    timed(&mut s, "perfect cuts");
    let plant = part(&mut s, id, "plant");
    rows(&mut s, plant, &["density", "shortest campaign", "most changes", "products a wash", "feed rate"], &[&["1.45", "1", "4", "1", "4500"]]);
    let started = std::time::Instant::now();
    tries(&s, id, &[vec![]]);
    println!("one by a plant with hours: {:.1} s", started.elapsed().as_secs_f64());
    timed(&mut s, "a plant with hours");
    // The slowest there is: three densities and coal kept on piles.
    rows(&mut s, plant, &["density", "shortest campaign", "most changes", "products a wash", "feed rate"], &[&["1.45", "1", "4", "2", "4500"], &["1.55", "", "", "", ""], &["1.7", "", "", "", ""]]);
    let started = std::time::Instant::now();
    tries(&s, id, &[vec![]]);
    println!("one at three densities: {:.1} s", started.elapsed().as_secs_f64());
    let three = [["C", "Rate", "rates", "", "rate", "by %", "5"], ["C", "Ash", "products", "product: Hard coking", "at most", "by %", "5"], ["C", "Plant", "plant", "", "feed rate", "by %", "5"]];
    s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": three })).unwrap();
    let c = schedule_compare_cases(s.setups(), s.project(), id, "", "C", true).unwrap();
    println!("compared at three densities, three changes: {:.1} s, {} runs", c.ms / 1e3, c.runs.len());
}
