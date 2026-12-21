// The equipment window's path table (decision 0131, S6b): a place split into a cell a level and joined back, lists turned
// round, a unit's lines numbered and moved, its order and changes in words. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { changesWords, joinPlace, keyWhere, linesOf, moveLine, nextLine, orderChoices, placeWithCell, splitPlace, turnedRound } from '../src/panels/pathLines.ts';

const LEVELS = ['Strip', 'Block', 'Seam'];

test('a place split by level, its range and the rest, whatever case its keys are in', () => {
  const cells = splitPlace('strip: 3-1; seam: U; area: North; range: r7; BLOCK: B02-B05', LEVELS);
  assert.deepEqual(cells.levels, { Strip: '3-1', Seam: 'U', Block: 'B02-B05' });
  assert.equal(cells.range, 'r7');
  assert.equal(cells.other, 'area: North');
  assert.deepEqual(splitPlace('', LEVELS), { levels: {}, range: '', other: '' });
});

test('joined back in the table order: levels, range, then the rest; * and empty cells left out', () => {
  assert.equal(joinPlace({ levels: { Seam: 'U', Strip: '1-3, 8', Block: '*' }, range: 'r7', other: 'area: North; thickness: < 2' }, LEVELS), 'strip: 1-3, 8; seam: U; range: r7; area: North; thickness: < 2');
  assert.equal(joinPlace({ levels: {}, range: '', other: '' }, LEVELS), '');
});

test('one cell changed keeps the others as they were', () => {
  const place = 'strip: S1; seam: U; area: North';
  assert.equal(placeWithCell(place, LEVELS, { level: 'Block' }, 'B3, B1-B2'), 'strip: S1; block: B3, B1-B2; seam: U; area: North');
  assert.equal(placeWithCell(place, LEVELS, { level: 'Strip' }, '*'), 'seam: U; area: North');
  assert.equal(placeWithCell(place, LEVELS, 'range', 'r2'), 'strip: S1; seam: U; range: r2; area: North');
  assert.equal(placeWithCell(place, LEVELS, 'other', ''), 'strip: S1; seam: U');
});

test('a list turned round: spans reversed and the list read back to front', () => {
  assert.equal(turnedRound('1-3'), '3-1');
  assert.equal(turnedRound('1-3, 8'), '8, 3-1');
  assert.equal(turnedRound('B02-B05'), 'B05-B02');
  assert.equal(turnedRound('S1, S3, S2'), 'S2, S3, S1');
  assert.equal(turnedRound('*'), '*');
  assert.equal(turnedRound(''), '');
});

test("a unit's lines in order, rows sharing a line together; a line moved renumbers them 1 to n", () => {
  const lines = linesOf([
    { row: 0, line: '2' },
    { row: 3, line: '1' },
    { row: 4, line: '2' },
    { row: 7, line: '5' },
  ]);
  assert.deepEqual(lines, [{ line: 1, rows: [3] }, { line: 2, rows: [0, 4] }, { line: 5, rows: [7] }]);
  assert.equal(nextLine(lines), 6);
  // Line 5 to the top: it becomes 1, the others 2 and 3.
  assert.deepEqual([...moveLine(lines, 2, 0).entries()].sort((a, b) => a[0] - b[0]), [[0, 3], [3, 2], [4, 3], [7, 1]]);
  // Line 1 down one.
  assert.deepEqual([...moveLine(lines, 0, 1).entries()].sort((a, b) => a[0] - b[0]), [[0, 1], [3, 2], [4, 1], [7, 3]]);
  assert.equal(nextLine([]), 1);
});

test('the order choices: along each strip, across the strips, or what is written', () => {
  assert.deepEqual(orderChoices(LEVELS, ''), [{ value: '', label: 'along each strip' }, { value: 'block, strip', label: 'across the strips' }]);
  assert.equal(orderChoices(LEVELS, 'Block,Strip').length, 2);
  assert.deepEqual(orderChoices(LEVELS, 'seam, strip').at(-1), { value: 'seam, strip', label: 'seam, strip' });
});

test('changes by hand in words, and a key read as its place', () => {
  assert.equal(changesWords('S2_B1 @ S2 › B1, S2_B2 @ S2 › B2', 'S1_B3 @ S1 › B3'), '+2 −1');
  assert.equal(changesWords('', ''), '');
  assert.equal(keyWhere('S2_B1 @ S2 › B1'), 'S2 › B1');
});
