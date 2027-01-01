// What a run is doing at the date (decision 0123, SS4): tasks and leaves under way, what each unit digs, how much of a
// task is dug, the strip ratio and what was dug before a period. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { byStart, coalAndWaste, deadheadsAt, dugBefore, dugShare, leafSpans, leafState, startedBy, stripRatio, underWay, unitTasksAt } from '../src/panels/scheduleNow.ts';

/** Two units, three leaves: EX1 digs waste on A (0-10 h) then B (10-20 h); LD1 digs coal on A (10-15 h) then C (30-40 h).
 * The log is in the order placed, not by start. */
function view() {
  return {
    units: ['EX1', 'LD1'],
    processes: [
      { name: 'Waste dig', unit: 'm3' },
      { name: 'Coal dig', unit: 't' },
    ],
    leaves: [['S1', 'A'], ['S1', 'B'], ['S1', 'C'], ['S1', 'D']],
    tasks: {
      unit: [0, 1, 0, 1],
      process: [0, 1, 0, 1],
      leaf: [0, 0, 1, 2],
      start: [0, 10, 10, 30],
      finish: [10, 15, 20, 40],
      done: [10_000, 2_500, 8_000, 4_000],
    },
  };
}

test('tasks in order of their start, ties in the log order, and how many have started by a date', () => {
  const v = view();
  const order = byStart(v.tasks.start);
  assert.deepEqual(order, [0, 1, 2, 3]);
  assert.deepEqual(byStart([5, 0, 5, 1]), [1, 3, 0, 2]);
  assert.equal(startedBy(order, v.tasks.start, -1), 0);
  assert.equal(startedBy(order, v.tasks.start, 10), 3, 'a task starting at the date has started');
  assert.equal(startedBy(order, v.tasks.start, 99), 4);
});

test('a task is under way from its start to just before its finish, and dug by clock hours', () => {
  assert.equal(underWay(10, 20, 10), true);
  assert.equal(underWay(10, 20, 20), false, 'finished at its finish');
  assert.equal(underWay(10, 20, 9.99), false);
  assert.equal(dugShare(10, 20, 15), 0.5);
  assert.equal(dugShare(10, 20, 5), 0);
  assert.equal(dugShare(10, 20, 25), 1);
});

test("each leaf's first start, last finish and what each process dug, in order of start; a leaf not worked left out", () => {
  const spans = leafSpans(view());
  assert.deepEqual(
    spans.map((s) => [s.leaf, s.start, s.finish, s.done]),
    [
      [0, 0, 15, [10_000, 2_500]],
      [1, 10, 20, [8_000, 0]],
      [2, 30, 40, [0, 4_000]],
    ],
  );
  assert.deepEqual([leafState(spans[0], 12), leafState(spans[1], 12), leafState(spans[2], 12)], ['digging', 'digging', 'ahead']);
  assert.equal(leafState(spans[0], 15), 'dug');
});

test('what each unit digs at the date: a task under way, or idle', () => {
  const v = view();
  assert.deepEqual(unitTasksAt(v, 12), [2, 1]);
  assert.deepEqual(unitTasksAt(v, 25), [null, null]);
  assert.deepEqual(unitTasksAt(v, 35), [null, 3]);
});

test('the strip ratio: bank volume over tonnes, none without both; what was dug before a period', () => {
  const procs = view().processes;
  assert.deepEqual(stripRatio(procs, [35_000, 12_500]), { ratio: 2.8, waste: 35_000, coal: 12_500, wasteUnit: 'm3', coalUnit: 't' });
  assert.equal(stripRatio(procs, [35_000, 0])?.ratio, null, 'no coal: no ratio');
  assert.equal(stripRatio([{ unit: 'm3' }], [1]), null);
  assert.equal(stripRatio([{ unit: 'BCM' }, { unit: 'tonnes' }], [6, 2])?.ratio, 3);
  // Drilling is measured by the ground it drills and digs none of it, so it's in neither.
  const drilled = [{ unit: 'm3', digs: false }, { unit: 'm3', digs: true }, { unit: 't', digs: null }];
  assert.deepEqual(coalAndWaste(drilled), { waste: [1], coal: [2] });
  assert.equal(stripRatio(drilled, [30, 30, 10])?.ratio, 3, 'not 6: the waste is dug once');
  assert.deepEqual(dugBefore([[35_000, 65_000], [12_500, 37_500]], 1), [35_000, 12_500]);
  assert.deepEqual(dugBefore([[35_000, 65_000]], 0), [0]);
});

test('a unit is walking a deadhead from when it sets off to just before it gets there', () => {
  const walk = { unit: 'LD1', row: 2, start: 15, finish: 30, hours: 12 };
  const v = { ...view(), deadheads: [walk] };
  assert.deepEqual(deadheadsAt(v, 14), [null, null]);
  assert.deepEqual(deadheadsAt(v, 15), [null, walk]);
  assert.deepEqual(deadheadsAt(v, 30), [null, null]);
});
