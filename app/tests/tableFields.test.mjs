// The Levels and Fields dialogs' reckoning (the Build Plan's "Fields and levels in the app plan", decisions 3 to 6):
// positions put in order, a weight's name beside its field, a rule's kind changed, and what opening says of a table.
// Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { besideName, benchPlace, fullName, moved, openingLine, ordered, ruleFor, seamAmong, withSeam } from '../src/panels/tableFields.ts';

test('positions go in natural order, benches top down, seams in the model order with any it lacks after', () => {
  assert.deepEqual(ordered(['B10', 'B2', 'B1'], 'natural'), ['B1', 'B2', 'B10']);
  assert.deepEqual(ordered(['100', 'below 100', '120', 'above 120', ''], 'bench'), ['above 120', '120', '100', 'below 100', '']);
  assert.deepEqual(ordered(['L', 'X', 'OB', 'U'], 'model', ['OB', 'U', 'L']), ['OB', 'U', 'L', 'X']);
  assert.deepEqual(benchPlace('110'), [1, -110]);
  assert.deepEqual(moved(['B9', 'B8', 'B1'], 2, 0), ['B1', 'B9', 'B8']);
});

test('a weight is named beside its field when in its folder, else in full', () => {
  assert.equal(besideName('Insitu\\Coal\\ash', 'Insitu\\Coal\\tonnes'), 'tonnes');
  assert.equal(besideName('Insitu\\Coal\\ash', 'ROM\\Coal\\tonnes'), 'ROM\\Coal\\tonnes');
  assert.equal(besideName('ash', 'tonnes'), 'tonnes');
  assert.equal(fullName('Insitu\\Coal\\ash', 'rd'), 'Insitu\\Coal\\rd');
  assert.equal(fullName('ash', 'rd'), 'rd');
});

test("a rule's kind changed keeps its weight, and starts a weight from the first that adds up", () => {
  const was = { by: 'weighted_by', field: 'volume', times: 'rd' };
  assert.deepEqual(ruleFor('approximate', was, 'Insitu\\Coal\\csn', ['Insitu\\Coal\\volume']), { by: 'approximate', field: 'volume', times: 'rd' });
  assert.deepEqual(ruleFor('weighted_by', { by: 'sum' }, 'Insitu\\Coal\\ash', ['Insitu\\Coal\\tonnes']), { by: 'weighted_by', field: 'tonnes' });
  assert.deepEqual(ruleFor('same', was, 'dip', []), { by: 'same', total: 'largest' });
  assert.deepEqual(ruleFor('sum', was, 'x', []), { by: 'sum' });
  // By block (decision 0129): a thickness starts stacked, an area a footprint, a length a block's own, any other a
  // block's own by area; one already by block keeps what it had.
  assert.deepEqual(ruleFor('block', was, 'ROM\\Coal\\thickness', []), { by: 'block', total: 'stacked' });
  assert.deepEqual(ruleFor('block', null, 'ROM\\Coal\\Area', []), { by: 'block', total: 'footprint' });
  assert.deepEqual(ruleFor('block', null, 'length', []), { by: 'block', total: 'own' });
  assert.deepEqual(ruleFor('block', null, 'ROM\\Coal\\dip', []), { by: 'block', total: 'by_area' });
  assert.deepEqual(ruleFor('block', { by: 'block', total: 'own' }, 'ROM\\Coal\\dip', []), { by: 'block', total: 'own' });
});

test('what opening says of a table: its name and how many fields need a basis', () => {
  const line = 'Reserves Base: converted as the project opened (levels pit › strip kept on the table; 24 fields marked Source; a basis set on 199 fields; 18 fields need a basis set (Loss\\Roof\\tonnes and 17 more)); save to keep it';
  assert.deepEqual(openingLine(line), { table: 'Reserves Base', needs: 18 });
  assert.deepEqual(openingLine('Haul-back: converted as the project opened (levels strip kept on the table); save to keep it'), { table: 'Haul-back', needs: 0 });
});

test('the seam is the level marked, else the one named for it and not marked otherwise', () => {
  const levels = [{ name: 'Strip' }, { name: 'Seam' }, { name: 'Ply' }];
  assert.equal(seamAmong(levels), 1);
  assert.equal(seamAmong([{ name: 'Strip' }, { name: 'Ply' }]), -1);
  assert.equal(seamAmong(withSeam(levels, 2)), 2, 'a mark before a name');
  assert.equal(seamAmong(withSeam(levels, -1)), -1, 'none, though one is named Seam');
});
