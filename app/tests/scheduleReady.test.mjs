// Ready for a schedule on screen (decision 0117, workstream 5b): the Tables list's Schedule cell, Build's headline, and
// the button beside each line not met. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { listedScheduleWords, readyFix, readyHeadline } from '../src/panels/scheduleReady.ts';

test('the Tables list says ready with a tick, what is missing in orange, and a dash with no rows', () => {
  assert.deepEqual(listedScheduleWords({ rows: 0, schedule_ready: false, schedule_said: '4 missing: levels, names, coal and waste, qualities' }), { mark: '', words: '–', tone: 'none' });
  assert.deepEqual(listedScheduleWords({ rows: 3, schedule_ready: false, schedule_said: '4 missing', plain: 'calendars' }), { mark: '', words: 'Calendars', tone: 'none' }, 'never one to dig from');
  assert.deepEqual(listedScheduleWords({ rows: 1436, schedule_ready: true, schedule_said: 'ready' }), { mark: '✓', words: 'ready', tone: 'ok' });
  assert.deepEqual(listedScheduleWords({ rows: 3, schedule_ready: true, schedule_said: 'ready for coal and waste only; 1 check fails' }), { mark: '✓', words: 'ready for coal and waste only; 1 check fails', tone: 'ok' });
  assert.deepEqual(listedScheduleWords({ rows: 622, schedule_ready: false, schedule_said: '2 missing: levels, coal and waste' }), { mark: '!', words: '2 missing: levels, coal and waste', tone: 'warning' });
});

test("Build's headline: ready with its Scheduled fields, for coal and waste only, or what's missing; a failing check said beside", () => {
  const base = { ready: true, missing: [], schedule_fields: ['Scheduled\\Coal\\tonnes', 'Scheduled\\Waste\\volume'], checks_failing: 0 };
  assert.deepEqual(readyHeadline(base), { words: 'Ready: a schedule can map it, with its 2 Scheduled fields.', tone: 'ok' });
  assert.equal(readyHeadline({ ...base, schedule_fields: ['Scheduled\\Coal\\tonnes'] }).words, 'Ready: a schedule can map it, with its 1 Scheduled field.');
  assert.equal(readyHeadline({ ...base, schedule_fields: [] }).words, 'Ready for coal and waste only: it has no Scheduled fields.');
  assert.equal(readyHeadline({ ...base, checks_failing: 1 }).words, "Ready: a schedule can map it, with its 2 Scheduled fields. 1 check fails: it doesn't stop a schedule, but look at it first.");
  const missing = readyHeadline({ ready: false, missing: ['levels', 'coal and waste'], schedule_fields: [], checks_failing: 2 });
  assert.equal(missing.tone, 'warning');
  assert.equal(missing.words, "2 missing: levels, coal and waste. A schedule can't map it until each line has a tick. 2 checks fail: it doesn't stop a schedule, but look at it first.");
});

test('each line not met has the button that fixes it; a line met has none', () => {
  const line = (l, extra = {}) => ({ line: l, title: '', ok: false, said: '', ...extra });
  assert.equal(readyFix({ ...line('levels'), ok: true }), null);
  assert.equal(readyFix(line('levels')).words, 'Levels…');
  // Nodes named twice open the Grid on the first of them; blank names or no rows have nothing to open on.
  assert.deepEqual(readyFix(line('nodes', { when: { block: 'B1', strip: '1' } })), { kind: 'grid', words: 'Show them', tip: 'Opens the Grid on the first node named twice', when: { block: 'B1', strip: '1' } });
  assert.equal(readyFix(line('nodes', { said: '1 row has no name: 3' })), null);
  assert.equal(readyFix(line('nodes', { when: {} })), null);
  // Coal with no basis opens Fields… on the coal field, showing those needing a basis.
  const coal = readyFix(line('coal_and_waste', { said: 'Insitu\\Coal\\tonnes has no basis: set it on Build’s Fields…', fields: ['Insitu\\Coal\\tonnes'] }));
  assert.deepEqual([coal.kind, coal.focus, coal.needsOnly], ['fields', 'Insitu\\Coal\\tonnes', true]);
  const none = readyFix(line('coal_and_waste', { said: 'no coal tonnes: a field in t with coal in its name, adding up' }));
  assert.deepEqual([none.kind, none.focus, none.needsOnly], ['fields', undefined, false]);
  // A quality not carried by tonnes opens Fields… on it.
  const q = readyFix(line('qualities', { fields: ['Coal\\ash'] }));
  assert.deepEqual([q.kind, q.words, q.focus, q.needsOnly], ['fields', 'Fields…', 'Coal\\ash', false]);
});

test('rows off a fixed list open the Grid on the first word off it, or Levels… where the rows have none (0119)', () => {
  const off = { line: 'positions', title: "Every row on its levels' lists", ok: false, said: 'Block: B1O isn’t on its list, 1 row', when: { Block: 'B1O' } };
  const fix = readyFix(off);
  assert.equal(fix.kind, 'grid');
  assert.deepEqual(fix.when, { Block: 'B1O' });
  assert.equal(readyFix({ ...off, said: 'Block: 1 row has none', when: undefined }).kind, 'levels');
  assert.equal(readyFix({ ...off, ok: true }), null);
});
