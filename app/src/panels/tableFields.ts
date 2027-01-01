// The Levels and Fields dialogs' own reckoning (the Build Plan's "Fields and levels in the app plan"), kept apart from
// their screens so it's tested on its own.
import type { FieldRule } from '@/bridge';

/** Natural order: 2 before 10, B2 before B10. */
export const naturalCompare = (a: string, b: string) => a.localeCompare(b, 'en', { numeric: true });

/** Where a bench sorts, top down, as the engine sorts it: above the levels, the RLs highest first, below them, none. */
export function benchPlace(n: string): [number, number] {
  if (!n) return [3, 0];
  const rl = Number(n);
  if (n.trim() !== '' && Number.isFinite(rl)) return [1, -rl];
  const above = n.startsWith('above ') ? Number(n.slice(6)) : NaN;
  if (Number.isFinite(above)) return [0, -above];
  const below = n.startsWith('below ') ? Number(n.slice(6)) : NaN;
  if (Number.isFinite(below)) return [2, -below];
  return [2, 0];
}

export const isSeamLevel = (name: string) => /^(seam|horizon)$/i.test(name);
/** Which of a table's levels is the seam: the one marked so, else the first named for it and not marked otherwise; -1 for none (decision 0159). */
export function seamAmong(levels: readonly { name: string; seam?: boolean }[]): number {
  const marked = levels.findIndex((l) => l.seam === true);
  return marked >= 0 ? marked : levels.findIndex((l) => l.seam === undefined && isSeamLevel(l.name));
}

/** The levels with this one the seam, or with -1 none; the engine keeps only a mark the names don't already say. */
export function withSeam<T extends { name: string; seam?: boolean }>(levels: readonly T[], at: number): T[] {
  return levels.map((l, i) => ({ ...l, seam: i === at }));
}

export const isBenchLevel = (name: string) => /^bench$/i.test(name);

/** Moves the item at `from` to `to` in a copy. */
export function moved<T>(list: readonly T[], from: number, to: number): T[] {
  const out = [...list];
  const [item] = out.splice(from, 1);
  out.splice(to, 0, item);
  return out;
}

/** A level's positions put in order: natural, top down for a bench, or the seam model's for a seam (any it lacks after). */
export function ordered(positions: readonly string[], how: 'natural' | 'bench' | 'model', horizons: readonly string[] = []): string[] {
  const out = [...positions];
  if (how === 'bench')
    return out.sort((a, b) => {
      const [x, y] = [benchPlace(a), benchPlace(b)];
      return x[0] - y[0] || x[1] - y[1];
    });
  if (how === 'model') {
    const at = (w: string) => {
      const i = horizons.findIndex((h) => h.toLowerCase() === w.toLowerCase());
      return i < 0 ? Number.MAX_SAFE_INTEGER : i;
    };
    return out.sort((a, b) => at(a) - at(b) || naturalCompare(a, b));
  }
  return out.sort(naturalCompare);
}

export const folderOf = (name: string) => (name.includes('\\') ? name.slice(0, name.lastIndexOf('\\')) : '');
export const lastOf = (name: string) => name.slice(name.lastIndexOf('\\') + 1);
/** A weight's name as the engine finds it: beside the field when in its folder, else in full. */
export const besideName = (field: string, weight: string) => (folderOf(weight) === folderOf(field) && folderOf(field) !== '' ? lastOf(weight) : weight);
/** A name a rule gives, in full: beside its field unless it holds a `\` or the field is in no folder. */
export const fullName = (field: string, name: string) => (name.includes('\\') || !folderOf(field) ? name : `${folderOf(field)}\\${name}`);

/** The rule a new choice of kind starts from, keeping the weight where it had one. */
export function ruleFor(by: FieldRule['by'], was: FieldRule | null, field: string, weights: readonly string[]): FieldRule {
  const w = was && (was.by === 'weighted_by' || was.by === 'approximate') ? { field: was.field, times: was.times } : { field: besideName(field, weights[0] ?? 'volume') };
  switch (by) {
    case 'sum':
    case 'from_inputs':
      return { by };
    case 'weighted_by':
    case 'approximate':
      return { by, ...w };
    case 'same':
      return { by, total: 'largest' };
    case 'ratio':
      return was?.by === 'ratio' ? was : { by, of: weights[0] ?? '', per: weights[1] ?? weights[0] ?? '' };
    case 'block': {
      // A thickness is stacked, an area a footprint, a length a block's own; any other starts as a block's own by area.
      const last = lastOf(field).toLowerCase();
      return was?.by === 'block' ? was : { by, total: last === 'thickness' ? 'stacked' : last === 'area' ? 'footprint' : last === 'length' ? 'own' : 'by_area' };
    }
  }
}

/** A table's line as opening says it: its name before ": converted", and how many of its fields need a basis. */
export function openingLine(line: string): { table: string; needs: number } {
  const at = line.indexOf(': converted');
  const m = /(\d+) fields need a basis set/.exec(line);
  return { table: at < 0 ? line : line.slice(0, at), needs: m ? Number(m[1]) : 0 };
}
