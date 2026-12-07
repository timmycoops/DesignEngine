/**
 * A table's last Run, so its tab can show what it changed (decision 0121, decision 9; ws5): the table's revision before
 * it, which the engine still reads while undo keeps it, and the undo mark Put it back goes to. Kept while the app is open,
 * not saved: a project opened again shows its numbers as they are.
 */
export interface RunSeen {
  /** The table's revision before the Run. */
  before: number;
  /** The last revision the Run wrote: its differences show while the table is at it, not after another change. */
  after: number;
  /** Where undo goes back to for the whole Run. */
  mark: number;
  /** Counts the runs, so a tab reads the newest afresh. */
  n: number;
}

const runs = new Map<string, RunSeen>();
const listeners = new Set<() => void>();
let count = 0;
const notify = () => listeners.forEach((f) => f());

export const runOf = (table: string): RunSeen | null => runs.get(table) ?? null;
export const onRuns = (f: () => void) => {
  listeners.add(f);
  return () => void listeners.delete(f);
};

/** A Run done on the table: its revision before, the last it wrote, and the undo mark before it. */
export function ranFrom(table: string, before: number, after: number, mark: number) {
  runs.set(table, { before, after, mark, n: ++count });
  notify();
}

/** The Run's differences no longer shown: put back, or another project opened. */
export function forgetRun(table: string | null = null) {
  if (table === null) runs.clear();
  else runs.delete(table);
  notify();
}

/** What a run's record says it read and wrote, as much as `revisionsRun` needs. */
export interface RunWrote {
  inputs: { id: string; revision: number }[];
  outputs: { id: string; revision: number; change: string }[];
}

/**
 * The table's revision before a Run and the last one it wrote, from the runs' own records: the revision the first run
 * that revised it read (else the one before its first), and the last it wrote. None when the Run left the table as it was.
 */
export function revisionsRun(table: string, records: RunWrote[]): { before: number; after: number } | null {
  const at = records.findIndex((r) => r.outputs.some((o) => o.id === table && o.change === 'revised'));
  if (at < 0) return null;
  const wrote = records.flatMap((r) => r.outputs.filter((o) => o.id === table && o.change === 'revised').map((o) => o.revision));
  const read = records[at].inputs.find((i) => i.id === table)?.revision;
  const first = Math.min(...wrote);
  return { before: read !== undefined && read < first ? read : first - 1, after: Math.max(...wrote) };
}
