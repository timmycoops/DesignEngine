# 0118 — Levels are the structure, fields sit inside it: a table's levels named before any data, each owning its words; inputs fill them by name; the whole schema edited as one sheet, applied in one go

Date: 2026-12-05 · Status: accepted (Tim, 2026-12-05: "Yes, go ahead" on the plan and its sketch,
`docs/briefs/2026-12-05-levels-and-fields-prototype.html`, with the schema sheet)

## Why

Tim, 5 December, on a new table: "Why cant i create levels when i make a new table ?" Levels… was empty. A level was a
words column promoted to be one (`Table::set_levels` refused "the table has no column strip to be a level"), so a table
had no levels until an input brought words columns. That missed 0117 decision 5 ("Levels are added, ordered and renamed
before any data"). Then: "The levels control everything in the table dont they from a structyyure they arent a field ?"
and "It should be very simple logic that levels control thge data structyure and fields are what sits inside that
structure. The ui needs to complement this logic as well".

And before starting: "i also want to ensure its easy to bulk update the table schema in some fashion … having only
buttons and forms is slow and the ability to do lots of changes quick will be important in future use cases". The
Fields… dialog sets a field's rule, basis and unit a row at a time and can't add, rename, take out or reorder one.

## Decision

The rule: **a table's levels are its structure**; every row is one node, a position on each level (Strip 3 › B1 › U).
**Its fields are what each node holds**: tonnes, BCM, ash, a process word. A level is never a field and a field is never
a level, and every screen shows them apart.

1. **Levels are named before any data.** Setting a level the table has no column for makes its words column, empty in
   every row. Build's Schema is two parts, Levels then Fields; Levels… on a new table takes a typed name, or one click
   for Strip › Block › Seam or Strip › Block › Bench.
2. **A level owns its words.** Its column is the level's, not a field: the field lists (Fields…, + Field, Build's
   fields) leave level columns out. A level renamed renames its column; a level taken out leaves its words as a words
   field, never dropped; a words field can still be made a level, so every table made before opens as it was.
3. **Inputs fill the levels by name**, case ignored (an attribute `STRIP` fills Strip). Each input says how it filled
   them (Strip ← strip ✓, Seam: no seam attribute, 622 rows without one), with a pick of which attribute or CSV column
   fills a level whose name differs, kept with the input.
4. **The Grid shows structure, then fields**: level columns at the left, shaded, under a Levels heading, always shown;
   fields after. Analyse and Ranges already go along levels first.
5. **Steps follow the table's levels.** A reserves dataflow added as a step is matched to the table's levels by name; a
   level it lacks or adds is said when the step is added, not found at Run.
6. **The whole schema is edited as one sheet** (Edit schema): a row a level and a row a field, levels first; name, level
   or field, words or numbers, unit, basis, how it adds up, weighted by, what fills it. Type over a cell, Find to pick
   many and set them all from one cell, Ctrl+D to fill down, drag to reorder, Delete to take a row out, type in the last
   row to add one. Copy to Excel and Paste from Excel with the same columns; Copy from a table… brings another table's
   schema in as changes. Nothing is written until Apply, which says what changes (changed, new, renamed, taken out),
   checks it all first with each problem on its row, and is one undo. It replaces the Fields… form.
7. **One command applies a schema change**: `table.schema`, levels and fields added, renamed, reordered, set or taken
   out in one run, refused whole with each problem named. The sheet, the Text view and Python all go through it.
8. **The schema as text**: the same sheet a line a level set or field (`Insitu\Coal\ash  %  air dried  weighted by
   Insitu\Coal\tonnes`), edited in the app's Text view, read by Copy for AI, and got and set from Python.

Workstreams: **ws1** the engine (levels own their columns, inputs fill them, `table.schema`); **ws2** the app's two-part
Schema, Levels… from nothing, the input's fill line, the Grid's level columns; **ws3** the Edit schema sheet; **ws4**
the Text view, Copy for AI and Python.

## Built

- **Workstream 1a, levels own their words and inputs fill them** (`tables/levels-structure`).
  - `Table::set_levels` (`zd_core::table_model`) takes levels from nothing: a level the table has no column for gets a
    words column, Source, empty in every row; one with a column of its name, case ignored, takes that column and keeps
    its name. Refused whole, nothing changed: a level of a numbers field ("make it words first"), a blank name or one
    with a folder, a level named twice, a position listed twice, two nodes of one name. It returns `LevelsSet` (the
    positions added, the levels made); `table.levels` says the levels made ("Strip, Block, Seam new, empty in 0 rows").
    `Table::is_level` says whether a column is a level.
  - A level taken out leaves its words as a words field; nothing is dropped.
  - Inputs fill the levels by name (`fill_levels` in `builtin/table_inputs.rs`, run by `merge_input_rows`, so solids,
    a CSV, rows by hand, Refresh and reading the solids again all do it): the column picked for a level, copied so the
    field stays filled, else the input's column of the level's name, case ignored, renamed to the level (an attribute
    `strip` fills Strip and isn't kept as a field beside it; a number 3 is the word 3). What's read says how
    (`levels Strip ← strip, Block ← block, Seam isn't in it (8 rows without one)`).
  - Picks: `SolidsIn.levels` and `CsvIn.levels` (level, column), kept through `set_setup`; `table.input_levels` sets
    them and copies the level's words on that input's rows from the column now; an empty column takes the pick off.
    Refused for a reserves table (its dataflow names its levels), by hand (the names typed fill them), a level the
    table hasn't got, a field it hasn't got, another level.
  - `TableInputView.levels` (`LevelFill`: level, from, filled, without) and `picks` for the Build tab; the field lists
    (`TableModelView.fields` and `words`) leave level columns out, guessed levels of an older table included.
- Tests: `crates/zd-commands/tests/table_levels.rs`, strip 3's eight solids (exact counts and words): a new table set to
  Strip › Block › Seam has three empty words columns and no fields; the solids fill Strip (3 as "3") and Block by
  name, Seam unfilled in 8 rows and said; Seam picked from horizon gives the eight nodes 3_B1_OB … 3_B2_L, each once,
  kept on reading the solids again with horizon still filled; the refusals. A CSV's words `block` becomes the level
  block, its numbers `strip` refused as a level. Rows typed in with `STRIP` fill Strip; levels taken out are fields
  again. A table whose levels aren't set (every table made before) is unchanged: the workspace's tests pass as they did.

- **Workstream 1b, the whole schema in one go** (`tables/table-schema`).
  - `table.schema` (`builtin/table_schema.rs`, `apply_schema`) takes the levels top down, the fields in order (each
    naming what it `was` where renamed) and the fields to take out, on a copy of the table, checked whole before
    anything is written: one refusal, naming the row, writes nothing; one run, one undo. In order: renames, the levels
    (a numbers field moved up to be a level made words first, said; a level left out made a field again, said), fields
    taken out (the values lost counted), new fields, each field's settings (numbers or words, unit, what fills it,
    basis, rule), then the columns ordered: input, the levels, the fields as listed, the rest as they were.
  - `Table::rename_column` (`zd_core::table_schema`) carries every rule, level, pick, view, chart, check and range
    that names the field; refused where the name is taken or blank, a level would have a folder, or a calculated
    field's formula reads the old name. `retype_column` turns numbers into words (dropping rule and basis, said) and
    words into numbers only where every word is one (commas dropped), naming the first row that isn't; refused for a
    level, a calculated field, a field a ratio or formula reads. `take_out_column` refuses `input`, a level, and a
    field a rule, formula, chart, check or range reads; views drop it, said.
  - Refused besides: a name twice, two fields swapping names ("rename them in two goes"), `input` renamed, a field row
    that is a level, a calculated field made by naming its kind, words given a basis or a weight. On a reserves
    table, what its dataflow writes is renamed, retyped or taken out in the dataflow.
  - Decision 5: a reserves step added or set matches the table's levels to its dataflow's by name, case ignored,
    taking the dataflow's spelling, and says which table levels it leaves empty and which levels it writes as words
    fields (`match_reserves_levels` in `builtin/table_build.rs`); a reserves run keeps the table's levels.
- Tests: `zd_core::table_schema` (a rename carries ash weighted by tonnes, (10 × 100 + 14 × 300) / 400 = 13 % to
  1e-12; words become numbers only where every word is one; a field something reads is refused, one nothing reads
  goes). `table_levels.rs`: one Apply makes strip and block the levels Strip and Block (strip 1, 1, 2 as words),
  renames coal and ash with the weight following, ash weighted by coal still (10 × 100 + 14 × 300 + 12 × 200) / 600
  = 12.667 % to 1e-12, adds cv, takes out a note (1 value lost), orders input, levels, listed fields, the rest; one
  undo puts the table back exactly. Nine refusals each leave the table exactly as it was. `table_build.rs`: a reserves
  step on a table with Strip › Block › Seam › Zone takes strip, block, seam by its spelling, leaves Zone empty, says
  pit and bench are written too, and the run keeps the levels and 70,000 m³ of coal.

- **Workstream 2, the app shows levels apart** (`tables/levels-app`).
  - Build's Schema is two parts: Levels, shaded, the chain top down with each level's count of positions (the first
    dozen on hover), then Fields. A table with no levels offers Strip › Block › Seam and Strip › Block › Bench in one
    click (`table.levels`), or Levels… to type its own.
  - Levels… takes a typed name at the bottom (a new level, its words column made empty; or a words field of that name,
    case ignored, which it takes), the one-click sets when there are none, and the words fields as before. A level with
    no positions says an input fills them by name or by a column picked.
  - Each input on Build says how it fills every level under it (`Strip ← strip ✓`, `Seam: not in it, 8 rows without
    one`), in the warning colour where rows go without, with a column picker beside each for solids and a CSV
    (`table.input_levels`; "by its name" takes a pick off).
  - The Grid puts the level columns first, top down, shaded, under a Levels heading, and the fields after them under
    Fields, in their own order; a table with no levels shows as it did (`levelsFirst`).
  - The words and order are `app/src/panels/levelWords.ts`; tests `app/tests/levelsApp.test.mjs` (the sets, a level
    typed in from nothing or from a field, refusals, the fill line's words with counts, levels first in the grid).

- **Workstream 3, the Edit schema sheet** (`tables/schema-sheet`).
  - Build's Edit schema… (in place of Fields… there) opens the whole schema as one sheet, `app/src/panels/SchemaSheet.tsx`:
    a row a level, shaded, then a row a field, with Name, Is, Holds, Unit, Basis, Adds up, Weighted by and Filled by.
    Names, units and weights are typed; the rest are picked. Find picks every row whose name holds the words typed;
    rows are picked by their ⋮ too (Ctrl and Shift for more), and a cell set in one picked row sets them all, each row
    that can't take it said. Ctrl+D fills a column down the picked rows; ⋮ dragged reorders; Delete takes the picked rows
    out (their values go on Apply, said); typing under the last row adds one. Ctrl+C copies the picked rows and Copy to
    Excel the whole sheet, tab-separated with the headings; Ctrl+V or Paste from Excel lays cells over the sheet from the
    cell clicked, as Excel does, rows past the end added, a header line skipped, each cell refused said by row and
    column. Copy from a table… lays another table's levels and settings over the same names, case ignored, and adds the
    rest. A row's Is set to level makes it a level (holds words, no unit, basis or rule); a level set to field keeps its
    words.
  - Nothing is written until Apply. As the sheet changes the engine checks the whole change on a copy, nothing written
    (`table_schema_check` in the shell, `apply_schema`): under the sheet, `4 changed, 1 new, 0 renamed, 0 taken out`,
    then what Apply would do or the first refusal naming its row; a blank name or a name twice is said before the engine
    is asked. Apply runs `table.schema` once (`schemaChange`: the levels only where they changed, every field by name
    for the order with only what changed on it, the fields taken out), one undo. Undo all puts the sheet back.
  - The sheet's rows, cells, picks, fill, paste, copy and the change it sends are `app/src/panels/schemaRows.ts`.
  - Tests: `app/tests/schemaSheet.test.mjs` (Find "ash" picks the four ash fields and air dried in one cell sets them
    all, only that sent; Ctrl+D and its refusals; a rename, a new field, a field taken out and a level made a field
    sent as one change with the counts; Copy to Excel then Paste from Excel gives the same sheet cell for cell, a paste
    at a cell and past the end; Copy from a table). `table_levels.rs`: the JSON the sheet sends taken whole, ash still
    weighted by coal under its new name, 12.667 % to 1e-12.

- **Workstream 4, the schema as text** (`tables/schema-text`).
  - `zd-commands/src/builtin/table_schema_text.rs`: `schema_text` writes a table's schema a line each, the levels first
    (`levels: Strip › Block › Seam`, `none` for none), then a line a field in the table's order, calculated fields last:
    `Insitu\Coal\ash: %, air dried, weighted by Insitu\Coal\tonnes, a step`. Each setting is set off by a comma: words
    (numbers unsaid), the unit as written, the basis (in situ, air dried, as received, dry), how it adds up (adds,
    weighted by a field or a field × a factor field, approximate by, same with largest, smallest or words, ratio of one
    field per another, worked out again), what fills it (the input, typed in, a step, a formula) and `was <old name>`
    for a rename; `#` starts a note. `schema_from_text` reads it back as one `table.schema` change: a field left out is
    taken out (`input` and the levels kept), a field named on the levels line becomes a level, `Panel (was Block)`
    renames a level; a line it can't read is refused as `line N: …`, naming the word. A calculated field sends only its
    name, unit and rule; its formula stays in its editor. `schema_brief` is Copy for AI's text: the rules, what levels
    and fields are, and the schema in a fenced block to give back whole.
  - The app: Edit schema… has Sheet | Text. Text shows the schema in a text box; as it's typed the engine reads it and
    checks the change on a copy (`table_schema_from_text` in the shell), said under it as the sheet's check is; Apply
    runs `table.schema` once, one undo; Undo all puts the text back. Copy for AI copies the brief with the text as typed.
    Changes in one view are applied or undone before the other is shown, since each is read from the table as it stands.
  - Python: `Session.schema_text(table)`, `schema_brief(table)` and `set_schema_text(table, text)`, which runs
    `table.schema`.
  - A reserves Run again kept a level whose column was empty (Zone) without its column; the merged table now owns a
    column for every level (`Table::own_level_columns`), so the schema reads back the same after a run.
  - Tests: `table_levels.rs` (the text exactly as written; read back as no change; an edit renaming a level and a field,
    making seam a level, typing in cv and leaving note out sent as one change, ash still weighted by coal under its new
    name, 12.667 % to 1e-12, one undo; five lines refused by number); `table_build.rs` (a reserves table's text read
    back as no change after a run, Zone a level with its column); `test_session.py` (get, edit and set from Python, one
    undo, a bad line said by number); `schemaSheet.test.mjs` (the Text view's parts and the shell's two commands).

## Known limits

- Not yet tried by hand in the app: the two-part Schema, Levels… from nothing, the fill line and its picker, the Grid's
  Levels heading.
- The fill picker lists the table's fields, not only the columns that input brings.
- `table.levels` still refuses a numbers field as a level; `table.schema` makes it words first.
- Fields… stays for one field's settings from the Grid's header and Ready's fixes (fraction sets, a ratio's fields, a
  same total's words); the sheet shows a ratio and worked out again but sets them only there.
- Not yet tried by hand in the app: the sheet, its keys, Excel copy and paste, Copy from a table, the Text view and its
  Copy for AI.
- The text sets a ratio's two fields and a same's words, but not a fraction set; those stay in Fields….
- A rename isn't followed into scripts (table and object scripts) or a dataflow's own field names; a formula reading
  the old name refuses the rename, a script doesn't.
