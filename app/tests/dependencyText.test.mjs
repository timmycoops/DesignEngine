// A page of dependencies as text (decision 0134, DP3): the Dependencies table's rows to text and back, the same rows
// either way, for every kind of rule; the plan's own lines; what a line refuses and what it waits for; what may come next;
// two picked places as a line. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { cantSayDeps, DEP_CELLS, depChoicesAt, depExamples, depsOut, depsToText, depTokens, groupAt, pickedLine, pickedRamp, pitsNamed, readDepRows, sameDeps, textToDeps } from '../src/panels/dependencyText.ts';
import { nodesOf } from '../src/panels/pathText.ts';

const PITS = { North: ['1', '2', '3', '5'], South: ['S10', 'S20'] };
const SHOWN = new Map([
  ['Pit', ['North', 'South']],
  ['Strip', ['1', '2', '3', '5', 'S10', 'S20']],
  ['Block', ['B1', 'B2', 'B3']],
  ['Seam', ['Overburden', 'Seam 1', 'Seam 2', 'VU1', 'VL']],
]);
const CTX = {
  levels: ['Pit', 'Strip', 'Block', 'Seam'],
  slash: ['Pit', 'Strip', 'Block', 'Seam'],
  top: [],
  shown: SHOWN,
  nodes: nodesOf(Object.entries(PITS).flatMap(([p, strips]) => strips.flatMap((s) => SHOWN.get('Block').map((b) => [p, s, b])))),
  processes: ['Drill', 'Blast', 'Dig', 'Coal'],
  orders: [{ name: 'Drill', order: 1 }, { name: 'Blast', order: 2 }, { name: 'Dig', order: 3 }, { name: 'Coal', order: 4 }],
  fields: ['ash', 'Scheduled\\Waste\\volume'],
  wordFields: ['material'],
  groupings: ['Mining group', 'Blast group', 'Blast horizon'],
  own: ['Mining group'],
  names: [{ name: 'Upper', level: 'Seam' }, { name: 'Lower', level: 'Seam' }],
};
const row = (rule, more = {}) => ({ ...Object.fromEntries(DEP_CELLS.map((c) => [c, ''])), rule, ...more });
const read = (text) => {
  const r = textToDeps(text, CTX);
  assert.equal(r.errors + r.parts, 0, `${text}\n${JSON.stringify(r.lines)}`);
  return r.rows;
};
const cells = (r) => Object.fromEntries(Object.entries(r).filter(([, v]) => v));
const said = (line) => textToDeps(line, CTX).lines.at(-1);

test("the plan's own lines, each the row it makes", () => {
  const lines = [
    ['North / 1 before South / S10', { rule: 'before', from: 'pit: North; strip: 1', to: 'pit: South; strip: S10' }],
    ['North / 1 / * / Seam 2 before North / 2 / * / Seam 1', { rule: 'before', from: 'pit: North; strip: 1; block: *; seam: Seam 2', to: 'pit: North; strip: 2; block: *; seam: Seam 1' }],
    ['North / * / * / Seam 2 before North / strip +1 / * / Seam 1', { rule: 'before', from: 'pit: North; strip: *; block: *; seam: Seam 2', to: 'pit: North; strip: +1; block: *; seam: Seam 1' }],
    ['North / 1 / B1-B3 / to Upper before South / S10 / B1 / Overburden', { rule: 'before', from: 'pit: North; strip: 1; block: B1-B3; seam: to Upper', to: 'pit: South; strip: S10; block: B1; seam: Overburden' }],
    ['Drill > Blast > Dig > Coal', { rule: 'process order', processes: 'Drill, Blast, Dig, Coal' }],
    ['top down', { rule: 'down the stack' }],
    ['Dig, Coal: blocks n to 1', { rule: 'along the strip', processes: 'Dig, Coal', order: 'n to 1' }],
    ['South waits until 2027-03-01', { rule: 'hold', where: 'pit: South', until: '2027-03-01' }],
    ['North / 1 before South / S10, lag 2 days', { rule: 'before', from: 'pit: North; strip: 1', to: 'pit: South; strip: S10', lag: '2 days' }],
  ];
  for (const [line, want] of lines) {
    const [got] = read(line);
    assert.deepEqual(cells(got), want, line);
    assert.equal(depsToText([got], CTX), line);
  }
});

test('every kind of rule goes to text and back to the same row', () => {
  const rows = [
    row('process order'),
    row('process order', { processes: 'Dig, Coal', lag: '50 %', where: 'pit: North' }),
    row('process order', { processes: 'Dig' }),
    row('down the stack', { processes: 'Dig, Coal', lag: '12 h', where: 'pit: North; strip: 1-3' }),
    row('along the strip', { group: 'Mining group', order: 'B3, B1', within: 'any, Pit', lag: '1 day' }),
    row('along the strip', { where: 'strip: 2' }),
    row('across strips', { group: 'Mining group', at: 'Seam 1', within: 'any', processes: 'Coal' }),
    row('before', { from: 'seam: Lower', to: 'strip: +1; seam: Upper', note: 'Coal out before the next strip' }),
    row('before', { from: 'pit: North; strip: 1; Mining group: West; seam: to Seam 1', to: 'pit: South; strip: S10; Mining group: same' }),
    row('before', { from: 'seam: Seam 2; process: Coal', to: 'strip: -1; seam: Seam 1; process: Dig', lag: '3 h' }),
    row('before', { from: 'strip: 1; ash: >12', to: 'strip: 2' }),
    row('before', { from: 'block: B1', to: 'strip: same; block: B2' }),
    row('blast unit', { group: 'Blast group', horizon: 'Blast horizon', where: 'pit: North' }),
    row('blast unit'),
    row('blast unit', { horizon: 'Blast horizon' }),
    row('hold', { where: 'pit: North; strip: 5', until: '2027-03-01', processes: 'Dig' }),
    row('hold', { until: '2027-03-01' }),
    row('hold', { where: 'strip: 5', until: 'Dates › Opens' }),
    row('link', { from: 'strip: 2; block: B3', to: 'strip: 3; block: B1', lag: '50 %' }),
    row('down the stack', { on: 'no' }),
    row('', { note: 'What is left to do' }),
  ];
  const text = depsToText(rows, CTX), back = read(text);
  rows.forEach((r, i) => assert.ok(sameDeps([back[i]], [r]), `${depsToText([r], CTX)}\n${JSON.stringify(cells(r))}\n${JSON.stringify(cells(back[i] ?? {}))}`));
  assert.equal(back.length, rows.length);
  assert.equal(cantSayDeps(rows, CTX), null);
  // Said the same the second time, so the pad never rewrites what's typed.
  assert.equal(depsToText(back, CTX), text);
});

test('a level left out and one written as * are not the same place', () => {
  const [left] = read('seam Lower before strip +1 / seam Upper'), [all] = read('* / * / * / Lower before strip +1 / seam Upper');
  assert.equal(left.from, 'seam: Lower');
  assert.equal(all.from, 'pit: *; strip: *; block: *; seam: Lower');
  assert.ok(!sameDeps([left], [all]));
  assert.equal(depsToText([all], CTX), '* / * / * / Lower before strip +1 / seam Upper');
});

test('a word that starts as a level does is still the word', () => {
  // The seams are named Seam 1 and Seam 2, and the level is Seam.
  for (const line of ['Seam 2 before strip +1 / Seam 1', 'seam Seam 2 before strip +1 / seam Seam 1']) {
    const rows = read(line);
    assert.deepEqual([rows[0].from, rows[0].to], ['seam: Seam 2', 'strip: +1; seam: Seam 1']);
    assert.equal(depsToText(rows, CTX), 'Seam 2 before strip +1 / Seam 1');
  }
  assert.equal(read('Seam 1, Seam 2 before strip +1 / seam to Seam 1')[0].from, 'seam: Seam 1, Seam 2');
  assert.equal(read('Seam 1-Seam 2 before South')[0].from, 'seam: Seam 1-Seam 2');
});

test('a group line is what the lines below go by', () => {
  const text = 'group Mining group\nNorth / 1 / West before South / S10 / West\nblocks 1 to n\ngroup none\nblocks n to 1';
  const rows = read(text);
  assert.equal(rows[0].from, 'pit: North; strip: 1; Mining group: West');
  assert.deepEqual(rows.map((r) => r.group), ['', 'Mining group', '']);
  assert.equal(groupAt(text, 2, CTX), 'Mining group');
  assert.equal(groupAt(text, 4, CTX), '');
  assert.ok(sameDeps(read(depsToText(rows, CTX)), rows));
});

test('a line that can not be read says why', () => {
  for (const [line, why] of [
    ['North / 9 before South / S10', /9 isn't a strip: 1, 2, 3, 5, S10, S20/],
    ['North / strip +1 before South / S10', /counts from the first place, so it goes after before/],
    ['North / 1 before North / 1 / block +1', /only the strip is counted on: for the same block, say block same/],
    ['North / 1 / * / Seam 2 / B1 before South', /no level below the seam/],
    ['North / 1 before South / S10, lag 50 %', /its lag is days or h, not a share/],
    ['North / 1 before South / S10, lag 2 weeks', /days, h/],
    ['Coal > Dig', /the Processes page has Coal after Dig: change its order there/],
    ['South waits until 2027-02-30', /isn't a date/],
    ['group Sideways', /isn't a group of yours or a field/],
    ['pit North / North before South', /North isn't a strip/],
  ])
    assert.match(said(line).err ?? `none: ${JSON.stringify(said(line))}`, why, line);
});

test('a line begun is waited for, not refused', () => {
  for (const line of ['North', 'North /', 'North / 1 bef', 'North / 1 before', 'North / 1 before Sou', 'North / 1 before South / S10, lag', 'North / 1 before South / S10, lag 2', 'top', 'blocks', 'blocks 1 to', 'South waits until', 'South waits until 2027-0', 'Dig, Coal:', 'Dig >', 'group', 'group Min', 'off:', 'seam Seam 2 before strip +'])
    assert.equal(said(line).kind, 'part', `${line}: ${JSON.stringify(said(line))}`);
});

test('notes stay with the line under them, and one at the end is kept', () => {
  const rows = read('# Keep the coal exposed\n# two strips\nseam Lower before strip +1 / seam Upper\n\n# to do');
  assert.deepEqual(rows.map((r) => r.note), ['Keep the coal exposed\ntwo strips', 'to do']);
  assert.equal(depsToText(rows, CTX), '# Keep the coal exposed\n# two strips\nseam Lower before strip +1 / seam Upper\n# to do');
});

test("a set's rows are read from the table with their places, and a column the text doesn't know goes with its row", () => {
  const t = { columns: ['rule', 'set', 'from', 'to', 'who'].map((name) => ({ name })), rows: [['top', '', '', '', ''], ['before', 'Truck', 'seam: Lower', 'strip: +1; seam: Upper', 'TC'], ['', '', '', '', ''], ['before', 'truck', 'strip: 1', 'strip: 2', '']] };
  const { rows, at } = readDepRows(t, 'Truck');
  assert.deepEqual(at, [1, 3]);
  const out = depsOut([rows[1], rows[0]], { rows, extra: [{ who: 'TC' }, {}] });
  assert.deepEqual(out, [{ rule: 'before', from: 'strip: 1', to: 'strip: 2' }, { who: 'TC', rule: 'before', from: 'seam: Lower', to: 'strip: +1; seam: Upper' }]);
});

test('what the text would lose is said before it is lost', () => {
  assert.match(cantSayDeps([row('process order'), row('down the stack', { group: 'Mining group' })], CTX).why, /doesn't read its group, Mining group/);
  assert.equal(cantSayDeps([row('process order'), row('down the stack', { group: 'Mining group' })], CTX).row, 1);
});

test('two picked places are a line', () => {
  assert.equal(pickedLine([['North', '1', 'B1', 'Seam 2']], [['South', 'S10', 'B1', 'VU1']], CTX), 'North / 1 / B1 / Seam 2 before South / S10 / B1 / VU1');
  assert.equal(pickedLine([['North', '1'], ['North', '2']], [['South', 'S10']], CTX), 'North / 1, 2 before South / S10');
  // Not every strip with every block, so not one place.
  assert.equal(pickedLine([['North', '1', 'B1'], ['North', '2', 'B2']], [['South', 'S10', 'B1']], CTX), null);
  assert.equal(pickedLine([], [['South']], CTX), null);
  // By strip and seam, every block of each: what one pit waits for in another.
  const by = ['Pit', 'Strip', 'Seam'];
  assert.equal(pickedLine([['North', '1', 'B1', 'Seam 2'], ['North', '1', 'B2', 'Seam 2']], [['South', 'S10', 'B1', 'VU1']], CTX, by), 'North / 1 / * / Seam 2 before South / S10 / * / VU1');
  assert.equal(pickedLine([['North', '1', 'B1', 'Seam 2']], [['South', 'S10', 'B1', 'VU1']], CTX, ['Pit', 'Strip']), 'North / 1 before South / S10');
  const [r] = read(pickedLine([['North', '1', 'B1', 'Seam 2']], [['South', 'S10', 'B1', 'VU1']], CTX));
  assert.equal(r.to, 'pit: South; strip: S10; block: B1; seam: VU1');
});

test('what may come next', () => {
  const at = (line, asked = false) => depChoicesAt(line, '', CTX, asked).items.map((c) => c.v);
  assert.ok(at('').includes('North') && at('').includes('top down'));
  assert.deepEqual(at('North / 1 before South / S').filter((v) => v.startsWith('S')), ['S10', 'S20']);
  assert.ok(at('North / 1 before North / ').includes('strip +1'));
  assert.ok(!at('North / ').includes('strip +1'), 'nothing to count from yet');
  assert.ok(at('North / 1 / * / ').includes('Upper') && at('North / 1 / * / ').includes('to Upper'));
  assert.ok(at('North / 1 ').includes('before '));
  assert.deepEqual(at('group '), ['Mining group', 'Blast group', 'Blast horizon', 'none']);
  assert.deepEqual(at('# North'), []);
});

test('the examples are lines the table can say', () => {
  for (const between of [false, true]) {
    const all = depExamples(CTX, between);
    assert.ok(all.length >= 2);
    for (const e of all) read(e.lines.join('\n'));
    // The mine's shared names, not one pit's top seam with another's bottom one.
    assert.ok(all.some((e) => e.lines.includes('seam Lower before strip +1 / seam Upper')), JSON.stringify(all));
  }
});

test('the colours cover the words and never overlap', () => {
  for (const line of ['North / 1 / * / Seam 2 before North / strip +1 / * / Seam 1, lag 2 days', 'group Mining group', '# a note', 'Mining group West before South']) {
    const t = depTokens(line);
    t.forEach((x, i) => assert.ok(x.from < x.to && (i === 0 || t[i - 1].to <= x.from), `${line} ${JSON.stringify(t)}`));
  }
  assert.ok(depTokens('North before South').some((t) => t.kind === 'word'));
  // A seam is the seam's colour first in its place or last, and a strip the strip's.
  const kinds = (line) => depTokens(line, CTX.slash).filter((t) => t.kind !== 'mark' && t.kind !== 'word').map((t) => t.kind);
  assert.deepEqual(kinds('seam Upper before strip +1 / seam Lower'), ['leaf', 'block', 'leaf']);
  assert.deepEqual(kinds('North / 1 / B1 / VL before South'), ['top', 'block', 'leaf', 'leaf', 'top']);
});

test('blocks kept level, each line the row it makes', () => {
  const ctx = { ...CTX, levels: ['Strip', 'Block', 'Seam', 'Bench'], slash: ['Strip', 'Block', 'Seam', 'Bench'], nodes: nodesOf([['1', 'B1'], ['1', 'B2'], ['2', 'B1'], ['2', 'B2']]), shown: new Map([['Strip', ['1', '2']], ['Block', ['B1', 'B2']], ['Seam', ['VU1']], ['Bench', ['100', '96']]]) };
  const lines = [
    ['blocks level within 1 bench', { within: '1 bench' }],
    ['blocks level within 2 benches in 1', { within: '2 benches', where: 'strip: 1' }],
    ['Dig: blocks level within 1 bench', { within: '1 bench', processes: 'Dig' }],
    ['off: blocks level within 3 seams', { within: '3 seams', on: 'no' }],
  ];
  for (const [line, want] of lines) {
    const r = textToDeps(line, ctx);
    assert.equal(r.errors + r.parts, 0, JSON.stringify(r.lines));
    assert.deepEqual(cells(r.rows[0]), { rule: 'blocks level', ...want }, line);
    assert.equal(depsToText(r.rows, ctx), line);
    assert.equal(cantSayDeps(r.rows, ctx), null);
  }
  // As the table may have it: one bench where it doesn't say, and one or many of a level.
  const stored = (within) => row('blocks level', { within });
  assert.equal(depsToText([stored('')], ctx), 'blocks level within 1 bench');
  assert.ok(sameDeps([stored('')], [stored('1 bench')]) && sameDeps([stored('2 Bench')], [stored('2 benches')]) && !sameDeps([stored('1 bench')], [stored('2 benches')]));
  for (const w of ['', '1 benches', '2 bench']) assert.equal(cantSayDeps([stored(w)], ctx), null, w);
  // Part way through, what's next; and what can't be.
  const last = (line, c = ctx) => textToDeps(line, c).lines.at(-1);
  for (const [line, next] of [['blocks le', /blocks level within 1 bench/], ['blocks level', /within 1 bench/], ['blocks level with', /within 1 bench/], ['blocks level within', /how many: 1 bench/], ['blocks level within 2', /2 benches/], ['blocks level within 2 ben', /2 benches/]]) {
    assert.equal(last(line).kind, 'part', line);
    assert.match(last(line).says, next, line);
  }
  for (const [line, why] of [['blocks level within 0 benches', /how many benches/], ['blocks level within 5 metres', /metres isn't a level under the block: 5 benches/], ['blocks level by 2', /after blocks level: within 1 bench/], ['blocks level within 1 bench, lag 2 days', /./]]) {
    assert.equal(last(line).kind, 'err', line);
    assert.match(last(line).err, why, line);
  }
  // Without benches, by the lowest level there is.
  assert.deepEqual(cells(read('blocks level within 1 seam')[0]), { rule: 'blocks level', within: '1 seam' });
  assert.match(last('blocks level', CTX).says, /within 1 seam/);
  const next = (line) => depChoicesAt(line, '', ctx, false).items.map((c) => c.v);
  assert.ok(next('').includes('blocks level within 1 bench') && next('blocks ').includes('level within 1 bench'));
  assert.deepEqual(next('blocks level '), ['within 1 bench', 'within 2 benches', 'within 3 benches']);
  assert.deepEqual(next('blocks level within 2'), ['2 benches']);
  assert.deepEqual(next('blocks level within 2 benches '), ['in ']);
  assert.ok(depExamples(ctx, false).some((e) => e.lines[0] === 'blocks level within 1 bench') && !depExamples(ctx, true).some((e) => /level/.test(e.lines[0])));
  assert.ok(depTokens('blocks level within 1 bench', ctx.levels).some((k) => k.from === 0 && k.to === 12));
});

test('a rolling ramp, each line the row it makes', () => {
  const ramp = (down, more = {}) => ({ rule: 'rolling ramp', ramp: 'West', down, ...more });
  const lines = [
    ['rolling ramp West: blocks B1 to B3', ramp('blocks B1 to B3')],
    ['rolling ramp West: North / 1-3, blocks B1 to B3', ramp('blocks B1 to B3', { where: 'pit: North; strip: 1-3' })],
    ['rolling ramp West: North, South, blocks B3 to B1, then back B2 to B3', ramp('blocks B3 to B1, then back B2 to B3', { where: 'pit: North, South' })],
    ['rolling ramp West: blocks B3 to B1, then back to B3, at 10 %, lag 2 days', ramp('blocks B3 to B1, then back to B3, at 10 %', { lag: '2 days' })],
    ['rolling ramp West: from block B1 north-east, at 8.5 %', ramp('from block B1 north-east, at 8.5 %')],
    ['off: rolling ramp Main haul: blocks B1 to B2', { ...ramp('blocks B1 to B2'), ramp: 'Main haul', on: 'no' }],
  ];
  for (const [line, want] of lines) {
    const [got] = read(line);
    assert.deepEqual(cells(got), want, line);
    assert.equal(depsToText([got], CTX), line);
    assert.equal(cantSayDeps([got], CTX), null);
  }
  // Written another way, the same ramp: the grade before the turn, from and to, the words' case and spaces.
  assert.deepEqual(cells(read('Rolling ramp West:  From block b1  TO b3 , at 10.0%')[0]), ramp('blocks B1 to B3, at 10 %'));
  assert.deepEqual(cells(read('rolling ramp West: blocks B3 to B1, at 10 %, then back B2 to B3')[0]), ramp('blocks B3 to B1, then back B2 to B3, at 10 %'));
  assert.deepEqual(cells(read('rolling ramp West: from B1 North East, at 10 %')[0]), ramp('from block B1 north-east, at 10 %'));
  assert.ok(sameDeps([row('rolling ramp', ramp('from B1 to B3,at 10%'))], [row('rolling ramp', ramp('blocks B1 to B3, at 10 %'))]));
  assert.ok(sameDeps([row('rolling ramp', ramp('from B1 north east, at 10 %'))], [row('rolling ramp', ramp('from block B1 north-east, at 10 %'))]));
  assert.ok(!sameDeps([row('rolling ramp', ramp('blocks B1 to B3'))], [row('rolling ramp', ramp('blocks B3 to B1'))]));
  assert.ok(!sameDeps([row('rolling ramp', ramp('blocks B1 to B3'))], [row('rolling ramp', { ...ramp('blocks B1 to B3'), ramp: 'East' })]));
  // What the text has no words for keeps the page read only, so nothing is written away.
  assert.deepEqual(cantSayDeps([row('rolling ramp', { ...ramp('blocks B1 to B3'), within: 'Pit' })], CTX), { row: 0, why: "a rolling ramp doesn't read its within, Pit" });
});

test('what a rolling ramp refuses, and what it waits for while it is typed', () => {
  const err = (line, re) => assert.match(said(line).err ?? JSON.stringify(said(line)), re, line);
  err('rolling ramp : blocks B1 to B3', /give the ramp a name/);
  err('rolling ramp West: blocks B1 to C9', /C9 isn't a block/);
  err('rolling ramp West: Nowhere, blocks B1 to B3', /Nowhere isn't a pit/);
  err('rolling ramp West: North / 1 / B1, blocks B1 to B3', /whole strips, so its place names no block/);
  err('rolling ramp West: from block B1 up, at 10 %', /up isn't a way/);
  err('rolling ramp West: from block B1 east, at 10 %, then back B2 to B1', /say the blocks of its first leg/);
  err('rolling ramp West: blocks B1 to B3, then back B2 to B1, then back B1 to B2', /turns back once/);
  err('rolling ramp West: blocks B1 to B3, at 60 %', /isn't one a truck goes up/);
  err('rolling ramp West: blocks B1 to B3, at 10 %, at 8 %', /one grade/);
  err('rolling ramp West: blocks B1 to B3, sideways', /isn't part of a ramp/);
  err('rolling ramp West: blocks B1 to B3, lag 50 %', /days or h/);
  // Turned back the way it was going: put right with one press.
  err('rolling ramp West: blocks B3 to B1, then back B3 to B2', /goes B3 to B1, so the way back goes the other way/);
  assert.deepEqual(said('rolling ramp West: blocks B3 to B1, then back B3 to B2, at 10 %').fix.lines, ['rolling ramp West: blocks B3 to B1, then back B2 to B3, at 10 %']);

  // Typed a letter at a time, a ramp is never wrong on the way.
  for (const whole of ['rolling ramp West: North / 1-3, blocks B1 to B3, then back B2 to B1, at 10 %, lag 2 days', 'rolling ramp West: from block B1 east, at 8.5 %', 'rolling ramp West: blocks B3 to B1, then back to B3'])
    for (let n = 1; n <= whole.length; n++) {
      const got = said(whole.slice(0, n));
      assert.ok(got.kind !== 'err', `${whole.slice(0, n)}: ${got.err}`);
      if (n === whole.length) assert.equal(got.kind, 'path');
    }
});

test('what may come next in a rolling ramp, its colours, and one placed by its two ends', () => {
  const next = (line, asked = false) => depChoicesAt(line, '', CTX, asked).items.map((c) => c.v);
  assert.ok(next('roll').includes('rolling ramp '));
  assert.ok(next('rolling ramp ').includes('West: '));
  assert.deepEqual(next('rolling ramp West: '), ['blocks ', 'from block ', 'North', 'South']);
  assert.deepEqual(next('rolling ramp West: North '), ['/ ', ', blocks ']);
  assert.deepEqual(next('rolling ramp West: North / '), SHOWN.get('Strip'));
  assert.deepEqual(next('rolling ramp West: North, blocks '), ['B1', 'B2', 'B3']);
  assert.deepEqual(next('rolling ramp West: blocks B1 '), ['to ']);
  assert.deepEqual(next('rolling ramp West: blocks B1 to '), ['B1', 'B2', 'B3']);
  assert.deepEqual(next('rolling ramp West: blocks B1 to B3, '), ['at 10 %', 'then back ', 'lag ']);
  assert.deepEqual(next('rolling ramp West: blocks B1 to B3, then back '), ['B1', 'B2', 'B3']);
  assert.ok(next('rolling ramp West: from block B1 ').includes('east, at 10 %'));

  const line = 'rolling ramp West: North, blocks B1 to B3, at 10 %';
  const got = depTokens(line, CTX.slash).map((t) => [line.slice(t.from, t.to).trim(), t.kind]);
  assert.deepEqual(got.filter(([, k]) => k === 'word').map(([w]) => w), ['rolling ramp West', 'blocks', 'at 10 %']);
  assert.deepEqual(got.filter(([, k]) => k === 'block').map(([w]) => w), ['B1 to B3']);

  assert.ok(depExamples(CTX, false).some((e) => e.lines[0] === 'rolling ramp West: blocks B1 to B3'));
  for (const e of depExamples(CTX, false)) read(e.lines.join('\n'));
  assert.ok(!depExamples(CTX, true).some((e) => /rolling ramp/.test(e.lines[0])));

  const at = (p, s, b, seam) => [p, s, b, seam];
  assert.equal(pickedRamp(at('North', '1', 'B1', 'VL'), at('North', '3', 'B3', 'Seam 1'), CTX, []), 'rolling ramp Ramp 1: North, blocks B1 to B3');
  read(pickedRamp(at('North', '1', 'B1', 'VL'), at('North', '3', 'B3', 'Seam 1'), CTX, []));
  assert.equal(pickedRamp(at('North', '1', 'B3', 'VL'), at('North', '1', 'B1', 'VL'), CTX, [row('rolling ramp', { ramp: 'ramp 1' })]), 'rolling ramp Ramp 2: North, blocks B3 to B1');
  assert.equal(pickedRamp(at('North', '1', 'B1', 'VL'), at('North', '3', 'B1', 'Seam 1'), CTX, []), null);
  assert.equal(pickedRamp(at('North', '1', 'B1', 'VL'), at('South', 'S10', 'B3', 'VL'), CTX, []), null);
});

// ---- Every dependencies table in the engine's tests ---------------------------------------------------------------------

/** A CSV's rows, quoted cells whole. */
const csv = (text) => text.trim().split('\n').map((l) => [...l.matchAll(/(?:^|,)(?:"((?:[^"]|"")*)"|([^,]*))/g)].map((m) => (m[1] ?? m[2] ?? '').replace(/""/g, '"')));

test("every dependencies table in the engine's tests reads to text and back to the same rows", () => {
  const dir = new URL('../../crates/zd-commands/tests/', import.meta.url);
  const tables = readdirSync(dir)
    .filter((f) => f.endsWith('.rs'))
    .flatMap((f) => [...readFileSync(new URL(f, dir), 'utf8').matchAll(/"(rule(?:,[a-z]+)*\\n(?:[^"\\]|\\.)*)"/g)].map((m) => [f, m[1].replace(/\\\r?\n\s*/g, '').replace(/\\n/g, '\n').replace(/\\"/g, '"')]));
  assert.ok(tables.length >= 14, `${tables.length} tables found`);
  // Each table's own words are not to hand, so none is refused for a word it hasn't.
  const { nodes, shown, ...rest } = CTX;
  const usual = { ...rest, groupings: [...CTX.groupings, 'Area', 'Shot', 'Horizon'], processes: ['Waste dig', 'Coal dig', ...CTX.processes] };
  // The blocks and pits a ramp names are the made-up mines' own, so any is let by.
  let rows = 0, ramps = 0;
  for (const [file, text] of tables) {
    // Blocks are kept level by one of the table's own levels, so there it's the lowest.
    const by = text.match(/\nblocks level,\d+ (\w+)/)?.[1], low = by && by[0].toUpperCase() + by.slice(1);
    const own = (l) => (low && l === 'Seam' ? low : l), ctx = { ...usual, levels: usual.levels.map(own), slash: usual.slash.map(own) };
    const [columns, ...cellsOf] = csv(text);
    const { rows: all } = readDepRows({ columns: [...columns, 'none'].map((name) => ({ name })), rows: cellsOf }, '');
    const sets = columns.includes('set') ? [...new Set(cellsOf.map((r) => r[columns.indexOf('set')]))].filter(Boolean) : [];
    for (const page of [all, ...sets.map((s) => readDepRows({ columns: columns.map((name) => ({ name })), rows: cellsOf }, s).rows)]) {
      const said = depsToText(page, ctx), back = textToDeps(said, ctx);
      assert.equal(back.errors + back.parts, 0, `${file}\n${said}\n${JSON.stringify(back.lines)}`);
      assert.ok(sameDeps(back.rows, page), `${file}\n${said}`);
      assert.equal(cantSayDeps(page, ctx), null);
      rows += page.length;
      ramps += page.filter((r) => r.rule === 'rolling ramp').length;
    }
  }
  assert.ok(rows >= 30, `${rows} rows`);
  assert.ok(ramps > 0, 'a set with a ramp in it was read');
});

test('the pits a row names', () => {
  const pits = (more) => pitsNamed(row('before', more), 'Pit', CTX);
  assert.deepEqual(pits({ from: 'pit: North; strip: 1', to: 'pit: South; strip: S10' }), ['North', 'South']);
  assert.deepEqual(pits({ from: 'seam: Lower', to: 'pit: *; strip: +1' }), []);
  assert.deepEqual(pits({ from: 'pit: North, South', to: 'pit: same; strip: +1' }), ['North', 'South']);
});
