import { MousePointerSquareDashed } from 'lucide-react';
import type { MarkRows } from '@/bridge';
import { PanelButton } from '@/design-system/kit';
import { fmt } from './format';

/**
 * Rows listed under a chart's mark or a check (decision 0117, workstreams 3b and 4b): a line saying how many and their
 * solids, Select its solids, and the first rows with their name or level words and the fields that put them there.
 */
export function RowsBox({ rows, words, unitOf, onSelect, slot }: { rows: MarkRows; words: string; unitOf: (field: string) => string; onSelect: (ids: string[]) => void; slot: string }) {
  return (
    <div className="mt-2 flex min-h-0 flex-col rounded border border-border" data-slot={slot} data-count={rows.count} data-solids={rows.solids.length}>
      <div className="flex items-center gap-2 border-b border-border px-2 py-1">
        <span data-slot={`${slot}-words`}>{words}</span>
        <PanelButton row className="ml-auto" disabled={rows.solids.length === 0} onClick={() => onSelect(rows.solids)} title="Pick these rows' solids on Design" data-slot={slot === 'mark-rows' ? 'mark-select-solids' : `${slot}-select-solids`}>
          <MousePointerSquareDashed className="size-3" /> Select its solids
        </PanelButton>
      </div>
      <div className="max-h-64 overflow-auto">
        <table className="w-full border-collapse tabular-nums">
          <thead className="sticky top-0 bg-background text-muted-foreground">
            <tr>
              <th className="px-2 py-0.5 text-left font-normal">Row</th>
              {rows.columns.map((c) => (
                <th key={c} className="px-2 py-0.5 text-right font-normal">
                  {c}
                  {unitOf(c) ? ` (${unitOf(c)})` : ''}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.rows.map((r) => (
              <tr key={r.row} className="border-t border-border/60" data-slot={slot === 'mark-rows' ? 'mark-row' : `${slot}-row`}>
                <td className="px-2 py-0.5">{r.label}</td>
                {r.values.map((v, i) => (
                  <td key={i} className="px-2 py-0.5 text-right">
                    {v == null ? '' : fmt(v)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
