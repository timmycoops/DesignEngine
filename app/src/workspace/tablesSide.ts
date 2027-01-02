import { openSheet } from '../panels/tableLook.ts';
import { openSchedule } from './scheduleSide.ts';
import { capital, counted, doneWords, listed, numbered } from '../panels/format.ts';
import type { TableListed } from '../bridge.ts';
import type { Said } from '../panels/truckSums.ts';

/**
 * The Tables side (decision 0108; decision 0117, decisions 3 and 4): a Tables tab (the front screen, the library, the
 * schedule) and a tab for each table open, each table's tab showing it its own way. Kept free of React, so the workspace,
 * the ribbon and the tests can read it.
 *
 * What's open, the tabs, and the table the top row runs live here rather than in a panel: the ribbon and the panel both
 * read them, and a tool asked for from anywhere (Find a command, a Setup's Edit) opens its item.
 */

/**
 * What the Tables side shows (decision 0117, decision 3): `home`, the front screen, a list of the project's tables and
 * nothing else; `case`, a table open; `dataflows`, the library, a page of its own reached from the front screen;
 * `schedule`, the scheduler's place. Make a table is the Reserves template on a table's bar now (workstream 2c). `inputs`,
 * `params` and `results` are kept as what other places ask for: a table asked for as an input opens as a table, the
 * Objects table being on Design; parameters open in the table open, and a result is its table's grid.
 */
export type Section = 'home' | 'inputs' | 'case' | 'dataflows' | 'params' | 'results' | 'schedule';

/**
 * What a table's tab shows (decision 0121): `table`, the table itself (its view kept in its look: Breakdown, Grid,
 * Balance or Chart, its sheets beside it); or in its place its reserves dataflow a step at a time (`recipe`).
 */
export type TableView = 'table' | 'recipe';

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

/** A row of the library's list, as its page draws it. */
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
 * The library's page (decision 0112; decision 0117, question 1): the project's dataflows and parameter tables no table
 * owns, its scripts, then the library file's items and the templates that come with the app.
 */
export function libraryRows(objects: readonly Listed[], library: readonly { name: string; kind: string; revision: number; shipped?: boolean }[] = []): ListRow[] {
  const rows: ListRow[] = [];
  const free = objects.filter((o) => (o.kind === 'dataflow' || o.kind === 'parameter_table') && !ownerOf(o));
  for (const o of free) rows.push({ section: 'dataflows', id: o.id, name: o.name, note: o.attributes?.library === 'yes' ? 'in the project' : o.kind === 'dataflow' ? 'dataflow' : 'parameter table' });
  for (const o of objects) if (o.kind === 'script') rows.push({ section: 'dataflows', id: o.id, name: o.name, note: 'script' });
  for (const i of library) rows.push({ section: 'dataflows', id: `${LIBRARY_PREFIX}${i.name}`, name: i.name, note: `${i.kind} r${i.revision}${i.shipped ? ', with the app' : ''}` });
  return rows;
}

/** The section an object opens in, from its kind: every table as a table (decision 0117). */
export function sectionOf(kind: string): Section | null {
  if (kind === 'dataflow' || kind === 'script' || kind === 'parameter_table') return 'dataflows';
  if (kind === 'table') return 'case';
  return null;
}

/**
 * What a table is made from, in words, for its row on the front screen: its inputs, then its steps. `solids, then the
 * reserves dataflow`, `a CSV`, `nothing yet`.
 */
export function madeFromWords(t: { inputs: readonly string[]; steps: readonly string[] }): string {
  const join = (w: readonly string[]) => (w.length < 2 ? (w[0] ?? '') : `${w.slice(0, -1).join(', ')} and ${w[w.length - 1]}`);
  const steps = t.steps.filter((s, i) => t.steps.indexOf(s) === i);
  if (!t.inputs.length && !steps.length) return 'nothing yet';
  if (!steps.length) return join(t.inputs);
  if (!t.inputs.length) return `no inputs; ${join(steps)}`;
  return `${join(t.inputs)}, then ${join(steps)}`;
}

/**
 * What the list opens with (0149): how many tables there are, whether each is ready for a schedule, when they were last run
 * and whose checks fail. A calendars or downtime table is counted apart, as a schedule reads it and never digs from it.
 */
export function tablesLead(all: readonly Pick<TableListed, 'name' | 'rows' | 'plain' | 'schedule_ready' | 'last_run_unix_ms' | 'checks_failing'>[], now: Date = new Date()): Said {
  const tables = all.filter((t) => !t.plain);
  const plain = all.length - tables.length;
  const more = plain ? ` ${capital(counted(plain))} more ${plain === 1 ? 'holds' : 'hold'} calendars or downtime.` : '';
  if (!tables.length) return [{ words: numbered(plain, 'table'), strong: true }, { words: `, ${plain === 1 ? 'holding' : 'each holding'} calendars or downtime. None to dig from yet.` }];
  const n = tables.length;
  const not = tables.filter((t) => !t.schedule_ready || t.rows === 0).map((t) => t.name);
  const few = (names: string[]) => (names.length > 3 ? `${names.slice(0, 3).join(', ')} and ${names.length - 3} more` : listed(names));
  const ready = !not.length ? `${n === 1 ? '' : n === 2 ? 'both ' : 'all '}ready for a schedule` : not.length === n ? (n === 1 ? 'not ready for a schedule yet' : 'none ready for a schedule yet') : `${counted(n - not.length)} ready for a schedule`;
  const runs = tables.map((t) => lastRunWords(t.last_run_unix_ms, now).replace(/ .*$/, (w, _, whole) => (whole.startsWith('today') ? '' : w)));
  const same = runs.every((r) => r === runs[0]);
  const last = tables.filter((t) => t.last_run_unix_ms !== null).sort((a, b) => (b.last_run_unix_ms as number) - (a.last_run_unix_ms as number))[0];
  const on = (r: string) => (r === 'today' ? 'today' : `on ${r}`);
  const ran = !last ? '. None has been run' : same ? ` and last run ${on(runs[0])}` : `. ${last.name} was run last, ${on(runs[tables.indexOf(last)])}`;
  const out: Said = [{ words: numbered(n, 'table'), strong: true }, { words: `, ${ready}${n === 1 && !last ? '. It hasn\'t been run' : ran}.` }];
  if (not.length && not.length < n) out.push({ words: ` ${few(not)} ${not.length === 1 ? "isn't" : "aren't"} yet.` });
  const failing = tables.filter((t) => t.checks_failing.length).map((t) => t.name);
  if (failing.length) out.push({ words: ' ' }, { words: few(failing), strong: true }, { words: ` ${failing.length === 1 ? 'has' : 'have'} checks that fail.` });
  return more ? [...out, { words: more }] : out;
}

/** When a table was last run, in words: `never`, `today 14:05`, `3 Dec`. */
export function lastRunWords(ms: number | null, now: Date = new Date()): string {
  if (ms === null) return 'never';
  const at = new Date(ms);
  const time = at.toLocaleTimeString('en-AU', { hour: '2-digit', minute: '2-digit', hour12: false });
  if (at.toDateString() === now.toDateString()) return `today ${time}`;
  const day = doneWords(at.getTime());
  const date = at.getFullYear() === now.getFullYear() ? day.slice(0, -5) : day;
  return date;
}

/**
 * What's in front (decision 0117, decision 4): the Tables tab's page (`home`, `dataflows`, `schedule`) or a table's tab
 * (`case`). `home` is what the Tables tab shows, kept while a table's tab is in front.
 */
let open: Item = { section: 'home', id: null };
let home: Item = { section: 'home', id: null };
/** The tables open, a tab each, in the order opened. */
let tabs: string[] = [];
/** How each table open is shown, and the parameter table or dataflow its Parameters shows: each tab its own. */
const views = new Map<string, TableView>();
const params = new Map<string, string>();
/** The table in front, or none with the Tables tab in front. */
const front = (): string | null => (open.section === 'case' ? open.id : null);
/** How a table is shown: the table itself until a step at a time is asked for. */
export const tableViewOf = (table: string | null): TableView => (table ? (views.get(table) ?? 'table') : 'table');
/** How the table in front is shown. */
export const tableViewNow = (): TableView => tableViewOf(front());
/** The table's own parameter table or dataflow shown in its Parameters. */
export const paramOf = (table: string | null): string | null => (table ? (params.get(table) ?? null) : null);
export const paramNow = (): string | null => paramOf(front());
/** Shows one of a table's own in its Parameters sheet (or a dataflow in its Dataflow sheet): the table in front unless named. */
export function showParam(id: string, table: string | null = front()) {
  if (!table) return;
  params.set(table, id);
  tell();
}
/** Shows a table itself, or a step at a time in its place: the table in front unless named. */
export function setTableView(to: TableView, table: string | null = front() ?? caseNow) {
  if (!table) return;
  views.set(table, to);
  tell();
}
/** The table the top row runs: the one in front, or the last in front while the Tables tab is. */
let caseNow: string | null = null;
const listeners = new Set<() => void>();
const tell = () => {
  for (const f of listeners) f();
};
/** The item each section showed last, so going back to it finds it as it was. */
const last = new Map<Section, string>();

/** What's in front, the tables open, and the table the top row runs. */
export const itemNow = (): Item => open;
export const homeNow = (): Item => home;
export const tabsNow = (): readonly string[] => tabs;
export const caseOpen = (): string | null => caseNow;

/**
 * Opens an item. A table opens in its tab, a tab made for it if it hasn't one, and is in front; anything else is the
 * Tables tab's page. An item with no id keeps the one its section showed last.
 */
export function openItem(section: Section, id: string | null = null) {
  // The schedule moved to a side of its own (decision 0123): a schedule named here opens it there.
  if (section === 'schedule') return openSchedule(id && id !== 'all-schedules' ? id : null);
  // A table asked for as an input is a table; the Objects table is on Design (decision 0117, decision 3).
  if (section === 'inputs') {
    section = id && id !== OBJECTS ? 'case' : 'home';
    if (section === 'home') id = null;
  }
  // A result is a table now, opened in Tables (decision 0112).
  let asked: TableView | null = null;
  if (section === 'results') {
    asked = 'table';
    section = 'case';
  }
  // Parameters asked for: the table's own, in its Parameters sheet; with no table open, the Library.
  if (section === 'params') {
    const table = front() ?? caseNow;
    if (table) {
      if (id) params.set(table, id);
      openSheet(table, 'parameters');
      section = 'case';
      id = table;
    } else section = 'dataflows';
  }
  const kept = section === 'home' ? null : (id ?? (open.section === section ? open.id : (last.get(section) ?? null)));
  // A table asked for with none to show: the front screen.
  if (section === 'case' && !kept) section = 'home';
  open = { section, id: kept };
  if (kept) last.set(section, kept);
  if (section === 'case' && kept) {
    caseNow = kept;
    if (!tabs.includes(kept)) tabs = [...tabs, kept];
    if (asked) views.set(kept, asked);
  } else home = open;
  tell();
}

/** The Tables tab in front again, on the page it showed. */
export function openHomeTab() {
  open = home;
  tell();
}

/** A table's tab closed: the next one is in front, or the Tables tab. */
export function closeTab(table: string) {
  const at = tabs.indexOf(table);
  if (at < 0) return;
  tabs = tabs.filter((t) => t !== table);
  if (caseNow === table) caseNow = tabs[Math.min(at, tabs.length - 1)] ?? null;
  if (front() === table) open = caseNow ? { section: 'case', id: caseNow } : home;
  tell();
}

/** The tabs as a layout kept with the project lays them out, the one in front given (decision 0117, decision 4). */
export function setTabs(open_: readonly string[], inFront: string | null) {
  tabs = [...open_];
  if (inFront && tabs.includes(inFront)) {
    open = { section: 'case', id: inFront };
    caseNow = inFront;
  } else {
    if (open.section === 'case' && !(open.id && tabs.includes(open.id))) open = home;
    if (caseNow && !tabs.includes(caseNow)) caseNow = tabs[0] ?? null;
  }
  tell();
}

/**
 * Follow the pick (decision 0117, decision 4): the block, or node, picked last in a table, by its levels and their
 * values. Every other open table following the pick shows the same node; a solid picked on Design is followed by each
 * table on its own.
 */
export interface PickedNode {
  table: string;
  levels: string[];
  path: string[];
  /** Counts the picks, so the same node picked again is told again. */
  at: number;
}
let picked: PickedNode | null = null;
const pickListeners = new Set<() => void>();
export const pickedNodeNow = (): PickedNode | null => picked;
export function pickNode(table: string, levels: readonly string[], path: readonly string[]) {
  if (path.length === 0) return;
  picked = { table, levels: [...levels], path: [...path], at: (picked?.at ?? 0) + 1 };
  for (const f of pickListeners) f();
}
/** Another project open: no pick of the last one's carried over. */
export function forgetPick() {
  picked = null;
}
export function onPickNode(f: () => void): () => void {
  pickListeners.add(f);
  return () => pickListeners.delete(f);
}

/**
 * Opens a parameter table, dataflow or script where it lives (decision 0112): one a table owns in that table's
 * Parameters, the rest in the Library.
 */
export function openObject(o: Listed) {
  const owner = ownerOf(o);
  if (owner && o.kind !== 'script') {
    params.set(owner, o.id);
    openSheet(owner, 'parameters');
    return openItem('case', owner);
  }
  openItem('dataflows', o.id);
}

/** Back to the front screen, every table listed (decision 0117, decision 3). */
export const openHome = () => openItem('home');

/**
 * A table just made by + New table (decision 0117, decision 1): its bar opens with its name ready to type over. Read once.
 */
let naming: string | null = null;
export function nameOnOpen(table: string) {
  naming = table;
  // A new table opens on itself, empty, saying how to fill it (decision 0121, decision 7; Tim, 8 December: the Inputs
  // sheet open beside it only said the same again).
  views.set(table, 'table');
}
export function takeNaming(table: string): boolean {
  if (naming !== table) return false;
  naming = null;
  return true;
}

/** The reserves dataflow's settings (today's Setup view): shown in the table's Dataflow sheet (decision 0121, decision 7). */
export function openSettings(table: string | null = front() ?? caseNow) {
  if (!table) return;
  openSheet(table, 'dataflow', { form: 'settings' });
  tell();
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
  tell();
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

/** For the tests: back to as it starts. */
export function resetItems() {
  open = { section: 'home', id: null };
  home = open;
  tabs = [];
  views.clear();
  params.clear();
  naming = null;
  caseNow = null;
  picked = null;
  last.clear();
  popped = false;
}
