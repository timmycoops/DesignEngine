# 0112 — The Tables side lists Tables and Library: no cases, a table opens on its grid with its Recipe and its own Parameters a switch away, and the library holds what tables are made from. Agreed by Tim 2026-11-30.

Date: 2026-12-01 · Status: accepted (Tim, 2026-11-30: "Yes, all eleven" on the Recipe and library plan, its decision 9;
"Go for 2b", 2026-12-01)

## Why

Tim, 30 November, on the Table model (0111): "I dont think we need case on the tables at all - we can have as many
tables as we want inside a model and it will be up to the user to select the appropriate table to attach to a schedule."

The Tables side (0108) listed six sections down the chain: Inputs, Cases, Dataflows, Parameters, Results and Schedule.
A case was a reserves table seen a step at a time; its result was the same table seen as a grid, listed again under
Results; and every dataflow and parameter table of every case sat together under Dataflows and Parameters, so a
planner couldn't tell whose was whose. With 0111 workstream 2 a table owns its recipe (its dataflows and parameter
tables), and a library holds the standard ones to add to a table. The list had to follow.

## Decision

1. **Four sections**: 1 Inputs, 2 Tables, 3 Library, 4 Schedule. The list keeps its ids (`case` is Tables,
   `dataflows` the Library), so saved layouts, Find a command and every check find them.
2. **A table opens on its grid**, with **Recipe** (the step-at-a-time view that was the case) and **Parameters** (its
   own parameter tables and dataflows, each noting the library item and revision it came from, opened in the one
   editor) a switch away on its bar. Results and Parameters aren't listed: asked for (a cell's setting, a formula's
   Edit, Find a command), they open inside the table open, and with none open the Library.
3. **The table's bar** carries what's done to it whole: Copy table… (`table.copy`: its own solids and recipe, the copy
   opened), Compare with… (the recipe's differences first, then the totals that differ; the table it was copied from
   picked first), Save to library… (the whole recipe or one of its own, a new name or the next revision) and Add from
   library… (the item, its keys mapped to the table's levels or fields, the rows coming in and those left out
   previewed, then added as one undo). Update from library sits on each of its parameter tables that came from the
   library, showing the library's changes, the table's own and both before taking the library's.
4. **The Library** lists the project's dataflows and parameter tables no table owns (the originals kept when a project
   opened, "in the project"), the scripts formulas load, and the library file's items (each with its kind and
   revision). A library item opens with what it holds and Add to a table. The library file is set once on the machine
   (Choose… under the Library's rows, remembered on the machine, not in the project); Save to library asks for one when
   none is set.
5. **No cases on the Tables side.** New case is **New table**, and the table it makes owns its recipe at once
   (`table.own_recipe` after its run); Copy case is gone from the Recipe's + for the bar's Copy table; the top row's
   picker is a Table picker. Base stays only as the table the four figures are set against until Compare takes that
   over.
6. **Design options.** A workflow's cases on the Design side (0066) are renamed **design options**: Design options,
   New design option, Run all options. "Case" no longer means anything on the Tables side.

## Built

- Workstream 2b (`tables/recipe-library-app`):
  - Engine, without changing the project: `library_add_preview` (each key where the map, or the table's level or field
    of that name, puts it; the rows in and left out) and `table_recipe` (a table's recipe objects, its own or shared,
    each with its library note), in `zd-commands`.
  - Shell: `library_items`, `library_add_preview`, `library_save`, `library_changes`, `table_compare`, `table_recipe`;
    the summary's objects carry `owner`, `library`, `library_item`, `library_revision` and `copied_from`.
  - App: `tablesSide.ts` (four sections, `TableView`, `openObject` putting a table's own object in that table's
    Parameters, `params` and `results` redirected), `TableItem.tsx` (the bar, its four forms, the own objects with
    Update, a library item's view, the library file's line), `libraryFile.ts`; `TablesSidePanel` rewired; New table
    owning its recipe; the Design side's design options; Find a command's Table and Library.
  - Tests: `app/tests/tablesSide.test.mjs` (the four sections, owned objects kept out of the Library, a result opening
    as its table's grid, parameters opening in the table open or the Library, `openObject`), `tools.test.mjs`; bench
    `--library <project.zdp>` (the list, grid, Parameters and Recipe, Save to library, Add from library with its
    preview, Update from library, Copy table and Compare), with `--pictures`. The `--case`, `--dataflow`, `--fields`,
    `--shell` and `--workflow` checks follow the new list.

- Found by the bench at the desk (1 December) and fixed on the same branch:
  - A table whose recipe became its own (as a project opened, or New table) said its dataflow and assumptions had
    changed since its run, and the top row counted it out of date: its run had read the shared originals, and marking
    them as the library's revised them. What a run read is now judged against what the table reads now
    (`read_since`, behind both the grid's line and the case's state): an original it no longer names is passed over, a
    revision made only by `table.own_recipe` changes no number, and its own copy is said once anything else edits it.
    Each copy now carries `copied_from`, its original, so the case's setup check and the Recipe read the run's settings
    on the copies (`onto_own_copies`): a setting typed in the Recipe is drafted on the table's own table and runs live.
  - Open in the case and Show in the case opened the table on its grid: they now open its Recipe.
  - Update from library offered "Take the library's" with nothing to take: it now says the table is up to date with
    that revision.
  - The top row's picker shared the label "Table" with the Reserves table's own picker: it is "Table to run".
  - Tests: `recipe_library.rs` adds `a_table_owning_its_recipe_after_its_run_is_up_to_date` (kept as its own, copied
    for it, the copy noting its original, an edit to the original said only where it's read) and, in the open test, both
    tables up to date after conversion, Base's column reading its own dataflow and assumptions, and an edit to its own
    copy said by name.

- Bench at the desk, release build of this branch, a fresh workflow demo for each:

  | Check | Result |
  |---|---|
  | `--library --pictures` | 16 of 16 |
  | `--case` | 72 of 72 (main's build: 65 of 72) |
  | `--dataflow` | 56 of 59; the three left fail on main's build too (a folder and the stage groups in Properties, the balance check's own test) |
  | `--fields` | 17 of 17 |
  | `--shell` | 72 of 72 |
  | `--workflow` | 54 of 54 |

## Known limits

- A table converted by a build before this fix (opened and saved since 1b) has copies without `copied_from`: the top
  row says its setup changed, and a setting typed in its Recipe doesn't run live, until it runs again, once.

- The library file is one a machine; a site library shared over a network drive is the same file pointed at from each
  machine, with no locking beyond the write beside then swap.
- Base still marks one table for the figures; it goes when Compare is the way tables are set beside each other.
- Update from library goes row by row for parameter tables only (0111).
