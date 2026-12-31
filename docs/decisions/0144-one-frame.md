# 0144 — One frame on all three sides

Date: 2026-12-31 · Status: accepted (Tim, 2026-12-31: "start on the one frame for all three sides")

From the UI lift plan, workstream 5. Amends 0108 (the top row), 0121 (a table's ribbon) and 0131 and 0132 (Schedule's ribbon): the
tall buttons there, an icon over its words, give way to words in one row.

## Why

Each side had a top of its own. At 1,600 px wide Design took 68 px before the work began, Schedule 142 and Tables 206, and Run
was in a different place on each. A planner going between the three had to find everything again.

## Decision

1. **Two bars on every side, 40 px each.** The first: the project, Save, Undo, Redo, the side switch, the side's groups, how things
   stand and Run, and Find a command. The second: one row of the group's tools, words beside their icons.
2. **Groups along the first bar.** Design's are Strings, Walls, Surfaces, Solids and Geology. A table's are Home, Set up, Analyse and
   Share.
3. **Run in one place**, the gold button at the first bar's right. Beside it, whether what's open is up to date.
4. **A row never wraps, scrolls or cuts a tool off.** From the first group with no room, the rest fold into More, each under its name.
5. **What a run said is in the foot**, cut to a line; a click opens the whole of it. An error of the app's comes first.
6. **A name is said once.** With one table open there's no strip of tabs over it; a second table, or two side by side, brings it.
7. **A side in a window of its own**, or a table docked on Design, has the same two bars where it stands.

## How it's worked out

`workspace/Frame.tsx` holds the parts; the ribbon draws the bars and what's in front on a side puts its own parts into them
(`FrameTop`), so its state stays with it. The groups and buttons (`panels/TableRibbon.tsx`) are the ones Tables and Schedule already
shared. A group in More stays where it is in the page, so a page's own groups fold like any other (`frameFit.ts` works out how many
fit).

## Built

- **Tables**, the shared parts, and Design's bars at the frame's height. A table's numbers start 81 px down, from 206; Design's view
  81, from 68. `--ready` walks a table's four groups at 1,600 and 1,280 px: nothing cut off, what doesn't fit in More.
- Found on the way and fixed: a table asked for from Design before the Tables side had been shown opened the list of tables
  instead. The Tables tab said it was in front as it was made; what the tabs say now waits until their layout is read.
  A sheet opened then was lost too, the looks kept with the project read over it; what was asked while they're read now stays.

## Known limits

- Schedule has its buttons in one row, but its tabs are still a line of their own and its Run is on that row. It's next.
