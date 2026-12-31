/**
 * What the Blend page says in money (decision 0135, "Product pricing plan" PC2), kept free of React: what the plan is
 * worth and what each step down from the perfect cut costs, the plan by price beside the same by rank, and the Prices
 * table a product a row and a date a column. Every dollar is one the engine wrote; only sums and words are made here.
 */
import type { BlendView } from '@/bridge';
import { alike, type Answer, answersOf, answerWords, blankRow, cell, NOTHING, oneOf, periodRows, qualityIn, qualityText, type Rows, withCell } from './blendSums.ts';
import { kt, MONTHS, periodWords } from './format.ts';

// ---- Money in words ----------------------------------------------------------------------------------------------------

/** Under $50,000 is nothing to a plan's worth: it reads as $0.0 M. */
const NO_MONEY = 50_000;
/** Money in millions: `$1,258 M`, `$44.8 M`, `−$0.4 M`. */
export function millions(v: number): string {
  const a = Math.abs(v) / 1e6;
  const words = a.toLocaleString('en-AU', a < 100 ? { minimumFractionDigits: 1, maximumFractionDigits: 1 } : { maximumFractionDigits: 0 });
  return `${v < 0 && /[1-9]/.test(words) ? '−' : ''}$${words} M`;
}
/** A change in words, `+44 kt` or `−$1.2 M`; `same` where it would read as none. */
export function change(d: number, words: (v: number) => string): string {
  const w = words(Math.abs(d));
  return /[1-9]/.test(w) && w !== words(0) ? `${d < 0 ? '−' : '+'}${w}` : 'same';
}
/** What a step from one worth to the next costs: `Its densities and campaigns cost $17.1 M`. */
export const costsMoney = (what: string, from: number, to: number) => `${what} ${Math.abs(from - to) < NO_MONEY ? 'cost nothing' : `${to < from ? 'cost' : 'add'} ${millions(Math.abs(from - to))}`}`;

// ---- What it's worth ---------------------------------------------------------------------------------------------------

const add = (values: readonly number[]) => values.reduce((a, b) => a + b, 0);
/** An answer, or the plan by its campaign rules alone, before its hours, piles and trains. */
type Step = Answer | 'even';
type Period = BlendView['periods'][number];

/** What a product sells for by an answer in a period. */
function valueOf(p: Period, k: number, of: Step): number {
  const m = p.made[k];
  return (of === 'ideal' ? m?.value : of === 'plant' ? m?.plant?.value : of === 'even' ? m?.plan?.by_rules_value : m?.plan?.value) ?? 0;
}
const washingOf = (p: Period, of: Step) => (of === 'even' ? p.washing?.by_rules : p.washing?.[of]) ?? 0;

export interface Money {
  /** A product each. */
  sells: number[];
  washing: number;
  /** Products less washing. */
  worth: number;
}
/** What an answer sells for and is worth over a period, or over the run; none where its products have no prices. */
export function moneyAt(view: BlendView, at: number | null, of: Step): Money | null {
  if (!view.valued) return null;
  const periods = at === null ? view.periods : view.periods.slice(at, at + 1);
  const sells = view.products.map((_, k) => add(periods.map((p) => valueOf(p, k, of))));
  const washing = add(periods.map((p) => washingOf(p, of)));
  return { sells, washing, worth: add(sells) - washing };
}

export interface WorthStep {
  key: Step;
  words: string;
  worth: number;
  /** What the step down to it costs; empty on the first. */
  cost: string;
}
export interface WorthSum {
  /** From the most the coal allows down to the answer that counts. */
  steps: WorthStep[];
  sells: number;
  washing: number;
  worth: number;
  /** What a tonne of coal is worth, and which tonnes: those washed, or with no plan all that was dug. */
  tonne: number | null;
  per: string;
}
/** What the whole run is worth, step by step; none where its products have no prices. */
export function worthSum(view: BlendView): WorthSum | null {
  const all = answersOf(view);
  const lead = all[all.length - 1];
  const counts = moneyAt(view, null, lead);
  if (!counts) return null;
  const own = !!view.plant?.used;
  const keys: Step[] = [...all.slice(0, -1), ...(view.rated ? (['even'] as const) : []), lead];
  const why: Record<Step, string> = {
    ideal: '',
    plant: "The plant's cuts and losses",
    even: own ? 'The campaign rules' : 'Its densities and campaigns',
    plan: view.rated ? 'Hours, trains and the coal already on piles' : own ? 'The campaign rules' : 'Its densities and campaigns',
  };
  const names: Record<Step, string> = { ...answerWords(view), even: 'Its campaigns' };
  const worths = keys.map((k) => moneyAt(view, null, k)?.worth ?? 0);
  const steps = keys.map((key, n): WorthStep => ({ key, words: names[key], worth: worths[n], cost: n ? costsMoney(why[key], worths[n - 1], worths[n]) : '' }));
  const washed = view.rated ? add(view.periods.map((p) => p.run?.washed ?? 0)) : view.planned ? add(view.periods.flatMap((p) => p.campaigns.map((c) => c.fed))) : 0;
  const tonnes = view.planned ? washed : add(view.periods.flatMap((p) => p.coal.map((c) => c.tonnes)));
  return { steps, sells: add(counts.sells), washing: counts.washing, worth: counts.worth, tonne: tonnes > 0 ? counts.worth / tonnes : null, per: view.planned ? 'A ROM tonne washed' : 'A ROM tonne dug' };
}

/** What a plan is called where its worth is said. */
const thisPlan = (view: BlendView) => (view.planned ? 'this plan' : view.plant?.used ? "the plant's best" : 'the ideal');

export interface WorthLead {
  /** What comes before the money, the money, and how it stands to the plan by rank. */
  before: string;
  worth: string;
  against: string;
  /** `against` said in bold: it's more. */
  more: boolean;
  /** The plan by rank was worth more, and is the one kept. */
  rank: boolean;
  after: string;
}
/** What the plan is worth and what price did, in a sentence or two; none where its products have no prices. */
export function worthLead(view: BlendView): WorthLead | null {
  const sum = worthSum(view);
  if (!sum) return null;
  const said = { worth: millions(sum.worth), against: '', more: false, rank: false, after: keptWords(view) };
  if (!view.by_price) return { ...said, before: `Made by rank, ${thisPlan(view)} is worth` };
  if (view.beside && !view.plan_by_price) return { ...said, before: "The plan by rank is worth more here, so it's the one kept:", rank: true };
  const more = view.beside ? view.beside.price.worth - view.beside.rank.worth : null;
  const against = more === null ? '' : Math.abs(more) < NO_MONEY ? 'the same as by rank' : more > 0 ? `${millions(more)} more than by rank` : `${millions(-more)} less than by rank, to make its least tonnes`;
  return { ...said, before: `Made by price, ${thisPlan(view)} is worth`, against, more: more !== null && more >= NO_MONEY };
}
/** Hours the plant had to spare and left, for coal worth more later. */
export function keptWords(view: BlendView): string {
  const kept = view.periods.flatMap((p) => (p.run?.held === 'Kept' ? [p.run.kept] : []));
  if (!kept.length) return '';
  const by = oneOf(view.state.by);
  return `In ${kept.length} ${by}${kept.length === 1 ? '' : 's'} the plant had hours to spare and kept coal, at most ${kt(Math.max(...kept))}, for a later blend worth more.`;
}

export interface ChangedRow {
  what: string;
  /** The product's place; none for a sum. */
  product: number | null;
  rank: string;
  price: string;
  change: string;
}
/** The plan by rank beside the same by price: each product, product in all, then what each is worth. */
export function changedRows(view: BlendView): ChangedRow[] {
  const b = view.beside;
  if (!b || !view.by_price) return [];
  const row = (what: string, product: number | null, rank: number, price: number, words: (v: number) => string): ChangedRow => ({ what, product, rank: words(rank), price: words(price), change: change(price - rank, words) });
  return [...view.products.map((p, k) => row(p.name, k, b.rank.made[k] ?? 0, b.price.made[k] ?? 0, kt)), row('Product in all', null, add(b.rank.made), add(b.price.made), kt), row('Worth', null, b.rank.worth, b.price.worth, millions)];
}

/** Whether price left a product out that by rank is made, so its coal went where it's worth more. */
export const priceLeftOut = (view: BlendView, k: number) => view.plan_by_price && !!view.beside && (view.beside.price.made[k] ?? 0) < NOTHING && (view.beside.rank.made[k] ?? 0) >= NOTHING;

/** Tonnes a period may be under a contract and not be short: the campaigns' own tolerance. */
const SHORT = 10;
/** Whether a product's least tonnes were made, over a period or the run; empty where none are asked for. */
export function leastWords(view: BlendView, at: number | null, k: number): { words: string; short: boolean } {
  const lead = answersOf(view).at(-1) as Answer;
  const asked = (at === null ? view.periods : view.periods.slice(at, at + 1)).map((p) => p.made[k]).filter((m) => m?.least_tonnes != null);
  if (!asked.length) return { words: '', short: false };
  const by = oneOf(view.state.by);
  const short = asked.filter((m) => ((lead === 'ideal' ? m : m[lead])?.tonnes ?? 0) < (m.least_tonnes as number) - SHORT).length;
  if (at !== null) return { words: short ? `short this ${by}` : 'made', short: short > 0 };
  return { words: short ? `short in ${short} ${by}${short === 1 ? '' : 's'}` : `made every ${by}`, short: short > 0 };
}

/** A tonne's price as it reads: `$240`, or `$246.75`. */
export const tonnePrice = (v: number) => `$${v.toLocaleString('en-AU', Number.isInteger(Math.round(v * 100) / 100) ? {} : { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;

/** The periods a product's price changes in, with the new prices: `Thermal $240`. */
export function priceChanges(view: BlendView): { at: number; words: string }[] {
  if (!view.valued) return [];
  return view.periods.flatMap((p, k) => {
    const before = view.periods[k - 1];
    const now = before ? view.products.flatMap((x, n) => (p.made[n]?.price != null && before.made[n]?.price != null && Math.abs((p.made[n].price as number) - (before.made[n].price as number)) > 1e-9 ? [`${x.name} ${tonnePrice(p.made[n].price as number)}`] : [])) : [];
    return now.length ? [{ at: k, words: now.length > 2 ? `${now.length} prices change` : now.join(', ') }] : [];
  });
}

/** The by-period table's rows with the money after them, for the answer that counts: a header, then a row a period. */
export function periodRowsMoney(view: BlendView): (string | number)[][] {
  const rows = periodRows(view);
  if (!view.valued) return rows;
  const lead = answersOf(view).at(-1) as Answer;
  const of = `${lead === 'plan' ? ' planned' : lead === 'plant' ? " at the plant's best" : ''}, $`;
  const money = [
    [...view.products.flatMap((p) => [`${p.name} price, $/t`, `${p.name}${of}`]), 'Washing, $', 'Worth, $'],
    ...view.periods.map((p, k) => {
      const m = moneyAt(view, k, lead) as Money;
      return [...view.products.flatMap((_, n) => [p.made[n]?.price ?? '', m.sells[n]]), m.washing, m.worth];
    }),
  ];
  return rows.map((r, k) => [...r, ...money[k]]);
}

// ---- The Prices table --------------------------------------------------------------------------------------------------

/** How a price moves with a quality, as typed. */
export interface PriceMove {
  quality: string;
  base: string;
  off: string;
}
/** A product's price from a date, as its rows of the table have it. */
export interface PriceFrom {
  /** As it's written, `2028-01-01`; empty, from the start. */
  from: string;
  price: string;
  moves: PriceMove[];
}
export interface PriceSheet {
  product: string;
  /** Earliest first. */
  from: PriceFrom[];
}

/** The rows of the table with anything on them, each date's of a product together. */
export function pricesOf(t: Rows): PriceSheet[] {
  const out: PriceSheet[] = [];
  t.rows.forEach((row, r) => {
    if (row.every((w) => !w.trim())) return;
    const [product, from] = [cell(t, r, 'product'), cell(t, r, 'from')];
    let p = out.find((x) => alike(x.product, product));
    if (!p) out.push((p = { product, from: [] }));
    let f = p.from.find((x) => x.from === from);
    if (!f) p.from.push((f = { from, price: '', moves: [] }));
    f.price ||= cell(t, r, 'price');
    const move = { quality: cell(t, r, 'quality'), base: cell(t, r, 'base'), off: cell(t, r, 'off per 1') };
    if (move.quality || move.base || move.off) f.moves.push(move);
  });
  for (const p of out) p.from.sort((a, b) => (a.from < b.from ? -1 : a.from > b.from ? 1 : 0));
  return out;
}
export const pricesFor = (sheets: readonly PriceSheet[], product: string) => sheets.find((p) => alike(p.product, product)) ?? null;
/** The dates any price starts from, the earliest first; from the start isn't one. */
export const priceDates = (sheets: readonly PriceSheet[]) => [...new Set(sheets.flatMap((p) => p.from.map((f) => f.from)).filter(Boolean))].sort();
/** A product's price from a date as typed, and the one carried on to it where none is. */
export function priceCell(p: PriceSheet | null, from: string): { price: string; carried: string } {
  const before = p?.from.filter((f) => f.from < from && f.price).at(-1);
  return { price: p?.from.find((f) => f.from === from)?.price ?? '', carried: before?.price ?? '' };
}
/** The moves a product's price has, its first date's; `differ` where a later date has others, to change on Tables. */
export function movesOf(p: PriceSheet | null): { moves: PriceMove[]; differ: boolean } {
  const [first, ...rest] = p?.from ?? [];
  if (!first) return { moves: [], differ: false };
  const said = (f: PriceFrom) => JSON.stringify(f.moves.map((m) => [m.quality.toLowerCase(), m.base, m.off]));
  return { moves: first.moves, differ: rest.some((f) => said(f) !== said(first)) };
}

/** Which products can't be valued yet: no price at all, or none typed on one of its dates. */
export const unpriced = (sheets: readonly PriceSheet[], products: readonly string[]) => products.filter((name) => {
  const p = pricesFor(sheets, name);
  return !p || p.from.some((f) => !f.price);
});
/** What a price half typed in still needs, once every product has one. */
export function pricesUnfinished(sheets: readonly PriceSheet[], products: readonly string[]): string | null {
  for (const p of sheets.filter((x) => products.some((n) => alike(n, x.product))))
    for (const m of p.from.flatMap((f) => f.moves)) {
      if (!m.quality) return `${p.product}'s price needs the quality its base is of`;
      if (!m.base || !m.off) return `${p.product}'s price moves with ${qualityIn(m.quality)}, and needs ${!m.base && !m.off ? 'a base and what comes off' : m.base ? 'what comes off for each 1 over' : 'a base'}`;
    }
  return null;
}
const listed = (names: readonly string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`);
/** `Hard coking, Semi-soft and Thermal have no price yet`. */
export const noPriceWords = (names: readonly string[]) => `${listed(names)} ${names.length === 1 ? 'has' : 'have'} no price yet`;
/** What's said while a scenario made by price waits for prices; `last` how the blend still shown was made. */
export function unpricedWords(names: readonly string[], last: 'rank' | 'price' | null, byItself: boolean): string {
  const each = names.length === 1 ? 'it' : 'each';
  return `${noPriceWords(names)}. It${byItself ? "'s" : ' can be'} blended by price once ${each} has one${last ? `; this is the last blend${last === 'rank' ? ', by rank' : ''}` : ''}.`;
}
/** Asked for on a plan by rank with no worth to say; none where every product has a price. */
export const givePrices = (names: readonly string[], products: number) => (!names.length ? '' : names.length === products ? "Give the products prices to see what it's worth." : `Give ${listed(names)} a price too to see what it's worth.`);

const rowsAt = (t: Rows, product: string, from: string) => t.rows.map((_, r) => r).filter((r) => alike(cell(t, r, 'product'), product) && cell(t, r, 'from') === from && t.rows[r].some((w) => w.trim()));
const without = (t: Rows, gone: readonly number[]) => t.rows.filter((_, r) => !gone.includes(r));
/** Whether a row says more than which product and date it's for. */
const says = (t: Rows, r: number) => ['price', 'quality', 'base', 'off per 1', 'note'].some((c) => cell(t, r, c));
const row = (t: Rows, values: Record<string, string>) => Object.entries(values).reduce((r, [name, value]) => withCell(t, r, name, value), blankRow(t));
/** Rows put after a product's last, or at the end. */
function after(t: Rows, product: string, rows: string[][]): string[][] {
  const last = t.rows.findLastIndex((_, r) => alike(cell(t, r, 'product'), product));
  const at = last < 0 ? t.rows.length : last + 1;
  return [...t.rows.slice(0, at), ...rows, ...t.rows.slice(at)];
}

/**
 * A product's price from a date typed. A new date takes on how the price before it moves with quality, as each date's
 * rows say that for themselves. Emptied, a later date's rows go, so the price before it carries on; the first keeps how
 * it moves, for the price typed next.
 */
export function setPrice(t: Rows, product: string, from: string, value: string): string[][] {
  const its = rowsAt(t, product, from);
  if (value && !its.length) {
    const p = pricesFor(pricesOf(t), product);
    const moves = (p?.from.filter((f) => f.from < from).at(-1) ?? p?.from[0])?.moves ?? [];
    const first = { product, from, price: value };
    return after(t, product, moves.length ? moves.map((m, k) => row(t, { ...(k ? { product, from } : first), quality: m.quality, base: m.base, 'off per 1': m.off })) : [row(t, first)]);
  }
  if (!value && from) return without(t, its);
  // On the row that has it, or the date's first.
  const at = its.find((r) => cell(t, r, 'price')) ?? its[0];
  const next: Rows = { columns: t.columns, rows: t.rows.map((x, r) => (r === at ? withCell(t, x, 'price', value) : its.includes(r) ? withCell(t, x, 'price', '') : x)) };
  return without(next, its.filter((r) => !says(next, r)));
}

/** How a product's price moves with its `k`th quality changed, on every date it has; with no quality, not at all. */
export function setMove(t: Rows, product: string, k: number, change: Partial<PriceMove>): string[][] {
  const p = pricesFor(pricesOf(t), product);
  if (!p) return change.quality ? after(t, product, [row(t, { product, quality: change.quality })]) : t.rows;
  const cells: [string, string][] = change.quality === '' ? [['quality', ''], ['base', ''], ['off per 1', '']] : ([['quality', change.quality], ['base', change.base], ['off per 1', change.off]] as const).flatMap(([c, v]): [string, string][] => (v === undefined ? [] : [[c, v]]));
  let next = t;
  for (const { from } of p.from) {
    const its = rowsAt(next, product, from);
    const moving = its.filter((r) => ['quality', 'base', 'off per 1'].some((c) => cell(next, r, c)));
    const at = moving[k] ?? its.find((r) => !moving.includes(r)) ?? null;
    const set = (x: string[]) => cells.reduce((r, [name, value]) => withCell(next, r, name, value), x);
    const rows = at === null ? after(next, product, [set(row(next, { product, from }))]) : next.rows.map((x, r) => (r === at ? set(x) : x));
    next = { columns: t.columns, rows };
    next = { columns: t.columns, rows: without(next, rowsAt(next, product, from).filter((r) => !says(next, r))) };
  }
  return next.rows;
}
/** Every price from a date taken out: the ones before carry on. */
export const removeDate = (t: Rows, from: string) => without(t, t.rows.map((_, r) => r).filter((r) => cell(t, r, 'from') === from && t.rows[r].some((w) => w.trim())));
/** A product's prices named for it again, or with it taken out, gone. */
export const renamePrices = (t: Rows, product: string, name: string | null): string[][] => (name === null ? t.rows.filter((_, r) => !alike(cell(t, r, 'product'), product)) : t.rows.map((x, r) => (alike(cell(t, r, 'product'), product) ? withCell(t, x, 'product', name) : x)));

// ---- What's typed ------------------------------------------------------------------------------------------------------

/** A figure as typed, `$1,250.50` or `40,000 t`, as the table keeps it. */
export const plainNumber = (w: string) => w.replace(/[$,\s%]/g, '').replace(/t$/i, '');
/** A date as typed, `Jan 2028`, `2028-01`, `1/1/2028` or `15 Jan 2028`, as the table keeps it; null where it isn't one. */
export function dateTyped(words: string): string | null {
  const w = words.trim().toLowerCase();
  const month = (m: string) => MONTHS.findIndex((x) => m.startsWith(x.toLowerCase())) + 1;
  const forms: [RegExp, (m: string[]) => [number, number, number]][] = [
    [/^(\d{4})-(\d{1,2})(?:-(\d{1,2}))?$/, (m) => [+m[1], +m[2], +(m[3] ?? 1)]],
    [/^(?:(\d{1,2}) )?([a-z]{3,9}) (\d{4})$/, (m) => [+m[3], month(m[2]), +(m[1] ?? 1)]],
    [/^(?:(\d{1,2})\/)?(\d{1,2})\/(\d{4})$/, (m) => [+m[3], +m[2], +(m[1] ?? 1)]],
    [/^(\d{4})$/, (m) => [+m[1], 1, 1]],
  ];
  for (const [form, read] of forms) {
    const m = w.match(form);
    if (!m) continue;
    const [y, mo, d] = read(m as string[]);
    const day = new Date(Date.UTC(y, mo - 1, d));
    // The 31st of a month with 30 days isn't a date.
    return mo >= 1 && day.getUTCMonth() === mo - 1 && day.getUTCDate() === d ? day.toISOString().slice(0, 10) : null;
  }
  return null;
}
/** A date as a heading has it: `Jan 2028` for the first of a month, `15 Jan 2028` for any other day. */
export function fromWords(date: string): string {
  const m = date.match(/^(\d{4}-\d{2})-(\d{2})$/);
  return m ? `${m[2] === '01' ? '' : `${Number(m[2])} `}${periodWords(m[1])}` : date;
}
/** What a tonne sold at: `$246.75 a tonne at 13.5 % ash` where its price moves with that quality. */
export function soldAt(value: number, tonnes: number, moves: { name: string; value: number | null } | null): string {
  const a = value / tonnes;
  const money = moves ? `$${a.toLocaleString('en-AU', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}` : `$${Math.round(a).toLocaleString('en-AU')}`;
  const of = moves && moves.value !== null ? (/ash|sul(ph|f)ur|moist|volatile|^(vm|im|tm|fc|ts)$|phos/i.test(moves.name) ? ` at ${moves.value.toFixed(moves.value < 10 ? 2 : 1)} % ${qualityIn(moves.name)}` : ` at ${qualityIn(moves.name)} ${qualityText(moves.name, moves.value)}`) : '';
  return `${money} a tonne${of}`;
}
