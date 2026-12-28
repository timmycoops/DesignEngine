// `--washability <project.zdp>`: a table's washability filled from its seam model's grids as Tim would (0135), on "Washability
// demo.zdp" made by testdata/synthetic/washability_demo.py. The table's Dataflow sheet opened, + Washability pressed: the six
// usual cuts, each grid guessed from its code; a cut taken off and put back; added, one undo; the table run and its
// fractions read. With `--pictures <folder>`, the window at each stage. Prints counts and names only; nothing is saved.
import type { DockviewApi } from 'dockview-react';
import { openProject, type ProjectSummary, tableModel, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { openItem, setTableView } from '../workspace/tablesSide';
import { openSheet } from '../panels/tableLook';
import { showPanel } from '../workspace/Workspace';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
type Show = (summary: ProjectSummary) => Promise<void> | undefined;

async function until<T>(get: () => T | null | undefined | false, ms = 20_000): Promise<T | null> {
  for (let k = 0; k < ms / 100; k++) {
    const got = get();
    if (got) return got;
    await wait(100);
  }
  return null;
}

const q = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector<T>(sel);
const words = (sel: string) => q(sel)?.textContent?.trim() ?? '';
const cuts = () => [...document.querySelectorAll<HTMLElement>('[data-slot="washability-cut"]')].map((row) => [...row.querySelectorAll('select')].map((s) => s.value));

export async function checkWashability(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = async (name: string) => {
    if (!viewport) return;
    await wait(700);
    log(`washability: ${await writePicture(name, await windowPicture(viewport))}`);
  };
  const api = dock();
  if (!api) return { error: 'no dock' };
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    if (!ok) failures.push(what);
    log(`washability: ${what}: ${ok ? 'yes' : 'FAILED'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };
  const type = (value: string) => {
    const box = q<HTMLInputElement>('[data-slot="build-washability-form"] input');
    if (!box) return;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(box, value);
    box.dispatchEvent(new Event('input', { bubbles: true }));
  };

  const summary = await openProject(path);
  await show(summary);
  await wait(800);
  const table = summary.objects.find((o) => o.kind === 'table');
  expect('the project holds a table', !!table);
  if (!table) return { failures };
  showPanel(api, 'case');
  openItem('case', table.id);
  setTableView('table', table.id);
  openSheet(table.id, 'dataflow');

  (await until(() => q('[data-slot="build-add-washability"]:not(:disabled)')))?.click();
  await until(() => cuts().length === 6 && cuts().every((c) => c.every(Boolean)));
  expect('the usual six cuts, a yield and an ash grid guessed for each', cuts().length === 6 && cuts().every(([y, a], i) => y === `y${130 + 10 * i}` && a === `a${130 + 10 * i}`), cuts());
  expect('ready to add', q<HTMLButtonElement>('[data-slot="build-washability-add"]')?.disabled === false, words('[data-slot="build-washability-missing"]'));
  await picture('washability-1-form');
  type('1.30 1.45');
  await until(() => cuts().length === 2);
  expect('a cut with no grid of its own is left to pick, and said', q<HTMLButtonElement>('[data-slot="build-washability-add"]')?.disabled === true && /F1\.45 needs its yield grid/.test(words('[data-slot="build-washability-missing"]')), words('[data-slot="build-washability-missing"]'));
  type('1.30 1.40 1.50 1.60 1.70 1.80');
  await until(() => cuts().length === 6);

  q('[data-slot="build-washability-add"]')?.click();
  const step = await until(() => q('[data-slot="build-step"][data-kind="rows"]'));
  expect('added: its formula is a step of the table, and the form closes', !!step && !q('[data-slot="build-washability-form"]'), step?.textContent?.slice(0, 80));
  const model = await tableModel(table.id);
  expect('the table has the set, its cuts as picked', model.fraction_sets.length === 1 && model.fraction_sets[0].name === 'Wash', model.fraction_sets.map((f) => f.name));
  await picture('washability-2-added');

  const run = [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => /^Runs the table's steps in order/.test(b.title));
  expect('Run is there', !!run);
  run?.click();
  let filled: string[] = [];
  await until(() => {
    void tableModel(table.id).then((m) => (filled = m.fields.map((f) => f.name).filter((n) => n.startsWith('Wash\\'))));
    return filled.length >= 14;
  });
  expect('Run fills a tonnes and an ash a fraction', filled.length === 14, filled);
  await picture('washability-3-run');

  (await until(() => q('[data-slot="build-step"][data-kind="rows"] [data-slot="build-step-open"]')))?.click();
  const editor = await until(() => q('[data-slot="sheet-dataflow-editor"]'));
  expect('Open shows its dataflow in the sheet, with its fractions step', !!(await until(() => /fractions/.test(editor?.textContent ?? ''), 10_000)));
  const rule = q('select[aria-label="Wash\\\\F1.30\\\\ash: adds up"]');
  expect('its ash says it is weighted by tonnes', (rule as HTMLSelectElement | null)?.selectedOptions[0]?.textContent === 'weighted by tonnes', (rule as HTMLSelectElement | null)?.selectedOptions[0]?.textContent);
  editor?.scrollIntoView();
  await picture('washability-4-formula');
  return { filled: filled.length, failures };
}
