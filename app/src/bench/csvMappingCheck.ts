// `--csv-mapping <file.csv>`: the mapping step driven as Tim would (CSV mapping plan, workstream 2; decision 0124). A
// new table, its Inputs sheet, + From a CSV on testdata/synthetic/tables/strip_blocks.csv (made-up: 6 strips, 5 blocks,
// 3 seams, two rows with no seam): the step guesses pit › strip › block › seam with their nodes, Block name as the
// row's name, the volumes adding up, RD by volume and Ash by volume × RD; Comment is set to Leave out, and the step
// shows it set by you. Read it in: the table gets its four levels and 90 rows; Its mapping…, on the input's
// right-click, opens the kept mapping with Comment still left out. With `--pictures <folder>`, the window at each
// stage. Then Import a table from Find a command: the same step, the new table named in it, made by Read it in.
// Prints counts and names only.
import type { DockviewApi } from 'dockview-react';
import { type ProjectSummary, projectSummary, runCommand, writePicture } from '../bridge';
import { benchCsv } from '../panels/TableSetup';
import type { Viewport } from '../viewport/Viewport';
import { openItem, setTableView } from '../workspace/tablesSide';
import { showPanel } from '../workspace/Workspace';
import { pressSetup } from './tablePart';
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
const qa = (sel: string) => [...document.querySelectorAll<HTMLElement>(sel)];

export async function checkCsvMapping(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = viewport
    ? async (name: string) => {
        await wait(600);
        log(`csv-mapping: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`csv-mapping: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };

  // A new table, opened on the Tables side with its Inputs sheet.
  const made = await runCommand('table.new', { name: 'Strip blocks' });
  await show(made.summary);
  const id = made.record.outputs.find((o) => o.change === 'created')?.id;
  expect('a new table is made', !!id);
  if (!id) return { ...results, failures };
  showPanel(api, 'case');
  openItem('case', id);
  setTableView('table');
  const bar = () => q(`[data-slot="table-bar"][data-table="${id}"]`);
  await until(bar, 20_000);
  await pressSetup(id, 'setup-inputs');
  const add = await until(() => q('[data-slot="build-add-csv"]'), 10_000);
  await wait(800);
  const errors: string[] = [];
  const caught = (e: ErrorEvent | PromiseRejectionEvent) => errors.push(String('message' in e ? e.message : e.reason).slice(0, 200));
  window.addEventListener('error', caught);
  window.addEventListener('unhandledrejection', caught);
  benchCsv.next = path;
  (q('[data-slot="build-add-csv"]') ?? add)?.click();
  await wait(1500);
  benchCsv.next = null;
  results.after_the_click = { buttons: qa('[data-slot="build-add-csv"]').length, dialog: !!q('[data-slot="kit-dialog"]'), step: !!q('[data-slot="csv-map"]'), error: q('[data-slot="csv-map-error"]')?.textContent ?? '', line: q('[data-slot="kit-dialog"] p')?.textContent ?? '', errors };

  // The step opens with its guesses.
  const level = (name: string) => q(`[data-slot="csv-map-level"][data-level="${name}"]`);
  const column = (name: string) => q(`[data-slot="csv-map-column"][data-column="${name}"]`);
  const shown = await until(() => (level('seam') && column('Comment') ? q('[data-slot="csv-map"]') : null), 20_000);
  expect('+ From a CSV opens the mapping step, a card a column', !!shown && qa('[data-slot="csv-map-column"]').length === 12, { columns: qa('[data-slot="csv-map-column"]').length });
  const chain = qa('[data-slot="csv-map-level"]').map((l) => `${l.dataset.level}:${l.dataset.nodes}`);
  expect('it guesses pit › strip › block › seam with their nodes', chain.join(',') === 'pit:1,strip:6,block:30,seam:88', chain);
  const as = (c: string) => column(c)?.dataset.as;
  expect('Block name is the row name, Comment a field of words', as('Block name') === 'row_name' && as('Comment') === 'field', { name: as('Block name'), comment: as('Comment') });
  const why = (c: string) => column(c)?.querySelector('[data-slot="csv-map-why"]')?.textContent ?? '';
  expect('Ash is guessed weighted by volume × RD, with why', /Coal vol × RD/.test(why('Ash')), why('Ash').slice(0, 120));
  const checks = qa('[data-slot="csv-map-check"]').map((c) => c.textContent ?? '');
  expect('a check says 2 rows have no seam, and nothing stops the read', checks.some((c) => /2 rows/.test(c) && /seam/.test(c)) && !q('[data-slot="csv-map-check"][data-stops]'), checks);
  const nodes = qa('[data-slot="csv-map-node"]').length;
  expect('the tree shows its nodes, the first of each open', nodes > 5, { nodes });
  await picture?.('csv-mapping-1-guess');

  // Comment set to Leave out: shown at once, set by you.
  column('Comment')?.querySelector<HTMLElement>('[data-slot="csv-map-as"][data-as="leave_out"]')?.click();
  const left = await until(() => (as('Comment') === 'leave_out' ? column('Comment') : null), 10_000);
  expect('Leave out on Comment shows it left out, set by you, with Back to the guess', !!left && !!left.querySelector('[data-slot="csv-map-back"]'));
  await picture?.('csv-mapping-2-left-out');

  // Read it in: the table gets its levels and rows.
  q('[data-slot="csv-map-go"]')?.click();
  const input = await until(() => (Number(q('[data-slot="build-input"][data-kind="a CSV"]')?.dataset.rows ?? 0) > 0 ? q('[data-slot="build-input"][data-kind="a CSV"]') : null), 30_000);
  expect('Read it in adds the input, 90 rows, the step closed', Number(input?.dataset.rows) === 90 && !q('[data-slot="csv-map"]'), { rows: input?.dataset.rows });
  const said = (await until(() => q('[data-slot="build-said"]')?.textContent, 5_000)) ?? '';
  expect('it says the new levels', /pit › strip › block › seam/.test(said), said.slice(0, 160));
  await picture?.('csv-mapping-3-read');
  // The fields read in sit under Imported, so the Breakdown shows them.
  const cells = await until(() => (q('[data-slot="table-bar"]') && /Coal vol/.test(document.body.textContent ?? '') ? true : null), 10_000);
  expect('the Breakdown shows the fields read in', !!cells);

  // Its mapping… on the input's right-click opens the kept mapping.
  const li = q('[data-slot="build-input"][data-kind="a CSV"]');
  if (li) {
    const at = li.getBoundingClientRect();
    li.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2, clientX: at.left + 20, clientY: at.top + at.height / 2 }));
  }
  const line = await until(() => q('[data-slot="right-click-line"][data-line="Its mapping…"]'), 5_000);
  expect('the input’s right-click has Its mapping…', !!line);
  line?.click();
  const again = await until(() => (column('Comment') && level('seam') ? q('[data-slot="csv-map"]') : null), 20_000);
  expect('Its mapping… opens the kept mapping, Comment still left out', !!again && as('Comment') === 'leave_out', { comment: as('Comment') });
  await picture?.('csv-mapping-4-its-mapping');
  [...(q('[data-slot="kit-dialog"]')?.querySelectorAll<HTMLElement>('button') ?? [])].find((b) => b.textContent?.trim() === 'Cancel')?.click();
  expect('Cancel closes it', !!(await until(() => !q('[data-slot="csv-map"]'), 5_000)));

  // Import a table (ws3), from Find a command: the same step, into a new table named in it.
  benchCsv.next = path;
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }));
  const find = await until(() => q<HTMLInputElement>('[cmdk-input]'), 5_000);
  if (find) {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(find, 'Import a table');
    find.dispatchEvent(new Event('input', { bubbles: true }));
  }
  (await until(() => q('[cmdk-item][data-tool="import.table"]'), 5_000))?.click();
  const named = await until(() => (column('Comment') && level('seam') ? q<HTMLInputElement>('[data-slot="csv-map-table-name"]') : null), 20_000);
  benchCsv.next = null;
  expect('Import a table opens the same step, its name the file’s', named?.value === 'strip_blocks', { name: named?.value });
  const chain2 = qa('[data-slot="csv-map-level"]').map((l) => `${l.dataset.level}:${l.dataset.nodes}`);
  expect('it guesses the same levels into the new table', chain2.join(',') === 'pit:1,strip:6,block:30,seam:88', chain2);
  if (named) {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(named, 'Imported blocks');
    named.dispatchEvent(new Event('input', { bubbles: true }));
  }
  await picture?.('csv-mapping-5-import');
  (await until(() => (q<HTMLButtonElement>('[data-slot="csv-map-go"]')?.disabled === false ? q('[data-slot="csv-map-go"]') : null), 5_000))?.click();
  const closed = await until(() => !q('[data-slot="csv-map"]'), 20_000);
  const after = await projectSummary();
  const imported = after.objects.find((o) => o.kind === 'table' && o.name === 'Imported blocks');
  expect('Read it in makes the table Imported blocks', !!closed && !!imported);
  await picture?.('csv-mapping-6-imported');

  return { ...results, failures };
}
