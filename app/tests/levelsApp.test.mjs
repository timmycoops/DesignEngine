// Levels are the structure, fields sit inside it (decision 0118, the Levels and fields plan's workstream 2): levels named
// before any data, an input's fill line, and the grid's level columns first. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addFromData, addLevel, addPositions, fillsAll, fillWords, insertPositions, LEVEL_SETS, levelSet, levelsFirst, listChange, listSummary, listText, movePositions, offWords, orderPositions, pastedPositions, POSITION_ORDERS, rowsWords, setFixed, sideBySide, sideBySideTsv, takePosition } from '../src/panels/levelWords.ts';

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

// Levels… as a table (0119): Block B01 to B12, B01 to B08 with rows as the solids come (B03 first), B09 to B12 none yet.
const blocks = Array.from({ length: 12 }, (_, i) => `B${String(i + 1).padStart(2, '0')}`);
const rowsOf = { B01: 8, B02: 8, B03: 8, B04: 8, B05: 6, B06: 6, B07: 4, B08: 4, B09: 0, B10: 0, B11: 0, B12: 0 };
const firstOf = { B03: 0, B01: 8, B02: 16, B04: 24, B05: 32, B06: 38, B07: 44, B08: 48 };
const data = { rows: (w) => rowsOf[w], first: (w) => (w in rowsOf ? (firstOf[w] ?? null) : undefined) };

test('a list is put in order: natural, A–Z, Z–A, reversed, most rows first, or as the data brings them', () => {
  assert.deepEqual(POSITION_ORDERS.map((o) => o.label), ['Natural', 'A–Z', 'Z–A', 'Reverse', 'Most rows', 'As the data brings them']);
  assert.deepEqual(orderPositions(['B10', 'B2', 'B1'], 'natural', data), ['B1', 'B2', 'B10']);
  assert.deepEqual(orderPositions(['B10', 'B2', 'B1'], 'az', data), ['B1', 'B10', 'B2'], 'as words');
  assert.deepEqual(orderPositions(['B1', 'B10', 'B2'], 'za', data), ['B2', 'B10', 'B1']);
  assert.deepEqual(orderPositions(['U', 'M', 'L'], 'reverse', data), ['L', 'M', 'U']);
  // Most rows first; ties and those with none keep their order.
  assert.deepEqual(orderPositions(['B09', 'B07', 'B05', 'B01', 'B02'], 'rows', data), ['B01', 'B02', 'B05', 'B07', 'B09']);
  // As the data brings them: B03's solids came first; an empty node, then a word typed since, last in their order.
  assert.deepEqual(orderPositions(['B13', 'B09', 'B02', 'B01', 'B03'], 'data', data), ['B03', 'B01', 'B02', 'B13', 'B09']);
  assert.deepEqual(orderPositions(['L', 'U', 'M'], 'model', { ...data, horizons: ['U', 'M', 'L'] }), ['U', 'M', 'L']);
});

test('picked positions move as a block, to the top, up, down or to the bottom; typed ones go in at the end or above the pick', () => {
  const list = ['A', 'B', 'C', 'D', 'E'];
  assert.deepEqual(movePositions(list, ['C', 'E'], 'top'), ['C', 'E', 'A', 'B', 'D']);
  assert.deepEqual(movePositions(list, ['C', 'D'], 'up'), ['A', 'C', 'D', 'B', 'E']);
  assert.deepEqual(movePositions(list, ['C', 'D'], 'down'), ['A', 'B', 'E', 'C', 'D']);
  assert.deepEqual(movePositions(list, ['A'], 'up'), list, 'at the top already');
  assert.deepEqual(movePositions(list, ['B'], 'bottom'), ['A', 'C', 'D', 'E', 'B']);
  assert.deepEqual(movePositions(list, [], 'top'), list);
  assert.deepEqual(insertPositions(blocks, 'B13, B14', null).list.slice(-3), ['B12', 'B13', 'B14']);
  const above = insertPositions(['B01', 'B02', 'B03'], 'B02A\nB01', 'B02');
  assert.deepEqual([above.list, above.added, above.already], [['B01', 'B02A', 'B02', 'B03'], ['B02A'], ['B01']]);
  assert.deepEqual(insertPositions(['S1'], 'S2-S4', null).list, ['S1', 'S2', 'S3', 'S4']);
  assert.equal(insertPositions(blocks, 'B13, B13', null), 'B13 is listed twice');
});

test('a list edited as text: written short, what would change said before it is applied, rows coming off named', () => {
  assert.equal(listText(blocks), 'B01-B12');
  assert.equal(listText(['U', 'U-L', 'L', 'LL']), 'U, U-L, L, LL');
  assert.deepEqual(listChange(blocks, 'B01-B12', data.rows), { said: 'No change: 12 positions', warn: false });
  const longer = listChange(blocks, 'B01-B14', data.rows);
  assert.deepEqual([longer.said, longer.warn, longer.next.length], ['14 positions: 2 added, 0 taken off', false, 14]);
  const back = listChange(blocks, 'B02, B01, B03-B12', data.rows);
  assert.equal(back.said, '12 positions: 0 added, 0 taken off, the order changed');
  const fewer = listChange(blocks, 'B01-B06, X', data.rows);
  assert.equal(fewer.said, '7 positions: 1 added, 6 taken off; B07, B08 have rows that would be off the list');
  assert.equal(fewer.warn, true);
  assert.deepEqual(listChange(blocks, 'B01, B01', data.rows), { said: 'B01 is listed twice', warn: true });
});

test('the levels table sums each list up, and Side by side lays every list in a column for Excel', () => {
  assert.equal(listSummary(blocks), 'B01 … B12 (12)');
  assert.equal(listSummary(['U', 'L']), 'U, L');
  assert.equal(listSummary([]), 'none yet');
  const levels = [
    { name: 'Strip', positions: ['3', '4'] },
    { name: 'Block', positions: ['B1', 'B2', 'B3'] },
    { name: 'Seam', positions: [] },
  ];
  assert.deepEqual(sideBySide(levels), [['3', 'B1', ''], ['4', 'B2', ''], ['', 'B3', '']]);
  assert.equal(sideBySideTsv(levels), 'Strip\tBlock\tSeam\r\n3\tB1\t\r\n4\tB2\t\r\n\tB3\t');
});
