/**
 * The words and rows behind rolling ramps as options (decision 0142, RR3): a case for each first block a ramp could have, and
 * when each strip's ramp stands in a run. Pure, so the app's tests read it without the page.
 */
import type { CaseFigures, CaseRunView, RampOptions, RampStart, RunRamps, StripRampFigures } from '@/bridge';
import { addChange, freeName, type Rows, same } from './caseSums.ts';
import { fmt } from './format.ts';

/** A ramp as it's said: `Ramp West`, and one called Ramp 1 as it is. */
export const rampWords = (name: string) => (/^ramp\b/i.test(name.trim()) ? name.trim() : `Ramp ${name.trim()}`);
/** Whether a change's `to` is a whole way down, not only a first block. */
export const wholeWay = (to: string) => /^(from|blocks?)\s/i.test(to.trim());
/** What a case that starts it there is called: `West from B3`, `West from B8, the other way`. */
export const startName = (ramp: string, s: Pick<RampStart, 'block' | 'other_way'>) => `${ramp} from ${s.block}${s.other_way ? ', the other way' : ''}`;

export type Way = 'same' | 'other' | 'both';
export const WAY_WORDS: Record<Way, string> = { same: 'As it goes', other: 'The other way', both: 'Both' };
/** The first blocks shown for a way. */
export const startsFor = (o: RampOptions, way: Way) => o.starts.filter((s) => way === 'both' || s.other_way === (way === 'other'));
/** Those a case can be made of: that fit, but where it starts already, and none with a case by its name. */
export const startsToMake = (o: RampOptions, way: Way, taken: readonly string[]) => {
  const ramp = o.ramp === null ? '' : o.ramps[o.ramp].name;
  return startsFor(o, way).filter((s) => !s.refused && !s.own && !taken.some((n) => same(n, startName(ramp, s))));
};
/** The cases' rows with one more for each first block. */
export function casesFrom(t: Rows, o: RampOptions, starts: readonly RampStart[], taken: readonly string[]): { rows: string[][]; names: string[] } {
  const ramp = o.ramp === null ? '' : o.ramps[o.ramp].name;
  const names: string[] = [];
  let rows = t.rows;
  for (const s of starts) {
    const name = freeName(startName(ramp, s), [...taken, ...names]);
    names.push(name);
    rows = addChange({ ...t, rows }, name, { change: s.other_way ? rampWords(ramp) : `${rampWords(ramp)}'s first ${o.level.toLowerCase()}`, part: 'dependencies', where: o.where, column: 'down', how: 'to', to: s.to });
  }
  return { rows, names };
}

const DAY = new Intl.DateTimeFormat('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });
const day = (f: Pick<CaseFigures, 'start'>, hour: number) => DAY.format(Date.parse(`${f.start.slice(0, 10)}T00:00:00Z`) + hour * 3_600_000);
/** When a strip's ramp stands: `3 Mar 2027 to 9 Jul 2027`, `from 9 Jul 2027 for good`. */
export function standsWords(f: Pick<CaseFigures, 'start'>, s: StripRampFigures | undefined): string {
  if (!s) return 'none';
  if (s.from === null) return 'not dug in this run';
  if (s.stays) return `from ${day(f, s.from)} for good`;
  return s.until === null ? `from ${day(f, s.from)}` : `${day(f, s.from)} to ${day(f, s.until)}`;
}
/** An amount in its unit, large ones by the thousand; waste in m3 is in place, so a BCM. */
export function heldWords(v: number, unit: string): string {
  const said = /^(bcm|m3|m³)$/i.test(unit.trim()) ? 'BCM' : unit.trim();
  return Math.abs(v) >= 1e6 ? `${fmt(v / 1e3)} k${said}` : `${fmt(v)} ${said}`.trim();
}
/** A process's amount in a strip's ramp, whether it's let go later or stays. */
export const heldIn = (r: RunRamps, s: StripRampFigures | undefined, process: string) => {
  const k = r.processes.findIndex((p) => same(p.name, process));
  return !s || k < 0 ? 0 : s.holds[k] + s.left[k];
};
export interface StripPair {
  ramp: string;
  strip: string;
  of: [StripRampFigures | undefined, StripRampFigures | undefined];
}
/** Two runs' ramps strip by strip, a strip either has one in. */
export function rampPairs(a: CaseRunView | null, b: CaseRunView | null): StripPair[] {
  const [x, y] = [a, b].map((r) => r?.figures?.ramps?.strips ?? []);
  const is = (p: StripRampFigures) => (q: StripRampFigures) => same(p.ramp, q.ramp) && same(p.strip, q.strip);
  return [...x.map((s): StripPair => ({ ramp: s.ramp, strip: s.strip, of: [s, y.find(is(s))] })), ...y.filter((s) => !x.some(is(s))).map((s): StripPair => ({ ramp: s.ramp, strip: s.strip, of: [undefined, s] }))];
}
