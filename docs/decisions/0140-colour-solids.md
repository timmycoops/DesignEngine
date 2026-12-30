# 0140 — Colour solids by anything known of them

Date: 2026-12-29 · Status: accepted (Tim, 2026-12-29: "agree with those", to the Colour solids plan on the Build Plan and its four
questions).

Builds on 0026 (display state), 0086 and 0099 (fields and calculated columns), 0100 (the scheduler) and 0139 (dumps). Takes the place of
three separate colourings: by seam thickness, by a reserves field, and by a scenario's results.

## Why

Solids were coloured in separate ways on separate screens, each with its own legend and its own reader, with no choice of colours and
nothing kept. A planner checks a pit by looking at it: ash, strip ratio, the month dug, which digger, where the waste went. It should be one
button wherever there's a pit on show, and ash should be the same colours everywhere.

## Decision

1. **One Colour by, on every side**: what's on the solid, its volume and RLs, any field of any table with its calculated columns, a
   scenario's groups, and what its last run did with the solid.
2. **It's set by layer**, and by coal or waste where a planner wants them apart. A layer under it follows unless it has its own; a layer
   with nothing set keeps its own colour.
3. **A legend belongs to a field**, one for the whole project: ash off the solid and ash in the table are one legend.
4. **Words have a colour each, numbers have cut-offs, dates go by month, quarter, half or year.** A value on a cut-off is in the band above.
5. **A word keeps the colour it's first given**: a seam added later takes the next colour and changes none.
6. **No value is grey and counted**, never left out unsaid.
7. **Each legend row says its solids and its BCM**, with tonnes where the field has them beside it, and can be hidden.
8. **Looks are saved by name**: what each layer is coloured by and which rows are hidden.
9. **Colours keep up with reruns**, and say when the run they're read from is old.
10. **Play and paths keep their own paint in front.**
11. **Colouring is display state**: saved with the project, not a revision, not undone, and nothing worked out depends on it.

His answers: coal, waste and each layer may have their own colouring at once; one legend a field for the whole project; a new project's
solids start in their layer's colour with Seam a click away; nothing more to colour by.

**Workstreams:** CO1 values and legends in the engine; CO2 the button and the legend in the view, the old legends going; CO3 the same
colours in tables, properties, the Gantt and charts; CO4 the report's pit pictures and the section view.

## How it's worked out

**The nearest rule wins**: the deepest layer named over the solid, then one that names its material. A solid is waste or coal by its
`material`; one that says nothing is neither.

**A table's field is on the row the solid is on**, matched as the pit animation matches them. A bench's coal and waste are on one row, so a field
under a `Coal` folder is on the coal solids only and one under `Waste` on the waste only. Added up over a block, a field goes by its own
rule, a ratio from its inputs.

**A run's results are of what dug the solid**: coal solids by the processes that move coal, waste solids by those that move waste. Digger, truck
fleet, process and dump are the one with the most hours or the most tipped. Rates average by hours and cycle times by loads. A cost is what
the solid's row cost over its BCM or its tonnes.

**Whole numbers with 40 different ones or fewer read as names** (strips 1 to 8), unless they have a unit, a rule to add up by, or typed
cut-offs. A legend can say which it is.

**Cut-offs not typed** are round numbers over the values there. The colours were picked by a colour-blindness check: the names' first eight pass it, the names
the app used before didn't.

## Spry's twelve examples

| Coloured by | Here |
|---|---|
| Seam | the solid's `seam` |
| Ash, or any quality | the table's field |
| Block strip ratio | the calculated ratio, added up by block |
| Period dug | the run: Reporting period, Date dug |
| Strip ratio left at a date | the run: Strip ratio left at a date |
| Rates that aren't the usual one | the run: Rate against the usual, in % |
| Digger | the run: Digger |
| Waste with no dump room | the run: State, Nowhere to tip |
| Dumped but not hauled | the run: Truck fleet, whose No value is what no truck took |
| Trucks needed | the run: Trucks wanted |
| The dump lift it went to | the run: Dump, by any level of the dumps table |
| Dump solids by where the waste came from | the run: Came from, by any level of the pit's |

## Built

- **CO1, values and legends** (branch `colour/values-and-legends`). `zd-core` `colours.rs` (what's asked for, the legends, the bands and
  the colours); `zd-commands` `solid_values.rs` (the one reader) and `solid_colours.rs` (each solid's row, and the rows counted); on the
  session `set_colouring`, `set_legend`, `set_hidden_rows`, `set_colour_looks`, `show_colour_look` and `solid_colours`; in Python
  `solid_colours(rules, legend)`. File version 21, nothing rewritten.
  - A solid on a hidden row isn't drawn, snapped to or cut by a section, as any hidden one isn't, and it's worked out again after each run,
    undo and redo. Its row still says how many it has.
  - A run keeps which tasks had nowhere to tip, by row, beside the total it kept already. A run made before this says Not dug or Part dug for them till it's run again.
  - A scenario with more than 60 reporting periods over its solids is coloured by month at the least, and says so: the default's shifts and
    days would be hundreds of rows.
  - A solid both the pit's table and the dumps' find is on the one whose levels name more of what it says of itself.
  - What a colouring can't read, a table since deleted or a scenario not run, leaves its solids with no value and says why.

  Tests, by hand, volumes and tonnes to a thousandth: two coal solids of 1,000 and 3,000 BCM at 9 and 13 % ash cut at 10, and at 13; the
  rows adding up to every BCM on the layer; a table's ash and tonnes on its coal and its waste volume on its waste; seams added up by
  block; which rule is nearest; dates by each step; a seam recoloured, saved and opened again; a row hidden through an edit and its undo;
  every result of a run on the pit and the dump; $3.522 a BCM and $1.55 a tonne from the costs mine of 0139; and waste with nowhere to tip.

  Timing, 140,220 made-up boxes: something on the solid 0.17 s; a table's field 0.46 s the first time and 0.1 to 0.16 s after; a run's
  result 0.45 s. The target was half a second. These boxes have 12 triangles each, and a solid's volume takes longer with more.

  Known limits: past 200 names a field's new ones keep no colour, so block names may change colours as blocks are added; with a row hidden, each run
  takes a recolour longer.

- **CO2, the button and the legend in the view** (branch `colour/button-and-legend`). Colour by on the bar over the view, on Design and on
  the Schedule side's pit (`ColourBy.tsx`), and a legend a field (`ColourLegends.tsx`); `useSolidColours.ts` is the one hook that asks and
  paints, `colourSums.ts` the sums behind both. The three old colourings, their legends and their readers are gone.
  - The card lists everything the engine offers (`colour_choices`), found by typing. A line for all solids, or for coal and for waste, and one
    for each layer given its own; looks along the top.
  - A legend row lights its solids when pointed at, picks them when clicked (Ctrl adds), hides them, and takes a colour of the planner's
    own. Cut-offs are typed or dragged on a chart of the tonnes.
  - A solid's colour is a texel of its tile's table (`solidFlags.ts`), so a recolour uploads that small table and no geometry.
  - A table's field, a scenario's groupings, Results' periods and a seam grid's legend all colour through the same rules. Results' tick colours
    by the day dug, in the month, quarter or year picked, for the whole run: up to a date is Play's.
  - The seam legend's tick colours all the coal (or waste) with that quality, not that seam's alone, on the grid's own bands unless
    cut-offs are typed.
  - While a run is on the pit the solids are painted plain under it, so its colours are the only ones in sight. On the Schedule side Colour by
    puts the planner's colours in its place, and Show the run again brings it back.
  - A legend draws 200 rows at most and says how many more there are.
  - Waste solids that share a row with coal have no value under a coal field, where the old colouring gave them the coal's. On the 16
    November demo ROM coal volume colours 459 coal solids, and leaves out 363 waste ones on their rows. After the dataflow check's rerun
    it's 453 coal, where 0075's 810 was those and 357 waste, matched by hand.
  - What a large mine makes slow is worked out once: every solid's volume and material till a solid changes
    (`SetupCache::measured`), and what panels read off the whole list of objects till an object does (`objectsOnce.ts`; the project store
    gives the same list back while none has). A colouring alone no longer has the meshes, strings and section looked over again.

  Tests: a volume kept and let go when its solid changes; the same list of objects given back and read once; the legends' sums, cut-offs and
  wording. On screen (`--bench --colours`), a made pit whose every legend count and BCM is worked out by hand: the card, coal and waste apart,
  cut-offs, a row lit, picked and hidden, a layer its own way, and the run and the planner's colours on the Schedule side.

  Timing on screen, from the change to the frame drawn (`--colours-on`): 141,829 solids 0.59 to 0.66 s, from 1.1 to 1.2 s before the above, at
  28 frames a second plain and coloured; 282,049 solids 0.8 to 1.5 s, and 1.6 to 2.0 s the first time by a table's field or a run. **Over the
  half second aimed for**: what's left is the engine's 0.2 s, the trip there and back, and drawing the frames. The larger mine was
  read here as 20 to 22 frames a second when first opened, 10 to 11 once coloured and 11 with the colours off again. That wasn't the colours:
  the first was read with most of the mine still loading, and `--colours-on` missed every other frame, so read half the true rate. Both are put
  right, and the mine draws faster (0097, "Solids for less", 30 December).

- **CO3, the same colours everywhere** (branch `colour/tables-gantt-charts`). `Session::name_colours` gives any list of names their legend's
  colours, read as a solid's value is, a new name taking the next colour and keeping it; in Python `name_colours(field, words)`. In the app
  `ColourThis.tsx` is the one place that asks: a list's fills, a table's dots, and Colour solids by this.
  - **Whose colours**: a digger's from "Digger" on Play, its pin and key, the Equipment pit, the rates' cover bars, a path's reach and the
    report's pit pictures; a process's from "Process" on the Gantt, the period bars and the release logic; a level's from its own legend on the
    Gantt, the dump charts and a table's charts, in the app and in its HTML report; a grouping's from its own legend on the plan and the pit.
  - **Colour solids by this** is a right-click on a table's heading (grid, and a field of the breakdown), the units under a run, the Gantt's
    key and its rows' headings, a chart told apart by a field, and a grouping's or the units' key; and a palette button on a breakdown's
    field, the pivot table's field and a solid's property. From the Schedule side it puts the planner's colours on the pit;
    where the solids have them already under the run, it shows them rather than stopping them.
  - **Dots in a table**: a column the solids are coloured by has its heading marked and a dot by each value of one leaf. A total or a
    subtotal is no solid's value, so it has none. Words, and the names a grid is grouped by, have
    their dot wherever their legend is on show.
  - The pit's animation takes up to 256 units, each its own colour, where a thirteenth shared the first's.
  - Groups made along a strip, in their hundreds, keep a few colours in turn that tell neighbours apart, till the solids are coloured by them.

  Not in it: the blender's products, a path's lines, the Names page, and charts of one colour. The schedule report and the section view are CO4.

  Tests: names coloured as the solids are, blank and listed twice too; a report's chart by seam in the seam legend's colours; a number on a
  cut-off in the band above; twenty named groups in twenty colours. On screen (`--bench --colours`): the units under the run, the digger
  legend, the Gantt's key and a table's dots each held against the engine's colours, and Colour solids by this from a unit, the key and a heading.

- **CO4, the report and the section** (branch `colour/report-and-section`).
  - **The section view** cuts each solid in the colour it has in the view, filled or as lines, the legends beside it as before. Solids on a
    hidden row aren't cut. With nothing coloured they're in their material's or layer's colour as before.
  - **The report's own colours**: a process's bars and a level's Gantt bars are in their legend's colours on the page and in the workbook
    (there over white, so the figures still read). Products keep their own. The workbook's charts are Excel's, with those colours given to them.
  - **A saved look for its pictures**, picked on the Report sheet's ribbon and kept in a new `look` column of the Reports table. The solids are as
    the look has them, those on its hidden rows left out, and what's being dug keeps its own colour rather than its digger's. The
    key beside them is the look's legends, each under its field's name, with only the rows whose solids are on layers turned on; 24 rows
    a legend at most, then how many more. With no look they're as before: plain, with the diggers at work.
  - A look that's been renamed or deleted is said in place of the pictures. The file version stays at 21: a report with no `look` has none.
  - The view never shows the look while its pictures are taken: its colours wait in the tables the solids are drawn from, and count only while a
    picture is drawn.

  Not in it: a look for one picture and another for the next, a legend on the view on Play's own stills, and a section in the report.

  Tests: each cut line through solids held together says which solid it's of; solids cut by a section against the view's colours; a
  look's colours the same as with it put on, and nothing on show changed; the report's look kept, and two in one report refused; a process
  and a strip in their legend's colours on the page and in the workbook, the fills by hand; the key's rows. On screen: `--bench --colours`
  holds a section across ten strips to the legend's colours; `--bench --report-pictures` takes a report's pictures in a look, in one with
  a row hidden, and with none again, and holds the view and the play to what they were.

  Timing: six pictures of a 526-solid pit in a look, from picking it to the page with them in, 0.4 s; about 20 ms a picture, as without one.

- **Strip ratio left at a date** (branch `colour/ratio-left`, agreed 2026-12-30), the last of Spry's twelve. `ColourBy::Run` has a `date`, and
  `RunField::RatioLeft` reads it in `solid_values.rs`. File version 23, nothing rewritten: an older build would refuse the colouring.
  - **Every solid of a block has its block's**: the waste its digging processes haven't dug by the date over the coal they haven't, on every
    row of the block, with a solid or not. Each process counts by its own field, so waste two processes move counts twice, as it does
    in the monthly figures. A task under way counts by its digger's operating hours, as a period's edge cuts it.
  - **A block is the levels above the seam.** Where a table's last level is Block, with none under it, it's each row: Added up by block took the
    whole strip there, and is put right with it.
  - A block dug out has no value. Waste left with no coal left, or none there ever was, is a row of its own, No coal left, coloured and hidden as any row is.
  - **The date** starts where Play is, and stays while it plays; the legend's box takes another, a day alone being its end as the mined-out ground's is.
    Blank is before anything is dug. Play's date puts it where Play is again. All dates share one legend, so cut-offs and colours hold from one to the next.
  - It's offered only where a run digs both coal and waste, and refused where either's processes are in different units.

  Tests, by hand: three blocks of 6, 4 and no ratio at five dates; 5.4 after a first day of six operating hours, where clock hours would say 4.5; the
  legend's rows with the word among them, coloured, hidden and read as words. On screen (`--bench --colours`): 40 blocks at Play's date, at one
  typed and at one mistyped, each row counted by hand.

  Timing, the 140,220 boxes of CO1 with coal under every sixth seam: 0.42 s, beside 0.38 to 0.40 s for a run's other results.

  Known limit: on the Schedule side Play is off the pit while the planner's colours are on it, so to move the date with Play the run is shown again first.
