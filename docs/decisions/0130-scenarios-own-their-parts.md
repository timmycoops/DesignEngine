# 0130 — Scenarios own their parts: setup and output kept inside each scenario, inputs shared, a tree as Spry's, equipment with paths, one output schedule

Date: 2026-12-20 · Status: accepted (Tim, 2026-12-20: "Go with the Spry tree layout", then "Yep go with your
recommendations, start S1", to the Scenario setup plan on the Build Plan and its six recommended answers)

Amends 0120 (the setup's tables) and 0123 (the Schedule side). Takes in the Equipment paths plan (proposed 8 December).
Prototype: `docs/briefs/2026-12-20-scenario-setup-prototype.html`.

## Why

Tim, 20 December: "The tables are incredibly messy with so many for each scenario. I'd like them to be more contained
in each scenario to make it easier and neater. Nothing has gone wrong but we need it to be simpler. Scenarios can share
the input data (calendar, deposit and dump tables etc). The spry layout makes the most sense."

A schedule named eight tables of the project by id. `schedule.new` made seven setup tables (processes, equipment,
rates, calendars, downtime, dependencies, groups) and every run wrote five more (the event log, by month, by quarter,
by year, by leaf). Three scenarios put 39 tables in the Library beside the reserves, told apart only by their names'
prefix. `schedule.copy` copied every setup table, calendars too, so a calendar changed for one scenario stayed as it was
in the others.

## Decision

1. **A scenario owns its parts.** Settings, Processes, Equipment, Dependencies, Groups, Reporting periods and its
   Output schedule belong to the scenario. A part is still a table, so it is edited in the one grid (0099) with
   formulas, CSV in and out, Copy for AI and undo by revision; but it is owned by its scenario: never listed in the
   Library, shown only under its scenario, copied with Copy scenario and deleted with it, in one undo. Another scenario
   can't pick it; Copy from another scenario copies one part in.
2. **Inputs are shared.** The reserves table (the deposit), calendars, downtime, parameter tables, the starting surface
   and, later, the dump table are objects of the project. A scenario picks each by name in its Settings, and none is
   ever copied. Changing an input marks every scenario that reads it out of date.
3. **The tree, as Spry's.** The Schedule side's left panel is a tree of Inputs (deposit, calendars, downtime,
   parameters, surfaces, later dumps) and Scenarios, each opening into its parts, a part opening as a tab. Right-click
   gives New scenario, Copy, Rename, Delete and Run. Each part carries the check's mark: a tick, or the count of what
   fails.
4. **Settings** shows what the scenario reads: dig from, starting surface, calendar, downtime, parameter tables, dump
   to (later), its start and notes; each input with the scenarios that share it.
5. **Equipment as in Spry.** Units listed by class; a unit has three tabs: Specifications (class, calendar, count,
   arrives, leaves), Processes (each process it does and its rate an operating hour: a number, or a field or lookup
   into a parameter table) and Path. A class can carry a rate once for all its units. Kept as three owned tables:
   units, rates (unit or class, process, rate) and paths (unit, line, process, place, advance).
6. **Paths replace the rates table's `where` and priority.** Rates say how fast, paths where and in what order,
   dependencies when. The Equipment paths plan's decisions stand, its questions answered as it recommended: allow
   advance on by default, a block on no path refused by the check and named, the rest of the pit greyed when a line is
   shown.
7. **One output schedule a scenario**, as Spry's Output Schedule: a row a process on a block (a blast unit for drill,
   charge and blast) with the node and its levels, process, unit, start and finish as times, quantity and its unit,
   operating hours, rate, the path line and what released it, and reporting fields from the reserves table: coal
   tonnes, waste BCM and strip ratio by default, plus any the planner maps. The event log, by leaf and by month,
   quarter and year are no longer written.
8. **Reporting periods are a scenario part**: rows of period, length, from and to, by default shifts to six months,
   days to two years, months to five, years after (0125). The output is cut into them when shown, a task across an
   edge split by operating hours. The play, Gantt, charts and reports read the output.
9. **Copy scenario** copies every owned part, not the output, and points at the same inputs; its form can swap any
   input on the way (another calendar, next year's reserves, a new survey).
10. **Downtime** is a shared input, and a scenario may add rows of its own to it (a dragline shutdown tried in one
    scenario); they add, never replace.
11. **Groups stay a scenario part**, as Spry keeps groupings in the scenario.
12. **Projects already made** are brought up as they open (the parts by a logged command, S1; the paths and the output by
    0126's file version, to 7, with S3 and S5). Each schedule becomes a scenario:
    its processes, equipment, rates, dependencies and groups tables become its parts, a table two schedules shared
    copied into each; calendars and downtime become shared inputs as they are. A rates row with `where` and priority
    becomes a path line, so a run gives the same answer. The last run's event log becomes the output schedule; the
    period and by leaf tables go, being views now. The open report lists each change.
13. **Words.** "Scenario" in the app, as Spry and Tim say it; the engine object and commands stay `Schedule` and
    `schedule.*`.

Workstreams, a pull request each: **S1** owned parts in the engine and older projects brought up; **S2** the tree;
**S3** one output schedule in the engine; **S4** the output in the app; **S5** paths in the engine, rates rows
turned into path lines; **S6** the equipment window; **S7** Python and Copy for AI.

## Built

**S1, owned parts in the engine (2026-12-20).** A schedule's own parts are tables marked with it as their `owner`, the
attribute a reserves table already uses for its dataflows and parameter tables (0111 workstream 2a), so the grid,
formulas, CSV reads and undo work on them as on any table. `zd_core::OWNED_PARTS` lists processes, rates, equipment,
dependencies and groups; `SHARED_PARTS` the table, calendars, downtime and starting surface.

- `schedule.new` makes its own parts, takes a table given for one as its own, and copies one another schedule owns. Its
  calendars and downtime, where none is given, are the ones the most schedules read (first in the project's order where
  they tie), said; with none in the project, a site calendar (its first row from the start) and a site downtime are
  made for any schedule to share.
- `schedule.copy` copies only the parts the schedule owns and keeps its inputs, or reads others given (`table`,
  `calendars`, `downtime`, `surface`: next year's reserves, another calendar, a new survey).
- `schedule.set` on an owned part takes the table given as its own (or copies it) and deletes the table it owned before
  in the same run; an input that is a schedule's own is refused. `schedule.make_part` makes calendars and downtime
  shared, the rest its own.
- `schedule.run` marks the five tables it writes as the schedule's own. Deleting a schedule (`object.delete`,
  `object.delete_many`) deletes its own tables with it, said, one undo. The Tables list (`tables_list`) leaves a
  schedule's own tables out; `table.copy` of one makes a table of the project.
- A project from before opens with each schedule brought up by `schedule.own_parts` (`own_older_schedule_parts`, after
  `own_older_recipes`): its parts and its runs' tables its own, a part two schedules shared copied for the later one in
  the project's order, each said in what opening converted and undone like any run. No file version: an attribute
  changes nothing in a file's shape (0126), and the conversion makes objects, which a file step can't.
- The app keeps a scenario's own tables out of Dig from, the input pickers and the New schedule form, and offers an
  owned part only its own tables and tables no scenario owns. The tree is S2.

Tests (`crates/zd-commands/tests/schedule.rs`): a scenario owns its parts, shares its inputs and takes its own with it
when deleted (Base takes the processes and rates, Second reads Base's calendar, Third given Base's processes gets a
copy; Base deleted takes its four parts and five results, one undo brings all ten back); a part changed takes the table
it owned before with it and a calendar made is shared; a project from before scenarios owned their parts is brought up
as it opens (two schedules sharing a processes table: Base keeps it, Second gets a copy; Base runs again to the same
finish; the file saved and opened again converts nothing more). The hand-worked schedule and copy tests now read one
shared calendar. Opening and bringing up the two-schedule project (13 tables taken, 1 copied): 13.5 ms in a release
build, the file read included.

**S2, the tree (2026-12-20).** The Schedule side's left is Scenarios | Layers, Scenarios a tree as Spry's (`ScenarioTree`,
read from the engine's `schedule_tree`, worked out from the schedules' ids with no check run): **Inputs**, shared, by role
(Deposit, Calendars, Downtime, Parameters, Surfaces; Dumps greyed until stage B), each saying how many scenarios read it
and which in its tip; then **Scenarios**, each opening out into Settings, Processes, Equipment, Rates, Dependencies,
Groups and Results. A part picked shows in the dock under the view, its head saying `Base › Equipment`; the ribbon's
Show choice is gone (the tree is the one way in), Setup and Results kept in step with the Results part. The open
scenario's parts carry the check's mark: a tick, the count of lines to fix (the table's and the calendars' lines under
Settings), or a note that doesn't stop a run. The Settings part takes the Tables and Its tables cards' place: the inputs it
reads, each picked and saying which other scenarios share it ("shared with Base", or "read by it alone"), a calendar or
downtime edited through it (Edit: the dock shows it as `Base › Calendars, shared`), Dump to for stage B; then its own five
parts, each picked, shown in the dock or opened on Tables. A deposit or parameter table picked under Inputs opens on
Tables. Copy (under the Scenarios head, or Copy… on a scenario's right-click) is a form naming what it copies and
offering each input, the same unless another is picked (`schedule.copy`'s overrides). A scenario's right-click: Open its
settings, Run, Copy…, Rename, Delete (with its own tables); the Scenarios head's: New scenario. The app says scenario;
the engine keeps `schedule`.

Renaming a scenario (`object.rename`) now takes its own tables with it in the same run: each named for it (`Base
dependencies` to `Wet season dependencies`, a name taken left as it was, a part not named for it kept) and each of its
run's tables marked with the new name, so its results are still found; a name another object has is refused, since the
name is how its results are found until S3.

Tests (`crates/zd-commands/tests/schedule.rs`): the tree lists each scenario's parts in the setup's order, its own and
its inputs, and each input with the scenarios that read it (Base and Wet season dig from the reserves; Wet season, copied
with a wet calendar, reads it alone; Area settings named in Base's dependencies is read by both, a parameter table no
cell names by none); a scenario renamed takes its parts and results with it (seven own tables renamed or marked, its five
results still found, the same finish, one undo puts all back; a name taken refused). In the app, `zd-app --bench
--schedule` (70 steps, all passing) now opens Base out into its seven parts with Settings shown, reads the reserves, site
calendar and downtime under Inputs each read by Base, marks parts to fix at first and none once ready, drives every card
from the tree (the calendars through Settings' Edit), copies Base from its right-click with the wet calendar swapped in
(its Settings: the reserves shared with Base, the wet calendar its own; Inputs list both calendars, each read by one), and
renames the copy Wet season from its right-click, its own tables named for it.

## Known limits

- A table a schedule took over from the project when given it (`schedule.new` or `schedule.set`) leaves the Tables list;
  a planner who meant it as a template for several scenarios gets a copy in each later one, said.
- Results stay linked to their schedule by name (`schedule` attribute) as well as by owner; since S2 a rename marks them
  with the new name in the same run, until S3 makes the output schedule its own part.
- The tree's check marks are for the scenario open only: the others would each need their check run, which waits until
  it is cheap on the large mine.
