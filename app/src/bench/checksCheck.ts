// `--checks <project.zdp>`: a table's checks driven as Tim would (Build a table plan, workstream 4b; decision 0117). The
// project (a copy of the demo pit saved by testdata/synthetic/workflow_demo.py) is opened and the Base table opened on
// Build; + Check makes one of each kind (Every block balances, which passes; no rows of in situ coal under 1,000 t,
// which fails; Base's in situ coal tonnes against Reserves 50m's, within 0.1 %); the Tables list shows the cross; the
// failed check's rows opened on Analyse and Select its solids picks them; one changed and taken off, each undone; then the
// project saved and opened again, its checks still there. With `--pictures <folder>`, the window at each stage. Prints
// counts and names only.
import type { DockviewApi } from 'dockview-react';
import { openProject, type ProjectSummary, saveProject, tableChecks, undo, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { openHome, openItem, setTableView } from '../workspace/tablesSide';
import { openSheet } from '../panels/tableLook';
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
const form = () => q('[data-slot="check-form"]');
const inForm = <T extends HTMLElement>(sel: string) => form()?.querySelector<T>(sel) ?? null;
const button = (within: HTMLElement | null, text: string) => [...(within?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find((b) => b.textContent?.trim() === text) ?? null;
const row = (name: string) => q(`[data-slot="build-checks"] [data-slot="check-row"][data-name="${CSS.escape(name)}"]`);
// The table itself with its Checks sheet beside it (decision 0121, decision 7), where Build's Checks part was.
const checksSheet = (table: string) => {
  setTableView('table', table);
  openSheet(table, 'checks');
};
const buildSaid = () => q('[data-slot="build-said"]')?.textContent ?? '';

export async function checkChecks(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = viewport
    ? async (name: string) => {
        await wait(700);
        log(`checks: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`checks: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };

  log(`checks: opening ${path}`);
  let summary = await openProject(path);
  await show(summary);
  await wait(800);
  const base = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  const other = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves 50m');
  expect('the project holds the Base and 50m tables', !!base && !!other);
  if (!base || !other) return { ...results, failures };
  const coal = 'Insitu\\Coal\\tonnes';

  // Base with its Checks sheet: empty.
  showPanel(api, 'case');
  openItem('case', base.id);
  checksSheet(base.id);
  // Its checks are read after the sheet shows: waited for, empty and + Check together.
  const part = await until(() => (q('[data-slot="build-checks-empty"]') && q('[data-slot="build-add-check"]') ? q('[data-slot="build-checks"]') : null), 20_000);
  expect('its Checks sheet is empty, with + Check', !!part, { part: !!q('[data-slot="build-checks"]'), empty: !!q('[data-slot="build-checks-empty"]'), add: !!q('[data-slot="build-add-check"]') });
  part?.scrollIntoView();

  // + Check: Every block balances, named already.
  q('[data-slot="build-add-check"]')?.click();
  await until(form, 10_000);
  button(form(), 'Every block balances')?.click();
  await wait(200);
  const named = inForm<HTMLInputElement>('input[aria-label="The check\'s name"]')?.value;
  inForm<HTMLButtonElement>('[data-slot="check-save"]')?.click();
  const balances = await until(() => row('Every block balances'), 15_000);
  expect('Every block balances saved, named for it, and passes', !!balances && balances.dataset.outcome === 'passes', { named, said: balances?.querySelector('[data-slot="check-said"]')?.textContent });

  // + Check: no rows of in situ coal under 1,000 t: fails.
  q('[data-slot="build-add-check"]')?.click();
  await until(form, 10_000);
  set(inForm<HTMLInputElement>('input[aria-label="The rows it looks for"]'), `${coal}: <1000`);
  set(inForm<HTMLInputElement>('input[aria-label="The check\'s name"]'), 'No small coal');
  await wait(200);
  const wait1 = q('[data-slot="check-wait"]')?.textContent ?? '';
  inForm<HTMLButtonElement>('[data-slot="check-save"]')?.click();
  const small = await until(() => row('No small coal'), 15_000);
  // Its rows as first found: the row's element stays the same as it changes, so its words are kept now.
  const smallRows = small?.querySelector('[data-slot="check-open"]')?.textContent;
  expect('No rows like these saved, and fails with its rows counted', !!small && small.dataset.outcome === 'fails' && !!small.querySelector('[data-slot="check-open"]'), { wait: wait1, said: small?.querySelector('[data-slot="check-said"]')?.textContent, rows: small?.querySelector('[data-slot="check-open"]')?.textContent });

  // + Check: a total, Base's in situ coal tonnes against 50m's within 0.1 %.
  q('[data-slot="build-add-check"]')?.click();
  await until(form, 10_000);
  button(form(), 'A total')?.click();
  await wait(300);
  const waits: string[] = [q('[data-slot="check-wait"]')?.textContent ?? ''];
  // Its fields are read after the form shows: waited for till the coal tonnes is among them.
  set(await until(() => { const f = inForm<HTMLSelectElement>('select[aria-label="The field it adds up"]'); return f && [...f.options].some((o) => o.value === coal) ? f : null; }, 15_000), coal);
  await wait(100);
  waits.push(q('[data-slot="check-wait"]')?.textContent ?? '');
  button(form(), 'Another table')?.click();
  await wait(100);
  set(inForm<HTMLSelectElement>('select[aria-label="The table it is held against"]'), other.id);
  set(inForm<HTMLInputElement>('input[aria-label="The check\'s name"]'), 'Coal against 50m');
  await wait(300);
  await picture?.('checks-1-form');
  inForm<HTMLButtonElement>('[data-slot="check-save"]')?.click();
  const total = await until(() => row('Coal against 50m'), 15_000);
  expect('a total against another table saved, saying both totals, and passes', !!total && total.dataset.outcome === 'passes', { waits, said: total?.querySelector('[data-slot="check-said"]')?.textContent });
  await picture?.('checks-2-build');

  // The Tables list: a cross beside Base, naming the check failing.
  openHome();
  const cell = await until(() => q(`[data-slot="tables-row"][data-id="${base.id}"] [data-slot="tables-row-checks"]`), 15_000);
  const otherCell = q(`[data-slot="tables-row"][data-id="${other.id}"] [data-slot="tables-row-checks"]`);
  expect('the Tables list shows a cross beside Base, naming its failing check', cell?.dataset.tone === 'refused' && /No small coal/.test(cell?.textContent ?? ''), { base: cell?.textContent, other: otherCell?.textContent });
  await picture?.('checks-3-tables-list');

  // The failed check's rows, opened under it in the Checks sheet (0121, ws6); Select its solids picks them.
  openItem('case', base.id);
  checksSheet(base.id);
  (await until(() => row('No small coal')?.querySelector<HTMLButtonElement>('[data-slot="check-open"]'), 15_000))?.click();
  const pane = await until(() => q('[data-slot="check-pane"][data-name="No small coal"]'), 15_000);
  const rows = await until(() => q('[data-slot="check-rows"]'), 15_000);
  const inSheet = !!pane?.closest('[data-slot="table-sheet"][data-sheet="checks"]');
  expect('its rows open in the Checks sheet, under the check', !!pane && inSheet && Number(rows?.dataset.count) > 0, { inSheet, rows: rows?.dataset.count, solids: rows?.dataset.solids, words: q('[data-slot="check-rows-words"]')?.textContent });
  q('[data-slot="check-rows-select-solids"]')?.click();
  const picked = await until(() => (/solids? picked on Design/.test(q('[data-slot="build-said"]')?.textContent ?? '') ? q('[data-slot="build-said"]')?.textContent : null), 10_000);
  expect('Select its solids picks them on Design', !!picked && Number(rows?.dataset.solids) > 0, picked);
  await picture?.('checks-4-analyse');

  // Changed in its sheet: under 500 t; then undone. Taken off; then undone.
  checksSheet(base.id);
  (await until(() => row('No small coal')?.querySelector<HTMLButtonElement>('[data-slot="check-edit"]'), 15_000))?.click();
  await until(form, 10_000);
  set(inForm<HTMLInputElement>('input[aria-label="The rows it looks for"]'), `${coal}: <500`);
  await wait(200);
  inForm<HTMLButtonElement>('[data-slot="check-save"]')?.click();
  // Changed, and worked out again: its rows read once they differ from those first found.
  const fewer = await until(() => (/changed check No small coal/.test(buildSaid()) && row('No small coal')?.querySelector('[data-slot="check-open"]')?.textContent !== smallRows ? row('No small coal') : null), 15_000);
  const before = smallRows;
  const after = fewer?.querySelector('[data-slot="check-open"]')?.textContent;
  expect('a check changed in place: fewer rows under 500 t', !!fewer && before !== after, { before, after });
  await show(await undo());
  await wait(500);
  (await until(() => row('No small coal')?.querySelector<HTMLButtonElement>('[data-slot="check-remove"]'), 10_000))?.click();
  const gone = await until(() => (!row('No small coal') ? true : null), 10_000);
  await show(await undo());
  const back = await until(() => row('No small coal'), 10_000);
  expect('taken off and back by undo', !!gone && !!back);

  // Saved and opened again: the three checks still there and worked out the same.
  const results1 = await tableChecks(base.id);
  const saved = await saveProject(path);
  summary = await openProject(path);
  await show(summary);
  await wait(800);
  const again = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  const results2 = again ? await tableChecks(again.id) : [];
  expect('saved and opened again, its checks are there and say the same', !!saved && results2.length === 3 && results2.every((c, i) => c.outcome === results1[i]?.outcome && c.said === results1[i]?.said), results2.map((c) => `${c.check.name}: ${c.outcome}`));
  if (again) {
    showPanel(api, 'case');
    openItem('case', again.id);
    checksSheet(again.id);
    await until(() => row('Coal against 50m'), 15_000);
    q('[data-slot="build-checks"]')?.scrollIntoView();
    await picture?.('checks-5-reopened');
  }
  return { ...results, failures };
}
