# 0157 — Parameters of their own columns, rows that are ranges

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Parameters look better build that", the page drawing by his note)

The last page of the UI lift plan (0143 to 0149). It changes how the Parameters tab of 0075 reads and what a row of a parameter table may
be chosen by.

## Why

A mine's assumptions sat in one table of forty columns, turned on its side: filters and parameters down, rows across as numbered columns.
Every row held blanks for what it wasn't about, so losses, moistures and densities were read through each other. Tim's note on the first
drawing was that a parameter should have its own columns, its rows be ranges, and the value be where the row and the column meet.

## Decision

1. **A parameter is a small table of its own columns.** Losses has roof, floor and edge; Loader rates has whatever it's given. Neither puts
   a blank box in the other. It's still a `ParameterTable`, several to a dataflow or a table, so nothing that reads one changes: `p.roof_loss`
   and `lookup("Losses", "roof_loss")` both work.
2. **A row is for a range of blocks:** filter words (`seam: L; strip: 4-6`), a range saved on the table (0113), or blocks picked on the pit,
   worked out as the fewest words that keep exactly them. A row with none is for everywhere. Each says how many blocks it's for.
3. **The join is unchanged:** the first row from the top that fits the block and has a value in the column gives it. Blank isn't nought; it's
   left to a row below.
4. **Picking a block lights the value it takes in each column,** and a line under the grid says which row each came from, on the rows as
   they're edited.
5. **A filter over the rows** keeps those that touch a range: some block is in both.
6. **Folders** hold parameters once there are many.
7. **Split… makes one big table into parameters of their own columns,** one run and one undo. Every block keeps the value it has now: each
   column's rows and values are read before and after and compared, and a split that would change one is refused. The parts are suggested from
   the columns' names and can be renamed and their columns moved. A column something reads by the table's name stays in the part that keeps it.

## How it's worked out

- A row's `range` filter names saved ranges. They're kept by id, so a renamed range keeps its rows, and shown, typed and exported by name. What
  a row is read for carries the ranges it's in, so dataflows, table steps, calculated columns, dated lookups and what a block takes all
  read a range the same way. A range a row names counts as a use of it, and one changed puts the table out of date.
- A parameter shared by several tables keeps its range names as typed, read on each table by name.
- `parameters.split` (`parameters_split.rs`) puts the parts after the original in every list that held it: dataflows, table steps, calculated
  columns and workflow settings. A split, a rename or a folder changes no number, so no table goes out of date for it.
- A new row goes at the top, or above the row picked, so no wider row takes its blocks first.
- Rows are counted and filtered by `parameter_rows.rs` on the table the parameter belongs to, else the first that reads it. Nothing is
  counted for a row chosen by something the table has no column for, such as the material of a piece.
- File version 34.

**In the app**, the Parameters sheet of a table lists its parameters in their folders beside the one that's open (`ParameterEditor.tsx`). The
list of one row at a time and the grid on its side are both gone: one page for a parameter, wherever it opens.

## Built

- **Tests**, worked by hand. `crates/zd-commands/tests/parameters_split.rs`, eight strips of one block: a split keeps every number of the
  table bit for bit and leaves it up to date, before the table runs again too; one undo puts it back; a value changed in a part after is said
  by the part's name; a split that would lose a value or a name is refused; a roof loss for a saved range and for picked blocks (1,250 and
  750 m³, to 1e-6); blocks counted for each row. `zd-sched`: a seam picked whole is said by its seam, not bench by bench.
- **In the app** (`--library` and `--dataflow`, the demo's 1,436 rows): its one table of 53 columns split into seven, two put in a folder, a
  row typed for seam L in strips 4 to 6 (45 blocks), one for the block picked, the rows filtered, and the picked block's values said with the
  row each came from.

## Known limits

- A new parameter of a table's own is made by a split, from the library, or by Copy as new; there's no New parameter button on the sheet.
- A row chosen by something the table has no column for (the material of a piece) says no number of blocks, and a range filter keeps it.
- A row typed goes to the top, so it's read first. One wider than those under it takes their blocks until it's moved down.
