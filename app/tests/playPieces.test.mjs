// When a piece of a tile can show while a schedule plays: known answers on boxes laid out by hand.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { openFrom, pieceGone, pieceSpan } from '../src/viewport/playPieces.ts';

const box = (x, y, z) => [x, x + 10, y, y + 10, z, z + 5];

test('a solid opens when it or one touching it starts, not one across a gap', () => {
  // Three in a row, touching; one 1 m past the third; one under the first, meeting the second along an edge, which counts.
  const boxes = [box(0, 0, 0), box(10, 0, 0), box(20, 0, 0), box(31, 0, 0), box(0, 0, -5)];
  assert.deepEqual([...openFrom(boxes, [-1, 40, 90, 7, 12])], [12, 12, 40, 7, 12]);
});

test('against every pair looked at, on 400 boxes', () => {
  let seed = 7;
  const next = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const boxes = Array.from({ length: 400 }, () => { const [x, y, z] = [next() * 200, next() * 200, next() * 40]; return [x, x + next() * 30, y, y + next() * 30, z, z + next() * 10]; });
  const starts = boxes.map(() => (next() < 0.3 ? -1 : Math.round(next() * 1000)));
  const meets = (a, b) => [0, 2, 4].every((k) => a[k] <= b[k + 1] + 0.05 && b[k] <= a[k + 1] + 0.05);
  const want = boxes.map((a) => Math.min(Infinity, ...boxes.flatMap((b, j) => (starts[j] >= 0 && meets(a, b) ? [starts[j]] : []))));
  assert.deepEqual([...openFrom(boxes, starts)], want);
});

test('a piece goes when its last solid is dug, at least the shortest showing on, and its glow over', () => {
  const span = pieceSpan([0, 2], [5, 1, 9], [10, 99, 30], [20, 100, 32]);
  assert.deepEqual(span, { opens: 5, lastStart: 30, lastFinish: 32 });
  assert.equal(pieceGone(span, 31.9, 0, 0), false);
  assert.equal(pieceGone(span, 32, 0, 0), true);
  assert.equal(pieceGone(span, 36, 5, 3), false, 'shown 5 h at the least, then 3 h of glow: 38');
  assert.equal(pieceGone(span, 38, 5, 3), true);
  assert.equal(pieceGone(pieceSpan([0, 1], [5, 1], [10, 0], [20, Infinity]), 1e9, 0, 0), false, 'one never dug keeps it');
  assert.equal(pieceGone(pieceSpan([], [], [], []), 1e9, 0, 0), false, 'a piece of no solids isn’t gone');
});
