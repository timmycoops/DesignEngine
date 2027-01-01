// The Tables side (decision 0108; Tables and Library, decision 0112; its front screen, decision 0117): the library's
// rows, what each object opens as, and the table the top row runs following what's opened. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { caseOpen, itemNow, lastRunWords, libraryRows, madeFromWords, nameOnOpen, OBJECTS, onItem, openHome, openItem, openObject, paramNow, resetItems, sectionOf, tablesLead, tableViewNow, takeNaming } from '../src/workspace/tablesSide.ts';
import { lookOf } from '../src/panels/tableLook.ts';
import { isItem, PANELS } from '../src/workspace/panels.ts';
import { TOOLS } from '../src/tools.ts';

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
  // One that comes with the app says so (decision 0161).
  assert.equal(libraryRows(objects, [{ name: 'Mine plan', kind: 'template', revision: 1, shipped: true }]).at(-1).note, 'template r1, with the app');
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

test('opening a table puts its tab in front, the one the top row runs; a result is its grid; parameters open in the table', () => {
  resetItems();
  let told = 0;
  const stop = onItem(() => told++);
  openItem('dataflows', 'res');
  assert.deepEqual(itemNow(), { section: 'dataflows', id: 'res' }, 'no table open: parameters are the Library');
  openItem('case', 'c50');
  assert.deepEqual(itemNow(), { section: 'case', id: 'c50' });
  assert.equal(caseOpen(), 'c50');
  assert.equal(tableViewNow(), 'table', 'a table opens on itself');
  openItem('params', 'resb');
  assert.deepEqual(itemNow(), { section: 'case', id: 'c50' }, "parameters asked for: the open table's Parameters");
  assert.equal(tableViewNow(), 'table', 'the table stays in sight');
  assert.equal(lookOf('c50').sheet, 'parameters', 'its Parameters sheet beside it');
  assert.equal(paramNow(), 'resb');
  openItem('results', 'base');
  assert.equal(caseOpen(), 'base');
  assert.deepEqual(itemNow(), { section: 'case', id: 'base' }, 'a result opens as its table');
  assert.equal(tableViewNow(), 'table');
  openItem('dataflows', 'rom');
  openItem('case');
  assert.deepEqual(itemNow(), { section: 'case', id: 'base' }, 'Tables asked for bare: the table it showed last');
  // An object a table owns opens in that table; the rest in the Library.
  openObject(objects.find((o) => o.id === 'romb'));
  assert.equal(lookOf('base').sheet, 'parameters', "a dataflow base owns opens in base's Parameters sheet");
  assert.deepEqual(itemNow(), { section: 'case', id: 'base' });
  assert.equal(paramNow(), 'romb');
  openObject(objects.find((o) => o.id === 'res'));
  assert.deepEqual(itemNow(), { section: 'dataflows', id: 'res' });
  // The Library on the Tables tab: the top row still runs the table last in front.
  assert.equal(caseOpen(), 'base');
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
    ['case', 'dataflows', 'params', 'results'],
  );
  // The schedule has a side of its own (decision 0123): asked for here, it opens there and the Tables side stays as it was.
  resetItems();
  openItem('schedule', 'a schedule');
  assert.equal(itemNow().section, 'home');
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

test("Make a table's page is gone: it is the Reserves template on a table's bar (decision 0117, workstream 2c)", () => {
  assert.ok(!PANELS.some((p) => p.id === 'make'), 'no panel of its own');
  assert.ok(!TOOLS.some((t) => t.key === 'make'), 'no tool of its own');
  const solids = TOOLS.find((t) => t.key === 'solids.make_table');
  assert.equal(solids?.label, 'New table from these blocks', "Design's Solids row makes a new table with the blocks as its input");
});

test('the list opens with how many are ready, when they were run and whose checks fail', () => {
  const now = new Date(2027, 0, 1, 9);
  const ran = new Date(2026, 11, 31, 14, 5).getTime();
  const t = (name, more = {}) => ({ name, rows: 10, plain: null, schedule_ready: true, last_run_unix_ms: ran, checks_failing: [], ...more });
  const said = (...all) => tablesLead(all, now).map((s) => s.words).join('');
  assert.equal(said(t('Base'), t('50m')), '2 tables, both ready for a schedule and last run on 31 Dec 2026.');
  assert.equal(said(t('Base')), '1 table, ready for a schedule and last run on 31 Dec 2026.');
  assert.equal(said(t('Base'), t('50m'), t('Typed', { schedule_ready: false, last_run_unix_ms: null })), '3 tables, two ready for a schedule. Base was run last, on 31 Dec 2026. Typed isn\'t yet.');
  assert.equal(said(t('Base', { last_run_unix_ms: new Date(2027, 0, 1, 7).getTime() }), t('Site', { plain: 'calendars' })), '1 table, ready for a schedule and last run today. One more holds calendars or downtime.');
  assert.equal(said(t('New', { rows: 0, last_run_unix_ms: null })), "1 table, not ready for a schedule yet. It hasn't been run.");
  assert.equal(said(t('A', { schedule_ready: false, last_run_unix_ms: null }), t('B', { schedule_ready: false, last_run_unix_ms: null })), '2 tables, none ready for a schedule yet. None has been run.');
  assert.match(said(t('Base', { checks_failing: ['coal mined'] }), t('50m')), / Base has checks that fail\.$/);
  assert.equal(said(t('Site', { plain: 'calendars' })), '1 table, holding calendars or downtime. None to dig from yet.');
});
