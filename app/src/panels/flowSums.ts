/**
 * The coal's way from the pit to the trains, for the Blend page's Flow sheet (decision 0135, CB5), kept free of React: its
 * boxes and the tonnes between them over a period or the run, where each is drawn, and a picked box's figures. Every tonne is
 * one the engine wrote; only sums, differences and words are made here.
 */
import type { BlendView } from '@/bridge';
import { type BlendSum, campaignsOf, qualityIn, qualityText, setTo, sumOf } from './blendSums.ts';
import { overRoom, pilesOf, type PileSum, runSum } from './runSums.ts';
import { kt } from './format.ts';

/** Under a tonne is a solver's rounding. */
const EMPTY = 1;
/** More of a kind than this and the smallest are drawn as one. */
const MOST = 8;
const alike = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

export type FlowKind = 'coal' | 'pile' | 'plant' | 'past' | 'product' | 'rejects' | 'trains';
export interface FlowBox {
  /** Its kind and name, the same whichever period is on show. */
  id: string;
  kind: FlowKind;
  name: string;
  /** Which column it's in. */
  stage: number;
  /** The more of what went in and what came out. */
  tonnes: number;
  /** What's left on it at the end; none where it's not a pile. */
  left: number | null;
  /** Its product's place among the products. */
  product: number | null;
  /** The sources or feed groups in it: more than one where the smallest are drawn as one. */
  members: string[];
}
export interface FlowLink {
  from: string;
  to: string;
  tonnes: number;
  product: number | null;
}
export interface Flow {
  /** What each column is. */
  stages: string[];
  boxes: FlowBox[];
  links: FlowLink[];
}

/** Which box each name is drawn in: its own, or the smallest of too many together. */
function folded(all: readonly { name: string; tonnes: number }[]): Map<string, string> {
  if (all.length <= MOST) return new Map(all.map((x) => [x.name, x.name]));
  const kept = new Set([...all].sort((a, b) => b.tonnes - a.tonnes).slice(0, MOST - 1).map((x) => x.name));
  return new Map(all.map((x) => [x.name, kept.has(x.name) ? x.name : `${all.length - kept.size} others`]));
}

interface GroupSum {
  name: string;
  into: number;
  /** Off its pile: washed, or sold past the plant. */
  out: number;
  end: number | null;
}
/** Each feed group's coal over a period or the run: by its pile where the plant has a feed rate, else what was dug of it. */
function groupsIn(view: BlendView, at: number | null, sum: BlendSum): GroupSum[] {
  if (view.rated) return pilesOf(view, at, 'ROM').map((p) => ({ name: p.name, into: p.into, out: p.out, end: p.end }));
  const out: GroupSum[] = [];
  for (const c of sum.coal) {
    const name = c.plan?.group ?? c.source;
    let g = out.find((x) => x.name === name);
    if (!g) out.push((g = { name, into: 0, out: 0, end: null }));
    g.into += c.tonnes;
    g.out += c.tonnes - (c.plan?.not_placed ?? 0);
  }
  return out;
}

/** What's made of each product, and how much of it by campaigns: the rest was sold past the plant. */
function madeIn(view: BlendView, at: number | null, sum: BlendSum) {
  const lots = campaignsOf(view, at).flatMap((c) => c.lots);
  return view.products.map((p, k) => {
    const made = sum.made[k].plan?.tonnes ?? sum.made[k].tonnes;
    const washed = view.planned ? lots.filter((l) => l.product === p.name).reduce((a, l) => a + l.tonnes, 0) : made;
    return { name: p.name, made, washed, past: made - washed > EMPTY ? made - washed : 0 };
  });
}

/** The coal over a period or the run: dug, on to its piles, washed, made and railed. With no feed rate nothing waits, so it
 * ends at what's made; with no plant it's the ideal, and what is washed and what's sold past the plant aren't told apart. */
export function flowOf(view: BlendView, at: number | null): Flow {
  const sum = sumOf(view, at);
  const whole = at === null ? sum : sumOf(view, null);
  const boxes: FlowBox[] = [];
  const links: FlowLink[] = [];
  const box = (kind: FlowKind, name: string, stage: number, tonnes: number, more: Partial<FlowBox> = {}) => {
    const id = kind === 'plant' || kind === 'past' || kind === 'rejects' || kind === 'trains' ? kind : `${kind}:${name}`;
    const have = boxes.find((b) => b.id === id);
    if (!have) boxes.push({ id, kind, name: name || 'The coal', stage, tonnes, left: null, product: null, members: [], ...more });
    else {
      have.tonnes += tonnes;
      have.left = have.left === null ? (more.left ?? null) : have.left + (more.left ?? 0);
      have.members.push(...(more.members ?? []));
    }
    return id;
  };
  const link = (from: string, to: string, tonnes: number, product: number | null = null) => {
    if (tonnes <= EMPTY) return;
    const have = links.find((l) => l.from === from && l.to === to);
    if (have) have.tonnes += tonnes;
    else links.push({ from, to, tonnes, product });
  };

  const sources = folded(whole.coal.map((c) => ({ name: c.source, tonnes: c.tonnes })));
  const coal = (source: string) => sources.get(source) ?? source;
  const made = madeIn(view, at, sum);
  const washes = view.planned ? 2 : 1;
  const makes = washes + 1;
  let [fed, past] = [0, 0];
  if (!view.planned) {
    for (const c of sum.coal) {
      const id = box('coal', coal(c.source), 0, c.tonnes, { members: [c.source] });
      link(id, 'plant', c.tonnes - c.not_placed);
      fed += c.tonnes - c.not_placed;
    }
  } else {
    const inAll = new Map<string, number>();
    for (const c of whole.coal) inAll.set(c.plan?.group ?? c.source, (inAll.get(c.plan?.group ?? c.source) ?? 0) + c.tonnes);
    const groups = folded([...inAll].map(([name, tonnes]) => ({ name, tonnes })));
    const pile = (group: string) => `pile:${groups.get(group) ?? group}`;
    for (const c of sum.coal) if (c.tonnes > 0) link(box('coal', coal(c.source), 0, c.tonnes, { members: [c.source] }), pile(c.plan?.group ?? c.source), c.tonnes);
    const ran = campaignsOf(view, at);
    for (const g of groupsIn(view, at, sum)) {
      const washed = ran.filter((c) => c.group === g.name).reduce((a, c) => a + c.fed, 0);
      const id = box('pile', groups.get(g.name) ?? g.name, 1, Math.max(g.into, g.out), { left: g.end, members: [g.name] });
      link(id, 'plant', washed);
      link(id, 'past', g.out - washed);
      fed += washed;
      past += g.out - washed > EMPTY ? g.out - washed : 0;
    }
  }
  const rejects = sum.plan?.rejects ?? sum.rejects;
  box('plant', 'Plant', washes, Math.max(fed, made.reduce((a, m) => a + m.made - m.past, 0) + rejects));
  if (past > EMPTY) box('past', 'Past the plant', washes, Math.max(past, made.reduce((a, m) => a + m.past, 0)));
  const piles = view.rated ? pilesOf(view, at, 'Product') : [];
  let railed = 0;
  made.forEach((m, k) => {
    const p = piles.find((x) => x.name === m.name);
    const id = box('product', m.name, makes, Math.max(m.made, p?.out ?? 0), { product: k, left: p?.end ?? null });
    link('plant', id, m.made - m.past, k);
    link('past', id, m.past, k);
    if (p) link(id, 'trains', p.out, k);
    railed += p?.out ?? 0;
  });
  link('plant', box('rejects', 'Rejects', makes, rejects), rejects);
  if (view.rated) box('trains', 'Trains', makes + 1, railed);
  // One with nothing in, out or on it isn't drawn; the plant always is.
  const shown = boxes.filter((b) => b.kind === 'plant' || b.tonnes > EMPTY || (b.left ?? 0) > EMPTY);
  const has = new Set(shown.map((b) => b.id));
  const stages = ['Dug', ...(view.planned ? [view.rated ? 'ROM piles' : 'Feed groups'] : []), 'Washed', 'Made', ...(view.rated ? ['Railed'] : [])];
  return { stages, boxes: shown, links: links.filter((l) => has.has(l.from) && has.has(l.to)) };
}

// ---- Drawn ---------------------------------------------------------------------------------------------------------------

export interface FlowDrawn {
  width: number;
  height: number;
  /** Pixels a tonne. */
  scale: number;
  /** Where each column's boxes are, by their middles. */
  stages: number[];
  boxes: (FlowBox & { x: number; y: number; high: number })[];
  links: (FlowLink & { path: string; wide: number })[];
}
export const BOX = 13;
const HEAD = 46;
/** Room for a box's name and tonnes beside it. */
const GAP = 24;
/** The most tonnes and the most boxes in any column. */
export interface FlowSize {
  tonnes: number;
  boxes: number;
}
export function sizeOf(flows: readonly Flow[]): FlowSize {
  const columns = flows.flatMap((f) => f.stages.map((_, s) => f.boxes.filter((b) => b.stage === s)));
  return { tonnes: Math.max(1, ...columns.map((c) => c.reduce((a, b) => a + b.tonnes, 0))), boxes: Math.max(1, ...columns.map((c) => c.length)) };
}
/** Drawn across a width: a box's height and a ribbon's are its tonnes, all to one scale, which `size` sets: every period's
 * together, so one is as tall as another only where it moved as much. */
export function drawFlow(flow: Flow, width: number, size: FlowSize): FlowDrawn {
  const last = flow.stages.length - 1;
  const [first, end] = [92, width - 96];
  const stages = flow.stages.map((_, s) => first + ((end - first) * s) / last);
  const rows = flow.stages.map((_, s) => flow.boxes.filter((b) => b.stage === s));
  const most = size.boxes;
  const tall = Math.max(380, most * 48);
  const scale = (tall - GAP * (most - 1) - 3 * most) / size.tonnes;
  const boxes = rows.flatMap((row, s) => {
    const high = row.map((b) => Math.max(3, b.tonnes * scale));
    let y = HEAD + (tall - high.reduce((a, h) => a + h, 0) - GAP * (row.length - 1)) / 2;
    return row.map((b, n) => {
      const at = { ...b, x: stages[s] - BOX / 2, y, high: high[n] };
      y += high[n] + GAP;
      return at;
    });
  });
  const place = new Map(boxes.map((b, n) => [b.id, { b, n, out: b.y, in: b.y }]));
  const order = (id: string) => place.get(id)?.n ?? 0;
  const links = [...flow.links]
    .sort((a, b) => order(a.from) - order(b.from) || order(a.to) - order(b.to))
    .flatMap((l) => {
      const [a, b] = [place.get(l.from), place.get(l.to)];
      if (!a || !b) return [];
      const wide = Math.max(1, l.tonnes * scale);
      const [x0, x1, y0, y1] = [a.b.x + BOX, b.b.x, a.out, b.in];
      a.out += wide;
      b.in += wide;
      const m = (x0 + x1) / 2;
      const n = (v: number) => v.toFixed(1);
      // Its two edges are the same curve, its width apart.
      return [{ ...l, wide, path: `M${n(x0)} ${n(y0)}C${n(m)} ${n(y0)} ${n(m)} ${n(y1)} ${n(x1)} ${n(y1)}L${n(x1)} ${n(y1 + wide)}C${n(m)} ${n(y1 + wide)} ${n(m)} ${n(y0 + wide)} ${n(x0)} ${n(y0 + wide)}Z` }];
    });
  return { width, height: HEAD + tall + 22, scale, stages, boxes, links };
}
/** What's said by a box: a pile what's left on it, the plant what it washed, any other its tonnes. */
export const boxWords = (b: FlowBox, flow: Flow): string =>
  b.left !== null ? (b.left > EMPTY ? `${kt(b.left)} left` : 'empty') : b.kind === 'plant' ? `${kt(flow.links.filter((l) => l.to === 'plant').reduce((a, l) => a + l.tonnes, 0))} washed` : kt(b.tonnes);

// ---- A picked box ----------------------------------------------------------------------------------------------------------

export interface Fact {
  words: string;
  value: string;
  /** The product it's of, for its colour. */
  product?: number;
  /** Something to look at: more on a pile than it holds. */
  over?: boolean;
}
const pc = (part: number, of: number) => (of > 0 ? `${Math.round((100 * part) / of)} %` : '–');
const limitWords = (s: { least: number | null; most: number | null } | undefined) => {
  const [least, most] = [s?.least ?? null, s?.most ?? null];
  return least !== null && most !== null ? ` (${least} to ${most})` : most !== null ? ` (at most ${most})` : least !== null ? ` (at least ${least})` : '';
};

/** A box's figures over the period or the run on show. */
export function factsOf(view: BlendView, at: number | null, box: FlowBox): Fact[] {
  const sum = sumOf(view, at);
  const run = runSum(view, at);
  const ran = campaignsOf(view, at);
  const washed = view.planned ? ran.reduce((a, c) => a + c.fed, 0) : sum.total - sum.notPlaced;
  const made = madeIn(view, at, sum);
  const pastAny = made.some((m) => m.past > 0);
  const line = (words: string, t: number, more: Partial<Fact> = {}): Fact => ({ words, value: kt(t), ...more });
  const intoOf = (c: (typeof sum.coal)[number], k: number) => (c.plan ? c.plan.into[k] : c.into[k]) ?? 0;
  const fromSeams = (of: (c: (typeof sum.coal)[number]) => number) => sum.coal.filter((c) => of(c) > EMPTY).map((c) => line(`From ${c.source}`, of(c)));
  const pile = (p: PileSum | undefined, into: string, out: string) =>
    p ? [line('On it at the start', p.start), line(into, p.into), line(out, p.out), line('Left on it', p.end, { over: overRoom(p.end, p.room) }), ...(at === null ? [line('The most on it', p.most, { over: overRoom(p.most, p.room) })] : []), ...(p.room === null ? [] : [line('Room for', p.room)])] : [];

  if (box.kind === 'coal') {
    const coal = sum.coal.filter((c) => box.members.includes(c.source));
    const add = (of: (c: (typeof coal)[number]) => number) => coal.reduce((a, c) => a + of(c), 0);
    const [dug, start, end] = [add((c) => c.tonnes), add((c) => c.plan?.start ?? 0), add((c) => c.plan?.end ?? 0)];
    const used = pastAny ? 'Washed, or sold past the plant' : 'Washed';
    const lines = view.rated
      ? [line('On its pile at the start', start), line('Dug', dug), line(used, start + dug - end), line('Left on its pile', end)]
      : [line('Dug', dug), line(used, dug - add((c) => c.plan?.not_placed ?? c.not_placed)), line('Not placed', add((c) => c.plan?.not_placed ?? c.not_placed))];
    const goes = view.products.flatMap((p, k) => (add((c) => intoOf(c, k)) > EMPTY ? [line(`${p.name} made of it`, add((c) => intoOf(c, k)), { product: k })] : []));
    return [...lines, ...goes, line('Rejects', add((c) => c.plan?.rejects ?? c.rejects)), ...(coal.length > 1 ? coal.map((c) => line(`${c.source}, dug`, c.tonnes)) : [])];
  }
  if (box.kind === 'pile') {
    if (box.members.length === 1 && view.rated) return pile(pilesOf(view, at, 'ROM').find((p) => p.name === box.members[0]), 'Dug on to it', 'Taken off it');
    const groups = groupsIn(view, at, sum).filter((g) => box.members.includes(g.name));
    const add = (of: (g: GroupSum) => number) => groups.reduce((a, g) => a + of(g), 0);
    return [line('Dug', add((g) => g.into)), line('Taken', add((g) => g.out)), ...(view.rated ? [line('Left on them', add((g) => g.end ?? 0))] : []), ...(groups.length > 1 ? groups.map((g) => line(`${g.name}, taken`, g.out)) : [])];
  }
  if (box.kind === 'plant') {
    const sets = new Map<string, { fed: number; n: number }>();
    for (const c of ran) sets.set(setTo(c), { fed: (sets.get(setTo(c))?.fed ?? 0) + c.fed, n: (sets.get(setTo(c))?.n ?? 0) + 1 });
    return [
      line('Washed', washed),
      ...(run ? [line('The most its hours allow', run.could), { words: 'Hours used', value: run.used === null ? '–' : `${Math.round(run.used)} %` }] : []),
      { words: 'Product from what it washed', value: pc(made.reduce((a, m) => a + m.made - m.past, 0), washed) },
      ...[...sets].sort((a, b) => b[1].fed - a[1].fed).map(([set, { fed, n }]) => ({ words: `At ${set}`, value: `${kt(fed)}, ${n} campaign${n === 1 ? '' : 's'}` })),
    ];
  }
  if (box.kind === 'past') return made.flatMap((m, k) => (m.past > 0 ? [line(m.name, m.past, { product: k })] : []));
  if (box.kind === 'product' && box.product !== null) {
    const k = box.product;
    const m = sum.made[k];
    const [qualities, all] = [m.plan?.qualities ?? m.qualities, made[k]];
    return [
      ...(view.rated ? pile(pilesOf(view, at, 'Product').find((p) => p.name === box.name), 'Made', 'Railed') : [line('Made', all.made)]),
      ...(all.past > 0 ? [line('Of it, sold past the plant', all.past)] : []),
      ...(all.made > EMPTY
        ? view.qualities.map((q, n) => ({ words: `${qualityIn(q.name).charAt(0).toUpperCase()}${qualityIn(q.name).slice(1)}${limitWords(view.products[k].specs.find((s) => alike(s.quality, q.name)))}`, value: qualityText(q.name, qualities[n] ?? null) }))
        : []),
      ...fromSeams((c) => intoOf(c, k)),
    ];
  }
  if (box.kind === 'rejects') return [line('Rejects', box.tonnes), { words: 'Of what was washed', value: pc(box.tonnes, washed) }, ...fromSeams((c) => c.plan?.rejects ?? c.rejects)];
  const products = view.rated ? pilesOf(view, at, 'Product') : [];
  const trains = (at === null ? view.periods : [view.periods[at]]).flatMap((p) => (p?.run ? [p.run.trains] : []));
  const given = trains.length > 0 && trains.every((t) => t !== null);
  return [...products.flatMap((p) => (p.out > EMPTY ? [line(p.name, p.out, { product: view.products.findIndex((x) => x.name === p.name) })] : [])), line('Railed in all', products.reduce((a, p) => a + p.out, 0)), ...(given ? [line('The most the trains take', trains.reduce((a, t) => (a ?? 0) + (t ?? 0), 0) as number)] : [])];
}

const HELD: Record<string, string> = {
  Hours: 'The plant ran every hour it had, so its hours set what was made.',
  Coal: 'The plant washed all it could make product of, then waited for coal.',
  Trains: 'Product piles were full and waiting for trains, so the plant stopped short.',
  Kept: "The plant had hours to spare and kept coal for later, when it's worth more.",
};
/** What held the plant back in one period; nothing where it has no feed rate or wasn't running yet. */
export const heldWords = (view: BlendView, at: number): string => HELD[view.periods[at]?.run?.held ?? ''] ?? '';
