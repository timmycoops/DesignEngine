# 0132 — The Schedule side's pages: a ribbon tab a part of the scenario, each a page of its own, the view only where the pit matters

Date: 2026-12-21 · Status: accepted (Tim, 2026-12-21: "Yep go with your recommendations, start P1", to the Schedule
pages plan on the Build Plan and its three recommended answers)

Amends 0123 (the Schedule side), 0130 (the tree) and 0131 (the Equipment screen). Prototype:
`docs/briefs/2026-12-21-schedule-pages-prototype.html`.

## Why

Tim, 21 December, merging the Equipment screen (#418): "I want all the main parts to have a clear section on the ribbon
and its own main page not just a section in the app as a slide", and "Dependencies, rates, reporting, processes - these
all need to be first class pages in their own right".

After 0130 a scenario's parts were picked in the tree and shown in a dock that slid up under the view. Only Equipment
had been given the page. Processes, rates, dependencies, groups and reporting sat under the view, the timeline and the
reports, their buttons split between the ribbon and the cards.

## Decision

1. **A ribbon tab a part**, across the top of the Schedule side: Scenario, Processes, Equipment, Rates, Dependencies,
   Groups, Reporting, Output, Play. Each tab carries its mark from the check: a tick, how many to fix, or a note that
   doesn't stop a run. Output says when the run is done, or that it hasn't been run. The tabs say what still needs
   doing without opening each part.
2. **Each tab its own groups.** Scenarios (New, Copy, Rename, Delete) and Run (Check, Run) always first, then the part's
   own: Units and Path on Equipment, Show (periods or fields) on Reporting, the output's views on Output, Play, Look,
   Follow and Speed on Play. No buttons in a card's head.
3. **Each part a full page**, filling the side under the ribbon, its table the main thing on it. No dock under the view.
4. **The view only where the pit matters**: on Equipment above the path (0131's screen), on Play filling the page with
   the timeline under it and the reports beside it, and beside a part's page while a row or a unit is shown on the pit
   (a rates row's Show). The reports follow the date on Play. Run from Play keeps playing; from another page it opens
   the output.
5. (Changed 2027-01-01, 0149: no Rates page; each unit's rates are on the unit, and side by side under Across units.)
   **Rates a page of its own**, as well as the unit's Processes tab on Equipment, which stays a shortcut to the same rows.
   It shows as a grid of units and classes by processes, or a list by unit or by process, with the rows to fix beside.
6. **Reporting one page**, with Reporting periods and Reporting fields as its two sheets.
7. **The tree keeps the scenarios and the shared inputs.** A scenario's parts leave the tree for the tabs; a scenario
   picked keeps the tab open. An input picked opens its own page, its own buttons on the ribbon, still edited for every
   scenario that reads it.
8. **Paths stays on Equipment.** The old Paths part opens Equipment's Across units.
9. **The date carries across pages.** The timeline stays while the run is ready, hidden off Play: a row of the output
   still takes the date to its start, and Play opens where the date was.

## Built

- **P1** (branch `schedule/pages-p1`): the tab row with its marks (`ScheduleTabs`, `SCHEDULE_TABS` and `tabMark` in
  `workspace/scheduleSide.ts`); Scenarios and Run first on the ribbon; every part a page filling the side; the view lent
  only on Equipment, Play, and beside a page while a reach is shown; Play its own tab, its groups on the ribbon; the
  tree slimmed to scenarios then inputs; Reporting's two sheets; Paths to Across units; the old Paths card gone.
  Tests: `app/tests/scheduleTabs.test.mjs` (the tabs, each part's tab, Reporting's sheet kept, every kind of mark).
  The schedule bench goes by tab: the tabs and their marks, Scenarios and Run first, no view on a setup page, Play's
  groups and the page hidden while it plays, the pit beside the rates page on Show, Paths to Across units.

- **P2** (branch `schedule/pages-p2`): Processes, Rates and Dependencies as pages, each its table with a card beside it
  for the row picked and what the check says (`PageSplit`), and its own groups on the ribbon:
  - **Processes**: New process, Link field (the picked process to a number field of the table), Remove, and Open in a
    tab (the table's own tab, for a CSV in or out). Beside it the picked process: what it takes down and its unit, the
    units with a rate for it, its capacity in the first year, and the dependencies it's in.
  - **Rates**: New rate, Remove, From a parameter (the picked row's rate a parameter table's column); Grid, By unit, By
    process; Rows to fix. The grid has a row a unit, then each class, then anyone the fleet hasn't (flagged), a column a
    process; each cell its first row's rate typed in place, `+n` where more rows name the pair (each with its where),
    `+` to make the row. Beside it the picked row (Show on the pit) and the rows to fix: a unit or class the equipment
    hasn't, a process the processes haven't, no rate (`panels/schedulePages.ts`: `ratesGrid`, `ratesToFix`,
    `ratesOrder`).
  - **Dependencies**: New rule (of a kind), Copy rule, Remove; the kind shown; Find loops (says what the check finds)
    and Show on the pit. Beside it the picked rule, what it does and its links, and the rules' words.
  - **Show on the pit for a rule** (engine: `schedule_rule_reach` in `zd-commands`): strong on the leaves whose tasks
    wait by the rule (held, for a hold; done by blast unit, for the blast unit rule), pale on the leaves they wait for;
    a rule switched off or linking nothing shows nothing and says so. The pit opens beside the page, as a rates row's.
  Tests: `a_dependencies_row_is_shown_on_the_blocks_it_holds_back_and_those_they_wait_for` (two strips of three blocks
  worked by hand: along the strip four leaves strong and two pale, a hold on B3 both B3s, down the stack with one seam
  nothing, switched off nothing, a missing row refused); `app/tests/schedulePages.test.mjs` (the grid's rows, columns
  and cells, the rows to fix, the orders, the kinds and a process's rules). The schedule bench: the Processes page's
  buttons and picked process, the rates grid and a cell's `+` with its row to fix, Remove from the grid, Find loops,
  down the stack shown on the pit (24 leaves held back on 24, 48 solids) and the kinds filter.

- **P3** (branch `schedule/pages-p3`): Groups, Reporting and the shared inputs as pages, each its own groups on the ribbon
  and a card beside it:
  - **Groups**: New group, Copy, Remove; New ranged parameter (a parameter table filtered on the picked row's grouping, a
    row a group, its value to type: `Mining group settings`), Parameters… (each parameter table open to edit), Group plan
    (the blocks in plan under the table, as D2c). Beside it the picked row: how it makes groups, the leaves it puts in a
    group, its grouping's groups; then the ranged parameters on that grouping and the setup cells naming each.
  - **Reporting**: Show Periods or Fields, as P1; Periods has New period, Remove and The usual horizon (the engine's
    default rows: 12-hour shifts to six months, days to two years, months to five years, years after), the picked row in
    words and what the last run was cut into beside it; Fields has Pick fields… (the ticks over the table) and Remove,
    the picked field's process, how it adds up and its whole-schedule value beside it.
  - **The inputs' pages** (decision 7): every input in the tree opens a page of its own, through a scenario that reads it,
    else the one open: the deposit (its levels, rows and fields), a calendars table (its months and rows, Read a CSV and
    Fill dates), a downtime table (New downtime, Remove, the picked row in words), a parameter table (its filters and
    columns, the cells of the scenario naming it), the starting surface (Pick in Settings). The crumb says Inputs, no tab
    is lit, and beside each page the scenarios that read it, each a link to its Settings. Open on Tables (Open to edit for
    a parameter table) on the Input group. The Settings page's Open reaches every input's page, Edit for calendars and
    downtime as before. The deposit and parameter tables no longer jump to the Tables side from the tree.
  Pure parts in `panels/schedulePages.ts` (`rangedParameterCsv`, `freeName`, `cellsNaming`, `paramsOnGrouping`,
  `USUAL_PERIODS`). Tests: `app/tests/schedulePages.test.mjs` (a ranged parameter's rows and name, the cells naming a
  table, the tables on a grouping, the usual horizon). The schedule bench: the calendars on their page with the Input
  group, Groups' groups and Area South's card with Area settings beside it, New ranged parameter making Mining group
  settings with a row for each of its 4 group names, Area settings and the reserves on their own pages, ash picked on Fields (weighted by
  tonnes, 15.39 %), The usual horizon's four rows. No engine change.

## Known limits

- Processes has no productive and non-productive kind yet (the engine has no non-productive process), and its CSV in
  and out are on the table's own tab, opened from the ribbon.
- A ranged parameter is made with a column named `value`, renamed and typed in the Parameters panel; the tables on a
  grouping are found by their filters, not by what reads them.
- The surface's page only names it and its layer; it's picked, and shown, from the scenario's Settings and Design.
- Each page still has the scenario's head line (its name, what it digs from) over the part.
