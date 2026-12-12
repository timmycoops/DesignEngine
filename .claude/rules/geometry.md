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
  PIT B (counts only) reported first. The values disagree between files today by history, not by design.
