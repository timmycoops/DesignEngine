//! A scenario blended on its table's own plant (decision 0135, the Build Plan's "Plant step plan", PL3), against answers
//! worked out by hand. Tonnes are held to 0.1 t and qualities to 1e-5 unless a line says otherwise.
//!
//! One loader digs 36,000 t of U in block 1 from 30 January 2027, then 24,000 t of L, then 12,000 t of U in block 2, at
//! 1,000 t/h round the clock: January has 36 kt of U and 12 of L, February 12 of each.
//!
//! U floats 60 % at 7 % ash at 1.40, 10 % more at 28 % at 1.60, and 30 % sinks at 60 %. The plant cuts it perfectly and
//! loses a tenth: 54 % at 7 % set at 1.40, 63 % at 10 % set at 1.60. Block 1's has 20 % stone at 80 % ash, so four fifths of
//! those. L has no washability, so the plant gives it no yield.

use serde_json::json;
use zd_commands::builtin::{PlantStep, schedule_blend_fractions, schedule_blend_state, schedule_blend_view};
use zd_commands::{RunRecord, Session};
use zd_core::{Body, ColumnValues, ObjectId, ParamValue, Table};

const COAL: &str = "Insitu\\Coal\\tonnes";
const FEED: &str = "process,source\nCoal dig,seam\n";
const PRODUCTS: &str = "product,rank,quality,at least,at most\nCoking,1,ash,,9\n";
/// What of a tonne of U without stone makes 9 % ash, a perfect cut: 60 of 100 at 7, and 60 x 2 / 19 of the next at 28.
const PERFECT: f64 = 0.6 + 1.2 / 19.0;

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn table<'a>(s: &'a Session, name: &str) -> &'a Table {
    let o = s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}"));
    let Body::Table(t) = &o.body else { panic!("{name} isn't a table") };
    t
}

fn numbers(t: &Table, column: &str) -> Vec<f64> {
    match &t.column(column).unwrap_or_else(|| panic!("no {column}")).values {
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap_or(f64::NAN)).collect(),
        ColumnValues::Text(_) => panic!("{column} is words"),
    }
}

fn words(t: &Table, column: &str) -> Vec<String> {
    match &t.column(column).unwrap_or_else(|| panic!("no {column}")).values {
        ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        ColumnValues::Number(_) => panic!("{column} is numbers"),
    }
}

fn near(got: &[f64], want: &[f64], within: f64) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() <= within), "{got:?} is not {want:?}");
}

/// The mine with its plant on Reserves, worked out where `ran`, and the scenario Base run on it.
fn mine(ran: bool) -> (Session, ObjectId, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    // Boxes of RD 1, 100 m by 50 m, taken into a table with a reserves dataflow, as a plant step needs.
    for (name, block, seam, x, z) in [("B1U", "B1", "U", 0.0, (20.0, 27.2)), ("B1L", "B1", "L", 0.0, (10.0, 14.8)), ("B2U", "B2", "U", 100.0, (20.0, 22.4))] {
        let vertices: Vec<[f64; 3]> = (0..8).map(|i| [x + if i & 1 == 1 { 100.0 } else { 0.0 }, if i >> 1 & 1 == 1 { 50.0 } else { 0.0 }, if i >> 2 & 1 == 1 { z.1 } else { z.0 }]).collect();
        let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        let id = s.run("solid.from_mesh", json!({ "name": name, "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap().outputs[0].id;
        let words = [("strip", json!("S1")), ("block", json!(block)), ("seam", json!(seam)), ("horizon", json!(seam)), ("material", json!("coal")), ("rd", json!(1.0)), ("ash", json!(20.0))];
        let cells: Vec<_> = words.iter().map(|(k, v)| json!({ "object": id, "attribute": k, "value": v })).collect();
        s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    }
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "ash" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "in_situ" }, { "step": "final" }],
    });
    let flow = s.run("dataflow.save", json!({ "name": "Reserves flow", "content": content })).unwrap().outputs[0].id;
    s.run("table.take_in", json!({ "name": "Reserves", "layers": ["blocks"], "dataflow": flow, "stack": ["U", "L"] })).unwrap();
    let t = s.project().objects().find(|o| o.name == "Reserves" && matches!(o.body, Body::Table(_))).unwrap().id;
    s.run("table.fraction_set", json!({ "table": t, "set": { "name": "Wash", "cuts": [1.4, 1.6], "qualities": ["ash", "sulphur"] } })).unwrap();
    // The clean coal, the stone and U's washability, by a row dataflow: L is given none.
    let of = ["Coal\\Clean", "Coal\\Stone"].map(String::from).into_iter().chain(table(&s, "Reserves").fraction_sets[0].fractions().into_iter().flat_map(|l| ["tonnes", "ash", "sulphur"].map(|w| format!("Wash\\{l}\\{w}"))));
    let columns: Vec<String> = of.collect();
    let mut script = String::from("def formula(row):\n");
    for (size, seam, values) in [
        (">", "U", &[28_800.0, 7_200.0, 60.0, 7.0, 0.4, 10.0, 28.0, 0.6, 30.0, 60.0, 0.9][..]),
        (">", "L", &[24_000.0, 0.0]),
        ("<", "U", &[12_000.0, 0.0, 6.0, 7.0, 0.4, 1.0, 28.0, 0.6, 3.0, 60.0, 0.9]),
    ] {
        script.push_str(&format!("    if row.seam == \"{seam}\" and row[{COAL:?}] {size} 20000:\n"));
        columns.iter().zip(values).for_each(|(c, v)| script.push_str(&format!("        row[{c:?}] = {v:?}\n")));
    }
    let fields: Vec<_> = columns.iter().map(|c| json!({ "name": c, "kind": "other", "rule": { "by": "sum" }, "from": "worked" })).collect();
    let rows = s.run("dataflow.save", json!({ "name": "Coal by hand", "content": { "rows": true, "fields": fields, "steps": [{ "step": "coal", "formula": { "script": script } }] } })).unwrap().outputs[0].id;
    s.run("table.add_step", json!({ "table": t, "step": { "kind": "rows", "dataflow": rows } })).unwrap();
    s.run_table(t, &[]).unwrap();
    let step = PlantStep { feed: COAL.into(), clean: "Coal\\Clean".into(), ..PlantStep::at(&[1.4, 1.5, 1.6]) };
    let (_, plant) = s.add_plant(t, &step).unwrap();
    let object = s.project().object(plant).unwrap().clone();
    let Body::ParameterTable(p) = &object.body else { unreachable!() };
    let mut p = (**p).clone();
    for (name, x) in [("offset", 0.0), ("ep", 0.0), ("coarse_share", 100.0), ("dilution", 0.0), ("yield_factor", 0.9), ("breaker_reject", 0.0)] {
        assert!(p.rows[0].values.insert(name.into(), ParamValue::Number(x)).is_some(), "no {name}");
    }
    s.run("parameters.save", json!({ "table": plant, "name": object.name, "content": p })).unwrap();
    if ran {
        s.run_table(t, &[]).unwrap();
    }
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nCoal dig,{COAL},1,yes\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nLD1,Coal dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-30,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    (s, id, t)
}

fn given(s: &mut Session, id: ObjectId, feed: &str, products: &str) {
    let (f, p) = (import(s, "F", feed), import(s, "P", products));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "feed": f, "products": p } })).unwrap();
}

fn blend(s: &mut Session, id: ObjectId) -> RunRecord {
    s.run("schedule.blend", json!({ "schedule": id })).unwrap()
}

fn refused(s: &mut Session, id: ObjectId) -> String {
    s.run("schedule.blend", json!({ "schedule": id })).unwrap_err().to_string()
}

/// The scenario's Plant table: a row a density, the rules on the first.
fn plant_is(s: &mut Session, id: ObjectId, densities: &[&str], changes: &str, rate: &str, moistures: [&str; 3]) {
    let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
    let plant = sc.plant.unwrap_or_else(|| {
        s.run("schedule.make_part", json!({ "schedule": id, "part": "plant" })).unwrap();
        let Body::Schedule(sc) = &s.project().object(id).unwrap().body else { unreachable!() };
        sc.plant.unwrap()
    });
    let rows: Vec<Vec<&str>> = densities.iter().enumerate().map(|(k, d)| if k == 0 { vec![*d, "1", changes, "1", rate, "", moistures[0], moistures[1], moistures[2], "8", ""] } else { vec![*d, "", "", "", "", "", "", "", "", "", ""] }).collect();
    let columns = ["density", "shortest campaign", "most changes", "products a wash", "feed rate", "calendar", "rom moisture", "product moisture", "reject moisture", "wash cost", "note"];
    s.run("table.set_rows", json!({ "table": plant, "columns": columns, "rows": rows })).unwrap();
}

/// The best at 1.40, 1.50 and 1.60 is a blend of the lightest and densest, nine tenths of a perfect cut's: with the plant's
/// 54 and 63, 54 x 2 / 63 of the lighter's coal goes at the denser. A plant that can't change density makes the 54 % alone.
#[test]
fn a_scenario_is_blended_on_its_table_s_plant() {
    let (mut s, id, reserves) = mine(true);
    // Stone in the feed and an efficiency typed as they are without a plant: neither is put on again.
    given(&mut s, id, "process,source,stone,stone qualities\nCoal dig,seam,Coal\\Stone,ash: 80\n", "product,rank,quality,at least,at most,efficiency\nCoking,1,ash,,9,90\n");
    let said = blend(&mut s, id).messages.join("\n");
    for line in [
        "Coking by Plant at 1.40, 1.50, 1.60: 24,351 t at ash 9.00, 2,706 t less than a perfect cut",
        "24,000 t of it (33 %) has no yield from Plant, so it isn't placed, in the perfect cut either: 1 row, first Pit › S1 › B1 › L",
        "the feed's stone isn't put on again: Plant's yields are of the ROM coal, stone and all",
        "the products' efficiency isn't taken off again: Plant's yields have its losses in them",
        "product is at the moisture of the coal fed, as this scenario gives none: Plant's numbers have it at 10 %",
        "cut perfectly, the most it allows at the specs",
        "sulphur left out: Plant gives a yield and an ash alone",
        "adding up to the coal fed",
    ] {
        assert!(said.contains(line), "{line}\nis not in\n{said}");
    }
    assert!(!said.contains("no plant makes more") && !said.contains("read as"), "{said}");
    let u = [28_800.0, 12_000.0];
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Tonnes"), &u.map(|t| t * PERFECT), 0.1);
    near(&numbers(t, "Plant tonnes"), &u.map(|t| t * PERFECT * 0.9), 0.1);
    near(&[numbers(t, "ash"), numbers(t, "Plant ash")].concat(), &[9.0; 4], 1e-5);
    assert_eq!(words(t, "Plant why"), ["held back by ash at most 9"; 2]);
    assert!(t.column("Plan tonnes").is_none(), "no Plant table, so no campaigns");
    let t = table(&s, "Base blend specs");
    near(&numbers(t, "Plant came to"), &[9.0; 2], 1e-5);
    assert!(numbers(t, "Plant worth of easing by one").iter().all(|w| *w > 0.0));

    // Every seam's coal adds up both ways, L's all not placed.
    let t = table(&s, "Base blend coal");
    assert_eq!(words(t, "Source"), ["U", "L", "U", "L"]);
    near(&numbers(t, "Tonnes"), &[36_000.0, 12_000.0, 12_000.0, 12_000.0], 0.1);
    near(&numbers(t, "No plant yield"), &[0.0, 12_000.0, 0.0, 12_000.0], 0.1);
    near(&numbers(t, "Stone"), &[0.0; 4], 1e-9);
    // Block 1: 0.8 x (4.2 + 2.8 + 18) + 0.2 x 80 = 36 %.
    let raw = numbers(t, "Raw ash");
    near(&[raw[0], raw[2]], &[36.0, 25.0], 1e-9);
    assert!(raw[1].is_nan() && raw[3].is_nan());
    for (into, rejects, left) in [("Into Coking", "Rejects", "Not placed"), ("Plant into Coking", "Plant rejects", "Plant not placed")] {
        let [a, b, c] = [into, rejects, left].map(|n| numbers(t, n));
        near(&(0..4).map(|r| a[r] + b[r] + c[r]).collect::<Vec<_>>(), &numbers(t, "Tonnes"), 1e-3);
        near(&c, &[0.0, 12_000.0, 0.0, 12_000.0], 0.1);
    }

    // The page by density: the stone is with the sinks, and L is a row of its own.
    let u1 = schedule_blend_fractions(s.project(), id, "U", Some("2027-01")).unwrap();
    near(&u1.iter().map(|f| f.tonnes).collect::<Vec<_>>(), &[17_280.0, 2_880.0, 15_840.0], 1e-6);
    near(&[u1[2].qualities[0].unwrap()], &[(8_640.0 * 60.0 + 7_200.0 * 80.0) / 15_840.0], 1e-9);
    let l = schedule_blend_fractions(s.project(), id, "L", None).unwrap();
    assert_eq!((l.len(), l[0].fraction.as_str()), (1, "no plant yield"));
    near(&[l[0].tonnes, l[0].not_placed], &[24_000.0; 2], 0.1);
    let v = schedule_blend_view(s.project(), id).unwrap();
    assert!(v.state.changed.is_none() && !v.planned && v.periods[0].coal.len() == 2);
    // The plant and its answer beside the perfect cut's.
    let on = v.plant.as_ref().unwrap();
    assert_eq!((on.name.as_str(), on.used, &on.densities, &on.waiting, &on.sold), ("Plant", true, &vec![1.4, 1.5, 1.6], &vec![], &vec![10.0]));
    // A sharp cut at 1.50 floats all of the coal between 1.40 and 1.60, whose middle it is, so it makes what 1.60 does and
    // either will do: 54 % at 7 of the clean coal, or 63 % at 10.
    let mined = table(&s, "Reserves");
    let row = words(mined, "seam").iter().position(|w| w == "U").unwrap();
    let share = numbers(mined, "Coal\\Clean")[row] / numbers(mined, COAL)[row];
    for (d, y, ash) in [("1.40", 54.0, 7.0), ("1.50", 63.0, 10.0), ("1.60", 63.0, 10.0)] {
        near(&[numbers(mined, &format!("Plant\\{d}\\yield"))[row], numbers(mined, &format!("Plant\\{d}\\ash"))[row]], &[y * share, ash], 1e-5);
    }
    let makes = |w: &String| if w == "1.40" { (0.54, 7.0) } else { (0.63, 10.0) };
    for (p, (dug, fed)) in v.periods.iter().zip([(36_000.0, 28_800.0), (12_000.0, 12_000.0)]) {
        let made = p.made[0].plant.as_ref().unwrap();
        near(&[p.made[0].tonnes, made.tonnes], &[fed * PERFECT, fed * PERFECT * 0.9], 0.1);
        near(&[made.qualities[0].unwrap(), made.specs[0].came_to.unwrap(), ], &[9.0; 2], 1e-5);
        assert!(made.specs[0].worth.unwrap() > 0.0 && made.why == "held back by ash at most 9" && made.densest.is_some_and(|d| d > 1.4));
        let [u, l] = [0, 1].map(|k| p.coal[k].plant.as_ref().unwrap());
        let sum = |f: &dyn Fn((f64, f64)) -> f64| on.washes.iter().zip(&u.washed).map(|(w, t)| t * fed / dug * f(makes(w))).sum::<f64>();
        near(&[u.washed.iter().sum(), sum(&|(y, _)| y), sum(&|(y, a)| y * a) / made.tonnes], &[dug, made.tonnes, 9.0], 0.1);
        near(&[u.into[0] + u.rejects, u.not_placed, p.coal[0].no_yield], &[dug, 0.0, 0.0], 0.1);
        near(&[l.into[0], l.rejects, l.not_placed, p.coal[1].no_yield], &[0.0, 0.0, 12_000.0, 12_000.0], 0.1);
        assert!(l.washed.iter().all(|t| *t == 0.0));
    }

    // A Plant table starts at the density nearest 1.45 the step was worked at, the lighter of two as near, so it blends.
    let made = s.run("schedule.make_part", json!({ "schedule": id, "part": "plant" })).unwrap();
    assert!(made.messages.join("\n").contains("at 1.4, one of the densities Plant was worked at"), "{:?}", made.messages);
    near(&numbers(table(&s, "Base plant"), "density"), &[1.4], 1e-9);
    blend(&mut s, id);

    // With a Plant table: densities picked from the step's, and one density a period.
    plant_is(&mut s, id, &["1.4", "1.6"], "0", "", [""; 3]);
    let said = blend(&mut s, id).messages.join("\n");
    assert!(said.contains("Coking by Plant at 1.40, 1.60: 24,351 t") && !said.contains("is read as"), "{said}");
    let t = table(&s, "Base blend products");
    near(&numbers(t, "Plant tonnes"), &u.map(|t| t * PERFECT * 0.9), 0.1);
    near(&numbers(t, "At plant densities"), &u.map(|t| t * PERFECT * 0.9), 0.1);
    near(&numbers(t, "Plan tonnes"), &u.map(|t| t * 0.54), 0.1);
    near(&numbers(t, "Plan ash"), &[7.0; 2], 1e-5);
    let t = table(&s, "Base blend coal");
    near(&numbers(t, "Plan rejects"), &[36_000.0 - 28_800.0 * 0.54, 0.0, 12_000.0 * 0.46, 0.0], 0.1);
    near(&numbers(t, "Plan not placed"), &[0.0, 12_000.0, 0.0, 12_000.0], 0.1);
    assert_eq!(numbers(table(&s, "Base blend campaigns"), "Density"), [1.4, 1.4]);
    // At those two alone there's one split: 63 y x 1 = 54 (1 - y) x 2, y the part at 1.60.
    let dense = 108.0 / 171.0;
    near(&numbers(t, "Plant washed at 1.60"), &[36_000.0 * dense, 0.0, 12_000.0 * dense, 0.0], 0.1);
    near(&numbers(t, "Plant washed at 1.40"), &[36_000.0 * (1.0 - dense), 0.0, 12_000.0 * (1.0 - dense), 0.0], 0.1);
    near(&numbers(table(&s, "Base blend products"), "Plant densest cut used"), &[1.6; 2], 1e-9);
    // With two densities to change between, two campaigns a month make the blend.
    plant_is(&mut s, id, &["1.4", "1.6"], "4", "", [""; 3]);
    s.run("schedule.blend", json!({ "schedule": id, "by": "year" })).unwrap();
    near(&numbers(table(&s, "Base blend products"), "Plan tonnes"), &[40_800.0 * PERFECT * 0.9], 7.2);

    // The plant's numbers changed is a reason to blend again.
    assert!(schedule_blend_state(s.project(), id).unwrap().changed.is_none());
    let numbers_id = s.project().objects().find(|o| o.name == "Plant numbers").unwrap().id;
    let Body::ParameterTable(p) = &s.project().object(numbers_id).unwrap().body else { unreachable!() };
    let mut p = (**p).clone();
    p.rows[0].values.insert("yield_factor".into(), ParamValue::Number(0.8));
    s.run("parameters.save", json!({ "table": numbers_id, "name": "Plant numbers", "content": p })).unwrap();
    assert_eq!(schedule_blend_state(s.project(), id).unwrap().changed.as_deref(), Some("Plant numbers has changed since"));
    s.run_table(reserves, &[]).unwrap();
    s.run("schedule.blend", json!({ "schedule": id, "by": "year" })).unwrap();
    near(&numbers(table(&s, "Base blend products"), "Plant tonnes"), &[40_800.0 * PERFECT * 0.8], 0.1);
}

/// The same plant at 500 t/h: 24 of January's 36 kt of U, and what's left in February with the other 12. Coal is at 10 %
/// moisture, products at 12.5 and rejects at 25. L never goes on a pile, and is in the balance.
#[test]
fn its_yields_go_through_the_piles() {
    let (mut s, id, _) = mine(true);
    given(&mut s, id, FEED, PRODUCTS);
    plant_is(&mut s, id, &["1.4"], "4", "500", ["10", "12.5", "25"]);
    let said = blend(&mut s, id).messages.join("\n");
    assert!(said.contains("product is at this scenario's moisture, 12.5 %, not the 10 % in Plant's numbers"), "{said}");
    assert!(!said.contains("doesn't add up") && !said.contains("is left on the ROM piles"), "{said}");
    let wet = 0.9 / 0.875;
    let t = table(&s, "Base blend products");
    let february = 12_000.0 * 0.8 + 12_000.0;
    near(&numbers(t, "Plan tonnes"), &[24_000.0 * 0.8 * 0.54 * wet, february * 0.54 * wet], 0.1);
    near(&numbers(t, "Plant tonnes"), &[28_800.0 * 0.54 * wet, 12_000.0 * 0.54 * wet], 0.1);
    let t = table(&s, "Base blend coal");
    near(&numbers(t, "On its pile at the end"), &[12_000.0, 0.0, 0.0, 0.0], 0.1);
    near(&numbers(t, "Plan not placed"), &[0.0, 12_000.0, 0.0, 12_000.0], 0.1);
    let t = table(&s, "Base blend balance");
    let (period, side, what) = (words(t, "Period"), words(t, "Side"), words(t, "What"));
    for of in ["Tonnes", "Solids", "Water"] {
        let v = numbers(t, of);
        for month in ["2027-01", "2027-02"] {
            let sum = |which: &str| (0..v.len()).filter(|r| side[*r] == which && period[*r] == month).map(|r| v[r]).sum::<f64>();
            near(&[sum("In")], &[sum("Out")], 1e-3);
        }
    }
    let at = |name: &str| what.iter().zip(numbers(t, "Tonnes")).filter(|(w, _)| *w == name).map(|w| w.1).collect::<Vec<_>>();
    near(&at("Coal with no plant yield"), &[12_000.0; 2], 0.1);
    near(&at("Coal dug"), &[48_000.0, 24_000.0], 0.1);
    // The page's three answers a month: the plant's best is of the coal dug in it, whatever its hours leave on the pile.
    let v = schedule_blend_view(s.project(), id).unwrap();
    assert!(v.planned && v.rated && v.plant.as_ref().is_some_and(|p| p.used && p.washes == ["1.40"]));
    for (p, dug) in v.periods.iter().zip([36_000.0, 12_000.0]) {
        let u = p.coal.iter().find(|c| c.source == "U").unwrap();
        near(&u.plant.as_ref().unwrap().washed, &[dug], 0.1);
        let made = &p.made[0];
        assert!(made.tonnes > made.plant.as_ref().unwrap().tonnes && made.plan.is_some());
    }
}

/// Densities the plant wasn't worked at are refused with the list, as is a plant not worked out yet. A limit on what it
/// doesn't give is blended by perfect cuts, as with no plant, and says so.
#[test]
fn what_the_plant_can_t_answer_is_said() {
    let (mut s, id, t) = mine(true);
    given(&mut s, id, FEED, PRODUCTS);
    plant_is(&mut s, id, &["1.4", "1.45"], "4", "", [""; 3]);
    let e = refused(&mut s, id);
    assert!(e.contains("Plant hasn't been worked out at 1.45, only at 1.40, 1.50, 1.60: pick from those"), "{e}");
    // Put on the plant, and not run yet.
    let flow = s.project().objects().find(|o| o.name == "Plant" && matches!(o.body, Body::Dataflow(_))).unwrap().id;
    s.run("table.plant_densities", json!({ "table": t, "dataflow": flow, "densities": [1.4, 1.45, 1.5, 1.6] })).unwrap();
    let e = refused(&mut s, id);
    assert!(e.contains("Plant hasn't been worked out at 1.45, only at 1.40, 1.50, 1.60: run Reserves to work it out there"), "{e}");
    let v = schedule_blend_view(s.project(), id).unwrap();
    assert!(v.plant.is_some_and(|p| p.densities == [1.4, 1.5, 1.6] && p.waiting == [1.45] && !p.used), "said before anything is blended");
    s.run_table(t, &[]).unwrap();
    blend(&mut s, id);

    let (mut s, id, _) = mine(false);
    given(&mut s, id, FEED, PRODUCTS);
    let e = refused(&mut s, id);
    assert!(e.contains("Reserves has a plant, Plant, that hasn't been worked out: run Reserves first"), "{e}");

    let (mut s, id, _) = mine(true);
    let curves = import(&mut s, "Curves", "Seam,density,mass,ash,sulphur\nL,1.4,50,8,0.4\n,,50,40,0.9\n");
    given(&mut s, id, FEED, "product,rank,quality,at least,at most\nCoking,1,sulphur,,0.5\n");
    s.run("schedule.set", json!({ "schedule": id, "parts": { "washability": curves } })).unwrap();
    let said = blend(&mut s, id).messages.join("\n");
    assert!(said.contains("Coking has a limit on sulphur, and Reserves's plant gives a yield and an ash alone: this is blended by perfect cuts, without the plant"), "{said}");
    assert!(table(&s, "Base blend products").column("Plant tonnes").is_none());
    // The page still knows of the plant, to say why it isn't used.
    let v = schedule_blend_view(s.project(), id).unwrap();
    assert!(v.plant.as_ref().is_some_and(|p| !p.used && p.densities == [1.4, 1.5, 1.6]) && v.periods.iter().all(|p| p.made.iter().all(|m| m.plant.is_none())));
}

/// Puts a plant's columns, its washability and its step on a table made without solids, for the timing.
struct PutPlant;

#[derive(serde::Serialize, serde::Deserialize)]
struct PutPlantParams {
    table: ObjectId,
    /// None puts the washability on alone.
    flow: Option<ObjectId>,
}

impl zd_commands::Command for PutPlant {
    type Params = PutPlantParams;
    const NAME: &'static str = "test.put_plant";

    fn spec(&self) -> zd_commands::CommandSpec {
        zd_commands::CommandSpec { name: Self::NAME, summary: "a plant for a timing", inputs: Vec::new(), params: Vec::new(), outputs: Vec::new() }
    }

    fn run(&self, inputs: &zd_commands::Inputs<'_>, p: &PutPlantParams) -> Result<zd_commands::Outcome, zd_commands::CommandError> {
        let object = inputs.object(p.table)?;
        let Body::Table(t) = &object.body else { unreachable!() };
        let mut t = (**t).clone();
        t.columns.retain(|c| !["Wash", "Plant", "Coal\\Clean"].iter().any(|w| c.name.starts_with(w)));
        let n = t.rows();
        let rom = numbers(&t, COAL);
        let set = zd_core::FractionSet { name: "Wash".into(), cuts: vec![1.4, 1.6], qualities: vec!["ash".into()] };
        // A tenth of the feed stone; each fraction's part of the coal, and its ash.
        let x = |r: usize| (r % 97) as f64;
        let part = |r: usize, k: usize| [0.5 + x(r) / 1000.0, 0.2, 0.3 - x(r) / 1000.0][k];
        let ash = |r: usize, k: usize| 5.0 + 22.0 * k as f64 + x(r) / 40.0;
        let mut put = |name: String, of: &dyn Fn(usize) -> f64| t.columns.push(zd_core::TableColumn::number(&name, "", (0..n).map(|r| Some(of(r))).collect()));
        for (k, l) in set.fractions().iter().enumerate() {
            put(format!("Wash\\{l}\\tonnes"), &|r| 0.9 * rom[r] * part(r, k));
            put(format!("Wash\\{l}\\ash"), &|r| ash(r, k));
        }
        put("Coal\\Clean".into(), &|r| 0.9 * rom[r]);
        // A perfect cut's with all the lightest, and none, half and all of the next, less a tenth.
        for (d, more) in [("1.40", 0.0), ("1.50", 0.5), ("1.60", 1.0)] {
            let made = |r: usize| part(r, 0) + more * part(r, 1);
            put(format!("Plant\\{d}\\yield"), &|r| 81.0 * made(r));
            put(format!("Plant\\{d}\\ash"), &|r| (part(r, 0) * ash(r, 0) + more * part(r, 1) * ash(r, 1)) / made(r));
        }
        t.fraction_sets = vec![set];
        t.steps = p.flow.iter().map(|f| serde_json::from_value(json!({ "kind": "rows", "dataflow": f })).unwrap()).collect();
        Ok(zd_commands::Outcome::new(vec![zd_core::Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(std::sync::Arc::new(t))) }]))
    }
}

/// 48,000 records dug over 60 months, a source a seam a pit, at three densities with their hours and piles: on the table's
/// plant, and by perfect cuts of the same washability.
#[test]
#[ignore = "a timing"]
fn a_big_mine_on_its_plant() {
    let (small, ..) = mine(true);
    let content = |name: &str| small.project().objects().find(|o| o.name == name && !matches!(o.body, Body::Table(_))).unwrap().body.clone();
    let (Body::Dataflow(flow), Body::ParameterTable(plant)) = (content("Plant"), content("Plant numbers")) else { unreachable!() };
    let mut registry = zd_commands::Registry::with_builtins();
    registry.register(zd_commands::Module::Design, PutPlant);
    let mut s = Session::new(registry);
    let numbers = s.run("parameters.save", json!({ "name": "Plant numbers", "content": *plant })).unwrap().outputs[0].id;
    let mut flow = (*flow).clone();
    flow.parameters = vec![numbers];
    let flow = s.run("dataflow.save", json!({ "name": "Plant", "content": flow })).unwrap().outputs[0].id;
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
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    given(&mut s, id, "process,source,feed group\nCoal dig,\"Pit, Seam\",Seam\n", "product,rank,quality,at least,at most\nHard coking,1,ash,,8.5\nSemi soft,2,ash,,10\nThermal,3,ash,,16\n");
    let thermal = std::env::var("THERMAL").unwrap_or_else(|_| "160".into());
    let prices = import(&mut s, "Prices by hand", &format!("product,price,quality,base,off per 1\nHard coking,200,,,\nSemi soft,180,,,\nThermal,{thermal},ash,16,1.5\n"));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "prices": prices } })).unwrap();
    for (on, flow) in [("its plant", Some(flow)), ("perfect cuts", None)].into_iter().filter(|o| std::env::var("ON").map_or(true, |w| w == o.0)) {
        s.run("test.put_plant", json!({ "table": t, "flow": flow })).unwrap();
        let only = std::env::var("RATE").ok();
        for (rate, moistures) in [("", [""; 3]), ("4500", ["9", "10", "20"]), ("3500", ["9", "10", "20"])].into_iter().filter(|r| only.as_ref().is_none_or(|o| o == r.0)) {
            plant_is(&mut s, id, &["1.4", "1.5", "1.6"], "4", rate, moistures);
            for by in ["rank", "price"] {
                // The one it's on already is no change.
                let _ = s.run("schedule.set", json!({ "schedule": id, "made_by": by }));
                let started = std::time::Instant::now();
                let r = blend(&mut s, id);
                println!("{} records on {on} at {rate:?} t/h, by {by}: {:.1?}\n{}\n", table(&s, "Reserves").rows(), started.elapsed(), r.messages.join("\n"));
                assert!(r.messages.iter().any(|m| m.contains("adding up to the coal fed")));
            }
            let t = zd_commands::builtin::schedule_try_prices(s.project(), id, "", "Thermal", &[120.0, 140.0, 160.0, 180.0, 200.0]).unwrap();
            println!("five prices tried on {on} at {rate:?} t/h: {:.1} s; worth {:.0?} $M\n", t.ms / 1e3, t.tries.iter().map(|t| t.by_price.worth / 1e6).collect::<Vec<_>>());
        }
    }
}
