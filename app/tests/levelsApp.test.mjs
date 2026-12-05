// Levels are the structure, fields sit inside it (decision 0118, the Levels and fields plan's workstream 2): levels named
// before any data, an input's fill line, and the grid's level columns first. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addLevel, fillsAll, fillWords, LEVEL_SETS, levelSet, levelsFirst } from '../src/panels/levelWords.ts';

test('a new table takes Strip › Block › Seam or Strip › Block › Bench in one click, positions to come', () => {
  assert.deepEqual(LEVEL_SETS.map((s) => s.join(' › ')), ['Strip › Block › Seam', 'Strip › Block › Bench']);
  assert.deepEqual(levelSet(LEVEL_SETS[0]), [
    { name: 'Strip', positions: [] },
    { name: 'Block', positions: [] },
    { name: 'Seam', positions: [] },
  ]);
});

test('a level typed in is a new name or a words field of its name, case ignored, and never one twice', () => {
  const strip = [{ name: 'Strip', positions: ['1', '2'] }];
  assert.deepEqual(addLevel([], ' Strip ', []), [{ name: 'Strip', positions: [] }], 'from nothing: its column made');
  assert.deepEqual(addLevel(strip, 'BLOCK', ['block', 'horizon']), [...strip, { name: 'block', positions: [] }], 'takes the field, keeping its name');
  assert.match(addLevel(strip, 'strip', []), /is a level already/);
  assert.match(addLevel(strip, '  ', []), /Type the level/);
  assert.match(addLevel(strip, 'Coal\\Seam', []), /folder/);
});

test("an input's fill line says what filled each level and how many rows went without", () => {
  assert.equal(fillWords({ level: 'Strip', from: 'strip', filled: 622, without: 0 }), 'Strip ← strip ✓');
  assert.equal(fillWords({ level: 'Seam', from: null, filled: 0, without: 622 }), 'Seam: not in it, 622 rows without one');
  assert.equal(fillWords({ level: 'Block', from: 'blk', filled: 7, without: 1 }), 'Block ← blk, 1 row without one');
  assert.equal(fillWords({ level: 'Bench', from: null, filled: 0, without: 1200 }), 'Bench: not in it, 1,200 rows without one');
  assert.equal(fillsAll([{ level: 'Strip', from: 'strip', filled: 3, without: 0 }]), true);
  assert.equal(fillsAll([{ level: 'Strip', from: 'strip', filled: 2, without: 1 }]), false);
  assert.equal(fillsAll([{ level: 'Seam', from: null, filled: 0, without: 0 }]), false, 'a level nothing fills is said even on no rows');
});

test("the grid shows the levels first, top down, then the fields in their own order", () => {
  const columns = ['input', 'coal', 'Seam', 'ash', 'Strip', 'Block'].map((name) => ({ name }));
  const order = levelsFirst(columns, ['Strip', 'Block', 'Seam']);
  assert.deepEqual(order.map((i) => columns[i].name), ['Strip', 'Block', 'Seam', 'input', 'coal', 'ash']);
  assert.deepEqual(levelsFirst(columns, []), [0, 1, 2, 3, 4, 5], 'no levels: as they were');
  assert.deepEqual(levelsFirst(columns, ['Pit', 'Seam']).map((i) => columns[i].name)[0], 'Seam', 'a level not shown is skipped');
});
