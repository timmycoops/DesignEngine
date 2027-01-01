import { BarChart, CustomChart } from 'echarts/charts';
import { DataZoomComponent, GridComponent, MarkAreaComponent, TooltipComponent } from 'echarts/components';
import * as echarts from 'echarts/core';
import { CanvasRenderer } from 'echarts/renderers';
import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { type ColourBy as Solids, type DateStep, type PeriodsView, type ScheduleResultsView, scheduleResults, scheduleTask, type TaskWordsView } from '@/bridge';
import { amountsAxis, escaped, inkAt, namesAxis, room, tipAt, useChart } from '@/design-system/chart';
import { Card, Check, Choice, Figure, type Menu, PanelButton, RightClickMenu, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { dateHour, goToHour, onDate, periodKind, setPeriodKind } from '@/workspace/scheduleDate';
import { SERIES_DARK, SERIES_LIGHT } from './analyse';
import { useColourThis, useNameFills } from './ColourThis';
import { legendFor, placesBy } from './colourSums';
import { datesSaid, fmt, numbered, periodWords, timeWords, unitName } from './format';
import { focusPart } from '@/workspace/scheduleSide';
import { hideKey } from './playSums';
import { measureFigure } from './measureSums';
import { dugInAll, outputBars, outputLead } from './outputSums';
import { byStart, leafSpans, leafState, startedBy, stripRatio, underWay } from './scheduleNow';
import { type ColourBy, defaultColourBy, dugTo, ganttData, hourWhen, PERIOD_WORDS, type PeriodKey, periodAt, periodSpan, shownBy, taskColours, tickedKeys } from './schedulePeriods';
import { Words } from './ScheduleTrucks';
import { RibbonGroup, RibbonRow } from './TableRibbon';
import { revisionsOf } from './objectsOnce';
import { useMeasures } from './useMeasures';

echarts.use([BarChart, CustomChart, GridComponent, TooltipComponent, MarkAreaComponent, DataZoomComponent, CanvasRenderer]);

/** What the dock's results show (decision 0123, point 8). */
export type ResultsShow = 'summary' | 'log' | 'leaves';
const SHOWS: readonly ResultsShow[] = ['summary', 'log', 'leaves'];
const SHOW_WORDS: Record<ResultsShow, string> = { summary: 'Summary', log: 'Lines', leaves: 'By leaf' };

/** What the Results tab is looking at: which view, what colours the bars, and keeping the rows under way in sight. The periods and the one at the date are the Schedule side's (`scheduleDate`). */
export interface ResultsLook {
  show: ResultsShow;
  colourBy: ColourBy | null;
  follow: boolean;
}

export const NEW_LOOK: ResultsLook = { show: 'summary', colourBy: null, follow: true };

/** A schedule's results, read again whenever an object changes (a run again revises its tables): undefined while read, or
 * with no id (the tab not in front). */
export function useResultsView(id: string | null): { view: ScheduleResultsView | null | undefined; error: string | null } {
  const { summary } = useWorkspace();
  const [view, setView] = useState<ScheduleResultsView | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const changed = revisionsOf(summary?.objects);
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

/** The date and the kind of period, as the Schedule side's timeline has them. */
export function useScheduleDate(): { hour: number; kind: PeriodKey } {
  const hour = useSyncExternalStore(onDate, dateHour);
  const kind = useSyncExternalStore(onDate, periodKind);
  return { hour, kind };
}

/** The period's own step of a date legend; a shift or a week is the scenario's period as words. */
const DATE_STEPS: Partial<Record<PeriodKey, DateStep>> = { 'by month': 'month', 'by quarter': 'quarter', 'by year': 'year' };

/** The Results tab's ribbon groups beside its tables: what it shows, the periods, what colours the bars, following the
 * date, and the solids in the view. */
export function ResultsRibbon({ view, look, onLook }: { view: ScheduleResultsView; look: ResultsLook; onLook: (l: ResultsLook) => void }) {
  const by = look.colourBy ?? defaultColourBy(view);
  const { kind: asked } = useScheduleDate();
  const kind = shownBy(view, asked)?.what ?? asked;
  // The solids in the view by when they were dug (decision 0140), in the periods picked here.
  const { colouring } = useWorkspace();
  const step = DATE_STEPS[kind];
  const when: Solids = { from: 'run', schedule: view.id, what: step ? 'date_dug' : 'period' };
  const legend = legendFor(colouring.held, 'Date dug');
  const coloured = placesBy(colouring.held.rules ?? [], when).length > 0 && (!step || legend.dates === step);
  const colour = () => void colouring.toggle(when, null, step && !coloured ? { ...legend, dates: step } : undefined);
  return (
    <>
      <RibbonGroup name="Show">
        <Choice value={look.show} options={SHOWS} labels={SHOW_WORDS} onChange={(show) => onLook({ ...look, show })} label="What the run dug, with every task on its unit and a row a period; the output's lines; or a row a leaf: each at the timeline's date" />
      </RibbonGroup>
      <RibbonGroup name="Reporting fields">
        <RibbonRow>
          <span className="max-w-56 truncate text-muted-foreground" title={view.fields.map((f) => `${f.name}, by ${f.process}: ${f.rule}`).join('\n') || (view.measured ? "Each process and the table's measures" : 'Each process and the strip ratio')} data-slot="schedule-fields-shown" data-fields={view.fields.length}>
            {view.fields.length ? view.fields.map((f) => f.name).join(', ') : view.measured ? 'each process, measures' : 'each process, strip ratio'}
          </span>
          <PanelButton row onClick={() => focusPart(view.id, 'fields')} title="Tick the reserves table's fields to report, each carried by its process: no run needed" data-slot="schedule-pick-fields">
            Pick…
          </PanelButton>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Periods">
        <Choice value={kind} options={tickedKeys(view)} labels={PERIOD_WORDS} onChange={setPeriodKind} label="What the reports, the period rows and the blocks go by: each period ticked under Reports" />
      </RibbonGroup>
      {look.show === 'summary' && (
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
      )}
      <RibbonGroup name="Date">
        <RibbonRow>
          <Check checked={look.follow} onChange={(follow) => onLook({ ...look, follow })} label="Keep the rows under way at the date in sight as the date moves" slot="schedule-follow-rows">
            <span>Keep in sight</span>
          </Check>
          <Check checked={coloured} onChange={colour} label="Colour the solids in the view by when they were dug, a colour each period picked here: on Design, and on the pit here where Colour by shows your colours" slot="schedule-blocks">
            <span>Solids by when dug</span>
          </Check>
        </RibbonRow>
      </RibbonGroup>
    </>
  );
}

/**
 * The Output page (decision 0100, S2; 0123, SS4; 0149): what the run dug and when it finishes, its waste by period, every task
 * a bar on its unit and a row a period, all on one page; or the output's lines, or a row a leaf. Each follows the timeline's
 * date: the period it's in shaded, the rows under way marked and kept in sight. A row's click, or a bar's, takes the date
 * there. All of it read from the tables the run wrote.
 */
export function ResultsBody({ view, look, table }: { view: ScheduleResultsView; look: ResultsLook; table: string | null }) {
  const colourThis = useColourThis();
  const { hour, kind } = useScheduleDate();
  const periods = shownBy(view, kind);
  // None once its shifts, days or weeks have stopped.
  const past = !!periods && periods.until < view.end_hour && hour > periods.until;
  const pick = !periods ? 0 : past ? -1 : periodAt(periods.edges, hour);
  const measures = useMeasures(view, periods?.what);

  if (!periods) return <div className="p-3 text-muted-foreground">The output has no tasks to cut into periods: run it again.</div>;
  // A year has every leaf: shifts, days and weeks may stop before the last of them.
  const leaves = (view.periods.find((p) => p.what === 'by year') ?? periods).dug.reduce((a, b) => a + b, 0);
  const label = periods.labels[pick] ?? '';
  const dug = dugTo(periods, past ? periods.labels.length - 1 : pick);
  const tasks = `${numbered(view.unit_hours.reduce((n, u) => n + u.tasks, 0), 'task')} on ${numbered(view.units.length, 'unit')}`;
  const upto = (
    <p className="shrink-0 text-muted-foreground">
      <span className="font-medium text-foreground">{timeWords(view.start)}</span> to <span className="font-medium text-foreground">{timeWords(view.end)}</span>
      {look.show !== 'summary' && ` · ${tasks}`} · at {hourWhen(view.start, hour)}, {past ? `after its ${PERIOD_WORDS[periods.what].toLowerCase()}s stop on ${hourWhen(view.start, periods.until)}` : <>in <span className="font-medium text-foreground">{periodWords(label)}</span></>}:{' '}
      <span data-slot="schedule-upto" data-dug={dug}>
        {dug.toLocaleString('en-AU')} of {leaves.toLocaleString('en-AU')} leaves dug by {past ? 'then' : 'its end'}
      </span>
    </p>
  );
  // Right-clicked, a chart's key or a heading colours the solids by what it's of: a unit, a process or a level.
  const menuFor = (target: HTMLElement): Menu | null => {
    const of = target.closest<HTMLElement>('[data-colours]')?.dataset.colours;
    if (of === undefined) return null;
    if (of === 'digger' || of === 'process') return { kind: of, title: of === 'digger' ? 'Digger' : 'Process', lines: [colourThis({ from: 'run', schedule: view.id, what: of }).line] };
    return table === null || !view.levels.includes(of) ? null : { kind: 'level', title: of, lines: [colourThis({ from: 'field', table, column: of }).line] };
  };
  return (
    <RightClickMenu menuFor={menuFor}>
    <div className={cn('flex min-h-0 flex-1 flex-col p-3', look.show === 'summary' ? 'gap-3 overflow-auto' : 'gap-2')} data-slot="schedule-results" data-tasks={view.tasks.start.length} data-units={view.units.length} data-pick={label} data-show={look.show}>
      {look.show === 'summary' ? <Opening view={view} tasks={tasks} measures={measures}>{upto}</Opening> : upto}
      {view.fields_said.length > 0 && (
        <div className="shrink-0 text-warning" data-slot="schedule-results-fields-said" title={view.fields_said.join('\n')}>
          Reporting fields: {view.fields_said[0]}
          {view.fields_said.length > 1 ? ` (and ${view.fields_said.length - 1} more, on Reporting fields)` : ''}
        </div>
      )}
      {look.show === 'summary' && measures.said.length > 0 && (
        <div className="shrink-0 text-warning" data-slot="schedule-measures-said" title={measures.said.join('\n')}>
          {measures.said[0]}
          {measures.said.length > 1 ? ` (and ${measures.said.length - 1} more)` : ''}
        </div>
      )}
      {look.show === 'summary' && (
        <>
          <ByPeriod view={view} periods={periods} />
          <GanttCard view={view} look={look} span={past ? [hour, hour] : periodSpan(periods, pick)} hour={hour} />
          <section className="flex shrink-0 flex-col gap-1" style={{ height: Math.min(periods.labels.length * ROW + 52, 440) }} data-slot="schedule-periods">
            <h3 className="font-semibold">
              Every {PERIOD_WORDS[periods.what].toLowerCase()}
              {periods.until < view.end_hour && <span className="font-normal text-muted-foreground" data-slot="periods-stop"> to {hourWhen(view.start, periods.until)}, of a run to {timeWords(view.end)}</span>}
            </h3>
            <PeriodRows view={view} periods={periods} measures={measures} pick={pick} follow={look.follow} />
          </section>
        </>
      )}
      {look.show === 'log' && <EventLog view={view} hour={hour} follow={look.follow} />}
      {look.show === 'leaves' && <LeafRows view={view} hour={hour} follow={look.follow} />}
    </div>
    </RightClickMenu>
  );
}

type Measured = ReturnType<typeof useMeasures>;

/** What the run came to, over the page: the sentence, then the table's own measures, or the strip ratio where it has none, and
 * how much work it was. */
function Opening({ view, tasks, measures, children }: { view: ScheduleResultsView; tasks: string; measures: Measured; children: React.ReactNode }) {
  const lead = useMemo(() => outputLead(view), [view]);
  const { ratio } = dugInAll(view);
  const [count, on] = tasks.split(' on ');
  return (
    <div className="flex shrink-0 flex-col gap-2">
      <p className="max-w-[82ch] text-base" data-slot="output-lead" data-lead={lead.map((s) => s.words).join('')}>
        <Words said={lead} />
      </p>
      <div className="flex flex-wrap gap-x-10 gap-y-1">
        {measures.measures.map((m) => (
          <span key={m.name} data-slot="output-measure" data-name={m.name} data-whole={m.whole ?? ''}>
            <Figure under value={measureFigure(m.whole)}>
              {m.name}
              {m.unit && `, ${unitName(m.unit)}`}
            </Figure>
          </span>
        ))}
        {!measures.own && ratio !== null && (
          <Figure under value={fmt(ratio, 2)}>
            strip ratio, BCM/t
          </Figure>
        )}
        <Figure under value={count}>
          on {on}
        </Figure>
      </div>
      {children}
    </div>
  );
}

/** More bars than this have no room for a number over each: it's in the tip. */
const MOST_NUMBERED = 40;

/** The run's waste as a bar a period, its number over each where they fit; a bar's click takes the date to its start. */
function ByPeriod({ view, periods }: { view: ScheduleResultsView; periods: PeriodsView }) {
  const bars = useMemo(() => outputBars(view, periods), [view, periods]);
  const fills = useNameFills('Process', view.processes.map((p) => p.name));
  const fill = fills[view.processes.findIndex((p) => p.name === bars?.process)];
  const edges = useRef(periods.edges);
  edges.current = periods.edges;
  const { box, chart } = useChart((c) => c.on('click', (e) => typeof e.dataIndex === 'number' && goToHour(edges.current[e.dataIndex] ?? 0)));
  const places = bars && Math.max(...bars.values) < 10 ? 1 : 0;
  useEffect(() => {
    if (!chart.current || !box.current || !bars) return;
    const ink = inkAt(box.current);
    const names = periods.labels.map(periodWords);
    chart.current.setOption(
      {
        animation: false,
        grid: room(52, { top: 22 }),
        tooltip: tipAt((k) => `<b>${escaped(names[k] ?? '')}</b><br/>${fmt(bars.values[k] ?? 0, places)} ${bars.unit}`),
        xAxis: namesAxis(ink, names),
        yAxis: amountsAxis(ink, { label: { formatter: (v: number) => fmt(v, v > 0 && v < 10 ? 1 : 0) } }),
        series: [{ type: 'bar', name: bars.what, data: bars.values, barMaxWidth: 64, barCategoryGap: '28%', itemStyle: { color: fill, borderRadius: [3, 3, 0, 0] }, label: { show: bars.values.length <= MOST_NUMBERED, position: 'top', color: ink.words, fontSize: 12, formatter: (p: { value: number }) => (p.value > 0 ? fmt(p.value, places) : '') }, labelLayout: { hideOverlap: true } }],
      },
      { notMerge: true },
    );
  }, [bars, periods, fill, places]);
  if (!bars) return null;
  return (
    <Card slot="output-by-period" title={`${bars.what} ${periods.what}`} small={bars.unit} className="shrink-0">
      <div ref={box} className="h-52 w-full" role="img" aria-label={`${bars.what} in each period, the same as in the rows below`} data-slot="output-bars" data-periods={bars.values.length} data-total={bars.values.reduce((a, v) => a + v, 0)} data-unit={bars.unit} />
    </Card>
  );
}

function GanttCard({ view, look, span, hour }: { view: ScheduleResultsView; look: ResultsLook; span: [number, number]; hour: number }) {
  const by = look.colourBy ?? defaultColourBy(view);
  const colours = useMemo(() => taskColours(view, by), [view, by]);
  // The solids' colours for them (decision 0140).
  const field = by === 'process' ? 'Process' : view.levels[by];
  const fills = useNameFills(field, colours.keys);
  return (
    <Card
      title="What each unit was on"
      tip="Every task is a bar. The period at the date is shaded, and the date is the line. Hover a bar for why it started then; click it to go to its start. Ctrl and the wheel zoom it, and a drag moves along; so does the slider under it."
      small={`by ${by === 'process' ? 'process' : view.levels[by]}`}
      slot="gantt-card"
      className="shrink-0"
      bodyClassName="flex flex-col gap-1"
    >
      <Gantt view={view} colours={colours.of} fills={fills} span={span} hour={hour} />
      <Legend keys={colours.keys} fills={fills} of={by === 'process' ? 'process' : field} walks={view.deadheads.length > 0} />
    </Card>
  );
}

function palette(el: Element | null): string[] {
  return el?.closest('.dark') ? SERIES_DARK : SERIES_LIGHT;
}

function Legend({ keys, fills, of, walks }: { keys: string[]; fills: readonly string[]; of: string; walks: boolean }) {
  const shown = keys.slice(0, 24);
  return (
    <div className="flex flex-wrap gap-x-3 gap-y-0.5 text-muted-foreground" data-slot="schedule-gantt-key" data-colours={of} title={`Right-click to colour the solids by ${of}`}>
      {shown.map((k, i) => (
        <span key={k} className="flex items-center gap-1" data-word={k} data-colour={fills[i]}>
          <i className="inline-block size-2.5 rounded-sm" style={{ background: fills[i] }} />
          {k || '(blank)'}
        </span>
      ))}
      {keys.length > shown.length && <span>and {keys.length - shown.length} more</span>}
      {walks && (
        <span className="flex items-center gap-1" data-slot="schedule-gantt-deadhead" title="The unit walks from one place to another, and digs nothing">
          <i className="inline-block size-2.5 rounded-sm border border-dashed border-muted-foreground" />
          deadhead
        </span>
      )}
    </div>
  );
}

const NONE_HIDDEN: ReadonlySet<string> = new Set();
/** Room at the left of a period's bars for a figure such as 1,200,000. */
const BARS_LEFT = 66;
/**
 * A bar chart a process and a reporting field, one over another, each on its own axis and unit; the picked period a band laid over the bars,
 * moved without drawing them again (the date passes six months a quarter second on the large mine's 123 years).
 */
export function PeriodBars({ view, periods, pick, onPick, each = 150, hidden = NONE_HIDDEN }: { view: ScheduleResultsView; periods: PeriodsView; pick: number; onPick: (k: number) => void; each?: number; hidden?: ReadonlySet<string> }) {
  const onPickNow = useRef(onPick);
  onPickNow.current = onPick;
  const band = useRef<HTMLDivElement>(null);
  const pickNow = useRef(pick);
  pickNow.current = pick;
  const place = (c: echarts.ECharts) => {
    const b = band.current;
    if (!b) return;
    const n = Math.max(1, periods.labels.length);
    const width = (c.getWidth() - BARS_LEFT - 6) / n;
    const x = c.convertToPixel({ xAxisIndex: 0 }, pickNow.current) as number;
    b.style.display = Number.isFinite(x) ? '' : 'none';
    b.style.left = `${x - width / 2}px`;
    b.style.width = `${Math.max(2, width)}px`;
  };
  const { box, chart } = useChart((c) => {
    c.on('click', (e) => typeof e.dataIndex === 'number' && onPickNow.current(e.dataIndex));
    c.on('finished', () => place(c));
  });
  // A chart a process, then a chart a reporting field (0130, S4), each its own axis and unit.
  const charts = [
    ...view.processes.map((pr, p) => ({ key: hideKey('process', pr.name), field: false, at: p, name: `${pr.name}, ${unitName(pr.unit)}`, data: periods.done[p] as (number | null)[] })),
    ...view.fields.map((f, j) => ({ key: hideKey('field', f.name), field: true, at: view.processes.length + j, name: f.unit ? `${f.name}, ${unitName(f.unit)}` : f.name, data: periods.fields[j] ?? [] })),
  ].filter((c) => !hidden.has(c.key));
  const n = charts.length;
  const processFills = useNameFills('Process', view.processes.map((p) => p.name));
  useEffect(() => {
    const c = chart.current;
    if (!c || !box.current) return;
    const ink = inkAt(box.current);
    const colours = palette(box.current);
    const grids = charts.map((_, p) => ({ left: BARS_LEFT, right: 6, top: 26 + p * each, height: each - 52 }));
    c.setOption(
      {
        animation: false,
        tooltip: { trigger: 'item', valueFormatter: (v: unknown) => fmt(Number(v), Math.abs(Number(v)) < 100 ? 2 : 0) },
        grid: grids,
        xAxis: charts.map((_, p) => namesAxis(ink, periods.labels.map(periodWords), { gridIndex: p })),
        yAxis: charts.map((ch, p) =>
          amountsAxis(ink, {
            gridIndex: p,
            name: ch.name,
            nameGap: 8,
            nameTextStyle: { color: ink.words, fontSize: 12, align: 'left', padding: [0, 0, 0, 6 - BARS_LEFT] },
            splitNumber: each < 130 ? 2 : 4,
            label: { formatter: (v: number) => fmt(v, ch.field && Math.abs(v) < 1_000 ? (Math.abs(v) < 10 ? 2 : 1) : 0) },
            scale: ch.field,
          }),
        ),
        series: charts.map((ch, p) => ({ type: 'bar', name: ch.name, xAxisIndex: p, yAxisIndex: p, data: ch.data.map((x) => (x == null ? '-' : x)), itemStyle: { color: processFills[ch.at] ?? colours[ch.at % colours.length], opacity: 0.8 } })),
      },
      { notMerge: true },
    );
  }, [view, periods, each, processFills, hidden]);
  useEffect(() => {
    if (chart.current) place(chart.current);
  }, [pick]);
  return (
    <div className="relative w-full">
      <div ref={box} className="w-full" style={{ height: Math.max(1, n) * each }} data-slot="schedule-period-bars" data-periods={periods.labels.length} data-processes={view.processes.length} data-fields={view.fields.length} data-charts={n} data-pick={pick} />
      <div ref={band} className="pointer-events-none absolute inset-y-0 rounded-sm bg-primary/20 ring-1 ring-primary/60" data-slot="schedule-period-band" />
    </div>
  );
}

const escape = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] as string);

function taskHtml(t: TaskWordsView): string {
  const done = t.done === null ? '' : `${fmt(t.done)} ${unitName(t.done_unit)}`;
  const rate = t.rate === null ? '' : ` at ${fmt(t.rate)} an hour`;
  return [
    `<b>${escape(t.unit)}: ${escape(t.process)} on ${escape(t.words.filter(Boolean).join(' › '))}</b>`,
    `${escape(timeWords(t.start))} → ${escape(timeWords(t.finish))}`,
    `${escape(done)}${escape(rate)}${t.hours === null ? '' : `, ${fmt(t.hours)} operating h`}`,
    escape(datesSaid(t.why)),
  ].join('<br/>');
}

/**
 * Every task a bar on its unit's row along the clock hours, dated; the period at the date shaded; Ctrl with the wheel zooms, as the wheel alone
 * scrolls the page.
 * The date is a line laid over the chart, moved without drawing the bars again (the large mine has 140,000 of them).
 */
function Gantt({ view, colours, fills, span, hour }: { view: ScheduleResultsView; colours: number[]; fills: readonly string[]; span: [number, number]; hour: number }) {
  const line = useRef<HTMLDivElement>(null);
  const shade = useRef<HTMLDivElement>(null);
  const hourNow = useRef(hour);
  hourNow.current = hour;
  const spanNow = useRef(span);
  spanNow.current = span;
  // The date's line and its period's shading laid over the bars, moved without drawing them again.
  const place = (c: echarts.ECharts) => {
    const at = line.current;
    const box = shade.current;
    if (!at || !box) return;
    const [left, right] = [64, c.getWidth() - 12];
    const x = c.convertToPixel({ xAxisIndex: 0 }, hourNow.current) as number;
    at.style.display = Number.isFinite(x) && x >= left && x <= right ? '' : 'none';
    at.style.left = `${x}px`;
    const a = Math.max(left, c.convertToPixel({ xAxisIndex: 0 }, spanNow.current[0]) as number);
    const b = Math.min(right, c.convertToPixel({ xAxisIndex: 0 }, spanNow.current[1]) as number);
    box.style.display = Number.isFinite(a) && Number.isFinite(b) && b > a ? '' : 'none';
    box.style.left = `${a}px`;
    box.style.width = `${b - a}px`;
  };
  const { box, chart } = useChart((c) => {
    c.on('dataZoom', () => place(c));
    c.on('finished', () => place(c));
    c.on('click', (e) => {
      const value = (e as { value?: number[] }).value;
      if (value) goToHour(value[0]);
    });
  });
  const data = useMemo(() => ganttData(view, colours), [view, colours]);
  const rowHeight = 30;
  useEffect(() => {
    const c = chart.current;
    if (!c || !box.current) return;
    const ink = inkAt(box.current);
    const id = view.id;
    c.setOption(
      {
        animation: false,
        grid: room(64, { bottom: 44 }),
        tooltip: {
          trigger: 'item',
          enterable: false,
          formatter: (p: unknown, ticket: string, callback: (ticket: string, html: string) => void) => {
            const value = (p as { value?: number[] }).value;
            const row = value?.[4];
            if (row === undefined) return '';
            const walk = view.deadheads[row];
            if ((p as { seriesIndex?: number }).seriesIndex === 1)
              return walk ? `<b>${escape(walk.unit)}: deadhead</b><br/>${escape(hourWhen(view.start, walk.start))} → ${escape(hourWhen(view.start, walk.finish))}<br/>${fmt(walk.hours)} operating h` : '';
            void scheduleTask(id, row)
              .then((t) => callback(ticket, taskHtml(t)))
              .catch((e) => callback(ticket, escape(String(e))));
            return `${escape(view.units[value?.[2] ?? 0] ?? '')}: reading…`;
          },
        },
        dataZoom: [{ type: 'inside', xAxisIndex: 0, filterMode: 'weakFilter', zoomOnMouseWheel: 'ctrl' }, { type: 'slider', xAxisIndex: 0, height: 14, bottom: 6, filterMode: 'weakFilter', labelFormatter: (v: number) => hourWhen(view.start, v, false) }],
        xAxis: amountsAxis(ink, { splitNumber: 5, min: 0, max: view.end_hour, label: { formatter: (v: number) => hourWhen(view.start, v, false), hideOverlap: true } }),
        yAxis: namesAxis(ink, view.units, { inverse: true, label: { color: ink.words, hideOverlap: false } }),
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
              return shape && { type: 'rect', shape, style: { fill: fills[api.value(3)] } };
            },
          },
          // The deadheads (0141), dashed: the unit walks and digs nothing.
          {
            type: 'custom',
            encode: { x: [0, 1], y: 2 },
            data: view.deadheads.map((d, k) => [d.start, d.finish, view.units.indexOf(d.unit), 0, k]),
            renderItem: (params: unknown, api: { value: (i: number) => number; coord: (v: number[]) => number[]; size: (v: number[]) => number[] }) => {
              const a = api.coord([api.value(0), api.value(2)]);
              const b = api.coord([api.value(1), api.value(2)]);
              const h = api.size([0, 1])[1] * 0.62;
              const cs = (params as { coordSys: { x: number; y: number; width: number; height: number } }).coordSys;
              const shape = echarts.graphic.clipRectByRect({ x: a[0] + 0.5, y: a[1] - h / 2 + 0.5, width: Math.max(1, b[0] - a[0] - 1), height: h - 1 }, cs);
              if (!shape) return shape;
              const words = shape.width > 58 ? { type: 'text', style: { text: 'deadhead', x: shape.x + shape.width / 2, y: shape.y + shape.height / 2, align: 'center', verticalAlign: 'middle', fill: ink.muted, fontSize: 12 }, silent: true } : null;
              return { type: 'group', children: [{ type: 'rect', shape, style: { fill: 'rgba(127,127,127,0.08)', stroke: ink.muted, lineDash: [3, 2], lineWidth: 1 } }, ...(words ? [words] : [])] };
            },
          },
        ],
      },
      { notMerge: true },
    );
  }, [view, data, fills]);
  useEffect(() => {
    if (chart.current) place(chart.current);
  }, [hour, span[0], span[1]]);
  return (
    <div className="relative w-full shrink-0">
      <div ref={box} className="w-full" style={{ height: view.units.length * rowHeight + 60 }} data-slot="schedule-gantt" data-tasks={data.length} data-deadheads={view.deadheads.length} data-colours={new Set(colours).size} />
      <div ref={shade} className="pointer-events-none absolute bottom-11 top-2 bg-primary/15" data-slot="schedule-gantt-period" />
      <div ref={line} className="pointer-events-none absolute bottom-11 top-2 w-0.5 bg-destructive" data-slot="schedule-gantt-now" />
    </div>
  );
}

// ---- Rows that follow the date ------------------------------------------------------------------------------------------

const ROW = 22;

/**
 * Many rows drawn a screenful at a time: the event log of the large mine is 140,000. `target` is the row to keep in sight
 * as the date moves, while `follow` is on.
 */
function Rows({ count, columns, head, row, target, follow, slot, data }: { count: number; columns: string; head: React.ReactNode; row: (i: number) => React.ReactNode; target: number | null; follow: boolean; slot: string; data?: Record<string, string | number> }) {
  const box = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const [height, setHeight] = useState(400);
  useEffect(() => {
    const b = box.current;
    if (!b) return;
    const resize = new ResizeObserver(() => setHeight(b.clientHeight));
    resize.observe(b);
    return () => resize.disconnect();
  }, []);
  // Kept in sight as the date moves, and as the rows are first laid out or the dock resized. The head row sits over the
  // first row's place, so a row is in sight below it.
  useLayoutEffect(() => {
    const b = box.current;
    if (!b || !follow || target === null || b.clientHeight === 0) return;
    const y = target * ROW;
    if (y < b.scrollTop || y + 2 * ROW > b.scrollTop + b.clientHeight) {
      b.scrollTop = Math.max(0, y - 2 * ROW);
      setTop(b.scrollTop);
    }
  }, [target, follow, height, count]);
  const first = Math.max(0, Math.floor(top / ROW) - 8);
  const last = Math.min(count, Math.ceil((top + height) / ROW) + 8);
  const shown: number[] = [];
  for (let i = first; i < last; i++) shown.push(i);
  return (
    <div ref={box} className="min-h-0 flex-1 overflow-auto rounded-md border border-border tabular-nums" onScroll={(e) => setTop(e.currentTarget.scrollTop)} data-slot={slot} data-rows={count} {...Object.fromEntries(Object.entries(data ?? {}).map(([k, v]) => [`data-${k}`, v]))}>
      <div className="sticky top-0 z-[1] grid gap-x-3 border-b border-border bg-card px-2 py-0.5 text-muted-foreground" style={{ gridTemplateColumns: columns }}>
        {head}
      </div>
      <div className="relative" style={{ height: count * ROW }}>
        {shown.map((i) => (
          <div key={i} className="absolute inset-x-0" style={{ top: i * ROW, height: ROW }}>
            {row(i)}
          </div>
        ))}
      </div>
    </div>
  );
}

/** A reporting field's value as a row shows it: two decimals for a quality or a ratio, whole for tonnes; a dash for none. */
export const fieldWords = measureFigure;

const rowClass = (now: boolean, past: boolean) => cn('grid h-full cursor-pointer items-center gap-x-3 px-2 hover:bg-accent', now && 'bg-primary/15 font-medium', past && !now && 'text-muted-foreground');

/** The event log, a row a task in order of its start: the tasks under way at the date marked "now", those finished pale. */
function EventLog({ view, hour, follow }: { view: ScheduleResultsView; hour: number; follow: boolean }) {
  const t = view.tasks;
  const order = useMemo(() => byStart(t.start), [t.start]);
  const position = useMemo(() => {
    const at = new Int32Array(order.length);
    order.forEach((i, k) => (at[i] = k));
    return at;
  }, [order]);
  const started = startedBy(order, t.start, hour);
  // The first row under way, and how many are: every task looked at, a long one may have started far back.
  let firstNow: number | null = null;
  let under = 0;
  for (let i = 0; i < t.start.length; i++) {
    if (!underWay(t.start[i], t.finish[i], hour)) continue;
    under++;
    if (firstNow === null || position[i] < firstNow) firstNow = position[i];
  }
  const columns = `4rem 6rem minmax(8rem,1fr) 7rem ${view.fields.map(() => '6.5rem ').join('')}8.5rem 8.5rem 2.5rem`;
  return (
    <Rows
      count={order.length}
      columns={columns}
      target={firstNow ?? Math.max(0, started - 1)}
      follow={follow}
      slot="schedule-log"
      data={{ now: under }}
      head={
        <>
          <span data-colours="digger">Unit</span>
          <span data-colours="process">Process</span>
          <span>
            {view.levels.map((l, k) => (
              <span key={l} data-colours={l}>
                {k > 0 && ' › '}
                {l}
              </span>
            ))}
          </span>
          <span className="text-right">Done</span>
          {view.fields.map((f) => (
            <span key={f.name} className="truncate text-right" title={`${f.field}, carried by ${f.process}: ${f.rule}`}>
              {f.name}
              {f.unit ? `, ${unitName(f.unit)}` : ''}
            </span>
          ))}
          <span>Start</span>
          <span>Finish</span>
          <span />
        </>
      }
      row={(k) => {
        const i = order[k];
        const now = underWay(t.start[i], t.finish[i], hour);
        const p = view.processes[t.process[i]];
        return (
          <div className={rowClass(now, t.finish[i] <= hour)} style={{ gridTemplateColumns: columns }} onClick={() => goToHour(t.start[i])} title="Click: the date to its start" data-slot="schedule-log-row" data-now={now ? 'yes' : 'no'}>
            <span className="truncate">{view.units[t.unit[i]]}</span>
            <span className="truncate">{p?.name}</span>
            <span className="truncate">{view.leaves[t.leaf[i]]?.join(' › ')}</span>
            <span className="text-right">
              {fmt(t.done?.[i] ?? 0)} {unitName(p?.unit ?? '')}
            </span>
            {view.fields.map((f) => (
              <span key={f.name} className="text-right tabular-nums">
                {fieldWords(f.each[i])}
              </span>
            ))}
            <span>{hourWhen(view.start, t.start[i])}</span>
            <span>{hourWhen(view.start, t.finish[i])}</span>
            <span className="text-primary">{now ? 'now' : ''}</span>
          </div>
        );
      }}
    />
  );
}

/** A row a period: what each process did, the leaves finished; the period at the date marked. */
function PeriodRows({ view, periods, measures, pick, follow }: { view: ScheduleResultsView; periods: PeriodsView; measures: Measured; pick: number; follow: boolean }) {
  const ratios = periods.labels.map((_, k) => stripRatio(view.processes, view.processes.map((_, j) => periods.done[j]?.[k] ?? 0)));
  const withRatio = !measures.own && ratios.some((r) => r !== null);
  const columns = `5rem 6rem 6rem ${view.processes.map(() => '8rem').join(' ')} ${withRatio ? '5.5rem ' : ''}${measures.measures.map(() => '8rem ').join('')}${view.fields.map(() => '7rem ').join('')}5rem 2.5rem`;
  return (
    <Rows
      count={periods.labels.length}
      columns={columns}
      target={pick < 0 ? null : pick}
      follow={follow}
      slot="schedule-period-rows"
      data={{ now: periods.labels[pick] ?? '' }}
      head={
        <>
          <span>{PERIOD_WORDS[periods.what]}</span>
          <span>From</span>
          <span>To</span>
          {view.processes.map((p) => (
            <span key={p.name} className="text-right">
              {p.name}, {unitName(p.unit)}
            </span>
          ))}
          {withRatio && <span className="text-right">Strip ratio</span>}
          {measures.measures.map((m) => (
            <span key={m.name} className="truncate text-right" title={`${m.name}: the table's own measure, on the totals of what was dug in each`}>
              {m.name}
              {m.unit ? `, ${unitName(m.unit)}` : ''}
            </span>
          ))}
          {view.fields.map((f) => (
            <span key={f.name} className="truncate text-right" title={`${f.field}, carried by ${f.process}: ${f.rule}`}>
              {f.name}
              {f.unit ? `, ${unitName(f.unit)}` : ''}
            </span>
          ))}
          <span className="text-right">Leaves dug</span>
          <span />
        </>
      }
      row={(k) => (
        <div className={rowClass(k === pick, pick < 0 || k < pick)} style={{ gridTemplateColumns: columns }} onClick={() => goToHour(periods.edges[k])} title="Click: the date to its start" data-slot="schedule-period-row" data-now={k === pick ? 'yes' : 'no'}>
          <span>{periodWords(periods.labels[k])}</span>
          <span>{timeWords(periods.from[k])}</span>
          <span>{timeWords(periods.to[k])}</span>
          {view.processes.map((p, j) => (
            <span key={p.name} className="text-right">
              {fmt(periods.done[j]?.[k] ?? 0)}
            </span>
          ))}
          {withRatio && <span className="text-right">{ratios[k]?.ratio == null ? '—' : fmt(ratios[k].ratio, 2)}</span>}
          {measures.measures.map((m) => (
            <span key={m.name} className="text-right" data-slot="schedule-period-measure" data-name={m.name} data-value={m.each[k] ?? ''}>
              {measureFigure(m.each[k])}
            </span>
          ))}
          {view.fields.map((f, j) => (
            <span key={f.name} className="text-right" data-slot="schedule-period-field" data-field={f.name}>
              {fieldWords(periods.fields[j]?.[k] ?? null)}
            </span>
          ))}
          <span className="text-right">{periods.dug[k]?.toLocaleString('en-AU')}</span>
          <span className="text-primary">{k === pick ? 'now' : ''}</span>
        </div>
      )}
    />
  );
}

/** A row a leaf in order of its first start: dug, being dug, or ahead at the date. */
function LeafRows({ view, hour, follow }: { view: ScheduleResultsView; hour: number; follow: boolean }) {
  const spans = useMemo(() => leafSpans(view), [view]);
  const starts = useMemo(() => spans.map((s) => s.start), [spans]);
  const order = useMemo(() => spans.map((_, k) => k), [spans]);
  const started = startedBy(order, starts, hour);
  let firstNow: number | null = null;
  let digging = 0;
  spans.forEach((s, k) => {
    if (leafState(s, hour) !== 'digging') return;
    digging++;
    if (firstNow === null) firstNow = k;
  });
  const columns = `minmax(8rem,1fr) ${view.processes.map(() => '8rem').join(' ')} 8.5rem 8.5rem 4rem`;
  return (
    <Rows
      count={spans.length}
      columns={columns}
      target={firstNow ?? Math.max(0, started - 1)}
      follow={follow}
      slot="schedule-leaf-rows"
      data={{ now: digging }}
      head={
        <>
          <span>{view.levels.join(' › ')}</span>
          {view.processes.map((p) => (
            <span key={p.name} className="text-right">
              {p.name}, {unitName(p.unit)}
            </span>
          ))}
          <span>First start</span>
          <span>Last finish</span>
          <span />
        </>
      }
      row={(k) => {
        const s = spans[k];
        const state = leafState(s, hour);
        return (
          <div className={rowClass(state === 'digging', state === 'dug')} style={{ gridTemplateColumns: columns }} onClick={() => goToHour(s.start)} title="Click: the date to its first start" data-slot="schedule-leaf-row" data-state={state}>
            <span className="truncate">{view.leaves[s.leaf]?.join(' › ')}</span>
            {s.done.map((d, j) => (
              <span key={view.processes[j]?.name ?? j} className="text-right">
                {fmt(d)}
              </span>
            ))}
            <span>{hourWhen(view.start, s.start)}</span>
            <span>{hourWhen(view.start, s.finish)}</span>
            <span className={cn(state === 'digging' && 'text-primary')}>{state === 'digging' ? 'now' : state === 'dug' ? 'dug' : ''}</span>
          </div>
        );
      }}
    />
  );
}
