//! A library file (`.zdlib`, decision 0111, the Build Plan's "Recipe and library plan", decision 3): a zip holding one
//! `library.json`, every revision of every item, so a site keeps one set of standards every project adds from. It's
//! written beside then swapped in, as a project is (0058), so a save cut short leaves the file as it was.

use std::io::{Read, Write};
use std::path::Path;

use zd_core::recipe::Library;

use crate::StoreError;

const ENTRY: &str = "library.json";

/// Reads a library file; a file not there yet is an empty library.
pub fn read_library(path: impl AsRef<Path>) -> Result<Library, StoreError> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(Library::default());
    }
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(path)?)).map_err(|e| StoreError::Format(format!("{}: {e}", path.display())))?;
    let mut text = String::new();
    zip.by_name(ENTRY).map_err(|e| StoreError::Format(format!("{}: {ENTRY}: {e}", path.display())))?.read_to_string(&mut text)?;
    serde_json::from_str(&text).map_err(|e| StoreError::Format(format!("{}: {ENTRY}: {e}", path.display())))
}

/// Writes a library file, beside it first and then swapped in.
pub fn write_library(path: impl AsRef<Path>, library: &Library) -> Result<(), StoreError> {
    let path = path.as_ref();
    let beside = path.with_extension("zdlib.saving");
    {
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&beside)?));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(ENTRY, options).map_err(|e| StoreError::Format(e.to_string()))?;
        let text = serde_json::to_string_pretty(library).map_err(|e| StoreError::Format(e.to_string()))?;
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
        let item = |note: &str| LibraryItem { name: "Site densities".into(), note: note.into(), revision: 0, saved: String::new(), body: LibraryBody::ParameterTable { table: ParameterTable::default() } };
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
}
