// `--ranges <project.zdp>`: a table's ranges driven as Tim would (Ranges plan, workstream 3b; decision 0113). The project
// (the demo pit saved by testdata/synthetic/workflow_demo.py) is opened and the Base table's Ranges sheet opened from its
// Analyse ribbon (0121, ws6); a range
// made by its words and one by nodes ticked on the tree; Show (the grid filtered by it, the view too) and Isolate (its
// solids alone); the grid's filter saved as a range; the Input set by a range in the Setup, the range then refused a
// delete and renamed, and the Input put back by an undo. With `--pictures <folder>`, the window at each stage. Prints
// counts and names only.
import type { DockviewApi } from 'dockview-react';
import { openProject, type ProjectSummary, tableRanges, undo, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { openSheet } from '../panels/tableLook';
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
const typeIn = async (label: string, text: string) => set(await until(() => q<HTMLInputElement>(`input[aria-label="${CSS.escape(label)}"]`)), text);
const rangeRow = (name: string) => q(`[data-slot="range-row"][data-name="${CSS.escape(name)}"]`);
const said = () => q('[data-slot="range-said"]')?.textContent ?? '';

export async function checkRanges(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = viewport
    ? async (name: string) => {
        await wait(600);
        log(`ranges: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`ranges: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };

  log(`ranges: opening ${path}`);
  const summary = await openProject(path);
  await show(summary);
  await wait(800);
  const base = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  expect('the project holds the Base table', !!base);
  if (!base) return { ...results, failures };

  // Base on its Ranges: none yet.
  showPanel(api, 'case');
  openItem('case', base.id);
  const within = `[data-tool-panel="reserves-table"][data-table="${base.id}"]`;
  (await until(() => q(`${within} [data-ribbon-tab="analyse"]`), 15_000))?.click();
  (await until(() => q(`${within} [data-slot="ranges-open"]`), 10_000))?.click();
  const view = await until(() => q('[data-slot="table-sheet"][data-sheet="ranges"] [data-slot="ranges-view"]'), 15_000);
  expect('Ranges is a sheet beside the table from Analyse, with no ranges yet', !!view && view.dataset.table === base.id && !q('[data-slot="range-row"]'));

  // A range by its words: strips 1 to 2.
  q('[data-slot="range-new"]')?.click();
  await typeIn("The range's name", 'Check east');
  await typeIn("The range's words", 'strip: 1-2');
  await wait(200);
  q('[data-slot="range-save"]')?.click();
  const east = await until(() => rangeRow('Check east'), 15_000);
  expect('a range made by its words holds its leaves', Number(east?.dataset.nodes) > 0, { leaves: east?.dataset.nodes, said: said().slice(0, 100) });

  // A range of nodes ticked: the first strip under the pit.
  q('[data-slot="range-new"]')?.click();
  await typeIn("The range's name", 'Check picked');
  [...document.querySelectorAll<HTMLButtonElement>('[data-slot="range-form"] button')].find((b) => b.textContent?.trim() === 'Nodes picked')?.click();
  const tick = await until(() => q('[data-slot="pick-node"] [aria-label^="Open "]'), 15_000);
  tick?.click();
  const strip = await until(() => [...document.querySelectorAll<HTMLElement>('[data-slot="pick-node"]')][1], 10_000);
  strip?.querySelector<HTMLElement>('[data-slot="pick-node-tick"]')?.click();
  await wait(200);
  await picture?.('ranges-1-pick');
  q('[data-slot="range-save"]')?.click();
  const pickedRow = await until(() => rangeRow('Check picked'), 15_000);
  expect('a range of a node ticked on the tree holds the leaves under it', Number(pickedRow?.dataset.nodes) > 0 && pickedRow?.dataset.missing === '0', { key: strip?.dataset.key, leaves: pickedRow?.dataset.nodes, said: said().slice(0, 100) });
  await picture?.('ranges-2-list');

  // Base's own grid, not another table's grid on the Design side.
  const grid = (sel: string) => q<HTMLElement>(`[data-tool-panel="reserves-table"][data-table="${base.id}"] ${sel}`);

  // Show: the grid filtered by it, the view too.
  rangeRow('Check east')?.querySelector<HTMLElement>('[data-slot="range-show"]')?.click();
  const picked = await until(() => ((grid('select[aria-label="Filter the leaves by a range"]') as HTMLSelectElement | null)?.value === 'Check east' && / of /.test(grid('[data-slot="reserves-filter-kept"]')?.textContent ?? '') ? grid('[data-slot="reserves-filter-kept"]') : null), 15_000);
  const inView = await until(() => grid('[data-slot="reserves-in-view"]')?.getAttribute('aria-checked') === 'true', 5_000);
  expect('Show opens the grid filtered by the range, the view filtered too', !!picked && !!inView, { kept: picked?.textContent });
  await picture?.('ranges-3-show');

  // Isolate: its solids alone.
  openSheet(base.id, 'ranges');
  (await until(() => rangeRow('Check east')?.querySelector<HTMLElement>('[data-slot="range-isolate"]'), 10_000))?.click();
  const alone = await until(() => (/alone on show/.test(document.body.textContent ?? '') ? true : null), 20_000);
  expect('Isolate puts the range\'s solids alone on show', !!alone);
  await picture?.('ranges-4-isolate');

  // The grid's filter saved as a range.
  const box = (await until(() => grid('input[aria-label="Filter the leaves"]'), 10_000)) as HTMLInputElement | null;
  set(box, 'strip: 3');
  (await until(() => grid('[data-slot="reserves-save-range"]'), 10_000))?.click();
  set((await until(() => grid('input[aria-label="The new range\'s name"]'), 10_000)) as HTMLInputElement | null, 'Check saved');
  grid('[data-slot="reserves-save-range-make"]')?.click();
  const savedPick = await until(() => ((grid('select[aria-label="Filter the leaves by a range"]') as HTMLSelectElement | null)?.value === 'Check saved' ? true : null), 15_000);
  const onBase = (await tableRanges(base.id)).some((r) => r.name === 'Check saved');
  expect("the grid's filter saved as a range of the table, then picked by it", !!savedPick && onBase);

  // The Input by a range, in the Setup; the range can't be deleted while it's used; renamed, the Input follows.
  openItem('case', base.id);
  setTableView('recipe');
  (await until(() => q('[data-slot="case-setup"]'), 20_000))?.click();
  const input = await until(() => q<HTMLSelectElement>('select[aria-label="The blocks it runs on, by one of its ranges"]'), 20_000);
  set(input, 'Check east');
  const inputBy = async () => (await tableRanges(base.id)).find((r) => r.name.startsWith('Check east'))?.used_by ?? [];
  let used: string[] = [];
  for (let k = 0; k < 100 && !used.includes('its Input'); k++) {
    used = await inputBy();
    await wait(100);
  }
  expect('the Setup sets the Input by a range', used.includes('its Input'), used);
  await picture?.('ranges-5-setup');
  setTableView('table', base.id);
  openSheet(base.id, 'ranges');
  (await until(() => rangeRow('Check east')?.querySelector<HTMLElement>('[data-slot="range-delete"]'), 10_000))?.click();
  const refusedSaid = await until(() => (/used by its Input/.test(said()) ? said() : null), 10_000);
  expect('a range the Input uses is refused a delete, saying where', !!refusedSaid, said().slice(0, 120));
  rangeRow('Check east')?.querySelector<HTMLElement>('[data-slot="range-rename"]')?.click();
  await typeIn("The range's new name", 'Check east 2');
  q('[data-slot="range-rename-make"]')?.click();
  const renamed = await until(() => rangeRow('Check east 2'), 10_000);
  const follows = (await tableRanges(base.id)).find((r) => r.name === 'Check east 2')?.used_by.includes('its Input') ?? false;
  expect('renamed, the Input still names it', !!renamed && follows);
  await picture?.('ranges-6-renamed');
  // The ticked range deleted; then the check's runs undone, the demo as it was.
  rangeRow('Check picked')?.querySelector<HTMLElement>('[data-slot="range-delete"]')?.click();
  const gone = await until(() => (!rangeRow('Check picked') ? true : null), 10_000);
  expect('a range nothing uses is deleted', !!gone);
  for (let k = 0; k < 6; k++) await show(await undo());
  await picture?.('ranges-7-undone');
  const left = (await tableRanges(base.id)).length;
  expect('undone, Base has no ranges again', left === 0, { left });
  return { ...results, failures };
}
