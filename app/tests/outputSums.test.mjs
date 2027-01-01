// What the Output page opens with (decision 0149): what a run dug and when it finishes, its slowest full month and its bars.
// Hand sums. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { together, bigWords } from '../src/panels/format.ts';
import { dugInAll, outputBars, outputLead, slowestMonth } from '../src/panels/outputSums.ts';

const words = (said) => said.map((s) => s.words).join('');
const sum = (xs) => xs.reduce((a, x) => a + x, 0);
/** A run from 1 January 2027, `waste` and `coal` a month, digging from its first hour to `end`. */
function run(waste, coal, { end = '2027-06-16 00:00', hours = 166 * 24, start = '2027-01-01', coalFrom = 0, more = [] } = {}) {
  const labels = waste.map((_, k) => `2027-0${k + 1}`);
  const from = Date.UTC(2027, 0, Number(start.slice(8)));
  const edges = labels.map((_, k) => Math.max(0, (Date.UTC(2027, k, 1) - from) / 3_600_000));
  const processes = [{ name: 'Prestrip', unit: 'bcm', digs: true, done: sum(waste) }, { name: 'Coal', unit: 't', digs: true, done: sum(coal) }, ...more.map((m) => ({ ...m, done: sum(m.done) }))];
  return { name: 'Base', start, end, processes, periods: [{ what: 'by month', labels, edges, done: [waste, coal, ...more.map((m) => m.done)] }], tasks: { process: [0, 1], start: [0, coalFrom], finish: [hours, hours] } };
}
const EVEN = [1_500_000, 1_500_000, 1_500_000, 1_500_000, 1_500_000, 700_000];

test('an amount is said short, as the report says it', () => {
  assert.deepEqual([bigWords(11_520_000, 'BCM'), bigWords(2_208_000, 't'), bigWords(720_400, 'BCM'), bigWords(12_340, 't'), bigWords(950, 't'), bigWords(999_700, 't'), bigWords(9_996_000, 't')], ['11.5 MBCM', '2.21 Mt', '720 kBCM', '12.3 kt', '950 t', '1.00 Mt', '10.0 Mt']);
});

test('what it dug, when it finishes, and the month slowest for both; the last part month is never the slowest', () => {
  const v = run([1_500_000, 1_400_000, 800_000, 1_500_000, 1_500_000, 300_000], [300_000, 280_000, 150_000, 300_000, 300_000, 50_000]);
  assert.deepEqual(dugInAll(v), { waste: 7_000_000, coal: 1_380_000, ratio: 7_000_000 / 1_380_000 });
  assert.equal(words(outputLead(v)), 'Base digs 7.00 MBCM of waste for 1.38 Mt of coal and finishes on 16 Jun 2027. Mar 2027 is the slowest full month for both.');
});

test('a month each where they differ, one where only one has a slowest, none where its months are alike', () => {
  const coal = [300_000, 300_000, 300_000, 100_000, 300_000, 50_000];
  assert.match(words(outputLead(run([1_500_000, 900_000, 1_500_000, 1_500_000, 1_500_000, 1], coal))), /\. Feb 2027 is the slowest full month for waste, and Apr 2027 for coal\.$/);
  assert.match(words(outputLead(run(EVEN, coal))), /\. Apr 2027 is the slowest full month for coal\.$/);
  assert.match(words(outputLead(run(EVEN, [3e5, 3e5, 3e5, 3e5, 3e5, 1e5]))), /finishes on 16 Jun 2027\.$/);
});

test('a month with none is said as that, not as the slowest; one before coal is first dug is neither', () => {
  assert.match(words(outputLead(run(EVEN, [3e5, 3e5, 0, 3e5, 3e5, 1e5]))), / No coal is dug in Mar 2027\.$/);
  assert.match(words(outputLead(run(EVEN, [3e5, 0, 0, 3e5, 3e5, 1e5]))), / No coal is dug in 2 full months, the first Feb 2027\.$/);
  // Coal starts on 2 February, so January and February aren't full months of it.
  const late = run(EVEN, [0, 2e5, 3e5, 1e5, 3e5, 1e5], { coalFrom: 32 * 24 });
  assert.deepEqual(slowestMonth(late, [1]), { month: '2027-04', none: 0 });
});

test("a run that starts part way through a month doesn't count it, and two full months are too few to say", () => {
  const mid = run([1, 1_500_000, 1_000_000, 1_500_000, 1_500_000, 1], [1, 1, 1, 1, 1, 1], { start: '2027-01-20', hours: 147 * 24 });
  assert.deepEqual(slowestMonth(mid, [0]), { month: '2027-03', none: 0 });
  assert.equal(slowestMonth(run([1, 2, 3], [1, 1, 1], { hours: 59 * 24 }), [0]), null);
});

test('waste alone, coal alone, neither; drilling is no waste', () => {
  const v = run(EVEN, EVEN, { more: [{ name: 'Drill', unit: 'bcm', digs: false, done: EVEN }] });
  assert.equal(dugInAll(v).waste, 8_200_000, 'not the drilled ground as well');
  const only = (k) => words(outputLead({ ...v, processes: v.processes.map((p, i) => (i === k ? p : { ...p, digs: false })) }));
  assert.match(only(0), /^Base digs 8\.20 MBCM of waste and finishes on/);
  assert.match(only(1), /^Base digs 8\.20 Mt of coal and finishes on/);
  assert.equal(only(9), 'Base finishes on 16 Jun 2027.');
});

test('its bars: every process of waste added, in thousands once they are big, coal where there is no waste', () => {
  const v = run([20_000, 30_000], [500, 600], { more: [{ name: 'Dragline', unit: 'm3', digs: true, done: [1_000, 2_000] }] });
  assert.deepEqual(outputBars(v, v.periods[0]), { what: 'Waste', unit: 'kBCM', process: 'Prestrip', values: [21, 32] });
  const coal = { processes: [v.processes[1]] };
  assert.deepEqual(outputBars(coal, { labels: ['a', 'b'], done: [[500, 600]] }), { what: 'Coal', unit: 't', process: 'Coal', values: [500, 600] });
  assert.equal(outputBars({ processes: [] }, { labels: [], done: [] }), null);
});

test('a number stays on the line of its unit, and the rest may break', () => {
  assert.equal(together('makes 5,476 kt of product, 77 %. $13.8 M by 21 Sep 2027, 17 days on'), 'makes 5,476\u00a0kt of product, 77\u00a0%. $13.8\u00a0M by 21 Sep 2027, 17 days on');
  assert.equal(together('11.5 MBCM for 2.21 Mt; 3 trucks, 6 Mar'), '11.5\u00a0MBCM for 2.21\u00a0Mt; 3 trucks, 6 Mar');
});
