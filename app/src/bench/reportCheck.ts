// `--reports <folder>`: the Report sheet driven as Tim would (decision 0138, RP4), on the Cases check's kind of made-up mine saved
// in that folder. Before a run; run from the sheet; the first report's page and workbook held to the engine's; a section ticked,
// moved and left out; its periods and year; a report made new, copied, renamed and removed; all of it undone; a page and a
// workbook made, listed and never written over; and the run out of date, then run again. With `--pictures <folder>`, stills. It
// opens nothing. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import { newProject, projectSummary, type ProjectSummary, runCommand, saveProject, scheduleReportFiles, scheduleReportList, scheduleReportPage, scheduleReportSheets, scheduleSetup, undo, undoMark, writePicture } from '../bridge';
import { cellName, listed } from '../panels/reportRows';
import { reportLook, setReportLook } from '../workspace/reportSheet';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { keepStage } from '../workspace/stage';
import { showPanel } from '../workspace/Workspace';
import type { Viewport } from '../viewport/Viewport';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const COAL = 'Scheduled\\Coal\\tonnes';
const WASTE = 'Scheduled\\Prestrip\\volume';
const reserves = () => {
  const lines = [`Pit,Strip,Block,Seam,${WASTE} (m3),${COAL} (t)`];
  for (const pit of ['North', 'South'])
    for (let s = 1; s <= 6; s++)
      for (let b = 1; b <= 8; b++) {
        const about = (k: number) => 0.9 + (0.2 * ((s * 7 + b * k + pit.length) % 11)) / 10;
        lines.push([pit, `${pit[0]}${s}`, `B${b}`, 'U', Math.round(415_000 * (1 + 0.05 * (s - 1)) * about(3)), Math.round(88_000 * about(8))].join());
      }
  return `${lines.join('\n')}\n`;
};

export async function checkReports(viewport: Viewport, folder: string, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`reports: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
  };
  const until = async (test: () => boolean, ms = 6_000) => {
    const t0 = performance.now();
    while (!test() && performance.now() - t0 < ms) await wait(10);
    return test();
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(400);
    await writePicture(name, await windowPicture(viewport));
  };
  const press = async (selector: string) => {
    const there = await until(() => !!q(`${selector}:not(:disabled)`));
    q(selector)?.click();
    return there;
  };
  const sheet = () => q('[data-slot="report-sheet"]')?.dataset ?? ({} as DOMStringMap);
  const inIt = () => (q('[data-slot="report-sections"]')?.dataset.in ?? '').split(',').filter(Boolean);
  const names = () => all('[data-slot="report-row"]').map((r) => r.dataset.name);
  const frame = () => q<HTMLIFrameElement>('[data-slot="report-page"]');
  const section = (name: string) => `[data-slot="report-section"][data-section="${name}"]`;
  const still = () => until(() => sheet().waiting === 'no' && sheet().making === 'no', 20_000);
  /** An edit made on the sheet: done once the engine's reports are as `test` wants, and the preview is of them. */
  const edited = async (test: (now: Awaited<ReturnType<typeof scheduleReportList>>) => boolean) => {
    let good = false;
    for (let k = 0; k < 200 && !good; k++) {
      good = test(await scheduleReportList(id));
      if (!good) await wait(25);
    }
    await wait(120);
    await still();
    return good;
  };
  const select = (slot: string, value: string) => {
    const el = q<HTMLSelectElement>(`[data-slot="${slot}"]`);
    if (!el) return;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(el, value);
    el.dispatchEvent(new Event('change', { bubbles: true }));
  };
  // The time it says it was made is the only thing two askings differ by.
  const plain = (html: string) => html.replace(/\d{1,2}:\d{2}/g, '');
  let id = '';

  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const dug = await table('Reserves', reserves());
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Pit' }, { name: 'Strip' }, { name: 'Block' }, { name: 'Seam' }] });
  const parts = {
    processes: await table('Processes', `process,field,order,digs,truck load\nPrestrip,${WASTE},1,yes,waste\nCoal,${COAL},2,yes,coal\n`),
    rates: await table('Rates', 'unit,process,where,rate\nEX1,Prestrip,pit: North,1900\nEX2,Prestrip,pit: South,1900\nEX3,Prestrip,pit: South,1700\nLD1,Coal,pit: North,1300\nLD2,Coal,pit: South,1300\n'),
    equipment: await table('Equipment', `unit,class,calendar\n${['EX1', 'EX2', 'EX3', 'LD1', 'LD2'].map((u) => `${u},${u.startsWith('EX') ? 'Excavator' : 'Loader'},Pit roster`).join('\n')}\n`),
    calendars: await table('Site calendar', 'calendar,from,hours,availability,utilisation\nPit roster,2027-01-01,24,85,80\n'),
  };
  id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'settings');
  await until(() => all('[data-slot="scenario-tab"]').length === 12);
  expect('the setup is ready to run', (await scheduleSetup(id)).ready, (await scheduleSetup(id)).check.filter((l) => !l.ok));

  // ---- Before a run, and run from the sheet
  focusPart(id, 'reports');
  expect('the sheet opens before a run and asks for one', await until(() => !!q('[data-slot="report-not-run"] button')), sheet());
  expect('nothing can be made yet', all<HTMLButtonElement>('[data-slot^="report-make-"][aria-pressed]').every((b) => b.disabled));
  await picture('reports-1-not-run');
  await press('[data-slot="report-not-run"] button');
  expect('run from the sheet, it stays on the sheet and shows the page', (await until(() => !!frame(), 30_000)) && !!q('[data-slot="report-sheet"]'));
  await still();
  const first = await scheduleReportList(id);
  expect('it has the first report, its table not made yet', !first.own && sheet().own === 'no' && names().join() === first.reports[0].name && inIt().join() === first.reports[0].sections.join(), { names: names(), in: inIt() });
  expect('every section is listed', all('[data-slot="report-section"]').length === first.sections.length);

  // ---- Its page
  const page = async (what: string) => {
    const own = await scheduleReportPage(id, reportLook().pick || first.reports[0].name);
    const shown = frame()?.srcdoc ?? '';
    expect(`${what}: the page is the engine's`, shown.length > 1_000 && plain(shown) === plain(own.made), { shown: shown.length, engine: own.made.length });
    const left = all('[data-slot="report-section"]').filter((s) => s.dataset.left).map((s) => [s.dataset.section, s.dataset.left]);
    expect(`${what}: what's left out says why`, JSON.stringify(left) === JSON.stringify(own.left_out.map((l) => [l.section, l.why]).sort((a, b) => first.sections.indexOf(a[0]) - first.sections.indexOf(b[0]))) || left.length === own.left_out.length, { left, engine: own.left_out });
    return own;
  };
  const asPage = await page('first report');
  results.page_kb = Math.round(asPage.made.length / 1024);
  results.left_out = asPage.left_out;
  expect('the page has no script, and draws its charts', !/<script/i.test(asPage.made) && (frame()?.contentDocument?.querySelectorAll('svg').length ?? 0) > 0);
  expect('the page fits across its frame', (frame()?.contentDocument?.documentElement.scrollWidth ?? 9e9) <= (frame()?.clientWidth ?? 0) + 1, { page: frame()?.contentDocument?.documentElement.scrollWidth, frame: frame()?.clientWidth });
  await picture('reports-2-page');

  // ---- Sections ticked and moved
  const own = first.reports[0].sections;
  const mark = await undoMark();
  frame()?.contentWindow?.scrollTo(0, 300);
  await wait(100);
  await press(`${section('Equipment')} [data-slot="report-tick"]`);
  expect('a section unticked leaves the report', await edited((n) => n.own && !n.reports[0].sections.includes('Equipment') && n.reports[0].sections.length === own.length - 1));
  expect('it is one undo, its table made with it', (await undoMark()) === mark + 1, { was: mark, now: await undoMark() });
  expect('it stays listed where it was', all('[data-slot="report-section"]').map((s) => s.dataset.section).join() === listed(own.filter((s) => s !== 'Equipment'), first.sections).map((s) => s.section).join());
  await until(() => (frame()?.contentWindow?.scrollY ?? 0) > 0, 1_000);
  expect('the page stays where it was scrolled to', Math.abs((frame()?.contentWindow?.scrollY ?? 0) - 300) < 2, frame()?.contentWindow?.scrollY);
  await page('without Equipment');
  await press(`${section('Charts')} [data-slot="report-up"]`);
  expect('a section moves up past the one before it', await edited((n) => n.reports[0].sections.indexOf('Charts') === own.indexOf('Charts') - 1), inIt());
  await page('Charts moved');
  // Two quick changes, the second before the first is read back.
  q(`${section('Equipment')} [data-slot="report-tick"]`)?.click();
  q(`${section('By pit')} [data-slot="report-tick"]`)?.click();
  expect('two quick changes both hold', await edited((n) => n.reports[0].sections.includes('Equipment') && !n.reports[0].sections.includes('By pit')), inIt());

  // ---- The cases and the pit pictures (RP5), each with why it can't be there: this pit has no case, and no solids
  await press(`${section('Cases')} [data-slot="report-tick"]`);
  expect('Cases ticked, it says there are none', (await edited((n) => n.reports[0].sections.includes('Cases'))) && q(section('Cases'))?.dataset.left === 'the scenario has none', q(section('Cases'))?.dataset.left);
  await press(`${section('Pit pictures')} [data-slot="report-tick"]`);
  expect('Pit pictures ticked, it says there are no solids', (await edited((n) => n.reports[0].sections.includes('Pit pictures'))) && (await until(() => q(section('Pit pictures'))?.dataset.left === 'its table has no solids to draw')), q(section('Pit pictures'))?.dataset.left);
  expect('and the ribbon has where they are taken from', !!q('[data-slot="report-use-view"]') && q<HTMLButtonElement>('[data-slot="report-whole-pit"]')?.disabled === true);
  for (const s of ['Cases', 'Pit pictures']) await press(`${section(s)} [data-slot="report-tick"]`);
  expect('both unticked', await edited((n) => !n.reports[0].sections.includes('Cases') && !n.reports[0].sections.includes('Pit pictures')));
  expect('a bar a stay on the page', (frame()?.contentDocument?.querySelectorAll('#gantt rect').length ?? 0) > 20, frame()?.contentDocument?.querySelectorAll('#gantt rect').length);
  results.bars = frame()?.contentDocument?.querySelectorAll('#gantt rect').length;

  // ---- Its periods and year
  select('report-by', 'years');
  expect('it is by years', await edited((n) => n.reports[0].by === 'years'));
  select('report-year', 'January');
  expect('its years start in January', await edited((n) => n.reports[0].year_starts === 'January' && n.reports[0].by === 'years'));
  await page('by calendar years');
  await picture('reports-3-changed');

  // ---- The workbook
  await press('[data-slot="report-shown"] button:last-of-type');
  expect('the workbook shows', await until(() => !!q('[data-slot="report-book"]'), 10_000));
  await still();
  const book = () => q('[data-slot="report-book"]')?.dataset ?? ({} as DOMStringMap);
  const asBook = await scheduleReportSheets(id, reportLook().pick || first.reports[0].name, 60);
  const sheets = asBook.made;
  expect('it says what is left out too', all('[data-slot="report-section"]').filter((s) => s.dataset.left).length === asBook.left_out.length && asBook.left_out.length > 0, asBook.left_out);
  expect("its sheets are the engine's", book().sheets === sheets.map((s) => s.name).join(), book().sheets);
  for (const s of sheets) {
    await press(`[data-slot="report-tab"][data-name="${s.name}"]`);
    await until(() => book().sheet === s.name);
    const cells = all('[data-slot="report-cell"]');
    const at = new Map(cells.map((c) => [c.dataset.at, c.textContent]));
    const wrong = s.cells.filter((c) => at.get(cellName(c.row, c.column)) !== c.shown);
    expect(`${s.name} has the engine's cells, rows and charts`, cells.length === s.cells.length && wrong.length === 0 && book().rows === String(s.rows) && all('[data-slot="report-charts"]').flatMap((c) => (c.dataset.charts ?? '').split('; ')).join() === s.charts.join(), { cells: cells.length, engine: s.cells.length, wrong: wrong.slice(0, 3) });
    if (s.rows > 60) expect(`${s.name} says the file has more`, /The file has them all/.test(q('[data-slot="report-rows-said"]')?.textContent ?? ''));
    await picture(`reports-4-book-${s.name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}`);
  }
  const withSum = sheets.find((s) => s.cells.some((c) => c.holds?.startsWith('=')));
  const sum = withSum?.cells.find((c) => c.holds?.startsWith('='));
  if (withSum && sum) {
    await press(`[data-slot="report-tab"][data-name="${withSum.name}"]`);
    await until(() => book().sheet === withSum.name);
    q(`[data-slot="report-cell"][data-at="${cellName(sum.row, sum.column)}"]`)?.click();
    await wait(60);
  }
  expect('a total shows its formula', !!sum && q('[data-slot="report-formula"]')?.textContent === sum.holds, q('[data-slot="report-formula"]')?.textContent);
  await picture('reports-5-formula');

  // ---- More reports
  await press('[data-slot="report-new"]');
  expect('a new report has its summary alone, and is picked', (await edited((n) => n.reports.length === 2 && n.reports[1].sections.join() === 'Summary')) && (await until(() => sheet().report === 'Report 2')), sheet());
  await press('[data-slot="report-shown"] button:first-of-type');
  await still();
  const box = q<HTMLInputElement>('[data-slot="report-name"] input');
  if (box) {
    box.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(box, 'Board');
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await wait(50);
    if (document.activeElement === box) box.blur();
    else box.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  }
  expect('it is renamed, and stays picked', (await edited((n) => n.reports[1]?.name === 'Board')) && (await until(() => sheet().report === 'Board')), sheet());
  await press('[data-slot="report-copy"]');
  expect('a copy goes after it, and is picked', (await edited((n) => n.reports.map((r) => r.name).join() === `${first.reports[0].name},Board,Board copy`)) && (await until(() => sheet().report === 'Board copy')), names());
  await press('[data-slot="report-remove"]');
  expect('removed, it goes', await edited((n) => n.reports.length === 2));
  await until(() => names().length === 2);
  await press(`[data-slot="report-row"][data-name="Board"]`);
  await until(() => sheet().report === 'Board');
  await still();
  await page('Board');
  await picture('reports-6-board');

  // ---- Made, listed, and never written over
  expect('nothing can be made until the project is saved', q<HTMLButtonElement>('[data-slot="report-make-both"]')?.disabled === true);
  const file = `${folder.replace(/[\\/]+$/, '')}\\Report pit.zdp`;
  await saveProject(file);
  keepStage(null, file);
  await show(await projectSummary());
  await wait(100);
  expect('saved, the sheet is still in front', !!q('[data-slot="report-sheet"]') && (q('[data-slot="report-sheet"]')?.getBoundingClientRect().width ?? 0) > 300);
  const t0 = performance.now();
  expect('saved, it can be made', await press('[data-slot="report-make-both"]'));
  expect('the page and the workbook are listed', await until(() => q('[data-slot="report-files"]')?.dataset.files === '2' && sheet().making === 'no', 20_000), q('[data-slot="report-files"]')?.dataset.files);
  results.made_ms = Math.round(performance.now() - t0);
  await press('[data-slot="report-make-page"]');
  expect('made again, it is another file', await until(() => q('[data-slot="report-files"]')?.dataset.files === '3' && sheet().making === 'no', 20_000), q('[data-slot="report-files"]')?.dataset.files);
  const files = await scheduleReportFiles(id, 'Board');
  expect("the list is the folder's, newest first", all('[data-slot="report-file"]').map((f) => f.dataset.path).join() === files.map((f) => f.path).join() && files.every((f, k) => k === 0 || files[k - 1].modified_unix_ms >= f.modified_unix_ms), files);
  await picture('reports-7-made');
  await press(`[data-slot="report-row"][data-name="${first.reports[0].name}"]`);
  expect("another report's files are its own", await until(() => q('[data-slot="report-files"]')?.dataset.files === '0'));
  await still();
  await press('[data-slot="report-make-both"]');
  expect('the first report is made too', await until(() => q('[data-slot="report-files"]')?.dataset.files === '2' && sheet().making === 'no', 20_000));

  // ---- Out of date, and run again
  const rates = (await scheduleSetup(id)).parts.find((p) => p.part === 'rates')?.id;
  await runCommand('table.set_rows', { table: rates, columns: ['unit', 'process', 'where', 'rate'], rows: [['EX1', 'Prestrip', 'pit: North', '2100'], ['EX2', 'Prestrip', 'pit: South', '1900'], ['EX3', 'Prestrip', 'pit: South', '1700'], ['LD1', 'Coal', 'pit: North', '1300'], ['LD2', 'Coal', 'pit: South', '1300']] });
  await show(await projectSummary());
  expect('a rate changed, it says it is from an older run', await until(() => !!q('[data-slot="report-old"]')), q('[data-slot="report-old"]')?.textContent);
  results.old_run = q('[data-slot="report-old"]')?.textContent;
  await picture('reports-8-old');
  await press('[data-slot="report-run-again"]');
  expect('run again from its bar, it says so no more and stays on the sheet', (await until(() => !q('[data-slot="report-old"]') && sheet().waiting === 'no', 30_000)) && !!q('[data-slot="report-sheet"]'));
  await page('run again');

  // ---- Undone
  let left = 40;
  while ((await undoMark()) > mark && left-- > 0) await show(await undo());
  const back = await scheduleReportList(id);
  expect('undone, it has the first report again and no table', !back.own && back.reports.length === 1 && back.reports[0].sections.join() === own.join(), back.reports);
  expect('and the sheet shows it', await until(() => names().length === 1 && inIt().join() === own.join()), { names: names(), in: inIt() });
  setReportLook({ pick: '', shown: 'page' });

  if (failed.length) results.failed = failed;
  results.checked = failed.length === 0;
  return results;
}
