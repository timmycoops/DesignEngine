// Which sheet the Costs page is on (decision 0139, DH5): what the run cost, or the rates. Kept here so Settings can open one,
// and remembered from page to page.
export type CostsSheet = 'result' | 'rates';
let sheet: CostsSheet = 'result';
const listeners = new Set<() => void>();
export const costsSheet = () => sheet;
export const onCostsSheet = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export function showCostsSheet(next: CostsSheet) {
  if (next === sheet) return;
  sheet = next;
  for (const f of listeners) f();
}
