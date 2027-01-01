# 0151 — Other rows in a formula

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Yep agree with that, start on the formulas", the plan; "start TC2 once it's
merged")

From the Build Plan's "Table calculations plan", workstream TC2, after formulas that read anything (0150).

## Why

A formula read its own row. A running total, a share of a strip, the strip ratio of the next four blocks, the ash of the blocks under a
cut-off and where a block ranks all need others, so they were done in a spreadsheet, or in a script written for that one sum.

## Decision

1. **One call, `rows(…)`.** It picks rows; what follows says what of them: `rows(by="margin down", upto=True).total("margin")`. A tool for
   any table, with no words of mining in it.
2. **Rows are picked by what a planner can see:** the same word in a column (`within=`), a filter in the tables' own words (`where=`), an
   order (`by=`, or the table's own) and a place in it (`upto=`, `last=`, `next=`). **Never by distance.**
3. **The table's own order is the one its grid lists:** its levels top down, each in its positions' order.
4. **A filter on the screen never changes a number.** A formula reads every row of its table, whatever is shown, and the formulas it reads
   are worked out on every row first.
5. **`within=` is exactly what's named.** Strips numbered again in each pit need `within=["pit", "strip"]`; nothing is added for the planner.
   The trace says how many rows that gave.
6. **`next=4` counts rows of the table**, not blocks: on a table of seams, four seams.
7. **Another table's rows** are read with `of="Blocks"`, with `within` (a column both have) and `where`. `upto`, `last`, `next` and `place`
   step from this row, so they're refused there.
8. **Of no rows, a total and a count are 0**, and an average, a most, a least, a first and a last have no value.
9. **A group can show its last row's value** ("Last row"), where a running total had got to, by the table's own order. `upto`, `last`, `next`
   and `place` are from one row, so a group worked again with them has no value, and says why.
10. **Dates compare in filters**, `coal_out: <=2027-06-30`, everywhere a filter is typed. A day with no time is all of it. A comparison still
    never fits any other word.
11. **A formula can't read its own column of other rows**, and two that read each other so are refused, as on their own row.

## How it's worked out

`zd_core::rows_in` reads off a formula's source which columns each `rows(…)` names, so what it reads is worked out first, and a rename or a
mistyped column is said before it runs. What a filter may hold isn't taken for a column: one called `waste` may filter on `material: waste`.

`zd-script`'s `other_rows.rs` arranges a table once for each way it's asked for (the levels within, the filter, the order), every row's place
kept. A column's totals, weighted averages and ends are held in a tree over that, so each answer takes a few steps whatever the number of
rows. A run of rows is added up itself, never the difference of two running totals, so none of it is exactly 0. A filter that differs on
nearly every row of a big table would read all of it each time: that's stopped and said, pointing to `within=`.

`table_calc::Worked` hands each row over with its place in the table. File version 29, for the "last row" rule.

## Built

`crates/zd-commands/tests/other_rows.rs`, on 0150's pit of sixteen blocks, sums to 1e-9 of themselves:

| What | Answer |
|---|---|
| Margin so far, best block first | most at 20,672 $k on the 13th block, ending at the pit's 18,296 |
| Strip ratio of the four blocks after strip 1's B1 | 1,910 / 307 = 6.221 |
| Ash of the blocks under 18 %, by tonnes | 16.66 % |
| Coal and margin out by each month's end, from a table of months | as counted by hand |

The same calls run on a table of trucks by area and shift. `--formulas <project.zdp>` types them in the app.

On 140,220 rows by strip, the formula and what it reads worked out and added up: a running margin best first 0.35 s, a place in each block
0.27 s, a share of its strip 0.25 s, the next four rows 0.24 s, an average of some rows 0.23 s, against 0.18 s for a formula of one field.

## Known limits

- `next=` and `last=` count rows, not levels: no "the next four blocks" on a table of seams yet.
- Dataflow formulas, table scripts and object scripts don't have `rows(…)`.
- A filter on `where=` built for each row is quick on a few hundred rows (a table of months), and stopped past about 700 different ones on
  140,000 rows.
- A group's last row is by the table's own order, not the formula's `by=`: for a running total best block first, show nothing on a group.
