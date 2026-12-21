// The pit on the Schedule side's Equipment (decision 0131, S6c): solids coloured by units, lines and order, blocks with
// nothing to dig dotted, a stroke's blocks on and off a line, the route, and Across units. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { acrossUnits, blocksPicked, lineShade, ON_NO_PATH, orderRamp, paintByLines, paintByOrder, paintByUnits, routeOf, strokeOn, towardWhite } from '../src/panels/pitPaint.ts';

// Two strips of two blocks, two seams each (U over L): solids a..h. S2 B2's L has nothing to dig (no task).
const MAP = {
  ids: ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'],
  words: [
    ['S1', 'B1', 'U'], ['S1', 'B1', 'L'], ['S1', 'B2', 'U'], ['S1', 'B2', 'L'],
    ['S2', 'B1', 'U'], ['S2', 'B1', 'L'], ['S2', 'B2', 'U'], ['S2', 'B2', 'L'],
  ],
  to_block: 2,
  task: [true, true, true, true, true, true, true, false],
  // EX1 (0) first on S1, EX2 (1) on S2; S2 B2 U on no path.
  takers: [[0, 1], [0], [0], [0], [1, 0], [1], [], []],
};
const COLOURS = [0xff0000, 0x00ff00, 0x0000ff];

test('colours mix toward white, a line shaded by its place, the order ramp from dark to pale', () => {
  assert.equal(towardWhite(0x000000, 0.5), 0x808080);
  assert.equal(towardWhite(0x2563eb, 0), 0x2563eb);
  assert.equal(lineShade(0x000000, 0, 3), 0x000000);
  assert.equal(lineShade(0x000000, 2, 3), towardWhite(0, 0.55));
  assert.equal(orderRamp(0), 0x1e3a8a);
  assert.equal(orderRamp(1), 0xfcd34d);
  assert.equal(orderRamp(0.5), 0x0d9488);
});

test('by units: the first choice colours a block, shared ones counted, no path red, nothing to dig dotted', () => {
  const p = paintByUnits(MAP, COLOURS);
  assert.equal(p.paint.get('a'), 0xff0000);
  assert.equal(p.paint.get('e'), 0x00ff00);
  assert.equal(p.paint.get('g'), ON_NO_PATH);
  assert.deepEqual([...p.dotted], ['h']);
  assert.equal(p.shared, 2);
  assert.equal(p.none, 1);
  // One unit alone: EX1 strong where it's first, pale where it's after EX2, the rest grey.
  const one = paintByUnits(MAP, COLOURS, 0);
  assert.equal(one.paint.size, 1, 'only the block on no path keeps its red');
  assert.deepEqual([...one.levelOf], [['a', 2], ['b', 2], ['c', 2], ['d', 2], ['e', 1]]);
});

const ORDER = { ids: ['c', 'a', 'e', 'f'], order: [1, 2, 3, 4], line: [1, 1, 2, 2], row: [1, 1, 3, 3] };

test('by lines: a line a shade, another row paler while one is lit; by order dark first, pale after the play', () => {
  const lines = paintByLines(ORDER, MAP, 0x000000, null);
  assert.equal(lines.paint.get('c'), 0x000000);
  assert.equal(lines.paint.get('f'), lineShade(0, 1, 2));
  assert.deepEqual([...lines.dotted], ['h']);
  const lit = paintByLines(ORDER, MAP, 0x000000, 3);
  assert.equal(lit.paint.get('c'), towardWhite(0, 0.75));
  assert.equal(lit.paint.get('e'), lineShade(0, 1, 2));
  const order = paintByOrder(ORDER, MAP, null);
  assert.equal(order.paint.get('c'), orderRamp(0));
  assert.equal(order.paint.get('f'), orderRamp(1));
  const playing = paintByOrder(ORDER, MAP, null, 2);
  assert.deepEqual([...playing.paint.keys()], ['c', 'a']);
  assert.deepEqual([...playing.levelOf], [['e', 1], ['f', 1]]);
});

test('the route runs in the path order, a lit row alone, up to where the play is', () => {
  assert.deepEqual(routeOf(ORDER, null), ['c', 'a', 'e', 'f']);
  assert.deepEqual(routeOf(ORDER, 3), ['e', 'f']);
  assert.deepEqual(routeOf(ORDER, null, 3), ['c', 'a', 'e']);
});

test('a pick is its blocks once each; a stroke takes a block on the line off and puts one off it on', () => {
  assert.deepEqual(blocksPicked(MAP, ['a', 'b', 'zz', 'g']), [['S1', 'B1'], ['S2', 'B2']]);
  // The line keeps S1 B1 (solid a): stroking a (or its L, b) takes S1 B1 off; stroking g puts S2 B2 on.
  const s = strokeOn(MAP, ['b', 'g'], new Set(['a']));
  assert.deepEqual(s.takeOff, [['S1', 'B1']]);
  assert.deepEqual(s.putOn, [['S2', 'B2']]);
});

test('across units: a range a row by process, a unit a column, the class a line names after the units', () => {
  const lines = [
    { row: 1, who: 'EX1', line: 1, process: 'Waste dig', place_said: 'strip: S1' },
    { row: 2, who: 'EX2', line: 1, process: 'Waste dig', place_said: 'strip: S2' },
    { row: 3, who: 'PC', line: 2, process: 'Waste dig', place_said: '' },
    { row: 4, who: 'ex2', line: 3, process: 'waste DIG', place_said: 'Strip: s1' },
    { row: 5, who: 'LD1', line: 1, process: 'Coal dig', place_said: 'strip: S1' },
  ];
  const a = acrossUnits(lines, ['EX1', 'EX2', 'LD1']);
  assert.deepEqual(a.columns, ['EX1', 'EX2', 'LD1', 'PC']);
  assert.deepEqual(a.rows.map((r) => `${r.process} ${r.place}`), ['Coal dig strip: S1', 'Waste dig strip: S1', 'Waste dig strip: S2', 'Waste dig everywhere']);
  const s1 = a.rows[1].cells.map((c) => c.map((x) => x.line).join(','));
  assert.deepEqual(s1, ['1', '3', '', '']);
  assert.deepEqual(a.rows[3].cells[3], [{ line: 2, row: 3 }]);
});
