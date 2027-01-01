# 0156 — A measure is written once

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Yep agree with that, start on the formulas", the plan; "start TC6 once it's merged")

From the Build Plan's "Table calculations plan", workstream TC6, after any number by formula (0155).

## Why

The strip ratio was worked out in five places: the table's own formula, the Output page, Play, the cases and the report. Each
but the first had waste over coal built in, so a planner who counts rehandle in it got one number on the table and another on every
other page. Tim: "Strip ratio should be whichever fields you decide". A margin written on the table couldn't be seen by month or by case at all.

## Decision

1. **A measure is a formula on a table, ticked as one.** It's the same formula as any other (0150 to 0152), with a name and a unit the
   planner gives it. Any table may have them: a table of trucks has tonnes an hour as a table of blocks has waste over coal.
2. **It's worked on the totals, never averaged:** a strip's, a month's, a case's first twelve months, the whole run's. So it's a number,
   and how it adds up isn't asked.
3. **Every page reads the table's own.** Output, Play, Cases, Compare, the report and its workbook show the measures of the table the
   scenario schedules, each on what the run dug in the period.
4. **Where a table has measures, they take the built-in strip ratio's place.** A table with none still shows it, as before. The app
   never looks at a measure's name to decide.
5. **The app never says a measure is better or worse.** A case says how much higher or lower it is, and the levers are ranked by how far
   they move it.
6. **A new measure never makes a run old.** Nothing the run read has changed, so no page says Out of date for it, or for the
   parameter tables its formula is tied to.
7. **A chart may go along the periods a run dug the rows in,** month, quarter or year, with any field or measure.

## How it's worked out

`CalculatedColumn.measure` in `zd-core`. `table_measures.rs` in `zd-commands` splits the table's rows by what the run dug in each period, as
results by period does (0153), and works each measure on a period's parts together. `on_a_run` is the one way in: the pages
(`schedule_measures`), the cases and the report all call it. A chart along periods (`TableChart.period`) reads the same split. The
cases keep each measure by month in their own tables, so Compare has them without running again. File version 34.

**In the app**, Measures on a table's Analyse group opens a sheet: a row a measure, its formula, unit and the whole table's figure, and Add a
measure. The formula editor there is the table's own, and its Show how works on the whole table. On the grid, a formula has an A measure
tick. Output asks for the measures after the run is on the page, so a large mine doesn't wait on them.

## Built

- **Tests**, worked by hand (`crates/zd-commands/tests/measures.rs`, to a part in a million million; a kept case to 1e-6): two pits with 720,000 BCM over 288,000 t give 2.5, where an average of
  the two blocks says 3.125, and 2.75 with rehandle written in. By month and by week, on a case's first twelve months, in the report and its workbook, and a
  chart stacked by pit. Tonnes an hour on a table of trucks. Words, and a measure that adds up, refused, and one that reads a field
  with no rule says which. A new measure leaves a run current, where a changed rate doesn't.
- **In the app** (`--formulas`): on the demo's 1,436 rows, waste over coal written on the Measures sheet gives 7.56 for the whole table, and every strip its own; a bar a
  month for 32 months, each the run's own waste over coal to a part in a million; the same on Output and Play, with the run still up to date; and a case
  judged by it. The Schedule, Cases, Reports and chart checks pass, but the chart check's two clipboard steps, as before (0121).
- **Timings**: 140,220 rows and two measures, one reading other formulas (release): 1.3 s by month over 96 months, the same by day. The Output page itself
  takes 0.35 s and is on show before them.

## Known limits

- Changing a measure's formula after a run makes the run read as out of date, as changing any formula does. Adding one doesn't.
- Cases run before a measure was added say they're older than it, and have it once run again.
- The report's sentence and the Output page's still say waste and coal by what the processes dig; only the ratio is the table's.
- A measure has no target of its own. Judging one against a limit is a check on the table (0113).
- A chart along a run's months isn't saved into the library: the scenario it reads isn't there.
