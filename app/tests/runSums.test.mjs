// What the plant's run comes to on the Blend page (decision 0135, CB4): its piles over a run, what held it back in words,
// the mass balance, its hours a day, and the Stockpiles table's rows. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { csvOf, periodRows, plantOf, plantUnfinished, setPlant, sumOf } from '../src/panels/blendSums.ts';
import { balanceOf, calendarOf, groupsOf, hoursOf, hoursWords, leadWords, overWords, pileGiven, pilesLead, pilesOf, removeRow, runSum, setPile, setTrains, shutdownsOf, shutWords, strayPiles, trainsOf } from '../src/panels/runSums.ts';

const near = (got, want, within = 1e-6) => assert.ok(Math.abs(got - want) <= within, `${got} is not ${want}`);
const pile = (kind, name, start, into, out, room = null) => ({ kind, name, start, into, out, end: start + into - out, room });
/** Solids and water of tonnes at a moisture. */
const wet = (side, what, tonnes, share) => ({ side, what, tonnes, solids: tonnes * (1 - share), water: tonnes * share });
// A month: `dug` on to a pile, `washed` off it, 60 % of it product by solids. Coal and rejects 10 % water, product 10 %, so none's added.
const month = (label, days, start, dug, washed, held, more = {}) => {
  const made = washed * 0.6;
  return {
    label,
    from: `${label}-01`,
    to: `${label}-${days}`,
    made: [{ tonnes: dug * 0.7, qualities: [10], densest: 1.4, cut_costs: 0, why: '', specs: [], plan: { at_densities: dug * 0.68, by_rules: dug * 0.66, tonnes: made, qualities: [10], why: '', specs: [] } }],
    coal: [{ source: 'U', tonnes: dug, stone: 0, on_default: 0, raw: [20], reserves: [null], into: [dug * 0.7], rejects: dug * 0.3, not_placed: 0, water: 0, clean: null, plan: { group: 'U', into: [made], rejects: washed * 0.4, not_placed: 0, water: 0, start, end: start + dug - washed } }],
    campaigns: [],
    run: { hours: 500, could_wash: 100_000, washed, held, shut: [], trains: null, railed: made, piles: [pile('ROM', 'U', start, dug, washed, 60_000), pile('Product', 'Coking', 5_000, made, made + (label === '2027-03' ? 5_000 : 0))], balance: [wet('In', 'ROM piles at the start', start, 0.1), wet('In', 'Coal dug', dug, 0.1), { side: 'In', what: 'Water the plant adds', tonnes: 0, solids: 0, water: 0 }, wet('Out', 'Coking', made, 0.1), wet('Out', 'Rejects', washed * 0.4, 0.1), wet('Out', 'ROM piles at the end', start + dug - washed, 0.1)], ...more },
  };
};
const VIEW = {
  state: { blended: true, by: 'month', changed: null, mode: '' },
  planned: true,
  rated: true,
  qualities: [{ name: 'ash', approximate: false }],
  products: [{ name: 'Coking', rank: 1, highest_cut: null, cut_read_as: null, specs: [] }],
  periods: [month('2027-01', 31, 10_000, 150_000, 100_000, 'Hours'), month('2027-02', 28, 60_000, 110_000, 100_000, 'Hours'), month('2027-03', 31, 70_000, 0, 70_000, 'Coal')],
};

test("a pile over a run starts as its first period did and ends as its last, what's moved added up", () => {
  const [u] = pilesOf(VIEW, null, 'ROM');
  assert.deepEqual([u.start, u.into, u.out, u.end, u.most, u.ends], [10_000, 260_000, 270_000, 0, 70_000, [60_000, 70_000, 0]]);
  assert.deepEqual(pilesOf(VIEW, 1, 'ROM').map((p) => [p.start, p.end]), [[60_000, 70_000]]);
  const s = sumOf(VIEW, null);
  assert.deepEqual([s.coal[0].plan.start, s.coal[0].plan.end], [10_000, 0]);
  near(s.made[0].plan.byRules, 260_000 * 0.66);
  assert.equal(sumOf({ ...VIEW, rated: false }, null).made[0].plan.byRules, null);
  assert.deepEqual([runSum(VIEW, null).washed, runSum(VIEW, null).used, runSum({ ...VIEW, periods: [{ ...VIEW.periods[0], run: null }] }, null)], [270_000, 90, null]);
});

test('what held it back, the coal waiting and how it ends, in words', () => {
  assert.equal(leadWords(VIEW), 'The plant is short of hours in 2 of 3 months. The most coal waiting is 70 kt, at the end of Feb 2027. It runs on 1 month past the last coal dug, to Mar 2027, until the piles are empty.');
  const two = { ...VIEW, periods: VIEW.periods.slice(0, 2) };
  assert.equal(leadWords(two), 'The plant is short of hours every month. The most coal waiting is 70 kt, at the end of Feb 2027. 70 kt of coal and 5 kt of product is still on the piles at the end.');
  assert.match(leadWords({ ...VIEW, periods: [VIEW.periods[0], month('2027-02', 28, 60_000, 110_000, 100_000, 'Trains')] }), /^The plant is short of hours in 1 of 2 months, and waits for trains in 1\./);
  assert.equal(overWords(VIEW), 'U from Feb 2027, by up to 10 kt', 'a full pile is not over');
  assert.deepEqual([shutWords([['2027-07-01', '2027-07-10']]), shutWords([['2027-07-28', '2027-08-02']]), shutWords([['2027-07-05', '2027-07-05']])], ['1 to 10 Jul 2027', '28 Jul 2027 to 2 Aug 2027', '5 Jul 2027']);
});

test('the Stockpiles sheet opens with the piles that overfill, or the fullest', () => {
  const said = (v) => pilesLead(v).map((s) => s.words).join('');
  const piles = (of) => ({ ...VIEW, periods: VIEW.periods.map((p, n) => ({ ...p, run: { ...p.run, piles: of.map(([name, ends, room]) => ({ kind: 'ROM', name, start: 0, into: 0, out: 0, end: ends[n], room })) } })) });
  // 60, 70 and 0 kt at the three ends, with room for 60.
  assert.equal(said(VIEW), "U overfills, first in Feb 2027: 70 kt at a month's end, with room for 60 kt.");
  assert.equal(said(piles([['U', [50_000, 90_000, 0], 60_000], ['M', [70_000, 65_000, 0], 60_000], ['L', [1_000, 2_000, 0], 60_000]])), "Two of the three ROM piles overfill, the first in Jan 2027. U is the worst: 90 kt at a month's end, with room for 60 kt.");
  assert.equal(said(piles([['U', [50_000, 90_000, 0], 60_000], ['M', [1_000, 1_000, 0], 60_000]])), "One of the two ROM piles overfills: U, first in Feb 2027, 90 kt at a month's end, with room for 60 kt.");
  assert.match(said(piles([['U', [90_000, 0, 0], 60_000], ['M', [90_000, 0, 0], 80_000]])), /^Both ROM piles overfill, the first in Jan 2027\. U is the worst/);
  // By its share of its room: 30 of 40 is fuller than 50 of 100, and one with no room isn't counted.
  assert.equal(said(piles([['U', [50_000, 0, 0], 100_000], ['M', [30_000, 0, 0], 40_000], ['L', [99_000, 0, 0], null]])), "Every ROM pile holds its coal. M is the fullest, 30 kt at a month's end, with room for 40 kt.");
  assert.equal(said(piles([['U', [5_000, 9_000, 0], null], ['M', [30_000, 40_000, 0], null]])), 'No ROM pile has a limit. The most on one is 40 kt, on M, at the end of Feb 2027.');
  assert.match(said(piles([['U', [0, 0, 0], 60_000], ['M', [0, 0, 0], null]])), /^No coal waits for the plant\./);
});

test('the mass balance over a run takes the piles once, and its solids add up', () => {
  const b = balanceOf(VIEW, null);
  assert.deepEqual(b.into.map((r) => [r.what, r.tonnes]), [['ROM piles at the start', 10_000], ['Coal dug', 260_000], ['Water the plant adds', 0]]);
  assert.deepEqual([b.all.into.tonnes, b.wet, b.ok], [270_000, true, true]);
  near(b.all.out.tonnes, 270_000);
  near(b.all.into.solids, 243_000);
  near(b.into[1].moisture, 10);
  // Ten tonnes gone from the rejects is said.
  const lost = structuredClone(VIEW);
  lost.periods[1].run.balance[4].tonnes -= 10;
  assert.deepEqual([balanceOf(lost, 1).ok, Math.round(balanceOf(lost, 1).apart)], [false, 10]);
  const dry = structuredClone(VIEW);
  for (const p of dry.periods) for (const r of p.run.balance) r.solids = r.water = null;
  assert.deepEqual([balanceOf(dry, null).wet, balanceOf(dry, null).ok, balanceOf(dry, null).all.into.solids], [false, true, null]);
});

test("the CSV has the plant's hours, what held it back and its piles after the plan", () => {
  const [head, first] = periodRows(VIEW);
  assert.equal(head.length, first.length);
  assert.deepEqual(head.slice(-8), ['Plant hours', 'Its hours could wash, t', 'Washed, t', 'Held back by', 'Most railed, t', 'Railed, t', 'U ROM pile at the end, t', 'Coking Product pile at the end, t']);
  assert.deepEqual(first.slice(-8), [500, 100_000, 100_000, 'Hours', '', 60_000, 60_000, 5_000]);
  assert.equal(csvOf(periodRows({ ...VIEW, rated: false })).includes('Plant hours'), false);
});

const CALENDARS = { columns: ['calendar', 'from', 'hours', 'availability', 'utilisation', 'count'].map((name) => ({ name })), rows: [['Plant hours', '2028-01-01', '24', '80', '85', ''], ['Plant hours', '2027-01-01', '24', '90', '85', ''], ['Site', '2027-01-01', '20', '', '', '2']] };

test('its hours a day are its calendar on the day the run starts', () => {
  const h = hoursOf(CALENDARS, 'plant hours', '2027-06-01');
  near(h.run, 24 * 0.9 * 0.85);
  assert.equal(hoursWords(h), '24 h a day, 90 % available, 85 % used: 18.4 h a day. It changes with the date');
  near(hoursOf(CALENDARS, 'Plant hours', '2028-06-01').run, 24 * 0.8 * 0.85);
  near(hoursOf(CALENDARS, 'Site', '').run, 40);
  assert.deepEqual([calendarOf(CALENDARS, ''), hoursOf(CALENDARS, '', ''), calendarOf({ ...CALENDARS, rows: CALENDARS.rows.slice(0, 2) }, ''), calendarOf(CALENDARS, 'Night')], [null, null, 'Plant hours', null]);
  const down = { columns: ['who', 'from', 'to', 'hours', 'reason'].map((name) => ({ name })), rows: [['Plant', '2027-07-01', '2027-07-10', '', 'yearly shutdown'], ['LD1', '2027-01-01', '2027-01-02', '', ''], ['site', '2027-03-05', '2027-03-05', '6', '']] };
  assert.deepEqual(shutdownsOf(down, 'Site'), ['1 to 10 Jul 2027, yearly shutdown', '5 Mar 2027, 6 h a day']);
});

const cols = ['pile', 'kind', 'start', 'room', 'trains', 'note'].map((name) => ({ name }));

test('a pile is found by its feed group or the coal in it, and written as one row', () => {
  const t = { columns: cols, rows: [['Rider', '', '5000', '60000', '240000', ''], ['Upper', 'ROM', '20000', '60000', '', 'survey'], ['Coking', 'Product', '', '120000', '', '']] };
  // Piled apart, then washed together: both rows are its.
  const both = pileGiven(t, 'ROM', 'Rider + Upper', ['Rider', 'Upper']);
  assert.deepEqual([both.rows, both.start, both.room], [[0, 1], '25000', '120000']);
  const one = setPile(t, 'ROM', 'Rider + Upper', ['Rider', 'Upper'], { room: '150000' });
  assert.deepEqual(one, [['Rider + Upper', 'ROM', '25000', '150000', '240000', 'survey'], ['Coking', 'Product', '', '120000', '', '']]);
  assert.deepEqual(pileGiven(t, 'Product', 'Rider').rows, [0], 'a row that says no kind may be either');
  assert.deepEqual(pileGiven(t, 'Product', 'Upper').rows, []);
  // One with nothing left said is taken out, and the trains stay.
  const none = setPile({ columns: cols, rows: one }, 'ROM', 'Rider + Upper', [], { start: '', room: '', note: '' });
  assert.deepEqual(none, [['Coking', 'Product', '', '120000', '240000', '']]);
  assert.deepEqual(setPile({ columns: cols, rows: [] }, 'Product', 'Coking', [], { start: '400' }), [['Coking', 'Product', '400', '', '', '']]);
});

test('the trains stand on the first row, or on one alone', () => {
  assert.deepEqual(setTrains({ columns: cols, rows: [] }, '240000'), [['', '', '', '', '240000', '']]);
  assert.deepEqual(setTrains({ columns: cols, rows: [['', '', '', '', '240000', '']] }, ''), []);
  const t = { columns: cols, rows: [['A', 'ROM', '1', '', '', ''], ['B', 'ROM', '2', '', '9', '']] };
  assert.equal(trainsOf(t), '9');
  assert.deepEqual(setTrains(t, '8').map((r) => r[4]), ['8', '']);
});

test('coal washed another way since the last blend has piles by what Feed says now', () => {
  const coal = ['Rider', 'Upper', 'Lower'].map((source) => ({ source, plan: { group: source === 'Lower' ? 'Lower' : 'Rider + Upper' } }));
  const view = { periods: [{ coal }] };
  assert.deepEqual(groupsOf(view, null).map((g) => [g.name, g.members]), [['Rider + Upper', ['Rider', 'Upper']], ['Lower', ['Lower']]]);
  const apart = groupsOf(view, '');
  assert.deepEqual(apart.map((g) => g.name), ['Rider', 'Upper', 'Lower']);
  assert.deepEqual(groupsOf(view, 'Upper + Lower').map((g) => g.name), ['Rider', 'Upper + Lower']);
  const t = { columns: cols, rows: [['Rider + Upper', 'ROM', '5000', '', '240000', ''], ['Lower', 'ROM', '100', '', '', '']] };
  const stray = strayPiles(t, apart.map((g) => pileGiven(t, 'ROM', g.name, g.members)));
  assert.deepEqual(stray, [0], 'a pile of two washed apart is neither');
  assert.deepEqual(removeRow(t, 0), [['Lower', 'ROM', '100', '', '240000', '']]);
});

test("the plant's rate, calendar and moistures stay with its rules as a density changes, and a moisture alone is waited for", () => {
  const t = { columns: ['density', 'shortest campaign', 'most changes', 'products a wash', 'feed rate', 'calendar', 'rom moisture', 'product moisture', 'reject moisture'].map((name) => ({ name })), rows: [['1.6', '1', '4', '1', '800', 'Site', '9', '10', '20'], ['1.45', '', '', '', '', '', '', '', '']] };
  const p = plantOf(t);
  assert.deepEqual([p.rate, p.calendar, p.rom, p.product, p.rejects, plantUnfinished(p)], ['800', 'Site', '9', '10', '20', null]);
  assert.deepEqual(setPlant(t, { rate: '900' }), [['1.45', '1', '4', '1', '900', 'Site', '9', '10', '20'], ['1.6', '', '', '', '', '', '', '', '']]);
  assert.match(plantUnfinished({ ...p, rejects: '' }), /needs all three/);
  assert.equal(plantUnfinished({ ...p, rom: '', product: '', rejects: '' }), null);
});
