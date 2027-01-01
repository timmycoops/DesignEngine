import type { Breakdown, BreakdownField } from '../bridge';
import { bigWords, kt } from './format.ts';
import type { Said } from './truckSums.ts';

// As `fmt` in format.ts, kept here so the tests run this file on its own.
const formats = new Map<number, Intl.NumberFormat>();
function fmt(value: number, places: number): string {
  let format = formats.get(places);
  if (!format) {
    format = new Intl.NumberFormat('en-AU', { minimumFractionDigits: places, maximumFractionDigits: places });
    formats.set(places, format);
  }
  return format.format(value);
}

/**
 * The reserves table's fields as rows (decision 0075): a node's fields down the side, grouped by their folders, and its
 * children across. What's here is laid out and worded; every number is the engine's.
 */

/** A row of the table: a folder's heading, or a field. */
export type FieldRow =
  | { kind: 'folder'; key: string; label: string; depth: number }
  | { kind: 'field'; key: string; label: string; unit: string; depth: number; field: BreakdownField };

/**
 * Fields left out unless every field is asked for: densities, moistures and plan geometry, which the steps read. A folder's
 * own density, the one its tonnes are on, is shown all the same (`densityOfTonnes`).
 */
const DETAIL = new Set(['area', 'length', 'width', 'dip', 'centroid_x', 'centroid_y', 'centroid_z', 'mad', 'mis', 'mrom', 'rd', 'rd_is', 'rd_rom', 'tonnes_ad', 'tonnes_ad_per_m3', 'id']);

/**
 * Field names a reserves table written before a rename still has, read as they're called now (app review brief, 17 Nov,
 * item 2): `rd_adt` is the air-dried tonnes a cubic metre in situ. A table keeps its columns as written; run again, it
 * has the new name.
 */
const RENAMED: Record<string, string> = { rd_adt: 'tonnes_ad_per_m3' };
const nowNamed = (name: string) => RENAMED[name.toLowerCase()] ?? name;

export function isDetail(name: string): boolean {
  return DETAIL.has(nowNamed(name).toLowerCase());
}

/**
 * The density a folder's tonnes are on, as `reserves.run` writes them: ROM and Scheduled on the ROM density, any other
 * folder with an in situ density on it, else on the RD; none where the folder has no tonnes. Volume × it is the tonnes
 * shown (the engine's `every_folder_s_tonnes_are_its_volume_by_the_density_main_fields_shows` checks the same rule).
 */
export function densityOfTonnes(folders: string[], names: string[]): string | null {
  if (!names.includes('tonnes')) return null;
  if ((folders[0] === 'ROM' || folders[0] === 'Scheduled') && names.includes('rd_rom')) return 'rd_rom';
  if (names.includes('rd_is')) return 'rd_is';
  return names.includes('rd') ? 'rd' : null;
}

/** A field's name read out: `as_is` is "as, in situ", `as_rom` "as, ROM basis", `tonnes_ad` "tonnes, air dried". */
export function fieldLabel(field: string): string {
  const name = nowNamed(field);
  if (name.endsWith('_per_m3')) return `${fieldLabel(name.slice(0, -'_per_m3'.length))}, per m³`;
  const suffixes: [string, string][] = [
    ['_is', ', in situ'],
    ['_rom', ', ROM basis'],
    ['_ad', ', air dried'],
  ];
  for (const [end, words] of suffixes) if (name.endsWith(end) && name.length > end.length) return name.slice(0, -end.length) + words;
  return name;
}

/** How many decimals a value shows, by its unit. */
export function decimals(unit: string): number {
  if (unit === 'm3' || unit === 't' || unit === 'm2') return 1;
  if (unit === 't/m3') return 3;
  return 2;
}

/**
 * The rows: each top folder in the order the table first has it, then its sub-folders (a material, a kind of loss), each
 * with its fields; fields straight under a top folder (a section's name) first. Folded folders show their heading only.
 */
/**
 * Main fields, as the prototype has them (Tim, 8 December): eight a planner reads first, each the first of its columns the
 * table has (scheduled, else ROM; the waste scheduled, else ROM, else in situ, as the tree's coal is), worded and in this
 * order, grouped by the folder it came from. Waste reads in BCM.
 */
export const MAIN_FIELDS: { label: string; columns: string[]; unit?: string }[] = [
  { label: 'In situ coal', columns: ['Insitu\\Coal\\tonnes'] },
  { label: 'Clean coal', columns: ['ROM\\Clean coal\\tonnes'] },
  { label: 'ROM coal', columns: ['Scheduled\\Coal\\tonnes', 'ROM\\Coal\\tonnes'] },
  { label: 'ROM ash', columns: ['Scheduled\\Coal\\as_rom', 'ROM\\Coal\\as_rom'] },
  { label: 'ROM sulphur', columns: ['Scheduled\\Coal\\ts_rom', 'ROM\\Coal\\ts_rom'] },
  { label: 'Waste', columns: ['Scheduled\\Waste\\volume', 'ROM\\Waste\\volume', 'Insitu\\Waste\\volume'], unit: 'BCM' },
  { label: 'Strip ratio', columns: ['Summary\\Ratios\\strip_ratio'] },
  { label: 'Yield', columns: ['Summary\\Ratios\\clean_coal_yield'] },
];
const MAIN_TOPS = ['Insitu', 'ROM', 'Scheduled', 'Summary'];

/** The eight Main fields the table has, each with its label (and unit, where it reads otherwise); none for a table of its own. */
export function mainFields(fields: BreakdownField[]): { field: BreakdownField; label: string; unit?: string }[] {
  const byColumn = new Map(fields.map((f) => [f.column, f]));
  return MAIN_FIELDS.flatMap((m) => {
    const field = m.columns.map((c) => byColumn.get(c)).find((f) => f !== undefined);
    return field ? [{ field, label: m.label, unit: m.unit }] : [];
  });
}

export function fieldRows(b: Breakdown, all: boolean, folded: ReadonlySet<string>, hidden: ReadonlySet<string> = new Set()): FieldRow[] {
  // Main fields: no detail, but each folder's own density beside its tonnes.
  const namesIn = new Map<string, string[]>();
  const folderOf = (f: BreakdownField) => f.folders.join('/');
  for (const f of b.fields) namesIn.set(folderOf(f), [...(namesIn.get(folderOf(f)) ?? []), f.name]);
  let fields = b.fields.filter((f) => !hidden.has(f.column) && (all || !isDetail(f.name) || f.name === densityOfTonnes(f.folders, namesIn.get(folderOf(f)) ?? [])));
  let tops: string[] = [];
  for (const f of fields) if (f.folders.length > 0 && !tops.includes(f.folders[0])) tops.push(f.folders[0]);
  // Main fields as the prototype has them (Tim, 8 December): the eight, the rest under Every field. A table with none of
  // them (a CSV of its own) shows every folder.
  const main = all ? [] : mainFields(b.fields).filter((m) => !hidden.has(m.field.column));
  const worded = new Map(main.map((m) => [m.field.column, m]));
  if (main.length) {
    fields = main.map((m) => m.field);
    tops = MAIN_TOPS.filter((t) => fields.some((f) => f.folders[0] === t));
  }
  const row = (f: BreakdownField, depth: number): FieldRow => {
    const m = worded.get(f.column);
    return m ? { kind: 'field', key: f.column, label: m.label, unit: m.unit ?? f.unit, depth, field: f } : fieldRow(f, depth);
  };
  const rows: FieldRow[] = [];
  for (const top of tops) {
    rows.push({ kind: 'folder', key: top, label: top, depth: 0 });
    if (folded.has(top)) continue;
    const here = fields.filter((f) => f.folders[0] === top);
    for (const f of here.filter((f) => f.folders.length === 1)) rows.push(row(f, 1));
    const subs: string[] = [];
    for (const f of here) {
      const sub = f.folders.slice(1).join('\\');
      if (sub && !subs.includes(sub)) subs.push(sub);
    }
    for (const sub of subs) {
      const key = `${top}\\${sub}`;
      // A schedule field's section (Waste allocation plan, decision 5) reads `Waste › Dragline`.
      rows.push({ kind: 'folder', key, label: sub.split('\\').join(' › '), depth: 1 });
      if (folded.has(key)) continue;
      for (const f of here.filter((f) => f.folders.slice(1).join('\\') === sub)) rows.push(row(f, 2));
    }
  }
  return rows;
}

function fieldRow(f: BreakdownField, depth: number): FieldRow {
  return { kind: 'field', key: f.column, label: fieldLabel(f.name), unit: f.unit, depth, field: f };
}

/** A field's value in one column, as shown. */
/**
 * Whether a field of words says the very same under every node shown as the node itself (its first column), none
 * blank: the run's audit, `Reserves assumptions r2`, on every leaf. Then it's said once, in the node's column, and not under each.
 */
export function wordsOnce(f: BreakdownField): boolean {
  if (!f.words || f.words.length < 2) return false;
  const first = f.words[0];
  return !!first && f.words.every((w) => w === first);
}

export function cellText(f: BreakdownField, column: number): string {
  if (f.words) return column > 0 && wordsOnce(f) ? '' : (f.words[column] ?? '');
  const v = f.values[column];
  return v === null || v === undefined || !Number.isFinite(v) ? '' : fmt(v, decimals(f.unit));
}

/** The breakdown as CSV, exact values: a row a field (its folder path), a column a node (its level values). */
export function breakdownCsv(b: Breakdown): string {
  const quote = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
  const head = ['field', 'unit', ...b.columns.map((c) => c.path.join(' > ') || 'All')];
  const lines = [head.map(quote).join(',')];
  for (const f of b.fields) {
    const cells = b.columns.map((_, i) => (f.words ? (f.words[i] ?? '') : f.values[i] === null ? '' : String(f.values[i])));
    lines.push([f.column, f.unit, ...cells].map(quote).join(','));
  }
  return `${lines.join('\n')}\n`;
}

/** Where a picked solid's leaf is shown: its block (the level above the seam) with that seam opened. */
export function nodeForLeaf(levels: string[], leaf: string[], seamLevel: string | null): { node: string[]; open: string[][] } {
  const seam = seamLevel === null ? -1 : levels.indexOf(seamLevel);
  const at = seam > 0 ? seam : Math.max(leaf.length - 1, 0);
  return { node: leaf.slice(0, at), open: [leaf.slice(0, at + 1)] };
}

/**
 * A node picked in another table, in this one (decision 0117, decision 4): its values by level name, top down, as far as
 * this table's levels have them in order, then as deep as this table's tree holds them. None when nothing is shared.
 */
export function sameNodeIn(tree: { path: string[]; children: { path: string[]; children: unknown[] }[] } | null, levels: string[], picked: { levels: string[]; path: string[] }): string[] | null {
  const wanted = wantedIn(levels, picked);
  let at = tree as { path: string[]; children: unknown[] } | null;
  const found: string[] = [];
  for (const v of wanted) {
    const next = (at?.children as { path: string[]; children: unknown[] }[] | undefined)?.find((c) => c.path[found.length] === v);
    if (!next) break;
    found.push(v);
    at = next;
  }
  return found.length ? found : null;
}

/** The picked node's values by this table's level names, top down, stopping at the first level the pick doesn't name. */
function wantedIn(levels: string[], picked: { levels: string[]; path: string[] }): string[] {
  const by = new Map(picked.levels.slice(0, picked.path.length).map((l, i) => [l.toLowerCase(), picked.path[i]]));
  const wanted: string[] = [];
  for (const l of levels) {
    const v = by.get(l.toLowerCase());
    if (v === undefined) break;
    wanted.push(v);
  }
  return wanted;
}

/**
 * What a table following the pick says when it hasn't the node picked in another (decision 0117, decision 4: "a table
 * without it says so"): the first level it lacks, and where it stands instead. Nothing when it holds every level it
 * shares with the pick.
 */
export function followSaid(levels: string[], picked: { levels: string[]; path: string[] }, found: string[] | null): string | null {
  const wanted = wantedIn(levels, picked);
  if (wanted.length === 0) return 'Follow the pick: this table shares no level with the one picked in, so it stays where it was';
  const have = found?.length ?? 0;
  if (have >= wanted.length) return null;
  const missing = `${levels[have].toLowerCase()} ${wanted[have]}`;
  if (have === 0) return `Follow the pick: no ${missing} in this table, so it stays where it was`;
  const at = wanted.slice(0, have).join(' › ');
  return `Follow the pick: no ${missing} under ${at} in this table, so it shows ${at}`;
}

export const samePath = (a: string[], b: string[]) => a.length === b.length && a.every((w, i) => w === b[i]);
export const startsWith = (path: string[], head: string[]) => head.length <= path.length && head.every((w, i) => w === path[i]);

/** What Isolate its solids changes, and what it puts back. */
export interface Isolation {
  /** The layers holding the solids, turned on. */
  showLayers: string[];
  /** Every other layer that was on, turned off. */
  hideLayers: string[];
  /** What else is drawn on the solids' layers and was showing, hidden. */
  hide: string[];
  /** The node's solids that were hidden on their own, shown. */
  unhide: string[];
}

const DRAWN = new Set(['string', 'surface', 'solid', 'grid']);

/**
 * A node's solids alone on screen: their layers on, every other layer off, and on their layers everything else drawn
 * hidden. Put back, the layers return as they were and only what this hid or showed changes back, so an object hidden
 * by hand beforehand stays hidden.
 */
export function isolation(
  solids: string[],
  objects: { id: string; layer: string; kind: string; hidden: boolean }[],
  layers: { id: string; visible: boolean }[],
): Isolation {
  const ids = new Set(solids);
  const theirs = new Set(objects.filter((o) => ids.has(o.id)).map((o) => o.layer));
  return {
    showLayers: [...theirs],
    hideLayers: layers.filter((l) => l.visible && !theirs.has(l.id)).map((l) => l.id),
    hide: objects.filter((o) => theirs.has(o.layer) && !ids.has(o.id) && !o.hidden && DRAWN.has(o.kind)).map((o) => o.id),
    unhide: objects.filter((o) => ids.has(o.id) && o.hidden).map((o) => o.id),
  };
}

/**
 * The layers and objects as they'll be once what's alone on screen is put back: each layer's tick as it was before, and
 * what Isolate hid shown and what it showed hidden again. Isolate or Show pressed while the other is on puts it back first
 * and works from this, not from the screen it's leaving.
 */
export function asPutBack<O extends { id: string; hidden: boolean }, L extends { id: string; visible: boolean }>(
  objects: O[],
  layers: L[],
  alone: { layers: { id: string; visible: boolean }[]; changed: Isolation | null } | null,
): { objects: O[]; layers: L[] } {
  if (!alone) return { objects, layers };
  const was = new Map(alone.layers.map((l) => [l.id, l.visible]));
  const shown = new Set(alone.changed?.hide ?? []);
  const hidden = new Set(alone.changed?.unhide ?? []);
  return {
    layers: layers.map((l) => (was.has(l.id) && was.get(l.id) !== l.visible ? { ...l, visible: was.get(l.id)! } : l)),
    objects: objects.map((o) => (shown.has(o.id) ? { ...o, hidden: false } : hidden.has(o.id) ? { ...o, hidden: true } : o)),
  };
}

/**
 * The columns across in the order shown (decision 0121, decision 4): the nodes, then the total last when it's on. Each is
 * the breakdown's own index, so its values are read where the engine put them.
 */
export function columnsShown(columns: { depth: number }[], total: boolean): number[] {
  const nodes = columns.flatMap((c, i) => (c.depth > 0 ? [i] : []));
  const totals = columns.flatMap((c, i) => (c.depth === 0 ? [i] : []));
  return total || nodes.length === 0 ? [...nodes, ...totals] : nodes;
}

/**
 * The nodes across sorted by one field's values (a field's right-click, decision 0121, decision 8): each child with the
 * columns opened under it kept beside it, largest first when `down`, a node without a value last either way; the total
 * stays last. `order` is the columns as shown, `values` the field's value in each column.
 */
export function columnsSorted(columns: { depth: number }[], order: number[], values: readonly (number | null)[], down: boolean): number[] {
  const groups: number[][] = [];
  const totals: number[] = [];
  for (const i of order) {
    if (columns[i].depth === 0) totals.push(i);
    else if (columns[i].depth === 1 || groups.length === 0) groups.push([i]);
    else groups[groups.length - 1].push(i);
  }
  const valueOf = (g: number[]) => {
    const v = values[g[0]];
    return typeof v === 'number' && Number.isFinite(v) ? v : null;
  };
  const sorted = groups
    .map((g, at) => ({ g, at, v: valueOf(g) }))
    .sort((a, b) => (a.v === null ? (b.v === null ? a.at - b.at : 1) : b.v === null ? -1 : down ? b.v - a.v || a.at - b.at : a.v - b.v || a.at - b.at));
  return [...sorted.flatMap((x) => x.g), ...totals];
}

/** A field's row copied for Excel: the nodes' headings, then its label and each value as shown, tab between. */
export function fieldRowTsv(label: string, headings: string[], values: string[]): string {
  return `\t${headings.join('\t')}\n${label}\t${values.join('\t')}\n`;
}

/** A node's key as Find reads it back: its level values in order, `3 B7 M`. */
export const nodeKey = (path: string[]) => path.join(' ');

interface TreeNode {
  path: string[];
  children: TreeNode[];
}


/** The node at a path in the tree, its children with it; null where the tree has none there. */
export function nodeAt<N extends TreeNode>(tree: N | null, path: string[]): N | null {
  let at: N | null = tree;
  for (let i = 0; at && i < path.length; i++) at = (at.children as N[]).find((c) => c.path[i] === path[i]) ?? null;
  return at;
}

const COAL = ['Scheduled\\Coal\\tonnes', 'ROM\\Coal\\tonnes', 'Insitu\\Coal\\tonnes'];
const WASTE = ['Scheduled\\Waste\\volume', 'ROM\\Waste\\volume', 'Insitu\\Waste\\volume'];

/** A level named for many of it: strip › strips, bench › benches. */
export function plural(level: string): string {
  return /(s|sh|ch|x)$/i.test(level) ? `${level}es` : `${level}s`;
}

/** A child's button as the prototype words it: Strip 3 for a number, else its own word (B7, U). */
export function childWords(level: string | undefined, label: string): string {
  return level && /^\d+$/.test(label) ? `${level[0].toUpperCase()}${level.slice(1)} ${label}` : label;
}

/** A node's coal tonnes and waste volume, its scheduled ones first, then ROM, then in situ; none it has no value for. */
function coalAndWasteIn(b: Breakdown) {
  const at = b.columns.findIndex((c) => c.depth === 0);
  const first = (names: string[]) => {
    const f = names.map((n) => b.fields.find((x) => x.column === n && at >= 0 && x.values[at] != null)).find(Boolean);
    return f && { value: f.values[at] as number, insitu: f.column.startsWith('Insitu') };
  };
  return { at, coal: first(COAL), waste: first(WASTE) };
}

/** A node's name in a sentence: `Strip 1`, `Block B7`, or `This pit` where it's only called Pit. */
export function nodeName(level: string | undefined, label: string): string {
  if (!level) return label;
  const [l, w] = [level.trim().toLowerCase(), label.trim().toLowerCase()];
  if (!w || w === l) return `This ${l}`;
  return w.split(/\s+/).includes(l) ? label : `${level[0].toUpperCase()}${level.slice(1)} ${label}`;
}

/** The node picked, as a sentence starts with it: `This pit`, `Strip 1`, and below them with what it's in, `Block B7 in strip 1`. */
export function nodeCalled(b: Pick<Breakdown, 'node' | 'levels'>): string {
  const n = b.node.length;
  if (!n) return 'This table';
  const its = (k: number) => nodeName(b.levels[k], b.node[k]);
  const over = n > 2 ? its(n - 2) : '';
  return over ? `${its(n - 1)} in ${over[0].toLowerCase()}${over.slice(1)}` : its(n - 1);
}

/**
 * What the Breakdown opens with (decision 0149): the coal in the node picked, the waste over it and their strip ratio, then
 * which of its children holds the most coal. Empty where the table has neither. Waste is in the ground, so it's in BCM.
 */
export function nodeLead(b: Breakdown, here: { coal: number | null; children: { label: string; coal: number | null }[] } | null): Said {
  const { coal, waste } = coalAndWasteIn(b);
  if (!coal && !waste) return [];
  const plain = (words: string) => ({ words });
  const strong = (words: string) => ({ words, strong: true });
  const out: Said = [plain(`${b.node.length ? nodeName(b.levels[b.node.length - 1], b.node[b.node.length - 1]) : 'This table'} holds `)];
  if (coal && coal.value > 0) {
    out.push(strong(bigWords(coal.value, 't')), plain(` of ${coal.insitu ? 'in situ' : 'ROM'} coal`));
    if (waste) out.push(plain(' under '), strong(bigWords(waste.value, 'BCM')), plain(' of waste'));
    // In situ waste over ROM coal is no strip ratio anyone uses.
    if (waste && waste.insitu === coal.insitu) out.push(plain(', a strip ratio of '), strong(fmt(waste.value / coal.value, 2)));
  } else out.push(...(waste ? [strong(bigWords(waste.value, 'BCM')), plain(' of waste and no coal')] : [plain('no coal')]));
  out.push(plain('.'));
  const held = (here?.children ?? []).flatMap((c) => (c.coal ? [{ label: c.label, coal: c.coal }] : [])).sort((x, y) => y.coal - x.coal);
  if (held.length > 1 && held[0].coal > held[1].coal * (1 + 1e-9)) out.push(plain(` ${nodeName(b.levels[b.node.length], held[0].label)} holds the most coal, ${kt(held[0].coal)}.`));
  return out;
}

/**
 * The line above the table, as the prototype has it (Tim, 8 December): the node's coal tonnes and waste volume, its
 * scheduled ones first, then what's across: its leaves or its children, the total on the right when shown.
 */
export function nodeSummary(b: Breakdown, node: string[], across: 'leaves' | 'children', total: boolean): string {
  const { at, coal, waste } = coalAndWasteIn(b);
  const leaves = at < 0 ? 0 : b.columns[at].leaves;
  const next = b.levels[node.length];
  const children = b.columns.filter((c) => c.depth === 1).length;
  const shown = !next || leaves <= 1 ? 'a leaf' : across === 'leaves' ? `${fmt(leaves, 0)} leaves across` : `its ${fmt(children, 0)} ${children === 1 ? next : plural(next)} across`;
  return [
    coal && `${fmt(coal.value, 0)} t ${coal.insitu ? 'in situ' : 'ROM'} coal`,
    waste && `${fmt(waste.value, 0)} BCM waste`,
    `${shown}${total && shown !== 'a leaf' ? ', the total on the right' : ''}`,
  ]
    .filter(Boolean)
    .join(' · ');
}

/**
 * The node Find takes you to: its words matched in order against a node's level values, whole words first and then the
 * start of one (`3 b7` finds strip 3's block B7), the nearest the top first. Null when none matches.
 */
export function findNode(tree: TreeNode | null, query: string): string[] | null {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!tree || words.length === 0) return null;
  const fits = (path: string[], whole: boolean) => {
    let at = 0;
    for (const word of words) {
      while (at < path.length && !(whole ? path[at].toLowerCase() === word : path[at].toLowerCase().startsWith(word))) at++;
      if (at === path.length) return false;
      at++;
    }
    return at === path.length;
  };
  for (const whole of [true, false]) {
    let level: TreeNode[] = [tree];
    while (level.length > 0) {
      const found = level.find((n) => n.path.length > 0 && fits(n.path, whole));
      if (found) return found.path;
      level = level.flatMap((n) => n.children);
    }
  }
  return null;
}

/** Down to a level: every node above it opened in the tree, by their keys (`depth` 1 shows the first level's nodes). */
export function openedDownTo(tree: TreeNode | null, depth: number, keyOf: (path: string[]) => string): Set<string> {
  const keys = new Set<string>();
  const walk = (n: TreeNode) => {
    if (n.path.length >= depth) return;
    keys.add(keyOf(n.path));
    n.children.forEach(walk);
  };
  if (tree) walk(tree);
  return keys;
}

/** The node's path and every node above it, opened so it shows in the tree. */
export function openedTo(path: string[], keyOf: (path: string[]) => string): string[] {
  return path.map((_, i) => keyOf(path.slice(0, i)));
}

/**
 * The columns across that are on screen, and a few either side (decision 0121, question 1): the first and one past the
 * last, of `count` columns each `width` wide, with `scroll` and `view` the scrolled-off and visible widths past the
 * fields' own column.
 */
/**
 * The node a table opens on (Tim, 8 December, beside the prototype: the tree opens on Pit, no "All" above it): the one
 * top node when there's only one, as a table of one pit has; else the whole table, an empty path.
 */
export function soleTop<N extends { path: string[]; children: readonly N[] }>(tree: N | null): N | null {
  return tree && tree.path.length === 0 && tree.children.length === 1 ? tree.children[0] : null;
}

export function columnsOnScreen(count: number, width: number, scroll: number, view: number, spare = 4): { first: number; end: number } {
  if (count === 0 || width <= 0) return { first: 0, end: 0 };
  const first = Math.max(0, Math.floor(scroll / width) - spare);
  const end = Math.min(count, Math.ceil((scroll + Math.max(view, width)) / width) + spare);
  return { first: Math.min(first, end), end };
}
