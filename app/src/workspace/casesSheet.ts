// What the Cases page shows (decision 0137, CL2): the levers or the cases, the case picked, and what they're judged by. Kept
// here so a number right-clicked on another page can open its case, and remembered from page to page.
export type CasesSheet = 'levers' | 'cases';
export type MeasureKey = 'finish' | 'coal' | 'waste' | 'ratio' | 'waited';
export interface CasesLook {
  sheet: CasesSheet;
  /** The case picked, by name; empty is the scenario as it is. */
  pick: string;
  measure: MeasureKey;
}
let look: CasesLook = { sheet: 'levers', pick: '', measure: 'finish' };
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
