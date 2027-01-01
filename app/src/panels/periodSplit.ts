import type { ByPeriod, GridRow, ScenarioToRead, TraceOn } from '@/bridge';
import { periodWords } from './format.ts';

/** A table's rows split by when a scenario's last run dug them (decision 0153): the words and the picks of it. */
export const EVERY = ['month', 'quarter', 'year'] as const;
export const EVERY_WORDS: Record<ByPeriod['every'], string> = { month: 'Month', quarter: 'Quarter', year: 'Year' };

/** The scenario a table is split by till another is picked: the one whose output it is, else one run on it, else any run. */
export function scenarioFor(table: string, scenarios: readonly ScenarioToRead[]): ScenarioToRead | null {
  const run = scenarios.filter((s) => s.run !== null);
  return run.find((s) => s.output === table) ?? run.find((s) => s.table === table) ?? run[0] ?? null;
}

/** The words down to a row without its period: what the table's own tree knows it by. */
export const pathBelow = (path: readonly string[], by: ByPeriod | null): string[] => path.slice(by ? 1 : 0);

/** What a formula is worked through on where a row of the grid is clicked: a leaf or a group, in its period if it's in one. */
export function pickedOn(r: GridRow, when: Record<string, string>, group: string[], by: ByPeriod | null): { on: TraceOn; label: string } | null {
  const dug = by && r.path.length > 0 ? { dug: { by, period: r.path[0] } } : {};
  const at = by && r.path.length > 0 ? [periodWords(r.path[0])] : [];
  if (r.kind === 'leaf') {
    if (r.row === null || !r.words) return null;
    return { on: { row: r.row, ...dug }, label: [...at, r.words.filter((w) => w).join(' ')].join(' › ') };
  }
  const path = pathBelow(r.path, by);
  return { on: { when, group, path, ...dug }, label: [...at, ...path.filter((w) => w)].join(' › ') || 'the whole table' };
}
