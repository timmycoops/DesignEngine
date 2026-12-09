// Run again (decision 0123, SS3): the finish against the run before, in a planner's words.
import assert from 'node:assert/strict';
import test from 'node:test';
import { finishMoved } from '../src/panels/runAgain.ts';

test("a run again says its finish and how far it moved: days, hours, or as before", () => {
  // Clock hour 0 is the start's midnight: 2027-01-30 plus 5,496 h is 16 Sept 2027 00:00.
  const run = { start: '2027-01-30', end_hour: 5_496 };
  assert.equal(finishMoved('Base', run, 5_496 + 72), 'Base finishes 16 Sept 2027, 3 days sooner');
  assert.equal(finishMoved('Base', run, 5_496 - 24), 'Base finishes 16 Sept 2027, 1 day later');
  assert.equal(finishMoved('Base', run, 5_496 + 36), 'Base finishes 16 Sept 2027, 1.5 days sooner');
  assert.equal(finishMoved('Base', run, 5_496 + 6), 'Base finishes 16 Sept 2027, 6 hours sooner');
  assert.equal(finishMoved('Base', run, 5_496 - 1), 'Base finishes 16 Sept 2027, 1 hour later');
  assert.equal(finishMoved('Base', run, 5_496 + 24 * 400), 'Base finishes 16 Sept 2027, 400 days sooner');
  assert.equal(finishMoved('Base', run, 5_496), 'Base finishes 16 Sept 2027, as before');
});
