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
5. **Rates a page of its own**, as well as the unit's Processes tab on Equipment, which stays a shortcut to the same rows.
   The grid by unit and process comes in P2.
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

## Known limits

- Processes, Rates and Dependencies keep their cards' layout on their new pages until P2 (Rates' grid, Dependencies'
  Show on the pit); Groups, Reporting and the inputs' pages are reworked in P3.
- Each page still has the scenario's head line (its name, what it digs from) over the part.
