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

## Known limits

- The half-second floor is real time, so on a long run played fast a block shows dug for longer than it took: on the
  large mine at the whole schedule in a minute, each task is shown at least a year (a second of play is two years).
  A unit's chip on the timeline says what it's really digging; its pin, what the view shows.
- A unit counted twice (two machines) has one pin, on the block it started last.
- The list says only run or not for a schedule not picked; its table and finish show once it's picked.
- Follow the work averages the middles of the solids being dug, so two units far apart are followed between them.
- The starting surface is picked and kept, not yet used: the mined-out topography (point 11) will start from it.
- Showing a row or a unit checks the whole setup each time, 2 s on the large mine; it's asked again after each edit.
- The list says "run on an older table" when the table a run read has changed; a schedule pointed at another table
  since is said only in its check, as the list doesn't read each schedule's parts.
