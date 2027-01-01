# 0153 — Results by period, and formulas that stay on the output

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Yep agree with that, start on the formulas", the plan; "Yes" to starting TC4)

From the Build Plan's "Table calculations plan", workstream TC4, after the schedule on any row (0152).

## Why

A planner's own numbers, a margin or a cost a block, could be added up by strip or seam but not by month: only the Schedule side's pages
went by month, and only for their own fields. A formula put on a run's output was gone at the next run.

## Decision

1. **Any table splits by month, quarter or year** of a scenario's last run: a choice under the grid's Group by, over whatever the rows are
   grouped by. Every column follows, formulas too. It's read from the run where it stands, as 0152's dates are, and saved with a view.
2. **A block dug over a month's end is part in each,** by what was done of it in each month. It's a row under both. The total is the
   table's own, never the sum of the months, and where a column that adds up doesn't come back to it, the grid says so.
3. **A field that adds up is shared by the process that digs it:** coal by the coal dig, waste by the waste dig. One no process digs goes by
   the process its Reporting field names, else by the hours worked on the block, and the grid names it, with the way to the Reporting
   fields page.
4. **What doesn't add up is the block's own in each month,** and a month's is weighted as its rule says: ash by the coal dug that month.
5. **A formula is worked out on each part,** on that part's own numbers, then added up by its rule. What it reads of other rows is the whole
   table, as anywhere else. Where its parts don't come back to the whole, the grid says so.
6. **Not dug comes last,** so a run that leaves ground still shows all of it.
7. **What's put on a run's output stays through every run:** formulas, each column's rule and basis, ranges, saved views, charts and checks.
   One whose column the new run hasn't is kept off and said.
8. **The app never decides what a number means.** It shares a number out by who dug it and adds it up by its own rule, nothing more.

## How it's worked out

`table_periods.rs` cuts the run's tasks at each period's edges and gives every row its parts, each with its share of the amounts and hours.
`table_grid.rs` groups the parts with the period outermost; a leaf still names the table's own row. A block dug inside one period takes its
row's own worked out values, so only those split over an edge are worked out again. `trace_in` shows a cell's working in its period.
`keep_put_on` in `schedule.rs` carries what was put on an output to the next one. File version 31, for a view's periods.

**In the app**, When dug sits under Group by on a table's Grid once the project has a scenario. It starts on the scenario the table belongs
to, and a second list picks another. Cells aren't typed in while it's split. A run's output isn't listed in Tables: Output, at the end of
the Output page's ribbon, opens it there, for a formula to be put on it.

## Built

- **Tests** (`crates/zd-commands/tests/results_by_period.rs`), worked by hand, sums to 1e-9 of themselves: the margin of 0150's pit by month,
  eleven months adding to its 18,296 $k; blocks split over a month's end; ash weighted by each month's coal; a field shared by hours, then by
  its Reporting field; a formula not in proportion said; formulas reading the run and other rows; Not dug last; the output's formulas through
  a run; a cell's working in a month; a deleted scenario refused.
- **In the app** (`--formulas`): picked by month on the demo's 1,436 rows, each of 24 months' coal and waste is the Schedule side's own and they add to
  the whole (1 part in 1e9); January's working is shown; a formula put on the run's output is there, worked out again, after the next run.
- **Timings**, 140,220 rows, two processes, 96 months (release): by month adds 0.4 to 0.6 s to what the grid takes as it is. Six columns,
  four of them formulas, 1.45 s as they are and 2.05 s by month; every column, 1.37 s and 1.96 s. The Schedule side's Output page takes 0.36
  to 0.41 s, so the plan's aim of no longer than that page isn't met on a mine this size.

## Known limits

- An entered column on a run's output isn't kept through a run: its rows are the run's tasks, which change.
- Charts don't go by period yet (TC6).
- Objects has no When dug; a table of the same blocks does.
- A date is the block's own in every month it's part of: coal half out by 31 January still reads its finish on 1 February, under January.
- Shared by hours means every digging process's hours on the block, so coal tonnes no process digs follow its waste too until they're named
  under Reporting fields.
