// A table's Build tab (decision 0117, the Build a table plan's workstream 2b): a row typed in, Run said a step at a time,
// and a new table opening on Build. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { byHandRow } from '../src/panels/buildWords.ts';
import { ranWords, refusedWords, runningWords } from '../src/panels/tableRunWords.ts';
import { nameOnOpen, openItem, openSettings, resetItems, takeSettings, tableViewNow, tableViewOf } from '../src/workspace/tablesSide.ts';

test('a row typed in reads each field and its value, numbers as numbers', () => {
  assert.deepEqual(byHandRow('name: stockpile A; volume: 4000; material: coal'), { name: 'stockpile A', volume: 4000, material: 'coal' });
  assert.deepEqual(byHandRow('rd: 1.45;'), { rd: 1.45 });
  assert.deepEqual(byHandRow('note: '), { note: '' }, 'an empty value is words, not 0');
  assert.equal(byHandRow(''), null);
  assert.equal(byHandRow('just words'), null, 'no field name');
  assert.equal(byHandRow(': 5'), null);
});

test("Run says each step as it goes, what it ran, and which step was refused", () => {
  const plan = [
    { step: 0, what: 'Interrogate' },
    { step: null, what: 'reading its solids' },
    { step: 1, what: 'a script' },
  ];
  assert.equal(runningWords(1, plan), '2 of 3: reading its solids');
  assert.equal(ranWords('Haul', plan), 'Ran Haul: Interrogate, reading its solids and a script, one undo.');
  assert.equal(ranWords('Base', [{ step: 0, what: 'the reserves dataflow' }]), 'Ran Base: the reserves dataflow.');
  assert.equal(refusedWords('Base', plan[2], 'it sorted the rows'), 'Base step 2 (a script) was refused, so nothing this Run did is kept: it sorted the rows');
  assert.equal(refusedWords('Base', plan[1], 'no solids'), 'Base (reading its solids) was refused, so nothing this Run did is kept: no solids');
});

test('a new table opens on Build; its settings asked for from its steps open Build on them, once', () => {
  resetItems();
  assert.equal(tableViewOf('t0'), 'grid', 'a table opens on its grid');
  nameOnOpen('t1');
  assert.equal(tableViewOf('t1'), 'build', 'a table just made opens on Build');
  resetItems();
  openItem('case', 't2');
  openItem('case', 't3');
  openSettings('t2');
  assert.equal(tableViewOf('t2'), 'build');
  assert.equal(tableViewNow(), 'grid', "another table's settings leave the table in front as it was");
  assert.equal(takeSettings('t3'), false, "asked for t2's, so t3's Build doesn't open on them");
  assert.equal(takeSettings('t2'), true);
  assert.equal(takeSettings('t2'), false, 'read once');
  resetItems();
});
