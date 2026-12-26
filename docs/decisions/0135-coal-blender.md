# 0135 — The coal blender: what products a scenario's coal makes, the most it allows and what the plant can run

Date: 2026-12-25 · Status: accepted (Tim, 2026-12-25: "I agree with the draft for the blender", to the Coal blender plan
on the Build Plan and its recommended answers)

Builds on 0100 (the scheduler, its blender agreed in principle) and 0111 (fraction sets). Amends 0130 (a scenario's parts).

## Why

A schedule says how much ROM coal comes out and when, not whether it makes a saleable product. Comparing scenarios on ROM
tonnes alone can pick the wrong one, as the better schedule may be the one whose ash blends.

## Decision

1. **It reads a scenario's output and changes nothing in it.** Choosing blocks to suit the blend is the optimiser's, later.
2. **Products and the plant are the scenario's own; washability is shared**, an input any scenario may pick.
3. **A source is the coal of one seam in one period**, unless other levels or a grouping are picked. Its washability is
   its blocks' curves weighted by mass.
4. **Washability is a table**, a row a density fraction, read top down, the first curve that fits. A default is allowed
   and its tonnes are counted.
5. **The curve is checked against the reserves' own ash**, and dilution goes in as stone at its own ash.
6. **The ideal** is the most product the coal allows at the specs, by linear programme (HiGHS).
7. **The campaign plan** is what the plant can run, at the same efficiency, so the gap is the cost of campaigning.
8. **Coal always adds up.** A spec no coal meets makes no product, and is named.
9. **Every answer shows its reason**: the spec that held a product back and what easing it by one is worth.
10. **Qualities that don't blend by simple averaging** (CSN, fluidity, HGI) are averaged by mass and marked approximate.
11. **It has its own page**, Blend, beside Output, its results marked out of date when an input changes.
12. **The reserves' clean coal stays as it is**, a quick estimate by block.
13. **The file version moves from 8 to 9** with the new parts.

A month is the shortest period blended. Coal may bypass the plant where a source says so. Rail and port limits wait for
CB4. Left out: scheduling to the blend, circuits by size, prices and costs.

## Workstreams

CB1 the ideal, in the engine; CB2 the Blend page, after a prototype; CB3 the campaign plan, which needs Tim's campaign
rules; CB4 the plant and stockpiles; CB5 the flowsheet and comparing. A PR each.

## Built

- **CB1, the ideal, in the engine** (branch `schedule/blend-ideal`). No new screens: Python and the command run it.
  - **`schedule.blend`** blends the coal of a scenario's run, a period at a time, and writes three tables the scenario
    owns: `blend products` (tonnes, qualities and what held each back), `blend specs` (what each came to, and the tonnes
    easing it by one adds) and `blend coal` (each source into each product, rejects and not placed). Run again it
    revises them, in one undo. `s.blend("Base")` reads them in Python.
  - **Three tables.** *Products*: a row a spec, with a rank and the plant's efficiency. *Feed*, added to the plan's list:
    which processes dig the coal, the field fed, its stone, the reserves' own qualities, what a source is kept apart by
    and what may bypass. *Washability*. A new scenario isn't given them; `schedule.make_part` or `schedule.set` does.
  - **A block's own fraction set is read first**, where it holds tonnes; the Washability table is for the rest.
  - **Curves cut at different densities** are mixed on the cuts they all share, and it's said how many sources that was.
    Nothing says how a coarse curve's fraction splits at a finer one's cut, so none is made up.
  - **More than one cut a source.** The programme takes each fraction from the light end, never a heavier one further than
    a lighter one, so a source may go to two products at two cuts. No plant makes more than it says.
  - **One programme a rank**, not one a period: the first rank's tonnes are found, held, then the next's. Two products of
    one rank are made the most of together.
  - **Whether it's old** is told by what its inputs hold, so a rename isn't a change (`schedule_blend_state`).
  - **HiGHS** (`highs` 2.4, 0100) is built from source, one thread a programme, periods side by side. Building it needs
    CMake and libclang; nothing extra ships.

  Tests: 15 in `zd-sched` and 6 through the commands, tonnes held to a part in a million and coal adding up to a part in
  a billion. The plan's hand answers: 166.7 kt at 14 %, 71.0 kt at 10 %, 40 and 30 kt of two products. A scenario over
  two months by hand, a loader across the month's end: 28.64 and 6.2 kt, then 13.28 and 7.4. A second solver, kept for the
  tests alone, agrees on 300 made-up cases.

  | Made-up big mine | Result |
  |---|---|
  | 48,000 blocks of coal, 48 sources of 12 fractions, 60 months, 4 products, 5 qualities | blended and written in 2.0 s |
  | Whether that blend is out of date | 8 ms |
  | One big month: 60 sources, 12 fractions, 4 ranks | 0.3 s |

  On that mine the second and third products come out at none: the first, made the most of, takes all the light coal.
  Ranks say what is made first, not how to share, so a planner after both gives them one rank.

  Known limits:
  - Tried on made-up coal only. No real washability has been read, and no real pit blended.
  - A grouping renamed is followed in Feed, not in Washability, as that is shared; the blend is refused naming it.
  - The app lists the three result tables under the scenario's results; the Products, Feed and Washability parts have no
    page until CB2.
