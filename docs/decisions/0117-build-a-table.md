# 0117 — Build a table: + New table makes an empty table and opens it; its schema, inputs and steps are lists on it, in any order; Analyse charts, checks and a ready-for-a-schedule test kept with it; several tables open at once

Date: 2026-12-02 · Status: accepted (Tim, 2026-12-02: "Yes go for it" on the Build a table plan, a sub-tab of the
Table model, all 14 decisions with the recommended answer to both questions)

## Why

Tim, 2 December, after seeing a plan that tidied today's reserves Setup: "I expected to have a create table option.
Once you click that a new blank table would appear. You would then set up the schema for that table - levels and
fields. We would then have the option of adding data to this table into the table from either the solids or csv as an
import step. We would then select dataflows and scripts as we want to run: this would then populate the rest of a table
or we could just leave it very simple." Templates should be there if wanted and never needed, and interrogating solids
should be one of the options. Then: "the tables are really the key capability that bring data in - let us change that
data through dataflows/scripts/formulas. Then use this for the schedule mapping process", with "significant analysis
and create plots" to check it.

That is the Table model agreed on 30 November (0111). The engine is mostly built that way, but the screens grew from
the reserves case forward:

- A table is born from a reserves run. Make a table (0116) and Take in (0110) both make a table with a reserves
  dataflow attached. No command makes an empty table, and a table's setup can't be without a dataflow.
- Levels and fields are set only on columns that already exist; there's no laying out the schema before the data.
- Take in and the CSV import (0099) each make a new table; neither adds to one already made.
- The Recipe tab is the reserves dataflow, and Interrogate is a tick in the Setup, not a step.
- There are no charts or saved views (0111 decision 12, workstream 6), and nothing says whether a table is ready for a
  schedule (0111 workstream 7).

The withdrawn plan's sketch is `docs/briefs/2026-12-02-setup-prototype.html`; this plan's is
`docs/briefs/2026-12-02-build-a-table-prototype.html`.

## Decision

A table's life is five parts, in Tim's order: **Schema**, **Inputs**, **Steps**, **Analyse**, **Schedule**.

1. **+ New table makes an empty table and opens it, in one click.** It's named New table 1 (2, 3… so names never clash)
   and renamed in place on its bar. No form, no choice screen. It replaces "+ Make a table from solids" in the Tables
   list, and on Design's Solids row it opens with the picked blocks as its first input.
2. **Everything is on the open table, in any order.** Its first tab, Build, shows Schema, Inputs and Steps, each with
   its + buttons, and Run. Nothing has to come first; an empty part says what its + buttons do. Use a template… (Reserves
   is 0116's Make a table) fills in schema, inputs and steps or adds to them; Add from library… and Copy table… stay on
   the bar. Build replaces the Setup button and view (0107). The tabs become Build, Grid, Analyse, Parameters, Ranges;
   Recipe goes, and following one block through its steps opens from a step on Build or a row in the Grid.
3. **The Tables front screen is just the tables** (Tim: "The front screen of the tables should just be the tables").
   The "Down the chain" list (0108, 0112) goes. Tables opens on the project's tables, a row each: name, levels, rows,
   last run, ready for a schedule. + New table is at the top; "‹ All tables" goes back. The library is reached from Use a
   template… and Add from library…; the Objects table stays on Design.
4. **Several tables open at once.** Each table opened gets a tab on the Tables side until closed. A tab dragged to a
   side or the bottom puts tables side by side, each with its own view, filter and chart. Follow the pick is on by
   default: a block picked in one table, or on Design, is picked in the others by its node key, and a table without it
   says so. Tabs and layout are kept with the project. Built on dockview, as Design's panels are (0076); it replaces the
   single Table box, and the pop-out window (0109) holds tabs the same way.
5. **Schema first.** Levels are added, ordered and renamed before any data (0111 workstream 1). Fields are added by
   name with their kind (Source, Entered, Written, Calculated), unit and basis (in situ, air dried, as received), and how
   they add up (adds, weighted by a field, same for all of it, worked out again, approximate). An input or step that
   brings a field the schema hasn't got adds it at the end and says so; nothing is ever dropped.
6. **Inputs are kept on the table, in a list.** From solids is Take in (copy or move onto the table's own layer, 0110);
   from a CSV is the import with its column mapping (0099); by hand adds nodes. They mix: each node keeps where it came
   from, and only nodes from solids are volumes of record (engine rule 9). An input runs when added and again only on
   Refresh (question 1); for solids, Refresh is Take in again (0114), showing what was added, gone or changed first.
7. **Steps are any kind, in one list, and none are needed:** Interrogate solids (seam grids sampled into each node),
   Dataflow, Script and Formula. The reserves dataflow becomes one dataflow step among others; the row dataflows become
   steps after it. A table with a schema, a CSV and no steps is a finished table.
8. **Run runs the steps in order**, as one undo, each step still showing each node's in and out (0115). Run doesn't
   re-read inputs. The header's Run and out-of-date state stay (0107 decision 2).
9. **Analyse: views and charts kept on the table** (0111 decision 12). A view is a filter or range, a grouping by
   levels, and the fields shown. A chart is bars stacked by a level or a words field, a line along the strip or by RL, a
   scatter of one field against another coloured by a level, or a histogram. Each is saved by name with the table and
   copied with it and with the library. Clicking a bar or point shows its rows, and its solids on Design. Weighted
   fields chart as their weighted value, never an average of averages.
10. **Checks** are named tests kept on the table and run after every Run: rows that should be none, a total within a
    tolerance of another table or a number, every block balances. A failed check shows on Build and Analyse with its
    rows. Checks never change data.
11. **Ready for a schedule.** A table says whether a schedule can map it: unique node keys, coal and waste tonnes and
    BCM with their basis, the weights its qualities are carried by, its levels named; what's missing is listed. The
    mapping itself is the scheduler's (0100 stage A, gated on Phase 4).
12. **Existing tables open converted, nothing lost.** Their take-in becomes an input; Interrogate (if run), the reserves
    dataflow, its add-ons and row dataflows become steps in today's order; fields keep their rules. Run gives the same
    numbers before and after, checked on the demo and on PIT B (counts and totals only). Opening says it converted;
    saving keeps the new form.
13. **The object model changes:** a table may be empty and have no dataflow; it holds its inputs and steps as two
    ordered lists; its views, charts and checks are kept on it. `TableSetup` becomes those lists, and Python and
    workflows read and write the same lists.
14. **Charts use Apache ECharts**, already in the locked stack for the scheduler (0100), brought in with this plan.

Questions, answered as recommended: inputs re-read their source only on Refresh, never on Run (0110's no live link);
charts are on the Analyse tab for now, a chart's marks selecting their solids on Design, a chart docked beside the view
later.

Workstreams, each with its own short plan first: 1 the engine's lists and conversion; 2 the Build tab and New table;
3 Analyse views and charts; 4 checks; 5 ready for a schedule. It finishes 0111's workstreams 6 and 7; Prepared inputs
stays on hold.

## Built

## Known limits
