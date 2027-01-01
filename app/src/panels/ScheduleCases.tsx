/**
 * The Cases page (decision 0137, CL2; agreed on its picture, 28 December): what would change the schedule, and by how much.
 * Levers, each a number of the setup tried low then high with everything else as it is, the one that moves the plan the most
 * first; and cases, each the scenario with only its own changes, held against it as it is. `useCases` reads both beside the
 * app, with what each came to when it was last run, for the page and the tab's mark. Compare holds two side by side, Play it
 * plays one on the pit and Make a scenario makes it one of its own (CL3). Nothing runs until Run cases; the page
 * works out no figure of its own.
 */
import { CopyPlus, FilePlus2, Play, TrendingDown, Plus, RefreshCw, SlidersHorizontal, X } from 'lucide-react';
import { type ReactNode, useEffect, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { type CaseChange, type CaseView, type ScheduleCasesView, type ScheduleSetupView, scheduleCases, scheduleSetup } from '@/bridge';
import { Card, Choice, PageHead, PanelButton, refused, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { type CasesSheet, casesLook, type MeasureKey, onCasesLook, setCasesLook } from '@/workspace/casesSheet';
import { useWorkspace } from '@/workspace/context';
import { focusPart, publishCases } from '@/workspace/scheduleSide';
import { alike, Box, partOf, rowsFor, Swatch, TD, TDN, TH, THN, wide } from './blendKit';
import { alikeWords, apart, apartShort, apartWords, CASE_COLUMNS, caseBars, caseLead, changeWords, copied, type End, freeName, LEVER_COLUMNS, type LeverRow, leavesMore, leverLead, leverRows, type Measure, MEASURE_WORDS, measureOf, measuresFor, moveWords, nextCase, nothing, placeWords, removeChange, renamed, type Rows, rowsNamed, setRow, toneOf, valueWords, without, wordsOf } from './caseSums';
import type { NumberAsk } from './CaseNumber';
import { comparePicks, CompareSheet } from './CompareCases';
import { fmt } from './format';
import { hasRamp, RampCasesDialog, RampsCard } from './RampCases';
import type { BlendHeld } from './ScheduleBlend';
import type { PathEdit } from './SchedulePath';
import { Words } from './ScheduleTrucks';
import { RibbonButton, RibbonGroup, RibbonRow } from './TableRibbon';

const SHEETS: readonly CasesSheet[] = ['levers', 'cases', 'compare'];
const SHEET_WORDS: Record<CasesSheet, string> = { levers: 'Levers', cases: 'Cases', compare: 'Compare' };

// ---- What the page reads, kept ----------------------------------------------------------------------------------------

export interface CasesHeld {
  /** None until it's read, or for a scenario with neither table. */
  page: ScheduleCasesView | null;
  error: string | null;
}

/** A scenario's levers and cases and what they came to, read as it changes; its tab's mark says how many are to run. */
export function useCases(view: ScheduleSetupView | null): CasesHeld {
  const [held, setHeld] = useState<{ of: string; page: ScheduleCasesView | null; error: string | null }>({ of: '', page: null, error: null });
  const id = view?.id ?? '';
  const has = !!view && (!!partOf(view, 'levers') || !!partOf(view, 'cases'));
  useEffect(() => {
    if (!id || !has) {
      setHeld({ of: id, page: null, error: null });
      if (id) publishCases({ id, cases: 0, runs: 0, toRun: 0, changed: null });
      return;
    }
    let live = true;
    scheduleCases(id)
      .then((page) => {
        if (!live) return;
        setHeld({ of: id, page, error: null });
        publishCases({ id, cases: page.cases.length, runs: page.runs, toRun: page.to_run, changed: page.changed });
      })
      .catch((e) => live && setHeld({ of: id, page: null, error: String(e) }));
    return () => {
      live = false;
    };
  }, [id, has, view?.generation, view?.logged]);
  return held.of === id ? held : { page: null, error: null };
}

// ---- The look ---------------------------------------------------------------------------------------------------------

const LIGHT = { low: '#d9822b', high: '#1f5fa8' };
const DARK = { low: '#d9822b', high: '#5b9bdc' };
type Colours = typeof LIGHT;
const TONE = { better: 'text-ok', worse: 'text-destructive', '': 'text-muted-foreground' };

/** Which answer of the blend a case's product is. */
const ANSWER = { plan: 'the campaign plan the plant can run', plant: "the best of the table's own plant", ideal: 'perfect cuts' };
export interface CasesRun {
  running: boolean;
  run: () => Promise<void>;
}

// ---- The page ---------------------------------------------------------------------------------------------------------

export function CasesPage({ view, held, cases, edit, run, ask, ribbonSlot, quiet, overlayAt }: { view: ScheduleSetupView; held: BlendHeld; cases: CasesHeld; edit: PathEdit; run: CasesRun; ask: (what: NumberAsk) => void; ribbonSlot: HTMLElement | null; quiet: boolean; overlayAt: HTMLElement | null }) {
  const { summary } = useWorkspace();
  const look = useSyncExternalStore(onCasesLook, casesLook);
  const [dark, setDark] = useState(false);
  const page = cases.page;
  const none = !partOf(view, 'levers') && !partOf(view, 'cases');
  const measures = measuresFor(page);
  const measure = measures.includes(look.measure) ? look.measure : 'finish';
  const m = page ? measureOf(page, measure) : null;
  const picked = page?.cases.find((c) => alike(c.name, look.pick)) ?? null;
  const toRun = page?.to_run ?? 0;
  const canRun = view.ready && toRun > 0 && !run.running;
  // The case the buttons are for: the one picked, or on Compare the one gone to.
  const comparing = look.sheet === 'compare' && !!page && page.cases.length > 0;
  const subject = page && comparing ? (page.cases.find((c) => c.name === comparePicks(page)[1]) ?? null) : picked;
  const play = () => {
    if (!subject) return;
    setCasesLook({ played: { schedule: view.id, name: subject.name } });
    focusPart(view.id, 'play');
  };
  const makeScenario = () => {
    if (!subject) return;
    const name = freeName(subject.name, (summary?.objects ?? []).map((o) => o.name));
    void held.asOne(async (go) => {
      const made = await go('schedule.make_case_scenario', { schedule: view.id, case: subject.name, name });
      const words = made.record?.messages?.[0] ?? `made ${name}`;
      return `${words.charAt(0).toUpperCase()}${words.slice(1)}. It's under Scenarios on the left: open it and Run`;
    });
  };
  const newCase = () => {
    const name = nextCase(page?.cases.map((c) => c.name) ?? []);
    void held
      .asOne(async (go) => {
        if (!partOf(view, 'cases')) await go('schedule.make_part', { schedule: view.id, part: 'cases' });
        const t = partOf(await scheduleSetup(view.id), 'cases');
        if (!t) throw new Error('No Cases table was made');
        await go('table.set_rows', rowsFor(t, CASE_COLUMNS, (now) => [...now.rows, now.columns.map((c) => (alike(c.name, 'case') ? name : ''))]));
        return `${name}, with nothing changed yet`;
      })
      .then((made) => made && setCasesLook({ sheet: 'cases', pick: name }));
  };
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonGroup name="Cases" slot="cases-group">
              <RibbonRow>
                <RibbonButton icon={<CopyPlus />} onClick={newCase} title={`A case with nothing changed yet: ${view.name}, until it has a change`} slot="cases-new">
                  New case
                </RibbonButton>
                {hasRamp(view) && (
                  <RibbonButton icon={<TrendingDown />} onClick={() => setCasesLook({ ramps: { row: null } })} title="A case for each first block a rolling ramp could have, to run together and rank" slot="cases-ramps">
                    Ramp options…
                  </RibbonButton>
                )}
                <RibbonButton icon={<RefreshCw />} primary disabled={!canRun} onClick={() => void run.run()} title={!view.ready ? 'Fix the check first' : toRun ? `Runs ${view.name} as it is, and what isn't of what's set now: ${fmt(toRun)} to run. Its own output schedule is left alone` : page?.runs ? 'Every case and lever is up to date' : 'Add a lever or a case first'} slot="cases-run">
                  {run.running ? 'Running…' : 'Run cases'}
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="This case" slot="cases-this-group">
              <RibbonRow>
                <RibbonButton icon={<Play />} disabled={!subject || !view.ready} onClick={play} title={subject ? `Plays ${subject.name} on the pit, with its reports. It's run again for it and nothing is saved` : 'Pick a case to play it on the pit'} slot="cases-play">
                  Play it
                </RibbonButton>
                <RibbonButton icon={<FilePlus2 />} disabled={!subject || subject.changes.length === 0} onClick={makeScenario} title={subject ? `A scenario of its own, with ${subject.name}'s changes made in its setup. The cases stay with ${view.name}` : 'Pick a case to make it a scenario of its own'} slot="cases-make-scenario">
                  Make a scenario
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Show" slot="cases-show-group">
              <RibbonRow>
                <span className="self-center" data-slot="cases-sheets" data-on={look.sheet}>
                  <Choice value={look.sheet} options={SHEETS} labels={SHEET_WORDS} onChange={(sheet) => setCasesLook({ sheet, ...(sheet === 'compare' && look.pick ? { from: '', to: look.pick } : {}) })} label="Each lever on its own, low then high; the cases that put changes together; or two of them side by side" />
                </span>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Measure" slot="cases-measure-group">
              <RibbonRow>
                <span className="self-center" data-slot="cases-measure">
                  <Select className="h-7 w-52" aria-label="What they're judged by" value={measure} onChange={(e) => setCasesLook({ measure: e.target.value as MeasureKey })}>
                    {measures.map((k) => (
                      <option key={k} value={k}>
                        {MEASURE_WORDS[k]}
                      </option>
                    ))}
                  </Select>
                </span>
              </RibbonRow>
            </RibbonGroup>
          </>,
          ribbonSlot,
        )}
      {look.ramps && <RampCasesDialog key={look.ramps.row} from={look.ramps.row} view={view} page={page} held={held} onClose={() => setCasesLook({ ramps: null })} />}
      <div ref={(el) => {
          if (el) setDark(!!el.closest('.dark'));
        }} className="flex gap-3" data-slot="cases-page" data-sheet={look.sheet} data-measure={measure} data-runs={page?.runs ?? 0} data-to-run={toRun} data-changed={page?.changed ?? ''} data-pick={picked?.name ?? ''}>
        {page && m && look.sheet !== 'compare' && <CaseList view={view} page={page} m={m} pick={picked?.name ?? ''} />}
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          {look.sheet === 'levers' ? <PageHead title="Which levers move the plan" line={`Each one low, then high, with everything else as it is in ${view.name}`} /> : look.sheet === 'compare' ? <PageHead title="Compare" line="What each change is worth, and when each block is dug" /> : <PageHead title="Cases" line={`Each is ${view.name} with only these changes`} tip={casesTip(view.name, page)} />}
          {cases.error && <p className="text-destructive">{cases.error}</p>}
          {none && <NoCases view={view} held={held} ask={ask} />}
          {page && m && (
            <>
              {look.sheet !== 'compare' && <OldBanner page={page} run={run} ready={view.ready} />}
              {look.sheet !== 'compare' && page.base?.refused && !page.changed && (
                <p className="text-destructive" data-slot="cases-base-refused">
                  {view.name} couldn't be run as it is: {page.base.refused}
                </p>
              )}
              {look.sheet !== 'compare' && page.base?.figures?.not_blended && !page.changed && (
                <p className="text-destructive" data-slot="cases-base-not-blended">
                  {view.name}'s coal couldn't be blended: {page.base.figures.not_blended}
                </p>
              )}
              {look.sheet === 'compare' ? page.cases.length ? <CompareSheet view={view} page={page} measure={measure} dark={dark} quiet={quiet} overlayAt={overlayAt} /> : <p className="text-muted-foreground">Make a case first: Compare holds two side by side, or one against {view.name} as it is.</p> : look.sheet === 'levers' ? <Levers view={view} page={page} m={m} edit={edit} ask={ask} colours={dark ? DARK : LIGHT} /> : <Cases view={view} page={page} m={m} picked={picked} edit={edit} ask={ask} />}
            </>
          )}
        </div>
      </div>
    </>
  );
}

/** Neither table yet: the levers made, filled in from what the scenario has. */
function NoCases({ view, held, ask }: { view: ScheduleSetupView; held: BlendHeld; ask: (what: NumberAsk) => void }) {
  const start = () =>
    void held.asOne(async (go) => {
      for (const part of ['levers', 'cases'] as const) if (!partOf(view, part)) await go('schedule.make_part', { schedule: view.id, part });
      setCasesLook({ sheet: 'levers' });
      return `${view.name} has levers to run: change them, or add your own`;
    });
  return (
    <Card slot="cases-none" title="No levers or cases yet">
      <div className="flex flex-wrap items-center gap-3">
        <span className="max-w-[70ch] min-w-60 flex-1">Start with the usual levers: dig rates and cycle times 10 % either way, utilisation and availability 5 points, trucks 15 %, and where its coal is blended the limits on its products 5 %, their prices and the plant's feed rate 10 %. Each is tried on its own, so you see what the plan turns on.</span>
        <PanelButton variant="default" onClick={start} data-slot="cases-start">
          <SlidersHorizontal className="size-3.5" /> Set up levers
        </PanelButton>
        <PanelButton onClick={() => ask({ for: 'case', name: null })}>Start with a case</PanelButton>
      </div>
    </Card>
  );
}

/** What isn't of what's set now: the scenario's own changes, else the cases and levers changed since. */
function OldBanner({ page, run, ready }: { page: ScheduleCasesView; run: CasesRun; ready: boolean }) {
  if (page.to_run === 0) return null;
  const first = !page.base;
  const each = [...page.cases.filter((c) => !c.run || c.run.changed).map((c) => c.name), ...page.levers.filter((l) => (l.low_changes.length && (!l.low || l.low.changed)) || (l.high_changes.length && (!l.high || l.high.changed))).map((l) => l.name)];
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-md bg-warning/15 px-3 py-2 text-warning" role="status" data-slot="cases-old">
      <span className="min-w-60 flex-1">
        {first ? (
          <>
            <b>Not run yet:</b> {fmt(page.runs)} runs, one of {page.name} as it is.
          </>
        ) : page.changed ? (
          <>
            <b>Changed since the run:</b> {page.changed}.
          </>
        ) : (
          <>
            <b>To run:</b> {each.join(', ')}.
          </>
        )}
        {!ready && ' Fix the check first.'}
      </span>
      <PanelButton variant="default" disabled={!ready || run.running} onClick={() => void run.run()} data-slot="cases-run-old">
        {run.running ? 'Running…' : 'Run cases'}
      </PanelButton>
    </div>
  );
}

/** The scenario as it is and its cases down the side, each by the measure picked. */
function CaseList({ view, page, m, pick }: { view: ScheduleSetupView; page: ScheduleCasesView; m: Measure; pick: string }) {
  const row = (name: string, small: string, tone: string, on: boolean) => (
    <button key={name || ' '} type="button" className={cn('flex w-full flex-col rounded px-2 py-1 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring', on && 'bg-selection')} aria-pressed={on} onClick={() => setCasesLook({ pick: name, sheet: 'cases' })} data-slot="cases-list-row" data-case={name} data-said={small}>
      <span className="truncate font-medium">{name || view.name}</span>
      <span className={cn('truncate', tone)}>{small}</span>
    </button>
  );
  const said = (c: CaseView): [string, string] => {
    if (page.changed || !c.run || c.run.changed) return [c.run?.used_changed && !page.changed ? `${c.run.used_changed} changed, not run` : c.run ? 'changed, not run' : 'not run', 'text-warning'];
    if (c.run.refused) return ["can't be run", 'text-destructive'];
    const d = apart(m, page.base, c.run);
    return [apartWords(m, d, page.base, c.run), TONE[toneOf(m, d)]];
  };
  return (
    <aside className="flex w-52 shrink-0 flex-col gap-0.5" data-slot="cases-list" aria-label={`${view.name} and its cases`}>
      <h3 className="px-2 pb-1 font-semibold text-muted-foreground">{view.name} and its cases</h3>
      {row('', page.base ? valueWords(m, page.base) : 'not run', 'text-muted-foreground', pick === '')}
      {page.cases.map((c) => row(c.name, ...said(c), alike(c.name, pick)))}
    </aside>
  );
}

// ---- Levers -----------------------------------------------------------------------------------------------------------

function Levers({ view, page, m, edit, ask, colours }: { view: ScheduleSetupView; page: ScheduleCasesView; m: Measure; edit: PathEdit; ask: (what: NumberAsk) => void; colours: Colours }) {
  const [as, setAs] = useState<'chart' | 'table'>('chart');
  const rows = leverRows(page, m);
  const lead = leverLead(rows, m);
  return (
    <>
      <p className={cn('max-w-[82ch] text-base', page.changed && 'opacity-60')} data-slot="levers-lead" data-lead={wordsOf(lead)}>
        <Words said={lead} />
      </p>
      <Card
        slot="levers-card"
        title={page.base?.figures ? `${m.words}, against ${valueWords(m, page.base)}` : m.words}
        small={
          <span className="flex gap-3">
            <span>
              <Swatch colour={colours.low} />
              Low
            </span>
            <span>
              <Swatch colour={colours.high} />
              High
            </span>
          </span>
        }
      >
        <div className="mb-2 flex flex-wrap items-center gap-3">
          <Choice value={as} options={['chart', 'table'] as const} labels={{ chart: 'Chart', table: 'Table' }} onChange={setAs} label="The levers as bars, or as rows to change" />
          <PanelButton onClick={() => ask({ for: 'lever' })} data-slot="levers-add">
            <Plus className="size-3.5" /> Lever
          </PanelButton>
        </div>
        {rows.length === 0 ? null : as === 'chart' ? <LeverBars rows={rows} m={m} colours={colours} /> : <LeverTable view={view} rows={rows} m={m} edit={edit} />}
      </Card>
      <p className="max-w-[82ch] text-muted-foreground">One lever at a time can mislead: more trucks do nothing where it's the diggers that hold the plan back, and more diggers nothing without the trucks. A case puts levers together.</p>
    </>
  );
}

/** Each lever's low and high as bars from the scenario as it is, the most say first; the figures said where a bar is pointed at. */
function LeverBars({ rows, m, colours }: { rows: LeverRow[]; m: Measure; colours: Colours }) {
  const [tip, setTip] = useState<{ x: number; y: number; lines: string[] } | null>(null);
  const top = Math.max(...rows.map((r) => r.swing), 1e-9);
  // Where none of them moves it, what's left is rounding: nothing to draw a bar of.
  const most = nothing(m, top) ? Number.POSITIVE_INFINITY : top;
  const span = 38;
  const bar = (r: LeverRow, e: End, colour: string, y: number, end: 'low' | 'high') => {
    if (e.refused) return <text key={end} x="50.8%" y={y + 9.5} fontSize="12" fill="currentColor" className="text-destructive">can't be run</text>;
    if (e.d === null) return <text key={end} x="50.8%" y={y + 9.5} fontSize="12" fill="currentColor" className="text-muted-foreground">{e.run?.figures ? apartWords(m, null, null, e.run) : e.words === '–' ? 'not tried' : 'not run'}</text>;
    const at = (e.d / most) * span;
    const show = (x: number, y: number) => setTip({ x, y, lines: [`${r.name}, ${e.words}`, e.value, apartWords(m, e.d), ...e.said] });
    return (
      <g key={end} tabIndex={0} className="outline-none focus-visible:opacity-70" onPointerMove={(ev) => show(ev.clientX, ev.clientY)} onPointerLeave={() => setTip(null)} onFocus={(ev) => {
          const box = ev.currentTarget.getBoundingClientRect();
          show(box.right, box.bottom);
        }} onBlur={() => setTip(null)} data-slot="lever-bar" data-end={end} data-apart={e.d}>
        <rect x="0" width="100%" y={y - 2} height="15" fill="transparent" />
        <rect x={`${50 + Math.min(0, at)}%`} width={`${Math.max(0.3, Math.abs(at))}%`} y={y} height="11" rx="2" fill={colour} />
        <text x={`${50 + at + (e.d < 0 ? -0.8 : 0.8)}%`} y={y + 9.5} fontSize="12" textAnchor={e.d < 0 ? 'end' : 'start'} fill="currentColor">
          {apartShort(m, e.d)}
        </text>
      </g>
    );
  };
  return (
    <div className="flex flex-col" data-slot="levers-chart">
      {rows.map((r) => (
        <div key={r.name} className={cn('grid grid-cols-[minmax(8rem,15rem)_4.5rem_minmax(10rem,1fr)_4.5rem] items-center gap-x-2 border-b border-border/60 py-1.5 last:border-b-0', r.old && 'opacity-60')} data-slot="lever" data-lever={r.name} data-low={r.low.d ?? ''} data-high={r.high.d ?? ''} data-old={r.old ? 'yes' : 'no'}>
          <span className="min-w-0">
            <b className="block truncate" title={r.name}>
              {r.name}
            </b>
            <span className="block truncate text-muted-foreground" title={r.where}>
              {r.where}
            </span>
          </span>
          <span className="text-right whitespace-nowrap">{r.low.words}</span>
          <svg width="100%" height="32" role="img" aria-label={`${r.name}: ${r.low.words} gives ${apartWords(m, r.low.d)}, ${r.high.words} gives ${apartWords(m, r.high.d)}`} className="overflow-visible">
            {bar(r, r.low, colours.low, 3, 'low')}
            {bar(r, r.high, colours.high, 18, 'high')}
            <line x1="50%" x2="50%" y1="0" y2="32" stroke="currentColor" strokeOpacity="0.55" />
          </svg>
          <span className="whitespace-nowrap">{r.high.words}</span>
          {[r.low, r.high].some((e) => e.refused ?? e.not_blended) && <span className="col-span-4 text-destructive">{r.low.refused ?? r.high.refused ?? r.low.not_blended ?? r.high.not_blended}</span>}
        </div>
      ))}
      {tip &&
        createPortal(
          <div className="pointer-events-none fixed z-50 max-w-80 rounded-md border border-border bg-popover px-2 py-1 text-xs text-popover-foreground shadow-md" style={{ left: Math.min(tip.x + 14, window.innerWidth - 330), top: Math.min(tip.y + 14, window.innerHeight - 100) }} data-slot="lever-tip">
            {tip.lines.map((l, k) => (
              <div key={k} className={k === 0 ? 'font-semibold' : k > 2 ? 'text-muted-foreground' : undefined}>
                {l}
              </div>
            ))}
          </div>,
          document.body,
        )}
    </div>
  );
}

/** The levers as rows, their names and how far each goes to change; a lever of several numbers has a row a number. */
function LeverTable({ view, rows, m, edit }: { view: ScheduleSetupView; rows: LeverRow[]; m: Measure; edit: PathEdit }) {
  const part = partOf(view, 'levers');
  if (!part) return null;
  const t = wide(part, LEVER_COLUMNS);
  const write = (next: (t: Rows) => string[][]) => void edit.write(part, (now) => next(wide({ ...part, rows: now }, LEVER_COLUMNS)), LEVER_COLUMNS);
  const cell = (row: number, column: string) => (t.rows[row]?.[t.columns.findIndex((c) => alike(c.name, column))] ?? '').trim();
  const figure = (e: End) => (e.refused ? <span className="text-destructive" title={e.refused}>can't be run</span> : (
    <>
      {e.value} <span className={TONE[toneOf(m, e.d)]}>{e.run?.figures ? (e.d === null ? apartWords(m, null, null, e.run) : apartShort(m, e.d)) : ''}</span>
    </>
  ));
  const unit = (how: string) => (alike(how, 'by %') ? ' %' : '');
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-xs" data-slot="levers-table">
        <thead>
          <tr className="border-b border-border">
            <th className={TH}>Lever</th>
            <th className={TH}>What it moves</th>
            <th className={TH}>How</th>
            <th className={THN}>Low</th>
            <th className={THN}>{m.words}</th>
            <th className={THN}>High</th>
            <th className={THN}>{m.words}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.flatMap((r) =>
            rowsNamed(t, 'lever', r.name).map((row, k) => {
              const how = cell(row, 'how');
              const change: CaseChange = { part: cell(row, 'part'), where: cell(row, 'where'), column: cell(row, 'column') };
              return (
                <tr key={row} className={cn('border-b border-border/60 last:border-b-0', r.old && 'opacity-60')} data-slot="lever-row" data-lever={r.name} data-row={row}>
                  <td className="w-44 px-1 py-1">{k === 0 && <Box value={r.name} label={`${r.name}: the lever's name`} numeric={false} onCommit={(w) => w && write((now) => renamed(now, 'lever', r.name, w))} />}</td>
                  <td className="px-2 py-1">{placeWords(change)}</td>
                  <td className={TD}>{(alike(how, 'to') || !how ? 'to' : 'by') + unit(how)}</td>
                  <td className="w-20 px-1 py-1">
                    <Box value={cell(row, 'low')} label={`${r.name}, low; empty isn't tried`} placeholder="none" onCommit={(w) => write((now) => setRow(now, row, { low: w }))} />
                  </td>
                  <td className={TDN}>{k === 0 && figure(r.low)}</td>
                  <td className="w-20 px-1 py-1">
                    <Box value={cell(row, 'high')} label={`${r.name}, high; empty isn't tried`} placeholder="none" onCommit={(w) => write((now) => setRow(now, row, { high: w }))} />
                  </td>
                  <td className={TDN}>{k === 0 && figure(r.high)}</td>
                  <td className="px-1">
                    <TextButton tone="danger" title={`Take ${r.name} out`} onClick={() => write((now) => now.rows.filter((_, i) => i !== row))} data-slot="lever-remove">
                      <X className="size-3" />
                    </TextButton>
                  </td>
                </tr>
              );
            }),
          )}
        </tbody>
      </table>
    </div>
  );
}

// ---- Cases ------------------------------------------------------------------------------------------------------------

/** How cases work, and which answer of the blend their product is. */
function casesTip(name: string, page: ScheduleCasesView | null): string {
  const product = page?.base?.figures?.product;
  return [
    `A case keeps its list of changes and its figures by month. Change ${name} and the case changes with it.`,
    ...(product ? [`Product is what ${name}'s own blend makes of the case's coal: ${ANSWER[product.answer]}.`] : []),
    "Right-click a number on Rates, Equipment, Trucks, Blend or a calendar's page to put it in a case, or make it a lever.",
  ].join('\n\n');
}

const BAR = { better: 'bg-ok', worse: 'bg-destructive', '': 'bg-muted-foreground' };
/** How far each case is from the scenario by the measure picked, a bar a case; a click picks it. */
function CaseBars({ view, page, m, pick }: { view: ScheduleSetupView; page: ScheduleCasesView; m: Measure; pick: string }) {
  const bars = caseBars(page, m);
  const same = alikeWords(page, m);
  if (!bars.length) return null;
  return (
    <Card slot="cases-bars" title={`${m.words}, against ${view.name}`} small={valueWords(m, page.base)} className={cn(page.changed && 'opacity-60')}>
      <div className="flex flex-col">
        {bars.map((b) => (
          <button key={b.name} type="button" className={cn('grid grid-cols-[minmax(7rem,12rem)_minmax(0,1fr)_9rem] items-center gap-x-3 rounded px-1 py-1 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring', alike(b.name, pick) && 'bg-selection')} onClick={() => setCasesLook({ pick: b.name })} data-slot="cases-bar" data-case={b.name} data-apart={b.d} data-tone={b.tone}>
            <span className="truncate" title={b.name}>
              {b.name}
            </span>
            <span className={cn('h-3 min-w-0.5 rounded-r-[3px]', BAR[b.tone])} style={{ width: `${100 * b.length}%` }} />
            <span className={cn('text-right tabular-nums', TONE[b.tone])}>{b.words}</span>
          </button>
        ))}
      </div>
      {same && (
        <p className="mt-2 text-muted-foreground" data-slot="cases-alike">
          {same}
        </p>
      )}
    </Card>
  );
}

function Cases({ view, page, m, picked, edit, ask }: { view: ScheduleSetupView; page: ScheduleCasesView; m: Measure; picked: CaseView | null; edit: PathEdit; ask: (what: NumberAsk) => void }) {
  const waits = [page.base, ...page.cases.map((c) => c.run)].some((r) => (r?.measures?.waited ?? 0) > 0) || view.truck_limit;
  const shown = measuresFor(page).filter((k) => (k !== 'waited' || waits) && (k !== 'waste' || page.waste.length > 0) && (k !== 'ratio' || (page.waste.length > 0 && page.coal.length > 0)) && (k !== 'coal' || page.coal.length > 0 || !page.base) && ((k !== 'in_ramps' && k !== 'left') || page.coal.length > 0)).map((k) => measureOf(page, k));
  const click = (name: string) => ({ tabIndex: 0, onClick: () => setCasesLook({ pick: name }), onKeyDown: (e: React.KeyboardEvent) => e.key === 'Enter' && e.target === e.currentTarget && setCasesLook({ pick: name }) });
  const figures = (run: CaseView['run'], base: boolean) =>
    run?.refused && !run.changed ? (
      <td colSpan={shown.length} className="px-2 py-1 text-destructive">
        {run.refused}
      </td>
    ) : (
      shown.map((m) => {
        const d = base ? null : apart(m, page.base, run);
        return (
          <td key={m.key} className={TDN} data-measure={m.key} data-value={run?.figures ? (m.key === 'finish' ? run.figures.finish_hour : (run.measures?.[m.key] ?? '')) : ''} data-apart={d ?? ''}>
            {valueWords(m, run)}
            {m.key === 'product' && (run?.figures?.product?.short ?? 0) > 0.5 && <span className="block text-warning">{fmt(run?.figures?.product?.short ?? 0)} t short of the least</span>}
            {!base && run?.figures && <span className={cn('block', TONE[toneOf(m, d)])}>{d === null ? apartWords(m, null, page.base, run) : apartShort(m, d)}</span>}
          </td>
        );
      })
    );
  const lead = caseLead(page, m);
  return (
    <>
      {lead.length > 0 && (
        <p className={cn('max-w-[82ch] text-base', page.changed && 'opacity-60')} data-slot="cases-lead" data-lead={wordsOf(lead)}>
          <Words said={lead} />
        </p>
      )}
      <CaseBars view={view} page={page} m={m} pick={picked?.name ?? ''} />
      <Card slot="cases-card" title="Every case" small={`against ${view.name}`} flush>
        <table className="w-full text-xs">
          <thead>
            <tr className="border-b border-border">
              <th className={TH}>Case</th>
              <th className={TH}>What it changes</th>
              {shown.map((m) => (
                <th key={m.key} className={cn(THN, 'align-bottom whitespace-normal')}>
                  {m.words}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            <tr className={cn('cursor-pointer border-b border-border/60 align-top hover:bg-accent', !picked && 'bg-selection', page.changed && 'opacity-60')} {...click('')} data-slot="cases-row" data-case="" data-old={page.changed ? 'yes' : 'no'}>
              <td className={cn(TD, 'font-semibold')}>{view.name}</td>
              <td className="px-2 py-1 text-muted-foreground">as it is set up</td>
              {figures(page.base, true)}
            </tr>
            {page.cases.map((c) => {
              const old = !!page.changed || !c.run || c.run.changed;
              return (
                <tr key={c.name} className={cn('cursor-pointer border-b border-border/60 align-top last:border-b-0 hover:bg-accent', picked === c && 'bg-selection')} {...click(c.name)} data-slot="cases-row" data-case={c.name} data-old={old ? 'yes' : 'no'}>
                  <td className={cn(TD, 'font-semibold', old && 'opacity-60')}>{c.name}</td>
                  <td className={cn('px-2 py-1', old && 'opacity-60')}>{c.changes.length ? c.changes.map(changeWords).join(', ') : <span className="text-muted-foreground">nothing yet</span>}</td>
                  {figures(c.run, false)}
                </tr>
              );
            })}
          </tbody>
        </table>
        {page.cases.some((c) => page.base && c.run && leavesMore(page.base, c.run, c.name).length > 0) && (
          <p className="border-t border-border px-2 py-1.5 text-muted-foreground" data-slot="cases-left-note">
            These don't all dig the same coal: a case that leaves more under its last ramps has less to dig, so can finish sooner for that alone. Judge its finish beside the coal it leaves.
          </p>
        )}
      </Card>
      {picked ? <CaseCard key={picked.name} view={view} page={page} c={picked} edit={edit} ask={ask} /> : (
        <Card slot="cases-base" title={`${view.name} as it is`}>
          <p className="max-w-[60ch] text-muted-foreground">This is the scenario itself. Change it on its own pages, and every case is out of date until you run them again. Pick a case to see what it changes, or make one with New case.</p>
        </Card>
      )}
      {(picked ? picked.run : page.base)?.figures?.ramps && <RampsCard runs={[(picked ? picked.run : page.base)!]} names={[picked?.name ?? view.name]} coal={page.coal} />}
    </>
  );
}

/** A case: its name, and each change with what it does now, how far it goes to change. */
function CaseCard({ view, page, c, edit, ask }: { view: ScheduleSetupView; page: ScheduleCasesView; c: CaseView; edit: PathEdit; ask: (what: NumberAsk) => void }) {
  const part = partOf(view, 'cases');
  if (!part) return null;
  const write = (next: (t: Rows) => string[][]) => edit.write(part, (now) => next(wide({ ...part, rows: now }, CASE_COLUMNS)), CASE_COLUMNS);
  const others = page.cases.filter((x) => x !== c).map((x) => x.name);
  const line = (x: CaseChange, k: number): ReactNode => {
    const row = (x.row ?? 0) - 1;
    const does = c.said[k];
    return (
      <div key={row} className="grid grid-cols-[minmax(0,1fr)_7rem_1.25rem] items-start gap-x-2 border-b border-border/60 px-3 py-2 last:border-b-0" data-slot="case-change" data-row={row} data-said={does?.said ?? ''} data-refused={does?.refused ?? ''}>
        <span className="min-w-0">
          {x.change && <b className="block">{x.change}</b>}
          {!alike(x.how ?? '', 'use') && <span className="block text-muted-foreground">{placeWords(x)}</span>}
          {does && <span className={cn('block', does.refused && 'text-destructive')}>{does.refused ?? does.said}</span>}
        </span>
        <span className="flex items-center gap-1" title={moveWords(x.how ?? '', x.to ?? '')}>
          <span className="shrink-0 text-muted-foreground">{alike(x.how ?? '', 'add like') ? 'add' : alike(x.how ?? '', 'use') ? 'use' : /^by/i.test(x.how ?? '') ? 'by' : 'to'}</span>
          <Box value={x.to ?? ''} label={`${x.change || placeWords(x)}: ${alike(x.how ?? '', 'add like') ? "the new unit's name" : alike(x.how ?? '', 'use') ? 'what the case uses' : 'how far it goes'}`} numeric={!alike(x.how ?? '', 'use') && !alike(x.column ?? '', 'down')} onCommit={(w) => w && void write((now) => setRow(now, row, { to: w }))} />
          {alike(x.how ?? '', 'by %') && <span className="shrink-0">%</span>}
        </span>
        <TextButton tone="danger" title="Take this change out" onClick={() => void write((now) => removeChange(now, row))} data-slot="case-change-remove">
          <X className="size-3" />
        </TextButton>
      </div>
    );
  };
  return (
    <Card
      slot="case-card"
      flush
      title={
        <span className="flex w-full items-center gap-2" data-slot="case-name" data-case={c.name}>
          <span className="shrink-0">What</span>
          <span className="w-52">
            <Box
              value={c.name}
              label="The case's name"
              numeric={false}
              onCommit={(w) => {
                if (!w) return;
                if (others.some((o) => alike(o, w))) return edit.say(refused(`There is a case ${w} already`));
                void write((now) => renamed(now, 'case', c.name, w)).then((done) => done && setCasesLook({ pick: w }));
              }}
            />
          </span>
          <span>changes</span>
          <span className="ml-auto flex gap-3 font-normal">
            <TextButton
              onClick={() => {
                const to = freeName(`${c.name} copy`, page.cases.map((x) => x.name));
                void write((now) => copied(now, c.name, to)).then((done) => done && setCasesLook({ pick: to }));
              }}
              title="A case with the same changes, to change from there"
              data-slot="case-copy"
            >
              Copy
            </TextButton>
            <TextButton tone="danger" onClick={() => void write((now) => without(now, 'case', c.name)).then((done) => done && setCasesLook({ pick: '' }))} title={`Takes ${c.name} out; one undo puts it back`} data-slot="case-remove">
              Remove
            </TextButton>
          </span>
        </span>
      }
    >
      {c.run?.figures?.not_blended && !c.run.changed && (
        <p className="border-b border-border/60 px-3 py-2 text-destructive" data-slot="case-not-blended">
          Its coal can't be blended: {c.run.figures.not_blended}
        </p>
      )}
      {c.changes.length === 0 && <p className="px-3 py-2 text-muted-foreground">Nothing yet: it's {view.name} as it is.</p>}
      {c.changes.map(line)}
      <div className="border-t border-border px-3 py-2">
        <PanelButton onClick={() => ask({ for: 'case', name: c.name })} data-slot="case-add-change">
          <Plus className="size-3.5" /> Change
        </PanelButton>
      </div>
    </Card>
  );
}
