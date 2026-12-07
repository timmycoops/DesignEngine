// A schedule's Results tab (decision 0100, S2), the parts with no screen: clock hours as dates, what colours each task's
// bar, which period an hour is in, and what was dug up to a period. Run with `pnpm test` (tests/schedulePeriods.test.mjs).
import type { PeriodsView, ScheduleResultsView } from '../bridge';

export type PeriodKey = PeriodsView['what'];
export const PERIOD_KEYS: readonly PeriodKey[] = ['by month', 'by quarter', 'by year'];
export const PERIOD_WORDS: Record<PeriodKey, string> = { 'by month': 'Month', 'by quarter': 'Quarter', 'by year': 'Year' };

/** The by-leaf column that numbers a leaf's period from the schedule's first: `Month number` 1 is the first month. */
export const periodNumberColumn = (kind: PeriodKey) => `${PERIOD_WORDS[kind]} number`;

/**
 * Clock hours from the start's midnight as the engine writes a time, to the minute (`2027-02-05 20:34`), or the day
 * alone. Kept to the millisecond first, then cut to the minute, as the event log's times are.
 */
export function hourWhen(start: string, hours: number, withTime = true): string {
  const [y, m, d] = start.split('-').map(Number);
  if (!y || !m || !d) return '';
  const at = new Date(Date.UTC(y, m - 1, d) + Math.round(hours * 3_600_000));
  const two = (n: number) => String(n).padStart(2, '0');
  const day = `${at.getUTCFullYear()}-${two(at.getUTCMonth() + 1)}-${two(at.getUTCDate())}`;
  return withTime ? `${day} ${two(at.getUTCHours())}:${two(at.getUTCMinutes())}` : day;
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

/** A period's first and last clock hour, the last period's to the schedule's end. */
export function periodSpan(p: PeriodsView, k: number, end: number): [number, number] {
  return [p.edges[k] ?? 0, k + 1 < p.edges.length ? p.edges[k + 1] : end];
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
