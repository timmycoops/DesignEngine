/**
 * The Hauls page (decision 0139, DH4; agreed on its picture, 29 December): the way one digger's load went on any day, drawn on
 * the pit and from the side, leg by leg; the run's cycle time, climb and truck hours by month; the roads, each a string with
 * the days it's open; and how fast the trucks go on them. `useHauls` reads what the page shows beside its tables. Nothing here is
 * written but by an edit.
 */
import { BarChart } from 'echarts/charts';
import * as echarts from 'echarts/core';
import { Plus, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import * as THREE from 'three/webgpu';
import { type HaulLegView, type HaulRouteView, type HaulsPageView, type HaulsRunView, scheduleHaulRoute, scheduleHaulsPage, scheduleSetup, type ScheduleSetupView, type Vec3 } from '@/bridge';
import { CellInput, Choice, PanelButton, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { haulOnPit, type HaulsSheet, haulsSheet, onHaulsSheet, showHaulOnPit, showHaulsSheet } from '@/workspace/haulsSheet';
import { dateHour, goToHour } from '@/workspace/scheduleDate';
import { focusPart } from '@/workspace/scheduleSide';
import { showTrucksSheet } from '@/workspace/trucksSheet';
import { cssColour } from './AnalyseView';
import { BlendCard, Box, escaped, partOf, TD, TDN, TH, THN, useColours, wide } from './blendKit';
import { type BlendColours, productColour } from './blendSums';
import { numberCell, rowThatSays } from './caseSums';
import { dayOf } from './dumpSums';
import { dayWords, fmt } from './format';
import {
  addRoads,
  addSpeed,
  FIRST_SET,
  firstSpeeds,
  haulPeriods,
  type HaulRow,
  haulRows,
  haulsLead,
  haulTotal,
  legWords,
  pointsOf,
  ROAD_COLUMNS,
  roadWords,
  routeLead,
  SET_COLUMNS,
  setRow,
  setTo,
  sideOf,
  SPEED_COLUMNS,
  travelOf,
  typedWords,
  wayWords,
} from './haulSums';
import type { BlendHeld } from './ScheduleBlend';
import { AgainstTheBest } from './ScheduleHaulsBest';
import type { PathEdit } from './SchedulePath';
import { useChart } from './ScheduleResults';
import { ranOf } from './scheduleRan';
import { Banner, cellOf, Words } from './ScheduleTrucks';
import { RibbonGroup, RibbonRow } from './TableRibbon';
import { fleetsOf, type Rows, setFleet, TRUCK_COLUMNS } from './truckSums';

echarts.use([BarChart]);

const SHEETS: readonly HaulsSheet[] = ['result', 'best', 'roads', 'speeds'];
const SHEET_WORDS: Record<HaulsSheet, string> = { result: 'Result', best: 'Against the best', roads: 'Roads', speeds: 'Truck speeds' };
const HEADS: Record<HaulsSheet, [string, string]> = {
  result: ['Hauls', 'the way each load went, and how long it took'],
  best: ['Against the best', 'the fewest truck hours the same loads could have taken'],
  roads: ['Roads', 'the strings its waste is hauled on, and the days each is open'],
  speeds: ['Truck speeds', 'how fast each fleet goes by grade, set to your own dispatch times'],
};
/** How wide the way is on the pit, in pixels, to stand out from the roads it goes along. */
const WAY_PX = 4;

// ---- What the page reads, kept ----------------------------------------------------------------------------------------

export interface HaulsHeld {
  /** None until it's read. */
  page: HaulsPageView | null;
  error: string | null;
}

/** What the Hauls page shows beside its tables, read while it's shown as the scenario changes. */
export function useHauls(view: ScheduleSetupView | null, onPage: boolean): HaulsHeld {
  const [held, setHeld] = useState<{ of: string; page: HaulsPageView | null; error: string | null }>({ of: '', page: null, error: null });
  const id = view?.id ?? '';
  useEffect(() => {
    if (!id || !onPage) return;
    let live = true;
    scheduleHaulsPage(id)
      .then((page) => live && setHeld({ of: id, page, error: null }))
      .catch((e) => live && setHeld({ of: id, page: null, error: String(e) }));
    return () => {
      live = false;
    };
  }, [id, onPage, view?.generation, view?.logged]);
  return held.of === id ? held : { page: null, error: null };
}

// ---- The page ---------------------------------------------------------------------------------------------------------

export interface HaulsRunning {
  ran: boolean;
  running: boolean;
  run: () => Promise<void>;
}

/** `onPit` opens the pit beside the page while the way a load went is drawn on it. */
export function HaulsPage({ view, held, hauls, edit, run, ribbonSlot, onPit }: { view: ScheduleSetupView; held: BlendHeld; hauls: HaulsHeld; edit: PathEdit; run: HaulsRunning; ribbonSlot: HTMLElement | null; onPit: (on: boolean) => void }) {
  const sheet = useSyncExternalStore(onHaulsSheet, haulsSheet);
  const [root, colours] = useColours();
  const page = hauls.page;
  const set = !!partOf(view, 'roads') && !!partOf(view, 'speeds');
  // What keeps a cycle from being worked out may be the trucks' own: a fleet with speeds and no fixed minutes.
  const said = view.check.filter((l) => !l.ok && (l.part === 'roads' || l.part === 'speeds' || (l.part === 'trucks' && l.refuses)));
  const stale = run.ran ? (page?.stale ?? null) : null;
  const [title, line] = HEADS[sheet];
  // A run with its cycles typed has its own to show, roads or none.
  const shown = set || ((sheet === 'result' || sheet === 'best') && !!page?.run);
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <RibbonGroup name="Show" slot="hauls-show-group">
            <RibbonRow>
              <span className="self-center" data-slot="hauls-sheets" data-on={sheet}>
                <Choice value={sheet} options={SHEETS} labels={SHEET_WORDS} onChange={showHaulsSheet} label="What the run's hauls came to, how close that is to the best, the roads, or how fast the trucks go on them" />
              </span>
            </RibbonRow>
          </RibbonGroup>,
          ribbonSlot,
        )}
      <div ref={root} className="flex flex-col gap-3" data-slot="hauls-page" data-sheet={sheet} data-read={page?.read ? 'yes' : 'no'} data-stale={stale ?? ''} data-roads={page?.roads.length ?? ''}>
        <div className="flex flex-wrap items-baseline gap-x-3">
          <h2 className="text-base font-bold">{title}</h2>
          <p className="text-muted-foreground">{line}</p>
        </div>
        {hauls.error && <p className="text-destructive">{hauls.error}</p>}
        {!set && <NoHauls view={view} held={held} />}
        {shown && (
          <>
            {said.length > 0 ? (
              <Banner slot="hauls-check">{said.map((l) => l.said).join(' ')}</Banner>
            ) : (
              stale && (
                <Banner
                  slot="hauls-changed"
                  action={
                    <PanelButton variant="default" disabled={!view.ready || run.running} onClick={() => void run.run()} data-slot="hauls-run">
                      {run.running ? 'Running…' : 'Run'}
                    </PanelButton>
                  }
                >
                  <b>Changed since the run:</b> {stale}.
                </Banner>
              )
            )}
            {sheet === 'result' && <Result view={view} page={page} ran={run.ran} old={!!stale || !view.ready} colours={colours} onPit={onPit} />}
            {sheet === 'best' && (page?.run?.units.length ? <AgainstTheBest view={view} old={!!stale || !view.ready} /> : <p data-slot="hauls-not-run">{run.ran ? 'Its run hauled nothing to a dump by truck.' : `${view.name} has not been run. Run it, at the top right, and its hauls can be set against the best.`}</p>)}
            {sheet === 'roads' && <Roads view={view} page={page} edit={edit} />}
            {sheet === 'speeds' && <Speeds view={view} edit={edit} />}
          </>
        )}
      </div>
    </>
  );
}

/** The strings of the project a road may be, by name, and those picked now. */
function useStrings() {
  const { summary, selection } = useWorkspace();
  return useMemo(() => {
    const strings = (summary?.objects ?? []).filter((o) => o.kind === 'string');
    const picked = new Set(selection);
    return { names: [...new Set(strings.map((o) => o.name))].sort((a, b) => a.localeCompare(b, 'en', { numeric: true })), picked: strings.filter((o) => picked.has(o.id)).map((o) => o.name) };
  }, [summary, selection]);
}

/** A scenario with no roads yet: both tables made with a road and made-up speeds to change, as one undo. */
function NoHauls({ view, held }: { view: ScheduleSetupView; held: BlendHeld }) {
  const { names, picked } = useStrings();
  const [typed, setTyped] = useState('');
  const roads = typed.trim() ? [typed.trim()] : picked;
  const trucks = partOf(view, 'trucks');
  const needs = !view.parts.some((p) => p.part === 'dumps' && p.id && !p.gone) ? 'dumps' : !trucks || trucks.rows.length === 0 ? 'trucks' : null;
  const start = () =>
    void held.asOne(async (run) => {
      for (const part of ['roads', 'speeds'] as const) if (!partOf(view, part)) await run('schedule.make_part', { schedule: view.id, part });
      const fresh = await scheduleSetup(view.id);
      const fill = async (part: 'roads' | 'speeds' | 'trucks', columns: readonly string[], next: (t: Rows) => string[][]) => {
        const t = partOf(fresh, part);
        if (!t) throw new Error(`No ${part} table was made`);
        const all = wide(t, columns);
        const rows = next({ ...all, rows: t.rows.map((r) => all.columns.map((_, i) => r[i] ?? '')) });
        await run('table.set_rows', { table: t.id, columns: all.columns.map((c) => c.name), rows });
      };
      await fill('roads', ROAD_COLUMNS, (t) => addRoads(t, roads));
      await fill('speeds', SPEED_COLUMNS, firstSpeeds);
      // A fleet with waste to carry needs its fixed minutes before a cycle can be worked out: only where it says none.
      await fill('trucks', [...TRUCK_COLUMNS, ...SET_COLUMNS], (t) =>
        fleetsOf(t).reduce((rows, f) => {
          const now = setTo({ ...t, rows }, f.name);
          return now.fixed || !f.waste ? rows : setFleet({ ...t, rows }, f.name, { ...FIRST_SET, ...(now.factor ? { 'site factor': now.factor } : {}) });
        }, t.rows),
      );
      showHaulsSheet('speeds');
      return `${view.name}'s hauls go by its roads`;
    });
  return (
    <BlendCard slot="hauls-none" title="No roads yet">
      <div className="flex flex-wrap items-center gap-3">
        <span className="max-w-[70ch] min-w-60 flex-1">
          Draw each haul road as a string and name it here. Every load's cycle time is then worked out: along the bench, by the quickest way through the roads, along the dump and back. It starts with made-up truck speeds and loading times, to change to your own.
        </span>
        {needs ? (
          <PanelButton onClick={() => focusPart(view.id, needs)} data-slot="hauls-needs" data-part={needs}>
            {needs === 'dumps' ? 'Set up dumps first' : 'Set up trucks first'}
          </PanelButton>
        ) : (
          <>
            <span className="w-56">
              <CellInput value={typed} onChange={setTyped} label="The first road" numeric={false} list="hauls-strings" placeholder={picked.length ? `${picked.length} picked on the pit` : 'A string, by name'} className="border-input" />
              <StringNames names={names} />
            </span>
            <PanelButton variant="default" disabled={roads.length === 0} onClick={start} data-slot="hauls-start">
              Set up hauls
            </PanelButton>
          </>
        )}
      </div>
    </BlendCard>
  );
}
const StringNames = ({ names }: { names: readonly string[] }) => (
  <datalist id="hauls-strings">
    {names.map((n) => (
      <option key={n} value={n} />
    ))}
  </datalist>
);

// ---- Result -----------------------------------------------------------------------------------------------------------

function Result({ view, page, ran, old, colours, onPit }: { view: ScheduleSetupView; page: HaulsPageView | null; ran: boolean; old: boolean; colours: BlendColours; onPit: (on: boolean) => void }) {
  const run = page?.run ?? null;
  if (!ran) return <p data-slot="hauls-not-run">{view.name} has not been run. Run it, at the top right, and what its hauls came to is here.</p>;
  if (!page) return <p className="text-muted-foreground">Reading its run…</p>;
  if (!run || run.units.length === 0) return <p data-slot="hauls-not-run">Its run hauled nothing to a dump by truck.</p>;
  return (
    <div className="flex flex-col gap-3" data-slot="hauls-result" data-old={old ? 'yes' : 'no'} data-end={run.end}>
      <p className={cn('max-w-[82ch] text-base', old && 'opacity-60')} data-slot="hauls-lead">
        <Words said={haulsLead(run)} />
      </p>
      <RouteCard view={view} run={run} old={old} colours={colours} onPit={onPit} />
      <div className={cn(old && 'opacity-60')}>
        <ByPeriod run={run} colours={colours} />
      </div>
    </div>
  );
}

/** The way one digger's load went on a day of the run: on the pit beside, from the side, and leg by leg. */
function RouteCard({ view, run, old, colours, onPit }: { view: ScheduleSetupView; run: HaulsRunView; old: boolean; colours: BlendColours; onPit: (on: boolean) => void }) {
  const { summary, viewportNow, frameLine } = useWorkspace();
  const pit = useSyncExternalStore(onHaulsSheet, haulOnPit);
  const ran = ranOf(summary?.objects ?? [], view.name);
  const key = ran ? `${ran.id}:${ran.revision}` : '';
  const days = Math.max(1, Math.ceil(run.end_hour / 24));
  const [unit, setUnit] = useState(run.units[0]);
  // The side's own date (0123, SS4), so the pit beside is dug and its dumps tipped as they were by then, and Play opens there too.
  const [hour, setHour] = useState(dateHour);
  const [got, setGot] = useState<HaulRouteView | null>(null);
  const [why, setWhy] = useState<string | null>(null);
  const who = run.units.includes(unit) ? unit : run.units[0];
  const at = Math.max(0, Math.min(hour, run.end_hour - 1e-3));
  const day = Math.min(Math.floor(at / 24), days - 1);
  useEffect(() => {
    if (old) return setGot(null);
    let live = true;
    // As the slider moves only where it stops is asked for.
    const soon = setTimeout(() => {
      // Again here: the timeline may not have been there to ask as it was picked.
      goToHour(at);
      scheduleHaulRoute(view.id, who, at)
        .then((v) => {
          if (!live) return;
          setGot(v);
          setWhy(null);
        })
        .catch((e) => {
          if (!live) return;
          setGot(null);
          setWhy(String(e));
        });
    }, 80);
    return () => {
      live = false;
      clearTimeout(soon);
    };
  }, [view.id, who, at, key, old]);

  // Drawn on the pit while it's shown there, and taken off as the page goes.
  const [x, y, z] = summary?.origin ?? [0, 0, 0];
  const way = useMemo(() => (got ? pointsOf(got) : []), [got]);
  const points = useMemo(() => way.map((p): Vec3 => [p[0] - x, p[1] - y, p[2] - z + 0.5]), [way, x, y, z]);
  const drawn = pit && points.length > 1;
  // As the side view below draws it.
  const colour = productColour(colours, 0);
  // The pit stays beside while a load is being asked for, so it doesn't come and go as the day is dragged.
  const open = pit && !old && !why;
  useEffect(() => onPit(open), [open, onPit]);
  useEffect(() => () => onPit(false), [onPit]);
  useEffect(() => {
    viewportNow()?.showRoute(drawn ? points.map((p) => new THREE.Vector3(...p)) : null, new THREE.Color(colour).getHex(), WAY_PX);
  }, [drawn, points, colour, viewportNow]);
  // Framed once each time the pit is opened, when its pane has its size; after that the view is the planner's.
  const framed = useRef(false);
  useEffect(() => {
    if (!open) framed.current = false;
    if (!open || !drawn || framed.current) return;
    const soon = setTimeout(() => {
      framed.current = true;
      frameLine(way);
    }, 200);
    return () => clearTimeout(soon);
  }, [open, drawn, way, frameLine]);
  useEffect(() => () => void viewportNow()?.showRoute(null), [viewportNow]);

  const date = dayOf(run.start, at);
  const pickDay = (d: number) => {
    setHour(24 * d + 12);
    goToHour(Math.min(24 * d + 12, run.end_hour - 1e-3));
  };
  const typed = got && typedWords(got);
  return (
    <BlendCard
      slot="hauls-route"
      title={`${who} on ${dayWords(date)}`}
      small={got && got.legs.length > 0 ? wayWords(got) : 'the load it was on'}
    >
      <div className="mb-2 flex flex-wrap items-center gap-3">
        {run.units.length > 1 && (
          <Select className="h-7" aria-label="The digger" value={who} onChange={(e) => setUnit(e.target.value)} data-slot="hauls-unit">
            {run.units.map((u) => (
              <option key={u}>{u}</option>
            ))}
          </Select>
        )}
        <input type="range" min={0} max={days - 1} value={day} onChange={(e) => pickDay(Number(e.target.value))} className="min-w-40 flex-1 accent-primary" aria-label="The day of the run" aria-valuetext={dayWords(date)} data-slot="hauls-day" />
        <span className="w-24 text-right tabular-nums">{dayWords(date)}</span>
        <TextButton onClick={() => showHaulOnPit(!pit)} title={pit ? 'Put the pit away' : 'Open the pit beside, with its way drawn on it'} data-slot="hauls-on-pit" data-on={pit ? 'yes' : 'no'}>
          {pit ? 'Hide the pit' : 'Show on the pit'}
        </TextButton>
        {drawn && (
          <TextButton onClick={() => frameLine(way)} title="Fit the view to the way it went" data-slot="hauls-zoom">
            Zoom to it
          </TextButton>
        )}
      </div>
      {old ? (
        <p className="text-muted-foreground">Run it again to see the way its loads go.</p>
      ) : why ? (
        <p className="text-warning" data-slot="hauls-why">{why}</p>
      ) : !got ? (
        <p className="text-muted-foreground">Reading…</p>
      ) : (
        <div className="flex flex-col gap-2" data-slot="hauls-route-body" data-unit={got.unit} data-at={got.at} data-cycle={got.cycle} data-legs={got.legs.length} data-points={points.length} data-drawn={drawn ? 'yes' : 'no'}>
          <p>
            <Words said={routeLead(got)} />
          </p>
          {typed && <p className="text-warning" data-slot="hauls-typed">{typed}</p>}
          {got.why && <p className="text-muted-foreground" data-slot="hauls-no-way">{got.why}</p>}
          {got.legs.length > 0 && (
            <>
              <FromTheSide legs={got.legs} colours={colours} />
              <Legs route={got} />
            </>
          )}
        </div>
      )}
    </BlendCard>
  );
}

/** The way there from the side: its level along its length, the heights stretched to be seen. */
function FromTheSide({ legs, colours }: { legs: HaulLegView[]; colours: BlendColours }) {
  const side = useMemo(() => sideOf(legs), [legs]);
  const [W, H, TOP, FOOT] = [600, 120, 26, 12];
  const [far, lows] = [side[side.length - 1]?.[0] || 1, side.map((p) => p[1])];
  const [lo, hi] = [Math.min(...lows), Math.max(...lows)];
  // A level haul is drawn level, not its few metres stretched to the whole height.
  const tall = Math.max(20, hi - lo);
  const line = side.map(([m, rl]) => `${((W * m) / far).toFixed(1)},${(TOP + (H - TOP - FOOT) * (1 - (rl - lo) / tall)).toFixed(1)}`);
  return (
    <figure className="m-0">
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" className="h-28 w-full" role="img" aria-label={`The way from the side, from RL ${fmt(side[0]?.[1] ?? 0)} to RL ${fmt(side[side.length - 1]?.[1] ?? 0)}; the legs below have the same`} data-slot="hauls-side" data-points={side.length}>
        <polygon points={`${line.join(' ')} ${W},${H} 0,${H}`} className="fill-muted" />
        <polyline points={line.join(' ')} fill="none" stroke={productColour(colours, 0)} strokeWidth={2} vectorEffect="non-scaling-stroke" />
      </svg>
      <figcaption className="flex justify-between text-muted-foreground tabular-nums">
        <span>Block, RL {fmt(side[0]?.[1] ?? 0)}</span>
        <span>heights stretched</span>
        <span>Dump, RL {fmt(side[side.length - 1]?.[1] ?? 0)}</span>
      </figcaption>
    </figure>
  );
}

function Legs({ route }: { route: HaulRouteView }) {
  const travel = travelOf(route);
  const minutes = (m: number | null) => (m === null ? '' : fmt(m, 2));
  const leg = (l: HaulLegView, k: string) => (
    <tr key={k} className="border-b border-border/60" data-slot="hauls-leg" data-cells={[l.on, l.road ?? '', l.metres, l.rise, l.loaded ?? '', l.empty ?? ''].join('|')}>
      <td className={TD}>{legWords(l)}</td>
      <td className={TDN}>{fmt(l.metres)}</td>
      <td className={TDN}>{fmt(l.rise)}</td>
      <td className={TDN}>{minutes(l.loaded)}</td>
      <td className={TDN}>{minutes(l.empty)}</td>
    </tr>
  );
  const one = (words: string, m: number, slot: string) => (
    <tr className="border-b border-border/60" data-slot={slot} data-minutes={m}>
      <td className={TD} colSpan={3}>
        {words}
      </td>
      <td className={TDN} colSpan={2}>
        {fmt(m, 2)}
      </td>
    </tr>
  );
  return (
    <div className="overflow-x-auto">
      <table className="w-full max-w-[44rem] text-xs">
        <thead>
          <tr className="border-b border-border">
            {['Leg', 'Metres', 'Climb, m', 'Loaded, min', 'Empty, min'].map((w, k) => (
              <th key={w} className={k ? THN : TH}>
                {w}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {route.legs.map((l, k) => leg(l, `there-${k}`))}
          {route.back.length > 0 && (
            <tr className="border-b border-border/60">
              <td className={cn(TD, 'font-semibold text-muted-foreground')} colSpan={5}>
                Back, another way
              </td>
            </tr>
          )}
          {route.back.map((l, k) => leg(l, `back-${k}`))}
          {one('Load, spot, tip and queue', route.fixed, 'hauls-fixed')}
          {route.worked !== null && Math.abs(route.factor - 1) > 1e-9 && one(`Set to the site, ÷ ${fmt(route.factor, 2)}`, route.worked - travel - route.fixed, 'hauls-factor')}
          {route.worked !== null && (
            <tr className="font-semibold" data-slot="hauls-cycle" data-minutes={route.worked}>
              <td className={TD} colSpan={3}>
                {route.typed === null ? 'A cycle' : 'A cycle, by the roads'}
              </td>
              <td className={TDN} colSpan={2}>
                {fmt(route.worked, 2)}
              </td>
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}

// ---- By period --------------------------------------------------------------------------------------------------------

type Shown = 'minutes' | 'climb' | 'hours' | 'table';
const SHOWN: Record<Shown, string> = { minutes: 'Minutes a cycle', climb: 'Climb', hours: 'Truck hours', table: 'Table' };
const UNITS: Record<Exclude<Shown, 'table'>, string> = { minutes: 'min', climb: 'm, block floor to dump top', hours: 'h' };
const ALL = '';

function ByPeriod({ run, colours }: { run: HaulsRunView; colours: BlendColours }) {
  const [shown, setShown] = useState<Shown>('minutes');
  const [unit, setUnit] = useState(ALL);
  const p = useMemo(() => haulPeriods(run), [run]);
  const at = run.units.indexOf(unit);
  const one = at < 0 ? null : at;
  const rows = useMemo(() => (p ? haulRows(p, one) : []), [p, one]);
  if (!p) return null;
  const known = rows.some((r) => r.climb !== null);
  const all = haulTotal(p, one);
  const cells = (r: HaulRow) => [r.loads > 0.05 ? fmt(r.loads) : '–', r.minutes === null ? '–' : fmt(r.minutes, 1), r.climb === null ? '–' : fmt(r.climb, 1), r.hours > 0.05 ? fmt(r.hours) : '–'];
  return (
    <BlendCard slot="hauls-by-period" title={`By ${p.what}`} small={shown === 'table' ? undefined : UNITS[shown]}>
      <div className="mb-2 flex flex-wrap items-center gap-3">
        <Choice value={shown} options={['minutes', 'climb', 'hours', 'table'] as const} labels={SHOWN} onChange={setShown} label="The average cycle, how far a load was lifted, the truck hours, or all of them as rows" />
        {run.units.length > 1 && (
          <Select className="h-7" aria-label="The diggers shown" value={one === null ? ALL : unit} onChange={(e) => setUnit(e.target.value)} data-slot="hauls-by-unit">
            <option value={ALL}>Every digger</option>
            {run.units.map((u) => (
              <option key={u}>{u}</option>
            ))}
          </Select>
        )}
      </div>
      {shown === 'table' ? (
        <div className="max-h-80 overflow-auto">
          <table className="w-full max-w-[44rem] text-xs">
            <thead>
              <tr className="border-b border-border">
                <th className={cn(TH, 'capitalize')}>{p.what}</th>
                {['Loads', 'Minutes a cycle', 'Climb, m', 'Truck hours'].map((w) => (
                  <th key={w} className={THN}>
                    {w}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {[...rows, { ...all, label: 'The run' }].map((r, k) => (
                <tr key={r.label} className={cn('border-b border-border/60 last:border-b-0', k === rows.length && 'font-semibold')} data-slot={k === rows.length ? 'hauls-total' : 'hauls-row'} data-cells={[r.loads, r.minutes ?? '', r.climb ?? '', r.hours].join('|')}>
                  <td className={TD}>{r.label}</td>
                  {cells(r).map((w, i) => (
                    <td key={i} className={TDN}>
                      {w}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : shown === 'climb' && !known ? (
        <p className="text-muted-foreground">Run it again to see how far its loads were lifted.</p>
      ) : (
        <Bars rows={rows} what={shown} colour={productColour(colours, 0)} />
      )}
    </BlendCard>
  );
}

function Bars({ rows, what, colour }: { rows: HaulRow[]; what: Exclude<Shown, 'table'>; colour: string }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const [muted, line] = [cssColour(box.current, '--muted-foreground', '#777'), cssColour(box.current, '--border', '#ddd')];
    const said = (r: HaulRow) => [`<b>${escaped(r.label)}</b>`, r.minutes === null ? 'No loads' : `${fmt(r.minutes, 1)} minutes a cycle`, ...(r.climb === null ? [] : [`lifted ${fmt(r.climb, 1)} m`]), `${fmt(r.loads)} loads, ${fmt(r.hours)} truck hours`].join('<br/>');
    chart.current.setOption(
      {
        animation: false,
        grid: { left: 52, right: 8, top: 10, bottom: 24 },
        tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' }, confine: true, formatter: (at: { dataIndex: number }[]) => (rows[at[0]?.dataIndex] ? said(rows[at[0].dataIndex]) : '') },
        xAxis: { type: 'category', data: rows.map((r) => r.label), axisTick: { show: false }, axisLine: { onZero: true, lineStyle: { color: line } }, axisLabel: { color: muted, fontSize: 12, hideOverlap: true } },
        yAxis: { type: 'value', splitNumber: 4, axisLabel: { color: muted, fontSize: 12, formatter: (x: number) => fmt(x) }, splitLine: { lineStyle: { color: line } } },
        series: [{ type: 'bar', name: what, data: rows.map((r) => r[what]), barMaxWidth: 46, barCategoryGap: '38%', itemStyle: { color: colour, borderRadius: [3, 3, 0, 0] } }],
      },
      { notMerge: true },
    );
  }, [rows, what, colour]);
  return <div ref={box} className="h-56 w-full" role="img" aria-label={`${SHOWN[what]} in each period; Table shows the same as rows`} data-slot="hauls-chart" data-what={what} data-periods={rows.length} />;
}

// ---- The roads --------------------------------------------------------------------------------------------------------

const NotOwn = ({ name }: { name: string }) => <p className="text-muted-foreground">{name}'s rows come from its run: edit them in its own tab.</p>;

function Roads({ view, page, edit }: { view: ScheduleSetupView; page: HaulsPageView | null; edit: PathEdit }) {
  const { names, picked } = useStrings();
  const t = partOf(view, 'roads');
  if (!t) return null;
  if (!t.own_rows) return <NotOwn name={t.name} />;
  const write = (next: (t: Rows) => string[][]) => void edit.write(t, (now) => next(wide({ ...t, rows: now }, ROAD_COLUMNS)), ROAD_COLUMNS);
  const used = t.rows.map((_, k) => cellOf(t, k, 'road').toLowerCase());
  const more = picked.filter((n) => !used.includes(n.toLowerCase()));
  const box = (row: number, column: string, placeholder: string, list?: string) => <Box value={cellOf(t, row, column)} label={`${column} of road ${row + 1}`} numeric={column === 'limit' || column === 'resistance'} placeholder={placeholder} list={list} onCommit={(w) => write((now) => setRow(now, row, { [column]: w }))} />;
  return (
    <BlendCard slot="hauls-roads" title="Roads" small="a truck takes the quickest way through those open that day" flush>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border">
            {['', 'Road, a string', 'Open from', 'Till', 'Limit, km/h', 'Rolling resistance, %', 'As it is drawn', ''].map((w, k) => (
              <th key={k} className={TH}>
                {w}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {t.rows.map((_, row) => {
            const its = roadWords(page?.roads ?? [], row);
            return (
              <tr key={row} className="border-b border-border/60 last:border-b-0" data-slot="hauls-road" data-row={row + 1} data-cells={ROAD_COLUMNS.map((c) => cellOf(t, row, c)).join('|')} data-said={its.said}>
                <td className="px-2 text-muted-foreground tabular-nums">{row + 1}</td>
                <td className="w-48 px-1 py-1">{box(row, 'road', 'a string, by name', 'hauls-strings')}</td>
                <td className="w-28 px-1 py-1" {...numberCell('roads', row, 'from', t)}>{box(row, 'from', 'the start')}</td>
                <td className="w-28 px-1 py-1" {...numberCell('roads', row, 'to', t)}>{box(row, 'to', 'the end')}</td>
                <td className="w-20 px-1 py-1" {...numberCell('roads', row, 'limit', t)}>{box(row, 'limit', 'none')}</td>
                <td className="w-20 px-1 py-1" {...numberCell('roads', row, 'resistance', t)}>{box(row, 'resistance', '0')}</td>
                <td className={cn('px-2 py-1', its.alone ? 'text-warning' : 'text-muted-foreground')}>{its.said}</td>
                <td className="px-1">
                  <TextButton tone="danger" title="Take this road out" onClick={() => write((now) => now.rows.filter((_, k) => k !== row))} data-slot="hauls-remove-road">
                    <X className="size-3" />
                  </TextButton>
                </td>
              </tr>
            );
          })}
          <tr data-slot="hauls-next-road">
            <td className="px-2 text-muted-foreground">
              <Plus className="size-3" />
            </td>
            <td className="w-48 px-1 py-1">
              <Box key={t.rows.length} value="" label="Another road" numeric={false} placeholder="another string" list="hauls-strings" onCommit={(w) => w && write((now) => addRoads(now, [w]))} />
            </td>
            <td colSpan={6} className="px-2 py-1">
              {more.length > 0 && (
                <PanelButton row onClick={() => write((now) => addRoads(now, more))} title={more.join(', ')} data-slot="hauls-add-picked">
                  <Plus className="size-3" /> The {more.length === 1 ? 'string' : `${fmt(more.length)} strings`} picked
                </PanelButton>
              )}
            </td>
          </tr>
        </tbody>
      </table>
      <StringNames names={names} />
      <p className="border-t border-border px-3 py-2 text-muted-foreground">
        Roads join where they cross, or where one ends within 20 m of another and 3 m of its level. A bench or a lift meets a road within 5 m of its own level. A road open twice has a row for each time. Rolling resistance slows a truck as that much more grade would.
      </p>
    </BlendCard>
  );
}

// ---- Truck speeds -----------------------------------------------------------------------------------------------------

function Speeds({ view, edit }: { view: ScheduleSetupView; edit: PathEdit }) {
  const t = partOf(view, 'speeds');
  const trucks = partOf(view, 'trucks');
  if (!t) return null;
  if (!t.own_rows) return <NotOwn name={t.name} />;
  const fleets = trucks ? fleetsOf(trucks) : [];
  const write = (next: (t: Rows) => string[][]) => void edit.write(t, (now) => next(wide({ ...t, rows: now }, SPEED_COLUMNS)), SPEED_COLUMNS);
  const box = (row: number, column: string) => <Box value={cellOf(t, row, column)} label={`${column} of speed ${row + 1}`} onCommit={(w) => write((now) => setRow(now, row, { [column]: w }))} />;
  return (
    <>
      <BlendCard slot="hauls-speeds" title="Speed by grade" small="km/h; uphill above zero, downhill below" flush>
        <table className="text-xs">
          <thead>
            <tr className="border-b border-border">
              {['Fleet', 'Grade, %', 'Loaded', 'Empty', ''].map((w, k) => (
                <th key={k} className={TH}>
                  {w}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {t.rows.map((_, row) => {
              const fleet = cellOf(t, row, 'fleet');
              return (
                <tr key={row} className="border-b border-border/60 last:border-b-0" data-slot="hauls-speed" data-cells={SPEED_COLUMNS.map((c) => cellOf(t, row, c)).join('|')}>
                  <td className="px-2 py-1">
                    <Select className="h-6 w-44" value={fleet} aria-label={`Fleet of speed ${row + 1}`} onChange={(e) => write((now) => setRow(now, row, { fleet: e.target.value }))}>
                      {[...new Set(['', fleet, ...fleets.map((f) => f.name)])].map((w) => (
                        <option key={w} value={w}>
                          {w || 'Any with none of its own'}
                        </option>
                      ))}
                    </Select>
                  </td>
                  <td className="w-24 px-1 py-1">{box(row, 'grade')}</td>
                  <td className="w-24 px-1 py-1" {...numberCell('speeds', row, 'loaded', t)}>{box(row, 'loaded')}</td>
                  <td className="w-24 px-1 py-1" {...numberCell('speeds', row, 'empty', t)}>{box(row, 'empty')}</td>
                  <td className="px-1">
                    <TextButton tone="danger" title="Take this grade out" onClick={() => write((now) => now.rows.filter((_, k) => k !== row))} data-slot="hauls-remove-speed">
                      <X className="size-3" />
                    </TextButton>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <div className="flex flex-wrap items-center gap-3 border-t border-border px-3 py-2">
          <PanelButton row onClick={() => write((now) => addSpeed(now, cellOf(t, t.rows.length - 1, 'fleet')))} title="A steeper grade, its speeds to change" data-slot="hauls-add-speed">
            <Plus className="size-3" /> Grade
          </PanelButton>
          <span className="min-w-60 flex-1 text-muted-foreground">Between two grades a truck's speed is between theirs; past the steepest, the steepest's.</span>
        </div>
      </BlendCard>
      {trucks && fleets.length > 0 && (
        <BlendCard slot="hauls-set" title="Set to the site" small="a cycle is (travel + fixed minutes) ÷ the site factor" flush>
          <table className="text-xs">
            <thead>
              <tr className="border-b border-border">
                {['Fleet', 'Fixed minutes', 'Site factor'].map((w) => (
                  <th key={w} className={TH}>
                    {w}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {fleets.map((f) => {
                const now = setTo(trucks, f.name);
                const rows = f.dates.map((d) => d.row);
                const cell = (column: string, value: string, placeholder: string) => (
                  <td className="w-32 px-2 py-1" {...numberCell('trucks', rowThatSays(trucks, rows, column), column, trucks)}>
                    <Box value={value} label={`${f.name}: ${column}`} placeholder={placeholder} onCommit={(w) => void edit.write(trucks, (all) => setFleet(wide({ ...trucks, rows: all }, SET_COLUMNS), f.name, { [column]: w }), [...SET_COLUMNS])} />
                  </td>
                );
                return (
                  <tr key={f.name} className="border-b border-border/60 last:border-b-0" data-slot="hauls-fleet" data-fleet={f.name} data-cells={[now.fixed, now.factor].join('|')}>
                    <td className={TD}>{f.name}</td>
                    {cell('fixed minutes', now.fixed, 'none')}
                    {cell('site factor', now.factor, '1')}
                  </tr>
                );
              })}
            </tbody>
          </table>
          <div className="flex flex-wrap items-center gap-3 border-t border-border px-3 py-2">
            <span className="min-w-60 flex-1 text-muted-foreground">Fixed minutes are loading, spotting, tipping and queueing. The factor sets the worked-out times to what your dispatch system records: 0.85 makes each one 18 % longer. A typed cycle time is used as typed.</span>
            <PanelButton
              onClick={() => {
                showTrucksSheet('cycles');
                focusPart(view.id, 'trucks');
              }}
            >
              Show the typed times
            </PanelButton>
          </div>
        </BlendCard>
      )}
    </>
  );
}
