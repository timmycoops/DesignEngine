// What the Cases page says and the rows its edits write (decision 0137, CL2): a run against the scenario as it is, the levers
// by how much each moves it, a change in words, and a number picked. Hand sums. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addChange, addLever, apart, apartShort, apartWords, CASE_COLUMNS, changeWords, copied, endWords, firstMove, firstPlace, freeName, howsFor, LEVER_COLUMNS, leverLead, leverRows, measureOf, moveWords, nameFor, nextCase, numberCell, numberFrom, placeWords, removeChange, renamed, rowsHolding, rowsWords, setRow, toneOf, valueWords, without, wordsOf } from '../src/panels/caseSums.ts';

// The scenario ends at hour 48,000 with 2.4 Mt; a run `later` days after it with `coal` t and `waited` h.
const run = (kind, name, later, coal, waited = 100, more = {}) => ({
  kind, name, said: [], refused: null, changed: false,
  figures: { start: '2027-01-01', finish: '2032-06-23 00:00', finish_hour: 48_000 + (later ?? 0) * 24, undone: 0, tasks: 10, waited, months: [], from: [], done: [{ name: 'Coal', unit: 't', months: [] }, { name: 'Prestrip', unit: 'bcm', months: [] }], fields: [], waiting: [] },
  measures: { later, coal, waste: 20e6, ratio: 20e6 / coal, waited },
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
  assert.equal(valueWords(finish, v.base), '23 June 2032');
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
