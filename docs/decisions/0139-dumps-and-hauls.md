# 0139 — Dumps and hauls: where the waste goes, and what it takes to get it there

Date: 2026-12-29 · Status: accepted (Tim, 2026-12-29: "yes bring them I to scope", to the Dumps and hauls plan on the Build Plan and
its five questions).

Builds on 0100 (the scheduler), 0130 (a scenario owns its parts), 0134 (release logic), 0136 (trucks) and 0137 (cases and levers).
Changes the scope lines of 0100, 0125 and CLAUDE.md, which left dumps and worked-out hauls to Spry.

## Why

Hauling and dumping are most of what a dragline, truck and shovel system costs, and a schedule that knows only the dig can't say
whether its waste has anywhere to go, how far it goes, or what a different dump would save.

## Decision

1. **Dumps and hauls are in scope**, for the same medium to long term schedule. Dispatch isn't.
2. **A dump is made with the design tools there are**: one big solid cut into strips by 37° faces, into blocks and lifts where they're
   wanted, with ramps as on the dig side. There's no dump builder. A detailed dump is drawn the same way where one is needed, and
   dragline spoil is a dump like any other.
3. **Its solids make a table as the pit's do**, and that table is an input any scenario may read. Its `room` column, else its one volume,
   is what each block holds.
4. **Where waste goes is the scenario's own table**, read top down: a load goes by the first line that fits it with a dump open and room in
   it. So the lines say the priority, the fill order, which waste goes where, and from and to what dates.
5. **A line picks by the shortest truck time** unless it says `order` (the dumps table's) or `low to low`.
6. **A dump strip opens by a plain release**: what must be dug, or filled, first; a lag; a date. `strip: same` pairs each dump strip with
   its pit strip by name, never by distance.
7. **A lift opens once the one below it is full.**
8. **A digger with nowhere to tip stands**, and the output says for how long. Waste left with no dump says why.
9. **Swell counts only in the dump**, 1.25 unless a line says. A dig, a rate and a truck stay in BCM.
10. **With no dumps picked the schedule is what it was**, to the last digit.
11. **The file version moves from 17 to 18.**

His answers: dumps and hauls come in; a 37° face cuts all the dumps, each strip linked to the dig that must go first by a simple release,
which covers dragline spoil too; shortest time is the usual pick, with the normal dumping options there as well; and costs after hauls.

**Workstreams:** DH1 dumps in the engine; DH2 the Dumps page; DH3 hauls worked out in the engine; DH4 the Hauls page; DH5 costs; DH6 how
close to the best a plan is.

**Left out:** rehandle, spoil that settles on its own time (a lag is typed), a dump built for you, and dispatch.

## How it's worked out

**A waste task is dug in pieces, one for each dump block it goes to.** A piece ends when the block is full or the task
is done, so each row of the output has one place dug and one place tipped. A task is still one task wherever tasks are
counted.

**A piece's room is kept for it from its start.** Two diggers may tip in one block at once, and neither can overfill it. A line's dates are
read as each piece starts, so one under way when its line stops is finished.

**Dumps with no lines tip nothing**, and the check says so. One row left empty sends any waste to any dump that's open.

**Shortest is by the cycle times**: a row may now name a `dump`, and the first row that fits the block, the dump and the date gives the
minutes. With no cycle times it goes by the dumps table's order. DH3 works those minutes out from the hauls.

**The checks before a run** name the table and the row: a filter that fits nothing, two dump places that wait for each other, a dumps
table with no room, and a swell or a lag that isn't a number. It also says how much there is to tip against the room there is.

## Built

- **DH1, dumps in the engine** (branch `schedule/dumps`). `zd-sched` `dumps.rs`; three new parts of a scenario, `dumps`, `tips` and `releases`,
  in its Settings, its tree, copies, checks and cases. The output gains `Dump to`, `Dumps row`, `Waste line`, `Tipped` and `Nowhere to tip`,
  and a second table, `dumps filled`, has each block's room, what was tipped, when it opened, its first and last load, when it was full and why.
  A case may change a line, a release or the swell, or use other dumps.

  Tests, all worked out by hand, to a millionth of an hour and a thousandth of a cube: a lift that fills part way through a task; two
  diggers sharing trucks as they go to their dumps; each pick; lines by date; releases by the same strip, by the next, by a dump
  filled, with a lag and from a date; no room left; and a pit of twelve strips, three diggers and four dump strips that adds up
  whatever its trucks. Through the commands and Python: a mine of three strips into three dump blocks; a formula for room; a truck time
  to each dump; a case of each kind of change against the scenario set up that way, to the last digit.

  A dump cut with today's tools: 5 strips by 37° faces, each its 12,960,000 m³ to a thousandth; 30 lifts in 8 ms. A ramp in a dump hasn't
  been tried.

  Timing, 280,000 tasks short of trucks: 0.73 s with no dumps; with 10,000 dump blocks, 288,792 pieces, 1.33 s.

  Known limits then: the tables typed in, and no dumps filling in the pit animation; both since done in DH2.

- **DH2, the Dumps page** (branch `schedule/dumps-page`). A tab between Rates and Trucks, with three sheets.
  - *Result*: the waste to each dump by month in BCM (the five first dumps told apart, the rest together), the room open at each month's end
    against what the month after tips in m³, where a digger could tip on any day of the run and why each of the rest was shut, the
    hours each digger stood with nowhere to tip beside those it waited for trucks, and every dump block with when it opened, filled, or
    why it wasn't used.
  - *Where waste goes*: the lines, read top down, each with what it sends and the room it has; waste no line sends has a row of its own
    with a button that sends it.
  - *Releases*: each with what it opens and what for. + Release pairs each dump strip that has one with the pit strip of its name; the rest stay open.
  - A reason is one of: full, a dig not done, the one below not full, still settling, not before its date, no room, or no line sends it there.
  - *Play*: a dump block isn't there until its first load, then rises from its floor in the colour of the digger tipping there. A click passes
    over one not begun. A case played shows its own dumps.

  Views, in `schedule_dumps.rs`: `schedule_dumps_page`, `schedule_dump_choices` (at an hour of the last run) and `schedule_dump_rise`. The run
  keeps what was left with nowhere to tip on its filled table, and a played case has its own filled table.

  Tests, by hand: each reason a load's other dumps were shut; what each line sends and each release opens; the page by month; the
  dumps rising, and a case's own; the page's sums and rows; a dump rising by two diggers at once. `--dumps` drives the page
  on a made-up strip mine of eight strips and eighteen dump blocks at 37°, and holds the dumps drawn against their loads by hand.

  Timing, 100,000 tasks into 10,001 dump blocks, a run of 2.8 s: the page 145 ms, where a digger could tip 48 ms, the dumps' rise
  12 ms. The made-up mine of `--dumps` plays at 57 frames a second.

  Played on a large mine (30 December): the 140,220 blocks of `large_mine.py` with 10,100 dump blocks of 192 triangles, two lifts at 37° in each
  strip's void and one dump out of the pit; 111,214 tasks over 93 years, 65,295 loads. The dumps there and how full each is are the loads' own at six
  dates, forward and back. 55 frames a second half way with 32.9 M triangles drawn, 57 orbiting while it plays; ready 7 s after Play is asked for.
  Two faults it found are put right:
  - A process whose `truck load` says coal isn't waste, whatever its unit: a line left empty sent coal held in m³ to the dumps. A line naming it still sends it.
    Where nothing says coal, coal held in m³ still goes with the waste, and the check lists it by name.
  - A run that stops with nowhere to tip says that, where it said no unit could finish the tasks in its hours.

  A ramp up the dumps, a row of the releases, came later: `0142-rolling-ramps.md`, RR5.

  Known limits: the part of its room filled is shown as the same part of its height, so a dump that narrows as it rises looks lower than
  it is; a click on a part-filled dump finds its whole solid, as one on a part-dug block does; a layer holding both pit blocks and
  dumps plays as pit, its dumps standing whole, so keep dumps on a layer of their own.

- **DH3, hauls in the engine** (branch `schedule/hauls`). `zd-sched` `hauls.rs` (the roads joined, and the quickest way through them) and
  `roads.rs` (a scenario's roads and truck speeds); two new parts, `roads` and `speeds`, made when asked for; two optional Trucks columns,
  `fixed minutes` and `site factor`. File version 19, nothing rewritten.
  - A road is a string in the project, by name, with the dates it's open, its speed limit and its rolling resistance. Roads join where they
    cross or where one ends beside another: within 20 m in plan and 3 m in level. A bench or a lift meets a road within 5 m of its level.
    These three are our starting values, for Tim to judge.
  - A block is where its solid's middle is in plan, at its floor; a dump block at its top. A load goes along the bench to the nearest road,
    the quickest way through those open the day it starts, and along the lift. Speeds go by the grade with rolling resistance added,
    between the rows of the speeds table. The cycle is (travel + fixed minutes) / site factor.
  - A typed cycle time that fits is used in place of it; one with no minutes in it falls through to the roads. The output's `Cycle from` says
    which, `Typed` or `Roads`.
  - Shortest goes by the worked-out time. A dump no open road comes to isn't used, and says so: "no road comes to it". A block or a dump no
    road ever comes to is a warning, not a refusal.
  - A road moved is a change since the run. A case may change a road's dates, limit or resistance, the speeds, the fixed minutes
    or the site factor, or use other roads.

  Tests, by hand: 660 m of bench, 24 m up at 8 %, 200 m of road and 360 m of dump is 12.273678 minutes and 2.27 trucks, to a billionth of a
  minute, in the engine, through the commands with real solids and a drawn road, and from Python. Also a road shut and another opened, a spur
  not yet open, a limit, a typed time beside worked-out ones, a road moved after the run, a copy, a saved file, and four cases against the
  scenario set up that way, to the last digit.

  Timing, 280,000 tasks, 10,000 dump blocks and 508 road points: 4.3 s short of trucks, against 1.5 s with typed times; 2.3 s with
  trucks enough. The target was 6 s. Working out every road time and where every block meets a road is 0.1 to 0.2 s of a 2 s check, once.

  Known limits: coal's cycle times are still typed, as nothing says yet where coal goes; a block or dump solid moved is worked out again
  on the next run but isn't said as a change; a join is taken as level; a truck's gathering and
  losing speed, bunching and queueing are left to the fixed minutes and the site factor; one task keeps the way that's open the day a piece
  of it starts.

- **DH4, the Hauls page** (branch `schedule/hauls-page`). A Hauls tab between Dumps and Trucks, with three sheets. No new command, table
  column or file version: it reads the run and writes the tables DH3 made.
  - **Result.** A digger and a day of the run give the way that load went: its legs, metres, climb and minutes loaded and empty, the way from
    the side, and the way drawn on the pit beside, framed as the pit opens. The day is the Schedule side's own date, so the pit is dug and
    its dumps tipped as they were by then. It ends with the fixed minutes, the site factor and the cycle
    the run used. A typed time says its row, and what the roads would make it. Below, minutes a cycle, climb and truck hours by month,
    or by quarter or year past 60 months, for one digger or all, as bars or a table.
  - **Roads.** A row a road, by its string's name or from the strings picked, with its dates, limit and rolling resistance, and how the
    road is drawn: its length, its steepest grade and the roads it meets. One that meets no other says so.
  - **Truck speeds.** Speed by grade, and each fleet's fixed minutes and site factor. A scenario with no roads is set up on a press, as one
    undo, with made-up speeds and times that it says are to be changed.
  - `Hauls::route` gives a way as legs, `schedule_hauls_page` the page's figures and `schedule_haul_route` one load's way. The way is asked of
    the scenario as it's set up now, so it's refused once the run is old or a solid it went between has moved.

  Tests: the haul worked out by hand under DH3, leg by leg; the legs of thousands of made-up hauls, some coming back another way, adding up
  to the cycle within a billionth of a minute; and the page's sums and words by hand. `--hauls` drives the page on a made-up mine of 18
  blocks with a floor road, an endwall ramp and a dump road, and holds what's shown against the engine's.

  Known limits: metres hauled by month aren't shown, only those of the load picked; the climb is worked out from the
  scenario as it is now, so it's left out once the run is old; haul cost by dump is DH5.

- **DH5, costs** (branch `schedule/costs`). A scenario's Costs table is a part of its
  own, made when asked for: `cost`, `per`, `who`, `process`, `where`, `rate` and `part`. `per` is a truck hour, a unit hour, a BCM, a tonne or
  a m³ tipped; `who` is a unit, a class or a truck fleet; `process` may be `all waste` or `all coal`; `where` is levels, as in the cycle times. A cost
  may have several rows, and the first that fits a task is its rate. `part` is haul, dump, load or other, for the share hauling and
  dumping take.
  - It changes nothing in the schedule. The hours, truck hours, ground and cubes tipped are the run's own, so a rate typed shows at once,
    nothing is run again and the run isn't old. Cases run before it are, as they keep what they cost.
  - Made new, it has a line for each thing the setup has that costs money, with no rate. A cost with no rate where it counts is said, and
    counts as nothing.
  - What's shown: $ by cost and by month, quarter and year; $ a BCM of waste and $ a tonne of coal, each the whole cost over that amount;
    haul $ a BCM trucked; and by dump its BCM, minutes a cycle and haul cost.
  - Cases have their costs by month, and their cost and $ a BCM of waste over the first twelve months, ranked with the other
    measures. A case may change a rate.
  - The report has a Costs section on its page and in its workbook, where the totals and the $ a BCM are formulas, and a check that the
    periods add up to the run.
  - The **Costs** tab, between Trucks and Dependencies, has two sheets. **Result** is where the money goes, a bar a cost, dearest first, with
    hauling and dumping set apart; then by dump; then by month, or by quarter or year past 60 months, as bars or a table. **Rates** is the
    table, each row with what it came to beside it, and a press for another rate of the same cost somewhere it differs. It's set up on
    a press, as one undo.
  - File version 20: a schedule may name a Costs table. Nothing in an older file changes.

  Tests, by hand: two strips of 90,000 BCM and 10,000 t, a digger, a loader, trucks and dumps, $665,000 over six costs, to a thousandth of a $,
  through the page's figures, two cases, a saved file, the report and its workbook, and Python; the engine's own rows that fit, first one
  first; and the page's sums and words. `--costs` drives the page on a made-up mine of 40 strips that costs $13.76 M by hand.

  Timing: 200,000 tasks and five costs, 0.24 s for the page's figures, and 0.2 s more a case.

  Known limits: hours standing or waiting for trucks aren't charged, only hours worked; washing stays with the blender's
  prices and isn't in these costs; a rate has no dates; `where` is by levels only.
- **DH6, how close to the best** (branch `schedule/hauls-best`). The least truck time the last run's own loads could have taken, had they been
  shared among the dumps another way. Every load keeps its digger, its hour and its BCM, and may go to any dump block one of its lines
  lets it use that day, that the run had open by then and that a truck has a cycle time to. No block takes more than its room.
  - It's a linear programme, given to the blender's solver as the truck hours saved by moving BCM off where the run sent it, so moving
    nothing is always an answer and the best is never worse than the run. It's settled to a hundred-thousandth of the truck hours,
    and where it can't be, both the best found and what it could be no less than are said.
  - A mine has too many ways to list. The programme starts with the best load to move from each dump block to each of those near it, and
    the solver's own worth of room says which more could help.
  - **By month**, each month's loads among themselves with the rest of the run as it was. Two months may count on the same room, so
    the months together may say more could be saved than could. **Over the whole run** at once as well up to 5,000 loads, where a load may give up
    room for one months later. Past that it takes minutes, and the page says why it's by month only.
  - The Hauls page has it as a sheet, **Against the best**, worked out on a press: the truck hours, the fewest they could be, what would go
    elsewhere and the months. Within 3 % it says the pick is close to as good as it could be. `hauls_best` in Python. Nothing is written, and there's no
    new file version.
  - It's refused before a run, once anything the run hangs on has changed, and once a block or a dump has moved.

  Tests: by hand, a near dump filled by the strip dug first when the next needed it more (66.7 truck hours against 36.7), a dump not open yet,
  a line that keeps waste off a dump, two swells, and a run over a month end where the months and the whole run have different answers.
  Twelve made-up pits against every way there is given to the solver at once. `--hauls` drives the sheet.

  Timing, at the large mine's size with hauls by road (280,000 tasks, 10,000 dump blocks, 508 road points; 93,831 loads in 62 months): 18 s by month. The
  whole run of 2,500 loads 0.6 s, 5,000 loads 3.4 s, 10,000 loads 45 s.

  On that made-up mine the shortest pick took 0.4 % more truck hours than the best by month, and between 0.2 % and 1.5 % more over whole runs
  of 1,250 to 10,000 loads. A made-up mine isn't a real one: it's for a real schedule to say whether a cleverer pick is worth building.

  Known limits: a lift the run opened by filling the one below stays open whether or not the best fills it; trucks freed don't speed the dig;
  coal isn't in it.
