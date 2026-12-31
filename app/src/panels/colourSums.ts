// Colouring solids (decision 0140), the parts with no screen: the lines of what's coloured by what, a legend edited, the
// amounts and words it shows, its chart. Run with `pnpm test` (tests/colourSums.test.mjs).
import type { ColourBy, ColourChoices, ColourRule, Colours, FieldLegend, HiddenRow, LegendRow, LegendView, Material, Rgb, RowKey, SolidColours } from '../bridge';
import { datesSaid } from './format.ts';

/** Which solids a line is for: a layer (none, all of them) and what they hold (none, whatever it is). */
export interface Target {
  on: string | null;
  material: Material | null;
}
export const EVERYTHING: Target = { on: null, material: null };
export const targetOf = (r: ColourRule): Target => ({ on: r.on ?? null, material: r.material ?? null });
export const sameTarget = (a: Target, b: Target) => a.on === b.on && a.material === b.material;

/** The same thing to colour by; whether it's added up over the block, or the date it's at, is how it's read, not what it is. */
export function sameBy(a: ColourBy | null | undefined, b: ColourBy | null | undefined): boolean {
  if (!a || !b) return !a && !b;
  if (a.from === 'solid') return b.from === 'solid' && a.name.toLowerCase() === b.name.toLowerCase();
  if (a.from === 'field') return b.from === 'field' && a.table === b.table && a.column.toLowerCase() === b.column.toLowerCase();
  if (a.from === 'run') return b.from === 'run' && a.schedule === b.schedule && a.what === b.what && (a.level ?? '') === (b.level ?? '');
  return b.from === 'grouping' && a.schedule === b.schedule && a.name.toLowerCase() === b.name.toLowerCase();
}

/** Whether coal and waste each have a line of their own over every layer. */
export const isApart = (rules: readonly ColourRule[]) => rules.some((r) => !r.on && r.material);

/** The lines the card shows: all the solids, or coal and waste apart, then a line a layer. */
export function linesOf(rules: readonly ColourRule[]): { target: Target; by: ColourBy | null }[] {
  const base: Target[] = isApart(rules) ? [{ on: null, material: 'coal' }, { on: null, material: 'waste' }] : [EVERYTHING];
  const at = (t: Target) => ({ target: t, by: rules.find((r) => sameTarget(targetOf(r), t))?.by ?? null });
  return [...base.map(at), ...rules.map(targetOf).filter((t) => !base.some((b) => sameTarget(b, t))).map(at)];
}

/** What a line's solids are coloured by, set. All the solids by nothing is no line; a layer's, or coal's, says its own colour. */
export function withLine(rules: readonly ColourRule[], target: Target, by: ColourBy | null): ColourRule[] {
  const rest = rules.filter((r) => !sameTarget(targetOf(r), target));
  if (!by && sameTarget(target, EVERYTHING)) return rest;
  const line: ColourRule = { ...(target.on ? { on: target.on } : {}), ...(target.material ? { material: target.material } : {}), ...(by ? { by } : {}) };
  const k = rules.findIndex((r) => sameTarget(targetOf(r), target));
  return k < 0 ? [...rest, line] : [...rules.slice(0, k), line, ...rules.slice(k + 1)];
}
export const withoutLine = (rules: readonly ColourRule[], target: Target) => rules.filter((r) => !sameTarget(targetOf(r), target));

/** Coal and waste given a line each, both by what everything was. */
export function setApart(rules: readonly ColourRule[]): ColourRule[] {
  const by = rules.find((r) => !r.on && !r.material)?.by;
  const each = (material: Material): ColourRule => ({ material, ...(by ? { by } : {}) });
  return [each('coal'), each('waste'), ...rules.filter((r) => r.on)];
}
/** One line for everything again, by what coal was, or waste where coal was by nothing. */
export function setTogether(rules: readonly ColourRule[]): ColourRule[] {
  const of = (m: Material) => rules.find((r) => !r.on && r.material === m)?.by;
  const by = of('coal') ?? of('waste');
  return [...(by ? [{ by }] : []), ...rules.filter((r) => r.on)];
}

/** What everything is coloured by, where one thing colours it all. */
export const onlyBy = (rules: readonly ColourRule[]): ColourBy | null => (rules.length === 1 && !rules[0].on && !rules[0].material ? (rules[0].by ?? null) : null);

/** Coal or waste, where a table's column is under a folder of that name. */
export const materialIn = (column: string): Material | null => (['coal', 'waste'] as const).find((m) => column.toLowerCase().split('\\').includes(m)) ?? null;

/** Coloured by something picked where it's met (a table's row): everything by it, or its own half where coal and waste are
 * apart. A layer with a line of its own keeps it. */
export function startBy(rules: readonly ColourRule[], by: ColourBy, material: Material | null): ColourRule[] {
  if (material && isApart(rules)) return withLine(rules, { on: null, material }, by);
  return [{ by }, ...rules.filter((r) => r.on)];
}
export const placesBy = (rules: readonly ColourRule[], by: ColourBy) => rules.flatMap((r, k) => (sameBy(r.by, by) ? [k] : []));

/** Lines put back to their layers' colours; with nothing left coloured, no lines at all. */
export function letGo(rules: readonly ColourRule[], places: readonly number[]): ColourRule[] {
  const next = rules.map((r, k): ColourRule => {
    if (!places.includes(k)) return r;
    const { by: _, ...line } = r;
    return line;
  });
  return next.some((r) => r.by) ? next.filter((r) => r.by || r.on || r.material) : [];
}

/** Which solids lines are for, in a legend's head: Coal, Blocks layer, Waste and Blocks layer coal. A layer says it's one: a layer named Waste isn't all the waste. */
export function whoOf(targets: readonly Target[], layerName: (id: string) => string): string {
  const each = targets.map((t) => {
    const layer = t.on === null ? '' : (layerName(t.on).split('\\').pop() ?? '');
    if (!layer) return t.material === null ? 'Solids' : t.material === 'coal' ? 'Coal' : 'Waste';
    return t.material ? `${layer} layer ${t.material}` : `${layer} layer`;
  });
  return each.length < 3 ? each.join(' and ') : `${each.slice(0, -1).join(', ')} and ${each[each.length - 1]}`;
}

/** A legend's lines read by the block, or each solid by its own leaf. */
export const byBlock = (rules: readonly ColourRule[], places: readonly number[], block: boolean): ColourRule[] =>
  rules.map((r, k) => {
    if (!places.includes(k) || r.by?.from !== 'field') return r;
    const { block: _, ...by } = r.by;
    return { ...r, by: block ? { ...by, block } : by };
  });

/** The date a legend's lines are read at, where they're read at one: the strip ratio left. Blank is before anything is dug. */
export function dateOf(rules: readonly ColourRule[], places: readonly number[]): string | null {
  const by = places.map((k) => rules[k]?.by).find((b) => b?.from === 'run' && b.what === 'ratio_left');
  return by?.from === 'run' ? (by.date ?? '') : null;
}
/** Something to colour by read at a date, if it's read at one. */
export function atDate(by: ColourBy, date: string): ColourBy {
  if (by.from !== 'run' || by.what !== 'ratio_left') return by;
  const { date: _, ...rest } = by;
  return date ? { ...rest, date } : rest;
}
export const linesAt = (rules: readonly ColourRule[], places: readonly number[], date: string): ColourRule[] => rules.map((r, k) => (places.includes(k) && r.by ? { ...r, by: atDate(r.by, date) } : r));

/** A date as typed, `2027-03-31` or `2027-03-31 14:30`; blank, before anything is dug. */
export function readDate(text: string): { date: string } | { why: string } {
  const date = text.trim().replace(/\s+/, ' ');
  if (!date) return { date };
  const m = /^(\d{4}-\d{2}-\d{2})(?: (\d{2}):(\d{2}))?$/.exec(date);
  const day = m && new Date(`${m[1]}T00:00:00Z`);
  const good = m && day && !Number.isNaN(day.getTime()) && day.toISOString().startsWith(m[1]) && (m[2] === undefined || (Number(m[2]) < 24 && Number(m[3]) < 60));
  return good ? { date } : { why: `${date} isn't a date: type one as 2027-03-31, or with a time as 2027-03-31 14:30` };
}

/** The choices with every word typed in their name or group, a group with none left out. */
export function choicesLike(choices: ColourChoices['groups'], typed: string): ColourChoices['groups'] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  return choices.map((g) => ({ ...g, choices: g.choices.filter((c) => words.every((w) => `${c.label} ${g.title}`.toLowerCase().includes(w))) })).filter((g) => g.choices.length > 0);
}

export const sameKey = (a: RowKey, b: RowKey): boolean => {
  if (typeof a === 'string' || typeof b === 'string') return a === b;
  if ('word' in a) return 'word' in b && a.word.toLowerCase() === b.word.toLowerCase();
  return 'from' in b && a.from === b.from;
};
const sameField = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** The project's legend for a field, or a new one, to be changed and sent back whole. */
/** A legend row as it's read: a date as the app writes one, a name as it was given. */
export const rowWords = (view: Pick<LegendView, 'kind'>, row: Pick<LegendRow, 'label'>): string => (view.kind === 'dates' ? datesSaid(row.label) : row.label);

export const legendFor = (colours: Colours, field: string): FieldLegend => colours.legends?.find((l) => sameField(l.field, field)) ?? { field };

/** Its cut-offs set; a band keeps the colour it was given only while there are as many bands. */
export function withCuts(legend: FieldLegend, cuts: readonly number[]): FieldLegend {
  const next = [...new Set(cuts)].sort((a, b) => a - b);
  const { bands, ...rest } = legend;
  return { ...rest, cuts: next, ...(bands && next.length === (legend.cuts?.length ?? 0) ? { bands } : {}) };
}

/** A row given a colour. A band's needs its cut-offs kept as they are, so they're written down with it. */
export function withRowColour(legend: FieldLegend, view: LegendView, row: LegendRow, colour: Rgb): FieldLegend {
  if (row.key === 'no_value') return { ...legend, no_value: colour };
  if (typeof row.key !== 'string' && 'word' in row.key) {
    const word = row.key.word;
    const words = Object.fromEntries(Object.entries(legend.words ?? {}).filter(([w]) => !sameField(w, word)));
    return { ...legend, words: { ...words, [word]: colour } };
  }
  const band = view.rows.indexOf(row);
  return { ...legend, cuts: view.cuts, bands: { ...legend.bands, [band]: colour } };
}
/** Whether a row can be given its own colour: a layer's own can't here, nor the one band of values that are all one. */
export const canRecolour = (view: LegendView, row: LegendRow) => row.colour !== null && (view.kind !== 'numbers' || row.key === 'no_value' || (typeof row.key !== 'string' && 'word' in row.key) || view.cuts.length > 0);

/** A legend with no colours of its own: a word's come round again in their order, a band's along the ramp. */
export function withFirstColours(legend: FieldLegend): FieldLegend {
  const { words: _w, bands: _b, no_value: _n, ...rest } = legend;
  return rest;
}

/** A legend's row hidden or shown. */
export const withHidden = (hidden: readonly HiddenRow[], field: string, row: RowKey, hide: boolean): HiddenRow[] => [
  ...hidden.filter((h) => !(sameField(h.field, field) && sameKey(h.row, row))),
  ...(hide ? [{ field, row }] : []),
];

/** Cut-offs as typed, `10, 12, 14`; none, the round ones again. */
export function readCuts(text: string): { cuts: number[] } | { why: string } {
  const words = text.split(/[\s,;]+/).filter(Boolean);
  const bad = words.find((w) => !/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(w));
  return bad === undefined ? { cuts: words.map(Number) } : { why: `${bad} isn't a number: type cut-offs as 10, 12, 14` };
}
export const cutsText = (cuts: readonly number[]) => cuts.join(', ');

/** A number to about a two-hundredth of a chart's width, round enough to read. */
export function roundOn(x: number, low: number, high: number): number {
  const least = (high - low) / 200;
  const power = Math.floor(Math.log10(least));
  const digit = [1, 2, 5, 10].find((d) => d * 10 ** power >= least * (1 - 1e-9)) ?? 10;
  const n = Math.round(x / (digit * 10 ** power)) * digit;
  return power < 0 ? n / 10 ** -power : n * 10 ** power;
}

/** A cut-off dragged to `x` on its chart: between its neighbours, never past one. */
export function dragged(cuts: readonly number[], k: number, x: number, low: number, high: number): number[] {
  const to = roundOn(Math.min(Math.max(x, low), high), low, high);
  const [under, over] = [cuts[k - 1] ?? -Infinity, cuts[k + 1] ?? Infinity];
  return to > under && to < over ? cuts.map((c, i) => (i === k ? to : c)) : [...cuts];
}

/** Which row of a numbers legend a value is on, its cut-offs as they stand while one is dragged. */
export const bandAt = (x: number, cuts: readonly number[]) => cuts.filter((c) => x >= c).length;

/** What a column's or a level's legend is named by: the last part of its name. */
export const legendField = (column: string) => (column.split('\\').pop() ?? column).trim();

/** The colour the solids with this value have on the legends on show, or null where none is of the field, or it isn't on it.
 * A number on a cut-off is in the band above, to a billionth, as the engine puts it. */
export function onLegend(now: { legends: readonly LegendView[] } | null, field: string, value: string | number | null): Rgb | null {
  if (value === null || value === '') return null;
  for (const l of now?.legends ?? []) {
    if (!sameField(l.field, field)) continue;
    if (l.kind === 'words') {
      const row = l.rows.find((r) => typeof r.key !== 'string' && 'word' in r.key && sameField(r.key.word, String(value).trim()));
      if (row?.colour) return row.colour;
    } else if (l.kind === 'numbers') {
      const x = typeof value === 'number' ? value : Number(value);
      const row = Number.isFinite(x) ? l.rows[bandAt(x, l.cuts.map((c) => c - 1e-9 * Math.max(1, Math.abs(c))))] : undefined;
      if (row && row.key !== 'no_value' && row.colour) return row.colour;
    }
  }
  return null;
}

/** The most rows of a legend a picture's key lists. */
const MOST_KEYED = 24;
/** What a picture in a look has for its key: each legend's rows with a solid in the picture, under the legend's name. */
export function keyOfLook(look: Pick<SolidColours, 'ids' | 'row' | 'legends'>, inIt: (id: string) => boolean): { words: string; colour: string; of: string }[] {
  const there = new Set<number>();
  look.ids.forEach((id, k) => {
    if (!there.has(look.row[k]) && inIt(id)) there.add(look.row[k]);
  });
  let at = 0;
  return look.legends.flatMap((l) => {
    const from = at;
    at += l.rows.length;
    // A solid in its layer's own colour is in its legend too, with none to key.
    const rows = l.rows.filter((r, k) => r.colour && !r.hidden && there.has(from + k));
    const of = l.unit ? `${l.field}, ${l.unit}` : l.field;
    const key = rows.slice(0, MOST_KEYED).map((r) => ({ words: rowWords(l, r), colour: hexOf(r.colour!), of }));
    return rows.length > MOST_KEYED ? [...key, { words: `and ${rows.length - MOST_KEYED} more`, colour: '', of }] : key;
  });
}

/** What a legend's amounts are in: tonnes where its field has them beside it, else BCM, at the size its biggest row reads at. */
export function amountsOf(view: LegendView): { unit: string; of: (row: LegendRow) => string } {
  const tonnes = view.rows.some((r) => r.tonnes !== null);
  const value = (r: LegendRow) => (tonnes ? r.tonnes : r.bcm);
  const most = Math.max(0, ...view.rows.map((r) => value(r) ?? 0));
  const [by, big] = most >= 1e7 ? [1e6, 'M'] : most >= 1e4 ? [1e3, 'k'] : [1, ''];
  const unit = tonnes ? `${big}t` : `${big}${big && ' '}BCM`;
  const format = new Intl.NumberFormat('en-AU', { minimumFractionDigits: by > 1 ? 1 : 0, maximumFractionDigits: by > 1 ? 1 : 0 });
  return { unit, of: (r) => (value(r) === null ? '–' : format.format((value(r) as number) / by)) };
}

/** Whether a look is what's on show: the same lines and the same rows hidden, in any order. */
export function isLook(look: { rules?: ColourRule[]; hidden?: HiddenRow[] }, colours: Colours): boolean {
  const text = (x: readonly unknown[] | undefined) => (x ?? []).map((v) => JSON.stringify(v)).sort().join('\n');
  return text(look.rules) === text(colours.rules) && text(look.hidden) === text(colours.hidden);
}

export const hexOf = (c: readonly number[]) => `#${c.map((v) => v.toString(16).padStart(2, '0')).join('')}`;
/** A page's colour as the view takes it. */
export const inView = (hex: string): number => parseInt(hex.slice(1), 16);
export const rgbOf = (hex: string): Rgb => [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16)) as Rgb;

/** The solids on a row, a row counted through every legend in turn. */
export function solidsOn(ids: readonly string[], row: Uint32Array, at: number): string[] {
  const out: string[] = [];
  for (let k = 0; k < row.length; k++) if (row[k] === at) out.push(ids[k]);
  return out;
}
/** The place of a legend's first row, counted through every legend in turn. */
export const firstRow = (legends: readonly LegendView[], legend: number) => legends.slice(0, legend).reduce((n, l) => n + l.rows.length, 0);

/** Coal or waste by a seam grid's quality, cut as the grid's contours are and in their colours, so a block reads against them (0061). */
export function onContours(colours: Colours, material: Material, quality: string, bands: { low: number; interval: number; count: number }, band: (k: number) => Rgb): { rules: ColourRule[]; legend: FieldLegend | null } {
  const rules = withLine(isApart(colours.rules ?? []) ? (colours.rules ?? []) : setApart(colours.rules ?? []), { on: null, material }, { from: 'solid', name: quality });
  const legend = legendFor(colours, quality);
  // Cut-offs a planner typed are theirs.
  if (legend.cuts?.length || bands.count < 2) return { rules, legend: null };
  const cuts = Array.from({ length: bands.count - 1 }, (_, k) => Number((bands.low + (k + 1) * bands.interval).toPrecision(12)));
  return { rules, legend: { ...legend, cuts, bands: Object.fromEntries(Array.from({ length: bands.count }, (_, k) => [k, band(k)])) } };
}
