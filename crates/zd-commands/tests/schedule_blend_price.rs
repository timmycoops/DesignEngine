//! A scenario's products made by price through the commands (decision 0135, "Product pricing plan" PC1), against answers
//! worked out by hand. Tonnes are held to 0.1 t and money to $20, what 0.1 t sells for and the solver's rounding.
//!
//! The mine of `schedule_blend.rs`: January has 36 kt of U and 12 of L, February 12 of each. U floats 60 % at 8 % ash at
//! 1.4 and sinks 40 % at 50 %; L floats 50 % at 12 % and sinks 50 % at 40 %. Coking is ash at most 10, Thermal at most 42.

use serde_json::json;
use zd_commands::builtin::{BlendWay, schedule_blend_state, schedule_blend_view, schedule_setup, schedule_try_prices};
use zd_commands::{RunRecord, Session};
use zd_core::{Body, ColumnValues, ObjectId, Table};

const COAL: &str = "Scheduled\\Coal\\tonnes";
const CURVES: &str = "Seam,density,mass,ash\nU,1.4,60,8\n,,40,50\nL,1.4,50,12\n,,50,40\n";
const PRODUCTS: &str = "product,rank,quality,at least,at most\nCoking,1,ash,,10\nThermal,2,ash,,42\n";
const DOLLARS: f64 = 20.0;

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn table<'a>(s: &'a Session, name: &str) -> &'a Table {
    let o = s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}"));
    let Body::Table(t) = &o.body else { panic!("{name} isn't a table") };
    t
}

fn numbers(t: &Table, column: &str) -> Vec<Option<f64>> {
    match &t.column(column).unwrap_or_else(|| panic!("no {column}")).values {
        ColumnValues::Number(v) => v.clone(),
        ColumnValues::Text(_) => panic!("{column} is words"),
    }
}

fn words(t: &Table, column: &str) -> Vec<String> {
    match &t.column(column).unwrap_or_else(|| panic!("no {column}")).values {
        ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        ColumnValues::Number(_) => panic!("{column} is numbers"),
    }
}

fn near(got: &[Option<f64>], want: &[f64], within: f64) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g.unwrap_or(f64::NAN) - w).abs() <= within, "{got:?} is not {want:?}");
    }
}

/// The mine above as the scenario Base, run. `extra` adds columns to the reserves: their header, then each leaf's.
fn mine(s: &mut Session, extra: [&str; 4]) -> ObjectId {
    let mut csv = format!("Strip,Block,Seam,{COAL} (t){}\n", extra[0]);
    for (leaf, more) in ["S1,B1,U,36000", "S1,B1,L,24000", "S1,B2,U,12000"].iter().zip(&extra[1..]) {
        csv.push_str(&format!("{leaf}{more}\n"));
    }
    let t = import(s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs\nCoal dig,{COAL},1,yes\n"));
    let rates = import(s, "Rates", "unit,process,rate\nLD1,Coal dig,1000\n");
    let equipment = import(s, "Equipment", "unit,calendar\nLD1,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-01-30,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    id
}

/// The scenario's blender tables given, and its products made by `by`.
fn given(s: &mut Session, id: ObjectId, products: &str, prices: &str, by: &str) {
    let (f, p, w) = (import(s, "F", "process\nCoal dig\n"), import(s, "P", products), import(s, "Washability", CURVES));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "feed": f, "products": p, "washability": w } })).unwrap();
    priced(s, id, prices, by);
}

fn priced(s: &mut Session, id: ObjectId, prices: &str, by: &str) {
    let prices = import(s, "Pr", prices);
    s.run("schedule.set", json!({ "schedule": id, "parts": { "prices": prices }, "made_by": by })).unwrap();
}

fn blend(s: &mut Session, id: ObjectId) -> RunRecord {
    s.run("schedule.blend", json!({ "schedule": id })).unwrap()
}

fn refused(s: &mut Session, id: ObjectId) -> String {
    s.run("schedule.blend", json!({ "schedule": id })).unwrap_err().to_string()
}

fn all_said(said: &RunRecord, lines: &[&str]) {
    let said = said.messages.join("\n");
    for line in lines {
        assert!(said.contains(line), "{line}\nis not in\n{said}");
    }
}

/// The plant at 1.45, washing 1,000 t an hour with none under a day, at a wash cost.
fn plant_is(s: &mut Session, id: ObjectId, rate: &str, cost: &str) {
    let part = |s: &Session| if let Body::Schedule(sc) = &s.project().object(id).unwrap().body { sc.plant } else { None };
    if part(s).is_none() {
        s.run("schedule.make_part", json!({ "schedule": id, "part": "plant" })).unwrap();
    }
    let row = ["1.45", "1", "4", "1", rate, "", "", "", "", cost, ""];
    s.run("table.set_rows", json!({ "table": part(s).unwrap(), "columns": ["density", "shortest campaign", "most changes", "products a wash", "feed rate", "calendar", "rom moisture", "product moisture", "reject moisture", "wash cost", "note"], "rows": [row] })).unwrap();
}

/// January, thermal at $150 and coking at $100: all 48 kt is thermal, at 1,204.8 / 48 = 25.1 % ash. In February thermal is
/// at $90, and what makes the most is all 24 kt sold: x of coking at 10 % leaves 609.6 - 10x of ash in 24 - x of
/// thermal, at 42 %, so x = 398.4 / 32 = 12.45 kt. One more % for coking makes 398.4 / 32^2 = 0.389 kt more of it, each $10
/// dearer: $3,890.63. For thermal it's (609.6 - 240) / 32^2 kt: $3,609.38.
#[test]
fn a_price_holds_from_its_date() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    given(&mut s, id, PRODUCTS, "product,from,price\nCoking,,100\nThermal,,150\nThermal,2027-02-01,90\n", "price");
    let said = blend(&mut s, id);
    all_said(&said, &["the most money it allows at the specs", "it is worth $9,484,500: products sell for $9,484,500 and washing costs $0, $131.73 a tonne of coal dug", "washing is taken to cost nothing"]);
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Tonnes"), &[0.0, 48_000.0, 12_450.0, 11_550.0], 0.1);
    near(&numbers(t, "Price"), &[100.0, 150.0, 100.0, 90.0], 0.0);
    near(&numbers(t, "Value"), &[0.0, 7_200_000.0, 1_245_000.0, 1_039_500.0], DOLLARS);
    assert_eq!(words(t, "Why")[0], "none made: it doesn't pay, or its coal meets its specs one at a time and not together");
    assert_eq!(words(t, "Why")[1..3], ["all that pays", "held back by ash at most 10"]);
    let t = table(&s, "Base blend specs");
    near(&numbers(t, "Worth of easing by one")[2..], &[398_400.0 / 1_024.0 * 10.0, 369_600.0 / 1_024.0 * 10.0], 0.1);
    let v = schedule_blend_view(s.project(), id).unwrap();
    assert!(v.by_price && !v.planned && v.qualities.len() == 1);
}

/// The same made by rank is as it was with no prices, and is valued: thermal's $150 is for 25 % ash and $1 comes off for each
/// one over, so at 42 % it's $133.
#[test]
fn a_blend_by_rank_is_valued_too() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    let prices = "product,price,quality,base,off per 1\nCoking,100,,,\nThermal,150,ash,25,1\n";
    given(&mut s, id, PRODUCTS, prices, "rank");
    blend(&mut s, id);
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Tonnes"), &[28_640.0, 6_200.0, 13_280.0, 7_400.0], 0.1);
    near(&numbers(t, "Value"), &[2_864_000.0, 6_200.0 * 133.0, 1_328_000.0, 7_400.0 * 133.0], DOLLARS);
    assert_eq!(t.column("Highest cut costs").unwrap().unit, "t");
    assert!(!schedule_blend_view(s.project(), id).unwrap().by_price);
    assert_eq!(schedule_setup(s.project(), id).unwrap().made_by, "rank");
    assert_eq!(schedule_blend_state(s.project(), id).unwrap().changed, None);

    // By price all of it's thermal, at 25.1 and 25.4 %. The change alone makes the blend old, and so does going back.
    s.run("schedule.set", json!({ "schedule": id, "made_by": "price" })).unwrap();
    assert_eq!(schedule_blend_state(s.project(), id).unwrap().changed.as_deref(), Some("its products are made by price now"));
    assert_eq!(schedule_setup(s.project(), id).unwrap().made_by, "price");
    blend(&mut s, id);
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Value"), &[0.0, 48_000.0 * 149.9, 0.0, 24_000.0 * 149.6], DOLLARS);
    assert_eq!(schedule_blend_state(s.project(), id).unwrap().changed, None);
    s.run("schedule.set", json!({ "schedule": id, "made_by": "rank" })).unwrap();
    assert_eq!(schedule_blend_state(s.project(), id).unwrap().changed.as_deref(), Some("its products are made by rank now"));

    // A copy has its own prices and the same choice.
    s.run("schedule.set", json!({ "schedule": id, "made_by": "price" })).unwrap();
    s.run("schedule.copy", json!({ "schedule": id, "name": "Dearer" })).unwrap();
    let part = |id: ObjectId| if let Body::Schedule(sc) = &s.project().object(id).unwrap().body { (sc.prices, sc.made_by.clone()) } else { unreachable!() };
    let copy = part(s.project().objects().find(|o| o.name == "Dearer").unwrap().id);
    assert!(copy.0.is_some() && copy.0 != part(id).0 && copy.1 == "price");
}

/// 10 kt a month of coking wanted is 2 / 31 of it in January, 645.2 t, though thermal sells for more: the rest is thermal, 47,354.8 t.
/// 500 kt a month is more than there is: by rank January makes 28.64 of the 32.26 kt and February 13.28 of 500.
#[test]
fn a_contract_comes_before_the_price() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    let products = |least: &str, most: &str| format!("product,rank,quality,at most,least tonnes,most tonnes\nCoking,1,ash,10,{least},\nThermal,2,ash,42,,{most}\n");
    let prices = "product,price\nCoking,100\nThermal,150\n";
    given(&mut s, id, &products("10000", ""), prices, "price");
    blend(&mut s, id);
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Tonnes"), &[20_000.0 / 31.0, 48_000.0 - 20_000.0 / 31.0, 10_000.0, 14_000.0], 0.1);
    near(&numbers(t, "Least tonnes")[..1], &[20_000.0 / 31.0], 1e-6);

    given(&mut s, id, &products("500000", ""), prices, "rank");
    all_said(&blend(&mut s, id), &["Coking is short of its least of 500,000 t a month in 2 periods, by 490,338 t, first 2027-01"]);

    // No more thermal than sells: 62 kt a month is 4 kt of January's, by rank too, which has 6.2 kt to make.
    given(&mut s, id, &products("", "62000"), prices, "rank");
    blend(&mut s, id);
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Tonnes")[..2], &[28_640.0, 4_000.0], 0.1);
    assert_eq!(words(t, "Why")[1], "held back by the most that sells, 4,000 t");
}

/// The plant floats 21.6 kt of January's U, and its 12 kt of L is under a day's campaign, so waits: February floats 7.2
/// and 12 kt. All of it sells best as thermal at $150: 40.8 kt less $5 on each of the 72 kt washed.
#[test]
fn the_plan_by_price_pays_for_its_washing() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    given(&mut s, id, PRODUCTS, "product,price\nCoking,100\nThermal,150\n", "price");
    plant_is(&mut s, id, "1000", "5");
    let said = blend(&mut s, id);
    all_said(&said, &["the campaign plan is worth $5,760,000: products sell for $6,120,000 and washing costs $360,000, $80.00 a tonne of coal dug; a perfect cut is worth $10,440,000", "the plan by price is worth $5,760,000 and by rank ", ": the one by price is kept"]);
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Plan tonnes"), &[0.0, 21_600.0, 0.0, 19_200.0], 0.1);
    near(&numbers(t, "Plan value"), &[0.0, 3_240_000.0, 0.0, 2_880_000.0], DOLLARS);
    let t = table(&s, "Base blend coal");
    near(&numbers(t, "Plan wash cost"), &[180_000.0, 0.0, 60_000.0, 120_000.0], 1.0);
    near(&numbers(t, "Wash cost"), &[180_000.0, 60_000.0, 60_000.0, 60_000.0], 1.0);
    near(&numbers(table(&s, "Base blend plant"), "Kept for later"), &[0.0, 0.0], 0.1);
    let v = schedule_blend_view(s.project(), id).unwrap();
    assert!(v.by_price && v.plan_by_price && v.valued);
    // The page has each answer's money: a perfect cut of 48 and 24 kt all sold as thermal, then what's planned.
    let sum = |f: &dyn Fn(&zd_commands::builtin::BlendPeriod) -> f64| v.periods.iter().map(f).sum::<f64>();
    let money = |got: f64, want: f64| assert!((got - want).abs() <= DOLLARS, "{got} is not {want}");
    money(sum(&|p| p.made.iter().map(|m| m.value).sum()), 10_800_000.0);
    money(sum(&|p| p.washing.as_ref().unwrap().ideal), 360_000.0);
    money(sum(&|p| p.made.iter().map(|m| m.plan.as_ref().unwrap().value).sum()), 6_120_000.0);
    money(sum(&|p| p.washing.as_ref().unwrap().plan.unwrap()), 360_000.0);
    // Its campaigns alone wash each period's coal in it: January's two days have 12 kt of L, half a day of it, so 60 kt is
    // washed. U floats 28.8 kt and February's L 6, all thermal.
    money(sum(&|p| p.washing.as_ref().unwrap().by_rules.unwrap()), 300_000.0);
    money(sum(&|p| p.made.iter().map(|m| m.plan.as_ref().unwrap().by_rules_value.unwrap()).sum()), 34_800.0 * 150.0);
    assert_eq!(v.periods[0].made[1].price, Some(150.0));
    assert_eq!((v.periods[0].made[1].least_tonnes, v.periods[0].run.as_ref().unwrap().kept), (None, 0.0));
    // And the same by rank beside it: coking is all of U's 28.8 kt, at 8 % ash. L's 24 kt is one day's campaign, too short
    // to split, and at 12 % all of its floats would take coking past 10 %, so its 12 kt is thermal: $4,680,000 less the
    // washing. To 10 t, as campaigns are.
    let b = v.beside.unwrap();
    near(&b.price.made.iter().map(|x| Some(*x)).collect::<Vec<_>>(), &[0.0, 40_800.0], 0.1);
    money(b.price.worth, 5_760_000.0);
    money(b.price.washing, 360_000.0);
    near(&b.rank.made.iter().map(|x| Some(*x)).collect::<Vec<_>>(), &[28_800.0, 12_000.0], 10.0);
    assert!((b.rank.worth - 4_320_000.0).abs() <= 500.0 && b.rank.short == [0.0, 0.0], "{b:?}");
    assert_eq!(words(table(&s, "Base blend worth"), "Kept"), ["yes", "yes", "yes", "no", "no", "no"]);

    // At $100 a tonne neither seam's floats pay for their washing, $90 and $75 of them a tonne: it's left, and said.
    plant_is(&mut s, id, "1000", "100");
    all_said(&blend(&mut s, id), &["the campaign plan is worth $0", "left unwashed, as what it makes is worth less than washing costs: U, 48,000 t; L, 24,000 t"]);
    // The same with no hours to run by, a period's coal at a time.
    plant_is(&mut s, id, "", "100");
    let gone = |s: &Session| !s.project().objects().any(|o| o.name == "Base blend worth");
    assert!(!gone(&s));
    all_said(&blend(&mut s, id), &["the campaign plan is worth $0", "left unwashed, as what it makes is worth less than washing costs: U, 48,000 t; L, 24,000 t"]);
    // With no hours there's no plan by rank beside it.
    assert!(gone(&s) && schedule_blend_view(s.project(), id).unwrap().beside.is_none());
}

fn way_is(w: &BlendWay, made: &[f64], worth: f64, within: (f64, f64)) {
    near(&w.made.iter().map(|x| Some(*x)).collect::<Vec<_>>(), made, within.0);
    assert!((w.worth - worth).abs() <= within.1, "{w:?} is not worth {worth}");
}

/// Coking at $100. With thermal at $150 all 72 kt is thermal. At $90 what makes the most is all of it sold and as much of it
/// coking as the ash allows: in January 10x + 42 (48 - x) = 1,204.8, so x = 25.35 kt, and in February 12.45. By rank it's
/// 41.92 kt of coking and 13.6 of thermal whatever thermal sells for. The scenario's own thermal, $150 then $90 from February,
/// gives way on both dates.
#[test]
fn prices_are_tried_and_nothing_is_written() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    given(&mut s, id, PRODUCTS, "product,from,price\nCoking,,100\nThermal,,150\nThermal,2027-02-01,90\n", "rank");
    let before = (s.project().generation(), s.project().objects().count());
    let t = schedule_try_prices(s.project(), id, "month", " thermal", &[90.0, 150.0]).unwrap();
    assert_eq!((t.product, t.answer, t.by.as_str(), t.tries.len()), (1, "ideal", "month", 2));
    assert_eq!(t.products, ["Coking", "Thermal"]);
    let close = (0.1, DOLLARS);
    way_is(&t.tries[0].by_price, &[37_800.0, 34_200.0], 6_858_000.0, close);
    way_is(&t.tries[0].by_rank, &[41_920.0, 13_600.0], 5_416_000.0, close);
    way_is(&t.tries[1].by_price, &[0.0, 72_000.0], 10_800_000.0, close);
    way_is(&t.tries[1].by_rank, &[41_920.0, 13_600.0], 6_232_000.0, close);
    assert_eq!((s.project().generation(), s.project().objects().count()), before);
    assert!(!schedule_blend_state(s.project(), id).unwrap().blended);

    // Still moving with its ash: $1 off for each one over 25 is $149.9 a tonne in January and $149.6 in February.
    priced(&mut s, id, "product,price,quality,base,off per 1\nCoking,100,,,\nThermal,90,ash,25,1\n", "rank");
    let t = schedule_try_prices(s.project(), id, "month", "Thermal", &[150.0]).unwrap();
    way_is(&t.tries[0].by_price, &[0.0, 72_000.0], 48_000.0 * 149.9 + 24_000.0 * 149.6, close);

    // One with no price of its own can be tried; the others need theirs.
    priced(&mut s, id, "product,price\nCoking,100\n", "rank");
    way_is(&schedule_try_prices(s.project(), id, "", "Thermal", &[150.0]).unwrap().tries[0].by_price, &[0.0, 72_000.0], 10_800_000.0, close);
    let refused = |product: &str, prices: &[f64], why: &str| {
        let e = schedule_try_prices(s.project(), id, "", product, prices).unwrap_err();
        assert!(e.contains(why), "{e}");
    };
    refused("Coking", &[100.0], "Thermal has no price and other products have: give it one too");
    refused("PCI", &[100.0], "Base: PCI isn't one of its products");
    refused("Thermal", &[], "try 1 to 9 prices at once, not 0");
    refused("Thermal", &[1.0; 10], "try 1 to 9 prices at once, not 10");
    refused("Thermal", &[-1.0], "a price tried is -1: $ a tonne, 0 or more");
}

/// A price tried comes to what the scenario's own blend does at it, with the plant's hours and piles and without. With them,
/// by rank it's 28.8 kt of coking and 12 of thermal less $360,000 of washing: $2,760,000 with thermal at $20.
#[test]
fn a_price_tried_is_the_blend_at_it() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    given(&mut s, id, PRODUCTS, "product,price\nCoking,100\nThermal,150\n", "price");
    for rate in ["1000", ""] {
        plant_is(&mut s, id, rate, "5");
        blend(&mut s, id);
        let v = schedule_blend_view(s.project(), id).unwrap();
        assert_eq!((v.wash_cost, v.products[1].prices[0].price), (5.0, 150.0));
        let t = schedule_try_prices(s.project(), id, "", "Thermal", &[20.0, 150.0]).unwrap();
        assert_eq!((t.answer, t.by.as_str()), ("plan", v.state.by.as_str()));
        let sum = |f: &dyn Fn(&zd_commands::builtin::BlendPeriod) -> f64| v.periods.iter().map(f).sum::<f64>();
        let made: Vec<f64> = (0..2).map(|k| sum(&|p| p.made[k].plan.as_ref().unwrap().tonnes)).collect();
        let worth = sum(&|p| p.made.iter().map(|m| m.plan.as_ref().unwrap().value).sum::<f64>() - p.washing.as_ref().unwrap().plan.unwrap());
        way_is(&t.tries[1].by_price, &made, worth, (0.1, DOLLARS));
        if let Some(b) = v.beside {
            way_is(&t.tries[1].by_rank, &b.rank.made, b.rank.worth, (0.1, DOLLARS));
            way_is(&t.tries[0].by_rank, &[28_800.0, 12_000.0], 2_760_000.0, (10.0, 1_000.0));
            assert!(t.tries.iter().all(|t| t.rank_kept || t.by_price.worth >= t.by_rank.worth - DOLLARS));
        }
    }
}

#[test]
fn prices_that_cannot_be_used_are_refused_or_left_out() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    let good = "product,price\nCoking,100\nThermal,150\n";
    given(&mut s, id, PRODUCTS, good, "price");
    for (prices, why) in [
        ("product,price\nCoking,100\n", "Thermal has no price and other products have: give it one too"),
        ("product,price\nCoking,100\nThermal,150\nPCI,90\n", "prices row 3: PCI isn't one of the products"),
        ("product,from,price\nCoking,,100\nThermal,2027-02-01,150\n", "Thermal has no price on 2027-01-30, when 2027-01 starts: its first is from 2027-02-01"),
        ("product,price,quality,base,off per 1\nCoking,100,sulphur,0.5,10\nThermal,150,,,\n", "prices row 1: Coking's price moves with sulphur, and the coal's washability doesn't give it"),
    ] {
        priced(&mut s, id, prices, "price");
        let e = refused(&mut s, id);
        assert!(e.contains(why), "{e}");
        // By rank they're not needed: it blends, and says why nothing is valued.
        s.run("schedule.set", json!({ "schedule": id, "made_by": "rank" })).unwrap();
        all_said(&blend(&mut s, id), &[&format!("nothing is valued: {why}")]);
        assert!(table(&s, "Base blend products").column("Value").is_none());
    }
    s.run("schedule.set", json!({ "schedule": id, "parts": { "prices": null }, "made_by": "price" })).unwrap();
    assert!(refused(&mut s, id).contains("its products are made by price, and it has no prices yet"));
    let e = s.run("schedule.set", json!({ "schedule": id, "made_by": "dearest" })).unwrap_err().to_string();
    assert!(e.contains("made by \"dearest\": rank or price"), "{e}");
    // One made for it has the columns to fill in.
    s.run("schedule.make_part", json!({ "schedule": id, "part": "prices" })).unwrap();
    assert!(refused(&mut s, id).contains("it has no prices yet"));
    assert!(table(&s, "Base prices").column("off per 1").is_some());
}
