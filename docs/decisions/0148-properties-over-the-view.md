# 0148 — Properties over the view, while something's picked

Date: 2026-12-31 · Status: accepted (Tim, 2026-12-31: "yes, build the Properties card as drawn")

From the UI lift plan, workstream 7, the second of two parts (0147 was the first). Drawn first as a clickable prototype.

## Why

Properties held 400 px at the side of the pit all day, mostly to say that nothing was picked. What a planner picks a block to see, its
volume, was under its id, its extents and how it's drawn.

## Decision

1. **Nothing picked, there's no Properties**, and the view has the width.
2. **Something picked, it's a card over the top right of the view.** The view doesn't move or change size. The card stops above the scale
   bar and north arrow, and scrolls in itself.
3. **The volume comes first**, with the ROM tonnes for coal its table has them for. Then the layer, table, material, RL and checks in a
   line. Where it is, its look, its attributes, and its mesh and history are folded, and stay as they were left from pick to pick.
4. **Several picked** give their volume in all, how many there are, and each by name with its own volume. A click on a name picks that one.
5. **Fold** leaves a tag with the pick's name, until it's clicked. **A tool opening folds it too**, as the tool works on what's picked; the
   tag opens it over the view, and it's back when the tool closes.
6. **Dock** keeps it at the side as before, with nothing picked too, until **Undock**. A tool takes its place there and gives it back.
   Docked or not is the machine's, not the project's.
7. **A saved layout opens once with Properties closed**, so everyone starts on the card.

## How it's worked out

`workspace/propertiesCard.ts` says what the view shows (`cardShown`), and the workspace tells it whether Properties is at the side and a
tool is open. `PropertiesCard.tsx` draws the card and tag; the card, the docked panel and the Schedule side's shown-only one are all
`PickedProperties`. Show in Properties and Find a command open the card when Properties isn't docked.

ROM tonnes come from `solid_table`: the leaf's `ROM\Coal\tonnes` at the table's last run, and only for the one coal solid on that leaf.
Where two coal solids share a leaf neither has its own tonnes, so none are shown. `solid_volumes` adds up what's picked off the project as
it stands, so the app carries on.

A tool opened in place of another now goes in before the first one closes, so the view isn't resized twice.

`--properties <project.zdp>` drives it all and times one and everything picked.

## Known limits

- The card can cover part of the pit. Fold it, dock it or turn the view.
- The Schedule side shows the same parts in the same order, folded as they are on Design.
- ROM tonnes are the last run's, so they're as old as the table is.
