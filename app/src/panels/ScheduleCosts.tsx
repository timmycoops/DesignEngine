/**
 * The Costs page (decision 0139, DH5; agreed on its picture, 29 December): where a run's money goes, by where its waste was tipped
 * and by month, and the typed rates behind it. A rate changes nothing in the schedule, so it's costed as it's typed. `useCosts`
 * reads what the page shows beside its table. Nothing here is written but by an edit.
 */
import { BarChart } from 'echarts/charts';
import * as echarts from 'echarts/core';
import { Plus, X } from 'lucide-react';
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { type CostsPageView, type CostsRunView, scheduleCostsPage, type ScheduleSetupView } from '@/bridge';
import { Choice, PanelButton, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { type CostsSheet, costsSheet, onCostsSheet, showCostsSheet } from '@/workspace/costsSheet';
import { cssColour } from './AnalyseView';
import { alike, BlendCard, Box, escaped, partOf, Swatch, TD, TDN, TH, THN, useColours, wide } from './blendKit';
import { type BlendColours, productColour } from './blendSums';
import { numberCell } from './caseSums';
import { addCost, addRate, ALL_COAL, ALL_WASTE, COST_COLUMNS, costBars, costPeriods, type CostRow, costRows, costsLead, costTotal, each, money, PART_SAID, PARTS, PERS, rowWords, shares } from './costSums';
import { fmt } from './format';
import type { BlendHeld } from './ScheduleBlend';
import type { PathEdit } from './SchedulePath';
import { useChart } from './ScheduleResults';
import { Banner, cellOf, Words } from './ScheduleTrucks';
import { RibbonGroup, RibbonRow } from './TableRibbon';
import { fleetsOf, type Rows, setRow } from './truckSums';

echarts.use([BarChart]);

const SHEETS: readonly CostsSheet[] = ['result', 'rates'];
const SHEET_WORDS: Record<CostsSheet, string> = { result: 'Result', rates: 'Rates' };
const HEADS: Record<CostsSheet, [string, string]> = {
  result: ['Costs', 'what the run came to by the rates typed'],
  rates: ['Rates', 'what each thing costs; the schedule stays as it is'],
};

// ---- What the page reads, kept ----------------------------------------------------------------------------------------

export interface CostsHeld {
  /** None until it's read. */
  page: CostsPageView | null;
  error: string | null;
}

/** What the Costs page shows beside its table, read while it's shown as the scenario changes. */
export function useCosts(view: ScheduleSetupView | null, onPage: boolean): CostsHeld {
  const [held, setHeld] = useState<{ of: string; page: CostsPageView | null; error: string | null }>({ of: '', page: null, error: null });
  const id = view?.id ?? '';
  useEffect(() => {
    if (!id || !onPage) return;
    let live = true;
    scheduleCostsPage(id)
      .then((page) => live && setHeld({ of: id, page, error: null }))
      .catch((e) => live && setHeld({ of: id, page: null, error: String(e) }));
    return () => {
      live = false;
    };
  }, [id, onPage, view?.generation, view?.logged]);
  return held.of === id ? held : { page: null, error: null };
}

// ---- The page ---------------------------------------------------------------------------------------------------------

export interface CostsRunning {
  ran: boolean;
  running: boolean;
  run: () => Promise<void>;
}

export function CostsPage({ view, held, costs, edit, run, ribbonSlot }: { view: ScheduleSetupView; held: BlendHeld; costs: CostsHeld; edit: PathEdit; run: CostsRunning; ribbonSlot: HTMLElement | null }) {
  const sheet = useSyncExternalStore(onCostsSheet, costsSheet);
  const [root, colours] = useColours();
  const page = costs.page;
  const set = !!partOf(view, 'costs');
  const stale = run.ran ? (page?.stale ?? null) : null;
  const [title, line] = HEADS[sheet];
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <RibbonGroup name="Show" slot="costs-show-group">
            <RibbonRow>
              <span className="self-center" data-slot="costs-sheets" data-on={sheet}>
                <Choice value={sheet} options={SHEETS} labels={SHEET_WORDS} onChange={showCostsSheet} label="What the run cost, or the rates behind it" />
              </span>
            </RibbonRow>
          </RibbonGroup>,
          ribbonSlot,
        )}
      <div ref={root} className="flex flex-col gap-3" data-slot="costs-page" data-sheet={sheet} data-total={page?.run?.total ?? ''} data-stale={stale ?? ''}>
        <div className="flex flex-wrap items-baseline gap-x-3">
          <h2 className="text-base font-bold">{title}</h2>
          <p className="text-muted-foreground">{line}</p>
        </div>
        {costs.error && <p className="text-destructive">{costs.error}</p>}
        {!set && <NoCosts view={view} held={held} />}
        {set && page?.refused && <Banner slot="costs-refused">{page.refused}</Banner>}
        {set && stale && (
          <Banner
            slot="costs-changed"
            action={
              <PanelButton variant="default" disabled={!view.ready || run.running} onClick={() => void run.run()} data-slot="costs-run">
                {run.running ? 'Running…' : 'Run'}
              </PanelButton>
            }
          >
            <b>Changed since the run:</b> {stale}. These are the costs of the run as it was.
          </Banner>
        )}
        {set && sheet === 'result' && page && !page.refused && <Result page={page} colours={colours} />}
        {set && sheet === 'rates' && <Rates view={view} page={page} edit={edit} />}
      </div>
    </>
  );
}

/** A scenario with no costs yet: a line for each thing it has that costs money, the rates left to type. */
function NoCosts({ view, held }: { view: ScheduleSetupView; held: BlendHeld }) {
  const start = () =>
    void held.asOne(async (run) => {
      await run('schedule.make_part', { schedule: view.id, part: 'costs' });
      showCostsSheet('rates');
      return `${view.name} has costs, its rates to type`;
    });
  return (
    <BlendCard slot="costs-none" title="No costs yet">
      <div className="flex flex-wrap items-center gap-3">
        <span className="max-w-[70ch] min-w-60 flex-1">Type what a truck hour, a digger hour and a BCM blasted cost, and every run says where its money goes. It starts with a line for each thing this scenario has, its rate left for you. Costs change nothing in the schedule.</span>
        <PanelButton variant="default" onClick={start} data-slot="costs-start">
          Set up costs
        </PanelButton>
      </div>
    </BlendCard>
  );
}

// ---- Result -----------------------------------------------------------------------------------------------------------

function Result({ page, colours }: { page: CostsPageView; colours: BlendColours }) {
  const run = page.run;
  if (!run) return <p className="text-muted-foreground">Run it to see what it costs.</p>;
  if (run.total <= 0)
    return (
      <p className="flex flex-wrap items-center gap-3" data-slot="costs-no-rates">
        <span className="text-muted-foreground">No cost has a rate yet.</span>
        <PanelButton onClick={() => showCostsSheet('rates')}>Type the rates</PanelButton>
      </p>
    );
  return (
    <>
      <Money page={page} run={run} colours={colours} />
      {run.dumps.length > 0 && <ByDump run={run} />}
      <ByPeriod run={run} colours={colours} />
    </>
  );
}

const REST = 'var(--muted-foreground)';

function Money({ page, run, colours }: { page: CostsPageView; run: CostsRunView; colours: BlendColours }) {
  const bars = costBars(page.lines);
  const s = shares(page.lines);
  const moving = productColour(colours, 0);
  const pc = (x: number) => `${fmt(100 * x)} %`;
  return (
    <BlendCard slot="costs-money" title="Where the money goes" small={<Words said={costsLead(run)} />}>
      <table className="w-full max-w-[56rem] text-xs">
        <tbody>
          {bars.map((b) => (
            <tr key={b.name} data-slot="costs-line" data-cost={b.name} data-total={b.total}>
              <td className={cn(TD, 'w-px pl-0')}>{b.name}</td>
              <td className="w-full px-2">
                <div className="h-3 rounded-r-[3px]" style={{ width: `${100 * b.length}%`, background: b.moving ? moving : REST, opacity: b.moving ? 1 : 0.55 }} />
              </td>
              <td className={TDN}>{money(b.total)}</td>
              <td className={cn(TDN, 'pr-0')}>{pc(b.share)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {s && (
        <p className="mt-2 flex flex-wrap items-center gap-x-4 text-muted-foreground" data-slot="costs-shares" data-moving={s.moving} data-loaded={s.loaded}>
          <span>
            <Swatch colour={moving} />
            Hauling and dumping, {pc(s.moving)}
          </span>
          <span>
            <i className="mr-1.5 inline-block size-2.5 rounded-sm align-[-1px]" style={{ background: REST, opacity: 0.55 }} />
            The rest
          </span>
          {s.loaded > s.moving && <span>With loading it's {pc(s.loaded)}.</span>}
        </p>
      )}
      {page.said.length > 0 && (
        <ul className="mt-2 text-warning" data-slot="costs-said">
          {page.said.map((w) => (
            <li key={w}>{w[0].toUpperCase() + w.slice(1)}.</li>
          ))}
        </ul>
      )}
    </BlendCard>
  );
}

function ByDump({ run }: { run: CostsRunView }) {
  return (
    <BlendCard slot="costs-dumps" title="By where it's tipped" small="the waste trucked to each dump, and what hauling it cost">
      <div className="max-h-72 overflow-auto">
        <table className="w-full max-w-[44rem] text-xs">
          <thead>
            <tr className="border-b border-border">
              <th className={TH}>Dump</th>
              {['BCM', 'Minutes a cycle', 'Haul', 'Haul a BCM'].map((w) => (
                <th key={w} className={THN}>
                  {w}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {run.dumps.map((d) => (
              <tr key={d.dump} className="border-b border-border/60 last:border-b-0" data-slot="costs-dump" data-cells={[d.dump, d.bcm, d.minutes ?? '', d.haul].join('|')}>
                <td className={TD}>{d.dump}</td>
                <td className={TDN}>{fmt(d.bcm)}</td>
                <td className={TDN}>{d.minutes === null ? '–' : fmt(d.minutes, 1)}</td>
                <td className={TDN}>{d.haul > 0 ? money(d.haul) : '–'}</td>
                <td className={TDN}>{each(d.haul > 0 ? d.haul / d.bcm : null)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </BlendCard>
  );
}

// ---- By period --------------------------------------------------------------------------------------------------------

type Shown = 'haul' | 'bcm' | 'total' | 'table';
const SHOWN: Record<Shown, string> = { haul: 'Haul a BCM', bcm: 'All of it a BCM', total: 'All of it', table: 'Table' };
const UNITS: Record<Exclude<Shown, 'table'>, string> = { haul: '$ a BCM trucked', bcm: '$ a BCM of waste', total: '$' };

function ByPeriod({ run, colours }: { run: CostsRunView; colours: BlendColours }) {
  const hauls = run.trucked > 0;
  const [picked, setShown] = useState<Shown>('haul');
  const options = (['haul', 'bcm', 'total', 'table'] as const).filter((s) => (s !== 'haul' || hauls) && (s !== 'bcm' || run.waste > 0));
  const shown = options.includes(picked) ? picked : 'total';
  const p = useMemo(() => costPeriods(run), [run]);
  const rows = useMemo(() => (p ? costRows(p) : []), [p]);
  if (!p) return null;
  const cells = (r: CostRow) => [r.total > 0 ? money(r.total) : '–', each(r.bcm), each(r.tonne), each(r.haul)];
  return (
    <BlendCard slot="costs-by-period" title={`By ${p.what}`} small={shown === 'table' ? undefined : UNITS[shown]}>
      <div className="mb-2">
        <Choice value={shown} options={options} labels={SHOWN} onChange={setShown} label="What hauling a BCM cost, the whole cost over the waste, the whole cost, or all of them as rows" />
      </div>
      {shown === 'table' ? (
        <div className="max-h-80 overflow-auto">
          <table className="w-full max-w-[44rem] text-xs">
            <thead>
              <tr className="border-b border-border">
                <th className={cn(TH, 'capitalize')}>{p.what}</th>
                {['Cost', 'A BCM of waste', 'A tonne of coal', 'Haul a BCM'].map((w) => (
                  <th key={w} className={THN}>
                    {w}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {[...rows, costTotal(p)].map((r, k) => (
                <tr key={r.label} className={cn('border-b border-border/60 last:border-b-0', k === rows.length && 'font-semibold')} data-slot={k === rows.length ? 'costs-total' : 'costs-row'} data-cells={[r.total, r.bcm ?? '', r.tonne ?? '', r.haul ?? ''].join('|')}>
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
      ) : (
        <Bars rows={rows} what={shown} colour={productColour(colours, 0)} />
      )}
    </BlendCard>
  );
}

function Bars({ rows, what, colour }: { rows: CostRow[]; what: Exclude<Shown, 'table'>; colour: string }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const [muted, line] = [cssColour(box.current, '--muted-foreground', '#777'), cssColour(box.current, '--border', '#ddd')];
    const said = (r: CostRow) => [`<b>${escaped(r.label)}</b>`, money(r.total), ...(r.bcm === null ? [] : [`${each(r.bcm)} a BCM of waste`]), ...(r.haul === null ? [] : [`${each(r.haul)} to haul a BCM`])].join('<br/>');
    chart.current.setOption(
      {
        animation: false,
        grid: { left: 60, right: 8, top: 10, bottom: 24 },
        tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' }, confine: true, formatter: (at: { dataIndex: number }[]) => (rows[at[0]?.dataIndex] ? said(rows[at[0].dataIndex]) : '') },
        xAxis: { type: 'category', data: rows.map((r) => r.label), axisTick: { show: false }, axisLine: { onZero: true, lineStyle: { color: line } }, axisLabel: { color: muted, fontSize: 12, hideOverlap: true } },
        yAxis: { type: 'value', splitNumber: 4, axisLabel: { color: muted, fontSize: 12, formatter: (x: number) => (what === 'total' ? money(x) : `$${fmt(x, 2)}`) }, splitLine: { lineStyle: { color: line } } },
        series: [{ type: 'bar', name: what, data: rows.map((r) => r[what]), barMaxWidth: 46, barCategoryGap: '38%', itemStyle: { color: colour, borderRadius: [3, 3, 0, 0] } }],
      },
      { notMerge: true },
    );
  }, [rows, what, colour]);
  return <div ref={box} className="h-56 w-full" role="img" aria-label={`${SHOWN[what]} in each period; Table shows the same as rows`} data-slot="costs-chart" data-what={what} data-periods={rows.length} />;
}

// ---- The rates --------------------------------------------------------------------------------------------------------

function Rates({ view, page, edit }: { view: ScheduleSetupView; page: CostsPageView | null; edit: PathEdit }) {
  const t = partOf(view, 'costs');
  const known = useMemo(() => {
    const column = (part: string, name: string) => {
      const from = partOf(view, part);
      return from ? from.rows.map((_, k) => cellOf(from, k, name)) : [];
    };
    const trucks = partOf(view, 'trucks');
    const once = (words: string[]) => words.filter((w, k) => w && words.findIndex((x) => alike(x, w)) === k);
    return { units: once([...column('equipment', 'class'), ...column('equipment', 'unit')]), fleets: trucks ? fleetsOf(trucks).map((f) => f.name) : [], processes: once(column('processes', 'process')) };
  }, [view]);
  if (!t) return null;
  if (!t.own_rows) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  const write = (next: (t: Rows) => string[][]) => void edit.write(t, (now) => next(wide({ ...t, rows: now }, COST_COLUMNS)), COST_COLUMNS);
  const said = (row: number, column: string) => `${column} of cost ${row + 1}`;
  const box = (row: number, column: string, placeholder: string, list?: string) => <Box value={cellOf(t, row, column)} label={said(row, column)} numeric={column === 'rate'} placeholder={placeholder} list={list} onCommit={(w) => write((now) => setRow(now, row, { [column]: w }))} />;
  const pick = (row: number, column: string, options: readonly (readonly [string, string])[]) => {
    const now = cellOf(t, row, column);
    const its = options.find(([value]) => alike(value, now))?.[0];
    return (
      <Select className="h-6 w-full" value={its ?? now} aria-label={said(row, column)} onChange={(e) => write((all) => setRow(all, row, { [column]: e.target.value }))}>
        {its === undefined && <option value={now}>{now || 'Pick one'}</option>}
        {options.map(([value, words]) => (
          <option key={value} value={value}>
            {words}
          </option>
        ))}
      </Select>
    );
  };
  return (
    <BlendCard slot="costs-rates" title="Rates" small="a cost may have several rows; the first that fits is its rate" flush>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border">
            {['', 'Cost', 'Rate, $', 'For one', 'Whose', 'Process', 'Where', 'Counts as', 'In the run', ''].map((w, k) => (
              <th key={k} className={TH}>
                {w}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {t.rows.map((_, row) => {
            const its = rowWords(page?.lines ?? [], row, !!page?.run);
            const truck = alike(cellOf(t, row, 'per'), 'truck hour');
            return (
              <tr key={row} className="border-b border-border/60 last:border-b-0" data-slot="costs-rate" data-row={row + 1} data-cells={COST_COLUMNS.map((c) => cellOf(t, row, c)).join('|')} data-said={its.said}>
                <td className="px-2 text-muted-foreground tabular-nums">{row + 1}</td>
                <td className="min-w-40 px-1 py-1">{box(row, 'cost', 'its name')}</td>
                <td className="w-24 px-1 py-1" {...numberCell('costs', row, 'rate', t)}>
                  {box(row, 'rate', 'not yet')}
                </td>
                <td className="w-28 px-1 py-1">{pick(row, 'per', PERS.map((p) => [p, p] as const))}</td>
                <td className="w-32 px-1 py-1">{box(row, 'who', truck ? 'any fleet' : 'any unit', truck ? 'costs-fleets' : 'costs-units')}</td>
                <td className="w-32 px-1 py-1">{pick(row, 'process', [['', 'Any'], [ALL_WASTE, 'All waste'], [ALL_COAL, 'All coal'], ...known.processes.map((p) => [p, p] as const)])}</td>
                <td className="w-32 px-1 py-1">{box(row, 'where', 'anywhere')}</td>
                <td className="w-24 px-1 py-1">{pick(row, 'part', [['', 'As it is'], ...PARTS.map((p) => [p, PART_SAID[p]] as const)])}</td>
                <td className={cn('min-w-44 px-2 py-1', its.note ? 'text-warning' : 'text-muted-foreground')}>{its.said}</td>
                <td className="px-1 whitespace-nowrap">
                  <TextButton title="Another rate of this cost, above it, for somewhere it differs" onClick={() => write((now) => addRate(now, row))} data-slot="costs-add-rate">
                    <Plus className="size-3" />
                  </TextButton>
                  <TextButton tone="danger" title="Take this rate out" onClick={() => write((now) => now.rows.filter((_, k) => k !== row))} data-slot="costs-remove-rate">
                    <X className="size-3" />
                  </TextButton>
                </td>
              </tr>
            );
          })}
          <tr data-slot="costs-next">
            <td className="px-2 text-muted-foreground">
              <Plus className="size-3" />
            </td>
            <td className="min-w-40 px-1 py-1">
              <Box key={t.rows.length} value="" label="Another cost" numeric={false} placeholder="another cost" onCommit={(w) => w && write((now) => addCost(now, w))} />
            </td>
            <td colSpan={8} />
          </tr>
        </tbody>
      </table>
      {(
        [
          ['costs-units', known.units],
          ['costs-fleets', known.fleets],
        ] as const
      ).map(([id, names]) => (
        <datalist key={id} id={id}>
          {names.map((n) => (
            <option key={n} value={n} />
          ))}
        </datalist>
      ))}
      <p className="border-t border-border px-3 py-2 text-muted-foreground">A unit hour is an hour worked: standing or waiting for trucks isn't charged. Whose is a class, a unit or a truck fleet. Where is levels, as in the cycle times. Washing is costed on the Blend page and isn't in these.</p>
    </BlendCard>
  );
}
