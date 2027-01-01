import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isOneLine, onTheRow, rowsExamples, shownFormula } from '../src/panels/calcFormula.ts';

test('a formula saved from one line is shown as that line', () => {
  assert.equal(shownFormula('margin', 'def formula(row, p):\n    row.margin = row.revenue - row.cost\n'), 'row.revenue - row.cost');
  assert.equal(shownFormula('wet tonnes', 'def formula(row, p):\n    row["wet tonnes"] = row.coal * 1.1\n'), 'row.coal * 1.1');
  assert.equal(shownFormula('cost', 'def formula(row, p):\n    row.cost = (row.waste * 7.2\n+ row.coal * 30\n    )\n'), 'row.waste * 7.2\n+ row.coal * 30');
});

test('a formula with more to it, or another column set, is shown as it was written', () => {
  for (const script of ['def formula(row, p):\n    x = row.coal\n    row.margin = x\n', 'def formula(row, p):\n    row.margin = row.a\n    row.margin += 1\n', 'def formula(row):\n    row.margin = 1\n']) {
    assert.equal(shownFormula('margin', script), script);
  }
  assert.equal(shownFormula('cost', 'def formula(row, p):\n    row.margin = 1\n'), 'def formula(row, p):\n    row.margin = 1\n');
});

test('one line is anything with no def or load of its own', () => {
  assert.ok(isOneLine('row.waste / row.coal') && isOneLine('row.default_ash + 1'));
  assert.ok(!isOneLine('def formula(row):\n    row.x = 1') && !isOneLine('load("units", "wet")\ndef formula(row):\n') && !isOneLine('  '));
  assert.equal(onTheRow('a b'), 'row["a b"]');
});

test('formulas that read other rows start in the table\u2019s own names', () => {
  const mine = rowsExamples(['ROM\\Coal\\tonnes', 'waste'], ['Pit', 'Strip', 'Block', 'Seam']).map((e) => e.script);
  assert.deepEqual(mine, [
    'rows(by="ROM\\\\Coal\\\\tonnes down", upto=True).total("ROM\\\\Coal\\\\tonnes")',
    'row["ROM\\\\Coal\\\\tonnes"] / rows(within=["Pit", "Strip"]).total("ROM\\\\Coal\\\\tonnes")',
    'rows(next=4).total("ROM\\\\Coal\\\\tonnes")',
    'rows(where="ROM\\\\Coal\\\\tonnes: >0").count()',
    'rows(by="ROM\\\\Coal\\\\tonnes down").place()',
  ]);
  assert.equal(rowsExamples(['loads'], ['area', 'shift'])[1].script, 'row.loads / rows(within="area").total("loads")');
  // A table with no levels has nothing to be a share of; one with no numbers, nothing to start from.
  assert.equal(rowsExamples(['loads'], []).length, 4);
  assert.deepEqual(rowsExamples([], ['area']), []);
});
