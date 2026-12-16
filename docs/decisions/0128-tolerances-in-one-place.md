# 0128 — Every tolerance the geometry works to is kept in one place, each with the value it had, and a ring's area and a point in a ring are written once; bringing the ones that disagree to one value is a later step, each value agreed first

Date: 2026-12-12 · Status: accepted (Tim, 2026-12-12: "Yes agree - go for it", to the order of the review's structural
items; this is the first step of the third, "plan geometry and tolerances in two steps"; step two's values, Tim,
2026-12-15: "I agree", to a micron and the four calls under Step two)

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

## Step two: the values

Agreed by Tim on 2026-12-15, before any value moved.

1. **Rounding in the arithmetic is a micron (1e-6 m)**, for two points being one, two places along a line being one,
   and a height being on a target. It is the value most of each group already held. A northing of 7,500,000 m is
   held to about a nanometre, so a nanometre's tolerance on mine grid coordinates asks two corners worked out two
   ways to be exactly equal. The finest detail seen in real solids is hundredths of a millimetre (0053), ten times
   coarser than a micron. Eleven tolerances were to move: seven for points (five from a nanometre, two from a tenth
   of a micron), two for places along a line (from a nanometre) and two for heights (from a tenth of a micron).
   Eight did, two did as distances only, and the drape did once the reason it folded a face was fixed: see Built.
   `tol.rs` names the value once, `ROUNDING`, and a group brought to it takes it from there.
2. **The seven at a millimetre stay**, because each covers something other than the arithmetic: the weld of a
   face's pieces and the two road tolerances tied to it (0049); a vertex on a bounding string and strings at one
   height where a triangulation takes strings from files written to three decimals; the least piece of an offset;
   the least width of a berm.
3. **The other three groups don't change**: a piece this small is nothing, two directions are one, and how far a
   check may be out. Within each, the values agree already or measure different things.
4. **A pull request a group, smallest first:** heights, then places along a line, then points. Each is run on the
   synthetic tests and on every project here, the client ones by counts only: each project's recorded design runs
   are run again by the build before and by the change, and what each made is compared. What moved is reported
   before it merges. The points group goes last because of the crossings tolerance: a crossing shallower than a
   micron stops counting as one.

Tried before the say, on the 1,090 geometry and command tests: with all eleven at a micron, and with each alone,
every test passes. Everything taken to a nanometre instead fails four wall and road tests, on corners a hair apart
and roads on a wandering wall no longer one sheet.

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

**How step two is checked on real projects** (2026-12-15). A program outside the repo opens each project here, the
same 23 files and 17 folders the table work was checked on, and runs each recorded design run again with the
parameters the run log holds: 1,496 runs of 23 commands (walls by step and by projection, face joins, slices by
faces, solids between surfaces, cuts by seams, benches, polygons and surfaces, strings draped, offset, redrawn and
edited). Each run is undone before the next, so every run reads the project as it was saved. It is built against the
build before and against the change, and what each makes is compared object by object: corners and triangles
counted, every coordinate to the last bit, validity flags, volume and area. Counts only are printed. Of the 1,496
runs, 1,351 run again and 145 are refused, the same way by every build (a name already taken, for the most part).
They make 113,959 objects in about 15 minutes.

Two runs of the same build are not the same to the last bit: 177 of the 113,959 objects have every corner the same
and their triangles listed in another order, their volumes and areas the same to 3e-14 and 1.6e-14 of themselves.
That is the floor a change is judged against.

**Step two, heights** (2026-12-15). `tol.rs` names `ROUNDING`, a micron, once, and the heights group takes it:
`ROAD_ON_TARGET` and `WALL_ON_TARGET` move from a tenth of a micron; `DRAPE_ON`, `RAMP_ON_TARGET` and
`ORIENT_ON_SURFACE` held it already. `TIN_SAME_HEIGHT` stays at a millimetre and its note says why.

Tests, at mine grid coordinates: a string 0, 0.5 and 0.9 microns under a flat target at RL 100, open and closed, has
no wall to make, where a tenth of a micron's tolerance made a wall half a micron high with its corners in pairs half
a micron apart; a centimetre under, a 45 degree wall has its crest at RL 100 a centimetre out, to 1e-8 m. A road's
wall-side edge ending 0.5 microns under a flat surface at RL 110 is left as it is, where it was carried on five
microns; a centimetre under, at 10 %, it is carried on 0.1 m to RL 110, to 1e-8 m. Both fail at the old value. The
engine's 1,478 tests pass.

On the projects: nothing moved. Every corner of every one of the 113,959 objects is the same to the last bit as the
build before made it; 188 objects list their triangles in another order, against 177 between two runs of the build
before, with volumes and areas to the same 3e-14 and 1.5e-14. No run is refused by one build and not the other.

**Step two, places along a line** (2026-12-15). The group takes `ROUNDING` through `ONE_PLACE`.
`STRING_CUT_AT_A_VERTEX` moves from a nanometre; the five at a micron held it already; `STRING_LEAST_PIECE` stays at
a millimetre and its note says why.

`STRING_REDRAWN_SAME` was doing two jobs, and only one was a distance. As a plan distance (a redrawn stretch's end
on the vertex beside it) it moves from a nanometre to a micron. As a place along the string counted in vertices, a
share of a segment, it keeps a nanometre under its own name, `STRING_REDRAWN_AT_A_VERTEX`, with the shares: a micron
of a share is a millimetre on a kilometre's segment.

The first run on the projects showed what the wider value would do to a redraw: it merged points within the
tolerance over the whole string, so one redraw of the five recorded here dropped four vertices of 731 that were
nowhere near the stretch redrawn. A redraw now merges only where the new stretch goes in: a point drawn twice, and
an end that lands on the vertex beside it, which is kept as it was at both ends. The rest of the string is left as
it was, two vertices at one place included; before, those were dropped as well, wherever they were.

Tests, at mine grid coordinates: a line across 0, 0.5 and 0.9 microns short of a vertex, and half a micron past it,
cuts a graded string at the vertex, each part with the vertex exactly and no stub; a centimetre short, the cut is at
49.99 m and RL 104.999, to 1e-9 m. A stretch redrawn from 0, 0.5 and 0.9 microns past a vertex starts at that
vertex, kept as it was, and one coming back half a micron short of a vertex ends at it; a centimetre past, both are
there. Two vertices half a micron apart, and two at one place, outside the stretch redrawn are all still there. The
cut and the redraw's start fail at the old value. The engine's 1,481 tests pass.

On the projects, against the heights change: nothing moved. Every corner of every one of the 113,959 objects is the
same to the last bit, the five redraws included; 164 objects list their triangles in another order, as between two
runs of one build.

**Step two, points** (2026-12-15). The group takes `ROUNDING` through `ONE_POINT`, all but the drape. Six move:
`ROAD_AT_VERTEX` from a tenth of a micron, and `RAMP_SAME_POINT`, `STRIPS_SAME_POINT`, `CROSSINGS_COINCIDENT`,
`WALL_NEAR` and `FILLET_SAME` from a nanometre. The seven at a micron held it already; `FACE_SHEET_WELD` and its two
road tolerances stay at a millimetre.

`FILLET_SAME` was doing two jobs, as the redraw's tolerance was. As a distance (a corner written twice is one corner)
it moves to a micron. As an angle, how far a corner must turn past the limit, it keeps 1e-9 rad under its own name,
`FILLET_TURNS_PAST`, with the sines and shares.

`DRAPE_SAME` does not move. Each of the seven was run alone at a micron on every project's recorded face runs (384
runs, 23,878 objects). At a micron the drape of a sheet on its grid left 270 faces with fewer corners (760 of 4.57
million), every corner that stayed where it was, and nine faces of the Grid template projects each with a sliver
20 m long written twice, folded back on itself: two edges shared by four triangles where at a tenth of a micron there
are none. So it stays at a tenth of a micron, its note says why, and it moves once a face no longer folds there.

What each of the other six does alone, on the same 384 runs:

- `ROAD_AT_VERTEX`, `RAMP_SAME_POINT`, `STRIPS_SAME_POINT`, `FILLET_SAME`: nothing, to the last bit.
- `WALL_NEAR`: 467 faces and lines with a corner moved, the most 1.34 microns (143 by under a micron, 324 by 1 to
  1.34); 144 with another number of corners or triangles (88 with fewer, 56 with more; 465,406 corners become
  465,363 and 553,136 triangles 553,224); the most an area moves is 2.3e-11 as a share. On one face of 69,142
  triangles and 744,532 m2, written out at both values: 484 corners move by under a micron, about twenty are placed
  otherwise where the wall's edges close on each other, and the area differs by 0.00002 m2. Eight faces have one more
  edge on their outline. No face gains an empty triangle, an edge shared by three or a crossing.
- `CROSSINGS_COINCIDENT`: no corner or triangle moves. Eight faces of the Grid template projects that are said to
  cross themselves at a nanometre are not said to at a micron: the crossing is shallower than a micron. Each already
  has three empty triangles and five edges shared by three or more, and is still said to have them.

Tests: a triangle pierced half a micron deep is no crossing at the finest tolerance, one 2 microns deep and one a
centimetre deep each are, the last at its known place; a corner written twice half a micron apart is filleted as one
corner, every vertex of the arc 20 m from its centre to 1e-6 m, and a centimetre apart as two. Both fail at the old
value. `WALL_NEAR`, `RAMP_SAME_POINT`, `STRIPS_SAME_POINT` and `ROAD_AT_VERTEX` have no test of their own at a micron:
they are checked by the tests there already and by the projects. The engine's 1,483 tests pass.

On the projects, the six together against the places along a line change, 1,496 runs and 113,959 objects: what
`WALL_NEAR` and `CROSSINGS_COINCIDENT` do alone, and nothing else. It is all in face runs (`face.project`,
`face.step`), in six projects: the four Grid template ones, the large pit (one face) and one client project (35 faces
with a corner moved by 1.34 microns at most, none with other counts or flags). No solid moved: every cut, slice and
solid between surfaces is the same to the last bit, bar the 205 that list their triangles in another order as two
runs of one build do. The most a volume differs is 3.1e-14 as a share, as on `main`.

**Step two, the drape** (2026-12-15, Tim: "Find why the face folds at a micron", then "Yes, go ahead"). `DRAPE_SAME`
takes `ONE_POINT`, so every rounding tolerance for points is a micron.

Why a face folded there at a micron. The drape cuts a face triangle that lies on a grid into the pieces of the
grid's triangles under it, makes corners of a piece within `DRAPE_SAME` of each other one, and then asks whether the
pieces add up to the triangle: if not, the grid does not cover it and it is left as it was. On the Grid template
project a face has a sliver 30 m long and 2.5 mm wide at one end. Where its two long edges cross a grid line 9 mm
from its tip they are 0.9 microns apart, so at a micron a piece 13 m long lost that end, and the pieces came 9.5e-6 m2
short (twice the area) against 1e-6 allowed; at a tenth of a micron they are 1e-9 short. The sliver was taken as not
covered and left as a chord between two draped neighbours, fanned from its middle to the corners its edges gained;
the two of those nearest the tip are within the weld's micron, and welded they made the two fan triangles there one
triangle, written twice and facing opposite ways.

The fix is in the cover, not the tolerance: `clip` now gives the plan area a face triangle and a grid triangle share,
measured before corners are made one and about the piece's own corner (mine grid coordinates multiplied together
lose an area this small), and the cover is the sum of those. Which triangles are draped no longer depends on
`DRAPE_SAME`.

Test, at mine grid coordinates on a grid bent at every line (RL 100 + 0.0005 x2): a sliver 30 m by 2.5 mm, its tip
8 mm past a grid line so its edges are 0.67 microns apart there, between a triangle to its north and one to its
south. All three are draped and none left or fanned; every corner is on the grid to 1e-9 m; no triangle is written
twice; the plan area is the three triangles' own to 1e-6 m2; it is one sheet. With the cover measured as before, the
sliver is left and fanned, and a corner of the fan is off the grid. The engine's 1,484 tests pass.

On the projects, `main` against the fix with the drape at a micron: every recorded face run (396 run again, 22
refused by both builds) of 29 project files and 17 folders, 26,026 objects, counts only. The drape is called nowhere
else, so no other run can move. 25,750 objects are the same to the last bit. 276 faces have fewer corners and
triangles, none more: 4,710,902 corners become 4,710,145 and 8,982,911 triangles 8,981,397. In those faces 805
corners are gone and 48 are placed anew, 0.52 m from an old corner at most. No face's area differs by more than
2.1e-16 as a share, no validity flag differs on any object, and no face gains or loses a triangle written twice. The 276 are in
fifteen projects: the four Grid template ones, three large mines (two faces each) and eight client projects. The
face runs took 763 s on `main` and 741 s on the fix.

**Step two, the faces with a triangle written twice** (2026-12-16, Tim: "Fix the twenty faces the stitch writes
twice"). Traced on the Grid template project, the twenty had two causes, and neither was the stitch.

Eight of them, the weld. A face's weld sorts corners into cells a tolerance wide and looks in the cells round a
corner for one within the tolerance. It kept one corner a cell. Two corners in one cell can be further apart than
the tolerance, corner to corner of it: here 1.13 microns, where a sliver's long edges cross a grid line. Each put the
other out of the cell, so the next triangle to bring the same two corners found neither and got two more: four
corners where there are two, and triangles that share an edge sharing nothing. The stitch then found the copies
lying on an open edge, split a triangle at them and wrote one already there. The weld now keeps every corner in a
cell (`weld_within` in `face.rs`). The engine's other welds (imports, joined faces, surfaces from strings, polygons,
the self-union) already did.

Twelve of them, a fold. Where a road's entrance moves a wall's toe back, the toe can land on the foot of the wall
below, where that wall is low (0.4 m here, running out to nothing in 25 m). The lower wall is built from that foot up
to its crest, and the berm on it from the crest back down to the toe above, which is the same foot: the same
triangles, one to three of them, from two parts of the face. One more showed only after the stitch had split the
lower wall's triangle at a corner of the berm. The two are a fold with nothing in it, not part of the face. A face's
sheet now loses every triangle it holds twice, both of them, after the weld and again after the stitch, and stitches
again if any went (`without_folds`); of three the same, one stays, as where the wall above has the lower wall's
batter and covers the same ground itself. The face counts them (`Face::folded`) and its line of the run's report
says so: "4 triangles two of its parts both had, a fold with nothing in it, taken out".

Tests: two corners 1.27 microns apart in one cell of the weld, brought by two triangles, come out as two corners
and a shared edge; a berm, a wall 1 m high, the berm on it built back down to the foot and a wall above standing on
that foot make one sheet of 100 m2 to 1e-9 with the four folded triangles gone; and the same with the toe above
leaving the crest a metre short of its end, where the fold shows only after the stitch, comes out √2 m2 less than
its parts add up to, to 1e-9, one sheet with no triangle in it twice, with the wall above at either batter. The
engine's 1,486 tests pass.

On the projects, `main` against the fix: every recorded face run (396 run again, 22 refused by both builds) of 29
project files and 17 folders, 26,026 objects, counts only. A face's sheet is made nowhere else, so no other run can
move. 25,991 objects are the same to the last bit. 35 faces have fewer corners or triangles and none more (868,237
corners become 868,186 and 1,684,957 triangles 1,684,830), and no corner of any object moves:

- the eight of the weld: 3 corners, 9 triangles and 6 open edges fewer each, the area the same to 3.4e-12 as a
  share; the edges two triangles too many shared go from 5 to 0 and the triangles of no area from 3 to 0;
- the twelve of the fold: 1 corner and 4 triangles fewer each, the area 9.9e-7 less as a share (the fold's own); the
  edges two triangles too many shared go from 3 to 0. Three edges wound against each other and one triangle of no
  area stay in each, not traced;
- fifteen faces of six client projects, the weld again: one corner fewer (two copies made one), one triangle fewer
  or none, and 3 or 4 fewer open edges each, where a pinhole in the sheet has closed; the area the same to 1.2e-15.
  None had a triangle written twice.

Triangles written twice go from 40 in 20 faces to none in any. The face runs took 737 s on `main` and 626 s on the
fix.

**Step two, what the fold left and a sliver's tip** (2026-12-16, Tim: "Trace what's left on the twelve fold faces",
then "Fix both if the trial clears them"). Two faults, traced on the Grid template project.

The twelve Strip 1 faces, the rest of the fold. The three edges wound against each other and the triangle of no area
were one triangle. Where the lower wall runs out to nothing on the toe above, the berm on it goes on past the fold as
a triangle 30 m long with its three corners in a line along that toe. It belongs to the berm coming back over the
lower wall, so it lies the other way up to the sheet, and with the fold gone its three neighbours each ran an edge
the same way as it did. A triangle with its corners in a line (one within the weld of the side opposite) on an edge
of a fold taken out now goes with the fold, and the stitch gives the wall above the corner it held
(`without_folds`). The run's line counts it: "5 triangles of a fold with nothing in it taken out, where two of its
parts are built over the same ground".

The twelve Strip 5 faces, a sliver's tip. Each had an edge three triangles shared and two triangles with a corner
twice. A triangle 30 m long and 1.2 mm wide is laid on its grid in pieces, and the piece at its tip ended where the
sliver's two long sides were worked out to cross. They're all but parallel, so the crossing came out 1.07 microns
along from the tip, past the weld, and the piece had a corner of its own beside the one its neighbours have. A corner
of a face triangle inside a grid triangle is now that corner exactly (`clip` in `drape.rs`). The two triangles with a
corner twice came after, from the stitch: it left out an open edge's own two ends when looking for corners on it, but
not the triangle's third corner, and split the sliver at itself. It leaves out all three now (`stitch` in
`strips.rs`), which is never a split worth making.

Tests: a berm, a lower wall running out halfway along a 20 m toe, the berm on it and the wall above make one sheet of
200 m2 to 1e-9 with three triangles gone, every inside edge run once each way and no triangle of no area; a sliver
with its third corner half a micron off its long side is not split there; and the Strip 5 sliver's tip comes out of
its grid triangle to the last bit. Each fails on the code as it was. The engine's 1,489 tests pass.

On the projects, `main` against the fix: every recorded face run and slice by faces (465 run again, 57 refused by
both builds) of 29 project files and 17 folders, 27,265 objects, counts only. No string, solid or joined face
changes; a slice run again cuts with the faces as the project holds them, so no slice by a face made by the fix was
tried. Of 2,741 faces:

- 59 had edges wound against each other or shared by three triangles, or triangles of no area: the 24 above and 35
  faces of one client project. None has any now, and each has as many open edges as before. The twelve Strip 1 faces
  keep their counts, one triangle of the fold gone and the wall above split in its place.
- 50 have fewer corners and triangles, a sliver's tip made one corner: the twelve Strip 5 faces and one face in each
  of three large mines 1 corner and 2 triangles, the 35 client faces 3 corners and 6 triangles.
- 1,762 have corners moved, 1,169,736 of 34,849,436, the furthest 0.76 microns: a face's own corner put back where it
  was instead of where two of its sides were worked out to cross. No face's area differs by more than 3.8e-12 as a
  share.

201 objects hold the same triangles in another order, which `main` run twice does too. The runs took 1,362 s on
`main` and 1,379 s on the fix.

## Known limits

- Tolerances written as bare numbers in the code are not covered: about 128 small numbers (1e-6, 1e-9 and the like)
  stand in 26 files outside their tests. Many are guards against dividing by nothing, not tolerances; sorting them is
  part of step two.
- The test stops reading a file at its first `#[cfg(test)]`, and sees only `f64` constants with a plain number.
- The command layer's default welding tolerances (0.001 m for solids, seams and surfaces, 0.1 m for faces) are
  parameters a planner sets, not rounding, and stay where they are.
- A redraw no longer drops two vertices at one place outside the stretch redrawn. Nothing here did so in the five
  redraws recorded.
- A fold is taken out where two parts of a face give the same triangles; the walls are still built that way. Two
  parts over the same ground with different triangles (a wall above at the lower wall's batter, before the stitch
  gives it the lower wall's corners) are not found, and a fold the drape's own weld makes is not looked for.
- A face triangle left off its grid between two draped ones is fanned from its middle to the corners its edges
  gained, and two of those within the weld's micron of each other still make one triangle written twice. The drape's
  fix stops a covered sliver being left; one left for another reason (the grid does not cover it, or it is more than
  half a metre off) could still fold so.
- A face that crosses itself by less than a micron is no longer said to. Nothing here that reached a cut did.
- Two runs of one build list some solids' triangles in another order (177 of 113,959 objects here), with every
  corner the same. A project saved twice from the same runs is then not the same file to the byte. Found by step
  two's check and not looked into.
- Step two's check runs each recorded run on the project as it was saved, not as it was when the run was first made,
  and 145 of the 1,496 are refused there by every build.
- Left for step two, each a small change to results: four area routines that multiply coordinates as they are
  (`between` and `halfspace` work about a local origin already; `blocks` and `string` are used mostly for which way
  round a ring runs); three point-in-ring routines that do the sum in another order (`compare_surfaces`,
  `string_cut`, `halfspace`); and the six routines for two segments crossing (`string`, `string_cut`, `face`,
  `polygons`, `section_snap`, `tin`), which differ in what they return and in how near an end counts as touching.
