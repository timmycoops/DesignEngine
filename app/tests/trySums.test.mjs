// Trying a price on the Blend page (decision 0135, "Product pricing plan" PC3): the five prices between two, a row a product
// at each, and where the mix changes. Hand sums. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { firstRange, mixStep, mixWords, pricesBetween, standsFor, tryRows } from '../src/panels/trySums.ts';

const way = (made, worth, short = made.map(() => 0)) => ({ made, value: made, short, washing: 0, worth });
const rank = (worth) => way([900_000, 600_000, 0], worth);
/** Semi-soft goes to thermal between $180 and $210; at $120 by rank is worth more. */
const TRIES = {
  product: 2, products: ['Hard coking', 'Semi-soft', 'Thermal'], by: 'month', answer: 'plan', ms: 5,
  tries: [
    { price: 120, by_price: way([890_000, 610_000, 0], 388e6), by_rank: rank(390e6), rank_kept: true },
    { price: 150, by_price: way([900_000, 600_000, 10_000], 391.5e6), by_rank: rank(390e6), rank_kept: false },
    { price: 180, by_price: way([905_000, 590_000, 20_000], 393e6), by_rank: rank(390e6), rank_kept: false },
    { price: 210, by_price: way([920_000, 0, 700_000], 423e6), by_rank: rank(390e6), rank_kept: false },
    { price: 240, by_price: way([920_000, 0, 710_000], 446e6), by_rank: rank(390e6), rank_kept: false },
  ],
};

test('five prices evenly between the two typed', () => {
  assert.deepEqual(pricesBetween('120', '$240'), { prices: [120, 150, 180, 210, 240] });
  assert.deepEqual(pricesBetween('100', '101'), { prices: [100, 100.25, 100.5, 100.75, 101] });
  assert.deepEqual(pricesBetween('0', '1,000'), { prices: [0, 250, 500, 750, 1000] });
  for (const [a, b, why] of [['', '240', /lowest and the highest/], ['x', '240', /lowest and the highest/], ['240', '120', /more than the first/], ['120', '120', /more than the first/], ['-5', '120', /\$0 a tonne or more/]]) assert.match(pricesBetween(a, b).why, why);
});

test('it starts from the price now to twice it', () => {
  const p = (...from) => ({ product: 'Thermal', from: from.map(([date, price]) => ({ from: date, price, moves: [] })) });
  assert.deepEqual([firstRange(p(['', '120'])), firstRange(p(['', '87.35'])), firstRange(null), firstRange(p(['', '']))], [{ from: '120', to: '240' }, { from: '87.35', to: '174.7' }, { from: '', to: '' }, { from: '', to: '' }]);
  assert.equal(standsFor(p(['', '120'])), '');
  assert.equal(standsFor(p(['', '120'], ['2028-01-01', '240'], ['2029-07-01', '180.5'])), 'Each is tried on every date, in place of $120, then $240 from Jan 2028, then $180.50 from Jul 2029.');
});

test('a row a product, the plan it would keep at each price', () => {
  const rows = tryRows(TRIES);
  assert.deepEqual(rows.map((r) => r.words), ['Hard coking', 'Semi-soft', 'Thermal', 'Product in all', 'Worth', 'Against by rank']);
  assert.deepEqual(rows[0].cells, ['900 kt', '900 kt', '905 kt', '920 kt', '920 kt'], 'at $120 by rank is kept');
  assert.deepEqual(rows[1].cells, ['600 kt', '600 kt', '590 kt', '0 t', '0 t']);
  assert.deepEqual(rows[3].cells, ['1,500 kt', '1,510 kt', '1,515 kt', '1,620 kt', '1,630 kt']);
  assert.deepEqual(rows[4].cells, ['$390 M', '$392 M', '$393 M', '$423 M', '$446 M']);
  assert.deepEqual(rows[5].cells, ['rank is kept', '+$1.5 M', '+$3.0 M', '+$33.0 M', '+$56.0 M']);
  const short = { ...TRIES, tries: TRIES.tries.map((x, k) => ({ ...x, by_price: { ...x.by_price, short: [0, k === 3 ? 12_000 : 0, 0] } })) };
  assert.deepEqual(tryRows(short).find((r) => r.key === 'short').cells, ['–', '–', '–', '12 kt', '–']);
});

test('where the mix changes is said', () => {
  assert.equal(mixStep(TRIES), 2);
  assert.equal(mixWords(TRIES), "What's made changes most between $180 and $210: Thermal +680 kt, Semi-soft −590 kt. No Semi-soft is made from $210 up. Thermal is made only from $150 up.");
  // Nothing moves by a fiftieth of what's made.
  const flat = { ...TRIES, tries: TRIES.tries.slice(1, 3) };
  assert.equal(mixStep(flat), null);
  assert.equal(mixWords(flat), "What's made hardly changes from $150 to $180.");
  // Made and not by turns isn't a price it stops at.
  const turns = { ...TRIES, tries: TRIES.tries.map((x, k) => ({ ...x, rank_kept: false, by_price: way([900_000, k % 2 ? 0 : 100_000, 0], 1) })) };
  assert.equal(mixWords(turns), "What's made changes most between $120 and $150: Semi-soft −100 kt.");
});
