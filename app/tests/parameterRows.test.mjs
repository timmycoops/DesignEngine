// The words round a parameter's grid (decision 0157): its columns by name, what a picked block takes and from which row,
// and the list in its folders. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { firstRow, inFolders, paramLabel, sizeWords, tableOwning, takenBy } from '../src/panels/parameterRows.ts';

test('a parameter reads in words', () => {
  assert.equal(paramLabel('roof_loss'), 'Roof loss');
  assert.equal(paramLabel('mrom'), 'Mrom');
});

test('what a picked block takes is gathered by the row that gives it, and what nothing gives is said', () => {
  // The agreed drawing: roof and edge from the row for strips 4-6, floor from Everywhere as the rows above leave it blank.
  const columns = [{ name: 'roof_loss', unit: 'm' }, { name: 'floor_loss', unit: 'm' }, { name: 'edge_loss', unit: 'm' }, { name: 'note', unit: '' }];
  const from = {
    roof_loss: { value: '0.20', from: 'Seam L, strips 4-6', elsewhere: false, below: false },
    floor_loss: { value: '0.10', from: 'Everywhere', elsewhere: false, below: true },
    edge_loss: { value: '0.10', from: 'Seam L, strips 4-6', elsewhere: false, below: false },
  };
  assert.deepEqual(takenBy(columns, (c) => from[c] ?? null), {
    taken: [
      { from: 'Seam L, strips 4-6', elsewhere: false, below: false, values: [{ label: 'Roof loss', value: '0.20', unit: 'm' }, { label: 'Edge loss', value: '0.10', unit: 'm' }] },
      { from: 'Everywhere', elsewhere: false, below: true, values: [{ label: 'Floor loss', value: '0.10', unit: 'm' }] },
    ],
    none: ['Note'],
  });
});

test('the list goes in its folders, those in none first, the order within kept', () => {
  const list = [{ name: 'Losses', folder: 'Reserves' }, { name: 'Loader rates', folder: 'Equipment' }, { name: 'Notes', folder: null }, { name: 'Moisture', folder: ' Reserves ' }];
  assert.deepEqual(inFolders(list).map((f) => [f.folder, f.items.map((o) => o.name)]), [['', ['Notes']], ['Equipment', ['Loader rates']], ['Reserves', ['Losses', 'Moisture']]]);
});

test("a parameter's size in words", () => {
  assert.equal(sizeWords(3, 3), '3 rows · 3 columns');
  assert.equal(sizeWords(1, 1), '1 row · 1 column');
});

test('a new parameter starts as one column and a blank row for everywhere', () => {
  assert.deepEqual(firstRow(' distance ', 'km'), { filters: [], columns: [{ name: 'distance', unit: 'km' }], rows: [{ when: {}, values: {} }] });
  assert.deepEqual(firstRow('factor', ' ').columns, [{ name: 'factor' }]);
});

test('a copy belongs to the table its original does, and only to a table', () => {
  const objects = [{ id: 't', kind: 'table' }, { id: 's', kind: 'schedule' }];
  assert.equal(tableOwning({ attributes: { owner: 't' } }, objects), 't');
  assert.equal(tableOwning({ attributes: { owner: 's' } }, objects), null);
  assert.equal(tableOwning({ attributes: { owner: 'gone' } }, objects), null);
  assert.equal(tableOwning({ attributes: {} }, objects), null);
});
