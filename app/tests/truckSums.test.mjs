// What the Trucks page says and the rows its edits write (decision 0136, TH2): a run's trucks by period, what each digger's
// hours went on, its coal against no limit, and the fleets and cycle times. Hand sums, each exact to a billionth. Run with
// `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addCycle, addDate, addFleet, calendarWords, changedWords, coalAgainst, CYCLE_COLUMNS, fewestIn, firstSizes, fitsWords, fleetRows, fleetsOf, fleetWords, holdSteady, hoursRows, laterWords, leadWords, leftOut, missingWords, placesFor, removeFleet, setFleet, setNumber, setRow, sixWords, sizesBetween, standsIn, steadyLine, steadyNumber, triedWords, TRUCK_COLUMNS, truckPeriods, truckRows, tryButton, wordsOf } from '../src/panels/truckSums.ts';

const near = (got, want) => assert.ok(Math.abs(got - want) <= 1e-9, `${got} is not ${want}`);
// Two months of one fleet of 20 trucks, 500 hours a truck: 10,000 truck hours there. In the first all are used and 4 more
// wanted (2,000 hours short); in the second 6,000 hours are used, 12 trucks.
const month = (more = {}) => ({
  what: 'by month', labels: ['2027-01', '2027-02'], edges: [0, 744, 1416],
  done: [[100_000, 100_000], [40_000, 60_000]],
  worked: [[300, 400], [350, 350]], operating: [[500, 500], [500, 500]],
  trucks: { trucks: [[20, 20]], there: [[10_000, 10_000]], used: [[10_000, 6_000]], short: [[2_000, 0]], wanted: [[24, 12]], waited: [[100, 0], [0, 0]] },
  ...more,
});
const run = (more = {}) => ({ start: '2027-01-01', end: '2027-02-28 06:00', end_hour: 1_398, units: ['EX1', 'LD1'], processes: [{ name: 'Prestrip' }, { name: 'Coal' }], periods: [month()], trucks: { fleets: ['Ultra class'], limited: true, share: 'soonest' }, ...more });
const LOADING = [{ unit: 'EX1', process: 'Prestrip', load: 'waste' }, { unit: 'LD1', process: 'Coal', load: 'coal' }];

test('a month: trucks wanted, there, used and short, and their hours', () => {
  const [a, b] = truckRows(month(), 0, true);
  assert.deepEqual([a.wanted, a.there, a.used, a.short, a.usedHours, a.thereHours], [24, 20, 20, 4, 10_000, 10_000]);
  assert.deepEqual([b.wanted, b.there, b.used, b.short], [12, 20, 12, 0]);
});

test('with the limit off, what is used past the trucks there are is short', () => {
  const free = month({ trucks: { trucks: [[20, 20]], there: [[10_000, 10_000]], used: [[13_000, 6_000]], short: [[3_000, 0]], wanted: [[26, 12]], waited: [[0, 0], [0, 0]] } });
  const [a, b] = truckRows(free, 0, false);
  assert.deepEqual([a.used, a.short, b.used, b.short], [20, 6, 12, 0]);
});

test('a month the trucks work no hours has none, and nothing is divided by nothing', () => {
  const shut = month({ trucks: { trucks: [[null, 20]], there: [[0, 10_000]], used: [[0, 6_000]], short: [[0, 0]], wanted: [[null, 12]], waited: [[0, 0], [0, 0]] } });
  assert.deepEqual(truckRows(shut, 0, true)[0], { label: 'Jan 2027', wanted: 0, there: 0, used: 0, short: 0, usedHours: 0, thereHours: 0 });
  assert.equal(steadyNumber(truckRows(shut, 0, true)), 20);
});

test('one number held is said; a fleet that changes has none', () => {
  assert.equal(steadyNumber(truckRows(month(), 0, true)), 20);
  assert.equal(steadyNumber([{ there: 20 }, { there: 18 }]), null);
});

test('the finest periods that can be read as bars', () => {
  const of = (what, n, trucks = {}) => ({ what, labels: Array(n).fill('x'), trucks });
  assert.equal(truckPeriods([of('by month', 24), of('by quarter', 8), of('by year', 2)]).what, 'by month');
  assert.equal(truckPeriods([of('by month', 120), of('by quarter', 40), of('by year', 10)]).what, 'by quarter');
  assert.equal(truckPeriods([of('by month', 600), of('by quarter', 200), of('by year', 50)]).what, 'by year');
  assert.equal(truckPeriods([of('by month', 12, null)]), null);
});

test('later than no limit, in words', () => {
  assert.equal(laterWords(0.2), null);
  assert.equal(laterWords(5), 'less than a day later');
  assert.equal(laterWords(24), '1 day later');
  assert.equal(laterWords(-72), '3 days sooner');
});

test('the lead with the limit on: the number, the day against no limit, the months it is all in use, who waited', () => {
  assert.equal(wordsOf(leadWords(run(), 0, month(), { end_hour: 1_398 - 72 })), 'With a steady 20 trucks it finishes on 28 Feb 2027, 3 days later than with no limit. The whole fleet is in use for 1 of 2 months. EX1 waited 100 hours for trucks.');
  assert.match(wordsOf(leadWords(run(), 0, month(), { end_hour: 1_398 })), /, the same day as with no limit\. /);
  assert.doesNotMatch(wordsOf(leadWords(run(), 0, month(), null)), /no limit/);
  const none = month({ trucks: { ...month().trucks, waited: [[0, 0], [0, 0]] } });
  assert.match(wordsOf(leadWords(run(), 0, none, null)), /No digger waited\.$/);
  const two = month({ trucks: { ...month().trucks, waited: [[100, 0], [0, 40]] } });
  assert.match(wordsOf(leadWords(run(), 0, two, null)), /Its diggers waited 140 hours for trucks, EX1 the most\.$/);
});

test('the lead with the limit off: the most and the fewest it wanted', () => {
  const off = run({ trucks: { fleets: ['Ultra class'], limited: false, share: 'soonest' } });
  assert.equal(wordsOf(leadWords(off, 0, month(), null)), 'The limit is off, so every digger has a truck when it needs one. It finishes on 28 Feb 2027, but it swings from 24 trucks in Jan 2027 to 12 in Feb 2027. Turn the limit on to hold one number.');
});

test("a digger's hours: digging, waiting and nothing to dig come to its operating hours", () => {
  const [ex, ld] = hoursRows(run(), month(), LOADING);
  assert.deepEqual([ex.digging, ex.waiting, ex.idle], [700, 100, 200]);
  assert.equal(ex.said, '13% of its time on blocks');
  assert.deepEqual([ld.digging, ld.waiting, ld.idle, ld.said], [700, 0, 300, 'coal goes first: no waiting']);
  assert.equal(hoursRows(run(), month(), [])[1].said, 'loads no trucks');
});

test("a digger's deadhead hours come out of those with nothing to dig", () => {
  const [ex, ld] = hoursRows(run(), month({ deadhead: [[36, 24], [0, 0]] }), LOADING);
  assert.deepEqual([ex.digging, ex.waiting, ex.deadhead, ex.idle], [700, 100, 60, 140]);
  assert.deepEqual([ld.deadhead, ld.idle], [0, 300]);
});

test('coal so far against no limit, and the first six months', () => {
  const free = { processes: ['Prestrip', 'Coal'], labels: ['Jan 2027', 'Feb 2027'], edges: [0, 744, 1416], end_hour: 1_300, done: [[0, 0], [70_000, 30_000]] };
  const c = coalAgainst(run(), free, LOADING);
  assert.deepEqual(c.run, [[0, 0], [744, 40_000], [1_398, 100_000]]);
  assert.deepEqual(c.free, [[0, 0], [744, 70_000], [1_300, 100_000]]);
  assert.deepEqual([c.six, c.months], [[100_000, 100_000], 2]);
  assert.equal(coalAgainst(run(), free, LOADING.slice(0, 1)), null);
  assert.equal(wordsOf(sixWords([4_810_000, 6_320_000])), '4.81 Mt against 6.32 with no limit, 1.51 Mt less');
  assert.match(wordsOf(sixWords([1_000_000, 1_001_000])), /the same$/);
});

test('what is set and not run: the limit and who trucks go to before the tables', () => {
  const set = { truck_limit: true, truck_share: 'evenly' };
  assert.deepEqual(changedWords(set, { limited: true, share: 'evenly' }, null, 'Base trucks'), []);
  assert.deepEqual(changedWords(set, { limited: false, share: 'soonest' }, 'Base trucks has changed since', 'Base trucks'), ['the limit is on']);
  assert.deepEqual(changedWords(set, { limited: true, share: 'soonest' }, 'Base trucks has changed since', 'Base trucks'), ['trucks go to all the waste diggers evenly']);
  assert.deepEqual(changedWords(set, { limited: true, share: 'evenly' }, 'Rates has changed since', 'Base trucks'), ['Rates']);
  // Another change beside the switch is said too.
  assert.deepEqual(changedWords(set, { limited: false, share: 'evenly' }, 'Rates has changed since', 'Base trucks'), ['the limit is on', 'Rates']);
});

test('blocks with no cycle time, and what a row fits', () => {
  assert.equal(missingWords({ process: 'Coal', from: null, units: ['LD2'], blocks: 48, place: 'Pit: South; Seam: U' }), 'Coal has no cycle time on 48 blocks: Pit: South, Seam: U, dug by LD2.');
  assert.equal(fitsWords({ row: 1, blocks: 96, least: 16.8, most: 26 }), '96 blocks, 16.8 to 26.0 min');
  assert.equal(fitsWords({ row: 1, blocks: 1, least: 22, most: 22 }), '1 block');
  assert.match(fitsWords({ row: 1, blocks: 0, least: null, most: null }), /^Nothing/);
});

const T = { columns: TRUCK_COLUMNS.map((name) => ({ name })), rows: [['Ultra', '', '28', 'Trucks', '90', '180'], ['Small', '', '6', 'Site', '', '100'], ['Ultra', '2028-01-01', '20', '', '', '']] };

test('the fleets of a table, their dates in order and what each is said once', () => {
  const [u, s] = fleetsOf(T);
  assert.deepEqual([u.name, u.calendar, u.waste, u.coal, u.dates], ['Ultra', 'Trucks', '90', '180', [{ row: 0, from: '', trucks: '28' }, { row: 2, from: '2028-01-01', trucks: '20' }]]);
  assert.equal(setNumber(u), null);
  assert.equal(setNumber(s), 6);
});

test('edits of a fleet write only its own rows', () => {
  assert.deepEqual(setRow(T, 2, { trucks: '22' })[2], ['Ultra', '2028-01-01', '22', '', '', '']);
  assert.deepEqual(setFleet(T, 'ultra', { waste: '95' }).map((r) => r[4]), ['95', '', '95']);
  assert.deepEqual(removeFleet(T, 'Ultra'), [T.rows[1]]);
  // One number the whole way: what the fleet is is kept.
  assert.deepEqual(holdSteady(T, fleetsOf(T)[0], 19), [['Ultra', '', '19', 'Trucks', '90', '180'], T.rows[1]]);
});

test('another date is a year on, another fleet by a name nothing has', () => {
  assert.deepEqual(addDate(T, fleetsOf(T)[1], '2027-01-01')[2], ['Small', '2028-01-01', '6', '', '', '']);
  assert.deepEqual(addDate(T, fleetsOf(T)[0], '2027-01-01')[3], ['Ultra', '2029-01-01', '20', '', '', '']);
  assert.equal(addFleet(T, 'Trucks')[3][0], 'Fleet 3');
  assert.equal(addFleet({ ...T, rows: [['Fleet 2', '', '1', '', '', '']] }, '')[1][0], 'Fleet 3');
});

test("a fleet's calendar in words, and a unit's places in line", () => {
  const c = { columns: ['calendar', 'from', 'hours', 'availability', 'utilisation'].map((name) => ({ name })), rows: [['Site', '2027-01-01', '24', '85', '80'], ['Trucks', '2027-01-01', '24', '87', '82']] };
  assert.equal(calendarWords(c, 'trucks'), '87% available, 82% used');
  assert.equal(calendarWords(null, 'Trucks'), '');
  assert.deepEqual(placesFor('coal', '').find(([n]) => n === ''), ['', '1, coal']);
  assert.deepEqual(placesFor('waste', '').find(([n]) => n === ''), ['', '2, waste']);
  assert.ok(placesFor('waste', '2').some(([n]) => n === '2'));
  assert.ok(placesFor('waste', '1.5').some(([n]) => n === '1.5'));
});

test('the steady number: numbers that leave work undone are off the line', () => {
  const s = { tried: [{ trucks: 5, later: 9, undone: 3 }, { trucks: 19, later: 0, undone: 0 }, { trucks: 17, later: 4, undone: 0 }], fewest: [{ days: 3, trucks: 19 }, { days: 7, trucks: 17 }, { days: 14, trucks: null }] };
  assert.deepEqual(steadyLine(s), [[19, 0], [17, 4]]);
  assert.deepEqual([fewestIn(s, '3'), fewestIn(s, '7'), fewestIn(s, '14'), fewestIn(null, '3')], [19, 17, null, null]);
  // A number set that wasn't tried is asked for; none at all never is, or it would be asked for without end.
  assert.deepEqual([leftOut(s, 28), leftOut(s, 19), leftOut(s, 0), leftOut(s, null), leftOut(null, 28)], [true, false, false, false, false]);
  assert.deepEqual(s.tried.map(triedWords), ['leaves 3 tasks not done', 'the same day', '4 days later']);
});

/** Four numbers tried beside no limit, which ends 8 October with 5.65 Mt in six months. */
const none = { trucks: null, finish: '2027-10-08 02:00', later: 0, undone: 0, waited: 0, used: null, coal: 5_650_000, sooner: null, more_coal: null };
const tried = (trucks, finish, later, coal, sooner, more_coal, more = {}) => ({ trucks, finish, later, undone: 0, waited: 1_200, used: 0.874, coal, sooner, more_coal, ...more });
const TRIES = { fleet: 'Ultra', share: 'soonest', months: 6, no_limit: none, tries: [tried(15, '2027-11-27 02:00', 50, 4_250_000, 14, 280_000), tried(17, '2027-10-28 14:00', 20.5, 4_900_000, 11, 300_000), tried(19, '2027-10-08 02:00', 0, 5_648_000, 0, 1_000), tried(21, '2027-10-08 02:00', 0, 5_650_000, 0, 0)], ms: 50 };

test('the numbers of trucks to try', () => {
  const fleet = (...trucks) => ({ name: 'Ultra', calendar: '', waste: '', coal: '', dates: trucks.map((n, row) => ({ row, from: row ? `202${7 + row}-01-01` : '', trucks: n })) });
  // Two steps of a tenth either side, so the number set is the middle one.
  assert.deepEqual([firstSizes(fleet('19')), firstSizes(fleet('6')), firstSizes(fleet('1')), firstSizes(fleet('')), firstSizes(fleet('30', '20'))], [{ from: '15', to: '23' }, { from: '4', to: '8' }, { from: '1', to: '5' }, { from: '', to: '' }, { from: '24', to: '36' }]);
  assert.deepEqual(sizesBetween('15', '23'), { sizes: [15, 17, 19, 21, 23] });
  assert.deepEqual(sizesBetween('10', '20'), { sizes: [10, 13, 15, 18, 20] });
  assert.deepEqual([sizesBetween('15', '17'), sizesBetween('8', '8')], [{ sizes: [15, 16, 17] }, { sizes: [8] }]);
  assert.deepEqual([tryButton(sizesBetween('15', '23')), tryButton(sizesBetween('15', '17')), tryButton(sizesBetween('', ''))], ['Try five fleets', 'Try three fleets', 'Try five fleets']);
  for (const [a, b, why] of [['', '20', /whole numbers/], ['5.5', '20', /whole numbers/], ['0', '4', /fewest is 1/], ['20', '10', /less than the first/], ['1', '5000', /1,000/]]) assert.match(sizesBetween(a, b).why, why);
  assert.equal(standsIn(fleet('19')), '');
  assert.equal(standsIn(fleet('30', '20')), 'Each is held from start to finish, in place of 30, then 20 from 1 Jan 2028.');
});

test('fleets tried, a row a figure with no limit first', () => {
  const rows = Object.fromEntries(fleetRows(TRIES).map((r) => [r.key, r.cells]));
  assert.deepEqual(rows, {
    finish: ['8 Oct 2027', '27 Nov 2027', '28 Oct 2027', '8 Oct 2027', '8 Oct 2027'],
    later: ['', '50 days later', '21 days later', 'the same day', 'the same day'],
    coal: ['5.65', '4.25', '4.90', '5.65', '5.65'],
    less: ['', '\u22121.40', '\u22120.75', 'same', 'same'],
    waited: ['\u2013', '1,200', '1,200', '1,200', '1,200'],
    used: ['\u2013', '87%', '87%', '87%', '87%'],
    sooner: ['', '14 days sooner', '11 days sooner', 'the same day', 'the same day'],
    more: ['', '+0.28', '+0.30', 'same', 'same'],
  });
  const waste = fleetRows({ ...TRIES, no_limit: { ...none, coal: null }, tries: TRIES.tries.map((t) => ({ ...t, coal: null, more_coal: null })) });
  assert.deepEqual(waste.map((r) => r.key), ['finish', 'later', 'waited', 'used', 'sooner'], 'with no coal loaded there are no rows of it');
});

test('what the next truck is worth, in words', () => {
  assert.equal(fleetWords(TRIES), 'With 15 trucks, one more finishes it 14 days sooner, with 0.28 Mt more coal in the first 6 months. By 19, one more changes nothing.');
  assert.equal(fleetWords({ ...TRIES, tries: TRIES.tries.slice(2) }), 'From 19 trucks up, one more changes nothing.');
  // One that leaves work undone has no next truck to say; more may finish later under needed soonest; coal alone may move.
  const odd = [tried(5, '2028-01-01 00:00', 85, 1e6, null, null, { undone: 12 }), tried(9, '2028-01-01 00:00', 85, 2e6, -2, 0), tried(13, '2028-01-01 00:00', 85, 2e6, 0, 90_000)];
  assert.equal(fleetWords({ ...TRIES, tries: odd }), '5 trucks leave work not done. With 9 trucks, one more finishes it 2 days later.');
  assert.equal(fleetWords({ ...TRIES, months: 1, tries: odd.slice(2) }), 'With 13 trucks, one more finishes it the same day with 0.09 Mt more coal in the first month.');
  assert.deepEqual(fleetRows({ ...TRIES, tries: odd }).find((r) => r.key === 'later').cells[1], 'leaves 12 tasks not done');
});

test('a cycle time added for blocks with none is last, for their process and place', () => {
  const t = { columns: CYCLE_COLUMNS.map((name) => ({ name })), rows: [['', 'Prestrip', '', '', '', 'haul']] };
  assert.deepEqual(addCycle(t, { process: 'Coal', from: '2027-03-01', place: 'Pit: South' }, '26')[1], ['', 'Coal', 'Pit: South', '2027-03-01', '', '26']);
  near(addCycle(t, null, '20').length, 2);
});
