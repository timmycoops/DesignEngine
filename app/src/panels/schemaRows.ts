/**
 * The Edit schema sheet's rows and what they send (decision 0118, decision 6; the Levels and fields plan's workstream
 * 3), apart from the bridge so the app's tests read them. The whole schema as one sheet: a row a level, then a row a
 * field, in order. Cells typed over, many set from one, filled down, pasted from Excel and copied back with the same
 * columns, rows dragged, taken out and added; nothing written until Apply, which sends one `table.schema`.
 */
import type { Basis, FieldRule, TableModelView } from '@/bridge';

export type Kind = 'source' | 'entered' | 'written' | 'calculated';

/** One row of the sheet: a level or a field, as it is now, and the name it had when the sheet opened. */
export interface SheetRow {
  /** Stable while the sheet is open, so a row keeps its place in React and in a pick. */
  key: string;
  /** Its name when the sheet opened; null for a row added. */
  was: string | null;
  name: string;
  level: boolean;
  words: boolean;
  unit: string;
  basis: Basis | null;
  rule: FieldRule | null;
  kind: Kind;
  /** A level's positions in order; a field's none. */
  positions: string[];
  /** A Fixed level: its list the record, rows off it said (0119). */
  fixed: boolean;
  /** A level's default word, where a solid with no word for it is placed (0129); '' for none and for a field. */
  default: string;
}

/** The sheet's columns, as Copy to Excel writes them and Paste from Excel reads them. */
export const COLUMNS = ['name', 'is', 'holds', 'unit', 'basis', 'adds', 'weight', 'filled', 'positions', 'default'] as const;
export type Column = (typeof COLUMNS)[number];
export const HEADS: Record<Column, string> = { name: 'Name', is: 'Is', holds: 'Holds', unit: 'Unit', basis: 'Basis', adds: 'Adds up', weight: 'Weighted by', filled: 'Filled by', positions: 'Positions', default: 'Default word' };

export const BASIS_TEXT: Record<Basis, string> = { in_situ: 'in situ', air_dried: 'air dried', as_received: 'as received', dry: 'dry' };
export const KIND_TEXT: Record<Kind, string> = { source: 'the input', entered: 'typed in', written: 'a step', calculated: 'a formula' };
/** How a field adds up, in the words a cell shows; ratio and worked out again are shown, not typed. */
export const ADDS_TEXT = { none: '–', sum: 'adds', weighted_by: 'weighted by', same: 'same', approximate: 'approximate', from_inputs: 'worked out again', ratio: 'ratio' } as const;
/** A by-block rule in a cell's words, the engine's own (decision 0129): each can be typed or picked. */
export const BLOCK_TEXT = { stacked: 'block stacked', footprint: 'block footprint', own: 'block own', by_area: 'block by area' } as const;
/** The choices a cell offers, in order. */
export const CHOICES: Partial<Record<Column, string[]>> = {
  is: ['level', 'field'],
  holds: ['numbers', 'words'],
  basis: ['–', ...Object.values(BASIS_TEXT)],
  adds: ['–', 'adds', 'weighted by', 'same', 'approximate', ...Object.values(BLOCK_TEXT)],
  filled: ['the input', 'typed in', 'a step'],
};

let made = 0;
const nextKey = () => `r${++made}`;

/** The sheet as the table stands: its levels top down, then its fields in order. */
export function sheetOf(model: Pick<TableModelView, 'levels' | 'fields'>): SheetRow[] {
  const levels: SheetRow[] = model.levels.map((l) => ({ key: nextKey(), was: l.name, name: l.name, level: true, words: true, unit: '', basis: null, rule: null, kind: 'source', positions: [...(l.positions ?? [])], fixed: l.fixed === true, default: l.default ?? '' }));
  const fields: SheetRow[] = model.fields.map((f) => ({ key: nextKey(), was: f.name, name: f.name, level: false, words: f.text, unit: f.unit, basis: f.basis, rule: f.rule, kind: f.kind, positions: [], fixed: false, default: '' }));
  return [...levels, ...fields];
}

/** A row added at the end: a field of numbers its input fills, until typed otherwise. */
export function blankRow(): SheetRow {
  return { key: nextKey(), was: null, name: '', level: false, words: false, unit: '', basis: null, rule: null, kind: 'source', positions: [], fixed: false, default: '' };
}

/** A cell's words as the sheet shows them and Copy to Excel writes them. */
export function cellText(row: SheetRow, column: Column): string {
  switch (column) {
    case 'name':
      return row.name;
    case 'is':
      return row.level ? 'level' : 'field';
    case 'holds':
      return row.words ? 'words' : 'numbers';
    case 'unit':
      return row.level ? '' : row.unit;
    case 'basis':
      return row.level || !row.basis ? '–' : BASIS_TEXT[row.basis];
    case 'adds':
      return row.level || !row.rule ? '–' : row.rule.by === 'block' ? BLOCK_TEXT[row.rule.total] : ADDS_TEXT[row.rule.by];
    case 'weight':
      return row.rule && (row.rule.by === 'weighted_by' || row.rule.by === 'approximate') ? row.rule.field : row.rule?.by === 'ratio' ? `${row.rule.of} per ${row.rule.per}` : '';
    case 'filled':
      return row.level ? `the input, ${row.positions.length} position${row.positions.length === 1 ? '' : 's'}` : KIND_TEXT[row.kind];
    case 'positions':
      return row.level && row.fixed ? positionsWords(row.positions) : '';
    case 'default':
      return row.level ? row.default : '';
  }
}

const blank = (t: string) => t === '' || t === '–' || t === '-';
const pick = <T extends string>(words: Record<T, string>, typed: string): T | undefined => (Object.keys(words) as T[]).find((k) => words[k].toLowerCase() === typed.toLowerCase() || k === typed.toLowerCase());

/**
 * A cell set from typed or pasted words: the row it makes, or why not in words. A level holds words and no unit, basis
 * or rule; a formula's field is set in its formula editor.
 */
export function setCell(row: SheetRow, column: Column, typed: string): SheetRow | string {
  const t = typed.trim();
  const calc = row.kind === 'calculated';
  switch (column) {
    case 'name':
      return { ...row, name: t };
    case 'is': {
      if (!['level', 'field'].includes(t.toLowerCase())) return `${t || 'nothing'} isn't level or field`;
      const level = t.toLowerCase() === 'level';
      if (level && calc) return `${row.name} is worked out by its formula: it can't be a level`;
      return level ? { ...row, level, words: true, unit: '', basis: null, rule: null } : { ...row, level };
    }
    case 'holds': {
      if (!['words', 'numbers'].includes(t.toLowerCase())) return `${t || 'nothing'} isn't words or numbers`;
      const words = t.toLowerCase() === 'words';
      if (row.level && !words) return `${row.name} is a level: a level holds words`;
      if (calc && words !== row.words) return `${row.name} is worked out by its formula: change what it gives there`;
      return words ? { ...row, words, basis: null, rule: null, unit: '' } : { ...row, words };
    }
    case 'unit':
      if (row.level || row.words) return blank(t) ? row : `${row.name} holds words: words have no unit`;
      return { ...row, unit: blank(t) ? '' : t };
    case 'basis': {
      if (blank(t)) return { ...row, basis: null };
      if (row.level || row.words) return `${row.name} holds words: words have no basis`;
      const basis = pick(BASIS_TEXT, t.replace('_', ' '));
      return basis ? { ...row, basis } : `${t} isn't a basis: in situ, air dried, as received or dry`;
    }
    case 'adds': {
      if (blank(t)) return calc ? `${row.name} is a calculated field: it keeps a rule` : { ...row, rule: null };
      if (row.level || row.words) return `${row.name} holds words: words don't add up`;
      const total = pick(BLOCK_TEXT, t);
      if (total) return row.rule?.by === 'block' && row.rule.total === total ? row : { ...row, rule: { by: 'block', total } };
      const by = pick(ADDS_TEXT, t);
      if (!by || by === 'none') return `${t} isn't how a field adds up: adds, weighted by, same, approximate, or block stacked, block footprint, block own or block by area`;
      if (row.rule?.by === by) return row;
      if (by === 'ratio' || by === 'from_inputs') return `${t} is set in the field's own settings`;
      if (by === 'sum') return { ...row, rule: { by } };
      if (by === 'same') return { ...row, rule: { by } };
      const field = row.rule && 'field' in row.rule ? row.rule.field : '';
      return { ...row, rule: { by, field } };
    }
    case 'weight': {
      if (!row.rule || (row.rule.by !== 'weighted_by' && row.rule.by !== 'approximate')) return blank(t) ? row : `${row.name} isn't weighted: set Adds up to weighted by first`;
      return { ...row, rule: { ...row.rule, field: t } };
    }
    case 'filled': {
      if (row.level) return row;
      if (calc) return blank(t) || t === KIND_TEXT.calculated ? row : `${row.name} is worked out by its formula`;
      const kind = pick(KIND_TEXT, t);
      if (!kind || kind === 'calculated') return `${t} isn't what fills a field: the input, typed in or a step`;
      return { ...row, kind };
    }
    case 'positions': {
      if (!row.level) return blank(t) ? row : `${row.name || 'a field'} is a field: only a level has positions`;
      // Blank makes the level Open again, its positions the words its rows bring; a list makes it Fixed (0119).
      if (blank(t)) return { ...row, fixed: false };
      const positions = positionsFromText(t);
      return typeof positions === 'string' ? `${row.name}: ${positions}` : { ...row, positions, fixed: true };
    }
    case 'default': {
      if (!row.level) return blank(t) ? row : `${row.name || 'a field'} is a field: only a level has a default word`;
      return { ...row, default: blank(t) ? '' : t };
    }
  }
}

/** One cell set on many rows at once (a pick from Find, or rows picked by hand), each refusal said with its row. */
export function setPicked(rows: SheetRow[], picked: Set<string>, column: Column, typed: string): { rows: SheetRow[]; problems: string[] } {
  const problems: string[] = [];
  const next = rows.map((r) => {
    if (!picked.has(r.key)) return r;
    const set = setCell(r, column, typed);
    if (typeof set === 'string') {
      problems.push(set);
      return r;
    }
    return set;
  });
  return { rows: next, problems };
}

/** Ctrl+D: the first picked row's cell copied down to the other picked rows. */
export function fillDown(rows: SheetRow[], picked: Set<string>, column: Column): { rows: SheetRow[]; problems: string[] } {
  const top = rows.find((r) => picked.has(r.key));
  if (!top) return { rows, problems: [] };
  const rest = new Set([...picked].filter((k) => k !== top.key));
  return setPicked(rows, rest, column, cellText(top, column));
}

/** The rows Find picks: every row whose name holds the words typed, case ignored. */
export function found(rows: SheetRow[], words: string): Set<string> {
  const w = words.trim().toLowerCase();
  return new Set(w ? rows.filter((r) => r.name.toLowerCase().includes(w)).map((r) => r.key) : []);
}

/** A row dragged from one place to another. */
export function moveRow(rows: SheetRow[], from: number, to: number): SheetRow[] {
  const next = [...rows];
  const [r] = next.splice(from, 1);
  next.splice(to, 0, r);
  return next;
}

/** The sheet, or the rows picked, as tab-separated lines with a header: Excel's own copy and paste. */
export function toTsv(rows: SheetRow[]): string {
  const line = (cells: string[]) => cells.map((c) => c.replace(/[\t\r\n]+/g, ' ')).join('\t');
  return [line(COLUMNS.map((c) => HEADS[c])), ...rows.map((r) => line(COLUMNS.map((c) => (c === 'filled' && r.level ? 'the input' : cellText(r, c)))))].join('\r\n');
}

/**
 * Cells pasted from Excel from one cell on, down and across as Excel does: a line a row, a tab a column; rows past the
 * end added. A header line, Name first, is skipped. Each cell that can't be set is said with its row and column.
 */
export function pasteCells(rows: SheetRow[], at: { row: number; column: Column }, text: string): { rows: SheetRow[]; problems: string[] } {
  const lines = text.replace(/\r\n?/g, '\n').split('\n');
  while (lines.length && lines[lines.length - 1] === '') lines.pop();
  if (lines.length && lines[0].split('\t')[0].trim().toLowerCase() === 'name') lines.shift();
  const next = [...rows];
  const problems: string[] = [];
  const first = COLUMNS.indexOf(at.column);
  lines.forEach((line, i) => {
    const r = at.row + i;
    if (r >= next.length) next.push(blankRow());
    let row = next[r];
    line.split('\t').forEach((cell, j) => {
      const column = COLUMNS[first + j];
      if (!column) return;
      const set = setCell(row, column, cell);
      if (typeof set === 'string') problems.push(`row ${r + 1}, ${HEADS[column]}: ${set}`);
      else row = set;
    });
    next[r] = row;
  });
  return { rows: next, problems };
}

/**
 * Copy from a table: another table's levels and field settings laid over this sheet. A row of the same name, case
 * ignored, takes the other's settings; one this table hasn't is added at the end. A formula's field is left as it is.
 */
export function copyFrom(rows: SheetRow[], other: SheetRow[]): { rows: SheetRow[]; set: number; added: number } {
  const next = rows.map((r) => ({ ...r }));
  let set = 0;
  let added = 0;
  for (const o of other) {
    const mine = next.find((r) => r.name.toLowerCase() === o.name.toLowerCase());
    if (mine) {
      if (mine.kind === 'calculated') continue;
      Object.assign(mine, { level: o.level, words: o.words, unit: o.unit, basis: o.basis, rule: o.rule, kind: o.kind === 'calculated' ? mine.kind : o.kind });
      // A level takes the other's list and whether it's Fixed (0119): one table's structure copied to the next.
      if (o.level) Object.assign(mine, { positions: [...o.positions], fixed: o.fixed, default: o.default });
      set += 1;
    } else if (o.kind !== 'calculated') {
      next.push({ ...o, key: nextKey(), was: null, positions: o.level ? [...o.positions] : [] });
      added += 1;
    }
  }
  // Levels stay above fields: a row made a level by the copy moves up with the others, in the other table's order.
  const order = other.filter((o) => o.level).map((o) => o.name.toLowerCase());
  const levels = next.filter((r) => r.level).sort((a, b) => rank(order, a) - rank(order, b));
  return { rows: [...levels, ...next.filter((r) => !r.level)], set, added };
}
const rank = (order: string[], r: SheetRow) => {
  const i = order.indexOf(r.name.toLowerCase());
  return i < 0 ? order.length : i;
};

/** What a row is to the sheet: new, renamed, changed or as it was. */
export function rowState(row: SheetRow, before: SheetRow[]): 'new' | 'renamed' | 'changed' | '' {
  if (row.was === null) return 'new';
  const b = before.find((o) => o.key === row.key);
  if (!b) return 'new';
  if (b.name !== row.name) return 'renamed';
  return settingsDiffer(b, row) ? 'changed' : '';
}
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const settingsDiffer = (a: SheetRow, b: SheetRow) =>
  a.level !== b.level || a.words !== b.words || a.unit !== b.unit || a.basis !== b.basis || a.kind !== b.kind || !same(a.rule, b.rule) || listDiffers(a, b);
/** A level's list changed: made Fixed or Open, or a Fixed list edited. An Open level's list is its rows', never edited. */
const listDiffers = (a: SheetRow, b: SheetRow) => a.level && b.level && (a.fixed !== b.fixed || a.default !== b.default || (b.fixed && !same(a.positions, b.positions)));

/** Problems the sheet sees before the engine is asked: a row with no name, a name twice. */
export function sheetProblems(rows: SheetRow[]): string[] {
  const problems: string[] = [];
  const seen = new Map<string, number>();
  rows.forEach((r, i) => {
    if (!r.name.trim()) problems.push(`row ${i + 1} has no name`);
    const key = r.name.trim().toLowerCase();
    if (key && seen.has(key)) problems.push(`${r.name.trim()} is on rows ${(seen.get(key) ?? 0) + 1} and ${i + 1}`);
    else if (key) seen.set(key, i);
  });
  return problems;
}

/** `table.schema`'s levels, fields and fields taken out, from the sheet as it stands against the sheet as it opened. */
export interface SchemaChange {
  levels?: { name: string; was?: string; fixed: boolean; positions?: string[]; default?: string }[];
  fields: Record<string, unknown>[];
  take_out: string[];
}

export function schemaChange(rows: SheetRow[], before: SheetRow[]): SchemaChange {
  const renamed = (r: SheetRow) => (r.was !== null && r.was !== r.name.trim() ? { was: r.was } : {});
  const levelNames = rows.filter((r) => r.level).map((r) => r.name.trim());
  const levelsBefore = before.filter((r) => r.level).map((r) => r.name);
  const levelsChanged =
    !same(levelNames, levelsBefore) ||
    rows.some((r) => r.level && r.was !== null && r.was !== r.name.trim()) ||
    rows.some((r) => {
      const b = before.find((o) => o.key === r.key);
      return r.level && (b ? listDiffers(r, b) : r.fixed || r.default !== '');
    });
  const fields = rows
    .filter((r) => !r.level)
    .map((r) => {
      const b = before.find((o) => o.key === r.key);
      const f: Record<string, unknown> = { name: r.name.trim(), ...renamed(r) };
      const fresh = !b;
      const calc = r.kind === 'calculated';
      if (fresh || b.words !== r.words || b.level) f.words = r.words;
      if ((fresh && r.unit) || (b && b.unit !== r.unit)) f.unit = r.unit;
      if (!calc && (fresh || b.kind !== r.kind)) f.kind = r.kind;
      if (!calc && ((fresh && r.basis) || (b && b.basis !== r.basis))) {
        if (r.basis) f.basis = r.basis;
        else f.no_basis = true;
      }
      if ((fresh && r.rule) || (b && !same(b.rule, r.rule))) {
        if (r.rule) f.rule = r.rule;
        else f.no_rule = true;
      }
      return f;
    });
  const kept = new Set(rows.map((r) => r.key));
  const take_out = before.filter((b) => !kept.has(b.key)).map((b) => b.name);
  // A default word goes only where it changed ('' for none): the engine keeps one it isn't given (0129).
  const defaultSet = (r: SheetRow) => {
    const b = before.find((o) => o.key === r.key);
    return (b?.level ? b.default : '') !== r.default ? { default: r.default.trim() } : {};
  };
  const level = (r: SheetRow) => ({ name: r.name.trim(), ...renamed(r), fixed: r.fixed, ...(r.fixed ? { positions: r.positions } : {}), ...defaultSet(r) });
  return { ...(levelsChanged ? { levels: rows.filter((r) => r.level).map(level) } : {}), fields, take_out };
}

/** What Apply will do, counted: `4 changed, 1 new, 0 renamed, 0 taken out`, and whether anything moved. */
export function changeCounts(rows: SheetRow[], before: SheetRow[]): { changed: number; added: number; renamed: number; takenOut: number; moved: boolean; any: boolean } {
  const states = rows.map((r) => rowState(r, before));
  const changed = states.filter((s) => s === 'changed').length;
  const added = states.filter((s) => s === 'new').length;
  const renamed = states.filter((s) => s === 'renamed').length;
  const kept = new Set(rows.map((r) => r.key));
  const takenOut = before.filter((b) => !kept.has(b.key)).length;
  const order = (rs: SheetRow[]) => rs.filter((r) => kept.has(r.key) && before.some((b) => b.key === r.key)).map((r) => r.key);
  const moved = !same(order(rows), order(before));
  return { changed, added, renamed, takenOut, moved, any: changed + added + renamed + takenOut > 0 || moved };
}

export function countWords(c: ReturnType<typeof changeCounts>): string {
  return `${c.changed} changed, ${c.added} new, ${c.renamed} renamed, ${c.takenOut} taken out${c.moved ? ', order changed' : ''}`;
}

/** The longest range a typed list expands, as the engine's (`positions_from_text`). */
const RANGE_MOST = 10_000;

/** A word split into its prefix and the number at its end: `B01` is `['B', '01']`. */
function numberEnd(w: string): [string, string] | null {
  const m = /^(.*?)(\d+)$/.exec(w);
  return m ? [m[1], m[2]] : null;
}

/**
 * A level's positions as typed, read as the engine reads them (decision 0119, `positions_from_text`): words set off by
 * commas, semicolons, tabs or lines; `1-20`, `B01-B12` or `B01-12` a range, up or down, keeping the first's zero
 * padding; a hyphen between words that aren't a prefix and a number part of the word. Refused, in words, where a word
 * comes twice or a range is longer than 10,000.
 */
export function positionsFromText(text: string): string[] | string {
  const out: string[] = [];
  for (const raw of text.split(/[,;\t\r\n]/)) {
    const part = raw.trim();
    if (!part) continue;
    const words = rangeOf(part);
    if (typeof words === 'string') return words;
    for (const w of words ?? [part]) {
      if (out.includes(w)) return `${w} is listed twice`;
      out.push(w);
    }
  }
  return out;
}

function rangeOf(part: string): string[] | string | null {
  const dash = part.indexOf('-');
  if (dash < 0) return null;
  const a = numberEnd(part.slice(0, dash).trim());
  const b = numberEnd(part.slice(dash + 1).trim());
  if (!a || !b || !(b[0] === '' || b[0] === a[0])) return null;
  const [prefix, from] = a;
  const x = Number(from);
  const y = Number(b[1]);
  if (Math.abs(x - y) >= RANGE_MOST) return `${part} is ${Math.abs(x - y) + 1} positions: a range is at most ${RANGE_MOST}`;
  const width = from.length > 1 && from.startsWith('0') ? from.length : 0;
  const word = (n: number) => `${prefix}${String(n).padStart(width, '0')}`;
  const out: string[] = [];
  for (let n = x; x <= y ? n <= y : n >= y; n += x <= y ? 1 : -1) out.push(word(n));
  return out;
}

/**
 * A level's positions written as `positionsFromText` reads them, as the engine writes them (`positions_words`): three or
 * more in a run, one prefix counting up or down by one, as a range; the rest as words set off by `, `.
 */
export function positionsWords(positions: string[]): string {
  const plain = positions.join(', ');
  const parts: string[] = [];
  for (let i = 0; i < positions.length; ) {
    const run = runFrom(positions, i);
    if (run >= 3) {
      parts.push(`${positions[i]}-${positions[i + run - 1]}`);
      i += run;
    } else {
      parts.push(positions[i]);
      i += 1;
    }
  }
  const ranged = parts.join(', ');
  const back = positionsFromText(ranged);
  return Array.isArray(back) && back.length === positions.length && back.every((w, k) => w === positions[k]) ? ranged : plain;
}

function runFrom(positions: string[], at: number): number {
  const first = numberEnd(positions[at]);
  if (!first || first[0].includes('-')) return 1;
  const [prefix, from] = first;
  const width = from.length > 1 && from.startsWith('0') ? from.length : 0;
  const next = (k: number, step: number) => {
    const n = Number(from) + step * k;
    return n < 0 ? null : `${prefix}${String(n).padStart(width, '0')}`;
  };
  const step = positions[at + 1] === next(1, 1) ? 1 : -1;
  let k = 1;
  while (at + k < positions.length && next(k, step) === positions[at + k]) k += 1;
  return k;
}
