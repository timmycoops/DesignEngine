// The Tables side (decision 0108; Tables and Library, decision 0112; its front screen, decision 0117): the library's
// rows, what each object opens as, and the table the top row runs following what's opened. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { caseOpen, itemNow, lastRunWords, libraryRows, madeFromWords, makeTableFrom, nameOnOpen, OBJECTS, onItem, openHome, openItem, openObject, paramNow, resetItems, sectionOf, setCase, tableViewNow, takeMakeFrom, takeNaming } from '../src/workspace/tablesSide.ts';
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
test("the library's page: the project's own no table owns, its scripts, then the library file's items", () => {
  const rows = libraryRows(objects, library);
  assert.deepEqual(
    rows.map((r) => `${r.section}:${r.id}`),
    ['dataflows:rom', 'dataflows:res', 'dataflows:lib', 'dataflows:lib:Site mining factors'],
  );
  // A table's own dataflow and parameter tables aren't in the Library: they open inside it. No table is listed there.
  assert.ok(!rows.some((r) => r.id === 'resb' || r.id === 'romb' || r.id === 'csv' || r.id === 'base'));
  assert.equal(rows.find((r) => r.id === 'res').note, 'in the project');
  assert.equal(rows.find((r) => r.id === 'lib:Site mining factors').note, 'parameter table r2');
});

test('the front screen says what each table is made from and when it last ran, in words (decision 0117)', () => {
  assert.equal(madeFromWords({ inputs: [], steps: [] }), 'nothing yet');
  assert.equal(madeFromWords({ inputs: ['a CSV'], steps: [] }), 'a CSV');
  assert.equal(madeFromWords({ inputs: ['solids'], steps: ['Interrogate', 'the reserves dataflow', 'a row dataflow', 'a row dataflow'] }), 'solids, then Interrogate, the reserves dataflow and a row dataflow');
  assert.equal(madeFromWords({ inputs: ['solids', 'a CSV', 'rows by hand'], steps: [] }), 'solids, a CSV and rows by hand');
  assert.equal(madeFromWords({ inputs: [], steps: ['a script'] }), 'no inputs; a script');
  const now = new Date(2026, 11, 2, 18, 30);
  assert.equal(lastRunWords(null, now), 'never');
  assert.equal(lastRunWords(new Date(2026, 11, 2, 9, 5).getTime(), now), 'today 09:05');
  assert.equal(lastRunWords(new Date(2026, 10, 28, 9, 5).getTime(), now), '28 Nov');
  assert.match(lastRunWords(new Date(2025, 10, 28).getTime(), now), /2025/);
});

test('the Tables side opens on its front screen; a table gone, or none asked for, is the front screen too', () => {
  resetItems();
  assert.deepEqual(itemNow(), { section: 'home', id: null });
  openItem('case', 'c50');
  assert.deepEqual(itemNow(), { section: 'case', id: 'c50' });
  openHome();
  assert.deepEqual(itemNow(), { section: 'home', id: null }, '‹ All tables');
  // A table asked for as an input opens as a table; the Objects table is on Design, so asking for it is the front screen.
  openItem('inputs', 'csv');
  assert.deepEqual(itemNow(), { section: 'case', id: 'csv' });
  openItem('inputs', OBJECTS);
  assert.deepEqual(itemNow(), { section: 'home', id: null });
  resetItems();
  openItem('case');
  assert.deepEqual(itemNow(), { section: 'home', id: null }, 'no table shown yet: the front screen');
  // A table just made opens with its name ready to type over, once.
  nameOnOpen('t9');
  assert.equal(takeNaming('t8'), false);
  assert.equal(takeNaming('t9'), true);
  assert.equal(takeNaming('t9'), false, 'read once');
  resetItems();
});

test('an object opens in its section by its kind', () => {
  assert.equal(sectionOf('dataflow'), 'dataflows');
  assert.equal(sectionOf('script'), 'dataflows');
  assert.equal(sectionOf('parameter_table'), 'dataflows');
  assert.equal(sectionOf('table'), 'case', 'every table is a table, whatever fills it (decision 0117)');
  assert.equal(sectionOf('solid'), null);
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

test("what other places ask for opens in the Tables panel, never a tab of its own; the Objects table isn't on it", () => {
  assert.deepEqual(
    PANELS.filter((p) => isItem(p.id)).map((p) => p.id),
    ['case', 'dataflows', 'params', 'results', 'schedule', 'make'],
  );
  assert.ok(!isItem('tables') && !isItem('restable'));
  assert.ok(!PANELS.some((p) => p.id === 'inputs'), 'the Objects table stays on Design (decision 0117, decision 3)');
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
