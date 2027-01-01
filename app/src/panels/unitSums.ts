/**
 * The words and sums behind Equipment and Processes (decision 0149): what a unit's path takes, what it does and how fast, when
 * it's here, and what the processes take down. Pure, so the app's tests read them without the page.
 */
import type { PathsView } from '../bridge';
import { bigWords, capital, counted, dayWords, fmt, listed, numbered, unitName } from './format.ts';
import type { RateRow } from './schedulePages.ts';
import type { Said } from './truckSums.ts';

const same = (a: string, b: string) => a.trim() !== '' && a.trim().toLowerCase() === b.trim().toLowerCase();
const strong = (words: string) => ({ words, strong: true });
const plain = (words: string) => ({ words });
const numberOf = (w: string) => (/^-?[\d,]+(\.\d+)?$/.test(w.trim()) ? Number(w.replace(/,/g, '')) : null);
const lineSaid = (n: number) => `line ${Number.isInteger(n) ? n : n.toFixed(1)}`;

// ---- A unit's path -----------------------------------------------------------------------------------------------------

/**
 * What a unit's path comes to: its tasks, their quantity in each unit, and their hours against its first year's; then the
 * lines of its own that take nothing. With no path, what it still digs: the processes no unit's path names.
 */
export function pathLead(name: string, paths: Pick<PathsView, 'lines' | 'units' | 'processes'>, firstYear: number | undefined, does: readonly string[]): Said {
  const year = firstYear === undefined ? '' : `${fmt(firstYear)} h in its first year`;
  const mine = paths.units.filter((u) => same(u.unit, name));
  const lines = paths.lines.filter((l) => l.units.some((u) => same(u, name)) || same(l.who, name));
  const open = paths.processes.filter((p) => p.open && does.some((d) => same(d, p.process))).map((p) => p.process);
  if (lines.length === 0) {
    const out: Said = [plain(`${name} has `), strong('no path')];
    out.push(plain(does.length === 0 ? ', and does no process yet.' : open.length ? `, so it digs ${listed(open)} anywhere its rates allow: no path names ${open.length === 1 ? 'it' : 'them'}.` : `, and other units' paths have ${listed(does)}, so it digs nothing.`));
    if (year) out.push(plain(` It works ${year}.`));
    return out;
  }
  const tasks = mine.reduce((n, u) => n + u.tasks, 0);
  const hours = mine.reduce((n, u) => n + u.hours, 0);
  // Tonnes and volumes are never added together.
  const amounts = new Map<string, number>();
  for (const u of mine) {
    const unit = unitName(paths.processes.find((p) => same(p.process, u.process))?.unit ?? '');
    amounts.set(unit, (amounts.get(unit) ?? 0) + u.quantity);
  }
  const much = [...amounts].filter(([, v]) => v > 0).map(([unit, v]) => bigWords(v, unit).trim());
  const out: Said = tasks
    ? [plain(`${name}'s path has `), strong(numbered(tasks, 'task')), plain(`${much.length > 1 ? `, ${listed(much)}` : much.length ? ` and ${much[0]}` : ''}: `), strong(`${fmt(hours)} h`), plain(` of work${year ? `, against ${year}` : ''}.`)]
    : [plain(`${name}'s path `), strong('takes nothing'), plain(`.${year ? ` It works ${year}.` : ''}`)];
  // A line said once, however many rows it has.
  const numbers = [...new Set(lines.filter((l) => same(l.who, name)).map((l) => l.line))];
  const idle = numbers.filter((n) => lines.every((l) => l.line !== n || !same(l.who, name) || l.tasks === 0));
  if (!tasks || !idle.length) return out;
  const above = idle.every((n) => lines.some((l) => l.line === n && same(l.who, name) && l.held_above));
  const why = above ? `: the lines above ${idle.length === 1 ? 'it' : 'them'} have every task` : '';
  out.push(plain(' '), strong(`${capital(listed(idle.slice(0, 3).map(lineSaid)))}${idle.length > 3 ? ` and ${counted(idle.length - 3)} more` : ''} ${idle.length === 1 ? 'takes' : 'take'} nothing`), plain(`${why}.`));
  return out;
}

// ---- What a unit does, and how fast ------------------------------------------------------------------------------------

/** The rates rows a unit has on a process, from 0: its own, then its class's. */
export function rowsFor(rows: readonly RateRow[], unit: { name: string; cls: string }, process: string): { own: number[]; cls: number[] } {
  const of = (who: string) => rows.flatMap((r, i) => (same(r.unit, who) && same(r.process, process) ? [i] : []));
  return { own: of(unit.name), cls: unit.cls && !same(unit.cls, unit.name) ? of(unit.cls) : [] };
}

/** A unit's rows by who and place, in the order the table first has each, as the engine reads them (0155): a place's rows are
 * one rate that changes on their dates. */
function placesOf(rows: readonly RateRow[], order: readonly number[]): number[][] {
  const out: number[][] = [];
  const alike = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
  for (const i of order) {
    const has = out.find((p) => alike(rows[p[0]].unit, rows[i].unit) && alike(rows[p[0]].where, rows[i].where));
    if (has) has.push(i);
    else out.push([i]);
  }
  return out;
}
const fromOf = (r: RateRow) => r.from?.trim() ?? '';
const byFrom = (rows: readonly RateRow[], of: readonly number[]) => [...of].sort((a, b) => fromOf(rows[a]).localeCompare(fromOf(rows[b])) || a - b);

/**
 * The rows that never give this unit its rate: the first place of the table that fits a block gives it, so nothing after one
 * with no `where` that holds from the start is read, its own or its class's; and of two rows for a place from one day, the
 * second isn't.
 */
export function neverRead(rows: readonly RateRow[], its: { own: number[]; cls: number[] }): { rows: number[]; by: number } | null {
  const unread: number[] = [];
  let by = -1;
  let covered = false;
  for (const place of placesOf(rows, [...its.own, ...its.cls].sort((a, b) => a - b))) {
    place.forEach((i, k) => {
      const first = covered ? by : place.slice(0, k).find((j) => fromOf(rows[j]) === fromOf(rows[i]));
      if (first === undefined) return;
      unread.push(i);
      if (by < 0) by = first;
    });
    const all = rows[place[0]].where.trim() ? undefined : place.find((i) => !fromOf(rows[i]));
    if (!covered && all !== undefined) {
      covered = true;
      if (!unread.length) by = all;
    }
  }
  return unread.length ? { rows: unread.sort((a, b) => a - b), by } : null;
}

/**
 * Where a unit's rate at a place goes in the table: ahead of the first row that would be read for every block, its own or its
 * class's, so it's read where it fits; last where there's none.
 */
export function placeAt(rows: readonly RateRow[], its: { own: number[]; cls: number[] }): number {
  const every = [...its.own, ...its.cls].filter((i) => !rows[i].where.trim() && !fromOf(rows[i]));
  return every.length ? Math.min(...every) : rows.length;
}

/** A rate as it's said: `1,900 BCM`, or the field or parameter it's read from. */
const rateSaid = (rate: string, unit: string) => {
  const n = numberOf(rate);
  if (rate.trim().startsWith('=')) return 'a rate by formula';
  return n === null ? rate.trim() || 'no rate yet' : `${fmt(n, Number.isInteger(n) ? 0 : 1)}${unit ? ` ${unit}` : ''}`;
};

/** What a unit does and how fast: each process with its rate everywhere, and how many places have one of their own. */
export function doesLead(unit: { name: string; cls: string }, rows: readonly RateRow[], processes: readonly { name: string; unit: string }[]): Said {
  const does = processes.flatMap((p) => {
    const its = rowsFor(rows, unit, p.name);
    const order = [...its.own, ...its.cls].sort((a, b) => a - b);
    if (!order.length) return [];
    const off = new Set(neverRead(rows, its)?.rows ?? []);
    const read = order.filter((i) => !off.has(i));
    // A place once, at its first rate; what it changes to on a date is said after.
    const places = placesOf(rows, read).map((q) => byFrom(rows, q));
    const all = places.find((q) => !rows[q[0]].where.trim());
    return [{ name: p.name, unit: unitName(p.unit), every: all?.[0], then: all?.slice(1) ?? [], places: places.filter((q) => rows[q[0]].where.trim()).map((q) => q[0]) }];
  });
  if (!does.length) return [plain(`${unit.name} `), strong('does nothing yet'), plain(': tick what it does and give it a rate.')];
  const out: Said = [plain(`${unit.name} does `)];
  does.forEach((d, i) => {
    if (i > 0) out.push(plain(i === does.length - 1 ? ', and ' : ', '));
    out.push(plain(`${d.name} at `));
    const first = d.every ?? d.places[0];
    out.push(strong(rateSaid(rows[first].rate, d.unit)));
    const rest = d.places.filter((p) => p !== first);
    if (i === 0) out.push(plain(' an operating hour'));
    if (d.every !== undefined && fromOf(rows[d.every])) out.push(plain(` from ${dayWords(fromOf(rows[d.every]))}`));
    if (d.then.length === 1) out.push(plain(`, ${rateSaid(rows[d.then[0]].rate, '')} from ${dayWords(fromOf(rows[d.then[0]]))}`));
    else if (d.then.length > 1) out.push(plain(`, changing on ${counted(d.then.length)} dates`));
    if (d.every === undefined) out.push(plain(` where ${rows[first].where.trim()}${rest.length ? ` and its own rate at ${counted(rest.length)} more ${rest.length === 1 ? 'place' : 'places'}` : ''}, nowhere else`));
    else if (rest.length === 1) out.push(plain(`, ${rateSaid(rows[rest[0]].rate, '')} where ${rows[rest[0]].where.trim()}`));
    else if (rest.length > 1) out.push(plain(`, with a rate of its own at ${counted(rest.length)} places`));
  });
  out.push(plain('.'));
  return out;
}

/** When a unit's here: its hours in its first year, its count, its calendar and who shares it. */
export function hereLead(unit: { name: string; count: string; calendar: string }, firstYear: number | undefined, arrives: string, leaves: string, shared: readonly string[]): Said {
  const n = numberOf(unit.count);
  const out: Said = [plain(`${unit.name}${n !== null && n !== 1 ? `, counted ${fmt(n, Number.isInteger(n) ? 0 : 1)} times,` : ''} works `)];
  out.push(firstYear === undefined ? strong(unit.calendar ? `to ${unit.calendar}` : 'to no calendar') : strong(`${fmt(firstYear)} h`));
  if (firstYear !== undefined) out.push(plain(` in its first year${unit.calendar ? ` on the calendar ${unit.calendar}` : ''}`));
  if (shared.length) out.push(plain(`, as ${listed(shared.slice(0, 3))}${shared.length > 3 ? ` and ${counted(shared.length - 3)} more` : ''} ${shared.length === 1 ? 'does' : 'do'}`));
  const when = [arrives && `from ${arrives}`, leaves && `to ${leaves}`].filter(Boolean).join(' ');
  out.push(plain(`. It's here ${when || 'from start to end'}.`));
  return out;
}

// ---- The processes -----------------------------------------------------------------------------------------------------

export interface ProcessRow {
  name: string;
  order: string;
  field: string;
  digs: string;
  on: string;
}
const isNo = (w: string) => /^(no|n|false|0)$/i.test(w.trim());

/** What the processes take down and in what order on a block, those linked to nothing, and whether any is marked as digging. */
export function processesLead(rows: readonly ProcessRow[], undone: readonly string[]): Said {
  const on = rows.filter((r) => r.name.trim() && !isNo(r.on));
  if (!on.length) return [strong('No process yet'), plain(': add one, and link it to the field of the table it takes down.')];
  const at = (r: ProcessRow) => numberOf(r.order) ?? 0;
  const steps = [...new Set(on.map(at))].sort((a, b) => a - b).map((o) => listed(on.filter((r) => at(r) === o).map((r) => r.name)));
  const out: Said = [strong(capital(numbered(on.length, 'process', 'processes').replace(/^\d+/, (n) => counted(Number(n)))))];
  out.push(plain(on.length === 1 ? `: ${steps[0]}.` : steps.length === 1 ? `: ${steps[0]}, which don't wait on each other.` : ` on a block, in order: ${steps.join(', then ')}.`));
  const loose = on.filter((r) => !r.field.trim()).map((r) => r.name);
  if (loose.length) out.push(plain(' '), strong(`${listed(loose)} ${loose.length === 1 ? 'is' : 'are'} linked to no field`), plain(', so there is nothing to take down.'));
  if (undone.length) out.push(plain(' '), strong(`No unit does ${listed(undone)}`), plain(': give one a rate for it on Equipment.'));
  // The dependencies along the strip and down the stack are between what digs, unless they name their own processes.
  if (on.every((r) => isNo(r.digs))) out.push(plain(' '), strong(`${on.length === 1 ? "It isn't" : on.length === 2 ? 'Neither is' : 'None is'} marked as digging`), plain(', so a dependency that goes by what digs links nothing.'));
  return out;
}
