/**
 * Where a report's pictures of the pit are taken from (decision 0138, RP5), in words its table holds and a planner can read or
 * change: `looking 329, 34 down, at 512340 E 7451200 N 85 RL, 900 m high`, or `plan, at …`. On the mine's grid, so it holds as
 * the view's own origin moves, and by the metres it's high, so whatever the view's field of view. Bearings are degrees from
 * north, clockwise.
 */
export interface PictureView {
  plan: boolean;
  bearing: number;
  /** Degrees below level. */
  down: number;
  /** The middle of the picture: easting, northing and RL. */
  at: [number, number, number];
  /** Metres from its top to its bottom, square to the look, at its middle. */
  high: number;
}

/** A picture's size, and how much wider than high that is. */
export const PICTURE = { width: 1600, height: 900 } as const;
export const ACROSS = PICTURE.width / PICTURE.height;

const round = (v: number, places = 0) => Number(v.toFixed(places));
const DEGREES = 180 / Math.PI;

export function viewWords(v: PictureView): string {
  const [e, n, rl] = v.at.map((x) => round(x, 1));
  return `${v.plan ? 'plan' : `looking ${round(v.bearing, 1) % 360}, ${round(v.down, 1)} down`}, at ${e} E ${n} N ${rl} RL, ${round(v.high, 1)} m high`;
}

const NUMBER = '(-?\\d+(?:\\.\\d+)?)';
const WORDS = new RegExp(`^(?:plan|looking ${NUMBER},? ${NUMBER} down),? at ${NUMBER} E,? ${NUMBER} N,? ${NUMBER} RL,? ${NUMBER} m high$`, 'i');

/** Those words read back; null for any others. */
export function readView(words: string): PictureView | null {
  const m = WORDS.exec(words.trim().replace(/\s+/g, ' '));
  if (!m) return null;
  const [bearing, down, e, n, rl, high] = m.slice(1).map(Number);
  const plan = m[1] === undefined;
  if (!(high > 0) || (!plan && (down < -90 || down > 90))) return null;
  return { plan, bearing: plan ? 0 : bearing, down: plan ? 90 : down, at: [e, n, rl], high };
}

/** From the picture's middle toward the camera, a metre long: x east, y north, z up. */
export function towards(v: Pick<PictureView, 'bearing' | 'down'>): [number, number, number] {
  const [b, d] = [v.bearing / DEGREES, v.down / DEGREES];
  return [-Math.sin(b) * Math.cos(d), -Math.cos(b) * Math.cos(d), Math.sin(d)];
}

/** The view a camera has, `offset` from its middle to it and `high` metres high in a window `across` times as wide: a picture
 * with all of it in. */
export function viewOf(plan: boolean, at: [number, number, number], offset: readonly number[], high: number, across: number): PictureView {
  const [x, y, z] = offset;
  const far = Math.hypot(x, y, z) || 1;
  const bearing = (Math.atan2(-x, -y) * DEGREES + 360) % 360;
  return { plan, bearing: plan ? 0 : bearing, down: plan ? 90 : Math.asin(Math.max(-1, Math.min(1, z / far))) * DEGREES, at, high: high * Math.max(1, across / ACROSS) };
}

/** All of a box in, looking the way the view does when it opens on a project. */
export function wholeView(min: readonly number[], max: readonly number[]): PictureView {
  const way = viewOf(false, [0, 0, 0], [0.45, -0.75, 0.6], 1, 1);
  const [b, d] = [way.bearing / DEGREES, way.down / DEGREES];
  const right = [Math.cos(b), -Math.sin(b), 0];
  const up = [Math.sin(b) * Math.sin(d), Math.cos(b) * Math.sin(d), Math.cos(d)];
  const half = max.map((m, k) => (m - min[k]) / 2);
  const reach = (axis: number[]) => 2 * axis.reduce((sum, a, k) => sum + Math.abs(a) * half[k], 0);
  return { ...way, at: max.map((m, k) => (m + min[k]) / 2) as [number, number, number], high: Math.max(reach(up), reach(right) / ACROSS, 1) * 1.05 };
}
