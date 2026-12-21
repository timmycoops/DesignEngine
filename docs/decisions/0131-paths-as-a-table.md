# 0131 — The equipment window: a path is a table of ranges dug in the order written, blocks clicked on or off a line on the pit, named ranges shared, each line seen on the pit

Date: 2026-12-21 · Status: accepted (Tim, 2026-12-21: "Agree - go for it", to the Equipment window plan on the Build
Plan and its three recommended answers)

S6 of the Scenario setup plan (0130), on S5's paths. Prototype: `docs/briefs/2026-12-21-equipment-paths-prototype.html`
(v2).

## Why

Tim, 21 December, asking for the prototype: "make sure the paths are simple to use and update and also easily show what
has been applied by visualising that path line is essential. Ordering, sorting and grouping logic is essential to make
the paths fast to update and work easily across the schedule." On the first prototype, where a line was edited in a
box: "I'm nervous that having everything inside a box like that will be hard to do quickly. Reserves are messy sometimes
so we need to ensure the flexibility allows for this in the path to be very easy. I don't know how the ranges work."

After S5 a path was rows of filter words in the Paths table. Nothing drew a line on the pit beyond Show on a row,
nothing said how a range is read, and a block could only come off a line by rewriting its words.

## Decision

1. **The path is a table, typed in like a spreadsheet.** A row a line under the pit; a column a level of the scheduled
   table, named and ordered as the table names them (Strip, Block, Seam or Bench), then Named range, Other words
   (fields and groupings), Changes, Order, Advance and what the line takes. Cells take typing directly, a row drags by
   its grip. A short guide to ranges sits above the table.
2. **Stored as before.** The Paths table keeps one `place` column of filter words (0088); the level cells are those
   words split by level and joined back.
3. **The written order is the dig order.** `1-3` is strips 1, 2 then 3; `3-1` the same strips the other way; `1-3, 8`
   strips 1 to 3 then strip 8; `*` or empty all of them in the table's order.
4. **Order says which level a line walks first**: along each strip (the table's level order) or across the strips (a
   block row across every strip first); in general the levels in the order walked, in an `order` column.
5. **Changes by hand stay on the line**, by node key as ranges keep picked nodes (0113), in `add` and `leave_out`
   columns. The range stays as typed. An added block is dug where it falls in the line's order (Tim's answer 2). A
   block gone from the table is kept and listed, never dropped.
6. **Edit on the pit**: with a line picked, a click or drag over the table's solids takes a block on the line off it
   and puts a block off it on, a stroke one revision.
7. **A pick makes a line**: the range round the pick, the blocks inside it not picked left out.
8. **Named ranges are the table's ranges (0113)**, named in a line's Named range cell; editing its level cells saves
   the range, so every path using it follows. A line's changes by hand stay on the line.
9. **Blocks with nothing to dig have no task**, so a range runs over them; the view draws them dotted.
10. **A line is seen on the pit**, the view of the table's solids from above (Tim's answer 1), coloured by units, by
    lines or by order (with Play), a hovered or picked row's blocks lit and its route drawn through the solids.
11. **The equipment window**: units by class; Path, Processes and Specifications under the pit; the Schedule side's
    buttons in a ribbon across the top (Tim, 20 December), built with the window (Tim's answer 3).
12. **Across units**: a range a row, a unit a column, each cell the line it is on that unit's path.
13. **What the paths cover and why**, from S5's views, with changes by hand named.
14. **Quick edits are commands** (split a line per strip, copy a path to a unit); a line is duplicated as any row of a
    table is. Older Paths tables run to the same answer: they read the new columns as empty and get them as they're
    first written, so opening a project changes nothing.

## Built

Workstreams S6a (the engine), S6b (the equipment window) and S6c (the pit), a PR each.

**S6a, the engine.** `zd_sched::paths`: the Paths table gains `order`, `add` and `leave out` (`COLUMNS`). Each paths row
has its way along each level (`RowWay`, `LevelWay`): a list's words placed in the order written, a span written high
first walked high to low, a word the list doesn't name (a block added by hand) placed beside the nearest word it does on
the side its item walks towards it; a line naming a range takes the range's words' order. A line keeps the table's order
unless one of its rows writes a list out of order or walks a level out of turn, so every S5 path runs as it did. `add`
and `leave out` are node keys (`4_B03 @ Pit › 4 › B03`) or words top down (`4 › B03`), found by a node index built once
(`Nodes`); left out wins over added; a node no leaf is under is listed (`Reach.gone`). Commands:
`schedule.path_line_blocks` (put on, take off, a stroke one undo), `schedule.split_path_line`, `schedule.copy_path`,
`schedule.save_path_range`, and `schedule.add_to_path` now one line, the range round the pick with the rest left out
(`pick_as_line`, read back to keep exactly the pick, rows of words only where the pick spans two words above the strip).
Views: the paths view's lines say their order, changes by hand (leaves added and left out) and gone nodes, and their
place with ranges by name; `schedule_path_order` numbers a unit's path on the table's solids, with each solid's line and
row; who may dig a block marks a line that took it on (`added`) or leaves it off (`left_out`) by hand. Bridge:
`schedule_path_order`.

Tests, each against a hand-worked order: `3, 1-2` digs strips 3, 1, 2 (0, 20, 40 h); `4, 2-1` digs 4, 2, 1; across the
strips digs B1 on both strips then B2, and the run digs it so; strip 3's B1 added to `1-2` comes last and to `2-1` first;
a block left out is on no path and a gone node is listed; a line naming Box cut (`strip: 2, 1`) digs 2 first; and in the
commands a stroke, a pick of five blocks as one line with one left out, a split (written `S2, S1` goes S2 first), a copy,
a range saved, and EX1's six solids numbered 1 to 6. Every S5 path case runs unchanged.

Timings, release, the large mine's size (100 strips of 350 blocks, two seams, 140,000 tasks; a list out of order, a
line across the strips, a line with 300 blocks taken off by hand, a 2,000-block pick as one line for the coal): a stroke
of 300 blocks 101 ms, the pick 103 ms, the check 945 ms, the run 1.5 s, the paths view 1.2 s, a unit's order 1.0 s.

### S6b, the equipment window and the ribbon

- **The ribbon across the top of the Schedule side.** The open scenario's buttons are no longer on a ribbon in the dock
  under the view: Scenario (Check, with how many to fix, and Run), Units (New, Copy, Remove) and Path (New line, Split per
  strip, Copy path to…, Save as a range) while a unit's Path is open, and its run's output on Results. What an edit said
  sits at the ribbon's right. Undo stays in the top row with Redo.
- **The picked unit's tabs.** Under the pit, Equipment shows the units by class on the dock's left and the picked unit
  beside them, its name and class over three tabs: Path (with its number of lines), Processes (what it does and its rates)
  and Specifications (arrives, leaves, count, its calendar and its downtime).
- **The Path tab.** A row a line of the Paths table naming the unit: a cell a level of the scheduled table (the place's
  words split by level and joined back in the table's order, `*` or empty left out), the process, the named range, other
  words, the changes by hand (+ and −, cleared with ×, gone nodes counted), the order (along each strip, across the
  strips, or as written), Advance and what the line takes (tasks and hours, from the paths view). A list turns round with
  ⇄; a line moves up and down, by its grip or with Alt+↑ and Alt+↓ (the unit's lines numbered 1 to n again); a line copies
  last on the path, splits a line a strip, or comes out. A cell from a named range is tinted, and typing in it saves the
  range. The guide to the level cells is folded above the table; the table's named ranges are under it, each with who
  uses it and Add to the unit. A column an older Paths table hasn't yet (order, add, leave out) is given as it's first
  written. Rows naming the unit's class are listed under the table, edited on the Paths part.
- **Tests.** `app/tests/pathLines.test.mjs`: a place split and joined (keys in any case, a range, other words), one cell
  changed with the rest kept, lists turned round, a unit's lines numbered and moved, the order choices, changes in words.
  The `--schedule` bench drives it on the six-strip demo: the ribbon's groups at the top and none in the dock; New line
  takes all 48 waste tasks; `S3, S1-S2` typed takes 24; across the strips written as `block, strip`; Split per strip makes
  S3, S1 and S2 with 8 each; line 3 up gives S3, S2, S1; line 1 saved as East names it with its strip tinted; Copy path to
  LD1 gives LD1 three lines; all taken out again, and the run after digs as before.

### S6c, the pit

- **On the pit.** Over the picked unit's Path tab a bar says what colours the table's solids, the view from above
  (decision 10): **Units**, each block in the colour of the unit whose path takes it first (a block on two paths in its
  first choice's, counted; a block with a task no path takes charcoal), for the process picked; **Lines**, the unit's path a
  shade a line, first dark to last pale as the line numbers in the table are; **Order**, dark first to pale last, and
  Play walks it block by block. Off puts the pit back. Blocks with nothing to dig are dotted grey (decision 9), the dots
  worked out where they're drawn, nothing written on a solid. A line hovered or picked in the table lights its blocks, the
  others paler, and the route is drawn through its blocks' top middles in the order dug; with none lit, the whole path.
  A Show button on Rates or Paths, or the run playing, takes the pit while it's on.
- **Edit on the pit** (decision 6), in the ribbon's Path group: with a line picked, a click or a box over the blocks
  takes each block on the line off it and puts each one off it on (`schedule.path_line_blocks`), a stroke one revision;
  the line's blocks are lit strong while it's on. A block is its words down to the block level, so a click on either
  seam takes the block.
- **Line from pick** (decision 7): the blocks picked made a line last on the unit's path for the process picked
  (`schedule.add_to_path`), the range round them and those inside it not picked left out.
- **A block's why**: a block picked says, for each process, every unit whose path takes it by the line it's on, the
  first choice first, and whether a line took it on or leaves it off by hand.
- **What the paths cover** (decision 13), under the path table: each process open, or its shared blocks and blocks on no
  path with where; every line changed by hand with what it took on and left off.
- **Across units** (decision 12), in the ribbon's Units group: a range a row (by process), a unit a column, then any
  class a line names, each cell the line it is on that unit's path; a cell opens that unit's path with the line picked.
- **The engine.** `schedule_path_map`: every solid of the scheduled table with its leaf's words, how many name its block,
  whether it has a task for a process and the units whose paths take it, first choice first, and its top middle; the
  order view gives each solid's top middle too, for the route.
- **Tests.** Engine: the pit by who takes what on the reach case (every block shared by EX1 and EX2, the first choice
  first, the coal open to LD1; a process not had refused), the route's points on the solids' top middles. App:
  `app/tests/pitPaint.test.mjs` (colours by units, lines and order, dotted blocks, the route, a stroke's blocks on and
  off, Across units). The `--schedule` bench, pictures 6h4 to 6h9: EX1's lines light its 24 blocks with a 24-point route;
  by units all 48; Play walks the order to the end; line 2 picked lights its 8; Edit on the pit puts S4 B1 on line 1
  (10 tasks) and takes S3 B2 off (8); S4 B1's why says taken on by hand; the changes named under the table; two S5 blocks
  make line 4 (`strip: S5; block: B1, B3`, 4 tasks); Across units has EX1 and LD1 on the same ranges and a cell opens LD1's path.

### After S6c, the rest of the Schedule side's buttons on the ribbon

Tim's note of 20 December asked for New and Copy scenario, Run and the unit buttons across the top. S6b moved Run and
the unit buttons; this moves the rest:

- **Scenarios**, the ribbon's first group, there with no scenario open: New, Copy, Rename and Delete. New and Copy open
  their forms under the tree's Scenarios head, as before; Rename opens the open scenario's name in the tree; Delete takes
  it with its own tables and results, one undo. The tree's head keeps only its name; its right-click is unchanged.
- **Calendars** on the calendars part: Read a CSV, Fill dates and Open in a tab, out of the card in the dock.

The `--schedule` bench checks the Scenarios group before any scenario (only New on, nothing on the tree's head) and the
calendars' buttons on the ribbon and none in the dock.

### After the ribbon, the Equipment screen as the prototype

Tim, 21 December, after #417: "Nothing in the prototype is in the app?" The parts were there, fitted into the Schedule
side's layout: the equipment in the bottom third under the view, the timeline and the reports, the check beside it, the
path table scrolling sideways, the pit at an angle with its lines all shades of one red and nothing named on it. The
Build Plan's "Equipment screen plan" (agreed the same day, "Yes") puts it as the prototype has it; the engine is
unchanged.

- On Equipment the page is the equipment's: the timeline, the reports and the check step aside (Check on the ribbon
  brings the check back), the dock takes 60 % of the height, its edge still dragged (`ScheduleSide`, `atEquipment`).
- The view goes to plan from above, framed on the scheduled table's solids, and leaving Equipment or the side puts the
  camera back as it was (the view's `cameraPose` and `setCameraPose`).
- Strips named beyond their first block and blocks beside the first strip of each pit, each block on the picked unit's
  path by its line or its place in the order (`pitLabels`, `lineLabels` in `pitPaint.ts`; `PitLabels` over the view).
  Line names go below 16 px a block, strip and block names thin out below 22 px, and more than 1,500 line names are
  left off, so the large mine stays smooth.
- Each line its own colour from eight told apart (`LINE_COLOURS`), the same in the path table's line numbers, a legend
  in the pit bar; a line keeps its colour by its place among the unit's lines in the table, whether the lines above
  dig anything or not.
- Units by class and then Named ranges down the left (`NamedRanges` moved out of the Path tab); the path table's columns
  narrowed so every one is on screen at 1600 px wide.
- What the paths cover as bars under the path table (`CoverBars`, `coverBars`): a bar a unit with its tasks and
  operating hours, Shared hatched, On no path; a unit's bar clicked shows its blocks on the pit, again to show all.

Tests: `tests/pitPaint.test.mjs` (a line's colour kept when the line above digs nothing; three strips named in natural
order 0.85 of a block beyond B1 and blocks 0.8 of 1.5 blocks west of S1; seams named once; bars a process), bench
`--schedule` checks for the page, plan view and the camera put back, labels, colours, columns and bars, pictures laid
beside the prototype.

## Known limits

- The Equipment screen's Named ranges have no Show on the pit yet: the engine has no query for a range's blocks.
- A line split per strip writes a strip that only blocks added by hand put on it as those blocks' words; an added node
  finer than a block (a seam) there is refused.
- Rows sharing a line stay with the first strip of a line split.
- The route joins blocks' top middles in a straight line; it is the order dug, not a haul road.
- The pit is painted while a unit's Path tab is open; another tab, Across units or another part puts it back.
