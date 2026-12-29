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
| Strip ratio left at a date | **to add**: a block's ratio is of the whole block, not what's left of it |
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
  takes a recolour longer; the app still shows the old legends until CO2.
