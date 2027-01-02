//! A library file (`.zdlib`, decision 0111, the Build Plan's "Recipe and library plan", decision 3): a zip holding one
//! `library.json`, every revision of every item, so a site keeps one set of standards every project adds from. It's
//! written beside then swapped in, as a project is (0058), so a save cut short leaves the file as it was.
//!
//! What it holds has a version of its own, [`ZDLIB_VERSION`], written as `version` beside the items (decision 0129,
//! workstream 2). A file with none is version 1. An older file is brought up as it is read, the file itself left as
//! it is until the library is next written; one from a newer build is refused in plain words.

use std::io::{Read, Write};
use std::path::Path;

use serde_json::Value;
use zd_core::recipe::Library;

use crate::StoreError;

const ENTRY: &str = "library.json";

/// The version of what a library file holds. It moves when a library item's JSON changes shape, with a rewrite in
/// [`bring_up`] for the files before it. Version 2: a dataflow's field holds its `rule` (decision 0129). Version 3: a recipe
/// holds formulas, the tables they look up and scenarios (decision 0158); one before is read as it is, with none. Version 4: its
/// levels are whole, not names alone, and it holds its fields and what its run reads (decision 0160).
pub const ZDLIB_VERSION: u32 = 4;

/// Brings an older library's JSON up to this build's, in place: each step a file's version is behind, in order.
fn bring_up(library: &mut Value) -> Result<(), String> {
    let version = library.get("version").and_then(Value::as_u64).unwrap_or(1);
    if version > u64::from(ZDLIB_VERSION) {
        return Err(format!(
            "this library was saved by a newer build of the app: its file is version {version}, and this build reads up to version {ZDLIB_VERSION}. Open it with that build or a newer one"
        ));
    }
    if version < 2 {
        // Every revision of every dataflow and recipe: its dataflow's fields, and its add-ons' the same way.
        fn flow_rules(flow: &mut Value) -> Result<(), String> {
            if let Some(dataflow) = flow.get_mut("dataflow") {
                crate::migrate::one_rule::dataflow_rules(dataflow)?;
            }
            for add_on in flow.get_mut("add_ons").and_then(Value::as_array_mut).into_iter().flatten() {
                flow_rules(add_on)?;
            }
            Ok(())
        }
        for item in library.get_mut("items").and_then(Value::as_array_mut).into_iter().flatten() {
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            if let Some(flow) = item.get_mut("body").and_then(|b| b.get_mut("flow")) {
                flow_rules(flow).map_err(|e| format!("the library item '{name}': {e}"))?;
            }
        }
    }
    if version < 4 {
        // A template's levels were their names.
        for item in library.get_mut("items").and_then(Value::as_array_mut).into_iter().flatten() {
            for level in item.get_mut("body").and_then(|b| b.get_mut("levels")).and_then(Value::as_array_mut).into_iter().flatten() {
                if level.is_string() {
                    *level = serde_json::json!({ "name": level.take() });
                }
            }
        }
    }
    Ok(())
}

/// Reads a library file; a file not there yet is an empty library.
pub fn read_library(path: impl AsRef<Path>) -> Result<Library, StoreError> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(Library::default());
    }
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(path)?)).map_err(|e| StoreError::Format(format!("{}: {e}", path.display())))?;
    let mut text = String::new();
    zip.by_name(ENTRY).map_err(|e| StoreError::Format(format!("{}: {ENTRY}: {e}", path.display())))?.read_to_string(&mut text)?;
    library_of(&text).map_err(|e| StoreError::Format(format!("{}: {ENTRY}: {e}", path.display())))
}

/// A library from its JSON, one saved by an older build brought up to this one's.
pub fn library_of(text: &str) -> Result<Library, String> {
    let mut value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    bring_up(&mut value)?;
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// Writes a library file, beside it first and then swapped in.
pub fn write_library(path: impl AsRef<Path>, library: &Library) -> Result<(), StoreError> {
    let path = path.as_ref();
    let beside = path.with_extension("zdlib.saving");
    {
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&beside)?));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(ENTRY, options).map_err(|e| StoreError::Format(e.to_string()))?;
        let mut value = serde_json::to_value(library).map_err(|e| StoreError::Format(e.to_string()))?;
        if let Some(held) = value.as_object_mut() {
            held.insert("version".into(), ZDLIB_VERSION.into());
        }
        let text = serde_json::to_string_pretty(&value).map_err(|e| StoreError::Format(e.to_string()))?;
        zip.write_all(text.as_bytes())?;
        zip.finish().map_err(|e| StoreError::Format(e.to_string()))?;
    }
    std::fs::rename(&beside, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zd_core::ParameterTable;
    use zd_core::recipe::{LibraryBody, LibraryItem};

    #[test]
    fn a_library_written_reads_back_the_same_and_a_missing_one_is_empty() {
        let dir = std::env::temp_dir().join(format!("zd-library-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("site.zdlib");
        assert_eq!(read_library(&path).unwrap(), Library::default());
        let mut lib = Library::default();
        let item = |note: &str| LibraryItem { name: "Site densities".into(), note: note.into(), revision: 0, saved: String::new(), shipped: false, body: LibraryBody::ParameterTable { table: ParameterTable::default() } };
        assert_eq!(lib.add(item("first")), 1);
        assert_eq!(lib.add(item("second")), 2);
        write_library(&path, &lib).unwrap();
        let read = read_library(&path).unwrap();
        assert_eq!(read, lib);
        assert_eq!(read.item("site densities", None).unwrap().note, "second");
        assert_eq!(read.item("Site densities", Some(1)).unwrap().note, "first");
        assert_eq!(read.latest().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A library as the build before versions wrote it (no `version`, a dataflow's fields under `add_up`), with a
    /// dataflow item at two revisions and a recipe whose flow has an add-on: read, every dataflow's fields hold their
    /// rule; the file keeps its bytes until the library is written, and is version 2 once it is.
    #[test]
    fn an_older_library_is_brought_up_as_it_is_read_and_a_newer_one_is_refused() {
        use serde_json::json;
        use std::io::Write;
        use zd_core::{BlockTotal, FieldRule};
        let dir = std::env::temp_dir().join(format!("zd-library-older-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("site.zdlib");
        let fields = json!([
            { "name": "volume", "kind": "volume", "add_up": { "by": "sum" }, "from": "volume" },
            { "name": "thickness", "kind": "thickness", "add_up": { "by": "sum" }, "from": "thickness" },
            { "name": "rd", "kind": "density", "add_up": { "by": "volume" }, "from": "attribute", "attribute": "rd" },
            { "name": "ash", "kind": "quality", "add_up": { "by": "mass", "density": "rd" }, "from": "attribute", "attribute": "ash" },
        ]);
        let dataflow = json!({ "fields": fields, "steps": [{ "step": "initialise" }] });
        let add_on = json!({ "rows": true, "fields": [{ "name": "tkm", "kind": "other", "add_up": { "by": "sum" }, "from": "worked" }], "steps": [] });
        let flow = |add_ons: Value| json!({ "name": "Site flow", "dataflow": dataflow, "names": {}, "tables": [], "add_ons": add_ons, "scripts": [] });
        let older = json!({ "items": [
            { "name": "Site flow", "revision": 1, "body": { "kind": "dataflow", "flow": flow(json!([])) } },
            { "name": "Site flow", "revision": 2, "body": { "kind": "dataflow", "flow": flow(json!([{ "name": "Haulage", "dataflow": add_on, "names": {}, "tables": [], "add_ons": [], "scripts": [] }])) } },
            { "name": "Site table", "revision": 1, "body": { "kind": "recipe", "flow": flow(json!([])), "tables": [], "levels": ["strip", "block", "seam"] } },
        ] });
        let write = |value: &Value| {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            zip.start_file(ENTRY, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(value.to_string().as_bytes()).unwrap();
            zip.finish().unwrap();
        };
        write(&older);
        let bytes = std::fs::read(&path).unwrap();
        let read = read_library(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "reading leaves the file as it is");
        assert_eq!(read.items.len(), 3);
        let LibraryBody::Recipe(t) = &read.items[2].body else { panic!("a template") };
        assert_eq!(t.levels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["strip", "block", "seam"], "its levels were names alone");
        let flows: Vec<&zd_core::recipe::LibraryFlow> = read
            .items
            .iter()
            .map(|i| match &i.body {
                LibraryBody::Dataflow { flow } => flow,
                LibraryBody::Recipe(t) => t.flow.as_ref().unwrap(),
                _ => panic!("not a flow"),
            })
            .collect();
        for flow in &flows {
            let rule = |name: &str| flow.dataflow.fields.iter().find(|f| f.field.name == name).unwrap().field.rule.clone();
            assert_eq!(rule("volume"), FieldRule::AddsUp);
            assert_eq!(rule("thickness"), FieldRule::ByBlock(BlockTotal::Stacked));
            assert_eq!(rule("rd"), FieldRule::by_volume());
            assert_eq!(rule("ash"), FieldRule::by_tonnes("rd"));
            flow.dataflow.check().unwrap();
        }
        assert_eq!(flows[1].add_ons[0].dataflow.fields[0].field.rule, FieldRule::AddsUp, "an add-on's fields too");
        // Written, it says its version, and reads back the same with nothing to bring up.
        write_library(&path, &read).unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut text = String::new();
        zip.by_name(ENTRY).unwrap().read_to_string(&mut text).unwrap();
        let held: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(held["version"], ZDLIB_VERSION);
        assert!(!text.contains("add_up"));
        assert_eq!(read_library(&path).unwrap(), read);
        // A library from a build after this one is refused, in words.
        write(&json!({ "version": ZDLIB_VERSION + 1, "items": [] }));
        let e = read_library(&path).unwrap_err().to_string();
        assert!(e.contains(&format!("saved by a newer build of the app: its file is version {}, and this build reads up to version {ZDLIB_VERSION}", ZDLIB_VERSION + 1)), "{e}");
        // One that holds a rule no build wrote says which item.
        write(&json!({ "items": [{ "name": "Odd", "revision": 1, "body": { "kind": "dataflow", "flow": { "name": "Odd", "dataflow": { "fields": [{ "name": "x", "kind": "other", "add_up": { "by": "median" }, "from": "worked" }] } } } }] }));
        let e = read_library(&path).unwrap_err().to_string();
        assert!(e.contains("the library item 'Odd': its field x adds up by 'median', which no build wrote"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
