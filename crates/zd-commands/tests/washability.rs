//! A table's washability filled from yield and ash grids (0111 decision 6, 0135): `Session::add_washability`. One seam,
//! 2 m thick at RD 1.5, on a 25 m lattice, its washability one thing west of easting 62.5 and another east of it.

use std::path::{Path, PathBuf};

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{PlantStep, WashCut, WashGrids};
use zd_core::{AttrValue, Attributes, Body, Change, ColumnValues, ObjectId, Project, RunId, RunStep, Solid, Table, TriMesh};
use zd_io::ProjectStore;

const GE: f64 = 500_000.0;
const GN: f64 = 7_000_000.0;
const STEP: f64 = 25.0;
/// Every answer is by hand; f32 grids and an average hold it to a part in a million.
const TOLERANCE: f64 = 1e-6;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zd-washability-{tag}-{}-{}", std::process::id(), RunId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A grid in Vulcan's plain layout, 13 by 9 nodes: `west` at nodes up to 50 m east, `east` past them.
fn grid(west: f32, east: f32) -> Vec<u8> {
    let (cols, rows) = (13usize, 9usize);
    let mut out = b"SYNTHETIC SEAM GRID             ".to_vec();
    for v in [GE, GE + (cols - 1) as f64 * STEP, GN, GN + (rows - 1) as f64 * STEP] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [(cols * rows) as i32, 0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [STEP as f32, STEP as f32] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [cols as i32, rows as i32] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for k in 0..cols * rows {
        let z = if k % cols <= 2 { west } else { east };
        out.extend_from_slice(&z.to_be_bytes());
        out.extend_from_slice(&1i32.to_be_bytes());
    }
    out
}

/// Cumulative floats: west 30 % at 5 and 60 % at 8 from raw 25; east 10 % at 10 and 40 % at 12 from raw 35.
const CUMULATIVE: [(&str, f32, f32); 5] = [("y130", 30.0, 10.0), ("a130", 5.0, 10.0), ("y140", 60.0, 40.0), ("a140", 8.0, 12.0), ("as", 25.0, 35.0)];

fn write_model(dir: &Path, washability: &[(&str, f32, f32)]) {
    for (name, bytes) in [("roof", grid(92.0, 92.0)), ("floor", grid(90.0, 90.0)), ("rd", grid(1.5, 1.5))] {
        std::fs::write(dir.join(format!("cl_{name}.asg")), bytes).unwrap();
    }
    let (mut head, mut row) = ("horizon,parent,material,working,roof,floor,rd".to_string(), "cl,,coal,yes,cl_roof.asg,cl_floor.asg,cl_rd.asg".to_string());
    for (code, west, east) in washability {
        std::fs::write(dir.join(format!("cl_{code}.asg")), grid(*west, *east)).unwrap();
        head.push_str(&format!(",{code}"));
        row.push_str(&format!(",cl_{code}.asg"));
    }
    std::fs::write(dir.join("stack.csv"), format!("{head}\n{row}\n")).unwrap();
}

/// A block of the whole seam, 25 m north to south over one row of nodes, from `x0` to `x1` east.
fn block(x0: f64, x1: f64) -> TriMesh {
    let (y0, y1) = (GN + 37.5, GN + 62.5);
    let vertices = (0..8).map(|i| [GE + if i & 1 == 1 { x1 } else { x0 }, if i >> 1 & 1 == 1 { y1 } else { y0 }, if i >> 2 & 1 == 1 { 92.0 } else { 90.0 }]).collect();
    let triangles = vec![[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    TriMesh::new(vertices, triangles)
}

/// Strip 1's block over both sides (3,750 t), strip 2's all on the west (1,875 t), in a table with Interrogate and a
/// reserves dataflow, not yet run: the session, the table and the dataflow.
fn case(dir: &Path) -> (Session, ObjectId, ObjectId) {
    let mut project = Project::new();
    for (strip, x0, x1) in [("1", 37.5, 87.5), ("2", 12.5, 37.5)] {
        let words = [("seam", "cl"), ("horizon", "cl"), ("material", "coal"), ("strip", strip), ("block", "A")];
        let attributes: Attributes = words.iter().map(|(k, v)| (k.to_string(), AttrValue::Text(v.to_string()))).collect();
        project.apply(RunId::new(), vec![Change::Create { name: format!("{strip}_A_cl"), layer: "blocks".into(), attributes, body: Body::Solid(Solid::new(block(x0, x1)).unwrap()) }]).unwrap();
    }
    let path = dir.join("pit.zdproj");
    ProjectStore::create(&path).unwrap().save(&project, "[]").unwrap();
    let mut s = Session::open(&path).unwrap();
    let model = s.run("seam.build_model", json!({ "definition": dir.join("stack.csv").to_string_lossy(), "layer": "geology" })).unwrap().outputs[0].id;
    let content = json!({
        "fields": [
            { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "rule": { "by": "weighted_by", "field": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "rule": { "by": "weighted_by", "field": "volume", "times": "rd" }, "from": "attribute", "attribute": "as" },
        ],
        "steps": [{ "step": "initialise" }, { "step": "in_situ" }, { "step": "final" }],
    });
    let flow = s.run("dataflow.save", json!({ "name": "Reserves", "content": content })).unwrap().outputs[0].id;
    let record = s.run("table.take_in", json!({ "name": "Base", "layers": ["blocks"], "dataflow": flow, "model": model, "interrogate": { "model": model } })).unwrap();
    let id = record.outputs.iter().map(|o| o.id).find(|id| matches!(s.project().object(*id).unwrap().body, Body::Table(_))).unwrap();
    (s, id, flow)
}

fn grids(cuts: &[(f64, &str, &str)]) -> WashGrids {
    WashGrids { name: "Wash".into(), cuts: cuts.iter().map(|(d, y, a)| WashCut { density: *d, floats: y.to_string(), ash: a.to_string() }).collect(), raw_ash: "as".into() }
}

fn both() -> WashGrids {
    grids(&[(1.3, "y130", "a130"), (1.4, "y140", "a140")])
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("a table") };
    (**t).clone()
}

/// A column by strip: strip 1's then strip 2's.
fn by_strip(t: &Table, name: &str) -> [Option<f64>; 2] {
    let ColumnValues::Text(strips) = &t.column("strip").unwrap().values else { panic!("words") };
    let c = t.column(name).unwrap_or_else(|| panic!("no column {name}: {:?}", t.columns.iter().map(|c| &c.name).collect::<Vec<_>>()));
    let ColumnValues::Number(v) = &c.values else { panic!("{name} is words") };
    ["1", "2"].map(|s| strips.iter().position(|w| w.as_deref() == Some(s)).and_then(|r| v[r]))
}

fn near(got: Option<f64>, want: f64, what: &str) {
    let got = got.unwrap_or_else(|| panic!("{what}: no value"));
    assert!((got - want).abs() <= TOLERANCE * want.abs().max(1.0), "{what}: {got}, not {want}");
}

/// By hand. Strip 1: 20 % floats at 1.30, their ash (30 × 5 + 10 × 10) / 40 = 6.25, not the 7.5 of a plain average; 50 %
/// at 1.40, (60 × 8 + 40 × 12) / 100 = 9.6; raw 30. So 30 % between, at (4.8 − 1.25) / 30 = 11.8333, and 50 % of sinks at
/// (30 − 4.8) / 50 = 50.4. Strip 2, the west alone: 30 % at 5, 30 % at (4.8 − 1.5) / 30 = 11, 40 % at (25 − 4.8) / 40 = 50.5.
fn holds_the_answer(t: &Table) {
    let want = [
        ("F1.30", [(750.0, 6.25), (562.5, 5.0)]),
        ("1.30-1.40", [(1125.0, 355.0 / 30.0), (562.5, 11.0)]),
        ("S1.40", [(1875.0, 50.4), (750.0, 50.5)]),
    ];
    assert_eq!(t.fraction_sets.len(), 1);
    assert_eq!(t.fraction_sets[0].fractions(), want.map(|(l, _)| l));
    for (label, strips) in want {
        let (tonnes, ash) = (by_strip(t, &format!("Wash\\{label}\\tonnes")), by_strip(t, &format!("Wash\\{label}\\ash")));
        for k in 0..2 {
            near(tonnes[k], strips[k].0, &format!("strip {} {label} tonnes", k + 1));
            near(ash[k], strips[k].1, &format!("strip {} {label} ash", k + 1));
        }
    }
}

#[test]
fn cumulative_grids_fill_each_record_s_fractions() {
    let t = TempDir::new("cumulative");
    write_model(&t.0, &CUMULATIVE);
    let (mut s, id, flow) = case(&t.0);
    let (before, steps) = (table(&s, id), s.undo_steps());
    let rows = s.add_washability(id, &both()).unwrap();
    let added = table(&s, id);
    assert!(matches!(&added.steps[..], [RunStep::Interrogate(_), RunStep::Reserves(_), RunStep::Rows(r)] if r.dataflow == rows));
    let RunStep::Interrogate(i) = &added.steps[0] else { unreachable!() };
    assert_eq!(i.weights["a130"], ["rd", "y130"], "a floats ash is averaged by the tonnes that float");
    assert_eq!(s.undo_steps(), steps + 1, "one undo");
    s.run_table(id, &[]).unwrap();
    let ran = table(&s, id);
    holds_the_answer(&ran);
    near(by_strip(&ran, "Insitu\\Coal\\floats_140")[0], 50.0, "the yield as sampled, on the table");
    // The fractions add up over both strips by the grid's own rules: 1,312.5 t of floats at 1.30, 7,500 ash units over them.
    let all: Vec<usize> = (0..ran.rows()).collect();
    near(zd_commands::reserves_view::add_up_column(&ran, "Wash\\F1.30\\ash", &all), (750.0 * 6.25 + 562.5 * 5.0) / 1312.5, "both strips' floats ash");
    // Run again gives the same, with the set kept.
    s.run_table(id, &[]).unwrap();
    holds_the_answer(&table(&s, id));
    s.undo();
    s.undo();
    s.undo();
    assert_eq!(table(&s, id), before, "taken back whole");
    let Body::Dataflow(d) = &s.project().object(flow).unwrap().body else { unreachable!() };
    assert_eq!(d.fields.len(), 4, "the reserves dataflow too");
}

/// A site whose grids give each fraction by itself switches one line of the formula on, and gets the same answer.
#[test]
fn grids_a_fraction_each_need_one_line_of_the_formula() {
    let t = TempDir::new("each");
    // The same coal: between 1.30 and 1.40, west 30 % at 11, east 30 % at 3.8 / 30 = 12.6667.
    write_model(&t.0, &[("y130", 30.0, 10.0), ("a130", 5.0, 10.0), ("y140", 30.0, 30.0), ("a140", 11.0, 380.0 / 30.0), ("as", 25.0, 35.0)]);
    let (mut s, id, _) = case(&t.0);
    let rows = s.add_washability(id, &both()).unwrap();
    let object = s.project().object(rows).unwrap().clone();
    let Body::Dataflow(d) = &object.body else { unreachable!() };
    let mut d = (**d).clone();
    let script = &mut d.steps[0].formula.as_mut().unwrap().script;
    assert_eq!(script.matches("    # floats = running_total(floats)").count(), 1);
    *script = script.replace("    # floats = running_total(floats)", "    floats = running_total(floats)");
    s.run("dataflow.save", json!({ "dataflow": rows, "name": object.name, "content": d })).unwrap();
    s.run_table(id, &[]).unwrap();
    holds_the_answer(&table(&s, id));
}

/// A curve that can't be is said with its strip and cut, that record left empty and the rest filled: never filled in.
#[test]
fn a_curve_that_falls_is_said_and_left_empty() {
    // On the east alone, so strip 1, over both sides, is wrong and strip 2 right: 65 % floats at 1.30 and 50 at 1.40; and
    // a raw ash of 62.5, whose sinks would be 57.7 of ash in 50 of coal.
    for (code, east, said) in [("y130", 100.0, "the yield falls at 1.30-1.40"), ("as", 100.0, "S1.40 works out under 0 or over 100")] {
        let t = TempDir::new("falls");
        let mut model = CUMULATIVE;
        for m in model.iter_mut().filter(|m| m.0 == code) {
            m.2 = east;
        }
        write_model(&t.0, &model);
        let (mut s, id, _) = case(&t.0);
        s.add_washability(id, &both()).unwrap();
        let records = s.run_table(id, &[]).unwrap();
        let words = serde_json::to_string(&records).unwrap();
        assert!(words.contains(said), "{code}: {words}");
        let ran = table(&s, id);
        let tonnes = by_strip(&ran, "Wash\\F1.30\\tonnes");
        assert_eq!(tonnes[0], None, "{code}: strip 1 is left empty");
        near(tonnes[1], 562.5, "strip 2 is filled");
        near(by_strip(&ran, "Insitu\\Coal\\volume")[0], 2500.0, "its reserves are untouched");
    }
}

#[test]
fn an_empty_set_is_taken_over_and_what_can_t_be_filled_is_refused_whole() {
    let t = TempDir::new("refused");
    write_model(&t.0, &CUMULATIVE);
    let (mut s, id, _) = case(&t.0);
    s.run("table.fraction_set", json!({ "table": id, "set": { "name": "Wash", "cuts": [1.3, 1.6], "qualities": ["ash", "cv"] } })).unwrap();
    let before = table(&s, id);
    let objects = s.project().objects().count();
    let mut refused = |g: WashGrids| {
        let e = s.add_washability(id, &g).unwrap_err().to_string();
        assert_eq!((table(&s, id), s.project().objects().count()), (before.clone(), objects), "nothing kept: {e}");
        e
    };
    assert!(refused(grids(&[(1.3, "y130", "a130"), (1.4, "y135", "a140")])).contains("no y135 grid"));
    assert!(refused(grids(&[(1.4, "y140", "a140"), (1.3, "y130", "a130")])).contains("rising from the lightest"));
    assert!(refused(grids(&[(1.3, "y130", "y130")])).contains("picked twice"));
    assert!(refused(grids(&[(1.3, "y130", "")])).contains("needs its yield grid and its ash grid"));
    s.add_washability(id, &both()).unwrap();
    s.run_table(id, &[]).unwrap();
    holds_the_answer(&table(&s, id));
    assert!(s.add_washability(id, &both()).unwrap_err().to_string().contains("carries washability already"));
}

/// The model `write_model` writes, added, run, and what was said.
fn ran(tag: &str, model: &[(&str, f32, f32)], cuts: &[(f64, &str, &str)]) -> (Table, String) {
    let t = TempDir::new(tag);
    write_model(&t.0, model);
    let (mut s, id, _) = case(&t.0);
    s.add_washability(id, &grids(cuts)).unwrap();
    let said = serde_json::to_string(&s.run_table(id, &[]).unwrap()).unwrap();
    (table(&s, id), said)
}

/// A site's yields may run from 0 to 1, with its ash the same or per cent: the same coal, the same answer.
#[test]
fn grids_from_0_to_1_are_put_to_per_cent() {
    let cuts = [(1.3, "y130", "a130"), (1.4, "y140", "a140")];
    for (tag, parts) in [("all", "ya"), ("yields", "y"), ("ash", "a")] {
        let model = CUMULATIVE.map(|(code, west, east)| if parts.contains(&code[..1]) { (code, west / 100.0, east / 100.0) } else { (code, west, east) });
        let (t, _) = ran(tag, &model, &cuts);
        holds_the_answer(&t);
        near(by_strip(&t, "Insitu\\Coal\\floats_140")[0], 50.0, "the yield on the table is per cent");
    }
}

/// Two seams on two scales have no one formula: refused, naming them, and nothing kept.
#[test]
fn seams_on_two_scales_are_refused() {
    let t = TempDir::new("scales");
    write_model(&t.0, &CUMULATIVE);
    for (name, bytes) in [("roof", grid(85.0, 85.0)), ("floor", grid(84.0, 84.0)), ("rd", grid(1.5, 1.5)), ("y130", grid(0.3, 0.1)), ("a130", grid(5.0, 10.0)), ("y140", grid(0.6, 0.4)), ("a140", grid(8.0, 12.0)), ("as", grid(25.0, 35.0))] {
        std::fs::write(t.0.join(format!("dl_{name}.asg")), bytes).unwrap();
    }
    let stack = std::fs::read_to_string(t.0.join("stack.csv")).unwrap();
    let second = stack.lines().nth(1).unwrap().replace("cl", "dl");
    std::fs::write(t.0.join("stack.csv"), format!("{stack}{second}\n")).unwrap();
    let (mut s, id, _) = case(&t.0);
    let before = table(&s, id);
    let e = s.add_washability(id, &both()).unwrap_err().to_string();
    assert!(e.contains("the y140 grids aren't all on one scale: dl's runs from 0 to 1 and cl's is per cent"), "{e}");
    assert_eq!(table(&s, id), before);
}

/// A yield of 0 after a cut with some isn't a reading: said, its fraction none and its coal in the next. At 1.35 the coal
/// from 1.30 to 1.40 is all in 1.35 to 1.40; at 1.40, the last, it's in the sinks: strip 1's 80 % at (30 − 1.25) / 0.8.
#[test]
fn a_cut_never_measured_goes_into_the_next_fraction() {
    let model = [&CUMULATIVE[..], &[("y135", 0.0, 0.0), ("a135", 0.0, 0.0)]].concat();
    let (t, said) = ran("between", &model, &[(1.3, "y130", "a130"), (1.35, "y135", "a135"), (1.4, "y140", "a140")]);
    assert_eq!(said.matches("no reading at the heavier cut of 1.30-1.35").count(), said.matches("in the fraction after it (2 times)").count(), "both records in one line: {said}");
    assert!(said.contains("no reading at the heavier cut of 1.30-1.35"), "{said}");
    for (label, want) in [("F1.30", (750.0, 6.25)), ("1.35-1.40", (1125.0, 355.0 / 30.0)), ("S1.40", (1875.0, 50.4))] {
        near(by_strip(&t, &format!("Wash\\{label}\\tonnes"))[0], want.0, label);
        near(by_strip(&t, &format!("Wash\\{label}\\ash"))[0], want.1, label);
    }
    near(by_strip(&t, "Wash\\1.30-1.35\\tonnes")[0], 0.0, "none there");
    let none = CUMULATIVE.map(|(code, west, east)| if code.ends_with("140") { (code, 0.0, 0.0) } else { (code, west, east) });
    let (t, said) = ran("last", &none, &[(1.3, "y130", "a130"), (1.4, "y140", "a140")]);
    assert!(said.contains("no reading at the heavier cut of 1.30-1.40"), "{said}");
    near(by_strip(&t, "Wash\\S1.40\\tonnes")[0], 3000.0, "the rest");
    near(by_strip(&t, "Wash\\S1.40\\ash")[0], 28.75 / 0.8, "its ash");
}

/// Nothing floating at the lightest cut is a reading, and nothing at any is none.
#[test]
fn nothing_floating_at_the_lightest_cut_is_a_reading() {
    let model = [&CUMULATIVE[..], &[("y125", 0.0, 0.0), ("a125", 0.0, 0.0)]].concat();
    let (t, said) = ran("lightest", &model, &[(1.25, "y125", "a125"), (1.3, "y130", "a130"), (1.4, "y140", "a140")]);
    assert!(!said.contains("no reading"), "{said}");
    for (label, want) in [("1.25-1.30", (750.0, 6.25)), ("1.30-1.40", (1125.0, 355.0 / 30.0)), ("S1.40", (1875.0, 50.4))] {
        near(by_strip(&t, &format!("Wash\\{label}\\tonnes"))[0], want.0, label);
        near(by_strip(&t, &format!("Wash\\{label}\\ash"))[0], want.1, label);
    }
    near(by_strip(&t, "Wash\\F1.25\\tonnes")[0], 0.0, "none there");
    let none = CUMULATIVE.map(|(code, west, east)| if code == "as" { (code, west, east) } else { (code, 0.0, 0.0) });
    let (t, said) = ran("none", &none, &[(1.3, "y130", "a130"), (1.4, "y140", "a140")]);
    assert!(said.contains("nothing floats at any cut"), "{said}");
    assert!(t.column("Wash\\S1.40\\tonnes").is_none_or(|c| matches!(&c.values, ColumnValues::Number(v) if v.iter().all(Option::is_none))), "left empty, not all sinks");
}

/// With no raw ash grid, a curve that floats nearly all the coal at 2.00 gives it: 99 % there at the raw ash, so the last
/// 1 % is at it too, and 1.40 to 2.00 is 39 % of strip 2's at (99 x 25 - 480) / 39. One that stops short is refused.
#[test]
fn a_curve_to_nearly_all_the_coal_needs_no_raw_ash_grid() {
    let t = TempDir::new("no-raw");
    write_model(&t.0, &[&CUMULATIVE[..4], &[("y200", 99.0, 99.0), ("a200", 25.0, 35.0)]].concat());
    let (mut s, id, _) = case(&t.0);
    let before = table(&s, id);
    let none = |cuts: &[(f64, &str, &str)]| WashGrids { raw_ash: String::new(), ..grids(cuts) };
    let short = s.add_washability(id, &none(&[(1.3, "y130", "a130"), (1.4, "y140", "a140")])).unwrap_err().to_string();
    assert!(short.contains("y140 never passes 60.0 %"), "{short}");
    assert_eq!(table(&s, id), before);
    s.add_washability(id, &none(&[(1.3, "y130", "a130"), (1.4, "y140", "a140"), (2.0, "y200", "a200")])).unwrap();
    s.run_table(id, &[]).unwrap();
    let t = table(&s, id);
    for (label, want) in [("F1.30", (562.5, 5.0)), ("1.30-1.40", (562.5, 11.0)), ("1.40-2.00", (1875.0 * 0.39, 1995.0 / 39.0)), ("S2.00", (18.75, 25.0))] {
        near(by_strip(&t, &format!("Wash\\{label}\\tonnes"))[1], want.0, label);
        near(by_strip(&t, &format!("Wash\\{label}\\ash"))[1], want.1, label);
    }
}

/// Cumulative ash that falls as the cut rises is said, and the curve kept: 5 % at 1.30, 4 at 1.40, all on the west.
#[test]
fn floats_that_get_cleaner_are_said() {
    let model = CUMULATIVE.map(|(code, west, east)| if code == "a140" { (code, 4.0, east) } else { (code, west, east) });
    let (t, said) = ran("cleaner", &model, &[(1.3, "y130", "a130"), (1.4, "y140", "a140")]);
    assert!(said.contains("the floats' ash falls at 1.30-1.40"), "{said}");
    near(by_strip(&t, "Wash\\1.30-1.40\\ash")[1], 3.0, "(60 x 4 - 30 x 5) / 30");
}

/// A plant on the washability just filled ("Plant step plan", PL1), fed the coal in place: `changed` put in its numbers.
fn plant_on(s: &mut Session, id: ObjectId, step: &PlantStep, changed: &[(&str, f64)]) -> (ObjectId, ObjectId) {
    let (flow, numbers) = s.add_plant(id, step).unwrap();
    let object = s.project().object(numbers).unwrap().clone();
    let Body::ParameterTable(p) = &object.body else { panic!("a parameter table") };
    let mut p = (**p).clone();
    for (name, x) in changed {
        assert!(p.rows[0].values.insert(name.to_string(), zd_core::ParamValue::Number(*x)).is_some(), "no {name}");
    }
    s.run("parameters.save", json!({ "table": numbers, "name": object.name, "content": p })).unwrap();
    (flow, numbers)
}

fn fed_in_place(densities: &[f64]) -> PlantStep {
    PlantStep { feed: "Insitu\\Coal\\tonnes".into(), clean: "Insitu\\Coal\\tonnes".into(), ..PlantStep::at(densities) }
}

/// Cut perfectly at 1.40 with nothing taken off, strip 1's 3,750 t makes 50 % at 9.6 % and strip 2's 1,875 t 60 % at 8 %:
/// 3,000 t of 5,625 at (1,875 x 9.6 + 1,125 x 8) / 3,000 = 9 %. The washability runs first, then the plant, in one run.
#[test]
fn a_plant_washes_what_the_grids_gave() {
    let t = TempDir::new("plant");
    write_model(&t.0, &CUMULATIVE);
    let (mut s, id, _) = case(&t.0);
    s.run_table(id, &[]).unwrap();
    let rows = s.add_washability(id, &both()).unwrap();
    let (before, steps, objects) = (table(&s, id), s.undo_steps(), s.project().objects().count());
    s.add_plant(id, &fed_in_place(&[1.4])).unwrap();
    assert_eq!(s.undo_steps(), steps + 1, "one undo");
    s.undo();
    assert_eq!((table(&s, id), s.project().objects().count()), (before, objects), "taken back whole");

    let perfect = [("offset", 0.0), ("ep", 0.0), ("coarse_share", 100.0), ("dilution", 0.0), ("yield_factor", 1.0), ("breaker_reject", 0.0)];
    let (flow, numbers) = plant_on(&mut s, id, &fed_in_place(&[1.3, 1.4]), &perfect);
    let added = table(&s, id);
    assert!(matches!(&added.steps[..], [_, RunStep::Reserves(_), RunStep::Rows(w), RunStep::Rows(p)] if w.dataflow == rows && p.dataflow == flow));
    let named = |id: ObjectId| s.project().object(id).unwrap().name.clone();
    assert_eq!((named(flow).as_str(), named(numbers).as_str()), ("Plant", "Plant numbers"));
    s.run_table(id, &[]).unwrap();
    let ran = table(&s, id);
    for (d, yields, ash) in [("1.30", [20.0, 30.0], [6.25, 5.0]), ("1.40", [50.0, 60.0], [9.6, 8.0])] {
        let (y, a) = (by_strip(&ran, &format!("Plant\\{d}\\yield")), by_strip(&ran, &format!("Plant\\{d}\\ash")));
        for k in 0..2 {
            near(y[k], yields[k], &format!("strip {} yield at {d}", k + 1));
            near(a[k], ash[k], &format!("strip {} ash at {d}", k + 1));
        }
    }
    let all: Vec<usize> = (0..ran.rows()).collect();
    for (column, want) in [("yield", 100.0 * 3000.0 / 5625.0), ("ash", 9.0), ("product", 3000.0), ("rejects", 2625.0)] {
        near(zd_commands::reserves_view::add_up_column(&ran, &format!("Plant\\1.40\\{column}"), &all), want, column);
    }

    // The same number changed and run again is the plant's new answer; the washability is as it was.
    let Body::ParameterTable(p) = &s.project().object(numbers).unwrap().body else { unreachable!() };
    let mut p = (**p).clone();
    assert_eq!(p.filters, ["seam"], "a seam's own row fits on its level");
    p.rows[0].values.insert("yield_factor".into(), zd_core::ParamValue::Number(0.9));
    s.run("parameters.save", json!({ "table": numbers, "name": "Plant numbers", "content": p })).unwrap();
    s.run_table(id, &[]).unwrap();
    near(by_strip(&table(&s, id), "Plant\\1.40\\yield")[0], 45.0, "by the yield factor");
    holds_the_answer(&table(&s, id));
}

#[test]
fn a_plant_that_can_t_be_put_on_is_refused_whole() {
    let t = TempDir::new("plant-refused");
    write_model(&t.0, &CUMULATIVE);
    let (mut s, id, _) = case(&t.0);
    let refused = |s: &mut Session, step: PlantStep, why: &str| {
        let (before, objects, steps) = (table(s, id), s.project().objects().count(), s.undo_steps());
        let e = s.add_plant(id, &step).unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
        assert_eq!((table(s, id), s.project().objects().count(), s.undo_steps()), (before, objects, steps), "nothing kept: {e}");
    };
    refused(&mut s, fed_in_place(&[1.4]), "has no washability, which the plant's yields");
    s.add_washability(id, &both()).unwrap();
    refused(&mut s, fed_in_place(&[1.4]), "run the table if it hasn't been");
    s.run_table(id, &[]).unwrap();
    refused(&mut s, PlantStep::at(&[1.4]), "no column of numbers ROM\\Coal\\tonnes_ad");
    refused(&mut s, fed_in_place(&[]), "needs a density");
    refused(&mut s, fed_in_place(&[1.5, 1.4]), "rise from the lightest");
    refused(&mut s, PlantStep { wash: Some("Lab".into()), ..fed_in_place(&[1.4]) }, "no washability called Lab");
    s.add_plant(id, &fed_in_place(&[1.4])).unwrap();
    refused(&mut s, fed_in_place(&[1.5]), "has a Plant already");
    // Another plant under a name of its own is a step of its own.
    s.add_plant(id, &PlantStep { name: "Plant B".into(), wash: Some("wash".into()), ..fed_in_place(&[1.5]) }).unwrap();
    s.run_table(id, &[]).unwrap();
    let ran = table(&s, id);
    assert!(by_strip(&ran, "Plant\\1.40\\yield")[0].is_some() && by_strip(&ran, "Plant B\\1.50\\yield")[0].is_some());
}

/// The same two strips beside a perfect cut: a plant with nothing between it and the coal is on the perfect cut's line, at
/// 1,312.5 t of 5,625 (23.33 %) at 5.71 % ash and 3,000 t (53.33 %) at 9 %, and keeps all of what's lighter and none of the
/// rest. Strip 1 alone is its own 50 % at 9.6 %. Densities are changed after, one undo, the formula and the numbers kept.
#[test]
fn what_a_plant_makes_is_beside_a_perfect_cut_and_its_densities_change() {
    use zd_commands::builtin::{plant_made, plants_on};
    let t = TempDir::new("plant-made");
    write_model(&t.0, &CUMULATIVE);
    let (mut s, id, _) = case(&t.0);
    s.run_table(id, &[]).unwrap();
    s.add_washability(id, &both()).unwrap();
    assert!(plants_on(s.project(), &table(&s, id)).is_empty(), "washability is no plant");
    let perfect = [("offset", 0.0), ("ep", 0.0), ("coarse_share", 100.0), ("dilution", 0.0), ("yield_factor", 1.0), ("breaker_reject", 0.0)];
    let (flow, numbers) = plant_on(&mut s, id, &fed_in_place(&[1.3, 1.4]), &perfect);
    let made = |s: &Session, node: &[&str]| plant_made(s.project(), id, flow, &node.iter().map(|w| w.to_string()).collect::<Vec<_>>(), &Default::default()).unwrap();
    let on = plants_on(s.project(), &table(&s, id));
    assert_eq!((on.len(), on[0].name.as_str(), on[0].numbers, &on[0].densities[..]), (1, "Plant", Some(numbers), &[1.3, 1.4][..]));
    let m = made(&s, &[]);
    assert!(!m.ran && m.waiting == [1.3, 1.4] && m.at.is_empty(), "not run yet");
    let changed = |s: &Session| zd_commands::builtin::changed_since(s.project(), s.log(), id).unwrap();
    assert_eq!(changed(&s).not_run, ["Wash from grids", "Plant"], "out of date till both have run");
    s.run_table(id, &[]).unwrap();
    assert!(changed(&s).is_empty(), "{:?}", changed(&s));

    let m = made(&s, &[]);
    assert!(m.ran && m.waiting.is_empty() && m.said.is_none() && m.without == 0, "{m:?}");
    near(Some(m.rom), 5625.0, "fed");
    let first = (750.0 * 6.25 + 562.5 * 5.0) / 1312.5;
    for (k, (y, ash)) in [(100.0 * 1312.5 / 5625.0, first), (100.0 * 3000.0 / 5625.0, 9.0)].into_iter().enumerate() {
        near(m.at[k].yields, y, "the plant");
        near(m.at[k].ash, ash, "the plant's ash");
        near(Some(m.perfect[k].yields), y, "a perfect cut");
        near(Some(m.perfect[k].ash), ash, "a perfect cut's ash");
    }
    let shares: f64 = m.fractions.iter().map(|f| f.share).sum();
    near(Some(shares), 100.0, "the fractions are all of the feed");
    assert_eq!(m.at[1].cuts, Some([1.4, 1.4]));
    for (k, kept) in m.at[1].kept.iter().enumerate().filter(|(_, k)| k.is_some()) {
        near(*kept, if k < 2 { 100.0 } else { 0.0 }, &m.fractions[k].label);
    }
    let strip = m_strip(&table(&s, id));
    let one = made(&s, &strip.iter().map(String::as_str).collect::<Vec<_>>());
    near(one.at[1].yields, 50.0, "strip 1 alone");
    near(one.at[1].ash, 9.6, "strip 1 alone's ash");
    near(Some(one.perfect[1].ash), 9.6, "strip 1 alone, cut perfectly");

    // The densities changed: one undo, a site's own line and number kept, the new one worked out by the next run.
    let script = |s: &Session| {
        let Body::Dataflow(d) = &s.project().object(flow).unwrap().body else { panic!("a dataflow") };
        ((**d).clone(), d.steps[0].script().unwrap().to_string())
    };
    let (mut d, was) = script(&s);
    let ours = was.replace("def formula(row, p):\n", "def formula(row, p):\n    # checked against the plant in June\n");
    d.steps[0].formula.as_mut().unwrap().script = ours.clone();
    s.run("dataflow.save", json!({ "dataflow": flow, "name": "Plant", "content": d })).unwrap();
    let set = |s: &mut Session, flow: ObjectId, d: &[f64]| s.run("table.plant_densities", json!({ "table": id, "dataflow": flow, "densities": d })).map_err(|e| e.to_string());
    let steps = s.undo_steps();
    set(&mut s, flow, &[1.35, 1.4]).unwrap();
    assert_eq!(s.undo_steps(), steps + 1, "one undo");
    assert!(script(&s).1.contains("checked against the plant in June"));
    assert_eq!(made(&s, &[]).waiting, [1.35], "worked out by the next run");
    assert!(!table(&s, id).columns.iter().any(|c| c.name.starts_with("Plant\\1.30\\")), "1.30 is off the table at once");
    assert_eq!((changed(&s).others, changed(&s).not_run.len()), (vec!["Plant".to_string()], 0), "out of date till it's run");
    s.run_table(id, &[]).unwrap();
    assert!(changed(&s).is_empty(), "{:?}", changed(&s));
    let m = made(&s, &[]);
    assert_eq!(m.at.iter().map(|a| a.density).collect::<Vec<_>>(), [1.35, 1.4]);
    near(m.at[1].yields, 100.0 * 3000.0 / 5625.0, "1.40 is as it was");
    // 1.35 takes what's lighter than it: the first fraction, and the second as it's taken at 1.35 itself.
    near(m.at[0].yields, 100.0 * 3000.0 / 5625.0, "1.35 cuts at the middle of 1.30 to 1.40");
    s.undo();
    s.undo();
    assert!(table(&s, id).column("Plant\\1.30\\yield").is_some() && script(&s).1 == ours, "taken back whole");
    set(&mut s, flow, &[1.35, 1.4]).unwrap();
    set(&mut s, flow, &[1.3, 1.4]).unwrap();
    assert_eq!(script(&s).1, ours, "and back, word for word");

    for (densities, why) in [(&[][..], "needs a density"), (&[1.4, 1.3], "rise from the lightest")] {
        assert!(set(&mut s, flow, densities).unwrap_err().contains(why));
    }
    assert!(set(&mut s, numbers, &[1.4]).unwrap_err().contains("isn't a plant of this table"));
    // Something else of the table reading a density keeps it on.
    s.run_table(id, &[]).unwrap();
    s.run("table.calculate", json!({ "table": id, "column": { "name": "best", "rule": { "by": "same", "total": "largest" }, "script": "def formula(row):\n    row.best = row[\"Plant\\\\1.40\\\\yield\"]\n" } })).unwrap();
    let (before, steps) = (table(&s, id), s.undo_steps());
    let why = set(&mut s, flow, &[1.3]).unwrap_err();
    assert!(why.contains("best's formula reads Plant\\1.40\\"), "{why}");
    assert!(table(&s, id) == before && s.undo_steps() == steps, "nothing changed");
}

/// The node of strip 1: the words above it, then its own.
fn m_strip(t: &zd_core::Table) -> Vec<String> {
    let levels = t.level_names();
    let strip = levels.iter().position(|l| l == "strip").unwrap();
    let words = |l: &str| if let zd_core::ColumnValues::Text(v) = &t.column(l).unwrap().values { v.clone() } else { panic!("words") };
    let row = words("strip").iter().position(|w| w.as_deref() == Some("1")).unwrap();
    levels[..=strip].iter().map(|l| words(l)[row].clone().unwrap_or_default()).collect()
}
