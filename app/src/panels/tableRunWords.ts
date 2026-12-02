/**
 * A table's Run in words (decision 0117, decision 8), apart from the bridge so the app's tests read them. A planned run
 * here is what `table_run_steps` gives: its step of the table's list (null for reading its solids) and what it is.
 */
export interface PlannedWords {
  step: number | null;
  what: string;
}

/** What a Run did, in words: `Ran Base: Interrogate, the reserves dataflow and a script, one undo.` */
export function ranWords(name: string, plan: readonly PlannedWords[]): string {
  const whats = plan.map((p) => p.what);
  const list = whats.length < 2 ? (whats[0] ?? '') : `${whats.slice(0, -1).join(', ')} and ${whats[whats.length - 1]}`;
  return `Ran ${name}: ${list}${plan.length > 1 ? ', one undo' : ''}.`;
}

/** The line shown while a run is going: `2 of 3: the reserves dataflow`. */
export const runningWords = (at: number, plan: readonly PlannedWords[]) => `${at + 1} of ${plan.length}: ${plan[at]?.what ?? ''}`;

/** Why a run was refused, the step it was named: `Base step 2 (a script) was refused, so nothing this Run did is kept: …`. */
export function refusedWords(name: string, p: PlannedWords, why: string): string {
  const at = p.step === null ? '' : ` step ${p.step + 1}`;
  return `${name}${at} (${p.what}) was refused, so nothing this Run did is kept: ${why}`;
}

