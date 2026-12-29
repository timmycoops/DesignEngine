// A path written out task by task beside the pad (decision 0133, decision 9): the line the cursor is on, or the whole path,
// in the order the unit goes after them, in runs (a group of the line's, or a strip), each task with what it was sorted by,
// its quantity and hours, and the day the last run finished it, pale once a path it ran on has changed. Clicking a task
// picks its solids on the pit. A sort being made is shown the same way before it's saved.
import { useEffect, useMemo, useState } from 'react';
import { type PathTasksView, schedulePathTasks, type ScheduleSetupView } from '@/bridge';
import { Choice, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { dayOf, fmt } from './format';
import { hexOf, lineColour } from './pitPaint';

/** How many tasks are listed at first; every run is headed with its whole count however many are. */
const MOST = 400;
const sortedBy = (x: number | string | null) => (x === null ? '–' : typeof x === 'string' ? x : x.toLocaleString('en-AU', { maximumFractionDigits: Math.abs(x) >= 100 ? 0 : 2 }));
const span = (from: string, to: string) => (dayOf(from) === dayOf(to) ? dayOf(to) : `${dayOf(from)} to ${dayOf(to)}`);
/** This line or the whole path, kept from unit to unit. */
let wholeWas = false;

export function PathTasks({ view, unit, row, line, piece, tried, stale, numbers, onRun }: {
  view: ScheduleSetupView;
  unit: string;
  /** Any row of the line in the Paths table, from 1. */
  row: number | null;
  /** Its number in the text. */
  line: number | null;
  /** The path's line numbers, those that dig nothing too, so a run has its line's colour in the text. */
  numbers?: readonly number[];
  /** What the line's runs are of: a strip, or what it's grouped by. */
  piece: string;
  /** An order not saved yet, seen in place of the line's own. */
  tried?: { process: string; order: string };
  /** The path is being typed or written: what's listed is of the one before. */
  stale?: boolean;
  onRun?: () => void;
}) {
  const { setSelection, zoomTo, selection } = useWorkspace();
  const [whole, setWhole] = useState(wholeWas);
  const [most, setMost] = useState(MOST);
  const [listed, setListed] = useState<{ of: string; view: PathTasksView } | null>(null);
  const [why, setWhy] = useState('');
  const [folded, setFolded] = useState<ReadonlySet<number>>(new Set());
  const all = whole && !tried;
  const asks = !!tried || all || row !== null;
  const key = JSON.stringify([view.id, unit, all ? null : row, tried]);
  // What's listed stays, pale, until what's asked for comes; another unit's never does.
  const got = listed?.of.startsWith(JSON.stringify([view.id, unit]).slice(0, -1)) ? listed.view : null;
  useEffect(() => {
    setFolded(new Set());
    setMost(MOST);
  }, [key]);
  useEffect(() => {
    if (!asks) return setListed(null);
    let live = true;
    const wait = window.setTimeout(() => {
      schedulePathTasks(view.id, unit, all ? null : row, tried ?? null, most)
        .then((v) => live && (setListed({ of: key, view: v }), setWhy('')))
        .catch((e) => live && (setListed(null), setWhy(String(e))));
    }, 120);
    return () => {
      live = false;
      window.clearTimeout(wait);
    };
  }, [key, view.generation, view.logged, most]); // eslint-disable-line react-hooks/exhaustive-deps

  const picked = useMemo(() => new Set(selection), [selection]);
  const heads = !!got?.runs.length;
  const runs = !got ? [] : heads ? got.runs : [{ name: '', line: 0, start: 0, tasks: got.tasks, quantity: got.quantity, hours: got.hours, total: null, dug: got.dug, from: '', to: '' }];
  const cols = got ? got.levels.length + got.by.length + 3 + (got.ran ? 1 : 0) : 0;
  const allFolded = heads && folded.size === runs.length;
  // Each line's place on the path, for its colour in the text.
  const placeOf = useMemo(() => new Map([...new Set(numbers?.length ? numbers : (got?.runs ?? []).map((r) => r.line))].map((n, i) => [n, i])), [got, numbers]);
  return (
    <div className={cn('flex min-h-0 flex-1 flex-col gap-1.5', (stale || (listed && listed.of !== key)) && 'opacity-50')} data-slot="path-tasks" data-tasks={got?.tasks ?? ''} data-dug={got?.ran ? got.dug : ''} data-stale={got?.stale ?? ''} data-of={listed?.of !== key ? '' : tried ? tried.order : all ? 'path' : (line ?? '')}>
      <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
        <b data-slot="path-tasks-head">{tried ? 'In this order' : all ? `${unit}'s whole path` : line === null ? 'No line yet' : `Path line ${line}, task by task`}</b>
        {got && (
          <span className="text-muted-foreground">
            {fmt(got.tasks)} task{got.tasks === 1 ? '' : 's'}
            {got.unit ? ` · ${fmt(got.quantity)} ${got.unit}` : ''} · {fmt(got.hours)} h
          </span>
        )}
        <span className="flex-1" />
        {heads && <TextButton onClick={() => setFolded(allFolded ? new Set() : new Set(runs.map((_, i) => i)))} data-slot="path-tasks-fold">{allFolded ? 'Open all' : 'Fold all'}</TextButton>}
        {!tried && (
          <Choice
            value={whole ? 'whole' : 'line'}
            options={['line', 'whole'] as const}
            labels={{ line: 'This line', whole: 'Whole path' }}
            onChange={(v) => {
              wholeWas = v === 'whole';
              setWhole(wholeWas);
            }}
            label="What's written out"
          />
        )}
      </div>
      {why && <span className="text-destructive" data-slot="path-tasks-why">{why}</span>}
      {!asks && <span className="text-muted-foreground">Put the cursor on a line to see its tasks in order.</span>}
      {got && got.tasks === 0 && <span className="text-muted-foreground">Nothing: the lines above take every task here, or its place keeps none.</span>}
      {got && got.tasks > 0 && got.stale && got.dug > 0 && (
        <span className="text-muted-foreground" data-slot="path-tasks-stale">
          Dates in grey may no longer hold: {got.stale}. {onRun && view.ready && <TextButton tone="primary" onClick={onRun}>Run again</TextButton>}
        </span>
      )}
      {got && got.tasks > 0 && (
        <div className="min-h-0 flex-1 overflow-auto rounded-md border border-border">
          <table className="w-full border-collapse whitespace-nowrap tabular-nums">
            <thead className="sticky top-0 z-10 bg-background text-left text-muted-foreground">
              <tr className="border-b border-border">
                <th className="px-1.5 py-1 font-normal">#</th>
                {got.levels.map((l) => (
                  <th key={l} className="px-1.5 py-1 font-normal">
                    {l}
                  </th>
                ))}
                {got.by.map(([name, u]) => (
                  <th key={name} className="px-1.5 py-1 text-right font-semibold text-foreground" title={`Sorted by ${name}`}>
                    {name}
                    {u && <span className="font-normal text-muted-foreground"> {u}</span>}
                  </th>
                ))}
                <th className="px-1.5 py-1 text-right font-normal">{got.unit || 'quantity'}</th>
                <th className="px-1.5 py-1 text-right font-normal">h</th>
                {got.ran && (
                  <th className="px-1.5 py-1 text-right font-normal" title="The day the last run finished it">
                    dug
                  </th>
                )}
              </tr>
            </thead>
            {runs.map((run, i) => {
              const open = !folded.has(i);
              return (
                <tbody key={i}>
                  {heads && (
                    <tr className="cursor-pointer border-b border-border bg-muted/50" data-slot="path-tasks-run" onClick={() => setFolded((was) => new Set(open ? [...was, i] : [...was].filter((k) => k !== i)))}>
                      <td colSpan={cols - (got.ran ? 1 : 0)} className="px-1.5 py-1">
                        <span className="text-muted-foreground">{open ? '▾' : '▸'}</span>{' '}
                        {all && (
                          <b className="mr-1 rounded px-1 text-[10px] text-white" style={{ background: hexOf(lineColour(placeOf.get(run.line) ?? 0)) }} title={`Line ${fmt(run.line, run.line % 1 ? 1 : 0)}`}>
                            {fmt(run.line, run.line % 1 ? 1 : 0)}
                          </b>
                        )}
                        <b>
                          {all || !piece ? '' : `${piece} `}
                          {run.name}
                        </b>
                        <span className="text-muted-foreground">
                          {' '}
                          · {fmt(run.tasks)} task{run.tasks === 1 ? '' : 's'} · {fmt(run.quantity)}
                          {run.total !== null ? ` · by ${sortedBy(run.total)}` : ''}
                          {got.ran && run.dug < run.tasks ? ` · ${run.dug ? `${fmt(run.dug)} dug` : 'not dug'}` : ''}
                        </span>
                      </td>
                      {got.ran && (
                        <td className={cn('px-1.5 py-1 text-right text-muted-foreground', got.stale && 'opacity-60')} title={run.dug ? `${run.from} to ${run.to}` : undefined}>
                          {run.dug ? span(run.from, run.to) : ''}
                        </td>
                      )}
                    </tr>
                  )}
                  {open &&
                    got.rows.slice(run.start, run.start + run.tasks).map((r, k) => (
                      <tr key={run.start + k} data-slot="path-tasks-row" className={cn('cursor-pointer hover:bg-muted/60', r.solids.some((s) => picked.has(s)) && 'bg-selection')} title="Click to pick it on the pit, double-click to go to it" onClick={() => setSelection(r.solids)} onDoubleClick={() => zoomTo(r.solids)}>
                        <td className="px-1.5 text-muted-foreground">{fmt(run.start + k + 1)}</td>
                        {r.words.map((w, j) => (
                          <td key={j} className="px-1.5">
                            {w}
                          </td>
                        ))}
                        {r.by.map((x, j) => (
                          <td key={j} className="px-1.5 text-right font-semibold">
                            {sortedBy(x)}
                          </td>
                        ))}
                        <td className="px-1.5 text-right">{fmt(r.quantity)}</td>
                        <td className="px-1.5 text-right">{fmt(r.hours)}</td>
                        {got.ran && (
                          <td className={cn('px-1.5 text-right', got.stale && 'text-muted-foreground opacity-60')} data-slot="path-tasks-dug" title={r.dug ? `${r.dug.unit} dug it, ${r.dug.start} to ${r.dug.finish}${got.stale ? `; ${got.stale}` : ''}` : 'The last run never dug it'}>
                            {r.dug ? `${r.dug.unit.toLowerCase() === unit.toLowerCase() ? '' : `${r.dug.unit} `}${dayOf(r.dug.finish)}` : '–'}
                          </td>
                        )}
                      </tr>
                    ))}
                </tbody>
              );
            })}
          </table>
          {got.rows.length < got.tasks && (
            <div className="px-2 py-1.5 text-muted-foreground">
              The first {fmt(got.rows.length)} of {fmt(got.tasks)} are listed.{' '}
              <TextButton tone="primary" onClick={() => setMost(most * 5)}>
                Show more
              </TextButton>
            </div>
          )}
        </div>
      )}
      {!tried && got && got.tasks > 0 && <span className="text-muted-foreground">The order it goes after them. One not released yet is passed over until it is.</span>}
    </div>
  );
}
