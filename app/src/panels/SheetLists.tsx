import { Braces, Split, Table2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { type Dataflow, objectDetails } from '@/bridge';
import { Check, ok, refused, type Said, SaidLine } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';

/** An object's revision as the project holds it, so a list reads it again when it's saved anew or undone. */
function useRevision(id: string): number {
  const { summary } = useWorkspace();
  return summary?.objects.find((o) => o.id === id)?.revision ?? 0;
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
