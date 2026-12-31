import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { type CaseState, caseState, type DataflowState } from '@/bridge';
import { ok, refused, type Said, SaidLine, StatusBadge } from '@/design-system/kit';
import { type RunDeps, runTableSteps } from './tableRun';
import { useWorkspace } from '@/workspace/context';
import { caseOpen, onItem } from '@/workspace/tablesSide';
import { useCases } from './CasesBar';
import { CaseSwitcher } from './CaseSwitcher';
import { toRun } from './flowStages';
import { revisionsOf } from './objectsOnce';

/**
 * Runs a table (decision 0115, 5c-2: one Run): its reserves dataflow again, then its row steps after final, in one run
 * and one undo. Out of date only, `stale`, runs it only where it is; any of its dataflows picked runs the whole table.
 */
export async function runCaseDataflows(table: { id: string; name: string }, _state: CaseState, what: 'stale' | 'all' | DataflowState, deps: RunDeps): Promise<Said> {
  if (what === 'stale') {
    const now = await caseState(table.id);
    if (now.dataflows.every((d) => d.up_to_date)) return ok('Nothing was out of date.');
  }
  // Its steps in order, as Build's Run runs them (decision 0117, decision 8): one undo.
  return runTableSteps(table, deps);
}

/** The table the top row runs: the one whose tab is in front, or was last (decision 0117, decision 4). */
export function useCaseOpen(): string | null {
  return useSyncExternalStore(onItem, caseOpen);
}

/**
 * Run on the Tables side's top row (decision 0108, workstream 4): the table in front, its tab being the table (decision
 * 0117, decision 4: no picker here); Run, its steps, what's out of date or all; and whether it's up to date, with why
 * when it isn't.
 */
export function CaseRun({ of, compact = false, onSaid }: { of?: string; compact?: boolean; onSaid?: (said: Said | null) => void } = {}) {
  const { summary, runRecord, undoTo } = useWorkspace();
  const cases = useCases();
  const front = useCaseOpen();
  const picked = of ?? front;
  const table = cases.heads.find((h) => h.table === picked) ?? null;
  const other = picked && !table ? summary?.objects.find((o) => o.id === picked) : undefined;
  const changed = useMemo(() => revisionsOf(summary?.objects), [summary]);
  const [state, setState] = useState<CaseState | null>(null);
  const [running, setRunning] = useState(false);
  const [ownSaid, setOwnSaid] = useState<Said | null>(null);
  // A table's own ▾ says what its run did where the table says everything else (decision 0144).
  const setSaid = onSaid ?? setOwnSaid;

  // Whether each of the case's dataflows is up to date, read again whenever anything moves.
  useEffect(() => {
    if (!table) return setState(null);
    let current = true;
    void caseState(table.table)
      .then((s) => current && setState(s))
      .catch(() => current && setState(null));
    return () => {
      current = false;
    };
  }, [table?.table, changed]);
  useEffect(() => setOwnSaid(null), [table?.table]);

  const stale = toRun(state?.dataflows ?? [], false);
  if (compact && !table) return null;
  if (!table)
    return (
      <span className="ml-3 text-xs text-muted-foreground" data-slot="case-run" data-case="">
        {other ? `${other.name}: Run is on its Home tab` : 'Open a table to run it here'}
      </span>
    );
  const run = async (what: 'stale' | 'all' | DataflowState) => {
    if (!state) return;
    setRunning(true);
    setSaid(null);
    try {
      setSaid(await runCaseDataflows({ id: table.table, name: table.name }, state, what, { runRecord, undoTo }));
    } catch (e) {
      setSaid(refused(String(e)));
    } finally {
      setRunning(false);
    }
  };
  // Beside a table's own Run in the frame (Tim, 8 December; 0144): ▾, a menu, listing what Run runs; nothing for a table with no
  // reserves dataflow, whose Run is the button alone.
  if (compact)
    return (
      <div className="flex items-center" data-slot="case-run" data-case={table.table}>
        <CaseSwitcher compact state={state} open={null} running={running} onRun={(w) => void run(w)} />
      </div>
    );
  return (
    <div className="ml-3 flex min-w-0 items-center gap-2 text-xs" data-slot="case-run" data-case={table.table}>
      <span className="text-muted-foreground">Table</span>
      <span className="max-w-48 truncate font-semibold" title="The table in front: pick another's tab to run it" data-slot="case-name">
        {table.name}
        {table.base ? ' (Base)' : ''}
      </span>
      <CaseSwitcher state={state} open={null} running={running} onRun={(w) => void run(w)} />
      {state &&
        (stale.length === 0 ? (
          <StatusBadge tone="ok" title="Every dataflow of the case has run on what it reads as it stands">
            ✓ Up to date
          </StatusBadge>
        ) : (
          <StatusBadge tone="warning" title={stale.map((d) => `${d.name}: ${d.why.join('; ')}`).join('\n')}>
            Out of date
          </StatusBadge>
        ))}
      {running && <span className="text-muted-foreground">Running…</span>}
      <SaidLine said={ownSaid} oneLine inline slot="case-run-said" />
    </div>
  );
}
