// A table's measures as the pages show them (decision 0156): their figures, and which to show for a run. Pure, for the tests.
import type { MeasureDug } from '../bridge.ts';
import { fmt } from './format.ts';

/** A figure: two decimals under a hundred, whole above it, a dash where there's none. */
export const measureFigure = (x: number | null | undefined): string => (x == null ? '—' : fmt(x, Math.abs(x) < 100 ? 2 : 0));

/** The name a new measure starts with: the first `measure_1`, `measure_2` no column has, in any case. */
export function newMeasure(columns: readonly string[]): string {
  const taken = new Set(columns.map((c) => c.trim().toLowerCase()));
  let n = 1;
  while (taken.has(`measure_${n}`)) n++;
  return `measure_${n}`;
}

/** What's held of a run's measures, and what it was asked for: a scenario, a case of it, and a list of periods. */
export interface MeasuresHeld {
  of: string;
  measures: MeasureDug[];
  said: string[];
}
/**
 * What a page shows for a run: the table's measures, and whether they stand in place of the strip ratio worked out here. Until
 * they arrive the run itself says whether there are any, so a ratio is never shown and then taken away.
 */
export function measuresShown(held: MeasuresHeld | null, asked: string, measured: boolean): { own: boolean; measures: MeasureDug[]; said: string[] } {
  if (held?.of !== asked) return { own: measured, measures: [], said: [] };
  return { own: held.measures.length > 0 || held.said.length > 0, measures: held.measures, said: held.said };
}
