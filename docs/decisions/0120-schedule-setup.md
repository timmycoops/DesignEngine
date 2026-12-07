# 0120 — The schedule's setup: processes made in the schedule and linked to any field, equipment by class, rates that say where a unit works, calendars with downtime, and a check before a run

Date: 2026-12-06 · Status: accepted (Tim, 2026-12-06: "You can start", on the setup design with processes made in the
schedule and linked to any field)

Amends 0100 (and its 6 December amendment) for the schedule's inputs. Dependencies, fleet limits and targets stay as
0100 has them (S3 on).

## Why

Tim, 6 December, once S1 ran: "I want to focus on the setup really. How do process get created. How do we assign tasks
to equipment. How do calendars and equipment rates work. Assigned tasks to equipment is a key issue for a scheduler to
ensure its easy to build and run."

S1's setup was three bare tables. Any unit with a rate on a process could take any task of it anywhere in the pit, so a
dragline couldn't be kept in its strip or an excavator in prestrip; every unit worked one calendar with no
availability, utilisation or shutdowns; and nothing said before a run that a task had no unit or the fleet was short.

On processes: "I want to create the processes in the schedule independent of the actual table values and then link
them to the correct field. Don't assume the schedule fields in the table will always be a process this will be too
restrictive we want to keep it open not lock it down so hard."

## Decision

The setup is five plain tables of the project, each edited in the one grid (0099), read in from CSV or written by a
script, their columns found by name with case ignored. A schedule names the ones it uses, so two schedules can share a
fleet and differ in their processes, or the other way round.

1. **Processes are made in the schedule, then linked.** A row a process: `process` (its name), `order` (drill before
   charge before blast before dig; equal orders don't wait on each other), `digs` (yes or no: digging follows the block
   order along the strip, drilling and charging may run ahead), `field` (the link) and `on` (yes or no). The link is
   any number field of the scheduled table, in any folder (`Scheduled`, `ROM`, `Insitu`, a calculated column, a
   dataflow's output); nothing assumes a folder is a process. A process takes its unit from its field. A leaf whose
   field is zero or empty has no task, so the field also says where the process applies. A process may be made with no
   link while the setup is built: the check names it, and a run is refused until it's linked or switched off. 0100's
   amendment line "a process links to a quantity folder under `Scheduled`" is replaced by this one.
2. **Equipment is a row a unit**: `unit`, `class` (a fleet type, `PC5500`), `calendar`, `arrives` and `leaves` (dates,
   either empty for the whole schedule). A unit works only between them, and takes a task only if it finishes it before
   it leaves. Units are taken in the order listed, which is the order free units choose in. With no equipment table,
   the units are the names the rates table gives, every one on the only calendar.
3. **Rates are the assignment.** A row: `unit` (a unit or a class), `process`, `where` (a filter in the one syntax,
   `strip: 1-5; seam: U`, over the scheduled table's levels and fields; empty is everywhere), `rate` (an operating hour,
   in the process field's unit; or the name of a number field of the table, a rate a leaf, such as a dig rate worked
   out from thickness or dip) and `priority` (1 first; empty is 1). For a unit and a task, the **first row that fits**
   (its unit is the unit or the unit's class, its process the task's, its `where` keeps the task's leaf) gives the rate
   and the priority, as in parameter tables (0072). So a unit's own row above its class's row overrides it, and a narrow
   `where` above a broad one overrides it. A unit may do a task only when a row fits; a row with a rate of zero fits
   and forbids it (a unit kept out of a strip).
4. **Home first.** A free unit takes, of the released tasks it may do, the one whose row has the best priority, then the
   first in the table's order (as S1). Priority 1 rows are a unit's home (its strip, its horizon); priority 2 rows are
   where it helps when home has nothing released. With every priority 1 the run is S1's.
5. **Calendars and downtime.** A calendar is rows: `calendar` (its name; none for one calendar), `from` (a date),
   `hours` (rostered a day), `availability` and `utilisation` (%, empty 100), each holding from its date to the next row.
   Downtime is rows: `who` (a calendar, a class or a unit), `from`, `to` (dates, both days in), `hours` (lost a day;
   empty is the whole day) and `reason` (Christmas, wet season, a major service). A unit's operating hours a day are
   (rostered − downtime) × availability × utilisation; rates are an operating hour. The schedule starts on the earliest
   first date of the calendars its units use. Each unit keeps its own clock: a day's operating hours spread over its 24
   hours, so a task's finish is when its unit has worked quantity ÷ rate operating hours from its start. The run says
   each unit's hours from rostered to operating.
6. **A check before a run**, worked out whenever shown, a line a part, each passing or saying what's wrong in a planner's
   words, and a run refused while one fails:
   - every process on is linked to a number field of the table;
   - every unit has a calendar that exists, and every class or unit a rates row names is in the equipment;
   - every task has a unit that may do it (counted by process, the first few named: `Coal dig: 12 tasks no unit may do,
     first 3 › B4 › L`);
   - units no row gives a task, said, not refused;
   - a capacity balance, said, not refused: each process's hours of work at its units' rates against its units'
     operating hours a year (`Coal dig: 5,400 h of work; LD1 and LD2 give 7,800 h a year`), a unit on two processes
     counted in both and said so.

The setup page sits with the schedule on the Tables side (0109), sketched before it's built (app-ui rule 3).

Workstreams: **ws1** the engine (the five tables read, rates with `where`, priority and field rates, a clock a unit,
downtime, home first, the check, `schedule.run` taking them, its tests); **ws2** the setup page in the app, after its
sketch is agreed; **ws3** Python and Copy for AI.

## Built

- **Workstream 1, the engine** (`schedule/setup`).
  - `zd_sched::inputs`: the five tables read by column name, case ignored, each refused naming its row: processes
    (`field` may be empty, `on`), equipment, rates (`where` read by `zd_core::filter_from_words`, the bench rules'
    syntax; `rate` a number or a field's name; `priority`), calendars (several by `calendar`, availability and
    utilisation in %), downtime. With no equipment the rates name the units, on the only calendar. S1's names for the
    rates and calendars inputs (`fleet`, `calendar`) still read.
  - `assign`: each rates row's `where` worked out once over the table's rows; for a unit and a task the first row that
    fits (unit or class, process, where) gives rate, priority and row; a rate of zero, or a field rate empty on the
    leaf, forbids. A `where` naming a column the table hasn't, or a rate field of words, is refused.
  - `calendar`: a `UnitClock` a unit, each day's operating hours (rostered − downtime) × availability × utilisation,
    zero before it arrives and after it leaves, spread over the day; `time_after`, `next_working`, `hours_to` (the
    hours chain). Clock times are kept to a billionth of an hour so that equal times stay equal.
  - `sequence`: clock hours from the earliest first day of the units' calendars; a free unit in working time takes the
    released task with its best priority, then first in the table's order, only if it can finish before it leaves; a
    unit free in a time with no hours wakes when they start. Tasks no unit could finish are returned, not dropped.
    Each event keeps its operating hours, rate and rates row.
  - `setup::check`: six lines (processes linked; calendars and downtime read, every downtime `who` a calendar, class or
    unit; every unit with a calendar and every rates row a unit or class; every task with a unit, counted by process,
    the first named; units never given work, said; capacity in the first year, said), with what a run needs.
  - `schedule.run` takes `rates`, `calendars`, and optional `equipment` and `downtime`; refused with the check's
    failing lines; the period tables split an event at an edge by its unit's operating hours; the event log has `Rate`
    and `Rates row`; the run says, a unit, its hours rostered, lost to downtime, available, operating and worked, and
    the tasks not done, if any.
  - Tests: `zd-sched` (20): clocks by hand (17.5-hour days and a day of none; 22 hours at 90 % and 80 % with a lost day,
    a part day, arriving and leaving: 43.2 h exactly), the first row that fits and a zero rate, a field rate, home first
    against the table's order, two calendars and downtime by hand (finishes 24, 44, 54, 74 h), a unit that leaves, the
    check's lines and refusal; the hand-worked strip unchanged. `zd-commands/tests/schedule.rs` (5): the S1 strip, the
    refusals, and a full setup worked by hand (two strips, home strips, 50 % availability, a day lost: finished 04:00 on
    6 January, EX1 124 h rostered, 24 lost, 50 operating, 20 worked). Python: `a_table_is_scheduled` with the hours
    chain.
  - Timing (debug build): 20 strips × 50 blocks × 3 seams, 6,000 tasks, 10,880 links, five units in three classes, a
    `where` and priority, two calendar rows, downtime: checked and scheduled in 44 ms, 111 ms with the five tables
    written (the by-leaf table's leaf order was a search a comparison, 1.1 s; now a lookup).

- **Calculated columns read as the grid shows them** (`schedule/calculated-columns`). Tim, 6 December, on the setup
  sketch: "The location based rates would be a lookup formula into the table", then, asked whether the formula logic
  is consistent across the table and the schedule, "Yes, fix it". The schedule had read only the table's written
  columns, so a process's field, a rate's field or a `where` naming a calculated column (0099) was refused, against
  decision 1. Now `schedule.run` works out every calculated column its processes and rates tables name, on every leaf,
  before the check (`table_calc::with_worked_out`, the grid's own working: the same formula, `lookup`, `nearest` and
  `between`), and reads them as written columns; the table itself is only read, its columns staying formulas. A leaf
  a formula stops on (a lookup with no row for it and no `default=`) has no value: no rate, so no unit may do it, and
  the check's refusal says the column, how many leaves and the first. Tests: a rate column looked up in a parameter
  table by strip (1,000 BCM/h on S1, 500 on S2: EX1 works 120 h, each event's rate its strip's), a process linked to a
  calculated column (ROM tonnes, 50,000 t, equal to the table's total) and a `where` on it, exact; and a lookup with no
  row for S2 refused, naming `ex1_dig` and S2 › B1 › U. The setup page's check (ws2) works the columns out the same way.

- **The calendar a table read from CSV, with a count of machines** (`schedule/calendar-count-and-csv`). Tim, 6 December:
  "The calendar needs to be a table that we can update easily with imports from csv. It has the ability to easily have
  various dates", after asking that each unit have its own "Utilsiation, Availability, equipment count"; then "Yep build
  the engine pieces". The calendars table gains **`count`**: from its date, the machines each unit on the calendar
  stands for, a whole number, empty 1. A unit its calendar counts above one becomes that many machines, `EX1 #1`,
  `EX1 #2`, in its place in the equipment's order, each on its own clock; machine *k* works only on days the count is
  *k* or more (0 stands it down). A rates or downtime row naming the unit or its class fits every machine; one naming
  `EX1 #2` that machine alone. The check says "1 unit (2 machines as the calendars count them)". A calendar's rows may
  now come in any order, each calendar's sorted by date, a date given twice refused naming both rows, so rows read in
  later (last in the table) need no sorting by hand. Reading a CSV into the calendars table is `table.update_records`
  (0099) with **add** and **remove**: update and add the file's dates; replace the calendars the file names; or replace
  the whole table. Tests, worked by hand (five strips of one 10,000 BCM block, EX1 at 1,000 BCM/h, 24 hours a day, each
  strip 10 h): count 1, 50 h, 02:00 on 3 January; a file adding a count of 2 from 2 January, its new date first, 40 h,
  16:00 on 2 January, the second machine digging S4 from 00:00 on 2 January; Dig replaced by one row of 20 hours and 2
  machines with the calendar Other left as it was, 36 h; the whole table replaced by Dig at 1 machine, 50 h again; a
  date given twice refused. In `zd-sched`: a clock counting 1, 2, then 0 machines (72 h and 48 h), rows out of order
  sorted, a count of 1.5 refused, machines matched by unit, machine and class. Exact throughout. *Changed the same day:
  the count is a factor, next bullet.*

- **The count a factor on a unit's hours, and a formula if wanted** (`schedule/count-as-factor`). Tim, 7 December, on
  the machines above: "Equipment count should just be a factor for each machine and be able to use a formula to
  calculate it also. You can link it to a calendar if you want though". A unit is no longer split into `EX1 #1`,
  `EX1 #2`. The equipment table gains **`count`**, each unit's own factor, and the calendar's `count` is a factor from
  its date; both are numbers of 0 or more (1.5 allowed), empty 1, and a unit's hours each day are times both:
  (rostered − downtime) × availability × utilisation × the unit's count × its calendar's count. Its rostered, lost,
  available and operating hours in the period tables are machine hours, times the same. The check says the counted
  units, "1 unit (EX1 ×2.5)". Any column of the five setup tables may be a calculated column (0099): `schedule.run`
  works them all out on every row first, as their grids show them, so a unit's count can be
  `lookup("Fleet plan", "machines", unit=row.unit)` or any formula on its row; a row a formula gives nothing is
  refused, naming the table, the column and the row, never read as an empty cell. Tests, worked by hand on the same
  five strips: Dig counting 1 then 2 from 2 January, 24 h on the first day and 48 a day after, done at 37 h, 13:00 on
  2 January; Dig at 20 hours counting 2, 40 a day, 30 h; Dig at 24 counting 1, 50 h; the equipment's count a lookup
  giving EX1 2.5, 60 a day, 20 h, the equipment table left a formula; the lookup with no row for EX1 refused. In
  `zd-sched`: a clock counting 1, 2, 0.5 then 0 (84 h), a unit counted 1.5 on it (126 h, rostered hours 126 too), a
  count below zero refused, a count in words refused for a calendar row and an equipment row. Exact throughout.

- **Workstream 2a, a schedule an object of the project** (`schedule/setup-page`). Tim, 7 December, asked how a
  schedule should be kept for its setup page: "A Schedule object". `zd_core::Schedule` names the table scheduled and
  its five setup tables by id, and the layer its results go on; saved in the `.zdp` as JSON like a script. Commands:
  `schedule.new` (a schedule of a table, with its own processes, equipment, rates, calendars and downtime tables
  unless given, each named for it, entered and typed in; a calendar's first row, Site at 24 hours, from its start);
  `schedule.set` (a part to another table, or none); `table.set_rows` (a table whose rows are its own written whole,
  every column by name, a number column's cells read as numbers, calculated columns kept, as the setup page edits a
  setup table); and `schedule.run` taking the schedule in place of the six tables (its name and layer from it), run
  again writing the same five tables' next revisions, one undo putting the run before back. The page reads
  `schedule_setup`: the parts, each setup table's rows as words with calculated columns worked out, the scheduled
  table's levels and number fields, the check's lines with capacity a process (hours of work, its units, their
  operating hours in the first year) and each unit's operating hours, worked out whenever shown, the same way a run
  works out its formulas (`work_out`, shared). Test, by hand: made with its tables; the check saying the processes
  table has no rows; rows written for Waste dig, EX1 a PC5500 counted 2 and the class at 1,000 BCM/h; capacity 50 h
  of work against 17,520 h; run by the schedule, 25 h; counted 1 and run again, 50 h, the five tables revised, none
  made, one undo back to 25 h; refusals for a word in a number column and a column left out; equipment taken off; saved
  and opened again the same.
- **Workstream 2b, the setup page** (`schedule/setup-page-app`), on the agreed sketch. The Tables tab's Schedule page
  lists the project's schedules and makes one (+ New schedule: its name, the table, its start). A schedule's page has
  its head (the table it schedules, its levels and rows), a ribbon of Setup and Results, and three columns: the units,
  a card, and the check. Setup shows a unit's card, the processes, all rates, the calendars, the downtime or which
  tables it reads; New, Copy and Remove unit; the check's count; Run schedule (off until the check passes). A unit's
  card: its name, class, arrives, leaves and count; its calendar picked and that calendar's rows edited in place, with
  operating hours a day worked out; its own downtime, with its class's and calendar's under it; each process ticked,
  with its rates rows (where, rate, priority) and its class's shown. The calendars card has a chip a calendar, a strip
  of each calendar's operating hours a month over three years, the rows edited in place, + From a date (a copy of the
  last row), Fill dates (a row a month, each a copy of the last), and Read a CSV (update and add on calendar and from,
  replace the calendars it names, or replace the whole table, what it would change said before Read it in). Every edit
  is one `table.set_rows` run, one undo; a unit renamed is renamed in the rates and downtime naming it too, and stays
  the unit picked. Writes go one at a time, each on the rows as the edit before left them, so two quick edits never
  write over each other. Results opens the tables the last run wrote, which the view now lists (`results`, found by the
  schedule's name). Test: the view lists events, by month, by quarter, by year and by leaf in that order after a run.
  In the app, `zd-app --bench --schedule <project.zdp> --pictures <folder>` drives it from a new project: + New
  schedule of a 48-row table; Waste dig and Coal dig typed in and linked; EX1 (a PC5500 counted 2, 1,000 BCM/h) and
  LD1 (500 t/h) made with New unit and their cards; Site filled February to April and a CSV read in (one date
  changed, one added, said before it's written); the check ready with capacity; Run, 96 tasks on 2 units ending
  2027-09-16 08:24; the event log opened; saved and opened again, still ready with its five tables. All 12 steps pass.

## Known limits

- A count speeds a unit up as more machines would; they are alike and share its tasks one at a time. A machine of its
  own rate or calendar is a unit of its own in the equipment table.
- Re-reading the calendars table's own CSV file (`table.refresh_input`) puts it back to that file, rows read in later
  gone; read later files with Update records, or make the calendar the file you keep.

- A task is still worked whole by one unit: no splitting and no sharing.
- A unit moves between tasks in no time; travel between strips comes later if wanted.
- The capacity balance is for the whole horizon, not period by period; periods come with targets (S4).
