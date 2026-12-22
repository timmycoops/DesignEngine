// The pit on the Schedule side's Equipment (decision 0131, S6c): what colours each solid of the scheduled table when the
// paths are shown on it, by units, by lines or by order; the blocks a pick or a stroke names; and Across units, a range a
// row and a unit a column. Pure, so the tests run it without the view.

/** What colours the pit: who takes each block, the picked unit's lines, or the order it digs them in. */
export type PitBy = 'units' | 'lines' | 'order' | 'groups';
export const PIT_BY: readonly PitBy[] = ['units', 'lines', 'order', 'groups'];
export const PIT_WORDS: Record<PitBy, string> = { units: 'Units', lines: 'Lines', order: 'Order', groups: 'Groups' };

/** The pit by who takes what, as `schedule_path_map` gives it (only what's read here). */
export interface PitMap {
  ids: readonly string[];
  words: readonly (readonly string[])[];
  to_block: number;
  task: readonly boolean[];
  takers: readonly (readonly number[])[];
}

/** A unit's path in its order, as `schedule_path_order` gives it (only what's read here). */
export interface PitOrder {
  ids: readonly string[];
  order: readonly number[];
  line: readonly number[];
  row: readonly (number | null)[];
}

/** Solids each in their own colour, solids lit strong (2) or pale (1) in one colour, and blocks with nothing to dig. */
export interface Paint {
  paint: Map<string, number>;
  levelOf: Map<string, number>;
  dotted: Set<string>;
}

const empty = (): Paint => ({ paint: new Map(), levelOf: new Map(), dotted: new Set() });

/** Mixes a colour toward white by `share` (0 none, 1 white). */
export function towardWhite(hex: number, share: number): number {
  const s = Math.max(0, Math.min(1, share));
  const ch = (shift: number) => Math.round(((hex >> shift) & 255) * (1 - s) + 255 * s);
  return (ch(16) << 16) | (ch(8) << 8) | ch(0);
}

/** A line's shade: the first line the colour itself, the last 55 % white (the order's play pales blocks this way). */
export const lineShade = (colour: number, k: number, n: number): number => towardWhite(colour, n < 2 ? 0 : (0.55 * k) / (n - 1));

/**
 * A line's own colour (Equipment screen plan, decision 4): eight that colour-blind eyes tell apart, the path table's line
 * numbers in the same, so a line is found on the pit at a glance; a ninth line takes the first's again.
 */
export const LINE_COLOURS: readonly number[] = [0x2563eb, 0xea580c, 0x16a34a, 0xc026d3, 0x0891b2, 0xca8a04, 0x7c3aed, 0xdc2626];
export const lineColour = (k: number): number => LINE_COLOURS[((k % LINE_COLOURS.length) + LINE_COLOURS.length) % LINE_COLOURS.length];
export const hexOf = (colour: number): string => `#${colour.toString(16).padStart(6, '0')}`;

/** Early dark blue through teal to late pale gold: where a solid falls in a path's order, from 0 (first) to 1 (last). */
export function orderRamp(t: number): number {
  const stops = [0x1e3a8a, 0x0d9488, 0xfcd34d];
  const x = Math.max(0, Math.min(1, t)) * (stops.length - 1);
  const k = Math.min(stops.length - 2, Math.floor(x));
  const f = x - k;
  const ch = (a: number, b: number, shift: number) => Math.round(((a >> shift) & 255) * (1 - f) + ((b >> shift) & 255) * f);
  const [a, b] = [stops[k], stops[k + 1]];
  return (ch(a, b, 16) << 16) | (ch(a, b, 8) << 8) | ch(a, b, 0);
}

/** Charcoal for a block with a task that no path takes: no unit colour is near it. */
export const ON_NO_PATH = 0x1f2937;

/**
 * The pit by units: each block in its first choice's colour (shared blocks too, counted), a block with a task no path
 * takes red, a block with nothing to dig dotted. With `only` (a unit's place in the fleet), its blocks alone in colour,
 * strong where it's first choice and pale where it's after another, the rest grey.
 */
export function paintByUnits(map: PitMap, colours: readonly number[], only: number | null = null): Paint & { shared: number; none: number } {
  const out = { ...empty(), shared: 0, none: 0 };
  map.ids.forEach((id, k) => {
    if (!map.task[k]) return void out.dotted.add(id);
    const takers = map.takers[k];
    if (takers.length === 0) {
      out.none++;
      return void out.paint.set(id, ON_NO_PATH);
    }
    if (takers.length > 1) out.shared++;
    if (only === null) return void out.paint.set(id, colours[takers[0] % colours.length]);
    const at = takers.indexOf(only);
    if (at >= 0) out.levelOf.set(id, at === 0 ? 2 : 1);
  });
  return out;
}

/** The paths rows lit (from 1): one, a line's several, or none, which lights them all. */
type Lit = number | readonly number[] | null;
const isLit = (lit: Lit, row: number | null) => lit === null || (typeof lit === 'number' ? row === lit : row !== null && lit.includes(row));

/**
 * The pit by a unit's lines: each block on its path in its line's own colour (`lines` the unit's line numbers, its
 * table's, so a line is the same colour on the pit and in the table; with none, the path's own), the rest grey; with a
 * row or a line's rows lit (from 1), the other rows' blocks paler, so the lit ones stand out. Blocks with nothing to dig
 * dotted.
 */
export function paintByLines(order: PitOrder, map: PitMap | null, lines: readonly number[], lit: Lit): Paint {
  const out = empty();
  const known = lines.length ? [...lines] : [...new Set(order.line)].sort((a, b) => a - b);
  order.ids.forEach((id, k) => {
    const at = known.indexOf(order.line[k]);
    const colour = lineColour(at < 0 ? known.length : at);
    out.paint.set(id, !isLit(lit, order.row[k]) ? towardWhite(colour, 0.75) : colour);
  });
  dotNoTask(out, map);
  return out;
}

/**
 * The pit by a unit's order: each block on its path by where it falls, dark first to pale last; while it plays, those
 * after `upTo` pale (in the reach's colour, the unit's). A lit row's blocks alone in colour.
 */
export function paintByOrder(order: PitOrder, map: PitMap | null, lit: Lit, upTo: number | null = null): Paint {
  const out = empty();
  const n = order.order.length ? Math.max(...order.order) : 0;
  order.ids.forEach((id, k) => {
    const at = order.order[k];
    if (upTo !== null && at > upTo) return void out.levelOf.set(id, 1);
    if (!isLit(lit, order.row[k])) return void out.levelOf.set(id, 1);
    out.paint.set(id, orderRamp(n < 2 ? 0 : (at - 1) / (n - 1)));
  });
  dotNoTask(out, map);
  return out;
}

/** The groups as the Groups page works them out (only what's read here): the blocks' words, each leaf's block and what's
 *  below it, and a grouping's group and row for each leaf. */
export interface PitGroups {
  blocks: string[][];
  leaf_block: number[];
  horizons: string[];
  leaf_horizon: number[];
}

/**
 * The pit by a grouping of the planner's: each solid in its group's colour (`leaf`, a colour a leaf, -1 where no row of
 * the Groups table fits it), those in no group pale.
 */
export function paintByGroups(map: PitMap, groups: PitGroups, leaf: readonly number[], colours: readonly number[]): Paint & { left: number } {
  const key = (block: readonly string[], below: string) => `${block.join('\u0001')}\u0002${below}`;
  const at = new Map<string, number>();
  groups.leaf_block.forEach((b, l) => at.set(key(groups.blocks[b], groups.horizons[groups.leaf_horizon[l]]), l));
  const out = { ...empty(), left: 0 };
  map.ids.forEach((id, k) => {
    const l = at.get(key(map.words[k].slice(0, map.to_block), map.words[k].slice(map.to_block).filter(Boolean).join(' › ')));
    const colour = l === undefined ? -1 : leaf[l];
    if (colour >= 0) return void out.paint.set(id, colours[colour % colours.length]);
    out.left++;
    out.paint.set(id, 0xd4d4d8);
  });
  return out;
}

/** The picked solids' words down to the table's last level, once each in the order picked: a horizon a solid. */
export function leavesPicked(map: PitMap, picked: readonly string[]): string[][] {
  const at = new Map(map.ids.map((id, k) => [id, k]));
  const out = new Map<string, string[]>();
  for (const id of picked) {
    const k = at.get(id);
    if (k !== undefined) out.set(map.words[k].join('\u0001').toLowerCase(), [...map.words[k]]);
  }
  return [...out.values()];
}

function dotNoTask(out: Paint, map: PitMap | null): void {
  if (!map) return;
  map.ids.forEach((id, k) => {
    if (!map.task[k] && !out.paint.has(id) && !out.levelOf.has(id)) out.dotted.add(id);
  });
}

/** The route's solids, in its order: a lit row's alone, or the whole path; while it plays, up to `upTo`. */
export function routeOf(order: PitOrder, lit: Lit, upTo: number | null = null): string[] {
  return order.ids.filter((_, k) => isLit(lit, order.row[k]) && (upTo === null || order.order[k] <= upTo));
}

/** The blocks picked solids are, each its words down to its block, once each in the order picked; solids not of the
 *  table left out. */
export function blocksPicked(map: PitMap, picked: readonly string[]): string[][] {
  const at = new Map(map.ids.map((id, k) => [id, k]));
  const seen = new Set<string>();
  const out: string[][] = [];
  for (const id of picked) {
    const k = at.get(id);
    if (k === undefined) continue;
    const words = map.words[k].slice(0, map.to_block);
    const key = words.join('\u0001').toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push([...words]);
  }
  return out;
}

/**
 * A stroke on the pit with a line picked (decision 6): each block stroked comes off the line if the line takes it (any
 * of its solids `kept`), and goes on if it doesn't.
 */
export function strokeOn(map: PitMap, stroked: readonly string[], kept: ReadonlySet<string>): { putOn: string[][]; takeOff: string[][] } {
  const blockOf = (words: readonly string[]) => words.slice(0, map.to_block).join('\u0001').toLowerCase();
  const keptBlocks = new Set<string>();
  map.ids.forEach((id, k) => {
    if (kept.has(id)) keptBlocks.add(blockOf(map.words[k]));
  });
  const putOn: string[][] = [];
  const takeOff: string[][] = [];
  for (const words of blocksPicked(map, stroked)) (keptBlocks.has(blockOf(words)) ? takeOff : putOn).push(words);
  return { putOn, takeOff };
}

/** A line of a path, as the paths view has it (only what's read here). */
export interface AcrossLine {
  row: number;
  who: string;
  line: number;
  process: string;
  place_said: string;
}

/** Across units (decision 12): a range a row (by process, in the order first written), a unit or class a column. */
export interface Across {
  columns: string[];
  rows: { process: string; place: string; cells: { line: number; row: number }[][] }[];
}

/** Across units from the paths' lines, its columns the fleet's units then any class a line names, in that order. */
export function acrossUnits(lines: readonly AcrossLine[], units: readonly string[]): Across {
  const low = (w: string) => w.trim().toLowerCase();
  const columns = [...units];
  for (const l of lines) if (!columns.some((c) => low(c) === low(l.who))) columns.push(l.who);
  const rows: Across['rows'] = [];
  for (const l of lines) {
    const place = l.place_said.trim() || 'everywhere';
    let row = rows.find((r) => low(r.process) === low(l.process) && low(r.place) === low(place));
    if (!row) {
      row = { process: l.process, place, cells: columns.map(() => []) };
      rows.push(row);
    }
    row.cells[columns.findIndex((c) => low(c) === low(l.who))].push({ line: l.line, row: l.row });
  }
  rows.sort((a, b) => (low(a.process) < low(b.process) ? -1 : low(a.process) > low(b.process) ? 1 : 0));
  return { columns, rows };
}

/** A name on the pit (Equipment screen plan, decision 3): a strip's, a block's, or a block's line or place in the order. */
export interface PitLabel {
  text: string;
  /** Mine grid coordinates: in plan where it stands, at the top of what it names. */
  at: readonly [number, number, number];
  kind: 'strip' | 'block' | 'line';
  /** Its place among labels of its kind in its pit, so labels thin out evenly when blocks are small on screen. */
  step: number;
}

/** The pit's solids with their places, as `schedule_path_map` gives them (only what's read here). */
export interface PitPlaces {
  ids: readonly string[];
  words: readonly (readonly string[])[];
  to_block: number;
  at: readonly (readonly number[])[];
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
const natural = (a: string, b: string) => collator.compare(a, b);

interface BlockAt {
  name: string;
  x: number;
  y: number;
  z: number;
}

/** From `a` away from `b`, a unit vector in plan; `fallback` where they're on top of each other. */
function away(a: BlockAt, b: BlockAt | undefined, fallback: [number, number]): [number, number, number] {
  if (!b) return [...fallback, 0];
  const [dx, dy] = [a.x - b.x, a.y - b.y];
  const d = Math.hypot(dx, dy);
  return d > 1e-9 ? [dx / d, dy / d, d] : [...fallback, 0];
}

/**
 * Strips and blocks named on the pit: each strip's name beyond its first block (the block that sorts first), away from
 * its second; each block's name beside the strip that sorts first in its pit, away from the next strip, as a plan's
 * margins have them; `spacing` the usual distance between blocks along a strip, to say how big a block is on screen.
 * The levels above a strip name its pit, each pit labelled on its own; a table with no strip level names no strip.
 */
export function pitLabels(map: PitPlaces): { labels: PitLabel[]; spacing: number } {
  const tb = map.to_block;
  if (tb < 1 || map.ids.length === 0) return { labels: [], spacing: 0 };
  // Each block's middle in plan and the top of its solids, by pit and strip.
  const blocks = new Map<string, { pit: string; strip: string; sum: [number, number, number]; z: number; name: string }>();
  map.ids.forEach((_, k) => {
    const w = map.words[k];
    const p = map.at[k];
    if (!w || !p || w.length < tb) return;
    const key = w.slice(0, tb).join('\u0001');
    const b = blocks.get(key) ?? { pit: w.slice(0, Math.max(0, tb - 2)).join('\u0001'), strip: tb >= 2 ? w[tb - 2] : '', sum: [0, 0, 0], z: -Infinity, name: w[tb - 1] };
    b.sum[0] += p[0];
    b.sum[1] += p[1];
    b.sum[2] += 1;
    b.z = Math.max(b.z, p[2]);
    blocks.set(key, b);
  });
  const pits = new Map<string, Map<string, BlockAt[]>>();
  for (const b of blocks.values()) {
    const strips = pits.get(b.pit) ?? new Map<string, BlockAt[]>();
    const list = strips.get(b.strip) ?? [];
    list.push({ name: b.name, x: b.sum[0] / b.sum[2], y: b.sum[1] / b.sum[2], z: b.z });
    strips.set(b.strip, list);
    pits.set(b.pit, strips);
  }
  // The usual distance between blocks along a strip.
  const gaps: number[] = [];
  for (const strips of pits.values())
    for (const list of strips.values()) {
      list.sort((a, b) => natural(a.name, b.name));
      for (let i = 1; i < list.length; i++) gaps.push(Math.hypot(list[i].x - list[i - 1].x, list[i].y - list[i - 1].y));
    }
  gaps.sort((a, b) => a - b);
  const spacing = gaps.length ? gaps[Math.floor(gaps.length / 2)] : 0;
  const labels: PitLabel[] = [];
  if (tb < 2) return { labels, spacing };
  for (const strips of pits.values()) {
    const names = [...strips.keys()].sort(natural);
    names.forEach((strip, step) => {
      const list = strips.get(strip) ?? [];
      const [first, second] = list;
      if (!first) return;
      const [dx, dy, d] = away(first, second, [0, 1]);
      const by = (d || spacing || 10) * 0.85;
      labels.push({ text: strip, at: [first.x + dx * by, first.y + dy * by, first.z], kind: 'strip', step });
    });
    const [s0, s1] = names.map((n) => strips.get(n) ?? []);
    (s0 ?? []).forEach((b, step) => {
      const partner = s1?.find((o) => natural(o.name, b.name) === 0) ?? s1?.reduce<BlockAt | undefined>((best, o) => (!best || Math.hypot(o.x - b.x, o.y - b.y) < Math.hypot(best.x - b.x, best.y - b.y) ? o : best), undefined);
      const [dx, dy, d] = away(b, partner, [-1, 0]);
      const by = Math.min(d || spacing || 10, (spacing || d || 10) * 1.5) * 0.8;
      labels.push({ text: b.name, at: [b.x + dx * by, b.y + dy * by, b.z], kind: 'block', step });
    });
  }
  return { labels, spacing };
}

/** More line names than this at once and they're left off: the colours say it at that scale. */
export const MOST_LINE_LABELS = 1500;

/**
 * Each block on a unit's path named by its line (`lines`) or its place in the order (`order`); a block whose solids lie
 * one over another (seams) named once, by its first. None where there'd be more than `MOST_LINE_LABELS`: a path over a
 * large mine names 70,000, and making them only to hide them held the page up for 15 s each time the side was shown.
 */
export function lineLabels(order: PitOrder & { at: readonly (readonly number[])[] }, by: 'lines' | 'order'): PitLabel[] {
  const seen = new Set<string>();
  const out: PitLabel[] = [];
  order.ids.forEach((_, k) => {
    const p = order.at[k];
    if (!p) return;
    const key = `${Math.round(p[0] * 10)},${Math.round(p[1] * 10)}`;
    if (seen.has(key)) return;
    seen.add(key);
    if (seen.size > MOST_LINE_LABELS) return;
    const n = by === 'lines' ? order.line[k] : order.order[k];
    out.push({ text: Number.isInteger(n) ? String(n) : n.toFixed(1), at: [p[0], p[1], p[2]], kind: 'line', step: out.length });
  });
  return seen.size > MOST_LINE_LABELS ? [] : out;
}

/** What the paths cover of a process as bars (Equipment screen plan, decision 7): only what's read here. */
export interface CoverOf {
  units: readonly { unit: string; process: string; tasks: number; hours: number }[];
  processes: readonly { process: string; open: boolean; shared: number; gap: number }[];
}

/** A process's bars: each unit's tasks and hours on its path, those shared, those on no path, and the longest bar. */
export interface CoverBars {
  process: string;
  open: boolean;
  units: { unit: string; tasks: number; hours: number }[];
  shared: number;
  gap: number;
  most: number;
}

/** The bars a process, in the processes' order, each unit in the order the paths view lists it. */
export function coverBars(cover: CoverOf): CoverBars[] {
  const low = (w: string) => w.trim().toLowerCase();
  return cover.processes.map((p) => {
    const units = cover.units.filter((u) => low(u.process) === low(p.process) && u.tasks > 0).map((u) => ({ unit: u.unit, tasks: u.tasks, hours: u.hours }));
    const most = Math.max(1, p.shared, p.gap, ...units.map((u) => u.tasks));
    return { process: p.process, open: p.open, units, shared: p.shared, gap: p.gap, most };
  });
}
