// The Analyse tab's words and sums (decision 0117, workstream 3b): what a chart form asks for, the chart it makes or
// what it waits for, what a click on a mark picks, and the drawing ECharts is given. The engine works out every mark by
// its field's own rule; nothing here adds a value up.
import { amountsAxis, type Ink, measureAxis, namesAxis, room } from '../design-system/chartParts.ts';
import type { ByPeriod, AnalyseLists, ChartKind, ChartView, MarkRows, TableChart } from '../bridge.ts';
import { timeWords } from './format.ts';
import { pivotField, pivotLevels } from './pivotTable.ts';

/** The categorical colours in fixed order, light and dark (validated: adjacent pairs clear colour-blind and normal sight). */
export const SERIES_LIGHT = ['#257de0', '#f47230', '#00b894', '#f2a600', '#ee7fac', '#008a17', '#6a4ce2', '#ec4647'];
export const SERIES_DARK = ['#338ced', '#e76624', '#00a888', '#d28e05', '#e24d8b', '#0aac23', '#9887ef', '#eb6263'];

export const KINDS: readonly ChartKind[] = ['bars', 'line', 'scatter', 'histogram'];
export const KIND_WORDS: Record<ChartKind, string> = { bars: 'Bars', line: 'Line', scatter: 'Scatter', histogram: 'Histogram' };
export const KIND_HELP: Record<ChartKind, string> = {
  bars: 'A field added up by its own rule along a level or column of words, stacked by another if it adds up',
  line: 'One or more fields along a level, a column of words, or a field in steps',
  scatter: 'One point a row: a field across, another up, coloured by a column of words',
  histogram: "A field's rows in bins, each weighed by the field's own weight, or counted",
};

/** A chart as the form holds it: every box as typed. */
export interface Draft {
  name: string;
  kind: ChartKind;
  fields: string[];
  along: string;
  /** Along the periods a scenario's run dug the rows in (0156), in place of `along`. */
  period: ByPeriod | null;
  by: string;
  step: string;
  countRows: boolean;
  when: Record<string, string>;
}

/**
 * A new chart, drawn at once (0149): bars of ROM coal tonnes, or its first field that adds up, along the strips and stacked by
 * seam where the table has them below the node picked; with no levels given, along its first column of words.
 */
export function newDraft(lists: Pick<AnalyseLists, 'fields' | 'words'>, levels: string[] = [], node: string[] = [], seam: string | null = null): Draft {
  const field = pivotField(lists.fields);
  const { down, across } = levels.length > 0 ? pivotLevels(levels, node, seam) : { down: '', across: lists.words[0] ?? '' };
  return { name: '', kind: 'bars', fields: field ? [field] : [], along: across || down, period: null, by: across ? down : '', step: '', countRows: false, when: {} };
}

/** A saved chart in the form. */
export function draftOf(chart: TableChart): Draft {
  return {
    name: chart.name,
    kind: chart.kind,
    fields: [...chart.fields],
    along: chart.along ?? '',
    period: chart.period ?? null,
    by: chart.by ?? '',
    step: chart.step == null ? '' : String(chart.step),
    countRows: !!chart.count_rows,
    when: { ...(chart.when ?? {}) },
  };
}

/** How many fields a kind takes: bars and a histogram one, a scatter two (across, then up), a line one or more. */
export const fieldsTaken = (kind: ChartKind): { least: number; most: number } =>
  kind === 'scatter' ? { least: 2, most: 2 } : kind === 'line' ? { least: 1, most: 6 } : { least: 1, most: 1 };

/** The field boxes a kind shows: as many as it takes, and for a line one more, empty, while there's room. */
export function fieldBoxes(kind: ChartKind, fields: string[]): string[] {
  const { least, most } = fieldsTaken(kind);
  const kept = fields.filter(Boolean).slice(0, most);
  const shown = kind === 'line' && kept.length < most ? [...kept, ''] : kept;
  while (shown.length < least) shown.push('');
  return shown;
}

/** What a field box is called. */
export const fieldLabel = (kind: ChartKind, i: number): string => (kind === 'scatter' ? (i === 0 ? 'Across' : 'Up') : kind === 'line' ? `Field ${i + 1}` : 'Field');

/** Whether a kind goes along something (bars and a line) and may be split by a column of words (all but a line). */
export const goesAlong = (kind: ChartKind) => kind === 'bars' || kind === 'line';
export const splitsBy = (kind: ChartKind) => kind !== 'line';

/** The id a chart not yet saved is drawn under: the engine reads every id as 32 hex digits. */
export const UNSAVED = '0'.repeat(32);

/** The chart the form makes, or what it waits for, in words. A draft's name isn't needed to draw it, only to save it. */
export function chartOf(draft: Draft, id = UNSAVED): { chart: TableChart } | { wait: string } {
  const { least, most } = fieldsTaken(draft.kind);
  const fields = draft.fields.filter(Boolean).slice(0, most);
  if (fields.length < least) return { wait: draft.kind === 'scatter' ? 'Pick a field across and a field up' : 'Pick a field to chart' };
  const period = goesAlong(draft.kind) ? draft.period : null;
  if (goesAlong(draft.kind) && !draft.along && !period) return { wait: draft.kind === 'bars' ? 'Pick what the bars go along' : 'Pick what the line goes along' };
  let step: number | undefined;
  if (draft.step.trim() && !period) {
    step = Number(draft.step.trim());
    if (!Number.isFinite(step) || step <= 0) return { wait: 'A bin or step width is a number above 0' };
  }
  const usesStep = draft.kind === 'histogram' || draft.kind === 'line';
  const chart: TableChart = {
    id,
    name: draft.name.trim() || 'Chart',
    kind: draft.kind,
    when: Object.keys(draft.when).length > 0 ? draft.when : undefined,
    fields,
    along: goesAlong(draft.kind) && !period ? draft.along : undefined,
    period: period ?? undefined,
    step: usesStep ? step : undefined,
    by: splitsBy(draft.kind) && draft.by ? draft.by : undefined,
    count_rows: draft.kind === 'histogram' ? draft.countRows : undefined,
  };
  return { chart };
}

/** `table.save_chart`'s parameters: a new chart, or the one picked changed (its id). */
export function saveChartParams(table: string, draft: Draft, chart?: string): Record<string, unknown> | null {
  const made = chartOf(draft, chart);
  if (!('chart' in made) || !draft.name.trim()) return null;
  const c = made.chart;
  return {
    table,
    ...(chart ? { chart } : {}),
    name: draft.name.trim(),
    kind: c.kind,
    when: c.when ?? {},
    fields: c.fields,
    ...(c.along ? { along: c.along } : {}),
    ...(c.period ? { period: c.period } : {}),
    ...(c.step != null ? { step: c.step } : {}),
    ...(c.by ? { by: c.by } : {}),
    count_rows: !!c.count_rows,
  };
}

/** `table.save_view`'s parameters from what the grid shows. */
export function gridViewParams(table: string, name: string, grid: { when: Record<string, string>; group: string[]; columns: string[]; sort: { column: string; descending: boolean } | null; by?: ByPeriod | null }, view?: string): Record<string, unknown> {
  return { table, ...(view ? { view } : {}), name: name.trim(), when: grid.when, group: grid.group, columns: grid.columns, ...(grid.sort ? { sort: grid.sort } : {}), ...(grid.by ? { by: grid.by } : {}) };
}

/** What a click on the drawing picks, for the engine: a bar, step or bin by its series and place; a scatter's point by its row. */
export function markAt(view: ChartView, rowsOf: number[][] | null, seriesIndex: number, dataIndex: number): { series: number; mark: number } | null {
  if (view.kind === 'scatter') {
    const row = rowsOf?.[seriesIndex]?.[dataIndex];
    return row == null ? null : { series: 0, mark: row };
  }
  const s = view.series[seriesIndex];
  if (!s || dataIndex < 0 || dataIndex >= s.marks.length || s.marks[dataIndex].rows === 0) return null;
  return { series: seriesIndex, mark: dataIndex };
}

/** A mark in words: `strip 2`, `U on strip 2` for a series of several, `row 12` for a point. */
export function markWords(view: ChartView, series: number, mark: number): string {
  if (view.kind === 'scatter') return `row ${mark + 1}`;
  const place = `${view.across} ${view.categories[mark] ?? ''}`.trim();
  return view.series.length > 1 && view.kind !== 'line' ? `${view.series[series]?.name ?? ''} on ${place}` : place;
}

/** The line over the rows a click shows. */
export function rowsWords(rows: Pick<MarkRows, 'count' | 'rows' | 'solids'>, place: string): string {
  const n = (x: number) => x.toLocaleString('en-AU');
  const head = `${n(rows.count)} row${rows.count === 1 ? '' : 's'} under ${place}`;
  const shown = rows.rows.length < rows.count ? `, the first ${n(rows.rows.length)} shown` : '';
  const solids = `; ${n(rows.solids.length)} solid${rows.solids.length === 1 ? '' : 's'} on them`;
  return head + shown + solids;
}

/** The look a drawing takes, its colours read from the app's own (light or dark). */
export interface ChartLook extends Ink {
  series: string[];
}

const axisName = (name: string, unit: string) => (unit ? `${name} (${unit})` : name);

/** A value as a planner reads it: tonnes and BCM whole, a quality to two places, small numbers to three figures. */
export function valueWords(v: unknown): string {
  if (typeof v !== 'number' || !Number.isFinite(v)) return '';
  const a = Math.abs(v);
  const digits = a >= 1000 ? 0 : a >= 1 ? 2 : 3;
  return v.toLocaleString('en-AU', { maximumFractionDigits: digits, minimumFractionDigits: 0 });
}

/** The words a chart is told apart by, in the order they're drawn, a blank for none: what its colours are asked for by. */
export const toldApart = (view: ChartView): string[] => (view.by === undefined ? [] : view.kind === 'scatter' ? (view.colours ?? []) : view.series.map((s) => (s.name === '(none)' ? '' : s.name)));

/** ECharts' option for a chart worked out, and for a scatter each drawn series' rows (a click finds its row there). */
export function drawing(view: ChartView, look: ChartLook): { option: Record<string, unknown>; rowsOf: number[][] | null } {
  const common = {
    animation: false,
    color: look.series,
    textStyle: { color: look.words, fontSize: 12 },
    // Room under the axis for its name.
    grid: room(8, { right: 16, top: 28, bottom: 28, containLabel: true }),
  };
  const legend = (names: string[]) => (names.length > 1 ? { legend: { top: 0, textStyle: { color: look.words }, data: names } } : {});
  // From the axis to the right, so a long name isn't cut off at the edge.
  const title = { color: look.muted, fontSize: 12, align: 'left' };
  if (view.kind === 'scatter') {
    const [x, y] = view.series;
    const groups = view.colours && view.colours.length > 0 ? view.colours : [''];
    const rowsOf: number[][] = groups.map(() => []);
    const data: [number, number][][] = groups.map(() => []);
    for (const p of view.points ?? []) {
      const g = view.colours && view.colours.length > 0 ? (p.by ?? 0) : 0;
      data[g]?.push([p.x, p.y]);
      rowsOf[g]?.push(p.row);
    }
    const many = (view.points?.length ?? 0) > 5000;
    return {
      rowsOf,
      option: {
        ...common,
        ...legend(groups.filter(Boolean)),
        tooltip: { trigger: 'item', valueFormatter: valueWords },
        xAxis: measureAxis(look, axisName(x?.name ?? '', x?.unit ?? ''), { nameGap: 24, scale: true, splitLine: { lineStyle: { color: look.line } } }),
        yAxis: amountsAxis(look, { splitNumber: 5, name: axisName(y?.name ?? '', y?.unit ?? ''), nameTextStyle: title, scale: true }),
        series: groups.map((g, i) => ({ type: 'scatter', name: g || (y?.name ?? ''), data: data[i], symbolSize: many ? 4 : 8, large: many, itemStyle: { opacity: 0.8 } })),
      },
    };
  }
  const unit = view.series[0]?.unit ?? '';
  const stacked = stacks(view);
  const bar = view.kind === 'bars' || view.kind === 'histogram';
  return {
    rowsOf: null,
    option: {
      ...common,
      ...legend(view.series.map((s) => s.name)),
      tooltip: { trigger: 'axis', axisPointer: { type: bar ? 'shadow' : 'line' }, valueFormatter: valueWords },
      xAxis: namesAxis(look, view.categories, { name: view.across, nameLocation: 'middle', nameGap: 24, nameTextStyle: { color: look.muted, fontSize: 12 } }),
      yAxis: amountsAxis(look, { splitNumber: 5, name: view.series.length === 1 ? axisName(view.series[0].name, unit) : unit, nameTextStyle: title }),
      series: view.series.map((s) => ({
        type: bar ? 'bar' : 'line',
        name: s.name,
        data: s.marks.map((m) => m.value),
        ...(stacked ? { stack: 'all' } : {}),
        ...(bar
          ? { barMaxWidth: 48, barCategoryGap: view.kind === 'histogram' ? '4%' : '30%', itemStyle: { borderRadius: stacked ? 0 : [4, 4, 0, 0], borderColor: 'transparent' } }
          : { symbolSize: 8, lineStyle: { width: 2 }, connectNulls: false }),
      })),
    },
  };
}

/** Whether a chart's bars stack: bars of more than one series, each adding up (the report draws them so too). */
export const stacks = (view: Pick<ChartView, 'kind' | 'series'>): boolean => view.kind === 'bars' && view.series.length > 1 && view.series.every((s) => s.adds_up);

const withUnit = (name: string, unit: string) => (unit ? `${name} (${unit})` : name);
const cellOf = (v: number | null | undefined) => (typeof v === 'number' && Number.isFinite(v) ? String(v) : '');

/**
 * A chart's numbers as Copy numbers puts them on the clipboard, tab separated for Excel (workstream 3c-b): the table
 * under the chart in its report, a row a bar, step or bin and a column a series, then a total column for a stack and
 * a total row for the series that add up (a quality's total isn't the sum of its bars, so its cell is empty), and the
 * rows under each. Values are full, not rounded as the screen writes them, so Excel adds them up exactly. A scatter
 * gives its points drawn, a row each: the row, the two fields and the word it's coloured by.
 */
export function numbersText(view: ChartView, by?: string): string {
  const lines: string[][] = [];
  if (view.kind === 'scatter') {
    const [x, y] = view.series;
    const coloured = !!view.colours && view.colours.length > 0;
    lines.push(['Row', withUnit(x?.name ?? '', x?.unit ?? ''), withUnit(y?.name ?? '', y?.unit ?? ''), ...(coloured ? [by || 'Colour'] : [])]);
    for (const p of view.points ?? []) lines.push([String(p.row + 1), cellOf(p.x), cellOf(p.y), ...(coloured ? [view.colours?.[p.by ?? 0] ?? ''] : [])]);
    return lines.map((l) => l.join('\t')).join('\r\n');
  }
  const total = stacks(view);
  lines.push([view.across, ...view.series.map((s) => withUnit(s.name, s.unit)), ...(total ? [withUnit('Total', view.series[0]?.unit ?? '')] : []), 'Rows']);
  const placeRows = view.categories.map((_, i) => (view.kind === 'bars' ? view.series.reduce((n, s) => n + (s.marks[i]?.rows ?? 0), 0) : (view.series[0]?.marks[i]?.rows ?? 0)));
  view.categories.forEach((place, i) => {
    const values = view.series.map((s) => s.marks[i]?.value);
    const found = values.filter((v): v is number => typeof v === 'number' && Number.isFinite(v));
    lines.push([place, ...values.map(cellOf), ...(total ? [found.length ? String(found.reduce((a, b) => a + b, 0)) : ''] : []), String(placeRows[i])]);
  });
  if (view.categories.length > 0 && view.series.some((s) => s.adds_up)) {
    const sums = view.series.map((s) => (s.adds_up ? s.marks.reduce((a, m) => a + (typeof m.value === 'number' && Number.isFinite(m.value) ? m.value : 0), 0) : null));
    const all = sums.reduce<number>((a, v) => a + (v ?? 0), 0);
    lines.push(['Total', ...sums.map(cellOf), ...(total ? [String(all)] : []), String(placeRows.reduce((a, b) => a + b, 0))]);
  }
  return lines.map((l) => l.join('\t')).join('\r\n');
}

/** A table report's file name as Analyse lists it: its date and time (`4 Dec 2026 13:10`, ` 2` for a second that minute). */
export function reportWhen(name: string): string {
  const at = name.lastIndexOf(' table report ');
  const rest = at >= 0 ? name.slice(at + ' table report '.length) : name;
  const m = /^(\d{4}-\d{2}-\d{2}) (\d{2})(\d{2})(.*)$/.exec(rest);
  return m ? `${timeWords(`${m[1]} ${m[2]}:${m[3]}`)}${m[4]}` : rest;
}
