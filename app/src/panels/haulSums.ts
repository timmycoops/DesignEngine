/**
 * The words and sums behind the Hauls page (decision 0139, DH4): a run's cycle times, climb and truck hours by period, the way
 * one load went as legs and as a side view, what each road is, and the rows an edit writes. Pure, so the app's tests read it
 * without the page.
 */
import type { HaulLegView, HaulMoveView, HaulPeriodsView, HaulRouteView, HaulsBestView, HaulsPageView, HaulsRunView, HaulsSharedView } from '@/bridge';
import { dayWords, fmt, periodWords } from './format.ts';
import { type Rows, type Said, setRow } from './truckSums.ts';

export const ROAD_COLUMNS = ['road', 'from', 'to', 'limit', 'resistance'];
export const SPEED_COLUMNS = ['fleet', 'grade', 'loaded', 'empty'];
/** What a fleet's rows of the trucks table say of its worked-out cycles. */
export const SET_COLUMNS = ['fixed minutes', 'site factor'];
/** Made-up speeds to start from and change: km/h loaded and empty on the flat, up 8 % and down it; and a fleet's fixed minutes and site factor. */
export const FIRST_SPEEDS = [
  ['0', '32', '40'],
  ['8', '14', '26'],
  ['-8', '26', '34'],
] as const;
export const FIRST_SET = { 'fixed minutes': '4.5', 'site factor': '0.85' };

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const plural = (n: number, one: string) => `${fmt(n)} ${one}${n === 1 ? '' : 's'}`;
const total = (xs: readonly number[]) => xs.reduce((a, x) => a + x, 0);
const plain = (words: string) => ({ words });
const strong = (words: string) => ({ words, strong: true });

// ---- A run's hauls ----------------------------------------------------------------------------------------------------

/** As many bars as can be read side by side. */
const MOST_BARS = 60;
/** The finest of a run's periods that can be read as bars. */
export const haulPeriods = (run: HaulsRunView): HaulPeriodsView | null => run.periods.find((p) => p.labels.length <= MOST_BARS) ?? run.periods[run.periods.length - 1] ?? null;

export interface HaulRow {
  label: string;
  loads: number;
  hours: number;
  /** The average cycle in minutes, and the metres a load was lifted; none in a period with no loads, or where it isn't known. */
  minutes: number | null;
  climb: number | null;
}
/** A row a period, for one digger (its place in the run's) or, with none, them all. */
export function haulRows(p: HaulPeriodsView, unit: number | null): HaulRow[] {
  const of = (rows: number[][], k: number) => (unit === null ? total(rows.map((r) => r[k])) : (rows[unit]?.[k] ?? 0));
  return p.labels.map((said, k) => {
    const [loads, hours, climbed] = [of(p.loads, k), of(p.hours, k), of(p.climbed, k)];
    return { label: periodWords(said), loads, hours, minutes: loads > 1e-6 ? (60 * hours) / loads : null, climb: climbed > 1e-6 ? of(p.climb, k) / climbed : null };
  });
}
/** Those periods as one. */
export function haulTotal(p: HaulPeriodsView, unit: number | null): HaulRow {
  const all = (rows: number[][]) => rows.map((r) => [total(r)]);
  return haulRows({ ...p, labels: [''], loads: all(p.loads), hours: all(p.hours), climb: all(p.climb), climbed: all(p.climbed) }, unit)[0];
}

const liftWords = (m: number) => (Math.abs(m) < 0.5 ? 'level' : `${m > 0 ? 'up' : 'down'} ${fmt(Math.abs(m))} m`);

/** What a run's hauls came to, in a few sentences. */
export function haulsLead(run: HaulsRunView): Said {
  const p = haulPeriods(run);
  const t = p && haulTotal(p, null);
  if (!p || !t || t.minutes === null) return [plain('No load it hauled went to a dump.')];
  const out: Said = [plain('A load took '), strong(`${fmt(t.minutes, 1)} minutes`), plain(` there and back on average${t.climb === null ? '' : `, ${liftWords(t.climb)}`}, over `), strong(plural(Math.round(t.loads), 'load')), plain(` and ${fmt(t.hours)} truck hours.`)];
  const rows = haulRows(p, null).filter((r): r is HaulRow & { minutes: number } => r.minutes !== null);
  const [least, most] = [rows.reduce((a, r) => (r.minutes < a.minutes ? r : a)), rows.reduce((a, r) => (r.minutes > a.minutes ? r : a))];
  if (fmt(least.minutes, 1) !== fmt(most.minutes, 1)) out.push(plain(' It was shortest in '), strong(least.label), plain(` at ${fmt(least.minutes, 1)} and longest in `), strong(most.label), plain(` at ${fmt(most.minutes, 1)}.`));
  if (run.typed > 0.5) out.push(plain(run.worked > 0.5 ? ` ${plural(Math.round(run.typed), 'load')} went by a typed cycle time, the rest by the roads.` : ' Every one went by a typed cycle time, none by the roads.'));
  return out;
}

// ---- Against the best --------------------------------------------------------------------------------------------------

export type BestOver = 'whole' | 'months';
export const overs = (b: HaulsBestView): BestOver[] => (b.whole ? ['whole', 'months'] : ['months']);
/** Within this of the best, in per cent, a cleverer pick isn't worth building: Tim's few per cent. */
const CLOSE = 3;
const under = (hours: number, least: number) => (hours > 0 ? (100 * (hours - least)) / hours : 0);

/** How close the run was, in a few sentences. */
export function bestLead(s: HaulsSharedView, over: BestOver): Said {
  const percent = under(s.hours, s.least);
  const how = over === 'whole' ? 'over the whole run' : 'within each month';
  if (percent < 0.05) return [plain(`Its loads took ${fmt(s.hours)} truck hours, and sharing them any other way ${how} `), strong('saves nothing'), plain('.')];
  const out: Said = [plain(`Its loads took ${fmt(s.hours)} truck hours. Shared the best way ${how} they would take `), strong(fmt(s.least)), plain(', '), strong(`${fmt(percent, 1)} % fewer`), plain('.')];
  if (under(s.hours, s.floor) - percent >= 0.05) out.push(plain(` That's the best found: it could be as few as ${fmt(s.floor)}.`));
  out.push(plain(percent <= CLOSE ? ' The way it picks its dumps is close to as good as it could be.' : ' That is worth going after: what would go elsewhere is below.'));
  return out;
}
/** Why a long run is only shared a month at a time. */
export const tooMany = (b: HaulsBestView) => `Each month is shared on its own: this run has ${fmt(b.loads)} loads, and up to ${fmt(b.at_once)} are also shared over the whole run at once, where one month's waste may leave room for another's.`;

export const bestMonths = (b: HaulsBestView) => b.labels.map((said, k) => ({ label: periodWords(said), hours: b.hours[k], least: b.least[k], percent: under(b.hours[k], b.least[k]) }));

/** Where a move goes, and what it saves or, further to make room for another, costs. */
export function moveWords(m: HaulMoveView): { to: string; hours: string } {
  const hours = fmt(Math.abs(m.saved), Math.abs(m.saved) < 10 ? 1 : 0);
  return { to: m.to === m.from ? `another part of ${m.to}` : m.to, hours: m.saved < 0 ? `${hours} more, to make room` : `${hours} fewer` };
}

// ---- The way a load went ----------------------------------------------------------------------------------------------

/** Within this of level, in per cent, a leg is level, as the engine has it. */
const LEVEL = 1;
/** What a leg is, `Main ramp, up 8.0 %`. */
export function legWords(l: Pick<HaulLegView, 'on' | 'road' | 'metres' | 'rise'>): string {
  if (l.on === 'bench') return 'Along the bench';
  if (l.on === 'dump') return 'Along the dump';
  if (l.on === 'ground') return 'Over the ground';
  const grade = l.metres > 0 ? (100 * l.rise) / l.metres : 0;
  const name = l.on === 'ramp' ? 'Rolling ramp' : l.on === 'lifted' ? 'No way out, taken straight up' : (l.road ?? 'Road');
  return `${name}, ${Math.abs(grade) < LEVEL ? 'level' : `${grade > 0 ? 'up' : 'down'} ${fmt(Math.abs(grade), 1)} %`}`;
}

/** How far a way is and how far it climbs. */
export const wayOf = (legs: readonly HaulLegView[]) => ({ metres: total(legs.map((l) => l.metres)), rise: total(legs.map((l) => l.rise)) });
/** `1.5 km each way, up 24 m`; where it comes back another way, that way's length too. */
export function wayWords(r: Pick<HaulRouteView, 'legs' | 'back'>): string {
  const km = (m: number) => `${fmt(m / 1000, 1)} km`;
  const there = wayOf(r.legs);
  return `${km(there.metres)} ${r.back.length ? `there and ${km(wayOf(r.back).metres)} back another way` : 'each way'}, ${liftWords(there.rise)}`;
}

/** The travelling minutes of a way there and back. */
export const travelOf = (r: Pick<HaulRouteView, 'legs' | 'back'>) => total([...r.legs, ...r.back].flatMap((l) => [l.loaded ?? 0, l.empty ?? 0]));

/** The way there from the side: how far along it is and its level at each point, `[metres, RL]`. */
export function sideOf(legs: readonly HaulLegView[]): [number, number][] {
  const out: [number, number][] = [];
  let far = 0;
  for (const l of legs)
    l.points.forEach((p, k) => {
      const was = l.points[k - 1];
      if (was) far += Math.hypot(p[0] - was[0], p[1] - was[1]);
      const last = out[out.length - 1];
      if (!last || last[0] !== far || last[1] !== p[2]) out.push([far, p[2]]);
    });
  return out;
}

/** Every point of a way, there and back, in the order it's gone. */
export const pointsOf = (r: Pick<HaulRouteView, 'legs' | 'back'>) => [...r.legs, ...r.back].flatMap((l) => l.points);

/** What a load was, in a sentence. */
export function routeLead(r: HaulRouteView): Said {
  if (!r.at) return [strong(r.unit), plain(' hauls nothing more to a dump.')];
  return [strong(r.unit), plain(` was on ${r.task} from ${r.at.slice(11)} on ${dayWords(r.at)}, hauled to `), strong(r.dump), plain(` by ${r.fleet}: ${fmt(r.cycle, 1)} minutes a cycle, which wants ${fmt(r.trucks, 1)} trucks.`)];
}
/** Where a typed time was used, what it was and what the roads would make it. */
export function typedWords(r: HaulRouteView): string | null {
  if (r.typed === null) return null;
  return `Its ${fmt(r.cycle, 1)} minutes are typed, on row ${r.typed} of the cycle times.${r.worked === null ? '' : ` By the roads it would be ${fmt(r.worked, 1)}.`}`;
}

// ---- The roads and the speeds -----------------------------------------------------------------------------------------

/** What a road is, beside its row. `alone` where there are others and it meets none of them. */
export function roadWords(roads: HaulsPageView['roads'], row: number): { said: string; alone: boolean } {
  const r = roads[row];
  if (!r) return { said: '', alone: false };
  const alone = roads.length > 1 && r.meets.length === 0;
  const meets = r.meets.length ? `meets ${r.meets.slice(0, 3).join(', ')}${r.meets.length > 3 ? ` and ${fmt(r.meets.length - 3)} more` : ''}` : alone ? 'meets no other road' : '';
  return { said: [`${fmt(r.metres)} m`, r.steepest < 0.05 ? 'level' : `${fmt(r.steepest, 1)} % at its steepest`, meets].filter(Boolean).join(', '), alone };
}

const at = (t: Rows, name: string) => t.columns.findIndex((c) => same(c.name, name));
const row = (t: Rows, values: Record<string, string>) => t.columns.map((c) => Object.entries(values).find(([k]) => same(k, c.name))?.[1] ?? '');
/** The strings of these names as roads, last in the table, those already in it left out. */
export function addRoads(t: Rows, names: readonly string[]): string[][] {
  const has = t.rows.map((r) => r[at(t, 'road')] ?? '');
  const more = names.filter((n, k) => n.trim() && !has.some((h) => same(h, n)) && names.findIndex((m) => same(m, n)) === k);
  return [...t.rows, ...more.map((road) => row(t, { road }))];
}
/** The made-up speeds, for a table with none. */
export const firstSpeeds = (t: Rows): string[][] => (t.rows.length ? t.rows : FIRST_SPEEDS.map(([grade, loaded, empty]) => row(t, { grade, loaded, empty })));
/** A steeper grade than any that fleet has, its speeds those of the steepest to change. */
export function addSpeed(t: Rows, fleet: string): string[][] {
  const [f, g] = [at(t, 'fleet'), at(t, 'grade')];
  const its = t.rows.filter((r) => same(r[f] ?? '', fleet));
  const steepest = its.reduce<string[] | null>((a, r) => (!a || Number(r[g]) > Number(a[g]) ? r : a), null);
  const grade = steepest ? Number(steepest[g]) + 2 : 0;
  return [...t.rows, row(t, { fleet, grade: String(Number.isFinite(grade) ? grade : 0), loaded: steepest?.[at(t, 'loaded')] ?? FIRST_SPEEDS[0][1], empty: steepest?.[at(t, 'empty')] ?? FIRST_SPEEDS[0][2] })];
}
/** What a fleet's rows say of its worked-out cycles: the first that says. */
export function setTo(t: Rows, fleet: string): { fixed: string; factor: string } {
  const f = at(t, 'fleet');
  const [fixed, factor] = SET_COLUMNS.map((c) => t.rows.filter((r) => same(r[f] ?? '', fleet)).map((r) => (r[at(t, c)] ?? '').trim()).find(Boolean) ?? '');
  return { fixed, factor };
}
export { setRow };
