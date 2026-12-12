# 0127 — A dataflow's fields are kept with the dataflow, in zd-core, and the reserves run is split into modules by job (amends 0070 and 0072)

Date: 2026-12-12 · Status: accepted (Tim, 2026-12-12: "Yes agree - go for it", to the order of the review's structural
items; this is the second)

## Why

The review of 10 December found the object types depending on the calculation: `zd-core` took its fields from
`zd-reserves` (0072: "zd-core now depends on zd-reserves"). It took only the 152 lines of field definitions, but the
arrow pointed the wrong way, so nothing in `zd-reserves` could see a dataflow, a parameter table or a results table.
The reserves run therefore sat in the command layer, as one file of 4,014 lines (`reserves_run.rs`): reading the
blocks, running a column, the built-in steps, the results table, previews and runs again, all in one place.

The review's fix was to move the run down into `zd-reserves`. That does not work as written: the formulas (`zd-script`)
sit on the column engine and the run needs the formulas, so the run in `zd-reserves` would make a circle.

## Decision

1. **A field's definition is part of what a dataflow is, so it is kept in `zd-core`** (`fields.rs`): `Field`,
   `FieldKind`, `AddUp`, the checked set `Fields` with each field's `Weight`, and their own error, `FieldsError`.
   `zd-core` no longer depends on `zd-reserves`.
2. **The column engine works on them.** `zd-reserves` depends on `zd-core` and gives the same names out again, so
   nothing that uses it changes. Its `ColumnError` carries a field error as `ColumnError::Fields`, said in the same
   words as before.
3. **The run stays in the command layer, split by job.** `reserves_run.rs` keeps the command, its parameters, the
   types every part shares and the run's outcome. Beside it, in `reserves_run/`:
   - `prepare.rs`: what a run reads before any column runs;
   - `column.rs`: one column through the dataflow's steps, formulas and allocations;
   - `steps.rs`: the built-in steps, in Spry's order;
   - `table.rs`: the results table a run makes;
   - `rerun.rs`: a table run again, and what has changed since its run;
   - `preview.rs`: a column run again to be looked at;
   - `words.rs`: how a run says a number, a unit, a column and a move;
   - `at_step.rs`, as it was.
4. **No crate of its own for the run yet.** It would sit above `zd-script` and below the commands, and is worth
   making once the table model's older forms are gone (the review's structural item 4), not before.

Nothing a run works out changes, and nothing a file holds changes.

## Built

**Both parts** (2026-12-12). `zd-reserves/src/fields.rs` moved to `zd-core/src/fields.rs` with `FieldsError` taking
the six field errors from `ColumnError`; the messages are word for word. `reserves_run.rs` went from 4,014 lines to
1,129, with seven new modules of 143 to 706 lines. The split was done by a script that moved whole functions and
retyped nothing: every line of the old file is in the new ones, and the only lines added are the module lines, each
module's heading, and `pub(super)` on functions that were private to the one file.

No new tests: nothing new can be asked of it. The engine's tests pass unchanged apart from five lines in
`zd-reserves/tests/column.rs` that name the error type.

## Known limits

- The shared types (the column being run, a piece written, what was prepared) are still in `reserves_run.rs`, with
  the fields the other modules read left open to them. Tightening that is for the table model work.
- The modules see each other's functions freely. The split is by job, not yet by what each may call.
