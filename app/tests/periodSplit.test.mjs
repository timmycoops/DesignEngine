// A table's rows split by when they were dug (decision 0153): which scenario is taken first, and what a click works through.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pathBelow, pickedOn, scenarioFor } from '../src/panels/periodSplit.ts';

const scenario = (id, run, table, output = null) => ({ id, name: id, run, processes: [], table, output });

test('a table is split by the scenario whose output it is, then one run on it, then any run', () => {
  const all = [scenario('other', 1, 'T2', 'O2'), scenario('not run', null, 'T1'), scenario('LOM', 2, 'T1', 'O1')];
  assert.equal(scenarioFor('O1', all).id, 'LOM');
  assert.equal(scenarioFor('T1', all).id, 'LOM');
  assert.equal(scenarioFor('T3', all).id, 'other');
  assert.equal(scenarioFor('T1', [scenario('not run', null, 'T1')]), null);
});

test('a row in a month is worked through on its part in that month, the table knowing it by the words under the month', () => {
  const by = { scenario: 'LOM', every: 'month' };
  const group = { kind: 'group', path: ['2027-01', 'S1'], row: null, words: null };
  const leaf = { kind: 'leaf', path: ['2027-01', 'S1'], row: 4, words: ['S1', 'B2'] };
  const total = { kind: 'total', path: [], row: null, words: null };
  assert.deepEqual(pickedOn(group, { strip: 'S1' }, ['strip'], by), { on: { when: { strip: 'S1' }, group: ['strip'], path: ['S1'], dug: { by, period: '2027-01' } }, label: 'Jan 2027 › S1' });
  assert.deepEqual(pickedOn(leaf, {}, ['strip'], by), { on: { row: 4, dug: { by, period: '2027-01' } }, label: 'Jan 2027 › S1 B2' });
  assert.deepEqual(pickedOn(total, {}, ['strip'], by), { on: { when: {}, group: ['strip'], path: [] }, label: 'the whole table' });
  assert.deepEqual(pickedOn({ ...group, path: ['S1'] }, {}, ['strip'], null), { on: { when: {}, group: ['strip'], path: ['S1'] }, label: 'S1' });
  assert.deepEqual(pathBelow(['Not dug', 'S1'], by), ['S1']);
  assert.deepEqual(pathBelow(['S1'], null), ['S1']);
});
