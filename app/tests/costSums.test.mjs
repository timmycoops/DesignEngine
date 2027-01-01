// The sums behind the Costs page (decision 0139, DH5), each worked by hand. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addCost, addRate, COST_COLUMNS, costBars, costPeriods, costRows, costsLead, costTotal, each, money, rowWords, shares } from '../src/panels/costSums.ts';
import { wordsOf } from '../src/panels/truckSums.ts';

const line = (name, part, total, rows = []) => ({ name, part, total, rows });
/** The mine of the engine's test: $665,000 over 180,000 BCM and 20,000 t. */
const LINES = [line('Truck haul, waste', 'haul', 184_000), line('Truck haul, coal', 'haul', 15_000), line('Digger', 'load', 270_000), line('Loader', 'load', 16_000), line('Drill and blast', 'other', 135_000), line('Dozers', 'dump', 45_000), line('Graders', 'other', 0)];
const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, `${a}, by hand ${b}`);

test('dollars as they are read', () => {
  assert.deepEqual([money(665_000), money(1_234_000), money(13_760_000), money(240_000_000), money(0)], ['$665,000', '$1.23 M', '$13.8 M', '$240 M', '$0']);
  assert.deepEqual([each(3.6944), each(null)], ['$3.69', '–']);
});

test('a bar a cost, dearest first, one that came to nothing left out', () => {
  const bars = costBars(LINES);
  assert.deepEqual(bars.map((b) => b.name), ['Digger', 'Truck haul, waste', 'Drill and blast', 'Dozers', 'Loader', 'Truck haul, coal']);
  near(bars.reduce((a, b) => a + b.share, 0), 1);
  near(bars[0].length, 1);
  near(bars[1].length, 184 / 270);
  assert.deepEqual(bars.filter((b) => b.moving).map((b) => b.name), ['Truck haul, waste', 'Dozers', 'Truck haul, coal']);
  assert.deepEqual(costBars([line('Digger', 'load', 0)]), []);
});

test('hauling and dumping take 244 of the 665, and with loading 530', () => {
  const s = shares(LINES);
  near(s.moving, 244 / 665);
  near(s.loaded, 530 / 665);
  assert.equal(shares([line('Digger', 'load', 0)]), null);
});

test('the page opens with the whole, a BCM and a tonne, what hauling and dumping take and how hauling goes', () => {
  // Hauling a BCM trucked: $2 off 40 BCM, then $1.50 off 60.
  const month = (hauled, trucked = [40, 60]) => ({ what: 'month', labels: trucked.map((_, k) => `2027-0${k + 1}`), cost: [trucked.map(() => 1)], waste: trucked, coal: trucked.map(() => 0), trucked, hauled });
  const run = { start: '2027-01-01 00:00', end: '2027-03-01 00:00', total: 665_000, waste: 180_000, coal: 20_000, trucked: 100, periods: [month([80, 90])], dumps: [] };
  const words = (r, lines = LINES) => wordsOf(costsLead(r, lines));
  const head = 'The run costs $665,000: $3.69 a BCM of waste, or $33.25 a tonne of coal.';
  assert.equal(words(run), `${head} Hauling and dumping is 37 % of it, and hauling falls from $2.00 to $1.50 a BCM by Feb 2027.`);
  assert.equal(words({ ...run, periods: [month([80, 150])] }), `${head} Hauling and dumping is 37 % of it, and hauling rises from $2.00 to $2.50 a BCM by Feb 2027.`);
  assert.equal(words({ ...run, periods: [month([80, 180, 84], [40, 60, 40])] }), `${head} Hauling and dumping is 37 % of it, and hauling is dearest in Feb 2027, $3.00 a BCM.`, 'its dearest month is between the ends');
  assert.match(words({ ...run, periods: [month([80, 90, 60.5, 60], [40, 60, 40, 40])] }), / falls from \$2\.00 to \$1\.50 a BCM by Feb 2027\.$/, 'when it gets there, not when the run ends');
  assert.equal(words({ ...run, periods: [month([80, 120])] }), `${head} Hauling and dumping is 37 % of it.`, 'the same all the way');
  assert.equal(words({ ...run, periods: [month([80, 0], [40, 0])] }), `${head} Hauling and dumping is 37 % of it.`, 'a month with none trucked has no cost a BCM');
  // None of what there is none of.
  assert.equal(words({ ...run, coal: 0 }, [line('Digger', 'load', 665_000)]), 'The run costs $665,000: $3.69 a BCM of waste.');
  assert.equal(words({ ...run, waste: 0, coal: 0, periods: [] }, [line('Truck haul', 'haul', 665_000)]), 'The run costs $665,000. Hauling and dumping is all of it.');
});

test("a period's figures are its own, and the run's all of them over all of it", () => {
  const p = { what: 'month', labels: ['2027-01', '2027-02', '2027-03'], cost: [[100, 300, 0], [50, 0, 25]], waste: [50, 100, 0], coal: [0, 30, 0], trucked: [40, 60, 0], hauled: [80, 180, 0] };
  assert.deepEqual(costRows(p).map((r) => [r.label, r.total, r.bcm, r.tonne, r.haul]), [['Jan 2027', 150, 3, null, 2], ['Feb 2027', 300, 3, 10, 3], ['Mar 2027', 25, null, null, null]]);
  const all = costTotal(p);
  assert.deepEqual([all.total, all.haul], [475, 2.6]);
  near(all.bcm, 475 / 150);
  // Months where they can be read as bars, else the next up.
  const many = { ...p, labels: Array.from({ length: 61 }, () => '2027-01') };
  assert.equal(costPeriods({ periods: [many, { ...p, what: 'quarter' }] }).what, 'quarter');
});

test('what a row of the table came to', () => {
  const lines = [line('Haul', 'haul', 184_000, [{ row: 1, per: 'truck hour', rate: 460, quantity: 400, cost: 184_000 }]), line('Blast', 'other', 0, [{ row: 2, per: 'BCM', rate: null, quantity: 180_000, cost: 0 }, { row: 3, per: 'BCM', rate: 1, quantity: 0, cost: 0 }])];
  assert.deepEqual([0, 1, 2, 3].map((k) => rowWords(lines, k, true)), [{ said: '400 truck hours, $184,000', note: false }, { said: '180,000 BCM, no rate yet', note: true }, { said: 'fits nothing in the run', note: true }, { said: '', note: false }]);
  assert.deepEqual(rowWords(lines, 0, false), { said: '', note: false });
});

test('one more cost goes last, one more rate above the one it takes from', () => {
  const t = { columns: COST_COLUMNS.map((name) => ({ name })), rows: [['Blast', 'BCM', '', 'all waste', 'strip: S1', '0.75', 'other']] };
  assert.deepEqual(addCost(t, 'Graders')[1], ['Graders', 'unit hour', '', '', '', '', '']);
  assert.deepEqual(addRate(t, 0), [['Blast', 'BCM', '', 'all waste', '', '', 'other'], t.rows[0]]);
});
