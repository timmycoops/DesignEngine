import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cutsFrom, NO_RAW_ASH, rawAshOf, washMissing, washRows } from '../src/panels/washGuess.ts';

test('cuts are densities that rise, typed with or without the F', () => {
  assert.deepEqual(cutsFrom('1.30 1.40, F1.50'), [1.3, 1.4, 1.5]);
  for (const bad of ['', '1.4 1.3', '1.3 x', '130']) assert.equal(cutsFrom(bad), null, bad);
});

test('each grid is guessed from its digits and letters, and left to pick where two fit or none does', () => {
  const codes = ['rd', 'as', 'y130', 'a130', 'CY1.4', 'CA1.4', 'yld15', 'ash15', 'y160', 'yy160', 'a160'];
  assert.deepEqual(washRows([1.3, 1.4, 1.5, 1.6, 1.7], codes), [
    { density: 1.3, yield: 'y130', ash: 'a130' },
    { density: 1.4, yield: 'CY1.4', ash: 'CA1.4' },
    { density: 1.5, yield: 'yld15', ash: 'ash15' },
    { density: 1.6, yield: '', ash: 'a160' },
    { density: 1.7, yield: '', ash: '' },
  ]);
  assert.equal(rawAshOf(codes), 'as');
  assert.equal(rawAshOf(['rd', 'a130']), '');
});

test('what is still to pick is said, a grid picked twice too', () => {
  const row = { density: 1.3, yield: 'y130', ash: 'a130' };
  assert.equal(washMissing([row], 'as'), '');
  assert.equal(washMissing([{ ...row, ash: '' }], 'as'), 'F1.30 needs its ash grid');
  assert.match(washMissing([row], ''), /raw ash/);
  assert.equal(washMissing([row], 'a130'), 'a130 is picked twice');
});

test('a curve to nearly all the coal can go without a raw ash grid, once that is picked', () => {
  const rows = [{ density: 2, yield: 'y200', ash: 'a200' }];
  assert.match(washMissing(rows, ''), /raw ash/);
  assert.equal(washMissing(rows, NO_RAW_ASH), '');
  assert.equal(washMissing(rows, 'as'), '');
});
