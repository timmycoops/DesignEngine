# 0147 — A start page, and calendars and downtime as plain grids

Date: 2026-12-31 · Status: accepted (Tim, 2026-12-31: "start on the next workstream once it's merged")

From the UI lift plan, workstream 7, first of two parts. The second is Properties only when something's picked.

## Why

The app opened on an empty view with nothing to start from: a project already worked on was found again through Windows' own file box.
And a downtime table on the Tables side opened with a reserves table's buttons, such as Dataflow and Select its solids, and the list
said it wasn't ready for a schedule, though a schedule is just what reads it.

## Decision

1. **The app opens on a start page** when it has no project: the projects opened or saved on this machine, the last one first and
   ready for Enter, with its folder, when, and its size. New, Open and an older folder are beside them.
2. **A project that isn't where it was stays on the list, said to be not found**, until it's taken off. Taking one off leaves the
   project as it is.
3. **The list is the machine's**, by path, twelve at most, never in a project. The project menu's Open recent reads the same one.
4. **A calendars or downtime table opens as its rows**, in the grids the Schedule side edits them in, with buttons for rows only, and
   says which scenarios read it. All table tools opens the full page, and Rows only comes back.
5. **The Tables list calls them Calendars and Downtime** in its Schedule column, in place of what they'd need to be dug from.

## How it's worked out

`workspace/recents.ts` keeps the list. The first time, it's made from the projects a side or a Design group is already remembered
for, so it isn't empty on a machine that has used the app; those have no time, and one of them that's gone isn't listed. The page is
drawn over the app, which is made behind it and takes no keys or clicks until then, so the view is ready as a project opens.

The engine says which tables are plain (`plain_table`): one a schedule reads as its calendars or downtime, or one no schedule reads
whose columns are theirs. A table of solids, one with calculated rows, or one a schedule digs from or tips to is never plain. The
grids moved out of `SchedulePanel.tsx` into `SetupGrid.tsx` and `Calendars.tsx`, so both sides edit through the same code and command
(`table.set_rows`, an undo an edit).

`--first-minute <project.zdp>` drives it all: the page, one gone, one opened, both tables edited and undone, and Open recent.

## Known limits

- All table tools is remembered only while the table is open.
- Processes, rates and the other settings tables still open on Tables as any table does.
