# 0111 — The table model: a table is a tree of nodes with fields that say how they split and add, its own recipe from a library, one list of steps, and material that changes only through engine functions. Agreed by Tim 2026-11-30.

Date: 2026-11-30 · Status: accepted (Tim, 2026-11-30: "Yes, agree it", on the Build Plan's "Table model" tab, every
question answered)

## Why

Tim, 29 November, on the Data map: tables are stored data and we drifted. Cases, setups, row dataflows, object scripts,
add-ons and hidden settings grids each grew their own rules (0099, 0103, 0105), and none of it was ready for the
scheduler (0100). The Table model tab set out six points to pull it together. On 30 November Tim worked the rest
through:

- On parameters: "we will need a table to have individual parameters, ranges and dataflows as a table could have
  different levels in the model which would make it break a lot of the look ups", and "a library of all those we can
  add in and just update the levels (if needed) would then be super simple to help go from nothing to a full table".
- On inputs: "it would be awesome if we only ever need to import a design layer for each table but we will need to be
  able to manually create nodes and also import csv / excel to make it flexible".
- On dataflows: "ultimately it's running a set of formulas over the table in a set order that allows us to see each
  step - that's all that it is doing. Each node /leaf has the inputs and outputs".
- On built-in steps: "isn't this really just moving volumes again?", and "if we can't change the rust portion then I
  don't think we need to see the code. I was thinking that this would be what the AI helpers could do."
- On qualities: "Provide the ability to weight with whatever we want".
- On cases: "I dont think we need case on the tables at all - we can have as many tables as we want inside a model and
  it will be up to the user to select the appropriate table to attach to a schedule".

## Decision

1. **A table is a tree of nodes.** Levels in order (Strip › Block › Seam, Strip › Bench, whatever the table needs), each
   node named uniquely. A node's key is its name and its place in the levels, and it never changes: a block renamed or
   cut again shows as removed and added, its schedule tasks flagged, never matched to another block quietly.
2. **Nodes come from the table's inputs, in any mix.** Design layers taken in (0110, the usual way), nodes made by hand,
   and rows imported from CSV (Excel later, below). Each node keeps where it came from; totals are split by source, and
   only nodes from solids are volumes of record (0099). A step never adds or removes a node.
3. **Four field kinds** (Source, Written, Entered, Calculated), and **every field says how it splits and adds**, one rule
   used by moves, totals, reports and the scheduler, because the scheduler digs part of a block and adds blocks up by
   period:
   - adds up: tonnes, BCM, metres, hours;
   - weighted by a named field: a quality, by any field that adds up, including one a step makes. Today's conventions
     are the starter settings (raw qualities by air-dried tonnes, RD by volume, clean coal by tonnes × yield). A weight
     that doesn't add up (ash % itself) is refused with the field named. Qualities are kept as weight × value, so a
     move carries them as mass;
   - same for all of it: process, dip, a cycle time, a seam count;
   - worked out again from the totals, never averaged: strip ratio, a rate, yield %;
   - approximate: CSN, fluidity, HGI, weighted and marked approximate wherever shown (0100).

   Each tonnage and quality states its basis (in situ, air dried, as received). A rate is kept as an additive pair
   (dragline BCM and dragline hours) and worked out again from the two.
4. **Fraction sets for washability.** Tonnes and quality mass at each density fraction, on the table's own cut points:
   filled by measuring washability grids or by a formula step marked as defaults, and moved fraction by fraction, so a
   stockpile's washability stays right. A fitted regression may make the fractions but never stands in for them: fitted
   curves don't combine when blocks are mixed. A lookup curve (0101) stays a parameter; the number it gives is stored on
   the node.
5. **A table owns its recipe**: its parameter tables, ranges and steps, its own copy, checked against its own levels.
   Every number traces to its table, row and revision.
6. **The library** holds standard parameter tables, step lists, ranges and whole recipes. Add from library copies one
   in, its keys and levels mapped first and any row that can't be mapped listed, not dropped. No link stays (the rule of
   0110). Update from library shows the changes row by row first. Save to library from any table. Copy table copies the
   whole recipe, and Compare lists what differs before any numbers.
7. **One list of steps a table**, in order, each node showing its inputs and outputs at every step. Today's reserves
   dataflow, add-ons, row dataflows and object scripts all become steps. Three kinds:
   - **Measure** samples a node's solid against the seam grids and writes its volume, tonnes and qualities. It's the one
     step that reads geometry, and volumes of record start here;
   - **Move** steps shift material (roof and floor loss, dilution, working sections, recovery, benches, waste
     allocation): Starlark that decides what moves and how much, from parameter rows, calling the engine's `move`;
   - **Formula** steps work out fields from fields. A calculated field is a formula step at the end of the list,
     worked out when read, not stored.

   Script steps over the whole table stay for grouping and joining. A step reads only `node` and `p`, so the same step
   runs on a schedule's period rows. A step that sets values on the design solids (process, for colouring) stays.
8. **Material changes only through engine functions.** A step may set any field except the tonnes and BCM of coal and
   waste. Those change only through `measure`, `move`, and in the scheduler `dig` (a fraction of a block into a period)
   and `wash` (feed into product and rejects by the wash curve). Each carries the qualities by their weights (fraction
   sets fraction by fraction), refuses rather than trims (more than is there, an amount below zero or missing, named
   with its node, field, step and line), checks that nothing is made or lost, and records the move on both nodes: what,
   from where to where, and which step, line and parameter row. So in situ measured always equals product + rejects +
   stockpiles + dumps + lost + still in the ground. Hours, metres and cost are set by formula steps and split by their
   own rules.
9. **The engine is a set of functions the steps call.** Nobody needs the Rust: each function carries one plain-words
   note of what it promises and refuses, the same note the AI script brief (0104) gives an AI. Functions are added or
   widened as steps need them, each in Rust with tests. Built: `measure` (today's interrogation), `lookup`,
   `interpolate`, `nearest`, `between`, the allocation splits. First: `move` and neighbours (above, below, next along
   the strip, built once from the solids and levels, read by steps and by the scheduler's dependencies alike). With the
   scheduler: `dig`, `wash`. Every built-in reserves step is rewritten as a starter step in the library. CLAUDE.md's
   Formulas row changes to match.
10. **No cases on tables.** A model holds as many tables as you like (Reserves, Reserves 50m roads), compared table
    against table, and you pick which table a schedule uses. "Case" is only the scheduler's (0100); the design side's
    layer copies (0066) become design options.
11. **The scheduler's side.** Its assumptions are tables of their own in this model (equipment, a calendar with
    availability and utilisation by unit and period, assignment, dependencies, targets and products), linked to a
    table by node keys. The scheduler decides who digs what and when, period by period, and carries it out as `dig` and
    `move`, with the event log as the record. The blender is the scheduler's (0100 decision 8): a table hands it tonnes
    on a stated basis, qualities weighted by those tonnes, fraction sets and source keys.
12. **Looks and ranges** are kept on the table: colour by a field, saved views, charts, named filters (0088) with one
    editor; standard ones come from the library.
13. **Hidden tables become tables**: bench rules (a parameter table), field sets and the workflow's settings grid.
14. **Excel is export only for now.** Excel as an input needs a reader crate (`calamine`), asked before it's added.

The workstreams, in order, are on the tab: 1 nodes and fields (with the field rules, bases, fraction sets, keys and
neighbours); 2 the recipe on the table and the library; 3 ranges; 4 take in (first slice built, 0110); 5 steps and the
engine; 6 looks; 7 ready for the schedule, starting with a spike.

## Workstream 1: nodes and fields

The Build Plan's "Nodes and fields plan" sub-tab, all ten decisions agreed by Tim on 30 November ("Yes, all ten"):

1. **Levels kept on the table**, each with its positions in order, edited in one place; a word a run or import brings
   that isn't listed is added at the end in that level's order and said, never dropped. *Amended 30 December 2026: a seam
   goes where the blocks have it, not at the end; see "Seams in order down the pit" below.*
2. **Unique node names; the key never changes.** A node's name is its `name` column, else its levels' words joined by
   `_` without the top levels every node shares (`3_B1_U`); its key is its name and its place in the levels. Two nodes
   of one name are refused, both named; a block renamed or cut again is removed and added.
3. **One rule a field, five kinds**, replacing the column engine's `AddUp` on a table and a calculated column's
   `CalcAddUp`: adds up; weighted by; same for all of it (the largest, the smallest, the words or nothing shown); worked
   out again (a ratio of two sums, or a calculated column's formula on the group's inputs); approximate.
4. **A weight is a field that adds up, times a factor where named**, so volume × RD is tonnes. A weight that doesn't add
   up, or isn't there, is refused with the field named.
5. **A basis on tonnages and qualities**: in situ, air dried, as received or dry.
6. **Fraction sets: the shape now**; filling and moving them in workstream 5.
7. **Neighbours from the levels and the seam order**: above and below in a column by the seam model's or stack's order,
   along the strip by the block level's positions. By solids touching in plan waits for the scheduler (0100 B1).
8. **A Source kind** for what came from the input.
9. **The column engine keeps its own rule until workstream 5**; a run writes each column with the rule converted.
10. **Opening an older project converts it and says so**, saved in the new form only when saved.

## Workstream 2: the recipe on the table and the library

The Build Plan's "Recipe and library plan" sub-tab, all eleven decisions agreed by Tim on 30 November ("Yes, all
eleven"; decision 3 as recommended, a library file with one in the project when none is set):

1. **A table's recipe is objects it owns**: its dataflows and parameter tables stay project objects, so editors, drafts
   and undo work, each marked as the table's (`owner`).
2. **Shared today, own copies on open**: a table sharing one gets its own copy, the original kept in the library, and
   the numbers stay the same.
3. **The library is a file** (`.zdlib`) every project points at, set once on the machine; with none set, objects kept in
   the project's own library.
4. **It holds** parameter tables, dataflows with the scripts they load, ranges (once workstream 3 makes them) and
   whole recipes, each named, with what it's for and revisions.
5. **Add from library maps keys first**; a row keyed by something the table hasn't is listed and left out; the copy
   notes the item and revision it came from, a note and not a link.
6. **Update from library** shows the library's changes and the table's own, row by row, then takes the library's and
   keeps the table's; one undo.
7. **Save to library**: an object or the whole recipe, a new name or the next revision.
8. **Copy table and Compare**: a copy with its own solids and recipe, remembering where it came from; Compare lists the
   recipe's differences, then the totals.
9. **The Cases section goes** and the Tables side lists Tables and Library (2b, its own record for the map).
10. **Scripts stay shared**, one a project; a library item carries the ones it loads.
11. **Out of date from its own recipe** only.

## Built

- Point 4's first slice, take in: 0110 (#309, #310).
- **Workstream 1a, engine and Python** (Nodes and fields plan):
  - `zd_core::table_model`: `FieldRule`, `WeightBy`, `SameTotal`, `Basis`, `TableLevel`, `FractionSet`; on `Table`
    `levels`, `fraction_sets`, `level_names`, `positions`, `level_order`, `sync_levels`, `set_levels`, `node_names`,
    `node_keys`, `check_nodes`, `node_changes`, `neighbours`, `check_rules`, `add_fraction_set`; `total` (one sum by
    rule for the reserves view, reports and calculated columns); `settle_written` (a run's or import's table: Imported
    columns Source, a basis where its name or weight says it plainly, levels kept); `convert_table` and `Converted`.
  - `TableColumn` and `ColumnHeader` carry `rule` and `basis` (read from `add_up` in a file saved before);
    `CalculatedColumn` carries `rule` (read from `adds`); `ColumnKind::Source`, which `is_written` counts as made by a
    run. A rule is written `{"by": "sum" | "weighted_by" | "same" | "ratio" | "from_inputs" | "approximate"}` and
    today's `volume`, `mass`, `max` and `min` are read as the same rules.
  - The project file keeps a table's levels and fraction sets; opening one saved before converts its tables and puts a
    line a table in the session's open notes (counts and field names, no values). A `.zdproj` folder isn't converted:
    its tables keep the guess until saved as a `.zdp` and opened again.
  - Commands `table.levels`, `table.fields`, `table.fraction_set`, each the table's next revision; the reserves view's
    `neighbours` and `horizon_order`; the tree, breakdown and grid follow a level's positions. A reserves run settles
    its table and says new positions; `table.import` marks its columns Source.
  - Python: `Session.neighbours(table)`; the commands through `run`; `open_notes` lists what was converted.
  - The app's types follow (`FieldRule`, `Basis`, a calculated column's `rule`); its screens come in 1b.
- Tests:
  - `zd-core` `table_model` (11): by mass 104,000 / 5,900 = 17.627 % as today and 17.5 % by volume (1e-12); a strip
    ratio of 6.0 from 150,000 bcm over 25,000 t, not the 7.5 average; same for all of it showing the largest (6°), the
    smallest (30 %) and nothing; ash % as a weight refused, named, and a missing weight; rules read from a file saved
    before; a fraction set F1.40 / 1.40-1.60 / S1.60 combining 600 t at 6.0 % and 900 t at 8.0 % into 1,500 t at 7.2 %;
    neighbours on 2 strips × 3 blocks × 3 horizons (`3_B2_U`: `3_B2_OB` above, `3_B2_L` below, `3_B3_U` next, `3_B1_U`
    before; strip 4 its own run); positions kept, a site's own block order, a new block added at the end and said; two
    nodes named `3_B3_U` refused and a re-cut block removed and added; a table saved before converted with every total
    the same bit for bit and its note; 140,000 leaves × 60 fields converted in 355 ms (debug build).
  - `zd-commands` `table_model`: a CSV taken in (Source, levels kept), blocks in a site's order with the tree following,
    ash weighted by tonnes (18.5 %), refusals, undo, a fraction set, `3_B2_U`'s neighbours, and a save and reopen that
    keeps everything with nothing to convert.
  - Python `a_table_keeps_its_levels_and_fields`: the same through `zd`.
  - Conversion changes nothing: the workflow demo made by main's build (1,815 blocks, the Reserves Base and Reserves 50m
    tables), opened by main's build and by this one, every node of each tree in order and every number field's total
    there compared bit for bit: 2,388,278 lines each, 0 different. Opening it says, a table: levels pit › strip › block ›
    seam › bench kept, 24 fields marked Source, a basis set on 199, and 18 tonnages left for the planner to set (tonnes
    worked with a density whose name doesn't say its basis, in the Loss, Dilution, Working section and other folders).
    The large pit and PIT B were not compared: neither file holds a reserves table until its workflow is run.
- **Workstream 1b, the app** (the Build Plan's "Fields and levels in the app plan", all eight decisions agreed by Tim on
  30 November, "Yes, all eight"):
  - A table's bar on the Tables side (an imported table under Inputs, a reserves table under Results) has **Levels…**
    and **Fields…**, the latter with the count of fields needing a basis; a header's right-click opens Fields at that
    field. The Objects table has neither: it isn't a stored table, its columns are the solids' attributes.
  - Each header carries, after its unit, its basis (is, ad, ar, db), ≈ for an approximate field, *source* for a column
    from the input, and an orange *basis?* on a tonnage or quality with none; its tip says its kind and rule in words.
  - `FieldsDialog`: every field grouped by folder, those needing a basis first; its kind shown; how it splits and adds,
    its weight (the fields that add up) × a factor, or what its total shows; its basis; its unit; one Set, one
    `table.fields`, one undo; a refusal said with the field named. + Fraction set adds a set's empty columns.
  - `LevelsDialog`: levels moved, taken out or added from a words column; positions dragged into order, Natural order,
    From the seam model (its setup's stack or model) and Top down; positions a run added flagged new; one Set, one
    `table.levels`.
  - **What opening changed**: the session keeps what opening converted apart from the geology notes
    (`Session::converted`, `check_links`'s `converted`); the app says it in its own message, each table's line with Set
    them…, which opens that table under Results with Fields filtered to its fields needing a basis. Python's
    `open_notes` lists both.
  - The shell's `table_model` gives the dialogs a table's levels (kept, or as the guess makes them), the positions a run
    added since, its words columns, every field, its fraction sets and its setup's horizons.
  - Tests: `tests/tableFields.test.mjs` (positions in natural, bench and model order; a weight's name beside its field;
    a rule's kind changed; what opening says of a table); the app bench check `--fields` (below).
  - The bench check `--fields <project.zdp>` (`app/src/bench/fieldsCheck.ts`) drives both dialogs on the workflow demo
    made by main's build: the conversion lines, the header tags, a basis set and its tag gone, a weight on a field's own
    volume refused and said, a fraction set added, the blocks dragged into another order, each undone, with pictures.
    Run at the desk on 30 November: all 17 steps pass. Opening says a line for each of the two tables; the Base grid's
    headers carry 85 basis tags, 8 source and 18 basis?; Fields opens with the 18 first; air dried set on
    Imported\Coal\tonnes takes, its tag goes (18 to 17) and undo takes it off; Imported\Waste\volume weighted by itself
    is refused, named, nothing written; Wash added with 7 fractions F1.30 to S2.00; the last of 15 blocks dragged first
    is kept and undone. Getting there found three things in the check, not the app: `--pictures` sent any check not on
    its list to the scenery pictures (`--fields` added to it), a new worktree has no `bench/out` for the results, and
    hidden panels of the other tables answered the check's first button (its looks and clicks now stay in the Base
    table's panel, which says its table, `data-table`). The Fields list puts basis and unit before the weight, so they
    stay in view.
- **Workstream 2a, engine and Python** (Recipe and library plan):
  - `zd_core::recipe`: `owner_of`, `in_library`, `recipe_of` (a table's dataflows, add-ons, row dataflows and the
    parameter tables they and its calculated columns read), `users`, `repoint_table`, `repoint_dataflow`; the library's
    data (`Library`, `LibraryItem`, `LibraryBody`: a parameter table, a dataflow with its tables, add-ons and scripts by
    name, or a whole recipe with its levels).
  - `Change::CreateAs`: an object made with an id the run chose, so a run can make copies and point at them at once.
  - `zd_io::read_library` and `write_library`: the `.zdlib` file, a zip of one `library.json`, written beside then
    swapped in.
  - Commands, each one undo: `table.own_recipe` (one only it names kept as its own, one others name copied for it,
    `shared` naming what was shared when a project opened); `library.add` (keys mapped, a key mapped to `null` leaving
    its rows out and listed; a recipe with no table list of its own runs on its dataflow's); `library.update` (a
    parameter table's rows: the library's changed rows taken, the table's own kept, rows changed in both kept as the
    table has them and said); `table.copy` (its recipe, its own layer of solids and their meshes shared, `copied_from`).
  - Without changing the project: `library_save`, `library_changes`, `table_compare` (recipe lines first, then the
    totals that differ).
  - Opening: every table running on something it doesn't own gets its own (`Session::own_older_recipes`, logged runs);
    the shared originals no table names any more are kept in the project's library; each said with what opening
    converted.
  - Python: `library_items`, `library_save`, `library_changes`, `table_compare`; the commands through `run`.
- Tests (`crates/zd-commands/tests/recipe_library.rs`, 5): two tables on one dataflow and one assumptions table, saved
  and opened: each its own dataflow and assumptions (`assumptions (Base)`), the originals in the project's library,
  both run again bit for bit the same, Base's waste RD to 2.5 moving Base's waste tonnes to 500,000 t and not Roads
  50m's, and nothing more to convert when opened again; Site mining factors added with ply not in the table, 10 rows
  added and `ply=L2a; ply=L2b` listed; an update taking the library's U (0.12) and keeping the table's own L (0.07),
  rev 1 to 2, undone; a copy with the same numbers, Compare empty, then after the copy's waste RD changes
  `assumptions: material=waste, rd 2.3 → 2.5` first and the waste tonnes 460,000 against 500,000; a recipe saved
  (revisions 1 and 2) and added to the other table, which runs the same. `zd-io`'s library file read back the same.
  Python `a_table_owns_its_recipe_and_the_library_keeps_it`.
- The workflow demo made by main's build, opened by this one: converted in 252 ms, its two tables run again on their
  own recipes, both the same bit for bit. PIT B's files hold no reserves tables until their workflows run.
- **Workstream 2b, the app** (Recipe and library plan): the Tables side lists Tables and Library, a table opens on its
  grid with its Recipe and its own Parameters, and its bar carries Copy table, Compare, Save to library and Add from
  library; Update from library on each parameter table from the library; New table owns its recipe at once. The map is
  its own record, 0112, with what was built and tested.
- Workstream 5 must show every block's tonnes and qualities matching today's run to 1e-9 on the
  synthetic demo and on the golden pit (counts only), and time the rewritten steps on the large mine (140k blocks)
  against today's run, before the old built-in steps go.
- The spike before the scheduler: one strip dug over 12 months through a stockpile and a simple wash with `dig`, `move`
  and `wash`, the balance shown every month and period tables cut from the log, timed on the large mine.

## Known limits

- A table a run makes now (`reserves.run`, `table.take_in`) still names the dataflow it was run from; it gets its own
  the next time the project opens, or by `table.own_recipe`. 2b's New table makes it its own at once.
- Update from library goes row by row for a parameter table only; a dataflow from the library is added again rather
  than updated in place.
- Compare pairs parameter tables by name without the table's name after it, and dataflow steps by their place.

- Starlark is slower than Rust. Steps run once a case, not once a move, but a case that changes a parameter reruns its
  steps, so the large-mine timing decides whether a step stays in Starlark.
- A table whose blocks don't match today's units (plies or benches cut from one block by grid thickness) needs those cut
  as solids on the design side before take-in, or kept as fields on the block's node. Workstream 5 says which for each
  built-in step.
- Older projects open and convert (cases to tables, row dataflows to steps), and say what they converted.

## Seams in order down the pit (30 December 2026)

A seam level's list was the order its words were first met in. A first strip at the subcrop has only the overburden and the
deep seams, so a deep seam was listed above the ones over it. Every rule that goes by the list was then wrong: down the stack
released a lower seam first (OB, L, U where the block is OB, U, L). Tim, 30 December: "Yep fix the seam order next".

- **The list is every block's own order put together** (`seams_down_the_blocks`): a seam goes under all those a block has above it.
  Two seams no block orders stay as first met; where blocks disagree, the more blocks win.
- **A seam a later run brings goes where the blocks have it** among those listed, not at the end. None already listed moves.
- **A list already saved is never changed by itself.** The schedule's check says when one is wrong ("Seams in order down
  the pit"), and doesn't stop a run. *Amended 31 December, below: the solids are asked first.* By the rows alone it speaks only where the list is exactly the order first met and the blocks have two of
  its seams the other way, so one a planner has put in order, or a CSV whose rows aren't top down, isn't questioned.
- **Levels…, As the data brings them** puts a seam list in the blocks' order, so a saved list is put right with it.

Tests, by hand: a subcrop strip first, a new seam from a later run, seams no block orders, blocks that disagree, and the run
digging OB, U, L (`tests/seam_order.rs`). 130,482 rows of 40 seams: 53 ms to make the lists, 20 to 45 ms to check one.

Known limits: rows that aren't top down in their blocks still give a list that isn't; a list that grew over several runs the
old way may not be told; an older file's lists (before file version 5) are brought up as they always were, then checked.

### By the solids (31 December 2026)

On a real pit the rows weren't top down in their blocks, so the list, the check and the button were all wrong together, and a
run dug lower seams first with nothing said. Tim, 31 December: "Yep fix both".

- **The check and the button go by the blocks' solids.** In a block, a seam is over another where it's higher at both its top
  and its floor (by more than 1 cm), taken whole however many benches it's in, so a dip doesn't upset it. Where blocks
  disagree, the more blocks win. Two seams no block's solids settle go by the rows, as before.
- **The solids speak whoever made the list**, a planner or a CSV too: the line names one pair, in how many blocks, how many
  more pairs are the wrong way round, and what to press. It still changes nothing by itself and stops no run.
- A rolling ramp judges its seams whole in the same way (0142).

Tests: rows upside down in their blocks said and put right; a seam in benches judged whole; one with no solid left where the
rows have it. 1,605 rows: 44 ms to check the first time, 2 ms after. 141,829 solids: 2.4 s the first time, 61 ms after.

Known limits: a new table's list is still made from its rows, then the check says so. A solid whose table hasn't been run since
its levels changed matches no row, so it says nothing until the table is run again.
