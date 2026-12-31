/**
 * Trying a product's price on the Blend page (decision 0135, "Product pricing plan" PC3), kept free of React: the five
 * prices between the two typed, what's made at each as a row a product, and in words where the mix changes. Every figure
 * is one the engine gave.
 */
import type { BlendTries, BlendWay } from '@/bridge';
import { NOTHING } from './blendSums.ts';
import { change, fromWords, millions, plainNumber, type PriceSheet, tonnePrice } from './priceSums.ts';
import { kt } from './format.ts';

/** How many prices are tried at once. */
export const TRIED = 5;

/** What the two boxes start as: the price it has now, and twice it; empty where it has none. */
export function firstRange(p: PriceSheet | null): { from: string; to: string } {
  const now = Number(p?.from[0]?.price);
  return now > 0 ? { from: String(now), to: String(Math.round(now * 200) / 100) } : { from: '', to: '' };
}

/** The prices evenly from the lowest to the highest typed, to the cent; or why there are none. */
export function pricesBetween(from: string, to: string): { prices: number[] } | { why: string } {
  const [a, b] = [from, to].map((w) => (plainNumber(w) ? Number(plainNumber(w)) : Number.NaN));
  if (!Number.isFinite(a) || !Number.isFinite(b)) return { why: 'Type the lowest and the highest price to try.' };
  if (a < 0) return { why: 'A price is $0 a tonne or more.' };
  if (b - a < 0.01 * (TRIED - 1)) return { why: 'The second price must be more than the first.' };
  return { prices: Array.from({ length: TRIED }, (_, k) => Math.round((a + ((b - a) * k) / (TRIED - 1)) * 100) / 100) };
}

/** What a price tried stands in for, where the product's own changes by date; empty where it has one price. */
export function standsFor(p: PriceSheet | null): string {
  const typed = (p?.from ?? []).filter((f) => f.price);
  if (typed.length < 2) return '';
  return `Each is tried on every date, in place of ${typed.map((f, k) => `${tonnePrice(Number(f.price))}${k ? ` from ${fromWords(f.from)}` : ''}`).join(', then ')}.`;
}

/** The plan a blend by price would keep at each price: by rank where that's worth more. */
const keptAt = (t: BlendTries): BlendWay[] => t.tries.map((x) => (x.rank_kept ? x.by_rank : x.by_price));
const add = (v: readonly number[]) => v.reduce((a, b) => a + b, 0);

export interface TryRow {
  key: string;
  words: string;
  /** Its product's place, for its colour; none for a sum. */
  product: number | null;
  /** A price each. */
  cells: string[];
  strong?: boolean;
}
/** A row a product, then product in all, what falls short of its least where any does, the worth and how it stands to rank. */
export function tryRows(t: BlendTries): TryRow[] {
  const kept = keptAt(t);
  const short = kept.map((w) => add(w.short));
  return [
    ...t.products.map((name, k): TryRow => ({ key: `product:${name}`, words: name, product: k, cells: kept.map((w) => kt(w.made[k])) })),
    { key: 'all', words: 'Product in all', product: null, cells: kept.map((w) => kt(add(w.made))) },
    ...(short.some((s) => s >= NOTHING * kept.length) ? [{ key: 'short', words: 'Short of least tonnes', product: null, cells: short.map((s) => (s >= NOTHING ? kt(s) : '–')) }] : []),
    { key: 'worth', words: 'Worth', product: null, cells: kept.map((w) => millions(w.worth)), strong: true },
    { key: 'rank', words: 'Against by rank', product: null, cells: t.tries.map((x, k) => (x.rank_kept ? 'rank is kept' : change(kept[k].worth - x.by_rank.worth, millions))) },
  ];
}

/** Under this part of all that's made, a product's change isn't the mix changing. */
const LITTLE = 0.02;
/** The step between two prices the mix changes most over, by its first; none where it hardly changes over any. */
export function mixStep(t: BlendTries): number | null {
  const kept = keptAt(t);
  const all = Math.max(...kept.map((w) => add(w.made)));
  const moved = kept.slice(1).map((w, k) => Math.max(...w.made.map((m, p) => Math.abs(m - kept[k].made[p]))));
  const most = Math.max(...moved);
  return moved.length && all > 0 && most > all * LITTLE ? moved.indexOf(most) : null;
}
/** Where the mix changes, in words: between which two prices the most, by how much, and what's no longer made or only then is. */
export function mixWords(t: BlendTries): string {
  const prices = t.tries.map((x) => tonnePrice(x.price));
  const step = mixStep(t);
  if (step === null) return `What's made hardly changes from ${prices[0]} to ${prices[prices.length - 1]}.`;
  const kept = keptAt(t);
  const all = Math.max(...kept.map((w) => add(w.made)));
  const moves = t.products
    .map((name, k) => ({ name, by: kept[step + 1].made[k] - kept[step].made[k] }))
    .filter((m) => Math.abs(m.by) > all * LITTLE)
    .sort((a, b) => Math.abs(b.by) - Math.abs(a.by));
  const out = [`What's made changes most between ${prices[step]} and ${prices[step + 1]}: ${moves.map((m) => `${m.name} ${change(m.by, kt)}`).join(', ')}.`];
  t.products.forEach((name, k) => {
    const made = kept.map((w) => w.made[k] >= NOTHING);
    const turns = made.findIndex((m, n) => n > 0 && m !== made[n - 1]);
    // Only where it turns once: made and not by turns isn't a price it stops at.
    if (turns > 0 && made.slice(turns).every((m) => m === made[turns])) out.push(made[turns] ? `${name} is made only from ${prices[turns]} up.` : `No ${name} is made from ${prices[turns]} up.`);
  });
  return out.join(' ');
}
