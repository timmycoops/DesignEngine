// The Schedule side (decision 0123): the view's one canvas lent to its stage and given back, the side said to the panels
// that follow it, the schedule picked kept as the side comes and goes, and the side remembered for a project.
import assert from 'node:assert/strict';
import test from 'node:test';
import { homeView, lendView, returnView, viewLent } from '../src/viewport/viewHome.ts';
import { onSideChange, setSideNow, sideNow } from '../src/workspace/sideNow.ts';
import { onPicked, openSchedule, pickedSchedule, pickSchedule, setScheduleShower } from '../src/workspace/scheduleSide.ts';
import { keepStage, rememberSide, rememberStage, sideOf, stageOf } from '../src/workspace/stage.ts';

/** An element enough for the canvas to move between: it holds one child and knows its parent. */
function box(name) {
  const el = {
    name,
    child: null,
    appendChild(c) {
      if (c.parentElement && c.parentElement !== el) c.parentElement.child = null;
      el.child = c;
      c.parentElement = el;
    },
  };
  return el;
}
const canvas = () => ({ parentElement: null, remove() { if (this.parentElement) this.parentElement.child = null; this.parentElement = null; } });

test("the view's canvas is lent to the Schedule side's stage and goes back home, whichever mounts first", () => {
  const host = canvas();
  const home = box('design');
  const stage = box('schedule');
  const away = homeView(home, host);
  assert.equal(host.parentElement, home, 'home on Design');
  lendView(stage, host);
  assert.equal(host.parentElement, stage, 'lent to the stage');
  assert.ok(viewLent());
  returnView(box('another'));
  assert.equal(host.parentElement, stage, 'given back only by the stage it was lent to');
  returnView(stage);
  assert.equal(host.parentElement, home, 'back home');
  assert.ok(!viewLent());
  // Lent before Design's panel mounts (the app opened on the Schedule side): home takes it only once it's given back.
  away();
  lendView(stage, host);
  const again = homeView(home, host);
  assert.equal(host.parentElement, stage);
  returnView(stage);
  assert.equal(host.parentElement, home);
  again();
  assert.equal(host.parentElement, null);
});

test('the side is said to the panels that follow it, once a change', () => {
  const said = [];
  const off = onSideChange(() => said.push(sideNow()));
  setSideNow('schedule');
  setSideNow('schedule');
  setSideNow('design');
  off();
  setSideNow('tables');
  assert.deepEqual(said, ['schedule', 'design']);
  setSideNow('design');
});

test('a schedule opened from anywhere is picked and the Schedule side put in front', () => {
  let shown = 0;
  let told = 0;
  setScheduleShower(() => shown++);
  const off = onPicked(() => told++);
  openSchedule('s1');
  assert.equal(pickedSchedule(), 's1');
  assert.equal(shown, 1);
  openSchedule(null);
  assert.equal(pickedSchedule(), 's1', 'the side opened with the schedule it had');
  assert.equal(shown, 2);
  pickSchedule('s1');
  assert.equal(told, 1, 'picked again: nothing to tell');
  off();
  setScheduleShower(null);
  pickSchedule(null);
});

test('the Schedule side is remembered for a project like the others', () => {
  const store = new Map();
  const storage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) };
  rememberSide('C:/pits/a.zdp', 'schedule', storage);
  assert.equal(sideOf('C:/pits/a.zdp', storage), 'schedule');
  assert.equal(sideOf('C:/pits/b.zdp', storage), 'design');
});

test('a project saved for the first time, or to another file, stays on the side it is on', () => {
  const kept = new Map();
  const storage = { getItem: (k) => kept.get(k) ?? null, setItem: (k, v) => kept.set(k, v) };
  rememberSide(null, 'schedule', storage);
  rememberStage(null, 'solids', storage);
  keepStage(null, 'C:/pits/new.zdp', storage);
  assert.deepEqual([sideOf('C:/pits/new.zdp', storage), stageOf('C:/pits/new.zdp', storage)], ['schedule', 'solids']);
  rememberSide('C:/pits/new.zdp', 'tables', storage);
  keepStage('C:/pits/new.zdp', 'C:/pits/copy.zdp', storage);
  assert.equal(sideOf('C:/pits/copy.zdp', storage), 'tables');
});
