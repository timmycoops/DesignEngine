// A table's ranges in the app (Ranges plan, workstream 3b; decision 0113): their names in filter words, the nodes to
// pick them from, and a grid asked to show one. The engine keeps a range named in any filter as `range: <id>`; the app
// shows and takes names, and the commands that keep words put the ids back.
import type { ByPeriod, RangeView } from '../bridge';

/** The key filter words name ranges by. */
export const RANGE_KEY = 'range';

/** Filter words with the ranges they name by name, for a person to read: one not on the table stays as written. */
export function namesIn(when: Record<string, string> | undefined, ranges: readonly Pick<RangeView, 'id' | 'name'>[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [k, v] of Object.entries(when ?? {})) {
    if (k.toLowerCase() !== RANGE_KEY) {
      out[k] = v;
      continue;
    }
    out[RANGE_KEY] = v
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean)
      .map((item) => ranges.find((r) => r.id === item)?.name ?? item)
      .join(', ');
  }
  return out;
}

/** Filter words that name just this range. */
export const onlyRange = (name: string): Record<string, string> => ({ [RANGE_KEY]: name });

/** The range filter words name alone, if they're `range: <one>` and nothing else. */
export function rangeAlone(when: Record<string, string>): string | null {
  const keys = Object.keys(when);
  if (keys.length !== 1 || keys[0].toLowerCase() !== RANGE_KEY) return null;
  const items = when[keys[0]].split(',').map((s) => s.trim()).filter(Boolean);
  return items.length === 1 ? items[0] : null;
}

/**
 * The rows a filter box suggests from, with a row for each range by name, so `range: ` offers the table's ranges as a
 * level offers its words.
 */
export function withRanges<T extends Record<string, unknown>>(rows: readonly T[], ranges: readonly Pick<RangeView, 'name'>[]): Record<string, unknown>[] {
  return [...rows, ...ranges.map((r) => ({ [RANGE_KEY]: r.name }))];
}

/** A node of the table's tree to pick, its words top down. */
export interface PickNode {
  path: string[];
  word: string;
  /** Its key as the engine keeps a picked node: `B1 @ Pit › 3 › B1`. */
  key: string;
  children: PickNode[];
  /** Leaves under it. */
  leaves: number;
}

/** A node's key from its words top down, as the engine reads a picked node: its last word, then its place. */
export const nodeKey = (path: readonly string[]) => `${path[path.length - 1]} @ ${path.join(' › ')}`;

/** The words of a key's place, top down. */
export const placeOf = (key: string) => (key.includes(' @ ') ? key.slice(key.indexOf(' @ ') + 3) : key).split('›').map((w) => w.trim());

/**
 * The table's tree from its leaves' rows, by its levels top down, to tick nodes in: a level every leaf shares at the top
 * (the pit) is kept as the root's word so keys read as the engine's, and a leaf missing a level's word ends there.
 */
export function pickTree(rows: readonly Record<string, unknown>[], levels: readonly string[]): PickNode[] {
  const root: PickNode = { path: [], word: '', key: '', children: [], leaves: 0 };
  const word = (row: Record<string, unknown>, level: string) => {
    const hit = Object.keys(row).find((k) => k.toLowerCase() === level.toLowerCase());
    const v = hit === undefined ? undefined : row[hit];
    return v === undefined || v === null || v === '' ? null : String(v);
  };
  for (const row of rows) {
    let at = root;
    at.leaves++;
    for (const level of levels) {
      const w = word(row, level);
      if (w === null) break;
      let next = at.children.find((c) => c.word === w);
      if (!next) {
        const path = [...at.path, w];
        next = { path, word: w, key: nodeKey(path), children: [], leaves: 0 };
        at.children.push(next);
      }
      next.leaves++;
      at = next;
    }
  }
  return root.children;
}

/** A table asked to show a range (the Ranges sheet's Show and Isolate) or a saved view: the table, the filter, and what to do with it. */
export interface GridAsk {
  table: string;
  when: Record<string, string>;
  /** Show the leaves in the view, isolate their solids, or open a saved view (0117, workstream 3b): only the grid. */
  then: 'show' | 'isolate' | 'open';
  /** A saved view's grouping, fields and sort; none keeps the grid's own. */
  group?: string[];
  columns?: string[];
  sort?: { column: string; descending?: boolean };
  by?: ByPeriod;
}

let pending: GridAsk | null = null;
const listeners = new Set<() => void>();

/** Asks the table's grid to filter its leaves by these words, and show them in the view or isolate their solids. */
export function askGrid(ask: GridAsk) {
  pending = ask;
  for (const f of listeners) f();
}

/** The ask for this table, taken so it's answered once. */
export function takeGridAsk(table: string): GridAsk | null {
  if (pending?.table !== table) return null;
  const p = pending;
  pending = null;
  return p;
}

export function onGridAsk(f: () => void): () => void {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
}
