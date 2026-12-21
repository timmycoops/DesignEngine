// The pit on the Schedule side's Equipment (decision 0131, S6c): what colours each solid of the scheduled table when the
// paths are shown on it, by units, by lines or by order; the blocks a pick or a stroke names; and Across units, a range a
// row and a unit a column. Pure, so the tests run it without the view.

/** What colours the pit: who takes each block, the picked unit's lines, or the order it digs them in. */
export type PitBy = 'units' | 'lines' | 'order';
export const PIT_BY: readonly PitBy[] = ['units', 'lines', 'order'];
export const PIT_WORDS: Record<PitBy, string> = { units: 'Units', lines: 'Lines', order: 'Order' };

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

/** A line's shade, as the path table's line numbers have it: the first line the colour itself, the last 55 % white. */
export const lineShade = (colour: number, k: number, n: number): number => towardWhite(colour, n < 2 ? 0 : (0.55 * k) / (n - 1));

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

/**
 * The pit by a unit's lines: each block on its path in its line's shade, the rest grey; with a row lit (from 1), the
 * other rows' blocks paler, so the lit row's stand out. Blocks with nothing to dig dotted.
 */
export function paintByLines(order: PitOrder, map: PitMap | null, colour: number, lit: number | null): Paint {
  const out = empty();
  const lines = [...new Set(order.line)].sort((a, b) => a - b);
  order.ids.forEach((id, k) => {
    const shade = lineShade(colour, lines.indexOf(order.line[k]), lines.length);
    out.paint.set(id, lit !== null && order.row[k] !== lit ? towardWhite(shade, 0.75) : shade);
  });
  dotNoTask(out, map);
  return out;
}

/**
 * The pit by a unit's order: each block on its path by where it falls, dark first to pale last; while it plays, those
 * after `upTo` pale (in the reach's colour, the unit's). A lit row's blocks alone in colour.
 */
export function paintByOrder(order: PitOrder, map: PitMap | null, lit: number | null, upTo: number | null = null): Paint {
  const out = empty();
  const n = order.order.length ? Math.max(...order.order) : 0;
  order.ids.forEach((id, k) => {
    const at = order.order[k];
    if (upTo !== null && at > upTo) return void out.levelOf.set(id, 1);
    if (lit !== null && order.row[k] !== lit) return void out.levelOf.set(id, 1);
    out.paint.set(id, orderRamp(n < 2 ? 0 : (at - 1) / (n - 1)));
  });
  dotNoTask(out, map);
  return out;
}

function dotNoTask(out: Paint, map: PitMap | null): void {
  if (!map) return;
  map.ids.forEach((id, k) => {
    if (!map.task[k] && !out.paint.has(id) && !out.levelOf.has(id)) out.dotted.add(id);
  });
}

/** The route's solids, in its order: a lit row's alone, or the whole path; while it plays, up to `upTo`. */
export function routeOf(order: PitOrder, lit: number | null, upTo: number | null = null): string[] {
  return order.ids.filter((_, k) => (lit === null || order.row[k] === lit) && (upTo === null || order.order[k] <= upTo));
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
