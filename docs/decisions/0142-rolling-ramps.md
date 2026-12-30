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

Tests, by hand, pieces and links exact: two strips of three blocks and benches (3 pieces standing, release steps 3, 5, 3, 2, 2); the mine the plan was
drawn on (126 pieces and 3,066 links, 252 with two ramps); 10 % the same as a bench a block at 10 m over 100 m, and 5 % a bench every two; more than 40 straight
and turned ramps, all finishing with a way out; a hole two benches deep named; floors level across a pinch-out let through and the same 25 m
lower not; the seams out of order refused; and the same small mine on real solids through the commands.

Timings, release build, a made-up mine of 140,220 pieces in 50 strips: a ramp adds 0.2 to 0.3 s to a check of 1.55 s. The first after opening the
project also reads the solids.

Known limits: a ramp that starts part way along a strip leaves everything behind its start standing until the next strip is dug, so a ramp in the
middle of a pit holds back the far side; digging both sides of it is still to be decided. On that made-up mine a turned ramp in the middle warns of 9,914 pieces,
as its overburden is one piece up to 120 m thick and is a wall beside a block not dug yet. Hauls don't go up the ramp yet (RR4).
