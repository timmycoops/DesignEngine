# 0134 — Release logic: the dependencies read together, played on the pit before any equipment

Date: 2026-12-24 · Status: accepted (Tim, 2026-12-24: "Okay agree start the first piece", to the Dependencies page plan on
the Build Plan and its recommended answers)

Amends 0100 (dependencies as rules), 0122 (groups), 0130 (a scenario's parts) and 0132 (the Dependencies page).

## Why

Tim, 23 December: "The interaction of the dependencies is the actually the key to understanding which tasks will be
released when. In spry you would make more dependencies but I would like to think we could optimiser the logic to reduce
the number of actual dependencies created by looking at all rules and then we animate that logic to see what will happen
before we try and schedule it. If the tasks are released it's a schedule allocation thing."

On main the only way to see what the dependencies do is to run the whole schedule. A rule across strips at a named seam
makes no link where a block hasn't that seam, and says nothing. The standard dependency, a pit, strip, group and seam
finished before another pit's, takes two filters in two cells and a row for every pair. And it all relies on names
matching, which real reserves don't. The release logic below was tried first in a throwaway app.

## Decision

1. **Two stages, kept apart.** Release logic says what each task waits for and what is released together. It knows no
   equipment, rates or dates. The schedule then gives released tasks to equipment, as it does now.
2. **It plays on the pit, on the Dependencies page.** Each step takes everything released at that point. The page counts
   tasks released, not released and done, colours the pit by step, and shows what a picked block waits for. Lags and
   dates don't move a step, and the page says so.
3. **All the lines are read together, and only needed links are kept.** A link is dropped when others already force the
   same order. Links with a lag are always kept. The schedule must come out the same for every task.
4. **A line that adds nothing says so** and names the lines that cover it. It stays written, as it may matter once
   another line changes. Any line can be left out to see the pit without it.
5. **Gaps are filled, the same everywhere.** `strip +1` joins strip 3 to strip 5 when there is no 4. Where a block hasn't
   the seam that must be finished, the next seam up that exists stands in. Benches work the same way. The line says how
   many blocks were filled. A schedule that lost links this way can change when it is next run.
6. **Nothing is spatial.** Lines pair places by the table's levels and their order, never by distance.
7. **Lines are text, in the pad the paths use** (0133): counts, mistakes, guided choices and examples as there; the
   cursor's line drawn on the pit; two picked places become a line.
8. **Different pits can have different sets.** A set is a named page of lines, and each pit uses one. A pit is the level
   above the strip, or a grouping where the table has no such level.
9. **Lines that tie pits together are on a page of their own**, Between pits, shown for one pit at a time if wanted.
10. **A Names page handles names that don't match**: one shared name for any places at one level, which can change part
    way through a pit. Its order, top down, is the deposit's order that decision 5 fills gaps by. A line can use the
    shared name or the pit's own.
11. **Sharing groups with the paths is an option**: a line uses the paths' groups or one of its own, from the same Groups
    page, several names together too.
12. **The Dependencies table stays what is stored.** Every table made today opens as lines, and the table is a click away.
    Sets and names belong to the scenario and are copied with it.
13. **Changes are made by commands**, one undo each. Renaming a set, name or group is followed everywhere, and one in use
    can't be deleted.
14. **A loop is refused, naming the lines that make it** and showing the blocks on the pit.
15. **The file version moves from 7 to 8** in DP2, as an older build would ignore the sets and names.

And the plan's questions, as answered: where the seam that has to wait is missing, the next seam down that exists waits;
counting past the end of a strip's groups uses the nearest group and says so (DP2); finished is waste dug and coal mined,
not rehab, unless a line names its processes (DP2); shared names can start from a column of the reserves, and names typed
win over it (DP4).

Left out: leads (0100), anything by distance or overlap, pits whose tables have different levels, and choosing equipment.

## Workstreams

DP1 release logic; DP2 the engine (`before` lines, `strip +1`, gaps at every level, sets, names, commands, file version
8); DP3 the pad; DP4 the Names page. A PR each.

## Built

- **DP1, release logic** (branch `schedule/release-logic`). No file changes.
  - **Steps** (`zd_sched::release`). A task's step is the longest chain of waits before it. The links needed are found
    with it: a link goes when a chain of others already holds the same task back until the whole of the other is done. A
    link with a lag is always kept, and one a share of a task meets (a buffer) covers nothing. The search looks back a
    bounded way (100,000 visits a task); past it a link is kept, never wrongly dropped, and the page says on how many.
  - **Made with the tasks** (`Plan::release`), so a run waits on needed links only, and the check says how many are
    needed and which lines add nothing.
  - **Gap fill** in `across strips`: a block without the seam named uses the next one up it has; on the strip after, each
    block's own top waits. A seam no block has is said.
  - **The view** (`schedule_release`): the solids are sent once, the steps as binary, and a line left out is worked out
    without writing anything. It needs no units, rates or calendars. `schedule_release_why` says what a picked block's
    tasks wait for.
  - **The page.** Dependencies has two sheets, Rules and Release logic. Release logic puts the pit beside the page with a
    clock over it: play, a step back or on (← →), a speed, and every block coloured by its step. A line is unticked to
    try the pit without it, put back, or switched off in the table. The Rules sheet's links column says how many of a
    rule's links are needed.

  Tests, worked out by hand first: one strip of three blocks and two seams takes 4 steps, releasing 1, 2, 2 and 1 tasks;
  block 1 before block 3 on the upper seam makes 8 links of which 7 are needed, the new line covered by along the strip;
  a strip whose second block has no lower seam holds the next strip by its upper one, 1 block filled; a seam no block has
  is said; a loop has no release logic; every view is the same from what is kept as made afresh; and on the app's side the
  bytes read back, the counts on each step, what a line says, and which of a block's four tasks is shown.

  | Checked | Result |
  |---|---|
  | Same schedule, 448,000 tasks, 2,201,720 links or the 489,620 needed | every start and finish the same |
  | 1,120,000 tasks, 2,649,720 links | 1,273,620 needed, worked out in 0.18 s |

  On screen, the large mine (140,220 tasks, six made-up lines, 52.1 M triangles; RTX A1000, 2400 x 1317):

  | | Spike | DP1 |
  |---|---|---|
  | Links needed of those made | 274,028 of 805,022 | the same |
  | Opened, first time | 2.4 s | 1.7 s |
  | A line left out, back on screen | 2.2 to 3.2 s | 0.25 to 0.5 s |
  | Put back | | 0.3 s |
  | A picked block's waits | 0.2 s | 0.2 s |
  | Playing | 56 frames a second | 56 |

  Driven by `--release-logic <project.zdp>`, which checks the page against the engine on every line left out.

  Known limits:
  - Both test mines are one pit. Pits that wait on each other are DP2's, on a test mine made for it.
  - Where two layers hold the same solids (the blocks, and the table's own copy) and both are on, both play: 104 M
    triangles at 31 frames a second.
  - Gap fill is in `across strips` only, going by the order of the table's own seams or benches. The deposit's order, and
    gaps in strips and groups, are DP2.
  - A schedule that named a seam some blocks haven't may come out different when it is next run (decision 5).

- **DP2, one place before another** (branch `schedule/dependency-lines`). The file version is 8. No new screens: the lines
  are rows of the Dependencies table until DP3's pad.
  - **`before`** (`zd_sched::before`): everything in `from` is finished before anything in `to` starts. Each is a place
    by the table's levels, groupings and shared names (`pit: North; strip: 1-3; seam: Lower`). In `to`, `strip: +1` is
    the next strip there is and `same` the same block or group; `seam: to Upper` is down to a seam. A level left out
    above the first one named goes each with itself; one below it is all of them. `process:` in a place names its
    processes, else it is every one that digs or mines.
  - **Gaps**, the same for `before` and `across strips`: a missing seam that must be finished is the next up there is,
    one that waits is the next down, a strip without the group uses the nearest one, and no next strip is nothing to
    wait for. Each is counted and said on its line. Where nothing says what is above or below, the block is passed over
    and said.
  - **What is above what**: the table's own order where the pit has the seam, else the Names table's order, top down.
  - **Sets and shared names** are two tables of the scenario, copied, renamed and deleted with it. A rule's `set` keeps
    it to the pits using that set; no set is every pit. `schedule.save_set`, `delete_set`, `save_name` and `delete_name`
    are one undo each. A rename is followed everywhere, and one in use is not deleted.
  - **Fewer links**: a line links only the last tasks of one place to the first of the other, as the rest follow. Leave
    out a rule those relied on and the line's links are made again, so the pit without it is still right. A line that
    would still make over 5 million links is refused, saying to add the rules that order its tasks.
  - **The pit** (Show on the pit) shows both places whole, not only the tasks the links join.
  - Python and the AI script brief know the new tables and columns.
  - **Two looks fixed**: the check's "ready" is under the word Check, not over its icon; and **Zoom to released** on the
    clock takes the view to the blocks released on the step, then to the next place they are in, nine places at most.

  Tests, worked out by hand first, on three pits that don't line up (North with no strip 4 and a seam missing part way,
  South with other seam names that change again at its last strip, East on benches): 15 engine cases and 3 through the
  commands. One holds the thinned and the needed links against every pair, for every choice of rules left out. In a run,
  no unit starts a strip before the one it waits for is finished. `testdata/synthetic/several_pits.py` makes a mine of the
  same kind with solids (858 blocks), its links held to hand counts.

  | Checked, large mine (560,000 tasks in the engine) | Result |
  |---|---|
  | The same six lines as DP1 | the same 2,201,720 links, 489,620 needed, 3,513 steps, in the same time |
  | With a line for a seam before the next strip's | tasks made in 1.58 s, 1.43 s without |
  | The rule it relied on left out, links made again | 0.12 to 0.27 s |

  On screen, the same large mine as DP1 (140,220 tasks, 52.1 M triangles): the same 805,022 links and 274,028 needed;
  opened in 1.7 s, a line left out back on screen in 0.28 to 0.5 s, playing at 56 frames a second. The three-pit mine
  opens in 0.07 s and plays at 57. The bench presses Zoom to released and holds its places.

  Known limits:
  - `across strips` now uses the nearest group where the next strip hasn't the same one, which it passed over before
    (this record's agreed answer), so a schedule that uses groups may come out different when it is next run.
  - Until DP3's pad, a long `from` or `to` is cut off in its narrow cell on the Rules sheet; Release logic says each line
    in full.

- **DP3, the pad** (branch `schedule/dependency-pad`). Dependencies opens on **Lines**, with the pit beside it; Table and
  Release logic are the other two sheets.
  - **A line is written as it is said**: `North / 1-3 / * / Lower before South / S10 / * / OB`, `seam Lower before strip
    +1 / seam Upper`, `processes in order`, `top down`, `blocks 1 to n`, `strips 1 to n, to Upper`, `Drill > Blast >
    Dig`, `North / 5 waits until 2027-03-01`, `A then B, lag 50 %`. `group` sets the grouping for the lines under it,
    `off:` keeps a line without reading it, `#` is a note kept with the line under it. Every rule the engine has can be
    written, and every table opens as lines (`dependencyText.ts`).
  - **The path pad's editor and habits**: choices as it's typed, mistakes said on their line with the fix a click away,
    examples in the mine's own words, written on a pause once every line reads, one undo. What the two share of keeping
    text and table together is `padText.ts`.
  - **A page a set, and Between pits** (Every pit while there are no sets). A set's page ticks the pits that use it; one
    another set has can't be ticked and says which. Between pits can fade the lines of other pits. A line in a set for a
    pit that doesn't use it says so.
  - **After each line** what it makes: links, how many are needed, gaps filled, or that it adds nothing. What covers it
    is named by its line.
  - **The cursor's line on the pit**: what's finished first in orange, what waits in blue, and the rest laid flat as a
    grey footprint, as most of what a line ties is buried. Where a line has half the blocks or more, the rest stay up.
    Picking brings the whole pit back.
  - **Two places picked are a line.** Pick what's finished first, then what waits; the ticks say which levels it is
    named by (pit, strip and seam to start with, every block). One that ties two pits goes on Between pits.
  - **A loop** names its lines, marks each, and is shown on the pit in red. A line is drawn from the linked tasks alone,
    so units, rates and paths needn't be ready.
  - `schedule.set_dependencies` writes a set's lines, or those in no set, as one undo, the others left as they were.

  Tests: 4 through the commands (one set's lines written and the others left; the three usual rules kept as a set's first
  lines are written; a loop's lines and blocks by hand; picked solids as places) and 16 of the text, one of which takes
  every dependencies table in the engine's tests to lines and back. `--dependency-pad <project.zdp>` drives the page on
  the three-pit mine.

  | Large mine (140,220 tasks, 52.1 M triangles) | Result |
  |---|---|
  | The page opened | 0.5 s |
  | The first line drawn on the pit | 1.1 s |
  | Another line drawn | 0.07 to 0.8 s |
  | Turning, with a line drawn | 56 frames a second |
  | A line of 480,249 links written, linked and counted | 3.7 s, 0.7 s of it the pause in typing |
  | Undone | 1.0 s |

  Known limits:
  - A click while a line is drawn picks from the whole pit, as the blocks laid flat are only drawn so; it brings the
    whole pit back and the bar says what was picked.
  - A line picked on the pit names the pits' own words, not a shared name.

- **DP4, the Names page** (branch `schedule/dependency-names`). **Names** is a tab beside the sets' pages and Between pits.
  - **A name is a line**: `Upper: North / U; South / VU1, VU2; South / S70-S100 / K1`, its places set off by semicolons,
    each a row of the Names table. A place may leave out what's between, and a word two levels have is written with its
    level (`North / bench 1`). The lines' order, top down, is the deposit's order (decision 10). The editor, the choices,
    the mistakes and the writing are the pads' own (`namesText.ts`, `NamesPage.tsx`).
  - **What each pit stacks** is drawn under them: a column for each stretch of a pit that goes by its own words, joined
    where the names say two are one. A seam changing name part way through a pit is a column of its own. A seam pinching
    out isn't: that's a gap, which decision 5 fills. Coal seams want names and the partings between them don't; every
    bench does. Where every pit goes by the same words, nothing does.
  - **What has no name yet** is dashed there and red on the pit; click it and say what it is. The cursor's name is drawn
    alone with it, and Esc brings every name back, a colour each.
  - **Suggestions**, by the same word first, then by order: as many seams, with the same partings, between the same named
    seams above and below. Where no name could fit, new ones start from the fullest stretch's own words. Nothing is
    written until it's taken, one or all; what can't be matched is listed for the planner. Nothing looks at where a seam
    lies.
  - **A column of common names** in the reserves names everything in one click (`Upper: seam * where Common seam is
    Upper`). A place typed wins over it wherever its line is.
  - `schedule.set_names` writes the page as one undo. A name given another word for the same places is followed in the
    lines and sets that use it; one still in use isn't taken away, and it says where.

  Tests: 8 of the stacks, worked out by hand (`stacks_cases.rs`), 3 through the commands and the pit, 8 of the text.
  `--dependency-pad` takes South's names out on the three-pit mine (156 leaves red), names a seam by a click, takes a
  suggestion, and gives a name another word, followed in its lines.

  | Large mine (140,220 leaves) | Result |
  |---|---|
  | The page read, first time and again | 1.6 s, 0.2 s |
  | A name written, read again and drawn on the pit | 5.0 to 5.7 s, 0.7 s of it the pause in typing |
  | Turning, with the names drawn | 56 frames a second |

  Known limits:
  - Where the table has no partings, seams are matched by their count and order alone, so a suggestion is one to look at.
  - A seam that splits (VU1 and VU2 for U) isn't matched by order, as the counts differ: it's listed to be named by hand.
  - At most 60 stretches are drawn; the pit shows them all.
