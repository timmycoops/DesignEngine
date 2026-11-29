# 0110 — Tables take their solids in: a table copies or moves solids from the design onto a layer of its own and reads only those, so cutting the design again changes nothing in it. Agreed by Tim 2026-11-29.

Date: 2026-11-29 · Status: accepted (Tim, 2026-11-29: "Build as planned", on the first slice of the Build Plan's "Table model" tab, point 4)

## Why

Tim, 29 November, on the Table model's point 4 as first drafted (each node linked to its solids for good, the table out
of date whenever one changed): "Now the solids being linked permanently is a trap I feel. I think we should more treat
these as once they are inside the table we then only use those solids - I think that's the trap deswik fell into. Once
we import a layer of solids into a table we should then reference those solids for the table and limit to a layer in the
design window as such."

Until now a reserves table followed the design. Its setup picked blocks by layer (0103), so a block a planner added to
the layer was taken up on the next run, and the table was out of date whenever a design block got a new revision
(0099, decision 4). Every redesign rippled into every table that read the layer.

## Decision

1. **Take in.** A new table takes its solids from the design once: picked by layer and filter, or by selection, and
   copied or moved onto a layer of the table's own (`<table> solids` unless named), the planner's choice each time
   (Tim: "copy and move them as we desire"). A copy leaves the design as it was, so one design can feed several tables.
   A move takes the solids off the design layer. One run, undone as one.
2. **Only its own solids.** The table's setup names its own layer and picks that layer alone. A run, Run again and a
   setup edit all refuse a solid that isn't on it. Cutting the design again, a block deleted or a new one added on the
   design layer change nothing in the table and don't make it out of date.
3. **Its solids are solids.** They're edited, copied and moved like any solid (Tim: "We should be able to edit the solids
   yes"). An edit is a new revision and puts that block out of date. A copy dropped on the table's layer joins the table
   on its next run. They stay the volume of record (engine rule 9).
4. **No link to the grids.** Interrogate stays today's `solid.interrogate` (0061), matched by seam name, run on the
   table's solids from Reserves in the design area or from the table (Tim: "a geo model will last for a year or so").
   The table never watches the seam grids.
5. **Where each came from** is the take-in's run record, which lists every solid read at its revision. Nothing reads it
   by itself.
6. **A copy costs nothing until it changes.** It shares the original's mesh, and the project file writes a shared mesh
   once.

Remembering each design solid's revision instead was ruled out. The view would show the newest design, not the table's,
and deleting a design solid would break the table, so it's the live link again.

## Built: first slice, engine (Table model plan)

- **`table.take_in`** (`table_take_in.rs`): name, the solids (by id, or layers and a filter), `how` copy or move,
  `solids_layer`, the table's layer, and what fills it: the dataflow and the seam model or stack, checked as
  `table.setup` checks them. It makes the table's own layer, the solids on it (a copy keeps its name, attributes and
  mesh), and an empty table whose setup picks that layer. A move off another table's own layer is refused (copy
  instead), as are solids of several cases (a table each) and a layer already taken. The table takes its solids' case.
- **`TableSetup.own_layer`**: the table's own layer, saved with it. `reserves.run` into the table refuses a block off it;
  `table.setup` refuses a setup that drops it, picks another layer or exact blocks, or reads a table in their place.
- **`Change::CreateLayer` takes an `id`**, so the table can name its layer in the same run. Six places make layers.
- **Run** is Run again (0085): `rerun_params` from the setup, into the table in place, with no earlier run needed.

Tests (`crates/zd-commands/tests/table_take_in.rs`): two blocks of strip 3, 100 m by 50 m, 70,000 m³ of coal and
110,000 m³ of waste in situ, to 1e-9 relative.

- Taken in by copy: eight copies on `Strip 3 solids`, each named as its block and sharing its mesh; the design blocks
  left at their revision; the run reads no design block and gives the known volumes. A design block moved 1 km, another
  deleted, a new one added: the table isn't out of date, and running again gives the same volumes.
- One of the table's solids moved 1 m: one block out of date. A copy of B1's L seam onto its layer: the next run gives
  85,000 m³ of coal.
- Taken in by move: the design layer empties, the volumes are the same, and two undos put the solids back and take the
  table and its layer away.
- Refused: a run with a design block, a setup on the design layer or without its own layer, a take-in onto a layer that
  exists, a move off another table's own layer, solids of two cases.
- Saved and opened again: mesh vertices 1,061 bytes before taking eight copies in and 1,061 after; the table's own layer,
  its solids and its volumes come back.
- `zd-core`: a layer named up front is the one made, an object created on it by name lands there, its id taken twice is
  refused, and undo takes it away.
- The workflow demo (`testdata/synthetic/workflow_demo.py`) takes Base's blocks into a table by copy and runs it: its ROM
  totals match the recorded Base figures to 0.1, and a design block deleted leaves them unchanged.

## Built: first slice, app

- **New case takes its blocks in** (`CasesBar`, Tables side, + then New case): the layer and filter as before, then Copy
  in or Move in, and Interrogate (ticked by default). It runs `table.take_in` onto `<case> solids`, `solid.interrogate`
  on the coal (by `material`; every block where none says), then the reserves dataflow, each its own undo. A name whose
  own layer is taken is refused before anything runs.
- **Copy case** of a case with its own layer copies its solids in again onto the copy's own layer, so editing one case's
  solids never moves the other's, then saves the setup's tables, add-ons, sources and dataflows after it on the copy.
- **The layer tree** marks a table's own layer with a table icon, its tip naming the table (`own_layer` on a table's row
  of the project summary, `LayerEntry.owner`).
- **The Setup** of such a case shows its own solids (how many, on which layer) in place of the layers and filter, with
  the seam model it's ordered by and **Interrogate its coal**: a new geology model comes in that way, matched by seam
  name, and the case is out of date until it runs.

Tests: `app/tests/layerTree.test.mjs` (the own layer marked with its table, the design layer with none) and
`newCase.test.mjs` (the own layer's name; the coal picked by material, every block where none says). The `--case` bench
check makes New case on the demo's `9 blocks` and checks it says the blocks were copied onto `Check new solids` and
their coal interrogated, and that its Setup shows its own solids with Interrogate.

## Fixed: a project with many copies wouldn't open

The demo saved after its take-in (1,815 copies) was refused on opening: "meshes/g00007-vertices.parquet is missing from
the file". A save writes a shared mesh once, but opening gave each object a mesh of its own, so the open planned 3,630
meshes in more groups (1,000 a group) than the file holds. The 8-copy test fitted one group and didn't see it. Opening now
shares a mesh again between the rows the save pointed at it (`read_project` in `zdp.rs`), so the next save places them as
the file holds them and a copy costs no memory after a reopen either. A file saved before the fix opens with it.

Test: 600 blocks and their 600 copies saved, opened (every copy sharing its block's mesh again) and saved again with the
same mesh bytes; refused as above without the fix.

## Known limits

- Take in again (what's added, gone and changed by block name, entered fields kept) isn't built: a new design goes into
  a new table for now.
- Levels with their positions in order (point 1) and named ranges wait for their workstreams. The table's levels are its
  dataflow's, as now.
- A case made before 0110 still follows its layer; only a new case takes its solids in.
- Copies keep their blocks' names, so a name is unique within a table, not across the project.
