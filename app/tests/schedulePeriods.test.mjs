// A schedule's Results tab (decision 0100, S2): clock hours as the event log's dates, the bars' colours, the period an
// hour is in, and what was dug up to a period. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { agrees, busy, defaultColourBy, dugTo, ganttData, hourWhen, leafPeriods, periodAt, periodSpan, taskColours } from '../src/panels/schedulePeriods.ts';

/** The hand-worked strip (as the engine's test): two tasks of S1, a third of S2, from 30 January 2027. */
const view = {
  start: '2027-01-30',
  end_hour: 164.57142857142858,
  levels: ['Strip', 'Block', 'Seam'],
  units: ['EX1', 'LD1'],
  processes: [{ name: 'Waste dig' }, { name: 'Coal dig' }],
  leaves: [
    ['S1', 'B1', 'U'],
    ['S1', 'B2', 'U'],
    ['S2', 'B1', 'U'],
  ],
  tasks: { unit: [0, 1, 0], process: [0, 1, 0], leaf: [0, 1, 2], start: [0, 13.7, 27.4], finish: [13.7, 27.4, 41.1] },
};
const months = { labels: ['2027-01', '2027-02'], edges: [0, 48], dug: [2, 8] };

test('clock hours are the event log’s times, cut to the minute', () => {
  // 120 operating hours at 17.5 a day: 6 days and 15 operating hours, 20.571 clock hours, 20:34 on 5 February.
  assert.equal(hourWhen('2027-01-30', 144 + (15 * 24) / 17.5), '2027-02-05 20:34');
  assert.equal(hourWhen('2027-01-30', 48, false), '2027-02-01');
  assert.equal(hourWhen('2027-12-31', 24), '2028-01-01 00:00', 'into the next year');
  assert.equal(hourWhen('', 3), '');
});

test('bars are coloured by the strip to begin with, or by any level or the process', () => {
  assert.equal(defaultColourBy(view), 0, 'Strip in Strip › Block › Seam');
  assert.equal(defaultColourBy({ ...view, levels: ['Pit', 'Strip', 'Block', 'Seam'] }), 1, 'Strip under Pit');
  assert.equal(defaultColourBy({ ...view, levels: [] }), 'process');
  assert.deepEqual(taskColours(view, 0), { keys: ['S1', 'S2'], of: [0, 0, 1] });
  assert.deepEqual(taskColours(view, 1), { keys: ['B1', 'B2'], of: [0, 1, 0] });
  assert.deepEqual(taskColours(view, 'process'), { keys: ['Waste dig', 'Coal dig'], of: [0, 1, 0] });
  assert.deepEqual(ganttData(view, [0, 0, 1])[2], [27.4, 41.1, 0, 1, 2]);
});

test('an hour is in the last period begun by then; the last period runs to the end', () => {
  assert.equal(periodAt(months.edges, 0), 0);
  assert.equal(periodAt(months.edges, 47.99), 0);
  assert.equal(periodAt(months.edges, 48), 1, 'February begins at its first hour');
  assert.deepEqual(periodSpan(months, 1, view.end_hour), [48, view.end_hour]);
  assert.equal(dugTo(months, 0), 2);
  assert.equal(dugTo(months, 1), 10);
});

test('busy is worked over operating, and a process agrees with the table to a billionth', () => {
  assert.equal(busy(100, 120), 100 / 120);
  assert.equal(busy(0, 0), null);
  assert.equal(agrees(100_000, 100_000), true);
  assert.equal(agrees(100_000.0000001, 100_000), true);
  assert.equal(agrees(99_000, 100_000), false);
  assert.equal(agrees(5, null), null);
});

test('a leaf is dug in the period its last task finishes in, a finish on an edge the earlier one’s (0130, S3)', () => {
  // S1 B1 U done 13.7 h in and S1 B2 U 27.4 h: January (month 1). S2 B1 U 41.1 h: January too, until a second task on
  // it finishes in February; a task finishing at 48 h, February's first hour, is still January's.
  assert.deepEqual(leafPeriods(view, months), [1, 1, 1]);
  const more = { ...view, tasks: { ...view.tasks, leaf: [0, 1, 2, 2, 1], finish: [13.7, 27.4, 41.1, 60, 48] } };
  assert.deepEqual(leafPeriods(more, months), [1, 1, 2]);
  assert.deepEqual(leafPeriods({ ...view, leaves: [...view.leaves, ['S3', 'B1', 'U']] }, months), [1, 1, 1, 0], 'a leaf with no task has none');
});
