// The Tables side's list (decision 0108, workstream 4; Tables and Library, decision 0112): the items down the chain,
// what each object opens as, and the table the top row runs following what's opened. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { caseOpen, itemNow, listOf, makeTableFrom, OBJECTS, onItem, openItem, openObject, paramNow, resetItems, SECTIONS, sectionOf, setCase, tableViewNow, takeMakeFrom } from '../src/workspace/tablesSide.ts';
import { isItem, PANELS } from '../src/workspace/panels.ts';

const objects = [
  { id: 'blk', name: 'Pit blocks', kind: 'solid' },
  { id: 'base', name: 'Reserves Base', kind: 'table' },
  { id: 'csv', name: 'Spry export', kind: 'table' },
  { id: 'own', name: 'Objects formulas', kind: 'table', objects_own: true },
  { id: 'rom', name: 'Import to ROM', kind: 'dataflow' },
  { id: 'lib', name: 'shared', kind: 'script' },
  { id: 'res', name: 'Reserves assumptions', kind: 'parameter_table', attributes: { library: 'yes' } },
  { id: 'c50', name: 'Reserves 50m', kind: 'table' },
  { id: 'resb', name: 'Reserves assumptions (Base)', kind: 'parameter_table', attributes: { owner: 'base' } },
  { id: 'romb', name: 'Import to ROM (Base)', kind: 'dataflow', attributes: { owner: 'base' } },
];
const library = [{ name: 'Site mining factors', kind: 'parameter table', revision: 2 }];
const cases = [
  { table: 'base', name: 'Reserves Base', base: true },
  { table: 'c50', name: 'Reserves 50m', base: false },
];

test('the list runs down the chain: inputs, tables, library, schedule', () => {
  assert.deepEqual(
    SECTIONS.map((s) => s.title),
    ['Inputs', 'Tables', 'Library', 'Schedule'],
  );
  const rows = listOf(objects, cases, library);
  assert.deepEqual(
    rows.map((r) => `${r.section}:${r.id}`),
    ['inputs:objects', 'inputs:csv', 'case:base', 'case:c50', 'dataflows:rom', 'dataflows:res', 'dataflows:lib', 'dataflows:lib:Site mining factors', 'schedule:null'],
  );
  // A table's own dataflow and parameter tables aren't in the Library: they open inside it.
  assert.ok(!rows.some((r) => r.id === 'resb' || r.id === 'romb'));
  assert.equal(rows.find((r) => r.id === 'res').note, 'in the project');
  assert.equal(rows.find((r) => r.id === 'lib:Site mining factors').note, 'parameter table r2');
  // The order follows the sections', so the list draws each section's rows together.
  const order = SECTIONS.map((s) => s.id);
  assert.ok(rows.every((r, n) => n === 0 || order.indexOf(rows[n - 1].section) <= order.indexOf(r.section)));
});

test("a table that's run from no recipe is an input; the Objects table's own formulas are never listed; no Base", () => {
  const rows = listOf(objects, cases);
  assert.equal(rows.find((r) => r.id === 'csv').section, 'inputs');
  assert.ok(!rows.some((r) => r.id === 'own'));
  assert.equal(rows.find((r) => r.section === 'case' && r.id === 'base').note, '', 'every table alike: no case is Base (0112)');
  assert.equal(rows.find((r) => r.section === 'schedule').note, 'not built');
  assert.equal(rows[0].id, OBJECTS, 'the Objects table first, from Design');
});

test('an object opens in its section by its kind', () => {
  assert.equal(sectionOf('dataflow', false), 'dataflows');
  assert.equal(sectionOf('script', false), 'dataflows');
  assert.equal(sectionOf('parameter_table', false), 'dataflows');
  assert.equal(sectionOf('table', true), 'case');
  assert.equal(sectionOf('table', false), 'inputs');
  assert.equal(sectionOf('solid', false), null);
});

test('opening a table makes it the one the top row runs; a result is its grid; parameters open in the table', () => {
  resetItems();
  let told = 0;
  const stop = onItem(() => told++);
  openItem('dataflows', 'res');
  assert.deepEqual(itemNow(), { section: 'dataflows', id: 'res' }, 'no table open: parameters are the Library');
  openItem('case', 'c50');
  assert.deepEqual(itemNow(), { section: 'case', id: 'c50' });
  assert.equal(caseOpen(), 'c50');
  assert.equal(tableViewNow(), 'grid', 'a table opens on its grid');
  openItem('params', 'resb');
  assert.deepEqual(itemNow(), { section: 'case', id: 'c50' }, "parameters asked for: the open table's Parameters");
  assert.equal(tableViewNow(), 'parameters');
  assert.equal(paramNow(), 'resb');
  openItem('results', 'base');
  assert.equal(caseOpen(), 'base');
  assert.deepEqual(itemNow(), { section: 'case', id: 'base' }, 'a result opens as its table');
  assert.equal(tableViewNow(), 'grid');
  openItem('dataflows', 'rom');
  openItem('case');
  assert.deepEqual(itemNow(), { section: 'case', id: 'base' }, 'Tables asked for bare: the table it showed last');
  // An object a table owns opens in that table; the rest in the Library.
  openObject(objects.find((o) => o.id === 'romb'));
  assert.deepEqual(itemNow(), { section: 'case', id: 'base' });
  assert.equal(paramNow(), 'romb');
  openObject(objects.find((o) => o.id === 'res'));
  assert.deepEqual(itemNow(), { section: 'dataflows', id: 'res' });
  // The top row's table picked: the table open follows it.
  setCase('c50');
  assert.equal(caseOpen(), 'c50');
  assert.deepEqual(itemNow(), { section: 'dataflows', id: 'res' }, 'a table picked on the top row leaves the Library open');
  stop();
  const was = told;
  openItem('inputs', OBJECTS);
  assert.equal(told, was, 'no longer told once stopped');
  assert.ok(was >= 6);
  resetItems();
});

test("each of the list's sections is an item for Find a command, opened in the Tables panel, never a tab of its own", () => {
  // Parameters and Results stay items, so what asks for them still opens them: inside the table open (0112).
  assert.deepEqual(
    PANELS.filter((p) => isItem(p.id) && p.id !== 'params' && p.id !== 'results' && p.id !== 'make').map((p) => p.id),
    SECTIONS.map((s) => s.id),
  );
  assert.ok(isItem('params') && isItem('results'));
  // Make a table (decision 0116): an item opened from the list's + under Tables, not a section of its own.
  assert.ok(isItem('make') && !SECTIONS.some((s) => s.id === 'make'));
  assert.ok(!isItem('tables') && !isItem('restable'));
  // Each found by its own name: a table is "Table" in Find a command, "Tables" the Design side's panel under the view.
  assert.deepEqual(
    PANELS.filter((p) => SECTIONS.some((s) => s.id === p.id)).map((p) => p.title),
    ['Inputs', 'Table', 'Library', 'Schedule'],
  );
});

test('the view is beside the Tables side only with it popped out, so the case picks in the view then (0109, no Both)', async () => {
  const { setPopped, viewBeside } = await import('../src/workspace/tablesSide.ts');
  resetItems();
  assert.equal(viewBeside(), false, 'on Design or Tables in one window, the case and the view are never both on screen');
  setPopped(true);
  assert.equal(viewBeside(), true, 'popped out: the main window on Design shows the view, the case in its own window');
  resetItems();
  assert.equal(viewBeside(), false);
});

test("blocks handed over from Design's Solids row open Make a table, taken once, the table the top row runs left as it was (decision 0116)", () => {
  resetItems();
  setCase('t1');
  makeTableFrom({ solids: ['a', 'b'], words: 'picked on Design' });
  assert.deepEqual(itemNow(), { section: 'make', id: null });
  assert.equal(caseOpen(), 't1', 'Make a table is no case');
  assert.deepEqual(takeMakeFrom(), { solids: ['a', 'b'], words: 'picked on Design' });
  assert.equal(takeMakeFrom(), null, 'read once');
  resetItems();
});
