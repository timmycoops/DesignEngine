/**
 * Words and order for a table's levels on screen (decision 0118, the Levels and fields plan's workstream 2), apart from
 * the bridge so the app's tests read them. Levels are the table's structure, fields what sits inside it, and every
 * screen shows them apart.
 */
import type { LevelFill, TableLevel } from '@/bridge';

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
