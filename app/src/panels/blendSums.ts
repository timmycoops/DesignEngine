/**
 * What the Blend page works out from a blend read back (decision 0135), kept free of React: periods added up into
 * the whole run, the plant's best and the campaign plan beside the ideal, the page's words, the products, the plant and curves as their tables'
 * rows hold them, and when a scenario blends by itself. Nothing is blended here: every tonne and quality comes from the tables the blend wrote.
 */
import type { BlendCampaign, BlendCoal, BlendMade, BlendView } from '@/bridge';
import { dollars, kt, numbered } from './format.ts';
import type { Said } from './truckSums.ts';

/** A colour by a product's place, light and dark: rejects and coal not placed are greys, never a product's. */
export interface BlendColours {
  products: readonly string[];
  rejects: string;
  notPlaced: string;
}
export const COLOURS_LIGHT: BlendColours = { products: ['#1f5fa8', '#d98200', '#7a4fc0', '#19a38a', '#9c2f5a'], rejects: '#cfd4db', notPlaced: '#8b93a0' };
export const COLOURS_DARK: BlendColours = { products: ['#338ced', '#d28e05', '#9887ef', '#19b394', '#c04a80'], rejects: '#4a525e', notPlaced: '#8b93a0' };
/** Products past the five share a slate, told apart by the table. */
export const productColour = (colours: BlendColours, k: number) => colours.products[k] ?? '#64748b';
/** The ideal beside the plan: the product's colour, pale. */
export const paleColour = (colours: BlendColours, k: number) => `${productColour(colours, k)}66`;
/** The plant's best between them. */
export const midColour = (colours: BlendColours, k: number) => `${productColour(colours, k)}a8`;

// ---- Which answers there are ---------------------------------------------------------------------------------------------

/** What a blend answers: the most the coal allows, the best its table's plant makes of it, and what the plant can run. */
export type Answer = 'ideal' | 'plant' | 'plan';
/** Those a blend has, the most first and the one that counts last. */
export const answersOf = (view: BlendView): Answer[] => ['ideal', ...(view.plant?.used ? (['plant'] as const) : []), ...(view.planned ? (['plan'] as const) : [])];
/** Beside its table's plant the most the coal allows is a perfect cut, as that plant's own page says it. */
export const answerWords = (view: BlendView): Record<Answer, string> => ({ ideal: view.plant?.used ? 'Perfect cut' : 'Ideal', plant: "Plant's best", plan: 'Plan' });
/** The same inside a sentence. */
export const answerIn = (view: BlendView): Record<Answer, string> => ({ ideal: view.plant?.used ? 'the perfect cut' : 'the ideal', plant: "the plant's best", plan: 'the plan' });
/** Its colour among those drawn: the last full, the most pale. */
export const answerColour = (colours: BlendColours, k: number, all: readonly Answer[], a: Answer) => (a === all.at(-1) ? productColour(colours, k) : a === 'ideal' ? paleColour(colours, k) : midColour(colours, k));

/** The first limit on a quality its table's plant doesn't give, which leaves the plant out of the blend. */
export function pastAsh(products: readonly { name: string; specs: readonly { quality: string; least: number | string | null; most: number | string | null }[] }[]): { product: string; quality: string } | null {
  for (const p of products) for (const s of p.specs) if (s.quality.trim() && s.quality.trim().toLowerCase() !== 'ash' && [s.least, s.most].some((x) => x !== null && x !== '')) return { product: p.name, quality: s.quality };
  return null;
}
/** Why its table's plant isn't in the blend, where it isn't. */
export function plantLeftOut(view: BlendView): string | null {
  const why = view.plant && !view.plant.used && view.state.blended ? pastAsh(view.products) : null;
  return why && `${view.plant?.name} isn't used: ${why.product} has a limit on ${qualityIn(why.quality)}, and it gives a yield and an ash alone. This is blended by perfect cuts.`;
}
/** The blend as the answer that counts, for what shows one: the plant's best in the ideal's place where nothing's planned. */
export function leadView(view: BlendView): BlendView {
  if (view.planned || !view.plant?.used) return view;
  return {
    ...view,
    plant: { ...view.plant, used: false },
    periods: view.periods.map((p) => ({
      ...p,
      made: p.made.map((m) => (m.plant ? { ...m, ...m.plant, cut_costs: 0, plant: null } : m)),
      washing: p.washing && { ...p.washing, ideal: p.washing.plant ?? p.washing.ideal, plant: null },
      coal: p.coal.map((c) => (c.plant ? { ...c, into: c.plant.into, rejects: c.plant.rejects, not_placed: c.plant.not_placed, water: c.plant.water, plant: null } : c)),
    })),
  };
}

export type BlendBy = 'month' | 'quarter' | 'year' | 'months then years';
export const BLEND_BYS: readonly BlendBy[] = ['month', 'quarter', 'year', 'months then years'];
export const BY_WORDS: Record<BlendBy, string> = { month: 'Month', quarter: 'Quarter', year: 'Year', 'months then years': 'Months, then years' };
/** One of them, in a sentence. */
export const oneOf = (by: string) => (by === 'months then years' ? 'period' : by || 'month');

/** A sum weighted by tonnes, none where any part of it with tonnes has no value. */
function weighted(parts: { tonnes: number; value: number | null }[]): number | null {
  let [t, v] = [0, 0];
  for (const p of parts) {
    if (p.tonnes <= 0) continue;
    if (p.value === null) return null;
    t += p.tonnes;
    v += p.tonnes * p.value;
  }
  return t > 0 ? v / t : null;
}

export interface MadeSum {
  tonnes: number;
  /** What it sells for, $; 0 with no prices. */
  value: number;
  qualities: (number | null)[];
  /** The densest cut used; with tonnes made and none, coal washed past every cut. */
  densest: number | null;
  /** Tonnes more with its highest cut let go, or by price the money, and the periods it holds it back in. */
  cutCosts: number;
  cutHeld: number;
  specs: { came_to: number | null; worth: number; held: number; unmet: number }[];
  /** Why none was made, or what held it back, in one period. */
  why: string;
  /** The best its table's own plant makes of it; null where the blend isn't of its yields. */
  plant: PlantBest | null;
  /** What the plant can run of it; null with no plant. */
  plan: PlanSum | null;
}
/** A product at the best of its table's plant's densities, with no campaigns. */
export interface PlantBest {
  tonnes: number;
  value: number;
  qualities: (number | null)[];
  densest: number | null;
  specs: { came_to: number | null; worth: number; held: number }[];
  why: string;
}
/** A product in the campaign plan: at the plant's densities alone, then with its campaign rules. */
export interface PlanSum {
  atDensities: number;
  /** By its campaign rules too, before its hours, piles and trains; none with no feed rate, as `tonnes` is that. */
  byRules: number | null;
  tonnes: number;
  value: number;
  qualities: (number | null)[];
  /** The densest it was washed at; none with none washed. */
  densest: number | null;
  specs: { came_to: number | null }[];
  why: string;
}
export type CoalSum = BlendCoal;
export interface BlendSum {
  periods: number;
  total: number;
  inProducts: number;
  rejects: number;
  notPlaced: number;
  made: MadeSum[];
  coal: CoalSum[];
  /** Coal the table's plant gives no yield. */
  noYield: number;
  /** At the best of the plant's densities: `washed` the coal at each of the plant's `washes`. */
  plant: { inProducts: number; rejects: number; notPlaced: number; water: number; washed: number[] } | null;
  plan: { inProducts: number; rejects: number; notPlaced: number; campaigns: number; changes: number } | null;
}

/** Under a tonne of room is a solver's rounding, not a product held back; by price, under the $100 a tonne may sell for. */
const HELD = 1;
const heldOver = (view: BlendView) => (view.by_price ? 100 * HELD : HELD);

/** A product's specs over some periods: what each came to, what easing it adds and the periods it holds in. */
const specsOf = (product: BlendView['products'][number], each: readonly { tonnes: number; specs: BlendMade['specs'] }[], over: number) =>
  product.specs.map((_, j) => ({
    came_to: weighted(each.map((m) => ({ tonnes: m.tonnes, value: m.specs[j]?.came_to ?? null }))),
    worth: each.reduce((a, m) => a + (m.specs[j]?.worth ?? 0), 0),
    held: each.filter((m) => (m.specs[j]?.worth ?? 0) > over).length,
    unmet: each.filter((m) => m.specs[j]?.unmet).length,
  }));

/** A blend over one period, or over all of them. A product's worth of easing is its periods' added up. */
export function sumOf(view: BlendView, at: number | null): BlendSum {
  const periods = at === null ? view.periods : view.periods.slice(at, at + 1);
  const made = view.products.map((product, k): MadeSum => {
    const each = periods.map((p) => p.made[k]).filter((m): m is BlendMade => !!m);
    const some = each.filter((m) => m.tonnes > 0);
    return {
      tonnes: each.reduce((a, m) => a + m.tonnes, 0),
      value: each.reduce((a, m) => a + m.value, 0),
      qualities: view.qualities.map((_, q) => weighted(each.map((m) => ({ tonnes: m.tonnes, value: m.qualities[q] ?? null })))),
      densest: some.length === 0 || some.some((m) => m.densest === null) ? null : Math.max(...some.map((m) => m.densest as number)),
      cutCosts: each.reduce((a, m) => a + m.cut_costs, 0),
      cutHeld: each.filter((m) => m.cut_costs > heldOver(view)).length,
      specs: specsOf(product, each, heldOver(view)),
      why: each.length === 1 ? each[0].why : '',
      plant: view.plant?.used ? bestOf(view, product, each) : null,
      plan: view.planned ? planOf(view, periods, k) : null,
    };
  });
  const bySource = new Map<string, BlendCoal[]>();
  for (const p of periods) for (const c of p.coal) bySource.set(c.source, [...(bySource.get(c.source) ?? []), c]);
  // What's on its pile is as it was when the first period starts and the last ends, not added up.
  const on = (p: BlendView['periods'][number] | undefined, source: string, of: 'start' | 'end') => p?.coal.find((c) => c.source === source)?.plan?.[of] ?? 0;
  const coal = [...bySource].map(([source, rows]): CoalSum => {
    const add = (of: (c: BlendCoal) => number) => rows.reduce((a, c) => a + of(c), 0);
    const average = (of: (c: BlendCoal) => (number | null)[]) => view.qualities.map((_, q) => weighted(rows.map((c) => ({ tonnes: c.tonnes, value: of(c)[q] ?? null }))));
    return {
      source,
      tonnes: add((c) => c.tonnes),
      stone: add((c) => c.stone),
      on_default: add((c) => c.on_default),
      raw: average((c) => c.raw),
      reserves: average((c) => c.reserves),
      into: view.products.map((_, k) => add((c) => c.into[k] ?? 0)),
      rejects: add((c) => c.rejects),
      not_placed: add((c) => c.not_placed),
      water: add((c) => c.water),
      clean: rows.some((c) => c.clean !== null) ? add((c) => c.clean ?? 0) : null,
      no_yield: add((c) => c.no_yield),
      plant: view.plant?.used ? { into: view.products.map((_, k) => add((c) => c.plant?.into[k] ?? 0)), rejects: add((c) => c.plant?.rejects ?? 0), not_placed: add((c) => c.plant?.not_placed ?? 0), water: add((c) => c.plant?.water ?? 0), washed: view.plant.washes.map((_, k) => add((c) => c.plant?.washed[k] ?? 0)) } : null,
      plan: view.planned ? { group: rows.find((c) => c.plan)?.plan?.group ?? '', into: view.products.map((_, k) => add((c) => c.plan?.into[k] ?? 0)), rejects: add((c) => c.plan?.rejects ?? 0), not_placed: add((c) => c.plan?.not_placed ?? 0), water: add((c) => c.plan?.water ?? 0), start: on(periods[0], source, 'start'), end: on(periods.at(-1), source, 'end') } : null,
    };
  });
  const add = (of: (c: CoalSum) => number) => coal.reduce((a, c) => a + of(c), 0);
  return { periods: periods.length, total: add((c) => c.tonnes), inProducts: made.reduce((a, m) => a + m.tonnes, 0), rejects: add((c) => c.rejects), notPlaced: add((c) => c.not_placed), made, coal, noYield: add((c) => c.no_yield), plant: view.plant?.used ? atPlant(view.plant.washes) : null, plan: view.planned ? planned() : null };

  function atPlant(washes: readonly string[]) {
    return { inProducts: made.reduce((a, m) => a + (m.plant?.tonnes ?? 0), 0), rejects: add((c) => c.plant?.rejects ?? 0), notPlaced: add((c) => c.plant?.not_placed ?? 0), water: add((c) => c.plant?.water ?? 0), washed: washes.map((_, k) => add((c) => c.plant?.washed[k] ?? 0)) };
  }
  function planned() {
    const ran = campaignsOf(view, at);
    return { inProducts: made.reduce((a, m) => a + (m.plan?.tonnes ?? 0), 0), rejects: add((c) => c.plan?.rejects ?? 0), notPlaced: add((c) => c.plan?.not_placed ?? 0), campaigns: ran.length, changes: ran.filter((c) => c.changed).length };
  }
}

function bestOf(view: BlendView, product: BlendView['products'][number], all: readonly BlendMade[]): PlantBest {
  const each = all.flatMap((m) => m.plant ?? []);
  const cuts = each.flatMap((m) => m.densest ?? []);
  return {
    tonnes: each.reduce((a, m) => a + m.tonnes, 0),
    value: each.reduce((a, m) => a + m.value, 0),
    qualities: view.qualities.map((_, q) => weighted(each.map((m) => ({ tonnes: m.tonnes, value: m.qualities[q] ?? null })))),
    densest: cuts.length ? Math.max(...cuts) : null,
    specs: specsOf(product, each, heldOver(view)),
    why: each.length === 1 ? each[0].why : '',
  };
}

/** A product, a source's coal, or all of it, as one of the answers has it. */
export const madeAt = (m: MadeSum, a: Answer): { tonnes: number; value: number; qualities: (number | null)[]; densest: number | null; specs: { came_to: number | null }[] } => (a === 'plan' ? m.plan : a === 'plant' ? m.plant : null) ?? m;
export const coalAt = (c: CoalSum, a: Answer): { into: number[]; rejects: number; not_placed: number } => (a === 'plan' ? c.plan : a === 'plant' ? c.plant : null) ?? c;
export const allAt = (s: BlendSum, a: Answer): { inProducts: number; rejects: number; notPlaced: number } => (a === 'plan' ? s.plan : a === 'plant' ? s.plant : null) ?? s;

function planOf(view: BlendView, periods: BlendView['periods'], k: number): PlanSum {
  const each = periods.flatMap((p) => p.made[k]?.plan ?? []);
  const cuts = periods.flatMap((p) => p.campaigns).flatMap((c) => c.lots.flatMap((l, j) => (l.product === view.products[k].name ? [cutOf(c, j)] : [])));
  return {
    atDensities: each.reduce((a, m) => a + m.at_densities, 0),
    byRules: view.rated ? each.reduce((a, m) => a + (m.by_rules ?? 0), 0) : null,
    tonnes: each.reduce((a, m) => a + m.tonnes, 0),
    value: each.reduce((a, m) => a + m.value, 0),
    qualities: view.qualities.map((_, q) => weighted(each.map((m) => ({ tonnes: m.tonnes, value: m.qualities[q] ?? null })))),
    densest: cuts.length ? Math.max(...cuts) : null,
    specs: view.products[k].specs.map((_, j) => ({ came_to: weighted(each.map((m) => ({ tonnes: m.tonnes, value: m.specs[j]?.came_to ?? null }))) })),
    why: each.length === 1 ? each[0].why : '',
  };
}

// ---- The campaign plan -------------------------------------------------------------------------------------------------

/** What a campaign's first or second lot was cut at. */
export const cutOf = (c: BlendCampaign, lot: number) => (lot === 0 ? c.density : (c.second_density ?? c.density));
/** What the plant is set to for a campaign: `1.45`, or `1.45 then 1.6` washing the sinks again. */
export const setTo = (c: BlendCampaign) => (c.second_density === null ? `${c.density}` : `${c.density} then ${c.second_density}`);
/** A campaign's time, `2027-01-30 14:30`, or a day, as milliseconds; the clock is the site's, so no zone comes into it. */
export function when(words: string): number {
  const [y, m, d, h = 0, min = 0] = words.split(/[- :T]/).map(Number);
  return Date.UTC(y, m - 1, d, h, min);
}
/** A campaign with the period it's in, and whether the plant's densities changed for it. */
export type Ran = BlendCampaign & { period: number; changed: boolean };
/** The campaigns of a period, or of the run, in the order they're run. A change between two periods is the later's. */
export function campaignsOf(view: BlendView, at: number | null): Ran[] {
  let last: string | null = null;
  const all = view.periods.flatMap((p, period) =>
    p.campaigns.map((c): Ran => {
      const changed = last !== null && last !== setTo(c);
      last = setTo(c);
      return { ...c, period, changed };
    }),
  );
  return at === null ? all : all.filter((c) => c.period === at);
}
/** The feed groups washed, in the order they're first run: a row each of the plant's Gantt, the same whichever period is picked. */
export function groupsWashed(view: BlendView): string[] {
  const washed = new Set(view.periods.flatMap((p) => p.campaigns.map((c) => c.group)));
  // In the coal's order, as every other list on the page, not the order the plant took them.
  const inOrder = view.periods.flatMap((p) => p.coal.flatMap((c) => (c.plan && washed.has(c.plan.group) ? [c.plan.group] : [])));
  return [...new Set([...inOrder, ...washed])];
}
/** The stretches the plant stays at one density, whatever it washes. */
export function densityRuns(ran: readonly Ran[]): { set: string; from: number; to: number }[] {
  const out: { set: string; from: number; to: number }[] = [];
  for (const c of ran) {
    const [last, set] = [out.at(-1), setTo(c)];
    if (last?.set === set) last.to = when(c.to);
    else out.push({ set, from: when(c.from), to: when(c.to) });
  }
  return out;
}

/** The feed groups with less coal than the shortest campaign's in a period, so not washed in it: a period's coal is washed
 * evenly through it, so a day's campaign is a day's share. */
export function notWashed(view: BlendView, at: number | null, shortest: number): { group: string; periods: number; tonnes: number }[] {
  const out = new Map<string, { group: string; periods: number; tonnes: number }>();
  view.periods.forEach((p, k) => {
    if (!view.planned || (at !== null && k !== at)) return;
    // Coal its table's plant gives no yield isn't short of a campaign: it's said on its own.
    const total = p.coal.reduce((a, c) => a + c.tonnes - c.no_yield, 0);
    // The days the coal was washed over, by a campaign's own; by its dates with none run.
    const c = p.campaigns.find((x) => x.fed > 0);
    const days = c ? (total * c.days) / c.fed : (when(p.to) - when(p.from)) / 86_400_000 + 1;
    const groups = new Map<string, { fed: number; left: number }>();
    for (const s of p.coal) {
      const g = groups.get(s.plan?.group ?? '') ?? { fed: 0, left: 0 };
      groups.set(s.plan?.group ?? '', { fed: g.fed + s.tonnes - s.no_yield, left: g.left + (s.plan?.not_placed ?? 0) - s.no_yield });
    }
    for (const [group, g] of groups) {
      if (g.fed >= (total * shortest) / days - total * 1e-6 || g.left <= 0.5) continue;
      const e = out.get(group) ?? { group, periods: 0, tonnes: 0 };
      out.set(group, { group, periods: e.periods + 1, tonnes: e.tonnes + g.left });
    }
  });
  return [...out.values()];
}
/** `Rider in 5 months, 62 kt; Middle in 1 month, 4 kt`, the most tonnes first and the rest counted. */
export function notWashedWords(list: readonly { group: string; periods: number; tonnes: number }[], by: string, one: boolean): string {
  const most = [...list].sort((a, b) => b.tonnes - a.tonnes);
  const said = most.slice(0, 6).map((g) => `${g.group || 'the coal'}${one ? '' : ` in ${g.periods} ${oneOf(by)}${g.periods === 1 ? '' : 's'}`}, ${kt(g.tonnes)}`);
  return `${said.join('; ')}${most.length > 6 ? ` and ${most.length - 6} more` : ''}`;
}

/** Under half a kilotonne is nothing to a plan. */
export const NOTHING = 500;
/** What a step from one tonnage to the next costs: `The densities cost 12 kt`. One may add, as less of a product ranked
 * above it leaves more coal. */
export function costWords(what: string, from: number, to: number): string {
  if (Math.abs(from - to) < NOTHING) return `${what} cost nothing`;
  return from > to ? `${what} cost ${kt(from - to)}` : `${what} add ${kt(to - from)}`;
}
/** What the plan makes against the ideal; a share only where it's no more, as more of one product comes from less of another. */
export function plannedWords(plan: number, ideal: number, of = 'the ideal'): string {
  if (plan < NOTHING) return 'none planned';
  return ideal > NOTHING && plan <= ideal * (1 + 1e-9) ? `planned, ${Math.round((100 * plan) / ideal)} % of ${of}` : 'planned';
}
/** What the plant's best makes against a perfect cut. */
export function plantWords(best: number, perfect: number): string {
  if (best < NOTHING) return "none at the plant's densities";
  return perfect > NOTHING && best <= perfect * (1 + 1e-9) ? `at the plant's best, ${Math.round((100 * best) / perfect)} % of the perfect cut` : "at the plant's best";
}
/** The engine's reason as a sentence, its qualities as the page names them. */
export function whyWords(view: BlendView, why: string): string {
  let w = why;
  for (const { name } of view.qualities) w = w.split(' ').map((x) => (x === name ? qualityIn(name) : x)).join(' ');
  return w ? `${w.charAt(0).toUpperCase()}${w.slice(1)}.` : '';
}

/** All the coal's average of a quality, none where some of it has none. */
export const averageOf = (coal: readonly CoalSum[], of: (c: CoalSum) => number | null) => weighted(coal.map((c) => ({ tonnes: c.tonnes, value: of(c) })));

/** The coal's raw quality by the curves against the reserves' own: within a point for a percentage of any size, a tenth of
 * it for a small one. None where Feed names no field for it. */
export function rawCheck(coal: readonly CoalSum[], q: number): { curves: number; reserves: number; ok: boolean } | null {
  const [curves, reserves] = [averageOf(coal, (c) => c.raw[q] ?? null), averageOf(coal, (c) => c.reserves[q] ?? null)];
  if (curves === null || reserves === null) return null;
  return { curves, reserves, ok: Math.abs(curves - reserves) <= (Math.abs(reserves) >= 5 ? 1 : Math.max(0.05, Math.abs(reserves) * 0.1)) };
}

/** A quality to the decimals it's read to: ash and moisture two, sulphur two, a swelling index one. */
export function qualityText(name: string, value: number | null): string {
  if (value === null || !Number.isFinite(value)) return '–';
  if (/csn|fsi|swell/i.test(name)) return value.toFixed(1);
  if (Math.abs(value) >= 100) return value.toFixed(0);
  return value.toFixed(value !== 0 && Math.abs(value) < 0.1 ? 3 : 2);
}
/** A quality's name as a heading has it: CSN as it is, `ash` as Ash. */
export const qualityWords = (name: string) => (name.length <= 3 && /^(csn|fsi|hgi|cv|vm|im|tm|fc|ts)$/i.test(name) ? name.toUpperCase() : name.charAt(0).toUpperCase() + name.slice(1));

/** The same inside a sentence: ash, sulphur, CSN. */
export const qualityIn = (name: string) => {
  const w = qualityWords(name);
  return w === w.toUpperCase() ? w : w.charAt(0).toLowerCase() + w.slice(1);
};

/** The range a quality's line is drawn over, limits in: never so tight that a solver's rounding looks like a change. */
export function qualityRange(values: readonly (number | null)[], limits: readonly number[]): { min: number; max: number } {
  const all = [...limits, ...values.filter((v): v is number => v !== null)];
  if (all.length === 0) return { min: 0, max: 1 };
  const [lo, hi] = [Math.min(...all), Math.max(...all)];
  const room = Math.max(hi - lo, Math.abs(hi) * 0.1, 0.01) * 0.3;
  return { min: Math.max(lo - room, lo >= 0 ? 0 : -Infinity), max: hi + room };
}

/** The coal the plant washes at each density, as shares of what was dug, with what's sold as dug and not washed. */
export function washedAt(view: BlendView, sum: BlendSum): { words: string; tonnes: number; share: number; washed: boolean }[] {
  if (!view.plant?.used || !sum.plant) return [];
  const washed = sum.plant.washed;
  const sold = sum.total - washed.reduce((a, t) => a + t, 0) - sum.plant.notPlaced;
  const row = (words: string, t: number, is: boolean) => ({ words, tonnes: t, share: sum.total > 0 ? (100 * t) / sum.total : 0, washed: is });
  return [...view.plant.washes.map((w, k) => row(w, washed[k], true)), ...(sold > HELD ? [row('Sold as dug', sold, false)] : []), ...(sum.plant.notPlaced > HELD ? [row('Not washed', sum.plant.notPlaced, false)] : [])];
}

/** What a spec that holds a product back is worth: `In 9 of 17 months. 0.1 easier adds about 5 kt.`, or by price in dollars. */
export function worthWords(spec: { worth: number; held: number }, periods: number, by: string, money = false): string {
  return `${periods > 1 ? `In ${spec.held} of ${periods} ${oneOf(by)}s. ` : ''}${easierWords(spec.worth, money)}.`;
}
const easierWords = (worth: number, money: boolean) => `0.1 easier adds ${money ? `about ${dollars(worth * 0.1)}` : worth * 0.1 < 1000 ? 'under 1 kt' : `about ${kt(worth * 0.1)}`}`;

/**
 * What the page opens with (decision 0149): what the whole run's coal makes by the answer that counts, and the limit that
 * adds the most if it's eased. What holds a plan back is known of the answer before its campaigns, so that's named.
 */
export function blendLead(view: BlendView): Said {
  const sum = sumOf(view, null);
  const all = answersOf(view);
  const lead = all[all.length - 1];
  const made = allAt(sum, lead).inProducts;
  const where: Record<Answer, string> = { ideal: '', plant: " at the plant's best", plan: ' in the plan' };
  const out: Said = [{ words: `${kt(sum.total)} of coal makes ` }, { words: `${kt(made)} of product`, strong: true }, { words: `${where[lead]}, ${sum.total > 0 ? Math.round((100 * made) / sum.total) : 0} %.` }];
  const of: Answer = view.plant?.used ? 'plant' : 'ideal';
  const held = view.products.flatMap((p, k) => {
    const m = sum.made[k].plant ?? sum.made[k];
    return m.tonnes > 0 ? m.specs.flatMap((s, j) => (s.held > 0 ? [{ product: p.name, quality: p.specs[j].quality, worth: s.worth, held: s.held }] : [])) : [];
  });
  if (!held.length) return out;
  const most = held.reduce((a, x) => (x.worth > a.worth ? x : a));
  const n = sum.periods;
  const when = n === 1 ? '' : most.held === n ? ` in ${n === 2 ? 'both' : `all ${n}`} ${oneOf(view.state.by)}s` : ` in ${most.held} of ${numbered(n, oneOf(view.state.by))}`;
  const before = lead !== 'plan' ? ' ' : of === 'plant' ? " At the plant's best, " : ' In the ideal, ';
  return [...out, { words: before }, { words: lead === 'plan' ? qualityIn(most.quality) : qualityWords(most.quality), strong: true }, { words: ` holds ${most.product} back${when}: ${easierWords(most.worth, view.by_price)}.` }];
}

/** What a highest cut does to its product: what it costs, and the cut it was read as where the washability has none there. */
export function cutWords(product: { highest_cut: number | null; cut_read_as: number | null }, made: MadeSum, periods: number, by: string, money = false): string {
  const cut = product.highest_cut;
  if (cut === null) return '';
  const out: string[] = [];
  if (made.cutHeld > 0) out.push(`${periods > 1 ? `In ${made.cutHeld} of ${periods} ${oneOf(by)}s. ` : ''}With no limit ${money ? `the coal makes ${dollars(made.cutCosts)}` : `it makes ${made.cutCosts < 1000 ? 'under 1 kt' : kt(made.cutCosts)}`} more.`);
  if (product.cut_read_as === null) out.push('Under every cut in the washability, so nothing washes into it.');
  else if (Math.abs(product.cut_read_as - cut) > 1e-6) out.push(`Read as ${product.cut_read_as}: the washability has no cut at ${cut}.`);
  return out.join(' ');
}

/** The change in a product's tonnes since the page was opened, none under half a kilotonne. */
export function sinceWords(now: number, opened: number | null): string {
  const d = opened === null ? 0 : now - opened;
  return Math.abs(d) < 500 ? '' : `${d > 0 ? 'up' : 'down'} ${kt(Math.abs(d))} since opened`;
}

// ---- The plant's table --------------------------------------------------------------------------------------------------

/** The Plant table as its sheet has it: a row a density, its rules found on any of them. */
export interface PlantSheet {
  densities: string[];
  shortest: string;
  changes: string;
  two: boolean;
  /** Tonnes of coal fed an hour; empty, the plant takes all of a period's coal in it. */
  rate: string;
  calendar: string;
  rom: string;
  product: string;
  rejects: string;
  /** $ a tonne of coal fed. */
  cost: string;
}
type PlantRules = Omit<PlantSheet, 'densities'>;
const RULE_COLUMNS: Record<Exclude<keyof PlantRules, 'two'>, string> = { shortest: 'shortest campaign', changes: 'most changes', rate: 'feed rate', calendar: 'calendar', rom: 'rom moisture', product: 'product moisture', rejects: 'reject moisture', cost: 'wash cost' };

/** Its rows, by the density each holds, one with rules alone passed over. */
const densityRows = (t: Rows) => t.rows.map((_, r) => r).filter((r) => cell(t, r, 'density'));
export function plantOf(t: Rows): PlantSheet {
  const once = (name: string) => t.rows.map((_, r) => cell(t, r, name)).find(Boolean) ?? '';
  const rules = Object.fromEntries(Object.entries(RULE_COLUMNS).map(([key, name]) => [key, once(name)])) as Omit<PlantRules, 'two'>;
  return { densities: densityRows(t).map((r) => cell(t, r, 'density')), ...rules, two: Number(once('products a wash')) === 2 };
}
/** The rows laid out again: lightest first, the rules on the first; two products a wash need two densities. */
function plantLaid(t: Rows, rows: string[][], rules: PlantRules): string[][] {
  const at = place(t, 'density');
  const sorted = [...rows].sort((a, b) => (Number(a[at]) || 0) - (Number(b[at]) || 0));
  const set: [string, string][] = [...Object.entries(RULE_COLUMNS).map(([key, name]): [string, string] => [name, rules[key as keyof typeof RULE_COLUMNS]]), ['products a wash', rules.two && sorted.length > 1 ? '2' : '1']];
  return sorted.map((row, k) => set.reduce((r, [name, value]) => withCell(t, r, name, k === 0 ? value : ''), row));
}
/** A rule of the plant's changed. */
export const setPlant = (t: Rows, change: Partial<PlantRules>) => plantLaid(t, densityRows(t).map((r) => t.rows[r]), { ...plantOf(t), ...change });
/** What a plant half typed in still needs: its moistures are read together or not at all. */
export function plantUnfinished(p: PlantSheet): string | null {
  const given = [p.rom, p.product, p.rejects].filter(Boolean).length;
  return given === 0 || given === 3 ? null : "The plant's moisture needs all three, the ROM coal's, the products' and the rejects'";
}
/** A density changed, by its place; emptied, taken out, unless it's the only one. */
export function setDensity(t: Rows, k: number, value: string): string[][] {
  const rows = densityRows(t).map((r) => t.rows[r]);
  if (!value.trim() && rows.length < 2) return t.rows;
  const next = value.trim() ? rows.map((row, j) => (j === k ? withCell(t, row, 'density', value.trim()) : row)) : rows.filter((_, j) => j !== k);
  return plantLaid(t, next, plantOf(t));
}
export const addDensity = (t: Rows, value: string) => plantLaid(t, [...densityRows(t).map((r) => t.rows[r]), withCell(t, t.columns.map(() => ''), 'density', value.trim())], plantOf(t));

/** Where a product's own limits have room left and the densest its plant may be set to is in use: what holds it back is the
 * list of densities. Empty where a limit holds in any period, or its own highest cut is under the next. */
export function densitiesRunOut(p: BlendView['products'][number], best: PlantBest, densities: readonly number[]): string {
  const most = Math.max(...densities);
  if (!densities.length || best.tonnes <= HELD || best.densest === null || best.densest < most - 1e-6) return '';
  if (best.specs.some((s) => s.held > 0) || (p.highest_cut !== null && p.highest_cut <= most + 1e-6)) return '';
  return `No limit holds it back: ${most.toFixed(2)} is the densest the plant may be set to here. A denser one may make more.`;
}
/** A density ticked or not among those its table's plant was worked at. One that isn't among them can't be washed at, so it
 * goes with the first tick; the last one stays. */
export function pickDensity(t: Rows, worked: readonly number[], d: number, on: boolean): string[][] {
  const same = (words: string, x: number) => Math.abs(Number(words) - x) < 1e-6;
  const kept = plantOf(t).densities.map((words, k) => ({ words, row: t.rows[densityRows(t)[k]] })).filter((x) => worked.some((w) => same(x.words, w)) && !same(x.words, d)).map((x) => x.row);
  const next = on ? [...kept, withCell(t, t.columns.map(() => ''), 'density', `${d}`)] : kept;
  return next.length ? plantLaid(t, next, plantOf(t)) : t.rows;
}

/** The coal washed together as Feed's cell names it (`Rider + Upper; Middle + Lower`), a list a feed group; none where it
 * names a level, a field or a grouping. */
export const togetherOf = (words: string): string[][] =>
  words.includes('+')
    ? words
        .split(';')
        .map((g) => g.split('+').map((w) => w.trim()).filter(Boolean))
        .filter((g) => g.length)
    : [];
/** A source washed with another and whatever that's washed with, or on its own (`null`); the cell's words, in the sources' order. */
export function washWith(words: string, source: string, other: string | null, sources: readonly string[]): string {
  const groups = togetherOf(words).map((g) => g.filter((x) => !alike(x, source)));
  if (other !== null) {
    const g = groups.find((x) => x.some((y) => alike(y, other)));
    if (g) g.push(source);
    else groups.push([other, source]);
  }
  const order = (x: string) => {
    const k = sources.findIndex((s) => alike(s, x));
    return k < 0 ? sources.length : k;
  };
  return groups
    .filter((g) => g.length > 1)
    .map((g) => [...g].sort((a, b) => order(a) - order(b)))
    .sort((a, b) => order(a[0]) - order(b[0]))
    .map((g) => g.join(' + '))
    .join('; ');
}
/** The sources of a process, without what sets apart two of one name: `Rider (Coal dig, may bypass)` as Rider. */
export function sourcesOf(view: BlendView | null, process: string): string[] {
  const out: string[] = [];
  for (const { source } of (view?.periods ?? []).flatMap((p) => p.coal)) {
    const at = source.toLowerCase().lastIndexOf(` (${process.trim().toLowerCase()}`);
    const name = at > 0 && /[,)]/.test(source[at + 2 + process.trim().length] ?? '') ? source.slice(0, at) : source;
    if (name && !out.some((x) => alike(x, name))) out.push(name);
  }
  return out;
}

// ---- Tables -----------------------------------------------------------------------------------------------------------

/** A setup table as its page reads it: columns by name, rows of words. */
export interface Rows {
  columns: { name: string }[];
  rows: string[][];
}
export const place = (t: Rows, name: string) => t.columns.findIndex((c) => c.name.trim().toLowerCase() === name.toLowerCase());
export const cell = (t: Rows, r: number, name: string) => (t.rows[r]?.[place(t, name)] ?? '').trim();
export const alike = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

export interface ProductSheet {
  name: string;
  rank: string;
  efficiency: string;
  highestCut: string;
  /** The least a contract wants of it and the most that sells, tonnes a month. */
  leastTonnes: string;
  mostTonnes: string;
  /** Its rows of the table, from 0: the first holds what is said once a product. */
  rows: number[];
  specs: { row: number; quality: string; least: string; most: string }[];
}

/** The products as the Products sheet lists them: a product's rows together, what's said once found on any of them. */
export function productsOf(t: Rows): ProductSheet[] {
  const out: ProductSheet[] = [];
  t.rows.forEach((row, r) => {
    if (row.every((w) => !w.trim())) return;
    const name = cell(t, r, 'product');
    let p = out.find((x) => alike(x.name, name));
    if (!p) out.push((p = { name, rank: '', efficiency: '', highestCut: '', leastTonnes: '', mostTonnes: '', rows: [], specs: [] }));
    p.rows.push(r);
    p.rank ||= cell(t, r, 'rank');
    p.efficiency ||= cell(t, r, 'efficiency');
    p.highestCut ||= cell(t, r, 'highest cut');
    p.leastTonnes ||= cell(t, r, 'least tonnes');
    p.mostTonnes ||= cell(t, r, 'most tonnes');
    const spec = { row: r, quality: cell(t, r, 'quality'), least: cell(t, r, 'at least'), most: cell(t, r, 'at most') };
    if (spec.quality || spec.least || spec.most || p.rows.length === 1) p.specs.push(spec);
  });
  return out;
}

/** What the products still need before they can be blended, as one is typed in: a spec with neither limit. */
export function unfinished(sheets: readonly ProductSheet[]): string | null {
  for (const p of sheets) for (const s of p.specs) if (s.quality && !s.least && !s.most) return `${p.name || 'A product'}'s ${qualityIn(s.quality)} has no limit yet`;
  return null;
}

export const blankRow = (t: Rows) => t.columns.map(() => '');
export const withCell = (t: Rows, row: string[], name: string, value: string) => {
  const i = place(t, name);
  return i < 0 ? row : row.map((w, j) => (j === i ? value : w));
};

/** What's said once a product (its name, rank, efficiency, highest cut or tonnes a month) written on every one of its rows. */
export const setOnProduct = (t: Rows, name: string, column: string, value: string) => t.rows.map((row, r) => (alike(cell(t, r, 'product'), name) && row.some((w) => w.trim()) ? withCell(t, row, column, value) : row));
/** One cell of a row. */
export const setCell = (t: Rows, at: number, column: string, value: string) => t.rows.map((row, r) => (r === at ? withCell(t, row, column, value) : row));
/** A cell changed from what it holds when it's written: one made of several boxes may have had another of them written since
 * the page last showed it. */
export const changeCell = (t: Rows, at: number, column: string, change: (now: string) => string) => setCell(t, at, column, change(cell(t, at, column)));

/** A row added after a product's last, for another spec: what's said once a product on it too. */
export function addSpec(t: Rows, p: ProductSheet, quality: string): string[][] {
  const row = t.columns.map((c) => ({ product: p.name, rank: p.rank, efficiency: p.efficiency, 'highest cut': p.highestCut, 'least tonnes': p.leastTonnes, 'most tonnes': p.mostTonnes, quality })[c.name.trim().toLowerCase()] ?? '');
  const at = (p.rows.at(-1) ?? t.rows.length - 1) + 1;
  return [...t.rows.slice(0, at), row, ...t.rows.slice(at)];
}

/** A new product, after the rest, ranked after them. */
export function addProduct(t: Rows, quality: string): { name: string; rows: string[][] } {
  const have = productsOf(t);
  let n = have.length + 1;
  while (have.some((p) => alike(p.name, `Product ${n}`))) n++;
  const rank = Math.max(0, ...have.map((p) => Number(p.rank) || 1)) + 1;
  const name = `Product ${n}`;
  return { name, rows: [...t.rows.filter((r) => r.some((w) => w.trim())), t.columns.map((c) => ({ product: name, rank: String(rank), quality })[c.name.trim().toLowerCase()] ?? '')] };
}

/** The live row and column of a spec shown on its card, to edit there: none once it's been taken out or changed. */
export function specCell(sheets: readonly ProductSheet[], product: string, quality: string, side: 'least' | 'most'): { row: number; value: string } | null {
  const p = sheets.find((x) => alike(x.name, product));
  const rows = p?.specs.filter((s) => alike(s.quality, quality)) ?? [];
  const s = rows.find((x) => x[side]) ?? rows[0];
  return s ? { row: s.row, value: s[side] } : null;
}

export interface CurveSheet {
  /** The coal it's for, in words; Default where it's for everything. */
  name: string;
  isDefault: boolean;
  rows: { row: number; band: string; mass: number; values: string[]; cumMass: number; cumFirst: number | null }[];
  /** What its masses add up to. */
  sum: number;
  /** Its last row has a density, so it has no sinks. */
  open: boolean;
}

/** The washability's quality columns: what comes after mass. */
export function washQualities(t: Rows): string[] {
  const m = place(t, 'mass');
  return m < 0 ? [] : t.columns.slice(m + 1).map((c) => c.name).filter((n) => !alike(n, 'note'));
}

/**
 * The Washability table a curve at a time, as the engine reads it: a curve ends with the row with no density, its sinks,
 * and which coal it's for may be on its first row alone. The floats' yield and first quality cumulated down it.
 */
export function curvesOf(t: Rows): CurveSheet[] {
  const d = place(t, 'density');
  const qualities = washQualities(t);
  if (d < 0) return [];
  const out: CurveSheet[] = [];
  let open: CurveSheet | null = null;
  let last = '';
  let content = 0;
  t.rows.forEach((row, r) => {
    if (row.every((w) => !w.trim())) return;
    const words = t.columns.slice(0, d).map((c, i) => ({ name: c.name, w: (row[i] ?? '').trim() })).filter((x) => x.w);
    if (!open) {
      out.push((open = { name: words.map((x) => (words.length === 1 || alike(x.name, 'where') ? x.w : `${x.name} ${x.w}`)).join(', ') || 'Default', isDefault: words.length === 0, rows: [], sum: 0, open: true }));
      last = '';
      content = 0;
    }
    const density = cell(t, r, 'density');
    const mass = Number(cell(t, r, 'mass')) || 0;
    const values = qualities.map((q) => cell(t, r, q));
    const first = values[0] ? Number(values[0]) : NaN;
    open.sum += mass;
    content += mass * first;
    open.rows.push({
      row: r,
      band: density ? (last ? `${last} to ${density}` : `under ${density}`) : last ? `over ${last}` : 'all of it',
      mass,
      values,
      cumMass: open.sum,
      cumFirst: open.sum > 0 && Number.isFinite(content) ? content / open.sum : null,
    });
    last = density;
    if (!density) {
      open.open = false;
      open = null;
    }
  });
  return out;
}

/** The plant's hours, its piles and the trains, after the plan's columns where it has a feed rate. */
const pilesIn = (view: BlendView) => view.periods.find((p) => p.run)?.run?.piles ?? [];
const runHead = (view: BlendView) => (view.rated ? ['Plant hours', 'Its hours could wash, t', 'Washed, t', 'Held back by', 'Most railed, t', 'Railed, t', ...pilesIn(view).map((p) => `${p.name} ${p.kind} pile at the end, t`)] : []);
const runCells = (view: BlendView, { run }: BlendView['periods'][number]) => (view.rated ? [run?.hours ?? '', run?.could_wash ?? '', run?.washed ?? '', run?.held ?? '', run?.trains ?? '', run?.railed ?? '', ...pilesIn(view).map((p) => run?.piles.find((x) => x.kind === p.kind && x.name === p.name)?.end ?? '')] : []);

/** The by-period table's rows, full numbers: a header, then a row a period. */
export function periodRows(view: BlendView): (string | number)[][] {
  const on = !!view.plant?.used;
  const head = ['Period', 'Coal fed, t', ...view.products.flatMap((p) => [`${p.name}, t`, ...view.qualities.map((q) => `${p.name} ${q.name}`)]), 'Rejects, t', 'Not placed, t', ...(on ? [...view.products.flatMap((p) => [`${p.name} at the plant's best, t`, ...view.qualities.map((q) => `${p.name} at the plant's best ${q.name}`)]), "Rejects at the plant's best, t", "Not placed at the plant's best, t", 'No plant yield, t'] : []), ...(view.planned ? [...view.products.flatMap((p) => [`${p.name} at the plant's densities, t`, `${p.name} planned, t`, ...view.qualities.map((q) => `${p.name} planned ${q.name}`)]), 'Planned rejects, t', 'Not washed or placed, t', 'Campaigns', 'Density changes'] : []), ...runHead(view)];
  const lines = view.periods.map((p, k) => {
    const s = sumOf(view, k);
    return [p.label, s.total, ...s.made.flatMap((m) => [m.tonnes, ...m.qualities.map((q) => q ?? '')]), s.rejects, s.notPlaced, ...(s.plant ? [...s.made.flatMap((m) => [m.plant?.tonnes ?? 0, ...(m.plant?.qualities ?? []).map((q) => q ?? '')]), s.plant.rejects, s.plant.notPlaced, s.noYield] : []), ...(s.plan ? [...s.made.flatMap((m) => [m.plan?.atDensities ?? 0, m.plan?.tonnes ?? 0, ...(m.plan?.qualities ?? []).map((q) => q ?? '')]), s.plan.rejects, s.plan.notPlaced, s.plan.campaigns, s.plan.changes] : []), ...runCells(view, p)];
  });
  return [head, ...lines];
}
const quoted = (w: string | number) => (/[",\n\r]/.test(String(w)) ? `"${String(w).replace(/"/g, '""')}"` : String(w));
/** Those rows as a CSV, and as Excel takes them pasted. */
export const csvOf = (rows: readonly (readonly (string | number)[])[]) => `${rows.map((r) => r.map(quoted).join(',')).join('\n')}\n`;
export const pasteOf = (rows: readonly (readonly (string | number)[])[]) => rows.map((r) => r.join('\t')).join('\n');

/** The coal that may bypass, in the filters' words (`Seam: U, L`): `yes` where every seam is ticked, none where none is. */
export function bypassWords(level: string, ticked: readonly string[], all: readonly string[]): string {
  if (ticked.length === 0) return '';
  return ticked.length === all.length ? 'yes' : `${level}: ${ticked.join(', ')}`;
}
/** Which of a level's words a bypass cell ticks; null where it's written some other way, to type instead. */
export function bypassTicks(cellWords: string, level: string, all: readonly string[]): string[] | null {
  const w = cellWords.trim();
  if (!w || alike(w, 'no')) return [];
  if (alike(w, 'yes') || alike(w, 'all')) return [...all];
  const at = w.indexOf(':');
  if (at < 0 || w.includes(';') || !alike(w.slice(0, at), level)) return null;
  const got = w
    .slice(at + 1)
    .split(',')
    .map((x) => x.trim())
    .filter(Boolean)
    .map((x) => all.find((a) => alike(a, x)));
  return got.every((x) => x !== undefined) ? (got as string[]) : null;
}

/** A cell of names and values (`ash: 78; sulphur: 0.1`) apart, and together again without the empty ones. */
export const pairsOf = (words: string): [string, string][] =>
  words
    .split(';')
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => {
      const at = p.indexOf(':');
      return at < 0 ? [p, ''] : [p.slice(0, at).trim(), p.slice(at + 1).trim()];
    });
export function withPair(words: string, name: string, value: string): string {
  const have = pairsOf(words);
  const next = have.some(([n]) => alike(n, name)) ? have.map(([n, v]): [string, string] => (alike(n, name) ? [n, value.trim()] : [n, v])) : [...have, [name, value.trim()] as [string, string]];
  return next.filter(([, v]) => v).map(([n, v]) => `${n}: ${v}`).join('; ');
}

// ---- Blending by itself -------------------------------------------------------------------------------------------------

/** What was so when the blend was last looked at: how many runs undo could take off, and whether it was out of date. */
export interface Looked {
  mark: number;
  stale: boolean;
}

/**
 * Whether a scenario kept blended by itself is blended now, and whether it's one undo with the step that put it out of
 * date. A step that did is joined, as is one that may have put right what the last was refused for; one out of date
 * already is blended alone once its page is open; an undo never sets it off, or undoing a blend would bring it straight
 * back; one refused waits until something it reads changes.
 */
export function blendNext(last: Looked | null, now: Looked & { key: string }, { onPage, refused, held }: { onPage: boolean; refused: string | null; held: string | null }): 'no' | 'alone' | 'joined' | 'hold' {
  if (!now.stale) return 'no';
  if (last && now.mark < last.mark) return 'hold';
  if (refused === now.key || held === now.key) return 'no';
  if (last && (!last.stale || refused !== null) && now.mark > last.mark) return 'joined';
  return onPage ? 'alone' : 'no';
}
