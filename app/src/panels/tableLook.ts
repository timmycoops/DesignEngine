/**
 * How a table looks on its tab (decision 0121, decision 12): Breakdown, Grid or Balance (or, from Analyse, its
 * Chart), its leaves or children across,
 * the total column, Follow the pick, which fields, the node picked and the folders closed. Display state, kept per table
 * and saved with the project beside the Tables side's tabs (`table_tabs`), never a revision.
 */

export type Show = 'breakdown' | 'grid' | 'balance' | 'chart';
export type Across = 'leaves' | 'children';
export type Fields = 'key' | 'all';
/**
 * A sheet docked on the right of the table: set-up (decision 7), Checks and Ready for a schedule, and Analyse's Saved
 * views, Ranges, Measures (0156), Report and Compare with… (decision 10).
 */
export type Sheet = 'levels' | 'fields' | 'parameters' | 'dataflow' | 'plant' | 'inputs' | 'checks' | 'ready' | 'views' | 'ranges' | 'measures' | 'report' | 'compare';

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
  /** The sheet open beside the table, if one is. */
  sheet: Sheet | null;
  /** Its width in pixels, dragged; null is the sheet's own. */
  width: number | null;
  /** The nodes across sorted by a field, from a field's right-click (decision 8): largest first when `down`. */
  sort: { field: string; down: boolean } | null;
  /** Fields hidden from a field's right-click, by their column; a folder's right-click shows them again. */
  hidden: string[];
}

/** A table opens on its Breakdown, the whole table picked, its leaves across and the total last (decision 4). */
export const LOOK: TableLook = { show: 'breakdown', across: 'leaves', total: true, follow: true, fields: 'key', node: [], folded: [], sheet: null, width: null, sort: null, hidden: [] };

const looks = new Map<string, TableLook>();
const listeners = new Set<() => void>();
const notify = () => listeners.forEach((f) => f());

export const lookOf = (table: string): TableLook => looks.get(table) ?? LOOK;
export const onLook = (f: () => void) => {
  listeners.add(f);
  return () => void listeners.delete(f);
};

/** What each table was asked to show since the looks saved were last read, or their reading began (`looksReading`). */
const askedSince = new Map<string, Partial<TableLook>>();

export function setLook(table: string, change: Partial<TableLook>) {
  looks.set(table, { ...lookOf(table), ...change });
  askedSince.set(table, { ...askedSince.get(table), ...change });
  notify();
}

const SHOWS: readonly Show[] = ['breakdown', 'grid', 'balance', 'chart'];
export const SHEETS: readonly Sheet[] = ['levels', 'fields', 'parameters', 'dataflow', 'plant', 'inputs', 'checks', 'ready', 'views', 'ranges', 'measures', 'report', 'compare'];

/** Each sheet's width as it first opens: Levels shows its levels and a level's positions side by side. */
// Narrow and against the right edge, the table filling the rest, as the prototype has them (Tim, 8 December). Levels,
// Fields, Parameters and Dataflow stay wide till their insides are laid out for a narrow sheet.
export const SHEET_WIDTH: Record<Sheet, number> = { levels: 760, fields: 680, parameters: 640, dataflow: 640, plant: 600, inputs: 400, checks: 420, ready: 420, views: 360, ranges: 480, measures: 560, report: 360, compare: 480 };

/** A width dragged, kept between a narrow sheet and most of a wide screen. */
export const sheetWidth = (px: number) => Math.round(Math.min(1600, Math.max(320, px)));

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
  if (look.sheet !== null) kept.sheet = look.sheet;
  if (look.width !== null) kept.width = look.width;
  if (look.sort !== null) kept.sort = look.sort;
  if (look.hidden.length > 0) kept.hidden = look.hidden;
  return kept;
}

/** A look read back, anything it doesn't know or can't read left as a table opens. */
export function lookRead(saved: unknown): TableLook {
  const s = (saved && typeof saved === 'object' ? saved : {}) as Record<string, unknown>;
  return {
    // The pivot table was a page of its own until 0149: it's under the chart now.
    show: s.show === 'pivot' ? 'chart' : SHOWS.includes(s.show as Show) ? (s.show as Show) : LOOK.show,
    across: ACROSSES.includes(s.across as Across) ? (s.across as Across) : LOOK.across,
    total: typeof s.total === 'boolean' ? s.total : LOOK.total,
    follow: typeof s.follow === 'boolean' ? s.follow : LOOK.follow,
    fields: s.fields === 'all' ? 'all' : LOOK.fields,
    node: strings(s.node) ?? LOOK.node,
    folded: strings(s.folded) ?? LOOK.folded,
    sheet: SHEETS.includes(s.sheet as Sheet) ? (s.sheet as Sheet) : LOOK.sheet,
    width: typeof s.width === 'number' && Number.isFinite(s.width) ? sheetWidth(s.width) : LOOK.width,
    sort: sortRead(s.sort),
    hidden: strings(s.hidden) ?? LOOK.hidden,
  };
}

function sortRead(v: unknown): TableLook['sort'] {
  const o = (v && typeof v === 'object' ? v : {}) as Record<string, unknown>;
  return typeof o.field === 'string' && typeof o.down === 'boolean' ? { field: o.field, down: o.down } : LOOK.sort;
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

/** Another project's looks are about to be read: only what's asked from here on is kept over them. */
export const looksReading = () => askedSince.clear();

/**
 * The looks saved with a project, in place of those there: another project opened starts from its own. What was asked of
 * its tables while they were being read stays (a sheet opened from Design before the Tables side was shown).
 */
export function looksFrom(saved: unknown, has: (table: string) => boolean = () => true) {
  looks.clear();
  if (saved && typeof saved === 'object') for (const [table, look] of Object.entries(saved)) looks.set(table, lookRead(look));
  for (const [table, change] of askedSince) if (has(table)) looks.set(table, { ...lookOf(table), ...change });
  askedSince.clear();
  notify();
}

/**
 * What a sheet is opened on: the field to show, only those needing a basis, a form to open first. `n` counts the asks,
 * so a sheet already open is made afresh on a new one.
 */
export interface SheetAsk {
  n: number;
  focus?: string;
  needsOnly?: boolean;
  form?: 'solids' | 'hand' | 'settings';
}
const NO_ASK: SheetAsk = { n: 0 };
const asks = new Map<string, SheetAsk>();
let asked = 0;

/**
 * A sheet opened beside the table, on what's asked; another open one gives way to it. The one open already, asked for
 * nothing new, is left as it is, so what's typed in it isn't lost.
 */
export function openSheet(table: string, sheet: Sheet, ask: Omit<SheetAsk, 'n'> = {}) {
  if (lookOf(table).sheet === sheet && Object.keys(ask).length === 0) return;
  asks.set(table, { ...ask, n: ++asked });
  setLook(table, { sheet });
}

/** A sheet's button: it opens its sheet, or closes it when it's the one open. */
export function toggleSheet(table: string, sheet: Sheet) {
  if (lookOf(table).sheet === sheet) return setLook(table, { sheet: null });
  openSheet(table, sheet);
}

export const closeSheet = (table: string) => setLook(table, { sheet: null });

/** What the open sheet was last asked to show; nothing for one opened with the project. */
export const sheetAskOf = (table: string): SheetAsk => asks.get(table) ?? NO_ASK;
