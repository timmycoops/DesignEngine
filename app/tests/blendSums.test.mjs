// What the Blend page works out from a blend read back (decision 0135, CB2): the whole run from its periods, its words,
// the Products and Washability tables as rows, and when a scenario blends by itself. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { answersOf, answerWords, coalAt, densitiesRunOut, leadView, madeAt, pastAsh, pickDensity, plantLeftOut, plantWords, washedAt } from '../src/panels/blendSums.ts';
import { blendLead, addDensity, addProduct, addSpec, blendNext, bypassTicks, bypassWords, campaignsOf, changeCell, costWords, csvOf, curvesOf, cutWords, densityRuns, groupsWashed, notWashed, notWashedWords, periodRows, plannedWords, plantOf, productsOf, qualityIn, qualityRange, qualityText, qualityWords, rawCheck, setCell, setDensity, setOnProduct, setPlant, sinceWords, sourcesOf, specCell, sumOf, togetherOf, unfinished, withPair, worthWords, washWith, when, whyWords } from '../src/panels/blendSums.ts';
import { tabMark, tabOfPart } from '../src/workspace/scheduleSide.ts';
import { dayWords, kt, periodWords } from '../src/panels/format.ts';

const near = (got, want, within = 1e-9) => assert.ok(Math.abs(got - want) <= within, `${got} is not ${want}`);
const made = (tonnes, ash, spec, more = {}) => ({ tonnes, qualities: [ash], densest: 1.4, cut_costs: 0, why: '', specs: [spec], ...more });
const coal = (source, tonnes, raw, into, rejects, more = {}) => ({ source, tonnes, stone: 0, on_default: 0, raw: [raw], reserves: [null], into: [into], rejects, not_placed: 0, clean: null, no_yield: 0, ...more });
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
  assert.equal(worthWords({ worth: 38_906, held: 1 }, 2, 'month', true), 'In 1 of 2 months. 0.1 easier adds about $3.9 k.');
  assert.equal(cutWords(VIEW.products[0], { ...s.made[0], cutCosts: 2_400_000 }, 1, 'month', true), 'With no limit the coal makes $2.4 M more. Read as 1.6: the washability has no cut at 1.7.');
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
  // Two boxes of one cell typed before the page shows the first: the second adds to what's written, not to what was shown.
  const shown = { columns: [{ name: 'process' }, { name: 'stone qualities' }], rows: [['Dig', '']] };
  const typed = (rows, q, v) => changeCell({ ...shown, rows }, 0, 'stone qualities', (now) => withPair(now, q, v));
  assert.deepEqual(typed(typed(shown.rows, 'ash', '78'), 'sulphur', '0.1'), [['Dig', 'ash: 78; sulphur: 0.1']]);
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

// Two days of January with 36 kt of U and 12 of L, and February's 28 with 20 kt of U and L together: a day of January is
// 24 kt, so L is under one. The plant is at 1.45, then 1.6 for February's second.
const lot = (product, tonnes, ash) => ({ product, tonnes, qualities: [ash] });
const ran = (group, density, from, to, starts, days, fed, lots, second_density = null) => ({ group, density, second_density, from, to, starts, days, fed, lots });
const plan = (at_densities, tonnes, ash, why = '') => ({ plan: { at_densities, tonnes, qualities: [ash], why, specs: [{ came_to: ash, worth: null, unmet: false }] } });
const washed = (group, into, rejects, not_placed) => ({ plan: { group, into: [into], rejects, not_placed } });
const PLANNED = {
  ...VIEW,
  planned: true,
  periods: [
    { label: '2027-01', from: '2027-01-30', to: '2027-01-31', made: [made(30_000, 10, { came_to: 10, worth: 5_000, unmet: false }, plan(28_000, 20_000, 8))], coal: [coal('U', 36_000, 20, 24_000, 12_000, washed('U', 20_000, 16_000, 0)), coal('L', 12_000, 26, 6_000, 6_000, washed('L', 0, 0, 12_000))], campaigns: [ran('U', 1.45, '2027-01-30 00:00', '2027-01-31 12:00', 0, 1.5, 36_000, [lot('Coking', 20_000, 8)])] },
    { label: '2027-02', from: '2027-02-01', to: '2027-02-28', made: [made(10_000, 8, { came_to: 8, worth: 0, unmet: false }, plan(10_000, 10_000, 9.5, 'held back by ash at most 10'))], coal: [coal('U', 20_000, 23, 10_000, 10_000, washed('U + L', 10_000, 10_000, 0))], campaigns: [ran('U + L', 1.45, '2027-02-01 00:00', '2027-02-15 00:00', 0, 14, 10_000, [lot('Coking', 6_000, 9)]), ran('U + L', 1.45, '2027-02-15 00:00', '2027-02-28 24:00', 14, 14, 10_000, [lot('Coking', 4_000, 10.25)], 1.6)] },
  ],
};

test('the plan is added up beside the ideal, its changes the later period\'s', () => {
  const s = sumOf(PLANNED, null);
  assert.deepEqual(s.plan, { inProducts: 30_000, rejects: 26_000, notPlaced: 12_000, campaigns: 3, changes: 1 });
  near(s.total, s.plan.inProducts + s.plan.rejects + s.plan.notPlaced);
  // (20 x 8 + 10 x 9.5) / 30 = 8.5; the second lot of the sinks washed again is none here, so its first is cut at 1.45.
  const p = s.made[0].plan;
  near(p.qualities[0], 8.5);
  near(p.specs[0].came_to, 8.5);
  assert.deepEqual([p.atDensities, p.tonnes, p.densest, p.why], [38_000, 30_000, 1.45, '']);
  assert.deepEqual([sumOf(PLANNED, 0).plan.changes, sumOf(PLANNED, 1).plan.changes], [0, 1]);
  assert.equal(whyWords(PLANNED, sumOf(PLANNED, 1).made[0].plan.why), 'Held back by ash at most 10.');
  assert.equal(whyWords({ qualities: [{ name: 'csn' }] }, 'held back by csn at least 6'), 'Held back by CSN at least 6.');
  assert.deepEqual([sumOf(VIEW, null).plan, sumOf(VIEW, null).made[0].plan], [null, null]);
});

test('campaigns in order, the stretches at one density, and the groups washed', () => {
  assert.deepEqual(campaignsOf(PLANNED, 1).map((c) => [c.group, c.period, c.changed]), [['U + L', 1, false], ['U + L', 1, true]]);
  const runs = densityRuns(campaignsOf(PLANNED, null));
  assert.deepEqual(runs.map((r) => [r.set, dayWords(r.from), dayWords(r.to, false)]), [['1.45', '30 Jan 2027', '15 Feb'], ['1.45 then 1.6', '15 Feb 2027', '1 Mar']]);
  assert.deepEqual(groupsWashed(PLANNED), ['U', 'U + L']);
  assert.equal(when('2027-01-31 12:00') - when('2027-01-30'), 1.5 * 86_400_000);
});

test('a group under the shortest campaign is said, by the days the coal was washed over', () => {
  assert.deepEqual(notWashed(PLANNED, null, 1), [{ group: 'L', periods: 1, tonnes: 12_000 }]);
  // Half a day of January is 12 kt, which L has: what's left then isn't for want of coal.
  assert.deepEqual(notWashed(PLANNED, null, 0.5), []);
  assert.deepEqual([notWashed(PLANNED, 1, 1), notWashed(VIEW, null, 1)], [[], []]);
  assert.equal(notWashedWords(notWashed(PLANNED, null, 1), 'month', false), 'L in 1 month, 12 kt');
  assert.equal(notWashedWords(notWashed(PLANNED, 0, 1), 'month', true), 'L, 12 kt');
});

test('what the densities and the rules cost, and the plan against the ideal', () => {
  assert.deepEqual([costWords('The densities', 40_000, 38_000), costWords('The campaign rules', 38_000, 38_400), costWords('The densities', 1_000, 9_000)], ['The densities cost 2 kt', 'The campaign rules cost nothing', 'The densities add 8 kt']);
  assert.deepEqual([plannedWords(30_000, 40_000), plannedWords(120, 40_000), plannedWords(9_000, 4_000)], ['planned, 75 % of the ideal', 'none planned', 'planned']);
});

test('the CSV has the plan after the ideal', () => {
  const [head, january] = periodRows(PLANNED);
  assert.equal(head.length, january.length);
  assert.deepEqual(head.slice(6), ["Coking at the plant's densities, t", 'Coking planned, t', 'Coking planned ash', 'Planned rejects, t', 'Not washed or placed, t', 'Campaigns', 'Density changes']);
  assert.deepEqual(january.slice(6), [28_000, 20_000, 8, 16_000, 12_000, 1, 0]);
  assert.equal(periodRows(VIEW)[0].length, 6);
});

const PLANT = { columns: ['density', 'shortest campaign', 'most changes', 'products a wash', 'note'].map((name) => ({ name })), rows: [['1.45', '1', '4', '1', 'site']] };

// With no feed rate, no calendar and no moistures.
const NO_RATE = { cost: '', rate: '', calendar: '', rom: '', product: '', rejects: '' };

test('the plant is its densities, lightest first, with its rules on the first', () => {
  assert.deepEqual(plantOf(PLANT), { densities: ['1.45'], shortest: '1', changes: '4', two: false, ...NO_RATE });
  const three = { ...PLANT, rows: addDensity({ ...PLANT, rows: addDensity(PLANT, '1.6') }, '1.35') };
  assert.deepEqual(three.rows, [['1.35', '1', '4', '1', ''], ['1.45', '', '', '', 'site'], ['1.6', '', '', '', '']]);
  const two = { ...PLANT, rows: setPlant(three, { two: true, changes: '' }) };
  assert.deepEqual(plantOf(two), { densities: ['1.35', '1.45', '1.6'], shortest: '1', changes: '', two: true, ...NO_RATE });
  // One taken out, its rules kept; down to one, a wash makes one product; the last stays.
  const less = { ...PLANT, rows: setDensity(two, 0, '') };
  assert.deepEqual(less.rows[0], ['1.45', '1', '', '2', 'site']);
  const one = { ...PLANT, rows: setDensity(less, 1, '') };
  assert.deepEqual(plantOf(one), { densities: ['1.45'], shortest: '1', changes: '', two: false, ...NO_RATE });
  assert.deepEqual(setDensity(one, 0, ''), one.rows);
  assert.deepEqual(plantOf({ ...PLANT, rows: setDensity(one, 0, '1.5') }).densities, ['1.5']);
  // Its rules on a row of their own are read, and move to the first density's.
  assert.deepEqual(setPlant({ ...PLANT, rows: [['', '3', '', '', ''], ['1.45', '', '2', '', '']] }, { shortest: '7' }), [['1.45', '7', '2', '1', '']]);
});

test('seams are washed together by name', () => {
  const seams = ['Rider', 'Upper', 'Middle', 'Lower'];
  const a = washWith('', 'Upper', 'Rider', seams);
  assert.equal(a, 'Rider + Upper');
  const b = washWith(a, 'Lower', 'Middle', seams);
  assert.equal(b, 'Rider + Upper; Middle + Lower');
  assert.deepEqual(togetherOf(b), [['Rider', 'Upper'], ['Middle', 'Lower']]);
  // Moved to another's group, the one left behind is on its own; taken out, all are.
  assert.equal(washWith(b, 'upper', 'Lower', seams), 'upper + Middle + Lower');
  assert.equal(washWith(a, 'Rider', null, seams), '');
  assert.equal(washWith('Seam', 'Rider', 'Upper', seams), 'Rider + Upper', 'a level gives way to names');
  assert.deepEqual(togetherOf('Pit, Seam'), []);
  const view = { periods: [{ coal: ['Rider (Coal dig, may bypass)', 'Rider (Coal dig)', 'Upper (south)'].map((source) => ({ source })) }] };
  assert.deepEqual(sourcesOf(view, 'Coal dig'), ['Rider', 'Upper (south)']);
});

// On a table's own plant: U washed at 1.40 and 1.60, L with no yield. January 60 kt dug, 10 of it L's.
const at = (tonnes, ash, worth) => ({ tonnes, qualities: [ash], densest: 1.6, why: 'held back by ash at most 10', specs: [{ came_to: ash, worth, unmet: false }] });
const ON = {
  ...VIEW,
  planned: false,
  rated: false,
  plant: { name: 'Plant', densities: [1.4, 1.5, 1.6], waiting: [], sold: [10], used: true, washes: ['1.40', '1.60'] },
  periods: [
    { label: '2027-01', made: [made(30_000, 10, { came_to: 10, worth: 5_000, unmet: false }, { plant: at(27_000, 10, 4_000) })], coal: [coal('U', 50_000, 20, 30_000, 20_000, { plant: { into: [27_000], rejects: 23_000, not_placed: 0, water: 0, washed: [20_000, 30_000] } }), coal('L', 10_000, 26, 0, 0, { not_placed: 10_000, no_yield: 10_000, plant: { into: [0], rejects: 0, not_placed: 10_000, water: 0, washed: [0, 0] } })] },
    { label: '2027-02', made: [made(10_000, 8, { came_to: 8, worth: 0, unmet: false }, { plant: at(9_000, 8, 0) })], coal: [coal('U', 20_000, 23, 10_000, 10_000, { plant: { into: [9_000], rejects: 11_000, not_placed: 0, water: 0, washed: [20_000, 0] } })] },
  ],
};

test("the plant's best is added up beside the perfect cut", () => {
  assert.deepEqual([answersOf(VIEW), answersOf(ON), answersOf({ ...ON, planned: true })], [['ideal'], ['ideal', 'plant'], ['ideal', 'plant', 'plan']]);
  assert.deepEqual([answerWords(VIEW).ideal, answerWords(ON).ideal, answerWords(ON).plant], ['Ideal', 'Perfect cut', "Plant's best"]);
  const s = sumOf(ON, null);
  assert.deepEqual([s.total, s.inProducts, s.noYield], [80_000, 40_000, 10_000]);
  assert.deepEqual(s.plant, { inProducts: 36_000, rejects: 34_000, notPlaced: 10_000, water: 0, washed: [40_000, 30_000] });
  near(s.total, s.plant.inProducts + s.plant.rejects + s.plant.notPlaced);
  // (27 x 10 + 9 x 8) / 36 = 9.5.
  const m = madeAt(s.made[0], 'plant');
  near(m.qualities[0], 9.5);
  assert.deepEqual([m.tonnes, m.densest, m.specs[0].worth, m.specs[0].held], [36_000, 1.6, 4_000, 1]);
  assert.deepEqual([coalAt(s.coal[0], 'plant').rejects, coalAt(s.coal[0], 'ideal').rejects], [34_000, 30_000]);
  assert.equal(sumOf(VIEW, null).plant, null);
  assert.equal(plantWords(36_000, 40_000), "at the plant's best, 90 % of the perfect cut");
  assert.equal(plantWords(41_000, 40_000), "at the plant's best");
  assert.equal(plantWords(0, 40_000), "none at the plant's densities");
});

test('the densities it washes at are shares of all the coal, what is not washed with them', () => {
  assert.deepEqual(washedAt(ON, sumOf(ON, null)).map((r) => [r.words, r.tonnes, r.share, r.washed]), [['1.40', 40_000, 50, true], ['1.60', 30_000, 37.5, true], ['Not washed', 10_000, 12.5, false]]);
  assert.deepEqual(washedAt(VIEW, sumOf(VIEW, null)), []);
});

test('coal with no yield is not short of a campaign', () => {
  const plan = (into, not_placed) => ({ group: 'U', into: [into], rejects: 0, not_placed, start: 0, end: 0 });
  const planned = { ...ON, planned: true, periods: [{ ...ON.periods[0], campaigns: [], coal: [{ ...ON.periods[0].coal[0], plan: plan(50_000, 0) }, { ...ON.periods[0].coal[1], plan: { ...plan(0, 10_000), group: 'L' } }] }] };
  assert.deepEqual(notWashed(planned), []);
});

test("where nothing is planned the plant's best stands in for the ideal", () => {
  const v = leadView(ON);
  assert.deepEqual(answersOf(v), ['ideal']);
  const s = sumOf(v, null);
  assert.deepEqual([s.inProducts, s.rejects, s.notPlaced], [36_000, 34_000, 10_000]);
  assert.equal(leadView(VIEW), VIEW);
  const planned = { ...ON, planned: true };
  assert.equal(leadView(planned), planned);
});

test('a limit on what the plant does not give leaves it out, and says so', () => {
  const spec = (quality, most) => ({ quality, least: null, most });
  assert.equal(pastAsh([{ name: 'Coking', specs: [spec('Ash', 9), spec('csn', null), spec('sulphur', '')] }]), null);
  const products = [{ name: 'Coking', specs: [spec('ash', 9), spec('sulphur', 0.5)] }];
  assert.deepEqual(pastAsh(products), { product: 'Coking', quality: 'sulphur' });
  assert.equal(plantLeftOut(ON), null);
  assert.equal(plantLeftOut({ ...ON, products, plant: { ...ON.plant, used: false } }), "Plant isn't used: Coking has a limit on sulphur, and it gives a yield and an ash alone. This is blended by perfect cuts.");
});

test('a plant with nothing denser to go to says so', () => {
  const p = ON.products[0];
  const b = { tonnes: 9_000, qualities: [8], densest: 1.6, specs: [{ came_to: 8, worth: 0, held: 0 }], why: '' };
  assert.equal(densitiesRunOut(p, b, [1.4, 1.6]), 'No limit holds it back: 1.60 is the densest the plant may be set to here. A denser one may make more.');
  const quiet = [[p, { ...b, specs: [{ came_to: 10, worth: 5, held: 1 }] }, [1.4, 1.6]], [p, b, [1.4, 1.6, 1.7]], [{ ...p, highest_cut: 1.6 }, b, [1.4, 1.6]], [p, { ...b, tonnes: 0, densest: null }, [1.4, 1.6]], [p, b, []]];
  assert.deepEqual(quiet.map((x) => densitiesRunOut(...x)), ['', '', '', '', '']);
});

test('densities are picked from those the plant was worked at, the last one kept', () => {
  const columns = ['density', 'shortest campaign', 'most changes', 'products a wash', 'feed rate', 'calendar', 'rom moisture', 'product moisture', 'reject moisture', 'note'];
  const t = (rows) => ({ columns: columns.map((name) => ({ name })), rows });
  const worked = [1.4, 1.5, 1.6];
  const first = ['1.4', '1', '4', '1', '800', '', '9', '10', '20', ''];
  const two = pickDensity(t([first]), worked, 1.6, true);
  assert.deepEqual(two.map((r) => r[0]), ['1.4', '1.6']);
  assert.deepEqual(two[0].slice(1), first.slice(1));
  // The first taken off: its rules go on the row that's first now.
  const left = pickDensity(t(two), worked, 1.4, false);
  assert.deepEqual([left.length, ...left[0].slice(0, 5)], [1, '1.6', '1', '4', '1', '800']);
  assert.deepEqual(pickDensity(t(left), worked, 1.6, false), left);
  // One it wasn't worked at goes with the first tick.
  assert.deepEqual(pickDensity(t([['1.45', ...first.slice(1)]]), worked, 1.5, true).map((r) => r.slice(0, 5)), [['1.5', '1', '4', '1', '800']]);
});

test("the CSV has the plant's best after the perfect cut", () => {
  const rows = periodRows(ON);
  const cell = (row, name) => row[rows[0].indexOf(name)];
  assert.ok(rows.every((r) => r.length === rows[0].length));
  assert.deepEqual(["Coking, t", "Coking at the plant's best, t", "Rejects at the plant's best, t", 'No plant yield, t'].map((n) => cell(rows[1], n)), [30_000, 27_000, 23_000, 10_000]);
  assert.ok(!periodRows(VIEW)[0].some((h) => /plant/.test(h)));
});

// Decision 0149: the sentence the Blend page opens with.
test('the page opens with what its coal makes and the limit worth easing the most', () => {
  const words = (v) => blendLead(v).map((s) => s.words).join('');
  // 80 kt of coal, 40 of it product; ash holds in January alone, 5,000 t a unit of ash, so 0.1 easier is 500 t.
  assert.equal(words(VIEW), '80 kt of coal makes 40 kt of product, 50 %. Ash holds Coking back in 1 of 2 months: 0.1 easier adds under 1 kt.');
  const every = (worth) => ({ ...VIEW, periods: VIEW.periods.map((p) => ({ ...p, made: p.made.map((m) => ({ ...m, specs: [{ ...m.specs[0], worth }] })) })) });
  assert.match(words(every(50_000)), / Ash holds Coking back in both months: 0\.1 easier adds about 10 kt\.$/);
  assert.match(words({ ...every(50_000), by_price: true }), / 0\.1 easier adds about \$10 k\.$/);
  assert.equal(words(every(0)), '80 kt of coal makes 40 kt of product, 50 %.', 'nothing holds it back: nothing said');
  const one = { ...every(50_000), periods: every(50_000).periods.slice(0, 1) };
  assert.match(words(one), / Ash holds Coking back: 0\.1 easier/);
  // A product with none made isn't held back by easing: what it says is why none was made.
  const none = { ...one, periods: one.periods.map((p) => ({ ...p, made: p.made.map((m) => ({ ...m, tonnes: 0 })) })) };
  assert.equal(words(none), '60 kt of coal makes 0 t of product, 0 %.');
});

test("with a plant it says which answer it is, and what's held back by the answer that knows", () => {
  const words = (v) => blendLead(v).map((s) => s.words).join('');
  const best = (m) => ({ tonnes: m.tonnes / 2, value: 0, qualities: m.qualities, densest: 1.45, why: '', specs: [{ came_to: 10, worth: 20_000, unmet: false }] });
  const washed = { into: [1], rejects: 0, not_placed: 0, water: 0, washed: [0] };
  const used = { ...VIEW, plant: { name: 'CHPP', used: true, washes: ['1.45'], densities: [1.45] }, periods: VIEW.periods.map((p) => ({ ...p, campaigns: [], made: p.made.map((m) => ({ ...m, plant: best(m) })), coal: p.coal.map((c) => ({ ...c, plant: washed })) })) };
  assert.equal(words(used), "80 kt of coal makes 20 kt of product at the plant's best, 25 %. Ash holds Coking back in both months: 0.1 easier adds about 4 kt.");
  const plan = (m) => ({ at_densities: 0, tonnes: m.tonnes / 4, value: 0, qualities: m.qualities, specs: [{ came_to: 9 }], why: '' });
  const planned = { ...used, planned: true, periods: used.periods.map((p) => ({ ...p, made: p.made.map((m) => ({ ...m, plan: plan(m) })) })) };
  assert.equal(words(planned), "80 kt of coal makes 10 kt of product in the plan, 13 %. At the plant's best, ash holds Coking back in both months: 0.1 easier adds about 4 kt.");
  assert.match(words({ ...planned, plant: undefined }), / In the ideal, ash holds Coking back in 1 of 2 months/);
});
