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
