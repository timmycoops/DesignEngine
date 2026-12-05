# 0119 — A level's positions are the record: typed or taken from data, a level Fixed or Open, a row off a Fixed list said and never added

Date: 2026-12-05 · Status: accepted (Tim, 2026-12-05: "Yes, go ahead" on the Positions plan)

## Why

Tim, 5 December, in the Levels dialog of a new table with Pit › Strip › Block › Seam › Bench and no data: "How do i
control the levels ? The name of the level is one thing but the name of the value in the level where do i set them ?"
A level's positions (Strip 1, 2, 3; Block B1, B2) came only from data: an input column of the level's name, or the
column Build picks. Every word a row brought was added at the end of the list and flagged new, so `B1O` or `S3` became
a block or a strip without a word said against it. Then: "We need the ability for both - a schedule will be a
combination of ensuring the record names are consistent and the reserves are required to match that table logic is a
really important feature".

## Decision

1. **A table owns each level's positions, filled either way.** Typed: one at a time, a list (`U, M, L`), a range
   (`1-20`, `B01-B12`, kept to the first's zero padding), or a column pasted from Excel. Or from data: Add what the
   data brings takes the words its rows hold. A position with no rows is kept, an empty node, so a schedule's record
   names exist before the design does.
2. **A level is Open or Fixed.** Open is as before 0119: a word a row brings is added at the end, flagged new. Fixed: the
   list is the record, and a word not on it is never added. A level is made Fixed when its positions are typed or by
   Fix this list. A table saved before 0119 opens with every level Open, so nothing changes for it.
3. **A row off a Fixed list is said, never dropped or renamed.** Its rows are kept as they are; what's off is said by
   level, word and how many rows (`Block: B13 isn't on its list, 4 rows`; a row with no word for a Fixed level is off it
   too). The Grid opens on them. It's fixed by adding the word to the list, or by fixing the source.
4. **The reserves are checked against the table.** A reserves Run again, an input read or rows typed in say the rows
   off a Fixed list. The run goes on, as a failing check doesn't stop one (0117), and Ready for a schedule has a fifth
   line, Every row on its levels' lists, failing until each is fixed, so a schedule can't map the table meanwhile.
5. **Positions travel with the schema**: the Edit schema sheet and its Text view (`levels: Strip [1-20] › Block
   [B01-B12] › Seam [U, M, L]`), Copy from a table and Python carry each list and whether it's Fixed.

Left for later: a name map, `S3` in the solids read as Strip 3 without changing the data. Decision 3 makes the
mismatch seen first.

Workstreams: **ws1** the engine (Fixed levels, typed positions and ranges, rows off a list said on runs and inputs, the
Ready line); **ws2** the app's positions box on each level, Add what the data brings, the Fixed switch, rows off a list
with their fixes, empty nodes shown; **ws3** positions in the sheet, the text, Copy from a table and Python.

## Built

- **Workstream 1, the engine** (`tables/fixed-positions`).
  - `TableLevel.fixed` (`zd_core::table_model`), saved only when true, so a table saved before 0119 opens and saves
    with every level Open. `Table::sync_levels` adds a word a row brings to an Open level only; a Fixed level's list is
    never added to. `Table::off_lists` gives each Fixed level's words off its list (`OffList`: level, word, "" for
    none, the rows), by level top down then first row, worked out whenever asked, never stored; `off_lists_said` says
    them, `Block: B1O isn't on its list, 1 row; Block: 1 row has none`, the first ten named.
  - `positions_from_text`: a level's positions as typed. Commas, semicolons, tabs and lines (a column pasted from
    Excel) set words off; `1-20`, `B01-B12`, `B01-12` and `S5-S3` are ranges, keeping the first's zero padding; a hyphen
    between words that aren't one prefix and a number (`U-L`, `A1-B3`, `RL-10`) is part of the word. A word twice or a
    range past 10,000 is refused, named.
  - `table.levels` takes `fixed` on each level and says the Fixed lists and any rows off them; `table.schema` keeps a
    level Fixed through a rename unless `fixed` is given (`SchemaLevel.fixed`). An input added or read again and rows
    typed in say the rows off a Fixed list in their message; a reserves Run again says them as a warning
    (`table.positions_off_list`), the run going on. The app's model gives `off_lists` and keeps `fixed` when Levels…
    sets the levels.
  - Ready for a schedule has a fifth line, Every row on its levels' lists (`ReadyLine::Positions`, short word
    `positions`): passing with no Fixed level, failing with the rows off a list, the Grid opened on the first word
    off one (Show them), or Levels… where the rows have none.
  - Tests: `table_positions.rs` (ranges, lists and a pasted column word for word, the refusals; Strip 3 and 4 and Block
    B1 to B3 typed before any data, eight solids all on them, Strip 4 and B3 kept as empty nodes; a slip B1O and a solid
    with no block taken in again, ten rows kept, both said, the list unchanged, the Open Seam taking its words, Ready
    failing on the slip's row; fixed at the source and read again; Fixed kept through a schema rename, then made Open;
    rows typed in checked; a level saved before 0119 read Open); `table_build.rs` (a reserves Run again with Block fixed
    to B1: one warning naming B2 and its rows, every leaf kept, the list unchanged, not ready); `scheduleReady.test.mjs`
    (the positions line's fix).

- **Workstream 2, the app** (`tables/positions-app`).
  - Levels… has a box on each level for its positions: a list, a range (`1-20`, `B01-B12`) or a column pasted from
    Excel, the paste laid in as words set off by commas, so a one-line box doesn't run them together. The engine reads
    the words (`level_positions` in the shell, `positions_from_text`); they go at the end of the list and the level is
    made Fixed, any already on it said. Each level has Open | Fixed. Each position has a × to take it off the list, and
    says its rows in its tip: `no rows yet`, dashed, for a node named before the design reaches it (`rows_at` in the
    model). A Fixed level's rows off its list show under it, orange: `+ B1O · 1 row` adds that word with a click, Add
    what the data brings adds all of them, and `2 rows with none` points at the source. Nothing is written until Set the
    levels, one `table.levels`, one undo.
  - The helpers are `app/src/panels/levelWords.ts` (`addPositions`, `takePosition`, `setFixed`, `offWords`,
    `addFromData`, `rowsWords`, `pastedPositions`).
  - Tests: `levelsApp.test.mjs` (typed positions make the level Fixed, those on it already said; take one off; Open
    again; rows off a list by word, Add what the data brings leaving the blank; rows in words; a pasted column);
    `table_positions.rs` (each position's rows, Strip 4 and B3 none).

- **Workstream 3, positions with the schema** (`tables/positions-schema`).
  - The schema text writes a Fixed level with its list in brackets, short: `levels: Strip [1-20] › Block [B01-B12] ›
    Seam`, an Open level by its name alone. `positions_words` (`zd_core::table_model`) writes a run of three or more
    with one prefix, counting by one up or down, as a range, the rest as words, and falls back to words wherever the
    range wouldn't read back the same (a prefix with a hyphen, padding that changes in the run). Read back, brackets
    make a level Fixed with that list; none make it Open, its positions kept; `Panel [P1-P3] (was Block)` renames and
    sets the list in one go. A list that can't be read is refused by its line: `line 1: Strip's list: 2 is listed
    twice`, or brackets not closed.
  - The Edit schema sheet has a Positions column: blank for an Open level, the list for a Fixed one. Typing a list makes
    the level Fixed, clearing it makes it Open; a field refuses one. Copy to Excel and back, Copy from a table and Apply
    carry it, one `table.schema`, one undo. The sheet's reading and writing of lists is a port of the engine's
    (`positionsFromText`, `positionsWords` in `app/src/panels/schemaRows.ts`), tested word for word on the same cases.
  - Python reads and writes the lists through `schema_text` and `set_schema_text`.
  - Tests: `table_positions.rs` (lists written short and read back the same; a table with Strip 1-20 and Block
    B01-B12 Fixed reads back as no change; Block renamed Panel with a new list, Strip's brackets dropped, Seam given
    one, one change, one undo; three refusals by line); `schemaSheet.test.mjs` (the same cases word for word; a level
    made Fixed and Open in the sheet, the change sent, a field refused, Excel and Copy from a table carrying the list);
    `test_session.py` (a CSV table's lists set by text, B9 off its list failing Ready's positions line, brackets
    dropped).

- **Levels… as a table** (`tables/levels-table`), after Tim on 5 Dec: "I really want a simple table that outlines the
  levels and the positions inside those levels - make it possible to have various sort options as well as manual list
  changes", then "We can easily update the positions in text as a bulk option as well? Also add manual positions
  easily?". Agreed on a sketch ("Build it as sketched").
  - Levels… shows the levels as a table on the left, a row each: Open or Fixed, the list in short (`B01 … B12 (12)`),
    its rows and the words off it. Picking a level shows its positions on the right as a table: order, position, table
    rows, and a note only where one is needed (no rows yet, new since the levels were set, typed since it opened); the
    rows off a Fixed list sit at its foot, each added with a click.
  - Orders rewrite the list, its order being the one a schedule follows: Natural, A–Z, Z–A, Reverse, Most rows, As the
    data brings them (by the first row holding each, `first_at` in the model beside `rows_at`), Top down for a bench,
    From the seam model for a seam.
  - By hand: rows picked (Ctrl or Shift for several) go to the top, up, down or to the bottom as a block, are dragged, or
    are taken off; positions typed (a word, a list, a range, a pasted column) go in at the end or above the pick, come
    in picked, and make the level Fixed. As text shows the whole list written short for a bulk edit, saying what it
    would change (added, taken off, the order, positions with rows coming off) before Apply.
  - Side by side shows every level's list in a column with its rows; Copy as a table puts them on the clipboard for
    Excel. Nothing is written until Set the levels, one `table.levels`, one undo.
  - The helpers are in `app/src/panels/levelWords.ts` (`orderPositions`, `movePositions`, `insertPositions`,
    `listText`, `listChange`, `listSummary`, `sideBySide`, `sideBySideTsv`), reading and writing lists through the
    tested port of the engine's.
  - Tests: `levelsApp.test.mjs` (every order on Block B01 to B12; moves as a block; typed positions at the end and
    above a pick, those on it already said, a word twice refused; the text written short, each change said, rows coming
    off named; the summary; side by side and its Excel text); `table_positions.rs` (`first_at`: B1's solids first, then
    B2's, none for an empty node).

## Known limits

- The tree and breakdown show only nodes with rows: a position with no rows shows in Levels… alone, so a strip of 50
  blocks doesn't fill the tree with empty ones under every strip.
- Not yet tried by hand in the app.
- A row with no word for a Fixed level is off its list, a level a solid can't fill (Bench on waste) included; Open
  such a level, or fill it.
- A word that looks like a range, a prefix and a number either side (`3-1`, `B1-B3`), is read as one when typed: such
  a word can reach a list only from data, never typed onto it.
