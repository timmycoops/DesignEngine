# 0122 — Groups and ranged parameters (amends 0100, D2): groups belong to the schedule, made by a Groups table (range, inside a polygon, every n blocks, length, split lines, a field, a formula), read by the rules as levels are; parameter rows keyed by a range or group, any setup number read from a parameter for its own record, every value traced. Agreed by Tim 8 December 2026.

Date: 2026-12-08 · Status: accepted (Tim, 2026-12-08: "Yep go for it", on the Groups and ranged parameters plan with
the five recommended answers)

Amends 0100's dependencies (D1, the "grouping steps" line) and 0120's setup. The plan is the "Groups and ranged
parameters plan" sub-tab of the Build Plan; the prototype is `docs/briefs/2026-12-07-groups-prototype.html` (not
committed).

## Why

Tim, 7 December, once D1 (the Dependencies table) was built: "You may group tasks differently to how you have reserved
them (pit a may actually be pit a north and pit a south, for example) — we either need a smart way of creating ranges
and or groups. So we either change the nodes (complicated) or how we assign groups is easy and flexible for
dependencies." Then: "we also need to add parameters with ranges that we can assign as well. We can call that parameter
from a table for a record in that range essentially — powerful concept to update a parameter (groupings even)."

D1 grouped tasks only by what the reserves table holds: its levels and a group field already in the table. The table
is cut and named for reserves, not for the order the pit is mined in, and re-cutting it would change what reserves
reports. A value that differs by area (a lag, a group size, a hold date) had to be typed once per rule row.

## Decision

**Groups**

1. **Groups belong to the schedule, never the reserves table.** The table's levels, blocks and cut stay as reserves made
   them; nothing writes back. A *grouping* is a named column of words every leaf carries in the schedule only (Area,
   Mining group, Blast group, Campaign, as many as a site wants).
2. **One Groups table, a part of the schedule's setup.** Columns `grouping`, `group`, `how`, `value`, `where`, `order`.
   Within a grouping the first row that fits a leaf wins, as the Rates table does, so a leaf is in one group of each
   grouping at most. A leaf no row fits keeps its block as its group, so the rules behave as they did, and the check
   counts those leaves (Tim's answer 3).
3. **Ways to make groups** (`how`):
   - `range`: filter words or a named range (`strip: 1-12`, `range: North`, `seam: U; block: B01-B05`); the group is
     named in the row. Named ranges stay on the table (0113), one place for "North" that reserves can use too (answer 1).
   - `inside`: inside a closed string in plan, by the block's centre (the middle of its leaves' solids in plan), so the
     leaves of one block are never split. The plain way to split Pit A north and south (answer 5: in the first build).
   - `every`: every n blocks along the strip in block order, starting again on each strip, at a block already in a group
     of the grouping, at a block outside the row's `where`, and where the n read changes (0122 decision 10).
   - `length`: blocks added in order until their length reaches the value (`Length: 250`, a field and the length).
   - `split lines`: strings crossing the strips; a group ends where a line passes between two blocks' centres.
   - `field`: the leaf's word in a field of the table, calculated columns included.
   - `parameter` (added with 0133): the word a parameter table's column gives the leaf, `Area settings › group`.
   - `formula`: `def group(row, p):` gives the group's word, checked on save and traced like any formula.

   Made groups (every, length, split lines) are named by their first and last block, `B01-B05`, or the block alone
   (answer 2).
4. **Groups can differ by seam or horizon**: `where` keeps a row to some leaves (`seam: U` groups of 5, `seam: L` of 3).
   A row may filter on a grouping made by rows above it, so `Mining group` every 5 `where Area: North` works.
5. **Group order** is the `order` column where given, else block order: a group goes where its first block is along the
   strip. *Changed from the plan*, which said the rows' order for named groups: that put a Ramp group in the middle of a
   strip before the blocks ahead of it. The rows' order still decides which row a leaf falls to.
6. **Picking makes ranges**: Put in group… on picked blocks writes a range row in the fewest words
   (`strip: 3; block: B04-B09`), or a named range on the table when it's wanted again.

**Rules read groups**

7. **A grouping is a word like a level everywhere in the schedule.** A rule's `group` takes a grouping or a field;
   `within` takes any level or grouping besides `order` or `any` (`Area`, `Area, any`), keeping along the strip and
   across strips inside it; `where`, `from` and `to` filter on groupings (`Area: North`). Across strips matches named
   groups by name and made groups by their place along the strip (the first group on strip 3 waits for the first on
   strip 2, within the same `within`), so strips whose blocks are named differently need no group field.

**Ranged parameters**

8. **A parameter row can name a range or a group**: filter columns may be any level, field or grouping, and a cell may
   say `range: North`. A record reads the first row its words fit.
9. **A formula reads a parameter for its record by passing the row**: `lookup("Area settings", "lag_days", row)` fits
   every filter column from the record's levels, fields, groupings and ranges; keys by hand still work.
10. **Any number in the setup may come from a parameter**: a lag, an `every` count, a length, a hold date, an order. A
    cell holds a number or a parameter's column (`Area settings › lag_days`), each read for its own record: a lag for
    the waiting task (answer 4), an `every` count for each block as the walk reaches it.
11. **Every value is traced**: a task's why and the check name the row read ("lag 4 days, Area settings row 2, Area:
    South"), and each leaf's groups name the Groups row that set them.

**See it and check it**

12. **Groupings are columns in the task table and colours on the solids**, worked out again as the setup is edited. The
    check before a run says for each grouping how many groups and leaves, and how many leaves fell to their own block;
    a Groups row that refuses (a polygon not found, an n below 1) is named.

## Built

Workstreams D2a (groups in the engine), D2b (ranged parameters), D2c (the app), a PR each.

**D2a, groups in the engine** (2026-12-08). `zd_sched::groups`: the Groups table read (`group_rows_from_table`, every
row refused naming it), groupings worked out before the tasks are linked (`work_out`: range, inside, every, length,
split lines, field; a row filtering on a grouping made below it refused), each grouping put on the table as a column of
words (`Groups::on`) that the rules, rates and filters read as a level. A schedule has a `groups` part
(`Schedule.groups`, made empty by `schedule.new` and `schedule.make_part`, read by `schedule.run` and the setup page);
each leaf's place in plan is its solids' extent together, read only when a row is inside or split lines
(`places_for`). D1's rules: `within` takes levels and groupings besides `order`/`any`; along the strip and across
strips keep inside them; along the strip orders groups by the `order` column, those given first, else by their first
block; across strips matches made groups by their place along the strip. The check says each grouping's groups and
leaves and those left to their block (`Groups made`). Filter words read a range of words, `block: B04-B09` (zd-core).

Tests with known answers (`groups_cases.rs`): North and South by `strip: 1-12` and by a polygon give the same 240
leaves; every 5 on 23 blocks gives B1-B5, B6-B10, B11-B15, B16-B20, B21-B23 on each strip; groups of 5 on U and 3 on L;
a Ramp range B4-B9 breaks the run (B1-B3, Ramp, B10-B14, …); a strip crossing North to South starts again at the line;
a split line between B7 and B8, and a layer of lines; length 40 m blocks to 100 m gives threes; a field with leaves left
to their block counted; across strips within Area on Pit A in small, 108 links by hand; made groups of 3 and 2 matched
by place; a link from Area North to Area South with its 30 days; a Ramp group in the middle of a strip kept in block
order unless ordered. End to end (`zd-commands/tests/schedule.rs`): twelve box solids, a closed string round strips 1
and 2, 34 links by hand, a polygon not in the project refused naming its row.

Timing, release, 160 strips of 700 blocks, two seams, 224,000 leaves and 448,000 tasks, three groupings (Area by
range, Mining group every 5 north and 3 south, Blast group every 2): groups in 190 ms, linked in 1.1 s.

**D2b, ranged parameters** (2026-12-08). `zd_sched::params`: a setup cell holds a number or a parameter's column,
`Area settings › lag_days` (`>` read as `›`; `Num`, `ParamRef`), and `Params::read` reads that column for every leaf of
the table as it stands with its groupings on: the first row of the table whose filters fit the leaf's levels, fields,
groupings and named ranges (`range: North`) and gives the column. Read for its own record: a dependencies `lag` for each
waiting task's leaf (answer 4), a hold's `until` for each task held, a Groups row's `every` n and `length` for each
block's first leaf as the walk reaches it (a block reading another n closes the run), and a Groups `order` for each leaf
once its grouping is made, so `Area settings` filtered on Area gives South's groups their order. A lag's unit is the
column's (days, h, %), else the end of its name (`lag_days`, `wait_h`). Traced: each link keeps the row its lag came
from (`Wait.given`), each hold its row (`Plan.held_given`), and a task's why names it, `4 days after Coal dig on S3 › B1
› U (across strips; Area settings row 2, Area: South)`. Refused, named: a table the project hasn't, a column it hasn't, a
filter naming nothing the table has (a grouping made by the row reading it included), a leaf no row gives a value for
(`groups row 3: no row of Area settings gives n for 3 › B1 › U`), an n that isn't a whole number, a lag column with no
unit. `schedule.run` and the setup page read every parameter table of the project by name (`params_for`), and the
scheduled table's calculated columns those tables filter on are worked out first. The Groups table's `order` column is
words now, so a parameter can be typed in it. A formula reads a parameter for its own record by passing the row:
`lookup("Area settings", "lag_days", row)` takes every key the table filters on from the row's values (case aside), keys
given by name winning (zd-script).

Tests with known answers (`params_cases.rs`): Pit A in small, four strips of ten blocks, North n 5 gives B1-B5, B6-B10
and South n 3 gives B1-B3, B4-B6, B7-B9, B10; North's n changed to 4 gives B1-B4, B5-B8, B9-B10 and every one of South's
80 tasks waits on exactly what it did; along the strip North waits 2 days and South 4, a link North to South waits
South's 4 days and one South to North North's 2, each naming its row; a hold to 1 July 2027 on South's 80 tasks; group
orders from the row; refusals word for word. End to end (`zd-commands/tests/schedule.rs`): across strips' lag from Area
settings on the polygon split, the events' why naming each area's row, a table not in the project refused; the rates
lookup passed the row gives the same 120 h as the keys by hand.

Timing, release, the large mine's size (224,000 leaves, 448,000 tasks), Mining group every `Area settings › n` and the
across strips lag from Area settings: groups in 167 ms, linked in 1.24 s.

**D2c, the app** (2026-12-08). The schedule's setup page has a Groups card (Show › Groups): the Groups table edited
in place on the Dependencies card's grid, `how` from a list, each row's leaves counted beside it, and the six ways said
under it; Make a groups table where the schedule has none. Under the grid, the plan (`ScheduleGroupsPlan.tsx`): the
scheduled table's blocks in plan from their solids (strips across and blocks down where the table has none), coloured by
the grouping picked (named groups a colour each, made groups a colour each in turn along a strip, each strip one on, so
neighbours differ both ways), the seam or bench each block shows picked where groups differ by horizon, the strings its
rows name dashed over it, and on hover a block's groups and the rows that set them. A box dragged picks blocks (Shift
adds); Put in group writes `schedule.put_in_group`: a range row in the fewest words that keep exactly the picked blocks
(`strip: S1-S3; block: B1-B4`; strips sharing their blocks together, a level above the strip said only where the table
has more than one word on it, each block by name where a short list would keep another, a row a run of strips
otherwise), read back through the filter to prove it, put ahead of the grouping's other rows so it wins there; a
schedule with no Groups table is given one in the same undo. Colour the blocks in the view gives the table's block
solids the plan's colours (`schedule_leaf_values`), a legend over the view with Stop; one colouring of the blocks at a
time, as by a field or a seam grid. The run's event log and by-leaf table carry each grouping as a column of words after
the levels. Every setup grid's cells a parameter may fill offer the project's parameter columns in their list
(`ScheduleSetupView.params`): the dependencies' `lag` and `until`, the Groups `value` and `order`; `group` and `within`
offer the groupings. The check's `Groups made` line is D2a's.

Tests: `schedule_groups` on the twelve box solids gives each block's extent exactly (S3 B2 at 100-200 by 100-150 m),
Area's groups and the rows that set them, the polygon; Put in group on S3 and S4's B2 and B3 writes `strip: S3, S4;
block: B2, B3` ahead of Area's rows, so those four go East and South keeps two; a pick of whole runs is said `strip:
S2-S4; block: B1-B3`; one that isn't a rectangle a row a strip; a block not in the table and a grouping named as a level
refused; the run's tables carry Area (`zd-commands/tests/schedule.rs`, `zd-sched` periods tests). The plan's colours,
boxes and picks (`app/tests/scheduleGroups.test.mjs`). Bench `--schedule`: Area settings saved, the plan's 24 blocks, a
box over S1 to S3 picks 12, put in Area North as `strip: S1-S3; block: B1-B4`, rows for South and Mining group every
`Area settings › n` (offered in the list), the check's 2 and 12 groups on 48 leaves and each row's 24, 24 and 48 leaves,
the plan coloured by Mining group, the lag's list offering `Area settings › lag_days`.

Timing, release, the large mine's size (160 strips of 700 blocks, two seams, 224,000 leaves; Area by range, Mining group
every 5; no solids): the plan's view worked out in 548 ms, 6.1 MB as JSON, again on each edit while the card is open.

## Known limits

- The `formula` way (`def group(row, p):`) is not built in D2a or D2b: it needs a script that gives words, which
  zd-script's formulas don't yet. It follows as its own PR.
- A row passed to `lookup` in a formula can't say which named ranges it's in, so a parameter table whose rows name
  ranges is refused there; the setup's cells read ranges.
- Rates and calendars cells still take a number or a field; a rate by area is a calculated column with a lookup, as
  before.
- A block's centre is the middle of its solids' extent in plan, not its centroid: an L-shaped block could fall the
  wrong side of a polygon that cuts close to it.
- Put in group picks on the Groups card's plan and, since 0133's groups by several names, on the pit; not yet in the
  task table. A pick is said as range
  rows, never yet saved as a named range on the table (decision 6's second half).
- The plan draws a block as its solids' extent, a rectangle in plan: blocks of a strip at an angle overlap at their
  corners, and a box picks what its rectangle touches.
- A link from a whole area to a whole area links every last task of one to every first task of the other (North's 120
  U leaves to South's first block is 120 links); D4's holding links will cut them down.
