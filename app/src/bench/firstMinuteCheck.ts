// `--first-minute <project.zdp>`: the app's first minute driven as Tim would (decision 0147). The app starts with two
// projects remembered, one of them gone: the start page lists both, says which isn't there, and Enter's row opens the
// other. Then a site calendar and downtime made with a scenario: each opens on Tables as its rows alone, no reserves
// table's button on its bar; a cell typed and a row added are kept, one undo each; every table tool a click away and
// back; and the menu's Open recent and New. With `--pictures <folder>`, stills. Counts and words only.
import type { DockviewApi } from 'dockview-react';
import { plainTable, projectSummary, type ProjectSummary, runCommand, undo, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { recents, rememberProject } from '../workspace/recents';
import { openHome, openItem } from '../workspace/tablesSide';
import { showPanel } from '../workspace/Workspace';
import { setValue } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const GONE = 'C:\\Projects\\Old pit\\Old pit.zdp';
const SEEDED = 'zd.first-minute.seeded';
/** What only a reserves table has on its bar. */
const RESERVES_ONLY = /Dataflow|solids|Levels|Balance|Breakdown|Run\b/i;

export async function checkFirstMinute(viewport: Viewport, path: string, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  // The start page reads the list as it's made, so the app starts again with the two on it.
  if (!sessionStorage.getItem(SEEDED)) {
    sessionStorage.setItem(SEEDED, 'yes');
    rememberProject(GONE, Date.now() - 40 * 86_400_000);
    rememberProject(path, Date.now() - 86_400_000);
    location.reload();
    await new Promise(() => undefined);
  }
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`first minute: ${good ? 'ok' : 'FAILED'}: ${what}`);
  };
  const until = async (test: () => boolean, ms = 8_000) => {
    const t0 = performance.now();
    while (!test() && performance.now() - t0 < ms) await wait(10);
    return test();
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(500);
    await writePicture(name, await windowPicture(viewport));
  };
  const api = dock();
  if (!api) return { error: 'no dock' };

  // The start page.
  const rows = () => all('[data-slot="start-recent-row"]');
  await until(() => rows().some((r) => r.dataset.gone === 'yes'));
  expect('the start page lists both projects, the last one first', rows().map((r) => r.dataset.path).join('|') === `${path}|${GONE}`, rows().map((r) => r.dataset.path));
  expect("the one that's gone says so and can't be opened", rows()[1]?.dataset.gone === 'yes' && !!rows()[1]?.querySelector('button:disabled') && (rows()[1]?.textContent ?? '').includes('Not found'), rows()[1]?.textContent);
  expect('the last one says when, and how big', /Yesterday \d\d:\d\d/.test(rows()[0]?.textContent ?? '') && /\d (KB|MB|GB)/.test(rows()[0]?.textContent ?? ''), rows()[0]?.textContent);
  expect('Enter opens the last one: its row has the keys', document.activeElement === rows()[0]?.querySelector('button'));
  const behind = q('[data-slot="ribbon"]');
  expect("the app behind it takes no keys or clicks", !!behind?.closest('[inert]'));
  await picture('first-1-start');
  rows()[1]?.querySelector<HTMLButtonElement>('button:not(:disabled)')?.click();
  expect('the one gone is taken off the list, the other kept', (await until(() => rows().length === 1)) && recents().length === 1);
  const t0 = performance.now();
  rows()[0]?.querySelector<HTMLButtonElement>('button')?.click();
  const opened = await until(() => !q('[data-slot="start-page"]') && q('[data-slot="project-name"]')?.title === path, 60_000);
  results.open_ms = Math.round(performance.now() - t0);
  expect('a click opens it and the start page is gone', opened, q('[data-slot="start-problem"]')?.textContent);
  expect('opened now, it says today', Date.now() - (recents()[0]?.opened ?? 0) < 60_000);

  // An older project says what opening changed: read, and closed.
  const notice = () => all<HTMLButtonElement>('[role="dialog"] button').find((b) => b.textContent?.trim() === 'OK');
  if (await until(() => !!notice(), 3_000)) notice()?.click();
  await until(() => !q('[role="dialog"]'));

  // A scenario's site calendar and downtime, on the Tables side.
  const dug = (await projectSummary()).objects.find((o) => o.kind === 'table')?.id;
  const made = (await runCommand('schedule.new', { name: 'First', ...(dug ? { table: dug } : {}), start: '2027-01-01' })).record.outputs;
  const id = (words: string) => made.find((o) => o.name.toLowerCase().includes(words))?.id ?? '';
  await show(await projectSummary());
  showPanel(api, 'tables');
  openHome();
  await until(() => !!q(`[data-slot="tables-row"][data-id="${id('downtime')}"]`));
  const cell = (words: string) => q(`[data-slot="tables-row"][data-id="${id(words)}"] [data-slot="tables-row-schedule"]`)?.textContent?.trim();
  expect('the list calls them Calendars and Downtime, not tables a schedule can’t dig', cell('calendar') === 'Calendars' && cell('downtime') === 'Downtime', [cell('calendar'), cell('downtime')]);
  await picture('first-2-tables');
  const page = () => q('[data-tool-panel="plain-table"]');
  const bar = () => all('[data-slot="table-ribbon"] button').map((b) => b.textContent?.trim() ?? '').filter(Boolean);
  const count = () => Number(page()?.dataset.rows);

  openItem('case', id('downtime'));
  expect('downtime opens as its rows alone', await until(() => page()?.dataset.part === 'downtime'));
  await until(() => bar().length > 2);
  expect("no reserves table's button on its bar", bar().length > 0 && !bar().some((b) => RESERVES_ONLY.test(b.replace('All table tools', ''))), bar());
  const before = count();
  q<HTMLButtonElement>('[data-slot="downtime-new"]')?.click();
  expect('New downtime adds a row', await until(() => count() === before + 1), count());
  const box = () => q<HTMLInputElement>(`input[aria-label="reason of row ${before + 1}"]`);
  await until(() => !!box());
  // The run that added the row is still being put on show for a moment on a cold start: typed once it has settled.
  await wait(400);
  box()?.focus();
  if (box()) setValue(box()!, 'Easter', 'input');
  await wait(50);
  // A page started again has no keyboard focus, and its blur is silent though the cell is the active one: told it's left
  // only when it wasn't, so the cell is written once.
  const cellBox = box();
  let left = false;
  cellBox?.addEventListener('focusout', () => (left = true), { once: true });
  cellBox?.blur();
  results.window_focused = document.hasFocus();
  results.blur_heard = left;
  if (!left) cellBox?.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  const kept = async () => (await plainTable(id('downtime')))?.table.rows[before]?.includes('Easter') ?? false;
  for (let k = 0; k < 200 && !(await kept()); k++) await wait(20);
  expect('a cell typed is kept', await kept());
  await picture('first-3-downtime');
  await show(await undo());
  await show(await undo());
  expect('two undos take both back', await until(() => count() === before), count());

  openItem('case', id('calendar'));
  expect('the calendar opens as its rows, a bar a month over them', await until(() => page()?.dataset.part === 'calendars' && !!q('[data-tool-panel="plain-table"] [data-slot="calendar-strips"]')));
  expect('its buttons are for rows, and the scenario that reads it is named', (await until(() => !!q('[data-slot="calendars-fill"]'))) && !bar().some((b) => RESERVES_ONLY.test(b)) && (q('[data-slot="plain-readers"]')?.textContent ?? '').includes('Read by First'), [bar(), q('[data-slot="plain-readers"]')?.textContent]);
  await picture('first-4-calendar');
  q<HTMLButtonElement>('[data-slot="plain-full"]')?.click();
  expect('every table tool is a click away', await until(() => !!q('[data-slot="plain-back"]') && !page()));
  q<HTMLButtonElement>('[data-slot="plain-back"]')?.click();
  expect('and its rows a click back', await until(() => !!page() && !q('[data-slot="plain-back"]')));
  q<HTMLButtonElement>('[data-slot="plain-schedule"]')?.click();
  expect('On Schedule opens the same calendar there', await until(() => q('[data-slot="ribbon"]')?.dataset.side === 'schedule' && !!q('[data-tool-panel="schedule"] [data-slot="calendars-body"], [data-slot="calendars-used-by"]')));
  // The project menu's recent list, the open one left out of it.
  rememberProject('C:\\Projects\\Second pit.zdp');
  const pressMenu = (el: Element | null | undefined, type: string) => el?.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, button: 0, pointerType: 'mouse' }));
  pressMenu(q('[data-slot="project-menu"]'), 'pointerdown');
  await until(() => !!q('[data-row-menu="Open recent"]'));
  q('[data-row-menu="Open recent"]')?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
  await until(() => !!q('[data-slot="recent-project"]'));
  expect('Open recent lists the others, not the one open', all('[data-slot="recent-project"]').map((r) => r.dataset.path).join() === 'C:\\Projects\\Second pit.zdp', all('[data-slot="recent-project"]').map((r) => r.dataset.path));
  await picture('first-5-open-recent');
  for (let k = 0; k < 2; k++) document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  if (dug) {
    showPanel(api, 'tables');
    openItem('case', dug);
    expect('a reserves table opens with its own tools, as before', await until(() => bar().some((b) => /Breakdown/.test(b)) && !page()), bar());
  }
  results.failures = failed;
  return results;
}
