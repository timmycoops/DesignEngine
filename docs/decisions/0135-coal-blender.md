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
- **CB5, the flowsheet and comparing** (branch `schedule/flowsheet-compare`; the picture of 27 December). Two more sheets on
  the Blend page, Flow and Compare. Nothing new in the engine: both are sums of what the page already reads back.
  - **Flow** draws the coal from the pit to the trains over a period or the whole run: dug, ROM piles, washed, made and railed,
    a ribbon as wide as its tonnes and every period to one scale. A pile says what's left on it. A picked box gives its
    figures: a seam's products and rejects, a pile's start, in, out, end and room, the plant's hours and densities, a
    product's qualities against its limits and which seams it came from. The period is the one Result is on.
  - With no feed rate nothing waits, so it has feed groups in place of piles and ends at product; with no plant it's the ideal.
  - **Coal sold past the plant** goes round it: what's off a pile less what its campaigns took, and what's made less what they
    made. The ideal doesn't keep the two apart, so there it's all drawn through the plant.
  - Past eight seams or feed groups, the seven biggest over the run are drawn and the rest as one, the same ones each period.
  - **Compare** has a column a scenario and a row a figure: coal dug, each product, product in all, product from what was
    washed, plant hours used, the most coal waiting, the periods to wash it all, and the first-ranked product by the end of the
    first year. Under each is its difference from one scenario, the first unless another is picked. Then each product by
    period, that scenario dashed under another.
  - **What isn't the digging's is said**: one by its plant hours and another the ideal, other periods, limits, ranks or
    products, a blend out of date. One not blended, or with its blend off, has no column and is named.
  - **Fixed with it**, there since CB2: on Feed, a stone quality typed straight after another could lose the first, and so could a
    raw quality's field, a bypass tick or a seam washed with another. Each now changes what's written, not what was last shown.
  - A figure one of them can't have is a dash, not nought: a product it doesn't make, or tonnes by a day inside a period.

  Tests, by hand: a month and a run with two seams on one pile and coal sold past the plant; the same without hours and without
  a plant; twelve seams; ribbons no wider than their boxes and no box over another; two scenarios' figures and what sets them
  apart. `--bench --blend` holds every ribbon to the engine's piles, plant and coal over the run and each of its months, picks
  every box, and holds Compare's products to each scenario's own blend.

  Known limits:
  - Which of the coal on a pile went into a campaign isn't kept, so ribbons join a pile to the plant, never a seam to a product;
    a picked seam's box says what it made.
  - Compare reads each scenario's last blend; it doesn't blend one that's out of date, only says so.
  - Prices are not in it: worth is for the step after.

- **Washability from the seam grids** (branch `tables/washability-from-grids`). Tim, 27 December: standard data is "cut points
  with ash and yield. Floats 1.3-1.8 is standard", for each record, from the grids interrogated against the coal solids;
  they "are cumulative for the vast majority", and a formula in the table puts any other into the one form.
  - **+ Washability** on a table's Dataflow sheet, under Steps: the cuts (1.30 to 1.80 to start with), a yield and an ash
    grid a cut and the raw ash, from the seam model its Interrogate step reads. Each grid is guessed from its code where
    one alone fits, to check. One undo; Run fills it in.
  - **It is made of what a table already has** (`Session::add_washability`, `builtin/washability.rs`), so nothing new is saved
    and the file version stays at 12:
    - the Interrogate step weighs a floats ash by RD × its yield. By coal tonnes alone it is wrong: 100 t yielding 10 % at 10 %
      ash beside 100 t yielding 30 % at 5 % float 40 t at 6.25 %, not 7.5 %;
    - the reserves dataflow carries the yield (`floats_130`) and the ash in the floats as a % of the coal (`floats_ash_130`,
      yield × ash). Both average by plain tonnes, so they hold where blocks, benches and seams are joined;
    - a row dataflow, *Wash from grids*, makes each record's fractions from its in situ coal: a fraction is what floats
      between two cuts, the sinks are what's left of the raw coal and its ash;
    - the table's fraction set (0111), empty before, which the blend already reads ahead of the Washability table.
  - **A curve that can't be is said and left empty**, never put right: a yield that falls from one cut to the next, a cut with no
    yield or ash, no raw ash, or a fraction whose ash works out under 0 or over 100 %. The other records fill and the
    reserves are untouched; the blend falls back to the Washability table there.
  - **The shapes real curves come in** (branch `tables/washability-grid-shapes`, after a review of a Spry plant dataflow, 27
    December). Before it, a cut with all zeros filled nothing and said so badly, and yields from 0 to 1 filled every record
    wrongly with nothing said.
    - *Yields or ash from 0 to 1* are told by the most their grids hold (at the heaviest cut) and put to per cent in the
      formulas; seams on two scales are refused, naming them.
    - *A yield of 0* is a reading at the lightest cuts, nothing floating there. After a cut with some, it isn't one, as
      floats only add up: it is said, that fraction is none, and its coal is counted in the next. Zeros at every cut are no curve.
    - *No raw ash grid* will do where the heaviest cut floats 98 % of the coal or more: its ash is taken for the raw coal's.
      A heaviest cut that never reaches that is refused as it is added, and a record that doesn't is said and left empty.
    - *A floats' ash that falls* as the cut rises is said, and the curve kept.
  - **Grids a fraction each**: one line of the formula, there already as a comment, adds them up.
  - **A block partly past the data** is averaged over the part the grids cover, and since 27 December Interrogate says so
    for any grid (`interrogate.part_value`): which, over how many blocks, and the worst, where more than a hundredth of a
    block's volume has no value. Cuts that stop at different places are said apart, as a block's fractions there are of
    different ground. Nothing is filled or left out.
  - It is refused whole where a seam lacks one of the grids, a grid is picked twice, the table has no Interrogate step or
    reserves dataflow, `in_situ` is off, or it is on already.

  Tests, by hand to a millionth: a block over two sides of a seam and one on the west alone, by cumulative grids and by grids a
  fraction each; a yield that falls and a raw ash the floats can't add up to; an empty set taken over; undo.
  `testdata/synthetic/washability_demo.py` puts 36 made-up grids (six cuts, three seams) on the made-up pit: 475 records with
  coal, each fraction's ash within 0.01 % of the coal's and each record's raw ash put back together exactly. The table of
  1,436 leaves runs in 0.33 s with it and 0.23 s without. `--bench --washability` drives the form in the app.

  Known limits:
  - Tried on real grids, 27 December: 12 seams of a pit with cumulative yield and ash at 1.30 to 1.80, in test blocks
    cut from their own roofs and floors. 196 of 232 records filled, their tonnes and raw ash adding back to rounding; 25
    had a yield at 1.80 alone and 11 a fraction that can't be, all left empty. Which grid is its raw ash was guessed. The
    blend itself is still tried on made-up coal only.
  - Ash alone: sulphur or energy a fraction would each need grids of their own.
  - The fractions are of the coal in place, and the blend takes their proportions for the ROM coal: stone put in by dilution
    goes in by Feed's `stone`, as for any curve.
- **A plant on a table** (branch `tables/plant-step`, the Build Plan's "Plant step plan", agreed 27 December, PL1). The engine
  half: the form came next (PL2, below), then the blender's use of it (PL3, below).
  - **What it makes of each record** at each density it can be set to, under `Plant\1.40`: `yield` (% of the ROM coal, air
    dried), `ash`, `product` and `product_ar` (tonnes air dried and as sold), `rejects`, and `near_gravity` (% of the feed
    within 0.1 of the cut).
  - **It is made of what a table already has** (`Session::add_plant`, `builtin/plant.rs`): a parameter table, *Plant numbers*,
    and a row dataflow of one formula, run after the table's other steps. One undo. The file version stays at 12. It needs a
    fraction set with ash, and the ROM coal and Clean coal columns, so a table is run before it is added.
  - **The sums.** The coarse coal is cut at the set density plus the offset, held inside the plant's lowest and highest cut, and
    each fraction gives 1 ÷ (1 + 3^((density − cut) ÷ Ep)) of itself. The fines' yield is what makes the feed's ash out of the
    fines product's and the tailings'. The stone is the record's own ROM less its clean coal, washed as a fraction with the
    sinks' density and its own ash. Then the yield factor and the breaker's reject come off.
  - **Every number is a row of Plant numbers**, a seam's own where it differs. Besides those in the picture: the density
    the lightest coal and the sinks are taken at, and how wide near gravity is.
  - **Said, never put right:** a density cut at a limit of the plant's; a yield the factor takes past the coal that reaches the
    plant, held there; a record with no dilution of its own, on the plant's; one with no washability, left empty. A number missing,
    or tailings no dirtier than the fines product, stops the record.
  - **Totals.** Ash is averaged by the tonnes made and yield by the ROM tonnes, so a block or a strip shows what it would make.
  - **`floats_at` and `near_cut`** are in every formula's library: general calls, the order and the numbers in the formula. A row
    formula now runs on every core, which any row dataflow and calculated column gains by.

  Tests, by hand to a part in a billion: 100 t cut at 1.50 with an Ep of 0.05 gives 53.572 t at 7.800 %, and with 30 % fines
  57.981 t; an Ep of 0 gives the blender's own 70 t at 9.29 %; 10 % at 10 % ash with 30 % at 5 % rolls up to 6.25 %; 100 t at 2 %
  moisture sells as 108.89 t at 10 %. On the made-up pit 459 records at seven densities match sums written apart in
  `washability_demo.py`, and a copy of the Spry dataflow reviewed on 27 December, all to rounding. 48,000
  records on a table of 77 columns take 1.0 s in a release build, against a target of 5 s.

  Known limits: ash only; one fines circuit; never compared with a run in Spry itself, nor tried on real washability.
  The product's moisture is taken as the total and breaker reject only ever lowers a yield, as recommended in the plan:
  Tim hasn't confirmed either.
- **The plant in the app** (branch `tables/plant-form`, "Plant step plan" PL2).
  - **+ Plant** on a table's Dataflow sheet (`PlantForm.tsx`): the densities it can run, the washability, the ROM coal and the coal
    without its stone, filled in where the table has them by their usual names. Its step then has What it makes, Plant
    numbers and Densities….
  - **What it makes** (`PlantSheet.tsx`, a sheet beside the table): yield against ash at each density, beside a perfect cut of
    the same coal at its washability's own cuts; the tonnes a density; and for the density picked, where it cuts and how much of
    each fraction the coarse circuit keeps. It is of the node picked in the table, and one seam or all.
  - **Nothing new is saved.** A plant is known by what its row dataflow writes (`plants_on`, `builtin/plant_made.rs`), so one
    whose formula a site has changed is still a plant. Its yields are the table's own columns, added up as the table adds them; the
    perfect cut and the fractions are worked out from the same washability and Plant numbers when they're looked at. Where
    the formula was changed past following, the yields are shown and the perfect cut is said to be missing.
  - **Densities change by a command**, `table.plant_densities`, one undo. One put on copies the lines of the nearest, so a site's
    own changes go with it, and is worked out by the next run. One taken off goes at once, its columns with it, so no old
    yield is left on the table. Refused where the formula can't be followed, or where another formula, a chart or a check reads it.
  - **Said beside it:** densities cut at a limit, records with no yield, records on the plant's own dilution, densities waiting
    for a run, and a table out of date. A table is now out of date as soon as a row dataflow is put on its steps, till
    it runs: "Plant hasn't run yet", said on the table and on a schedule that uses it.
  - **A fault found and fixed on the way:** taking a field in a folder off a table wasn't refused where a calculated column read it,
    since a formula writes its backslashes doubled (`formula_reads`, `table_schema.rs`).

  Tests: what it makes against sums written apart in `washability_demo.py`, for all the made-up pit's coal and each of its three
  seams, to a part in a billion; densities put on, taken off, refused and undone through the command; the page's own sums.
  `--bench --plant` drives the form, the sheet, a change of densities and the numbers in the app.
  What it makes is read in 13 ms on 48,000 records, the perfect cut and seven fractions with it (release build).

  Known limits: as the plant's above. A dataflow holds one plant; another is another step.
- **The blender on the plant's yields** (branch `schedule/plant-yields`, "Plant step plan" PL3). Where the table scheduled has a
  plant on its steps, the blend is worked from it (`schedule_blend_plant.rs`); with none it blends as it did.
  - **Three answers, of the same coal.** The perfect cut stays. Beside it, *the best at the plant's densities*: the most product
    its own yields allow, a source split between densities where that's best, with no campaigns (`at_the_plant`, `campaign.rs`;
    the `Plant` columns of `blend products`, `specs` and `coal`). Then the campaign plan and the piles, now from those yields too.
  - **One list of densities.** The scenario's Plant table picks from those the step was worked at. One that wasn't is refused
    with the list, as is a plant that hasn't run. With no Plant table every density worked out is used, for the best answer only.
  - **Nothing twice.** Feed's stone and the products' efficiency aren't put on again, and the blend says so where they're typed.
    So the perfect cut is of the same ROM coal, each record's washability is taken with the stone the plant was fed, in its sinks:
    a record is a curve of its own.
  - **Two products a wash:** the second is what the denser setting makes past the lighter. None where that is no more, or would
    be of an ash that can't be.
  - **Coal the plant gives no yield is left out** of the perfect cut as well, so the two compare like for like. It is not placed, has its own column
    and its own row in `blend fractions` and `blend balance`, never goes on a pile, and is said with the first record.
  - **Said:** a product moisture in Plant numbers other than the scenario's, which rules; qualities left out; more than one
    plant, the first used. A limit on anything but ash can't use the plant, so that scenario is blended by perfect cuts and says so.
  - **Nothing new is saved**, and the file version stays at 12: the plant is found by what its row dataflow writes. A change to
    Plant numbers marks a blend as out of date.

  Tests, by hand, tonnes to 0.1 and ash to 1e-5: 100 kt on a plant of two densities, by both solvers; a plant that cuts perfectly
  gives the perfect cut's answer on 60 made-up cases; and through the command, U with a fifth stone and L with no washability:
  27,057 t at 9 % by a perfect cut, 24,351 t by a plant that loses a tenth, 24,000 t not placed, with piles, every
  period's tonnes, solids and water the same in as out.
  Timings, release: the best at seven densities over 60 months takes 0.13 s for 8 sources and 1.6 s for 100. 48,000 records
  over 60 months at three densities take 14 s, and 77 s with hours and piles; by perfect cuts 10 s and 53 s. Making the
  sources is 23 ms of it: the rest is choosing campaigns, which three densities make slow with or without a plant.

  Known limits: ash alone; choosing campaigns, as above (quicker since: "Campaigns chosen quicker"); never tried on real washability.
- **The plant on the Blend page** (branch `schedule/blend-plant`, "Plant step plan" PL4). Where a scenario's table has a plant,
  the page has up to three answers side by side: the *perfect cut*, the *plant's best* (PL3's best at its densities) and, with a
  Plant table of the scenario's own, the *plan*. Without a plant on the table it reads "Ideal" and "Plan" as it did.
  - **The last one counts.** It's the big figure, the full colour and what the coal table opens on; the others are paler. Each
    product says what the plant's cuts and losses cost, then its campaign rules, then its hours, piles and trains. What holds a
    product back, and what easing it adds, is by the plant's best.
  - **Densities it would wash at:** with no Plant table, the share of the coal the best washes at each. `at_the_plant` gives the
    ROM tonnes by source and wash (`AtDensities`), written as `Plant washed at 1.40` in `blend coal`. A product with room under
    every limit, washed at the densest the plant may be set to, says that's what holds it.
  - **Densities are ticked** from those the step was worked at; the last can't be taken off, and one put on since waits for
    the table to run. A new Plant table starts at the one nearest 1.45, not at 1.45, which would be refused.
  - **Said where it's typed:** stone and efficiency that aren't put on again, a product moisture other than the plant's numbers,
    and a limit on anything but ash, which leaves the plant out.
  - **Flow and Compare** are of the answer that counts, so of the plant's best where nothing is planned. Compare has each
    product's perfect cut and plant's best under it, and says when only one of two scenarios is on a plant's yields.
  - A blend made before this shows no densities it would wash at until it's blended again. The file version stays at 12.

  Tests: the engine's by-hand case read back as the page has it, with the one split of 1.40 and 1.60 that makes 9 %; what's
  washed, sold as dug and not placed adding up to each source in every hand case, to a part in a million; the page's sums,
  picks, CSV and Compare rows by hand. `--bench --plant` blends a scenario on the plant it added, against the engine's figures.
- **Campaigns chosen quicker** (branch `schedule/campaign-speed`, `campaign/choose.rs`; agreed with Tim, 27 December, who kept
  the tolerance at 10 t in 100 kt). Most of the time went on proving, not finding: that no plan has fewer campaigns and
  density changes, then that the lower ranks could make no more.
  - **An answer first, in parts.** Each rank is worked out with parts of campaigns allowed, which is quick and never less than
    the best. Those parts are run whole, the smallest left out until every rule is kept. Where that's within the tolerance
    it's the answer; only where it isn't does the solver search in whole numbers, as it did for every one.
  - **The fewest** are still proven where 32 campaigns or fewer could run in a period (a feed group, a density and its
    products each being one). With more, each campaign that isn't needed is dropped, each density in turn is tried without,
    and a density goes where its campaigns can each move to another in use. This may use what's to spare of the tolerance.
  - Every rule is kept as before, and tonnes stay within a ten-thousandth of the period's coal of the best, a rank.

  Tests: by hand and by both solvers, two groups that wash alike take one density, not two, and one that's best at 1.60 alone takes the
  other there with it (55 kt, no change). On 30 made-up cases, proven and not, the first rank agrees to twice the tolerance and
  97 campaigns are 97, with 15 changes against 16. Five groups at three densities on piles and trains add up in every month.

  Timings, release, 48,000 records over 60 months at three densities, before and after:

  | | Time | With hours and piles | Campaigns | Density changes |
  |---|---|---|---|---|
  | On the plant's yields | 15.4 → 2.2 s | 74.9 → 16.5 s | 792 → 823 | 73 → 89 |
  | By perfect cuts | 10.5 → 3.0 s | 50.6 → 12.7 s | 810 → 826 | 73 → 73 |

  Hard coking on the plant is 95,044,141 t before and 95,044,239 t after.

  Known limits: a large mine may have a few more campaigns and density changes than the fewest there could be, as above. Where
  several products are short of the same coal the search is still needed, so it gains less: 8 groups, 4 products and 3
  densities on piles go from 30 to 24 s. With hours and piles a month starts from what the last left, so months can't be
  worked side by side.
- **Products made by price** (branch `schedule/product-prices`, the Build Plan's "Product pricing plan", agreed 27 December,
  PC1). The engine, the command and Python; the page's own prices, values and comparisons are PC2 and PC3. Tim's three answers: one
  net price a product tonne, after rail, port and royalties; contract tonnes always before price; the plant may leave
  hours unused to keep good coal for a later blend, said on the page.
  - **By rank or by price** is the scenario's own choice (`Schedule.made_by`, `schedule.set` with `made_by`), rank unless
    it says so. A blend by rank is as it was, and is valued too where every product has a price.
  - **Prices** is a table of the scenario's own (`prices`): `product, from, price, quality, base, off per 1, note`, a row a product and a
    start date, with more rows for more qualities. The price in force as a period starts holds for all of it, for what's made in it and
    not what's railed. It moves with a quality in a straight line both ways from its base.
  - **Products** has `least tonnes` and `most tonnes` a month, a part month's by its days; both hold by rank as well. The
    least is made first, in rank order, and is wanted until the last coal is dug. **Plant** has a `wash cost` a ROM tonne;
    bypass coal doesn't pay it, and it changes nothing by rank.
  - **Looking ahead** (`campaign/ahead.rs`), where there's a feed rate: the whole run is first worked out at once, roughly, to value a
    tonne of each pile kept at the end of each period. Each period's plan then weighs that against what the tonne makes
    now. Every rule, pile and quality is still held to by the period's own plan.
  - **The better is kept.** With hours and piles the run is worked out by price and by rank side by side, and the one worth more, less any
    contract shortfall, is the plan. The run says both worths and which it kept.
  - **Refused by price, said by rank:** no prices, a product without one, a name that isn't a product, no price in force when the
    first period starts, or a price moved by a quality the coal's curves don't give. On a table's own plant, which gives
    ash alone, a price moved by anything else is left as it is and said.
  - **Written:** `Price`, `Value` and the plan's in `blend products`, wash costs in `blend coal`, `Kept for later` in `blend plant`. What easing a
    spec or a highest cut adds is in $ by price: its column's unit says which, and the page reads that.
  - The file version is 13.
  - **Two faults on the Blend page put right**, both there before this and found as its check failed now and then: a blend made
    from the products as they were before the last edit, so a product just added was refused and not waited for; and a box that lost
    what was typed in the moment it first showed. With its read made 300 ms late the page's check passes.

  Tests: each sum by hand, on both solvers where the solver is what's tested, tonnes to 0.1 t and money to $20. A price that changes
  in February; 25.1 % ash thermal at $1 off for each 1 % over 25; 10 kt a month of coking wanted when thermal sells for
  more; coal worth less than its washing left and named; a copy with prices of its own; every refusal by price and by rank.

  Timings, release, 48,000 records over 60 months at three densities, hard coking at $200, semi soft at $180, $8 a ROM tonne to
  wash, and thermal at $140 to $160. By price includes the plan by rank beside it:

  | | By rank | By price |
  |---|---|---|
  | On the plant's yields, no feed rate | 2.2 s | 1.0 s |
  | On the plant's yields, hours and piles at 4,500 t/h | 22.0 to 23.7 s | 18.9 to 22.2 s |
  | By perfect cuts, hours and piles at 4,500 t/h | 17.9 to 18.9 s | 17.5 to 23.9 s |

  Those with a feed rate were run four and six at once. The most by price is 1.3 times by rank, under the plan's one and a half. At
  other prices with no wash cost, and no feed rate, it was 4.5 s against 2.2.

  Known limits: looking ahead sees each pile at its average over the run and leaves its room out, so its plan isn't proven the
  best there is. A price is by the month a tonne is made in, so a pile waiting for trains doesn't chase a later one. What to dig is not chosen
  by price.
- **Prices on the Blend page** (branch `schedule/prices-page`, PC2, as pictured on its prototype and agreed 28 December).
  - **Made by**, Rank or Price, is on the ribbon. By price with a product not priced yet, the page waits for it, says which,
    and keeps the last blend up; nothing is refused.
  - **Prices**, a new sheet: a product a row and a date a column, a blank date showing the price it carries, how each moves with
    a quality, what each sold for on average, and the wash cost, which is the same box as on Plant. The first price typed makes the
    table, one undo with it. A new date takes on how the price before it moves, as each date's rows say that for themselves.
    A product renamed or taken out takes its prices with it, one undo.
  - **Products** has the least and the most tonnes a month; each product's card has its price and its least tonnes too.
  - **Result** says what the plan is worth, against the same by rank, and where hours were left to keep coal for a later blend.
    "What it's worth" goes from the perfect cut down to the plan and says what each step costs; "What price changed" sets
    the two plans side by side. By period, the chart may be in value, a dashed line marks where a price changes, and the table and
    its CSV have each product's money, washing and worth. With prices and by rank, all but the comparison is there.
  - **The engine** writes a fourth table by price where there's a feed rate, `blend worth`: a row a product and one for washing, for the plan by
    price and the one by rank, and which was kept. It gives the page what each answer sells for and washes at. The page adds up and words the engine's dollars; it works none out.

  Tests: the engine's money by hand to $500 or better; the page's sums, words and Prices table rows in
  `app/tests/priceSums.test.mjs`; and the Blend check in the app, which types prices, makes products by them, holds what the page says to
  the engine's own to $1, and undoes all of it.

  **Three lists that lost what was picked:** the quality a price moves with, and two there before this, a spec's quality on
  Products and the calendar on Plant. The value was read as the write ran, after the list had gone back to what was kept. It's read as it's
  picked now, and the Blend check picks from each.

  Known limits: a price that moves otherwise from one date to another is changed on Tables.
- **Try a price, and price in Compare** (branch `schedule/try-a-price`, PC3).
  - **Try a price** is a card on the Prices sheet: a product, a range that starts from its price now to twice it, and a button. The coal is
    blended by price at five prices evenly between the two, and the card has what's made of each product, the worth and how it stands
    to by rank at each, a chart, and in words where the mix changes most and what's no longer made. The price tried stands on every date
    in place of the product's own, still moving with its quality; the other products keep theirs. Where by rank is worth more, that's what's
    shown, as a blend by price would keep it.
  - **Nothing is written.** `schedule_try_prices` only reads (Python has it as `try_prices`), so there's no undo step and the blend
    stands. It works on the project as it was when asked, without holding it, so the app goes on. What came back is kept until the app
    closes, and says so once anything it was worked from has changed.
  - By rank is worked out once for all five, as a price doesn't change it, and the prices run side by side.
  - **Compare** has what the products sell for, the washing, the worth and the worth a ROM tonne, blank for a scenario with no prices, and says
    when two differ in prices, wash cost, least or most tonnes, or in being made by rank or by price.

  Tests: at $90 and $150 for thermal the tonnes and worth by hand (0.1 t, $20), by price and by rank; a price tried equal to the one it
  has gives the scenario's own blend, with hours and piles and without; every refusal; nothing written. The page's sums and words are in
  `app/tests/trySums.test.mjs` and `compareSums.test.mjs`, and the Blend check in the app holds both to the engine's figures.

  Timings, release, five prices on the same 48,000 records on the plant's yields, run one at a time: 12.3 s with no feed rate, and 5.2 s with hours and piles
  at 3,500 t/h, where one blend by price takes 4.7 s.

  Known limits: one product's price at a time. There's no stopping a try part way.
