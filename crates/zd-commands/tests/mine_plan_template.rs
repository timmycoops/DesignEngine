//! The mine plan template that comes with the app (the Build Plan's "Table calculations plan", TC8c, decision 0161), put on a
//! pit it wasn't made on and worked out by hand.
//!
//! The pit: four strips of five blocks, 100 m by 60 m, seam Top (RL 30 to 33.5, RD 1.50, ash 24 %) over Base (RL 14 to 19,
//! RD 1.38, ash 15 %), 22 m of overburden growing 4 m a strip and 1.2 m a block, every attribute under another name than the
//! template's, and nothing measured. The top 10 m of overburden is a bench of its own, so a quarter of the digging is waste with no
//! coal under the same name. The template's factors, all made up: 0.1 m and 0.05 m lost off the roof and floor and 2 % of
//! the seam besides, 0.05 m of 2.3 t/m³ stone gained at each, moistures of 3 % air dried, 8 % in situ and 9 % ROM, 80 % yield.
//!
//! Volumes of boxes add exactly, so the sums agree to rounding: 1e-9 of each.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Value, json};
use zd_commands::Session;
use zd_commands::builtin::{library_add_preview, library_save, read_library, shipped_items, template_reads};
use zd_commands::table_grid::{Cell, GridAsk, grid_with};
use zd_core::recipe::LibraryBody;
use zd_core::{Body, ColumnValues, ObjectId, Table};

const TOLERANCE: f64 = 1e-9;
const E: f64 = 400_000.0;
const N: f64 = 7_000_000.0;
const AREA: f64 = 100.0 * 60.0;
/// Name, floor RL, roof RL, air-dried RD, raw ash %.
const SEAMS: [(&str, f64, f64, f64, f64); 2] = [("Top", 30.0, 33.5, 1.5, 24.0), ("Base", 14.0, 19.0, 1.38, 15.0)];
const ITEM: &str = "Mine plan";

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

/// A folder of this test's own, gone when it's done.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zd-mine-plan-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A grid of one value over the pit and 50 m round it, in Vulcan's plain layout on a 25 m lattice.
fn flat(value: f64) -> Vec<u8> {
    let (cols, rows, step) = (25usize, 15usize, 25.0);
    let mut out = b"SYNTHETIC SEAM GRID             ".to_vec();
    for v in [E - 50.0, E - 50.0 + (cols - 1) as f64 * step, N - 50.0, N - 50.0 + (rows - 1) as f64 * step] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [(cols * rows) as i32, 0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [step as f32; 2] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [cols as i32, rows as i32] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for _ in 0..cols * rows {
        out.extend_from_slice(&(value as f32).to_be_bytes());
        out.extend_from_slice(&1i32.to_be_bytes());
    }
    out
}

fn overburden(strip: usize, block: usize) -> f64 {
    22.0 + 4.0 * (strip - 1) as f64 + 1.2 * (block - 1) as f64
}

/// The pit's blocks on the layer `blocks`, and its seam model.
fn pit(s: &mut Session, dir: &Folder) -> (Vec<ObjectId>, ObjectId) {
    let mut stack = "horizon,parent,material,working,roof,floor,dens,raw_ash\n".to_string();
    for (name, floor, roof, rd, ash) in SEAMS {
        for (ext, v) in [("srg", roof), ("sfg", floor), ("rdg", rd), ("asg", ash)] {
            std::fs::write(dir.0.join(format!("{name}.{ext}")), flat(v)).unwrap();
        }
        stack += &format!("{name},,coal,yes,{name}.srg,{name}.sfg,{name}.rdg,{name}.asg\n");
    }
    std::fs::write(dir.0.join("stack.csv"), stack).unwrap();
    let model = s.run("seam.build_model", json!({ "definition": dir.0.join("stack.csv").to_string_lossy(), "layer": "geology", "density": "dens" })).unwrap().outputs[0].id;
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let [(top, top_floor, top_roof, ..), (base, base_floor, base_roof, ..)] = SEAMS;
    let mut solids = Vec::new();
    for strip in 1..=4usize {
        for b in 1..=5usize {
            let (x, y) = (E + 100.0 * (b - 1) as f64, N + 60.0 * (strip - 1) as f64);
            let pieces = [
                (top, "waste", "OB", "upper", top_roof + overburden(strip, b) - 10.0, top_roof + overburden(strip, b)),
                (top, "waste", "OB", "lower", top_roof, top_roof + overburden(strip, b) - 10.0),
                (top, "coal", top, "lower", top_floor, top_roof),
                (base, "waste", "Top-Base", "lower", base_roof, top_floor),
                (base, "coal", base, "lower", base_floor, base_roof),
            ];
            for (seam, material, horizon, bench, low, high) in pieces {
                let vertices: Vec<[f64; 3]> = (0..8).map(|i| [x + (i & 1) as f64 * 100.0, y + (i >> 1 & 1) as f64 * 60.0, if i >> 2 & 1 == 1 { high } else { low }]).collect();
                let id = s.run("solid.from_mesh", json!({ "name": format!("{strip}_B{b}_{horizon}_{bench}"), "layer": "blocks", "vertices": vertices, "triangles": triangles })).unwrap().outputs[0].id;
                let words = [("Panel", json!(strip)), ("Cut", json!(format!("B{b}"))), ("Ply", json!(seam)), ("Type", json!(material)), ("horizon", json!(horizon)), ("Flitch", json!(bench)), ("bench_floor", json!(if bench == "upper" { low } else { base_floor }))];
                let cells: Vec<Value> = words.into_iter().map(|(a, v)| json!({ "object": id, "attribute": a, "value": v })).collect();
                s.run("object.set_attributes", json!({ "cells": cells })).unwrap();
                solids.push(id);
            }
        }
    }
    (solids, model)
}

fn table(s: &Session, id: ObjectId) -> &Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    t
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn close(got: f64, wanted: f64, what: &str) {
    assert!((got - wanted).abs() <= TOLERANCE * wanted.abs().max(1.0), "{what}: {got}, not {wanted}");
}

/// The template put on a new table of this pit as Use a template… does, by names matched as `asked`, and run.
fn mine_plan(s: &mut Session, solids: &[ObjectId], model: ObjectId) -> ObjectId {
    let t = s.run("table.new", json!({ "name": "South" })).unwrap().outputs[0].id;
    let asked: BTreeMap<String, String> = [("strip", "Panel"), ("block", "Cut"), ("seam", "Ply"), ("material", "Type"), ("bench", "Flitch"), ("rd", "dens"), ("ash", "raw_ash")].map(|(a, b)| (a.to_string(), b.to_string())).into();
    let reads = template_reads(s.project(), &read_library("").unwrap(), ITEM, solids, Some(model), &asked).unwrap();
    let of = |name: &str| reads.reads.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("reads no {name}"));
    assert!(of("rd").interrogated && of("ash").interrogated, "{reads:?}");
    assert!(of("volume").measured && of("true_thickness").measured && !of("mad").measured, "nothing is measured yet: {reads:?}");
    let other = |level: bool| -> BTreeMap<&str, &str> { reads.reads.iter().filter(|r| r.level == level).filter_map(|r| r.from.as_deref().filter(|f| *f != r.name).map(|f| (r.name.as_str(), f))).collect() };
    s.run("library.add", json!({ "table": t, "library": "", "item": ITEM, "model": model, "reads": other(false) })).unwrap();
    s.run("table.add_input", json!({ "table": t, "input": { "kind": "solids", "solids": solids, "how": "copy", "levels": other(true) } })).unwrap();
    s.run_table(t, &[]).unwrap();
    t
}

/// Each row's figures, the whole table's first: a blank as no number.
fn figures(s: &Session, t: ObjectId, ask: GridAsk) -> Vec<(String, Vec<f64>)> {
    let g = grid_with(table(s, t), &ask, s.project()).unwrap();
    assert!(g.said.is_empty(), "{:?}", g.said);
    let number = |c: &Option<Cell>| if let Some(Cell::Number(x)) = c { *x } else { f64::NAN };
    g.rows.iter().map(|r| (r.label.clone(), r.cells.iter().map(number).collect())).collect()
}

#[test]
fn another_pit_goes_from_solids_to_margin_by_month_through_the_app_s_own_template() {
    let dir = Folder::new("south");
    let mut s = session();
    let (solids, model) = pit(&mut s, &dir);
    let t = mine_plan(&mut s, &solids, model);
    let plan = named(&s, "Base plan");
    s.run("schedule.run", json!({ "schedule": plan })).unwrap();

    // The day each block's coal is out, off the run's own tasks.
    let output = s.project().objects().find_map(|o| match &o.body {
        Body::Table(t) if t.column("Process").is_some() && t.column("Finish").is_some() => Some(t.clone()),
        _ => None,
    });
    let output = output.expect("the run's output");
    let words = |c: &str| -> Vec<String> {
        match &output.column(c).unwrap_or_else(|| panic!("no {c}")).values {
            ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
            ColumnValues::Number(v) => v.iter().map(|x| x.map_or(String::new(), |x| x.to_string())).collect(),
        }
    };
    let (process, strip, block, seam, finish) = (words("Process"), words("strip"), words("block"), words("seam"), words("Finish"));
    let out: BTreeMap<(String, String, String), String> = (0..output.rows()).filter(|&i| process[i] == "Coal dig").map(|i| ((strip[i].clone(), block[i].clone(), seam[i].clone()), finish[i].clone())).collect();
    assert_eq!((output.rows(), out.len()), (100, 40), "a coal task for each of 40 seams of a block, and a prestrip one for each of their 60 benches");

    // Each seam of each block by hand. Waste: what's above it, with the coal lost to it and without the stone that went in the
    // coal. Coal: what's left at its in situ density (Preston-Sanders) and the stone, both wetted from 8 % to 9 %.
    let (mut waste, mut rom, mut ash, mut revenue) = (0.0, 0.0, 0.0, 0.0);
    for strip in 1..=4usize {
        for b in 1..=5usize {
            for (name, floor, roof, rd, raw) in SEAMS {
                let above = if name == "Top" { overburden(strip, b) } else { SEAMS[0].1 - roof };
                // As the grid holds it, in 32 bits.
                let rd = f64::from(rd as f32);
                let seam = roof - floor;
                let lost = 0.1 + 0.05 + 0.02 * seam;
                // The stone gained off the lowest seam's floor comes from below the blocks, not out of their waste.
                waste += AREA * (above + lost - if name == "Top" { 0.1 } else { 0.05 });
                let in_situ_rd = rd * (100.0 - 3.0) / (100.0 + rd * (8.0 - 3.0) - 8.0);
                let (coal, stone) = (AREA * (seam - lost) * in_situ_rd, AREA * 0.1 * 2.3);
                let tonnes = (coal + stone) * (100.0 - 8.0) / (100.0 - 9.0);
                rom += tonnes;
                // Ash is by air-dried tonnes, and its points weigh the same whatever the water.
                ash += (coal * raw + stone * 85.0) * (100.0 - 8.0) / (100.0 - 3.0);
                let day = &out[&(strip.to_string(), format!("B{b}"), name.to_string())];
                revenue += tonnes * 0.8 * if day.as_str() < "2028-01-01" { 148.0 } else { 139.0 };
            }
        }
    }
    let product = rom * 0.8;
    let (waste_cost, coal_cost) = (waste * 5.6, rom * (6.5 + 8.0 + 7.0) + product * 24.0);
    let margin = revenue - waste_cost - coal_cost;
    let wanted = [
        ("Scheduled\\Waste\\volume", waste),
        ("Scheduled\\Coal\\tonnes", rom),
        ("Scheduled\\Coal\\ash_rom", ash / rom),
        ("Product coal", product),
        ("Revenue", revenue),
        ("Waste cost", waste_cost),
        ("Coal cost", coal_cost),
        ("Margin", margin),
        ("Strip ratio", waste / rom),
        ("Cost a tonne", (waste_cost + coal_cost) / product),
        ("Margin a tonne", margin / product),
    ];
    let columns: Vec<String> = wanted.iter().map(|(n, _)| n.to_string()).collect();
    let rows = figures(&s, t, GridAsk { columns: columns.clone(), ..Default::default() });
    let total = &rows[0].1;
    for ((name, by_hand), got) in wanted.iter().zip(total) {
        println!("{name}: {got}");
        close(*got, *by_hand, name);
    }

    // A bench of waste alone earns nothing and costs its digging, and has no figure a tonne.
    let benches: Vec<_> = rows.iter().filter(|r| r.0.ends_with("upper")).collect();
    assert_eq!(benches.len(), 20);
    for (label, r) in benches {
        close(r[4], 0.0, &format!("{label} revenue"));
        close(r[7], -5.6 * r[0], &format!("{label} margin"));
        assert!(r[0] > 0.0 && r[8..].iter().all(|x| x.is_nan()), "{label}: {r:?}");
    }

    // By month: what adds up adds to the same, and the totals are the same.
    let by: zd_commands::table_grid::GridAsk = serde_json::from_value(json!({ "columns": columns, "by": { "scenario": plan, "every": "month" } })).unwrap();
    let months = figures(&s, t, by);
    assert_eq!(months.iter().skip(1).map(|m| m.0.as_str()).collect::<Vec<_>>(), ["2027-07", "2027-08", "2027-09", "2027-10"]);
    for (i, (name, by_hand)) in wanted.iter().enumerate() {
        close(months[0].1[i], *by_hand, &format!("{name}, all months"));
        if ![2, 8, 9, 10].contains(&i) {
            close(months[1..].iter().map(|m| m.1[i]).sum(), *by_hand, &format!("{name}, the months added up"));
        }
    }
}

#[test]
fn the_app_s_templates_are_in_every_library_and_never_written_to_a_file() {
    // Every one opens, and has all its revisions in order.
    for item in shipped_items() {
        assert!(item.shipped && matches!(item.body, LibraryBody::Recipe(_)) && !item.note.is_empty(), "{}", item.name);
    }
    let revisions: Vec<u32> = shipped_items().iter().filter(|i| i.name == ITEM).map(|i| i.revision).collect();
    assert_eq!(revisions, (1..=revisions.len() as u32).collect::<Vec<_>>());

    let dir = Folder::new("library");
    let path = dir.0.join("Site.zdlib").to_string_lossy().into_owned();
    let listed = |path: &str| read_library(path).unwrap().latest().iter().map(|i| (i.name.clone(), i.shipped)).collect::<Vec<_>>();
    assert_eq!(listed(""), [(ITEM.to_string(), true)], "with no library file");
    assert_eq!(listed(&path), [(ITEM.to_string(), true)], "with one not there yet");

    let mut s = session();
    let t = s.run("table.import", json!({ "name": "Blocks", "csv": "Strip,Coal (t)\nS1,10\n" })).unwrap().outputs[0].id;
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }] })).unwrap();
    let refused = library_save(s.project(), &path, t, None, "mine plan", "").unwrap_err();
    assert_eq!(refused, "Mine plan is the app's own template: give yours another name");
    library_save(s.project(), &path, t, None, "Coal by strip", "").unwrap();
    assert_eq!(listed(&path), [("Coal by strip".to_string(), false), (ITEM.to_string(), true)]);
    assert_eq!(zd_io::read_library(&path).unwrap().items.len(), 1, "the site's file holds the site's alone");

    // On a table with its own rows it gives its formulas and schedule, its fields matched: the structure isn't offered.
    let preview = library_add_preview(s.project(), t, &read_library(&path).unwrap(), ITEM, None, &BTreeMap::new(), &[]).unwrap();
    assert!(!preview.fields.is_empty());
}
