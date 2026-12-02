import { joinRuns, type PlannedRun, type RunRecord, tableRunSteps, undoMark } from '@/bridge';
import { ok, refused, type Said } from '@/design-system/kit';
import { ranWords, refusedWords, runningWords } from './tableRunWords';

/**
 * Run on a table (decision 0117, decision 8; the Build a table plan's workstream 2b): the runs the engine says it will make
 * (`table_run_steps`), one at a time so each shows its progress, Cancel between them, joined as one undo. A run refused, or
 * Cancel, takes back everything the Run did, so the table is as it was.
 */

export interface RunDeps {
  runRecord: (name: string, params: Record<string, unknown>) => Promise<{ record?: RunRecord; error?: string }>;
  undoTo: (mark: number) => Promise<void>;
}

/**
 * Runs a table's steps: `onStep` told before each, `cancelled` asked between them. With `only` (a block or strip), its
 * reserves dataflow alone on those blocks.
 */
export async function runTableSteps(table: { id: string; name: string }, deps: RunDeps, onStep: (line: string) => void = () => {}, cancelled: () => boolean = () => false, only: string[] = []): Promise<Said> {
  let plan: PlannedRun[];
  try {
    plan = await tableRunSteps(table.id, only);
  } catch (e) {
    return refused(e instanceof Error ? e.message : String(e));
  }
  if (plan.length === 0) return ok(`${table.name} has nothing to run: add solids, or a step.`);
  const mark = await undoMark();
  let first: string | null = null;
  for (let at = 0; at < plan.length; at++) {
    if (cancelled()) {
      await deps.undoTo(mark);
      return refused(`Cancelled: nothing this Run did to ${table.name} is kept.`);
    }
    onStep(runningWords(at, plan));
    const reply = await deps.runRecord(plan[at].command, plan[at].params);
    if (reply.error || !reply.record) {
      await deps.undoTo(mark);
      return refused(refusedWords(table.name, plan[at], reply.error ?? 'nothing was made'));
    }
    first ??= reply.record.run;
  }
  if (plan.length > 1 && first) await joinRuns(mark, first);
  return ok(ranWords(table.name, plan));
}
