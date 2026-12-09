import { BarChart, CustomChart } from 'echarts/charts';
import { DataZoomComponent, GridComponent, MarkAreaComponent, TooltipComponent } from 'echarts/components';
import * as echarts from 'echarts/core';
import { CanvasRenderer } from 'echarts/renderers';
import { useEffect, useMemo, useRef, useState } from 'react';
import { type PeriodsView, type ScheduleResultsView, scheduleResults, scheduleTask, type TaskWordsView } from '@/bridge';
import { Check, Choice, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { SERIES_DARK, SERIES_LIGHT } from './analyse';
import { cssColour } from './AnalyseView';
import { fmt } from './format';
import { agrees, busy, type ColourBy, defaultColourBy, dugTo, ganttData, hourWhen, PERIOD_KEYS, PERIOD_WORDS, type PeriodKey, periodNumberColumn, periodSpan, taskColours } from './schedulePeriods';
import { RibbonGroup, RibbonRow } from './TableRibbon';

echarts.use([BarChart, CustomChart, GridComponent, TooltipComponent, MarkAreaComponent, DataZoomComponent, CanvasRenderer]);

/** What the Results tab is looking at: the periods, the one picked (an index), what colours the bars, and the blocks in 3D. */
export interface ResultsLook {
  kind: PeriodKey;
  pick: number;
  colourBy: ColourBy | null;
  blocks: boolean;
}

export const NEW_LOOK: ResultsLook = { kind: 'by month', pick: 0, colourBy: null, blocks: false };

/** A schedule's results, read again whenever an object changes (a run again revises its tables): undefined while read, or
 * with no id (the tab not in front). */
export function useResultsView(id: string | null): { view: ScheduleResultsView | null | undefined; error: string | null } {
  const { summary } = useWorkspace();
  const [view, setView] = useState<ScheduleResultsView | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const changed = (summary?.objects ?? []).map((o) => `${o.id}:${o.revision}`).join(',');
  useEffect(() => {
    let live = true;
    if (!id) return;
    scheduleResults(id)
      .then((v) => live && (setView(v), setError(null)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [id, changed]);
  return { view, error };
}

/** The Results tab's ribbon groups beside its tables: the periods, what colours the bars, and the blocks in 3D. */
export function ResultsRibbon({ view, look, onLook }: { view: ScheduleResultsView; look: ResultsLook; onLook: (l: ResultsLook) => void }) {
  const by = look.colourBy ?? defaultColourBy(view);
  return (
    <>
      <RibbonGroup name="Periods">
        <Choice value={look.kind} options={PERIOD_KEYS} labels={PERIOD_WORDS} onChange={(kind) => onLook({ ...look, kind, pick: 0 })} label="What the charts, the slider and the blocks go by: months, quarters or years" />
      </RibbonGroup>
      <RibbonGroup name="Bars by">
        <Select className="h-7 w-32" aria-label="What colours each task's bar on the units chart" value={String(by)} onChange={(e) => onLook({ ...look, colourBy: e.target.value === 'process' ? 'process' : Number(e.target.value) })} data-slot="schedule-colour-by">
          {view.levels.map((l, k) => (
            <option key={l} value={k}>
              {l}
            </option>
          ))}
          <option value="process">Process</option>
        </Select>
      </RibbonGroup>
      <RibbonGroup name="In 3D">
        <RibbonRow>
          <Check checked={look.blocks} disabled={!view.by_leaf} onChange={(blocks) => onLook({ ...look, blocks })} label="Colour the design's blocks by the period they were dug, up to the one picked; the rest keep their layer's colour" slot="schedule-blocks">
            <span>Blocks by when dug</span>
          </Check>
        </RibbonRow>
      </RibbonGroup>
    </>
  );
}

/**
 * The Results tab (decision 0100, S2): what each period did a process at a time, every task a bar on its unit, the
 * period picked by a click or the slider, and what the schedule did against the table and each unit's hours. All of it
 * read from the tables the run wrote.
 */
export function ResultsBody({ view, look, onLook }: { view: ScheduleResultsView; look: ResultsLook; onLook: (l: ResultsLook) => void }) {
  const { colourBlocksByField, fieldColoured } = useWorkspace();
  const periods = view.periods.find((p) => p.what === look.kind) ?? view.periods[0];
  const pick = Math.min(look.pick, Math.max(0, (periods?.labels.length ?? 1) - 1));
  const by = look.colourBy ?? defaultColourBy(view);
  const colours = useMemo(() => taskColours(view, by), [view, by]);
  const setPick = (k: number) => onLook({ ...look, pick: k });

  // The blocks in 3D take the period each was dug in, up to the one picked; off, they go back to their layers'.
  const byLeaf = view.by_leaf;
  const column = periodNumberColumn(periods?.what ?? 'by month');
  const ours = !!fieldColoured && fieldColoured.table === byLeaf;
  useEffect(() => {
    if (!byLeaf) return;
    if (look.blocks) colourBlocksByField({ table: byLeaf, column, byBlock: true, upTo: pick + 1 });
    else if (ours) colourBlocksByField(null);
  }, [look.blocks, byLeaf, column, pick]);

  if (!periods) return <div className="p-3 text-muted-foreground">The run wrote no period tables: run it again.</div>;
  const leaves = periods.dug.reduce((a, b) => a + b, 0);
  const [from, to] = periodSpan(periods, pick, view.end_hour);
  const label = periods.labels[pick] ?? '';
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto p-3 [&>*]:shrink-0" data-slot="schedule-results" data-tasks={view.tasks.start.length} data-units={view.units.length} data-pick={label}>
      <div className="text-muted-foreground">
        <span className="font-medium text-foreground">{view.start}</span> to <span className="font-medium text-foreground">{view.end}</span> · {view.tasks.start.length.toLocaleString()} tasks on {view.units.length} unit{view.units.length === 1 ? '' : 's'} · {view.leaves.length.toLocaleString()} leaves
      </div>
      <div className="grid min-h-0 grid-cols-[minmax(16rem,22rem)_minmax(0,1fr)] items-start gap-3">
        <Card title={`By ${PERIOD_WORDS[periods.what].toLowerCase()}`} note="Click a bar to pick its period">
          <PeriodBars view={view} periods={periods} pick={pick} onPick={setPick} />
        </Card>
        <Card title="Units" note={`every task a bar, coloured by ${by === 'process' ? 'process' : view.levels[by]}; hover for why it started then`}>
          <Gantt view={view} colours={colours.of} span={[from, to]} />
          <Legend keys={colours.keys} />
        </Card>
      </div>
      <div className="flex items-center gap-3 rounded-md border border-border px-3 py-1.5">
        <span className="shrink-0 font-medium">Up to</span>
        <input type="range" min={0} max={Math.max(0, periods.labels.length - 1)} step={1} value={pick} onChange={(e) => setPick(Number(e.target.value))} aria-label={`The ${PERIOD_WORDS[periods.what].toLowerCase()} picked`} className="h-4 min-w-0 flex-1 accent-primary" data-slot="schedule-slider" />
        <span className="shrink-0 tabular-nums" data-slot="schedule-upto" data-dug={dugTo(periods, pick)}>
          {label} ({periods.from[pick]} to {periods.to[pick]}): {dugTo(periods, pick).toLocaleString()} of {leaves.toLocaleString()} leaves dug
        </span>
      </div>
      <div className="grid grid-cols-2 items-start gap-3">
        <Card title="What it did" note={`the whole schedule, and ${label}`}>
          <DidTable view={view} periods={periods} pick={pick} />
        </Card>
        <Card title="Each unit's hours" note={`worked of operating, to the end and in ${label}`}>
          <UnitsTable view={view} periods={periods} pick={pick} />
        </Card>
      </div>
    </div>
  );
}

function Card({ title, note, children }: { title: string; note?: string; children: React.ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1 rounded-md border border-border p-2">
      <div className="flex items-baseline gap-2">
        <span className="font-semibold">{title}</span>
        {note && <span className="truncate text-muted-foreground">{note}</span>}
      </div>
      {children}
    </div>
  );
}

function palette(el: Element | null): string[] {
  return el?.closest('.dark') ? SERIES_DARK : SERIES_LIGHT;
}

function Legend({ keys }: { keys: string[] }) {
  const box = useRef<HTMLDivElement>(null);
  const colours = palette(box.current);
  const shown = keys.slice(0, 24);
  return (
    <div ref={box} className="flex flex-wrap gap-x-3 gap-y-0.5 text-muted-foreground">
      {shown.map((k, i) => (
        <span key={k} className="flex items-center gap-1">
          <i className="inline-block size-2.5 rounded-sm" style={{ background: colours[i % colours.length] }} />
          {k || '(blank)'}
        </span>
      ))}
      {keys.length > shown.length && <span>and {keys.length - shown.length} more</span>}
    </div>
  );
}

/** A chart that lives as long as its box, resized with it. */
function useChart(onReady?: (c: echarts.ECharts) => void) {
  const box = useRef<HTMLDivElement>(null);
  const chart = useRef<echarts.ECharts | null>(null);
  useEffect(() => {
    if (!box.current) return;
    const c = echarts.init(box.current, undefined, { renderer: 'canvas' });
    chart.current = c;
    onReady?.(c);
    const resize = new ResizeObserver(() => c.resize());
    resize.observe(box.current);
    return () => {
      resize.disconnect();
      c.dispose();
      chart.current = null;
    };
  }, []);
  return { box, chart };
}

/** A bar chart a process, one over another, each on its own axis and unit; the picked period's bars stand out. */
function PeriodBars({ view, periods, pick, onPick }: { view: ScheduleResultsView; periods: PeriodsView; pick: number; onPick: (k: number) => void }) {
  const onPickNow = useRef(onPick);
  onPickNow.current = onPick;
  const { box, chart } = useChart((c) => c.on('click', (e) => typeof e.dataIndex === 'number' && onPickNow.current(e.dataIndex)));
  const n = view.processes.length;
  const each = 150;
  useEffect(() => {
    const c = chart.current;
    if (!c || !box.current) return;
    const ink = cssColour(box.current, '--foreground', '#333');
    const muted = cssColour(box.current, '--muted-foreground', '#777');
    const line = cssColour(box.current, '--border', '#ddd');
    const colours = palette(box.current);
    const grids = view.processes.map((_, p) => ({ left: 56, right: 8, top: 22 + p * each, height: each - 52 }));
    c.setOption(
      {
        animation: false,
        tooltip: { trigger: 'item', valueFormatter: (v: unknown) => fmt(Number(v)) },
        grid: grids,
        xAxis: view.processes.map((_, p) => ({ type: 'category', gridIndex: p, data: periods.labels, axisLabel: { color: muted, fontSize: 10 }, axisLine: { lineStyle: { color: line } } })),
        yAxis: view.processes.map((pr, p) => ({
          type: 'value',
          gridIndex: p,
          name: `${pr.name}, ${pr.unit}`,
          nameTextStyle: { color: ink, align: 'left', padding: [0, 0, 0, -50] },
          axisLabel: { color: muted, fontSize: 10, formatter: (v: number) => fmt(v) },
          splitLine: { lineStyle: { color: line } },
        })),
        series: view.processes.map((pr, p) => ({
          type: 'bar',
          name: pr.name,
          xAxisIndex: p,
          yAxisIndex: p,
          data: periods.done[p].map((v, k) => ({ value: v, itemStyle: { color: colours[p % colours.length], opacity: k === pick ? 1 : 0.45 } })),
        })),
      },
      { notMerge: true },
    );
  }, [view, periods, pick]);
  return <div ref={box} className="w-full" style={{ height: Math.max(1, n) * each }} data-slot="schedule-period-bars" data-periods={periods.labels.length} data-processes={n} />;
}

const escape = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] as string);

function taskHtml(t: TaskWordsView): string {
  const done = t.done === null ? '' : `${fmt(t.done)} ${t.done_unit}`;
  const rate = t.rate === null ? '' : ` at ${fmt(t.rate)} an hour`;
  return [
    `<b>${escape(t.unit)}: ${escape(t.process)} on ${escape(t.words.filter(Boolean).join(' › '))}</b>`,
    `${escape(t.start)} → ${escape(t.finish)}`,
    `${escape(done)}${escape(rate)}${t.hours === null ? '' : `, ${fmt(t.hours)} operating h`}`,
    escape(t.why),
  ].join('<br/>');
}

/** Every task a bar on its unit's row along the clock hours, dated; the picked period shaded; a wheel or drag zooms. */
function Gantt({ view, colours, span }: { view: ScheduleResultsView; colours: number[]; span: [number, number] }) {
  const { box, chart } = useChart();
  const data = useMemo(() => ganttData(view, colours), [view, colours]);
  const rowHeight = 30;
  useEffect(() => {
    const c = chart.current;
    if (!c || !box.current) return;
    const muted = cssColour(box.current, '--muted-foreground', '#777');
    const ink = cssColour(box.current, '--foreground', '#333');
    const line = cssColour(box.current, '--border', '#ddd');
    const pickedFill = cssColour(box.current, '--primary', '#d9a400');
    const fills = palette(box.current);
    const id = view.id;
    c.setOption(
      {
        animation: false,
        grid: { left: 64, right: 12, top: 8, bottom: 44 },
        tooltip: {
          trigger: 'item',
          enterable: false,
          formatter: (p: unknown, ticket: string, callback: (ticket: string, html: string) => void) => {
            const value = (p as { value?: number[] }).value;
            const row = value?.[4];
            if (row === undefined) return '';
            void scheduleTask(id, row)
              .then((t) => callback(ticket, taskHtml(t)))
              .catch((e) => callback(ticket, escape(String(e))));
            return `${escape(view.units[value?.[2] ?? 0] ?? '')}: reading…`;
          },
        },
        dataZoom: [{ type: 'inside', xAxisIndex: 0, filterMode: 'weakFilter' }, { type: 'slider', xAxisIndex: 0, height: 14, bottom: 6, filterMode: 'weakFilter', labelFormatter: (v: number) => hourWhen(view.start, v, false) }],
        xAxis: { type: 'value', min: 0, max: view.end_hour, axisLabel: { color: muted, fontSize: 10, formatter: (v: number) => hourWhen(view.start, v, false), hideOverlap: true }, splitLine: { lineStyle: { color: line } } },
        yAxis: { type: 'category', data: view.units, inverse: true, axisLabel: { color: ink }, axisLine: { lineStyle: { color: line } } },
        series: [
          {
            type: 'custom',
            encode: { x: [0, 1], y: 2 },
            data,
            progressive: 5000,
            renderItem: (params: unknown, api: { value: (i: number) => number; coord: (v: number[]) => number[]; size: (v: number[]) => number[] }) => {
              const unit = api.value(2);
              const a = api.coord([api.value(0), unit]);
              const b = api.coord([api.value(1), unit]);
              const h = api.size([0, 1])[1] * 0.62;
              const cs = (params as { coordSys: { x: number; y: number; width: number; height: number } }).coordSys;
              const shape = echarts.graphic.clipRectByRect({ x: a[0], y: a[1] - h / 2, width: Math.max(1, b[0] - a[0]), height: h }, cs);
              return shape && { type: 'rect', shape, style: { fill: fills[api.value(3) % fills.length] } };
            },
            markArea: { silent: true, itemStyle: { color: pickedFill, opacity: 0.14 }, data: [[{ xAxis: span[0] }, { xAxis: span[1] }]] },
          },
        ],
      },
      { notMerge: true },
    );
  }, [view, data, span[0], span[1]]);
  return <div ref={box} className="w-full" style={{ height: view.units.length * rowHeight + 60 }} data-slot="schedule-gantt" data-tasks={data.length} data-colours={new Set(colours).size} />;
}

const share = (x: number | null) => (x === null ? '—' : `${Math.round(x * 100)} %`);

function DidTable({ view, periods, pick }: { view: ScheduleResultsView; periods: PeriodsView; pick: number }) {
  return (
    <table className="w-full text-xs tabular-nums">
      <thead className="text-muted-foreground">
        <tr>
          <th className="text-left font-normal">Process</th>
          <th className="text-right font-normal">Done</th>
          <th className="text-right font-normal">In the table</th>
          <th />
          <th className="text-right font-normal">In {periods.labels[pick]}</th>
        </tr>
      </thead>
      <tbody>
        {view.processes.map((p, k) => {
          const same = agrees(p.done, p.in_table);
          return (
            <tr key={p.name} className="border-t border-border" data-slot="schedule-did" data-process={p.name} data-agrees={same === null ? 'unknown' : same ? 'yes' : 'no'}>
              <td title={`From ${p.field}`}>{p.name}</td>
              <td className="text-right">
                {fmt(p.done)} {p.unit}
              </td>
              <td className="text-right">{p.in_table === null ? '—' : fmt(p.in_table)}</td>
              <td className={cn('pl-2', same === false ? 'text-destructive' : 'text-ok')}>{same === null ? '' : same ? 'equal' : 'differs'}</td>
              <td className="text-right">{fmt(periods.done[k]?.[pick] ?? 0)}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

function UnitsTable({ view, periods, pick }: { view: ScheduleResultsView; periods: PeriodsView; pick: number }) {
  return (
    <table className="w-full text-xs tabular-nums">
      <thead className="text-muted-foreground">
        <tr>
          <th className="text-left font-normal">Unit</th>
          <th className="text-right font-normal">Tasks</th>
          <th className="text-right font-normal">Worked h</th>
          <th className="text-right font-normal">Operating h</th>
          <th className="text-right font-normal">Busy</th>
          <th className="text-right font-normal">Busy in {periods.labels[pick]}</th>
        </tr>
      </thead>
      <tbody>
        {view.unit_hours.map((u, k) => (
          <tr key={u.unit} className="border-t border-border" data-slot="schedule-unit-hours" data-unit={u.unit}>
            <td>{u.unit}</td>
            <td className="text-right">{u.tasks.toLocaleString()}</td>
            <td className="text-right">{fmt(u.worked)}</td>
            <td className="text-right">{fmt(u.operating)}</td>
            <td className="text-right">{share(busy(u.worked, u.operating))}</td>
            <td className="text-right">{share(busy(periods.worked[k]?.[pick] ?? 0, periods.operating[k]?.[pick] ?? 0))}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
