//! The `.zdp` project file (the Build Plan's Store plan tab, decision 0058): a project as a set of Parquet tables
//! with a small JSON manifest, held by a container. Stage 1 writes and reads the tables through a folder; stage 2
//! puts the same entries in one zip file.
//!
//! ```text
//! manifest.json                    format and version, each table's version, layers, hidden objects, looks,
//!                                  and every other entry with its size and checksum
//! objects.parquet                  one row per live object, in listing order: id, revision, name, layer,
//!                                  provenance, kind, and where its body is
//! attributes/g00001.parquet        object (its row in objects), name, number | text | flag; 1,000 objects a group
//! meshes/g00001-vertices.parquet   x, y, z (f64): OMF2, the group's meshes end to end
//! meshes/g00001-triangles.parquet  a, b, c (u32), counted from each mesh's own first vertex
//! meshes/<id>-r<rev>-....parquet   a mesh over a million triangles, on its own
//! grids/<id>-r<rev>.parquet        z (f64, NaN = null), row-major; the lattice is in objects
//! tables/<id>-r<rev>.parquet       a results table's columns as they are (f64 or text, null = not there); their
//!                                  names, units and kinds, and this entry's name, are the object's body
//! strings.parquet                  object (its row in objects), x, y, z (f64), in vertex order
//! runlog.json                      the session's run log, as the caller passes it
//! ```
//!
//! Seam models, face designs, workflows, parameter tables and dataflows are JSON in their object's row. Geology stays outside the file: a seam model
//! holds links to its grid files, never the grids. The same project always encodes to the same bytes, and only
//! each object's current revision is saved.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use arrow_array::{Array, ArrayRef, BooleanArray, Float64Array, RecordBatch, StringArray, UInt32Array, UInt64Array};
use arrow_schema::{DataType, Field, Schema};
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};
use zd_core::{
    AttrValue, Attributes, Body, ColumnHeader, ColumnValues, Crossings, Dataflow, Display, FaceDesign, Grid, Layer, LayerId, Object, ObjectId, ParameterTable, Polyline, Project, RunId,
    SeamModel, Solid, Surface, Table as ResultsTable, TableColumn, TriMesh, Workflow,
};

pub use crate::migrate::ZDP_VERSION;
use crate::migrate::{MIGRATIONS, Migration, Stored, TableValues, migrate};
use crate::seam::fnv1a;
use crate::store::{StoreError, saved_display};

pub const ZDP_FORMAT: &str = "zdp";
const MANIFEST: &str = "manifest.json";
const OBJECTS: &str = "objects.parquet";
const STRINGS: &str = "strings.parquet";
const RUN_LOG: &str = "runlog.json";
/// Objects to an attribute group, and small meshes to a mesh group.
const GROUP: usize = 1000;
/// A mesh with more triangles than this goes in entries of its own.
const LARGE_MESH: usize = 1_000_000;
/// Each Parquet table's version. A table changes only by columns that may be empty, or by a new version that this
/// build's readers know; a file naming a newer one is refused. The file's own version, [`ZDP_VERSION`], moves with
/// any change to what a file holds (decision 0126).
const TABLES: [(&str, u32); 7] = [("objects", 1), ("attributes", 1), ("meshes", 1), ("grids", 1), ("strings", 1), ("runlog", 1), ("tables", 1)];

/// Where a project's entries are kept: a folder for tests, one zip file from stage 2.
pub trait Container {
    fn put(&mut self, name: &str, bytes: &[u8]) -> Result<(), StoreError>;
    fn get(&self, name: &str) -> Result<Vec<u8>, StoreError>;
}

/// Entries as files under a folder, by their names.
pub struct FolderContainer {
    dir: PathBuf,
}

impl FolderContainer {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        FolderContainer { dir: dir.into() }
    }
}

impl Container for FolderContainer {
    fn put(&mut self, name: &str, bytes: &[u8]) -> Result<(), StoreError> {
        let path = self.dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(std::fs::write(path, bytes)?)
    }

    fn get(&self, name: &str) -> Result<Vec<u8>, StoreError> {
        std::fs::read(self.dir.join(name)).map_err(|e| StoreError::Format(format!("{name}: {e}")))
    }
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    tables: BTreeMap<String, u32>,
    objects: usize,
    layers: Vec<Layer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hidden: Vec<ObjectId>,
    #[serde(default)]
    display: Display,
    /// Where each seam model's grid folders were when this was saved, as given and from the file (stage 4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    links: Vec<FolderLink>,
    /// Which licence the copy that saved it ran under, if it had one (decision 0098): a line of text, never a lock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    licence: Option<String>,
    /// Every entry but the manifest, in the order written.
    entries: Vec<EntryInfo>,
}

#[derive(Serialize, Deserialize)]
struct EntryInfo {
    name: String,
    bytes: u64,
    /// 64-bit FNV-1a of the entry, as 16 hex digits.
    fnv1a: String,
}

/// What writing a project did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WriteReport {
    pub entries: usize,
    /// Entries encoded this time; the rest came from an earlier save unchanged.
    pub encoded: usize,
    pub bytes: u64,
    pub encode_ms: f64,
    pub write_ms: f64,
}

/// A project read back.
pub struct ReadProject {
    pub project: Project,
    pub run_log: Option<String>,
    /// Where its seam models' grid folders were when it was saved.
    pub links: Vec<FolderLink>,
    pub ms: f64,
    /// What opening it converted (Table model, decision 10): a line a table saved before this build, counts and field
    /// names only. The file keeps its old form until it's saved.
    pub converted: Vec<String>,
    /// The version the file was saved at: this build's, or an older one brought up to it as it was read.
    pub version: u32,
    /// Whether bringing an older file up to this build's version rewrote anything in it (decision 0126).
    pub rewritten: bool,
}

/// The first thing read from a manifest: enough to refuse a file from a newer build before the rest, which that
/// build may have changed, is read.
#[derive(Deserialize)]
struct ManifestHead {
    format: String,
    version: u32,
}

/// The manifest, once its format and version are known to be ones this build reads.
fn checked_manifest(bytes: &[u8], this_version: u32) -> Result<Manifest, StoreError> {
    let head: ManifestHead = serde_json::from_slice(bytes).map_err(|e| StoreError::Format(format!("{MANIFEST}: {e}")))?;
    if head.format != ZDP_FORMAT || head.version > this_version || head.version == 0 {
        return Err(StoreError::Version { format: head.format, version: head.version });
    }
    serde_json::from_slice(bytes).map_err(|e| StoreError::Format(format!("{MANIFEST}: {e}")))
}

/// A folder a seam model reads its grids from, where it was when the project was saved: as the model gives it, and
/// relative to the project file, so a project moved with its geology finds it again (decision 0058, stage 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderLink {
    pub object: ObjectId,
    pub folder: String,
    /// `..` steps and names joined by `/`; none when the folder is on another drive or server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_project: Option<String>,
}

/// The folders the snapshot's seam models read from, each with its way from `file`'s folder.
fn folder_links(snapshot: &Snapshot, file: &Path) -> Vec<FolderLink> {
    let base = std::path::absolute(file).ok().and_then(|f| f.parent().map(Path::to_path_buf));
    let mut out = Vec::new();
    for object in &snapshot.objects {
        if let Body::SeamModel(model) = &object.body {
            for folder in model.folders() {
                let full = std::path::absolute(&folder).ok();
                let from_project = base.as_deref().zip(full.as_deref()).and_then(|(b, f)| zd_core::relative_path(b, f));
                out.push(FolderLink { object: object.id, folder, from_project });
            }
        }
    }
    out
}

/// A content key that also changes when the links do, as when the file moves: the next save records the new ways.
fn with_links(content: u64, links: &[FolderLink]) -> u64 {
    if links.is_empty() {
        return content;
    }
    let mut bytes = content.to_le_bytes().to_vec();
    bytes.extend(serde_json::to_vec(links).unwrap_or_default());
    fnv1a(&bytes)
}

/// A project as a save sees it: its live objects, layers, hidden objects and looks, taken in an instant. Revisions
/// never change once made, so a save can encode a snapshot while the project carries on.
#[derive(Clone)]
pub struct Snapshot {
    objects: Vec<Arc<Object>>,
    layers: Vec<Layer>,
    hidden: Vec<ObjectId>,
    display: Display,
}

impl Snapshot {
    pub fn of(project: &Project) -> Snapshot {
        let objects: Vec<Arc<Object>> = project.objects().cloned().collect();
        let hidden = objects.iter().map(|o| o.id).filter(|&id| project.is_hidden(id)).collect();
        Snapshot { objects, layers: project.layers().to_vec(), hidden, display: saved_display(project) }
    }
}

/// What an entry group holds. Attributes by the revisions in it and the row they start at; meshes and grids by the
/// geometry itself, which a rename or an attribute edit keeps, so those don't encode it again.
#[derive(Clone, PartialEq, Eq, Hash)]
enum JobKey {
    Rows(usize, Vec<(ObjectId, u32)>),
    Geometry(Vec<usize>),
}

/// The geometry a cached group was encoded from, held so its address can't be taken by other geometry while the key
/// names it.
#[derive(Clone)]
#[allow(dead_code, reason = "held, never read: holding it is the point")]
enum Pin {
    None,
    Meshes(Vec<Arc<TriMesh>>),
    Grid(Arc<Grid>),
}

/// Entries an earlier save encoded, by what they held: a group holding the same revisions or geometry in the same
/// places isn't encoded again (rule 9), whatever its entries are called now.
#[derive(Default)]
pub struct EncodeCache {
    jobs: HashMap<JobKey, (Vec<Encoded>, Pin)>,
}

/// One entry, encoded, with its checksum.
#[derive(Clone)]
pub(crate) struct Encoded {
    pub(crate) name: String,
    pub(crate) bytes: Arc<Vec<u8>>,
    pub(crate) fnv: u64,
}

impl Encoded {
    fn new(name: String, bytes: Vec<u8>) -> Encoded {
        let fnv = fnv1a(&bytes);
        Encoded { name, bytes: Arc::new(bytes), fnv }
    }
}

/// A project's tables, every entry but the run log and the manifest, and a key that changes whenever anything in
/// them does.
pub(crate) struct Tables {
    pub(crate) entries: Vec<Encoded>,
    pub(crate) encoded: usize,
    pub(crate) content: u64,
    objects: usize,
    layers: Vec<Layer>,
    hidden: Vec<ObjectId>,
    display: Display,
}

/// Encodes the project and puts every entry in the container, the manifest last.
pub fn write_project(project: &Project, run_log: &str, out: &mut impl Container) -> Result<WriteReport, StoreError> {
    let start = Instant::now();
    let tables = encode_tables(&Snapshot::of(project), &mut EncodeCache::default())?;
    let encoded = tables.encoded;
    let entries = finish_entries(tables, run_log, Vec::new())?;
    let encode_ms = start.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    for e in &entries {
        out.put(&e.name, &e.bytes)?;
    }
    Ok(WriteReport {
        entries: entries.len(),
        encoded,
        bytes: entries.iter().map(|e| e.bytes.len() as u64).sum(),
        encode_ms,
        write_ms: start.elapsed().as_secs_f64() * 1e3,
    })
}

/// Every entry of the project in a fixed order, the manifest last.
pub fn encode_project(project: &Project, run_log: &str) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
    let tables = encode_tables(&Snapshot::of(project), &mut EncodeCache::default())?;
    Ok(finish_entries(tables, run_log, Vec::new())?.into_iter().map(|e| (e.name, Arc::unwrap_or_clone(e.bytes))).collect())
}

/// Each object's body placed, then the mesh and grid jobs to encode.
type Placement = (Vec<Placed>, Vec<Job<'static>>, Vec<Job<'static>>);

/// A mesh entry's vertices and triangles, by its stem.
type MeshParts = HashMap<String, (Vec<[f64; 3]>, Vec<[u32; 3]>)>;

/// Where an object's body goes.
enum Placed {
    String { closed: bool, vertices: usize },
    Mesh(MeshAt),
    Grid { entry: String, grid: Arc<Grid> },
    Json(String),
}

/// Where a results table's values are, and its columns' names, units and kinds: its object's body.
#[derive(Serialize, Deserialize)]
struct TableAt {
    entry: String,
    columns: Vec<ColumnHeader>,
    /// Its calculated columns (decision 0099): scripts, not values, so they're kept here, not in its Parquet entry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    calculated: Vec<zd_core::CalculatedColumn>,
    /// Where its nodes come from and what Run does (decision 0117): settings, not values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    inputs: Vec<zd_core::TableIn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    steps: Vec<zd_core::RunStep>,
    /// The Objects table's own calculated columns' holder (Table setup plan, decision 9).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    objects: bool,
    /// Its levels with their positions (Table model, decision 1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    levels: Vec<zd_core::TableLevel>,
    /// Its fraction sets (decision 6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fraction_sets: Vec<zd_core::FractionSet>,
    /// Its ranges (decision 0113).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ranges: Vec<zd_core::Range>,
    /// Its views and charts (decision 0117, workstream 3): settings, not values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    views: Vec<zd_core::TableView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    charts: Vec<zd_core::TableChart>,
    /// Its checks (decision 0117, workstream 4): settings, not results.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    checks: Vec<zd_core::TableCheck>,
    /// The Parquet entry its moves are kept in (decision 0115), a row a move; none where its run moved nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    moves: String,
    /// Where its material ended, by destination (decision 0115).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    ends: std::collections::BTreeMap<String, std::collections::BTreeMap<String, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    only_added_to: Option<(ObjectId, u32, u32)>,
}

#[derive(Clone)]
struct MeshAt {
    stem: String,
    vertex_start: u64,
    vertex_count: u64,
    triangle_start: u64,
    triangle_count: u64,
}

/// One entry, or a pair, to encode, named by its first entry, and what it holds when it can be kept from an
/// earlier save.
struct Job<'a> {
    name: String,
    key: Option<JobKey>,
    work: Work<'a>,
}

enum Work<'a> {
    Objects,
    Strings,
    Attributes { objects: &'a [Arc<Object>], first: usize },
    Meshes { stem: String, meshes: Vec<Arc<TriMesh>> },
    Grid { grid: Arc<Grid> },
    Table { table: Arc<ResultsTable> },
}

impl Job<'_> {
    /// Its entries' names: a mesh group's vertices and triangles, else the one entry.
    fn names(&self) -> Vec<String> {
        match &self.work {
            Work::Meshes { stem, .. } => vec![format!("{stem}-vertices.parquet"), format!("{stem}-triangles.parquet")],
            _ => vec![self.name.clone()],
        }
    }

    /// Entries kept from an earlier save under this job's names: a large mesh is named for the revision that holds it
    /// now, so a rename renames its entries and leaves their bytes.
    fn renamed(&self, kept: &[Encoded]) -> Vec<Encoded> {
        kept.iter().zip(self.names()).map(|(e, name)| Encoded { name, ..e.clone() }).collect()
    }
}

impl Work<'_> {
    fn pin(&self) -> Pin {
        match self {
            Work::Meshes { meshes, .. } => Pin::Meshes(meshes.clone()),
            Work::Grid { grid } => Pin::Grid(grid.clone()),
            _ => Pin::None,
        }
    }
}

/// A key naming geometry by where it is in memory.
fn geometry<T>(items: &[Arc<T>]) -> JobKey {
    JobKey::Geometry(items.iter().map(|m| Arc::as_ptr(m) as usize).collect())
}

/// The project's tables, encoded across cores. Groups the cache holds unchanged are taken from it, and the cache
/// then holds this save's groups.
pub(crate) fn encode_tables(snapshot: &Snapshot, cache: &mut EncodeCache) -> Result<Tables, StoreError> {
    let objects = &snapshot.objects;
    let (placed, jobs) = plan_jobs(objects)?;
    // Groups kept from the last save, then the rest encoded.
    let mut kept: Vec<Option<Vec<Encoded>>> = jobs
        .iter()
        .map(|job| job.key.as_ref().and_then(|key| cache.jobs.get(key)).map(|(entries, _)| job.renamed(entries)))
        .collect();
    let to_encode: Vec<(usize, &Job)> = jobs.iter().enumerate().filter(|(i, _)| kept[*i].is_none()).collect();
    let encoded = in_parallel(to_encode, |(i, job)| -> Result<(usize, Vec<Encoded>), StoreError> {
        let entries = match &job.work {
            Work::Objects => vec![Encoded::new(job.name.clone(), objects_table(objects, &placed)?)],
            Work::Strings => vec![Encoded::new(job.name.clone(), strings_table(objects)?)],
            Work::Attributes { objects, first } => vec![Encoded::new(job.name.clone(), attributes_table(objects, *first)?)],
            Work::Meshes { stem, meshes } => {
                let (vertices, triangles) = mesh_tables(meshes)?;
                vec![Encoded::new(format!("{stem}-vertices.parquet"), vertices), Encoded::new(format!("{stem}-triangles.parquet"), triangles)]
            }
            Work::Grid { grid } => vec![Encoded::new(job.name.clone(), encode(vec![column("z", f64s(grid.z.clone()), false)])?)],
            Work::Table { table } => vec![Encoded::new(job.name.clone(), results_table(table)?)],
        };
        Ok((i, entries))
    });
    let fresh = encoded.len();
    for result in encoded {
        let (i, entries) = result?;
        kept[i] = Some(entries);
    }

    cache.jobs.clear();
    let mut entries = Vec::new();
    for (job, group) in jobs.into_iter().zip(kept) {
        let group = group.expect("every job kept or encoded");
        if let Some(key) = job.key {
            cache.jobs.insert(key, (group.clone(), job.work.pin()));
        }
        entries.extend(group);
    }

    tables(snapshot, entries, fresh)
}

/// The tables of these entries, with the key that changes whenever anything in them does.
fn tables(snapshot: &Snapshot, entries: Vec<Encoded>, encoded: usize) -> Result<Tables, StoreError> {
    let mut content = Vec::new();
    for e in &entries {
        content.extend_from_slice(e.name.as_bytes());
        content.extend_from_slice(&e.fnv.to_le_bytes());
    }
    content.extend(serde_json::to_vec(&(&snapshot.layers, &snapshot.hidden, &snapshot.display)).map_err(|e| StoreError::Format(e.to_string()))?);
    Ok(Tables {
        entries,
        encoded,
        content: fnv1a(&content),
        objects: snapshot.objects.len(),
        layers: snapshot.layers.clone(),
        hidden: snapshot.hidden.clone(),
        display: snapshot.display.clone(),
    })
}

/// Where each object's body goes, and the entries to encode in their fixed order: objects, strings, attribute
/// groups, meshes, grids.
fn plan_jobs(objects: &[Arc<Object>]) -> Result<(Vec<Placed>, Vec<Job<'_>>), StoreError> {
    let (placed, mesh_jobs, grid_jobs) = place_bodies(objects)?;
    let mut jobs = vec![Job { name: OBJECTS.into(), key: None, work: Work::Objects }, Job { name: STRINGS.into(), key: None, work: Work::Strings }];
    for (group, chunk) in objects.chunks(GROUP).enumerate() {
        if chunk.iter().any(|o| !o.attributes.is_empty()) {
            let first = group * GROUP;
            let key = JobKey::Rows(first, chunk.iter().map(|o| (o.id, o.revision)).collect());
            jobs.push(Job { name: format!("attributes/g{:05}.parquet", group + 1), key: Some(key), work: Work::Attributes { objects: chunk, first } });
        }
    }
    jobs.extend(mesh_jobs);
    jobs.extend(grid_jobs);
    Ok((placed, jobs))
}

/// Fills the cache from entries just read, in place of encoding them again: this build writes the same bytes for
/// the same project, so the file's own entries are what a save would encode. Only for a file whose tables are all
/// this build's versions. Returns the content key.
fn prime_cache(snapshot: &Snapshot, file: &MemoryContainer, checksums: &HashMap<String, u64>, cache: &mut EncodeCache) -> Result<u64, StoreError> {
    let (_, jobs) = plan_jobs(&snapshot.objects)?;
    cache.jobs.clear();
    let mut entries = Vec::new();
    for job in jobs {
        let mut group = Vec::new();
        for name in job.names() {
            let bytes = file.entries.get(&name).ok_or_else(|| StoreError::Format(format!("{name} is missing from the file")))?;
            let fnv = *checksums.get(&name).ok_or_else(|| StoreError::Format(format!("{name} is not in the manifest")))?;
            group.push(Encoded { name, bytes: Arc::new(bytes.clone()), fnv });
        }
        if let Some(key) = job.key {
            cache.jobs.insert(key, (group.clone(), job.work.pin()));
        }
        entries.extend(group);
    }
    Ok(tables(snapshot, entries, 0)?.content)
}

/// The tables with the run log and the manifest after them.
pub(crate) fn finish_entries(tables: Tables, run_log: &str, links: Vec<FolderLink>) -> Result<Vec<Encoded>, StoreError> {
    let mut entries = tables.entries;
    entries.push(Encoded::new(RUN_LOG.to_string(), run_log.as_bytes().to_vec()));
    let manifest = Manifest {
        format: ZDP_FORMAT.into(),
        version: ZDP_VERSION,
        tables: TABLES.iter().map(|(t, v)| (t.to_string(), *v)).collect(),
        objects: tables.objects,
        layers: tables.layers,
        hidden: tables.hidden,
        display: tables.display,
        links,
        licence: crate::licence_stamp(),
        entries: entries.iter().map(|e| EntryInfo { name: e.name.clone(), bytes: e.bytes.len() as u64, fnv1a: format!("{:016x}", e.fnv) }).collect(),
    };
    entries.push(Encoded::new(MANIFEST.to_string(), serde_json::to_vec_pretty(&manifest).map_err(|e| StoreError::Format(e.to_string()))?));
    Ok(entries)
}

/// Where each object's body goes, and the mesh and grid entries to encode. A mesh or grid that two objects
/// share is written once and both rows point at it.
fn place_bodies(objects: &[Arc<Object>]) -> Result<Placement, StoreError> {
    let mut placed = Vec::with_capacity(objects.len());
    let mut mesh_at: HashMap<usize, MeshAt> = HashMap::new();
    let mut grid_at: HashMap<usize, String> = HashMap::new();
    let (mut mesh_jobs, mut grid_jobs) = (Vec::new(), Vec::new());
    let mut group: Vec<Arc<TriMesh>> = Vec::new();
    let (mut group_number, mut vertices, mut triangles) = (1usize, 0u64, 0u64);
    let close_group = |group: &mut Vec<Arc<TriMesh>>, number: &mut usize, jobs: &mut Vec<Job<'static>>, vertices: &mut u64, triangles: &mut u64| {
        if !group.is_empty() {
            let stem = format!("meshes/g{number:05}");
            jobs.push(Job { name: format!("{stem}-vertices.parquet"), key: Some(geometry(group)), work: Work::Meshes { stem, meshes: std::mem::take(group) } });
            *number += 1;
            (*vertices, *triangles) = (0, 0);
        }
    };
    for object in objects {
        let entry = match &object.body {
            Body::String(line) => Placed::String { closed: line.closed, vertices: line.vertices.len() },
            Body::Surface(_) | Body::Solid(_) => {
                let mesh = match &object.body {
                    Body::Surface(s) => s.mesh_arc(),
                    Body::Solid(s) => s.mesh_arc(),
                    _ => unreachable!(),
                };
                let key = Arc::as_ptr(mesh) as usize;
                if let Some(at) = mesh_at.get(&key) {
                    Placed::Mesh(at.clone())
                } else {
                    let (v, t) = (mesh.vertices.len() as u64, mesh.triangles.len() as u64);
                    let at = if mesh.triangles.len() > LARGE_MESH {
                        let stem = format!("meshes/{}-r{}", object.id, object.revision);
                        let name = format!("{stem}-vertices.parquet");
                        mesh_jobs.push(Job { name, key: Some(geometry(std::slice::from_ref(mesh))), work: Work::Meshes { stem: stem.clone(), meshes: vec![mesh.clone()] } });
                        MeshAt { stem, vertex_start: 0, vertex_count: v, triangle_start: 0, triangle_count: t }
                    } else {
                        let at = MeshAt { stem: format!("meshes/g{group_number:05}"), vertex_start: vertices, vertex_count: v, triangle_start: triangles, triangle_count: t };
                        group.push(mesh.clone());
                        (vertices, triangles) = (vertices + v, triangles + t);
                        if group.len() == GROUP {
                            close_group(&mut group, &mut group_number, &mut mesh_jobs, &mut vertices, &mut triangles);
                        }
                        at
                    };
                    mesh_at.insert(key, at.clone());
                    Placed::Mesh(at)
                }
            }
            Body::Grid(grid) => {
                let key = Arc::as_ptr(grid) as usize;
                let entry = grid_at.entry(key).or_insert_with(|| {
                    let entry = format!("grids/{}-r{}.parquet", object.id, object.revision);
                    grid_jobs.push(Job { name: entry.clone(), key: Some(geometry(std::slice::from_ref(grid))), work: Work::Grid { grid: grid.clone() } });
                    entry
                });
                Placed::Grid { entry: entry.clone(), grid: grid.clone() }
            }
            Body::SeamModel(model) => Placed::Json(serde_json::to_string(&**model).map_err(|e| StoreError::Format(e.to_string()))?),
            Body::FaceDesign(design) => Placed::Json(serde_json::to_string(&**design).map_err(|e| StoreError::Format(e.to_string()))?),
            Body::Workflow(workflow) => Placed::Json(serde_json::to_string(&**workflow).map_err(|e| StoreError::Format(e.to_string()))?),
            Body::ParameterTable(table) => Placed::Json(serde_json::to_string(&**table).map_err(|e| StoreError::Format(e.to_string()))?),
            Body::Dataflow(dataflow) => Placed::Json(serde_json::to_string(&**dataflow).map_err(|e| StoreError::Format(e.to_string()))?),
            Body::Script(script) => Placed::Json(serde_json::to_string(&**script).map_err(|e| StoreError::Format(e.to_string()))?),
            Body::Schedule(schedule) => Placed::Json(serde_json::to_string(&**schedule).map_err(|e| StoreError::Format(e.to_string()))?),
            Body::Table(table) => {
                // A table with no columns has no values to keep, and Parquet holds none.
                let entry = if table.columns.is_empty() { String::new() } else { format!("tables/{}-r{}.parquet", object.id, object.revision) };
                if !entry.is_empty() {
                    grid_jobs.push(Job { name: entry.clone(), key: None, work: Work::Table { table: table.clone() } });
                }
                // Its moves (decision 0115), a table of their own beside it.
                let moves = if table.moves.is_empty() { String::new() } else { format!("tables/{}-r{}-moves.parquet", object.id, object.revision) };
                if !moves.is_empty() {
                    grid_jobs.push(Job { name: moves.clone(), key: None, work: Work::Table { table: Arc::new(zd_core::moves_table(&table.moves)) } });
                }
                let at = TableAt {
                    entry,
                    columns: table.headers(),
                    calculated: table.calculated.clone(),
                    inputs: table.inputs.clone(),
                    steps: table.steps.clone(),
                    objects: table.objects,
                    levels: table.levels.clone(),
                    fraction_sets: table.fraction_sets.clone(),
                    ranges: table.ranges.clone(),
                    views: table.views.clone(),
                    charts: table.charts.clone(),
                    checks: table.checks.clone(),
                    moves,
                    ends: table.ends.clone(),
                    only_added_to: table.only_added_to,
                };
                Placed::Json(serde_json::to_string(&at).map_err(|e| StoreError::Format(e.to_string()))?)
            }
        };
        placed.push(entry);
    }
    close_group(&mut group, &mut group_number, &mut mesh_jobs, &mut vertices, &mut triangles);
    Ok((placed, mesh_jobs, grid_jobs))
}

fn kind_name(body: &Body) -> &'static str {
    match body {
        Body::String(_) => "string",
        Body::Surface(_) => "surface",
        Body::Solid(_) => "solid",
        Body::Grid(_) => "grid",
        Body::SeamModel(_) => "seam_model",
        Body::FaceDesign(_) => "face_design",
        Body::Workflow(_) => "workflow",
        Body::ParameterTable(_) => "parameter_table",
        Body::Dataflow(_) => "dataflow",
        Body::Table(_) => "table",
        Body::Script(_) => "script",
        Body::Schedule(_) => "schedule",
    }
}

fn objects_table(objects: &[Arc<Object>], placed: &[Placed]) -> Result<Vec<u8>, StoreError> {
    let text = |f: &dyn Fn(&Object) -> String| strs(objects.iter().map(|o| Some(f(o))).collect());
    let mesh = |f: &dyn Fn(&MeshAt) -> u64| u64s(placed.iter().map(|p| if let Placed::Mesh(at) = p { Some(f(at)) } else { None }).collect());
    let grid = |f: &dyn Fn(&Grid) -> f64| f64s_opt(placed.iter().map(|p| if let Placed::Grid { grid, .. } = p { Some(f(grid)) } else { None }).collect());
    let grid_size = |f: &dyn Fn(&Grid) -> usize| u64s(placed.iter().map(|p| if let Placed::Grid { grid, .. } = p { Some(f(grid) as u64) } else { None }).collect());
    let crossings: Vec<Option<String>> = objects
        .iter()
        .map(|o| {
            let c = match &o.body {
                Body::Surface(s) => s.crossings(),
                Body::Solid(s) => s.crossings(),
                _ => None,
            };
            c.map(|c| serde_json::to_string(c).expect("crossings serialise"))
        })
        .collect();
    encode(vec![
        column("id", text(&|o| o.id.to_string()), false),
        column("revision", Arc::new(UInt32Array::from(objects.iter().map(|o| o.revision).collect::<Vec<u32>>())), false),
        column("name", text(&|o| o.name.clone()), false),
        column("layer", text(&|o| o.layer.to_string()), false),
        column("provenance", text(&|o| o.provenance.to_string()), false),
        column("kind", text(&|o| kind_name(&o.body).to_string()), false),
        column("closed", Arc::new(BooleanArray::from(placed.iter().map(|p| if let Placed::String { closed, .. } = p { Some(*closed) } else { None }).collect::<Vec<_>>())), true),
        column("vertices", u64s(placed.iter().map(|p| if let Placed::String { vertices, .. } = p { Some(*vertices as u64) } else { None }).collect()), true),
        column("mesh", strs(placed.iter().map(|p| if let Placed::Mesh(at) = p { Some(at.stem.clone()) } else { None }).collect()), true),
        column("vertex_start", mesh(&|at| at.vertex_start), true),
        column("vertex_count", mesh(&|at| at.vertex_count), true),
        column("triangle_start", mesh(&|at| at.triangle_start), true),
        column("triangle_count", mesh(&|at| at.triangle_count), true),
        column("crossings", strs(crossings), true),
        column("grid", strs(placed.iter().map(|p| if let Placed::Grid { entry, .. } = p { Some(entry.clone()) } else { None }).collect()), true),
        column("origin_x", grid(&|g| g.origin[0]), true),
        column("origin_y", grid(&|g| g.origin[1]), true),
        column("cell_x", grid(&|g| g.cell_size[0]), true),
        column("cell_y", grid(&|g| g.cell_size[1]), true),
        column("cols", grid_size(&|g| g.cols), true),
        column("rows", grid_size(&|g| g.rows), true),
        column("body", strs(placed.iter().map(|p| if let Placed::Json(json) = p { Some(json.clone()) } else { None }).collect()), true),
    ])
}

/// A results table's values, a Parquet column each, nulls where a value isn't there.
fn results_table(table: &ResultsTable) -> Result<Vec<u8>, StoreError> {
    encode(
        table
            .columns
            .iter()
            .map(|c| match &c.values {
                ColumnValues::Number(v) => column(&c.name, f64s_opt(v.clone()), true),
                ColumnValues::Text(v) => column(&c.name, strs(v.clone()), true),
            })
            .collect(),
    )
}

fn strings_table(objects: &[Arc<Object>]) -> Result<Vec<u8>, StoreError> {
    let (mut object, mut x, mut y, mut z) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (row, o) in objects.iter().enumerate() {
        if let Body::String(line) = &o.body {
            for p in &line.vertices {
                object.push(row as u32);
                x.push(p[0]);
                y.push(p[1]);
                z.push(p[2]);
            }
        }
    }
    encode(vec![column("object", Arc::new(UInt32Array::from(object)), false), column("x", f64s(x), false), column("y", f64s(y), false), column("z", f64s(z), false)])
}

fn attributes_table(objects: &[Arc<Object>], first: usize) -> Result<Vec<u8>, StoreError> {
    let (mut object, mut name, mut number, mut text, mut flag) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, o) in objects.iter().enumerate() {
        for (key, value) in &o.attributes {
            object.push((first + i) as u32);
            name.push(Some(key));
            let (n, t, f) = match value {
                AttrValue::Number(n) => (Some(*n), None, None),
                AttrValue::Text(t) => (None, Some(t.clone()), None),
                AttrValue::Bool(b) => (None, None, Some(*b)),
            };
            number.push(n);
            text.push(t);
            flag.push(f);
        }
    }
    encode(vec![
        column("object", Arc::new(UInt32Array::from(object)), false),
        column("name", Arc::new(StringArray::from(name)) as ArrayRef, false),
        column("number", f64s_opt(number), true),
        column("text", strs(text), true),
        column("flag", Arc::new(BooleanArray::from(flag)), true),
    ])
}

fn mesh_tables(meshes: &[Arc<TriMesh>]) -> Result<(Vec<u8>, Vec<u8>), StoreError> {
    let axis = |a: usize| f64s(meshes.iter().flat_map(|m| m.vertices.iter().map(move |p| p[a])).collect());
    let corner = |c: usize| Arc::new(UInt32Array::from(meshes.iter().flat_map(|m| m.triangles.iter().map(move |t| t[c])).collect::<Vec<u32>>())) as ArrayRef;
    let vertices = encode(vec![column("x", axis(0), false), column("y", axis(1), false), column("z", axis(2), false)])?;
    let triangles = encode(vec![column("a", corner(0), false), column("b", corner(1), false), column("c", corner(2), false)])?;
    Ok((vertices, triangles))
}

fn f64s(v: Vec<f64>) -> ArrayRef {
    Arc::new(Float64Array::from(v))
}

fn f64s_opt(v: Vec<Option<f64>>) -> ArrayRef {
    Arc::new(Float64Array::from(v))
}

fn u64s(v: Vec<Option<u64>>) -> ArrayRef {
    Arc::new(UInt64Array::from(v))
}

fn strs(v: Vec<Option<String>>) -> ArrayRef {
    Arc::new(StringArray::from(v))
}

fn column(name: &str, array: ArrayRef, nullable: bool) -> (Field, ArrayRef) {
    (Field::new(name, array.data_type().clone(), nullable), array)
}

/// One record batch as Snappy-compressed Parquet in memory.
fn encode(columns: Vec<(Field, ArrayRef)>) -> Result<Vec<u8>, StoreError> {
    let (fields, arrays): (Vec<Field>, Vec<ArrayRef>) = columns.into_iter().unzip();
    let schema = Arc::new(Schema::new(fields));
    let batch = RecordBatch::try_new(schema.clone(), arrays)?;
    let properties = WriterProperties::builder().set_compression(Compression::SNAPPY).build();
    let mut out = Vec::new();
    let mut writer = ArrowWriter::try_new(&mut out, schema, Some(properties))?;
    writer.write(&batch)?;
    writer.close()?;
    Ok(out)
}

/// Runs `f` on each item across the machine's cores, results in the items' order.
pub(crate) fn in_parallel<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut slots: Vec<Option<T>> = items.into_iter().map(Some).collect();
    let chunk = slots.len().div_ceil(threads).max(1);
    let f = &f;
    std::thread::scope(|scope| {
        let handles: Vec<_> = slots.chunks_mut(chunk).map(|part| scope.spawn(move || part.iter_mut().map(|slot| f(slot.take().expect("each item taken once"))).collect::<Vec<R>>())).collect();
        handles.into_iter().flat_map(|h| h.join().expect("an encoding thread panicked")).collect()
    })
}

/// A decoded table: its batches, named for errors.
struct Table {
    entry: String,
    batches: Vec<RecordBatch>,
}

impl Table {
    fn decode(entry: &str, bytes: Vec<u8>) -> Result<Table, StoreError> {
        let reader = ParquetRecordBatchReaderBuilder::try_new(bytes::Bytes::from(bytes))?.with_batch_size(1 << 20).build()?;
        let batches = reader.collect::<Result<Vec<_>, _>>()?;
        Ok(Table { entry: entry.to_string(), batches })
    }

    fn rows(&self) -> usize {
        self.batches.iter().map(|b| b.num_rows()).sum()
    }

    fn arrays<'a, A: Array + 'static>(&'a self, name: &str, data_type: &DataType) -> Result<Vec<&'a A>, StoreError> {
        self.batches
            .iter()
            .map(|b| {
                let array = b.column_by_name(name).ok_or_else(|| StoreError::Format(format!("{}: no column '{name}'", self.entry)))?;
                if array.data_type() != data_type {
                    return Err(StoreError::Format(format!("{}: column '{name}' is {}, expected {data_type}", self.entry, array.data_type())));
                }
                Ok(array.as_any().downcast_ref::<A>().expect("type checked"))
            })
            .collect()
    }

    fn f64s(&self, name: &str) -> Result<Vec<f64>, StoreError> {
        self.complete(name, self.f64s_opt(name)?)
    }

    fn f64s_opt(&self, name: &str) -> Result<Vec<Option<f64>>, StoreError> {
        Ok(self.arrays::<Float64Array>(name, &DataType::Float64)?.into_iter().flat_map(|a| a.iter()).collect())
    }

    fn u32s(&self, name: &str) -> Result<Vec<u32>, StoreError> {
        let values: Vec<Option<u32>> = self.arrays::<UInt32Array>(name, &DataType::UInt32)?.into_iter().flat_map(|a| a.iter()).collect();
        self.complete(name, values)
    }

    fn u64s_opt(&self, name: &str) -> Result<Vec<Option<u64>>, StoreError> {
        Ok(self.arrays::<UInt64Array>(name, &DataType::UInt64)?.into_iter().flat_map(|a| a.iter()).collect())
    }

    fn bools_opt(&self, name: &str) -> Result<Vec<Option<bool>>, StoreError> {
        Ok(self.arrays::<BooleanArray>(name, &DataType::Boolean)?.into_iter().flat_map(|a| a.iter()).collect())
    }

    fn strs_opt(&self, name: &str) -> Result<Vec<Option<String>>, StoreError> {
        Ok(self.arrays::<StringArray>(name, &DataType::Utf8)?.into_iter().flat_map(|a| a.iter().map(|s| s.map(str::to_string))).collect())
    }

    fn strs(&self, name: &str) -> Result<Vec<String>, StoreError> {
        self.complete(name, self.strs_opt(name)?)
    }

    fn complete<T>(&self, name: &str, values: Vec<Option<T>>) -> Result<Vec<T>, StoreError> {
        values.into_iter().collect::<Option<Vec<T>>>().ok_or_else(|| StoreError::Format(format!("{}: an empty value in column '{name}', which must be complete", self.entry)))
    }
}

/// The file's table values, for a step that brings an older file up (decision 0126): read, never rewritten.
struct ValuesIn<'a>(&'a HashMap<String, Table>);

impl TableValues for ValuesIn<'_> {
    fn rows(&self, entry: &str) -> Option<usize> {
        self.0.get(entry).map(Table::rows)
    }

    fn words(&self, entry: &str, column: &str) -> Result<Vec<Option<String>>, String> {
        self.0.get(entry).ok_or_else(|| format!("{entry} is not in the manifest"))?.strs_opt(column).map_err(|e| e.to_string())
    }
}

/// Reads a project from its container: every entry is checked against the manifest's size and checksum before
/// any is used, and nothing is half read.
pub fn read_project(input: &(impl Container + Sync)) -> Result<ReadProject, StoreError> {
    read_through(input, MIGRATIONS, ZDP_VERSION)
}

/// [`read_project`] by a build writing `this_version`, with `steps` to bring an older file up to it.
pub(crate) fn read_through(input: &(impl Container + Sync), steps: &[Migration], this_version: u32) -> Result<ReadProject, StoreError> {
    let start = Instant::now();
    let manifest = checked_manifest(&input.get(MANIFEST)?, this_version)?;
    for (table, version) in &manifest.tables {
        let known = TABLES.iter().find(|(t, _)| t == table).map(|(_, v)| *v);
        if known.is_none_or(|k| *version > k) {
            return Err(StoreError::Format(format!("the {table} table is version {version}, newer than this build reads")));
        }
    }

    let fetched = in_parallel(manifest.entries.iter().collect::<Vec<_>>(), |info| -> Result<(String, Vec<u8>), StoreError> {
        let bytes = input.get(&info.name)?;
        if bytes.len() as u64 != info.bytes || format!("{:016x}", fnv1a(&bytes)) != info.fnv1a {
            return Err(StoreError::Format(format!("{} is not as saved: {} bytes against {}, or its checksum differs", info.name, bytes.len(), info.bytes)));
        }
        Ok((info.name.clone(), bytes))
    });
    let mut entries: HashMap<String, Vec<u8>> = HashMap::new();
    for entry in fetched {
        let (name, bytes) = entry?;
        entries.insert(name, bytes);
    }
    let mut take = |name: &str| entries.remove(name).ok_or_else(|| StoreError::Format(format!("{name} is not in the manifest")));

    let objects = Table::decode(OBJECTS, take(OBJECTS)?)?;
    let rows = objects.rows();
    if rows != manifest.objects {
        return Err(StoreError::Format(format!("{OBJECTS} holds {rows} objects, the manifest {}", manifest.objects)));
    }
    let strings = Table::decode(STRINGS, take(STRINGS)?)?;
    let mut run_log = entries.remove(RUN_LOG).map(|b| String::from_utf8(b).map_err(|_| StoreError::Format(format!("{RUN_LOG} is not text")))).transpose()?;

    // What's left is attribute groups, meshes and grids: decoded across cores.
    let mut rest: Vec<(String, Vec<u8>)> = entries.into_iter().collect();
    rest.sort_by(|a, b| a.0.cmp(&b.0));
    let decoded = in_parallel(rest, |(name, bytes)| Table::decode(&name, bytes).map(|t| (name, t)));
    let mut tables: HashMap<String, Table> = HashMap::new();
    for d in decoded {
        let (name, table) = d?;
        tables.insert(name, table);
    }

    let mut attributes: Vec<Attributes> = vec![Attributes::new(); rows];
    let groups: Vec<(&String, &Table)> = tables.iter().filter(|(n, _)| n.starts_with("attributes/")).collect();
    for group in in_parallel(groups, |(name, table)| attribute_group(name, table, rows)) {
        for (row, values) in group? {
            attributes[row] = values;
        }
    }

    let mut lines: Vec<Vec<[f64; 3]>> = vec![Vec::new(); rows];
    let (owner, x, y, z) = (strings.u32s("object")?, strings.f64s("x")?, strings.f64s("y")?, strings.f64s("z")?);
    for i in 0..owner.len() {
        let row = owner[i] as usize;
        if row >= rows {
            return Err(StoreError::Format(format!("{STRINGS}: row {i} names object {row} of {rows}")));
        }
        lines[row].push([x[i], y[i], z[i]]);
    }

    // Mesh entries as plain arrays, so each object's mesh is a slice of its group.
    let mut mesh_parts: MeshParts = HashMap::new();
    for (name, table) in &tables {
        if let Some(stem) = name.strip_suffix("-vertices.parquet").filter(|_| name.starts_with("meshes/")) {
            let (x, y, z) = (table.f64s("x")?, table.f64s("y")?, table.f64s("z")?);
            mesh_parts.entry(stem.to_string()).or_default().0 = (0..x.len()).map(|i| [x[i], y[i], z[i]]).collect();
        } else if let Some(stem) = name.strip_suffix("-triangles.parquet").filter(|_| name.starts_with("meshes/")) {
            let (a, b, c) = (table.u32s("a")?, table.u32s("b")?, table.u32s("c")?);
            mesh_parts.entry(stem.to_string()).or_default().1 = (0..a.len()).map(|i| [a[i], b[i], c[i]]).collect();
        }
    }

    let (ids, revisions, names, layers, provenance, kinds) =
        (objects.strs("id")?, objects.u32s("revision")?, objects.strs("name")?, objects.strs("layer")?, objects.strs("provenance")?, objects.strs("kind")?);
    let (closed, counts, mesh) = (objects.bools_opt("closed")?, objects.u64s_opt("vertices")?, objects.strs_opt("mesh")?);
    let (vertex_start, vertex_count, triangle_start, triangle_count) =
        (objects.u64s_opt("vertex_start")?, objects.u64s_opt("vertex_count")?, objects.u64s_opt("triangle_start")?, objects.u64s_opt("triangle_count")?);
    let (crossings, grid, mut body) = (objects.strs_opt("crossings")?, objects.strs_opt("grid")?, objects.strs_opt("body")?);
    let (origin_x, origin_y, cell_x, cell_y, cols, grid_rows) =
        (objects.f64s_opt("origin_x")?, objects.f64s_opt("origin_y")?, objects.f64s_opt("cell_x")?, objects.f64s_opt("cell_y")?, objects.u64s_opt("cols")?, objects.u64s_opt("rows")?);

    let mut grids: HashMap<String, Arc<Grid>> = HashMap::new();
    let mut built: Vec<Object> = Vec::with_capacity(rows);
    let id = |row: usize| ObjectId::parse(&ids[row]).ok_or_else(|| StoreError::Format(format!("{OBJECTS}: row {row} has id '{}'", ids[row])));
    let needs = |row: usize, what: &str| StoreError::Format(format!("{OBJECTS}: {} '{}' (row {row}) has no {what}", kinds[row], names[row]));

    // Meshes are checked as they're made (closed and wound for a solid), so they're built across cores. Rows the save
    // pointed at the same mesh (a solid and its copy taken into a table, decision 0110) share one again, built once: as
    // saved, so the next save places them as this file holds them, and a copy costs no memory until it changes.
    let mesh_rows: Vec<usize> = (0..rows).filter(|&r| kinds[r] == "surface" || kinds[r] == "solid").collect();
    let mesh_key = |row: usize| (kinds[row].clone(), mesh[row].clone(), vertex_start[row], vertex_count[row], triangle_start[row], triangle_count[row], crossings[row].clone());
    let mut first_of = HashMap::new();
    for &row in &mesh_rows {
        first_of.entry(mesh_key(row)).or_insert(row);
    }
    let firsts: Vec<usize> = mesh_rows.iter().copied().filter(|&row| first_of.get(&mesh_key(row)) == Some(&row)).collect();
    let made = in_parallel(firsts.clone(), |row| -> Result<Body, StoreError> {
        let stem = mesh[row].as_ref().ok_or_else(|| needs(row, "mesh"))?;
        let (vertices, triangles) = mesh_parts.get(stem).ok_or_else(|| StoreError::Format(format!("{stem} is not in the manifest")))?;
        let (vs, vc, ts, tc) = (
            vertex_start[row].ok_or_else(|| needs(row, "vertex_start"))? as usize,
            vertex_count[row].ok_or_else(|| needs(row, "vertex_count"))? as usize,
            triangle_start[row].ok_or_else(|| needs(row, "triangle_start"))? as usize,
            triangle_count[row].ok_or_else(|| needs(row, "triangle_count"))? as usize,
        );
        if vs + vc > vertices.len() || ts + tc > triangles.len() {
            return Err(StoreError::Format(format!("'{}' reaches past the end of {stem}", names[row])));
        }
        let tris = triangles[ts..ts + tc].to_vec();
        if let Some(t) = tris.iter().find(|t| t.iter().any(|&i| i as usize >= vc)) {
            return Err(StoreError::Format(format!("'{}' in {stem}: triangle {t:?} refers past its {vc} vertices", names[row])));
        }
        let mesh = TriMesh::new(vertices[vs..vs + vc].to_vec(), tris);
        let crossings: Option<Crossings> = crossings[row].as_deref().map(serde_json::from_str).transpose().map_err(|e| StoreError::Format(format!("{OBJECTS}: crossings of '{}': {e}", names[row])))?;
        Ok(if kinds[row] == "surface" {
            let surface = Surface::new(mesh);
            Body::Surface(match crossings {
                Some(c) => surface.with_crossings(c),
                None => surface,
            })
        } else {
            let solid = Solid::new(mesh).map_err(|_| StoreError::Format(format!("solid '{}' in {stem} is not watertight", names[row])))?;
            Body::Solid(match crossings {
                Some(c) => solid.with_crossings(c),
                None => solid,
            })
        })
    });
    let mut by_first: HashMap<usize, Body> = HashMap::with_capacity(firsts.len());
    for (row, body) in firsts.into_iter().zip(made) {
        by_first.insert(row, body?);
    }

    // A file older than this build: its JSON is brought up to this version before any of it is read (decision 0126).
    let mut converted = Vec::new();
    let mut rewritten = false;
    if manifest.version < this_version {
        let values = ValuesIn(&tables);
        let mut stored = Stored::new().with_values(&values).with_run_log(run_log.take());
        // A table goes with its attributes, which a step may read and rewrite (decision 0129: a level's default word
        // was kept in one).
        let mut kept: Vec<(usize, usize)> = Vec::new();
        for row in 0..rows {
            let Some(json) = body[row].take() else { continue };
            let at = if kinds[row] == "table" {
                let held = serde_json::to_string(&attributes[row]).map_err(|e| StoreError::Format(format!("{OBJECTS}: attributes of '{}': {e}", names[row])))?;
                let at = stored.push_with_attributes(&kinds[row], &names[row], json, held);
                // And with which object it is, for a step that finds it in the run log (decision 0129, workstream 4).
                stored.made_by(at, &ids[row], &provenance[row]);
                at
            } else {
                stored.push(&kinds[row], &names[row], json)
            };
            kept.push((row, at));
        }
        converted.extend(migrate(&mut stored, manifest.version, steps).map_err(StoreError::Format)?);
        for (row, at) in kept {
            body[row] = Some(stored.body(at).to_string());
            if let Some(held) = stored.attributes(at).filter(|_| stored.rewritten()) {
                attributes[row] = serde_json::from_str(held).map_err(|e| StoreError::Format(format!("{OBJECTS}: attributes of '{}': {e}", names[row])))?;
            }
        }
        run_log = stored.take_run_log();
        rewritten = stored.rewritten();
    }

    for row in 0..rows {
        let body = match kinds[row].as_str() {
            "string" => {
                let vertices = std::mem::take(&mut lines[row]);
                let expected = counts[row].ok_or_else(|| needs(row, "vertex count"))? as usize;
                if vertices.len() != expected {
                    return Err(StoreError::Format(format!("string '{}' should have {expected} vertices but {STRINGS} holds {}", names[row], vertices.len())));
                }
                Body::String(Polyline { vertices, closed: closed[row].ok_or_else(|| needs(row, "closed"))? })
            }
            "surface" | "solid" => by_first[&first_of[&mesh_key(row)]].clone(),
            "grid" => {
                let entry = grid[row].as_ref().ok_or_else(|| needs(row, "grid entry"))?;
                let shape = (origin_x[row], origin_y[row], cell_x[row], cell_y[row], cols[row], grid_rows[row]);
                let (Some(ox), Some(oy), Some(cx), Some(cy), Some(nc), Some(nr)) = shape else { return Err(needs(row, "lattice")) };
                let grid = match grids.get(entry) {
                    Some(g) => g.clone(),
                    None => {
                        let z = tables.get(entry).ok_or_else(|| StoreError::Format(format!("{entry} is not in the manifest")))?.f64s("z")?;
                        if z.len() != (nc * nr) as usize || cx <= 0.0 || cy <= 0.0 {
                            return Err(StoreError::Format(format!("{entry} does not match its {nc} x {nr} lattice")));
                        }
                        let g = Arc::new(Grid::new([ox, oy], [cx, cy], nc as usize, nr as usize, z));
                        grids.insert(entry.clone(), g.clone());
                        g
                    }
                };
                Body::Grid(grid)
            }
            kind @ ("seam_model" | "face_design" | "workflow" | "parameter_table" | "dataflow" | "table" | "script" | "schedule") => {
                let json = body[row].as_deref().ok_or_else(|| needs(row, "body"))?;
                let bad = |e: serde_json::Error| StoreError::Format(format!("{OBJECTS}: {kind} '{}': {e}", names[row]));
                match kind {
                    "seam_model" => Body::SeamModel(Arc::new(serde_json::from_str::<SeamModel>(json).map_err(bad)?)),
                    "face_design" => Body::FaceDesign(Arc::new(serde_json::from_str::<FaceDesign>(json).map_err(bad)?)),
                    "parameter_table" => Body::ParameterTable(Arc::new(serde_json::from_str::<ParameterTable>(json).map_err(bad)?)),
                    "dataflow" => Body::Dataflow(Arc::new(serde_json::from_str::<Dataflow>(json).map_err(bad)?)),
                    "script" => Body::Script(Arc::new(serde_json::from_str::<zd_core::Script>(json).map_err(bad)?)),
                    "schedule" => Body::Schedule(Arc::new(serde_json::from_str::<zd_core::Schedule>(json).map_err(bad)?)),
                    "table" => {
                        let at: TableAt = serde_json::from_str(json).map_err(bad)?;
                        let columns = if at.columns.is_empty() {
                            Vec::new()
                        } else {
                        let values = tables.get(&at.entry).ok_or_else(|| StoreError::Format(format!("{} is not in the manifest", at.entry)))?;
                        let columns = at
                            .columns
                            .iter()
                            .map(|h| {
                                let values = if h.text { ColumnValues::Text(values.strs_opt(&h.name)?) } else { ColumnValues::Number(values.f64s_opt(&h.name)?) };
                                Ok(TableColumn { name: h.name.clone(), unit: h.unit.clone(), rule: h.rule.clone(), basis: h.basis, kind: h.kind, values })
                            })
                            .collect::<Result<Vec<_>, StoreError>>()?;
                        if columns.first().is_some_and(|c: &TableColumn| c.values.len() != values.rows()) {
                            return Err(StoreError::Format(format!("{}: its columns don't hold its {} rows", at.entry, values.rows())));
                        }
                        columns
                        };
                        let moves = if at.moves.is_empty() {
                            Vec::new()
                        } else {
                            let kept = tables.get(&at.moves).ok_or_else(|| StoreError::Format(format!("{} is not in the manifest", at.moves)))?;
                            let columns = zd_core::MOVE_COLUMNS
                                .iter()
                                .map(|&name| {
                                    let values = if matches!(name, "bcm" | "tonnes" | "line") { ColumnValues::Number(kept.f64s_opt(name)?) } else { ColumnValues::Text(kept.strs_opt(name)?) };
                                    Ok(TableColumn::new(name, "", values))
                                })
                                .collect::<Result<Vec<_>, StoreError>>()?;
                            zd_core::moves_of(&ResultsTable { columns, ..ResultsTable::default() })
                        };
                        let table = ResultsTable { columns, calculated: at.calculated, inputs: at.inputs, steps: at.steps, objects: at.objects, levels: at.levels, fraction_sets: at.fraction_sets, ranges: at.ranges, views: at.views, charts: at.charts, checks: at.checks, moves, ends: at.ends, only_added_to: at.only_added_to };
                        Body::Table(Arc::new(table))
                    }
                    _ => Body::Workflow(Arc::new(serde_json::from_str::<Workflow>(json).map_err(bad)?)),
                }
            }
            other => return Err(StoreError::Format(format!("{OBJECTS}: '{}' is of a kind this build doesn't know: {other}", names[row]))),
        };
        let parse_layer = LayerId::parse(&layers[row]).ok_or_else(|| needs(row, "layer id"))?;
        let parse_run = RunId::parse(&provenance[row]).ok_or_else(|| needs(row, "provenance"))?;
        built.push(Object {
            id: id(row)?,
            revision: revisions[row],
            name: names[row].clone(),
            layer: parse_layer,
            provenance: parse_run,
            attributes: std::mem::take(&mut attributes[row]),
            body,
        });
    }
    // One list of steps a table (decision 0115, 5c-1): built-in steps the starter steps replace, and add-ons, folded in
    // as the file is read, at the same revisions.
    converted.extend(zd_core::starter_steps::one_list_on_open(&mut built));
    let project = Project::from_saved(manifest.layers, built).map_err(StoreError::Project)?.with_hidden(manifest.hidden).with_display(manifest.display);
    Ok(ReadProject { project, run_log, links: manifest.links, ms: start.elapsed().as_secs_f64() * 1e3, converted, version: manifest.version, rewritten })
}

/// One attribute group's objects and their attributes, read straight from the table's arrays: each name is looked
/// up once a group (names held once, stage 3), and an object's rows, written in name order, become its attributes.
fn attribute_group(name: &str, table: &Table, rows: usize) -> Result<Vec<(usize, Attributes)>, StoreError> {
    let objects = table.arrays::<UInt32Array>("object", &DataType::UInt32)?;
    let names = table.arrays::<StringArray>("name", &DataType::Utf8)?;
    let numbers = table.arrays::<Float64Array>("number", &DataType::Float64)?;
    let texts = table.arrays::<StringArray>("text", &DataType::Utf8)?;
    let flags = table.arrays::<BooleanArray>("flag", &DataType::Boolean)?;
    let mut interned: HashMap<&str, &'static str> = HashMap::new();
    let mut out: Vec<(usize, Attributes)> = Vec::new();
    let mut current: Option<(usize, Vec<(&'static str, AttrValue)>)> = None;
    let mut index = 0;
    for b in 0..objects.len() {
        let (object, names, numbers, texts, flags) = (objects[b], names[b], numbers[b], texts[b], flags[b]);
        for i in 0..object.len() {
            let at = index;
            index += 1;
            if object.is_null(i) || names.is_null(i) {
                return Err(StoreError::Format(format!("{name}: row {at} has no object or no name")));
            }
            let row = object.value(i) as usize;
            if row >= rows {
                return Err(StoreError::Format(format!("{name}: row {at} names object {row} of {rows}")));
            }
            let value = match (numbers.is_valid(i), texts.is_valid(i), flags.is_valid(i)) {
                (true, false, false) => AttrValue::Number(numbers.value(i)),
                (false, true, false) => AttrValue::Text(texts.value(i).to_string()),
                (false, false, true) => AttrValue::Bool(flags.value(i)),
                _ => return Err(StoreError::Format(format!("{name}: row {at} holds no value, or more than one"))),
            };
            let key = names.value(i);
            let key = *interned.entry(key).or_insert_with(|| zd_core::intern(key));
            match &mut current {
                Some((r, entries)) if *r == row => entries.push((key, value)),
                _ => {
                    if let Some((r, entries)) = current.replace((row, vec![(key, value)])) {
                        out.push((r, Attributes::from_iter(entries)));
                    }
                }
            }
        }
    }
    if let Some((r, entries)) = current {
        out.push((r, Attributes::from_iter(entries)));
    }
    Ok(out)
}

/// Where two projects differ in anything a save keeps, one line each; empty when they're the same. Coordinates,
/// numbers and grid nodes are compared bit for bit, nulls included.
/// Whether two results columns are the same, bit for bit.
fn same_column(a: &TableColumn, b: &TableColumn) -> bool {
    a.name == b.name
        && a.unit == b.unit
        && a.rule == b.rule
        && a.basis == b.basis
        && a.kind == b.kind
        && match (&a.values, &b.values) {
            (ColumnValues::Number(p), ColumnValues::Number(q)) => p.iter().map(|v| v.map(f64::to_bits)).eq(q.iter().map(|v| v.map(f64::to_bits))),
            (ColumnValues::Text(p), ColumnValues::Text(q)) => p == q,
            _ => false,
        }
}

pub fn project_differences(a: &Project, b: &Project) -> Vec<String> {
    let mut out = Vec::new();
    if a.layers() != b.layers() {
        out.push("layers differ".to_string());
    }
    let (oa, ob): (Vec<_>, Vec<_>) = (a.objects().collect(), b.objects().collect());
    if oa.len() != ob.len() {
        out.push(format!("{} objects against {}", oa.len(), ob.len()));
    }
    let bits = |p: &[[f64; 3]]| p.iter().flat_map(|v| v.map(f64::to_bits)).collect::<Vec<u64>>();
    let same_attr = |x: &Attributes, y: &Attributes| {
        x.len() == y.len()
            && x.iter().zip(y).all(|((kx, vx), (ky, vy))| {
                kx == ky
                    && match (vx, vy) {
                        (AttrValue::Number(p), AttrValue::Number(q)) => p.to_bits() == q.to_bits(),
                        _ => vx == vy,
                    }
            })
    };
    for (x, y) in oa.iter().zip(&ob) {
        let say = |what: &str| format!("'{}' ({}): {what}", x.name, x.id);
        if (x.id, x.revision, &x.name, x.layer, x.provenance) != (y.id, y.revision, &y.name, y.layer, y.provenance) {
            out.push(say("id, revision, name, layer or provenance differ"));
        }
        if !same_attr(&x.attributes, &y.attributes) {
            out.push(say("attributes differ"));
        }
        if a.is_hidden(x.id) != b.is_hidden(y.id) {
            out.push(say("hidden in one only"));
        }
        let same_mesh = |p: &TriMesh, q: &TriMesh| bits(&p.vertices) == bits(&q.vertices) && p.triangles == q.triangles;
        let same = match (&x.body, &y.body) {
            (Body::String(p), Body::String(q)) => p.closed == q.closed && bits(&p.vertices) == bits(&q.vertices),
            (Body::Surface(p), Body::Surface(q)) => same_mesh(p.mesh(), q.mesh()) && p.validity() == q.validity() && p.crossings() == q.crossings(),
            (Body::Solid(p), Body::Solid(q)) => same_mesh(p.mesh(), q.mesh()) && p.validity() == q.validity() && p.crossings() == q.crossings(),
            (Body::Grid(p), Body::Grid(q)) => {
                (p.origin.map(f64::to_bits), p.cell_size.map(f64::to_bits), p.cols, p.rows) == (q.origin.map(f64::to_bits), q.cell_size.map(f64::to_bits), q.cols, q.rows)
                    && p.z.iter().map(|v| v.to_bits()).eq(q.z.iter().map(|v| v.to_bits()))
            }
            (Body::SeamModel(p), Body::SeamModel(q)) => p == q,
            (Body::FaceDesign(p), Body::FaceDesign(q)) => p == q,
            (Body::Workflow(p), Body::Workflow(q)) => p == q,
            (Body::ParameterTable(p), Body::ParameterTable(q)) => p == q,
            (Body::Dataflow(p), Body::Dataflow(q)) => p == q,
            (Body::Table(p), Body::Table(q)) => p.columns.len() == q.columns.len() && p.columns.iter().zip(&q.columns).all(|(a, b)| same_column(a, b)) && p.calculated == q.calculated && p.inputs == q.inputs && p.steps == q.steps && p.objects == q.objects,
            (Body::Script(p), Body::Script(q)) => p == q,
            (Body::Schedule(p), Body::Schedule(q)) => p == q,
            _ => false,
        };
        if !same {
            out.push(say("body differs"));
        }
    }
    if saved_display(a) != saved_display(b) {
        out.push("looks differ".to_string());
    }
    out
}

/// Entries held in memory by name: what a `.zdp` file holds once read.
#[derive(Default)]
pub struct MemoryContainer {
    entries: HashMap<String, Vec<u8>>,
}

impl Container for MemoryContainer {
    fn put(&mut self, name: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.entries.insert(name.to_string(), bytes.to_vec());
        Ok(())
    }

    fn get(&self, name: &str) -> Result<Vec<u8>, StoreError> {
        self.entries.get(name).cloned().ok_or_else(|| StoreError::Format(format!("{name} is missing from the file")))
    }
}

/// Writes the entries as one zip at `path`: to a file beside it first, flushed to disk, then swapped in, so a
/// crash or a dropped connection mid-save leaves the last save whole. Parquet goes in as it is, JSON deflated; every
/// entry carries the same fixed time, so the same entries make the same file.
fn write_zip(path: &Path, entries: &[Encoded]) -> Result<u64, StoreError> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let beside = path.with_file_name(format!("{name}.saving"));
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    let written = (|| -> Result<u64, StoreError> {
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::with_capacity(1 << 20, File::create(&beside)?));
        for e in entries {
            let method = if e.name.ends_with(".json") { zip::CompressionMethod::Deflated } else { zip::CompressionMethod::Stored };
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(method)
                .last_modified_time(zip::DateTime::default())
                .large_file(e.bytes.len() as u64 >= u64::from(u32::MAX));
            zip.start_file(e.name.as_str(), options).map_err(zip_error)?;
            zip.write_all(&e.bytes)?;
        }
        let file = zip.finish().map_err(zip_error)?.into_inner().map_err(|e| StoreError::Io(e.into_error()))?;
        file.sync_all()?;
        Ok(file.metadata()?.len())
    })();
    match written {
        Ok(bytes) => {
            std::fs::rename(&beside, path)?;
            Ok(bytes)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&beside);
            Err(e)
        }
    }
}

/// Every entry of a `.zdp` file, read whole into memory.
fn read_zip(path: &Path) -> Result<MemoryContainer, StoreError> {
    let bytes = std::fs::read(path)?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes.as_slice())).map_err(|e| StoreError::Format(format!("{}: not a project file ({e})", path.display())))?;
    let mut entries = HashMap::with_capacity(zip.len());
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(zip_error)?;
        let name = entry.name().map_err(zip_error)?.into_owned();
        let mut data = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut data).map_err(|e| StoreError::Format(format!("{name}: {e}")))?;
        entries.insert(name, data);
    }
    Ok(MemoryContainer { entries })
}

fn zip_error(e: zip::result::ZipError) -> StoreError {
    StoreError::Format(format!("zip: {e}"))
}

/// Who has a project file open, as its lock note beside it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockInfo {
    pub user: String,
    pub machine: String,
    pub pid: u32,
    pub since_unix_ms: u64,
}

impl LockInfo {
    fn ours() -> LockInfo {
        let var = |names: &[&str]| names.iter().find_map(|n| std::env::var(n).ok()).unwrap_or_else(|| "unknown".into());
        LockInfo {
            user: var(&["USERNAME", "USER"]),
            machine: var(&["COMPUTERNAME", "HOSTNAME"]),
            pid: std::process::id(),
            since_unix_ms: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
        }
    }

    /// The same person on the same machine: a lock of theirs left by a crash, or by another window, is theirs to take.
    fn same_person(&self, other: &LockInfo) -> bool {
        self.user.eq_ignore_ascii_case(&other.user) && self.machine.eq_ignore_ascii_case(&other.machine)
    }

    /// "Tim on PIT-PC since 11 Nov 2026 08:53 UTC".
    pub fn describe(&self) -> String {
        format!("{} on {} since {}", self.user, self.machine, utc_time(self.since_unix_ms))
    }
}

/// A Unix time in milliseconds as "11 Nov 2026 08:53 UTC".
fn utc_time(unix_ms: u64) -> String {
    let secs = unix_ms / 1000;
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{day} {} {year} {:02}:{:02} UTC", MONTHS[(month - 1) as usize], rest / 3_600, rest % 3_600 / 60)
}

fn lock_path(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!("{name}.lock"))
}

fn read_lock(path: &Path) -> Option<LockInfo> {
    serde_json::from_slice(&std::fs::read(lock_path(path)).ok()?).ok()
}

/// What a save did.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedFile {
    pub path: PathBuf,
    /// Nothing had changed since the last save, so nothing was written.
    pub unchanged: bool,
    pub entries: usize,
    /// Entries encoded this time; the rest were kept from the last save.
    pub encoded: usize,
    /// The file's size.
    pub bytes: u64,
    pub ms: f64,
}

/// A `.zdp` project file, what this session last saved to it, and its lock note. A lock someone else holds is
/// reported on open and refuses a save; ours is taken on open or the first save, and removed when the store goes.
pub struct ZdpStore {
    path: PathBuf,
    cache: EncodeCache,
    /// The content key of what's in the file, when this session read or wrote it.
    saved: Option<u64>,
    /// Ours, once taken.
    lock: Option<LockInfo>,
}

impl ZdpStore {
    /// A store that will save to `path`. Nothing is written until the first save.
    pub fn create(path: impl Into<PathBuf>) -> ZdpStore {
        ZdpStore { path: path.into(), cache: EncodeCache::default(), saved: None, lock: None }
    }

    /// Reads a project file, and takes its lock unless someone else holds it.
    pub fn open(path: impl Into<PathBuf>) -> Result<(ZdpStore, ReadProject), StoreError> {
        ZdpStore::open_through(path, MIGRATIONS, ZDP_VERSION)
    }

    /// [`ZdpStore::open`] by a build writing `this_version`, with `steps` to bring an older file up to it.
    pub(crate) fn open_through(path: impl Into<PathBuf>, steps: &[Migration], this_version: u32) -> Result<(ZdpStore, ReadProject), StoreError> {
        let path = path.into();
        let container = read_zip(&path)?;
        let read = read_through(&container, steps, this_version)?;
        let mut store = ZdpStore::create(path);
        // What was read is what's saved: the cache is filled from the file's own entries when its tables are this
        // build's and nothing in it was rewritten as it was read, else by encoding them, so the first save encodes
        // only what changes. An older file that reads as it is has the entries this build would write.
        let manifest = checked_manifest(&container.get(MANIFEST)?, this_version)?;
        let current = !read.rewritten && manifest.tables == TABLES.iter().map(|(t, v)| (t.to_string(), *v)).collect::<BTreeMap<_, _>>();
        let snapshot = Snapshot::of(&read.project);
        let content = if current {
            let checksums: HashMap<String, u64> = manifest.entries.iter().filter_map(|e| u64::from_str_radix(&e.fnv1a, 16).ok().map(|f| (e.name.clone(), f))).collect();
            prime_cache(&snapshot, &container, &checksums, &mut store.cache)?
        } else {
            encode_tables(&snapshot, &mut store.cache)?.content
        };
        // Keyed by the links the file holds: a file that has moved since saves its new ways to the grids. A file
        // rewritten as it was read is not what's in memory, so the next save writes it, at this build's version.
        store.saved = (!read.rewritten).then(|| with_links(content, &manifest.links));
        store.take_lock()?;
        Ok((store, read))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Who else has the file open, when someone does.
    pub fn locked_by(&self) -> Option<LockInfo> {
        match (&self.lock, read_lock(&self.path)) {
            (None, Some(theirs)) if !theirs.same_person(&LockInfo::ours()) => Some(theirs),
            _ => None,
        }
    }

    /// Takes the lock note unless someone else holds it.
    fn take_lock(&mut self) -> Result<(), StoreError> {
        if self.lock.is_some() || self.locked_by().is_some() {
            return Ok(());
        }
        let ours = LockInfo::ours();
        std::fs::write(lock_path(&self.path), serde_json::to_vec_pretty(&ours).map_err(|e| StoreError::Format(e.to_string()))?)?;
        self.lock = Some(ours);
        Ok(())
    }

    /// Saves the snapshot and run log. Nothing is written when neither has changed since this store last read or
    /// wrote the file (`log_changed` says whether the log has). A file someone else has open is refused.
    pub fn save(&mut self, snapshot: &Snapshot, run_log: &str, log_changed: bool) -> Result<SavedFile, StoreError> {
        let start = Instant::now();
        if let Some(theirs) = self.locked_by() {
            return Err(StoreError::Locked(format!(
                "{} has {} open: save it as another file, or if they have closed it, delete {}",
                theirs.describe(),
                self.path.display(),
                lock_path(&self.path).display()
            )));
        }
        let tables = encode_tables(snapshot, &mut self.cache)?;
        let links = folder_links(snapshot, &self.path);
        let (content, encoded) = (with_links(tables.content, &links), tables.encoded);
        if !log_changed && self.saved == Some(content) && self.path.is_file() {
            let bytes = std::fs::metadata(&self.path)?.len();
            let ms = start.elapsed().as_secs_f64() * 1e3;
            return Ok(SavedFile { path: self.path.clone(), unchanged: true, entries: tables.entries.len() + 2, encoded, bytes, ms });
        }
        let entries = finish_entries(tables, run_log, links)?;
        let bytes = write_zip(&self.path, &entries)?;
        self.saved = Some(content);
        self.take_lock()?;
        Ok(SavedFile { path: self.path.clone(), unchanged: false, entries: entries.len(), encoded, bytes, ms: start.elapsed().as_secs_f64() * 1e3 })
    }
}

impl Drop for ZdpStore {
    /// Removes our lock note, if it's still ours.
    fn drop(&mut self) {
        if let Some(ours) = &self.lock
            && read_lock(&self.path).as_ref() == Some(ours)
        {
            let _ = std::fs::remove_file(lock_path(&self.path));
        }
    }
}

#[cfg(test)]
mod version_tests;
