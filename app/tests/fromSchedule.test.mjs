// Columns read from a scenario's last run (decision 0152): what the From the schedule form makes of its ticks, and what a
// calculated column's editor offers inside `schedule(…)` and after it. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { EditorState } from '@codemirror/state';
import { CompletionContext } from '@codemirror/autocomplete';
import { scriptCompletions } from '../src/design-system/kit/scriptCompletions.ts';
import { scheduleColumns } from '../src/panels/scheduleColumns.ts';

const LOM = { id: 'a', name: 'LOM "base"', run: 3, processes: [['Waste dig', 'm3'], ['Coal dig', 't']] };

test('a column each tick, by process then what is read, whatever order they were ticked', () => {
  const ticked = [{ process: 'Coal dig', read: 'done' }, { process: 'Waste dig', read: 'unit' }, { process: 'Waste dig', read: 'start' }];
  const made = scheduleColumns(LOM, ticked, false, []);
  assert.deepEqual(made.map((c) => [c.name, c.unit, c.words]), [['waste_dig_start', '', true], ['waste_dig_digger', '', true], ['coal_dig_done', 't', false]]);
  assert.equal(made[2].script, 'schedule("LOM \\"base\\"", process="Coal dig").done()');
  assert.ok(made.every((c) => c.rule.by === 'from_inputs'));
});

test('named for the scenario where there are others, and never a name the table has', () => {
  const ticked = [{ process: 'Coal dig', read: 'finish' }];
  assert.deepEqual(scheduleColumns(LOM, ticked, true, []).map((c) => c.name), ['lom_base_coal_dig_finish']);
  assert.deepEqual(scheduleColumns(LOM, ticked, false, ['coal_dig_finish', 'coal_dig_finish_2']).map((c) => c.name), ['coal_dig_finish_3']);
});

const call = (name) => ({ name, signature: `${name}()`, what: name });
const names = {
  kind: 'formula',
  row: 'row',
  scenarios: [{ name: 'LOM', processes: LOM.processes }, { name: 'Fast', processes: [['Dig', '']] }],
  calls: { table: [], tableGlobals: [], library: [], unitParts: [], starlark: [], rows: [call('total')], scheduleGlobals: [call('schedule')], schedule: [call('start'), call('finish')] },
};
const offered = async (typed, given = names) => {
  const got = await scriptCompletions(() => given)(new CompletionContext(EditorState.create({ doc: typed }), typed.length, true));
  return got ? got.options.map((o) => o.label) : null;
};

test('schedule is offered with the scenarios, each one\'s own processes, and what is read', async () => {
  assert.ok((await offered('sch')).includes('schedule'));
  assert.ok(!(await offered('sch', { ...names, row: undefined })).includes('schedule'));
  assert.deepEqual(await offered('schedule("'), ['LOM', 'Fast']);
  assert.deepEqual(await offered('schedule("LOM", '), ['process=']);
  assert.deepEqual(await offered('schedule("LOM", process="'), ['Waste dig', 'Coal dig']);
  assert.deepEqual(await offered('schedule("Fast", process=["Dig", "'), ['Dig']);
  assert.deepEqual(await offered('schedule("LOM", process="Coal dig").'), ['start', 'finish']);
});
