// How the Names page draws its names (decision 0134, DP4): each a colour, the same in its line, the stacks and on the pit;
// and where a new name goes in the deposit's order. Pure, so the tests run it without the app.

/** No red among them: red wants a name. */
const NAME_COLOURS: readonly number[] = [0x2f7ed8, 0x3ca951, 0xf5a623, 0x8e5bd0, 0x17a2b8, 0xc2569b, 0x8a6d3b, 0x6b8e23, 0x4a5fc1, 0x00897b, 0xb8860b, 0x7d8a99];
export const WANTS_NAME = 0xdc2626;

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

/** A name's colour by its place among its level's. */
export function nameColour(names: readonly { name: string; level: string }[], name: string): number {
  const of = names.find((x) => same(x.name, name));
  const k = of ? names.filter((x) => same(x.level, of.level)).indexOf(of) : -1;
  return k < 0 ? 0x9ca3af : colourAt(k);
}
export const colourAt = (k: number) => NAME_COLOURS[k % NAME_COLOURS.length];

/** The names top down with a new one put by what's named above it in its own stack, or else below it. */
export function orderWith(order: readonly string[], name: string, stack: readonly { name: string | null }[], at: number): string[] {
  if (order.some((x) => same(x, name))) return [...order];
  const place = (w: { name: string | null }) => (w.name ? order.findIndex((x) => same(x, w.name!)) : -1);
  const above = stack.slice(0, at).map(place).filter((k) => k >= 0).pop(), below = stack.slice(at + 1).map(place).find((k) => k >= 0);
  const k = above !== undefined ? above + 1 : (below ?? order.length);
  return [...order.slice(0, k), name, ...order.slice(k)];
}

/** Where each bed of a column is drawn: coal deeper than waste, so its word reads first. */
export const [COAL_BED, WASTE_BED, BED_GAP] = [22, 15, 2];
export function bedsAt(words: readonly { coal: boolean }[], all: boolean): { y: number; h: number }[] {
  let y = 0;
  return words.map((w) => {
    const h = w.coal || all ? COAL_BED : WASTE_BED, at = { y, h };
    y += h + BED_GAP;
    return at;
  });
}
