//! The mined-out topography and the period polygons of a run (Schedule side plan, SS6; decision 0123), end to end.
//!
//! Worked by hand: strip S1 of five blocks in a row, each 100 m by 50 m, RL 0 to 10, 10,000 BCM of waste and 5,000 t of
//! coal; an excavator at 1,000 BCM/h, a loader at 500 t/h, from 30 January 2027 at 17.5 operating hours a day, spread
//! over the day. Block n's coal is done 10 (n + 1) operating hours in: 03:25 and 17:08 on 31 January for B1 and B2, then
//! February for B3 to B5. The survey is level at RL 10, so a block dug takes 50,000 m³ out of it. Rehab follows each
//! block and digs nothing. Volumes to a part in a billion, areas to 1e-6 m².

use serde_json::{Value, json};
use zd_commands::{RunRecord, Session};
use zd_core::{AttrValue, Body, ChangeKind, Object, ObjectId, TriMesh};

fn created(r: &RunRecord) -> Vec<ObjectId> {
    r.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn said(r: &RunRecord) -> String {
    r.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join("\n")
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    created(&s.run("table.import", json!({ "name": name, "csv": csv })).unwrap())[0]
}

fn word(o: &Object, key: &str) -> String {
    match o.attributes.get(key) {
        Some(AttrValue::Text(t)) => t.clone(),
        Some(AttrValue::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn surface(s: &mut Session, name: &str, x: (f64, f64), y: (f64, f64), z: f64) -> ObjectId {
    let vertices = [[x.0, y.0, z], [x.1, y.0, z], [x.1, y.1, z], [x.0, y.1, z]];
    created(&s.run("surface.from_mesh", json!({ "name": name, "layer": "surveys", "vertices": vertices, "triangles": [[0, 1, 2], [0, 2, 3]] })).unwrap())[0]
}

/// The strip run as Base, its five blocks as solids, the survey not yet picked. The schedule and the survey.
fn strip() -> (Session, ObjectId, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let mut csv = String::from("Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t)\n");
    for b in 1..=5 {
        csv.push_str(&format!("S1,B{b},U,10000,5000\n"));
        let x = 100.0 * (b - 1) as f64;
        let vertices: Vec<[f64; 3]> = (0..8).map(|i| [if i & 1 == 1 { x + 100.0 } else { x }, if i >> 1 & 1 == 1 { 50.0 } else { 0.0 }, if i >> 2 & 1 == 1 { 10.0 } else { 0.0 }]).collect();
        let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        let id = created(&s.run("solid.from_mesh", json!({ "name": format!("S1 B{b}"), "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap())[0];
        let cells: Vec<_> = [("Strip", "S1".to_string()), ("Block", format!("B{b}")), ("Seam", "U".into())].iter().map(|(k, v)| json!({ "object": id, "attribute": k, "value": v })).collect();
        s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
    }
    let table = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": table, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U"], "fixed": true }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nWaste dig,Scheduled\\Waste\\volume,1,yes\nCoal dig,Scheduled\\Coal\\tonnes,2,yes\nRehab,Scheduled\\Coal\\tonnes,3,no\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\nLD1,Coal dig,500\nDZ1,Rehab,100\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\nDZ1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-30,17.5\n");
    s.run("schedule.new", json!({ "name": "Base", "table": table, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    let survey = surface(&mut s, "Survey", (-50.0, 550.0), (-25.0, 75.0), 10.0);
    (s, id, survey)
}

fn mesh(s: &Session, id: ObjectId) -> TriMesh {
    match &s.project().object(id).unwrap().body {
        Body::Surface(m) => m.mesh().clone(),
        other => panic!("not a surface: {other:?}"),
    }
}

/// What's been taken out of the survey, m³.
fn dug(s: &Session, survey: ObjectId, id: ObjectId) -> f64 {
    let c = zd_geom::compare_surfaces(&mesh(s, survey), &mesh(s, id), None, 1.0, false).unwrap();
    assert!(c.fill.abs() < 1e-6 && (c.area - 60_000.0).abs() < 1e-6, "only dug, and all the survey still there: {c:?}");
    c.cut
}

fn height(s: &Session, id: ObjectId, x: f64, y: f64) -> f64 {
    let Body::Grid(g) = &s.project().object(id).unwrap().body else { panic!("not a grid") };
    g.z_at(((x - g.origin[0]) / g.cell_size[0]).round() as usize, ((y - g.origin[1]) / g.cell_size[1]).round() as usize)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

#[test]
fn the_mined_out_topography_at_a_date_is_the_survey_with_the_blocks_dug_by_then_out() {
    let (mut s, id, survey) = strip();
    let refused = |s: &mut Session, p: Value| s.run("schedule.surface_at", p).unwrap_err().to_string();
    assert!(refused(&mut s, json!({ "schedule": id, "at": "2027-01-31" })).contains("no starting surface"));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "surface": survey } })).unwrap();
    assert!(refused(&mut s, json!({ "schedule": id, "at": "2027-01-31" })).contains("hasn't been run"));
    s.run("schedule.run", json!({ "schedule": id })).unwrap();

    // To the end of 31 January: B1 and B2, rehab still going on both. Then at 04:00, B1 alone, B2 and B3 part dug; at
    // 03:24, a minute before B1 finishes, nothing, and at 03:25, as the output shows it finishing, B1.
    for (at, volume, part) in [("2027-01-31", 100_000.0, 2), ("2027-01-31 04:00", 50_000.0, 2), ("2027-01-31 03:24", 0.0, 2), ("2027-01-31 03:25", 50_000.0, 0), ("2027-12-31", 250_000.0, 0)] {
        let r = s.run("schedule.surface_at", json!({ "schedule": id, "at": at, "output": "surface" })).unwrap();
        let made = created(&r)[0];
        assert!(near(dug(&s, survey, made), volume), "{at}: {} m³", dug(&s, survey, made));
        let o = s.project().object(made).unwrap();
        assert_eq!((o.name.clone(), word(o, "schedule"), word(o, "mined out to")), (format!("Base mined out {at}"), "Base".into(), at.into()));
        let blocks = format!("{} block", volume / 50_000.0);
        assert!(said(&r).contains(&blocks), "{}", said(&r));
        if part > 0 {
            assert!(said(&r).contains(&format!("{part} blocks part dug then, left standing whole")), "{at}: {}", said(&r));
        }
    }

    for (p, why) in [
        (json!({ "schedule": id }), "one of the two"),
        (json!({ "schedule": id, "at": "2027-01-31", "every": "month" }), "one of the two"),
        (json!({ "schedule": id, "at": "31/1/2027" }), "isn't a date like"),
        (json!({ "schedule": id, "at": "2026-12-31" }), "before the schedule starts"),
        (json!({ "schedule": id, "at": "2027-01-31", "cell": 0.0 }), "more than nothing"),
        (json!({ "schedule": id, "at": "2027-01-31", "cell": 0.001 }), "would do"),
    ] {
        let e = refused(&mut s, p);
        assert!(e.contains(why), "{e}");
    }
}

#[test]
fn a_surface_each_month_s_end_exact_and_as_grids_and_a_grid_to_start_from() {
    let (mut s, id, survey) = strip();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "surface": survey } })).unwrap();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let r = s.run("schedule.surface_at", json!({ "schedule": id, "every": "month", "output": "surface", "layer": "ends", "name": "Pit" })).unwrap();
    let made = created(&r);
    let names: Vec<String> = made.iter().map(|&i| s.project().object(i).unwrap().name.clone()).collect();
    let (jan, feb) = (s.project().object(made[0]).unwrap(), s.project().object(made[1]).unwrap());
    assert_eq!((word(jan, "mined out to"), word(feb, "mined out to")), ("2027-01-31".into(), "2027-02-28".into()));
    assert_eq!(names, [format!("Pit {}", word(jan, "period")), format!("Pit {}", word(feb, "period"))]);
    assert!(near(dug(&s, survey, made[0]), 100_000.0) && near(dug(&s, survey, made[1]), 250_000.0));
    assert!(said(&r).contains("at most 2 at once"), "{}", said(&r));

    // As grids at 10 m: B2's middle out by January, B3's by February, the ground beside the strip never.
    let r = s.run("schedule.surface_at", json!({ "schedule": id, "every": "month", "cell": 10.0 })).unwrap();
    let grids = created(&r);
    for (x, y, heights) in [(150.0, 25.0, [0.0, 0.0]), (250.0, 25.0, [10.0, 0.0]), (250.0, 65.0, [10.0, 10.0])] {
        assert!((0..2).all(|k| near(height(&s, grids[k], x, y), heights[k])), "at {x}, {y}");
    }

    // January's grid as the starting surface, its own lattice kept: February's grid again, node for node.
    s.run("schedule.set", json!({ "schedule": id, "parts": { "surface": grids[0] } })).unwrap();
    let setup = zd_commands::builtin::schedule_setup(s.project(), id).unwrap();
    assert!(setup.parts.iter().any(|p| p.part == "surface" && p.id == Some(grids[0]) && !p.gone), "a grid is a starting surface");
    let again = created(&s.run("schedule.surface_at", json!({ "schedule": id, "at": "2027-02-28" })).unwrap())[0];
    let z = |i: ObjectId| match &s.project().object(i).unwrap().body { Body::Grid(g) => g.clone(), _ => panic!("a grid") };
    let (a, b) = (z(again), z(grids[1]));
    assert_eq!((a.origin, a.cell_size, a.cols, a.rows), (b.origin, b.cell_size, b.cols, b.rows));
    // A node with no height is NaN in both.
    assert!(a.z.iter().zip(&b.z).all(|(p, q)| p == q || (p.is_nan() && q.is_nan())), "node for node");

    // One undo takes them away.
    let before = s.project().objects().count();
    s.undo().unwrap();
    assert_eq!(s.project().objects().count(), before - 1);
}

#[test]
fn each_period_s_polygon_is_what_was_finished_in_it_with_its_units() {
    let (mut s, id, _) = strip();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let r = s.run("schedule.period_polygons", json!({ "schedule": id })).unwrap();
    let made: Vec<_> = created(&r).into_iter().map(|i| s.project().object(i).unwrap().clone()).collect();
    assert_eq!(made.len(), 2);
    let area = |o: &Object| {
        let Body::String(l) = &o.body else { panic!("a string") };
        assert!(l.closed && l.vertices.iter().all(|v| v[2] == 0.0), "closed, on the floor of what was dug");
        let v = &l.vertices;
        (0..v.len()).map(|k| { let (a, b) = (v[k], v[(k + 1) % v.len()]); (a[0] * b[1] - b[0] * a[1]) / 2.0 }).sum::<f64>()
    };
    // Two blocks in January and three in February, 5,000 m² each: together the strip's 25,000 m². Rehab digs nothing.
    for (o, (blocks, to)) in made.iter().zip([(2.0, "2027-01-31"), (3.0, "2027-02-28")]) {
        assert!((area(o) - 5_000.0 * blocks).abs() < 1e-6, "{}: {}", o.name, area(o));
        assert_eq!((word(o, "unit"), word(o, "blocks"), word(o, "to")), ("EX1, LD1".into(), blocks.to_string(), to.into()));
        assert_eq!(o.name, format!("Base dug {}", word(o, "period")));
    }
    assert!(said(&r).contains("2 polygons for 2 periods, 5 blocks, 25000.0 m² in plan"), "{}", said(&r));
    // The year is one, round the whole strip.
    let r = s.run("schedule.period_polygons", json!({ "schedule": id, "every": "year" })).unwrap();
    assert_eq!(created(&r).len(), 1);
    assert!((area(s.project().object(created(&r)[0]).unwrap()) - 25_000.0).abs() < 1e-6);
}

/// Timings on a project file named by ZD_GROUND_FILE, its schedule run: counts and timings only, and what the runs say
/// with ZD_GROUND_SAID set, for a made-up mine and never a client's.
/// `cargo test -p zd-commands --release --test schedule_ground -- --ignored --nocapture`.
#[test]
#[ignore = "a timing on a big file, run by hand"]
fn timing_a_big_schedule_s_ground() {
    let Ok(path) = std::env::var("ZD_GROUND_FILE") else { return };
    let words = std::env::var("ZD_GROUND_SAID").is_ok();
    let started = std::time::Instant::now();
    let mut s = Session::open(&path).unwrap();
    println!("opened in {:.1} s", started.elapsed().as_secs_f64());
    let id = s.project().objects().find(|o| matches!(o.body, Body::Schedule(_))).unwrap().id;
    let runs = std::env::var("ZD_GROUND_RUNS").unwrap_or_else(|_| r#"[["schedule.surface_at", {"every":"year"}], ["schedule.period_polygons", {"every":"year"}]]"#.into());
    for (command, mut params) in serde_json::from_str::<Vec<(String, Value)>>(&runs).unwrap() {
        params["schedule"] = json!(id);
        let started = std::time::Instant::now();
        match s.run(&command, params) {
            Ok(r) => println!("{command} in {:.1} s, {} objects{}", started.elapsed().as_secs_f64(), created(&r).len(), if words { format!("\n{}", said(&r)) } else { String::new() }),
            Err(e) => println!("{command} refused in {:.1} s{}", started.elapsed().as_secs_f64(), if words { format!(": {e}") } else { String::new() }),
        }
        s.undo();
    }
}
