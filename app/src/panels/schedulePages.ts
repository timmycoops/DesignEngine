/**
 * The words behind the Processes, Rates and Dependencies pages (decision 0132, P2): the rates as a grid of units and
 * classes by processes, the rates rows to fix, and the rows in the order a page lists them. Pure, so the app's tests read
 * it without the page.
 */

/** A rates row as the page reads it: who (a unit or a class), the process, where, and its rate. */
export interface RateRow {
  unit: string;
  process: string;
  where: string;
  rate: string;
}

/** A unit of the fleet: its name and class. */
export interface FleetUnit {
  name: string;
  cls: string;
}

const key = (w: string) => w.trim().toLowerCase();
const same = (a: string, b: string) => a.trim() !== '' && key(a) === key(b);

/** How the Rates page lists its rows: as a grid, or a list by unit or by process. */
export type RatesShow = 'grid' | 'unit' | 'process';
export const RATES_SHOWS: readonly RatesShow[] = ['grid', 'unit', 'process'];
export const RATES_SHOW_WORDS: Record<RatesShow, string> = { grid: 'Grid', unit: 'By unit', process: 'By process' };

/**
 * The rates as a grid (0132, decision 5): a row for each unit then each class of the fleet, then anyone the rates name
 * that the fleet hasn't, flagged; a column for each process in the processes' order, then any the rates name that the
 * processes haven't; in each cell the rates rows (from 0) naming both, in the table's order, the first the one that
 * holds where no where narrows it.
 */
export function ratesGrid(rows: RateRow[], fleet: FleetUnit[], processes: string[]) {
  const who: { name: string; kind: 'unit' | 'class' | 'unknown' }[] = [];
  const add = (name: string, kind: 'unit' | 'class' | 'unknown') => {
    if (name.trim() && !who.some((w) => same(w.name, name))) who.push({ name: name.trim(), kind });
  };
  fleet.forEach((u) => add(u.name, 'unit'));
  fleet.forEach((u) => add(u.cls, 'class'));
  rows.forEach((r) => add(r.unit, 'unknown'));
  const columns: string[] = [];
  for (const p of [...processes, ...rows.map((r) => r.process)]) if (p.trim() && !columns.some((c) => same(c, p))) columns.push(p.trim());
  const cell = (name: string, process: string) => rows.flatMap((r, i) => (same(r.unit, name) && same(r.process, process) ? [i] : []));
  return { who, columns, cell };
}

/** A rates row to fix, by its row (from 0), in words a planner reads. */
export interface RateToFix {
  row: number;
  words: string;
}

/**
 * The rates rows to fix (0132, decision 5): a row naming no unit or class, or one the fleet hasn't; a row naming no
 * process, or one the processes haven't; a row with no rate. The check refuses a run on some of these; the page names the
 * row so it's found at once.
 */
export function ratesToFix(rows: RateRow[], fleet: FleetUnit[], processes: string[]): RateToFix[] {
  const out: RateToFix[] = [];
  rows.forEach((r, row) => {
    const n = row + 1;
    if (!r.unit.trim()) out.push({ row, words: `Row ${n} names no unit or class` });
    else if (!fleet.some((u) => same(u.name, r.unit) || same(u.cls, r.unit))) out.push({ row, words: `Row ${n} names ${r.unit.trim()}, not a unit or class of the equipment` });
    if (!r.process.trim()) out.push({ row, words: `Row ${n} names no process` });
    else if (processes.length > 0 && !processes.some((p) => same(p, r.process))) out.push({ row, words: `Row ${n} names ${r.process.trim()}, not one of the processes` });
    if (!r.rate.trim()) out.push({ row, words: `Row ${n} has no rate` });
  });
  return out;
}

/**
 * The rates rows in the order a list shows them (from 0): by unit, the fleet's units then classes then the rest as they
 * come; by process, the processes' order. Rows naming the same keep the table's order, the first that fits a block the
 * one that holds.
 */
export function ratesOrder(rows: RateRow[], by: 'unit' | 'process', fleet: FleetUnit[], processes: string[]): number[] {
  const order = by === 'unit' ? ratesGrid(rows, fleet, processes).who.map((w) => w.name) : ratesGrid(rows, fleet, processes).columns;
  const place = (r: RateRow) => {
    const i = order.findIndex((w) => same(w, by === 'unit' ? r.unit : r.process));
    return i < 0 ? order.length : i;
  };
  return rows.map((_, i) => i).sort((a, b) => place(rows[a]) - place(rows[b]) || a - b);
}

/** The dependencies rows (from 0) a kind shows: every row for All, else the rows of that rule. */
export function rulesOfKind(rules: string[], kind: string): number[] {
  return rules.flatMap((r, i) => (kind === 'all' || same(r, kind) ? [i] : []));
}

/** The rules a process is in (its dependencies on the Processes page): the rows naming it, or every process by naming none. */
export function rulesOfProcess(rows: { rule: string; processes: string; on: string }[], process: string): number[] {
  return rows.flatMap((r, i) => {
    if (!r.rule.trim()) return [];
    const named = r.processes.split(/[,;]/).map((w) => w.trim()).filter(Boolean);
    return named.length === 0 || named.some((w) => same(w, process)) ? [i] : [];
  });
}
