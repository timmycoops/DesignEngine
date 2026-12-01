# 0116 — Make a table: block solids made a reserves table by four questions in a planner's words, what will happen said before it does, one undo, then four ways to go on; from the Tables list or the Solids row

Date: 2026-12-01 · Status: accepted (Tim, 2026-12-01: "Yes, all ten" on the Make a table plan, a sub-tab of the Table model)

## Why

Tim, 1 December, on using the app to make a table: "I want the process to convert a set of solids to be easier to see
how to do it. Some people will straight away be very confused."

The only way to make a reserves table was a small unlabelled + on the Recipe bar. It opened one line of eight controls
with no words saying what each was for: name, layer, filter, count, Copy in or Move in, seam model, Interrogate,
recipe, Make the table. Its first recipe choice, the starter, refused on a project that already had one (fixed in #327).
Nothing said what would happen before it did, and nothing said what to do once the table was made. The plan's sketch is
`docs/briefs/2026-12-01-make-a-table-prototype.html`.

## Decision

1. **One named way in on Tables.** "+ Make a table from solids" sits in the list under 2 · Tables, and Make a table is
   the page a project with no table opens on. New table leaves the Recipe bar's + menu, which keeps Add a dataflow and
   every table's figures.
2. **A way in from Design.** "Make a reserves table from blocks" on the Solids row reads the works-on choice at the foot
   of the view (picked, their layer, on show) as every solid tool does. It opens Make a table on Tables with those blocks
   as the first answer.
3. **Four questions, in this order, each with a line on why**: Which blocks? Which geology? How should they be worked
   out? What's it called? Each says what it found as soon as it can: for the blocks, how many, coal and waste, which
   strips. The question to answer next is lit; one answered is ticked.
4. **The recipe as three cards.**
   - **Like a table already made** (the one open, else the last; the default when there is one): its dataflow, the
     settings tables it reads, its add-ons and where its fields come from. Its row steps, table scripts and calculated
     columns stay with it.
   - **From the library**: a reserves dataflow no table owns.
   - **A fresh starter**: made from the seam model, its names numbered where taken (#327).

   Whichever is chosen, the new table gets its own copy (`table.own_recipe`, 0112), so changing it never changes the
   one it came from.
5. **Less used choices behind a fold.** "Only some of them…" holds the filter. "Move the blocks instead of copying
   them…" holds the move. Interrogate is a tick saying what it does, on by default.
6. **What will happen, before it does.** A box beside the questions says in one sentence what Make the table will do.
   Its button stays off until every question is answered, with the first question wanting an answer named under it.
   The whole make is one undo.
7. **While it's made and after.** Four lines tick off in turn: copy the blocks, read the coal, work out every block,
   check every block balances. Then the headline figures, and What next as four buttons: See the numbers (the grid),
   Follow a block through (the Recipe), Change a setting (Parameters) and Check it balances (the Balance view).
8. **Where it lives.** Make a table is an item of the Tables side (`make` in `PANELS`, `dock: 'item'`, not a section of
   the list), so Find a command finds "Make a reserves table". It is no new dock, band or tab (app-ui house rule 1), and
   is built from the kit.
9. **Refusals in plain words, with the fix and never an id.** The panel's own reasons name the question and what to do:
   - "No block solids on Pit limit: cut blocks on Design first (Solids, Cut solids), or pick another layer."
   - "There's already something called Reserves Base: change the name (question 4)."

   An engine refusal has its ids taken out.
10. **The table's Setup waits.** Tim also finds a table's Setup hard to navigate. It gets its own plan once he has made a
    table this way by hand (app-ui house rules 4 and 5).

## Built

- Pieces a and b (`tables/make-a-table`), the app only.
  - `panels/MakeTable.tsx` and its plain-words logic in `panels/makeTableAsk.ts`: the blocks counted, the strips in
    words, the four answers, why the button is off, the sentence, the four lines, refusals without ids.
  - The make runs today's commands in turn: `dataflow_starter` for a fresh starter, `table.take_in`,
    `solid.interrogate` on the coal, `table.setup` with the source table's settings tables, add-ons, own parameters and
    field sources (Like a table), `reserves.run`, `table.own_recipe`. They become one undo through two new shell calls,
    `undo_mark` and `join_runs` (`Session::join_undo`, as a workflow's steps are joined, 0065); what ran before a
    refusal is joined too.
  - `tablesSide.ts`: the `make` section, `makeTableFrom` and `takeMakeFrom` for Design's hand-off. The Solids row's
    `solids.make_table` reads `solidsWorkedOn`.
  - The Tables list's + and the empty page; New table taken out of the Recipe bar's + menu and its form removed.
  - The + menu now closes on a press outside it in the popped-out window too, read on its own page as the filter's ticks
    menu was in #326.
  - What next's Balance opens the next table shown on its Balance (`openReservesAs`).
- Tests:
  - `makeTable.test.mjs`: blocks counted by material, strips in natural order and in words, the sentence with every
    choice, each reason in turn, the four lines, refusals without ids.
  - `tablesSide.test.mjs`: Design's hand-off read once, the table the top row runs left as it was.
  - `tools.test.mjs`: the rows and sides.
  - The case desk check makes Check new through Make a table: blocks counted with their coal; Like Reserves Base chosen;
    the button off with its reason while the name is blank; the full sentence; the four lines; Check new made with its
    figures, balanced, as one undo; listed under Tables; What next's Recipe opening it; its Setup reading its own
    copies of as many settings tables as Reserves Base.

## Known limits

- Like a table copies its dataflow, settings tables, add-ons, own parameters and field sources, not its row steps,
  table scripts or calculated columns; Copy table on its bar copies the whole table with its own blocks.
- The Design way in is checked by its unit test and by hand, not by a desk check.
- From the library lists the project's reserves dataflows no table owns, not the library file's items; Add from library
  on the table's bar brings those in after.
