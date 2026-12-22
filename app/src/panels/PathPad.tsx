// The path pad (decision 0133): a unit's path as lines of text read top to bottom, beside the pit. After each line, what
// it takes; the cursor's line lit on the solids; a mistake said on its line. A pause in typing writes the path once every
// line reads, one undo, and runs the schedule if asked. It leads: the line under the cursor is said over the pad with what
// can be done to it in a click, and what may come next is listed as it's typed, a filter with the numbers of that line's
// own tasks. The Paths table is what's stored, a click away; the pad follows it however it's changed.
import { startCompletion } from '@codemirror/autocomplete';
import type { EditorView } from '@codemirror/view';
import { type ReactNode, type RefObject, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { type LineFieldsView, type PathLineView, type PathsView, type RangeView, scheduleLineFields, schedulePathWords, type PathWordsView, type ScheduleSetupView, type SetupTableView } from '@/bridge';
import { Check, Choice, PanelButton, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { fmt } from './format';
import { followTable, goToLine, type LineMark, type LineSaid, makePathEditor, markLines, type PathEditorHooks, putLines, showChoices } from './pathEditor';
import type { UnitLine } from './pathLines';
import { type Editing, PathOptions } from './PathOptions';
import { PathTasks } from './PathTasks';
import { CELLS, cantSay, choicesAt, cutsOf, type Example, examplesFor, higherLine, linesOut, nodesOf, numbersFor, pickedToText, pieceAt, pieceMoved, processAt, readRows, rowsToText, sameRows, type TextCtx, type TextLine, type TextRow, textToRows, tokensOf, type WhereAt, whereAt, whereChoices, whereSays } from './pathText';
import { hexOf, lineColour } from './pitPaint';
import type { PathEdit, PathUnit } from './SchedulePath';

/** How long typing stops before the path is written. */
const WAIT_MS = 700;
const same = (a: string | undefined, b: string | undefined) => !!a && !!b && a.trim().toLowerCase() === b.trim().toLowerCase();
const colIndex = (t: SetupTableView, name: string) => t.columns.findIndex((c) => same(c.name, name));
const numberSaid = (n: number) => fmt(n, n % 1 ? 1 : 0);

// ---- What the text reads by --------------------------------------------------------------------------------------------

/** The scheduled table's words, once a table as it stands: every unit of a schedule reads by the same. */
const wordsHeld = new Map<string, Promise<PathWordsView>>();
function pathWords(schedule: string, table: string): Promise<PathWordsView> {
  const held = wordsHeld.get(table);
  if (held) return held;
  const asked = schedulePathWords(schedule);
  wordsHeld.set(table, asked);
  asked.catch(() => wordsHeld.delete(table));
  while (wordsHeld.size > 4) wordsHeld.delete(wordsHeld.keys().next().value!);
  return asked;
}

/** What a unit's path is read by: the table's levels, words, fields and ranges, the schedule's processes, groups and
 *  sorts. Null until the table's words are read. */
function usePathCtx(view: ScheduleSetupView, unit: PathUnit, ranges: RangeView[] | null): TextCtx | null {
  const { summary } = useWorkspace();
  const table = view.table?.id;
  const revision = summary?.objects.find((o) => o.id === table)?.revision ?? 0;
  const [words, setWords] = useState<PathWordsView | null>(null);
  useEffect(() => {
    let live = true;
    pathWords(view.id, `${table}|${revision}`)
      .then((w) => live && setWords(w))
      .catch(() => live && setWords({ levels: view.table?.levels ?? [], words: [], blocks: [] }));
    return () => {
      live = false;
    };
  }, [view.id, table, revision]); // eslint-disable-line react-hooks/exhaustive-deps
  // The table's nodes are many on a large mine, and change only with it.
  const places = useMemo(() => {
    if (!words) return null;
    const { levels } = words;
    let top = 0;
    while (top < levels.length - 1 && (words.words[top]?.length ?? 2) <= 1) top++;
    const slash = levels.slice(top);
    const blocks = words.blocks.map((b) => b.slice(top).map((k, i) => words.words[top + i][k]));
    return { levels, slash, top: words.words.slice(0, top).map((w) => w[0] ?? ''), shown: new Map(slash.map((l, i) => [l, (words.words[top + i] ?? []).filter(Boolean)])), nodes: blocks.length ? nodesOf(blocks) : undefined };
  }, [words]);
  return useMemo(() => {
    if (!places || !ranges) return null;
    const part = (name: string) => view.tables.find((x) => x.part === name) ?? null;
    const cells = (t: SetupTableView | null, column: string) => {
      const i = t ? colIndex(t, column) : -1;
      return t && i >= 0 ? t.rows.map((r) => (r[i] ?? '').trim()) : [];
    };
    const processes = cells(part('processes'), 'process').filter(Boolean);
    const plain = (view.table?.words ?? []).filter((w) => !places.levels.some((l) => same(l, w)) && !same(w, 'name'));
    const own = [...new Set(cells(part('groups'), 'grouping').filter(Boolean))];
    const by = cells(part('sorts'), 'by');
    const sorts = cells(part('sorts'), 'sort').flatMap((name, i) => (name ? [{ name, by: by[i] ?? '' }] : []));
    // The process it has a rate for, for a path that has none written yet.
    const rated = cells(part('rates'), 'process');
    const mine = cells(part('rates'), 'unit').findIndex((u, i) => (same(u, unit.name) || same(u, unit.cls)) && processes.some((p) => same(p, rated[i])));
    const firstProcess = processes.find((p) => same(p, rated[mine])) ?? processes[0] ?? '';
    return { ...places, ranges: ranges.map((r) => ({ id: r.id, name: r.name })), processes, fields: (view.table?.numbers ?? []).map((n) => n.name), wordFields: [...plain, ...own], groupings: [...own, ...plain], own, sorts, firstProcess };
  }, [places, ranges, view, unit.name, unit.cls]);
}

/** What a line's tasks can be filtered by, asked once for each place and field while the project stays as it is. */
function useLineFields(view: ScheduleSetupView) {
  const asked = useRef(new Map<string, Promise<LineFieldsView | null>>());
  const heard = useRef(new Map<string, LineFieldsView | null>());
  const [, tell] = useState(0);
  const at = `${view.id}|${view.generation}`;
  const was = useRef(at);
  if (was.current !== at) {
    was.current = at;
    asked.current.clear();
    heard.current.clear();
  }
  const keyOf = (process: string, w: { place: string; field?: string }) => [process, w.place, w.field ?? ''].join('\u0001').toLowerCase();
  const ask = (process: string, w: { place: string; field?: string }) => {
    const key = keyOf(process, w);
    const held = asked.current.get(key);
    if (held) return held;
    const now = scheduleLineFields(view.id, process, w.place, w.field ?? null)
      // The check doesn't pass, or the place doesn't read: the choices go without their counts.
      .catch(() => null)
      .then((got) => {
        if (was.current !== at) return got;
        heard.current.set(key, got);
        tell((n) => n + 1);
        return got;
      });
    asked.current.set(key, now);
    return now;
  };
  return { ask, known: (process: string, w: { place: string; field?: string }) => heard.current.get(keyOf(process, w)) ?? null };
}

// ---- What's said after a line ------------------------------------------------------------------------------------------

/** What a path line takes, from the check's reading of its rows, and what its stays came to in the last run. */
function takenSaid(views: readonly PathLineView[], unitOf: (process: string) => string): LineSaid[] {
  const sum = (of: (v: PathLineView) => number) => views.reduce((a, v) => a + of(v), 0);
  const some = (names: string[]) => names.slice(0, 3).join(', ') + (names.length > 3 ? '…' : '');
  const tasks = sum((v) => v.tasks), above = views.some((v) => v.held_above);
  if (!tasks) return [above ? { words: 'every task here is taken by a line above', tone: 'count' } : { words: 'takes nothing', tone: 'bad' }];
  const bits = [`${fmt(tasks, 0)} task${tasks === 1 ? '' : 's'}`, `${fmt(sum((v) => v.quantity))} ${unitOf(views[0].process)}`.trim(), `${fmt(sum((v) => v.hours), 0)} h`];
  if (above) bits.push('some taken by a line above');
  const cut = views.find((v) => v.groups > 0);
  if (cut) bits.push(`${fmt(cut.groups, 0)} ${cut.group.toLowerCase()}${cut.group.includes(' / ') ? ' group' : ''}${cut.groups === 1 ? '' : 's'}: ${cut.first_groups.join(', ')}${cut.groups > cut.first_groups.length ? '…' : ''}`);
  const out: LineSaid[] = [{ words: bits.join(' · '), tone: 'count', title: 'What it takes: its tasks, their quantity and the operating hours they take' }];
  const stays = views.flatMap((v) => v.stays);
  const waited = stays.reduce((a, s) => a + s.waited, 0), broken = stays.flatMap((s) => s.broken), left = stays.flatMap((s) => s.left);
  const last = [waited >= 0.5 ? `waited ${fmt(waited, 0)} h` : '', left.length ? `left ${some(left)} unfinished` : ''].filter(Boolean).join(', ');
  if (last) out.push({ words: `last run: ${last}`, tone: 'count', title: 'Clock hours it waited in its groups when the schedule last ran' });
  if (broken.length) out.push({ words: `last run: left ${some(broken)}, nothing would have been released there`, tone: 'bad' });
  return out;
}

/** A line of a path in its colours, for one that's only read. */
export function PathWords({ line }: { line: string }) {
  const out = [];
  let at = 0;
  for (const t of tokensOf(line)) {
    if (t.from > at) out.push(line.slice(at, t.from));
    out.push(
      <span key={t.from} className={`path-${t.kind}`}>
        {line.slice(t.from, t.to)}
      </span>,
    );
    at = t.to;
  }
  return <div className="min-h-[1.4em] whitespace-pre font-mono text-xs">{[...out, line.slice(at)]}</div>;
}

// ---- The pad -----------------------------------------------------------------------------------------------------------

/** What the ribbon does with the pad while it's shown. */
export interface PathPadHandle {
  /** A new line at the end, the cursor on it and its choices shown. */
  newLine: () => void;
  /** Picked blocks, each its words from the table's top level, as a line under the cursor's. */
  putBlocks: (blocks: readonly (readonly string[])[], process: string) => void;
}

/** Each unit's text as it was last left, with the rows the table had then: what wasn't written yet, and how it was laid
 *  out. In memory only. */
const left = new Map<string, { text: string; rows: TextRow[] }>();
/** Whether each change is run, kept from unit to unit. */
let runEach = false;
/** What's beside the pad, kept from unit to unit. */
type Side = 'tasks' | 'mine' | 'off';
let sideWas: Side = 'tasks';
const SIDES: readonly Side[] = ['tasks', 'mine', 'off'];
const SIDE_WORDS: Record<Side, string> = { tasks: 'Tasks in order', mine: 'My sorts and groups', off: 'Pad only' };

type Act = { says: string; tip: string; run: () => void };

export function PathPad({
  view,
  unit,
  edit,
  table: t,
  lines,
  byClass,
  ranges,
  paths,
  why,
  picked,
  onPick,
  onHover,
  onTable,
  shownAs: choice,
  handle,
}: {
  view: ScheduleSetupView;
  unit: PathUnit;
  edit: PathEdit;
  table: SetupTableView;
  /** The unit's lines in the Paths table, a row that's only a note its own, and its class's. */
  lines: readonly UnitLine[];
  byClass: readonly UnitLine[];
  ranges: RangeView[] | null;
  paths: PathsView | null;
  why: string;
  /** The Paths table's row lit on the pit. */
  picked: number | null;
  onPick: (row: number | null) => void;
  onHover?: (row: number | null) => void;
  onTable: () => void;
  /** The choice of text or table, at the head of the pad. */
  shownAs?: ReactNode;
  handle?: RefObject<PathPadHandle | null>;
}) {
  const ctx = usePathCtx(view, unit, ranges);
  if (!ctx) return <div className="text-muted-foreground">Reading {view.table?.name ?? 'the table'}…</div>;
  return <Pad key={`${view.id}|${unit.name}`} {...{ view, unit, edit, t, lines, byClass, paths, why, picked, onPick, onHover, onTable, shownAs: choice, handle, ctx }} />;
}

function Pad({
  view,
  unit,
  edit,
  t,
  lines,
  byClass,
  paths,
  why,
  picked,
  onPick,
  onHover,
  onTable,
  shownAs: choice,
  handle,
  ctx,
}: {
  view: ScheduleSetupView;
  unit: PathUnit;
  edit: PathEdit;
  t: SetupTableView;
  lines: readonly UnitLine[];
  byClass: readonly UnitLine[];
  paths: PathsView | null;
  why: string;
  picked: number | null;
  onPick: (row: number | null) => void;
  onHover?: (row: number | null) => void;
  onTable: () => void;
  /** The choice of text or table, at the head of the pad. */
  shownAs?: ReactNode;
  handle?: RefObject<PathPadHandle | null>;
  ctx: TextCtx;
}) {
  const key = `${view.id}|${unit.name.toLowerCase()}`;
  const stored = useMemo(() => readRows(t, lines), [t, lines]);
  /** Each line's number in the table. */
  const had = useMemo(() => stored.at.map((rows) => lines.find((l) => l.rows.includes(rows[0]))?.line ?? 0), [stored, lines]);
  const cant = useMemo(() => cantSay(stored.rows, ctx), [stored, ctx]);
  const shownAs = (rows: readonly TextRow[]) => rowsToText(rows, ctx) || (ctx.firstProcess ? `process ${ctx.firstProcess}\n` : '');

  const [text, setText] = useState(() => {
    const was = left.get(key);
    // What was left there, where the table still has what it was typed on, or has it now.
    if (was && (sameRows(was.rows, stored.rows, ctx) || sameRows(textToRows(was.text, ctx).rows, stored.rows, ctx))) return was.text;
    return shownAs(stored.rows);
  });
  const read = useMemo(() => textToRows(text, ctx), [text, ctx]);
  const unread = read.errors + read.parts;
  const dirty = !!unread || !sameRows(read.rows, stored.rows, ctx);
  const [at, setAt] = useState({ row: 0, col: 0 });
  /** Whether the cursor's line is the one lit: once it's been put there, until Esc. */
  const [held, setHeld] = useState(false);
  const [over, setOver] = useState<number | null>(null);
  const [writing, setWriting] = useState(false);
  /** The text the table refused as it was written; not tried again until it's changed. */
  const [refusedText, setRefusedText] = useState<string | null>(null);
  /** The table's path changed elsewhere with typing here not written: which to keep is asked. */
  const [crossed, setCrossed] = useState(false);
  const [run, setRun] = useState(runEach);
  const fields = useLineFields(view);

  const now = useRef({ text, read, ctx, stored, dirty, unread, crossed, cant });
  now.current = { text, read, ctx, stored, dirty, unread, crossed, cant };
  const host = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView | null>(null);
  const hooks = useRef<PathEditorHooks>(null!);

  // ---- The table and the text ----

  /** The text as last taken from the table or written to it; anything else is typing. */
  const settled = useRef(dirty ? null : text);
  /** What was sent to the table and not read back yet, so the pad knows its own. */
  const sent = useRef<TextRow[][]>([]);
  const takeTable = () => {
    const { stored, read, ctx } = now.current;
    const next = shownAs(stored.rows);
    const v = editor.current;
    // The cursor stays on the path line it was on.
    const line = v ? read.lines[v.state.doc.lineAt(v.state.selection.main.head).number - 1]?.line : undefined;
    const row = textToRows(next, ctx).lines.findIndex((l) => l.line === line);
    if (v) followTable(v, next, row >= 0 ? row : at.row);
    settled.current = next;
    setText(next);
    setCrossed(false);
  };
  const lastRows = useRef(stored.rows);
  useEffect(() => {
    const { read, text, unread } = now.current;
    const moved = !sameRows(lastRows.current, stored.rows, ctx);
    // Nothing typed that the table hadn't: a blank line or another way to write the same path is not typing.
    const clean = text === settled.current || (!unread && sameRows(read.rows, lastRows.current, ctx));
    lastRows.current = stored.rows;
    if (!unread && sameRows(read.rows, stored.rows, ctx)) {
      // A range saved just now is read by its id until its name comes.
      if (/range: [0-9a-f]{32}/.test(text) && !/range: [0-9a-f]{32}/.test(shownAs(stored.rows))) return takeTable();
      settled.current = text;
      sent.current = [];
      setCrossed(false);
      return;
    }
    const mine = sent.current.findIndex((rows) => sameRows(rows, stored.rows, ctx));
    if (mine >= 0) {
      sent.current = sent.current.slice(mine + 1);
      return;
    }
    if (clean) takeTable();
    else if (moved) setCrossed(true);
  }, [stored, ctx]); // eslint-disable-line react-hooks/exhaustive-deps

  const write = async () => {
    const { read, text, stored, ctx } = now.current;
    const flat = stored.at.flat();
    const known = ['unit', 'line', 'leave_out', ...CELLS.map(([, name]) => name)];
    const extra = stored.rows.map((_, i) => Object.fromEntries(flat[i] === undefined ? [] : t.columns.flatMap((c, k) => (known.some((n) => same(n, c.name)) || c.calculated || !t.rows[flat[i]][k] ? [] : [[c.name, t.rows[flat[i]][k]]]))));
    const numbers = byClass.length ? numbersFor(read.rows, stored.rows, had, ctx, new Set(byClass.map((l) => l.line))) : undefined;
    sent.current.push(read.rows);
    setWriting(true);
    const done = await edit.run('schedule.set_path', { schedule: view.id, unit: unit.name, lines: linesOut(read.rows, { rows: stored.rows, extra }, ctx, numbers) });
    if (!done) {
      sent.current = sent.current.filter((rows) => rows !== read.rows);
      setRefusedText(text);
    } else if (runEach) await edit.run('schedule.run', { schedule: view.id });
    setWriting(false);
  };
  // A pause in typing writes the path, once every line reads.
  const ready = dirty && !unread && !crossed && !cant && refusedText !== text;
  useEffect(() => {
    if (!ready) return;
    const wait = window.setTimeout(() => void write(), WAIT_MS);
    return () => window.clearTimeout(wait);
  }, [text, ready]); // eslint-disable-line react-hooks/exhaustive-deps
  // Left before the pause is up: it's written then; what doesn't read yet is here when the unit is opened again.
  const writeNow = useRef(write);
  writeNow.current = write;
  const readyNow = useRef(ready);
  readyNow.current = ready;
  useEffect(
    () => () => {
      const { text, stored } = now.current;
      left.set(key, { text, rows: stored.rows });
      if (readyNow.current && !sent.current.some((rows) => rows === now.current.read.rows)) void writeNow.current();
    },
    [key],
  );

  // ---- The editor ----

  useLayoutEffect(() => {
    if (!host.current) return;
    const v = makePathEditor(host.current, now.current.text, `${unit.name}'s path as text`, hooks);
    editor.current = v;
    return () => {
      v.destroy();
      editor.current = null;
    };
  }, [unit.name]);

  hooks.current = {
    changed: setText,
    cursor: (row, col) => {
      setAt({ row, col });
      setHeld(true);
    },
    hover: setOver,
    make: (kind, row, from, typed) => {
      // Named on the line it was asked from, once it's saved; put over the cursor's line where that has gone.
      const before = (editor.current?.state.doc.line(row + 1).text ?? '').slice(0, from);
      setEditing({
        kind,
        was: null,
        called: typed,
        then: (name) => {
          const doc = editor.current?.state.doc;
          const line = doc && row < doc.lines ? doc.line(row + 1).text : '';
          if (before.trim() && line.startsWith(before)) put(row, row, [before + name], row);
          else useOption(`${kind === 'sort' ? 'order' : 'group'} ${name}`);
        },
      });
      showSide('mine');
    },
    reads: (row, all) => ['path', 'set', 'note', 'more'].includes(textToRows(all, ctx).lines[row]?.kind ?? ''),
    letGo: () => {
      setHeld(false);
      onPick(null);
    },
    move: (by) => {
      const v = editor.current;
      if (!v) return;
      const all = v.state.doc.toString(), m = pieceMoved(all, textToRows(all, ctx).lines, v.state.doc.lineAt(v.state.selection.main.head).number - 1, by);
      if (m) putLines(v, m.from, m.to, m.put, m.row);
    },
    copy: () => {
      const v = editor.current;
      if (!v) return;
      const all = v.state.doc.toString(), { to, put } = pieceAt(all, textToRows(all, ctx).lines, v.state.doc.lineAt(v.state.selection.main.head).number - 1);
      putLines(v, to, to, [all.split('\n')[to], ...put], to + 1);
    },
    choices: (before, row, all, asked) => {
      const w = whereAt(before, ctx);
      if (!w) return choicesAt(before, ctx, asked);
      if (w.stage === 'next') return { from: before.length, items: [{ v: 'and ', d: 'another filter: both have to be so' }] };
      return fields.ask(processAt(all, row, ctx), w).then((data) => ({ from: before.length - w.typed.length, items: whereChoices(w, data, ctx) }));
    },
  };

  // ---- What each line says ----

  const viewsOf = (l: TextLine | undefined) => {
    if (!l?.line || !paths) return undefined;
    const rows = new Set((stored.at[l.line - 1] ?? []).map((r) => r + 1));
    return paths.lines.filter((v) => rows.has(v.row) && same(v.who, unit.name));
  };
  const marks = useMemo<LineMark[]>(() => {
    const unitOf = (process: string) => paths?.processes.find((p) => same(p.process, process))?.unit ?? '';
    let rail = false;
    return read.lines.map((l) => {
      if (l.kind === 'set') rail = true;
      const said: LineSaid[] = [];
      if (l.kind === 'err') said.push({ words: l.err ?? '', tone: 'bad' });
      else if (l.kind === 'part') said.push({ words: `next: ${l.says ?? ''}`, tone: 'next' });
      else if (l.kind === 'set' || l.kind === 'more') said.push({ words: l.says ?? '', tone: 'said' });
      else if (l.kind === 'path') {
        const views = viewsOf(l);
        if (views?.length) said.push(...takenSaid(views, unitOf));
      }
      const number = l.line ? (dirty ? l.line : (had[l.line - 1] ?? l.line)) : 0;
      return {
        chip: l.kind === 'path' && l.line ? { words: numberSaid(number), colour: hexOf(lineColour(l.line - 1)) } : undefined,
        rail,
        under: l.kind === 'err' ? 'bad' : l.kind === 'part' ? 'next' : undefined,
        said,
        pale: l.kind === 'path' && (dirty || writing),
      };
    });
  }, [read, paths, stored, had, dirty, writing]); // eslint-disable-line react-hooks/exhaustive-deps
  useLayoutEffect(() => {
    if (editor.current) markLines(editor.current, marks);
  }, [marks, unit.name]);

  // The cursor's line lit on the solids, and the mouse's: the first of its rows in the Paths table. Typing leaves what's
  // lit until it's written.
  const rowOf = (row: number | null) => {
    const line = row === null ? undefined : read.lines[row]?.line;
    return line ? (stored.at[line - 1]?.[0] ?? null) : null;
  };
  const lit = useRef<number | null>(null);
  const settledNow = !dirty && !writing;
  useEffect(() => {
    if (!held || !settledNow) return;
    lit.current = rowOf(at.row);
    onPick(lit.current);
  }, [held, at.row, settledNow, stored]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (settledNow) onHover?.(rowOf(over));
  }, [over, settledNow, stored]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => onHover?.(null), []); // eslint-disable-line react-hooks/exhaustive-deps
  // A line picked elsewhere (Across units, a stroke, a new line): the cursor goes to it, once. The pick still there as the
  // cursor leaves its line is not a new one.
  const seen = useRef<number | null>(null);
  useEffect(() => {
    if (picked === seen.current || !editor.current) return;
    if (picked === null || picked === lit.current) {
      seen.current = picked;
      return;
    }
    const line = stored.at.findIndex((rows) => rows.includes(picked)) + 1;
    const row = line ? read.lines.findIndex((l) => l.line === line) : -1;
    if (row < 0) return;
    seen.current = picked;
    lit.current = stored.at[line - 1][0];
    goToLine(editor.current, row);
  }, [picked, stored, read]); // eslint-disable-line react-hooks/exhaustive-deps

  // ---- Changes made in a click ----

  const textLines = text.split('\n');
  const lineText = textLines[at.row] ?? '';
  const put = (from: number, to: number, lines: readonly string[], cursor: number, ask = false) => {
    const v = editor.current;
    if (!v) return;
    putLines(v, from, to, lines, cursor);
    if (ask) showChoices(v);
  };
  /** Lines put under the cursor's (or at the end where it isn't on one), in place of a blank one there. */
  const putUnder = (added: readonly string[], ask = false) => {
    const row = held ? pieceAt(text, read.lines, at.row).to : textLines.length - 1;
    const blank = !textLines[row]?.trim();
    put(row, row, blank ? added : [textLines[row], ...added], row + added.length - (blank ? 1 : 0), ask);
  };
  /** A set line put over the cursor's path line: in place of one of the same kind set just there, else above its notes. */
  const useOption = (line: string) => {
    const word = line.split(' ')[0].toLowerCase();
    const is = (row: number) => textLines[row]?.trim().toLowerCase().split(/\s+/)[0] === word;
    let row = at.row;
    while (row > 0 && !is(row) && ['set', 'part', 'err', 'note'].includes(read.lines[row - 1]?.kind)) row--;
    if (is(row)) {
      // What a group's line has after its name (stay, claim) stays.
      const comma = word === 'group' ? textLines[row].indexOf(',') : -1;
      return put(row, row, [line + (comma < 0 ? '' : textLines[row].slice(comma))], row);
    }
    row = at.row;
    if (!textLines[row]?.trim()) return put(row, row, [line, ''], row + 1);
    while (row > 0 && read.lines[row - 1].kind === 'note') row--;
    put(row, row, [line, textLines[row]], at.row + 1);
  };
  if (handle) {
    handle.current = {
      newLine: () => {
        const end = textLines.length - 1;
        put(end, end, textLines[end].trim() ? [textLines[end], ''] : [''], end + 1, true);
      },
      putBlocks: (blocks, process) => {
        const line = pickedToText(blocks.map((b) => b.slice(ctx.top?.length ?? 0)));
        if (!line) return;
        const row = held ? at.row : textLines.length - 1;
        const digs = processAt(text, row + 1, ctx);
        // The pit shows another process: the line digs that, and those under it what they did.
        const after = read.lines.slice(row + 1).find((l) => l.kind === 'path' || l.kind === 'set');
        putUnder(!process || same(digs, process) ? [line] : [`process ${process}`, line, ...(after ? [`process ${digs}`] : [])]);
      },
    };
  }
  useEffect(
    () => () => {
      if (handle) handle.current = null;
    },
    [handle],
  );

  // ---- The guide over the pad ----

  const [examples, setExamples] = useState<{ field: string | null; cut: number | null } | null>(null);
  const atLine = read.lines[at.row];
  const process = processAt(text, at.row, ctx);
  const one = ctx.slash[0]?.toLowerCase() ?? 'strip';
  const w: WhereAt | null = atLine && ['part', 'path', 'err'].includes(atLine.kind) ? whereAt(lineText.slice(0, at.col), ctx) : null;
  const filtering = w && w.stage !== 'next' ? w : null;
  const wantsFields = filtering ? [process, filtering.place, filtering.field ?? ''].join('|') : '';
  useEffect(() => {
    if (filtering) void fields.ask(process, filtering);
  }, [wantsFields, view.generation]); // eslint-disable-line react-hooks/exhaustive-deps
  const typing = filtering ? whereSays(filtering, fields.known(process, filtering)) : null;
  const guide = guideOf();

  function guideOf(): { says: string; acts: Act[]; bad?: boolean } {
    const filter = (more: boolean) => put(at.row, at.row, [`${lineText.trimEnd() || '*'}${more ? ' and ' : ' where '}`], at.row, true);
    // Above the line's own notes, so they stay with it.
    const top = () => {
      let row = at.row;
      while (row > 0 && read.lines[row - 1].kind === 'note') row--;
      return row;
    };
    const above = (line: string, ask = false) => {
      const row = top();
      put(row, row, [line, textLines[row]], ask ? row : at.row + 1, ask);
    };
    if (!atLine || atLine.kind === 'blank')
      return {
        says: read.rows.some((r) => r.process) ? 'A new line: where it digs next.' : 'Nothing here yet. A line says where it digs; the first line comes first.',
        acts: [
          { says: 'Everything', tip: `* is every ${one}, in the table's order`, run: () => put(at.row, at.row, ['*'], at.row) },
          { says: 'Only some, by value…', tip: 'A line filtered by a field: pick the field, then a number', run: () => filter(false) },
        ],
      };
    if (atLine.kind === 'err') {
      const { fix } = atLine;
      return { says: atLine.err ?? '', bad: true, acts: fix ? [{ says: fix.says, tip: fix.lines.join('  then  '), run: () => put(at.row, at.row, fix.lines, at.row + fix.lines.length - 1) }] : [] };
    }
    if (atLine.kind === 'part') return { says: typing ?? `Next: ${atLine.says}`, acts: [{ says: 'Show the choices', tip: 'Ctrl+Space', run: () => (editor.current?.focus(), editor.current && startCompletion(editor.current)) }] };
    if (atLine.kind !== 'path') return { says: atLine.says ? `${atLine.says[0].toUpperCase()}${atLine.says.slice(1)}.` : 'A note, kept with the line under it. Nothing is read from it.', acts: [] };
    const views = viewsOf(atLine);
    const taken = !dirty && !!views?.length && views.every((v) => !v.tasks) && views.some((v) => v.held_above);
    const higher = taken ? higherLine(at.row, read) : null;
    const acts: Act[] = [];
    const row0 = read.rows.find((r) => r.line === atLine.line);
    if (higher !== null) acts.push({ says: `Move it above line ${higher + 1}`, tip: 'Lines are read top down: the first line to name a task has it', run: () => put(higher, at.row, [lineText, ...textLines.slice(higher, at.row)], higher) });
    if (!lineText.includes(';')) acts.push(/(^|\s)where\s/i.test(lineText) ? { says: 'And another filter…', tip: 'Both have to be so', run: () => filter(true) } : { says: 'Filter by a value…', tip: 'Keep only the tasks over, under or between: pick a field, then a number', run: () => filter(false) });
    const group = read.lines.slice(0, at.row).map((l, i) => l.kind === 'set' && /^\s*group\s/i.test(textLines[i])).lastIndexOf(true);
    if (!row0?.stay) acts.push({ says: `Finish each ${one} first`, tip: `Stays in a ${one} until it's mined out (group ${one}, stay)`, run: () => above(`group ${one}, stay`) });
    else if (!/^y/i.test(row0.claim) && group >= 0) acts.push({ says: 'Keep other units out', tip: `No other unit digs in the ${row0.group.toLowerCase()} it is in (claim)`, run: () => put(group, at.row, [`${textLines[group].trimEnd()}, claim`, ...textLines.slice(group + 1, at.row + 1)], at.row) });
    // Held to a strip: its horizons apart, so two units can work the one strip.
    const low = ctx.slash.length > 2 ? ctx.slash[ctx.slash.length - 1] : null;
    if (low && row0?.stay && group >= 0 && same(row0.group, ctx.slash[0])) acts.push({ says: `Split by ${low.toLowerCase()} too`, tip: `group ${one} / ${low.toLowerCase()}: two units can work one ${one}, a ${low.toLowerCase()} each`, run: () => put(group, at.row, [textLines[group].replace(/^(\s*group\s+[^,]*?)\s*(,|$)/i, `$1 / ${low.toLowerCase()}$2`), ...textLines.slice(group + 1, at.row + 1)], at.row) });
    if (!row0?.stay) acts.push({ says: 'Group by…', tip: 'A level, a group of your own or a field, or several: strip / horizon', run: () => above('group ', true) });
    if (!row0?.order) acts.push({ says: 'Order by…', tip: 'A sort of your own, a level or a field, highest or lowest first', run: () => above('order ', true) });
    return { says: taken ? 'The lines above take every task here, so this one digs nothing.' : typing && filtering?.stage === 'number' ? typing : 'This line:', acts, bad: taken };
  }

  const showExamples = () => {
    if (examples) return setExamples(null);
    const procs = view.tables.find((x) => x.part === 'processes');
    const row = procs?.rows.find((r) => same(r[colIndex(procs, 'process')], process));
    const field = (procs && ctx.fields.find((f) => same(f, row?.[colIndex(procs, 'field')]))) ?? null;
    setExamples({ field, cut: null });
    if (field)
      void fields.ask(process, { place: '', field }).then((v) => {
        const cuts = cutsOf(v?.values ?? []);
        setExamples((was) => was && { field, cut: cuts[Math.floor(cuts.length / 2)] ?? null });
      });
  };
  const useExample = (e: Example) => {
    put(0, textLines.length - 1, [`process ${process}`, ...e.lines], e.lines.length);
    setExamples(null);
  };

  // ---- Beside the pad ----

  const [side, setSide] = useState<Side>(sideWas);
  const [editing, setEditing] = useState<Editing | null>(null);
  const showSide = (next: Side) => {
    sideWas = next;
    setSide(next);
  };
  // The path line the cursor is on, or the next one down from a set line or a note, or the last above.
  const near = (() => {
    const lines = read.lines;
    const down = lines.findIndex((l, i) => i >= at.row && !!l.line);
    return (down >= 0 ? lines[down] : lines.slice(0, at.row).reverse().find((l) => l.line))?.line ?? null;
  })();
  // Its row in the table, while the table has as many lines as the text: typing on one keeps its place.
  const nearRow = near !== null && stored.at.length === new Set(read.lines.flatMap((l) => (l.line ? [l.line] : []))).size ? (stored.at[near - 1]?.[0] ?? null) : null;
  const nearSets = near === null ? undefined : read.rows.find((r) => r.line === near);

  // ---- The page ----

  const state = cant ? 'cannot' : crossed ? 'crossed' : read.errors ? 'errors' : read.parts ? 'unfinished' : writing ? 'writing' : refusedText === text && dirty ? 'refused' : dirty ? 'typing' : 'written';
  const classText = useMemo(() => (byClass.length ? rowsToText(readRows(t, byClass).rows, ctx) : ''), [t, byClass, ctx]);
  const pathLines = read.lines.filter((l) => l.kind === 'path').length;
  return (
    <div className="flex flex-col gap-2" data-slot="path-pad" data-state={state} data-errors={read.errors} data-lines={pathLines} data-line={at.row + 1}>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted-foreground">
        {choice}
        <span className="min-w-0 flex-1">
          Read top to bottom. A line says where: <code className="font-mono text-foreground">{ctx.slash.join(' / ')}</code>
          {ctx.top?.length ? `, in ${ctx.top.join(', ')}` : ''}. The first line to name a task has it.
        </span>
        <span data-slot="path-pad-side-pick" data-side={side}>
          <Choice value={side} options={SIDES} labels={SIDE_WORDS} onChange={showSide} label="What's beside the text" />
        </span>
        <PanelButton onClick={showExamples} aria-pressed={!!examples} title="Paths to start from, in this table's own words" data-slot="path-pad-examples">
          Examples
        </PanelButton>
        <Check
          checked={run}
          onChange={(on) => {
            runEach = on;
            setRun(on);
          }}
          label="Run after each change"
          title="Runs the schedule again after each pause in typing that writes the path"
        >
          <span>Run after each change</span>
        </Check>
      </div>
      {examples && (
        <section className="flex flex-col gap-1.5 rounded-md border border-border p-2" data-slot="path-pad-example-list">
          <span className="text-muted-foreground">One click puts it in place of {unit.name}'s path. Ctrl+Z puts yours back.</span>
          <div className="grid gap-1.5" style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(260px, 1fr))' }}>
            {examplesFor(ctx, examples.field, examples.cut).map((e) => (
              <button key={e.title} type="button" className="flex flex-col gap-1 rounded-md border border-border p-2 text-left hover:bg-muted/60" onClick={() => useExample(e)} data-slot="path-pad-example">
                <b>{e.title}</b>
                <span>
                  {e.lines.map((l, i) => (
                    <PathWords key={i} line={l} />
                  ))}
                </span>
                <span className="text-muted-foreground">{e.look}</span>
              </button>
            ))}
          </div>
        </section>
      )}
      {cant && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-warning/50 px-2 py-1" data-slot="path-pad-cannot">
          <span className="min-w-0 flex-1">
            Line {numberSaid(had[cant.line - 1] ?? cant.line)} can't be written as text: {cant.why}. Nothing typed here is written until it's put right in the table.
          </span>
          <PanelButton onClick={onTable}>Open the table</PanelButton>
        </div>
      )}
      {crossed && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-warning/50 px-2 py-1" data-slot="path-pad-crossed">
          <span className="min-w-0 flex-1">{unit.name}'s path was changed somewhere else before this was written.</span>
          <PanelButton onClick={takeTable} title="What was typed here goes; the pad shows the path as it is now" data-slot="path-pad-take">
            Show the changed path
          </PanelButton>
          <PanelButton onClick={() => setCrossed(false)} title="Written over the change, one undo" data-slot="path-pad-keep">
            Keep what's typed here
          </PanelButton>
        </div>
      )}
      <div className="flex min-h-9 flex-wrap items-center gap-1.5 rounded-md bg-muted/50 px-2 py-1" data-slot="path-pad-guide">
        <span className="text-muted-foreground">Line {at.row + 1}</span>
        <span className={cn(guide.bad && 'font-semibold text-destructive')} data-slot="path-pad-says">
          {guide.says}
        </span>
        {guide.acts.map((a) => (
          <PanelButton key={a.says} title={a.tip} onMouseDown={(e) => e.preventDefault()} onClick={a.run} data-slot="path-pad-act">
            {a.says}
          </PanelButton>
        ))}
      </div>
      <div className="@container">
        <div className={cn('grid gap-2', side !== 'off' && 'min-h-80 @3xl:grid-cols-[minmax(0,1fr)_minmax(380px,44%)]')}>
          <div ref={host} className="min-h-0 min-w-0 overflow-hidden rounded-md border border-input bg-card focus-within:border-ring" data-slot="path-pad-text" />
          {side !== 'off' && (
            // As tall as the text beside it, scrolled inside; under it where the page is narrow.
            <div className="relative min-h-80" data-slot="path-pad-side" data-side={side}>
              <div className="absolute inset-0 flex flex-col">
                {side === 'tasks' ? (
                  <PathTasks view={view} unit={unit.name} row={nearRow === null ? null : nearRow + 1} line={near} piece={(nearSets?.group || ctx.slash[0] || '').toLowerCase()} stale={dirty || writing} onRun={() => void edit.run('schedule.run', { schedule: view.id })} />
                ) : (
                  <PathOptions view={view} unit={unit.name} ctx={ctx} edit={edit} process={nearSets?.process || process} row={nearRow === null ? null : nearRow + 1} editing={editing} onEditing={setEditing} onUse={useOption} />
                )}
              </div>
            </div>
          )}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-muted-foreground" data-slot="path-pad-status">
        <span className={cn(['errors', 'refused'].includes(state) && 'font-semibold text-destructive', state === 'unfinished' && 'text-warning')}>
          {
            {
              cannot: 'Not written',
              crossed: 'Not written yet',
              errors: `${read.errors} line${read.errors === 1 ? '' : 's'} to fix. Nothing is written until every line reads.`,
              unfinished: `${read.parts} line${read.parts === 1 ? '' : 's'} to finish, then it's written.`,
              writing: 'Writing…',
              refused: 'Not written: the reason is at the top of the page.',
              typing: 'Written when you pause',
              written: pathLines ? `Written: ${pathLines} line${pathLines === 1 ? '' : 's'}` : 'No lines yet',
            }[state]
          }
        </span>
        <span className="flex-1" />
        <span>Ctrl+Space choices · Alt+↑↓ move · Ctrl+D copy · Ctrl+/ note · Esc let go</span>
      </div>
      {!paths && why && pathLines > 0 && <div className="text-muted-foreground">What each line takes waits for the check: {why}</div>}
      {classText && (
        <section className="rounded-md border border-dashed border-border px-2 py-1.5" data-slot="path-pad-class">
          <span className="text-muted-foreground">
            {unit.name} digs its class {unit.cls}'s lines too, by their numbers among its own ({byClass.map((l) => numberSaid(l.line)).join(', ')}). They're changed <TextButton onClick={onTable}>in the table</TextButton>.
          </span>
          {classText.split('\n').map((l, i) => (
            <PathWords key={i} line={l} />
          ))}
        </section>
      )}
    </div>
  );
}
