// A Move step's moves in the Recipe and the Balance view (decision 0115, 5d): the block before and after, a destination a
// row, what the moves sent in and what left, and whether it balances; where a table's material ended. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { blockBalance, destinationOf, endRows, groupWords } from '../src/panels/stepMoves.ts';

const move = (from, to, bcm, into) => ({ column: 'Base › Pit › 1 › B1', from, to, bcm, step: 'loss', ...(into ? { into } : {}) });

// The loss column: 120,000 m³ in the ground; roof loss 1,000 m³ into OB, floor loss 500 into A-B, roof dilution 500 into A.
const moves = [move('1_B1_A', 'loss (roof) into 1 waste A', 1000, '1_B1_OB'), move('1_B1_A', 'loss (floor) into 3 waste B', 500, '1_B1_A-B'), move('1_B1_OB', 'dilution (roof) into 2 coal A', 500, '1_B1_A')];
const before = { ground: 120000 };
const after = { 'dilution (roof)': 500, ground: 118000, 'loss (floor)': 500, 'loss (roof)': 1000 };

test('the block before and after a Move step: ground first, each destination by what moved in and what left', () => {
  const b = blockBalance(before, after, moves);
  assert.deepEqual(
    b.rows.map((r) => [r.to, r.before, r.moved_in, r.moved_out, r.after]),
    [
      ['ground', 120000, 0, 2000, 118000],
      ['dilution (roof)', 0, 500, 0, 500],
      ['loss (floor)', 0, 500, 0, 500],
      ['loss (roof)', 0, 1000, 0, 1000],
    ],
  );
  assert.equal(b.before, 120000);
  assert.equal(b.after, 120000);
  assert.equal(b.moved, 2000);
  assert.equal(b.holds, true);
  assert.equal(b.why, null);
});

test('a piece moved on again leaves its first destination; the block still balances', () => {
  const again = [...moves, move('1_B1_A', 'discarded', 200)];
  const b = blockBalance(before, { ...after, 'loss (roof)': 800, discarded: 200 }, again);
  const roof = b.rows.find((r) => r.to === 'loss (roof)');
  assert.deepEqual([roof.before, roof.moved_in, roof.moved_out, roof.after], [0, 1000, 200, 800]);
  assert.equal(b.holds, true);
});

test("it doesn't balance where the block's total changes, or a destination grew by more than was moved into it", () => {
  const lost = blockBalance(before, { ...after, ground: 117000 }, moves);
  assert.equal(lost.holds, false);
  assert.match(lost.why, /less after the step by 1,000 m³/);
  const grew = blockBalance(before, { ground: 117500, 'loss (roof)': 2500 }, moves.slice(0, 1));
  assert.equal(grew.holds, false);
  assert.equal(grew.why, 'loss (roof) grew by more than the moves sent into it');
});

test('a destination in words without the section it went into; groups and ends in words', () => {
  assert.equal(destinationOf('loss (roof) into 1 waste A'), 'loss (roof)');
  assert.equal(destinationOf('thin loss'), 'thin loss');
  assert.equal(groupWords({ step: 'loss', to: 'loss (roof)', count: 1200, bcm: 1, tonnes: null }), 'loss (roof) by loss: 1,200 moves');
  assert.deepEqual(
    endRows({ 'underburden: ground': 50, discarded: 3, ground: 100 }).map((r) => [r.to, r.underburden]),
    [
      ['ground', false],
      ['discarded', false],
      ['underburden: ground', true],
    ],
  );
});
