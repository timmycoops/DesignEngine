// The Reserves template (decision 0117, decision 1; workstream 2c): Make a table's questions asked of the table open,
// what it will add said before it does, why it can't yet, the lines ticked off while it's added, and refusals in plain
// words. On made-up blocks. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { answered, blocksOf, coalCount, interrogates, plainRefusal, progressLines, solidsLayer, stripWords, whatHappens, whyNot } from '../src/panels/templateAsk.ts';

const block = (material, strip) => ({ material, strip });
const blocks = blocksOf([block('coal', '2'), block('waste', '10'), block('Coal', 1), block('waste', '2'), {}]);

const answers = (over = {}) => ({
  table: 'New table 1',
  has: null,
  blocks,
  from: 'Blocks 50m',
  move: false,
  model: 'Seam model',
  interrogate: true,
  recipe: { kind: 'like', table: 't1', name: 'Reserves Base' },
  hasReserves: false,
  hasInterrogate: false,
  hasCheck: true,
  run: true,
  ...over,
});

test('the blocks: how many, coal and waste by their material, and their strips in natural order', () => {
  assert.deepEqual(blocks, { count: 5, coal: 2, waste: 2, strips: ['1', '2', '10'] });
  assert.equal(coalCount(blocks), 2);
  assert.equal(coalCount(blocksOf([{}, {}, { strip: 1 }])), 3, 'none says its material: every one is read, as the engine reads them');
  assert.equal(stripWords(['1', '2', '3', '4', '5', '6']), 'strips 1–6');
  assert.equal(stripWords(['1', '2', '10']), 'strips 1, 2, 10');
  assert.equal(stripWords(['3']), 'strip 3');
  assert.equal(stripWords(['1', '3', '5', '7', '9', '11', '13', '15']), 'strips 1, 3, 5, 7, 9, 11 and 2 more');
  assert.equal(stripWords([]), '');
});

test('every question answered: what the template will add, all of it, in one sentence', () => {
  const a = answers();
  assert.deepEqual(answered(a), [true, true, true]);
  assert.equal(whyNot(a), null);
  assert.equal(
    whatHappens(a),
    "Adds to New table 1: 5 blocks copied onto New table 1 solids, an Interrogate step reading 2 coal blocks from Seam model and the reserves dataflow, a copy of Reserves Base's recipe and settings; then runs it. One undo takes it all back.",
  );
  assert.equal(
    whatHappens(answers({ move: true, interrogate: false, recipe: { kind: 'starter' }, run: false })),
    'Adds to New table 1: 5 blocks moved onto New table 1 solids and the reserves dataflow, a fresh starter recipe, its settings to fill in. One undo takes it all back.',
  );
  assert.equal(whatHappens(answers({ recipe: { kind: 'library', dataflow: 'd', name: 'Import to ROM' } })).includes('the reserves dataflow, a copy of Import to ROM;'), true);
});

test('a table with its solids already: question 1 is answered by them, and an Interrogate it has is not added again', () => {
  const has = blocksOf([block('coal'), block('coal'), block('waste')]);
  const a = answers({ has, blocks: blocksOf([]), from: '' });
  assert.deepEqual(answered(a), [true, true, true]);
  assert.equal(whatHappens(a), "Adds to New table 1: an Interrogate step reading 2 coal blocks from Seam model and the reserves dataflow, a copy of Reserves Base's recipe and settings; then runs it. One undo takes it all back.");
  assert.equal(interrogates(answers({ has, hasInterrogate: true })), false);
  assert.equal(interrogates(answers({ has: blocksOf([block('waste')]) })), false, 'no coal to read');
  assert.deepEqual(progressLines(answers({ has, hasInterrogate: true })), ['Adding the reserves dataflow, its own copy', 'Running it']);
});

test("why it can't go yet: the first question wanting an answer, said with how to answer it", () => {
  const none = answers({ blocks: blocksOf([]) });
  assert.deepEqual(answered(none), [false, true, true]);
  assert.equal(whyNot(none), 'No block solids on Blocks 50m: cut blocks on Design first (Solids, Cut solids), or pick another layer.');
  assert.equal(whatHappens(none), "Makes New table 1 a reserves table: tonnes and qualities for every block, seam and bench, worked out with a copy of Reserves Base's recipe and settings.");
  assert.equal(whyNot(answers({ blocks: blocksOf([]), from: '' })), 'Pick the layer the blocks are on (question 1).');
  assert.equal(whyNot(answers({ has: blocksOf([]) })), "New table 1's solids input has no solids: Take in again, or remove that input.");
  assert.equal(whyNot(answers({ model: null })), 'Pick the seam model the blocks were cut from (question 2).');
  assert.equal(whyNot(answers({ recipe: null })), 'Choose how the blocks are worked out (question 3).');
  assert.equal(whyNot(answers({ hasReserves: true })), 'New table 1 has its reserves dataflow already: change it from its step in the Dataflow sheet (Settings…), or take the step out first.');
});

test("the lines ticked off while it's added, in the order done", () => {
  assert.deepEqual(progressLines(answers()), ['Copying 5 blocks onto New table 1 solids', 'Adding Interrogate: 2 coal blocks from Seam model', 'Adding the reserves dataflow, its own copy', 'Running it']);
  const plain = progressLines(answers({ move: true, interrogate: false, recipe: { kind: 'starter' }, blocks: blocksOf([block('coal')]), run: false }));
  assert.deepEqual(plain, ['Moving 1 block onto New table 1 solids', 'Adding the reserves dataflow, a fresh starter']);
  assert.equal(solidsLayer('  Pit A '), 'Pit A solids');
});

test('a refusal in plain words: no ids, the fix kept', () => {
  assert.equal(
    plainRefusal('Error: a parameter table named Reserves assumptions is there already (01a417408136d2000000000000002f): revise it, or give this one another name'),
    'a parameter table named Reserves assumptions is there already: revise it, or give this one another name',
  );
  assert.equal(plainRefusal('no such object 01a417408136d2000000000000002f'), 'no such object it');
  assert.equal(plainRefusal('No coal block has a seam'), 'No coal block has a seam');
});

test('the starter check (0117, workstream 4b): added, said and ticked off, unless the table balances its blocks already', () => {
  const a = answers({ hasCheck: false });
  assert.equal(
    whatHappens(a),
    "Adds to New table 1: 5 blocks copied onto New table 1 solids, an Interrogate step reading 2 coal blocks from Seam model, the reserves dataflow, a copy of Reserves Base's recipe and settings and the check Every block balances; then runs it. One undo takes it all back.",
  );
  assert.deepEqual(progressLines(a).slice(-2), ['Adding the check Every block balances', 'Running it']);
  assert.equal(progressLines(answers()).includes('Adding the check Every block balances'), false);
});
