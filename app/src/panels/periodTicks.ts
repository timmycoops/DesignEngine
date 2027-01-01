/**
 * The Reporting periods page's ticks and words (decision 0154): which periods a scenario is reported by, read from its table's
 * rows, and the rows a tick or a length writes. Pure, so the app's tests read it without the page.
 */
import { listed } from './format.ts';
import type { Rows, Said } from './truckSums.ts';

export const PERIOD_COLUMNS = ['period', 'length', 'to'];
/** Finest first, as the engine lists them. */
export const PERIODS = ['shift', 'day', 'week', 'month', 'quarter', 'year'] as const;
export type Period = (typeof PERIODS)[number];
/** Those that may stop before the run does. */
export const MAY_STOP: readonly Period[] = ['shift', 'day', 'week'];
/** What a scenario with no table of its own is reported by, and what one just ticked starts with (zd-sched `periods.rs`). */
export const USUAL: readonly Period[] = ['day', 'month', 'year'];
const START: Record<Period, { length: string; to: string }> = {
  shift: { length: '12', to: '6 months' },
  day: { length: '', to: '6 months' },
  week: { length: '', to: '6 months' },
  month: { length: '', to: '' },
  quarter: { length: '', to: '' },
  year: { length: '', to: '' },
};

export interface Tick {
  period: Period;
  on: boolean;
  /** A shift's hours, or the days or weeks a period; empty for one. */
  length: string;
  /** How far it runs; empty for the whole run. */
  to: string;
}

const column = (t: Rows, name: string) => t.columns.findIndex((c) => c.name.trim().toLowerCase() === name);
/** A row's period as the engine reads it: one or many, any case. */
const periodOf = (t: Rows, row: readonly string[]): Period | null => {
  const w = (row[column(t, 'period')] ?? '').trim().toLowerCase().replace(/s$/, '');
  return PERIODS.find((p) => p === w) ?? null;
};
const rowFor = (t: Rows, period: Period) => t.columns.map((c) => ({ period, ...START[period] } as Record<string, string>)[c.name.trim().toLowerCase()] ?? '');

/** The six, each ticked or not; with no table, the usual. */
export const ticksOf = (t: Rows | null): Tick[] =>
  PERIODS.map((period) => {
    const row = t?.rows.find((r) => periodOf(t, r) === period);
    if (!t || !row) return { period, on: !t && USUAL.includes(period), ...START[period] };
    return { period, on: true, length: (row[column(t, 'length')] ?? '').trim(), to: MAY_STOP.includes(period) ? (row[column(t, 'to')] ?? '').trim() : '' };
  });

/** The rows with a period ticked or not, finest first; the others, and any row that says no period, as they were. */
export function ticked(t: Rows, period: Period, on: boolean): string[][] {
  const rest = t.rows.filter((r) => periodOf(t, r) !== period);
  if (!on) return rest;
  if (rest.length < t.rows.length) return t.rows.map((r) => [...r]);
  const after = rest.findIndex((r) => {
    const p = periodOf(t, r);
    return p !== null && PERIODS.indexOf(p) > PERIODS.indexOf(period);
  });
  return rest.toSpliced(after < 0 ? rest.length : after, 0, rowFor(t, period));
}

/** The rows with a ticked period's length or stop changed. */
export const changed = (t: Rows, period: Period, what: 'length' | 'to', value: string): string[][] =>
  t.rows.map((r) => (periodOf(t, r) === period ? r.map((w, i) => (i === column(t, what) ? value.trim() : w)) : r));

/** The usual three, in place of whatever the rows say. */
export const usualRows = (t: Rows): string[][] => USUAL.map((p) => rowFor(t, p));

/** What the page opens with: `The run is reported by day, month and year.` */
export function periodsLead(ticks: readonly Tick[]): Said {
  const on = ticks.filter((t) => t.on).map((t) => t.period);
  if (!on.length) return [{ words: 'No period is ticked', strong: true }, { words: ', so the run is reported by the usual: day, month and year.' }];
  const words = listed([...on]);
  // Each period strong, the commas and the `and` between them not.
  const out: Said = [{ words: 'The run is reported by ' }];
  let at = 0;
  for (const p of on) {
    const from = words.indexOf(p, at);
    if (from > at) out.push({ words: words.slice(at, from) });
    out.push({ words: p, strong: true });
    at = from + p.length;
  }
  return [...out, { words: '.' }];
}

/** Whether how far one runs is a date, so it's read `to 2027-06-30` and not `for the first 6 months`. */
export const isDate = (to: string) => /^\d{4}-/.test(to);
