// The dependencies pad (decision 0134, DP3): what must be finished before what, as lines of text beside the pit. A page for
// each set, with the pits that use it, and Between pits for the lines every pit goes by, which is where what ties pits
// together is written. After each line, the links it makes and how many are needed; the cursor's line drawn on the pit; a
// loop said by its lines. Two places picked on the pit are written as a line. The Dependencies table is what's stored, a
// click away; the text is read and coloured by `dependencyText.ts` in the path pad's own editor.
import { startCompletion } from '@codemirror/autocomplete';
import type { EditorView } from '@codemirror/view';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import { type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { type RuleLinksView, scheduleLoop, schedulePlaces, type ScheduleSetupView, type SetupTableView } from '@/bridge';
import { Card, Check, PanelButton, Select, TextButton, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { setCasesLook } from '@/workspace/casesSheet';
import { useWorkspace } from '@/workspace/context';
import { focusPart } from '@/workspace/scheduleSide';
import { type DepCtx, depChoicesAt, depExamples, type DepRow, depsOut, depsToText, depTokens, DEP_CELLS, cantSayDeps, groupAt, pickedLine, pickedPlace, pickedRamp, pitsNamed, readDepRows, sameDeps, textToDeps } from './dependencyText';
import { type PadsLeft, padSays, usePadText } from './padText';
import { type LineMark, type LineSaid, makePathEditor, markLines, type PathEditorHooks, putLines, showChoices } from './pathEditor';
import { usePathCtx } from './PathPad';
import { NamesPage } from './NamesPage';
import { readNameRows } from './namesText';
import { partsOf } from './pathLines';
import { pieceAt, pieceMoved } from './pathText';
import { lineGaps } from './releaseSteps';
import type { PathEdit } from './SchedulePath';
import { RibbonButton, RibbonGroup, RibbonRow } from './TableRibbon';

/** On the pit: what's finished first, what waits for it, and a loop. */
export const RULE_COLOURS = { first: 0xf08c00, waits: 0x2563eb, loop: 0xdc2626, stays: 0x7a4a12 };
/** A ramp steeper than this (per cent) is marked: what a loaded truck is usually given. */
const STEEP = 10;
const css = (hex: number) => `#${hex.toString(16).padStart(6, '0')}`;

const same = (a: string | undefined, b: string | undefined) => (a ?? '').trim().toLowerCase() === (b ?? '').trim().toLowerCase();
const n = (x: number) => x.toLocaleString('en-AU');
const items = (list: string) => list.split(',').map((x) => x.trim()).filter(Boolean);
const cells = (t: SetupTableView | undefined, name: string) => {
  const k = t?.columns.findIndex((c) => same(c.name, name)) ?? -1;
  return t && k >= 0 ? t.rows.map((r) => (r[k] ?? '').trim()) : [];
};
/** The three rules a scenario has with no dependencies table. */
const USUAL: readonly DepRow[] = ['process order', 'down the stack', 'along the strip'].map((rule) => ({ ...(Object.fromEntries(DEP_CELLS.map((c) => [c, ''])) as unknown as DepRow), rule }));

const left: PadsLeft<DepRow> = new Map();
/** The page each scenario was left on. */
const pageWas = new Map<string, string>();
/** The Names page (DP4) among the sets': no set's name has a slash. */
const NAMES = '/names';

interface SetOf {
  name: string;
  pits: string;
}

/** What the lines are read by: a path's words, with the shared names and each process's order. */
function useDepCtx(view: ScheduleSetupView): DepCtx | null {
  const ctx = usePathCtx(view, null, NO_RANGES);
  return useMemo(() => {
    if (!ctx) return null;
    const [names, processes] = ['names', 'processes'].map((p) => view.tables.find((t) => t.part === p));
    const where = cells(names, 'where'), order = cells(processes, 'order');
    // A name is of the lowest level its places name.
    const levelOf = (w: string) => ctx.levels[Math.max(-1, ...partsOf(w).map((p) => ctx.levels.findIndex((l) => same(l, p.key))))];
    const shared = new Map<string, { name: string; level: string }>();
    cells(names, 'name').forEach((name, i) => {
      const level = levelOf(where[i] ?? '');
      if (name && level && !shared.has(name.toLowerCase())) shared.set(name.toLowerCase(), { name, level });
    });
    return { ...ctx, names: [...shared.values()], orders: cells(processes, 'process').map((name, i) => ({ name, order: Number(order[i]) || i + 1 })) };
  }, [ctx, view]);
}
const NO_RANGES: never[] = [];

/** The level a set's pits are of: the one above the strip. */
const pitLevelOf = (ctx: DepCtx) => ctx.slash[(ctx.nodes?.depth ?? Math.min(ctx.slash.length, 3)) - 3] ?? null;

/** Why the lines aren't linked: the rows of the table in it, and what's said. */
interface Problem {
  rows: number[];
  said: string;
  loop: boolean;
}

export function DependencyLines(props: {
  view: ScheduleSetupView;
  edit: PathEdit;
  ribbonSlot: HTMLElement | null;
  /** The row of the table drawn on the pit, from 1, or the loop. */
  asked: number | null;
  looping: boolean;
  onShow: (row: number | null) => void;
  /** The solids drawn for it. */
  drawn: readonly string[];
  onLoop: () => void;
  onTable: () => void;
  /** A level's shared names drawn on the pit, or one of them, and the table they're stored in (DP4). */
  onNames: (names: string, only: string | null) => void;
  namesGrid: ReactNode;
}) {
  const ctx = useDepCtx(props.view);
  if (!props.view.table) return <div className="text-muted-foreground">No table to schedule yet: pick one on Scenario.</div>;
  if (!ctx) return <div className="text-muted-foreground">Reading {props.view.table.name}…</div>;
  return <Lines {...props} ctx={ctx} />;
}

function Lines({ view, edit, ribbonSlot, asked, looping, drawn, onShow, onLoop, onTable, onNames, namesGrid, ctx }: Parameters<typeof DependencyLines>[0] & { ctx: DepCtx }) {
  const t = view.tables.find((x) => x.part === 'dependencies');
  const setsT = view.tables.find((x) => x.part === 'sets');
  const sets = useMemo<SetOf[]>(() => {
    const pits = cells(setsT, 'pits');
    return cells(setsT, 'set').flatMap((name, i) => (name ? [{ name, pits: pits[i] ?? '' }] : []));
  }, [setsT]);
  const [page, setPage] = useState(() => pageWas.get(view.id) ?? '');
  const set = sets.find((s) => same(s.name, page)) ?? null;
  const onNamesPage = page === NAMES;
  const names = useMemo(() => new Set(readNameRows(view.tables.find((x) => x.part === 'names')).rows.flatMap((r) => (r.name ? [r.name.toLowerCase()] : []))).size, [view]);
  const show = (name: string) => {
    pageWas.set(view.id, name);
    setPage(name);
    onShow(null);
  };
  const shared = sets.length ? 'Between pits' : 'Every pit';
  const pageWords = (name: string) => name || shared;
  const pageOf = (name: string) => (t ? readDepRows(t, name) : name ? { rows: [], at: [] } : { rows: [...USUAL], at: [] });
  const stored = useMemo(() => pageOf(set?.name ?? ''), [t, set?.name]); // eslint-disable-line react-hooks/exhaustive-deps
  const count = (name: string) => pageOf(name).rows.filter((r) => r.rule.trim()).length;

  // ---- What stops the lines being linked ----

  const refusal = view.check.find((l) => l.part === 'dependencies' && !l.ok && l.refuses);
  const looped = !!refusal?.said.startsWith('dependencies make a loop');
  const [loopRows, setLoopRows] = useState<number[]>([]);
  useEffect(() => {
    if (!looped) return setLoopRows([]);
    let live = true;
    scheduleLoop(view.id)
      .then((l) => live && setLoopRows(l?.rows ?? []))
      .catch(() => live && setLoopRows([]));
    return () => {
      live = false;
    };
  }, [looped, view]);
  const problem = useMemo<Problem | null>(() => {
    if (!refusal) return null;
    if (looped) return { rows: loopRows, said: refusal.said, loop: true };
    const row = refusal.said.match(/^dependencies row (\d+)[:,]?\s*(?:\([^)]*\))?:?\s*(.*)$/s);
    return { rows: row ? [Number(row[1])] : [], said: row ? row[2] : refusal.said, loop: false };
  }, [refusal, looped, loopRows]);
  /** A row of the table as its page and its line there. */
  const whereIs = (row: number) => {
    const set = cells(t, 'set')[row - 1] ?? '';
    const p = pageOf(set), i = p.at.indexOf(row - 1);
    return { set, line: textToDeps(depsToText(p.rows, ctx), ctx).lines.findIndex((l) => l.line === i + 1) + 1 };
  };
  const inIt = problem?.rows.map(whereIs).filter((w) => w.line > 0) ?? [];

  // ---- The pits that use a set ----

  const pitLevel = pitLevelOf(ctx);
  const pits = pitLevel ? (ctx.shown?.get(pitLevel) ?? []) : [];
  // A set's pits by a grouping, or a list in other words than the pits', is typed.
  const plain = (s: SetOf) => pits.length > 0 && items(s.pits).every((p) => pits.some((x) => same(x, p)));
  const uses = (s: SetOf, pit: string) => items(s.pits).some((p) => same(p, pit));
  const savePits = (s: SetOf, next: string) => void edit.run('schedule.save_set', { schedule: view.id, was: s.name, name: s.name, pits: next });
  const [typedPits, setTypedPits] = useState<string | null>(null);
  useEffect(() => setTypedPits(null), [set?.name, set?.pits]);

  const [naming, setNaming] = useState<{ was: string | null; name: string } | null>(null);
  const saveName = async () => {
    if (!naming?.name.trim()) return;
    const name = naming.name.trim();
    if (await edit.run('schedule.save_set', { schedule: view.id, ...(naming.was ? { was: naming.was } : { pits: '' }), name })) {
      setNaming(null);
      show(name);
    }
  };
  const remove = async () => {
    if (set && (await edit.run('schedule.delete_set', { schedule: view.id, name: set.name }))) show('');
  };

  // ---- Two places picked on the pit ----

  const { selection, select, zoomTo } = useWorkspace();
  const [picks, setPicks] = useState<string[][]>([]);
  const pickedKey = selection.join(',');
  useEffect(() => {
    if (!selection.length) return setPicks([]);
    let live = true;
    schedulePlaces(view.id, selection)
      .then((p) => live && setPicks(p.filter((w) => w.length)))
      .catch(() => live && setPicks([]));
    return () => {
      live = false;
    };
  }, [view.id, view.table?.id, pickedKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const [first, setFirst] = useState<string[][] | null>(null);
  // A strip and a seam or bench of it, every block: the usual tie between two pits.
  const blockLevel = ctx.slash[(ctx.nodes?.depth ?? Math.min(ctx.slash.length, 3)) - 1];
  const [by, setBy] = useState<string[]>(() => ctx.slash.filter((l) => l !== blockLevel));
  const [incoming, setIncoming] = useState<{ line: string } | null>(null);
  const place = picks.length ? pickedPlace(picks, ctx, by) : null;
  const firstPlace = first ? pickedPlace(first, ctx, by) : null;
  const line = first && picks.length ? pickedLine(first, picks, ctx, by) : null;
  // Two blocks of a pit, whatever strip each is picked on: a ramp down from one to the other in every strip (0142).
  const oneBlock = (w: string[][]) => (w.length && blockLevel && new Set(w.map((x) => (x[ctx.levels.indexOf(blockLevel)] ?? '').toLowerCase())).size === 1 ? w[0] : null);
  const [from, to] = [first && oneBlock(first), oneBlock(picks)];
  const ramp = from && to ? pickedRamp(from, to, ctx, cells(t, 'ramp').map((ramp) => ({ ramp }) as DepRow)) : null;
  const writeLine = (line: string | null) => {
    if (!line || !first) return;
    // A set's lines are for its own pits: one that ties others goes where every pit reads it.
    const k = pitLevel ? ctx.levels.indexOf(pitLevel) : -1;
    if (set && plain(set) && k >= 0 && [...first, ...picks].some((w) => !uses(set, w[k]))) show('');
    setIncoming({ line });
    setFirst(null);
    select(null);
  };

  const [onlyPit, setOnlyPit] = useState('');
  return (
    <div className="flex flex-col gap-2" data-slot="dependency-lines" data-page={onNamesPage ? NAMES : (set?.name ?? '')}>
      {ribbonSlot &&
        createPortal(
          <RibbonGroup name="Sets" slot="sets-group">
            <RibbonRow>
              <RibbonButton icon={<Plus />} onClick={() => setNaming({ was: null, name: '' })} title="A page of dependencies of its own, for the pits that go by it" slot="sets-new">
                New set…
              </RibbonButton>
              <RibbonButton icon={<Pencil />} disabled={!set} onClick={() => set && setNaming({ was: set.name, name: set.name })} title="Its lines go by the new name too" slot="sets-rename">
                Rename…
              </RibbonButton>
              <RibbonButton icon={<Trash2 />} disabled={!set || count(set.name) > 0} onClick={() => void remove()} title={set && count(set.name) > 0 ? 'Take its lines out first' : 'Takes the set away; its pits go by Between pits alone'} slot="sets-delete">
                Delete
              </RibbonButton>
            </RibbonRow>
          </RibbonGroup>,
          ribbonSlot,
        )}
      <div className="flex flex-wrap items-end gap-1 border-b border-border" role="tablist" aria-label="Sets of dependencies" data-slot="dependency-pages">
        {[...sets.map((s) => s.name), ''].map((name) => {
          const on = !onNamesPage && same(name, set?.name ?? '');
          const bad = inIt.some((w) => same(w.set, name));
          return (
            <button
              key={name || '-'}
              type="button"
              role="tab"
              aria-selected={on}
              className={cn('-mb-px rounded-t-md border border-b-0 px-3 py-1', on ? 'border-border bg-background font-semibold' : 'border-transparent text-muted-foreground hover:text-foreground')}
              onClick={() => show(name)}
              data-slot="dependency-page"
              data-set={name}
            >
              {pageWords(name)} <span className={cn('tabular-nums', bad ? 'font-semibold text-destructive' : 'font-normal text-muted-foreground')}>{bad ? '!' : count(name)}</span>
            </button>
          );
        })}
        <button
          type="button"
          role="tab"
          aria-selected={onNamesPage}
          className={cn('-mb-px ml-3 rounded-t-md border border-b-0 px-3 py-1', onNamesPage ? 'border-border bg-background font-semibold' : 'border-transparent text-muted-foreground hover:text-foreground')}
          onClick={() => show(NAMES)}
          title="What one seam or bench is called in each pit, for the lines of every page"
          data-slot="dependency-names"
        >
          Names <span className="font-normal tabular-nums text-muted-foreground">{names}</span>
        </button>
      </div>
      {naming && (
        <form
          className="flex flex-wrap items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void saveName();
          }}
          data-slot="dependency-set-name"
        >
          <span>{naming.was ? `${naming.was}'s new name` : 'The new set is called'}</span>
          <TextInput autoFocus value={naming.name} onChange={(name) => setNaming({ ...naming, name })} onKeyDown={(e) => e.key === 'Escape' && setNaming(null)} label="The set's name" placeholder="Dragline" className="h-7 w-44" />
          <PanelButton type="submit" variant="default" disabled={!naming.name.trim()}>
            {naming.was ? 'Rename' : 'Make it'}
          </PanelButton>
          <PanelButton type="button" variant="ghost" onClick={() => setNaming(null)}>
            Cancel
          </PanelButton>
        </form>
      )}
      {onNamesPage ? (
        <NamesPage key={view.id} {...{ view, edit, ctx, drawn }} grid={namesGrid} onShow={onNames} />
      ) : (
        <>
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1" data-slot="dependency-uses">
            {!set ? (
              <>
                <span className="text-muted-foreground">{sets.length ? 'Every pit goes by these lines, and what ties one pit to another is written here.' : 'Every pit goes by these lines. A set of its own is for pits that go by others.'}</span>
                {sets.length > 0 && pits.length > 1 && (
                  <Select className="h-7" aria-label="The pit whose lines stand out" value={onlyPit} onChange={(e) => setOnlyPit(e.target.value)} data-slot="dependency-only-pit">
                    <option value="">All pits</option>
                    {pits.map((p) => (
                      <option key={p} value={p}>
                        Only {p}'s lines
                      </option>
                    ))}
                  </Select>
                )}
              </>
            ) : plain(set) ? (
              <>
                <span className="text-muted-foreground">Used by</span>
                {pits.map((p) => {
                  const other = sets.find((s) => s !== set && uses(s, p));
                  return (
                    <Check
                      key={p}
                      checked={uses(set, p)}
                      disabled={!!other}
                      onChange={(on) => savePits(set, pits.filter((x) => (same(x, p) ? on : uses(set, x))).join(', '))}
                      label={`${set.name} used by ${p}`}
                      title={other ? `${p} uses ${other.name}: a pit goes by one set, so take it off there first` : `${p} goes by ${set.name}'s lines`}
                      slot="dependency-pit"
                    >
                      <span className={cn(other && 'text-muted-foreground')}>
                        {p}
                        {other && ` (${other.name})`}
                      </span>
                    </Check>
                  );
                })}
                {!set.pits && <span className="text-warning">No pit uses it yet, so it links nothing.</span>}
              </>
            ) : (
              <>
                <span className="text-muted-foreground">Used by</span>
                <TextInput
                  className="h-7 w-64"
                  value={typedPits ?? set.pits}
                  onChange={setTypedPits}
                  onKeyDown={(e) => e.key === 'Enter' && typedPits !== null && savePits(set, typedPits)}
                  onBlur={() => typedPits !== null && typedPits !== set.pits && savePits(set, typedPits)}
                  label={`The pits that use ${set.name}`}
                  placeholder="Area: North, East"
                  data-slot="dependency-pits-typed"
                />
              </>
            )}
          </div>
          {problem && (
            <div className="flex flex-wrap items-center gap-2 rounded-md border border-destructive/50 px-2 py-1" data-slot="dependency-problem" data-loop={problem.loop ? 'yes' : 'no'} data-rows={problem.rows.join(',')}>
              <span className="min-w-0 flex-1">
                {problem.loop ? (
                  <>
                    <b className="text-destructive">These lines go round in a loop, so nothing in it could ever start.</b> Change or switch off one of them.
                  </>
                ) : (
                  <span className="text-destructive">{problem.said}</span>
                )}{' '}
                {inIt.map((w, i) => (
                  <TextButton key={i} tone="primary" className="mr-2" onClick={() => !same(w.set, set?.name ?? '') && show(w.set)} data-slot="dependency-problem-line">
                    {pageWords(w.set)}, line {w.line}
                  </TextButton>
                ))}
              </span>
              {looping && drawn.length > 0 && (
                <PanelButton onClick={() => zoomTo([...drawn])} data-slot="dependency-loop-zoom">
                  Zoom to it
                </PanelButton>
              )}
              {problem.loop && (
                <PanelButton onClick={() => (looping ? onShow(null) : onLoop())} aria-pressed={looping} title={problem.said} data-slot="dependency-show-loop">
                  {looping ? 'Shown on the pit' : 'Show it on the pit'}
                </PanelButton>
              )}
            </div>
          )}
          <Pad
            key={`${view.id}|${set?.name ?? ''}`}
            {...{ view, edit, ctx, t, stored, asked, drawn, onShow, onTable, problem, incoming }}
            picked={picks.length > 0}
            whereIs={whereIs}
            pageWords={pageWords}
            set={set}
            outside={set && pitLevel && plain(set) && set.pits ? { level: pitLevel, pits: items(set.pits) } : null}
            onlyPit={!set && onlyPit && pitLevel ? { level: pitLevel, pit: onlyPit } : null}
            between={!set && sets.length > 0}
            onTaken={() => setIncoming(null)}
          />
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border border-border px-2 py-1.5" data-slot="dependency-pick" data-stage={first ? 'then' : 'first'} data-picked={picks.length}>
            {!first ? (
              <>
                <b>From the pit</b>
                <span className="min-w-0 flex-1">{picks.length ? (place ?? "These aren't one place: pick the same blocks on each strip") : 'Pick what has to be finished first, on the pit.'}</span>
                <PanelButton disabled={!place} onClick={() => (setFirst(picks), select(null))} data-slot="dependency-pick-first">
                  Finish this first
                </PanelButton>
              </>
            ) : (
              <>
                <b>From the pit</b>
                <span className="min-w-0 flex-1">
                  <code className="font-mono">{firstPlace}</code> before {picks.length ? <code className="font-mono">{place ?? '…'}</code> : <span className="text-warning">… now pick what waits for it, on the pit</span>}
                </span>
                <PanelButton variant="default" disabled={!line} onClick={() => writeLine(line)} data-slot="dependency-pick-write">
                  Write the line
                </PanelButton>
                <PanelButton disabled={!ramp} onClick={() => writeLine(ramp)} title={ramp ?? 'Pick a block, Finish this first, then another block of the same pit: a ramp left in every strip, down from the first to the second'} data-slot="dependency-pick-ramp">
                  Write a ramp down to it
                </PanelButton>
                <PanelButton variant="ghost" onClick={() => setFirst(null)}>
                  Start again
                </PanelButton>
              </>
            )}
            <span className="flex items-center gap-2 text-muted-foreground">
              by
              {ctx.slash.map((l) => (
                <Check key={l} checked={by.includes(l)} disabled={by.length === 1 && by.includes(l)} onChange={(on) => setBy(ctx.slash.filter((x) => (x === l ? on : by.includes(x))))} label={`The places named by their ${l.toLowerCase()}`} title={`Off, it's every ${l.toLowerCase()} there`} slot="dependency-pick-by">
                  <span>{l.toLowerCase()}</span>
                </Check>
              ))}
            </span>
          </div>
        </>
      )}
    </div>
  );
}

const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);
const tenth = (x: number) => (Math.round(x * 10) / 10).toLocaleString('en-AU');

/** What a line makes, as the check read it. */
function madeSaid(r: RuleLinksView, by: string): LineSaid[] {
  if (!r.on) return [{ words: 'off', tone: 'said' }];
  if (r.ramp) {
    const { pieces, strips, grade, on, step, filled, doubled } = r.ramp;
    // The nearest tenth, as it's written.
    const steep = grade !== null && Math.round(grade * 10) / 10 > STEEP;
    return [
      { words: `${n(pieces)} piece${pieces === 1 ? '' : 's'} left standing`, tone: pieces ? 'count' : 'bad', title: `In ${n(strips)} strip${strips === 1 ? '' : 's'}` },
      ...(grade !== null ? [{ words: `${tenth(grade)} % at its steepest`, tone: steep ? 'next' : 'count', title: `On ${on}, from the solids' own floors${step === null ? '' : `; its tallest step is ${tenth(step)} m`}${steep ? `. Steeper than ${STEEP} %: a gentler one goes down over more blocks` : ''}` } as LineSaid] : []),
      ...(doubled ? [{ words: 'blocks double back', tone: 'next', title: `${capital(doubled)}. Number them one way along the strip` } as LineSaid] : []),
      ...(filled ? [{ words: `${n(filled)} strip${filled === 1 ? '' : 's'} filled by the nearest`, tone: 'said', title: 'They have no block the line names, so the nearest one there stands for it' } as LineSaid] : []),
    ];
  }
  const count: LineSaid | null =
    r.rule === 'hold'
      ? { words: r.links ? `holds ${n(r.links)} task${r.links === 1 ? '' : 's'}` : 'holds nothing', tone: r.links ? 'count' : 'bad' }
      : r.rule === 'blast unit'
        ? { words: `${n(r.links)} blast unit${r.links === 1 ? '' : 's'}`, tone: 'count' }
        : !r.links
          ? { words: 'links nothing', tone: USUAL.some((u) => same(u.rule, r.rule)) ? 'said' : 'bad', title: 'Nothing here for it to tie' }
          : !r.needed
            ? { words: 'adds nothing', tone: 'next', title: `Every one of its ${n(r.links)} links is covered by ${by}` }
            : { words: r.needed < r.links ? `${n(r.links)} links, ${n(r.needed)} needed` : `${n(r.links)} link${r.links === 1 ? '' : 's'}`, tone: 'count', title: r.needed < r.links ? `The rest are covered by ${by}, so a run leaves them out and no task moves` : undefined };
  const gaps = r.gaps.up + r.gaps.down + r.gaps.groups;
  return [
    count,
    ...(gaps ? [{ words: `${n(gaps)} gap${gaps === 1 ? '' : 's'} filled`, tone: 'said', title: lineGaps({ ...r.gaps, unplaced: 0, ramp: 0, loops: 0, bare: 0 }).join('; ') } as LineSaid] : []),
    ...(r.gaps.unplaced ? [{ words: `${n(r.gaps.unplaced)} passed over`, tone: 'bad', title: lineGaps({ ...r.gaps, up: 0, down: 0, groups: 0, ramp: 0, loops: 0, bare: 0 }).join('; ') } as LineSaid] : []),
    ...(r.gaps.loops ? [{ words: `${n(r.gaps.loops)} left out`, tone: 'next', title: "They'd go round in a loop with the other lines, so the other lines come first there" } as LineSaid] : []),
    ...(r.gaps.bare ? [{ words: `${n(r.gaps.bare)} with no bench`, tone: 'bad', title: 'Nothing says how deep they are, so nothing keeps them level' } as LineSaid] : []),
  ];
}

type Act = { says: string; tip: string; run: () => void };

function Pad({
  view,
  edit,
  ctx,
  t,
  set,
  stored,
  asked,
  drawn,
  picked,
  whereIs,
  pageWords,
  onShow,
  onTable,
  problem,
  outside,
  onlyPit,
  between,
  incoming,
  onTaken,
}: {
  view: ScheduleSetupView;
  edit: PathEdit;
  ctx: DepCtx;
  t: SetupTableView | undefined;
  set: SetOf | null;
  /** Its rows and where each is in the table, from 0. */
  stored: { rows: DepRow[]; at: number[] };
  asked: number | null;
  drawn: readonly string[];
  /** Something is picked on the pit. */
  picked: boolean;
  /** A row of the table as its page and its line there, and a page's words. */
  whereIs: (row: number) => { set: string; line: number };
  pageWords: (set: string) => string;
  onShow: (row: number | null) => void;
  onTable: () => void;
  problem: Problem | null;
  /** The pits the set is used by; a line naming another links nothing there. */
  outside: { level: string; pits: string[] } | null;
  onlyPit: { level: string; pit: string } | null;
  between: boolean;
  /** A line made elsewhere to be put here. */
  incoming: { line: string } | null;
  onTaken: () => void;
}) {
  const named = set?.name ?? '';
  const cant = useMemo(() => cantSayDeps(stored.rows, ctx), [stored, ctx]);
  const [at, setAt] = useState({ row: 0, col: 0 });
  /** Whether the cursor's line is the one drawn: once it's been put there, until Esc. */
  const [held, setHeld] = useState(false);
  const host = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView | null>(null);
  const hooks = useRef<PathEditorHooks>(null!);

  const { text, setText, read, dirty, writing, crossed, state, keep, takeTable, textNow } = usePadText({
    at: `${view.id}|${named.toLowerCase()}`,
    left,
    rows: stored.rows,
    by: ctx,
    read: (text) => textToDeps(text, ctx),
    show: (rows) => depsToText(rows, ctx),
    same: sameDeps,
    cannot: !!cant,
    editor,
    row: at.row,
    write: (rows) => {
      const known = [...DEP_CELLS, 'set'] as string[];
      const extra = stored.at.map((row) => Object.fromEntries((t?.columns ?? []).flatMap((c, k) => (known.some((x) => same(x, c.name)) || c.calculated || !t!.rows[row][k] ? [] : [[c.name, t!.rows[row][k]]]))));
      return edit.run('schedule.set_dependencies', { schedule: view.id, set: named, lines: depsOut(rows, { rows: stored.rows, extra }) });
    },
  });

  useLayoutEffect(() => {
    if (!host.current) return;
    const v = makePathEditor(host.current, textNow(), `${named || 'Between pits'}: the dependencies as text`, hooks, (line) => depTokens(line, ctx.slash));
    editor.current = v;
    return () => {
      v.destroy();
      editor.current = null;
    };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const textLines = text.split('\n');
  const lineText = textLines[at.row] ?? '';
  const put = (from: number, to: number, lines: readonly string[], cursor: number, ask = false) => {
    const v = editor.current;
    if (!v) return;
    putLines(v, from, to, lines, cursor);
    if (ask) showChoices(v);
  };
  const putLast = (added: readonly string[]) => {
    const end = textLines.length - 1, blank = !textLines[end].trim();
    put(end, end, blank ? added : [textLines[end], ...added], end + added.length - (blank ? 1 : 0));
  };
  useEffect(() => {
    if (!incoming) return;
    putLast([incoming.line]);
    onTaken();
  }, [incoming]); // eslint-disable-line react-hooks/exhaustive-deps

  hooks.current = {
    changed: setText,
    cursor: (row, col) => {
      setAt({ row, col });
      setHeld(true);
    },
    hover: () => undefined,
    // Groups are made on the Groups page: none is offered to be made here.
    make: () => undefined,
    reads: (row, all) => ['path', 'set', 'note'].includes(textToDeps(all, ctx).lines[row]?.kind ?? ''),
    letGo: () => {
      setHeld(false);
      onShow(null);
    },
    move: (by) => {
      const v = editor.current;
      if (!v) return;
      const all = v.state.doc.toString(), m = pieceMoved(all, textToDeps(all, ctx).lines, v.state.doc.lineAt(v.state.selection.main.head).number - 1, by);
      if (m) putLines(v, m.from, m.to, m.put, m.row);
    },
    copy: () => {
      const v = editor.current;
      if (!v) return;
      const all = v.state.doc.toString(), { to, put } = pieceAt(all, textToDeps(all, ctx).lines, v.state.doc.lineAt(v.state.selection.main.head).number - 1);
      putLines(v, to, to, [all.split('\n')[to], ...put], to + 1);
    },
    choices: (before, row, all, asked) => depChoicesAt(before, groupAt(all, row, ctx), ctx, asked),
  };

  // ---- What each line says ----

  /** A line of the page as the check read it: its row in the table, or its place among the three with no table. */
  const madeOf = (line: number | undefined) => (!line ? undefined : t ? view.rules.find((r) => r.row === stored.at[line - 1] + 1) : view.rules[line - 1]);
  /** The lines that cover one, as they're found here: `line 4`, or on another page, `Between pits line 2`. */
  const coveredBy = (r: RuleLinksView) => {
    const words = [...r.by.filter((name) => name !== r.name), ...r.by.filter((name) => name === r.name)].map((name) => {
      if (name === r.name) return 'its own other links';
      const row = view.rules.find((x) => x.name === name)?.row;
      const at = row ? whereIs(row) : null;
      return !at?.line ? name : same(at.set, named) ? `line ${at.line}` : `${pageWords(at.set)} line ${at.line}`;
    });
    return words.length > 1 ? `${words.slice(0, -1).join(', ')} and ${words.at(-1)}` : (words[0] ?? 'the others');
  };
  const settled = !dirty && !writing;
  const strays = (line: number | undefined) => {
    const r = line ? read.rows[line - 1] : undefined;
    return outside && r ? pitsNamed(r, outside.level, ctx).filter((p) => !outside.pits.some((x) => same(x, p))) : [];
  };
  const marks = useMemo<LineMark[]>(
    () => {
      const each: LineMark[] = read.lines.map((l) => {
        const said: LineSaid[] = [];
        let under: LineMark['under'] = l.kind === 'err' ? 'bad' : l.kind === 'part' ? 'next' : undefined;
        if (l.kind === 'err') said.push({ words: l.err ?? '', tone: 'bad' });
        else if (l.kind === 'part') said.push({ words: `next: ${l.says ?? ''}`, tone: 'next' });
        else if (l.kind === 'set') said.push({ words: l.says ?? '', tone: 'said' });
        else if (l.line) {
          const out = strays(l.line), row = stored.at[l.line - 1];
          if (settled && row !== undefined && problem?.rows.includes(row + 1)) {
            under = 'bad';
            said.push({ words: problem.loop ? 'in the loop' : problem.said, tone: 'bad' });
          } else if (out.length) said.push({ words: `${out.join(' and ')} ${out.length === 1 ? "doesn't" : "don't"} use this set`, tone: 'bad', title: 'Lines that tie pits together go on Between pits' });
          const made = madeOf(l.line);
          if (made && !(out.length && !made.links)) said.push(...madeSaid(made, coveredBy(made)));
        }
        const pits = onlyPit && l.line ? pitsNamed(read.rows[l.line - 1], onlyPit.level, ctx) : [];
        return { under, said, pale: !settled && l.kind === 'path', faded: !!onlyPit && pits.length > 0 && !pits.some((p) => same(p, onlyPit.pit)) };
      });
      // A line's note goes with it.
      for (let k = each.length - 2; k >= 0; k--) if (read.lines[k].kind === 'note') each[k].faded = each[k + 1].faded;
      return each;
    },
    [read, view, stored, settled, problem, outside, onlyPit, ctx], // eslint-disable-line react-hooks/exhaustive-deps
  );
  useLayoutEffect(() => {
    if (editor.current) markLines(editor.current, marks);
  }, [marks]);

  // The cursor's line drawn on the pit: what waits strong, what it waits for pale. Typing leaves what's drawn until it's
  // written; lines that aren't linked have nothing to draw.
  const linked = view.rules.length > 0 || !!problem?.loop;
  const atLine = read.lines[at.row];
  const row = atLine?.line && t ? stored.at[atLine.line - 1] : undefined;
  useEffect(() => {
    if (held && settled && linked) onShow(row === undefined ? null : row + 1);
  }, [held, settled, linked, row]); // eslint-disable-line react-hooks/exhaustive-deps

  // Picking is done on the whole pit: a line drawn has most of it laid flat.
  const pickedWas = useRef(picked);
  useEffect(() => {
    const was = pickedWas.current;
    pickedWas.current = picked;
    // Only as something is first picked: a line just written from the picks is drawn.
    if (!picked || was) return;
    setHeld(false);
    onShow(null);
  }, [picked]); // eslint-disable-line react-hooks/exhaustive-deps
  const { zoomTo } = useWorkspace();
  const kind = view.rules.find((r) => r.row === asked)?.rule;

  // ---- The guide over the pad ----

  const [examples, setExamples] = useState(false);
  const guide = ((): { says: string; acts: Act[]; bad?: boolean } => {
    const ask = { says: 'Show the choices', tip: 'Ctrl+Space', run: () => (editor.current?.focus(), editor.current && startCompletion(editor.current)) };
    if (!atLine || atLine.kind === 'blank') return { says: read.rows.length ? 'A new line: what has to be finished, before, what waits for it.' : 'Nothing here yet. A line says what has to be finished before what.', acts: [ask] };
    if (atLine.kind === 'err') return { says: atLine.err ?? '', bad: true, acts: atLine.fix ? [{ says: atLine.fix.says, tip: atLine.fix.lines.join('  then  '), run: () => put(at.row, at.row, atLine.fix!.lines, at.row) }] : [] };
    if (atLine.kind === 'part') return { says: `Next: ${atLine.says}`, acts: [ask] };
    if (atLine.kind !== 'path') return { says: atLine.says ? `${atLine.says[0].toUpperCase()}${atLine.says.slice(1)}.` : 'A note, kept with the line under it. Nothing is read from it.', acts: [] };
    const made = settled ? madeOf(atLine.line) : undefined, r = read.rows[atLine.line! - 1];
    const off = /^\s*off\s*:\s*/i;
    const acts: Act[] = [
      off.test(lineText)
        ? { says: 'Switch it on', tip: 'Read again with the rest', run: () => put(at.row, at.row, [lineText.replace(off, '')], at.row) }
        : { says: 'Switch it off', tip: 'Kept here, and not read', run: () => put(at.row, at.row, [`off: ${lineText.trim()}`], at.row) },
    ];
    if (r?.rule === 'before' && !r.lag) acts.push({ says: 'Add a wait…', tip: 'Days or hours between the one finishing and the other starting', run: () => put(at.row, at.row, [`${lineText.trimEnd()}, lag `], at.row, true) });
    if (r?.rule === 'rolling ramp') {
      // A lag is last on the line, so these go on one without.
      if (!r.lag && !/\bat\s+[\d.]+\s*%/i.test(lineText)) acts.push({ says: 'Give it a grade…', tip: 'Each bench is dug from the block the ramp is far enough down by', run: () => put(at.row, at.row, [`${lineText.trimEnd()}, at `], at.row, true) });
      if (!r.lag && /\bblocks\b/i.test(lineText) && !/then back/i.test(lineText)) acts.push({ says: 'Turn it back…', tip: 'A switchback: down to a block, then back the other way', run: () => put(at.row, at.row, [`${lineText.trimEnd()}, then back `], at.row, true) });
      if (made?.on && made.ramp) {
        const of = made.row;
        acts.push({ says: 'Try other first blocks…', tip: 'A case for each block it could start from, to run together and rank', run: () => (setCasesLook({ sheet: 'cases', ramps: { row: of === null ? null : of - 1 } }), focusPart(view.id, 'cases')) });
        const { pieces, strips, stays, grade, on, step, doubled } = made.ramp;
        const count = (k: number, one: string) => `${n(k)} ${one}${k === 1 ? '' : 's'}`;
        const says = [
          `${count(pieces, 'piece')} left standing in ${count(strips, 'strip')}${stays ? `, ${n(stays)} for good with no strip after them` : ''}.`,
          grade !== null ? `${tenth(grade)} % at its steepest, on ${on}${step !== null ? `, its tallest step ${tenth(step)} m` : ''}.` : doubled ? '' : "How steep it is needs the blocks' solids.",
          doubled ? `${capital(doubled)}.` : '',
        ].filter(Boolean);
        return { says: says.join(' '), acts };
      }
    }
    const covered = made && made.on && made.needed < made.links && !['hold', 'blast unit'].includes(made.rule);
    const says = [covered ? `${made.needed ? `${n(made.links - made.needed)} of its links are` : 'Every link it makes is'} covered by ${coveredBy(made)}, so a run leaves ${made.needed ? 'those' : 'them'} out and no task moves.` : '', ...(made ? lineGaps(made.gaps).map((g) => `${g}.`) : [])].filter(Boolean).join(' ');
    return { says: says || 'This line:', acts };
  })();

  const written = read.lines.filter((l) => l.kind === 'path').length;
  return (
    <div className="flex flex-col gap-2" data-slot="dependency-pad" data-state={state} data-errors={read.errors} data-lines={written} data-line={at.row + 1} data-row={asked ?? ''}>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted-foreground">
        <span className="min-w-0 flex-1">
          A place is <code className="font-mono text-foreground">{ctx.slash.join(' / ')}</code>
          {ctx.top?.length ? `, in ${ctx.top.join(', ')}` : ''}: one <code className="font-mono text-foreground">before</code> another. The order of the lines doesn't matter.
        </span>
        <PanelButton onClick={() => setExamples(!examples)} aria-pressed={examples} title="Lines to start from, in this table's own words" data-slot="dependency-examples">
          Examples
        </PanelButton>
        <PanelButton onClick={onTable} title="The same rows in the table they're stored in" data-slot="dependency-table">
          Table
        </PanelButton>
      </div>
      {examples && (
        <Card tight slot="dependency-example-list" bodyClassName="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-1.5">
          {depExamples(ctx, between).map((e) => (
            <button key={e.title} type="button" className="flex flex-col gap-1 rounded-md border border-border p-2 text-left hover:bg-muted/60" onClick={() => (putLast(e.lines), setExamples(false))} title="Put under the lines here; Ctrl+Z takes it back" data-slot="dependency-example">
              <b>{e.title}</b>
              {e.lines.map((l) => (
                <code key={l} className="font-mono">
                  {l}
                </code>
              ))}
              <span className="text-muted-foreground">{e.look}</span>
            </button>
          ))}
        </Card>
      )}
      {cant && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-warning/50 px-2 py-1" data-slot="dependency-cannot">
          <span className="min-w-0 flex-1">
            Row {(stored.at[cant.row] ?? cant.row) + 1} of the table can't be written as text: {cant.why}. Nothing typed here is written until it's put right in the table.
          </span>
          <PanelButton onClick={onTable}>Open the table</PanelButton>
        </div>
      )}
      {crossed && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-warning/50 px-2 py-1" data-slot="dependency-crossed">
          <span className="min-w-0 flex-1">These dependencies were changed somewhere else before this was written.</span>
          <PanelButton onClick={takeTable} title="What was typed here goes; the pad shows them as they are now">
            Show the changed ones
          </PanelButton>
          <PanelButton onClick={keep} title="Written over the change, one undo">
            Keep what's typed here
          </PanelButton>
        </div>
      )}
      <div className="flex min-h-9 flex-wrap items-center gap-1.5 rounded-md bg-muted/50 px-2 py-1" data-slot="dependency-guide">
        <span className="text-muted-foreground">Line {at.row + 1}</span>
        <span className={cn(guide.bad && 'font-semibold text-destructive')} data-slot="dependency-says">
          {guide.says}
        </span>
        {guide.acts.map((a) => (
          <PanelButton key={a.says} title={a.tip} onMouseDown={(e) => e.preventDefault()} onClick={a.run} data-slot="dependency-act">
            {a.says}
          </PanelButton>
        ))}
        {asked !== null && drawn.length > 0 && (
          <span className="ml-auto flex items-center gap-2" data-slot="dependency-key">
            {kind !== 'hold' && kind !== 'blast unit' && (
              <span className="flex items-center gap-1">
                <span className="size-2.5 rounded-sm" style={{ background: css(RULE_COLOURS.first) }} /> first
              </span>
            )}
            <span className="flex items-center gap-1">
              <span className="size-2.5 rounded-sm" style={{ background: css(RULE_COLOURS.waits) }} /> {kind === 'hold' ? 'held' : kind === 'blast unit' ? 'in a blast unit' : 'waits'}
            </span>
            {kind === 'rolling ramp' && (
              <span className="flex items-center gap-1" title="No strip after it is dug past there">
                <span className="size-2.5 rounded-sm" style={{ background: css(RULE_COLOURS.stays) }} /> stays
              </span>
            )}
            <PanelButton onMouseDown={(e) => e.preventDefault()} onClick={() => zoomTo([...drawn])} title="Takes the view to the blocks this line ties" data-slot="dependency-zoom">
              Zoom to it
            </PanelButton>
          </span>
        )}
      </div>
      <div ref={host} className="min-h-0 min-w-0 overflow-hidden rounded-md border border-input bg-card focus-within:border-ring" data-slot="dependency-text" />
      <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-muted-foreground" data-slot="dependency-status">
        <span className={cn(['errors', 'refused'].includes(state) && 'font-semibold text-destructive', state === 'unfinished' && 'text-warning')}>{padSays(state, read, written)}</span>
        <span className="flex-1" />
        <span>Ctrl+Space choices · Alt+↑↓ move · Ctrl+D copy · Ctrl+/ note · Esc let go</span>
      </div>
    </div>
  );
}
