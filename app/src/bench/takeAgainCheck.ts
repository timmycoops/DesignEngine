// `--take-in-again <project.zdp>`: Take its blocks in and Take in again driven as Tim would (Take in plan, workstream 4b;
// decision 0114). The project (the demo pit saved by testdata/synthetic/workflow_demo.py) is opened and Base, which still
// follows a design layer, opened on the Tables side: Take in again says to take its blocks in first, and its button does;
// then all the same. The design is cut again (a block deleted, one moved 1 m) and one of the table's own moved 1 m: the
// form lists one gone, one changed in the design and one in the table, the table's own edit not ticked; Take them in, and
// only the table's edit is left. One of the table's solids says its table and node in Properties, and Open in the table
// opens Base's grid. With `--pictures <folder>`, the window at each stage. Prints counts and names only.
import type { DockviewApi } from 'dockview-react';
import { openProject, type ProjectSummary, projectSummary, runCommand, takeInChanges, writePicture } from '../bridge';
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

export async function checkTakeInAgain(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, pick: (ids: string[]) => void, viewport: Viewport | null = null) {
  const picture = viewport
    ? async (name: string) => {
        await wait(600);
        log(`take-in-again: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`take-in-again: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };

  log(`take-in-again: opening ${path}`);
  const summary = await openProject(path);
  await show(summary);
  await wait(800);
  const base = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  expect('the project holds the Base table', !!base);
  if (!base) return { ...results, failures };

  // Base on the Tables side, Take in again from its bar: it follows a design layer, so it takes its blocks in first.
  showPanel(api, 'case');
  openItem('case', base.id);
  setTableView('grid');
  const bar = () => q(`[data-slot="table-bar"][data-table="${base.id}"]`);
  const form = () => bar()?.querySelector<HTMLElement>('[data-slot="take-again-form"]') ?? null;
  const said = () => bar()?.querySelector('[data-slot="table-said"]')?.textContent ?? '';
  const openForm = async () => {
    if (form()) {
      bar()?.querySelector<HTMLElement>('[data-ribbon-tab="setup"]')?.click();
      await wait(150);
      bar()?.querySelector<HTMLElement>('[data-slot="table-again"]')?.click();
    }
    await until(() => !form(), 5_000);
    // Take in again is on the ribbon's Set up tab (decision 0121, decision 3).
    (await until(() => bar()?.querySelector<HTMLElement>('[data-ribbon-tab="setup"]'), 20_000))?.click();
    (await until(() => bar()?.querySelector<HTMLElement>('[data-slot="table-again"]'), 20_000))?.click();
  };
  await openForm();
  const refused = await until(() => (form()?.dataset.state === 'refused' ? form() : null), 20_000);
  const take = refused?.querySelector<HTMLElement>('[data-slot="take-blocks-in-take"]');
  expect('Take in again on a table following a design layer says to take its blocks in, with the button', !!take, refused?.querySelector('[data-slot="take-again-error"]')?.textContent?.slice(0, 100));
  await picture?.('take-again-1-follows');
  take?.click();
  const copied = await until(() => (/copied onto/.test(said()) ? said() : null), 60_000);
  const blocks = Number((copied ?? '').match(/(\d[\d,]*) blocks? copied/)?.[1]?.replace(/,/g, '') ?? 0);
  expect('Take its blocks in copies its blocks onto its own layer', blocks > 0, { blocks });

  // Taken in: all the same.
  await openForm();
  const same = await until(() => (form()?.dataset.same && form()?.dataset.state !== 'refused' ? form() : null), 30_000);
  expect('taken in, every block is the same as the design', Number(same?.dataset.same) === blocks && same?.dataset.differ === '0', { same: same?.dataset.same, differ: same?.dataset.differ });
  await picture?.('take-again-2-same');

  // The design cut again and the table edited: through the engine, as another tool would.
  const { changes } = await takeInChanges(base.id);
  let now = await projectSummary();
  const designLayer = now.layers.find((l) => l.name === changes.layers[0]);
  const ownLayer = now.layers.find((l) => l.name === 'Reserves Base solids');
  const design = now.objects.filter((o) => o.kind === 'solid' && o.layer === designLayer?.id);
  const own = now.objects.filter((o) => o.kind === 'solid' && o.layer === ownLayer?.id);
  expect('the design and the table each have the blocks', design.length > 2 && own.length === blocks, { design: design.length, own: own.length });
  const [gone, moved] = design;
  const edited = own.find((o) => o.name !== gone?.name && o.name !== moved?.name);
  if (!gone || !moved || !edited) return { ...results, failures };
  const move = (id: string) => runCommand('object.transform', { objects: [id], transform: { kind: 'move', by: [1, 0, 0] } });
  await runCommand('object.delete', { object: gone.id });
  await move(moved.id);
  now = (await move(edited.id)).summary;
  await show(now);
  const groups = await until(() => {
    const f = form();
    return f?.dataset.gone === '1' && f.dataset.design === '1' && f.getAttribute('data-table_changed') === '1' ? f : null;
  }, 30_000);
  const group = (g: string) => groups?.querySelector<HTMLElement>(`[data-slot="take-again-group"][data-group="${g}"]`);
  expect('the form lists one gone, one changed in the design, one changed in the table, by name', !!groups && !!group('gone')?.querySelector(`[data-name="${CSS.escape(gone.name)}"]`) && !!group('table_changed')?.querySelector(`[data-name="${CSS.escape(edited.name)}"]`), {
    gone: groups?.dataset.gone,
    design: groups?.dataset.design,
    table: groups?.getAttribute('data-table_changed'),
    added: groups?.dataset.added,
  });
  expect("the table's own edit is kept unless ticked; gone and changed in the design are ticked", group('table_changed')?.dataset.ticked === '0' && group('gone')?.dataset.ticked === '1' && group('design')?.dataset.ticked === '1');
  await picture?.('take-again-3-groups');

  // Take them in: one replaced, one taken off, the coal interrogated; then only the table's edit left.
  groups?.querySelector<HTMLElement>('[data-slot="take-again-take"]')?.click();
  const taken = await until(() => (/replaced by the design's/.test(said()) ? said() : null), 60_000);
  expect('Take them in replaces one and takes one off', /0 blocks taken in, 1 replaced by the design's, 1 taken off/.test(taken ?? ''), (taken ?? '').replace(/^[^:]*: /, '').slice(0, 140));
  await openForm();
  const after = await until(() => (form()?.dataset.same && form()?.dataset.state !== 'refused' ? form() : null), 30_000);
  expect("taken in, only the table's own edit differs", after?.dataset.differ === '1' && after?.getAttribute('data-table_changed') === '1', { differ: after?.dataset.differ });
  await picture?.('take-again-4-taken');

  // One of the table's solids says its table and node in Properties; Open in the table opens Base's grid.
  pick([edited.id]);
  showPanel(api, 'properties');
  const line = await until(() => q(`[data-slot="solid-table"][data-table="${base.id}"]`), 20_000);
  expect("a table's own solid says its table and node in Properties", !!line && (line.dataset.node ?? '').length > 0, { node: line?.dataset.node?.split(' › ').length });
  await picture?.('take-again-5-properties');
  line?.querySelector<HTMLElement>('[data-slot="solid-table-open"]')?.click();
  const opened = await until(() => (bar()?.dataset.view === 'grid' ? bar() : null), 20_000);
  expect('Open in the table opens its grid on the Tables side', !!opened);
  return { ...results, failures };
}
