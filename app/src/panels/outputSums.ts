/**
 * The words and sums behind the Output page (decision 0149): what a run dug and when it finishes, its slowest full month, and
 * the bars of waste by period. Waste is in the ground, so its cubic metres are BCM. Pure, so the app's tests read it without
 * the page.
 */
import type { PeriodsView, ScheduleResultsView } from '@/bridge';
import { bigWords, dayWords, numbered, periodWords } from './format.ts';
import { coalAndWaste, stripRatio } from './scheduleNow.ts';
import type { Said } from './truckSums.ts';

const plain = (words: string) => ({ words });
const strong = (words: string) => ({ words, strong: true });
const total = (xs: readonly number[]) => xs.reduce((a, x) => a + x, 0);

type Run = Pick<ScheduleResultsView, 'name' | 'start' | 'end' | 'processes' | 'periods' | 'tasks'>;

/** What the whole run dug of each: none where no process digs it. */
export function dugInAll(view: Pick<Run, 'processes'>): { waste: number | null; coal: number | null; ratio: number | null } {
  const { waste, coal } = coalAndWaste(view.processes);
  const of = (at: number[]) => (at.length ? total(at.map((k) => view.processes[k].done)) : null);
  return { waste: of(waste), coal: of(coal), ratio: stripRatio(view.processes, view.processes.map((p) => p.done))?.ratio ?? null };
}

/** Under this much apart, its months are as good as alike and none is the slowest. */
const ALIKE = 0.02;

/** A process's slowest month of those it's dug from start to end of: the month, or how many of them it digs nothing in. */
export interface Slowest {
  month: string;
  none: number;
}
export function slowestMonth(view: Run, at: readonly number[]): Slowest | null {
  const p = view.periods.find((x) => x.what === 'by month');
  if (!p || at.length === 0) return null;
  let [first, last] = [Infinity, -Infinity];
  view.tasks.process.forEach((k, i) => {
    if (!at.includes(k)) return;
    first = Math.min(first, view.tasks.start[i]);
    last = Math.max(last, view.tasks.finish[i]);
  });
  const zero = Date.parse(`${view.start.slice(0, 10)}T00:00:00Z`);
  // A month cut short by the run's start or end, or by this work's own, is slow for that alone.
  const full = p.labels.flatMap((label, k) => {
    const [y, m] = label.split('-').map(Number);
    const hour = (month: number) => (Date.UTC(y, month, 1) - zero) / 3_600_000;
    return hour(m - 1) >= first - 0.01 && hour(m) <= last + 0.01 ? [{ label, done: total(at.map((j) => p.done[j]?.[k] ?? 0)) }] : [];
  });
  if (full.length < 3) return null;
  const least = full.reduce((a, x) => (x.done < a.done ? x : a));
  const most = Math.max(...full.map((x) => x.done));
  return most > 0 && least.done < (1 - ALIKE) * most ? { month: least.label, none: full.filter((x) => x.done <= 0).length } : null;
}

/** What the run dug, when it finishes, and its slowest full month. */
export function outputLead(view: Run): Said {
  const at = coalAndWaste(view.processes);
  const { waste, coal } = dugInAll(view);
  const out: Said = [plain(view.name)];
  if (waste !== null) out.push(plain(' digs '), strong(bigWords(waste, 'BCM')), plain(' of waste'));
  if (coal !== null) out.push(plain(waste === null ? ' digs ' : ' for '), strong(bigWords(coal, 't')), plain(' of coal'));
  out.push(plain(waste === null && coal === null ? ' finishes on ' : ' and finishes on '), strong(dayWords(view.end)), plain('.'));
  const [w, c] = [slowestMonth(view, at.waste), slowestMonth(view, at.coal)];
  const slow = (x: Slowest | null) => x !== null && x.none === 0;
  if (w && c && slow(w) && slow(c) && w.month === c.month) return [...out, plain(` ${periodWords(w.month)} is the slowest full month for both.`)];
  const [ofWaste, ofCoal] = [w && slow(w) ? periodWords(w.month) : '', c && slow(c) ? periodWords(c.month) : ''];
  if (ofWaste) out.push(plain(` ${ofWaste} is the slowest full month for waste${ofCoal ? `, and ${ofCoal} for coal` : ''}.`));
  else if (ofCoal) out.push(plain(` ${ofCoal} is the slowest full month for coal.`));
  for (const [x, what] of [[w, 'waste'], [c, 'coal']] as const)
    if (x && x.none > 0) out.push(plain(` No ${what} is dug in ${x.none === 1 ? periodWords(x.month) : `${numbered(x.none, 'full month')}, the first ${periodWords(x.month)}`}.`));
  return out;
}

/** The run's waste a period as bars, or its coal where it digs no waste: in thousands once any bar is ten thousand. */
export interface OutputBars {
  what: 'Waste' | 'Coal';
  unit: string;
  /** The process whose colour the bars take. */
  process: string;
  values: number[];
}
export function outputBars(view: Pick<Run, 'processes'>, periods: Pick<PeriodsView, 'labels' | 'done'>): OutputBars | null {
  const { waste, coal } = coalAndWaste(view.processes);
  const at = waste.length ? waste : coal;
  if (!at.length) return null;
  const values = periods.labels.map((_, k) => total(at.map((j) => periods.done[j]?.[k] ?? 0)));
  const big = Math.max(...values, 0) >= 10_000;
  const unit = waste.length ? 'BCM' : 't';
  return { what: waste.length ? 'Waste' : 'Coal', unit: big ? `k${unit}` : unit, process: view.processes[at[0]].name, values: big ? values.map((v) => v / 1000) : values };
}
