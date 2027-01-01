// The table screen (decision 0121, workstream 2): the total last, Find, Down to, the columns on
// screen, and the look kept with the project. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { columnsOnScreen, columnsShown, findNode, openedDownTo, openedTo } from '../src/panels/reservesTable.ts';
import { LOOK, lookOf, lookRead, looksFrom, looksReading, looksToKeep, lookToKeep, setLook } from '../src/panels/tableLook.ts';

test('the total is the last column, or gone with the switch off', () => {
  // The engine sends the total first (depth 0), then the nodes.
  const columns = [{ depth: 0 }, { depth: 1 }, { depth: 1 }, { depth: 2 }];
  assert.deepEqual(columnsShown(columns, true), [1, 2, 3, 0]);
  assert.deepEqual(columnsShown(columns, false), [1, 2, 3]);
  // A leaf picked has only its total: it shows whatever the switch says.
  assert.deepEqual(columnsShown([{ depth: 0 }], false), [0]);
});

// Pit › strips 3 and 13 › blocks.
const node = (path, children = []) => ({ path, children });
const tree = node([], [
  node(['Pit'], [
    node(['Pit', '3'], [node(['Pit', '3', 'B1']), node(['Pit', '3', 'B7'])]),
    node(['Pit', '13'], [node(['Pit', '13', 'B7'])]),
  ]),
]);

test('Find takes its words in order, whole words before the start of one, the nearest the top first', () => {
  assert.deepEqual(findNode(tree, '3 b7'), ['Pit', '3', 'B7']);
  assert.deepEqual(findNode(tree, '13'), ['Pit', '13']);
  // "1" is no whole value, so the start of one: strip 13 comes before block B1, being nearer the top.
  assert.deepEqual(findNode(tree, '1'), ['Pit', '13']);
  assert.deepEqual(findNode(tree, 'b1'), ['Pit', '3', 'B1']);
  assert.equal(findNode(tree, 'b7 3'), null, 'words in order down the levels');
  assert.equal(findNode(tree, '  '), null);
});

test('Down to opens every node above the level, and a node found opens the way to it', () => {
  const k = (p) => p.join('/');
  assert.deepEqual([...openedDownTo(tree, 1, k)], ['']);
  assert.deepEqual([...openedDownTo(tree, 2, k)], ['', 'Pit']);
  assert.deepEqual([...openedDownTo(tree, 3, k)], ['', 'Pit', 'Pit/3', 'Pit/13']);
  assert.deepEqual(openedTo(['Pit', '3', 'B7'], k), ['', 'Pit', 'Pit/3']);
});

test('only the columns on screen are drawn, a few spare either side', () => {
  assert.deepEqual(columnsOnScreen(5000, 96, 0, 960, 4), { first: 0, end: 14 });
  assert.deepEqual(columnsOnScreen(5000, 96, 96 * 100, 960, 4), { first: 96, end: 114 });
  assert.deepEqual(columnsOnScreen(5000, 96, 96 * 4995, 960, 4), { first: 4991, end: 5000 });
  assert.deepEqual(columnsOnScreen(0, 96, 0, 960), { first: 0, end: 0 });
});

test('a table opens on its Breakdown, the whole table picked, its leaves across and the total last, no sheet beside it, unsorted, no field hidden', () => {
  assert.deepEqual(LOOK, { show: 'breakdown', across: 'leaves', total: true, follow: true, fields: 'key', node: [], folded: [], sheet: null, width: null, sort: null, hidden: [] }, 'no sheet open, each at its own width');
  assert.deepEqual(lookOf('never seen'), LOOK);
});

test('a look is saved as only what differs, and read back whatever was saved', () => {
  assert.deepEqual(lookToKeep(LOOK), {});
  assert.deepEqual(lookToKeep({ ...LOOK, show: 'grid', total: false, node: ['Pit', '3'] }), { show: 'grid', total: false, node: ['Pit', '3'] });
  assert.deepEqual(lookRead({ show: 'balance', across: 'children', node: ['Pit'] }), { ...LOOK, show: 'balance', across: 'children', node: ['Pit'] });
  // Anything it can't read is left as a table opens.
  assert.deepEqual(lookRead({ show: 'cube', total: 'yes', node: [3], folded: 'x' }), LOOK);
  // Analyse's Chart is kept as the view too, and its sheets; the Pivot table, a page until 0149, opens as the chart it's under.
  assert.equal(lookRead({ show: 'pivot' }).show, 'chart');
  assert.equal(lookRead({ show: 'chart', sheet: 'ranges' }).sheet, 'ranges');
  assert.deepEqual(lookRead(null), LOOK);
});

test("each table keeps its own look, and another project's replace them", () => {
  looksFrom(null);
  setLook('a', { show: 'grid' });
  setLook('b', { across: 'children', folded: ['Loss'] });
  setLook('c', { show: 'breakdown' });
  assert.equal(lookOf('a').show, 'grid');
  assert.equal(lookOf('b').show, 'breakdown');
  assert.deepEqual(looksToKeep(), { a: { show: 'grid' }, b: { across: 'children', folded: ['Loss'] } });
  looksReading();
  looksFrom({ d: { total: false } });
  assert.deepEqual(lookOf('a'), LOOK);
  assert.equal(lookOf('d').total, false);
});

test("a sheet opened while the project's looks are being read stays open, over what was kept", () => {
  looksReading();
  setLook('a', { sheet: 'dataflow' });
  setLook('elsewhere', { sheet: 'fields' });
  looksFrom({ a: { show: 'grid', sheet: 'levels' }, b: { show: 'balance' } }, (t) => t !== 'elsewhere');
  assert.deepEqual(lookToKeep(lookOf('a')), { show: 'grid', sheet: 'dataflow' }, 'what was asked wins, the rest as kept');
  assert.equal(lookOf('b').show, 'balance');
  assert.deepEqual(lookOf('elsewhere'), LOOK, 'a table of another project is not carried in');
  // Asked once: the next read starts from its own.
  looksReading();
  looksFrom(null);
  assert.deepEqual(lookOf('a'), LOOK);
});

test('the open sheet and its width are kept with the project; a width out of reason is brought back in', () => {
  looksFrom({ a: { sheet: 'parameters', width: 900 }, b: { sheet: 'nonsense', width: 5 }, c: { width: 'wide' } });
  assert.equal(lookOf('a').sheet, 'parameters');
  assert.equal(lookOf('a').width, 900);
  assert.equal(lookOf('b').sheet, null, 'a sheet it does not know is none');
  assert.equal(lookOf('b').width, 320, 'too narrow, widened to the least');
  assert.equal(lookOf('c').width, null, 'not a number: the sheet keeps its own');
  setLook('c', { sheet: 'ready' });
  assert.deepEqual(lookToKeep(lookOf('c')), { sheet: 'ready' }, 'only what differs is saved');
  assert.deepEqual(looksToKeep().a, { sheet: 'parameters', width: 900 });
  looksFrom({});
});
