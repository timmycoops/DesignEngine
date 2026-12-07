// What a Run changed (decision 0121, decision 9; ws5): each number's difference by node, the leaves changed, Changed
// only's nodes, and the line after it, on a made-up strip of two blocks whose numbers are known. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { cellDiffs, changedNodes, diffText, leavesChanged, runLine } from '../src/panels/runDiff.ts';
import { forgetRun, onRuns, ranFrom, revisionsRun, runOf } from '../src/panels/tableRuns.ts';

const field = (column, unit, values, words = null) => {
  const parts = column.split('\\');
  return { column, folders: parts.slice(0, -1), name: parts[parts.length - 1], unit, values, words };
};
// Strip 3: its total, then blocks B1 and B2 across as leaves.
const columns = [
  { path: ['3'], label: 'Total', depth: 0, leaves: 2 },
  { path: ['3', 'B1'], label: 'B1', depth: 1, leaves: 1 },
  { path: ['3', 'B2'], label: 'B2', depth: 1, leaves: 1 },
];
const table = (rom, waste, ash, closes = true) => ({
  levels: ['strip', 'block'],
  node: ['3'],
  columns,
  hidden: 0,
  fields: [
    field('ROM\\Coal\\tonnes', 't', [rom[0] + rom[1], ...rom]),
    field('ROM\\Waste\\volume', 'm3', [waste[0] + waste[1], ...waste]),
    // Ash weighted by tonnes over the strip.
    field('ROM\\Coal\\as', '%', [(ash[0] * rom[0] + ash[1] * rom[1]) / (rom[0] + rom[1]), ...ash]),
    field('ROM\\Coal\\seam', '', [null, null, null], ['U', 'U', 'U']),
    field('Summary\\Balance\\Total\\imported', 'm3', [1000, 500, 500]),
    field('Summary\\Balance\\Total\\unaccounted_rom', 'm3', closes ? [0, 0, 0] : [12, 12, 0]),
  ],
});

// Before: B1 100 t at 10 % ash, B2 200 t at 13 %. After a roof loss change: B2 160 t at 12 %; B1 as it was.
const before = table([100, 200], [5000, 7000], [10, 13]);
const after = table([100, 160], [5000, 7040], [10, 12]);

test("each number's difference by node: after less before, none where nothing changed or for words", () => {
  const d = cellDiffs(before, after);
  assert.deepEqual(d.get('ROM\\Coal\\tonnes'), [-40, null, -40]);
  assert.deepEqual(d.get('ROM\\Waste\\volume'), [40, null, 40]);
  // The strip's ash, weighted by tonnes: 12.0 before ((1,000 + 2,600) / 300), 11.4 after ((1,000 + 1,920) / 260).
  const ash = d.get('ROM\\Coal\\as');
  assert.ok(Math.abs(ash[0] - (2920 / 260 - 3600 / 300)) < 1e-12);
  assert.equal(ash[1], null);
  assert.equal(d.has('ROM\\Coal\\seam'), false, 'a field of words has no difference');
  assert.equal(d.has('Summary\\Balance\\Total\\imported'), false, 'a field the same everywhere is left out');
});

test("a node the table hadn't before has no difference, and nothing before is nothing shown", () => {
  const more = { ...after, columns: [...columns, { path: ['3', 'B3'], label: 'B3', depth: 1, leaves: 1 }], fields: after.fields.map((f) => ({ ...f, values: [...f.values, 50], words: f.words ? [...f.words, 'U'] : null })) };
  assert.equal(cellDiffs(before, more).get('ROM\\Coal\\tonnes')[3], null);
  assert.equal(cellDiffs(null, after).size, 0);
});

test('a difference as shown: signed, to its places, a change smaller than the last place still said', () => {
  assert.equal(diffText(-40, 't'), '−40.0');
  assert.equal(diffText(1234.56, 'm3'), '+1,234.6');
  assert.equal(diffText(0.004, 't'), '+<0.1');
});

test('the leaves changed: B2 alone; a leaf gone or new counts; Changed only keeps it and the nodes above it', () => {
  assert.deepEqual(leavesChanged(before, after), [['3', 'B2']]);
  assert.deepEqual(leavesChanged(before, before), []);
  const gone = { ...after, columns: columns.slice(0, 2), fields: after.fields.map((f) => ({ ...f, values: f.values.slice(0, 2), words: f.words ? f.words.slice(0, 2) : null })) };
  assert.deepEqual(leavesChanged(before, gone), [['3', 'B2']]);
  const keep = changedNodes([['3', 'B2']]);
  assert.deepEqual([...keep].sort(), ['', '3', '3\u0001B2']);
});

test('the line after a Run: ROM coal, waste and ash before → after, the leaves changed, the balance closing', () => {
  assert.equal(runLine(before, after, 1, false), 'ROM coal 300.0 → 260.0 t (−40.0); Waste 12,000.0 → 12,040.0 m³ (+40.0); ROM ash 12.00 → 11.23 % (−0.77); 1 of 2 leaves changed; the balance closes');
  assert.equal(runLine(before, before, 0, false), 'No total changed; 0 of 2 leaves changed; the balance closes');
  assert.match(runLine(before, table([100, 160], [5000, 7040], [10, 12], false), 1, true), /1 of 2 leaves changed \(the first 5,000 compared\); the balance doesn't close: Unaccounted, to ROM$/);
});

test("a table's Run kept for its tab, the newest counted, forgotten when put back", () => {
  let told = 0;
  const stop = onRuns(() => told++);
  ranFrom('t1', 4, 5, 17);
  const first = runOf('t1');
  ranFrom('t1', 5, 7, 21);
  assert.deepEqual({ before: runOf('t1').before, after: runOf('t1').after, mark: runOf('t1').mark }, { before: 5, after: 7, mark: 21 });
  assert.ok(runOf('t1').n > first.n);
  forgetRun('t1');
  assert.equal(runOf('t1'), null);
  assert.equal(told, 3);
  stop();
});

test("a Run's revisions from its records: read before the first write, the last write after; none when it didn't revise the table", () => {
  const rec = (inputs, outputs) => ({ inputs, outputs });
  const records = [
    rec([{ id: 'p', revision: 2 }], [{ id: 'p', revision: 3, change: 'revised' }]),
    rec([{ id: 't1', revision: 4 }], [{ id: 't1', revision: 5, change: 'revised' }]),
    rec([{ id: 't1', revision: 5 }], [{ id: 't1', revision: 6, change: 'revised' }, { id: 'x', revision: 1, change: 'made' }]),
  ];
  assert.deepEqual(revisionsRun('t1', records), { before: 4, after: 6 });
  assert.deepEqual(revisionsRun('t1', [rec([], [{ id: 't1', revision: 9, change: 'revised' }])]), { before: 8, after: 9 }, 'no read said: the one before the first write');
  assert.equal(revisionsRun('t1', records.slice(0, 1)), null);
  assert.equal(revisionsRun('t1', []), null);
});
