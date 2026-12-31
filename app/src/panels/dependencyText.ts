// A page of dependencies as text (decision 0134, DP3): what the pad shows and reads, a line a row of the Dependencies table,
// which stays what is stored. The standard line is one place `before` another, each its levels top down set off by strokes
// (`North / 1 / * / Seam 2 before North / strip +1 / * / Seam 1`). A place may start lower by naming its level
// (`seam Middle before strip +1 / seam Upper`): what it leaves out above goes each with itself, as the engine reads it, so
// `*` and a level left out are never swapped for each other. A rolling ramp is a line too (0142): its name, where it is and
// the blocks it goes down, `rolling ramp West: North / 1-10, blocks 1 to 7, then back 6 to 3, at 10 %`; so is a strip's
// blocks kept level, `blocks level within 1 bench`. Pure, so the tests run it without the app.
import { partsOf } from './pathLines.ts';
import { type Choice, clauseFrom, clausesOf, clauseToText, type Example, Mistake, placeFromText, placeToText, type TextCtx, type TextLine, type Token, Unfinished, wordsIn } from './pathText.ts';

/** A row of the Dependencies table, less the set it's of. */
export interface DepRow {
  rule: string;
  on: string;
  processes: string;
  where: string;
  group: string;
  horizon: string;
  order: string;
  within: string;
  at: string;
  lag: string;
  until: string;
  from: string;
  to: string;
  /** A rolling ramp's name and the way it goes down (0142). */
  ramp: string;
  down: string;
  note: string;
}
export const DEP_CELLS: readonly (keyof DepRow)[] = ['rule', 'on', 'processes', 'where', 'group', 'horizon', 'order', 'within', 'at', 'lag', 'until', 'from', 'to', 'ramp', 'down', 'note'];
const EMPTY = Object.fromEntries(DEP_CELLS.map((c) => [c, ''])) as unknown as DepRow;

/** What the text needs besides what a path's does. */
export interface DepCtx extends TextCtx {
  /** The scenario's shared names, each with the level it's of. */
  names: { name: string; level: string }[];
  /** Each process with its order in a block, as the Processes page has it. */
  orders: { name: string; order: number }[];
}
/** The page read: a row a line that makes one, `line` its number from 1. */
export interface DepRead {
  rows: DepRow[];
  lines: TextLine[];
  errors: number;
  parts: number;
}

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const items = (list: string) => list.split(',').map((x) => x.trim()).filter(Boolean);
const isNo = (w: string) => /^(no|n|false|0)$/i.test(w.trim());
const isAll = (order: string) => /^(|1ton|forward)$/i.test(order.replace(/\s/g, ''));
const isBack = (order: string) => /^(nto1|reverse)$/i.test(order.replace(/\s/g, ''));

// ---- One place ---------------------------------------------------------------------------------------------------------

/** Where the block is among the levels a place names from the top. */
const blockAt = (ctx: DepCtx) => Math.max(0, (ctx.nodes?.depth ?? Math.min(ctx.slash.length, 3)) - 1);
const stripOf = (ctx: DepCtx) => ctx.slash[blockAt(ctx) - 1] ?? ctx.levels[ctx.levels.indexOf(ctx.slash[0]) - 1] ?? '';
/** What each stroke of a place comes to, top down: the levels, a `group` line's grouping in the block's place. */
const slotsOf = (ctx: DepCtx, group: string) => ctx.slash.map((l, i) => (group && i === blockAt(ctx) ? group : l));

/** A piece that starts with the name of what it's of: `strip +1`, `Mining group B-C`, `process Coal dig`. A word that has
 *  its level's name in it already is the word whole: the seam `Seam 2`. */
function namedPiece(piece: string, ctx: DepCtx): { key: string; list: string } | null {
  const all = [...ctx.levels, ...(ctx.groupings ?? []), 'process'].sort((a, b) => b.length - a.length);
  const low = piece.toLowerCase();
  const key = all.find((k) => low === k.toLowerCase() || (low.startsWith(k.toLowerCase()) && /[\s:]/.test(piece[k.length])));
  if (!key) return null;
  const whole = items(piece).length > 0 && items(piece).every((w) => known(w, key, ctx));
  return { key, list: whole ? piece.trim() : piece.slice(key.length).replace(/^\s*:?\s*/, '').trim() };
}

/** A word or a span of a level, bare or `to` one, as the table or the shared names have it. */
export function known(item: string, level: string, ctx: DepCtx): boolean {
  const shown = ctx.shown?.get(level) ?? [];
  const names = ctx.names.filter((n) => same(n.level, level)).map((n) => n.name);
  const is = (w: string) => names.some((n) => same(n, w)) || shown.some((x) => same(x, w));
  if (is(item) || wordsIn(item, shown).length) return true;
  for (let at = item.indexOf('-', 1); at > 0; at = item.indexOf('-', at + 1)) if (is(item.slice(0, at)) && is(item.slice(at + 1))) return true;
  return false;
}

/** A piece's words checked: refused for what the level hasn't, unfinished where something starts with it. */
function checkList(list: string, level: string, ctx: DepCtx, waits: boolean) {
  const one = level.toLowerCase(), strip = stripOf(ctx);
  if (/^[+-]\d+$/.test(list) || same(list, 'same')) {
    if (!waits) throw new Mistake(`${one} ${list} counts from the first place, so it goes after before`);
    if (!same(list, 'same') && !same(level, strip)) throw new Mistake(`only the ${strip.toLowerCase()} is counted on: for the same ${one}, say ${one} same`);
    return;
  }
  if (/^[+-]$/.test(list)) throw new Unfinished('how many on, like +1');
  const shown = ctx.shown?.get(level);
  if (!shown?.length) return;
  const below = ctx.slash.indexOf(level) > blockAt(ctx);
  const all = [...ctx.names.filter((n) => same(n.level, level)).map((n) => n.name), ...shown];
  for (const raw of items(list)) {
    let item = raw.replace(/^!\s*/, '');
    if (/^to$/i.test(item) && below) throw new Unfinished(`a ${one}`);
    if (/^to\s/i.test(item) && below) item = item.slice(3).trim();
    if (item === '*' || known(item, level, ctx)) continue;
    if (all.some((w) => w.toLowerCase().startsWith(item.toLowerCase()) || item.toLowerCase().startsWith(`${w.toLowerCase()}-`))) throw new Unfinished(`a ${one}: ${few(all)}`);
    throw new Mistake(`${item} isn't a ${one}: ${few(all)}`);
  }
}
const few = (all: readonly string[]) => (all.length > 8 ? `${all.slice(0, 6).join(', ')} … ${all[all.length - 1]}` : all.join(', '));

/** A piece of a place at a stroke: what it's of, its words, and the stroke the next is at. A word the level there has is
 *  that word, though it starts as a level's name does. */
export function pieceOf(piece: string, at: number, slots: readonly string[], ctx: DepCtx): { key: string; list: string; next: number } {
  const here = slots[at];
  const own = here !== undefined && ctx.levels.includes(here) && items(piece).length > 0 && items(piece).every((w) => known(w, here, ctx));
  const named = own ? null : namedPiece(piece, ctx);
  if (named) {
    const k = slots.findIndex((s) => same(s, named.key)), level = ctx.slash.findIndex((s) => same(s, named.key));
    return { ...named, next: k >= 0 ? k + 1 : level >= 0 ? level + 1 : at };
  }
  if (here === undefined) throw new Mistake(`there's no level below the ${slots[slots.length - 1].toLowerCase()}: ${slots.join(' / ')}`);
  return { key: here, list: piece, next: at + 1 };
}

/** A place of a before as the table keeps it: `pit: North; strip: +1; seam: to Upper`. */
export function endFromText(text: string, group: string, ctx: DepCtx, waits: boolean): string {
  const m = text.match(/^(.*?)(?:^|\s+)where(?:\s+(.*))?$/i);
  const head = (m ? m[1] : text).trim();
  if (!head && !m) throw new Unfinished(waits ? 'the place that waits' : 'a place');
  const slots = slotsOf(ctx, group), out: string[] = [], seen = new Set<string>();
  const put = (key: string, list: string) => {
    if (seen.has(key.toLowerCase())) throw new Mistake(`the ${key.toLowerCase()} is named twice`);
    seen.add(key.toLowerCase());
    out.push(`${ctx.levels.some((l) => same(l, key)) ? key.toLowerCase() : key}: ${list}`);
  };
  let at = 0;
  for (const piece of head ? head.split('/').map((p) => p.trim()) : []) {
    if (!piece) throw new Unfinished(slots[at] ? `a ${slots[at].toLowerCase()}, or * for all` : 'a place');
    const got = pieceOf(piece, at, slots, ctx);
    if (!got.list) throw new Unfinished(got.key === 'process' ? 'a process' : `which ${got.key.toLowerCase()}`);
    const list = got.list.replace(/^([+-])\s+(?=\d)/, '$1');
    if (got.key === 'process') processesFrom(list, ctx);
    else if (ctx.levels.some((l) => same(l, got.key))) checkList(list, got.key, ctx, waits);
    else if (/^[+-]\d+$/.test(list)) throw new Mistake(`only the ${stripOf(ctx).toLowerCase()} is counted on: for the same group, say same`);
    else if (same(list, 'same') && !waits) throw new Mistake('same goes after before');
    put(got.key, list);
    at = got.next;
  }
  if (m) {
    if (!m[2]?.trim()) throw new Unfinished('pick a field');
    for (const clause of clausesOf(m[2].trim(), ctx)) {
      const { field, list } = clauseFrom(clause, ctx);
      put(field, list);
    }
  }
  return out.join('; ');
}

/** A place of a before as a line writes it: a level bare where its stroke says which it is, else by its name. */
export function endToText(place: string, group: string, ctx: DepCtx): string {
  const slots = slotsOf(ctx, group), depth = (key: string) => {
    const level = ctx.levels.findIndex((l) => same(l, key));
    if (level >= 0) return level;
    if (/^process(es)?$/i.test(key)) return ctx.levels.length;
    return ctx.levels.findIndex((l) => same(l, ctx.slash[blockAt(ctx)])) - 0.5;
  };
  const wheres: string[] = [], pieces: { key: string; list: string }[] = [];
  for (const { key, list } of partsOf(place)) {
    const clause = ctx.fields.some((f) => same(f, key)) ? clauseToText(key, list, ctx) : null;
    if (clause) wheres.push(clause);
    else pieces.push({ key: /^processes$/i.test(key) ? 'process' : key, list });
  }
  pieces.sort((a, b) => depth(a.key) - depth(b.key));
  let at = 0;
  const out = pieces.map(({ key, list }) => {
    const known = [...ctx.levels, ...(ctx.groupings ?? [])].find((k) => same(k, key)) ?? key;
    // Bare where its stroke, or the word itself, reads back as the same thing.
    const back = namedPiece(list, ctx), itself = !!back && same(back.key, key) && back.list === list.trim();
    const plain = !/^[+-]\d+$|^same$/i.test(list.trim()) && (itself || (slots[at] !== undefined && same(slots[at], key) && back === null));
    const text = plain ? list : `${ctx.levels.includes(known) ? known.toLowerCase() : known} ${list}`;
    const k = slots.findIndex((s) => same(s, key)), level = ctx.slash.findIndex((s) => same(s, key));
    at = k >= 0 ? k + 1 : level >= 0 ? level + 1 : at;
    return text;
  });
  return `${out.join(' / ')}${wheres.length ? `${out.length ? ' ' : ''}where ${wheres.join(' and ')}` : ''}`;
}

// ---- What else a line says ---------------------------------------------------------------------------------------------

/** Processes by name, as the Processes page writes them. */
function processesFrom(list: string, ctx: DepCtx): string[] {
  return items(list).map((w) => {
    const p = ctx.processes.find((x) => same(x, w));
    if (p) return p;
    if (ctx.processes.some((x) => x.toLowerCase().startsWith(w.toLowerCase()))) throw new Unfinished(`a process: ${ctx.processes.join(', ')}`);
    throw new Mistake(`${w} isn't a process: ${ctx.processes.join(', ')}`);
  });
}

/** A lag as the table keeps it, or a parameter's column. */
function lagFrom(words: string, before: boolean): string {
  const w = words.trim();
  if (!w) throw new Unfinished(`how long, like 2 days or 12 h${before ? '' : ', or 50 %'}`);
  // A parameter's column.
  if (/[›>]/.test(w)) return w;
  const m = w.match(/^(\d+(?:\.\d+)?)\s*(.*)$/);
  if (!m) throw new Mistake(`lag ${w}: a number and days or h, like lag 2 days`);
  const unit = m[2].trim().toLowerCase();
  if (!unit || (unit && ['days', 'hours'].some((u) => u.startsWith(unit)) && !/^(d|days?|h|hours?)$/.test(unit))) throw new Unfinished('days or h');
  if (/^d(ays?)?$/.test(unit)) return `${m[1]} day${+m[1] === 1 ? '' : 's'}`;
  if (/^(h|hrs?|hours?)$/.test(unit)) return `${m[1]} h`;
  if (unit === '%') {
    if (before) throw new Mistake('before waits until the place is finished, so its lag is days or h, not a share');
    if (+m[1] > 100) throw new Mistake('a share above 100 %');
    return `${m[1]} %`;
  }
  throw new Mistake(`lag ${w}: days, h${before ? '' : ' or %'}`);
}

/** Commas between words, less those inside what an option lists: `B5, B4, any order, lag 2 days`. */
function optionsOf(text: string): { head: string; any: boolean; within: string[]; to: string | null; lag: string | null } {
  const out = { head: [] as string[], any: false, within: [] as string[], to: null as string | null, lag: null as string | null };
  let list = out.head;
  for (const w of text.split(',').map((x) => x.trim())) {
    if (/^any order$/i.test(w)) out.any = true;
    else if (/^within(\s|$)/i.test(w)) (list = out.within).push(w.slice(6).trim());
    else if (/^(down )?to(\s|$)/i.test(w)) out.to = w.replace(/^(down )?to\s*/i, '');
    else if (/^lag(\s|$)/i.test(w)) out.lag = w.slice(3).trim();
    else list.push(w);
  }
  return { ...out, head: out.head.join(', ') };
}

/** ` in ` and a place, at a line's end. */
function placeAfter(text: string, ctx: DepCtx): { head: string; where: string } {
  const m = text.match(/^(.*?)(?:\s+|^)in(?:\s+(.*))?$/i);
  if (!m) return { head: text, where: '' };
  if (!m[2]?.trim()) throw new Unfinished('the place it holds in');
  return { head: m[1].trim(), where: placeFromText(m[2].trim(), ctx) };
}

// ---- Blocks kept level -------------------------------------------------------------------------------------------------

/** What blocks are kept level by: the table's benches, else its lowest level under the block. */
const levelBy = (ctx: DepCtx) => ctx.slash.slice(blockAt(ctx) + 1).find((l) => /^bench(es)?$/i.test(l)) ?? ctx.slash[Math.max(ctx.slash.length - 1, blockAt(ctx) + 1)] ?? 'Bench';
const many = (n: number, level: string) => `${n} ${n === 1 ? level.toLowerCase() : /(ch|s|x)$/i.test(level) ? `${level.toLowerCase()}es` : `${level.toLowerCase()}s`}`;

/** `within 1 bench in North / 1-4`, after the words blocks level, as its row. */
function levelFrom(text: string, row: DepRow, ctx: DepCtx): DepRow {
  const { head, where } = placeAfter(text, ctx), by = levelBy(ctx), like = `within ${many(1, by)}`;
  const m = head.match(/^within(?:\s+(\S+)(?:\s+(.*))?)?$/i);
  if (!m && (!head || 'within'.startsWith(head.toLowerCase()))) throw new Unfinished(like);
  if (!m) throw new Mistake(/\blag\b/i.test(head) ? `blocks level goes by ${many(2, by).slice(2)}, so it has no lag: ${like}` : `after blocks level: ${like}`);
  if (!m[1]) throw new Unfinished(`how many: ${many(1, by)}`);
  if (!/^\d+$/.test(m[1]) || +m[1] < 1) throw new Mistake(`${m[1]} isn't how many ${many(2, by).slice(2)} a block may be below the ones beside it, like ${many(1, by)}`);
  const said = (m[2] ?? '').trim(), below = ctx.slash.slice(blockAt(ctx) + 1);
  const level = below.find((l) => same(l, said) || same(many(2, l).slice(2), said));
  if (!level) {
    if (!said || below.some((l) => many(2, l).slice(2).startsWith(said.toLowerCase()))) throw new Unfinished(many(+m[1], by));
    throw new Mistake(`${said} isn't a level under the block: ${many(+m[1], by)}`);
  }
  return { ...row, rule: 'blocks level', where, within: many(+m[1], level) };
}

// ---- A rolling ramp ----------------------------------------------------------------------------------------------------

const WAYS = ['north', 'south', 'east', 'west', 'north-east', 'north-west', 'south-east', 'south-west'];
const RAMP = /^rolling ramp(?:\s+([^:]*?))?\s*(?::\s*(.*))?$/i;
/** Where a ramp's way down starts: past its place, whose own lists have commas too. */
const DOWN = /(?:^|,)\s*(?=(?:blocks?|from)(?:\s|$))/i;
const blockLevel = (ctx: DepCtx) => ctx.slash[blockAt(ctx)] ?? 'Block';

/** One block of the way down, as the table has it. */
function rampBlock(word: string, ctx: DepCtx, what: string): string {
  const w = word.trim(), all = ctx.shown?.get(blockLevel(ctx)) ?? [], one = blockLevel(ctx).toLowerCase();
  if (!w) throw new Unfinished(what);
  const is = all.find((x) => same(x, w));
  if (is || !all.length) return is ?? w;
  if (all.some((x) => x.toLowerCase().startsWith(w.toLowerCase()))) throw new Unfinished(`a ${one}: ${few(all)}`);
  throw new Mistake(`${w} isn't a ${one}: ${few(all)}`);
}

/** The way a ramp goes down as the table keeps it: `blocks 5 to 2, then back 3 to 5, at 10 %`, `from block 1 east, at 10 %`. */
function downFrom(text: string, ctx: DepCtx): string {
  const [first, ...rest] = text.split(',').map((p) => p.trim()), out: string[] = [];
  const all = ctx.shown?.get(blockLevel(ctx)) ?? [], at = (w: string) => all.findIndex((x) => same(x, w));
  const leg = (words: string): [string, string] | null => {
    const m = words.match(/^(.*?)(?:^|\s+)to(?:\s+(.*))?$/i);
    return m && [rampBlock(m[1], ctx, 'the block it starts at'), rampBlock(m[2] ?? '', ctx, 'the block it goes down to')];
  };
  const from = first.match(/^from(?:\s+block)?(?:\s+(.*))?$/i), words = (from ? from[1] : first.replace(/^blocks?\s*/i, ''))?.trim() ?? '';
  if (!words || (from && /^b(l(oc?)?)?$/i.test(words) && at(words) < 0)) throw new Unfinished('the block it starts at');
  const down = leg(words);
  let going = false;
  if (down) out.push(`blocks ${down[0]} to ${down[1]}`);
  else if (!from) {
    rampBlock(words.replace(/\s+t$/i, ''), ctx, '');
    throw new Unfinished('to, and the last block it goes down');
  } else {
    const [, start, way] = words.match(/^(\S+)(?:\s+(.*))?$/)!;
    const block = rampBlock(start, ctx, ''), w = (way ?? '').trim().toLowerCase().replace(/[\s-]+/g, '');
    const is = WAYS.find((x) => x.replace('-', '') === w);
    if (!is && (!w || WAYS.some((x) => x.replace('-', '').startsWith(w)) || 'to'.startsWith(w))) throw new Unfinished('the way it goes, like east, or to and a block');
    if (!is) throw new Mistake(`${way} isn't a way: ${WAYS.slice(0, 4).join(', ')} or between two, like north-east`);
    out.push(`from block ${block} ${is}`);
    going = true;
  }
  let back = false, grade = false;
  for (const p of rest) {
    const turn = p.match(/^then(?:\s+back)?(?:\s+(.*))?$/i), steep = p.match(/^at(?:\s+(.*))?$/i);
    if (!p) throw new Unfinished('at a grade, then back, or a lag');
    if (turn) {
      if (back) throw new Mistake('a ramp turns back once: use another line for a second ramp');
      if (going) throw new Mistake('to turn back, say the blocks of its first leg: blocks 1 to 4, then back 3 to 1');
      if (!/^then\s+back/i.test(p) || !turn[1]?.trim()) throw new Unfinished('then back, and the blocks it comes back along: then back 3 to 1');
      if (/^t$/i.test(turn[1].trim()) && at('t') < 0) throw new Unfinished('to, and the block it comes back to');
      const only = turn[1].match(/^to(?:\s+(.*))?$/i);
      const [a, b] = only ? [null, rampBlock(only[1] ?? '', ctx, 'the block it comes back to')] : (leg(turn[1]) ?? [rampBlock(turn[1].replace(/\s+t$/i, ''), ctx, ''), null]);
      if (b === null) throw new Unfinished('to, and the block it comes back to');
      const [i, j, k] = [at(down![0]), at(down![1]), at(b)], start = a === null ? j : at(a);
      if ([i, j, k, start].every((x) => x >= 0) && i !== j && k !== start && k > start === j > i) {
        const why = `its first leg goes ${down![0]} to ${down![1]}, so the way back goes the other way`;
        throw new Mistake(why, a === null ? undefined : { says: `Change it to then back ${b} to ${a}`, swap: [p, `then back ${b} to ${a}`] });
      }
      out.push(`then back ${a === null ? '' : `${a} `}to ${b}`);
      back = true;
    } else if (steep) {
      const m = (steep[1] ?? '').trim().match(/^(\d+(?:\.\d*)?)\s*(%?)$/);
      if (grade) throw new Mistake('a ramp has one grade');
      if (!steep[1]?.trim() || (m && !m[2])) throw new Unfinished('its grade, like at 10 %');
      if (!m) throw new Mistake(`${p} isn't a grade: at 10 %`);
      if (!(+m[1] > 0 && +m[1] <= 50)) throw new Mistake(`a grade of ${m[1]} % isn't one a truck goes up: above 0 and up to 50 %`);
      out.push(`at ${+m[1]} %`);
      grade = true;
    } else if (['then back', 'at', 'lag'].some((x) => x.startsWith(p.toLowerCase()))) throw new Unfinished('at a grade, then back, or a lag');
    else throw new Mistake(`${p} isn't part of a ramp: its blocks, then back, a grade, then a lag`);
  }
  if (going && !grade) throw new Unfinished('its grade, as it goes a way and not to a block: , at 10 %');
  // The grade last, however they were written.
  return out.sort((a, b) => +/^at /.test(a) - +/^at /.test(b)).join(', ');
}

/** `rolling ramp West: North / 1-10, blocks 1 to 7, at 10 %, lag 2 days` as its row. */
function rampFrom(text: string, row: DepRow, ctx: DepCtx): DepRow {
  const [, name, said] = text.match(RAMP)!;
  if (!name) {
    if (said === undefined) throw new Unfinished('a name for it and a colon, like rolling ramp West:');
    throw new Mistake('give the ramp a name before the colon, like rolling ramp West:');
  }
  const lag = said?.match(/^(.*?)\s*,\s*lag(?:\s+(.*))?$/i), rest = (lag ? lag[1] : (said ?? '')).trim();
  if (!rest) throw new Unfinished(`${said === undefined ? 'a colon, then ' : ''}the blocks it goes down, like blocks 1 to 7`);
  const start = rest.match(DOWN);
  const place = (start ? rest.slice(0, start.index) : rest).trim();
  if (!start) {
    const cut = place.lastIndexOf(','), last = place.slice(cut + 1).trim().toLowerCase();
    if (!last || ['blocks', 'from'].some((w) => w.startsWith(last))) throw new Unfinished('the blocks it goes down, like blocks 1 to 7');
  }
  const where = place ? placeFromText(place, ctx) : '';
  const strip = ctx.levels.indexOf(stripOf(ctx)), low = partsOf(where).find((x) => ctx.levels.findIndex((l) => same(l, x.key)) > strip);
  if (low && strip >= 0) throw new Mistake(`a ramp is for whole ${stripOf(ctx).toLowerCase()}s, so its place names no ${low.key.toLowerCase()}`);
  if (!start) throw new Unfinished('a comma, then the blocks it goes down: , blocks 1 to 7');
  const down = downFrom(rest.slice(start.index! + start[0].length), ctx);
  if (lag && /%/.test(lag[2] ?? '')) throw new Mistake("a ramp's lag is days or h: how long after the next strip is down to there");
  return { ...row, rule: 'rolling ramp', ramp: name.trim(), where, down, lag: lag ? lagFrom(lag[2] ?? '', true) : '' };
}

/** A way down said one way, to tell two apart. */
const plainDown = (d: string) =>
  d
    .toLowerCase()
    .split(',')
    .map((p) => p.trim().replace(/\s+/g, ' ').replace(/^from (?:block )?(\S+ to )/, 'blocks $1').replace(/^from (?!block )/, 'from block ').replace(/^block /, 'blocks ').replace(/^at ([\d.]+) ?%$/, (_, n) => `at ${+n} %`).replace(/ (north|south)[ -](east|west)$/, ' $1$2').replace(/ (north|south)(east|west)$/, ' $1-$2'))
    .sort()
    .join(',');

const PLAIN = ['top down', 'processes in order', 'blocks ', 'strips ', 'blast unit ', 'rolling ramp ', 'group ', 'off: '];

/** A line that isn't a note, a group or blank, as a row. */
function rowFrom(line: string, group: string, ctx: DepCtx): DepRow {
  const row: DepRow = { ...EMPTY };
  let t = line;
  const off = t.match(/^off\s*:\s*(.*)$/i);
  if (off) {
    row.on = 'no';
    t = off[1].trim();
    if (!t) throw new Unfinished('the line that is off');
  }
  if (RAMP.test(t)) return rampFrom(t, row, ctx);
  // `Dig, Coal: ` before what it's for: every name a process, so a place written with its keys is not one.
  const of = t.match(/^([^:/]+):\s*(.*)$/);
  if (of && items(of[1]).some((w) => ctx.processes.some((p) => same(p, w)))) {
    row.processes = processesFrom(of[1], ctx).join(', ');
    t = of[2].trim();
    if (!t) throw new Unfinished('what they do: a place before another, or blocks 1 to n');
  }
  const low = t.toLowerCase();
  const before = t.match(/^(.*?)(?:^|\s+)before(?:\s+(.*))?$/i);
  if (before) {
    row.rule = 'before';
    row.from = endFromText(before[1].trim(), group, ctx, false);
    const lag = (before[2] ?? '').match(/^(.*?)\s*,\s*lag(?:\s+(.*))?$/i);
    row.to = endFromText((lag ? lag[1] : (before[2] ?? '')).trim(), group, ctx, true);
    if (lag) row.lag = lagFrom(lag[2] ?? '', true);
    return row;
  }
  const waits = t.match(/^(.*?)(?:^|\s+)waits(?:\s+(.*))?$/i);
  if (waits) {
    const until = (waits[2] ?? '').match(/^until(?:\s+(.*))?$/i);
    if (!until && waits[2] && !'until'.startsWith(waits[2].trim().toLowerCase())) throw new Mistake('waits until a date, or write the place it waits for first: that place before this one');
    if (!until?.[1]?.trim()) throw new Unfinished('until a date, like waits until 2027-03-01');
    const date = until[1].trim();
    if (!/[›>]/.test(date) && !isDate(date)) {
      if (/^[\d-]*$/.test(date) && date.length < 10) throw new Unfinished('a date, year first: 2027-03-01');
      throw new Mistake(`${date} isn't a date: year, month, day, like 2027-03-01`);
    }
    return { ...row, rule: 'hold', where: waits[1].trim() === '*' ? '' : placeFromText(waits[1].trim() || '*', ctx), until: date };
  }
  const then = t.match(/^(.+?)\s+then(?:\s+(.*))?$/i);
  if (then) {
    const lag = (then[2] ?? '').match(/^(.*?)\s*,\s*lag(?:\s+(.*))?$/i), to = (lag ? lag[1] : (then[2] ?? '')).trim();
    if (!to) throw new Unfinished('the place that waits');
    return { ...row, rule: 'link', from: placeFromText(then[1].trim(), ctx), to: placeFromText(to, ctx), lag: lag ? lagFrom(lag[2] ?? '', false) : '' };
  }
  if (/^(top down|processes in order)/i.test(t)) {
    const rule = low.startsWith('top') ? 'down the stack' : 'process order';
    const { head, where } = placeAfter(t.slice(rule === 'down the stack' ? 8 : 18).trim(), ctx);
    const o = optionsOf(head.replace(/^,\s*/, ''));
    if (o.head || o.any || o.within.length || o.to !== null) throw new Mistake(`after ${rule === 'down the stack' ? 'top down' : 'processes in order'}: a lag, or in and a place`);
    return { ...row, rule, where, lag: o.lag === null ? '' : lagFrom(o.lag, false) };
  }
  // A chain of processes; a lag from a parameter's column has a mark of its own.
  if (t.replace(/,\s*lag\b.*$/i, '').includes('>') && !/\swhere\s/i.test(t)) {
    const { head, where } = placeAfter(t, ctx), lag = head.match(/^(.*?)\s*,\s*lag(?:\s+(.*))?$/i);
    const steps = (lag ? lag[1] : head).split('>').map((s) => s.trim());
    if (row.processes) throw new Mistake('name the processes once: Drill > Blast > Dig');
    if (steps.some((s) => !s)) throw new Unfinished(`a process: ${ctx.processes.join(', ')}`);
    const each = steps.map((s) => processesFrom(s, ctx)), at = (p: string) => ctx.orders.find((o) => same(o.name, p))?.order ?? 0;
    for (let i = 1; i < each.length; i++)
      for (const a of each[i - 1])
        for (const b of each[i]) if (at(a) >= at(b)) throw new Mistake(`the Processes page has ${a} ${at(a) === at(b) ? 'at the same order as' : 'after'} ${b}: change its order there`);
    return { ...row, rule: 'process order', processes: each.flat().join(', '), where, lag: lag ? lagFrom(lag[2] ?? '', false) : '' };
  }
  if (/^blocks\s+le(v(el?)?)?$/i.test(t)) throw new Unfinished(`blocks level within ${many(1, levelBy(ctx))}`);
  if (/^blocks\s+level\s/i.test(t)) return levelFrom(t.replace(/^blocks\s+level\s+/i, ''), row, ctx);
  const way = low.match(/^(blocks|strips)(\s|$)/)?.[1];
  if (way) {
    const { head, where } = placeAfter(t.slice(way.length).trim(), ctx), o = optionsOf(head);
    if (!o.head) throw new Unfinished('1 to n, n to 1, or a list');
    if (way === 'blocks' && o.to !== null) throw new Mistake('a seam goes with strips: strips 1 to n, to Upper');
    if (o.within.some((w) => !w)) throw new Unfinished('a level or a group to keep inside');
    if (o.to === '') throw new Unfinished(`the ${ctx.slash[ctx.slash.length - 1].toLowerCase()} it waits for`);
    const order = isAll(o.head) ? '1 to n' : isBack(o.head) ? 'n to 1' : o.head;
    if (/^(1|1 t|1 to|n|n t|n to)$/i.test(order)) throw new Unfinished('1 to n or n to 1');
    return { ...row, rule: way === 'blocks' ? 'along the strip' : 'across strips', where, group, order, within: [...o.within, ...(o.any ? ['any'] : [])].join(', '), at: o.to ?? '', lag: o.lag === null ? '' : lagFrom(o.lag, false) };
  }
  if (/^blast unit(\s|$)/i.test(t)) {
    const { head, where } = placeAfter(t.slice(10).trim(), ctx);
    const [g, h, more] = head.split('/').map((x) => x.trim());
    // On its own, each block by each horizon is blasted alone; a star is every block's own.
    if (!head) return { ...row, rule: 'blast unit', where };
    const all = [...(ctx.groupings ?? []), ...ctx.levels, ...(ctx.wordFields ?? []), ...ctx.fields], find = (w: string) => {
      const f = all.find((x) => same(x, w));
      if (!f) throw new Mistake(`${w} isn't a group or a field`);
      return f;
    };
    if (more !== undefined) throw new Mistake('blast unit, the blocks blasted together, then the horizon: blast unit Blast group / Blast horizon');
    if (!g || h === '') throw new Unfinished(g ? 'the horizons blasted together' : 'the group of blocks blasted together');
    return { ...row, rule: 'blast unit', where, group: g === '*' ? '' : find(g), horizon: h ? find(h) : '' };
  }
  // Nothing yet says what it does: a place wants before, a word begun wants its end.
  if (PLAIN.some((p) => p.startsWith(low)) || 'waits until'.startsWith(low)) throw new Unfinished(PLAIN.find((p) => p.startsWith(low))?.trim() ?? 'waits until');
  endFromText(t.replace(/\s+(b|be|bef|befo|befor|w|wa|wai|wait|t|th|the)$/i, ''), group, ctx, false);
  throw new Unfinished('before, and the place that waits');
}

const isDate = (w: string) => {
  const m = w.match(/^(\d{4})-(\d{2})-(\d{2})$/);
  const d = m && new Date(Date.UTC(+m[1], +m[2] - 1, +m[3]));
  return !!d && d.getUTCMonth() === +m![2] - 1 && d.getUTCDate() === +m![3];
};

// ---- Rows and text -----------------------------------------------------------------------------------------------------

const onlyNote = (r: DepRow) => !!r.note.trim() && DEP_CELLS.every((c) => c === 'note' || !r[c].trim());
const noteLines = (note: string) => (note.trim() ? note.trim().split('\n').map((l) => (l.trim() ? `# ${l.trim()}` : '')) : []);

/** The rows of a set (or of none) from the Dependencies table, and each one's row there, from 0; blank ones passed over. */
export function readDepRows(t: { columns: readonly { name: string }[]; rows: readonly (readonly string[])[] }, set: string): { rows: DepRow[]; at: number[] } {
  const col = (name: string) => t.columns.findIndex((c) => same(c.name, name));
  const cols = DEP_CELLS.map((c) => [c, col(c)] as const), of = col('set');
  const rows: DepRow[] = [], at: number[] = [];
  t.rows.forEach((r, i) => {
    if (!same(of >= 0 ? (r[of] ?? '') : '', set)) return;
    const row = { ...EMPTY };
    for (const [c, k] of cols) if (k >= 0) row[c] = r[k] ?? '';
    if (DEP_CELLS.every((c) => !row[c].trim())) return;
    rows.push(row);
    at.push(i);
  });
  return { rows, at };
}

/** A row's line, under the grouping a `group` line above it set. */
function lineOf(r: DepRow, group: string, ctx: DepCtx): string {
  const lag = r.lag.trim() ? `, lag ${r.lag.trim()}` : '';
  const inside = r.where.trim() ? ` in ${placeToText(r.where, ctx).text}` : '';
  const of = r.processes.trim() ? `${items(r.processes).join(', ')}: ` : '';
  const within = items(r.within).filter((w) => !/^(in )?order$/i.test(w)), any = within.some((w) => /^any( order)?$/i.test(w));
  const keeps = within.filter((w) => !/^any( order)?$/i.test(w));
  const options = `${any ? ', any order' : ''}${keeps.length ? `, within ${keeps.join(', ')}` : ''}`;
  const order = isAll(r.order) ? '1 to n' : isBack(r.order) ? 'n to 1' : r.order.trim();
  const said = (() => {
    switch (r.rule.trim().toLowerCase()) {
      case 'before':
        return `${of}${endToText(r.from, group, ctx)} before ${endToText(r.to, group, ctx)}${lag}`;
      case 'hold':
        return `${of}${r.where.trim() ? placeToText(r.where, ctx).text : '*'} waits until ${r.until.trim()}`;
      case 'link':
        return `${of}${placeToText(r.from, ctx).text} then ${placeToText(r.to, ctx).text}${lag}`;
      case 'down the stack':
        return `${of}top down${lag}${inside}`;
      case 'along the strip':
        return `${of}blocks ${order}${options}${lag}${inside}`;
      case 'blocks level':
        return `${of}blocks level within ${r.within.trim() || many(1, 'bench')}${inside}`;
      case 'across strips':
        return `${of}strips ${order}${r.at.trim() ? `, to ${r.at.trim()}` : ''}${options}${lag}${inside}`;
      case 'rolling ramp':
        return `rolling ramp ${r.ramp.trim()}: ${r.where.trim() ? `${placeToText(r.where, ctx).text}, ` : ''}${r.down.trim()}${lag}`;
      case 'blast unit':
        return `${of}blast unit${r.group.trim() || r.horizon.trim() ? ` ${r.group.trim() || '*'}` : ''}${r.horizon.trim() ? ` / ${r.horizon.trim()}` : ''}${inside}`;
      case 'process order': {
        const names = items(r.processes), at = (p: string) => ctx.orders.find((o) => same(o.name, p))?.order ?? 0;
        // In the order the page has them, those of one order side by side.
        const steps = [...new Set(names.map(at))].sort((a, b) => a - b).map((k) => names.filter((n) => at(n) === k).join(', '));
        return names.length > 1 && steps.length > 1 ? `${steps.join(' > ')}${lag}${inside}` : `${of}processes in order${lag}${inside}`;
      }
      default:
        return r.rule.trim();
    }
  })();
  return `${isNo(r.on) ? 'off: ' : ''}${said}`;
}

/** Whether a rule goes by the group a `group` line sets. */
const byGroup = (r: DepRow) => ['along the strip', 'across strips'].includes(r.rule.trim().toLowerCase());

/** The rows as text, in order: a `group` line where the grouping changes, a row's note, its line. */
export function depsToText(rows: readonly DepRow[], ctx: DepCtx): string {
  const out: string[] = [];
  let group = '';
  for (const r of rows) {
    if (byGroup(r) && !same(r.group, group)) {
      group = r.group.trim();
      out.push(`group ${group || 'none'}`);
    }
    out.push(...noteLines(r.note));
    if (!onlyNote(r)) out.push(lineOf(r, group, ctx));
  }
  return out.join('\n');
}

/** The text read top down into rows, and what each line of it is. */
export function textToDeps(text: string, ctx: DepCtx): DepRead {
  const rows: DepRow[] = [], lines: TextLine[] = [];
  let group = '', notes: string[] = [];
  const noted = () => {
    const said = notes.join('\n').trim();
    notes = [];
    return said;
  };
  for (const raw of text.split('\n')) {
    const t = raw.trim();
    try {
      if (!t) {
        if (notes.length) notes.push('');
        lines.push({ kind: 'blank' });
      } else if (t.startsWith('#')) {
        notes.push(t.replace(/^#\s*/, ''));
        lines.push({ kind: 'note' });
      } else if (/^group(\s|$)/i.test(t) && !/\sbefore(\s|$)/i.test(t)) {
        const name = t.slice(5).trim(), all = [...(ctx.groupings ?? []), ...ctx.fields];
        const g = all.find((x) => same(x, name));
        if (/^none$/i.test(name)) group = '';
        else if (g) group = g;
        else if (!name || all.some((x) => x.toLowerCase().startsWith(name.toLowerCase()))) throw new Unfinished('a group of yours or a field, or none');
        else throw new Mistake(`${name} isn't a group of yours or a field: ${few(all)}, or none`);
        lines.push({ kind: 'set', says: group ? `the lines below go by ${group}` : 'the lines below go by the block' });
      } else {
        const row = rowFrom(t, group, ctx);
        row.note = noted();
        rows.push(row);
        lines.push({ kind: 'path', line: rows.length });
      }
    } catch (e) {
      if (e instanceof Unfinished) lines.push({ kind: 'part', says: e.next });
      else if (e instanceof Mistake) {
        const fix = e.fix && (e.fix.lines ?? (e.fix.swap ? [raw.replace(e.fix.swap[0], e.fix.swap[1])] : null));
        lines.push({ kind: 'err', err: e.why, fix: fix ? { says: e.fix!.says, lines: fix } : undefined });
      } else throw e;
    }
  }
  const after = noted();
  if (after) rows.push({ ...EMPTY, note: after });
  return { rows, lines, errors: lines.filter((l) => l.kind === 'err').length, parts: lines.filter((l) => l.kind === 'part').length };
}

/** A row's cells said one way: case, spaces, the order of a place's parts and a default written out aside. */
function plainRow(r: DepRow): string {
  const place = (p: string) => partsOf(p).map(({ key, list }) => `${/^processes$/i.test(key) ? 'process' : key}:${items(list.replace(/\s*([<>=-])\s*/g, '$1')).join(',')}`).sort().join(';');
  // One bench where blocks level doesn't say, and a level's name whether it's of one or many.
  const near = /^blocks level$/i.test(r.rule.trim()) && (r.within.trim() || '1 bench').toLowerCase().replace(/\s+/g, ' ').replace(/(ch|s|x)es$/, '$1').replace(/([^s])s$/, '$1');
  const within = near || items(r.within).filter((w) => !/^(in )?order$/i.test(w)).map((w) => (/^any/i.test(w) ? 'any' : w)).sort().join(',');
  const lag = r.lag.replace(/\s+/g, '').replace(/^([\d.]+)d(ays?)?$/i, '$1d').replace(/^([\d.]+)h(rs?|ours?)?$/i, '$1h');
  const order = isAll(r.order) ? '' : isBack(r.order) ? 'n to 1' : items(r.order).join(',');
  // The order of processes named in a process order is the Processes page's.
  const processes = /^process order$/i.test(r.rule.trim()) ? items(r.processes).sort() : items(r.processes);
  return [r.rule, isNo(r.on) ? 'no' : 'yes', processes.join(','), place(r.where), r.group, r.horizon, order, within, r.at, lag, r.until, place(r.from), place(r.to), r.ramp, plainDown(r.down)].map((x) => x.trim().toLowerCase().replace(/\s+/g, ' ')).join('|');
}
export const sameDeps = (a: readonly DepRow[], b: readonly DepRow[]) => a.length === b.length && a.every((r, i) => plainRow(r) === plainRow(b[i]) && r.note.trim() === b[i].note.trim());

/** The first row the text can't say, by its place, and why; null where it says them all (a word the table hasn't now is
 *  said on its line instead). */
export function cantSayDeps(rows: readonly DepRow[], ctx: DepCtx): { row: number; why: string } | null {
  let group = '';
  for (const [i, r] of rows.entries()) {
    if (onlyNote(r)) continue;
    if (byGroup(r)) group = r.group.trim();
    const back = textToDeps(`${group ? `group ${group}\n` : ''}${lineOf(r, group, ctx)}`, ctx);
    if (!back.errors && !back.parts && sameDeps(back.rows, [{ ...r, note: '' }])) continue;
    if (back.errors) continue;
    const now = back.rows[0], cell = now && DEP_CELLS.find((c) => c !== 'note' && r[c].trim() && !now[c].trim());
    return { row: i, why: cell ? `a ${r.rule.trim()} doesn't read its ${cell}, ${r[cell].trim()}` : "it says something the text can't" };
  }
  return null;
}

/** Rows as `schedule.set_dependencies` takes them. A column the text knows nothing of goes with the row it was on, where
 *  that row is unchanged. */
export function depsOut(rows: readonly DepRow[], before: { rows: readonly DepRow[]; extra: readonly Record<string, string>[] }): Record<string, string>[] {
  const left = before.rows.map((r, i) => ({ r, extra: before.extra[i] ?? {} })).filter(({ extra }) => Object.keys(extra).length);
  return rows.map((r) => {
    const k = left.findIndex((x) => sameDeps([x.r], [r]));
    const extra = k < 0 ? {} : left.splice(k, 1)[0].extra;
    return { ...extra, ...Object.fromEntries(DEP_CELLS.filter((c) => r[c].trim()).map((c) => [c, r[c].trim()])) };
  });
}

// ---- Lines from the pit ------------------------------------------------------------------------------------------------

/** Picked blocks as one place: each its words from the table's top level down, `keep` the levels it's named by, the rest
 *  every one there. Several picked share a level's list where all else is the same; null where they aren't one place. */
export function pickedPlace(picked: readonly (readonly string[])[], ctx: DepCtx, keep: readonly string[] = ctx.slash): string | null {
    const last = Math.max(...ctx.slash.map((l, i) => (keep.includes(l) ? i : -1)));
    const all = picked.map((w) => w.slice(ctx.top?.length ?? 0).slice(0, last + 1).map((x, i) => (keep.includes(ctx.slash[i]) ? x : '*')));
    if (!all.length || !all[0].length) return null;
    const lists = all[0].map((_, i) => [...new Set(all.map((w) => w[i]))]);
    // Every one of the words with every other: nothing in the place that wasn't picked.
    if (lists.reduce((n, l) => n * l.length, 1) !== new Set(all.map((w) => w.join('\u0001'))).size) return null;
    return endToText(lists.map((l, i) => `${ctx.slash[i]}: ${l.join(', ')}`).join('; '), '', ctx);
}
/** Two picked places as a line. */
export function pickedLine(first: readonly (readonly string[])[], then: readonly (readonly string[])[], ctx: DepCtx, keep?: readonly string[]): string | null {
  const a = pickedPlace(first, ctx, keep), b = pickedPlace(then, ctx, keep);
  return a && b ? `${a} before ${b}` : null;
}

/** A rolling ramp from the block it starts at to the one it goes down to, in their pit and every strip of it (0142), under
 *  a name no line has; null where they're the same block, or in two pits. */
export function pickedRamp(first: readonly string[], last: readonly string[], ctx: DepCtx, rows: readonly DepRow[]): string | null {
  const top = ctx.top?.length ?? 0, b = blockAt(ctx), above = ctx.slash.slice(0, Math.max(0, b - 1));
  const [one, two] = [first.slice(top), last.slice(top)];
  if (!one[b] || !two[b] || same(one[b], two[b]) || above.some((_, i) => !same(one[i], two[i]))) return null;
  let n = 1;
  while (rows.some((r) => same(r.ramp, `Ramp ${n}`))) n++;
  const place = above.length ? `${endToText(above.map((l, i) => `${l}: ${one[i]}`).join('; '), '', ctx)}, ` : '';
  return `rolling ramp Ramp ${n}: ${place}blocks ${one[b]} to ${two[b]}`;
}

/** The words of the pits' level a row names, each pit once; empty where it names none, so it's for every pit. */
export function pitsNamed(r: DepRow, level: string, ctx: DepCtx): string[] {
  const shown = ctx.shown?.get(level) ?? [];
  const lists = [r.from, r.to, r.where].flatMap((p) => partsOf(p).filter((x) => same(x.key, level)).map((x) => x.list));
  return [...new Set(lists.flatMap((l) => items(l)).filter((w) => w !== '*' && !same(w, 'same')).flatMap((w) => (wordsIn(w, shown).length ? wordsIn(w, shown) : [w])))];
}

// ---- What may come next ------------------------------------------------------------------------------------------------

/** What may come next at the cursor, from the line up to it. `group` is the grouping set above it. */
export function depChoicesAt(line: string, group: string, ctx: DepCtx, asked: boolean): { from: number; items: Choice[] } {
  const it = (v: string, d: string): Choice => ({ v, d });
  const pick = (typed: string, all: Choice[]) => {
    const w = typed.trim().toLowerCase();
    if (w && !asked && all.some((c) => c.v.trim().toLowerCase() === w)) return { from: line.length, items: [] };
    return { from: line.length - typed.length, items: all.filter((c) => !w || (c.v.trim().toLowerCase() !== w && c.v.toLowerCase().startsWith(w))).slice(0, 60) };
  };
  if (/^\s*#/.test(line)) return { from: line.length, items: [] };
  const after = (re: RegExp) => line.match(re)?.[1] ?? null;
  let typed: string | null;
  const ramp = line.match(/^\s*(?:off\s*:\s*)?rolling ramp\s+(.*)$/i);
  if (ramp) return rampChoices(ramp[1], ctx, pick);
  if ((typed = after(/^\s*group\s+(.*)$/i)) !== null) return pick(typed, [...(ctx.groupings ?? []).map((g) => it(g, ctx.own?.includes(g) ? 'your group' : 'a field')), it('none', 'by the block')]);
  if ((typed = after(/,\s*lag\s+(.*)$/i)) !== null) return pick(typed, [it('12 h', 'half a day'), it('1 day', ''), it('2 days', ''), it('7 days', 'a week')]);
  if ((typed = after(/\bwaits\s+(.*)$/i)) !== null && !typed.includes('until ')) return pick(typed, [it('until ', 'a date, year first')]);
  if (/\bwaits\s+until\s/i.test(line)) return { from: line.length, items: [] };
  if ((typed = after(/(?:^|:)\s*blocks\s+level\s+(.*)$/i)) !== null) {
    const by = levelBy(ctx);
    if (/^within\s+\d+\s+\S+\s/i.test(typed)) return pick(typed.replace(/^within\s+\d+\s+\S+\s+/i, ''), [it('in ', 'only there')]);
    const near = [1, 2, 3].map((n) => it(many(n, by), `no block more than ${many(n, by)} below the ones beside it`));
    return /^within\s/i.test(typed) ? pick(typed.replace(/^within\s+/i, ''), near) : pick(typed, near.map((c) => ({ ...c, v: `within ${c.v}` })));
  }
  const ways = line.match(/(?:^|:)\s*(blocks|strips)\s+(.*)$/i);
  if (ways) {
    if (!ways[2].includes(',')) return pick(ways[2], [it('1 to n', "the table's order"), it('n to 1', 'the other way round'), ...(/blocks/i.test(ways[1]) ? [it(`level within ${many(1, levelBy(ctx))}`, 'no block dug far below the ones beside it')] : [])]);
    const last = ways[2].split(',').pop()!.replace(/^\s+/, '');
    return pick(last, [it('any order', 'inside a group, blocks in any order'), it('lag ', 'a wait between them'), it('within ', 'kept inside a level or a group'), ...(/strips/i.test(ways[1]) ? [it('to ', 'down to a seam or bench')] : [])]);
  }
  const waits = /(^|\s)before\s/i.test(line);
  const side = line.split(/(?:^|\s)before\s/i).pop()!.replace(/^\s*off\s*:\s*/i, '');
  const of = waits ? side : side.replace(/^[^:/]+:\s*/, (m) => (items(m.replace(/:\s*$/, '')).every((w) => ctx.processes.some((p) => same(p, w))) ? '' : m));
  const pieces = of.split('/'), slots = slotsOf(ctx, group);
  let at = 0;
  for (const p of pieces.slice(0, -1)) {
    try {
      at = pieceOf(p.trim(), at, slots, ctx).next;
    } catch {
      return { from: line.length, items: [] };
    }
  }
  const now = pieces[pieces.length - 1].replace(/^\s+/, ''), named = namedPiece(now, ctx);
  const key = named ? (slots.find((s) => same(s, named.key)) ?? named.key) : slots[at];
  const word = (named && named.list !== now.trim() ? now.slice(named.key.length).replace(/^\s*/, '') : now).split(',').pop()!.replace(/^\s+/, '');
  const level = key && ctx.levels.includes(key) ? key : null, one = (key ?? '').toLowerCase();
  const shown = level ? (ctx.shown?.get(level) ?? []) : [];
  const below = !!level && ctx.slash.indexOf(level) > blockAt(ctx), strip = stripOf(ctx);
  const bare = word.trim().replace(/^to\s+/i, '');
  // A word in full, and a space: what may follow a place.
  if (bare && (bare === '*' || (!!level && known(bare, level, ctx)) || /^([+-]\d+|same)$/i.test(bare)) && (asked || /\s$/.test(word))) {
    const lower = slots.slice((level ? ctx.slash.indexOf(level) : at) + 1)[0];
    const next = [...(waits ? [it(', lag ', 'a wait after the first place is finished')] : [it('before ', 'then the place that waits')]), ...(lower ? [it('/ ', `then the ${lower.toLowerCase()}`)] : []), ...(waits ? [] : [it('waits until ', 'nothing starts before a date')])];
    return { from: line.length, items: /\s$/.test(word) ? next : next.map((c) => (c.v.startsWith(',') ? c : { ...c, v: ` ${c.v}` })) };
  }
  const own = level
    ? [
        ...(waits && same(level, strip) ? [it(named ? '+1' : `${one} +1`, `the next ${one} there is`), it(named ? '-1' : `${one} -1`, `the ${one} before`)] : []),
        ...ctx.names.filter((n) => same(n.level, level)).map((n) => it(n.name, 'a shared name')),
        it('*', `every ${one}`),
        ...shown.map((w) => it(w, one)),
        ...(below ? [...ctx.names.filter((n) => same(n.level, level)).map((n) => n.name), ...shown].map((w) => it(`to ${w}`, `down to and including ${w}`)) : []),
      ]
    : key === 'process'
      ? ctx.processes.map((p) => it(p, 'a process'))
      : waits
        ? [it('same', 'the first place’s own')]
        : [];
  const levels = named ? [] : [...ctx.slash.slice(at + (at ? 1 : 0)).map((l) => it(`${l.toLowerCase()} `, waits ? `by its ${l.toLowerCase()}, what's above it the same as the first place` : `any ${l.toLowerCase()}, each with its own above it`)), ...(ctx.own ?? []).map((g) => it(`${g} `, 'your group'))];
  const starts = !waits && pieces.length === 1 && !named ? [it('top down', 'the seam or bench above first'), it('processes in order', 'drill, blast, dig in each block'), it('blocks ', 'the way along the strip'), it(`blocks level within ${many(1, levelBy(ctx))}`, 'no block dug far below the ones beside it'), it('strips ', 'one strip after another'), it('rolling ramp ', 'ground left standing for trucks, moving on with the strips'), it('group ', 'the grouping the lines below use'), it('# ', 'a note'), it('off: ', 'a line kept but not read')] : [];
  return pick(word, [...own, ...levels, ...starts]);
}

/** What may come next in a rolling ramp, from what's after those words. */
function rampChoices(text: string, ctx: DepCtx, pick: (typed: string, all: Choice[]) => { from: number; items: Choice[] }): { from: number; items: Choice[] } {
  const it = (v: string, d: string): Choice => ({ v, d });
  const one = blockLevel(ctx).toLowerCase(), blocks = (ctx.shown?.get(blockLevel(ctx)) ?? []).map((w) => it(w, one));
  const colon = text.indexOf(':');
  if (colon < 0) return pick(text, WAYS.slice(0, 4).map((w) => it(`${w[0].toUpperCase()}${w.slice(1)}: `, 'a name for the ramp')));
  const rest = text.slice(colon + 1).replace(/^\s+/, ''), start = rest.match(DOWN);
  const ways = [it('blocks ', 'the blocks it goes down, first to last'), it('from block ', 'a block, a way and a grade')];
  if (!start) {
    const pieces = rest.split('/'), slots = ctx.slash.slice(0, blockAt(ctx)), now = pieces[pieces.length - 1], level = slots[pieces.length - 1];
    const word = now.split(',').pop()!.replace(/^\s+/, ''), shown = level ? (ctx.shown?.get(level) ?? []) : [];
    if (word.trim() && level && known(word.trim(), level, ctx) && /\s$/.test(word)) return pick('', [...(slots[pieces.length] ? [it('/ ', `then the ${slots[pieces.length].toLowerCase()}`)] : []), it(', blocks ', 'the blocks it goes down')]);
    return pick(word, [...(pieces.length === 1 || now.includes(',') ? ways : []), ...shown.map((w) => it(w, level.toLowerCase()))]);
  }
  const parts = rest.slice(start.index! + start[0].length).split(','), last = parts[parts.length - 1].replace(/^\s+/, '');
  let m: RegExpMatchArray | null;
  if (parts.length === 1 || /^then back\s/i.test(last)) {
    if ((m = last.match(/^(?:blocks?|from(?: block)?|then back)\s+(?:\S+\s+)?to\s+(\S*)$/i))) return pick(m[1], blocks);
    if ((m = last.match(/^from(?: block)?\s+\S+\s+(\S*)$/i))) return pick(m[1], [...WAYS.map((w) => it(`${w}, at 10 %`, 'to the end of the strip, at a grade')), it('to ', 'the last block it goes down')]);
    if ((m = last.match(/^(?:blocks?|then back)\s+\S+\s+(\S*)$/i))) return pick(m[1], [it('to ', 'the last block it goes down')]);
    if ((m = last.match(/^(?:blocks?|from block|then back)\s+(\S*)$/i))) return pick(m[1], blocks);
  }
  // Its first leg in full, and a space: what else it may say.
  const done = parts.length > 1 || /\s$/.test(last), comma = parts.length > 1 ? '' : ', ';
  if (!done) return pick(last, []);
  const more = [it(`${comma}at 10 %`, 'each piece dug as far down as that grade gets'), it(`${comma}then back `, 'a switchback: the blocks it comes back along'), it(`${comma}lag `, 'a wait after the next strip is down to there')];
  return pick(parts.length > 1 ? last : '', more);
}

/** The grouping a line is under. */
export function groupAt(text: string, row: number, ctx: DepCtx): string {
  const set = text.split('\n').slice(0, row).reverse().map((l) => l.trim().match(/^group\s+(.+)$/i)?.[1]).find((g) => g && (/^none$/i.test(g) || [...(ctx.groupings ?? []), ...ctx.fields].some((x) => same(x, g))));
  return !set || /^none$/i.test(set) ? '' : ([...(ctx.groupings ?? []), ...ctx.fields].find((x) => same(x, set)) ?? '');
}

/** Lines to start from in the table's own words. `between` is the page of what ties pits together. */
export function depExamples(ctx: DepCtx, between: boolean): Example[] {
  const strip = stripOf(ctx), low = ctx.slash[ctx.slash.length - 1], pit = ctx.slash.length > 3 ? ctx.slash[0] : null;
  // Where pits name them differently, the shared names: the table's own top and bottom may be of two pits.
  const named = ctx.names.filter((x) => same(x.level, low)).map((x) => x.name);
  const words = (l: string) => ctx.shown?.get(l) ?? [], lows = named.length > 1 ? named : words(low), s = strip.toLowerCase(), b = low.toLowerCase();
  const out: Example[] = [];
  if (lows.length > 1 && strip) {
    const [top, end] = [lows[0], lows[lows.length - 1]];
    out.push({ title: `Finish each ${s} before the next`, look: `Nothing starts on a ${s} until ${end} is out on the one before.`, lines: [`${b} ${end} before ${s} +1 / ${b} ${top}`] });
    out.push({ title: `Keep one ${b} ahead`, look: `${top} goes ahead one ${s} at a time.`, lines: [`${b} ${top} before ${s} +1 / ${b} ${top}`] });
  }
  if (!between) out.unshift({ title: 'The usual order in a block', look: 'Processes in order, then down the stack, then along the strip.', lines: ['processes in order', 'top down', 'blocks 1 to n'] });
  const block = ctx.slash[blockAt(ctx)], blocks = block && block !== low ? words(block) : [];
  if (!between && blocks.length > 1) {
    const by = levelBy(ctx), one = many(1, by);
    out.push({ title: `Keep a ${s}'s ${many(2, block).slice(2)} level`, look: `No ${block.toLowerCase()} is dug more than ${one} below the ones beside it, so trucks can get along the ${s}. Change the number to let them be further apart.`, lines: [`blocks level within ${one}`] });
  }
  if (!between && blocks.length > 2 && strip) {
    const [a, z] = [blocks[0], blocks[Math.min(6, blocks.length - 1)]];
    out.push({ title: `Leave a ramp in each ${s}`, look: `Each ${block.toLowerCase()} from ${a} to ${z} is dug a ${b} deeper than the one before. What's left standing goes when the next ${s} is down to there.`, lines: [`rolling ramp West: blocks ${a} to ${z}`] });
  }
  if (between && pit && words(pit).length > 1) out.unshift({ title: `One ${pit.toLowerCase()} before another`, look: `Nothing starts in ${words(pit)[1]} until all of ${words(pit)[0]} is out. Name a ${s} on each side to hold less.`, lines: [`${words(pit)[0]} before ${words(pit)[1]}`] });
  return out;
}

// ---- Colours -----------------------------------------------------------------------------------------------------------

/** Each stretch of a line and what it is, as the path pad colours its own; a piece that starts with its level's name
 *  (`seam Lower`) is that level's colour wherever it stands. */
export function depTokens(line: string, levels: readonly string[] = []): Token[] {
  const start = line.search(/\S/);
  if (start < 0) return [];
  if (line[start] === '#') return [{ from: start, to: line.length, kind: 'note' }];
  const out: Token[] = [];
  // A ramp's name is its own; what follows its blocks is a block's colour, not a place's.
  const ramp = /^\s*(?:off\s*:\s*)?rolling ramp\b/i.test(line);
  const word = /\b(rolling ramp[^:]*|then back|from block|before|then|waits until|lag|where|in|within|any order|top down|processes in order|blocks level|blocks|strips|blast unit|group|off|same|over|under|between|at least|at most|and)\b|\bat \d+(?:\.\d+)? ?%|[+-]\d+\b/gi;
  let seg = 0, from = start;
  const put = (a: number, b: number, kind: Token['kind']) => void (line.slice(a, b).trim() && out.push({ from: a, to: b, kind }));
  const plain = (a: number, b: number) => {
    for (const m of line.slice(a, b).matchAll(/[/>:,]|[^/>:,]+/g)) {
      const at = a + m.index;
      if (/^[/>:,]$/.test(m[0])) {
        put(at, at + 1, 'mark');
        if (m[0] === '/') seg++;
      } else {
        const says = levels.findIndex((l) => m[0].trim().toLowerCase().startsWith(`${l.toLowerCase()} `) || same(m[0], l));
        const k = says < 0 ? seg : says === levels.length - 1 ? 2 : says;
        put(at, at + m[0].length, k === 0 ? 'top' : k === 1 ? 'block' : 'leaf');
      }
    }
  };
  word.lastIndex = start;
  for (let m = word.exec(line); m; m = word.exec(line)) {
    plain(from, m.index);
    // `Mining group B-C` names a group in a place; only a line that starts with it sets one.
    if (/^group$/i.test(m[0]) && m.index !== start) plain(m.index, m.index + m[0].length);
    else put(m.index, m.index + m[0].length, 'word');
    if (/^(before|then)$/i.test(m[0])) seg = 0;
    if (ramp && /^(blocks|from block|then back)$/i.test(m[0])) seg = 1;
    from = m.index + m[0].length;
  }
  plain(from, line.length);
  return out;
}
