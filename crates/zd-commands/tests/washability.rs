//! A table's washability filled from yield and ash grids (0111 decision 6, 0135): `Session::add_washability`. One seam,
//! 2 m thick at RD 1.5, on a 25 m lattice, its washability one thing west of easting 62.5 and another east of it.

use std::path::{Path, PathBuf};

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{WashCut, WashGrids};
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
