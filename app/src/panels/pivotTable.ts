import type { ChartField, Pivot, TableChart } from '../bridge';
import { bigWords, capital, fmt, unitName } from './format.ts';
import { decimals, fieldLabel, nodeName } from './reservesTable.ts';
import { isSeamLevel } from './tableFields.ts';
import type { Said } from './truckSums.ts';

/**
 * The pivot table under a chart of bars (decisions 0121 and 0149): the chart's own pickers, what it's stacked by down the
 * page and what it goes along across it; what a new chart opens on; the page's sentence; and the copy for Excel. The numbers
 * are the engine's (`table_pivot`), every cell and total added up by the field's own rule.
 */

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

/** The field it opens on: ROM coal tonnes where the table has it, else its first that adds up, else its first. */
export function pivotField(fields: readonly Pick<ChartField, 'name' | 'adds_up'>[]): string {
  return (fields.find((f) => /^ROM\\Coal\\tonnes$/.test(f.name)) ?? fields.find((f) => f.adds_up) ?? fields[0])?.name ?? '';
}

/** The pivot that goes under a chart of bars, over the same leaves; none for any other chart. */
export function pivotAskOf(chart: TableChart): { node: string[]; down: string; across: string; field: string; when: Record<string, string> } | null {
  if (chart.kind !== 'bars' || !chart.along || !chart.fields[0]) return null;
  return { node: [], down: chart.by && chart.by !== chart.along ? chart.by : '', across: chart.along, field: chart.fields[0], when: chart.when ?? {} };
}

/** A field as a sentence says it: `ROM\\Coal\\tonnes` is "ROM coal tonnes". */
export function fieldSaid(column: string): string {
  const parts = column.split('\\');
  return parts.map((p, i) => (i === parts.length - 1 ? fieldLabel(p) : i > 0 && /^[A-Z][a-z ]*$/.test(p) ? p.toLowerCase() : p)).join(' ');
}

/** An amount in its unit: tonnes and BCM short, as the other pages open, anything else as the table has it. */
function amount(v: number, unit: string): string {
  if (unit === 't') return bigWords(v, 't');
  if (unit.toLowerCase() === 'bcm') return bigWords(v, 'BCM');
  return `${fmt(v, decimals(unit))}${unit ? ` ${unitName(unit)}` : ''}`;
}

/**
 * What the page opens with (0149): of a field that adds up, which place along has the most and which word it's stacked by has
 * the largest share of it; of a quality or a ratio, what it is over them all, then where it's highest and lowest.
 */
export function pivotLead(p: Pivot): Said {
  const strong = (words: string) => ({ words, strong: true });
  const field = fieldSaid(p.field);
  const across = p.columns.flatMap((name, i) => (p.column_totals[i] === null ? [] : [{ name: nodeName(p.across, name), v: p.column_totals[i] as number }])).sort((a, b) => b.v - a.v);
  if (p.total === null || across.length === 0) return [{ words: `Nothing here has ${field}.` }];
  const [top, low] = [across[0], across[across.length - 1]];
  const tied = (a: number, b: number) => Math.abs(a - b) <= 1e-9 * Math.abs(a);
  if (!p.adds_up) {
    const out: Said = [{ words: `${capital(field)} is ` }, strong(amount(p.total, p.unit))];
    if (across.length === 1) return [...out, { words: ` in ${top.name}.` }];
    if (tied(top.v, low.v)) return [...out, { words: ` in every ${p.across}.` }];
    return [...out, { words: ' over them all, highest in ' }, strong(top.name), { words: ` at ${amount(top.v, p.unit)} and lowest in ${low.name} at ${amount(low.v, p.unit)}.` }];
  }
  if (!(p.total > 0)) return [{ words: `There's no ${field} here.` }];
  const out: Said =
    across.length === 1
      ? [strong(top.name), { words: ' has ' }, strong(amount(top.v, p.unit)), { words: ` of ${field}.` }]
      : tied(top.v, across[1].v)
        ? [{ words: `${capital(field)} comes to ` }, strong(amount(p.total, p.unit)), { words: '.' }]
        : [strong(top.name), { words: ` has the most ${field}, ` }, strong(amount(top.v, p.unit)), { words: ` of ${amount(p.total, p.unit)}.` }];
  const down = p.rows.flatMap((name, i) => (p.row_totals[i] === null ? [] : [{ name: nodeName(p.down, name), v: p.row_totals[i] as number }])).sort((a, b) => b.v - a.v);
  // A share is only a share where nothing takes away from the whole.
  if (down.length > 1 && !tied(down[0].v, down[1].v) && down.every((d) => d.v >= 0)) out.push({ words: ` ${down[0].name} has ` }, strong(`${fmt((100 * down[0].v) / p.total)} %`), { words: ' of it all.' });
  return out;
}

const cell = (v: number | null) => (v === null ? '' : String(v));

/** The pivot as Excel reads a paste: the corner, the positions across and Total; a row a position down, Total last. */
export function pivotTsv(p: Pivot): string {
  const lines = [[p.down ? `${p.down} \\ ${p.across}` : p.across, ...p.columns, 'Total'].join('\t')];
  p.rows.forEach((r, i) => lines.push([r, ...p.cells[i].map(cell), cell(p.row_totals[i])].join('\t')));
  lines.push(['Total', ...p.column_totals.map(cell), cell(p.total)].join('\t'));
  return `${lines.join('\n')}\n`;
}
