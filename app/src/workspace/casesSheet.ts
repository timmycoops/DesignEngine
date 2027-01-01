// What the Cases page shows (decision 0137, CL2, CL3): the levers, the cases or two of them side by side, the case picked, what
// they're judged by, and the case Play plays. Kept
// here so a number right-clicked on another page can open its case, and remembered from page to page.
export type CasesSheet = 'levers' | 'cases' | 'compare';
/** What the app works out of every run itself. */
export type BuiltMeasure = 'finish' | 'coal' | 'waste' | 'ratio' | 'waited' | 'product' | 'worth' | 'cost' | 'a_bcm' | 'in_ramps' | 'left' | 'no_way_out';
/** Or one of the scheduled table's own measures, by its name (0156). */
export type MeasureKey = BuiltMeasure | `own:${string}`;
export interface CasesLook {
  sheet: CasesSheet;
  /** The case picked, by name; empty is the scenario as it is. */
  pick: string;
  measure: MeasureKey;
  /** The two Compare holds side by side, by name; empty is the scenario as it is. */
  from: string;
  to: string;
  /** The case Play plays in place of its scenario's own run (CL3): by its scenario and its name. */
  played: { schedule: string; name: string } | null;
  /** Whether a case for each first block of a ramp is being made (0142): of the ramp at a row of the dependencies, from 0, or the first. */
  ramps: { row: number | null } | null;
}
let look: CasesLook = { sheet: 'levers', pick: '', measure: 'finish', from: '', to: '', played: null, ramps: null };
const listeners = new Set<() => void>();
export const casesLook = () => look;
export const onCasesLook = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export function setCasesLook(next: Partial<CasesLook>) {
  look = { ...look, ...next };
  for (const f of listeners) f();
}
