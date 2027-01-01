# 0152 — The schedule on any row

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Yep agree with that, start on the formulas", the plan; "start TC3 once it's
merged")

From the Build Plan's "Table calculations plan", workstream TC3, after other rows in a formula (0151).

## Why

A block's dates and digger were only in the schedule's output. To price coal by the day it's out, or to set one scenario's dates beside
another's, they were copied back by hand, and were wrong from the next run on.

## Decision

1. **One call, `schedule("LOM", process="Coal dig")`**, with what's wanted after it: `.start()`, `.finish()`, `.unit()`, `.done()` or
   `.hours()`. `process=` is one process or a list; left out, every one.
2. **Read from the last run, never copied.** Run the scenario again and the columns are the new run's. Undo the run and they're the one
   before.
3. **Each formula names its scenario**, so two sit side by side. It's kept by id: a scenario renamed is still read, one deleted is said.
4. **Rows are matched by the levels both tables have,** by name, each word as it's written, case aside. A row a strip takes all its blocks'
   tasks: the first start, the last finish, the diggers by who started first. A row finer than the schedule has its block's dates. A table
   with none of the levels is refused, naming them.
5. **A blast over several blocks is on each of them.** What was done isn't any one row's, so `.done()` and `.hours()` are blank there,
   never shared out, and right on a group that holds all of it. How a cell was worked out says so.
6. **Nothing done is no date and 0 done.** Not run yet is nothing at all, and said, not refused, so the columns can go on first.
7. **Amounts in different units don't add up:** `.done()` over waste and coal together stops and says which two.
8. **A new formula never makes a run old.** Dates put on the scheduled table change none of what the run read. A value changed, a level
   moved or a formula edited still does, and the grid says to run it again.
9. **Nothing goes round in circles.** A rate that reads its own scenario's dates has the run before's, and the run's notes say which.

## How it's worked out

`zd_core::runs_in` reads off a formula which scenarios and processes it names, so each is bound when the column is put on, and a process
that isn't there is said on its line. `calc_schedule.rs` puts a run's tasks to a table's rows once for all its formulas; `zd-script`'s
`schedule_rows.rs` picks them by process. Joined words on a blast, `B1+B2` on `U+L`, are split where no block is called that. Where that
would say a leaf the blast hasn't, the run keeps its leaves in the output's `blast leaves` attribute.

`ReadById::run_of` gives a scenario's run to anything working formulas out. What's kept between checks of a setup notes it was asked, so a
first run is noticed too. `Table::only_added_to` keeps the revision a table's values have stood since; `Object::reads_as_at` answers
whether a run on an older revision still read what's there. File version 30.

**In the app**, + From the schedule beside + Calculated, on a table's Grid and the Objects table: a scenario, a tick for each process and
what of it, put on in one step (`table.calculate`'s `also`). Each is a formula that opens and changes like any other. The editor offers the
scenarios and their processes inside `schedule(…)`. A grid with formulas on it asks again when anything they may read changes, which a
looked up table needed too.

## Built

- **Tests** (`crates/zd-commands/tests/schedule_on_a_row.rs`): two blocks of two seams, 10,000 BCM and 5,000 t a leaf, at 1,000 BCM and
  500 t an hour from 1 January 2027, so every date is known by hand: the last coal is out 3 January 02:00, and 2 January 01:00 in a
  scenario at twice the rate beside it. Dates and words are matched exactly, amounts to 1e-9. Also a blast over two blocks and two seams, a
  deleted and a renamed scenario, a rate that reads its own run's dates, the Objects table, and several columns put on in one step.
- **In the app** (`--formulas`): four columns ticked and put on the demo's 1,436 rows are the run's own, to 1 part in 1e9, and the grid on
  screen moves when the scenario is run again at twice the rate.
- **Timings**, 140,220 rows and a run over every one (release): 0.34 to 0.37 s a column worked out on every row or grouped by 141 strips,
  0.18 s of it a plain formula's.
- **Put right on the way:** undoing a calculated column left the grid asking for it, stuck on "the table has no column …". It drops a
  column that's gone and asks again.

## Known limits

- Only a scenario's last run is read, not an earlier one by its number.
- A level that goes by another name in the two tables isn't matched: rename it, or the row takes the dates of the levels above it.
- Dates are read to the minute, as the output has them.
