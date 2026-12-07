// Right-click on the table (decision 0121, decision 8): the nodes across sorted by a field, fields hidden and shown
// again, a field's row copied for Excel, a node's key as Find reads it, and the sort and hidden fields kept with the
// project. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { columnsSorted, fieldRows, fieldRowTsv, findNode, nodeKey } from '../src/panels/reservesTable.ts';
import { LOOK, lookRead, lookToKeep } from '../src/panels/tableLook.ts';

// Strip 3's blocks across, B2 opened to its seams, then the total.
const columns = [
  { depth: 1, label: 'B1' },
  { depth: 1, label: 'B2' },
  { depth: 2, label: 'U' },
  { depth: 2, label: 'L' },
  { depth: 1, label: 'B3' },
  { depth: 1, label: 'B4' },
  { depth: 0, label: 'Total' },
];
const order = [0, 1, 2, 3, 4, 5, 6];
// ROM tonnes: B1 120, B2 340 (U 300, L 40), B3 none, B4 90, total 550.
const tonnes = [120, 340, 300, 40, null, 90, 550];

test('the nodes across sorted by a field: largest first, the opened seams kept with their block, no value last, the total last', () => {
  assert.deepEqual(columnsSorted(columns, order, tonnes, true), [1, 2, 3, 0, 5, 4, 6]);
});

test('smallest first, a node with no value still last', () => {
  assert.deepEqual(columnsSorted(columns, order, tonnes, false), [5, 0, 1, 2, 3, 4, 6]);
});

test('equal values keep the table order, and the total left out stays out', () => {
  const even = [10, 10, 5, 5, 10, 10, 40];
  assert.deepEqual(columnsSorted(columns, [0, 1, 2, 3, 4, 5], even, true), [0, 1, 2, 3, 4, 5]);
});

const field = (column, values) => {
  const parts = column.split('\\');
  return { column, folders: parts.slice(0, -1), name: parts[parts.length - 1], unit: 't', values, words: null };
};
const breakdown = {
  levels: ['Strip', 'Block'],
  node: ['3'],
  columns: [],
  hidden: 0,
  fields: [field('Insitu\\Coal\\tonnes', [1]), field('Insitu\\Coal\\as', [12]), field('ROM\\Coal\\tonnes', [2]), field('ROM\\Coal\\as', [14])],
};
const keys = (rows) => rows.filter((r) => r.kind === 'field').map((r) => r.key);

test('a field hidden from its right-click is off the table; its folder is still there', () => {
  const rows = fieldRows(breakdown, true, new Set(), new Set(['ROM\\Coal\\as']));
  assert.deepEqual(keys(rows), ['Insitu\\Coal\\tonnes', 'Insitu\\Coal\\as', 'ROM\\Coal\\tonnes']);
  assert.ok(rows.some((r) => r.kind === 'folder' && r.key === 'ROM\\Coal'));
  // Shown again: every field back.
  assert.equal(keys(fieldRows(breakdown, true, new Set())).length, 4);
});

test("a field's row copied: the headings, then its label and values, tab between, for Excel", () => {
  assert.equal(fieldRowTsv('tonnes t', ['B1', 'B2', 'Total'], ['120', '340', '460']), '\tB1\tB2\tTotal\ntonnes t\t120\t340\t460\n');
});

test("a node's key is its level values, and Find reads it back to the node", () => {
  const tree = { path: [], children: [{ path: ['3'], children: [{ path: ['3', 'B7'], children: [{ path: ['3', 'B7', 'M'], children: [] }] }] }] };
  assert.equal(nodeKey(['3', 'B7', 'M']), '3 B7 M');
  assert.deepEqual(findNode(tree, nodeKey(['3', 'B7', 'M'])), ['3', 'B7', 'M']);
});

test('the sort and the hidden fields are kept with the project and read back; a table opens unsorted with none hidden', () => {
  assert.equal(LOOK.sort, null);
  assert.deepEqual(LOOK.hidden, []);
  const look = { ...LOOK, sort: { field: 'ROM\\Coal\\tonnes', down: false }, hidden: ['ROM\\Coal\\as'] };
  const kept = lookToKeep(look);
  assert.deepEqual(kept, { sort: { field: 'ROM\\Coal\\tonnes', down: false }, hidden: ['ROM\\Coal\\as'] });
  assert.deepEqual(lookRead(JSON.parse(JSON.stringify(kept))), look);
  // What it can't read is left as a table opens.
  const bad = lookRead({ sort: { field: 3 }, hidden: 'ROM' });
  assert.equal(bad.sort, null);
  assert.deepEqual(bad.hidden, []);
});
