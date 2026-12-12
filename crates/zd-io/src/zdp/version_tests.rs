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
    // Version 1 was the version until decision 0126 and held exactly what version 2 holds, so its kept file is
    // version 2's under the earlier number.
    if ZDP_VERSION == 2 && !kept(1).exists() {
        as_version(&path, 1);
        std::fs::copy(&path, kept(1)).unwrap();
    }
}
