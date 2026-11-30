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

## Built

- Point 4's first slice, take in: 0110 (#309, #310).
- Nothing else yet. Workstream 5 must show every block's tonnes and qualities matching today's run to 1e-9 on the
  synthetic demo and on the golden pit (counts only), and time the rewritten steps on the large mine (140k blocks)
  against today's run, before the old built-in steps go.
- The spike before the scheduler: one strip dug over 12 months through a stockpile and a simple wash with `dig`, `move`
  and `wash`, the balance shown every month and period tables cut from the log, timed on the large mine.

## Known limits

- Starlark is slower than Rust. Steps run once a case, not once a move, but a case that changes a parameter reruns its
  steps, so the large-mine timing decides whether a step stays in Starlark.
- A table whose blocks don't match today's units (plies or benches cut from one block by grid thickness) needs those cut
  as solids on the design side before take-in, or kept as fields on the block's node. Workstream 5 says which for each
  built-in step.
- Older projects open and convert (cases to tables, row dataflows to steps), and say what they converted.
