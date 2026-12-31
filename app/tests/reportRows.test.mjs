// The Report sheet's lists and rows (decision 0138, RP4): sections ticked and put in order, what's written to the reports' table,
// and a workbook's cells as a grid. By hand. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { added, byWords, cellName, changed, copied, gridOf, holds, listed, moved, REPORT_COLUMNS, rowsSaid, runsOn, SECTION_WORDS, ticked, written } from '../src/panels/reportRows.ts';

const ALL = ['Summary', 'Physicals', 'Charts', 'By pit', 'Equipment', 'Trucks', 'Ramps', 'Gantt', 'Pit pictures', 'Cases', 'Checks'];
const plan = { name: 'Mine plan', sections: ['Summary', 'Trucks', 'Physicals', 'Checks'], by: 'months then quarters', year_starts: 'July', view: '', look: '' };

test('every section is listed, one not ticked where it would go', () => {
  const l = listed(plan.sections, ALL);
  assert.deepEqual(l.map((s) => s.section), ['Summary', 'Trucks', 'Ramps', 'Gantt', 'Pit pictures', 'Cases', 'Physicals', 'Charts', 'By pit', 'Equipment', 'Checks']);
  assert.deepEqual(l.filter((s) => s.on).map((s) => s.section), plan.sections);
  assert.deepEqual(listed([], ALL).map((s) => s.section), ALL);
  assert.ok(ALL.every((s) => SECTION_WORDS[s]));
  // Ticking one leaves it where it was listed.
  for (const s of ALL.filter((x) => !plan.sections.includes(x))) {
    const next = ticked(plan.sections, ALL, s, true);
    assert.deepEqual(next, l.filter((x) => x.on || x.section === s).map((x) => x.section));
    assert.deepEqual(ticked(next, ALL, s, false), plan.sections);
  }
});

test('a section moves past the next one ticked, and stays at the ends', () => {
  assert.deepEqual(moved(plan.sections, 'Physicals', -1), ['Summary', 'Physicals', 'Trucks', 'Checks']);
  assert.deepEqual(moved(plan.sections, 'Physicals', 1), ['Summary', 'Trucks', 'Checks', 'Physicals']);
  assert.deepEqual(moved(plan.sections, 'Summary', -1), plan.sections);
  assert.deepEqual(moved(plan.sections, 'Checks', 1), plan.sections);
  assert.deepEqual(moved(plan.sections, 'Gantt', 1), plan.sections);
});

test('new and copied reports have names of their own', () => {
  const two = added([plan], plan, 'Summary');
  assert.deepEqual(two[1], { name: 'Report 2', sections: ['Summary'], by: 'months then quarters', year_starts: 'July', view: '', look: '' });
  assert.equal(added([plan, { ...plan, name: 'report 3' }], plan, 'Summary')[2].name, 'Report 4');
  const three = copied(copied(two, 'Mine plan'), 'Mine plan');
  assert.deepEqual(three.map((r) => r.name), ['Mine plan', 'Mine plan copy 2', 'Mine plan copy', 'Report 2']);
  assert.deepEqual(three[1].sections, plan.sections);
});

test('the table is written a row a section, a column of its own kept', () => {
  const t = { columns: ['Section', 'report', 'note', 'periods', 'year starts'].map((name) => ({ name })), rows: [['summary', 'mine plan', 'for Jo', 'years', 'July'], ['Checks', 'Mine plan', 'last', '', '']] };
  const rows = written(t, [plan, { name: 'Bare', sections: [], by: 'years', year_starts: 'January' }]);
  assert.deepEqual(rows, [
    ['Summary', 'Mine plan', 'for Jo', 'months then quarters', 'July'],
    ['Trucks', 'Mine plan', '', '', ''],
    ['Physicals', 'Mine plan', '', '', ''],
    ['Checks', 'Mine plan', 'last', '', ''],
    ['', 'Bare', '', 'years', 'January'],
  ]);
  const renamed = written(t, changed([plan], 'Mine plan', { name: 'Budget' }), { from: 'Mine plan', to: 'Budget' });
  assert.deepEqual([renamed[0][1], renamed[0][2], renamed[3][2]], ['Budget', 'for Jo', 'last']);
  assert.deepEqual(written({ columns: REPORT_COLUMNS.map((name) => ({ name })), rows: [] }, [{ ...plan, view: 'plan, at 1 E 2 N 3 RL, 4 m high', look: 'By seam' }]).slice(0, 2), [['Mine plan', 'Summary', 'months then quarters', 'July', 'plan, at 1 E 2 N 3 RL, 4 m high', 'By seam'], ['Mine plan', 'Trucks', '', '', '', '']]);
  assert.equal(byWords('months then quarters'), 'Months, then quarters');
  assert.equal(byWords('years'), 'Years');
});

test("a workbook's cells are a grid", () => {
  const cell = (row, column, shown, more = {}) => ({ row, column, shown, holds: null, look: 'text', right: false, ...more });
  const sheet = { name: 'Summary', rows: 1204, widths: [34, 9, 14], cells: [cell(1, 0, 'Base: Mine plan'), cell(3, 0, 'Waste'), cell(3, 1, 'BCM'), cell(3, 2, '720,000', { right: true, holds: '=SUM(C1:C2)' })], charts: [], pictures: [] };
  const g = gridOf(sheet);
  assert.deepEqual([g.columns, g.rows.length, g.rows[1].every((c) => !c)], [6, 3, true]);
  assert.equal(holds(g.rows[2][2]), '=SUM(C1:C2)');
  assert.deepEqual([holds(g.rows[2][1]), holds(undefined)], ['BCM', '']);
  assert.deepEqual([runsOn(g.rows[0], 0), runsOn(g.rows[2], 0), runsOn(g.rows[2], 2)], [true, false, false]);
  assert.deepEqual([cellName(8, 2), cellName(1, 25), cellName(1, 26), cellName(3, 80)], ['C8', 'Z1', 'AA1', 'CC3']);
  assert.equal(rowsSaid(sheet, 60), 'The first 60 of 1,204 rows. The file has them all.');
  assert.equal(rowsSaid({ ...sheet, rows: 60 }, 60), null);
});

test('a sheet has room for the pictures on it', () => {
  const sheet = { name: 'Pit pictures', rows: 26, widths: [], cells: [], charts: [], pictures: [{ which: 0, row: 6, column: 0, wide: 640, rows: 18 }, { which: 1, row: 27, column: 10, wide: 640, rows: 18 }] };
  const grid = gridOf(sheet);
  assert.deepEqual([grid.columns, grid.rows.length], [20, 44]);
});
