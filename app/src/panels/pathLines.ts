// A unit's path as the equipment window shows it (decision 0131, S6b): each line's place, kept as one column of filter
// words (`strip: 3-1; block: B02-B05; seam: U`), split into a cell a level of the scheduled table, its named range and
// any other words, and joined back in the same order; the lines of a unit numbered and moved; and how each line's order
// and changes by hand read. One filter syntax everywhere (0088): what the cells write is what the Paths table keeps.

/** The key filter words name a range by. */
export const RANGE_KEY = 'range';

/** A place split for the table: a list a level (by the level's name as the table has it), the range, the rest. */
export interface PlaceCells {
  levels: Record<string, string>;
  /** The range named, by id as the Paths table keeps it; empty for none. */
  range: string;
  /** Every other part (fields, groupings), as written, joined by `; `. */
  other: string;
}

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

/** A place's parts, `key: list` each, in the order written; a part with no key kept whole under an empty key. */
export function partsOf(place: string): { key: string; list: string }[] {
  return place
    .split(';')
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => {
      const at = p.indexOf(':');
      return at < 0 ? { key: '', list: p } : { key: p.slice(0, at).trim(), list: p.slice(at + 1).trim() };
    });
}

/** A place split into a cell a level, its range and the rest. A level written twice keeps the first; the second goes in other. */
export function splitPlace(place: string, levels: readonly string[]): PlaceCells {
  const out: PlaceCells = { levels: {}, range: '', other: '' };
  const other: string[] = [];
  for (const { key, list } of partsOf(place)) {
    const level = levels.find((l) => key && same(l, key));
    if (level !== undefined && out.levels[level] === undefined) out.levels[level] = list;
    else if (key && same(key, RANGE_KEY) && !out.range) out.range = list;
    else other.push(key ? `${key}: ${list}` : list);
  }
  out.other = other.join('; ');
  return out;
}

/**
 * The place the cells make: the levels in the table's order, then the range, then the rest. A cell empty or `*` is left
 * out, as it means every one. Keys are the level names in lower case, as filter words are written.
 */
export function joinPlace(cells: PlaceCells, levels: readonly string[]): string {
  const parts: string[] = [];
  for (const l of levels) {
    const list = (cells.levels[l] ?? '').trim();
    if (list && list !== '*') parts.push(`${l.toLowerCase()}: ${list}`);
  }
  if (cells.range.trim()) parts.push(`${RANGE_KEY}: ${cells.range.trim()}`);
  for (const p of partsOf(cells.other)) parts.push(p.key ? `${p.key}: ${p.list}` : p.list);
  return parts.join('; ');
}

/** One cell of a place changed: the level's list (or the range, or the rest) set, the others as they were. */
export function placeWithCell(place: string, levels: readonly string[], cell: { level: string } | 'range' | 'other', list: string): string {
  const cells = splitPlace(place, levels);
  if (cell === 'range') cells.range = list.trim();
  else if (cell === 'other') cells.other = list.trim();
  else cells.levels[cell.level] = list.trim();
  return joinPlace(cells, levels);
}

/** A list written the other way round: `1-3` → `3-1`, `1-3, 8` → `8, 3-1`, `*` or empty left as it is. */
export function turnedRound(list: string): string {
  const items = list.split(',').map((i) => i.trim()).filter(Boolean);
  if (items.length === 0 || items.every((i) => i === '*')) return list.trim();
  return items
    .reverse()
    .map((i) => {
      const m = /^([^-!<>=]+?)\s*-\s*([^-]+)$/.exec(i);
      return m ? `${m[2].trim()}-${m[1].trim()}` : i;
    })
    .join(', ');
}

/** A line of a unit: its number and the Paths table's rows on it, in the table's order. */
export interface UnitLine {
  line: number;
  rows: number[];
}

/** A unit's lines in their order, from the rows naming it and each row's line number (rows not a number go last). */
export function linesOf(rows: readonly { row: number; line: string }[]): UnitLine[] {
  const by = new Map<number, number[]>();
  for (const r of rows) {
    const n = Number(r.line);
    const key = r.line.trim() !== '' && Number.isFinite(n) ? n : Number.POSITIVE_INFINITY;
    by.set(key, [...(by.get(key) ?? []), r.row]);
  }
  return [...by.entries()].sort((a, b) => a[0] - b[0]).map(([line, rs]) => ({ line, rows: rs }));
}

/**
 * The line numbers after a line moves from one place in a unit's order to another: each row's new number, the lines
 * numbered 1, 2, 3… in their new order. A row not in `lines` keeps its number.
 */
export function moveLine(lines: readonly UnitLine[], from: number, to: number): Map<number, number> {
  const order = [...lines];
  const at = Math.max(0, Math.min(order.length - 1, to));
  const [moved] = order.splice(from, 1);
  if (!moved) return new Map();
  order.splice(at, 0, moved);
  const out = new Map<number, number>();
  order.forEach((l, k) => l.rows.forEach((r) => out.set(r, k + 1)));
  return out;
}

/** The next free line number of a unit. */
export const nextLine = (lines: readonly UnitLine[]) => Math.max(0, ...lines.map((l) => (Number.isFinite(l.line) ? Math.floor(l.line) : 0))) + 1;

/** An order cell's choices: the table's order (along each of the top level), across the top level, or as written. */
export function orderChoices(levels: readonly string[], now: string): { value: string; label: string }[] {
  const out: { value: string; label: string }[] = [];
  const [top, next] = levels;
  out.push({ value: '', label: top ? `along each ${top.toLowerCase()}` : "the table's order" });
  if (top && next) out.push({ value: `${next.toLowerCase()}, ${top.toLowerCase()}`, label: `across the ${plural(top.toLowerCase())}` });
  const said = now.trim();
  if (said && !out.some((o) => sameOrder(o.value, said))) out.push({ value: said, label: said });
  return out;
}

/** Two order cells naming the same levels in the same order. */
export const sameOrder = (a: string, b: string) => listOf(a).join(',') === listOf(b).join(',');

/** A cell's list of items, lower case, as written. */
export const listOf = (cell: string) => cell.split(',').map((w) => w.trim().toLowerCase()).filter(Boolean);

const plural = (w: string) => (w.endsWith('s') ? w : `${w}s`);

/** A line's changes by hand in a few words: `+5 −1`, or empty for none. */
export function changesWords(add: string, leaveOut: string): string {
  const [a, l] = [listOf(add).length, listOf(leaveOut).length];
  return [a ? `+${a}` : '', l ? `−${l}` : ''].filter(Boolean).join(' ');
}

/** A node key's place for a person: `S2_B1 @ S2 › B1` → `S2 › B1`. */
export const keyWhere = (key: string) => {
  const at = key.indexOf('@');
  return at < 0 ? key.trim() : key.slice(at + 1).trim();
};
