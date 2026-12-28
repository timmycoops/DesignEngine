// Which sheet the Trucks page is on (decision 0136, TH2): what the schedule wanted and who waited, the fleets, or the cycle
// times. Kept here so Settings and a check line can open one, and remembered from page to page.
export type TrucksSheet = 'result' | 'fleets' | 'cycles';
let sheet: TrucksSheet = 'result';
const listeners = new Set<() => void>();
export const trucksSheet = () => sheet;
export const onTrucksSheet = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export function showTrucksSheet(next: TrucksSheet) {
  if (next === sheet) return;
  sheet = next;
  for (const f of listeners) f();
}
