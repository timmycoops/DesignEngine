import type { Pivot } from '@/bridge';
import { cn } from 'cn';
import { fmt, unitName } from './format';
import { decimals } from './reservesTable';

/**
 * The pivot table under a chart of bars (decisions 0121 and 0149): the chart's places across and what it's stacked by down;
 * every cell and both edges' totals added up by the field's own rule in the engine, so a quality is weighted, never its
 * cells summed or averaged.
 */
export function PivotTable({ pivot }: { pivot: Pivot }) {
  const places = decimals(pivot.unit);
  const shown = (v: number | null) => (v === null ? '' : v === 0 ? '–' : fmt(v, places));
  return (
    <table className="border-separate border-spacing-0 tabular-nums" data-slot="pivot-table" data-rows={pivot.rows.length} data-columns={pivot.columns.length}>
      <thead className="sticky top-0 z-10 bg-card">
        <tr>
          <th className="sticky left-0 z-20 border-b border-border bg-card px-2 py-1 text-left font-semibold whitespace-nowrap" data-slot="pivot-corner">
            {pivot.down && `${pivot.down} \\ `}
            {pivot.across} <span className="font-normal text-muted-foreground">{unitName(pivot.unit)}</span>
          </th>
          {pivot.columns.map((c) => (
            <th key={c} className="border-b border-border px-2 py-1 text-right font-medium whitespace-nowrap">
              {c}
            </th>
          ))}
          <th className="border-b border-l border-border bg-muted/50 px-2 py-1 text-right font-semibold">Total</th>
        </tr>
      </thead>
      <tbody>
        {pivot.rows.map((r, i) => (
          <tr key={r} className="hover:bg-accent/40" data-slot="pivot-row" data-row={r}>
            <th className="sticky left-0 bg-card px-2 py-px text-left font-medium whitespace-nowrap">{r}</th>
            {pivot.cells[i].map((v, j) => (
              <td key={pivot.columns[j]} className={cn('px-2 py-px text-right whitespace-nowrap', v === 0 && 'text-muted-foreground/60')} title={`${r}, ${pivot.columns[j]}: ${fmt(pivot.leaves_in[i][j])} lea${pivot.leaves_in[i][j] === 1 ? 'f' : 'ves'}`}>
                {shown(v)}
              </td>
            ))}
            <td className="border-l border-border bg-muted/50 px-2 py-px text-right font-semibold whitespace-nowrap" data-slot="pivot-row-total">
              {shown(pivot.row_totals[i])}
            </td>
          </tr>
        ))}
        <tr data-slot="pivot-total-row">
          <th className="sticky left-0 border-t border-border bg-muted px-2 py-px text-left font-semibold">Total</th>
          {pivot.column_totals.map((v, j) => (
            <td key={pivot.columns[j]} className="border-t border-border bg-muted/50 px-2 py-px text-right font-semibold whitespace-nowrap">
              {shown(v)}
            </td>
          ))}
          <td className="border-t border-l border-border bg-muted px-2 py-px text-right font-semibold whitespace-nowrap" data-slot="pivot-total">
            {shown(pivot.total)}
          </td>
        </tr>
      </tbody>
    </table>
  );
}
