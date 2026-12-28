# 0137 — Cases and levers: what would change the schedule, and by how much

Date: 2026-12-28 · Status: accepted (Tim, 2026-12-28: "Agree with those", to the Cases and levers plan on the Build Plan and its
four recommended answers).

Builds on 0130 (a scenario owns its parts) and 0136 (one run held to its trucks).

## Why

A planner asks which number matters: another excavator, six more trucks, three points of utilisation. Today each is a copy of the
scenario, edited, run and compared by eye. With ten of them nobody can say which one brought the coal forward.

## Decision

1. **A case is a name and its changes, no more.** It belongs to a scenario, is kept as a table with a row a change, and is copied
   with the scenario. It never holds a second setup that could drift from the first.
2. **A lever is a number worth trying low and high**: a rate, how many of a unit and when it comes, hours, availability,
   utilisation, trucks, cycle times, lags, or a parameter table the schedule reads.
3. **A change sets a number, adds to it or moves it by a per cent.** The per cent works on the value once it's read, so a rate that comes
   from a field of the table moves on every block. A unit can be added like one there is, or parked by a count of 0.
4. **Run cases runs them all side by side, with the scenario as it is and every lever low and high.** The scenario's setup and its own
   output are never touched.
5. **A case digs what the full scenario would with its changes typed in**, every task to the last digit. There's no quicker, rougher
   answer to be wrong about.
6. **A case keeps its figures by month, not its schedule.** To be played or compared on the pit it's run again.
7. **Levers are ranked by how far they move a measure**: when it ends, the coal, waste and strip ratio of the first twelve months, or
   hours waited for trucks. Physical figures first, with product value where the scenario has prices; mining costs later.
8. **A new Levers table starts filled in**: each process's dig rates and the cycle times 10 % either way, each calendar's utilisation
   and availability 5 points, each fleet's trucks 15 %.
9. **What's out of date is said.** A change whose row has gone is named and holds back only its own case.
10. **Reserves aren't worked out again in a case.** Another ash cut-off or survey comes in as another reserves table already run (CL5).
11. **The file version moves from 15 to 16.**

**Left out:** two levers moved together to find the best mix, chances put on a lever, and a case of a case.

## How it's worked out

Each change is made in a copy of the setup's own tables, then that setup is checked and run by the code any scenario is. So there's one
meaning of a rate, a lag or a path, and a case can't read it another way.

What a change doesn't reach isn't made again. New rates, hours, trucks or paths use the scenario's own tasks and links; a new lag,
group or process makes them again. None is kept, so fifty cases don't push out what the scenario on screen was checked from.

A cell that names a field or a parameter is moved in words, as a planner may type it too: `Dig rate × 1.1`, `Area settings ›
lag_days + 0.5`. A rate of 0 still means the unit may not dig there, however it's moved, and one moved below 0 is refused. An empty count is 1 and an empty
availability or utilisation 100 %, as the schedule reads them; any other empty cell can't be moved and says so.

`where` names rows by the table's own columns (`unit: EX1; process: Prestrip`) or by number (`row: 3`). It must fit a row: a row
that's gone stops the case, or the change would be made to nothing and the case look like it made no difference.

Days sooner or later are given only where the same number of tasks are left undone. A case that digs less isn't sooner for it.

## Built

- **The engine** (branch `schedule/cases-engine`, CL1). Two tables, not the one the plan spoke of: **Levers** (lever, part, where,
  column, how, low, high) and **Cases** (case, change, part, where, column, how, to). A lever has two ends where a change has one.
  - `schedule.make_part` makes either, Levers filled in. `schedule.run_cases` runs them and writes two tables of the scenario's
    own, a row a run and a row a run a month. One whose changes, and whose scenario, are as they were keeps its figures; `again` runs all.
  - `schedule_cases` gives the levers and cases with their figures, measures, ranks and what has changed since.
    `schedule_try_changes` runs any sets of changes and writes nothing, and `schedule_case_output` gives a case's whole
    schedule: what Compare and Play it are to be built on. In Python `cases`, `try_changes` and `case_output`.
  - A change may be to any setup table, a parameter table the schedule reads, or the scenario's `settings` (`truck limit`, `truck
    share`). A unit added like another takes its rates, paths and cycle times with it, but not its downtime. Up to 200 runs at once.

  Tests: a one-block mine on its trucks by hand, hours to a millionth and tonnes to a thousandth: a rate 10 % up ends no sooner, as
  the trucks hold it; a truck more is 9.6 h sooner and one fewer 12.4 h later. Then 20 kinds of change on a pit that reads something
  of every kind, each one's whole output equal to the scenario's with the same change typed in, with no tolerance, and its months
  and reporting fields equal to that run's. A moved cell is held to the same number worked out another way, to a millionth of an hour. 24 changes that can't be made each say why. What's kept, run again, copied and
  deleted. No golden case: a case is held to the scenario's own run, whatever the pit.

  The tests found one fault: a parameter table a formula looks up by name wasn't seen as read by the schedule. The scenario tree
  listed its readers the same way, so that's put right too.

  Timings, release, 280,000 tasks on 6 units and 40 trucks, up to 8 runs side by side:

  | | Time |
  |---|---|
  | One run of the scenario, its setup already checked | 1.6 s |
  | 50 cases of rates, trucks and hours, and the scenario | 9.3 s |
  | 50 cases of a lag, each making its links again | 24.9 s |
  | Run again with nothing changed | 0.02 s |

  Not covered: a polygon edited since, or a solid moved, isn't said as a change, as it isn't for a run.

- **The Cases page** (branch `schedule/cases-page`, CL2), a tab between Output and Blend whose mark says how many are to run.
  - **Levers**: which moves the plan most, in words; each low and high as bars from the scenario as it is, the most say first; or as a
    table, its names, lows and highs to change. **Cases**: every case against the scenario, and the one picked with each change's own
    words. By finish, coal, waste, strip ratio or hours waited for trucks. Where other tasks are left undone no days are given: how
    many more are left is said instead. What isn't of what's set now is greyed, and Run cases runs only that.
  - **+ Lever** and **+ Change** ask which number, which rows (that one, its unit's, its process's, all), and how far, and say what
    it would do before it's added. A right-click on a rate, a unit's numbers, a calendar's, a fleet's trucks or a cycle time does
    the same from its own page. A lag written in the Dependencies lines is reached through + Change.
  - The numbers to pick, the rows a change may be made to and its words are the engine's (`schedule_case_picks.rs`), by the code a run uses.

  The app's check found a fault in CL1: a case whose trucks or cycle times couldn't be read, or with work no unit may do, was run
  anyway, without its truck limit. 28 trucks less 40 ended 17 days sooner. It's refused now wherever `schedule.run` refuses it
  (`ReadySetup::to_run`), and a number below zero, or an availability above 100 %, is refused as the change is made.

  Tests: every number offered, on every row and every place offered for it, moves or says why not; a case is refused where the
  scenario with the change typed in is, by the same words, and not with the limit off. The page's words and sums by hand. `--cases`
  drives the page on a made-up pit of 96 blocks: 7 levers and 2 cases, every figure held to the engine's (a part in 10⁹), and a case
  of three changes ends to the hour as the scenario with them typed in. Read at 280,000 tasks with 50 cases in 38 ms.

- **Compare, Play it and Make a scenario** (branch `schedule/cases-compare`, CL3). All three run the setup as it stands.
  - **Compare** (`schedule_compare_cases`; Python `compare_cases`) takes any two cases, or a case and the scenario as it is. A bridge
    adds each change in turn, in the case's order; beside it is each change by itself and undone among the rest; then any process or
    reporting field of both by month. The pit beside the page is coloured by how many days sooner or later each block is dug, and a
    block picked gives both dates. It writes nothing.
  - **Play it** plays the case on the pit with its reports, trace, mined-out ground and outlines, in place of the scenario's own run, and
    says so. Nothing is saved, so Make is off until it's a scenario.
  - **Make a scenario** (`schedule.make_case_scenario`) copies the scenario with the case's changes made in its setup. A shared input or a
    parameter table a change touches is copied too, so the first scenario stays as it was. It's refused where a formula looks that
    parameter table up by name, as the formula would go on reading the first.

  The app's check found that blocks were matched to rows by a stricter rule than Play's (letters' case counted), so the made-up demo's
  weren't coloured, here or by group. Both now go by Play's rule.

  Tests: two cases by hand, the steps adding up to the difference; the case of each kind of change, made a scenario and run, or
  played, equal to the case to the last digit; blocks coloured the same as those played. The page's sums by hand. `--compare
  <project.zdp>` drives all three on a made-up project: every step held to that change played as a case of its own (a millionth of an
  hour), and the scenario made ends to the hour the case did.

  Timings, release, two changes between the two cases:

  | | 526 tasks | 140,220 tasks, a solid each |
  |---|---|---|
  | Compared, on the page | 0.16 s | 3.1 s (the engine 1.5 s) |
  | The pit coloured | 0.19 s | 4.3 s |
  | A case ready to play | 0.05 s | 5.9 s |
  | Frame rate playing the case, and the scenario's own run | 57, 57 | 37, 38 |

  The engine alone at 280,000 tasks: three changes compared, 8 runs, in 1.4 s, and a case readied to play in 1.8 s.

  Not covered: Compare reads the setup now, so where the scenario was changed since its run, its finish there isn't the one on Output.
  A case played is run again after any change to the project.
