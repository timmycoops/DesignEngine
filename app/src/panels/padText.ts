// What a pad of text and the table it's stored in have in common (decision 0133; 0134, DP3): a pause in typing writes it
// once every line reads, the pad follows the table however it's changed, and a change made elsewhere under unwritten typing
// is asked about. The path pad and the dependencies pad both work by it.
import type { EditorView } from '@codemirror/view';
import { type RefObject, useEffect, useMemo, useRef, useState } from 'react';
import { followTable } from './pathEditor';

/** How long typing stops before it's written. */
const WAIT_MS = 700;

/** Text read into rows: `line` is the row a line of it makes, by its number. */
export interface PadRead<R> {
  rows: R[];
  lines: readonly { line?: number }[];
  errors: number;
  parts: number;
}
/** Each pad's text as it was last left, with the rows the table had then: what wasn't written yet, and how it was laid
 *  out. In memory only. */
export type PadsLeft<R> = Map<string, { text: string; rows: readonly R[] }>;

export function usePadText<R, T extends PadRead<R>>(o: {
  /** Which pad this is among those left. */
  at: string;
  left: PadsLeft<R>;
  /** The table's rows as they stand, the same array until they change. */
  rows: readonly R[];
  /** What the text is read by, the same object until it changes. */
  by: unknown;
  read: (text: string) => T;
  show: (rows: readonly R[]) => string;
  same: (a: readonly R[], b: readonly R[]) => boolean;
  /** Nothing is written while the text can't say a row the table has. */
  cannot: boolean;
  /** Whether text that reads as the table does is still to be shown again as the table says it. */
  outdated?: (text: string, rows: readonly R[]) => boolean;
  write: (rows: T['rows']) => Promise<boolean>;
  editor: RefObject<EditorView | null>;
  /** The line the cursor is on, from 0. */
  row: number;
}) {
  const { at, left, rows, by, editor } = o;
  const [text, setText] = useState(() => {
    const was = left.get(at);
    // What was left there, where the table still has what it was typed on, or has it now.
    if (was && (o.same(was.rows, rows) || o.same(o.read(was.text).rows, rows))) return was.text;
    return o.show(rows);
  });
  const read = useMemo(() => o.read(text), [text, by]); // eslint-disable-line react-hooks/exhaustive-deps
  const unread = read.errors + read.parts;
  const dirty = !!unread || !o.same(read.rows, rows);
  const [writing, setWriting] = useState(false);
  /** The text the table refused as it was written; not tried again until it's changed. */
  const [refusedText, setRefusedText] = useState<string | null>(null);
  /** The table changed elsewhere with typing here not written: which to keep is asked. */
  const [crossed, setCrossed] = useState(false);
  const now = useRef({ text, read, rows, unread, o });
  now.current = { text, read, rows, unread, o };

  /** The text as last taken from the table or written to it; anything else is typing. */
  const settled = useRef(dirty ? null : text);
  /** What was sent to the table and not read back yet, so the pad knows its own. */
  const sent = useRef<(readonly R[])[]>([]);
  const takeTable = () => {
    const { rows, read, o } = now.current;
    const next = o.show(rows);
    const v = editor.current;
    // The cursor stays on the line of the table it was on.
    const line = v ? read.lines[v.state.doc.lineAt(v.state.selection.main.head).number - 1]?.line : undefined;
    const row = o.read(next).lines.findIndex((l) => l.line === line);
    if (v) followTable(v, next, row >= 0 ? row : o.row);
    settled.current = next;
    setText(next);
    setCrossed(false);
  };
  const lastRows = useRef(rows);
  useEffect(() => {
    const { read, text, unread, o } = now.current;
    const moved = !o.same(lastRows.current, rows);
    // Nothing typed that the table hadn't: a blank line or another way to write the same is not typing.
    const clean = text === settled.current || (!unread && o.same(read.rows, lastRows.current));
    lastRows.current = rows;
    if (!unread && o.same(read.rows, rows)) {
      if (o.outdated?.(text, rows)) return takeTable();
      settled.current = text;
      sent.current = [];
      setCrossed(false);
      return;
    }
    const mine = sent.current.findIndex((s) => o.same(s, rows));
    if (mine >= 0) {
      sent.current = sent.current.slice(mine + 1);
      return;
    }
    if (clean) takeTable();
    else if (moved) setCrossed(true);
  }, [rows, by]); // eslint-disable-line react-hooks/exhaustive-deps

  const write = async () => {
    const { read, text, o } = now.current;
    sent.current.push(read.rows);
    setWriting(true);
    if (!(await o.write(read.rows))) {
      sent.current = sent.current.filter((s) => s !== read.rows);
      setRefusedText(text);
    }
    setWriting(false);
  };
  // A pause in typing writes it, once every line reads.
  const ready = dirty && !unread && !crossed && !o.cannot && refusedText !== text;
  useEffect(() => {
    if (!ready) return;
    const wait = window.setTimeout(() => void write(), WAIT_MS);
    return () => window.clearTimeout(wait);
  }, [text, ready]); // eslint-disable-line react-hooks/exhaustive-deps
  // Left before the pause is up: it's written then; what doesn't read yet is here when the pad is opened again.
  const writeNow = useRef(write);
  writeNow.current = write;
  const readyNow = useRef(ready);
  readyNow.current = ready;
  useEffect(
    () => () => {
      const { text, rows, read } = now.current;
      left.set(at, { text, rows });
      if (readyNow.current && !sent.current.some((s) => s === read.rows)) void writeNow.current();
    },
    [at, left],
  );

  const state = o.cannot ? 'cannot' : crossed ? 'crossed' : read.errors ? 'errors' : read.parts ? 'unfinished' : writing ? 'writing' : refusedText === text && dirty ? 'refused' : dirty ? 'typing' : 'written';
  return { text, setText, read, dirty, writing, crossed, state: state as PadState, keep: () => setCrossed(false), takeTable, textNow: () => now.current.text };
}

export type PadState = 'cannot' | 'crossed' | 'errors' | 'unfinished' | 'writing' | 'refused' | 'typing' | 'written';
const lines = (n: number) => `${n} line${n === 1 ? '' : 's'}`;
/** Where the text stands, under a pad. */
export const padSays = (state: PadState, read: { errors: number; parts: number }, written: number) =>
  ({
    cannot: 'Not written',
    crossed: 'Not written yet',
    errors: `${lines(read.errors)} to fix. Nothing is written until every line reads.`,
    unfinished: `${lines(read.parts)} to finish, then it's written.`,
    writing: 'Writing…',
    refused: 'Not written: the reason is at the top of the page.',
    typing: 'Written when you pause',
    written: written ? `Written: ${lines(written)}` : 'No lines yet',
  })[state];
