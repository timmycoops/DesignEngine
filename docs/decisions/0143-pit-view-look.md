# 0143 — How the pit reads in the view: block edges, softer light, north and scale

Date: 2026-12-30 · Status: accepted (Tim, 2026-12-30: "I like the new look, work on its speed", then "Go ahead" to building it for the app)

From the UI lift plan, workstream 3. Builds on 0097 (fewer triangles drawn), which it amends for solids.

## Why

A pit of blocks read as one grey mass: a hard sun, a dark sky, and nothing to say where one block ends and the next begins.
Tim tried a throwaway build beside the look as it was, and chose the new one.

## Decision

1. **A thin dark line where one solid ends and the next begins**, on every solid layer. Where blocks are only a few pixels across
   the lines fade out, or the whole pit would be line. A layer seen through has none.
2. **Softer light**: most of it from the sky, a warm sun from the south-west, a little back from behind.
3. **A north arrow and a scale bar** in the view's bottom right corner, tilting and turning with the view; hidden in a section. The
   bar is a round length (1, 2 or 5 times a power of ten), right at the point the view turns about.
4. **One look, no switch.** Report pictures and pictures of the pit are drawn the same way.
5. **It has to keep up with the screen on the large mine**, turning, playing a schedule and coloured.

## How it's worked out

- **Edges** (`viewport/pitLook.ts`) cost no second drawing of the mine. A solid's pixels carry a number for the solid, and
  whether the face is flat or a wall, in the picture's alpha. One pass over the finished picture darkens a pixel whose neighbour is of another.
- **Gaps.** Two blocks' tops meet to within a hair, and a pixel on the gap lets in a little of what's far behind, as a pale speck. A pixel
  with solids all round it is brought back between their colours; one between two flat tops and part of neither takes theirs.
  Never on a wall, where a thin seam a pixel high is just that.
- **One piece of a tile refreshed a frame** (`viewport/refreshOnce.ts`). three goes over every piece of the mine each frame; the pieces on
  one material have the same settings, so the first is refreshed and the rest only when it changed.
- **Fewer triangles for solids**: 0097, "Solids against each other".

## Checked

On the made-up large mine (`Large mine 2m play.zdp`, 282,049 solids, 104 M triangles in its blocks), release build, NVIDIA RTX A1000,
a view of about 2,400 by 1,400. The screen gave 56 frames a second with nothing drawn, so 56 is as fast as any view can show.

| Turning the mine | The look as it was | This look |
|---|---|---|
| Whole mine | 44 to 45 fps, 48 to 50 M triangles | 56 fps, 17 to 19 M |
| Half way in | 39 fps | 56 fps |
| Close up | 52 to 53 fps | 57 fps |

Those were on the throwaway build, whose drawing this keeps but for the last of the gap filling. This build, turning as the schedule plays
(`--colours-on`, a pictures folder named `buried`), the picture held against one with everything drawn (3.4 M pixels):

| Through the run | Drawn, against everything | Whole mine | Part way in | Close in | Pixels clearly apart, the worst view |
|---|---|---|---|---|---|
| 5 % | 25 M of 52 M | 51 fps | 56 | 56 | 442, close in: pale dots on block lines |
| 25 % | 23 M of 61 M | 55 fps | 56 | 56 | 49 |
| 50 % | 19 M of 69 M | 56 fps | 56 | 56 | 0 |
| 75 % | 19 M of 78 M | 56 fps | 56 | 56 | 0 |

With every seventh solid hidden across the whole mine the picture is the same to the pixel, and the whole mine turns at 25 to 34 fps: every
tile has a gap somewhere, so everything is drawn.

Opening it, this build and the one before turn about: 120 and 106 s against 130 and 136 s.

`--select` passes on WebGPU and on the WebGL2 fallback. Its pick at the middle of the view had been missing the surface; it now aims at
the surface's own middle.

## Known limits

- Looking steeply down close in, a few pale dots are left on the lines between blocks.
- The bar is right where the view turns about; with perspective, nearer things are bigger and farther ones smaller.
