// The Names page (decision 0134, DP4): what one seam or bench is called in each pit, as lines of text, top down in the
// deposit's order. Under them, what each pit stacks, a column for each stretch of it that goes by its own words, joined
// where the names say they're one; a bed without a name is dashed, and a click names it. Names worked out by the same word
// or by order are suggested, never written until they're taken. On the pit each name is a colour, and what has none red.
// The Names table is what's stored; the text is read by `namesText.ts` in the path pad's own editor.
import type { EditorView } from '@codemirror/view';
import { type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { type NameStacksView, scheduleNameStacks, type ScheduleSetupView, type StackLevelView } from '@/bridge';
import { Choice, PanelButton, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import type { DepCtx } from './dependencyText';
import { numbered } from './format';
import { nameColour, orderWith, WANTS_NAME } from './nameLook';
import { cantSayNames, nameChoicesAt, nameRefused, type NameRow, namesAdded, namesOut, namesToText, nameTokens, readNameRows, sameNames, textToNames } from './namesText';
import { NameStacks, type PickedBed } from './NameStacks';
import { type PadsLeft, padSays, usePadText } from './padText';
import { type LineMark, type LineSaid, makePathEditor, markLines, type PathEditorHooks, putLines, showChoices } from './pathEditor';
import { pieceAt, pieceMoved } from './pathText';
import type { PathEdit } from './SchedulePath';

const same = (a: string | undefined, b: string | undefined) => (a ?? '').trim().toLowerCase() === (b ?? '').trim().toLowerCase();
const n = (x: number) => x.toLocaleString('en-AU');
const css = (hex: number) => `#${hex.toString(16).padStart(6, '0')}`;
const left: PadsLeft<NameRow> = new Map();

export function NamesPage({
  view,
  edit,
  ctx,
  grid,
  drawn,
  onShow,
}: {
  view: ScheduleSetupView;
  edit: PathEdit;
  ctx: DepCtx;
  /** The Names table itself, to edit in place. */
  grid: ReactNode;
  /** The solids drawn for it. */
  drawn: readonly string[];
  /** A level's names drawn on the pit, or one name of it. */
  onShow: (names: string, only: string | null) => void;
}) {
  const t = view.tables.find((x) => x.part === 'names');
  const stored = useMemo(() => readNameRows(t), [t]);
  const cant = useMemo(() => cantSayNames(stored.rows, ctx), [stored, ctx]);
  const [at, setAt] = useState({ row: 0, col: 0 });
  const [held, setHeld] = useState(false);
  const [table, setTable] = useState(false);
  const host = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView | null>(null);
  const hooks = useRef<PathEditorHooks>(null!);

  const { text, setText, read, dirty, writing, crossed, state, keep, takeTable, textNow } = usePadText({
    at: view.id,
    left,
    rows: stored.rows,
    by: ctx,
    read: (text) => textToNames(text, ctx),
    show: (rows) => namesToText(rows, ctx),
    same: sameNames,
    cannot: !!cant,
    editor,
    row: at.row,
    write: (rows) => edit.run('schedule.set_names', { schedule: view.id, names: namesOut(rows) }),
  });
  const settled = !dirty && !writing;

  // ---- What the pits stack ----

  const [stacks, setStacks] = useState<NameStacksView | null>(null);
  const [failed, setFailed] = useState('');
  useEffect(() => {
    let live = true;
    scheduleNameStacks(view.id)
      .then((s) => live && (setStacks(s), setFailed('')))
      .catch((e) => live && setFailed(String(e)));
    return () => {
      live = false;
    };
  }, [view]);
  const levels = stacks?.levels ?? [];
  const [levelAsked, setLevel] = useState('');
  // The level that wants names first, unless one is picked.
  const level: StackLevelView | null = levels.find((l) => same(l.level, levelAsked)) ?? levels.find((l) => l.unnamed > 0) ?? levels.find((l) => !l.agree) ?? levels[levels.length - 1] ?? null;
  const [bed, setBed] = useState<PickedBed | null>(null);
  useEffect(() => setBed(null), [level?.level, stacks]);

  // ---- The pad ----

  useLayoutEffect(() => {
    if (!host.current) return;
    const v = makePathEditor(host.current, textNow(), 'Names: what each seam or bench is called in each pit, as text', hooks, nameTokens);
    editor.current = v;
    return () => {
      v.destroy();
      editor.current = null;
    };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const textLines = text.split('\n'), atLine = read.lines[at.row];
  const put = (from: number, to: number, lines: readonly string[], cursor: number) => editor.current && putLines(editor.current, from, to, lines, cursor);
  const known = stacks?.names ?? [];
  hooks.current = {
    changed: setText,
    cursor: (row, col) => {
      setAt({ row, col });
      setHeld(true);
    },
    hover: () => undefined,
    make: () => undefined,
    reads: (row, all) => ['path', 'note'].includes(textToNames(all, ctx).lines[row]?.kind ?? ''),
    letGo: () => setHeld(false),
    move: (by) => {
      const v = editor.current;
      if (!v) return;
      const all = v.state.doc.toString(), m = pieceMoved(all, textToNames(all, ctx).lines, v.state.doc.lineAt(v.state.selection.main.head).number - 1, by);
      if (m) putLines(v, m.from, m.to, m.put, m.row);
    },
    copy: () => {
      const v = editor.current;
      if (!v) return;
      const all = v.state.doc.toString(), { to, put } = pieceAt(all, textToNames(all, ctx).lines, v.state.doc.lineAt(v.state.selection.main.head).number - 1);
      putLines(v, to, to, [all.split('\n')[to], ...put], to + 1);
    },
    choices: (before, _row, _all, asked) => nameChoicesAt(before, ctx, known.map((x) => x.name), asked),
  };

  const marks = useMemo<LineMark[]>(
    () =>
      read.lines.map((l) => {
        const said: LineSaid[] = [];
        let under: LineMark['under'] = l.kind === 'err' ? 'bad' : l.kind === 'part' ? 'next' : undefined;
        const name = known.find((x) => same(x.name, l.name));
        if (l.kind === 'err') said.push({ words: l.err ?? '', tone: 'bad' });
        else if (l.kind === 'part') said.push({ words: `next: ${l.says ?? ''}`, tone: 'next' });
        else if (l.line) {
          const rows = stored.at.slice(l.line - 1, l.line - 1 + (l.count ?? 1)).map((r) => r + 1);
          const why = settled ? stacks?.refused.find(([row]) => rows.includes(row)) : undefined;
          if (why) {
            under = 'bad';
            said.push({ words: why[1], tone: 'bad' });
          } else if (name) {
            said.push(name.leaves ? { words: `${n(name.leaves)} ${name.leaves === 1 ? 'leaf' : 'leaves'}`, tone: 'count' } : { words: 'nothing there', tone: 'bad' });
            said.push({ words: name.uses.length ? `used by ${name.uses.length} line${name.uses.length === 1 ? '' : 's'}` : 'not used yet', tone: 'said', title: name.uses.join('\n') || undefined });
          }
        }
        return { chip: name && l.kind === 'path' ? { words: '', colour: css(nameColour(known, name.name)) } : undefined, under, said, pale: !settled && l.kind === 'path' };
      }),
    [read, stacks, stored, settled], // eslint-disable-line react-hooks/exhaustive-deps
  );
  useLayoutEffect(() => {
    if (editor.current) markLines(editor.current, marks);
  }, [marks]);

  // ---- On the pit ----

  // The cursor's name alone, once it's been put on a line; else every name of the level, and what wants one in red.
  const only = held && atLine?.kind === 'path' ? known.find((x) => same(x.name, atLine.name)) : undefined;
  const shownLevel = only?.level ?? level?.level ?? null, onlyName = only?.name ?? null;
  useEffect(() => {
    if (settled && shownLevel) onShow(shownLevel, onlyName);
  }, [settled, shownLevel, onlyName]); // eslint-disable-line react-hooks/exhaustive-deps
  const { zoomTo } = useWorkspace();

  // ---- Names given by a click ----

  const [typed, setTyped] = useState('');
  const give = (adds: readonly { name: string; place: string }[], order: readonly string[]) => {
    const v = editor.current;
    if (!v || !adds.length) return;
    const { lines, row } = namesAdded(v.state.doc.toString(), adds, order, ctx);
    putLines(v, 0, v.state.doc.lines - 1, lines, row);
    setBed(null);
    setTyped('');
  };
  const stretch = bed && level ? level.stretches[bed.stretch] : null, word = stretch?.words[bed!.word] ?? null;
  const giveBed = (name: string) => word && stretch && level && give([{ name: name.trim(), place: word.place }], orderWith(level.order, name.trim(), stretch.words, bed!.word));
  const suggestedFor = (place: string) => level?.suggested.find((s) => s.place === place);
  const cannotName = typed.trim() ? nameRefused(typed) : null;
  const locked = !!cant || crossed || read.errors + read.parts > 0;
  const lockedTip = locked ? 'Finish the lines above first' : undefined;
  const nameLine = (name: string) => read.lines.findIndex((l) => same(l.name, name));

  const guide = !atLine || atLine.kind === 'blank' ? 'A name, a colon, then each place it is: Upper: North / U; South / VU1-VU2. Top down, in the deposit’s order.' : atLine.kind === 'err' ? (atLine.err ?? '') : atLine.kind === 'part' ? `Next: ${atLine.says}` : atLine.kind === 'note' ? 'A note, kept with the line under it.' : `${atLine.name} is one ${(known.find((x) => same(x.name, atLine.name))?.level ?? 'thing').toLowerCase()} wherever it is, so a dependency can say it for every pit.`;
  const written = read.lines.filter((l) => l.kind === 'path').length;
  return (
    <div className="flex flex-col gap-2" data-slot="names-page" data-state={state} data-names={known.length} data-line={at.row + 1} data-level={level?.level ?? ''} data-unnamed={level?.unnamed ?? ''} data-read={stacks ? 'yes' : 'no'}>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted-foreground">
        <span className="min-w-0 flex-1">One name for what each pit calls its own way. Their order, top down, is the order a missing seam or bench is passed over by.</span>
        <PanelButton onClick={() => setTable(!table)} aria-pressed={table} disabled={!t} title={t ? "The same rows in the table they're stored in" : 'No names yet'} data-slot="names-table">
          Table
        </PanelButton>
      </div>
      {cant && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-warning/50 px-2 py-1" data-slot="names-cannot">
          Row {(stored.at[cant.row] ?? cant.row) + 1} of the table can't be written as text: {cant.why}. Nothing typed here is written until it's put right in the table.
        </div>
      )}
      {crossed && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-warning/50 px-2 py-1" data-slot="names-crossed">
          <span className="min-w-0 flex-1">These names were changed somewhere else before this was written.</span>
          <PanelButton onClick={takeTable}>Show the changed ones</PanelButton>
          <PanelButton onClick={keep} title="Written over the change, one undo">
            Keep what's typed here
          </PanelButton>
        </div>
      )}
      <div className="flex min-h-9 flex-wrap items-center gap-1.5 rounded-md bg-muted/50 px-2 py-1" data-slot="names-guide">
        <span className={cn('min-w-0 flex-1', atLine?.kind === 'err' && 'font-semibold text-destructive')}>{guide}</span>
        {atLine?.fix && (
          <PanelButton onMouseDown={(e) => e.preventDefault()} onClick={() => put(at.row, at.row, atLine.fix!.lines, at.row)} title={atLine.fix.lines.join('  then  ')} data-slot="names-fix">
            {atLine.fix.says}
          </PanelButton>
        )}
        {(!atLine || ['blank', 'part'].includes(atLine.kind)) && (
          <PanelButton onMouseDown={(e) => e.preventDefault()} onClick={() => editor.current && (editor.current.focus(), showChoices(editor.current))} title="Ctrl+Space">
            Show the choices
          </PanelButton>
        )}
      </div>
      <div ref={host} className="min-h-0 min-w-0 overflow-hidden rounded-md border border-input bg-card focus-within:border-ring" data-slot="names-text" />
      <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-muted-foreground" data-slot="names-status">
        <span className={cn(['errors', 'refused'].includes(state) && 'font-semibold text-destructive', state === 'unfinished' && 'text-warning')}>{padSays(state, read, written)}</span>
        <span className="flex-1" />
        <span>Ctrl+Space choices · Alt+↑↓ move · Ctrl+/ note · Esc every name</span>
      </div>
      {table && t && grid}

      {failed && !stacks ? (
        <div className="text-destructive">{failed}</div>
      ) : !stacks ? (
        <div className="text-muted-foreground">Reading what each pit stacks…</div>
      ) : !level ? (
        <div className="text-muted-foreground">The table has no level under its blocks to name.</div>
      ) : (
        <section className="flex flex-col gap-2 rounded-md border border-border p-2" data-slot="names-stacks">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <b>What each pit stacks</b>
            {levels.length > 1 && <Choice value={level.level} options={levels.map((l) => l.level)} onChange={setLevel} label="The level whose names are shown" />}
            <span className={cn('min-w-0 flex-1', level.unnamed ? 'text-warning' : 'text-muted-foreground')} data-slot="names-wanting">
              {level.unnamed > 0 && <span className="mr-1 inline-block size-2.5 rounded-sm" style={{ background: css(WANTS_NAME) }} />}
              {level.agree
                ? `Every pit goes by the same ${level.level.toLowerCase()} names, so none is needed${known.some((x) => same(x.level, level.level)) ? ' but those you want' : ''}.`
                : level.unnamed
                  ? `${n(level.unnamed)} ${level.unnamed === 1 ? 'leaf has' : 'leaves have'} no shared name: dashed here, red on the pit.`
                  : `Every ${level.seams ? 'coal seam' : level.level.toLowerCase()} has its name.`}
            </span>
            {drawn.length > 0 && (
              <PanelButton onClick={() => zoomTo([...drawn])} title="Takes the view to what's drawn" data-slot="names-zoom">
                Zoom to {onlyName ?? 'them'}
              </PanelButton>
            )}
          </div>
          <NameStacks level={level} names={known} picked={bed} only={onlyName} onPick={(b) => (setBed(b), setTyped(''))} />
          {word && stretch && (
            <div className="flex flex-wrap items-center gap-1.5 rounded-md bg-muted/50 px-2 py-1.5" data-slot="names-bed" data-word={word.word} data-at={stretch.at}>
              <span>
                <b>{word.word}</b> <span className="text-muted-foreground">in {stretch.at}</span>
                {word.name ? ` is ${word.name}` : ' is'}
              </span>
              {word.name && word.unnamed === 0 ? (
                <PanelButton onClick={() => put(nameLine(word.name!), nameLine(word.name!), [textLines[nameLine(word.name!)]], nameLine(word.name!))} disabled={nameLine(word.name) < 0} title="To change it, change its line">
                  Go to its line
                </PanelButton>
              ) : (
                <>
                  {level.order
                    .filter((x) => known.some((k) => same(k.name, x)))
                    .map((x) => (
                      <PanelButton key={x} disabled={locked} variant={same(suggestedFor(word.place)?.name, x) ? 'default' : undefined} onClick={() => giveBed(x)} title={lockedTip ?? `${stretch.at}'s ${word.word} is ${x}`} data-slot="names-give" data-name={x}>
                        <span className="size-2.5 rounded-sm" style={{ background: css(nameColour(known, x)) }} /> {x}
                      </PanelButton>
                    ))}
                  <form className="flex items-center gap-1.5" onSubmit={(e) => (e.preventDefault(), typed.trim() && !cannotName && !locked && giveBed(typed))}>
                    <TextInput className="h-7 w-36" value={typed} onChange={setTyped} label="A new name for it" placeholder="or a new name" data-slot="names-new" />
                    <PanelButton type="submit" disabled={!typed.trim() || !!cannotName || locked} title={cannotName ?? lockedTip}>
                      Name it
                    </PanelButton>
                  </form>
                  {cannotName && <span className="text-destructive">{cannotName}</span>}
                </>
              )}
            </div>
          )}
          {level.suggested.length > 0 && (
            <div className="flex flex-col gap-1" data-slot="names-suggested" data-count={level.suggested.length}>
              <div className="flex flex-wrap items-center gap-2">
                <b>Suggested</b>
                <span className="min-w-0 flex-1 text-muted-foreground">Worked out from the words and their order. Nothing is written until you take it.</span>
                <PanelButton variant="default" disabled={locked} title={lockedTip ?? 'Written as lines above, which you can change'} onClick={() => give(level.suggested, level.order)} data-slot="names-take-all">
                  Take all {level.suggested.length}
                </PanelButton>
              </div>
              {level.suggested.map((s) => (
                <div key={`${s.name}|${s.place}`} className="flex flex-wrap items-center gap-2" data-slot="names-suggestion" data-name={s.name} data-place={s.place}>
                  <span className="min-w-0 flex-1">
                    <b>{s.name}</b>
                    {s.new && <span className="text-muted-foreground"> (new)</span>}: <span className="font-mono">{s.at}</span> <span className="text-muted-foreground">{s.by_word ? 'has the same word' : 'by its order in the stack'}</span>
                  </span>
                  <PanelButton disabled={locked} title={lockedTip} onClick={() => give([s], level.order)} data-slot="names-take">
                    Take it
                  </PanelButton>
                </div>
              ))}
            </div>
          )}
          {level.unmatched.length > 0 && (
            <div data-slot="names-unmatched">
              <b className="text-warning">Yours to name</b>
              {level.unmatched.map((u) => (
                <div key={u}>{u}</div>
              ))}
            </div>
          )}
          {level.columns
            .filter((c) => !c.used)
            .map((c) => (
              <div key={c.column} className="flex flex-wrap items-center gap-2" data-slot="names-column" data-column={c.column}>
                <span className="min-w-0 flex-1">
                  The table has a column of them, <b>{c.column}</b>: {c.names.map((x) => x.name).join(', ')}
                  {c.without > 0 && <span className="text-muted-foreground">; {numbered(c.without, 'leaf has', 'leaves have')} nothing in it</span>}
                </span>
                <PanelButton disabled={locked} title={lockedTip ?? 'A line for each name in it. A place you write yourself wins over it'} onClick={() => give(c.names, c.names.map((x) => x.name))} data-slot="names-from-column">
                  Name by it
                </PanelButton>
              </div>
            ))}
        </section>
      )}
    </div>
  );
}
