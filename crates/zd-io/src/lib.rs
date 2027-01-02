//! Import and export for the Zovlyn Pit Design Engine.
//!
//! Reads triangulations and strings from DXF, Vulcan triangulations (one by one, or by the thousand
//! from folders and zips), strings and meshes from Deswik drawings, solids, strings and attributes from Spry projects, strings from CSV, regular grids from XYZ/CSV text and Vulcan grids, and
//! writes DXF R12 and CSV strings. Saves and opens projects
//! as one `.zdp` file of Parquet tables (decision 0058), and opens older `<name>.zdproj/` folders. Coordinates stay f64 from file to engine and back
//! out. Every clean-up or conversion done on the way in (welding, dropped faces, arcs to chords,
//! nulls) is counted in the import log; nothing is fixed silently.

mod bundle;
mod deswik;
mod dxf;
mod error;
mod library;
mod mesh_files;
mod migrate;
mod seam;
mod spry;
mod stamp;
mod store;
mod string_csv;
mod text;
mod value_match;
mod vulcan;
mod vulcan_tri;
mod xyz;
mod zdp;

use std::path::Path;

pub use bundle::{is_zip, write_bundle};
pub use library::{ZDLIB_VERSION, library_of, read_library, write_library};
pub use deswik::{DESWIK_LEVELS, DeswikDrawing, DeswikLayer, DeswikLog, DeswikMesh, DeswikString, list_deswik_layers, parse_deswik_layer, read_deswik_layers};
pub use dxf::{ARC_SAGITTA, DxfDrawing, DxfEntity, DxfLog, DxfString, format_dxf, parse_dxf, read_dxf, write_dxf, write_dxf_3dfaces};
pub use error::IoError;
pub use mesh_files::{MeshFile, MeshSelection, find_mesh_files};
pub use migrate::{MIGRATIONS, Migration, Rewrite, Stored, migrate, steps_problem};
pub use seam::{
    DefinedHorizon, FolderCheck, LinkCheck, LinkedGrid, SeamDefinition, StackGrids, check_links, fingerprint_file, format_seam_definition, parse_seam_definition,
    read_linked_grid, read_linked_surface, read_seam_definition, read_stack_grids, write_seam_definition,
};
#[cfg(feature = "spry-fixtures")]
pub use spry::fixtures as spry_fixtures;
pub use spry::{NODE_LEVELS, SPRY_LEVELS, SpryContents, SpryLayer, SpryLog, SpryMesh, SpryProject, SpryRead, SpryString, SprySolidField, list_spry, read_spry, unpack_spry_blob};
pub use stamp::{licence_stamp, set_licence_stamp};
pub use store::{Opened, ProjectStore, SaveReport, StoreError};
pub use value_match::{Tolerance, ValueMatch, parse_value_match, read_value_match};
pub use string_csv::{CsvLog, CsvString, CsvStrings, format_csv_strings, parse_csv_strings, read_csv_strings, write_csv_strings};
pub use vulcan::{ELEVATION_VARIABLES, VulcanGrid, VulcanLog, VulcanSeam, VulcanSurface, parse_vulcan_grid, read_vulcan_grid, read_vulcan_seam, vulcan_grid_name};
pub use vulcan_tri::{VulcanTriLog, VulcanTriangulation, parse_vulcan_triangulation, plain_triangulation_bytes, read_vulcan_triangulation};
pub use xyz::{GridImport, XyzLog, XyzOptions, parse_xyz_grid, read_xyz_grid, write_xyz_grid};
pub use zdp::{
    Container, EncodeCache, FolderContainer, FolderLink, LockInfo, MemoryContainer, ReadProject, SavedFile, Snapshot, WriteReport, ZDP_FORMAT, ZDP_VERSION, ZdpStore, encode_project,
    project_differences, read_project, write_project,
};

/// What a surface file turned out to hold.
#[derive(Debug, Clone)]
pub enum SurfaceImport {
    Triangulation(DxfDrawing),
    Vulcan(VulcanTriangulation),
    /// A Vulcan elevation grid (roof, floor or topography).
    VulcanGrid(VulcanGrid),
    Grid(GridImport),
}

/// Reads a surface by file extension: `.dxf` as the triangulation of its 3DFACEs and polyface
/// meshes; `.00t` as a Vulcan triangulation; `.srg`, `.sfg` and `.tpg` as a Vulcan elevation grid (roof,
/// floor, topography); `.xyz`, `.csv`, `.txt` and `.asc` as a regular grid.
pub fn read_surface(path: &Path) -> Result<SurfaceImport, IoError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "dxf" => Ok(SurfaceImport::Triangulation(read_dxf(path)?)),
        "00t" => Ok(SurfaceImport::Vulcan(read_vulcan_triangulation(path)?)),
        "srg" | "sfg" | "tpg" => Ok(SurfaceImport::VulcanGrid(read_vulcan_grid(path)?)),
        "xyz" | "csv" | "txt" | "asc" => Ok(SurfaceImport::Grid(read_xyz_grid(path, &XyzOptions::default())?)),
        _ => Err(IoError::Unsupported(format!("no surface reader for '.{ext}' files"))),
    }
}
