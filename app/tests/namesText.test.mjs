// The Names page as text (decision 0134, DP4): the Names table's rows to text and back, a name part way through a pit, a
// word two levels have, benches and seams, a column of common names, what's refused and what it waits for, and names given
// by a click put where they go. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { cantSayNames, nameChoicesAt, namesAdded, namesToText, nameTokens, readNameRows, sameNames, textToNames } from '../src/panels/namesText.ts';
import { nameColour, orderWith } from '../src/panels/nameLook.ts';
import { nodesOf } from '../src/panels/pathText.ts';

const PITS = { North: ['1', '2', '3', '5'], South: ['S10', 'S20', 'S70'] };
const SHOWN = new Map([
  ['Pit', ['North', 'South']],
  ['Strip', ['1', '2', '3', '5', 'S10', 'S20', 'S70']],
  ['Block', ['B1', 'B2']],
  ['Seam', ['OB', 'U', 'VU1', 'VU2', 'K1', 'Seam 2', 'L', '1']],
]);
const CTX = {
  levels: ['Pit', 'Strip', 'Block', 'Seam'],
  slash: ['Pit', 'Strip', 'Block', 'Seam'],
  top: [],
  shown: SHOWN,
  nodes: nodesOf(Object.entries(PITS).flatMap(([p, strips]) => strips.flatMap((s) => SHOWN.get('Block').map((b) => [p, s, b])))),
  processes: ['Dig', 'Coal'],
  orders: [],
  fields: ['ash'],
  wordFields: ['Common seam'],
  groupings: ['Common seam'],
  own: [],
  names: [{ name: 'Upper', level: 'Seam' }],
};
const row = (name, place, note = '') => ({ name, place, note });
const last = (text) => textToNames(text, CTX).lines.at(-1);

test("each line and the rows it makes, and back to the same line", () => {
  const lines = [
    ['Upper: North / U; South / VU1-VU2', [row('Upper', 'pit: North; seam: U'), row('Upper', 'pit: South; seam: VU1-VU2')]],
    ['Upper: South / S10-S20 / VU1, VU2; South / S70 / K1', [row('Upper', 'pit: South; strip: S10-S20; seam: VU1, VU2'), row('Upper', 'pit: South; strip: S70; seam: K1')]],
    ['Upper: seam * where Common seam is Upper', [row('Upper', 'seam: *; Common seam: Upper')]],
    ['Middle: Seam 2', [row('Middle', 'seam: Seam 2')]],
    // 1 is a strip and a seam: bare, it's the strip's, so the seam says so.
    ['Lower: North / seam 1', [row('Lower', 'pit: North; seam: 1')]],
    ['First: North / 1', [row('First', 'pit: North; strip: 1')]],
    ['Start: North; South / S10', null],
  ];
  for (const [line, want] of lines) {
    const got = textToNames(line, CTX);
    if (!want) {
      assert.match(got.lines[0].err, /Start is a pit, and South \/ S10 is a strip: a name is of one level/);
      continue;
    }
    assert.equal(got.errors + got.parts, 0, JSON.stringify(got.lines));
    assert.ok(sameNames(got.rows, want), JSON.stringify(got.rows));
    assert.equal(namesToText(got.rows, CTX), line);
    assert.equal(got.lines[0].count, want.length);
  }
});

test('its level may be written, whatever the case, and comes to the same rows', () => {
  const want = [row('Upper', 'pit: North; seam: U')];
  for (const line of ['Upper: north / seam U', 'Upper: North / * / * / U', 'Upper:North/U'])
    assert.deepEqual(textToNames(line, CTX).rows.map((r) => r.name), ['Upper'], line);
  assert.ok(sameNames(textToNames('Upper: north / seam U', CTX).rows, want));
  // Every strip and block written out is kept as it was typed.
  assert.equal(textToNames('Upper: North / * / * / U', CTX).rows[0].place, 'pit: North; strip: *; block: *; seam: U');
});

test('notes and the order of the rows are kept, a name on two lines too', () => {
  const rows = [row('', '', 'From the 2026 model'), row('Upper', 'pit: North; seam: U'), row('Lower', 'pit: North; seam: L', 'One seam everywhere'), row('Upper', 'pit: South; seam: VU1', 'Split here'), row('Upper', 'pit: South; seam: VU2')];
  const text = namesToText(rows, CTX);
  assert.equal(text, '# From the 2026 model\nUpper: North / U\n# One seam everywhere\nLower: North / L\n# Split here\nUpper: South / VU1; South / VU2');
  assert.ok(sameNames(textToNames(text, CTX).rows, rows));
  assert.equal(cantSayNames(rows, CTX), null);
  assert.ok(!sameNames(textToNames(text.split('\n').reverse().join('\n'), CTX).rows, rows));
  const t = { columns: [{ name: 'Name' }, { name: 'where' }, { name: 'who' }], rows: [['Upper', 'pit: North; seam: U', 'TC'], ['', '', ''], ['Lower', 'seam: L', '']] };
  assert.deepEqual(readNameRows(t), { rows: [row('Upper', 'pit: North; seam: U'), row('Lower', 'seam: L')], at: [0, 2] });
  assert.deepEqual(readNameRows(undefined), { rows: [], at: [] });
});

test('a mistake says what is wrong, and a line half typed what comes next', () => {
  const wrong = [
    ['Upper: North / Q9', /Q9 isn't a strip/],
    ['Upper: Sooth / U', /Sooth isn't a pit/],
    ['Up/per: North / U', /can't have \//],
    ['12: North / U', /reads as a number/],
    [': North / U', /the name goes first/],
    ['Upper: North / to U', /name each seam|isn't a/],
    ['Upper: process Dig', /not of a process/],
    ['Upper: North / strip +1 / seam U', /strip \+1 is a dependency's/],
  ];
  for (const [line, why] of wrong) assert.match(last(line).err ?? `${line}: ${JSON.stringify(last(line))}`, why, line);
  const waits = [
    ['Upper', /a colon, then where Upper is/],
    ['Upper:', /where Upper is, like North \/ OB/],
    ['Upper: North / U;', /another place Upper is/],
    ['Upper: North / V', /a seam/],
    ['Upper: Nor', /a pit/],
  ];
  for (const [line, next] of waits) assert.match(last(line).says ?? `${line}: ${JSON.stringify(last(line))}`, next, line);
  // A column with no level: put right in a click.
  const col = last('Upper: where Common seam is Upper');
  assert.match(col.err, /which level/);
  assert.deepEqual(col.fix.lines, ['Upper: seam * where Common seam is Upper']);
  assert.equal(textToNames(col.fix.lines[0], CTX).errors, 0);
});

test('a name given by a click goes on its own line, or a new line where the order has it', () => {
  const text = '# Coal\nUpper: North / U\n# Bottom\nLower: North / L';
  const order = ['Rider', 'Upper', 'Middle', 'Lower'];
  const add = (...adds) => namesAdded(text, adds, order, CTX);
  assert.deepEqual(add({ name: 'upper', place: 'pit: South; seam: VU1, VU2' }), { lines: ['# Coal', 'Upper: North / U; South / VU1, VU2', '# Bottom', 'Lower: North / L'], row: 1 });
  assert.deepEqual(add({ name: 'Middle', place: 'pit: North; seam: Seam 2' }).lines, ['# Coal', 'Upper: North / U', 'Middle: North / Seam 2', '# Bottom', 'Lower: North / L']);
  assert.deepEqual(add({ name: 'Rider', place: 'pit: South; seam: K1' }).lines[0], 'Rider: South / K1');
  assert.deepEqual(add({ name: 'New', place: 'pit: South; seam: K1' }).lines.at(-1), 'New: South / K1');
  assert.deepEqual(namesAdded('', [{ name: 'Upper', place: 'pit: North; seam: U' }, { name: 'Lower', place: 'pit: North; seam: L' }, { name: 'Upper', place: 'pit: South; seam: VU1' }], order, CTX).lines, ['Upper: North / U; South / VU1', 'Lower: North / L']);
  assert.equal(textToNames(add({ name: 'Middle', place: 'pit: North; seam: Seam 2' }).lines.join('\n'), CTX).errors, 0);
});

test('what may come next, in the order a place is written', () => {
  const at = (line, asked = false) => nameChoicesAt(line, CTX, ['Upper', 'Lower'], asked).items.map((c) => c.v);
  assert.deepEqual(at('U'), ['Upper: ']);
  assert.ok(at('Upper: ').includes('North') && at('Upper: ').includes('VU1'));
  assert.deepEqual(at('Upper: North / V'), ['VU1', 'VU2']);
  assert.deepEqual(at('Upper: North / U; So'), ['South']);
  assert.deepEqual(at('Upper: seam * where C'), ['Common seam is ']);
  assert.deepEqual(at('# U'), []);
  assert.deepEqual(nameChoicesAt('Upper: North / V', CTX, [], false).from, 'Upper: North / '.length);
});

test("each stretch of a line has its colour, none over another's", () => {
  const line = 'Upper: North / U; seam * where Common seam is Upper';
  const kinds = nameTokens(line).map((t) => [line.slice(t.from, t.to).trim(), t.kind]);
  assert.deepEqual(kinds, [['Upper', 'word'], [':', 'mark'], ['North', 'top'], ['/', 'mark'], ['U', 'leaf'], [';', 'mark'], ['seam *', 'leaf'], ['where', 'word'], ['Common seam is Upper', 'field']]);
  const all = nameTokens(line);
  assert.ok(all.every((t, i) => !i || t.from >= all[i - 1].to));
  assert.deepEqual(nameTokens('# a note').map((t) => t.kind), ['note']);
});

test('a new name goes in the order by what is named above it in its own stack', () => {
  const stack = [{ name: null }, { name: 'Upper' }, { name: null }, { name: 'Lower' }];
  assert.deepEqual(orderWith(['Upper', 'Lower'], 'Middle', stack, 2), ['Upper', 'Middle', 'Lower']);
  assert.deepEqual(orderWith(['Upper', 'Lower'], 'Rider', stack, 0), ['Rider', 'Upper', 'Lower']);
  assert.deepEqual(orderWith(['Upper', 'Lower'], 'lower', stack, 0), ['Upper', 'Lower']);
  assert.deepEqual(orderWith([], 'First', [{ name: null }], 0), ['First']);
  const names = [{ name: 'Upper', level: 'Seam' }, { name: 'Start', level: 'Strip' }, { name: 'Lower', level: 'Seam' }];
  assert.equal(nameColour(names, 'Start'), nameColour(names, 'upper'));
  assert.notEqual(nameColour(names, 'Upper'), nameColour(names, 'Lower'));
});
