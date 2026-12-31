// The sums behind the Dumps page (decision 0139, DH2), each worked by hand. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { addRamp, addRelease, addTip, blocksShown, blockWords, choicesWords, dayOf, dumpPeriods, dumpRows, dumpsLead, lineWords, moveRow, rampUpWords, releaseWords, roomWords, stoodRows, tightest } from '../src/panels/dumpSums.ts';
import { wordsOf } from '../src/panels/truckSums.ts';

/** Two dumps over three months: 100, 200 and 100 BCM at 1.25, with 500, 100 and 300 m³ open at each month's end. */
const run = (more = {}) => ({
  end: '2027-03-20 06:00',
  start: '2027-01-01',
  end_hour: 78 * 24 + 6,
  groups: ['S1', 'S2'],
  units: ['EX1', 'EX2', 'LD1'],
  tippers: [0, 1],
  waited: [4, 0, 0],
  periods: [
    { what: 'month', labels: ['2027-01', '2027-02', '2027-03'], bcm: [[100, 80, 0], [0, 120, 100]], loose: [[125, 100, 0], [0, 150, 125]], open: [500, 100, 300], stood: [[0, 6, 0], [0, 0, 0], [0, 0, 0]] },
    { what: 'year', labels: ['2027'], bcm: [[180], [220]], loose: [[225], [275]], open: [300], stood: [[6], [0], [0]] },
  ],
  blocks: { name: ['S1 L1', 'S2 L1', 'S2 L2'], group: [0, 1, 1], room: [225, 400, 375], loose: [225, 275, 0], opened: ['2027-01-01', '2027-02-10', ''], first: ['2027-01-01', '2027-02-11', ''], last: ['2027-02-09', '2027-03-20', ''], full: ['2027-02-09 14:00', '', ''], why: ['', '', "S2 L1 wasn't full"] },
  nowhere: null,
  ...more,
});

test('the finest periods that can be read as bars, with BCM and cubes apart', () => {
  assert.equal(dumpPeriods(run()).what, 'month');
  const many = run();
  many.periods[0] = { ...many.periods[0], labels: Array.from({ length: 61 }, (_, k) => `m${k}`) };
  assert.equal(dumpPeriods(many).what, 'year');
  assert.equal(dumpPeriods(run({ periods: [] })), null);
  const rows = dumpRows(run().periods[0]);
  assert.deepEqual(rows[1].bcm, [80, 120]);
  assert.deepEqual([rows[1].loose, rows[1].open, rows[1].stood], [250, 100, 6]);
});

test('the tightest month is where the room open was least against what the next one tips', () => {
  // End of January 500 open for 250; end of February 100 open for 125.
  const least = tightest(run());
  assert.deepEqual([least.open, least.next], [100, 125]);
  const roomy = run();
  roomy.periods[0] = { ...roomy.periods[0], open: [5000, 5000, 5000] };
  assert.equal(tightest(roomy), null);
});

test('what the run came to: 500 of 1,000 m³ in two of three blocks', () => {
  const said = wordsOf(dumpsLead(run()));
  assert.match(said, /^500 m³ went into 2 of 3 dump blocks, 50 % of their room\. It finishes on 20 Mar 2027\./);
  assert.match(said, /100 m³ open, and 125 to tip in the period after/);
  assert.doesNotMatch(said, /nowhere to tip/);
  assert.match(wordsOf(dumpsLead(run({ nowhere: [1, 40] }))), /40 BCM in 1 task was left with nowhere to tip/);
});

test('hours stood beside hours waited, those with neither left out', () => {
  assert.deepEqual(stoodRows(run()), [{ unit: 'EX1', stood: 6, waited: 4 }]);
});

test('each block: full on its day, room left, or why nothing went in', () => {
  assert.deepEqual(blocksShown(run(), 'all'), [0, 1, 2]);
  assert.deepEqual(blocksShown(run(), 'used'), [0, 1]);
  assert.deepEqual(blocksShown(run(), 'unused'), [2]);
  assert.equal(blockWords(run(), 0), 'Full on 9 Feb 2027');
  assert.equal(blockWords(run(), 1), '125 m³ of room left');
  assert.equal(blockWords(run(), 2), "S2 L1 wasn't full");
});

test("a clock hour's day", () => {
  assert.equal(dayOf('2027-01-01', 0), '2027-01-01');
  assert.equal(dayOf('2027-01-01', 23.9), '2027-01-01');
  assert.equal(dayOf('2027-01-01', 31 * 24), '2027-02-01');
});

test('where a digger could tip, standing, or done', () => {
  const v = { unit: 'EX1', at: '2027-02-10 12:00', task: 'Waste on S3', standing: false, open: 1, shut: 3, choices: [] };
  assert.equal(wordsOf(choicesWords(v)), 'EX1 was sent to dig Waste on S3 at 12:00 on 10 Feb 2027. 1 of the 4 dump blocks its lines let it use was open.');
  assert.match(wordsOf(choicesWords({ ...v, standing: true, open: 0 })), /standing with nowhere to tip, next to dig Waste on S3\. None of the 3/);
  assert.match(wordsOf(choicesWords({ ...v, task: '' })), /nothing more to dig/);
});

test('what a line sends, a release opens, and the room against the need', () => {
  const l = { row: 1, tasks: 4, first: 4, bcm: 400, loose: 500, blocks: 3, room: 1000 };
  assert.equal(lineWords(l), '400 BCM, 500 m³, to 3 dump blocks of 1,000 m³');
  assert.equal(lineWords({ ...l, first: 0 }), 'the lines above come first for all 4 tasks it fits');
  assert.equal(lineWords({ ...l, tasks: 0, first: 0 }), 'fits no waste');
  assert.equal(lineWords(undefined), '');
  const r = { row: 1, blocks: 6, tasks: 3, dumps: 0, places: 3, said: [['S1', 'S1'], ['S2', 'S2']] };
  assert.equal(releaseWords(r), 'S1 after S1; S2 after S2; and 1 more');
  assert.equal(releaseWords({ ...r, places: 0, said: [] }), '6 dump blocks, from its date');
  const page = { room: 1000, blocks: 3, room_field: 'Room', needs: 500 };
  assert.match(wordsOf(roomWords(page)), /makes 500 m³\.$/);
  assert.match(wordsOf(roomWords({ ...page, needs: 1200 })), /200 more than they hold/);
  assert.match(wordsOf(roomWords({ ...page, over_ramps: 300 })), /\(Room\), beside 300 m³ left open over the last ramps\. What's sent/);
});

test('the rows an edit writes', () => {
  const tips = { columns: ['process', 'where', 'dumps', 'pick'].map((name) => ({ name })), rows: [['A', '', '', 'order'], ['B', '', '', 'shortest']] };
  assert.deepEqual(addTip(tips, null)[2], ['', '', '', 'shortest']);
  assert.deepEqual(addTip(tips, { process: 'Waste', place: 'strip: S9' })[2], ['Waste', 'strip: S9', '', 'shortest']);
  assert.deepEqual(moveRow(tips, 1, -1).map((r) => r[0]), ['B', 'A']);
  assert.equal(moveRow(tips, 0, -1), tips.rows);
  const releases = { columns: ['dump', 'after', 'lag'].map((name) => ({ name })), rows: [] };
  assert.deepEqual(addRelease(releases, { level: 'strip', dumps: 'strip: S1-S3' }), [['strip: S1-S3', 'strip: same', '']]);
  assert.deepEqual(addRelease(releases, null), [['', '', '']]);
  // A ramp takes the first number no other has.
  const ramps = { columns: ['dump', 'ramp', 'up'].map((name) => ({ name })), rows: [['', 'Ramp 1', 'blocks 1 to 3']] };
  assert.deepEqual(addRamp(ramps, 'blocks 1 to 7')[1], ['', 'Ramp 2', 'blocks 1 to 7']);
  assert.deepEqual(addRamp({ ...ramps, rows: [] }, 'blocks 1 to 7'), [['', 'Ramp 1', 'blocks 1 to 7']]);
});

test('what a ramp up the dumps leaves open', () => {
  const r = { strips: 3, pieces: 9, stays: 3, grade: 10, on: 'S1', step: 10, filled: 0, doubled: null };
  assert.equal(rampUpWords(r), '9 dump blocks left open in 3 strips, 10 % at its steepest. 3 over the last stay open');
  assert.equal(rampUpWords({ ...r, strips: 1, pieces: 1, stays: 1, grade: null, filled: 1 }), '1 dump block left open in 1 strip. 1 over the last stays open. 1 strip without a block it names');
  assert.equal(rampUpWords(null), '');
});
