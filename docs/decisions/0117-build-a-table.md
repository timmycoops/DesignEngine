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

- **Workstream 1a, the table's own lists** (`tables/table-lists`), the engine only. Its short plan is on the Build a
  table tab (agreed 2 December, "Go for it").
  - `zd_core::table_lists`: `Table.inputs` (`TableIn`: `Solids` taken in, with the pick, the table's own layer and where
    they came from; `Table`, another table read through a mapping, 0099; `Csv`, the file, when it was read and its
    columns) and `Table.steps` (`RunStep`: `Interrogate`, `Reserves` at most one, `Rows` after it, `Script`).
  - A table saved with a `setup` is read into the lists, in a project file (`TableAt`, said in what opening converted) and
    anywhere else a table is read (`TableWire`). Saving writes the lists only. `Table::setup()` gives the reserves step,
    its pieces and its row steps back as one `TableSetup`, so the Setup view, Run again's settings, the case's state and
    the library read a table as before; `Table::set_setup` puts one in, keeping a CSV input, Interrogate and scripts
    where they were.
  - Commands: `table.new` (an empty table, New table 1, 2…), `table.add_field` (a name, words or numbers, unit, kind,
    basis and rule, empty in every row), `table.add_step`, `table.set_step`, `table.move_step`, `table.remove_step`, each
    checked by `check_steps` (one reserves dataflow at most, row dataflows after it, each object of its kind).
  - `table.take_in`'s dataflow is optional, and it takes `interrogate` as a first step. `table.import` keeps its CSV as
    the table's input.
  - Run: `Session::run_table` runs the steps in order, each its own logged run (`solid.interrogate`, `reserves.run` with
    its row dataflows, `table.script` into columns), so the run log and the views that read it are as they were, and
    joins them as one undo. A refused step takes the earlier ones back off and says which step. With `only` (a block or
    strip) it runs the reserves dataflow alone, as Run again did. Python's `run_table` and `run_case` run it; a table's
    `object()` shows its `inputs` and `steps`.
  - Tests (`crates/zd-commands/tests/table_build.rs`, `zd_core::table_lists`): an empty table and its names; fields laid
    out before data and refused where they can't be; a CSV the input and its rows exactly, unchanged by Run with no
    steps; Run giving Run again's table cell for cell on the two-block strip (70,000 m³ coal, 110,000 m³ waste in situ,
    to 1e-9); steps refused out of order; a script step after the reserves dataflow, both one undo; a refused script
    taking the reserves run back off; Interrogate as the one step on a 10 m by 10 m block of a flat seam 2 m thick
    (column 200 m³, RD 1.5, ash 20 %, to 1e-9), the design's own solid untouched; a setup saved before read into the
    same lists.
  - The demo saved before 0117: both tables (1,436 and 2,847 rows, 455 columns) open converted, each a solids input and
    a reserves step, and Run gives every number they held, the largest difference 0; only the audit columns differ,
    naming the new run and the revisions it read. Opened, run, saved and opened again in 3.2 s, with nothing converted
    the second time. The workflow demo script gives its recorded totals.

- **Workstream 1b, inputs on a table already made** (`tables/table-inputs`), the engine only.
  - `table.add_input`: solids taken onto the table's own layer as Take in does (`take_solids`, shared with
    `table.take_in`), or a CSV, from a file or its text, named in the `input` column (the file's name unless given, `2`,
    `3`… where taken). `table.add_rows`: rows typed in, after the table's rows (`TableIn::ByHand`).
    `table.refresh_input`: a CSV read again from its file. `table.remove_input`: an input and its rows taken off, solids
    taken in staying on the table's layer. `table.read_solids`: a table's rows read again from its own solids.
  - With no reserves dataflow, a table's rows are its inputs' rows (`merge_input_rows`): a row a solid (`solid_rows`:
    `input`, `name`, `volume` of record, each attribute numbers or words, all Source), a CSV's rows, rows typed in. The
    `input` column says where each came from, so Refresh and taking an input off touch only its rows. A field an input
    brings that the table hasn't got goes at the end and is said; a field laid out before is filled in place with its
    rule kept; words into a field of numbers are refused. A value typed into an entered field stays with its row by name.
  - `table.take_in` with no dataflow fills a row per solid at once. Run on a table with solids and no reserves dataflow
    reads its rows again from its own solids after its Interrogate steps, so the row shows what Interrogate wrote; it
    never reads the design (that is Take in again).
  - Refused in plain words: a CSV or rows by hand on a table whose reserves dataflow makes its rows; a second solids
    input (Take in again adds to them); taking off the solids its reserves dataflow reads; Refresh on solids (Take in
    again), on rows by hand, or on a CSV given as text.
  - Tests (`crates/zd-commands/tests/table_inputs.rs`, 7, and Interrogate's in `table_build.rs`): strip 3's eight
    solids added to an empty table, a row each, 180,000 m³ with 70,000 m³ of coal, to 1e-9, the design's solids as they
    were; a CSV filling fields laid out first and bringing one more; rows typed in, and a value typed against a solid
    kept when Run reads the solids again; a solid edited on the table's layer read on Run and the design never; a CSV
    read again on Refresh and not on Run (185,000 then 183,000 m³), then taken off with its row; an imported table
    refreshed whole; a reserves table's refusals, and solids added to one read by its run (70,000 m³ of coal); the
    Interrogate block's row showing 200 m³, its column 200 m³, RD 1.5 and ash 20 %, and one undo putting it back.
  - Timing on the demo: its 3,580 blocks of the 50 m case added to an empty table in 40 ms (3,580 rows, 28 fields), and
    Run reading them again in 19 ms, the volume the same.

- **Workstream 2a, the front screen and New table** (`tables/front-screen`). Its plan is on the Build a table tab
  (agreed 2 December, "Yes, build 2a", with Library as a page of its own and no Analyse tab before workstream 3).
  - The Tables side opens on its front screen (`panels/TablesSidePanel.tsx`, `TablesHome`): every table of the project,
    a row each, with its levels top down, rows, what it's made from (`madeFromWords`: its inputs, then its steps), when
    it last ran (`lastRunWords`), and a dash under Schedule until workstream 5. The list comes from the engine
    (`tables_list`, the Tauri `tables_list`): every table but the Objects table's own formulas, a run "last" when
    `reserves.run`, `table.read_solids` or `table.script` wrote it.
  - + New table runs `table.new` and opens the table with its name ready to type over (`nameOnOpen`, `takeNaming`); a
    table's name is renamed in place on its bar by `object.rename`. ‹ All tables on the bar goes back. Make a table from
    solids stays beside + New table until workstream 2c.
  - The Down the chain list is gone, with its folding. The library is a page of its own from the front screen's Library
    button (`libraryRows`), with + New script and the library file. A table asked for as an input opens as a table; the
    Objects table stays on Design. The Inputs tool and item are gone; a CSV imported opens the front screen.
  - Tests: the engine's list (`table_build.rs`: every table, its rows, inputs, steps and last run before and after a
    run); the app's (`tablesSide.test.mjs`: the front screen first, ‹ All tables, a table gone or none asked for, the
    name ready once, the library's rows, the words). Desk on the demo: the case check 74/74, fields 17/17, library
    17/17 (the front screen, the library page, + New table renamed and listed with no rows), shell 73/73.

- **Workstream 2b, the Build tab** (`tables/build-tab`).
  - A table's tabs are Build, Grid, Parameters and Ranges (`panels/BuildView.tsx`); a new table opens on Build. The
    Recipe is no tab: the reserves dataflow a step at a time opens from its step's Its steps, with ‹ Build back.
  - **Schema**: its levels top down (none until Levels… sets them: a table built from its inputs has no guessed levels,
    `guessed_levels`), its fields with what fills each, unit, basis and how it adds up, the first ten and the rest a
    click away; Levels… and Fields… (the dialogs of 0111); + Field (`table.add_field`).
  - **Inputs** (`table_build_view`): a row each, its kind, what it reads, the rows it gave; Refresh (a CSV read again,
    or Take in again for solids) and Remove. + From solids asks Make a table's first question (a design layer, only
    some by a filter, copied or moved); + From a CSV picks a file; + By hand types a row as `name: value; …`
    (`byHandRow`).
  - **Steps**: a row each with up, down and Remove; + Interrogate (a seam model), + Reserves dataflow (a dataflow and the
    seam model ordering its columns, made the table's own by `table.own_recipe`, one undo with the step), + Row dataflow,
    + Script, + Formula (the calculated column editor). The reserves step's Settings… is today's Setup view, Done or Esc
    back to Build; the notebook's Settings… opens it there too (`openSettings`).
  - **Run** (`panels/tableRun.ts`): the engine says what it will run (`table_run_steps`, `PlannedRun`, Tauri
    `table_run_steps`); the app runs them one at a time, each said as it goes, Cancel between them, joined as one undo
    (`joinRuns`); a run refused or Cancel takes back everything the Run did (`undoTo` in the workspace). The top row's
    Run and the notebook's Save and run run the same way. `Session::run_table` runs the same list. Row dataflows run
    inside the reserves run and are said with it.
  - Tests: the engine's plan (`table_build.rs`), the Build tab's read of inputs and steps (`table_inputs.rs`), no guessed
    levels for an inputs-built table; the app's `buildTab.test.mjs` (a row typed in, Run said a step at a time, a new
    table on Build, Settings… read once). Desk on the demo: library 22/22 (a new table built on Build: + Field, the 9
    blocks taken in, 1,815 rows, + Interrogate, Run as one undo), case 74/74, fields 17/17, ranges 12/12, take in again
    11/11, shell 73/73. The dataflow check's five failures are the same on main.

- **Workstream 2c, templates** (`tables/templates`).
  - **Use a template…** on a table's bar (`panels/ReservesTemplate.tsx`, words in `panels/templateAsk.ts`) offers
    Reserves: Make a table's questions asked of the table open. Which blocks (only where it has no solids yet: a design
    layer, only some by a filter, copied or moved), which geology (the seam model, and Read each coal block's qualities
    on Run, an Interrogate step), how they're worked out (Like a table, From the library or A fresh starter, as 0116).
    What it will add is said before it does; Add Reserves adds the solids input, the Interrogate step first and the
    reserves dataflow after it, made the table's own, then runs it if Run it is ticked, the lines ticked off as it goes,
    all of it one undo. A table with a reserves dataflow already is told why not.
  - Make a table's own page, its panel and its tool are gone (`make` retired: a saved layout's tab is closed). The front
    screen has + New table and Library only. Design's Solids row is **New table from these blocks**: a new table with
    the blocks the tool works on as its first input, copied, opened on Build with its name ready to type over, one undo.
  - **Interrogate reads coal only**: a table's Interrogate step runs on its coal solids where any says its `material`,
    every one where none does, as Make a table picked them; a table whose solids are all waste is refused before
    anything runs. A waste block is never written a seam's qualities.
  - **Rows from its solids give way to the reserves run**: a table that read its solids a row a solid before the
    reserves dataflow was a step has those rows replaced by the run's, said in a note; an input-only column left
    empty goes with them, so the run's column of that name is written as the run writes it (`without_solid_rows`).
  - Tests: the engine's `the_reserves_template_on_a_new_table_gives_make_a_table_s_numbers` (a new table, the blocks as
    its input, the reserves dataflow as a step: every figure as Make a table's, 70,000 m³ coal and 110,000 m³ waste in
    situ exact to 1e-9 relative; only the audit's dataflow name differs, its own copy) and
    `interrogate_reads_the_table_s_coal_solids_and_leaves_its_waste` (RD 1.5 on the coal block, none on the waste, waste
    alone refused); the app's `reservesTemplate.test.mjs` (what it will add, why not, the lines, a table with its solids
    or its Interrogate already) and the tools and Tables side tests (no Make a table panel or tool, the Solids row's New
    table).

- **Workstream 2d, tabs** (`tables/table-tabs`).
  - **The Tables side is a dock of tabs**, as Design's panels are (0076): the Tables tab, fixed, holds the front screen,
    the library and the schedule; a table opened from the list opens in a tab of its own, named for it and renamed with
    it, and opened again goes to its tab. A deleted table's tab closes. Closing a tab puts the next to its right in
    front, or the one before it, or the Tables tab on the page it showed.
  - **Each tab keeps its own**: how the table is shown (Build, grid, parameters, ranges, its steps), its own parameter
    table or dataflow open, its grid's filter, node and fields, and its steps' place, while another is in front. Its
    settings asked for open on its own Build only.
  - **Tabs drag side by side**, dockview's own drag; two tables on screen at once each show their own.
  - **Follow the pick**, on by default as before: a block or node picked in one table's grid is picked in every other
    open table following the pick, by its node key (its levels' values by level name, top down, as deep as that table
    holds them: a block it hasn't, its strip); a solid picked on Design is followed by each table as before. A table
    without the node says so, in orange beside Follow the pick: the first level it lacks and where it stands instead
    ("no block B9 under S3 in this table, so it shows S3"), or that it stays where it was when it lacks the top level or
    shares no level with the pick (added 4 December, after Tim asked about picks across a split screen; `followSaid`).
  - **Kept with the project**: the tabs and their layout are display state (`Display::table_tabs`, saved in the `.zdp`,
    never a revision, not unsaved work), written a moment after the layout changes and laid out again as the project
    opens. The pop-out window holds the dock as it is.
  - **No picker on the top row**: Run runs the table in front, or the one last in front while the Tables tab is; a
    table with no reserves dataflow is said to run on its Build.
  - Tests: the engine's `.zdp` round trip keeps `table_tabs` (`zd-io/tests/zdp.rs`); the app's `tableTabs.test.mjs`
    (a tab a table, opened again its tab, views and parameters per tab, the Tables tab's page kept, closing, a layout
    laid out again, a pick told once a pick, the same node by level names in another tree) and the Tables side and
    Build tab tests per table. Desk on the demo: library 28/28 (opened again its tab, each tab as it was left, Base
    and 50m side by side following one pick, saved and reopened laid out the same, no pick carried over), case 77/77,
    fields 17/17, ranges 12/12, take in again 11/11, shell 72/72 (the pop-out takes the tabs with it). The dataflow
    check's three failures are among main's five.
  - A new table's name keeps the focus while the dock puts its new tab in front (it took it a moment after, once in
    six desk runs).

### Workstream 3a, views and charts in the engine (agreed 3 December: "Yes, build 3a")

The plan's three questions answered as recommended: a histogram weighs each row by its field's own weight, with a
Count rows switch; a scatter shows every row up to 50,000 points, then an even sample, said on the chart; charts in the
report wait (3c, later).

- **Kept on the table** (`zd_core::analyse`): `Table.views`, each a `TableView` (its filter words, the word columns
  grouped by, the fields shown, the sort: what the Grid shows, by name), and `Table.charts`, each a `TableChart` (bars,
  line, scatter or histogram; its filter words; its fields; what it goes along, a step, what it's split by; Count rows).
  Both keep a range by its id, as every filter's words do (0113), so a renamed range follows and a range a view or chart
  uses can't be deleted. Saved in the `.zdp` with the table's other settings; a table saved before opens with none.
- **Commands**, each the table's next revision and one undo: `table.save_view` and `table.save_chart` (a new one, or
  one changed by its name or id, its name unique on the table), `table.remove_view` and `table.remove_chart`. A chart
  is refused where its kind lacks what it needs (bars one field along a level or words column, a line one field or
  more, a scatter two, a histogram one), where a field charted holds words, where bars go along numbers, or where a
  line along a field of numbers has no step.
- **Carried**: Copy table copies them; Compare lists a view or chart only on one table, or set differently, after the
  ranges; a library recipe keeps them with their words naming ranges by name, and Add from library puts them back
  naming that table's ranges by id, their keys mapped as a range's are. A Run keeps them.
- **Worked out in the engine** (`zd-commands/src/table_chart.rs`, `table_chart`): every bar, step and bin added up by
  its field's own rule over its rows (`add_up_column`, the Grid's; a calculated column's `group_value`), so a quality
  is weighted by its tonnes and never an average of averages. Bars go along a level or words column in its own order
  (its positions, a seam's stack, a bench's RL, else natural), stacked by a second one, each series saying whether it
  adds up (tonnes stack; a quality's bars sit side by side). A line takes one or more fields along a level, or along a
  field of numbers in steps of a width. A scatter is a point a row with both values, coloured by a level. A histogram
  bins one field (a width, else 20 even bins over its values, each bin from its start up to its end, the last closed),
  each bin its rows' weight: a weighted field's weight (its field, times the other where it has one), a ratio's `per`,
  a thickness, width or dip's area; a field with no weight of its own counts rows and says so. Each mark carries the
  rows under it and the chart's words with its own (`strip: 2`, `seam: L`); `chart_mark_rows` gives its rows exactly,
  for clicking through in 3b. Bins wider than 2,000 are refused, saying so.
- **Read** by the app as `table_chart` and `table_chart_rows` (a saved chart or one being set), and by Python as
  `table_chart(table, chart)`; Python's `table_grid(table, ask)` reads the Grid as the app does, and a table's
  `views` and `charts` show on `object()`.
- Tests (`zd-commands/tests/table_charts.rs`, tolerance 1e-9 relative): three strips of 100, 200 and 300 t make bars of
  exactly those, stacked by seam to the same; ash at 10 % on 100 t and 20 % on 300 t charts as 17.5 %, not 15 %; a line
  of ash along the strips is 10, 13.6 and 20 %; a histogram of ash in 5 % bins holds 220, 80 and 300 t, adding up to the
  600 t total, counted 2, 1 and 1 with Count rows, and a histogram of tonnes counts rows and says so; a scatter has a
  point a row the filter keeps, and 140,000 rows show 50,000 points, every 2.8th, said; a calculated column charts by
  its own rule; save, change, undo, refusals and remove; a range renamed is followed, and its delete refused naming
  the view and chart; the `.zdp` round trip. `tests/ranges.rs` carries them through Copy table, Compare, a Run and a
  library recipe; a bin's edges are checked where twenty steps add up a rounding short of the largest value, which a
  first PIT B run found (one row of 622 left out of its histogram). Python: a chart saved and read, against the Grid.
- Desk: on the demo (`workflow demo reserves table`), bars by strip of in situ coal tonnes and two qualities on Reserves
  Base and Reserves 50m: 36 bars, each equal to the Grid's strip row (largest difference 0).
  PIT B (draped blocks, counts and timings only): a table of its 622 blocks from solids, bars of volume equal to the
  Grid's rows (largest difference 0), a histogram of all 622 rows, a scatter of 622 points, each under 1 ms. The large
  mine (synthetic): a table of its 140,220 blocks from solids in 16 s, bars in 8 ms equal to the Grid, a histogram of
  every row in 3 ms, a scatter of 50,000 of 140,220 rows in 98 ms (release build, read from Python, so with the reply
  turned into Python's objects).

### Workstream 3b, the Analyse tab (Tim, 3 December: "Merge, then 3b")

- **Analyse, a tab of every table** (Build, Grid, Analyse, Parameters, Ranges; `panels/AnalyseView.tsx`): down the left
  its views and charts by name, with **+ View** (the Grid, to set one up and Save view…) and **+ Chart**; the chart
  picked fills the rest. Each table's tab keeps the chart picked and the form as typed while another tab or table is in
  front.
- **A chart's short form** on the kit: kind (Bars, Line, Scatter, Histogram, each with a line on what it draws); its
  field or fields (a scatter's Across and Up; a line's, one more box while there's room), each listed with its unit and
  rule in words (`adds up`, `weighted by tonnes`); Along and stacked by (or split by, coloured by); a bin width or step;
  Count rows for a histogram; Of, the filter with ranges by name; its name. It redraws a moment after each change,
  saying what it waits for (`Pick what the bars go along`); **Save chart** keeps it by name, a saved one is changed in
  place or deleted, each one undo. A chart not yet saved is drawn under the nil id, which the engine reads.
- **Drawn with ECharts** (decision 14, `echarts/core` with only bars, lines, scatter, grid, tooltip and legend): the
  app's light or dark look read from its own colours; the series in a fixed order of eight colours checked for
  colour-blind and normal sight (adjacent pairs); bars that add up stacked, a quality's side by side; a legend for two
  series or more; tooltips with tonnes whole and qualities to two places. A histogram's and a line's step labels read to
  two figures of the bin width (`1.3773–1.382`); the words behind them keep the exact edges.
- **A click** on a bar, step, bin or point shows its rows under the chart (`table_chart_rows`, now `mark_rows`: how
  many, the first 200 with their name or level words and the chart's fields, and every solid on their leaves, the same
  leaves the Grid's own Select its solids matches); **Select its solids** picks them on Design.
- **Views on the Grid**: **Save view…** keeps the grid's filter, grouping, fields and sort by name (`table.save_view`;
  one of the name already is changed); a **View…** picker opens one, and a view on Analyse opens the Grid as it was kept
  (`askGrid` with `then: 'open'`). A view's fields stand in for the Main fields / Every field choice until that's
  changed.
- **Read** for the tab: `table_analyse` (`analyse_lists`): views and charts with their words naming ranges by name, the
  columns of words a chart goes along (levels first), each field of numbers with its unit and rule, the ranges.
- Tests: `zd-commands/tests/table_charts.rs` adds strip 2's bar clicked giving its two rows (U 120 t, L 80 t) and the
  two solids on them, not strip 1's or 3's, capped to one row shown with both counted and both solids picked, a
  scatter's point its own row; and Analyse's lists (ranges by name, strip and seam to go along, tonnes `adds up`, ash
  `weighted by tonnes`). A bin's label reads to two figures of its width. `app/tests/analyse.test.mjs`: the form's
  waits in words, what each kind keeps, the field boxes, a chart saved only with a name and changed by its id, a view's
  parameters, a click on a bar (an empty one picks nothing) and on a point by its row in whichever colour it was drawn,
  stacked against side by side, the line over a mark's rows.
- Desk (`--analyse`, `bench/analyseCheck.ts`, on a copy of the demo pit): Reserves Base on Analyse; + Chart drew in situ
  coal tonnes by strip stacked by seam (6 strips, U, M, L); U on strip 4 clicked showed its 65 rows, and Select its
  solids picked the 83 solids on them; saved as Check tonnes; a histogram of in situ RD (weighed by volume, 961 rows
  with none left out, said); on the Grid `strip: 1-2` saved as Check view, the filter cleared and the view opened from
  the picker and from Analyse (469 of 1,436 leaves each time); the project saved and opened again, the chart and view
  still there and the chart drawn. The check found two faults, fixed: a chart not yet saved was sent with an empty id,
  and + Chart pressed as a save came back was tied to the chart just saved.

### Workstream 4a, checks in the engine (agreed 3 December: "Yes, build 4a")

The plan's three questions answered as recommended: a failing check never stops a Run; checks are worked out whenever
shown, not stored with the run; Use a template (Reserves) adds the starter check Every block balances, which lands with
the app in 4b, where checks first show.

- **Kept on the table** (`zd_core::analyse`): `Table.checks`, each a `TableCheck` by name, one of three kinds.
  - **No rows like these**: a filter (ranges allowed). It passes when no row fits; failed, it lists them.
  - **A total within a tolerance**: a field's total by its own rule over a filter, against a number or another table's
    total of the same field (or one named) over that table's own filter. The tolerance is a percent of the other total
    or an amount in the field's unit; none is exactly. It says both totals and the difference: `tonnes 600 t against
    Strips 50m's 590 t: 10 t more (1.69 %), more than 1 %`.
  - **Every block balances**: for each block column its last run kept the ends of (`Table.ends`), what ended where, less
    what a run adds below the model (underburden), against the in situ volume of its rows (every `Insitu\…\volume`
    field that adds up), to a millionth. A table no run has moved anything on says there is nothing to balance.
  Words keep ranges by id, so a renamed range is followed and a range a check uses can't be deleted, nor one another
  table's check holds a total against. Another table is kept by its id and by its name. Saved in the `.zdp`; a table
  saved before opens with none.
- **Commands**, each the table's next revision and one undo: `table.save_check` (a new one, or one changed by its name
  or id, its name unique on the table) and `table.remove_check`. Refused: no rows like these with no words, a total with
  no field or nothing to hold it against (or both a number and a table), a field of words, a field with no rule to add
  it up by, a tolerance below 0, a range the table hasn't.
- **Carried**: Copy table copies them; Compare lists a check only on one table, or set differently; a library recipe
  keeps them with their words naming ranges by name and the other table by name, and Add from library puts them back
  naming that table's ranges by id and finding the other table by name (said where there's none). A Run keeps them.
- **Worked out** (`zd-commands/src/table_checks.rs`): `table_checks` gives each check's outcome (passes, fails, or
  can't tell and why: the other table gone, a field gone or without its rule, nothing run), what it found in words,
  the rows behind it and a total's two totals; `check_rows` gives a check's rows (the first `limit` with the field it
  reads, or the in situ volumes for a balance) and the solids on them, as a chart's mark does. Totals use the Grid's
  `add_up_column` through `field_total`, so a quality is weighted by its tonnes.
- **Read** by the app as `table_checks` and `table_check_rows` (bridge types ready for 4b), and by Python as
  `table_checks(table)` and `table_check_rows(table, check, limit=200)`; a table's `checks` show on `object()`.
- Tests (`zd-commands/tests/table_checks.rs`, tolerance 1e-9 relative), on strips 1 to 3 (strip 1 U 100 t at 10 % ash;
  strip 2 U 120 t at 12 % and L 80 t at 16 %; strip 3 U 300 t at 20 %): ash over 15 fails with two rows (2 L at 16,
  3 U at 20); ash over 25 passes; tonnes 600 against 600 passes at no tolerance, and against 590 fails at 1 % (10 t,
  1.69 %) but passes at 10 t; strip 2's ash is 13.6 % by tonnes, 0.4 off 14, within 0.5; against a copy with one row
  10 t lighter the difference is exactly 10 t, and strip 3 alone 3.45 %; the other table renamed is still found, and
  deleted can't tell; every block balances with underburden left out, and a block 1 m³ short fails naming it, its rows
  that block's; save, change by name (same id), undo, refusals, remove; a range renamed is followed and its delete
  refused naming this table's check and another table's; the `.zdp` round trip. `tests/ranges.rs` carries a check
  through a Run, Copy table, Compare and a library recipe (its range by id there, another table found by name).
  Python: a check of each kind saved and read, its rows, removed.
- Desk (release build, read from Python, so with the reply turned into Python's objects):
  - The demo: Every block balances on Reserves Base (all 90 blocks) and Reserves 50m (all 180), 1 ms each; Base's in
    situ coal tonnes against 50m's within 0.1 % passes (0.107 t apart); in situ coal under 1,000 t fails on 71 rows,
    whose 110 solids are found.
  - PIT B (draped blocks, counts and timings only): a table of its 622 blocks from solids; no rows like these fails on
    147 rows, both totals pass, the balance can't tell (no run); all four under 1 ms.
  - The large mine (synthetic): a table of its 140,220 blocks from solids in 18 s; all four checks in 22 ms; the 34,347
    rows of a failed check listed (200 shown) in 38 ms.

### Workstream 4b, checks on screen (Tim, 3 December: "Yes, build 4b")

- **Build** has a fourth section, **Checks**, under Steps, with **+ Check**. Each check is one line: a tick, a cross or
  a question mark, its name, and what it found; a failed one has its rows as a button, and every one a pencil to change
  it and a bin to take it off (each one undo). The heading says how many fail, and that a check never stops Run. The
  lines are worked out again whenever the table or a table it is held against changes, so they follow a Run.
- **The form** (`panels/ChecksView.tsx`, words in `panels/checks.ts`): the kind first (No rows like these, A total,
  Every block balances), then what that kind needs: the rows it looks for (the filter box, ranges offered); or the
  field it adds up (only fields with a rule to add them up), the rows it adds up, a number typed or another table (its
  field, where not the same, and its rows), and the tolerance in percent or the field's unit (0.1 % to start; empty is
  exactly); then its name (Every block balances comes named). Until it's whole, the form says what it still waits for,
  in a planner's words, and Save waits; what the engine refuses is said in red under it.
- **Analyse** lists the table's checks under views and charts, each with its mark; + Check there goes to Build. A
  check picked shows its line, its rows (the first 200, with the field it reads, as a chart's mark does) and **Select
  its solids**, which picks them on Design; Change on Build goes back. A failed check's rows button on Build opens it
  there. The rows box is the mark's (`panels/RowsBox.tsx`), shared.
- **The Tables list** has a Checks column: a red cross and which fail (`✗ 1 of 3 fails: No small coal`), a question
  mark where some can't tell, a green tick where all pass, a dash where there are none. `tables_list` works each
  table's checks out once (`checks`, `checks_failing`, `checks_cant_tell`), only for a table with checks.
- **Use a template (Reserves)** adds the starter check Every block balances after the table's run, said in what will
  happen and in its progress, unless the table has a balance check already or one by that name.
- Tests: the engine's `tables_list` names a table's failing checks (3 checks, High ash failing, 1 can't tell; none on
  a table without); the app's `checks.test.mjs` (7): the kinds' words, a new draft of each kind, a saved check back in
  the form, what the form waits for (each kind, commas stripped from a typed number, a tolerance below 0), the
  parameters sent, the Tables list's words, the rows' words; `reservesTemplate.test.mjs` adds the starter check and
  leaves it out where there is one. App tests: 266 pass.
- Desk (release build, `--bench --checks` on a copy of the demo, pictures in the light look): Build's empty Checks with
  + Check; Every block balances saved, named for it, passes (all 90 blocks balance); in situ coal under 1,000 t fails
  on 71 rows; Base's in situ coal tonnes against Reserves 50m's within 0.1 % passes (0.107 t apart, under 0.001 %); the
  Tables list's cross beside Base naming No small coal, a dash beside 50m; the rows opened on Analyse under the check,
  110 solids, Select its solids picks them on Design; changed to under 500 t (57 rows), undone; taken off and back by
  undo; saved and opened again, the three checks there and saying the same.

### Workstream 5a, ready for a schedule in the engine (Tim, 3 December: "Yes, build 5a")

**Changed 2027-01-01 (0149):** the coal and waste line is now anything to dig, by the table's own names.

The plan's three questions answered as recommended: a failing check doesn't stop "ready", it's said beside it; the
schedule quantities (`Scheduled\` fields) are said, not asked for; coal and waste are found by name, picking them stays
the scheduler's mapping. Nothing new is kept on a table.

- **The read** (`zd-commands/src/table_ready.rs`): `schedule_ready` gives four lines, each passing or saying what's
  missing, with the fields or rows behind it:
  - **Levels a schedule can follow**: the block level is the one just above the seam level (the last where there's
    none), the strip level the one above that, as the nodes next to one are found (0111). It says the order along the
    strip: the block level's positions, else by name in natural order.
  - **Every node named once**: the first ten rows that repeat a name or have none, by row, and how many more.
  - **Coal tonnes and waste BCM**: a coal field in t and a waste field in m³, each adding up; the coal tonnes with a basis.
    Found as a reserves table names them (in situ first, then another stage), else by unit and the word coal or waste
    in a field's name (`coal_t`, `waste_bcm`). Waste BCM needs no basis: a bank volume is in situ by its unit.
  - **Qualities carried by tonnes**: a quality is a field in % or per kg, or an approximate one (CSN, HGI). Each is
    weighted by a field in t, or by a volume times a density; one with no rule, one that adds up, or one weighted by an
    area, a length or a volume alone is named. A density, a dip, a thickness or a centroid isn't a quality and keeps
    its own rule (the demo's centroids are weighted by volume, rightly).
  Whole, it says `ready`, `ready for coal and waste only` (no `Scheduled\` field), or `2 missing: levels, coal and
  waste`, with `; 1 check fails` after where one does.
- **Read** by the Tables list (`tables_list`: `schedule_ready`, `schedule_missing`, `schedule_said`, for 5b's Schedule
  column), by the app as `table_schedule_ready` (bridge `tableScheduleReady`, `ScheduleReady`), and by Python as
  `table_schedule_ready(table)`.
- Tests (`zd-commands/tests/table_ready.rs`, exact words), on pit P › strips 1 and 2 › blocks › seam U, three nodes,
  in situ coal tonnes with a basis, waste volume, ash by tonnes, RD by volume: all four pass, ready for coal and waste
  only, and ready with a `Scheduled\` field; the block level's positions said as its order; levels strip › seam
  crosses levels (and names, as strip 1's two blocks become one name), seam alone has nothing above it, no levels
  says so, and no seam level takes the last level as the block; two rows named 1_B1_U named with both rows, a row with
  no words named; coal tonnes with no basis named, waste missing said, a CSV's `coal_t` and `waste_bcm` found, in situ
  coal before ROM's, coal tonnes that don't add up not taken; ash by area, by volume alone, with no rule and adding up
  each named, ash by volume × RD passes, a yield % worked out again isn't weighed, a centroid in m isn't a quality, an
  approximate CSN by area is named; three lines out said in order; a failing check said beside a ready table, the
  Tables list's words for a ready table and one with two missing, and the table's revision unchanged. Python: a CSV
  made ready, missing coal and waste until its coal tonnes have a basis.
- Desk (release build, read from Python): the demo's Reserves Base (1,436 rows) and Reserves 50m (2,847) are ready,
  37 qualities carried by tonnes and 38 schedule fields each, in 0.5 and 0.9 ms. PIT B (counts and timings only): a
  table of its 622 blocks read from solids has 2 missing (levels, coal and waste), as a table with no Interrogate and
  no levels should, in 0.1 ms. The large mine (synthetic): its 140,220 blocks read from solids, the same 2 missing, in
  48 ms.

### Workstream 5b, ready for a schedule on screen (Tim, 3 December: "Merge, then 5b")

- **The Tables list's Schedule column** (`ScheduleCell`, words in `panels/scheduleReady.ts`): a green tick and `ready`
  or `ready for coal and waste only`, or an orange `!` naming what's missing (`! 3 missing: levels, names, coal and
  waste`); a failing check is added after (`; 1 check fails`) and doesn't turn it orange; a dash for a table with no
  rows yet. Its tip says the four lines.
- **Build's last part, Ready for a schedule**, under Checks: a headline (`Ready: a schedule can map it, with its 38
  Scheduled fields.`, `Ready for coal and waste only: it has no Scheduled fields.`, or what's missing, in orange), the
  four lines each with a tick or an orange `!`, its title and what it found, and the table's Scheduled fields under
  them. Beside a line not met, the button that fixes it: **Levels…** (the levels dialog), **Fields…** on the field it
  names (coal tonnes with no basis open it showing only the fields needing one), or **Show them**, which opens the Grid
  filtered to the first node named twice. Worked out whenever the project changes, as checks are.
- **The engine** adds to the names line a filter picking the first node named twice (`when`): its name where the table
  has a name field, else its word at each level. And the coal a schedule maps is the first coal field found (in situ
  first), which must carry its own basis: before, in situ tonnes with no basis were stood in for by ROM's, which have
  one, and the table read ready (found by the desk check below).
- Tests: `table_ready.rs` adds the Grid's filter for a node named twice (its words at each level; by name where there's
  a name field; none for rows with no name) and in situ coal with no basis said even where ROM's has one. The app's
  `scheduleReady.test.mjs` (3): the list's words (tick, orange, dash, a failing check said), Build's headline (ready
  with 1 or 2 Scheduled fields, coal and waste only, missing, checks failing), and each line's button (none when met;
  Show them only with a filter; Fields… on the coal field showing only those needing a basis). App tests: 269 pass.
- Desk (release build, `--bench --ready` on a copy of the demo, pictures in the light look), 13 of 13 yes: the Tables
  list ticks Base and 50m `ready`; Base's Build ends with the four lines met, no buttons, and its 38 Scheduled fields
  named; a table typed in by hand, two of its three rows named A and no levels, goes orange on the list (`3 missing:
  levels, names, coal and waste`), with Levels…, Show them and Fields… on Build; Levels… opens the levels dialog; Show
  them opens the Grid filtered `name: A`; both undone. Base's in situ coal tonnes' basis taken off: the coal line says
  so with Fields…, which opens on that field among the 16 needing a basis; undone, ready again; saved and opened again,
  saying the same.

### Workstream 3c-a, a table's own report (Tim, 4 December: "Go for three c", the three questions as recommended)

- **One HTML page a table** (`Session::write_table_report`, `table_report.rs`; the page `table_report_html.rs`), in the
  project's reports folder beside the `.zdp` as the workflow report's (0068), named `<table> table report <date>
  <time>.html`, never over an earlier one. It uses the workflow report's look and script and fetches nothing, so it opens
  offline, emails as it is and prints. At its head the table: project, rows, levels, when a run last wrote it (as the
  Tables list says, `builtin::last_run`), when the page was made; then Ready for a schedule as Build shows it (the
  headline, the four lines, the Scheduled fields folded), the checks with what each found, each saved chart, the saved
  views by name only (question 3), and the inputs and steps.
- **Each chart drawn by the engine as SVG** (question 1) from `table_chart`'s marks, so the report and Analyse are
  worked out once: bars stacked where each series adds up and there's more than one, else side by side; bins; a line a
  field, broken where a place has no value; a scatter's points coloured by their word. Analyse's colours in its order
  (light, and dark where the reader's browser is), its axis names, from zero as on screen; round steps on the value
  axis; the places' words thinned so they don't run together. Each mark's value and rows are its tooltip. Under it its
  numbers: a row a place, a column a series, a total column for a stack, a total row for series that add up (never
  for a quality: its total isn't the sum of its bars), and the rows under each, sorting and saving as CSV; a scatter
  says how many points of how many rows. A chart that can't be worked out says why in its place; one with no rows says
  so in the plot.
- Python: `table_report(table)` gives the figures, `write_table_report(table, folder=None)` writes the page. No
  command: writing a report changes nothing in the project (the workflow report's way).
- Tests: `table_report.rs` (5) on the 3a table (strips 1 to 3): each chart's marks are `table_chart`'s; the stacked
  bars to one scale within 0.15 of a unit, strip 2's L sitting on its U and its stack two thirds of strip 3's; the
  numbers table's strip 2 row (120, 80, 200 t, 2 rows) and total (520, 80, 600 t, 4 rows); ash by strip 13.6 % (by
  tonnes, not the rows' 14 %) with no total row; the line's three points; the bins' 220, 80 and 300 t adding to 600 t;
  the scatter's four points and its legend; nothing fetched (no `http`, `src=`, `url(`, `@import`, `<link`); a table
  with no charts, checks or views saying so; a chart with no rows; the page beside the project, refused before it's
  saved, a second in the same minute a file of its own. Unit tests: the axis steps and values as Analyse writes them.
  Python: a chart's figures and the page written.
- Desk (each table's coal by strip stacked by seam, a histogram, a line and a scatter saved, then the page written;
  stacked bars against the Grid's groups):

  | Project | Rows | Worked out (best of 3) | Written | Page | Bars against the Grid |
  |---|---|---|---|---|---|
  | Demo, Reserves Base | 1,436 | 2 ms | 3 ms | 71 KB | 6 strips × 3 seams, worst 4.8e-16; whole 9,166,575 t |
  | Demo, Reserves 50m | 2,847 | 3 ms | 3 ms | 113 KB | the same strips, worst 5.1e-16 |
  | PIT B draped blocks (a table read from its solids) | 622 | 1 ms | 2 ms | 51 KB | worst 5.8e-16 |
  | Large mine 1m (read from its solids) | 140,220 | 140 ms | 82 ms | 2.6 MB | 20 seams, worst 8.8e-15 |

  Every page fetched nothing, and every stacked chart's whole in its numbers table matched its bars. The large mine's
  scatter draws 50,000 points of 140,220 (the chart's even sample), most of its 2.6 MB.

### Workstream 3c-b, on screen (Tim, 4 December: "Build 3c-b")

- **Copy picture and Copy numbers** in the chart's head on Analyse. Copy picture puts the chart as drawn on the
  clipboard as a PNG at twice the screen's size, its name, the table and its rows written over it on the chart's own
  background, to paste into Word, an email or a slide (`chartPicture`, ECharts' own drawing). Copy numbers puts the
  report's numbers table on the clipboard, tab separated for Excel (`numbersText`, `panels/analyse.ts`): a row a place,
  a column a series with its unit, a total column for a stack, a total row for the series that add up (a quality's
  cell left empty), the rows under each; values full, not rounded as the screen writes them, so Excel adds them up
  exactly. A scatter gives its points drawn, a row each: the row, its two fields and the word it's coloured by. A copy
  the clipboard doesn't answer within 5 s says so (`the clipboard didn't answer: click in the window and try again`)
  rather than leaving the button silent.
- **Reports** down Analyse's left, under Checks: + Report writes the table's report (3c-a) beside the project and opens
  it in the browser; the five newest are listed by when they were written (`2026-12-04 13:10`), each opening its page,
  the rest said to be in the reports folder. Before the project is saved, the list says to save it first. Tauri
  `write_table_report`, `table_reports`; `open_workflow_report` became `open_report`, opening a workflow's or a
  table's, still only a page in the project's reports folder.
- **A report is listed with its own** (`report::reports_named`): only a file whose name is the table's (or workflow's)
  name as written, ` table report ` for a table, then a date. A workflow named as a table no longer lists the table's
  reports, nor `Base` a `Base 50m` workflow's, and a name with a character a file can't hold (`Toe/crest`) is found as
  it was written (`Toe_crest`); before, the Workflow panel listed by the name as typed.
- Tests: the engine (1) lists a table's reports newest first and never a workflow's, another table's whose name begins
  the same, a file not dated or not a page, and finds `Toe/crest`'s. The app (4): a stack's numbers with its total
  column and row, values full; a quality side by side with no total column and its total row cell empty, none when
  nothing adds up; a line's rows its first field's and a scatter's points with and without colour; reports listed by
  when.
- Desk (`--analyse`, on a fresh copy of the demo pit, after 3b's steps): + Report wrote `Reserves Base table report
  2026-12-04 0956`, opened it and listed it first as `2026-12-04 09:56`; opening the `.zdp` from Open was refused; the
  picture Copy picture makes was 2752 × 700, twice the 1376 × 320 chart with its name over it. The clipboard itself
  wasn't checked: the check runs with no one at the machine, the window loses the front within seconds, and the page's
  clipboard (permission granted) then waits with no answer. Each copy said so after 5 s as built. Tim to try both by
  hand.

## Known limits

- A table with a reserves dataflow takes no CSV of its own and no rows typed in: its rows are its run's. A CSV is read
  through a mapping from a table of its own (0099), as before.
- Solids added to a table already made are its first solids only; more come by Take in again.
- Opening a project converts a table's setup without logging a run; it is kept when the project is saved.
- Not checked on PIT B: no project with a PIT B reserves table is in the golden data.
- A histogram bin's or a line step's words are an inclusive range (`ash: 15-20`): a row exactly on a bin's upper edge
  is counted in the next bin but also picked by this bin's words. The filter syntax has no half-open range;
  `chart_mark_rows` gives a mark's rows exactly, and clicking through uses it.
- Bars go along a level or column of words, as the Grid groups: a strip column a CSV gave as numbers is refused until
  it's a column of words.
- A stacked bar of a quality is left to the app to draw side by side (`adds_up` false); the engine adds up each part
  alone either way.
- One template so far, Reserves. Its blocks question offers design layers only; blocks picked on Design come in by New
  table from these blocks first.
- Analyse shows the first 200 rows under a mark; Select its solids picks every one's solids.
- A view keeps the grid's filter, grouping, fields and sort; which groups were open, the Breakdown and Balance are not
  kept. A chart being set and not saved is kept while the app is open, not with the project.
- The Analyse desk check ran on the demo only; on PIT B and the large mine the engine's charts were timed in 3a, not
  the tab.
- A check against another table names it as it was when the check was saved, until saved again; found by id, it reads
  as named now, but deleted it says the old name.
- Every block balances reads a block column's rows by the run's case and levels: a table whose levels were changed
  after its run may not find them. It was timed on the demo only; the large mine and PIT B have no run to balance.
- A table read from solids with no levels lists a check's rows without their solids.
- The template's starter check is tested in the app's tests and not desk-checked through the dialog. The 4b desk
  check ran on the demo only; the Tables list works every table's checks out each time it is drawn, timed on the
  large mine in 4a (22 ms a table).
- Ready for a schedule knows a quality by its unit (% or per kg) or an approximate rule: a quality in another unit, or
  none, isn't asked about. Coal and waste are found by name and unit only; a table that names them otherwise says
  they're missing until renamed. PIT B and the large mine were asked only as tables read from solids (no levels, no
  Interrogate); no golden project holds a PIT B reserves table.
- Show them opens the Grid on the first node named twice only; rows with no name have no button (the line lists them
  by row). The table's levels can't be set while two rows share a name (`table.levels` refuses), so such a table is
  put right on the Grid or at its input first. The 5b desk check ran on the demo only; the Tables list works each
  table's four lines out every time it is drawn, timed on the large mine in 5a (48 ms a table).
- A table's report draws past eight series in Analyse's eight colours again, as the screen does (the large mine's 20
  seams); it isn't a picture of the screen (Copy picture, 3c-b, is).
- Copy picture and Copy numbers weren't checked on the clipboard by the desk check, only the picture and the numbers
  they make: the clipboard takes nothing from a window out of focus, and the check ran with no one at the machine.
  Copy picture is the chart as drawn, light or dark as the app is. Analyse lists a table's five newest reports; the
  rest are in the reports folder. A report written before a table was renamed is listed under its old name only.
