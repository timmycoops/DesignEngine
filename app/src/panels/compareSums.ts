/**
 * Scenarios' products beside each other for the Blend page's Compare sheet (decision 0135, CB5), kept free of React: a row a
 * figure and a column a scenario, a product a period in each, and whatever sets two blends apart besides their digging. A
 * scenario is what its plant can run where it has one, else the best its table's plant makes, else its ideal, and the page
 * says which. Under a product on its table's plant are the perfect cut's tonnes of it and the plant's best.
 */
import type { BlendView, TrucksRunTotal } from '@/bridge';
import { answerWords, campaignsOf, leadView, oneOf, sumOf, when } from './blendSums.ts';
import { tonnePrice, worthSum } from './priceSums.ts';
import { pilesOf, runSum } from './runSums.ts';
import { laterWords, type Said } from './truckSums.ts';
import { dayWords, dollars, kt, listed, periodWords } from './format.ts';

const EMPTY = 1;
const alike = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

export interface Compared {
  id: string;
  name: string;
  view: BlendView;
  /** What its run came to with its trucks (0136, TH3); none till it's read. */
  trucks?: TrucksRunTotal | null;
}
export interface CompareRow {
  key: string;
  words: string;
  /** Its product's place in `productsIn`, for its colour. */
  product: number | null;
  unit: '' | 'kt' | '%' | '$M' | '$' | 'h' | 'day';
  /** A scenario each, in tonnes where the unit is kt, $ where it's $M and hours where it's a day; none where it has no such figure. */
  values: (number | null)[];
  /** What one says in place of a figure. */
  said?: (string | null)[];
  strong?: boolean;
  /** Another answer of the row above it. */
  under?: boolean;
}

/** Every product of any of them, each once, the base's first and in its order. */
export function productsIn(all: readonly Compared[], base: number): string[] {
  const out: string[] = [];
  for (const c of [all[base], ...all.filter((_, k) => k !== base)]) for (const p of c?.view.products ?? []) if (!out.some((n) => alike(n, p.name))) out.push(p.name);
  return out;
}
const placeOf = (view: BlendView, product: string) => view.products.findIndex((p) => alike(p.name, product));
/** A product's tonnes a period: planned where there's a plant, else the best of its table's, else the ideal; none where it's not one of the scenario's. */
export function madeBy(view: BlendView, product: string): number[] | null {
  const k = placeOf(view, product);
  return k < 0 ? null : view.periods.map((p) => p.made[k]?.plan?.tonnes ?? (view.plant?.used ? p.made[k]?.plant?.tonnes : null) ?? p.made[k]?.tonnes ?? 0);
}
const add = (v: readonly number[]) => v.reduce((a, x) => a + x, 0);

/** The tonnes washed a period, or taken by the ideal. */
const washedBy = (view: BlendView) => view.periods.map((p) => (view.planned ? add(p.campaigns.map((c) => c.fed)) : add(p.coal.map((c) => c.tonnes - c.not_placed))));
/** Product as a share of the coal washed for it. */
function yieldOf(view: BlendView): number | null {
  const washed = add(washedBy(view));
  const made = view.planned ? add(campaignsOf(view, null).flatMap((c) => c.lots.map((l) => l.tonnes))) : sumOf(view, null).inProducts;
  return washed > EMPTY ? (100 * made) / washed : null;
}
/** The most on all its ROM piles at a period's end. */
function mostWaiting(view: BlendView): number | null {
  if (!view.rated) return null;
  const piles = pilesOf(view, null, 'ROM');
  return Math.max(0, ...(piles[0]?.ends ?? []).map((_, k) => add(piles.map((p) => p.ends[k] ?? 0))));
}
/** Periods from the first with coal washed to the last. */
function periodsWashing(view: BlendView): number {
  const washed = washedBy(view);
  const [a, b] = [washed.findIndex((t) => t > EMPTY), washed.findLastIndex((t) => t > EMPTY)];
  return a < 0 ? 0 : b - a + 1;
}
/** What was made of a product by the end of a day; none where a period runs over it, as how much of it was before isn't known. */
function madeByDay(view: BlendView, product: string, day: string): number | null {
  const made = madeBy(view, product);
  if (!made || view.periods.some((p) => p.from <= day && p.to > day)) return null;
  return add(made.filter((_, k) => view.periods[k].to <= day));
}

export function compareRows(all: readonly Compared[], base: number): CompareRow[] {
  const views = all.map((c) => leadView(c.view));
  const from = views[base];
  if (!from) return [];
  const products = productsIn(all, base);
  const row = (key: string, words: string, unit: CompareRow['unit'], of: (v: BlendView) => number | null, more: Partial<CompareRow> = {}): CompareRow => ({ key, words, unit, product: null, values: views.map(of), ...more });
  const total = (v: BlendView, p: string) => {
    const made = madeBy(v, p);
    return made && add(made);
  };
  // On its table's plant, the answers its own is less than: what the plant costs, and its campaigns. With none planned the
  // plant's best is the product's own row already.
  const under = (p: string) =>
    (all.some((c) => c.view.planned && c.view.plant?.used) ? (['ideal', 'plant'] as const) : (['ideal'] as const)).flatMap((a): CompareRow[] => {
      const values = all.map(({ view }) => {
        const k = placeOf(view, p);
        return view.plant?.used && k >= 0 ? add(view.periods.map((x) => (a === 'plant' ? x.made[k]?.plant?.tonnes : x.made[k]?.tonnes) ?? 0)) : null;
      });
      const of = all.find((_, k) => values[k] !== null);
      return of ? [{ key: `${a}:${p}`, words: answerWords(of.view)[a], unit: 'kt', product: null, values, under: true }] : [];
    });
  const rows = [
    row('coal', 'Coal dug', 'kt', (v) => sumOf(v, null).total),
    ...products.flatMap((p, k) => [row(`product:${p}`, p, 'kt', (v) => total(v, p), { product: k }), ...under(p)]),
    row('all', 'Product in all', 'kt', (v) => add(products.map((p) => total(v, p) ?? 0)), { strong: true }),
    row('sells', 'Products sell for', '$M', (v) => worthSum(v)?.sells ?? null),
    row('washing', 'Washing costs', '$M', (v) => worthSum(v)?.washing ?? null),
    row('worth', 'Worth', '$M', (v) => worthSum(v)?.worth ?? null, { strong: true }),
    row('tonne', views.every((v) => v.planned) ? 'Worth a ROM tonne washed' : views.some((v) => v.planned) ? 'Worth a ROM tonne' : 'Worth a ROM tonne dug', '$', (v) => worthSum(v)?.tonne ?? null),
    row('yield', 'Product from what was washed', '%', yieldOf),
    row('hours', 'Plant hours used', '%', (v) => runSum(v, null)?.used ?? null),
    row('waiting', 'Most coal waiting', 'kt', mostWaiting),
  ];
  const by = from.state.by;
  if (views.every((v) => v.state.by === by)) rows.push(row('periods', `${by === 'reporting' ? 'Periods' : `${oneOf(by).charAt(0).toUpperCase()}${oneOf(by).slice(1)}s`} to wash it all`, '', periodsWashing));
  // The first of the base's products by rank, by the end of its first year.
  const first = [...from.products].sort((a, b) => a.rank - b.rank)[0];
  const year = from.periods[0]?.from.slice(0, 4);
  if (first && year) rows.push(row('early', `${first.name} by ${dayWords(when(`${year}-12-31`))}`, 'kt', (v) => madeByDay(v, first.name, `${year}-12-31`), { product: products.findIndex((p) => alike(p, first.name)) }));
  return [...rows, ...truckTotals(all)].filter((r) => r.values.some((v) => v !== null) || r.said?.some((w) => w !== null));
}

/** When each finishes and what its trucks came to, once any has them counted: a row a fleet where any has several. */
function truckTotals(all: readonly Compared[]): CompareRow[] {
  const its = all.map((c) => c.trucks?.trucks ?? null);
  if (!its.some((t) => t !== null)) return [];
  const row = (key: string, words: string, unit: CompareRow['unit'], of: (t: NonNullable<(typeof its)[number]>) => number | null): CompareRow => ({ key, words, unit, product: null, values: its.map((t) => t && of(t)) });
  const sum = (t: NonNullable<(typeof its)[number]>, of: 'there' | 'used') => add(t.fleets.map((f) => f[of]));
  const several = its.some((t) => (t?.fleets.length ?? 0) > 1);
  const names = its.flatMap((t) => t?.fleets.map((f) => f.name) ?? []).filter((n, k, v) => v.findIndex((m) => alike(m, n)) === k);
  const fleets = (several ? names : [null]).map((name): CompareRow => {
    const on = its.map((t) => (name === null ? t?.fleets[0] : t?.fleets.find((f) => alike(f.name, name))) ?? null);
    // One that changes has no one number to set against another's.
    const steady = (k: number) => !!its[k]?.limited && on[k] !== null && Math.abs(on[k].most - on[k].least) < 1e-6;
    const said = on.map((f, k) => (f === null || steady(k) ? null : its[k]?.limited ? `${figure('', f.least)} to ${figure('', f.most)}` : 'no limit'));
    return { key: name === null ? 'trucks' : `trucks:${name}`, words: name === null ? 'Trucks' : `Trucks, ${name}`, unit: '', product: null, values: on.map((f, k) => (steady(k) ? (f?.most ?? null) : null)), said };
  });
  return [
    { key: 'finish', words: 'Finishes', unit: 'day', product: null, values: all.map((c) => (c.trucks ? Date.parse(`${c.trucks.end.replace(' ', 'T')}Z`) / 3_600_000 : null)) },
    ...fleets,
    row('truck-hours', 'Truck hours used', '', (t) => sum(t, 'used')),
    row('truck-use', 'Share of its truck hours used', '%', (t) => (t.limited && sum(t, 'there') > 0 ? (100 * sum(t, 'used')) / sum(t, 'there') : null)),
    row('truck-wait', 'Diggers waited for trucks', 'h', (t) => t.waited),
  ];
}

/** A figure as the table has it: kt to a tenth under ten, $M under a hundred, a share to a tenth, $ to the cent, a count whole. */
export function figure(unit: CompareRow['unit'], value: number | null): string {
  if (value === null || !Number.isFinite(value)) return '–';
  if (unit === 'day') return dayWords(value * 3_600_000);
  if (unit === '%') return value.toFixed(1);
  if (unit === '$') return value.toLocaleString('en-AU', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  if (unit === '$M') return (value / 1e6).toLocaleString('en-AU', Math.abs(value) < 1e8 ? { minimumFractionDigits: 1, maximumFractionDigits: 1 } : { maximumFractionDigits: 0 });
  const n = unit === 'kt' ? value / 1000 : value;
  return n.toLocaleString('en-AU', unit === 'kt' && Math.abs(n) < 10 ? { minimumFractionDigits: 1, maximumFractionDigits: 1 } : { maximumFractionDigits: 0 });
}
/** Its difference from the base's, `+12` or `−3`; `same` where it would read as none. */
export function apart(unit: CompareRow['unit'], value: number | null, base: number | null): string {
  if (value === null || base === null) return '';
  if (unit === 'day') return laterWords(value - base) ?? 'same';
  const words = figure(unit, Math.abs(value - base));
  return /[1-9]/.test(words) ? `${value < base ? '−' : '+'}${words}` : 'same';
}

/** What a scenario's figures are. */
export const basisWords = (view: BlendView) => (view.rated ? 'by its plant hours' : view.planned ? 'by its campaigns' : view.plant?.used ? "the most its plant's densities make" : 'the most its coal allows');

export interface ProductApart {
  name: string;
  /** Its place in `productsIn`, for its colour. */
  product: number;
  by: number;
  words: string;
  /** Its share of the most any is apart. */
  length: number;
}
/** How much more or less of each product one makes than the base; one that isn't made is none of it. */
export function productsApart(base: Compared, other: Compared, products: readonly string[]): ProductApart[] {
  const [a, b] = [leadView(base.view), leadView(other.view)];
  const by = products.map((p) => add(madeBy(b, p) ?? []) - add(madeBy(a, p) ?? []));
  const most = Math.max(...by.map(Math.abs), EMPTY);
  return products.map((name, product) => ({ name, product, by: by[product], words: apart('kt', by[product], 0), length: Math.abs(by[product]) / most }));
}
/** What the sheet opens with (0149): the product one makes against the base, which products rise and fall, and its worth where both have prices. */
export function compareLead(base: Compared, other: Compared): Said {
  const products = productsIn([base, other], 0);
  const each = productsApart(base, other, products);
  const [a, b] = [base, other].map((c) => add(products.map((p) => add(madeBy(leadView(c.view), p) ?? []))));
  const less = (d: number) => (d < 0 ? 'less' : 'more');
  const same = apart('kt', b, a) === 'same';
  const out: Said = [{ words: other.name, strong: true }, ...(same ? [{ words: ` makes as much product as ${base.name}, ${kt(b)}.` }] : [{ words: ' makes ' }, { words: `${kt(Math.abs(b - a))} ${less(b - a)}`, strong: true }, { words: ` product than ${base.name}: ${kt(b)} against ${kt(a)}.` }])];
  const moved = each.filter((p) => p.words !== 'same');
  const [down, up] = [moved.filter((p) => p.by < 0), moved.filter((p) => p.by > 0)].map((s) => s.map((p) => p.name));
  const does = (names: string[], one: string, many: string) => `${listed(names)} ${names.length === 1 ? one : many}`;
  if (products.length > 1 && moved.length) {
    const all = moved.length === products.length;
    out.push({ words: all && !up.length ? ' Every product falls.' : all && !down.length ? ' Every product gains.' : ` ${[down.length ? does(down, 'falls', 'fall') : '', up.length ? does(up, 'gains', 'gain') : ''].filter(Boolean).join('; ')}.` });
  }
  const [x, y] = [base, other].map((c) => worthSum(leadView(c.view))?.worth ?? null);
  if (x !== null && y !== null) out.push(...(dollars(x) === dollars(y) ? [{ words: ` Both are worth ${dollars(y)}.` }] : [{ words: " It's worth " }, { words: `${dollars(Math.abs(y - x))} ${less(y - x)}`, strong: true }, { words: `, ${dollars(y)} against ${dollars(x)}.` }]));
  return out;
}

/** Where two scenarios' figures aren't the same kind of figure, so one against the other is to be read with care. */
export function unlikeKind(base: Compared, other: Compared): string[] {
  const out: string[] = [];
  const [a, b] = [base.view, other.view];
  if (basisWords(a) !== basisWords(b)) out.push(`${other.name} is ${basisWords(b)}, ${base.name} ${basisWords(a)}`);
  // Planned both, and only one from its table's plant: the other's coal is cut perfectly.
  if (a.planned && b.planned && !!a.plant?.used !== !!b.plant?.used) {
    const cuts = (c: Compared) => (c.view.plant?.used ? `washed on ${c.view.plant.name}'s yields` : 'cut perfectly');
    out.push(`${other.name}'s coal is ${cuts(other)}, ${base.name}'s ${cuts(base)}`);
  }
  if (a.state.by !== b.state.by) out.push(`${other.name} is blended by ${b.state.by === 'reporting' ? 'its reporting periods' : oneOf(b.state.by)}, ${base.name} by ${a.state.by === 'reporting' ? 'its reporting periods' : oneOf(a.state.by)}`);
  return out;
}
/** What else sets a scenario apart from the base besides its digging, so a difference isn't taken for the digging's. */
export function unlike(base: Compared, other: Compared): string[] {
  const out = unlikeKind(base, other);
  const [a, b] = [base.view, other.view];
  const its = (name: string) => `${name}'${/s$/i.test(name) ? '' : 's'}`;
  const [t, u] = [base.trucks?.trucks, other.trucks?.trucks];
  if (!t !== !u && base.trucks && other.trucks) out.push(`${its((t ? other : base).name)} run has no trucks counted, so it has none to compare`);
  if (t?.limited && u?.limited && t.share !== u.share) out.push(u.share === 'soonest' ? `${other.name} sends its trucks to the waste needed soonest, ${base.name} shares them evenly` : `${other.name} shares its trucks evenly, ${base.name} sends them to the waste needed soonest`);
  const said = (view: BlendView, k: number) => {
    const p = view.products[k];
    return JSON.stringify([p.highest_cut, p.least ?? null, p.most ?? null, p.specs.map((s) => [s.quality.trim().toLowerCase(), s.least, s.most]).sort()]);
  };
  const shared = a.products.flatMap((p, k) => (placeOf(b, p.name) < 0 ? [] : [{ name: p.name, a: k, b: placeOf(b, p.name) }]));
  const limits = shared.filter((p) => said(a, p.a) !== said(b, p.b)).map((p) => p.name);
  if (limits.length) out.push(`${other.name} has other limits on ${limits.join(', ')}`);
  const ranks = (view: BlendView, of: 'a' | 'b') => [...shared].sort((x, y) => view.products[x[of]].rank - view.products[y[of]].rank).map((p) => p.name).join();
  if (ranks(a, 'a') !== ranks(b, 'b')) out.push(`${other.name} ranks its products otherwise`);
  // What sets their money apart; with no prices in either there's none.
  if (!!a.by_price !== !!b.by_price) out.push(`${its(other.name)} products are made by ${b.by_price ? 'price' : 'rank'}, ${its(base.name)} by ${a.by_price ? 'price' : 'rank'}`);
  if (a.valued && b.valued) {
    const sells = (view: BlendView, k: number) => JSON.stringify((view.products[k].prices ?? []).map((p) => [p.from, p.price, p.moves.map(([q, at, off]) => [q.trim().toLowerCase(), at, off]).sort()]));
    const prices = shared.filter((p) => sells(a, p.a) !== sells(b, p.b)).map((p) => p.name);
    if (prices.length) out.push(`${other.name} has other prices for ${prices.join(', ')}`);
    if (a.wash_cost !== b.wash_cost) out.push(`Washing costs ${other.name} ${tonnePrice(b.wash_cost)} a ROM tonne, ${base.name} ${tonnePrice(a.wash_cost)}`);
  } else if (a.valued !== b.valued && (a.valued || b.valued)) out.push(`${its((a.valued ? other : base).name)} products have no prices, so it has no worth to compare`);
  const [gone, more] = [a.products.filter((p) => placeOf(b, p.name) < 0), b.products.filter((p) => placeOf(a, p.name) < 0)];
  if (gone.length) out.push(`${other.name} doesn't make ${gone.map((p) => p.name).join(', ')}`);
  if (more.length) out.push(`${base.name} doesn't make ${more.map((p) => p.name).join(', ')}`);
  return out;
}

export interface ByPeriod {
  labels: string[];
  base: (number | null)[];
  other: (number | null)[];
}
/** A product a period in two scenarios on the same dates; none where they're blended by different periods, or neither makes it. */
export function byPeriod(base: BlendView, other: BlendView, product: string): ByPeriod | null {
  if (base.state.by !== other.state.by) return null;
  const [a, b] = [madeBy(base, product), madeBy(other, product)];
  if (!a && !b) return null;
  const periods = new Map([...base.periods, ...other.periods].map((p) => [p.from, p.label]));
  const starts = [...periods.keys()].sort();
  const on = (view: BlendView, made: number[] | null) => starts.map((s) => made?.[view.periods.findIndex((p) => p.from === s)] ?? null);
  return { labels: starts.map((s) => periodWords(periods.get(s) as string)), base: on(base, a), other: on(other, b) };
}
