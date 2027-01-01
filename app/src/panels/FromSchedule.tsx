import { X } from 'lucide-react';
import { useMemo, useState } from 'react';
import { Check, IconButton, PanelButton, refused, type Said, SaidLine, Select } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { READ_LABELS, READ_TIPS, READS, scheduleColumns, type Ticked } from './scheduleColumns';
import { useScenarios } from './scriptNames';

/**
 * From the schedule (decision 0152): a scenario, then a tick for each process and what of it is wanted, put on the table
 * as calculated columns in one step. They read the run where it stands, so running the scenario again moves them.
 */
export function FromSchedule({ table, taken, onClose }: {
  /** The table; null, the Objects table. */
  table: string | null;
  /** The names its columns have. */
  taken: readonly string[];
  onClose: () => void;
}) {
  const { runRecord } = useWorkspace();
  const scenarios = useScenarios();
  const [picked, setPicked] = useState<string | null>(null);
  const [ticked, setTicked] = useState<Ticked[]>([]);
  const [said, setSaid] = useState<Said | null>(null);
  // The first one that's been run, until one is picked.
  const scenario = scenarios?.find((s) => s.id === picked) ?? scenarios?.find((s) => s.run !== null) ?? scenarios?.[0] ?? null;
  const columns = useMemo(() => (scenario ? scheduleColumns(scenario, ticked, (scenarios?.length ?? 0) > 1, taken) : []), [scenario, ticked, scenarios, taken]);
  const tick = (t: Ticked, on: boolean) => setTicked((all) => [...all.filter((o) => o.process !== t.process || o.read !== t.read), ...(on ? [t] : [])]);

  const put = async () => {
    const [column, ...also] = columns;
    const outcome = await runRecord('table.calculate', { ...(table ? { table } : { objects: true }), column, also });
    if (outcome.error) return setSaid(refused(outcome.error));
    onClose();
  };

  return (
    <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-muted/20 p-2" data-slot="from-schedule">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <span className="font-medium">From the schedule</span>
        {scenario && (
          <Select value={scenario.id} aria-label="The scenario read" onChange={(e) => setPicked(e.target.value)}>
            {scenarios?.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
              </option>
            ))}
          </Select>
        )}
        <span className="text-muted-foreground" data-slot="from-schedule-run">
          {scenarios === null ? '' : !scenario ? 'This project has no scenario yet: make one on the Schedule side' : scenario.run === null ? 'Not run yet, so the columns stay blank until it is' : `Its last run, run ${scenario.run}. Run it again and these follow`}
        </span>
        <IconButton label="Close From the schedule" className="ml-auto" onClick={onClose}>
          <X />
        </IconButton>
      </div>
      {scenario && scenario.processes.length > 0 && (
        <div className="max-h-56 overflow-auto pb-2">
          <table className="text-xs">
            <thead>
              <tr className="text-left text-muted-foreground">
                <th className="pr-6 font-normal">Process</th>
                {READS.map((r) => (
                  <th key={r} className="px-3 text-center font-normal" title={READ_TIPS[r]}>
                    {READ_LABELS[r]}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {scenario.processes.map(([process, unit]) => (
                <tr key={process}>
                  <td className="py-0.5 pr-6">
                    {process}
                    {unit && <span className="text-muted-foreground"> {unit}</span>}
                  </td>
                  {READS.map((read) => (
                    <td key={read} className="px-3 text-center">
                      <Check checked={ticked.some((t) => t.process === process && t.read === read)} onChange={(on) => tick({ process, read }, on)} label={`${process}, ${READ_LABELS[read]}`} />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <span className="min-w-0 truncate text-muted-foreground" title={columns.map((c) => c.name).join(', ')} data-slot="from-schedule-names">
          {columns.length > 0 ? columns.map((c) => c.name).join(', ') : 'Tick what you want as columns'}
        </span>
        <span className="ml-auto flex items-center gap-1">
          <SaidLine said={said} inline />
          <PanelButton variant="default" row disabled={columns.length === 0} onClick={() => void put()} title="Put them on the table in one step, one undo. Each is a formula you can open and change">
            {columns.length > 1 ? `Put ${columns.length} columns on` : 'Put on the table'}
          </PanelButton>
        </span>
      </div>
    </div>
  );
}
