/**
 * Words and order for a table's levels on screen (decision 0118, the Levels and fields plan's workstream 2), apart from
 * the bridge so the app's tests read them. Levels are the table's structure, fields what sits inside it, and every
 * screen shows them apart.
 */
import type { LevelFill, OffList, TableLevel } from '@/bridge';
import { positionsFromText, positionsWords } from './schemaRows.ts';
import { ordered } from './tableFields.ts';

/** The one-click sets Levels… offers a table with none yet: a coal pit's usual structures, top down. */
export const LEVEL_SETS: string[][] = [
  ['Strip', 'Block', 'Seam'],
  ['Strip', 'Block', 'Bench'],
];

/** A set of levels as `table.levels` takes it, positions to come from what fills them. */
export function levelSet(names: string[]): TableLevel[] {
  return names.map((name) => ({ name, positions: [] }));
}

/**
 * A level typed in, added at the bottom: a new name (its words column made, empty) or a words field's name, case
 * ignored, which takes that field. Refused, said, where it's blank, has a folder, or is a level already.
 */
export function addLevel(levels: TableLevel[], typed: string, words: string[]): TableLevel[] | string {
  const name = typed.trim();
  if (!name) return 'Type the level’s name: Strip, Block or Seam.';
  if (name.includes('\\')) return `${name} has a folder in it: a level is a plain word.`;
  if (levels.some((l) => l.name.toLowerCase() === name.toLowerCase())) return `${name} is a level already.`;
  const field = words.find((w) => w === name) ?? words.find((w) => w.toLowerCase() === name.toLowerCase());
  return [...levels, { name: field ?? name, positions: [] }];
}

/** How an input fills one level, in a few words: `Strip ← strip ✓`, `Seam: not in it, 8 rows without one`. */
export function fillWords(fill: LevelFill): string {
  const without = fill.without === 1 ? '1 row without one' : `${fill.without.toLocaleString('en-AU')} rows without one`;
  if (!fill.from) return `${fill.level}: not in it${fill.without > 0 ? `, ${without}` : ''}`;
  return `${fill.level} ← ${fill.from}${fill.without > 0 ? `, ${without}` : ' ✓'}`;
}

/** Whether every level an input fills has a word on every row it brings. */
export function fillsAll(fills: LevelFill[]): boolean {
  return fills.every((f) => f.from !== null && f.without === 0);
}

/**
 * The grid's columns in the order shown: the levels first, top down (the structure), then the fields as they were.
 * Indexes into the columns, so a row's cells follow the same order.
 */
export function levelsFirst(columns: { name: string }[], levels: string[]): number[] {
  const first = levels.map((l) => columns.findIndex((c) => c.name === l)).filter((i) => i >= 0);
  return [...first, ...columns.map((_, i) => i).filter((i) => !first.includes(i))];
}

/**
 * Positions typed onto a level (decision 0119), already read as words by the engine (`levelPositions`): those not on
 * its list added at the end in the order typed, and the level made Fixed, its list now the record. Words already on it
 * are left where they are and returned, so the dialog can say so.
 */
export function addPositions(levels: TableLevel[], at: number, words: string[]): { levels: TableLevel[]; already: string[] } {
  const have = levels[at].positions ?? [];
  const already = words.filter((w) => have.includes(w));
  const next = [...have, ...words.filter((w) => !have.includes(w))];
  return { levels: levels.map((l, i) => (i === at ? { ...l, positions: next, fixed: true } : l)), already };
}

/** A position taken off a level's list. On an Open level a word its rows still hold comes back on the next Set. */
export function takePosition(levels: TableLevel[], at: number, word: string): TableLevel[] {
  return levels.map((l, i) => (i === at ? { ...l, positions: (l.positions ?? []).filter((w) => w !== word) } : l));
}

/** A level made Fixed (its list as it stands the record) or Open (taking the words its rows bring) (0119). */
export function setFixed(levels: TableLevel[], at: number, fixed: boolean): TableLevel[] {
  return levels.map((l, i) => (i === at ? { ...l, fixed } : l));
}

/** The words a Fixed level's rows hold that aren't on its list, with how many rows each; a blank word is rows with none. */
export function offWords(off: OffList[], level: string): { word: string; rows: number }[] {
  return off.filter((o) => o.level === level).map((o) => ({ word: o.word, rows: o.rows.length }));
}

/** Add what the data brings: every word a level's rows hold off its list put at the end of it, a blank one never. */
export function addFromData(levels: TableLevel[], at: number, off: OffList[]): TableLevel[] {
  const words = offWords(off, levels[at].name)
    .map((o) => o.word)
    .filter((w) => w !== '');
  return addPositions(levels, at, words).levels;
}

/** A position's rows in a few words: `12 rows`, `1 row`, or `no rows yet` for an empty node named before the design. */
export function rowsWords(rows: number | undefined): string {
  if (rows === undefined) return '';
  if (rows === 0) return 'no rows yet';
  return rows === 1 ? '1 row' : `${rows.toLocaleString('en-AU')} rows`;
}

/**
 * A paste into a level's one-line positions box: a column from Excel (lines, or tabs across a row) laid in as words set
 * off by commas, which a one-line box would otherwise run together (`B1B2B3`). Added after what's typed already.
 */
export function pastedPositions(typed: string, pasted: string): string {
  const words = pasted
    .split(/[\r\n\t]+/)
    .map((w) => w.trim())
    .filter((w) => w !== '');
  const before = typed.trim().replace(/,\s*$/, '');
  return [before, ...words].filter((w) => w !== '').join(', ');
}

/**
 * The orders Levels… puts a list in (0119, Levels… as a table). Each rewrites the list, its order being the order a
 * schedule follows: Natural (`B2` before `B10`), A–Z, Z–A, Reverse, Most rows first, As the data brings them (by the
 * first row holding each, a seam by its place down the blocks' solids, those with none last), Top down for a bench and From the seam model for a seam.
 */
export type PositionOrder = 'natural' | 'az' | 'za' | 'reverse' | 'rows' | 'data' | 'bench' | 'model';

export const POSITION_ORDERS: { order: PositionOrder; label: string; tip: string }[] = [
  { order: 'natural', label: 'Natural', tip: 'Letters, then numbers as numbers: B2 before B10' },
  { order: 'az', label: 'A–Z', tip: 'As words, A to Z' },
  { order: 'za', label: 'Z–A', tip: 'As words, Z to A' },
  { order: 'reverse', label: 'Reverse', tip: 'The list as it stands, turned end for end' },
  { order: 'rows', label: 'Most rows', tip: 'Most table rows first; those with none last, in their order' },
  { order: 'data', label: 'As the data brings them', tip: 'In the order the table’s rows first hold them, a seam from the top down as its solids are, or as each block lists them with no solids; those with none last' },
];

/** What Levels… knows of a position from the table: its rows, and the first row holding it (`null` none, undefined new). */
export interface PositionData {
  rows: (word: string) => number | undefined;
  first: (word: string) => number | null | undefined;
  horizons?: readonly string[];
}

export function orderPositions(list: readonly string[], order: PositionOrder, data: PositionData): string[] {
  const at = new Map(list.map((w, i) => [w, i]));
  const keep = (a: string, b: string) => (at.get(a) ?? 0) - (at.get(b) ?? 0);
  switch (order) {
    case 'natural':
    case 'bench':
    case 'model':
      return ordered(list, order, data.horizons ?? []);
    case 'az':
      return [...list].sort((a, b) => a.localeCompare(b, 'en') || keep(a, b));
    case 'za':
      return [...list].sort((a, b) => b.localeCompare(a, 'en') || keep(a, b));
    case 'reverse':
      return [...list].reverse();
    case 'rows':
      return [...list].sort((a, b) => (data.rows(b) ?? 0) - (data.rows(a) ?? 0) || keep(a, b));
    case 'data': {
      const first = (w: string) => data.first(w) ?? Number.MAX_SAFE_INTEGER;
      return [...list].sort((a, b) => first(a) - first(b) || keep(a, b));
    }
  }
}

/**
 * Picked positions moved as one block, keeping their order among themselves: to the top, up or down one place past
 * the next position not picked, or to the bottom. Nothing picked, or nothing on the list, leaves it as it was.
 */
export function movePositions(list: readonly string[], picked: readonly string[], where: 'top' | 'up' | 'down' | 'bottom'): string[] {
  const moving = list.filter((w) => picked.includes(w));
  if (moving.length === 0) return [...list];
  const rest = list.filter((w) => !picked.includes(w));
  const before = list.slice(0, list.indexOf(moving[0])).filter((w) => !picked.includes(w)).length;
  const place = where === 'top' ? 0 : where === 'bottom' ? rest.length : where === 'up' ? Math.max(0, before - 1) : Math.min(rest.length, before + 1);
  return [...rest.slice(0, place), ...moving, ...rest.slice(place)];
}

/**
 * Positions typed into Levels… (a word, a list, a range, a pasted column), read as the engine reads them: those not on
 * the list put above `before` (a position on it) or at the end, in the order typed. Refused, said, where the text
 * can't be read; words on the list already are left where they are and returned.
 */
export function insertPositions(list: readonly string[], typed: string, before: string | null): { list: string[]; added: string[]; already: string[] } | string {
  const words = positionsFromText(typed);
  if (typeof words === 'string') return words;
  const added = words.filter((w) => !list.includes(w));
  const already = words.filter((w) => list.includes(w));
  const at = before !== null && list.includes(before) ? list.indexOf(before) : list.length;
  return { list: [...list.slice(0, at), ...added, ...list.slice(at)], added, already };
}

/** A level's list as text for As text: in order, runs as ranges (`B01-B12, U`), read back the same. */
export function listText(list: readonly string[]): string {
  return positionsWords([...list]);
}

/**
 * What a level's list edited as text would change, said before it's applied: how many added and taken off, those with
 * rows named (their rows would be off a Fixed list), and the order. `next` is the list to apply, absent where the text
 * can't be read or changes nothing.
 */
export function listChange(list: readonly string[], text: string, rows: (word: string) => number | undefined): { said: string; warn: boolean; next?: string[] } {
  const next = positionsFromText(text);
  if (typeof next === 'string') return { said: next, warn: true };
  const added = next.filter((w) => !list.includes(w));
  const gone = list.filter((w) => !next.includes(w));
  const withRows = gone.filter((w) => (rows(w) ?? 0) > 0);
  const reordered = added.length === 0 && gone.length === 0 && next.some((w, i) => w !== list[i]);
  if (added.length === 0 && gone.length === 0 && !reordered) return { said: `No change: ${count(next.length)}`, warn: false };
  const parts = [`${added.length} added`, `${gone.length} taken off`];
  if (reordered) parts.push('the order changed');
  const held = withRows.length ? `; ${withRows.slice(0, 5).join(', ')}${withRows.length > 5 ? '…' : ''} ${withRows.length === 1 ? 'has rows that' : 'have rows that'} would be off the list` : '';
  return { said: `${count(next.length)}: ${parts.join(', ')}${held}`, warn: withRows.length > 0, next };
}

const count = (n: number) => (n === 1 ? '1 position' : `${n.toLocaleString('en-AU')} positions`);

/** A level's list in a few words for the levels table: `B01 … B12 (12)`, all of it up to four, `none yet`. */
export function listSummary(list: readonly string[]): string {
  if (list.length === 0) return 'none yet';
  if (list.length <= 4) return list.join(', ');
  return `${list[0]} … ${list[list.length - 1]} (${list.length})`;
}

/** Side by side: every level's list as a column, a row a place in the lists; a list that runs out leaves its cell blank. */
export function sideBySide(levels: readonly TableLevel[]): string[][] {
  const most = Math.max(0, ...levels.map((l) => (l.positions ?? []).length));
  return Array.from({ length: most }, (_, k) => levels.map((l) => (l.positions ?? [])[k] ?? ''));
}

/** Copy as a table: the levels side by side as tab-separated lines for Excel, their names the first line. */
export function sideBySideTsv(levels: readonly TableLevel[]): string {
  return [levels.map((l) => l.name), ...sideBySide(levels)].map((r) => r.join('\t')).join('\r\n');
}

