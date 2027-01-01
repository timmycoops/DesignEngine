# 0150 — Formulas that read anything

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Yep agree with that, start on the formulas")

From the Build Plan's "Table calculations plan", workstream TC1. The plan is general tools first, then a mine plan template made only
from them.

## Why

A calculated column read its own row's stored numbers and parameter tables, and gave a number. A margin couldn't read the revenue beside
it, a price couldn't change on a date, a plain table of costs couldn't be looked up, and a word or a date couldn't be an answer. So a
planner wrote the same sums twice, or left for a spreadsheet.

## Decision

1. **The app never decides what a number means.** Strip ratio, margin and the rest are formulas over fields the planner picks.
2. **A formula is one line with a name**, `row.revenue - row.cost`. `def formula(row, p):` still works, for more than a line.
3. **Formulas read each other.** The app works out the order. Ones that read each other, two or a ring, are refused naming all of them.
4. **The answer is a number, a word or a date.** The app finds which by trying it; nobody is asked. A date is words, `2027-05-20`, as a
   schedule writes them. `days`, `add_days`, `month` and `year` work on them.
5. **`lookup` reads any table of the project.** In a parameter table a row is a rule and the first that fits is taken. In any other a row
   is a thing: a key is the cell's own word or number, and rows that fit and don't agree are refused, never one of them taken.
6. **`on=` a date reads the row in force that day**, on either kind of table.
7. **The planner says what a group shows**: worked again from the group's own inputs, summed, largest, smallest, averaged by a column
   (another formula too), or nothing. Words show where every row has the same.
8. **Any cell shows how it was worked out**, a row or a group: what it read with values, other formulas marked, its lines, what it gave.
9. **A formula sets its own column only**, and one that another reads can't be renamed or taken out until that one is changed.
10. **A blank in a column that adds up is none of it.** A waste row's coal tonnes are blank, and a formula reads them as 0, as the table's
    totals do, so its cost still counts. A blank ash, thickness or rate stays blank: the formula stops on that row, which has no value,
    and how many is said. `(row.ash or 0)` takes one as 0 where the planner wants it. On the demo pit, a margin summed without this left
    out 1,018 of 1,436 rows and came to 860,912 in place of 457,928.

## How it's worked out

`calc_order.rs` reads each formula's source for the calculated columns it names and walks them depth first. `table_calc::Worked` works them
out once each over the rows asked for, by reference to the table. The grid, pivot, charts, Objects table, script trials, schedules and the
trace all read from it, where each had its own loop before, so a formula has one value everywhere. A group's value reads its inputs' group
values, all the way down.

`calc_lookups.rs` writes a line out in full, binds the scripts and tables a formula names by id as it's saved, and works out a looked up
table's own formulas. Tables whose formulas look each other up are refused, both named. `zd-script`'s `looked_rows.rs` finds a row through
an index made the first time a set of columns is matched on.

A formula that builds a column's name as it runs can't be read off its source. It's given every calculated column its text holds the name
of; one it isn't known to read stops it, said, rather than reading as empty.

File version 28: an older build would drop a column's words and refuse what it reads.

## Built

`crates/zd-commands/tests/table_formulas.rs`: a pit of sixteen blocks worked by hand (revenue 125,534, cost 107,238, margin 18,296, all
$k, strip ratio 7.645), rings, words and dates, a weight that's a formula, looked up tables with formulas of their own, blanks, traces and
a table of trucks; sums to 1e-9 of themselves. `--formulas <project.zdp>` types them in the app.

On 140,220 blocks, by strip: a formula of one field 0.17 s, a price looked up by date 0.19 s, a row of another 140,220 row table looked up
for each block 0.35 s, and a margin with the three formulas it reads 0.95 s.

## Known limits

- `p`'s parameter rows aren't matched on a calculated column. Pass it as a key: `lookup("Rates", "rate", class=row.ash_class)`.
- A table can't be grouped or filtered by a formula's words yet.
- Dataflow formulas, table scripts and object scripts still look up parameter tables only.
- A column's unit isn't worked out from what it reads.
- Showing a group's last row came with TC2, which gives rows an order (0151).
