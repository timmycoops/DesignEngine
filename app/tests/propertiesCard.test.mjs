// Properties over the view (decision 0148): when it's a card, a tag or nothing, and what it says of a mesh and of several.
// Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { cardNow, cardShown, foldCard, openCard, setCardRoom } from '../src/workspace/propertiesCard.ts';
import { checksSaid, figure, onceEach, pickedOn } from '../src/panels/pickedWords.ts';

const shown = (picked = 1) => cardShown(picked, cardNow());

test('nothing picked is nothing, one or several a card, and nothing over the view while it is at the side', () => {
  assert.deepEqual([shown(0), shown(1), shown(4)], ['none', 'card', 'card']);
  setCardRoom({ atSide: true, tool: false });
  assert.equal(shown(), 'none');
  setCardRoom({ atSide: false, tool: false });
  assert.equal(shown(), 'card');
});

test('folded, it stays a tag until its tag is clicked', () => {
  foldCard();
  assert.deepEqual([shown(1), shown(3), shown(0)], ['tag', 'tag', 'none']);
  openCard();
  assert.equal(shown(), 'card');
});

test('a tool folds it, its tag opens it over the tool, and the tool closing brings it back', () => {
  setCardRoom({ atSide: false, tool: true });
  assert.equal(shown(), 'tag');
  openCard();
  assert.equal(shown(), 'card');
  // Another tool in the first one's place: still a tool there.
  setCardRoom({ atSide: false, tool: true });
  assert.equal(shown(), 'card');
  foldCard();
  assert.equal(shown(), 'tag');
  setCardRoom({ atSide: false, tool: false });
  assert.equal(shown(), 'card');
});

const sound = { closed: true, manifold: true, consistent_winding: true, non_degenerate: true, non_self_intersecting: true };

test('a mesh says its checks in a line: faults by name, an open surface none, one never run said', () => {
  assert.deepEqual(checksSaid(sound, true), { text: 'Closed, no faults', ok: true });
  assert.deepEqual(checksSaid({ ...sound, closed: false }, false), { text: 'Open, no faults', ok: true });
  assert.deepEqual(checksSaid({ ...sound, closed: false, non_self_intersecting: false }, true), { text: 'Not closed, crosses itself', ok: false });
  assert.deepEqual(checksSaid({ ...sound, non_self_intersecting: null }, true), { text: 'Closed, no faults, crossings not checked', ok: false });
});

test('a figure is whole from a thousand up and finer as it gets smaller', () => {
  assert.deepEqual([336_042.42, 1000, 512.34, 0.1234].map(figure), ['336,042', '1,000', '512.3', '0.123']);
});

test('several say what they are and where', () => {
  const name = (id) => ({ a: 'blocks', b: 'toes' })[id];
  const on = (layer, kind) => ({ layer, kind });
  assert.equal(pickedOn([on('a', 'solid'), on('a', 'solid')], 'Solid', name), 'solids on blocks');
  assert.equal(pickedOn([on('a', 'solid'), on('b', 'string')], null, name), 'objects on 2 layers');
});

test('a pick has each once, where it was last, and a whole mine of them takes no time', () => {
  assert.deepEqual(onceEach(['a', 'b', 'a', 'c', 'b']), ['a', 'c', 'b']);
  assert.deepEqual(onceEach([]), []);
  const mine = Array.from({ length: 300_000 }, (_, k) => `block ${k}`);
  const from = performance.now();
  assert.equal(onceEach([...mine, mine[0]]).at(-1), mine[0]);
  // One look at each against each would be minutes.
  assert.ok(performance.now() - from < 2000);
});
