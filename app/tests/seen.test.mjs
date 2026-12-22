import assert from 'node:assert/strict';
import { test } from 'node:test';
import { seenNow } from '../src/workspace/seen.ts';

const at = (value, session = 1) => ({ value, session });

test('a panel in sight follows the project, one out of sight keeps what it last saw and catches up when shown', () => {
  let seen = seenNow(null, at('as opened'), true);
  assert.equal(seen.value, 'as opened');
  const left = (seen = seenNow(seen, at('as left'), true));
  // Two changes behind it: the very same thing kept, so nothing that hangs on it moves.
  seen = seenNow(seen, at('a change'), false);
  seen = seenNow(seen, at('another'), false);
  assert.equal(seen, left);
  assert.equal(seenNow(seen, at('another'), true).value, 'another');
});

test('a panel never shown, or left from another project, has nothing until it is shown', () => {
  assert.equal(seenNow(null, at('as opened'), false), null);
  const old = seenNow(null, at('old project', 1), true);
  const gone = seenNow(old, at('new project', 2), false);
  assert.equal(gone, null);
  assert.equal(seenNow(gone, at('new project', 2), true).value, 'new project');
});
