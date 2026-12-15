//! A file's version end to end (decision 0126): an older file brought up as it opens, a newer one refused, and a file
//! kept from every version this build has written, each still opening.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use zd_core::{Attributes, Body, Change, ColumnValues, Dataflow, FaceDesign, ParameterTable, Polyline, Project, RunId, Schedule, Script, Solid, TableColumn, TriMesh, Workflow};

use super::*;
use crate::store::ProjectStore;

const E: f64 = 650_000.123_456_789;
const N: f64 = 7_450_000.987_654_321;

/// A fresh folder under the temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("zd-version-{tag}-{}-{}", std::process::id(), RunId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A 10 x 20 x 30 m block at mine grid coordinates: 6,000 m3.
fn block() -> TriMesh {
    let ([x0, y0, z0], [x1, y1, z1]) = ([E, N, 100.0], [E + 10.0, N + 20.0, 130.0]);
    TriMesh::new(
        vec![[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        vec![[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]],
    )
}

const TOE: [[f64; 3]; 2] = [[E, N, 120.5], [E + 33.3, N + 0.1, 121.7]];

/// One of every kind whose body is JSON, with a string and a solid whose numbers are known.
fn project() -> Project {
    let create = |name: &str, body: Body| Change::Create { name: name.into(), layer: "design".into(), attributes: Attributes::new(), body };
    let table = ResultsTable { columns: vec![TableColumn::new("volume", "m3", ColumnValues::Number(vec![Some(6000.0), None]))], ..ResultsTable::default() };
    let mut p = Project::new();
    p.apply(
        RunId::new(),
        vec![
            create("toe", Body::String(Polyline { vertices: TOE.to_vec(), closed: false })),
            create("block", Body::Solid(Solid::new(block()).unwrap())),
            create("rates", Body::Script(Arc::new(Script { source: "rate = 1.5".into(), note: String::new() }))),
            create("faces", Body::FaceDesign(Arc::new(FaceDesign { layer: "faces".into(), lines: Vec::new(), profiles: Vec::new(), rules: Vec::new() }))),
            create("assumptions", Body::ParameterTable(Arc::new(ParameterTable::default()))),
            create("reserves", Body::Dataflow(Arc::new(Dataflow::default()))),
            create("life of mine", Body::Schedule(Arc::new(Schedule::default()))),
            create("steps", Body::Workflow(Arc::new(Workflow::default()))),
            create("results", Body::Table(Arc::new(table))),
        ],
    )
    .unwrap();
    p
}

fn named(p: &Project, name: &str) -> Arc<Object> {
    p.objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no object named {name}")).clone()
}

fn source(p: &Project, name: &str) -> String {
    let Body::Script(script) = &named(p, name).body else { panic!("{name} is a script") };
    script.source.clone()
}

/// What every kept file must still hold, whatever version it was saved at: coordinates exactly, the block's 6,000 m3
/// to 1e-6 m3, and one of each kind.
fn holds_the_project(p: &Project) {
    let Body::String(toe) = &named(p, "toe").body else { panic!("toe is a string") };
    assert_eq!(toe.vertices, TOE.to_vec(), "mine grid coordinates come back exactly");
    let Body::Solid(solid) = &named(p, "block").body else { panic!("block is a solid") };
    assert!((solid.volume() - 6000.0).abs() < 1e-6, "the block's volume is {}", solid.volume());
    assert!(source(p, "rates").starts_with("rate = 1.5"));
    let Body::Table(table) = &named(p, "results").body else { panic!("results is a table") };
    assert_eq!(table.columns[0].values, ColumnValues::Number(vec![Some(6000.0), None]));
    use zd_core::ObjectKind as Kind;
    for (name, kind) in [("faces", Kind::FaceDesign), ("assumptions", Kind::ParameterTable), ("reserves", Kind::Dataflow), ("life of mine", Kind::Schedule), ("steps", Kind::Workflow)] {
        assert_eq!(named(p, name).body.kind(), kind, "{name}");
    }
    assert_eq!(p.objects().count(), 9);
}

/// Saves the project as a file of this build's version.
fn saved(dir: &Path) -> PathBuf {
    let path = dir.join("pit.zdp");
    ZdpStore::create(&path).save(&Snapshot::of(&project()), "[]", true).unwrap();
    path
}

/// The file's manifest as text.
fn manifest_of(path: &Path) -> String {
    String::from_utf8(read_zip(path).unwrap().get(MANIFEST).unwrap()).unwrap()
}

/// Writes the file again with its manifest changed by `change`, every other entry as it was.
fn with_manifest(path: &Path, change: impl Fn(&str) -> String) {
    let file = read_zip(path).unwrap();
    let manifest: Manifest = serde_json::from_slice(&file.get(MANIFEST).unwrap()).unwrap();
    let mut entries: Vec<Encoded> = manifest.entries.iter().map(|e| Encoded::new(e.name.clone(), file.get(&e.name).unwrap())).collect();
    let text = change(&manifest_of(path));
    assert_ne!(text, manifest_of(path), "the manifest was to change");
    entries.push(Encoded::new(MANIFEST.to_string(), text.into_bytes()));
    write_zip(path, &entries).unwrap();
}

/// The file as a build writing `version` would have left it. Only for versions whose files hold the same as this
/// build's: the version number is all that differs.
fn as_version(path: &Path, version: u32) {
    with_manifest(path, |m| m.replacen(&format!("\"version\": {ZDP_VERSION}"), &format!("\"version\": {version}"), 1));
}

/// A step for these tests: every script gains a line.
fn scripts_gain_a_line(stored: &mut Stored) -> Result<Vec<String>, String> {
    let n = stored.each_body("script", |_, script| {
        let source = script["source"].as_str().ok_or("no source")?.to_string();
        script["source"] = serde_json::json!(format!("{source}\n# brought up"));
        Ok(true)
    })?;
    Ok(vec![format!("{n} script: a line added")])
}

/// The steps of a build at this build's version whose last step rewrites scripts.
fn steps() -> Vec<Migration> {
    let mut steps: Vec<Migration> = (1..ZDP_VERSION).map(|from| Migration { from, what: "nothing changed shape", rewrite: None }).collect();
    steps.last_mut().unwrap().rewrite = Some(scripts_gain_a_line);
    steps
}

#[test]
fn an_older_file_is_rewritten_as_it_opens_and_saved_at_this_version() {
    let dir = TempDir::new("rewritten");
    let path = saved(&dir.0);
    as_version(&path, ZDP_VERSION - 1);

    let (mut store, read) = ZdpStore::open_through(&path, &steps(), ZDP_VERSION).unwrap();
    assert_eq!((read.version, read.rewritten), (ZDP_VERSION - 1, true));
    assert_eq!(read.converted, vec!["1 script: a line added"]);
    assert_eq!(source(&read.project, "rates"), "rate = 1.5\n# brought up");
    holds_the_project(&read.project);
    assert!(manifest_of(&path).contains(&format!("\"version\": {}", ZDP_VERSION - 1)), "the file keeps its old form until it's saved");

    // Nothing else has changed, and the save still writes: what's in memory is not what's in the file.
    let save = store.save(&Snapshot::of(&read.project), "[]", false).unwrap();
    assert!(!save.unchanged);
    drop(store);
    assert!(manifest_of(&path).contains(&format!("\"version\": {ZDP_VERSION}")));

    // At this build's version now: the step is not run on it again.
    let (_store, again) = ZdpStore::open_through(&path, &steps(), ZDP_VERSION).unwrap();
    assert_eq!((again.version, again.rewritten), (ZDP_VERSION, false));
    assert!(again.converted.is_empty());
    assert_eq!(source(&again.project, "rates"), "rate = 1.5\n# brought up");
    assert_eq!(project_differences(&read.project, &again.project), Vec::<String>::new());
}

#[test]
fn an_older_file_that_reads_as_it_is_stays_as_it_is_until_something_changes() {
    let dir = TempDir::new("as-it-is");
    let path = saved(&dir.0);
    as_version(&path, 1);

    let (mut store, read) = ZdpStore::open(&path).unwrap();
    assert_eq!((read.version, read.rewritten), (1, false));
    assert!(read.converted.is_empty());
    holds_the_project(&read.project);
    let save = store.save(&Snapshot::of(&read.project), "[]", false).unwrap();
    assert!(save.unchanged, "nothing changed, so nothing is written");
    assert!(manifest_of(&path).contains("\"version\": 1"), "and a build of its own version can still open it");

    // A change is saved at this build's version, encoding only the object that changed.
    let mut project = read.project;
    let rates = named(&project, "rates");
    project.apply(RunId::new(), vec![Change::revise_body(&rates, Body::Script(Arc::new(Script { source: "rate = 2.5".into(), note: String::new() })))]).unwrap();
    let save = store.save(&Snapshot::of(&project), "[]", false).unwrap();
    assert!(!save.unchanged);
    assert!(save.encoded < save.entries, "{} of {} entries encoded", save.encoded, save.entries);
    drop(store);
    let (_store, again) = ZdpStore::open(&path).unwrap();
    assert_eq!(again.version, ZDP_VERSION);
    assert_eq!(source(&again.project, "rates"), "rate = 2.5");
}

#[test]
fn a_newer_file_is_refused_in_plain_words_before_the_rest_of_it_is_read() {
    let dir = TempDir::new("newer");
    let path = saved(&dir.0);
    // A newer build's file: a later version, and a manifest this build's reader would trip on.
    with_manifest(&path, |m| m.replacen(&format!("\"version\": {ZDP_VERSION}"), &format!("\"version\": {}", ZDP_VERSION + 1), 1).replacen("\"layers\": [", "\"layers\": \"as a newer build writes them\", \"was\": [", 1));
    let Err(e) = ZdpStore::open(&path) else { panic!("a newer file must be refused") };
    assert!(matches!(e, StoreError::Version { version, .. } if version == ZDP_VERSION + 1), "{e}");
    assert_eq!(
        e.to_string(),
        format!(
            "this project was saved by a newer build of the app: its file is version {}, and this build reads up to version {ZDP_VERSION}. Open it with that build or a newer one",
            ZDP_VERSION + 1
        )
    );
    assert!(!lock_path(&path).exists(), "a file that was refused is not locked");
}

#[test]
fn a_step_that_fails_stops_the_open_and_leaves_the_file_alone() {
    fn fails(stored: &mut Stored) -> Result<Vec<String>, String> {
        stored.each_body("script", |_, _| Err("no way to read this".to_string())).map(|_| Vec::new())
    }
    let dir = TempDir::new("fails");
    let path = saved(&dir.0);
    as_version(&path, 1);
    let before = std::fs::read(&path).unwrap();
    let steps = [Migration { from: 1, what: "a step that fails", rewrite: Some(fails) }];
    let Err(e) = ZdpStore::open_through(&path, &steps, 2) else { panic!("a failed step must stop the open") };
    assert_eq!(e.to_string(), "a file of version 1 could not be brought to version 2: script 'rates': no way to read this");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn an_older_project_folder_goes_through_every_step() {
    let dir = TempDir::new("folder");
    let path = dir.0.join("pit.zdproj");
    ProjectStore::create(&path).unwrap().save(&project(), "[]").unwrap();

    // This build's own steps rewrite nothing: the folder reads as it always has.
    let opened = ProjectStore::open(&path).unwrap();
    assert!(opened.converted.is_empty());
    holds_the_project(&opened.project);
    assert_eq!(source(&opened.project, "rates"), "rate = 1.5");

    // A folder was last written before versions moved, so a step from any version is run on it.
    let opened = ProjectStore::open_through(&path, &steps()).unwrap();
    assert_eq!(opened.converted, vec!["1 script: a line added"]);
    assert_eq!(source(&opened.project, "rates"), "rate = 1.5\n# brought up");
    holds_the_project(&opened.project);
    assert_eq!(opened.run_log.as_deref(), Some("[]"));
}

/// Where a file from each version is kept.
fn kept(version: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join(format!("version-{version}.zdp"))
}

/// A file saved by every version up to this build's is kept in `tests/data`, and each must still open and hold what
/// it held. When the version moves, this fails until the new version's file is written: run
/// `cargo test -p zd-io -- --ignored keep_a_file_of_this_version` once, and commit the file.
#[test]
fn a_file_kept_from_every_version_still_opens() {
    for version in 1..=ZDP_VERSION {
        let path = kept(version);
        assert!(path.is_file(), "no file kept from version {version}: see this test's note");
        let read = read_project(&read_zip(&path).unwrap()).unwrap_or_else(|e| panic!("the file kept from version {version} no longer opens: {e}"));
        assert_eq!(read.version, version);
        holds_the_project(&read.project);
    }
    assert!(!kept(ZDP_VERSION + 1).exists(), "a file kept from a version this build doesn't write");
    // And from version 3 on, a file of tables: the older tables below, as that version held them once brought up.
    for version in 3..=ZDP_VERSION {
        let path = kept_tables(version);
        assert!(path.is_file(), "no file of tables kept from version {version}: see this test's note");
        let read = read_project(&read_zip(&path).unwrap()).unwrap_or_else(|e| panic!("the tables kept from version {version} no longer open: {e}"));
        assert_eq!(read.version, version);
        holds_the_older_tables(&read.project);
    }
    // And from version 4 on, a file of rules: the dataflow, workflow and reserves table below, once brought up.
    for version in 4..=ZDP_VERSION {
        let path = kept_rules(version);
        assert!(path.is_file(), "no file of rules kept from version {version}: see this test's note");
        let read = read_project(&read_zip(&path).unwrap()).unwrap_or_else(|e| panic!("the rules kept from version {version} no longer open: {e}"));
        assert_eq!(read.version, version);
        holds_the_rules(&read.project);
    }
    // And from version 5 on, a file of levels: the tables below, once brought up.
    for version in 5..=ZDP_VERSION {
        let path = kept_levels(version);
        assert!(path.is_file(), "no file of levels kept from version {version}: see this test's note");
        let read = read_project(&read_zip(&path).unwrap()).unwrap_or_else(|e| panic!("the levels kept from version {version} no longer open: {e}"));
        assert_eq!(read.version, version);
        holds_the_levels(&read.project);
    }
    // And from version 6 on, a file of setups: the reserves tables below, once brought up.
    for version in 6..=ZDP_VERSION {
        let path = kept_setups(version);
        assert!(path.is_file(), "no file of setups kept from version {version}: see this test's note");
        let read = read_project(&read_zip(&path).unwrap()).unwrap_or_else(|e| panic!("the setups kept from version {version} no longer open: {e}"));
        assert_eq!(read.version, version);
        holds_the_setups(&read.project);
    }
}

/// Where a file of setups from each version is kept, from version 6 on (decision 0129, workstream 4); version 5's is
/// the file the step from version 5 is tested on.
fn kept_setups(version: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join(format!("setup-version-{version}.zdp"))
}

/// Where a file of levels from each version is kept, from version 5 on (decision 0129, workstream 3); version 4's is
/// the file the step from version 4 is tested on.
fn kept_levels(version: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join(format!("levels-version-{version}.zdp"))
}

/// Where a file of rules from each version is kept, from version 4 on (decision 0129, workstream 2).
fn kept_rules(version: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join(format!("rules-version-{version}.zdp"))
}

/// Where a file of tables from each version is kept, from version 3 on (decision 0129).
fn kept_tables(version: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join(format!("tables-version-{version}.zdp"))
}

/// Writes this version's kept file, if there is none. Never over one that's there: a kept file is what that version
/// wrote, not what this build would.
#[test]
#[ignore]
fn keep_a_file_of_this_version() {
    let dir = TempDir::new("keep");
    let path = saved(&dir.0);
    if !kept(ZDP_VERSION).exists() {
        std::fs::copy(&path, kept(ZDP_VERSION)).unwrap();
    }
    // This version's file of tables: the older tables, brought up and saved by this build.
    if !kept_tables(ZDP_VERSION).exists() {
        let tables = dir.0.join("tables.zdp");
        std::fs::copy(older_tables("older-tables.zdp"), &tables).unwrap();
        let (mut store, read) = ZdpStore::open(&tables).unwrap();
        store.save(&Snapshot::of(&read.project), "[]", false).unwrap();
        drop(store);
        std::fs::copy(&tables, kept_tables(ZDP_VERSION)).unwrap();
    }
    // This version's file of rules: the version 3 file, brought up and saved by this build.
    if ZDP_VERSION > 3 && !kept_rules(ZDP_VERSION).exists() {
        let rules = dir.0.join("rules.zdp");
        std::fs::copy(kept_rules(3), &rules).unwrap();
        let (mut store, read) = ZdpStore::open(&rules).unwrap();
        store.save(&Snapshot::of(&read.project), "[]", false).unwrap();
        drop(store);
        std::fs::copy(&rules, kept_rules(ZDP_VERSION)).unwrap();
    }
    // This version's file of levels: the version 4 file, brought up and saved by this build.
    if ZDP_VERSION > 4 && !kept_levels(ZDP_VERSION).exists() {
        let levels = dir.0.join("levels.zdp");
        std::fs::copy(kept_levels(4), &levels).unwrap();
        let (mut store, read) = ZdpStore::open(&levels).unwrap();
        store.save(&Snapshot::of(&read.project), "[]", false).unwrap();
        drop(store);
        std::fs::copy(&levels, kept_levels(ZDP_VERSION)).unwrap();
    }
    // This version's file of setups: the version 5 file, brought up and saved by this build beside its run log.
    if ZDP_VERSION > 5 && !kept_setups(ZDP_VERSION).exists() {
        let setups = dir.0.join("setups.zdp");
        std::fs::copy(kept_setups(5), &setups).unwrap();
        let (mut store, read) = ZdpStore::open(&setups).unwrap();
        store.save(&Snapshot::of(&read.project), read.run_log.as_deref().unwrap(), false).unwrap();
        drop(store);
        std::fs::copy(&setups, kept_setups(ZDP_VERSION)).unwrap();
    }
    // Version 1 was the version until decision 0126 and held exactly what version 2 holds, so its kept file is
    // version 2's under the earlier number.
    if ZDP_VERSION == 2 && !kept(1).exists() {
        as_version(&path, 1);
        std::fs::copy(&path, kept(1)).unwrap();
    }
}

/// The files the build before the table model wrote (PR #288, commit 2ac2c63), by that build's own writer and never
/// written again: one small synthetic project as a `.zdp` and as a folder (a `.zdproj`, kept under a name git doesn't
/// ignore). Its five tables are in the older forms: a
/// `setup`, `add_up` on columns and `adds` on calculated columns in the names of then, and no levels.
fn older_tables(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join(name)
}

fn table(p: &Project, name: &str) -> Arc<ResultsTable> {
    let Body::Table(table) = &named(p, name).body else { panic!("{name} is a table") };
    table.clone()
}

/// What opening either says it converted.
const OLDER_TABLES_SAID: [&str; 7] = [
    "Base: its setup is now 1 input and 1 step (Build a table, decision 0117); save to keep it",
    "Base: converted as the project opened (levels pit › strip › block › seam › bench kept on the table; 1 fields marked Source; a basis set on 5 fields; 2 fields need a basis set (Insitu\\Coal\\cv, Product\\tonnes); the rules of 16 fields kept as today's); save to keep it",
    "From a table: its setup is now 1 input and 1 step (Build a table, decision 0117); save to keep it",
    "From a table: converted as the project opened (levels seam kept on the table; the rules of 1 fields kept as today's); save to keep it",
    "Twins: converted as the project opened (levels strip › block kept on the table; two nodes are named 1_B1: rows 1 and 2; the rules of 1 fields kept as today's); save to keep it",
    "Empty: converted as the project opened (the rules of 1 fields kept as today's); save to keep it",
    "Objects: converted as the project opened (the rules of 1 fields kept as today's); save to keep it",
];

/// What the older tables hold once brought up, the same from the file and from the folder: exactly what this build's
/// readers of the older forms made of them before decision 0129 took those readers out.
fn holds_the_older_tables(p: &Project) {
    use zd_core::{Basis, ColumnKind, FieldRule, SameTotal, WeightBy};
    let json = |v: &dyn erased::Json| v.json();
    let Body::String(toe) = &named(p, "toe").body else { panic!("toe is a string") };
    assert_eq!(toe.vertices, vec![[650_000.125, 7_450_000.875, 212.5], [650_033.5, 7_450_001.0, 213.0]], "mine grid coordinates exactly");

    // Base: the levels its words columns make, each in its order; the case and the entered comment are no levels.
    let base = table(p, "Base");
    let levels: Vec<(&str, Vec<&str>)> = base.levels.iter().map(|l| (l.name.as_str(), l.positions.iter().map(String::as_str).collect())).collect();
    assert_eq!(
        levels,
        vec![("pit", vec!["Pit"]), ("strip", vec!["1", "2", "10"]), ("block", vec!["B1", "B2", "B10"]), ("seam", vec!["U", "L", "M"]), ("bench", vec!["above 100", "100", "90", "below 90"])]
    );
    assert!(base.levels.iter().all(|l| !l.fixed));
    // Its setup as its inputs and steps.
    assert_eq!(json(&base.inputs), serde_json::json!([{ "kind": "solids", "blocks": { "layers": ["00000000000000000000000000000007"], "filter": { "strip": "1-10" } } }]));
    assert_eq!(
        json(&base.steps),
        serde_json::json!([{
            "kind": "reserves", "dataflow": "00000000000000000000000000000001", "add_ons": ["00000000000000000000000000000002"], "tables": ["00000000000000000000000000000003"],
            "model": "00000000000000000000000000000004", "stack": ["U", "L", "M"], "parameters": { "filters": [], "columns": [], "rows": [] }, "sources": { "dip": { "from": "parameter", "column": "design_dip" } }
        }])
    );
    // Each rule in today's words, each basis the name or weight says plainly, and what came from the input.
    let field = |name: &str| base.column(name).unwrap_or_else(|| panic!("no column {name}")).clone();
    let weighted = |times: Option<&str>| Some(FieldRule::WeightedBy(WeightBy { field: "volume".into(), times: times.map(str::to_string) }));
    let expected: [(&str, Option<FieldRule>, Option<Basis>); 12] = [
        ("Insitu\\Coal\\volume", Some(FieldRule::AddsUp), None),
        ("Insitu\\Coal\\tonnes", Some(FieldRule::AddsUp), Some(Basis::InSitu)),
        ("ROM\\Coal\\tonnes", Some(FieldRule::AddsUp), Some(Basis::AsReceived)),
        ("Insitu\\Coal\\rd", weighted(None), Some(Basis::AirDried)),
        ("Insitu\\Coal\\ash", weighted(Some("rd")), Some(Basis::AirDried)),
        ("Insitu\\Coal\\ash_x", weighted(Some("rd_is")), Some(Basis::InSitu)),
        ("Insitu\\Coal\\cv", weighted(Some("density")), None),
        ("Product\\tonnes", Some(FieldRule::AddsUp), None),
        ("Insitu\\Coal\\thickness", Some(FieldRule::Same(SameTotal::Largest)), None),
        ("Insitu\\Coal\\cutoff", Some(FieldRule::Same(SameTotal::Smallest)), None),
        ("Insitu\\strip_ratio", Some(FieldRule::Ratio { of: "Waste\\volume".into(), per: "Coal\\tonnes".into() }), None),
        ("Imported\\grade", None, None),
    ];
    for (name, rule, basis) in expected {
        let c = field(name);
        assert_eq!((c.rule, c.basis), (rule, basis), "{name}");
    }
    assert_eq!(field("Imported\\grade").kind, ColumnKind::Source);
    assert_eq!(field("comment").kind, ColumnKind::Entered);
    assert_eq!(base.columns.iter().filter(|c| c.kind == ColumnKind::Written).count(), 17);
    let rules: Vec<FieldRule> = base.calculated.iter().map(|c| c.rule.clone()).collect();
    let by_volume = FieldRule::WeightedBy(WeightBy { field: "Insitu\\Coal\\volume".into(), times: None });
    assert_eq!(rules, vec![FieldRule::FromInputs, FieldRule::AddsUp, FieldRule::Same(SameTotal::Largest), FieldRule::Same(SameTotal::Smallest), by_volume]);
    // Its values as written: 2,100 m3 of coal, exactly.
    assert_eq!(field("Insitu\\Coal\\volume").values, ColumnValues::Number([100.0, 200.0, 300.0, 400.0, 500.0, 600.0].map(Some).to_vec()));
    assert_eq!(field("seam").values, ColumnValues::Text(["U", "L", "U", "L", "M", "U"].map(|w| Some(w.to_string())).to_vec()));
    // And the old `mass` rule still totals by tonnes: with RD 1.40 throughout, the ash of all six is
    // (100 x 10 + 200 x 12 + 300 x 14 + 400 x 16 + 500 x 18 + 600 x 20) / 2,100 = 35,000 / 2,100 %, to 1e-12.
    let ash = field("Insitu\\Coal\\ash");
    let ColumnValues::Number(values) = &ash.values else { panic!("ash holds numbers") };
    let all = zd_core::table_model::total(&base, "Insitu\\Coal\\ash", ash.rule.as_ref().unwrap(), values, &[0, 1, 2, 3, 4, 5]).unwrap();
    assert!((all - 35_000.0 / 2_100.0).abs() < 1e-12, "{all}");

    // From a table: the table it read is its one input, and it picked no blocks.
    let from = table(p, "From a table");
    assert_eq!(json(&from.inputs), serde_json::json!([{ "kind": "table", "table": "00000000000000000000000000000009", "map": { "volume": "vol", "columns": { "seam": "Seam_Name" } } }]));
    assert_eq!(json(&from.steps), serde_json::json!([{ "kind": "reserves", "dataflow": "00000000000000000000000000000001" }]));
    assert_eq!(json(&from.levels), serde_json::json!([{ "name": "seam", "positions": ["A", "B"] }]));

    // Twins had no setup: levels only. Empty has no rows, so no levels, and its rule in today's name. The Objects
    // table's own calculated column adds up.
    let twins = table(p, "Twins");
    assert_eq!(json(&twins.levels), serde_json::json!([{ "name": "strip", "positions": ["1", "2"] }, { "name": "block", "positions": ["B1", "B2"] }]));
    assert!(twins.inputs.is_empty() && twins.steps.is_empty());
    let empty = table(p, "Empty");
    assert!(empty.levels.is_empty() && empty.rows() == 0);
    assert_eq!(empty.column("rd").unwrap().rule, weighted(None));
    assert_eq!(empty.column("rd").unwrap().basis, None, "a table with no rows is not converted");
    let objects = table(p, "Objects");
    assert!(objects.objects && objects.calculated[0].rule == FieldRule::AddsUp);
    assert_eq!(p.objects().count(), 6);
}

/// Anything that serialises, as JSON, to compare a table's settings with what's written here.
mod erased {
    pub trait Json {
        fn json(&self) -> serde_json::Value;
    }

    impl<T: serde::Serialize> Json for T {
        fn json(&self) -> serde_json::Value {
            serde_json::to_value(self).unwrap()
        }
    }
}

#[test]
fn a_file_from_before_the_table_model_is_brought_up_as_it_opens() {
    let dir = TempDir::new("older-tables");
    let path = dir.0.join("older-tables.zdp");
    std::fs::copy(older_tables("older-tables.zdp"), &path).unwrap();
    let before = std::fs::read(&path).unwrap();

    let (mut store, read) = ZdpStore::open(&path).unwrap();
    println!("an older file of 5 tables brought up and read in {:.1} ms", read.ms);
    assert_eq!((read.version, read.rewritten), (1, true));
    assert_eq!(read.converted, OLDER_TABLES_SAID);
    holds_the_older_tables(&read.project);
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file keeps its old form until it's saved");

    // Saved, it is this version's: nothing is converted again, and it holds the same.
    assert!(!store.save(&Snapshot::of(&read.project), "[]", false).unwrap().unchanged);
    drop(store);
    let (_store, again) = ZdpStore::open(&path).unwrap();
    assert_eq!((again.version, again.rewritten), (ZDP_VERSION, false));
    assert!(again.converted.is_empty());
    holds_the_older_tables(&again.project);
    assert_eq!(project_differences(&read.project, &again.project), Vec::<String>::new());
    for name in ["Base", "From a table", "Twins", "Empty", "Objects"] {
        assert_eq!(table(&read.project, name), table(&again.project, name), "{name}");
    }
}

#[test]
fn a_folder_from_before_the_table_model_opens_to_the_same_tables() {
    let opened = ProjectStore::open(older_tables("older-tables-folder")).unwrap();
    assert_eq!(opened.converted, OLDER_TABLES_SAID);
    holds_the_older_tables(&opened.project);
    // The same project as the file's, table for table.
    let file = read_project(&read_zip(&older_tables("older-tables.zdp")).unwrap()).unwrap();
    for name in ["Base", "From a table", "Twins", "Empty", "Objects"] {
        assert_eq!(table(&opened.project, name), table(&file.project, name), "{name}");
    }
}

// One rule vocabulary (decision 0129, workstream 2): a file the build of version 3 wrote (PR #394, commit 28e33aa), by
// that build's own writer and never written again (`tests/data/rules-version-3-writer.rs`). A dataflow whose fields
// say how they add up under `add_up`, a workflow with a step that saves that dataflow, and a reserves table whose
// thickness, area, length, width and dip have no rule and were totalled by block because of their names.

const RULES_SAID: [&str; 2] = [
    "The fields of 1 dataflow and 1 workflow hold the rule their columns show in a table (decision 0129); save to keep it",
    "6 fields in 1 table totalled by block by their names (thickness, area, length, width, dip) now say so in their rule (decision 0129); save to keep it",
];

/// What the file of rules holds once brought up. The table is one strip: block B10 with seam U on benches 110 and 100
/// (3 m and 2 m over 1,000 m²) and seam L (1.5 m over 1,200 m²), 100 m long, 50 m wide, dipping 4°; block B2 with seam U
/// (4 m over 3,000 m²), 120 m long, 30 m wide, dipping 8°. The totals are the ones the build of version 3 gave by the
/// columns' names, each from the numbers above: a thickness stacked down a block and averaged over blocks by area, an
/// area a block's largest added over blocks, a length a block's own, a width and a dip a block's own averaged by area.
fn holds_the_rules(p: &Project) {
    use zd_core::{FieldRule, StepAction};
    let body = |name: &str| &p.objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).body;
    // The dataflow's fields hold the rule their columns show.
    let Body::Dataflow(flow) = body("Flow") else { panic!("Flow is not a dataflow") };
    flow.check().unwrap();
    let rule = |name: &str| flow.fields.iter().find(|f| f.field.name == name).unwrap_or_else(|| panic!("no field {name}")).field.rule.clone();
    assert_eq!(rule("volume"), FieldRule::AddsUp);
    assert_eq!(rule("thickness"), FieldRule::stacked());
    assert_eq!(rule("area"), FieldRule::footprint());
    assert_eq!(rule("length"), FieldRule::block_own());
    assert_eq!((rule("width"), rule("dip")), (FieldRule::block_by_area(), FieldRule::block_by_area()));
    assert_eq!(rule("rd"), FieldRule::by_volume());
    assert_eq!(rule("ash"), FieldRule::by_tonnes("rd"));
    assert_eq!((rule("ash_cutoff"), rule("min_parting")), (FieldRule::smallest(), FieldRule::largest()));
    // The workflow's step saves the same dataflow.
    let Body::Workflow(workflow) = body("Pit") else { panic!("Pit is not a workflow") };
    let StepAction::Command { command, settings, .. } = &workflow.steps[0].action else { panic!("the first step is not a command") };
    assert_eq!(command, "dataflow.save");
    assert_eq!(serde_json::from_value::<Dataflow>(settings["content"].clone()).unwrap(), **flow);
    // The table's measures say they are by block, and total as they did.
    let t = table(p, "Reserves");
    let column = |name: &str| t.column(name).unwrap_or_else(|| panic!("no column {name}"));
    let at = |name: &str, rows: &[usize]| {
        let c = column(name);
        let ColumnValues::Number(v) = &c.values else { panic!("{name} holds words") };
        zd_core::table_model::total(&t, name, c.rule.as_ref().unwrap_or_else(|| panic!("{name} has no rule")), v, rows)
    };
    let coal = |name: &str| format!("ROM\\Coal\\{name}");
    assert_eq!(column(&coal("thickness")).rule, Some(FieldRule::stacked()));
    assert_eq!(column(&coal("area")).rule, Some(FieldRule::footprint()));
    assert_eq!(column(&coal("length")).rule, Some(FieldRule::block_own()));
    assert_eq!((column(&coal("width")).rule.clone(), column(&coal("dip")).rule.clone(), column("dip").rule.clone()), (Some(FieldRule::block_by_area()), Some(FieldRule::block_by_area()), Some(FieldRule::block_by_area())));
    assert_eq!(column(&coal("reach")).rule, None, "a name the table never totalled by block has no rule, as before");
    assert_eq!(at(&coal("volume"), &[0, 1, 2, 3]), Some(18_800.0));
    assert_eq!(at(&coal("thickness"), &[1]), Some(2.0), "a bench its own");
    assert_eq!((at(&coal("thickness"), &[0, 1]), at(&coal("area"), &[0, 1])), (Some(5.0), Some(1_000.0)), "U in B10, its benches stacked");
    assert_eq!((at(&coal("thickness"), &[0, 1, 2]), at(&coal("area"), &[0, 1, 2]), at(&coal("length"), &[0, 1, 2])), (Some(6.5), Some(1_200.0), Some(100.0)), "B10");
    let close = |got: Option<f64>, want: f64| (got.unwrap() - want).abs() < 1e-12;
    assert!(close(at(&coal("thickness"), &[0, 1, 2, 3]), (6.5 * 1_200.0 + 4.0 * 3_000.0) / 4_200.0), "the strip's thickness");
    assert_eq!((at(&coal("area"), &[0, 1, 2, 3]), at(&coal("length"), &[0, 1, 2, 3])), (Some(4_200.0), None), "the strip");
    assert_eq!((at(&coal("width"), &[0, 1, 2]), at(&coal("dip"), &[0, 1, 2])), (Some(50.0), Some(4.0)), "B10 its own");
    assert!(close(at(&coal("width"), &[0, 1, 2, 3]), (50.0 * 1_200.0 + 30.0 * 3_000.0) / 4_200.0));
    assert!(close(at(&coal("dip"), &[0, 1, 2, 3]), (4.0 * 1_200.0 + 8.0 * 3_000.0) / 4_200.0));
    // A measure in no folder has no areas beside it: a plain average over the blocks, (4 + 8) / 2, as before.
    assert_eq!(at("dip", &[0, 1, 2, 3]), Some(6.0));
    // Tonnes-weighted density: (5,000 x 1.4 + 1,800 x 1.5 + 12,000 x 1.6) / 18,800.
    assert!(close(at(&coal("rd"), &[0, 1, 2, 3]), (5_000.0 * 1.4 + 1_800.0 * 1.5 + 12_000.0 * 1.6) / 18_800.0));
}

#[test]
fn a_file_from_before_the_one_rule_is_brought_up_as_it_opens() {
    let dir = TempDir::new("rules");
    let path = dir.0.join("rules.zdp");
    std::fs::copy(kept_rules(3), &path).unwrap();
    let before = std::fs::read(&path).unwrap();

    let (mut store, read) = ZdpStore::open(&path).unwrap();
    assert_eq!((read.version, read.rewritten), (3, true));
    assert_eq!(read.converted, RULES_SAID);
    holds_the_rules(&read.project);
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file keeps its old form until it's saved");

    // Saved, it is this version's: nothing is converted again, and it holds the same.
    assert!(!store.save(&Snapshot::of(&read.project), "[]", false).unwrap().unchanged);
    drop(store);
    let (_store, again) = ZdpStore::open(&path).unwrap();
    assert_eq!((again.version, again.rewritten), (ZDP_VERSION, false));
    assert!(again.converted.is_empty());
    holds_the_rules(&again.project);
    assert_eq!(project_differences(&read.project, &again.project), Vec::<String>::new());
    assert_eq!(table(&read.project, "Reserves"), table(&again.project, "Reserves"));
}

#[test]
fn a_folder_from_before_the_one_rule_opens_to_the_same() {
    let opened = ProjectStore::open(older_tables("rules-version-3-folder")).unwrap();
    assert_eq!(opened.converted, RULES_SAID);
    holds_the_rules(&opened.project);
    let file = read_project(&read_zip(&kept_rules(3)).unwrap()).unwrap();
    assert_eq!(table(&opened.project, "Reserves"), table(&file.project, "Reserves"));
}

// Levels from one place (decision 0129, workstream 3): a file the build of version 4 wrote (PR #395, commit 32beeea), by
// that build's own writer and never written again (`tests/data/levels-version-4-writer.rs`). A reserves table and a
// table taken in and never run, each with its levels' default words in a `levels` attribute; a script's table and a
// schedule's event log, each with rows and told no levels.

const LEVELS_SAID: [&str; 3] = [
    "1 table taken in with a dataflow and not yet run has the dataflow's levels (decision 0129); save to keep it",
    "2 tables keep each level's default word on the level itself, in place of a `levels` attribute (decision 0129); save to keep it",
    "2 tables with rows and no levels of their own keep those their words columns name (decision 0129); save to keep it",
];

/// What the file of levels holds once brought up: every table's levels on the table, a default word on its level, and
/// no `levels` attribute.
fn holds_the_levels(p: &Project) {
    use zd_core::{AttrValue, TableLevel};
    let level = |name: &str, positions: &[&str]| TableLevel { positions: positions.iter().map(|w| w.to_string()).collect(), ..TableLevel::new(name) };
    let text = |name: &str, key: &str| match named(p, name).attributes.get(key) {
        Some(AttrValue::Text(t)) => Some(t.clone()),
        _ => None,
    };
    // The reserves table: the pit's default word is on its level, where a solid with no pit is placed.
    let reserves = table(p, "Reserves");
    assert_eq!(reserves.levels, [level("pit", &["West"]).with_default(Some("West")), level("strip", &["1", "2"]), level("block", &["B1"]), level("seam", &["U", "L"])]);
    assert_eq!(reserves.level_defaults(), [("pit".to_string(), "West".to_string())]);
    assert_eq!((text("Reserves", "levels"), text("Reserves", "case")), (None, Some("Base".to_string())), "the attribute goes, the case stays");
    let ColumnValues::Number(volume) = &reserves.column("ROM\\Coal\\volume").unwrap().values else { panic!("volume holds words") };
    assert_eq!(volume.iter().flatten().sum::<f64>(), 3_500.0);
    // Taken in with the dataflow and never run: the dataflow's levels, no positions yet, no columns made.
    let taken = table(p, "Taken in");
    assert_eq!(taken.levels, [level("pit", &[]).with_default(Some("West")), level("strip", &[]), level("block", &[]), level("seam", &[])]);
    assert_eq!((taken.columns.len(), text("Taken in", "levels")), (0, None));
    assert!(taken.reserves_step().is_some());
    // A script's table: its written words columns, a strip in natural order, a seam as its rows hold it; not the comment.
    assert_eq!(table(p, "Summary").levels, [level("strip", &["2", "10"]), level("seam", &["U", "L"])]);
    // A schedule's event log: who, what and where, not when or why.
    assert_eq!(table(p, "LOM events").levels, [level("Unit", &["EX1", "EX2"]), level("Process", &["Coal dig", "Waste dig"]), level("strip", &["1", "2"]), level("block", &["B1"])]);
    assert_eq!((text("LOM events", "schedule"), text("LOM events", "schedule table")), (Some("LOM".to_string()), Some("events".to_string())));
    for name in ["Reserves", "Taken in", "Summary", "LOM events"] {
        table(p, name).check().unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn a_file_from_before_levels_came_from_one_place_is_brought_up_as_it_opens() {
    let dir = TempDir::new("levels");
    let path = dir.0.join("levels.zdp");
    std::fs::copy(kept_levels(4), &path).unwrap();
    let before = std::fs::read(&path).unwrap();

    let (mut store, read) = ZdpStore::open(&path).unwrap();
    assert_eq!((read.version, read.rewritten), (4, true));
    assert_eq!(read.converted, LEVELS_SAID);
    holds_the_levels(&read.project);
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file keeps its old form until it's saved");

    // Saved, it is this version's: nothing is converted again, and it holds the same.
    assert!(!store.save(&Snapshot::of(&read.project), "[]", false).unwrap().unchanged);
    drop(store);
    let (_store, again) = ZdpStore::open(&path).unwrap();
    assert_eq!((again.version, again.rewritten), (ZDP_VERSION, false));
    assert!(again.converted.is_empty());
    holds_the_levels(&again.project);
    assert_eq!(project_differences(&read.project, &again.project), Vec::<String>::new());
    for name in ["Reserves", "Taken in", "Summary", "LOM events"] {
        assert_eq!(table(&read.project, name), table(&again.project, name));
    }
}

#[test]
fn a_folder_from_before_levels_came_from_one_place_has_its_default_words_moved() {
    // A folder says no version, so it goes through every step from the first (decision 0126). The step from version 2
    // gives a table with rows and no levels those of its words columns before this one runs, as it always has for a
    // folder: so the script's table and the event log are that step's (the log's every words column a level, as the
    // build before showed it), and this step moves the default words and names the taken-in table's levels.
    let opened = ProjectStore::open(older_tables("levels-version-4-folder")).unwrap();
    assert_eq!(opened.converted[opened.converted.len() - 2..], LEVELS_SAID[..2]);
    assert_eq!(opened.converted.len(), 4, "and the step from version 2 on the two tables with rows and no levels");
    let file = read_project(&read_zip(&kept_levels(4)).unwrap()).unwrap();
    for name in ["Reserves", "Taken in"] {
        assert_eq!(table(&opened.project, name), table(&file.project, name));
        assert!(!named(&opened.project, name).attributes.contains_key("levels"));
    }
    assert_eq!(table(&opened.project, "Summary").levels, table(&file.project, "Summary").levels);
    assert_eq!(table(&opened.project, "LOM events").level_names(), ["Unit", "Process", "strip", "block", "Start", "Finish", "Why"]);
}

// A reserves table holds its setup (decision 0129, workstream 4): a file the build of version 5 wrote (PR #396, commit
// a472442), by that build's own commands and writer and never written again (`tests/data/setup-version-5-writer.rs`).
// Two reserves tables hold no setup, as a table made before tables kept one did: `Reserves`, run on every block of
// strip 3 with a comment entered since, and `Reserves B1`, run on B1's four solids. A third run was undone, and
// `Reserves kept` holds the setup its run wrote. `setup-version-5-read.json` is what that build's own reader made of
// each table's settings from the run log: what the step must give again, but for the blocks, named one by one.

const SETUPS_SAID: [&str; 1] =
    ["2 reserves tables made before tables kept a setup hold the settings of the run that made them, their blocks named one by one (decision 0129): Reserves, Reserves B1; save to keep it"];

/// What the version 5 build's own reader made of each table: its setup from the run log, and the blocks it picked.
fn read_by_version_5() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(older_tables("setup-version-5-read.json")).unwrap()).unwrap()
}

/// What the file of setups holds once brought up: each reserves table with its dataflow and stack as its reserves
/// step and its blocks as its solids input, the two that held none with theirs named one by one; and the volumes the
/// runs wrote, 180,000 m3 over both blocks (each 100 m by 50 m by 18 m) and 90,000 m3 over B1.
fn holds_the_setups(p: &Project) {
    let read = read_by_version_5();
    let flow = named(p, "Flow").id;
    let solids: Vec<&Arc<Object>> = p.objects().filter(|o| matches!(o.body, Body::Solid(_))).collect();
    assert_eq!(solids.len(), 9);
    let sorted = |mut ids: Vec<String>| {
        ids.sort();
        ids
    };
    let ids_read = |name: &str| sorted(read[name]["blocks"].as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect());
    for (name, blocks, volume) in [("Reserves", 9, 180_000.0), ("Reserves B1", 4, 90_000.0), ("Reserves kept", 9, 180_000.0)] {
        let t = table(p, name);
        let setup = t.setup().unwrap_or_else(|| panic!("{name} holds its setup"));
        assert_eq!((setup.dataflow, setup.model, setup.stack.join(" "), setup.parameters.is_none()), (flow, None, "OB U U-L L below L".to_string(), true), "{name}");
        // The blocks it picks are those the version 5 build's reader picked for it from the run log.
        let picked = sorted(setup.blocks.resolve_in(p.objects(), &zd_core::Ranges::of(&t)).iter().map(|id| id.to_string()).collect());
        assert_eq!((picked.len(), &picked), (blocks, &ids_read(name)), "{name}");
        // And but for how its blocks are picked, its setup is the one that reader made.
        let mut ours = serde_json::to_value(&setup).unwrap();
        let mut theirs = read[name]["setup"].clone();
        if name == "Reserves kept" {
            assert_eq!(ours, theirs, "a table that held its setup is as it was");
            assert_eq!((setup.blocks.layers.len(), setup.blocks.ids.len()), (1, 0));
        } else {
            assert_eq!((setup.blocks.layers.len(), setup.blocks.ids.len()), (0, blocks), "{name}: its blocks named one by one");
            ours.as_object_mut().unwrap().remove("blocks");
            theirs.as_object_mut().unwrap().remove("blocks");
            assert_eq!(ours, theirs, "{name}");
        }
        let total: f64 = t
            .columns
            .iter()
            .filter(|c| c.name.starts_with("Imported\\") && c.name.ends_with("\\volume"))
            .map(|c| match &c.values {
                ColumnValues::Number(v) => v.iter().flatten().sum::<f64>(),
                _ => 0.0,
            })
            .sum();
        assert!((total - volume).abs() < 1e-6, "{name}: {total} m3 imported");
        t.check().unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    // The comment entered on Reserves since its run is still there.
    assert_eq!(table(p, "Reserves").column("comment").map(|c| &c.values), Some(&ColumnValues::Text({
        let mut words = vec![None; table(p, "Reserves").rows()];
        words[0] = Some("checked".to_string());
        words
    })));
    assert!(p.objects().all(|o| o.name != "Trial"), "the run undone left no table");
}

#[test]
fn a_file_from_before_a_table_held_its_setup_is_brought_up_as_it_opens() {
    let dir = TempDir::new("setups");
    let path = dir.0.join("setups.zdp");
    std::fs::copy(kept_setups(5), &path).unwrap();
    let before = std::fs::read(&path).unwrap();

    let (mut store, read) = ZdpStore::open(&path).unwrap();
    assert_eq!((read.version, read.rewritten), (5, true));
    assert_eq!(read.converted, SETUPS_SAID);
    holds_the_setups(&read.project);
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file keeps its old form until it's saved");

    // Saved, it is this version's: nothing is converted again, and it holds the same.
    let log = read.run_log.clone().expect("its run log");
    assert!(!store.save(&Snapshot::of(&read.project), &log, false).unwrap().unchanged);
    drop(store);
    let (_store, again) = ZdpStore::open(&path).unwrap();
    assert_eq!((again.version, again.rewritten), (ZDP_VERSION, false));
    assert!(again.converted.is_empty());
    holds_the_setups(&again.project);
    assert_eq!(project_differences(&read.project, &again.project), Vec::<String>::new());
    for name in ["Reserves", "Reserves B1", "Reserves kept"] {
        assert_eq!(table(&read.project, name), table(&again.project, name));
    }
}

#[test]
fn a_folder_from_before_a_table_held_its_setup_opens_to_the_same_tables() {
    // A folder says no version, so it goes through every step from the first (decision 0126); only this one has
    // anything to bring up in tables the build of version 5 wrote.
    let opened = ProjectStore::open(older_tables("setup-version-5-folder")).unwrap();
    assert_eq!(opened.converted, SETUPS_SAID);
    holds_the_setups(&opened.project);
    let file = read_project(&read_zip(&kept_setups(5)).unwrap()).unwrap();
    for name in ["Reserves", "Reserves B1", "Reserves kept"] {
        assert_eq!(table(&opened.project, name), table(&file.project, name));
    }
}
