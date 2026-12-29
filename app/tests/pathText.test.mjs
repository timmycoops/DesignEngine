// A unit's path as text (decision 0133): the Paths table's rows to text and back, the same rows either way, notes, named
// ranges and blocks by hand with them; set lines; the slash form on the levels below the shared ones; a `where` in plain
// words; mistakes said with what puts them right; what may come next. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { bandsOf, cantSay, choicesAt, cutsOf, examplesFor, groupPlace, higherLine, keeps, linesOut, nameRefused, nodesOf, numberFrom, numbersFor, numbersTyped, pickedToText, pieceAt, pieceMoved, placeFromText, placeToText, readRows, rowsToText, sameRows, spans, stepsFrom, stepsTo, textToRows, tokensOf, whereAt, whereChoices, whereSays } from '../src/panels/pathText.ts';
import { linesOf } from '../src/panels/pathLines.ts';

const SHOWN = new Map([
  ['Strip', ['1', '2', '3', '4', '5']],
  ['Block', ['B01', 'B02', 'B03', 'B04', 'B05', 'B06']],
  ['Horizon', ['OB', 'U', 'M', 'L']],
]);
// Every strip has every block but strip 4, which has no B05.
const BLOCKS = SHOWN.get('Strip').flatMap((s) => SHOWN.get('Block').map((b) => [s, b])).filter(([s, b]) => !(s === '4' && b === 'B05'));
const CTX = {
  levels: ['Pit', 'Strip', 'Block', 'Horizon'],
  slash: ['Strip', 'Block', 'Horizon'],
  top: ['North'],
  shown: SHOWN,
  nodes: nodesOf(BLOCKS),
  ranges: [{ id: 'r1', name: 'Box cut' }, { id: 'r2', name: 'East end' }],
  processes: ['Waste dig', 'Coal'],
  fields: ['ash', 'cv', 'coal_t', 'Scheduled\\Waste\\volume'],
  wordFields: ['seam', 'material'],
  groupings: ['Size'],
  own: ['Size'],
  sorts: [{ name: 'Big first', by: 'Size, coal_t ↓' }],
  firstProcess: 'Waste dig',
};
const row = (line, place, more = {}) => ({ line, process: 'Waste dig', place, order: '', add: '', leave: '', advance: 'yes', group: '', by: '', stay: '', claim: '', pick: '', label: '', deadhead: '', note: '', ...more });
const note = (line, words) => ({ ...row(line, ''), process: '', advance: '', note: words });
const node = (...words) => `${words.join('_')} @ ${['North', ...words].join(' › ')}`;
const back = (rows) => textToRows(rowsToText(rows, CTX), CTX);
const holds = (rows) => {
  const r = back(rows);
  assert.equal(r.errors + r.parts, 0, `${rowsToText(rows, CTX)}\n${JSON.stringify(r.lines.filter((l) => l.err || l.kind === 'part'))}`);
  assert.ok(sameRows(r.rows, rows, CTX), `${rowsToText(rows, CTX)}\n${JSON.stringify(r.rows)}\n${JSON.stringify(rows)}`);
  assert.equal(cantSay(rows, CTX), null);
};
const lineErr = (t) => textToRows(t, CTX).lines.find((l) => l.err)?.err;

test('a place in the slash form and back, trailing everywheres dropped', () => {
  assert.deepEqual(placeToText('strip: 4-1; block: B02-B05', CTX), { text: '4-1 / B02-B05', alone: false });
  assert.deepEqual(placeToText('block: B03; horizon: U, L', CTX), { text: '* / B03 / U, L', alone: false });
  assert.deepEqual(placeToText('', CTX), { text: '*', alone: false });
  assert.equal(placeFromText('4-1 / B02-B05', CTX), 'strip: 4-1; block: B02-B05');
  assert.equal(placeFromText('* / B03 / U, L', CTX), 'block: B03; horizon: U, L');
  assert.equal(placeFromText('*', CTX), '');
});

test('a where in plain words, kept as the table keeps it and written back the same', () => {
  const both = (text, place) => {
    assert.equal(placeFromText(text, CTX), place, text);
    assert.equal(placeToText(place, CTX).text, text);
  };
  both('2 where ash under 12', 'strip: 2; ash: <12');
  both('* where coal_t over 20,000 and ash at most 9.5', 'coal_t: >20000; ash: <=9.5');
  both('* where cv between 5,000 and 6,000 and ash under 12', 'cv: 5000-6000; ash: <12');
  both('* where seam is U, L and ash under 12', 'seam: U, L; ash: <12');
  both('* where material is not waste', 'material: !waste');
  both('* where ash is 12', 'ash: 12');
  both('1-3 where Scheduled\\Waste\\volume over 200,000', 'strip: 1-3; Scheduled\\Waste\\volume: >200000');
  both('range: Box cut where ash under 12', 'range: r1; ash: <12');
  for (const t of ['* where coal_t > 20000', '* where coal_t above 20k', 'where coal_t more than 0.02m', '* where coal_t over 20,000']) assert.equal(placeFromText(t, CTX), 'coal_t: >20000', t);
  assert.equal(placeFromText('2 where ash < 12, CV >= 6000', CTX), 'strip: 2; ash: <12; cv: >=6000');
  assert.equal(placeFromText('* where seam is U and L', CTX), 'seam: U, L');
  assert.equal(numberFrom('1.5m'), 1_500_000);
  assert.equal(numberFrom('20,00'), null);
  assert.match(lineErr('* where ash over 5 and ash under 9'), /ash is named twice: say it once, like ash between 5 and 9/);
});

test('what the slash form cannot say is written with its keys, a range by its name', () => {
  for (const [place, text] of [
    ['range: r1; strip: 1', 'range: Box cut; strip: 1'],
    ['range: r1, r2', 'range: Box cut, East end'],
    ['pit: North; strip: 1', 'pit: North; strip: 1'],
    ['strip: 2; ash: <5, >9', 'strip: 2; ash: <5, >9'],
    ['strip: 2; Size: Big', 'strip: 2; Size: Big'],
  ]) {
    assert.equal(placeToText(place, CTX).text, text);
    holds([row(1, place), row(2, 'strip: 5')]);
  }
  assert.match(lineErr('range: Pit floor'), /Pit floor isn't a named range: Box cut, East end/);
  assert.match(lineErr('colour: red'), /colour isn't a level, a field or range of the table/);
  assert.match(lineErr('strip: 1; strip: 2'), /Strip is named twice/);
  assert.match(lineErr('range: Box cut; strip: 9'), /9 isn't a strip of the table: 1, 2, 3, 4, 5/);
  // A strip named as a set word is, so it's written with its level.
  const odd = { ...CTX, shown: new Map([...SHOWN, ['Strip', ['Order 1', 'N/A', '-1']]]), nodes: undefined };
  for (const w of ['Order 1', 'N/A', '-1']) {
    assert.equal(placeToText(`strip: ${w}`, odd).text, `strip: ${w}`);
    assert.equal(textToRows(`strip: ${w}`, odd).rows[0].place, `strip: ${w}`);
  }
});

test('rows to text and back give the same rows', () => {
  const rows = [
    row(1, 'strip: 1-2; block: B01-B04'),
    row(2, 'strip: 3; block: B04-B01', { advance: 'no', order: 'Block' }),
    row(2, 'strip: 4; block: B04-B01', { advance: 'no', order: 'Block' }),
    row(3, 'horizon: U, L', { process: 'Coal', add: node('5', 'B06'), leave: node('4', 'B02') }),
    row(4, 'range: r1', { process: 'Coal' }),
    row(4, 'strip: 5', { process: 'Coal' }),
  ];
  assert.equal(
    rowsToText(rows, CTX),
    ['process Waste dig', '1-2 / B01-B04', 'advance off', 'order Block', '3 / B04-B01; 4 / B04-B01', 'process Coal', 'advance on', 'order as table', '* / * / U, L', '  + 5 / B06', '  - 4 / B02', 'range: Box cut', '& 5'].join('\n'),
  );
  holds(rows);
});

test("the plan's own path reads, and comes back as it was typed", () => {
  const text = ['process Waste dig', '# Open the box cut before anything else', 'label Box cut', '1-2', 'order Big first', 'group Strip, stay, claim', 'label none', '3-5 / * / U where Scheduled\\Waste\\volume over 200,000', '  - 5 / B03', 'order as table', 'group none', '*'].join('\n');
  const { rows, errors, parts } = textToRows(text, CTX);
  assert.equal(errors + parts, 0);
  assert.deepEqual(rows, [
    row(1, 'strip: 1-2', { label: 'Box cut', note: 'Open the box cut before anything else' }),
    row(2, 'strip: 3-5; horizon: U; Scheduled\\Waste\\volume: >200000', { order: 'Big first', group: 'Strip', stay: 'yes', claim: 'yes', leave: node('5', 'B03') }),
    row(3, ''),
  ]);
  assert.equal(rowsToText(rows, CTX), text);
});

test('notes are kept with the line under them, one after the last line on a row of its own', () => {
  const text = 'process Waste dig\n# Box cut first\n\n# ask the surveyor  #4\n1\n2\n# then the ramp';
  const { rows, lines } = textToRows(text, CTX);
  assert.deepEqual(rows, [row(1, 'strip: 1', { note: 'Box cut first\n\nask the surveyor  #4' }), row(2, 'strip: 2'), note(3, 'then the ramp')]);
  assert.deepEqual(lines.map((l) => l.kind), ['set', 'note', 'blank', 'note', 'path', 'path', 'note']);
  assert.equal(rowsToText(rows, CTX), text);
  holds(rows);
  // A note on another row of a line keeps its row.
  holds([row(1, 'strip: 1'), row(1, 'strip: 3', { note: 'with it' }), row(2, '')]);
  // Its own case counts: a note changed only in that is a change.
  assert.ok(!sameRows([note(1, 'Ramp')], [note(1, 'ramp')], CTX));
});

test("a unit's rows as the Paths table has them: numbered 1 up, a note's row put with the line under it", () => {
  const names = ['unit', 'line', 'process', 'place', 'order', 'add', 'leave out', 'advance', 'note', 'who asked', 'group', 'stay'];
  const t = {
    columns: names.map((name) => ({ name })),
    rows: [
      ['EX1', '2.5', 'Coal', 'strip: 2', '', '', '', '', '', 'Kim', '', ''],
      ['EX2', '1', 'Coal', '', '', '', '', '', '', '', '', ''],
      ['EX1', '1', 'Waste dig', 'strip: 1', '', '', '', 'no', 'west', '', 'strip', 'yes'],
      ['EX1', '1', 'Waste dig', 'strip: 3', '', '', '', 'no', '', '', '', ''],
      ['EX1', '2', '', '', '', '', '', '', 'then coal', '', '', ''],
      ['EX1', '9', '', '', '', '', '', '', 'the end', '', '', ''],
    ],
  };
  const lines = linesOf(t.rows.map((r, i) => ({ row: i, line: r[1], unit: r[0] })).filter((r) => r.unit === 'EX1'));
  const { rows, at } = readRows(t, lines);
  assert.deepEqual(at, [[2, 3], [0]]);
  assert.deepEqual(rows.map((r) => [r.line, r.place, r.note, r.group, r.stay]), [[1, 'strip: 1', 'west', 'strip', 'yes'], [1, 'strip: 3', '', 'strip', 'yes'], [2, 'strip: 2', 'then coal', '', ''], [3, '', 'the end', '', '']]);
  holds(rows);
  // Written back, a column the text doesn't know goes with its row while that row says what it did.
  const extra = [{}, {}, { 'who asked': 'Kim' }, {}];
  const typed = textToRows(`${rowsToText(rows, CTX)}\n`.replace('1; 3', '5'), CTX);
  const out = linesOut(typed.rows, { rows, extra }, CTX);
  assert.deepEqual(out.map((o) => o['who asked']), [undefined, 'Kim', undefined]);
  assert.deepEqual(out[0], { line: '1', process: 'Waste dig', place: 'strip: 5', advance: 'no', group: 'Strip', stay: 'yes', note: 'west' });
  assert.deepEqual(out[2], { line: '3', note: 'the end' });
});

test('blocks by hand are lists and spans, read back to the same blocks', () => {
  const leave = ['B01', 'B02', 'B03', 'B05'].map((b) => node('5', b)).concat(['B04', 'B06'].map((b) => node('4', b)));
  const rows = [row(1, '', { leave: leave.join(', '), add: '2 › B03 › U' })];
  assert.deepEqual(rowsToText(rows, CTX).split('\n').slice(2), ['  + 2 / B03 / U', '  - 5 / B01-B03, B05', '  - 4 / B04, B06']);
  holds(rows);
  const read = (t) => textToRows(`*\n${t}`, CTX);
  assert.deepEqual(read('- 4 / B04-B06').rows[0].leave.split(', '), [node('4', 'B04'), node('4', 'B06')], 'strip 4 has no B05');
  assert.equal(read('- 4 / B04-B06').lines[1].says, '2 left off by hand');
  assert.deepEqual(read('+ 1, 2 / b01; 3').rows[0].add.split(', '), [node('1', 'B01'), node('2', 'B01'), node('3')]);
  assert.match(read('- 4 / B05').lines[1].err, /the table has no 4 \/ B05/);
  assert.equal(read('-').lines[1].says, 'the blocks, like 1 / B01');
  assert.match(lineErr('- 4 / B03'), /puts a block on or off the path line above it: there's none/);
  // One the table hasn't now is kept by its key.
  const gone = [row(1, '', { leave: `${node('9', 'B01')}, S1/B1/L` })];
  assert.deepEqual(rowsToText(gone, CTX).split('\n').slice(2), [`  - ${node('9', 'B01')}`, '  - › S1/B1/L']);
  holds(gone);
  // On a line of rows worked together, each keeps its own.
  holds([row(1, 'strip: 1', { leave: node('1', 'B02') }), row(1, 'strip: 3', { add: node('2', 'B02') })]);
});

test('set lines govern the lines below them; what is set under the last line says it holds for nothing yet', () => {
  const { rows, lines } = textToRows('process Coal\n\n1 / *\nadvance off\n2 / *\ngroup strip', CTX);
  assert.deepEqual(rows.map((r) => [r.line, r.process, r.place, r.advance]), [[1, 'Coal', 'strip: 1', 'yes'], [2, 'Coal', 'strip: 2', 'no']]);
  assert.equal(lines[5].says, 'in groups by strip: kept once a line is under it');
});

test('groups, stays, picks and labels govern the lines below and come back as written', () => {
  const text = ['group Strip, stay 48h, claim', 'groups by coal_t ↓', 'order Block, ash ↑', 'pick lowest cv', 'label Box cut', '1-2', 'group Strip, stay 2 days', 'groups by ash / coal_t ↑', '3', 'group none', 'pick first', 'label 7', 'order as table', '*'].join('\n');
  const { rows, lines, errors } = textToRows(text, CTX);
  assert.equal(errors, 0, JSON.stringify(lines.filter((l) => l.err)));
  assert.deepEqual(rows[0], row(1, 'strip: 1-2', { order: 'Block, ash ↑', group: 'Strip', by: 'coal_t ↓', stay: '48 h', claim: 'yes', pick: 'lowest cv', label: 'Box cut' }));
  assert.deepEqual(rows[1], row(2, 'strip: 3', { order: 'Block, ash ↑', group: 'Strip', by: 'ash / coal_t ↑', stay: '2 days', pick: 'lowest cv', label: 'Box cut' }));
  assert.deepEqual(rows[2], row(3, '', { label: '7' }));
  holds(rows);
  // Read back from the table whichever way it was typed there.
  const typed = [{ ...rows[0], stay: '48', claim: 'Y', by: 'coal_t ↓', pick: 'Lowest cv', order: 'block,ash ↑' }];
  assert.match(rowsToText(typed, CTX), /^group Strip, stay 48h, claim\ngroups by coal_t ↓\n/m);
});

test('a group line starts its groups as written, and what it needs is said', () => {
  const { rows } = textToRows('group Strip\ngroups by coal_t ↑\n1\ngroup Block\n2', CTX);
  assert.equal(rows[0].by, 'coal_t ↑');
  assert.equal(rows[1].by, '', 'another group, its groups as written');
  assert.match(lineErr('group panel'), /panel isn't a level, a grouping or a field: Strip, Block, Horizon, Size, or none/);
  assert.match(lineErr('group strip, claim'), /claim goes with stay/);
  assert.match(lineErr('group strip, stay forever'), /"stay forever": after the group, stay, stay 48h or claim/);
  assert.match(lineErr('groups by coal_t'), /groups by needs a group line above it/);
  assert.match(lineErr('group strip\ngroups by grade ↑'), /grade isn't a number field/);
  assert.match(lineErr('pick closest'), /pick first, nearest, lowest and a field/);
  assert.equal(textToRows('group size, stay\n1', CTX).rows[0].group, 'Size');
  const several = textToRows('group size/HORIZON, stay, claim\n1', CTX);
  assert.equal(several.rows[0].group, 'Size / Horizon');
  assert.equal(several.lines[0].says, "stays in each size / horizon until it's mined out, others kept out");
  assert.match(rowsToText(several.rows, CTX), /^group Size \/ Horizon, stay, claim\n1$/m);
  assert.equal(textToRows('group t/h / strip\n1', { ...CTX, fields: ['t/h'] }).rows[0].group, 't/h / Strip', 'a name with a stroke in it');
  assert.match(lineErr('group strip / panel'), /^panel isn't a level/);
  assert.match(lineErr('group strip / Strip'), /strip is there twice/);
  assert.equal(textToRows('group strip /\n1', CTX).lines[0].kind, 'part');
});

test("an order names a sort of the planner's own, a grouping, or a field over another", () => {
  const order = (t) => {
    const r = textToRows(`order ${t}\n*`, CTX);
    return r.errors ? r.lines[0].err : [r.rows[0].order, r.lines[0].says];
  };
  assert.deepEqual(order('big FIRST'), ['Big first', 'Size, then coal_t ↓']);
  assert.deepEqual(order('Big first down'), ['Big first ↓', 'the other way round from Size, then coal_t ↓']);
  assert.deepEqual(order('size, strip ↓'), ['Size, Strip ↓', 'in order of Size, then Strip ↓']);
  assert.deepEqual(order('ash / coal_t'), ['ash / coal_t ↑', 'in order of ash / coal_t ↑']);
  assert.match(order('Small first'), /isn't a sort of yours, a level or a field: Big first/);
});

test('mistakes are said on their line and write nothing for it', () => {
  const { rows, lines, errors } = textToRows('process Drill\n1 / B09\n1 / B02 / U / X\norder depth ↑\n7 / *\n1 where depth < 3\n+ 4 / B03\nmove 4h', CTX);
  assert.equal(errors, 8);
  assert.match(lines[0].err, /"Drill" isn't a process: Waste dig, Coal/);
  assert.match(lines[1].err, /B09 isn't a block of the table: B01, B02/);
  assert.match(lines[2].err, /4 levels written; the table has 3/);
  assert.match(lines[3].err, /depth isn't a sort of yours, a level or a field/);
  assert.match(lines[4].err, /7 isn't a strip/);
  assert.match(lines[5].err, /depth isn't a field of the table/);
  assert.match(lines[6].err, /there's none/);
  assert.match(lines[7].err, /move 4h isn't a strip/);
  assert.equal(rows.length, 0);
});

test('a mistake the pad can put right carries the lines that do, the rest of the line kept', () => {
  const fixed = (t) => {
    const l = textToRows(t, CTX).lines[0];
    assert.equal(l.kind, 'err', t);
    assert.equal(textToRows(l.fix.lines.join('\n'), CTX).errors, 0, l.fix.lines.join(' | '));
    return l.fix.lines;
  };
  assert.deepEqual(fixed('claim 2 / B03 / u'), ['group strip, stay, claim', '2 / B03 / u']);
  assert.deepEqual(fixed('stay 2'), ['group strip, stay', '2']);
  assert.deepEqual(fixed('2 / 3-5; 5 / B01'), ['2 / B03-B05; 5 / B01']);
  assert.deepEqual(fixed('2 / b3'), ['2 / B03']);
  assert.deepEqual(fixed('2 / 3 where ash under 12'), ['2 / B03 where ash under 12']);
  // Seams have no numbers to count between, so a span of them would take nothing.
  assert.match(textToRows('2 / * / U-L', CTX).lines[0].err, /U-L has no numbers to count between: list each horizon/);
  assert.deepEqual(fixed('2 / * / U-L'), ['2 / * / U, M, L']);
  assert.deepEqual(fixed('2 / * / L-U'), ['2 / * / L, M, U']);
});

test('a line half typed says what comes next, is no mistake, and is not written', () => {
  const next = (t) => {
    const r = textToRows(`1\n${t}`, CTX);
    assert.equal(r.errors, 0, `${t}: ${JSON.stringify(r.lines[1])}`);
    assert.equal(r.parts, 1, t);
    assert.equal(r.rows.length, 1, t);
    return r.lines[1].says;
  };
  assert.equal(next('2 where '), 'pick a field');
  assert.equal(next('2 where co'), 'pick a field');
  assert.equal(next('2 where ash'), 'over, under or between');
  assert.equal(next('2 where ash ov'), 'over, under or between');
  assert.equal(next('2 where ash over'), 'a number');
  assert.equal(next('2 where ash between'), 'the lower number');
  assert.equal(next('2 where ash between 5 and'), 'and, then the higher number');
  assert.equal(next('2 where ash under 12 and'), 'another field');
  assert.equal(next('2 where seam is U and'), 'another field');
  assert.equal(next('2 where seam is'), 'pick a word');
  assert.equal(next('2 / B'), 'a block, B01, B02, B03, B04, B05, B06');
  assert.equal(next('process Wa'), 'a process: Waste dig, Coal');
  assert.equal(next('range: Bo'), 'a named range');
  assert.equal(next('gro'), 'group');
  assert.equal(next('group'), 'a group of yours, or a level like strip, or several: strip / horizon');
});

test("rows the text can't say are found, never written over", () => {
  assert.deepEqual(cantSay([row(1, ''), row(2, 'strip: 1'), row(2, 'strip: 2', { process: 'Coal' })], CTX), { line: 2, why: 'its rows have a different process each' });
  assert.deepEqual(cantSay([row(1, 'strip: 1', { order: 'Block' }), row(1, 'strip: 2')], CTX), { line: 1, why: 'its rows have a different order each' });
});

test('thousands of paths, made up from a seed, read to text and back to the same rows', () => {
  let seed = 133;
  const rnd = (n) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
  const one = (xs) => xs[rnd(xs.length)];
  const some = (xs, n) => [...new Set(Array.from({ length: 1 + rnd(n) }, () => one(xs)))];
  const list = (level) => one([() => some(SHOWN.get(level), 3).join(', '), () => (level === 'Horizon' ? one(SHOWN.get(level)) : `${one(SHOWN.get(level))}-${one(SHOWN.get(level))}`), () => `!${one(SHOWN.get(level))}`])();
  const place = () => {
    const parts = [];
    if (rnd(8) === 0) parts.push(`range: ${some(['r1', 'r2'], 2).join(', ')}`);
    for (const l of rnd(12) ? ['Strip', 'Block', 'Horizon'] : ['Pit', 'Strip']) if (rnd(2)) parts.push(`${l.toLowerCase()}: ${l === 'Pit' ? 'North' : list(l)}`);
    if (rnd(3) === 0) parts.push(`${one(['ash', 'cv', 'coal_t'])}: ${one(['<12', '>=20000.5', '5-9', '3', '<5, >9', '!4'])}`);
    if (rnd(5) === 0) parts.push(`seam: ${one(['U', 'U, L', '!M', '!U, !L', 'U, !L', 'sand and clay'])}`);
    return parts.join('; ');
  };
  const nodes = () => (rnd(4) ? '' : Array.from({ length: 1 + rnd(12) }, () => one(BLOCKS)).map(([s, b]) => (rnd(9) ? node(s, b) : rnd(2) ? node(s) : node('8', b))).join(', '));
  let tried = 0;
  for (let k = 0; k < 4000; k++) {
    const rows = [];
    const lines = 1 + rnd(5);
    for (let l = 1; l <= lines; l++) {
      const group = one(['', '', 'Strip', 'Size', 'ash', 'Strip / Horizon', 'Size / Block']);
      const stay = group ? one(['', 'yes', '48 h', '2 days']) : '';
      const whole = { process: one(CTX.processes), order: one(['', '', 'Block', 'Big first ↓', 'Size, ash ↑']), advance: one(['yes', 'yes', 'no']), group, by: group && rnd(3) === 0 ? one(['coal_t ↓', 'ash / cv ↑']) : '', stay, claim: stay && rnd(2) ? 'yes' : '', pick: one(['', '', 'nearest', 'lowest ash']), label: one(['', '', 'Box cut', '12']) };
      for (let r = 0; r <= (rnd(4) ? 0 : 1 + rnd(2)); r++) rows.push({ ...row(l, place()), ...whole, add: nodes(), leave: nodes(), note: rnd(6) ? '' : one(['Ask Kim', 'first\nsecond', 'a\n\nb']) });
    }
    if (rnd(5) === 0) rows.push(note(lines + 1, 'the end'));
    holds(rows);
    // And its text, read and written once more, is the text it was.
    const text = rowsToText(rows, CTX);
    assert.equal(rowsToText(textToRows(text, CTX).rows, CTX), text);
    tried += rows.length;
  }
  assert.ok(tried > 10_000, `${tried} rows`);
});

test("a unit whose class has lines keeps its line numbers, so the two dig in the order they did", () => {
  const was = [row(1, 'strip: 1'), row(2, 'strip: 2'), row(3, 'strip: 3')], had = [1, 5, 10];
  const lines = (...strips) => strips.map((s, i) => row(i + 1, `strip: ${s}`));
  const now = (...strips) => numbersFor(lines(...strips), was, had, CTX);
  assert.deepEqual(now(1, 2, 3), [1, 5, 10]);
  assert.deepEqual(now(1, 4, 3), [1, 5, 10], 'one changed keeps its number');
  assert.deepEqual(now(1, 3), [1, 10], 'one taken out');
  assert.deepEqual(now(1, 2, 4, 3), [1, 5, 7.5, 10], 'one put in goes between');
  assert.deepEqual(now(1, 2, 3, 4, 5), [1, 5, 10, 11, 12], 'after the last');
  assert.deepEqual(now(4, 1, 2, 3), [0.5, 1, 5, 10], 'before the first');
  assert.deepEqual(now(4, 5, 4, 5), [1, 2, 3, 4], 'nothing as it was, and more of it');
  // Never on a number of the class's.
  const by = (taken, ...strips) => numbersFor(lines(...strips), was, had, CTX, new Set(taken));
  assert.deepEqual(by([11, 12], 1, 2, 3, 4, 5), [1, 5, 10, 13, 14]);
  assert.deepEqual(by([7.5], 1, 2, 4, 3), [1, 5, 8.75, 10]);
  assert.deepEqual(numbersFor(lines(1, 2), [], [], CTX, new Set([1])), [2, 3]);
  // Whatever is done, the numbers go up, as the text reads.
  for (const t of [[3, 2, 1], [2, 1, 3], [4, 1, 5, 3], [3], [1, 1, 1, 1]]) assert.ok(now(...t).every((n, i, all) => !i || n > all[i - 1]), `${t}: ${now(...t)}`);
  assert.deepEqual(linesOut([...lines(1, 2, 4, 3), note(5, 'end')], { rows: was, extra: [] }, CTX, now(1, 2, 4, 3)).map((l) => l.line), ['1', '5', '7.5', '10', '11']);
});

test('a line moves with its notes and the blocks put on and left off it, and copies with them', () => {
  const text = 'process Waste dig\n1\n# with it\n2 / B01-B04\n- 2 / B02\n3';
  const { lines } = textToRows(text, CTX);
  const moved = (row, by) => {
    const m = pieceMoved(text, lines, row, by);
    if (!m) return null;
    const all = text.split('\n');
    all.splice(m.from, m.to - m.from + 1, ...m.put);
    return [all.slice(1).join(' | '), m.row];
  };
  assert.deepEqual(moved(3, -1), ['# with it | 2 / B01-B04 | - 2 / B02 | 1 | 3', 2]);
  assert.deepEqual(moved(4, 1), ['1 | 3 | # with it | 2 / B01-B04 | - 2 / B02', 5]);
  assert.deepEqual(moved(1, 1), ['# with it | 2 / B01-B04 | - 2 / B02 | 1 | 3', 4]);
  assert.equal(moved(5, 1), null);
  assert.equal(moved(0, -1), null);
  assert.deepEqual(pieceAt(text, lines, 3), { to: 4, put: ['2 / B01-B04', '- 2 / B02'] });
  assert.deepEqual(pieceAt(text, lines, 0), { to: 0, put: ['process Waste dig'] });
});

test('picked blocks as a line, runs made spans', () => {
  assert.equal(spans(['B02', 'B03', 'B04', 'B06']), 'B02-B04, B06');
  assert.equal(spans(['B05', 'B04', 'B03']), 'B05-B03');
  assert.equal(spans(['B01', 'B02']), 'B01, B02');
  assert.equal(pickedToText([['3', 'B01'], ['3', 'B02'], ['3', 'B03'], ['4', 'B03']]), '3 / B01-B03; 4 / B03');
  assert.equal(pickedToText([['2'], ['3'], ['4']]), '2-4');
});

test('where the cursor is in a where, and what may come next with the tasks each keeps', () => {
  const at = (t) => whereAt(t, CTX);
  assert.equal(at('2 / B03'), null);
  assert.equal(at('# 2 where '), null);
  assert.deepEqual(at('2 / B03 where '), { stage: 'field', place: 'strip: 2; block: B03', typed: '' });
  assert.deepEqual(at('2 where ash '), { stage: 'op', place: 'strip: 2', field: 'ash', words: false, typed: '' });
  assert.deepEqual(at('2 where ash over 1'), { stage: 'number', place: 'strip: 2', field: 'ash', words: false, op: 'over', typed: '1' });
  assert.deepEqual(at('2 where ash under 12 and coal_t over '), { stage: 'number', place: 'strip: 2; ash: <12', field: 'coal_t', words: false, op: 'over', typed: '' });
  assert.equal(at('2 where ash between 5 ').stage, 'to');
  assert.deepEqual(at('2 where ash between 5 and '), { stage: 'number', place: 'strip: 2', field: 'ash', words: false, op: 'between', low: 5, typed: '' });
  assert.deepEqual(at('2 where seam is U, '), { stage: 'words', place: 'strip: 2', field: 'seam', words: true, op: 'is', typed: '' });
  assert.equal(at('2 where ash under 12 ').stage, 'next');
  assert.deepEqual(at('2 where ash under 12 and co'), { stage: 'field', place: 'strip: 2; ash: <12', typed: 'co' });

  // Tasks of 1 to 100: a tenth, a quarter, a half and so on are round numbers, each with what it keeps.
  const values = Array.from({ length: 100 }, (_, k) => k + 1);
  const data = { tasks: 120, values, fields: [{ name: 'coal_t', unit: 't', range: [1, 100], words: [] }, { name: 'seam', unit: '', range: null, words: [['U', 80], ['L', 40]] }] };
  assert.deepEqual(cutsOf(values), [11, 26, 51, 76, 91]);
  assert.equal(keeps(values, 'over', 51), 49);
  assert.equal(keeps(values, 'between', 20, 11), 10);
  // Only the fields these tasks differ in are offered.
  assert.deepEqual(whereChoices(at('* where '), data, CTX), [{ v: 'coal_t ', d: '1 to 100 t' }, { v: 'seam ', d: 'U, L' }]);
  assert.deepEqual(whereChoices(at('* where coal_t '), data, CTX).map((c) => c.v), ['over ', 'under ', 'between ']);
  assert.deepEqual(whereChoices(at('* where coal_t over '), data, CTX)[2], { v: '51', d: 'keeps 49 of 120 tasks' });
  assert.deepEqual(whereChoices(at('* where coal_t between '), data, CTX)[0], { v: '11 ', d: '10 tasks are under it' });
  assert.deepEqual(whereChoices(at('* where seam is '), data, CTX)[0], { v: 'U', d: 'keeps 80 of 120 tasks' });
  assert.deepEqual(whereChoices(at('* where seam is not '), data, CTX)[0], { v: 'U', d: 'keeps 40 of 120 tasks' });
  assert.equal(whereSays(at('* where coal_t over 90'), data), 'coal_t over 90 keeps 10 of 120 tasks');
});

test('what may come next on a place and on a set line', () => {
  const at = (line, asked = false) => choicesAt(line, CTX, asked).items.map((c) => c.v);
  assert.deepEqual(at('2 / B0').slice(0, 2), ['B01', 'B02']);
  assert.deepEqual(at('2 / B03'), [], 'a word typed in full wants nothing more');
  assert.deepEqual(at('2 '), ['/ ', 'where ']);
  assert.deepEqual(at('2', true), [' / ', ' where ']);
  assert.deepEqual(at('- 4 / B03 '), ['/ '], 'a block by hand has no where');
  assert.ok(at('', true).includes('range: ') && at('', true).includes('group ') && at('', true)[0] === '*');
  assert.deepEqual(at('gro'), ['group ', 'groups by ']);
  assert.deepEqual(at('range: e'), ['Box cut', 'East end'].filter((r) => r.toLowerCase().includes('e')));
  assert.deepEqual(at('group strip, '), ['stay', 'stay 48h', 'claim']);
  assert.deepEqual(at('group strip '), ['/ ', ', stay', ', stay, claim']);
  assert.deepEqual(at('group strip / ho'), ['Horizon', 'New group…']);
  assert.ok(!at('group strip / ').includes('Strip') && !at('group strip / ').includes('none') && at('group strip / ')[0] === 'Size');
  assert.equal(at('order ')[0], 'Big first');
  assert.deepEqual(choicesAt('order Block, big', CTX, false), { from: 13, items: [{ v: 'Big first', d: 'your sort: Size, coal_t ↓' }, { v: 'New sort…', d: 'what comes first, by a name of yours', make: 'sort' }] });
  const all = at('order ');
  assert.equal(all[all.indexOf('New sort…') + 1], 'ash ↓', 'after your sorts, the groups and the levels, before the fields');
  assert.deepEqual(at('order thick first'), ['New sort…'], 'a name that is nothing yet can be made');
  assert.deepEqual(at('group thick'), ['New group…']);
  assert.deepEqual(at('group Size'), [], 'one that is wants nothing more');
  assert.deepEqual(at('order Big first'), []);
  assert.deepEqual(at('# 2'), []);
});

test('a sort is steps and back, and a name a line would read as something else is refused', () => {
  const by = 'Size, Scheduled\\Waste\\volume / coal_t ↓, Strip ↓, ash ↑';
  const steps = stepsFrom(by, CTX);
  assert.deepEqual(steps[1], { by: 'Scheduled\\Waste\\volume', per: 'coal_t', down: true });
  assert.deepEqual(stepsTo(steps, CTX), { by, why: null });
  assert.match(stepsTo([{ by: 'Big first', per: '', down: false }], CTX).why, /isn't a sort of yours, a level or a field/, 'a sort goes by no other sort');
  assert.deepEqual(stepsTo([{ by: '', per: '', down: true }], CTX), { by: '', why: null });
  for (const n of ['', 'a, b', 'a: b', 'a;b', 'strip / block', 'big down', 'Big ↑', 'none', 'As written', '12', 'ash', 'Size', 'seam', 'big FIRST']) assert.ok(nameRefused(n, null, CTX), n);
  for (const n of ['Thick first', 'North/South', 'Big 1']) assert.equal(nameRefused(n, null, CTX), null, n);
  assert.equal(nameRefused('BIG first', 'Big first', CTX), null, 'its own name, written another way');
});

test('a field cut into bands gives each task the one it falls in, and a group reads as a line does', () => {
  const bands = bandsOf('coal_t', [300_000, 150_000], true);
  assert.deepEqual(bands.map((b) => b.group), ['300k and over', '150k to 300k', 'Under 150k']);
  assert.deepEqual(bandsOf('coal_t', [150_000, 300_000], false).map((b) => b.group), ['Under 150k', '150k to 300k', '300k and over']);
  // Read top down, the first that keeps a value has it: each edge in the band it starts.
  const first = (list, x) => list.find(({ text }) => { const w = text.match(/(at least|under) ([\d,]+)$/); return w[1] === 'under' ? x < numberFrom(w[2]) : x >= numberFrom(w[2]); }).group;
  for (const order of [true, false]) {
    const cut = bandsOf('coal_t', [150_000, 300_000], order);
    assert.deepEqual([149_999, 150_000, 299_999, 300_000].map((x) => first(cut, x)), ['Under 150k', '150k to 300k', '150k to 300k', '300k and over']);
    for (const { text } of cut) assert.ok(groupPlace(text, CTX).place, text);
  }
  assert.deepEqual(numbersTyped('150,000  300k; 1.5m'), [150_000, 300_000, 1_500_000]);
  assert.equal(numbersTyped('150 many'), null);
  assert.deepEqual(groupPlace('1-3 / B01', CTX), { place: 'strip: 1-3; block: B01', why: '' });
  assert.deepEqual(groupPlace('range: box cut', CTX), { place: 'range: Box cut', why: '' }, 'by its name, as the Groups table has it');
  assert.match(groupPlace('1; 3', CTX).why, /a line of its own/);
  assert.match(groupPlace('9', CTX).why, /9 isn't a/);
  assert.match(groupPlace('* where ash over ', CTX).why, /^next: /);
});

test('a line whose tasks are all taken above can go above the first line set the same', () => {
  const read = (t) => textToRows(t, CTX);
  assert.equal(higherLine(2, read('process Waste dig\n*\n2 / B03')), 1);
  assert.equal(higherLine(0, read('*')), null);
  assert.equal(higherLine(3, read('*\ngroup strip, stay\n# note\n2')), null, 'a move would change what is set on it');
});

test('a deadhead is a line of its own, kept through the table and back', () => {
  const walk = (line, time, more = {}) => ({ ...row(line, ''), process: '', advance: '', deadhead: time, ...more });
  const rows = [row(1, 'strip: 1-3'), walk(2, '36 h', { note: 'Walk to the south' }), row(3, 'strip: 5', { group: 'Strip', stay: 'yes' }), walk(4, '2 days'), row(5, 'strip: 4', { group: 'Strip', stay: 'yes' })];
  assert.equal(rowsToText(rows, CTX), ['process Waste dig', '1-3', 'deadhead 36h    # Walk to the south', 'group Strip, stay', '5', 'deadhead 2 days', '4'].join('\n'));
  holds(rows);
  // Last on a path, or first, and a time written another way, are the same.
  holds([walk(1, '12'), row(2, 'strip: 1'), walk(3, '1 day')]);
  assert.ok(sameRows([walk(1, '36')], [walk(1, '36.0 hours')], CTX));
  assert.ok(!sameRows([walk(1, '36 h')], [walk(1, '35 h')], CTX));

  const read = textToRows('1\ndeadhead 36h\n2', CTX);
  assert.deepEqual(read.lines.map((l) => [l.kind, l.line]), [['path', 1], ['walk', 2], ['path', 3]]);
  assert.match(read.lines[1].says, /walks 36h of its operating hours/);
  assert.deepEqual(linesOut(read.rows, { rows: [], extra: [] }, CTX)[1], { line: '2', deadhead: '36 h' });
  // Read from the table's rows, as the pad does.
  const t = { columns: ['line', 'process', 'place', 'deadhead'].map((name) => ({ name })), rows: [['1', 'Waste dig', 'strip: 1', ''], ['2', '', '', '36 h'], ['3', 'Waste dig', 'strip: 2', '']] };
  const kept = readRows(t, linesOf([0, 1, 2].map((r) => ({ row: r, line: t.rows[r][0] }))));
  assert.equal(rowsToText(kept.rows, CTX), 'process Waste dig\n1\ndeadhead 36h\n2');

  assert.equal(textToRows('1\ndeadhead', CTX).lines[1].says, 'how long the walk takes, like 36h or 2 days');
  for (const bad of ['deadhead soon', 'deadhead 0h', 'deadhead 36h strip 2']) assert.match(lineErr(bad), /^deadhead and how long/, bad);
  assert.match(lineErr('1\ndeadhead 5h\n+ 2 / B01'), /there's none/);
  // A note on its line is its own, as one above it is; both together go above.
  assert.deepEqual(textToRows('1\ndeadhead 36h    # walk to 5\n5', CTX).rows.map((r) => r.note), ['', 'walk to 5', '']);
  assert.equal(textToRows('1\ndeadhead 36h #\n5', CTX).rows[1].note, '');
  const two = textToRows('# Night shift\ndeadhead 2 days # to 5', CTX).rows;
  assert.equal(two[0].note, 'Night shift\nto 5');
  assert.equal(rowsToText(two, CTX), '# Night shift\n# to 5\ndeadhead 2 days');
  assert.deepEqual(tokensOf('deadhead 36h  # to 5').map((t) => t.kind), ['word', 'option', 'note']);
  // A row that digs and walks can't be said, so the text isn't let write over it.
  assert.ok(cantSay([row(1, 'strip: 1', { deadhead: '5 h' })], CTX));
  // A line isn't offered a place on the other side of a walk, and one moves whole with its note.
  assert.equal(higherLine(2, textToRows('*\ndeadhead 5h\n2 / B03', CTX)), null);
  const text = '1\n# south\ndeadhead 5h\n2';
  assert.deepEqual(pieceMoved(text, textToRows(text, CTX).lines, 2, 1).put, ['2', '# south', 'deadhead 5h']);
});

test('every example reads, in the words of the table', () => {
  const all = examplesFor(CTX, 'coal_t', 20_000);
  assert.equal(all.length, 10);
  for (const e of all) {
    const r = textToRows(e.lines.join('\n'), CTX);
    assert.equal(r.errors + r.parts, 0, `${e.title}: ${JSON.stringify(r.lines)}`);
  }
  assert.equal(examplesFor({ ...CTX, slash: ['Strip'], own: [], shown: new Map() }, null, null).length, 3);
});

test('each stretch of a line is coloured for what it is', () => {
  const said = (line) => tokensOf(line).map((t) => [line.slice(t.from, t.to), t.kind]);
  assert.deepEqual(said('group strip, stay'), [['group', 'word'], [' strip, stay', 'option']]);
  assert.deepEqual(said('  # a / b'), [['# a / b', 'note']]);
  assert.deepEqual(said('1-3 / B02 where ash over 5'), [['1-3 ', 'top'], ['/', 'mark'], [' B02', 'block'], [' ', 'field'], ['where', 'word'], [' ash ', 'field'], ['over', 'word'], [' 5', 'field']]);
  assert.deepEqual(said('- 5 / B03')[0], ['-', 'word']);
  assert.deepEqual(said('range: Box cut'), [['range:', 'word'], [' Box cut', 'top']]);
  assert.deepEqual(said('   '), []);
});
