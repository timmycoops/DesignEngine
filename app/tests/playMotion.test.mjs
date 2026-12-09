// The motion of a played schedule (decision 0123, SS2): a task on screen at least half a second at any speed, its share
// dug eased, and the block each unit is shown digging, for its pin.
import assert from 'node:assert/strict';
import test from 'node:test';
import { eased, GLOW_SECONDS, MIN_SECONDS, shownFinish, shownShare, UnitTasks } from '../src/viewport/playMotion.ts';

test('a task is shown at least half a second at any speed: a 2 h dig at 100 h a second lasts 50 h, a long one its own length', () => {
  assert.equal(MIN_SECONDS, 0.5);
  assert.equal(GLOW_SECONDS, 1.5);
  const minSpan = MIN_SECONDS * 100; // 50 h at the whole of a 6,000 h schedule in a minute
  assert.equal(shownFinish(10, 12, minSpan), 60);
  assert.equal(shownFinish(10, 200, minSpan), 200);
  // Paused or at a day a second, 12 h: the 2 h dig still shows for 12 h.
  assert.equal(shownFinish(10, 12, MIN_SECONDS * 24), 22);
});

test('the share dug eases in and out: none at the start, half at the middle, all at the end, slow at both ends', () => {
  assert.equal(eased(0), 0);
  assert.equal(eased(0.5), 0.5);
  assert.equal(eased(1), 1);
  assert.equal(eased(-1), 0);
  assert.equal(eased(2), 1);
  // Slower than linear near the ends: 10 % of the time shows 2.8 % dug.
  assert.ok(Math.abs(eased(0.1) - 0.028) < 1e-12);
  assert.ok(Math.abs(eased(0.9) - 0.972) < 1e-12);
  // A 2 h task stretched to 50 h: a quarter of the way through the shown span, not done though its real finish is past.
  assert.ok(Math.abs(shownShare(10, 12, 22.5, 50) - eased(0.25)) < 1e-12);
  assert.equal(shownShare(10, 12, 60, 50), 1);
});

test("a unit's pin: the block it's shown digging, the one started last when two are under way, none at rest", () => {
  const units = new UnitTasks([
    { unit: 0, start: 0, finish: 10, solid: 4 },
    { unit: 0, start: 10, finish: 20, solid: 5 },
    { unit: 0, start: 30, finish: 40, solid: 6 },
    { unit: 1, start: 5, finish: 25, solid: 9 },
    { unit: 1, start: 8, finish: 12, solid: 2 },
  ]);
  assert.equal(units.digging(0, 0, 0), 4);
  assert.equal(units.digging(0, 9.99, 0), 4);
  assert.equal(units.digging(0, 10, 0), 5);
  // Between its tasks, at rest: no pin.
  assert.equal(units.digging(0, 25, 0), -1);
  assert.equal(units.digging(0, 35, 0), 6);
  assert.equal(units.digging(0, 40, 0), -1);
  // Counted twice, digging two at once: the one started last, then the other once that's done.
  assert.equal(units.digging(1, 9, 0), 2);
  assert.equal(units.digging(1, 15, 0), 9);
  // With the floor at 15 h, the 10 to 20 dig is shown to 25 and the pin stays on it past its finish.
  assert.equal(units.digging(0, 24, 15), 5);
  assert.equal(units.digging(0, 26, 15), -1);
  // A unit with no tasks, or before any start.
  assert.equal(units.digging(3, 5, 0), -1);
  assert.equal(units.digging(0, -1, 0), -1);
});

test('the pin found by search on a long list: 100,000 back-to-back tasks, each found at its middle', () => {
  const n = 100_000;
  const units = new UnitTasks(Array.from({ length: n }, (_, k) => ({ unit: 0, start: 2 * k, finish: 2 * k + 2, solid: n - k })));
  const t0 = performance.now();
  for (let k = 0; k < n; k += 997) assert.equal(units.digging(0, 2 * k + 1, 0), n - k);
  assert.ok(performance.now() - t0 < 200);
});
