---
paths:
  - "crates/zd-geom/src/**"
---

# Geometry: tolerances and plan geometry

- **Every tolerance is in `crates/zd-geom/src/tol.rs`** (`docs/decisions/0128-tolerances-in-one-place.md`): a distance,
  area, volume, angle or share under which two things are the same, or one of them nothing, because of rounding. A new
  one goes there, in its group, named for the file that uses it, and the file takes it with `use crate::tol::… as …`;
  a test in `tol.rs` fails otherwise. What a tool is built to reach, clear or limit (a run-out, a mitre limit, how near
  a click must be) stays with the tool.
- **A ring's signed area and a point in a ring are in `crates/zd-geom/src/plan.rs`**, the area worked about the ring's
  first corner. New code uses them. The older copies still in `between`, `blocks`, `halfspace`, `string`,
  `compare_surfaces` and `string_cut`, and the six segment-crossing routines, move there in step two (0128), since each
  move changes an answer in the last digit.
- **A tolerance's value changes only on Tim's say**, a group at a time, with what moved on the synthetic cases and on
  the client projects (counts only) reported first.
- **Rounding in the arithmetic is a micron, `tol::ROUNDING`** (0128, step two, Tim 2026-12-15): two points being one,
  two places along a line being one, a height being on a target. A group brought to it names it once and its
  tolerances take it from there; a new tolerance of that kind takes its group's value, not a number of its own. A
  tolerance of a millimetre covers something else (the face weld of 0049, data written to three decimals, a least
  piece or width) and its note says what. Heights, places along a line and points are done, the drape included. A
  tolerance used as a distance in one place and as something else in another (a share of a segment, an angle) is
  two tolerances. A weld that sorts corners into cells keeps every corner in a cell: two can share one and be
  further apart than the tolerance.
