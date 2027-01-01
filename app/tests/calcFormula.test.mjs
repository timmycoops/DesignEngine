import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isOneLine, onTheRow, shownFormula } from '../src/panels/calcFormula.ts';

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
