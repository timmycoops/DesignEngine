use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Attributes, Body, Change, CrossingCheck, Crossings, ObjectId, ObjectKind, Solid, TriMesh};
use zd_geom::{
    COINCIDENT, CloseLog, CutResult, DesignIndex, RepairLog, Separation, UnionLog, close_solid, closed_as_written, cut_solid_by_indexed_surface, cut_solid_by_surface, cut_solid_by_whole_surface, find_solid_crossings, repair_mesh, self_union,
    separate_touching_edges, split_patches, triangulate_grid,
};

use std::borrow::Cow;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use zd_io::{MeshFile, MeshSelection, SurfaceImport, find_mesh_files, read_surface};

use super::blocks::ADDS_UP;
use super::exchange::describe_dxf_faces;
use super::in_parallel_watched;
use super::surface::{MeshParams, check_crossings, check_solid_crossings, default_tolerance, describe, describe_repair, describe_vulcan, mesh_params, mm, site};
use crate::{Code, Command, CommandError, CommandSpec, Field, FieldType, Inputs, Note, Outcome, Severity};

/// `solid.from_mesh`: a solid from vertices and triangles given inline; refused unless watertight
/// and free of crossings by the solid rules (decisions 0010, 0014).
pub struct SolidFromMesh;

impl Command for SolidFromMesh {
    type Params = MeshParams;
    const NAME: &'static str = "solid.from_mesh";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "New solid from inline vertices and triangles",
            inputs: vec![],
            params: mesh_params("Name of the new solid"),
            outputs: vec![Field::object("solid", ObjectKind::Solid, "The new solid")],
        }
    }

    fn run(&self, _inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let solid = Solid::new(p.mesh()?).map_err(CommandError::NotWatertight)?;
        // Every other way in winds a solid to face out (an import's repair, a cut, a mirror); here the triangles are as
        // written, and inside out they'd give a volume below zero to everything that reads it.
        if solid.volume() <= 0.0 {
            return Err(CommandError::Invalid(format!(
                "'{}' is wound inside out or encloses nothing (volume {:.3} m³): give each triangle counter-clockwise seen from outside",
                p.name,
                solid.volume()
            )));
        }
        let (crossings, checked) = check_solid_crossings(solid.mesh(), p.tolerance);
        refuse_crossings("solid", &p.name, &crossings)?;
        let solid = solid.with_crossings(crossings);
        let flags = describe(&solid.validity(), solid.mesh());
        let volume = format!("volume {:.3} m3", solid.volume());
        Ok(Outcome::new(vec![Change::Create {
            name: p.name.clone(),
            layer: p.layer.clone(),
            attributes: Attributes::new(),
            body: Body::Solid(solid),
        }])
        .message(flags)
        .message(checked)
        .message(volume))
    }
}

/// `solid.import`: a solid from a closed triangulation in a Vulcan `.00t` or DXF file, through the
/// repair step and the crossing check (decision 0010). One file makes one solid, so it compares
/// by name and volume with the file it came from (decision 0018). Edges where closed pieces, or two
/// parts of one, touch are taken apart (vertices copied, no coordinate moved), and the pieces stay
/// in the one solid. With `repair`, it first closes the mesh (decision 0013): fins
/// off, cracks joined, holes filled up to `fill_limit` of the surface, and a surface that crosses
/// itself reduced to the solid it encloses, each noted on the solid. Crossings are found by the
/// solid rules (decision 0014): a knife edge or a hairline gap is thin, reported and kept.
/// Refused if any piece is open or the mesh crosses itself; the run record says why.
pub struct ImportSolid;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportSolidParams {
    pub path: String,
    pub layer: String,
    /// Defaults to the file name without its extension.
    #[serde(default)]
    pub name: Option<String>,
    /// The most a weld may move a corner (m): each mesh is welded only as far as it needs to be a solid
    /// (decision 0052). Crossings by less than it are not counted.
    #[serde(default = "default_tolerance")]
    pub weld_tolerance: f64,
    /// Close the mesh first: fins off, cracks joined, holes filled (decision 0013). Off by default.
    #[serde(default)]
    pub repair: bool,
    /// With `repair`: the most hole area to fill, as a share of the solid's surface (0.1 = 10 %).
    #[serde(default = "default_fill_limit")]
    pub fill_limit: f64,
}

pub(crate) fn default_fill_limit() -> f64 {
    0.10
}

impl Command for ImportSolid {
    type Params = ImportSolidParams;
    const NAME: &'static str = "solid.import";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Import a solid from a Vulcan triangulation or DXF",
            inputs: vec![],
            params: vec![
                Field::new("path", FieldType::Path, ".00t or .dxf holding one closed triangulation"),
                Field::new("layer", FieldType::Layer, "Layer for the solid"),
                Field::new("name", FieldType::Text, "Optional; the file name by default"),
                Field::new("weld_tolerance", FieldType::Number { unit: "m" }, "The most a corner may move to close a solid; each is welded only as far as it needs. 1 mm by default"),
                Field::new("repair", FieldType::Bool, "Close the mesh first: fins off, cracks joined, holes filled; off by default"),
                Field::new("fill_limit", FieldType::Number { unit: "share" }, "With repair: the most hole area to fill, as a share of the surface; 0.1 by default"),
            ],
            outputs: vec![Field::object("solid", ObjectKind::Solid, "The imported solid")],
        }
    }

    fn run(&self, _inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let cleaning = Cleaning { weld_tolerance: p.weld_tolerance, repair: p.repair, fill_limit: p.fill_limit }.checked()?;
        let path = Path::new(&p.path);
        let read = read_surface(path).map_err(|e| CommandError::Io(format!("{}: {e}", p.path)))?;
        let name = p.name.clone().unwrap_or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "solid".into()));
        let ImportedSolid { solid, attributes, messages, .. } = solid_from_file(read, &p.path, &name, cleaning)?;
        let volume = format!("volume {:.3} m3", solid.volume());
        let mut outcome = Outcome::new(vec![Change::Create { name, layer: p.layer.clone(), attributes, body: Body::Solid(solid) }]);
        outcome.said(messages);
        Ok(outcome.message(volume))
    }
}

/// `solid.import_many`: one solid per file from any mix of files, folders and zips, in one run
/// across the machine's cores, so a pit's tens of thousands of solids are one step to import and
/// one to undo (decision 0019). Each file goes through the steps of `solid.import`. A refused file
/// makes no solid and is named with why, so one bad file does not lose the rest.
pub struct ImportSolids;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportSolidsParams {
    /// Files, folders (with their subfolders) and zips.
    pub paths: Vec<String>,
    pub layer: String,
    /// The most a weld may move a corner (m): each mesh is welded only as far as it needs to be a solid
    /// (decision 0052). Crossings by less than it are not counted.
    #[serde(default = "default_tolerance")]
    pub weld_tolerance: f64,
    /// Close each mesh first: fins off, cracks joined, holes filled (decision 0013). Off by default.
    #[serde(default)]
    pub repair: bool,
    /// With `repair`: the most hole area to fill, as a share of a solid's surface (0.1 = 10 %).
    #[serde(default = "default_fill_limit")]
    pub fill_limit: f64,
}

impl Command for ImportSolids {
    type Params = ImportSolidsParams;
    const NAME: &'static str = "solid.import_many";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Import solids from files, folders and zips in one run",
            inputs: vec![],
            params: vec![
                Field::new("paths", FieldType::Paths, "Files, folders and zips holding .00t or .dxf files, one closed triangulation to a file"),
                Field::new("layer", FieldType::Layer, "Layer for the solids"),
                Field::new("weld_tolerance", FieldType::Number { unit: "m" }, "The most a corner may move to close a solid; each is welded only as far as it needs. 1 mm by default"),
                Field::new("repair", FieldType::Bool, "Close each mesh first: fins off, cracks joined, holes filled; off by default"),
                Field::new("fill_limit", FieldType::Number { unit: "share" }, "With repair: the most hole area to fill, as a share of a solid's surface; 0.1 by default"),
            ],
            outputs: vec![Field::new("solids", FieldType::Objects, "One solid per file; a refused file makes none")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let cleaning = Cleaning { weld_tolerance: p.weld_tolerance, repair: p.repair, fill_limit: p.fill_limit }.checked()?;
        if p.paths.is_empty() {
            return Err(CommandError::Invalid("no files, folders or zips given".into()));
        }
        let start = Instant::now();
        let paths: Vec<PathBuf> = p.paths.iter().map(PathBuf::from).collect();
        let selection = find_mesh_files(&paths).map_err(|e| CommandError::Io(e.to_string()))?;
        if selection.files.is_empty() {
            return Err(CommandError::Invalid(format!("no .00t or .dxf files in {}", p.paths.join(", "))));
        }
        let found = describe_selection(&selection);
        let results = in_parallel_watched(inputs, "files", &selection.files, |file| import_mesh_file(file, cleaning))?;

        let few = selection.files.len() <= LINES_PER_SOLID_UP_TO;
        let mut tally = ImportTally::default();
        let (mut changes, mut lines, mut refused) = (Vec::new(), Vec::new(), Vec::new());
        for (file, result) in selection.files.iter().zip(results) {
            match result {
                Ok(imported) => {
                    tally.add(&imported);
                    if few {
                        lines.extend(imported.messages.iter().map(|m| format!("{}: {m}", file.name)));
                    }
                    changes.push(Change::Create { name: file.name.clone(), layer: p.layer.clone(), attributes: imported.attributes, body: Body::Solid(imported.solid) });
                }
                Err(why) => refused.push(format!("{}: {why}", file.place)),
            }
        }
        let mut names = HashSet::new();
        let repeated = selection.files.iter().filter(|f| !names.insert(f.name.as_str())).count();

        let mut outcome = Outcome::new(changes).message(found);
        outcome.said(lines);
        outcome = outcome.message(tally.describe(cleaning.weld_tolerance, start.elapsed().as_secs_f64() * 1e3));
        if repeated > 0 {
            outcome = outcome.message(format!("{repeated} files share a name with another file: their solids share it too"));
        }
        if !refused.is_empty() {
            outcome.warned(Code::ImportRefused, [format!("{} files refused, nothing saved for them:", refused.len())]);
            outcome.warned(Code::ImportRefused, refused);
        }
        Ok(outcome)
    }
}

/// The attribute an import puts on a closed mesh it kept as a surface, saying why it isn't a solid
/// (decision 0040); `solid.repair` takes it off what it fixes.
pub(crate) const NOT_A_SOLID: &str = "not_a_solid";

/// The attribute on a solid whose corners a weld moved: the weld it took, mm (decision 0052).
pub(crate) const WELD_MM: &str = "weld_mm";

/// A solid agrees with another package's own volume of it to within this share.
pub(crate) const VOLUME_AGREES: f64 = 1e-6;

/// The attributes holding another package's own volume of a mesh, to check a repaired solid against.
const SOURCE_VOLUMES: [(&str, &str); 2] = [("spry_volume_m3", "Spry"), ("deswik_volume_m3", "Deswik")];

/// `solid.repair`: closed surfaces made solids by the repair of decision 0013 (fins off, cracks
/// joined, holes filled up to `fill_limit`, crossings and edges of three faces rebuilt by the union
/// and checked along rays), each fixed one replacing its surface in the one run, with its name,
/// layer and attributes (decision 0040). One that still can't be a solid stays a surface, its
/// `not_a_solid` saying why now. Undo brings the surfaces back.
pub struct RepairSolids;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepairSolidsParams {
    pub surfaces: Vec<ObjectId>,
    /// The most a weld may move a corner (m): each mesh is welded only as far as it needs to be a solid
    /// (decision 0052). Crossings by less than it are not counted.
    #[serde(default = "default_tolerance")]
    pub weld_tolerance: f64,
    /// The most hole area to fill, as a share of a solid's surface (0.1 = 10 %).
    #[serde(default = "default_fill_limit")]
    pub fill_limit: f64,
}

impl Command for RepairSolids {
    type Params = RepairSolidsParams;
    const NAME: &'static str = "solid.repair";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make closed surfaces solids by repair, each fixed one replacing its surface",
            inputs: vec![Field::new("surfaces", FieldType::Objects, "Closed surfaces, such as those an import kept as not a solid")],
            params: vec![
                Field::new("weld_tolerance", FieldType::Number { unit: "m" }, "The most a corner may move to close a solid; each is welded only as far as it needs. 1 mm by default"),
                Field::new("fill_limit", FieldType::Number { unit: "share" }, "The most hole area to fill, as a share of the surface; 0.1 by default"),
            ],
            outputs: vec![Field::new("solids", FieldType::Objects, "One solid for each surface fixed")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let cleaning = Cleaning { weld_tolerance: p.weld_tolerance, repair: true, fill_limit: p.fill_limit }.checked()?;
        let mut seen = HashSet::new();
        let ids: Vec<ObjectId> = p.surfaces.iter().copied().filter(|id| seen.insert(*id)).collect();
        if ids.is_empty() {
            return Err(CommandError::Invalid("no surfaces given".into()));
        }
        let surfaces = ids.iter().map(|&id| inputs.surface(id)).collect::<Result<Vec<_>, _>>()?;
        let start = Instant::now();
        let results = in_parallel_watched(inputs, "surfaces", &surfaces, |(object, surface)| repair_surface(surface.mesh(), &object.name, cleaning))?;
        let ms = start.elapsed().as_secs_f64() * 1e3;

        let mut tally = ImportTally::default();
        let (mut changes, mut still, mut differ) = (Vec::new(), Vec::new(), Vec::new());
        let mut change_m3 = 0.0;
        for ((object, _), result) in surfaces.iter().zip(results) {
            match result {
                Ok(imported) => {
                    tally.add(&imported);
                    if let Some(AttrValue::Number(change)) = imported.attributes.get("repair_volume_change_m3") {
                        change_m3 += change;
                    }
                    let ours = imported.solid.volume();
                    for (key, source) in SOURCE_VOLUMES {
                        if let Some(&AttrValue::Number(theirs)) = object.attributes.get(key)
                            && (ours - theirs).abs() > VOLUME_AGREES * theirs.abs()
                        {
                            differ.push((object.name.clone(), source, ours, theirs));
                        }
                    }
                    let mut attributes = object.attributes.clone();
                    attributes.remove(NOT_A_SOLID);
                    attributes.extend(imported.attributes);
                    changes.push(Change::Delete { id: object.id, base: object.revision });
                    changes.push(Change::Create { name: object.name.clone(), layer: inputs.layer_name(object), attributes, body: Body::Solid(imported.solid) });
                }
                Err(why) => {
                    still.push(format!("{}: {why}", object.name));
                    let why = AttrValue::Text(why);
                    if object.attributes.get(NOT_A_SOLID) != Some(&why) {
                        let mut attributes = object.attributes.clone();
                        attributes.insert(NOT_A_SOLID.into(), why);
                        changes.push(Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: Some(attributes), body: None });
                    }
                }
            }
        }
        if tally.solids == 0 {
            let first = still.iter().take(LINES_PER_SOLID_UP_TO).cloned().collect::<Vec<_>>().join("; ");
            return Err(CommandError::Invalid(format!("none of the {} surfaces could be made a solid by repair: {first}", surfaces.len())));
        }

        let mut outcome = Outcome::new(changes).message(format!(
            "{} of {} surfaces made solids by repair, each replacing its surface; {change_m3:+.3} m3 changed by the union where it ran",
            tally.solids,
            surfaces.len()
        ));
        outcome = outcome.message(tally.describe(cleaning.weld_tolerance, ms));
        if !differ.is_empty() {
            differ.sort_by(|a, b| (b.2 - b.3).abs().total_cmp(&(a.2 - a.3).abs()));
            outcome.warned(Code::ImportVolumeDiffers, [format!("{} repaired solids differ from the source's own volume by more than a millionth, the largest first:", differ.len())]);
            outcome.warned(Code::ImportVolumeDiffers, differ.iter().take(LINES_PER_SOLID_UP_TO).map(|(name, source, ours, theirs)| {
                format!("{name}: {ours:.3} m3 here, {theirs:.3} m3 in {source} ({:+.4} %)", 100.0 * (ours - theirs) / theirs)
            }));
        }
        if !still.is_empty() {
            outcome.warned(Code::SolidNotASolid, [format!("{} still not solids, kept as surfaces with why on each:", still.len())]);
            outcome.warned(Code::SolidNotASolid, still.into_iter().take(LINES_PER_SOLID_UP_TO));
        }
        Ok(outcome)
    }
}

/// A surface's mesh as a solid by repair. A panic in the geometry is this surface's refusal, not the run's.
fn repair_surface(mesh: &TriMesh, name: &str, cleaning: Cleaning) -> Result<ImportedSolid, String> {
    let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let read = format!("surface: {} vertices, {} triangles", mesh.vertices.len(), mesh.triangle_count());
        match weld_as_needed(mesh, &read, name, name, cleaning, true) {
            Welded::Solid(solid) => Ok(solid),
            Welded::AtCeiling(_, _, Some(refused)) if !cleaning.repair => Err(refused.to_string()),
            Welded::AtCeiling(welded, log, _) => solid_from_welded(welded, log, read, name, name, cleaning).map_err(|e| e.to_string()),
        }
    }));
    attempt.unwrap_or_else(|_| Err("the repair stopped on an error in the geometry".into()))
}

/// The welds tried in turn below the ceiling, m: corners as written, then a micrometre and up by tens (decision 0052).
const WELD_STEPS: [f64; 4] = [0.0, 1e-6, 1e-5, 1e-4];

/// A mesh on its way to a solid, welded only as far as it needs (decision 0052).
pub(crate) enum Welded {
    /// A solid as read, at the least weld that makes it one.
    Solid(ImportedSolid),
    /// No weld under the ceiling makes it a solid as read: the mesh welded at the ceiling, to go on as before. With
    /// it, why it was refused as read, where the ceiling joins no more corners than were joined as written: the mesh
    /// is the one already tried, so it needn't be tried as read again.
    AtCeiling(TriMesh, RepairLog, Option<CommandError>),
}

/// A solid's detail can be finer than the weld: a weld of 1 mm collapses it and opens a mesh that was closed as
/// written. So the mesh is taken with its corners as written if that makes a solid, then at each finer weld in turn,
/// and only then at the ceiling, `cleaning.weld_tolerance`, where it goes on to repair if asked. Crossings are still
/// judged at the ceiling. A weld that joins no more corners than the one before it is passed over.
///
/// `between`: try the welds between corners as written and the ceiling. Left out for a mesh that isn't held as a
/// solid where it came from (a Deswik drawing's open topography of millions of triangles), which is tried as written
/// and then at the ceiling only, so it costs one quick weld more than it did.
pub(crate) fn weld_as_needed(mesh: &TriMesh, read_log: &str, place: &str, name: &str, cleaning: Cleaning, between: bool) -> Welded {
    let ceiling = cleaning.weld_tolerance;
    let as_read = Cleaning { repair: false, ..cleaning };
    let solid_at = |welded: TriMesh, log: RepairLog| -> Option<Result<ImportedSolid, CommandError>> {
        (!welded.triangles.is_empty() && welded.validity().boundary_edges == 0).then(|| solid_from_welded(welded, log, read_log.to_string(), place, name, as_read))
    };
    // Corners joined by the last weld tried, and why the mesh as written was refused as a solid, if it was.
    let (mut joined, mut refused) = (None, None);
    // Corners as written, where a quick look says that could be closed at all.
    if ceiling > 0.0 && closed_as_written(mesh) {
        let (welded, log) = repair_mesh(mesh, 0.0);
        joined = Some(log.vertices_welded);
        match solid_at(welded, log) {
            Some(Ok(solid)) => return Welded::Solid(solid),
            Some(Err(why)) => refused = Some(why),
            None => {}
        }
    }
    // Nothing between the corners as written and the ceiling to try, if the ceiling joins no more of them.
    let (at_ceiling, ceiling_log) = repair_mesh(mesh, ceiling);
    if joined == Some(ceiling_log.vertices_welded) {
        return Welded::AtCeiling(at_ceiling, ceiling_log, refused);
    }
    if between {
        for step in WELD_STEPS.into_iter().filter(|step| *step > 0.0 && *step < ceiling) {
            let (welded, log) = repair_mesh(mesh, step);
            if joined == Some(log.vertices_welded) {
                continue;
            }
            joined = Some(log.vertices_welded);
            if let Some(Ok(solid)) = solid_at(welded, log) {
                return Welded::Solid(solid);
            }
        }
    }
    Welded::AtCeiling(at_ceiling, ceiling_log, None)
}

/// How a file's mesh is cleaned on its way to a solid.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cleaning {
    pub(crate) weld_tolerance: f64,
    pub(crate) repair: bool,
    pub(crate) fill_limit: f64,
}

impl Cleaning {
    pub(crate) fn checked(self) -> Result<Self, CommandError> {
        if !(self.weld_tolerance.is_finite() && self.weld_tolerance >= 0.0) {
            return Err(CommandError::Invalid(format!("tolerance {} must be zero or more", self.weld_tolerance)));
        }
        if !(self.fill_limit.is_finite() && (0.0..=1.0).contains(&self.fill_limit)) {
            return Err(CommandError::Invalid(format!("fill limit {} must be a share between 0 and 1", self.fill_limit)));
        }
        Ok(self)
    }
}

/// A solid made from one file, with what was done to it on the way.
pub(crate) struct ImportedSolid {
    pub(crate) solid: Solid,
    pub(crate) attributes: Attributes,
    /// The run record's lines for this file.
    pub(crate) messages: Vec<String>,
    log: RepairLog,
    taken_apart: bool,
}

/// One file of a selection as a solid. A panic in the geometry is this file's refusal, not the run's.
fn import_mesh_file(file: &MeshFile, cleaning: Cleaning) -> Result<ImportedSolid, String> {
    let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let read = file.read().map_err(|e| e.to_string())?;
        solid_from_file(read, &file.place, &file.name, cleaning).map_err(|e| e.to_string())
    }));
    attempt.unwrap_or_else(|_| Err("the import stopped on an error in the geometry".into()))
}

/// Where a selection's files came from, in one line.
fn describe_selection(selection: &MeshSelection) -> String {
    let count = |n: usize, what: &str| match n {
        0 => None,
        1 => Some(format!("1 {what}")),
        n => Some(format!("{n} {what}s")),
    };
    let from = [count(selection.zips, "zip"), count(selection.folders, "folder")].into_iter().flatten().collect::<Vec<_>>();
    let from = if from.is_empty() { "the files picked".to_string() } else { from.join(" and ") };
    let left = match selection.left_out {
        0 => String::new(),
        n => format!("; {n} other files left out"),
    };
    format!("{} .00t and DXF files from {from}{left}", selection.files.len())
}

/// What a run of many imports did, summed.
#[derive(Default)]
pub(crate) struct ImportTally {
    pub(crate) solids: usize,
    /// Solids whose corners no weld moved, and the rest by the weld each took (micrometres).
    as_written: usize,
    by_weld: std::collections::BTreeMap<u64, usize>,
    triangles: usize,
    volume: f64,
    thin: usize,
    repaired: usize,
    taken_apart: usize,
    vertices_welded: usize,
    largest_move: f64,
    triangles_dropped: usize,
    vertices_dropped: usize,
    triangles_flipped: usize,
    cavities: usize,
}

impl ImportTally {
    pub(crate) fn add(&mut self, imported: &ImportedSolid) {
        let log = &imported.log;
        self.solids += 1;
        if log.largest_move > 0.0 {
            *self.by_weld.entry((log.tolerance * 1e6).round() as u64).or_default() += 1;
        } else {
            self.as_written += 1;
        }
        self.triangles += imported.solid.mesh().triangle_count();
        self.volume += imported.solid.volume();
        self.thin += imported.solid.crossings().map_or(0, |c| c.thin);
        self.repaired += usize::from(imported.attributes.contains_key("repair"));
        self.taken_apart += usize::from(imported.taken_apart);
        self.vertices_welded += log.vertices_welded;
        self.largest_move = self.largest_move.max(log.largest_move);
        self.triangles_dropped += log.collapsed_dropped + log.degenerate_dropped + log.duplicates_dropped;
        self.vertices_dropped += log.unused_dropped;
        self.triangles_flipped += log.orient.triangles_flipped;
        self.cavities += log.orient.cavities;
    }

    pub(crate) fn describe(&self, tolerance: f64, ms: f64) -> String {
        let mut parts = vec![format!("{} solids imported, {} triangles, {:.3} m3 in all, {ms:.0} ms", self.solids, self.triangles, self.volume)];
        let welds: Vec<String> = self.by_weld.iter().map(|(um, n)| format!("{n} at {}", mm(*um as f64 * 1e-6))).collect();
        parts.push(format!(
            "each welded only as far as it needs, up to {}: {} with no corner moved{}{}",
            mm(tolerance),
            self.as_written,
            if welds.is_empty() { "" } else { ", " },
            welds.join(", ")
        ));
        parts.push(format!(
            "{} vertices welded (largest move {}), {} triangles and {} unused vertices dropped, {} triangles flipped",
            self.vertices_welded,
            mm(self.largest_move),
            self.triangles_dropped,
            self.vertices_dropped,
            self.triangles_flipped
        ));
        if self.cavities > 0 {
            parts.push(format!("{} closed patches inside others wound to face in, as cavities", self.cavities));
        }
        if self.repaired > 0 {
            parts.push(format!("{} closed by repair, each noted on the solid", self.repaired));
        }
        if self.taken_apart > 0 {
            parts.push(format!("{} with touching pieces taken apart, no coordinate moved", self.taken_apart));
        }
        parts.push(format!("none crosses itself ({} thin pairs, kept)", self.thin));
        parts.join("; ")
    }
}

/// A file's mesh as a solid: repaired, closed if asked, checked by the solid rules. `place` says
/// where the file is, `name` what to call the solid.
fn solid_from_file(read: SurfaceImport, place: &str, name: &str, cleaning: Cleaning) -> Result<ImportedSolid, CommandError> {
    let (read, read_log) = match read {
        SurfaceImport::Vulcan(vulcan) => {
            let line = describe_vulcan(&vulcan);
            (vulcan.mesh, line)
        }
        SurfaceImport::Triangulation(dxf) => {
            let line = describe_dxf_faces(&dxf);
            (dxf.mesh, line)
        }
        SurfaceImport::Grid(_) | SurfaceImport::VulcanGrid(_) => {
            return Err(CommandError::Invalid(format!("{place} is a grid: import it as a surface")));
        }
    };
    match weld_as_needed(&read, &read_log, place, name, cleaning, true) {
        Welded::Solid(solid) => Ok(solid),
        Welded::AtCeiling(_, _, Some(refused)) if !cleaning.repair => Err(refused),
        Welded::AtCeiling(welded, log, _) => solid_from_welded(welded, log, read_log, place, name, cleaning),
    }
}

/// A mesh through the repair step's weld (`log` says what it did) as a solid: closed if asked,
/// checked by the solid rules. `read_log` says what the reader did.
pub(crate) fn solid_from_welded(welded: TriMesh, log: RepairLog, read_log: String, place: &str, name: &str, cleaning: Cleaning) -> Result<ImportedSolid, CommandError> {
    let Cleaning { weld_tolerance, repair, fill_limit } = cleaning;
    let mut attributes = Attributes::new();
    // What the weld moved is said on the solid: none of this on one taken as written.
    if log.largest_move > 0.0 {
        attributes.insert(WELD_MM.into(), AttrValue::Number(log.tolerance * 1e3));
    }
    if welded.triangles.is_empty() {
        return Err(CommandError::Invalid(format!("{place} holds no triangles ({read_log})")));
    }
    let (mesh, mut messages, mut crossings) = if repair {
        let (closed, close) = close_solid(&welded, weld_tolerance);
        let share = if close.surface_area > 0.0 { close.filled_area() / close.surface_area } else { 0.0 };
        if share > fill_limit {
            let (at, area) = close.filled.iter().copied().fold(([0.0; 3], 0.0), |big, f| if f.1 > big.1 { f } else { big });
            return Err(CommandError::Invalid(format!(
                "'{name}' has holes of {:.1} m² in all, {:.1} % of its surface, over the {:.0} % limit; the largest is {area:.1} m² at {}: fix it at source, or import it with a higher fill_limit",
                close.filled_area(),
                100.0 * share,
                100.0 * fill_limit,
                site(&at)
            )));
        }
        let (mut crossings, mut checked) = check_solid_crossings(&closed, weld_tolerance);
        let mut summary = describe_close(&close);
        let mut closed = closed;
        // Crossings: the surface of the solid it encloses (slice B). So too for a mesh closed but
        // tangled, with edges of three or more faces that are not closed pieces touching; if the
        // union cannot rebuild it, it is refused below as not closed.
        let shape = closed.validity();
        let tangled = crossings.pairs == 0 && !shape.is_watertight() && shape.boundary_edges == 0 && closed_pieces(&closed).is_none();
        if crossings.pairs > 0 || tangled {
            let resolved = match resolve_crossings(&closed, weld_tolerance) {
                Ok(resolved) => Some(resolved),
                Err(_) if tangled => None,
                Err(why) => {
                    return Err(CommandError::Invalid(format!(
                        "the solid '{name}' crosses itself ({} pairs of triangles) and the crossings could not be resolved: {why}",
                        crossings.pairs
                    )));
                }
            };
            if let Some((union, done, cut)) = resolved {
                let what = if tangled {
                    format!("{} edges of three or more faces rebuilt by the union", shape.non_manifold_edges)
                } else {
                    format!("{} crossings resolved", done.pairs)
                };
                let resolved = describe_union(&what, &done, &cut);
                summary = if summary == "nothing to do" { resolved } else { format!("{summary}; {resolved}") };
                attributes.insert("repair_volume_change_m3".into(), AttrValue::Number(done.volume_after - done.volume_before));
                closed = union;
                (crossings, checked) = check_solid_crossings(&closed, weld_tolerance);
            }
        }
        if close.sheets.len() + close.fin_triangles + close.cracks_joined + close.filled.len() > 0 || attributes.contains_key("repair_volume_change_m3") {
            attributes.insert("repair".into(), AttrValue::Text(summary.clone()));
            if !close.filled.is_empty() {
                attributes.insert("repair_filled_m2".into(), AttrValue::Number(close.filled_area()));
            }
        }
        let messages = vec![read_log, describe_repair(&log, &closed), format!("closing: {summary}"), checked];
        (closed, messages, crossings)
    } else {
        let repair = describe_repair(&log, &welded);
        let (crossings, checked) = check_solid_crossings(&welded, weld_tolerance);
        (welded, vec![read_log, repair, checked], crossings)
    };
    let validity = mesh.validity();
    let taken_apart = !validity.is_watertight();
    // Closed pieces meeting along edges of three or more faces come apart, within the one solid.
    let mesh = if validity.is_watertight() {
        mesh
    } else {
        let Some((pieces, separation)) = closed_pieces(&mesh) else {
            let hint = match first_open_edge(&mesh) {
                Some(at) => format!(
                    "; the first open edge is at {}: if it is a surface, import it with surface.import, and if it is a solid, it has gaps to fix at source",
                    site(&at)
                ),
                None => String::new(),
            };
            return Err(CommandError::Invalid(format!(
                "'{name}' is not a closed solid after repair: {} boundary, {} non-manifold and {} inconsistently wound edges{hint} ({})",
                validity.boundary_edges,
                validity.non_manifold_edges,
                validity.inconsistent_edges,
                messages[1]
            )));
        };
        let outcome = if pieces.len() == 1 { "one piece touching itself, imported whole".to_string() } else { format!("{} closed pieces, kept as one solid", pieces.len()) };
        let split = match separation.edges_split {
            0 => String::new(),
            n => format!(", {n} split on one side at a vertex added at their midpoint"),
        };
        messages.push(format!(
            "{} edges where closed pieces touch taken apart ({} vertices copied{split}, no coordinate moved): {outcome}",
            separation.edges, separation.vertex_copies
        ));
        // Faces that shared an edge no longer do, so the solid is searched as it will be saved.
        let whole = joined(pieces);
        let (found, checked) = check_solid_crossings(&whole, weld_tolerance);
        messages.push(format!("kept as one, {checked}"));
        crossings = found;
        if crossings.pairs > 0 && repair {
            // From the faces as they met: taken apart, the union cannot see where pieces join.
            let (union, done, cut) = resolve_crossings(&mesh, weld_tolerance).map_err(|why| {
                CommandError::Invalid(format!("the pieces of '{name}' cross each other ({} pairs of triangles) and the crossings could not be resolved: {why}", crossings.pairs))
            })?;
            let line = describe_union(&format!("{} crossings between its pieces resolved", done.pairs), &done, &cut);
            let repair = match attributes.get("repair") {
                Some(AttrValue::Text(before)) => format!("{before}; {line}"),
                _ => line.clone(),
            };
            attributes.insert("repair".into(), AttrValue::Text(repair));
            attributes.insert("repair_volume_change_m3".into(), AttrValue::Number(done.volume_after - done.volume_before));
            messages.push(format!("closing: {line}"));
            let (found, checked) = check_solid_crossings(&union, weld_tolerance);
            messages.push(checked);
            crossings = found;
            union
        } else {
            whole
        }
    };
    refuse_crossings("solid", name, &crossings)?;
    let solid = Solid::new(mesh).map_err(CommandError::NotWatertight)?.with_crossings(crossings);
    messages.push(describe(&solid.validity(), solid.mesh()));
    Ok(ImportedSolid { solid, attributes, messages, log, taken_apart })
}

/// What the union did, in one line.
fn describe_union(what: &str, done: &UnionLog, cut: &str) -> String {
    format!(
        "{what}, {cut} ({} triangles cut, {} of {} regions kept; volume {:.3} m3 as read, {:.3} m3 enclosed, {:+.3} m3)",
        done.triangles_cut,
        done.regions_kept,
        done.regions,
        done.volume_before,
        done.volume_after,
        done.volume_after - done.volume_before
    )
}

/// Pieces as one mesh, each with its own vertices.
fn joined(pieces: Vec<TriMesh>) -> TriMesh {
    let mut whole = TriMesh::default();
    for piece in pieces {
        let offset = whole.vertices.len() as u32;
        whole.vertices.extend(piece.vertices);
        whole.triangles.extend(piece.triangles.iter().map(|t| t.map(|i| i + offset)));
    }
    whole
}

/// A mesh made of closed pieces meeting along edges of three or more faces (or one piece touching
/// itself), taken apart there (vertices copied, no coordinate moved): one mesh per piece, or `None`
/// if it is not that. The caller joins them again; splitting is what proves each piece closed.
fn closed_pieces(mesh: &TriMesh) -> Option<(Vec<TriMesh>, Separation)> {
    if mesh.validity().boundary_edges > 0 {
        return None;
    }
    let (apart, separation) = separate_touching_edges(mesh);
    if separation.edges == 0 {
        return None;
    }
    let pieces = split_patches(&apart);
    (!pieces.is_empty() && pieces.iter().all(|piece| piece.validity().is_watertight())).then_some((pieces, separation))
}

/// What closing did, in one line.
fn describe_close(close: &CloseLog) -> String {
    let mut parts = Vec::new();
    if let Some(&(at, area)) = close.sheets.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
        parts.push(format!(
            "{} hanging sheets taken off ({:.1} m², no volume; the largest {area:.1} m² at {})",
            close.sheets.len(),
            close.sheet_area(),
            site(&at)
        ));
    }
    if close.fin_triangles > 0 {
        parts.push(format!("{} fin triangles taken off", close.fin_triangles));
    }
    if close.cracks_joined > 0 {
        parts.push(format!("{} cracks joined", close.cracks_joined));
    }
    if !close.filled.is_empty() {
        let share = if close.surface_area > 0.0 { 100.0 * close.filled_area() / close.surface_area } else { 0.0 };
        parts.push(format!("{} holes filled ({:.1} m², {share:.1} % of the surface)", close.filled.len(), close.filled_area()));
    }
    if close.triangles_turned > 0 && !close.filled.is_empty() {
        parts.push(format!("{} triangles turned to face out once closed", close.triangles_turned));
    }
    if let Some(first) = close.unfillable.first() {
        parts.push(format!("{} holes could not be filled (their edge folds over itself), the first at {}", close.unfillable.len(), site(first)));
    }
    if parts.is_empty() { "nothing to do".to_string() } else { parts.join("; ") }
}

/// The middle of the first edge only one triangle has, in triangle order.
pub(crate) fn first_open_edge(mesh: &TriMesh) -> Option<[f64; 3]> {
    let mut faces: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *faces.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    mesh.triangles.iter().flat_map(|t| (0..3).map(move |k| (t[k], t[(k + 1) % 3]))).find(|&(a, b)| faces[&(a.min(b), a.max(b))] == 1).map(|(a, b)| {
        let (p, q) = (mesh.vertices[a as usize], mesh.vertices[b as usize]);
        [0, 1, 2].map(|i| 0.5 * (p[i] + q[i]))
    })
}

/// Every solid a run makes, checked by the solid rules before anything is saved (decision 0015).
/// One already searched by them (an import, a mesh given inline) is taken as it is; any other (a
/// cut's parts) is searched now and keeps the result. A solid that would cross itself stops the run,
/// so none is ever saved. Watertightness needs no check here: a `Solid` cannot be made otherwise.
pub(crate) fn check_solids_made(changes: &mut [Change], notes: &mut Vec<Note>) -> Result<(), CommandError> {
    let start = std::time::Instant::now();
    let (mut searched, mut thin, mut triangles) = (0, 0, 0);
    let mut made = PiecesMade::default();
    for change in changes.iter_mut() {
        let (name, body) = match change {
            Change::Create { name, body, .. } => (Some(name.as_str()), Some(body)),
            Change::Revise { name, body, .. } => (name.as_deref(), body.as_mut()),
            _ => continue,
        };
        let Some(Body::Solid(solid)) = body else { continue };
        made.add(name, solid);
        if solid.crossings().is_some_and(|c| matches!(c.check, CrossingCheck::SolidSearch { .. })) {
            continue;
        }
        let crossings = find_solid_crossings(solid.mesh(), default_tolerance());
        if let Some(first) = crossings.at.first() {
            return Err(CommandError::Geometry(format!(
                "{} would cross itself ({} pairs of triangles, the first at {}): no solid that crosses itself is saved",
                name.map_or("a revised solid".to_string(), |n| format!("'{n}'")),
                crossings.pairs,
                site(first)
            )));
        }
        searched += 1;
        thin += crossings.thin;
        triangles += solid.mesh().triangle_count();
        *solid = solid.clone().with_crossings(crossings);
    }
    notes.extend(made.notes());
    if searched > 0 {
        let thin = if thin > 0 { format!(" ({thin} thin pairs, kept)") } else { String::new() };
        notes.push(Note::info(format!(
            "{searched} solids made, checked by the solid rules: none crosses itself{thin} ({triangles} triangles, {:.0} ms)",
            start.elapsed().as_secs_f64() * 1e3
        )));
    }
    Ok(())
}

/// A volume that may be next to nothing, in words.
fn small_volume(m3: f64) -> String {
    if m3 < 0.001 { "under 0.001 m3".to_string() } else { format!("{m3:.3} m3") }
}

/// What the solids a run made are made of, summed: said only where some are in several pieces or hold cavities.
#[derive(Default)]
struct PiecesMade {
    solids: usize,
    in_pieces: usize,
    pieces: usize,
    /// The smallest piece of a solid in several pieces (m³), and that solid.
    smallest: Option<(f64, String)>,
    with_cavities: usize,
    cavities: usize,
    cavity_volume: f64,
}

impl PiecesMade {
    fn add(&mut self, name: Option<&str>, solid: &Solid) {
        let p = solid.pieces();
        self.solids += 1;
        if p.pieces > 1 {
            self.in_pieces += 1;
            self.pieces += p.pieces;
            if self.smallest.as_ref().is_none_or(|(least, _)| p.smallest_piece < *least) {
                self.smallest = Some((p.smallest_piece, name.unwrap_or("a revised solid").to_string()));
            }
        }
        if p.cavities > 0 {
            self.with_cavities += 1;
            self.cavities += p.cavities;
            self.cavity_volume += p.cavity_volume;
        }
    }

    fn notes(&self) -> Vec<Note> {
        let mut lines = Vec::new();
        if let Some((least, name)) = &self.smallest {
            let text = if self.solids == 1 {
                format!("'{name}' is in {} pieces; the smallest is {}", self.pieces, small_volume(*least))
            } else {
                format!(
                    "{} of the {} solids made are in several pieces, {} pieces in all; the smallest piece is {}, in '{name}'",
                    self.in_pieces,
                    self.solids,
                    self.pieces,
                    small_volume(*least)
                )
            };
            lines.push(Note::warning(Code::SolidInPieces, text).measured(*least, "m3"));
        }
        if self.with_cavities > 0 {
            let text = if self.solids == 1 {
                format!("it holds {} cavities, {:.3} m3 taken out of its volume", self.cavities, self.cavity_volume)
            } else {
                format!("{} of the {} solids made hold cavities, {} in all, {:.3} m3 taken out of their volume", self.with_cavities, self.solids, self.cavities, self.cavity_volume)
            };
            lines.push(Note::new(Severity::Info, Some(Code::SolidCavities), text).measured(self.cavity_volume, "m3"));
        }
        lines
    }
}

/// The self-union of a closed mesh that crosses itself, cut along every crossing however shallow
/// (decision 0014); if that fails, cut only where they cross by more than `tolerance`, as slice B
/// was first built. The result must have no crossing left by the solid rules. Returns how it was
/// cut, for the run record, or why neither way worked (the first's reason).
fn resolve_crossings(mesh: &TriMesh, tolerance: f64) -> Result<(TriMesh, UnionLog, String), String> {
    let mut first_failure = None;
    for (cut, how) in [(COINCIDENT, "cut along every crossing".to_string()), (tolerance, format!("cut where they cross by more than {}", mm(tolerance)))] {
        let why = match self_union(mesh, cut) {
            Ok((union, done)) => match find_solid_crossings(&union, tolerance).pairs {
                0 => return Ok((union, done, how)),
                left => format!("it still crosses itself after the cut ({left} pairs)"),
            },
            Err(why) => why,
        };
        first_failure.get_or_insert(why);
    }
    Err(first_failure.unwrap_or_default())
}

/// A warning where a cut's parts don't add back to their solid: below + above more than a millionth of its volume
/// ([`ADDS_UP`], as benches and blocks are held to) from it. Within that it's rounding, and nothing is said.
fn cut_volume_differs(name: &str, input: f64, below: f64, above: f64) -> Option<Note> {
    let difference = below + above - input;
    (difference.abs() > ADDS_UP * input.abs()).then(|| {
        let text = format!("'{name}': below and above come to {difference:+.3} m³ against its {input:.3} m³");
        Note::warning(Code::CutVolumeDiffers, text).measured(difference, "m3")
    })
}

/// Refuses a mesh that crosses itself: crossings are fixed at source, never here.
fn refuse_crossings(what: &str, name: &str, crossings: &Crossings) -> Result<(), CommandError> {
    let (Some(first), CrossingCheck::Search { tolerance } | CrossingCheck::SolidSearch { tolerance }) = (crossings.at.first(), crossings.check) else {
        return Ok(());
    };
    Err(CommandError::Invalid(format!(
        "the {what} '{name}' crosses itself: {} pairs of triangles by more than {}, the first at {}; fix it at source",
        crossings.pairs,
        mm(tolerance),
        site(first)
    )))
}

/// A cut's input: its saved crossing check, or a search now if it has none. A solid's must be by
/// the solid rules: one saved before decision 0014 is searched again.
pub(super) fn checked_input(what: &str, name: &str, saved: Option<&Crossings>, mesh: &TriMesh, solid: bool, notes: &mut Vec<Note>) -> Result<(), CommandError> {
    let current = saved.filter(|c| !solid || matches!(c.check, CrossingCheck::SolidSearch { .. }));
    let found = match current {
        Some(crossings) => crossings.clone(),
        None => {
            let check = if solid { check_solid_crossings } else { check_crossings };
            let (crossings, line) = check(mesh, default_tolerance());
            notes.push(Note::info(format!("{what} '{name}' {line}")));
            crossings
        }
    };
    refuse_crossings(what, name, &found)
}

/// `solid.cut_by_surface`: cuts one solid or many by a surface, a grid or a level, keeping the parts
/// below, above or both as new solids (engine rule 5; decision 0016). The inputs are left as they
/// are. Each part keeps its solid's attributes, with the side it lies on and what cut it. A surface
/// or solid crossing itself is refused, and one never checked is checked first (decision 0010); a
/// part that would cross itself leaves its solid uncut, said so, so a batch is not lost to one solid.
pub struct CutBySurface;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutBySurfaceParams {
    /// One solid to cut, or give `solids`.
    #[serde(default)]
    pub solid: Option<ObjectId>,
    /// Solids to cut, each on its own.
    #[serde(default)]
    pub solids: Vec<ObjectId>,
    /// The cutting surface or grid; or give `rl`.
    #[serde(default)]
    pub surface: Option<ObjectId>,
    /// A level to cut at (m); or give `surface`.
    #[serde(default)]
    pub rl: Option<f64>,
    #[serde(default)]
    pub keep: KeepParam,
    /// Layer for the new solids.
    pub layer: String,
    /// For one solid: default "<solid> below <surface>".
    #[serde(default)]
    pub below_name: Option<String>,
    /// For one solid: default "<solid> above <surface>".
    #[serde(default)]
    pub above_name: Option<String>,
}

/// Which parts a cut keeps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeepParam {
    Below,
    Above,
    #[default]
    Both,
}

impl KeepParam {
    fn keeps(self, side: &str) -> bool {
        matches!((self, side), (KeepParam::Both, _) | (KeepParam::Below, "below") | (KeepParam::Above, "above"))
    }
}

/// More solids than this and the run record sums the cut up instead of a line per solid.
const LINES_PER_SOLID_UP_TO: usize = 10;

impl Command for CutBySurface {
    type Params = CutBySurfaceParams;
    const NAME: &'static str = "solid.cut_by_surface";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Cut solids by a surface, a grid or a level, keeping the parts below, above or both",
            inputs: vec![
                Field::object("solid", ObjectKind::Solid, "The solid to cut (or give solids)"),
                Field::new("solids", FieldType::Objects, "Solids to cut, each on its own"),
                Field::new("surface", FieldType::Objects, "The cutting surface or grid (or give rl)"),
            ],
            params: vec![
                Field::new("rl", FieldType::Number { unit: "m" }, "A level to cut at, instead of a surface"),
                Field::new("keep", FieldType::Text, "below, above or both (the default)"),
                Field::new("layer", FieldType::Layer, "Layer for the new solids"),
                Field::new("below_name", FieldType::Text, "For one solid: optional name for the part below"),
                Field::new("above_name", FieldType::Text, "For one solid: optional name for the part above"),
            ],
            outputs: vec![Field::new("parts", FieldType::Objects, "The parts kept, below then above for each solid; a side with nothing on it is left out")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let ids: Vec<ObjectId> = p.solid.into_iter().chain(p.solids.iter().copied()).collect();
        if ids.is_empty() {
            return Err(CommandError::Invalid("give the solid (or solids) to cut".into()));
        }
        if let Some(twice) = ids.iter().enumerate().find_map(|(i, id)| ids[..i].contains(id).then_some(id)) {
            return Err(CommandError::Invalid(format!("solid {twice} is given twice")));
        }
        if ids.len() > 1 && (p.below_name.is_some() || p.above_name.is_some()) {
            return Err(CommandError::Invalid("below_name and above_name name one solid's parts; with several, each part is named after its solid".into()));
        }
        let solids = ids.iter().map(|&id| inputs.solid(id)).collect::<Result<Vec<_>, _>>()?;
        // Solids never checked for crossings are checked first, across the cores, watched (decision 0060); what each
        // says, and the first refusal, in the solids' order.
        let checked = in_parallel_watched(inputs, "solids checked", &solids, |(object, solid)| {
            let mut notes = Vec::new();
            checked_input("solid", &object.name, solid.crossings(), solid.mesh(), true, &mut notes).map(|()| notes)
        })?;
        let mut checks = Vec::new();
        for notes in checked {
            checks.extend(notes?);
        }
        // The cutter: a surface or a grid's triangulation (engine rule 6), the same for every solid,
        // or a level, made as a flat surface over each solid.
        let (by, design): (String, Option<Cow<'_, TriMesh>>) = match (p.surface, p.rl) {
            (Some(id), None) => {
                let object = inputs.object(id)?;
                match &object.body {
                    Body::Surface(surface) => {
                        checked_input("surface", &object.name, surface.crossings(), surface.mesh(), false, &mut checks)?;
                        (object.name.clone(), Some(Cow::Borrowed(surface.mesh())))
                    }
                    Body::Grid(grid) => (object.name.clone(), Some(Cow::Owned(triangulate_grid(grid)))),
                    other => return Err(CommandError::WrongKind { id, expected: ObjectKind::Surface, found: other.kind() }),
                }
            }
            (None, Some(rl)) if rl.is_finite() => (format!("RL {rl:.3}"), None),
            (None, Some(rl)) => return Err(CommandError::Invalid(format!("RL {rl} is not a number"))),
            _ => return Err(CommandError::Invalid("give a surface (or grid) to cut by, or an rl, not both".into())),
        };

        let start = std::time::Instant::now();
        // The design's triangles found by place once for the run, not looked through for every solid (decision 0056).
        let index = design.as_deref().map(DesignIndex::new).transpose().map_err(|e| CommandError::Geometry(e.to_string()))?;
        // Each solid cut, and its parts checked and made solids, on the core that cut it.
        let cuts = in_parallel_watched(inputs, "solids", &solids, |(_, solid)| {
            let cut = match (&index, p.rl) {
                (Some(index), _) => cut_solid_by_indexed_surface(solid.mesh(), index),
                (None, Some(rl)) => cut_solid_by_surface(solid.mesh(), &level_over(solid.mesh(), rl)),
                (None, None) => unreachable!("a cut has a surface or a level"),
            }?;
            let checked = checked_parts(&cut, p.keep);
            // Manifold's tolerance scales with what it is given: where a part of the cut made with
            // the surface near the solid fails its check, the cut is made again with all of it.
            if let (Err(_), Some(design)) = (&checked, &design)
                && let Ok(whole) = cut_solid_by_whole_surface(solid.mesh(), design)
            {
                let again = checked_parts(&whole, p.keep);
                if again.is_ok() {
                    return Ok(CutParts::new(whole, again, true));
                }
            }
            Ok(CutParts::new(cut, checked, false))
        })?;
        let cut_ms = start.elapsed().as_secs_f64() * 1e3;

        let few = solids.len() <= LINES_PER_SOLID_UP_TO;
        let mut outcome = Outcome { notes: checks, ..Outcome::default() };
        let (mut kept, mut volume_kept, mut wholly, mut thin) = ([0usize; 2], [0.0f64; 2], [0usize; 2], 0usize);
        // The largest difference between a solid and its parts, with the solid and its volume.
        let mut worst: (f64, &str, f64) = (0.0, "", 0.0);
        let (mut uncovered, mut uncut, mut recut) = (Vec::new(), Vec::new(), 0usize);
        let (mut tiny, mut tiny_solids) = (zd_geom::TinyEdges::default(), 0usize);
        for ((object, solid), cut) in solids.iter().zip(cuts) {
            // One solid that can't be cut doesn't lose the rest of a batch.
            let cut: Result<CutParts, zd_geom::GeomError> = cut;
            let CutParts { cut, checked, again, solids: made, triangles: out } = match cut {
                Ok(parts) => parts,
                Err(e) if solids.len() > 1 => {
                    uncut.push(format!("'{}' ({e})", object.name));
                    continue;
                }
                Err(e) => return Err(CommandError::Geometry(format!("'{}': {e}", object.name))),
            };
            recut += usize::from(again);
            let whose = if solids.len() > 1 { format!("'{}': ", object.name) } else { String::new() };
            if few {
                let t = cut.timings;
                outcome = outcome
                    .message(format!(
                        "{whose}{} + {} triangles in, {} below + {} above out, {:.0} ms (close {:.0}, to Manifold {:.0}, boolean {:.0}, from Manifold {:.0}); cap {:?}",
                        solid.mesh().triangle_count(),
                        design.as_ref().map_or(2, |d| d.triangle_count()),
                        out[0],
                        out[1],
                        t.total_ms(),
                        t.close_ms,
                        t.to_manifold_ms,
                        t.boolean_ms,
                        t.from_manifold_ms,
                        cut.cap_method
                    ))
                    .message(format!("{whose}volumes: input {:.3} m3, below {:.3} m3, above {:.3} m3", cut.input_volume, cut.below_volume, cut.above_volume));
            }
            let difference = (cut.below_volume + cut.above_volume - cut.input_volume).abs();
            if difference > worst.0 {
                worst = (difference, object.name.as_str(), cut.input_volume);
            }
            if let Some(note) = cut_volume_differs(&object.name, cut.input_volume, cut.below_volume, cut.above_volume) {
                outcome.notes.push(note.on(object.id));
            }
            if !cut.design_covers_solid {
                uncovered.push(object.name.clone());
            }
            for (k, side) in [(0, "below"), (1, "above")] {
                if out[k] == 0 {
                    wholly[1 - k] += 1;
                    if few && p.keep.keeps(side) {
                        outcome.notes.push(Note::warning(Code::CutNothingOnSide, format!("{whose}nothing of the solid lies {side} {by}")).on(object.id));
                    }
                }
            }
            // Parts kept, each checked by the solid rules; one that would cross itself leaves the
            // solid uncut.
            if let Err(why) = checked {
                uncut.push(format!("'{}' ({why})", object.name));
                continue;
            }
            for (k, (part, side)) in made.into_iter().zip(["below", "above"]).enumerate() {
                let Some(part) = part else { continue };
                let part = part.map_err(CommandError::NotWatertight)?;
                tiny.add(cut.tiny_edges[k]);
                tiny_solids += usize::from(cut.tiny_edges[k].joined > 0);
                thin += part.crossings().map_or(0, |c| c.thin);
                let given = if side == "below" { &p.below_name } else { &p.above_name };
                let name = given.clone().unwrap_or_else(|| format!("{} {side} {by}", object.name));
                let mut attributes = object.attributes.clone();
                attributes.insert("cut_side".into(), AttrValue::Text(side.into()));
                attributes.insert("cut_by".into(), AttrValue::Text(by.clone()));
                kept[k] += 1;
                volume_kept[k] += part.volume();
                outcome.changes.push(Change::Create { name, layer: p.layer.clone(), attributes, body: Body::Solid(part) });
            }
        }
        if !few {
            let keep = match p.keep {
                KeepParam::Both => "both sides",
                KeepParam::Below => "below",
                KeepParam::Above => "above",
            };
            outcome = outcome.message(format!(
                "{} solids cut by {by} in {cut_ms:.0} ms, keeping {keep}: {} parts below ({:.3} m3) and {} above ({:.3} m3) kept; {} solids wholly below and {} wholly above",
                solids.len(),
                kept[0],
                volume_kept[0],
                kept[1],
                volume_kept[1],
                wholly[0],
                wholly[1]
            ));
        }
        outcome = outcome.message(match worst {
            (0.0, _, _) => "volume kept by every cut: below + above equal to the solid".to_string(),
            (difference, name, volume) => format!(
                "volume {} by every cut: below + above within {difference:.6} m3 of the solid, the most for '{name}' ({:.1e} of its {volume:.3} m3)",
                if difference > ADDS_UP * volume.abs() { "not kept" } else { "kept" },
                difference / volume.abs().max(f64::MIN_POSITIVE)
            ),
        });
        if let Some(line) = tiny_edge_words(tiny, tiny_solids) {
            outcome = outcome.message(line);
        }
        if kept[0] + kept[1] > 0 {
            let thin = if thin > 0 { format!(" ({thin} thin pairs, kept)") } else { String::new() };
            outcome = outcome.message(format!("{} parts checked by the solid rules before saving: none crosses itself{thin}", kept[0] + kept[1]));
        }
        if !uncovered.is_empty() {
            let text = format!("warning: {by} does not cover {} solids in plan, the first '{}'; the uncovered part is counted as above", uncovered.len(), uncovered[0]);
            outcome.notes.push(Note::warning(Code::CutNotCovered, text).measured(uncovered.len() as f64, "solids"));
        }
        if recut > 0 {
            outcome = outcome.message(format!("{recut} solids cut again with the whole of {by}: a part of the cut made with the surface near them failed its check"));
        }
        if !uncut.is_empty() {
            let text = format!("{} solids left uncut, nothing saved for them: {}", uncut.len(), uncut.iter().take(5).cloned().collect::<Vec<_>>().join("; "));
            outcome.notes.push(Note::warning(Code::CutUncut, text).measured(uncut.len() as f64, "solids"));
        }
        Ok(outcome)
    }
}

/// What became of edges under a micrometre in the solids a run made, in a line; nothing to say if there were none.
pub(crate) fn tiny_edge_words(tiny: zd_geom::TinyEdges, solids: usize) -> Option<String> {
    if tiny.joined + tiny.left == 0 {
        return None;
    }
    let mut parts = Vec::new();
    if tiny.joined > 0 {
        parts.push(format!(
            "{} corners under {} apart joined into the one beside them in {solids} of the solids made, and {} triangles of no width dropped: leftovers of the cut, no coordinate kept moved",
            tiny.joined,
            mm(zd_geom::TINY_EDGE),
            tiny.triangles_dropped
        ));
    }
    if tiny.left > 0 {
        parts.push(format!("{} edges under {} left as they were, as joining their ends would leave the solid open or nothing of it", tiny.left, mm(zd_geom::TINY_EDGE)));
    }
    Some(parts.join("; "))
}

/// One solid's cut with its parts checked and made solids, all on the core that cut it.
struct CutParts {
    /// The cut, its part meshes moved out into `solids` where they were kept.
    cut: CutResult,
    /// Whether every part kept passed its check, or why one can't be saved.
    checked: Result<(), String>,
    /// Made again with the whole surface, after a part of the first cut failed its check.
    again: bool,
    /// The parts kept, below and above, each with its crossing check; `None` for a side not kept or empty.
    solids: [Option<Result<Solid, zd_core::MeshValidity>>; 2],
    /// Triangles in the part below and the part above, kept or not.
    triangles: [usize; 2],
}

impl CutParts {
    fn new(mut cut: CutResult, checked: Result<[Option<Crossings>; 2], String>, again: bool) -> Self {
        let triangles = [cut.below.triangle_count(), cut.above.triangle_count()];
        let (checked, solids) = match checked {
            Ok([below, above]) => {
                let solid = |mesh: &mut TriMesh, crossings: Option<Crossings>| crossings.map(|c| Solid::new(std::mem::take(mesh)).map(|s| s.with_crossings(c)));
                let below = solid(&mut cut.below, below);
                let above = solid(&mut cut.above, above);
                (Ok(()), [below, above])
            }
            Err(why) => (Err(why), [None, None]),
        };
        CutParts { cut, checked, again, solids, triangles }
    }
}

/// The crossing check of each part a cut keeps (`None` for a side not kept or empty), or why a part
/// cannot be saved.
fn checked_parts(cut: &CutResult, keep: KeepParam) -> Result<[Option<Crossings>; 2], String> {
    let mut found = [None, None];
    for (k, (mesh, side)) in [(&cut.below, "below"), (&cut.above, "above")].into_iter().enumerate() {
        if mesh.triangles.is_empty() || !keep.keeps(side) {
            continue;
        }
        let crossings = find_solid_crossings(mesh, default_tolerance());
        if let Some(first) = crossings.at.first() {
            return Err(format!("its part {side} would cross itself, {} pairs, the first at {}", crossings.pairs, site(first)));
        }
        found[k] = Some(crossings);
    }
    Ok(found)
}

/// A flat surface at `rl` over the solid's plan extent and a margin, wound to face up.
fn level_over(solid: &TriMesh, rl: f64) -> TriMesh {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in &solid.vertices {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let margin = 1.0f64.max(0.01 * (hi[0] - lo[0]).hypot(hi[1] - lo[1]));
    let (x0, y0, x1, y1) = (lo[0] - margin, lo[1] - margin, hi[0] + margin, hi[1] + margin);
    TriMesh::new(vec![[x0, y0, rl], [x1, y0, rl], [x1, y1, rl], [x0, y1, rl]], vec![[0, 1, 2], [0, 2, 3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    const E: f64 = 650_000.0;
    const N: f64 = 7_450_000.0;

    /// A 1,000 m³ solid cut 600 below: its parts may be a millionth of it, 0.001 m³, from adding back. 0.002 m³ short
    /// is warned of with the difference; 0.0005 m³ over is rounding.
    #[test]
    fn a_cut_whose_parts_don_t_add_back_is_warned_of_past_a_millionth() {
        let note = cut_volume_differs("B1", 1000.0, 600.0, 399.998).expect("0.002 m³ short");
        assert_eq!(note.code, Some(Code::CutVolumeDiffers));
        assert!(note.text.contains("'B1': below and above come to -0.002 m³ against its 1000.000 m³"), "{}", note.text);
        assert!(cut_volume_differs("B1", 1000.0, 600.0, 400.0005).is_none());
        assert!(cut_volume_differs("B1", 1000.0, 600.0, 400.0).is_none());
    }

    /// A 10 m cube from `x` east of the origin, wound outward.
    fn cube(x: f64) -> TriMesh {
        let v = (0..8).map(|i| [E + x + (i & 1) as f64 * 10.0, N + (i >> 1 & 1) as f64 * 10.0, 100.0 + (i >> 2) as f64 * 10.0]).collect();
        let t = vec![[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        TriMesh::new(v, t)
    }

    fn made(name: &str, mesh: TriMesh) -> Change {
        Change::Create { name: name.into(), layer: "made".into(), attributes: Attributes::new(), body: Body::Solid(Solid::new(mesh).unwrap()) }
    }

    #[test]
    fn solids_made_say_their_pieces_and_cavities() {
        // Three solids: a cube; a cube with a 2 m cube 20 m off (two pieces, 1,000 and 8 m3); a cube with a 1 m cube
        // inside it wound inward (a cavity of 1 m3).
        let join = |parts: &[TriMesh]| {
            let mut all = TriMesh::default();
            for part in parts {
                let base = all.vertices.len() as u32;
                all.vertices.extend_from_slice(&part.vertices);
                all.triangles.extend(part.triangles.iter().map(|t| t.map(|v| v + base)));
            }
            all
        };
        let scaled = |x: f64, z: f64, size: f64| {
            let mut m = cube(0.0);
            m.vertices.iter_mut().for_each(|p| *p = [E + x + (p[0] - E) * size / 10.0, N + 4.0 + (p[1] - N) * size / 10.0, z + (p[2] - 100.0) * size / 10.0]);
            m
        };
        let two = join(&[cube(100.0), scaled(120.0, 100.0, 2.0)]);
        let holed = join(&[cube(200.0), scaled(204.0, 104.0, 1.0).flipped()]);
        let pieces = Solid::new(two.clone()).unwrap().pieces();
        assert_eq!((pieces.pieces, pieces.cavities), (2, 0));
        // Volume tolerance: 1e-9 m3.
        assert!((pieces.smallest_piece - 8.0).abs() < 1e-9 && (pieces.largest_piece - 1000.0).abs() < 1e-9, "{pieces:?}");
        let pieces = Solid::new(holed.clone()).unwrap().pieces();
        assert_eq!((pieces.pieces, pieces.cavities), (1, 1));
        assert!((pieces.cavity_volume - 1.0).abs() < 1e-9 && (Solid::new(holed.clone()).unwrap().volume() - 999.0).abs() < 1e-9, "{pieces:?}");

        let mut changes = vec![made("whole", cube(0.0)), made("two", two), made("holed", holed)];
        let mut notes = Vec::new();
        check_solids_made(&mut changes, &mut notes).unwrap();
        assert_eq!(notes[0].text, "1 of the 3 solids made are in several pieces, 2 pieces in all; the smallest piece is 8.000 m3, in 'two'");
        assert_eq!((notes[0].severity, notes[0].code), (Severity::Warning, Some(Code::SolidInPieces)));
        assert_eq!(notes[1].text, "1 of the 3 solids made hold cavities, 1 in all, 1.000 m3 taken out of their volume");
        assert_eq!((notes[1].code, notes[1].value.as_ref().map(|v| v.value)), (Some(Code::SolidCavities), Some(1.0)));

        // One solid on its own is named; a solid in one piece with no cavity says nothing.
        let mut notes = Vec::new();
        check_solids_made(&mut [made("two", join(&[cube(100.0), scaled(120.0, 100.0, 2.0)]))], &mut notes).unwrap();
        assert_eq!(notes[0].text, "'two' is in 2 pieces; the smallest is 8.000 m3");
        let mut notes = Vec::new();
        check_solids_made(&mut [made("whole", cube(0.0))], &mut notes).unwrap();
        assert_eq!(notes.len(), 1, "only the crossing check's line: {notes:?}");
    }

    #[test]
    fn a_solid_that_would_cross_itself_is_never_saved() {
        // Two cubes overlapping by half: closed and manifold as a mesh, so a Solid holds it, but each
        // passes through the other.
        let (a, b) = (cube(0.0), cube(5.0));
        let mut vertices = a.vertices.clone();
        vertices.extend(&b.vertices);
        let triangles = a.triangles.iter().copied().chain(b.triangles.iter().map(|t| t.map(|i| i + 8))).collect();
        let mut changes = vec![made("clean", cube(30.0)), made("overlap", TriMesh::new(vertices, triangles))];
        let mut notes = Vec::new();
        let refused = check_solids_made(&mut changes, &mut notes).unwrap_err().to_string();
        assert!(refused.contains("'overlap' would cross itself") && refused.contains("no solid that crosses itself is saved"), "{refused}");

        // A clean solid is searched and keeps the check; one searched by the solid rules already is
        // taken as it is, and anything else is left alone.
        let searched = Solid::new(cube(60.0)).unwrap().with_crossings(find_solid_crossings(&cube(60.0), 0.001));
        let mut changes = vec![
            made("clean", cube(30.0)),
            Change::Create { name: "imported".into(), layer: "made".into(), attributes: Attributes::new(), body: Body::Solid(searched) },
            Change::CreateLayer { name: "other".into(), colour: None, id: None },
        ];
        let mut notes = Vec::new();
        check_solids_made(&mut changes, &mut notes).unwrap();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].text.starts_with("1 solids made, checked by the solid rules: none crosses itself (12 triangles"), "{notes:?}");
        let Change::Create { body: Body::Solid(clean), .. } = &changes[0] else { panic!() };
        assert!(matches!(clean.crossings().map(|c| c.check), Some(CrossingCheck::SolidSearch { .. })));
        assert_eq!(clean.validity().non_self_intersecting, Some(true));
    }
}
