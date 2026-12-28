// The Names page as text (decision 0134, DP4): what one thing is called in each place, a line a shared name, top down in
// the deposit's order. `Upper: North / U; South / VU1-VU2`: the name, then its places, a semicolon between them, each a row
// of the Names table, which stays what is stored. A place is its levels top down as a dependency's are, and may leave out
// what's between: a word only a lower level has is of that level, and is written with its level's name where a level
// above has the word too (`North / bench 1`). Pure, so the tests run it without the app.
import { type DepCtx, endFromText, endToText, known, pieceOf } from './dependencyText.ts';
import { partsOf } from './pathLines.ts';
import { type Choice, clauseToText, Mistake, type TextLine, type Token, Unfinished } from './pathText.ts';

/** A row of the Names table: a name and one of its places, with a note, which may be alone. */
export interface NameRow {
  name: string;
  place: string;
  note: string;
}
/** A line of the page: the first of the rows it makes by its number from 1, how many, and the name it's of. */
export interface NameLine extends TextLine {
  count?: number;
  name?: string;
}
export interface NamesRead {
  rows: NameRow[];
  lines: NameLine[];
  errors: number;
  parts: number;
}

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const items = (list: string) => list.split(',').map((x) => x.trim()).filter(Boolean);
/** A place is read by the table's own words: a name isn't said by another name. */
const plainCtx = (ctx: DepCtx): DepCtx => (ctx.names.length ? { ...ctx, names: [] } : ctx);

// ---- One place ---------------------------------------------------------------------------------------------------------

/** The levels a place names, by the lowest: the level a name is of. */
export const levelOfPlace = (place: string, ctx: DepCtx): string | null => ctx.levels[Math.max(-1, ...partsOf(place).map((p) => ctx.levels.findIndex((l) => same(l, p.key))))] ?? null;

/** Each piece of a place with its level's name where its words are a lower level's than the one its stroke says. */
function levelled(head: string, ctx: DepCtx): string {
  let at = 0;
  return head
    .split('/')
    .map((raw) => {
      const piece = raw.trim(), words = items(piece).map((w) => w.replace(/^!\s*/, ''));
      if (!piece) return (at++, piece);
      const got = pieceOf(piece, at, ctx.slash, ctx);
      if (!same(got.key, ctx.slash[at] ?? '') || got.list !== piece || piece === '*') {
        at = got.next;
        return piece;
      }
      const lower = ctx.slash.slice(at), starts = (l: string, w: string) => (ctx.shown?.get(l) ?? []).some((x) => x.toLowerCase().startsWith(w.toLowerCase()));
      const of = lower.find((l) => words.every((w) => w === '*' || known(w, l, ctx))) ?? lower.find((l) => words.every((w) => w === '*' || known(w, l, ctx) || starts(l, w)));
      if (!of || of === ctx.slash[at]) {
        at = got.next;
        return piece;
      }
      at = ctx.slash.indexOf(of) + 1;
      return `${of.toLowerCase()} ${piece}`;
    })
    .join(' / ');
}

/** A place as the table keeps it: `pit: South; seam: VU1-VU2`. */
export function namePlaceFrom(text: string, given: DepCtx): string {
  const ctx = plainCtx(given), low = ctx.slash[ctx.slash.length - 1];
  const m = text.match(/^(.*?)((?:^|\s+)where(?:\s.*)?)$/i), head = (m ? m[1] : text).trim();
  if (!head && !m) throw new Unfinished(`where it is, like ${exampleOf(ctx)}`);
  const counted = head.split('/').map((p) => p.trim()).find((p) => /(^|\s)([+-]\d*|same)$/i.test(p));
  if (counted) throw new Mistake(`${counted} is a dependency's: a name is of places by their own words`);
  const place = endFromText(`${head ? levelled(head, ctx) : ''}${m ? ` ${m[2].trim()}` : ''}`.trim(), '', ctx, false);
  for (const { key, list } of partsOf(place)) {
    if (/^process$/i.test(key)) throw new Mistake('a name is of places, not of a process');
    const to = items(list).find((w) => /^to\s/i.test(w));
    if (to) throw new Mistake(`${to} is a dependency's: name each ${key} it stands for here`);
  }
  if (!levelOfPlace(place, ctx)) throw new Mistake('say which level it names', { says: `Say every ${low.toLowerCase()}`, swap: [text.trim(), `${low.toLowerCase()} * ${text.trim()}`] });
  return place;
}

/** A place as the page writes it: a level's name only where the word alone would be read as another level's. */
export function namePlaceTo(place: string, given: DepCtx): string {
  const ctx = plainCtx(given), heads: string[] = [], wheres: string[] = [];
  for (const { key, list } of partsOf(place)) {
    const clause = ctx.levels.some((l) => same(l, key)) ? null : clauseToText(key, list, ctx);
    if (clause) wheres.push(clause);
    else heads.push(`${key}: ${list}`);
  }
  const pieces = endToText(heads.join('; '), '', ctx).split(' / '), rest = wheres.length ? ` where ${wheres.join(' and ')}` : '';
  const reads = (text: string) => {
    try {
      return plainPlace(namePlaceFrom(text, ctx)) === plainPlace(place);
    } catch {
      return false;
    }
  };
  for (const [i, piece] of pieces.entries()) {
    const level = ctx.levels.find((l) => piece.toLowerCase().startsWith(`${l.toLowerCase()} `));
    const bare = level ? piece.slice(level.length).trim() : '';
    if (bare && reads([...pieces.slice(0, i), bare, ...pieces.slice(i + 1)].join(' / ') + rest)) pieces[i] = bare;
  }
  return (pieces.join(' / ') + rest).trim();
}

/** A place's words said one way: the order of its parts, case and spaces aside. */
const plainPlace = (place: string) =>
  partsOf(place)
    .map(({ key, list }) => `${key}:${items(list).join(',')}`.toLowerCase().replace(/\s+/g, ' '))
    .sort()
    .join(';');

/** A place of the table's own to show what one looks like. */
function exampleOf(ctx: DepCtx): string {
  const [top, low] = [ctx.slash[0], ctx.slash[ctx.slash.length - 1]].map((l) => ctx.shown?.get(l) ?? []);
  return ctx.slash.length > 1 && top.length && low.length ? `${top[0]} / ${low[0]}` : (low[0] ?? 'North / U');
}

/** Why a word can't be a shared name: what a dependency's line reads as its own (`shared_name_refused` in the engine). */
export function nameRefused(name: string): string | null {
  const bad = name.match(/[,/;:><*#]/)?.[0] ?? (name.includes(' - ') ? '" - "' : name.match(/^[+\-!]/)?.[0]);
  if (bad) return `a name can't have ${bad} in it: a dependency reads that as its own`;
  if (name.trim() && Number.isFinite(Number(name))) return `${name} reads as a number, so it can't be a name`;
  return null;
}

// ---- Rows and text -----------------------------------------------------------------------------------------------------

/** The rows of the Names table, and each one's row there, from 0; blank ones passed over. */
export function readNameRows(t: { columns: readonly { name: string }[]; rows: readonly (readonly string[])[] } | undefined): { rows: NameRow[]; at: number[] } {
  const rows: NameRow[] = [], at: number[] = [];
  if (!t) return { rows, at };
  const [name, where, note] = ['name', 'where', 'note'].map((c) => t.columns.findIndex((x) => same(x.name, c)));
  const cell = (r: readonly string[], k: number) => (k >= 0 ? (r[k] ?? '').trim() : '');
  t.rows.forEach((r, i) => {
    const row = { name: cell(r, name), place: cell(r, where), note: cell(r, note) };
    if (!row.name && !row.place && !row.note) return;
    rows.push(row);
    at.push(i);
  });
  return { rows, at };
}

const noteLines = (note: string) => (note.trim() ? note.trim().split('\n').map((l) => (l.trim() ? `# ${l.trim()}` : '')) : []);

/** The rows as text: a name's rows that follow one another on a line, a row's note over the line it starts. */
export function namesToText(rows: readonly NameRow[], ctx: DepCtx): string {
  const out: string[] = [];
  let name: string | null = null;
  for (const r of rows) {
    if (r.note.trim()) {
      out.push(...noteLines(r.note));
      name = null;
    }
    if (!r.name && !r.place) continue;
    const place = r.place ? namePlaceTo(r.place, ctx) : '';
    if (name !== null && r.name && same(name, r.name) && place) out[out.length - 1] += `; ${place}`;
    else out.push(`${r.name}: ${place}`.trimEnd());
    name = r.name;
  }
  return out.join('\n');
}

/** The text read top down into rows, and what each line of it is. */
export function textToNames(text: string, ctx: DepCtx): NamesRead {
  const rows: NameRow[] = [], lines: NameLine[] = [], levels = new Map<string, string>();
  let notes: string[] = [];
  const noted = () => {
    const said = notes.join('\n').trim();
    notes = [];
    return said;
  };
  for (const raw of text.split('\n')) {
    const t = raw.trim();
    if (!t) {
      if (notes.length) notes.push('');
      lines.push({ kind: 'blank' });
      continue;
    }
    if (t.startsWith('#')) {
      notes.push(t.replace(/^#\s*/, ''));
      lines.push({ kind: 'note' });
      continue;
    }
    const colon = t.indexOf(':'), name = (colon < 0 ? t : t.slice(0, colon)).trim();
    try {
      if (!name) throw new Mistake('the name goes first, then a colon, like Upper: North / U');
      const why = nameRefused(name);
      if (why) throw new Mistake(why);
      if (colon < 0) throw new Unfinished(`a colon, then where ${name} is`);
      const pieces = t.slice(colon + 1).split(';').map((p) => p.trim());
      // A semicolon just typed waits for the next place.
      if (!pieces.some(Boolean)) throw new Unfinished(`where ${name} is, like ${exampleOf(ctx)}`);
      if (!pieces[pieces.length - 1]) throw new Unfinished(`another place ${name} is`);
      const places = pieces.filter(Boolean).map((p) => namePlaceFrom(p, ctx));
      for (const [i, place] of places.entries()) {
        const level = levelOfPlace(place, ctx)!, was = levels.get(name.toLowerCase());
        if (was && was !== level) throw new Mistake(`${name} is a ${was.toLowerCase()}, and ${pieces.filter(Boolean)[i]} is a ${level.toLowerCase()}: a name is of one level`);
        levels.set(name.toLowerCase(), level);
      }
      const note = noted();
      lines.push({ kind: 'path', line: rows.length + 1, count: places.length, name });
      places.forEach((place, i) => rows.push({ name, place, note: i ? '' : note }));
    } catch (e) {
      if (e instanceof Unfinished) lines.push({ kind: 'part', says: e.next, name });
      else if (e instanceof Mistake) {
        const fix = e.fix && (e.fix.lines ?? (e.fix.swap ? [raw.replace(e.fix.swap[0], () => e.fix!.swap![1])] : null));
        lines.push({ kind: 'err', err: e.why, name, fix: fix ? { says: e.fix!.says, lines: fix } : undefined });
      } else throw e;
    }
  }
  const after = noted();
  if (after) rows.push({ name: '', place: '', note: after });
  return { rows, lines, errors: lines.filter((l) => l.kind === 'err').length, parts: lines.filter((l) => l.kind === 'part').length };
}

/** Rows said one way, a note on a row of its own the same as on the row under it. */
const flat = (rows: readonly NameRow[]) => rows.flatMap((r) => [...(r.note.trim() ? [`#${r.note.trim()}`] : []), ...(r.name || r.place ? [`${r.name.trim()}|${plainPlace(r.place)}`] : [])]);
export function sameNames(a: readonly NameRow[], b: readonly NameRow[]): boolean {
  const [x, y] = [flat(a), flat(b)];
  return x.length === y.length && x.every((r, i) => r === y[i]);
}

/** The first row the text can't say, by its place, and why; one with a mistake in it is said on its line instead. */
export function cantSayNames(rows: readonly NameRow[], ctx: DepCtx): { row: number; why: string } | null {
  for (const [i, r] of rows.entries()) {
    if (!r.name && !r.place) continue;
    const back = textToNames(`${r.name}: ${r.place ? namePlaceTo(r.place, ctx) : ''}`, ctx);
    if (back.errors || back.parts || sameNames(back.rows, [{ ...r, note: '' }])) continue;
    return { row: i, why: `its place, ${r.place}, says something the text can't` };
  }
  return null;
}

/** Rows as `schedule.set_names` takes them. */
export const namesOut = (rows: readonly NameRow[]) => rows.map((r) => ({ name: r.name, place: r.place, note: r.note }));

// ---- Names given by a click --------------------------------------------------------------------------------------------

/** The text with places given names: each at the end of its name's last line, a name the page hasn't on a line of its own,
 *  where `order` (every name top down) has it. `row` is the last line changed. */
export function namesAdded(text: string, adds: readonly { name: string; place: string }[], order: readonly string[], ctx: DepCtx): { lines: string[]; row: number } {
  const lines = text.split('\n');
  while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
  const nameOf = (l: string) => (/^\s*#/.test(l) || !l.includes(':') ? null : l.slice(0, l.indexOf(':')).trim());
  const last = (name: string) => lines.findLastIndex((l) => same(nameOf(l) ?? '', name));
  const at = (name: string) => order.findIndex((n) => same(n, name));
  let row = Math.max(0, lines.length - 1);
  for (const { name, place } of adds) {
    const said = namePlaceTo(place, ctx), k = last(name);
    if (k >= 0) {
      lines[k] = `${lines[k].trimEnd()}${/[:;]\s*$/.test(lines[k]) ? ' ' : '; '}${said}`;
      row = k;
      continue;
    }
    // Under the nearest name above it that's written, else over the first below it with the notes that go with that one.
    const above = at(name) < 0 ? -1 : order.slice(0, at(name)).reverse().map(last).find((i) => i >= 0);
    let to = above === undefined ? order.slice(at(name) + 1).map((n) => lines.findIndex((l) => same(nameOf(l) ?? '', n))).find((i) => i >= 0) : above < 0 ? undefined : above + 1;
    if (above === undefined && to !== undefined) while (to > 0 && /^\s*#/.test(lines[to - 1])) to--;
    row = to ?? lines.length;
    lines.splice(row, 0, `${name}: ${said}`);
  }
  return { lines, row };
}

// ---- What may come next ------------------------------------------------------------------------------------------------

/** What may come next at the cursor, from the line up to it: the names there are, then a place's words, top down. */
export function nameChoicesAt(line: string, ctx: DepCtx, names: readonly string[], asked: boolean): { from: number; items: Choice[] } {
  const none = { from: line.length, items: [] };
  if (/^\s*#/.test(line)) return none;
  const pick = (typed: string, all: Choice[]) => {
    const w = typed.trim().toLowerCase();
    if (w && !asked && all.some((c) => c.v.trim().toLowerCase() === w)) return none;
    return { from: line.length - typed.length, items: all.filter((c) => !w || (c.v.trim().toLowerCase() !== w && c.v.toLowerCase().startsWith(w))).slice(0, 60) };
  };
  if (!line.includes(':')) return pick(line.replace(/^\s+/, ''), names.map((n) => ({ v: `${n}: `, d: 'more places of it' })));
  const place = line.slice(line.indexOf(':') + 1).split(';').pop()!.replace(/^\s+/, '');
  const own = plainCtx(ctx), fields = ctx.wordFields ?? [];
  const where = place.match(/(?:^|\s)where\s+(.*)$/i);
  if (where) return pick(where[1], fields.map((f) => ({ v: `${f} is `, d: 'a column of the table' })));
  const pieces = place.split('/');
  let at = 0;
  for (const p of pieces.slice(0, -1)) {
    try {
      at = pieceOf(levelled([...pieces.slice(0, pieces.indexOf(p)), p].join('/'), own).split('/').pop()!.trim(), at, ctx.slash, own).next;
    } catch {
      return none;
    }
  }
  const typed = pieces[pieces.length - 1].split(',').pop()!.replace(/^\s+/, '');
  const low = ctx.slash.length - 1, seen = new Set<string>(), all: Choice[] = [];
  // The next level down, then the lowest, which most names are of.
  for (const k of [...new Set([at, low])].filter((k) => k <= low))
    for (const w of ctx.shown?.get(ctx.slash[k]) ?? []) if (!seen.has(w.toLowerCase()) && seen.add(w.toLowerCase())) all.push({ v: w, d: ctx.slash[k].toLowerCase() });
  return pick(typed, [...all, ...(fields.length && !typed.trim() ? [{ v: `${pieces.length > 1 ? '' : `${ctx.slash[low].toLowerCase()} * `}where `, d: 'by a column of the table' }] : [])]);
}

// ---- Colours -----------------------------------------------------------------------------------------------------------

/** Each stretch of a line and what it is: its name, then each place's pieces, the last the seam or bench it is. */
export function nameTokens(line: string): Token[] {
  const start = line.search(/\S/);
  if (start < 0) return [];
  if (line[start] === '#') return [{ from: start, to: line.length, kind: 'note' }];
  const colon = line.indexOf(':');
  const out: Token[] = [{ from: start, to: colon < 0 ? line.length : colon, kind: 'word' }];
  if (colon < 0) return out;
  out.push({ from: colon, to: colon + 1, kind: 'mark' });
  const put = (from: number, to: number, kind: Token['kind']) => void (line.slice(from, to).trim() && out.push({ from, to, kind }));
  let from = colon + 1;
  for (const place of line.slice(from).split(';')) {
    const where = place.search(/(^|\s)where(\s|$)/i), head = where < 0 ? place : place.slice(0, where), pieces = head.split('/');
    let p = from;
    pieces.forEach((piece, i) => {
      put(p, p + piece.length, i === pieces.length - 1 ? 'leaf' : i === 0 ? 'top' : 'block');
      p += piece.length;
      if (i < pieces.length - 1) put(p, ++p, 'mark');
    });
    if (where >= 0) {
      const w = place.slice(where).search(/\S/) + where;
      put(from + w, from + w + 5, 'word');
      put(from + w + 5, from + place.length, 'field');
    }
    from += place.length;
    put(from, ++from, 'mark');
  }
  return out;
}
