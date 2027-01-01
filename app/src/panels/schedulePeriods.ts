// A schedule's Results tab (decision 0100, S2), the parts with no screen: clock hours as dates, what colours each task's
// bar, which period an hour is in, and what was dug up to a period. Run with `pnpm test` (tests/schedulePeriods.test.mjs).
import type { PeriodsView, ScheduleResultsView } from '../bridge';
import { dayWords, timeWords } from './format.ts';

export type PeriodKey = PeriodsView['what'];
export const PERIOD_WORDS: Record<PeriodKey, string> = { 'by shift': 'Shift', 'by day': 'Day', 'by week': 'Week', 'by month': 'Month', 'by quarter': 'Quarter', 'by year': 'Year' };

/** The periods a run is reported by, finest first (decision 0154). */
export const tickedKeys = (view: { periods: readonly Pick<PeriodsView, 'what' | 'ticked'>[] }): PeriodKey[] => view.periods.filter((p) => p.ticked).map((p) => p.what);

/** The list of those picked: the kind asked for if it's ticked, else months, else the coarsest that is. */
export function shownBy<P extends Pick<PeriodsView, 'what' | 'ticked'>>(view: { periods: readonly P[] }, kind: PeriodKey): P | undefined {
  const on = view.periods.filter((p) => p.ticked);
  return on.find((p) => p.what === kind) ?? on.find((p) => p.what === 'by month') ?? on[on.length - 1] ?? view.periods.find((p) => p.what === 'by month');
}

/** The same at a date: months where it's after the shifts, days or weeks stop, and `stopped` says so. */
export function shownAt<P extends Pick<PeriodsView, 'what' | 'ticked' | 'until'>>(view: { periods: readonly P[]; end_hour: number }, kind: PeriodKey, hour: number): { periods: P | undefined; stopped: P | null } {
  const periods = shownBy(view, kind);
  if (!periods || hour <= periods.until || periods.until >= view.end_hour) return { periods, stopped: null };
  return { periods: view.periods.find((p) => p.what === 'by month') ?? periods, stopped: periods };
}

/**
 * Clock hours from the start's midnight as a date and time, to the minute (`5 Feb 2027 20:34`), or the day alone. Kept to
 * the millisecond first, then cut to the minute, as the event log's times are.
 */
export function hourWhen(start: string, hours: number, withTime = true): string {
  const [y, m, d] = start.split('-').map(Number);
  if (!y || !m || !d) return '';
  const at = new Date(Date.UTC(y, m - 1, d) + Math.round(hours * 3_600_000));
  return withTime ? timeWords(at.toISOString()) : dayWords(at.getTime());
}

/** What a task's bar is coloured by: one of the table's levels (its index), the process, or the unit. */
export type ColourBy = number | 'process';

/** Each task's colour as an index into `keys`, the words met in the order first met. */
export function taskColours(view: ScheduleResultsView, by: ColourBy): { keys: string[]; of: number[] } {
  const keys: string[] = [];
  const at = new Map<string, number>();
  const of = view.tasks.leaf.map((leaf, i) => {
    const word = by === 'process' ? (view.processes[view.tasks.process[i]]?.name ?? '') : (view.leaves[leaf]?.[by] ?? '');
    let k = at.get(word);
    if (k === undefined) {
      k = keys.length;
      keys.push(word);
      at.set(word, k);
    }
    return k;
  });
  return { keys, of };
}

/**
 * The bars' colour to begin with: the level two above the leaf, the strip in Strip › Block › Seam and in Pit › Strip ›
 * Block › Seam alike; the first level with fewer; the process with none.
 */
export function defaultColourBy(view: ScheduleResultsView): ColourBy {
  return view.levels.length === 0 ? 'process' : Math.max(0, view.levels.length - 3);
}

/** The period an hour falls in: the last whose first hour is at or before it. */
export function periodAt(edges: number[], hour: number): number {
  let k = 0;
  while (k + 1 < edges.length && edges[k + 1] <= hour) k++;
  return k;
}

/** A period's first and last clock hour. */
export function periodSpan(p: Pick<PeriodsView, 'edges' | 'until'>, k: number): [number, number] {
  return [p.edges[k] ?? 0, k + 1 < p.edges.length ? p.edges[k + 1] : p.until];
}

/** Leaves finished up to and in period `k`. */
export function dugTo(p: PeriodsView, k: number): number {
  return p.dug.slice(0, k + 1).reduce((a, b) => a + b, 0);
}

/** Hours worked as a share of operating hours, or none with no operating hours. */
export function busy(worked: number, operating: number): number | null {
  return operating > 0 ? worked / operating : null;
}

/** Whether what a process did equals the table's total, to a billionth of it. */
export function agrees(done: number, inTable: number | null): boolean | null {
  if (inTable === null) return null;
  return Math.abs(done - inTable) <= 1e-9 * Math.max(1, Math.abs(inTable));
}

/** The Gantt's rows for ECharts: a task's start and finish hours, its unit, its colour and its row of the event log. */
export function ganttData(view: ScheduleResultsView, colours: number[]): number[][] {
  const t = view.tasks;
  return t.start.map((s, i) => [s, t.finish[i], t.unit[i], colours[i], i]);
}
