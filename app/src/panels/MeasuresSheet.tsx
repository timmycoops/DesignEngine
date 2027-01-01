import { Plus, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { type CalculatedColumn, type TableMeasure, tableMeasures } from '@/bridge';
import { IconButton, KitSheet, PanelButton, refused, type Said, SaidLine } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { useTableAnalyse } from './AnalyseView';
import { CalculatedEditor } from './CalculatedEditor';
import { shownFormula } from './calcFormula';
import { unitName } from './format';
import { measureFigure, newMeasure } from './measureSums';
import { useReadAgain } from './scriptNames';

/** What a measure is worked through on here: every row of the table. */
const WHOLE = { on: { when: {}, group: [], path: [] }, label: 'the whole table' };

/**
 * A table's measures (Table calculations plan, TC6; decision 0156): numbers a planner writes once, by the table's own
 * fields, each worked on the totals of whatever it's shown for. The strip, month, case and report all read them from here.
 * A row a measure, with what the whole table comes to; its name opens its formula above the list.
 */
export function MeasuresSheet({ table, onClose }: { table: { id: string; name: string }; onClose: () => void }) {
  const { runRecord, summary } = useWorkspace();
  const lists = useTableAnalyse(table.id);
  const [measures, setMeasures] = useState<TableMeasure[] | null>(null);
  const [open, setOpen] = useState<{ editing: CalculatedColumn | null } | null>(null);
  const [said, setSaid] = useState<Said | null>(null);
  const revision = (summary?.objects ?? []).find((o) => o.id === table.id)?.revision ?? -1;
  const again = useReadAgain((measures?.length ?? 0) > 0, table.id);
  useEffect(() => {
    let live = true;
    void tableMeasures(table.id)
      .then((m) => live && setMeasures(m))
      .catch((e) => live && setSaid(refused(String(e))));
    return () => {
      live = false;
    };
  }, [table.id, revision, again]);
  const takeOut = async (name: string) => {
    const reply = await runRecord('table.remove_column', { table: table.id, column: name });
    setSaid(reply.error ? refused(reply.error) : null);
    if (!reply.error && open?.editing?.name === name) setOpen(null);
  };
  return (
    <KitSheet title={`Measures of ${table.name}`} line="A measure is written once. Blocks, strips, months, cases and the report all read it from here, always worked on the totals." onClose={onClose} aside={<SaidLine said={said} inline slot="measures-said" />}>
      <div className="min-h-0 flex-1 space-y-2 overflow-auto text-xs" data-slot="measures-sheet" data-measures={measures?.length ?? ''}>
        <PanelButton row variant={open && !open.editing ? 'default' : 'outline'} onClick={() => setOpen(open && !open.editing ? null : { editing: null })} data-slot="measures-add">
          <Plus className="size-3" /> Add a measure
        </PanelButton>
        {open && lists && (
          <CalculatedEditor
            key={open.editing?.name ?? '+'}
            table={table.id}
            numbers={lists.fields.filter((f) => !f.calculated || f.adds_up).map((f) => f.name)}
            editing={open.editing}
            picked={WHOLE}
            measures={open.editing?.name ?? newMeasure(lists.fields.map((f) => f.name))}
            onClose={() => setOpen(null)}
          />
        )}
        {measures?.length === 0 && !open && <p className="max-w-[60ch] text-muted-foreground">None yet. You choose the fields, so a strip ratio counts rehandle if you write it that way.</p>}
        {!!measures?.length && (
          <table className="w-full">
            <thead>
              <tr className="border-b border-border text-left text-muted-foreground">
                <th className="px-2 py-1 font-normal">Measure</th>
                <th className="px-2 py-1 font-normal">Formula</th>
                <th className="px-2 py-1 font-normal">Unit</th>
                <th className="px-2 py-1 text-right font-normal">Whole table</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {measures.map(({ column: c, whole, said: why }) => (
                <tr key={c.name} className={cn('border-b border-border/60 align-top', open?.editing?.name === c.name && 'bg-selection')} data-slot="measures-row" data-name={c.name} data-whole={whole ?? ''}>
                  <td className="px-2 py-1">
                    <button type="button" className="text-left font-semibold text-primary hover:underline" onClick={() => setOpen({ editing: c })} title="Open its formula" data-slot="measures-open">
                      {c.name}
                    </button>
                  </td>
                  <td className="px-2 py-1 font-mono break-words whitespace-pre-wrap">{shownFormula(c.name, c.script)}</td>
                  <td className="px-2 py-1">{unitName(c.unit ?? '')}</td>
                  <td className="px-2 py-1 text-right tabular-nums" title={why ?? undefined}>
                    {measureFigure(whole)}
                    {whole === null && why && <span className="block text-warning">{why}</span>}
                  </td>
                  <td className="py-0.5 text-right">
                    <IconButton label={`Take ${c.name} out of the table (one undo puts it back)`} onClick={() => void takeOut(c.name)} data-slot="measures-out">
                      <Trash2 />
                    </IconButton>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </KitSheet>
  );
}
