# 0115 — Steps and move: material changes where it ends only through the engine's `move`, each move kept on the table with its block, step, line and parameter rows, the column balanced after every step; built-in reserves steps become starter steps once they match today exactly

Date: 2026-12-01 · Status: accepted (Tim, 2026-12-01: "Yes, all eleven" on the Steps plan, Table model workstream 5,
the 1.5× limit with them)

## Why

0111 (points 7 to 9) made a table's recipe one list of steps, and said material changes only through engine functions,
so in situ always equals what's left in the ground plus everywhere material went. Today nothing moves material: roof,
floor and edge loss and dilution split a unit and label the piece, `final` reads the labels, loss quietly takes what's
there when it asks for more, and moves are recorded only for `final`'s balance and in the notebook. Tim, 30 November:
"isn't this really just moving volumes again?", and "if we can't change the rust portion then I don't think we need to
see the code. I was thinking that this would be what the AI helpers could do."

## Decision

The Steps plan's eleven decisions, as agreed:

1. **BCM is what moves, and a piece keeps its own density, qualities and fraction sets**; every total is worked out by
   its field's rule when added up. That is carrying qualities as tonnes × value, exactly, and today's numbers stay bit
   for bit.
2. **A move names where material goes**, one of the engine's fixed list: left in the ground; a loss, of a kind the site
   names (roof, floor, edge), into the section beside it; dilution into a coal section; thin loss; high ash loss; small
   volume; discarded. `final` writes each where it ends.
3. **What move takes**: `bcm=`, `thickness=` (true thickness off the top or bottom), `share=` (of one unit) or
   `all=True`, of a unit or across a list from the top or bottom; it gives back the piece, so a later line or step can
   move it again.
4. **Refuse rather than trim**: more than is there, below zero, no amount, a destination that isn't one, named with the
   unit and line. The starter steps write `min(wanted, there)` where less may be there.
5. **Every move kept on the table** (block, where it went and into which block, BCM and tonnes, step, line, parameter
   rows) **and the column balanced after every step** to 1e-9 of its volume, or the run stops at that step.
6. **Neighbours in a step**: the unit above and below as they stand; the blocks either side along the strip as measured
   before any step, read only. A move stays within its column; between columns waits for the scheduler's `dig`.
7. **What's Starlark and what stays an engine call**: what moves and how much is a step (small volumes, discard, thin
   loss, roof, floor and edge loss, dilution, the ash cut-off, densities, ROM qualities); Measure (with the
   underburden), `join_benches`, `working_sections` and the final write stay one engine call each, with a note.
8. **The starter steps match today before the old ones go**: every block's tonnes and qualities to 1e-9 on the workflow
   demo and PIT B (counts printed only), the large mine no slower than 1.5× today's run. Until then a table runs either
   way; then tables open with the starter steps, said, and the built-in steps go.
9. **One list of steps on the table**: dataflow, add-ons, row dataflows and object scripts in order, each with its range
   and parameter tables; calculated fields at the end, worked out when read; converted on open and said.
10. **The Recipe shows moves**: a Move step's code with each line's value on the picked block, `move`'s note, the block
    before and after with every move in or out and its balance; the Balance view reads the moves.
11. **Commands and Python**: `reserves.run` runs the list; Python `moves(table, node=None)` and `balance(table)`; the AI
    script brief gains `move`, the destinations and neighbours.

Pieces: 5a the engine, 5b the starter steps matched, 5c one list on the table, 5d the app.

## Built

- Workstream 5a (`tables/steps-engine`), the engine:
  - `zd_reserves::Destination` (what a piece became, and the section it goes into: `SectionAt`), `Destination::named`,
    `of` (read from a unit's labels, so pieces the built-in steps labelled read the same), `words`
    (`loss (roof) into 1 waste A`); `Column::send` sets the labels `final` reads.
  - `column.move(units, to, kind=, into=, bcm= | thickness= | share= | all=True, end=)` on a Move step's column, which
    is today's allocation step (`def allocate(column, p)`): pieces split by the column's own split, sent, their ending
    for later steps set (dilution in ROM coal, a loss in ROM waste), each kept as a `MoveMade` with its script line and
    the parameters read by then. Refusals as decision 4; 0 moves nothing.
  - `unit.above` and `unit.below`; `column.next_block` and `column.previous_block`, the blocks either side along the
    strip (same case and levels but the last, in order of the last level's words, numbers by value), each measured: its
    blocks' units added up by each field's rule before any step, read only (`.name`, `.block`, any field).
  - `reserves.run` keeps each move on the table as a `TableMove` (its column, block, where it went, the block it went
    into, BCM, tonnes by the piece's own density, step, line, and the parameter rows the step had read for that block
    or the column by then, `Move settings r1 row 1: roof_loss_moved`), and where each column's material ended,
    `Table.ends`, BCM by destination. A Run again of part of a table replaces those columns' moves and ends and keeps
    the rest. The project file keeps the moves as a Parquet table beside the table's own, and the ends in its manifest.
  - After every step each column must still hold what came in (plus the underburden added) to 1e-9 of its volume, or
    the block stops there, saying how much was made or lost.
  - `table_moves` and `table_balance` (`TableBalance`: BCM by destination, the total less the underburden, which is the
    blocks' in situ, and the underburden apart); Python `moves(table, node=None)` and `balance(table)`.
  - The notes: `move`, `next_block`, `previous_block`, `above` and `below` in the editor's calls, and `move` in the
    script reference the AI brief carries.
- Tests:
  - `zd-script` (on a column of OB 90,000 m³ over C coal 6,000 m³ over IB 30,000 m³, 3,000 m² in plan): roof loss
    0.2 m (600 m³), floor loss 0.1 m (300 m³) and roof dilution 0.5 m (1,500 m³), each labelled as `final` reads it,
    with its line, the column still 126,000 m³ and 42 m; a move of 0 nothing; the dilution then in `column.coal()`;
    eleven refusals word for word; 31 m across OB and C taking OB whole and 1 m of C; the block alongside read as
    measured.
  - `zd-commands` (the loss column, 5,000 m² in plan, built-in loss and dilution set to nothing): A's roof loss 0.2 m
    (1,000 m³, 1,400 t), floor loss 0.1 m (500 m³) and 0.1 m of OB as roof dilution (500 m³, 1,150 t at 2.3) give ROM
    coal A 9,000 m³ at 211,000 / 13,050 = 16.1686 % ash, to 1e-9; the three moves kept with their blocks, lines and
    rows read; where the 120,000 m³ ended adds back to it; moves and ends the same after a save and reopen; a move of
    3 m from 2 m of coal stops the block, said.
  - Python: a table with no moves, its 130,000 m³ all where it lay.
  - The workflow demo on this build: both tables run with every column balanced after every step (to 6.4e-16 of its
    volume at the end, as before); `balance` gives 76,003,157.442 m³ for each, the blocks' in situ, with the losses,
    dilution and underburden apart; Base runs in 89 ms. PIT B wasn't run: nothing it computes changes until 5b.

- Workstream 5b (`tables/starter-steps`), the starter steps:
  - `builtin/starter_steps.rs`: the built-in `small_volumes`, `rom_loss` (with thin loss), `rom_dilution` and
    `rom_ash_cutoff` written as Starlark Move steps `set_aside_small_volumes`, `loss`, `dilution` and `ash_cutoff`, line
    for line Spry's way as the Rust was, each deciding what moves and how much and calling `column.move`. Each starts
    with its settings as constants (`ROOF_LOSS = "roof_loss"`, from the built-in step's own settings). Where the Rust
    quietly took what was there (a ply thinner than its own edge and other loss, a waste giving all it has), the step
    says `min(wanted, there)`.
  - `with_starter_steps(dataflow)` puts them in place of the built-in steps, each where it was and on or off as it was;
    Python `starter_steps(content)`. Nothing converts a project yet: 5c does, once the list of steps is one.
  - The engine calls they're written with: `column.sections()` (each section's id, coal or waste, name, units and area,
    as the Rust's `sections_of`), `column.rom_units(s)`, `column.regroup(units, into= | waste=True)`, `column.field_names`,
    `u.became_kind`, `u.section_id`, `u.rom_id`, `u.block_name`; `move`'s `into=` takes a section as it was when listed.
  - A Move step may sit anywhere before `final` (small volumes first, loss and dilution after working sections); one
    after `final` is refused.
  - The pieces a step moves are written where the built-in steps wrote theirs, at the step: a coal loss under
    `Loss\Roof` and the like, thin loss under `Loss\Thin`, dilution under `Dilution\Roof` and the like, high ROM ash loss
    under `Loss\High ROM ash`, small volumes under `Small volume`; each said by where it went.
- Tests, every value of both tables compared, numbers to 1e-9 of their size (the audit's words naming the dataflow and
  the run left out):
  - `zd-commands` (the loss, section and two-block columns): loss and dilution through `final` with no cut-off and with
    B rejected at 15 %; A too thin for its roof and floor loss; a section short of its edge and other loss; a waste too
    thin for its dilution, shared out and the losses sent into it returned; loss across a coal boundary where asked;
    small volumes by a site's own column name. All the same.
  - The workflow demo (this build, made fresh): Base 1,436 leaves, 651,944 values, Reserves 50m 2,847 leaves, 1,292,538
    values: none different (largest relative difference 0); 2,102 and 4,171 moves; 0.11 s against 0.13 s (1.14×) and
    0.20 s against 0.24 s (1.20×).
  - PIT B (counts only): its 622 blocks measured, their coal interrogated, the starter dataflow made from its seam model
    with the demo's loss, dilution and working-section rows and default moistures (its own aren't set up yet), in memory:
    349 leaves, 199,628 values, none different; 787 moves; 0.04 s against 0.06 s.
  - The large mine (140,220 blocks): 72,097 leaves, 30,569,128 values, none different; 542,897 moves; 17.81 s against
    24.92 s, 1.40×, inside the 1.5× agreed.
  - `testdata/synthetic/starter_steps_match.py <project.zdp> [--counts-only]` runs the comparison on any project.
  - Python: `starter_steps` puts `loss` where `rom_loss` was.

- Workstream 5c-1 (`tables/one-list`), the shape agreed by Tim on 1 December ("Yes, all eight", the Steps plan tab's
  "5c: one list on the table"):
  - The built-in `small_volumes`, `rom_loss`, `rom_dilution` and `rom_ash_cutoff` are gone: their Rust is out, `STEPS`
    holds the six left (initialise, in_situ, join_benches, working_sections, rom, final), and the starter dataflow is made
    with the starter Move steps. A dataflow naming one is converted where it's met: as a project opens, as
    `dataflow.save` saves it, as `library.add` adds it, and as a run takes one given as it is (one being edited).
  - One list of steps: a main dataflow's add-ons are folded into it as its own steps, where a run put them (before
    `final`, table scripts last), and none is listed after: as a project opens (a table's own add-ons into the dataflow it
    owns), as `dataflow.save` saves it, and as `library.add` adds a recipe or dataflow. Add waste allocation puts its
    steps in the dataflow and saves no add-on. A list that won't fold (a step named twice) is kept, said, and run as
    before.
  - Opening converts as the file is read (`zd_core::starter_steps::one_list_on_open`, called by the project reader), at
    the same revisions, so nothing is out of date for it; the open notes say how many dataflows each part changed.
    Saved, the new form is kept.
  - A Move step's settings are read as a built-in step's were: noted for a case kept at a step, so an edited setting
    runs again from the first step that reads it; `parameters_read_in` and the app's `scriptSettings` read a starter
    step's setting constants (`ROOF_LOSS = "roof_loss"`) for Read by and the case tab's settings by seam.
  - What a step's moves did is said in the built-in steps' words (`roof loss`, `floor dilution`, `set aside as small
    volumes`, a piece sent back `returned where it lay`), so the case tab's rows and the run's notes keep their names;
    `column.say(what, detail)` says a check as a built-in step's warning did, and the starter steps say the ROM sections
    rejected by the ash cut-off and the wastes short of their dilution as before. `fixed(x, places)` writes a number to
    so many decimals. A split a move made is said as the move, not again as a split.
  - The app: Setup's part 2 is the dataflow, a list of add-ons shown only where one couldn't be folded, none added; the
    Parameters tab's add-on list likewise, with no Run an add-on; Add waste allocation says its steps are the dataflow's
    own; the case opens on `loss`; the stages place Move steps by the built-in step after them; the formula stages lose
    `rom_dilution`.
- Tests:
  - `zd-core`: a project saved before (a dataflow naming `rom_loss` and listing an add-on, a table listing its own add-on
    for the dataflow it owns) opens with one list each, `loss` where `rom_loss` was, the add-on's step before `final`,
    nothing listed, the revisions as they were, two notes; opened again, nothing to do. A starter step's settings read
    as the parameters it reads.
  - `zd-commands`: the tests written for the built-in steps run the starter steps and give the same known answers (roof,
    floor, edge and other loss; thin loss; dilution, shared out where short; the ash cut-off; small volumes; final), their
    notes in the same words; the tests of the built-in steps' working lines and the three both-ways tests of 5b are taken
    out (5b's numbers stand, and `starter_steps_match.py` no longer has the built-in steps to run). Waste allocation is
    the dataflow's own steps, before `final` with its check after; the Setup view lists no add-ons. A case kept at a step
    runs again from `loss` when roof loss is edited.
  - Python: a case kept at its small volumes step, edited and run again from it.
  - The app: 224 tests; at the desk on a fresh demo, the case tab 72/72, the Dataflow tab 56/59 (the three that fail on
    main), the library 16/16, ranges 12/12, Take in again 11/11, the shell 72/72.
  - The 16 November demo, saved before 5a with waste allocation as an add-on: opening says both dataflows' built-in
    steps are starter steps and both their add-ons are folded in; Base run again, 713,692 values the same as saved, 50m
    1,500,369, none different, with 2,102 and 4,171 moves.

- Workstream 5c-2 (`tables/row-steps`), with Tim's choice of 1 December ("Yes, keep them"): a table's row dataflows stay
  its own objects, listed in its setup with their ranges, not folded into the dataflow object (which would need a second
  field list and per-group parameter tables inside it), and run as its row steps in its one Run:
  - `reserves.run` takes the row dataflows (`row_dataflows` in its params, from the setup by `rerun_params`, always
    written in its record) and, after `final` and the table scripts, runs each on the table it made, on the rows in its
    range, in order (`run_row_steps`): one run, one record, one undo. Each dataflow, its tables, scripts and lookups are
    read for the record; one that can't run refuses the run. Its lines are said with the run's.
  - One out of date: the table's. Its setup compared as run takes in its row steps (the same dataflows and tables, ranges
    holding the same rows), the ranges they name are read as the run's, and each row dataflow is as up to date as the
    table (`it runs with Reserves Base, which is out of date`). A table run before row steps joined its Run says its row
    steps run with it now, once.
  - `table.run_dataflow` is gone; Python `run_case` runs the table once (any of its dataflows named runs the whole
    table), `out_of_date=True` only where it is. A row dataflow at its step (Haulage at its step) reads as before.
  - The app: Run is one run (Run, it's out of date; Run again), its menu listing the dataflow and its row steps in order,
    with no run of one alone; the row view's Save and run runs the table; Setup's part 3 is "Row steps after final".
- Tests: `case_dataflows` and `ranges` rewritten for one Run: Haulage on its range from its own settings, said in the
  run's lines; a run again runs it and gives the same values, read for the record, and nothing runs it alone; one out
  of date through a case's life (listed, run, its distances changed, a block changed, its range changed, a run undone, a
  block added), exact words; a range a row step names changed puts the table out of date. Python: one run, one record.
  At the desk on a fresh demo: the case tab 72/72 (Run is one Run, Run again, no dataflow alone; a row step added puts
  the table out of date, and Run runs the table with it), the Dataflow tab 56/59 (the three that fail on main), the shell
  72/72; the library check's Update from library fails on main's own build and demo too (16 checks, 1), not this change.
- Workstream 5d (`tables/recipe-moves`), decision 10: the Recipe shows moves and the Balance view reads them.
  - Each step's cell of a column (the Recipe's step pane, the notebook) carries the moves the step made in that column,
    in order, and where the column's material stood after it, BCM by destination (`ground`, `loss (roof)`, the
    underburden apart). The step before's is the block before.
  - The step pane, on a Move step: its code with each line's value on the unit followed (as before), then the moves in
    the block (off which block, where to and into which, m³, t, line, the parameter rows read), then the block before and
    after, a destination a row: before, in (what the moves sent there), out (what left it, the balance of the row), after,
    and whether the block balances (its total the same either side, to 1e-9, and nothing grown by more than was moved
    into it). `move`'s note from the script help under them.
  - The table's moves go to the app on their own (`table_moves`, `table_balance`), never with the table's other details,
    for the node of the tree shown: counted, the first 200 listed, all of them added up by step and destination. A node
    matches a column with or without the case first; a seam or bench below a block takes the block's moves.
  - The Balance view, under its stages: where the node's material ended by destination, the total against the blocks'
    in situ, the underburden apart, the moves by step and destination, and each move where there are 200 or fewer.
- Tests: `reserves_run`: the loss column's Move step cell holds its three moves (the table's) and the ends before
  (120,000 m³ ground) and after (118,000 ground, 1,000 roof loss, 500 floor loss, 500 roof dilution); no other step
  moves; under Pit three moves, two listed at a limit of two, three groups with their BCM and tonnes; under strip 2 none.
  The app: the block balance (ground first, in and out, a piece moved on again, off where the total changes or a
  destination grows past its moves), the ends in order. At the desk on a fresh demo: `loss` in the case tab lists the
  block's moves, balances and shows `move`'s note; the Balance view lists ground, the losses and the total, and the
  moves by step.

## Known limits
- No script can break the balance (a volume can't be set), so the check guards the built-in steps; the demo's run shows
  it passing.
- The blocks along the strip are in the order of the last level's words, not yet the table's own positions (0111 ws1).
- The parameter rows a move lists are those its step had read for that block or the column by the time it moved, not
  only those its own line used.
- The Balance view lists moves one by one only under 200; a pit node shows them added up by step and destination.
- The step pane lists every move in the block column, not only those off the unit followed: a move names its block
  solid, which the column's units don't carry.
- The notebook shows a Move step's trace, not the built-in steps' workings lines.
- `working_sections` stays one engine call, which still labels discarded coal, thin coal and partings itself.
- A table's row steps are its row dataflows, kept beside its dataflow and listed in its setup, not inside the dataflow
  object (Tim's choice, 5c-2); the Recipe lists them after `final`.
- `starter_steps_match.py` needs the built-in steps, so it runs only on a build before 5c-1.
