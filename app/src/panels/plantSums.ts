/**
 * What the + Plant form and What it makes work out for themselves (Plant step plan, 0135): the densities typed, the columns a
 * plant is fed guessed, a perfect cut read between its own cuts, and what to check. The yields and ash are the engine's.
 */
import type { PlantMade } from '../bridge';

/** The densities a plant starts with, to change. */
export const USUAL_DENSITIES = '1.30 1.35 1.40 1.45 1.50 1.55 1.60';

/** A density as its columns are named: two decimals, or three where it has them. */
export const setAt = (d: number) => (Math.abs(d * 100 - Math.round(d * 100)) < 1e-6 ? d.toFixed(2) : d.toFixed(3));

/** The densities typed, lightest first and each once; null where one isn't a density from 1 to 3. */
export function densitiesFrom(text: string): number[] | null {
  const all = text.split(/[\s,;]+/).filter(Boolean).map(Number);
  if (!all.length || all.some((d) => !Number.isFinite(d) || d <= 1 || d >= 3 || Math.abs(d * 1000 - Math.round(d * 1000)) > 1e-6)) return null;
  return [...new Set(all)].sort((a, b) => a - b);
}

/** The coal fed and the coal in it without its stone, where the table has them under the names a starter dataflow gives. */
export const FEED = 'ROM\\Coal\\tonnes_ad';
export const CLEAN = 'ROM\\Clean coal\\tonnes_ad';
export const usualOf = (name: string, columns: string[]) => (columns.includes(name) ? name : '');

/** What's still needed before a plant can be added, in words; empty when it can be. */
export function plantMissing({ densities, wash, feed, clean, name }: { densities: number[] | null; wash: string; feed: string; clean: string; name: string }): string {
  if (!wash) return "It needs washability first: + Washability, or a fraction set on the table's fields";
  if (!name.trim()) return 'Give it a name: its columns go in a folder of that name';
  if (!densities) return 'The densities are numbers from 1 to 3, such as 1.35 1.40 1.45';
  if (!feed) return 'Pick the ROM coal fed; run the table if it isn’t there yet';
  if (!clean) return 'Pick the coal without its stone; run the table if it isn’t there yet';
  return '';
}

/** A perfect cut's yield at an ash, read straight between its own cuts; null past either end. */
export function perfectYieldAt(ash: number | null, perfect: PlantMade['perfect']): number | null {
  if (ash === null) return null;
  for (let k = 1; k < perfect.length; k++) {
    const [a, b] = [perfect[k - 1], perfect[k]];
    if (ash >= a.ash && ash <= b.ash) return b.ash > a.ash ? a.yield + ((b.yield - a.yield) * (ash - a.ash)) / (b.ash - a.ash) : b.yield;
  }
  return null;
}

const count = (n: number, one: string) => `${n.toLocaleString('en-AU')} ${n === 1 ? one : `${one}s`}`;

/** What to check in what a plant makes: each fine or to look at, and why. */
export function plantChecks(made: PlantMade): { ok: boolean; what: string; why: string }[] {
  const out: { ok: boolean; what: string; why: string }[] = [];
  const held = made.at.filter((s) => s.held > 0).map((s) => setAt(s.density));
  if (made.waiting.length) out.push({ ok: false, what: `${made.waiting.map(setAt).join(', ')} not worked out yet`, why: 'Put on since the table last ran: Run works them out.' });
  if (held.length) out.push({ ok: false, what: `${held.join(', ')} cut at a limit`, why: 'Densities held at the same limit make the same coal. The limits are in the plant numbers.' });
  else if (made.fractions.length) out.push({ ok: true, what: 'Every density cuts inside the plant’s limits', why: '' });
  if (made.without) out.push({ ok: false, what: `${count(made.without, 'record')} with no yield`, why: `${Math.round(made.without_tonnes).toLocaleString('en-AU')} t of ROM coal with no washability, or numbers the plant couldn’t use: the notes from the run say which. Left out of the yields.` });
  else if (made.ran) out.push({ ok: true, what: 'Every record with coal has a yield', why: '' });
  if (made.undiluted) out.push({ ok: false, what: `${count(made.undiluted, 'record')} with no dilution of its own`, why: 'The plant numbers’ own dilution is used for them.' });
  if (made.said) out.push({ ok: false, what: 'No perfect cut beside it', why: made.said });
  return out;
}
