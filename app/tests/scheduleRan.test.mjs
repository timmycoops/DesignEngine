// A scenario's run on the table as it was: said only where the table changed in something the run read.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isOlder } from '../src/panels/scheduleRan.ts';

test('new formulas alone never make a run old; any other change does', () => {
  const output = (revision) => ({ id: 'out', kind: 'table', revision: 1, attributes: { 'scheduled table': 'T', 'scheduled revision': revision } });
  const on = (revision, unchanged_since) => [{ id: 'T', kind: 'table', revision, attributes: {}, ...(unchanged_since === undefined ? {} : { unchanged_since }) }];
  assert.equal(isOlder(on(4), output(4)), false);
  assert.equal(isOlder(on(5), output(4)), true, 'an edit');
  assert.equal(isOlder(on(6, 4), output(4)), false, 'two formulas put on');
  assert.equal(isOlder(on(6, 5), output(4)), true, 'an edit, then a formula');
  assert.equal(isOlder(on(3), output(4)), true, 'undone to before it ran');
  assert.equal(isOlder([], output(4)), false, 'its table deleted: said elsewhere');
});
