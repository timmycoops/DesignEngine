//! Seam stack definitions and models through the registry, on synthetic Vulcan grids with known
//! answers: a seam `c` split by a parting into `cu` and `cl`, a seam `n` above and `l` below.
//!
//! The last test is opt-in, on a real folder of Vulcan grids (client data, never committed):
//! `ZD_SEAM_GRIDS=<folder> ZD_SEAM_PREFIX=<prefix> cargo test --release -p zd-commands --test seam -- --ignored --nocapture`

use std::path::{Path, PathBuf};

use serde_json::json;
use zd_commands::{Code, Place, Session, Severity};
use zd_core::{Body, IssueKind, SeamModel};
use zd_geom::{StackHorizon, stack_issue_nodes};
use zd_io::{read_seam_definition, read_stack_grids};

const E: f64 = 500_000.0;
const N: f64 = 7_000_000.0;
const COLS: usize = 21;
const ROWS: usize = 11;

/// A fresh, empty folder under the temp directory; removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zd-seam-{tag}-{}-{}", std::process::id(), zd_core::RunId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A 21 x 11 grid at 10 m in Vulcan's plain layout; `f` takes local x, y in metres.
fn vulcan_grid(cols: usize, f: impl Fn(f64, f64) -> Option<f32>) -> Vec<u8> {
    flagged_grid(cols, |x, y| f(x, y).map_or((0.0, 0), |z| (z, 1)))
}

/// The same with every node's value and flag given.
fn flagged_grid(cols: usize, f: impl Fn(f64, f64) -> (f32, i32)) -> Vec<u8> {
    let mut out = b"SYNTHETIC SEAM GRID             ".to_vec();
    for v in [E, E + (cols - 1) as f64 * 10.0, N, N + (ROWS - 1) as f64 * 10.0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [(cols * ROWS) as i32, 0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [10.0f32, 10.0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [cols as i32, ROWS as i32] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for row in 0..ROWS {
        for col in 0..cols {
            let (value, flag) = f(col as f64 * 10.0, row as f64 * 10.0);
            out.extend_from_slice(&value.to_be_bytes());
            out.extend_from_slice(&flag.to_be_bytes());
        }
    }
    out
}

fn flat(z: f32) -> Vec<u8> {
    vulcan_grid(COLS, |_, _| Some(z))
}

/// The folder of grids, named `pit<seam>.<variable>g`. Every horizon but the parent `c` has a
/// density grid, and `cu` has raw ash too.
fn write_pit(dir: &Path) {
    let files: [(&str, Vec<u8>); 15] = [
        ("pitn.srg", flat(120.0)),
        ("pitn.sfg", flat(117.0)),
        ("pitn.rdg", flat(1.45)),
        ("pitc.srg", flat(100.0)),
        ("pitc.sfg", flat(90.0)),
        ("pitcu.srg", flat(100.0)),
        ("pitcu.sfg", flat(96.0)),
        ("pitcu.rdg", flat(1.4)),
        ("pitcu.rag", flat(12.5)),
        ("pitcl.srg", flat(94.0)),
        ("pitcl.sfg", flat(90.0)),
        ("pitcl.rdg", flat(1.5)),
        ("pitl.srg", flat(80.0)),
        ("pitl.sfg", flat(78.0)),
        ("pitl.rdg", flat(1.55)),
    ];
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
}

fn suggest(s: &mut Session, dir: &Path, csv: &Path) -> zd_commands::RunRecord {
    s.run("seam.suggest_definition", json!({ "dir": dir.to_string_lossy(), "prefix": "PIT", "path": csv.to_string_lossy() })).unwrap()
}

fn build(s: &mut Session, csv: &Path) -> Result<zd_commands::RunRecord, zd_commands::CommandError> {
    s.run("seam.build_model", json!({ "definition": csv.to_string_lossy(), "layer": "geology" }))
}

fn model(s: &Session) -> std::sync::Arc<SeamModel> {
    let objects: Vec<_> = s.project().objects().filter_map(|o| if let Body::SeamModel(m) = &o.body { Some(m.clone()) } else { None }).collect();
    objects.last().expect("a seam model").clone()
}

/// One or more seams on the 21 x 11 lattice; each `files` entry is a file name and its bytes.
fn built_from(t: &TempDir, rows: &str, files: Vec<(&str, Vec<u8>)>) -> (Session, zd_commands::RunRecord) {
    for (name, bytes) in files {
        std::fs::write(t.0.join(name), bytes).unwrap();
    }
    let csv = t.0.join("stack.csv");
    std::fs::write(&csv, format!("horizon,parent,material,working,roof,floor\n{rows}")).unwrap();
    let mut s = Session::with_builtins();
    let record = build(&mut s, &csv).unwrap();
    (s, record)
}

/// Flat at `z` west of 100 m, and flagged off holding `held` from 100 m east.
fn flagged_off_east(z: f32, held: f32) -> Vec<u8> {
    flagged_grid(COLS, move |x, _| if x < 100.0 { (z, 1) } else { (held, 0) })
}

/// As on PIT B: roof and floor both flagged off and equal, so the seam has no thickness there. The
/// surfaces are there for the stack, and the seam stops.
#[test]
fn a_seam_with_no_thickness_stays_in_the_stack_and_stops_being_a_seam() {
    let t = TempDir::new("no-thickness");
    let (s, record) = built_from(&t, "a,,coal,yes,a.srg,a.sfg\n", vec![("a.srg", flagged_off_east(110.0, 104.0)), ("a.sfg", flagged_off_east(100.0, 104.0))]);
    let m = model(&s);
    assert!(m.issues.iter().all(|i| i.kind == IssueKind::NoDensity), "{:?}", m.issues);
    assert!(record.messages.iter().any(|l| l.starts_with("a: working; coal at 110 of 231 nodes, up to 10.00 m thick")), "{:?}", record.messages);
    let grids = read_stack_grids(&m).unwrap();
    let (west, east) = (grids.roofs[0].index(5, 5), grids.roofs[0].index(15, 5));
    assert_eq!((grids.roofs[0].null_count(), grids.floors[0].null_count()), (0, 0), "both surfaces are whole");
    assert_eq!((grids.roofs[0].z[east], grids.floors[0].z[east]), (104.0, 104.0));
    let seams = grids.seams_only();
    assert!(seams.roofs[0].z[east].is_nan() && seams.floors[0].z[east].is_nan());
    assert_eq!((seams.roofs[0].z[west], seams.floors[0].z[west]), (110.0, 100.0));
}

/// As with PIT C's fr4: a roof flagged off where its floor is live, sitting 3 m above that floor. It's
/// coal, and it used to read as a null over a live floor and block the model.
#[test]
fn a_roof_flagged_off_over_real_thickness_is_still_coal() {
    let t = TempDir::new("flagged-coal");
    let (s, record) = built_from(&t, "a,,coal,yes,a.srg,a.sfg\n", vec![("a.srg", flagged_off_east(103.0, 103.0)), ("a.sfg", flat(100.0))]);
    let m = model(&s);
    assert!(!m.issues.iter().any(|i| i.kind == IssueKind::Unpaired), "{:?}", m.issues);
    assert!(record.messages.iter().any(|l| l.starts_with("a: working; coal at 231 of 231 nodes, up to 3.00 m thick")), "{:?}", record.messages);
    assert!(record.messages.iter().any(|l| l == "a roof: 121 nodes flagged off keep the heights they hold"), "{:?}", record.messages);
    assert_eq!(read_stack_grids(&m).unwrap().seams_only().roofs[0].null_count(), 0);
}

/// A surface carries on where its seam has no thickness, so it has to be in order there too.
#[test]
fn a_crossing_where_a_seam_has_no_thickness_still_blocks() {
    let t = TempDir::new("flagged-crossing");
    let files = vec![("a.srg", flagged_off_east(110.0, 90.0)), ("a.sfg", flagged_off_east(100.0, 90.0)), ("b.srg", flat(95.0)), ("b.sfg", flat(92.0))];
    let (s, _) = built_from(&t, "a,,coal,yes,a.srg,a.sfg\nb,,coal,yes,b.srg,b.sfg\n", files);
    let m = model(&s);
    let crossing = m.issues.iter().find(|i| i.kind == IssueKind::Crossing).unwrap_or_else(|| panic!("{:?}", m.issues));
    assert_eq!((crossing.horizon.as_str(), crossing.other.as_deref(), crossing.nodes, crossing.worst), ("b", Some("a"), 121, 5.0));
    assert!(crossing.blocking);
}

/// A node with nothing in it is still a gap: flagged off holding zero, over a live floor.
#[test]
fn a_roof_with_nothing_in_a_node_is_still_unpaired() {
    let t = TempDir::new("empty-node");
    let (s, _) = built_from(&t, "a,,coal,yes,a.srg,a.sfg\n", vec![("a.srg", flagged_off_east(103.0, 0.0)), ("a.sfg", flat(100.0))]);
    let m = model(&s);
    let unpaired = m.issues.iter().find(|i| i.kind == IssueKind::Unpaired).unwrap_or_else(|| panic!("{:?}", m.issues));
    assert_eq!((unpaired.nodes, unpaired.blocking), (121, true));
}

/// A hole in the grids (decision 0063): nine nodes holding nothing in roof and floor, from 50 to 70 m east and 30 to
/// 50 m north, and two more alone at the far corner. Said with where the largest is, never filled, and the model can
/// still be used where a solid keeps clear of them.
#[test]
fn holes_in_a_seams_grids_are_said_with_where_the_largest_is() {
    let t = TempDir::new("holes");
    let hole = |x: f64, y: f64| ((50.0..=70.0).contains(&x) && (30.0..=50.0).contains(&y)) || (x >= 190.0 && y == 100.0);
    let grid = move |z: f32| flagged_grid(COLS, move |x, y| if hole(x, y) { (0.0, 0) } else { (z, 1) });
    let (s, record) = built_from(&t, "a,,coal,yes,a.srg,a.sfg\n", vec![("a.srg", grid(103.0)), ("a.sfg", grid(100.0))]);
    let m = model(&s);
    let holes = m.issues.iter().find(|i| i.kind == IssueKind::Holes).unwrap_or_else(|| panic!("{:?}", m.issues));
    assert_eq!((holes.horizon.as_str(), holes.nodes, holes.at, holes.blocking), ("a", 11, Some([E + 60.0, N + 40.0]), false));
    assert!(m.is_usable(), "{:?}", m.issues);
    let text = "warning: a roof or floor holds no height at 11 nodes, the largest hole at E 500060.0 N 7000040.0: fix the geology model and import the grids again. A cut by seams refuses a solid over a hole";
    assert!(record.messages.iter().any(|l| l == text), "{:?}", record.messages);
    let note = record.notes.iter().find(|n| n.code == Some(Code::SeamHoles)).expect("a seam.holes note");
    assert_eq!((note.severity, note.value.as_ref().map(|m| m.value)), (Severity::Warning, Some(11.0)));
    // The grids are read as they are, the holes flagged for the cut.
    let grids = read_stack_grids(&m).unwrap();
    assert_eq!(grids.roofs[0].null_count(), 11);
    assert_eq!(grids.holes[0].iter().filter(|h| **h).count(), 11);
}

/// What the checks find on real models. `ZD_SEAM_DEFINITIONS` lists definition files with `;`.
#[test]
#[ignore = "needs ZD_SEAM_DEFINITIONS"]
fn a_seam_model_on_real_grids() {
    let definitions = std::env::var("ZD_SEAM_DEFINITIONS").expect("ZD_SEAM_DEFINITIONS lists definition files");
    for definition in definitions.split(';') {
        let mut s = Session::with_builtins();
        let start = std::time::Instant::now();
        let record = s.run("seam.build_model", json!({ "definition": definition, "layer": "seams" })).unwrap();
        let m = model(&s);
        let blocking: Vec<_> = m.issues.iter().filter(|i| i.blocking).collect();
        println!("{} horizons in {:.1} s, {} issues, {} blocking", m.horizons.len(), start.elapsed().as_secs_f64(), m.issues.len(), blocking.len());
        record.messages.iter().filter(|l| l.contains("flagged off")).for_each(|l| println!("  {l}"));
        blocking.iter().for_each(|i| println!("  {:?} {} with {:?}: {} nodes, worst {:.3} m", i.kind, i.horizon, i.other, i.nodes, i.worst));
    }
}

#[test]
fn a_suggested_definition_nests_the_split_and_changes_nothing() {
    let t = TempDir::new("suggest");
    write_pit(&t.0);
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    let record = suggest(&mut s, &t.0, &csv);
    assert!(!s.project().can_undo() && s.project().objects().next().is_none(), "only a file was written");
    assert_eq!(record.messages[1..6], ["n (working, 1 other grids)", "c (parent, 0 other grids)", "  cu (working, 2 other grids)", "  cl (working, 1 other grids)", "l (working, 1 other grids)"]);

    let d = read_seam_definition(&csv).unwrap();
    assert_eq!(d.folder, t.0);
    let rows: Vec<(&str, Option<&str>, bool)> = d.horizons.iter().map(|h| (h.code.as_str(), h.parent.as_deref(), h.working)).collect();
    assert_eq!(rows, [("n", None, true), ("c", None, false), ("cu", Some("c"), true), ("cl", Some("c"), true), ("l", None, true)]);
    assert_eq!((d.horizons[2].roof.as_str(), d.horizons[2].floor.as_str()), ("pitcu.srg", "pitcu.sfg"));
    assert_eq!(d.horizons[2].grids.keys().collect::<Vec<_>>(), ["ra", "rd"]);

    // An existing definition is never overwritten by accident.
    let again = s.run("seam.suggest_definition", json!({ "dir": t.0.to_string_lossy(), "prefix": "pit", "path": csv.to_string_lossy() }));
    assert!(again.unwrap_err().to_string().contains("exists"));
}

#[test]
fn a_consistent_stack_builds_with_no_issues_and_survives_a_save() {
    let t = TempDir::new("build");
    write_pit(&t.0);
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    suggest(&mut s, &t.0, &csv);
    let record = build(&mut s, &csv).unwrap();
    assert!(record.messages[0].starts_with("5 horizons (4 working) on a 21 x 11 lattice at 10 m; 15 grids read"), "{:?}", record.messages);
    assert!(record.messages.contains(&"cu: in c, working; coal at 231 of 231 nodes, up to 4.00 m thick (mean 4.00 m)".to_string()));
    assert_eq!(record.messages.last().unwrap(), "No blocking issues: the stack can be used for solids and reserves");

    let m = model(&s);
    assert!(m.issues.is_empty() && m.is_usable(), "{:?}", m.issues);
    assert_eq!(m.z_range, Some([78.0, 120.0]), "l floor to n roof");
    assert_eq!(m.working_section().map(|h| h.code.as_str()).collect::<Vec<_>>(), ["n", "cu", "cl", "l"]);
    let roof = &m.horizon("cu").unwrap().roof;
    assert_eq!(roof.file, "pitcu.srg");
    assert_eq!(roof.fingerprint.bytes, 88 + 8 * 231);
    assert_eq!(m.path(roof), t.0.join("pitcu.srg"), "linked in place, not copied");

    let path = t.0.join("pit.zdp");
    s.save(&path).unwrap();
    assert_eq!(*model(&Session::open(&path).unwrap()), *m);
    assert!(!String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains("grids/"), "no grid data written into the project");
}

#[test]
fn a_crossing_is_flagged_where_it_is_and_blocks_but_nothing_is_changed() {
    let t = TempDir::new("crossing");
    write_pit(&t.0);
    // cl's roof rises to 97.5 on the west five columns (x = 0..40), 1.5 m above cu's floor at 96.
    let bad = vulcan_grid(COLS, |x, _| Some(if x < 45.0 { 97.5 } else { 94.0 }));
    std::fs::write(t.0.join("pitcl.srg"), &bad).unwrap();
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    suggest(&mut s, &t.0, &csv);
    let record = build(&mut s, &csv).unwrap();

    let m = model(&s);
    assert!(!m.is_usable());
    let crossing = m.issues.iter().find(|i| i.kind == IssueKind::Crossing).unwrap();
    assert_eq!((crossing.horizon.as_str(), crossing.other.as_deref(), crossing.nodes), ("cl", Some("cu"), 5 * ROWS));
    assert_eq!((crossing.worst, crossing.at, crossing.blocking), (1.5, Some([E, N]), true));
    assert!(record.messages.contains(&"BLOCKING: cl roof above the floor of cu at 55 nodes, worst 1.500 m at E 500000.0 N 7000000.0".to_string()));
    // The issue as a note: blocking, coded, at its worst node in plan, by how far it overlaps (0059).
    let note = record.notes.iter().find(|n| n.code == Some(Code::SeamCrossing)).unwrap();
    assert_eq!((note.severity, note.place.clone()), (Severity::Blocking, Some(Place::Plan { at: [E, N] })));
    assert_eq!(note.value.as_ref().map(|v| (v.value, v.unit.as_str())), Some((1.5, "m")));
    assert_eq!(m.blocking_issues().count(), 1, "{:?}", m.issues);
    assert_eq!(std::fs::read(t.0.join("pitcl.srg")).unwrap(), bad, "the grid is left as it is");
}

#[test]
fn the_viewport_reads_the_stack_in_place_and_sees_a_changed_file() {
    let t = TempDir::new("stack");
    write_pit(&t.0);
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    suggest(&mut s, &t.0, &csv);
    build(&mut s, &csv).unwrap();
    let m = model(&s);
    let grids = read_stack_grids(&m).unwrap();
    assert_eq!((grids.roofs.len(), grids.floors.len()), (5, 5));
    assert_eq!((grids.roofs[2].z[0], grids.floors[2].z[0]), (100.0, 96.0), "cu, top first");
    assert!(grids.changed.is_empty());

    // Remodelled after the build: the model is out of date, and says which file.
    std::fs::write(t.0.join("pitcl.sfg"), flat(89.5)).unwrap();
    assert_eq!(read_stack_grids(&m).unwrap().changed, ["pitcl.sfg"]);
    std::fs::write(t.0.join("pitcl.sfg"), flat(90.0)).unwrap();

    // The nodes the viewport marks: cl's roof raised into cu on the west five columns.
    let parents: Vec<Option<usize>> = m.horizons.iter().map(|h| h.parent.as_ref().map(|p| m.horizons.iter().position(|x| &x.code == p).unwrap())).collect();
    let bad = vulcan_grid(COLS, |x, _| Some(if x < 45.0 { 97.5 } else { 94.0 }));
    std::fs::write(t.0.join("pitcl.srg"), &bad).unwrap();
    let grids = read_stack_grids(&m).unwrap();
    let stack: Vec<StackHorizon<'_>> = m
        .horizons
        .iter()
        .enumerate()
        .map(|(i, h)| StackHorizon { code: &h.code, parent: parents[i], working: h.working, roof: &grids.roofs[i], floor: &grids.floors[i] })
        .collect();
    let flags = stack_issue_nodes(&stack, m.tolerance).unwrap();
    assert_eq!(flags[3].iter().filter(|&&f| f).count(), 5 * ROWS, "cl's crossing with cu");
    assert!(flags.iter().enumerate().all(|(h, f)| h == 3 || f.iter().all(|&x| !x)));
}

#[test]
fn a_no_seam_rl_takes_the_false_coal_out_of_the_model() {
    let t = TempDir::new("no-seam");
    // Two seams, 3 m and 4 m, in the east of the pit. West of x = 100 m both roofs sit at the mark,
    // RL 160, over floors that carry on as real elevations.
    let roof = |z: f32| vulcan_grid(COLS, move |x, _| Some(if x < 100.0 { 160.0 } else { z }));
    let files: [(&str, Vec<u8>); 4] = [("pitu.srg", roof(120.0)), ("pitu.sfg", flat(117.0)), ("pitl.srg", roof(100.0)), ("pitl.sfg", flat(96.0))];
    for (name, bytes) in &files {
        std::fs::write(t.0.join(name), bytes).unwrap();
    }
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    let record = suggest(&mut s, &t.0, &csv);
    assert!(record.messages.iter().any(|m| m.starts_with("every roof tops out at RL 160, flat at 48 to 48 % of its nodes")), "{:?}", record.messages);
    assert_eq!(read_seam_definition(&csv).unwrap().no_seam, Some(160.0));

    let built = build(&mut s, &csv).unwrap();
    let m = model(&s);
    assert_eq!(m.no_seam, Some(160.0));
    assert!(m.is_usable(), "{:?}", m.issues);
    // 11 columns of 11 rows hold coal; the other 10 columns of 11 rows are no seam.
    let line = "u: working; coal at 121 of 231 nodes, up to 3.00 m thick (mean 3.00 m); 110 nodes at RL 160 read as no seam";
    assert!(built.messages.iter().any(|l| l == line), "{:?}", built.messages);
    assert_eq!(m.z_range, Some([96.0, 120.0]), "the mark is not part of the working section");

    // The viewport reads the same thing, and the file is left as it was.
    let grids = read_stack_grids(&m).unwrap();
    assert!(grids.roofs[0].z[0].is_nan() && grids.floors[0].z[0].is_nan(), "west: no seam");
    assert_eq!((grids.roofs[0].z[20], grids.floors[0].z[20]), (120.0, 117.0), "east: the grids' own values");
    assert_eq!(std::fs::read(t.0.join("pitu.srg")).unwrap(), roof(120.0));

    // Delete the line and the mark is read as coal, 43 m of it, crossing the seam above.
    let text = std::fs::read_to_string(&csv).unwrap();
    let kept: Vec<&str> = text.lines().filter(|l| !l.starts_with("no_seam")).collect();
    std::fs::write(&csv, kept.join("
")).unwrap();
    let mut s = Session::with_builtins();
    let built = build(&mut s, &csv).unwrap();
    assert!(built.messages.iter().any(|l| l.starts_with("u: working; coal at 231 of 231 nodes, up to 43.00 m thick")), "{:?}", built.messages);
    assert!(!model(&s).is_usable(), "{:?}", model(&s).issues);
}

#[test]
fn a_missing_density_grid_is_a_warning() {
    let t = TempDir::new("density");
    write_pit(&t.0);
    std::fs::remove_file(t.0.join("pitl.rdg")).unwrap();
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    suggest(&mut s, &t.0, &csv);
    let record = build(&mut s, &csv).unwrap();
    let m = model(&s);
    assert_eq!(m.issues.iter().map(|i| (i.kind, i.horizon.as_str(), i.blocking)).collect::<Vec<_>>(), [(IssueKind::NoDensity, "l", false)]);
    assert!(m.is_usable());
    assert!(record.messages.contains(&"warning: l has no density grid; tonnes will need one".to_string()));
}

#[test]
fn grids_that_cannot_be_used_are_all_listed_and_nothing_is_made() {
    let t = TempDir::new("problems");
    write_pit(&t.0);
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    suggest(&mut s, &t.0, &csv);
    std::fs::remove_file(t.0.join("pitn.sfg")).unwrap();
    std::fs::write(t.0.join("pitcu.rag"), vulcan_grid(COLS + 1, |_, _| Some(12.5))).unwrap();
    let error = build(&mut s, &csv).unwrap_err().to_string();
    assert!(error.contains("2 grid(s) cannot be used"), "{error}");
    assert!(error.contains("horizon 'n' floor: pitn.sfg"), "{error}");
    assert!(error.contains("horizon 'cu' ra: pitcu.rag is on a 22 x 11 lattice"), "{error}");
    assert!(s.project().objects().next().is_none());
}

#[test]
fn an_edited_definition_is_what_gets_built() {
    // The planner takes c as one working unit instead of its plies.
    let t = TempDir::new("edited");
    write_pit(&t.0);
    let csv = t.0.join("stack.csv");
    std::fs::write(
        &csv,
        "folder,.\nhorizon,parent,working,roof,floor,rd\n\
         N,,yes,pitn.srg,pitn.sfg,pitn.rdg\n\
         C,,yes,pitc.srg,pitc.sfg,\n\
         CU,C,no,pitcu.srg,pitcu.sfg,pitcu.rdg\n\
         CL,C,no,pitcl.srg,pitcl.sfg,pitcl.rdg\n",
    )
    .unwrap();
    let mut s = Session::with_builtins();
    build(&mut s, &csv).unwrap();
    let m = model(&s);
    assert_eq!(m.working_section().map(|h| h.code.as_str()).collect::<Vec<_>>(), ["N", "C"]);
    assert_eq!(m.issues.iter().map(|i| (i.kind, i.horizon.as_str())).collect::<Vec<_>>(), [(IssueKind::NoDensity, "C")]);
    assert_eq!(m.folder, t.0.join(".").to_string_lossy());
}

#[test]
fn a_waste_horizon_keeps_its_material_and_wants_no_density() {
    let t = TempDir::new("waste");
    write_pit(&t.0);
    let csv = t.0.join("stack.csv");
    std::fs::write(&csv, "folder,.
horizon,parent,material,working,roof,floor
N,,Waste,yes,pitn.srg,pitn.sfg
C,,coal,yes,pitc.srg,pitc.sfg
").unwrap();
    let mut s = Session::with_builtins();
    build(&mut s, &csv).unwrap();
    let m = model(&s);
    assert_eq!(m.horizons.iter().map(|h| h.material.as_str()).collect::<Vec<_>>(), ["Waste", "coal"], "as typed");
    assert_eq!(m.issues.iter().map(|i| (i.kind, i.horizon.as_str())).collect::<Vec<_>>(), [(IssueKind::NoDensity, "C")], "the coal wants a density, the waste doesn't");
}

/// Suggests a definition for a real folder, builds the model from it and prints both run logs with
/// timings. Asserts only that both runs succeed: what the stack holds is the data's business.
#[test]
#[ignore]
fn a_real_folder_suggests_and_builds() {
    let (Ok(dir), Ok(prefix)) = (std::env::var("ZD_SEAM_GRIDS"), std::env::var("ZD_SEAM_PREFIX")) else {
        panic!("ZD_SEAM_GRIDS and ZD_SEAM_PREFIX are needed: this test reads real grids");
    };
    let t = TempDir::new("golden");
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    let suggested = s.run("seam.suggest_definition", json!({ "dir": dir, "prefix": prefix, "path": csv.to_string_lossy() })).unwrap();
    println!("suggest: {:.0} ms", suggested.duration_ms);
    suggested.messages.iter().for_each(|m| println!("  {m}"));
    let built = build(&mut s, &csv).unwrap();
    println!("build: {:.0} ms", built.duration_ms);
    built.messages.iter().for_each(|m| println!("  {m}"));

    // What the viewport does to show a horizon: read every roof and floor, mark the issue nodes.
    let m = model(&s);
    let start = std::time::Instant::now();
    let grids = read_stack_grids(&m).unwrap();
    let read_ms = start.elapsed().as_secs_f64() * 1e3;
    let index = |p: &str| m.horizons.iter().position(|h| h.code == p);
    let stack: Vec<StackHorizon<'_>> = m
        .horizons
        .iter()
        .enumerate()
        .map(|(i, h)| StackHorizon { code: &h.code, parent: h.parent.as_deref().and_then(index), working: h.working, roof: &grids.roofs[i], floor: &grids.floors[i] })
        .collect();
    let flags = stack_issue_nodes(&stack, m.tolerance).unwrap();
    println!(
        "viewport: {} roofs and floors read in {read_ms:.0} ms, issue nodes marked in {:.0} ms ({} marked, {} files changed)",
        2 * grids.roofs.len(),
        start.elapsed().as_secs_f64() * 1e3 - read_ms,
        flags.iter().flatten().filter(|&&f| f).count(),
        grids.changed.len()
    );
}

/// A project and its grids side by side, as a site keeps them: `<root>/site/pit/pit.zdp` and `<root>/site/geology/`.
fn site_with_a_model(root: &Path) -> (PathBuf, PathBuf) {
    let (pit, geology) = (root.join("site").join("pit"), root.join("site").join("geology"));
    std::fs::create_dir_all(&pit).unwrap();
    std::fs::create_dir_all(&geology).unwrap();
    write_pit(&geology);
    let csv = geology.join("stack.csv");
    let mut s = Session::with_builtins();
    suggest(&mut s, &geology, &csv);
    build(&mut s, &csv).unwrap();
    let file = pit.join("pit.zdp");
    s.save(&file).unwrap();
    (file, geology)
}

fn same(a: &str, b: &Path) -> bool {
    zd_core::same_path(Path::new(a), b)
}

/// Stage 4 of decision 0058: a project moved with its geology finds the grids where they were relative to it, and
/// relinks them in a logged run that undoes.
#[test]
fn a_project_moved_with_its_geology_finds_it_beside_it() {
    let t = TempDir::new("moved");
    let (_, geology) = site_with_a_model(&t.0);
    let was = model_in(&t.0.join("site").join("pit").join("pit.zdp"));
    assert!(same(&was.folder, &geology), "{}", was.folder);

    // Copied to another machine: the old place no longer exists.
    std::fs::rename(t.0.join("site"), t.0.join("moved")).unwrap();
    let file = t.0.join("moved").join("pit").join("pit.zdp");
    let mut s = Session::open(&file).unwrap();
    let new = t.0.join("moved").join("geology");
    assert_eq!(s.open_notes().len(), 1, "{:?}", s.open_notes());
    assert!(s.open_notes()[0].contains("found beside the project") && s.open_notes()[0].contains("relinked"), "{:?}", s.open_notes());
    let m = model(&s);
    assert!(same(&m.folder, &new), "{} is not {}", m.folder, new.display());
    assert_eq!(read_stack_grids(&m).unwrap().roofs.len(), 5, "the grids read from their new place");
    let links = s.links();
    assert!(links.len() == 1 && links[0].check.is_whole(), "{links:?}");
    assert_eq!(links[0].check.folders[0].files, 15, "every grid of the pit");
    match s.log().last() {
        Some(zd_commands::LogEntry::Run(r)) => assert_eq!((r.command.as_str(), r.outputs.len()), ("seam.relink", 1)),
        other => panic!("the relink is in the log: {other:?}"),
    }

    // Saved where it is now, it opens with nothing to do; undone, it reads from the old place again.
    s.save(&file).unwrap();
    s.undo().unwrap();
    assert!(same(&model(&s).folder, &geology));
    drop(s);
    let s = Session::open(&file).unwrap();
    assert!(s.open_notes().is_empty(), "{:?}", s.open_notes());
    assert!(same(&model(&s).folder, &new));
}

/// Moved without its geology: nothing is found either way, and the project says so rather than failing to open.
#[test]
fn a_project_moved_alone_lists_what_it_cant_find() {
    let t = TempDir::new("alone");
    let (file, geology) = site_with_a_model(&t.0);
    let away = t.0.join("away");
    std::fs::create_dir_all(&away).unwrap();
    std::fs::rename(&file, away.join("pit.zdp")).unwrap();
    std::fs::rename(&geology, t.0.join("archive")).unwrap();
    let s = Session::open(away.join("pit.zdp")).unwrap();
    assert_eq!(s.open_notes().len(), 1);
    assert!(s.open_notes()[0].contains("aren't in") && s.open_notes()[0].contains("nor where they were"), "{:?}", s.open_notes());
    let links = s.links();
    assert_eq!((links[0].check.folders[0].files, links[0].check.folders[0].missing), (15, 15));
    assert!(!links[0].check.is_whole());
    assert!(same(&model(&s).folder, &geology), "the model is left as it was");
}

/// Relink points a whole folder at its new place in one step, and checks every file there first.
#[test]
fn relink_by_folder_checks_every_file() {
    let t = TempDir::new("relink");
    let (file, geology) = site_with_a_model(&t.0);
    let mut s = Session::open(&file).unwrap();
    let copy = t.0.join("server").join("geology");
    std::fs::create_dir_all(&copy).unwrap();
    for entry in std::fs::read_dir(&geology).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
    }
    let relink = |s: &mut Session| s.run("seam.relink", json!({ "from": geology.to_string_lossy(), "to": copy.to_string_lossy() }));

    // One file missing: refused, naming it, and nothing changes.
    std::fs::remove_file(copy.join("pitcl.sfg")).unwrap();
    let refused = relink(&mut s).unwrap_err().to_string();
    assert!(refused.contains("1 of 15 grid files aren't in") && refused.contains("pitcl.sfg"), "{refused}");
    assert!(same(&model(&s).folder, &geology));

    // Remodelled since the build: relinked, and said.
    std::fs::write(copy.join("pitcl.sfg"), flat(89.5)).unwrap();
    let record = relink(&mut s).unwrap();
    assert!(record.messages[0].ends_with(&format!("15 grid files now read from {}", copy.display())), "{:?}", record.messages);
    assert!(record.messages[1].starts_with("WARNING: ") && record.messages[1].contains("1 files differ") && record.messages[1].contains("pitcl.sfg"), "{:?}", record.messages);
    assert_eq!((record.notes[1].severity, record.notes[1].code), (Severity::Warning, Some(Code::LinkChanged)));
    let m = model(&s);
    assert!(same(&m.folder, &copy));
    assert_eq!(s.links()[0].check.changed.len(), 1);
    assert_eq!(read_stack_grids(&m).unwrap().changed, ["pitcl.sfg"]);

    // The same bytes written again (a copy with a new time) is not a change.
    s.undo().unwrap();
    std::fs::write(copy.join("pitcl.sfg"), flat(90.0)).unwrap();
    std::fs::write(copy.join("pitcu.srg"), std::fs::read(geology.join("pitcu.srg")).unwrap()).unwrap();
    let record = relink(&mut s).unwrap();
    assert_eq!(record.messages.len(), 1, "{:?}", record.messages);
    assert!(s.links()[0].check.is_whole());

    // Nothing reads from a folder that isn't one of the model's.
    let none = s.run("seam.relink", json!({ "from": t.0.join("elsewhere").to_string_lossy(), "to": copy.to_string_lossy() })).unwrap_err().to_string();
    assert!(none.contains("no seam model reads its grids from"), "{none}");
}

/// The model in a saved project, read straight from the file.
fn model_in(file: &Path) -> std::sync::Arc<SeamModel> {
    model(&Session::open(file).unwrap())
}

/// A second table's starter (Tim, 1 December: "a parameter table named Reserves assumptions is there already" making a
/// new table): where `Reserves` or `Reserves assumptions` is taken, the starter's dataflow and settings both take the
/// first number free, and the first starter is left as it was.
#[test]
fn a_second_starter_takes_names_free_for_its_dataflow_and_settings() {
    let t = TempDir::new("starter");
    write_pit(&t.0);
    let csv = t.0.join("stack.csv");
    let mut s = Session::with_builtins();
    suggest(&mut s, &t.0, &csv);
    build(&mut s, &csv).unwrap();
    let id = s.project().objects().find(|o| matches!(o.body, Body::SeamModel(_))).unwrap().id;
    let name = |s: &Session, id| s.project().object(id).unwrap().name.clone();
    let (table, flow) = s.dataflow_starter(id, "Reserves").unwrap();
    assert_eq!((name(&s, flow), name(&s, table)), ("Reserves".to_string(), "Reserves assumptions".to_string()));
    let (table2, flow2) = s.dataflow_starter(id, "Reserves").unwrap();
    assert_eq!((name(&s, flow2), name(&s, table2)), ("Reserves 2".to_string(), "Reserves 2 assumptions".to_string()));
    // Only the settings name taken (the dataflow renamed since): both still move on together.
    let dataflow = s.project().object(flow).unwrap().clone();
    let Body::Dataflow(d) = &dataflow.body else { panic!("a dataflow") };
    s.run("dataflow.save", json!({ "dataflow": flow, "name": "Import to ROM", "content": **d })).unwrap();
    let (table3, flow3) = s.dataflow_starter(id, "Reserves").unwrap();
    assert_eq!((name(&s, flow3), name(&s, table3)), ("Reserves 3".to_string(), "Reserves 3 assumptions".to_string()));
    assert_eq!(name(&s, table), "Reserves assumptions", "the first left as it was");
}
