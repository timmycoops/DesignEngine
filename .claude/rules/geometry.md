---
paths:
  - "crates/zd-geom/src/**"
---

# Geometry: tolerances

- **Every tolerance is in `crates/zd-geom/src/tol.rs`** (`docs/decisions/0128-tolerances-in-one-place.md`): a distance,
  area, volume, angle or share under which two things are the same, or one of them nothing, because of rounding. A new
  one goes there, in its group, named for the file that uses it, and the file takes it with `use crate::tol::… as …`;
  a test in `tol.rs` fails otherwise. What a tool is built to reach, clear or limit (a run-out, a mitre limit, how near
  a click must be) stays with the tool.
- **A tolerance's value changes only on Tim's say**, a group at a time, with what moved on the synthetic cases and on
  PIT B (counts only) reported first. The values disagree between files today by history, not by design.
