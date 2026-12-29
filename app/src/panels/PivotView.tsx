import { ClipboardCopy } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { type BreakdownField, type Pivot, tablePivot } from '@/bridge';
import { Field, ok, PanelButton, refused, type Said, SaidLine, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { ColourThisButton } from './ColourThis';
import { materialIn } from './colourSums';
import { fmt } from './format';
import { pivotFields, type PivotPick, pivotPickFor, pivotTsv } from './pivotTable';
import { decimals, unitLabel } from './reservesTable';

/** The pivot asked for on each table, kept while the app is open: a pivot isn't saved (decision 0121, question 4). */
const kept = new Map<string, PivotPick>();

/**
 * Analyse › Pivot table (decision 0121, decision 10), in place of the table with the tree beside it: a level down, a
 * level across and one field, over the leaves under the tree's pick and the filter; every cell and both edges' totals
 * added up by the field's own rule in the engine, so a quality is weighted, never its cells summed or averaged.
 */
export function PivotView({ table, node, when, levels, fields, crumbs }: { table: string; node: string[]; when: Record<string, string>; levels: string[]; fields: BreakdownField[]; crumbs: string }) {
  const numbers = useMemo(() => pivotFields(fields), [fields]);
  const [pick, setPick] = useState<PivotPick>(() => pivotPickFor(levels, node, fields, kept.get(table) ?? null));
  // Another table, or the levels or fields changed under it: the pick kept where it still fits.
  const fitKey = `${table}|${levels.join()}|${numbers.map((f) => f.column).join()}`;
  useEffect(() => setPick((p) => pivotPickFor(levels, node, fields, kept.get(table) ?? p)), [fitKey]);
  useEffect(() => void kept.set(table, pick), [table, pick]);
  const [pivot, setPivot] = useState<Pivot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState<Said | null>(null);
  const whenKey = JSON.stringify(when);
  useEffect(() => {
    let live = true;
    setCopied(null);
    if (!pick.down || !pick.across || !pick.field) return setPivot(null);
    void tablePivot(table, { node, down: pick.down, across: pick.across, field: pick.field, when })
      .then((p) => live && (setPivot(p), setError(null)))
      .catch((e) => live && (setPivot(null), setError(String(e))));
    return () => {
      live = false;
    };
  }, [table, node.join('\u0001'), pick.down, pick.across, pick.field, whenKey]);
  const set = (change: Partial<PivotPick>) => setPick((p) => ({ ...p, ...change }));
  const places = decimals(pivot?.unit ?? '');
  const shown = (v: number | null) => (v === null ? '' : v === 0 ? '–' : fmt(v, places));
  const copy = async () => {
    if (!pivot) return;
    try {
      await navigator.clipboard.writeText(pivotTsv(pivot));
      setCopied(ok('Copied, tab separated, exact values: paste it into Excel'));
    } catch (e) {
      setCopied(refused(`It couldn't be copied: ${e instanceof Error ? e.message : String(e)}`));
    }
  };
  const folders = [...new Set(numbers.map((f) => f.folders[0] ?? ''))];
  const levelOptions = levels.map((l) => (
    <option key={l} value={l}>
      {l}
    </option>
  ));
  return (
    <div className="flex min-h-0 flex-1 flex-col" data-slot="pivot-view" data-table={table}>
      <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b border-border px-2 py-1.5">
        <Field label="Down">
          <Select className="h-7 w-32" aria-label="The level down the pivot" value={pick.down} onChange={(e) => set({ down: e.target.value, across: e.target.value === pick.across ? pick.down : pick.across })} data-slot="pivot-down">
            {levelOptions}
          </Select>
        </Field>
        <Field label="Across">
          <Select className="h-7 w-32" aria-label="The level across the pivot" value={pick.across} onChange={(e) => set({ across: e.target.value, down: e.target.value === pick.down ? pick.across : pick.down })} data-slot="pivot-across">
            {levelOptions}
          </Select>
        </Field>
        <Field label="Field">
          <Select className="h-7 w-72" aria-label="The field the pivot adds up" value={pick.field} onChange={(e) => set({ field: e.target.value })} data-slot="pivot-field">
            {folders.map((folder) => (
              <optgroup key={folder} label={folder || 'Fields'}>
                {numbers
                  .filter((f) => (f.folders[0] ?? '') === folder)
                  .map((f) => (
                    <option key={f.column} value={f.column}>
                      {f.column.split('\\').join(' › ')}
                      {f.unit ? ` (${unitLabel(f.unit)})` : ''}
                    </option>
                  ))}
              </optgroup>
            ))}
          </Select>
        </Field>
        {pick.field && <ColourThisButton by={{ from: 'field', table, column: pick.field }} material={materialIn(pick.field)} name={pick.field} />}
        <PanelButton row className="h-7" disabled={!pivot} onClick={() => void copy()} title="The pivot as shown, exact values, tab separated, to paste into Excel" data-slot="pivot-copy">
          <ClipboardCopy className="size-3" /> Copy for Excel
        </PanelButton>
        <SaidLine said={copied} inline slot="pivot-copied" />
      </div>
      {pivot && (
        <div className="shrink-0 px-2 py-1 text-muted-foreground" data-slot="pivot-line">
          {fmt(pivot.leaves)} lea{pivot.leaves === 1 ? 'f' : 'ves'} under {crumbs}
          {Object.keys(when).length > 0 ? ', filtered' : ''};{' '}
          {pivot.adds_up ? 'each total the sum of its cells' : 'each cell and total worked out again on its own leaves, weighted by its rule, not summed'}.
          {pivot.said.map((s) => (
            <span key={s}> {s}</span>
          ))}
        </div>
      )}
      {error && <SaidLine said={refused(error)} slot="pivot-error" />}
      <div className="min-h-0 flex-1 overflow-auto">
        {pivot && (
          <table className="border-separate border-spacing-0 tabular-nums" data-slot="pivot-table" data-rows={pivot.rows.length} data-columns={pivot.columns.length}>
            <thead className="sticky top-0 z-10 bg-card">
              <tr>
                <th className="sticky left-0 z-20 border-b border-border bg-card px-2 py-1 text-left font-semibold whitespace-nowrap" data-slot="pivot-corner">
                  {pivot.down} \ {pivot.across} <span className="font-normal text-muted-foreground">{unitLabel(pivot.unit)}</span>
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
        )}
        {!pivot && !error && numbers.length === 0 && <div className="p-3 text-muted-foreground">This table has no fields of numbers to pivot.</div>}
      </div>
    </div>
  );
}
