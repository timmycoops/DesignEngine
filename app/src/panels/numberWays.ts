/**
 * The words round a formula in a cell of a scenario's setup (decision 0155): what it gives, whose run it reads, and how a
 * process's rate on a unit is set. Pure, so the app's tests read it without the page.
 */
import type { NumberView } from '../bridge';
import { fmt, listed } from './format.ts';
import type { RateRow } from './schedulePages.ts';

/** The formula in a cell, without its `=`; null where it holds anything else. */
export const formulaIn = (cell: string): string | null => (cell.trim().startsWith('=') ? cell.trim().slice(1).trim() : null);

/** The parts whose number is worked out for each block its row is for, not on its own row. */
export const isForBlocks = (part: string, column: string) => (part === 'rates' && column.toLowerCase() === 'rate') || (part === 'cycles' && column.toLowerCase() === 'minutes');

const MOST = 12;
const value = (w: string | null) => {
  if (w === null || w.trim() === '') return 'nothing';
  const n = Number(w);
  return Number.isFinite(n) ? fmt(n, Number.isInteger(n) ? 0 : 2) : w;
};

/** What a cell gives, in a line: on the first block of each strip for a rate, else on its row. `unit` is what it's in. */
export function givesSaid(v: NumberView, unit: string): string {
  if (v.refused || v.gives.length === 0) return v.refused ? '' : 'No block is at its place, so it gives nothing.';
  const on = unit ? `, ${unit}` : '';
  if (!v.level) return `Gives ${value(v.gives[0][1])}${unit ? ` ${unit}` : ''}.`;
  const level = v.level.toLowerCase();
  const of = v.gives.length >= MOST ? `the first ${MOST} ${level}s` : `each ${level}`;
  return `On the first block of ${of}${on}: ${v.gives.map(([w, x]) => `${level} ${w} ${value(x)}`).join(', ')}.`;
}

/** Whose last run a cell reads: a run never goes round in circles, so its own scenario's dates are the last run's. */
export function runsSaid(v: NumberView): string {
  const ran = v.runs.filter(([, n]) => n !== null).map(([name, n]) => `${name}'s run ${n}`);
  const not = v.runs.filter(([, n]) => n === null).map(([name]) => name);
  const out: string[] = [];
  if (ran.length) out.push(`It reads ${listed(ran)}, the last made, and the next run's dates only once that's made.`);
  if (not.length) out.push(`${listed(not)} ${not.length === 1 ? "hasn't" : "haven't"} been run, so there are no dates to read yet.`);
  return out.join(' ');
}

// ---- A rate's four ways ------------------------------------------------------------------------------------------------

export type RateWay = 'typed' | 'place' | 'date' | 'formula';
export const RATE_WAYS: readonly RateWay[] = ['typed', 'place', 'date', 'formula'];
export const RATE_WAY_WORDS: Record<RateWay, string> = { typed: 'Typed', place: 'By place', date: 'By date', formula: 'By formula' };

/** How rates rows set a rate: by the most they use, a formula before a date before a place. */
export function rateWay(rows: readonly RateRow[], its: readonly number[]): RateWay {
  const any = (f: (r: RateRow) => boolean) => its.some((i) => f(rows[i]));
  if (any((r) => formulaIn(r.rate) !== null)) return 'formula';
  if (any((r) => !!r.from?.trim())) return 'date';
  if (any((r) => !!r.where.trim())) return 'place';
  return 'typed';
}

/** The row kept, and its rate, when a rate goes back to one typed number: the one read everywhere from the start, else the first. */
export function typedFrom(rows: readonly RateRow[], its: readonly number[]): { keep: number; rate: string } | null {
  if (!its.length) return null;
  const keep = its.find((i) => !rows[i].where.trim() && !rows[i].from?.trim()) ?? its[0];
  const number = (w: string) => w.trim() !== '' && Number.isFinite(Number(w));
  const rate = [keep, ...its].map((i) => rows[i].rate).find(number) ?? '';
  return { keep, rate };
}
