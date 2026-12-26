//! A scenario's coal blended through the commands (decision 0135, CB1), against answers worked out by hand. Tonnes are
//! held to 0.1 t, a part in a million of the coal, and qualities to 1e-5.
//!
//! One block of seams U over L and one of U alone, dug by one loader at 1,000 t/h round the clock from 30 January 2027:
//! B1 U 36,000 t (to noon on the 31st), B1 L 24,000 t (to noon on 1 February), B2 U 12,000 t. January has 36 kt of U and
//! 12 of L; February 12 of each.
//!
//! U floats 60 % at 8 % ash at 1.4 and sinks 40 % at 50 %; L floats 50 % at 12 % and sinks 50 % at 40 %.

use serde_json::json;
use zd_commands::builtin::{schedule_blend_fractions, schedule_blend_state, schedule_blend_view};
use zd_commands::{RunRecord, Session};
use zd_core::{Body, ColumnValues, ObjectId, Table};

const COAL: &str = "Scheduled\\Coal\\tonnes";
const CURVES: &str = "Seam,density,mass,ash\nU,1.4,60,8\n,,40,50\nL,1.4,50,12\n,,50,40\n";
const PRODUCTS: &str = "product,rank,quality,at least,at most\nCoking,1,ash,,10\nThermal,2,ash,,42\n";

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

/// The scenario's blender tables given.
fn given(s: &mut Session, id: ObjectId, feed: &str, products: &str, curves: &str) {
    let (f, p, w) = (import(s, "F", feed), import(s, "P", products), import(s, "Washability", curves));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "feed": f, "products": p, "washability": w } })).unwrap();
}

fn blend(s: &mut Session, id: ObjectId) -> RunRecord {
    s.run("schedule.blend", json!({ "schedule": id })).unwrap()
}

fn refused(s: &mut Session, id: ObjectId) -> String {
    s.run("schedule.blend", json!({ "schedule": id })).unwrap_err().to_string()
}

/// January's floats are 21.6 kt at 8 % and 6 kt at 12 %, 31.2 kt·% under 10 %, which carries 31.2 / 30 = 1.04 kt of L's
/// sinks: 28.64 kt of coking. What's left, 4.96 kt at 40 %, carries 9.92 / 8 = 1.24 kt of U's sinks to 42 %: 6.2 kt.
/// February's are 7.2 and 6 kt, 2.4 kt·% under: 13.28 kt, then 5.92 + 1.48 = 7.4 kt.
#[test]
fn a_scenario_s_coal_is_blended_by_month() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    let output = s.project().objects().find(|o| o.name == "Base output").unwrap().revision;
    given(&mut s, id, "process\nCoal dig\n", PRODUCTS, CURVES);
    let r = blend(&mut s, id);
    let said = r.messages.join("\n");
    assert!(said.contains("72,000 t of coal from 2 sources blended over 2 periods"), "{said}");
    assert!(said.contains("Coking: 41,920 t at ash 10.00; held back by ash at most 10 in 2 periods"), "{said}");
    assert!(said.contains("55,520 t in products, 16,480 t rejects, 0 t not placed, adding up to the coal fed"), "{said}");

    let t = table(&s, "Base blend products");
    assert_eq!(words(t, "Period"), ["2027-01", "2027-01", "2027-02", "2027-02"]);
    assert_eq!(words(t, "Product"), ["Coking", "Thermal", "Coking", "Thermal"]);
    near(&numbers(t, "Tonnes"), &[28_640.0, 6_200.0, 13_280.0, 7_400.0], 0.1);
    near(&numbers(t, "ash"), &[10.0, 42.0, 10.0, 42.0], 1e-5);
    assert_eq!(words(t, "Why")[0], "held back by ash at most 10");

    // January's coking, eased by one: 27.6 / 30 + 31.2 / 900 = 954.67 t.
    let t = table(&s, "Base blend specs");
    near(&numbers(t, "Worth of easing by one")[..1], &[954.666_667], 0.1);
    near(&numbers(t, "Came to"), &[10.0, 42.0, 10.0, 42.0], 1e-5);
    assert_eq!(words(t, "Said"), ["holds it back"; 4]);

    let t = table(&s, "Base blend coal");
    assert_eq!(words(t, "Source"), ["U", "L", "U", "L"]);
    near(&numbers(t, "Tonnes"), &[36_000.0, 12_000.0, 12_000.0, 12_000.0], 0.1);
    near(&numbers(t, "Into Coking"), &[21_600.0, 7_040.0, 7_200.0, 6_080.0], 0.1);
    near(&numbers(t, "Into Thermal"), &[1_240.0, 4_960.0, 1_480.0, 5_920.0], 0.1);
    near(&numbers(t, "Rejects"), &[13_160.0, 0.0, 3_320.0, 0.0], 0.1);
    near(&numbers(t, "Raw ash"), &[24.8, 26.0, 24.8, 26.0], 1e-9);
    assert_eq!(s.project().objects().find(|o| o.name == "Base output").unwrap().revision, output, "the run is only read");

    // A product after coking at coking's own spec finds none of the light coal left, and says so.
    let own = |s: &Session| if let Body::Schedule(sc) = &s.project().object(id).unwrap().body { sc.products.unwrap() } else { unreachable!() };
    let products = own(&s);
    s.run("table.set_rows", json!({ "table": products, "columns": ["product", "rank", "quality", "at least", "at most"], "rows": [["Coking", "1", "ash", "", "10"], ["Second", "2", "ash", "", "10"]] })).unwrap();
    let said = blend(&mut s, id).messages.join("\n");
    assert!(said.contains("Second: 0 t; none made: the coal went to products before it"), "{said}");
    s.undo().unwrap();
    s.undo().unwrap();

    // By the year, both months' coal at once: 28.8 kt at 8 % and 12 at 12 %, 33.6 under, 1.12 kt of sinks. Written over
    // the same four tables, and one undo takes it back.
    s.run("schedule.blend", json!({ "schedule": id, "by": "year" })).unwrap();
    near(&numbers(table(&s, "Base blend products"), "Tonnes")[..1], &[41_920.0], 0.1);
    assert_eq!(s.project().objects().filter(|o| o.name.starts_with("Base blend")).count(), 4);
    assert_eq!(schedule_blend_state(s.project(), id).unwrap().by, "year");
    s.undo().unwrap();
    assert_eq!(table(&s, "Base blend products").rows(), 4);
}

/// Coking cut at 1.4 at the heaviest takes the floats alone: January 21.6 kt at 8 % and 6 at 12 %, 27.6 kt at 8.87 %, 1.04 less
/// than with no limit; February 13.2, 0.08 less. Thermal, with no limit, has all of L's sinks at 40 % and carries 1.5 kt of
/// U's at 50 % to 42 % each month: 7.5 kt. The page's view says the same, a seam by density too.
#[test]
fn a_highest_cut_and_what_the_page_shows() {
    let mut s = session();
    let id = mine(&mut s, [",Clean", ",20000", ",12000", ",7000"]);
    let products = "product,rank,quality,at least,at most,highest cut\nCoking,1,ash,,10,1.5\nThermal,2,ash,,42,\n";
    given(&mut s, id, "process,clean\nCoal dig,Clean\n", products, CURVES);
    let said = blend(&mut s, id).messages.join("\n");
    assert!(said.contains("Coking: 40,800 t at ash 9.18; held back by its highest cut 1.5 in 2 periods, 1,120 t more with none; highest cut 1.5 is read as 1.4, as no coal is cut at 1.5"), "{said}");
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Tonnes"), &[27_600.0, 7_500.0, 13_200.0, 7_500.0], 0.1);
    near(&numbers(t, "Highest cut costs"), &[1_040.0, 0.0, 80.0, 0.0], 0.1);
    assert_eq!(numbers(t, "Densest cut used"), [Some(1.4), None, Some(1.4), None]);
    assert_eq!(words(t, "Why")[0], "held back by highest cut 1.5");

    let v = schedule_blend_view(s.project(), id).unwrap();
    assert!(v.state.blended && v.state.mode.is_empty() && v.state.changed.is_none());
    assert_eq!(v.qualities.iter().map(|q| (q.name.as_str(), q.approximate)).collect::<Vec<_>>(), [("ash", false)]);
    assert_eq!((v.products[0].highest_cut, v.products[0].cut_read_as, v.products[1].highest_cut), (Some(1.5), Some(1.4), None));
    assert_eq!((v.products[0].specs[0].quality.as_str(), v.products[0].specs[0].least, v.products[0].specs[0].most), ("ash", None, Some(10.0)));
    assert_eq!(v.periods.iter().map(|p| (p.label.as_str(), p.made.len(), p.coal.len())).collect::<Vec<_>>(), [("2027-01", 2, 2), ("2027-02", 2, 2)]);
    let january = &v.periods[0];
    near(&[Some(january.made[0].tonnes), january.made[0].specs[0].came_to, Some(january.coal[0].into[0]), january.coal[0].clean, january.coal[1].clean], &[27_600.0, 244.8 / 27.6, 21_600.0, 20_000.0, 6_000.0], 0.1);
    near(&[january.made[0].specs[0].came_to], &[244.8 / 27.6], 1e-5);

    // U over the run: 28.8 kt floats at 8 %, all coking; 19.2 sinks at 50 %, 3 of it thermal. In January alone, 21.6 and 14.4.
    let u = schedule_blend_fractions(s.project(), id, "U", None).unwrap();
    assert_eq!(u.iter().map(|f| f.fraction.as_str()).collect::<Vec<_>>(), ["under 1.4", "over 1.4"]);
    near(&[Some(u[0].tonnes), Some(u[0].into[0]), Some(u[0].rejects), Some(u[1].tonnes), Some(u[1].into[1]), Some(u[1].rejects)], &[28_800.0, 28_800.0, 0.0, 19_200.0, 3_000.0, 16_200.0], 0.1);
    near(&[u[0].qualities[0], u[1].qualities[0]], &[8.0, 50.0], 1e-9);
    let u = schedule_blend_fractions(s.project(), id, "U", Some("2027-01")).unwrap();
    near(&[Some(u[0].tonnes), Some(u[1].tonnes)], &[21_600.0, 14_400.0], 0.1);

    // A cut under every one the coal is washed at lets nothing in, and says why.
    let own = |s: &Session| if let Body::Schedule(sc) = &s.project().object(id).unwrap().body { sc.products.unwrap() } else { unreachable!() };
    let table_id = own(&s);
    s.run("table.set_rows", json!({ "table": table_id, "columns": ["product", "rank", "quality", "at least", "at most", "highest cut"], "rows": [["Coking", "1", "ash", "", "10", "1.3"]] })).unwrap();
    let said = blend(&mut s, id).messages.join("\n");
    assert!(said.contains("Coking: 0 t") && said.contains("highest cut 1.3 is under every cut, so nothing washes into it"), "{said}");
    assert_eq!(words(table(&s, "Base blend products"), "Why")[0], "none made: no coal floats at its highest cut 1.3");
}

/// The campaign plan beside the ideal, at what a new Plant table starts with: 1.45, a day at the least, four changes a
/// month. The coal is cut at 1.4 alone, so 1.45 is read as that. January is its last two days, 48 kt, 24 a day: L's 12 kt is
/// under a day, so it isn't washed and U makes 21.6 kt of coking at 8 %, 6 under what the density allows. February has 28
/// days for its 24 kt: U and L 14 days each, 7.2 and 6 kt, 13.2 at (57.6 + 72) / 13.2 = 9.818 %.
///
/// Washed together, January's 48 kt is one campaign: 27.6 kt at 244.8 / 27.6 = 8.87 %.
#[test]
fn the_campaign_plan_is_what_the_plant_can_run() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    given(&mut s, id, "process\nCoal dig\n", PRODUCTS, CURVES);
    blend(&mut s, id);
    assert!(!schedule_blend_view(s.project(), id).unwrap().planned);
    s.run("schedule.make_part", json!({ "schedule": id, "part": "plant" })).unwrap();
    let changed = |s: &Session| schedule_blend_state(s.project(), id).unwrap().changed;
    assert!(changed(&s).is_some(), "a plant given is a reason to blend again");
    let said = blend(&mut s, id).messages.join("\n");
    assert_eq!(changed(&s), None);
    for line in [
        "the campaign plan, at 1.45: 3 campaigns, 0 density changes, none under 1 day; a period's coal is washed evenly through it",
        "Coking in the plan: 34,800 t, against 41,920 t; the plant's densities 1,120 t less, its campaign rules 6,000 t less",
        "the plant's 1.45 is read as 1.4, as no coal is cut at 1.45",
        "too little coal for the shortest campaign, so not washed: L in 1 period, 12,000 t. Put it in a feed group with other coal to wash it",
    ] {
        assert!(said.contains(line), "{line}\nis not in\n{said}");
    }

    let t = table(&s, "Base blend products");
    near(&numbers(t, "Tonnes"), &[28_640.0, 6_200.0, 13_280.0, 7_400.0], 0.1);
    near(&numbers(t, "At plant densities"), &[27_600.0, 0.0, 13_200.0, 0.0], 0.1);
    near(&numbers(t, "Plan tonnes"), &[21_600.0, 0.0, 13_200.0, 0.0], 0.1);
    near(&[numbers(t, "Plan ash")[0], numbers(t, "Plan ash")[2]], &[8.0, 129.6 / 13.2], 1e-5);
    let t = table(&s, "Base blend coal");
    near(&numbers(t, "Plan into Coking"), &[21_600.0, 0.0, 7_200.0, 6_000.0], 0.1);
    near(&numbers(t, "Plan rejects"), &[14_400.0, 0.0, 4_800.0, 6_000.0], 0.1);
    near(&numbers(t, "Plan not placed"), &[0.0, 12_000.0, 0.0, 0.0], 0.1);

    let t = table(&s, "Base blend campaigns");
    assert_eq!(words(t, "Feed group"), ["U", "U", "L"]);
    assert_eq!(words(t, "From"), ["2027-01-30 00:00", "2027-02-01 00:00", "2027-02-15 00:00"]);
    assert_eq!(words(t, "To"), ["2027-01-31 12:00", "2027-02-15 00:00", "2027-03-01 00:00"]);
    near(&numbers(t, "Days"), &[1.5, 14.0, 14.0], 1e-6);

    // The page reads the same.
    let v = schedule_blend_view(s.project(), id).unwrap();
    let january = &v.periods[0];
    let plan = january.made[0].plan.as_ref().unwrap();
    assert!(v.planned && (january.from.as_str(), january.to.as_str()) == ("2027-01-30", "2027-01-31"));
    near(&[Some(plan.tonnes), Some(plan.at_densities), plan.specs[0].came_to.map(|x| x * 1e3)], &[21_600.0, 27_600.0, 8_000.0], 0.1);
    assert_eq!((plan.why.as_str(), january.coal[1].plan.as_ref().unwrap().group.as_str()), ("all the coal there was for it", "L"));
    let c = &january.campaigns[0];
    assert_eq!((january.campaigns.len(), c.group.as_str(), c.density, c.second_density, c.lots.len(), c.lots[0].product.as_str()), (1, "U", 1.45, None, 1, "Coking"));
    near(&[Some(c.lots[0].tonnes)], &[21_600.0], 0.1);

    // U and L washed together.
    let own = |s: &Session, part: fn(&zd_core::Schedule) -> Option<ObjectId>| if let Body::Schedule(sc) = &s.project().object(id).unwrap().body { part(sc) } else { unreachable!() };
    let (feed, plant) = (own(&s, |x| x.feed).unwrap(), own(&s, |x| x.plant).unwrap());
    s.run("table.set_rows", json!({ "table": feed, "columns": ["process", "feed group"], "rows": [["Coal dig", "Strip"]] })).unwrap();
    blend(&mut s, id);
    near(&numbers(table(&s, "Base blend products"), "Plan tonnes"), &[27_600.0, 0.0, 13_200.0, 0.0], 0.1);
    near(&numbers(table(&s, "Base blend products"), "Plan ash")[..1], &[244.8 / 27.6], 1e-5);
    assert_eq!(words(table(&s, "Base blend campaigns"), "Feed group"), ["S1", "S1"]);

    // The same with the two named, in any case; the group takes the names as written.
    s.run("table.set_rows", json!({ "table": feed, "columns": ["process", "feed group"], "rows": [["Coal dig", "u + L"]] })).unwrap();
    blend(&mut s, id);
    near(&numbers(table(&s, "Base blend products"), "Plan tonnes"), &[27_600.0, 0.0, 13_200.0, 0.0], 0.1);
    assert_eq!(words(table(&s, "Base blend campaigns"), "Feed group"), ["u + L", "u + L"]);
    s.run("table.set_rows", json!({ "table": feed, "columns": ["process", "feed group"], "rows": [["Coal dig", "U + Q"]] })).unwrap();
    assert!(refused(&mut s, id).contains("feed row 1: feed group names Q, and no coal of Reserves is kept apart as that"));
    s.undo().unwrap();

    // One that doesn't read is refused by its row; a name that isn't one in the feed too.
    s.run("table.set_rows", json!({ "table": feed, "columns": ["process", "feed group"], "rows": [["Coal dig", "Ply"]] })).unwrap();
    assert!(refused(&mut s, id).contains("feed row 1: feed group names Ply, which isn't a level, field or grouping of Reserves"));
    s.undo().unwrap();
    s.run("table.set_rows", json!({ "table": plant, "columns": ["density", "shortest campaign", "most changes", "products a wash", "note"], "rows": [["1450", "", "", "", ""]] })).unwrap();
    assert!(refused(&mut s, id).contains("plant row 1: density is 1450"));

    // A copy has a plant of its own; with it taken off, the plan and its campaigns go.
    s.undo().unwrap();
    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();
    let Body::Schedule(wet) = &s.project().objects().find(|o| o.name == "Wet").unwrap().body else { unreachable!() };
    assert!(wet.plant.is_some_and(|p| p != plant));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "plant": null } })).unwrap();
    blend(&mut s, id);
    assert!(!s.project().objects().any(|o| o.name == "Base blend campaigns"));
    assert!(table(&s, "Base blend products").column("Plan tonnes").is_none() && !schedule_blend_view(s.project(), id).unwrap().planned);
    s.undo().unwrap();
    assert!(s.project().objects().any(|o| o.name == "Base blend campaigns"), "one undo with the blend");
}

/// How a scenario is blended is its own: kept with it, copied with it, and no reason to run or blend it again.
#[test]
fn a_scenario_says_how_it_is_blended() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    given(&mut s, id, "process\nCoal dig\n", PRODUCTS, CURVES);
    blend(&mut s, id);
    s.run("schedule.set", json!({ "schedule": id, "blend": "By hand" })).unwrap();
    let state = schedule_blend_state(s.project(), id).unwrap();
    assert_eq!((state.mode.as_str(), state.changed), ("by hand", None));
    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();
    let wet = s.project().objects().find(|o| o.name == "Wet").unwrap().id;
    let v = schedule_blend_view(s.project(), wet).unwrap();
    assert_eq!((v.state.blended, v.state.mode.as_str(), v.periods.len()), (false, "by hand", 0));
    s.run("schedule.set", json!({ "schedule": id, "blend": "automatic" })).unwrap();
    assert_eq!(schedule_blend_state(s.project(), id).unwrap().mode, "");
    assert!(s.run("schedule.set", json!({ "schedule": id, "blend": "weekly" })).unwrap_err().to_string().contains("automatic, by hand or off"));
}

/// Dilution within the tonnes fed is a fraction of its own, heavier than the sinks, and the reserves' own ash is set
/// beside the curves'. B1 U: 32,400 t of coal at 24.8 % and 3,600 of stone at 80 %, 30.32 % as fed.
#[test]
fn stone_and_the_reserves_own_ash() {
    let mut s = session();
    let id = mine(&mut s, [",Stone,Rom ash", ",3600,30.32", ",0,26", ",0,25.8"]);
    given(&mut s, id, "process,stone,stone qualities,raw,source\nCoal dig,Stone,ash: 80,ash: Rom ash,\"Block, Seam\"\n", PRODUCTS, CURVES);
    let said = blend(&mut s, id).messages.join("\n");
    assert!(said.contains("furthest apart 24.80 and 25.80, B2 U in 2027-02"), "{said}");
    let t = table(&s, "Base blend coal");
    assert_eq!(words(t, "Source"), ["B1 U", "B1 L", "B1 L", "B2 U"]);
    near(&numbers(t, "Stone"), &[3_600.0, 0.0, 0.0, 0.0], 1e-6);
    near(&numbers(t, "Raw ash"), &[30.32, 26.0, 26.0, 24.8], 1e-9);
    near(&numbers(t, "Reserves ash"), &[30.32, 26.0, 26.0, 25.8], 1e-9);
    // January: floats 19.44 at 8 % and 6 at 12 %, 26.88 under, 0.896 kt of L's sinks: 26.336 kt.
    near(&numbers(table(&s, "Base blend products"), "Tonnes")[..1], &[26_336.0], 0.1);
}

/// A block's own washability, kept with it as a fraction set, is read before the Washability table; a curve for
/// everything is a default and its coal is counted; a source some of which may go past the plant is two.
#[test]
fn a_blocks_own_washability_a_default_and_a_bypass() {
    let mut s = session();
    // B1 U in tonnes: 30,000 at 6 % and 6,000 at 60 %.
    let id = mine(&mut s, [""; 4]);
    let reserves = s.project().objects().find(|o| o.name == "Reserves").unwrap().id;
    s.run("table.fraction_set", json!({ "table": reserves, "set": { "name": "Wash", "cuts": [1.4], "qualities": ["ash"] } })).unwrap();
    let labels = table(&s, "Reserves").fraction_sets[0].fractions();
    let rows = json!([["S1", "B1", "U", "36000", "30000", "6", "6000", "60"], ["S1", "B1", "L", "24000", "", "", "", ""], ["S1", "B2", "U", "12000", "", "", "", ""]]);
    let columns = json!(["Strip", "Block", "Seam", COAL, format!("Wash\\{}\\tonnes", labels[0]), format!("Wash\\{}\\ash", labels[0]), format!("Wash\\{}\\tonnes", labels[1]), format!("Wash\\{}\\ash", labels[1])]);
    s.run("table.set_rows", json!({ "table": reserves, "columns": columns, "rows": rows })).unwrap();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    given(&mut s, id, "process,bypass\nCoal dig,block: B2\n", PRODUCTS, "Seam,density,mass,ash\nU,1.4,60,8\n,,40,50\n,1.4,50,12\n,,50,40\n");
    let said = blend(&mut s, id).messages.join("\n");
    assert!(said.contains("24,000 t of it (33 %) is on a default washability curve"), "{said}");
    let t = table(&s, "Base blend coal");
    assert_eq!(words(t, "Source"), ["U (Coal dig)", "L", "L", "U (Coal dig, may bypass)"]);
    // (30 x 6 + 6 x 60) / 36 = 15 %.
    near(&numbers(t, "Raw ash"), &[15.0, 26.0, 26.0, 24.8], 1e-9);
    near(&numbers(t, "On a default curve"), &[0.0, 12_000.0, 12_000.0, 0.0], 0.1);
    // January: 30 kt at 6 % is 120 under; L's 6 kt of floats use 12, and the 108 left carries 108 / 30 = 3.6 kt of its
    // sinks: 39.6 kt.
    near(&numbers(table(&s, "Base blend products"), "Tonnes")[..1], &[39_600.0], 0.1);
}

/// A source may be a grouping of the scenario's own, and one renamed is followed there. B2 alone is East, dug in February.
#[test]
fn a_source_by_a_grouping_follows_its_name() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Side", "rows": [{ "group": "East", "how": "range", "value": "block: B2" }, { "group": "West", "how": "range" }] })).unwrap();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    given(&mut s, id, "process,source,bypass\nCoal dig,\"Side, Seam\",Side: East\n", PRODUCTS, CURVES);
    blend(&mut s, id);
    assert_eq!(words(table(&s, "Base blend coal"), "Source"), ["West U", "West L", "West L", "East U"]);
    s.run("schedule.save_grouping", json!({ "schedule": id, "name": "Half", "was": "Side", "rows": [{ "group": "East", "how": "range", "value": "block: B2" }, { "group": "West", "how": "range" }] })).unwrap();
    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
    let feed = s.project().object(sc.feed.unwrap()).unwrap().name.clone();
    assert_eq!((words(table(&s, &feed), "source")[0].as_str(), words(table(&s, &feed), "bypass")[0].as_str()), ("Half, Seam", "Half: East"));
}

/// What a blend can't be worked from is refused in plain words, and nothing is written.
#[test]
fn what_cannot_be_blended_is_refused() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    assert!(refused(&mut s, id).contains("Base: it has no feed table yet"));
    given(&mut s, id, "process\nDig\n", PRODUCTS, CURVES);
    assert!(refused(&mut s, id).contains("feed row 1: this run has no process Dig (Coal dig)"));
    given(&mut s, id, "process\nCoal dig\n", "product,quality,at most\nCoking,sulphur,0.6\n", CURVES);
    let e = refused(&mut s, id);
    assert!(e.contains("Coking has a spec on sulphur, and the washability curve from row 1 doesn't give it for every fraction"), "{e}");
    given(&mut s, id, "process\nCoal dig\n", PRODUCTS, "Seam,density,mass,ash\nU,1.4,60,8\n,,40,50\n");
    let e = refused(&mut s, id);
    assert!(e.contains("1 block of coal has no washability, first S1 › B1 › L"), "{e}");
    given(&mut s, id, "process,source\nCoal dig,Ply\n", PRODUCTS, CURVES);
    assert!(refused(&mut s, id).contains("source names Ply, which isn't a level, field or grouping of Reserves"));
    assert!(s.run("schedule.blend", json!({ "schedule": id, "by": "week" })).unwrap_err().to_string().contains("reporting, month, quarter or year"));
    assert!(!s.project().objects().any(|o| o.name.contains("blend")));

    // A scenario not run has no coal.
    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();
    let wet = s.project().objects().find(|o| o.name == "Wet").unwrap().id;
    assert!(refused(&mut s, wet).contains("Wet hasn't been run"));
}

/// Products and the feed are a scenario's own, washability every scenario's; made by hand they start empty. None of the
/// three is part of what a run was made from, and a blend says what has changed since.
#[test]
fn a_scenario_owns_its_products_and_a_blend_knows_when_it_is_old() {
    let mut s = session();
    let id = mine(&mut s, [""; 4]);
    let made = |s: &Session| s.project().objects().filter(|o| ["Base products", "Base feed", "Site washability"].contains(&o.name.as_str())).count();
    assert_eq!(made(&s), 0, "a new scenario isn't given them");
    for part in ["products", "feed", "washability"] {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    assert_eq!(made(&s), 3);
    assert_eq!(schedule_blend_state(s.project(), id).unwrap(), Default::default());
    given(&mut s, id, "process\nCoal dig\n", PRODUCTS, CURVES);
    blend(&mut s, id);
    let changed = |s: &Session| schedule_blend_state(s.project(), id).unwrap().changed;
    assert_eq!(changed(&s), None);

    // A rename changes nothing it was worked from; a spec does, and a run does.
    s.run("object.rename", json!({ "object": id, "name": "Dry" })).unwrap();
    assert_eq!(changed(&s), None);
    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
    let (products, washability) = (sc.products.unwrap(), sc.washability.unwrap());
    let name = s.project().object(products).unwrap().name.clone();
    s.run("table.set_rows", json!({ "table": products, "columns": ["product", "rank", "quality", "at least", "at most"], "rows": [["Coking", "1", "ash", "", "11"]] })).unwrap();
    assert_eq!(changed(&s), Some(format!("{name} has changed since")));
    blend(&mut s, id);
    assert_eq!(changed(&s), None);

    // A copy has products of its own and the same washability, and none of the results.
    s.run("schedule.copy", json!({ "schedule": id, "name": "Wet" })).unwrap();
    let wet = s.project().objects().find(|o| o.name == "Wet").unwrap();
    let Body::Schedule(copy) = &wet.body else { unreachable!() };
    assert!(copy.products.is_some_and(|p| p != products) && copy.washability == Some(washability));
    assert!(!schedule_blend_state(s.project(), wet.id).unwrap().blended);
}

/// A big mine's coal: 48,000 leaves of 12 seams in 4 pits, five years of it by month, five qualities, four products.
/// `cargo test --release -p zd-commands --test schedule_blend -- --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn a_big_mine() {
    let mut s = session();
    let mut csv = format!("Pit,Strip,Block,Seam,{COAL} (t)\n");
    let (seams, qualities) = (12, ["ash", "vm", "cv", "sulphur", "phos"]);
    for (pit, strip, block, seam) in (0..4).flat_map(|p| (0..25).flat_map(move |s| (0..40).flat_map(move |b| (0..seams).map(move |m| (p, s, b, m))))) {
        csv.push_str(&format!("P{pit},S{strip},B{block},M{seam},{}\n", 3_000 + (pit * 37 + strip * 101 + block * 13 + seam * 271) % 2_000));
    }
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nCoal dig,{COAL},1,yes\n"));
    let rates = import(&mut s, "Rates", &format!("unit,process,where,rate\n{}", (0..4).map(|p| format!("LD{p},Coal dig,pit: P{p},1100\n")).collect::<String>()));
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nLD0,Site\nLD1,Site\nLD2,Site\nLD3,Site\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    // A curve a seam a pit, twelve fractions each: ash and the rest climbing with density.
    let mut curves = format!("Pit,Seam,density,mass,{}\n", qualities.join(","));
    for (p, m) in (0..4).flat_map(|p| (0..seams).map(move |m| (p, m))) {
        for f in 0..12 {
            let x = f64::from(f);
            let to = if f == 11 { String::new() } else { format!("{:.2}", 1.3 + 0.05 * x) };
            let mass = if f == 0 { 20.0 + f64::from(m) } else { (80.0 - f64::from(m)) / 11.0 };
            let ash = 4.0 + f64::from(p) * 0.7 + f64::from(m) * 0.3 + x * 6.5;
            curves.push_str(&format!("{},{},{to},{mass},{ash},{},{},{},{}\n", if f == 0 { format!("P{p}") } else { String::new() }, if f == 0 { format!("M{m}") } else { String::new() }, 30.0 - x, 33.0 - x * 2.1, 0.4 + 0.05 * x, 0.02 + 0.004 * x));
        }
    }
    let products = "product,rank,quality,at least,at most,efficiency\nHard coking,1,ash,,8.5,97\nHard coking,,vm,26,,\nHard coking,,phos,,0.03,\nSemi soft,2,ash,,10,97\nPCI,3,ash,,14,97\nPCI,,sulphur,,0.55,\nThermal,4,ash,,28,98\nThermal,,cv,22,,\n";
    given(&mut s, id, "process,source,feed group\nCoal dig,\"Pit, Seam\",Seam\n", products, &curves);
    blend(&mut s, id);
    s.run("schedule.make_part", json!({ "schedule": id, "part": "plant" })).unwrap();
    let started = std::time::Instant::now();
    let r = blend(&mut s, id);
    let took = started.elapsed();
    let state = std::time::Instant::now();
    assert_eq!(schedule_blend_state(s.project(), id).unwrap().changed, None);
    println!("{} leaves blended in {took:.0?}, its state read in {:.0?}\n{}", table(&s, "Reserves").rows(), state.elapsed(), r.messages.join("\n"));
    assert!(r.messages.iter().any(|m| m.contains("adding up to the coal fed")));
}
