// Rolling ramps as options (decision 0142, RR3): the cases a press makes, a ramp's change in words, and when each strip's
// ramp stands. Hand sums. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { CASE_COLUMNS, changeWords, leavesMore, wordsOf, firstMove, howsFor, measuresFor, monthsOf, nameFor, seriesNames } from '../src/panels/caseSums.ts';
import { casesFrom, heldIn, heldWords, rampPairs, rampWords, standsWords, startName, startsFor, startsToMake } from '../src/panels/rampSums.ts';

const start = (block, more = {}) => ({ block, other_way: false, to: block, down: '', own: false, refused: null, pieces: 9, grade: 10, step: 10, ...more });
const options = {
  ramps: [{ row: 2, name: 'West', down: 'blocks B1 to B3', on: true }], ramp: 0, where: 'ramp: West', level: 'Block', refused: null,
  starts: [start('B1', { own: true }), start('B2'), start('B3', { refused: 'it runs out of blocks' }), start('B4'), start('B4', { other_way: true, to: 'blocks B4 to B2' })],
};

test('a case for each first block that fits, but where it starts now and a case there is', () => {
  assert.deepEqual([startsFor(options, 'same').length, startsFor(options, 'other').length, startsFor(options, 'both').length], [4, 1, 5]);
  assert.deepEqual(startsToMake(options, 'same', []).map((s) => s.block), ['B2', 'B4']);
  const on = startsToMake(options, 'both', ['west from b2']);
  assert.deepEqual(on.map((s) => startName('West', s)), ['West from B4', 'West from B4, the other way']);
  const t = { columns: CASE_COLUMNS.map((name) => ({ name })), rows: [] };
  const made = casesFrom(t, options, on, ['West from B2']);
  assert.deepEqual(made.names, ['West from B4', 'West from B4, the other way']);
  const row = (k) => Object.fromEntries(CASE_COLUMNS.map((c, i) => [c, made.rows[k][i]]));
  assert.deepEqual([made.rows.length, row(0).case, row(0).part, row(0).where, row(0).column, row(0).how, row(0).to], [2, 'West from B4', 'dependencies', 'ramp: West', 'down', 'to', 'B4']);
  assert.equal(row(1).to, 'blocks B4 to B2');
  assert.equal(changeWords(row(0)), "Ramp West's first block to B4");
  assert.equal(changeWords(row(1)), 'Ramp West down blocks B4 to B2');
  assert.equal(rampWords('Ramp 1'), 'Ramp 1');
});

test('a ramp moves by blocks or to one', () => {
  assert.deepEqual(howsFor('down', 'blocks B1 to B3'), ['by', 'to']);
  assert.deepEqual(firstMove('down', 'blocks B1 to B3'), { how: 'by', low: '-1', high: '1' });
  assert.equal(nameFor({ part: 'dependencies' }, { on: ['West'], where: 'ramp: West', rows: [2] }, 'down', 'by', '1'), "Ramp West's first block");
});

const strip = (name, from, until, stays, holds, left) => ({ ramp: 'West', strip: name, pieces: 3, from, until, stays, holds, left });
const run = (strips) => ({ kind: 'case', name: 'A', said: [], refused: null, changed: false, measures: null, figures: {
  start: '2027-01-01', months: ['2027-01', '2027-02'], from: ['2027-01-01', '2027-02-01'], done: [], fields: [],
  ramps: { processes: [{ name: 'Waste', unit: 'm3' }, { name: 'Coal', unit: 't' }], strips, ramps: [], waiting: [{ name: 'Coal', unit: 't', months: [100, 50] }], no_way_out: 0 },
} });

test("when each strip's ramp stands and what is in it, two runs side by side", () => {
  const a = run([strip('S1', 24, 24 * 31, false, [200, 100], [0, 0]), strip('S2', 24 * 31, null, true, [0, 0], [2_500_000, 100])]);
  const b = run([strip('S2', null, null, false, [0, 0], [0, 0]), strip('S3', 0, null, false, [5, 5], [0, 0])]);
  assert.equal(standsWords(a.figures, a.figures.ramps.strips[0]), '2 Jan 2027 to 1 Feb 2027');
  assert.equal(standsWords(a.figures, a.figures.ramps.strips[1]), 'from 1 Feb 2027 for good');
  assert.deepEqual(b.figures.ramps.strips.map((s) => standsWords(b.figures, s)), ['not dug in this run', 'from 1 Jan 2027']);
  assert.deepEqual(rampPairs(a, b).map((p) => [p.strip, !!p.of[0], !!p.of[1]]), [['S1', true, false], ['S2', true, true], ['S3', false, true]]);
  assert.equal(heldWords(heldIn(a.figures.ramps, a.figures.ramps.strips[1], 'waste'), 'm3'), '2,500 kBCM');
  assert.equal(heldIn(a.figures.ramps, undefined, 'Coal'), 0);
  const left = (t) => ({ ...a, measures: { left: t } });
  assert.equal(wordsOf(leavesMore(left(280_000), left(350_000), 'West from B2')), ' West from B2 leaves 70,000 t more coal under its last ramps, so it has less to dig.');
  assert.deepEqual([leavesMore(left(5), left(5), 'A'), leavesMore(left(5), { ...a, figures: null, measures: null }, 'A')], [[], []]);
  const c = { runs: [a, b], differences: [], bridge: [] };
  assert.deepEqual(seriesNames(c), ["In ramps at the month's end: Coal"]);
  assert.deepEqual(monthsOf(c, "In ramps at the month's end: Coal").of[0], [100, 50]);
  assert.deepEqual(measuresFor({ blended: false, priced: false, ramped: true }).slice(-3), ['in_ramps', 'left', 'no_way_out']);
});
