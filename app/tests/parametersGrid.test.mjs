// A parameter's grid (decision 0157): a row a range, its own columns across; to a grid and back, what stops a save, edits
// shown, rows and columns moved, and cells pasted from Excel. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import {
  addColumn,
  addRowsFor,
  cellEdited,
  columnEdited,
  copyText,
  deleteRows,
  fromGrid,
  gridEdited,
  insertRow,
  moveColumn,
  moveRow,
  paste,
  parseClipboard,
  RANGE,
  rangeWords,
  setCell,
  toGrid,
  newWordName,
  withAddUp,
  ADD_UPS,
  ADD_UP_LABELS,
  addUpChoice,
  densityOf,
  withFrom,
  wordFrom,
  withTable,
} from '../src/panels/parametersGrid.ts';

// As the engine's CSV test: seam U in strips 1-5 has a 30 % cut-off; U and M a waste RD of 2.4; the default row below.
const table = {
  filters: ['seam', 'strip'],
  columns: [{ name: 'ash_cutoff', unit: '%' }, { name: 'waste_rd', unit: 't/m3' }, { name: 'loader', text: true }],
  rows: [
    { when: { seam: 'U', strip: '1-5' }, values: { ash_cutoff: 30 } },
    { when: { seam: 'U, M' }, values: { waste_rd: 2.4 } },
    { values: { ash_cutoff: 35, waste_rd: 2.3, loader: 'EX3600' } },
  ],
};
const col = (g, name) => g.columns.find((c) => c.name === name).key;

test('a parameter reads into rows of ranges and back unchanged', () => {
  const g = toGrid(table);
  assert.deepEqual(g.columns.map((c) => `${c.kind}:${c.name}`), ['range:Range', 'value:ash_cutoff', 'value:waste_rd', 'value:loader']);
  assert.deepEqual(g.rows.map((r) => r.cells[RANGE]), ['seam: U; strip: 1-5', 'seam: U, M', '']);
  assert.deepEqual(g.rows.map((r) => rangeWords(r.cells[RANGE])), ['Seam U, strips 1-5', 'Seams U, M', 'Everywhere']);
  assert.equal(g.rows[2].cells[col(g, 'waste_rd')], '2.3');
  const back = fromGrid(g);
  assert.deepEqual(back.problems, []);
  assert.deepEqual(back.table, table);
  assert.equal(gridEdited(g, 3, g.columns.map((c) => c.key)), false);
});

test('a range reads in words: one value, a list, a run, a not, a saved range by its name', () => {
  assert.equal(rangeWords('seam: L; strip: 4-6'), 'Seam L, strips 4-6');
  assert.equal(rangeWords('block: B04-B09'), 'Blocks B04-B09');
  assert.equal(rangeWords('material: !waste'), 'Material not waste');
  assert.equal(rangeWords('range: Fault blocks'), 'Fault blocks');
  assert.equal(rangeWords('strip: *'), 'Everywhere');
  assert.equal(rangeWords('seam L'), 'seam L', 'one that does not read stays as typed');
});

test('a range typed: its filters as the parameter spells them, a new one added to what its rows are chosen by', () => {
  let g = toGrid(table);
  g = setCell(g, g.rows[0].key, RANGE, 'Seam: L; range: Fault blocks');
  const { table: t, problems } = fromGrid(g);
  assert.deepEqual(problems, []);
  assert.deepEqual(t.rows[0], { when: { seam: 'L', range: 'Fault blocks' }, values: { ash_cutoff: 30 } });
  assert.deepEqual(t.filters, ['seam', 'strip', 'range']);
  assert.deepEqual(table.filters, ['seam', 'strip'], 'the saved one is left as it was');
  // One that doesn't read stops the save, said at its cell.
  const bad = fromGrid(setCell(g, g.rows[0].key, RANGE, 'seam L'));
  assert.equal(bad.problems[0].column, RANGE);
  assert.match(bad.problems[0].why, /needs an attribute, a colon/);
});

test('a word in a number column, a column with no name or named twice, stop the save; blank rows are left out', () => {
  let g = toGrid(table);
  g = setCell(g, g.rows[0].key, col(g, 'ash_cutoff'), '3O');
  g = insertRow(g, 1);
  g = addColumn(g);
  g = { ...g, columns: g.columns.map((c) => (c.name === 'value' ? { ...c, name: 'Ash_Cutoff' } : c)) };
  const { problems, blankRows, kept } = fromGrid(g);
  assert.deepEqual(problems.map((p) => p.why), ['Ash_Cutoff is named twice', "ash_cutoff holds numbers, not '3O'"]);
  assert.equal(blankRows, 1);
  assert.deepEqual(kept, [g.rows[0].key, g.rows[2].key, g.rows[3].key], 'the rows saved, by key, past the blank one');
  // A column may be called range: it's the parameter's own, not the rows' ranges.
  const own = toGrid({ filters: [], columns: [{ name: 'range', unit: 'km' }], rows: [{ values: { range: 2 } }] });
  assert.deepEqual(fromGrid(own), { table: { filters: [], columns: [{ name: 'range', unit: 'km' }], rows: [{ values: { range: 2 } }] }, problems: [], blankRows: 0, kept: [own.rows[0].key] });
});

test('a new row goes at the top, so no wider row takes its blocks first, or above the row picked', () => {
  const g = toGrid(table);
  const made = addRowsFor(g, ['strip: 4-6; seam: L']);
  assert.deepEqual(made.grid.rows.map((r) => rangeWords(r.cells[RANGE])), ['Strips 4-6, seam L', 'Seam U, strips 1-5', 'Seams U, M', 'Everywhere']);
  assert.equal(addRowsFor(g, ['strip: 2'], 2).grid.rows[2].cells[RANGE], 'strip: 2');
  assert.deepEqual(made.added, [made.grid.rows[0].key]);
});

test('an edited cell shows as edited wherever its row and column move; a new row or column is all edited', () => {
  let g = toGrid(table);
  const saved = g.columns.map((c) => c.key);
  const ash = col(g, 'ash_cutoff');
  g = setCell(g, g.rows[2].key, ash, '36');
  g = moveRow(g, g.rows[2].key, -1);
  assert.equal(g.rows[1].saved, 2);
  assert.ok(cellEdited(g.rows[1], g.columns[1]));
  assert.ok(!cellEdited(g.rows[2], g.columns[1]), 'a row moved, not edited');
  g = moveColumn(g, col(g, 'loader'), -1);
  assert.deepEqual(g.columns.map((c) => c.name), ['Range', 'ash_cutoff', 'loader', 'waste_rd']);
  assert.equal(moveColumn(g, col(g, 'ash_cutoff'), -1), g, 'the range stays first');
  g = insertRow(g, 0);
  assert.ok(!cellEdited(g.rows[0], g.columns[0]), 'a blank new cell is nothing to show');
  g = setCell(g, g.rows[0].key, RANGE, 'seam: L');
  assert.ok(cellEdited(g.rows[0], g.columns[0]));
  g = addColumn(g);
  assert.equal(g.columns[4].name, 'value');
  assert.ok(columnEdited(g.columns[4]));
  assert.ok(gridEdited(g, 3, saved));
  // Its saved table: the default row second, as now ordered.
  g = deleteRows(g, new Set([g.rows[0].key]));
  g = { ...g, columns: g.columns.filter((c) => c.name !== 'value') };
  assert.deepEqual(fromGrid(g).table.rows[1].values, { ash_cutoff: 36, waste_rd: 2.3, loader: 'EX3600' });
});

test('cells pasted from Excel fill from the cell picked, adding rows; cells past the last column are counted', () => {
  const block = parseClipboard('seam: M; strip: 6-9\t31\r\n"seam: L, M"\t\t2.25\r\n');
  assert.deepEqual(block, [['seam: M; strip: 6-9', '31'], ['seam: L, M', '', '2.25']]);
  assert.deepEqual(parseClipboard('"a\tb"\t"say ""hi"""\nc'), [['a\tb', 'say "hi"'], ['c']]);
  const g = toGrid(table);
  const { grid, cut } = paste(g, g.rows[2].key, RANGE, block);
  assert.equal(cut, 0);
  assert.equal(grid.rows.length, 4);
  assert.deepEqual(fromGrid(grid).table.rows.slice(2), [
    { when: { seam: 'M', strip: '6-9' }, values: { ash_cutoff: 31, waste_rd: 2.3, loader: 'EX3600' } },
    { when: { seam: 'L, M' }, values: { waste_rd: 2.25 } },
  ]);
  assert.equal(paste(g, g.rows[0].key, col(g, 'loader'), [['a', 'b', 'c']]).cut, 2);
  assert.equal(copyText(g, new Set([g.rows[1].key])), 'Range\tash_cutoff (%)\twaste_rd (t/m3)\tloader\nseam: U, M\t\t2.4\t');
});

test('a dataflow field changes where it comes from and how it adds up', () => {
  const byVolume = { by: 'weighted_by', field: 'volume' };
  const ash = { name: 'ash', kind: 'quality', rule: byVolume, from: 'attribute', attribute: 'as' };
  assert.deepEqual(withFrom(ash, 'parameter'), { name: 'ash', kind: 'quality', rule: byVolume, from: 'parameter', column: 'as' });
  assert.deepEqual(withFrom(ash, 'worked'), { name: 'ash', kind: 'quality', rule: byVolume, from: 'worked' });
  assert.deepEqual(withAddUp(ash, 'mass', ['rd', 'rd_is']).rule, { by: 'weighted_by', field: 'volume', times: 'rd' });
  const byTonnes = { ...ash, rule: { by: 'weighted_by', field: 'volume', times: 'rd_is' } };
  assert.deepEqual(withAddUp(byTonnes, 'sum', ['rd']).rule, { by: 'sum' });
  // By tonnes again keeps the density it had; a weight is the dataflow's own volume field, whatever its name.
  assert.deepEqual(withAddUp(byTonnes, 'mass', ['rd']).rule, { by: 'weighted_by', field: 'volume', times: 'rd_is' });
  assert.deepEqual(withAddUp(ash, 'volume', ['rd'], 'bcm').rule, { by: 'weighted_by', field: 'bcm' });
});

// One rule vocabulary (decision 0129): the dataflow's picker holds the rules a column of units can work, each the rule
// the field's column shows in a table; a rule it can't hold has no choice, and shows in its own words.
test("a dataflow field's choice is its rule, and back, the four by-block rules among them", () => {
  const f = { name: 'x', kind: 'other', rule: { by: 'sum' }, from: 'worked' };
  const rules = {
    sum: { by: 'sum' },
    volume: { by: 'weighted_by', field: 'volume' },
    mass: { by: 'weighted_by', field: 'volume', times: 'rd' },
    max: { by: 'same', total: 'largest' },
    min: { by: 'same', total: 'smallest' },
    stacked: { by: 'block', total: 'stacked' },
    footprint: { by: 'block', total: 'footprint' },
    own: { by: 'block', total: 'own' },
    by_area: { by: 'block', total: 'by_area' },
  };
  assert.deepEqual(Object.keys(rules), [...ADD_UPS]);
  for (const choice of ADD_UPS) {
    assert.deepEqual(withAddUp(f, choice, ['rd']).rule, rules[choice], choice);
    assert.equal(addUpChoice(rules[choice]), choice);
    assert.ok(ADD_UP_LABELS[choice]);
  }
  assert.equal(densityOf(rules.mass), 'rd');
  assert.equal(densityOf(rules.volume), undefined);
  for (const rule of [{ by: 'same' }, { by: 'same', total: 'words' }, { by: 'ratio', of: 'a', per: 'b' }, { by: 'from_inputs' }, { by: 'approximate', field: 'volume' }, { by: 'weighted_by', field: 'tonnes' }]) {
    assert.equal(addUpChoice(rule), undefined, JSON.stringify(rule));
  }
  assert.equal(addUpChoice({ by: 'weighted_by', field: 'vol' }, 'vol'), 'volume', 'by the volume field, whatever its name');
});

// Word fields (Waste allocation plan, decision 2): where the words come from, and a new one's name.
test('a word field takes its attribute or parameter column from its name; a new one is process, then process_2', () => {
  const w = { name: 'method', from: 'worked' };
  assert.deepEqual(wordFrom(w, 'attribute'), { name: 'method', from: 'attribute', attribute: 'method' });
  assert.deepEqual(wordFrom(wordFrom(w, 'attribute'), 'parameter'), { name: 'method', from: 'parameter', column: 'method' });
  assert.deepEqual(wordFrom({ name: 'method', from: 'parameter', column: 'Method' }, 'worked'), { name: 'method', from: 'worked' });
  assert.equal(newWordName([]), 'process');
  assert.equal(newWordName([{ name: 'Process' }, { name: 'process_2' }]), 'process_3');
});

// The Reserves case tab's settings (Reserves case plan, decision 11): an edit typed there shows in the grid as edited.
test("a table edited in the Reserves case tab lays on the grid as saved: its cells edited, a column it adds new", () => {
  const saved = { filters: ['material'], columns: [{ name: 'roof_loss', unit: 'm' }], rows: [{ when: { material: 'waste' }, values: {} }, { when: { material: 'coal' }, values: { roof_loss: 0.1 } }] };
  const g = toGrid(saved);
  const savedColumns = g.columns.map((c) => c.key);
  const edited = { ...saved, columns: [...saved.columns, { name: 'edge_loss' }], rows: [saved.rows[0], { when: { material: 'coal' }, values: { roof_loss: 0.15, edge_loss: 0.05 } }] };
  const laid = withTable(g, edited);
  assert.deepEqual(laid.rows.map((r) => r.saved), [0, 1], 'the saved rows kept');
  assert.equal(gridEdited(laid, 2, savedColumns), true);
  assert.deepEqual(fromGrid(laid).table.rows[1].values, { roof_loss: 0.15, edge_loss: 0.05 });
  assert.equal(laid.columns.find((c) => c.name === 'edge_loss').was, null, 'a column added is new');
  // Put back as saved: not edited. Rows that don't line up: the table as it is.
  assert.equal(gridEdited(withTable(g, saved), 2, savedColumns), false);
  assert.equal(withTable(g, { ...saved, rows: [saved.rows[1]] }).rows.length, 1);
});
