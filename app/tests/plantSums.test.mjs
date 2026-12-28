import assert from 'node:assert/strict';
import { test } from 'node:test';
import { CLEAN, densitiesFrom, FEED, perfectYieldAt, plantChecks, plantMissing, setAt, USUAL_DENSITIES, usualOf } from '../src/panels/plantSums.ts';

test('densities are read lightest first, each once, and named as their columns are', () => {
  assert.deepEqual(densitiesFrom(USUAL_DENSITIES), [1.3, 1.35, 1.4, 1.45, 1.5, 1.55, 1.6]);
  assert.deepEqual(densitiesFrom('1.5, 1.4; 1.425 1.40'), [1.4, 1.425, 1.5]);
  for (const bad of ['', '  ', '1.4 x', '0.9', '3', '140', '1.40625']) assert.equal(densitiesFrom(bad), null, bad);
  assert.deepEqual([1.4, 1.35, 1.425, 2].map(setAt), ['1.40', '1.35', '1.425', '2.00']);
});

test('a plant says what it still needs, one thing at a time', () => {
  const all = { densities: [1.4], wash: 'Wash', feed: usualOf(FEED, [FEED, CLEAN]), clean: usualOf(CLEAN, [FEED, CLEAN]), name: 'Plant' };
  assert.equal(plantMissing(all), '');
  assert.match(plantMissing({ ...all, wash: '' }), /washability first/);
  assert.match(plantMissing({ ...all, densities: null }), /from 1 to 3/);
  assert.match(plantMissing({ ...all, feed: usualOf(FEED, []) }), /ROM coal fed/);
  assert.match(plantMissing({ ...all, clean: '' }), /without its stone/);
  assert.match(plantMissing({ ...all, name: ' ' }), /name/);
});

test("a perfect cut's yield at an ash is read between its cuts, and not past them", () => {
  const perfect = [{ density: 1.3, yield: 40, ash: 4 }, { density: 1.4, yield: 60, ash: 8 }, { density: 1.5, yield: 70, ash: 10 }];
  assert.equal(perfectYieldAt(6, perfect), 50);
  assert.equal(perfectYieldAt(9, perfect), 65);
  assert.equal(perfectYieldAt(4, perfect), 40);
  for (const ash of [3.9, 10.1, null]) assert.equal(perfectYieldAt(ash, perfect), null);
  assert.equal(perfectYieldAt(5, []), null);
});

test('what to check is said, and what is right is said to be', () => {
  const made = { ran: true, waiting: [], without: 0, without_tonnes: 0, undiluted: 0, said: null, fractions: [{ label: 'F1.40', share: 100 }], at: [{ density: 1.4, held: 0 }] };
  assert.deepEqual(plantChecks(made).map((c) => c.ok), [true, true]);
  const bad = plantChecks({ ...made, waiting: [1.35], without: 2, without_tonnes: 1234.4, undiluted: 1, said: 'changed', at: [{ density: 1.4, held: 0 }, { density: 1.8, held: 3 }] });
  assert.deepEqual(bad.map((c) => c.what), ['1.35 not worked out yet', '1.80 cut at a limit', '2 records with no yield', '1 record with no dilution of its own', 'No perfect cut beside it']);
  assert.ok(bad.every((c) => !c.ok && c.why));
  assert.match(bad[2].why, /1,234 t/);
});
