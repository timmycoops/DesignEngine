// Colouring solids (decision 0140), the parts with no screen. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import * as c from '../src/panels/colourSums.ts';

const ash = { from: 'field', table: 't', column: 'ROM\\Coal\\ash' };
const digger = { from: 'run', schedule: 's', what: 'digger' };
const row = (key, colour = [1, 2, 3], more = {}) => ({ key, label: '', colour, solids: 1, bcm: 0, tonnes: null, hidden: false, ...more });
const view = (kind, rows, cuts = []) => ({ field: 'ash', unit: '%', kind, cuts, typed: false, dates: null, either: false, along: true, by_block: null, rows, rules: [0], chart: null });

test('everything is one line until coal and waste are set apart, and one again after', () => {
  assert.deepEqual(c.linesOf([]), [{ target: c.EVERYTHING, by: null }]);
  const one = c.withLine([], c.EVERYTHING, ash);
  assert.deepEqual(one, [{ by: ash }]);
  const two = c.withLine(c.setApart(one), { on: null, material: 'waste' }, digger);
  assert.deepEqual(two, [{ material: 'coal', by: ash }, { material: 'waste', by: digger }]);
  assert.deepEqual(c.linesOf(two).map((l) => l.by), [ash, digger]);
  assert.deepEqual(c.setTogether(two), [{ by: ash }], 'by what coal was');
  assert.deepEqual(c.withLine(one, c.EVERYTHING, null), [], 'by nothing is no line');
  assert.deepEqual(c.linesOf([{ material: 'coal', by: ash }]).map((l) => l.by), [ash, null], 'waste in its own colour still has its line');
});

test("a layer's line is its own, kept when it's set to the layer's colour", () => {
  const rules = c.withLine([{ by: ash }], { on: 'L1', material: null }, digger);
  assert.deepEqual(rules, [{ by: ash }, { on: 'L1', by: digger }]);
  assert.deepEqual(c.withLine(rules, { on: 'L1', material: null }, null), [{ by: ash }, { on: 'L1' }]);
  assert.deepEqual(c.withoutLine(rules, { on: 'L1', material: null }), [{ by: ash }]);
  assert.deepEqual(c.setApart(rules).at(-1), { on: 'L1', by: digger });
  assert.equal(c.onlyBy(rules), null);
  assert.equal(c.onlyBy([{ by: ash }]), ash);
});

test("a field read by the block is the same field, and only its own legend's lines change", () => {
  const rules = [{ material: 'coal', by: ash }, { material: 'waste', by: { ...ash, column: 'x' } }, { on: 'L', by: digger }];
  const block = c.byBlock(rules, [0, 2], true);
  assert.deepEqual(block, [{ material: 'coal', by: { ...ash, block: true } }, rules[1], rules[2]]);
  assert.deepEqual(c.byBlock(block, [0], false), rules);
  assert.ok(c.sameBy(block[0].by, ash) && !c.sameBy(ash, digger) && c.sameBy(null, undefined));
  assert.ok(c.sameBy({ from: 'solid', name: 'Seam' }, { from: 'solid', name: 'seam' }));
});

test('the strip ratio left is one thing to colour by whatever its date, and only its own lines take a date', () => {
  const left = { from: 'run', schedule: 's', what: 'ratio_left' };
  const at = c.atDate(left, '2027-03-31');
  assert.deepEqual(at, { ...left, date: '2027-03-31' });
  assert.deepEqual(c.atDate(at, ''), left, 'blank is before anything is dug');
  assert.equal(c.atDate(digger, '2027-03-31'), digger);
  assert.ok(c.sameBy(at, left));
  const rules = [{ material: 'coal', by: digger }, { material: 'waste', by: at }];
  assert.deepEqual([c.dateOf(rules, [0]), c.dateOf(rules, [1]), c.dateOf([{ by: left }], [0])], [null, '2027-03-31', '']);
  assert.deepEqual(c.linesAt(rules, [1], '2027-06-30 14:30'), [rules[0], { material: 'waste', by: { ...left, date: '2027-06-30 14:30' } }]);
  assert.deepEqual(['', ' 2027-03-31 ', '2027-03-31  14:30'].map(c.readDate), [{ date: '' }, { date: '2027-03-31' }, { date: '2027-03-31 14:30' }]);
  for (const bad of ['March', '2027-02-30', '2027-3-1', '2027-03-31 24:00', '31/03/2027']) assert.match(c.readDate(bad).why, /isn't a date/, bad);
});

test("a number's row that is a word can be given a colour, cut-offs or none", () => {
  const over = row({ word: 'No coal left' });
  const v = view('numbers', [row('under'), over, row('no_value')]);
  assert.ok(c.canRecolour(v, over) && !c.canRecolour(v, v.rows[0]));
  assert.deepEqual(c.withRowColour({ field: 'ash' }, v, over, [9, 9, 9]), { field: 'ash', words: { 'No coal left': [9, 9, 9] } });
});

test("something is coloured from where it's met: everything by it, or its own half where coal and waste are apart", () => {
  const apart = [{ material: 'coal', by: digger }, { material: 'waste', by: digger }, { on: 'L', by: digger }];
  assert.deepEqual(c.startBy(apart, ash, 'coal'), [{ material: 'coal', by: ash }, apart[1], apart[2]]);
  assert.deepEqual(c.startBy(apart, ash, null), [{ by: ash }, apart[2]]);
  assert.deepEqual(c.startBy([], ash, 'coal'), [{ by: ash }]);
  assert.deepEqual([c.materialIn('ROM\\Coal\\ash'), c.materialIn('ROM\\Waste\\volume'), c.materialIn('charcoal')], ['coal', 'waste', null]);
});

test('lines let go are their layers again, and none are kept when nothing is coloured', () => {
  const two = [{ material: 'coal', by: ash }, { material: 'waste', by: digger }];
  assert.deepEqual(c.letGo(two, [0]), [{ material: 'coal' }, { material: 'waste', by: digger }]);
  assert.deepEqual(c.letGo(two, [0, 1]), []);
  assert.deepEqual(c.letGo([{ by: ash }, { on: 'L', by: digger }], [0]), [{ on: 'L', by: digger }]);
  assert.deepEqual(c.placesBy(two, digger), [1]);
});

test("a value's colour is its row's on the legends on show, a number on a cut-off in the band above", () => {
  const seams = { ...view('words', [row({ word: 'U' }, [9, 9, 9]), row('no_value', [0, 0, 0])]), field: 'Seam' };
  const bands = view('numbers', [row('under', [1, 0, 0]), row({ from: 10 }, [2, 0, 0]), row({ from: 12 }, [3, 0, 0]), row('no_value', [0, 0, 0])], [10, 12]);
  const now = { legends: [seams, bands] };
  assert.deepEqual(c.onLegend(now, 'seam', 'u '), [9, 9, 9]);
  assert.deepEqual([9.9, 10, 10 - 1e-10, 11, 12].map((x) => c.onLegend(now, 'ash', x)[0]), [1, 2, 2, 2, 3]);
  assert.deepEqual(c.onLegend(now, 'ash', '11'), [2, 0, 0], 'a level of numbers in words');
  assert.deepEqual([c.onLegend(now, 'Seam', 'L'), c.onLegend(now, 'Seam', null), c.onLegend(now, 'ash', 'none'), c.onLegend(now, 'Digger', 'EX1'), c.onLegend(null, 'ash', 1)], [null, null, null, null, null]);
  assert.equal(c.legendField('ROM\\Coal\\ash'), 'ash');
  assert.equal(c.inView('#010203'), 0x010203);
});

test("a picture's key is each legend's rows with a solid in it, under the legend's name", () => {
  const seams = { ...view('words', [row({ word: 'U' }, [9, 9, 9], { label: 'U' }), row({ word: 'L' }, [8, 8, 8], { label: 'L' }), row({ word: 'M' }, [7, 7, 7], { label: 'M', hidden: true })]), field: 'Seam', unit: '' };
  const bands = view('numbers', [row('under', [1, 0, 0], { label: 'Under 10' }), row({ from: 10 }, null, { label: 'own' })], [10]);
  const look = { ids: ['a', 'b', 'c', 'd', 'e'], row: Uint32Array.from([0, 1, 2, 3, 4]), legends: [seams, bands] };
  assert.deepEqual(c.keyOfLook(look, (id) => id !== 'b'), [{ words: 'U', colour: '#090909', of: 'Seam' }, { words: 'Under 10', colour: '#010000', of: 'ash, %' }]);
  const many = { ...seams, rows: Array.from({ length: 30 }, (_, k) => row({ word: `S${k}` }, [k, 0, 0], { label: `S${k}` })) };
  const key = c.keyOfLook({ ids: many.rows.map((_, k) => `${k}`), row: Uint32Array.from(many.rows.map((_, k) => k)), legends: [many] }, () => true);
  assert.deepEqual([key.length, key[24]], [25, { words: 'and 6 more', colour: '', of: 'Seam' }]);
});

test('a legend says which solids it is for', () => {
  const layer = () => 'Pit\\Blocks';
  assert.equal(c.whoOf([c.EVERYTHING], layer), 'Solids');
  assert.equal(c.whoOf([{ on: null, material: 'coal' }], layer), 'Coal');
  assert.equal(c.whoOf([{ on: 'L', material: null }], layer), 'Blocks layer');
  assert.equal(c.whoOf([{ on: null, material: 'waste' }, { on: 'L', material: 'coal' }], layer), 'Waste and Blocks layer coal');
});

test('the list is narrowed by every word typed, in a name or its group', () => {
  const groups = [
    { title: 'Reserves', choices: [{ label: 'ROM › Coal › ash' }, { label: 'ROM › Coal › volume' }] },
    { title: 'Base, scenario', choices: [{ label: 'Digger' }] },
  ];
  const labels = (typed) => c.choicesLike(groups, typed).flatMap((g) => g.choices.map((x) => x.label));
  assert.deepEqual(labels('coal ASH'), ['ROM › Coal › ash']);
  assert.deepEqual(labels('base'), ['Digger']);
  assert.equal(labels('  ').length, 3);
  assert.deepEqual(c.choicesLike(groups, 'nothing'), []);
});

test('cut-offs are read as typed, and what is not a number is named', () => {
  assert.deepEqual(c.readCuts('10, 12;14  1.5e1'), { cuts: [10, 12, 14, 15] });
  assert.deepEqual(c.readCuts('  '), { cuts: [] });
  assert.match(c.readCuts('10, 1o').why, /^1o isn't a number/);
  assert.match(c.readCuts('10-12').why, /10-12/);
  assert.equal(c.cutsText([10, 12.5]), '10, 12.5');
});

test("a band's colour writes its cut-offs down, and is dropped when there are more or fewer bands", () => {
  const rows = [row('under'), row({ from: 10 }), row({ from: 12 }), row('no_value')];
  const v = view('numbers', rows, [10, 12]);
  const red = c.withRowColour({ field: 'ash' }, v, rows[1], [255, 0, 0]);
  assert.deepEqual(red, { field: 'ash', cuts: [10, 12], bands: { 1: [255, 0, 0] } });
  assert.deepEqual(c.withCuts(red, [12.5, 10]), { field: 'ash', cuts: [10, 12.5], bands: { 1: [255, 0, 0] } }, 'moved, not added');
  assert.deepEqual(c.withCuts(red, [10, 12, 14]), { field: 'ash', cuts: [10, 12, 14] });
  assert.deepEqual(c.withRowColour({ field: 'ash' }, v, rows[3], [9, 9, 9]), { field: 'ash', no_value: [9, 9, 9] });
  assert.ok(!c.canRecolour(view('numbers', [row('under')]), row('under')) && c.canRecolour(v, rows[1]) && !c.canRecolour(view('own', []), row({ word: 'Coal' }, null)));
});

test("a word's colour takes the place of the one it had, case aside", () => {
  const rows = [row({ word: 'U' })];
  const l = c.withRowColour({ field: 'seam', words: { u: [1, 1, 1], L: [2, 2, 2] }, ramp: 'turbo' }, view('words', rows), rows[0], [3, 3, 3]);
  assert.deepEqual(l, { field: 'seam', words: { L: [2, 2, 2], U: [3, 3, 3] }, ramp: 'turbo' });
  assert.deepEqual(c.withFirstColours(l), { field: 'seam', ramp: 'turbo' });
  assert.deepEqual(c.legendFor({ legends: [l] }, 'SEAM'), l);
  assert.deepEqual(c.legendFor({}, 'ash'), { field: 'ash' });
});

test('a cut-off is dragged to a round number between its neighbours, never past one', () => {
  assert.equal(c.roundOn(12.3456, 9, 13), 12.34, 'a two-hundredth of 4 is 0.02');
  assert.equal(c.roundOn(1_234_567, 0, 2_000_000), 1_230_000);
  assert.deepEqual(c.dragged([10, 12, 14], 1, 13.004, 9, 17), [10, 13, 14]);
  assert.deepEqual(c.dragged([10, 12, 14], 1, 14.5, 9, 17), [10, 12, 14], 'past the next, it stays');
  assert.deepEqual(c.dragged([10, 12, 14], 2, 40, 9, 17), [10, 12, 17], 'kept on the chart');
  assert.deepEqual([9.9, 10, 12].map((x) => c.bandAt(x, [10, 12])), [0, 1, 2]);
});

test("a legend's amounts are tonnes where its field has them, at the size the biggest reads at", () => {
  const t = c.amountsOf(view('numbers', [row('under', null, { bcm: 5e6, tonnes: 1_400 }), row({ from: 10 }, null, { bcm: 3_000, tonnes: 4_200_000 }), row('no_value', null, { bcm: 100 })]));
  assert.deepEqual([t.unit, t.of(row('under', null, { tonnes: 1_400 })), t.of(row('no_value'))], ['kt', '1.4', '–']);
  const b = c.amountsOf(view('words', [row('under', null, { bcm: 25_300_000 })]));
  assert.deepEqual([b.unit, b.of(row('under', null, { bcm: 25_300_000 }))], ['M BCM', '25.3']);
  assert.equal(c.amountsOf(view('words', [row('under', null, { bcm: 900 })])).unit, 'BCM');
});

test('a row is hidden once, and a look is on show whatever order it was made in', () => {
  const l = { field: 'seam', row: { word: 'L' } };
  assert.deepEqual(c.withHidden([l], 'Seam', { word: 'l' }, true), [{ field: 'Seam', row: { word: 'l' } }]);
  assert.deepEqual(c.withHidden([l], 'seam', { word: 'L' }, false), []);
  assert.deepEqual(c.withHidden([l], 'seam', 'no_value', true).length, 2);
  const [a, b] = [{ material: 'coal', by: ash }, { material: 'waste', by: digger }];
  assert.ok(c.isLook({ rules: [b, a] }, { rules: [a, b], looks: [] }) && !c.isLook({ rules: [a] }, { rules: [a, b] }));
});

test("coal by a seam grid's quality is cut on its contours, unless its cut-offs are typed", () => {
  const bands = { low: 10, interval: 0.1, count: 3 };
  const got = c.onContours({ rules: [{ by: digger }] }, 'coal', 'ash', bands, (k) => [k, k, k]);
  assert.deepEqual(got.rules, [{ material: 'coal', by: { from: 'solid', name: 'ash' } }, { material: 'waste', by: digger }]);
  assert.deepEqual(got.legend, { field: 'ash', cuts: [10.1, 10.2], bands: { 0: [0, 0, 0], 1: [1, 1, 1], 2: [2, 2, 2] } });
  assert.equal(c.onContours({ legends: [{ field: 'Ash', cuts: [12] }] }, 'coal', 'ash', bands, () => [0, 0, 0]).legend, null);
});

test('a row of a legend is found through every legend in turn, and its solids with it', () => {
  const legends = [view('words', [row('a'), row('b')]), view('numbers', [row('under'), row('no_value')])];
  assert.deepEqual([c.firstRow(legends, 0), c.firstRow(legends, 1)], [0, 2]);
  assert.deepEqual(c.solidsOn(['x', 'y', 'z'], new Uint32Array([2, 0, 2]), 2), ['x', 'z']);
  assert.equal(c.hexOf([255, 0, 16]), '#ff0010');
  assert.deepEqual(c.rgbOf('#ff0010'), [255, 0, 16]);
});
