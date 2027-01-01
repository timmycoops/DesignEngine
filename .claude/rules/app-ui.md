---
paths:
  - "app/src/**"
---

# Interface

## The three sides: the map of places (decisions 0108, 0123)

The app is three sides, Design, Tables and Schedule (0123 added Schedule), Design and Tables joined by the Objects table
and a prepared input (the Build Plan's "Two sides plan"), Schedule playing the schedule in Design's own view. This is
where things live. Workstreams 2 to 4 of 0108 brought it in; 0076's docks below hold for
Design. A plan names where its feature goes on this map; a feature that needs a new place
changes the map here first, in its own decision.

- **The start page** (0147, `workspace/StartPage.tsx`): over the whole window but its foot when the app opens with no project. The
  projects opened or saved on this machine (`workspace/recents.ts`, kept by path in the machine's storage, never in a project;
  Open recent in the project menu reads the same list), New, Open and an older folder. Gone once a project opens, a new one is
  started or a tool is asked for; never on the app's own checks but `--first-minute`. A new way in goes on it.
- **The frame, on every side** (0144, `workspace/Frame.tsx`): two bars of 40 px. The first: the project menu (New, Open, Open
  recent, Save as, Import, Export, Licence, View controls), Save, Undo and Redo, the Design · Tables · Schedule switch, the side's groups
  (`FrameGroups`), how things stand and **Run** (`FrameRight`, `FrameRun`: the one place to run), Find a command. The second:
  one row of the group's tools (`FrameTools`). What's in front on a side puts its parts in with `FrameTop`; `inline` draws
  the same two bars where it stands, in a window of its own or a dock. What a run said goes in the foot (`FrameSaid`), cut to a
  line, the whole of it on a click. Nothing adds a third bar.
- **Design:** five groups (Strings, Walls, Surfaces, Solids, Geology), each tool in one group, with
  Move, Rotate, Mirror and Delete at the end of every row. On the left, the layers, face designs, seam models and
  workflows. In the middle, the view, its view bar, what tools work on at its foot, and documents opened over it (Face
  design, a workflow). On the right, the one tool slot, chosen by the ribbon with no tool list of its own. Under the view, the
  Objects table and the Run log.
- **Properties is a card over the top right of the view while something's picked** (0148, `workspace/propertiesCard.ts`,
  `PropertiesCard.tsx`): the view never changes size for it. Fold, or a tool opening, leaves a tag with the pick's name; Dock keeps
  it at the side, where a tool takes its place and gives it back. The card, the docked panel and the Schedule side's are one
  `PickedProperties`: the volume first, a line of checks, and the rest in folds (`Fold`), kept from pick to pick.
- **Tables:** one panel filling the window (`TablesSidePanel`, `tables` in `PANELS`), itself a dock
  of tabs (0117, decision 4: a nested `DockviewReact`, ids in `panels/tableTabs.ts`). The Tables tab (fixed, no close)
  holds the front screen, the library and the schedule; a table opened is a tab of its own (`table:<id>`), opened again
  its tab (no strip of tabs with only one open), each with its own view, parameters, filter and step (per table in `tablesSide.ts`: `tableViewOf`, `paramOf`;
  pass the table to `setTableView`, `showParam` and `openSettings` from inside a tab). Tabs drag side by side; the
  layout is display state kept with the project (`table_tabs`/`set_table_tabs`, written a moment after it changes,
  read again when another project opens), and goes with the pop-out. Follow the pick across tables: `pickNode` and
  `sameNodeIn`, by level names and values. The Tables tab opens on its
  front screen (0117, decision 3: `TablesHome`, `section: 'home'` in `workspace/tablesSide.ts`): every table, a row
  each (the engine's `tables_list`: levels, rows, what it's made from, last run, Schedule), + New table (`table.new`,
  opened with its name ready to type over) at the top, Library at the right. The library
  is a page of its own (`libraryRows`: the dataflows and parameter tables no table owns, the scripts, the library
  file's items, + New script); the Objects table is on Design, not here.
  A table open is the whole screen (0121, `ReservesTablePanel.tsx`): its parts in the frame while its tab is in front (Home, Set up, Analyse and Share, `TABLE_GROUPS`; Up to date or Out of date, Ready for a schedule, Run with its ▾;
  on the row ‹ All tables and its name, renamed in place; what it has, each opening its sheet, on Set up), then the table. How it looks is display state per table in
  `panels/tableLook.ts` (the view, leaves or children across, the total column, the pick, folders, the sort and hidden
  fields, the open sheet and its width), saved with `table_tabs`, never a revision. The views: Breakdown (the default:
  the tree of nodes on the left, fields down in their folders, the pick's leaves or children across, the total last),
  Grid (a leaf a row, `TableGridView.tsx`), Balance, and from Analyse the Pivot table (`PivotView.tsx` over the
  engine's `table_pivot`, every cell by the field's own rule; `panels/pivotTable.ts`) and Chart (`AnalyseView.tsx`'s
  `AnalyseChart`, ECharts from `echarts/core` through `panels/analyse.ts`), both beside the tree, the pick setting what
  goes in. Everything else is a sheet docked on the right (`TableSheets.tsx`, one at a time, its edge dragged), never a
  dialog in front of the table: Levels, Fields, Parameters, Dataflow, What it makes (a plant's, `PlantSheet.tsx`, 0135, opened from
  its step on Dataflow), Inputs (set-up, decision 7), Checks (a check's
  rows open under it), Ready for a schedule, Saved views, Ranges (`RangesView.tsx`, 0113, through `panels/ranges.ts`), Measures (`MeasuresSheet.tsx`, 0156),
  Compare with… and Report. A sheet asks the table to show something through `askGrid` (a saved view, a range's Show
  or Isolate), which brings Home forward. Right-click works on everything the table shows (decision 8): one
  `RightClickMenu` from the kit an area, the target read from `data-node`, `data-col`, `data-folder` and the like. Run
  (`panels/tableRun.ts`, the engine's `table_run_steps` a step at a time, one undo) is kept in `panels/tableRuns.ts` by
  the revisions its records read and wrote; while the table is at that revision the foot says what
  changed, each number shows its difference (`panels/runDiff.ts`, the earlier revision read through
  `reserves_breakdown`'s `revision`), Changed only narrows, and Put it back undoes it. In the table's place only a step
  at a time (`setTableView('recipe')`; `'table'` is the table itself). Use a template…, Take in again…, Copy table…,
  Save to library… and Add from library… are forms under the frame (`TableForms`);
  a template (0158) is saved, put on with its fields matched, and brought up to date there, never beside the table's own parameters.
  Use a template… is the one way to build a table from one (0160): Reserves and the library's own in one list (`ReservesTemplate.tsx`,
  `SiteTemplate.tsx`), their shared questions in `templateParts.tsx`.
  The app's own templates (0161) are in every library list, library file or not: read them with `useLibrary`; `useLibraryFile` is for saving into the file or naming it.
  A calendars or downtime table opens as its rows alone (0147, `PlainTable.tsx`; the engine's `plain_table` says which are), in the
  grids Schedule edits them in (`Calendars.tsx`, `SetupGrid.tsx`), with none of a reserves table's buttons; All table tools
  opens the full page. A table that needs only its rows edited goes the same way.
  The side also shows a library item, and the Parameters editor for one the Library lists.
  Parameters (0157) lists the table's parameters in their folders beside the one open: `ParameterEditor.tsx`, a row a range
  (`ParameterRange.tsx`) and its own columns across, the same page wherever a parameter opens; Split… is `ParameterSplit.tsx`, + New parameter `ParameterNew.tsx`. Each section is an item in `PANELS`
  (`dock: 'item'`), so Find a command and `showPanel` open it there; `params` and `results` stay items, opening in the
  table open. What's open, the table's view and the table the top row runs live in `tablesSide.ts`; an object a table
  owns opens there through `openObject`, never in the Library. The library file is the machine's (`libraryFile.ts`). The 3D view only on demand: Show in 3D on the case's picked block. The
  picked unit opens under its row in the units table (0107).
- **Schedule** (0123): one panel filling the window (`ScheduleSidePanel`, `schedule` in `PANELS`, `side: 'schedule'`).
  Its parts are in the frame (0144; `ScheduleFrame`, `SCHEDULE_GROUPS` and `SCHEDULE_TABS` in `workspace/scheduleSide.ts`):
  four groups along the first bar, Set up (Scenario, Processes, Equipment, Rates, Dependencies, Groups), Haulage (Dumps,
  Hauls, Trucks), Results (Play, Output, Costs, Blend) and Decide (Cases, Reports), each opening its page last shown
  (`partOfGroup`) and saying how many are to fix on its pages (`groupMark`). The open group's pages are at the left of the
  row, each marked from the check (`tabMark`: a tick, how many to fix, a note; Output when the run is done), then the open
  page's own tools, put there by the page through a portal (`ribbonAt`; Play's by the timeline, `schedule-ribbon-play`).
  A new page goes in one of the four groups. At the first bar's right, whether the run is up to date, the check and Run
  (`rightAt`), on every page. What the page said is in the foot (`saidAt`, the side's own `schedule-side-said` beside it,
  the newest of the two shown). New, Copy, Rename and Delete are on the Scenario page (`ScenariosGroup`, there with no
  scenario open, its forms shown under the tree's head) and on a right-click on the tree from any page.
  Processes, Rates, Dependencies, Groups and Reporting's Periods and Fields
  their own groups on their pages (0132, P2 and P3; each page `PageSplit`, its table and a side card for the row picked,
  under it when the page is narrow, the groups portalled into `schedule-page-buttons`), Units and Path on Equipment, Show
  (Periods, Fields or Report) on Reports, with Reports, Make, Preview and Periods on its Report sheet (`ReportSheet.tsx`, 0138: the page in a
  frame with no script, the workbook as the engine's cells; no figure worked out in the app; with Pit pictures ticked, where they're
  taken from, kept with the report in words: `pictureView.ts`), the Input group on a shared input's page (`InputPage`: the deposit, a
  calendars, downtime or parameter table, the surface; the crumb Inputs, no tab lit, the scenarios reading it beside it),
  the output's views on Output (Summary, Lines, By leaf; 0149); no part holds buttons in its card's head.
  Each part is a page of its own filling the side (`ScheduleSetup` in `schedule-page`), no dock. The view shows only where
  the pit matters (0132, decision 4): on Equipment above the path, on Play filling the page with the timeline under it
  and the reports beside it, and beside a part's page while a row or unit is shown on the pit (a unit's rate row's Show, a dependency rule's Show), and always
  beside the dependencies' Lines. The
  timeline stays mounted while the run is ready, hidden off Play, so the date carries across pages.
  **Dependencies** (0134) has three sheets, Lines, Table and Release logic. Lines (`DependencyPad.tsx`) is text in the
  path pad's own editor, a page a set, Between pits, and Names (`NamesPage.tsx`, its text `namesText.ts`, the stacks drawn
  by `NameStacks.tsx`; a name's colour is `nameLook.ts`'s, the same on its line, in the stacks and on the pit, red kept for
  what wants a name); what the pads share of keeping text and table together is
  `padText.ts` (`usePadText`), and a fix to one's saving, following or asking goes there.
  **Dumps** (0139, DH2; `ScheduleDumps.tsx`, its sums, words and table rows `dumpSums.ts`, pure and tested) has three sheets
  (`workspace/dumpsSheet.ts`, kept so a check line or Settings can open one): Result, Where waste goes, Releases. BCM in the ground
  and m³ in a dump are never added together or drawn on one axis. `useDumps` reads the page only while it's shown; the tab's `old`
  comes from the run's own mark. Where a digger could tip is asked of the engine at an hour of the run, and every dump it couldn't use has
  its reason. In Play a dump block isn't there until its first load, then rises (`viewport/risingDumps.ts`, its curve `riseOf` in
  `playMotion.ts`): a stretch of it at a time is on the GPU, stepped from the view's own frame, so the clock, the slider and a
  report's picture all move it; a snap, a click or a box passes over one not begun (`tipped` beside `now`).
  **Hauls** (0139, DH4; `ScheduleHauls.tsx`, its sums, words and table rows `haulSums.ts`, pure and tested) has three sheets
  (`workspace/haulsSheet.ts`): Result, Roads, Truck speeds. The way a load went is asked of the engine at an hour of the run, refused once
  the run is old, and drawn with `Viewport.showRoute`; the pit opens beside the page while it is (`onPit`), and the way comes off as the
  page, the sheet or the run goes. A fleet's fixed minutes and site factor are typed here only, though they're columns of the Trucks
  table: write them with `setFleet`, on every row of the fleet.
  **Trucks** (0136, TH2; `ScheduleTrucks.tsx`, its sums, words and table rows `truckSums.ts`, pure and tested, drawn with
  Blend's parts): the limit's switch and Result, Fleets or Cycle times on the ribbon (`trucksSheet.ts`, so Settings and a
  check line open one). `useTrucks` is held by the panel, so its tab says `old` from any page; Run stays on it. No limit is
  worked out once a run and the steady numbers once a setup (`Kept`), beside the app; found again by themselves only while
  quick. Try a fleet (TH3) is `TrucksTry.tsx`; `kept.ts` holds what a page works out beside the app. Compare's truck rows are
  `compareSums.ts`'s, read by `schedule_trucks_total`. Nothing is drawn as current while the run is old. Any demo gives 7 to 8 trucks a waste digger (Tim, 28 December).
  **Cases** (0137, CL2; `ScheduleCases.tsx`, its words, sums and table rows `caseSums.ts`, pure and tested) has the sheets Levers,
  Cases and Compare (`workspace/casesSheet.ts`). `useCases` is held by the panel, so the tab's mark is right from any page. Nothing runs until
  Run cases. A number is picked in `CaseNumber.tsx`: a cell that shows one of the setup's carries `numberCell(part, row, column, table)`, and
  `NumberMenu` round the page's card gives it the right-click; a new page of numbers marks its cells so. `NUMBER_COLUMNS` is the
  engine's `PICKED`, held to it by `--cases`. What a change does is said by the engine, never worked out here.
  "Use another…" in + Change (CL5) lists the engine's swaps (`schedule_case_swaps`); the page never works out what could be used.
  Product and its worth (CL4) are measures only where `measuresFor` says; a blend's cell is marked with `saidCell`, which finds the row that says the number.
  **Compare** (CL3; `CompareCases.tsx`, its sums in `caseSums.ts`) is its third sheet and sits beside the view: the run is let go
  (`letGo` in `ScheduleSide`) and the blocks painted with `showReach`'s `paint`, put back as it's left. **Play it** sets `played` in
  `casesSheet.ts`: only Play plays the case (`playedCase`), every read of the run there takes the case's name as its last argument,
  and the tabs and tree keep the scenario's own results (`ownResults`). A new read of the run on Play must pass the case too, or it
  would show the scenario's. `--compare <project.zdp>` drives all three on a made-up project with solids.
  **Blend** (0135; `ScheduleBlend.tsx`, its sums and rules `blendSums.ts`, pure and tested, what its parts share
  `blendKit.tsx`) has eight sheets, Result, Flow, Compare, Products, Prices, Feed, Plant and Stockpiles (`workspace/blendSheet.ts`); the campaign plan
  and the Plant sheet are `BlendPlan.tsx`, shown only where the scenario has a Plant, the ideal always pale beside the plan;
  on a table with a plant (`BlendView.plant`, PL4) the ideal reads as the perfect cut and the plant's best stands between: `answersOf`,
  `madeAt`, `coalAt` and `leadView` in `blendSums.ts` say which answers there are and which counts, never the page itself;
  its hours, piles, trains and mass balance and the Stockpiles sheet are `BlendRun.tsx`, their sums `runSums.ts` (pure and
  tested), shown only with a feed rate; Flow and Compare are `BlendFlow.tsx` and `BlendCompare.tsx`, their sums `flowSums.ts`
  and `compareSums.ts` (pure and tested), and Compare says whatever sets two scenarios apart besides their digging; what the plan is worth and the Prices sheet are
  `BlendPrices.tsx`, their sums and the Prices table's rows `priceSums.ts` (pure and tested), money shown only where `BlendView.valued`;
  trying five prices is `BlendTry.tsx` and `trySums.ts`, which writes nothing and keeps what came back for the session, saying when its inputs have changed;
  Washability is a shared input with a page of its own. `useBlend` is held by
  the open scenario's page, not the tab, so a run or an edit from any page is blended with it in one undo; `blendNext`
  alone says when, and an undo must never set it off.
  Down the left the tree (0130, S2, slimmed by 0132; `ScenarioTree`, read from the engine's `schedule_tree`):
  **Scenarios**, then the **Inputs**, shared (Deposit, Dumps, Calendars, Downtime, Parameters, Surfaces, Washability), each with
  how many scenarios read it; a scenario picked keeps the tab open, an input picked opens its own page (no tab lit).
  Equipment (Paths opens its Across units, 0132 decision 8): its units by class down the page's left, the unit's Path,
  Processes and Specifications tabs beside them (0131, decision 11; `UnitCard`), the Path
  tab its path as text, the pad (0133, PP3; `PathPad.tsx`, its CodeMirror editor `pathEditor.ts`, the text to the Paths
  table's rows and back `pathText.ts`, pure and tested), the table it's stored in a click away (`PathTable` in
  `SchedulePath.tsx`, `panels/pathLines.ts`), typed in like a spreadsheet, every column on screen; beside the text its
  tasks in order with the dates they were dug (`PathTasks.tsx`), or the scenario's own sorts and groups
  (`PathOptions.tsx`; 0133, PP4); both under the pit bar
  that colours the solids by units, lines, order or a grouping's groups with the route drawn (0131, S6c; `SchedulePit.tsx`,
  `panels/pitPaint.ts`, the view's `showReach` paint and `showRoute`; a colour a line as in the table, strips, blocks and
  lines named over the view by `PitLabels`), Named ranges under the units, What the paths cover as bars under the table
  (`CoverBars`; Equipment screen plan: the equipment takes the larger share and the view goes to plan, its camera put
  back on leaving), Edit on the pit, Line from pick and Put in group in the Path
  group (New line and Line from pick go to the pad while it's shown, by its `PathPadHandle`), Across units in the Units group; a calendar or downtime is edited through a scenario that reads
  it, the deposit and parameter tables open on Tables. New and Copy open their forms under the Scenarios head, Copy's form swapping any
  input on the way (`schedule.copy`); right-click a scenario for its settings, Run, Copy…, Rename (its own tables and
  results follow it) and Delete (with its own tables). The app says scenario; the engine keeps `schedule`. The view is
  lent by Design's view panel while a page shows it (`viewport/viewHome.ts`: `lendView`, `returnView`; never a second
  canvas), the run playing on its table's solids (`viewport/schedulePlay.ts`, nothing written on a solid, put back on
  leaving); the timeline (`Timeline`: back and on a period, the date dragged, the units; Space tapped plays, ← → step;
  play, the look, pins, Follow and the speed on the ribbon). The schedule picked, and the part shown, live in `workspace/scheduleSide.ts`; `openSchedule(id)` opens it from anywhere, and a
  schedule asked for on Tables (`openItem('schedule', …)`) opens here. The side in front is `workspace/sideNow.ts`.
  One set of design objects: what the side shows is the project's layers, never a copy. SS5: the left is Scenarios |
  Layers, Layers the one tree shown only (`LayersPanel showOnly`: ticks, hide, opacity, colour, filters, zoom, pick; new,
  rename, delete, recolour and the drawn-on layer stay on Design); the stage has the view bar without Draw string
  (`ViewBar drawing={false}`); what's picked shows its Properties shown only (`PickedProperties showOnly`), a schedule's
  block its card with Properties folded under it, and **Edit in Design** goes there with the pick and the camera kept.
  Nothing is edited on this side.
- **The pit as a schedule plays** (0123, SS6; `panels/ScheduleGround.tsx`, `viewport/minedOut.ts`): Show's Mined-out and
  Outlines are live views, never objects or layers; Make saves them through `schedule.surface_at` and
  `schedule.period_polygons`. The ground is one grid with every drop and when on the GPU, a frame only setting the time:
  work nothing out as the date moves. It isn't in the engine's snap index, so whatever takes a ray (`snap`, `snapNear`,
  `snapDown`, `objectAt`) asks `viewport.groundHit` too, and the shell is told what's dug (`playDug`, `playOver`) and
  the hour with each ask. The shader (`minedOut.ts`) and a ray (`groundMath.ts`) find a node's height the same way:
  change them together.
- **Panels out of sight wait** (0133, PP1; `workspace/WhileShown.tsx`): Design's panels, the Tables side's tabs and the
  Schedule side's tree and page follow the project only while their side is in front (`OnDesign`, `OnTables`,
  `WhileShown`), then read it once when next shown. Work that must go on out of sight (the view lent, the run readied,
  the dock keeping its tabs) sits outside them.
- **Both at once, by the pop-out** (0109): the switch reads Design · Tables, with no Both (taken out on Tim's word, 28
  Nov). To see the table work and the design together, the Tables side pops out into a window of its own, from the
  ribbon's button beside the switch or its list's head (dockview's pop-out into an app window the shell makes,
  `on_new_window`); the main window stays on Design with the case and Run in its frame, and a block picked on the
  case's map is picked in the view. Brought back by either button or Tables on the switch, it's on Tables in the main
  window; closed by its X, Design stays. A menu, list or tip opens in the window it's used in (`PortalRoot`, or the
  kit list's own box's page), so a new one drawn into a portal must do the same; keys there reach the app's shortcuts.
- **One home each:**
  - What a tool works on (Picked, Its layer, On show): the foot of the view (`WorksOnBar`, `panels/worksOn.ts`); Cut
    solids and Interrogate read it, and say what it takes where their own choice was. A new tool that takes solids
    reads it too.
  - Running a case: Run in the frame (0144), on the table in front (no picker: the tab is the table, 0117).
  - Making a reserves table from solids: Use a template… in a table's Set up group, Reserves (`ReservesTemplate.tsx`, 0117
    workstream 2c: Make a table's questions of 0116 asked of the table open, steps added, one undo). Design's Solids row
    has New table from these blocks (works-on): a new table with them as its first input, opened with its Inputs sheet
    beside it.
  - Editing a settings table: Parameters. Elsewhere it's shown and links there.
  - A workflow: one document.
  - Shaping design outputs for a dataflow: a prepared input, under Inputs.
  - The Objects table: under the view on Design; read by Inputs on Tables.
  - A table's levels and fields: Levels… and Fields… on the table's bar on Tables (an imported or reserves table), a
    header's right-click opening Fields at that field (`LevelsDialog`, `FieldsDialog`, decision 0111, 1b); what opening
    converted said in its own message (`OpeningChanged`), never in Geology links.
  - Design scenarios: layers and workflow cases on Design. A case on Tables names the input it reads.
- **The look:** light by default, dark as a setting saved on the machine (View controls, Look). Panels take their
  colours from the tokens in `app.css` (`:root` light, `.dark` dark); the view's colours are read from `view` in
  `viewport/look.ts` when drawn, never from a constant. A part that draws differently in each look reads `useLook`.
  Words in a token's colour read at 4.5 to 1 on the page and on a 15 % tint of themselves, in both looks
  (`tests/look.test.mjs`). Every chart starts with `CHART_LOOK` (`design-system/chartParts.ts`), so its tips follow.
- **Cards, page heads, key figures and charts are shared** (0146): the kit's `Card`, `PageHead` and `Figure`; `useChart`, `inkAt` and
  the axes, `room` and `tipAt` from `design-system/chart` (from `chartParts` where a sum makes the chart, or a test reads it). A page's
  boxes are one deep: no box round the page, no card in a card, a column beside the page told by a line. `tests/look.test.mjs` fails a
  page that makes its own.
- **A results page opens with its answer** (0149): a `text-base` sentence made by a function in the page's own sums file, with its
  hand sums in `tests/`; then key figures, the chart, the table. What it lacks comes after, warnings before. Amounts in it are
  `bigWords` or `kt`. How a part is read goes in its card's `tip`, never along its head. A setup page does the same: whether it can
  run, what its rows come to, and what's never read. A process or a quantity is called what the model calls it, never coal or waste
  where the model hasn't said so. A unit's processes and rates are set on the unit; there is no Rates page. A number on a page of the setup carries
  `numberCell`, and that's all it needs for a formula (0155, `CellFormula.tsx`): typing `=` in it opens the one card, and a right-click has it. A wide
  setup table shows only the columns with something in them, and the picked row's card the rest (`emptyColumns`, `RowSettings`).
- **Words come in four sizes** (0145): `text-xs` 12 px, `text-sm` 13, `text-base` 15 for a page's title and lead, `text-lg` 18 for a
  figure that stands alone; a chart's words 12. No other size works, and `tests/look.test.mjs` fails one typed in.
- **A date, a unit and an amount are written by `panels/format.ts`**, never by hand (0145): `dayWords` 31 May 2027, `timeWords`
  31 May 2027 20:00, `periodWords` May 2027, `spanWords`, `doneWords` for this machine's clock, `unitName` m³ and BCM, `kt`,
  `dollars`, and `datesSaid` for a sentence of the engine's. What's typed or kept in a table stays 2027-05-31. An `m3` is never
  called BCM unless the page knows it's in the ground.
- **A count and its word:** `numbered` in `panels/format.ts` (1 unit, 2 units), never a plural typed by hand.
- **A row never wraps, scrolls or cuts a tool off:** `FoldingRow` (`workspace/Frame.tsx`) folds the groups with no room
  (`RibbonGroup`) into More, from the first that doesn't fit on. `--ready` walks a table's groups at two widths, `--schedule` every part.

House rules:

1. **Features add to places, not new places.** No new dock tab, band or inner tab strip without a change to the map.
2. **One works-on.** Tools read it from the foot of the view; none draws its own.
3. **Sketch the whole side, then plan.** A plan that changes a screen starts with a picture of the whole side with
   the change in it.
4. **Used before it's built on.** A screen gets no follow-up plan until Tim has used it by hand, on PIT B or the demo.
5. **One UI plan open per side.**

## Today's docks (0076, until 0108 moves them)

Moved from CLAUDE.md. Decisions: 0026 (one layer tree), 0043 (colour by RL), 0076 (docks), 0080 (clicks, Esc,
shortcuts), 0087 (layers only), 0089 (lists in the app's look), 0091 (in place or as new), 0092 (tools ask in turn).

The shell is docks round the view (`docs/decisions/0076-docks-and-workflow-tabs.md`, the Build Plan's "UI improvements
plan" tab): the layer tree on the left, a row a layer saying what's on it by kind and never a row an object (a table's own layer marked as that table's, 0110), what isn't
drawn (face designs, workflows, parameter tables, dataflows, reserves tables) found in its own tab's list with Rename and
Delete there, an object hidden or shown from the view's right-click in Select, and found by name in the Objects table
(`docs/decisions/0087-layers-only.md`); on the right one tool slot, a tool at a time, in the place of Properties where it's docked (`dock: 'inspector'`, 0148;
a tool asked for closes the one before it, and its tab is named for the tool, decision 0108),
one results dock under the view (the Run log, and Tables: the Objects table, or any table picked at its head;
Face design and the workflow, its canvas beside its steps, open over the view as documents, `dock: 'document'`; the Dataflow and Setup tabs are gone into the Reserves case tab, 0105 workstream 7, and a
saved layout's copy closes as it opens, `RETIRED`; so do the Reserves case and Parameters tabs, items of the Tables side's list since 0108). The case view (0105), Cases on the Tables side, edits settings through the same unsaved edits
(`drafts`) as the Parameters tab, which lays another tab's edits on its grid (`withTable`); a tab that edits a parameter
table goes through `setDraft`, never a store of its own. Its layout is 0106's: one header line (+ for New case, Copy case and Add a dataflow,
the case's dataflows as a chain with Setup; the cases are the list's and Run the top row's, 0108, the open case's figures and the balance), the flow across the width
as the step list, then the step, the units table and the block map side by side to the foot of the dock (folding under
each other under 1,400 and 1,000 px, by the tab's own width); each part said once, help in tips, not lines. Run (the top row's `CaseRun`) lists the case's dataflows (`case_state`) and runs them by
`reserves.run` and `table.run_dataflow`, as Python's `run_case` does, each its own undo; a row dataflow opens in the same tab from the chain. Its cases (`CasesBar`) make New case (its blocks taken in, copied or moved onto the case's own layer and their coal interrogated, `table.take_in`, 0110; Copy case of such a case copies its solids in again), Copy case and Add a dataflow
from existing commands, each its own undo, and its Setup (`CaseSetup`) is the old Setup tab fixed to the case open, its own view in place of the working area with Done (0107): it has no Run, a change putting the case out of date for Run to run. Tables holds every table, picked from its Table list: Objects, then each reserves table, one grid
for both (`docs/decisions/0099-tables-and-scripts.md`). A new panel names its dock in `PANELS` (`app/src/workspace/Workspace.tsx`) and opens
through `showPanel`; it never adds a column or a row of its own, and the view keeps its room. The view has no tab strip,
and its own tools (Select, Draw, Measure, Snap, 3D or Plan, perspective or orthographic (P), the zooms, the field of view, Section and its step and fill)
are on the view bar over it (`app/src/panels/ViewBar.tsx`): a new view tool goes there, through `ViewTools`, never on the
toolbar, and nothing drawn over the view may sit behind the bar. A turn or wheel zoom works about `StringLayer.pivot`: a string near the cursor or the surface under it, whichever is nearer the camera (a string within 1 m of the surface wins); over nothing, the nearest thing on screen by a fan of rays (`snap_rays`, `viewport/pivot.ts`), else the last pivot while it's in view, else the view's centre; and the view holds drawing while that pick comes back (`docs/decisions/0044-camera-feel.md`). A pan in perspective picks the same way and pans at that point's depth, so the point grabbed stays under the cursor. Orthographic 3D draws with a camera that copies the 3D one after every move (`Viewport.rig`, `syncCamera`): moves work on the rig, and code that needs a pixel the same size everywhere asks `noPerspective`, not `flatView` (plan or section). Which button turns, pans or boxes, and the view's six keys (hold to turn Z, hold to pan Space, F, E, T, P), are View controls (`viewport/viewControls.ts`, Spry's layout or ours, saved on this machine): read keys through `isViewKey`, never a letter written in, and a new shortcut must not take a view key. Only what's on show is indexed for snapping, after every change, a big surface in pieces across the cores, and the status bar says so while it's getting ready. Strings, polygons and roads are hidden behind the solids and surfaces in front of them by default (`Viewport.stringLines`, a hair nearer than they are), with Over everything in the field-of-view menu; a click doesn't pick a string it can't see. The view's own aids (the picked string, handles, the string being drawn, the section guide) stay over everything. Licence (decision 0098) is a tool on the Project row, its panel saying who the copy is licensed to, its modules and dates and the machine's code; without a licence the app is the Viewer and a command outside the licence is refused naming its module, and the status bar says when a licence is ending, in grace or missing. Measure (M) reads the distance, RL difference, grade and
bearing between clicks from the points' world coordinates, and makes nothing
(`docs/decisions/0079-project-ramps-by-hand-and-measure.md`). In the view, left clicks add points and a right click
finishes (a right drag pans); Esc takes back one thing a press, nearest first, from a tool panel's box too, and says
what it did; Delete deletes what's selected in one undo (a vertex only under the cursor on the selected string); a
tool's shortcut may be two letters typed in turn (NS, a new string), never starting with a key that's a
shortcut on its own (`docs/decisions/0080-right-click-esc-and-two-letter-shortcuts.md`). A panel never says its name under its tab: its head is
one line of what it does (`PanelHead`), and its first control is within 40 px of the tab. Every tool is listed once in
`app/src/tools.ts`, in its stage, with its name, what it does, and the panel it opens or the action App carries out;
the toolbar, its menus, the Panels menu and the workflow canvas are drawn from the list, so a new tool is added there
(and its action to App's table), never as a button of its own. The frame (`app/src/workspace/Ribbon.tsx`, decisions 0108, 0144)
has along its first bar the project menu (`PROJECT_MENU`), the Design · Tables · Schedule switch (`showSide` in the workspace,
the side remembered a project; Tables and Schedule each a group of their own filling the window, `sideGroup`), and on Design a tab a group (Strings · Walls · Surfaces · Solids · Geology) over the row of that
group's tools, named in words, with `EDIT_ROW` (Move, Rotate, Mirror, Delete) at its end. The rows are `ROWS` in the
tool list, a row too long folds into More, the tool in use is lit, and switching group changes the row only. A tool is
on one row; a new tool goes on its group's row there. A panel names its side in `PANELS` (`side`: `tables` or
`schedule`, or Design by default): asking for one on the other side switches side. Find a command (Ctrl+K, `FindCommand.tsx`) searches
the list by whole words, so a tool's name and its line are what it's found by: write them in the words a planner would
type. Properties shows only: an object's name, look, attributes, measures and history. A command on an object is a tool
in a panel on the kit, never a row in Properties (the string tools are the Strings panel, which works on every string
picked as one run, `docs/decisions/0078-strings-as-one-run.md`). All seven workstreams of 0076
are built.

The UI plan (the Build Plan's "UI plan" tab) keeps the app one way of working as it grows. A tool panel is made from the
kit in `app/src/design-system/kit/`: `ToolPanel` (what it does in one line that fits the 400 px dock, with more in a tip, its sections, one button at the
foot named for what it does, Ctrl+Enter), `PanelHead` for a panel that isn't a tool, `NumberInput` with its unit, `NumberOrBlank` for a number that may be left blank, `TargetInput` for an RL, grid or surface, `Choice` (in `columns` where its options don't fit one row), `Select` (its choices in the app's own list, never the system's, `docs/decisions/0089-lists-in-the-apps-look.md`), `FilterInput`, `Field`, the badges,
`RunResult`, and `ToolButton` for a button on a bar of tools. A tool that changes objects sets `result` on its `ToolAction` (`useResultAs`) and adds
`resultParams` to what it runs: the panel then shows the one Result control, In place or As new on a layer
(`docs/decisions/0091-in-place-or-as-new.md`); a tool that makes something doesn't. A tool that takes inputs asks for them in
turn (`useAsking` and `AskSteps`, `docs/decisions/0092-tools-ask-in-turn.md`): what to work on, then what with, then it
runs and asks again; Esc steps back a prompt a press, and it asks only while its panel is in front. The button always
runs with what the panel has. A click on a string at a prompt picks it too, so a tool takes what it works on as
the prompt opens, and the project as it stands when the click lands. Clip, Trim, Extend, Split at a click, Where surfaces meet, every Cut solids mode, and Compare, Merge, Trim in plan and Triangulate do;
a new tool that takes inputs asks the same way. Colours come from the theme's tokens, light and dark alike, one meaning each: gold picked, orange `warning`, blue `edited`,
red refused, green valid. Don't hand-roll an input, select, badge or colour a kit part covers; add to the kit instead.

Since 0108 workstream 6 every panel and dialog is on the kit, not only the tool panels, and `app/tests/kitEverywhere.test.mjs`
fails a panel that isn't: no shadcn `Input` or `Checkbox`, no plain `<input>` but a file, colour or range, no system
`<select>`, no look-alike of a kit part of its own (`NumberBox`, `SmallButton`, `Choice`, `Section`, `Field`…), no
`Dialog.Root` of its own. The parts it added: `TextInput` (words, `sm` for a row; with no `value` it holds what's typed
till it's left), `Check` (a tick, its words beside it as children), `PanelButton` (a button in a panel, `row` at 24 px),
`TextButton` (words as a button: Open, + Add a step), `Disclosure` (▸ a line that opens what's under it),
`InlineField` (Width, m [50] in a line), `SectionHead` (1. Lines, a long panel's part), `ShownSection`, `ShownRow`,
`FlagBadge` and `PercentSlider` (what a panel shows and doesn't edit, as Properties), and `KitDialog` with `DialogList`
(every dialog's frame: title, a line, buttons at the foot). **What a run, save or edit did is said one way**: a `Said`
(`ok`, `warning`, `refused`, `quiet`, or `saidOf(reply)`), drawn by `SaidLine`, beside the button, never a colour a
panel picks; a run's notes are `RunResult`'s. Every panel has its head line, Layers and the Run log
included (Properties has what's picked, by name); the Tables panel's head is its bar, the table picked first.


## Hidden objects and how they look

- An object can be hidden on its own, under its layer's tick. That's display state saved with the project, not a
  revision and not undone. Hidden means not drawn, snapped to or cut by a section; a command that names the object
  still takes it (`docs/decisions/0026-one-layer-tree.md`). So is how it looks: surfaces and grids colour by RL in
  bands on round RLs, in the shader, over each one's own range by default, or in the layer's colour; and an opacity per
  object and per layer, which multiply (`docs/decisions/0043-colour-by-rl-and-opacity.md`). So are the Reserves case
  tab's own field sets (`Display.field_sets`, `set_field_sets`, 0105): saved with the next Save, never a revision.
- What solids are coloured by, the legends and the saved looks are `Display.colours` (0140). **Every solid's value comes from the one
  reader**, `solid_values` in `zd-commands`, and its colour and legend row from `Session::solid_colours`: never work out a field's value for a
  solid, or a colour for it, in the app or a report. A field has one legend for the whole project. Solids on a legend's hidden row are concealed as
  hidden ones are (`Project::set_off_legend`). In the app `useSolidColours.ts` (the context's `colouring`) alone asks for the colours
  and paints them; a panel that colours the view calls its `toggle`, `setRules` or `setLegend` and reads `held`, with the sums in
  `colourSums.ts`. Colour by is `ColourBy.tsx`, the legends `ColourLegends.tsx`: never a colouring or a legend of a panel's own. Anything else that shows
  a digger, process, level, group or seam (a chart, a key, a plan, a report) takes its colour from that field's legend with `useNameFills`
  (`ColourThis.tsx`; `Session::name_colours` in the engine), and offers Colour solids by this with `useColourThis`. A
  run on the pit paints over plain solids. A section cuts solids in the colours the view has, and a report's pit pictures are plain with
  their diggers' colours or in a saved look (`SceneSync.pictureLook`), the view itself left as it was.
- Each side that shows the view keeps its own list of what's on show (`Display.sides`, `Display.front`, 0123 SS5):
  `show_side` stores the live layer ticks and hidden objects under the side leaving and puts back the arriving side's,
  a first visit starting from what's on show. The live set is always the side in front's, so every hide and show
  works as it did; both lists are saved with the project.
- Surfaces and grids are drawn a hair farther than they are (a depth offset), so where a solid lies on a surface, as
  the overburden's top on the topography or a block's floor on its seam grid, the solid shows and not patches of both.
  Solids are drawn where they are: pulled nearer, one block's floor came through the next one's wall
  (`docs/decisions/0060-the-app-at-scale.md`).
- Far off, a big surface's chunks are drawn with coarser versions, each the coarsest out by no more than the Detail in
  pixels (the field-of-view menu: Full, 1 px default, 2, 4); close in, full detail. Versions are extra meshes beside
  their chunk, sharing its vertices. Anything that reads drawn triangles (as `distanceTo` does) passes over
  `userData.level` meshes; picks, snaps and sections are engine-side and never see them
  (`docs/decisions/0097-fewer-triangles-drawn.md`). A tile of solids sends the walls two of them share as chunks marked
  `shared`, drawn only while one of the tile's solids is hidden or the layer is seen through; its versions lock every
  block edge, and a picked block's highlight uses the full chunks and the shared walls.
  Faces against another solid (`covered`) are left out the same way, and as a schedule plays each piece has a time it opens and
  a time it's gone (`viewport/playPieces.ts`): anything new that takes a solid away or cuts it must say so in
  `Viewport.chooseDetail`, or there's a hole.
- The pit's look (`viewport/pitLook.ts`, 0143): a solid's pixels carry its number in the picture's alpha, and one pass over the
  picture draws the edges, so a material on solids keeps `tagSolids`' output node, and the scene is drawn through
  `Viewport.draw`, never by the renderer itself. The north arrow and scale bar are `viewport/viewMarks.ts`, bottom right.
