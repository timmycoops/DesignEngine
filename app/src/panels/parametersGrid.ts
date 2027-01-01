import type { BlockTotal, FieldRule, ParameterTable } from '../bridge.ts';
import { readWhen, whenText, whenWords } from '../filters.ts';

/**
 * A parameter as the Parameters page edits it (decision 0157): a row a range of blocks, its filters as one text (`seam: L;
 * strip: 4-6`, blank for everywhere), then the parameter's own columns across. Every row and column keeps a key and what it
 * held when the parameter was opened, so a cell edited since shows as edited wherever rows and columns have moved. Kept
 * apart from the panel so the tests run it on its own.
 */

export type ColumnKind = 'range' | 'value';

export interface GridColumn {
  key: string;
  kind: ColumnKind;
  name: string;
  unit: string;
  /** Holds words, not numbers (a value column). */
  text: boolean;
  note: string;
  /** As it was when opened; null for a column added since. */
  was: { name: string; unit: string; text: boolean } | null;
}

export interface GridRow {
  key: string;
  /** Its place in the saved table; null for a row added since. */
  saved: number | null;
  cells: Record<string, string>;
  /** Its cells when opened, by column key; null for a row added since. */
  was: Record<string, string> | null;
  /** Its filters as saved, kept as they were written until its range is typed over. */
  when?: Record<string, string>;
}

export interface Grid {
  /** The range, then the parameter's own columns. */
  columns: GridColumn[];
  /** What its rows are chosen by, as saved; a row naming something more adds to them on save. */
  filters: string[];
  rows: GridRow[];
}

/** A cell or a column's header that can't be saved as it is: its row (null for the header), its column and why. */
export interface Problem {
  row: string | null;
  column: string;
  why: string;
}

let next = 0;
const key = (prefix: string) => `${prefix}${++next}`;

const cellOf = (v: number | string | undefined) => (v === undefined ? '' : String(v));
const sameName = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

/** The range column's key, the same in every grid. */
export const RANGE = 'range';
const rangeColumn = (): GridColumn => ({ key: RANGE, kind: 'range', name: 'Range', unit: '', text: true, note: '', was: { name: 'Range', unit: '', text: true } });
const valuesIn = (g: Grid) => g.columns.filter((c) => c.kind === 'value');

/** The filters a range cell says, or why it doesn't read. */
export function rangeOf(cell: string): { when: Record<string, string> } | { why: string } {
  const read = readWhen(cell);
  if ('why' in read) return read;
  return { when: Object.fromEntries(Object.entries(read.when).filter(([, l]) => l !== '')) };
}

/** A row by what it's for, in words: `Seam L, strips 4-6`, `Everywhere`; a range that doesn't read as it's typed. */
export function rangeWords(cell: string): string {
  const read = rangeOf(cell);
  return 'why' in read ? cell : whenWords(read.when);
}

/** The parameter as a grid: each row's range, then its own columns. */
export function toGrid(t: ParameterTable): Grid {
  const columns: GridColumn[] = [
    rangeColumn(),
    ...t.columns.map((c) => ({ key: key('c'), kind: 'value' as const, name: c.name, unit: c.unit ?? '', text: !!c.text, note: c.note ?? '', was: { name: c.name, unit: c.unit ?? '', text: !!c.text } })),
  ];
  const rows = t.rows.map((r, i) => {
    const cells: Record<string, string> = {};
    for (const c of columns) cells[c.key] = c.kind === 'range' ? whenText(r.when ?? {}) : cellOf(r.values[c.name] ?? Object.entries(r.values).find(([k]) => sameName(k, c.name))?.[1]);
    return { key: key('r'), saved: i, cells, was: { ...cells }, when: r.when };
  });
  return { columns, filters: t.filters, rows };
}

const NUMBER = /^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/;

/** Whether a number column's cell reads as a number (blank gives nothing, and is fine). */
export const readsAsNumber = (cell: string) => cell.trim() === '' || NUMBER.test(cell.trim());

/**
 * The grid as a table to save, with what stops it being saved: a column with no name or named twice, a word in a number
 * column. A row left blank in every cell is left out; `kept` has
 * the key of each row that isn't, in the table's order.
 */
export function fromGrid(g: Grid): { table: ParameterTable; problems: Problem[]; blankRows: number; kept: string[] } {
  const problems: Problem[] = [];
  valuesIn(g).forEach((c, i, all) => {
    if (c.name.trim() === '') problems.push({ row: null, column: c.key, why: 'This column has no name' });
    else if (all.some((d, j) => j < i && sameName(d.name, c.name))) problems.push({ row: null, column: c.key, why: `${c.name.trim()} is named twice` });
  });
  const values = valuesIn(g);
  const filters = [...g.filters];
  const table: ParameterTable = {
    filters,
    columns: values.map((c) => ({ name: c.name.trim(), ...(c.unit.trim() ? { unit: c.unit.trim() } : {}), ...(c.text ? { text: true } : {}), ...(c.note ? { note: c.note } : {}) })),
    rows: [],
  };
  let blankRows = 0;
  const kept: string[] = [];
  for (const r of g.rows) {
    if (g.columns.every((c) => (r.cells[c.key] ?? '').trim() === '')) {
      blankRows++;
      continue;
    }
    const cell = r.cells[RANGE] ?? '';
    let when = r.when ?? {};
    if (cell !== r.was?.[RANGE]) {
      const read = rangeOf(cell);
      if ('why' in read) problems.push({ row: r.key, column: RANGE, why: read.why });
      else {
        // A filter spelt as the parameter has it, whatever its case; one it hasn't is added to them.
        when = Object.fromEntries(Object.entries(read.when).map(([k, l]) => [filters.find((f) => sameName(f, k)) ?? k, l]));
        for (const k of Object.keys(when)) if (!filters.includes(k)) filters.push(k);
      }
    }
    const vals: Record<string, number | string> = {};
    for (const c of values) {
      const cell = (r.cells[c.key] ?? '').trim();
      if (!cell) continue;
      if (!c.text && !readsAsNumber(cell)) {
        problems.push({ row: r.key, column: c.key, why: `${c.name.trim() || 'This column'} holds numbers, not '${cell}'` });
        continue;
      }
      vals[c.name.trim()] = c.text ? cell : Number(cell);
    }
    kept.push(r.key);
    table.rows.push(Object.keys(when).length ? { when, values: vals } : { values: vals });
  }
  return { table, problems, blankRows, kept };
}

/** Whether a cell has changed since the table was opened (a new row's or new column's cells always have). */
export function cellEdited(row: GridRow, column: GridColumn): boolean {
  if (row.was === null || column.was === null) return (row.cells[column.key] ?? '') !== '';
  return (row.was[column.key] ?? '') !== (row.cells[column.key] ?? '');
}

/** Whether a column's name, unit or kind of value has changed since it was opened. */
export const columnEdited = (c: GridColumn) => c.was === null || c.was.name !== c.name || c.was.unit !== c.unit || c.was.text !== c.text;

/** Whether anything has changed since the table was opened: a cell, a column, or rows added, taken out or moved. */
export function gridEdited(g: Grid, savedRows: number, savedColumns: string[]): boolean {
  if (g.rows.length !== savedRows || g.rows.some((r, i) => r.saved !== i)) return true;
  if (g.columns.map((c) => c.key).join() !== savedColumns.join()) return true;
  return g.columns.some(columnEdited) || g.rows.some((r) => g.columns.some((c) => cellEdited(r, c)));
}

export const setCell = (g: Grid, row: string, column: string, text: string): Grid => ({ ...g, rows: g.rows.map((r) => (r.key === row ? { ...r, cells: { ...r.cells, [column]: text } } : r)) });

/** A blank row put in at `at` (its place, from 0); at the end if left out. */
export function insertRow(g: Grid, at = g.rows.length): Grid {
  const row: GridRow = { key: key('r'), saved: null, cells: {}, was: null };
  return { ...g, rows: [...g.rows.slice(0, at), row, ...g.rows.slice(at)] };
}

export const deleteRows = (g: Grid, rows: Set<string>): Grid => ({ ...g, rows: g.rows.filter((r) => !rows.has(r.key)) });

/** A row moved up (-1) or down (+1) one place; the order is the order the table is read. */
export function moveRow(g: Grid, row: string, by: -1 | 1): Grid {
  const i = g.rows.findIndex((r) => r.key === row);
  const j = i + by;
  if (i < 0 || j < 0 || j >= g.rows.length) return g;
  const rows = [...g.rows];
  [rows[i], rows[j]] = [rows[j], rows[i]];
  return { ...g, rows };
}

/** Rows for ranges, in order, each blank in every column: at the top, so no wider row takes their blocks first, or above a row picked. */
export function addRowsFor(g: Grid, ranges: string[], at = 0): { grid: Grid; added: string[] } {
  const rows = ranges.map((range): GridRow => ({ key: key('r'), saved: null, cells: { [RANGE]: range }, was: null }));
  return { grid: { ...g, rows: [...g.rows.slice(0, at), ...rows, ...g.rows.slice(at)] }, added: rows.map((r) => r.key) };
}

/** A new column after the rest, named so it doesn't clash. */
export function addColumn(g: Grid): Grid {
  let name = 'value';
  for (let n = 2; g.columns.some((c) => sameName(c.name, name)); n++) name = `value_${n}`;
  return { ...g, columns: [...g.columns, { key: key('c'), kind: 'value', name, unit: '', text: false, note: '', was: null }] };
}

/**
 * The grid as saved with a table as edited elsewhere laid on it (the Reserves case tab's settings, Reserves case plan,
 * decision 11): where its rows' ranges line up with the grid's, each value cell as the table has it and a
 * value column it adds put in after the rest, so what changed shows as edited; where they don't, the table as it is.
 */
export function withTable(g: Grid, t: ParameterTable): Grid {
  const sameRows = g.rows.length === t.rows.length && g.rows.every((r, i) => r.cells[RANGE] === whenText(t.rows[i].when ?? {}));
  if (!sameRows) return toGrid(t);
  let out = g;
  for (const c of t.columns) {
    if (out.columns.some((x) => x.kind === 'value' && sameName(x.name, c.name))) continue;
    out = { ...out, columns: [...out.columns, { key: key('c'), kind: 'value', name: c.name, unit: c.unit ?? '', text: !!c.text, note: c.note ?? '', was: null }] };
  }
  const rows = out.rows.map((r, i) => {
    const cells = { ...r.cells };
    for (const c of valuesIn(out)) {
      cells[c.key] = cellOf(t.rows[i].values[c.name] ?? Object.entries(t.rows[i].values).find(([k]) => sameName(k, c.name))?.[1]);
    }
    return { ...r, cells };
  });
  return { ...out, rows };
}

export const deleteColumn = (g: Grid, column: string): Grid => ({ ...g, columns: g.columns.filter((c) => c.key !== column) });

export const editColumn = (g: Grid, column: string, change: Partial<Pick<GridColumn, 'name' | 'unit' | 'text'>>): Grid => ({ ...g, columns: g.columns.map((c) => (c.key === column ? { ...c, ...change } : c)) });

/** A column moved left (-1) or right (+1), the range staying first. */
export function moveColumn(g: Grid, column: string, by: -1 | 1): Grid {
  const i = g.columns.findIndex((c) => c.key === column);
  const j = i + by;
  if (i < 0 || j < 0 || j >= g.columns.length || g.columns[j].kind !== g.columns[i].kind) return g;
  const columns = [...g.columns];
  [columns[i], columns[j]] = [columns[j], columns[i]];
  return { ...g, columns };
}

/**
 * Cells copied from Excel (or any sheet): a line a row, tabs between cells; a cell in quotes may hold tabs, line breaks
 * and doubled quotes, as Excel writes them.
 */
export function parseClipboard(text: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = '';
  let quoted = false;
  let atStart = true;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (quoted) {
      if (ch === '"' && text[i + 1] === '"') {
        cell += '"';
        i++;
      } else if (ch === '"') quoted = false;
      else cell += ch;
    } else if (ch === '"' && atStart) {
      quoted = true;
      atStart = false;
    } else if (ch === '\t') {
      row.push(cell);
      cell = '';
      atStart = true;
    } else if (ch === '\n' || ch === '\r') {
      if (ch === '\r' && text[i + 1] === '\n') i++;
      row.push(cell);
      rows.push(row);
      row = [];
      cell = '';
      atStart = true;
    } else {
      cell += ch;
      atStart = false;
    }
  }
  if (cell !== '' || row.length) {
    row.push(cell);
    rows.push(row);
  }
  return rows;
}

/**
 * A block of cells pasted with its top left at a cell: rows added below as needed; cells past the last column are left
 * out and counted.
 */
export function paste(g: Grid, row: string, column: string, block: string[][]): { grid: Grid; cut: number } {
  let grid = g;
  const r0 = grid.rows.findIndex((r) => r.key === row);
  const c0 = grid.columns.findIndex((c) => c.key === column);
  if (r0 < 0 || c0 < 0) return { grid, cut: 0 };
  while (grid.rows.length < r0 + block.length) grid = insertRow(grid);
  let cut = 0;
  const rows = grid.rows.map((r, i) => {
    const line = block[i - r0];
    if (i < r0 || !line) return r;
    const cells = { ...r.cells };
    line.forEach((text, j) => {
      const c = grid.columns[c0 + j];
      if (c) cells[c.key] = text.trim();
      else cut++;
    });
    return { ...r, cells };
  });
  return { grid: { ...grid, rows }, cut };
}

const quoteCell = (s: string) => (/[\t\n\r"]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s);
const heading = (c: GridColumn) => (c.unit ? `${c.name} (${c.unit})` : c.name);

/** Rows as Excel takes them: a header line of the columns, then a line a row, tabs between. */
export function copyText(g: Grid, rows: Set<string> | null): string {
  const lines = g.rows.filter((r) => !rows || rows.has(r.key)).map((r) => g.columns.map((c) => quoteCell(r.cells[c.key] ?? '')).join('\t'));
  return [g.columns.map((c) => quoteCell(heading(c))).join('\t'), ...lines].join('\n');
}

/** A dataflow field's rule as a choice, and back (decision 0129): the rules a column of units can work, each the rule
 * the field's column shows in a table. */
export type AddUpChoice = 'sum' | 'volume' | 'mass' | 'max' | 'min' | BlockTotal;
export const ADD_UPS: readonly AddUpChoice[] = ['sum', 'volume', 'mass', 'max', 'min', 'stacked', 'footprint', 'own', 'by_area'];
export const ADD_UP_LABELS: Record<AddUpChoice, string> = {
  sum: 'adds up',
  volume: 'weighted by volume',
  mass: 'weighted by tonnes',
  max: 'same, largest',
  min: 'same, smallest',
  stacked: 'stacked down a block',
  footprint: "a block's footprint",
  own: "a block's own",
  by_area: "a block's own, by area",
};

/** The choice a field's rule is; none for a rule a dataflow can't hold (the engine refuses it on save), or one weighted by a
 * field other than the dataflow's volume, as a row dataflow's may be: it shows in its own words. */
export function addUpChoice(rule: FieldRule, volume = 'volume'): AddUpChoice | undefined {
  switch (rule.by) {
    case 'sum':
      return 'sum';
    case 'weighted_by':
      if (rule.field !== volume) return undefined;
      return rule.times ? 'mass' : 'volume';
    case 'same':
      return rule.total === 'largest' ? 'max' : rule.total === 'smallest' ? 'min' : undefined;
    case 'block':
      return rule.total;
    default:
      return undefined;
  }
}

/** The density a field weighted by tonnes is worked with. */
export const densityOf = (rule: FieldRule): string | undefined => (rule.by === 'weighted_by' ? rule.times : undefined);

/** Where a dataflow field's value comes from, as a choice. */
export type FromChoice = 'volume' | 'plan_area' | 'thickness' | 'attribute' | 'parameter' | 'worked';
export const FROMS: readonly FromChoice[] = ['volume', 'plan_area', 'thickness', 'attribute', 'parameter', 'worked'];
export const FROM_LABELS: Record<FromChoice, string> = {
  volume: 'solid volume',
  plan_area: 'plan area',
  thickness: 'volume ÷ plan area',
  attribute: 'attribute',
  parameter: 'parameter column',
  worked: 'worked by a step',
};

export const KINDS = ['volume', 'thickness', 'area', 'length', 'density', 'quality', 'moisture', 'moisture_factor', 'setting', 'other'] as const;

type FlowField = { name: string; kind: string; rule: FieldRule; from: string; attribute?: string; column?: string };

/** A field with where it comes from changed: an attribute or parameter column named after the field until set. */
export function withFrom<F extends FlowField>(f: F, from: FromChoice): F {
  const { attribute: _a, column: _c, ...rest } = f;
  if (from === 'attribute') return { ...rest, from, attribute: f.attribute ?? f.column ?? f.name } as F;
  if (from === 'parameter') return { ...rest, from, column: f.column ?? f.attribute ?? f.name } as F;
  return { ...rest, from } as F;
}

/** Where a word field's words come from (Waste allocation plan, decision 2): a block attribute, a parameter column, or a
 * step. */
export const WORD_FROMS = ['worked', 'attribute', 'parameter'] as const satisfies readonly FromChoice[];

type Word = { name: string; from: (typeof WORD_FROMS)[number]; attribute?: string; column?: string };

/** A word field with where it comes from changed: an attribute or parameter column named after the field until set. */
export function wordFrom<W extends Word>(w: W, from: Word['from']): W {
  const { attribute: _a, column: _c, ...rest } = w;
  if (from === 'attribute') return { ...rest, from, attribute: w.attribute ?? w.column ?? w.name } as W;
  if (from === 'parameter') return { ...rest, from, column: w.column ?? w.attribute ?? w.name } as W;
  return { ...rest, from } as W;
}

/** A name for a new word field no other has: process, then process_2 and on. */
export function newWordName(words: { name: string }[]): string {
  const taken = new Set(words.map((w) => w.name.toLowerCase()));
  if (!taken.has('process')) return 'process';
  let n = 2;
  while (taken.has(`process_${n}`)) n++;
  return `process_${n}`;
}

/** A field with its rule changed: a weight is the dataflow's volume field, and by tonnes names a density field, the
 * first of the dataflow's if it had none. */
export function withAddUp<F extends FlowField>(f: F, by: AddUpChoice, densities: string[], volume = 'volume'): F {
  const rule = (): FieldRule => {
    switch (by) {
      case 'sum':
        return { by: 'sum' };
      case 'volume':
        return { by: 'weighted_by', field: volume };
      case 'mass':
        return { by: 'weighted_by', field: volume, times: densityOf(f.rule) ?? densities[0] ?? 'rd' };
      case 'max':
        return { by: 'same', total: 'largest' };
      case 'min':
        return { by: 'same', total: 'smallest' };
      default:
        return { by: 'block', total: by };
    }
  };
  return { ...f, rule: rule() };
}

/** An item of a list moved up (-1) or down (+1) one place. */
export function moved<T>(list: T[], i: number, by: -1 | 1): T[] {
  const j = i + by;
  if (j < 0 || j >= list.length) return list;
  const out = [...list];
  [out[i], out[j]] = [out[j], out[i]];
  return out;
}
