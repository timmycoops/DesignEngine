/**
 * What on screen is off the one look (decision 0145): words at a size that isn't one of the four, and dates as the engine
 * writes them. Boxes are left out, since what's typed there is what the engine reads, and so are a table's own cells
 * (`data-own-words`), which show what the table holds. A chart is a picture, so its words are held by tests/look.test.mjs.
 * And a card inside another box: a page's boxes are one deep (decision 0146).
 */
const SIZES = new Set([12, 13, 15, 18]);
const DATE = /\b\d{4}-\d{2}(-\d{2})?\b/;

/** What draws a line all the way round itself. */
function boxed(el: Element): boolean {
  const s = getComputedStyle(el);
  return [s.borderTopWidth, s.borderRightWidth, s.borderBottomWidth, s.borderLeftWidth].every((w) => Number.parseFloat(w) > 0) && s.borderTopColor !== 'rgba(0, 0, 0, 0)' && s.borderTopColor !== 'transparent';
}

export function offLook(root: Element | null = document.body): { sizes: string[]; dates: string[]; boxes: string[] } {
  const [sizes, dates, boxes] = [new Set<string>(), new Set<string>(), new Set<string>()];
  if (!root) return { sizes: [], dates: [], boxes: [] };
  const slot = (el: Element) => el.closest('[data-slot]')?.getAttribute('data-slot') ?? el.tagName.toLowerCase();
  for (const card of root.querySelectorAll('[data-card]')) {
    if (card.getClientRects().length === 0) continue;
    // A window over the page has its own edge, and what's in it starts again.
    for (let el = card.parentElement; el && el !== root && !el.matches('[role="dialog"]'); el = el.parentElement) if (boxed(el)) boxes.add(`${slot(card)} in ${slot(el)}`);
  }
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const words = node.textContent?.trim() ?? '';
    const el = node.parentElement;
    if (!words || !el || el.getClientRects().length === 0 || el.closest('script, style, option')) continue;
    const near = `${el.closest('[data-slot]')?.getAttribute('data-slot') ?? el.tagName.toLowerCase()}: ${words.slice(0, 40)}`;
    const size = Math.round(Number.parseFloat(getComputedStyle(el).fontSize) * 10) / 10;
    if (!SIZES.has(size)) sizes.add(`${size} px, ${near}`);
    if (DATE.test(words) && !el.closest('[data-own-words], input, textarea, .cm-editor, select')) dates.add(near);
  }
  return { sizes: [...sizes], dates: [...dates], boxes: [...boxes] };
}

/** What every picture a check took showed off the look, for its results. */
const seen = { sizes: new Set<string>(), dates: new Set<string>(), boxes: new Set<string>(), pictures: 0 };
export function noteLook(): void {
  const off = offLook();
  off.sizes.forEach((w) => seen.sizes.add(w));
  off.dates.forEach((w) => seen.dates.add(w));
  off.boxes.forEach((w) => seen.boxes.add(w));
  seen.pictures++;
}
export const lookSeen = () => (seen.pictures === 0 ? null : { pictures: seen.pictures, sizes: [...seen.sizes], dates: [...seen.dates], boxes: [...seen.boxes] });
