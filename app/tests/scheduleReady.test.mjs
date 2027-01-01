// Ready for a schedule on screen (decision 0117, workstream 5b): the Tables list's Schedule cell, Build's headline, and
// the button beside each line not met. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { listedScheduleWords, readyFix, readyLead, scheduledSaid } from '../src/panels/scheduleReady.ts';

test('the Tables list says ready with a tick, what is missing in orange, and a dash with no rows', () => {
  assert.deepEqual(listedScheduleWords({ rows: 0, schedule_ready: false, schedule_said: '4 missing: levels, names, quantities, qualities' }), { mark: '', words: '–', tone: 'none' });
  assert.deepEqual(listedScheduleWords({ rows: 3, schedule_ready: false, schedule_said: '4 missing', plain: 'calendars' }), { mark: '', words: 'Calendars', tone: 'none' }, 'never one to dig from');
  assert.deepEqual(listedScheduleWords({ rows: 1436, schedule_ready: true, schedule_said: 'ready' }), { mark: '✓', words: 'ready', tone: 'ok' });
  assert.deepEqual(listedScheduleWords({ rows: 3, schedule_ready: true, schedule_said: 'ready, with no Scheduled fields; 1 check fails' }), { mark: '✓', words: 'ready, with no Scheduled fields; 1 check fails', tone: 'ok' });
  assert.deepEqual(listedScheduleWords({ rows: 622, schedule_ready: false, schedule_said: '2 missing: levels, quantities' }), { mark: '!', words: '2 missing: levels, quantities', tone: 'warning' });
});

test('the sheet opens with what it can dig, by its own names, or how many things it needs', () => {
  const said = (r) => readyLead(r).map((s) => s.words).join('');
  const line = (l, ok, words = '') => ({ line: l, title: '', ok, said: words });
  const base = { ready: true, lines: [line('levels', true), line('quantities', true, 'Coal by tonnes (in situ), Overburden by volume')], schedule_fields: ['Scheduled\\Coal\\tonnes', 'Scheduled\\Waste\\volume'], checks_failing: 0 };
  assert.equal(said(base), 'This table is ready for a schedule. It can dig Coal by tonnes (in situ), Overburden by volume. A schedule can carry its 2 Scheduled fields.');
  assert.match(said({ ...base, schedule_fields: [] }), / It has no Scheduled fields\.$/);
  assert.match(said({ ...base, checks_failing: 1 }), / One of its own checks fails: that doesn't stop a schedule, but look at it first\.$/);
  const short = { ready: false, lines: [line('levels', false), line('nodes', false), line('quantities', false), line('qualities', true)], schedule_fields: [], checks_failing: 2 };
  assert.equal(said(short), "This table can't be scheduled yet. It needs three things. Two of its own checks fail: that doesn't stop a schedule, but look at it first.");
  assert.equal(said({ ...short, lines: short.lines.slice(2), checks_failing: 0 }), "This table can't be scheduled yet. It needs one thing.");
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
  const coal = readyFix(line('quantities', { said: 'Insitu\\Coal\\tonnes has no basis: set it on Build’s Fields…', fields: ['Insitu\\Coal\\tonnes'] }));
  assert.deepEqual([coal.kind, coal.focus, coal.needsOnly], ['fields', 'Insitu\\Coal\\tonnes', true]);
  const none = readyFix(line('quantities', { said: 'nothing to dig: add a field in t or m³ that adds up' }));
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

test('Scheduled fields are counted by what they are of', () => {
  assert.equal(scheduledSaid(['Scheduled\\Coal\\tonnes', 'Scheduled\\Coal\\as', 'Scheduled\\Waste\\volume']), 'Scheduled: 2 fields of Coal, 1 of Waste.');
  assert.equal(scheduledSaid(['Scheduled\\dig_hours']), 'Scheduled: 1 field.');
});
