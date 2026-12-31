# 0146 — Shared cards, charts and key figures, a page's boxes one deep

Date: 2026-12-31 · Status: accepted (Tim, 2026-12-31: "start on the shared cards and charts once it's merged")

From the UI lift plan, workstream 4, second of two parts. The first is 0145.

## Why

The kit had buttons, boxes and panels but no card, chart or key figure, so each page made its own. Fourteen files spelt out the
same axes, with a little different room and a different number of lines in each. Schedule's pages sat in a box, their cards in that
box, and a table or list in a box again. Costs kept its tables to a width of their own, which left the right of the page empty.

## Decision

1. **One card**, the kit's `Card`: what it is and a few quieter words over a line, its buttons at the right, then the part.
2. **One page head**, `PageHead`, and **one key figure**, `Figure`: the number at 18 px, what it is beside it or below.
3. **Charts are made of the same parts**: names, dates or a measure along the foot, amounts up the side with a light line at each,
   and one kind of tip. A chart says only what it shows.
4. **A page's boxes are one deep.** The page has no box round it, a card sits on the page, and a column beside the page is told by a
   line, not a box. A list of things to pick from may still have a box an item, in a card or out of one.
5. **A table fills its card**, and two short cards sit side by side where the page has room.

## How it's worked out

`design-system/chartParts.ts` holds the axes, the room and the tip, with no screen, so sums that make a chart (`analyse.ts`) and their
tests can read them. `design-system/chart.ts` draws (`useChart`, `inkAt`), and isn't in the kit's index, so the app still opens
without ECharts. `tests/look.test.mjs` fails a page that starts a chart, writes an axis's look, draws a card, or sets a head or a key
figure itself. The app's own checks list any card inside another box in what they picture (`bench/lookScan.ts`).

## Known limits

- The forms that open under a button (+ From solids, + Plant and the like) and the notices keep their own thin boxes: they're not cards.
- The report's page and its charts are drawn for paper and aren't touched here.
