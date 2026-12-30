// When a piece of a tile can show while a schedule plays (decision 0097): from the first start of any of its solids or one
// touching them, until the last of its solids is dug. Outside that the card would work through triangles nobody sees.

/** Farther apart than this (m) and digging one solid opens no face of the other: over the 2 cm the engine leaves faces out at. */
export const TOUCH = 0.05;

/** x0, x1, y0, y1, z0, z1 of a solid. */
export type Box = readonly [number, number, number, number, number, number];

/** Each solid's first start, or that of any solid whose box touches its own, whichever is sooner; Infinity for none. `starts`
 * has -1 for a solid the run doesn't reach. */
export function openFrom(boxes: readonly Box[], starts: ArrayLike<number>): Float32Array {
  const start = (k: number) => (starts[k] >= 0 ? starts[k] : Infinity);
  const from = Float32Array.from(boxes, (_, k) => start(k));
  // Swept along x: each solid against those that began before it and haven't ended.
  const order = boxes.map((_, k) => k).filter((k) => boxes[k][0] <= boxes[k][1]).sort((a, b) => boxes[a][0] - boxes[b][0]);
  let open: number[] = [];
  for (const k of order) {
    const [x0, , y0, y1, z0, z1] = boxes[k];
    let kept = 0;
    for (const j of open) {
      const b = boxes[j];
      if (b[1] + TOUCH < x0) continue;
      open[kept++] = j;
      if (b[2] > y1 + TOUCH || b[3] + TOUCH < y0 || b[4] > z1 + TOUCH || b[5] + TOUCH < z0) continue;
      const [a, c] = [start(j), start(k)];
      if (a < from[k]) from[k] = a;
      if (c < from[j]) from[j] = c;
    }
    open.length = kept;
    open.push(k);
  }
  return from;
}

/** A piece's solids: the soonest one opens, and the latest start and finish of their last digging, Infinity if one is never dug. */
export interface PieceSpan {
  opens: number;
  lastStart: number;
  lastFinish: number;
}

export function pieceSpan(solids: Iterable<number>, from: ArrayLike<number>, lastStart: ArrayLike<number>, lastFinish: ArrayLike<number>): PieceSpan {
  const span: PieceSpan = { opens: Infinity, lastStart: -Infinity, lastFinish: -Infinity };
  for (const k of solids) {
    span.opens = Math.min(span.opens, from[k]);
    span.lastStart = Math.max(span.lastStart, lastStart[k]);
    span.lastFinish = Math.max(span.lastFinish, lastFinish[k]);
  }
  return span;
}

/** Whether every solid of a piece is dug and its floor's glow faded at `now`, as the shader has it. */
export const pieceGone = (span: PieceSpan, now: number, minSpan: number, glow: number): boolean =>
  span.lastFinish > -Infinity && now >= Math.max(span.lastFinish, span.lastStart + minSpan) + glow;
