// What the Blend page says in money (decision 0135, product pricing PC2): what the plan is worth and what each step costs,
// the plan by price beside the same by rank, and the Prices table a product a row and a date a column. Hand sums, each to
// the cent unless it says otherwise. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { change, changedRows, costsMoney, dateTyped, fromWords, givePrices, keptWords, leastWords, millions, moneyAt, movesOf, periodRowsMoney, plainNumber, priceCell, priceChanges, priceDates, priceLeftOut, pricesFor, pricesOf, pricesUnfinished, removeDate, renamePrices, setMove, setPrice, soldAt, unpriced, unpricedWords, worthLead, worthSum } from '../src/panels/priceSums.ts';

const near = (got, want, within = 0.01) => assert.ok(Math.abs(got - want) <= within, `${got} is not ${want}`);
const spec = { came_to: 10, worth: 0, unmet: false };
/** Ideal tonnes and $, by the campaign rules alone, and the plan's. */
const made = (price, [t, v], [rt, rv], [pt, pv], more = {}) => ({ tonnes: t, qualities: [10], densest: 1.4, cut_costs: 0, why: '', specs: [spec], price, value: v, least_tonnes: null, most_tonnes: null, plant: null, plan: { tonnes: pt, by_rules: rt, qualities: [10], why: '', specs: [spec], value: pv, by_rules_value: rv }, ...more });
const coal = (tonnes) => ({ source: 'U', tonnes, stone: 0, on_default: 0, raw: [20], reserves: [null], into: [0, 0], rejects: 0, not_placed: 0, clean: null, no_yield: 0 });
const run = (washed, more = {}) => ({ washed, held: 'Hours', kept: 0, railed: 0, piles: [], shut: [], balance: [], trains: null, could_wash: washed, ...more });
// Two months. Coking at $300, thermal at $100 then $200; $10 a tonne washed.
const VIEW = {
  state: { blended: true, by: 'month', changed: null, mode: '' },
  valued: true, by_price: true, plan_by_price: true, planned: true, rated: true, plant: null,
  qualities: [{ name: 'ash', approximate: false }],
  products: [{ name: 'Coking', rank: 1, specs: [] }, { name: 'Thermal', rank: 2, specs: [] }],
  periods: [
    { label: '2027-12', from: '2027-12-01', to: '2027-12-31', campaigns: [], coal: [coal(20_000)], run: run(20_000, { held: 'Kept', kept: 5_000 }), washing: { ideal: 200_000, plant: null, by_rules: 200_000, plan: 200_000 },
      made: [made(300, [10_000, 3_000_000], [9_000, 2_700_000], [8_000, 2_400_000], { least_tonnes: 9_000 }), made(100, [4_000, 400_000], [4_000, 400_000], [4_000, 400_000])] },
    { label: '2028-01', from: '2028-01-01', to: '2028-01-31', campaigns: [], coal: [coal(30_000)], run: run(20_000), washing: { ideal: 300_000, plant: null, by_rules: 300_000, plan: 200_000 },
      made: [made(300, [10_000, 3_000_000], [9_000, 2_700_000], [9_000, 2_700_000], { least_tonnes: 9_000 }), made(200, [5_000, 1_000_000], [5_000, 1_000_000], [6_000, 1_200_000])] },
  ],
  beside: { rank: { made: [18_000, 9_000], value: [5_400_000, 900_000], short: [0, 0], washing: 400_000, worth: 5_900_000 }, price: { made: [17_000, 10_000], value: [5_100_000, 1_600_000], short: [1_000, 0], washing: 400_000, worth: 6_300_000 } },
};

test('money in words', () => {
  assert.deepEqual([1_258_400_000, 44_840_000, -400_000, -20_000, 0].map(millions), ['$1,258 M', '$44.8 M', '−$0.4 M', '$0.0 M', '$0.0 M']);
  assert.deepEqual([change(400_000, millions), change(-1_200_000, millions), change(20_000, millions)], ['+$0.4 M', '−$1.2 M', 'same']);
  assert.deepEqual([costsMoney('Its campaigns', 10e6, 8e6), costsMoney('Trains', 8e6, 9e6), costsMoney('Hours', 8e6, 8e6 + 49_000)], ['Its campaigns cost $2.0 M', 'Trains add $1.0 M', 'Hours cost nothing']);
});

test('what the plan is worth, a step at a time', () => {
  const s = worthSum(VIEW);
  // Ideal 3.4 + 4.0 less 0.5 = 6.9 M; by its rules 3.1 + 3.7 less 0.5 = 6.3 M; the plan 2.8 + 3.9 less 0.4 = 6.3 M.
  assert.deepEqual(s.steps.map((x) => [x.key, x.worth]), [['ideal', 6_900_000], ['even', 6_300_000], ['plan', 6_300_000]]);
  assert.deepEqual(s.steps.map((x) => x.cost), ['', 'Its densities and campaigns cost $0.6 M', 'Hours, trains and the coal already on piles cost nothing']);
  assert.deepEqual([s.sells, s.washing, s.worth, s.per], [6_700_000, 400_000, 6_300_000, 'A ROM tonne washed']);
  // 6.3 M over the 40,000 t washed.
  near(s.tonne, 157.5);
  near(moneyAt(VIEW, 1, 'plan').worth, 3_700_000);
  assert.equal(worthSum({ ...VIEW, valued: false }), null);
  // With no plant: the perfect cut alone, over the 50,000 t dug.
  const ideal = worthSum({ ...VIEW, planned: false, rated: false });
  assert.deepEqual([ideal.steps.length, ideal.worth, ideal.per], [1, 6_900_000, 'A ROM tonne dug']);
  near(ideal.tonne, 138);
  assert.deepEqual(worthSum({ ...VIEW, rated: false }).steps.map((x) => x.key), ['ideal', 'plan']);
});

test('what price did, said against rank', () => {
  const said = (v) => { const l = worthLead(v); return `${l.before} ${l.worth}${l.against && `, ${l.against}`}`; };
  assert.equal(said(VIEW), 'Made by price, this plan is worth $6.3 M, $0.4 M more than by rank');
  assert.equal(said({ ...VIEW, beside: { ...VIEW.beside, rank: { ...VIEW.beside.rank, worth: 6_280_000 } } }), 'Made by price, this plan is worth $6.3 M, the same as by rank');
  assert.equal(said({ ...VIEW, plan_by_price: false }), "The plan by rank is worth more here, so it's the one kept: $6.3 M");
  assert.equal(said({ ...VIEW, by_price: false, plan_by_price: false, beside: null }), 'Made by rank, this plan is worth $6.3 M');
  assert.equal(keptWords(VIEW), 'In 1 month the plant had hours to spare and kept coal, at most 5 kt, for a later blend worth more.');
  assert.deepEqual(changedRows(VIEW).map((r) => [r.what, r.rank, r.price, r.change]), [['Coking', '18 kt', '17 kt', '−1 kt'], ['Thermal', '9 kt', '10 kt', '+1 kt'], ['Product in all', '27 kt', '27 kt', 'same'], ['Worth', '$5.9 M', '$6.3 M', '+$0.4 M']]);
  assert.deepEqual(changedRows({ ...VIEW, by_price: false }), []);
  const none = { ...VIEW, beside: { ...VIEW.beside, price: { ...VIEW.beside.price, made: [27_000, 0] } } };
  assert.deepEqual([priceLeftOut(none, 0), priceLeftOut(none, 1), priceLeftOut({ ...none, plan_by_price: false }, 1)], [false, true, false]);
});

test('a contract short by more than 10 t in a month is said', () => {
  // December's plan is 8,000 of 9,000 t; January's all of it.
  assert.deepEqual(leastWords(VIEW, null, 0), { words: 'short in 1 month', short: true });
  assert.deepEqual([leastWords(VIEW, 0, 0).words, leastWords(VIEW, 1, 0).words, leastWords(VIEW, null, 1).words], ['short this month', 'made', '']);
  assert.equal(leastWords({ ...VIEW, planned: false, rated: false }, null, 0).words, 'made every month');
});

test('a price that changes is marked where it does, and the CSV has the money after the tonnes', () => {
  assert.deepEqual(priceChanges(VIEW), [{ at: 1, words: 'Thermal $200' }]);
  const [head, first] = periodRowsMoney(VIEW);
  assert.deepEqual(head.slice(-6), ['Coking price, $/t', 'Coking planned, $', 'Thermal price, $/t', 'Thermal planned, $', 'Washing, $', 'Worth, $']);
  assert.deepEqual(first.slice(-6), [300, 2_400_000, 100, 400_000, 200_000, 2_600_000]);
  assert.equal(periodRowsMoney({ ...VIEW, valued: false })[0].includes('Worth, $'), false);
});

const T = (rows) => ({ columns: ['product', 'from', 'price', 'quality', 'base', 'off per 1', 'note'].map((name) => ({ name })), rows });
const ROWS = [['Coking', '', '300', '', '', '', ''], ['Thermal', '', '120', 'ash', '18', '1.5', ''], ['', '', '', '', '', '', ''], ['Thermal', '2028-01-01', '240', 'ash', '18', '1.5', '']];

test('the Prices table is read a product a row and a date a column', () => {
  const p = pricesOf(T(ROWS));
  assert.deepEqual([p.map((x) => x.product), priceDates(p)], [['Coking', 'Thermal'], ['2028-01-01']]);
  assert.deepEqual([priceCell(p[1], ''), priceCell(p[1], '2028-01-01'), priceCell(p[0], '2028-01-01')], [{ price: '120', carried: '' }, { price: '240', carried: '120' }, { price: '', carried: '300' }]);
  assert.deepEqual(movesOf(p[1]), { moves: [{ quality: 'ash', base: '18', off: '1.5' }], differ: false });
  assert.equal(movesOf(pricesOf(T([ROWS[1], ['Thermal', '2028-01-01', '240', '', '', '', '']]))[0]).differ, true);
  assert.deepEqual(unpriced(p, ['Coking', 'thermal', 'PCI']), ['PCI']);
  assert.equal(pricesUnfinished(p, ['Thermal']), null);
  assert.equal(pricesUnfinished(pricesOf(T([['Thermal', '', '120', 'ash', '18', '', '']])), ['Thermal']), "Thermal's price moves with ash, and needs what comes off for each 1 over");
});

test('a price typed, changed and emptied is written as the engine reads it', () => {
  // A new date says how it moves for itself, on a row after the product's last.
  const later = setPrice(T(ROWS), 'Thermal', '2029-07-01', '180');
  assert.deepEqual(later[4], ['Thermal', '2029-07-01', '180', 'ash', '18', '1.5', '']);
  assert.deepEqual(setPrice(T(ROWS), 'thermal', '2028-01-01', '250')[3][2], '250');
  assert.deepEqual(setPrice(T([]), 'PCI', '', '210'), [['PCI', '', '210', '', '', '', '']]);
  // Emptied, a later date goes; the first keeps how it moves, and with nothing left to say its row goes.
  assert.equal(setPrice(T(ROWS), 'Thermal', '2028-01-01', '').length, 3);
  assert.deepEqual(setPrice(T(ROWS), 'Thermal', '', '')[1], ['Thermal', '', '', 'ash', '18', '1.5', '']);
  assert.equal(setPrice(T(ROWS), 'Coking', '', '').some((r) => r[0] === 'Coking'), false);
  // Two qualities: a date's price is on its first row alone.
  const two = [...ROWS.slice(0, 2), ['Thermal', '', '', 'sulphur', '0.6', '20', '']];
  assert.deepEqual(setPrice(T(two), 'Thermal', '2028-01-01', '240').slice(3).map((r) => r.slice(2, 5)), [['240', 'ash', '18'], ['', 'sulphur', '0.6']]);
});

test('how a price moves is changed on every date, and a rename or a date taken out goes through', () => {
  assert.deepEqual(setMove(T(ROWS), 'Thermal', 0, { base: '20' }).filter((r) => r[0] === 'Thermal').map((r) => r[4]), ['20', '20']);
  assert.deepEqual(setMove(T(ROWS), 'Thermal', 0, { quality: '' }).filter((r) => r[0] === 'Thermal'), [['Thermal', '', '120', '', '', '', ''], ['Thermal', '2028-01-01', '240', '', '', '', '']]);
  assert.deepEqual(setMove(T(ROWS), 'Coking', 0, { quality: 'csn' })[0], ['Coking', '', '300', 'csn', '', '', '']);
  assert.deepEqual(removeDate(T(ROWS), '2028-01-01'), ROWS.slice(0, 3));
  assert.deepEqual(renamePrices(T(ROWS), 'thermal', 'Export').map((r) => r[0]), ['Coking', 'Export', '', 'Export']);
  assert.equal(pricesFor(pricesOf(T(renamePrices(T(ROWS), 'Thermal', null))), 'Thermal'), null);
});

test('dates and figures as they are typed', () => {
  assert.deepEqual(['Jan 2028', '2028-01', '1/1/2028', '15 january 2028', '2028', '15/3/2028'].map(dateTyped), ['2028-01-01', '2028-01-01', '2028-01-01', '2028-01-15', '2028-01-01', '2028-03-15']);
  assert.deepEqual(['soon', '31 Apr 2028', '2028-13', ''].map(dateTyped), [null, null, null, null]);
  assert.deepEqual(['2028-01-01', '2028-01-15'].map(fromWords), ['Jan 2028', '15 Jan 2028']);
  assert.deepEqual(['$1,250.50', '40,000 t', '1.5'].map(plainNumber), ['1250.50', '40000', '1.5']);
  assert.deepEqual([soldAt(2_467_500, 10_000, { name: 'ash', value: 13.5 }), soldAt(3_000_000, 10_000, null)], ['$246.75 a tonne at 13.5 % ash', '$300 a tonne']);
});

test('what a scenario still needs is said', () => {
  assert.equal(unpricedWords(['Hard coking', 'Semi-soft', 'Thermal'], 'rank', true), "Hard coking, Semi-soft and Thermal have no price yet. It's blended by price once each has one; this is the last blend, by rank.");
  assert.equal(unpricedWords(['Thermal'], null, false), 'Thermal has no price yet. It can be blended by price once it has one.');
  assert.deepEqual([givePrices(['A', 'B'], 2), givePrices(['B'], 2), givePrices([], 2)], ["Give the products prices to see what it's worth.", "Give B a price too to see what it's worth.", '']);
});
