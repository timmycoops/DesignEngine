// `--plant <project.zdp>`: a plant put on a table that has washability as a planner would (Plant step plan, 0135), on
// "Washability filled.zdp" made by testdata/synthetic/washability_demo.py. The Dataflow sheet opened, + Plant pressed, a
// density mistyped then put right, added; What it makes before Run and after it; a density, a seam and a node picked; its
// densities changed and undone; its numbers opened. With `--pictures <folder>`, the window at each stage. Prints counts and
// names only; nothing is saved.
import type { DockviewApi } from 'dockview-react';
import { openProject, plantMade, type ProjectSummary, tableModel, tablePlants, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { openItem, setTableView } from '../workspace/tablesSide';
import { openSheet, setLook } from '../panels/tableLook';
import { showPanel } from '../workspace/Workspace';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
type Show = (summary: ProjectSummary) => Promise<void> | undefined;

async function until<T>(get: () => T | null | undefined | false, ms = 20_000): Promise<T | null> {
  for (let k = 0; k < ms / 50; k++) {
    const got = get();
    if (got) return got;
    await wait(50);
  }
  return null;
}

const q = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector<T>(sel);
const words = (sel: string) => q(sel)?.textContent?.trim() ?? '';
const sheet = () => q('[data-slot="plant-sheet"]');
// Whether its numbers are up to date, as said on its tab, and in Design's own panel of it, which waits out of sight (0133).
const dateOnTab = () => words('[data-slot="tables-item-view"] [data-slot="table-date"]');
const dateOnDesign = () => [...document.querySelectorAll('[data-slot="table-date"]')].find((e) => !e.closest('[data-slot="tables-item-view"]'))?.textContent?.trim() ?? '';
const press = async (sel: string) => (await until(() => q<HTMLButtonElement>(`${sel}:not(:disabled)`)))?.click();
const rows = () => [...document.querySelectorAll<HTMLElement>('[data-slot="plant-density"]')].map((r) => r.dataset.density);

export async function checkPlant(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = async (name: string) => {
    if (!viewport) return;
    await wait(600);
    log(`plant: ${await writePicture(name, await windowPicture(viewport))}`);
  };
  const api = dock();
  if (!api) return { error: 'no dock' };
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    if (!ok) failures.push(what);
    log(`plant: ${what}: ${ok ? 'yes' : 'FAILED'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };
  const type = (box: HTMLInputElement | null, value: string) => {
    if (!box) return;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(box, value);
    box.dispatchEvent(new Event('input', { bubbles: true }));
  };
  const choose = (label: string, value: string) => {
    const box = q<HTMLSelectElement>(`select[aria-label="${label}"]`);
    if (!box) return;
    box.value = value;
    box.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const near = (a: number, b: number) => Math.abs(a - b) < 0.051;

  const summary = await openProject(path);
  await show(summary);
  await wait(500);
  const table = summary.objects.find((o) => o.kind === 'table');
  expect('the project holds a table', !!table);
  if (!table) return { failures };
  // The table open on Design too, behind the Tables side while the plant goes on.
  showPanel(api, 'restable');
  expect('the table is open on Design', !!(await until(() => dateOnDesign() === 'Up to date')), dateOnDesign());
  showPanel(api, 'case');
  openItem('case', table.id);
  setTableView('table', table.id);
  openSheet(table.id, 'dataflow');

  await press('[data-slot="build-add-plant"]');
  const add = () => q<HTMLButtonElement>('[data-slot="build-plant-add"]');
  await until(() => add()?.disabled === false);
  expect('+ Plant opens filled in and ready', add()?.disabled === false, words('[data-slot="build-plant-missing"]'));
  await picture('plant-1-form');
  const box = q<HTMLInputElement>('[data-slot="build-plant-form"] input');
  type(box, '1.4 14');
  await until(() => add()?.disabled);
  expect('a density mistyped is said, and holds it back', add()?.disabled === true && /from 1 to 3/.test(words('[data-slot="build-plant-missing"]')));
  type(box, '1.35 1.40 1.45 1.50 1.55 1.60');
  await until(() => add()?.disabled === false);
  add()?.click();
  expect('added: its step has What it makes, Plant numbers and Densities…', !!(await until(() => q('[data-slot="build-plant-makes"]') && q('[data-slot="build-plant-numbers"]') && q('[data-slot="build-plant-densities"]'))));
  expect('the table is out of date till it runs', !!(await until(() => dateOnTab() === 'Out of date')), { tab: dateOnTab(), design_behind: dateOnDesign() });
  await picture('plant-2-added');
  showPanel(api, 'restable');
  expect("Design's panel of it says so once it's back in sight", !!(await until(() => dateOnDesign() === 'Out of date')), dateOnDesign());
  showPanel(api, 'case');
  openItem('case', table.id);

  await press('[data-slot="build-plant-makes"]');
  await until(() => sheet()?.dataset.ran === 'no');
  expect('before Run it says so', !!q('[data-slot="plant-not-run"]'), words('[data-slot="plant-not-run"]'));
  await press('[data-slot="sheet-run"]');
  await until(() => sheet()?.dataset.ran === 'yes' && rows().length === 6 && !q('[data-slot="plant-stale"]'), 60_000);
  expect('Run works out its six densities', rows().length === 6 && !q('[data-slot="plant-stale"]'), rows());
  const plant = (await tablePlants(table.id))[0];
  const all = await plantMade(table.id, plant.dataflow, [], {});
  const curve = q('[data-slot="plant-curve"]');
  expect('its curve is drawn beside a perfect cut', curve?.dataset.points === '6' && Number(curve?.dataset.perfect) === all.perfect.length && !!curve?.querySelector('canvas'), all.perfect.length);
  await picture('plant-3-makes');

  q('[data-slot="plant-density"][data-density="1.55"]')?.click();
  await until(() => q('[data-slot="plant-set-at"]')?.dataset.density === '1.55');
  const at = all.at.find((s) => s.density === 1.55);
  const shown = parseFloat(words('[data-slot="plant-set-at"]'));
  expect('a density picked says what it makes, as the table adds it up', near(shown, at?.yield ?? NaN), shown);
  expect('and what it keeps of each fraction', q('[data-slot="plant-kept"]')?.querySelectorAll('.contents').length === all.fractions.length);

  const model = await tableModel(table.id);
  const seam = model.levels.find((l) => /^seam$/i.test(l.name));
  let one = '';
  for (const p of seam?.positions ?? []) if (!one && (await plantMade(table.id, plant.dataflow, [], { [seam?.name ?? '']: p })).records > 0) one = p;
  const ofSeam = await plantMade(table.id, plant.dataflow, [], { [seam?.name ?? '']: one });
  choose('The seam', one);
  await until(() => sheet()?.dataset.records === String(ofSeam.records));
  expect('one seam: its own records alone', ofSeam.records < all.records && sheet()?.dataset.records === String(ofSeam.records), [ofSeam.records, all.records]);
  await picture('plant-4-one-seam');
  choose('The seam', '');
  const word = model.levels[1]?.positions?.[0];
  const top = model.levels[0]?.positions?.[0];
  const node = top && word ? [top, word] : [];
  const under = await plantMade(table.id, plant.dataflow, node, {});
  setLook(table.id, { node });
  await until(() => sheet()?.dataset.records === String(under.records));
  expect('a node picked in the table: its records alone', node.length === 2 && under.records > 0 && under.records < all.records && sheet()?.dataset.records === String(under.records), under.records);
  setLook(table.id, { node: [] });
  await until(() => sheet()?.dataset.records === String(all.records));

  await press('[data-slot="plant-densities"]');
  type(await until(() => q<HTMLInputElement>('[data-slot="plant-densities-form"] input')), '1.40 1.45 1.50 1.55 1.60 1.70');
  await until(() => /1\.35 off/.test(words('[data-slot="plant-densities-said"]')));
  expect('a density to come off is said first', /1\.35 off/.test(words('[data-slot="plant-densities-said"]')));
  await press('[data-slot="plant-densities-change"]');
  await until(() => rows().length === 5);
  expect('off at once; the new one waits for Run', rows()[0] === '1.40' && rows().length === 5 && /1\.70 not worked out yet/.test(words('[data-slot="plant-checks"]')), words('[data-slot="plant-said"]'));
  expect('out of date till it runs, said there and on the table', !!(await until(() => q('[data-slot="plant-stale"]') && dateOnTab() === 'Out of date')));
  await picture('plant-5-densities');
  await press('[data-slot="sheet-run"]');
  await until(() => rows().includes('1.70') && !q('[data-slot="plant-stale"]'), 60_000);
  expect('and the table is up to date again', !!(await until(() => dateOnTab() === 'Up to date')), dateOnTab());
  expect('Run works it out', rows().includes('1.70') && !/not worked out/.test(words('[data-slot="plant-checks"]')), rows());

  const densities = rows();
  // A picture is of the page unscrolled: the sheet's contents are moved up for this one, to its last cards.
  const first = sheet()?.firstElementChild as HTMLElement | null;
  const card = q('[data-slot="plant-set-at"]');
  if (first && card) first.style.marginTop = `${first.getBoundingClientRect().top - card.getBoundingClientRect().top + 48}px`;
  await picture('plant-6-kept');
  if (first) first.style.marginTop = '';
  await press('[data-slot="plant-numbers"]');
  expect('Plant numbers opens its parameters', !!(await until(() => /offset/i.test(words('[data-slot="table-sheet"][data-sheet="parameters"]')))));
  await picture('plant-7-numbers');
  return { records: all.records, densities, failures };
}
