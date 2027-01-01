// `--analyse <project.zdp>`: a table's Analyse ribbon driven as Tim would (Build a table plan, workstream 3b, decision
// 0117; Table screen plan ws6, decision 0121). The project (a copy of the demo pit saved by
// testdata/synthetic/workflow_demo.py) is opened and the Base table's Pivot table shown: seams down, strips across, its
// total the table's, a strip picked in the tree narrowing it, ash weighted; then its Chart: + Chart draws tonnes by strip
// stacked by seam; a bar clicked shows its rows and Select its solids picks
// them; the chart saved by name; a histogram of a quality drawn; on the grid a view saved, the filter cleared and the
// view opened again from the picker and from the Saved views sheet; then the project saved and opened again, the chart and view still
// there. Then (workstream 3c-b) Copy numbers and Copy picture read back from the clipboard, and + Report written and
// listed. With `--pictures <folder>`, the window at each stage. Prints counts and names only.
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { DockviewApi } from 'dockview-react';
import * as echarts from 'echarts/core';
import { openProject, openReport, type ProjectSummary, reservesBreakdown, saveProject, tableAnalyse, writePicture } from '../bridge';
import { chartPicture } from '../panels/AnalyseView';
import type { Viewport } from '../viewport/Viewport';
import { openSheet, setLook } from '../panels/tableLook';
import { openItem } from '../workspace/tablesSide';
import { showPanel } from '../workspace/Workspace';
import { tablePart } from './tablePart';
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
/** The table's Analyse ribbon tab, then one of its buttons, clicked as a person would. */
async function onAnalyse(table: string, slot: string) {
  (await until(() => tablePart(table, '[data-ribbon-tab="analyse"]'), 15_000))?.click();
  (await until(() => tablePart(table, `[data-slot="${slot}"]`), 10_000))?.click();
}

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

  // Base's chart and pivot, drawn as it opens: ROM coal tonnes along the strips stacked by seam, its total the table's.
  showPanel(api, 'case');
  openItem('case', base.id);
  await pivotSteps(base.id, expect, picture);

  // None saved yet.
  await onAnalyse(base.id, 'analyse-open');
  const view = await until(() => q('[data-slot="analyse-view"]'), 15_000);
  expect('Chart shows in the table\'s place with the tree beside it, with no charts yet', !!view && view.dataset.table === base.id && !q('[data-slot="analyse-chart-item"]') && !!q(`[data-tool-panel="reserves-table"][data-table="${base.id}"] [role="tree"]`));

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
  expect('the chart saved by name, listed above it', !!item, said().slice(0, 100));

  // A histogram of a quality, each bin weighed by tonnes.
  q('[data-slot="analyse-new-chart"]')?.click();
  await until(() => q('[data-slot="chart-form"]'), 10_000);
  [...document.querySelectorAll<HTMLButtonElement>('[data-slot="chart-form"] button')].find((b) => b.textContent?.trim() === 'Histogram')?.click();
  await pick('Field', ash);
  const hist = await until(() => (canvas()?.dataset.kind === 'histogram' && Number(canvas()?.dataset.marks) > 0 ? canvas() : null), 20_000);
  expect('a histogram of a quality is drawn', !!hist, { bins: hist?.dataset.marks, said: [...document.querySelectorAll('[data-slot="chart-said"]')].map((e) => e.textContent) });
  await picture?.('analyse-3-histogram');

  // On the grid: a view saved, the filter cleared, the view opened from the picker; Home in front, where they are.
  setLook(base.id, { show: 'grid' });
  (await until(() => tablePart(base.id, '[data-ribbon-tab="home"]'), 10_000))?.click();
  const grid = (sel: string) => tablePart(base.id, sel);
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

  // From Analyse's Saved views sheet too, the Chart shown first so the view puts the Grid back.
  set(filter(), '');
  setLook(base.id, { show: 'chart' });
  await onAnalyse(base.id, 'analyse-views');
  (await until(() => q('[data-slot="table-sheet"][data-sheet="views"] [data-slot="analyse-view-item"][data-name="Check view"]'), 10_000))?.click();
  const fromAnalyse = await until(() => (/ of /.test(grid('[data-slot="reserves-filter-kept"]')?.textContent ?? '') ? grid('[data-slot="reserves-filter-kept"]') : null), 15_000);
  expect('a view opens the Grid from the Saved views sheet', !!fromAnalyse, fromAnalyse?.textContent);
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
    setLook(again.id, { show: 'breakdown' });
    await onAnalyse(again.id, 'analyse-open');
    (await until(() => q('[data-slot="analyse-chart-item"][data-name="Check tonnes"]'), 15_000))?.click();
    const redrawn = await until(() => (Number(canvas()?.dataset.marks) > 0 ? canvas() : null), 20_000);
    expect('opened again, the chart draws as saved', !!redrawn);
    await picture?.('analyse-6-reopened');
    if (redrawn) await copiesAndReport(redrawn, again.id, path, expect, picture);
  }
  return { ...results, failures };
}

/** A clipboard read that gives up after a while, so a read the webview holds for a permission doesn't stop the check. */
async function readBack<T>(read: () => Promise<T>): Promise<T | string> {
  return Promise.race([read().catch((e) => `can't read the clipboard: ${String(e)}`), wait(5_000).then(() => 'the clipboard read got no answer in 5 s')]);
}

/** Workstream 3c-b on the chart drawn: its numbers and its picture copied and read back; + Report written and listed. */
async function copiesAndReport(shown: HTMLElement, table: string, path: string, expect: (what: string, ok: boolean, detail?: unknown) => void, picture: ((name: string) => Promise<void>) | null) {
  const copied = () => q('[data-slot="chart-copied"]')?.textContent ?? '';
  const chart = echarts.getInstanceByDom(shown)!;
  const option = chart.getOption() as { series: { data: (number | null)[] }[] };
  const whole = option.series.reduce((sum, s) => sum + s.data.reduce<number>((a, v) => a + (v ?? 0), 0), 0);

  // The window in front, as a person's click puts it: the clipboard takes nothing from a page out of focus.
  const write = await navigator.permissions.query({ name: 'clipboard-write' as PermissionName }).then((p) => p.state, (e) => String(e));
  await getCurrentWindow().setFocus().catch(() => undefined);
  await until(() => document.hasFocus(), 5_000);
  expect('the window is in front for the copies', document.hasFocus(), { clipboardWrite: write });
  // Read back only once the app says it copied, so nothing that was on the clipboard before is read; counts only.
  q('[data-slot="chart-copy-numbers"]')?.click();
  await wait(200);
  const numbersSaid = await until(() => (/copied/i.test(copied()) ? copied() : null), 30_000);
  const text = numbersSaid?.startsWith('Numbers copied') ? await readBack(() => navigator.clipboard.readText()) : '';
  const lines = text.split('\r\n').map((l) => l.split('\t'));
  const at = lines[0]?.findIndex((c) => c.startsWith('Total')) ?? -1;
  const copiedWhole = Number(lines.at(-1)?.[at]);
  expect('Copy numbers puts the table under the chart on the clipboard, its whole the bars added', !!numbersSaid?.startsWith('Numbers copied') && lines.at(-1)?.[0] === 'Total' && Math.abs(copiedWhole - whole) <= 1e-9 * whole, {
    said: numbersSaid ?? 'no answer from the clipboard in 30 s',
    focused: document.hasFocus(),
    columns: lines[0]?.length,
    places: lines.length - 2,
    bars: Math.round(whole),
    copied: Number.isFinite(copiedWhole) ? Math.round(copiedWhole) : null,
  });

  await getCurrentWindow().setFocus().catch(() => undefined);
  q('[data-slot="chart-copy-picture"]')?.click();
  await wait(200);
  const pictureSaid = await until(() => (/Picture copied|couldn't/.test(copied()) ? copied() : null), 30_000);
  const size = pictureSaid?.startsWith('Picture copied')
    ? await readBack(async () => {
        const png = (await navigator.clipboard.read()).find((i) => i.types.includes('image/png'));
        if (!png) return 'no picture on the clipboard';
        const bitmap = await createImageBitmap(await png.getType('image/png'));
        return [bitmap.width, bitmap.height];
      })
    : 'not read: the copy said no';
  const wanted = [chart.getWidth() * 2, (chart.getHeight() + 30) * 2];
  expect('Copy picture puts the chart as drawn on the clipboard, at twice its size with its name over it', !!pictureSaid?.startsWith('Picture copied') && (typeof size === 'string' || (size[0] === wanted[0] && size[1] === wanted[1])), { said: pictureSaid ?? 'no answer from the clipboard in 30 s', focused: document.hasFocus(), size, wanted });
  // The picture Copy picture makes, made again here and kept with the pictures: it needs no clipboard.
  const made = await chartPicture(chart, 'Check tonnes, Reserves Base').then(
    async (blob) => {
      const bitmap = await createImageBitmap(blob);
      if (picture) {
        const url = await new Promise<string>((resolve) => {
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result));
          reader.readAsDataURL(blob);
        });
        await writePicture('analyse-copy-picture', url).catch(() => undefined);
      }
      return [bitmap.width, bitmap.height];
    },
    (e) => String(e),
  );
  expect('the picture Copy picture makes is the chart at twice its size with its name over it', Array.isArray(made) && made[0] === wanted[0] && made[1] === wanted[1], { made, wanted });
  await picture?.('analyse-7-copied');

  openSheet(table, 'report');
  await until(() => q('[data-slot="table-sheet"][data-sheet="report"] [data-slot="analyse-write-report"]'), 10_000);
  const before = document.querySelectorAll('[data-slot="analyse-report-item"]').length;
  q('[data-slot="analyse-write-report"]')?.click();
  const listed = await until(() => (document.querySelectorAll('[data-slot="analyse-report-item"]').length > before ? q('[data-slot="analyse-report-item"]') : null), 30_000);
  expect('+ Report writes the table’s report, opens it and lists it first', !!listed && (listed.dataset.name ?? '').startsWith('Reserves Base table report '), { name: listed?.dataset.name, shown: listed?.textContent, said: said().slice(0, 120) });
  let refusedOpen = '';
  await openReport(path).catch((e) => (refusedOpen = String(e)));
  expect('Open refuses a file outside the reports folder', /only a report in the project's reports folder/.test(refusedOpen), refusedOpen);
  await picture?.('analyse-8-report');
}

/**
 * The chart and its pivot, one page (0149): opened from the Analyse ribbon already drawn, in the table's place with the tree
 * beside it. Bars of ROM coal tonnes along the strips stacked by seam, the sentence over them and the same numbers under them,
 * the total the Breakdown's for the whole table; a strip picked in the tree narrows both to its leaves; ash says it's weighted,
 * not summed; the button again puts the Breakdown back.
 */
async function pivotSteps(table: string, expect: (what: string, ok: boolean, detail?: unknown) => void, picture: ((name: string) => Promise<void>) | null) {
  const within = `[data-tool-panel="reserves-table"][data-table="${table}"]`;
  const page = (sel: string) => q<HTMLElement>(`${within} [data-slot="analyse-chart"] ${sel}`);
  const select = (slot: string) => page(`[data-slot="${slot}"]`) as HTMLSelectElement | null;
  const leads = () => page('[data-slot="chart-opens"]')?.dataset.lead ?? '';
  const totalNow = () => Number((page('[data-slot="pivot-total"]')?.textContent ?? '').replace(/,/g, ''));
  await onAnalyse(table, 'analyse-open');
  const grid = await until(() => page('[data-slot="pivot-table"]'), 15_000);
  const drawn = await until(() => (Number(canvas()?.dataset.marks) > 0 && echarts.getInstanceByDom(canvas()!) ? canvas() : null), 15_000);
  const option = drawn ? (echarts.getInstanceByDom(drawn)!.getOption() as { series: { data: (number | null)[] }[] }) : null;
  const bars = option?.series.reduce((a, s) => a + s.data.reduce<number>((b, v) => b + (v ?? 0), 0), 0) ?? Number.NaN;
  const whole = await reservesBreakdown(table, [], [], false, {});
  const rom = whole.fields.find((f) => f.column === select('chart-field')?.value)?.values[0] ?? null;
  const total = totalNow();
  const near = (v: number) => typeof rom === 'number' && Math.abs(v - rom) <= 0.05 + 1e-9 * Math.abs(rom);
  expect('Chart and pivot opens drawn: ROM coal tonnes along the strips stacked by seam, the bars and the table under them both the table\'s total', !!grid && select('chart-along')?.value === 'strip' && select('chart-by')?.value === 'seam' && select('chart-field')?.value === 'ROM\\Coal\\tonnes' && near(total) && near(bars) && !!q(`${within} [role="tree"]`), {
    along: select('chart-along')?.value,
    by: select('chart-by')?.value,
    rows: grid?.dataset.rows,
    columns: grid?.dataset.columns,
    total,
    bars,
    breakdown: rom,
  });
  expect('it opens with the strip that has the most and the seam with the largest share', /^Strip \S+ has the most ROM coal tonnes, .+ of .+\. Seam \S+ has \d+ % of it all\.$/.test(leads()), leads());
  await picture?.('analyse-0-chart-and-pivot');

  // A strip picked in the tree: its leaves only, the pickers as they were.
  const leavesOf = () => Number(page('[data-slot="pivot-view"]')?.dataset.leaves ?? Number.NaN);
  const all = leavesOf();
  const strip = await until(() => [...document.querySelectorAll<HTMLElement>(`${within} [data-slot="reserves-node"]`)].find((n) => JSON.parse(n.dataset.node ?? '[]').length === 2) ?? null, 10_000);
  strip?.click();
  const narrowed = await until(() => (leavesOf() < all ? leavesOf() : null), 10_000);
  expect('a strip picked in the tree narrows both to its leaves, the pickers kept', !!narrowed && narrowed > 0 && select('chart-along')?.value === 'strip' && page('[data-slot="pivot-table"]')?.dataset.columns === '1', { all, narrowed, node: strip?.dataset.node, lead: leads() });
  q<HTMLElement>(`${within} [data-slot="reserves-node"][data-path=""]`)?.click();
  await until(() => (leavesOf() === all ? true : null), 10_000);

  // Ash: worked out again on each cell's own leaves.
  const field = select('chart-field');
  const ashField = [...(field?.options ?? [])].find((o) => /^ROM\\Coal\\as$/.test(o.value))?.value;
  if (ashField) set(field, ashField);
  const weighted = await until(() => (page('[data-slot="pivot-view"]')?.dataset.addsUp === 'false' ? page('[data-slot="pivot-line"]')?.textContent : null), 10_000);
  expect('a quality is weighted by its rule, not summed, and the page opens with where it is highest, or that every strip has the same', !!ashField && /weighted/.test(weighted ?? '') && /, highest in Strip | in every strip\.$| in Strip \d+\.$/.test(leads()), { field: ashField, lead: leads() });

  // Pressed again: Breakdown back.
  tablePart(table, '[data-slot="analyse-open"]')?.click();
  const back = await until(() => (!page('') && q(`${within} [data-slot="reserves-breakdown"]`) ? true : null), 10_000);
  expect('pressed again it puts the Breakdown back', !!back);
}
