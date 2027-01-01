# 0159 — The seam is a level you can mark, and what a formula passes over is said

Date: 2027-01-02 · Status: accepted (Tim, 2027-01-02: "Okay let's do it", on the four faults below and the first template)

The first step of the Build Plan's "Table calculations plan", TC8: a template that holds a whole mine plan, put on a pit with its own names.
It amends 0111 (seams top down), 0151 (what makes a run old) and 0153 (results by period).

## Why

The template was first made by hand from the app's own tools, on one made-up pit, and put on a second whose levels have other names. Four
things came out wrong, three of them with nothing said:

- With the seam level called Ply, the schedule took each ply as a block of its own: no link down the stack, and the lower seam dug first.
- Losses by Seam, on that table, gave every row the value for any seam.
- The Blocks table by month and the run's output disagreed on a month's in situ coal: 220,042 t against 164,888 t.
- Saving a chart after a run said the run was out of date.

## Decision

1. **A level can be marked as the seam.** With none marked, one named Seam or Horizon is it, as before. One at most; a rename keeps it. A
   table with no seam is still ready for a schedule, and Ready says nothing will be dug down a stack and where to mark it.
2. **A parameter table matched on a column the table hasn't got is said**, not refused: a table of losses several pits share may rightly
   have rows for something one of them lacks. It's said on every view that shows the column. A template whose Seam is matched
   to Ply hands each ply over as the Seam, `lookup("Losses", "loss", row, Seam=row["Ply"])`, so its formulas read the right rows.
3. **By month, a field no process digs goes with the process that digs a formula worked out from it.** In situ coal goes with the ROM coal
   made from it. It comes after the process that digs the field and the one its Reporting field names, and before the hours. Where two
   processes' formulas read it, it stays by the hours, said.
4. **Views, charts and checks don't make a run old.** A run reads none of them.

## How it's worked out

- `TableLevel::seam` is `true`, `false` (a level named Seam that isn't) or unset, and only what the names don't say is kept. `Table::seam_level`
  is the one answer, and the scheduler, the solids, the report, the tree and a block's thickness all ask it. File version 36; an older table
  reads as it did.
- A level newly marked, whose list is still as its words sort, takes its seams in the order its blocks have them. A list a planner ordered
  or fixed is kept.
- The schema text writes `Ply (the seam)`. The output of a run carries the mark.
- `looked_up_by_row` finds the lookups that hand over the whole row; a key given by name beside it (`seam=row.Ply`) is there, so isn't said.
- `Table::reading_as` keeps the revision a table's values have stood since, for new calculated columns (0151) and these alike.

**In the app**, Levels… has a list, Seams are in, under the levels, and the same on a level's right-click. A picked solid, the pivot and a new
chart go by the seam the engine gives.

## Built

- **Tests**, worked by hand. `seam_order.rs`: a pit whose first strip lacks the upper seam, its level called Ply, is dug L, OB, U unmarked
  and OB, U, L marked. `table_model.rs`: a block's thickness is 6.5 m whatever its seam level is called. `table_formulas.rs`: 288 t left with
  the losses passed over and said, 286 t with the seam given. `results_by_period.rs`: January's 7,000 of 20,000 t where the process digs
  90% of it through two formulas (to 1e-6). `schedule_on_a_row.rs`: a chart, a view and a check saved and taken off leave a run as it
  was, and a changed value still makes it old. `templates.rs`: the project's own losses by Seam read by a table's Ply, 94 + 192 = 286 t.
- **The trial pits.** The template put on a second pit in the same project, its seams called Ply and marked, gives what it does with them
  called Seam.
- **In the app**, `--fields` marks another level as the seam in Levels… and reads it back from the table.

## Known limits

- A reserves dataflow names its own seam, horizon and bench levels; the mark is for the table.
- A lookup whose table is named as the formula runs, or that's handed something other than a plain name for the row, isn't checked for what
  it passes over.
- A template put on a table before this keeps its formulas as they were: Update counts one that now names its seam as changed here.
