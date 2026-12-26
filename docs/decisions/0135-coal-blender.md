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

- **CB2, the Blend page** (branch `schedule/blend-page`; the prototype agreed on 26 December, with two answers: keep it
  automatic, and add a highest cut density per product).
  - **A Blend tab** between Output and Play, marked blended, old, refused or off. *Result*: the coal by period as bars or
    rows, or a quality against its limits; a card a product with its tonnes, each limit edited there, what it came to,
    what holds it back and what easing it by 0.1 adds; where each source's coal went, by density for the one picked; and
    the checks. *Products* and *Feed* are edited in place, and Washability has a page under Inputs, a curve at a time.
  - **Blended by itself** after the run or the edit that put it out of date, one undo with it (`blendNext`). An undo never
    sets it off. A product half typed in waits for its limit. A blend already old as a project opens waits for its page.
    A scenario says *Automatic*, *By hand* or *Off* (`blend` in `schedule.set`).
  - **A highest cut** on Products, blank for no limit: nothing denser washes into that product. A cut the washability
    hasn't got is read as the next one down, and it's said. What the limit costs is the tonnes it makes without it. It
    doesn't apply to coal that bypasses the plant.
  - **Raw quality is checked** against the reserves' own, where Feed names a field for it: within one, or for a quality
    under five within a tenth of it. `clean` on Feed names the reserves' own clean coal, to compare with only.
  - **A fourth table**, `blend fractions`: each source's fractions into each product. File version 10.
  - **Write a CSV** and **Copy for Excel** give a row a period. An Excel file of its own isn't written.
  - `schedule_blend_view` gives the page a period at a time from the tables the blend wrote; the page only adds up.

  Tests: 8 through the commands and 12 of the page's own sums and rules. `--bench --blend` makes a pit of four seams and
  170 blocks and drives the page through all of it: a run and its blend in 0.11 s, a limit changed and shown in 0.14 s.

  Known limits:
  - Still tried on made-up coal only.
  - What easing a limit adds is the slope where it stands, so it's a guide for a small change, not a forecast for a big one.
  - A curve is added, or its densities changed, on the Tables side; its page edits masses and qualities.

- **CB3, the campaign plan** (branch `schedule/campaign-plan`; Tim's rules, 26 December: "Each plant would
  be different but we can default a 1.45. shortest campaign would be 1 day let's say and let's say you would change 4
  times at most"; then, on the prototype of the page, "build the page as pictured, limits over the month").
  - **A Plant table**, the scenario's own: a row a standard density, and on any one row the shortest campaign in days, the
    most density changes a month and one or two products a wash. A new one is 1.45, 1 day, 4 changes, one product. A
    scenario has one plant. With none, only the ideal is worked out.
  - **Feed groups**, a column on Feed: what the plant washes together, by levels, fields or groupings, or the sources by
    name, `Rider + Upper; Middle + Lower`, which needs no grouping and no new run. Blank, each source is its own.
  - **The plan** is worked out with the ideal, to the same specs and efficiency. A campaign is one group at one density
    into one product, or two where the sinks are washed again heavier. A group's coal is fed as it's mixed, never the
    better part of it first. Coal that may bypass is its own pile in its group.
  - **Limits are met over the period**, mixed on the product's stockpile, not by every campaign.
  - **A period's coal is washed evenly through it**, as the plant has no rate until CB4: 48 kt over two days is 24 kt a
    day, so a day's campaign is 24 kt. A group with less isn't washed, and it's said.
  - **Changes** count against the month: a change between two periods goes to the later, and each period starts where the
    last could end, so a density runs on across a month's end. A period longer than a month has a month's changes for each.
  - **The gap is split in two**: what the plant's densities cost, with no campaign rules, and what the rules cost after.
  - **Written** beside the ideal, in `Plan` columns of `blend products`, `blend specs` and `blend coal`, and a row a
    campaign in `blend campaigns`: its group, density, dates and what it made. File version 11.
  - **On the Blend page**, only where the scenario has a plant; the page offers one otherwise. *Result*: the ideal pale
    beside the plan by period; the plant's campaigns as a Gantt, a row a feed group, with its density along the top; a
    card a product with the plan's tonnes, what its densities and rules each cost, and its limits for both; the campaigns
    as rows; coal too little to wash, with the way to put it with other coal; the coal's table in the plan. *Plant*: the
    densities and rules, the coal washed together, and what the run makes with it. The CSV has the plan after the ideal.
    The parts are in `BlendPlan.tsx`, what they share with the page in `blendKit.tsx`, the sums in `blendSums.ts`.
  - **How it's solved**: which campaigns run by whole-number programme, a rank at a time, then the fewest campaigns and
    densities; the tonnes after, exactly, with those held. The choice is within a part in ten thousand of the best.

  Tests: 11 in `zd-sched`, 1 through the commands and 7 of the page's own sums, by hand: two products from one wash, 40 and 30 kt; 45, 37.5 and 24 kt
  with 2, 1 and no changes; a group under a day left out, then washed in a group with another. A second solver, kept for
  the tests alone, agrees on 60 made-up cases of two months.

  `--bench --blend` also adds a plant to its pit (planned and shown in 0.17 s, 83 campaigns over 17 months), leaves coal
  under a four-day campaign unwashed and says so, washes seams in pairs, sets two densities and two products a wash, takes
  the plant off and undoes it all.

  | Made-up, 1 day the shortest | Result |
  |---|---|
  | The big mine above, 12 feed groups, one density, 60 months | ideal and plan written in 3.2 s |
  | 60 months, 24 groups, 4 products, 1 density | 0.8 s |
  | 60 months, 8 groups, 4 products, 3 densities | 2.7 s |
  | The same, two products a wash | 16.8 s |

  Known limits:
  - Made-up coal only, still.
  - Three densities with two products a wash and four products is slow, as above.
  - A campaign's dates are the plant's. They don't wait for its coal to be dug within the month.

- **CB4, the plant's hours, its piles and the trains** (branch `schedule/plant-stockpiles`; the page's picture agreed on 26
  December: "build CB4 as pictured, run on until piles are empty").
  - **On the Plant table**: a feed rate in t/h, a calendar picked from the shared ones as a digger's is, and the moisture of
    the ROM coal, the products and the rejects. A new plant has 800 t/h, 9 %, 10 % and 20 %. Shared downtime that names
    `Plant`, or its calendar, takes its days. With no feed rate the plan is CB3's, and nothing here is worked out.
  - **A Stockpiles table**, the scenario's own: a pile a feed group (ROM) and a pile a product, each with what's on it at the
    start and its room, blank for none and no limit, and one figure for the most railed a month, all products together. A ROM pile
    may be named by its group or by the coal in it. File version 12.
  - **Months are worked in order**, each starting with what the last left. A group's coal is mixed on its pile. Coal the
    hours can't wash waits. A pile over its room is washed first, before better coal elsewhere; the pit isn't held back, so
    a pile may end over its room and it's said.
  - **Trains** take first what a product's pile has no room for, then by rank. No more is made than the piles and trains take.
  - **After the pit** the plant runs on until the piles are empty. From the last period coal is dug in, the last of a pile is
    washed however little there is. Coal that meets no spec stays, and is what's left at the end.
  - **Moisture** goes on tonnes, not on qualities. The ideal's tonnes are at the same moistures.
  - **Three more tables**: `blend plant` (hours, washed, what held it back: Hours, Coal or Trains), `blend piles`, and `blend
    balance`, every tonne in and out with its solids and water.
  - **On the Blend page** (`BlendRun.tsx`, sums in `runSums.ts`): coal washed against its hours, the ROM and product piles, and
    what held it back, by period; piles over their room; what hours, piles and trains cost each product after its
    campaigns; each product's pile; the mass balance; shutdowns on the Gantt. A *Stockpiles* sheet, and the rate, calendar
    and moistures on *Plant*. The CSV has them after the plan. A pile whose coal is now washed apart is refused by name and
    offered to be taken out.

  Tests: 10 in `zd-sched`, 1 through the commands and 9 of the page's own sums, by hand: 100 kt then 20 kt dug at 72 kt a
  month washes 72 then 48; ten days down leave 48 kt; 70 kt a month of product behind 20 kt of trains takes four months; 10
  kt of coal at 10 % moisture makes 7.2 kt at 12.5 % and 3.6 at 25 %. Tonnes are held to 0.1 t, or 13 t where the choice of
  campaign is within its part in ten thousand.

  `--bench --blend` gives its pit an 800 t/h plant and a shutdown (planned and shown in 0.5 s, 21 months, 4 of them past the
  pit), gives it piles and trains, washes two seams together and apart, and takes the rate off again.

  | Made-up, 1 day the shortest | Result |
  |---|---|
  | The big mine, 12 groups, one density: 4,500 t/h | ideal and plan written in 4 s |
  | The same at 800 t/h, which runs on to 2055 | 6 s |
  | 60 months with piles, 4 groups, 1 density | 2.0 s |
  | 60 months with piles, 8 groups, 1 density | 4.1 s |
  | 60 months with piles, 8 groups, 3 densities | about 31 s |

  Known limits:
  - Made-up coal only, still.
  - Each month is worked on its own, with no look ahead. Where a better product's pile is full and a lower one's has room, coal is
    washed into the lower one rather than kept.
  - Many groups with several densities is slow, as above: months follow each other, so they can't be worked side by side.
  - A period's coal is all there from its start, and coal on a pile at the start is taken to be as the first of that coal dug is.
