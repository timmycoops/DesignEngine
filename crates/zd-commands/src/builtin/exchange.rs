//! Strings in from DXF and CSV, and objects out to DXF R12 and CSV (decision 0009). Exports write a
//! file and change nothing: their run record lists the object revisions written.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Attributes, Body, Change, Object, ObjectId, Polyline, Solid};
use zd_io::{ARC_SAGITTA, CsvLog, DxfDrawing, DxfEntity, format_dxf, is_zip, parse_dxf, read_csv_strings, read_dxf, write_bundle, write_csv_strings, write_dxf};

use super::solid::{Cleaning, Welded, weld_as_needed};
use super::surface::default_tolerance;

use crate::{Code, Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// `string.import`: strings from a DXF file (POLYLINE, LWPOLYLINE and LINE) or a CSV file.
pub struct ImportStrings;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportStringsParams {
    pub path: String,
    /// One layer for every string. Blank: each string goes on a layer named after its DXF layer or
    /// its CSV `layer` cell, else on `strings`.
    #[serde(default)]
    pub layer: Option<String>,
}

impl Command for ImportStrings {
    type Params = ImportStringsParams;
    const NAME: &'static str = "string.import";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Import strings from DXF or CSV",
            inputs: vec![],
            params: vec![
                Field::new("path", FieldType::Path, ".dxf, or .csv with x, y and z columns"),
                Field::new("layer", FieldType::Layer, "Optional; by default each string keeps its DXF or CSV layer"),
            ],
            outputs: vec![Field::new("strings", FieldType::Objects, "The imported strings")],
        }
    }

    fn run(&self, _inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let path = Path::new(&p.path);
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "string".into());
        let read_error = |e: zd_io::IoError| CommandError::Io(format!("{}: {e}", p.path));
        let (strings, message): (Vec<Read>, String) = match extension(path).as_str() {
            "dxf" => {
                let drawing = read_dxf(path).map_err(read_error)?;
                let message = describe_dxf_strings(&drawing);
                (drawing.strings.into_iter().map(|s| (Some(s.layer), None, s.line)).collect(), message)
            }
            "csv" | "txt" => {
                let csv = read_csv_strings(path).map_err(read_error)?;
                let message = describe_csv(&csv.log);
                (csv.strings.into_iter().map(|s| (s.layer, s.name, s.line)).collect(), message)
            }
            ext => return Err(CommandError::Io(format!("no string reader for '.{ext}' files; use .dxf or .csv"))),
        };
        if strings.is_empty() {
            return Err(CommandError::Invalid(format!("{} holds no strings ({message})", p.path)));
        }

        let chosen = p.layer.as_deref().map(str::trim).filter(|l| !l.is_empty());
        let mut numbers: BTreeMap<String, usize> = BTreeMap::new();
        let changes = strings
            .into_iter()
            .map(|(source, name, line)| {
                let base = source.clone().unwrap_or_else(|| stem.clone());
                let n = numbers.entry(base.clone()).or_default();
                *n += 1;
                Change::Create {
                    name: name.unwrap_or_else(|| format!("{base} {n}")),
                    layer: chosen.map(str::to_string).or(source).unwrap_or_else(|| "strings".into()),
                    attributes: Attributes::new(),
                    body: Body::String(line),
                }
            })
            .collect();
        Ok(Outcome::new(changes).message(message))
    }
}

/// A string as read: the layer it came from and its name, if the file gives them.
type Read = (Option<String>, Option<String>, Polyline);

fn extension(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// What a DXF reader skipped, for the run record: entity types by count.
fn describe_skipped(skipped: &BTreeMap<String, usize>) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let mut by_count: Vec<(&String, &usize)> = skipped.iter().collect();
    by_count.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    Some(format!("passed over {}", by_count.iter().map(|(kind, n)| format!("{n} {kind}")).collect::<Vec<_>>().join(", ")))
}

/// The DXF reader's log as the string import sees it, in one line.
pub(crate) fn describe_dxf_strings(drawing: &DxfDrawing) -> String {
    let log = &drawing.log;
    let layers: HashSet<&str> = drawing.strings.iter().map(|s| s.layer.as_str()).collect();
    let mut parts = vec![format!("DXF: {} read on {}", plural(log.strings_read, "string", "strings"), plural(layers.len(), "layer", "layers"))];
    if log.arcs_to_chords > 0 {
        parts.push(format!("{} replaced by chords within {ARC_SAGITTA} m", plural(log.arcs_to_chords, "arc", "arcs")));
    }
    if log.tilted_moved > 0 {
        parts.push(format!("{} drawn in a tilted plane moved to world coordinates", plural(log.tilted_moved, "string", "strings")));
    }
    if log.short_strings > 0 {
        parts.push(format!("{} with one vertex passed over", plural(log.short_strings, "string", "strings")));
    }
    if log.closed_too_short > 0 {
        parts.push(format!("{} with two vertices read as open", plural(log.closed_too_short, "closed string", "closed strings")));
    }
    let faces = drawing.mesh.triangle_count();
    if faces > 0 {
        parts.push(format!("{} not read (import the file as a surface)", plural(faces, "triangle", "triangles")));
    }
    parts.extend(describe_skipped(&log.skipped));
    parts.join("; ")
}

/// The DXF reader's log as the surface import sees it, in one line.
pub(crate) fn describe_dxf_faces(drawing: &DxfDrawing) -> String {
    let log = &drawing.log;
    let mut parts = vec![format!(
        "DXF: {} faces read ({} polyface meshes), {} quads split, {} degenerate and {} duplicate faces dropped",
        log.faces_read, log.polyface_meshes, log.quads_split, log.degenerate_dropped, log.duplicates_dropped
    )];
    if !drawing.strings.is_empty() {
        parts.push(format!("{} not read (import the file as strings)", plural(drawing.strings.len(), "string", "strings")));
    }
    parts.extend(describe_skipped(&log.skipped));
    parts.join("; ")
}

fn describe_csv(log: &CsvLog) -> String {
    let mut parts = vec![format!("CSV: {} read from {}", plural(log.strings_read, "string", "strings"), plural(log.rows_read, "row", "rows"))];
    if log.closing_repeats_dropped > 0 {
        parts.push(format!(
            "{} ending on its first vertex read as closed and the repeat dropped",
            plural(log.closing_repeats_dropped, "string", "strings")
        ));
    }
    if log.short_strings > 0 {
        parts.push(format!("{} with one vertex passed over", plural(log.short_strings, "string", "strings")));
    }
    if log.closed_too_short > 0 {
        parts.push(format!("{} with two vertices read as open", plural(log.closed_too_short, "closed string", "closed strings")));
    }
    if !log.ignored_columns.is_empty() {
        parts.push(format!("columns not read: {}", log.ignored_columns.join(", ")));
    }
    parts.join("; ")
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportParams {
    pub objects: Vec<ObjectId>,
    pub path: String,
    /// Replace the file if it exists; by default an existing file is never overwritten.
    #[serde(default)]
    pub overwrite: bool,
}

fn export_params() -> Vec<Field> {
    vec![Field::new("path", FieldType::Path, "The file to write"), Field::new("overwrite", FieldType::Bool, "Replace an existing file")]
}

/// The objects to export, each once, in the order given; refused if the list is empty or the file
/// exists and is not to be replaced.
fn export_objects<'a>(inputs: &Inputs<'a>, p: &ExportParams) -> Result<Vec<&'a Arc<Object>>, CommandError> {
    if p.objects.is_empty() {
        return Err(CommandError::Invalid("no objects to export".into()));
    }
    if Path::new(&p.path).exists() && !p.overwrite {
        return Err(CommandError::Invalid(format!("{} exists; set overwrite to replace it", p.path)));
    }
    let mut seen = HashSet::new();
    p.objects.iter().filter(|id| seen.insert(**id)).map(|&id| inputs.object(id)).collect()
}

/// `export.dxf`: strings as 3D polylines and surfaces and solids as 3DFACEs, each on a DXF layer
/// named after its project layer, in one DXF R12 file.
pub struct ExportDxf;

impl Command for ExportDxf {
    type Params = ExportParams;
    const NAME: &'static str = "export.dxf";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Export strings, surfaces and solids to DXF R12",
            inputs: vec![Field::new("objects", FieldType::Objects, "Strings (as 3D polylines), surfaces and solids (as 3DFACEs)")],
            params: export_params(),
            outputs: vec![],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let objects = export_objects(inputs, p)?;
        let mut entities = Vec::with_capacity(objects.len());
        let mut layers = Vec::with_capacity(objects.len());
        let mut refused = Vec::new();
        let (mut strings, mut vertices, mut meshes, mut triangles) = (0, 0, 0, 0);
        for object in &objects {
            match &object.body {
                Body::String(line) => {
                    strings += 1;
                    vertices += line.vertices.len();
                    entities.push(DxfEntity::String(line));
                }
                Body::Surface(surface) => {
                    meshes += 1;
                    triangles += surface.mesh().triangle_count();
                    entities.push(DxfEntity::Mesh(surface.mesh()));
                }
                Body::Solid(solid) => {
                    meshes += 1;
                    triangles += solid.mesh().triangle_count();
                    entities.push(DxfEntity::Mesh(solid.mesh()));
                }
                Body::Grid(_) | Body::SeamModel(_) | Body::FaceDesign(_) | Body::Workflow(_) | Body::ParameterTable(_) | Body::Dataflow(_) | Body::Table(_) | Body::Script(_) | Body::Schedule(_) => {
                    refused.push(object.name.as_str());
                    continue;
                }
            }
            layers.push(inputs.layer_name(object));
        }
        if !refused.is_empty() {
            return Err(CommandError::Invalid(format!("grids and seam models are not exported to DXF: {}", refused.join(", "))));
        }
        let entities: Vec<(&str, DxfEntity<'_>)> = layers.iter().map(String::as_str).zip(entities).collect();
        write_dxf(Path::new(&p.path), &entities).map_err(|e| CommandError::Io(format!("{}: {e}", p.path)))?;
        let mut wrote = Vec::new();
        if strings > 0 {
            wrote.push(format!("{} ({vertices} vertices)", plural(strings, "string", "strings")));
        }
        if meshes > 0 {
            wrote.push(format!("{} ({triangles} triangles)", plural(meshes, "surface or solid", "surfaces and solids")));
        }
        Ok(Outcome::new(vec![]).message(format!("wrote {} to {} as DXF R12", wrote.join(" and "), p.path)))
    }
}

/// `export.csv`: strings as CSV, one row per vertex (`string,name,layer,closed,x,y,z`).
pub struct ExportCsv;

impl Command for ExportCsv {
    type Params = ExportParams;
    const NAME: &'static str = "export.csv";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Export strings to CSV",
            inputs: vec![Field::new("objects", FieldType::Objects, "Strings")],
            params: export_params(),
            outputs: vec![],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let objects = export_objects(inputs, p)?;
        let layers: Vec<String> = objects.iter().map(|o| inputs.layer_name(o)).collect();
        let mut rows: Vec<(&str, &str, &Polyline)> = Vec::with_capacity(objects.len());
        let mut refused = Vec::new();
        for (object, layer) in objects.iter().zip(&layers) {
            match &object.body {
                Body::String(line) => rows.push((object.name.as_str(), layer.as_str(), line)),
                _ => refused.push(object.name.as_str()),
            }
        }
        if !refused.is_empty() {
            return Err(CommandError::Invalid(format!("only strings are exported to CSV, not {}", refused.join(", "))));
        }
        write_csv_strings(Path::new(&p.path), &rows).map_err(|e| CommandError::Io(format!("{}: {e}", p.path)))?;
        let vertices: usize = rows.iter().map(|r| r.2.vertices.len()).sum();
        Ok(Outcome::new(vec![]).message(format!("wrote {} ({} vertices) to {} as CSV", plural(rows.len(), "string", "strings"), vertices, p.path)))
    }
}

/// `solid.export_many`: solids to a zip or a folder, one DXF R12 file a solid, named for it, with `solids.csv`
/// listing each with its number, its file, the layer Deswik makes for the file, its layer here, volume and
/// attributes (decision 0057). A solid's number is the layer its 3DFACEs are on in its file, so it reaches Deswik on
/// the solid. As solids come in by the thousand
/// (0019), so they go out: Deswik imports the zip, each solid on a layer of its file's name. Each solid's file is
/// read back as written before it goes in, and one that doesn't come back the same solid is left out and named.
pub struct ExportSolids;

/// The list that goes with the solids' files.
const SOLIDS_CSV: &str = "solids.csv";

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportSolidsParams {
    pub objects: Vec<ObjectId>,
    pub path: String,
    /// Replace the zip if it exists, or write into the folder if it does.
    #[serde(default)]
    pub overwrite: bool,
    /// Name each file from these, in order, joined by `separator`, as Spry names its solids
    /// (`PIT.7.below`), so another package can take the attributes back out of the name. Each is an attribute's
    /// name, or `name` or `layer` for the solid's own. Empty: the file has the solid's name.
    #[serde(default)]
    pub name_from: Vec<String>,
    /// What goes between the parts of a name made from `name_from`: a dot by default.
    #[serde(default = "default_separator")]
    pub separator: String,
    /// The layer each solid's 3DFACEs are on in its file, which reaches Deswik on the solid.
    #[serde(default)]
    pub layer_in_file: LayerInFile,
}

fn default_separator() -> String {
    ".".into()
}

/// What a solid's file calls the layer its 3DFACEs are on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerInFile {
    /// Its number in the list.
    #[default]
    Id,
    /// Its file's name, without `.dxf`.
    Name,
}

impl Command for ExportSolids {
    type Params = ExportSolidsParams;
    const NAME: &'static str = "solid.export_many";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Export solids to a zip or a folder, one DXF a solid, with a list of them and their attributes",
            inputs: vec![Field::new("objects", FieldType::Objects, "Solids")],
            params: vec![
                Field::new("path", FieldType::Path, "A .zip to write, or a folder"),
                Field::new("overwrite", FieldType::Bool, "Replace an existing zip, or write into an existing folder"),
                Field::new("name_from", FieldType::Text, "Name each file from these attributes in order (or name, layer), joined by the separator; empty for the solid's name"),
                Field::new("separator", FieldType::Text, "What goes between the parts of a name made from attributes; a dot by default"),
                Field::new("layer_in_file", FieldType::Text, "The layer in each file: id (the default), the solid's number in the list, or name, its file's name"),
            ],
            outputs: vec![],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let objects = export_objects(inputs, &ExportParams { objects: p.objects.clone(), path: p.path.clone(), overwrite: p.overwrite })?;
        let not_solids: Vec<&str> = objects.iter().filter(|o| !matches!(o.body, Body::Solid(_))).map(|o| o.name.as_str()).collect();
        if !not_solids.is_empty() {
            return Err(CommandError::Invalid(format!("only solids are exported this way, not {}", not_solids.iter().take(5).copied().collect::<Vec<_>>().join(", "))));
        }
        if !p.name_from.is_empty() {
            if p.separator.is_empty() || p.separator.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)) {
                return Err(CommandError::Invalid(format!("the separator {:?} can't go in a file's name", p.separator)));
            }
            let unknown: Vec<&str> = p.name_from.iter().map(String::as_str).filter(|key| !matches!(*key, "name" | "layer") && !objects.iter().any(|o| o.attributes.contains_key(key))).collect();
            if !unknown.is_empty() {
                return Err(CommandError::Invalid(format!("none of the solids has the attribute {}: name files from attributes they carry, or from name or layer", unknown.join(", "))));
            }
        }
        let start = std::time::Instant::now();
        // A name made from attributes, Spry's way: each part in order, as it is, with the separator between. A solid
        // without one of the attributes has that part empty.
        let (mut holding, mut missing): (usize, Vec<String>) = (0, Vec::new());
        let mut built_name = |object: &Object, layer: &str| -> String {
            let mut lacks = false;
            let parts: Vec<String> = p
                .name_from
                .iter()
                .map(|key| {
                    let part = match (key.as_str(), object.attributes.get(key)) {
                        (_, Some(AttrValue::Number(v))) => v.to_string(),
                        (_, Some(AttrValue::Bool(v))) => v.to_string(),
                        (_, Some(AttrValue::Text(v))) => v.clone(),
                        ("name", None) => object.name.clone(),
                        ("layer", None) => layer.to_string(),
                        (_, None) => {
                            lacks = true;
                            String::new()
                        }
                    };
                    // Every part goes in as it is: a name that came from Spry is in parts already, and is meant to
                    // come apart. One that holds the separator is counted and said.
                    holding += usize::from(part.contains(p.separator.as_str()));
                    part
                })
                .collect();
            if lacks {
                missing.push(object.name.clone());
            }
            parts.join(&p.separator)
        };
        // A file a solid, named for it: what a file name can't hold becomes an underscore, and a name already taken
        // (whatever its case, as Windows takes names) gets a number.
        let mut taken: HashMap<String, usize> = HashMap::new();
        let mut shared = 0;
        let items: Vec<(&Arc<Object>, String, String, usize)> = objects
            .iter()
            .enumerate()
            .map(|(k, object)| {
                let layer = inputs.layer_name(object);
                let stem = if p.name_from.is_empty() { file_stem(&object.name) } else { file_stem(&built_name(object, &layer)) };
                let n = taken.entry(stem.to_lowercase()).or_default();
                *n += 1;
                shared += usize::from(*n == 2);
                let file = if *n == 1 { format!("{stem}.dxf") } else { format!("{stem} ({n}).dxf") };
                // Its number: from 1 in the order given, whether or not every solid before it is written.
                (*object, file, layer, k + 1)
            })
            .collect();
        let written = super::in_parallel_watched(inputs, "solids", &items, |(object, file, _, id)| {
            let Body::Solid(solid) = &object.body else { unreachable!("solids only") };
            // The layer in its file is the one thing a DXF's 3DFACEs carry into Deswik, which puts the solid on a layer
            // of that name under the file's: the solid's number, or its file's name.
            let layer_in_file = match p.layer_in_file {
                LayerInFile::Id => id.to_string(),
                LayerInFile::Name => file.trim_end_matches(".dxf").to_string(),
            };
            let text = format_dxf(&[(layer_in_file.as_str(), DxfEntity::Mesh(solid.mesh()))]).map_err(|e| e.to_string())?;
            reads_back(solid, text.as_bytes(), &object.name)?;
            Ok::<Vec<u8>, String>(text.into_bytes())
        })?;

        let keys: BTreeSet<&str> = objects.iter().flat_map(|o| o.attributes.keys()).collect();
        let mut csv = String::from("id,file,deswik_layer,name,layer,volume_m3,triangles,pieces");
        keys.iter().for_each(|key| {
            csv.push(',');
            csv.push_str(&csv_cell(key));
        });
        csv.push('\n');
        let mut files: Vec<(String, Vec<u8>)> = Vec::with_capacity(items.len() + 1);
        let (mut triangles, mut volume, mut left_out) = (0usize, 0.0f64, Vec::new());
        for ((object, file, layer, id), bytes) in items.iter().zip(written) {
            let Body::Solid(solid) = &object.body else { unreachable!("solids only") };
            let bytes = match bytes {
                Ok(bytes) => bytes,
                Err(why) => {
                    left_out.push(format!("'{}': {why}", object.name));
                    continue;
                }
            };
            triangles += solid.mesh().triangle_count();
            volume += solid.volume();
            // The number its file carries as its layer, and the layer Deswik makes for the file.
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}",
                id,
                csv_cell(file),
                csv_cell(&deswik_layer(file)),
                csv_cell(&object.name),
                csv_cell(layer),
                solid.volume(),
                solid.mesh().triangle_count(),
                solid.pieces().pieces
            ));
            for key in &keys {
                csv.push(',');
                match object.attributes.get(key) {
                    Some(AttrValue::Number(v)) => csv.push_str(&v.to_string()),
                    Some(AttrValue::Bool(v)) => csv.push_str(&v.to_string()),
                    Some(AttrValue::Text(v)) => csv.push_str(&csv_cell(v)),
                    None => {}
                }
            }
            csv.push('\n');
            files.push((file.clone(), bytes));
        }
        if files.is_empty() {
            return Err(CommandError::Invalid(format!("none of the {} solids reads back from its own file as it is: {}", objects.len(), left_out.iter().take(5).cloned().collect::<Vec<_>>().join("; "))));
        }
        let solids = files.len();
        files.push((SOLIDS_CSV.to_string(), csv.into_bytes()));
        let path = Path::new(&p.path);
        let bytes = write_bundle(path, &files).map_err(|e| CommandError::Io(format!("{}: {e}", p.path)))?;

        let mut outcome = Outcome::new(vec![]).message(format!(
            "wrote {} ({triangles} triangles, {volume:.3} m3) to {} as {} of DXF R12 files, one a solid, with {SOLIDS_CSV} listing them: {:.1} MB in {:.0} ms",
            plural(solids, "solid", "solids"),
            p.path,
            if is_zip(path) { "a zip" } else { "a folder" },
            bytes as f64 / 1e6,
            start.elapsed().as_secs_f64() * 1e3
        ));
        outcome = outcome.message(format!("each file read back as written before it went in: {solids} the same solid, to a billionth of its volume"));
        if !p.name_from.is_empty() {
            outcome = outcome.message(format!("each file named from {}, with {:?} between", p.name_from.join(", "), p.separator));
            if holding > 0 {
                outcome = outcome.message(format!(
                    "{holding} of the parts hold {:?} themselves, so those names come apart into more than {} parts: pick another separator if that isn't meant",
                    p.separator,
                    p.name_from.len()
                ));
            }
            if !missing.is_empty() {
                outcome = outcome.message(format!(
                    "{} solids lack one of those attributes, and that part of their file's name is empty: {}",
                    missing.len(),
                    missing.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
                ));
            }
        }
        if shared > 0 {
            outcome = outcome.message(format!("{shared} names are shared by more than one solid: the files after the first are numbered, and {SOLIDS_CSV} says which is which"));
        }
        if !left_out.is_empty() {
            outcome.warned(Code::ExportLeftOut, [format!("{} solids left out, as their files don't read back the same:", left_out.len())]);
            outcome.warned(Code::ExportLeftOut, left_out.into_iter().take(10));
        }
        Ok(outcome)
    }
}

/// A solid's file read back as another package would read it, with its corners as written and no repair: it must be
/// the same solid, its triangles and its volume to a billionth.
fn reads_back(solid: &Solid, dxf: &[u8], name: &str) -> Result<(), String> {
    let read = parse_dxf(dxf).map_err(|e| format!("its file doesn't read: {e}"))?;
    let cleaning = Cleaning { weld_tolerance: default_tolerance(), repair: false, fill_limit: 0.0 };
    let back = match weld_as_needed(&read.mesh, "", name, name, cleaning, true) {
        Welded::Solid(back) => back,
        Welded::AtCeiling(..) => return Err("it doesn't read back as a solid with its corners as written".into()),
    };
    if !back.attributes.is_empty() {
        return Err("it needs a weld to read back as a solid".into());
    }
    let (was, is) = (solid.volume(), back.solid.volume());
    if back.solid.mesh().triangle_count() != solid.mesh().triangle_count() || (was - is).abs() > 1e-9 * was.abs().max(1.0) {
        return Err(format!("it reads back as {} triangles and {is} m3, from {} and {was} m3", back.solid.mesh().triangle_count(), solid.mesh().triangle_count()));
    }
    Ok(())
}

/// A file name's stem from a solid's name: what Windows refuses in a name becomes an underscore, and the dots and
/// spaces it drops from the end go.
fn file_stem(name: &str) -> String {
    let stem: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let stem = stem.trim().trim_end_matches(['.', ' ']);
    if stem.is_empty() { "solid".to_string() } else { stem.to_string() }
}

/// The layer Deswik makes for a DXF file it imports, as seen in its own files on 2026-11-10: the file's name in
/// capitals with the dot before its extension an underscore (`PIT strip 1.dxf` on `PIT STRIP 1_DXF`).
fn deswik_layer(file: &str) -> String {
    let upper = file.to_uppercase();
    match upper.rfind('.') {
        Some(dot) => format!("{}_{}", &upper[..dot], &upper[dot + 1..]),
        None => upper,
    }
}

/// A CSV cell: in quotes, with its own doubled, where it holds a comma, a quote or a line break.
fn csv_cell(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.to_string() }
}
