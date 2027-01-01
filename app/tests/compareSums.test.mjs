// The Blend page's Compare sheet (decision 0135, CB5): each scenario's figures and their differences by hand, what sets two
// apart besides their digging, and a product by period on the same dates. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { apart, byPeriod, compareLead, compareRows, figure, productsApart, productsIn, unlike, unlikeKind } from '../src/panels/compareSums.ts';

const near = (got, want, within = 1e-6) => assert.ok(Math.abs(got - want) <= within, `${got} is not ${want}`);
const spec = (quality, most) => ({ quality, least: null, most });
const PRODUCTS = [{ name: 'Thermal', rank: 2, highest_cut: null, cut_read_as: null, specs: [] }, { name: 'Coking', rank: 1, highest_cut: null, cut_read_as: null, specs: [spec('ash', 10)] }];
/** A month: dug, washed, and made of each product; what waits is what's dug less what's washed. */
const month = (label, days, dug, washed, made, waits, could = 100_000) => ({
  label, from: `${label}-01`, to: `${label}-${days}`,
  made: made.map((t) => ({ tonnes: t * 1.2, qualities: [], densest: null, cut_costs: 0, why: '', specs: [], plan: { at_densities: t, by_rules: t, tonnes: t, qualities: [], why: '', specs: [] } })),
  coal: [{ source: 'U', tonnes: dug, stone: 0, on_default: 0, raw: [], reserves: [], into: made, rejects: 0, not_placed: 0, water: 0, clean: null, plan: null }],
  campaigns: washed ? [{ group: 'U', density: 1.4, second_density: null, from: `${label}-01 00:00`, to: `${label}-02 00:00`, starts: 0, days: 1, fed: washed, lots: made.map((tonnes, k) => ({ product: PRODUCTS[k].name, tonnes, qualities: [] })) }] : [],
  run: { hours: 500, could_wash: could, washed, held: 'Hours', shut: [], trains: null, railed: 0, piles: [{ kind: 'ROM', name: 'U', start: 0, into: dug, out: washed, end: waits, room: null }, { kind: 'ROM', name: 'L', start: 0, into: 0, out: 0, end: 1_000, room: null }], balance: [] },
});
const view = (periods, more = {}) => ({ state: { blended: true, by: 'month', changed: null, mode: '' }, planned: true, rated: true, qualities: [], products: PRODUCTS, periods, ...more });
const BASE = { id: 'a', name: 'Base', view: view([month('2027-11', 30, 100_000, 80_000, [10_000, 40_000], 20_000), month('2027-12', 31, 100_000, 100_000, [12_000, 50_000], 20_000), month('2028-01', 31, 0, 20_000, [2_000, 10_000], 0)]) };
const FAST = { id: 'b', name: 'Two loaders', view: view([month('2027-11', 30, 200_000, 100_000, [10_000, 55_000], 100_000), month('2027-12', 31, 0, 100_000, [15_000, 47_000], 0)]) };
const row = (rows, key) => rows.find((r) => r.key === key);

test('a column a scenario, by hand', () => {
  const rows = compareRows([BASE, FAST], 0);
  assert.deepEqual(rows.map((r) => r.words), ['Coal dug', 'Thermal', 'Coking', 'Product in all', 'Product from what was washed', 'Plant hours used', 'Most coal waiting', 'Months to wash it all', 'Coking by 31 Dec 2027']);
  assert.deepEqual(['coal', 'product:Thermal', 'product:Coking', 'all', 'waiting', 'periods', 'early'].map((k) => row(rows, k).values), [[200_000, 200_000], [24_000, 25_000], [100_000, 102_000], [124_000, 127_000], [21_000, 101_000], [3, 2], [90_000, 102_000]]);
  near(row(rows, 'yield').values[0], 62);
  near(row(rows, 'yield').values[1], 63.5);
  near(row(rows, 'hours').values[0], 200 / 3);
  assert.equal(row(rows, 'product:Coking').product, 1, 'its own colour, whichever is first by rank');
});

test('it opens with the product against the base, by hand', () => {
  const said = (...of) => compareLead(...of).map((s) => s.words).join('');
  // 24 and 100 kt against 25 and 102.
  assert.equal(said(BASE, FAST), 'Two loaders makes 3 kt more product than Base: 127 kt against 124 kt. Every product gains.');
  assert.equal(said(FAST, BASE), 'Base makes 3 kt less product than Two loaders: 124 kt against 127 kt. Every product falls.');
  assert.equal(said(BASE, { ...BASE, name: 'Copy' }), 'Copy makes as much product as Base, 124 kt.');
  assert.deepEqual(productsApart(BASE, FAST, ['Thermal', 'Coking']).map((p) => [p.by, p.words, p.length]), [[1_000, '+1.0', 0.5], [2_000, '+2.0', 1]]);
  // One up and one down, and a product the other doesn't make falls by all of it.
  const mixed = { ...FAST, name: 'Mixed', view: view([month('2027-11', 30, 200_000, 100_000, [30_000, 90_000], 0)]) };
  assert.equal(said(BASE, mixed), 'Mixed makes 4 kt less product than Base: 120 kt against 124 kt. Coking falls; Thermal gains.');
  const one = { ...FAST, name: 'One', view: view([month('2027-11', 30, 200_000, 100_000, [24_000], 0)], { products: PRODUCTS.slice(0, 1) }) };
  assert.equal(said(BASE, one), 'One makes 100 kt less product than Base: 24 kt against 124 kt. Coking falls.');
  // $31.4 M and $32.1 M, as the next test has them.
  const priced = (c) => ({ ...c, view: { ...c.view, valued: true, by_price: false, plant: null, wash_cost: 5, periods: c.view.periods.map((p) => ({ ...p, washing: { ideal: 0, plant: null, by_rules: 0, plan: p.run.washed * 5 }, made: p.made.map((m, k) => ({ ...m, plan: { ...m.plan, value: m.plan.tonnes * [100, 300][k] } })) })) } });
  assert.match(said(priced(BASE), priced(FAST)), / It's worth \$700 k more, \$32 M against \$31 M\.$/);
  assert.deepEqual(unlikeKind(BASE, FAST), []);
  assert.deepEqual(unlikeKind(BASE, { ...FAST, view: { ...FAST.view, state: { ...FAST.view.state, by: 'quarter' } } }), ['Two loaders is blended by quarter, Base by month']);
});

test('figures and differences as the table has them', () => {
  assert.deepEqual([figure('kt', 124_400), figure('kt', 2_340), figure('%', 62), figure('', 17), figure('kt', null)], ['124', '2.3', '62.0', '17', '–']);
  assert.deepEqual([apart('kt', 127_000, 124_000), apart('kt', 100_000, 124_000), apart('kt', 124_020, 124_000), apart('%', 63.5, 62), apart('', 15, 17), apart('kt', null, 3)], ['+3.0', '−24', 'same', '+1.5', '−2', '']);
});

test('what each is worth, and what sets its money apart', () => {
  // Thermal at $100 and coking at $300; $5 a tonne washed. Base: 24 kt and 100 kt, 200 kt washed; the other 25 and 102, 200.
  const valued = (c, more = {}, products = PRODUCTS) => ({
    ...c,
    view: {
      ...c.view, valued: true, by_price: false, plant: null, wash_cost: 5, products,
      periods: c.view.periods.map((p) => ({ ...p, washing: { ideal: 0, plant: null, by_rules: 0, plan: p.run.washed * 5 }, made: p.made.map((m, k) => ({ ...m, plan: { ...m.plan, value: m.plan.tonnes * [100, 300][k] } })) })),
      ...more,
    },
  });
  const rows = compareRows([valued(BASE), valued(FAST), FAST], 0);
  assert.deepEqual(['sells', 'washing', 'worth'].map((k) => row(rows, k).values), [[32_400_000, 33_100_000, null], [1_000_000, 1_000_000, null], [31_400_000, 32_100_000, null]]);
  near(row(rows, 'tonne').values[0], 157);
  assert.deepEqual([row(rows, 'worth').unit, row(rows, 'tonne').unit, row(rows, 'tonne').words], ['$M', '$', 'Worth a ROM tonne washed']);
  assert.deepEqual([figure('$M', 31_400_000), figure('$M', 1_088e6), figure('$', 157), apart('$M', 32_100_000, 31_400_000), apart('$', 160.5, 157), apart('$M', 31_420_000, 31_400_000)], ['31.4', '1,088', '157.00', '+0.7', '+3.50', 'same']);
  assert.equal(row(compareRows([BASE, FAST], 0), 'worth'), undefined, 'with no prices there are no rows of money');

  const at = (price, moves = []) => [{ ...PRODUCTS[0], least: null, most: null, prices: [{ from: null, price, moves }] }, PRODUCTS[1]];
  assert.deepEqual(unlike(valued(BASE, {}, at(100)), valued(FAST, {}, at(100))), []);
  assert.deepEqual(unlike(valued(BASE, {}, at(100, [['Ash', 18, 1.5]])), valued(FAST, {}, at(100, [['ash', 18, 1.5]]))), []);
  assert.deepEqual(unlike(valued(BASE, {}, at(100)), valued(FAST, { wash_cost: 7.5, by_price: true }, at(120))), ["Two loaders' products are made by price, Base's by rank", 'Two loaders has other prices for Thermal', 'Washing costs Two loaders $7.50 a ROM tonne, Base $5']);
  assert.deepEqual(unlike(valued(BASE, {}, at(100)), FAST), ["Two loaders' products have no prices, so it has no worth to compare"]);
  assert.deepEqual(unlike(valued(BASE, {}, at(100)), valued(FAST, {}, [{ ...at(100)[0], least: 40_000 }, PRODUCTS[1]])), ['Two loaders has other limits on Thermal']);
});

test("each scenario's trucks, once any has them counted", () => {
  const fleet = (name, least, most, there, used) => ({ name, least, most, there, used });
  const ran = (c, end, trucks) => ({ ...c, trucks: { end, trucks } });
  const steady = ran(BASE, '2027-10-08 02:00', { limited: true, share: 'soonest', fleets: [fleet('Ultra', 19, 19, 80_000, 60_000)], waited: 120 });
  const grows = ran(FAST, '2027-11-23 10:39', { limited: true, share: 'evenly', fleets: [fleet('Ultra', 16, 20, 80_000, 72_000)], waited: 2_223.4 });
  const free = ran({ ...FAST, id: 'c', name: 'Free' }, '2027-10-07 20:00', { limited: false, share: 'soonest', fleets: [fleet('Ultra', 19, 19, 80_000, 60_000)], waited: 0 });
  const rows = compareRows([steady, grows, free], 0);
  const shown = (key) => { const r = row(rows, key); return r.values.map((v, k) => r.said?.[k] ?? figure(r.unit, v)); };
  assert.deepEqual(rows.slice(-5).map((r) => r.words), ['Finishes', 'Trucks', 'Truck hours used', 'Share of its truck hours used', 'Diggers waited for trucks']);
  assert.deepEqual(['finish', 'trucks', 'truck-hours', 'truck-use', 'truck-wait'].map(shown), [['8 Oct 2027', '23 Nov 2027', '7 Oct 2027'], ['19', '16 to 20', 'no limit'], ['60,000', '72,000', '60,000'], ['75.0', '90.0', '–'], ['120', '2,223', '0']]);
  const [first, second, third] = row(rows, 'finish').values;
  assert.deepEqual([apart('day', second, first), apart('day', third, first), apart('day', first, first)], ['46 days later', 'less than a day sooner', 'same']);
  assert.deepEqual(unlike(steady, grows), ['Two loaders shares its trucks evenly, Base sends them to the waste needed soonest']);
  assert.deepEqual(unlike(steady, free), [], 'no limit is said in its row');

  // Several fleets have a row each, by name; one with none counted is said, and none at all has no rows.
  const two = ran(FAST, '2027-11-23 10:39', { limited: true, share: 'soonest', fleets: [fleet('ultra', 12, 12, 1, 1), fleet('Small', 6, 6, 1, 1)], waited: 0 });
  const by = compareRows([steady, two], 0);
  assert.deepEqual([row(by, 'trucks:Ultra').values, row(by, 'trucks:Small').values], [[19, 12], [null, 6]]);
  assert.deepEqual(unlike(steady, ran(FAST, '2027-11-23 10:39', null)), ["Two loaders' run has no trucks counted, so it has none to compare"]);
  assert.ok(!compareRows([ran(BASE, '2027-10-08 02:00', null), FAST], 0).some((r) => r.key === 'finish'));
});

test("what isn't the digging's is said", () => {
  assert.deepEqual(unlike(BASE, FAST), []);
  const ideal = { ...FAST, view: { ...FAST.view, planned: false, rated: false, state: { ...FAST.view.state, by: 'quarter' }, periods: FAST.view.periods.map((p) => ({ ...p, run: null, campaigns: [] })) } };
  assert.deepEqual(unlike(BASE, ideal), ['Two loaders is the most its coal allows, Base by its plant hours', 'Two loaders is blended by quarter, Base by month']);
  const [thermal, coking] = PRODUCTS;
  const sold = (products) => ({ ...FAST, view: { ...FAST.view, products } });
  assert.deepEqual(unlike(BASE, sold([{ ...thermal, rank: 1 }, { ...coking, rank: 2, specs: [spec('ash', 9.5)] }])), ['Two loaders has other limits on Coking', 'Two loaders ranks its products otherwise']);
  assert.deepEqual(unlike(BASE, sold([thermal, { ...coking, name: 'PCI' }])), ["Two loaders doesn't make Coking", "Base doesn't make PCI"]);
  assert.deepEqual(productsIn([BASE, sold([thermal, { ...coking, name: 'PCI' }])], 1), ['Thermal', 'PCI', 'Coking']);
  assert.deepEqual(row(compareRows([BASE, sold([thermal, { ...coking, name: 'PCI' }])], 0), 'product:Coking').values, [100_000, null], "not one of its products isn't nought");
  // With no plant hours in either there's nothing said of them.
  assert.equal(row(compareRows([ideal], 0), 'hours'), undefined);
});

test('a product by period on the same dates, blank before one starts and after it ends', () => {
  const later = { ...FAST.view, periods: FAST.view.periods.slice(1) };
  assert.deepEqual(byPeriod(BASE.view, later, 'coking'), { labels: ['Nov 2027', 'Dec 2027', 'Jan 2028'], base: [40_000, 50_000, 10_000], other: [null, 47_000, null] });
  assert.equal(byPeriod(BASE.view, { ...later, state: { ...later.state, by: 'year' } }, 'Coking'), null);
  assert.equal(byPeriod(BASE.view, later, 'PCI'), null);
});

test("by a day inside a period isn't guessed at", () => {
  const year = { ...FAST, view: { ...FAST.view, periods: [{ ...FAST.view.periods[0], label: 'FY28', from: '2027-07-01', to: '2028-06-30' }] } };
  assert.deepEqual(row(compareRows([BASE, year], 0), 'early').values, [90_000, null]);
});

test("on its table's plant each product has its perfect cut and its plant's best under it", () => {
  const on = (c, planned) => ({ ...c, view: { ...c.view, planned, rated: planned, plant: { name: 'Plant', densities: [1.4], waiting: [], sold: [], used: true, washes: [] }, periods: c.view.periods.map((p) => ({ ...p, made: p.made.map((m) => ({ ...m, tonnes: 60_000, plan: planned ? m.plan : null, plant: { tonnes: 55_000, qualities: [], densest: 1.4, why: '', specs: [] } })), coal: p.coal.map((x) => ({ ...x, plant: { into: [55_000, 55_000], rejects: 0, not_placed: 0, water: 0, washed: [] } })) })) } });
  const rows = compareRows([on(BASE, true), FAST, on({ ...BASE, id: 'c', name: 'No rules' }, false)], 0);
  // Three months of Base. FAST isn't on one; the third has nothing planned, so its own row is the plant's best.
  assert.deepEqual(row(rows, 'ideal:Coking').values, [180_000, null, 180_000]);
  assert.deepEqual(row(rows, 'plant:Coking').values, [165_000, null, 165_000]);
  // None planned: the plant's best is each one's own row, so it isn't there twice.
  const best = compareRows([on(BASE, false), on(FAST, false)], 0);
  assert.deepEqual([row(best, 'plant:Coking'), row(best, 'ideal:Coking').values], [undefined, [180_000, 120_000]]);
  assert.deepEqual(row(rows, 'product:Coking').values, [100_000, 102_000, 165_000]);
  assert.deepEqual([row(rows, 'ideal:Coking').words, row(rows, 'plant:Coking').words], ['Perfect cut', "Plant's best"]);
  assert.ok(!compareRows([BASE, FAST], 0).some((r) => r.under));
  assert.ok(unlike(BASE, on(FAST, true)).includes("Two loaders's coal is washed on Plant's yields, Base's cut perfectly"));
});
