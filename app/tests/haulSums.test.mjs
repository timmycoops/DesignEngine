// The sums behind the Hauls page (decision 0139, DH4), each worked by hand. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addRoads, addSpeed, bestLead, bestMonths, FIRST_SPEEDS, firstSpeeds, haulPeriods, haulRows, haulsLead, haulTotal, legWords, moveWords, overs, pointsOf, roadWords, routeLead, setTo, sideOf, travelOf, typedWords, wayWords } from '../src/panels/haulSums.ts';
import { wordsOf } from '../src/panels/truckSums.ts';

/** Two diggers over three months: EX1 100 loads of 12 minutes, 200 of 15 and none; EX2 none, 100 of 30 and 50 of 12. */
const run = (more = {}) => ({
  units: ['EX1', 'EX2'],
  start: '2027-01-01',
  end: '2027-03-20 06:00',
  end_hour: 1878,
  worked: 450,
  typed: 0,
  periods: [
    { what: 'month', labels: ['2027-01', '2027-02', '2027-03'], loads: [[100, 200, 0], [0, 100, 50]], hours: [[20, 50, 0], [0, 50, 10]], climb: [[2400, 4800, 0], [0, -1200, 0]], climbed: [[100, 200, 0], [0, 100, 0]] },
    { what: 'year', labels: ['2027'], loads: [[300], [150]], hours: [[70], [60]], climb: [[7200], [-1200]], climbed: [[300], [100]] },
  ],
  ...more,
});
const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, `${a}, by hand ${b}`);

test("a period's cycle is its truck hours over its loads, one digger's or every one's", () => {
  const p = haulPeriods(run());
  assert.equal(p.what, 'month');
  assert.deepEqual(haulRows(p, 0).map((r) => [r.label, r.minutes, r.climb]), [['Jan 2027', 12, 24], ['Feb 2027', 15, 24], ['Mar 2027', null, null]]);
  // February: 300 loads in 100 hours, 3,600 m of lift between them. March's climb isn't known.
  assert.deepEqual(haulRows(p, null).map((r) => [r.loads, r.hours, r.minutes, r.climb]), [[100, 20, 12, 24], [300, 100, 20, 12], [50, 10, 12, null]]);
  const all = haulTotal(p, null);
  assert.deepEqual([all.loads, all.hours, all.climb], [450, 130, 15]);
  near(all.minutes, (60 * 130) / 450);
});

test('more months than can be read as bars are shown by quarter or year', () => {
  const many = run();
  many.periods[0] = { ...many.periods[0], labels: Array.from({ length: 61 }, (_, k) => `m${k}`) };
  assert.equal(haulPeriods(many).what, 'year');
  assert.equal(haulPeriods(run({ periods: [] })), null);
});

test('what a run came to, in words', () => {
  assert.equal(wordsOf(haulsLead(run())), 'A load took 17.3 minutes there and back on average, up 15 m, over 450 loads and 130 truck hours. It was shortest in Jan 2027 at 12.0 and longest in Feb 2027 at 20.0.');
  assert.match(wordsOf(haulsLead(run({ typed: 50, worked: 400 }))), /50 loads went by a typed cycle time, the rest by the roads\.$/);
  assert.match(wordsOf(haulsLead(run({ typed: 450, worked: 0 }))), /Every one went by a typed cycle time, none by the roads\.$/);
  assert.equal(wordsOf(haulsLead(run({ periods: [] }))), 'No load it hauled went to a dump.');
});

const leg = (on, road, points, loaded, empty) => {
  const metres = points.slice(1).reduce((a, p, k) => a + Math.hypot(p[0] - points[k][0], p[1] - points[k][1]), 0);
  return { on, road, points, metres, rise: points[points.length - 1][2] - points[0][2], loaded, empty };
};
const legs = [leg('bench', null, [[-660, 0, 0], [0, 0, 0]], 1.2375, 0.99), leg('road', 'Main', [[0, 0, 0], [300, 0, 24]], 1.25, 0.5), leg('road', 'Main', [[300, 0, 24], [300, 200, 24]], 0.375, 0.3), leg('dump', null, [[300, 200, 24], [300, 560, 24]], 0.675, 0.54)];
const route = (more = {}) => ({ unit: 'EX1', at: '2027-03-14 06:00', task: 'Prestrip S1 B2', dump: 'S1 L1', fleet: '793F', cycle: 12.3, typed: null, trucks: 2.27, legs, back: [], fixed: 4.5, factor: 0.85, worked: 12.3, why: null, ...more });

test('each leg, the whole way and the load on it in words', () => {
  assert.deepEqual(legs.map(legWords), ['Along the bench', 'Main, up 8.0 %', 'Main, level', 'Along the dump']);
  assert.equal(legWords({ on: 'road', road: 'Main', metres: 200, rise: -10 }), 'Main, down 5.0 %');
  assert.equal(legWords({ on: 'ramp', road: null, metres: 300, rise: 30 }), 'Rolling ramp, up 10.0 %');
  assert.equal(legWords({ on: 'ramp', road: null, metres: 100, rise: 0 }), 'Rolling ramp, level');
  assert.equal(legWords({ on: 'ground', road: null, metres: 100, rise: 0 }), 'Over the ground');
  assert.equal(legWords({ on: 'lifted', road: null, metres: 300, rise: 30 }), 'No way out, taken straight up, up 10.0 %');
  assert.equal(wayWords(route()), '1.5 km each way, up 24 m');
  assert.equal(wayWords(route({ back: [legs[0]] })), '1.5 km there and 0.7 km back another way, up 24 m');
  near(travelOf(route()), 1.2375 + 0.99 + 1.25 + 0.5 + 0.375 + 0.3 + 0.675 + 0.54);
  assert.equal(wordsOf(routeLead(route())), 'EX1 was on Prestrip S1 B2 from 06:00 on 14 Mar 2027, hauled to S1 L1 by 793F: 12.3 minutes a cycle, which wants 2.3 trucks.');
  assert.equal(wordsOf(routeLead(route({ at: '' }))), 'EX1 hauls nothing more to a dump.');
});

test('a typed time says its row, and what the roads would make it', () => {
  assert.equal(typedWords(route()), null);
  assert.equal(typedWords(route({ typed: 2, cycle: 10 })), 'Its 10.0 minutes are typed, on row 2 of the cycle times. By the roads it would be 12.3.');
  assert.equal(typedWords(route({ typed: 2, cycle: 10, worked: null })), 'Its 10.0 minutes are typed, on row 2 of the cycle times.');
});

test('the way from the side runs along its length, corner by corner', () => {
  assert.deepEqual(sideOf(legs), [[0, 0], [660, 0], [960, 24], [1160, 24], [1520, 24]]);
  assert.deepEqual(sideOf([]), []);
  assert.equal(pointsOf(route({ back: [legs[0]] })).length, 10);
});

test('what a road is, and one that meets none of the others', () => {
  const roads = [{ metres: 1240, steepest: 8, meets: ['A', 'B', 'C', 'D'] }, { metres: 300, steepest: 0, meets: [] }];
  assert.deepEqual(roadWords(roads, 0), { said: '1,240 m, 8.0 % at its steepest, meets A, B, C and 1 more', alone: false });
  assert.deepEqual(roadWords(roads, 1), { said: '300 m, level, meets no other road', alone: true });
  assert.deepEqual(roadWords([roads[1]], 0), { said: '300 m, level', alone: false });
  assert.deepEqual(roadWords([], 0), { said: '', alone: false });
});

const table = (names, rows) => ({ columns: names.map((name) => ({ name })), rows });
test('roads and speeds added keep the rows there are and any column of their own', () => {
  const roads = table(['road', 'from', 'to', 'limit', 'resistance', 'note'], [['Main', '', '', '40', '', 'mine']]);
  assert.deepEqual(addRoads(roads, ['main', 'East', 'East', ' ']), [['Main', '', '', '40', '', 'mine'], ['East', '', '', '', '', '']]);
  const none = table(['fleet', 'grade', 'loaded', 'empty'], []);
  assert.deepEqual(firstSpeeds(none), FIRST_SPEEDS.map((r) => ['', ...r]));
  const some = { ...none, rows: firstSpeeds(none) };
  assert.equal(firstSpeeds(some), some.rows);
  // Two per cent past the steepest that fleet has, at its speeds; a fleet with none starts on the flat.
  assert.deepEqual(addSpeed(some, '').at(-1), ['', '10', '14', '26']);
  assert.deepEqual(addSpeed(some, 'Ultra').at(-1), ['Ultra', '0', '32', '40']);
});

test("a fleet's fixed minutes and factor are from whichever of its rows says", () => {
  const t = table(['fleet', 'from', 'trucks', 'fixed minutes', 'site factor'], [['793F', '', '10', '', ''], ['Ultra', '', '4', '3', ''], ['793f', '2028-01-01', '12', '4.5', '0.85']]);
  assert.deepEqual(setTo(t, '793F'), { fixed: '4.5', factor: '0.85' });
  assert.deepEqual(setTo(t, 'Ultra'), { fixed: '3', factor: '' });
  assert.deepEqual(setTo(table(['fleet'], [['793F']]), '793F'), { fixed: '', factor: '' });
});

test('how close a run was to the best, in words and by month', () => {
  const s = (hours, least, floor = least) => ({ hours, least, floor, moves: [], more: 0 });
  assert.equal(wordsOf(bestLead(s(1000, 990), 'months')), 'Its loads took 1,000 truck hours. Shared the best way within each month they would take 990, 1.0 % fewer. The way it picks its dumps is close to as good as it could be.');
  assert.equal(wordsOf(bestLead(s(1000, 900, 880), 'whole')), "Its loads took 1,000 truck hours. Shared the best way over the whole run they would take 900, 10.0 % fewer. That's the best found: it could be as few as 880. That is worth going after: what would go elsewhere is below.");
  assert.equal(wordsOf(bestLead(s(1000, 999.9), 'whole')), 'Its loads took 1,000 truck hours, and sharing them any other way over the whole run saves nothing.');
  const b = { loads: 2, at_once: 5000, labels: ['2027-01', '2027-02'], hours: [200, 0], least: [150, 0], months: s(200, 150), whole: null };
  assert.deepEqual(bestMonths(b), [{ label: 'Jan 2027', hours: 200, least: 150, percent: 25 }, { label: 'Feb 2027', hours: 0, least: 0, percent: 0 }]);
  assert.deepEqual([overs(b), overs({ ...b, whole: s(200, 100) })], [['months'], ['whole', 'months']]);
  assert.deepEqual(moveWords({ place: 'S1', from: 'Out', to: 'S2', bcm: 9000, saved: -2.25 }), { to: 'S2', hours: '2.3 more, to make room' });
  assert.deepEqual(moveWords({ place: 'S1', from: 'Out', to: 'Out', bcm: 9000, saved: 1234.4 }), { to: 'another part of Out', hours: '1,234 fewer' });
});
