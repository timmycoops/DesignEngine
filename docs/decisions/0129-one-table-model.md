# 0129 — One table model: older tables are brought up once as a file opens, then one rule vocabulary, levels from one place and one way to run a column (structure item 4 of the 10 Dec review)

Date: 2026-12-14 · Status: accepted (Tim, 2026-12-14: "Yes agree - go for it", to the four workstreams and the four
recommended answers below)

## Why

The review of 10 December found several generations of the table model still live: "two field-rule vocabularies,
levels read from four places and six ways to re-run a column". Mapped on `main` (8a5e98b), it is more than tidiness:
several of the leftovers give a different answer depending on which screen asks.

- **How a field adds up is stored twice.** The dataflow says `sum`, `volume`, `mass`, `max`, `min`, `ratio`; the
  table's column says adds up, weighted by, same, ratio, from inputs, approximate. Each run converts one to the
  other. A rule or a basis set on a run-written column in the Fields dialog is replaced by the next run with no note.
  Thickness, area, length and dip carry no rule on the table and are totalled by a guess from the column's name.
- **A table's levels come from five places:** its own list (the record), a guess from its words columns, the
  dataflow's level list, a `levels` attribute holding default words, and the picks and CSV mapping on its inputs.
  They drift: the default words are written only when a run makes a new table, a rename doesn't reach the CSV
  mapping, and a change to the dataflow's levels touches no table.
- **One calculation core, but the loop round it is written seven times.** Only the run checks the volume balance
  after every step; the previews and traces don't. "A table row as a unit" is written three times, and matches
  parameter rows on words and numbers in one place and on words only in another.
- **Three older stored forms were still read on every open,** by readers that take the old form or the new and by a
  conversion run each time: one `setup` (before 0117), the rule names of before 0111, and tables with no levels of
  their own. 0126 left these where they were until this work (its decision 8).

## Decision

Four workstreams, a pull request each, in this order.

1. **Older tables are brought up once** (this record's first workstream, built below). One step in the file's list
   (0126) rewrites the three older forms as an older file opens, and the readers that took either form go. After it a
   table has one stored form. Nothing a table holds or totals changes.
2. **One rule vocabulary.** A dataflow's fields hold the same rule the table shows, and the column engine works from
   it. Thickness, area, length and dip get their rule written on the column, giving the totals they give today.
3. **Levels from one place.** The default word of a level is kept on the level itself and written by every way a
   table is made. A level renamed is renamed in its inputs' picks and CSV mapping too. One test of what a seam level
   is, used everywhere.
4. **One way to run a column.** One loop, with the balance check, for the run and for every preview and trace; one
   "table row as a unit"; and previews read the table's settings as they are now.

Tim's four calls, each as recommended:

- **A run-written column's rule belongs to the dataflow.** The Fields dialog shows it and points there, in place of an
  edit the next run undoes.
- **A basis set on a column is kept through a run,** not guessed again from the column's name.
- **Where the dataflow's levels and the table's differ, every Run says so,** naming both lists, and the run goes on.
- **A calculated column matches parameter rows as a row dataflow does,** on words and numbers.

Workstreams 1 to 3 each change what a file holds, so each moves the file's version by one with its own step (0126).
Each is checked on the engine's tests, the workflow demo's recorded totals to 1e-9, and PIT B (counts only).

## Built

**Workstream 1: older tables brought up once** (2026-12-14). The file's version is 3. Its step from version 2
(`zd-io/src/migrate/older_tables.rs`) rewrites each table's body, each form on its own, so a table from any build
between holds whichever it holds:

- **One `setup` becomes the table's inputs and steps** (0117): its blocks the solids input, or the table it read the
  table input (and solids too only where it picked some); its dataflow the reserves step, its row dataflows the row
  steps after it. A setup beside lists was never read, and is dropped. One with a key no build wrote, or with no
  dataflow or blocks, stops the open and says which table.
- **A rule is under `rule`, in today's names.** A column's `add_up` and a calculated column's `adds` move to `rule`;
  `volume` is weighted by the volume, `mass` by the volume times its density, `max` and `min` are the same for all of
  it with the largest or smallest shown, and a weight's `column` is its `field`.
- **A table with rows and no levels takes them from its words columns,** as the conversion on open did (0111,
  decision 10): each level with its positions in order (a seam as the rows hold it, a bench top down, any other in
  natural order), what came from its input marked Source, and a basis set where the field's name or weight says it
  plainly. Fields that still need a basis, and two nodes of one name, are said as before.

The step works on JSON alone and keeps its own copies of the orders it sorts by, so what it makes of an older file
stays the same however the table model moves on. A `.zdp` keeps a table's values apart from its body, so a step can
now read them (`Stored::values`, `TableValues`): rows counted and words columns read, nothing rewritten.

What went: `TableWire` and the project file's `setup` reader; the `add_up` and `adds` aliases; the old rule names in
`RuleFile`; `convert_table`, `Converted` and the call that ran them on every table at every open. `Table` reads one
form. `TableSetup`, `Table::setup` and `set_setup` stay: they are how a reserves run and `table.save_setup` see a
table's lists as one setup, not a stored form.

Tests, all synthetic:

- **A file the older build wrote** (`zd-io/tests/data/older-tables.zdp`, and the same project as a folder): written
  by the build before the table model (PR #288, commit 2ac2c63) with that build's own writer, five tables in the
  older forms. Before the old readers were taken out, the step and those readers were run on it side by side and
  gave the same five tables, field for field. The test that stays checks what they hold against values written out:
  levels pit, strip (1, 2, 10), block (B1, B2, B10), seam (U, L, M as the rows hold them) and bench (above 100, 100,
  90, below 90); the setup's input and step; twelve rules and bases; 2,100 m³ of coal exactly; and the old `mass`
  rule still totalling by tonnes, 35,000 / 2,100 % ash to 1e-12. The file keeps its bytes until it is saved, is
  version 3 once saved, and then opens with nothing to convert and the same tables. The folder opens to the same
  tables as the file.
- **The step on its own** (`older_tables.rs`, 13): each shape of setup, the refusals, each rule name, levels from a
  folder's body and from a `.zdp`'s values, the tables left alone (own levels, no rows, built from inputs), fourteen
  cases of basis, two nodes of one name, the three orders, and a table in today's form coming through byte for
  byte.
- **Project files on this machine, `main` against this branch** (counts only): 22 project files and 16 project
  folders, four of the files and nine of the folders client data, read by both builds. Their 26 tables read the same
  from each, table for table, with the same 12 lines said on opening. No client project holds a table, so those show
  only that the files still open.
- **Types read today's form alone** (`zd-core`): a rule in the names of before 0111 is refused by the type, as is
  `adds` sent to `table.calculate`; eleven lines of command tests that sent `adds` send `rule`.
- **Kept files** (`zd-io/tests/data/README.md`): `version-3.zdp`, and `tables-version-3.zdp`, the older tables as
  version 3 holds them, for the steps of workstreams 2 and 3 to be tested on.

Timings (debug build): the older file of five tables is brought up and read in 4 ms; a table of 140,000 leaves under
three levels with 60 fields, as a `.zdp` holds it, is brought up in about 350 ms. A file already at version 3 runs no
step.

## Known limits

- **A calculated column sent to `table.calculate` must say `rule`.** The old key `adds` and the old rule names were
  also taken by commands, through the same aliases. The app has sent `rule` since 0111; a script or a saved workflow
  step that still sends `adds` is refused, naming the missing field.
- **A table a build makes with rows and no levels is no longer given them when its project is next opened.** The
  conversion on open did that for any table, as a side effect: a schedule's result table or a table script's output
  gained levels, a basis and a line in the opening note each time. Such a table now stays as it was made, and
  `Table::level_names` still guesses its levels when asked. Workstream 3 makes every way of making a table write
  its levels.
- **Two conversions still run on every open:** the dataflows' one list of steps (`one_list_on_open`, 0115) and the
  commands the session runs as a project opens (filters as ranges, a table's own recipe). They work on this build's
  types and across objects, and are not table forms; they move into the file's steps when their own work is done.
- **A table from before the per-table setup (0103) has no setup and no lists.** Run again still finds what filled it
  in the run log. Workstream 4 looks at that with the other ways to run a column.
- **A library file has no version of its own.** It holds dataflows, so workstream 2, which changes how a dataflow's
  field says its rule, has to bring library files up as well.
