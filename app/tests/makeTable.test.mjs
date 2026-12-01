// Make a table (decision 0116): four questions in a planner's words, what will happen said before it does, why it can't
// yet, the lines ticked off while it's made, and refusals in plain words. On made-up blocks. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { answered, balanceWords, blocksOf, plainRefusal, progressLines, solidsLayer, stripWords, whatHappens, whyNot } from '../src/panels/makeTableAsk.ts';

const block = (material, strip) => ({ material, strip });
const blocks = blocksOf([block('coal', '2'), block('waste', '10'), block('Coal', 1), block('waste', '2'), {}]);

const answers = (over = {}) => ({
  blocks,
  from: 'Blocks 50m',
  model: 'Seam model',
  interrogate: true,
  recipe: { kind: 'like', table: 't1', name: 'Reserves Base' },
  name: 'Reserves 50m B',
  move: false,
  taken: ['Reserves Base', 'Reserves Base solids', 'Blocks 50m'],
  ...over,
});

test("the blocks asked: how many, coal and waste by their material, and their strips in natural order", () => {
  assert.deepEqual(blocks, { count: 5, coal: 2, waste: 2, strips: ['1', '2', '10'] });
  assert.equal(stripWords(['1', '2', '3', '4', '5', '6']), 'strips 1–6');
  assert.equal(stripWords(['1', '2', '10']), 'strips 1, 2, 10');
  assert.equal(stripWords(['3']), 'strip 3');
  assert.equal(stripWords(['1', '3', '5', '7', '9', '11', '13', '15']), 'strips 1, 3, 5, 7, 9, 11 and 2 more');
  assert.equal(stripWords([]), '');
});

test('every question answered: what Make the table will do, all of it, in one sentence', () => {
  const a = answers();
  assert.deepEqual(answered(a), [true, true, true, true]);
  assert.equal(whyNot(a), null);
  assert.equal(whatHappens(a), "Makes Reserves 50m B from 5 blocks, copied onto Reserves 50m B solids, the coal's qualities read from Seam model, worked out with a copy of Reserves Base's recipe and settings.");
  assert.equal(
    whatHappens(answers({ move: true, interrogate: false, recipe: { kind: 'starter' } })),
    'Makes Reserves 50m B from 5 blocks, moved onto Reserves 50m B solids, worked out with a fresh starter recipe, its settings to fill in.',
  );
  assert.equal(whatHappens(answers({ recipe: { kind: 'library', dataflow: 'd', name: 'Import to ROM' } })).endsWith('worked out with a copy of Import to ROM.'), true);
});

test("why it can't go yet: the first question wanting an answer, said with how to answer it", () => {
  const none = answers({ blocks: blocksOf([]) });
  assert.deepEqual(answered(none), [false, true, true, true]);
  assert.equal(whyNot(none), 'No block solids on Blocks 50m: cut blocks on Design first (Solids, Cut solids), or pick another layer.');
  assert.equal(whatHappens(none), "Makes a reserves table from 0 blocks, worked out with a copy of Reserves Base's recipe and settings.");
  assert.equal(whyNot(answers({ model: null })), 'Pick the seam model the blocks were cut from (question 2).');
  assert.equal(whyNot(answers({ recipe: null })), 'Choose how the blocks are worked out (question 3).');
  assert.equal(whyNot(answers({ name: '  ' })), 'Give the table a name (question 4).');
  assert.equal(whyNot(answers({ name: 'reserves base' })), "There's already something called reserves base: change the name (question 4).");
  assert.equal(whyNot(answers({ name: 'Blocks 50m', taken: ['Blocks 50m solids'] })), "There's already a layer called Blocks 50m solids: change the name (question 4).");
  assert.equal(answered(answers({ name: 'Reserves Base' }))[3], false);
});

test("the four lines ticked off while it's made, in the order done", () => {
  assert.deepEqual(progressLines(answers()), ['Copying 5 blocks onto Reserves 50m B solids', 'Reading 2 coal blocks from Seam model', 'Working out every block with its recipe', 'Checking every block balances']);
  const plain = progressLines(answers({ move: true, interrogate: false, recipe: { kind: 'starter' }, blocks: blocksOf([block('coal')]) }));
  assert.deepEqual(plain.slice(0, 3), ['Moving 1 block onto Reserves 50m B solids', 'Using the qualities the blocks carry', 'Working out every block with the starter recipe']);
  assert.equal(solidsLayer('  Pit A '), 'Pit A solids');
});

test("the run's balance in plain words, its own where it doesn't balance", () => {
  assert.equal(balanceWords(['90 of 90 blocks ran through loss, final; 76003157.4 m3 in, every column balanced to 6.4e-16 of its volume; 132 ms']), 'Every block balances back to its in situ volume.');
  assert.equal(balanceWords(['2 columns off by 0.3 m3: their balance is in the notes']), '2 columns off by 0.3 m3: their balance is in the notes');
  assert.match(balanceWords([]), /Check it balances/);
});

test('a refusal in plain words: no ids, the fix kept', () => {
  assert.equal(
    plainRefusal('Error: a parameter table named Reserves assumptions is there already (01a417408136d2000000000000002f): revise it, or give this one another name'),
    'a parameter table named Reserves assumptions is there already: revise it, or give this one another name',
  );
  assert.equal(plainRefusal('no such object 01a417408136d2000000000000002f'), 'no such object it');
  assert.equal(plainRefusal('No coal block has a seam'), 'No coal block has a seam');
});
