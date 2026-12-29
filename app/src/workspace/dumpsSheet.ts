// Which sheet the Dumps page is on (decision 0139, DH2): what the run did with its dumps, where waste goes, or what opens
// each dump. Kept here so Settings and a check line can open one, and remembered from page to page.
export type DumpsSheet = 'result' | 'lines' | 'releases';
let sheet: DumpsSheet = 'result';
const listeners = new Set<() => void>();
export const dumpsSheet = () => sheet;
export const onDumpsSheet = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export function showDumpsSheet(next: DumpsSheet) {
  if (next === sheet) return;
  sheet = next;
  for (const f of listeners) f();
}
