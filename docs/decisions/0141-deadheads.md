# 0141 — Deadheads: a digger's walk from one place to the next, a line on its path

Date: 2026-12-30 · Status: accepted (Tim, 2026-12-30: "The digger move option is going to be a deadhead path line option", and "Don't add
any cost for the walk - just track the hours and use this for later calculation").

Builds on 0133 (the path as text), which left move time out. Amends 0138 (the report's Gantt and equipment rows).

## Why

A digger that goes from one pit to another is away from digging for a day or more, and a dragline for longer. A schedule that has it digging the
next hour finishes early, and by more each time it moves. The planner knows when it moves, as they wrote the path, so the walk is a line of it.

## Decision

1. **A line of the path**: `deadhead 36h`, in the unit's own operating hours, or `deadhead 2 days`, a day being 24 of them. Its
   note may go after it: `deadhead 36h    # walk to South`.
2. **Finish first, then walk.** The unit doesn't go past the line until everything above it on its path is dug, by it or by
   another unit. It then walks once, and starts on the lines below.
3. **It walks in operating hours**: none go by through a shutdown.
4. **No cost.** The walk isn't charged for, and the unit's cost an hour isn't charged through it. Its hours are kept, for a later
   calculation to use.
5. **It's seen as what it is**: a bar of its own on the Gantt, and hours of their own beside those worked, never among them.
6. **Held at one, it says so.** Where something above can never be dug, the unit waits, and the run names the first block that holds it.
7. **A path with no deadhead runs exactly as it did.**
8. **The file version moves from 21 to 22**, as an older build would refuse the path.

## How it's worked out

A deadhead is a row of the Paths table with a time in its `deadhead` column and a line number of its own; it names no process and no
place. It's no task: the output has a row a task still, and the walks are kept beside them on it (`deadheads`: the unit, the paths row, the start,
the finish and the hours).

"Everything above it" is every task the unit's lines above take. A shared task counts once it's finished, whoever dug it. Tasks below the line
aren't looked at until the walk is done, so a unit never goes on ahead to the next pit, dependencies or not. A walk starts the moment
the last task above finishes, and may start or end within a shift.

It's walked only while something below it is still to be dug: one last on a path, or one whose work below another unit has started on already,
isn't walked, as there's nowhere to go.

A deadhead for a class is walked by each unit of it, after its own lines above. One before a unit's first line is walked at the start.

## Built

- **In the engine** (branch `schedule/deadhead`): `zd_sched::paths` (`deadheads_from_table`, `Reach::walking`) reads them, `sequence.rs` walks
  them, `periods.rs` cuts their hours by period (`deadhead_hours`). `deadhead_hours` in Python is `output_periods(...)["deadhead"]`, a unit
  each.
- **On the path**: the line offered on the pad as the others are, its time said if it can't be read, and when it was walked beside it
  once the schedule has run. In the table it runs across its row, with its time to type. It takes a line number, and no colour on the pit.
- **In the results**: a dashed bar on the Gantt with its times and hours on hover; its hours beside each unit's share worked, and
  "walking a deadhead" at a date inside one; its own part of a digger's hours on Trucks, out of "no block to dig".
- **In the report**: a dashed bar on the Gantt page, a grey row of its own in the workbook's, and a Deadhead hours row under the units that have
  any. A bar stops at a walk, even where the unit comes back to the same strip.
- **Why it started then**: the first task after a walk says "after a 36 h deadhead".

Tests, by hand, hours exact or to a millionth: a walk between two strips and back, through a shutdown, first on a path, two together, and by
a class; shared work above the line finished by another unit; a unit held at one, and the block it's held by; a unit that leaves before it
could finish its walk; with trucks limiting the run; below a block tipped in two pieces; a path with none; a walk of ten days across the end of June, 120 h in
each month; the report's bars, rows and workbook days. On screen
(`--bench --deadheads`): the line offered, refused, written, run, and seen on the table, the pit's key, the Gantt and the units.

Known limits: a unit walks when the path says so, never because it would be better to; the time is typed, not worked out from how far it is;
a walk isn't in a case's levers; the reports' costs have no line for it.
