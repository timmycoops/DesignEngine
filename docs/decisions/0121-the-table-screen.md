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

## Known limits

- The pivot is a read only: it isn't saved (question 4) and the screen for it comes in ws6.
