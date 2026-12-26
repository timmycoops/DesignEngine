// What the Blend page works out from a blend read back (decision 0135, CB2): the whole run from its periods, its words,
// the Products and Washability tables as rows, and when a scenario blends by itself. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addProduct, addSpec, blendNext, bypassTicks, bypassWords, csvOf, curvesOf, cutWords, kt, periodRows, periodWords, productsOf, qualityIn, qualityRange, qualityText, qualityWords, rawCheck, setCell, setOnProduct, sinceWords, specCell, sumOf, unfinished, withPair, worthWords } from '../src/panels/blendSums.ts';
import { tabMark, tabOfPart } from '../src/workspace/scheduleSide.ts';

const near = (got, want, within = 1e-9) => assert.ok(Math.abs(got - want) <= within, `${got} is not ${want}`);
const made = (tonnes, ash, spec, more = {}) => ({ tonnes, qualities: [ash], densest: 1.4, cut_costs: 0, why: '', specs: [spec], ...more });
const coal = (source, tonnes, raw, into, rejects, more = {}) => ({ source, tonnes, stone: 0, on_default: 0, raw: [raw], reserves: [null], into: [into], rejects, not_placed: 0, clean: null, ...more });
const VIEW = {
  state: { blended: true, by: 'month', changed: null, mode: '' },
  qualities: [{ name: 'ash', approximate: false }],
  products: [{ name: 'Coking', rank: 1, highest_cut: 1.7, cut_read_as: 1.6, specs: [{ quality: 'ash', least: null, most: 10 }] }],
  periods: [
    { label: '2027-01', made: [made(30_000, 10, { came_to: 10, worth: 5_000, unmet: false }, { cut_costs: 2_000 })], coal: [coal('U', 40_000, 20, 24_000, 16_000), coal('L', 20_000, 26, 6_000, 14_000)] },
    { label: '2027-02', made: [made(10_000, 8, { came_to: 8, worth: 0, unmet: false }, { densest: 1.6 })], coal: [coal('U', 20_000, 23, 10_000, 9_000, { not_placed: 1_000 })] },
  ],
};

test('the whole run is its periods added up, qualities by tonnes', () => {
  const s = sumOf(VIEW, null);
  assert.deepEqual([s.periods, s.total, s.inProducts, s.rejects, s.notPlaced], [2, 80_000, 40_000, 39_000, 1_000]);
  near(s.total, s.inProducts + s.rejects + s.notPlaced);
  // (30 x 10 + 10 x 8) / 40 = 9.5; U's raw ash (40 x 20 + 20 x 23) / 60 = 21.
  near(s.made[0].qualities[0], 9.5);
  near(s.coal.find((c) => c.source === 'U').raw[0], 21);
  assert.deepEqual([s.made[0].densest, s.made[0].cutCosts, s.made[0].cutHeld, s.made[0].specs[0].held, s.made[0].specs[0].worth], [1.6, 2_000, 1, 1, 5_000]);
  const one = sumOf(VIEW, 1);
  assert.deepEqual([one.periods, one.total, one.made[0].tonnes, one.made[0].specs[0].held], [1, 20_000, 10_000, 0]);
});

test('a period where nothing was made has no quality, and one with coal past every cut has no densest', () => {
  const none = { ...VIEW, periods: [{ ...VIEW.periods[0], made: [made(0, null, { came_to: null, worth: null, unmet: true })] }, VIEW.periods[1]] };
  const s = sumOf(none, null);
  near(s.made[0].qualities[0], 8);
  assert.equal(s.made[0].specs[0].unmet, 1);
  assert.equal(sumOf(none, 0).made[0].qualities[0], null);
  const past = { ...VIEW, periods: [{ ...VIEW.periods[0], made: [made(30_000, 10, VIEW.periods[0].made[0].specs[0], { densest: null })] }, VIEW.periods[1]] };
  assert.equal(sumOf(past, null).made[0].densest, null);
});

test('its words: periods, tonnes, qualities, what easing a spec or a cut is worth', () => {
  assert.deepEqual(['2027-01', '2027 Q3', '2027', '14 Jan 2027'].map(periodWords), ['Jan 2027', 'Q3 2027', '2027', '14 Jan 2027']);
  assert.deepEqual([850, 5_400, 41_920, 1_234_000].map(kt), ['850 t', '5.4 kt', '42 kt', '1,234 kt']);
  assert.deepEqual([qualityText('ash', 9.5), qualityText('CSN', 5.53), qualityText('ash', null), qualityText('CV', 6412.4)], ['9.50', '5.5', '–', '6412']);
  assert.deepEqual(['ash', 'csn', 'total sulphur'].map(qualityWords), ['Ash', 'CSN', 'Total sulphur']);
  const s = sumOf(VIEW, null);
  assert.equal(worthWords(s.made[0].specs[0], 2, 'month'), 'In 1 of 2 months. 0.1 easier adds under 1 kt.');
  assert.equal(worthWords({ worth: 50_000, held: 1 }, 1, 'quarter'), '0.1 easier adds about 5 kt.');
  assert.equal(cutWords(VIEW.products[0], s.made[0], 2, 'month'), 'In 1 of 2 months. With no limit it makes 2 kt more. Read as 1.6: the washability has no cut at 1.7.');
  assert.equal(cutWords({ highest_cut: 1.2, cut_read_as: null }, { ...s.made[0], cutHeld: 0 }, 2, 'month'), 'Under every cut in the washability, so nothing washes into it.');
  assert.equal(cutWords({ highest_cut: null, cut_read_as: null }, s.made[0], 2, 'month'), '');
  assert.deepEqual([sinceWords(42_000, 40_000), sinceWords(39_000, 40_000), sinceWords(40_200, 40_000), sinceWords(1, null)], ['up 2 kt since opened', 'down 1 kt since opened', '', '']);
});

test('raw ash by the curves is held to the reserves own within a point', () => {
  const c = (raw, own) => [coal('U', 10, raw, 0, 10, { reserves: [own] })];
  assert.equal(rawCheck(c(24, 24.9), 0).ok, true);
  assert.equal(rawCheck(c(24, 25.1), 0).ok, false);
  assert.equal(rawCheck(c(0.6, 0.5), 0).ok, false, 'a tenth of a small one');
  assert.equal(rawCheck(c(24, null), 0), null);
});

const PRODUCTS = {
  columns: ['product', 'rank', 'quality', 'at least', 'at most', 'efficiency', 'highest cut', 'note'].map((name) => ({ name })),
  rows: [['Coking', '1', 'ash', '', '10', '96', '', ''], ['Coking', '', 'CSN', '5', '', '', '1.6', ''], ['Thermal', '2', 'ash', '', '16', '', '', '']],
};

test('products are read a product at a time, and what is said once is written on all of its rows', () => {
  const [coking, thermal] = productsOf(PRODUCTS);
  assert.deepEqual([coking.rank, coking.efficiency, coking.highestCut, coking.rows, coking.specs.map((s) => s.quality)], ['1', '96', '1.6', [0, 1], ['ash', 'CSN']]);
  assert.equal(thermal.highestCut, '');
  // A cut changed is on both rows, so the two never differ.
  const cut = setOnProduct(PRODUCTS, 'coking', 'highest cut', '1.5');
  assert.deepEqual(cut.map((r) => r[6]), ['1.5', '1.5', '']);
  assert.deepEqual(specCell(productsOf(PRODUCTS), 'Coking', 'csn', 'least'), { row: 1, value: '5' });
  assert.equal(specCell(productsOf(PRODUCTS), 'Coking', 'sulphur', 'most'), null);
  assert.equal(setCell(PRODUCTS, 1, 'at least', '4')[1][3], '4');
  assert.deepEqual(addSpec(PRODUCTS, coking, 'sulphur')[2], ['Coking', '1', 'sulphur', '', '', '96', '1.6', '']);
  const more = addProduct(PRODUCTS, 'ash');
  assert.deepEqual([more.name, more.rows.length, more.rows[3].slice(0, 3)], ['Product 3', 4, ['Product 3', '3', 'ash']]);
});

test('a product half typed in says what it needs', () => {
  assert.equal(unfinished(productsOf(PRODUCTS)), null);
  assert.equal(unfinished(productsOf({ ...PRODUCTS, rows: addProduct(PRODUCTS, 'CSN').rows })), "Product 3's CSN has no limit yet");
});

test('a quality on its limit is drawn flat, not stretched', () => {
  const r = qualityRange([10.4999999, 10.5, null], [10.5]);
  assert.ok(r.max - r.min > 0.6 && r.min < 10.4 && r.max > 10.6, JSON.stringify(r));
  assert.deepEqual(qualityRange([], []), { min: 0, max: 1 });
  assert.equal(qualityRange([0, 0.1], []).min, 0);
  assert.deepEqual(['ash', 'csn', 'Total Sulphur'].map(qualityIn), ['ash', 'CSN', 'total Sulphur']);
});

test('a washability table is read a curve at a time, its floats cumulated', () => {
  const t = { columns: ['Seam', 'density', 'mass', 'ash'].map((name) => ({ name })), rows: [['U', '1.4', '60', '8'], ['', '1.6', '20', '20'], ['', '', '20', '60'], ['', '1.4', '50', '12'], ['', '', '49', '40']] };
  const [u, all] = curvesOf(t);
  assert.deepEqual([u.name, u.isDefault, u.rows.map((r) => r.band), u.sum, u.open], ['U', false, ['under 1.4', '1.4 to 1.6', 'over 1.6'], 100, false]);
  // (60 x 8 + 20 x 20) / 80 = 11; with the sinks 880 + 1200 over 100 = 20.8.
  near(u.rows[1].cumFirst, 11);
  near(u.rows[2].cumFirst, 20.8);
  assert.deepEqual([all.name, all.isDefault, all.sum, all.rows[0].row], ['Default', true, 99, 3]);
  assert.equal(curvesOf({ ...t, rows: t.rows.slice(0, 2) })[0].open, true, 'no sinks yet');
});

test('bypass and pairs go to and from the filters words', () => {
  const all = ['U', 'L', 'M'];
  assert.deepEqual([bypassWords('Seam', [], all), bypassWords('Seam', ['U', 'M'], all), bypassWords('Seam', all, all)], ['', 'Seam: U, M', 'yes']);
  assert.deepEqual([bypassTicks('seam: u, M', 'Seam', all), bypassTicks('yes', 'Seam', all), bypassTicks('no', 'Seam', all), bypassTicks('Strip: 1-4', 'Seam', all), bypassTicks('Seam: U; Strip: 1', 'Seam', all)], [['U', 'M'], all, [], null, null]);
  assert.equal(withPair('ash: 78; sulphur: 0.1', 'Ash', '80'), 'ash: 80; sulphur: 0.1');
  assert.equal(withPair('ash: 78', 'sulphur', '0.1'), 'ash: 78; sulphur: 0.1');
  assert.equal(withPair('ash: 78; sulphur: 0.1', 'ash', ''), 'sulphur: 0.1');
});

test('its CSV is a row a period with full numbers, a name with a comma quoted', () => {
  const v = { ...VIEW, products: [{ ...VIEW.products[0], name: 'Coking, hard' }] };
  assert.equal(csvOf(periodRows(v)).split('\n')[0], 'Period,"Coal fed, t","Coking, hard, t","Coking, hard ash","Rejects, t","Not placed, t"');
  assert.equal(csvOf(periodRows(v)).split('\n')[2], '2027-02,20000,10000,8,9000,1000');
});

test('a scenario blends by itself after the step that put it out of date, and never fights an undo', () => {
  const at = (mark, stale, key = 'k') => ({ mark, stale, key });
  const on = { onPage: true, refused: null, held: null };
  const off = { ...on, onPage: false };
  assert.equal(blendNext({ mark: 3, stale: false }, at(4, false), on), 'no');
  // A run or an edit just put it out of date: one undo with it, whichever page is open.
  assert.equal(blendNext({ mark: 3, stale: false }, at(4, true), off), 'joined');
  // Out of date as the project was opened: only once its page is.
  assert.equal(blendNext(null, at(3, true), off), 'no');
  assert.equal(blendNext(null, at(3, true), on), 'alone');
  // Out of date before some other edit: that edit isn't joined to it.
  assert.equal(blendNext({ mark: 3, stale: true }, at(4, true), off), 'no');
  // The blend undone: left as it is until something it reads changes.
  assert.equal(blendNext({ mark: 4, stale: false }, at(3, true), on), 'hold');
  assert.equal(blendNext({ mark: 3, stale: true }, at(3, true), { ...on, held: 'k' }), 'no');
  assert.equal(blendNext({ mark: 3, stale: true }, at(4, true, 'k2'), { ...on, held: 'k' }), 'alone');
  assert.equal(blendNext({ mark: 3, stale: true }, at(3, true), { ...on, refused: 'k' }), 'no');
  // Put right on another page: blended with the edit that did.
  assert.equal(blendNext({ mark: 3, stale: true }, at(4, true, 'k2'), { ...off, refused: 'k' }), 'joined');
});

test('the Blend tab says blended, old, off, refused, or nothing yet', () => {
  const blend = (state, more = {}) => ({ id: 's', given: true, refused: null, state: { blended: true, by: 'month', changed: null, mode: '', ...state }, ...more });
  const mark = (b, ran = true) => tabMark('blend', [], null, ran, b);
  assert.equal(tabOfPart('blend'), 'blend');
  assert.equal(mark(blend({})).words, '✓');
  assert.deepEqual([mark(blend({ changed: 'Base products has changed' })).words, mark(blend({ changed: 'Base products has changed' })).mark], ['old', 'note']);
  assert.equal(mark(blend({ mode: 'off' })).words, 'off');
  assert.equal(mark(blend({}, { refused: 'no curve for M' })).mark, 'fix');
  assert.deepEqual(mark(blend({}, { waiting: "Low ash's ash has no limit yet" })), { mark: 'note', words: 'old', tip: "Low ash's ash has no limit yet" });
  assert.equal(mark(blend({ blended: false })).words, '');
  assert.equal(mark(blend({}, { given: false })).words, '');
  assert.equal(mark(null).words, '');
});
