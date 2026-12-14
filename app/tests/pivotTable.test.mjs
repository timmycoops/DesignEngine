// The pivot table under Analyse (decision 0121, decision 10): the levels and field it opens on, a pick kept where it
// still fits, and its copy for Excel.
import assert from 'node:assert/strict';
import test from 'node:test';
import { pivotField, pivotFields, pivotLevels, pivotPickFor, pivotTsv } from '../src/panels/pivotTable.ts';

const LEVELS = ['pit', 'strip', 'block', 'seam', 'bench'];
const field = (column, words = null) => ({ column, folders: column.split('\\').slice(0, -1), name: column.split('\\').pop(), unit: 't', values: [], words });
const FIELDS = [field('Imported\\Waste\\volume'), field('Working section\\name', []), field('ROM\\Coal\\tonnes'), field('ROM\\Coal\\as')];

test('it opens on seams down and strips across, under any pick that leaves both open', () => {
  assert.deepEqual(pivotLevels(LEVELS, []), { down: 'seam', across: 'strip' });
  assert.deepEqual(pivotLevels(LEVELS, ['Pit', '3']), { down: 'seam', across: 'block' }, 'a strip picked: its blocks across');
  assert.deepEqual(pivotLevels(['pit', 'stage', 'bench'], []), { down: 'bench', across: 'pit' });
  assert.deepEqual(pivotLevels(LEVELS, ['Pit', '3', 'B7', 'M']), { down: 'seam', across: 'strip' }, 'one level left open: from all the levels');
  // One seam test everywhere (decision 0129, workstream 3): a seam level is seam or horizon, in any case.
  assert.deepEqual(pivotLevels(['strip', 'Seam', 'bench'], []), { down: 'Seam', across: 'strip' });
  assert.deepEqual(pivotLevels(['strip', 'block', 'Horizon', 'bench'], []), { down: 'Horizon', across: 'strip' });
});

test('only fields of numbers, ROM coal tonnes first where the table has it', () => {
  assert.deepEqual(pivotFields(FIELDS).map((f) => f.column), ['Imported\\Waste\\volume', 'ROM\\Coal\\tonnes', 'ROM\\Coal\\as']);
  assert.equal(pivotField(FIELDS), 'ROM\\Coal\\tonnes');
  assert.equal(pivotField([FIELDS[1], FIELDS[3]]), 'ROM\\Coal\\as');
  assert.equal(pivotField([FIELDS[1]]), '');
});

test('a pick kept where the table still has its levels and field, else what it opens on', () => {
  const kept = { down: 'bench', across: 'block', field: 'ROM\\Coal\\as' };
  assert.deepEqual(pivotPickFor(LEVELS, [], FIELDS, kept), kept);
  assert.deepEqual(pivotPickFor(LEVELS, [], FIELDS, null), { down: 'seam', across: 'strip', field: 'ROM\\Coal\\tonnes' });
  assert.deepEqual(pivotPickFor(['pit', 'strip', 'seam'], [], FIELDS, { down: 'bench', across: 'strip', field: 'Gone\\x' }), { down: 'seam', across: 'strip', field: 'ROM\\Coal\\tonnes' });
  assert.deepEqual(pivotPickFor(LEVELS, [], FIELDS, { ...kept, field: 'Working section\\name' }).field, 'ROM\\Coal\\tonnes', 'never a field of words');
});

test('the copy for Excel: corner, positions across and Total; a row a position, an empty cell blank, Total last', () => {
  const p = { field: 'ROM\\Coal\\tonnes', unit: 't', adds_up: true, node: [], down: 'seam', across: 'strip', rows: ['U', 'M'], columns: ['1', '2'], cells: [[10, null], [5.5, 4]], leaves_in: [[1, 0], [1, 1]], row_totals: [10, 9.5], column_totals: [15.5, 4], total: 19.5, leaves: 3, said: [] };
  assert.equal(pivotTsv(p), 'seam \\ strip\t1\t2\tTotal\nU\t10\t\t10\nM\t5.5\t4\t9.5\nTotal\t15.5\t4\t19.5\n');
});
