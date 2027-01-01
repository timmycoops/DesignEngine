import assert from 'node:assert/strict';
import test from 'node:test';
import { emptyColumns, readsOf, rulesLead } from '../src/panels/ruleSums.ts';
import { wordsOf } from '../src/panels/truckSums.ts';

const rule = (name, links, over = {}) => ({ rule: name, name, on: true, links, needed: links, ...over });
const fine = [{ part: 'dependencies', ok: true, refuses: true, said: '' }];
const said = (...a) => wordsOf(rulesLead(...a));

test('the dependencies open with their links, that there is no loop, and the rule that links nothing', () => {
  // 48 + 24 + 0 links between 96 tasks.
  const three = [rule('process order', 48), rule('down the stack', 24), rule('along the strip', 0)];
  assert.equal(said(three, 96, fine), "Three rules tie the 96 tasks with 72 links, and there's no loop. Along the strip links nothing.");
  assert.equal(said([three[0], rule('down the stack', 24, { on: false }), three[2]], 96, fine), "Two rules tie the 96 tasks with 48 links, and there's no loop. Along the strip links nothing. One is switched off.");
  assert.equal(said([rule('process order', 48, { needed: 30 })], 96, fine), "One rule ties the 96 tasks with 48 links, 30 of them needed, and there's no loop.");
  assert.equal(said([three[2]], 96, fine), 'One rule ties the 96 tasks with no links.');
  assert.equal(said([], 96, fine), 'No rule is on, so every task is free to start.');
  // Tasks held and blast units are not links.
  assert.equal(said([three[0], rule('hold', 9)], 96, fine), "Two rules tie the 96 tasks with 48 links, and there's no loop.");
});

test('a loop is said first, as the check names it, and so is a rule that can not be read', () => {
  const loop = [{ part: 'dependencies', ok: false, refuses: true, said: 'dependencies make a loop, so none of its tasks could start: A, then B. Switch off or change one of link, down the stack.' }];
  assert.equal(said([rule('link', 1)], 96, loop), 'The rules make a loop, so none of its tasks could start: A, then B. Switch off or change one of link, down the stack.');
  assert.equal(said([rule('link', 1)], 96, [{ ...loop[0], said: 'row 4: no from' }]), 'A rule needs putting right: row 4: no from.');
});

test('the columns every row leaves empty, but those always shown, and what each rule reads', () => {
  const columns = ['rule', 'on', 'lag', 'where'].map((name) => ({ name }));
  assert.deepEqual(emptyColumns(columns, [['link', '', '', ''], ['hold', '', '', 'seam: U']], ['rule', 'on']), ['lag']);
  assert.deepEqual(readsOf('Link'), ['from', 'to', 'lag', 'processes', 'where']);
  assert.deepEqual(readsOf(''), []);
});
