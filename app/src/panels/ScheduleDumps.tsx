/**
 * The Dumps page (decision 0139, DH2; agreed on its picture, 29 December): what the run put in each dump, the room open
 * month by month against what's tipped, where a digger could tip on any day and why the rest were shut, and each dump
 * block; the lines that say where waste goes, read top down; and what opens each dump. `useDumps` reads what the page shows
 * beside its tables. Nothing here is written but by an edit.
 */
import { BarChart, LineChart } from 'echarts/charts';
import * as echarts from 'echarts/core';
import { ArrowDown, ArrowUp, Plus, X } from 'lucide-react';
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { type DumpChoicesView, type DumpsPageView, type DumpsRunView, scheduleDumpChoices, scheduleDumpsPage, scheduleSetup, type ScheduleSetupView } from '@/bridge';
import { amountsAxis, escaped, inkAt, namesAxis, room, tipAt, useChart } from '@/design-system/chart';
import { Card, Choice, PageHead, PanelButton, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { type DumpsSheet, dumpsSheet, onDumpsSheet, showDumpsSheet } from '@/workspace/dumpsSheet';
import { scheduleOwnerOf } from '@/workspace/scheduleSide';
import { Box, partOf, Pill, Swatch, TD, TDN, TH, THN, useColours, wide } from './blendKit';
import { useNameFills } from './ColourThis';
import { numberCell } from './caseSums';
import {
  addRamp,
  addRelease,
  addTip,
  type BlocksShown,
  blocksShown,
  blockWords,
  choicesWords,
  dayOf,
  dumpPeriods,
  type DumpRow,
  dumpRows,
  dumpsLead,
  lineWords,
  moveRow,
  rampUpWords,
  RELEASE_COLUMNS,
  releaseWords,
  roomWords,
  setRow,
  stoodRows,
  TIP_COLUMNS,
} from './dumpSums';
import { datesSaid, dayWords, fmt } from './format';
import type { BlendHeld } from './ScheduleBlend';
import type { PathEdit } from './SchedulePath';
import { ranOf } from './scheduleRan';
import { Banner, cellOf, Key, Line, Words } from './ScheduleTrucks';
import { RibbonGroup, RibbonRow } from './TableRibbon';
import { type Rows } from './truckSums';

echarts.use([BarChart, LineChart]);

const SHEETS: readonly DumpsSheet[] = ['result', 'lines', 'releases'];
const SHEET_WORDS: Record<DumpsSheet, string> = { result: 'Result', lines: 'Where waste goes', releases: 'Releases' };
const HEADS: Record<DumpsSheet, [string, string]> = {
  result: ['Dumps', 'what went where, the room there was, and why a dump was shut'],
  lines: ['Where waste goes', 'read top down: the first line that fits with a dump open takes the load'],
  releases: ['Releases', 'what must be dug, or full, before a dump opens'],
};
/** The dump blocks a table shows at once, and how many of the open and of the shut a digger's list does. */
const MOST_BLOCKS = 300;
const MOST_CHOICES = 6;
const NOTHING = '#8b93a0';

// ---- What the page reads, kept ----------------------------------------------------------------------------------------

export interface DumpsHeld {
  /** None until it's read, or for a scenario with no dumps. */
  page: DumpsPageView | null;
  error: string | null;
}
const dumpsIn = (view: ScheduleSetupView) => view.parts.find((p) => p.part === 'dumps' && p.id && !p.gone) ?? null;

/** What the Dumps page shows beside its tables, read while it's shown as the scenario changes. */
export function useDumps(view: ScheduleSetupView | null, onPage: boolean): DumpsHeld {
  const [held, setHeld] = useState<{ of: string; page: DumpsPageView | null; error: string | null }>({ of: '', page: null, error: null });
  const id = view?.id ?? '';
  const has = !!view && !!dumpsIn(view);
  useEffect(() => {
    if (!id || !onPage) return;
    if (!has) {
      setHeld({ of: id, page: null, error: null });
      return;
    }
    let live = true;
    scheduleDumpsPage(id)
      .then((page) => live && setHeld({ of: id, page, error: null }))
      .catch((e) => live && setHeld({ of: id, page: null, error: String(e) }));
    return () => {
      live = false;
    };
  }, [id, has, onPage, view?.generation, view?.logged]);
  return held.of === id ? held : { page: null, error: null };
}

// ---- The page ---------------------------------------------------------------------------------------------------------

export interface DumpsRunning {
  ran: boolean;
  running: boolean;
  run: () => Promise<void>;
}

export function DumpsPage({ view, held, dumps, edit, run, ribbonSlot }: { view: ScheduleSetupView; held: BlendHeld; dumps: DumpsHeld; edit: PathEdit; run: DumpsRunning; ribbonSlot: HTMLElement | null }) {
  const sheet = useSyncExternalStore(onDumpsSheet, dumpsSheet);
  const [root] = useColours();
  const page = dumps.page;
  const set = !!dumpsIn(view) && !!partOf(view, 'tips');
  const said = view.check.filter((l) => ['dumps', 'tips', 'releases'].includes(l.part) && !l.ok);
  const stale = run.ran ? (page?.stale ?? null) : null;
  const [title, line] = HEADS[sheet];
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <RibbonGroup name="Show" slot="dumps-show-group">
            <RibbonRow>
              <span className="self-center" data-slot="dumps-sheets" data-on={sheet}>
                <Choice value={sheet} options={SHEETS} labels={SHEET_WORDS} onChange={showDumpsSheet} label="What the run put in its dumps, which waste goes to which, or what opens each" />
              </span>
            </RibbonRow>
          </RibbonGroup>,
          ribbonSlot,
        )}
      <div ref={root} className="flex flex-col gap-3" data-slot="dumps-page" data-sheet={sheet} data-read={page?.read ? 'yes' : 'no'} data-stale={stale ?? ''} data-lines={page?.lines.length ?? ''} data-unsent={page?.unsent.reduce((a, u) => a + u.bcm, 0) ?? ''}>
        <PageHead title={title} line={line} />
        {dumps.error && <p className="text-destructive">{dumps.error}</p>}
        {!set ? (
          <NoDumps view={view} held={held} />
        ) : (
          <>
            {said.length > 0 ? (
              <Banner slot="dumps-check">{said.map((l) => l.said).join(' ')}</Banner>
            ) : (
              stale && (
                <Banner
                  slot="dumps-changed"
                  action={
                    <PanelButton variant="default" disabled={!view.ready || run.running} onClick={() => void run.run()} data-slot="dumps-run">
                      {run.running ? 'Running…' : 'Run'}
                    </PanelButton>
                  }
                >
                  <b>Changed since the run:</b> {stale}.
                </Banner>
              )
            )}
            {sheet === 'result' && <Result view={view} page={page} ran={run.ran} old={!!stale || said.length > 0} />}
            {sheet === 'lines' && <Lines view={view} page={page} edit={edit} />}
            {sheet === 'releases' && <Releases view={view} page={page} edit={edit} held={held} />}
          </>
        )}
      </div>
    </>
  );
}

/** The tables a scenario's waste may go to: any it could share but the one it digs from. */
function useDumpTables(view: ScheduleSetupView) {
  const { summary } = useWorkspace();
  const objects = summary?.objects ?? [];
  return objects.filter((o) => o.kind === 'table' && !o.objects_own && o.attributes.schedule === undefined && !scheduleOwnerOf(o, objects) && o.id !== view.table?.id);
}

/** A scenario with no dumps yet: its table of them picked, and both of its own made, any waste to any dump, as one undo. */
function NoDumps({ view, held }: { view: ScheduleSetupView; held: BlendHeld }) {
  const tables = useDumpTables(view);
  const now = dumpsIn(view)?.id ?? '';
  const [picked, setPicked] = useState(now);
  const start = () =>
    void held.asOne(async (run) => {
      if (picked !== now) await run('schedule.set', { schedule: view.id, parts: { dumps: picked } });
      for (const part of ['tips', 'releases'] as const) if (!partOf(view, part)) await run('schedule.make_part', { schedule: view.id, part });
      const fresh = partOf(await scheduleSetup(view.id), 'tips');
      if (!fresh) throw new Error('No table of where waste goes was made');
      if (fresh.rows.length === 0) {
        const t = wide(fresh, TIP_COLUMNS);
        await run('table.set_rows', { table: fresh.id, columns: t.columns.map((c) => c.name), rows: addTip(t, null) });
      }
      showDumpsSheet('lines');
      return `${view.name}'s waste goes to its dumps`;
    });
  return (
    <Card slot="dumps-none" title="No dumps yet">
      <div className="flex flex-wrap items-center gap-3">
        <span className="max-w-[70ch] min-w-60 flex-1">
          Cut the dump solids into strips and lifts, make a table of them as you do for the pit, and pick it here. Its waste then goes to the dumps by truck time, a lift once the one below is full, and a dump strip once what you say is dug.
        </span>
        <Select className="h-7 w-56" aria-label="The table of dumps" value={picked} onChange={(e) => setPicked(e.target.value)} data-slot="dumps-pick">
          <option value="">Pick the table of dumps</option>
          {tables.map((t) => (
            <option key={t.id} value={t.id}>
              {t.name}
            </option>
          ))}
        </Select>
        <PanelButton variant="default" disabled={!picked} onClick={start} data-slot="dumps-start">
          Set up dumps
        </PanelButton>
      </div>
    </Card>
  );
}

// ---- Result -----------------------------------------------------------------------------------------------------------

function Result({ view, page, ran, old }: { view: ScheduleSetupView; page: DumpsPageView | null; ran: boolean; old: boolean }) {
  const run = page?.run ?? null;
  const colours = useDumpFills(run);
  const periods = useMemo(() => (run ? dumpPeriods(run) : null), [run]);
  const rows = useMemo(() => (periods ? dumpRows(periods) : []), [periods]);
  if (!ran) return <p data-slot="dumps-not-run">{view.name} has not been run. Run it, at the top right, and what went in its dumps is here.</p>;
  if (!page) return <p className="text-muted-foreground">Reading its run…</p>;
  if (!run || !periods) return <p data-slot="dumps-not-run">Its run was made before it had dumps. Run it again, and what went in them is here.</p>;
  const stood = stoodRows(run);
  return (
    <div className={cn('flex flex-col gap-3', old && 'opacity-60')} data-slot="dumps-result" data-old={old ? 'yes' : 'no'} data-end={run.end} data-tipped={run.blocks.loose.reduce((a, x) => a + x, 0)}>
      <p className="max-w-[82ch] text-base" data-slot="dumps-lead">
        <Words said={dumpsLead(run)} />
      </p>
      <div className="grid items-start gap-3" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(min(100%, 26rem), 1fr))' }}>
        <WasteCard run={run} rows={rows} kind={periods.what} colours={colours} />
        <RoomCard rows={rows} kind={periods.what} />
      </div>
      <TipCard view={view} run={run} old={old} />
      {stood.length > 0 && (
        <Card slot="dumps-stood" title="Who stood" small="operating hours over the run" flush>
          <table className="text-xs">
            <thead>
              <tr className="border-b border-border">
                <th className={TH}>Digger</th>
                <th className={THN}>Nowhere to tip, h</th>
                <th className={THN}>Waiting for trucks, h</th>
              </tr>
            </thead>
            <tbody>
              {stood.map((x) => (
                <tr key={x.unit} className="border-b border-border/60 last:border-b-0" data-slot="dumps-stood-row" data-cells={[x.unit, x.stood, x.waited].join('|')}>
                  <td className={TD}>{x.unit}</td>
                  <td className={TDN}>{fmt(x.stood)}</td>
                  <td className={TDN}>{fmt(x.waited)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
      )}
      <BlocksCard run={run} colours={colours} />
    </div>
  );
}

/** Each dump in its level's own colour (decision 0140); those told as one with the rest, grey. */
function useDumpFills(run: DumpsRunView | null): readonly string[] {
  return useNameFills(run?.level || null, run?.groups.slice(0, APART) ?? NO_DUMPS);
}
const NO_DUMPS: readonly string[] = [];
/** How many dumps are told apart by name. */
const APART = 5;
const groupColour = (colours: readonly string[], k: number) => colours[k] ?? NOTHING;
const axisWords = (x: number) => (x >= 1e6 ? `${fmt(x / 1e6, x % 1e6 ? 1 : 0)} M` : x >= 1e4 ? `${fmt(x / 1e3)} k` : fmt(x));

function WasteCard({ run, rows, kind, colours }: { run: DumpsRunView; rows: DumpRow[]; kind: string; colours: readonly string[] }) {
  const [as, setAs] = useState<'chart' | 'table'>('chart');
  const several = run.groups.length > 1;
  return (
    <Card
      slot="dumps-by-period"
      title={`Waste to each dump, by ${kind}`}
      small={
        <Key>
          BCM
          {several &&
            run.groups.map((g, k) => (
              <span key={g}>
                <Swatch colour={groupColour(colours, k)} />
                {g}
              </span>
            ))}
        </Key>
      }
    >
      <div className="mb-2">
        <Choice value={as} options={['chart', 'table'] as const} labels={{ chart: 'Chart', table: 'Table' }} onChange={setAs} label="The waste as bars or as rows" />
      </div>
      {as === 'chart' ? (
        <WasteBars run={run} rows={rows} colours={colours} />
      ) : (
        <div className="max-h-72 overflow-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-border">
                <th className={cn(TH, 'capitalize')}>{kind}</th>
                {run.groups.map((g) => (
                  <th key={g} className={THN}>
                    {g}, BCM
                  </th>
                ))}
                <th className={THN}>In dump, m³</th>
                <th className={THN}>Open at its end, m³</th>
                <th className={THN}>Stood, h</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((x) => (
                <tr key={x.label} className="border-b border-border/60 last:border-b-0" data-slot="dumps-row" data-cells={[...x.bcm, x.loose, x.open, x.stood].join('|')}>
                  <td className={TD}>{x.label}</td>
                  {[...x.bcm, x.loose, x.open, x.stood].map((v, k) => (
                    <td key={k} className={TDN}>
                      {v > 0.5 ? fmt(v) : '–'}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Card>
  );
}

/** What both charts have alike: a bar a period, light lines, one axis. */
const frame = (el: HTMLElement, rows: DumpRow[], words: (x: DumpRow, k: number) => string[]) => {
  const ink = inkAt(el);
  return {
    animation: false,
    grid: room(52),
    tooltip: tipAt((k) => (rows[k] ? words(rows[k], k).join('<br/>') : '')),
    xAxis: namesAxis(ink, rows.map((x) => x.label)),
    yAxis: amountsAxis(ink, { min: 0, label: { formatter: axisWords } }),
  };
};

function WasteBars({ run, rows, colours }: { run: DumpsRunView; rows: DumpRow[]; colours: readonly string[] }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const card = inkAt(box.current).ground;
    chart.current.setOption(
      {
        ...frame(box.current, rows, (x) => [`<b>${escaped(x.label)}</b>`, ...run.groups.map((g, k) => ({ g, v: x.bcm[k] })).filter((t) => t.v > 0.5).map((t) => `${escaped(t.g)}: ${fmt(t.v)} BCM`), `${fmt(x.loose)} m³ in the dumps`]),
        series: run.groups.map((g, k) => ({ type: 'bar', stack: 'waste', name: g, data: rows.map((x) => x.bcm[k]), barMaxWidth: 46, barCategoryGap: '38%', itemStyle: { color: groupColour(colours, k), borderColor: card, borderWidth: rows.length > 30 ? 0 : 1 } })),
      },
      { notMerge: true },
    );
  }, [run, rows, colours]);
  return <div ref={box} className="h-56 w-full" role="img" aria-label="Waste to each dump in each period; Table shows the same as rows" data-slot="dumps-chart" data-periods={rows.length} />;
}

/** The room open at each period's end under what the next one tips: a bar below its line is a period that will run short. */
function RoomCard({ rows, kind }: { rows: DumpRow[]; kind: string }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const ink = inkAt(box.current).words;
    const next = rows.map((_, k) => rows[k + 1]?.loose ?? null);
    chart.current.setOption(
      {
        ...frame(box.current, rows, (x, k) => [`<b>End of ${escaped(x.label)}</b>`, `${fmt(x.open)} m³ of room open`, ...(next[k] === null ? [] : [`${fmt(next[k])} m³ tipped in the ${kind} after`]), ...(x.stood > 0.05 ? [`${fmt(x.stood)} h stood with nowhere to tip`] : [])]),
        series: [
          { type: 'bar', name: 'open', data: rows.map((x) => x.open), barMaxWidth: 46, barCategoryGap: '38%', itemStyle: { color: NOTHING, borderRadius: [3, 3, 0, 0] } },
          { type: 'line', name: 'next', step: 'middle', symbol: 'none', silent: true, data: next, lineStyle: { color: ink, width: 2 } },
        ],
      },
      { notMerge: true },
    );
  }, [rows, kind]);
  return (
    <Card
      slot="dumps-room"
      title={`Dump room open at each ${kind}'s end`}
      small={
        <Key>
          m³
          <span>
            <Swatch colour={NOTHING} />
            open
          </span>
          <span>
            <Line />
            tipped in the {kind} after
          </span>
        </Key>
      }
    >
      <div ref={box} className="h-56 w-full" role="img" aria-label="Room open at each period's end against what the next one tips; the table beside has the same" data-slot="dumps-room-chart" data-periods={rows.length} />
      <p className="mt-1 text-muted-foreground">A bar under the line is room that had to open during the {kind} after.</p>
    </Card>
  );
}

const STATE = { used: ['ok', 'Used'], open: ['plain', 'Open'], shut: ['hold', 'Shut'], off: ['hold', 'Not yet'] } as const;

/** Where a digger could tip on a day of the run, and why each of the rest was shut. */
function TipCard({ view, run, old }: { view: ScheduleSetupView; run: DumpsRunView; old: boolean }) {
  const { summary } = useWorkspace();
  const ran = ranOf(summary?.objects ?? [], view.name);
  const key = ran ? `${ran.id}:${ran.revision}` : '';
  const units = run.tippers.map((u) => run.units[u]);
  const days = Math.max(1, Math.ceil(run.end_hour / 24));
  const [unit, setUnit] = useState(units[0] ?? '');
  const [day, setDay] = useState(0);
  const [got, setGot] = useState<DumpChoicesView | null>(null);
  const [why, setWhy] = useState<string | null>(null);
  const who = units.includes(unit) ? unit : (units[0] ?? '');
  const at = Math.min(day, days - 1);
  useEffect(() => {
    if (!who || old) return;
    let live = true;
    // As the slider moves only where it stops is asked for.
    const soon = setTimeout(() => {
      scheduleDumpChoices(view.id, who, Math.min(24 * at + 12, run.end_hour - 1e-3), MOST_CHOICES)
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
  if (!who) return null;
  const date = dayOf(run.start, 24 * at);
  const minutes = got?.choices.some((c) => c.minutes !== null);
  const hidden = got ? got.open + got.shut - got.choices.length : 0;
  return (
    <Card slot="dumps-choices" title={`Where ${who} could tip on ${dayWords(date)}`} small="as the load it was on at noon was sent">
      <div className="mb-2 flex flex-wrap items-center gap-3">
        {units.length > 1 && (
          <Select className="h-7" aria-label="The digger" value={who} onChange={(e) => setUnit(e.target.value)} data-slot="dumps-unit">
            {units.map((u) => (
              <option key={u}>{u}</option>
            ))}
          </Select>
        )}
        <input type="range" min={0} max={days - 1} value={at} onChange={(e) => setDay(Number(e.target.value))} className="min-w-48 flex-1 accent-primary" aria-label="The day of the run" aria-valuetext={dayWords(date)} data-slot="dumps-day" />
        <span className="w-24 text-right tabular-nums">{dayWords(date)}</span>
      </div>
      {old ? (
        <p className="text-muted-foreground">Run it again to see where it could tip.</p>
      ) : why ? (
        <p className="text-warning">{why}</p>
      ) : !got ? (
        <p className="text-muted-foreground">Reading…</p>
      ) : (
        <div data-slot="dumps-choices-body" data-unit={got.unit} data-at={got.at} data-standing={got.standing ? 'yes' : 'no'} data-open={got.open} data-shut={got.shut}>
          <p className="mb-2">
            <Words said={choicesWords(got)} />
          </p>
          {got.choices.length > 0 && (
            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead>
                  <tr className="border-b border-border">
                    <th className={TH}>Dump</th>
                    <th className={THN}>Line</th>
                    {minutes && <th className={THN}>Min a cycle</th>}
                    <th className={THN}>Room, m³</th>
                    <th className={TH}>Open?</th>
                    <th className={cn(TH, 'w-full')} />
                  </tr>
                </thead>
                <tbody>
                  {got.choices.map((c) => (
                    <tr key={c.dump} className="border-b border-border/60 last:border-b-0" data-slot="dumps-choice" data-dump={c.dump} data-state={c.state} data-why={c.why ?? ''}>
                      <td className={cn(TD, c.state === 'used' && 'font-semibold')}>{c.dump}</td>
                      <td className={TDN}>{c.line}</td>
                      {minutes && <td className={TDN}>{c.minutes === null ? '–' : fmt(c.minutes, 1)}</td>}
                      <td className={TDN}>{fmt(c.left)}</td>
                      <td className={TD}>
                        <Pill tone={STATE[c.state][0]}>{STATE[c.state][1]}</Pill>
                      </td>
                      <td className="px-2 py-1 text-muted-foreground">{c.why && datesSaid(c.why)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {hidden > 0 && <p className="mt-1 text-muted-foreground">The nearest are shown; {fmt(hidden)} more aren't.</p>}
        </div>
      )}
    </Card>
  );
}

const SHOWN: Record<BlocksShown, string> = { all: 'All', used: 'Used', unused: 'Not used' };
function BlocksCard({ run, colours }: { run: DumpsRunView; colours: readonly string[] }) {
  const [which, setWhich] = useState<BlocksShown>('all');
  const at = blocksShown(run, which);
  const b = run.blocks;
  const day = (w: string) => (w ? dayWords(w) : '');
  return (
    <Card slot="dumps-blocks" title="Each dump block" small={<Choice value={which} options={['all', 'used', 'unused'] as const} labels={SHOWN} onChange={setWhich} label="Every dump block, those waste went into, or those it didn't" />} flush>
      <div className="max-h-96 overflow-auto">
        <table className="w-full text-xs">
          <thead className="sticky top-0 bg-background">
            <tr className="border-b border-border">
              {['Dump', 'Room, m³', 'Tipped, m³', 'Full'].map((w, k) => (
                <th key={w} className={k ? THN : TH}>
                  {w}
                </th>
              ))}
              {['Opened', 'First load', 'Last load', ''].map((w, k) => (
                <th key={k} className={TH}>
                  {w}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {at.slice(0, MOST_BLOCKS).map((k) => (
              <tr key={k} className="border-b border-border/60 last:border-b-0" data-slot="dumps-block" data-dump={b.name[k]} data-cells={[b.room[k], b.loose[k], b.opened[k], b.full[k]].join('|')}>
                <td className={TD}>
                  {run.groups.length > 1 && <Swatch colour={groupColour(colours, b.group[k])} />}
                  {b.name[k]}
                </td>
                <td className={TDN}>{fmt(b.room[k])}</td>
                <td className={TDN}>{b.loose[k] > 0.5 ? fmt(b.loose[k]) : '–'}</td>
                <td className={TDN}>{b.room[k] > 0 ? `${fmt((100 * b.loose[k]) / b.room[k])} %` : '–'}</td>
                <td className={TD}>{day(b.opened[k])}</td>
                <td className={TD}>{day(b.first[k])}</td>
                <td className={TD}>{day(b.last[k])}</td>
                <td className={cn('px-2 py-1', b.why[k] ? 'text-warning' : 'text-muted-foreground')}>{blockWords(run, k)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {at.length === 0 && <p className="p-3 text-muted-foreground">{which === 'unused' ? 'Waste went into every one.' : 'None.'}</p>}
      {at.length > MOST_BLOCKS && <p className="border-t border-border px-3 py-2 text-muted-foreground">The first {fmt(MOST_BLOCKS)} of {fmt(at.length)}: all of them are in its dumps filled table.</p>}
    </Card>
  );
}

// ---- Where waste goes, and what opens a dump --------------------------------------------------------------------------

/** The boxes and pickers a row of either table is edited in. */
function useCells(what: string, write: (next: (t: Rows) => string[][]) => void) {
  const put = (row: number, column: string, w: string) => write((now) => setRow(now, row, { [column]: w }));
  return {
    pick: (row: number, column: string, value: string, options: readonly string[], any: string) => (
      <Select className="h-6 w-full min-w-24" value={value} aria-label={`${column} of ${what} ${row + 1}`} onChange={(e) => put(row, column, e.target.value)}>
        {[...new Set(any ? ['', value, ...options] : [value, ...options])].map((w) => (
          <option key={w} value={w}>
            {w || any}
          </option>
        ))}
      </Select>
    ),
    box: (row: number, column: string, value: string, placeholder: string) => <Box value={value} label={`${column} of ${what} ${row + 1}`} numeric={false} placeholder={placeholder} onCommit={(w) => put(row, column, w)} />,
  };
}
const processesOf = (view: ScheduleSetupView) => {
  const procs = partOf(view, 'processes');
  return procs ? procs.rows.map((_, k) => cellOf(procs, k, 'process')).filter(Boolean) : [];
};

function Lines({ view, page, edit }: { view: ScheduleSetupView; page: DumpsPageView | null; edit: PathEdit }) {
  const t = partOf(view, 'tips');
  const tables = useDumpTables(view);
  const write = (next: (t: Rows) => string[][]) => t && void edit.write(t, (now) => next(wide({ ...t, rows: now }, TIP_COLUMNS)), TIP_COLUMNS);
  const { pick, box } = useCells('line', write);
  if (!t) return null;
  if (!t.own_rows) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  const processes = processesOf(view);
  return (
    <>
      <Card slot="dumps-into" title="Dump to">
        <div className="flex flex-wrap items-center gap-3">
          <Select className="h-7 w-56" aria-label="The table of dumps" value={dumpsIn(view)?.id ?? ''} onChange={(e) => void edit.run('schedule.set', { schedule: view.id, parts: { dumps: e.target.value || null } })} data-slot="dumps-table">
            {tables.map((x) => (
              <option key={x.id} value={x.id}>
                {x.name}
              </option>
            ))}
          </Select>
          <span className={cn('min-w-60 flex-1', page?.read && page.needs > page.room + 0.5 && 'text-warning')} data-slot="dumps-room-said" data-room={page?.room ?? ''} data-needs={page?.needs ?? ''}>
            {page?.read ? <Words said={roomWords(page)} /> : 'Its room is counted once it reads.'}
          </span>
        </div>
      </Card>
      <Card slot="dumps-lines" title="Where waste goes" flush>
        <table className="w-full text-xs">
          <thead>
            <tr className="border-b border-border">
              {['', 'Process', 'Where', 'Dumps', 'From', 'To', 'Pick', 'Swell', 'What it sends', ''].map((w, k) => (
                <th key={k} className={TH}>
                  {w}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {t.rows.map((_, row) => {
              const [process, where, dumps, from, to, how, swell] = TIP_COLUMNS.map((c) => cellOf(t, row, c));
              const sends = page?.lines.find((l) => l.row === row + 1);
              return (
                <tr key={row} className="border-b border-border/60 last:border-b-0" data-slot="dumps-line" data-row={row + 1} data-cells={[process, where, dumps, from, to, how, swell].join('|')} data-bcm={sends?.bcm ?? ''}>
                  <td className="px-2 text-muted-foreground tabular-nums">{row + 1}</td>
                  <td className="px-1 py-1">{pick(row, 'process', process, processes, 'Any waste')}</td>
                  <td className="w-44 px-1 py-1">{box(row, 'where', where, 'Anywhere')}</td>
                  <td className="w-44 px-1 py-1">{box(row, 'dumps', dumps, 'Any dump')}</td>
                  <td className="w-28 px-1 py-1">{box(row, 'from', from, 'any')}</td>
                  <td className="w-28 px-1 py-1">{box(row, 'to', to, 'any')}</td>
                  <td className="w-32 px-1 py-1" title="Among its open dumps: the shortest truck time, the dumps table's order, or low waste to the low dump">
                    {pick(row, 'pick', how || 'shortest', ['shortest', 'order', 'low to low'], '')}
                  </td>
                  <td className="w-20 px-1 py-1" title="The cubes in the dump a BCM makes" {...numberCell('tips', row, 'swell')}>
                    {box(row, 'swell', swell, '1.25')}
                  </td>
                  <td className={cn('px-2 py-1', sends && sends.first === 0 && 'text-warning')}>{lineWords(sends)}</td>
                  <td className="px-1 whitespace-nowrap">
                    <TextButton title="Up one: it comes before the line above" disabled={row === 0} onClick={() => write((now) => moveRow(now, row, -1))} data-slot="dumps-line-up">
                      <ArrowUp className="size-3" />
                    </TextButton>
                    <TextButton title="Down one" disabled={row === t.rows.length - 1} onClick={() => write((now) => moveRow(now, row, 1))}>
                      <ArrowDown className="size-3" />
                    </TextButton>
                    <TextButton tone="danger" title="Take this line out" onClick={() => write((now) => now.rows.filter((_, k) => k !== row))} data-slot="dumps-remove-line">
                      <X className="size-3" />
                    </TextButton>
                  </td>
                </tr>
              );
            })}
            {(page?.unsent ?? []).map((u) => (
              <tr key={`none-${u.process}`} className="border-b border-border/60 bg-warning/10 last:border-b-0" data-slot="dumps-unsent" data-process={u.process} data-bcm={u.bcm}>
                <td />
                <td className={TD}>{u.process}</td>
                <td className="px-2 py-1" colSpan={6}>
                  {u.place ?? 'some blocks'}
                </td>
                <td className="px-2 py-1 font-semibold text-warning">{fmt(u.bcm)} BCM goes nowhere: it's dug, and no dump takes it</td>
                <td className="px-1">
                  <TextButton onClick={() => write((now) => addTip(now, u))} title="A line for it, to any dump" className="whitespace-nowrap" data-slot="dumps-send">
                    Send it
                  </TextButton>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        <div className="flex flex-wrap items-center gap-3 border-t border-border px-3 py-2">
          <PanelButton row onClick={() => write((now) => addTip(now, null))} title="A line last in the table: any waste to any dump, by the shortest truck time" data-slot="dumps-add-line">
            <Plus className="size-3" /> Line
          </PanelButton>
          <span className="min-w-60 flex-1 text-muted-foreground">Quantities are BCM in the ground; a dump holds m³ as dumped, a BCM making 1.25 unless a line says. Where and dumps are filter words, like strip: S1-S4; lift: L1.</span>
        </div>
      </Card>
    </>
  );
}

function Releases({ view, page, edit, held }: { view: ScheduleSetupView; page: DumpsPageView | null; edit: PathEdit; held: BlendHeld }) {
  const t = partOf(view, 'releases');
  const write = (next: (t: Rows) => string[][]) => t && void edit.write(t, (now) => next(wide({ ...t, rows: now }, RELEASE_COLUMNS)), RELEASE_COLUMNS);
  const { pick, box } = useCells('release', write);
  const pairs = page?.pairs ?? null;
  if (!t)
    return (
      <Card slot="dumps-no-releases" title="Nothing holds the dumps">
        <div className="flex flex-wrap items-center gap-3">
          <span className="min-w-60 flex-1">Every dump is open from the start, a lift once the one below it is full.</span>
          <PanelButton onClick={() => void held.asOne(async (run) => (await run('schedule.make_part', { schedule: view.id, part: 'releases' }), `${view.name} has releases to fill in`))}>Make releases</PanelButton>
        </div>
      </Card>
    );
  if (!t.own_rows) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  const processes = processesOf(view);
  // A ramp up the dumps is a row of the same table (0142), in a card of its own: it holds nothing back by a dig.
  const isRamp = (row: number) => !!(cellOf(t, row, 'ramp') || cellOf(t, row, 'up'));
  const rows = t.rows.map((_, row) => row);
  const takeOut = (row: number, title: string, slot = 'dumps-remove-release') => (
    <TextButton tone="danger" title={title} onClick={() => write((now) => now.rows.filter((_, k) => k !== row))} data-slot={slot}>
      <X className="size-3" />
    </TextButton>
  );
  return (
    <>
    <Card slot="dumps-releases" title="What opens each dump" small="every row that fits a dump must be met" flush>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border">
            {['', 'Dump', 'After digging', 'By', 'After dump is full', 'Then', 'Not before', 'What it opens', ''].map((w, k) => (
              <th key={k} className={TH}>
                {w}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.filter((row) => !isRamp(row)).map((row) => {
            const [dump, after, process, afterDump, lag, from] = RELEASE_COLUMNS.map((c) => cellOf(t, row, c));
            const opens = page?.releases.find((r) => r.row === row + 1);
            return (
              <tr key={row} className="border-b border-border/60 last:border-b-0" data-slot="dumps-release" data-row={row + 1} data-cells={[dump, after, process, afterDump, lag, from].join('|')} data-opens={opens?.blocks ?? ''}>
                <td className="px-2 text-muted-foreground tabular-nums">{row + 1}</td>
                <td className="w-40 px-1 py-1">{box(row, 'dump', dump, 'Every dump')}</td>
                <td className="w-40 px-1 py-1">{box(row, 'after', after, 'nothing')}</td>
                <td className="px-1 py-1">{pick(row, 'process', process, processes, 'Every process')}</td>
                <td className="w-40 px-1 py-1">{box(row, 'after dump', afterDump, 'none')}</td>
                <td className="w-24 px-1 py-1" {...numberCell('releases', row, 'lag')}>
                  {box(row, 'lag', lag, 'at once')}
                </td>
                <td className="w-28 px-1 py-1">{box(row, 'from', from, 'any')}</td>
                <td className="px-2 py-1">{releaseWords(opens)}</td>
                <td className="px-1">{takeOut(row, 'Take this release out')}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <div className="flex flex-wrap items-center gap-3 border-t border-border px-3 py-2">
        <PanelButton row onClick={() => write((now) => addRelease(now, pairs))} title={pairs ? `Each dump ${pairs.level} once the pit ${pairs.level} of its name is dug, to change` : 'A row to fill in'} data-slot="dumps-add-release">
          <Plus className="size-3" /> Release
        </PanelButton>
        <span className="min-w-60 flex-1 text-muted-foreground">
          {page?.read && page.unheld > 0 ? `${fmt(page.unheld)} of ${fmt(page.blocks)} dump blocks wait for no release. ` : ''}strip: same is the pit strip of the dump's own name, strip: +2 the second after it. Then is a lag, like 5 days. A lift always waits for the one below it to be full.
        </span>
      </div>
    </Card>
    <Card slot="dumps-ramps" title="Ramps up the dumps" small="built up a lift at a time, buried by the next strip" flush>
      {rows.some(isRamp) && (
        <table className="w-full text-xs">
          <thead>
            <tr className="border-b border-border">
              {['', 'Ramp', 'Up', 'Dumps', 'What it leaves open', ''].map((w, k) => (
                <th key={k} className={TH}>
                  {w}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.filter(isRamp).map((row) => {
              const [dump, ramp, up] = ['dump', 'ramp', 'up'].map((c) => cellOf(t, row, c));
              const made = page?.releases.find((r) => r.row === row + 1)?.ramp;
              return (
                <tr key={row} className="border-b border-border/60 last:border-b-0" data-slot="dumps-ramp" data-row={row + 1} data-cells={[dump, ramp, up].join('|')} data-open={made?.pieces ?? ''} data-stays={made?.stays ?? ''}>
                  <td className="px-2 text-muted-foreground tabular-nums">{row + 1}</td>
                  <td className="w-32 px-1 py-1">{box(row, 'ramp', ramp, 'its name')}</td>
                  <td className="w-64 px-1 py-1" {...numberCell('releases', row, 'up')}>
                    {box(row, 'up', up, 'blocks 1 to 7')}
                  </td>
                  <td className="w-40 px-1 py-1">{box(row, 'dump', dump, 'Every dump')}</td>
                  <td className="px-2 py-1">{rampUpWords(made)}</td>
                  <td className="px-1">{takeOut(row, 'Take this ramp out', 'dumps-remove-ramp')}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
      <div className="flex flex-wrap items-center gap-3 border-t border-border px-3 py-2 first:border-t-0">
        <PanelButton
          row
          disabled={!page?.ramp_up}
          onClick={() => page?.ramp_up && write((now) => addRamp(now, page.ramp_up ?? ''))}
          title={page?.ramp_up ? `Up ${page.ramp_up}, a lift a block, to change` : 'The dumps need a strip, a block and a lift level, in that order, and a block for each lift'}
          data-slot="dumps-add-ramp"
        >
          <Plus className="size-3" /> Ramp
        </PanelButton>
        <span className="min-w-60 flex-1 text-muted-foreground">
          Up is the blocks it goes up, like blocks 1 to 7, or blocks 5 to 2, then back 3 to 5; or a grade where the dumps have solids, like from block 1 east, at 10 %.
        </span>
      </div>
    </Card>
    </>
  );
}
