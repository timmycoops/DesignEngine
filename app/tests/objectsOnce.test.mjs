// What panels read off the whole list of objects is worked out once a list, and again for a new one. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { idsOf, namesOf, revisionsOf } from '../src/panels/objectsOnce.ts';

test('the same list is read once, and a list with a revision again', () => {
  let read = 0;
  const row = (id, revision) => ({ get id() { read++; return id; }, revision, name: `${id} name` });
  const list = [row('a', 1), row('b', 2)];
  assert.equal(revisionsOf(list), 'a:1,b:2');
  assert.equal(read, 2);
  assert.equal(revisionsOf(list), 'a:1,b:2');
  assert.equal(read, 2, 'not gone over again');
  assert.equal(revisionsOf([row('a', 1), row('b', 3)]), 'a:1,b:3');
  assert.deepEqual([...idsOf(list)], ['a', 'b']);
  assert.equal(namesOf(list).get('b'), 'b name');
  assert.equal(revisionsOf(undefined), '');
});
