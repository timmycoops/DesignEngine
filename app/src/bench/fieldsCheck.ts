// `--fields <project.zdp>`: a table's Fields and Levels dialogs driven as Tim would (the Build Plan's "Fields and levels
// in the app plan", decision 8). The project (the demo pit saved by testdata/synthetic/workflow_demo.py with a build before
// the Table model) is opened and converted; its Base reserves table opened under Results; the headers' tags read; Fields
// opened, a basis set on a tonnage that needs one and the tag gone, a weight that can't be one refused and said; a
// fraction set added; Levels opened and the blocks put in another order, the grid following; each undone. With
// `--pictures <folder>`, the window at each stage. Then right-click on the table (`rightClickCheck.ts`). Prints counts and
// field names only.
import type { DockviewApi } from 'dockview-react';
import { checkLinks, openProject, type ProjectSummary, tableModel, undo, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { showPanel } from '../workspace/Workspace';
import { openHome } from '../workspace/tablesSide';
import { setLook } from '../panels/tableLook';
import { pressSetup, tableParts } from './tablePart';
import { windowPicture } from './windowPicture';
import { checkRightClick } from './rightClickCheck';
import { checkRunSeen } from './runSeenCheck';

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

const pick = (sel: HTMLSelectElement | null, value: string) => {
  if (!sel) return false;
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(sel, value);
  sel.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
};
const select = (label: string) => document.querySelector<HTMLSelectElement>(`select[aria-label="${CSS.escape(label)}"]`);
// A field's settings open under its line when it's clicked (Tim, 8 December, beside the prototype).
const openField = async (name: string) => {
  if (document.querySelector(`[data-field-settings="${CSS.escape(name)}"]`)) return;
  document.querySelector<HTMLElement>(`[data-slot="fields-list"] [data-field="${CSS.escape(name)}"]`)?.click();
  await until(() => document.querySelector(`[data-field-settings="${CSS.escape(name)}"]`), 5_000);
};
const openFolder = async (folder: string) => {
  const head = document.querySelector<HTMLElement>(`[data-slot="fields-folder"][data-folder="${CSS.escape(folder)}"]`);
  if (head && head.getAttribute('aria-expanded') !== 'true') head.click();
  await wait(100);
};
/** The Base table's panel: others are mounted, hidden, so every look and click stays inside this one. */
let within_panel = '';
const tags = (kind: string) => document.querySelectorAll(`${within_panel} [data-slot="reserves-grid"] [data-tag="${kind}"]`).length;
const said = (slot: string) => document.querySelector(`[data-slot="${slot}"]`)?.textContent ?? '';
const button = (slot: string) => document.querySelector<HTMLButtonElement>(`[data-slot="table-bar"] [data-slot="${slot}"]`) ?? document.querySelector<HTMLButtonElement>(`[data-slot="${slot}"]`);
/** An engine call given `ms` to answer, so a stall says where it was instead of holding the run. */
const within = <T,>(what: string, p: Promise<T>, ms = 30_000): Promise<T> =>
  Promise.race([p, new Promise<T>((_, no) => setTimeout(() => no(new Error(`${what} gave no answer in ${ms / 1000} s`)), ms))]);
/** The Fields or Levels sheet beside the table closed (decision 0121, decision 7), as its close in the corner does. */
const closeDialog = async () => {
  document.querySelector<HTMLElement>('[data-slot="table-sheet"] [data-slot="kit-sheet-close"]')?.click();
  await until(() => !document.querySelector('[data-slot="table-sheet"]'), 5_000);
};

export async function checkFields(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = viewport
    ? async (name: string) => {
        await wait(600);
        log(`fields: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`fields: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };

  log(`fields: opening ${path}`);
  const summary = await openProject(path);
  await show(summary);
  await wait(800);
  const { converted } = await within('check_links', checkLinks());
  expect('opening says what it converted, a line a table', converted.length >= 1, converted.map((l) => l.length));
  const base = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  expect('the project holds the Base reserves table', !!base);
  if (!base) return { ...results, failures };

  showPanel(api, 'results');
  openHome();
  (await until(() => document.querySelector<HTMLElement>(`[data-slot="tables-row"][data-id="${base.id}"]`)))?.click();
  const panel = await until(() => document.querySelector<HTMLElement>(`[data-tool-panel="reserves-table"][data-table="${base.id}"]`));
  expect('Results shows the Base table', !!panel);
  within_panel = `[data-tool-panel="reserves-table"][data-table="${base.id}"]`;
  tableParts<HTMLButtonElement>(base.id, 'button').find((b) => b.textContent === 'Grid')?.click();
  // What came in, its source fields, is under Every field (Tim, 8 December: Main fields is in situ, ROM and scheduled).
  setLook(base.id, { fields: 'all' });
  const grid = await until(() => document.querySelector(`[data-table="${base.id}"] [data-slot="reserves-grid"] th[data-col]`));
  expect('the grid shows', !!grid);
  const before = { basis: tags('basis'), needs: tags('needs-basis'), source: tags('source') };
  expect('headers carry a basis, a source tag and basis? where none', before.basis > 0 && before.source > 0 && before.needs > 0, before);
  await picture?.('fields-1-headers');

  // Fields: a basis set on a tonnage that needs one.
  await pressSetup(base.id, 'open-fields');
  const list = await until(() => document.querySelector('[data-slot="fields-list"] [data-field]'));
  expect('Fields opens on the table', !!list);
  const model = await within('table_model', tableModel(base.id));
  const needing = model.fields.filter((f) => f.needs_basis).map((f) => f.name);
  expect('the fields needing a basis come first', document.querySelector('[data-slot="fields-list"] [data-field]')?.getAttribute('data-field') === needing[0], { needing: needing.length });
  await picture?.('fields-2-dialog');
  const target = needing[0];
  await openField(target);
  pick(select(`${target}: its basis`), 'air_dried');
  await wait(200);
  button('fields-set')?.click();
  const setSaid = await until(() => /set/.test(said('fields-said')) && said('fields-said'), 15_000);
  expect('Set says what it did', !!setSaid, setSaid);
  const after = await within('table_model', tableModel(base.id));
  const took = after.fields.find((f) => f.name === target);
  expect('the field took the basis', took?.basis === 'air_dried', { field: target, basis: took?.basis ?? null, found: !!took });
  await closeDialog();
  await until(() => tags('needs-basis') < before.needs, 10_000);
  expect('its basis? tag is gone from the header', tags('needs-basis') === before.needs - 1, { before: before.needs, now: tags('needs-basis') });
  await within('undo', undo());
  expect('undo takes the basis off', (await within('table_model', tableModel(base.id))).fields.find((f) => f.name === target)?.basis == null);

  // A weight that can't be one: a volume weighted by itself, so it no longer adds up.
  await pressSetup(base.id, 'open-fields');
  await until(() => document.querySelector('[data-slot="fields-list"] [data-field]'));
  const volume = model.fields.find((f) => f.adds_up && /\\volume$/.test(f.name))?.name ?? '';
  await openFolder(volume.slice(0, volume.lastIndexOf('\\')));
  await openField(volume);
  pick(select(`${volume}: how it splits and adds`), 'weighted_by');
  await wait(200);
  pick(select(`${volume}: weighted by`), volume);
  await wait(200);
  button('fields-set')?.click();
  const refusedSaid = await until(() => /can't be weighted/.test(said('fields-said')) && said('fields-said'), 15_000);
  expect('a weight that does not add up is refused, the field named', !!refusedSaid && refusedSaid.includes(volume), refusedSaid ? refusedSaid.slice(0, 120) : null);
  expect('nothing was written', (await within('table_model', tableModel(base.id))).fields.find((f) => f.name === volume)?.rule?.by === 'sum');
  await picture?.('fields-3-refused');
  await closeDialog();

  // A fraction set, empty.
  await pressSetup(base.id, 'open-fields');
  await until(() => document.querySelector('[data-slot="fields-list"] [data-field]'));
  [...document.querySelectorAll<HTMLButtonElement>('[data-slot="kit-sheet"] button')].find((b) => b.textContent?.includes('+ Fraction set'))?.click();
  await until(() => document.querySelector('[data-slot="fraction-set"]'));
  await wait(300);
  const addSet = [...document.querySelectorAll<HTMLButtonElement>('[data-slot="fraction-set"] button')].find((b) => b.textContent?.includes('Add the set'));
  addSet?.click();
  await until(() => /Wash|fraction/i.test(said('fields-said')) && said('fields-said'), 10_000);
  await wait(1500);
  const withSet = await within('table_model', tableModel(base.id));
  expect('+ Fraction set adds the set and its columns', withSet.fraction_sets.length === 1 && withSet.fields.some((f) => f.name.startsWith('Wash\\F1.30\\')), { button: !!addSet, sets: withSet.fraction_sets.map((s) => s.name), said: said('fields-said').slice(0, 100) });
  await closeDialog();
  await within('undo', undo());

  // Levels: the blocks in another order, the grid following.
  await pressSetup(base.id, 'open-levels');
  const levels = await until(() => document.querySelector('[data-slot="levels-list"] [data-level="block"]'));
  expect('Levels opens with the block level', !!levels);
  await picture?.('fields-4-levels');
  // The block level picked, its positions listed beside the levels (0119), a row each to drag.
  document.querySelector<HTMLElement>('[data-slot="levels-list"] [data-level="block"]')?.click();
  await until(() => document.querySelector('[data-slot="levels-positions"][data-level="block"] tr[data-position]'));
  const chips = [...document.querySelectorAll<HTMLElement>('[data-slot="levels-positions"][data-level="block"] tr[data-position]')];
  const was = chips.map((c) => c.dataset.position ?? '');
  if (chips.length > 1) {
    const last = chips[chips.length - 1];
    last.dispatchEvent(new DragEvent('dragstart', { bubbles: true }));
    await wait(200);
    chips[0].dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true }));
    await wait(100);
    chips[0].dispatchEvent(new DragEvent('drop', { bubbles: true }));
  }
  await wait(300);
  button('levels-set')?.click();
  await wait(1500);
  const now = (await within('table_model', tableModel(base.id))).levels.find((l) => l.name === 'block')?.positions ?? [];
  expect('the last block dragged first is kept', now[0] === was[was.length - 1] && now.length === was.length, { blocks: was.length });
  await closeDialog();
  await within('undo', undo());
  expect('undo puts the order back', ((await within('table_model', tableModel(base.id))).levels.find((l) => l.name === 'block')?.positions ?? [])[0] === was[0]);

  // The level the seams are in, whatever it's called (decision 0159): the demo's is found by its name, and another can be picked.
  await pressSetup(base.id, 'open-levels');
  const seams = await until(() => document.querySelector<HTMLSelectElement>('[data-slot="levels-seam"]'));
  const byName = seams?.value;
  if (seams) {
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(seams, 'bench');
    seams.dispatchEvent(new Event('change', { bubbles: true }));
  }
  await wait(300);
  await picture?.('fields-5-seam');
  const shown = document.querySelector('[data-slot="levels-seam-mark"]')?.closest('[data-level]')?.getAttribute('data-level');
  button('levels-set')?.click();
  await wait(1500);
  const marked = (await within('table_model', tableModel(base.id))).levels.filter((l) => l.seam).map((l) => l.name);
  expect('another level is made the seam, one at a time', byName !== '' && shown === 'bench' && marked.join() === 'bench', { byName, shown, marked });
  await closeDialog();
  await within('undo', undo());

  // Right-click on the table and its sheets (decision 0121, decision 8).
  await checkRightClick(base.id, within_panel, expect, picture);
  // A run you can see (decision 0121, decision 9).
  await checkRunSeen(base.id, within_panel, summary, expect, picture);
  return { ...results, failures };
}
