import { STARTER_CHECK } from './checks.ts';
import type { Attributes } from '../filters.ts';

/**
 * Use a template… (decision 0117, decision 1; the Build a table plan's workstream 2c): the Reserves template, Make a
 * table's questions (decision 0116) asked of the table open. Which blocks (only where it has no solids yet), which
 * geology, how they're worked out; what it will add said before it does, why it can't yet, and the lines ticked off while
 * it's added. Kept free of React, so the tests can read it.
 */

/** How the blocks are worked out (0116, decision 4): like a table already made, a recipe from the library, or a fresh starter. */
export type Recipe = { kind: 'like'; table: string; name: string } | { kind: 'library'; dataflow: string; name: string } | { kind: 'starter' } | null;

/** What the blocks are, from their attributes: how many, coal and waste, and which strips. */
export interface Blocks {
  count: number;
  coal: number;
  waste: number;
  strips: string[];
}

/** The answers so far, and what the table has already. */
export interface TemplateAnswers {
  /** The table's name. */
  table: string;
  /** Its own solids where it has them (question 1 answered), else null and the blocks picked are `blocks`. */
  has: Blocks | null;
  blocks: Blocks;
  /** Where the picked blocks are: a layer's name. */
  from: string;
  move: boolean;
  model: string | null;
  interrogate: boolean;
  recipe: Recipe;
  /** Its steps already: a reserves dataflow, an Interrogate. */
  hasReserves: boolean;
  hasInterrogate: boolean;
  /** It has a check that every block balances already (0117, workstream 4b), so the starter check isn't added. */
  hasCheck: boolean;
  /** Run it once the steps are added. */
  run: boolean;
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

/** The blocks Interrogate reads, as the engine picks them: the coal, or every one where none says its material. */
export const coalCount = (b: Blocks) => (b.coal === 0 && b.waste === 0 ? b.count : b.coal);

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

/** The blocks the template works on: its own, or those picked. */
const blocksIn = (a: TemplateAnswers) => a.has ?? a.blocks;

/** Whether each of the three questions is answered. */
export function answered(a: TemplateAnswers): [boolean, boolean, boolean] {
  return [blocksIn(a).count > 0, !!a.model, a.recipe !== null];
}

/** Why the template can't be added yet, the first question that wants an answer, in words; none when it can. */
export function whyNot(a: TemplateAnswers): string | null {
  if (a.hasReserves) return `${a.table} has its reserves dataflow already: change it from its step in the Dataflow sheet (Settings…), or take the step out first.`;
  const [blocks, model, recipe] = answered(a);
  if (!blocks) {
    if (a.has) return `${a.table}'s solids input has no solids: Take in again, or remove that input.`;
    return a.from ? `No block solids on ${a.from}: cut blocks on Design first (Solids, Cut solids), or pick another layer.` : 'Pick the layer the blocks are on (question 1).';
  }
  if (!model) return 'Pick the seam model the blocks were cut from (question 2).';
  if (!recipe) return 'Choose how the blocks are worked out (question 3).';
  return null;
}

/** The recipe in words, as the sentence says it. */
function recipeWords(r: Recipe): string {
  if (!r) return '';
  if (r.kind === 'like') return `a copy of ${r.name}'s recipe and settings`;
  if (r.kind === 'library') return `a copy of ${r.name}`;
  return 'a fresh starter recipe, its settings to fill in';
}

/** Whether an Interrogate step is added: asked for, there's coal to read, and it hasn't one. */
export const interrogates = (a: TemplateAnswers) => a.interrogate && !a.hasInterrogate && coalCount(blocksIn(a)) > 0;

/** What the template will add to the table, in one sentence, all of it once every question is answered. */
export function whatHappens(a: TemplateAnswers): string {
  const blocks = blocksIn(a);
  if (whyNot(a) !== null) return `Makes ${a.table} a reserves table: tonnes and qualities for every block, seam and bench${a.recipe ? `, worked out with ${recipeWords(a.recipe)}` : ''}.`;
  const parts = [
    ...(a.has ? [] : [`${plural(blocks.count, 'block')} ${a.move ? 'moved' : 'copied'} onto ${solidsLayer(a.table)}`]),
    ...(interrogates(a) ? [`an Interrogate step reading ${plural(coalCount(blocks), 'coal block')} from ${a.model}`] : []),
    `the reserves dataflow, ${recipeWords(a.recipe)}`,
    ...(a.hasCheck ? [] : [`the check ${STARTER_CHECK.name}`]),
  ];
  const listed = parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`;
  return `Adds to ${a.table}: ${listed}${a.run ? '; then runs it' : ''}. One undo takes it all back.`;
}

/** The lines ticked off while it's added, in the order done. */
export function progressLines(a: TemplateAnswers): string[] {
  const blocks = blocksIn(a);
  return [
    ...(a.has ? [] : [`${a.move ? 'Moving' : 'Copying'} ${plural(blocks.count, 'block')} onto ${solidsLayer(a.table)}`]),
    ...(interrogates(a) ? [`Adding Interrogate: ${plural(coalCount(blocks), 'coal block')} from ${a.model}`] : []),
    `Adding the reserves dataflow, ${a.recipe?.kind === 'starter' ? 'a fresh starter' : 'its own copy'}`,
    ...(a.hasCheck ? [] : [`Adding the check ${STARTER_CHECK.name}`]),
    ...(a.run ? ['Running it'] : []),
  ];
}

/** An engine refusal in plain words (0116, decision 9): ids taken out, the fix kept. */
export function plainRefusal(why: string): string {
  return why
    .replace(/\s*\(([0-9a-f]{24,32})\)/gi, '')
    .replace(/\b[0-9a-f]{24,32}\b/gi, 'it')
    .replace(/^Error:\s*/, '')
    .trim();
}
