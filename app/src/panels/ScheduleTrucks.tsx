/**
 * The Trucks page (decision 0136, TH2; agreed on its picture, 28 December): the trucks a scenario's schedule wanted, had and
 * was short of, what each digger's hours went on and its coal against no limit; its fleets, the fewest trucks one can hold
 * the whole way, and who loads them; and the cycle times, with the blocks that have none. `useTrucks` reads what the page
 * shows beside its tables and says whether the run is still what's set, for the tab's mark. No limit and the steady
 * numbers are worked out beside the app and kept for this session; nothing here is written but by an edit.
 */
import { BarChart, LineChart } from 'echarts/charts';
import * as echarts from 'echarts/core';
import { Plus, Truck, X } from 'lucide-react';
import { type ReactNode, useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { type NoLimitView, type ScheduleResultsView, type ScheduleSetupView, scheduleNoLimit, scheduleSetup, scheduleSteadyTrucks, scheduleTrucksPage, type SetupTableView, type SteadyTrucks, type TrucksPageView } from '@/bridge';
import { Choice, PanelButton, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { focusPart, publishTrucks } from '@/workspace/scheduleSide';
import { onTrucksSheet, showTrucksSheet, type TrucksSheet, trucksSheet } from '@/workspace/trucksSheet';
import { cssColour } from './AnalyseView';
import { alike, BlendCard, Box, escaped, partOf, Seconds, Swatch, TD, TDN, TH, THN, wide } from './blendKit';
import { fmt, numbered } from './format';
import { Kept, type Worked } from './kept';
import type { BlendHeld } from './ScheduleBlend';
import type { PathEdit } from './SchedulePath';
import { useChart } from './ScheduleResults';
import { ranOf } from './scheduleRan';
import { RibbonGroup, RibbonRow } from './TableRibbon';
import { TryFleet } from './TrucksTry';
import { numberCell } from './caseSums';
import {
  addCycle,
  addDate,
  addFleet,
  calendarWords,
  changedWords,
  coalAgainst,
  CYCLE_COLUMNS,
  fewestIn,
  fitsWords,
  type FleetSheet,
  fleetsOf,
  holdSteady,
  hoursRows,
  KIND_WORD,
  leadWords,
  leftOut,
  missingWords,
  placesFor,
  removeFleet,
  type Rows,
  type Said,
  setFleet,
  setNumber,
  setRow,
  type SoFar,
  sixWords,
  steadyLine,
  steadyNumber,
  triedWords,
  TRUCK_COLUMNS,
  type TruckKind,
  truckPeriods,
  type TruckRow,
  truckRows,
  type Within,
  WITHINS,
} from './truckSums';

echarts.use([BarChart, LineChart]);

const SHEETS: readonly TrucksSheet[] = ['result', 'fleets', 'cycles'];
const SHEET_WORDS: Record<TrucksSheet, string> = { result: 'Result', fleets: 'Fleets', cycles: 'Cycle times' };
const HEADS: Record<TrucksSheet, [string, string]> = {
  result: ['Trucks', 'what the schedule wanted, what there was, and who waited'],
  fleets: ['Fleets', 'how many trucks, when, and who loads them'],
  cycles: ['Cycle times', 'how long a truck takes, there and back'],
};
type Share = 'soonest' | 'evenly';
const SHARES: readonly Share[] = ['soonest', 'evenly'];

// ---- What the page reads, kept ----------------------------------------------------------------------------------------

export interface TrucksHeld {
  /** None until it's read, or for a scenario with no trucks tables. */
  page: TrucksPageView | null;
  error: string | null;
}

/** What the Trucks page shows beside its tables, read as the scenario changes; its tab's mark says a run is old. */
export function useTrucks(view: ScheduleSetupView | null): TrucksHeld {
  const [held, setHeld] = useState<{ of: string; page: TrucksPageView | null; error: string | null }>({ of: '', page: null, error: null });
  const id = view?.id ?? '';
  const has = !!view && (!!partOf(view, 'trucks') || !!partOf(view, 'cycles'));
  useEffect(() => {
    if (!id || !has) {
      setHeld({ of: id, page: null, error: null });
      if (id) publishTrucks({ id, old: null });
      return;
    }
    let live = true;
    scheduleTrucksPage(id)
      .then((page) => {
        if (!live) return;
        setHeld({ of: id, page, error: null });
        publishTrucks({ id, old: page.stale });
      })
      .catch((e) => live && setHeld({ of: id, page: null, error: String(e) }));
    return () => {
      live = false;
    };
  }, [id, has, view?.generation, view?.logged]);
  return held.of === id ? held : { page: null, error: null };
}

const noLimits = new Kept<NoLimitView>();
const steadies = new Kept<SteadyTrucks>();

/** The schedule with no limit a run is held against: worked out once a run, while the run is still what's set. */
function useNoLimit(view: ScheduleSetupView, wanted: boolean, stale: boolean): Worked<NoLimitView> | null {
  const { summary } = useWorkspace();
  const ran = ranOf(summary?.objects ?? [], view.name);
  const key = ran ? `${ran.id}:${ran.revision}` : '';
  const h = useSyncExternalStore(noLimits.listen, () => noLimits.get(view.id));
  const due = wanted && !stale && view.ready && !!key && h?.key !== key && (h?.since ?? null) === null;
  useEffect(() => {
    if (due) void noLimits.ask(view.id, key, () => scheduleNoLimit(view.id));
  }, [due, key, view.id]);
  return h && h.key === key ? h : null;
}

/** What a fleet held at one number is worked from, by revision: all but the fleet's own number, which it doesn't turn on. */
function useFleetReads(view: ScheduleSetupView, fleet: FleetSheet): string {
  const { summary } = useWorkspace();
  const objects = summary?.objects ?? [];
  const trucks = partOf(view, 'trucks');
  const ids = new Set([view.table?.id, ...view.parts.filter((p) => !['trucks', 'periods', 'fields', 'products', 'prices', 'feed', 'plant', 'stockpiles', 'washability', 'surface'].includes(p.part)).map((p) => p.id)]);
  const reads = objects.filter((o) => ids.has(o.id) || o.kind === 'parameter_table').map((o) => `${o.id}:${o.revision}`);
  const others = trucks ? fleetsOf(wide(trucks, TRUCK_COLUMNS)).map((f) => (alike(f.name, fleet.name) ? { ...f, dates: [] } : f)) : [];
  return `${reads.join()}|${JSON.stringify(others)}`;
}

/** Slower than this, the steady numbers are looked for when asked, not after every edit. */
const QUICK_MS = 1_500;
const DAYS = WITHINS.map(Number);
/** A fleet's steady numbers, each way of sharing: found by themselves on a scenario it's quick on. */
function useSteady(view: ScheduleSetupView, fleet: FleetSheet, share: Share) {
  const key = useFleetReads(view, fleet);
  const set = setNumber(fleet);
  const of = (s: Share) => `${view.id}|${fleet.name.toLowerCase()}|${s}`;
  const soonest = useSyncExternalStore(steadies.listen, () => steadies.get(of('soonest')));
  const evenly = useSyncExternalStore(steadies.listen, () => steadies.get(of('evenly')));
  const held = { soonest, evenly };
  const old = (h: Worked<SteadyTrucks> | null) => !h || h.key !== key;
  const missing = (h: Worked<SteadyTrucks> | null) => leftOut(h?.got ?? null, set);
  const busy = [soonest, evenly].find((h) => (h?.since ?? null) !== null) ?? null;
  const slow = [soonest, evenly].some((h) => (h?.got?.ms ?? 0) > QUICK_MS);
  // The way it's set first, then the other to hold it against.
  const order: Share[] = [share, share === 'soonest' ? 'evenly' : 'soonest'];
  const next = busy || !view.ready ? null : (order.find((s) => old(held[s]) || (missing(held[s]) && !slow)) ?? null);
  const find = (s: Share) => steadies.ask(of(s), key, () => scheduleSteadyTrucks(view.id, fleet.name, s, DAYS, set === null || set < 1 ? [] : [set]));
  // Looked for on a slow one when asked: both ways then, one after the other.
  const [asked, setAsked] = useState('');
  const go = next !== null && (!slow || asked === key);
  useEffect(() => {
    if (go && next) void find(next);
  }, [go, next, key, set]);
  return { held, old: { soonest: old(soonest), evenly: old(evenly) }, busy, waits: next !== null && !go, find: () => setAsked(key) };
}

// ---- The look ---------------------------------------------------------------------------------------------------------

interface Colours {
  used: string;
  short: string;
  deadhead: string;
  idle: string;
}
const LIGHT: Colours = { used: '#1f5fa8', short: '#e39a2d', deadhead: '#8b93a0', idle: '#dfe3e8' };
const DARK: Colours = { used: '#5b9bdc', short: '#c98222', deadhead: '#7a828e', idle: '#3b4048' };
function useLook(): [(el: HTMLElement | null) => void, Colours] {
  const [dark, setDark] = useState(false);
  return [(el) => el && setDark(!!el.closest('.dark')), dark ? DARK : LIGHT];
}
export const Words = ({ said }: { said: Said }) => (
  <>
    {said.map((s, k) => (s.strong ? <b key={k}>{s.words}</b> : <span key={k}>{s.words}</span>))}
  </>
);
export const Line = ({ dashed, colour }: { dashed?: boolean; colour?: string }) => <i className={cn('mr-1.5 inline-block w-4 border-t-2 align-middle', dashed && 'border-dashed', !colour && (dashed ? 'border-muted-foreground' : 'border-foreground'))} style={colour ? { borderColor: colour } : undefined} />;
export const Key = ({ children }: { children: ReactNode }) => <span className="flex flex-wrap items-center gap-x-3">{children}</span>;
export function Banner({ slot, children, action }: { slot: string; children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-md bg-warning/15 px-3 py-2 text-warning" role="status" data-slot={slot}>
      <span className="min-w-60 flex-1">{children}</span>
      {action}
    </div>
  );
}

// ---- The page ---------------------------------------------------------------------------------------------------------

export interface TrucksRun {
  results: { view: ScheduleResultsView | null | undefined; error: string | null };
  ran: boolean;
  running: boolean;
  run: () => Promise<void>;
}

/** The units and classes a cycles row or a fleet may name. */
export interface TrucksUnit {
  name: string;
  cls: string;
}

export function TrucksPage({ view, units, held, trucks, edit, run, ribbonSlot }: { view: ScheduleSetupView; units: TrucksUnit[]; held: BlendHeld; trucks: TrucksHeld; edit: PathEdit; run: TrucksRun; ribbonSlot: HTMLElement | null }) {
  const sheet = useSyncExternalStore(onTrucksSheet, trucksSheet);
  const [root, colours] = useLook();
  const page = trucks.page;
  const r = run.results.view && run.results.view.id === view.id ? run.results.view : null;
  const changed = changedWords(view, r?.trucks ?? null, run.ran ? (page?.stale ?? null) : null, partOf(view, 'trucks')?.name ?? '');
  const missing = page?.missing ?? [];
  const stops = view.truck_limit && missing.length > 0;
  const set = partOf(view, 'trucks') && partOf(view, 'cycles');
  const said = view.check.filter((l) => (l.part === 'trucks' || l.part === 'cycles') && !l.ok);
  const [title, line] = HEADS[sheet];
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonGroup name="Truck limit" slot="trucks-limit-group">
              <RibbonRow>
                <span className="self-center" data-slot="trucks-limit" data-on={view.truck_limit ? 'on' : 'off'}>
                  <Choice value={view.truck_limit ? 'on' : 'off'} options={['off', 'on'] as const} labels={{ off: 'Off', on: 'On' }} onChange={(w) => (w === 'on') !== view.truck_limit && void edit.run('schedule.set', { schedule: view.id, truck_limit: w === 'on' })} label="On: diggers short of trucks wait, and what follows waits for them. Off: every digger has a truck when it needs one, and those it wants are counted" />
                </span>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Show" slot="trucks-show-group">
              <RibbonRow>
                <span className="self-center" data-slot="trucks-sheets" data-on={sheet}>
                  <Choice value={sheet} options={SHEETS} labels={SHEET_WORDS} onChange={showTrucksSheet} label="What the schedule wanted and who waited, how many trucks there are and who loads them, or how long a truck takes" />
                </span>
              </RibbonRow>
            </RibbonGroup>
          </>,
          ribbonSlot,
        )}
      <div ref={root} className="flex flex-col gap-3" data-slot="trucks-page" data-sheet={sheet} data-limit={view.truck_limit ? 'on' : 'off'} data-read={page?.read ? 'yes' : 'no'} data-missing={missing.reduce((a, m) => a + m.blocks, 0)} data-changed={changed.join('; ')}>
        <div className="flex flex-wrap items-baseline gap-x-3">
          <h2 className="text-sm font-bold">{title}</h2>
          <p className="text-muted-foreground">{line}</p>
        </div>
        {trucks.error && <p className="text-destructive">{trucks.error}</p>}
        {!set ? (
          <NoTrucks view={view} held={held} />
        ) : (
          <>
            {stops ? (
              <Banner slot="trucks-stops" action={sheet !== 'cycles' && <PanelButton onClick={() => showTrucksSheet('cycles')}>Show the cycle times</PanelButton>}>
                <b>It can't run with the limit on.</b> {missing.map(missingWords).join(' ')}
              </Banner>
            ) : said.length > 0 && !(missing.length > 0 && page?.read) ? (
              <Banner slot="trucks-check">{said.map((l) => l.said).join(' ')}</Banner>
            ) : (
              changed.length > 0 && (
                <Banner
                  slot="trucks-changed"
                  action={
                    <PanelButton variant="default" disabled={!view.ready || run.running} onClick={() => void run.run()} data-slot="trucks-run">
                      {run.running ? 'Running…' : 'Run'}
                    </PanelButton>
                  }
                >
                  <b>Changed since the run:</b> {changed.join('; ')}.
                </Banner>
              )
            )}
            {sheet === 'result' && <Result view={view} page={page} r={r} run={run} old={changed.length > 0 || stops} colours={colours} />}
            {sheet === 'fleets' && <Fleets view={view} page={page} held={held} edit={edit} colours={colours} />}
            {sheet === 'cycles' && <Cycles view={view} units={units} page={page} edit={edit} />}
          </>
        )}
      </div>
    </>
  );
}

/** A scenario with no trucks yet: both tables made as one undo, the first fleet with them. */
function NoTrucks({ view, held }: { view: ScheduleSetupView; held: BlendHeld }) {
  const start = () =>
    void held.asOne(async (run) => {
      for (const part of ['trucks', 'cycles'] as const) if (!partOf(view, part)) await run('schedule.make_part', { schedule: view.id, part });
      const fresh = partOf(await scheduleSetup(view.id), 'trucks');
      if (!fresh) throw new Error('No Trucks table was made');
      if (fresh.rows.length === 0) {
        const t = wide(fresh, TRUCK_COLUMNS);
        await run('table.set_rows', { table: fresh.id, columns: t.columns.map((c) => c.name), rows: addFleet(t, firstCalendar(view)) });
      }
      showTrucksSheet('fleets');
      return `${view.name} has trucks to fill in`;
    });
  return (
    <BlendCard slot="trucks-none" title="No trucks yet">
      <div className="flex flex-wrap items-center gap-3">
        <span className="max-w-[70ch] min-w-60 flex-1">Say how many trucks there are and how long a cycle takes, and the schedule counts what it wants. Turn the limit on, and diggers short of trucks wait.</span>
        <PanelButton variant="default" onClick={start} data-slot="trucks-start">
          <Truck className="size-3.5" /> Set up trucks
        </PanelButton>
      </div>
    </BlendCard>
  );
}

// ---- Result -----------------------------------------------------------------------------------------------------------

function Result({ view, page, r, run, old, colours }: { view: ScheduleSetupView; page: TrucksPageView | null; r: ScheduleResultsView | null; run: TrucksRun; old: boolean; colours: Colours }) {
  const [fleet, setFleetAt] = useState(0);
  const limited = !!r?.trucks?.limited;
  const none = useNoLimit(view, limited, old);
  const periods = useMemo(() => (r ? truckPeriods(r.periods) : null), [r]);
  const loading = page?.loading ?? [];
  const coal = useMemo(() => (r && none?.got ? coalAgainst(r, none.got, loading) : null), [r, none?.got, page]);
  if (!run.ran) return <p data-slot="trucks-not-run">{view.name} has not been run. Run it, at the top right, and what its trucks came to is here.</p>;
  if (run.results.error) return <p className="text-destructive">{run.results.error}</p>;
  if (!r) return <p className="text-muted-foreground">Reading its run…</p>;
  const missing = page?.missing ?? [];
  if (!r.trucks || !periods)
    return (
      <div className={cn('flex flex-col gap-3', old && 'opacity-60')} data-slot="trucks-not-counted">
        <p className="max-w-[78ch] text-sm">
          <Words said={[{ words: 'It finishes on ' }, { words: new Date(`${r.end.slice(0, 10)}T00:00:00Z`).toLocaleDateString('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }), strong: true }, { words: missing.length ? ". Its trucks aren't counted, as some blocks have no cycle time and a part count would read low." : ". Its trucks weren't counted: run it again now it has some." }]} />
        </p>
        {missing.length > 0 && !view.truck_limit && (
          <Banner slot="trucks-missing" action={<PanelButton onClick={() => showTrucksSheet('cycles')}>Show the cycle times</PanelButton>}>
            {missing.map(missingWords).join(' ')}
          </Banner>
        )}
      </div>
    );
  const at = Math.min(fleet, r.trucks.fleets.length - 1);
  const rows = truckRows(periods, at, limited);
  const kind = KIND_WORD[periods.what as TruckKind];
  const n = steadyNumber(rows);
  const lead = leadWords(r, at, periods, limited ? (none?.got ?? null) : null);
  return (
    <div className={cn('flex flex-col gap-3', old && 'opacity-60')} data-slot="trucks-result" data-old={old ? 'yes' : 'no'} data-limited={limited ? 'yes' : 'no'} data-end={r.end} data-steady={n ?? ''} data-free={none?.got?.end ?? ''} data-lead={lead.map((s) => s.words).join('')}>
      <p className="max-w-[82ch] text-sm">
        <Words said={lead} />
        {limited && !none?.got && <span className="text-muted-foreground"> {none?.refused ? `No limit couldn't be worked out: ${none.refused}` : old ? 'Run it again to hold it against no limit.' : 'Working out no limit…'}</span>}
      </p>
      <TrucksCard rows={rows} limited={limited} title={`${r.trucks.fleets.length > 1 ? `${r.trucks.fleets[at]} by` : 'Trucks by'} ${kind}, ${!limited ? 'no limit' : n === null ? 'held to what there are' : `${fmt(n, Number.isInteger(n) ? 0 : 1)} held steady`}`} kind={kind} colours={colours} pick={r.trucks.fleets.length > 1 && <Choice value={String(at)} options={r.trucks.fleets.map((_, k) => String(k))} labels={Object.fromEntries(r.trucks.fleets.map((f, k) => [String(k), f]))} onChange={(k) => setFleetAt(Number(k))} label="The fleet shown" />} />
      <div className="grid items-start gap-3" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(min(100%, 24rem), 1fr))' }}>
        <HoursCard rows={hoursRows(r, periods, loading)} colours={colours} />
        {coal && <CoalCard {...coal} start={r.start} colours={colours} />}
      </div>
    </div>
  );
}

function TrucksCard({ rows, limited, title, kind, colours, pick }: { rows: TruckRow[]; limited: boolean; title: string; kind: string; colours: Colours; pick: ReactNode }) {
  const [as, setAs] = useState<'chart' | 'table'>('chart');
  return (
    <BlendCard
      slot="trucks-by-period"
      title={title}
      small={
        <Key>
          <span>
            <Swatch colour={colours.used} />
            {limited ? 'used' : 'wanted, and there'}
          </span>
          <span>
            <Swatch colour={colours.short} />
            short
          </span>
          <span>
            <Line />
            there
          </span>
        </Key>
      }
    >
      <div className="mb-2 flex flex-wrap gap-3">
        <Choice value={as} options={['chart', 'table'] as const} labels={{ chart: 'Chart', table: 'Table' }} onChange={setAs} label="The trucks as bars or as rows" />
        {pick}
      </div>
      {as === 'chart' ? (
        <TruckBars rows={rows} colours={colours} />
      ) : (
        <div className="max-h-96 overflow-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-border">
                <th className={cn(TH, 'capitalize')}>{kind}</th>
                {['Wanted', 'There', 'Used', 'Short', 'Truck hours used', 'of'].map((w) => (
                  <th key={w} className={THN}>
                    {w}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((x) => (
                <tr key={x.label} className="border-b border-border/60 last:border-b-0" data-slot="trucks-row" data-cells={[x.wanted, x.there, x.used, x.short, x.usedHours, x.thereHours].join('|')}>
                  <td className={TD}>{x.label}</td>
                  {[x.wanted, x.there, x.used, x.short].map((v, k) => (
                    <td key={k} className={TDN}>
                      {fmt(v, 1)}
                    </td>
                  ))}
                  <td className={TDN}>{fmt(x.usedHours)}</td>
                  <td className={TDN}>{fmt(x.thereHours)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </BlendCard>
  );
}

/** A bar a period, used then short on it, under a line of how many there were. */
function TruckBars({ rows, colours }: { rows: TruckRow[]; colours: Colours }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const el = box.current;
    const [muted, line, ink, card] = [cssColour(el, '--muted-foreground', '#777'), cssColour(el, '--border', '#ddd'), cssColour(el, '--foreground', '#111'), cssColour(el, '--background', '#fff')];
    chart.current.setOption(
      {
        animation: false,
        grid: { left: 40, right: 8, top: 10, bottom: 24 },
        tooltip: {
          trigger: 'axis',
          axisPointer: { type: 'shadow' },
          confine: true,
          formatter: (at: { dataIndex: number }[]) => {
            const x = rows[at[0]?.dataIndex];
            return x ? [`<b>${escaped(x.label)}</b>`, `${fmt(x.wanted, 1)} trucks wanted, ${fmt(x.there, 1)} there`, `${fmt(x.used, 1)} used, ${fmt(x.short, 1)} short`, `${fmt(x.usedHours)} truck hours of ${fmt(x.thereHours)}`].join('<br/>') : '';
          },
        },
        xAxis: [
          { type: 'category', data: rows.map((x) => x.label), axisTick: { show: false }, axisLine: { lineStyle: { color: line } }, axisLabel: { color: muted, fontSize: 11, hideOverlap: true } },
          { type: 'value', min: 0, max: Math.max(1, rows.length), show: false, axisPointer: { show: false } },
        ],
        yAxis: { type: 'value', min: 0, splitNumber: 4, axisLabel: { color: muted, fontSize: 11 }, splitLine: { lineStyle: { color: line } } },
        series: [
          { type: 'bar', stack: 'wanted', name: 'used', data: rows.map((x) => x.used), barMaxWidth: 46, barCategoryGap: '38%', itemStyle: { color: colours.used } },
          { type: 'bar', stack: 'wanted', name: 'short', data: rows.map((x) => (x.short > 0.05 ? x.short : 0)), barMaxWidth: 46, itemStyle: { color: colours.short, borderRadius: [3, 3, 0, 0], borderColor: card, borderWidth: 1 } },
          { type: 'line', name: 'there', xAxisIndex: 1, silent: true, symbol: 'none', tooltip: { show: false }, data: rows.flatMap((x, k) => [[k, x.there], [k + 1, x.there]]), lineStyle: { color: ink, width: 2.5 } },
        ],
      },
      { notMerge: true },
    );
  }, [rows, colours]);
  return <div ref={box} className="h-60 w-full" role="img" aria-label="Trucks used, short and there in each period; Table shows the same as rows" data-slot="trucks-chart" data-periods={rows.length} />;
}

function HoursCard({ rows, colours }: { rows: ReturnType<typeof hoursRows>; colours: Colours }) {
  return (
    <BlendCard
      slot="trucks-hours"
      title="What each digger's hours went on"
      small={
        <Key>
          <span>
            <Swatch colour={colours.used} />
            digging
          </span>
          <span>
            <Swatch colour={colours.short} />
            waiting for trucks
          </span>
          {rows.some((x) => x.deadhead > 0.5) && (
            <span>
              <Swatch colour={colours.deadhead} />
              deadhead
            </span>
          )}
          <span>
            <Swatch colour={colours.idle} />
            no block to dig
          </span>
        </Key>
      }
    >
      <div className="grid grid-cols-[auto_minmax(5rem,1fr)_auto] items-center gap-x-3 gap-y-2">
        {rows.map((x) => {
          const all = Math.max(1e-9, x.digging + x.waiting + x.deadhead + x.idle);
          const part = (hours: number, colour: string) => hours > 0.5 && <i className="block h-full" style={{ width: `${(100 * hours) / all}%`, background: colour }} />;
          return [
            <b key={`${x.unit}-n`}>{x.unit}</b>,
            <span key={`${x.unit}-b`} className="flex h-4 gap-0.5 overflow-hidden rounded-sm" title={`${fmt(x.digging)} h digging\n${fmt(x.waiting)} h waiting for trucks\n${x.deadhead > 0.5 ? `${fmt(x.deadhead)} h walking deadheads\n` : ''}${fmt(x.idle)} h with no block to dig`} data-slot="trucks-unit-hours" data-unit={x.unit} data-hours={[x.digging, x.waiting, x.deadhead, x.idle].join('|')}>
              {part(x.digging, colours.used)}
              {part(x.waiting, colours.short)}
              {part(x.deadhead, colours.deadhead)}
              {part(x.idle, colours.idle)}
            </span>,
            <span key={`${x.unit}-s`} className="text-muted-foreground tabular-nums">
              {x.waiting > 0.5 && <b className="text-foreground">{fmt(x.waiting)} h waiting </b>}
              {x.waiting > 0.5 ? `(${x.said})` : x.said}
            </span>,
          ];
        })}
      </div>
    </BlendCard>
  );
}

function CoalCard({ run, free, six, months, start, colours }: { run: SoFar; free: SoFar; six: [number, number]; months: number; start: string; colours: Colours }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const el = box.current;
    const [muted, line] = [cssColour(el, '--muted-foreground', '#777'), cssColour(el, '--border', '#ddd')];
    const from = Date.parse(`${start.slice(0, 10)}T00:00:00Z`);
    const at = (v: SoFar) => v.map(([h, t]) => [from + h * 3_600_000, t / 1e6]);
    // What was dug by a date, along the straight between two months' ends.
    const by = (v: SoFar, h: number) => {
      const k = v.findIndex((p) => p[0] >= h);
      if (k < 0) return v[v.length - 1][1];
      if (k === 0) return 0;
      const [a, b] = [v[k - 1], v[k]];
      return b[0] > a[0] ? a[1] + ((b[1] - a[1]) * (h - a[0])) / (b[0] - a[0]) : b[1];
    };
    chart.current.setOption(
      {
        animation: false,
        useUTC: true,
        grid: { left: 40, right: 12, top: 10, bottom: 24 },
        tooltip: {
          trigger: 'axis',
          confine: true,
          formatter: (p: { value: [number, number] }[]) => {
            const t = p[0]?.value[0];
            if (t === undefined) return '';
            const h = (t - from) / 3_600_000;
            return [`<b>By ${new Date(t).toLocaleDateString('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })}</b>`, `These trucks ${fmt(by(run, h) / 1e6, 2)} Mt`, `No limit ${fmt(by(free, h) / 1e6, 2)} Mt`].join('<br/>');
          },
        },
        xAxis: { type: 'time', axisTick: { show: false }, axisLine: { lineStyle: { color: line } }, axisLabel: { color: muted, fontSize: 11, hideOverlap: true } },
        yAxis: { type: 'value', min: 0, splitNumber: 4, axisLabel: { color: muted, fontSize: 11 }, splitLine: { lineStyle: { color: line } } },
        series: [
          { type: 'line', name: 'No limit', data: at(free), symbol: 'none', lineStyle: { color: muted, width: 2, type: 'dashed' }, itemStyle: { color: muted } },
          { type: 'line', name: 'These trucks', data: at(run), symbol: 'none', lineStyle: { color: colours.used, width: 2.5 }, itemStyle: { color: colours.used } },
        ],
      },
      { notMerge: true },
    );
  }, [run, free, start, colours]);
  return (
    <BlendCard
      slot="trucks-coal"
      title="Coal so far, Mt"
      small={
        <Key>
          <span>
            <Line colour={colours.used} />
            these trucks
          </span>
          <span>
            <Line dashed />
            no limit
          </span>
        </Key>
      }
    >
      <div ref={box} className="h-48 w-full" role="img" aria-label="Coal dug so far, with these trucks and with no limit" data-slot="trucks-coal-chart" />
      <p className="mt-2 text-muted-foreground" data-slot="trucks-six" data-six={six.join('|')}>
        In the first {months} month{months === 1 ? '' : 's'}: <Words said={sixWords(six)} />.
      </p>
    </BlendCard>
  );
}

// ---- Fleets -----------------------------------------------------------------------------------------------------------

const firstCalendar = (view: ScheduleSetupView) => {
  const t = partOf(view, 'calendars');
  const names = t ? [...new Set(t.rows.map((r) => (r[t.columns.findIndex((c) => alike(c.name, 'calendar'))] ?? '').trim()).filter(Boolean))] : [];
  return names.find((n) => /truck/i.test(n)) ?? names[0] ?? '';
};
/** A cell of a setup table by its row (from 0), its column added where the table hasn't it. */
const setCell = (edit: PathEdit, t: SetupTableView, row: number, column: string, value: string) => void edit.write(t, (rows) => setRow(wide({ ...t, rows }, [column]), row, { [column]: value }), [column]);
export const cellOf = (t: SetupTableView, row: number, name: string) => (t.rows[row]?.[t.columns.findIndex((c) => alike(c.name, name))] ?? '').trim();

function Fleets({ view, page, held, edit, colours }: { view: ScheduleSetupView; page: TrucksPageView | null; held: BlendHeld; edit: PathEdit; colours: Colours }) {
  const t = partOf(view, 'trucks');
  const [at, setAt] = useState(0);
  if (!t) return null;
  if (!t.own_rows) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  const rows = wide(t, TRUCK_COLUMNS);
  const fleets = fleetsOf(rows);
  const write = (next: (t: Rows) => string[][]) => void edit.write(t, (now) => next(wide({ ...t, rows: now }, TRUCK_COLUMNS)), TRUCK_COLUMNS);
  const shown = fleets[Math.min(at, fleets.length - 1)];
  const loads = (f: FleetSheet) => (page?.loading ?? []).some((l) => l.fleet !== null && alike(l.fleet, f.name));
  return (
    <>
      {shown && page?.read && fleets.some(loads) && (
        <>
          <SteadyCard key={shown.name} view={view} fleet={shown} edit={edit} colours={colours} onUse={(n) => write((now) => holdSteady(now, fleetsOf(now).find((f) => alike(f.name, shown.name)) ?? shown, n))} pick={fleets.length > 1 && <Choice value={shown.name} options={fleets.map((f) => f.name)} onChange={(name) => setAt(fleets.findIndex((f) => f.name === name))} label="The fleet to find a number for; the others limit it as they're set" />} />
          <TryCard key={`try-${view.id}-${shown.name}`} view={view} fleet={shown} colours={colours} />
        </>
      )}
      {fleets.map((f) => (
        <FleetCard key={f.name} view={view} fleet={f} held={held} write={write} only={fleets.length === 1} />
      ))}
      <div>
        <PanelButton onClick={() => write((now) => addFleet(now, firstCalendar(view)))} data-slot="trucks-add-fleet">
          <Plus className="size-3" /> Fleet
        </PanelButton>
      </div>
      <Loaders view={view} page={page} fleets={fleets} edit={edit} />
      <div className="flex flex-wrap items-center gap-3 rounded-md bg-muted/50 px-3 py-2">
        <span className="min-w-60 flex-1">
          <b>Check your digger rates.</b> Type the rate each one makes with a truck always under it. A rate taken from what was achieved usually has waiting in it already, and the limit would count it twice.
        </span>
        <PanelButton onClick={() => focusPart(view.id, 'rates')}>Show Rates</PanelButton>
      </div>
    </>
  );
}

/** The days allowed, kept for the session. */
let withinWas: Within = '3';

/** Try a fleet, told when what it's worked from changes. */
function TryCard({ view, fleet, colours }: { view: ScheduleSetupView; fleet: FleetSheet; colours: Colours }) {
  return <TryFleet view={view} fleet={fleet} read={useFleetReads(view, fleet)} colour={colours.used} />;
}

function SteadyCard({ view, fleet, edit, colours, onUse, pick }: { view: ScheduleSetupView; fleet: FleetSheet; edit: PathEdit; colours: Colours; onUse: (n: number) => void; pick: ReactNode }) {
  const [within, setWithin] = useState<Within>(withinWas);
  const share = view.truck_share;
  const s = useSteady(view, fleet, share);
  const mine = s.held[share];
  const got = mine?.got ?? null;
  const old = s.old[share];
  const n = fewestIn(got, within);
  const set = setNumber(fleet);
  const its = got?.tried.find((t) => t.trucks === n);
  return (
    <BlendCard slot="trucks-steady" title="Find the steady number" small="one fleet, held the whole way">
      <div className="grid items-center gap-4" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(min(100%, 22rem), 1fr))' }} data-slot="trucks-steady-body" data-busy={s.busy ? 'yes' : 'no'} data-old={old ? 'yes' : 'no'} data-fewest={n ?? ''} data-within={within} data-share={share} data-tried={(got?.tried ?? []).map((t) => t.trucks).join()}>
        <div className="flex flex-col items-start gap-2">
          {pick}
          <span className="flex items-center gap-2">
            <span className="w-24 text-muted-foreground">Finish within</span>
            <Select
              className="h-7 w-44"
              value={within}
              onChange={({ target: { value } }) => {
                withinWas = value as Within;
                setWithin(withinWas);
              }}
              aria-label="Days later than no limit it may finish"
              data-slot="trucks-within"
            >
              {WITHINS.map((w) => (
                <option key={w} value={w}>
                  {numbered(Number(w), 'day')} of no limit
                </option>
              ))}
            </Select>
          </span>
          <span className="flex items-center gap-2" data-slot="trucks-share" data-on={share}>
            <span className="w-24 text-muted-foreground">Trucks go to</span>
            <Choice value={share} options={SHARES} labels={{ soonest: 'Needed soonest', evenly: 'All evenly' }} onChange={(w) => w !== share && void edit.run('schedule.set', { schedule: view.id, truck_share: w })} label="After coal, when there aren't enough. Needed soonest: the waste a dragline or coal will reach first. All evenly: each waste digger short by the same share" />
          </span>
          {!view.ready ? (
            <p className="text-muted-foreground">The check has to pass before it can be found.</p>
          ) : mine?.refused && !s.busy ? (
            <p className="text-destructive" data-slot="trucks-steady-refused">
              {mine.refused}
            </p>
          ) : got ? (
            <div className={cn('flex flex-col items-start gap-2', old && 'opacity-60')}>
              <p>
                {n === null ? (
                  'No number of trucks does it.'
                ) : (
                  <>
                    <b className="text-xl">{n} truck{n === 1 ? '' : 's'}</b> is the fewest that does it{its ? `, finishing ${triedWords(its)}${its.later * 24 < 0.5 ? ' as no limit' : ''}` : ''}.
                  </>
                )}
              </p>
              {n !== null &&
                (n === set ? (
                  <span className="text-muted-foreground">That's the fleet you have set.</span>
                ) : (
                  <PanelButton variant="default" disabled={old} onClick={() => onUse(n)} title={fleet.dates.length > 1 ? `Holds ${n} from start to finish, in place of its ${fleet.dates.length} dates` : `Sets ${n} from start to finish`} data-slot="trucks-use">
                    Use {numbered(n, 'truck')}
                  </PanelButton>
                ))}
            </div>
          ) : null}
          {s.busy?.since && (
            <span className="text-muted-foreground" data-slot="trucks-finding">
              Finding it… <Seconds since={s.busy.since} />
            </span>
          )}
          {s.waits && (
            <PanelButton onClick={s.find} data-slot="trucks-find">
              {got ? 'Find it again' : 'Find it'}
            </PanelButton>
          )}
        </div>
        <SteadyChart soonest={s.held.soonest?.got ?? null} evenly={s.held.evenly?.got ?? null} set={set} share={share} colours={colours} />
      </div>
    </BlendCard>
  );
}

/** Days later than no limit by trucks held all the way, both ways of sharing, a dot at the number that's set. */
function SteadyChart({ soonest, evenly, set, share, colours }: { soonest: SteadyTrucks | null; evenly: SteadyTrucks | null; set: number | null; share: Share; colours: Colours }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const el = box.current;
    const [muted, line, card] = [cssColour(el, '--muted-foreground', '#777'), cssColour(el, '--border', '#ddd'), cssColour(el, '--background', '#fff')];
    const lines = { soonest: steadyLine(soonest), evenly: steadyLine(evenly) };
    const every = [...lines.soonest, ...lines.evenly].map((p) => p[0]);
    const tried = { soonest: soonest?.tried ?? [], evenly: evenly?.tried ?? [] };
    const dot = lines[share].find((p) => p[0] === set);
    const colour = { soonest: colours.used, evenly: muted };
    chart.current.setOption(
      {
        animation: false,
        grid: { left: 44, right: 16, top: 10, bottom: 38 },
        tooltip: {
          trigger: 'axis',
          confine: true,
          formatter: (p: { value: [number, number] }[]) => {
            const n = p[0]?.value[0];
            if (n === undefined) return '';
            const said = (s: Share) => tried[s].find((t) => t.trucks === n);
            const rows = SHARES.flatMap((s) => {
              const t = said(s);
              return t ? [`${s === 'soonest' ? 'Needed soonest first' : 'Shared evenly'}: ${triedWords(t)}`] : [];
            });
            return [`<b>${numbered(n, 'truck')}</b>`, ...rows].join('<br/>');
          },
        },
        xAxis: { type: 'value', name: 'trucks, held steady', nameLocation: 'middle', nameGap: 22, nameTextStyle: { color: muted, fontSize: 11 }, min: every.length ? Math.min(...every) : 0, max: every.length ? Math.max(...every) : 1, minInterval: 1, axisLabel: { color: muted, fontSize: 11, hideOverlap: true }, axisLine: { lineStyle: { color: line } }, splitLine: { show: false } },
        yAxis: { type: 'value', min: 0, splitNumber: 3, minInterval: 1, axisLabel: { color: muted, fontSize: 11 }, splitLine: { lineStyle: { color: line } } },
        series: [
          { type: 'line', name: 'evenly', data: lines.evenly, symbolSize: 5, lineStyle: { color: colour.evenly, width: 2, type: 'dashed' }, itemStyle: { color: colour.evenly } },
          { type: 'line', name: 'soonest', data: lines.soonest, symbolSize: 5, lineStyle: { color: colour.soonest, width: 2.5 }, itemStyle: { color: colour.soonest } },
          { type: 'line', name: 'set', data: dot ? [dot] : [], symbol: 'circle', symbolSize: 12, itemStyle: { color: colour[share], borderColor: card, borderWidth: 2 }, tooltip: { show: false } },
        ],
      },
      { notMerge: true },
    );
  }, [soonest, evenly, set, share, colours]);
  return (
    <div>
      <p className="mb-1 font-medium">Days later than no limit</p>
      <div className="mb-1 text-muted-foreground">
        <Key>
          <span>
            <Line colour={colours.used} />
            needed soonest first
          </span>
          <span>
            <Line dashed />
            shared evenly
          </span>
          {set !== null && <span>dot: the {set} set now</span>}
        </Key>
      </div>
      <div ref={box} className="h-48 w-full" role="img" aria-label="Days later than no limit by number of trucks, each way of sharing" data-slot="trucks-steady-chart" data-points={[soonest, evenly].map((s) => steadyLine(s).length).join()} />
    </div>
  );
}

function FleetCard({ view, fleet, held, write, only }: { view: ScheduleSetupView; fleet: FleetSheet; held: BlendHeld; write: (next: (t: Rows) => string[][]) => void; only: boolean }) {
  const calendars = partOf(view, 'calendars');
  const names = calendars ? [...new Set(calendars.rows.map((_, k) => cellOf(calendars, k, 'calendar')).filter(Boolean))] : [];
  const of = (now: Rows) => fleetsOf(now).find((f) => alike(f.name, fleet.name)) ?? fleet;
  /** Its name, where it's kept: its own rows, and the units that name it. */
  const rename = (name: string) => {
    const [t, eq] = [partOf(view, 'trucks'), partOf(view, 'equipment')];
    if (!name || !t) return;
    void held.asOne(async (run) => {
      const now = wide(t, TRUCK_COLUMNS);
      await run('table.set_rows', { table: t.id, columns: now.columns.map((c) => c.name), rows: setFleet({ ...now, rows: t.rows.map((r) => now.columns.map((_, i) => r[i] ?? '')) }, fleet.name, { fleet: name }) });
      const col = eq ? eq.columns.findIndex((c) => alike(c.name, 'truck fleet')) : -1;
      if (eq && col >= 0 && eq.rows.some((r) => alike(r[col] ?? '', fleet.name))) {
        const own = eq.columns.map((c, i) => ({ c, i })).filter((x) => !x.c.calculated);
        await run('table.set_rows', { table: eq.id, columns: own.map((x) => x.c.name), rows: eq.rows.map((r) => own.map(({ i }) => (i === col && alike(r[i] ?? '', fleet.name) ? name : (r[i] ?? '')))) });
      }
      return `${fleet.name} is now ${name}`;
    });
  };
  const line = (label: string, small: string, children: ReactNode) => (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-border/60 px-3 py-2 last:border-b-0">
      <span className="w-40">
        {label}
        {small && <span className="block text-muted-foreground">{small}</span>}
      </span>
      {children}
    </div>
  );
  return (
    <BlendCard
      slot="trucks-fleet"
      title={
        <span className="flex w-full items-center gap-2" data-slot="trucks-fleet-name" data-name={fleet.name} data-set={fleet.dates.map((d) => `${d.from}:${d.trucks}`).join()}>
          <span className="w-56">
            <Box value={fleet.name} label="The fleet's name" numeric={false} onCommit={rename} />
          </span>
          {!only && (
            <TextButton tone="danger" className="ml-auto font-normal" onClick={() => write((now) => removeFleet(now, fleet.name))} title={`Takes ${fleet.name} out; units that name it need another`}>
              <X className="size-3" /> Remove
            </TextButton>
          )}
        </span>
      }
      flush
    >
      <div className="flex flex-wrap items-start gap-x-3 gap-y-1 border-b border-border/60 px-3 py-2">
        <span className="w-40 pt-1">How many</span>
        <div>
          <table className="text-xs">
            <thead>
              <tr>
                <th className={TH}>From</th>
                <th className={TH}>Trucks</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {fleet.dates.map((d) => (
                <tr key={d.row} data-slot="trucks-date" data-from={d.from} data-trucks={d.trucks}>
                  <td className="w-32 pr-2">{d.from ? <Box value={d.from} label={`${fleet.name}: from the day, yyyy-mm-dd`} numeric={false} onCommit={(w) => write((now) => setRow(now, d.row, { from: w }))} /> : <span className="px-2">The start</span>}</td>
                  <td className="w-24 pr-2" {...numberCell('trucks', d.row, 'trucks')}>
                    <Box value={d.trucks} label={`${fleet.name}: trucks ${d.from ? `from ${d.from}` : 'from the start'}`} onCommit={(w) => write((now) => setRow(now, d.row, { trucks: w }))} />
                  </td>
                  <td>
                    {fleet.dates.length > 1 && d.from && (
                      <TextButton tone="danger" title="Take this date out" onClick={() => write((now) => now.rows.filter((_, k) => k !== d.row))}>
                        <X className="size-3" />
                      </TextButton>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="mt-2 flex flex-wrap items-center gap-3">
            <PanelButton row onClick={() => write((now) => addDate(now, of(now), view.table ? startOf(view) : ''))} data-slot="trucks-add-date">
              <Plus className="size-3" /> Another date
            </PanelButton>
            <span className="text-muted-foreground">{fleet.dates.length === 1 ? 'It holds this many the whole way.' : 'It holds each number until the next date.'}</span>
          </div>
        </div>
      </div>
      {line(
        'Calendar',
        calendarWords(calendars, fleet.calendar),
        <Select className="h-6 w-44" value={fleet.calendar} aria-label={`${fleet.name}'s calendar`} onChange={({ target: { value } }) => write((now) => setFleet(now, fleet.name, { calendar: value }))} data-slot="trucks-calendar">
          {[...new Set([fleet.calendar, ...names])].map((n) => (
            <option key={n} value={n}>
              {n || (names.length === 1 ? `${names[0]}, the only one` : 'pick one')}
            </option>
          ))}
        </Select>,
      )}
      {(['waste', 'coal'] as const).map((what) => (
        <div key={what} data-slot={`trucks-${what}`}>
          {line(
            `One carries, ${what}`,
            what === 'waste' ? 'BCM' : 'tonnes',
            <span className="w-24" {...numberCell('trucks', fleet.dates[0]?.row ?? 0, what)}>
              <Box value={fleet[what]} label={`${fleet.name}: ${what === 'waste' ? 'BCM of waste' : 'tonnes of coal'} a truck`} placeholder="none" onCommit={(w) => write((now) => setFleet(now, fleet.name, { [what]: w }))} />
            </span>,
          )}
        </div>
      ))}
    </BlendCard>
  );
}
/** The day the schedule starts: its first calendar's first date. */
function startOf(view: ScheduleSetupView): string {
  const t = partOf(view, 'calendars');
  const days = t ? t.rows.map((_, k) => cellOf(t, k, 'from')).filter((d) => /^\d{4}-\d{2}-\d{2}/.test(d)) : [];
  return days.sort()[0] ?? `${new Date().getFullYear() + 1}-01-01`;
}

function Loaders({ view, page, fleets, edit }: { view: ScheduleSetupView; page: TrucksPageView | null; fleets: FleetSheet[]; edit: PathEdit }) {
  const eq = partOf(view, 'equipment');
  if (!page?.read) return null;
  if (!eq || !eq.own_rows) return <p className="text-muted-foreground">{view.name} has no equipment table of its own rows, so there is nowhere to say which fleet each unit loads.</p>;
  const soonest = view.truck_share === 'soonest';
  const rows = eq.rows.map((_, row) => ({ row, unit: cellOf(eq, row, 'unit') })).filter((x) => x.unit);
  return (
    <BlendCard slot="trucks-loaders" title="Who loads them" small="the order they get trucks in when there aren't enough" flush>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border">
            {['Unit', 'Digs', 'Fleet', 'Place in line'].map((w) => (
              <th key={w} className={TH}>
                {w}
              </th>
            ))}
            <th className={THN} title="Given fewer than this it stands and does something else. Used only where trucks go to the waste needed soonest">
              Fewest trucks
            </th>
            {['Digs an hour', 'Loads an hour', 'Cycle, min', 'Trucks to keep it busy'].map((w) => (
              <th key={w} className={THN}>
                {w}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(({ row, unit }) => {
            const its = page.loading.filter((l) => alike(l.unit, unit));
            const fleet = cellOf(eq, row, 'truck fleet');
            const none = alike(fleet, 'none');
            const own = cellOf(eq, row, 'truck priority');
            const l = its[0];
            const list = (of: (l: (typeof its)[number]) => ReactNode) => its.map((x) => <div key={x.process}>{of(x)}</div>);
            return (
              <tr key={row} className="border-b border-border/60 align-top last:border-b-0" data-slot="trucks-loader" data-unit={unit} data-fleet={fleet} data-place={own} data-fewest={cellOf(eq, row, 'fewest trucks')} data-trucks={l?.trucks ?? ''}>
                <td className={cn(TD, 'font-semibold')}>{unit}</td>
                <td className={TD}>{its.length ? list((x) => x.process) : <span className="text-muted-foreground">{none ? 'no trucks' : 'loads no trucks'}</span>}</td>
                <td className="w-36 px-2 py-1">
                  <Select className="h-6 w-full" value={fleet} aria-label={`${unit}'s fleet`} onChange={({ target: { value } }) => setCell(edit, eq, row, 'truck fleet', value)}>
                    <option value="">{fleets.length === 1 ? fleets[0].name : 'pick one'}</option>
                    {fleets.filter((f) => fleets.length > 1 || alike(f.name, fleet)).map((f) => (
                      <option key={f.name} value={alike(f.name, fleet) ? fleet : f.name}>
                        {f.name}
                      </option>
                    ))}
                    <option value={none ? fleet : 'none'}>No trucks</option>
                  </Select>
                </td>
                <td className="w-36 px-2 py-1">
                  {l && (
                    <Select className="h-6 w-full" value={own} aria-label={`${unit}'s place in line`} onChange={({ target: { value } }) => setCell(edit, eq, row, 'truck priority', value)}>
                      {placesFor(l.load, own).map(([n, w]) => (
                        <option key={n} value={n}>
                          {w}
                        </option>
                      ))}
                    </Select>
                  )}
                </td>
                <td className={cn('w-20 px-2 py-1', !soonest && 'opacity-50')} {...numberCell('equipment', row, 'fewest trucks', eq)}>{l && <Box value={cellOf(eq, row, 'fewest trucks')} label={`${unit}: the fewest trucks it's worth running with`} placeholder="any" onCommit={(w) => setCell(edit, eq, row, 'fewest trucks', w)} />}</td>
                <td className={TDN}>{list((x) => `${fmt(x.rate)} ${x.load === 'coal' ? 't' : 'BCM'}`)}</td>
                <td className={TDN}>{list((x) => (x.loads === null ? '–' : fmt(x.loads, 1)))}</td>
                <td className={TDN}>{list((x) => (x.minutes === null ? '–' : fmt(x.minutes, 1)))}</td>
                <td className={cn(TDN, 'font-semibold')}>{list((x) => (x.trucks === null ? '–' : fmt(x.trucks, 1)))}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <p className="border-t border-border px-3 py-2 text-muted-foreground">
        Coal goes first. {soonest ? 'Then the waste digger on the block a dragline or coal will reach soonest, then the next. Given less than its fewest, a digger stands.' : "What's left is shared evenly between the waste diggers, and the fewest trucks aren't used."} Trucks to keep it busy is loads an hour × the average cycle ÷ 60. If one looks wrong, its rate, load or cycle time is.
      </p>
    </BlendCard>
  );
}

// ---- Cycle times ------------------------------------------------------------------------------------------------------

function Cycles({ view, units, page, edit }: { view: ScheduleSetupView; units: TrucksUnit[]; page: TrucksPageView | null; edit: PathEdit }) {
  const t = partOf(view, 'cycles');
  const procs = partOf(view, 'processes');
  if (!t) return null;
  if (!t.own_rows) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  // A time to one dump has a column of its own, there once a row names one (0139).
  const toDump = t.columns.some((c) => c.name.trim().toLowerCase() === 'dump');
  const write = (next: (t: Rows) => string[][]) => void edit.write(t, (now) => next(wide({ ...t, rows: now }, CYCLE_COLUMNS)), CYCLE_COLUMNS);
  const processes = procs ? procs.rows.map((_, k) => cellOf(procs, k, 'process')) : [];
  const who = [...new Set([...units.map((u) => u.name), ...units.map((u) => u.cls).filter(Boolean)])];
  const missing = page?.missing ?? [];
  const pick = (row: number, column: string, value: string, options: string[], any: string) => (
    <Select className="h-6 w-full min-w-24" value={value} aria-label={`${column} of cycle time ${row + 1}`} onChange={({ target: { value: w } }) => write((now) => setRow(now, row, { [column]: w }))}>
      {[...new Set(['', value, ...options])].map((w) => (
        <option key={w} value={w}>
          {w || any}
        </option>
      ))}
    </Select>
  );
  const box = (row: number, column: string, value: string, placeholder: string, list?: string) => <Box value={value} label={`${column} of cycle time ${row + 1}`} numeric={false} placeholder={placeholder} list={list} onCommit={(w) => write((now) => setRow(now, row, { [column]: w }))} />;
  return (
    <>
      <BlendCard slot="trucks-cycles" title="Cycle times" small="read top down: the first row that fits a block gives its time" flush>
        <table className="w-full text-xs">
          <thead>
            <tr className="border-b border-border">
              {['', 'Unit', 'Process', 'Where', ...(toDump ? ['Dump'] : []), 'From', 'To', 'Minutes', 'What it fits', ''].map((w, k) => (
                <th key={k} className={TH}>
                  {w}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {t.rows.map((_, row) => {
              const [unit, process, where, from, to, minutes] = CYCLE_COLUMNS.map((c) => cellOf(t, row, c));
              const fits = page?.rows.find((f) => f.row === row + 1);
              return (
                <tr key={row} className="border-b border-border/60 last:border-b-0" data-slot="trucks-cycle" data-row={row + 1} data-cells={[unit, process, where, from, to, minutes].join('|')} data-blocks={fits?.blocks ?? ''}>
                  <td className="px-2 text-muted-foreground tabular-nums">{row + 1}</td>
                  <td className="px-1 py-1">{pick(row, 'unit', unit, who, 'Any')}</td>
                  <td className="px-1 py-1">{pick(row, 'process', process, processes, 'Any')}</td>
                  <td className="w-52 px-1 py-1">{box(row, 'where', where, 'Anywhere')}</td>
                  {toDump && <td className="w-40 px-1 py-1">{box(row, 'dump', cellOf(t, row, 'dump'), 'Any dump')}</td>}
                  <td className="w-28 px-1 py-1">{box(row, 'from', from, 'any')}</td>
                  <td className="w-28 px-1 py-1">{box(row, 'to', to, 'any')}</td>
                  <td className="w-32 px-1 py-1" {...numberCell('cycles', row, 'minutes')}>{box(row, 'minutes', minutes, 'minutes or a field', 'trucks-minutes')}</td>
                  <td className={cn(TD, fits?.blocks === 0 && 'text-warning')}>{fitsWords(fits)}</td>
                  <td className="px-1">
                    <TextButton tone="danger" title="Take this row out" onClick={() => write((now) => now.rows.filter((_, k) => k !== row))} data-slot="trucks-remove-cycle">
                      <X className="size-3" />
                    </TextButton>
                  </td>
                </tr>
              );
            })}
            {missing.map((m, k) => (
              <tr key={`none-${k}`} className="border-b border-border/60 bg-warning/10 last:border-b-0" data-slot="trucks-no-time" data-process={m.process} data-blocks={m.blocks}>
                <td />
                <td className={TD}>{m.units.join(', ')}</td>
                <td className={TD}>{m.process}</td>
                <td className="px-2 py-1">{m.place ?? 'some blocks'}</td>
                {toDump && <td />}
                <td className={TD}>{m.from ?? ''}</td>
                <td />
                <td className="w-32 px-1 py-1">
                  <Box value="" label={`Minutes for ${m.process} with no cycle time`} numeric={false} placeholder="type its minutes" list="trucks-minutes" onCommit={(w) => w && write((now) => addCycle(now, m, w))} />
                </td>
                <td className={cn(TD, 'font-semibold text-warning')}>
                  {fmt(m.blocks)} block{m.blocks === 1 ? '' : 's'} with no cycle time
                </td>
                <td />
              </tr>
            ))}
          </tbody>
        </table>
        <datalist id="trucks-minutes">
          {(view.table?.numbers ?? []).map((f) => (
            <option key={f.name} value={f.name} />
          ))}
        </datalist>
        <div className="flex flex-wrap items-center gap-3 border-t border-border px-3 py-2">
          <PanelButton row onClick={() => write((now) => addCycle(now, null, '20'))} title="A row last in the table, 20 minutes to change: it fits what no row above does" data-slot="trucks-add-cycle">
            <Plus className="size-3" /> Cycle time
          </PanelButton>
          <span className="min-w-60 flex-1 text-muted-foreground">
            Minutes are the whole cycle: load, haul, dump, return and queue. Type them, or a field of the table so each block has its own.
            {missing.length > 0 && !view.truck_limit ? ' With the limit off it still runs, but no trucks are counted until every block has a time.' : ''}
          </span>
        </div>
      </BlendCard>
      {procs && (
        <BlendCard slot="trucks-loads" title="What each process loads" flush>
          <table className="text-xs">
            <thead>
              <tr className="border-b border-border">
                <th className={TH}>Process</th>
                <th className={TH}>Loads into trucks</th>
              </tr>
            </thead>
            <tbody>
              {processes.map((p, row) => {
                const load = cellOf(procs, row, 'truck load').toLowerCase();
                return (
                  p && (
                    <tr key={row} className="border-b border-border/60 last:border-b-0" data-slot="trucks-load" data-process={p} data-load={load}>
                      <td className={TD}>{p}</td>
                      <td className="w-48 px-2 py-1">
                        <Select className="h-6 w-full" value={['waste', 'coal'].includes(load) ? load : 'no'} aria-label={`What ${p} loads into trucks`} disabled={!procs.own_rows} onChange={({ target: { value } }) => setCell(edit, procs, row, 'truck load', value)}>
                          <option value="waste">Waste, BCM</option>
                          <option value="no">Nothing</option>
                          <option value="coal">Coal, tonnes</option>
                        </Select>
                      </td>
                    </tr>
                  )
                );
              })}
            </tbody>
          </table>
        </BlendCard>
      )}
    </>
  );
}
