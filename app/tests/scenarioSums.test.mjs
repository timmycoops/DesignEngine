// What the Scenario page opens with (decision 0149). Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { scenarioLead, usedParts } from '../src/panels/scenarioSums.ts';

const pass = (n) => Array.from({ length: n }, () => ({ part: 'rates', title: 't', ok: true, refuses: false, said: 'fine.' }));
const hours = [{ unit: 'EX1', hours: 16_875 }, { unit: 'LD1', hours: 8_438 }];
// 11,520 of 16,875 h is 68 %; 4,416 of 8,438 is 52 %.
const capacity = [{ process: 'Coal dig', work: 4_416, units: ['LD1'], hours: 8_438 }, { process: 'Waste dig', work: 11_520, units: ['EX1'], hours: 16_875 }];
const view = { name: 'Base', tasks: 96, check: pass(9), unit_hours: hours, capacity };
const said = (change = {}) => scenarioLead({ ...view, ...change }).map((s) => s.words).join('');

test('a scenario that can run says its tasks, its units and how much of each first year the work takes, the busiest first', () => {
  assert.equal(said(), "Base is ready to run: 96 tasks on 2 units, and all nine checks pass. Waste dig needs 68 % of EX1's first year and coal dig 52 % of LD1's.");
});

test('work longer than a year is said in years, or months, for its units', () => {
  // 27,817 h against 7,300 is 3.8 years; 3,650 is six months.
  const long = [{ process: 'Waste dig', work: 27_817, units: ['EX2'], hours: 7_300 }, { process: 'Coal dig', work: 3_650, units: ['LD1', 'LD2', 'LD3'], hours: 7_300 }];
  assert.equal(said({ capacity: long }), "Base is ready to run: 96 tasks on 2 units, and all nine checks pass. At the first year's hours, waste dig is 3.8 years of work for EX2 and coal dig 6 months for its three units.");
});

test('one that cannot run opens with the first thing that stops it', () => {
  const stop = { part: 'schedule', title: 'Every part picked', ok: false, refuses: true, said: 'A rates table still to pick.' };
  assert.equal(said({ check: [stop], capacity: [] }), "Base can't run yet. A rates table still to pick.");
  assert.equal(said({ check: [stop, { ...stop, said: 'no calendar' }, ...pass(2)] }), "Base can't run yet. A rates table still to pick. One more thing stops it, in the check beside this.");
});

test('a note that stops nothing is said after it', () => {
  const note = { part: 'table', title: 'Run on the table as it is', ok: false, refuses: false, said: 'Run again to schedule it as it is.' };
  assert.equal(said({ check: [note, ...pass(3)], capacity: [] }), 'Base is ready to run: 96 tasks on 2 units. One thing to look at: Run again to schedule it as it is.');
});

test('what it has shows; what it could have folds away, but for what is always asked', () => {
  const parts = [{ part: 'table', id: 'a' }, { part: 'surface', id: null }, { part: 'dumps', id: null }];
  const { used, unused } = usedParts(parts, ['surface']);
  assert.deepEqual([used.map((p) => p.part), unused.map((p) => p.part)], [['table', 'surface'], ['dumps']]);
});
