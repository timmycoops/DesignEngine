// The Groups card's plan (decision 0122, D2c), the parts with no screen: which leaf each block shows, each group's colour,
// the blocks in plan (or a strip-by-block grid where the table has no solids), what a block's groups say, the blocks a
// box picks, and the parameter columns a setup cell may name. Run with `pnpm test` (tests/scheduleGroups.test.mjs).
import type { GroupingView, ParamTableView, ScheduleGroupsView } from '../bridge';

/** Made groups (every, length, split lines) take these many colours in turn along a strip, a strip starting one on. */
export const MADE_COLOURS = 8;
/** Named groups take a colour each, up to this many, then again from the first. */
export const MOST_NAMED = 12;
/** The order made groups take the colours in, so two groups side by side are far apart on the ramp. */
const SPREAD = [0, 4, 1, 5, 2, 6, 3, 7];

/** The setup cells a parameter's column may fill, and how one is written: `Area settings › n`. */
export const paramCell = (table: string, column: string) => `${table} › ${column}`;

/** Every parameter column a setup cell may name, numbers only where asked (a lag, a count), words too (a hold date). */
export function paramColumns(params: ParamTableView[], numbersOnly: boolean): string[] {
  return params.flatMap((p) => p.columns.filter((c) => !numbersOnly || c.numbers).map((c) => paramCell(p.name, c.name)));
}

/** Each block's strip, as a key, and its place along the strip (from 0), in the table's order. */
export function stripsOf(view: ScheduleGroupsView): { strip: number[]; along: number[]; strips: string[] } {
  const at = new Map<string, number>();
  const strips: string[] = [];
  const count: number[] = [];
  const strip: number[] = [];
  const along: number[] = [];
  for (const b of view.blocks) {
    const key = b.slice(0, view.strip + 1).join(' › ');
    let s = at.get(key);
    if (s === undefined) {
      s = strips.length;
      at.set(key, s);
      strips.push(key);
      count.push(0);
    }
    strip.push(s);
    along.push(count[s]++);
  }
  return { strip, along, strips };
}

/** The leaf each block shows: its first leaf at the horizon picked (`null`, any), or none (-1). */
export function shownLeaves(view: ScheduleGroupsView, horizon: number | null): number[] {
  const out = new Array<number>(view.blocks.length).fill(-1);
  view.leaf_block.forEach((b, leaf) => {
    if (out[b] === -1 && (horizon === null || view.leaf_horizon[leaf] === horizon)) out[b] = leaf;
  });
  return out;
}

export interface Colouring {
  /** Each leaf's colour, from 0; -1 where it's left to its block (no row fits). */
  leaf: number[];
  /** How many colours: the ramp is cut in this many bands. */
  count: number;
  /** What each colour is, for the legend: a named group, or for made groups how many there are. */
  legend: { name: string; colour: number; leaves: number }[];
  left: number;
  said: string;
}

/**
 * A grouping's colours: a named group a colour each, in the order its groups are first met; made groups (a word a
 * strip) a colour each in turn along the strip, each strip starting one on, so neighbours differ across strips too.
 */
export function colouring(view: ScheduleGroupsView, g: GroupingView): Colouring {
  const leaf = new Array<number>(g.leaf_group.length).fill(-1);
  const left = g.leaf_row.filter((r) => r === 0).length;
  if (!g.made) {
    const count = Math.max(1, Math.min(MOST_NAMED, g.groups.length));
    const leaves = new Array<number>(g.groups.length).fill(0);
    g.leaf_group.forEach((k, i) => {
      if (g.leaf_row[i] === 0) return;
      leaf[i] = k % count;
      leaves[k]++;
    });
    const legend = g.groups.map((name, k) => ({ name, colour: k % count, leaves: leaves[k] })).filter((x) => x.leaves > 0);
    return { leaf, count, legend, left, said: `${legend.length} group${legend.length === 1 ? '' : 's'}${left ? `, ${left} leaves left to their block` : ''}` };
  }
  // Made groups: their place along their strip, from each group's first block.
  const { strip, along } = stripsOf(view);
  const first = new Map<string, number>();
  g.leaf_group.forEach((k, i) => {
    if (g.leaf_row[i] === 0) return;
    const b = view.leaf_block[i];
    const key = `${strip[b]}|${k}`;
    if (!first.has(key) || along[b] < (first.get(key) as number)) first.set(key, along[b]);
  });
  const ordinal = new Map<string, number>();
  const byStrip = new Map<number, [string, number][]>();
  for (const [key, at] of first) {
    const s = Number(key.split('|')[0]);
    byStrip.set(s, [...(byStrip.get(s) ?? []), [key, at]]);
  }
  for (const [s, list] of byStrip) list.sort((a, b) => a[1] - b[1]).forEach(([key], k) => ordinal.set(key, (k + s) % MADE_COLOURS));
  g.leaf_group.forEach((k, i) => {
    if (g.leaf_row[i] === 0) return;
    leaf[i] = SPREAD[ordinal.get(`${strip[view.leaf_block[i]]}|${k}`) ?? 0];
  });
  const strips = byStrip.size;
  return { leaf, count: MADE_COLOURS, legend: [], left, said: `${first.size} groups over ${strips} strip${strips === 1 ? '' : 's'}${left ? `, ${left} leaves left to their block` : ''}` };
}

export interface PlanBoxes {
  /** Each block's box in plan `[x0, y0, x1, y1]` (y up), or none where it has no solid. */
  boxes: ([number, number, number, number] | null)[];
  /** Whether the boxes are the blocks' solids in plan, or a grid of strips across and blocks down. */
  inPlan: boolean;
  bounds: [number, number, number, number];
}

/** The blocks to draw: their solids' extents where any block has a solid, else strips across and blocks down. */
export function planBoxes(view: ScheduleGroupsView): PlanBoxes {
  const inPlan = view.extents.some((e) => e !== null);
  let boxes: ([number, number, number, number] | null)[];
  if (inPlan) {
    boxes = view.extents.map((e) => (e ? [e[0], e[1], e[2], e[3]] : null));
  } else {
    const { strip, along } = stripsOf(view);
    boxes = view.blocks.map((_, b) => [strip[b], 0 - along[b] - 1, strip[b] + 1, 0 - along[b]]);
  }
  const shown = boxes.filter((x): x is [number, number, number, number] => x !== null);
  const bounds: [number, number, number, number] = shown.length
    ? [Math.min(...shown.map((x) => x[0])), Math.min(...shown.map((x) => x[1])), Math.max(...shown.map((x) => x[2])), Math.max(...shown.map((x) => x[3]))]
    : [0, 0, 1, 1];
  return { boxes, inPlan, bounds };
}

/** The blocks a box in plan touches. */
export function blocksIn(boxes: PlanBoxes['boxes'], box: [number, number, number, number]): number[] {
  const [x0, y0, x1, y1] = [Math.min(box[0], box[2]), Math.min(box[1], box[3]), Math.max(box[0], box[2]), Math.max(box[1], box[3])];
  const out: number[] = [];
  boxes.forEach((b, k) => {
    if (b && b[0] < x1 && b[2] > x0 && b[1] < y1 && b[3] > y0) out.push(k);
  });
  return out;
}

/** A block in words with its groups, as hovering it says: `S3 › B2 · Area North (row 1) · Mining group B1-B5 (row 3)`. */
export function blockSaid(view: ScheduleGroupsView, block: number, leaf: number): string {
  const name = view.blocks[block].join(' › ');
  if (leaf < 0) return name;
  const horizon = view.horizons[view.leaf_horizon[leaf]];
  const groups = view.groupings.map((g) => (g.leaf_row[leaf] ? `${g.name} ${g.groups[g.leaf_group[leaf]]} (row ${g.leaf_row[leaf]})` : `${g.name}: its own block (no row fits)`));
  return [horizon ? `${name} › ${horizon}` : name, ...groups].join(' · ');
}

/** The strips a pick spans, short: `S3-S5`, or the first and a count. */
export function pickSaid(view: ScheduleGroupsView, picked: number[]): string {
  if (picked.length === 0) return '';
  const strips = [...new Set(picked.map((b) => view.blocks[b][view.strip]))];
  return `${picked.length} block${picked.length === 1 ? '' : 's'} on ${strips.length === 1 ? `strip ${strips[0]}` : `${strips.length} strips (${strips[0]} to ${strips[strips.length - 1]})`}`;
}
