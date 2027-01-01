# 0121 — The table screen: a table tab is the whole screen with a ribbon, Breakdown read like a Spry table, set-up beside the table, a pivot under Analyse

Date: 2026-12-07 · Status: accepted (Tim, 2026-12-07: "Yes, start both" on the Table screen plan, the five questions as
recommended)

## Why

Tim, 6 December: "I am really unsatisfied with the UI for the tables still. I don't think we have got anything feeling
right." Since 22 November about 17 table plans and 90 PRs each added a place: levels and fields could be edited in six
places, steps were listed in four, Run sat in two, and a table opened on Build with about 20 controls above the first
number. Most of it was never tried by hand.

His weekly jobs with a table: "I would open a table and look at the nodes to understand what is in the schedule. I
would run a dataflow after updating a parameter. Then it would be using the table as a reference for the schedule."
Setting a table up is not a weekly job.

A clickable prototype on the demo pit's real numbers went through eight versions on his word
(`docs/briefs/2026-12-06-table-prototype/`, not committed): "too many forms to get to a table. I want more right click
options to do the setup… A ribbon would feel better"; "the table to be the whole screen for each table with a ribbon at
the top… a levels button, parameters button, Dataflow button… The grid and balance should be buttons at the top… with
the table breakdown as the standard view type"; "Data fields down the page not in columns"; "the tree of nodes to
select from as a default view in the breakdown"; a Spry table "to ensure you understand my logic"; "Pivot tables are
really under the analyse option."

## Decision

1. **A table tab is the whole screen**: a header line, a ribbon, then the table. The inner tabs (Build, Grid, Analyse,
   Parameters, Ranges) go; what they held moves to the ribbon and to sheets beside the table.
2. **The header says what the table has**: leaves, levels, fields, inputs, steps and parameters, each opening its sheet;
   then Up to date or Out of date, and Ready for a schedule.
3. **The ribbon has four tabs: Home, Set up, Analyse, Share.** Home: Run, Put it back | View: Breakdown, Grid, Balance |
   Nodes: View nodes (Leaves or Children), Total column, Range, Follow the pick | Show: Down to, Find, Changed only, Plan
   by strip and block | Set up: Levels, Fields, Parameters, Dataflow, Inputs | Picked node | Ready for a schedule.
4. **Breakdown is the view a table opens in, read the way a Spry table reads.** The tree of nodes on the left, opened on
   the top record with it picked; fields down the page in their folders; the picked node's leaves (or children) across,
   headed by their path below the pick; the corner says the picked path; the total is the last column, with a switch; a
   zero shows as a quiet dash.
5. **Balance is Breakdown with the balance fields**, Unaccounted shown 0 ✓ or the figure in red. Today's stage summary
   and Where it ended are reached from a balance row's right-click and from Analyse.
6. **Grid is the records**: one leaf a row, for sorting across the pit, filtering, copying and typing in. No tree.
7. **Set-up opens as a sheet docked on the right, never a dialog in front of the table**: Levels, Fields, Parameters,
   Dataflow, Inputs. The Set up ribbon tab repeats them with their actions.
8. **Right-click works on everything the table shows**: a field, a node in the tree or a heading, a level, a position, a
   parameter, a step, an input, a folder.
9. **Run is one run and one undo**, and after it the line says what changed, each number shows its difference under it,
   Changed only narrows the tree and columns, and Put it back undoes the run.
10. **Analyse holds the looking-across tools**: Pivot table (a level down, a level across, one field, over the leaves
    under the pick, totals on both edges, each added up by the field's own rule), Chart, Saved views, Ranges, Checks,
    Compare with… and Report.
11. **The plan by strip and block is off until asked for.**
12. **How the table looks is display state saved with the project**, not a revision (`.claude/rules/app-ui.md`).

The five questions, as recommended: every leaf across with only the columns on screen drawn, up to 5,000, past which the
table says to pick a strip or block; Follow the pick kept as a switch; Main fields shown by default, Every field a
switch on the Fields sheet; a pivot is not saved in this plan; today's Balance summary from a right-click.

No object model change and no new command: one new read, `table_pivot`. No new library.

Workstreams, each tried by hand before the next: **ws1** the pivot read; **ws2** header, ribbon, Breakdown first;
**ws3** set-up as sheets; **ws4** right-click; **ws5** a run you can see; **ws6** Analyse; **ws7** tidy.

## Built

**ws1, the pivot read** (`zd-commands/src/table_pivot.rs`, `table_pivot` in the app's bridge and in Python). A level
down, a level across, one field, over the leaves under a node and a filter or range. Every cell, row total, column total
and grand total is that field added up over its own leaves by its own rule (`add_up_column`, or the calculated column's
own formula), so a quality's total is weighted over its leaves, never the cells averaged or summed. A cell with no
leaves is empty, not zero. Refused by name: a level the table hasn't, the same level both ways, a node deeper than the
levels, a field of words, a field with no rule ("set one in Fields").

Tests: seam × strip volumes whose cells, row, column and grand totals are known sums; ash weighted by tonnes whose
seam total (12,140 / 960) differs from its cells' mean; a node and a filter narrowing the leaves; the refusals. On the
reserves run (`reserves_run.rs`), for every field with a rule, the pivot's grand total is the Breakdown's pit value and
each strip's column total is that strip's node. Python: strip S2's ash 13.6 % on its own leaves, the whole 16.2 %.

Timings: the demo's tables (1,436 and 2,847 leaves) 0.3–0.7 ms a field. A made-up table the large mine's size,
144,000 leaves (60 strips × 200 blocks × 12 seams): seam × strip 34–36 ms, block × strip 56–58 ms, one strip's seam ×
block 18–20 ms.

**ws2, the screen** (#360). A table's tab is its header line (its name, its menu, what it has: leaves, levels, fields,
inputs, steps, parameter tables; Up to date or Out of date; Ready for a schedule), the ribbon (Home, Set up, Analyse,
Share) and the table. The inner tabs, the bar's view choice, the controls row and the filter bar went. Breakdown opens
first; the total column is last and on; leaf headings, the corner's path and zeros as a dash as decision 4 says. Up to
5,000 leaves across (question 1), only the columns on screen drawn (`LEAVES_SHOWN`, tested with 5,001 leaves). The view,
View nodes, the total, Follow the pick, Main or Every fields, the picked node and the folders closed are kept per table
with the project, beside the Tables side's tabs (`tableLook.ts`); a picked node gone from the table falls back to the
whole table and says so. App tests: which columns show, Find, Down to, the tree opened to a kept node, the look saved
and read back.

**ws3, set-up as sheets** (#361). Levels, Fields, Parameters, Dataflow and Inputs open docked on the right of the table, one at
a time, never a dialog in front of it; Checks (from Analyse) and Ready for a schedule (from the header) the same. A
sheet's left edge is dragged to widen it, a double click puts its own width back; which sheet is open and how wide are
kept with the project as the rest of the look. Levels and Fields are the dialogs' own contents in a docked frame
(`KitSheet`, `KitDialog`'s props), so nothing in them changed; Edit schema… stays a sheet in front, reached from both,
and + Field moved into Fields. Parameters is what the table owns in the editor, its parameter tables first, then its
dataflows and their formulas, with Run; the editor follows an object picked in the view while it is open, never one left
picked from before, and a chip picked again brings its object back. Dataflow is what
Run does in order (Build's steps, with their + buttons) and the table's own reserves dataflow in the editor, its steps
on or off; A step at a time shows the case in place of the table, and Settings… shows the dataflow's settings in the
sheet (Done or Esc back). Inputs is Build's Inputs part. The Build tab, the Parameters view and Its steps as a tab went;
a table just made opens on itself with Inputs beside it, and Use a template… leaves Dataflow open. The ribbon's Set up
tab holds the five sheets with their actions (Edit schema…, A step at a time, Settings…, + From solids, + By hand, Use
a template…, Take in again…, Update records…); Run has Cancel. App tests: a new table's Inputs, Settings… on the
Dataflow sheet, a sheet's button opening, giving way and closing, the sheet and its width saved and read back.

**ws4, right-click** (#362). One menu over a whole area, made for what's under the pointer from its data, so a table of
thousands of cells has one (`RightClickMenu` in the kit). A field: sort the nodes across by it, largest or smallest
first, each block keeping the seams opened under it and a node with no value last, then back to the table's order; colour
the blocks by it; copy its row with the headings for Excel; its rule and basis in Fields; hide it; a calculated field in
the Grid; the steps that write it in Dataflow. A cell: its field's menu, and its node's under it. A folder: fold it, fold
the others, open every folder, show its hidden fields or every hidden field. A node, in the tree or a heading: pick it,
its leaves or children across, its balance, select or isolate its solids, a step at a time, copy its key (its level
values, `3 B7 M`, which Find reads back), its level's positions in Levels; the total's heading hides the total. In the
sheets: a level (its positions, move up or down, Open or Fixed, take it out), a position (to top, up, down, to bottom,
take off the list, the picked ones with it), a field in Fields (hide or show it on the table, sort by it, copy its name),
a parameter or filter (which steps read it, move, take out), a step (a step at a time, Settings…, its script, move, take
out), an input (read it again or take in again, take it off). The sort and the hidden fields are kept with the look.
By keyboard: the menu key or Shift+F10 opens the menu on what has the focus, arrows walk it, Esc closes it; the tree is
walked by the arrows, right opening, left closing or going up, Enter picking. App tests: the sort (largest, smallest,
ties, no total), a field hidden and shown, a row copied, a key Find reads back, sort and hidden saved and read. Bench
(end of `--fields`): a field's menu sorts the drawn nodes falling and back, hides and its folder shows it again, a
heading's menu opens its balance, the tree's menu and Esc, the down arrow, a level's menu.

**ws5, a run you can see** (#363). A Run that revised the table is kept for its tab: the revision it read and the last one it
wrote, from the run's own records (not the window's list, whose revision numbers are used again after an undo), and the
undo mark before it. While the table is as that Run left it, a line under the ribbon says what changed: ROM coal, waste,
strip ratio and ROM ash before → after with the difference, how many other totals changed, how many leaves of how many
changed, and whether the balance closes (as the Balance view adds it). Under each number that changed, its difference,
signed, to the field's places, a change smaller than the last place said as `+<0.1` so it never reads as none. Changed
only (Show) keeps the nodes across and in the tree that hold a changed leaf. Put it back (Run) undoes to the mark, Run
and all, and the line goes. The earlier revision is read by the breakdown itself (`reserves_breakdown` takes a revision,
kept for undo), so the differences are worked out in the app, never stored. App tests: each number's difference by node,
a node new since, the difference as shown, the leaves changed and the nodes above them, the line (totals, leaves, the
balance closing or not), the Run kept and forgotten, a Run's revisions from its records. Bench (end of `--fields`): the
loss settings raised 0.1 and the table run: the line, 539 differences under numbers, Changed only, Put it back taking
the table back to the revision before.

**Changed 2027-01-01 (0149):** the pivot goes under a chart of bars, on one page.

**ws6, Analyse** (#364). The Analyse ribbon tab in three groups. Look across: Pivot table and Chart, each shown in the table's
place with the tree beside it, the tree's pick setting what goes in, and kept as the table's view with its look; pressed
again, Breakdown. Kept with the table: Saved views, Ranges and Checks, each a sheet beside the table. Beside it: Compare
with… and Report, sheets too. The Pivot table opens on seams down and strips across of ROM coal tonnes where the table
has them, any level down or across and any field of numbers picked from its folders; every cell, both edges' totals and
the grand total come from `table_pivot` (ws1), so a quality says it's weighted, never summed; a cell with no leaves is
empty, a zero a dash; Copy for Excel puts it on the clipboard exact. The levels and field asked are kept while the app is
open, not saved (question 4). Chart is the saved charts as chips above the chart, + Chart, and the form as before; the
tree's pick narrows what's drawn on top of the chart's own filter and is never saved with it. A saved view opens the
Grid on itself; a range's Show filters the table in the view it's in; either brings Home forward, where the filter is. A
check opened shows its rows under it in the Checks sheet, with Select its solids. The Analyse and Ranges views of the
tab went (`TableView` is the table or a step at a time). App tests: the levels and field it opens on, a pick kept where
it still fits, only fields of numbers, the copy for Excel; Pivot and Chart kept as the view. Bench: `--analyse` opens
the Pivot from the ribbon (its total 9,234,488.8 t, the Breakdown's for the table; a strip picked narrows it; ash
weighted; pressed again, Breakdown), then Chart, Save view… on the Grid and the view opened from the Saved views sheet,
saved and opened again, Report from its sheet; `--ranges` from the Ranges sheet; `--checks` a check's rows in its sheet;
`--library` Compare with… as a sheet.

**ws7, tidy.** What ws2–ws6 left empty is gone: the Compare form on a table's bar (Compare with… is a sheet), the
Analyse side's ask for a check (a check opens in the Checks sheet), and the `grid` name for a table shown as itself
(`TableView` is the table or a step at a time). Words that sent a planner to the Build tab now name the Dataflow or
Inputs sheet, and Ready for a schedule says its five lines. One fault mended on the way: a Parameters editor made after
an ask (the Dataflow sheet's, on Done from its settings) took that old ask again and opened the dataflow it named in the
Library, putting the table behind; each ask is now taken once. `.claude/rules/app-ui.md` says how a table's tab works
now. The table benches were brought up to the screen as it is: Use a template… and Copy… from their ribbon tabs, the
template's sentence and lines with the check it adds, every block run again from Run ▾ (as since 0107), Ready's five
lines, the Clean coal stage folder under ROM, the Checks sheet waited for, the case's layout read with no sheet open.
Every table bench passes but the two clipboard steps of `--analyse` (see below).

**After ws7: an empty table** (Tim, 7 December: "what's going on here?" on a new table). A sheet docked at the window's
right edge, so on a wide screen Fields opened far off to the right, out of sight of the table and its button: with a sheet
open the breakdown is now only as wide as its tree, fields and columns need, the sheet beside it (the grid, balance, pivot
and chart still fill the space). A table with no leaves showed a breakdown of nothing (All, (none), Total): it now says it
is empty, with + From solids, + By hand and Use a template…. Fields on it said "No field fits." (the words for a filter
matching nothing): it now says there are no fields yet and how they come. The top row still said Run on its Build: Run is
on its Home tab. `--ready` checks all four on a table just made.

**Matched to the prototype, the frame** (Tim, 8 December, on a new table: "All the UI is still wrong here"). Laid
beside prototype v8 the built screen differed almost everywhere; this is the first of two parts. A sheet sits against the
right edge again, the table filling the rest (the 7 December width beside the table is taken back: it left the sheet
floating mid-screen on an empty table), and Inputs, Checks, Ready, Saved views, Ranges, Report and Compare with… are
narrow (360 to 480 px). Every ribbon button is an icon over its words, long words wrapping under it, and Home fits a
1,600 px window. The header has the table's name larger, then its leaves, levels named top down, fields, inputs, steps and
parameter tables with their numbers in bold. A table of one pit opens on the pit, the tree headed Nodes, with no All above
it. The Tables side's top row no longer says the table and its Run again: each table runs from its own ribbon, a ▾ beside
Run listing what it runs in order and what's out of date (the top row keeps them when the Tables side is popped out). A
table opens on Home, whichever tab the last was on; a new one opens with no sheet, its empty note saying how to fill it.
Edit schema… is in the Levels and Fields sheets only; Copy its key and Ready for a schedule are on a node's right-click and
the header. `--ready` checks each (the tree on Pit, the ribbon's buttons and fit, the sheet's edge, Home on opening); every
table bench passes on the demo but `--analyse`'s two clipboard steps. The second part lays out the insides of Levels,
Fields, Parameters and Dataflow for a narrow sheet, and Main fields as the prototype has them.

**Matched to the prototype, the sheets** (the second part, 8 December). Each set-up sheet reads down as a list, nothing
scrolled sideways. Levels: a level a line (its number, Fixed or Open, its positions and rows, arrows to move it), the
picked level's positions under the list, not beside it. Fields: the folders closed with their counts, those needing a
basis first; each field a line with an eye to show or hide it on the table and its unit, how it adds up and its basis;
clicked, its settings open under it, one Set for every change as before. Parameters: Run at the top, then each parameter
of its table a line with its value and unit, one row of the table at a time (coal, waste); a changed value says what it
was, and Save and run writes the table's next revision then runs (two undos). As a grid shows the whole table as before.
Dataflow: what Run does, then the reserves dataflow's steps top down, each ticked; unticking one writes the dataflow's
next revision at once, one undo, and Run uses it. Its levels, fields and tables opens the whole dataflow in the editor;
a row dataflow, or one just added, opens there anyway. Asked for from elsewhere (the Setup's Edit, a formula's Edit, a
setting's cell, Add a dataflow) the Parameters sheet shows what was asked for, a formula or a cell in the grid.
Main fields shows in situ, ROM and scheduled, then the three ratios (strip ratio, in situ strip ratio, clean coal yield),
whatever order the table brought them in; what came in, the losses, dilution and the rest of the summary are under
Every field, now a switch in the table's corner beside the field names; a table with none of those folders (a CSV of its
own) shows every folder. Each node in the tree shows its coal in kilotonnes (the engine's tree adds up the scheduled ROM
coal tonnes, else the ROM, else the in situ, from the leaves; a synthetic case checks 1,400 + 4,800 + 3,000 = 9,200 t
with a leaf of none left out). The line above the table reads the view and node, its coal tonnes and waste BCM, what's
across, and a button for each of its children up to 20. Down to is a button a level. `--ready` checks each sheet fits its
width and the tree's tonnes.

**Main fields, the prototype's eight** (8 December, Tim: "do the eight fields"). Main fields is now the eight the
prototype reads, worded as a planner says them and in its order, grouped by the folder each came from: In situ coal
(in situ coal tonnes), Clean coal (ROM clean coal tonnes), ROM coal, ROM ash and ROM sulphur (the scheduled coal's tonnes,
ash and sulphur on the ROM basis, else the ROM coal's where nothing is scheduled), Waste in BCM (the scheduled waste
volume, else the ROM, else the in situ), Strip ratio and Yield (the summary's strip ratio and clean coal yield). A field
hidden stays hidden. Volumes, thicknesses, densities and every other field are under Every field. A table with none of the
eight (a CSV of its own) shows every folder as before. Tested on made-up breakdowns (each from Scheduled first, never
ROM where Scheduled has it; the ROM fallback with nothing scheduled) and on the demo, where `--dataflow` reads the eight in
order and B1's ROM coal volumes under Every field.

## Known limits

- A pivot isn't saved (question 4): its levels and field are kept while the app is open. A saved view could keep them
  later.
- Copy numbers and Copy picture can't be checked on the bench: its window is refused the clipboard (on main too).
- Plan by strip and block isn't on the ribbon yet.
- Changed only compares the first 5,000 leaves, as the breakdown shows them (the line says so when there are more).
- A Run's differences show while the table is at the revision it left; any later edit, or an undo, and they go. A Run
  that didn't revise the table (nothing it reads changed) isn't kept.
- Renaming a field or a position from its right-click needs a command the engine hasn't (`table.fields` and
  `table.levels` set rules and lists, not names); it waits for Tim's word, as a change to the command interface. A value
  for one seam from a parameter's menu waits with it: today a column is added with its filter in the editor.
- The window pictures (`--pictures`) leave out an open menu: it's drawn above the window's root.
