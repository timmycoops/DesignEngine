/**
 * The words and sums beside the pit on Play (decision 0149): what the period at the date digs, by the model's own process
 * names, how busy each unit is in it, and which processes and reporting fields are shown. Pure, so the app's tests read them.
 */
import type { PeriodsView, ScheduleResultsView } from '@/bridge';
import { bigWords, fmt, listed, periodWords, unitName } from './format.ts';
import { busy } from './schedulePeriods.ts';
import type { Said } from './truckSums.ts';

const plain = (words: string) => ({ words });
const strong = (words: string) => ({ words, strong: true });

type Run = Pick<ScheduleResultsView, 'processes' | 'units'>;
type Period = Pick<PeriodsView, 'what' | 'labels' | 'done' | 'worked' | 'operating'>;

/** What the panel leaves out, as the Show menu keeps it: a process or a reporting field by name. */
export const hideKey = (kind: 'process' | 'field' | 'measure', name: string) => `${kind}:${name.trim().toLowerCase()}`;

/** An amount in its unit: tonnes and volumes short, as the other pages open, anything else in full. */
export function amountSaid(v: number, unit: string): string {
  const u = unit.trim().toLowerCase();
  if (u === 't' || u === 'tonnes') return bigWords(v, 't');
  if (u === 'bcm' || u === 'm3' || u === 'm³') return bigWords(v, 'BCM');
  return `${fmt(v)} ${unitName(unit)}`.trim();
}

const SPAN: Record<string, string> = { 'by shift': 'shift', 'by day': 'day', 'by week': 'week', 'by month': 'month', 'by quarter': 'quarter', 'by year': 'year' };
const MOST_UNITS = 4;
/** At or over this share of its hours a unit is busy throughout. */
const ALL = 0.995;

/** What the period digs of each process shown, then how busy its units are: each by name where they're few. */
export function playLead(view: Run, periods: Period, pick: number, hidden: ReadonlySet<string>): Said {
  const span = SPAN[periods.what] ?? 'period';
  const out: Said = [plain('In '), strong(periodWords(periods.labels[pick] ?? '')), plain(': ')];
  const shown = view.processes.flatMap((p, k) => (hidden.has(hideKey('process', p.name)) ? [] : [{ p, done: periods.done[k]?.[pick] ?? 0 }]));
  const dug = shown.filter((s) => s.done > 0);
  if (!shown.length) out.push(plain('no process is ticked under Show.'));
  else if (!dug.length) out.push(plain(`${listed(shown.map((s) => s.p.name))} ${shown.length === 1 ? 'does' : 'do'} nothing.`));
  else {
    dug.forEach((s, i) => out.push(plain(i ? ', ' : ''), strong(`${s.p.name} ${amountSaid(s.done, s.p.unit)}`)));
    out.push(plain('.'));
  }
  const units = view.units.flatMap((name, k) => {
    const share = busy(periods.worked[k]?.[pick] ?? 0, periods.operating[k]?.[pick] ?? 0);
    return share === null ? [] : [{ name, share }];
  });
  if (units.length && units.length <= MOST_UNITS) {
    const said = units.map((u) => `${u.name} is ${u.share >= ALL ? `busy all ${span}` : u.share <= 0 ? 'idle' : `busy ${Math.round(u.share * 100)} % of it`}`);
    out.push(plain(` ${said.join('; ')}.`));
  } else if (units.length) {
    const least = units.reduce((a, u) => (u.share < a.share ? u : a));
    const full = units.filter((u) => u.share >= ALL).length;
    out.push(plain(` ${fmt(full)} of ${fmt(units.length)} units are busy all ${span}${least.share < ALL ? `; ${least.name} is the least, at ${Math.round(least.share * 100)} %` : ''}.`));
  }
  return out.filter((s) => s.words);
}

const KEY = 'zd.play.hidden';
type Store = Pick<Storage, 'getItem' | 'setItem'>;
const all = (storage: Store): Record<string, string[]> => {
  try {
    const held = JSON.parse(storage.getItem(KEY) ?? '{}');
    return held && typeof held === 'object' ? held : {};
  } catch {
    return {};
  }
};
/** What a schedule's panel leaves out on this machine, kept between visits; nothing at first. */
export const hiddenOf = (schedule: string, storage: Store = localStorage): Set<string> => new Set(Array.isArray(all(storage)[schedule]) ? all(storage)[schedule] : []);
export function keepHidden(schedule: string, hidden: ReadonlySet<string>, storage: Store = localStorage): void {
  const { [schedule]: _, ...rest } = all(storage);
  storage.setItem(KEY, JSON.stringify(hidden.size ? { ...rest, [schedule]: [...hidden] } : rest));
}
