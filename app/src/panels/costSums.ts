/**
 * The words and sums behind the Costs page (decision 0139, DH5): what a run cost by line, the share hauling and dumping take,
 * what it is a BCM and a tonne, period by period, and the rows an edit writes. Pure, so the app's tests read it without the page.
 */
import type { CostLineView, CostPeriodsView, CostsRunView } from '@/bridge';
import { fmt, periodWords } from './format.ts';
import type { Rows, Said } from './truckSums.ts';

export const COST_COLUMNS = ['cost', 'per', 'who', 'process', 'where', 'rate', 'part'];
/** What a rate may be for one of, as the table has it. */
export const PERS = ['truck hour', 'unit hour', 'BCM', 'tonne', 'm³ tipped'] as const;
export const PARTS = ['haul', 'dump', 'load', 'other'] as const;
export const PART_SAID: Record<(typeof PARTS)[number], string> = { haul: 'Hauling', dump: 'Dumping', load: 'Loading', other: 'Other' };
export const ALL_WASTE = 'all waste';
export const ALL_COAL = 'all coal';

const total = (xs: readonly number[]) => xs.reduce((a, x) => a + x, 0);
const over = (a: number, b: number) => (b > 1e-6 ? a / b : null);

/** Dollars as they're read: `$12.4 M`, `$665,000`. */
export function money(x: number): string {
  const size = Math.abs(x);
  return `${x < 0 ? '-' : ''}$${size >= 1e6 ? `${fmt(size / 1e6, size >= 1e8 ? 0 : size >= 1e7 ? 1 : 2)} M` : fmt(size)}`;
}
/** Dollars for one of something, to the cent. */
export const each = (x: number | null) => (x === null ? '–' : `$${fmt(x, 2)}`);

// ---- Where the money goes ---------------------------------------------------------------------------------------------

export interface CostBar {
  name: string;
  total: number;
  /** Its share of the whole, 0 to 1, and how long its bar is against the longest. */
  share: number;
  length: number;
  /** Whether it's hauling or dumping, which the page sets apart. */
  moving: boolean;
}
const moves = (l: Pick<CostLineView, 'part'>) => l.part === 'haul' || l.part === 'dump';
/** A bar a cost, dearest first; one that came to nothing is left out. */
export function costBars(lines: readonly CostLineView[]): CostBar[] {
  const all = total(lines.map((l) => l.total));
  const most = Math.max(...lines.map((l) => l.total), 0);
  return lines
    .filter((l) => l.total > 0)
    .map((l) => ({ name: l.name, total: l.total, share: l.total / all, length: l.total / most, moving: moves(l) }))
    .sort((a, b) => b.total - a.total);
}
/** The share hauling and dumping take, and that with loading, 0 to 1; none where nothing costs anything. */
export function shares(lines: readonly CostLineView[]): { moving: number; loaded: number } | null {
  const all = total(lines.map((l) => l.total));
  if (all <= 0) return null;
  const moving = total(lines.filter(moves).map((l) => l.total));
  return { moving: moving / all, loaded: (moving + total(lines.filter((l) => l.part === 'load').map((l) => l.total))) / all };
}
/** Under this much apart, one haul cost is as good as another. */
const ALIKE = 0.02;
/** How hauling's $ a BCM goes over the run: where it starts and ends and when it gets there, or its dearest period where that's between. */
function haulWords(run: CostsRunView): string {
  const p = costPeriods(run);
  const at = p ? costRows(p).flatMap((r) => (r.haul === null ? [] : [{ label: r.label, haul: r.haul }])) : [];
  if (at.length < 2) return '';
  const [first, last] = [at[0], at[at.length - 1]];
  const dearest = at.reduce((a, r) => (r.haul > a.haul ? r : a));
  if (dearest.haul > (1 + ALIKE) * Math.max(first.haul, last.haul)) return `hauling is dearest in ${dearest.label}, ${each(dearest.haul)} a BCM`;
  if (Math.abs(last.haul - first.haul) <= ALIKE * first.haul) return '';
  const there = at[at.findLastIndex((r) => Math.abs(r.haul - last.haul) > ALIKE * last.haul) + 1];
  return `hauling ${last.haul < first.haul ? 'falls' : 'rises'} from ${each(first.haul)} to ${each(last.haul)} a BCM by ${there.label}`;
}
/**
 * What the page opens with (decision 0149): what the run costs, a BCM and a tonne, the share hauling and dumping take, and how
 * hauling goes over the run.
 */
export function costsLead(run: CostsRunView, lines: readonly CostLineView[]): Said {
  const a = [
    [over(run.total, run.waste), 'a BCM of waste'],
    [over(run.total, run.coal), 'a tonne of coal'],
  ] as const;
  const parts = a.flatMap(([x, words]) => (x === null ? [] : [`${each(x)} ${words}`]));
  const out: Said = [{ words: 'The run costs ' }, { words: money(run.total), strong: true }, { words: `${parts.length ? `: ${parts.join(', or ')}` : ''}.` }];
  const moving = shares(lines)?.moving ?? 0;
  const haul = haulWords(run);
  if (moving > 0) out.push({ words: ' Hauling and dumping is ' }, { words: moving > 0.995 ? 'all' : `${fmt(100 * moving)} %`, strong: true }, { words: ` of it${haul ? `, and ${haul}` : ''}.` });
  return out;
}

// ---- By period --------------------------------------------------------------------------------------------------------

/** As many bars as can be read side by side. */
const MOST_BARS = 60;
/** The finest of a run's periods that can be read as bars. */
export const costPeriods = (run: CostsRunView): CostPeriodsView | null => run.periods.find((p) => p.labels.length <= MOST_BARS) ?? run.periods[run.periods.length - 1] ?? null;

export interface CostRow {
  label: string;
  total: number;
  /** $ a BCM of waste, $ a tonne of coal, and the haul $ a BCM trucked; none where there's none of it. */
  bcm: number | null;
  tonne: number | null;
  haul: number | null;
}
const row = (label: string, cost: number, waste: number, coal: number, trucked: number, hauled: number): CostRow => ({ label, total: cost, bcm: over(cost, waste), tonne: over(cost, coal), haul: over(hauled, trucked) });
export const costRows = (p: CostPeriodsView): CostRow[] => p.labels.map((said, k) => row(periodWords(said), total(p.cost.map((l) => l[k])), p.waste[k], p.coal[k], p.trucked[k], p.hauled[k]));
/** Those periods as one. */
export const costTotal = (p: CostPeriodsView): CostRow => row('The run', total(p.cost.flat()), total(p.waste), total(p.coal), total(p.trucked), total(p.hauled));

// ---- The rates --------------------------------------------------------------------------------------------------------

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
/** What a row of the table came to: `400 truck hours, $184,000`; what to know of one with no rate, or that fits nothing. */
export function rowWords(lines: readonly CostLineView[], row: number, ran: boolean): { said: string; note: boolean } {
  const r = lines.flatMap((l) => l.rows).find((x) => x.row === row + 1);
  if (!r || !ran) return { said: '', note: false };
  if (r.quantity <= 0) return { said: 'fits nothing in the run', note: true };
  const of = r.per.endsWith('hour') ? `${r.per}s` : r.per === 'tonne' ? 'tonnes' : r.per;
  return { said: `${fmt(r.quantity)} ${of}${r.rate === null ? ', no rate yet' : `, ${money(r.cost)}`}`, note: r.rate === null };
}
/** One more cost, last in the table. */
export const addCost = (t: Rows, name: string): string[][] => [...t.rows, t.columns.map((c) => (same(c.name, 'cost') ? name : same(c.name, 'per') ? 'unit hour' : ''))];
/** One more rate of the cost on `at`, put above it so it's looked at first: what's typed there takes its tasks from the row below. */
export function addRate(t: Rows, at: number): string[][] {
  const more = t.columns.map((c, i) => (same(c.name, 'where') || same(c.name, 'rate') ? '' : (t.rows[at]?.[i] ?? '')));
  return [...t.rows.slice(0, at), more, ...t.rows.slice(at)];
}
