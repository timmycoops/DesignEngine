// What a schedule's run is doing at the date (decision 0123, SS4): the tasks and leaves under way, what each unit digs,
// how much of a task is dug, the strip ratio of a period, and what was dug before it. Pure, so the dock, the reports on
// the right and the tests read the same.
import type { ScheduleResultsView } from '@/bridge';

/** Task indexes in order of their start, ties in the log's order. */
export function byStart(starts: readonly number[]): number[] {
  return starts.map((_, i) => i).sort((a, b) => starts[a] - starts[b] || a - b);
}

/** How many of `order` (sorted by `starts`) start at or before `t`. */
export function startedBy(order: readonly number[], starts: readonly number[], t: number): number {
  let lo = 0;
  let hi = order.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (starts[order[mid]] <= t) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** Whether a task is under way at `t`: started and not yet finished. */
export const underWay = (start: number, finish: number, t: number) => start <= t && t < finish;

/** The share of a task dug at `t`, by clock hours, as the view cuts its block down. */
export function dugShare(start: number, finish: number, t: number): number {
  if (t >= finish) return 1;
  if (t <= start) return 0;
  return (t - start) / (finish - start);
}

/** A leaf's run: its first start, its last finish, and what each process dug of it. */
export interface LeafSpan {
  leaf: number;
  start: number;
  finish: number;
  done: number[];
}

/** Every leaf the run worked, in order of its first start. */
export function leafSpans(view: ScheduleResultsView): LeafSpan[] {
  const t = view.tasks;
  const spans: LeafSpan[] = view.leaves.map((_, leaf) => ({ leaf, start: Infinity, finish: -Infinity, done: view.processes.map(() => 0) }));
  t.leaf.forEach((leaf, i) => {
    const s = spans[leaf];
    if (!s) return;
    s.start = Math.min(s.start, t.start[i]);
    s.finish = Math.max(s.finish, t.finish[i]);
    s.done[t.process[i]] += t.done?.[i] ?? 0;
  });
  return spans.filter((s) => s.start !== Infinity).sort((a, b) => a.start - b.start || a.leaf - b.leaf);
}

export type LeafState = 'dug' | 'digging' | 'ahead';

/** Where a leaf is at `t`: all dug, being dug, or not started. */
export function leafState(span: { start: number; finish: number }, t: number): LeafState {
  if (t >= span.finish) return 'dug';
  return span.start <= t ? 'digging' : 'ahead';
}

const VOLUME_UNITS = new Set(['m3', 'bcm', 'm³']);
const MASS_UNITS = new Set(['t', 'tonnes', 'tonne']);

/** What a process is, for what it digs: one that doesn't dig, such as drilling, moves none of the ground it's measured by. */
type Digs = { unit: string; digs?: boolean | null };
/** The processes that dig waste, by bank volume, and those that dig coal, by tonnes: their places. */
export function coalAndWaste(processes: readonly Digs[]): { waste: number[]; coal: number[] } {
  const of = (units: Set<string>) => processes.flatMap((p, k) => (p.digs !== false && units.has(p.unit.trim().toLowerCase()) ? [k] : []));
  return { waste: of(VOLUME_UNITS), coal: of(MASS_UNITS) };
}

/** The strip ratio: the processes that dig waste over those that dig coal, each added; none unless both. */
export function stripRatio(processes: readonly Digs[], done: readonly number[]): { ratio: number | null; waste: number; coal: number; wasteUnit: string; coalUnit: string } | null {
  const { waste: wasteAt, coal: coalAt } = coalAndWaste(processes);
  if (wasteAt.length === 0 || coalAt.length === 0) return null;
  const waste = wasteAt.reduce((a, k) => a + (done[k] ?? 0), 0);
  const coal = coalAt.reduce((a, k) => a + (done[k] ?? 0), 0);
  return { ratio: coal > 0 ? waste / coal : null, waste, coal, wasteUnit: processes[wasteAt[0]].unit, coalUnit: processes[coalAt[0]].unit };
}

/** What each process dug before period `k`: its earlier periods added. */
export function dugBefore(done: readonly (readonly number[])[], k: number): number[] {
  return done.map((row) => row.slice(0, k).reduce((a, b) => a + b, 0));
}

/** Each unit's task under way at `t` (the latest started, if two overlap), or null at rest. */
export function unitTasksAt(view: ScheduleResultsView, t: number): (number | null)[] {
  const at: (number | null)[] = view.units.map(() => null);
  const s = view.tasks;
  for (let i = 0; i < s.start.length; i++) {
    if (!underWay(s.start[i], s.finish[i], t)) continue;
    const u = s.unit[i];
    const was = at[u];
    if (was === null || was === undefined || s.start[i] >= s.start[was]) at[u] = i;
  }
  return at;
}

/** The deadhead each unit is walking at `t` (0141), null for one that isn't. */
export function deadheadsAt(view: ScheduleResultsView, t: number): (ScheduleResultsView['deadheads'][number] | null)[] {
  return view.units.map((u) => view.deadheads.find((d) => d.unit === u && underWay(d.start, d.finish, t)) ?? null);
}
