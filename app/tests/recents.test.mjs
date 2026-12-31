// The projects the start page lists (decision 0147): newest first, one a path, those opened before the list was kept
// found by what each was left on, and a project's name, folder, age and size in words.
import assert from 'node:assert/strict';
import test from 'node:test';
import { forgetProject, openedWords, placeOf, recents, rememberProject, sizeWords } from '../src/workspace/recents.ts';

const store = (kept = {}) => {
  const held = new Map(Object.entries(kept).map(([k, v]) => [k, JSON.stringify(v)]));
  return { getItem: (k) => held.get(k) ?? null, setItem: (k, v) => void held.set(k, v) };
};

test('one opened again goes first, whatever the case or slashes of its path, and twelve are kept', () => {
  const s = store();
  assert.deepEqual(recents(s), []);
  rememberProject('D:\\Pits\\A.zdp', 1, s);
  rememberProject('D:\\Pits\\B.zdp', 2, s);
  rememberProject('d:/pits/a.zdp', 3, s);
  assert.deepEqual(recents(s), [{ path: 'd:/pits/a.zdp', opened: 3 }, { path: 'D:\\Pits\\B.zdp', opened: 2 }]);
  for (let k = 0; k < 20; k++) rememberProject(`D:\\Pits\\${k}.zdp`, 10 + k, s);
  assert.equal(recents(s).length, 12);
  assert.equal(recents(s)[0].path, 'D:\\Pits\\19.zdp');
});

test('with no list yet, the projects a side or group is remembered for, the last used first', () => {
  const s = store({ 'zd.side.v1': [['', 'tables'], ['D:\\A.zdp', 'design'], ['D:\\B.zdp', 'schedule']], 'zd.ribbon.stage.v1': [['D:\\C.zdp', 'strings'], ['D:\\A.zdp', 'solids']] });
  assert.deepEqual(recents(s).map((r) => [r.path, r.opened]), [['D:\\B.zdp', null], ['D:\\A.zdp', null], ['D:\\C.zdp', null]]);
  // One opened now is first, and the rest are kept with it.
  rememberProject('D:\\A.zdp', 5, s);
  assert.deepEqual(recents(s).map((r) => [r.path, r.opened]), [['D:\\A.zdp', 5], ['D:\\B.zdp', null], ['D:\\C.zdp', null]]);
  for (const r of recents(s)) forgetProject(r.path, s);
  assert.deepEqual(recents(s), [], 'an emptied list stays empty');
});

test('what storage holds that is not a list is no list', () => {
  assert.deepEqual(recents(store({ 'zd.recent.v1': { a: 1 } })), []);
  assert.deepEqual(recents(store({ 'zd.recent.v1': [null, 3, { path: 4 }, { path: 'D:\\A.zdp', opened: 'x' }, { path: 'D:\\B.zdp', opened: 7 }] })), [{ path: 'D:\\B.zdp', opened: 7 }]);
});

test('a name, a folder, an age and a size in words', () => {
  assert.deepEqual(placeOf('D:\\Pits\\West pit.zdp'), { name: 'West pit', folder: 'D:\\Pits' });
  assert.deepEqual(placeOf('/pits/Old.zdproj'), { name: 'Old', folder: '/pits' });
  const now = new Date(2026, 11, 31, 14, 0);
  assert.equal(openedWords(new Date(2026, 11, 31, 9, 5).getTime(), now), 'Today 09:05');
  assert.equal(openedWords(new Date(2026, 11, 30, 23, 59).getTime(), now), 'Yesterday 23:59');
  assert.equal(openedWords(new Date(2026, 10, 2, 9, 5).getTime(), now), '2 Nov 2026');
  assert.equal(openedWords(null, now), 'Before this list');
  assert.deepEqual([sizeWords(400), sizeWords(4_260_000), sizeWords(42_600_000), sizeWords(2_140_000_000), sizeWords(null)], ['1 KB', '4.3 MB', '43 MB', '2.1 GB', 'Older folder']);
});
