# 0113 — Ranges: named filters kept on a table, by their words or the nodes picked, used by name in its Input, its row dataflows, its steps and its grid; the filters kept before made ranges as a project opens

Date: 2026-12-01 · Status: accepted (Tim, 2026-12-01: "Yes, all ten" on the Ranges plan, Table model workstream 3)

## Why

The Table model (0111, point 12) keeps looks and ranges on the table: named filters with one editor. Until now the
filter words (0088) were typed again wherever a filter was wanted, and kept apart each time: a table's setup picked its
blocks by layers and a filter, each row dataflow had its own range, each formula step its own `when`, and the grid's
leaves filter and the view's reserves filter lived as display state. Nothing had a name, so the same strips were typed
in three places and drifted apart. Spry keeps ranges the same way: defined once on a table, used by processes,
parameters and reports.

## Decision

The Ranges plan's ten decisions, as agreed:

1. **A range** is a name and either the filter words over the table's levels and fields (`strip: 1-5; seam: U;
   ROM\Coal\tonnes: >0`), or nodes picked from its tree, kept by their keys (`3_B1 @ Pit › 3 › B1`, which never
   change while the node is the same node, 0111 workstream 1a). A picked node holds every leaf under it.
2. **On the table, part of its recipe.** Copy table copies its ranges; Compare lists the ranges that differ before the
   parameter rows; Save to library and Add from library carry them, a whole recipe's and a range of its own, with keys
   mapped as Add from library maps a parameter table's and a word for a key the table hasn't listed, never dropped.
3. **One editor**, Ranges, a fourth view on the table's bar (workstream 3b).
4. **Named by id, shown by name.** Anywhere filter words are kept, `range: <id>, <id>` names ranges; a name is read
   too, and the commands that keep words (`range.save`, `table.setup`, `dataflow.save` for a table's own dataflow) put
   ids in its place, so a rename follows everywhere. A range in use can't be deleted: the refusal says where.
5. **Ranges name ranges.** `range: East, North` fits either; beside other words all must fit. A range that comes back
   to itself is refused, naming the way round.
6. **Picked nodes that are gone** are kept on the range and listed, never dropped.
7. **First uses**: the table's Input (its setup's block filter names a range, read against each solid's attributes,
   a picked node by the solid's leaf with the table's level defaults), a row dataflow's range, a formula step's `when`
   (in a reserves run, the ranges of the table it runs into, else of the table owning the dataflow), and the grid and
   the view's reserves filter (both through `rows_fitting`).
8. **What converts as a project opens**: each table's setup block filter becomes a range named Input, each row
   dataflow's range one named after the dataflow, two that read the same kept once (`table.make_ranges`, logged and
   undone like any run, said with what opening converted). A layer's filter in the view, bench rules, the workflow's
   step inputs and parameter rows' `when` stay as they are.
9. **Out of date**: a range a step or a row dataflow uses, changed by `range.save` after the run, makes that dataflow
   out of date, naming the range. The Input's ranges are judged by the blocks they pick, as before; a range used only
   to look changes no number.
10. **Commands and Python**: `range.save` (new or changed, words or nodes), `range.rename`, `range.delete`, each one
    undo; `table.make_ranges`; Python `table_ranges(table)` and `range_nodes(table, range)`.

## Built

- Workstream 3a (`tables/ranges-engine`):
  - `zd_core::ranges`: `Range`, `Ranges` (a table's ranges with its levels and defaults: `fits` for a solid, a unit
    or a row's attributes), `range_rows`, `missing`, `to_ids`, `to_names`, `check` (a range not on the table, a cycle),
    `reached`, `path_of`. `Table.ranges`, kept in the `.zdp` with the table's other settings. `rows_fitting` reads
    `range` (so the grid, the leaves the view keeps and table checks take ranges); `BlockPick::resolve_in` for the
    Input.
  - `zd-commands`: `builtin/ranges.rs` (`range.save`, `range.rename`, `range.delete`, `table.make_ranges`,
    `table_ranges`, `range_uses`, `ranges_changed_since`). `table.setup` keeps its filter's and row ranges' ranges by
    id and picks blocks through them; `dataflow.save` keeps a table's own dataflow's steps' ranges by id and refuses
    one the table hasn't; a reserves run carries its table's ranges to its formula steps (`RunRanges`) and refuses a
    step naming one the table hasn't, as a row dataflow does for its range and steps; `table.take_in` keeps the words
    it took its solids in by as the range Taken in. Copy table copies ranges with the table; `table_compare` lists
    ranges first; the library keeps a range (`LibraryBody::Range`) and a recipe's ranges, steps' and ranges' words by
    name, mapped back to the table's ids as they're added. The case's state judges a row dataflow's range by the rows
    it holds, so words made a range on open aren't a change, and the copies of tables it read aren't others.
  - Note code `table.range_nodes_missing`.
  - Tests: `zd-core` `ranges::tests` (words and ranges naming ranges hold the rows their words keep; picked nodes hold
    what's under them, a gone key listed, a solid read by its leaf with the pit's default; a range coming back to itself
    refused). `crates/zd-commands/tests/ranges.rs` on an eight-strip pit, a leaf a strip, 22,500 t of coal each:
    `ranges_hold_what_their_words_or_nodes_pick_and_a_rename_follows` (East holds 3 nodes; East but strip 2 holds 2,
    45,000 t, the same rows as the words; strip 2 picked holds 1, strip 9 listed missing; a rename followed; a delete
    in use and a cycle refused naming them; one undo); `old_filters_become_ranges_as_a_project_opens_and_every_number_stays`
    (an Input and a row range of `strip: 1-6` become one range Input, nothing out of date, run again bit for bit the
    same, 337,500 t.km; opened again, nothing more to convert); `a_step_names_a_range_and_changing_the_range_puts_the_table_out_of_date`
    (Haulage's step on Near, strips 1 to 3, 135,000 t.km; Near made 1 to 2, Haulage out of date naming it, run again
    90,000 t.km; delete refused naming the step; a step naming a range the table hasn't refused);
    `copy_compare_and_the_library_carry_ranges` (copied with the same ids; Compare's first line the range that differs;
    a range added from the library finds the range it names by name; a whole recipe brings both).
  - The workflow demo runs with its recorded totals unchanged; it keeps no filters, so nothing converts.
- Workstream 3b (`tables/ranges-app`):
  - Shell: `table_ranges`; the case's state says a row dataflow's range by name; `range.save` says what it holds in
    leaves.
  - App: Ranges, a fourth view on the table's bar (`RangesView.tsx`): each range with its words or nodes, the leaves it
    holds, the picked keys gone and where it's used; New range by its words (the filter box, other ranges offered by
    name) or by nodes ticked on the table's tree, each node with the leaves under it; Edit, Rename and Delete (a
    refusal shown as it's said); Show (the grid filtered by it at All, the view filtered too) and Isolate (its solids
    alone on show), through an ask the grid takes once (`panels/ranges.ts`). The grid: a range picker beside the leaves
    filter, the ranges offered in the box, Save as range for the words typed. The Setup: the Input by a range, a row
    dataflow's range shown and typed by name. Save to library lists the table's ranges.
  - Tests: `app/tests/ranges.test.mjs` (names for ids, one range alone, the box's suggestions, the tree keyed as the
    engine reads a picked node, the grid's ask taken once by its table). Bench `--ranges <project.zdp>` on the workflow
    demo, release build, with `--pictures`: 12 of 12 (none yet; Check east by words holds 469 leaves; strip 1 ticked
    holds 236; Show filters Base's grid to 469 of 1,436 leaves with the view; Isolate puts 595 solids alone; the grid's
    `strip: 3` saved as Check saved on Base; the Setup's Input by Check east; its delete refused, "used by its Input";
    renamed, the Input still names it; Check picked deleted; six undos and Base has none). `--case` 72 of 72,
    `--library` 16 of 16, `--shell` 72 of 72 on the same build.

## Known limits

- A range of picked nodes reads a solid by its leaf, so the Input by picked nodes takes solids whose levels' words fit;
  a solid missing a level with no default fits no picked node.
- A step's `when` naming a range needs a table: a dataflow no table owns can't name one (`dataflow.save` refuses), and a
  run into no table refuses it.
- Out of date from a range follows `range.save` runs in the log; a range changed by Add from library (a new one) or a
  rename changes no number and isn't said.
- The grid's filter, and the view's reserves filter it carries, keep a range by name as typed: renamed, the grid's
  filter no longer finds it until it's picked again. The setup, row ranges and steps keep ids.
- The tree to tick nodes in is built from the table's leaves as they are: a node the table no longer has can't be
  ticked, only listed as missing on a range that has it.
