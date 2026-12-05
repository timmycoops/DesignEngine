/**
 * Words and order for a table's levels on screen (decision 0118, the Levels and fields plan's workstream 2), apart from
 * the bridge so the app's tests read them. Levels are the table's structure, fields what sits inside it, and every
 * screen shows them apart.
 */
import type { LevelFill, OffList, TableLevel } from '@/bridge';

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
