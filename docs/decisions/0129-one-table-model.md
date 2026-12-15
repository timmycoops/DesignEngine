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

Workstream 3 in detail (Tim, 2026-12-14: "I agree", to the six points and the four recommended answers):

1. **The default word goes on the level.** Where a solid with no word for a level is placed (pit `Pit`) was a `levels`
   attribute on the table's object, written by the first run and read back in six places. It is `default` on the
   level, and everything that read the attribute reads the level.
2. **Every way of making a table writes its levels:** a reserves run, a take-in, a CSV import, a table script and a
   schedule's result tables. Each writes the levels the guess gave, so nothing moves on screen. The two tables worked
   out only to be shown, the Objects table and the units at a step, name theirs the same way with no positions kept.
   The guess then goes: a table told no levels has none.
3. **A level renamed is renamed everywhere the table names it:** its inputs' picks, a CSV's mapping (the level or
   field a column of the file becomes, its levels top down, a level's one word) and the rows a row dataflow runs on.
4. **One seam test,** `is_seam_level`: a level named seam or horizon, in any case. The engine and the app use it
   wherever they ask which level is the seam.
5. **Every Run says where the dataflow's levels and the table's differ,** naming both lists and what the run does with
   each level only one side has, as a warning, and goes on. It was said only when a step was added or set.
6. **File version 5.** One step moves each default word onto its level, gives a table taken in and never run the
   levels its attribute named, and writes levels onto a stored table that has rows and none.

His four calls on it, each as recommended:

- **Run again brings the dataflow's default words to the table's levels,** and says so when one changes. The dataflow
  places the blocks, so the table follows it.
- **The default word is shown in Levels…, the schema sheet and the schema text** (`pit (else Pit)`). On a level a
  reserves dataflow writes it points to the dataflow and is refused on the table; on any other level it is typed.
- **A solids or CSV input does not start giving the default word** to a row with no word for a level. It stays as it
  is.
- **Seam or horizon, any case, everywhere,** knowing it can move a number where a level is named `horizon`.

Workstream 4 in detail (Tim, 2026-12-15: "I agree", to the four points and the three recommended answers):

1. **One loop for a block column:** a step run, then the volume balance, stopping with the Run's sentence. The Run,
   Open its column, a formula's trace from a dataflow and from the notebook, the units at a step and the Reserves
   case tab all call it. Before, only the Run's loop checked the balance.
2. **One "table row as a unit"** and one batch runner, for calculated columns, row dataflows and object scripts. A
   calculated column matches parameter rows on the row's words and numbers, as a row dataflow does.
3. **Every preview reads the table's setup as it is now,** so Open its column and its trace show what a Run would
   give today. Where the setup differs from what the column was last run with, what has changed since says so.
4. **Checked as the others were:** known answers, the demo's recorded totals, every table here totalled by `main`
   and by the branch, and the Reserves case tab timed before and after.

His three calls on it, each as recommended:

- **A column that doesn't balance in a preview stops at that step** with the Run's sentence, and the Reserves case
  tab counts it as stopped, as a Run leaves it out.
- **A subtotal a calculated column works from its own inputs matches on a number only where every row of the group
  holds the same number,** as it does for words.
- **A reserves table with no setup is given one as the file opens** (file version 6): the settings of the run that
  made it, from the run log, its blocks named one by one, said. Nothing reads a table's settings from the run log
  after that.

Workstreams 1 to 4 each change what a file holds, so each moves the file's version by one with its own step (0126).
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

**Workstream 3: levels from one place** (2026-12-14). The file's version is 5.

- **The default word is on the level.** `TableLevel` holds `default` beside its positions and Fixed or Open. The
  `levels` text attribute on the table object is gone, and so is everything that read it: the views that match a
  solid to its leaf, take-in again, the schedule's reader, the report and the app's bridge read
  `Table::level_defaults`.
- **Every maker writes its levels** (`Table::start_levels`): a reserves run and a take-in the dataflow's
  (`Dataflow::table_levels`, default words with them); a CSV with a mapping the mapping's; a CSV read whole and a
  table script their words columns (`levels_from_words`); a schedule's event log its unit, process and the plan's
  levels; rows read from solids the levels the table already keeps. The Objects table and the units at a step, worked
  out only to be shown, name theirs with no positions (`name_levels_from_words`). `guessed_levels` is gone:
  `level_names` is the table's own list and nothing else.
- **A rename follows** (`table_schema.rs`): beside what it already reached, into the table's CSV inputs' mappings
  (a column that becomes the level, the mapping's level list, a level's one word) and the rows its row dataflows run
  on, and the command says which.
- **One seam test** (`table_model::is_seam_level`: seam or horizon, any case; `levels_above_seam`). The by-block
  totals, the dataflow's split into a block's levels and a column's, the reserves views, the report's seam
  grouping, the schedule's tasks and groups and Ready for a schedule call it; the app's `isSeamLevel` is the same
  test for the pivot's default, the breakdown and Levels….
- **A Run says where the levels differ** (`Code::LevelsDiffer`, a warning, and the Run goes on): "Strip 3: its
  levels and Reserves's differ: the table's are pit › strip › block › seam › bench, the dataflow's pit › strip ›
  block › seam › stage; stage is written as a words field, not a level; bench gets no words from the run". A Run
  again writes the dataflow's default words onto the table's levels and says each that changed ("pit: West (was
  Pit)").
- **The default word is shown and, off a reserves table, edited.** Levels…, the schema sheet (a tenth column,
  Default word) and the schema text (`pit (else West)`) show it. On a reserves table the level a dataflow writes
  points to the dataflow and is refused in a sentence if changed (`level_default`); on any other table it is typed.
- **The file's step from version 4** (`zd-io/src/migrate/levels_one_place.rs`) moves each table's `levels`
  attribute onto its levels by name, case ignored, and removes the attribute. A table with no levels takes those of
  its words columns (an event log only its words columns before its first folder), or, with no rows, the levels the
  attribute named. It says how many tables of each. `Stored` carries a table's attributes to the steps, and both
  readers write them back.

Tests, all synthetic:

- **A file the build of version 4 wrote** (`zd-io/tests/data/levels-version-4.zdp`, and the same project as a
  folder), by that build's own writer (PR #395, commit 32beeea): a reserves table whose `levels` attribute gives the
  pit the default word West; a table taken in with the dataflow and never run; a script's table and a schedule's
  event log with rows and no levels. Brought up, the reserves table's pit level holds West and positions West, strips
  1 and 2, block B1, seams U and L, its ROM coal volume still 3,500 m³ (exact) and no attribute; the table taken in
  has the dataflow's four levels and no columns; the script's table has strip (2, 10) and seam (U, L); the event log
  has Unit, Process, strip and block. The three lines said are checked word for word. The file keeps its bytes until
  saved, is version 5 once saved, then opens with nothing to convert. The folder goes through every step, so the step
  from version 2 gives its event log all seven words columns first (Known limits).
- **The step on its own** (`levels_one_place.rs`, 4): an attribute onto levels of its names, a table never run taking
  the levels its attribute named, rows and no levels, and a table with nothing to bring up left byte for byte.
- **A table's levels are its own** (`zd-commands/tests/table_take_in.rs`): two blocks of 70,000 m³ of coal and
  110,000 m³ of waste (to 1e-9 throughout) taken in with the dataflow's levels; the first Run says nothing new; a
  default word changed on the table is refused by Levels… and by the schema; changed in the dataflow, the next Run
  brings it and says so; a dataflow with bench gone and a stage added is warned of in the words above, the table
  keeps its levels and the volumes hold.
- **The seam, however it is spelt** (`zd-core`, `zd-commands`): a block is the levels above `seam`, `Seam` or
  `Horizon`; a by-block value and the report's grouping give the same figures under a `Horizon` level as under
  `seam`; a solid with no pit is placed by the level's default word West and on no leaf without it.
- **Default words** (`zd-commands/tests/table_levels.rs`): set on a table, kept when not given, cleared by a blank,
  and written and read back in the schema text with `(was …)` beside it in either order.
- **A rename** (`zd-core`): strip renamed to Strip follows into two CSVs' mappings (one with a strip column, one
  whose every row is strip 9) and the rows a row dataflow runs on; a field renamed reaches only the mapping that
  fills it.
- **Each maker** (`zd-commands`, `zd-sched`, `zd-script`): a CSV read whole has its five words columns as levels and
  no attribute; an event log has Unit, Process, Strip, Block and Seam with Start, Finish and Why as fields; a
  script's table has strip with positions 1 and 2; the Objects table and the units at a step name their words
  columns and keep no positions.
- **The app** (368 tests): the default word in the sheet's rows, cells, copy and paste, sent only where it changed;
  the seam test in the pivot's default and the reserves table.
- **Every table here, `main` against this branch** (counts only): 23 project files and 17 project folders, four of
  the files and nine of the folders client data; every one opens on both. Their 28 tables had every number column
  totalled as for workstream 2, 807,699 totals. Levels: the same names in the same order on 27 tables; the one that
  differs has no rows, had no levels, and now has the five its attribute named. Default words: the five
  tables with a `levels` attribute hold the same words on their levels, and no table keeps the attribute. Totals:
  805,063 the same to the last digit; 2,636 differ, all in four tables of two copies of the demo saved in
  mid-November, whose levels run strip › block › write › horizon › seam › …: the thickness and the area, the two
  by-block fields. There a block was the levels above seam, so each horizon was a block of its own; it is now the
  levels above horizon. Over all rows of one of the four the thickness goes from 13.3 m (a horizon's own, averaged
  by area) to 58.8 m (horizons stacked down a block) and the area from 5,971,144 m² (a block's footprint once a
  horizon) to 1,794,396 m² (once); the other three move the same way (in the other copy, 17.9 to 106.2 m and
  4,279,171 to 1,121,436 m²).
  Seven tables have a level named horizon, five of them with a level below it; the fifth is an event log with no
  by-block field. One table spells its seam level `Seam`; it has no rows. No client project holds a table.
- **In the running app** (this branch's release build, the app's own checks on the demo pit as the build before
  saved it, version 4, brought up as it opened): case 76 of 76, and 76 of 76 on a demo this build saved, dataflow 63
  of 63, library 29 of 29, fields 34 of 34, CSV mapping 19 of 19, checks 11 of 11, take in again 11 of 11, ranges 12
  of 12, analyse 21 of 23 (its two copies to the clipboard got no answer with the window run unattended, as
  before).
- **CI's set on Windows:** engine tests 1,457 passed and 57 ignored, the three lint runs clean, the bindings built
  and `test_session.py`, the app's typecheck, 368 tests and build, the shell's tests 37 passed. The workflow demo
  runs and its recorded totals hold.
- **Kept files:** `version-5.zdp`, `tables-version-5.zdp`, `rules-version-5.zdp` and `levels-version-5.zdp`.

**Workstream 4: one way to run a column** (2026-12-15). The file's version is 6.

- **One checked step** (`run_checked`, `reserves_run/column.rs`): a step run, then the column's volume held against
  what came in, to 1e-9 of it as before (`BALANCE_TOLERANCE`), stopping with the Run's sentence. The Run's loop, a
  formula's trace from a dataflow, Open its column, the notebook's trace, the units at a step and the Reserves case
  tab's step all call it; nothing else runs a step.
- **One table row as a unit** (`zd-commands/src/row_units.rs`): a row's fields, its attributes, the first parameter
  row that fits them, and one batch runner that runs a batch a row at a time only where the formula stops in it.
  Calculated columns, row dataflows and object scripts are made from it, and each says a stop the same way. A
  calculated column's row is matched on its words and its numbers. A group worked from its own inputs is matched on
  a word or a number only where every one of its rows holds the same.
- **Previews read the setup as it is now.** `rerun_params` is the one reader: Run, Run again, Open its column, the
  notebook's trace, the units at a step and the Reserves case tab take the table's setup from it. Where the setup
  differs from the run that made the table, what has changed since names it: "Reserves Base's setup (its own
  parameter rows)", and likewise its dataflow, add-on dataflows, parameter tables, seam model, where its fields come
  from, its input table and the blocks it picks (`setup_changed`).
- **A table's settings are its setup and nothing else.** `setup_of` no longer takes the run log, and a table with no
  reserves dataflow is refused in a sentence. The Setup view's `held` flag and its line "From the run that made it"
  are gone. The run log still says which run last wrote a table (`table_run`): what has changed since is judged
  against it, and a Run again is named as it was.
- **The file's step from version 5** (`zd-io/src/migrate/setup_from_the_log.rs`) gives a reserves table with no
  reserves step the settings of the run that last wrote it: the run its revision came from where that is a reserves
  run, else the last reserves run before it that made or revised the table and wasn't undone, so values entered
  since and a run undone don't mislead it. The run's dataflow, add-ons, parameter tables, seam model or stack, own rows and sources
  become its reserves step, and its blocks its solids input, named one by one (or the table it read in place of
  blocks). It says how many tables and names them. A table with a reserves step, one no reserves run wrote, and a file
  with no run log are left byte for byte. `Stored` carries a table's id and the run its revision came from
  (`made_by`, `each_made`), given by both readers, and the run log to read.

Tests, all synthetic:

- **The one checked step** (`column.rs`): OB 10 m over 4 m of coal, 100 m by 50 m, is 70,000 m³ in (to 1e-6 m³). A
  step that keeps it passes; judged against 5,000 m³ more it has lost 5,000 m³ and against 5,000 m³ less made it,
  each in the Run's sentence word for word; half the tolerance (0.000035 m³) passes and twice it stops.
- **A step that stops a column stops it in every preview** (`zd-commands/tests/reserves_run.rs`): a formula that
  halves U's coal, edited in and not saved, is refused on the first unit it sets the volume of. The units at a step,
  Open its column and a traced formula cell each give that sentence; the step before has both columns; saved and run,
  the Run says the same of both.
- **A preview on a changed setup:** a table run with waste at RD 2.3 is given a row of its own, waste at 2.5. Open
  its column and the units at a step show 2.5 with no run, and what has changed since says "Reserves Base's setup
  (its own parameter rows)"; run again, nothing has changed since.
- **A table row as a unit** (`row_units.rs`, 4, and `table_calc.rs`): bench 4's row loses 0.4 m and the rest 0.1 m
  from a parameter table that filters on bench. On a grid by strip, strip 1 (benches 3 and 4) takes 0.1 m, strip 2
  (bench 4 alone) 0.4 m and the whole table 0.1 m. Before, every row and group took 0.1 m. Ash doubled over four rows
  with one that stops gives 20, a stop, 60 and 80.
- **A file the build of version 5 wrote** (`zd-io/tests/data/setup-version-5.zdp`, and the same project as a
  folder), by that build's own commands and writer (PR #396, commit a472442): strip 3's two blocks as nine solids, a
  dataflow, and its run log. `Reserves` (every block, a comment entered since its run) and `Reserves B1` (B1's four
  solids) hold no setup; a third run was undone; `Reserves kept` holds its own. Beside it is what that build's own
  reader made of each table from the run log (`setup-version-5-read.json`). Brought up, each of the two holds that
  same dataflow and stack, and its blocks one by one resolve to the same 9 and 4 solids that reader picked;
  `Reserves kept` is as it was; the imported volumes are still 180,000 m³ and 90,000 m³ (to 1e-6 m³) and the comment
  is there. The line said is checked word for word. The file keeps its bytes until saved, is version 6 once saved,
  then opens with nothing to convert. The folder gives the same tables.
- **The step on its own** (`setup_from_the_log.rs`, 7): a run's settings and blocks; its own rows, a stack and a
  table read in place of blocks; a later run undone; values entered since; a run undone before values were entered,
  and one put back; tables left byte for byte; two tables said together.
- **Opened by a session and run again** (`reserves_run.rs`): each of the two tables has its own copy of the dataflow
  as the project opens, Open its column says nothing has changed since, and `Reserves` run again from its setup holds
  every number it held, to 1e-9 of itself, with its comment.
- **Every table here, `main` against this branch** (counts only): the same 23 project files and 17 project folders,
  four of the files and nine of the folders client data; every one opens on both. Their 28 tables' 807,699 totals are
  the same to the last digit. Eleven are reserves tables, all in five older copies of the demo; eight of them, in
  four of those copies, held no setup. The step gives all eight one, and each runs again under the same blocks
  (1,815 or 3,580) and the same settings `main` read from the run log. Every column of the eleven run to its
  dataflow's last step: 1,530 columns and 12,757 units, each unit the same on both builds. 990 of those columns stop
  on both builds, in seven tables whose dataflows are older than the densities step (coal with no in situ RD, or no
  moistures); none of the 540 that run is off balance. Four calculated columns, two reading a parameter table and one
  worked from its inputs: no value moves, on any row or group. No client project holds a table.
- **The Reserves case tab, timed** (the demo as the build before saved it, the engine's work behind the tab, median
  of 7, twice): Base, 90 columns through 15 steps, opens as read in 23 ms on both, reaches its last step with its
  totals in 86 to 87 ms on `main` and 91 to 94 ms here, and runs again in 19 ms on both; the 50 m case, 180 columns,
  35 ms, 161 to 163 ms against 150 to 152 ms, and 29 ms. The balance checked at every step costs nothing that shows.
  In the app the tab opens at loss with the whole case in 939 ms (925 to 1,040 ms on the build before) and runs the
  whole case again on a typed value in 573 ms (565 to 568 ms).
- **The run behind a table** (`reserves_run.rs`): run, run again, the second run undone and a comment entered, the
  run behind it is the first. The session's reader and the file's step find it the same way.
- **In the running app** (this branch's release build, the app's own checks on the demo pit as the build before
  saved it, version 5, brought up as it opened): case 76 of 76, and 76 of 76 on a demo this build saved, dataflow 63
  of 63, library 29 of 29, fields 34 of 34, CSV mapping 19 of 19, checks 11 of 11, take in again 11 of 11, ranges 12
  of 12, analyse 21 of 23 (its two copies to the clipboard got no answer with the window run unattended, as
  before).
- **CI's set on Windows:** engine tests 1,476 passed and 57 ignored, the three lint runs clean, the bindings built
  and `test_session.py`, the app's typecheck, 368 tests and build, the shell's tests 37 passed. The workflow demo
  runs and its recorded totals hold.
- **Kept files:** `version-6.zdp`, `tables-version-6.zdp`, `rules-version-6.zdp`, `levels-version-6.zdp` and
  `setup-version-6.zdp`.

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
- **A schedule's event log keeps who, what and where as its levels, not when and why.** The guess made every words
  column a level, so Start, Finish and Why were levels and each event's times would have been kept as positions.
  They are fields. This is the one place the levels written are not the levels the guess gave. A project folder (the
  older `.zdproj`) says no version, so it goes through the step from version 2 first, which still gives its event log
  every words column.
- **A rename doesn't reach a table that reads this one.** A table input's map names the other table's columns, and it
  is kept on the table that reads, not the one renamed. That table says the column is missing at its next Run.
  A solids input's filter names the solids' attributes, not the table's levels, and is left alone.
- **A reserves table's level keeps the dataflow's name.** It is renamed in the dataflow, as a run-written field is.
  A level only the table has gets no words from the run; a level only the dataflow has is written as a words field.
  The Run says both.
- **The dataflow's default word places a block only above the seam.** A run gives a block with no pit the pit's
  default word; a seam or a bench comes from the stack and the bench rules, never a default. The views that match a
  solid to its leaf use every level's default word.
- **A level named `horizon` is now the seam.** Before, only `seam` was, in any case. A table with a level named
  horizon above another level (a bench, or a seam level as well) now takes a block to be the levels above horizon:
  its by-block totals, a solid's value by block and the report's seam grouping follow. Four tables here move, all in
  two older copies of the demo (Built); a table a run writes today has a seam level and no horizon level.
- **The default word in the schema sheet's Copy to Excel is a tenth column.** A sheet copied by an older build and
  pasted here has nine, and pastes as before.
- **A library recipe keeps its levels by name.** Its dataflow carries the dataflow's default words, which the next
  Run writes onto the table. A default word typed on a table with no reserves dataflow is not in a recipe saved
  from it.
- **The Objects table and the units at a step keep no positions.** They are worked out each time they are shown;
  their levels are named so the grid labels a row as before, and nothing lists the words each holds.
- **Two conversions still run on every open:** the dataflows' one list of steps (`one_list_on_open`, 0115) and the
  commands the session runs as a project opens (filters as ranges, a table's own recipe). They work on this build's
  types and across objects, and are not table forms; they move into the file's steps when their own work is done.
- **The volume balance can't be tripped from outside.** A formula that sets a volume is refused before it, and the
  built-in steps keep it, so it is tested on the one checked step and not through a preview. It guards the engine's
  own steps. No column here is off balance on either build.
- **A table given its setup as its file opens names its blocks one by one.** It doesn't take up a block put on the
  layer later, as a table whose run picked a whole layer does; pick the layer in its Setup for that. A block since
  deleted is passed over.
- **That table then takes its own copies of its dataflow and parameter tables as the project opens,** as any table
  with a setup that doesn't own its recipe does (0112), in a `table.own_recipe` run the log records.
- **Only a table whose run is in the file's log is given a setup.** A reserves table with no setup and no reserves
  run in the log keeps none, and Run again says it has no reserves dataflow in its setup. None is known here.
- **The run log is still read for which run last wrote a table:** what has changed since is judged against that
  run, and a Run again takes that run's name. A table's settings are never read from it.
- **A formula's trace from the Dataflow tab and Python's `reserves_preview` run on the settings they are given** (a
  picked solid's layer and the first seam model; the caller's), not a table's setup: they are not a table's previews.
- **A group whose rows differ in a number takes the parameter row for any value of it.** Strip 1 with benches 3 and
  4 takes the row with no bench, as a group of two seams takes the row with no seam. Where every parameter row
  filters on it, the group fits none and its formula reads no value for that parameter.
- **No calculated column here moves with the match on numbers** (Tim's second call asked for before and after):
  the two that read a parameter table filter on words only. The known answer in the tests is the before and after,
  0.1 m to 0.4 m on bench 4.
