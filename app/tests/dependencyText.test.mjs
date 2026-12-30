// A page of dependencies as text (decision 0134, DP3): the Dependencies table's rows to text and back, the same rows
// either way, for every kind of rule; the plan's own lines; what a line refuses and what it waits for; what may come next;
// two picked places as a line. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { cantSayDeps, DEP_CELLS, depChoicesAt, depExamples, depsOut, depsToText, depTokens, groupAt, pickedLine, pitsNamed, readDepRows, sameDeps, textToDeps } from '../src/panels/dependencyText.ts';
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
  const ctx = { ...rest, groupings: [...CTX.groupings, 'Area'], processes: ['Waste dig', 'Coal dig', ...CTX.processes] };
  let rows = 0, ramps = 0;
  for (const [file, text] of tables) {
    const [columns, ...cellsOf] = csv(text);
    const { rows: all } = readDepRows({ columns: [...columns, 'none'].map((name) => ({ name })), rows: cellsOf }, '');
    const sets = columns.includes('set') ? [...new Set(cellsOf.map((r) => r[columns.indexOf('set')]))].filter(Boolean) : [];
    for (const page of [all, ...sets.map((s) => readDepRows({ columns: columns.map((name) => ({ name })), rows: cellsOf }, s).rows)]) {
      // A rolling ramp has no words yet (0142, RR2): the pad says so and is read only, so the line is never lost.
      const ramp = page.findIndex((r) => r.rule === 'rolling ramp');
      if (ramp >= 0) {
        assert.deepEqual(cantSayDeps(page, ctx), { row: ramp, why: 'a rolling ramp has no words here yet' });
        ramps += 1;
        continue;
      }
      const said = depsToText(page, ctx), back = textToDeps(said, ctx);
      assert.equal(back.errors + back.parts, 0, `${file}\n${said}\n${JSON.stringify(back.lines)}`);
      assert.ok(sameDeps(back.rows, page), `${file}\n${said}`);
      assert.equal(cantSayDeps(page, ctx), null);
      rows += page.length;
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
