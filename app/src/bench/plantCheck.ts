// `--plant <project.zdp>`: a plant put on a table that has washability as a planner would (Plant step plan, 0135), on
// "Washability filled.zdp" made by testdata/synthetic/washability_demo.py. The Dataflow sheet opened, + Plant pressed, a
// density mistyped then put right, added; What it makes before Run and after it; a density, a seam and a node picked; its
// densities changed and undone; its numbers opened; then a scenario dug and blended on it: a perfect cut beside the plant's best,
// its campaigns planned at densities ticked from the plant's own, Flow and Compare, against the engine's own figures. With `--pictures <folder>`, the window at each stage. Prints counts and
// names only; nothing is saved.
import type { DockviewApi } from 'dockview-react';
import { openProject, plantMade, projectSummary, type ProjectSummary, runCommand, scheduleBlend, tableModel, tablePlants, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { showBlendSheet } from '../workspace/blendSheet';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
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

  // A scenario on it: one loader digging the coal over some five months.
  const read = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const hours = Math.max(1, all.rom / (150 * 24));
  const parts = {
    processes: await read('Processes', 'process,field,order,digs\nCoal dig,ROM\\Coal\\tonnes_ad,1,yes\n'),
    rates: await read('Rates', `unit,process,rate\nLD1,Coal dig,${hours.toFixed(3)}\n`),
    equipment: await read('Equipment', 'unit,calendar\nLD1,Site\n'),
    calendars: await read('Site calendar', 'calendar,from,hours\nSite,2027-01-01,24\n'),
  };
  const id = (await runCommand('schedule.new', { name: 'Base', table: table.id, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  const given = {
    feed: await read('Base feed', 'process,source\nCoal dig,seam\n'),
    products: await read('Base products', 'product,rank,quality,at least,at most,efficiency\nCoking,1,ash,,7,97\nThermal,2,ash,,16,\n'),
  };
  await runCommand('schedule.set', { schedule: id, parts: given });
  await runCommand('schedule.run', { schedule: id });
  await runCommand('schedule.blend', { schedule: id });
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'blend');
  showBlendSheet('result');
  const result = () => q('[data-slot="blend-result"]')?.dataset ?? ({} as DOMStringMap);
  const blendPage = () => q('[data-slot="blend-page"]')?.dataset ?? ({} as DOMStringMap);
  const settled = async (planned: boolean) => {
    for (let k = 0; k < 200; k++) {
      const v = await scheduleBlend(id);
      if (v.state.blended && v.state.changed === null && v.planned === planned) break;
      await wait(50);
    }
    await until(() => blendPage().busy === 'no' && blendPage().changed === '' && (result().planned !== '') === planned);
    await wait(200);
  };
  const sum = (xs: number[]) => xs.reduce((a, x) => a + x, 0);
  const close = (shown: string | undefined, want: number) => !!shown && Math.abs(Number(shown) - want) < 0.5;
  await settled(false);
  let v = await scheduleBlend(id);
  // The first by rank: more of it may leave less for the next.
  const first_ = (what: 'ideal' | 'plant' | 'plan') => sum(v.periods.map((p) => (what === 'ideal' ? p.made[0]?.tonnes : p.made[0]?.[what]?.tonnes) ?? 0));
  const best = () => sum(v.periods.flatMap((p) => p.made.map((m) => m.plant?.tonnes ?? 0)));
  const perfect = () => sum(v.periods.flatMap((p) => p.made.map((m) => m.tonnes)));
  expect("a scenario on it: the plant's best beside a perfect cut, as the engine has them", v.plant?.used === true && close(result().plant, best()) && first_('plant') > 0 && first_('plant') < first_('ideal') && /Plant's best/.test(words('[data-slot="blend-result"]')), { periods: v.periods.length, best: best(), perfect: perfect(), page: { ...result() } });
  const at_ = [...document.querySelectorAll<HTMLElement>('[data-slot="blend-washed-row"]')];
  expect('what it would wash at each density adds up to the coal, split between them', at_.length > 1 && close(`${sum(at_.map((r) => Number(r.dataset.tonnes)))}`, sum(v.periods.flatMap((p) => p.coal.map((c) => c.tonnes)))), at_.map((r) => r.dataset.at));
  await picture('plant-8-blend');
  const scrolled = async (sel: string, name: string) => {
    const top = q('[data-slot="blend-result"]') as HTMLElement | null;
    const to = q(sel);
    if (!top || !to) return expect(`${name} has something to show`, false);
    top.style.marginTop = `${top.getBoundingClientRect().top - to.getBoundingClientRect().top}px`;
    await picture(name);
    top.style.marginTop = '';
  };
  await scrolled('[data-slot="blend-coal"]', 'plant-9-blend-coal');
  showBlendSheet('products');
  expect('Products says its efficiency is in the yields already', !!(await until(() => q('[data-slot="blend-products-plant"]')?.dataset.used === 'yes')));
  await picture('plant-10-products');

  showBlendSheet('plant');
  await press('[data-slot="blend-add-plant"]');
  await settled(true);
  v = await scheduleBlend(id);
  const ticks = () => [...document.querySelectorAll<HTMLElement>('[data-slot="blend-density"]')];
  const ticked = () => ticks().filter((t) => t.dataset.on === 'yes').map((t) => t.dataset.density).join();
  await until(() => ticks().length === (v.plant?.densities.length ?? -1));
  expect('its campaigns planned from one of its own densities, the list to pick from', v.planned && v.rated && ticked() === '1.45' && ticks().length === densities.length, { ticked: ticked(), listed: ticks().length });
  const box_ = (d: string) => ticks().find((t) => t.dataset.density === d)?.closest('label')?.querySelector<HTMLElement>('input, button');
  expect("the last one can't be taken off", !!box_('1.45')?.matches(':disabled'));
  box_('1.6')?.click();
  await until(() => ticked() === '1.45,1.6');
  await settled(true);
  expect('another ticked, and it blends again', ticked() === '1.45,1.6' && blendPage().changed === '', { ticked: ticked(), page: { ...blendPage() } });
  await picture('plant-11-densities');
  showBlendSheet('result');
  await until(() => !!result().planned);
  await wait(300);
  v = await scheduleBlend(id);
  const plan = sum(v.periods.flatMap((p) => p.made.map((m) => m.plan?.tonnes ?? 0)));
  expect('all three answers, each no more than the one before', close(result().plant, best()) && close(result().planned, plan) && first_('plan') > 0 && first_('plan') <= first_('plant') + 1 && first_('plant') <= first_('ideal') + 1, { plan, best: best(), perfect: perfect(), page: { ...result() } });
  await picture('plant-12-three');
  await scrolled('[data-slot="blend-product"]', 'plant-13-three-cards');

  // A second scenario with no rules of its own, beside it.
  const other = (await runCommand('schedule.new', { name: 'No rules', table: table.id, ...parts })).record.outputs.find((o) => o.name === 'No rules')?.id ?? '';
  const copy = {
    feed: await read('Other feed', 'process,source\nCoal dig,seam\n'),
    products: await read('Other products', 'product,rank,quality,at least,at most\nCoking,1,ash,,8.5\nThermal,2,ash,,16\n'),
  };
  await runCommand('schedule.set', { schedule: other, parts: copy });
  await runCommand('schedule.run', { schedule: other });
  await runCommand('schedule.blend', { schedule: other });
  await show(await projectSummary());
  showBlendSheet('compare');
  const cellsOf = (key: string) => [...(q(`[data-slot="compare-row"][data-row="${key}"]`)?.querySelectorAll<HTMLElement>('td[data-value]') ?? [])].map((c) => c.dataset.value ?? '');
  await until(() => q('[data-slot="blend-compare"]')?.dataset.columns === '2');
  await wait(300);
  const [a, b] = await Promise.all([id, other].map((s) => scheduleBlend(s)));
  const of = (x: typeof a, what: 'ideal' | 'plant' | 'plan') => sum(x.periods.map((p) => (what === 'ideal' ? p.made[0]?.tonnes : p.made[0]?.[what]?.tonnes) ?? 0));
  expect("Compare: the plan against the other's best, and under it each one's perfect cut", close(cellsOf('product:Coking')[0], of(a, 'plan')) && close(cellsOf('product:Coking')[1], of(b, 'plant')) && close(cellsOf('ideal:Coking')[1], of(b, 'ideal')) && close(cellsOf('plant:Coking')[0], of(a, 'plant')), { main: cellsOf('product:Coking'), perfect: cellsOf('ideal:Coking'), best: cellsOf('plant:Coking') });
  await picture('plant-14-compare');
  pickSchedule(other);
  focusPart(other, 'blend');
  showBlendSheet('flow');
  await until(() => q('[data-slot="blend-flow"]'));
  showBlendSheet('result');
  expect('with room under its limit, it says its densities have run out', !!(await until(() => /1\.70 is the densest/.test(words('[data-slot="blend-densities-run-out"]')))), words('[data-slot="blend-product"]').slice(0, 200));
  await picture('plant-16-run-out');
  showBlendSheet('flow');
  expect("Flow is of the plant's best where nothing's planned", !!(await until(() => q('[data-slot="blend-flow"]') && !!q('[data-slot="flow-drawn"]'))));
  await picture('plant-15-flow');
  return { records: all.records, densities, failures };
}
