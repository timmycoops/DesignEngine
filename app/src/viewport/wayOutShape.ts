// The shape of the trucks' way out (decision 0142), apart from the view so it's tested on its own: a flat strip a road wide
// for each stretch, a round at each stop so the corners join, white under it so it shows over any colour, and a red mark
// where there's no way out.

/** A schedule's way out at a moment, in the project's coordinates. */
export interface WayOut {
  /** Where each block being dug is, and whether there's a way out of there. */
  digging: [[number, number, number], boolean][];
  legs: [[number, number, number], [number, number, number]][];
}

/** A road's width (m), and what's drawn of it where the blocks are shorter: a share of the shortest stretch. */
export const ROAD_M = 26;
const SHARE = 0.4;
/** How far over the floor it's drawn (m). */
const LIFT = 0.5;
export const WAY_COLOUR = 0x1f6fc4;
export const NO_WAY_COLOUR = 0xd3281c;
/** White either side of it (a share of its width). */
const EDGE = 0.12;
/** Past this many stretches, rounds have fewer corners and no line is drawn along it: there'd be nothing else to see. */
export const MANY = 300;

const linear = (hex: number) => [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255].map((v) => ((v / 255 + 0.055) / 1.055) ** 2.4);
const [WHITE, BLUE, RED] = [[1, 1, 1], linear(WAY_COLOUR), linear(NO_WAY_COLOUR)];

export interface WayShape {
  /** Triangles in the view's coordinates, each corner with its colour (linear); the first `edge` are the white under it. */
  positions: Float32Array;
  colours: Float32Array;
  edge: number;
  /** Line ends, for from far out where a road is under a pixel. */
  lines: Float32Array;
  lineColours: Float32Array;
  wide: number;
}

export function ribbonsOf(way: WayOut, origin: readonly number[]): WayShape {
  const [ox, oy, oz] = [origin[0], origin[1], origin[2] - LIFT];
  let shortest = Infinity;
  for (const [a, b] of way.legs) {
    const long = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (long > 0) shortest = Math.min(shortest, long);
  }
  const wide = Math.min(ROAD_M, SHARE * shortest);
  const many = way.legs.length > MANY;
  const corners = many ? 8 : 24;
  const turn = Array.from({ length: corners + 1 }, (_, k) => [Math.cos((2 * Math.PI * k) / corners), Math.sin((2 * Math.PI * k) / corners)]);

  // A stop several stretches share gets one round, larger where it's being dug.
  const stops = new Map<string, [readonly number[], number]>();
  for (const [p, on] of way.digging) if (on) stops.set(p.join(), [p, 0.8 * wide]);
  for (const leg of way.legs)
    for (const p of leg) {
      const key = p.join();
      if (!stops.has(key)) stops.set(key, [p, wide / 2]);
    }
  const none = way.digging.filter((d) => !d[1]);

  const itself = stops.size * corners + 2 * way.legs.length;
  const positions = new Float32Array(9 * (2 * itself + 2 * none.length * corners));
  const colours = new Float32Array(positions.length);
  let at = 0;
  const corner = (colour: readonly number[], x: number, y: number, z: number) => {
    positions[at] = x;
    positions[at + 1] = y;
    positions[at + 2] = z;
    colours[at] = colour[0];
    colours[at + 1] = colour[1];
    colours[at + 2] = colour[2];
    at += 3;
  };
  const round = (colour: readonly number[], p: readonly number[], r: number) => {
    const [x, y, z] = [p[0] - ox, p[1] - oy, p[2] - oz];
    for (let k = 0; k < corners; k++) {
      corner(colour, x, y, z);
      corner(colour, x + r * turn[k][0], y + r * turn[k][1], z);
      corner(colour, x + r * turn[k + 1][0], y + r * turn[k + 1][1], z);
    }
  };
  const draw = (colour: readonly number[], more: number) => {
    for (const [p, r] of stops.values()) round(colour, p, r + more);
    for (const [a, b] of way.legs) {
      const long = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const half = wide / 2 + more;
      const [x, y] = [(-(b[1] - a[1]) / long) * half, ((b[0] - a[0]) / long) * half];
      const side = (p: readonly number[], s: number) => corner(colour, p[0] - ox + s * x, p[1] - oy + s * y, p[2] - oz);
      side(a, 1);
      side(a, -1);
      side(b, 1);
      side(b, 1);
      side(a, -1);
      side(b, -1);
    }
  };
  draw(WHITE, EDGE * wide);
  draw(BLUE, 0);
  const lines: number[] = [];
  const lineColours: number[] = [];
  const segment = (colour: readonly number[], a: readonly number[], b: readonly number[]) => {
    for (const p of [a, b]) lines.push(p[0] - ox, p[1] - oy, p[2] - oz);
    lineColours.push(...colour, ...colour);
  };
  if (!many) for (const [a, b] of way.legs) segment(BLUE, a, b);
  none.forEach(([p], k) => {
    const r = 1.2 * wide;
    round(WHITE, p, r + EDGE * wide);
    round(RED, p, r);
    // A cross in lines, for from far out.
    if (k >= MANY) return;
    segment(RED, [p[0] - r, p[1] - r, p[2]], [p[0] + r, p[1] + r, p[2]]);
    segment(RED, [p[0] - r, p[1] + r, p[2]], [p[0] + r, p[1] - r, p[2]]);
  });
  return { positions, colours, edge: itself, lines: Float32Array.from(lines), lineColours: Float32Array.from(lineColours), wide };
}
