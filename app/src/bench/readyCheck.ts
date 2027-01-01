// `--ready <project.zdp>`: Ready for a schedule driven as Tim would (Build a table plan, workstream 5b; decision 0117).
// The project (a copy of the demo pit saved by testdata/synthetic/workflow_demo.py) is opened: the Tables list shows a
// tick beside Base and 50m; Base's Ready for a schedule sheet shows the five lines met and its Scheduled fields. A table typed in by hand,
// two rows named A and no levels: the list goes orange naming what's missing, Build's levels line has Levels… and its
// names line Show them, which opens the Grid on the rows named A; undone. Base's in situ coal tonnes' basis taken off:
// the coal line has Fields…, opening on the coal field; undone. Saved and opened again, still ready. With `--pictures <folder>`, the window at each
// stage. Prints counts and names only.
import type { DockviewApi } from 'dockview-react';
import { openProject, projectSummary, type ProjectSummary, runCommand, saveProject, tableScheduleReady, undo, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { openHome, openItem, setTableView } from '../workspace/tablesSide';
import { closeSheet, openSheet } from '../panels/tableLook';
import { showPanel } from '../workspace/Workspace';
import { tablePart } from './tablePart';
import { lookNow, setLook as setAppLook } from '../viewport/look';
import { windowPicture } from './windowPicture';
import { offLook } from './lookScan';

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

/** On the Tables side first: Design's own copy of the table, out of sight, stays as it was left and comes sooner in the page. */
const q = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector('[data-tool-panel="tables-side"]')?.querySelector<T>(sel) ?? document.querySelector<T>(sel);
const cell = (id: string) => q(`[data-slot="tables-row"][data-id="${id}"] [data-slot="tables-row-schedule"]`);
const line = (name: string) => q(`[data-slot="build-ready"] [data-slot="build-ready-line"][data-line="${name}"]`);
const lines = () => [...document.querySelectorAll<HTMLElement>('[data-slot="build-ready-line"]')];
const fixOf = (name: string) => line(name)?.querySelector<HTMLButtonElement>('[data-slot="build-ready-fix"]') ?? null;
// The table itself with Ready for a schedule beside it (decision 0121, decision 7), where Build's last part was.
const readySheet = (table: string) => {
  setTableView('table', table);
  openSheet(table, 'ready');
};
const sheetOpen = () => q('[data-slot="table-sheet"]')?.dataset.sheet ?? null;

export async function checkReady(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = viewport
    ? async (name: string) => {
        await wait(700);
        log(`ready: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`ready: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };

  log(`ready: opening ${path}`);
  let summary = await openProject(path);
  await show(summary);
  await wait(800);
  const base = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  const other = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves 50m');
  expect('the project holds the Base and 50m tables', !!base && !!other);
  if (!base || !other) return { ...results, failures };
  const coal = 'Insitu\\Coal\\tonnes';

  // The Tables list: a tick beside both.
  showPanel(api, 'case');
  openHome();
  const baseCell = await until(() => cell(base.id), 15_000);
  expect('the Tables list ticks Base and 50m as ready', baseCell?.dataset.tone === 'ok' && cell(other.id)?.dataset.tone === 'ok', { base: baseCell?.textContent, other: cell(other.id)?.textContent });
  // It opens with how many are ready (0149), and each has its coal, waste and strip ratio.
  const opening = q('[data-slot="tables-lead"]')?.dataset.lead ?? '';
  const held = await until(() => [...(q(`[data-slot="tables-row"][data-id="${base.id}"]`)?.querySelectorAll<HTMLElement>('[data-amount]') ?? [])].map((c) => Number(c.dataset.value || Number.NaN)).filter((v, _, all) => all.every(Number.isFinite) && v > 0), 15_000);
  expect('the list opens with how many are ready, and has what each holds', /^\d+ tables, (both|all|two) ready for a schedule/.test(opening) && held?.length === 3 && Math.abs(held[1] / held[0] - held[2]) < 0.005, { opening, held });
  await picture?.('ready-1-tables-list');

  // Base's Ready for a schedule, from its header: its five lines met (levels, nodes, positions, quantities,
  // qualities), its Scheduled fields counted.
  openItem('case', base.id);
  readySheet(base.id);
  const head = await until(() => q('[data-slot="build-ready-head"]'), 20_000);
  q('[data-slot="build-ready"]')?.scrollIntoView();
  const met = lines().map((l) => `${l.dataset.line}:${l.dataset.ok}`);
  expect('Ready for a schedule: five lines met, no buttons', head?.dataset.ready === 'true' && met.length === 5 && met.every((m) => m.endsWith(':true')) && /It can dig .*Coal by tonnes \(in situ\) or volume/.test(head?.textContent ?? '') && /Waste by tonnes \(in situ\) or volume/.test(head?.textContent ?? '') && !q('[data-slot="build-ready-fix"]'), { head: head?.textContent, met });
  const scheduled = q('[data-slot="build-ready-scheduled"]')?.textContent ?? '';
  expect('its Scheduled fields are counted by material under the lines', /^Scheduled: \d+ fields of Coal, \d+ of Waste\.$/.test(scheduled), scheduled);
  await picture?.('ready-2-build');
  await checkLook(base.id, expect, picture);

  // A table typed in by hand, two of its rows named A and no levels: the list orange, Levels… and Show them on Build.
  const made = await runCommand('table.new', { name: 'Typed in' });
  const typed = made.record.outputs.find((o) => o.change === 'created')?.id ?? '';
  await show(made.summary);
  await checkEmpty(typed, expect, picture);
  const rows = [
    { name: 'A', strip: 'S1', block: 'B1', coal_t: 100 },
    { name: 'A', strip: 'S1', block: 'B2', coal_t: 120 },
    { name: 'B', strip: 'S2', block: 'B1', coal_t: 90 },
  ];
  await show((await runCommand('table.add_rows', { table: typed, rows })).summary);
  openHome();
  const orange = await until(() => (cell(typed)?.dataset.tone === 'warning' ? cell(typed) : null), 15_000);
  expect('the Tables list goes orange beside it, naming what is missing', !!orange && /missing: .*levels.*names/.test(orange.textContent ?? ''), orange?.textContent);
  await picture?.('ready-3-tables-list-missing');

  openItem('case', typed);
  readySheet(typed);
  const levelsFix = await until(() => fixOf('levels'), 15_000);
  const nodesFix = fixOf('nodes');
  const needs = q('[data-slot="build-ready-head"]')?.dataset.lead ?? '';
  const narrow = [...(q('[data-slot="build-ready-lines"]')?.children ?? [])].map((l) => l as HTMLElement).filter((l) => [...l.children].some((c) => c.getBoundingClientRect().right > l.getBoundingClientRect().right + 1) || l.getBoundingClientRect().width < 0.8 * (q('[data-slot="build-ready"]')?.getBoundingClientRect().width ?? 0)).length;
  expect('it opens with how many things it needs, each the width of the sheet', /^This table can't be scheduled yet\. It needs (two|three) things\./.test(needs) && narrow === 0, { needs, narrow });
  expect('its levels line has Levels… and its names line Show them', levelsFix?.textContent === 'Levels…' && nodesFix?.textContent === 'Show them', {
    head: q('[data-slot="build-ready-head"]')?.textContent,
    met: lines().map((l) => `${l.dataset.line}:${l.dataset.ok}`),
  });
  q('[data-slot="build-ready"]')?.scrollIntoView();
  await picture?.('ready-4-missing');
  levelsFix?.click();
  const levelsSheet = await until(() => q('[data-slot="table-sheet"] [data-slot="levels-list"]'), 10_000);
  expect('Levels… opens the Levels sheet in its place, beside the table', !!levelsSheet && sheetOpen() === 'levels');
  readySheet(typed);
  (await until(() => fixOf('nodes'), 15_000))?.click();
  const filter = await until(() => {
    const v = q<HTMLInputElement>('input[aria-label="Filter the leaves"]')?.value ?? '';
    return v.trim() ? v : null;
  }, 15_000);
  expect('Show them opens the Grid filtered to the rows named A', !!filter && /name/i.test(filter) && /\bA\b/.test(filter), filter);
  await picture?.('ready-5-grid');
  await show(await undo());
  await show(await undo());
  expect('both undone, the typed table is gone', !(await projectSummary()).objects.some((o) => o.id === typed));

  openItem('case', base.id);
  // Its in situ coal tonnes' basis taken off: Fields… on the coal field.
  readySheet(base.id);
  await show((await runCommand('table.fields', { table: base.id, fields: [{ name: coal, no_basis: true }] })).summary);
  const coalFix = await until(() => fixOf('quantities'), 15_000);
  expect('without a basis on its coal tonnes, the quantities line has Fields…', coalFix?.textContent === 'Fields…', { said: line('quantities')?.textContent });
  // Its lines are read again as the table changes: the button is taken once they have settled.
  await wait(800);
  fixOf('quantities')?.click();
  const fieldRow = await until(() => q(`[data-slot="table-sheet"] [data-slot="fields-list"] [data-field="${CSS.escape(coal)}"]`), 10_000);
  expect('Fields… opens the Fields sheet on the coal tonnes field', !!fieldRow && sheetOpen() === 'fields', { shown: document.querySelectorAll('[data-slot="fields-list"] [data-field]').length });
  await picture?.('ready-6-fields');
  closeSheet(base.id);
  await show(await undo());
  const coalBack = await tableScheduleReady(base.id);
  expect('undone, it is ready again', coalBack.ready, coalBack.said);

  // Saved and opened again: still ready, saying the same.
  const before = await tableScheduleReady(base.id);
  const saved = await saveProject(path);
  summary = await openProject(path);
  await show(summary);
  await wait(800);
  const again = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  const after = again ? await tableScheduleReady(again.id) : null;
  expect('saved and opened again, it says the same', !!saved && !!after && after.ready && after.said === before.said, after?.said);
  if (again) {
    showPanel(api, 'case');
    openItem('case', again.id);
    readySheet(again.id);
    await until(() => q('[data-slot="build-ready-head"]'), 15_000);
    q('[data-slot="build-ready"]')?.scrollIntoView();
    await picture?.('ready-7-reopened');
  }
  return { ...results, failures };
}

/**
 * The demo table looks as the prototype does (Tim, 8 December): the tree opens on Pit with no All above it, the
 * breakdown's corner names Pit, its tools one row in the frame, the Inputs sheet narrow on the right.
 */
async function checkLook(table: string, expect: (what: string, ok: boolean, detail?: unknown) => void, picture: ((name: string) => Promise<void>) | null) {
  const panel = `[data-tool-panel="reserves-table"][data-table="${table}"]`;
  closeSheet(table);
  const first = await until(() => q(`${panel} [role="tree"] [data-slot="reserves-node"]`), 15_000);
  const corner = (await until(() => q(`${panel} [data-slot="breakdown-corner"]`)?.textContent, 15_000)) ?? '';
  const firstLabel = first?.querySelector('[data-slot="reserves-node-label"]')?.textContent?.trim();
  const coal = first?.querySelector('[data-slot="reserves-node-coal"]')?.textContent ?? '';
  expect('each node shows its ROM coal beside it, in kilotonnes', /^[\d,]+ kt$/.test(coal) && /ROM coal, kt/.test(q(`${panel} [data-slot="tree-head"]`)?.textContent ?? ''), coal);
  expect('the tree opens on Pit, no All above it, and the breakdown on Pit', firstLabel === 'Pit' && first?.getAttribute('aria-selected') === 'true' && corner === 'Pit', { first: firstLabel, corner });
  // The one frame (0144): two bars of 40 px, Run in the first, and the row's groups on it or in More, nothing cut off.
  const frame = await until(() => q('[data-slot="ribbon"]'), 5_000);
  const tall = Math.round(frame?.getBoundingClientRect().height ?? 0);
  expect('the frame is two bars, 81 px with its rule, with Run in it', tall === 81 && !!frame?.querySelector('[data-slot="table-run"]'), tall);
  tablePart(table, '[data-ribbon-tab="setup"]')?.click();
  const has = (await until(() => tablePart(table, '[data-slot="has-levels"]')?.textContent, 15_000)) ?? '';
  expect('Set up names its levels top down', /^\d+ levels: pit › strip/.test(has), has);
  // Each group's row at this window and a laptop's 1,280 px: nothing cut off, what doesn't fit in More, More opening on it.
  for (const wide of [0, 1280]) {
    if (frame) frame.style.width = wide ? `${wide}px` : '';
    for (const tab of ['home', 'setup', 'analyse', 'share']) {
      tablePart(table, `[data-ribbon-tab="${tab}"]`)?.click();
      await wait(300);
      if (!wide) {
        const off = offLook();
        expect(`${tab} is in the four text sizes, its dates as 31 May 2027`, off.sizes.length + off.dates.length === 0, off);
      }
      const row = tablePart(table, '[data-slot="folding-row"]');
      const edge = row?.getBoundingClientRect().right ?? 0;
      const groups = [...(row?.querySelectorAll<HTMLElement>('[data-group]') ?? [])];
      const cut = groups.filter((g) => g.dataset.over === undefined && g.getBoundingClientRect().right > edge + 1).length;
      const folded = groups.filter((g) => g.dataset.over !== undefined).length;
      const more = tablePart(table, '[data-slot="frame-more"]');
      let shown = 0;
      let covered = 0;
      if (more) {
        more.click();
        await wait(150);
        const inMore = groups.filter((g) => g.dataset.over !== undefined && g.getClientRects().length > 0);
        shown = inMore.length;
        // Every control in More in its own group's room, none under the next group.
        covered = inMore.filter((g, k) => {
          const end = inMore[k + 1]?.getBoundingClientRect().top ?? g.getBoundingClientRect().bottom;
          return [...g.querySelectorAll<HTMLElement>('button, input, select, label')].some((e) => e.getClientRects().length > 0 && e.getBoundingClientRect().bottom > end + 1);
        }).length;
        if (tab === 'home') await picture?.(`look-more-${wide || innerWidth}`);
        more.click();
        await wait(100);
      }
      expect(`${tab}'s row at ${wide || innerWidth} px: nothing cut off, what doesn't fit in More`, groups.length > 0 && cut === 0 && shown === folded && covered === 0 && !!more === folded > 0, { groups: groups.length, folded, covered });
    }
    if (frame) frame.style.width = '';
  }
  tablePart(table, '[data-ribbon-tab="home"]')?.click();
  await wait(200);
  // The Breakdown opens with what the node picked holds (0149), its coal the tree's own, and follows a strip picked.
  const opens = () => tablePart(table, '[data-slot="breakdown-lead"]')?.dataset.lead ?? '';
  const pit = (await until(() => (opens().startsWith('This pit holds') ? opens() : null), 5_000)) ?? '';
  const inTree = Number(coal.replace(/[^\d.]/g, ''));
  const inWords = Number(pit.match(/holds ([\d.,]+) Mt of ROM coal/)?.[1] ?? NaN) * 1000;
  expect("the breakdown opens with the pit's coal, waste and strip ratio", Math.abs(inWords - inTree) <= 5.5 && /of waste, a strip ratio of \d+\.\d\d\. Strip \S+ holds the most coal, [\d,.]+ k?t\.$/.test(pit), { pit, inTree });
  await picture?.('look-home');
  tablePart(table, '[data-slot="summary-child"]')?.click();
  expect('a strip picked, the sentence is its own', !!(await until(() => (/^Strip \S+ holds [\d.,]+ [kM]?t of ROM coal/.test(opens()) ? true : null), 5_000)), opens());
  await picture?.('look-home-strip');
  q(`${panel} [role="tree"] [data-slot="reserves-node"]`)?.click();
  await until(() => (opens().startsWith('This pit holds') ? true : null), 5_000);
  if (picture) {
    const look = lookNow();
    setAppLook(look === 'dark' ? 'light' : 'dark');
    await picture('look-home-other');
    setAppLook(look);
  }
  // Each set-up sheet laid out for its own width, as the prototype has them: a list read down, nothing scrolled sideways.
  for (const sheet of ['levels', 'fields', 'parameters', 'dataflow'] as const) {
    openSheet(table, sheet);
    const box = await until(() => q(`[data-slot="table-sheet"][data-table="${table}"][data-sheet="${sheet}"]`), 10_000);
    await wait(1200);
    // A parameter's own columns go across (0157), so its grid alone may scroll, its ranges kept in sight.
    const ofGrid = box?.querySelector('[data-slot="parameters-grid"]') ?? null;
    const wide = box ? [...box.querySelectorAll<HTMLElement>('*')].filter((e) => !(ofGrid && e.contains(ofGrid)) && e.clientWidth > 0 && e.scrollWidth > e.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(e).overflowX)).length : -1;
    expect(`the ${sheet} sheet fits its width, nothing scrolled sideways`, wide === 0, wide);
    if (ofGrid) {
      let scroller = ofGrid.parentElement;
      while (scroller && scroller.scrollWidth <= scroller.clientWidth + 1) scroller = scroller.parentElement;
      if (scroller) scroller.scrollLeft = scroller.scrollWidth;
      await wait(200);
      const at = ofGrid.querySelector('[data-slot="parameter-range-cell"]')?.getBoundingClientRect();
      const edge = scroller?.getBoundingClientRect();
      expect("a wide parameter scrolled right across keeps each row's range in sight", !!scroller && scroller.scrollLeft > 0 && !!at && !!edge && at.left >= edge.left - 1 && at.right <= edge.right + 1, { left: at?.left, edge: edge?.left });
      await picture?.('look-parameters-across');
    }
    await picture?.(`look-${sheet}`);
  }
  closeSheet(table);
  // Base left on Analyse, to see the next table open on Home.
  tablePart(table, '[data-ribbon-tab="analyse"]')?.click();
  await wait(200);
}

/**
 * A table just made, nothing in it yet (Tim, 7 December 2026): it says it's empty with + From solids, + By hand and Use a
 * template… in place of a breakdown of nothing; Run is in the frame; Fields opens right beside it,
 * not at the window's far edge, and says there are no fields yet.
 */
async function checkEmpty(table: string, expect: (what: string, ok: boolean, detail?: unknown) => void, picture: ((name: string) => Promise<void>) | null) {
  const panel = `[data-tool-panel="reserves-table"][data-table="${table}"]`;
  openItem('case', table);
  setTableView('table', table);
  const empty = await until(() => q(`${panel} [data-slot="table-empty"]`), 15_000);
  const buttons = ['empty-add-solids', 'empty-add-hand', 'empty-template'].filter((s) => q(`${panel} [data-slot="${s}"]`));
  expect('an empty table says so, with From solids, By hand and Use a template…', !!empty && buttons.length === 3 && !q(`${panel} [data-slot="reserves-breakdown"]`), { buttons });
  expect('Run is in the frame, once, and is the table in front’s', document.querySelectorAll('[data-slot="ribbon"] [data-slot="table-run"]').length === 1 && !!tablePart(table, '[data-slot="table-run"]'));
  expect('a table opens on its Home tab, whatever tab the last one was on', tablePart(table, '[data-slot="table-ribbon"]')?.dataset.tab === 'home', tablePart(table, '[data-slot="table-ribbon"]')?.dataset.tab);
  expect('a new table opens with no sheet beside it', !q(`[data-slot="table-sheet"][data-table="${table}"]`));
  tablePart(table, '[data-ribbon-tab="setup"]')?.click();
  // The row is drawn afresh a moment after its group opens: the button is taken once it has settled.
  await wait(400);
  (await until(() => tablePart(table, '[data-slot="open-fields"]'), 5_000))?.click();
  const none = await until(() => q('[data-slot="table-sheet"][data-sheet="fields"] [data-slot="fields-none"]'), 15_000);
  expect('Fields on it says there are no fields yet', /^No fields yet/.test(none?.textContent ?? ''), none?.textContent);
  // As the prototype has it (Tim, 8 December): the sheet against the right edge, the table filling the rest up to it.
  const sheetBox = q(`[data-slot="table-sheet"][data-table="${table}"]`);
  const main = sheetBox?.parentElement?.querySelector<HTMLElement>(':scope > [data-slot="table-main"]')?.getBoundingClientRect();
  const sheet = sheetBox?.getBoundingClientRect();
  const edge = sheetBox?.parentElement?.getBoundingClientRect();
  expect('the sheet sits against the right edge, the table filling the rest up to it', !!main && !!sheet && !!edge && Math.abs(sheet.left - main.right) < 2 && Math.abs(sheet.right - edge.right) < 2, {
    table_right: Math.round(main?.right ?? 0),
    sheet_left: Math.round(sheet?.left ?? 0),
    sheet_right: Math.round(sheet?.right ?? 0),
    edge: Math.round(edge?.right ?? 0),
  });
  await picture?.('ready-0-empty-table');
  closeSheet(table);
  await wait(300);
}
