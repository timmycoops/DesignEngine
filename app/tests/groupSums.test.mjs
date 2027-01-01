import assert from 'node:assert/strict';
import test from 'node:test';
import { groupsLead } from '../src/panels/groupSums.ts';
import { wordsOf } from '../src/panels/truckSums.ts';

test('each grouping says how it splits the leaves', () => {
  const g = (name, groups, leaf_group, left = 0) => ({ name, groups, leaf_group, counts: [groups.length, leaf_group.length - left, left] });
  // 48 leaves: 24 and 24; then 12 groups of 4.
  const area = g('Area', ['North', 'South'], Array.from({ length: 48 }, (_, i) => (i < 24 ? 0 : 1)));
  const mining = g('Mining group', Array.from({ length: 12 }, (_, i) => `G${i}`), Array.from({ length: 48 }, (_, i) => i % 12));
  assert.equal(wordsOf(groupsLead([area, mining], 48)), 'Area splits the 48 leaves into North and South, 24 each. Mining group splits them into 12.');
  // 30, 12 and 6 left.
  const uneven = g('Area', ['North', 'South'], Array.from({ length: 48 }, (_, i) => (i < 30 ? 0 : i < 42 ? 1 : -1)), 6);
  assert.equal(wordsOf(groupsLead([uneven], 48)), 'Area splits the 48 leaves into North, 30 and South, 12, with 6 left to their blocks.');
  assert.equal(wordsOf(groupsLead([], 48)), 'No groups yet, so each block is a group of its own.');
});
