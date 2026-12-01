// A table's ranges in the app (decision 0113, workstream 3b): their names in filter words, the tree to pick nodes in,
// and a grid asked to show one. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { askGrid, namesIn, nodeKey, onGridAsk, onlyRange, pickTree, placeOf, rangeAlone, takeGridAsk, withRanges } from '../src/panels/ranges.ts';

const ranges = [
  { id: '0123abcd', name: 'East' },
  { id: '4567ef01', name: 'Near coal' },
];

test('a range named by id reads by its name; one not on the table stays as written', () => {
  assert.deepEqual(namesIn({ range: '0123abcd, 4567ef01', seam: 'U' }, ranges), { range: 'East, Near coal', seam: 'U' });
  assert.deepEqual(namesIn({ Range: 'gone' }, ranges), { range: 'gone' });
  assert.deepEqual(namesIn(undefined, ranges), {});
});

test('a filter of one range alone is that range; anything more is words to save as one', () => {
  assert.equal(rangeAlone(onlyRange('East')), 'East');
  assert.equal(rangeAlone({ range: 'East, West' }), null);
  assert.equal(rangeAlone({ range: 'East', seam: 'U' }), null);
  assert.equal(rangeAlone({ strip: '1-3' }), null);
});

test("the filter box offers the table's ranges as a level offers its words", () => {
  const rows = withRanges([{ strip: 1 }, { strip: 2 }], ranges);
  assert.equal(rows.length, 4);
  assert.deepEqual(rows.slice(2), [{ range: 'East' }, { range: 'Near coal' }]);
});

test('the tree to pick from follows the levels, each node keyed as the engine reads a picked node', () => {
  const rows = [
    { pit: 'Pit', strip: 1, block: 'B1', seam: 'U' },
    { pit: 'Pit', strip: 1, block: 'B1', seam: 'L' },
    { pit: 'Pit', strip: 2, block: 'B1', seam: 'U' },
    { pit: 'Pit', strip: 2, block: '', seam: 'U' },
  ];
  const tree = pickTree(rows, ['pit', 'strip', 'block', 'seam']);
  assert.equal(tree.length, 1);
  const [pit] = tree;
  assert.deepEqual([pit.word, pit.leaves, pit.key], ['Pit', 4, 'Pit @ Pit']);
  assert.deepEqual(pit.children.map((c) => [c.word, c.leaves]), [['1', 2], ['2', 2]]);
  const b1 = pit.children[0].children[0];
  assert.equal(b1.key, 'B1 @ Pit › 1 › B1');
  assert.deepEqual(b1.children.map((c) => c.word), ['U', 'L']);
  assert.equal(pit.children[1].children.length, 1, 'a leaf missing its block ends at its strip');
  assert.equal(nodeKey(['Pit', '3']), '3 @ Pit › 3');
  assert.deepEqual(placeOf('3_B1 @ Pit › 3 › B1'), ['Pit', '3', 'B1']);
});

test("the grid's ask is taken once, by its own table", () => {
  let heard = 0;
  const off = onGridAsk(() => heard++);
  askGrid({ table: 'base', when: onlyRange('East'), then: 'isolate' });
  assert.equal(heard, 1);
  assert.equal(takeGridAsk('other'), null);
  assert.deepEqual(takeGridAsk('base'), { table: 'base', when: { range: 'East' }, then: 'isolate' });
  assert.equal(takeGridAsk('base'), null);
  off();
});
