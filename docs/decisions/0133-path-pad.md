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

Left out: dependencies (a project of their own), pasting a path from Spry, move time (since added as a line of the path, 0141), a rate factor on a line, one list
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

- **PP3, the pad** (branch `schedule/path-pad`). A unit's Path tab opens on its path as text; **Text | Table** puts the
  table it's stored in a click away.
  - **The text is the table's rows.** `panels/pathText.ts`, pure and tested, reads rows to text and text back to the same
    rows, notes included. Blank lines and the way a place is written are kept while the app is open; everything else is in the
    table. A note after the last line has a row of its own, which digs nothing.
  - **A path the text can't say** (a row the check refuses in a way no words here can put) says so and points to the table;
    it's never written over.
  - **Written on a pause** of 0.7 s once every line reads, as one `schedule.set_path`, one undo; and as the unit is left. A
    line that doesn't read yet is said on it, nothing is written, and it's still there when the unit is opened again. A
    line half typed is unfinished, not a mistake.
  - **It follows the table**: an undo, a stroke on the pit, Split per strip, Copy path to. Only where something here isn't
    written and the table's path changed as well does it ask which to keep. A blank line or another way to write the same
    path is not something unwritten.
  - **The pad leads.** The row over the text says what the cursor's line does or lacks, with a button for each thing it can
    do about it: start a line, filter it by a value, order it, put a mistake right, move a line above the one that takes
    all its tasks. The choices list as it's typed: this table's own fields with their range on the tasks the line has, the
    comparisons, and numbers with how many tasks each keeps, which is the count the line then takes. Enter goes to a new
    line when the line reads as it is, and takes a choice when it doesn't or one was moved to; Tab always takes it.
  - **Examples**: eight paths in the table's own strips, blocks and fields, one click each, one undo.
  - **The pit**: the cursor's line is lit whole, all its rows, with its route; the mouse over a line lights it too; Esc lets
    it go. Line from pick, New line and Edit on the pit work on the text. A line saved as a named range is written by name.
  - **A unit keeps its line numbers where its class has lines**, as the two are dug by number; else its lines are numbered
    from 1. The class's lines are shown under the pad, read-only.
  - Read by the pad from the engine: `schedule_path_words` (each level's words, in the table's order) and
    `schedule_line_fields` (the fields a line's tasks differ in, their range, and for one its values).

  The large mine (140,000 tasks), the release app, seconds, each from an app at rest:

  | | The spike | PP3 |
  |---|---|---|
  | An edit typed to written, three goes | 2.6 | 2.7, 2.7, 2.9 |
  | Written and run | 3.5 | 3.5 |
  | `stay, claim`, written and run | 4.1 | 3.4 |
  | `groups by` one value over another, written and run | 5.9 | 3.3 |
  | `pick nearest`, written and run | 6.0 | 3.4 |
  | The cursor on a line to lit on the pit | 0.17 | 0.2 to 0.3 |

  The spike timed the cursor to the next frame, PP3 to the route drawn, so the last row isn't like for like. A letter takes
  some 25 ms. The fields to filter by come in 1.5 s the first time after the table changes, then 0.3 s.

  An edit typed within a second of a run takes 5.8 s, as the run's results are read first. Two things held it, and
  every other view, longer: the play asked again which solids each row is, 3 s with the project held, now read off the
  session (0060) by the results already read; and each choice of a field worked out every calculated column again, 0.8 s, now
  kept with the check until the table or a parameter table its formulas read changes (`SetupCache::worked_out`).

  Driven in the app by `--path-pad`, which types, picks and undoes as a planner would, and timed by `--path-pad time:`. The
  round trip is tested on 4,000 made-up paths (`tests/pathText.test.mjs`).
  Since 31 December `--path-pad` makes its own schedule on the demo mine (`testdata/synthetic/workflow_demo.py`), not on a
  copy of a project kept by hand, and any other project is said to be the wrong one.

  Set beside the prototype: the same lines, chips, rail and words after each. The pad is under the pit, as the Equipment page
  has it (0132), not beside it; and the dates a line is dug came with PP4's tasks in order.

- **Groups by several names, on the pit, and from a parameter** (branch `schedule/path-groups`; Tim, 22 December: control
  every level a group and a claim are held to, and group easily by a group of your own, set on the solids or from a
  parameter). No file changes.
  - **`group` takes several names**, set off by strokes as a place is: `strip / horizon`, `strip / bench / seam`,
    `Mining group / horizon`, levels, groupings and fields mixed. A piece is the tasks alike in every name, named by them
    (`1 / U`), so a claim can hold one horizon of a strip and leave the rest of the strip to another unit. The order of the
    names makes no difference to which tasks go together. A level at or above the block brings the levels above it, as it
    did; one below the block does so only on its own. An unknown name, or one there twice, is refused naming it.
  - **The pieces' order** without `groups by` is as first met on the line; with a grouping named, by each name in turn up to
    the last grouping, a grouping in its own order.
  - **Put in group on the pit** (Equipment): the solids picked go in a group, only those horizons or their whole blocks, and
    the pit shows a grouping's groups in colour. It writes a range row, as on the Groups page (`schedule.put_in_group`,
    its `leaves`), read back against the table before it's kept.
  - **`how: parameter`** on the Groups page: each leaf's group is the word a parameter table's column gives it, so the
    groups are changed in the parameter table. A leaf it has no word for goes on to the grouping's next row.
  - **In the pad**: the names listed after each stroke, a button that splits a strip's group by its horizon, Group by…,
    and an example of two units in one strip.
  - Dependencies' `group` still takes one name: they have work of their own to come.

  Two like excavators on one strip of four blocks and two horizons, 10 h a task, worked by hand. Claiming by strip, one
  digs it all in 80 h and the other never starts. Claiming by strip and horizon, the second digs the lower horizon a block
  behind the first, and the strip is done in 50 h. On the large mine a line grouped by strip and horizon is written and run
  in 3.4 s, by strip alone in 3.2 s. Tests:
  `stay_cases.rs`, `params_cases.rs`, `tests/schedule.rs`, `tests/schedule_paths.rs`, `pathText.test.mjs`,
  `pitPaint.test.mjs`, and `--path-pad`.

- **PP4, sorts, groups and the task list** (branch `schedule/path-sorts-tasks`). No file changes. Beside the text, one
  choice of three, kept from unit to unit: **Tasks in order | My sorts and groups | Pad only**.
  - **Tasks in order** (`schedule_path_tasks`, `PathTasks.tsx`): the cursor's line, or the whole path, in the order the unit
    goes after its tasks, under its groups (or its strips where it has none), each task with what it was sorted by, its
    quantity and its hours. A click picks its solids on the pit, a double click goes to them. Every task is counted;
    400 are listed at first.
  - **The date each was dug**, once the schedule has run: the day the last run finished it, its start and finish on hover,
    and which unit where another dug it. A run keeps on its output a mark of every unit's path (its tasks, their order,
    its groups, stay, claim, pick and advance) and of the rest of the setup. When any of these has changed the dates go
    grey and the list says which: this unit's path, another's, the table, or a table of the setup. A label, a note or a
    group no rate or dependency names changes none of them, and an undo puts the dates back. A run from before this has
    grey dates until it's run again.
  - **A sort** is a name and what it goes by: a field, one over another, a level or a group, each up or down, then what
    breaks a tie. It's shown on the cursor's line, its tasks in that order, before it's saved. **A group** is made by cutting
    a field into bands, or by writing each group as a line of the pad; each says how many tasks it takes as it's typed, and
    what none takes is offered as the rest.
  - **From the line**: New sort… and New group… are among the choices after `order` and `group`, and what's made goes on
    that line. Use puts one over the cursor's line, in place of one of its kind already there.
  - **Where each is used is said beside it** (`schedule_name_uses`), in the words a delete is refused in. A new name is
    followed everywhere.
  - **The Sorts sheet** is beside Groups on the Groups page. A name changed there, or a grouping's where it has one row,
    is followed too; a check line about a sort now marks that page.

  The large mine (140,000 tasks), the release app, seconds:

  | | Before PP4 | PP4, two goes |
  |---|---|---|
  | An edit typed to written | 2.7 | 2.8, 2.8 |
  | Written and run | 3.8 | 3.6, 3.9 |
  | `stay, claim`, written and run | 3.2 | 3.3, 3.2 |
  | A strip and horizon at a time, written and run | 3.4 | 3.4, 3.6 |
  | `groups by` one value over another, written and run | 3.1 | 3.4, 3.6 |
  | `pick nearest`, written and run | 3.2 | 3.3, 3.5 |
  | Typed straight after a run | 5.8 | 5.8, 5.9 |
  | The whole path, 71,526 tasks, written out | | 0.4 on screen, 0.2 of it asked |
  | A new sort tried on all of them | | 0.2 |
  | A grouping of three, its tasks counted | | 0.1 |

  The task list is up in every edit timed after, so the groups' runs take 0.1 to 0.5 more than before. The spike took 0.65
  to try a sort and 0.9 to count a grouping.

  Each case is worked by hand in `tests/schedule_paths.rs`: a line sorted and grouped, a sort tried then saved the same, a
  field split 2, 3 and 3, and the dates of a unit that stays (0 to 10 h, 20 to 30, 30 to 40, 50 to 60) before and after
  the path, another unit's, the table and the calendar change. In the app: `--path-pad`, its PP4 part alone as `own:`, and
  `pathText.test.mjs`.
