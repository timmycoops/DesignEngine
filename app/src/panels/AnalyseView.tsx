import { BarChart, LineChart, ScatterChart } from 'echarts/charts';
import { GridComponent, LegendComponent, TooltipComponent } from 'echarts/components';
import * as echarts from 'echarts/core';
import { CanvasRenderer } from 'echarts/renderers';
import { BarChart3, ClipboardCopy, FileText, ImageDown, Plus, Table2, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { type AnalyseLists, type ChartView, type MarkRows, openReport, type ReportFile, reservesFilterRows, tableAnalyse, tableChart, tableChartRows, type TableChart, tableReports, writeTableReport } from '@/bridge';
import { CellInput, Check, Choice, Field, FilterInput, IconButton, ok, PanelButton, refused, type Said, SaidLine, saidOfError, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { setTableView } from '@/workspace/tablesSide';
import { openSheet } from './tableLook';
import { type ChartLook, chartOf, type Draft, draftOf, drawing, fieldBoxes, fieldLabel, goesAlong, KIND_HELP, KIND_WORDS, KINDS, markAt, markWords, newDraft, numbersText, reportWhen, rowsWords, saveChartParams, SERIES_DARK, SERIES_LIGHT, splitsBy } from './analyse';
import { fmt } from './format';
import { askGrid, withRanges } from './ranges';
import { RowsBox } from './RowsBox';
import { takeAskedCheck } from './checks';
import { CheckPane, OutcomeMark, useTableChecks } from './ChecksView';

echarts.use([BarChart, LineChart, ScatterChart, GridComponent, TooltipComponent, LegendComponent, CanvasRenderer]);

/** A table's views, charts, words columns and fields, read again whenever the project changes (0117, workstream 3b). */
export function useTableAnalyse(table: string | null): AnalyseLists | null {
  const { summary } = useWorkspace();
  const [lists, setLists] = useState<AnalyseLists | null>(null);
  const revision = (summary?.objects ?? []).find((o) => o.id === table)?.revision ?? -1;
  useEffect(() => {
    let live = true;
    if (!table) return setLists(null);
    void tableAnalyse(table)
      .then((l) => live && setLists(l))
      .catch(() => live && setLists(null));
    return () => {
      live = false;
    };
  }, [table, revision]);
  return lists;
}

/** What each table's Analyse shows, kept while another tab or table is in front: the chart picked and the form as typed. */
const kept = new Map<string, { picked: string | null; draft: Draft | null; check: string | null }>();

/** A colour of the app's look as `rgb(...)`, for ECharts, which reads no `oklch`. */
function cssColour(at: Element, name: string, fallback: string): string {
  const value = getComputedStyle(at).getPropertyValue(name).trim();
  if (!value) return fallback;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 1;
  const ctx = canvas.getContext('2d');
  if (!ctx) return fallback;
  ctx.fillStyle = fallback;
  ctx.fillStyle = value;
  ctx.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
  return `rgba(${r}, ${g}, ${b}, ${(a / 255).toFixed(3)})`;
}

function lookAt(el: HTMLElement): ChartLook {
  const dark = !!el.closest('.dark');
  return { text: cssColour(el, '--foreground', '#333'), muted: cssColour(el, '--muted-foreground', '#777'), border: cssColour(el, '--border', '#ddd'), series: dark ? SERIES_DARK : SERIES_LIGHT };
}

/**
 * Analyse, a view of a table (decision 0117, workstream 3b): down the left its views and charts by name, with + View and
 * + Chart; the chart picked fills the rest, drawn as its short form changes, saved by name. A click on a bar, point or bin
 * shows its rows under the chart, and Select its solids picks them on Design. A view opens the grid as it was kept.
 */
export function AnalyseView({ table }: { table: { id: string; name: string } }) {
  const { runRecord, setSelection } = useWorkspace();
  const lists = useTableAnalyse(table.id);
  const { reports, writing, writeReport, projectPath } = useTableReports(table, (s) => setSaid(s));
  const [picked, setPicked] = useState<string | null>(() => kept.get(table.id)?.picked ?? null);
  const [draft, setDraft] = useState<Draft | null>(() => kept.get(table.id)?.draft ?? null);
  // A check picked (workstream 4b): its rows in place of the chart. One asked for from Build is taken as Analyse opens.
  const [check, setCheck] = useState<string | null>(() => kept.get(table.id)?.check ?? null);
  const { checks } = useTableChecks(table.id);
  const [said, setSaid] = useState<Said | null>(null);
  useEffect(() => {
    const k = kept.get(table.id);
    setPicked(k?.picked ?? null);
    setDraft(k?.draft ?? null);
    setCheck(takeAskedCheck(table.id) ?? k?.check ?? null);
    setSaid(null);
  }, [table.id]);
  useEffect(() => {
    kept.set(table.id, { picked, draft, check });
  }, [table.id, picked, draft, check]);
  const checked = checks?.find((c) => c.check.id === check) ?? null;
  const saved = lists?.charts.find((c) => c.id === picked) ?? null;
  // The first time a saved chart is picked, or the table opens on none: the first chart, else nothing to draw yet.
  useEffect(() => {
    if (!lists) return;
    if (picked && !saved && draft === null) setPicked(null);
    if (!picked && draft === null && lists.charts.length > 0) {
      setPicked(lists.charts[0].id);
      setDraft(draftOf(lists.charts[0]));
    }
  }, [lists, picked]);
  const pickChart = (c: TableChart) => (setSaid(null), setCheck(null), setPicked(c.id), setDraft(draftOf(c)));
  const newChart = () => lists && (setSaid(null), setCheck(null), setPicked(null), setDraft(newDraft(lists)));
  const openView = (name: string) => {
    const v = lists?.views.find((x) => x.name === name);
    if (!v) return;
    askGrid({ table: table.id, when: v.when ?? {}, then: 'open', group: v.group, columns: v.columns, sort: v.sort });
    setTableView('grid', table.id);
  };
  const run = async (command: string, params: Record<string, unknown>) => {
    const reply = await runRecord(command, params);
    if (reply.error || !reply.record) return setSaid(refused(reply.error ?? 'not done')), null;
    setSaid(ok(reply.record.messages.join(' ') || 'done'));
    return reply.record;
  };
  // The form as it is now, so a save that comes back late picks its chart only if the form hasn't moved on.
  const draftNow = useRef(draft);
  draftNow.current = draft;
  const save = async () => {
    if (!draft) return;
    const params = saveChartParams(table.id, draft, saved?.id);
    if (!params) return setSaid(refused('Give the chart a name to save it'));
    const asked = draft;
    const record = await run('table.save_chart', params);
    // A new chart is picked by its name once the lists come back.
    if (record && !saved && draftNow.current === asked) setPicked(`name:${asked.name.trim()}`);
  };
  useEffect(() => {
    if (picked?.startsWith('name:') && lists) {
      const c = lists.charts.find((x) => x.name === picked.slice(5));
      if (c) setPicked(c.id);
    }
  }, [lists, picked]);
  const remove = async () => {
    if (!saved) return;
    if (await run('table.remove_chart', { table: table.id, chart: saved.id })) {
      setPicked(null);
      setDraft(null);
    }
  };
  if (!lists) return <div className="p-2 text-muted-foreground">Reading the table…</div>;
  return (
    <div className="flex min-h-0 flex-1 text-xs" data-slot="analyse-view" data-table={table.id}>
      <nav className="flex w-52 shrink-0 flex-col gap-0.5 overflow-auto border-r border-border p-1.5" data-slot="analyse-list">
        <div className="flex items-center gap-1 px-1 pt-0.5 text-muted-foreground">
          <span className="font-semibold">Views</span>
          <PanelButton row className="ml-auto h-6" onClick={() => setTableView('grid', table.id)} title="Set the grid's filter, grouping, fields and sort, then Save view… keeps it here by name" data-slot="analyse-new-view">
            <Plus className="size-3" /> View
          </PanelButton>
        </div>
        {lists.views.length === 0 && <div className="px-1 text-muted-foreground">None yet: + View sets one up on the grid.</div>}
        {lists.views.map((v) => (
          <button key={v.id} type="button" className="flex items-center gap-1.5 truncate rounded px-1.5 py-1 text-left hover:bg-accent" title={`Open ${v.name} on the grid`} onClick={() => openView(v.name)} data-slot="analyse-view-item" data-name={v.name}>
            <Table2 className="size-3 shrink-0 text-muted-foreground" /> <span className="truncate">{v.name}</span>
          </button>
        ))}
        <div className="mt-2 flex items-center gap-1 px-1 text-muted-foreground">
          <span className="font-semibold">Charts</span>
          <PanelButton row className="ml-auto h-6" variant={draft && !saved ? 'default' : 'outline'} onClick={newChart} disabled={lists.fields.length === 0} data-slot="analyse-new-chart">
            <Plus className="size-3" /> Chart
          </PanelButton>
        </div>
        {lists.charts.length === 0 && !draft && <div className="px-1 text-muted-foreground">None yet: + Chart draws one.</div>}
        {lists.charts.map((c) => (
          <button
            key={c.id}
            type="button"
            className={cn('flex items-center gap-1.5 truncate rounded px-1.5 py-1 text-left hover:bg-accent', c.id === saved?.id && 'bg-accent font-semibold')}
            onClick={() => pickChart(c)}
            data-slot="analyse-chart-item"
            data-name={c.name}
          >
            <BarChart3 className="size-3 shrink-0 text-muted-foreground" /> <span className="truncate">{c.name}</span>
            <span className="ml-auto shrink-0 text-muted-foreground">{KIND_WORDS[c.kind]}</span>
          </button>
        ))}
        {draft && !saved && (
          <div className="rounded bg-accent px-1.5 py-1 font-semibold" data-slot="analyse-chart-unsaved">
            {draft.name.trim() || 'New chart'} <span className="font-normal text-muted-foreground">(not saved)</span>
          </div>
        )}
        <div className="mt-2 flex items-center gap-1 px-1 text-muted-foreground">
          <span className="font-semibold">Checks</span>
          <PanelButton row className="ml-auto h-6" onClick={() => openSheet(table.id, 'checks')} title="Checks are made and changed in the Checks sheet beside this" data-slot="analyse-new-check">
            <Plus className="size-3" /> Check
          </PanelButton>
        </div>
        {checks && checks.length === 0 && <div className="px-1 text-muted-foreground">None yet: + Check adds one on Build.</div>}
        {(checks ?? []).map((c) => (
          <button
            key={c.check.id}
            type="button"
            className={cn('flex items-center gap-1.5 truncate rounded px-1.5 py-1 text-left hover:bg-accent', c.check.id === checked?.check.id && 'bg-accent font-semibold')}
            title={c.said}
            onClick={() => (setSaid(null), setCheck(c.check.id))}
            data-slot="analyse-check-item"
            data-name={c.check.name}
            data-outcome={c.outcome}
          >
            <OutcomeMark outcome={c.outcome} /> <span className="truncate">{c.check.name}</span>
          </button>
        ))}
        <div className="mt-2 flex items-center gap-1 px-1 text-muted-foreground">
          <span className="font-semibold">Reports</span>
          <PanelButton
            row
            className="ml-auto h-6"
            onClick={() => void writeReport()}
            disabled={writing || !projectPath}
            title={projectPath ? 'Write this table’s report, every saved chart drawn with its numbers under it, beside the project, and open it in your browser' : 'Save the project first: reports go in a folder beside it'}
            data-slot="analyse-write-report"
          >
            <Plus className="size-3" /> {writing ? 'Writing…' : 'Report'}
          </PanelButton>
        </div>
        {!projectPath ? (
          <div className="px-1 text-muted-foreground">Save the project first: reports go in a folder beside it.</div>
        ) : reports.length === 0 ? (
          <div className="px-1 text-muted-foreground">None yet: + Report writes one and opens it.</div>
        ) : (
          <>
            {reports.slice(0, 5).map((r) => (
              <button
                key={r.path}
                type="button"
                className="flex items-center gap-1.5 truncate rounded px-1.5 py-1 text-left hover:bg-accent"
                title={`Open ${r.path} in your browser`}
                onClick={() => void openReport(r.path).catch((e) => setSaid(saidOfError(e)))}
                data-slot="analyse-report-item"
                data-name={r.name}
              >
                <FileText className="size-3 shrink-0 text-muted-foreground" /> <span className="truncate">{reportWhen(r.name)}</span>
              </button>
            ))}
            {reports.length > 5 && <div className="px-1 text-muted-foreground">and {reports.length - 5} older, in the reports folder beside the project</div>}
          </>
        )}
      </nav>
      <div className="flex min-w-0 flex-1 flex-col">
        {checked ? (
          <CheckPane table={table} result={checked} lists={lists} said={said} onSelect={(ids) => (setSelection(ids), setSaid(ok(`${fmt(ids.length)} solid${ids.length === 1 ? '' : 's'} picked on Design`)))} onChange={() => openSheet(table.id, 'checks')} />
        ) : draft ? (
          <ChartPane key={table.id} table={table} lists={lists} draft={draft} onDraft={setDraft} saved={saved} onSave={() => void save()} onRemove={() => void remove()} said={said} onSelect={(ids) => (setSelection(ids), setSaid(ok(`${fmt(ids.length)} solid${ids.length === 1 ? '' : 's'} picked on Design`)))} />
        ) : (
          <div className="p-3 text-muted-foreground" data-slot="analyse-empty">
            {lists.fields.length === 0 ? 'This table has no fields of numbers to chart.' : 'Pick a chart on the left, or + Chart to draw one.'}
            <SaidLine said={said} oneLine slot="analyse-said" />
          </div>
        )}
      </div>
    </div>
  );
}

/** The chart's form, its drawing, and the rows under a mark clicked. */
function ChartPane({ table, lists, draft, onDraft, saved, onSave, onRemove, said, onSelect }: { table: { id: string; name: string }; lists: AnalyseLists; draft: Draft; onDraft: (d: Draft) => void; saved: TableChart | null; onSave: () => void; onRemove: () => void; said: Said | null; onSelect: (ids: string[]) => void }) {
  const set = (change: Partial<Draft>) => onDraft({ ...draft, ...change });
  const [filterRows, setFilterRows] = useState<Record<string, boolean | number | string>[]>([]);
  useEffect(() => {
    let live = true;
    void reservesFilterRows(table.id).then((r) => live && setFilterRows(r));
    return () => {
      live = false;
    };
  }, [table.id]);
  const suggest = useMemo(() => withRanges(filterRows, lists.ranges.map((name) => ({ id: name, name }))) as typeof filterRows, [filterRows, lists.ranges.join()]);
  const made = chartOf(draft, saved?.id);
  const chart = 'chart' in made ? made.chart : null;
  const chartKey = chart ? JSON.stringify({ ...chart, name: '' }) : '';
  const [view, setView] = useState<ChartView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [rows, setRows] = useState<(MarkRows & { place: string }) | null>(null);
  const [busy, setBusy] = useState(false);
  // The drawing, for Copy picture; what a copy said.
  const drawn = useRef<echarts.ECharts | null>(null);
  const [copied, setCopied] = useState<Said | null>(null);
  useEffect(() => setCopied(null), [chartKey]);
  const copyPicture = async () => {
    if (!drawn.current || !view) return;
    setCopied(null);
    try {
      await answered(navigator.clipboard.write([new ClipboardItem({ 'image/png': chartPicture(drawn.current, `${draft.name.trim() || 'New chart'}, ${table.name}: ${fmt(view.rows)} row${view.rows === 1 ? '' : 's'}`) })]));
      setCopied(ok('Picture copied: paste it into Word, an email or a slide'));
    } catch (e) {
      setCopied(refused(`The picture couldn't be copied: ${e instanceof Error ? e.message : String(e)}`));
    }
  };
  const copyNumbers = async () => {
    if (!view) return;
    setCopied(null);
    try {
      await answered(navigator.clipboard.writeText(numbersText(view, chart?.by)));
      setCopied(ok(view.kind === 'scatter' ? `${fmt(view.points?.length ?? 0)} points copied, a row each: paste them into Excel` : 'Numbers copied, tab separated: paste them into Excel'));
    } catch (e) {
      setCopied(refused(`The numbers couldn't be copied: ${e instanceof Error ? e.message : String(e)}`));
    }
  };
  // Redrawn as the form changes, a moment after the last key.
  useEffect(() => {
    setRows(null);
    if (!chart) return setView(null);
    let live = true;
    const t = setTimeout(() => {
      setBusy(true);
      void tableChart(table.id, chart)
        .then((v) => live && (setView(v), setError(null)))
        .catch((e) => live && (setView(null), setError(String(e))))
        .finally(() => live && setBusy(false));
    }, 150);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [table.id, chartKey, lists]);
  const clicked = async (series: number, mark: number) => {
    if (!chart || !view) return;
    try {
      const r = await tableChartRows(table.id, chart, series, mark);
      setRows({ ...r, place: markWords(view, series, mark) });
    } catch (e) {
      setError(String(e));
    }
  };
  const unitOf = (name: string) => lists.fields.find((f) => f.name === name)?.unit ?? '';
  const fieldOptions = (current: string) => (
    <>
      <option value="">{current ? 'none' : 'Pick a field…'}</option>
      {lists.fields.map((f) => (
        <option key={f.name} value={f.name}>
          {f.name}
          {f.unit ? ` (${f.unit})` : ''} · {f.rule}
        </option>
      ))}
    </>
  );
  const wordOptions = (none: string) => (
    <>
      <option value="">{none}</option>
      {lists.words.map((w) => (
        <option key={w} value={w}>
          {w}
        </option>
      ))}
    </>
  );
  const changed = !saved || JSON.stringify(draftOf(saved)) !== JSON.stringify({ ...draft, fields: draft.fields.filter(Boolean) });
  return (
    <div className="flex min-h-0 flex-1 flex-col" data-slot="analyse-chart" data-kind={draft.kind}>
      <div className="flex shrink-0 flex-col gap-1 border-b border-border p-2" data-slot="chart-form">
        <Field label="Chart" hint={KIND_HELP[draft.kind]}>
          <Choice value={draft.kind} options={KINDS} labels={KIND_WORDS} onChange={(kind) => set({ kind, fields: fieldBoxes(kind, draft.fields).filter(Boolean) })} label="What the chart draws" />
        </Field>
        <Field label={draft.kind === 'scatter' ? 'Fields' : draft.kind === 'line' ? 'Fields' : 'Field'}>
          {fieldBoxes(draft.kind, draft.fields).map((f, i) => (
            <Select
              key={i}
              className="h-7 w-56"
              aria-label={fieldLabel(draft.kind, i)}
              title={fieldLabel(draft.kind, i)}
              value={f}
              onChange={(e) => {
                const next = fieldBoxes(draft.kind, draft.fields);
                next[i] = e.target.value;
                set({ fields: next.filter(Boolean) });
              }}
              data-slot="chart-field"
            >
              {fieldOptions(f)}
            </Select>
          ))}
        </Field>
        {(goesAlong(draft.kind) || splitsBy(draft.kind)) && (
          <Field label={goesAlong(draft.kind) ? 'Along' : 'Split by'}>
            {goesAlong(draft.kind) && (
              <Select className="h-7 w-40" aria-label="What the chart goes along" value={draft.along} onChange={(e) => set({ along: e.target.value })} data-slot="chart-along">
                {wordOptions('Pick…')}
              </Select>
            )}
            {splitsBy(draft.kind) && (
              <>
                {goesAlong(draft.kind) && <span className="text-muted-foreground">{draft.kind === 'bars' ? 'stacked by' : 'by'}</span>}
                <Select className="h-7 w-40" aria-label={draft.kind === 'scatter' ? 'Colour the points by' : 'Stack or split by'} value={draft.by} onChange={(e) => set({ by: e.target.value })} data-slot="chart-by">
                  {wordOptions('nothing')}
                </Select>
              </>
            )}
          </Field>
        )}
        {(draft.kind === 'histogram' || draft.kind === 'line') && (
          <Field label={draft.kind === 'histogram' ? 'Bin width' : 'Step'} hint={draft.kind === 'line' ? 'For a line along a field of numbers; empty: about 20 even steps' : undefined}>
            <CellInput className="w-24 border-input" value={draft.step} label={draft.kind === 'histogram' ? 'The bin width' : 'The step along a field'} placeholder="even 20" onChange={(step) => set({ step })} />
            {draft.kind === 'histogram' && (
              <Check checked={draft.countRows} onChange={(countRows) => set({ countRows })} label="Count rows, not the field's weight" slot="chart-count-rows">
                Count rows
              </Check>
            )}
          </Field>
        )}
        <Field label="Of">
          <FilterInput rows={suggest} value={draft.when} onChange={(when) => set({ when })} label="The rows the chart draws: a filter or a range" className="max-w-md flex-1" />
        </Field>
        <Field label="Name">
          <CellInput className="w-56 border-input" value={draft.name} label="The chart's name" placeholder="Name, such as Tonnes by strip" onChange={(name) => set({ name })} />
          <PanelButton row variant={changed ? 'default' : 'outline'} disabled={!draft.name.trim() || !chart || !changed} onClick={onSave} data-slot="chart-save">
            {saved ? 'Save the chart' : 'Save chart'}
          </PanelButton>
          {saved && (
            <IconButton label={`Delete ${saved.name}`} onClick={onRemove} data-slot="chart-delete">
              <Trash2 />
            </IconButton>
          )}
        </Field>
        <SaidLine said={said} oneLine slot="analyse-said" />
      </div>
      <div className="flex min-h-0 flex-1 flex-col overflow-auto p-2">
        {'wait' in made && <div className="text-muted-foreground" data-slot="chart-wait">{made.wait}</div>}
        {error && <SaidLine said={refused(error)} slot="chart-error" />}
        {view && chart && (
          <>
            <div className="flex items-center gap-2 text-muted-foreground" data-slot="chart-head">
              <span className="font-semibold text-foreground">{draft.name.trim() || 'New chart'}</span>
              <span>
                {fmt(view.rows)} row{view.rows === 1 ? '' : 's'}
              </span>
              {busy && <span>drawing…</span>}
              <span className="ml-auto">Click a {view.kind === 'scatter' ? 'point' : view.kind === 'histogram' ? 'bin' : view.kind === 'line' ? 'step' : 'bar'} for its rows</span>
              <PanelButton row className="h-6" onClick={() => void copyPicture()} title="Copy the chart as drawn, with its name, as a picture to paste into Word, an email or a slide" data-slot="chart-copy-picture">
                <ImageDown className="size-3" /> Copy picture
              </PanelButton>
              <PanelButton row className="h-6" onClick={() => void copyNumbers()} title={view.kind === 'scatter' ? 'Copy the points drawn, a row each, tab separated, to paste into Excel' : 'Copy the numbers under the chart, a row a place and a column a series with their totals, tab separated, to paste into Excel'} data-slot="chart-copy-numbers">
                <ClipboardCopy className="size-3" /> Copy numbers
              </PanelButton>
            </div>
            <SaidLine said={copied} oneLine slot="chart-copied" />
            {view.said.map((s) => (
              <div key={s} className="text-muted-foreground" data-slot="chart-said">
                {s}
              </div>
            ))}
            <ChartCanvas view={view} drawn={drawn} onMark={(s, m) => void clicked(s, m)} />
          </>
        )}
        {rows && <RowsBox rows={rows} words={rowsWords(rows, rows.place)} unitOf={unitOf} onSelect={onSelect} slot="mark-rows" />}
      </div>
    </div>
  );
}

/** The drawing, in the app's own look; a click on a mark tells which. */
function ChartCanvas({ view, drawn, onMark }: { view: ChartView; drawn: { current: echarts.ECharts | null }; onMark: (series: number, mark: number) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const chart = useRef<echarts.ECharts | null>(null);
  const rowsOf = useRef<number[][] | null>(null);
  const viewNow = useRef(view);
  const onMarkNow = useRef(onMark);
  onMarkNow.current = onMark;
  useEffect(() => {
    if (!box.current) return;
    const c = echarts.init(box.current, undefined, { renderer: 'canvas' });
    chart.current = c;
    drawn.current = c;
    c.on('click', (e) => {
      const at = markAt(viewNow.current, rowsOf.current, e.seriesIndex ?? -1, e.dataIndex ?? -1);
      if (at) onMarkNow.current(at.series, at.mark);
    });
    const resize = new ResizeObserver(() => c.resize());
    resize.observe(box.current);
    return () => {
      resize.disconnect();
      c.dispose();
      chart.current = null;
      drawn.current = null;
    };
  }, []);
  useEffect(() => {
    viewNow.current = view;
    if (!chart.current || !box.current) return;
    const d = drawing(view, lookAt(box.current));
    rowsOf.current = d.rowsOf;
    chart.current.setOption(d.option, { notMerge: true });
  }, [view]);
  return <div ref={box} className="h-80 min-h-60 w-full shrink-0" data-slot="chart-canvas" data-kind={view.kind} data-marks={view.series.reduce((n, s) => n + s.marks.length, 0)} data-points={view.points?.length ?? 0} />;
}

/** A copy to the clipboard, or why not: one the clipboard doesn't answer in 5 s (the window not in front) says so. */
function answered(copy: Promise<void>): Promise<void> {
  return Promise.race([copy, new Promise<void>((_, no) => setTimeout(() => no(new Error('the clipboard didn’t answer: click in the window and try again')), 5_000))]);
}

/**
 * The chart as drawn, at twice the screen's size, with its name over it on the chart's own background: what Copy
 * picture puts on the clipboard (workstream 3c-b).
 */
export function chartPicture(chart: echarts.ECharts, title: string): Promise<Blob> {
  const box = chart.getDom();
  const background = cssColour(box, '--background', '#ffffff');
  const ink = cssColour(box, '--foreground', '#333333');
  const ratio = 2;
  const url = chart.getDataURL({ type: 'png', pixelRatio: ratio, backgroundColor: background });
  return new Promise<Blob>((resolve, reject) => {
    const drawing = new Image();
    drawing.onload = () => {
      const head = 30 * ratio;
      const canvas = document.createElement('canvas');
      canvas.width = drawing.width;
      canvas.height = drawing.height + head;
      const ctx = canvas.getContext('2d');
      if (!ctx) return reject(new Error('no canvas to draw on'));
      ctx.fillStyle = background;
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = ink;
      ctx.font = `600 ${13 * ratio}px ${getComputedStyle(box).fontFamily}`;
      ctx.textBaseline = 'middle';
      ctx.fillText(title, 8 * ratio, head / 2);
      ctx.drawImage(drawing, 0, head);
      canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('the picture could not be made'))), 'image/png');
    };
    drawing.onerror = () => reject(new Error('the drawing could not be read'));
    drawing.src = url;
  });
}

/** A table's reports beside the project, read again as the project is saved or the table renamed, and + Report. */
function useTableReports(table: { id: string; name: string }, say: (s: Said) => void) {
  const { summary } = useWorkspace();
  const projectPath = summary?.path ?? null;
  const [reports, setReports] = useState<ReportFile[]>([]);
  const [writing, setWriting] = useState(false);
  useEffect(() => {
    if (!projectPath) return setReports([]);
    let live = true;
    void tableReports(table.id)
      .then((list) => live && setReports(list))
      .catch(() => live && setReports([]));
    return () => {
      live = false;
    };
  }, [table.id, table.name, projectPath]);
  const writeReport = async () => {
    setWriting(true);
    try {
      const file = await writeTableReport(table.id);
      say(ok(`Written and opened in your browser: ${file.name}`));
      setReports(await tableReports(table.id));
    } catch (e) {
      say(saidOfError(e));
    }
    setWriting(false);
  };
  return { reports, writing, writeReport, projectPath };
}
