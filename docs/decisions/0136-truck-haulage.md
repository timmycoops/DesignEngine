# 0136 — Truck haulage: a schedule limited by the trucks there are

Date: 2026-12-28 · Status: accepted (Tim, 2026-12-28: "Yep add it to the plan and start TH1", to the Truck haulage plan on the
Build Plan and its recommended answers). Added the same day, "Yep add all three to the plan and start building": trucks sent to the
waste needed soonest, the fewest steady trucks found, and a fewest number of trucks for a digger (6, 12 and 13).

Settles item 12 of 0100. Amends 0130 (a scenario's parts).

## Why

A digger's rate assumes a truck is always under it. With too few trucks it digs for part of the hour and waits for the rest, so
its blocks finish later, what they release starts later, and the coal, the blend and the trucks themselves all move.

## Decision

1. **The limit is a switch on the scenario, off to start with.** Off, the schedule is exactly as it was with no trucks. The
   trucks it wanted are counted either way, so what it would take shows before the limit goes on.
2. **Trucks** is a table of fleets: how many from which date, the calendar they work and what one carries in BCM and tonnes.
3. **Cycle times** is a table read top down, the first row that fits a unit, a process, a place and the day the block starts. A
   time is the whole cycle in minutes, typed or from a field of the table, so a block may have its own.
4. **A block with no cycle time stops a limited run**, and is named. It's never taken as no trucks needed.
5. **Trucks are shared again whenever something changes**: a block started or finished, a digger's hours or a fleet's number. A
   month's pool of truck hours would let the start of a month use more trucks than the mine has.
6. **Coal goes first, then the waste needed soonest.** A digger ahead of its dragline gives its trucks to one that isn't. A
   scenario may share them evenly instead, each waste digger short by the same proportion, as the first build did. A unit may
   have a place of its own.
7. **A digger short of trucks digs at its rate for part of its hours and waits the rest.** Dug and waited add up to its
   operating hours, and the waiting is reported.
8. **Paths and dependencies are as they were.** Trucks only say how fast a block is dug, never which block is next.
9. **It's one run.** What a late block holds up starts late in the same run; there's nothing to run twice.
10. **Everything that reads a schedule reads the limited one**: periods, reporting fields, play, the surface at a date and the blend.
11. **The file version moves from 13 to 14**, and to 15 for how trucks are shared. A scenario saved at 14 with trucks is told `evenly`,
    so it runs again as it ran.
12. **The steady number is found, not guessed.** A mine keeps one number of trucks; 60 one month and 30 the next isn't real. The
    scenario is run at one number after another, each held from start to finish, for the fewest that end within so many days of
    no limit. Nothing is written.
13. **A digger may have a fewest number of trucks.** Given fewer it stands and they stay with the fleet for that hour; the first in
    line digs with what there is, so nothing hangs.

**Left out:** haul routes, queueing worked out, two sizes of truck under one digger, and choosing blocks to suit the trucks.
Dumps need their own plan, since agreed as 0139; when a haul is worked out it fills in the same cycle times.

## How it's worked out

A digger at its rate keeps `rate ÷ load × cycle ÷ 60` trucks busy: 1,000 BCM/h into 100 BCM trucks on 30 minutes is 5. A
fleet has its trucks × their hours × availability × use. When its units want more, those first in line are served in full and
those where it runs out share what's left. One given 0.8 of its trucks digs 0.8 of its operating hours.

**When a block is needed** comes from the schedule with no limit, run first. Trucked waste is needed by the latest it can
finish with everything that waits for it still starting when it did there: the dragline on it, the coal under it, the next
block along, each less its lag. Dragline waste, coal and what nothing waits for are needed when that schedule had them done. So a
block is never needed before the diggers alone could have it done. The line is made once, by that hour, and the limited run
goes down it. A digger's own next block isn't counted as waiting: it was tried on 300 made-up pits and changed next to nothing.

A unit whose fleet hasn't come yet starts nothing on trucks and looks again when it does. One due to leave passes over a block it
couldn't finish in time, short of trucks, as it does without them.

## Built

- **The engine** (branch `schedule/truck-limit`, TH1): the two tables, `truck load` on Processes, `truck fleet` and `truck
  priority` on Equipment, `schedule.make_part` for either table and `schedule.set` with `truck_limit`.
  - The output has each task's fleet, cycle time and the row that gave it, trucks wanted, truck hours and hours waited. Each
    period has every fleet's hours there, used and short, the trucks wanted, and the hours each unit waited.
    Python has them under `trucks` in `output_periods`.
  - The check has a line for trucks and cycle times. It refuses only with the limit on.
  - A task is cut at a period's end by the hours it was dug, so a month has the tonnes the trucks let it have.

  Tests: 17 cases by hand in the engine, to a billionth of an hour and a millionth of a BCM or tonne; more trucks than are wanted
  gives the schedule with no limit, to the bit; truck hours never pass what there were; quantities add back. Through the
  commands: a month's tonnes (0.001 t) and its trace, the blend fed by it (0.1 t), the limit off, a copy with trucks of its own, a
  run marked out of date by the switch, and a grouping followed into the cycle times. No golden case: PIT B has no trucks to
  hold it to.

  The adds-up test found a real fault before it was let out: some tasks finished the moment they started, their finish
  timed for the digger's block before.

  Timings, release, 280,000 tasks on 16 units and two fleets:

  | | Run | Results shown |
  |---|---|---|
  | Limit off | 3.5 s | 0.45 s |
  | On, trucks to spare | 3.6 s | 0.48 s |
  | On, short all the way | 3.7 s | 1.03 s |
  | On, short, three diggers leaving | 4.0 s | not timed |

- **Steady trucks** (branch `schedule/steady-trucks`, TH2a): `truck_share` on `schedule.set` and `schedule.run` (`soonest` or
  `evenly`), `fewest trucks` on Equipment, and `schedule_steady_trucks`, in Python `steady_trucks(scenario, fleet, days, share, also)`. The output
  has each task's place in line and when it was needed by, and the run says how much later it ends than with no limit.

  Tests: 6 more by hand in the engine: who goes first and when each is done, by what waits and not the order dug; what's
  needed worked back through waste in front, with a lag and part way through; a digger with too few trucks standing; and the
  fewest trucks for five allowances. The number found, run, ends when it said, and one fewer is too late, both ways of
  sharing. TH1's cases hold both ways: trucks to spare change nothing, hours never pass what there were and quantities add
  back. Through the commands, a month read back from the kept output, and a file of version 14 brought up. The tests found one
  fault: half a day later was said as "1 days".

  What it does, on a made-up pit of 288 tasks with 7 to 8 trucks a digger. No limit needs 28 trucks at its busiest:

  | Trucks all the way | Later, needed soonest | Later, evenly |
  |---|---|---|
  | 23 | 0 days | 13 days |
  | 19 | 0 days | 45 days |
  | 18 | 10 days | 57 days |
  | 17 | 25 days | 70 days |

  On 300 other made-up pits it took 17 to 19 % fewer trucks (the median) to end within a week of no limit, and never more. At 65 % of
  the busiest number it ended about 4 weeks sooner than evenly (the median), and later than evenly in 2, by a day at most.

  Timings, release, the same 280,000 tasks: limit off 3.5 s; needed soonest with trucks to spare 4.0 s, short all the way 4.1 s, short
  with three diggers leaving 4.2 s; evenly short 3.6 s. The fewest steady trucks, 13 whole runs side by side, 4.3 s.

- **The Trucks page** (branch `schedule/trucks-page`, TH2b), a tab after Rates, as agreed on its picture:
  - **Result**: trucks by month (by quarter or year on a long schedule) used and short against how many there were, as a
    chart or a table; what each digger's hours went on; coal so far against no limit. With the limit off it says how far the
    number wanted swings.
  - **Fleets**: the fewest trucks to hold within 3, 7, 14 or 30 days of no limit, both ways of sharing, and Use to set it; each
    fleet's dates, calendar and loads; who loads them, their place in line, the fewest trucks each is worth running with, and
    the trucks that keep each busy.
  - **Cycle times**: the table read top down with what each row fits. Blocks with no time are rows of their own, to type on.
    What each process loads is under it.
  - The limit is switched on the ribbon. What has changed since the run is said on the page and on the tab. Run stays on
    the page.

  Three questions the page asks, all worked out beside the app with nothing written: `schedule_trucks_page` (what each row fits,
  what keeps each digger busy, blocks with no time, whether the run is old), `schedule_no_limit` (once a run) and
  `schedule_steady_trucks`. The steady numbers are found again by themselves after an edit while they take under 1.5 s,
  otherwise when asked.

  Tests: what each row fits, what keeps each digger busy and the blocks with no time, by hand in the engine and through the
  commands; no limit the same whether the switch is on or off; the page's sums and words, 18 cases by hand. The whole page is
  driven by `--trucks` on a made-up pit of 96 blocks, held to the engine's own figures. There 19 trucks held from start to
  finish end the same day as no limit, which wants 29 at its busiest; shared evenly it takes 26.

  Timings, release, the same 280,000 tasks: what the page asks after an edit 0.11 s, no limit 0.31 s once a run.

- **Try a fleet and Compare** (branch `schedule/try-a-fleet`, TH3):
  - **Try a fleet**, on Fleets under the steady number: a range and a button. The scenario is run with the fleet at up to nine
    numbers (the page asks for five), each held from start to finish, and at one more than each. The table has when each
    finishes, the coal in the first six months, the hours diggers waited, the share of the truck hours used, and what one
    more truck does, beside no limit. Nothing is written. It says so once something it was worked from has changed.
  - **Compare**, on the Blend page, has rows for when each scenario finishes, its trucks, truck hours used, the share of
    them used and the hours diggers waited, once any run in it has trucks counted. A fleet that changes says `16 to 20`, one
    with its limit off `no limit`; several fleets have a row each. Different ways of sharing are said under the table.

  `schedule_try_fleet` shares its runs with the finder (`Held` in `steady.rs`), and cuts each into months as a kept run is cut
  (`cut_run`), so its coal is what Result would show. `schedule_trucks_total` reads the kept output and runs nothing. From
  Python, `try_fleet`.

  What one more truck does isn't said where either number leaves tasks undone, as a run that digs less may end sooner.

  Tests: four numbers on two strips by hand (finish to the hour, coal to 1 kg, the next truck's days and tonnes), a loader that
  leaves before the coal's done, a mine with no coal; through the commands and Python; the page's rows and words by hand.
  `--trucks` presses the button and sets a second scenario beside the first, held to the engine's own figures.

  Timings, release, the same 280,000 tasks on two fleets: five numbers tried (ten runs and no limit) 1.7 s; a run's totals for
  Compare 0.06 s.

## Known limits

- Needed soonest is a rule, not an optimiser. With a fleet far too small from start to finish it gains nothing and may end a little
  later than evenly: on the 280,000 tasks with a third of the trucks wanted, 131 days in 36 years.
- Needed by is when the schedule with no limit needed it. It isn't worked out again as the limited one falls behind.
- The finder and Try a fleet take whole numbers of one fleet, its other fleets as they are, and answer for the whole run, not a
  year of it.
- Compare is the blender's, so a scenario with its blend off has no column there and its trucks aren't compared.
- Trucks a digger stands without, for want of its fewest, aren't offered to those after it in that hour.

- A digger's rate must be what it digs with a truck always under it. One that already allows for waiting counts the wait twice.
- A block keeps the cycle time of the day it started, however long it takes.
- What each fleet had is kept with the output, 9.5 MB before the file is zipped on the case that's short for 36 years.
- A process that rehandles or pushes loads no trucks unless it says so.
