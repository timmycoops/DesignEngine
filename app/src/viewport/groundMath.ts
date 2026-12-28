// The mined-out topography's sums on the CPU (decision 0123, SS6): what the shader lowers each node to, worked out here
// the same way for a snap, a click or a line drawn on it. Plain numbers, so it's tested on its own.

/** A run's mined-out topography as the view draws it, its origin and heights from the view's origin. */
export interface GroundData {
  origin: [number, number];
  cell: [number, number];
  cols: number;
  rows: number;
  /** Each node's starting height; NaN where the starting surface has none. */
  base: Float32Array;
  /** Where each node's drops start, one more than the nodes. */
  first: Uint32Array;
  /** Each drop's clock hour, in order at a node, and the height it takes the node to. */
  dropStart: Float32Array;
  dropZ: Float32Array;
}

/** A node's height at `now`: its last drop by then, else its starting height. */
export function nodeHeight(g: GroundData, n: number, now: number): number {
  let z = g.base[n];
  for (let k = g.first[n]; k < g.first[n + 1] && g.dropStart[k] <= now; k++) z = g.dropZ[k];
  return z;
}

/** The ground's height at a plan point at `now`, on the triangle drawn there; NaN off it. */
export function groundHeightAt(g: GroundData, now: number, x: number, y: number): number {
  const fx = (x - g.origin[0]) / g.cell[0];
  const fy = (y - g.origin[1]) / g.cell[1];
  // On the last column or row, the cell before it.
  const c = Math.min(Math.floor(fx), g.cols - 2);
  const r = Math.min(Math.floor(fy), g.rows - 2);
  if (c < 0 || r < 0 || fx > g.cols - 1 || fy > g.rows - 1) return NaN;
  const u = fx - c;
  const v = fy - r;
  const a = r * g.cols + c;
  const za = nodeHeight(g, a, now);
  const ze = nodeHeight(g, a + g.cols + 1, now);
  // Each cell's two triangles meet on its diagonal, as they're drawn.
  if (u >= v) {
    const zb = nodeHeight(g, a + 1, now);
    return za + u * (zb - za) + v * (ze - zb);
  }
  const zd = nodeHeight(g, a + g.cols, now);
  return za + v * (zd - za) + u * (ze - zd);
}

type Point = [number, number, number];

/** Where a ray first comes down on the ground at `now`, and how far along: a half cell at a time, then halved to a centimetre. */
export function rayOnGround(g: GroundData, now: number, origin: Point, direction: Point): { local: Point; distance: number } | null {
  const long = Math.hypot(...direction);
  if (!(long > 0)) return null;
  const d = direction.map((v) => v / long) as Point;
  // The part of the ray over the grid's plan extent.
  let [t0, t1] = [0, Infinity];
  const size = [g.cols - 1, g.rows - 1];
  for (let i = 0; i < 2; i++) {
    const [lo, hi] = [g.origin[i], g.origin[i] + size[i] * g.cell[i]];
    if (Math.abs(d[i]) < 1e-12) {
      if (origin[i] < lo || origin[i] > hi) return null;
      continue;
    }
    const [a, b] = [(lo - origin[i]) / d[i], (hi - origin[i]) / d[i]];
    t0 = Math.max(t0, Math.min(a, b));
    t1 = Math.min(t1, Math.max(a, b));
  }
  const at = (t: number): Point => [origin[0] + d[0] * t, origin[1] + d[1] * t, origin[2] + d[2] * t];
  // Straight down, there's one point under it.
  if (t1 === Infinity) {
    const z = groundHeightAt(g, now, origin[0], origin[1]);
    const t = (z - origin[2]) / d[2];
    return t >= 0 ? { local: [origin[0], origin[1], z], distance: t } : null;
  }
  if (!(t1 > t0)) return null;
  const above = (t: number) => {
    const p = at(t);
    return p[2] - groundHeightAt(g, now, p[0], p[1]);
  };
  const step = Math.min(...g.cell) / 2;
  let [was, height] = [t0, above(t0)];
  while (was < t1) {
    const t = Math.min(was + step, t1);
    const h = above(t);
    if (height > 0 && h <= 0) {
      let [a, b] = [was, t];
      while (b - a > 0.01) {
        const m = (a + b) / 2;
        if (above(m) > 0) a = m;
        else b = m;
      }
      return { local: at(b), distance: b };
    }
    [was, height] = [t, h];
  }
  return null;
}

/** The ground's triangles drawn every `stride` nodes, the last row and column always there: two a cell, cut along the
 * diagonal `groundHeightAt` reads, none where a corner has no height. Counter-clockwise from above. */
export function groundTriangles({ cols, rows, base }: GroundData, stride: number): Uint32Array {
  const along = (n: number) => Array.from({ length: Math.ceil((n - 1) / stride) + 1 }, (_, k) => Math.min(k * stride, n - 1));
  const [xs, ys] = [along(cols), along(rows)];
  const out = new Uint32Array(6 * (xs.length - 1) * (ys.length - 1));
  let used = 0;
  for (let r = 0; r + 1 < ys.length; r++)
    for (let c = 0; c + 1 < xs.length; c++) {
      const [a, b] = [ys[r] * cols + xs[c], ys[r] * cols + xs[c + 1]];
      const [d, e] = [ys[r + 1] * cols + xs[c], ys[r + 1] * cols + xs[c + 1]];
      if (!Number.isFinite(base[a] + base[e])) continue;
      if (Number.isFinite(base[b])) (out[used] = a), (out[used + 1] = b), (out[used + 2] = e), (used += 3);
      if (Number.isFinite(base[d])) (out[used] = a), (out[used + 1] = e), (out[used + 2] = d), (used += 3);
    }
  return out.slice(0, used);
}
