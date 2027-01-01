import assert from 'node:assert/strict';
import test from 'node:test';
import { formulaIn, givesSaid, isForBlocks, rateWay, runsSaid, typedFrom } from '../src/panels/numberWays.ts';

const view = (over) => ({ gives: [], level: '', runs: [], refused: null, ...over });

test('a cell holds a formula after its =', () => {
  assert.equal(formulaIn(' = row.waste / 24 '), 'row.waste / 24');
  assert.equal(formulaIn('='), '');
  assert.equal(formulaIn('1900'), null);
  assert.ok(isForBlocks('rates', 'Rate') && isForBlocks('cycles', 'minutes') && !isForBlocks('costs', 'rate') && !isForBlocks('rates', 'from'));
});

test('what it gives is said on the first block of each strip, or on its row', () => {
  const strips = view({ level: 'Strip', gives: [['1', '34000'], ['2', '32400.5'], ['3', null]] });
  assert.equal(givesSaid(strips, 'BCM an operating hour'), 'On the first block of each strip, BCM an operating hour: strip 1 34,000, strip 2 32,400.50, strip 3 nothing.');
  const many = view({ level: 'Strip', gives: Array.from({ length: 12 }, (_, i) => [String(i + 1), '5']) });
  assert.match(givesSaid(many, ''), /^On the first block of the first 12 strips: strip 1 5, /);
  assert.equal(givesSaid(view({ gives: [['', '20']] }), 'h'), 'Gives 20 h.');
  assert.equal(givesSaid(view({ gives: [['', '2 days']] }), ''), 'Gives 2 days.');
  assert.equal(givesSaid(view({ level: 'Strip' }), ''), 'No block is at its place, so it gives nothing.');
  assert.equal(givesSaid(view({ refused: 'no' }), ''), '');
});

test('it says whose run it reads, and one never run', () => {
  assert.equal(runsSaid(view({ runs: [['LOM', 3]] })), "It reads LOM's run 3, the last made, and the next run's dates only once that's made.");
  assert.equal(runsSaid(view({ runs: [['LOM', null]] })), "LOM hasn't been run, so there are no dates to read yet.");
  assert.equal(runsSaid(view({})), '');
});

test('how a rate is set is read from its rows, and typed again keeps the one read everywhere', () => {
  const r = (where, from, rate) => ({ unit: 'EX1', process: 'Waste', where, from, rate });
  const way = (...rows) => rateWay(rows, rows.map((_, i) => i));
  assert.equal(way(r('', '', '1900')), 'typed');
  assert.equal(way(r('strip: 2', '', '1700'), r('', '', '1900')), 'place');
  assert.equal(way(r('strip: 2', '', '1700'), r('', '2027-03-01', '1900')), 'date');
  assert.equal(way(r('', '2027-03-01', '1900'), r('', '', '=row.waste')), 'formula');
  assert.deepEqual(typedFrom([r('strip: 2', '', '1700'), r('', '', '1900')], [0, 1]), { keep: 1, rate: '1900' });
  assert.deepEqual(typedFrom([r('strip: 2', '', '1700'), r('', '', '=row.waste')], [0, 1]), { keep: 1, rate: '1700' });
  assert.deepEqual(typedFrom([r('', '2027-03-01', 'Haul › rate')], [0]), { keep: 0, rate: '' });
  assert.equal(typedFrom([], []), null);
});
