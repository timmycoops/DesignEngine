# 0128 — Every tolerance the geometry works to is kept in one place, each with the value it had, and a ring's area and a point in a ring are written once; bringing the ones that disagree to one value is a later step, each value agreed first

Date: 2026-12-12 · Status: accepted (Tim, 2026-12-12: "Yes agree - go for it", to the order of the review's structural
items; this is the first step of the third, "plan geometry and tolerances in two steps")

## Why

The review of 10 December found the geometry crate's tolerances written file by file: 97 private constants across
`zd-geom`, the same name holding different values in different files. "Two points are one point" was 1e-6 m in the
walls, roads and polygons and 1e-9 m in the ramps and strips; "a height is on the target" was 1e-7 m in the walls
and roads and 1e-6 m in the ramps. Nobody chose those differences: each file was written to its own case. A corner
one tool calls the same point another can call two, and where two tools meet (a road on a wall, a face cut through
a solid) that is where slivers and missed joins come from.

The plan geometry under them was written over and over as well: a ring's signed area nine times, a point inside a
ring seven times, two segments crossing six times.

Making them agree changes results, so it can't be done in one go or on anyone's guess.

## Decision

1. **One module, `zd-geom/src/tol.rs`, holds every tolerance.** A tolerance is a distance, area, volume, angle or
   share under which two things are taken to be the same, or one of them nothing, because of rounding in the
   arithmetic or in the data: a millimetre or finer, a share of one in a thousand or finer.
2. **What a tool is built to reach, clear or limit stays with the tool.** A run-out of 200 m, a mitre of four
   widths, how near a click must be to a vertex: those are the tool's design, not rounding. 45 of the 97 constants
   are of that kind and did not move.
3. **Step one moves, and changes nothing.** Each of the 52 tolerances keeps its value and its note, is named for the
   file that uses it (`ROAD_SAME_POINT`, `RAMP_SAME_POINT`), and the file takes it back under its old name. No line
   that uses a tolerance changed.
4. **They are grouped by what they decide**, so the ones that disagree sit side by side:

   | What it decides | Tolerances | Values today |
   |---|---|---|
   | Two points are one point (m) | 17 | 1e-6 (7), 1e-9 (5), 1e-3 (3), 1e-7 (2) |
   | A point is on a line, an edge or a string, in plan (m) | 6 | 1e-6 (5), 1e-3 (1) |
   | Two places along a line are one place | 8 | 1e-6 (5), 1e-9 (2), 1e-3 (1) |
   | A height is on a surface or a target (m) | 6 | 1e-6 (3), 1e-7 (2), 1e-3 (1) |
   | A piece this small is nothing | 6 | 1e-6 m³ (3), 1e-6 m² (1), 1e-6 m (1), 1e-3 m (1) |
   | Two directions are one (sines, shares) | 5 | 1e-9 (2), 1e-3 (2), 1e-20 (1) |
   | How far a check may be out, as a share | 4 | 1e-6 (2), 1e-4 (1), 1e-3 (1) |

   Not every difference is a fault: the millimetre a face's pieces are welded at (0049) is meant, and a place along a
   string counted in vertices is not a distance in metres.
5. **Step two brings a group to one value, a group at a time, and only on Tim's say for each value.** Each change is
   run on the synthetic cases with known answers and on PIT B (counts only), and what moved is reported before it
   merges.
6. **A new tolerance goes in `tol.rs`, in its group.** A test in that file reads the crate's source and fails if a
   constant of a millimetre or finer is written anywhere else outside a file's tests.
7. **A ring's signed area and a point in a ring are written once, in `zd-geom/src/plan.rs`**, the area worked about
   the ring's first corner so mine grid coordinates lose nothing in the products. In step one only the files whose
   arithmetic was already exactly that use it; a file that does the same sum in another order keeps its own until
   step two, because the change moves its answer in the last digit, and a point lying on an edge can then fall the
   other way.

## Built

**Step one** (2026-12-12). `tol.rs` with the 52 tolerances in seven groups, moved by a script from 26 files; each
file now has `use crate::tol::… as …` where the constant stood. Checked after the move: 52 constants removed, 52
taken back by name, every value the same text as before, and no other line of the crate changed but `mod tol;`.
Four tolerances were written inside functions with no note (`face.rs`, `road.rs`, `string.rs`, and `fillet.rs`'s
`SAME`); they are in `tol.rs` with a note saying where they are used.

Tests: `every_tolerance_is_kept_here` in `tol.rs`; one tool constant of a millimetre (`SPLIT_AT_VERTEX`, how near a
click must be) is named in it as kept on purpose. Every other engine test passes unchanged, which is the check that
no result moved.

**Plan geometry, step one** (2026-12-12). `plan.rs`: `signed_area`, `signed_area_by` (a ring of indices into a list
of points) and `inside`, for points with or without a height. Five of the nine area routines (`polygon_ops`,
`polygons`, `strips`, `tin`, `trim_in_plan`) and four of the seven point-in-ring routines (`blocks`, `polygons`,
`tin`, `rule`) were the same arithmetic in the same order and now use it; 85 lines went. Tests in `plan.rs`, at mine
grid coordinates, each answer exact: a 30 m by 20 m pad is 600 m² anticlockwise and −600 m² clockwise; a right
triangle with legs of 12 m and 5 m is 30 m² at any RL; a ring of indices has its points' area; nothing and a line
have none; points a millimetre inside and outside a pad; a point in a notch 10 m by 15 m is outside, the ring is
450 m², and either way round holds the same points.

## Known limits

- Tolerances written as bare numbers in the code are not covered: about 128 small numbers (1e-6, 1e-9 and the like)
  stand in 26 files outside their tests. Many are guards against dividing by nothing, not tolerances; sorting them is
  part of step two.
- The test stops reading a file at its first `#[cfg(test)]`, and sees only `f64` constants with a plain number.
- The command layer's default welding tolerances (0.001 m for solids, seams and surfaces, 0.1 m for faces) are
  parameters a planner sets, not rounding, and stay where they are.
- Left for step two, each a small change to results: four area routines that multiply coordinates as they are
  (`between` and `halfspace` work about a local origin already; `blocks` and `string` are used mostly for which way
  round a ring runs); three point-in-ring routines that do the sum in another order (`compare_surfaces`,
  `string_cut`, `halfspace`); and the six routines for two segments crossing (`string`, `string_cut`, `face`,
  `polygons`, `section_snap`, `tin`), which differ in what they return and in how near an end counts as touching.
