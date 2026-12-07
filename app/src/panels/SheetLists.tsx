import { Braces, Split, Table2 } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { type Dataflow, objectDetails, type ParameterTable } from '@/bridge';
import { CellInput, Check, ok, PanelButton, refused, type Said, SaidLine } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';
import { changedValues, paramLabel, rowLabel, valuesRow, withValues } from './parameterRows';

/** An object's revision as the project holds it, so a list reads it again when it's saved anew or undone. */
function useRevision(id: string): number {
  const { summary } = useWorkspace();
  return summary?.objects.find((o) => o.id === id)?.revision ?? 0;
}

/**
 * A parameter table read as the prototype has it (Tim, 8 December): one of its rows at a time (coal, waste), each
 * parameter a line with its value and unit, the values changed marked with what they were. Save and run writes the
 * table's next revision then runs the table: one undo each.
 */
export function ParameterValues({ id, name, onRun, running, slot = 'parameter-values' }: { id: string; name: string; onRun: () => void; running: boolean; slot?: string }) {
  const { runRecord } = useWorkspace();
  const revision = useRevision(id);
  const [table, setTable] = useState<ParameterTable | null>(null);
  const [row, setRow] = useState<number | null>(null);
  const [typed, setTyped] = useState<Map<string, string>>(new Map());
  const [said, setSaid] = useState<Said | null>(null);
  useEffect(() => {
    let live = true;
    void objectDetails(id).then((d) => {
      if (!live || d.measures.kind !== 'parameter_table') return;
      setTable(d.measures.parameters);
      setTyped(new Map());
    });
    return () => {
      live = false;
    };
  }, [id, revision]);
  const changed = useMemo(() => (table ? changedValues(table, typed) : []), [table, typed]);
  if (!table) return <div className="text-xs text-muted-foreground">Opening {name}…</div>;
  const at = row ?? valuesRow(table);
  const r = table.rows[at];
  const key = (column: string) => `${at}|${column}`;
  const saveAndRun = async () => {
    const next = withValues(table, typed);
    if (typeof next === 'string') return setSaid(refused(next));
    const reply = await runRecord('parameters.save', { table: id, name, content: next });
    if (reply.error) return setSaid(refused(reply.error));
    setSaid(ok(`${changed.length} value${changed.length === 1 ? '' : 's'} saved; running the table.`));
    onRun();
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2 text-xs" data-slot={slot} data-table={id}>
      <div className="sticky top-0 z-10 flex flex-wrap items-center gap-2 border-b border-border bg-card pb-2" data-slot="parameters-runbox">
        {changed.length > 0 ? (
          <>
            <PanelButton row variant="default" disabled={running} onClick={() => void saveAndRun()} data-slot="parameters-save-run" title="Saves the table's values as its next revision, then runs the table">
              Save and run · {changed.length} change{changed.length === 1 ? '' : 's'}
            </PanelButton>
            <PanelButton row onClick={() => setTyped(new Map())} data-slot="parameters-put-back">
              As they were
            </PanelButton>
          </>
        ) : (
          <PanelButton row variant="default" disabled={running} onClick={onRun} data-slot="parameters-run" title="Runs the table's steps in order, one undo">
            {running ? 'Running…' : 'Run'}
          </PanelButton>
        )}
        <SaidLine said={said} inline slot="parameters-said" />
        {!said && <span className="text-muted-foreground">{changed.length ? 'Not saved yet.' : 'Change a value, then Save and run.'}</span>}
      </div>
      {table.rows.length > 1 && (
        <div className="flex flex-wrap items-center gap-1" data-slot="parameters-rows">
          <span className="text-muted-foreground">For</span>
          {table.rows.map((x, i) => (
            <PanelButton key={i} row variant={i === at ? 'default' : 'outline'} onClick={() => setRow(i)} aria-pressed={i === at} data-row={i}>
              {rowLabel(table, x)}
            </PanelButton>
          ))}
        </div>
      )}
      <div className="text-muted-foreground">
        {name}
        {table.rows.length > 1 ? `, ${rowLabel(table, r)}` : ''}. Blank is not set in this row: another row or table gives it.
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden" data-slot="parameters-list">
        {table.columns.map((c) => {
          const saved = r?.values[c.name];
          const shown = typed.get(key(c.name)) ?? (saved === undefined ? '' : String(saved));
          const edited = typed.has(key(c.name)) && shown !== (saved === undefined ? '' : String(saved));
          return (
            <div key={c.name} className={cn('grid grid-cols-[minmax(0,1fr)_6rem_3rem] items-center gap-2 rounded px-1 py-0.5', edited && 'bg-edited/10')} data-param={c.name} title={c.note}>
              <label htmlFor={`pv-${id}-${c.name}`} className="min-w-0">
                <span className="block truncate">{paramLabel(c.name)}</span>
                <small className="block truncate text-[10px] text-muted-foreground">
                  {c.name}
                  {edited ? ` · was ${saved === undefined ? 'not set' : saved}` : ''}
                </small>
              </label>
              <CellInput
                id={`pv-${id}-${c.name}`}
                className="border-input bg-input/20"
                value={shown}
                numeric={!c.text}
                edited={edited}
                inputMode={c.text ? undefined : 'decimal'}
                label={`${paramLabel(c.name)}, ${rowLabel(table, r)}`}
                onChange={(v) => setTyped((m) => new Map(m).set(key(c.name), v))}
                onKeyDown={(e) => e.key === 'Enter' && changed.length > 0 && void saveAndRun()}
              />
              <span className="truncate text-muted-foreground">{c.unit ?? ''}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

/**
 * A dataflow's steps read top down as the prototype has them (Tim, 8 December): each with its tick, untick to run
 * without it. A tick writes the dataflow's next revision at once, one undo; Run then runs the table with it.
 */
export function DataflowSteps({ id, name }: { id: string; name: string }) {
  const { runRecord } = useWorkspace();
  const revision = useRevision(id);
  const [flow, setFlow] = useState<Dataflow | null>(null);
  const [said, setSaid] = useState<Said | null>(null);
  useEffect(() => {
    let live = true;
    void objectDetails(id).then((d) => live && d.measures.kind === 'dataflow' && setFlow(d.measures.dataflow));
    return () => {
      live = false;
    };
  }, [id, revision]);
  if (!flow) return <div className="text-xs text-muted-foreground">Opening {name}…</div>;
  const turn = async (i: number, on: boolean) => {
    const content = { ...flow, steps: flow.steps.map((s, j) => (j === i ? { ...s, on: on ? undefined : false } : s)) };
    setFlow(content);
    const reply = await runRecord('dataflow.save', { dataflow: id, name, content });
    const step = flow.steps[i].step.replaceAll('_', ' ');
    setSaid(reply.error ? refused(reply.error) : ok(`${step} ${on ? 'on' : 'off'}: Run to see it. One undo puts it back.`));
  };
  return (
    <div className="flex flex-col text-xs" data-slot="dataflow-steps" data-dataflow={id}>
      {flow.steps.map((s, i) => {
        const on = s.on !== false;
        const Icon = s.formula ? Braces : s.table ? Table2 : s.allocation ? Split : null;
        return (
          <div key={`${i}:${s.step}`} className={cn('flex min-w-0 items-center gap-1.5 rounded px-1 py-0.5 hover:bg-muted/60', !on && 'text-muted-foreground')} data-step={s.step}>
            <Check checked={on} onChange={(v) => void turn(i, v)} label={`Run ${s.step.replaceAll('_', ' ')}`} />
            <span className="w-5 shrink-0 text-right text-muted-foreground tabular-nums">{i + 1}</span>
            {Icon && <Icon className="size-3.5 shrink-0 text-muted-foreground" />}
            <span className={cn('min-w-0 truncate', !on && 'line-through')}>{s.step.replaceAll('_', ' ')}</span>
            {Object.keys(s.settings ?? {}).length > 0 && <span className="ml-auto shrink-0 text-muted-foreground">{Object.keys(s.settings ?? {}).length} setting{Object.keys(s.settings ?? {}).length === 1 ? '' : 's'}</span>}
          </div>
        );
      })}
      <SaidLine said={said} slot="dataflow-steps-said" />
    </div>
  );
}
