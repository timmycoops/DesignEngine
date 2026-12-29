// The motion of a played schedule (decision 0123, SS2), in plain numbers the shader also works by: a task shown at least
// half a second at any speed, its share dug eased in and out, and the block each unit is shown digging, for its pin.
// Kept apart from the shader so it's tested on its own.

/** Seconds on screen a task takes at least, at any speed (decision 0123, point 3). */
export const MIN_SECONDS = 0.5;
/** Seconds a dug block's floor glows. */
export const GLOW_SECONDS = 1.5;

/** A task's shown finish: at least `minSpan` hours after its start. */
export function shownFinish(start: number, finish: number, minSpan: number): number {
  return Math.max(finish, start + minSpan);
}

/** A share dug eased in and out (smoothstep), as the shader eases it. */
export function eased(share: number): number {
  const x = Math.min(1, Math.max(0, share));
  return x * x * (3 - 2 * x);
}

/** The share of a task shown dug at `now`, eased, with its shown finish. */
export function shownShare(start: number, finish: number, now: number, minSpan: number): number {
  const end = shownFinish(start, finish, minSpan);
  return eased((now - start) / Math.max(end - start, 1e-6));
}

/**
 * The two of a solid's tasks shown at `now`, for one with more than two: the last it started and the one after it, or its
 * last two; the place of the first. `starts` holds every solid's starts in order, this one's from `from` to `to`; `at` is
 * where it was last, so a play that runs on looks only one place on.
 */
export function pairAt(starts: ArrayLike<number>, from: number, to: number, now: number, at: number): number {
  let k = Math.min(Math.max(at, from), to - 2);
  while (k < to - 2 && starts[k + 1] <= now) k++;
  while (k > from && starts[k] > now) k--;
  return k;
}

/** A load tipped into a dump block: when, by which unit, and the part of the block's room it filled. */
export interface Load {
  start: number;
  finish: number;
  unit: number;
  share: number;
}

/** A dump block's level going from `from` to `to` of its room between two hours, by the unit that began tipping last. */
export interface Rise {
  start: number;
  finish: number;
  from: number;
  to: number;
  unit: number;
}

/**
 * How a dump block rises over its loads (0139, DH2): a stretch between each start and finish at the rate of the loads
 * tipping then, two diggers' at once added together; none where nobody tips, its level held till the next.
 */
export function riseOf(loads: readonly Load[]): Rise[] {
  // A load over in no time still takes an instant, so nothing is divided by none.
  const all = loads.filter((l) => l.share > 0).map((l) => ({ ...l, finish: Math.max(l.finish, l.start + 1e-6) })).sort((a, b) => a.start - b.start);
  const times = [...new Set(all.flatMap((l) => [l.start, l.finish]))].sort((a, b) => a - b);
  const out: Rise[] = [];
  let on: typeof all = [];
  let next = 0;
  let level = 0;
  for (let k = 0; k + 1 < times.length; k++) {
    const [start, finish] = [times[k], times[k + 1]];
    on = on.filter((l) => l.finish > start);
    while (next < all.length && all[next].start <= start) on.push(all[next++]);
    if (on.length === 0) continue;
    const from = level;
    level = Math.min(1, level + on.reduce((a, l) => a + (l.share * (finish - start)) / (l.finish - l.start), 0));
    out.push({ start, finish, from, to: level, unit: on[on.length - 1].unit });
  }
  return out;
}

/**
 * How each dump solid of a run rises, by its id: none of it for one nothing went into, undefined for one that isn't a dump.
 * `units` are the played run's, so a dump takes the colour of the digger tipping there.
 */
export function dumpsRising(d: { ids: string[]; block: number[]; units: string[]; to: number[]; unit: number[]; start: number[]; finish: number[]; share: number[] }, units: readonly string[]): (id: string) => readonly Rise[] | undefined {
  const unitOf = d.units.map((u) => Math.max(0, units.indexOf(u)));
  const loads = new Map<number, Load[]>();
  d.to.forEach((b, k) => {
    const load = { start: d.start[k], finish: d.finish[k], unit: unitOf[d.unit[k]], share: d.share[k] };
    const its = loads.get(b);
    if (its) its.push(load);
    else loads.set(b, [load]);
  });
  const rises = new Map([...loads].map(([b, l]) => [b, riseOf(l)]));
  const blockOf = new Map(d.ids.map((id, k) => [id, d.block[k]]));
  return (id) => {
    const b = blockOf.get(id);
    return b === undefined ? undefined : (rises.get(b) ?? []);
  };
}

/** The level of a stretch at `now`, as the shader has it: what it starts at before it, what it ends at after. */
export const levelAt = (r: Rise, now: number): number => r.from + (r.to - r.from) * Math.min(1, Math.max(0, (now - r.start) / Math.max(r.finish - r.start, 1e-6)));

/** The stretch shown at `now`: the last one begun, or the first. As `pairAt`, it looks on from where it was. */
export function stretchAt(starts: ArrayLike<number>, from: number, to: number, now: number, at: number): number {
  let k = Math.min(Math.max(at, from), to - 1);
  while (k < to - 1 && starts[k + 1] <= now) k++;
  while (k > from && starts[k] > now) k--;
  return k;
}

/** One of a solid's tasks: when, by which unit, and whether it digs (it does unless said not to). */
export interface PlayTask {
  start: number;
  finish: number;
  unit: number;
  digs?: boolean;
}

/** Several tasks shown as one: from the first's start to the last finish, in the first's unit. */
const folded = (tasks: readonly PlayTask[], digs: boolean): PlayTask => ({ start: tasks[0].start, finish: tasks.reduce((most, t) => Math.max(most, t.finish), -Infinity), unit: tasks[0].unit, digs });

/**
 * The two of a solid's tasks (by start) the view shows. Only digging cuts a block down or takes it away: what's done
 * before its one dig (drill, blast) is one task in its unit's colour, and what's done after (rehab) only moves a pin. Dug
 * more than once, the first dig and the rest as one. A solid nothing digs shows its tasks and stays.
 */
export function shownTasks(tasks: readonly PlayTask[]): [PlayTask?, PlayTask?] {
  if (tasks.length === 0) return [];
  const digs = tasks.filter((t) => t.digs !== false);
  if (digs.length === 0) return tasks.length === 1 ? [tasks[0]] : [tasks[0], folded(tasks.slice(1), false)];
  if (digs.length > 1) return [digs[0], folded(digs.slice(1), true)];
  const before = tasks.slice(0, tasks.indexOf(digs[0]));
  return before.length === 0 ? [digs[0]] : [folded(before, false), digs[0]];
}

/** Each unit's tasks on one layer's solids, by start: which solid a unit is shown digging at a time. */
export class UnitTasks {
  private readonly byUnit: { start: Float64Array; finish: Float64Array; solid: Int32Array }[];

  /** `tasks`: each task's unit, start, finish and the solid it digs (an index into the layer's solids). */
  constructor(tasks: Iterable<{ unit: number; start: number; finish: number; solid: number }>) {
    const lists: [number, number, number][][] = [];
    for (const t of tasks) (lists[t.unit] ??= []).push([t.start, t.finish, t.solid]);
    this.byUnit = Array.from(lists, (list = []) => {
      list.sort((a, b) => a[0] - b[0]);
      return { start: Float64Array.from(list, (x) => x[0]), finish: Float64Array.from(list, (x) => x[1]), solid: Int32Array.from(list, (x) => x[2]) };
    });
  }

  /**
   * The solid `unit` is shown digging at `now` (each task at least `minSpan` hours): of those under way, the one it
   * started last; -1 for none. A search by start, then a few steps back (a unit counted twice digs two at once, and a
   * task shown longer than it took may overlap the next).
   */
  digging(unit: number, now: number, minSpan: number): number {
    const list = this.byUnit[unit];
    if (!list) return -1;
    let lo = 0;
    let hi = list.start.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (list.start[mid] <= now) lo = mid + 1;
      else hi = mid;
    }
    for (let k = lo - 1; k >= 0 && k >= lo - 8; k--) if (shownFinish(list.start[k], list.finish[k], minSpan) > now) return list.solid[k];
    return -1;
  }
}
