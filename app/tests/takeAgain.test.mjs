// Take in again in the app (decision 0114, workstream 4b): the five groups' ticks, what they ask the command for, the
// volume they add, and the solids Interrogate after writes onto. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { defaultTicks, differing, groupTicked, takenSolids, takeParams, tickKey, volumeWords } from '../src/panels/takeAgain.ts';

// The engine test's strip 3 cut again (crates/zd-commands/tests/take_again.rs): B3's U added (20,000 m³), B2's L gone
// (15,000 m³), B1's OB moved in the design, B1's U moved on the table, B2's U moved in both.
const item = (name, design, own, dv, tv) => ({ name, design, own, design_volume: dv, table_volume: tv });
const changes = {
  table: 't',
  layers: ['blocks'],
  filter: { strip: '3' },
  moved: false,
  added: [item('3_B3_U', 'd-b3u', null, 20_000, null)],
  gone: [item('3_B2_L', null, 'o-b2l', null, 15_000)],
  design: [item('3_B1_OB', 'd-b1ob', 'o-b1ob', 30_000, 30_000)],
  table_changed: [item('3_B1_U', 'd-b1u', 'o-b1u', 10_000, 10_000)],
  both: [item('3_B2_U', 'd-b2u', 'o-b2u', 10_000, 10_000)],
  same: 3,
  twice: [],
};

test('added, gone and changed in the design start ticked; the table\'s own edits start kept', () => {
  const t = defaultTicks(changes);
  assert.deepEqual([...t].sort(), [tickKey('added', '3_B3_U'), tickKey('design', '3_B1_OB'), tickKey('gone', '3_B2_L')].sort());
  assert.equal(differing(changes), 5);
});

test('the ticks ask for the design solids to add, the pairs to replace and the table\'s solids to take off', () => {
  const t = defaultTicks(changes);
  assert.deepEqual(takeParams(changes, t), { add: ['d-b3u'], replace: [['o-b1ob', 'd-b1ob']], remove: ['o-b2l'] });
  t.add(tickKey('both', '3_B2_U'));
  assert.deepEqual(takeParams(changes, t).replace, [
    ['o-b1ob', 'd-b1ob'],
    ['o-b2u', 'd-b2u'],
  ]);
  assert.deepEqual(takeParams(changes, new Set()), { add: [], replace: [], remove: [] });
});

test('a group\'s ticked blocks add the design\'s volume less the table\'s', () => {
  const t = defaultTicks(changes);
  assert.deepEqual(groupTicked(changes, 'added', t), { count: 1, volume: 20_000 });
  assert.deepEqual(groupTicked(changes, 'gone', t), { count: 1, volume: -15_000 });
  assert.deepEqual(groupTicked(changes, 'both', t), { count: 0, volume: 0 });
  assert.equal(volumeWords(5_000), '+5,000 m³');
  assert.equal(volumeWords(-15_000), '−15,000 m³');
  assert.equal(volumeWords(0), '0 m³');
});

test('Interrogate after writes onto what the run made or revised, not the table nor what it took off', () => {
  const outputs = [
    { id: 'copy-b3u', change: 'created' },
    { id: 'o-b1ob', change: 'revised' },
    { id: 'o-b2l', change: 'deleted' },
    { id: 't', change: 'revised' },
  ];
  assert.deepEqual(takenSolids(outputs, 't'), ['copy-b3u', 'o-b1ob']);
});
