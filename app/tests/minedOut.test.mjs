// The mined-out topography on the Schedule side (decision 0123, SS6): the ground's sums as the shader does them, a
// surface's date in the command's words, and the names there's room for.
import assert from 'node:assert/strict';
import test from 'node:test';
import { alongRamp, dateWords, namesWithRoom } from '../src/panels/minedOut.ts';
import { groundHeightAt, groundTriangles, nodeHeight, rayOnGround } from '../src/viewport/groundMath.ts';

/** Flat ground at 10 on 5 by 4 nodes, 10 m by 20 m; the node at (20, 20) dug to 4 at hour 5, then to 0 at hour 8. */
function flat() {
  const nodes = 20;
  const dug = 1 * 5 + 2;
  return { origin: [0, 0], cell: [10, 20], cols: 5, rows: 4, base: new Float32Array(nodes).fill(10), first: Uint32Array.from({ length: nodes + 1 }, (_, n) => (n > dug ? 2 : 0)), dropStart: Float32Array.of(5, 8), dropZ: Float32Array.of(4, 0) };
}

test('a node is at its last drop by the hour, from the hour itself', () => {
  const g = flat();
  assert.deepEqual([4.9, 5, 7.9, 8, 100].map((t) => nodeHeight(g, 7, t)), [10, 4, 4, 0, 0]);
  assert.equal(nodeHeight(g, 8, 100), 10);
});

test("between nodes it's the triangle drawn there: a cell's two meet on its diagonal", () => {
  const g = flat();
  assert.equal(groundHeightAt(g, 0, 25, 30), 10);
  // Half way along a row from the dug node: half way up. A quarter over and three quarters up the cell: 10 - 10 * 1/4.
  assert.equal(groundHeightAt(g, 9, 25, 20), 5);
  assert.equal(groundHeightAt(g, 9, 22.5, 35), 7.5);
  // The far corner is on it, a metre past it isn't.
  assert.equal(groundHeightAt(g, 9, 40, 60), 10);
  assert.ok(Number.isNaN(groundHeightAt(g, 9, 41, 60)) && Number.isNaN(groundHeightAt(g, 9, -1, 5)));
});

test('a ray comes down on the ground as it stands at the hour, to a centimetre', () => {
  const g = flat();
  const down = [0, 0, -1];
  assert.deepEqual(rayOnGround(g, 0, [20, 20, 100], down), { local: [20, 20, 10], distance: 90 });
  assert.deepEqual(rayOnGround(g, 9, [20, 20, 100], down).local, [20, 20, 0]);
  // At 45 degrees east from (-30, 10, 60): down on RL 10 at x = 20, where it's flat at hour 0.
  const hit = rayOnGround(g, 0, [-30, 10, 60], [1, 0, -1]);
  assert.ok(Math.abs(hit.local[0] - 20) < 0.011 && Math.abs(hit.local[2] - 10) < 0.011 && Math.abs(hit.distance - 50 * Math.SQRT2) < 0.015, JSON.stringify(hit));
  // Past its edge, up, or where it has no height: nothing.
  assert.equal(rayOnGround(g, 0, [-30, 10, 60], [-1, 0, -1]), null);
  assert.equal(rayOnGround(g, 0, [20, 20, 100], [0, 0, 1]), null);
  g.base.fill(NaN);
  assert.equal(rayOnGround(g, 0, [20, 20, 100], down), null);
});

test('drawn coarser, the ground still covers the whole grid, every triangle facing up', () => {
  const g = flat();
  const plan = (n) => [(n % 5) * 10, Math.floor(n / 5) * 20];
  const area = (t) => {
    let sum = 0;
    for (let k = 0; k < t.length; k += 3) {
      const [[ax, ay], [bx, by], [cx, cy]] = [plan(t[k]), plan(t[k + 1]), plan(t[k + 2])];
      const twice = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
      assert.ok(twice > 0);
      sum += twice / 2;
    }
    return sum;
  };
  // 40 m by 60 m: 4 by 3 cells, then 2 by 2 (the last row's half as deep), then one.
  assert.deepEqual([1, 2, 4, 8].map((s) => [groundTriangles(g, s).length / 3, area(groundTriangles(g, s))]), [[24, 2400], [8, 2400], [2, 2400], [2, 2400]]);
  // A node with no height takes the six triangles on it.
  g.base[7] = NaN;
  assert.equal(groundTriangles(g, 1).length / 3, 18);
});

test("a surface's date: the minute, or at a midnight the day just ended", () => {
  assert.equal(dateWords('2027-01-30', 0), '2027-01-30 00:00');
  assert.equal(dateWords('2027-01-30', 14.5), '2027-01-30 14:30');
  assert.equal(dateWords('2027-01-30', 24), '2027-01-30');
  assert.equal(dateWords('2027-01-30', 48), '2027-01-31');
  assert.equal(dateWords('2027-01-30', 48.02), '2027-02-01 00:01');
});

test('a period is coloured along the ramp, its two ends the ramp\'s own', () => {
  const ramp = ['#000000', '#808080', '#ffffff'];
  assert.deepEqual([-1, 0, 0.25, 0.5, 1, 2].map((w) => alongRamp(ramp, w)), ['#000000', '#000000', '#404040', '#808080', '#ffffff', '#ffffff']);
});

test('names there is room for, the latest first, none over another', () => {
  const at = [{ x: 0, y: 0 }, { x: 30, y: 5 }, null, { x: 200, y: 5 }];
  assert.deepEqual(namesWithRoom(at, 10), [3, 1]);
  assert.deepEqual(namesWithRoom(at, 1), [3]);
});
