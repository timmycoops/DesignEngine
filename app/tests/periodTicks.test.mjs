import assert from 'node:assert/strict';
import test from 'node:test';
import { changed, isDate, periodsLead, ticked, ticksOf, usualRows } from '../src/panels/periodTicks.ts';
import { periodSpan, shownAt, shownBy, tickedKeys } from '../src/panels/schedulePeriods.ts';
import { wordsOf } from '../src/panels/truckSums.ts';

const table = (...rows) => ({ columns: [{ name: 'period' }, { name: 'length' }, { name: 'to' }], rows });
const on = (t) => ticksOf(t).filter((k) => k.on).map((k) => k.period);

test('a scenario is reported by its rows, and with none by day, month and year', () => {
  assert.deepEqual(on(null), ['day', 'month', 'year']);
  const older = table(['Shifts', '12', '6 months'], ['day', '', '2 years'], ['month', '', '5 years'], ['year', '', '']);
  assert.deepEqual(on(older), ['shift', 'day', 'month', 'year']);
  const ticks = ticksOf(older);
  assert.deepEqual([ticks[0].length, ticks[1].to, ticks[3].to], ['12', '2 years', ''], 'a month runs the whole run whatever an older row says');
  assert.equal(wordsOf(periodsLead(ticksOf(null))), 'The run is reported by day, month and year.');
  assert.deepEqual(periodsLead(ticksOf(table(['week', '', '']))).filter((s) => s.strong).map((s) => s.words), ['week']);
  assert.match(wordsOf(periodsLead(ticksOf(table()))), /^No period is ticked, so the run is reported by the usual/);
});

test('a tick puts its row in, finest first, and takes it out, the others as they were', () => {
  const t = table(['day', '', '2 years'], ['year', '', '']);
  assert.deepEqual(ticked(t, 'shift', true), [['shift', '12', '6 months'], ['day', '', '2 years'], ['year', '', '']]);
  assert.deepEqual(ticked(t, 'quarter', true), [['day', '', '2 years'], ['quarter', '', ''], ['year', '', '']]);
  assert.deepEqual(ticked(t, 'day', false), [['year', '', '']]);
  assert.deepEqual(ticked(t, 'day', true), t.rows, 'ticked already: its stop is kept');
  assert.deepEqual(changed(t, 'day', 'to', ' 2028-01-01 ')[0], ['day', '', '2028-01-01']);
  assert.deepEqual(usualRows(t), [['day', '', '6 months'], ['month', '', ''], ['year', '', '']]);
  assert.deepEqual([isDate('2028-01-01'), isDate('6 months')], [true, false]);
});

test('the periods shown are those ticked, months once shifts, days or weeks have stopped', () => {
  const of = (what, ticked, until) => ({ what, ticked, until, edges: [0, 24] });
  // Days for 48 hours of a 1,000 hour run; quarters there but not ticked.
  const view = { end_hour: 1000, periods: [of('by day', true, 48), of('by month', true, 1000), of('by quarter', false, 1000), of('by year', true, 1000)] };
  assert.deepEqual(tickedKeys(view), ['by day', 'by month', 'by year']);
  assert.equal(shownBy(view, 'by quarter').what, 'by month');
  assert.equal(shownAt(view, 'by day', 48).periods.what, 'by day');
  const past = shownAt(view, 'by day', 49);
  assert.deepEqual([past.periods.what, past.stopped.what], ['by month', 'by day']);
  // Months not ticked either: the coarsest that is, and never an unticked list by chance.
  assert.equal(shownBy({ periods: [of('by day', true, 48), of('by month', false, 1000), of('by year', true, 1000)] }, 'by quarter').what, 'by year');
  assert.deepEqual([periodSpan(view.periods[0], 0), periodSpan(view.periods[0], 1)], [[0, 24], [24, 48]]);
});
