# 0123 — The Schedule side (amends 0108): a third side round the view where a schedule is set up, run, played, read and traced; each schedule picks its tables; one set of design objects, live views saved by Make

Date: 2026-12-09 · Status: accepted (Tim, 2026-12-09: "Go with your recommendations and start SS1", on the Build
Plan's "Schedule side plan" tab, its six questions as recommended)

## Why

Tim played the spike's schedule on the large mine on 9 December and found it "very clumsy": getting to it, the play bar
and controls, and the motion itself. "I want the animation of the schedule to really be the main event - it feels like
its an optional extra with the load 3d button and then going back to the design window." A schedule was set up and run
on the Tables side (0120) and played by loading its table's solids into the Design view.

A clickable prototype went through four versions on his word (`docs/briefs/2026-12-09-schedule-workspace/`, not
committed). Of a Schedule tab on Design's ribbon against a side of its own: "I think the Schedule side is better." Then:
each schedule should pick its tables "from inside the schedule", and "I'll need access to all of the design elements if
they are loaded in the project". Asked whether that made a second kind of design object, he agreed one set of objects,
with live views kept out of the layer tree.

## Decision

1. **A third side, Schedule.** The switch reads Design | Tables | Schedule. A schedule's list, setup, run, play, results
   and trace live there. The Tables side goes back to building and checking tables; a schedule named there opens the
   Schedule side.
2. **The view is the stage, with the timeline always under it**: play, back and on a period, drag the date, speed (the
   whole schedule in a minute by default, or a month or a week a second), Follow the work. Space plays; ← → step a
   period. One clock drives the view, the Gantt, the tables and the reports.
3. **The motion**: each block eases to its share dug and takes at least half a second on screen at any speed; dug ground
   glows in the unit's colour, then fades; a pin over each unit marks the block it digs. Looks: Mining, Progress (by
   when dug), Ghost. Every unit or one. 60 fps on the large mine while playing.
4. **Schedules listed on the left**, each with its table and run; New and Copy. Picking another keeps the date and the
   camera.
5. **Each schedule picks its tables inside the schedule**: Dig from (any table in the project), the starting surface its
   mined-out topography starts from, and Dump to (empty until destination scheduling, stage B of 0100). A changed table
   runs nothing until Run again.
6. **Setup in a dock under the view**, a tab a part (Tables, Processes, Equipment, Rates or Equipment paths, Calendars,
   Downtime, Dependencies, Groups); a row shown on the pit.
7. **Run again replays from the date you are at**, the view where it is, and says the difference. Nothing reruns on its
   own (rule 4).
8. **Results in the same dock, following the date**: Gantt, Event log, By period, By leaf.
9. **Reports on the right follow the date**, each figure with Trace to the solids; a picked block's leaf, run and checks
   on top.
10. **One set of design objects.** The side's Layers tab is the project's layer tree, the same objects as Design; the
    schedule's solids are its table's own layer (0110). Each side keeps its own list of what is on show (display state).
    Tools that make or change objects stay on Design, reached by Edit in Design, which keeps the camera and the date.
11. **Live views are not layers**: Mined-out topography and Period outlines, switched on under Show.
12. **Make saves them as ordinary objects** on a named layer (0091): a surface at the date or at each period end (the
    merge of 0094) and period polygons, period and unit as attributes.
13. **The ribbon**: schedule and Run again; Look; Show; Periods; Make; Share.

The questions, as recommended: the open stack (#371 to #377) merged before SS1; the Tables side's schedule page
retired; the dock folds to the timeline while playing; each schedule names its starting surface; one period polygon a
period, unit an attribute; the Equipment paths plan agreed alongside.

## Built

**SS1, the side** (branch `schedule/side`):

- The switch reads Design · Tables · Schedule. The Schedule side is one panel filling the window, as the Tables side's is
  (`ScheduleSidePanel`, `schedule` in `PANELS`); the workspace's Tables-side group handling is now one rule for both
  sides (`sideGroup`, `showSide`). The side is remembered for each project like the others.
- Schedules down the left, each saying whether it has been run, the one picked its units, tasks and finish. New
  schedule as before (0120); **Copy** is a new command, `schedule.copy`: the same table, a copy of each of its setup
  tables named for the copy, one run and one undo, its results not copied.
- The view in the middle is Design's own: its one canvas is lent to the side's stage while it's in front and given back
  as it goes (`viewport/viewHome.ts`). Nothing is copied: the solids are the table's own layer, coloured where they're
  drawn by the play shader from the spike (`viewport/schedulePlay.ts`), put back as they were on leaving.
- The timeline under the view: play and pause, back and on a period, the date dragged over the run with its years
  marked, speed (the whole schedule in a minute by default, a month, a week or a day a second), Follow the work (the
  view slides to the middle of what's being dug, its angle and distance kept), and each unit's colour and what it digs
  now (a click shows one unit's solids). Space tapped plays and pauses (held and dragged it still pans); ← → step a
  period. Picking another schedule keeps the date and the camera.
- The schedule's setup and results (0120's page) sit under the timeline, folded while it plays and back on pause, the
  edge between dragged for room. The Tables side's schedule page is retired: a schedule asked for there opens here
  (`openSchedule`), and the table's name and the run's tables open on the Tables side.
- Engine: `schedule_solid_leaves`, the scheduled table's solids each leaf of the last run is and their layers, read
  once when the run is readied to play (the spike's, now tested). The summary carries each result table's `schedule`
  and `schedule table` attributes, so the list knows a run without reading it.
- Tests: `a_run_s_leaves_are_found_on_its_table_s_solids_for_the_view_to_play` (six box solids found as the leaves of
  their own words, one not in the table left out, one layer named; nothing before a run);
  `a_copied_schedule_has_its_own_setup_tables_and_runs_to_the_same_finish` (eight objects made, its own rates, the
  original's untouched by an edit to the copy's, the same finish run, one undo a run, a name taken refused). App tests
  for lending the view, the side said to its panels, a schedule opened from anywhere, the side remembered. Bench
  `--schedule` now runs on the Schedule side with 48 box solids, and steps the timeline (on a period to 744 h, → and ←,
  play with the dock folded, Space to pause), copies the schedule and picks back to the same date. All 35 steps pass;
  the run read in 14 ms and readied to play in 1 ms, playing at 60 fps. Not yet timed on the large mine (the spike's
  4.1 s start-up and 60 fps there are the figures to keep).

**SS2, the motion** (branch `schedule/motion`):

- Each task is shown at least half a second at the speed it plays (`MIN_SECONDS`), its share dug eased in and out, so a
  face advances rather than blinks out: the whole schedule in a minute on a 6,200 h run shows a 2 h dig for 52 h, at a
  day a second for 12 h. The floor goes with the speed picked, kept while paused, so stepping shows what playing shows.
- Dug, a block stays cut to its floor, a slab 3 % of its height (at least 15 cm, clear of the ground under it), glowing
  in the colour of the unit that finished it and fading over a second and a half, then it's gone (Mining) or a ghost.
- A pin over each unit at work, on the top of the block it's shown digging, in its colour, its name on a stem; names
  that would cover each other stand on taller stems. One unit picked, its pin only. Pins on and off on the timeline.
- Look on the timeline: Mining (cut down from the top, glow, gone), Progress (every block dug by the date coloured by
  when, early blue to late red), Ghost (faded from the unit's colour to a pale ghost, kept). Kept as the schedule
  picked changes. Follow the work follows what's shown being dug, floor and all.
- The schedule's results in the dock now scroll rather than squash over each other in its height; a long schedule's
  years are named every few years, a tick each.
- The motion's numbers are in `viewport/playMotion.ts`, which the shader follows: tests for the floor at three speeds,
  the easing, and the pin (the block started last of those under way, none at rest, the floor keeping it past its
  finish; 100,000 tasks searched). Bench `--schedule` adds the floor and glow at two speeds, the pins on the stage, the
  three looks and Pins off and on: 40 steps pass. Bench `--play <project>` is new: the schedule played on the Schedule
  side, its frames still, playing, orbiting and following, and a year scrubbed a day a step.
- The large mine (140,220 solids, 52.1 M triangles, a 123-year run on 5 units), bench `--play`: ready to play in 5.6 s
  from picking the schedule (the spike's 4.1 s did less: no list, no setup page); 60 fps still (p95 17.0 ms), playing
  the whole schedule in a minute (60.1 fps, p95 17.2 ms) and a month a second (60.2 fps, p95 16.9 ms), orbiting while
  it plays (60.0 fps, p95 16.8 ms) and following the work (60.1 fps, one frame over 33 ms in six seconds); a year
  scrubbed a day a step in 12.2 s, each day drawn in two frames (p95 35.9 ms, worst 37.2 ms).

**SS3, the setup dock** (branch `schedule/setup-dock`):

- The dock opens on **Tables**: Dig from (the table scheduled, changed there), Starting surface (any surface of the
  project, the ground its mined-out topography will start from) and Dump to, greyed until stage B. The starting surface
  is a new part of a schedule, `surface`, set by `schedule.set` (a surface, a table refused there), kept by a copy.
- **Show on the pit**: an eye on each rates row, and Show on the pit on a unit's card, colour the table's solids where
  it reaches, over whatever plays: a row lights the blocks its where keeps; a unit is strong where it's first choice,
  pale where it digs after another unit, grey where it can't. Every solid is drawn whole while it's shown; Play, leaving
  the side or the eye clicked again puts the play back. Asked again as the setup changes. A number a solid beside the
  play's, drawn by a small shader of its own put on the layers while a reach is shown (in the play's shader it cost
  6 fps on the large mine while playing, with nothing shown); a layer the run never reached takes a table for it. Engine:
  `schedule_reach`, the setup checked as a run checks it, then each task's fit for the unit against the best of all
  units (`Assign::fit`), or a rates row's where (`Assign::keeps`, now public).
- **Run again** keeps the view and the date, and the side says how the finish moved: "finishes 16 Sept 2027, 3 days
  sooner", or "as before".
- **A run on an older table**: a run writes the table's id and revision on its tables (`scheduled table`,
  `scheduled revision`). The table changed since, or the schedule pointed at another, the check says so ("Run on the
  table as it is") and the list says "run on an older table". It never refuses a run: a deleted table still does.
- Tests: `a_rates_row_and_a_unit_are_shown_on_the_blocks_they_reach` (two strips of three blocks, EX1 home on S1 and
  EX2 on S2 at priority 1, their class anywhere at 2, LD1 the coal: row 1 lights S1's three solids exactly, the class
  row all six; EX1 strong on S1 and pale on S2, EX2 the other way, LD1 strong on all six; a row or unit not there
  refused by name); `a_schedule_s_tables_its_surface_a_run_on_an_older_table_and_a_copy_on_another_table` (the surface
  picked and a table refused there; the table edited after a run said, not refused, gone once run again; a copy kept
  the surface and, pointed at a two-block table, ran on those two leaves only, the original's six as they were; pointed
  back, it said it last ran on the other). App test for the finish's words. Bench `--schedule` adds the Tables card and
  the surface picked, a third rates row (LD1 on S1-S2 after EX1) shown on the pit lighting 16 of the 48 solids, LD1
  shown strong on all 48, Play putting the play back, and the table edited, "run on an older table" listed, Run again
  keeping the date and saying the finish is as before: all 47 steps pass. Bench `--play` adds a unit shown on the large
  mine: worked out in 2.0 s (the setup checked over 140,220 leaves), shown on 71,526 solids in 0.3 s, then 60 fps
  (p95 17.0 ms). Playing there is as SS2 left it: 60 fps still, playing, orbiting and following.

**SS4, results and reports at the date, and Trace** (branch `schedule/results-dock`):

- **The date is the side's.** The timeline says where its clock is a few times a second while it plays and on each step
  or drag; the dock's results and the reports follow it, and a bar, a period's row, a task or a leaf takes the date to
  its start. Months, quarters or years are picked once for both.
- **Results in the dock** (point 8): **Gantt** (every task a bar on its unit, the period at the date shaded, the date a
  line laid over the chart and moved without drawing the bars again), **Event log** (a row a task in order of its
  start), **By period** and **By leaf** (a leaf's first start and last finish, and what each process dug of it). The rows
  under way at the date are marked "now", those done pale, and kept in sight as the date moves (Keep in sight, on by
  default). Rows are drawn a screenful at a time: the large mine's event log is 140,220 rows.
- **Reports on the right** (point 9), on show while it plays, folded away with a click: the period at the date, each
  process's figure with **Trace**, the strip ratio (the processes in m3 over those in t), what was dug before it, a bar a
  period (a click goes there), each unit's busy share in it and what it digs at the date, and the whole schedule against
  its table.
- **Trace** a period's figure: the period table's figure; the tasks in it, a task over the period's edge split by its
  unit's operating hours as the period tables split it; each task's leaf, what the whole schedule's tasks dig of it
  against the table's field (its rows added, calculated fields worked out on those rows only), and its solids measured
  against the table's volume. Each step is checked against the one above to a part in a million (or a thousandth of a
  unit), and says how far apart where it isn't. A leaf's click picks its solids and frames them.
- **A picked block** goes on top of the reports: its leaf, its rows and solids, each process's tasks (unit, from, to,
  why then), what share is dug at the date (by clock hours, as the view cuts it down), who may dig it (each unit a rates
  row lets, by priority, the first choice marked; said, not refused, while the setup's check doesn't pass), and its
  checks. Nothing is written on a solid: one kind of number lives in one place.
- The event log gains **Operating start** and **Operating finish**, each task's start and finish in its unit's operating
  hours, so a trace splits tasks at a period's edges from the period table's own operating hours with no clock worked
  out again. A run from before has its clocks worked out from the setup as it stands. The results carry each task's
  quantity (`tasks.done`).
- What the side reads of a run is kept by the app against the project's generation (`TraceCache`): the results, the
  event log, the table's rows by leaf, its solids by leaf, and the setup checked, each read when first asked for and
  kept until anything changes.
- Tests: `a_period_s_figure_traces_to_its_tasks_split_at_the_month_s_edge_and_a_picked_block_to_its_leaf`, worked by
  hand (five blocks of two seams, 10,000 BCM and 5,000 t a leaf, EX1 at 1,000 BCM/h and LD1 at 500 t/h on a 17.5 h day
  from 30 January, so January is 35 operating hours: EX1's waste is three leaves and half of B2 L in January, 35,000
  BCM, the half split 5,000 either side of the edge; LD1's coal 12,500 t with B1 L split 2,500 either side; February
  65,000 BCM and 37,500 t; each leaf's tasks equal the table; a leaf with no solid said; a third month refused; S1 B2 U
  picked shows its one row, one solid, one task a process, EX1 then LD1 first choice);
  `who_may_dig_a_block_lists_each_unit_by_priority_first_choice_marked` (S2 B1: EX2 by its own row first, EX1 by the
  class row after, LD1 the coal). App tests for the rows under way, a leaf's span and state, what each unit digs, the
  share dug, the strip ratio and what was dug before. Bench `--schedule` adds the reports at February, By period marking
  it and a row taking the date back, the event log and By leaf marking what's under way in sight, the date line on the
  Gantt, February's waste traced with every step checking, and a leaf picked from the trace showing its tasks, EX1
  first for its waste and its checks.
- Bench `--schedule`: 49 steps, all pass. Bench `--play` on the large mine (140,220 solids, 52.1 M triangles) with the
  reports on show and the dock on the event log: 60 fps still, 59.9 playing the whole schedule in a minute, 60 a month
  a second, 60 orbiting while it plays and 60 following (p95 16.8 ms each), as before SS4. A period's figure traced
  (54 tasks, 54 leaves, 3 checks pass) in 2.1 s the first time after the run is read, 68 ms after (59 ms in the
  engine); a block picked in 53 ms. The bars a period and the Gantt keep the period at the date as a band laid over
  them: drawing the bars again for each period cost the large mine 4 fps while it played.

**SS5, the design layers on the Schedule side** (branch `schedule/design-layers`):

- **Each side its own list of what's on show.** Design and the Schedule side each keep their layer ticks and hidden
  objects (`Display.sides`, `Display.front`). The first visit to the Schedule side starts from what Design shows; from
  then on a layer ticked off here stays on in Design, and back. Both lists are saved with the project, filtered to what
  still exists. The live list is always the side in front's, so every hide and show works as before. The app asks the
  engine to swap only when the side on screen and the engine's side in front differ, so opening a project on the
  Schedule side swaps once.
- **Layers** beside **Schedules** on the left: the project's one tree, the same objects as Design, shown only. Ticks,
  hide, opacity and colour, filters, zoom to and pick work. New, rename, delete, recolour and the drawn-on layer stay on
  Design.
- **The view bar on the stage**: Select, Measure, Snap, Plan, Orthographic, zoom to what's picked and to everything,
  and Section with its step and fill. No Draw string: a string being drawn on Design is left as the view comes over.
  M, 2, [ and ] work here too.
- **Properties on the right, shown only.** Anything picked that isn't one of the schedule's blocks shows its Properties
  on top of the reports (beside the stage before the schedule has run). A picked block keeps its SS4 card, with its
  Properties folded under it. **Edit in Design**, on both, goes to Design with the pick and the camera as they are;
  back on the Schedule side, the date is where it was.
- **The table out of date** since it ran (point 10): one of the table's solids edited on Design since the table's
  reserves run is said in the schedule's check ("Reserves Base is out of date: 1 block changed since it ran. Run it on
  the Tables side, then Run again to schedule it as it is.") and marked on the list. It is never refused. A table from
  a CSV has no run in the log to compare with, so nothing is said of it.
- The play waits for the view to draw what the project shows before it counts its solids, and a newer ask to play
  supersedes an older one. Opened straight onto the Schedule side, the large mine readied its play before its solids'
  tiles had loaded, found none, and never tried again.
- Tests: `each_side_keeps_its_own_list_of_what_is_on_show` (a layer off on one side stays on on the other; hidden
  objects the same; a first visit copies), `each_side_s_list_of_what_is_on_show_is_saved_with_the_side_in_front`
  (both lists and the side in front through a save and open),
  `a_solid_of_a_scheduled_table_moved_since_it_ran_is_said_in_the_schedule_s_check` (a block moved 1 m east on Design:
  said in the check, not refusing, gone once the table runs again). Bench `--schedule` adds nine steps: the bar
  without Draw string; Measure across the survey, 80.00 m in plan; a section through the pit; the Layers tab shown only,
  Surveys off here and still on in Design, off again back here; the survey's Properties shown only; Edit in Design with
  the pick and the camera kept (moved 0 m); back with the date where it was. 64 steps, all pass.
- Bench `--play` on the large mine (140,220 solids, 52.1 M triangles) with the left on Layers, the reports on show and
  the dock on the event log: 60 fps still, 59.4 playing the whole schedule in a minute, 59.6 a month a second, 59.7
  orbiting while it plays, 58.4 following (p95 17.1 to 17.9 ms), as SS4. A period traced in 2.5 s the first time, 83 ms
  after; a block picked in 71 ms. The side itself never reads the view's tools: the bar on the stage does, so a change
  to them redraws the bar, not the side (reading them in the side cost 3 fps and a dozen long frames).

**SS6, the ground and the period polygons, the engine half** (branch `schedule/period-ground`; Make's buttons and the
live views are the app half, after it):

- **`schedule.surface_at`** makes a scenario's mined-out topography at a date (`at`) or at the end of every month,
  quarter, year or reporting period (`every`): its starting surface with the blocks dug by then taken out, lowest
  winning as 0094's merge. A grid at 5 m unless a cell is given, or on the starting grid's own nodes; or, with `output`
  as `surface`, exact. New objects on `Mined-out topography`, each with `schedule`, `mined out to` and `period`.
- **`schedule.period_polygons`** makes the outline in plan of what was dug in each period, as closed strings on `Period
  polygons`, with `period`, `from`, `to`, `unit` (every unit that dug there) and `blocks`. One polygon a period; parts
  apart and holes are named as `string.polygons` names them. Each corner sits at the floor of its lowest block.
- **When a block is dug**: once the last of its digging is done. A process whose `digs` is no (drill, blast, rehab) opens
  nothing and holds nothing back. A block part dug at the date is left standing whole, and said. A date alone means the
  end of that day, as a period's last day does; a time runs to the end of its minute, as the output shows finishes. A
  finish on a period's edge is the earlier period's, as the period tables count it.
- **A grid can be a scenario's starting surface**, as a survey often is.
- **Said, never hidden**: blocks with no solid, a run that did less than the table's quantity, solids past the edge of
  the starting surface, slivers left out. Refused: no starting surface, never run, a date before the start, and grids
  adding up to over 100 million nodes, with the cell that would do.
- **What real shapes needed** (`zd-geom`'s `mined_out.rs`), found on one year of the large mine, 1,374 solids of about
  2,600 triangles, by checking the exact surface against the grid node by node. A floor's slivers and upright steps,
  taken for holes, left spikes of ground with no width, and closing them pulled the floor up by as much as 22 m; a
  floor's skin is now taken by patches (`whole_skin`), and parted where it touches itself at a corner. After it 2 of
  163,349 dug nodes differ, by 3 mm and 8 mm. The outline had 126 slivers between neighbours, now left out and counted.
- **Put back on its strings faster**: a corner from the area work that lies on no edge looked at every edge there is;
  it now looks outward from the corner (`polygon_ops.rs`, so `string.polygons` too), with the same answer.
- Tests: `crates/zd-commands/tests/schedule_ground.rs` (a strip of five blocks of 50,000 m3: 100,000 m3 out by the end
  of January and 250,000 by the end of February, to a part in a billion; a minute before a block finishes and the
  minute it does; polygons of 10,000 and 15,000 m2; a grid to start from giving the same grid again), and in
  `mined_out.rs` the ground at each time, ground over a block, a block past the edge, a sliver in a floor either way up,
  a floor touching itself at a corner, and slivers between neighbours.
- On the large mine (140,220 blocks, 280,440 solids, a schedule of 123 years), release build, 48 threads, after the file
  is open:

  | Made | Time |
  | --- | --- |
  | One grid at 5 m | 2.5 s |
  | One grid at 2 m, 10.6 M nodes | 3.6 s |
  | 123 year-end grids at 10 m | 4.8 s, 2.2 s of it the grids |
  | One exact surface after a year, 7.2 M triangles in, 3.4 M out | 18 s |
  | One exact surface after ten years, 24.1 M triangles in, 3.0 M out | about 99 s |
  | Polygons for 123 years, 362 strings | 34 s |
  | Polygons for 492 quarters, 1,321 strings | 72 s |

  Year-end grids at 5 m over all 123 years are refused, 209 million nodes, saying 8 m would do.

**SS6, the live views and Make, the app half** (branch `schedule/mined-out-ground`):

- **Show › Mined-out**, on from the start: the starting surface dug out as the date moves, in its own colours but
  never see-through, standing in for it while it's on. One grid on the starting surface's own nodes, or at 5 m; the engine gives
  every drop each node takes and when, sent to the view once, and the shader finds each node's height at the date. The
  ground drops to a block's floor as its digging **starts**, since the block itself is drawn being cut down onto that
  floor; a surface made leaves a part-dug block standing whole. With it on, dug blocks go in every look, and Progress
  colours the ground by when it was dug. With no starting surface the button says to pick one in Settings.
- **Show › Outlines**: what was dug in each period, on show from the period's end, early blue to late red, named at its
  largest part, the latest names first where there's no room. Drawn to within half a metre of the polygons; a polygon
  made keeps every corner.
- **Periods** (month, quarter, year, the scenario's reporting periods) is the reports' own choice, on the ribbon too:
  the outlines and Make go by it.
- **Make**: Surface now, Each period and Polygons, as a grid or exact, by the engine half's commands, one undo each. A
  layer newly made is left off on this side, where it would lie over the play, and on in Design; it's said which.
- **Only digging takes a block away.** A process with `digs` at no (drill, blast, rehab) moves its unit's pin and
  colours the block, and no more: before, a block was cut down by whatever was done to it first.
- **None down as digging**: a process added in the app starts with `digs` at no, so a scenario set up there without
  touching it digs nothing by the letter of its table, and no ground would ever have gone. Each process then counts as
  digging, and it's said, with what to set. The default itself is as it was, since dependencies read it too.
- **A fault in the engine half, put right**: a block nothing digs was taken out of the last period's surface, "never"
  and the open end of the last period both being held as infinity.
- **Snaps, clicks and boxes see what's drawn**: they pass over a block dug by the date and the starting surface under the
  ground, and land on the ground as it stands. The shell is told once when each solid is dug, and each ask says the
  hour. Asks are numbered: "nothing playing" could reach the shell after the next schedule had, and win.
- **A starting surface may be a grid** of RLs in both pickers.
- **What it cost to draw.** Every year's outline on the large mine carried each corner of the block solids, and with
  them on it played at 36 fps; thinned to half a metre, 52. Seen through, as that mine's topography is saved, the ground
  cost 2 to 3 fps more than it does solid. The ground's 3.4 M triangles are drawn every second, fourth
  or eighth node while a cell is under two pixels (the Detail setting, 0097). A chart in the dock is drawn again only at
  a new size, and at most two frames wait on the graphics card.
- Tests: in `crates/zd-commands/tests/schedule_ground.rs`, the live ground at the middle of each of the strip's five
  blocks a hundredth of an hour either side of its digging starting; the outlines against the polygons made; a block
  nothing digs still standing at the last month's end (200,000 m3 out of 250,000); no process down as digging, all five
  blocks out and said. In `app/tests/minedOut.test.mjs`, a node's height by the hour, the height between nodes, a ray at
  45 degrees to a centimetre, the ground at each coarseness covering the same 2,400 m2, a surface's date in words. The
  shell's solids passed over from the hour they're dug. Bench `--schedule`, on a survey at RL 10 over the 48 boxes: the
  ground at all 24 columns at five dates to a millimetre, a snap down a column at the start and the end, the outlines'
  areas against the columns finished each month, each Make checked and undone.
- Bench `--play` on the large mine (140,220 solids on show, 55.5 M triangles, its topography a 5 m grid), the screen at
  56 Hz that day: the ground worked out in 5.8 s (1.7 M nodes, 6.4 M drops from 280,440 solids) and on show 8.8 s after
  the side was asked for, the play not held up; 55.9 fps still; the whole schedule in a minute at 54.8 with the ground,
  55.3 without it (p95 18.4 and 18.3 ms); a month a second 55.6, orbiting while it plays 54.1, following 53.1; with every
  year's outline on as well, 52.3 (p95 34.7 ms, one frame in fourteen missed), the 123 years outlined in 29 s, off to
  one side and stopped if another is asked for. A year scrubbed a day a step in 15.1 s, two frames a day.

## Known limits

- The half-second floor is real time, so on a long run played fast a block shows dug for longer than it took: on the
  large mine at the whole schedule in a minute, each task is shown at least a year (a second of play is two years).
  A unit's chip on the timeline says what it's really digging; its pin, what the view shows.
- A unit counted twice (two machines) has one pin, on the block it started last.
- The list says only run or not for a schedule not picked; its table and finish show once it's picked.
- Follow the work averages the middles of the solids being dug, so two units far apart are followed between them.
- A section from the Schedule side cuts the solids whole, as they stand, not as dug at the date.
- Nothing is edited on the Schedule side: a rename, a delete or a drawn string is on Design, by Edit in Design.
- Nothing marks a surface or polygons made as out of date after another run: they stay as made, with the date they're to.
- The live ground has no height, and none is drawn, where a block is dug past the edge of the starting surface; it's
  said. It's a grid, so a wall is as wide as its cell; an exact surface made has the wall itself.
- An outline's corner sits at the floor of the lowest block there, so where a period finished one seam in one block and
  the seam under it in the next, the line between runs down from one floor to the other.
- An exact mined-out surface can keep a peg of ground a millimetre or so across where neighbours don't quite meet: one
  in the year of the large mine looked at. A grid has none.
- Showing a row or a unit checks the whole setup each time, 2 s on the large mine; it's asked again after each edit.
- The list says "run on an older table" when the table a run read has changed; a schedule pointed at another table
  since is said only in its check, as the list doesn't read each schedule's parts.
- The first trace or pick after a change reads the run again: on the large mine 1.0 s for its results, 0.6 s for the
  first period trace, then about 50 ms a trace; who may dig a block checks the setup once, 1.5 s, then 1 ms a pick.
- The share of a picked block dug at the date goes by clock hours, as the view cuts it down; the period figures go by
  operating hours, so a block mid-dig over a shutdown may read a little ahead of the period's split.
- The strip ratio reads processes in m3 as waste and in t as coal; a site with other units sees none.
