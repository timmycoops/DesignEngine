/**
 * The words and sums behind the Cases page (decision 0137, CL2): what a run came to against the scenario as it is, the levers
 * by how much each moves it, how a change is said, and the rows an edit of the levers or the cases writes. Pure, so the app's
 * tests read it without the page.
 */
import type { CaseChange, CaseDifference, CaseNumbers, CasePlace, CaseRunView, CaseSeries, CasesCompared, CaseSwap, ChangeSaid, LeverView, ScheduleCasesView } from '@/bridge';
import type { BuiltMeasure, MeasureKey } from '../workspace/casesSheet.ts';
import { dayWords, fmt, numbered, periodWords } from './format.ts';

export interface Rows {
  columns: { name: string }[];
  rows: string[][];
}
export const LEVER_COLUMNS = ['lever', 'part', 'where', 'column', 'how', 'low', 'high'];
export const CASE_COLUMNS = ['case', 'change', 'part', 'where', 'column', 'how', 'to'];

export const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const at = (t: Rows, name: string) => t.columns.findIndex((c) => same(c.name, name));
const cell = (t: Rows, row: string[], name: string) => (row[at(t, name)] ?? '').trim();
const put = (t: Rows, row: string[], values: Record<string, string>) => t.columns.map((c, i) => Object.entries(values).find(([k]) => same(k, c.name))?.[1] ?? row[i] ?? '');
const blank = (t: Rows) => t.columns.map(() => '');

// ---- What a run is judged by ------------------------------------------------------------------------------------------

export const MEASURES: readonly BuiltMeasure[] = ['finish', 'coal', 'waste', 'ratio', 'waited', 'product', 'worth', 'cost', 'a_bcm', 'in_ramps', 'left', 'no_way_out'];
/** Those of what the coal makes: only a scenario with a blend has them, and its worth only with prices. */
export const ofBlend = (key: MeasureKey) => key === 'product' || key === 'worth';
/** Those of what it costs, by its Costs table (0139). */
export const ofCost = (key: MeasureKey) => key === 'cost' || key === 'a_bcm';
/** Those of its rolling ramps (0142). */
export const ofRamps = (key: MeasureKey) => key === 'in_ramps' || key === 'left' || key === 'no_way_out';
/** One of the scheduled table's own measures (0156): its name, or none for one the app works out itself. */
export const ownName = (key: MeasureKey): string | null => (key.startsWith('own:') ? key.slice(4) : null);
type Runs = Partial<Pick<ScheduleCasesView, 'base' | 'cases' | 'levers'>>;
/** The table's own measures in any of the runs, as the scenario has them first. */
export function ownIn(view: Runs): { name: string; unit: string }[] {
  const runs = [view.base, ...(view.cases ?? []).map((c) => c.run), ...(view.levers ?? []).flatMap((l) => [l.low, l.high])];
  const all = new Map<string, { name: string; unit: string }>();
  for (const r of runs) for (const { name, unit } of r?.measures?.own ?? []) if (!all.has(name)) all.set(name, { name, unit });
  return [...all.values()];
}
/** What the runs are judged by: the table's own measures in place of the strip ratio worked out here, where it has any. */
export function measuresFor(page: (Pick<ScheduleCasesView, 'blended' | 'priced'> & Partial<Pick<ScheduleCasesView, 'costed' | 'ramped'>> & Runs) | null): MeasureKey[] {
  const own = ownIn(page ?? {}).map((m): MeasureKey => `own:${m.name}`);
  return MEASURES.filter((k) => k !== 'ratio' || own.length === 0)
    .filter((k) => (ofRamps(k) ? !!page?.ramped : ofCost(k) ? !!page?.costed : !ofBlend(k) || (!!page?.blended && (k === 'product' || page.priced))))
    .flatMap((k) => (k === 'waste' ? [k, ...own] : [k]));
}
const MEASURE_WORDS: Record<BuiltMeasure, string> = { finish: 'Finish', coal: 'Coal, first 12 months', waste: 'Waste, first 12 months', ratio: 'Strip ratio, first 12 months', waited: 'Hours waited for trucks', product: 'Product, first 12 months', worth: 'Product worth, first 12 months', cost: 'Cost, first 12 months', a_bcm: 'Cost a BCM of waste, first 12 months', in_ramps: "Most coal in ramps at a month's end", left: 'Coal left under the last ramps', no_way_out: 'Pieces dug with no way out' };
/** A measure's words: the table's own by the name it was given. */
export const measureWords = (key: MeasureKey): string => (ownName(key) === null ? MEASURE_WORDS[key as BuiltMeasure] : `${ownName(key)}, first 12 months`);
/** Whether more of it is better; waste and the strip ratio are neither, as waste moved early is work done ahead, and the table's own are never judged. */
const MORE_IS: Partial<Record<MeasureKey, 'better' | 'worse' | ''>> = { finish: 'worse', coal: 'better', waste: '', ratio: '', waited: 'worse', product: 'better', worth: 'better', cost: 'worse', a_bcm: 'worse', in_ramps: 'worse', left: 'worse', no_way_out: 'worse' };
/** Those in dollars, which are written before the number. */
const inMoney = (key: MeasureKey) => key === 'worth' || ofCost(key);

/** A measure as this scenario writes it: its unit and how many decimals. */
export interface Measure {
  key: MeasureKey;
  words: string;
  unit: string;
  over: number;
}
export function measureOf(view: Pick<ScheduleCasesView, 'base' | 'waste'> & Runs, key: MeasureKey): Measure {
  const words = measureWords(key);
  const own = ownName(key);
  if (own !== null) return { key, words, unit: ownIn(view).find((m) => m.name === own)?.unit ?? '', over: 1 };
  // Waste is in place, so a cubic metre of it is a BCM; a thousand of them written km3 would be cubic kilometres.
  const said = view.base?.figures?.done.find((d) => view.waste.some((n) => same(n, d.name)))?.unit.trim() ?? '';
  const waste = /^(|bcm|m3|m³)$/i.test(said) ? 'BCM' : said;
  const of = (unit: string, base: number | null | undefined) => ((base ?? 0) >= 1e6 ? { key, words, unit: `k${unit}`, over: 1e3 } : { key, words, unit, over: 1 });
  if (key === 'coal') return of('t', view.base?.measures?.coal);
  if (key === 'product') return of('t', view.base?.measures?.product);
  if (key === 'in_ramps' || key === 'left') return of('t', view.base?.measures?.[key]);
  if (key === 'no_way_out') return { key, words, unit: 'pieces', over: 1 };
  if (key === 'a_bcm') return { key, words, unit: '', over: 1 };
  if (key === 'worth' || key === 'cost') return Math.abs(view.base?.measures?.[key] ?? 0) >= 1e6 ? { key, words, unit: 'M', over: 1e6 } : { key, words, unit: '', over: 1 };
  if (key === 'waste') return of(waste, view.base?.measures?.waste);
  if (key === 'ratio') return { key, words, unit: `${waste}/t`, over: 1 };
  return { key, words, unit: key === 'finish' ? 'd' : 'h', over: 1 };
}

/** A number in a measure's unit; a small difference with a decimal. */
const size = (m: Measure, v: number, apart = false) => {
  const x = Math.abs(v / m.over);
  if (m.key === 'a_bcm') return fmt(x, 2);
  if (ownName(m.key) !== null) return fmt(x, x < 100 ? 2 : 0);
  if (m.key === 'worth' || m.key === 'cost') return fmt(x, m.over > 1 && x < (apart ? 10 : 100) ? 1 : 0);
  return fmt(x, m.key === 'ratio' ? 2 : apart && x < 10 && (m.over > 1 || !['coal', 'waste', 'product', 'in_ramps', 'left', 'no_way_out'].includes(m.key)) ? 1 : 0);
};
/** A size with its unit: `154 kt`, `$3.4 M`. */
const inUnit = (m: Measure, n: string) => (inMoney(m.key) ? `$${n}${m.unit && ` ${m.unit}`}` : `${n} ${m.unit}`.trim());
/** Whether a difference would read as none: a blend's rounding is one. */
export const nothing = (m: Measure, d: number) => Number(size(m, d, true).replace(/,/g, '')) === 0;

export const valueOf = (m: Measure, r: CaseRunView | null): number | null => (!r?.figures || !r.measures ? null : m.key === 'finish' ? r.figures.finish_hour / 24 : ownName(m.key) !== null ? (r.measures.own?.find((o) => o.name === ownName(m.key))?.value ?? null) : r.measures[m.key as Exclude<BuiltMeasure, 'finish'>]);
export function valueWords(m: Measure, r: CaseRunView | null): string {
  const v = valueOf(m, r);
  if (v === null || !r?.figures) return '–';
  return m.key === 'finish' ? dayWords(r.figures.finish) : `${v < 0 ? '−' : ''}${inUnit(m, size(m, v))}`;
}
/** How far a run is from the scenario as it is; none where either has no figure, or it ends with other tasks left undone. */
export function apart(m: Measure, base: CaseRunView | null, r: CaseRunView | null): number | null {
  if (m.key === 'finish') return r?.measures?.later ?? null;
  const [a, b] = [valueOf(m, base), valueOf(m, r)];
  return a === null || b === null ? null : b - a;
}
/** The same in words: `22 days later`, `154 kt more`, `no change`. */
export function apartWords(m: Measure, d: number | null, base: CaseRunView | null = null, r: CaseRunView | null = null): string {
  if (d === null) {
    if (ofBlend(m.key) && r?.figures?.not_blended) return "can't be blended";
    if (ofCost(m.key) && r?.figures?.not_costed) return "can't be costed";
    if (ownName(m.key) !== null && r?.figures?.not_measured) return "can't be worked out";
    const left = (r?.figures?.undone ?? 0) - (base?.figures?.undone ?? 0);
    return m.key === 'finish' && r?.figures && left !== 0 ? `${fmt(Math.abs(left))} ${left > 0 ? 'more' : 'fewer'} task${Math.abs(left) === 1 ? '' : 's'} left undone` : '–';
  }
  if (nothing(m, d)) return 'no change';
  const n = size(m, d, true);
  if (m.key === 'finish') return `${n} day${n === '1.0' || n === '1' ? '' : 's'} ${d < 0 ? 'sooner' : 'later'}`;
  if (m.key === 'ratio' || ownName(m.key) !== null) return `${inUnit(m, n)} ${d > 0 ? 'higher' : 'lower'}`;
  return `${inUnit(m, n)} ${d > 0 ? 'more' : 'less'}`;
}
/** The same signed: `+22 d`, `−154`. */
export const apartShort = (m: Measure, d: number | null) => (d === null ? '–' : nothing(m, d) ? '0' : `${d > 0 ? '+' : '−'}${size(m, d, true)}${m.key === 'finish' ? ' d' : ''}`);
export const toneOf = (m: Measure, d: number | null): 'better' | 'worse' | '' => (d === null || nothing(m, d) || !MORE_IS[m.key] ? '' : d > 0 === (MORE_IS[m.key] === 'better') ? 'better' : 'worse');

// ---- A change in words ------------------------------------------------------------------------------------------------

const PARTS: Record<string, string> = { table: 'Deposit', cycles: 'Cycle times', tips: 'Where waste goes', releases: 'Dump releases', roads: 'Roads', speeds: 'Truck speeds', settings: 'Settings' };
export const partWords = (part: string) => PARTS[part.trim().toLowerCase()] ?? `${part.trim().charAt(0).toUpperCase()}${part.trim().slice(1)}`;
const minus = (w: string) => w.trim().replace(/^-/, '−');
/** How far a change moves its number: `+10 %`, `−1`, `to 900`. */
export function moveWords(how: string, to: string): string {
  const w = to.trim();
  if (!w) return '–';
  const signed = /^[-−+]/.test(w) ? minus(w) : `+${w}`;
  const h = how.trim().toLowerCase();
  if (h === 'by %') return `${signed} %`;
  if (h === 'by') return signed;
  if (h === 'add like') return `add ${w}`;
  if (h === 'use') return `use ${w}`;
  return `to ${minus(w)}`;
}
/** A change in a few words, by its name and how far it goes: `Ultra class trucks −6`, `Add EX4`. */
export const changeWords = (c: CaseChange) => {
  const name = c.change?.trim() || placeWords(c);
  // A ramp's whole way down is told from a first block by how it reads.
  if (same(c.column ?? '', 'down') && same(c.how ?? '', 'to') && /^(from|blocks?)\s/i.test((c.to ?? '').trim())) return `${name} down ${c.to?.trim()}`;
  if (same(c.how ?? '', 'use')) return name.toLowerCase().includes((c.to ?? '').trim().toLowerCase()) ? name : `${name}: ${c.to}`;
  return same(c.how ?? '', 'add like') ? (name.toLowerCase().includes((c.to ?? '').trim().toLowerCase()) ? name : `${name}, ${c.to}`) : `${name} ${moveWords(c.how ?? '', c.to ?? '')}`;
};
/** What an end of a lever does, its rows' moves joined. */
export const endWords = (changes: CaseChange[]) => [...new Set(changes.map((c) => moveWords(c.how ?? '', c.to ?? '')))].join(', ') || '–';
/** Where a change is made: `Rates · unit: EX1 · rate`. */
export const placeWords = (c: Pick<CaseChange, 'part' | 'where' | 'column' | 'how'>) => [partWords(c.part), c.where?.trim() || (same(c.part, 'settings') || same(c.how ?? '', 'use') ? '' : 'every row'), c.column?.trim()].filter(Boolean).join(' · ');
/** A lever's places, each once. */
export const leverWhere = (l: LeverView) => [...new Set([...l.low_changes, ...l.high_changes].map(placeWords))].join('; ');
/** Rows to pick between: `EX1 · Prestrip, this row`, `every EX1 row (3)`, `every row (7)`. */
export function rowsWords(p: CasePlace, all: number, only: boolean): string {
  if (p.on.length === 0 && (only || p.rows.length === all)) return all === 1 ? 'The one row there is' : p.rows.length === 1 ? 'This row' : `Every row (${fmt(all)})`;
  const on = p.on.join(' · ');
  return p.rows.length === 1 ? `${on || 'This row'}${on ? ', this row' : ''}` : `Every ${on} row (${fmt(p.rows.length)})`;
}

// ---- The levers -------------------------------------------------------------------------------------------------------

export interface End {
  run: CaseRunView | null;
  words: string;
  value: string;
  d: number | null;
  /** What it does, or why it can't be made or run. */
  said: string[];
  refused: string | null;
  /** Why it has no product, where that's what they're judged by. */
  not_blended: string | null;
}
export interface LeverRow {
  name: string;
  where: string;
  low: End;
  high: End;
  /** The most either end moves the measure. */
  swing: number;
  /** Whether either end isn't of what's set now. */
  old: boolean;
}
const refusedOf = (said: ChangeSaid[], run: CaseRunView | null) => said.find((s) => s.refused)?.refused ?? (run && !run.changed ? run.refused : null);
/** The levers, the one with the most say on a measure first, as the engine ranks them; those not run last, as written. */
export function leverRows(view: ScheduleCasesView, m: Measure): LeverRow[] {
  const end = (changes: CaseChange[], said: ChangeSaid[], run: CaseRunView | null): End => ({ run, words: endWords(changes), value: valueWords(m, run), d: apart(m, view.base, run), said: said.flatMap((s) => s.said ?? s.refused ?? []), refused: refusedOf(said, run), not_blended: ofBlend(m.key) ? (run?.figures?.not_blended ?? null) : null });
  const order = view.ranked[m.key === 'finish' ? 'later' : m.key] ?? [];
  const place = (n: string) => {
    const k = order.findIndex((o) => same(o, n));
    return k < 0 ? order.length : k;
  };
  return view.levers
    .map((l, k) => {
      const [low, high] = [end(l.low_changes, l.low_said, l.low), end(l.high_changes, l.high_said, l.high)];
      const waits = (changes: CaseChange[], run: CaseRunView | null) => changes.length > 0 && (!run || run.changed);
      return { k, name: l.name, where: leverWhere(l), low, high, swing: Math.max(Math.abs(low.d ?? 0), Math.abs(high.d ?? 0)), old: !!view.changed || waits(l.low_changes, l.low) || waits(l.high_changes, l.high) };
    })
    .sort((a, b) => place(a.name) - place(b.name) || a.k - b.k)
    .map(({ k: _, ...r }) => r);
}

export type Said = { words: string; strong?: boolean }[];
const strong = (words: string) => ({ words, strong: true });
const plain = (words: string) => ({ words });
export const wordsOf = (said: Said) => said.map((s) => s.words).join('');
const lower = (w: string) => (/^[A-Z][a-z]/.test(w) ? w.charAt(0).toLowerCase() + w.slice(1) : w);
const orList = (l: string[]) => (l.length > 1 ? `${l.slice(0, -1).join(', ')} or ${l[l.length - 1]}` : l[0]);
/** Which lever moves the plan the most, and which hardly do: less than a fiftieth of it. */
export function leverLead(rows: LeverRow[], m: Measure): Said {
  const ran = rows.filter((r) => r.low.run?.figures || r.high.run?.figures);
  if (!rows.length) return [plain('Add a lever to see what it moves.')];
  if (!ran.length) return [plain('Run cases tries each lever low, then high, with everything else as it is.')];
  const top = ran[0];
  if (nothing(m, top.swing)) return [plain(`None of these moves ${lower(m.words)}.`)];
  const ends = [top.low, top.high].filter((e) => e.d !== null).flatMap((e, k) => [plain(`${k ? ', ' : ': '}${e.words} gives `), strong(apartWords(m, e.d))]);
  const none = ran.filter((r) => r.swing < top.swing / 50 || nothing(m, r.swing)).map((r) => r.name);
  return [plain('This plan moves the most with '), strong(top.name), ...ends, plain(`.${none.length ? ` It hardly moves with ${orList(none)}.` : ''}`)];
}

// ---- Every case at once (0149) ------------------------------------------------------------------------------------------

/** The cases that ran on what's set now, and how far each is from the scenario as it is. */
const standing = (view: Pick<ScheduleCasesView, 'base' | 'cases'>, m: Measure) => view.cases.flatMap((c) => (c.run?.figures && !c.run.changed && !c.run.refused ? [{ name: c.name, run: c.run, d: apart(m, view.base, c.run) }] : []));
/** What coming first is, by the measure: for waste, neither better nor worse, it's moving the most of it. */
const FIRST: Record<BuiltMeasure, { most: boolean; words: string }> = {
  finish: { most: false, words: 'finishes soonest, on' },
  coal: { most: true, words: 'digs the most coal in the first 12 months,' },
  waste: { most: true, words: 'moves the most waste in the first 12 months,' },
  ratio: { most: false, words: 'has the lowest strip ratio over the first 12 months,' },
  waited: { most: false, words: 'waits the least for trucks,' },
  product: { most: true, words: 'makes the most product in the first 12 months,' },
  worth: { most: true, words: 'makes the product worth the most in the first 12 months,' },
  cost: { most: false, words: 'costs the least in the first 12 months,' },
  a_bcm: { most: false, words: 'costs the least a BCM of waste in the first 12 months,' },
  in_ramps: { most: false, words: "holds the least coal in its ramps at a month's end," },
  left: { most: false, words: 'leaves the least coal under its last ramps,' },
  no_way_out: { most: false, words: 'digs the fewest pieces with no way out,' },
};
/** How far from the scenario, in a sentence: `17 days before Base`, `10 kt more than Base`. */
const fromWords = (m: Measure, d: number, base: string) => (m.key === 'finish' ? apartWords(m, d).replace(/sooner$/, 'before').replace(/later$/, 'after') : `${apartWords(m, d)} than`) + ` ${base}`;

/**
 * What the Cases sheet opens with: which case comes first by the measure picked, the scenario itself where none beats it, and
 * which comes last, with the hours it waited for trucks where that's more than the scenario does. Nothing until a case has run.
 */
export function caseLead(view: Pick<ScheduleCasesView, 'name' | 'base' | 'cases'>, m: Measure): Said {
  const ran = standing(view, m);
  if (!view.base?.figures || !ran.length) return [];
  const at = ran.flatMap((c) => (c.d === null ? [] : [{ ...c, d: c.d }]));
  const out: Said = [];
  const own = ownName(m.key);
  const { most, words } = own === null ? FIRST[m.key as BuiltMeasure] : { most: true, words: `has the highest ${own} over the first 12 months,` };
  const sorted = [...at].sort((a, b) => (most ? b.d - a.d : a.d - b.d));
  const [best, worst] = [sorted[0], sorted[sorted.length - 1]];
  const ahead = (c: typeof best) => !nothing(m, c.d) && c.d > 0 === most;
  const behind = (c: typeof best) => !nothing(m, c.d) && c.d > 0 !== most;
  if (best && !ahead(best) && !behind(worst)) out.push(plain(`${at.length === 1 ? `${best.name} doesn't move` : 'None of these cases moves'} ${lower(m.words)}: `), strong(valueWords(m, view.base)), plain(', as it is.'));
  else if (best) {
    if (ahead(best)) {
      out.push(strong(best.name), plain(` ${words} `), strong(valueWords(m, best.run)), plain(`, ${fromWords(m, best.d, view.name)}.`));
      if (m.key === 'finish') out.push(...leavesMore(view.base, best.run, best.name));
    } else out.push(strong(view.name), plain(` ${words} `), strong(valueWords(m, view.base)), plain(', with nothing changed.'));
    if (behind(worst)) {
      const waited = worst.run.measures?.waited ?? 0;
      const trucks = m.key === 'finish' && waited > (view.base.measures?.waited ?? 0) + 1 ? `, with ${fmt(waited)} hours spent waiting for trucks` : '';
      out.push(plain(` ${worst.name} ${m.key === 'finish' ? 'finishes' : 'comes last,'} ${fromWords(m, worst.d, view.name)}${trucks}.`));
    }
  }
  // One that leaves other tasks undone has no finish to hold against the scenario's.
  const undone = m.key === 'finish' ? ran.filter((c) => c.d === null).map((c) => c.name) : [];
  if (undone.length) out.push(plain(`${out.length ? ' ' : ''}${undone.length === 1 ? `${undone[0]} leaves` : `${numbered(undone.length, 'case')} leave`} other tasks undone, so ${undone.length === 1 ? "its finish isn't" : "their finishes aren't"} compared.`));
  return out;
}
/** What every case digs alike in the first 12 months, which the measure picked isn't: `All three dig the same coal and waste…`. */
export function alikeWords(view: Pick<ScheduleCasesView, 'name' | 'base' | 'cases' | 'waste' | 'coal'>, m: Measure): string {
  const ran = standing(view, m);
  if (!view.base?.figures || !ran.length) return '';
  const same = (['coal', 'waste'] as const).filter((k) => {
    const of = measureOf(view, k);
    const level = (r: CaseRunView) => {
      const d = apart(of, view.base, r);
      return d !== null && nothing(of, d);
    };
    return k !== m.key && view[k].length > 0 && ran.every((c) => level(c.run));
  });
  const n = ran.length + 1;
  return same.length ? `${n === 2 ? `${ran[0].name} and ${view.name}` : `All ${['three', 'four', 'five', 'six', 'seven', 'eight', 'nine'][n - 3] ?? fmt(n)}`} dig the same ${same.join(' and ')} in the first 12 months.` : '';
}
export interface CaseBar {
  name: string;
  d: number;
  /** Its length against the longest, 0 to 1. */
  length: number;
  tone: 'better' | 'worse' | '';
  words: string;
}
/** A bar a case for how far it is from the scenario, in the order of the table; one not run on what's set now has none. */
export function caseBars(view: Pick<ScheduleCasesView, 'base' | 'cases'>, m: Measure): CaseBar[] {
  const at = standing(view, m).flatMap((c) => (c.d === null ? [] : [{ name: c.name, d: c.d }]));
  const most = Math.max(...at.map((c) => (nothing(m, c.d) ? 0 : Math.abs(c.d))), 0);
  return at.map((c) => ({ ...c, length: nothing(m, c.d) ? 0 : Math.abs(c.d) / most, tone: toneOf(m, c.d), words: apartWords(m, c.d) }));
}

// ---- Two cases side by side (CL3) -------------------------------------------------------------------------------------

const dayOf = (stamp: string) => Date.parse(`${stamp.slice(0, 10)}T00:00:00Z`) / 86_400_000;
const ends = (r: CaseRunView) => (r.figures ? dayOf(r.figures.start) + r.figures.finish_hour / 24 : null);
/** How far one run is from another, neither of them the scenario as it is; as `apart`, none with other tasks left undone. */
export function between(m: Measure, a: CaseRunView, b: CaseRunView): number | null {
  if (m.key !== 'finish') return apart(m, a, b);
  const [x, y] = [ends(a), ends(b)];
  return x === null || y === null || a.figures?.undone !== b.figures?.undone ? null : y - x;
}
/** Where a run sits along the bridge: its own value, a finish by its day. */
const placeOf = (m: Measure, r: CaseRunView) => (m.key === 'finish' ? ends(r) : valueOf(m, r));

/** A difference in a few words: `Trucks +6`; `Without trucks +6` where going to the second takes it out. */
export function differenceWords(d: CaseDifference): string {
  const w = d.changes.length === 1 ? changeWords(d.changes[0]) : d.name || d.changes.map(changeWords).join(', ');
  return d.off ? `Without ${lower(w)}` : w;
}
export interface BridgeRow {
  words: string;
  /** The run it lands on, and how far from the one before; the two ends have no step of their own. */
  run: CaseRunView;
  from: number | null;
  to: number | null;
  d: number | null;
  end: boolean;
  /** What its changes did to the setup. */
  said: string[];
}
/** The bridge: the first case, each step, the second. */
export function bridgeRows(c: CasesCompared, m: Measure, names: [string, string]): BridgeRow[] {
  const end = (k: number, words: string): BridgeRow => ({ words, run: c.runs[k], from: placeOf(m, c.runs[k]), to: placeOf(m, c.runs[k]), d: null, end: true, said: [] });
  const steps = c.bridge.map((s): BridgeRow => {
    const its = s.differences.map((k) => c.differences[k]);
    const [a, b] = [c.runs[s.from], c.runs[s.to]];
    return { words: its.map(differenceWords).join(' and '), run: b, from: placeOf(m, a), to: placeOf(m, b), d: between(m, a, b), end: false, said: its.flatMap((d) => d.said) };
  });
  return [end(0, names[0]), ...steps, end(1, names[1])];
}
export interface Worth {
  words: string;
  said: string[];
  /** In the first case by itself, and taken back out of the second. */
  alone: CaseRunView;
  out: CaseRunView;
  aloneBy: number | null;
  outBy: number | null;
}
export const worthOf = (c: CasesCompared, m: Measure): Worth[] =>
  c.differences.map((d) => {
    const [alone, out] = [c.runs[d.alone], c.runs[d.out]];
    return { words: differenceWords(d), said: d.said, alone, out, aloneBy: between(m, c.runs[0], alone), outBy: between(m, c.runs[1], out) };
  });

/** How the second stands against the first, which change did the most, and the one that hangs the most on the others. */
export function compareLead(c: CasesCompared, m: Measure, names: [string, string]): Said {
  const [a, b] = names;
  if (!c.differences.length) return [strong(a), plain(' and '), strong(b), plain(same(a, b) ? ' are the same case. Pick two that differ.' : ' make the same changes. Pick two that differ.')];
  const d = between(m, c.runs[0], c.runs[1]);
  const by = apartWords(m, d, c.runs[0], c.runs[1]);
  const first: Said = d === null ? [strong(b), plain(': '), strong(by), plain(` against ${a}.`)] : nothing(m, d) ? [strong(b), plain(` moves ${lower(m.words)} by nothing against ${a}.`)] : [strong(b), plain(m.key === 'finish' ? ' ends ' : ' gives '), strong(by), plain(` ${/(later|sooner|more|less|higher|lower)$/.test(by) ? 'than' : 'against'} ${a}.`)];
  const steps = bridgeRows(c, m, names).filter((r) => !r.end);
  const big = [...steps].sort((x, y) => Math.abs(y.d ?? 0) - Math.abs(x.d ?? 0))[0];
  const most: Said = steps.length > 1 && big?.d && !nothing(m, big.d) ? [plain(' '), strong(big.words), plain(' does the most, '), strong(apartWords(m, big.d)), plain('.')] : [];
  // Worth one thing by itself and another among the rest: more than a twentieth of the whole apart.
  const gap = worthOf(c, m)
    .flatMap((w) => (w.aloneBy === null || w.outBy === null ? [] : [{ ...w, g: Math.abs(-w.outBy - w.aloneBy) }]))
    .sort((x, y) => y.g - x.g)[0];
  // The change just said to do the most, worth by itself what it does there: only what undoing it does is news.
  const again = most.length > 0 && gap && same(gap.words, big.words) && apartWords(m, gap.aloneBy) === apartWords(m, big.d);
  const hangs: Said = c.differences.length > 1 && gap && !nothing(m, gap.g) && gap.g > Math.abs(d ?? 0) / 20 ? [...(again ? [plain(` Undo it in ${b} and that's `)] : [plain(' '), strong(gap.words), plain(' on its own gives '), strong(apartWords(m, gap.aloneBy)), plain(`; undo it in ${b} and that's `)]), strong(apartWords(m, gap.outBy)), plain('.')] : [];
  return [...first, ...most, ...hangs, ...(m.key === 'finish' ? leavesMore(c.runs[0], c.runs[1], b) : [])];
}
/** Where a ramp moved leaves another amount of coal for good, that a finish isn't like for like: it has less to dig, or more. */
export function leavesMore(a: CaseRunView, b: CaseRunView, name: string): Said {
  const d = (b.measures?.left ?? 0) - (a.measures?.left ?? 0);
  if (!a.figures || !b.figures || Math.abs(d) < 0.5) return [];
  return [plain(' '), strong(name), plain(` leaves ${fmt(Math.abs(d))} t ${d > 0 ? 'more' : 'less'} coal under its last ramps, so it has ${d > 0 ? 'less' : 'more'} to dig.`)];
}

/** A run by month: each process's work, the reporting fields, what its coal makes, altogether, by product and in money, then what it costs. */
function seriesOf(r: CaseRunView): CaseSeries[] {
  const [f, p] = [r.figures, r.figures?.product];
  const made = p ? [{ name: 'Product made', unit: 't', months: (f?.months ?? []).map((_, k) => p.made.reduce((sum, m) => sum + (m.months[k] ?? 0), 0)) }, ...p.made.map((m) => ({ ...m, name: `Product made: ${m.name}` })), ...(p.worth.length ? [{ name: 'Product worth', unit: '$', months: p.worth }] : [])] : [];
  const costs = f?.costs ?? [];
  const cost = costs.length ? [{ name: 'Cost', unit: '$', months: (f?.months ?? []).map((_, k) => costs.reduce((sum, c) => sum + (c.months[k] ?? 0), 0)) }, ...costs.map((c) => ({ ...c, name: `Cost: ${c.name}` }))] : [];
  const waiting = (f?.ramps?.waiting ?? []).map((w) => ({ ...w, name: `In ramps at the month's end: ${w.name}` }));
  return [...(f?.done ?? []), ...(f?.fields ?? []), ...(f?.measures ?? []), ...made, ...cost, ...waiting];
}
/** What can be read by month. */
export const seriesNames = (c: CasesCompared): string[] => [...new Set(c.runs.slice(0, 2).flatMap((r) => seriesOf(r).map((s) => s.name)))];
/** One of them in both, month by month of the calendar, as either may start or end before the other. */
export function monthsOf(c: CasesCompared, name: string): { months: string[]; unit: string; of: [(number | null)[], (number | null)[]] } {
  const read = c.runs.slice(0, 2).map((r) => {
    const s = seriesOf(r).find((x) => x.name === name);
    return { unit: s?.unit ?? '', at: new Map((r.figures?.from ?? []).map((f, k) => [f.slice(0, 7), s?.months[k] ?? null])) };
  });
  const months = [...new Set(read.flatMap((r) => [...r.at.keys()]))].sort();
  return { months: months.map((k) => periodWords(k)), unit: read[0].unit || read[1]?.unit || '', of: [months.map((k) => read[0].at.get(k) ?? null), months.map((k) => read[1]?.at.get(k) ?? null)] };
}

export type DugKind = 'sooner' | 'later' | 'same' | 'first' | 'second' | 'none';
/** The pit's colours: sooner and later from pale to full by how many days, and what only one of them digs. */
export const DUG_COLOURS = { sooner: 0x1f5fa8, later: 0xc4622d, same: 0xdfe3e8, first: 0x4b5563, second: 0x7c4fb0 };
/** When a row is dug in the second against the first: days, and which it is. */
export function dugApart(c: CasesCompared, row: number): { kind: DugKind; days: number } {
  const [a, b] = [c.dug[0][row] ?? null, c.dug[1][row] ?? null];
  if (a === null || b === null) return { kind: a === null ? (b === null ? 'none' : 'second') : 'first', days: 0 };
  const days = (b - a) / 24;
  return { kind: days < -0.5 ? 'sooner' : days > 0.5 ? 'later' : 'same', days };
}
export interface PitApart {
  count: Record<DugKind, number>;
  /** The most days either way. */
  sooner: number;
  later: number;
  /** A row's colour; none for one neither digs. */
  colour: (row: number) => number | null;
}
export function pitApart(c: CasesCompared): PitApart {
  const all = c.dug[0].map((_, r) => dugApart(c, r));
  const count: Record<DugKind, number> = { sooner: 0, later: 0, same: 0, first: 0, second: 0, none: 0 };
  let [sooner, later] = [0, 0];
  for (const { kind, days } of all) {
    count[kind]++;
    sooner = Math.max(sooner, -days);
    later = Math.max(later, days);
  }
  // A week is the least that shows at full: a day or two apart stays pale.
  const most = Math.max(7, sooner, later);
  const mixed = (to: number, t: number) => [16, 8, 0].reduce((out, s) => out + (Math.round(((DUG_COLOURS.same >> s) & 255) + (((to >> s) & 255) - ((DUG_COLOURS.same >> s) & 255)) * t) << s), 0);
  const colour = (row: number) => {
    const { kind, days } = all[row] ?? { kind: 'none', days: 0 };
    if (kind === 'none') return null;
    return kind === 'sooner' || kind === 'later' ? mixed(DUG_COLOURS[kind], 0.2 + 0.8 * (Math.abs(days) / most)) : DUG_COLOURS[kind];
  };
  return { count, sooner, later, colour };
}
/** When a row is dug in both, in words: `12 Mar 2028 in Base, 2 Feb 2028 in Dig harder, 39 days sooner`. */
export function dugWords(c: CasesCompared, row: number, names: [string, string]): string {
  const start = c.runs[0].figures?.start ?? '';
  const day = (h: number | null | undefined) => (h === null || h === undefined ? 'not dug' : dayWords((dayOf(start) + h / 24) * 86_400_000));
  const { kind, days } = dugApart(c, row);
  if (kind === 'none') return 'not dug in either';
  const n = Math.round(Math.abs(days));
  return `${day(c.dug[0][row])} in ${names[0]}, ${day(c.dug[1][row])} in ${names[1]}${kind === 'same' ? ', the same' : kind === 'sooner' || kind === 'later' ? `, ${fmt(n)} day${n === 1 ? '' : 's'} ${kind}` : ''}`;
}

// ---- Rows an edit writes ----------------------------------------------------------------------------------------------

/** The rows of a lever or a case, by its name, from 0. */
export const rowsNamed = (t: Rows, column: 'lever' | 'case', name: string) => t.rows.flatMap((r, k) => (same(cell(t, r, column), name) ? [k] : []));
export const setRow = (t: Rows, row: number, values: Record<string, string>) => t.rows.map((r, k) => (k === row ? put(t, r, values) : r));
export const renamed = (t: Rows, column: 'lever' | 'case', name: string, to: string) => t.rows.map((r) => (same(cell(t, r, column), name) ? put(t, r, { [column]: to }) : r));
export const without = (t: Rows, column: 'lever' | 'case', name: string) => t.rows.filter((r) => !same(cell(t, r, column), name));
export const addLever = (t: Rows, values: Record<string, string>) => [...t.rows, put(t, blank(t), values)];
/** A change last in its case; a case with no changes yet has it on the row that names it. */
export function addChange(t: Rows, name: string, values: Record<string, string>): string[][] {
  const its = rowsNamed(t, 'case', name);
  const bare = its.find((k) => !cell(t, t.rows[k], 'part') && !cell(t, t.rows[k], 'to'));
  const row = put(t, blank(t), { ...values, case: name });
  if (bare !== undefined) return t.rows.map((r, k) => (k === bare ? put(t, r, { ...values, case: name }) : r));
  const to = its.length ? its[its.length - 1] + 1 : t.rows.length;
  return [...t.rows.slice(0, to), row, ...t.rows.slice(to)];
}
/** A change taken out: a case's last leaves its name, so the case is still there with none. */
export function removeChange(t: Rows, row: number): string[][] {
  const name = cell(t, t.rows[row], 'case');
  if (rowsNamed(t, 'case', name).length > 1) return t.rows.filter((_, k) => k !== row);
  return t.rows.map((r, k) => (k === row ? put(t, blank(t), { case: name }) : r));
}
export function copied(t: Rows, name: string, to: string): string[][] {
  const its = rowsNamed(t, 'case', name);
  const last = its[its.length - 1] ?? t.rows.length - 1;
  return [...t.rows.slice(0, last + 1), ...its.map((k) => put(t, t.rows[k], { case: to })), ...t.rows.slice(last + 1)];
}
/** A name not taken yet: the words, then with 2, 3… */
export function freeName(words: string, taken: string[]): string {
  let name = words;
  for (let k = 2; taken.some((n) => same(n, name)); k++) name = `${words} ${k}`;
  return name;
}
/** The next case's name: Case 1, Case 2… */
export function nextCase(taken: string[]): string {
  let k = 1;
  while (taken.some((n) => same(n, `Case ${k}`))) k++;
  return `Case ${k}`;
}

// ---- Picking a number -------------------------------------------------------------------------------------------------

/** The columns of each part a change may be picked on, for the cells the pages mark to right-click; the engine's own list. */
export const NUMBER_COLUMNS: Record<string, readonly string[]> = {
  rates: ['rate'],
  equipment: ['count', 'arrives', 'leaves', 'calendar', 'fewest trucks'],
  calendars: ['hours', 'availability', 'utilisation', 'count'],
  downtime: ['hours', 'from', 'to'],
  trucks: ['trucks', 'waste', 'coal', 'fixed minutes', 'site factor'],
  cycles: ['minutes'],
  tips: ['from', 'to', 'pick', 'swell'],
  releases: ['lag', 'from', 'up'],
  roads: ['limit', 'resistance', 'from', 'to'],
  speeds: ['loaded', 'empty'],
  costs: ['rate'],
  dependencies: ['lag', 'on', 'down'],
  processes: ['on'],
  products: ['at least', 'at most', 'highest cut', 'least tonnes', 'most tonnes', 'efficiency', 'rank'],
  prices: ['price', 'base', 'off per 1'],
  plant: ['density', 'feed rate', 'shortest campaign', 'most changes', 'wash cost'],
  stockpiles: ['start', 'room', 'trains'],
};
/** What a cell that shows a number of the setup carries, so a right-click on it knows which; nothing on any other, or where
 * its table hasn't that column yet. */
export const numberCell = (part: string, row: number, column: string, t?: Pick<Rows, 'columns'> | null): Record<string, string> => (NUMBER_COLUMNS[part]?.some((c) => same(c, column)) && (!t || t.columns.some((c) => same(c.name, column))) ? { 'data-number': `${part}|${row}|${column.toLowerCase()}` } : {});
/** The row that says a number said once on any of these: the first with it, else the first of them. */
export const rowThatSays = (t: Rows, rows: readonly number[], column: string) => rows.find((r) => cell(t, t.rows[r] ?? [], column)) ?? rows[0];
/** Its cell marked, where the table has a row for it; `on` holds a row to words in other columns. */
export function saidCell(part: string, t: Rows | null, column: string, on: Record<string, string> = {}): Record<string, string> {
  if (!t) return {};
  const row = rowThatSays(t, t.rows.flatMap((r, k) => (Object.entries(on).every(([c, w]) => same(cell(t, r, c), w)) ? [k] : [])), column);
  return row === undefined ? {} : numberCell(part, row, column, t);
}
export interface NumberAt {
  part: string;
  row: number;
  column: string;
}
export function numberFrom(words: string | undefined): NumberAt | null {
  const [part, row, column] = (words ?? '').split('|');
  return part && column ? { part, row: Number(row), column } : null;
}

export type How = 'to' | 'by' | 'by %' | 'add like' | 'use';
export const HOW_WORDS: Record<How, string> = { to: 'To', by: 'Up or down by', 'by %': 'By a per cent', 'add like': 'Another like it', use: 'Use' };
const isDay = (w: string) => /^\d{4}-\d{2}-\d{2}/.test(w);
const isNumber = (w: string) => w !== '' && Number.isFinite(Number(w));
/** The words a switch, a setting or a unit's calendar (one of `calendars`) may be; none where any will do. */
export const choicesFor = (column: string, calendars: string[] = []): string[] => (same(column, 'calendar') ? calendars : same(column, 'on') ? ['no', 'yes'] : same(column, 'truck limit') ? ['off', 'on'] : same(column, 'truck share') ? ['soonest', 'evenly'] : []);
/** How a cell may be changed: a word only to another, a day by days, a number, or what names one, any way. */
export function howsFor(column: string, now: string): How[] {
  if (choicesFor(column).length || same(column, 'calendar') || !now.trim()) return ['to'];
  // A ramp moves along its strip by blocks, or to another first one.
  if (same(column, 'down')) return ['by', 'to'];
  return isDay(now) ? ['by', 'to'] : ['by %', 'by', 'to'];
}
/** What a change starts as: rates and cycle times 10 %, a calendar's shares 5 points, trucks 15 %, a day 30 days. */
export function firstMove(column: string, now: string): { how: How; low: string; high: string } {
  const hows = howsFor(column, now);
  const n = Number(now);
  if (hows.length === 1) return { how: 'to', low: '', high: choicesFor(column).find((c) => !same(c, now)) ?? '' };
  if (isDay(now)) return { how: 'by', low: '-30', high: '30' };
  if (same(column, 'down')) return { how: 'by', low: '-1', high: '1' };
  // A limit moves a little, a cut by the step a washery is tested at.
  if (same(column, 'at least') || same(column, 'at most')) return { how: 'by %', low: '-5', high: '5' };
  if (same(column, 'density') || same(column, 'highest cut')) return { how: 'by', low: '-0.05', high: '0.05' };
  if (same(column, 'rank') || same(column, 'most changes') || same(column, 'efficiency')) return { how: 'by', low: n > 1 ? '-1' : '', high: same(column, 'efficiency') && n + 1 > 100 ? '' : '1' };
  if (same(column, 'availability') || same(column, 'utilisation')) return { how: 'by', low: '-5', high: isNumber(now) && n + 5 > 100 ? '' : '5' };
  if (isNumber(now) && (same(column, 'trucks') || same(column, 'count') || same(column, 'fewest trucks'))) {
    const by = Math.max(1, Math.round(n * 0.15));
    return { how: 'by', low: n > by ? String(-by) : '', high: String(by) };
  }
  return { how: 'by %', low: '-10', high: '10' };
}
/** The rows a change picked on a cell starts on: what a truck carries is its fleet's, on each of its rows; else that row. */
export const firstPlace = (column: string, places: CasePlace[]) => ((same(column, 'waste') || same(column, 'coal')) && places.length > 1 ? Math.max(0, places.findIndex((p) => p.on.length === 1 && p.rows.length > 1)) : 0);
/** A lever's or a change's name from what it moves: `EX1 Prestrip rate`, `Every rate`. */
export function nameFor(n: CaseNumbers, p: CasePlace | undefined, column: string, how: How, to: string): string {
  if (how === 'add like') return to.trim() ? `Add ${to.trim()}` : 'Another unit';
  if (same(n.part, 'settings')) return column.charAt(0).toUpperCase() + column.slice(1);
  const on = (p?.on ?? []).filter((w) => !w.includes(':')).join(' ');
  if (same(column, 'down') && on) {
    const ramp = /^ramp\b/i.test(on) ? on : `Ramp ${on}`;
    return /^(from|blocks?)\s/i.test(to.trim()) ? ramp : `${ramp}'s first block`;
  }
  return on ? `${on} ${column}` : `Every ${column}`;
}
/** What a swap is of: `Deposit`, `EX1's path`, `Every path`. */
export const swapWords = (s: CaseSwap) => (same(s.part, 'paths') ? (s.unit ? `${s.unit}'s path` : 'Every path') : s.words);
/** A swap's name as a change: `Calendars: Night roster`, `EX1's path from Other end first`. */
export const swapName = (s: CaseSwap, to: string) => (to ? `${swapWords(s)}${same(s.part, 'paths') ? ' from ' : ': '}${to}` : swapWords(s));
/** The rows of a table that hold every word typed, in any column. */
export function rowsHolding(n: CaseNumbers, typed: string): number[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  return n.rows.flatMap((r, k) => (words.every((w) => r.some((c) => c.toLowerCase().includes(w))) ? [k] : []));
}
