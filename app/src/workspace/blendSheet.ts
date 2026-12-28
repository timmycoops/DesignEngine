// Which sheet the Blend page is on (decision 0135): what the coal came to, where it goes, the scenarios beside each other,
// the products and their specs, what they sell for, what feeds the plant, the plant, or its stockpiles. Kept here so Settings and a check line
// can open one, and remembered from page to page.
export type BlendSheet = 'result' | 'flow' | 'compare' | 'products' | 'prices' | 'feed' | 'plant' | 'stockpiles';
let sheet: BlendSheet = 'result';
const listeners = new Set<() => void>();
export const blendSheet = () => sheet;
export const onBlendSheet = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export function showBlendSheet(next: BlendSheet) {
  if (next === sheet) return;
  sheet = next;
  for (const f of listeners) f();
}
