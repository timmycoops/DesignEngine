import type { ObjectKind, ObjectSummary } from '@/bridge';

const formats = new Map<number, Intl.NumberFormat>();

/** A number with thousands separators and a fixed number of decimals. */
export function fmt(value: number, decimals = 0): string {
  let format = formats.get(decimals);
  if (!format) {
    format = new Intl.NumberFormat('en-AU', { minimumFractionDigits: decimals, maximumFractionDigits: decimals });
    formats.set(decimals, format);
  }
  return format.format(value);
}

/** A count with its word: `1 task`, `2,000 tasks`; `many` where an s won't do (`1 leaf`, `2 leaves`). */
export const numbered = (n: number, one: string, many = `${one}s`) => `${fmt(n)} ${n === 1 ? one : many}`;

/** Names as a sentence has them: `A`, `A and B`, `A, B and C`. */
export const listed = (names: readonly string[]) => (names.length < 3 ? names.join(' and ') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`);
/** A small count in a sentence, in words up to nine: `three`, `12`. */
export const counted = (n: number) => ['none', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine'][n] ?? fmt(n);
export const capital = (words: string) => `${words.charAt(0).toUpperCase()}${words.slice(1)}`;

/** Mine grid coordinates to the millimetre. */
export const coord = (value: number) => value.toFixed(3);

/**
 * How the app writes a date, everywhere (decision 0145): `31 May 2027`, a time after it as `31 May 2027 20:00`, a month as
 * `May 2027`. The clock is the site's, so no time zone comes into it. What's typed in a box, kept in a table or sent to the
 * engine stays `2027-05-31`, as that's what it reads.
 */
export const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
/** A day, from the engine's date (its time left off) or milliseconds: `31 May 2027`, or `31 May` where the year's plain. */
export function dayWords(at: string | number, year = true): string {
  const d = new Date(typeof at === 'number' ? at : Date.parse(`${at.slice(0, 10)}T00:00:00Z`));
  if (Number.isNaN(d.getTime())) return String(at);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]}${year ? ` ${d.getUTCFullYear()}` : ''}`;
}
/** A date and time as the engine writes them, `2027-05-31 20:00`, as `31 May 2027 20:00`; a date alone as its day. */
export function timeWords(stamp: string): string {
  const time = stamp.match(/^\d{4}-\d{2}-\d{2}[ T](\d{2}:\d{2})/);
  return time ? `${dayWords(stamp)} ${time[1]}` : dayWords(stamp);
}
/** From one day to another, what they share said once: `3 to 9 Jan 2027`, `28 Jan to 3 Feb 2027`. */
export function spanWords(from: string, to: string): string {
  const [a, b] = [from.slice(0, 10), to.slice(0, 10)];
  if (a === b) return dayWords(b);
  if (a.slice(0, 7) === b.slice(0, 7)) return `${Number(a.slice(8))} to ${dayWords(b)}`;
  return `${dayWords(a, a.slice(0, 4) !== b.slice(0, 4))} to ${dayWords(b)}`;
}
/**
 * A sentence of the engine's with its dates as the app writes them. `names` are left as they are wherever they're said, so an
 * object called `Survey 2026-12-31` keeps its name. A time it gives in UTC is told by this machine's clock.
 */
export function datesSaid(text: string, names: readonly string[] | (() => readonly string[]) = []): string {
  if (!/\d{4}-\d{2}/.test(text)) return text;
  const kept = (typeof names === 'function' ? names() : names).filter((n) => /\d{4}-\d{2}/.test(n) && text.includes(n)).sort((a, b) => b.length - a.length);
  const month = String.raw`(?<![\w-])(?:19|20)\d{2}-(?:0[1-9]|1[0-2])`;
  const all = [...kept.map((n) => n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')), String.raw`${month}-\d{2}(?: \d{2}:\d{2}(?: UTC)?)?(?![\w-])`, String.raw`${month}(?![\w-])`];
  return text.replace(new RegExp(all.join('|'), 'g'), (w) => (kept.includes(w) ? w : w.endsWith(' UTC') ? doneWords(Date.parse(`${w.slice(0, 10)}T${w.slice(11, 16)}Z`), true) : periodWords(w)));
}
/** When something was done on this machine, by its own clock: `31 Dec 2026`, with `time` `31 Dec 2026 14:05`. */
export function doneWords(unixMs: number, time = false): string {
  const d = new Date(unixMs);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}${time ? ` ${two(d.getHours())}:${two(d.getMinutes())}` : ''}`;
}
/** A period's label: `2027-01` as Jan 2027, `2027 Q1` as Q1 2027, a day's or a shift's as its day and time, any other as it is. */
export function periodWords(label: string): string {
  const month = label.match(/^(\d{4})-(\d{2})$/);
  if (month) return `${MONTHS[Number(month[2]) - 1] ?? month[2]} ${month[1]}`;
  const quarter = label.match(/^(\d{4}) (Q[1-4])$/);
  if (quarter) return `${quarter[2]} ${quarter[1]}`;
  return /^\d{4}-\d{2}-\d{2}( \d{2}:\d{2})?$/.test(label) ? timeWords(label) : label;
}

/**
 * A field's unit as it's read: `m3` as m³, `bcm` as BCM, `t/m3` as t/m³. A volume in m3 is never called BCM here: only
 * what knows it's in the ground may.
 */
export function unitName(unit: string): string {
  if (unit === 'deg') return '°';
  return unit
    .replace(/m3\b/g, 'm³')
    .replace(/m2\b/g, 'm²')
    .replace(/\b[bl]cm\b/gi, (u) => u.toUpperCase());
}
/** Tonnes as kt, or in t under one. */
export function kt(tonnes: number): string {
  if (Math.abs(tonnes) < 1000) return `${fmt(Math.round(tonnes))} t`;
  const k = tonnes / 1000;
  return `${k.toLocaleString('en-AU', { maximumFractionDigits: k < 10 ? 1 : 0 })} kt`;
}
/** An amount as a page's opening sentence says it, and as the report's first page does: `11.5 MBCM`, `2.21 Mt`, `720 kt`, `950 t`. */
export function bigWords(v: number, unit: string): string {
  const size = Math.abs(v);
  if (size >= 999_500) return `${fmt(v / 1e6, size >= 9_995_000 ? 1 : 2)} M${unit}`;
  return size >= 1000 ? `${fmt(v / 1000, size >= 99_950 ? 0 : 1)} k${unit}` : `${fmt(v)} ${unit}`;
}
/** Money short: `$950`, `$12 k`, `$3.4 M`, a loss `−$950`. */
export function dollars(v: number): string {
  const [x, sign] = [Math.abs(v), v < 0 ? '−' : ''];
  const words = (n: number) => n.toLocaleString('en-AU', { maximumFractionDigits: n < 10 ? 1 : 0 });
  return x < 999.5 ? `${sign}$${Math.round(x)}` : x < 999_500 ? `${sign}$${words(x / 1000)} k` : `${sign}$${words(x / 1e6)} M`;
}

export const clock = (unixMs: number) => new Date(unixMs).toLocaleTimeString('en-AU', { hour12: false });

export const kindLabel: Record<ObjectKind, string> = {
  string: 'String',
  surface: 'Surface',
  solid: 'Solid',
  grid: 'Grid',
  seam_model: 'Seam model',
  face_design: 'Face design',
  workflow: 'Workflow',
  parameter_table: 'Parameter table',
  dataflow: 'Dataflow',
  table: 'Table',
  script: 'Script',
  schedule: 'Schedule',
};

/** Coloured by RL or its layer's colour on its own: surfaces and elevation grids. A solid goes by its layer. */
export const canColour = (o: ObjectSummary) => o.drawn && o.kind !== 'solid';
/** Seen through on its own: what canColour takes, and seam horizons. A layer's solids go by the layer. */
export const canSeeThrough = (o: ObjectSummary) => canColour(o) || o.kind === 'seam_model';
/** Words with each number kept on a line with its unit: `39 %` and `5,476 kt` never break between the two. */
export const together = (words: string) => words.replace(/(\d) (?=%|(?:kt|Mt|t|[Mk]?BCM|[Mk]|h)\b)/g, '$1\u00a0');
