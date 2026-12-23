// Which sheet the Dependencies page is on (decision 0134): the rules, or their release logic played on the pit. Kept
// here as the side lays itself out by it (the pit beside the page), and remembered from page to page.
export type DependenciesSheet = 'rules' | 'release';
let sheet: DependenciesSheet = 'rules';
const listeners = new Set<() => void>();
export const dependenciesSheet = () => sheet;
export const onDependenciesSheet = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export function showDependenciesSheet(next: DependenciesSheet) {
  if (next === sheet) return;
  sheet = next;
  for (const f of listeners) f();
}
