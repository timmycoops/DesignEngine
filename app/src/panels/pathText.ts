// A unit's path as text (decision 0133): what the pad shows and reads. The Paths table stays what is stored: the text is
// made from its rows and read back into them, the same rows either way. Read top to bottom: a set line (`process Waste
// dig`, `group strip, stay, claim`) holds for every line below it until it's set again; a path line is a place on the
// levels below those every leaf shares (`1-3 / B09-B01 / U`), a `where` after it on the fields; `+` and `-` are blocks put
// on and left off by hand; `&` is another row worked with the line above; `deadhead 36h` is a walk from the
// lines above to those below (0141), a row of its own; `#` is a note, kept with the line under it. Pure, so the tests run it
// without the app.
import { partsOf, RANGE_KEY, splitPlace, type UnitLine } from './pathLines.ts';

/** A row of a unit's path, as the Paths table keeps it: its line's number, and each cell. */
export interface TextRow extends Sets {
  line: number;
  process: string;
  place: string;
  order: string;
  add: string;
  leave: string;
  advance: string;
  /** On a row that digs nothing, how long the unit walks: from the lines above it to those below (0141). */
  deadhead: string;
  /** Its note, a line of text a line. */
  note: string;
}
/** What the pad's own set lines set (0133). */
interface Sets {
  group: string;
  by: string;
  stay: string;
  claim: string;
  pick: string;
  label: string;
}
const NONE: Sets = { group: '', by: '', stay: '', claim: '', pick: '', label: '' };

/** Each cell of a row and the Paths table's column it's kept in. */
export const CELLS: readonly [Exclude<keyof TextRow, 'line'>, string][] = [
  ['process', 'process'],
  ['place', 'place'],
  ['order', 'order'],
  ['add', 'add'],
  ['leave', 'leave out'],
  ['advance', 'advance'],
  ['group', 'group'],
  ['by', 'groups by'],
  ['stay', 'stay'],
  ['claim', 'claim'],
  ['pick', 'pick'],
  ['label', 'label'],
  ['deadhead', 'deadhead'],
  ['note', 'note'],
];

/** What a line of the text is, and what's said after it. */
export interface TextLine {
  kind: 'blank' | 'note' | 'set' | 'path' | 'walk' | 'more' | 'part' | 'err';
  /** The path line's number, on its line and on the lines that add to it; a deadhead's on its own. */
  line?: number;
  /** What a set line does, or what a half-typed one needs next. */
  says?: string;
  /** What's wrong, and what puts it right in a click. */
  err?: string;
  fix?: Fix;
}
export interface Fix {
  says: string;
  /** The lines that go in its place. */
  lines: string[];
}
export interface TextRead {
  rows: TextRow[];
  lines: TextLine[];
  errors: number;
  parts: number;
}

/** Thrown for a line that stops short: what comes next. */
export class Unfinished {
  readonly next: string;
  constructor(next: string) {
    this.next = next;
  }
}
/** Thrown for a mistake, with what puts it right where the pad can: whole lines, or a piece of the line swapped. */
export class Mistake {
  readonly why: string;
  readonly fix?: { says: string; lines?: string[]; swap?: [string, string] };
  constructor(why: string, fix?: Mistake['fix']) {
    this.why = why;
    this.fix = fix;
  }
}

/** What the text needs from the scheduled table and the schedule. */
export interface TextCtx {
  /** The table's levels, top down. */
  levels: string[];
  /** The levels the slash form names, top down: those below the ones every leaf shares. */
  slash: string[];
  /** The word of each level every leaf shares. */
  top?: string[];
  /** Each slash level's words as the table writes them, in order. */
  shown?: Map<string, string[]>;
  /** The table's blocks and what's above them ([`nodesOf`]). */
  nodes?: TableNodes;
  /** The table's named ranges, which the Paths table keeps by id. */
  ranges?: { id: string; name: string }[];
  processes: string[];
  /** The number fields a `where` may compare, and the columns of words one may name (`seam is U`). */
  fields: string[];
  wordFields?: string[];
  /** What a `group` may name besides a level or a field: the groupings, and the table's columns of words. */
  groupings?: string[];
  /** Those of the groupings the planner made, on the Groups page or the pit; the rest are the table's columns of words. */
  own?: string[];
  /** The planner's own sorts: a name, and what each goes by. */
  sorts?: { name: string; by: string }[];
  /** The process a path starts on before any `process` line. */
  firstProcess: string;
}

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const items = (list: string) => list.split(',').map((x) => x.trim()).filter(Boolean);
const isNo = (w: string) => /^(no|n|false|0)$/i.test(w.trim());
const isYes = (w: string) => /^(yes|y|true|1)$/i.test(w.trim());
const SET_WORDS = ['process', 'advance', 'order', 'group', 'groups', 'pick', 'label', 'deadhead'];

/** A direction as the text writes it, `down` or an arrow, and the words before it. */
function directed(words: string): { name: string; down: boolean } {
  const m = words.trim().match(/^(.*?)\s*(↑|↓|\sup|\sdown)$/i);
  return m && m[1] ? { name: m[1].trim(), down: /↓|down/i.test(m[2]) } : { name: words.trim(), down: false };
}
const arrow = (down: boolean) => (down ? '↓' : '↑');

// ---- Set lines ---------------------------------------------------------------------------------------------------------

/** A stay as a group line writes it: nothing, `stay`, `stay 48h` or `stay 2 days`. */
function stayWords(stay: string): string {
  const w = stay.trim();
  if (!w || isNo(w)) return '';
  if (/^(yes|y|true)$/i.test(w)) return ', stay';
  const hours = w.match(/^([\d.]+)\s*(h|hrs?|hours?)?$/i);
  return `, stay ${hours ? `${hours[1]}h` : w}`;
}

/** A deadhead's time as its line writes it: `36h`, `2 days`. */
function walkWords(time: string): string {
  const w = time.trim().replace(/\s+/g, ' ');
  const hours = w.match(/^([\d.]+) ?(h|hrs?|hours?)?$/i);
  const days = w.match(/^([\d.]+) ?(d|days?)$/i);
  return hours ? `${+hours[1]}h` : days ? `${+days[1]} day${+days[1] === 1 ? '' : 's'}` : w;
}

/** The group's set line from its cells: `group Strip, stay 48h, claim`. */
const groupLine = (s: Sets) => (s.group ? `group ${s.group}${stayWords(s.stay)}${isYes(s.claim) ? ', claim' : ''}` : 'group none');

/** The set lines that take what's set to what a row has. */
function setLines(was: Sets, now: Sets): string[] {
  const out: string[] = [];
  if (groupLine(was) !== groupLine(now)) out.push(groupLine(now));
  // A new group starts with its pieces as written.
  const by = same(was.group, now.group) ? was.by : '';
  if (!same(by, now.by)) out.push(now.by.trim() ? `groups by ${now.by.trim()}` : 'groups as written');
  const pick = (s: Sets) => s.pick.trim() || 'first';
  if (!same(pick(was), pick(now))) out.push(`pick ${pick(now)}`);
  if (was.label.trim() !== now.label.trim()) out.push(now.label.trim() ? `label ${now.label.trim()}` : 'label none');
  return out;
}

/** A field of the table by name, or a sentence saying it hasn't one. */
function fieldNamed(name: string, ctx: TextCtx): string {
  const field = ctx.fields.find((f) => same(f, name));
  if (!field) throw new Mistake(`${name || '(nothing)'} isn't a number field of the table`);
  return field;
}

/** One of an `order`'s names as the table writes it: a sort of the planner's, a level, a field, one field over another, or
 *  a grouping or column of words. */
function orderItem(w: string, ctx: TextCtx): string {
  const { name, down } = directed(w);
  const sorts = (ctx.sorts ?? []).map((s) => s.name);
  // A level or a list of words the table's way round is written alone.
  const plain = [...sorts, ...ctx.levels, ...(ctx.groupings ?? []), ...(ctx.wordFields ?? [])].find((x) => same(x, name));
  if (plain) return down ? `${plain} ↓` : plain;
  const field = ctx.fields.find((x) => same(x, name));
  if (field) return `${field} ${arrow(down)}`;
  const two = name.split(' / ');
  if (two.length === 2) return `${fieldNamed(two[0], ctx)} / ${fieldNamed(two[1], ctx)} ${arrow(down)}`;
  throw new Mistake(`${name} isn't a sort of yours, a level or a field: ${[...sorts, ...ctx.slash].join(', ')}`);
}

/** What an `order` does in words, a sort of the planner's written out. */
function orderSays(named: readonly string[], ctx: TextCtx): string {
  const own = named.length === 1 ? ctx.sorts?.find((s) => same(s.name, directed(named[0]).name)) : undefined;
  return own ? `${directed(named[0]).down ? 'the other way round from ' : ''}${items(own.by).join(', then ')}` : `in order of ${named.join(', then ')}`;
}

/** What a `group` line gathers by, as the table names them: a level, a grouping or a field, or several set off by strokes
 *  (`strip / horizon`), a name with a stroke of its own found whole. */
function groupItems(words: string, ctx: TextCtx): string[] {
  const all = [...ctx.levels, ...(ctx.groupings ?? []), ...ctx.fields];
  const find = (w: string) => all.find((g) => same(g, w));
  const spaced = words.split(' / '), whole = find(words);
  const named = whole ? [words] : spaced.every((w) => find(w)) ? spaced : words.split('/');
  if (named.length > 1 && !named[named.length - 1].trim()) throw new Unfinished('another level, group or field to split it by');
  const out = named.map((w) => {
    const g = find(w);
    if (!g) throw new Mistake(`${w.trim() || '(nothing)'} isn't a level, a grouping or a field: ${[...ctx.slash, ...(ctx.groupings ?? [])].join(', ')}, or none`);
    return g;
  });
  const twice = out.find((g, i) => out.indexOf(g) !== i);
  if (twice) throw new Mistake(`${twice.toLowerCase()} is there twice`);
  return out;
}

/** What a set line sets, from its word, and what it says; null for a line that isn't one of these. */
function readSet(word: string, t: string, set: Sets, ctx: TextCtx): { set: Sets; says: string } | null {
  const rest = t.slice(word.length).trim();
  if (word === 'group') {
    const [name, ...options] = rest.split(',').map((w) => w.trim());
    if (/^none$/i.test(name) && !options.length) return { set: { ...set, group: '', by: '', stay: '', claim: '' }, says: 'the lines below are not in groups' };
    const group = groupItems(name, ctx).join(' / ');
    let stay = '', claim = '';
    for (const o of options.filter(Boolean)) {
      const time = o.match(/^stay\s+(\d+(?:\.\d+)?)\s*(h|hrs?|hours?|d|days?)?$/i);
      if (/^stay$/i.test(o)) stay = 'yes';
      else if (time && +time[1] > 0) stay = /^d/i.test(time[2] ?? '') ? `${time[1]} day${+time[1] === 1 ? '' : 's'}` : `${time[1]} h`;
      else if (/^claim$/i.test(o)) claim = 'yes';
      else throw new Mistake(`"${o}": after the group, stay, stay 48h or claim`);
    }
    if (claim && !stay) throw new Mistake('claim goes with stay: it keeps others out of the group the unit stays in');
    const one = group.toLowerCase();
    const says = !stay ? `in groups by ${one}` : `stays in each ${one} until it's mined out${stay === 'yes' ? '' : `, or leaves after waiting ${stay}`}${claim ? ', others kept out' : ''}`;
    return { set: { ...set, group, by: same(group, set.group) ? set.by : '', stay, claim }, says };
  }
  if (word === 'groups') {
    if (!set.group) throw new Mistake('groups by needs a group line above it, like group strip');
    if (/^as written$/i.test(rest)) return { set: { ...set, by: '' }, says: 'the groups in the order written' };
    const m = rest.match(/^by\s+(.+)$/i);
    if (!m) throw new Mistake('groups by a field and ↑ or ↓, like groups by coal_t ↓, or groups as written');
    const { name, down } = directed(m[1]);
    const [of, per] = ctx.fields.some((f) => same(f, name)) ? [name] : name.split(' / ');
    const by = per === undefined ? fieldNamed(of, ctx) : `${fieldNamed(of, ctx)} / ${fieldNamed(per, ctx)}`;
    return { set: { ...set, by: `${by} ${arrow(down)}` }, says: `the ${set.group.toLowerCase()} with the ${down ? 'most' : 'least'} ${by} first` };
  }
  if (word === 'pick') {
    if (/^first$/i.test(rest)) return { set: { ...set, pick: '' }, says: 'takes the first released, in order' };
    if (/^nearest$/i.test(rest)) return { set: { ...set, pick: 'nearest' }, says: 'takes the released task nearest the last it dug' };
    const m = rest.match(/^(lowest|highest)\s+(.+)$/i);
    if (!m) throw new Mistake('pick first, nearest, lowest and a field, or highest and a field');
    const pick = `${m[1].toLowerCase()} ${fieldNamed(m[2], ctx)}`;
    return { set: { ...set, pick }, says: `takes the released task with the ${pick}` };
  }
  if (word === 'label') return /^none$/i.test(rest) ? { set: { ...set, label: '' }, says: 'the lines below have no label' } : { set: { ...set, label: rest }, says: 'names the lines below in the output' };
  if (word === 'stay' || word === 'claim') {
    const group = `group ${ctx.slash[0].toLowerCase()}, stay${word === 'claim' ? ', claim' : ''}`;
    throw new Mistake(`${word} goes on a line of its own, above the lines it's for`, { says: `Put "${group}" above it`, lines: rest ? [group, rest] : [group] });
  }
  return null;
}

// ---- Numbers and where -------------------------------------------------------------------------------------------------

const COMPARE = /^(<=|>=|<|>)\s*(-?\d+(\.\d+)?)$/;
const SPAN = /^(-?\d+(\.\d+)?)\s*-\s*(-?\d+(\.\d+)?)$/;
const NUM = '-?(?:\\d{1,3}(?:,\\d{3})+|\\d+)(?:\\.\\d+)?\\s?[km]?';
/** The comparisons, as the table keeps them and as typed; the first of each is how the text writes it. */
const OPS: [string, string[]][] = [
  ['>=', ['at least', '>=']],
  ['<=', ['at most', '<=']],
  ['>', ['over', 'above', 'more than', '>']],
  ['<', ['under', 'below', 'less than', '<']],
];
const OP_WORDS = [...OPS.flatMap(([, w]) => w), 'between', 'is not', "isn't", 'is', '='];

/** A number as typed: `20,000`, `20k`, `1.5m`. */
export function numberFrom(typed: string): number | null {
  const m = typed.trim().match(new RegExp(`^(${NUM})$`, 'i'));
  if (!m) return null;
  const w = m[1].replace(/,/g, '').toLowerCase();
  const times = w.endsWith('k') ? 1e3 : w.endsWith('m') ? 1e6 : 1;
  return Number((parseFloat(w) * times).toPrecision(15));
}
/** A number as the text writes it: `20,000`. */
export const numberShown = (x: number) => x.toLocaleString('en-AU', { maximumFractionDigits: 12 });

/** The field a clause starts with, and what follows it; none where it names none. */
function fieldAt(clause: string, ctx: TextCtx): { field: string; words: boolean; rest: string } | null {
  const all = [...ctx.fields.map((f) => ({ field: f, words: false })), ...(ctx.wordFields ?? []).map((f) => ({ field: f, words: true }))];
  const low = clause.toLowerCase();
  const found = all.filter(({ field }) => low.startsWith(field.toLowerCase()) && !/\w/.test(clause[field.length] ?? ' ')).sort((a, b) => b.field.length - a.field.length)[0];
  return found ? { ...found, rest: clause.slice(found.field.length) } : null;
}

/** The clauses of a `where`. An `and` or a comma ends a clause of numbers (but a between's own `and`); in a list of words
 *  it does only where a field follows. */
export function clausesOf(where: string, ctx: TextCtx): string[] {
  const out: string[] = [];
  let from = 0;
  const op = new RegExp(`^\\s*(${OP_WORDS.map((w) => (/[a-z]$/i.test(w) ? `${w}\\b` : w)).join('|')})`, 'i');
  const half = new RegExp(`\\bbetween\\s+${NUM}$`, 'i');
  for (const m of where.matchAll(/\s+and\s+|\s*,(?!\d{3}(?!\d))\s*/gi)) {
    const so = where.slice(from, m.index), next = where.slice(m.index + m[0].length);
    if (half.test(so)) continue;
    const known = fieldAt(next, ctx), own = fieldAt(so.trim(), ctx);
    const rest = known ? known.rest : next.replace(/^[A-Za-z_]\w*/, '');
    if ((own && !own.words) || (known && !known.rest.trim()) || (rest !== next && op.test(rest))) {
      out.push(so);
      from = m.index + m[0].length;
    }
  }
  return [...out, where.slice(from)];
}

/** One clause as the place filter words the Paths table keeps: `ash under 12` is `ash: <12`. */
export function clauseFrom(clause: string, ctx: TextCtx): { field: string; list: string } {
  const c = clause.trim();
  const at = fieldAt(c, ctx);
  if (!at) {
    if ([...ctx.fields, ...(ctx.wordFields ?? [])].some((f) => f.toLowerCase().startsWith(c.toLowerCase()))) throw new Unfinished('pick a field');
    throw new Mistake(`${c.match(/^[A-Za-z_]\w*/)?.[0] ?? c} isn't a field of the table`);
  }
  const { field } = at;
  const rest = at.rest.trim(), low = rest.toLowerCase();
  if (at.words) {
    const m = rest.match(/^(is not|isn't|is|=)(?:\s+(.*))?$/i);
    if (!m && !['is', 'is not'].some((w) => w.startsWith(low))) throw new Mistake(`"${c}": is or is not, then a word, like ${field} is U`);
    const list = (m?.[2] ?? '').split(/\s*,\s*|\s+(?:and|or)\s+/i).map((w) => w.trim()).filter(Boolean);
    if (!m || !list.length) throw new Unfinished(m ? 'pick a word' : 'is, or is not');
    return { field, list: list.map((w) => (/^is$|^=$/i.test(m[1]) ? w : `!${w}`)).join(', ') };
  }
  if (!rest) throw new Unfinished('over, under or between');
  const between = rest.match(new RegExp(`^(?:between\\s+)?(${NUM})\\s*(?:-|\\sand\\s)\\s*(${NUM})$`, 'i'));
  if (between) return { field, list: `${numberFrom(between[1])}-${numberFrom(between[2])}` };
  if (new RegExp(`^between(\\s+${NUM}(\\s+and)?)?$`, 'i').test(rest)) throw new Unfinished(/\d/.test(rest) ? 'and, then the higher number' : 'the lower number');
  for (const [op, words] of OPS)
    for (const w of words)
      if (low.startsWith(w)) {
        const typed = rest.slice(w.length).trim();
        if (!typed) throw new Unfinished('a number');
        const n = numberFrom(typed);
        if (n !== null) return { field, list: `${op}${n}` };
      }
  const is = rest.match(new RegExp(`^(?:is|=)\\s*(${NUM})$`, 'i'));
  if (is) return { field, list: `${numberFrom(is[1])}` };
  if (OP_WORDS.some((w) => w.startsWith(low))) throw new Unfinished(low === 'is' || low === '=' ? 'a number' : 'over, under or between');
  throw new Mistake(`"${c}": over, under or between a number, like ${field} under 12`);
}

/** A clause from what the table keeps, or null where the words can't say it. */
export function clauseToText(key: string, list: string, ctx: TextCtx): string | null {
  if (ctx.fields.some((f) => same(f, key))) {
    const m = list.match(COMPARE);
    if (m) return `${key} ${OPS.find(([op]) => op === m[1])![1][0]} ${numberShown(+m[2])}`;
    const span = list.match(SPAN);
    if (span) return `${key} between ${numberShown(+span[1])} and ${numberShown(+span[3])}`;
    return /^-?\d+(\.\d+)?$/.test(list) ? `${key} is ${numberShown(+list)}` : null;
  }
  if (!ctx.wordFields?.some((f) => same(f, key))) return null;
  const words = items(list);
  const not = words.filter((w) => w.startsWith('!')).length;
  if (!words.length || (not && not < words.length) || words.some((w) => w === '*' || /\b(and|or)\b|^!?(is|not)\b|;/i.test(w))) return null;
  return `${key} ${not ? 'is not' : 'is'} ${words.map((w) => w.replace(/^!/, '')).join(', ')}`;
}

/** Where a `where` being typed has got to at the cursor: what's typed of the next part, and the place without it. */
export interface WhereAt {
  stage: 'field' | 'op' | 'number' | 'to' | 'words' | 'next';
  /** The line's place with the clauses finished before this one, as the Paths table keeps it. */
  place: string;
  field?: string;
  /** Whether the field is one of words. */
  words?: boolean;
  /** `over`, `under` and the rest as the text writes them, and a between's lower number. */
  op?: string;
  low?: number;
  typed: string;
}

export function whereAt(before: string, ctx: TextCtx): WhereAt | null {
  const piece = before.slice(before.lastIndexOf(';') + 1).replace(/^\s*&/, '');
  const m = piece.match(/^(.*?)(?:^|\s)where\s(.*)$/i);
  if (!m || before.trimStart().startsWith('#')) return null;
  const clauses = clausesOf(m[2].replace(/^\s+/, ''), ctx);
  const last = clauses.pop()!.replace(/^\s+/, '');
  let place = '';
  try {
    place = placeFromText(clauses.length ? `${m[1].trim() || '*'} where ${clauses.join(' and ')}` : m[1].trim() || '*', ctx);
  } catch {
    // What's before it doesn't read: its choices are those of the whole table.
  }
  const at = fieldAt(last, ctx);
  if (!at || !at.rest) return { stage: 'field', place, typed: last };
  const more = { place, field: at.field, words: at.words };
  const rest = at.rest.replace(/^\s+/, '');
  if (at.words) {
    const is = rest.match(/^(is not|isn't|is|=)\s+(.*)$/i);
    if (!is || (/^is$/i.test(is[1]) && /^n(ot?)?$/i.test(is[2]))) return { ...more, stage: 'op', typed: rest };
    return { ...more, stage: 'words', op: /^is$|^=$/i.test(is[1]) ? 'is' : 'is not', typed: is[2].split(/,\s*/).pop()! };
  }
  const op = [...OPS.flatMap(([, w]) => w.map((x) => [x, w[0]])), ['between', 'between'], ['is', 'is'], ['=', 'is']].find(([w]) => rest.toLowerCase().startsWith(w) && (/\s/.test(rest[w.length] ?? '') || !/[a-z]$/.test(w)));
  if (!op) return { ...more, stage: 'op', typed: rest };
  const typed = rest.slice(op[0].length).replace(/^\s+/, '');
  if (op[1] === 'between') {
    const two = typed.match(new RegExp(`^(${NUM})\\s+and\\s(.*)$`, 'i'));
    if (two) return { ...more, stage: /\d\s$/.test(two[2]) ? 'next' : 'number', op: 'between', low: numberFrom(two[1])!, typed: two[2].trim() };
    if (new RegExp(`^${NUM}\\s+\\w*$`, 'i').test(typed)) return { ...more, stage: 'to', op: 'between', typed: typed.match(/\s(\w*)$/)![1] };
  }
  return { ...more, stage: /[\dkm]\s+$/i.test(typed) ? 'next' : 'number', op: op[1], typed: typed.trim() };
}

/** What the engine says a line can be filtered by (`scheduleLineFields`). */
export interface LineFields {
  tasks: number;
  fields: { name: string; unit: string; range: [number, number] | null; words: [string, number][] }[];
  values: number[];
}
/** What may come next: what it writes, and what it does. */
export interface Choice {
  v: string;
  d: string;
  /** One that makes a sort or a group of the planner's own, for the line, in place of writing words on it. */
  make?: 'sort' | 'group';
}

/** A value to read in passing: `537,868`, `17.5`, `0.43`. */
const rough = (x: number) => x.toLocaleString('en-AU', { maximumFractionDigits: Math.abs(x) >= 100 ? 0 : Math.abs(x) >= 10 ? 1 : 2 });

/** How many of the values a comparison keeps. */
export function keeps(values: readonly number[], op: string, x: number, low = -Infinity): number {
  if (op === 'over') return values.filter((v) => v > x).length;
  if (op === 'at least') return values.filter((v) => v >= x).length;
  if (op === 'under') return values.filter((v) => v < x).length;
  if (op === 'at most') return values.filter((v) => v <= x).length;
  if (op === 'between') return values.filter((v) => v >= Math.min(low, x) && v <= Math.max(low, x)).length;
  return values.filter((v) => v === x).length;
}

/** Round numbers that cut the values (low first) at about a tenth, a quarter, a half, three quarters and nine tenths. */
export function cutsOf(values: readonly number[]): number[] {
  if (!values.length) return [];
  const out = [0.1, 0.25, 0.5, 0.75, 0.9].map((q) => Number(values[Math.min(values.length - 1, Math.floor(q * values.length))].toPrecision(2)));
  return [...new Set(out)].filter((x) => x > values[0] && x < values[values.length - 1]);
}

/** What may come next in a `where`: the fields this line's tasks differ in, a comparison, then numbers of theirs with how
 *  many tasks each keeps. */
export function whereChoices(w: WhereAt, data: LineFields | null, ctx: TextCtx): Choice[] {
  const typed = w.typed.trim().toLowerCase();
  const begins = (c: Choice) => c.v.trim().toLowerCase().startsWith(typed) && c.v.trim().toLowerCase() !== typed;
  const of = (n: number) => `keeps ${numberShown(n)} of ${numberShown(data?.tasks ?? 0)} tasks`;
  if (w.stage === 'field') {
    const all = data ? data.fields.map((f) => ({ v: `${f.name} `, d: f.range ? `${rough(f.range[0])} to ${rough(f.range[1])}${f.unit ? ` ${f.unit}` : ''}` : f.words.map(([x]) => x).slice(0, 5).join(', ') + (f.words.length > 5 ? '…' : '') })) : [...ctx.fields, ...(ctx.wordFields ?? [])].map((f) => ({ v: `${f} `, d: 'a field' }));
    return all.filter((c) => !typed || c.v.toLowerCase().includes(typed));
  }
  if (w.stage === 'op')
    return (w.words ? [{ v: 'is ', d: 'one or more words' }, { v: 'is not ', d: 'all but these' }] : [{ v: 'over ', d: 'more than a number' }, { v: 'under ', d: 'less than a number' }, { v: 'between ', d: 'from one number to another' }]).filter(begins);
  if (w.stage === 'to') return [{ v: 'and ', d: 'then the higher number' }];
  if (w.stage === 'words') {
    const field = data?.fields.find((f) => same(f.name, w.field ?? ''));
    return (field?.words ?? []).map(([x, n]) => ({ v: x, d: of(w.op === 'is' ? n : data!.tasks - n) })).filter(begins);
  }
  if (w.stage === 'number' && data) {
    const plain = typed.replace(/,/g, '');
    const lower = w.op === 'between' && w.low === undefined;
    return cutsOf(data.values)
      .filter((x) => w.low === undefined || x > w.low)
      .map((x) => ({ x, v: `${numberShown(x)}${lower ? ' ' : ''}`, d: lower ? `${numberShown(keeps(data.values, 'under', x))} tasks are under it` : of(keeps(data.values, w.op!, x, w.low)) }))
      .filter(({ x }) => String(x).startsWith(plain) && String(x) !== plain)
      .map(({ v, d }) => ({ v, d }));
  }
  return [];
}

/** A `where` at the cursor in a sentence: what to pick next, or what the number typed keeps. */
export function whereSays(w: WhereAt, data: LineFields | null): string {
  const f = data?.fields.find((x) => same(x.name, w.field ?? ''));
  const span = f?.range ? `: ${rough(f.range[0])} to ${rough(f.range[1])}${f.unit ? ` ${f.unit}` : ''} on these tasks` : '';
  if (w.stage === 'field') return 'Filter by which field?';
  if (w.stage === 'op') return w.words ? `${w.field} is, or is not?` : `${w.field} over, under or between?`;
  if (w.stage === 'to') return 'Then and, and the higher number';
  if (w.stage === 'words') return `${w.field} ${w.op} which? A comma takes more than one`;
  const x = numberFrom(w.typed);
  if (x === null || !data) return `${w.field} ${w.op} what${span}?`;
  if (w.op === 'between' && w.low === undefined) return 'Then and, and the higher number';
  return `${w.field} ${w.op} ${w.low === undefined ? '' : `${numberShown(w.low)} and `}${numberShown(x)} keeps ${numberShown(keeps(data.values, w.op!, x, w.low))} of ${numberShown(data.tasks)} tasks`;
}

// ---- Words of a level --------------------------------------------------------------------------------------------------

/** A word's letters and the number it ends in (`B04` is b and 4), or null where it ends in none. */
export function numbered(w: string): [string, number] | null {
  if (/^-?\d+(\.\d+)?$/.test(w)) return ['', Number(w)];
  const m = w.match(/^(.*?)(\d+)$/);
  return m ? [m[1].toLowerCase(), Number(m[2])] : null;
}

/** The words of a level an item of a list takes in, as the engine reads it: itself, or those numbered between a span's
 *  ends (`B04-B09`, `b4-9`), whichever way round it's written. */
export function wordsIn(item: string, words: readonly string[]): string[] {
  const one = words.filter((w) => same(w, item));
  if (one.length) return one;
  for (let at = item.indexOf('-', 1); at > 0; at = item.indexOf('-', at + 1)) {
    const a = numbered(item.slice(0, at).trim()), b = numbered(item.slice(at + 1).trim());
    if (!a || !b || (b[0] && b[0] !== a[0])) continue;
    const [low, high] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])];
    const fits = words.filter((w) => {
      const n = numbered(w);
      return !!n && n[0] === a[0] && n[1] >= low && n[1] <= high;
    });
    return a[1] > b[1] ? fits.reverse() : fits;
  }
  return [];
}

/** A list on a level checked against the table's words. Refused for a word it hasn't: unfinished where words start with
 *  it, put right where one ends in its number (`3` for `B03`), or where a span's ends have no number to count between. */
function wordsCheck(list: string, level: string, ctx: TextCtx, piece: string) {
  const shown = ctx.shown?.get(level) ?? [];
  if (!shown.length) return;
  const one = level.toLowerCase();
  const all = shown.length > 6 ? `${shown[0]} to ${shown[shown.length - 1]}` : shown.join(', ');
  const put = (item: string, right: string): Mistake['fix'] => ({ says: `Change ${item} to ${right}`, swap: [piece, piece.split('/').map((s) => (s.trim() === list ? s.replace(item, right) : s)).join('/')] });
  for (const raw of list.split(',')) {
    const item = raw.trim().replace(/^!/, '').trim();
    if (!item || item === '*' || COMPARE.test(item) || wordsIn(item, shown).length) continue;
    const ends = item.split('-').map((x) => x.trim());
    const at = ends.map((e) => shown.findIndex((w) => same(w, e)));
    if (ends.length === 2 && at[0] >= 0 && at[1] >= 0) {
      const run = shown.slice(Math.min(...at), Math.max(...at) + 1);
      throw new Mistake(`${item} has no numbers to count between: list each ${one}`, put(item, (at[0] > at[1] ? run.reverse() : run).join(', ')));
    }
    // `3` for `B03`, or `b3`.
    const ending = (w: string) => {
      const n = numbered(w);
      return n ? shown.find((k) => numbered(k)?.[1] === n[1] && (!n[0] || numbered(k)![0] === n[0])) : undefined;
    };
    if (ends.every((e) => shown.some((w) => same(w, e)) || ending(e))) throw new Mistake(`${ends.find((e) => ending(e))} isn't a ${one}: ${ending(ends.find((e) => ending(e))!)} is`, put(item, ends.map((e) => ending(e) ?? e).join('-')));
    const bad = ends.find((e) => !shown.some((w) => same(w, e))) ?? item;
    if (!bad || shown.some((k) => k.toLowerCase().startsWith(item.toLowerCase()))) throw new Unfinished(bad ? `a ${one}, ${all}` : `the other end of the span`);
    throw new Mistake(`${bad} isn't a ${one} of the table: ${all}`);
  }
}

/** Words as spans where they run on by one in the order given (`B02, B03, B04` → `B02-B04`). */
export function spans(words: readonly string[]): string {
  const step = (a: string, b: string) => {
    const x = numbered(a), y = numbered(b);
    return x && y && x[0] === y[0] && Math.abs(y[1] - x[1]) === 1 ? y[1] - x[1] : 0;
  };
  const out: string[] = [];
  for (let i = 0; i < words.length; ) {
    let j = i;
    while (j + 1 < words.length && step(words[j], words[j + 1]) && step(words[j], words[j + 1]) === step(words[i], words[i + 1])) j++;
    out.push(j > i + 1 ? `${words[i]}-${words[j]}` : j === i + 1 ? `${words[i]}, ${words[j]}` : words[i]);
    i = j + 1;
  }
  return out.join(', ');
}

/** Picked blocks (each its words below the shared levels, down to the block) as path lines: a piece a run of the levels
 *  above the block, its blocks in the order picked, runs of numbers made spans. */
export function pickedToText(blocks: readonly (readonly string[])[]): string {
  const byTop = new Map<string, string[]>();
  for (const w of blocks) {
    if (!w.length) continue;
    const top = w.slice(0, -1).join(' / ');
    byTop.set(top, [...(byTop.get(top) ?? []), w[w.length - 1]]);
  }
  return [...byTop.entries()].map(([top, bs]) => `${top ? `${top} / ` : ''}${spans(bs)}`).join('; ');
}

// ---- Blocks by hand ----------------------------------------------------------------------------------------------------

/** A node's words below the shared levels as one key, to look it up by. */
export const nodeKey = (words: readonly string[]) => words.map((w) => w.trim().toLowerCase()).join('\u0001');

/** The table's nodes down to its blocks, each by its words below the shared levels, and how many levels a block is down. */
export interface TableNodes {
  keys: Set<string>;
  depth: number;
}
export function nodesOf(blocks: readonly (readonly string[])[]): TableNodes {
  const keys = new Set<string>();
  for (const b of blocks) for (let n = 1; n <= b.length; n++) keys.add(nodeKey(b.slice(0, n)));
  return { keys, depth: blocks[0]?.length ?? 0 };
}

/** A node of an `add` or a `leave out` as its words below the shared levels, from its key (`4_B03 @ Pit › 4 › B03`) or its
 *  words (`4 › B03`), the shared levels left off or not. */
function nodeOf(key: string, ctx: TextCtx): string[] {
  const at = key.indexOf(' @ ');
  const words = (at < 0 ? key : key.slice(at + 3)).split('›').map((w) => w.trim());
  const top = ctx.top ?? [];
  return words.length > top.length && top.every((w, i) => same(w, words[i])) ? words.slice(top.length) : words;
}

/** A node as the engine keys it, words in full from the table's top level. */
const keyOf = (words: readonly string[], ctx: TextCtx) => `${words.join('_')} @ ${[...(ctx.top ?? []), ...words].join(' › ')}`;

/** Whether the table has a node, as far down as its blocks are known. */
const hasNode = (words: readonly string[], ctx: TextCtx) => !ctx.nodes || ctx.nodes.keys.has(nodeKey(words.slice(0, ctx.nodes.depth)));

/** The nodes on a line by hand, `+ 5 / B03-B07, B09`, a line a list of the lowest level; one the table hasn't now is
 *  written by its key. */
function nodesToText(list: string, mark: string, ctx: TextCtx): string[] {
  const out: string[] = [];
  const by = new Map<string, { above: string[]; words: string[] }>();
  for (const key of items(list)) {
    const words = nodeOf(key, ctx);
    const known = words.length <= ctx.slash.length && words.every((w, i) => !/[/;,]/.test(w) && (ctx.shown?.get(ctx.slash[i]) ?? []).some((x) => same(x, w)));
    if (!known || !hasNode(words, ctx)) {
      out.push(`  ${mark} ${key.includes('›') || key.includes('@') ? key : `› ${key}`}`);
      continue;
    }
    const above = words.slice(0, -1);
    const held = by.get(nodeKey(above)) ?? { above, words: [] };
    if (!held.words.some((w) => same(w, words[words.length - 1]))) held.words.push(words[words.length - 1]);
    by.set(nodeKey(above), held);
  }
  const lines = [...by.values()].map(({ above, words }) => {
    const level = ctx.shown?.get(ctx.slash[above.length]) ?? [];
    const sorted = [...words].sort((a, b) => level.findIndex((w) => same(w, a)) - level.findIndex((w) => same(w, b)));
    // A span only where the table's words between its ends are those by hand.
    const spanned = spans(sorted);
    const read = items(spanned).flatMap((i) => wordsIn(i, level)).filter((w) => hasNode([...above, w], ctx));
    return `  ${mark} ${[...above, read.length === sorted.length ? spanned : sorted.join(', ')].join(' / ')}`;
  });
  return [...lines, ...out];
}

/** A `+` or `-` line's nodes as the table keeps them. */
function nodesFromText(text: string, ctx: TextCtx): string[] {
  if (/[›@]/.test(text)) return items(text.replace(/^›\s*/, ''));
  const out: string[] = [];
  for (const piece of text.split(';').map((p) => p.trim()).filter(Boolean)) {
    const segs = piece.split('/').map((s) => s.trim());
    if (segs.length > ctx.slash.length) throw new Mistake(`${segs.length} levels written; the table has ${ctx.slash.length}: ${ctx.slash.join(' / ')}`);
    let nodes: string[][] = [[]];
    segs.forEach((list, i) => {
      if (!list) throw new Unfinished(`a ${ctx.slash[i].toLowerCase()}`);
      wordsCheck(list, ctx.slash[i], ctx, piece);
      const shown = ctx.shown?.get(ctx.slash[i]) ?? [];
      const words = list === '*' ? shown : items(list).flatMap((item) => (shown.length ? wordsIn(item, shown) : [item]));
      nodes = nodes.flatMap((n) => words.map((w) => [...n, w]));
    });
    const has = nodes.filter((n) => hasNode(n, ctx));
    if (!has.length) throw new Mistake(`the table has no ${piece}`);
    out.push(...has.map((n) => keyOf(n, ctx)));
  }
  return out;
}

// ---- Places ------------------------------------------------------------------------------------------------------------

/** A range as the text names it, and as the table keeps it. */
const rangeSaid = (list: string, ctx: TextCtx) => items(list).map((r) => ctx.ranges?.find((x) => x.id === r)?.name ?? r).join(', ');
function rangeKept(list: string, ctx: TextCtx): string {
  if (!items(list).length) throw new Unfinished('a named range');
  return items(list)
    .map((r) => {
      if (!ctx.ranges) return r;
      const found = ctx.ranges.find((x) => x.id === r || same(x.name, r));
      if (found) return found.id;
      if (ctx.ranges.some((x) => x.name.toLowerCase().startsWith(r.toLowerCase()))) throw new Unfinished('a named range');
      throw new Mistake(`${r} isn't a named range${ctx.ranges.length ? `: ${ctx.ranges.map((x) => x.name).join(', ')}` : ' of the table: it has none'}`);
    })
    .join(', ');
}

/** Whether a line starts as a set word, a note or a block by hand does, so its place is written with its levels named. */
const readsAsElse = (text: string) => /^[#+\-−&]/.test(text) || [...SET_WORDS, 'stay', 'claim'].includes(text.toLowerCase().split(/[\s,/]+/)[0]);

/** A place in the slash form where it can be (the levels below the shared ones, field comparisons, a named range), else
 *  with its keys, as written. `alone` where it can't sit on a line with others. */
export function placeToText(place: string, ctx: TextCtx): { text: string; alone: boolean } {
  const p = place.trim();
  if (!p) return { text: '*', alone: false };
  const keyed = { text: partsOf(p).map(({ key, list }) => (same(key, RANGE_KEY) ? `${key}: ${rangeSaid(list, ctx)}` : key ? `${key}: ${list}` : list)).join('; '), alone: true };
  const cells = splitPlace(p, ctx.levels);
  const named = Object.keys(cells.levels);
  if (named.some((l) => !ctx.slash.includes(l) || /[/;]|\swhere\s/i.test(cells.levels[l])) || (cells.range && named.length)) return keyed;
  const wheres: string[] = [];
  const seen = new Set<string>();
  for (const part of partsOf(cells.other)) {
    const clause = seen.has(part.key.toLowerCase()) ? null : clauseToText(part.key, part.list, ctx);
    if (!clause) return keyed;
    seen.add(part.key.toLowerCase());
    wheres.push(clause);
  }
  const pieces = ctx.slash.map((l) => (cells.levels[l] ?? '').trim() || '*');
  while (pieces.length > 1 && pieces[pieces.length - 1] === '*') pieces.pop();
  const head = cells.range ? `${RANGE_KEY}: ${rangeSaid(cells.range, ctx)}` : pieces.join(' / ');
  if (readsAsElse(head)) return keyed;
  return { text: head + (wheres.length ? ` where ${wheres.join(' and ')}` : ''), alone: !!cells.range };
}

/** The key a part of a place written with its keys starts with, where the table has it; null where it hasn't one. */
function keyIn(part: string, ctx: TextCtx): string | null {
  const at = part.indexOf(':');
  if (at < 0) return null;
  const key = part.slice(0, at).trim();
  return [RANGE_KEY, ...ctx.levels, ...ctx.fields, ...(ctx.wordFields ?? []), ...(ctx.groupings ?? [])].find((k) => same(k, key)) ?? null;
}

/** A place written with its keys (`range: Box cut; strip: 1`) as the table keeps it, its words and ranges checked. */
function keyedFrom(text: string, ctx: TextCtx): string[] {
  const seen = new Set<string>();
  return partsOf(text).map(({ key, list }) => {
    const known = keyIn(`${key}:`, ctx);
    if (!known) throw new Mistake(`${key || list} isn't a level, a field or range of the table`);
    if (seen.has(known.toLowerCase())) throw new Mistake(`${known} is named twice: once, with a comma between its words`);
    seen.add(known.toLowerCase());
    if (known === RANGE_KEY) return `${key}: ${rangeKept(list, ctx)}`;
    if (!list) throw new Unfinished(`a ${known.toLowerCase()}`);
    if (ctx.slash.includes(known)) wordsCheck(list, known, ctx, list);
    return `${key}: ${list}`;
  });
}

/** A piece in the slash form as the place filter words the Paths table keeps. */
export function placeFromText(piece: string, ctx: TextCtx): string {
  const m = piece.match(/^(.*?)(?:^|\s+)where(?:\s+(.*))?$/i);
  const head = (m ? m[1] : piece).trim(), where = m ? (m[2] ?? '').trim() : null;
  const parts: string[] = [];
  if (keyIn(head, ctx)) parts.push(...keyedFrom(head, ctx));
  else {
    const segs = head === '' ? [] : head.split('/').map((s) => s.trim());
    if (segs.length > ctx.slash.length) throw new Mistake(`${segs.length} levels written; the table has ${ctx.slash.length}: ${ctx.slash.join(' / ')}`);
    segs.forEach((list, i) => {
      if (!list || list === '*') return;
      wordsCheck(list, ctx.slash[i], ctx, head);
      parts.push(`${ctx.slash[i].toLowerCase()}: ${list}`);
    });
  }
  if (where === null) return parts.join('; ');
  if (!where) throw new Unfinished('pick a field');
  const more = !/\bbetween\s+\S+\s+and$/i.test(where) && /(\s+and|,)$/i.test(where);
  const seen = new Set<string>();
  for (const clause of clausesOf(more ? where.replace(/(\s+and|,)$/i, '') : where, ctx)) {
    if (!clause.trim()) continue;
    const { field, list } = clauseFrom(clause, ctx);
    if (seen.has(field)) throw new Mistake(`${field} is named twice: say it once, like ${ctx.fields.includes(field) ? `${field} between 5 and 9` : `${field} is U, L`}`);
    seen.add(field);
    parts.push(`${field}: ${list}`);
  }
  if (more) throw new Unfinished('another field');
  return parts.join('; ');
}

/** A path line's rows by their places: pieces set off by `;`, each a row, or one place written with its keys. */
function placesFrom(t: string, ctx: TextCtx): string[] {
  const pieces = t.split(';').map((p) => p.trim()).filter(Boolean);
  if (!/(^|\s)where(\s|$)/i.test(t) && pieces.every((p) => keyIn(p, ctx))) return [keyedFrom(t, ctx).join('; ')];
  if (pieces.length === 1 && t.includes(':') && !t.includes('/') && !keyIn(t, ctx)) return [keyedFrom(t, ctx).join('; ')];
  return pieces.map((p) => placeFromText(p, ctx));
}

// ---- Rows and text -----------------------------------------------------------------------------------------------------

const EMPTY: Omit<TextRow, 'line'> = { ...NONE, process: '', place: '', order: '', add: '', leave: '', advance: '', deadhead: '', note: '' };
/** A row that is only a note: one after a path's last line. */
const onlyNote = (r: TextRow) => !!r.note.trim() && CELLS.every(([k]) => k === 'note' || !r[k].trim());

/** A unit's rows as the text reads them, from its lines of the Paths table: lines numbered 1 up in their order, a cell a
 *  line's rows share given to each, a note on a row of its own put with the line under it. `at` is each text line's table
 *  rows, the line's number less one. */
export function readRows(t: { columns: readonly { name: string }[]; rows: readonly (readonly string[])[] }, lines: readonly UnitLine[]): { rows: TextRow[]; at: number[][] } {
  const col = CELLS.map(([k, name]) => [k, t.columns.findIndex((c) => same(c.name, name) || (name === 'leave out' && same(c.name, 'leave_out')))] as const);
  const rows: TextRow[] = [];
  const at: number[][] = [];
  let notes: string[] = [];
  for (const l of lines) {
    const mine = l.rows.map((row) => {
      const out: TextRow = { line: 0, ...EMPTY };
      for (const [k, i] of col) if (i >= 0) out[k] = t.rows[row]?.[i] ?? '';
      return { row, out };
    });
    notes.push(...mine.filter(({ out }) => onlyNote(out)).map(({ out }) => out.note));
    const real = mine.filter(({ out }) => !onlyNote(out));
    if (!real.length) continue;
    at.push(real.map((r) => r.row));
    real.forEach(({ out }, i) => {
      out.line = at.length;
      for (const k of Object.keys(NONE) as (keyof Sets)[]) if (!out[k].trim()) out[k] = real[0].out[k];
      if (i === 0 && notes.length) out.note = [...notes, out.note].filter(Boolean).join('\n');
      rows.push(out);
    });
    notes = [];
  }
  if (notes.length) rows.push({ line: at.length + 1, ...EMPTY, note: notes.join('\n') });
  return { rows, at };
}

/** A note's lines as the text writes them. */
const noteLines = (note: string) => (note.trim() ? note.trim().split('\n').map((l) => (l.trim() ? `# ${l.trim()}` : '')) : []);

/** A unit's rows as text, in line order: a set line where the process, advance, order, group, pick or label changes, its
 *  note, then the line. */
export function rowsToText(rows: readonly TextRow[], ctx: TextCtx): string {
  const out: string[] = [];
  let process = '';
  let advance = true;
  let order = '';
  let sets: Sets = NONE;
  const byLine = new Map<number, TextRow[]>();
  for (const r of rows) byLine.set(r.line, [...(byLine.get(r.line) ?? []), r]);
  for (const line of [...byLine.keys()].sort((a, b) => a - b)) {
    const group = byLine.get(line)!;
    const r0 = group[0];
    if (onlyNote(r0)) {
      out.push(...noteLines(r0.note));
      continue;
    }
    if (r0.deadhead.trim() && group.length === 1) {
      // A note of one line goes after it, where a walk says where it goes; a longer one above, as any line's.
      const said = noteLines(r0.note), walk = `deadhead ${walkWords(r0.deadhead)}`;
      out.push(...(said.length === 1 ? [`${walk}    ${said[0]}`] : [...said, walk]));
      continue;
    }
    if (!same(r0.process, process)) out.push(`process ${r0.process.trim()}`);
    process = r0.process;
    out.push(...noteLines(r0.note));
    const adv = !isNo(r0.advance);
    if (adv !== advance) out.push(`advance ${adv ? 'on' : 'off'}`);
    advance = adv;
    if (!same(r0.order, order)) out.push(r0.order.trim() ? `order ${r0.order.trim()}` : 'order as table');
    order = r0.order;
    out.push(...setLines(sets, r0));
    sets = r0;
    const pieces = group.map((r) => placeToText(r.place, ctx));
    const byHand = (r: TextRow) => [...nodesToText(r.add, '+', ctx), ...nodesToText(r.leave, '-', ctx)];
    // On one line where nothing between them says otherwise, else a row a line.
    if (group.length > 1 && pieces.every((p) => !p.alone) && group.slice(0, -1).every((r) => !r.add.trim() && !r.leave.trim()) && group.slice(1).every((r) => !r.note.trim())) out.push(pieces.map((p) => p.text).join('; '), ...byHand(group[group.length - 1]));
    else group.forEach((r, i) => out.push(...(i ? noteLines(r.note) : []), i ? `& ${pieces[i].text}` : pieces[i].text, ...byHand(r)));
  }
  return out.join('\n');
}

/** What a set word typed alone, or stopped after its first part, needs next. */
const SET_NEXT: Record<string, string> = {
  process: 'a process',
  advance: 'on or off',
  order: 'a sort of yours, a level or a field',
  group: 'a group of yours, or a level like strip, or several: strip / horizon',
  groups: 'by a field',
  'groups by': 'a field, then ↑ or ↓',
  pick: 'first, nearest, or lowest and a field',
  'pick lowest': 'a field',
  'pick highest': 'a field',
  label: 'a name',
  deadhead: 'how long the walk takes, like 36h or 2 days',
};

/** The text read top down into the unit's rows, and what each line of it is. */
export function textToRows(text: string, ctx: TextCtx): TextRead {
  const rows: TextRow[] = [];
  const lines: TextLine[] = [];
  let process = ctx.firstProcess;
  let advance = true;
  let order = '';
  let sets: Sets = NONE;
  let line = 0;
  let last: TextRow[] = [];
  let notes: string[] = [];
  const noted = () => {
    const said = notes.join('\n').trim();
    notes = [];
    return said;
  };
  for (const raw of text.split('\n')) {
    const t = raw.trim();
    const low = t.toLowerCase();
    const word = low.split(/\s+/)[0];
    try {
      if (SET_NEXT[low]) throw new Unfinished(SET_NEXT[low]);
      if (!t) {
        // A blank line between notes stays between them.
        if (notes.length) notes.push('');
        lines.push({ kind: 'blank' });
      } else if (t.startsWith('#')) {
        notes.push(t.replace(/^#\s*/, ''));
        lines.push({ kind: 'note' });
      } else if (word === 'process') {
        const name = t.slice(7).trim();
        const p = ctx.processes.find((x) => same(x, name));
        if (!p && ctx.processes.some((x) => x.toLowerCase().startsWith(name.toLowerCase()))) throw new Unfinished(`a process: ${ctx.processes.join(', ')}`);
        if (!p) throw new Mistake(`"${name}" isn't a process: ${ctx.processes.join(', ')}`);
        process = p;
        lines.push({ kind: 'set', says: `the lines below dig ${p}` });
      } else if (word === 'advance') {
        const v = low.slice(7).trim();
        if (v !== 'on' && v !== 'off') throw new Mistake('advance on or advance off');
        advance = v === 'on';
        lines.push({ kind: 'set', says: advance ? "passes over what isn't released yet" : 'waits for the next task in order' });
      } else if (word === 'order') {
        const v = t.slice(5).trim();
        const named = /^as (table|written)$/i.test(v) ? [] : items(v).map((w) => orderItem(w, ctx));
        order = named.join(', ');
        lines.push({ kind: 'set', says: named.length ? orderSays(named, ctx) : "in the table's order" });
      } else if (word === 'deadhead') {
        const [, saying, after] = t.slice(8).match(/^([^#]*)(?:#(.*))?$/s)!;
        const time = saying.trimEnd().match(/^\s+(\d+(?:\.\d+)?)\s*(h|hrs?|hours?|d|days?)?$/i);
        if (!time || +time[1] <= 0) throw new Mistake('deadhead and how long the walk takes, like deadhead 36h or deadhead 2 days');
        line += 1;
        last = [];
        if (after?.trim()) notes.push(after.trim());
        const said = walkWords(`${time[1]} ${time[2] ?? 'h'}`);
        rows.push({ line, ...EMPTY, deadhead: said.replace(/h$/, ' h'), note: noted() });
        lines.push({ kind: 'walk', line, says: `once everything above is dug, walks ${said} of its operating hours, then starts below` });
      } else if (SET_WORDS.includes(word) || word === 'stay' || word === 'claim') {
        const read = readSet(word, t, sets, ctx)!;
        sets = read.set;
        lines.push({ kind: 'set', says: read.says });
      } else if (/^[+\-−]/.test(t)) {
        if (!last.length) throw new Mistake(`a ${t[0]} line puts a block on or off the path line above it: there's none`);
        const said = t.slice(1).trim();
        if (!said) throw new Unfinished(`the blocks, like ${ctx.slash.slice(0, 2).map((l) => ctx.shown?.get(l)?.[0] ?? '1').join(' / ')}`);
        const keys = nodesFromText(said, ctx), r = last[last.length - 1], cell = t.startsWith('+') ? 'add' : 'leave';
        r[cell] = [...items(r[cell]), ...keys].join(', ');
        const n = keys.length;
        lines.push({ kind: 'more', line, says: `${n > 1 ? `${numberShown(n)} ` : ''}${cell === 'add' ? 'put on' : 'left off'} by hand` });
      } else if (t.startsWith('&')) {
        if (!last.length) throw new Mistake('an & line adds to the path line above it: there is none');
        const said = t.slice(1).trim();
        if (!said) throw new Unfinished('a place, worked with the line above');
        const more = placesFrom(said, ctx).map((place) => ({ ...last[0], place, add: '', leave: '', note: '' }));
        more[0].note = noted();
        rows.push(...more);
        last.push(...more);
        lines.push({ kind: 'more', line, says: 'worked with the line above' });
      } else {
        const begun = SET_WORDS.find((w) => w.startsWith(low));
        if (begun && !(ctx.shown?.get(ctx.slash[0]) ?? []).some((w) => same(w, low))) throw new Unfinished(begun);
        const places = placesFrom(t, ctx);
        line += 1;
        last = places.map((place) => ({ line, process, place, order, add: '', leave: '', advance: advance ? 'yes' : 'no', ...sets, deadhead: '', note: '' }));
        last[0].note = noted();
        rows.push(...last);
        lines.push({ kind: 'path', line });
      }
    } catch (e) {
      if (e instanceof Unfinished) lines.push({ kind: 'part', says: e.next });
      else if (e instanceof Mistake) {
        const fixed = e.fix && (e.fix.lines ?? (e.fix.swap ? [raw.replace(e.fix.swap[0], e.fix.swap[1])] : []));
        lines.push({ kind: 'err', err: e.why, fix: e.fix && fixed ? { says: e.fix.says, lines: fixed } : undefined });
      } else throw e;
    }
  }
  const after = noted();
  if (after) rows.push({ line: line + 1, ...EMPTY, note: after });
  // What's set under the last line has nothing to hold for yet, and so nowhere to be kept.
  const end = lines.map((l) => l.kind).lastIndexOf('path');
  lines.forEach((l, i) => {
    if (i > end && l.kind === 'set') l.says = `${l.says}: kept once a line is under it`;
  });
  return { rows, lines, errors: lines.filter((l) => l.kind === 'err').length, parts: lines.filter((l) => l.kind === 'part').length };
}

/** Whether two sets of rows say the same: case, spaces, blocks by hand in another order and a yes said another way aside. */
export function sameRows(a: readonly TextRow[], b: readonly TextRow[], ctx: TextCtx): boolean {
  const nodes = (list: string) => [...new Set(items(list).map((k) => nodeKey(nodeOf(k, ctx))))].sort().join('\u0002');
  const place = (p: string) => partsOf(p).map(({ key, list }) => `${key}:${same(key, RANGE_KEY) ? rangeSaid(list, ctx) : list.replace(/\s*([<>=,-])\s*/g, '$1')}`).sort().join(';');
  const key = (r: TextRow) => [r.line, r.process, place(r.place), r.order.replace(/\s*,\s*/g, ','), nodes(r.add), nodes(r.leave), isNo(r.advance) ? 'no' : 'yes', groupLine(r), r.by, r.pick.trim() || 'first', r.label, walkWords(r.deadhead), r.note].map((x) => String(x).trim().toLowerCase().replace(/[ \t]+/g, ' ')).join('|');
  // Case is the planner's own in a note and a label.
  const own = (r: TextRow) => `${r.label.trim()}|${r.note.trim()}`;
  return a.length === b.length && a.every((r, i) => key(r) === key(b[i]) && own(r) === own(b[i]));
}

/** The line of a path the text can't say, and why: rows that share a line and don't agree on what holds for the whole of
 *  it. Null where the text says it all, a mistake of the table's own (a strip it hasn't now) said on its line. */
export function cantSay(rows: readonly TextRow[], ctx: TextCtx): { line: number; why: string } | null {
  for (const r of rows) {
    const first = rows.find((x) => x.line === r.line)!;
    const differs = (['process', 'order', 'group', 'by', 'stay', 'claim', 'pick', 'label'] as const).find((k) => !same(first[k], r[k])) ?? (isNo(first.advance) !== isNo(r.advance) ? 'advance' : null);
    if (differs) return { line: r.line, why: `its rows have a different ${differs === 'by' ? 'groups by' : differs} each` };
  }
  const back = textToRows(rowsToText(rows, ctx), ctx);
  if (back.errors || back.parts || sameRows(back.rows, rows, ctx)) return null;
  const at = rows.findIndex((r, i) => !back.rows[i] || !sameRows([r], [back.rows[i]], ctx));
  return { line: rows[Math.max(0, at)].line, why: "it says something the text can't" };
}

/** The number each line of the text takes in the table, for a unit whose class has lines too: the two are dug by number,
 *  so a line unchanged keeps its own, one changed takes the number it had, and one put in goes between its neighbours.
 *  `had` is the number each line had, `taken` those of the class's: a line is never put on one, or the two would be dug as
 *  one line. */
export function numbersFor(rows: readonly TextRow[], before: readonly TextRow[], had: readonly number[], ctx: TextCtx, taken: ReadonlySet<number> = new Set()): number[] {
  const byLine = (all: readonly TextRow[]) => {
    const out: TextRow[][] = [];
    for (const r of all) if (!onlyNote(r)) (out[r.line - 1] ??= []).push({ ...r, line: 0, note: '' });
    return out;
  };
  const now = byLine(rows), was = byLine(before);
  const alike = (a: number, b: number) => sameRows(now[a], was[b], ctx);
  // The longest run of lines as they were, in order.
  const best = Array.from({ length: now.length + 1 }, () => new Array<number>(was.length + 1).fill(0));
  for (let a = now.length - 1; a >= 0; a--) for (let b = was.length - 1; b >= 0; b--) best[a][b] = alike(a, b) ? best[a + 1][b + 1] + 1 : Math.max(best[a + 1][b], best[a][b + 1]);
  const kept: [number, number][] = [];
  for (let a = 0, b = 0; a < now.length && b < was.length; ) {
    if (alike(a, b)) kept.push([a++, b++]);
    else if (best[a + 1][b] >= best[a][b + 1]) a++;
    else b++;
  }
  const out = new Array<number>(now.length);
  let [fromNow, fromWas] = [0, 0];
  for (const [a, b] of [...kept, [now.length, was.length] as [number, number]]) {
    const gap = a - fromNow, low = fromNow ? out[fromNow - 1] : null, high = b < was.length ? had[b] : null;
    const from = low ?? Math.min(0, (high ?? 1) - 1);
    for (let k = 0; k < gap; k++) {
      let n = gap === b - fromWas ? had[fromWas + k] : high === null ? Math.floor(k ? out[fromNow + k - 1] : from) + 1 : from + ((high - from) * (k + 1)) / (gap + 1);
      while (gap !== b - fromWas && taken.has(n)) n = high === null ? n + 1 : (n + from + ((high - from) * (k + 2)) / (gap + 1)) / 2;
      out[fromNow + k] = n;
    }
    if (a < now.length) out[a] = had[b];
    [fromNow, fromWas] = [a + 1, b + 1];
  }
  return out;
}

/** The text in the pieces a planner moves: a path line with the lines that add to it and the notes over it, any other
 *  line alone; each its first line and its last. */
function piecesOf(lines: readonly TextLine[]): [number, number][] {
  const out: [number, number][] = [];
  for (let i = 0; i < lines.length; ) {
    let to = i;
    while (lines[to].kind === 'note' && to + 1 < lines.length && (lines[to + 1].kind === 'note' || lines[to + 1].kind === 'path' || lines[to + 1].kind === 'walk')) to++;
    if (lines[to].kind === 'walk') {
      out.push([i, to]);
      i = to + 1;
      continue;
    }
    if (lines[to].kind !== 'path') to = i;
    else while (to + 1 < lines.length && lines[to + 1].kind === 'more') to++;
    out.push([i, to]);
    i = to + 1;
  }
  return out;
}

/** The text with the piece at a line moved up or down past the next, and the line the cursor goes to; null at an end. */
export function pieceMoved(text: string, lines: readonly TextLine[], row: number, by: -1 | 1): { from: number; to: number; put: string[]; row: number } | null {
  const pieces = piecesOf(lines), k = pieces.findIndex(([a, b]) => row >= a && row <= b), j = k + by;
  if (k < 0 || j < 0 || j >= pieces.length) return null;
  const all = text.split('\n'), [up, down] = by < 0 ? [pieces[j], pieces[k]] : [pieces[k], pieces[j]];
  const cut = ([a, b]: [number, number]) => all.slice(a, b + 1);
  return { from: up[0], to: down[1], put: [...cut(down), ...cut(up)], row: by < 0 ? row - (up[1] - up[0] + 1) : row + (down[1] - down[0] + 1) };
}

/** A path line with what adds to it (or any other line alone), to put again under itself. */
export function pieceAt(text: string, lines: readonly TextLine[], row: number): { to: number; put: string[] } {
  const [a, b] = piecesOf(lines).find(([x, y]) => row >= x && row <= y) ?? [row, row];
  const from = lines.slice(a, b + 1).findIndex((l) => l.kind === 'path');
  return { to: b, put: text.split('\n').slice(from < 0 || lines[row]?.kind === 'note' ? row : a + from, from < 0 || lines[row]?.kind === 'note' ? row + 1 : b + 1) };
}

/** A unit's rows as `schedule.set_path` takes them: cells by column, the empty ones left out, and the line's number (from
 *  `numbers` where given). A column the text knows nothing of goes with the row it was on, where that row is unchanged. */
export function linesOut(rows: readonly TextRow[], before: { rows: readonly TextRow[]; extra: readonly Record<string, string>[] }, ctx: TextCtx, numbers?: readonly number[]): Record<string, string>[] {
  const left = before.rows.map((r, i) => ({ r, extra: before.extra[i] ?? {} })).filter(({ extra }) => Object.keys(extra).length);
  return rows.map((r) => {
    const k = left.findIndex((x) => sameRows([{ ...x.r, line: 0 }], [{ ...r, line: 0 }], ctx));
    const extra = k < 0 ? {} : left.splice(k, 1)[0].extra;
    return { ...extra, line: String(numbers ? (numbers[r.line - 1] ?? Math.floor(numbers.at(-1) ?? 0) + 1) : r.line), ...Object.fromEntries(CELLS.filter(([c]) => r[c].trim()).map(([c, name]) => [name, r[c].trim()])) };
  });
}

/** The process a line of the text digs. */
export function processAt(text: string, row: number, ctx: TextCtx): string {
  const set = text.split('\n').slice(0, row).reverse().map((l) => l.trim().match(/^process\s+(.+)$/i)?.[1]).find((p) => ctx.processes.some((x) => same(x, p ?? '')));
  return ctx.processes.find((x) => same(x, set ?? '')) ?? ctx.firstProcess;
}

/** The text line a path line would go above to have its tasks before the lines that take them now: the highest path line
 *  over it with the same things set; null where there's none, or it's a line of several. */
export function higherLine(row: number, read: { rows: readonly TextRow[]; lines: readonly TextLine[] }): number | null {
  const sets = (line: number | undefined) => {
    const r = read.rows.find((x) => x.line === line);
    return r ? [r.process, r.order, r.advance, r.group, r.by, r.stay, r.claim, r.pick, r.label].join('|') : null;
  };
  const mine = sets(read.lines[row]?.line);
  if (mine === null || read.lines[row + 1]?.kind === 'more') return null;
  let to: number | null = null;
  // Not past a deadhead: above it, it would be dug before the walk.
  for (let i = row - 1; i >= 0 && read.lines[i].kind !== 'walk'; i--) if (read.lines[i].kind === 'path' && sets(read.lines[i].line) === mine) to = i;
  return to;
}

// ---- What may come next ------------------------------------------------------------------------------------------------

/** What may come next at the cursor, from the line up to it: the choices, and how many letters typed they take the place
 *  of. A `where` past its field is read apart ([`whereAt`]), as its choices need the line's tasks. */
export function choicesAt(line: string, ctx: TextCtx, asked: boolean): { from: number; items: Choice[] } {
  const low = line.trimStart().toLowerCase();
  const it = (v: string, d: string): Choice => ({ v, d });
  const none = { from: line.length, items: [] };
  const pick = (typed: string, all: Choice[], anywhere = false) => {
    const w = typed.trim().toLowerCase();
    // A name typed in full wants nothing more: Enter then goes to the next line.
    if (w && !asked && all.some((c) => c.v.trim().toLowerCase() === w)) return none;
    const kept = all.filter((c) => !w || (c.v.trim().toLowerCase() !== w && (anywhere ? c.v.toLowerCase().includes(w) : c.v.toLowerCase().startsWith(w))));
    return { from: line.length - typed.length, items: kept.slice(0, 60) };
  };
  const after = (re: RegExp) => line.match(re)?.[1] ?? null;
  const fields = (up: string, down: string) => ctx.fields.flatMap((f) => [it(`${f} ↑`, up), it(`${f} ↓`, down)]);
  const last = (typed: string, by: RegExp) => typed.split(by).pop()!.replace(/^\s+/, '');
  if (low.startsWith('#')) return none;
  let typed: string | null;
  if ((typed = after(/^\s*process\s+(.*)$/i)) !== null) return pick(typed, ctx.processes.map((p) => it(p, 'a process')));
  if ((typed = after(/^\s*advance\s+(.*)$/i)) !== null) return pick(typed, [it('on', "pass over what isn't released"), it('off', 'wait for the next in order')]);
  // One of your own can be made from the line: listed before the fields, and last under a name that's none of these.
  const orMake = (got: { from: number; items: Choice[] }, typed: string, make: 'sort' | 'group') => {
    const word = typed.trim(), full = !!word && !got.items.length && got.from === line.length;
    if (full && !asked) return got;
    const own: Choice = { v: `New ${make}…`, d: make === 'sort' ? 'what comes first, by a name of yours' : 'tasks under names of yours', make };
    const at = got.items.findIndex((c) => ctx.fields.some((f) => c.v.startsWith(f)));
    return { from: got.from, items: word || at < 0 ? [...got.items, own] : [...got.items.slice(0, at), own, ...got.items.slice(at)] };
  };
  if ((typed = after(/^\s*order\s+(.*)$/i)) !== null) {
    const word = last(typed, /,\s*/);
    return orMake(pick(word, [...(ctx.sorts ?? []).map((s) => it(s.name, `your sort: ${s.by}`)), ...(ctx.groupings ?? []).map((g) => it(g, 'its groups in their order')), ...ctx.slash.map((l) => it(l, 'walk this level first')), it('as table', "the table's order"), ...ctx.fields.flatMap((f) => [it(`${f} ↓`, 'highest first'), it(`${f} ↑`, 'lowest first')])], true), word, 'sort');
  }
  if ((typed = after(/^\s*group\s+.*,\s*(.*)$/i)) !== null) return pick(typed, [it('stay', "stay until it's mined out"), it('stay 48h', 'or leave after waiting 48 h'), it('claim', 'keep other units out')]);
  if ((typed = after(/^\s*group\s+(.*)$/i)) !== null) {
    const parts = typed.split('/'), word = last(typed, /\//), first = parts.length === 1;
    const used = parts.slice(0, -1).map((p) => p.trim());
    const left = [...(ctx.groupings ?? []).map((g) => it(g, ctx.own?.includes(g) ? 'your group' : 'a field')), ...ctx.slash.map((l) => it(l, 'a level')), ...(first ? [it('none', 'no groups')] : []), ...ctx.fields.map((f) => it(f, 'a field'))].filter((c) => !used.some((u) => same(u, c.v)));
    // A name in full: split by another, or what the unit does there.
    if (!same(word, 'none') && left.some((c) => same(c.v, word)) && (asked || /\s$/.test(word))) {
      const next = [it('/ ', 'split by another: a level, your group, a field'), it(', stay', "stay until it's mined out"), it(', stay, claim', 'and keep other units out')];
      return /\s$/.test(word) ? { from: line.length, items: next } : { from: line.length, items: next.map((c) => (c.v === '/ ' ? { ...c, v: ' / ' } : c)) };
    }
    return orMake(pick(word, left, true), word, 'group');
  }
  if ((typed = after(/^\s*groups\s+by\s+.*\s\/\s+(.*)$/i)) !== null) return pick(typed, fields('least first', 'most first'), true);
  if ((typed = after(/^\s*groups\s+by\s+(.*)$/i)) !== null) return pick(typed, [...fields('least first', 'most first'), ...ctx.fields.map((f) => it(`${f} / `, 'over another field'))], true);
  if ((typed = after(/^\s*groups\s+(.*)$/i)) !== null) return pick(typed, [it('by ', "a field's total over each group"), it('as written', 'the order written')]);
  if ((typed = after(/^\s*pick\s+(?:lowest|highest)\s+(.*)$/i)) !== null) return pick(typed, ctx.fields.map((f) => it(f, 'a field')), true);
  if ((typed = after(/^\s*pick\s+(.*)$/i)) !== null) return pick(typed, [it('first', 'the first released, in order'), it('nearest', 'the nearest to the last it dug'), it('lowest ', 'by a field'), it('highest ', 'by a field')]);
  if (/^label\s/.test(low)) return none;
  if ((typed = after(/^\s*deadhead\s+([^#]*)$/i)) !== null) return pick(typed, ['12h', '24h', '36h', '2 days'].map((v) => it(v, 'of its operating hours')));
  if ((typed = after(/^\s*[&+-]?\s*range\s*:\s*(.*)$/i)) !== null) return pick(typed, (ctx.ranges ?? []).map((r) => it(r.name, 'a named range')), true);

  // A place: the words of the level it's got to, then what may follow one.
  const mark = /^\s*[+\-−]/.test(line);
  const piece = line.slice(line.lastIndexOf(';') + 1).replace(/^\s*[&+\-−]\s*/, '');
  const seg = piece.split('/').length - 1;
  const level = ctx.slash[seg];
  if (!level) return none;
  const word = piece.split(/[/,]/).pop()!.replace(/^\s+/, '');
  const shown = ctx.shown?.get(level) ?? [];
  const next = [...(seg < ctx.slash.length - 1 ? [it('/ ', `then the ${ctx.slash[seg + 1].toLowerCase()}`)] : []), ...(mark ? [] : [it('where ', 'only the tasks with these values')])];
  const done = word.trim();
  if (done && (done === '*' || wordsIn(done, shown).length) && (asked || /\s$/.test(word))) return { from: line.length, items: /\s$/.test(word) ? next : next.map((c) => ({ ...c, v: ` ${c.v}` })) };
  const starts = !mark && seg === 0 && piece.trim() === word.trim() && !/^\s*&/.test(line) && !line.includes(';');
  const sets = [it('process ', 'what the lines below dig'), it('group ', 'finish a strip first, keep others out'), it('groups by ', 'which group first'), it('order ', 'what comes first'), it('pick ', 'which released task it takes'), it('advance ', 'pass over what waits, or wait for it'), it('label ', 'a name in the output'), it('deadhead ', 'walk to the lines below, once those above are dug'), it('# ', 'a note')];
  return pick(word, [it('*', `every ${level.toLowerCase()}`), ...shown.map((w) => it(w, level.toLowerCase())), ...(starts ? [...(ctx.ranges?.length ? [it('range: ', 'a named range')] : []), it('where ', 'only the tasks with these values'), ...sets] : [])]);
}

// ---- Sorts and groups of the planner's own -----------------------------------------------------------------------------

/** One thing a sort goes by: a field, one over another, a level or a group, and which way. */
export interface SortStep {
  by: string;
  per: string;
  down: boolean;
}
export function stepsFrom(by: string, ctx: TextCtx): SortStep[] {
  return items(by).map((w) => {
    const { name, down } = directed(w);
    const whole = [...ctx.fields, ...ctx.levels, ...(ctx.groupings ?? [])].find((f) => same(f, name));
    const [of, per] = whole ? [whole] : name.split(' / ');
    return { by: of, per: per ?? '', down };
  });
}
/** A sort's steps as the table keeps them, in the table's own words, and why not where it has no such thing. */
export function stepsTo(steps: readonly SortStep[], ctx: TextCtx): { by: string; why: string | null } {
  try {
    return { by: steps.filter((s) => s.by).map((s) => orderItem(`${s.by}${s.per ? ` / ${s.per}` : ''}${s.down ? ' ↓' : ''}`, { ...ctx, sorts: [] })).join(', '), why: null };
  } catch (e) {
    return { by: '', why: e instanceof Mistake ? e.why : String(e) };
  }
}

/** Why a sort or a grouping can't have a name, or null: a line names it, so it can't read as something else there. */
export function nameRefused(name: string, was: string | null, ctx: TextCtx): string | null {
  const n = name.trim();
  if (!n) return 'Give it a name';
  if (/[,;:]|\s\/\s/.test(n)) return 'A name has no comma, colon, semicolon or " / " in it: they mean something on a line';
  if (directed(n).name !== n || /^(as table|as written|none|up|down)$/i.test(n)) return `"${n}" already means something on a line`;
  if (!/\p{L}/u.test(n)) return 'A name needs a letter in it';
  if (was !== null && same(n, was)) return null;
  const taken = (ctx.sorts ?? []).some((s) => same(s.name, n)) ? 'a sort' : [...ctx.levels, ...ctx.fields, ...(ctx.wordFields ?? []), ...(ctx.groupings ?? [])].some((x) => same(x, n)) ? 'a level, a field or a group' : null;
  return taken && `${n} is ${taken} already`;
}

/** A group of a grouping as its editor holds it: its name, and which tasks, in the words of a line. */
export interface GroupLine {
  group: string;
  text: string;
}

/** Which tasks a group's line keeps, as the Groups table has it: a named range by its name. Else why it doesn't read. */
export function groupPlace(text: string, ctx: TextCtx): { place: string | null; why: string } {
  if (!text.trim()) return { place: null, why: '' };
  if (text.includes(';') && !text.includes(':')) return { place: null, why: 'one place a line: give the next a line of its own, with the same name' };
  try {
    const place = placeFromText(text.trim(), ctx);
    return { place: partsOf(place).map(({ key, list }) => `${key}: ${same(key, RANGE_KEY) ? rangeSaid(list, ctx) : list}`).join('; '), why: '' };
  } catch (e) {
    return { place: null, why: e instanceof Unfinished ? `next: ${e.next}` : e instanceof Mistake ? e.why : String(e) };
  }
}

/** A number short enough for a group's name, with no comma: `150k`, `1.5M`. */
export const shortNumber = (x: number) => (Math.abs(x) >= 1e6 && Number.isInteger(x / 1e4) ? `${x / 1e6}M` : Math.abs(x) >= 1e4 && Number.isInteger(x / 100) ? `${x / 1e3}k` : String(x));

/** A field cut into bands, a group each. They're read top down, so each says only where it starts (or stops). */
export function bandsOf(field: string, cuts: readonly number[], highFirst: boolean): GroupLine[] {
  const up = [...new Set(cuts)].sort((a, b) => a - b);
  if (!up.length) return [];
  const end = up[up.length - 1];
  const between = (i: number) => `${shortNumber(up[i])} to ${shortNumber(up[i + 1])}`;
  const top = { group: `${shortNumber(end)} and over`, text: `* where ${field} at least ${numberShown(end)}` };
  const low = { group: `Under ${shortNumber(up[0])}`, text: `* where ${field} under ${numberShown(up[0])}` };
  const mid = up.slice(0, -1).map((_, i) => i);
  return highFirst ? [top, ...mid.reverse().map((i) => ({ group: between(i), text: `* where ${field} at least ${numberShown(up[i])}` })), low] : [low, ...mid.map((i) => ({ group: between(i), text: `* where ${field} under ${numberShown(up[i + 1])}` })), top];
}

/** Numbers typed in a row, spaces, semicolons or commas between: `150,000 300k`; null where one isn't a number. */
export function numbersTyped(typed: string): number[] | null {
  const got = typed.split(/\s*;\s*|\s+|,(?!\d{3}(?!\d))/).filter(Boolean).map(numberFrom);
  return got.every((n) => n !== null) ? (got as number[]) : null;
}

// ---- Examples ----------------------------------------------------------------------------------------------------------

export interface Example {
  title: string;
  look: string;
  lines: string[];
}

/** Paths to start from, in the table's own words: what each does and what to look for once it's run. `cut` is a round
 *  number that splits `field` about in half. */
export function examplesFor(ctx: TextCtx, field: string | null, cut: number | null): Example[] {
  const level = ctx.slash[0], one = level.toLowerCase();
  const tops = ctx.shown?.get(level) ?? [], next = ctx.slash[1], blocks = next ? (ctx.shown?.get(next) ?? []) : [];
  const out: Example[] = [
    { title: `Dig everything, ${one} by ${one}`, look: 'Works down the table in its order.', lines: ['*'] },
    { title: `Finish each ${one} before moving on`, look: `It never starts a new ${one} with work left in the last.`, lines: [`group ${one}, stay`, '*'] },
    { title: `Finish each ${one}, and keep other units out`, look: `Give it to two units: they are never in one ${one} together.`, lines: [`group ${one}, stay, claim`, '*'] },
  ];
  const low = ctx.slash.length > 2 ? ctx.slash[ctx.slash.length - 1].toLowerCase() : null;
  if (low) out.push({ title: `Two units in one ${one}, a ${low} each`, look: `Give it to two units: the second takes the ${one}'s next ${low} once some of it is released.`, lines: [`group ${one} / ${low}, stay, claim`, '*'] });
  const own = ctx.own?.[0];
  if (own) out.push({ title: `Finish each ${own} first`, look: `Your own groups, set on the Groups page or on the pit, in their own order.`, lines: [`group ${own}, stay`, '*'] });
  if (tops.length > 2) out.push({ title: `Some ${one}s first, then the rest`, look: `${tops[0]} and ${tops[1]} are gone before it touches ${tops[2]}. Particular lines go above *.`, lines: [`${tops[0]}, ${tops[1]}`, '*'] });
  if (blocks.length > 1 && numbered(blocks[0]) && numbered(blocks[blocks.length - 1])) out.push({ title: 'Start from the far end', look: `Each ${one} runs ${blocks[blocks.length - 1]} back to ${blocks[0]}.`, lines: [`* / ${blocks[blocks.length - 1]}-${blocks[0]}`] });
  if (field) {
    if (cut !== null) out.push({ title: 'Big ones first, then the rest', look: `The count on line 1 is the tasks with ${field} over ${numberShown(cut)}.`, lines: [`* where ${field} over ${numberShown(cut)}`, '*'] });
    out.push({ title: `Highest ${field} first`, look: `The biggest task comes first, whichever ${one} it is in.`, lines: [`order ${field} ↓`, '*'] });
    out.push({ title: `The ${one} with the least ${field} first`, look: `The ${one}s are listed after the line in the order it takes them.`, lines: [`group ${one}, stay`, `groups by ${field} ↑`, '*'] });
  }
  return out;
}

// ---- Colours -----------------------------------------------------------------------------------------------------------

/** What a stretch of a line is, for its colour: a set word, what follows one, a level's words (top, block, below), a
 *  field, a note, or a mark between. */
export type TokenKind = 'word' | 'option' | 'top' | 'block' | 'leaf' | 'field' | 'note' | 'mark';
export interface Token {
  from: number;
  to: number;
  kind: TokenKind;
}

export function tokensOf(line: string): Token[] {
  const start = line.search(/\S/);
  if (start < 0) return [];
  const out: Token[] = [];
  const put = (from: number, to: number, kind: TokenKind) => void (to > from && out.push({ from, to, kind }));
  const text = line.slice(start);
  if (text.startsWith('#')) return [{ from: start, to: line.length, kind: 'note' }];
  const word = text.toLowerCase().match(/^\S+/)![0];
  if (SET_WORDS.includes(word)) {
    put(start, start + word.length, 'word');
    const note = word === 'deadhead' ? line.indexOf('#', start) : -1;
    put(start + word.length, note < 0 ? line.length : note, 'option');
    if (note >= 0) put(note, line.length, 'note');
    return out;
  }
  let at = start;
  if (/^[+\-−&]/.test(text)) {
    put(at, at + 1, 'word');
    at += 1;
  }
  const w = line.slice(at).search(/(^|\s)where(\s|$)/i);
  const headEnd = w < 0 ? line.length : at + w;
  let seg = 0;
  for (const m of line.slice(at, headEnd).matchAll(/[/;]|[^/;:]+:|[^/;]+/g)) {
    const from = at + m.index, s = m[0];
    if (s === '/' || s === ';') {
      put(from, from + 1, 'mark');
      seg = s === '/' ? seg + 1 : 0;
    } else if (s.endsWith(':')) put(from, from + s.length, 'word');
    else put(from, from + s.length, seg === 0 ? 'top' : seg === 1 ? 'block' : 'leaf');
  }
  if (w >= 0) {
    const rest = line.slice(headEnd);
    let done = 0;
    for (const m of rest.matchAll(/\b(where|over|under|between|and|at least|at most|is not|isn't|is|or|above|below|more than|less than)\b/gi)) {
      put(headEnd + done, headEnd + m.index, 'field');
      put(headEnd + m.index, headEnd + m.index + m[0].length, 'word');
      done = m.index + m[0].length;
    }
    put(headEnd + done, line.length, 'field');
  }
  return out;
}
