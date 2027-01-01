// What the Cases page says and the rows its edits write (decision 0137, CL2): a run against the scenario as it is, the levers
// by how much each moves it, a change in words, and a number picked. Hand sums. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { alikeWords, caseBars, caseLead, measuresFor, rowThatSays, saidCell, addChange, addLever, apart, apartShort, apartWords, between, bridgeRows, CASE_COLUMNS, changeWords, compareLead, copied, differenceWords, DUG_COLOURS, dugApart, dugWords, monthsOf, pitApart, seriesNames, worthOf, endWords, firstMove, firstPlace, freeName, howsFor, LEVER_COLUMNS, leverLead, leverRows, measureOf, moveWords, nameFor, nextCase, numberCell, numberFrom, placeWords, removeChange, renamed, rowsHolding, rowsWords, setRow, swapName, swapWords, toneOf, valueWords, without, wordsOf } from '../src/panels/caseSums.ts';

// The scenario ends at hour 48,000 with 2.4 Mt; a run `later` days after it with `coal` t and `waited` h.
const run = (kind, name, later, coal, waited = 100, more = {}) => ({
  kind, name, said: [], refused: null, changed: false,
  figures: { start: '2027-01-01', finish: '2032-06-23 00:00', finish_hour: 48_000 + (later ?? 0) * 24, undone: 0, tasks: 10, waited, months: [], from: [], done: [{ name: 'Coal', unit: 't', months: [] }, { name: 'Prestrip', unit: 'bcm', months: [] }], fields: [], waiting: [] },
  measures: { later, coal, waste: 20e6, ratio: 20e6 / coal, waited, product: null, worth: null },
  ...more,
});
const by = (part, how, to, where = '') => ({ part, how, to, where, column: part === 'rates' ? 'rate' : part });
const said = [{ said: 'done', refused: null }];
const lever = (name, low, high, more = {}) => ({ name, low_changes: [by('rates', 'by %', '-10')], high_changes: [by('rates', 'by %', '10')], low_said: said, high_said: said, low, high, ...more });
const view = (more = {}) => ({
  name: 'Base', base: run('base', 'Base', 0, 2.4e6), cases: [], changed: null, runs: 5, to_run: 0, coal: ['Coal'], waste: ['Prestrip'],
  levers: [lever('Little', run('low', 'Little', 0.2, 2.4e6), run('high', 'Little', 0, 2.4e6)), lever('Trucks', run('low', 'Trucks', 22, 2.2e6), run('high', 'Trucks', -4.5, 2.41e6))],
  ranked: { later: ['Trucks', 'Little'], coal: ['Trucks', 'Little'] }, ...more,
});

test('a run against the scenario as it is, in days, tonnes and hours', () => {
  const v = view();
  const [finish, coal, ratio, waited] = ['finish', 'coal', 'ratio', 'waited'].map((k) => measureOf(v, k));
  const [low, high] = [v.levers[1].low, v.levers[1].high];
  assert.equal(valueWords(finish, v.base), '23 Jun 2032');
  assert.equal(apart(finish, v.base, low), 22);
  assert.equal(apartWords(finish, 22), '22 days later');
  assert.equal(apartWords(finish, -4.5), '4.5 days sooner');
  assert.equal(apartWords(finish, 0.04), 'no change');
  assert.equal(apartShort(finish, -4.5), '−4.5 d');
  // 2.4 Mt is shown in thousands, and what's apart with it.
  assert.equal(valueWords(coal, v.base), '2,400 kt');
  assert.equal(apartWords(coal, apart(coal, v.base, low)), '200 kt less');
  assert.equal(apartShort(coal, apart(coal, v.base, high)), '+10');
  assert.equal(valueWords(ratio, v.base), '8.33 BCM/t');
  assert.equal(apartWords(waited, 12.34), '12 h more');
  assert.equal(measureOf(view({ base: run('base', 'Base', 0, 40_000) }), 'coal').unit, 't');
  // A field in m3 is waste in place: never km3.
  const metres = view();
  metres.base.figures.done[1].unit = 'm3';
  assert.equal(measureOf(metres, 'waste').unit, 'kBCM');
});

test('better and worse by the measure; waste moved early is neither', () => {
  const v = view();
  const of = (k, d) => toneOf(measureOf(v, k), d);
  assert.deepEqual([of('finish', 5), of('finish', -5), of('coal', 5e4), of('coal', -5e4), of('waited', 5), of('waste', 5e6), of('ratio', 1), of('finish', 0), of('finish', null)], ['worse', 'better', 'better', 'worse', 'worse', '', '', '', '']);
});

test('one that leaves other tasks undone has no days, and says so', () => {
  const v = view();
  const short = run('case', 'Fewer', null, 2e6);
  short.figures.undone = 3;
  const m = measureOf(v, 'finish');
  assert.equal(apart(m, v.base, short), null);
  assert.equal(apartWords(m, null, v.base, short), '3 more tasks left undone');
});

test('the lever with the most say first, as the engine ranks them, and which hardly do', () => {
  const v = view();
  const m = measureOf(v, 'finish');
  const rows = leverRows(v, m);
  assert.deepEqual(rows.map((r) => [r.name, r.low.d, r.high.d, r.swing, r.old]), [['Trucks', 22, -4.5, 22, false], ['Little', 0.2, 0, 0.2, false]]);
  assert.equal(wordsOf(leverLead(rows, m)), 'This plan moves the most with Trucks: −10 % gives 22 days later, +10 % gives 4.5 days sooner. It hardly moves with Little.');
  assert.equal(wordsOf(leverLead([], m)), 'Add a lever to see what it moves.');
  const still = leverRows(view({ levers: [lever('Little', run('low', 'Little', 0, 2.4e6), run('high', 'Little', 0, 2.4e6))] }), m);
  assert.equal(wordsOf(leverLead(still, m)), 'None of these moves finish.');
  // Changed since: old. One end not tried isn't. One that can't be made says why.
  assert.ok(leverRows(view({ changed: 'Rates' }), m).every((r) => r.old));
  const [odd] = leverRows(view({ levers: [lever('Odd', null, run('high', 'Odd', 1, 2.4e6), { low_changes: [], low_said: [] })] }), m);
  assert.deepEqual([odd.old, odd.low.words, odd.low.d], [false, '–', null]);
  const [gone] = leverRows(view({ levers: [lever('Gone', null, null, { low_said: [{ said: null, refused: 'no row of Rates is unit: EX9 now' }] })] }), m);
  assert.deepEqual([gone.low.refused, gone.old], ['no row of Rates is unit: EX9 now', true]);
});

test('a change in words', () => {
  assert.deepEqual([['by %', '-10'], ['by', '5'], ['to', '900'], ['', '900'], ['add like', 'EX4'], ['by', '']].map(([h, t]) => moveWords(h, t)), ['−10 %', '+5', 'to 900', 'to 900', 'add EX4', '–']);
  assert.equal(changeWords({ change: 'Ultra class trucks', part: 'trucks', column: 'trucks', how: 'by', to: '-6' }), 'Ultra class trucks −6');
  assert.equal(changeWords({ part: 'rates', where: 'unit: EX1', column: 'rate', how: 'to', to: '900' }), 'Rates · unit: EX1 · rate to 900');
  assert.deepEqual(['Add EX4', 'Another'].map((change) => changeWords({ change, part: 'equipment', how: 'add like', to: 'EX4' })), ['Add EX4', 'Another, EX4']);
  assert.equal(endWords([by('rates', 'by %', '10'), by('cycles', 'by %', '10')]), '+10 %');
  assert.equal(placeWords({ part: 'rates', where: 'unit: EX1', column: 'rate' }), 'Rates · unit: EX1 · rate');
  assert.equal(placeWords({ part: 'cycles', where: '', column: 'minutes' }), 'Cycle times · every row · minutes');
  assert.equal(placeWords({ part: 'settings', where: '', column: 'truck limit' }), 'Settings · truck limit');
});

const table = (columns, rows) => ({ columns: columns.map((name) => ({ name })), rows });
test('a change goes last in its case, on the row that only names it where it has none', () => {
  const t = table(CASE_COLUMNS, [['A', '', '', '', '', '', ''], ['B', 'x', 'rates', '', 'rate', 'by', '1']]);
  const change = { change: 'More', part: 'trucks', where: '', column: 'trucks', how: 'by', to: '6' };
  const one = addChange(t, 'a', change);
  assert.deepEqual(one, [['a', 'More', 'trucks', '', 'trucks', 'by', '6'], t.rows[1]]);
  const two = addChange({ ...t, rows: one }, 'a', { ...change, change: 'Again' });
  assert.deepEqual(two.map((r) => `${r[0]}|${r[1]}`), ['a|More', 'a|Again', 'B|x']);
  assert.deepEqual(addChange(t, 'C', change).map((r) => r[0]), ['A', 'B', 'C']);
  // Taken out, the last leaves its case there with none.
  assert.deepEqual(removeChange({ ...t, rows: two }, 0).map((r) => r[1]), ['Again', 'x']);
  assert.deepEqual(removeChange(t, 1)[1], ['B', '', '', '', '', '', '']);
  assert.deepEqual(copied({ ...t, rows: two }, 'a', 'a copy').map((r) => `${r[0]}|${r[1]}`), ['a|More', 'a|Again', 'a copy|More', 'a copy|Again', 'B|x']);
  assert.deepEqual(renamed(t, 'case', 'b', 'New')[1][0], 'New');
  assert.deepEqual(without(t, 'case', 'A'), [t.rows[1]]);
  assert.deepEqual(setRow(t, 1, { to: '2' })[1][6], '2');
  // A table with a column of its own keeps it.
  const l = table([...LEVER_COLUMNS, 'note'], []);
  assert.deepEqual(addLever(l, { lever: 'Trucks', part: 'trucks', low: '-6' }), [['Trucks', 'trucks', '', '', '', '-6', '', '']]);
});

test('a number picked: how it may go, how far first, the rows, and its name', () => {
  assert.deepEqual([howsFor('rate', '1900'), howsFor('rate', 'dig'), howsFor('arrives', '2027-07-01'), howsFor('arrives', ''), howsFor('on', 'yes')], [['by %', 'by', 'to'], ['by %', 'by', 'to'], ['by', 'to'], ['to'], ['to']]);
  assert.deepEqual(firstMove('minutes', 'haul'), { how: 'by %', low: '-10', high: '10' });
  assert.deepEqual(firstMove('utilisation', '98'), { how: 'by', low: '-5', high: '' });
  assert.deepEqual(firstMove('trucks', '42'), { how: 'by', low: '-6', high: '6' });
  assert.deepEqual(firstMove('count', '1'), { how: 'by', low: '', high: '1' });
  assert.deepEqual(firstMove('on', 'yes'), { how: 'to', low: '', high: 'no' });
  const place = (where, on, rows) => ({ where, on, rows });
  const places = [place('fleet: Ultra; from: 2028-01-01', ['Ultra', '2028-01-01'], [1]), place('fleet: Ultra', ['Ultra'], [0, 1]), place('', [], [0, 1, 2])];
  assert.deepEqual([firstPlace('trucks', places), firstPlace('coal', places), firstPlace('coal', [places[0]])], [0, 1, 0]);
  assert.deepEqual(places.map((p, k) => rowsWords(p, 3, k === 0)), ['Ultra · 2028-01-01, this row', 'Every Ultra row (2)', 'Every row (3)']);
  assert.equal(rowsWords(place('', [], [0]), 1, true), 'The one row there is');
  const n = { part: 'rates', words: 'Rates', columns: ['unit', 'process', 'where', 'rate'], rows: [['EX1', 'Prestrip', 'pit: North', '1900'], ['LD1', 'Coal', '', '1300']], numbers: [3], keys: [0, 1, 2] };
  assert.equal(nameFor(n, place('', ['EX1', 'Prestrip', 'pit: North'], [0]), 'rate', 'by', '1'), 'EX1 Prestrip rate');
  assert.equal(nameFor(n, place('', [], [0, 1]), 'rate', 'by', '1'), 'Every rate');
  assert.equal(nameFor(n, places[0], '', 'add like', 'EX4'), 'Add EX4');
  assert.deepEqual([rowsHolding(n, 'north 19'), rowsHolding(n, ''), rowsHolding(n, 'zz')], [[0], [0, 1], []]);
  assert.deepEqual([freeName('Rate', ['rate', 'Rate 2']), nextCase(['Case 1', 'case 2'])], ['Rate 3', 'Case 3']);
});

test('only a cell that holds a number carries which it is', () => {
  assert.deepEqual(numberCell('rates', 3, 'Rate'), { 'data-number': 'rates|3|rate' });
  assert.deepEqual(numberCell('rates', 3, 'unit'), {});
  assert.deepEqual(numberCell('groups', 0, 'value'), {});
  assert.deepEqual(numberCell('equipment', 0, 'fewest trucks', table(['unit'], [])), {});
  assert.deepEqual(numberCell('equipment', 0, 'count', table(['unit', 'Count'], [])), { 'data-number': 'equipment|0|count' });
  assert.deepEqual(numberFrom('equipment|2|fewest trucks'), { part: 'equipment', row: 2, column: 'fewest trucks' });
  assert.equal(numberFrom(undefined), null);
});

// ---- Compare (CL3) ----------------------------------------------------------------------------------------------------

// From `Base`, to `Dig harder`: rates 10 % up (worth 2 days by itself), then six trucks (nothing by themselves), 22 together.
const change = (name, how, to) => ({ change: name, part: 'rates', where: '', column: 'rate', how, to });
const compared = (more = {}) => ({
  from: '', to: 'Dig harder', coal: ['Coal'], waste: ['Prestrip'], ms: 1,
  runs: [run('base', '', 0, 2.4e6), run('case', '', -22, 2.6e6), run('case', '', -2, 2.42e6), run('case', '', 0, 2.4e6)],
  differences: [
    { name: 'Rates', off: false, changes: [change('Rates', 'by %', '10')], said: ['Rates: rate 1900 to 2090'], alone: 2, out: 3 },
    { name: 'Trucks', off: false, changes: [change('Trucks', 'by', '6')], said: ['Trucks: trucks 28 to 34'], alone: 3, out: 2 },
  ],
  bridge: [{ differences: [0], from: 0, to: 2 }, { differences: [1], from: 2, to: 1 }],
  dug: [[240, 480, 720, null, 100, null], [240, 432, 960, 50, null, null]],
  ...more,
});
const names = ['Base', 'Dig harder'];

test('the bridge steps from one case to the other and adds up', () => {
  const c = compared();
  for (const key of ['finish', 'coal', 'waited']) {
    const m = measureOf({ base: c.runs[0], waste: c.waste }, key);
    const rows = bridgeRows(c, m, names);
    assert.deepEqual(rows.map((r) => r.words), ['Base', 'Rates +10 %', 'Trucks +6', 'Dig harder']);
    rows.slice(1).forEach((r, k) => r.end || assert.equal(r.from, rows[k].to, 'each from where the one before left it'));
    const sum = rows.reduce((t, r) => t + (r.d ?? 0), 0);
    assert.ok(Math.abs(sum - between(m, c.runs[0], c.runs[1])) < 1e-9, key);
  }
  const m = measureOf({ base: c.runs[0], waste: c.waste }, 'finish');
  assert.deepEqual(bridgeRows(c, m, names).map((r) => r.d), [null, -2, -20, null]);
  assert.deepEqual(worthOf(c, m).map((w) => [w.words, w.aloneBy, w.outBy]), [['Rates +10 %', -2, 22], ['Trucks +6', 0, 20]]);
  assert.equal(wordsOf(compareLead(c, m, names)), "Dig harder ends 22 days sooner than Base. Trucks +6 does the most, 20 days sooner. Rates +10 % on its own gives 2.0 days sooner; undo it in Dig harder and that's 22 days later.");
});

test('the change that does the most is not said twice over', () => {
  const c = compared();
  c.runs[2].figures.finish_hour = 48_000 - 18 * 24;
  c.runs[2].measures.later = -18;
  const m = measureOf({ base: c.runs[0], waste: c.waste }, 'finish');
  const said = wordsOf(compareLead(c, m, names));
  assert.equal(said.split('Rates +10 %').length, 2, said);
  assert.match(said, /Rates \+10 % does the most, 18 days sooner\. Undo it in Dig harder and that's 22 days later\.$/);
});

test('a change going out says so, two that go together are one step, and one that starts sooner ends sooner', () => {
  const c = compared();
  c.differences[1].off = true;
  assert.equal(differenceWords(c.differences[1]), 'Without trucks +6');
  c.bridge = [{ differences: [0, 1], from: 0, to: 1 }];
  const m = measureOf({ base: c.runs[0], waste: c.waste }, 'finish');
  assert.deepEqual(bridgeRows(c, m, names).map((r) => r.words), ['Base', 'Rates +10 % and Without trucks +6', 'Dig harder']);
  // The same hours from a start ten days sooner is ten days sooner; other tasks left undone isn't held against it.
  const early = run('case', '', 0, 1);
  early.figures.start = '2026-12-22';
  assert.equal(between(m, c.runs[0], early), -10);
  early.figures.undone = 3;
  assert.equal(between(m, c.runs[0], early), null);
  assert.match(wordsOf(compareLead({ ...c, differences: [], bridge: [] }, m, names)), /make the same changes/);
  assert.match(wordsOf(compareLead({ ...c, differences: [], bridge: [] }, m, ['Base', 'Base'])), /are the same case/);
});

test('both by month of the calendar, though one starts and ends before the other', () => {
  const c = compared();
  const months = (from, coal) => ({ from, done: [{ name: 'Coal', unit: 't', months: coal }], fields: [{ name: 'Ash', unit: '%', months: coal.map(() => 9) }] });
  Object.assign(c.runs[0].figures, months(['2027-01-20', '2027-02-01', '2027-03-01'], [5, 10, 4]));
  Object.assign(c.runs[1].figures, months(['2026-12-20', '2027-01-01', '2027-02-01'], [3, 9, 7]));
  assert.deepEqual(seriesNames(c), ['Coal', 'Ash']);
  assert.deepEqual(monthsOf(c, 'Coal'), { months: ['Dec 2026', 'Jan 2027', 'Feb 2027', 'Mar 2027'], unit: 't', of: [[null, 5, 10, 4], [3, 9, 7, null]] });
});

test('the pit by how many days sooner or later each block is dug', () => {
  const c = compared();
  assert.deepEqual([0, 1, 2, 3, 4, 5].map((r) => dugApart(c, r).kind), ['same', 'sooner', 'later', 'second', 'first', 'none']);
  const p = pitApart(c);
  assert.deepEqual(p.count, { same: 1, sooner: 1, later: 1, second: 1, first: 1, none: 1 });
  assert.deepEqual([p.sooner, p.later], [2, 10]);
  assert.equal(p.colour(2), DUG_COLOURS.later, 'the most days apart is the full colour');
  assert.equal(p.colour(0), DUG_COLOURS.same);
  assert.equal(p.colour(5), null);
  assert.ok(![DUG_COLOURS.same, DUG_COLOURS.sooner].includes(p.colour(1)), 'two days is part way');
  assert.equal(dugWords(c, 1, names), '21 Jan 2027 in Base, 19 Jan 2027 in Dig harder, 2 days sooner');
  assert.equal(dugWords(c, 4, names), '5 Jan 2027 in Base, not dug in Dig harder');
  assert.equal(dugWords(c, 5, names), 'not dug in either');
});

test("what a case's coal makes, in tonnes and money", () => {
  const made = (name, product, worth, more = {}) => {
    const r = run('case', name, 0, 2.4e6);
    Object.assign(r.measures, { product, worth });
    r.figures.months = ['2027-01', '2027-02'];
    r.figures.from = ['2027-01-01', '2027-02-01'];
    r.figures.product = { answer: 'plan', short: 0, made: [{ name: 'Coking', unit: 't', months: [10, 20] }, { name: 'Thermal', unit: 't', months: [5, null] }], worth: [1500, -200] };
    return Object.assign(r, more);
  };
  const v = view({ base: made('Base', 1.8e6, 212.4e6) });
  const [product, worth] = ['product', 'worth'].map((k) => measureOf(v, k));
  assert.equal(valueWords(product, v.base), '1,800 kt');
  assert.equal(valueWords(worth, v.base), '$212 M');
  const more = made('More', 1.85e6, 207.1e6);
  assert.equal(apartWords(product, apart(product, v.base, more)), '50 kt more');
  assert.equal(apartWords(worth, apart(worth, v.base, more)), '$5.3 M less');
  assert.deepEqual([toneOf(product, 5e4), toneOf(worth, -5.3e6)], ['better', 'worse']);
  assert.equal(valueWords(worth, made('Loss', 1, -3.26e6)), '−$3.3 M');
  // One whose coal can't be blended is still a schedule: it has a finish and no product.
  const none = made('None', null, null);
  Object.assign(none.figures, { product: null, not_blended: 'plant row 2: density is 5' });
  assert.equal(apartWords(product, apart(product, v.base, none), v.base, none), "can't be blended");
  assert.equal(apartWords(measureOf(v, 'finish'), 0, v.base, none), 'no change');
  // By month: altogether, each product and the money.
  const c = { runs: [v.base, more], differences: [], bridge: [] };
  assert.deepEqual(seriesNames(c).slice(-4), ['Product made', 'Product made: Coking', 'Product made: Thermal', 'Product worth']);
  assert.deepEqual(monthsOf(c, 'Product made').of[0], [15, 20]);
  assert.deepEqual([monthsOf(c, 'Product worth').unit, monthsOf(c, 'Product worth').of[1]], ['$', [1500, -200]]);
  // Judged by them only where there's a blend, and by worth only where there are prices.
  assert.deepEqual(measuresFor({ blended: true, priced: false }).slice(-2), ['waited', 'product']);
  assert.equal(measuresFor({ blended: false, priced: true }).length, 5);
  assert.equal(measuresFor(null).length, 5);
});

test("the table's own measures take the strip ratio's place, by the name and unit they were given", () => {
  const own = (r, value) => Object.assign(r.measures, { own: [{ name: 'strip_ratio', unit: 'BCM/t', value }, { name: 'margin', unit: '$k', value: value === null ? null : 18_296 + value }] });
  const [low, none] = [run('case', 'Low', 3, 2.4e6), run('case', 'None', 1, 2.4e6)];
  const v = view({ cases: [{ name: 'Low', changes: [], said: [], run: low }, { name: 'None', changes: [], said: [], run: none }], ranked: { later: [], 'own:strip_ratio': ['Trucks', 'Little'] } });
  own(v.base, 7.645);
  own(low, 7.145);
  own(none, null);
  none.figures.not_measured = 'it reads a table that is gone';
  assert.deepEqual(measuresFor({ ...v, blended: false, priced: false }), ['finish', 'coal', 'waste', 'own:strip_ratio', 'own:margin', 'waited']);
  const m = measureOf(v, 'own:strip_ratio');
  assert.deepEqual([m.words, m.unit], ['strip_ratio, first 12 months', 'BCM/t']);
  assert.deepEqual([valueWords(m, v.base), valueWords(measureOf(v, 'own:margin'), v.base)], ['7.65 BCM/t', '18,304 $k']);
  assert.equal(apartWords(m, apart(m, v.base, low)), '0.50 BCM/t lower');
  // Never said to be better or worse: the app doesn't know what it means.
  assert.equal(toneOf(m, -1), '');
  assert.equal(apartWords(m, apart(m, v.base, none), v.base, none), "can't be worked out");
  assert.deepEqual(leverRows(v, m).map((r) => r.name), ['Trucks', 'Little']);
  assert.equal(wordsOf(caseLead(v, m)), 'Base has the highest strip_ratio over the first 12 months, 7.65 BCM/t, with nothing changed. Low comes last, 0.50 BCM/t lower than Base.');
});

test('what a case costs, over its first twelve months and a BCM', () => {
  const costed = (name, cost, a_bcm, more = {}) => {
    const r = run('case', name, 0, 2.4e6);
    Object.assign(r.measures, { cost, a_bcm });
    r.figures.months = ['2027-01', '2027-02'];
    r.figures.from = ['2027-01-01', '2027-02-01'];
    r.figures.costs = [{ name: 'Truck haul', unit: '$', months: [100, 200] }, { name: 'Digger', unit: '$', months: [50, null] }];
    return Object.assign(r, more);
  };
  const v = view({ base: costed('Base', 13.76e6, 3.8222) });
  const [cost, aBcm] = ['cost', 'a_bcm'].map((k) => measureOf(v, k));
  assert.deepEqual([valueWords(cost, v.base), valueWords(aBcm, v.base)], ['$13.8 M', '$3.82']);
  const more = costed('Nearer', 12.3e6, 3.4167);
  assert.deepEqual([apartWords(cost, apart(cost, v.base, more)), apartWords(aBcm, apart(aBcm, v.base, more))], ['$1.5 M less', '$0.41 less']);
  assert.deepEqual([toneOf(cost, -1.5e6), toneOf(aBcm, 0.4)], ['better', 'worse']);
  const none = costed('None', null, null);
  Object.assign(none.figures, { costs: [], not_costed: 'costs row 1: per is "hole"' });
  assert.equal(apartWords(cost, apart(cost, v.base, none), v.base, none), "can't be costed");
  const c = { runs: [v.base, more], differences: [], bridge: [] };
  assert.deepEqual(seriesNames(c).slice(-3), ['Cost', 'Cost: Truck haul', 'Cost: Digger']);
  assert.deepEqual([monthsOf(c, 'Cost').unit, monthsOf(c, 'Cost').of[0]], ['$', [150, 200]]);
  assert.deepEqual(measuresFor({ blended: false, priced: false, costed: true }).slice(-2), ['cost', 'a_bcm']);
});

test("a blend's number is picked on the row that says it", () => {
  const t = { columns: ['product', 'rank', 'quality', 'at most', 'least tonnes'].map((name) => ({ name })), rows: [['Coking', '1', 'ash', '10', ''], ['Coking', '', 'vm', '', '5000'], ['Thermal', '2', 'ash', '28', '']] };
  assert.equal(rowThatSays(t, [0, 1], 'least tonnes'), 1);
  assert.deepEqual(saidCell('products', t, 'least tonnes', { product: 'coking' }), { 'data-number': 'products|1|least tonnes' });
  assert.deepEqual(saidCell('products', t, 'rank', { product: 'Thermal' }), { 'data-number': 'products|2|rank' });
  assert.deepEqual(saidCell('products', t, 'least tonnes', { product: 'Thermal' }), { 'data-number': 'products|2|least tonnes' }, 'none said: its first row');
  assert.deepEqual([saidCell('products', t, 'rank', { product: 'PCI' }), saidCell('products', t, 'highest cut', { product: 'Coking' }), saidCell('prices', null, 'price')], [{}, {}, {}]);
  assert.deepEqual(firstMove('at most', '10'), { how: 'by %', low: '-5', high: '5' });
  assert.deepEqual(firstMove('density', '1.45'), { how: 'by', low: '-0.05', high: '0.05' });
  assert.deepEqual(firstMove('efficiency', '100'), { how: 'by', low: '-1', high: '' });
});

test('a swap is said by what it is of and what it uses', () => {
  const roster = { part: 'calendars', words: 'Calendars', where: '', unit: '', now: 'Site calendar', choices: ['Night roster'] };
  const path = { part: 'paths', words: 'Paths', where: 'unit: EX1', unit: 'EX1', now: '2 lines', choices: ['Other end first'] };
  assert.deepEqual([swapWords(roster), swapWords(path), swapWords({ ...path, unit: '' })], ['Calendars', "EX1's path", 'Every path']);
  assert.deepEqual([swapName(roster, ''), swapName(roster, 'Night roster'), swapName(path, 'Other end first')], ['Calendars', 'Calendars: Night roster', "EX1's path from Other end first"]);
  const change = { part: 'table', where: '', column: '', how: 'use', to: 'Resurvey' };
  assert.equal(placeWords(change), 'Deposit');
  assert.deepEqual([changeWords(change), changeWords({ ...change, change: 'New survey' }), changeWords({ ...change, change: 'Deposit: Resurvey' })], ['Deposit: Resurvey', 'New survey: Resurvey', 'Deposit: Resurvey']);
  assert.equal(moveWords('use', 'Resurvey'), 'use Resurvey');
  // A unit's calendar is another by name, never a number to move.
  assert.deepEqual([howsFor('calendar', 'Site'), firstMove('calendar', 'Site')], [['to'], { how: 'to', low: '', high: '' }]);
});

// Decision 0149: what the Cases sheet opens with, its bars, and what the cases dig alike.
const held = (...runs) => view({ cases: runs.map((r) => ({ name: r.name, changes: [], said: [], run: r })) });
const opens = (v, key = 'finish') => wordsOf(caseLead(v, measureOf(v, key)));

test('the cases open with which finishes soonest and which last, with its waiting', () => {
  const v = held(run('case', 'Dig harder', -17, 2.4e6, 90), run('case', 'Fewer trucks', 82, 2.4e6, 12_615));
  // 23 Jun 2032 less 17 days; the finish is the run's own, so the helper's day is written over it.
  v.cases[0].run.figures.finish = '2032-06-06 00:00';
  assert.equal(opens(v), 'Dig harder finishes soonest, on 6 Jun 2032, 17 days before Base. Fewer trucks finishes 82 days after Base, with 12,615 hours spent waiting for trucks.');
  assert.deepEqual(caseBars(v, measureOf(v, 'finish')).map((b) => [b.name, b.tone, Math.round(100 * b.length), b.words]), [['Dig harder', 'better', 21, '17 days sooner'], ['Fewer trucks', 'worse', 100, '82 days later']]);
  assert.equal(alikeWords(v, measureOf(v, 'finish')), 'All three dig the same coal and waste in the first 12 months.');
  assert.equal(alikeWords(v, measureOf(v, 'coal')), 'All three dig the same waste in the first 12 months.');
});

test('the scenario itself comes first where no case beats it; cases that change nothing say so', () => {
  assert.equal(opens(held(run('case', 'Fewer', 5, 2.4e6))), 'Base finishes soonest, on 23 Jun 2032, with nothing changed. Fewer finishes 5.0 days after Base.');
  assert.equal(opens(held(run('case', 'A', 0, 2.4e6), run('case', 'B', 0.01, 2.4e6))), 'None of these cases moves finish: 23 Jun 2032, as it is.');
  assert.equal(opens(held(run('case', 'A', 0, 2.4e6))), "A doesn't move finish: 23 Jun 2032, as it is.");
});

test('by another measure it says that one: more coal comes first, fewer hours waited does', () => {
  const v = held(run('case', 'More', -2, 2.6e6, 500), run('case', 'Less', 3, 2.3e6, 20));
  assert.equal(opens(v, 'coal'), 'More digs the most coal in the first 12 months, 2,600 kt, 200 kt more than Base. Less comes last, 100 kt less than Base.');
  assert.equal(opens(v, 'waited'), 'Less waits the least for trucks, 20 h, 80 h less than Base. More comes last, 400 h more than Base.');
  assert.equal(alikeWords(v, measureOf(v, 'finish')), 'All three dig the same waste in the first 12 months.');
});

test('a case out of date, refused or with other tasks undone is not ranked; none run says nothing', () => {
  const old = { ...run('case', 'Old', -50, 2.4e6), changed: true };
  const short = run('case', 'Short', null, 2e6);
  const v = held(old, short, run('case', 'Good', -3, 2.4e6));
  assert.equal(opens(v), "Good finishes soonest, on 23 Jun 2032, 3.0 days before Base. Short leaves other tasks undone, so its finish isn't compared.");
  assert.deepEqual(caseBars(v, measureOf(v, 'finish')).map((b) => b.name), ['Good']);
  assert.equal(opens(held(short)), "Short leaves other tasks undone, so its finish isn't compared.");
  assert.equal(opens(held(old)), '');
  assert.equal(opens(view({ base: null, cases: [] })), '');
});

test('one that finishes first by leaving coal under its ramps says what it leaves', () => {
  const quick = run('case', 'Steep', -4, 2.4e6);
  quick.measures.left = 30_000;
  assert.match(opens(held(quick)), /4\.0 days before Base\. Steep leaves 30,000 t more coal under its last ramps, so it has less to dig\.$/);
});
