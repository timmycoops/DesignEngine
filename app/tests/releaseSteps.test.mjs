// The release logic on the app's side (decision 0134): the view read from its bytes, what stands on a step, the clock's
// bars, what each line says it adds, and which of a block's tasks is shown.
import assert from 'node:assert/strict';
import test from 'node:test';
import { doneBefore, lineAdds, lineGaps, placesOf, readRelease, standing, stepBars } from '../src/panels/releaseSteps.ts';
import { pairAt } from '../src/viewport/playMotion.ts';

test('the view comes back from its bytes: four lists, the rest as JSON, five lengths', () => {
  const lists = [[5, 6], [0, 2, 3], [0, 1, 2], [0, 1, 0]];
  const json = new TextEncoder().encode(JSON.stringify({ steps: 3, ids: ['a', 'é'], released: [[1, 0, 1], [0, 1, 0]] }));
  const flat = lists.flat();
  const bytes = new Uint8Array(4 * flat.length + json.length + 20);
  const at = new DataView(bytes.buffer);
  flat.forEach((x, k) => at.setUint32(4 * k, x, true));
  bytes.set(json, 4 * flat.length);
  [...lists.map((l) => l.length), json.length].forEach((x, k) => at.setUint32(bytes.length - 20 + 4 * k, x, true));
  const v = readRelease(bytes.buffer);
  assert.deepEqual([v.leaf, v.leaf_from, v.step, v.process].map((l) => [...l]), lists);
  assert.deepEqual([v.steps, v.ids], [3, ['a', 'é']]);
});

test('a strip of three blocks and two seams, 1, 2, 2, 1 released: on each step what is out, done and to come adds to 6', () => {
  const released = [[1, 2, 2, 1]];
  const before = doneBefore(released);
  assert.deepEqual(before, [[0, 1, 3, 5, 6]]);
  assert.deepEqual([0, 1, 2, 3, 4].map((s) => standing(released, before, 6, s)).map((x) => [x.released, x.done, x.waiting]), [[1, 0, 5], [2, 1, 3], [2, 3, 1], [1, 5, 0], [0, 6, 0]]);
  assert.deepEqual(stepBars(released, 4), [0.5, 1, 1, 0.5]);
  assert.deepEqual(stepBars(released, 4, 2), [1, 1]);
});

test('each line says what it adds: all needed, some, none and by which lines, or nothing to leave out', () => {
  const line = (over) => ({ row: null, name: 'along the strip', says: '', on: true, links: true, left_out: false, made: 0, needed: 0, gaps: { up: 0, down: 0, groups: 0, unplaced: 0 }, set: '', by: [], ...over });
  const lines = [line({ row: 1 }), line({ row: 3 }), line({ row: 4 })];
  const says = (over) => lineAdds(line(over), lines);
  assert.equal(says({ made: 7, needed: 7 }), '7 links, all needed');
  assert.equal(says({ made: 1, needed: 1 }), '1 link, needed');
  assert.equal(says({ made: 1200, needed: 28 }), '1,200 links, 28 needed');
  assert.equal(says({ made: 1, by: [1] }), 'adds nothing: its link is covered by line 3');
  assert.equal(says({ made: 9, by: [2, 0, 1] }), 'adds nothing: its 9 links are covered by lines 1, 3 and 4');
  assert.equal(says({}), 'makes no links');
  assert.equal(says({ left_out: true }), 'left out');
  assert.equal(says({ on: false }), 'switched off');
  assert.equal(says({ links: false, name: 'hold, row 2' }), 'a date, so it moves no step');
  assert.equal(says({ links: false, name: 'blast unit' }), 'makes its tasks, so it is always read');
  const gaps = (over) => lineGaps({ up: 0, down: 0, groups: 0, unplaced: 0, ramp: 0, loops: 0, bare: 0, ...over });
  assert.deepEqual(gaps({}), []);
  assert.deepEqual(gaps({ up: 1 }), ['1 block without what it finishes: the next one up stands for it']);
  assert.deepEqual(gaps({ loops: 1, bare: 2 }), ["1 link left out: with the other lines they'd go round in a loop, and the other lines come first", '2 pieces with no bench, so nothing keeps them level']);
  assert.deepEqual(gaps({ down: 2, groups: 1, unplaced: 3 }), ['2 blocks without what waits: the next one down waits for it', '1 time a strip has no such group: the nearest stands for it', '3 blocks passed over: nothing says what is above or below there']);
});

test('released blocks are gone round by place: three along a strip then two on another, a far one last; many places are gathered into few', () => {
  const points = [500, 500, 5000, 0, 0, 0, 100, 0, 200, 0, 500, 600];
  assert.deepEqual(placesOf(points, 100).map((p) => [...p].sort()), [[2, 3, 4], [0, 5], [1]]);
  assert.deepEqual(placesOf([], 100), []);
  const strip = Array.from({ length: 40 }, (_, k) => [k * 1000, 0]).flat();
  const places = placesOf(strip, 100);
  assert.ok(places.length <= 9 && places.length > 0, String(places.length));
  assert.equal(places.flat().length, 40, 'none left out');
});

test('of a block drilled, blasted, dug and mined on steps 1, 4, 5 and 9, the task released on the step is the one shown, forward or back', () => {
  // Another block's two tasks come first in the list.
  const starts = [0, 1, 1, 4, 5, 9];
  const at = (now, was = 2) => pairAt(starts, 2, 6, now, was);
  assert.deepEqual([0, 1, 3, 4, 5, 8, 9, 12].map((s) => at(s)), [2, 2, 2, 3, 4, 4, 4, 4], 'the last two stay once the third is out');
  // From wherever it was last.
  for (const was of [2, 3, 4]) assert.deepEqual([0, 4, 5, 9].map((s) => at(s, was)), [2, 3, 4, 4]);
});
