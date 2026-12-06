/**
 * How a table looks on its tab (decision 0121, decision 12): Breakdown, Grid or Balance, its leaves or children across,
 * the total column, Follow the pick, which fields, the node picked and the folders closed. Display state, kept per table
 * and saved with the project beside the Tables side's tabs (`table_tabs`), never a revision.
 */

export type Show = 'breakdown' | 'grid' | 'balance';
export type Across = 'leaves' | 'children';
export type Fields = 'key' | 'all';

export interface TableLook {
  show: Show;
  across: Across;
  /** The total column, last. */
  total: boolean;
  follow: boolean;
  fields: Fields;
  /** The node picked, by its level values from the top; [] is the whole table. */
  node: string[];
  /** The field folders closed, by their path. */
  folded: string[];
}

/** A table opens on its Breakdown, the whole table picked, its leaves across and the total last (decision 4). */
export const LOOK: TableLook = { show: 'breakdown', across: 'leaves', total: true, follow: true, fields: 'key', node: [], folded: [] };

const looks = new Map<string, TableLook>();
const listeners = new Set<() => void>();
const notify = () => listeners.forEach((f) => f());

export const lookOf = (table: string): TableLook => looks.get(table) ?? LOOK;
export const onLook = (f: () => void) => {
  listeners.add(f);
  return () => void listeners.delete(f);
};

export function setLook(table: string, change: Partial<TableLook>) {
  looks.set(table, { ...lookOf(table), ...change });
  notify();
}

const SHOWS: readonly Show[] = ['breakdown', 'grid', 'balance'];
const ACROSSES: readonly Across[] = ['leaves', 'children'];
const strings = (v: unknown): string[] | null => (Array.isArray(v) && v.every((s) => typeof s === 'string') ? v : null);

/** One table's look as saved: only what differs from how a table opens. */
export function lookToKeep(look: TableLook): Partial<TableLook> {
  const kept: Partial<TableLook> = {};
  if (look.show !== LOOK.show) kept.show = look.show;
  if (look.across !== LOOK.across) kept.across = look.across;
  if (look.total !== LOOK.total) kept.total = look.total;
  if (look.follow !== LOOK.follow) kept.follow = look.follow;
  if (look.fields !== LOOK.fields) kept.fields = look.fields;
  if (look.node.length > 0) kept.node = look.node;
  if (look.folded.length > 0) kept.folded = look.folded;
  return kept;
}

/** A look read back, anything it doesn't know or can't read left as a table opens. */
export function lookRead(saved: unknown): TableLook {
  const s = (saved && typeof saved === 'object' ? saved : {}) as Record<string, unknown>;
  return {
    show: SHOWS.includes(s.show as Show) ? (s.show as Show) : LOOK.show,
    across: ACROSSES.includes(s.across as Across) ? (s.across as Across) : LOOK.across,
    total: typeof s.total === 'boolean' ? s.total : LOOK.total,
    follow: typeof s.follow === 'boolean' ? s.follow : LOOK.follow,
    fields: s.fields === 'all' ? 'all' : LOOK.fields,
    node: strings(s.node) ?? LOOK.node,
    folded: strings(s.folded) ?? LOOK.folded,
  };
}

/** Every table's look to save with the tabs, those as a table opens left out. */
export function looksToKeep(): Record<string, Partial<TableLook>> {
  const out: Record<string, Partial<TableLook>> = {};
  for (const [table, look] of looks) {
    const kept = lookToKeep(look);
    if (Object.keys(kept).length > 0) out[table] = kept;
  }
  return out;
}

/** The looks saved with a project, in place of those there: another project opened starts from its own. */
export function looksFrom(saved: unknown) {
  looks.clear();
  if (saved && typeof saved === 'object') for (const [table, look] of Object.entries(saved)) looks.set(table, lookRead(look));
  notify();
}
