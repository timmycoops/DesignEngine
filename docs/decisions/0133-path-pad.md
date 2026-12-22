# 0133 — The path pad: a unit's path as text beside the pit, on an engine that keeps what a path edit can't change

Date: 2026-12-22 · Status: accepted (Tim, 2026-12-22: "Agree, start PP1", to the Path pad plan on the Build Plan and its
three recommended answers)

Amends 0130 (a scenario's parts), 0131 (paths as a table, the Equipment screen) and 0132 (the Groups page).

## Why

Tim, 21 December, of the Equipment screen: "even though we arent finsihed yet it isnt hitting the mark. The key is speed
and flexibility and i dont think we have built that at its core function." And of a table-first prototype: "I want it to
feel more like the spry input path - basically it's a feel of a text pad that we create the path lines ... you would read
from top to bottom."

A path line's place, order and changes sit in separate cells; nothing in one says finish this strip before you leave it
or keep other units out; and on a mine of 140,000 tasks every path edit worked the whole setup out again. All but three
parts of what follows (notes kept, a group renamed, the dates tasks were dug) were tried first in a throwaway app.

## Decision

1. **The path is text**, on the unit's Path tab beside the pit, read top to bottom, the first line to name a task having
   it. After each line, the tasks it takes, their volume and hours. A mistake is said on its line, and nothing is written
   until every line reads.
2. **The Paths table stays what is stored.** The text writes its rows and is read back from them. It gains optional
   columns: `group`, `groups by`, `stay`, `claim`, `pick`, `label`, `note`. A path that uses none of them runs as it does now.
3. **Notes are kept**: a `#` line is saved with the path line under it.
4. **Lines light the pit**: the cursor's line lights its solids and draws its route; solids picked become a line.
5. **The pad leads**: what can come next offered a step at a time, a half-typed line unfinished and not an error, buttons
   for the common jobs, examples in the table's own words.
6. **Sorts of a planner's own**, a new part of the scenario, copied and deleted with it.
7. **Groups of a planner's own** made from the pad, saved as rows of the scenario's Groups table.
8. **Renaming follows, deleting is refused** while a sort or group is in use, saying where.
9. **Every line can be seen task by task**, with the date each was dug once the schedule has run.
10. **Dependencies are never bypassed.** A stay, a claim or a sort only chooses among released tasks. Where stays would
    wait on each other for ever, the first unit in the Units list gives up its own, and the run says so.
11. **Paths, sorts and groups are changed by commands**: one writes a unit's path in one undo.
12. **The pad is CodeMirror**, the editor the formulas use.
13. **The file version moves from 6 to 7**, with the new parts (PP2).
14. **Lines given to a class show under the pad**, read-only.

And Tim's three answers: the path table is kept one click away behind the pad through PP3 and PP4; a sort belongs to its
scenario; stay is off unless typed.

Left out: dependencies (a project of their own), pasting a path from Spry, move time, a rate factor on a line, one list
of every reason a unit waited, truck limits and the blender.

## Workstreams

PP1 speed; PP2 the engine (groups, stay, claim, pick, order by values, labels, notes, sorts, commands, file version 7);
PP3 the pad; PP4 sorts, groups and the task list. A PR each.

## Built

- **PP1, speed** (branch `schedule/paths-speed`). Nothing looks different, and no file changes.
  - **The setup kept.** A check is in two parts (`zd_sched::CheckBase`): everything but the paths (processes, fleet,
    calendars, groups, tasks and their links, rates against them), then the paths on it. A session keeps the first part
    for the last two schedules looked at (`SetupCache` in `builtin/schedule_held.rs`), with the last paths checked on it
    and which leaf each solid is. The setup page, paths, pit, reach, trace and tree views and `schedule.run` all use it.
  - **When it is used again.** Only while every table, parameter table, solid, string and object a formula looked up is
    the very object it was made from. They are compared by identity, not revision, as a revision number comes round again
    after an undo. A setup whose formulas can't be worked out is never kept, and a run still records every input it read,
    whether the setup was kept or made.
  - **Pages out of sight wait** (`workspace/WhileShown.tsx`). Design's panels, the Tables side's tabs, and the Schedule
    side's tree and page follow the project only while their side is in front (Tables also in its own window). Out of
    sight they stay as they were left, unsaved edits with them, and read the project once when next shown. The reports
    read the run again only on Play. The setup page isn't shown again when what it reads hasn't changed.
  - **Solids loaded late are coloured** (`Viewport.reachAgain`): a big mine's tiles still arrive after the pit is painted.

  Checked against main: every schedule view gives the same answer, asked as the project opens, after a path edit, after
  that edit undone and another made, and after a run: 85 on the demo, 77 on the bench's project and 85 on the large mine.
  Test: `a_setup_kept_is_the_setup_made_afresh_whatever_changes` (each view from what's kept against the same view made
  afresh, after an edit to the paths, its undo, an edit at the revision undone, and a change to each other thing a check
  reads; only those others make the tasks again), `app/tests/seen.test.mjs`.

  In the engine, on the large mine (140,000 tasks), milliseconds after a path edit:

  | | Before | After |
  |---|---|---|
  | Setup page | 1,771 | 67 |
  | What the paths cover | 2,215 | 617 |
  | The pit by who takes what | 2,375 | 84 |
  | A unit's order on the pit | 2,212 | 36 |
  | A row's reach on the pit | 2,059 | 1 |
  | The Schedule side's tree | 186 | 83 |
  | A run | 2,237 | 624 |

- **PP2, the engine** (branch `schedule/path-engine`). The screens look as they did: the pad is PP3.
  - **A line says more** (`zd_sched::paths`, `sequence`), each optional and read from the line's first row: `group` (a
    level, a grouping or a field: its tasks gathered in pieces, one after another), `groups by` (the pieces' order, by a
    total or one total over another), `stay` (until the piece is mined out, or a time in hours or days), `claim` (no
    other unit digs there while it stays), `pick` (first, nearest, lowest or highest of a field), `label`, and `note`,
    kept and never read. `order` may name a field, one over another, a grouping or a sort, each up or down. Rows
    sharing a line must agree on these, and a row that doesn't is refused, naming both.
  - **A stay that could never end.** With nothing left to happen while a unit waits in a piece, the first such unit in
    the Units list gives up its stay and everyone looks again. The run says which.
  - **Sorts are a part of the scenario** (`zd_sched::sorts`, a table of `sort` and `by`), made, copied and deleted with it.
    A sort can't have the name of a level, field or grouping, end in a way round, or go by another sort.
  - **Commands**, each one undo, the same for the app, Python and scripts: `schedule.set_path` writes a unit's path whole;
    `schedule.save_sort` and `schedule.save_grouping` make, change or rename; `schedule.delete_sort` and
    `schedule.delete_grouping` refuse one in use, saying where. A renamed grouping is followed in path lines, sorts,
    other groupings, rates, dependencies and the parameter tables the setup reads. Where another scenario reads the
    same parameter table with a grouping of the old name, the rename is refused naming it.
  - **What a run says**: the output has a `Path group` and a `Path label` column where a line has either; the run's record
    has a line a unit that waited (how long, how often, the longest wait and where, the groups it left early or gave
    up); and `schedule_paths` gives each line its groups and what its stays came to in the last run.
  - **File version 7**: an older build would drop the sorts and ignore a stay. Older projects open unchanged, and get a
    Sorts table when a sort is first made.
  - **Kept with the setup**: the sorts are compared with the paths, so changing either makes no task again; a line that
    picks the nearest also follows its blocks' solids.
  - A Groups table made by putting blocks in a group is now the scenario's own, as every other part it makes is (0130).
  - **Words stay words**: a scenario's own table takes words in its columns of words whatever was typed there first (a
    label `7`, then `North`). Before, a first number made the column one of numbers, and the next word was refused.

  What made `pick nearest` and `groups by` slow in the engine: `pick` looked at every released task of the line after
  each task dug, not only its piece's, and `groups by` built each table row's group as text again for every line. A
  piece is now read as the run of the line it is, and each row's group is worked out once a check, shared by every line
  that gathers by it.

  In the engine, on the large mine (140,000 tasks), every unit's path rewritten with the words named, milliseconds, the
  spike then PP2. Each row's schedule is the same in both, task for task:

  | Every line says | Setup page | What the paths cover | A run |
  |---|---|---|---|
  | None of them | 326, 330 | 196, 194 | 695, 711 |
  | `order` by a value | 506, 512 | 195, 197 | 708, 719 |
  | `group strip` | 356, 324 | 192, 194 | 755, 717 |
  | and `stay` | 356, 340 | 192, 243 | 723, 734 |
  | and `claim` | 358, 326 | 192, 196 | 721, 759 |
  | `groups by` a value over another | 402, 334 | 193, 194 | 732, 728 |
  | `pick lowest` | 357, 324 | 195, 203 | 741, 741 |
  | `pick nearest`, the first time | 1,020, 984 | 193, 194 | 698, 699 |
  | `pick nearest`, after that | 355, 328 | 194, 194 | 705, 705 |

  Runs vary by some 40 ms, and now and then one of either build takes 500 ms more. The first `pick nearest` works out
  where every block's solids are, then keeps it. Seconds from a line written to the screen are the app's, and are
  measured with the pad in PP3.

  Checked against main: every schedule view and a run's output are the same for projects whose lines use none of the new
  words, as opened, after a path edit, after an undo and another edit, and after a run: 85 views on the demo, 77 on the
  bench's project and 85 on the large mine. Tests: `stay_cases.rs`, `paths_cases.rs` and `sorts.rs` in `zd-sched`,
  `tests/schedule_paths.rs` in `zd-commands`, each case worked by hand, and the Python session test.
