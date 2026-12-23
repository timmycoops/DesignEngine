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
