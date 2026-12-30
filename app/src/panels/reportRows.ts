/**
 * What the Report sheet lists and writes (decision 0138, RP4): a report's sections in the order they're shown, ticked and moved,
 * the rows its table is written with, and a workbook's cells as a grid. No figure is worked out here.
 */
import type { BookCell, BookSheet, ReportListed } from '../bridge.ts';

export const REPORT_COLUMNS = ['report', 'section', 'periods', 'year starts', 'view', 'look'];

/** The section a report heads by its table's own level (`ReportsListed.by_pit`). */
export const BY_PIT = 'By pit';

/** What each section is, in a line. */
export const SECTION_WORDS: Record<string, string> = {
  Summary: 'Finish, tonnes and strip ratio, by year',
  Physicals: 'Waste, coal, qualities and product, by period',
  Charts: 'Waste, coal and strip ratio by month',
  [BY_PIT]: 'Waste, coal and strip ratio',
  Equipment: 'What each unit dug, and its hours',
  Trucks: 'Wanted, used and waited for',
  Ramps: 'When each stands, and what is in it',
  Gantt: 'Each unit, strip by strip',
  'Pit pictures': 'The pit at a few dates, and at the finish',
  Cases: 'Each against the scenario',
  Checks: 'It all adds up, and what it ran on',
};

interface Rows {
  columns: { name: string }[];
  rows: string[][];
}
const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);

/** `months then quarters` as the ribbon says it. */
export const byWords = (by: string) => capital(by).replace(' then', ', then');
export const yearWords = (month: string) => `Year from ${month}`;

/** Every section: the report's own in its order, and each other where it would go if it were ticked. */
export function listed(own: readonly string[], all: readonly string[]): { section: string; on: boolean }[] {
  const out = [...own];
  // After the nearest before it in the usual order that's there; with none, first.
  all.forEach((s, k) => {
    if (out.includes(s)) return;
    const before = all.slice(0, k).reverse().find((x) => out.includes(x));
    out.splice(before ? out.indexOf(before) + 1 : 0, 0, s);
  });
  return out.map((section) => ({ section, on: own.includes(section) }));
}

/** A report's sections with one ticked or not, the rest as they were. */
export const ticked = (own: readonly string[], all: readonly string[], section: string, on: boolean): string[] =>
  listed(own, all)
    .filter((s) => (s.section === section ? on : s.on))
    .map((s) => s.section);

/** A section moved up (-1) or down (1) past the next one that's ticked; as it was at either end. */
export function moved(own: readonly string[], section: string, by: -1 | 1): string[] {
  const [at, out] = [own.indexOf(section), [...own]];
  const to = at + by;
  if (at < 0 || to < 0 || to >= out.length) return out;
  [out[at], out[to]] = [out[to], out[at]];
  return out;
}

/** A name not taken yet: the words, then with 2, 3… */
export function freeName(words: string, taken: readonly string[]): string {
  let name = words;
  for (let k = 2; taken.some((n) => same(n, name)); k++) name = `${words} ${k}`;
  return name;
}

/** A new report has the Summary alone, by what the one picked is by. */
export function added(reports: readonly ReportListed[], like: ReportListed, first: string): ReportListed[] {
  let k = reports.length + 1;
  while (reports.some((r) => same(r.name, `Report ${k}`))) k++;
  return [...reports, { ...like, name: `Report ${k}`, sections: [first] }];
}

/** A copy straight after the one it's of. */
export function copied(reports: readonly ReportListed[], name: string): ReportListed[] {
  const copy = freeName(`${name} copy`, reports.map((r) => r.name));
  return reports.flatMap((r) => (r.name === name ? [r, { ...r, name: copy }] : [r]));
}

export const changed = (reports: readonly ReportListed[], name: string, to: Partial<ReportListed>): ReportListed[] => reports.map((r) => (r.name === name ? { ...r, ...to } : r));

/**
 * The reports' table with these reports in it: a row a section in order, what it's by and its pictures' view on its first. A column of the site's own
 * keeps what a report's section had in it; `was` is the name a report had where it's been given another.
 */
export function written(t: Rows, reports: readonly ReportListed[], was: { from: string; to: string } | null = null): string[][] {
  const at = (name: string) => t.columns.findIndex((c) => same(c.name, name));
  const [report, section, periods, year, view, look] = REPORT_COLUMNS.map(at);
  return reports.flatMap((r) => {
    const before = was && same(was.to, r.name) ? was.from : r.name;
    return (r.sections.length ? r.sections : ['']).map((s, k) => {
      const row = [...(t.rows.find((x) => same(x[report] ?? '', before) && same(x[section] ?? '', s)) ?? t.columns.map(() => ''))];
      row[report] = r.name;
      row[section] = s;
      row[periods] = k === 0 ? r.by : '';
      row[year] = k === 0 ? r.year_starts : '';
      if (view >= 0) row[view] = k === 0 ? r.view : '';
      if (look >= 0) row[look] = k === 0 ? r.look : '';
      return row;
    });
  });
}

// ---- The workbook -----------------------------------------------------------------------------------------------------

/** `C`, `AA`, of a column counted from 0. */
export const letters = (c: number): string => (c < 26 ? '' : letters(Math.floor(c / 26) - 1)) + String.fromCharCode(65 + (c % 26));
export const cellName = (row: number, column: number) => `${letters(column)}${row}`;

export interface Grid {
  columns: number;
  /** Each row's cells by column, from row 1. */
  rows: (BookCell | undefined)[][];
}
/** A sheet's cells as rows, and how many columns it has; at least as many as fill a page. */
export function gridOf(sheet: BookSheet): Grid {
  const columns = Math.max(sheet.widths.length, 6, ...sheet.cells.map((c) => c.column + 1), ...sheet.pictures.map((p) => p.column + 10));
  const down = Math.max(1, ...sheet.cells.map((c) => c.row), ...sheet.pictures.map((p) => p.row + p.rows - 1));
  const rows = Array.from({ length: down }, () => new Array<BookCell | undefined>(columns).fill(undefined));
  for (const c of sheet.cells) rows[c.row - 1][c.column] = c;
  return { columns, rows };
}
/** What the formula bar says of a cell. */
export const holds = (c: BookCell | undefined) => c?.holds ?? c?.shown ?? '';
/** Whether a cell's words run on over the ones beside it, as Excel lets them where those are empty. */
export const runsOn = (row: readonly (BookCell | undefined)[], column: number) => {
  const c = row[column];
  return !!c && !c.right && !row[column + 1]?.shown;
};
/** What a preview says of a sheet with more rows than it shows. */
export const rowsSaid = (sheet: BookSheet, shown: number) => (sheet.rows > shown ? `The first ${shown} of ${sheet.rows.toLocaleString('en-AU')} rows. The file has them all.` : null);
