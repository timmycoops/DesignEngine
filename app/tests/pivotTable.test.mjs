// The pivot table under Analyse (decision 0121, decision 10): the levels and field it opens on, the
// chart it goes under (0149), the page's sentence, and its copy for Excel.
import assert from 'node:assert/strict';
import test from 'node:test';
import { pivotAskOf, pivotField, pivotLead, pivotLevels, pivotTsv } from '../src/panels/pivotTable.ts';

const LEVELS = ['pit', 'strip', 'block', 'seam', 'bench'];

test('it opens on seams down and strips across, under any pick that leaves both open', () => {
  assert.deepEqual(pivotLevels(LEVELS, [], 'seam'), { down: 'seam', across: 'strip' });
  assert.deepEqual(pivotLevels(LEVELS, ['Pit', '3'], 'seam'), { down: 'seam', across: 'block' }, 'a strip picked: its blocks across');
  assert.deepEqual(pivotLevels(['pit', 'stage', 'bench'], []), { down: 'bench', across: 'pit' });
  assert.deepEqual(pivotLevels(LEVELS, ['Pit', '3', 'B7', 'M'], 'seam'), { down: 'seam', across: 'strip' }, 'one level left open: from all the levels');
  // One seam test everywhere (decision 0129, workstream 3): a seam level is seam or horizon, in any case.
  assert.deepEqual(pivotLevels(['strip', 'Seam', 'bench'], [], 'Seam'), { down: 'Seam', across: 'strip' });
  assert.deepEqual(pivotLevels(['strip', 'block', 'Ply', 'bench'], [], 'Ply'), { down: 'Ply', across: 'strip' }, 'the seam whatever it is called');
});

test('the field it opens on: ROM coal tonnes, else the first that adds up, whatever a model calls it', () => {
  const f = (name, adds_up) => ({ name, adds_up });
  assert.equal(pivotField([f('Imported\\Waste\\volume', true), f('ROM\\Coal\\as', false), f('ROM\\Coal\\tonnes', true)]), 'ROM\\Coal\\tonnes');
  assert.equal(pivotField([f('grade', false), f('ore_t', true)]), 'ore_t');
  assert.equal(pivotField([f('grade', false)]), 'grade');
  assert.equal(pivotField([]), '');
});

test('the pivot under a chart of bars: what it is stacked by down, what it goes along across, and the chart’s own leaves', () => {
  const bars = { id: 'x', name: 'x', kind: 'bars', fields: ['t'], along: 'strip', by: 'seam', when: { strip: '1-2' } };
  assert.deepEqual(pivotAskOf(bars), { node: [], down: 'seam', across: 'strip', field: 't', when: { strip: '1-2' } });
  assert.equal(pivotAskOf({ ...bars, by: undefined }).down, '', 'not stacked: the totals across alone');
  assert.equal(pivotAskOf({ ...bars, by: 'strip' }).down, '');
  assert.equal(pivotAskOf({ ...bars, kind: 'line' }), null);
});

const P = { field: 'ROM\\Coal\\tonnes', unit: 't', adds_up: true, node: [], down: 'seam', across: 'strip', rows: ['U', 'L'], columns: ['1', '2'], cells: [[800_000, 400_000], [1_100_000, 200_000]], leaves_in: [[1, 1], [1, 1]], row_totals: [1_200_000, 1_300_000], column_totals: [1_900_000, 600_000], total: 2_500_000, leaves: 4, said: [] };
const said = (p) => pivotLead({ ...P, ...p }).map((s) => s.words).join('');

test('the page opens with the place that has the most and the largest share, or where a quality is highest and lowest', () => {
  // 1.9 of 2.5 Mt in strip 1; seam L 1.3 of 2.5 is 52 %.
  assert.equal(said({}), 'Strip 1 has the most ROM coal tonnes, 1.90 Mt of 2.50 Mt. Seam L has 52 % of it all.');
  assert.equal(said({ rows: [], cells: [], row_totals: [] }), 'Strip 1 has the most ROM coal tonnes, 1.90 Mt of 2.50 Mt.');
  assert.equal(said({ rows: [], row_totals: [], columns: ['1'], column_totals: [2_500_000] }), 'Strip 1 has 2.50 Mt of ROM coal tonnes.');
  assert.equal(said({ rows: [], row_totals: [], column_totals: [1_250_000, 1_250_000] }), 'ROM coal tonnes comes to 2.50 Mt.');
  assert.equal(said({ field: 'ROM\\Coal\\ash', unit: '%', adds_up: false, column_totals: [12.5, 15], total: 13.1 }), 'ROM coal ash is 13.10 % over them all, highest in Strip 2 at 15.00 % and lowest in Strip 1 at 12.50 %.');
  assert.equal(said({ total: null, column_totals: [null, null] }), 'Nothing here has ROM coal tonnes.');
  // Something that takes away from the whole gives no share.
  assert.doesNotMatch(said({ row_totals: [-100_000, 2_600_000] }), /of it all/);
});

test('the copy for Excel: corner, positions across and Total; a row a position, an empty cell blank, Total last', () => {
  const p = { field: 'ROM\\Coal\\tonnes', unit: 't', adds_up: true, node: [], down: 'seam', across: 'strip', rows: ['U', 'M'], columns: ['1', '2'], cells: [[10, null], [5.5, 4]], leaves_in: [[1, 0], [1, 1]], row_totals: [10, 9.5], column_totals: [15.5, 4], total: 19.5, leaves: 3, said: [] };
  assert.equal(pivotTsv(p), 'seam \\ strip\t1\t2\tTotal\nU\t10\t\t10\nM\t5.5\t4\t9.5\nTotal\t15.5\t4\t19.5\n');
});
