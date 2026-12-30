// The frame's row (decision 0144): which groups stay on it and which fold into More. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { fitted } from '../src/workspace/frameFit.ts';

test('a row with room keeps every group, More taking none of it', () => {
  assert.equal(fitted([100, 200, 300], 600, 84), 3);
  assert.equal(fitted([], 0, 84), 0);
});

test('one px short, the last group folds and More has its room', () => {
  assert.equal(fitted([100, 200, 300], 599, 84), 2);
  // 100 + 200 leaves 83 of 383: More needs 84, so the second goes too.
  assert.equal(fitted([100, 200, 300], 383, 84), 1);
  assert.equal(fitted([100, 200, 300], 384, 84), 2);
});

test('a group too wide for the row folds, and so does every group after it, in order', () => {
  assert.equal(fitted([700, 50, 50], 600, 84), 0);
  assert.equal(fitted([100, 700, 50], 600, 84), 1);
});
