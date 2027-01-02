// `--library <project.zdp>`: the Tables side's tables and library driven as Tim would (Recipe and library plan,
// workstream 2b; decision 0112). The project (the demo pit saved by testdata/synthetic/workflow_demo.py) is opened and
// its tables made their own; the list read (Tables and Library, no table's own objects in the Library); the Base table
// opened on its grid, then its Parameters and its Recipe; one of its parameter tables saved to a library file beside the
// project; added to the other table, its keys mapped and its rows previewed; Update from library opened; Base copied and
// compared with the copy; + New table built and run (0117, 2a-2c); then its tabs (2d): a tab a table, each as it was
// left, two side by side following one pick, and kept with the project; then a table with formulas and a scenario saved as
// a template, put on a table with other names and brought up to its next revision (decision 0158). With `--pictures <folder>`, the window at each
// stage. Prints counts and names only.
import type { DockviewApi } from 'dockview-react';
import { caseState, objectDetails, openProject, projectSummary, type ProjectSummary, reservesSolids, runCommand, saveProject, scheduleResults, tableGrid, tableRecipe, tableTabs, undo, undoMark, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { libraryFile, setLibraryFile } from '../workspace/libraryFile';
import { tabOf, tablesDock } from '../panels/tableTabs';
import { setTableView, tabsNow } from '../workspace/tablesSide';
import { closeSheet, lookOf } from '../panels/tableLook';
import { showPanel } from '../workspace/Workspace';
import { pressSetup, tablePart, tableParts } from './tablePart';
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

const shown = (e: Element | null | undefined) => !!e && (e as HTMLElement).offsetParent !== null;
const q = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector<T>(sel);
const said = () => q('[data-slot="table-said"]')?.textContent ?? '';
const pick = (sel: HTMLSelectElement | null, value: string) => {
  if (!sel) return false;
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(sel, value);
  sel.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
};
const typeIn = async (label: string, text: string) => {
  const box = await until(() => q<HTMLInputElement>(`input[aria-label="${CSS.escape(label)}"]`));
  if (!box) return false;
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(box, text);
  box.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(100);
  return true;
};
/**
 * A table's row on the front screen, or a library item's on the library page (decision 0117, decision 3), going there a
 * click at a time while `until` asks again: back to every table, then to the library where it's a library item.
 */
const row = (section: string, name: string) => {
  const slot = section === 'case' ? 'tables-row' : 'tables-item';
  const found = [...document.querySelectorAll<HTMLElement>(`[data-slot="${slot}"]`)].find((r) => r.dataset.name === name) ?? null;
  if (found) return found;
  const home = q('[data-slot="tables-home"]');
  if (home) home.click();
  else if (section !== 'case') q('[data-slot="library-open"]')?.click();
  return null;
};
/** One of the table's buttons on its header and ribbon: Grid, Parameters, Dataflow, and the like. */
const viewButton = (words: string) => [...document.querySelectorAll<HTMLButtonElement>('[data-slot="table-bar"] button')].find((b) => b.textContent?.trim() === words) ?? null;
/** A tab of the table's ribbon in front (decision 0121, decision 3): Home, Set up, Analyse or Share. */
const ribbon = async (tab: 'home' | 'setup' | 'analyse' | 'share') => {
  for (const b of document.querySelectorAll<HTMLButtonElement>(`[data-slot="table-bar"] [data-ribbon-tab="${tab}"]`)) b.click();
  await wait(150);
};
/** A form's button, on the ribbon tab it's on. */
const formButton = async (tab: 'setup' | 'analyse' | 'share', slot: string) => {
  await ribbon(tab);
  return until(() => q(`[data-slot="${slot}"]`), 10_000);
};

export async function checkLibrary(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, select: (ids: string[]) => void, viewport: Viewport | null = null) {
  const picture = viewport
    ? async (name: string) => {
        await wait(600);
        log(`library: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  log(`library: opening ${path}`);
  // A library file of its own beside the project, so a run never writes into one Tim uses; a second run adds revisions.
  const library = path.replace(/\.zdp$/i, '') + ' check.zdlib';
  const was = libraryFile();
  setLibraryFile(library);
  try {
    return await driven(path, log, show, api, select, picture);
  } finally {
    // The machine's own library file put back: the setting is the app's, kept on the machine, not the check's.
    setLibraryFile(was);
  }
}

async function driven(path: string, log: (line: string) => void, show: Show, api: DockviewApi, select: (ids: string[]) => void, picture: ((name: string) => Promise<void>) | null) {
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`library: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };
  const summary = await openProject(path);
  await show(summary);
  await wait(800);
  const base = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  const other = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves 50m');
  expect('the project holds the Base and 50m tables', !!base && !!other);
  if (!base || !other) return { ...results, failures };

  // The front screen: the tables and nothing else (decision 0117, decision 3); a table's own objects not in the Library.
  showPanel(api, 'case');
  await until(() => row('case', 'Reserves Base'), 15_000);
  const tableRows = [...document.querySelectorAll<HTMLElement>('[data-slot="tables-row"]')].map((r) => r.dataset.name ?? '');
  expect('the front screen lists the tables, + New table at the top, no list down the chain', tableRows.includes('Reserves Base') && tableRows.includes('Reserves 50m') && !!q('[data-slot="new-table"]') && !q('[data-slot="tables-list"]'), { tables: tableRows.length });
  q('[data-slot="library-open"]')?.click();
  await until(() => q('[data-slot="library-list"]'), 10_000);
  const libraryRows = [...document.querySelectorAll<HTMLElement>('[data-slot="library-list"] [data-slot="tables-item"]')].map((r) => r.dataset.name ?? '');
  expect("the library is a page of its own, and no table's own dataflow or parameter table is in it", libraryRows.length > 0 && !libraryRows.some((n) => n.endsWith('(Reserves Base)') || n.endsWith('(Reserves 50m)')), { rows: libraryRows.length });

  // Base on its grid, then its Parameters sheet, then its steps from its Dataflow sheet.
  (await until(() => row('case', 'Reserves Base'), 10_000))?.click();
  const bar = await until(() => (q('[data-slot="table-bar"]')?.dataset.table === base.id ? q('[data-slot="table-bar"]') : null), 10_000);
  const grid = await until(() => shown(q(`[data-tool-panel="reserves-table"][data-table="${base.id}"]`)), 15_000);
  expect('a table opens on itself', !!bar && bar.dataset.view === 'table' && !!grid);
  // Its recipe made its own as the project opened changes no number: nothing said to have changed since its run.
  await wait(1500);
  expect('a table whose recipe became its own as the project opened is up to date', !q(`[data-tool-panel="reserves-table"][data-table="${base.id}"] [data-slot="table-changed"]`), q('[data-slot="table-changed"]')?.textContent?.slice(0, 120));
  await picture?.('library-1-grid');
  await ribbon('setup');
  viewButton('Parameters')?.click();
  const own = await until(() => {
    const o = [...document.querySelectorAll<HTMLElement>('[data-slot="own-objects"] [data-slot="own-object"]')];
    return o.length >= 1 ? o : null;
  }, 15_000);
  // Its first parameter open as its grid, its own columns across (0157).
  const editor = await until(() => shown(q('[data-slot="table-sheet"][data-sheet="parameters"] [data-slot="parameters-grid"] [data-param]')), 10_000);
  expect('the Parameters sheet lists its own parameter tables and dataflows, every one its own, the first in the editor, the table beside it', !!own && own.every((o) => o.dataset.owned === 'yes') && !!editor && !!shown(q(`[data-tool-panel="reserves-table"][data-table="${base.id}"]`)), { own: own?.length ?? 0 });
  await picture?.('library-2-parameters');
  await parameterSteps(base.id, expect, show, select, picture);
  // A table with no dataflow and nothing of its own: the same button, where the list would be.
  const begun = await undoMark();
  const plan = await runCommand('table.import', { name: 'Check plan', csv: 'strip,tonnes\n1,100\n2,300\n' });
  const planId = plan.record.outputs[0].id;
  await show(plan.summary);
  (await until(() => row('case', 'Check plan'), 10_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === planId, 10_000);
  await ribbon('setup');
  viewButton('Parameters')?.click();
  (await until(() => q('[data-slot="sheet-parameters-none"] [data-slot="parameter-new"]'), 10_000))?.click();
  await typeIn('Name of the new parameter', 'Check haul');
  await typeIn('Its first column', 'km');
  await until(() => !q<HTMLButtonElement>('[data-slot="parameter-new-make"]')?.disabled, 3_000);
  q('[data-slot="parameter-new-make"]')?.click();
  const planCell = await until(() => q('[data-slot="table-sheet"][data-sheet="parameters"] input[aria-label="Row 1, km"]'), 15_000);
  const planOwn = await tableRecipe(planId);
  expect('a table with no dataflow makes a parameter of its own too', !!planCell && planOwn.length === 1 && planOwn[0].name === 'Check haul' && planOwn[0].owned, planOwn.map((o) => o.name));
  await picture?.('parameters-6-csv');
  closeSheet(planId);
  for (let k = 0; k < 4 && (await undoMark()) !== begun; k++) await show(await undo());
  (await until(() => row('case', 'Reserves Base'), 10_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === base.id, 10_000);
  await ribbon('setup');
  // Its reserves dataflow a step at a time, from its step in the Dataflow sheet (decision 0121, decision 7): no Recipe tab.
  viewButton('Dataflow')?.click();
  (await until(() => q('[data-slot="table-sheet"] [data-slot="build-step"][data-kind="reserves"] [data-slot="build-step-open"]'), 15_000))?.click();
  const recipe = await until(() => shown(q('[data-tool-panel="case"]')), 20_000);
  expect('A step at a time, from the reserves step in the Dataflow sheet, shows the table a step at a time; no Recipe tab', !!recipe && !viewButton('Recipe'));
  setTableView('table');
  closeSheet(base.id);

  // Save one of its parameter tables to the library.
  const assumptions = (await tableRecipe(base.id)).find((o) => o.owned && o.kind === 'parameter table');
  expect('Base owns a parameter table', !!assumptions, assumptions?.name);
  (await formButton('share', 'table-save'))?.click();
  const what = await until(() => q<HTMLSelectElement>('select[aria-label="What to save"]'));
  pick(what, assumptions?.id ?? '');
  await wait(300);
  await typeIn('Its name in the library: a new name, or one there already for its next revision', 'Check assumptions');
  await typeIn("What it's for", 'The bench check');
  q('[data-slot="save-library-make"]')?.click();
  const saved = await until(() => (/saved to .* revision (\d+)/.exec(said()) ? said() : null), 15_000);
  expect('Save to library writes the next revision and says so', !!saved, saved);
  const listed = await until(() => row('dataflows', 'Check assumptions'), 10_000);
  expect("the library's item is listed under Library", !!listed, listed?.dataset.id);
  await picture?.('library-3-saved');

  // Add it to the 50m table: keys mapped, rows previewed, added.
  (await until(() => row('case', 'Reserves 50m'), 10_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === other.id, 10_000);
  (await formButton('share', 'table-add'))?.click();
  const item = await until(() => q<HTMLSelectElement>('select[aria-label="The library item"]'));
  pick(item, 'Check assumptions');
  const rowsSaid = await until(() => q('[data-slot="add-library-rows"]'), 15_000);
  expect('Add from library previews the rows coming in', Number(rowsSaid?.dataset.in) > 0, { in: rowsSaid?.dataset.in, left: rowsSaid?.dataset.left, keys: document.querySelectorAll('[data-slot="add-library-keys"] [data-key]').length });
  await picture?.('library-4-add');
  q('[data-slot="add-library-make"]')?.click();
  const fromLibrary = await (async () => {
    for (let k = 0; k < 150; k++) {
      const got = (await tableRecipe(other.id)).find((o) => o.library_item === 'Check assumptions');
      if (got) return got;
      await wait(100);
    }
    return null;
  })();
  expect('the table owns a copy noting the item and its revision', !!fromLibrary && fromLibrary.owned && (fromLibrary.library_revision ?? 0) >= 1, { said: said().slice(0, 120), revision: fromLibrary?.library_revision });

  // Update from library: what would change, row by row.
  await ribbon('setup');
  viewButton('Parameters')?.click();
  const updateButton = await until(() => [...document.querySelectorAll<HTMLElement>('[data-slot="own-object"]')].find((o) => o.dataset.id === fromLibrary?.id)?.parentElement?.querySelector<HTMLElement>('[data-slot="own-object-update"]'), 15_000);
  updateButton?.click();
  const changes = await until(() => q('[data-slot="library-changes"]'), 10_000);
  // Nothing changed in the library since it was added: said so, with nothing to take.
  const head = q('[data-slot="library-changes-head"]');
  expect('Update from library says the table is up to date with the library, nothing to take', !!changes && head?.dataset.nothing === 'yes' && !q('[data-slot="library-update-make"]'), head?.textContent?.slice(0, 80));
  await picture?.('library-5-update');
  [...document.querySelectorAll<HTMLButtonElement>('[data-slot="library-changes"] button')].find((b) => b.textContent === 'Close' || b.textContent === 'Not now')?.click();

  // Copy Base, then compare the copy with it: the same.
  (await until(() => row('case', 'Reserves Base'), 10_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === base.id, 10_000);
  (await formButton('share', 'table-copy'))?.click();
  await typeIn("The copy's name", 'Check copy');
  q('[data-slot="copy-table-make"]')?.click();
  const copied = await until(() => (q('[data-slot="table-bar"] [data-slot="table-name"]')?.textContent?.trim() === 'Check copy' ? q('[data-slot="table-bar"]') : null), 60_000);
  expect('Copy table makes Check copy and opens it', !!copied, said().slice(0, 120));
  (await formButton('analyse', 'analyse-compare'))?.click();
  const same = await until(() => q('[data-slot="compare-same"]') ?? q('[data-slot="compare-recipe"]') ?? q('[data-slot="compare-totals"]'), 20_000);
  expect('Compare finds the copy the same as Base', same?.dataset.slot === 'compare-same', { slot: same?.dataset.slot, lines: same?.querySelectorAll('li, tr').length });
  await picture?.('library-6-compare');

  // The library's item opened from the list.
  (await until(() => row('dataflows', 'Check assumptions'), 10_000))?.click();
  const view = await until(() => q('[data-slot="library-item"]'), 10_000);
  expect('a library item opens with Add to a table', view?.dataset.name === 'Check assumptions' && !!q('[data-slot="add-library-form"]'));
  await picture?.('library-7-item');

  // + New table (decision 0117, decision 1): an empty table made and opened, its name ready to type over; renamed, it's
  // listed on the front screen by its new name, empty.
  q('[data-slot="tables-home"]')?.click();
  const newButton = await until(() => q('[data-slot="new-table"]'), 10_000);
  await picture?.('library-0-front');
  newButton?.click();
  const naming = await until(() => q<HTMLInputElement>('[data-slot="table-name-input"]'), 15_000);
  const named = naming?.value ?? '';
  await typeIn("The table's name", 'Haul by strip');
  naming?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  naming?.blur();
  const renamed = await until(() => (q('[data-slot="table-bar"] [data-slot="table-name"]')?.textContent?.trim() === 'Haul by strip' ? true : null), 15_000);
  const listed2 = await until(() => row('case', 'Haul by strip'), 15_000);
  expect('+ New table makes New table 1, opened with its name to type over; renamed, it is on the front screen with no rows', named.startsWith('New table') && !!renamed && listed2?.dataset.rows === '0', { named, renamed: !!renamed, rows: listed2?.dataset.rows });
  await picture?.('library-8-new-table');

  // Built from its sheets (decision 0121, decision 7; before it, Build of decision 0117): the new table, empty, opens
  // saying so; a field laid out first in Fields, the design's 9 blocks taken in, a row each, Interrogate
  // added in Dataflow, then Run, a step at a time, one undo.
  (await until(() => row('case', 'Haul by strip'), 10_000))?.click();
  // Tim, 8 December: no sheet opens with it; the empty table says how to fill it.
  const empty = await until(() => q('[data-slot="table-bar"]') && q('[data-tool-panel="reserves-table"] [data-slot="table-empty"]:not(.hidden *)'), 15_000);
  expect('a new table opens on itself, saying it is empty and how to fill it, no sheet beside it', !!empty && !q('[data-slot="table-sheet"]') && q('[data-slot="table-bar"]')?.dataset.view === 'table');
  const made = q('[data-slot="table-bar"]')?.dataset.table ?? '';
  await pressSetup(made, 'open-fields');
  (await until(() => q('[data-slot="sheet-add-field"]'), 10_000))?.click();
  await typeIn("The field's name", 'comment');
  pick(q<HTMLSelectElement>('select[aria-label="Numbers or words"]'), 'words');
  pick(q<HTMLSelectElement>('select[aria-label="What fills it"]'), 'entered');
  await wait(100);
  q('[data-slot="sheet-field-add"]')?.click();
  const field = await until(() => q('[data-slot="table-sheet"][data-sheet="fields"] [data-field="comment"]'), 10_000);
  const settings = await until(() => q('[data-slot="table-sheet"][data-sheet="fields"] [data-field-settings="comment"]'), 5_000);
  expect('+ Field in the Fields sheet lays out a field before any data, its settings open under it', !!field && (settings?.textContent ?? '').includes('entered'));
  await pressSetup(made, 'setup-inputs');
  (await until(() => q('[data-slot="build-add-solids"]'), 10_000))?.click();
  const layerPick = await until(() => {
    const sel = q<HTMLSelectElement>('[data-slot="build-solids-form"] select[aria-label="The layer the blocks are on"]');
    return sel && [...sel.options].some((o) => o.textContent?.startsWith('9 blocks (')) ? sel : null;
  }, 10_000);
  pick(layerPick, [...(layerPick?.options ?? [])].find((o) => o.textContent?.startsWith('9 blocks ('))?.value ?? '');
  const take = await until(() => (Number((q('[data-slot="build-solids-take"]')?.textContent ?? '').replace(/[^\d]/g, '')) > 0 ? q('[data-slot="build-solids-take"]') : null), 15_000);
  take?.click();
  const solidsIn = await until(() => (Number(q('[data-slot="build-input"][data-kind="solids"]')?.dataset.rows ?? 0) > 0 ? q('[data-slot="build-input"][data-kind="solids"]') : null), 60_000);
  const rowsIn = Number(solidsIn?.dataset.rows ?? 0);
  expect('+ From solids takes the 9 blocks in, a row a solid', rowsIn > 1000, { rows: rowsIn });
  await pressSetup(made, 'setup-dataflow');
  const noSteps = await until(() => q('[data-slot="table-sheet"][data-sheet="dataflow"] [data-slot="build-steps-empty"]'), 10_000);
  expect('its Dataflow sheet says it has no steps and what each + button adds', !!noSteps);
  q('[data-slot="build-add-interrogate"]')?.click();
  (await until(() => q('[data-slot="build-interrogate-form-add"]'), 5_000))?.click();
  const step = await until(() => q('[data-slot="build-step"][data-kind="interrogate"]'), 10_000);
  expect('+ Interrogate adds the step against the seam model', !!step);
  await picture?.('library-9-build');
  const undos = await undoMark();
  q('[data-slot="sheet-run"]')?.click();
  const ran = await until(() => {
    const text = q('[data-slot="table-bar"]') && q('[data-slot="table-foot"] [data-slot="reserves-said"]')?.textContent || '';
    return text.startsWith('Ran Haul by strip') || text.includes('refused') ? text : null;
  }, 180_000);
  expect('Run runs Interrogate and reads its solids again, one undo', ran === 'Ran Haul by strip: Interrogate and reading its solids, one undo.' && (await undoMark()) === undos + 1, { said: ran?.slice(0, 160), undos: (await undoMark()) - undos });
  await picture?.('library-10-ran');
  await checkTabs(path, base.id, other.id, show, expect, picture);
  await checkTemplate(show, expect, picture);
  await checkStructure(base.id, show, expect, picture);
  await checkShipped(show, expect, picture);
  return { ...results, failures };
}

/**
 * The tabs (decision 0117, decision 4; workstream 2d): each table opened is a tab, opened again its tab; each keeps how
 * it was shown; two side by side, a block picked in one is picked in the other; the tabs and their layout saved with the
 * project and laid out again as it opens.
 */
async function checkTabs(path: string, base: string, other: string, show: Show, expect: (what: string, ok: boolean, detail?: unknown) => void, picture: ((name: string) => Promise<void>) | null) {
  const tabCount = () => Number(q('[data-slot="table-tabs"]')?.dataset.tabs ?? 0);
  const opened = tabCount();
  (await until(() => row('case', 'Reserves Base'), 10_000))?.click();
  const front = await until(() => (q('[data-slot="table-bar"]')?.dataset.table === base ? q('[data-slot="table-bar"]') : null), 10_000);
  expect('a table opened again goes to its tab: no second tab', !!front && tabCount() === opened && opened >= 3, { tabs: opened, again: tabCount() });
  const haul = tabsNow()[tabsNow().length - 1];
  const dock = tablesDock();
  dock?.getPanel(tabOf(haul))?.api.setActive();
  const kept = await until(() => (q('[data-slot="table-bar"]')?.dataset.table === haul ? q('[data-slot="table-bar"]')?.dataset.view : null), 10_000);
  dock?.getPanel(tabOf(base))?.api.setActive();
  const keptBase = await until(() => (q('[data-slot="table-bar"]')?.dataset.table === base ? q('[data-slot="table-bar"]')?.dataset.view : null), 10_000);
  expect('each tab keeps how its table was shown: the new table with its Dataflow sheet open, Base on itself', kept === 'table' && lookOf(haul).sheet === 'dataflow' && keptBase === 'table', { haul: kept, sheet: lookOf(haul).sheet, base: keptBase });

  // Base and 50m side by side, both on their grids, as a drag of 50m's tab to the right of Base's would lay them.
  (await until(() => row('case', 'Reserves 50m'), 10_000))?.click();
  setTableView('table', other);
  const left = dock?.getPanel(tabOf(base));
  const right = dock?.getPanel(tabOf(other));
  if (left && right) right.api.moveTo({ group: left.group, position: 'right' });
  left?.api.setActive();
  setTableView('table', base);
  // Each on its Grid, whatever mode the table last kept (Grid, Breakdown or Balance is kept with the project), chosen on
  // its ribbon's Home tab: the ribbon stays on the tab last used, Share for Base.
  for (const t of [base, other]) {
    dock?.getPanel(tabOf(t))?.api.setActive();
    (await until(() => tablePart(t, '[data-ribbon-tab="home"]'), 15_000))?.click();
    await wait(150);
    const mode = await until(() => tableParts<HTMLButtonElement>(t, 'button').find((b) => b.textContent?.trim() === 'Grid') ?? null, 15_000);
    mode?.click();
  }
  const grids = await until(() => {
    const g = [base, other].map((t) => q(`[data-tool-panel="reserves-table"][data-table="${t}"]`)).filter((e) => !!e && e.getClientRects().length > 0 && e.querySelector('[data-slot="table-grid"] [data-row="group"]'));
    return g.length === 2 ? g : null;
  }, 30_000);
  const all = [...document.querySelectorAll<HTMLElement>('[data-tool-panel="reserves-table"]')].map((e) => ({ mine: e.dataset.table === base || e.dataset.table === other, rects: e.getClientRects().length, rows: !!e.querySelector('[data-slot="table-grid"] [data-row="group"]') }));
  expect('two tabs side by side, each its own grid', !!grids && (dock?.groups.length ?? 0) >= 2, { grids: grids?.length ?? 0, groups: dock?.groups.length, all });
  const baseGrid = q(`[data-tool-panel="reserves-table"][data-table="${base}"]`);
  // A group of the grid picked in Base: its node, by the table's levels, is 50m's node too.
  const groupRow = baseGrid?.querySelector<HTMLElement>('[data-slot="table-grid"] [data-row="group"]');
  const groupPath = groupRow?.dataset.path ?? '';
  groupRow?.click();
  const followed = await until(() => {
    const o = q(`[data-tool-panel="reserves-table"][data-table="${other}"]`);
    return o && o.dataset.node && o.dataset.node === baseGrid?.dataset.node ? o.dataset.node : null;
  }, 15_000);
  expect('Follow the pick: a node picked in Base is picked in 50m by its node key', !!groupPath && !!followed, { picked: !!groupPath, followed: !!followed, depth: followed ? followed.split(' > ').length : 0 });
  await picture?.('library-11-tabs-beside');

  // Kept with the project: written a moment after the layout changed, saved, and laid out again as the project opens.
  await wait(1200);
  const layout = JSON.stringify((await tableTabs()) ?? '');
  expect('the tabs and their layout are kept with the project', layout.includes(tabOf(base)) && layout.includes(tabOf(other)), { chars: layout.length });
  const before = [...tabsNow()];
  await saveProject(path);
  const again = await openProject(path);
  await show(again);
  const back = await until(() => (tabsNow().length === before.length && tabCount() === before.length ? tabsNow() : null), 20_000);
  const groups = tablesDock()?.groups.length ?? 0;
  const same = !!back && [...back].sort().join() === [...before].sort().join();
  expect('reopened, the project lays its tabs out as they were: the same tables, side by side', same && groups >= 2, { tabs: back?.length ?? 0, was: before.length, groups });
  await picture?.('library-12-reopened');
}

/**
 * A template (decision 0158): two pits with a formula, a measure and a scenario, saved from Share; put on a table whose fields have
 * other names, each matched in the form; the same numbers, and the same scenario; then changed where it came from and here,
 * and brought up to the next revision. Waste over coal is 720,000 / 288,000 = 2.5; coal at 100 $/t is $28.8 M.
 */
async function checkTemplate(show: Show, expect: (what: string, ok: boolean, detail?: unknown) => void, picture: ((name: string) => Promise<void>) | null) {
  const made = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const levels = (table: string, names: string[]) => runCommand('table.levels', { table, levels: names.map((name) => ({ name })) });
  const from = await made('Two pits', 'Pit,Strip,Block,waste (bcm),coal (t)\nNorth,S1,B1,480000,96000\nSouth,S1,B1,240000,192000\n');
  await levels(from, ['Pit', 'Strip', 'Block']);
  const scenario = (
    await runCommand('schedule.new', {
      name: 'Two pits plan',
      table: from,
      processes: await made('T processes', 'process,field,order,digs\nPrestrip,waste,1,yes\nCoal dig,coal,2,yes\n'),
      rates: await made('T rates', 'unit,process,where,rate\nEX1,Prestrip,,1000\nLD1,Coal dig,,400\n'),
      equipment: await made('T equipment', 'unit,calendar\nEX1,Site\nLD1,Site\n'),
      calendars: await made('T calendars', 'calendar,from,hours\nSite,2027-06-16,24\n'),
    })
  ).record.outputs.find((o) => o.name === 'Two pits plan')?.id;
  const calc = (table: string, name: string, script: string, measure: boolean) => runCommand('table.calculate', { table, column: { name, unit: measure ? 'BCM/t' : '$', script, rule: { by: measure ? 'from_inputs' : 'sum' }, measure } });
  await calc(from, 'sales', 'row.coal * 100', false);
  await calc(from, 'ratio', 'row.waste / row.coal', true);
  const to = await made('Other pits', 'Area,Strip,Block,Overburden (bcm),ROM coal (t)\nNorth,S1,B1,480000,96000\nSouth,S1,B1,240000,192000\n');
  await levels(to, ['Area', 'Strip', 'Block']);
  await show(await projectSummary());
  await wait(500);

  // Said before it's saved: what it keeps.
  (await until(() => row('case', 'Two pits'), 15_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === from, 15_000);
  const save = async () => {
    await ribbon('share');
    (await until(() => tablePart(from, '[data-slot="table-save"]'), 10_000))?.click();
    const holds = await until(() => q('[data-slot="save-library-holds"]'), 10_000);
    const words = holds?.textContent ?? '';
    await typeIn('Its name in the library: a new name, or one there already for its next revision', 'Two pits plan');
    q('[data-slot="save-library-make"]')?.click();
    const line = await until(() => [...document.querySelectorAll('[data-slot="table-said"]')].map((e) => e.textContent ?? '').find((t) => /Two pits plan saved to .* revision \d+/.test(t)), 15_000);
    return { words, revision: Number(/revision (\d+)/.exec(line ?? '')?.[1] ?? 0) };
  };
  await ribbon('share');
  (await until(() => tablePart(from, '[data-slot="table-save"]'), 10_000))?.click();
  await until(() => q('[data-slot="save-library-holds"]'), 10_000);
  await picture?.('library-13-save-template');
  (await until(() => tablePart(from, '[data-slot="table-save"]'), 10_000))?.click();
  await wait(200);
  const first = await save();
  expect('Save to library says what a template of the table keeps, its formula, measure and scenario, and saves it', first.words.includes('1 formula, 1 measure') && first.words.includes('the scenario Two pits plan') && first.revision > 0, { words: first.words.slice(0, 200), revision: first.revision });

  // Put on the other table: what isn't there by name asked, and matched.
  (await until(() => row('case', 'Other pits'), 15_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === to, 15_000);
  await ribbon('share');
  (await until(() => tablePart(to, '[data-slot="table-add"]'), 10_000))?.click();
  pick(await until(() => q<HTMLSelectElement>('select[aria-label="The library item"]')), 'Two pits plan');
  const fields = await until(() => q('[data-slot="add-library-fields"]'), 15_000);
  const asked = [...document.querySelectorAll<HTMLElement>('[data-slot="add-library-fields"] [data-field]')].map((r) => `${r.dataset.field}=${r.dataset.to}`);
  const parts = q('[data-slot="add-library-parts"]')?.textContent?.trim();
  for (const [field, here] of [['waste', 'Overburden'], ['coal', 'ROM coal']]) {
    pick(q<HTMLSelectElement>(`select[aria-label="The field for ${field}"]`), here);
    await until(() => q(`[data-slot="add-library-fields"] [data-field="${field}"]`)?.dataset.to === here, 10_000);
  }
  const without = q('[data-slot="add-library-fields"]')?.dataset.without;
  expect('Add from library asks where each field it reads goes, numbers to numbers, and takes the matches', !!fields && without === '0' && parts === 'Formulas and measuresScenarios', { asked, without, parts });
  await picture?.('library-14-add-template');
  const undos = await undoMark();
  q('[data-slot="add-library-make"]')?.click();
  const grid = async (columns: string[]) => {
    const g = await tableGrid({ of: 'table', table: to }, { group: ['Area'], open: [], columns });
    return g.rows[0]?.cells ?? [];
  };
  const on = await until(() => [...document.querySelectorAll('[data-slot="table-said"]')].map((e) => e.textContent ?? '').find((t) => t.includes('added 1 formula, 1 measure')), 30_000);
  const numbers = on ? await grid(['sales', 'ratio']) : [];
  expect('the other table has the same numbers from its own fields, one undo', JSON.stringify(numbers) === JSON.stringify([28_800_000, 2.5]) && (await undoMark()) === undos + 1, { numbers, said: on?.slice(0, 260) });

  // Its scenario, run: done when the first one's is.
  const copy = (await projectSummary()).objects.find((o) => o.kind === 'schedule' && o.name === 'Two pits plan 2');
  const ends: (string | undefined)[] = [];
  for (const s of [scenario, copy?.id]) {
    if (!s) continue;
    await runCommand('schedule.run', { schedule: s });
    ends.push((await scheduleResults(s))?.end);
  }
  expect('its scenario came with it, named as the next, and finishes when the first does', ends.length === 2 && !!ends[0] && ends[0] === ends[1], ends);

  // The first changed and saved again; this one changed too: the library's taken, its own kept.
  await calc(from, 'sales', 'row.coal * 110', false);
  await calc(from, 'dig_cost', 'row.waste * 7', false);
  await calc(to, 'ratio', 'row["Overburden"] * 1.1 / row["ROM coal"]', true);
  await show(await projectSummary());
  (await until(() => row('case', 'Two pits'), 15_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === from, 15_000);
  const second = await save();
  (await until(() => row('case', 'Other pits'), 15_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === to, 15_000);
  await ribbon('share');
  (await until(() => tablePart(to, '[data-slot="table-add"]'), 10_000))?.click();
  (await until(() => q('[data-slot="template-on"][data-name="Two pits plan"] [data-slot="template-update"]'), 15_000))?.click();
  const changes = await until(() => q('[data-slot="library-changes"]'), 15_000);
  const words = changes?.textContent ?? '';
  await picture?.('library-15-update-template');
  q('[data-slot="library-update-make"]')?.click();
  await until(() => [...document.querySelectorAll('[data-slot="table-said"]')].some((e) => e.textContent?.includes(`to ${second.revision}, `)), 15_000);
  const now = await grid(['sales', 'dig_cost', 'ratio']);
  expect(
    'Update from library takes what the template changed and keeps what this table changed',
    words.includes('the formula sales changed') && words.includes('the formula dig_cost added') && words.includes('This table changed, kept: the formula ratio') && !words.includes('Also') && Math.abs(Number(now[0]) - 31_680_000) < 1e-3 && now[1] === 5_040_000 && Math.abs(Number(now[2]) - 2.75) < 1e-9,
    { words: words.slice(0, 260), now },
  );
}

/**
 * A reserves table's whole structure as a template (decision 0160): Reserves Base saved, and put on a new, empty table from Use a
 * template…, its blocks matched to what it reads and run: the same total in every number, in the same fields, one undo.
 */
async function checkStructure(base: string, show: Show, expect: (what: string, ok: boolean, detail?: unknown) => void, picture: ((name: string) => Promise<void>) | null) {
  const open = async (name: string, id: string) => {
    (await until(() => row('case', name), 15_000))?.click();
    await until(() => q('[data-slot="table-bar"]')?.dataset.table === id, 15_000);
  };
  const totals = async (table: string) => {
    const g = await tableGrid({ of: 'table', table }, { group: ['strip', 'seam'], open: [] });
    return { names: g.columns.map((c) => c.name), rows: g.rows.length, cells: g.rows.map((r) => r.cells) };
  };
  await open('Reserves Base', base);
  await ribbon('share');
  (await until(() => tablePart(base, '[data-slot="table-save"]'), 10_000))?.click();
  const holds = (await until(() => q('[data-slot="save-library-holds"]'), 10_000))?.textContent ?? '';
  await typeIn('Its name in the library: a new name, or one there already for its next revision', 'Demo reserves');
  q('[data-slot="save-library-make"]')?.click();
  const saved = await until(() => [...document.querySelectorAll('[data-slot="table-said"]')].map((e) => e.textContent ?? '').find((t) => /Demo reserves saved to .* revision \d+/.test(t)), 15_000);
  expect('a reserves table is saved as a template with its levels, fields and dataflow', !!saved && /the levels /.test(holds) && /dataflow/.test(holds), holds.slice(0, 300));

  const made = (await runCommand('table.new', { name: 'Next pit' })).record.outputs[0].id;
  await show(await projectSummary());
  await open('Next pit', made);
  const at = (sel: string) => tablePart(made, sel);
  if (!at('[data-slot="template"]')) (await formButton('setup', 'table-template'))?.click();
  (await until(() => at('[data-slot="template-card"][data-template="library:Demo reserves"]'), 15_000))?.click();
  const site = await until(() => at('[data-slot="template-site"]'), 10_000);
  const layer = await until(() => at('[data-slot="template-layer"]') as HTMLSelectElement | null, 10_000);
  pick(layer, [...(layer?.options ?? [])].find((o) => o.textContent?.startsWith('9 blocks ('))?.value ?? '');
  const go = () => at('[data-slot="template-go"]') as HTMLButtonElement | null;
  await until(() => go()?.disabled === false && document.querySelectorAll('[data-slot="template-reads"] [data-read]').length > 0, 30_000);
  await wait(500);
  const reads = [...document.querySelectorAll<HTMLElement>('[data-slot="template-reads"] [data-read]')].map((r) => `${r.dataset.read}=${r.dataset.from}${r.dataset.missing === 'yes' ? ' missing' : ''}`);
  await picture?.('library-16-use-template');
  expect('Use a template… lists it beside Reserves and says what these blocks call each thing it reads, only the moistures they never had missing', !!site && reads.length > 10 && reads.filter((r) => r.endsWith('missing')).join() === 'mad= missing,mis= missing', { reads, why: at('[data-slot="template-why"]')?.textContent });
  const undos = await undoMark();
  go()?.click();
  const done = await until(() => {
    const line = [...document.querySelectorAll('[data-slot="table-said"], [data-slot="template-refused"]')].map((e) => e.textContent ?? '').find((t) => t.includes('Ran Next pit') || t.includes('refused'));
    return line ?? null;
  }, 180_000);
  const was = await totals(base);
  const now = await totals(made);
  const same = (a: unknown, b: unknown) => (typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) <= 1e-9 * Math.max(1, Math.abs(a)) : a === b);
  // Which run, dataflow and parameters made a row are each table's own.
  const differs = was.names.filter((n, i) => !n.startsWith('Summary\\Audit\\') && was.cells.some((r, k) => !same(r[i], now.cells[k]?.[now.names.indexOf(n)])));
  expect('added and run, the new table has the same fields and the same number in every strip, one undo', !!done && was.names.length > 5 && was.rows > 1 && was.rows === now.rows && JSON.stringify([...was.names].sort()) === JSON.stringify([...now.names].sort()) && differs.length === 0 && (await undoMark()) === undos + 1, { said: done?.slice(0, 400), fields: [was.names.length, now.names.length], rows: [was.rows, now.rows], differs: differs.slice(0, 8), undos: (await undoMark()) - undos });
  await picture?.('library-17-built');
}

/**
 * The mine plan template that comes with the app (decision 0161): in Use a template… with no work by the site, its note said,
 * and put on the demo's blocks it gives the money columns, a scenario that runs, and a margin in every strip.
 */
async function checkShipped(show: Show, expect: (what: string, ok: boolean, detail?: unknown) => void, picture: ((name: string) => Promise<void>) | null) {
  const made = (await runCommand('table.new', { name: 'Planned pit' })).record.outputs[0].id;
  await show(await projectSummary());
  (await until(() => row('case', 'Planned pit'), 15_000))?.click();
  await until(() => q('[data-slot="table-bar"]')?.dataset.table === made, 15_000);
  const at = (sel: string) => tablePart(made, sel);
  if (!at('[data-slot="template"]')) (await formButton('setup', 'table-template'))?.click();
  (await until(() => at('[data-slot="template-card"][data-template="library:Mine plan"]'), 15_000))?.click();
  const note = (await until(() => at('[data-slot="template-note"]'), 10_000))?.textContent ?? '';
  const layer = await until(() => at('[data-slot="template-layer"]') as HTMLSelectElement | null, 10_000);
  pick(layer, [...(layer?.options ?? [])].find((o) => o.textContent?.startsWith('9 blocks ('))?.value ?? '');
  const go = () => at('[data-slot="template-go"]') as HTMLButtonElement | null;
  await until(() => go()?.disabled === false && document.querySelectorAll('[data-slot="template-reads"] [data-read]').length > 0, 30_000);
  await wait(500);
  await picture?.('library-18-mine-plan');
  expect('the app lists its own mine plan template, and says its rates and prices are made up', /made up/.test(note), { note });
  go()?.click();
  const done = await until(() => [...document.querySelectorAll('[data-slot="table-said"], [data-slot="template-refused"]')].map((e) => e.textContent ?? '').find((t) => t.includes('Ran Planned pit') || t.includes('refused')) ?? null, 180_000);
  const plan = (await projectSummary()).objects.find((o) => o.kind === 'schedule' && o.name.startsWith('Base plan'));
  if (plan) await runCommand('schedule.run', { schedule: plan.id });
  await show(await projectSummary());
  const columns = ['Scheduled\\Coal\\tonnes', 'Revenue', 'Waste cost', 'Coal cost', 'Margin'];
  const g = await tableGrid({ of: 'table', table: made }, { group: ['strip'], columns, open: [] });
  // Margin is revenue less both costs on every row, the total's too.
  const adds = g.rows.filter((r) => typeof r.cells[4] === 'number' && Math.abs((r.cells[1] as number) - (r.cells[2] as number) - (r.cells[3] as number) - (r.cells[4] as number)) <= 1e-6 * Math.abs(r.cells[1] as number));
  expect('put on a pit and its schedule run, every strip has its margin', !!done && !!plan && g.rows.length > 1 && adds.length === g.rows.length, { done: done?.slice(0, 200), plan: !!plan, rows: g.rows.length, adds: adds.length, said: g.said });
  await wait(800);
  await picture?.('library-19-mine-plan-run');
}

/**
 * Parameters of their own columns (decision 0157), on the sheet filling its side: the one big table split, two parts put in
 * a folder, a row for a range typed and one for the blocks picked on the pit, the rows filtered by a range, and the picked
 * block's values said with the row each came from. Every step undone after, so what follows finds the table as it was.
 */
async function parameterSteps(table: string, expect: (what: string, ok: boolean, detail?: unknown) => void, show: Show, select: (ids: string[]) => void, picture: ((name: string) => Promise<void>) | null) {
  const sheet = '[data-slot="table-sheet"][data-sheet="parameters"]';
  const at = (slot: string) => q(`${sheet} [data-slot="${slot}"]`);
  const all = (slot: string) => [...document.querySelectorAll<HTMLElement>(`${sheet} [data-slot="${slot}"]`)];
  const own = async () => (await tableRecipe(table)).filter((o) => o.kind === 'parameter table');
  const open = async (name: string) => {
    (await until(() => all('own-object').find((o) => o.dataset.name === name), 10_000))?.click();
    await until(() => q<HTMLInputElement>(`${sheet} [data-slot="parameter-editor"] span.font-semibold`)?.textContent === name, 10_000);
    await wait(400);
  };
  const mark = await undoMark();
  const before = await own();
  at('parameter-split-open')?.click();
  const parts = await until(() => (all('split-part').length > 1 ? all('split-part').map((p) => p.dataset.name ?? '') : null), 10_000);
  await picture?.('parameters-1-split');
  at('split-make')?.click();
  await until(() => all('own-object').some((o) => o.dataset.name === 'Losses'), 15_000);
  const made = await own();
  expect('Split makes a parameter for each group, listed with its rows and columns', !!parts && made.length === before.length - 1 + parts.length && all('own-object').some((o) => /\d rows? · \d+ columns?/.test(o.textContent ?? '')), { parts, made: made.length });

  // Two in a folder of their own.
  for (const name of ['Losses', 'Dilution']) {
    await open(name);
    const label = 'The folder this parameter is kept in';
    const box = q<HTMLInputElement>(`input[aria-label="${label}"]`);
    box?.focus();
    await typeIn(label, 'Reserves');
    box?.blur();
    await until(() => all('own-folder').some((f) => f.dataset.name === 'Reserves' && f.querySelector(`[data-name="${name}"]`)), 10_000);
  }
  expect('a folder holds the parameters put in it', all('own-folder').find((f) => f.dataset.name === 'Reserves')?.querySelectorAll('[data-slot="own-object"]').length === 2);

  // A row for a range typed, its one value: blank in the rest, left to the row below.
  await open('Losses');
  const losses = made.find((o) => o.name === 'Losses');
  const rows = () => all('parameter-range').length + document.querySelectorAll(`${sheet} tbody input[aria-label$=", range"]`).length;
  const first = rows();
  at('parameter-add-row')?.click();
  await until(() => q(`${sheet} input[aria-label="Row 1, range"]`), 5_000);
  await typeIn('Row 1, range', 'seam: L; strip: 4-6');
  const box = q<HTMLInputElement>('input[aria-label="Row 1, range"]');
  for (const key of ['Escape', 'Enter']) box?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
  await typeIn('Row 1, roof_loss', '0.3');
  const counted = await until(() => (all('parameter-range')[0]?.dataset.range === 'seam: L; strip: 4-6' ? all('parameter-blocks')[0]?.textContent : null), 10_000);
  expect('a row for a range typed says the blocks it is for', rows() === first + 1 && /^\d[\d,]* blocks?$/.test(counted ?? ''), { said: all('parameter-range')[0]?.textContent, counted });

  // A block picked on the pit: each value with the row it came from.
  const solids = await reservesSolids(table, ['Pit', '5', 'B2', 'L']);
  select(solids);
  const line = await until(() => (/^Strip 5, block B2, seam L/.test(at('parameters-picked')?.textContent ?? '') && /0\.3 m from the row Seam L, strips 4-6/.test(at('parameters-picked')?.textContent ?? '') ? at('parameters-picked')?.textContent : null), 10_000);
  const goldOf = [...document.querySelectorAll<HTMLInputElement>(`${sheet} input[title$="where the picked solid takes its value"]`)].map((i) => i.getAttribute('aria-label'));
  expect('the block picked takes roof loss from the range and the rest from the row below, said and lit', !!line && /from the row Material coal, as the rows above leave it blank/.test(line) && goldOf.includes('Row 1, roof_loss') && goldOf.includes('Row 2, floor_loss'), { line: line ?? at('parameters-picked')?.textContent, goldOf });
  await picture?.('parameters-2-losses');

  // Add row for these: the whole seam of that block is one row, first.
  at('parameter-add-picked')?.click();
  const added = await until(() => (rows() === first + 2 ? all('parameter-range')[0]?.dataset.range : null), 10_000);
  expect('Add row for these says exactly the block picked, in one row read first', added === 'strip: 5; block: B2; seam: L', { added, rows: rows() });
  await picture?.('parameters-3-added');

  // Only the rows that touch a range.
  await typeIn('Show only the rows that touch a range', 'strip: 1');
  const touching = await until(() => at('parameter-touching')?.textContent, 10_000);
  await until(() => rows() === first, 10_000);
  expect('the filter keeps the rows that touch a range', rows() === first && !!touching, { touching, rows: rows() });
  await typeIn('Show only the rows that touch a range', '');
  await until(() => rows() === first + 2, 10_000);

  // Saved: one revision, its rows as shown.
  [...document.querySelectorAll<HTMLButtonElement>(`${sheet} [data-slot="parameter-editor"] button`)].find((b) => b.textContent?.trim() === 'Save')?.click();
  const saved = await (async () => {
    for (let k = 0; k < 50 && losses; k++) {
      const d = await objectDetails(losses.id);
      if (d.measures.kind === 'parameter_table' && d.measures.parameters.rows.length === first + 2) return d.measures.parameters.rows;
      await wait(100);
    }
    return null;
  })();
  expect('Save writes the rows as typed', saved?.[1]?.when?.seam === 'L' && saved[1].when?.strip === '4-6' && saved[1].values.roof_loss === 0.3, saved?.slice(0, 2));

  select([]);
  for (let k = 0; k < 12 && (await undoMark()) !== mark; k++) await show(await undo());
  await until(() => all('own-object').some((o) => o.dataset.name === before[0]?.name), 10_000);
  expect('undo puts the one table back', (await own()).length === before.length);

  // A new one of the table's own (+ New parameter): named, its first column and unit, in a folder; opened ready to type.
  const why = async () => (await caseState(table)).dataflows.flatMap((d) => d.why);
  const clean = await why();
  const start = await undoMark();
  at('parameter-new')?.click();
  await until(() => at('parameter-new-form'), 5_000);
  const make = () => at('parameter-new-make') as HTMLButtonElement | null;
  const blank = make()?.disabled;
  await typeIn('Name of the new parameter', before[0]?.name ?? '');
  await typeIn('Its first column', 'distance');
  await typeIn('Unit of its first column', 'km');
  await typeIn('Folder for the new parameter', 'Haulage');
  await picture?.('parameters-4-new');
  await until(() => !make()?.disabled, 3_000);
  make()?.click();
  const taken = await until(() => at('parameter-new-said')?.textContent, 10_000);
  expect('New parameter asks for a name and a column, and refuses a name taken', blank === true && /already: give this one another name/.test(taken ?? ''), { blank, taken });
  await typeIn('Name of the new parameter', 'Haul distance');
  await until(() => !at('parameter-new-said')?.textContent, 3_000);
  make()?.click();
  const opened = await until(() => (q(`${sheet} [data-slot="parameter-editor"] span.font-semibold`)?.textContent === 'Haul distance' ? q<HTMLInputElement>(`${sheet} input[aria-label="Row 1, distance"]`) : null), 15_000);
  const focused = await until(() => (opened && document.activeElement?.getAttribute('aria-label') === 'Row 1, distance' ? true : null), 5_000);
  const mine = await own();
  expect(
    'the new one is the table’s own, last, in its folder, opened on its Everywhere row ready to type',
    !!opened && !!focused && mine.length === before.length + 1 && mine[mine.length - 1].name === 'Haul distance' && mine[mine.length - 1].owned && all('own-folder').some((f) => f.dataset.name === 'Haulage') && all('parameter-range')[0]?.textContent?.includes('Everywhere') === true,
    { opened: !!opened, focused, own: mine.map((o) => o.name), range: all('parameter-range')[0]?.textContent },
  );
  expect('blank, it leaves the table as up to date as it was', JSON.stringify(await why()) === JSON.stringify(clean), { clean, now: await why() });
  await typeIn('Row 1, distance', '3.5');
  await wait(300);
  const held = (at('parameter-new') as HTMLButtonElement | null)?.disabled;
  [...document.querySelectorAll<HTMLButtonElement>(`${sheet} [data-slot="parameter-editor"] button`)].find((b) => b.textContent?.trim() === 'Save')?.click();
  const values = await (async () => {
    for (let k = 0; k < 50; k++) {
      const d = await objectDetails(mine[mine.length - 1].id);
      if (d.measures.kind === 'parameter_table' && d.measures.parameters.rows[0]?.values.distance !== undefined) return d.measures.parameters.rows[0].values;
      await wait(100);
    }
    return null;
  })();
  const now = await why();
  expect('a value typed is saved, and the table is said to be out of date for it by name', held === true && values?.distance === 3.5 && now.includes('Haul distance changed'), { held, values, now });
  await picture?.('parameters-5-made');

  // Copy as new: of the same table, in the same folder, opened.
  await until(() => !(at('parameter-copy') as HTMLButtonElement | null)?.disabled, 5_000);
  await wait(400);
  at('parameter-copy')?.click();
  await until(() => q(`${sheet} [data-slot="parameter-editor"] span.font-semibold`)?.textContent === 'Haul distance copy', 10_000);
  const copies = await own();
  const copy = copies.find((o) => o.name === 'Haul distance copy');
  expect('Copy as new stays with the table, in the same folder', copies.length === before.length + 2 && copy?.owned === true && copy.folder === 'Haulage' && all('own-object').some((o) => o.dataset.name === 'Haul distance copy'), copies.map((o) => o.name));
  for (let k = 0; k < 6 && (await undoMark()) !== start; k++) await show(await undo());
  await until(() => !all('own-object').some((o) => o.dataset.name === 'Haul distance'), 10_000);
  expect('undo takes them off, a run at a time', (await own()).length === before.length && JSON.stringify(await why()) === JSON.stringify(clean));
}
