// Which sheet the Hauls page is on (decision 0139, DH4): what the run's hauls came to, how close
// that is to the best, the roads, or how fast the trucks go on
// them; and whether the way a load went is drawn on the pit. Kept here so Settings and a check line can open one, and
// remembered from page to page.
export type HaulsSheet = 'result' | 'best' | 'roads' | 'speeds';
let sheet: HaulsSheet = 'result';
let onPit = true;
const listeners = new Set<() => void>();
export const haulsSheet = () => sheet;
export const haulOnPit = () => onPit;
export const onHaulsSheet = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export function showHaulsSheet(next: HaulsSheet) {
  if (next === sheet) return;
  sheet = next;
  for (const f of listeners) f();
}
export function showHaulOnPit(next: boolean) {
  if (next === onPit) return;
  onPit = next;
  for (const f of listeners) f();
}
