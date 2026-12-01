import type { Attributes } from '../filters.ts';

/**
 * Make a table (the Build Plan's "Make a table plan", decision 0116): block solids made a reserves table by four
 * questions in a planner's words. Which blocks, which geology, how they're worked out, what it's called; what will happen
 * said before it does; four lines ticked off while it's made. Kept free of React, so the tests can read it.
 */

/** How the blocks are worked out (decision 4): like a table already made, a recipe from the library, or a fresh starter. */
export type Recipe = { kind: 'like'; table: string; name: string } | { kind: 'library'; dataflow: string; name: string } | { kind: 'starter' } | null;

/** What the blocks asked are, from their attributes: how many, coal and waste, and which strips. */
export interface Blocks {
  count: number;
  coal: number;
  waste: number;
  strips: string[];
}

/** The answers so far. */
export interface Answers {
  blocks: Blocks;
  /** Where the blocks are: a layer's name, or "picked on Design". */
  from: string;
  model: string | null;
  interrogate: boolean;
  recipe: Recipe;
  name: string;
  move: boolean;
  /** Names an object or a layer has already: the table's own and its solids layer's must be free. */
  taken: readonly string[];
}

const material = (a: Attributes | undefined) => String(a?.material ?? '').trim().toLowerCase();

/** Natural order: 2 before 10. */
const natural = (a: string, b: string) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' });

/** The blocks' coal, waste and strips, by their `material` and `strip` attributes; one with neither is counted only. */
export function blocksOf(attributes: readonly Attributes[]): Blocks {
  const strips = new Set<string>();
  let coal = 0;
  let waste = 0;
  for (const a of attributes) {
    const m = material(a);
    if (m === 'coal') coal++;
    else if (m !== '') waste++;
    const s = a?.strip;
    if (s !== undefined && s !== null && String(s).trim() !== '') strips.add(String(s).trim());
  }
  return { count: attributes.length, coal, waste, strips: [...strips].sort(natural) };
}

/** Strips in words: `strips 1–6` where they run on by one, else listed, the first six and how many more. */
export function stripWords(strips: readonly string[]): string {
  if (strips.length === 0) return '';
  if (strips.length === 1) return `strip ${strips[0]}`;
  const numbers = strips.map(Number);
  if (numbers.every((n) => Number.isInteger(n)) && numbers.every((n, i) => i === 0 || n === numbers[i - 1] + 1)) return `strips ${strips[0]}–${strips[strips.length - 1]}`;
  const shown = strips.slice(0, 6).join(', ');
  return strips.length > 6 ? `strips ${shown} and ${strips.length - 6} more` : `strips ${shown}`;
}

const fmt = (n: number) => n.toLocaleString('en-AU');
const plural = (n: number, one: string, many = `${one}s`) => `${fmt(n)} ${n === 1 ? one : many}`;

/** The table's own layer, where its blocks are kept: `<name> solids` (decision 0110). */
export const solidsLayer = (name: string) => `${name.trim()} solids`;

const isTaken = (name: string, taken: readonly string[]) => taken.some((t) => t.trim().toLowerCase() === name.trim().toLowerCase());

/** Whether each of the four questions is answered (decision 3). */
export function answered(a: Answers): [boolean, boolean, boolean, boolean] {
  const name = a.name.trim();
  return [a.blocks.count > 0, !!a.model, a.recipe !== null, name !== '' && !isTaken(name, a.taken) && !isTaken(solidsLayer(name), a.taken)];
}

/** Why Make the table can't go yet, the first question that wants an answer, in words; none when it can. */
export function whyNot(a: Answers): string | null {
  const [blocks, model, recipe] = answered(a);
  const name = a.name.trim();
  if (!blocks) return a.from ? `No block solids on ${a.from}: cut blocks on Design first (Solids, Cut solids), or pick another layer.` : 'Pick the layer the blocks are on (question 1).';
  if (!model) return 'Pick the seam model the blocks were cut from (question 2).';
  if (!recipe) return 'Choose how the blocks are worked out (question 3).';
  if (name === '') return 'Give the table a name (question 4).';
  if (isTaken(name, a.taken)) return `There's already something called ${name}: change the name (question 4).`;
  if (isTaken(solidsLayer(name), a.taken)) return `There's already a layer called ${solidsLayer(name)}: change the name (question 4).`;
  return null;
}

/** The recipe in words, as the sentence says it. */
function recipeWords(r: Recipe): string {
  if (!r) return '';
  if (r.kind === 'like') return `a copy of ${r.name}'s recipe and settings`;
  if (r.kind === 'library') return `a copy of ${r.name}`;
  return 'a fresh starter recipe, its settings to fill in';
}

/** What Make the table will do, in one sentence (decision 6): all of it once every question is answered. */
export function whatHappens(a: Answers): string {
  const blocks = plural(a.blocks.count, 'block');
  if (whyNot(a) !== null) return `Makes a reserves table from ${blocks}${a.recipe ? `, worked out with ${recipeWords(a.recipe)}` : ''}.`;
  const interrogated = a.interrogate && a.blocks.coal > 0 ? `, the coal's qualities read from ${a.model}` : '';
  return `Makes ${a.name.trim()} from ${blocks}, ${a.move ? 'moved' : 'copied'} onto ${solidsLayer(a.name)}${interrogated}, worked out with ${recipeWords(a.recipe)}.`;
}

/** The four lines ticked off while it's made (decision 7), in the order done. */
export function progressLines(a: Answers): string[] {
  return [
    `${a.move ? 'Moving' : 'Copying'} ${plural(a.blocks.count, 'block')} onto ${solidsLayer(a.name)}`,
    a.interrogate && a.blocks.coal > 0 ? `Reading ${plural(a.blocks.coal, 'coal block')} from ${a.model}` : 'Using the qualities the blocks carry',
    `Working out every block with ${a.recipe?.kind === 'starter' ? 'the starter recipe' : 'its recipe'}`,
    'Checking every block balances',
  ];
}

/** The run's balance in plain words: every block back to its in situ volume, or what the run said where one isn't. */
export function balanceWords(messages: readonly string[]): string {
  const said = messages.find((m) => /balance/i.test(m)) ?? '';
  if (/every column balanced/i.test(said)) return 'Every block balances back to its in situ volume.';
  return said || 'The run said nothing of its balance: Check it balances shows where every m³ went.';
}

/** An engine refusal in plain words (decision 9): ids taken out, the fix kept. */
export function plainRefusal(why: string): string {
  return why
    .replace(/\s*\(([0-9a-f]{24,32})\)/gi, '')
    .replace(/\b[0-9a-f]{24,32}\b/gi, 'it')
    .replace(/^Error:\s*/, '')
    .trim();
}
