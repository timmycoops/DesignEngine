// The pit on the Schedule side's Equipment (decision 0131, S6c): solids coloured by units, lines and order, blocks with
// nothing to dig dotted, a stroke's blocks on and off a line, the route, and Across units. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { acrossUnits, blocksPicked, coverBars, leavesPicked, LINE_COLOURS, lineColour, lineLabels, lineShade, MOST_LINE_LABELS, ON_NO_PATH, orderRamp, paintByGroups, paintByLines, paintByOrder, paintByUnits, pitLabels, routeOf, strokeOn, towardWhite } from '../src/panels/pitPaint.ts';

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

test('the pit by a grouping: each solid in the colour of its leaf, those in no group pale and counted', () => {
  // The Groups view lists its leaves in another order than the solids: L before U.
  const groups = {
    blocks: [['S1', 'B1'], ['S1', 'B2'], ['S2', 'B1'], ['S2', 'B2']],
    leaf_block: [0, 0, 1, 1, 2, 2, 3, 3],
    horizons: ['L', 'U'],
    leaf_horizon: [0, 1, 0, 1, 0, 1, 0, 1],
  };
  const out = paintByGroups(MAP, groups, [1, 0, 1, 0, 2, 0, -1, -1], COLOURS);
  assert.deepEqual([...out.paint].map(([id, c]) => [id, c]), [['a', 0xff0000], ['b', 0x00ff00], ['c', 0xff0000], ['d', 0x00ff00], ['e', 0xff0000], ['f', 0x0000ff], ['g', 0xd4d4d8], ['h', 0xd4d4d8]]);
  assert.equal(out.left, 2);
});

test('picked solids are their horizons, once each, those not of the table left out', () => {
  assert.deepEqual(leavesPicked(MAP, ['c', 'a', 'x', 'c']), [['S1', 'B2', 'U'], ['S1', 'B1', 'U']]);
});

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

test('by lines: each line its own colour, as the table has it; another row paler while one is lit; by order dark first, pale after the play', () => {
  // The unit's lines are 1, 2 and 3 on its table: line 2's colour is the second whether line 1 digs anything or not.
  const lines = paintByLines(ORDER, MAP, [1, 2, 3], null);
  assert.equal(lines.paint.get('c'), lineColour(0));
  assert.equal(lines.paint.get('f'), lineColour(1));
  assert.notEqual(lineColour(0), lineColour(1));
  assert.deepEqual([...lines.dotted], ['h']);
  const onlyTwo = paintByLines({ ...ORDER, ids: ['e', 'f'], order: [1, 2], line: [2, 2], row: [3, 3] }, MAP, [1, 2, 3], null);
  assert.equal(onlyTwo.paint.get('e'), lineColour(1), 'line 2 keeps its colour with line 1 digging nothing');
  // With no table lines, the path's own in order.
  assert.equal(paintByLines(ORDER, MAP, [], null).paint.get('f'), lineColour(1));
  const lit = paintByLines(ORDER, MAP, [1, 2, 3], 3);
  assert.equal(lit.paint.get('c'), towardWhite(lineColour(0), 0.75));
  assert.equal(lit.paint.get('e'), lineColour(1));
  // A line of two rows lit whole (0133), its route through both.
  const both = { ...ORDER, row: [1, 2, 3, 3] };
  const whole = paintByLines(both, MAP, [1, 2, 3], [1, 2]);
  assert.deepEqual(['c', 'a', 'e'].map((id) => whole.paint.get(id)), [lineColour(0), lineColour(0), towardWhite(lineColour(1), 0.75)]);
  assert.deepEqual(routeOf(both, [1, 2]), ['c', 'a']);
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

test('line colours: eight told apart, a ninth line the first again', () => {
  assert.equal(new Set(LINE_COLOURS).size, 8);
  assert.equal(lineColour(8), lineColour(0));
  assert.equal(lineColour(-1), lineColour(7));
});

// A pit of three strips (S1, S2, S10: S10 sorts last) running north, blocks B1..B3 10 m apart going south, strips 20 m
// apart going east; two seams a block, one over the other.
const PLACES = (() => {
  const ids = [], words = [], at = [];
  ['S1', 'S2', 'S10'].forEach((s, i) =>
    ['B1', 'B2', 'B3'].forEach((b, j) =>
      ['U', 'L'].forEach((seam, k) => {
        ids.push(`${s}${b}${seam}`);
        words.push(['Pit A', s, b, seam]);
        at.push([1000 + 20 * i, 5000 - 10 * j, 100 - 5 * k]);
      }),
    ),
  );
  return { ids, words, to_block: 3, at };
})();

test('strips named beyond their first block, blocks beside the first strip, the spacing a block apart', () => {
  const { labels, spacing } = pitLabels(PLACES);
  assert.equal(spacing, 10);
  const strips = labels.filter((l) => l.kind === 'strip');
  assert.deepEqual(strips.map((l) => l.text), ['S1', 'S2', 'S10'], 'strips in natural order');
  // North of B1 (away from B2), 0.85 of a block on, at the top of the block's solids.
  assert.deepEqual(strips[0].at.map((v) => Math.round(v * 10) / 10), [1000, 5008.5, 100]);
  assert.deepEqual(strips.map((l) => l.step), [0, 1, 2]);
  const blocks = labels.filter((l) => l.kind === 'block');
  assert.deepEqual(blocks.map((l) => l.text), ['B1', 'B2', 'B3']);
  // West of S1 (away from S2), 0.8 of the 15 m cap (1.5 blocks) since the strips are 20 m apart.
  assert.deepEqual(blocks[1].at.map((v) => Math.round(v * 10) / 10), [988, 4990, 100]);
  // A table with no strip level: no names, the spacing still worked out.
  const flat = pitLabels({ ids: ['a', 'b'], words: [['B1'], ['B2']], to_block: 1, at: [[0, 0, 0], [0, 7, 0]] });
  assert.deepEqual(flat, { labels: [], spacing: 7 });
  assert.deepEqual(pitLabels({ ids: [], words: [], to_block: 2, at: [] }), { labels: [], spacing: 0 });
});

test('a block on the path named by its line or its place in the order, once though its seams lie one over another', () => {
  const order = { ids: ['x', 'y', 'z'], order: [1, 2, 3], line: [1, 1.5, 2], row: [1, 2, 3], at: [[0, 0, 10], [0, 0, 5], [10, 0, 10]] };
  assert.deepEqual(lineLabels(order, 'lines').map((l) => l.text), ['1', '2']);
  assert.deepEqual(lineLabels(order, 'order').map((l) => [l.text, l.step]), [['1', 0], ['3', 1]]);
});

test('a path over more blocks than can be named has none of them named', () => {
  const path = (n) => {
    const each = Array.from({ length: n }, (_, k) => k);
    return { ids: each.map(String), order: each, line: each.map(() => 1), row: each.map(() => 1), at: each.map((k) => [k * 10, 0, 0]) };
  };
  assert.equal(lineLabels(path(MOST_LINE_LABELS), 'lines').length, MOST_LINE_LABELS);
  assert.deepEqual(lineLabels(path(MOST_LINE_LABELS + 1), 'lines'), []);
});

test('what the paths cover as bars: each unit with tasks on a process, shared and on no path, the longest bar', () => {
  const bars = coverBars({
    units: [
      { unit: 'EX1', process: 'Waste dig', tasks: 69, hours: 1442 },
      { unit: 'EX2', process: 'Waste dig', tasks: 133, hours: 4251 },
      { unit: 'DZ1', process: 'waste dig', tasks: 0, hours: 0 },
      { unit: 'LD1', process: 'Coal dig', tasks: 20, hours: 300 },
    ],
    processes: [
      { process: 'Waste dig', open: false, shared: 123, gap: 0 },
      { process: 'Coal dig', open: true, shared: 0, gap: 0 },
    ],
  });
  assert.deepEqual(bars.map((b) => [b.process, b.units.map((u) => u.unit), b.most]), [['Waste dig', ['EX1', 'EX2'], 133], ['Coal dig', ['LD1'], 20]]);
  assert.equal(bars[0].shared, 123);
  assert.equal(bars[1].open, true);
});
