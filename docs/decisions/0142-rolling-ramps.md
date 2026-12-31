# 0142 — Rolling ramps: a ramp kept in the pit by a line of the dependencies, made from the reserves

Date: 2026-12-30 · Status: accepted (Tim, 2026-12-30: "Yep that's it, write up the plan, dig side first", then "Yep agree with those, start
on the ramp engine"). Rolling ramps plan on the Build Plan, RR1 to RR5.

Builds on 0134 (dependencies as text, release logic, places matched by the table's order) and 0111 (levels).

## Why

Where a ramp goes decides what's dug when, and how far everything is hauled. Designing one in solids for every option is slow. The reserves
already have the strips, blocks and benches, so a line of the dependencies can keep a ramp standing in them, and moving the ramp is changing the line.

## Decision

1. **No solid is cut.** A ramp is whole pieces of the reserves left standing: each strip is dug a bench deeper at each block along
   the ramp. Stepped benches are enough for the schedule; a smooth ramp is designed only for the option picked.
2. **A line of the dependencies**: a rule `rolling ramp`, its name in `ramp`, its way down in `down`, kept to pits and strips by `where`:
   - `blocks 1 to 7`: a bench a block;
   - `blocks 5 to 2, then back 3 to 5`: a switchback, one turn at most;
   - either with `, at 10 %`, or `from block 1 east, at 10 %`: by the grade, from the blocks' own solids.
3. **It rolls with the strips.** What's left standing in a strip waits until the next strip has dug everything it digs down to the same bench.
4. **The last strip's ramp stays**, the final way out, and what's left under it is reported by process.
5. **Two lines are two ramps**, and a strip digs only what both let it. One line can hand over to another from one strip to the next.
6. **Ramp ground goes by its ramp alone**: along the strip, across strips and before leave it out, and say how much.
7. **A block a strip hasn't** is stood for by the nearest it has, counted and said. Benches are matched by the table's order, never by
   height; nothing goes by how near two blocks are.
8. **Something with no way out warns and is listed.** Nothing stops for it.
9. **The file version moves from 23 to 24**, as an older build would refuse the rule.

A ramp that can't be is refused, with what to write instead: too few blocks for the benches, a grade that doesn't reach the floor, a way the
strips don't run, a level named Bench (read as the blocks, 0111), a loop, with both lines named, and **a table whose order down a block isn't
its solids'**: every bench would wait for the wrong one.

## How it's worked out

`zd_sched::ramps` marks each piece as dug with its strip, standing, or staying, before any task is made. By blocks, the pit's benches from
the top are given a block each. By grade, a piece is dug from the first block whose far end is far enough down at the grade for the piece's
floor, measured along the strip. The waits are ties, so they cost little however many pieces are on each side.

A piece waits for *all* the next strip's own digging down to its bench. The plan said that bench and the one above it. This way is simpler, and
safe where a block hasn't one of those benches; the release steps on the plan's mine are the same.

**The way out** (`way_out.rs`) looks at each piece as its digging starts and ends. A truck goes along the strip a step of the ramp at a time,
and across to the next strip on the same bench, until it's on ground nothing has been dug from. Where seams subcrop or pinch out, two floors can
be level and still be places apart in the stack, so with solids in the project a truck also gets between two floors no further apart than the
grade over a block's length (10 %, or the ramp's own where that's steeper).

It's shown twice: on the check, dug as early as it's released, and on the run, by the run's own dates.

## Built

- **RR1, the engine** (branch `schedule/rolling-ramps`): the above, by command, Python and CSV. The check has two lines, "Rolling ramps" and
  "A way out for trucks, dug as it's released". The dependencies pad shows a set with a ramp in it but can't write one yet (RR2).
- **RR2, the line and the pit** (branch `schedule/ramps-on-the-pad`):
  - **The pad** reads and writes a ramp as a line like any other (`rolling ramp West: blocks B1 to B5`, `… from block B1 east, at 8 %`, `…, then back to B2`),
    with choices, mistakes on the line and one undo. After it: the pieces left standing, the steepest grade (marked past 10 %) and strips filled by the
    nearest; above it, where the steepest is, its tallest step and what stays for good, and buttons to give it a grade or turn it back.
  - **From the pit**: two blocks picked, Write a ramp down to it. A ramp is left in every strip, so which strip each was picked on doesn't matter.
  - **On the pit**, in Release logic by step and in Play by date, for a run or a case: ramp ground orange from when its strip is started until it's dug itself,
    the coal in it brown; the trucks' way out from every block being dug as a blue ribbon a road wide (26 m, or 0.4 of a shorter block); a block with none
    red. A caption counts them. Ramps in either takes them off. A report's pictures leave them out.
  - A picked piece that stays says which ramp leaves it. With the cursor on the line, what stays has its own colour beside first and waits.
  - `schedule_ramp_ground` and `schedule_way_out` answer the view and write nothing. In Play both go by the dependencies as they are now and the run's dates.
- **RR3, options side by side** (branch `schedule/ramp-options`):
  - **A ramp moved is a change in a case** (0137): on the line's `down`, by a number of whole blocks along the strip, to another first block with the
    rest of the line as written, or to a whole new way down. By a per cent is refused. A lever's low and high can be a block either way.
  - **Ramp options…** on the Cases page, or Try other first blocks… on the ramp's line, tries every first block both ways along the strip: what each
    leaves standing, its steepest grade and tallest step, and why one doesn't fit. It makes a case for each one ticked, in one undo. Run cases ranks them.
    Nothing picks a ramp: the planner does, from the figures.
  - **Figures a run**: when each strip's ramp stands and what's in it, a process at a time, what the next strip lets go apart from what stays for good; the most
    coal in ramps at a month's end and month by month; the coal left under the last ramps; and the pieces dug with no way out. They're in
    Cases, Compare and the report (a Ramps section on its page and in its workbook, left out where the scenario has none).
  - Cases that leave different coal say so by the finish, as one that leaves more has less to dig.
  - The file version is 25: an older build would misread a case that moves a ramp.

- **Two faults a real pit showed** (31 December 2026, branch `schedule/seams-by-solids`):
  - A strip whose block numbers double back along it gave a grade of trillions of per cent. Now it has none, and the line, the check and the pad say
    which block is back past which, and how many more strips do it. A strip doubles back where a block's far end is short of the middle of the one before.
  - In benches down a dip, a lower seam's bench up the dip is over an upper seam's bench down it. A ramp took that for a list out of order and refused.
    Seams are now judged whole, by their tops and their floors.

- **Blocks kept level, and the way out off a strip's end** (31 December 2026, branch `schedule/blocks-level`; Tim: "Go by benches, show me the PIT B
  results first", then "Yep build both"):
  - **A line of its own**, `blocks level within 1 bench` (rule `blocks level`, the number in `within`): a bench of a block waits until the blocks beside
    it along the strip are dug to within so many benches of it. Off unless it's written; the number is the planner's; any level under the block will do
    (`within 1 seam`). It goes by the table's benches in their order, never by height or distance.
  - How deep a block is by a piece is the lowest bench of anything down to there, as down a dip a lower seam's bench can be over an upper seam's. A strip's
    own digging and its ramp ground are kept level apart, as they're dug apart. A block without the bench asked for isn't waited for.
  - **The other lines come first.** Where one wants the opposite, the link would make a loop, so it's left out and counted on the line and in the check. They're
    left out from the top bench down, each looked at in an order of the tasks kept as links are added (`level.rs`), so a big mine isn't searched a link at a time.
  - **Off a strip's end**: a truck was let off the end only from the pit's first bench, so where the surface isn't flat an end block starting lower had no way
    out by itself. Now it's by height under that block's own surface, no more than a truck climbs over the block. With no solids it's that block's own first piece.
  - The file version is 26: an older build would refuse the rule.
- **Down both ways** (31 December 2026, branch `schedule/ramp-both-sides`; Tim: "dig both sides"): a ramp that starts part way along a strip goes down behind its
  start too, the other way from the same place, a bench a block or at its grade, to the end of the strip. So the strip is dug on both sides of the ramp's top and
  each side has its way out up to it. It isn't refused where the strip is too short that way: what the ramp doesn't get down to there stands, as it all did.
  Its steepest grade is the worse of the two sides. Digging everything behind the start straight down was tried and left more stuck, with no road into it.
  - **A switchback stays one way**: its way back runs under what's behind its start, so digging there first leaves a hole with no road.
  - **Out over the side of the pit**: the first and last strips have ground that's never dug along their outer sides, so a truck gets out over them by the same height
    as off a strip's end. Before, once every block of the last strip had its thin top piece dug, the whole pit was said to be stuck with the ramp's top only a step down.
  - A schedule with such a ramp changes when it's next run. Nothing in the file does.
- **RR4, hauls up the ramp** (31 December 2026, branch `schedule/ramp-hauls`; `climbs.rs`): where the scenario has roads and truck speeds (0139), a load out of a
  pit with a ramp goes up what's standing as its digging starts, so cycle times, trucks and costs change as the ramp rolls.
  - **The way up** is by the way out's own rules for where a truck can go: from under the piece being dug, block to block between their middles on the floors they're
    dug to, out at the surface or off the edge, over the ground to the nearest road at that level, then the roads to the dump as before. Each step goes at the truck speeds
    for its own grade. One steeper than the ramp's, as from strip to strip where they're narrow, takes as much road as that grade needs.
  - **The dump settles which way.** Each way out a road comes to is tried with the roads on from it, so with two ramps each load takes the one that suits its dump. A road drawn
    to the block's own level still counts and the quicker is taken. A typed cycle time still wins.
  - **With no way out nothing stops.** Where a piece is dug past everything beside it, the truck first climbs out of that cut at the ramp's grade and goes on from the floor the digger is
    on. Where that's stuck too, the load is taken straight up to the block's own top at the ramp's grade, and its way says so.
  - **The check** says loads go up the ramps, and warns where no road comes within 5 m of the level of a pit's top: nothing is hauled up that ramp then, and it's as before.
    Before a run nothing says what's standing, so its average cycle takes each block straight up at the ramp's grade.
  - **The Hauls page** has the ramp as a leg of its own (`Rolling ramp, up 10.0 %`, then `Over the ground`), drawn on the pit with the rest. Where a digger could tip, and the run
    against the best, work the pit out again from the run's own dates and come to the cycle the run used.
  - Nothing in the file changes, and no road has to be drawn for the ramp. A schedule with a ramp and roads changes when it's next run.
- **RR5, a ramp up the dumps** (31 December 2026, branch `schedule/ramp-dumps`; `dumps/ramps.rs`): the pit's ramp turned over, worked out by the same code with the
  lifts counted from the bottom and the heights turned over.
  - **A row of Dump releases** with two new columns: `ramp`, its name, and `up`, its way up, in the words `down` takes (`blocks 1 to 7`; `blocks 5 to 2, then back 3 to 5`;
    `from block 1 east, at 10 %`). `dump` keeps it to dumps and strips. A ramp's row waits for nothing else: a release goes on a row of its own.
  - **What it leaves open.** Each strip is filled a lift higher at each block along the ramp. The room over it opens once the next strip, in the dumps table's order, is
    filled to the same lift, so the ramp is buried as the dump moves on. The last strip's stays: its room is taken off what the dumps hold, and said.
  - **Other releases leave the ramp's room out**, or a strip that waits for the one before it to be full would wait for ever.
  - **It needs a strip, a block and a lift level**, in that order, the last three of the dumps table's.
  - **A way up is looked for, never enforced**: the run says how many dump blocks were tipped in with none, and that a release with `strip: same; lift: -1` fills each strip a lift at
    a time, which is what keeps blocks side by side from getting too far apart.
  - The Dumps page has **Ramps up the dumps** under its releases, with what each leaves open and its grade, and **+ Ramp** starts one that fits. A case may change its way up.
  - The file version moves from 26 to 27, as an older build would refuse the columns.

Tests, by hand, pieces and links exact: two strips of three blocks and benches (3 pieces standing, release steps 3, 5, 3, 2, 2); the mine the plan was
drawn on (126 pieces and 3,066 links, 252 with two ramps); 10 % the same as a bench a block at 10 m over 100 m, and 5 % a bench every two; more than 40 straight
and turned ramps, all finishing with a way out; a hole two benches deep named; floors level across a pinch-out let through and the same 25 m
lower not; the seams out of order refused; and the same small mine on real solids through the commands. For RR2: the way out drawn agrees with the check at
every step, its stretches and ends by hand; the ribbon's area by hand; and a screen check (`--rolling-ramps`) on a made-up pit of four strips of
eight blocks and five benches, 40 pieces standing and 10 of them for good, which works out by itself at 24 dates of a run what has no way out and finds the same.

Timings, release build, a made-up mine of 140,220 pieces in 50 strips: a ramp adds 0.2 to 0.3 s to a check of 1.55 s. The first after opening the
project also reads the solids.
RR2, the same mine, a ramp of 31,497 pieces: the ramp ground 51 ms, the way out 5 ms at most with 1,708 blocks being dug at once (mostly 13 to 20 ms by the time
it's drawn). Release logic opens in 1.6 s and the ramps are on it 0.1 to 0.2 s later. Playing: 54 frames a second before the ramp line, 54 with ramps
on show and 54 with them off, 44 M triangles drawn. A ramp line written is on the page in 6.3 s the first time, as every solid's floor is read, and in 4.3 s when
changed after that, 0.7 s of it the pause in typing: what any line takes there (3.1 to 4.5 s), nearly 2 s of it the check, so not the second aimed for.
RR3, the same mine, blocks B1 to B40: every first block both ways tried in 1.4 s (198, 120 of them fit), and eight cases of them run in 4.8 s, about 0.6 s
each. Tested by hand on three strips of five blocks and three benches: 9, 15 and 18 pieces standing from blocks 1, 2 and 3, the other way the
same; a ramp moved digs what its line typed in digs, to the last digit; each strip's dates and amounts against the run's own output. Blocks level, by hand: three blocks of three benches (8 links within one bench, 4 within two, none within three); a block that starts a bench lower; one line
that wants the opposite (1 link left out); a ramp's own ground apart (9 links); random links against a plain search. On the made-up pit of the screen check
the same ramp has 8 pieces found stuck over 24 dates without it and none with it, worked out again apart from the engine, for 4 % more hours. On the mine of 140,220 pieces it makes
267,885 links and adds 0.14 s to a check of 2.7 s. On a real pit benched at 4 m, a 10 % ramp from nine starts in four scenarios, within one bench: 24 to 98 pieces stuck from seven of the starts and 460 to 575
from the other two, which was the way out's fault, not the ramp's (below); about 6 % of the links left out.
Down both ways, the same nine starts in the same four scenarios: 1 to 102 pieces stuck within one bench, 152 to 497 within two (one scenario), 239 to 1,293 with no line.
Against one way with the same way out, stuck pieces are much the same (at most 98 one way, 102 both ways in one scenario), with less coal held in the ramps and left under the last.
The screen check makes seven cases
on its made-up pit and finds the coal left under the last ramp as worked out by hand, 280,000 to 490,000 t.

RR4, by hand, minutes to a billionth: eight loads on two strips of three blocks and three benches, one of them strip 1's own ramp ground going up strip 2's once that has dug past it; the ramp's
legs there and, where the roads back are quicker another way, down it empty; a hole with no way out; a drawn road quicker than the ramp; a road that comes to only part of the
top; and strips 50 m apart. On four strips of nine blocks and four benches, every load of a run is set against every way there is tried in turn. Through the commands on solids, every load's way, dump and share of
the best come back to the cycle the run used. The screen check hauls its made-up pit's waste for 100 days and reads each digger's way on each of them.
Timed on 139,315 pieces, 50 strips of 40 blocks and 70 benches of 2 m with a 10 % ramp in each, ten diggers' waste to 10,000 dump blocks open all the time: the ways up add 0.15 s to a check of 6 s
(the ramp's own links, as below), and a run takes 16.6 s against 8.4 s for the same mine with no ramp and a road at every block, half of it asking after every dump. The first go took 38 s: a way up now adds up kept
minutes between blocks, and a piece dug works out again only those beside it. The large mine with roads and no ramp is as it was (2.7 and 5.3 s).

RR5, by hand, hours to a billionth: two strips of three blocks and three lifts, all fifteen fills in order with their hours, the ramp's room opening at 110 and 130 h and 30,000 m³ of the last one's
never; the same with each strip waiting for the one before; lifts of unequal height at a grade; one dump of two; a switchback; two diggers on four strips of eight blocks, four ramps, every load with a way up. For
nine ways to write a ramp on two sets of heights, what's left open is what the pit's ramp leaves standing turned over, piece for piece. Through the commands on solids, a pit and a dump that just fit each other
fill to the last cube, a solid deleted is read again, and a case that moves the ramp is the scenario written so, to the last digit. The screen check builds a dump of 160 blocks beside its pit and finds by the
fill dates that nothing is tipped over a ramp before the next strip is as high.
Timed on 10,000 dump blocks in 100 strips and 280,000 tasks, ten diggers: checked in 2.0 s and run in 0.93 s with a ramp in every strip, 2.0 and 0.96 s without.

Known limits: a switchback that starts part way along a strip leaves everything behind its start standing until the next strip is dug, as its
way back runs under there. On that made-up mine a turned ramp in the middle warns of 9,914 pieces,
as its overburden is one piece up to 120 m thick and is a wall beside a block not dug yet.
Up the dumps, strips are buried in the order of the dumps table, with no word to turn it round. A dump block no waste line names is never filled, so the ramp's room in the strip before it may never open.
Where a ramp moves from one strip to the next the wedge between them isn't counted. A load's cycle time to a dump goes by the roads to it as before, not up the dump's ramp, which isn't drawn on the pit in a colour of its own.
A haul up a ramp has no speed limit or rolling resistance of its own: the truck speeds for its grade are all there is. It goes by the middles of the blocks, so a ramp's bends and
the width of a road aren't in it. A load keeps the way that stood as its digging started. Coal's cycle times are still typed.
A ramp with no line along the strip beside it makes many more links there (3.2 million, a check of 7.6 s), as each piece waits for every block it's behind.
With no `blocks level` line nothing holds a strip's blocks level, so a run can put a digger in a hole a ramp doesn't reach: it's shown red, never stopped. The line goes along a strip, not across: what's
still stuck with it is mostly between strips. The finer the benches the more it shows: a row a seam hides it.
A case's and a report's steepest grade don't say a strip that doubles back was left out.
