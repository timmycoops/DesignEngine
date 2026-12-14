// The Edit schema sheet (decision 0118, decision 6; the Levels and fields plan's workstream 3): a row a level then a row
// a field; Find and one cell setting many, Ctrl+D, Excel copy and paste, Copy from a table, and the one `table.schema`
// Apply sends. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { cellText, changeCounts, copyFrom, countWords, fillDown, found, moveRow, pasteCells, positionsFromText, positionsWords, schemaChange, setCell, setPicked, sheetOf, sheetProblems, toTsv } from '../src/panels/schemaRows.ts';

const field = (name, more = {}) => ({ name, unit: '', kind: 'written', text: false, rule: null, basis: null, needs_basis: false, adds_up: false, ...more });
const ash = (stage) => field(`${stage}\\Coal\\ash`, { unit: '%', rule: { by: 'weighted_by', field: `${stage}\\Coal\\tonnes` } });
const model = () => ({
  levels: [
    { name: 'Strip', positions: ['1', '2'] },
    { name: 'Block', positions: ['B1', 'B2', 'B3'] },
    { name: 'Seam', positions: ['U', 'L'] },
  ],
  fields: [
    field('volume', { unit: 'm³', kind: 'source', rule: { by: 'sum' } }),
    field('Insitu\\Coal\\tonnes', { unit: 't', rule: { by: 'sum' }, basis: 'in_situ' }),
    ash('Insitu'),
    ash('ROM'),
    ash('Final'),
    ash('Product'),
    field('note', { text: true, kind: 'entered' }),
  ],
});
const names = (rows) => rows.map((r) => r.name);

test('the sheet is the levels top down, then the fields in order', () => {
  const rows = sheetOf(model());
  assert.deepEqual(names(rows).slice(0, 4), ['Strip', 'Block', 'Seam', 'volume']);
  assert.deepEqual(rows.map((r) => r.level), [true, true, true, false, false, false, false, false, false, false]);
  assert.deepEqual(rows[1].positions, ['B1', 'B2', 'B3']);
  assert.deepEqual(schemaChange(rows, rows).take_out, []);
  assert.equal(schemaChange(rows, rows).levels, undefined, 'levels as they were are left out');
  assert.equal(changeCounts(rows, rows).any, false);
});

test('Find "ash" picks all four ash fields, and air dried typed in one sets them all', () => {
  const before = sheetOf(model());
  const picked = found(before, 'ash');
  assert.equal(picked.size, 4);
  const { rows, problems } = setPicked(before, picked, 'basis', 'air dried');
  assert.deepEqual(problems, []);
  assert.deepEqual(rows.filter((r) => r.basis === 'air_dried').map((r) => r.name), ['Insitu\\Coal\\ash', 'ROM\\Coal\\ash', 'Final\\Coal\\ash', 'Product\\Coal\\ash']);
  assert.equal(countWords(changeCounts(rows, before)), '4 changed, 0 new, 0 renamed, 0 taken out');
  const change = schemaChange(rows, before);
  assert.deepEqual(change.fields.filter((f) => 'basis' in f).map((f) => f.name), [...picked].map((k) => rows.find((r) => r.key === k).name));
  assert.deepEqual(change.fields[2], { name: 'Insitu\\Coal\\ash', basis: 'air_dried' }, 'only what changed is sent');
  assert.deepEqual(change.fields[0], { name: 'volume' }, 'every field sent by name, for the order');
});

test('Ctrl+D copies the first picked row down; words refuse a basis and say which row', () => {
  const before = sheetOf(model());
  let rows = setCell(before[5], 'unit', '% ad');
  rows = before.map((r, i) => (i === 5 ? rows : r));
  const picked = new Set([rows[5].key, rows[6].key, rows[7].key, rows[9].key]);
  const filled = fillDown(rows, picked, 'unit');
  assert.deepEqual(filled.rows.slice(5, 8).map((r) => r.unit), ['% ad', '% ad', '% ad']);
  assert.equal(filled.problems.length, 1, 'note holds words');
  assert.match(filled.problems[0], /note holds words/);
  assert.match(setCell(before[9], 'basis', 'in situ'), /words have no basis/);
  assert.match(setCell(before[0], 'holds', 'numbers'), /a level holds words/);
  assert.match(setCell(before[4], 'basis', 'wet'), /isn't a basis/);
});

test('a rename, a new field, a field taken out, a field made a level and a level made a field, sent as one change', () => {
  const before = sheetOf(model());
  let rows = before.map((r) => (r.name === 'volume' ? { ...r, name: 'Volume' } : r));
  rows = rows.filter((r) => r.name !== 'note');
  rows = [...rows, { ...rows[3], key: 'new1', was: null, name: 'cv', unit: 'MJ/kg', rule: null, kind: 'entered' }];
  // Seam down to a field; a words field `Zone` would be made a level by Is → level and dragged up.
  rows = rows.map((r) => (r.name === 'Seam' ? setCell(r, 'is', 'field') : r));
  rows = moveRow(rows, 2, 3);
  const change = schemaChange(rows, before);
  assert.deepEqual(change.levels, [
    { name: 'Strip', fixed: false },
    { name: 'Block', fixed: false },
  ]);
  assert.deepEqual(change.take_out, ['note']);
  assert.deepEqual(change.fields[0], { name: 'Volume', was: 'volume' });
  assert.deepEqual(change.fields[1], { name: 'Seam', words: true }, 'a level made a field keeps its words');
  assert.deepEqual(change.fields.at(-1), { name: 'cv', words: false, unit: 'MJ/kg', kind: 'entered' });
  assert.equal(countWords(changeCounts(rows, before)), '1 changed, 1 new, 1 renamed, 1 taken out, order changed');
  assert.deepEqual(sheetProblems([...rows, { ...rows[0], key: 'x', name: 'strip' }]), ['strip is on rows 1 and 11']);
});

test('Copy to Excel and Paste from Excel carry the same columns, a header skipped, rows past the end added', () => {
  const before = sheetOf(model());
  const tsv = toTsv(before);
  const lines = tsv.split('\r\n');
  assert.equal(lines[0], 'Name\tIs\tHolds\tUnit\tBasis\tAdds up\tWeighted by\tFilled by\tPositions\tDefault word');
  assert.equal(lines[2], 'Block\tlevel\twords\t\t–\t–\t\tthe input\t\t', 'an Open level: its positions its rows’, none written, and no default word');
  assert.equal(lines[6], 'Insitu\\Coal\\ash\tfield\tnumbers\t%\t–\tweighted by\tInsitu\\Coal\\tonnes\ta step\t\t');
  // Pasted over a sheet with nothing in it, from Excel's CRLF lines: the same sheet back, cell for cell.
  const { rows, problems } = pasteCells([], { row: 0, column: 'name' }, tsv + '\r\n');
  assert.deepEqual(problems, []);
  assert.equal(toTsv(rows), tsv.replace(/\tthe input, \d+ positions?/g, '\tthe input'));
  // Two cells from Excel pasted at a row's Basis: Basis and Adds up set; a bad one said with its row and column.
  const pasted = pasteCells(before, { row: 4, column: 'basis' }, 'air dried\tadds\nwet\tadds\n');
  assert.equal(pasted.rows[4].basis, 'air_dried');
  assert.deepEqual(pasted.problems, ["row 6, Basis: wet isn't a basis: in situ, air dried, as received or dry"]);
  // Pasted past the last row: rows added, each a field of numbers until said.
  const more = pasteCells(before, { row: before.length, column: 'name' }, 'cv\tfield\tnumbers\tMJ/kg\n');
  assert.equal(more.rows.length, before.length + 1);
  assert.deepEqual(schemaChange(more.rows, before).fields.at(-1), { name: 'cv', words: false, unit: 'MJ/kg', kind: 'source' });
});

test('Copy from a table lays its levels and settings over the same names and adds the rest', () => {
  const mine = sheetOf({ levels: [], fields: [field('strip', { text: true, kind: 'source' }), field('volume', { unit: 'm3' })] });
  const theirs = sheetOf(model());
  const { rows, set, added } = copyFrom(mine, theirs);
  assert.equal(set, 2, 'strip (Strip, case ignored) and volume');
  assert.equal(added, 8, 'the other eight added');
  assert.deepEqual(names(rows).slice(0, 3), ['strip', 'Block', 'Seam'], 'the levels above the fields, in the other table’s order');
  assert.equal(rows.find((r) => r.name === 'volume').unit, 'm³');
  assert.deepEqual(schemaChange(rows, mine).levels, [
    { name: 'strip', fixed: false },
    { name: 'Block', fixed: false },
    { name: 'Seam', fixed: false },
  ]);
});

test('positions read and written as the engine does: lists, ranges up and down, padding kept, a pasted column (0119)', () => {
  assert.deepEqual(positionsFromText('1-5'), ['1', '2', '3', '4', '5']);
  const b = Array.from({ length: 12 }, (_, i) => `B${String(i + 1).padStart(2, '0')}`);
  assert.deepEqual(positionsFromText('B01-B12'), b);
  assert.deepEqual(positionsFromText('B01 - 12'), b);
  assert.deepEqual(positionsFromText('S5-S3'), ['S5', 'S4', 'S3']);
  assert.deepEqual(positionsFromText('B9-B11'), ['B9', 'B10', 'B11']);
  assert.deepEqual(positionsFromText(' U, M ;L ,, '), ['U', 'M', 'L']);
  assert.deepEqual(positionsFromText('B1\r\nB2\r\nB3\r\n'), ['B1', 'B2', 'B3']);
  assert.deepEqual(positionsFromText('U, U-L, L'), ['U', 'U-L', 'L']);
  assert.deepEqual(positionsFromText('A1-B3'), ['A1-B3']);
  assert.deepEqual(positionsFromText('RL-10'), ['RL-10']);
  assert.equal(positionsFromText('1-3, 2'), '2 is listed twice');
  assert.match(positionsFromText('1-20000'), /1-20000 is 20000 positions/);
  // Written short: three or more in a run as a range, the rest as words; read back, the same list.
  assert.equal(positionsWords(b), 'B01-B12');
  assert.equal(positionsWords(['3', '4']), '3, 4');
  assert.equal(positionsWords(['S5', 'S4', 'S3', 'X', 'B9', 'B10', 'B11']), 'S5-S3, X, B9-B11');
  assert.equal(positionsWords(['RL-10', 'RL-11', 'RL-12']), 'RL-10, RL-11, RL-12', 'a prefix with a hyphen stays words');
  assert.equal(positionsWords(['U', 'U-L', 'L']), 'U, U-L, L');
});

test('a level made Fixed with its list in the sheet, made Open by blanking it, its list sent; a field has none (0119)', () => {
  const before = sheetOf(model());
  const block = setCell(before[1], 'positions', 'B1-B5');
  assert.deepEqual([block.positions, block.fixed], [['B1', 'B2', 'B3', 'B4', 'B5'], true]);
  assert.equal(cellText(block, 'positions'), 'B1-B5');
  let rows = before.map((r, i) => (i === 1 ? block : r));
  assert.equal(countWords(changeCounts(rows, before)), '1 changed, 0 new, 0 renamed, 0 taken out');
  assert.deepEqual(schemaChange(rows, before).levels, [
    { name: 'Strip', fixed: false },
    { name: 'Block', fixed: true, positions: ['B1', 'B2', 'B3', 'B4', 'B5'] },
    { name: 'Seam', fixed: false },
  ]);
  // Blank makes it Open again: as it was, nothing to send.
  rows = rows.map((r, i) => (i === 1 ? setCell(r, 'positions', '') : r));
  assert.equal(rows[1].fixed, false);
  assert.equal(schemaChange(rows, before).levels, undefined);
  assert.match(setCell(before[1], 'positions', 'B1, B1'), /Block: B1 is listed twice/);
  assert.match(setCell(before[3], 'positions', '1-3'), /volume is a field: only a level has positions/);
  // Copy to Excel and back keeps a Fixed list; Copy from a table carries it.
  const fixed = before.map((r, i) => (i === 1 ? block : r));
  const back = pasteCells([], { row: 0, column: 'name' }, toTsv(fixed));
  assert.deepEqual([back.rows[1].positions, back.rows[1].fixed], [block.positions, true]);
  const mine = sheetOf({ levels: [{ name: 'Block', positions: ['B1'] }], fields: [] });
  const copied = copyFrom(mine, fixed).rows.find((r) => r.name === 'Block');
  assert.deepEqual([copied.positions, copied.fixed], [block.positions, true]);
});

test('the Text view: Sheet or Text, the text read and checked by the engine, Copy for AI, one table.schema on Apply (workstream 4)', () => {
  const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
  const sheet = read('src/panels/SchemaSheet.tsx');
  for (const slot of ['schema-text', 'schema-text-check', 'schema-copy-ai']) assert.ok(sheet.includes(`data-slot="${slot}"`), slot);
  assert.match(sheet, /labels=\{\{ sheet: 'Sheet', text: 'Text' \}\}/);
  assert.match(sheet, /tableSchemaFromText\(table, text\)/);
  assert.match(sheet, /runRecord\('table\.schema', textCheck\.schema\)/);
  // A view's changes are applied or undone before the other is shown: each is read from the table as it stands.
  assert.match(sheet, /Apply or Undo all the sheet’s changes first/);
  assert.match(sheet, /Apply or Undo all the text’s changes first/);
  const shell = read('src-tauri/src/main.rs');
  for (const command of ['table_schema_text', 'table_schema_from_text']) assert.ok(shell.includes(`commands::${command}`), command);
});

// One rule vocabulary (decision 0129): the four by-block rules are typed or picked in Adds up, in the engine's words.
test('a by-block rule is typed in Adds up and read back in the same words', () => {
  const before = sheetOf(model());
  const row = before[5];
  for (const [words, total] of [['block stacked', 'stacked'], ['Block Footprint', 'footprint'], ['block own', 'own'], ['block by area', 'by_area']]) {
    const set = setCell(row, 'adds', words);
    assert.deepEqual(set.rule, { by: 'block', total }, words);
    assert.equal(cellText(set, 'adds'), words.toLowerCase());
    assert.equal(cellText(set, 'weight'), '');
    assert.equal(setCell(set, 'adds', words), set, 'the same again changes nothing');
  }
  assert.match(setCell(row, 'adds', 'block'), /isn't how a field adds up: adds, weighted by, same, approximate, or block stacked/);
});

test("a level's default word: shown, typed, sent with the levels, copied from a table; a field has none (0129)", () => {
  const m = model();
  m.levels[0].default = 'None yet';
  const before = sheetOf(m);
  assert.deepEqual(before.map((r) => cellText(r, 'default')), ['None yet', '', '', '', '', '', '', '', '', '']);
  // Nothing changed: no levels sent, so every default word stays as the table holds it.
  assert.equal(schemaChange(before, before).levels, undefined);
  // Typed on Block, blanked on Strip: the levels go with each default word, '' for none.
  let rows = setCell(before[1], 'default', 'Unblocked');
  assert.equal(rows.default, 'Unblocked');
  rows = [setCell(before[0], 'default', '–'), rows, ...before.slice(2)];
  assert.deepEqual(schemaChange(rows, before).levels, [
    { name: 'Strip', fixed: false, default: '' },
    { name: 'Block', fixed: false, default: 'Unblocked' },
    { name: 'Seam', fixed: false },
  ]);
  assert.equal(changeCounts(rows, before).changed, 2);
  // A field has no default word: blank is fine, a word is refused in plain words.
  assert.equal(setCell(before[3], 'default', ''), before[3]);
  assert.equal(setCell(before[3], 'default', 'Pit'), 'volume is a field: only a level has a default word');
  // Copy from a table brings the other table's default words with its lists.
  const other = sheetOf({ levels: [{ name: 'strip', positions: [], default: 'Unstripped' }], fields: [] });
  assert.equal(copyFrom(sheetOf(model()), other).rows[0].default, 'Unstripped');
});
