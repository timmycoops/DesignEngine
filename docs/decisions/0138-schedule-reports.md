# 0138 — Schedule reports: the same figures on the page, in Excel and in Python

Date: 2026-12-28 · Status: accepted (Tim, 2026-12-28: "Yep agree with those", to the Schedule reports plan on the Build Plan and its
five recommended answers).

Builds on 0130 (a scenario owns its parts), 0133 (what a run read is kept with it), 0135 (the blend) and 0136 (trucks).

## Why

A schedule leaves the app as numbers in a report. Today a planner copies them out by hand, adds them up again in Excel, and nobody
can tell later whether the run behind them was the current one.

## Decision

1. **A report is part of the scenario**: its name, its sections, their order and its periods. Copying a scenario copies its reports.
2. **Its figures are worked out once, in the engine.** The preview, the page, the workbook and Python all read the same ones.
3. **Ten sections**: summary, physicals by period, charts, by pit, equipment, trucks, Gantt, pit pictures, cases, and checks with what
   it ran on. One with nothing behind it is left out, and the report says so.
4. **The periods are the report's own**: months, quarters, years, months for the first year then quarters, or the scenario's reporting
   periods. A year starts in January or July.
5. **Charts always use periods of one length**, months, or a quarter beside a month looks like a jump in the mining.
6. **The workbook holds real numbers.** Totals, strip ratio, yield and weighted ash are live formulas, with Excel's own charts.
7. **Every workbook has the same sheets laid out the same way**, so another can link to it; a Tasks sheet has a row a task.
8. **Nothing is cut off quietly.** Past Excel's rows the tasks go on to a second sheet, said on the front.
9. **The page is one file that opens with no network**, and prints A3 or A4 landscape.
10. **Files go in the project's reports folder**, named for the scenario, report, date and time. None is written over or sent.
11. **A run older than its setup is said**, at the top of the report with what changed, and on the Output tab.
12. **The file version moves from 16 to 17.**

His answers: a new report has everything but the cases and the pit pictures; it's by months for the first year then quarters; years
start in July; and it's made only when he presses the button.

**Left out:** product qualities and dollars, costs, reports made after every run, and sending one anywhere.

## How it's worked out

**A row says how it's made**: added, the sum of rows, one row over another, or weighted by a row it names. The engine works those out
from the rows they name, in each period and in the total, so the workbook's formula and the figure beside it can't differ. The total of
a ratio is never an average of the periods': 2.5 BCM/t for the whole run is all the waste over all the coal.

A quality is weighted by its own process's tonnes where that's what the table weights it by. Where it isn't, its weight is a row of its
own kept behind, for the formula to name.

**Waste and coal** are what a process says it loads trucks with, else its unit, as the Cases page has it. Processes in different units
aren't added; there's no total or strip ratio then, and it says why.

**Pits** are the level called Pit, else the table's top level. One name, or more than 30, and the section is left out.

**Product** is the answer the Blend page counts: what the plant can run, else the best at its table's densities, else the most the
coal allows. A blend's period that isn't the report's is spread evenly over its days, and the report runs on until the last coal is
washed. Coal to the plant counts what came off a pile. A blend older than the run says so.

**The checks** hold the figures against each other: what was dug against the table, the periods, pits and units against what was dug,
hours worked against the hours there were, and coal to the plant against its products and rejects. Each has its two figures and how far
apart they may be, a thousandth of a unit or a part in a thousand million. One that doesn't agree is shown, never hidden.

**What changed since a run** was already kept for the path pad, which said only the first. Now each is named: the reserves, every setup
table, the parameters it reads, the paths (a unit, and how many more), and a part swapped or deleted.

## Built

- **The figures** (branch `schedule/report-figures`, RP1). A **Reports** table a scenario may have (report, section, periods, year
  starts), a row a section in the report's order. `schedule.make_part` makes it with one report, Mine plan.
  - `schedule_report` works one out, `schedule_reports` lists them and `schedule_run_state` says what changed; in Python `report` and
    `run_state`. A scenario with no Reports table gives what a new one would.
  - The Output tab says `old`, with each change named on hover.
  - The Output page and the report now read a run through the same code, so a month is the same to the last digit on both.

  Tests: a mine of two pits by hand, by month: waste, coal, strip ratio (2.5 for the run), ash weighted by tonnes (16.67 %, where an
  average of the months gives 18.08), by pit and by unit; tonnes and hours to a thousandth, ratios to a millionth. Trucks and products
  by hand too, products to 0.1 t, the solver's rounding, with a quarter's blend spread over the months and a plant that runs on past the pit. Months,
  quarters, years and mixed periods come to the same totals to a part in a thousand million. 16 changes after a run are each named, and
  four that a run doesn't hang on name nothing. No golden case: a report only adds up a run.

  The app's own trucks check now sees the Output tab go old when a table is changed, and back when it's run again.

  Timing: 280,000 tasks over 6.5 years, 22 units and 7 pits, with no trucks or blend: 0.65 s a report, 3 ms to say what changed.

  Known limits: an edited polygon or a moved solid isn't named as a change, as the run reads the table and not the solids. The Gantt,
  the pit pictures and the cases are sections a report may have, with no figures yet (RP5). There's no screen for a report until RP4.

- **The page** (branch `schedule/report-page`, RP2). One HTML file that opens offline, with no script and nothing fetched: the finish and
  the main figures, a summary by year, physicals, charts, by pit, equipment, trucks, the checks and what it ran on.
  - `Session::write_schedule_report` writes it, in Python `write_report`, as `<scenario> <report> <date> <time>.html` in the project's
    reports folder, never over another. The workflow and table reports now write through the same code, so neither do they.
  - Waste and coal are shown in thousands, the whole figure on hover. `m3` is written `m³` and its thousands `'000 m³`, as a km³ is a
    cubic kilometre.
  - Charts are always by month, with their figures in a table under them. More than six parts are drawn as one "others". A month
    whose strip ratio is over four times the run's is cut at the top and said.
  - Printed landscape on A3 or A4, a table of more than 12 periods goes in blocks of 12, and a pit, unit or group stays on one page.
  - A run older than its setup, or a check that's apart, is said in a bar at the top. A section with nothing to show yet is named
    under Left out.
  - **A dragline's waste is waste.** `no` in `truck load` says a process loads no trucks, and was read as neither coal nor waste, so a
    dragline's waste was left out of the total and the strip ratio. It now goes by its unit, as an empty one does. The Cases page's waste
    and strip ratio over the first months go by the same rule, so they change on a mine with draglines.

  Tests: every figure on the page read back and set against the report's, by sheet, row and period; the printed blocks hold every
  period once; an old run is said, and a second page in the same minute gets its own name. By hand, 480,000 BCM of prestrip and 240,000 of
  dragline over 288,000 t is 2.5, with a rehandle that isn't dug in neither.

  Timing: 280,000 tasks, 79 months: 0.67 s for the page with its figures, 0.7 MB.

  Known limits: the Gantt, the pit pictures and the cases came with RP5, below.

- **The workbook** (branch `schedule/report-workbook`, RP3). The same report as an Excel file, by `rust_xlsxwriter` 0.107:
  Summary, Charts, Physicals, Monthly, By pit, Equipment, Trucks, Tasks and Checks, always in that order. A section the report
  leaves out has no sheet; the Summary, Monthly and Tasks are always there.
  - `Session::write_schedule_workbook` writes it, in Python `write_workbook`, named and placed as the page and never over another.
  - Every sheet of periods is laid out the one way so a site's workbook can link to it: labels in row 3, dates in 4 and 5, years in
    6, and the first figure in C8.
  - A period's own figures are numbers at full precision. Sums, ratios, yields, totals, weighted qualities, years and checks are
    live formulas with the engine's figure stored beside each. A total over nothing is empty, never 0.
  - A year adds its months from the Monthly sheet, as a report's own period can run over a year's end.
  - The checks are worked out again by Excel from the sheets they're of, with one more a process: the tasks listed against what was dug.
  - Tasks is a table Excel knows by name, a row a task. Past 1,048,576 rows it goes on to Tasks 2, and the Summary says so.
  - Charts are Excel's own, stacked columns off the Monthly sheet, in the page's colours.
  - A run older than its setup says so on every sheet.

  Tests: every figure read back from the file and set against the report's to the last digit, by five kinds of period and on mines with
  trucks and with products; every formula worked out again by a reader in the tests, to a part in a thousand million. The mine by hand:
  720,000 BCM over 288,000 t is 2.5, its ash 16.666667 %. A sheet made short in a test fills, goes on to the next, and the checks add both.
  Recalculated in Excel itself, three workbooks' 3,794 formulas all came to what was stored.

  Timing: 280,000 tasks, 79 months: 4.6 s to write, 18.7 MB; Excel opens it in 1.9 s.

  Known limits: the cases, the Gantt and the pit pictures came with RP5, below.

- **The Report sheet** (branch `schedule/report-sheet`, RP4). Reporting has a third sheet, Report, beside Periods and Fields.
  - Down its side: the scenario's reports, the picked one's name, its sections ticked and put in order, and the files made of it, each
    opened with a click. A section that's left out says why. One not ticked stays listed where it would go.
  - On its ribbon: New, Copy and Remove a report; make the Page, Excel or Both; preview the page or the workbook; its periods and year.
  - **The preview is the file.** The page's is the page itself. The workbook's is kept by the same calls that write the file, the first
    60 rows of each sheet, with a cell's formula shown when it's clicked. Excel draws its charts, so the preview only names them.
  - The Reports table is made by the first change, in the same undo. Until then the sheet shows the report a scenario starts with.
  - Making one needs a run and a saved project. It opens what it made, and the app isn't held up while it works.
  - A run older than its setup says so above the preview, with Run it again beside it.
  - Saving a project for the first time, or to another file, used to put the app back on its Design side. It now stays where it was.

  Tests: every cell of the workbook's preview against the file it writes, a formula as written and a figure to the last digit, and nothing
  of those rows missing; the page's preview against its file; the files listed newest first. The sheet driven in the built app
  (`--reports <folder>`): sections, order, periods, new, copied, renamed and removed reports, two quick changes, files made and never
  written over, an old run and run again, and all of it undone.

  Timing: 280,000 tasks: 0.45 s for the page's preview and 0.7 s for the workbook's.

  Known limits: the order is the page's only, as a workbook's sheets keep theirs so links to them hold.

- **Cases, the Gantt and pit pictures** (branch `schedule/report-cases-gantt-pictures`, RP5), on the page and in the workbook.
  - **The Gantt**: a bar is a unit's stay in one strip before it moves to another, in its pit's colour. Past 2,000 bars it's drawn by the
    level above and says so; with no level above, it's left out and says why. The workbook has a row a bar, with its dates, hours and
    what it dug, and the days of each month it's there as live formulas.
  - **Cases**: the scenario as it is, then each case, with its finish, waste, coal, strip ratio, product, worth and what it changes. They're
    the Cases page's own figures, over the same first months, and nothing is run for them. Cases older than the setup say so.
  - **Pit pictures**: at most five dates, evenly apart at the end of a month, quarter or more, then the finish. The engine picks the dates
    and the app takes the pictures, as only it draws the pit; Python's page and workbook leave them out and say so.
  - They show the solids on show, on white, in the Mining look, with the mined-out ground where there's a starting surface. With none,
    the pit once it's all dug would be a blank picture, so its blocks are left in, pale, and the key says why.
  - They're taken with the whole pit in, or from the view on Play (Use Play's view). That's kept with the report in words a planner can
    read: `looking 329, 34 down, at 512340 E 7451200 N 85 RL, 900 m high`, in a new `view` column of the Reports table. The file version
    stays at 17: a report with no `view` has the whole pit in.
  - A report now reads its table's calculated fields from the setup's cache. On the large mine they were worked out again at every look.

  Tests: a mine by hand, its bars to a millionth of an hour, its pictures' dates and blocks dug, and its cases against the Cases page's;
  all read back off the page and the workbook. The view's words and the whole pit's frame by hand, to a millionth. In the built app
  (`--report-pictures <project>`): in plan, the solids are drawn within two pixels of where their eastings and northings say; the view, the
  play and the canvas are left as they were; and with a starting surface every picture has its ground.

  Timing: a picture is 15 ms on 526 solids and 46 ms on the large mine's 140,220. 280,000 tasks: 0.49 s for the page's preview, 0.70 s for the
  workbook's. The large mine's page, over 123 years, went from 2.3 s to 0.8 s. Ticking Pit pictures there takes 3.9 s, about 1.5 s of
  it the dates, the pictures and the page, and the rest the edit and drawing it.

  Known limits: a case's own pit isn't pictured, only the scenario's.

- **Tidied from the first sample** (branch `schedule/report-tidy`), a life of mine made with the app and looked at whole.
  - **By pit goes by the name of its level.** A table with no level called Pit is by its top one, so its section is headed `By strip`, on the
    page, on the Report sheet and as the workbook sheet's title, and its check says `every strip added up`. The Reports table's word and the
    workbook sheet's name stay `By pit`, so rows already written and links from other workbooks hold.
  - **The ground in a picture is plain**: pale, and sand where it's mined out, which the key says. Its RL colours drowned the units' out. The
    view keeps them.
  - **No strings in a picture.** Whatever strings were on show were drawn with the pit, and a see-through solid put them back when hidden.
    The marks beside the sample's pit were its block polygons, and the edge of an RL band on nearly flat ground.
  - **Wide tables fit the page.** The page is up to 1,480 pixels wide and a table no wider than it unless its figures are; where they are, the
    total stays in sight as the periods scroll. The sample's twelve months and two quarters, and its cases, fit from a window of 1,280
    pixels. Print is as it was.

  Tests: a table of strips and one of pits, each named for its level throughout; every table on every page no wider than it. In the built
  app: the same picture, pixel for pixel, with strings on show and off, with solids seen through or not; no RL colour in the ground.
