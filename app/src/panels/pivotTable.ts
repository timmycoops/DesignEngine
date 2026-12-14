import type { BreakdownField, Pivot } from '../bridge';
import { isSeamLevel } from './tableFields.ts';

/**
 * The pivot table under Analyse (decision 0121, decision 10): which levels and field it opens on, and its copy for Excel.
 * The numbers are the engine's (`table_pivot`), every cell and total added up by the field's own rule.
 */

/** What the pivot is asked for: a level down, a level across, one field. */
export interface PivotPick {
  down: string;
  across: string;
  field: string;
}

/**
 * The levels it opens on under a node: seams down and strips across where the table has them below the pick, the way a
 * planner reads a pit; else the deepest level down and the first across, of the levels the pick leaves open.
 */
export function pivotLevels(levels: string[], node: string[]): { down: string; across: string } {
  const open = levels.slice(Math.min(node.length, levels.length));
  const from = open.length >= 2 ? open : levels;
  const down = from.find(isSeamLevel) ?? from[from.length - 1] ?? '';
  const across = from.includes('strip') && down !== 'strip' ? 'strip' : (from.find((l) => l !== down) ?? '');
  return { down, across };
}

/** The fields a pivot can add up: numbers only, never a field of words. */
export const pivotFields = (fields: BreakdownField[]) => fields.filter((f) => f.words === null);

/** The field it opens on: ROM coal tonnes where the table has it, else its first field of numbers. */
export function pivotField(fields: BreakdownField[]): string {
  const numbers = pivotFields(fields);
  return (numbers.find((f) => /^ROM\\Coal\\tonnes$/.test(f.column)) ?? numbers[0])?.column ?? '';
}

/** A pick kept if the table still has its levels and field; else the one it opens on. */
export function pivotPickFor(levels: string[], node: string[], fields: BreakdownField[], kept: PivotPick | null): PivotPick {
  const numbers = new Set(pivotFields(fields).map((f) => f.column));
  const opens = { ...pivotLevels(levels, node), field: pivotField(fields) };
  if (!kept) return opens;
  return {
    down: levels.includes(kept.down) ? kept.down : opens.down,
    across: levels.includes(kept.across) && kept.across !== kept.down ? kept.across : opens.across,
    field: numbers.has(kept.field) ? kept.field : opens.field,
  };
}

const cell = (v: number | null) => (v === null ? '' : String(v));

/** The pivot as Excel reads a paste: the corner, the positions across and Total; a row a position down, Total last. */
export function pivotTsv(p: Pivot): string {
  const lines = [[`${p.down} \\ ${p.across}`, ...p.columns, 'Total'].join('\t')];
  p.rows.forEach((r, i) => lines.push([r, ...p.cells[i].map(cell), cell(p.row_totals[i])].join('\t')));
  lines.push(['Total', ...p.column_totals.map(cell), cell(p.total)].join('\t'));
  return `${lines.join('\n')}\n`;
}
