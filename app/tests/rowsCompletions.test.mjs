// What a calculated column's editor offers inside `rows(…)` and after it (decision 0151): its words, the table's own
// names, another table's where it's named, and what's read of them. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { EditorState } from '@codemirror/state';
import { CompletionContext } from '@codemirror/autocomplete';
import { scriptCompletions } from '../src/design-system/kit/scriptCompletions.ts';

const call = (name) => ({ name, signature: `${name}()`, what: name });
const names = {
  kind: 'formula',
  row: 'row',
  fields: [{ name: 'coal', unit: 't' }, { name: 'ROM\\ash', unit: '%' }],
  labels: ['strip'],
  tables: [
    { name: 'Blocks', columns: [{ name: 'coal_out', unit: 'words' }], filters: [], rows: true },
    { name: 'Rates', columns: [{ name: 'rate' }], filters: [] },
  ],
  calls: { table: [], tableGlobals: [], library: [call('days')], unitParts: [], starlark: [], rowGlobals: [call('rows')], rows: [call('total'), call('place')] },
};

const offered = async (typed, given = names) => {
  const got = await scriptCompletions(() => given)(new CompletionContext(EditorState.create({ doc: typed }), typed.length, true));
  return got ? got.options.map((o) => o.label) : null;
};

test('rows is offered on a calculated column and nowhere else', async () => {
  assert.ok((await offered('ro')).includes('rows'));
  assert.ok(!(await offered('ro', { ...names, row: undefined })).includes('rows'));
});

test('inside rows( its words, each once', async () => {
  assert.deepEqual(await offered('rows('), ['within=', 'where=', 'by=', 'upto=True', 'last=', 'next=', 'of=']);
  assert.ok(!(await offered('rows(by="coal down", ')).includes('by='));
});

test('in its quotes the names that fit', async () => {
  assert.deepEqual(await offered('rows(of="'), ['Blocks'], 'a parameter table has no rows to read');
  assert.deepEqual(await offered('rows(within="'), ['strip']);
  assert.deepEqual(await offered('rows(within=["strip", "'), ['strip']);
  assert.deepEqual(await offered('rows(by="co'), ['coal down', 'coal up', 'ROM\\\\ash down', 'ROM\\\\ash up', 'strip down', 'strip up']);
  assert.deepEqual(await offered('rows(where="coal: >0; '), ['coal: ', 'ROM\\\\ash: ', 'strip: ']);
  assert.deepEqual(await offered('rows(where="coal: '), [], 'what it holds is typed');
  assert.deepEqual(await offered('rows(of="Blocks", where="'), ['coal_out: ']);
});

test('after it what is read, then the column', async () => {
  assert.deepEqual(await offered('rows(next=4).'), ['total', 'place']);
  assert.deepEqual(await offered('rows(next=4).total("'), ['coal', 'ROM\\\\ash', 'strip']);
  assert.deepEqual(await offered('rows().average("ROM\\\\ash", by="'), ['coal', 'ROM\\\\ash', 'strip']);
  assert.deepEqual(await offered('rows(of="Blocks").most("'), ['coal_out']);
});
