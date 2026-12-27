# 0136 — Truck haulage: a schedule limited by the trucks there are

Date: 2026-12-28 · Status: accepted (Tim, 2026-12-28: "Yep add it to the plan and start TH1", to the Truck haulage plan on the
Build Plan and its recommended answers)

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
6. **Coal goes first, then waste evenly**: each waste digger is short by the same proportion. A unit may have a place of its own.
7. **A digger short of trucks digs at its rate for part of its hours and waits the rest.** Dug and waited add up to its
   operating hours, and the waiting is reported.
8. **Paths and dependencies are as they were.** Trucks only say how fast a block is dug, never which block is next.
9. **It's one run.** What a late block holds up starts late in the same run; there's nothing to run twice.
10. **Everything that reads a schedule reads the limited one**: periods, reporting fields, play, the surface at a date and the blend.
11. **The file version moves from 13 to 14.**

**Left out:** haul routes, queueing worked out, two sizes of truck under one digger, and choosing blocks to suit the trucks.
Dumps need their own plan; when a haul is worked out it fills in the same cycle times.

## How it's worked out

A digger at its rate keeps `rate ÷ load × cycle ÷ 60` trucks busy: 1,000 BCM/h into 100 BCM trucks on 30 minutes is 5. A
fleet has its trucks × their hours × availability × use. When its units want more, those first in line are served in full and
those where it runs out share what's left. One given 0.8 of its trucks digs 0.8 of its operating hours.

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
  - Trucks and cycle times are picked under Settings and filled in on Tables until their page is built (TH2).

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

## Known limits

- A digger's rate must be what it digs with a truck always under it. One that already allows for waiting counts the wait twice.
- A block keeps the cycle time of the day it started, however long it takes.
- What each fleet had is kept with the output, 9.5 MB before the file is zipped on the case that's short for 36 years.
- A process that rehandles or pushes loads no trucks unless it says so.
