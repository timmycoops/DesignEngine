// Levels are the structure, fields sit inside it (decision 0118, the Levels and fields plan's workstream 2): levels named
// before any data, an input's fill line, and the grid's level columns first. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addFromData, addLevel, addPositions, fillsAll, fillWords, LEVEL_SETS, levelSet, levelsFirst, offWords, pastedPositions, rowsWords, setFixed, takePosition } from '../src/panels/levelWords.ts';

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

test('positions typed make the level Fixed, added at the end, those on it already said (0119)', () => {
  const levels = [{ name: 'Strip', positions: ['3'] }, { name: 'Block', positions: [] }];
  const done = addPositions(levels, 0, ['3', '4', '5']);
  assert.deepEqual(done.levels[0], { name: 'Strip', positions: ['3', '4', '5'], fixed: true });
  assert.deepEqual(done.already, ['3']);
  assert.equal(done.levels[1], levels[1], 'other levels untouched');
  assert.deepEqual(takePosition(done.levels, 0, '4')[0].positions, ['3', '5']);
  assert.equal(setFixed(done.levels, 0, false)[0].fixed, false);
});

test('rows off a Fixed list are listed by word; Add what the data brings takes all but the blank (0119)', () => {
  const off = [
    { level: 'Block', word: 'B1O', rows: [8] },
    { level: 'Block', word: '', rows: [9, 10] },
    { level: 'Seam', word: 'LL', rows: [1] },
  ];
  assert.deepEqual(offWords(off, 'Block'), [
    { word: 'B1O', rows: 1 },
    { word: '', rows: 2 },
  ]);
  const levels = [{ name: 'Block', positions: ['B1', 'B2'], fixed: true }];
  assert.deepEqual(addFromData(levels, 0, off)[0].positions, ['B1', 'B2', 'B1O']);
  assert.equal(rowsWords(0), 'no rows yet');
  assert.equal(rowsWords(1), '1 row');
  assert.equal(rowsWords(1436), '1,436 rows');
  assert.equal(rowsWords(undefined), '');
});

test('a column pasted from Excel is laid in as words set off by commas, after what is typed', () => {
  assert.equal(pastedPositions('', 'B1\r\nB2\r\nB3\r\n'), 'B1, B2, B3');
  assert.equal(pastedPositions('U, M,', 'L\tLL'), 'U, M, L, LL');
  assert.equal(pastedPositions('1-5', '\r\n'), '1-5');
});
