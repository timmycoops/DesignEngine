// The Groups card's plan (decision 0122, D2c): which leaf a block shows, each group's colour, the blocks in plan or as a
// grid, what a box picks, and the parameter columns a cell may name. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { blockSaid, blocksIn, colouring, MADE_COLOURS, paramColumns, pickSaid, planBoxes, shownLeaves, stripsOf } from '../src/panels/scheduleGroups.ts';

/** Two strips of three blocks, seams U over L: a leaf a seam, U first. Area: S1 North (row 1), S2 South (row 2) but
 * S2 B3 L, which no row fits. Mining group: every 2 along each strip (row 3), B1-B2 and B3. */
function view() {
  const blocks = [];
  const leaf_block = [];
  const leaf_horizon = [];
  for (const s of ['S1', 'S2']) {
    for (const b of ['B1', 'B2', 'B3']) {
      blocks.push([s, b]);
      leaf_block.push(blocks.length - 1, blocks.length - 1);
      leaf_horizon.push(0, 1);
    }
  }
  const area = leaf_block.map((b) => (b < 3 ? 0 : 1));
  const areaRow = leaf_block.map((b) => (b < 3 ? 1 : 2));
  areaRow[11] = 0;
  const mining = leaf_block.map((b) => (b % 3 === 2 ? 1 : 0));
  return {
    levels: ['Strip', 'Block', 'Seam'],
    strip: 0,
    block: 1,
    blocks,
    extents: blocks.map(() => null),
    leaf_block,
    horizons: ['U', 'L'],
    leaf_horizon,
    groupings: [
      { name: 'Area', groups: ['North', 'South', 'B3'], leaf_group: area.map((g, i) => (i === 11 ? 2 : g)), leaf_row: areaRow, made: false, counts: [2, 11, 1] },
      { name: 'Mining group', groups: ['B1-B2', 'B3'], leaf_group: mining, leaf_row: leaf_block.map(() => 3), made: true, counts: [4, 12, 0] },
    ],
    row_leaves: [6, 5, 12],
    strings: [],
    refused: null,
  };
}

test('a block shows its first leaf at the horizon picked, else its first', () => {
  const v = view();
  assert.deepEqual(shownLeaves(v, null), [0, 2, 4, 6, 8, 10]);
  assert.deepEqual(shownLeaves(v, 1), [1, 3, 5, 7, 9, 11]);
  assert.deepEqual(stripsOf(v), { strip: [0, 0, 0, 1, 1, 1], along: [0, 1, 2, 0, 1, 2], strips: ['S1', 'S2'] });
});

test('named groups take a colour each; a leaf no row fits takes none', () => {
  const c = colouring(view(), view().groupings[0]);
  assert.equal(c.count, 3);
  assert.equal(c.leaf[0], 0);
  assert.equal(c.leaf[6], 1);
  assert.equal(c.leaf[11], -1);
  assert.deepEqual(c.legend, [
    { name: 'North', colour: 0, leaves: 6 },
    { name: 'South', colour: 1, leaves: 5 },
  ]);
  assert.equal(c.said, '2 groups, 1 leaves left to their block');
});

test('twenty groups named by hand are twenty colours, none come round again', () => {
  const v = view();
  const many = { ...v.groupings[0], groups: Array.from({ length: 20 }, (_, k) => `G${k}`), leaf_group: v.leaf_block.map((_, i) => (i === 0 ? 19 : 0)), leaf_row: v.leaf_block.map(() => 1) };
  assert.deepEqual([colouring(v, many).leaf[0], colouring(v, many).count], [19, 20]);
});

test('made groups take colours in turn along a strip, each strip one on, so neighbours differ both ways', () => {
  const c = colouring(view(), view().groupings[1]);
  assert.equal(c.count, MADE_COLOURS);
  // S1: B1-B2 first (0), B3 second (1); S2 starts one on: B1-B2 (1), B3 (2); spread over the ramp as 0, 4, 1 …
  assert.deepEqual([c.leaf[0], c.leaf[2], c.leaf[4], c.leaf[6], c.leaf[10]], [0, 0, 4, 4, 1]);
  assert.notEqual(c.leaf[0], c.leaf[6], 'the first groups of strips side by side differ');
  assert.equal(c.said, '4 groups over 2 strips');
});

test('without solids the blocks are a grid of strips across and blocks down; a box picks what it touches', () => {
  const p = planBoxes(view());
  assert.equal(p.inPlan, false);
  assert.deepEqual(p.boxes[4], [1, -2, 2, -1]);
  assert.deepEqual(p.bounds, [0, -3, 2, 0]);
  assert.deepEqual(blocksIn(p.boxes, [0.5, -0.5, 1.5, -1.5]), [0, 1, 3, 4]);
  const v = { ...view(), extents: view().blocks.map((_, k) => (k === 0 ? [100, 200, 150, 260] : null)) };
  const q = planBoxes(v);
  assert.equal(q.inPlan, true);
  assert.deepEqual(q.bounds, [100, 200, 150, 260]);
  assert.equal(q.boxes[1], null);
});

test('a block says its groups and the rows that set them; a pick says its strips', () => {
  const v = view();
  assert.equal(blockSaid(v, 5, 11), 'S2 › B3 › L · Area: its own block (no row fits) · Mining group B3 (row 3)');
  assert.equal(blockSaid(v, 0, 0), 'S1 › B1 › U · Area North (row 1) · Mining group B1-B2 (row 3)');
  assert.equal(pickSaid(v, [0, 1, 4]), '3 blocks on 2 strips (S1 to S2)');
  assert.equal(pickSaid(v, [2]), '1 block on strip S1');
});

test('the parameter columns a cell may name, numbers alone where a number is wanted', () => {
  const params = [{ name: 'Area settings', filters: ['Area'], columns: [{ name: 'n', unit: 'blocks', numbers: true }, { name: 'hold', unit: '', numbers: false }] }];
  assert.deepEqual(paramColumns(params, true), ['Area settings › n']);
  assert.deepEqual(paramColumns(params, false), ['Area settings › n', 'Area settings › hold']);
});
