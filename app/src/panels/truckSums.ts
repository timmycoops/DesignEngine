/**
 * The words and sums behind the Trucks page (decision 0136, TH2): a run's trucks by period, what each digger's hours went
 * on, its coal against no limit, what's set but not run, and the rows an edit of the fleets or cycle times writes. Pure, so
 * the app's tests read it without the page.
 */
import type { FleetTries, FleetTry, NoLimitView, PeriodsView, ScheduleResultsView, SteadyTrucks, TrucksPageView } from '@/bridge';
import { periodWords } from './blendSums.ts';
import { fmt } from './format.ts';

/** A setup table's columns and rows, as an edit reads and writes them. */
export interface Rows {
  columns: { name: string }[];
  rows: string[][];
}
export const TRUCK_COLUMNS = ['fleet', 'from', 'trucks', 'calendar', 'waste', 'coal'];
export const CYCLE_COLUMNS = ['unit', 'process', 'where', 'from', 'to', 'minutes'];

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const at = (t: Rows, name: string) => t.columns.findIndex((c) => same(c.name, name));
const cell = (t: Rows, row: string[], name: string) => (row[at(t, name)] ?? '').trim();
const put = (t: Rows, row: string[], values: Record<string, string>) => t.columns.map((c, i) => Object.entries(values).find(([k]) => same(k, c.name))?.[1] ?? row[i] ?? '');
const plural = (n: number, one: string) => `${fmt(n)} ${one}${n === 1 ? '' : 's'}`;

/** Words with some of them strong. */
export type Said = { words: string; strong?: boolean }[];
const strong = (words: string) => ({ words, strong: true });
const plain = (words: string) => ({ words });
export const wordsOf = (said: Said) => said.map((s) => s.words).join('');

// ---- A run's trucks ---------------------------------------------------------------------------------------------------

export type TruckKind = 'by month' | 'by quarter' | 'by year';
export const KIND_WORD: Record<TruckKind, string> = { 'by month': 'month', 'by quarter': 'quarter', 'by year': 'year' };
/** As many bars as can be read side by side. */
const MOST_BARS = 60;

/** The finest of a run's months, quarters and years that can be read as bars. */
export function truckPeriods(periods: readonly PeriodsView[]): PeriodsView | null {
  const kinds: TruckKind[] = ['by month', 'by quarter', 'by year'];
  const its = kinds.map((k) => periods.find((p) => p.what === k)).filter((p): p is PeriodsView => !!p && !!p.trucks);
  return its.find((p) => p.labels.length <= MOST_BARS) ?? its[its.length - 1] ?? null;
}

/** A fleet's trucks in a period: as many as kept every unit going, there, used and short, and their hours. */
export interface TruckRow {
  label: string;
  wanted: number;
  there: number;
  used: number;
  short: number;
  usedHours: number;
  thereHours: number;
}
export function truckRows(p: PeriodsView, fleet: number, limited: boolean): TruckRow[] {
  const t = p.trucks;
  if (!t) return [];
  return p.labels.map((said, k) => {
    const label = periodWords(said);
    const [wanted, there] = [t.wanted[fleet][k] ?? 0, t.trucks[fleet][k] ?? 0];
    const [usedHours, thereHours] = [t.used[fleet][k], t.there[fleet][k]];
    // With the limit off some may be used past what there were: those are the ones short.
    const used = limited ? (thereHours > 0 ? (there * usedHours) / thereHours : 0) : Math.min(wanted, there);
    return { label, wanted, there, used, short: Math.max(0, wanted - used), usedHours, thereHours };
  });
}

/** The one number a fleet holds all the way, or none where it changes. */
export function steadyNumber(rows: readonly TruckRow[]): number | null {
  const there = rows.map((r) => r.there).filter((n) => n > 0);
  return there.length > 0 && there.every((n) => Math.abs(n - there[0]) < 1e-6) ? Math.round(there[0] * 100) / 100 : null;
}

/** How much later one end is than another, in words; `null` hours apart where they're the same. */
export function laterWords(hours: number): string | null {
  const days = hours / 24;
  if (Math.abs(hours) < 0.5) return null;
  const way = hours > 0 ? 'later' : 'sooner';
  if (Math.abs(days) < 1) return `less than a day ${way}`;
  return `${plural(Math.round(Math.abs(days)), 'day')} ${way}`;
}

const DAY = new Intl.DateTimeFormat('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });
/** A schedule's date and time as its day: `2028-01-12 06:00` as `12 Jan 2028`. */
export const dayWords = (stamp: string) => DAY.format(Date.parse(`${stamp.slice(0, 10)}T00:00:00Z`));

/** What a run's trucks came to, in a few sentences. `free` is the schedule with no limit, once it's worked out. */
export function leadWords(r: ScheduleResultsView, fleet: number, periods: PeriodsView, free: Pick<NoLimitView, 'end_hour'> | null): Said {
  const limited = !!r.trucks?.limited;
  const rows = truckRows(periods, fleet, limited);
  const kind = KIND_WORD[periods.what as TruckKind];
  const end = dayWords(r.end);
  if (!limited) {
    const busy = rows.filter((x) => x.wanted > 0);
    if (busy.length === 0) return [plain('The limit is off. It finishes on '), strong(end), plain(', and nothing it dug was loaded into trucks.')];
    const most = busy.reduce((a, x) => (x.wanted > a.wanted ? x : a));
    const least = busy.reduce((a, x) => (x.wanted < a.wanted ? x : a));
    const out: Said = [plain('The limit is off, so every digger has a truck when it needs one. It finishes on '), strong(end)];
    if (fmt(most.wanted) !== fmt(least.wanted)) out.push(plain(', but it swings from '), strong(plural(Math.round(most.wanted), 'truck')), plain(` in ${most.label} to `), strong(fmt(least.wanted)), plain(` in ${least.label}`));
    return [...out, plain('. Turn the limit on to hold one number.')];
  }
  const n = steadyNumber(rows);
  const later = free && laterWords(r.end_hour - free.end_hour);
  const out: Said = n === null ? [plain('With the trucks there are')] : [plain('With a steady '), strong(plural(n, 'truck'))];
  out.push(plain(' it finishes on '), strong(end));
  if (free) out.push(plain(', '), strong(later ?? 'the same day'), plain(later ? ' than with no limit' : ' as with no limit'));
  out.push(plain('. '));
  const full = rows.filter((x) => x.thereHours > 0 && x.usedHours > 0.95 * x.thereHours).length;
  if (full > 0) out.push(plain('The whole fleet is in use for '), strong(`${full} of ${plural(rows.length, kind)}`), plain('. '));
  const waits = r.units.map((unit, u) => ({ unit, hours: (periods.trucks?.waited[u] ?? []).reduce((a, x) => a + x, 0) })).filter((w) => w.hours > 0.5);
  if (waits.length === 0) return [...out, plain('No digger waited.')];
  const most = waits.reduce((a, w) => (w.hours > a.hours ? w : a));
  const all = waits.reduce((a, w) => a + w.hours, 0);
  return waits.length === 1 ? [...out, plain(`${most.unit} waited `), strong(`${fmt(all)} hours`), plain(' for trucks.')] : [...out, plain('Its diggers waited '), strong(`${fmt(all)} hours`), plain(` for trucks, ${most.unit} the most.`)];
}

/** What a unit's operating hours went on over a run. */
export interface HoursRow {
  unit: string;
  digging: number;
  waiting: number;
  /** Walking its deadheads (0141). */
  deadhead: number;
  idle: number;
  said: string;
}
export function hoursRows(r: ScheduleResultsView, periods: PeriodsView, loading: TrucksPageView['loading']): HoursRow[] {
  const total = (v: readonly number[] | undefined) => (v ?? []).reduce((a, x) => a + x, 0);
  return r.units.map((unit, u) => {
    const [digging, waiting] = [total(periods.worked[u]), total(periods.trucks?.waited[u])];
    const deadhead = total(periods.deadhead?.[u]);
    const idle = Math.max(0, total(periods.operating[u]) - digging - waiting - deadhead);
    const its = loading.filter((l) => same(l.unit, unit));
    const share = digging + waiting > 0 ? (100 * waiting) / (digging + waiting) : 0;
    const said = waiting > 0.5 ? `${fmt(share)}% of its time on blocks` : its.length === 0 ? 'loads no trucks' : !r.trucks?.limited ? 'no waiting, the limit is off' : its.every((l) => l.load === 'coal') ? 'coal goes first: no waiting' : 'no waiting';
    return { unit, digging, waiting, deadhead, idle, said };
  });
}

/** Tonnes dug so far at each clock hour, from the start. */
export type SoFar = [number, number][];
function soFar(edges: readonly number[], end: number, done: readonly (readonly number[])[]): SoFar {
  let sum = 0;
  const out: SoFar = [[0, 0]];
  // A month's coal is there at its end, or at the schedule's where that's within it.
  for (let k = 0; k < (done[0]?.length ?? 0); k++) {
    sum += done.reduce((a, d) => a + d[k], 0);
    out.push([Math.min(edges[k + 1] ?? end, end), sum]);
  }
  return out;
}
/** A run's coal and the coal with no limit, so far and in the first six months. None where nothing loads coal. */
export function coalAgainst(r: ScheduleResultsView, free: NoLimitView, loading: TrucksPageView['loading']): { run: SoFar; free: SoFar; six: [number, number]; months: number } | null {
  const month = r.periods.find((p) => p.what === 'by month');
  const coal = [...new Set(loading.filter((l) => l.load === 'coal').map((l) => l.process.toLowerCase()))];
  const of = (names: readonly string[]) => names.flatMap((n, k) => (coal.includes(n.toLowerCase()) ? [k] : []));
  const [mine, its] = [of(r.processes.map((p) => p.name)), of(free.processes)];
  if (!month || mine.length === 0 || its.length === 0) return null;
  const months = Math.min(6, Math.max(month.labels.length, free.labels.length));
  const first = (done: readonly (readonly number[])[]) => done.reduce((a, d) => a + d.slice(0, months).reduce((b, x) => b + x, 0), 0);
  const [run, no] = [mine.map((k) => month.done[k]), its.map((k) => free.done[k])];
  return { run: soFar(month.edges, r.end_hour, run), free: soFar(free.edges, free.end_hour, no), six: [first(run), first(no)], months };
}
/** The first months' coal in words: `4.81 Mt against 6.32 with no limit, 1.51 Mt less`. */
export function sixWords([run, free]: [number, number]): Said {
  const mt = (t: number) => fmt(t / 1e6, 2);
  const less = free - run;
  return [strong(`${mt(run)} Mt`), plain(` against ${mt(free)} with no limit, ${Math.abs(less) < 5_000 ? 'the same' : `${mt(Math.abs(less))} Mt ${less > 0 ? 'less' : 'more'}`}`)];
}

// ---- What's set, not run yet ------------------------------------------------------------------------------------------

export const SHARE_WORDS = { soonest: 'the waste needed soonest first', evenly: 'all the waste diggers evenly' };
/** What a run isn't by any more, a few words each; none where it's as it's set. `table` is the Trucks table's name. */
export function changedWords(set: { truck_limit: boolean; truck_share: 'soonest' | 'evenly' }, ran: ScheduleResultsView['trucks'], stale: string | null, table: string): string[] {
  if (!stale) return [];
  const out: string[] = [];
  if (ran && ran.limited !== set.truck_limit) out.push(`the limit is ${set.truck_limit ? 'on' : 'off'}`);
  if (ran && set.truck_limit && ran.limited && ran.share !== set.truck_share) out.push(`trucks go to ${SHARE_WORDS[set.truck_share]}`);
  // The limit and the share mark the Trucks table changed too, so that's only said where neither is what changed.
  const other = stale.replace(/ ha(s|ve) changed since$/, '');
  return out.length && other === table ? out : [...out, other];
}

/** Blocks with no cycle time in a sentence. */
export function missingWords(m: TrucksPageView['missing'][number]): string {
  return `${m.process} has no cycle time on ${plural(m.blocks, 'block')}${m.from ? ` from ${dayWords(m.from)}` : ''}${m.place ? `: ${m.place.replaceAll('; ', ', ')}` : ''}${m.units.length ? `, dug by ${m.units.join(', ')}` : ''}.`;
}

// ---- The fleets -------------------------------------------------------------------------------------------------------

export interface FleetSheet {
  name: string;
  calendar: string;
  waste: string;
  coal: string;
  /** How many from each day, first to last: its row of the table (from 0), the day (empty, the start) and the trucks. */
  dates: { row: number; from: string; trucks: string }[];
}
export function fleetsOf(t: Rows): FleetSheet[] {
  const out: FleetSheet[] = [];
  t.rows.forEach((r, row) => {
    const name = cell(t, r, 'fleet');
    let f = out.find((x) => same(x.name, name));
    if (!f) out.push((f = { name, calendar: '', waste: '', coal: '', dates: [] }));
    for (const k of ['calendar', 'waste', 'coal'] as const) f[k] ||= cell(t, r, k);
    f.dates.push({ row, from: cell(t, r, 'from'), trucks: cell(t, r, 'trucks') });
  });
  out.forEach((f) => f.dates.sort((a, b) => a.from.localeCompare(b.from)));
  return out;
}
/** The number a fleet is set to hold all the way, none where it changes or isn't a whole number. */
export const setNumber = (f: FleetSheet): number | null => (f.dates.length === 1 && !f.dates[0].from && /^\d+$/.test(f.dates[0].trucks) ? Number(f.dates[0].trucks) : null);

const ofFleet = (t: Rows, r: string[], name: string) => same(cell(t, r, 'fleet'), name);
export const setRow = (t: Rows, row: number, values: Record<string, string>) => t.rows.map((r, k) => (k === row ? put(t, r, values) : r));
/** What a fleet is, the same on each of its rows. */
export const setFleet = (t: Rows, name: string, values: Record<string, string>) => t.rows.map((r) => (ofFleet(t, r, name) ? put(t, r, values) : r));
export const removeFleet = (t: Rows, name: string) => t.rows.filter((r) => !ofFleet(t, r, name));
/** A year on from a fleet's last date, or from the schedule's start: the same number, to change. */
export function addDate(t: Rows, f: FleetSheet, start: string): string[][] {
  const last = f.dates[f.dates.length - 1];
  const d = new Date(`${(last.from || start).slice(0, 10)}T00:00:00Z`);
  d.setUTCFullYear(d.getUTCFullYear() + 1);
  const row = put(t, t.columns.map(() => ''), { fleet: f.name, from: d.toISOString().slice(0, 10), trucks: last.trucks });
  const to = last.row + 1;
  return [...t.rows.slice(0, to), row, ...t.rows.slice(to)];
}
/** A fleet at one number from start to finish, in place of its dates. */
export function holdSteady(t: Rows, f: FleetSheet, n: number): string[][] {
  const first = Math.min(...f.dates.map((d) => d.row));
  return t.rows.flatMap((r, k) => (k === first ? [put(t, r, { from: '', trucks: String(n), calendar: f.calendar, waste: f.waste, coal: f.coal })] : ofFleet(t, r, f.name) ? [] : [r]));
}
/** Another fleet, by the first name nothing has. */
export function addFleet(t: Rows, calendar: string): string[][] {
  const names = fleetsOf(t).map((f) => f.name.toLowerCase());
  let k = names.length + 1;
  while (names.includes(`fleet ${k}`)) k++;
  return [...t.rows, put(t, t.columns.map(() => ''), { fleet: `Fleet ${k}`, trucks: '10', calendar })];
}

/** What a calendar gives of a truck's hours at its start: `87% available, 82% used`. */
export function calendarWords(t: Rows | null, name: string): string {
  const row = t?.rows.filter((r) => !name.trim() || same(cell(t, r, 'calendar'), name)).sort((a, b) => cell(t, a, 'from').localeCompare(cell(t, b, 'from')))[0];
  if (!t || !row) return '';
  const said = [
    [cell(t, row, 'availability'), 'available'],
    [cell(t, row, 'utilisation'), 'used'],
  ].filter(([w]) => w);
  return said.map(([w, what]) => `${w}% ${what}`).join(', ');
}

/** A unit's place in line as its list offers it: its own numbers beside what it digs gives it. */
export function placesFor(load: 'waste' | 'coal', own: string): [string, string][] {
  const usual = load === 'coal' ? '1' : '2';
  const words: Record<string, string> = { 0: '0, before coal', 1: '1, coal', 2: '2, waste', 3: '3, after waste' };
  const its = Object.entries(words).map(([n, w]): [string, string] => [n === usual ? '' : n, w]);
  if (own === usual) return its.map(([n, w]) => [n === '' ? own : n, w]);
  return its.some(([n]) => n === own) ? its : [...its, [own, own]];
}

// ---- The steady number ------------------------------------------------------------------------------------------------

export const WITHINS = ['3', '7', '14', '30'] as const;
export type Within = (typeof WITHINS)[number];
/** Days later against trucks held all the way, for the numbers that dig everything no limit does. */
export const steadyLine = (s: SteadyTrucks | null): [number, number][] => (s?.tried ?? []).filter((t) => t.undone === 0).map((t) => [t.trucks, Math.max(0, t.later)]);
/** Whether the number a fleet is set to was left out of those tried, and can be: none is never tried. */
export const leftOut = (s: SteadyTrucks | null, set: number | null) => !!s && set !== null && set >= 1 && !s.tried.some((t) => t.trucks === set);
export const fewestIn = (s: SteadyTrucks | null, within: Within) => s?.fewest.find((f) => f.days === Number(within))?.trucks ?? null;
/** A finish against no limit's, a number tried: `3 days later`, `the same day`. */
export const triedWords = (t: Pick<FleetTry, 'undone' | 'later'>) => (t.undone > 0 ? `leaves ${plural(t.undone, 'task')} not done` : (laterWords(t.later * 24) ?? 'the same day'));

// ---- Trying a fleet ---------------------------------------------------------------------------------------------------

/** How many numbers of trucks are tried at once, and the most trucks one may be. */
const TRIED = 5;
const MOST_TRUCKS = 1000;

/** What the two boxes start as: two steps of about a tenth either side of what the fleet starts with, so it's tried too. */
export function firstSizes(f: FleetSheet): { from: string; to: string } {
  const now = Math.round(Number(f.dates[0]?.trucks)) || 0;
  if (now < 1) return { from: '', to: '' };
  const step = Math.max(1, Math.round(now / 10));
  const from = Math.max(1, now - 2 * step);
  return { from: String(from), to: String(from + 4 * step) };
}
/** Whole numbers of trucks evenly from the fewest to the most typed, or why there are none. */
export function sizesBetween(from: string, to: string): { sizes: number[] } | { why: string } {
  const [a, b] = [from, to].map((w) => (/^\d+$/.test(w.trim()) ? Number(w) : Number.NaN));
  if (Number.isNaN(a) || Number.isNaN(b)) return { why: 'Type the fewest and the most trucks to try, whole numbers.' };
  if (a < 1) return { why: 'The fewest is 1 truck.' };
  if (b > MOST_TRUCKS) return { why: `The most is ${fmt(MOST_TRUCKS)} trucks.` };
  if (b < a) return { why: 'The second number is less than the first.' };
  return { sizes: [...new Set(Array.from({ length: TRIED }, (_, k) => Math.round(a + ((b - a) * k) / (TRIED - 1))))] };
}
const COUNTS = ['no fleets', 'one fleet', 'two fleets', 'three fleets', 'four fleets', 'five fleets'];
export const tryButton = (asked: { sizes: number[] } | { why: string }) => `Try ${COUNTS['sizes' in asked ? asked.sizes.length : TRIED]}`;
/** What the numbers tried stand in for, where the fleet's changes by date; empty where it holds one. */
export function standsIn(f: FleetSheet): string {
  if (f.dates.length < 2) return '';
  return `Each is held from start to finish, in place of ${f.dates.map((d, k) => `${d.trucks}${k ? ` from ${dayWords(d.from)}` : ''}`).join(', then ')}.`;
}

const monthsWords = (months: number) => (months === 1 ? 'the first month' : `the first ${months} months`);
const mt = (t: number | null) => (t === null ? '\u2013' : fmt(t / 1e6, 2));
/** Under this a change of coal reads as none, as it would in Mt to two places. */
const NO_COAL = 5_000;
const signed = (t: number) => (Math.abs(t) < NO_COAL ? 'same' : `${t < 0 ? '\u2212' : '+'}${mt(Math.abs(t))}`);

export interface TryRow {
  key: string;
  words: string;
  /** No limit's, then a number of trucks each. */
  cells: string[];
  strong?: boolean;
  /** The first of what one more truck does. */
  next?: boolean;
}
export function fleetRows(t: FleetTries): TryRow[] {
  const all: FleetTry[] = [t.no_limit, ...t.tries];
  const row = (key: string, words: string, of: (x: FleetTry) => string, free: string | null, more: Partial<TryRow> = {}): TryRow => ({ key, words, cells: all.map((x) => (x.trucks === null && free !== null ? free : of(x))), ...more });
  const coal = t.no_limit.coal;
  return [
    row('finish', 'Finishes', (x) => dayWords(x.finish), null, { strong: true }),
    row('later', 'Against no limit', triedWords, ''),
    ...(coal === null ? [] : [row('coal', `Coal in ${monthsWords(t.months)}, Mt`, (x) => mt(x.coal), null, { strong: true }), row('less', 'Against no limit', (x) => signed((x.coal ?? 0) - coal), '')]),
    row('waited', 'Hours diggers waited', (x) => fmt(x.waited), '\u2013'),
    row('used', 'Truck hours used', (x) => (x.used === null ? '\u2013' : `${fmt(100 * x.used)}%`), '\u2013'),
    row('sooner', 'One more truck finishes', (x) => (x.sooner === null ? '\u2013' : (laterWords(-24 * x.sooner) ?? 'the same day')), '', { next: true }),
    ...(coal === null ? [] : [row('more', 'and its coal, Mt', (x) => (x.more_coal === null ? '\u2013' : signed(x.more_coal)), '')]),
  ];
}
/** What the next truck does at the fewest tried, and the first of them it does nothing at. */
export function fleetWords(t: FleetTries): string {
  const does = (x: FleetTry): string | null => {
    if (x.sooner === null) return null;
    const coal = x.more_coal !== null && Math.abs(x.more_coal) >= NO_COAL ? `${mt(Math.abs(x.more_coal))} Mt ${x.more_coal > 0 ? 'more' : 'less'} coal in ${monthsWords(t.months)}` : '';
    const days = laterWords(-24 * x.sooner);
    if (!coal) return days;
    return days ? `${days}, with ${coal}` : `the same day with ${coal}`;
  };
  const trucks = (n: number | null) => plural(n ?? 0, 'truck');
  const out: string[] = [];
  const short = t.tries.filter((x) => x.undone > 0);
  if (short.length) out.push(`${short.map((x) => x.trucks).join(', ')} ${short.length === 1 && short[0].trucks === 1 ? 'truck leaves' : 'trucks leave'} work not done.`);
  const first = t.tries.find((x) => x.sooner !== null);
  const least = first && does(first);
  if (first && least) out.push(`With ${trucks(first.trucks)}, one more finishes it ${least}.`);
  // From where every number after it does nothing too.
  const from = t.tries.findIndex((_, k) => t.tries.slice(k).every((x) => x.sooner !== null && !does(x)));
  if (from >= 0) out.push(from === 0 ? `From ${trucks(t.tries[0].trucks)} up, one more changes nothing.` : `By ${fmt(t.tries[from].trucks ?? 0)}, one more changes nothing.`);
  return out.join(' ');
}

// ---- The cycle times --------------------------------------------------------------------------------------------------

/** What a cycles row gives a time to, in words. */
export function fitsWords(f: TrucksPageView['rows'][number] | undefined): string {
  if (!f) return '';
  if (f.blocks === 0) return 'Nothing: a row above fits first, or no block is there';
  const [a, b] = [f.least, f.most].map((m) => (m === null ? '' : fmt(m, 1)));
  return `${plural(f.blocks, 'block')}${a && a !== b ? `, ${a} to ${b} min` : ''}`;
}
/** A row last in the table for blocks with none, its minutes as typed. */
export const addCycle = (t: Rows, m: { process: string; from: string | null; place: string | null } | null, minutes: string) => [...t.rows, put(t, t.columns.map(() => ''), { process: m?.process ?? '', where: m?.place ?? '', from: m?.from ?? '', minutes })];
