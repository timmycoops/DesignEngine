# 0125 — The scheduler's horizon widens (amends 0100): one schedule runs from shifts and days in its first year or two to months and years after; the run is kept at the task and cut into any periods when reported

Date: 2026-12-11 · Status: accepted (Tim, 2026-12-11: "Yes, record it", to widening the scheduler's scope to a near-term
horizon at day and shift grain, recorded as a change to 0100)

## Why

0100 put the scheduler at the medium to long term (months to years) and left short-term operational scheduling in
Spry. Talking through how a run's results are stored for reporting (the Schedule side plan, 0123, SS6 spike), Tim
asked what happens with daily and short-interval reporting, then:

> A long term plan wont have days but if we build a schedule chances are people will use it for the 1-2 years of a
> schedule also which would be day/Shift type timeframes on top of the months

A planner who has built a life-of-mine schedule will use its first year or two for budget and near-term planning, by
day and by shift, beside the months and years. Keeping that out would push them back to a second tool for the same
blocks.

## Decision

1. **One schedule covers the whole horizon.** Its first year or two can be read by shift and by day, the rest by month,
   quarter and year. It is the same schedule, not a separate short-term product. Detailed haul networks, dumps,
   dispatch and drill and blast design stay out, as 0100 and CLAUDE.md say. (Dumps and worked-out hauls came in with
   0139.)
2. **The run is kept at the task, never split into periods.** Each task keeps its exact start and finish, as calendar
   dates and as its unit's operating hours (the event log's operating start and finish, 0123 SS4). A report cuts tasks
   at its period edges when it runs. Quantities that add up (tonnes, BCM, hours) are shared by the operating hours in
   each period, so dated downtime takes its share and the pieces add back to the task exactly. Qualities keep the
   block's value and are weighted by the tonnes in each period. Balances at a period's end (a stockpile, an inventory)
   are worked out by running through the tasks to that date. A new set of periods needs no new run, and rows don't
   multiply with finer periods. This holds 0100's point 4 (periods of any length cut from the record) at shift grain.
3. **Reporting periods can coarsen through the horizon.** One set of periods may change grain with time: for example
   by shift for the first three months, by day to the end of year one, by week to year two, then months, quarters and
   years, as Spry's Reporting Periods allow. Two years of shifts is about 1,460 periods.
4. **Numbers worth reading at shift grain need more from the schedule than from its storage.** A later stage of the
   scheduler, once the block-level schedule is solid, adds:
   - **shift calendars**: shift edges (6 am and 6 pm, not midnight), rosters and crib breaks;
   - **dated downtime in the near term**: shutdowns and services as dated events rather than an availability spread
     evenly, which stays right further out;
   - **smaller pieces in the near term**: blocks in the first year or two split finer (by flitch or along the strip),
     later years kept at block level, so coal and waste change shift by shift rather than a flat rate a block;
   - **rates by shift**, where night shift works at a lower utilisation.

## Built

Nothing yet: this records the scope. CLAUDE.md's scope lines change with it.

## Still to plan

- **One output table per schedule**, in place of today's event log, By leaf and period tables, which store dates, units
  and nodes as words and are read back into numbers to play (12 MB for 140,220 tasks on the large mine). Proposed
  11 December: a row a block and process (a second only where a unit leaves and comes back), its node, process, unit,
  start and finish (dates and hours), quantity done and the reporting fields mapped from the scheduled table, stored as
  numbers; periods, By leaf, the units that touched a block and the reason a task waited worked out from it. Not yet
  agreed: it needs its own plan.
- The near-term stage in point 4, and how 0101/0102's pieces (whose solids as pieces are not agreed) carry it.
