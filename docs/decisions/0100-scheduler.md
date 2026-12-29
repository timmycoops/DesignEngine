# 0100 — The scheduler: medium to long term, dependencies from the table's levels, a coal blender, our own schedule first

Date: 2026-11-22 · Status: accepted (Tim, 2026-11-22: the twelve decisions of the Build Plan's "Scheduler plan" tab with
his changes, then "Agree all 12" on its "Dependencies plan" sub-tab); amended 2026-12-06 (our own schedule first, Spry
only a later comparison, no phase gate: see the amendment below); amended 2026-12-11 by 0125 (one schedule from shifts and
days in its first year or two to months and years after)

## Why

Tim, 22 November:

> With the reserving and dataflow capability built out as an MVP i need to explore the next step which is converting the
> reserves into a schedule and visualing the results. Obviosuly this is a significant nexty step on the journey so we
> need to plan accordingly and only set off when we have enough of the first step completed you feel to build something
> thats useful and not require a full re-work.

Then: "Defintley want to focus on the medium to long term horizon - with the key being running scenarios fast and
comparing outputs in a format that allows you to make a more informed understanding of the levers that move the plan."
And: "this is a coal focused product and i would like to have a Coal blender as a default solution built into the
Schedule ouptuts so we can create products that hit a blend target - thats important."

On dependencies: "dependencies should be he pri.ary driver to e sure we get good schedules and reliable outcomes for the
levers changes when run different scenarios", "We don't need to copy the spry logic", and the model he set out: "this
is jus the levels in the table - a pit might include strips and blocks - but block 1 -5 might be able to mined as one
group and 6-10 another group. Then simple Drill > Load > Blast > Dig at the Blast horizon".

Until now CLAUDE.md said scheduling stays in Spry, and v1 had no scheduling. The reserves table already carries a
`Scheduled` folder that copies ROM "until scheduling sets it" (0074); nothing sets it yet.

## Decision

### The scheduler (Scheduler plan tab)

1. **Scheduling comes into the product** as its own licence module, `schedule` (0098), for the medium to long term
   (months to years). Short-term operational scheduling, detailed haul networks and dumps stay in Spry. CLAUDE.md's
   scope lines change with this record. (Widened by 0125: the first year or two read by shift and day in the same
   schedule. Widened again by 0139: dumps and worked-out hauls come in.)
2. **Stage A first: see Spry's schedule.** Import a `.spry` project's schedule with the tables it uses (tasks, periods,
   fleet, dependencies, its data tables, which 0039 left out), and build every picture and period table against Spry's
   own answer before writing a sequencer.
3. **A basic rule-based sequencer first** (stage B): event-driven list scheduling, priorities, releases, limits, and a
   mode that chases period targets; deterministic and explainable. An optimiser is a firm stage C behind the same
   interface (tasks, links and settings in, the same event log out).
4. **The event log is the record**: what each fleet unit dug, from when to when, and why. Period tables of any length are
   cut from it without a rerun. Dates sit on a calendar, not period numbers.
5. **A task is a process on a leaf.** Wherever the dataflow gives a leaf a driving quantity for a process (drill metres,
   explosive tonnes, BCM blasted, dig BCM or coal tonnes), that is a task, worked by equipment that can do it at its
   rate. Quantities come from the reserves table and are never worked out again, so scheduled totals equal the reserves
   by construction; the run sets the `Scheduled` folder.
6. **Dependencies are the main driver** of a good schedule and of lever comparisons that can be trusted. They have their
   own plan, below.
7. **Cases are a base plus lever changes**, run in parallel. Compare is the main screen: periods overlaid, a bridge from
   case to case, a tornado of levers, blocks coloured by how many periods earlier or later. Every key output is also a
   full table in the one grid (0099), exported to CSV, Excel and the HTML report (0068), with saved report setups.
8. **A coal blender is in every run's outputs, on by default**, and a case can turn it off. It reads blend sources,
   washability (yield–ash) and products tables filled by dataflows, scripts and formulas through a field mapping, with
   default curves from a formula, named as defaults. Each period it gives two answers:
   - the **ideal**, a linear programme with density fractions taken lightest first, so several sources into one product
     end cut at the same incremental ash;
   - a **campaign plan** the plant can run: feed group × standard density × product as options sharing the plant's
     hours, with a minimum campaign length and density changes as small yes/no choices.
   The gap between them, and the rule causing it, is reported, and each spec's cost in product tonnes comes from the
   solver. Plant efficiency is a factor per product and/or feed source in a parameters table (0072, first row that
   fits), on yield only. One product per plant setup is the default; two from one wash is possible. Stockpiles run
   period by period at a running-average quality. The prep plant is in the assumptions (plant setups, capacity from the
   calendar, moisture stated at each step, a mass balance a period, a flowsheet in React Flow). One wash a module first;
   size-fraction circuits later.
9. **New dependencies for speed and reporting**, each named here: HiGHS through the `highs` crate (the blender's linear
   programmes, MIT), Apache ECharts (charts, Gantts, Sankey, bridge, tornado; Apache-2.0), `rayon` (cases in parallel),
   `rust_xlsxwriter` (Excel output; MIT or Apache-2.0), and `chrono` becomes a direct dependency (it is already in
   `Cargo.lock`). The stage C optimiser uses the same HiGHS. The engine is a new crate, `zd-sched`: no UI, f64, the same
   inputs give the same schedule. Commands: `schedule.import_spry`, `schedule.dependencies`, `schedule.run`,
   `schedule.blend`, `schedule.cases`, `schedule.periods`.
10. **When to set off:** stage A after the Phase 4 gate; stage B after the Phase 5 gate with Tables ws3 (entered columns)
    and ws5 (calculated columns). A difference from Spry can't be chased while the reserves themselves still differ.
11. **Spry's dataflows import with the schedule** and convert to our formulas (Starlark, 0077). Each converted step sits
    beside Spry's original, anything not converted is flagged and listed, and both run on the same blocks and
    reconcile. The conversion is our own code on the machine: nothing from a client project leaves it.
12. **Truck haulage is a simple constraint a case switches on.** The input is a total cycle time set a block or a period
    (first row that fits, so a block's own value beats its period's); truck hours a period come from truck classes and
    the calendar; truck-loaded digging waits when a period's hours run out, and the report says where and by how much.
    No haul or dump calculation in the first build. Worked-out haul profiles and haulage as an output come later and
    fill the same cycle time column. *Settled in 0136: trucks are shared again whenever something changes, not taken from
    a period's pool. The dumps and the hauls worked out are 0139.*

### Dependencies (Dependencies plan tab)

Not Spry's eight types and path syntax: dependencies come from the table's levels and a few attributes.

1. **A process exists wherever a leaf has its driving quantity** from the dataflow. Processes are a table (name, its
   quantity field, unit, place in the order); equipment works the processes it can, at its rates.
2. **Dependencies come from the levels** (pit > strip > block > seam or bench) and a few attributes set by a script, a
   dataflow or the grid: mining group, blast group, blast horizon. Each strip's block order (1 to 10, 10 to 1 or any
   list) is set in the dependency. No paths, wildcards, spans or arrays.
3. **Three orders carry most of it:** the process order in a blast unit (drill, charge, blast, dig; Tim's "Load" is
   charging), the seam and bench order down the stack, and the group order along the strip, for digging only (drilling
   and charging may run ahead).
4. **Groups set the mining unit; blocks keep their cut interval** (such as 100 m) for quantities, qualities and
   reporting. Grouping is one step (every n blocks, by length, at split lines, by formula, in the grid), can differ by
   horizon, and is a lever: changing it relinks tasks and never re-cuts a block. The blast group, the blocks blasted at
   one time, is a grouping like any other.
5. **A blast takes the blast unit's volume** (blast group × blast horizon) at the assigned blast equipment's rate; each
   block's dig waits for its blast.
6. **Leads are hard minimums between fronts by default**, which makes them dependencies; a target above the minimum is
   optional (the lagging fleet favoured, periods under target flagged). Metres, blocks, days and tonnes of coal exposed
   are all available. A front is measured in plan along the strip, a part-dug block pro rata.
7. **Fleet limits** are a constraint set per mine and fleet type: how many units may work at once in a strip, a group or
   a horizon (one dragline a strip, two excavators a group).
8. **Across strips, holds and links by hand are extras**, each a row switched on when wanted. Lags: after finish (the
   default), after a share done, or a number of days after.
9. **Geometry is an overall option:** off (the default), check only (digs under undug material in plan flagged after a
   run), or on (those overlaps become links). Real dips and reserve shapes make it noisy as the main control.
10. **In the schedule:** binding links (the link that actually held a block back), trace from a picked block, settings
    ranked by the waiting they caused, the why panel's reasons in order (a block, a fleet, a limit, haulage), the link
    table in the one grid, the chain in the Gantt. No arrows until a block or a setting is picked.
11. **Built once a case into compact arrays** (each task's successors and a count of what it waits on); a change to a
    setting or a grouping rebuilds only what it touches; the same settings always make the same links in the same
    order, so a difference between cases is the lever, never noise. Cycles, unreachable blocks and processes with no
    equipment are refused before a run, named.
12. **Spry import:** Spry's process order and sequence dependencies map onto ours; its ranges and grouping expressions
    become groups and blast horizons where they line up; the rest come in as links by hand, named by the Spry type that
    made them, with counts a type.

Workstreams, in the tabs' order: A1 import Spry's schedule and tables; A2 event log and period tables from it; A3 colour
by period, slider, period chart, Gantt; A4 Spry dataflows converted; B1 dependencies (D1 engine, D2 grouping, D3 leads
and lags, D4 in the view and the schedule, D5 Spry import, D6 geometry option); B2 calendar, fleet and rates; B3
`schedule.run`; B4 the ideal blend; B5 the campaign plan; B6 the plant and stockpiles; B7 truck haulage; B8 cases; B9
compare; B10 reporting. Stage C (worked-out haulage, since planned in 0139, an optimiser to targets and blends, piles across the horizon,
size-fraction circuits, dragline detail) gets its own plan when B is in use.

## Amended 6 December: our own schedule first

Tim, 6 December, asked to start: "Dont worry about spry at all", then "Importing for comparison is okay but this is all
about building our own schedule".

1. **Our own sequencer comes first.** Stage A no longer goes first and gates nothing. Reading a Spry schedule (A1),
   converting its dataflows (A4, decision 11) and mapping its dependencies (dependencies decision 12, D5) stay possible
   as a later, optional comparison tool, built only when asked for. Decision 2 is replaced by this one.
2. **No phase gate.** Decision 10 held the work back so a difference from Spry could be chased on reserves that agree.
   With the schedule our own, nothing waits for the Phase 4 or 5 gate; PIT B is still where a real case is judged.
3. **A schedule reads a table** (0110–0119): one that passes Ready for a schedule, every row on its levels' lists
   (0119). The dependencies' levels are that table's levels (0118); a process links to a quantity folder under
   `Scheduled` (0102); a case is the schedule's, picking its tables and levers.
4. **The pictures stay** (A2, A3: the event log and period tables cut from it, colour by period, the slider, the period
   chart, the Gantt) and show our own schedule.

New order:

- **S1, a thin slice end to end:** the `zd-sched` crate and `schedule.run`; a processes table (name, quantity field,
  order); one fleet table (unit, the processes it does, its rate an hour); a calendar (start date, hours a day,
  availability); only the three orders (process order in a blast unit, seams and benches down the stack, block order
  along each strip); the rule-based sequencer digging as fast as the fleet and the orders allow, with no targets and no
  blend; the event log; monthly, quarterly and yearly period tables cut from it; the table's `Scheduled` fields read as
  the processes' quantities, nothing written back into the table (the chain goes one way). Tested on a case
  worked out by hand: 2 strips × 5 blocks × 2 seams, one unit at a set rate and hours a day, every finish date known,
  scheduled totals equal to the reserves exactly.
- **S2, see it:** colour by period, the slider, the period chart and the Gantt, the event log and period tables in the
  grid.
- **S3, the dependencies in full:** D2 grouping, D3 leads and lags, fleet limits, the extras, binding links and the why
  panel, D4 in the view, D6 the geometry option.
- **S4 on:** B4 to B10 as above (the blends, plant and stockpiles, truck haulage, cases, compare, reporting).

## Built

- **S1, the thin slice end to end** (`schedule/first-slice`).
  - A new crate, `zd-sched` (no UI, f64, deterministic), with `chrono` direct for dates. `inputs`: three plain tables
    of the project read by column name, case ignored: processes (`process`, `field`, `order`, `digs`), fleet (`unit`,
    `process`, `rate` an hour in the field's unit) and calendar (`from`, `hours` a day), each refused naming the row.
    `tasks::plan_tasks`: a task a process on each leaf whose field holds more than zero; the table's levels read as
    Ready reads them (block just above the seam, strip above that); the three orders as links (process order on the
    leaf, the next lower order only; down the stack, a leaf's first tasks after the last of the leaf above in its block;
    along the strip, a digging process after the same process on the leaf before, blocks by the level's positions or
    natural order), each closing over a leaf with no task. `sequence`: event driven, a free unit in the fleet's order
    takes the first released task it can do in the table's order (pit, strip, block, down the stack, process order),
    works it whole; each placement says why (`Why`: at the start, after the task that released it, or released then and
    waited for a unit). `calendar`: operating hours to a date, a day's hours spread over its 24, a day of none passed
    over. `periods`: the event log (unit, process, the leaf's words, `Done\<process>` in the field's unit and basis,
    hours, start, finish, why) and tables by month, quarter and year (`Period` a Fixed level, `From`, `To`,
    `Done\<process>`, `Hours\<unit>`), an event split at a period's edge by its hours either side.
  - `schedule.run` (`builtin/schedule.rs`, under the Reserves module until `schedule` has its licence): the table, the
    three tables and a name; refused before anything is made when the table fails Ready's levels, names or positions
    lines, a field is missing or words, a quantity is below zero, a process with work has no unit, or the calendar ends
    with no hours. Writes `<name> events`, `<name> by month`, `by quarter`, `by year` on the `Schedules` layer; the
    reserves table is only read. Says the tasks, units, start and finish, operating hours, links by order, milliseconds,
    and each process's work against the table's total.
  - Tests: `zd-sched` (11) with the hand-worked strip (one strip, five blocks, U over L, 10,000 BCM and 5,000 t a leaf,
    1,000 BCM/h and 500 t/h: every event's unit, start and finish as worked by hand, last coal at 120 h, the excavator
    idle 90–100 h waiting for B5 U's coal); two strips (no unit works two tasks at once, nothing starts before what it
    waits for, the excavator never idle: 200 h); a month's edge at 35 h from 30 January at 17.5 h a day (35,000 BCM and
    12,500 t in January, exact); refusals. `zd-commands/tests/schedule.rs` (3): the same strip from four CSVs through the
    session, totals by month, quarter and year equal to the table's to 1e-9 relative, the table's revision unchanged;
    refusals; and the timing case. Python: `a_table_is_scheduled` in `test_session.py`.
  - Timing (debug build): 20 strips × 50 blocks × 3 seams, waste and coal on every leaf, 5 units: 6,000 tasks, 10,880
    links, scheduled in 30 ms; 72 ms with the four tables written.

- **S2, its engine half** (`schedule/periods-on-blocks`): `periods::leaf_table` writes a fifth table, `<name> by leaf`:
  a row a worked leaf on the scheduled table's levels and with its attributes (its case, its levels' defaults), so
  Colour by field matches its rows to the same block solids and colours them by when they were dug: `Start` and
  `Finish` (words), `Start hour` and `Finish hour` (smallest and largest up a level), and for month, quarter and year
  the period in words and its number from 1 at the schedule's first period (largest up a level, so a block is coloured
  by the period its last leaf was dug in), and `Done\<process>`. Each period table saves a bar chart a process along
  `Period` for Analyse. Every schedule table carries `schedule` (its name) and `schedule table` (`events`, `by month`,
  `by quarter`, `by year`, `by leaf`), so the app finds a schedule's tables by name. Tests: the leaf months and numbers
  on the hand-worked strip; in `zd-commands`, the blocks coloured through `values_by_solid` by leaf (B1 and B2 by
  month) and by block (both February, as B2 L's coal finishes at 50 h), a block with no task left uncoloured.

The schedule's setup came next (decision 0120, built 6 and 7 December), then the S2 screens.

- **S2, the screens** (`schedule/results-screens`, 7 December, Tim: "Build the results screens next"): the schedule
  page's Results tab, on the sketch of 6 December. Everything on it is read from the tables the run wrote
  (`schedule_results`), never worked out again, so the screen and the tables can't differ:
  - a bar chart a process by month, quarter or year, each on its own axis and unit; a click on a bar picks its period;
  - the units chart: every task a bar on its unit along the dates, coloured by any level (the strip to begin with) or
    the process, the picked period shaded, a wheel or drag to zoom; hovering a bar reads that task's words, quantity,
    rate and why it started then from the event log (`schedule_task`);
  - a slider through the periods, saying how many leaves were dug up to the one picked;
  - What it did: each process against the scheduled table's total of its field (equal to a billionth, or "differs"),
    and in the picked period; each unit's tasks, hours worked, operating hours and how busy, over the schedule and in
    the picked period;
  - Blocks by when dug: the design's blocks coloured by the period each was dug in (Colour by field on the by-leaf
    table's `<Month> number`, by block), up to the picked period; blocks dug later keep their layer's colour.
  The period tables gain `Operating\<unit>`: each unit's operating hours in the period to the schedule's end, so busy is
  worked over operating. The sketch's strip-by-block plan is left out: the 3D blocks show the same for any levels.
  Tests: on the hand-worked strip, January's 35 operating hours and February's 85 to the end for both units; in
  `zd-commands`, the Results view read back from a schedule object (20 tasks to 20:34 on 5 February, 100,000 m3 and
  50,000 t equal to the table, EX1 100 of 120 h over 10 tasks, two leaves dug in January and eight in February, the
  first task "at the start"); in the app, the dates, colours, periods and busy share. The bench check (`--schedule`)
  drives the tab on six strips of four blocks: 96 tasks on 2 units, a chart a process over nine months, six strip
  colours then two by process, both processes equal to the table, all 48 leaves dug at the last month.

- **D1, the dependencies engine** (`schedule/dependencies`, 7 December, Tim: "Yes, build D1"): a schedule's sixth setup
  table, Dependencies, a row a rule, each switched `on` or off, and every link it makes carrying the rule's name, so a
  task's why says which rule held it. The rules: **process order** (a leaf's task after its next lower order),
  **down the stack** (a leaf's first tasks after the last of the leaf above in its block), **along the strip** (digging
  by default, so drilling and charging run ahead; groups from a `group` field, else each block; `order` `1 to n`,
  `n to 1` or a list; blocks in a group in order or `within` any order), **across strips** (a group's top leaves after
  the same group on the strip before, dug to the horizon `at`), **blast unit** (blast group × blast horizon from the
  `group` and `horizon` fields; with none, each block and each place in the stack), **hold** (`where` keeps, no start
  before `until`) and **link** (the first tasks on `to`'s leaves after the last on `from`'s). Every row has
  `processes` (empty: the rule's default) and `where` (the 0088 filter). A lag is clock hours (`12 h`), calendar days
  (`2 days`) or a share done (`50 %`, by its unit's operating hours). The processes table gains `by` (`leaf` or
  `blast unit`): drill, charge and blast by blast unit are one task a unit, quantities summed, and each block's dig
  waits for its unit's blast; the event log says the unit's blocks (`B1+B2`), and by leaf each block gets its own
  share. Checked before a run: a loop is refused with its tasks and rules named (a seam order set both ways), as is a
  process by blast unit with no blast unit rule, a field or filter name the table hasn't, or a process name that isn't
  one. `schedule.new` makes the table with the three rules; a schedule with none (every one before D1) keeps the three
  and schedules as it did. Tests, each worked by hand round the clock: drill 2 days, charge 1, a 1-hour blast and the
  dig 2 days after starts at 121 h, on day 6; a shot of two blocks drilled, charged and blasted as one (200 m), each dig
  after its shot's blast; the lower horizon drilled at 22 h, when the upper is dug; shot 2 drilled (10–20 h) while
  shot 1 is dug (13–33 h); `n to 1` with groups of five digs B10 to B6 first; B2 held to 10 January starts at 216 h;
  a link by hand from strip 2's B3 to strip 1's B1; across strips at L and at U; the seam order set both ways refused
  naming down the stack and link; along the strip at 50 % starts B2 5 h in. In `zd-commands`, a table read from CSV:
  the coal a day after its waste, B3 held to 10 February (264 h), a loop refused. Timings: 20 strips × 50 blocks ×
  3 seams with drilling by blast unit and across strips, 9,000 tasks and 14,830 links, scheduled in 61 ms (165 ms with
  the tables written, debug build); the large mine's size (140 strips × 1,000 blocks × 2 seams, shots of 5, groups of
  10, across strips at L), 448,000 tasks and 2.2 million links, linked in 1.2 s and scheduled in 0.28 s (release).
- **D1, the Dependencies card** (`schedule/dependencies-card`): the setup page's Show gains Dependencies, the table's
  rows edited in place (rule, on and within picked; processes, group, horizon, order and lag offered), each row's links
  counted beside it from the check as it's edited (`off` for a rule switched off, tasks held for a hold, units for the
  blast unit rule; `ScheduleSetupView.rules`), the seven rules in a line each under it, and a loop named on the check's
  dependencies line, Run off until it's fixed. The processes card picks `by` (leaf or blast unit). A schedule made
  before D1 has none: Make a dependencies table (`schedule.make_part`, any part a schedule hasn't, made as
  `schedule.new` makes it and picked, one undo). Tests: in `zd-commands`, each rule's links read back by its row, and a
  dependencies table made for a schedule that had it taken off (`Base dependencies 2`, the three rules); the bench check
  (`--schedule`) counts 48, 24 and 0 links on six strips of four blocks (its processes typed in as not digging, so
  nothing goes along the strip), switches down the stack off and on, makes a
  loop from seam L to U and sees it named with Run off, then takes the row out and the check passes again.

## Known limits

- S1: a task is worked whole by one unit, never shared or split; free units choose in the fleet's order, not by rate;
  no leads, fleet limits, targets or blend (S3 on).
- D1: groups come from a field of the table (D2, 0122, adds the schedule's own groupings: by range, inside a polygon,
  every n blocks, by length, at split lines, by a field; made groups matched across strips by place); a
  blast unit's task takes its rate and its `where` from its first block; across strips matches groups by their words
  (or block names), so strips whose blocks are named differently need a group field; across strips links every top
  leaf of a group to every leaf at the horizon on the strip before, which on the large mine is most of its 2.2 million
  links; binding links, trace and the link table in the view are D4. The event log has no levels of its
  own: it is grouped by its word columns.
- Open on the Scheduler plan tab: which fleet comes first in stage B; physical
  levers only or cost and value too; campaign rules for a first real case; an outloading limit in the first build; a
  period's coal as a cap or a target; the period lengths planned in.
- CSN, fluidity and HGI don't blend linearly: they are blended as weighted averages and marked approximate, or held by a
  source rule.
- The plant efficiency factor scales yield only; qualities stay at the washability values.
- Stage B blends what the schedule dug; scheduling to the blend is stage C.
- Seam work is judged on PIT B; on client data, imports and reconciliations print counts and differences only.
