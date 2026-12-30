// The rolling ramps on the pit (decision 0142): the shape of the way out, and what's said of it.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { standingAt, standingWords, wayWords } from '../src/panels/rampWords.ts';
import { MANY, ribbonsOf, ROAD_M } from '../src/viewport/wayOutShape.ts';

const area = (p) => {
  let sum = 0;
  for (let k = 0; k < p.length; k += 9) {
    const [ux, uy, vx, vy] = [p[k + 3] - p[k], p[k + 4] - p[k + 1], p[k + 6] - p[k], p[k + 7] - p[k + 1]];
    sum += Math.abs(ux * vy - uy * vx) / 2;
  }
  return sum;
};
// A round of 24 corners: 24 triangles of r² sin 15° / 2.
const round = (r) => 12 * Math.sin(Math.PI / 12) * r * r;
/** The way itself, without its white edge. */
const itself = (s) => s.positions.slice(9 * s.edge);

test('a stretch is a road wide, a round at each end, from the view’s origin and just over the floor', () => {
  const way = { digging: [[[1100, 2050, 80], true]], legs: [[[1100, 2050, 80], [1000, 2050, 90]]] };
  const s = ribbonsOf(way, [1000, 2000, 80]);
  assert.equal(s.wide, ROAD_M);
  // 100 m by 26 m, the round where it's dug 0.8 of a road, the other half a road.
  assert.ok(Math.abs(area(itself(s)) - (100 * ROAD_M + round(0.8 * ROAD_M) + round(ROAD_M / 2))) < 0.1, area(itself(s)));
  // Its edge is an eighth or so wider, all round, and white.
  const more = 0.12 * ROAD_M;
  const under = 100 * (ROAD_M + 2 * more) + round(0.8 * ROAD_M + more) + round(ROAD_M / 2 + more);
  assert.ok(Math.abs(area(s.positions.slice(0, 9 * s.edge)) - under) < 0.1);
  assert.ok(s.colours.slice(0, 9 * s.edge).every((c) => c === 1) && s.colours[9 * s.edge] < 0.1);
  assert.deepEqual([...s.lines], [100, 50, 0.5, 0, 50, 10.5]);
  assert.equal(s.positions.length, s.colours.length);
  assert.ok([...s.positions].every(Number.isFinite));
});

test('stretches that share a stop share its round, and short blocks get a narrower way', () => {
  const leg = (a, b) => [[a, 0, 0], [b, 0, 0]];
  const s = ribbonsOf({ digging: [], legs: [leg(40, 20), leg(60, 20), leg(20, 0)] }, [0, 0, 0]);
  assert.equal(s.wide, 8);
  // 40, 40 less what they share, and 20 long; five ends, two of them twice over.
  assert.ok(Math.abs(area(itself(s)) - ((20 + 40 + 20) * 8 + 4 * round(4))) < 0.01, area(itself(s)));
});

test('a block with no way out is marked in red, and nothing at all is nothing', () => {
  const s = ribbonsOf({ digging: [[[0, 0, 0], false]], legs: [] }, [0, 0, 0]);
  // Over its white edge.
  const last = s.colours.slice(-3);
  assert.ok(last[0] > 0.6 && last[2] < 0.1);
  assert.equal(s.lines.length, 12);
  assert.equal(ribbonsOf({ digging: [], legs: [] }, [0, 0, 0]).positions.length, 0);
});

test('hundreds of stretches have fewer corners and no line along them', () => {
  const legs = Array.from({ length: MANY + 1 }, (_, k) => [[100 * k + 100, 0, 0], [100 * k, 0, 0]]);
  const s = ribbonsOf({ digging: [], legs }, [0, 0, 0]);
  // A stop more than stretches, eight corners each, twice over with the white.
  assert.equal(s.positions.length / 9, 2 * (8 * (MANY + 2) + 2 * (MANY + 1)));
  assert.equal(s.lines.length, 0);
  assert.equal(ribbonsOf({ digging: [], legs: legs.slice(1) }, [0, 0, 0]).lines.length, 6 * MANY);
});

test('the strips a ramp stands in go by the clock, and one that stays never ends', () => {
  const strips = [{ strip: '1', from: 0, until: 5 }, { strip: '2', from: 1, until: null }];
  assert.deepEqual(standingAt(strips, 0), ['1']);
  assert.deepEqual(standingAt(strips, 4.9), ['1', '2']);
  assert.deepEqual(standingAt(strips, 5), ['2']);
  assert.equal(standingWords(['1', '2']), 'Ramp standing in strips 1 and 2');
  assert.equal(standingWords(['7']), 'Ramp standing in strip 7');
  assert.equal(standingWords([]), 'No ramp standing yet');
  // The same strip number in two pits isn't named twice, nor a long list.
  assert.equal(standingWords(['1', '1']), 'Ramp standing in 2 strips');
  assert.equal(standingWords(['1', '2', '3', '4', '5']), 'Ramp standing in 5 strips');
});

test('what has a way out is said in a planner’s words', () => {
  assert.equal(wayWords(0, 0), 'nothing being dug beside a ramp');
  assert.equal(wayWords(1, 0), 'the block being dug has a way out');
  assert.equal(wayWords(1, 1), 'the block being dug has no way out');
  assert.equal(wayWords(3, 0), 'all 3 blocks being dug have a way out');
  assert.equal(wayWords(3, 1), '1 of 3 blocks being dug has no way out');
  assert.equal(wayWords(3, 3), 'none of the 3 blocks being dug has a way out');
});
