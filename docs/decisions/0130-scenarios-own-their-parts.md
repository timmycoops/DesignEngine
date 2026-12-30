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
   and, since 0139, the dump table are objects of the project. A scenario picks each by name in its Settings, and none is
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
(Deposit, Calendars, Downtime, Parameters, Surfaces; Dumps since 0139), each saying how many scenarios read it
and which in its tip; then **Scenarios**, each opening out into Settings, Processes, Equipment, Rates, Dependencies,
Groups and Results. A part picked shows in the dock under the view, its head saying `Base › Equipment`; the ribbon's
Show choice is gone (the tree is the one way in), Setup and Results kept in step with the Results part. The open
scenario's parts carry the check's mark: a tick, the count of lines to fix (the table's and the calendars' lines under
Settings), or a note that doesn't stop a run. The Settings part takes the Tables and Its tables cards' place: the inputs it
reads, each picked and saying which other scenarios share it ("shared with Base", or "read by it alone"), a calendar or
downtime edited through it (Edit: the dock shows it as `Base › Calendars, shared`), Dump to since 0139; then its own five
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

**S3, one output schedule in the engine (2026-12-20).** A run writes one table, `<scenario> output` (`schedule table`
`output`), and no others: a row a unit on a task, as the event log was (unit, process, the levels and groupings, what it
did in each process's unit, operating hours, rate, rates row, start and finish as times and as clock hours, why then),
with each task's operating start and finish, and each unit's clock kept on it as words (`unit clocks`: its operating
hours a day as runs, read back to the last bit), so its periods are cut later exactly as the run counted, whatever the
calendars say by then. Run again revises it; one undo puts the last run back.

Periods are cut from the output whenever the Results tab, the reports or the play read it (`schedule_results`), never
stored: months, quarters and years, and the scenario's **reporting periods**, a new owned part (`periods`: rows of
period, length, to; a new scenario's table starts with shifts of 12 hours to six months, days to two years, months to
five years, years after, and a scenario with none reads that default). A shift changes at 6 am and every length after;
a week starts on a Monday, a length of 2 a fortnight; `to` is a date or a time after the start (`6 months`); a row runs
from where the one above stopped, its first period cut short to its grain's edge. A task across an edge is shared by its
unit's operating hours either side (`zd_sched::periods::cut`), so downtime takes its share and the pieces add back to
the task; a leaf is dug in the period its last task finishes in. A reporting periods table that doesn't read is said and
the default used meanwhile.

Projects already made are brought up as they open, by a logged run (`schedule.bring_up_results`), as S1's parts were,
in place of file version 7: a file's step works on each object's body and can't take an object out, and the period and
by-leaf tables must go. The last run's event log becomes the output, named for the scenario, its units' clocks taken
from the setup as it checks now (else its periods split a task by clock hours until it is run again, said); the period
and by-leaf tables are removed; said in what opening converted, one undo. A run again also removes any left.

In the app (just enough until S4): the run's one table on Results is Output and opens on Tables; the period choice
offers Reporting period beside Month, Quarter and Year; Blocks by when dug colours each leaf's solids by the period its
last task finished in, worked out from the output's tasks (`leafPeriods`), no table by leaf; the timeline still steps a
month at a time; the Settings part lists Periods under Its own, opened on Tables to edit.

Tests: `zd-sched` cuts the hand-worked strip from 30 January at 17.5 hours a day into months as the by-month table did
(January 35,000 BCM and 12,500 t, February 65,000 and 37,500; hours worked 35 and 65, operating 35 and 85; leaves dug 2
and 8; the year 50,000 t), clock-hour sharing still adding back; the default reporting periods from 30 January 2027 over
ten years (363 shifts to 30 July, then a day each to 30 January 2029, January 2029's piece and 35 months to 30 January
2032, then years); a unit on 24-hour days losing 6 hours on 1 March working a 30-hour task from midnight, split
4.5, 9, 10.5 and 6 operating hours by its shifts (450, 900, 1,050 and 600 of 3,000 BCM); a reporting periods table read
and its mistakes said (a 7-hour shift, a month with a length, an unknown grain, a `to` that isn't a date); fortnights
from a Wednesday; a clock kept as words reads back to the bit. `zd-commands`: a run writes the output alone, its clocks
and operating columns on it; the Results view's months, quarters, years and shifts each add back to 100,000 BCM and
50,000 t, the first shift (midnight to 6 am) 4,375 BCM and the 6 am-6 pm one 8,750; an edited reporting periods table
(days to 1 February, then weeks) and a wrong one (said, the default used); a new scenario made with its periods table;
copy, delete and rename carrying it; a project run before S3, its event log and four tables, brought up as it opens
(the log its output with its clocks, the four removed, January 35,000 BCM and 12,500 t again, one undo, saved and opened
again nothing more). App: `leafPeriods` (a finish on an edge the earlier period's).

Timings (release, synthetic, the large mine's size): 100 strips of 350 blocks, two seams, 140,000 tasks over 110 years
at one excavator and one loader: the run and its output written in 987 ms; the Results view cut into 1,316 months, 439
quarters, 110 years and 1,055 reporting periods in 161 ms, 8.8 MB as JSON (the tasks' columns most of it), each set
adding back to the table's 700 million BCM; the two units' clocks kept in 21 bytes.

**S4, the output in the app (2026-12-21).** Tim agreed the reporting fields as a part of each scenario, worked out
when shown ("Go for it", 21 December). Under each scenario the tree now lists Reporting periods, Reporting fields and
Output schedule (Results before). The Output schedule tab shows the Gantt, the output's Lines, a row a period (month,
quarter, year or reporting period) and a row a leaf. Each process's quantity and the strip ratio are always reported.

**Reporting fields** are a new owned part (`fields`: rows of field, process, as; `zd_core::Schedule.fields`, made empty
with a new scenario, copied and deleted with it). Each field is a field of numbers of the table the scenario digs from,
carried by the tasks of the process named in proportion to what each dug of its leaf: a task that digs 30 % of a block's
coal carries 30 % of its coal tonnes. A period's value is made by the field's own rule (`zd_sched::fields::carry`, its
parts cut by `cut_amounts` with the same shares as what was dug): a field that adds up is added; a weighted one (a
quality by its tonnes) is its weight times its value over its weight; a ratio (a yield) its sums divided, never an
average. A field the same for all of a node, one worked out by its formula from its inputs, or a block's own measure
carries nothing a part of a block can take, and is said. Worked out as the output is shown, from the table as it is
(`schedule_fields`), so a field added shows at once; where the table has changed since the run that is said. The Lines
show each task's own value (what it carried of a field that adds up, its leaf's value of a quality or a ratio); By
period, the reports' period figures, their charts (a chart a process, then a chart a field) and the whole schedule show
each field's value by its rule. The Reporting fields part ticks the table's fields of numbers, those the processes dig
left out, the process guessed from the folder the field shares with a process's own field (`Scheduled\Coal\ash` with
Coal dig's `Scheduled\Coal\tonnes`), the grid beside it for the rest. The Reporting periods part edits the scenario's
periods, said where they don't read, with how many its last run was cut into.

Tests: `zd-sched`: tonnes carried in proportion and added; ash weighted by the tonnes carried (1,000 t at 10 % and
3,000 t at 20 % give 17.5 %, not 15 %); a yield worked out again from carried sums (2,900 / 4,000 = 0.725, not 0.75); a
rule no part of a block carries said; the reporting fields table read and its mistakes said; a field's parts split by
the shifts as the task's quantity is (1,200 t at 15 % ash: 180, 360, 420 and 240 t, 15 % in every shift).
`zd-commands`: a strip of five blocks, seam U 6,000 t at 10 % ash yielding 4,800 t, L 4,000 t at 20 % yielding 2,400 t:
coal 50,000 t, ash 14 % (not 15 %), yield 0.72 (not 0.70); a coal task carries its leaf's tonnes and shows its ash,
a waste task none; in every set of periods the coal field equals what Coal dig did and the ash weighted back is 14 %;
January's ash worked by hand from each coal task's share before 1 February; a block's own measure, a process the run
hasn't and a field the table hasn't each said, the rest still shown; a row with no process said; the table changed
after the run said. A new scenario makes nine tables, a copy eight; delete and rename carry the part.

Timings (release, synthetic, the large mine's size, 140,000 tasks over 110 years): the Results view with two reporting
fields cut into all four sets of periods in 245 ms (158 ms without), 10.7 MB as JSON.

**S5, paths in the engine (2026-12-21).** Tim agreed the proposal with two changes ("Go ahead", 21 December): rates
keep an optional `where`, only to say which rate applies; and a process no path row names is open, every unit with a
rate for it digging it anywhere in the table's order, so a new scenario starts with an empty Paths table and runs as
before.

**Paths** are a new owned part (`paths`: rows of unit or class, line, process, place, advance; `zd_core::Schedule.paths`,
made empty with a new scenario, copied, renamed and deleted with it). A free unit goes along its path: to its earliest
line that has a released task it may do, and the first there in the table's order. Rows sharing a line number are
worked together, as one line. A span written high first (`strip: 30-1`) walks that level the other way. Advance is on
by default; with it off (`no`) the unit waits for the line's next task in order, passing over only a task already taken.
Two units wanting one task: the Units list's order decides. A task sits on a unit's earliest line that keeps it; a
later line that keeps it too is counted, and a line the lines above wholly cover is flagged. The rates still give the
rate: the first rates row that fits (unit or class, process, `where`), as before. `priority` is gone from the rates; a
rates table whose priorities differ is refused, pointing to the conversion.

**The check** says, a process at a time, what each unit's path holds, the tasks two paths or more share (with where in
the fewest words, as Put in group writes them) and refuses the tasks on no path, named the same way: "Coal dig: 8 tasks
on no path (40,000 t): strip: 5, 6; block: B1, B2." **The output** gets a Path column after Rates row (`line 3: strip:
1-3`, empty where the process is open) and each why starts with its path line. **The reach** shows a paths row on the
pit (bright where its line takes a block for its unit, pale where a line above took it), and a unit by path line: first
choice where no unit has the block on an earlier line. **Who may dig a block** lists each unit by its line, with the
paths row and the rates row. **`schedule.add_to_path`** writes picked blocks as a row of a unit's path in the fewest
words, on the line given or after its last. **`schedule_paths`** says what each line takes (tasks, quantity, hours at
the unit's rate), each unit's totals, and for each process whether it's open, what's shared and what's on no path.

**Projects already made** are brought up as they open by `schedule.paths_from_rates`, a logged command, one undo, as
S1 and S3 do (not a file version step): each rates row becomes a paths row (its unit or class, process, `where` as the
place), its line the rank of its priority, so rows of one priority are worked together and the run goes as it did;
where every priority was the same the Paths table is made empty. The priority column comes off the rates. Where a later
rates row fitting a task had a better priority than the first that fits, the path follows the better and how many
tasks that is is said. The app shows Paths in the tree under Rates, its grid with a Show on the pit button a row, and
under it what each line takes and what each process leaves on no path.

Tests: `zd-sched`: a span written high first walked backwards (3U, 3L, 2U, 2L, 1U, 1L at 0, 10 … 50 h); advance on
moves to the next line while a task waits (EX1 2U 0–10, 2L 10–20, 1L 20–30), off waits for it (1L 20–30, 2U 30–40, 2L
40–50); two units on one block settled by the Units list both ways; a line set by a field (`Thickness: <8`); an open
process; paths rows that don't read said; the check's gap, shared blocks and covered line in words. `zd-commands`: the
reach case with paths (a paths row and a unit on the pit, who may dig by line); a project from before paths opened,
its four rates rows made two lines, the priority column off, and its run matching, unit, block, start and finish for
every task, the same case with paths written by hand; a second schedule of one priority given an empty Paths table;
one undo each; saved and opened again, nothing more; the better later row's 6 tasks said; Add to path writing two
picked blocks as one row, the coal then not open and its 4 other tasks refused as on no path. A new scenario makes ten
tables, a copy nine. The app bench adds a paths row, reads what its line takes and shows it on the pit.

Timings (release, synthetic, the large mine's size): 100 strips of 350 blocks, two seams, 140,000 tasks, four
excavators on paths of four lines each (two walking their strips high first, every waste block on all four paths) and
two loaders on the open coal: the check in 940 ms (711 ms with no paths rows), the run and its output in 1,400 ms, the
paths view in 1,075 ms. Putting blocks in the fewest words was quadratic in the blocks (81 s for the view at first);
it now matches them by hash.

### S7, by name

A scenario and its parts are found by name, for Python, table scripts and the AI script brief, so nothing leans on the
names the engine gave the tables (`Base rates`, `Base output`).

- **A scenario** by its name, any case, or its id; one there isn't is refused naming those there are ("the project has
  no scenario named Dry: it has Base, Wet").
- **A part** by its key (`rates`, `periods`, `output`) or the app's words for it (`Rates`, `Reporting periods`,
  `Output schedule`), any case; the inputs it reads too (`deposit`, `calendars`, `downtime`). A part it hasn't yet, a
  run not made yet and words that name no part are each said, the last listing its parts.
- **Python**: `scenarios()` lists each scenario with its inputs, its own parts (rows, owned or shared) and its output,
  no check run; `scenario(name, check=True)` adds its check as the setup page has it; `scenario_table(name, part)` gives
  a part as a table, as `object` gives any table; `output(name)` the output schedule, a row a unit on a task; and
  `output_periods(name, by="month")` the output cut into months, quarters, years or its reporting periods, each
  process's work, each unit's hours and each reporting field keyed by name. Edits still go through `run`.
- **Table scripts** read a scenario's own tables and its output as `table("Base › Rates")` and
  `table("Base › Output schedule")`, beside the names the engine gave them; inputs keep their own names.
- **Copy for AI**: a table script's brief lists the project's tables without the scenarios' own, then each scenario's
  tables by those words with what an output schedule's columns are (`Unit`, `Process`, its levels, `Done\<process>`,
  `Hours`, `Rate`, `Start` and `Finish` with their hours, `Why`); a brief on a part (a calculated column on Wet's rates)
  says it is "a part of the scenario `Wet`" and how a table script reads it.

Tests: the case worked out by hand, Base run and Wet copied: Base found as `base` and `BASE`, its rates by `rates` and
`Rates`, its output 20 rows, Wet's rates its own and Wet not run; the months by name 35,000 and 65,000 m3 of waste and
EX1 35 h in January, as the Results tab has them (to 1e-6); a table script on `Base › Output schedule` gives EX1's
100,000 m3 in 100 h; the brief's lines. In Python, the two-block case: Base's four tasks, its rates, March's 10,000 t of
coal and EX1's 20 h. At the large mine's size (140,000 tasks, the paths timing test): the scenario's tables named in
0.02 ms, its output found at once, the output cut into months in 173 ms. Naming them walks the project's objects once a
scenario, so on a project with its solids each table script run pays a walk of those too.

## Known limits

- A table a schedule took over from the project when given it (`schedule.new` or `schedule.set`) leaves the Tables list;
  a planner who meant it as a template for several scenarios gets a copy in each later one, said.
- Results stay linked to their schedule by name (`schedule` attribute) as well as by owner; since S2 a rename marks them
  with the new name in the same run.
- Reporting fields are worked out when shown and not written on the output: a
  table changed since the run is said, and Run again matches them to what was dug. Changing a field's rule or unit
  counts as a change to the table.
- A field worked out by its formula from its inputs (a strip ratio column) can't be carried: report its inputs instead.
  A blast unit's task covering two blocks finds no row of the table and carries none, said.
- Fields are ticked on the Reporting fields part; the Output schedule's ribbon lists them with Pick… to go there.
- An output brought up from before S3 takes its units' clocks from the setup as it is when the project opens; where the
  calendars changed since that run, its periods split a task by the new clocks until it is run again.
- Blocks by when dug colours a leaf's solids by that leaf's period; the by-leaf table coloured a block by its last
  leaf's. A blast unit's task covering two blocks (`B1+B2`) is one leaf of its own and matches no solid, as before.
- Start and finish are kept both as times in words and as clock hours, so the output reads in a grid as it did.
- The why names the path line a task was taken on, not the task a unit waited on with advance off; Snapshot-style "why
  is EX2 idle" waits for S6's equipment window.
- Paths are edited as a grid for now; the equipment window (S6) draws them on the pit, a line at a time, with the rest
  greyed. Add to path is a command and Python call until then.
- A unit's place is filter words: a place that names a level or field the table hasn't is refused; one that keeps no
  block is flagged as a line the lines above cover only when another line keeps its blocks.
- The tree's check marks are for the scenario open only: the others would each need their check run, which waits until
  it is cheap on the large mine.
- A scenario's table name in a script has the `›` sign between the scenario and the part, as the tree shows it; a
  table the planner named so themselves is read first.
- A level or grouping may be called anything (2026-12-30). One named as a column of the output's own (Unit, Process, Start,
  Finish, Hours, Rate, Why, and those for paths, trucks and dumps) is written `Unit (level)` in the output table and read
  back as Unit everywhere else (`periods::level_column`). In the dumps' fill table it's the fill's own column that gives
  way, `Full (dump)`. Before, the run was refused once it had finished working.
