// The narrow Parameters sheet (Tim, 8 December, beside the prototype): a parameter table read a row at a time, its
// values typed and laid back on it. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { changedValues, paramLabel, rowLabel, valuesRow, withValues } from '../src/panels/parameterRows.ts';

const table = {
  filters: ['material', 'seam'],
  columns: [{ name: 'roof_loss', unit: 'm' }, { name: 'mrom', unit: '%' }, { name: 'discard', text: true }],
  rows: [
    { when: { material: 'waste', seam: '*' }, values: { mrom: 0 } },
    { when: { material: 'coal', seam: '*' }, values: { roof_loss: 0.1, mrom: 10 } },
    { when: { material: 'coal', seam: 'U' }, values: { roof_loss: 0.2 } },
  ],
};

test('a parameter reads in words', () => {
  assert.equal(paramLabel('roof_loss'), 'Roof loss');
  assert.equal(paramLabel('mrom'), 'Mrom');
});

test('a row is named by what it is for, any seam left unsaid', () => {
  assert.deepEqual(table.rows.map((r) => rowLabel(table, r)), ['waste', 'coal', 'coal · U']);
  assert.equal(rowLabel({ filters: [], columns: [], rows: [] }, { values: {} }), 'every row');
});

test('the sheet opens on the row giving the most values', () => {
  assert.equal(valuesRow(table), 1);
});

test('only typed values that differ are changes', () => {
  const typed = new Map([['1|roof_loss', '0.1'], ['1|mrom', '12'], ['0|roof_loss', '']]);
  assert.deepEqual(changedValues(table, typed), ['1|mrom']);
});

test('typed values laid on the table: a number, a blank taken out, a word kept, the rest as they were', () => {
  const typed = new Map([['1|mrom', '12'], ['2|roof_loss', ''], ['1|discard', 'parting']]);
  const next = withValues(table, typed);
  assert.deepEqual(next.rows[1].values, { roof_loss: 0.1, mrom: 12, discard: 'parting' });
  assert.deepEqual(next.rows[2].values, {});
  assert.deepEqual(next.rows[0], table.rows[0]);
  assert.equal(table.rows[1].values.mrom, 10, 'the table read is left as it was');
});

test('a word in a number column is refused, the parameter named', () => {
  assert.equal(withValues(table, new Map([['1|roof_loss', 'lots']])), 'Roof loss takes a number, not “lots”');
});
