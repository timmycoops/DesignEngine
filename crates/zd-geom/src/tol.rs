//! Every tolerance the geometry works to, in one place (decision 0128).
//!
//! A tolerance here is a distance, area, volume, angle or share under which two things are taken to be the same, or one
//! of them nothing, because of rounding in the arithmetic or in the data: a millimetre or finer, a share of one in a
//! thousand or finer. What a tool is built to reach, clear or limit (a run-out of 200 m, a mitre of four widths, how
//! near a click must be) is the tool's own and stays with it.
//!
//! Each is named for the file that uses it and has the note it had there; the file takes it back under its old name.
//! Moving them changed no result. They are grouped by what they decide, so the ones that disagree sit side by side:
//! bringing a group to one value changes results, and is done a group at a time, each value agreed first (step two).
//! A group that has been brought to one value names that value once and each of its tolerances takes it.
//!
//! A new tolerance goes here, in its group, not in the file that uses it: the test at the foot fails otherwise.

/// Rounding in the arithmetic, as a distance (m): a micron. A northing of 7,500,000 m is held to about a nanometre, so
/// anything finer asks two corners worked out two ways to be exactly equal; the finest detail seen in real solids is
/// hundredths of a millimetre (0053), ten times coarser. A group brought to one value takes this one (0128, step two,
/// Tim 2026-12-15); a tolerance of a millimetre covers something else, and says what.
const ROUNDING: f64 = 1e-6;

// Two points are one point (m)

/// The one value for this group where it only covers rounding in the arithmetic: a micron (0128, step two).
const ONE_POINT: f64 = ROUNDING;

/// Points closer than this in plan (m) are one point: well under any tolerance a planner sets, well over the
/// rounding of mine grid coordinates.
pub(crate) const POLYGONS_SAME_POINT: f64 = ONE_POINT;
/// Plan distance under which a road's start is on a toe vertex (m).
pub(crate) const ROAD_SAME_POINT: f64 = ONE_POINT;
/// Plan distance under which two string vertices are one (m).
pub(crate) const WALL_SAME_POINT: f64 = ONE_POINT;
/// How close two points of a face are to be the same point (m).
pub(crate) const FACE_WELD: f64 = ONE_POINT;
/// Points closer than this (m) are the same point.
pub(crate) const SELF_UNION_SNAP: f64 = ONE_POINT;
/// A vertex this close in plan to one already there is that vertex (m).
pub(crate) const VERTICES_ON_A_VERTEX: f64 = ONE_POINT;
/// Used in `across_a_road_end` in `face.rs`, where it was written with no note.
pub(crate) const FACE_ROAD_END_SAME_POINT: f64 = ONE_POINT;
/// Plan points closer than this (m) are one corner.
pub(crate) const DRAPE_SAME: f64 = ONE_POINT;
/// Plan distance within which a road passes through a wall's vertex (m).
pub(crate) const ROAD_AT_VERTEX: f64 = ONE_POINT;
/// Plan distance under which two points are one (m).
pub(crate) const RAMP_SAME_POINT: f64 = ONE_POINT;
/// Corners closer than this (m) are one point, whichever faces they're on.
pub(crate) const STRIPS_SAME_POINT: f64 = ONE_POINT;
/// Faces and points closer than this (m) coincide: rounding, in mine grid coordinates worked about
/// a whole-metre origin. A crossing shallower than this is not a crossing: the finest tolerance a search for
/// crossings is run at.
pub const CROSSINGS_COINCIDENT: f64 = ONE_POINT;
/// Room for rounding on a position (m).
pub(crate) const WALL_NEAR: f64 = ONE_POINT;
/// Vertices of a string to be rounded closer than this in plan are one vertex, and a radius within this of the one
/// asked for is the one asked for (m).
pub(crate) const FILLET_SAME: f64 = ONE_POINT;
/// How close two corners of a face's pieces are to be made one (m), as `face.join` welds a strip's faces (0049). A
/// corner worked out two ways, by a road climbing the wall and by the wall above it, or a wall that only just survives
/// to the crest, lands a hair from itself, and the sliver between the two can fold. A weld, not rounding: kept at a
/// millimetre on purpose, with the two road tolerances below that are tied to it (0128, step two).
pub(crate) const FACE_SHEET_WELD: f64 = 1e-3;
/// How close in plan a corner is to a road's bottom edge, or to an end of it, to be on it: the millimetre a face's
/// pieces are welded at.
pub(crate) const ROAD_ACROSS_GAP: f64 = 1e-3;
/// Used in `across_crest` in `road.rs`, where it was written with no note.
pub(crate) const ROAD_ACROSS_CREST_ON: f64 = 1e-3;

// A point is on a line, an edge or a string, in plan (m)

/// A point from the area work this close in plan to a vertex or an edge of the strings it came from is on it (m). The
/// area work rounds its points far finer than this.
pub const POLYGON_OPS_ON_A_POLYGON: f64 = 1e-6;
/// A grid node this close in plan to the edge of a floor is on it (m), so a block's nodes run to its edges and none is
/// left standing between two blocks.
pub(crate) const MINED_OUT_ON_A_NODE: f64 = ROUNDING;
/// A vertex this close to the straight line through its neighbours is in line with them (m).
pub(crate) const PROJECT_IN_LINE: f64 = 1e-6;
/// How far a vertex's place square across may be from the new line and still go on it (m).
pub(crate) const PROJECT_ON_THE_LINE: f64 = 1e-6;
/// How close to a point a dragged vertex's own segments are taken to touch it (m).
pub(crate) const SECTION_SNAP_TOUCHING: f64 = 1e-6;
/// A grid node this close to the string in plan lies on it, and is kept whichever side is (m).
pub const TRIM_IN_PLAN_ON_THE_TRIM: f64 = 1e-6;
/// A vertex this close to a bounding string's edge in plan is on it, not outside it (m).
pub(crate) const TIN_ON_THE_BOUND: f64 = 1e-3;

// Two places along a line are one place

/// The one value for this group where it only covers rounding in the arithmetic: a micron (0128, step two).
const ONE_PLACE: f64 = ROUNDING;

/// Crossings of a solid closer than this along an edge are one (m).
pub(crate) const RULE_SAME_CROSSING: f64 = ONE_PLACE;
/// Crossings closer together along a line than this are the one crossing, as where a string's vertex lies on it (m).
pub(crate) const STRING_SAME_CROSSING: f64 = ONE_PLACE;
/// A cut this close to an end of an edge is at that end (m).
pub(crate) const STRING_AT_THE_END: f64 = ONE_PLACE;
/// Cuts closer together along a string than this are the one cut, as where a cutting string passes through a vertex
/// and so crosses both segments that meet there (m).
pub(crate) const STRING_CUT_SAME_CUT: f64 = ONE_PLACE;
/// How far a surface's line may run backwards along the section (m): rounding, not a real fold.
pub(crate) const SECTION_FILL_ALONG_TOLERANCE: f64 = ONE_PLACE;
/// A place along a string closer to a vertex than this is that vertex (m).
pub(crate) const STRING_CUT_AT_A_VERTEX: f64 = ONE_PLACE;
/// Where a stretch of a string is redrawn, the new stretch's end this close in plan to the vertex beside it is that
/// vertex (m).
pub(crate) const STRING_REDRAWN_SAME: f64 = ONE_PLACE;
/// A piece of an offset's edge shorter than this, where it's cut at the distance, is the noise of the cut, as at
/// the square end of a band (m): a least piece, not rounding, and kept at a millimetre on purpose (0128, step two).
pub(crate) const STRING_LEAST_PIECE: f64 = 1e-3;

// A height is on a surface or a target (m)

/// The one value for this group where it only covers rounding in the arithmetic: a micron (0128, step two).
const ON_A_HEIGHT: f64 = ROUNDING;

/// A corner within this height of a grid (m) lies on it.
pub(crate) const DRAPE_ON: f64 = ON_A_HEIGHT;
/// A height this near the target is on it (m).
pub(crate) const RAMP_ON_TARGET: f64 = ON_A_HEIGHT;
/// A corner this close to another patch's surface along the ray (m) is on it, and says nothing
/// about which side of it the patch lies.
pub(crate) const ORIENT_ON_SURFACE: f64 = ON_A_HEIGHT;
/// A gap up to the target this small is rounding (m).
pub(crate) const ROAD_ON_TARGET: f64 = ON_A_HEIGHT;
/// A gap up to the target this small is rounding, not height: the string is on the target there. A
/// string registered on a grid and stepped to that same grid is only ever this far off it.
pub(crate) const WALL_ON_TARGET: f64 = ON_A_HEIGHT;
/// Strings this close in height where they cross or touch in plan are at one height there (m): a millimetre, for
/// strings from files written to three decimals. Kept at that on purpose (0128, step two).
pub const TIN_SAME_HEIGHT: f64 = 1e-3;

// A piece this small is nothing

/// A piece with less volume than this (m³) is nothing: a level only touching the solid.
pub(crate) const BENCHES_NOTHING: f64 = 1e-6;
/// A piece with less volume than this (m³) is nothing: a polygon only touching the solid.
pub(crate) const BLOCKS_NOTHING: f64 = 1e-6;
/// A piece with less volume than this (m³) is nothing: a slab only touching the solid.
pub(crate) const LAYERS_NOTHING: f64 = 1e-6;
/// Flaps with less area than this in plan (m²) are left: rounding, not a flap.
pub(crate) const LAYERS_FLAP_AREA: f64 = 1e-6;
/// A triangle with no more area than this in plan (m²) stands upright or is a sliver: it's no floor of its own, and is
/// one with the floor round it.
pub(crate) const MINED_OUT_FLAT: f64 = 1e-9;
/// Ground dug past the starting surface's edge with less area than this in plan (m²) is a block drawn to that edge: a
/// micron along a kilometre of it.
pub(crate) const MINED_OUT_PAST: f64 = 1e-3;
/// Edges shorter than this (m) are a boolean's leftovers, not detail: two of its corners a nanometre apart where two
/// faces meet a third. The finest detail seen in real solids is hundredths of a millimetre (decision 0053).
pub const CUT_TINY_EDGE: f64 = 1e-6;
/// A berm of no width on one edge next to a wider one, which a plane can't quite be (m).
pub(crate) const WALL_LEAST_WIDTH: f64 = 1e-3;

// Two directions are one: sines of angles, and shares

/// A string this straight at a vertex, as the sine of its turn, has no corner there for an offset to keep.
pub(crate) const PROJECT_STRAIGHT: f64 = 1e-9;
/// Walls whose planes are this close to one, as the sine of the angle between them, need no fold between them: they
/// part by less than a millimetre in a kilometre. A wall above a road is parallel to the wall behind it on purpose.
pub(crate) const WALL_ONE_PLANE: f64 = 1e-9;
/// Hips this close to parallel never meet: 1e-10 rad squared.
pub(crate) const WALL_PARALLEL: f64 = 1e-20;
/// How far a string has to turn for two walls to have a hip of their own: the sine of the angle.
pub(crate) const WALL_TURNS: f64 = 1e-3;
/// Under this, as a share of the way out, a hip after a closing goes neither out nor in: its neighbours are back to
/// back.
pub(crate) const WALL_BACK_TO_BACK: f64 = 1e-3;
/// A corner is rounded where it turns more than the angle asked for by more than this (radians): an angle, not a
/// distance. It was one constant with `FILLET_SAME` until step two of 0128.
pub(crate) const FILLET_TURNS_PAST: f64 = 1e-9;
/// Where a stretch of a string is redrawn, a place along the string this close to a vertex, counted in vertices, is
/// that vertex: a share of a segment, not a distance, so not the micron of a place along a line (0128, step two).
/// It was one constant with `STRING_REDRAWN_SAME` until then.
pub(crate) const STRING_REDRAWN_AT_A_VERTEX: f64 = 1e-9;

// How far a check may be out, as a share

/// How much of a wall polygon the triangles may miss.
pub(crate) const WALL_AREA_TOLERANCE: f64 = 1e-6;
/// How far the area filled may stray from the area enclosed, as a share of it.
pub(crate) const SECTION_FILL_AREA_TOLERANCE: f64 = 1e-6;
/// The most the check may disagree, as a share of the volume.
pub(crate) const SELF_UNION_CHECK_SHARE: f64 = 1e-4;
/// The column check's difference from the exact volumes past which it's said (a fraction).
pub const COMPARE_SURFACES_COLUMN_CHECK: f64 = 0.001;

#[cfg(test)]
mod tests {
    /// A constant of this size or smaller, written in a file of its own, is a tolerance that belongs here.
    const SMALL: f64 = 1e-3;
    /// The small constants that stay with their tool, and why.
    const KEPT: [(&str, &str, &str); 1] = [("string_cut.rs", "SPLIT_AT_VERTEX", "how near a click must be, not rounding")];

    #[test]
    fn every_tolerance_is_kept_here() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        let mut files = 0;
        for entry in std::fs::read_dir(&src).unwrap() {
            let path = entry.unwrap().path();
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            if !file.ends_with(".rs") || file == "tol.rs" {
                continue;
            }
            files += 1;
            let text = std::fs::read_to_string(&path).unwrap();
            // A file's tests may hold what they like: mine grid origins, their own tolerances for an answer.
            for line in text.lines().take_while(|l| l.trim() != "#[cfg(test)]") {
                let line = line.trim().trim_start_matches("pub(crate) ").trim_start_matches("pub ");
                let Some(rest) = line.strip_prefix("const ") else { continue };
                let Some((name, value)) = rest.split_once(": f64 = ") else { continue };
                let Ok(value) = value.trim_end_matches(';').replace('_', "").parse::<f64>() else { continue };
                if value <= SMALL && !KEPT.iter().any(|(f, n, _)| *f == file && *n == name) {
                    found.push(format!("{file}: {name} = {value}"));
                }
            }
        }
        assert!(files > 30, "only {files} files read: has the crate moved?");
        assert_eq!(found, Vec::<String>::new(), "tolerances written outside tol.rs");
    }
}
