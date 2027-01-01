# 0154 — Reporting periods are ticked, each a list of its own

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Let's just have a tick box for each reporting period and if it's selected on it
will be run", then "Build it" on the page as drawn)

From the UI lift plan's "Pages, worst first" (0149). It takes the place of 0130's one list of periods that got coarser as it went, and of
0125's default horizon.

## Why

The periods were a table of rows to type: a kind of period, its length and where it stops, each running on from the one before. Shifts for
six months then days to two years then months is a schedule's horizon, not how anyone reads a run, and months, quarters and years were
listed beside it whether they were wanted or not.

## Decision

1. **A tick for each:** shift, day, week, month, quarter, year. What's ticked is what Output, Play and a report offer. One at least stays
   ticked.
2. **Each is a list of its own,** cut from the run's start. A run reported by day and by month has its first six months both ways.
3. **Shifts, days and weeks may stop early,** after a time or at a date; months, quarters and years run the whole run. Where a list stops
   its last period is whole, and what's done after it is in none of them. Play goes by month past that date, and says so.
4. **The usual is day for the first six months, month and year:** what a new scenario has, and what one with no table reads.
5. **Ticking one doesn't run the schedule again.** It's a cut of the run that's there. The page says how many of each the run makes,
   ticked or not.
6. **A report** is by months, quarters, years or months then quarters as before, or by shifts, days or weeks where the scenario is, then by
   month to the end, so its totals are still the whole run's.
7. **The blender goes by months for five years, then years,** its own words (`months then years`) and no longer the scenario's list: a tick
   for how a run is read doesn't change what's blended.

## How it's worked out

`grain_edges` in `periods.rs` cuts one row's periods. The `periods` table keeps its columns, a row a period ticked; a month's `to` is passed
over and a period twice is refused. A run's results always carry months, quarters and years, `ticked` or not, as pages' own sums go by
month. The Reporting period colour goes by the finest of those three that's ticked, and by the next coarser where more than 60 would be
on show, which it says.

File version 32. An older project's rows are read as they stand, each now over the whole run, and it says so as it opens: quarters aren't
among the old rows, so they need a tick to come back. `reporting` in an older call reads as months, and in an older blend as months then
years. A blend or case kept from before says it's out of date once where its scenario had periods of its own.

## Limits

- A day or a week may be several at a time (`length` in the table), which the page shows and doesn't set.
- Shifts change at 6 am, as before.
