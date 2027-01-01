# 0155 — Any number in a scenario by formula

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Yep agree with that, start on the formulas", the plan; "start TC5 once it's merged")

From the Build Plan's "Table calculations plan", workstream TC5, after results by period (0153).

## Why

A table's own columns could be worked out from anything in the project, but the scenario that digs it couldn't: a rate was a number, a
field or a parameter's column, and never changed on a date. A rate that falls with haul distance, a digger slowed for its first month or a
cost off a fuel price had to be worked out somewhere else and typed in.

## Decision

1. **A cell that starts with `=` is a formula,** in any number of a scenario's setup: rates, cycle times, calendars, costs, lags, prices. It's
   the same formula as a table's column (0150 to 0152): `row`, `lookup`, `rows` and `schedule`, one language with one check.
2. **A rate and a cycle time are worked out for each block** their row is for, as the scheduled table's columns are. Every other number is
   worked out once, on its own row, where `row` is the row's own cells.
3. **A rate is set four ways:** typed, by place, by date or by formula, picked on the unit. They go together: a date and a formula may sit in
   the same rows. A field or a parameter's column is still read, as before.
4. **A rate may change on a date.** Rows of the same unit, process and place are one rate, each from its day. Before the first day, the rows
   below that fit are read, and with none the unit waits for it. A task keeps the rate it started at.
5. **A run never goes round in circles.** A rate that reads the scenario's own dates has the last run's, and the card says which run. Running
   again until it settles is left out.
6. **A number that can't be worked out is refused by its row,** before the run: a name that isn't there, a ring, words for a number, less than
   zero, or nothing given for a block it's for. It's never taken as no rate.
7. **The app never decides what a number means.** It says what the formula gives and where, nothing more.

## How it's worked out

`setup_numbers.rs` in `zd-commands`. Formulas for a block become columns of the scheduled table for the run, named by the cell, so `zd-sched`
reads them as it reads a field and knows nothing of formulas. The rest are filled in on a copy of their table first, in the order they read
each other. What a setup's formulas look up marks the run, so a changed table makes it out of date and one put back doesn't. A case that moves
a number moves a formula's answer. `assign.rs` groups the rows a date changes; `paths.rs` keeps each task's dated rates, and `sequence.rs`
takes the one in force when the task starts. A rates table gets its `from` column when a date is first typed. File version 32.

**In the app**, typing `=` in a number of the setup opens a card at the cell: the formula with the names it can read, and what it gives, on the
first block of each strip for a rate (each block, where it's for one strip). Clicking a formula opens it again, and a right-click has By a formula. It's one card for every page,
found by the mark each number already carries for cases. The four ways are on the unit's Processes, over each process's rates.

## Built

- **Tests**, worked by hand. `crates/zd-commands/tests/numbers_by_formula.rs`, hours to 1e-6: a rate that falls with the waste moves the last
  coal from 24 to 28 November; by place; by date, with a stand-down and with no rate yet; from a parameter; a lag and a hold; its own last
  run's dates; what's refused; what a cell gives. A case that moves a formula (`schedule_cases.rs`) and a cost off a fuel table (`schedule_costs.rs`).
- **In the app** (`--formulas`): on the demo's 1,436 rows, a rate by formula typed on the unit, a wrong name refused, kept, run to the same
  finish as the number it stands for, opened by typing `=`, back to typed and then by date.
- **Timings**: 140,220 rows, two units (release): a run with the waste rate typed takes 0.93 s, and with it by formula on every block 0.91 s
  (1.83 s and 1.91 s the first time, the setup read new). What a cell gives is back in 2 ms.

## Known limits

- A lag, a hold and a cost are worked out once on their row, not for each block. A parameter still gives those a block at a time.
- A task keeps the rate it started at, so one that runs over the day a rate changes finishes at the old rate.
- Renaming a table that a cell looks up breaks the cell, and the run is refused naming it.
- A rate back to Typed from a formula is left empty where the rows held no number: one undo puts the formula back.
- The card opens on the numbers a case can change. In any other cell a formula is typed as it is, with no card.
