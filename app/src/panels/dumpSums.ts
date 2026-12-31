/**
 * The words and sums behind the Dumps page (decision 0139, DH2): what a run put in its dumps, the room open against what's
 * tipped, what a line sends and a release opens, and the rows an edit writes. Waste in the ground is BCM and in a dump m³,
 * and neither is ever added to the other. Pure, so the app's tests read it without the page.
 */
import type { DumpChoicesView, DumpPeriodsView, DumpsPageView, DumpsRunView, RampFigures } from '@/bridge';
import { datesSaid, dayWords, fmt, periodWords } from './format.ts';
import { type Rows, type Said, setRow } from './truckSums.ts';

export const TIP_COLUMNS = ['process', 'where', 'dumps', 'from', 'to', 'pick', 'swell', 'note'];
export const RELEASE_COLUMNS = ['dump', 'after', 'process', 'after dump', 'lag', 'from', 'ramp', 'up', 'note'];

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const plural = (n: number, one: string) => `${fmt(n)} ${one}${n === 1 ? '' : 's'}`;
const total = (xs: readonly number[]) => xs.reduce((a, x) => a + x, 0);
const plain = (words: string) => ({ words });
const strong = (words: string) => ({ words, strong: true });

// ---- A run's dumps ----------------------------------------------------------------------------------------------------

/** As many bars as can be read side by side. */
const MOST_BARS = 60;
/** The finest of a run's periods that can be read as bars. */
export const dumpPeriods = (run: DumpsRunView): DumpPeriodsView | null => run.periods.find((p) => p.labels.length <= MOST_BARS) ?? run.periods[run.periods.length - 1] ?? null;

export interface DumpRow {
  label: string;
  /** Each dump's BCM. */
  bcm: number[];
  /** The cubes tipped, and the room open at its end. */
  loose: number;
  open: number;
  /** The hours its diggers stood. */
  stood: number;
}
export const dumpRows = (p: DumpPeriodsView): DumpRow[] =>
  p.labels.map((said, k) => ({ label: periodWords(said), bcm: p.bcm.map((g) => g[k]), loose: total(p.loose.map((g) => g[k])), open: p.open[k], stood: total(p.stood.map((u) => u[k])) }));

/** What a run's dumps came to, in a few sentences. */
export function dumpsLead(run: DumpsRunView): Said {
  const { room, loose, first } = run.blocks;
  const [holds, held] = [total(room), total(loose)];
  const used = first.filter(Boolean).length;
  const out: Said = [strong(`${fmt(held)} m³`), plain(` went into ${fmt(used)} of ${plural(room.length, 'dump block')}, ${holds > 0 ? fmt((100 * held) / holds) : 0} % of their room. It finishes on `), strong(dayWords(run.end)), plain('.')];
  if (run.nowhere && run.nowhere[0] > 0) out.push(plain(' '), strong(`${fmt(run.nowhere[1])} BCM`), plain(` in ${plural(run.nowhere[0], 'task')} was left with nowhere to tip.`));
  const least = tightest(run);
  if (least) out.push(plain(' Room was tightest at the end of '), strong(least.label), plain(`: ${fmt(least.open)} m³ open, and ${fmt(least.next)} to tip in the period after.`));
  return out;
}

/** The period whose end left the least room for what was tipped in the next, where it's less than half as much again. */
export function tightest(run: DumpsRunView): { label: string; open: number; next: number } | null {
  const p = dumpPeriods(run);
  if (!p) return null;
  const rows = dumpRows(p);
  let worst: { label: string; open: number; next: number } | null = null;
  for (let k = 0; k + 1 < rows.length; k++) {
    const [open, next] = [rows[k].open, rows[k + 1].loose];
    if (next > 0 && open < 1.5 * next && (!worst || open / next < worst.open / worst.next)) worst = { label: rows[k].label, open, next };
  }
  return worst;
}

/** The hours each digger stood with nowhere to tip and waited for trucks, those that did either. */
export function stoodRows(run: DumpsRunView): { unit: string; stood: number; waited: number }[] {
  const p = run.periods[0];
  return run.units.map((unit, u) => ({ unit, stood: p ? total(p.stood[u]) : 0, waited: run.waited[u] ?? 0 })).filter((x) => x.stood > 0.05 || x.waited > 0.05);
}

export type BlocksShown = 'all' | 'used' | 'unused';
/** The dump blocks to show, by their places. */
export const blocksShown = (run: DumpsRunView, which: BlocksShown): number[] => run.blocks.name.map((_, k) => k).filter((k) => which === 'all' || (which === 'used') === !!run.blocks.first[k]);

/** When a dump block was full, or why it isn't. */
export function blockWords(run: DumpsRunView, k: number): string {
  const b = run.blocks;
  if (b.why[k]) return datesSaid(b.why[k]);
  if (b.full[k]) return `Full on ${dayWords(b.full[k])}`;
  return `${fmt(b.room[k] - b.loose[k])} m³ of room left`;
}

/** The day a clock hour of a run is on, `2027-01-04`, and the hour a day starts. */
export const dayOf = (start: string, hour: number) => new Date(Date.parse(`${start.slice(0, 10)}T00:00:00Z`) + Math.floor(hour / 24) * 86_400_000).toISOString().slice(0, 10);

/** Where a digger could tip, in a sentence. */
export function choicesWords(v: DumpChoicesView): Said {
  if (!v.task) return [strong(v.unit), plain(' has nothing more to dig that goes to a dump.')];
  const n = v.open + v.shut;
  const places = `${fmt(v.open)} of the ${plural(n, 'dump block')} its lines let it use ${v.open === 1 ? 'was' : 'were'} open`;
  if (v.standing) return [strong(v.unit), plain(` was standing with nowhere to tip, next to dig ${v.task}. None of the ${plural(n, 'dump block')} its lines let it use was open.`)];
  return [strong(v.unit), plain(` was sent to dig ${v.task} at ${v.at.slice(11)} on ${dayWords(v.at)}. ${places}.`)];
}

// ---- Where waste goes and what opens a dump --------------------------------------------------------------------------

/** What a line sends, beside its row. */
export function lineWords(l: DumpsPageView['lines'][number] | undefined): string {
  if (!l) return '';
  if (l.tasks === 0) return 'fits no waste';
  if (l.first === 0) return `the lines above come first for all ${plural(l.tasks, 'task')} it fits`;
  return `${fmt(l.bcm)} BCM, ${fmt(l.loose)} m³, to ${plural(l.blocks, 'dump block')} of ${fmt(l.room)} m³`;
}

/** What a release opens, beside its row. */
export function releaseWords(r: DumpsPageView['releases'][number] | undefined): string {
  if (!r) return '';
  if (r.said.length === 0) return `${plural(r.blocks, 'dump block')}, from its date`;
  const more = r.places - r.said.length;
  return `${r.said.map(([dump, after]) => `${dump} after ${after}`).join('; ')}${more > 0 ? `; and ${fmt(more)} more` : ''}`;
}

/** What a ramp up the dumps leaves open, and how steep it is where the solids say. */
export function rampUpWords(r: RampFigures | null | undefined): string {
  if (!r) return '';
  const steep = r.grade === null ? '' : `, ${(Math.round(r.grade * 10) / 10).toLocaleString('en-AU')} % at its steepest`;
  const stays = r.stays ? `. ${fmt(r.stays)} over the last ${r.stays === 1 ? 'stays' : 'stay'} open` : '';
  const filled = r.filled ? `. ${plural(r.filled, 'strip')} without a block it names` : '';
  return `${plural(r.pieces, 'dump block')} left open in ${plural(r.strips, 'strip')}${steep}${stays}${filled}${r.doubled ? `. ${r.doubled}` : ''}`;
}

/** The room there is against what's sent, in a sentence. */
export function roomWords(p: DumpsPageView): Said {
  const over = p.needs - p.room;
  const out: Said = [strong(`${fmt(p.room)} m³`), plain(` of room in ${plural(p.blocks, 'dump block')} (${p.room_field})${p.over_ramps > 0.5 ? `, beside ${fmt(p.over_ramps)} m³ left open over the last ramps` : ''}. What's sent to them makes `), strong(`${fmt(p.needs)} m³`)];
  return [...out, plain(over > 0.5 ? `, ${fmt(over)} more than they hold, so the run stops when they're full.` : '.')];
}

const row = (t: Rows, values: Record<string, string>) => t.columns.map((c) => Object.entries(values).find(([k]) => same(k, c.name))?.[1] ?? '');
/** A line last in the table: for waste nothing sends, where that is; else any waste to any dump. */
export const addTip = (t: Rows, unsent: { process: string; place: string | null } | null): string[][] => [...t.rows, row(t, unsent ? { process: unsent.process, where: unsent.place ?? '', pick: 'shortest' } : { pick: 'shortest' })];
/** A release last in the table: each dump strip that has one once the pit strip of its name is dug, or a row to fill in. */
export const addRelease = (t: Rows, pairs: DumpsPageView['pairs']): string[][] => [...t.rows, row(t, pairs ? { dump: pairs.dumps, after: `${pairs.level}: same` } : {})];
/** A ramp last in the table, up every dump, the first number no other has in its name. */
export function addRamp(t: Rows, up: string): string[][] {
  const at = t.columns.findIndex((c) => same(c.name, 'ramp'));
  const names = new Set(t.rows.map((r) => (r[at] ?? '').trim().toLowerCase()));
  let n = 1;
  while (names.has(`ramp ${n}`)) n++;
  return [...t.rows, row(t, { ramp: `Ramp ${n}`, up })];
}
/** A row moved up or down one: the lines are read in order. */
export function moveRow(t: Rows, at: number, by: -1 | 1): string[][] {
  const to = at + by;
  if (to < 0 || to >= t.rows.length) return t.rows;
  const rows = [...t.rows];
  [rows[at], rows[to]] = [rows[to], rows[at]];
  return rows;
}
export { setRow };
