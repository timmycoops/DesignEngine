---
paths:
  - "crates/zd-sched/**"
  - "crates/zd-commands/src/builtin/schedule*.rs"
  - "crates/zd-commands/tests/schedule*.rs"
---

# Scheduling engine

`zd-sched` works a schedule out from tables; `builtin/schedule*.rs` are its commands and views. Decisions 0100 (the
scheduler), 0120 (setup), 0122 (groups, ranged parameters), 0130 (a scenario owns its parts), 0131 and 0133 (paths), 0134
(release logic), 0135 (the coal blender), 0136 (trucks), 0137 (cases and levers), 0138 (reports), 0139 (dumps and hauls),
0142 (rolling ramps).

- **Dependencies are never bypassed.** A path, a stay, a claim or a sort only chooses among released tasks.
- **Release logic** (`zd_sched::release`, 0134) is made with the tasks: each one's step before any equipment, and the links
  needed. A run waits on needed links only, so anything that changes what a link means (a share, a lag, a lead) goes in
  `release_logic` too, or a link is dropped that something still needs. The search may keep one too many, never one too
  few. `schedule_release` leaves lines out to try and writes nothing.
- **One place before another** (`before.rs`, 0134 DP2): `from` and `to` are filters, pairs are places matched by the
  table's levels and order, never by distance. `strip: +1` is the next strip there is. The line's links are thinned to the
  last tasks of one place and the first of the other (`tied`), and `Plan.ties` keeps both places whole: anything that
  leaves another rule out makes them again (`tasks_without`), and anything that shows what a line reaches reads the ties,
  not the links. `Ground` is the one place that pairs strips and fills gaps, for `across strips` too: up for what must be
  finished, down for what waits, the nearest group, each counted in `Gaps` and said on the line.
- **The seam list** is judged by the blocks' solids, a seam whole however many benches it's in (0111, "By the solids"): the check
  (`schedule_held.rs` `heights_of`, `table_model.rs` `seams_out_of_order`) and Levels…'s button go by them, rows only where no solid settles it.
- **Rolling ramps** (`ramps.rs`, `way_out.rs`, 0142): pieces of the reserves left standing by a `rolling ramp` line, worked out before
  the tasks. Ramp ground goes by its ramp alone, so a rule that links leaves leaves it out and counts it in `Gaps.ramp`; a
  piece that stays has no task. A ramp's links are ties, as `before`'s are. A way out is looked for, never enforced.
  A straight ramp goes down both ways from its start, a switchback one way; trucks get out off strips' ends and over the outer sides of the first and last strips.
  `blocks level` (`level.rs`) goes by the table's benches in order, and is linked last: a link that would loop with another rule is left out and counted (`Gaps.loops`).
  Loads go up it (RR4, `climbs.rs`): `PitsNow` is the pits as they stand, told of each task done in a run (`Tipping::dug`) and dug again from a run's own dates by
  whatever looks back at it (`pits_of_run`, `on_to`). Any new caller of `minutes_to` or `route` has to pass the ways `up`, or it won't agree with the run.
  `schedule_ramps.rs` gives the pit what's standing and the ways out at a step or date; the view asks for the ground once and the way out as its clock moves
  (`ScheduleRamps.tsx`, `wayOut.ts`, whose buffers are filled again, never made anew).
  Options are cases (RR3): a change to a ramp's `down` moves it by whole blocks or to a first block, its shape kept, or gives a whole way down
  (`ramp_starts.rs`, `schedule_case_ramps.rs`). A run's ramp figures are worked out once a run and kept; a case that leaves more under its last
  ramp digs less, so never show its finish without the coal it leaves.
- **What is above what** goes by the table's order where the pit has the seam named somewhere, else by the Names table's
  order top down (`names.rs`), else the table's.
- **Sets and shared names** (`sets.rs`, `names.rs`) are parts of the scenario, as its groups are. A rule's `set` keeps it
  to the pits that use the set; no set is every pit. `set` and `note` are optional columns, as a path's are.
- **The dependencies pad** (`schedule_dependency_pad.rs`, 0134 DP3) writes `schedule.set_dependencies`: one set's lines,
  or those in no set, whole, the others left as they were. The text is only another way to read the table: a rule or a
  column added to the engine is added to `dependencyText.ts` too, both ways, and its test reads every dependencies table
  in the engine's tests to text and back.
- **The Names page** (`schedule_name_page.rs`, `zd_sched::stacks`, 0134 DP4) writes `schedule.set_names`, the whole table.
  A row that takes a whole level by a column (`seam: *; Common seam: Upper`) is read first, so a place typed wins wherever
  its row is. A stretch is blocks of a pit that go by the same words; suggestions go by words, then by count and order with
  the partings between, never by where a seam lies, and are only written when taken.
- **A loop keeps its plan** (`Looped`, on the check): the tasks and rules in it, for the pit. A line is drawn on the pit
  from the linked tasks alone (`schedule_rule_reach`), so units, rates and paths needn't pass first.
- **A path is a row a line** of the Paths table (`zd_sched::paths`): the first line on a unit's path to name a task has
  it, and rows sharing a line number are one line. `group`, `groups by`, `stay`, `claim`, `pick`, `label` and `note`
  (0133) are optional columns, put in the table when a line first uses one; a path using none runs as it did before them.
  `group` may name several, `strip / horizon` (`group_names` in the engine, `groupItems` in the pad: one rule, both sides).
  A row with only a note digs nothing: the pad's note after a path's last line. A row with a `deadhead` (0141) digs nothing either: a walk on
  a line of its own, once everything above it is dug. It's no task and no row of the output: the walks are kept beside them (`deadheads`),
  their hours are never among those worked, and nothing is charged for them. The pad writes `schedule.set_path`, and
  keeps a unit's line numbers where its class has lines too, as the two are dug by number.
- **Any number of the setup may be a formula** (`setup_numbers.rs`, 0155): a cell that starts with `=`. A rate and a cycle time are for a block:
  each is a column put on the scheduled table for the run, so `zd-sched` reads a field and knows no formulas. Every other is worked out on its
  own row first. Anything that reads a setup table reads it through `setup_numbers::worked`, never as it's typed. What they look up marks the run
  (`setup_marks`). Rates rows of one unit, process and place are one rate by date (`from`); a task keeps the rate it started at.
- **Sorts** (`zd_sched::sorts`) are a part of the scenario, as its groups are: a name and what it goes by. A name can't be
  a level's, a field's, a grouping's and a sort's at once.
- **A new owned part** goes in `Schedule`, `OWNED_PARTS` and `parts()` (`zd-core/src/schedule.rs`), `SETUP_PARTS`,
  `part_of`, `set_part` and the setup page's list (`schedule_setup.rs`), `PART_WORDS`, `TREE_PARTS`, the parts a run marks
  itself by (`setup` in `schedule.rs`, or its dates read as out of date at once), and the app's `OWNED_PARTS` and
  `partOfCheck`; and it moves the file version (`exchange.md`).
- **Trucks** (`trucks.rs`, `Sharing` in `sequence.rs`, 0136). Trucks and Cycle times are the scenario's own (`TRUCK_PARTS`), made when
  asked for; `Schedule.truck_limit` is the switch. Off, the schedule is to the bit what it is with no trucks, and the trucks wanted are
  counted beside it: anything new must keep both true (`enough_trucks_change_nothing`). On, a fleet is shared again at every start, finish
  and change in hours. A unit's `turns` never goes back, or a finish timed for its last job passes for this one's. A task's quantity
  is cut by the hours it was **dug**, never by its unit's operating hours: use `TaskSpans::dug`, `cut` or `each_share`, and nothing
  else, wherever a task is split by date. How far each fleet was shared is kept on the output (`trucks ran`), and is left out of
  Properties for its size. A grouping may be named in a cycle time's `where`. After coal, trucks go to the waste needed soonest
  (`Schedule.truck_share`, `Haulage::in_line`): the free run is placed first and gives the line, so each task then has a place of its
  own, while evenly has a place a priority: test anything new both ways (`TruckShare::ALL`). `steady.rs` finds the fewest steady trucks and
  writes nothing; its answers are whole runs, so they must stay equal to a run with that number typed in.
- **Hauls** (`hauls.rs`, `roads.rs`, 0139). Roads and Truck speeds are the scenario's own (`HAUL_PARTS`), made when asked for. A road is a
  project string by name; where blocks, dumps and roads are is `Ground`, kept by the setup cache and compared by pointer, so take it from
  there. Every way through the roads is worked out once for each lot of roads open together. A typed cycle time wins. In a run, ask
  `Haulage::minutes_from` once a choice, then of each dump: a large mine asks it hundreds of times a load. `Hauls::route` is the way one
  haul goes, as legs whose minutes add up to that same cycle; it works the way out afresh, so ask it of a load picked, never of a run's.
- **Against the best** (`haul_best.rs`, 0139). The least truck time a kept run's loads could have taken, by the blender's solver, as
  hours saved by moving BCM off where the run sent it: the best is never worse than the run, and a change that makes it so is wrong. By
  month always, over the whole run up to `AT_ONCE` loads. It reads a run and changes nothing.
- **Costs** (`costs.rs`, 0139). The Costs table (`COST_PARTS`) is typed rates against what the run's output already says, so it changes
  nothing in a schedule and never makes a run old; only cases are made old by it. The first row of a cost that fits a task is its rate, and a
  row with no rate still takes its tasks, at nothing, and is said. `Costing::of` is the one place a run is costed: the page, a case and the
  report all read it. Never make up a rate: the split would be made up too.
- **Dumps** (`dumps.rs`, 0139). A dumps table is an input any scenario may read; Where waste goes (`tips`) and Dump releases (`releases`)
  are the scenario's own (`DUMP_PARTS`), made when asked for. With no dumps picked the schedule is to the bit what it was. A dig, a rate
  and a truck are in BCM: swell counts only in the dump, as cubes. A waste task is dug in pieces, one a dump block, so an output row is a
  piece, not a task: count tasks by process and leaf, and read what an event dug from `Event.quantity`, never from its task. A dig with
  nowhere to tip stands (`stood`) until there is, and what's left with no room says so and stops nothing else. A line falls
  through to the next that fits, so the order of the lines is the fill order; places are paired by name (`strip: same`), never by distance.
  A cycle time may name a `dump`, an optional column, and `shortest` goes by it. Only the dumps' columns the tables name, and `room`, are
  worked out before a run. A releases row with a `ramp` keeps a ramp in the dumps (`dumps/ramps.rs`, 0142): the pit's code on the dumps turned
  over, so change `ramps.rs` for both. Room over the last ramp is never filled: count room by `holds_ever`, never by `room`. Its second table, `dumps filled` (`DUMPS_TABLE`), is made, revised and taken away with the run.
- **Cases and levers** (`schedule_cases.rs`, `schedule_case_rows.rs`, 0137; the scenario's own, `CASE_PARTS`, made when asked for, and
  neither marks a run as old). A change is made in a copy of the setup's tables, then checked and run as any setup is
  (`SetupCache::check_changed`), so a case equals the scenario with it typed in, to the last digit: a new part, column or setting must
  keep `a_case_digs_what_the_scenario_with_its_changes_typed_in_digs` true and gets a line in it. A new setup table goes in
  `CHANGED_PARTS` and `SetupParts::part`/`put`, and in `same_plan` if the tasks or links read it. A run asks `ReadySetup::to_run`, which refuses
  all `schedule.run` does; `ReadySetup::of` is for showing a setup that isn't ready. A change whose `where` fits no row is refused,
  never made to nothing. A cell may move the column or parameter it names (`moved.rs`: `Dig rate × 1.1`): read rates, cycle
  times and `ParamRef`s through it. Compare (`schedule_case_compare.rs`), a case played and a case made a scenario (`schedule_case_made.rs`) all run
  the setup as it stands and keep nothing: `does` says whether two changes are the same one, read as the setup reads them, and a new
  kind of change must keep `a_case_made_a_scenario_or_played_digs_the_same` true. Solids are matched to rows one way, `table_solids`. What the runs wrote carries `schedule table` starting `case`: leave it out of a run's own
  output, as the blend's is (`besideRun`). A blended scenario's cases are blended (`schedule_case_product.rs`, CL4) by the
  scenario's own code and periods; `digs_the_same` lets a change to the blend alone share the scenario's run, so a blend part the
  digging comes to read must leave it. Compare asks for product apart, as three densities take over a minute a blend.
  A change may `use` another table or another scenario's path (`schedule_case_swaps.rs`, CL5): other tables go in first (`made_in_order`), and
  what's used is marked in the run that uses it (`Used`), never in `read_marks`, so only those cases go out of date. A part of the setup that
  could be swapped whole goes in `USED_PARTS`.
- **Reporting periods** (`periods.rs`, 0154): each one ticked is a list of its own, cut from the run's start by `grain_edges`; only
  shifts, days and weeks may stop, and what's done after is in none of them. A run's results always carry months, quarters and years,
  `ticked` or not, so a sum that needs months reads `by month` by name, never `periods[0]`. Nothing here needs the run again. The
  blender's own are `months then years`, and a report by days goes on by month to the end so its totals are whole.
- **Reports** (`schedule_report.rs`, `schedule_report_rows.rs`, `report_periods.rs`, 0138; the scenario's own, `REPORT_PARTS`, made when
  asked for, and nothing a run hangs on). Every figure is worked out in `schedule_report`, never in the app or the workbook: a row
  says how it's made (`RowMade`), and its total is what that formula gives. A view of a run reads it through `run_read` and
  `cut_into` in `schedule_results.rs`. What changed since a run is `changes_since`, one list for every page that says so. The page
  (`schedule_report_html.rs`) only lays out a report's rows: no script, nothing fetched, and no figure of its own. The workbook
  (`schedule_report_xlsx.rs`) keeps its sheet names, their order and the first figure in C8, as sites link to them; a new kind of row
  needs its formula there, with the engine's figure stored. Write a cell only through `say`, `put`, `put_words` or `figure`: they keep the
  app's preview too (`BookSheet`), so it can't differ from the file. The sheet (`schedule_report_sheet.rs`, RP4) reads and writes through
  `ReportFrom`, taken under a short lock and worked off it. The Gantt (`schedule_report_gantt.rs`) and the cases
  (`schedule_report_cases.rs`, the Cases page's own measures, nothing run) are the engine's too. The engine says which days want a
  picture of the pit and the app takes them (`reportPictures.ts`, `Viewport.takePicture`, which puts all it changes back): they come in on
  `ReportAsk`, matched by hour, and one that doesn't match leaves the section out. Which processes are
  coal and which waste is `coal_and_waste`, for every page: `no` in `truck load` means no trucks, never no waste.
- **The blender** (`blend.rs`, `blend_inputs.rs`, `schedule_blend.rs`, 0135) only reads a run. Products, Feed and Plant are the
  scenario's own, as Prices is, Washability is shared; none is made with a new scenario or marks a run as old (`BLEND_PARTS`). Only what
  goes into products comes from the solver: rejects and coal not placed are what's left, so coal adds up by construction.
  A solver is behind `Solver`, and every hand case runs on HiGHS and on the tests' own simplex. Anything new it reads goes
  in `read_marks`. The page reads `schedule_blend_view.rs`, never the tables, and what it wrote carries `schedule table`
  starting `blend`: leave those out wherever a run's own output is looked for (`besideRun`). The campaign plan (`campaign.rs`)
  is worked out only where there's a Plant: which campaigns run by whole numbers, to `NEAR`, then their tonnes exactly (`campaign/choose.rs`: in parts
  first, the search only where that falls short, and the fewest proven only where few could run).
  With a feed rate it's run a period after another (`plant_run.rs`, its tables `schedule_blend_run.rs`), each starting with
  the piles the last one left, on until they're empty. Stockpiles is read only then. Tonnes carry their water
  (`Source.water`) and qualities never do; `blend balance` has every tonne in and out, and its solids must be equal.
- **By rank or by price** (`Schedule.made_by`, `schedule_blend_price.rs`, `price_inputs.rs`, 0135). The solver makes products by price
  only where every one has a `Price`, so by rank they're taken off before it and used for the value alone (`Goods::chosen`). By price a
  worth of easing is money: the unit of its column says so, and `plan_by_price` is told apart, as a plan by rank is kept where that's
  worth more. Products are a list a period, as prices and part months change them. `campaign/ahead.rs` only values coal kept on
  its pile; every rule is still the period's own plan's to keep.
- **Washability from grids** (`builtin/washability.rs`, `Session::add_washability`, 0135) is set up out of a table's own steps: the
  Interrogate step's weights, `floats_…` fields and `washability_ash` in its reserves dataflow, and a row dataflow that fills
  its fraction set, which the blend reads before the Washability table. A curve that can't be is left empty and said.
- **A plant on a table** (`builtin/plant.rs`, `Session::add_plant`, 0135) is a row dataflow and its Plant numbers, a folder a set
  density (`Plant\1.40\yield`). Its order of sums is in the formula and every number in the table; `floats_at` in `zd-script`
  is only the spread cut. A plant is known by the columns its dataflow writes (`plants_on`, `builtin/plant_made.rs`), never by a
  flag; its densities change by `table.plant_densities`, which edits the formula's lines and takes the columns off. The blend
  reads it for its yields (`schedule_blend_plant.rs`): stone, losses and fines are in them, so nothing puts those on again, and
  coal it gives no yield is in `Fed.no_yield`, on no curve and no pile. The page knows a blend was of a plant by `Plant tonnes` in
  `blend products`, not by the table having one now. Each record is then a curve of its own.
- **A name is changed by its command**, never by writing the table: `schedule.save_sort` and `schedule.save_grouping`
  follow it everywhere it's used (`GROUPING_NAMED_IN` in `schedule_names.rs`; a new column that can name a grouping goes
  there), as `schedule.save_set` and `schedule.save_name` do (`SET_NAMED_IN`, and a level's words in any filter). One in
  use is not deleted.
- **A path written out** (`schedule_path_tasks`, 0133): a line's tasks, or the whole path's, in the order the unit goes
  after them, with the dates of the last run. A run keeps a mark of each unit's path (`Reach::path_marks`) and of the
  rest of its setup (`setup_ran`) on its output, so its dates are said to be out of date by what changed, and are its own
  again after an undo. Anything new that moves a date goes in one of the two.
- **What a check keeps** (`SetupCache`, `schedule_held.rs`) is compared by identity, never by revision, which comes round
  again after an undo. Paths and sorts are checked on it without making the tasks again; anything new a check reads is
  either in `SetupParts` or compared there. `kept_as_fresh` in `tests/schedule.rs` holds every view against one made
  afresh.
- **The ground a run leaves** (`schedule_ground.rs`, 0123 SS6): a block is dug once its last task of a process that digs
  is done, and `RunBlocks` is the one place that says so (`DugSpans`; none of the processes down as digging, each
  counts). The live ground and outlines (`schedule_ground_view.rs`) go by the same, but the live ground drops as a
  block's digging starts, as the block itself is drawn being cut down. A solid's floor is taken by `whole_skin` in
  `mined_out.rs`, never by the way its triangles face alone: real floors have slivers, and each becomes a spike.
- **The table's measures take the built-in strip ratio's place** (0156) on every page, case and report of a run, where its table has any: the
  app asks for them with `useMeasures`, a case keeps its own. A new page of a run's figures shows them too.
  A new formula never makes a run old: the app asks `isOlder` (`scheduleRan.ts`), never compares a revision itself.
- **What's put on a run's output** (0153): formulas, rules, ranges, views, charts and checks go on to the next run's by `keep_put_on`
  (`builtin/schedule.rs`). Anything new a planner can put on a table goes in there too, or it's lost at the next run.
