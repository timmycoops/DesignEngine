// `--analyse <project.zdp>`: a table's Analyse tab driven as Tim would (Build a table plan, workstream 3b; decision 0117).
// The project (a copy of the demo pit saved by testdata/synthetic/workflow_demo.py) is opened and the Base table opened
// on Analyse; + Chart draws tonnes by strip stacked by seam; a bar clicked shows its rows and Select its solids picks
// them; the chart saved by name; a histogram of a quality drawn; on the grid a view saved, the filter cleared and the
// view opened again from the picker and from Analyse; then the project saved and opened again, the chart and view still
// there. With `--pictures <folder>`, the window at each stage. Prints counts and names only.
import type { DockviewApi } from 'dockview-react';
import * as echarts from 'echarts/core';
import { openProject, type ProjectSummary, saveProject, tableAnalyse, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { openItem, setTableView } from '../workspace/tablesSide';
import { showPanel } from '../workspace/Workspace';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
type Show = (summary: ProjectSummary) => Promise<void> | undefined;

async function until<T>(get: () => T | null | undefined | false, ms = 30_000): Promise<T | null> {
  for (let k = 0; k < ms / 100; k++) {
    const got = get();
    if (got) return got;
    await wait(100);
  }
  return null;
}

const q = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector<T>(sel);
const set = (el: HTMLInputElement | HTMLSelectElement | null, value: string) => {
  if (!el) return false;
  const proto = el instanceof HTMLSelectElement ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(proto, 'value')?.set?.call(el, value);
  el.dispatchEvent(new Event(el instanceof HTMLSelectElement ? 'change' : 'input', { bubbles: true }));
  return true;
};
const pick = async (label: string, value: string) => set(await until(() => q<HTMLSelectElement>(`[data-slot="analyse-chart"] select[aria-label="${CSS.escape(label)}"]`), 10_000), value);
const said = () => q('[data-slot="analyse-said"]')?.textContent ?? '';
const canvas = () => q<HTMLElement>('[data-slot="chart-canvas"]');

let lastHover = '';

/** A click on the drawing where a bar of the series is, as a person's click reaches ECharts. */
function clickBar(series: number, category: number): boolean {
  const el = canvas();
  const chart = el ? echarts.getInstanceByDom(el) : undefined;
  if (!el || !chart) return false;
  const option = chart.getOption() as { series: { data: (number | null)[] }[] };
  const value = option.series[series]?.data[category];
  if (value == null) return false;
  // The middle of the bar, its stack's bars under it added in.
  const under = option.series.slice(0, series).reduce((sum, s) => sum + (s.data[category] ?? 0), 0);
  const [x, y] = chart.convertToPixel({ seriesIndex: series }, [category, under + value / 2]) as number[];
  // The press, release and click handed to ECharts' own pointer handling, where a person's would arrive.
  const zr = chart.getZr() as unknown as { handler: { dispatch: (name: string, e: unknown) => void; findHover: (x: number, y: number) => { target?: { type?: string } } } };
  const event = (type: string) => ({ type, zrX: x, zrY: y, offsetX: x, offsetY: y, which: 1, button: 0, preventDefault() {}, stopPropagation() {} });
  lastHover = zr.handler.findHover(x, y)?.target?.type ?? 'nothing';
  for (const name of ['mousemove', 'mousedown', 'mouseup', 'click']) zr.handler.dispatch(name, event(name));
  return true;
}

export async function checkAnalyse(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = viewport
    ? async (name: string) => {
        await wait(700);
        log(`analyse: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`analyse: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };

  log(`analyse: opening ${path}`);
  let summary = await openProject(path);
  await show(summary);
  await wait(800);
  const base = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  expect('the project holds the Base table', !!base);
  if (!base) return { ...results, failures };
  const lists = await tableAnalyse(base.id);
  // In situ coal: the demo's Base runs its blocks to Insitu\Coal (Imported is the CSV's own).
  const named = (end: string) => lists.fields.find((f) => f.name.toLowerCase() === `insitu\\coal\\${end}`)?.name ?? lists.fields.find((f) => f.name.toLowerCase().endsWith(`\\${end}`))?.name;
  const tonnes = named('tonnes');
  const ash = named('ash') ?? named('rd_is') ?? lists.fields.find((f) => !f.adds_up && f.name.toLowerCase().startsWith('insitu\\coal\\'))?.name;
  expect('the table has tonnes and a quality to chart, strip and seam to go along', !!tonnes && !!ash && lists.words.includes('strip') && lists.words.includes('seam'), { tonnes, ash, words: lists.words });
  if (!tonnes || !ash) return { ...results, failures };

  // Base on Analyse: no views or charts yet.
  showPanel(api, 'case');
  openItem('case', base.id);
  setTableView('analyse');
  const view = await until(() => q('[data-slot="analyse-view"]'), 15_000);
  expect('Analyse is a view of the table, with no charts yet', !!view && view.dataset.table === base.id && !q('[data-slot="analyse-chart-item"]'));

  // + Chart: tonnes by strip, stacked by seam.
  q('[data-slot="analyse-new-chart"]')?.click();
  await until(() => q('[data-slot="chart-form"]'), 10_000);
  await pick('Field', tonnes);
  await pick('What the chart goes along', 'strip');
  await pick('Stack or split by', 'seam');
  const drawn = await until(() => (Number(canvas()?.dataset.marks) > 0 && echarts.getInstanceByDom(canvas()!) ? canvas() : null), 20_000);
  const option = drawn ? (echarts.getInstanceByDom(drawn)!.getOption() as { series: { name: string; stack?: string }[]; xAxis: { data: string[] }[] }) : null;
  expect('+ Chart draws tonnes by strip, stacked by seam', !!option && option.series.length > 1 && option.series.every((s) => s.stack === 'all'), {
    strips: option?.xAxis[0].data.length,
    seams: option?.series.map((s) => s.name),
  });
  await picture?.('analyse-1-bars');

  // A bar clicked: its rows under the chart; Select its solids picks them.
  const option2 = drawn ? (echarts.getInstanceByDom(drawn)!.getOption() as { series: { data: (number | null)[] }[] }) : null;
  // The biggest bar of the first series: easy to hit.
  const first = option2?.series[0].data ?? [];
  const at = first.reduce<number>((best, v, i) => (v != null && v > (first[best] ?? 0) ? i : best), 0);
  const clicked = first[at] != null && clickBar(0, at);
  const rows = await until(() => q('[data-slot="mark-rows"]'), 15_000);
  expect('a bar clicked shows its rows under the chart', clicked && Number(rows?.dataset.count) > 0, { under: lastHover, rows: rows?.dataset.count, solids: rows?.dataset.solids, words: q('[data-slot="mark-rows-words"]')?.textContent });
  q('[data-slot="mark-select-solids"]')?.click();
  const picked = await until(() => (/solids? picked on Design/.test(said()) ? said() : null), 10_000);
  expect('Select its solids picks them on Design', !!picked && Number(rows?.dataset.solids) > 0, said());
  await picture?.('analyse-2-rows');

  // Saved by name.
  set(q<HTMLInputElement>('input[aria-label="The chart\'s name"]'), 'Check tonnes');
  await wait(100);
  q('[data-slot="chart-save"]')?.click();
  const item = await until(() => q('[data-slot="analyse-chart-item"][data-name="Check tonnes"]'), 10_000);
  expect('the chart saved by name, listed on the left', !!item, said().slice(0, 100));

  // A histogram of a quality, each bin weighed by tonnes.
  q('[data-slot="analyse-new-chart"]')?.click();
  await until(() => q('[data-slot="chart-form"]'), 10_000);
  [...document.querySelectorAll<HTMLButtonElement>('[data-slot="chart-form"] button')].find((b) => b.textContent?.trim() === 'Histogram')?.click();
  await pick('Field', ash);
  const hist = await until(() => (canvas()?.dataset.kind === 'histogram' && Number(canvas()?.dataset.marks) > 0 ? canvas() : null), 20_000);
  expect('a histogram of a quality is drawn', !!hist, { bins: hist?.dataset.marks, said: [...document.querySelectorAll('[data-slot="chart-said"]')].map((e) => e.textContent) });
  await picture?.('analyse-3-histogram');

  // On the grid: a view saved, the filter cleared, the view opened from the picker.
  setTableView('grid');
  const grid = (sel: string) => q<HTMLElement>(`[data-tool-panel="reserves-table"][data-table="${base.id}"] ${sel}`);
  const filter = () => grid('input[aria-label="Filter the leaves"]') as HTMLInputElement | null;
  set(await until(filter, 15_000), 'strip: 1-2');
  (await until(() => grid('[data-slot="grid-save-view"]'), 10_000))?.click();
  set((await until(() => grid('input[aria-label="The view\'s name"]'), 10_000)) as HTMLInputElement | null, 'Check view');
  grid('[data-slot="grid-save-view-make"]')?.click();
  const viewPick = await until(() => grid('select[aria-label="Open a saved view of the grid"]') as HTMLSelectElement | null, 10_000);
  expect('Save view… keeps what the grid shows by name', !!viewPick && viewPick.value === 'Check view');
  await picture?.('analyse-4-view-saved');
  set(filter(), '');
  await until(() => (!/ of /.test(grid('[data-slot="reserves-filter-kept"]')?.textContent ?? '') ? true : null), 10_000);
  set(viewPick, '');
  set(viewPick, 'Check view');
  const back = await until(() => (/ of /.test(grid('[data-slot="reserves-filter-kept"]')?.textContent ?? '') ? grid('[data-slot="reserves-filter-kept"]') : null), 10_000);
  expect('the view opened from the picker filters the grid again', !!back, back?.textContent);

  // From Analyse too.
  set(filter(), '');
  setTableView('analyse');
  (await until(() => q('[data-slot="analyse-view-item"][data-name="Check view"]'), 10_000))?.click();
  const fromAnalyse = await until(() => (/ of /.test(grid('[data-slot="reserves-filter-kept"]')?.textContent ?? '') ? grid('[data-slot="reserves-filter-kept"]') : null), 15_000);
  expect('a view opens the grid from Analyse', !!fromAnalyse, fromAnalyse?.textContent);
  await picture?.('analyse-5-view-opened');

  // Saved, opened again: the chart and the view are still there, the chart drawn.
  const saved = await saveProject(path);
  summary = await openProject(path);
  await show(summary);
  await wait(800);
  const again = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  const listsAgain = again ? await tableAnalyse(again.id) : null;
  expect('saved and opened again, the table keeps its chart and view', !!saved && !!listsAgain && listsAgain.charts.some((c) => c.name === 'Check tonnes') && listsAgain.views.some((v) => v.name === 'Check view'), {
    charts: listsAgain?.charts.map((c) => c.name),
    views: listsAgain?.views.map((v) => v.name),
  });
  if (again) {
    showPanel(api, 'case');
    openItem('case', again.id);
    setTableView('analyse');
    (await until(() => q('[data-slot="analyse-chart-item"][data-name="Check tonnes"]'), 15_000))?.click();
    const redrawn = await until(() => (Number(canvas()?.dataset.marks) > 0 ? canvas() : null), 20_000);
    expect('opened again, the chart draws as saved', !!redrawn);
    await picture?.('analyse-6-reopened');
  }
  return { ...results, failures };
}
