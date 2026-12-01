# 0114 — Take in again: a table's own solids set beside the design cut again, block by block by name in five groups, what's picked applied as one undo; a table made before 0110 takes its blocks in once; a table's solid says its table and node

Date: 2026-12-01 · Status: accepted (Tim, 2026-12-01: "Yes, all nine" on the Take in plan, Table model workstream 4)

## Why

0110 made a table take its solids in from the design once and read only those, so a redesign changes nothing in it
(Tim, 29 November: "once we import a layer of solids into a table we should then reference those solids for the table").
It left two things for later: bringing a table up to date with a new design when the planner wants to, and the tables
made before 0110, which still follow a design layer and go out of date whenever a design block changes. The Table
model's point 4 also asks that a node shows its solids and a solid its node.

## Decision

The Take in plan's nine decisions, as agreed:

1. **What Take in again reads**: the layers and words the table took its solids in by, kept on its setup from now on
   (`TableSetup.taken_from`: layers, words naming its range Taken in, whether it moved them); for a table taken in
   before, read from its `table.take_in` run. Other layers or words can be given in their place.
2. **Matched by block name**, in five groups with volumes: added (in the design only), gone (in the table only),
   changed in the design (its mesh or one of the design block's attributes differs, and the design block isn't at the
   revision it was taken at), changed in the table (edited on the table's layer since it was taken in: its current
   revision made by anything but taking it in, interrogating it or copying the table), and changed in both. Nothing
   changes until it's applied.
3. **Applied as one undo**: added copied in (moved, for a table that moved its solids in); changed replaced by the
   design's mesh and attributes, keeping attributes only the table's solid has (its interrogated qualities); gone taken
   off; those changed in the table or in both kept as the table has them unless picked.
4. **Interrogate after**, ticked by default, as New table does (the app, 4b).
5. **Entered values** stay on every node whose words are still there, as a run keeps them (0099); values on a node gone
   are listed by the run.
6. **Tables made before 0110** take their blocks in once, by hand, from the Setup: the blocks the setup picks copied onto
   a layer of the table's own, sharing their meshes. Not on open, which would add a layer of copies for every table at
   once; the open notes name the tables that still follow a design layer.
7. **Interrogate with any seam model** (the app, 4b).
8. **A table's solid says its table and node**: `solid_table`, for Properties (the app, 4b).
9. **Commands and Python**: `table.take_in_again` and `table.take_blocks_in`, each one undo; Python `take_in_changes`,
   `take_in_again` and `solid_table`.

## Built

- Workstream 4a (`tables/take-in-again`):
  - `zd_core::TakenFrom` and `TableSetup.taken_from`, written by `table.take_in` (the layers its solids were on, its
    range Taken in, copy or move) and `table.take_blocks_in`, and kept by `table.setup` when a setup saved without it.
  - `zd-commands` `builtin/take_again.rs`: `taken_from` (the setup's, else the take-in run's); `take_in_changes` (the
    five groups, matched by name against the solids the layers and words pick, a name the design has twice said; the
    revision each design solid was taken at read from the last run that took it into this table); `table.take_in_again`
    (applies the ids it's given, each checked: a design solid not on the table's layer, a table's solid on it, none taken
    twice; a moved table's added and replacing solids leave the design); `table.take_blocks_in`; `solid_table` (the
    table whose own layer it's on, its leaf by that table's levels, or before its first run by its `levels`
    attribute); `tables_following_a_layer`, said in the open notes.
  - A command doesn't see the log, so the groups are read by `take_in_changes` and the command applies what it's given,
    as Run again's settings are read by `rerun_params`.
  - A table that moved its solids in lists none as gone: one the design hasn't left it by that move.
  - Tests (`crates/zd-commands/tests/take_again.rs`, strip 3's two blocks, 70,000 m³ of coal and 110,000 m³ of waste,
    to 1e-9): just taken in, all eight the same; the design cut again (B2's L deleted, a B3 U added, B1's OB moved 1 m)
    and the table edited (B1's U moved 1 m, B2's U moved in both) gives one in each group by name with volumes (20,000
    added, 15,000 gone), only the table's own edits putting it out of date; applied, the table has eight, B1's OB the
    design's mesh shared, the table's edits kept; run, 75,000 m³ of coal and 110,000 of waste; B2's U taken as the
    design's, then undone back to the five groups. Taken in by move: B3 added leaves the design, nothing gone. A table
    following a layer takes its 8 blocks in, each copy sharing its block's mesh, then runs with every number the same
    bit for bit, and a design block deleted changes nothing. A table's solid says Strip 3 and Pit › 3 › B2 › L.
  - The workflow demo: opening says both tables still follow a design layer; Base takes its 1,815 blocks in (18 ms),
    all the same; run again 105 ms.

## Known limits

- Blocks are matched by name: a block renamed in the design is one gone and one added.
- Changed in the table is read from the solid's current revision: a solid edited and then interrogated reads as
  interrogated, not edited, and is listed as changed in the design only when the design changed too.
- Take in again, Take its blocks in, Interrogate with any model and the table and node in Properties have no screens
  yet: they're workstream 4b.
