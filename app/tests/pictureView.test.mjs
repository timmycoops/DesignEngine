// Where a report's pictures are taken from (decision 0138, RP5): its words, and the whole pit's view. By hand, to a millionth.
import assert from 'node:assert/strict';
import test from 'node:test';
import { ACROSS, readView, towards, viewOf, viewWords, wholeView } from '../src/viewport/pictureView.ts';

const near = (a, b, within = 1e-6) => assert.ok(Math.abs(a - b) <= within, `${a} is not ${b}`);

test('a view is words that come back as it', () => {
  const v = { plan: false, bearing: 329, down: 34.5, at: [512340, 7451200, -85.2], high: 900 };
  assert.equal(viewWords(v), 'looking 329, 34.5 down, at 512340 E 7451200 N -85.2 RL, 900 m high');
  assert.deepEqual(readView(viewWords(v)), v);
  assert.deepEqual(readView('Plan at 10 E, 20 N, 30 RL,  400 m high'), { plan: true, bearing: 0, down: 90, at: [10, 20, 30], high: 400 });
  assert.equal(viewWords(readView('plan, at 10 E 20 N 30 RL, 400 m high')), 'plan, at 10 E 20 N 30 RL, 400 m high');
  assert.equal(viewWords({ ...v, bearing: 359.98 }).startsWith('looking 0,'), true);
  for (const no of ['', 'north', 'looking 10, at 1 E 2 N 3 RL, 4 m high', 'plan, at 1 E 2 N 3 RL, 0 m high', 'looking 1, 95 down, at 1 E 2 N 3 RL, 4 m high']) assert.equal(readView(no), null, no);
});

test('bearings and dips are a planner’s', () => {
  // From the south and level with it, looking north; from the west and above at 45 degrees, looking east.
  const north = viewOf(false, [0, 0, 0], [0, -10, 0], 100, 1);
  assert.deepEqual([north.bearing, north.down, north.high], [0, 0, 100]);
  const east = viewOf(false, [0, 0, 0], [-10, 0, 10], 100, 2 * ACROSS);
  near(east.bearing, 90);
  near(east.down, 45);
  near(east.high, 200); // Twice as wide as a picture, so twice as high to have all of it in.
  towards(east).forEach((v, k) => near(v, [-Math.SQRT1_2, 0, Math.SQRT1_2][k]));
});

test('the whole pit is all in, whatever its shape', () => {
  for (const max of [[4000, 300, 80], [300, 4000, 80], [50, 50, 900]]) {
    const v = wholeView([0, 0, 0], max);
    v.at.forEach((x, k) => near(x, max[k] / 2));
    const toward = towards(v);
    const right = [Math.cos((v.bearing * Math.PI) / 180), -Math.sin((v.bearing * Math.PI) / 180), 0];
    const up = [toward[1] * right[2] - toward[2] * right[1], toward[2] * right[0] - toward[0] * right[2], toward[0] * right[1] - toward[1] * right[0]];
    let most = 0;
    for (let c = 0; c < 8; c++) {
      const off = max.map((m, k) => (c >> k) & 1 ? m / 2 : -m / 2);
      const on = (axis) => Math.abs(axis.reduce((s, a, k) => s + a * off[k], 0));
      most = Math.max(most, on(up) / (v.high / 2), on(right) / ((v.high * ACROSS) / 2));
    }
    near(most, 1 / 1.05);
  }
});
