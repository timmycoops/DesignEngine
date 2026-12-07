// A table's set-up (decision 0117, the Build a table plan's workstream 2b; its sheets, decision 0121): a row typed in,
// Run said a step at a time, a new table opening with its Inputs, and the sheets opened and closed. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { byHandRow } from '../src/panels/buildWords.ts';
import { ranWords, refusedWords, runningWords } from '../src/panels/tableRunWords.ts';
import { nameOnOpen, openItem, openSettings, resetItems, tableViewNow, tableViewOf } from '../src/workspace/tablesSide.ts';
import { lookOf, looksFrom, openSheet, sheetAskOf, toggleSheet } from '../src/panels/tableLook.ts';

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

test('a new table opens on itself with no sheet, its empty note saying how to fill it; Settings… opens its Dataflow sheet on them', () => {
  resetItems();
  looksFrom({});
  assert.equal(tableViewOf('t0'), 'table', 'a table opens on itself');
  assert.equal(lookOf('t0').sheet, null, 'no sheet open');
  nameOnOpen('t1');
  assert.equal(tableViewOf('t1'), 'table', 'a table just made opens on itself');
  assert.equal(lookOf('t1').sheet, null, 'no sheet: the empty table says how to fill it (Tim, 8 December)');
  resetItems();
  openItem('case', 't2');
  openItem('case', 't3');
  openSettings('t2');
  assert.equal(lookOf('t2').sheet, 'dataflow');
  assert.equal(sheetAskOf('t2').form, 'settings');
  assert.equal(tableViewNow(), 'table', "another table's settings leave the table in front as it was");
  assert.equal(lookOf('t3').sheet, null, "asked for t2's, so t3 opens no sheet");
  assert.equal(sheetAskOf('t3').form, undefined);
  resetItems();
  looksFrom({});
});

test("a sheet's button opens it, closes it pressed again, and another gives way to it; each ask counted", () => {
  looksFrom({});
  toggleSheet('t', 'levels');
  assert.equal(lookOf('t').sheet, 'levels');
  const first = sheetAskOf('t').n;
  openSheet('t', 'fields', { focus: 'ash' });
  assert.equal(lookOf('t').sheet, 'fields', 'Fields takes the place of Levels');
  assert.equal(sheetAskOf('t').focus, 'ash');
  assert.ok(sheetAskOf('t').n > first, 'a new ask, so the sheet is made afresh');
  toggleSheet('t', 'fields');
  assert.equal(lookOf('t').sheet, null, 'pressed again, it closes');
  looksFrom({});
});

test("the sheet open already, asked for again with nothing new, is left as it is", () => {
  resetItems();
  looksFrom({});
  openItem('case', 'base');
  openSheet('base', 'dataflow');
  const n = sheetAskOf('base').n;
  openSheet('base', 'dataflow');
  assert.equal(sheetAskOf('base').n, n, 'not made afresh, so an edit in it is kept');
  openItem('params', 'resb');
  assert.equal(lookOf('base').sheet, 'parameters', 'Parameters asked for: its Parameters sheet');
  const m = sheetAskOf('base').n;
  openItem('params');
  assert.equal(sheetAskOf('base').n, m, 'asked for again while open: left as it is, an edit in it kept');
  resetItems();
  looksFrom({});
});
