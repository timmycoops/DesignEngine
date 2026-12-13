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

Workstream 2 in detail (Tim, 2026-12-14: "Yes, agree", to the five points and the four recommended answers):

1. **A dataflow's field holds the table's rule,** under `rule` in the table's names. The run writes it to the column
   as it is, with no conversion between two vocabularies.
2. **A dataflow's field is limited to what a column of units can work:** adds up; weighted by its volume; weighted by
   its volume times a density; the same for all of it with the largest or the smallest shown; or a by-block rule.
   Anything else is refused on save, in a sentence.
3. **A total by block is a rule,** written on the column and shown in the Fields dialog and the schema sheet. Matching
   by the column's name goes. The totals stay the same.
4. **File version 4.** One step rewrites the dataflows in a project and the workflow steps that save one, and writes
   the by-block rule onto older tables' thickness, area, length, width and dip. The run log is left as the record it
   is.
5. **The app and Python follow:** the dataflow's Fields picker and Properties use the table's choices and words.

His four calls on it, each as recommended:

- **The by-block words:** "stacked down a block" (a thickness), "a block's footprint" (an area), "a block's own" (a
  length) and "a block's own, averaged by area" (a width, a dip), each one pickable on any field.
- **A script's `adds=` takes the schema sheet's words,** and keeps reading the six older ones.
- **A library file gets a version** and is brought up as it is read.
- **Approximate qualities (CSN, fluidity, HGI) in a dataflow are not in this workstream.**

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

**Workstream 2: one rule vocabulary** (2026-12-14). The file's version is 4.

- **One rule type.** `AddUp` is gone. A dataflow's `Field` holds a `FieldRule`, the type a table's column holds, and
  the run writes it to the column as it is (`reserves_run/table.rs`). `Fields::new` works out each field's weight
  over units from it and refuses what units can't work: a weight that isn't the dataflow's own volume field
  ("ash is weighted by tonnes; a dataflow's field is weighted by its volume, volume, …"), and a rule worked from
  totals or inputs (same with words or nothing shown, a ratio, worked out again, approximate).
- **A by-block rule** (`FieldRule::ByBlock`, stored as `{"by": "block", "total": "stacked" | "footprint" | "own" |
  "by_area"}`). `table_model::total` totals by it, as decision 0086 set out and with the code that did it by name
  moved there unchanged: a thickness stacked down a block and averaged over blocks by area; an area a block's largest,
  added over blocks; a length a block's own, none above a block; a width or a dip a block's own, averaged by area.
  `Geometry` and `add_up_geometry` in `reserves_view.rs` went; a column with no rule now has no total wherever it is
  named. Over units in a column a stacked rule adds and the other three take the largest, as `sum` and `max` did.
- **A new column named for a measure starts with its rule.** With no name read at totals, a column made with no rule
  would have none. So where a number column is made from a solid's attribute, a row or a cell typed in, a CSV with no
  unit to go by, or a script's column with no `adds`, and its last name is thickness, area, length, width or dip, it
  starts with that measure's by-block rule (`FieldRule::of_measure`). The CSV mapping says so beside the guess ("a
  block's thickness, by name: stacked down a block"). The rule is on the column, to see and to change, and new tables
  total as they did.
- **One set of words.** `FieldRule::token` and `from_token` are the schema sheet's words, read in any case: adds,
  "weighted by X", "weighted by X × Y", "approximate by X", same, same largest, same smallest, same words, "ratio of X
  per Y", worked out again, block stacked, block footprint, block own, block by area. A script's `adds=` takes them,
  and the six older words (sum, max, min, volume, "mass of rd", a ratio) still read as the rule each was. The AI
  brief prints a field's rule in the same words.
- **The file's step from version 3** (`zd-io/src/migrate/one_rule.rs`) rewrites each dataflow's fields from `add_up`
  to `rule`, in a project's dataflows and in every workflow step that saves one, and writes the by-block rule on a
  table's number columns that have no rule and are named thickness, area, length, width or dip, the names the table
  totalled by block until now. A dataflow's thickness, area and length (by kind) and its dip (by name) become by-block
  where their rule over units was the usual one (a thickness summed, the others largest); a measure with another rule
  keeps it, and the opening note names the field. A weight names the dataflow's own volume field. A rule no build
  wrote stops the open and names the dataflow and the field.
- **A library file has a version** (`ZDLIB_VERSION` 2, `zd-io/src/library.rs`), written as `version` beside its
  items; a file with none is version 1. An older library is brought up as it is read, every revision of every
  dataflow and recipe and their add-ons, by the same rewrite as the project's; the file keeps its bytes until the
  library is next written. One from a newer build is refused in the project's words.
- **The app:** one `FieldRule` type for a table's column, a dataflow's field and a unit's field. The dataflow's Fields
  picker offers adds up, weighted by volume, weighted by tonnes, same largest, same smallest and the four by-block
  rules; Properties and the table's Fields dialog say a rule in the same words (`ruleWords`); the table's Fields
  dialog has "by block" with its four totals, and the schema sheet's Adds up cell takes the four by typing or
  picking. Python sends and reads `rule`.

Tests, all synthetic:

- **A file the build of version 3 wrote** (`zd-io/tests/data/rules-version-3.zdp`, and the same project as a folder),
  by that build's own writer (PR #394, commit 28e33aa): a dataflow of ten fields under `add_up`, a workflow whose
  step saves it, and a reserves table of one strip whose measures have no rule. Block B10 holds seam U on two benches
  (3 m and 2 m over 1,000 m²) and seam L (1.5 m over 1,200 m²), 100 m long, 50 m wide, dipping 4°; block B2 holds
  seam U (4 m over 3,000 m²), 120 m long, 30 m wide, dipping 8°. Brought up, the ten fields hold the rules written
  out in the test, the workflow's step saves the same dataflow, and the table totals from its rules what version 3
  totalled from its names: B10 6.5 m over 1,200 m², the strip 19,800 / 4,200 m thick over 4,200 m², no length, a width
  of 150,000 / 4,200 m and a dip of 28,800 / 4,200° (each to 1e-12, the rest exact). The file keeps its bytes until
  saved, is version 4 once saved, then opens with nothing to convert.
- **The step on its own** (`one_rule.rs`, 6): each older rule name and the measures, a weight naming the dataflow's
  own volume field, a measure with an unusual rule kept and said, a field already under `rule` left and a rule no
  build wrote refused, a table's measures, and the whole step on dataflows, workflow steps and tables with what it
  says.
- **The by-block total by hand** (`zd-core`): the same strip built with rules, every answer above again, a field of
  another name totalling as the thickness does because its rule says so, a field in no folder averaged plainly
  ((4 + 8) / 2), and one block in two cases counted as two.
- **Words and JSON** (`zd-core`, `zd-script`): each of fourteen rules written as words and as JSON and read back the
  same, in any case; a script's `adds=` in the new words and the six older ones.
- **Refusals** (`zd-reserves`): a weight that isn't the volume, each rule units can't work, a volume that doesn't add
  up; and six fields over two units adding up by their rules.
- **A library from before versions** (`zd-io`): three items and an add-on under `add_up` read with today's rules, the
  file's bytes unchanged by reading, version 2 once written; a newer library refused; an unknown rule naming its item.
- **The run** (`zd-commands`): a run writes each field's rule on its column, a thickness stacked and a width and a
  dip by area, where those columns had none before.
- **New columns** (`zd-commands`, `zd-script`): two solids of one block 10 m and 4 m thick, read as rows, stack to
  14 m from the rule their thickness starts with; a typed-in width, a CSV's thickness and dip with the reason said,
  and a script's column start the same way, and any other name has no rule.
- **The app** (367 tests): the picker's nine choices to and from rules, units added up by rule, the by-block words,
  the Fields dialog's starting total by a field's name, and the schema sheet's four cells.
- **Every table here, `main` against this branch** (counts only): 23 project files and 17 project folders, four of
  the files and nine of the folders client data. Their 28 tables had every number column totalled over all its rows,
  each group of its first three levels and its first 300 rows, 807,699 totals: the same from each build to the last
  digit. Their 11 dataflows and 2 saved by workflow steps hold 288 fields, each adding up over units as it did. No
  client project holds a table or a dataflow.
- **In the running app** (this branch's release build, the app's own checks on the demo pit): case 77 of 77, dataflow
  64 of 64, library 29 of 29, fields 34 of 34 on a demo saved in November and brought up as it opened, CSV mapping 18
  of 18, checks 11 of 11, take in again 11 of 11, ranges 12 of 12, analyse 21 of 23 (its two copies to the clipboard
  got no answer with the window run unattended).
- **Kept files:** `version-4.zdp`, `tables-version-4.zdp` and `rules-version-4.zdp`.

## Known limits

- **A column made some other way and named for a measure has no rule.** A table a schedule writes, or a field added
  from the schema sheet with its rule left blank, is not given one by its name. It shows no total until it is given a
  rule in Fields.
- **A by-block field in no folder is averaged plainly.** The areas a thickness, a width or a dip is weighted by are
  the `area` in the field's own folder, as before; a field at the top level has none beside it.
- **A dataflow's measure with an unusual rule keeps it, and its table column changes at the next run.** A thickness
  that wasn't summed, or an area, length or dip that wasn't largest, kept its rule over units; the table used to total
  its column by block whatever that rule was, and from the next run totals it by the rule kept. Opening says which
  fields. None is known outside the tests.
- **A kept field in a library has nowhere to be said.** A project's opening note names it; reading a library has no
  note, so the same field in a library item is brought up without a line.
- **A weight in a dataflow is its volume, by name.** The older rules said "by volume" and meant the dataflow's volume
  field; the rule now names it. A dataflow whose volume field is renamed has to have its weights renamed with it, and
  is refused on save until they are. The run's own tonnes-weighted ROM and in situ quality columns still name
  `volume`.
- **Approximate qualities in a dataflow are not built** (Tim's fourth call): a dataflow refuses an approximate rule,
  and a table's column can still be given one in Fields.
- **The calculated column editor shows a by-block rule as "From its inputs",** as it does a ratio, and saving from it
  writes that. A by-block rule on a calculated column is set in the Fields dialog or the schema sheet.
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
