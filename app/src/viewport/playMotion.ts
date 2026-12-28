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
