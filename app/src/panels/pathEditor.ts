// The path pad's editor (decision 0133): CodeMirror 6 with a path's own colours, each line's number and colour chip beside
// it, what the line takes said after it, a mistake underlined on its line, and the choices as it's typed. It knows nothing
// of the schedule: the pad (PathPad) reads the text and hands each line's marks in, and is told what's typed, where the
// cursor is and which line the mouse is over.
import { acceptCompletion, autocompletion, closeCompletion, type CompletionContext, type CompletionResult, completionStatus, moveCompletionSelection, selectedCompletionIndex, startCompletion } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap, insertNewline } from '@codemirror/commands';
import { Annotation, EditorState, Prec, RangeSet, RangeSetBuilder, StateEffect, StateField, type Text, Transaction } from '@codemirror/state';
import { Decoration, type DecorationSet, drawSelection, EditorView, gutter, GutterMarker, highlightActiveLine, highlightActiveLineGutter, keymap, tooltips, WidgetType } from '@codemirror/view';
import { type Choice, type Token, tokensOf } from './pathText';

/** Something said after a line: a count, a set line's effect, what comes next, or what's wrong. */
export interface LineSaid {
  words: string;
  tone: 'count' | 'said' | 'next' | 'bad';
  title?: string;
}
/** What a line shows beside and after its text. */
export interface LineMark {
  /** A path line's number and colour. */
  chip?: { words: string; colour: string };
  /** It's under a set line, which holds for it. */
  rail?: boolean;
  under?: 'bad' | 'next';
  said: LineSaid[];
  /** The line is of something not asked for now. */
  faded?: boolean;
  /** What's said is of the path as it was, while this one is written. */
  pale?: boolean;
}

/** What the pad does as the editor is used. Read when needed, so it's always the pad as it is now. */
export interface PathEditorHooks {
  changed: (text: string) => void;
  /** The cursor on another line or place in it. */
  cursor: (row: number, col: number) => void;
  hover: (row: number | null) => void;
  /** What may come next, from the line up to the cursor: the choices, and where in it what's chosen goes. */
  choices: (before: string, row: number, text: string, asked: boolean) => { from: number; items: Choice[] } | Promise<{ from: number; items: Choice[] }>;
  /** Whether a line reads as it is, so Enter goes to the next. */
  reads: (row: number, text: string) => boolean;
  /** A sort or a group of the planner's own asked for on a line, with what was typed of its name. */
  make: (kind: 'sort' | 'group', row: number, from: number, typed: string) => void;
  letGo: () => void;
  move: (by: -1 | 1) => void;
  copy: () => void;
}

/** A change made by the pad to follow the table, not typed. */
const following = Annotation.define<boolean>();
const setMarks = StateEffect.define<readonly LineMark[]>();
const setHover = StateEffect.define<number | null>();

class SaidWidget extends WidgetType {
  readonly said: readonly LineSaid[];
  readonly pale: boolean;
  constructor(said: readonly LineSaid[], pale: boolean) {
    super();
    this.said = said;
    this.pale = pale;
  }
  eq(other: SaidWidget) {
    return other.pale === this.pale && JSON.stringify(other.said) === JSON.stringify(this.said);
  }
  toDOM() {
    const box = document.createElement('span');
    box.className = `cm-path-said${this.pale ? ' cm-path-pale' : ''}`;
    box.dataset.slot = 'path-pad-said';
    for (const { words, tone, title } of this.said) {
      const chip = box.appendChild(document.createElement('span'));
      chip.className = `cm-path-${tone}`;
      chip.textContent = words;
      if (title) chip.title = title;
    }
    return box;
  }
  ignoreEvent() {
    return true;
  }
}

class NumberMarker extends GutterMarker {
  readonly n: number;
  readonly mark: LineMark | undefined;
  constructor(n: number, mark: LineMark | undefined) {
    super();
    this.n = n;
    this.mark = mark;
  }
  eq(other: NumberMarker) {
    const [a, b] = [this.mark, other.mark];
    return this.n === other.n && a?.chip?.words === b?.chip?.words && a?.chip?.colour === b?.chip?.colour && !!a?.rail === !!b?.rail && a?.under === b?.under;
  }
  toDOM() {
    const box = document.createElement('div');
    box.className = `cm-path-number${this.mark?.rail ? ' cm-path-rail' : ''}`;
    const n = box.appendChild(document.createElement('span'));
    n.textContent = String(this.n);
    const { chip, under } = this.mark ?? {};
    if (chip || under === 'bad') {
      const b = box.appendChild(document.createElement('b'));
      b.textContent = chip?.words ?? '!';
      b.style.background = chip?.colour ?? 'var(--destructive)';
    }
    return box;
  }
}

/** Each line's marks, as last handed in. */
const marksField = StateField.define<readonly LineMark[]>({
  create: () => [],
  update: (marks, tr) => tr.effects.reduce((was, e) => (e.is(setMarks) ? e.value : was), marks),
});

const tokenMarks = new Map<string, Decoration>();
const tokenMark = (kind: string) => tokenMarks.get(kind) ?? tokenMarks.set(kind, Decoration.mark({ class: `path-${kind}` })).get(kind)!;

function coloured(doc: Text, tokensOf: (line: string) => Token[]): DecorationSet {
  const b = new RangeSetBuilder<Decoration>();
  for (let n = 1; n <= doc.lines; n++) {
    const line = doc.line(n);
    for (const t of tokensOf(line.text)) b.add(line.from + t.from, line.from + t.to, tokenMark(t.kind));
  }
  return b.finish();
}
const colours = (tokensOf: (line: string) => Token[]) =>
  StateField.define<DecorationSet>({
    create: (s) => coloured(s.doc, tokensOf),
    update: (was, tr) => (tr.docChanged ? coloured(tr.state.doc, tokensOf) : was),
    provide: (f) => EditorView.decorations.from(f),
  });

const UNDER = { bad: Decoration.mark({ class: 'cm-path-wrong' }), next: Decoration.mark({ class: 'cm-path-unfinished' }) };
const FADED = Decoration.line({ class: 'cm-path-faded' });
/** What's said after each line and the lines underlined; moved along with what's typed until the pad says them again. */
const saidAfter = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(was, tr) {
    const marks = tr.effects.find((e) => e.is(setMarks))?.value as readonly LineMark[] | undefined;
    if (!marks) return was.map(tr.changes);
    const doc = tr.state.doc;
    const out = [];
    for (let n = 1; n <= Math.min(doc.lines, marks.length); n++) {
      const line = doc.line(n), m = marks[n - 1], first = line.text.search(/\S/);
      if (m.faded) out.push(FADED.range(line.from));
      if (m.under && first >= 0) out.push(UNDER[m.under].range(line.from + first, line.to));
      if (m.said.length) out.push(Decoration.widget({ widget: new SaidWidget(m.said, !!m.pale), side: 1 }).range(line.to));
    }
    return RangeSet.of(out, true);
  },
  provide: (f) => EditorView.decorations.from(f),
});

const overLine = Decoration.line({ class: 'cm-path-over' });
const hovered = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(was, tr) {
    for (const e of tr.effects) if (e.is(setHover)) return e.value === null || e.value >= tr.state.doc.lines ? Decoration.none : Decoration.set([overLine.range(tr.state.doc.line(e.value + 1).from)]);
    return tr.docChanged ? Decoration.none : was;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const look = EditorView.theme({
  '&': { fontSize: '13.5px', backgroundColor: 'transparent', color: 'var(--foreground)', maxHeight: '60vh' },
  '&.cm-focused': { outline: 'none' },
  '.cm-scroller': { fontFamily: 'var(--font-mono)', lineHeight: '22px' },
  '.cm-content': { caretColor: 'var(--foreground)', padding: '6px 0', minHeight: '11em' },
  '.cm-line': { padding: '0 10px' },
  '.cm-cursor': { borderLeftColor: 'var(--foreground)' },
  '.cm-gutters': { backgroundColor: 'color-mix(in oklch, var(--muted) 45%, transparent)', color: 'var(--muted-foreground)', borderRight: '1px solid var(--border)' },
  '.cm-activeLineGutter': { backgroundColor: 'transparent', color: 'var(--foreground)' },
  '.cm-activeLine, .cm-path-over': { backgroundColor: 'color-mix(in oklch, var(--selection) 55%, transparent)' },
  '&.cm-focused .cm-selectionBackground, .cm-selectionBackground': { backgroundColor: 'color-mix(in oklch, var(--edited) 30%, transparent) !important' },
  '.cm-path-number': { display: 'flex', alignItems: 'center', gap: '5px', height: '22px', minWidth: '54px', padding: '0 5px 0 4px', borderLeft: '3px solid transparent', fontSize: '11px' },
  '.cm-path-number > span': { width: '18px', textAlign: 'right' },
  '.cm-path-number > b': { display: 'grid', placeItems: 'center', minWidth: '18px', height: '16px', padding: '0 3px', borderRadius: '4px', color: 'white', fontFamily: 'var(--font-sans)', fontSize: '10px', lineHeight: '1' },
  '.cm-path-rail': { borderLeftColor: 'color-mix(in oklch, var(--path-word) 40%, transparent)' },
  '.cm-path-said': { paddingLeft: '16px', fontFamily: 'var(--font-sans)', fontSize: '12px', whiteSpace: 'nowrap', userSelect: 'none' },
  '.cm-path-said > span': { marginRight: '6px' },
  '.cm-path-pale': { opacity: '0.45' },
  '.cm-path-faded': { opacity: '0.35' },
  '.cm-path-count': { padding: '1px 7px', borderRadius: '9px', color: 'var(--muted-foreground)', backgroundColor: 'var(--muted)' },
  '.cm-path-said > .cm-path-bad': { padding: '1px 7px', borderRadius: '9px', color: 'var(--destructive)', backgroundColor: 'color-mix(in oklch, var(--destructive) 10%, transparent)' },
  '.cm-path-said > .cm-path-said, .cm-path-next': { padding: '0', fontStyle: 'italic', color: 'var(--muted-foreground)' },
  '.cm-path-next': { color: 'var(--warning)' },
  '.cm-path-wrong': { textDecoration: 'underline wavy var(--destructive) 1px', textUnderlineOffset: '3px' },
  '.cm-path-unfinished': { textDecoration: 'underline dotted var(--warning) 1px', textUnderlineOffset: '3px' },
  '.cm-tooltip': { backgroundColor: 'var(--popover)', color: 'var(--popover-foreground)', border: '1px solid var(--border)', borderRadius: '8px', boxShadow: '0 8px 24px rgb(0 0 0 / 16%)' },
  '.cm-tooltip.cm-tooltip-autocomplete > ul': { fontFamily: 'var(--font-mono)', fontSize: '12px', maxHeight: '17em', minWidth: '15em', padding: '3px' },
  '.cm-tooltip.cm-tooltip-autocomplete > ul > li': { display: 'flex', justifyContent: 'space-between', gap: '16px', padding: '3px 8px', borderRadius: '5px' },
  '.cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]': { backgroundColor: 'var(--selection)', color: 'var(--foreground)' },
  '.cm-completionDetail': { margin: '0', color: 'var(--muted-foreground)', fontFamily: 'var(--font-sans)', fontStyle: 'normal' },
});

/** Text put in place of whole lines (from 0), the cursor left at the end of the line `at` of the text as it then is. One
 *  Ctrl+Z puts it back, as with typing. */
export function putLines(v: EditorView, from: number, to: number, lines: readonly string[], at: number) {
  const doc = v.state.doc;
  const changes = v.state.changes({ from: doc.line(from + 1).from, to: doc.line(Math.min(to + 1, doc.lines)).to, insert: lines.join('\n') });
  const now = changes.apply(doc);
  v.dispatch({ changes, selection: { anchor: now.line(Math.min(at + 1, now.lines)).to }, scrollIntoView: true, userEvent: 'input.pad' });
  v.focus();
}

/** The choices listed for where the cursor is, as Ctrl+Space does. */
export const showChoices = (v: EditorView) => void window.setTimeout(() => startCompletion(v), 0);

/** The text as the table has it now, the cursor put on a line; no part of what Ctrl+Z puts back. */
export function followTable(v: EditorView, text: string, row: number) {
  const changes = v.state.changes({ from: 0, to: v.state.doc.length, insert: text });
  const doc = changes.apply(v.state.doc);
  v.dispatch({ changes, selection: { anchor: doc.line(Math.min(Math.max(row, 0) + 1, doc.lines)).to }, annotations: [following.of(true), Transaction.addToHistory.of(false)] });
}

/** The cursor put on a line and the line scrolled to, the keys left where they were. */
export function goToLine(v: EditorView, row: number) {
  const line = v.state.doc.line(Math.min(row + 1, v.state.doc.lines));
  v.dispatch({ selection: { anchor: line.to }, scrollIntoView: true });
}

export const markLines = (v: EditorView, marks: readonly LineMark[]) => v.dispatch({ effects: setMarks.of(marks) });

/** `tokens` colours a line; a path's own where none is given. */
export function makePathEditor(parent: HTMLElement, text: string, label: string, hooks: { current: PathEditorHooks }, tokens = tokensOf): EditorView {
  const rowOf = (s: EditorState) => s.doc.lineAt(s.selection.main.head).number - 1;
  const offered = async (c: CompletionContext): Promise<CompletionResult | null> => {
    const line = c.state.doc.lineAt(c.pos);
    const before = line.text.slice(0, c.pos - line.from);
    // A new line wants no list until something is typed or it's asked for.
    if (!before.trim() && !c.explicit) return null;
    const { from, items } = await hooks.current.choices(before, line.number - 1, c.state.doc.toString(), c.explicit);
    return items.length ? { from: line.from + from, filter: false, options: items.map(({ v, d, make }) => ({ label: v.trim() || v, detail: d, apply: make ? (v: EditorView) => (closeCompletion(v), hooks.current.make(make, line.number - 1, from, before.slice(from).trim())) : v })) } : null;
  };
  let over: number | null = null;
  const hover = (v: EditorView, row: number | null) => {
    if (row === over) return;
    over = row;
    v.dispatch({ effects: setHover.of(row) });
    hooks.current.hover(row);
  };
  const enter = (v: EditorView) => {
    const typedAll = selectedCompletionIndex(v.state) === 0 && hooks.current.reads(rowOf(v.state), v.state.doc.toString());
    if (completionStatus(v.state) === 'active' && !typedAll) return acceptCompletion(v);
    closeCompletion(v);
    return insertNewline(v);
  };
  return new EditorView({
    parent,
    state: EditorState.create({
      doc: text,
      extensions: [
        marksField,
        gutter({
          class: 'cm-path-numbers',
          lineMarker: (v, block) => {
            const n = v.state.doc.lineAt(block.from).number;
            return new NumberMarker(n, v.state.field(marksField)[n - 1]);
          },
          lineMarkerChange: (u) => u.docChanged || u.startState.field(marksField) !== u.state.field(marksField),
          initialSpacer: () => new NumberMarker(99, { chip: { words: '99', colour: 'transparent' }, said: [] }),
        }),
        highlightActiveLine(),
        highlightActiveLineGutter(),
        history(),
        drawSelection(),
        colours(tokens),
        saidAfter,
        hovered,
        tooltips({ parent: parent.ownerDocument.body, position: 'fixed' }),
        autocompletion({ override: [offered], icons: false, defaultKeymap: false, activateOnTypingDelay: 40, interactionDelay: 0, maxRenderedOptions: 60, activateOnCompletion: (c) => typeof c.apply === 'string' && /\s$/.test(c.apply) }),
        Prec.highest(
          keymap.of([
            { key: 'Enter', run: enter },
            { key: 'Tab', run: acceptCompletion },
            { key: 'ArrowDown', run: moveCompletionSelection(true) },
            { key: 'ArrowUp', run: moveCompletionSelection(false) },
            { key: 'Escape', run: (v) => closeCompletion(v) || (hooks.current.letGo(), true) },
            { key: 'Mod-Space', run: startCompletion },
            { key: 'Ctrl-Space', run: startCompletion },
            { key: 'Alt-ArrowUp', run: () => (hooks.current.move(-1), true) },
            { key: 'Alt-ArrowDown', run: () => (hooks.current.move(1), true) },
            { key: 'Mod-d', run: () => (hooks.current.copy(), true), preventDefault: true },
            {
              key: 'Mod-/',
              run: (v) => {
                const row = rowOf(v.state), line = v.state.doc.line(row + 1).text;
                putLines(v, row, row, [/^\s*#/.test(line) ? line.replace(/^(\s*)#\s?/, '$1') : `# ${line}`], row);
                return true;
              },
            },
          ]),
        ),
        keymap.of([...historyKeymap, ...defaultKeymap]),
        look,
        EditorView.contentAttributes.of({ 'aria-label': label, spellcheck: 'false' }),
        EditorView.domEventHandlers({
          mousemove: (e, v) => {
            const y = e.clientY - v.documentTop;
            hover(v, y < 0 || y > v.contentHeight ? null : v.state.doc.lineAt(v.lineBlockAtHeight(y).from).number - 1);
          },
          mouseleave: (_, v) => hover(v, null),
        }),
        EditorView.updateListener.of((u) => {
          const typed = !u.transactions.some((t) => t.annotation(following));
          if (u.docChanged) {
            over = null;
            if (typed) hooks.current.changed(u.state.doc.toString());
          }
          if (typed && (u.docChanged || u.selectionSet)) {
            const head = u.state.selection.main.head, line = u.state.doc.lineAt(head);
            hooks.current.cursor(line.number - 1, head - line.from);
          }
        }),
      ],
    }),
  });
}
