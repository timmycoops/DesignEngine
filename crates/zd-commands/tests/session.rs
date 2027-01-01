//! The command layer end to end, through the registry with JSON parameters, as the app bridge
//! and Python will call it.

use std::sync::Arc;

use serde_json::{Value, json};
use zd_commands::{CommandError, LogEntry, RunRecord, RunStatus, Session};
use zd_core::{Body, ChangeKind, Grid, ObjectId};

const E: f64 = 650_000.0;
const N: f64 = 7_450_000.0;

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn vertices(session: &Session, id: ObjectId) -> Vec<[f64; 3]> {
    match &session.project().object(id).expect("live object").body {
        Body::String(line) => line.vertices.clone(),
        other => panic!("expected a string, found {:?}", other.kind()),
    }
}

/// Axis-aligned box with outward winding, as inline mesh parameters.
fn box_mesh(name: &str, min: [f64; 3], max: [f64; 3]) -> Value {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    json!({
        "name": name,
        "layer": "seams",
        "vertices": [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        "triangles": [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]],
    })
}

/// A flat design surface at elevation `z`, overhanging the box by 5 m on every side.
fn plane(z: f64) -> Value {
    json!({
        "name": "pit floor",
        "layer": "design",
        "vertices": [[E - 5.0, N - 5.0, z], [E + 15.0, N - 5.0, z], [E + 15.0, N + 15.0, z], [E - 5.0, N + 15.0, z]],
        "triangles": [[0, 1, 2], [0, 2, 3]],
    })
}

#[test]
fn registry_lists_every_builtin_with_a_spec() {
    let session = Session::with_builtins();
    let names: Vec<&str> = session.registry().specs().iter().map(|s| s.name).collect();
    assert_eq!(
        names,
        [
            "dataflow.save",
            "deswik.import",
            "export.csv",
            "export.dxf",
            "face.build_step",
            "face.join",
            "face.project",
            "face.project_step",
            "face.rebuild",
            "face.save_design",
            "face.step",
            "grid.import_vulcan_seam",
            "layer.create",
            "layer.delete",
            "layer.recolour",
            "layer.rename",
            "library.add",
            "library.update",
            "object.copy",
            "object.delete",
            "object.delete_many",
            "object.move",
            "object.rename", "object.script", "object.set_attributes",
            "object.transform",
            "object.trim",
            "parameters.export_csv",
            "parameters.save",
            "parameters.split",
            "range.delete",
            "range.rename",
            "range.save",
            "reserves.run",
            "schedule.add_to_path",
            "schedule.blend",
            "schedule.bring_up_results",
            "schedule.copy",
            "schedule.copy_path",
            "schedule.delete_grouping",
            "schedule.delete_name",
            "schedule.delete_set",
            "schedule.delete_sort",
            "schedule.make_case_scenario",
            "schedule.make_part",
            "schedule.new",
            "schedule.own_parts",
            "schedule.path_line_blocks",
            "schedule.paths_from_rates",
            "schedule.period_polygons",
            "schedule.put_in_group",
            "schedule.run",
            "schedule.run_cases",
            "schedule.save_grouping",
            "schedule.save_name",
            "schedule.save_path_range",
            "schedule.save_set",
            "schedule.save_sort",
            "schedule.set",
            "schedule.set_dependencies",
            "schedule.set_names",
            "schedule.set_path",
            "schedule.split_path_line",
            "schedule.surface_at",
            "script.save",
            "seam.build_model",
            "seam.relink",
            "seam.suggest_definition",
            "solid.between_surfaces",
            "solid.compare",
            "solid.cut_by_benches",
            "solid.cut_by_polygons",
            "solid.cut_by_seams",
            "solid.cut_by_surface",
            "solid.export_many",
            "solid.from_mesh",
            "solid.import",
            "solid.import_many",
            "solid.interrogate",
            "solid.measure",
            "solid.repair",
            "solid.slice_by_faces",
            "spry.import",
            "string.clip",
            "string.contours",
            "string.create",
            "string.delete_vertex",
            "string.delete_vertices",
            "string.densify",
            "string.drape",
            "string.extend",
            "string.fillet",
            "string.filter",
            "string.from_section",
            "string.import",
            "string.insert_vertex",
            "string.join",
            "string.move_vertex",
            "string.move_vertices",
            "string.number_across",
            "string.offset",
            "string.outline",
            "string.polygon_boolean",
            "string.polygons_from_lines",
            "string.project",
            "string.ramp_polygon",
            "string.redraw_stretch",
            "string.reverse",
            "string.set_closed",
            "string.set_elevation",
            "string.set_grade",
            "string.smooth",
            "string.split",
            "string.trim",
            "string.vertices_at_crossings",
            "string.where_surfaces_meet",
            "surface.between_strings",
            "surface.compare",
            "surface.from_mesh",
            "surface.import",
            "surface.merge",
            "surface.triangulate", "table.add_field", "table.add_input", "table.add_rows", "table.add_step", "table.calculate", "table.copy", "table.csv_mapping", "table.enter", "table.fields", "table.fraction_set", "table.import", "table.input_levels", "table.levels", "table.make_ranges", "table.move_step", "table.new", "table.own_recipe", "table.plant_densities", "table.read_solids", "table.refresh_input", "table.remove_chart", "table.remove_check", "table.remove_column", "table.remove_input", "table.remove_step", "table.remove_view", "table.save_chart", "table.save_check", "table.save_view", "table.schema", "table.script", "table.set_rows",
        "table.set_step", "table.setup", "table.take_blocks_in", "table.take_in", "table.take_in_again", "table.update_records",
            "workflow.save",
        ]
    );
    let specs = serde_json::to_value(session.registry().specs()).unwrap();
    let named = |name: &str| specs.as_array().unwrap().iter().find(|s| s["name"] == name).unwrap().clone();
    assert_eq!(named("solid.cut_by_surface")["inputs"][0]["type"], json!({ "kind": "object", "object_kind": "solid" }));
    assert_eq!(named("export.dxf")["inputs"][0]["type"], json!({ "kind": "objects" }));
    assert_eq!(named("deswik.import")["params"][1]["type"], json!({ "kind": "texts" }));
}

#[test]
fn string_edits_are_exact_and_keep_every_revision() {
    let mut s = Session::with_builtins();
    let toe = [[E, N, 120.25], [E + 50.0, N, 121.5], [E + 100.0, N + 10.0, 122.75]];
    let record = s.run("string.create", json!({ "name": "toe", "layer": "design", "points": toe })).unwrap();
    let id = created(&record)[0];
    assert_eq!(record.layers_created, ["design"]);

    s.run("string.insert_vertex", json!({ "string": id, "index": 1, "point": [E + 25.0, N - 2.0, 121.0] })).unwrap();
    s.run("string.move_vertex", json!({ "string": id, "index": 3, "to": [E + 100.5, N + 10.5, 123.0] })).unwrap();
    s.run("string.delete_vertex", json!({ "string": id, "index": 2 })).unwrap();
    assert_eq!(vertices(&s, id), [[E, N, 120.25], [E + 25.0, N - 2.0, 121.0], [E + 100.5, N + 10.5, 123.0]]);

    // A stretch redrawn by hand, one revision: from where it leaves the line at the first vertex to where it comes back
    // at the last, so every vertex between gives way.
    s.run("string.redraw_stretch", json!({ "string": id, "through": [[E, N, 0.0], [E + 50.0, N + 20.0, 125.0], [E + 100.5, N + 10.5, 0.0]] })).unwrap();
    assert_eq!(vertices(&s, id), [[E, N, 120.25], [E + 50.0, N + 20.0, 125.0], [E + 100.5, N + 10.5, 123.0]]);
    s.undo().unwrap();

    // Commands never modify inputs: revision 1 still holds the string as created.
    let first = s.project().revision(id, 1).unwrap();
    match &first.body {
        Body::String(line) => assert_eq!(line.vertices, toe),
        _ => unreachable!(),
    }
    assert_eq!(s.project().object(id).unwrap().revision, 4);
}

#[test]
fn failed_runs_change_nothing_and_are_logged() {
    let mut s = Session::with_builtins();
    let id = created(&s.run("string.create", json!({ "name": "a", "layer": "L", "points": [[0, 0, 0], [1, 0, 0]] })).unwrap())[0];

    assert!(matches!(s.run("string.explode", json!({})), Err(CommandError::UnknownCommand(_))));
    assert!(matches!(
        s.run("string.move_vertex", json!({ "string": id, "index": 0, "too": [1, 1, 1] })),
        Err(CommandError::BadParams(_))
    ));
    assert!(matches!(s.run("string.move_vertex", json!({ "string": id, "index": 9, "to": [1, 1, 1] })), Err(CommandError::Invalid(_))));
    assert!(matches!(s.run("string.delete_vertex", json!({ "string": id, "index": 0 })), Err(CommandError::Invalid(_))));
    assert!(matches!(s.run("solid.cut_by_surface", json!({ "solid": id, "surface": id, "layer": "x" })), Err(CommandError::WrongKind { .. })));

    assert_eq!(s.project().object(id).unwrap().revision, 1, "nothing changed");
    let failed = s
        .log()
        .iter()
        .filter(|e| matches!(e, LogEntry::Run(r) if matches!(r.status, RunStatus::Failed(_))))
        .count();
    assert_eq!(failed, 5);
    assert_eq!(s.log().len(), 6);
}

#[test]
fn cutting_a_box_by_a_plane_through_the_registry() {
    let mut s = Session::with_builtins();
    // 10 m cube at mine-grid coordinates, floor 100 m, roof 110 m: 1000 m3.
    let solid = created(&s.run("solid.from_mesh", box_mesh("seam A", [E, N, 100.0], [E + 10.0, N + 10.0, 110.0])).unwrap())[0];
    let surface = created(&s.run("surface.from_mesh", plane(104.0)).unwrap())[0];
    let before = s.project().object(solid).unwrap().clone();

    let record = s.run("solid.cut_by_surface", json!({ "solid": solid, "surface": surface, "layer": "cuts" })).unwrap();
    let parts = created(&record);
    assert_eq!(parts.len(), 2);
    assert_eq!(record.layers_created, ["cuts"]);
    assert_eq!(record.inputs.len(), 2, "run record names the solid and surface revisions it read");

    let volume = |id: ObjectId| match &s.project().object(id).unwrap().body {
        Body::Solid(solid) => solid.volume(),
        _ => unreachable!(),
    };
    // Tolerance: 1e-6 m3 on a 1000 m3 solid.
    assert!((volume(parts[0]) - 400.0).abs() < 1e-6, "below: {}", volume(parts[0]));
    assert!((volume(parts[1]) - 600.0).abs() < 1e-6, "above: {}", volume(parts[1]));
    assert_eq!(s.project().object(parts[0]).unwrap().name, "seam A below pit floor");

    // The input solid is untouched: same revision, same shared mesh.
    let after = s.project().object(solid).unwrap();
    assert!(Arc::ptr_eq(&before, after));
    assert!(record.messages.iter().any(|m| m.contains("triangles in")), "{:?}", record.messages);
}

#[test]
fn undo_and_redo_step_whole_runs_and_are_logged() {
    let mut s = Session::with_builtins();
    let solid = created(&s.run("solid.from_mesh", box_mesh("seam A", [E, N, 100.0], [E + 10.0, N + 10.0, 110.0])).unwrap())[0];
    let surface = created(&s.run("surface.from_mesh", plane(104.0)).unwrap())[0];
    let cut = s.run("solid.cut_by_surface", json!({ "solid": solid, "surface": surface, "layer": "cuts" })).unwrap();
    let parts = created(&cut);

    assert_eq!(s.undo(), Some(cut.run));
    assert!(parts.iter().all(|&p| s.project().object(p).is_none()));
    assert!(s.project().layer_named("cuts").is_none());
    assert_eq!(s.redo(), Some(cut.run));
    assert!(parts.iter().all(|&p| s.project().object(p).is_some()), "redo brings back the same objects");
    assert!(matches!(s.log().last(), Some(LogEntry::Redo { run, .. }) if *run == cut.run));
}

#[test]
fn the_run_log_round_trips_through_json() {
    let mut s = Session::with_builtins();
    let id = created(&s.run("string.create", json!({ "name": "crest", "layer": "design", "points": [[E, N, 1.5], [E + 1.0, N, 2.5]] })).unwrap())[0];
    s.run("object.rename", json!({ "object": id, "name": "crest 1" })).unwrap();
    let _ = s.run("string.move_vertex", json!({ "string": id, "index": 5, "to": [0, 0, 0] }));
    s.undo();
    s.redo();
    s.run("object.delete", json!({ "object": id })).unwrap();

    let text = serde_json::to_string_pretty(s.log()).unwrap();
    let back: Vec<LogEntry> = serde_json::from_str(&text).unwrap();
    assert_eq!(back, s.log());
    assert!(text.contains("\"event\": \"undo\""));
}

#[test]
fn json_gives_back_every_f64_bit_for_bit() {
    // Run logs replay coordinates, so JSON must not round them (serde_json's float_roundtrip).
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let values: Vec<f64> = (0..100_000)
        .map(|i| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let unit = (seed >> 11) as f64 / (1u64 << 53) as f64;
            match i % 3 {
                0 => E + unit * 10_000.0,
                1 => N + unit * 10_000.0,
                _ => (unit - 0.5) * 1_000.0,
            }
        })
        .collect();
    let back: Vec<f64> = serde_json::from_str(&serde_json::to_string(&values).unwrap()).unwrap();
    assert!(values.iter().zip(&back).all(|(a, b)| a.to_bits() == b.to_bits()));
}

#[test]
fn surface_import_triangulates_a_grid_and_logs_the_read() {
    let dir = std::env::temp_dir().join(format!("zd-commands-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("topo.xyz");
    let grid = Grid::from_fn([E, N], [5.0, 5.0], 21, 11, |x, y| 200.0 + 0.01 * (x - E) - 0.02 * (y - N));
    zd_io::write_xyz_grid(&path, &grid).unwrap();

    let mut s = Session::with_builtins();
    let record = s.run("surface.import", json!({ "path": path.to_string_lossy(), "layer": "topography" })).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let object = s.project().object(created(&record)[0]).unwrap();
    assert_eq!(object.name, "topo");
    match &object.body {
        Body::Surface(surface) => assert_eq!(surface.mesh().triangle_count(), 2 * 20 * 10),
        _ => unreachable!(),
    }
    assert!(record.messages[0].starts_with("XYZ grid 21 x 11 nodes"), "{:?}", record.messages);
}

#[test]
fn save_and_open_carry_the_project_and_its_run_log() {
    let dir = std::env::temp_dir().join(format!("zd-commands-save-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("pit.zdp");
    let mut s = Session::with_builtins();
    let toe = created(&s.run("string.create", json!({ "name": "toe", "layer": "design", "points": [[E, N, 1.25], [E + 9.5, N, 2.5]] })).unwrap())[0];
    let solid = created(&s.run("solid.from_mesh", box_mesh("seam A", [E, N, 100.0], [E + 10.0, N + 10.0, 110.0])).unwrap())[0];
    let surface = created(&s.run("surface.from_mesh", plane(104.0)).unwrap())[0];
    s.run("solid.cut_by_surface", json!({ "solid": solid, "surface": surface, "layer": "cuts" })).unwrap();
    let first = s.save(&path).unwrap();
    assert!(!first.unchanged && path.is_file(), "one file");
    assert!(s.save(&path).unwrap().unchanged, "nothing changed since, so nothing written");

    let mut t = Session::open(&path).unwrap();
    let ids = |s: &Session| s.project().objects().map(|o| (o.id, o.revision, o.name.clone())).collect::<Vec<_>>();
    assert_eq!(ids(&t), ids(&s));
    assert_eq!(&t.log()[..s.log().len()], s.log(), "run log carries on, including the save");
    assert!(matches!(t.log().last(), Some(LogEntry::Opened { .. })));
    assert!(!t.project().can_undo());

    t.run("string.move_vertex", json!({ "string": toe, "index": 1, "to": [E + 10.0, N + 1.0, 2.75] })).unwrap();
    let second = t.save(&path).unwrap();
    assert!(!second.unchanged);
    assert_eq!(second.encoded, 3, "the objects and strings tables and the string's attribute group: every mesh group kept from the open");
    assert_eq!(vertices(&Session::open(&path).unwrap(), toe)[1], [E + 10.0, N + 1.0, 2.75]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What closing the app asks about (app review brief, 17 Nov, item 1): work since the last save or open, and the lock
/// note let go of when the app lets go of the file.
#[test]
fn unsaved_work_is_known_and_the_lock_goes_when_the_file_is_let_go() {
    let dir = std::env::temp_dir().join(format!("zd-commands-unsaved-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("pit.zdp");
    let lock = dir.join("pit.zdp.lock");
    let mut s = Session::with_builtins();
    assert!(!s.has_unsaved_work(), "a new project with nothing run has nothing to lose");
    let toe = created(&s.run("string.create", json!({ "name": "toe", "layer": "design", "points": [[E, N, 1.0], [E + 10.0, N, 1.0]] })).unwrap())[0];
    assert!(s.has_unsaved_work(), "a run since the start");
    s.save(&path).unwrap();
    assert!(!s.has_unsaved_work(), "saved");
    assert!(lock.is_file(), "the first save takes the lock");
    s.set_objects_visible(&[toe], false);
    assert!(!s.has_unsaved_work(), "hiding is display state, not work");
    s.undo();
    assert!(s.has_unsaved_work(), "an undo is a change");
    s.save(&path).unwrap();
    drop(s);
    assert!(!lock.exists(), "a session dropped lets go of its file");

    let mut t = Session::open(&path).unwrap();
    assert!(!t.has_unsaved_work(), "a file just opened");
    assert!(lock.is_file(), "opening takes the lock");
    assert_eq!(t.redo(), None, "nothing to put back after an open");
    assert!(!t.has_unsaved_work(), "nothing done is nothing to lose");
    t.run("string.create", json!({ "name": "crest", "layer": "design", "points": [[E, N + 5.0, 9.0], [E + 10.0, N + 5.0, 9.0]] })).unwrap();
    assert!(t.has_unsaved_work(), "a run since the open");
    t.release_file();
    assert!(!lock.exists(), "let go of: the lock note is removed");
    assert_eq!(t.file(), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A small grid in Vulcan's plain layout (big-endian; nodes from the south-west, x fastest).
fn vulcan_grid(values: &[Option<f32>], cols: usize, rows: usize) -> Vec<u8> {
    let nodes: Vec<(f32, i32)> = values.iter().map(|v| (v.unwrap_or(0.0), i32::from(v.is_some()))).collect();
    flagged_grid(&nodes, cols, rows)
}

/// The same with every node's value and flag given.
fn flagged_grid(nodes: &[(f32, i32)], cols: usize, rows: usize) -> Vec<u8> {
    let mut out = b"SYNTHETIC TEST GRID             ".to_vec();
    let x1 = 500_025.0 + (cols - 1) as f64 * 25.0;
    let y1 = 7_000_625.0 + (rows - 1) as f64 * 25.0;
    for v in [500_025.0f64, x1, 7_000_625.0, y1] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [(cols * rows) as i32, 0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    out.extend_from_slice(&25.0f32.to_be_bytes());
    out.extend_from_slice(&25.0f32.to_be_bytes());
    out.extend_from_slice(&(cols as i32).to_be_bytes());
    out.extend_from_slice(&(rows as i32).to_be_bytes());
    for (value, flag) in nodes {
        out.extend_from_slice(&value.to_be_bytes());
        out.extend_from_slice(&flag.to_be_bytes());
    }
    out
}

/// Roof and floor flagged off and equal east of the middle, where a seam has no thickness: both are there
/// as surfaces, and the quality isn't filled in.
#[test]
fn a_seam_with_no_thickness_still_imports_as_surfaces_and_its_qualities_stay_as_they_are() {
    let dir = std::env::temp_dir().join(format!("zd-commands-held-{}-{}", std::process::id(), zd_core::RunId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let surface = |offset: f32| -> Vec<(f32, i32)> { (0..12).map(|i| if i % 4 < 2 { (100.0 + offset + (i % 4) as f32, 1) } else { (100.0 + (i % 4) as f32, 0) }).collect() };
    let ash: Vec<(f32, i32)> = (0..12).map(|i| if i % 4 < 2 { (30.5, 1) } else { (12.0, 0) }).collect();
    std::fs::write(dir.join("pitupper.srg"), flagged_grid(&surface(1.5), 4, 3)).unwrap();
    std::fs::write(dir.join("pitupper.sfg"), flagged_grid(&surface(0.0), 4, 3)).unwrap();
    std::fs::write(dir.join("pitupper.rag"), flagged_grid(&ash, 4, 3)).unwrap();

    let mut s = Session::with_builtins();
    let record = s.run("grid.import_vulcan_seam", json!({ "dir": dir.to_string_lossy(), "prefix": "pit", "seam": "upper", "layer": "geology" })).unwrap();
    assert!(record.messages.iter().any(|m| m == "sr: 6 of 12 nodes live; 6 nodes flagged off keep the heights they hold"), "{:?}", record.messages);
    assert!(record.messages.iter().any(|m| m == "ra: 6 of 12 nodes live; null nodes holding old values 6, unknown flags 0, non-finite values 0"), "{:?}", record.messages);
    let grid = |name: &str| match &s.project().objects().find(|o| o.name == name).unwrap().body {
        Body::Grid(g) => g.clone(),
        other => panic!("expected a grid, found {:?}", other.kind()),
    };
    assert_eq!(grid("UPPER sr").null_count(), 0);
    assert_eq!(grid("UPPER sf").z_at(3, 2), 103.0);
    assert_eq!(grid("UPPER sr").z_at(3, 2), 103.0, "roof and floor meet where the seam has no thickness");
    assert_eq!(grid("UPPER ra").null_count(), 6, "a quality has no value where there's no seam");

    // As a surface the roof covers every cell.
    let path = dir.join("pitupper.srg");
    let imported = s.run("surface.import", json!({ "path": path.to_string_lossy(), "layer": "design" })).unwrap();
    assert!(imported.messages.iter().any(|m| m == "6 nodes flagged off keep the heights they hold"), "{:?}", imported.messages);
    assert!(imported.messages[0].ends_with("6 live, 0 null"), "{:?}", imported.messages);
    match &s.project().object(created(&imported)[0]).unwrap().body {
        Body::Surface(surface) => assert_eq!(surface.mesh().triangle_count(), 2 * 3 * 2),
        other => panic!("expected a surface, found {:?}", other.kind()),
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A topography, base of weathering or stage plan saved as `.sfg` has no roof to pair with: it's one
/// surface, with every height it holds. A name with no surface in it is still refused.
#[test]
fn a_floor_grid_on_its_own_imports_as_one_surface() {
    let dir = std::env::temp_dir().join(format!("zd-commands-lone-{}-{}", std::process::id(), zd_core::RunId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let heights: Vec<(f32, i32)> = (0..12).map(|i| (100.0 + i as f32, i32::from(i % 4 < 2))).collect();
    std::fs::write(dir.join("Current_Topo.sfg"), flagged_grid(&heights, 4, 3)).unwrap();
    std::fs::write(dir.join("ashonly.rag"), flagged_grid(&heights, 4, 3)).unwrap();

    let mut s = Session::with_builtins();
    let record = s.run("grid.import_vulcan_seam", json!({ "dir": dir.to_string_lossy(), "prefix": "", "seam": "Current_Topo", "layer": "CURRENT_TOPO" })).unwrap();
    assert_eq!(record.messages[0], "CURRENT_TOPO has no roof and floor pair: one surface, not a seam");
    assert!(record.messages.iter().any(|m| m == "sf: 6 of 12 nodes live; 6 nodes flagged off keep the heights they hold"), "{:?}", record.messages);
    let object = s.project().object(created(&record)[0]).unwrap();
    assert_eq!(object.name, "CURRENT_TOPO sf");
    assert_eq!(object.attributes["role"], zd_core::AttrValue::Text("elevation".into()));
    match &object.body {
        Body::Grid(g) => assert_eq!((g.null_count(), g.z_at(0, 0), g.z_at(3, 2)), (0, 100.0, 111.0)),
        other => panic!("expected a grid, found {:?}", other.kind()),
    }

    let refused = s.run("grid.import_vulcan_seam", json!({ "dir": dir.to_string_lossy(), "prefix": "", "seam": "ashonly", "layer": "ASH" })).unwrap_err();
    assert!(refused.to_string().contains("no roof, floor or topography"), "{refused}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Hiding an object is display state: no revision and no undo, kept by a save, and a command that
/// names the object still takes it.
#[test]
fn a_hidden_object_stays_hidden_through_undo_and_a_save_and_a_command_still_takes_it() {
    let mut s = Session::with_builtins();
    let string = |name: &str| json!({ "name": name, "layer": "design", "points": [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]] });
    let a = created(&s.run("string.create", string("a")).unwrap())[0];
    let b = created(&s.run("string.create", string("b")).unwrap())[0];

    assert_eq!(s.set_objects_visible(&[a], false), 1);
    assert_eq!(s.set_objects_visible(&[a], false), 0, "already hidden");
    assert!(s.project().is_hidden(a) && !s.project().is_hidden(b));
    assert_eq!(s.project().object(a).unwrap().revision, 1, "not a revision");
    s.undo().unwrap();
    assert!(s.project().object(b).is_none(), "undo took off the last run, not the hide");
    assert!(s.project().is_hidden(a));
    s.redo().unwrap();

    s.run("object.rename", json!({ "object": a, "name": "named" })).unwrap();
    assert_eq!(s.project().object(a).unwrap().name, "named", "a command takes a hidden object");
    assert!(s.project().is_hidden(a), "and it stays hidden");

    s.run("object.delete", json!({ "object": a })).unwrap();
    assert_eq!(s.set_objects_visible(&[a], true), 0, "nothing to show");
    s.undo().unwrap();
    assert!(s.project().is_hidden(a), "a delete undone brings it back hidden");

    let dir = std::env::temp_dir().join(format!("zd-commands-hidden-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("pit.zdp");
    s.save(&path).unwrap();
    let mut reopened = Session::open(&path).unwrap();
    assert!(reopened.project().is_hidden(a) && !reopened.project().is_hidden(b), "a save keeps it");
    assert_eq!(reopened.set_objects_visible(&[a], true), 1);
    reopened.save(&path).unwrap();
    assert!(!Session::open(&path).unwrap().project().is_hidden(a), "and keeps it shown");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A layer's filter (decision 0088, workstream 3) is display state, as hiding is: what doesn't fit, on the layer and the
/// layers under it by name, isn't drawn, snapped to or cut by a section, and isn't hidden one by one. It follows a run
/// that changes what fits, an undo and a save, and a command still takes what it leaves out. Three blocks at mine
/// coordinates of 1,000, 2,000 and 3,000 m³ (10 m by 10 m, 10, 20 and 30 m high); volume tolerance 1e-6 m³.
#[test]
fn a_layers_filter_conceals_what_does_not_fit_on_it_and_under_it() {
    let mut s = Session::with_builtins();
    let mut block = |name: &str, layer: &str, k: f64, height: f64| {
        let mut params = box_mesh(name, [E + 20.0 * k, N, 100.0], [E + 20.0 * k + 10.0, N + 10.0, 100.0 + height]);
        params["layer"] = json!(layer);
        created(&s.run("solid.from_mesh", params).unwrap())[0]
    };
    let (small, middle, large) = (block("small", "blocks", 0.0, 10.0), block("middle", "blocks", 1.0, 20.0), block("large", "blocks", 2.0, 30.0));
    let below = block("below", "blocks\\B1", 3.0, 30.0);
    let beside = block("beside", "blocksX", 4.0, 30.0);
    let blocks = s.project().layer_named("blocks").unwrap().id;
    let out = |s: &Session| [small, middle, large, below, beside].map(|id| s.project().is_filtered_out(id));
    let when = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<std::collections::BTreeMap<_, _>>();

    assert!(s.set_layer_filter(blocks, when(&[("volume", "<2500")])));
    assert!(!s.set_layer_filter(blocks, when(&[("volume", "<2500"), ("seam", " ")])), "a blank list is dropped: the same filter");
    assert_eq!(out(&s), [false, false, true, true, false], "3,000 m³ is out, on the layer and on blocks\\B1 under it, not on blocksX");
    assert!(s.project().is_concealed(large) && !s.project().is_hidden(large), "concealed, not hidden one by one");
    s.set_objects_visible(&[small], false);
    assert_eq!([small, middle, large].map(|id| s.project().is_concealed(id)), [true, false, true], "the hidden and the filtered out together");
    s.set_objects_visible(&[small], true);

    // A run that changes what fits: the large block cut at RL 120 is 2,000 m³ below and 1,000 m³ above, both in.
    let cut = s.run("solid.cut_by_surface", json!({ "solids": [large], "rl": 120.0, "keep": "both", "layer": "blocks" })).unwrap();
    let pieces = created(&cut);
    assert_eq!(pieces.len(), 2);
    assert!(pieces.iter().all(|&id| !s.project().is_filtered_out(id)), "2,000 and 1,000 m³ fit under 2,500");
    s.undo().unwrap();
    assert!(s.project().is_filtered_out(large), "an undo brings the 3,000 m³ back, and it's out again");
    s.run("object.rename", json!({ "object": large, "name": "named" })).unwrap();
    assert_eq!(s.project().object(large).unwrap().name, "named", "a command takes what a filter leaves out");

    // A filter on the layer under it as well: each must fit.
    let b1 = s.project().layer_named("blocks\\B1").unwrap().id;
    s.set_layer_filter(blocks, when(&[("volume", "<=3000")]));
    s.set_layer_filter(b1, when(&[("rl_max", "<120")]));
    assert_eq!(out(&s), [false, false, false, true, false], "B1's own filter takes the 130 m top out");

    let dir = std::env::temp_dir().join(format!("zd-commands-filter-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("pit.zdp");
    s.save(&path).unwrap();
    let reopened = Session::open(&path).unwrap();
    assert_eq!(reopened.project().layer_filter(b1), Some(&when(&[("rl_max", "<120")])), "a save keeps the filters");
    assert!(reopened.project().is_filtered_out(below) && !reopened.project().is_filtered_out(large));

    assert!(s.set_layer_filter(b1, when(&[])) && s.set_layer_filter(blocks, when(&[])));
    assert_eq!(out(&s), [false; 5], "a filter of nothing takes the layer's away");
    assert!(s.project().filtered_out().is_empty() && s.project().layer_filter(blocks).is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A tick means what it says: showing an object on a layer that's off shows that object and nothing else.
#[test]
fn showing_an_object_on_a_layer_that_is_off_shows_it_alone() {
    let mut s = Session::with_builtins();
    let string = |name: &str, layer: &str| json!({ "name": name, "layer": layer, "points": [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]] });
    let mut made = |name: &str, layer: &str| created(&s.run("string.create", string(name, layer)).unwrap())[0];
    let (a, b, c, other) = (made("a", "design"), made("b", "design"), made("c", "design"), made("d", "other"));
    let design = s.project().layer_named("design").unwrap().id;
    let hidden = |s: &Session| [a, b, c, other].map(|id| s.project().is_hidden(id));

    s.set_layer_visible(design, false);
    assert_eq!(s.set_objects_visible(&[a], true), 1, "it wasn't hidden on its own, but it wasn't showing");
    assert!(s.project().layer(design).unwrap().visible, "the layer comes on");
    assert_eq!(hidden(&s), [false, true, true, false], "with only that object, and another layer's left alone");

    // Off and on again, it comes back as it was.
    s.set_layer_visible(design, false);
    s.set_layer_visible(design, true);
    assert_eq!(hidden(&s), [false, true, true, false]);

    assert_eq!(s.set_objects_visible(&[b, c], true), 2);
    assert_eq!(hidden(&s), [false, false, false, false]);

    // Several at once, and hiding on a layer that's off leaves it off.
    s.set_layer_visible(design, false);
    assert_eq!(s.set_objects_visible(&[a, b], true), 2);
    assert_eq!(hidden(&s), [false, false, true, false]);
    s.set_layer_visible(design, false);
    assert_eq!(s.set_objects_visible(&[a], false), 1);
    assert!(!s.project().layer(design).unwrap().visible);
}

/// A layer's name, colour and being there at all are changes like any other: each undoes and redoes,
/// and whether it's shown is left as it is.
#[test]
fn a_layer_is_renamed_recoloured_and_deleted_and_each_undoes() {
    let mut s = Session::with_builtins();
    let string = |name: &str, layer: &str| json!({ "name": name, "layer": layer, "points": [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]] });
    let a = created(&s.run("string.create", string("a", "design")).unwrap())[0];
    let b = created(&s.run("string.create", string("b", "design")).unwrap())[0];
    let other = created(&s.run("string.create", string("c", "other")).unwrap())[0];
    let names = |s: &Session| s.project().layers().iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    let colour = s.project().layer_named("design").unwrap().colour;

    s.run("layer.rename", json!({ "layer": "design", "name": "highwall" })).unwrap();
    assert_eq!(names(&s), ["highwall", "other"]);
    assert_eq!(s.project().object(a).unwrap().layer, s.project().layer_named("highwall").unwrap().id, "objects stay on it");
    assert_eq!(s.project().object(a).unwrap().revision, 1, "no object changes");
    let duplicate = s.run("layer.rename", json!({ "layer": "highwall", "name": "other" })).unwrap_err();
    assert!(duplicate.to_string().contains("already exists"), "{duplicate}");
    assert!(s.run("layer.rename", json!({ "layer": "highwall", "name": "  " })).is_err());
    assert!(s.run("layer.rename", json!({ "layer": "nothing", "name": "x" })).is_err());

    // Hidden after the rename: undoing the name doesn't undo that.
    let id = s.project().layer_named("highwall").unwrap().id;
    s.set_layer_visible(id, false);
    s.undo().unwrap();
    assert_eq!(names(&s), ["design", "other"]);
    assert!(!s.project().layer(id).unwrap().visible, "being shown isn't undone");
    s.redo().unwrap();
    assert_eq!(names(&s), ["highwall", "other"]);
    assert!(!s.project().layer(id).unwrap().visible);
    s.set_layer_visible(id, true);

    s.run("layer.recolour", json!({ "layer": "highwall", "colour": [10, 20, 30] })).unwrap();
    assert_eq!(s.project().layer(id).unwrap().colour, [10, 20, 30]);
    s.undo().unwrap();
    assert_eq!(s.project().layer(id).unwrap().colour, colour);

    let deleted = s.run("layer.delete", json!({ "layer": "highwall" })).unwrap();
    assert_eq!(deleted.messages, ["highwall deleted with 2 objects"]);
    assert_eq!(names(&s), ["other"]);
    assert!(s.project().object(a).is_none() && s.project().object(b).is_none());
    assert!(s.project().object(other).is_some(), "another layer's objects stay");
    s.undo().unwrap();
    assert_eq!(names(&s), ["highwall", "other"], "back in its place");
    assert_eq!(s.project().object(b).unwrap().layer, id);
    s.redo().unwrap();
    assert_eq!(names(&s), ["other"]);
    s.undo().unwrap();

    // Refused as a change on its own, with something still on it.
    let mut project = zd_core::Project::new();
    project.apply(zd_core::RunId::new(), vec![zd_core::Change::Create { name: "a".into(), layer: "kept".into(), attributes: Default::default(), body: s.project().object(a).unwrap().body.clone() }]).unwrap();
    let kept = project.layer_named("kept").unwrap().id;
    assert_eq!(project.apply(zd_core::RunId::new(), vec![zd_core::Change::DeleteLayer { id: kept }]).unwrap_err(), zd_core::ProjectError::LayerInUse("kept".into()));
}

#[test]
fn objects_move_between_layers_in_one_run_and_it_undoes() {
    let mut s = Session::with_builtins();
    let string = |name: &str, layer: &str| json!({ "name": name, "layer": layer, "points": [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]] });
    let a = created(&s.run("string.create", string("a", "design")).unwrap())[0];
    let b = created(&s.run("string.create", string("b", "design")).unwrap())[0];
    let c = created(&s.run("string.create", string("c", "other")).unwrap())[0];
    let layer_of = |s: &Session, id| s.project().layer(s.project().object(id).unwrap().layer).unwrap().name.clone();

    let moved = s.run("object.move", json!({ "objects": [a, b, c], "layer": "other" })).unwrap();
    assert_eq!(moved.outputs.len(), 2, "the one already there has nothing to do");
    assert_eq!((layer_of(&s, a), layer_of(&s, b), layer_of(&s, c)), ("other".into(), "other".into(), "other".into()));
    assert_eq!(s.project().object(a).unwrap().revision, 2);
    assert_eq!(s.project().object(c).unwrap().revision, 1);
    s.undo().unwrap();
    assert_eq!(layer_of(&s, a), "design");
    assert_eq!(s.project().object(a).unwrap().revision, 1);

    s.run("object.move", json!({ "objects": [a], "layer": "new" })).unwrap();
    assert_eq!(layer_of(&s, a), "new", "a new layer is made");
    s.undo().unwrap();
    assert!(s.project().layer_named("new").is_none(), "and goes again");

    s.run("object.delete_many", json!({ "objects": [a, b] })).unwrap();
    assert!(s.project().object(a).is_none() && s.project().object(b).is_none());
    s.undo().unwrap();
    assert!(s.project().object(a).is_some() && s.project().object(b).is_some(), "one undo brings both back");
}

#[test]
fn a_vulcan_seam_imports_as_grids_and_survives_a_save() {
    let dir = std::env::temp_dir().join(format!("zd-commands-vulcan-{}-{}", std::process::id(), zd_core::RunId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    let roof: Vec<Option<f32>> = (0..12).map(|i| Some(-120.0 + i as f32)).collect();
    let floor: Vec<Option<f32>> = roof.iter().map(|v| v.map(|z| z - 1.5)).collect();
    let mut ash: Vec<Option<f32>> = vec![Some(30.5); 12];
    ash[7] = None;
    std::fs::write(dir.join("pitupper.srg"), vulcan_grid(&roof, 4, 3)).unwrap();
    std::fs::write(dir.join("pitupper.sfg"), vulcan_grid(&floor, 4, 3)).unwrap();
    std::fs::write(dir.join("pitupper.rag"), vulcan_grid(&ash, 4, 3)).unwrap();

    let mut s = Session::with_builtins();
    let record = s
        .run("grid.import_vulcan_seam", json!({ "dir": dir.to_string_lossy(), "prefix": "pit", "seam": "upper", "layer": "geology" }))
        .unwrap();
    let names: Vec<String> = created(&record).iter().map(|&id| s.project().object(id).unwrap().name.clone()).collect();
    assert_eq!(names, ["UPPER ra", "UPPER sf", "UPPER sr"]);
    assert!(record.messages.iter().any(|m| m == "ra: 11 of 12 nodes live"), "{:?}", record.messages);

    let roof_object = s.project().objects().find(|o| o.name == "UPPER sr").unwrap().clone();
    assert_eq!(roof_object.attributes["variable"], zd_core::AttrValue::Text("sr".into()));
    assert_eq!(roof_object.attributes["role"], zd_core::AttrValue::Text("elevation".into()));
    let ash = s.project().objects().find(|o| o.name == "UPPER ra").unwrap();
    assert_eq!(ash.attributes["role"], zd_core::AttrValue::Text("property".into()), "qualities are not elevations");
    match &roof_object.body {
        Body::Grid(g) => assert_eq!((g.z_at(0, 0), g.z_at(3, 2), g.origin), (-120.0, -109.0, [500_025.0, 7_000_625.0])),
        other => panic!("expected a grid, found {:?}", other.kind()),
    }

    let path = dir.join("pit.zdp");
    s.save(&path).unwrap();
    let reopened = Session::open(&path).unwrap();
    match &reopened.project().objects().find(|o| o.name == "UPPER ra").unwrap().body {
        Body::Grid(g) => assert!(g.z[7].is_nan() && g.z[0] == 30.5, "null and value survive the store"),
        _ => unreachable!(),
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_open_mesh_is_refused_as_a_solid() {
    let mut s = Session::with_builtins();
    let mut open = box_mesh("leaky", [0.0; 3], [1.0; 3]);
    open["triangles"].as_array_mut().unwrap().pop();
    assert!(matches!(s.run("solid.from_mesh", open), Err(CommandError::NotWatertight(v)) if v.boundary_edges == 3));
    assert_eq!(s.project().objects().count(), 0);
}

/// A 2 × 3 × 4 m box at mine-grid coordinates with every triangle turned over: closed, manifold and wound one way, so
/// watertight, but enclosing -24 m³. It's refused; wound out it is 24 m³, to a millionth of a cubic metre.
#[test]
fn a_mesh_wound_inside_out_is_refused_as_a_solid() {
    let mut s = Session::with_builtins();
    let (min, max) = ([650_000.0, 7_450_000.0, 100.0], [650_002.0, 7_450_003.0, 104.0]);
    let mut inside_out = box_mesh("inside out", min, max);
    for t in inside_out["triangles"].as_array_mut().unwrap() {
        t.as_array_mut().unwrap().swap(1, 2);
    }
    let error = s.run("solid.from_mesh", inside_out).unwrap_err().to_string();
    assert!(error.contains("wound inside out") && error.contains("-24.000 m³"), "{error}");
    assert_eq!(s.project().objects().count(), 0);
    let id = s.run("solid.from_mesh", box_mesh("right way out", min, max)).unwrap().outputs[0].id;
    let Body::Solid(solid) = &s.project().object(id).unwrap().body else { panic!("not a solid") };
    assert!((solid.volume() - 24.0).abs() < 1e-6, "{}", solid.volume());
}

/// A solid cut by a surface.
fn cut_of(solid: ObjectId, surface: ObjectId) -> Value {
    json!({ "solid": solid, "surface": surface, "layer": "cuts" })
}

/// A run that names something deleted says its name, what it was and what deleted it, by the name it had last, and the
/// log keeps the sentence. The refusal's kind is what it was, and nothing changes.
#[test]
fn a_run_on_something_deleted_names_it_and_what_deleted_it() {
    let mut s = Session::with_builtins();
    let solid = created(&s.run("solid.from_mesh", box_mesh("seam A", [E, N, 100.0], [E + 10.0, N + 10.0, 110.0])).unwrap())[0];
    let surface = created(&s.run("surface.from_mesh", plane(104.0)).unwrap())[0];
    s.run("object.rename", json!({ "object": solid, "name": "Seam A, cut" })).unwrap();
    s.run("object.delete_many", json!({ "objects": [solid] })).unwrap();

    let refused = s.run("solid.cut_by_surface", cut_of(solid, surface)).unwrap_err();
    let says = "the solid 'Seam A, cut' isn't in the project any more: object.delete_many deleted it";
    assert_eq!(refused.to_string(), says);
    assert_eq!(refused.code(), zd_commands::Code::RefusedMissingObject);
    let Some(LogEntry::Run(record)) = s.log().last() else { panic!("the run is logged") };
    assert_eq!(record.status, RunStatus::Failed(says.into()));
    assert_eq!(s.project().objects().count(), 1, "the surface, and no cut");

    // Put back by undo, the same run cuts.
    s.undo().unwrap();
    s.run("solid.cut_by_surface", cut_of(solid, surface)).unwrap();
}

/// A file keeps no deleted objects, so opened again what it was isn't known, but the run log still has its name and
/// what deleted it.
#[test]
fn something_deleted_before_the_project_was_opened_is_still_named() {
    let dir = std::env::temp_dir().join(format!("zd-commands-gone-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("pit.zdp");
    let mut s = Session::with_builtins();
    let toe = created(&s.run("string.create", json!({ "name": "toe", "layer": "design", "points": [[E, N, 1.25], [E + 9.5, N, 2.5]] })).unwrap())[0];
    s.run("object.delete", json!({ "object": toe })).unwrap();
    s.save(&path).unwrap();

    let mut t = Session::open(&path).unwrap();
    let refused = t.run("object.rename", json!({ "object": toe, "name": "crest" })).unwrap_err();
    assert_eq!(refused.to_string(), "'toe' isn't in the project any more: object.delete deleted it");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An object whose making was undone wasn't deleted, even where it had been deleted once and that undone first; and an
/// id the project never held is said as before.
#[test]
fn something_undone_is_said_to_be_undone_and_a_strange_id_is_left_as_it_was() {
    let mut s = Session::with_builtins();
    let toe = created(&s.run("string.create", json!({ "name": "toe", "layer": "design", "points": [[E, N, 1.25], [E + 9.5, N, 2.5]] })).unwrap())[0];
    s.run("object.delete", json!({ "object": toe })).unwrap();
    s.undo().unwrap();
    s.undo().unwrap();
    let rename = |id: ObjectId| json!({ "object": id, "name": "crest" });
    assert_eq!(s.run("object.rename", rename(toe)).unwrap_err().to_string(), "'toe' isn't in the project any more: the string.create run that made it was undone");
    // The undone runs put back: there, then deleted again.
    s.redo().unwrap();
    s.redo().unwrap();
    assert_eq!(s.run("object.rename", rename(toe)).unwrap_err().to_string(), "the string 'toe' isn't in the project any more: object.delete deleted it");

    let strange = ObjectId::new();
    assert_eq!(s.run("object.rename", rename(strange)).unwrap_err(), CommandError::MissingObject(strange));
}
