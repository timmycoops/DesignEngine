# 0124 — A CSV is read through a mapping you see first: each column a level, a field, the row name or left out, guessed with a reason, kept with the input

Date: 2026-12-10 · Status: accepted (Tim, 2026-12-10: "Yes, start ws1" on the CSV mapping plan, the four questions as
recommended)

## Why

Tim, 10 December, reading a CSV into a new table: "Im porting a csv doesnt create any nodes for the table yet it reads
the data. Do we need to manually create the levels ?" Then: "Lets make it clear how the mapping occurs from csv to
table".

Before 0124 the mapping was hidden. `table.add_input` read every column: the header was the field's name, a unit in
brackets its unit, a column numbers if every filled cell was one, m³, BCM, LCM and tonnes added up, and nothing else had
a rule. A level was filled only where the table already had it and a column shared its name, or a column was picked for
it afterwards (0118). A new table has no levels, so its rows came in and no node was made. Nothing was shown before the
read, and a column couldn't be left out, renamed or given a rule on the way in. The prototype
(`docs/briefs/2026-12-10-csv-mapping-prototype.html`) showed the step before anything was planned.

## Decision

1. **Every CSV read opens the mapping first.** Add a CSV, a new table from a CSV and Import a CSV as a table all show it;
   nothing is read until Read it in. Commands and Python take the mapping as a parameter; without one they use the
   same guesses, and the guess is kept with the input as its mapping.
2. **Each column becomes one of four things**: a **level** (its words are the positions), a **field** (numbers or words,
   with a name, which may hold its folders, `Imported\Coal\volume`, a unit and how it adds up), the **row name** (one
   column at most, read into `name`, each node's name and what entered values are kept by), or **left out** (not read,
   not stored). A field new to the table is guessed under `Imported\` (`Imported\Coal vol`), as Spry's imported
   snapshot is, because a table's Breakdown shows the fields under a folder; a column of a field the table has, with or
   without that folder, is guessed into it.
3. **Each column is guessed, with the reason said.** A column of the table's own level or field is that level or field.
   Into a table with no levels, a column named like a level (pit, area, panel, strip, block, cut, seam, horizon, ply,
   bench, flitch; `BLK` and `STRIP_NO` too, but not `Block name` or `Seam ID`) is a level, ordered pit to bench. Into a
   table that has levels such a column is guessed a field and said to be one you can make a level. Words all different
   and filled in every row, in a column not named like a level, are the row name; a column empty in every row is left
   out; the rest are fields.
4. **Rules follow the reserves conventions** (`.claude/rules/reserves.md`). m³, BCM, LCM, tonnes, metres and hours add
   up. A density (RD, SG, t/m³) is weighted by volume. A quality (a %, MJ/kg, or named ash, TS, VM, CV and the like) is
   weighted by tonnes where the file has tonnes, else by volume × RD where it has both, else by volume; a coal column is
   preferred to weigh by. CSN, FSI, HGI and fluidity are weighted the same way but marked approximate. A number the app
   can't place has no rule yet, and the checks say so.
5. **The levels chain is the table's structure.** Top down, with the nodes each level makes and the leaves. Into a new
   table it makes the levels. Into a table with levels, each is filled by a column, by one word typed for the whole file
   (`Pit A`), or left empty and warned. A level the file has and the table hasn't is added from the mapping and said to
   be new (question 2).
6. **Checks before anything is read**: rows with no word for a level, rows sharing a leaf (named), numbers with no rule,
   words in a mostly numbers column, a table level the file doesn't fill. Two columns to one level or field, a column
   the file hasn't got, a weight on a field that isn't read, or words into a numbers field stop the read. Rows sharing
   a leaf are warned and read in as separate rows (question 1).
7. **What you see is what's read.** The preview (each column's guess and reason, the chain with its counts, the checks,
   the tree of nodes and the first rows) is worked out by the engine from the mapping as it stands, by the same code
   that reads it in.
8. **The mapping is kept with the input.** Refresh reads the file again the same way. A column new in the file is said
   and left out until mapped (question 3); a column gone is said, and a level it filled left empty on this input's rows.
   `table.csv_mapping` changes a kept mapping and reads the file again; a field only the old mapping brought, now empty
   in every row, is taken off and said. An input read before 0124 keeps its level picks (0118) until it's mapped.

Workstreams: **ws1** the engine (the mapping on the input, the guesses, the preview, `table.add_input`,
`table.refresh_input` and `table.csv_mapping`); **ws2** the app's mapping step and Its mapping… on the input's
right-click; **ws3** Import a CSV as a table through the same step (question 4), and the mapping in Python.

## Built

**ws1, the engine** (2026-12-10). `zd_core::CsvMapping` (a `CsvColumnAs` a column: `level`, `field` with name, unit,
rule and words, `row_name`, `leave_out`; the levels top down; a word a level) is kept on `CsvIn.mapping`.
`zd-commands/src/builtin/table_csv_mapping.rs` holds the guess (`guess_mapping`, each column with its reason), the read
(`map_csv`: the rows, the levels after with new ones placed under the level above them, what stops it) and the preview
(`csv_preview`: each column's first words, guess, reason and whether it was changed; the chain with its nodes and rows
without a word; the leaves; the checks; the tree with each node's rows and volume; the first eight rows as read).
`table.add_input` takes a `mapping` and keeps the guess where none is given; `table.refresh_input` reads a mapped input
through its mapping, saying columns new and gone; `table.csv_mapping` changes a kept mapping and reads the file again;
`table.input_levels` is refused on a mapped input. Inputs read before 0124 read as before.

Tests (`crates/zd-commands/tests/table_csv_mapping.rs`), on a file of 1 pit, 3 strips, 12 blocks and 24 seams with
known coal: into a new table the guess makes pit › strip › block › seam, a row a leaf, coal 54,360 m³ exactly, RD
weighted by coal volume and ash by volume × RD to 1,251,360 / 81,552 % (to 1e-9); the preview's reasons, node counts
(1, 3, 12, 24), tree totals and first rows, and SEAM made a field saying 12 leaves have two rows; into a table with
levels `STRIP_NO` and `BLK` fill strip and block, pit typed once, a column left out, coal into
`Imported\Coal\volume` with ash weighted by the volume beside it; a level the table hasn't got guessed a field, then
made one and placed under strip; two columns to one level, a weight on a field left out, a field named as a level and a
column the file hasn't got all refused with nothing read; Refresh through the kept mapping saying Dip new and Waste vol
gone; a changed mapping taking off the two fields only the old one brought. Two older level tests now read their CSV
with every column a field, as a CSV was read before 0124.

Timings (release, 140,000 rows of 8 columns, 20 strips × 70 blocks × 100 seams): preview 0.68 s, read in 0.41 s.

**ws2, the app** (2026-12-10). + From a CSV on a table's Inputs sheet opens the mapping step
(`app/src/panels/CsvMappingDialog.tsx`) before anything is read: a card a column with its first words, Level, Field,
Row name or Leave out, its detail (the level it fills; the field's name with folders, unit and rule, a weighted rule
with its weight and what that's multiplied by) and the guess and why, or Set by you with Back to the guess; the levels
top down with their nodes, a word for one the file hasn't got, new ones moved up or down, a level added by its word, the
leaves and the checks; the tree of nodes with the field it adds up; the first rows as they'll read in. A change is shown
again from `table_csv_preview` (`csv_preview_for`: a file by its path, or an input through its kept mapping) after a
quarter-second pause. Read it in runs `table.add_input` with the mapping; anything marked ✕ keeps it off. Its mapping…
on a CSV input's right-click opens the kept mapping and Read it again runs `table.csv_mapping`. A mapped input no longer
shows the level picks of 0118. Fields new to the table are guessed under `Imported\`: tried in the app, a CSV read
into a new table with its fields at the top showed nothing in the Breakdown, which lists only fields under a folder.

Tests: `the_preview_for_a_table_reads_a_new_file_or_an_input_through_its_kept_mapping` (the chain 1, 3, 12, 24 before
the read, Comment kept left out and set by you after it, a given mapping in place of the kept one, a CSV given as text
and an input that isn't there refused with why). Bench `--csv-mapping testdata/synthetic/tables/strip_blocks.csv`
(made-up, 6 strips × 5 blocks × 3 seams, two rows with no seam) drives + From a CSV on a new table: pit › strip › block
› seam with 1, 6, 30 and 88 nodes, Block name the row's name, Ash by Coal vol × RD, a check on the 2 rows with no seam;
Comment left out; Read it in, 90 rows; Its mapping… opens it with Comment still left out.

**ws3, Import a table and Python** (2026-12-10). Import a table (the Import menu, Find a command) opens the same
mapping step with no table: the file previewed into a new, empty one (`csv_preview_for` with no table), its name the
file's, typed over in the step; Read it in runs `table.import` with the `mapping`, which makes the table with its levels
and fields and keeps the CSV as its mapped input (`new_table_of_csv`, the read `table.add_input` does), so Its mapping…
and Read it again work on it. `table.import` without a mapping reads as before 0124, every column by its header and no
mapping kept, so scripts and reserves runs that read an imported table's columns by those names (`InputMap`, 0099) keep
working; the plan's "scripts written today keep working" decides it over "without one they use the same guesses".
Python's `Session.csv_preview(csv=, path=, table=, at=, mapping=)` returns the preview (no table: into a new one), its
`mapping` changed and given to `run("table.import" | "table.add_input" | "table.csv_mapping", mapping=...)`.

Tests: `import_a_table_reads_through_the_mapping_and_without_one_as_before` (preview into no table 1, 3, 12, 24 all
new; `table.import` with the mapping named for the file, coal 54,360 m³ and ash 1,251,360 / 81,552 % under Imported to
1e-9, the mapping kept; without one the headers as they were and no mapping kept);
`a_csv_is_read_through_a_mapping_seen_first` in `crates/zd-py/tests/test_session.py` (the preview's chain 1, 2, 3 and
coal adding up under Imported, a column left out set by you, `table.import` with the mapping, and without it as before).
Bench `--csv-mapping` goes on to Import a table from Find a command: the same step and levels, named `strip_blocks` and
typed over, Read it in making Imported blocks on the Tables list with pit › strip › block › seam and 90 rows.

## Known limits

- The preview reads the whole file each time it's asked; the app's mapping step (ws2) asks again as the mapping
  changes, so it waits for a pause in the editing on a large file.
- An input given as text, not a file, can't have its mapping changed: it's added again with its mapping.
- `table.import` with no mapping keeps the pre-0124 read (no levels made, no mapping kept); only the app and a mapping
  given read it through 0124. Its mapping… on such a table opens the guess, and changing it reads the file through it.
- A level a changed mapping no longer fills stays a level of the table; Levels… takes it out.
