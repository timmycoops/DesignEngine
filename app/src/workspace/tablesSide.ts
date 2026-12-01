/**
 * The Tables side (decision 0108, workstream 4): a list down the left in the order the work flows, the item picked filling
 * the middle, and the case run from the top row. Kept free of React, so the workspace, the ribbon and the tests can read it.
 *
 * What's open, and the case the top row runs, live here rather than in a panel: the ribbon and the panel both read them,
 * and a tool asked for from anywhere (Find a command, a Setup's Edit) opens its item.
 */

/**
 * The list's sections (decision 0112): Inputs, Tables, Library and Schedule. `case` is the Tables section and
 * `dataflows` the Library, their ids kept from before; `params` and `results` aren't listed: a table's own parameters
 * and its grid open inside it, and asking for either opens the table.
 */
export type Section = 'inputs' | 'case' | 'dataflows' | 'params' | 'results' | 'schedule' | 'make';

export const SECTIONS: readonly { id: Section; title: string; tip: string }[] = [
  { id: 'inputs', title: 'Inputs', tip: "What a table reads from Design: the Objects table, and any table imported in the solids' place" },
  { id: 'case', title: 'Tables', tip: 'Each table: its grid, its recipe a step at a time, and its own parameters' },
  { id: 'dataflows', title: 'Library', tip: "Standard parameter tables, dataflows and recipes to add to a table; the project's own not yet a table's; and the scripts formulas load" },
  { id: 'schedule', title: 'Schedule', tip: "The schedule quantities a table's run gives, for the scheduler (0100): not built yet" },
];

/** How a table opens (decision 0112): its grid, its recipe a step at a time, or its own parameters. */
export type TableView = 'grid' | 'recipe' | 'parameters' | 'ranges';

/** A library file's item as the list shows it, its id in the list `lib:` and its name. */
export const LIBRARY_PREFIX = 'lib:';
export const isLibraryItem = (id: string | null | undefined) => !!id && id.startsWith(LIBRARY_PREFIX);

/** An item of the list: its section, and the object it shows (none for the Objects table and the Schedule). */
export interface Item {
  section: Section;
  id: string | null;
}

/** The Objects table, the first input: the design's solids as rows. */
export const OBJECTS = 'objects';

interface Listed {
  id: string;
  name: string;
  kind: string;
  objects_own?: boolean;
  attributes?: Record<string, unknown>;
}

/** A row of the list, as the panel draws it. */
export interface ListRow {
  section: Section;
  id: string | null;
  name: string;
  /** What it is or says, in a word or two, beside its name. */
  note: string;
}

/** Whether an object belongs to a table (Recipe and library plan, decision 1). */
export const ownerOf = (o: Listed): string | null => (typeof o.attributes?.owner === 'string' ? (o.attributes.owner as string) : null);

/**
 * The list from the project's objects, its tables and the library file's items (decision 0112): inputs (the Objects
 * table, then any other table, such as one imported from a CSV), the tables, the library (the project's dataflows and
 * parameter tables no table owns, its scripts, then the library file's items) and the schedule's place.
 */
export function listOf(objects: readonly Listed[], cases: readonly { table: string; name: string; base: boolean }[], library: readonly { name: string; kind: string; revision: number }[] = []): ListRow[] {
  const isCase = new Set(cases.map((c) => c.table));
  const tables = objects.filter((o) => o.kind === 'table' && !o.objects_own);
  const rows: ListRow[] = [{ section: 'inputs', id: OBJECTS, name: 'Objects table', note: 'the solids' }];
  for (const t of tables) if (!isCase.has(t.id)) rows.push({ section: 'inputs', id: t.id, name: t.name, note: 'table' });
  for (const c of cases) rows.push({ section: 'case', id: c.table, name: c.name, note: '' });
  const free = objects.filter((o) => (o.kind === 'dataflow' || o.kind === 'parameter_table') && !ownerOf(o));
  for (const o of free) rows.push({ section: 'dataflows', id: o.id, name: o.name, note: o.attributes?.library === 'yes' ? 'in the project' : o.kind === 'dataflow' ? 'dataflow' : 'parameter table' });
  for (const o of objects) if (o.kind === 'script') rows.push({ section: 'dataflows', id: o.id, name: o.name, note: 'script' });
  for (const i of library) rows.push({ section: 'dataflows', id: `${LIBRARY_PREFIX}${i.name}`, name: i.name, note: `${i.kind} r${i.revision}` });
  rows.push({ section: 'schedule', id: null, name: 'Schedule quantities', note: 'not built' });
  return rows;
}

/** The section an object opens in, from its kind: a table as a table if it's run from a recipe, else as an input. */
export function sectionOf(kind: string, isCase: boolean): Section | null {
  if (kind === 'dataflow' || kind === 'script' || kind === 'parameter_table') return 'dataflows';
  if (kind === 'table') return isCase ? 'case' : 'inputs';
  return null;
}

let open: Item = { section: 'case', id: null };
let view: TableView = 'grid';
/** The parameter table or dataflow shown in the open table's Parameters, one it owns. */
let param: string | null = null;
/** How the table open is shown. */
export const tableViewNow = (): TableView => view;
/** The table's own parameter table or dataflow shown in its Parameters. */
export const paramNow = (): string | null => param;
/** Shows one of the open table's own in its Parameters. */
export function showParam(id: string) {
  param = id;
  view = 'parameters';
  for (const f of listeners) f();
}
/** Shows the table open as its grid, its recipe or its own parameters. */
export function setTableView(to: TableView) {
  view = to;
  for (const f of listeners) f();
}
/** The case the top row runs: the last case or result opened. */
let caseNow: string | null = null;
const listeners = new Set<() => void>();
/** The item each section showed last, so going back to it finds it as it was. */
const last = new Map<Section, string>();

/** What's open, and the case the top row runs. */
export const itemNow = (): Item => open;
export const caseOpen = (): string | null => caseNow;

/**
 * Opens an item. A case or a result makes its table the case the top row runs; an item with no id keeps the one its
 * section showed last.
 */
export function openItem(section: Section, id: string | null = null) {
  // A result is a table's grid now, opened in Tables (decision 0112).
  if (section === 'results') {
    view = 'grid';
    section = 'case';
  }
  // Parameters asked for: the open table's own, in its Parameters; with no table open, the Library.
  if (section === 'params') {
    if (caseNow) {
      if (id) param = id;
      view = 'parameters';
      section = 'case';
      id = caseNow;
    } else section = 'dataflows';
  }
  const kept = id ?? (open.section === section ? open.id : (last.get(section) ?? null));
  open = { section, id: kept };
  if (kept) last.set(section, kept);
  if (section === 'case' && kept) caseNow = kept;
  for (const f of listeners) f();
}

/**
 * Opens a parameter table, dataflow or script where it lives (decision 0112): one a table owns in that table's
 * Parameters, the rest in the Library.
 */
export function openObject(o: Listed) {
  const owner = ownerOf(o);
  if (owner && o.kind !== 'script') {
    param = o.id;
    view = 'parameters';
    return openItem('case', owner);
  }
  openItem('dataflows', o.id);
}

/** The case the top row runs, set from the top row: its case opened too, where a case or a result is open. */
export function setCase(table: string) {
  caseNow = table;
  if (open.section === 'case' || open.section === 'results') return openItem(open.section, table);
  for (const f of listeners) f();
}

/** Told whenever what's open, or the case, changes. Returns the way to stop. */
export function onItem(f: () => void): () => void {
  listeners.add(f);
  return () => listeners.delete(f);
}

/**
 * Whether the Tables side is in a window of its own (decision 0109), set by the workspace from its layout, and the way
 * to pop it out or bring it back, which the workspace gives.
 */
let popped = false;
let popper: { out: () => void; back: () => void } | null = null;
export const poppedNow = () => popped;
export function setPopped(now: boolean) {
  if (now === popped) return;
  popped = now;
  for (const f of listeners) f();
}
export const setPopper = (p: typeof popper) => {
  popper = p;
};
/**
 * Whether the view is on screen beside the Tables side: with the Tables side popped out, the view in the main window.
 * The case's picks go to the view then, and Show in 3D frames there without leaving the case (0109).
 */
export const viewBeside = () => popped;
/** The Tables side into a window of its own, for a second monitor. */
export const popOut = () => popper?.out();
/** The Tables side back into the main window. */
export const popBack = () => popper?.back();

/**
 * Blocks handed to Make a table from Design (decision 0116, decision 2): what the tool on the Solids row took from the
 * foot of the view, Make a table's first question answered with them. Read once.
 */
export interface MakeFrom {
  solids: string[];
  /** Where they were taken from, in words: `picked on Design`, `on show on Design`. */
  words: string;
}
let makeFrom: MakeFrom | null = null;
/** Opens Make a table with these blocks as its first answer. */
export function makeTableFrom(from: MakeFrom) {
  makeFrom = from;
  openItem('make');
}
/** The blocks Design handed over, taken: the next read finds none. */
export function takeMakeFrom(): MakeFrom | null {
  const from = makeFrom;
  makeFrom = null;
  return from;
}

/** For the tests: back to as it starts. */
export function resetItems() {
  open = { section: 'case', id: null };
  view = 'grid';
  param = null;
  caseNow = null;
  last.clear();
  popped = false;
  makeFrom = null;
}
