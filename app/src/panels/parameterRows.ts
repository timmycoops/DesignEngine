/**
 * The words round a parameter's grid (decision 0157): its columns by name, what a picked block takes and from which row,
 * and the list of parameters in their folders. Kept apart from React so the tests run on them.
 */

import type { ObjectSummary, ParameterTable } from '@/bridge';

/** A parameter's name in words: `roof_loss` reads Roof loss, `ws_strip_ratio` Ws strip ratio. */
export function paramLabel(name: string): string {
  const words = name.replace(/_/g, ' ').trim();
  return words ? words[0].toUpperCase() + words.slice(1) : name;
}

/** Where a picked block's value in a column comes from: the row's range in words, or the other parameter it's read from. */
export interface From {
  value: string;
  /** `Seam L, strips 4-6`, or `Losses, row 3` of a parameter read before this one. */
  from: string;
  elsewhere: boolean;
  /** A row above it fits the block too, and leaves this column blank. */
  below: boolean;
}

/** One row and the values the block takes from it. */
export interface Taken extends Omit<From, 'value'> {
  values: { label: string; value: string; unit: string }[];
}

/** What a picked block takes, a row at a time in the columns' order, and the columns nothing gives it. */
export function takenBy(columns: readonly { name: string; unit: string }[], from: (column: string) => From | null): { taken: Taken[]; none: string[] } {
  const taken: Taken[] = [];
  const none: string[] = [];
  for (const c of columns) {
    const f = from(c.name);
    if (!f) {
      none.push(paramLabel(c.name));
      continue;
    }
    let row = taken.find((t) => t.from === f.from && t.elsewhere === f.elsewhere);
    if (!row) taken.push((row = { from: f.from, elsewhere: f.elsewhere, below: f.below, values: [] }));
    row.values.push({ label: paramLabel(c.name), value: f.value, unit: c.unit });
  }
  return { taken, none };
}

/** A list in its folders: those in none first, then each folder by name, the order within as it was. */
export function inFolders<T extends { folder?: string | null }>(list: readonly T[]): { folder: string; items: T[] }[] {
  const folders = new Map<string, T[]>();
  for (const o of list) {
    const folder = o.folder?.trim() ?? '';
    const held = folders.get(folder);
    if (held) held.push(o);
    else folders.set(folder, [o]);
  }
  return [...folders.entries()].sort(([a], [b]) => a.localeCompare(b, undefined, { numeric: true })).map(([folder, items]) => ({ folder, items }));
}

/** `3 rows · 1 column`. */
export const sizeWords = (rows: number, columns: number) => `${rows} row${rows === 1 ? '' : 's'} · ${columns} column${columns === 1 ? '' : 's'}`;

/** A new parameter as it's made: its first column, and one row for everywhere with nothing in it yet. */
export const firstRow = (column: string, unit: string): ParameterTable => ({
  filters: [],
  columns: [{ name: column.trim(), ...(unit.trim() ? { unit: unit.trim() } : {}) }],
  rows: [{ when: {}, values: {} }],
});

/** The table a parameter belongs to, where it's a table of the project: what a copy of it belongs to as well. */
export function tableOwning(object: Pick<ObjectSummary, 'attributes'>, objects: readonly Pick<ObjectSummary, 'id' | 'kind'>[]): string | null {
  const owner = object.attributes.owner;
  return objects.find((o) => o.id === owner && o.kind === 'table')?.id ?? null;
}
