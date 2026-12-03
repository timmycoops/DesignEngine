// A table's checks on screen (decision 0117, workstream 4b): what the check form waits for and saves, a saved check back
// in the form, the outcome marks, and the Tables list's words. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { checkDraftOf, checkLine, checkRowsWords, listedChecksWords, newCheckDraft, OUTCOME, saveCheckParams, STARTER_CHECK } from '../src/panels/checks.ts';

test('no rows like these waits for its words, then its name', () => {
  const d = newCheckDraft('no_rows');
  assert.deepEqual(saveCheckParams('t1', d), { wait: 'Say the rows it looks for, such as ash: >40' });
  assert.deepEqual(saveCheckParams('t1', { ...d, when: { ash: '  ' } }), { wait: 'Say the rows it looks for, such as ash: >40' });
  assert.deepEqual(saveCheckParams('t1', { ...d, when: { ash: '>15' } }), { wait: 'Give the check a name' });
  assert.deepEqual(saveCheckParams('t1', { ...d, when: { ash: '>15', seam: '' }, name: ' High ash ' }), { params: { table: 't1', name: 'High ash', kind: 'no_rows', when: { ash: '>15' } } });
});

test('a total waits for its field, the other side, a tolerance of 0 or more, and its name', () => {
  const d = { ...newCheckDraft('total'), name: 'Budget' };
  assert.deepEqual(saveCheckParams('t1', d), { wait: 'Pick the field it adds up' });
  assert.deepEqual(saveCheckParams('t1', { ...d, field: 'tonnes' }), { wait: 'Type the total it is held against' });
  assert.deepEqual(saveCheckParams('t1', { ...d, field: 'tonnes', number: 'lots' }), { wait: 'Type the total it is held against' });
  assert.deepEqual(saveCheckParams('t1', { ...d, field: 'tonnes', against: 'table' }), { wait: 'Pick the table it is held against' });
  assert.deepEqual(saveCheckParams('t1', { ...d, field: 'tonnes', number: '590', within: '-1' }), { wait: 'A tolerance is 0 or more, or empty for exactly' });
  // Against 590 t, within 1 %; thousands typed with commas.
  assert.deepEqual(saveCheckParams('t1', { ...d, field: 'tonnes', number: '1,590', within: '1' }).params, { table: 't1', name: 'Budget', kind: 'total', when: {}, field: 'tonnes', against: { number: 1590 }, within: { amount: 1, percent: true } });
  // Exactly, when the tolerance is left empty; against another table's same field over its own filter.
  const other = saveCheckParams('t1', { ...d, field: 'tonnes', against: 'table', other: 't2', otherWhen: { strip: '3' }, within: '' }).params;
  assert.deepEqual(other.against, { table: 't2', when: { strip: '3' } });
  assert.equal('within' in other, false);
  // A change keeps the check's id.
  assert.equal(saveCheckParams('t1', { ...d, field: 'tonnes', number: '1' }, 'c9').params.check, 'c9');
});

test('every block balances takes no words and starts named', () => {
  const d = newCheckDraft('balances');
  assert.equal(d.name, STARTER_CHECK.name);
  assert.deepEqual(saveCheckParams('t1', { ...d, when: { seam: 'U' } }).params, { table: 't1', name: 'Every block balances', kind: 'balances' });
});

test('a saved check comes back into the form as it was', () => {
  const total = checkDraftOf({ id: 'c1', name: 'Against 50m', kind: 'total', field: 'tonnes', when: { range: 'East' }, against: { table: { table: 't2', name: 'Reserves 50m', field: 'coal', when: { strip: '3' } } }, within: { amount: 10, percent: false } });
  assert.deepEqual([total.against, total.other, total.otherField, total.otherWhen, total.within, total.percent, total.when], ['table', 't2', 'coal', { strip: '3' }, '10', false, { range: 'East' }]);
  const exact = checkDraftOf({ id: 'c2', name: 'Budget', kind: 'total', field: 'tonnes', against: { number: 590 } });
  assert.deepEqual([exact.against, exact.number, exact.within], ['number', '590', '']);
});

test('outcomes read as a mark and words', () => {
  assert.deepEqual([OUTCOME.passes.mark, OUTCOME.fails.mark, OUTCOME.cant_tell.mark], ['✓', '✗', '?']);
  assert.equal(checkLine({ check: { id: 'c', name: 'High ash', kind: 'no_rows' }, outcome: 'fails', said: '2 rows fit ash: >15' }), 'High ash fails: 2 rows fit ash: >15');
});

test('the Tables list says none, all passing, which fail, or how many can’t tell', () => {
  assert.deepEqual(listedChecksWords({ checks: 0, checks_failing: [], checks_cant_tell: 0 }), { mark: '', words: '–', tone: 'none' });
  assert.equal(listedChecksWords({ checks: 1, checks_failing: [], checks_cant_tell: 0 }).words, 'passes');
  assert.equal(listedChecksWords({ checks: 3, checks_failing: [], checks_cant_tell: 0 }).words, 'all 3 pass');
  assert.deepEqual(listedChecksWords({ checks: 3, checks_failing: ['High ash'], checks_cant_tell: 1 }), { mark: '✗', words: '1 of 3 fails: High ash', tone: 'refused' });
  assert.equal(listedChecksWords({ checks: 3, checks_failing: ['A', 'B'], checks_cant_tell: 0 }).words, '2 of 3 fail: A, B');
  assert.equal(listedChecksWords({ checks: 2, checks_failing: [], checks_cant_tell: 1 }).words, "1 of 2 can't tell");
});

test('the line over a check’s rows', () => {
  assert.equal(checkRowsWords({ count: 2, rows: [{}, {}], solids: ['a', 'b'] }, 'High ash'), '2 rows behind High ash; 2 solids on them');
  assert.equal(checkRowsWords({ count: 1234, rows: new Array(200).fill({}), solids: [] }, 'Thin coal'), '1,234 rows behind Thin coal, the first 200 shown; 0 solids on them');
});
