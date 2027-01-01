/**
 * What the plant's run comes to on the Blend page (decision 0135, CB4), kept free of React: what held it back each period,
 * its ROM and product piles over a period or the run, the pile with more than it has room for, the mass balance, and the
 * Stockpiles table's rows. Every tonne is one the engine wrote; only sums and words are made here.
 */
import type { BlendRun, BlendView } from '@/bridge';
import { oneOf, type Rows, togetherOf, when } from './blendSums.ts';
import { capital, counted, dayWords, kt, periodWords } from './format.ts';
import type { Said } from './truckSums.ts';

/** Under a tonne on a pile is a solver's rounding. */
const EMPTY = 1;
const alike = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

export const HELD_WORDS: Record<string, string> = { Hours: 'the plant ran every hour it had', Coal: 'it washed all it could make product of, then waited', Trains: 'product piles full, waiting for trains', Kept: "coal kept for later, when it's worth more" };

/** The runs of a period, or of all of them; a blend's periods before the plant starts have none. */
const runsOf = (view: BlendView, at: number | null): BlendRun[] => (at === null ? view.periods : view.periods.slice(at, at + 1)).flatMap((p) => p.run ?? []);

export interface RunSum {
  hours: number;
  could: number;
  washed: number;
  railed: number;
  /** Washed over what its hours allow, a percentage; none with no hours. */
  used: number | null;
}
export function runSum(view: BlendView, at: number | null): RunSum | null {
  const runs = runsOf(view, at);
  if (!runs.length) return null;
  const add = (of: (r: BlendRun) => number) => runs.reduce((a, r) => a + of(r), 0);
  const [could, washed] = [add((r) => r.could_wash), add((r) => r.washed)];
  return { hours: add((r) => r.hours), could, washed, railed: add((r) => r.railed), used: could > 0 ? (100 * washed) / could : null };
}

export interface PileSum {
  kind: string;
  name: string;
  start: number;
  into: number;
  out: number;
  end: number;
  room: number | null;
  /** The most on it at a period's end, and what's on it at each. */
  most: number;
  ends: number[];
}
/** The piles of a kind over a period, or over the run: what's on one isn't added up, only what goes on and comes off. */
export function pilesOf(view: BlendView, at: number | null, kind: 'ROM' | 'Product'): PileSum[] {
  const out: PileSum[] = [];
  for (const run of runsOf(view, at))
    for (const p of run.piles.filter((x) => x.kind === kind)) {
      const have = out.find((x) => x.name === p.name);
      if (!have) out.push({ ...p, most: p.end, ends: [p.end] });
      else {
        have.into += p.into;
        have.out += p.out;
        have.end = p.end;
        have.most = Math.max(have.most, p.end);
        have.ends.push(p.end);
      }
    }
  return out;
}
export const overRoom = (tonnes: number, room: number | null) => room !== null && tonnes > room + EMPTY;

/** The ROM piles with more coal than they've room for, each from when and by how much at most. */
export function overWords(view: BlendView): string {
  const periods = view.periods.filter((p) => p.run);
  return pilesOf(view, null, 'ROM')
    .flatMap((p) => {
      const first = p.ends.findIndex((t) => overRoom(t, p.room));
      return first < 0 ? [] : [`${p.name || 'the coal'} from ${periodWords(periods[first].label)}, by up to ${kt(p.most - (p.room as number))}`];
    })
    .join('; ');
}

/** What the Stockpiles sheet opens with (0149): the ROM piles that overfill, when the first does and the worst; or the fullest. */
export function pilesLead(view: BlendView): Said {
  const periods = view.periods.filter((p) => p.run);
  const piles = pilesOf(view, null, 'ROM');
  if (!piles.length) return [];
  const called = (p: PileSum) => p.name || 'The ROM pile';
  const end = `at a ${oneOf(view.state.by)}'s end`;
  const over = piles.filter((p) => overRoom(p.most, p.room));
  if (over.length) {
    const first = Math.min(...over.map((p) => p.ends.findIndex((t) => overRoom(t, p.room))));
    const worst = over.reduce((a, p) => (p.most - (p.room as number) > a.most - (a.room as number) ? p : a));
    const how = `${kt(worst.most)} ${end}, with room for ${kt(worst.room as number)}.`;
    const since = periodWords(periods[first].label);
    if (piles.length === 1) return [{ words: `${called(worst)} ` }, { words: 'overfills', strong: true }, { words: `, first in ${since}: ${how}` }];
    const few = over.length === piles.length ? (piles.length === 2 ? 'Both' : `All ${counted(piles.length)}`) : `${capital(counted(over.length))} of the ${counted(piles.length)}`;
    if (over.length === 1) return [{ words: `${few} ROM piles ` }, { words: 'overfills', strong: true }, { words: ': ' }, { words: worst.name, strong: true }, { words: `, first in ${since}, ${how}` }];
    return [{ words: `${few} ROM piles ` }, { words: 'overfill', strong: true }, { words: `, the first in ${since}. ` }, { words: worst.name, strong: true }, { words: ` is the worst: ${how}` }];
  }
  const roomed = piles.some((p) => p.room !== null);
  // Where some have a room the fullest is by its share of it; with none, the most on one.
  const full = (p: PileSum) => (roomed ? (p.room ? p.most / p.room : 0) : p.most);
  const most = piles.reduce((a, p) => (full(p) > full(a) ? p : a));
  if (most.most <= EMPTY) return [{ words: 'No coal waits for the plant.', strong: true }, { words: ` Every ROM pile is empty at each ${oneOf(view.state.by)}'s end.` }];
  if (!roomed) return [{ words: piles.length === 1 ? 'The ROM pile has no limit. It holds ' : 'No ROM pile has a limit. The most on one is ' }, { words: kt(most.most), strong: true }, { words: `${piles.length === 1 ? ' at most' : `, on ${most.name}`}, at the end of ${periodWords(periods[most.ends.indexOf(most.most)].label)}.` }];
  return [{ words: piles.length === 1 ? 'The ROM pile holds its coal.' : 'Every ROM pile holds its coal.', strong: true }, { words: ` ${piles.length === 1 ? 'The most on it is' : `${most.name} is the fullest,`} ${kt(most.most)} ${end}, with room for ${kt(most.room as number)}.` }];
}

const romOf = (run: BlendRun) => run.piles.filter((p) => p.kind === 'ROM').reduce((a, p) => a + p.end, 0);

/** What the run comes to in a few sentences: what holds the plant back, the most coal waiting, and how it ends. Coal kept
 * for later is left out where what the plan is worth has said it. */
export function leadWords(view: BlendView, saysKept = true): string {
  const at = view.periods.filter((p) => p.run) as (BlendView['periods'][number] & { run: BlendRun })[];
  if (!at.length) return '';
  const by = oneOf(view.state.by);
  const s = (n: number) => `${by}${n === 1 ? '' : 's'}`;
  const held = (h: string) => at.filter((p) => p.run.held === h).length;
  const [hours, trains, kept] = [held('Hours'), held('Trains'), held('Kept')];
  const waits = trains ? `, and waits for trains in ${trains}` : '';
  const out = [hours === at.length && at.length > 1 ? `The plant is short of hours every ${by}.` : hours ? `The plant is short of hours in ${hours} of ${at.length} ${s(at.length)}${waits}.` : trains ? `The plant is never short of hours, and waits for trains in ${trains} of ${at.length} ${s(at.length)}.` : 'The plant is never short of hours.'];
  if (kept && saysKept) out.push(`It keeps coal for later, when it's worth more, in ${kept} of ${at.length} ${s(at.length)}.`);
  const most = at.reduce((a, p) => (romOf(p.run) > romOf(a.run) ? p : a));
  if (romOf(most.run) > EMPTY) out.push(`The most coal waiting is ${kt(romOf(most.run))}, at the end of ${periodWords(most.label)}.`);
  const last = at[at.length - 1];
  const dug = at.findLastIndex((p) => p.run.piles.some((x) => x.kind === 'ROM' && x.into > EMPTY));
  const past = at.length - 1 - dug;
  const [coal, product] = [romOf(last.run), last.run.piles.filter((p) => p.kind === 'Product').reduce((a, p) => a + p.end, 0)];
  const left = [coal > EMPTY ? `${kt(coal)} of coal` : '', product > EMPTY ? `${kt(product)} of product` : ''].filter(Boolean).join(' and ');
  if (dug >= 0 && past > 0) out.push(`It runs on ${past} ${s(past)} past the last coal dug, to ${periodWords(last.label)}, ${left ? `and leaves ${left} on the piles` : 'until the piles are empty'}.`);
  else out.push(left ? `${left[0].toUpperCase()}${left.slice(1)} is still on the piles at the end.` : 'Nothing is left on the piles at the end.');
  return out.join(' ');
}

export interface BalanceRow {
  what: string;
  tonnes: number;
  /** A percentage; none where no moistures are given, or for water itself. */
  moisture: number | null;
  solids: number | null;
  water: number | null;
}
export interface BalanceSum {
  into: BalanceRow[];
  out: BalanceRow[];
  all: { into: BalanceRow; out: BalanceRow };
  /** Whether moistures were given, so solids and water are told apart. */
  wet: boolean;
  /** Tonnes, and solids, in less out. */
  apart: number;
  ok: boolean;
}
const [START, END] = ['ROM piles at the start', 'ROM piles at the end'];
/** Every tonne in and out over a period or the run: the piles as they were at its start and its end, the rest added up. */
export function balanceOf(view: BlendView, at: number | null): BalanceSum | null {
  const runs = runsOf(view, at);
  if (!runs.length) return null;
  const wet = runs.every((r) => r.balance.every((b) => b.water !== null));
  const side = (name: 'In' | 'Out') => {
    const rows: BalanceRow[] = [];
    runs.forEach((run, n) => {
      for (const b of run.balance.filter((x) => x.side === name)) {
        if ((name === 'In' && b.what === START && n > 0) || (name === 'Out' && b.what === END && n < runs.length - 1)) continue;
        const have = rows.find((r) => r.what === b.what);
        if (!have) rows.push({ what: b.what, tonnes: b.tonnes, moisture: null, solids: b.solids, water: b.water });
        else {
          have.tonnes += b.tonnes;
          have.solids = have.solids === null || b.solids === null ? null : have.solids + b.solids;
          have.water = have.water === null || b.water === null ? null : have.water + b.water;
        }
      }
    });
    for (const r of rows) r.moisture = r.water === null || r.tonnes <= EMPTY || (r.solids ?? 0) <= EMPTY ? null : (100 * r.water) / r.tonnes;
    const add = (of: (r: BalanceRow) => number) => rows.reduce((a, r) => a + of(r), 0);
    return { rows, all: { what: name === 'In' ? 'All in' : 'All out', tonnes: add((r) => r.tonnes), moisture: null, solids: wet ? add((r) => r.solids ?? 0) : null, water: wet ? add((r) => r.water ?? 0) : null } };
  };
  const [into, out] = [side('In'), side('Out')];
  // What was in at its first period's start is found only there, so a run's product piles stay out: made is out.
  const apart = Math.max(Math.abs(into.all.tonnes - out.all.tonnes), Math.abs((into.all.solids ?? 0) - (out.all.solids ?? 0)));
  return { into: into.rows, out: out.rows, all: { into: into.all, out: out.all }, wet, apart, ok: apart <= Math.max(1, into.all.tonnes * 1e-6) };
}

/** A period's shut days, `1 to 10 Jul 2027`. */
export function shutWords(shut: readonly (readonly [string, string])[]): string {
  return shut
    .map(([a, b]) => {
      if (a === b) return dayWords(when(a));
      const [from, to] = [dayWords(when(a)), dayWords(when(b))];
      return from.slice(from.indexOf(' ')) === to.slice(to.indexOf(' ')) ? `${from.split(' ')[0]} to ${to}` : `${from} to ${to}`;
    })
    .join(', ');
}

// ---- Hours ---------------------------------------------------------------------------------------------------------------

const column = (t: Rows, name: string) => t.columns.findIndex((c) => alike(c.name, name));
const cell = (t: Rows, r: number, name: string) => (t.rows[r]?.[column(t, name)] ?? '').trim();

export interface HoursADay {
  hours: number;
  availability: number;
  utilisation: number;
  count: number;
  /** Hours run a day. */
  run: number;
  /** Other dates its hours change from. */
  changes: number;
}
/** The calendars of a table, each once. */
export const calendarsIn = (t: Rows | null): string[] => (t ? t.rows.map((_, r) => cell(t, r, 'calendar')).filter((w, k, all) => all.findIndex((x) => alike(x, w)) === k) : []);
/** The calendar a plant runs on: the one it names, or the only one there is. */
export function calendarOf(t: Rows | null, named: string): string | null {
  const all = calendarsIn(t);
  return named.trim() ? (all.find((c) => alike(c, named)) ?? null) : all.length === 1 ? all[0] : null;
}
/** What a calendar gives a day, by the row in force on a day (its first where the day's before them all), its
 * shares percentages. */
export function hoursOf(t: Rows | null, calendar: string, day: string): HoursADay | null {
  const name = calendarOf(t, calendar);
  if (!t || name === null) return null;
  const rows = t.rows.map((_, r) => r).filter((r) => alike(cell(t, r, 'calendar'), name) && cell(t, r, 'hours') !== '').sort((a, b) => cell(t, a, 'from').localeCompare(cell(t, b, 'from')));
  if (!rows.length) return null;
  const r = rows.findLast((x) => cell(t, x, 'from') <= day) ?? rows[0];
  const share = (w: string) => (w === '' ? 1 : Number(w) / 100);
  const [hours, availability, utilisation] = [Number(cell(t, r, 'hours')), share(cell(t, r, 'availability')), share(cell(t, r, 'utilisation'))];
  const count = cell(t, r, 'count') === '' ? 1 : Number(cell(t, r, 'count'));
  const run = hours * availability * utilisation * count;
  return Number.isFinite(run) ? { hours, availability, utilisation, count, run, changes: rows.length - 1 } : null;
}
export function hoursWords(h: HoursADay): string {
  const pc = (x: number) => `${Math.round(x * 1000) / 10} %`;
  return `${h.hours} h a day, ${pc(h.availability)} available, ${pc(h.utilisation)} used${h.count === 1 ? '' : `, times ${h.count}`}: ${h.run.toFixed(1)} h a day${h.changes ? '. It changes with the date' : ''}`;
}

/** The downtime that shuts the plant: rows naming its calendar, or the plant itself. */
export function shutdownsOf(t: Rows | null, calendar: string): string[] {
  if (!t) return [];
  return t.rows.flatMap((_, r) => {
    const who = cell(t, r, 'who');
    if (!who || !(alike(who, 'Plant') || (calendar && alike(who, calendar)))) return [];
    const [from, to, hours, why] = ['from', 'to', 'hours', 'reason'].map((c) => cell(t, r, c));
    return [`${shutWords([[from, to]])}${hours ? `, ${hours} h a day` : ''}${why ? `, ${why}` : ''}`];
  });
}

// ---- The Stockpiles table --------------------------------------------------------------------------------------------------

export type PileKind = 'ROM' | 'Product';
export interface PileGiven {
  /** Its rows of the table: more than one where coal piled apart is now washed together. */
  rows: number[];
  start: string;
  room: string;
}

/** The names a table's pile may be: its own, or the coal in it, `Rider + Upper`. */
const parts = (name: string) => name.split('+').map((w) => w.trim()).filter(Boolean);
/** The rows a pile is given on. A ROM pile is found by its feed group's name or by coal of it; a row that says the other
 * kind is passed over. */
export function pileGiven(t: Rows | null, kind: PileKind, name: string, members: readonly string[] = []): PileGiven {
  if (!t) return { rows: [], start: '', room: '' };
  const its = (r: number) => {
    const [pile, said] = [cell(t, r, 'pile'), cell(t, r, 'kind')];
    if (!pile || (said && !alike(said, kind))) return false;
    return alike(pile, name) || (kind === 'ROM' && parts(pile).every((w) => members.some((m) => alike(m, w))));
  };
  const rows = t.rows.map((_, r) => r).filter(its);
  const sum = (column_: string) => {
    const words = rows.map((r) => cell(t, r, column_)).filter(Boolean);
    return words.length < 2 ? (words[0] ?? '') : String(words.reduce((a, w) => a + (Number(w) || 0), 0));
  };
  return { rows, start: sum('start'), room: sum('room') };
}
/** The most railed a month, on whichever row says it. */
export const trainsOf = (t: Rows | null) => (t ? (t.rows.map((_, r) => cell(t, r, 'trains')).find(Boolean) ?? '') : '');

/** Its rows laid out again: those with nothing said taken out, the trains on the first. */
function laid(t: Rows, rows: string[][], trains: string): string[][] {
  const put = (row: string[], name: string, value: string) => row.map((w, k) => (k === column(t, name) ? value : w));
  const kept = rows.filter((row) => ['start', 'room', 'note'].some((c) => (row[column(t, c)] ?? '').trim()));
  if (!kept.length && trains) kept.push(t.columns.map(() => ''));
  return kept.map((row, k) => put(row, 'trains', k === 0 ? trains : ''));
}
/** What a pile starts with, or has room for, changed: a row of its own where it had none, one row where it had several. */
export function setPile(t: Rows, kind: PileKind, name: string, members: readonly string[], change: { start?: string; room?: string }): string[][] {
  const now = pileGiven(t, kind, name, members);
  const values: Record<string, string> = { pile: name, kind, start: now.start, room: now.room, note: now.rows.map((r) => cell(t, r, 'note')).filter(Boolean).join('; '), ...change };
  const row = t.columns.map((c) => values[c.name.trim().toLowerCase()] ?? '');
  const at = now.rows[0] ?? t.rows.length;
  const rest = t.rows.map((r, k) => ({ r, k })).filter(({ k }) => !now.rows.includes(k));
  return laid(t, [...rest.filter(({ k }) => k < at).map(({ r }) => r), row, ...rest.filter(({ k }) => k > at).map(({ r }) => r)], trainsOf(t));
}
/** Rows of a pile that is neither a feed group's nor a product's now, as when coal piled together is washed apart. */
export const strayPiles = (t: Rows | null, given: readonly PileGiven[]): number[] => (t ? t.rows.map((_, r) => r).filter((r) => cell(t, r, 'pile') && !given.some((g) => g.rows.includes(r))) : []);
export const removeRow = (t: Rows, r: number) => laid(t, t.rows.filter((_, k) => k !== r), trainsOf(t));
export const setTrains = (t: Rows, value: string) => laid(t, t.rows, value.trim());

/** The feed groups and the coal in each, by its source's name and by that without what sets two of one name apart. `together`
 * is what Feed says now where it names the coal washed together (or, empty, that each is on its own): the last blend may be of
 * other groups. `null` takes the blend's. */
export function groupsOf(view: BlendView | null, together: string | null): { name: string; members: string[] }[] {
  const out: { name: string; members: string[] }[] = [];
  const named = together === null ? [] : togetherOf(together);
  for (const c of (view?.periods ?? []).flatMap((p) => p.coal)) {
    const name = together === null ? c.plan?.group : (named.find((g) => g.some((w) => alike(w, c.source)))?.join(' + ') ?? c.source);
    if (name === undefined) continue;
    let g = out.find((x) => x.name === name);
    if (!g) out.push((g = { name, members: [] }));
    for (const w of [c.source, c.source.replace(/ \([^()]*\)$/, '')]) if (w && !g.members.includes(w)) g.members.push(w);
  }
  return out;
}
