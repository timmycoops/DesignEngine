// `--path-pad <project.zdp>`: the path pad driven as a planner would (decision 0133, PP3), on the demo mine that
// `testdata/synthetic/workflow_demo.py` makes, with a schedule made here on its blocks; any other project is said to be the
// wrong one, not failed step by step. Its second unit: its path read as text; a line filtered from the choices alone; mistakes put right in a click; lines moved, copied
// and made notes; notes kept in the table; the path following an undo; a change made elsewhere while typing; what's typed
// written as the unit is left; picks and the ribbon; the table a click away; each example; and beside it (PP4) the tasks in
// order with the dates they were dug, sorts and groups made, renamed and kept while in use, and the Sorts sheet. Prints the synthetic
// project's own words. `--path-pad time:<project.zdp>`: how long an edit takes to be written, run and lit, on any project:
// counts and timings only; `own:`, PP4's part alone; `hold:<project.zdp>`, opened there and left a while for a debugger to type in. With `--pictures <folder>`, the window at each stage.
import { EditorView } from '@codemirror/view';
import type { DockviewApi } from 'dockview-react';
import { openProject, projectSummary, type ProjectSummary, runCommand, schedulePathMap, schedulePaths, schedulePathTasks, schedulePathWords, scheduleSetup, scheduleLineFields, scheduleSplit, undo, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { showPanel } from '../workspace/Workspace';
import { pickSchedule } from '../workspace/scheduleSide';
import { windowPicture } from './windowPicture';

type Show = (summary: ProjectSummary) => Promise<void> | undefined;
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
async function until<T>(get: () => T | null | undefined | false, ms = 8_000): Promise<T | null> {
  for (const from = performance.now(); performance.now() - from < ms; ) {
    const got = get();
    if (got) return got;
    await wait(20);
  }
  return null;
}
/** Longer than the pad waits after typing before it writes. */
const PAUSE = 1_100;

const pad = () => q('[data-slot="path-pad"]');
const state = () => pad()?.dataset.state ?? '';
const editor = () => EditorView.findFromDOM(q('[data-slot="path-pad-text"]')!)!;
const text = () => editor().state.doc.toString();
const guide = () => q('[data-slot="path-pad-guide"]')?.textContent ?? '';
const choices = () => all('.cm-tooltip-autocomplete li').map((d) => [d.querySelector('.cm-completionLabel')?.textContent ?? '', d.querySelector('.cm-completionDetail')?.textContent ?? '']);
/** What's said after each line. */
const said = () => all('[data-slot="path-pad-text"] .cm-line').map((l) => l.querySelector('[data-slot="path-pad-said"]')?.textContent ?? '');
const written = (ms = 8_000) => until(() => state() === 'written', ms);
const button = (within: string, says: RegExp) => all<HTMLButtonElement>(`${within} button`).find((x) => says.test(x.textContent ?? ''));
const click = (within: string, says: RegExp) => {
  const b = button(within, says);
  b?.click();
  return !!b && !b.disabled;
};
/** The text set whole, as pasting over it does; the cursor at the end, or the end of a line (from 0). */
const put = (words: string, row?: number) => {
  const v = editor();
  const doc = v.state.toText(words);
  v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: doc }, selection: { anchor: row === undefined ? doc.length : doc.line(row + 1).to }, userEvent: 'input.paste' });
  v.focus();
};

/** The demo mine's blocks as a table, and a schedule on it: three excavators each with a path, two loaders. Null where the
    project has no layer of blocks as the demo's workflow writes them. */
async function demoSchedule(project: ProjectSummary): Promise<string | null> {
  const layer = project.layers.find((l) => /^\d+ blocks$/.test(l.name))?.name;
  if (!layer) return null;
  const run = async (command: string, params: Record<string, unknown>, name?: string) => {
    const { outputs } = (await runCommand(command, params)).record;
    return (name ? outputs.find((o) => o.name === name) : outputs[0])?.id ?? '';
  };
  const blocks = await run('table.take_in', { name: 'Pad blocks', layers: [layer], how: 'copy' }, 'Pad blocks');
  await run('table.read_solids', { table: blocks });
  const levels = ['strip', 'block', 'horizon'].map((name) => ({ name, fixed: false }));
  await run('table.schema', { table: blocks, levels, fields: [{ kind: 'source', name: 'volume', no_basis: true, rule: { by: 'sum' }, unit: 'm3', words: false }] });
  for (const [name, material] of [['waste_bcm', 'waste'], ['coal_bcm', 'coal']])
    await run('table.calculate', { table: blocks, column: { name, rule: { by: 'sum' }, script: `def formula(row):\n    row.${name} = row.volume if row.material == '${material}' else 0\n`, unit: 'm3' } });
  const table = (name: string, csv: string) => run('table.import', { name, csv });
  const parts = {
    processes: await table('Pad processes', 'process,order,field\nWaste dig,1,waste_bcm\nCoal dig,2,coal_bcm\n'),
    rates: await table('Pad rates', 'unit,process,where,rate\nEX1,Waste dig,,2500\nEX2,Waste dig,,2500\nEX3,Waste dig,,1200\nLD1,Coal dig,,1200\nLD2,Coal dig,,1200\n'),
    equipment: await table('Pad equipment', 'unit,class,calendar,count\nEX1,Excavator,Site,1\nEX2,Excavator,Site,1\nEX3,Excavator,Site,1\nLD1,Loader,Site,1\nLD2,Loader,Site,1\n'),
    calendars: await table('Pad calendars', 'calendar,from,hours\nSite,2027-01-01,20\n'),
    paths: await table('Pad paths', 'unit,line,process,place\nEX2,1,Waste dig,\nEX2,2,Waste dig,strip: 2; block: B3\nEX3,1,Waste dig,waste_bcm: >50000\nEX1,1,Waste dig,\n'),
  };
  const schedule = await run('schedule.new', { name: 'Path pad', table: blocks, ...parts }, 'Path pad');
  await run('schedule.run', { schedule });
  return schedule;
}

export async function checkPathPad(viewport: Viewport, asked: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, pick: (ids: string[]) => void, pictures: boolean) {
  const timing = asked.startsWith('time:'), holding = asked.startsWith('hold:'), onlyOwn = asked.startsWith('own:');
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    console.log(`${Math.round(performance.now() / 100) / 10} s ${ok ? 'ok' : 'NO'} ${what}${ok ? '' : ` ${JSON.stringify(detail)}`}`);
    log(`path pad: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
    if (failures.length > 2) throw new Stopped();
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(600);
    log(`path pad: ${await writePicture(`path-pad-${name}`, await windowPicture(viewport))}`);
  };
  const api = dock();
  if (!api) return { error: 'no dock' };
  showPanel(api, 'layers');
  const project = await openProject(asked.replace(/^(time|hold|own):/, ''));
  await show(project);
  // Timed and held on whatever schedule the project has; driven on one of its own, so no project kept by hand is needed.
  const id = timing || holding ? project.objects.find((o) => o.kind === 'schedule')?.id : await demoSchedule(project);
  if (!id) {
    const error = timing || holding ? 'the project has no schedule to write a path in' : "not the demo mine: this check needs the project testdata/synthetic/workflow_demo.py makes, for its layer of blocks";
    log(`path pad: ${error}`);
    return { error, failures: [error] };
  }
  if (!timing && !holding) await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  (await until(() => q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="equipment"]'), timing ? 60_000 : 10_000))?.click();
  const opened = performance.now();
  const shown = await until(() => pad() && q('[data-slot="path-pad-text"] .cm-content'), timing ? 60_000 : 10_000);
  expect('a unit opens on its path as text', !!shown);
  if (!shown) return { ...results, failures };
  results.pad_ms = Math.round(performance.now() - opened);
  if (holding) return wait(300_000);
  try {
    if (timing) await times(viewport, id, results, expect, log, picture);
    else await driven(viewport, id, results, expect, show, pick, picture, onlyOwn);
  } catch (e) {
    if (!(e instanceof Stopped)) throw e;
  }
  results.failures = failures;
  return results;
}

/** Three steps wrong and the rest only wait on them: said, not driven on. */
class Stopped extends Error {}

type Expect = (what: string, ok: boolean, detail?: unknown) => void;

/** How long an edit takes on a real load, each to where the planner sees it done. */
async function times(viewport: Viewport, id: string, results: Record<string, unknown>, expect: Expect, log: (line: string) => void, picture: (name: string) => Promise<void>) {
  const asking = performance.now();
  const { levels, words } = await schedulePathWords(id);
  results.words_ms = Math.round(performance.now() - asking);
  let top = 0;
  while (top < levels.length - 1 && words[top].length <= 1) top++;
  const strips = words[top], blocks = words[top + 1] ?? [];
  results.strips = strips.length;
  results.blocks = blocks.length;
  // The page quiet for a while, the pit drawn and indexed for snapping, so what's timed is the edit.
  const since = performance.now();
  let last = since;
  const busy = new PerformanceObserver(() => (last = performance.now()));
  busy.observe({ entryTypes: ['longtask'] });
  await until(() => performance.now() - last > 12_000, 240_000);
  busy.disconnect();
  results.settled_s = Math.round((performance.now() - since) / 1000);

  // A letter typed to its line read and drawn.
  put('*');
  await until(() => state() !== 'typing', 60_000);
  const letters: number[] = [];
  for (const c of ' where ') {
    const from = performance.now();
    document.execCommand('insertText', false, c);
    await new Promise((done) => requestAnimationFrame(done));
    letters.push(Math.round(performance.now() - from));
  }
  results.letter_ms = letters;
  const fields = await until(() => (choices().length ? choices() : null), 30_000);
  expect('the fields are offered', !!fields);

  const pair = (k: number) => (strips[k + 1] ? `${strips[k]}, ${strips[k + 1]}` : strips[k]);
  const lines = ['# typed by the bench', `${pair(0)} / *`, 'advance off', ...Array.from({ length: Math.min(4, Math.ceil((strips.length - 2) / 2)) }, (_, k) => `${pair(2 + 2 * k)} / ${blocks.length > 1 ? `${blocks[blocks.length - 1]}-${blocks[0]}` : '*'}`), 'advance on', '* / *'];
  const counted = () => said().filter((s) => / tasks?/.test(s)).length;
  const timed = async (name: string, words: string[], says: () => boolean, still = 5_000) => {
    // From an app at rest: what a run or a write is followed by read and drawn.
    await wait(still);
    const from = performance.now();
    put(words.join('\n'));
    const typing = await until(() => state() !== 'written', 5_000);
    const done = await until(() => state() === 'written' && !q('.cm-path-pale') && says(), 300_000);
    const ms = Math.round(performance.now() - from);
    results[name] = ms;
    log(`path pad: ${name} ${ms} ms`);
    expect(`${name.replace(/_ms$/, '').replace(/_/g, ' ')}`, !!typing && !!done, { state: state() });
  };
  await timed('typed_to_written_ms', lines, () => counted() >= 2);
  await picture('t1-written');

  // The cursor on another line to it lit on the pit.
  const v = editor();
  const was = viewport.routePoints;
  const lit = performance.now();
  v.dispatch({ selection: { anchor: v.state.doc.line(4).to } });
  expect('the line under the cursor is lit', !!(await until(() => viewport.routePoints !== was && viewport.routePoints > 0, 5_000)));
  await viewport.nextFrame();
  results.cursor_to_lit_ms = Math.round(performance.now() - lit);

  q<HTMLElement>('[data-slot="path-pad"] [aria-label="Run after each change"]')?.click();
  await wait(100);
  await timed('written_and_run_ms', lines.map((l) => (l === 'advance off' ? 'advance on' : l)), () => counted() >= 2);
  const strip = levels[top].toLowerCase();
  const grouped = () => said().some((s) => new RegExp(`${strips.length} ${strip}s: `).test(s));
  await timed('stay_and_claim_run_ms', [`group ${strip}, stay, claim`, '* / *'], grouped);
  await picture('t2-stay');
  const low = levels[levels.length - 1].toLowerCase();
  await timed('strip_and_horizon_run_ms', [`group ${strip} / ${low}, stay, claim`, '* / *'], () => said().some((s) => new RegExp(`\\d ${strip} / ${low} groups: `).test(s)));
  const numbers = ((await scheduleSetup(id)).table?.numbers ?? []).map((n) => n.name);
  const waste = numbers.find((n) => /waste/i.test(n)), coal = numbers.find((n) => /coal|rom/i.test(n) && n !== waste);
  if (waste && coal) await timed('groups_by_run_ms', [`group ${strip}, stay 48h`, `groups by ${waste} / ${coal} ↑`, '* / *'], grouped);
  await timed('nearest_run_ms', [`group ${strip}, stay`, 'pick nearest', `${strips[strips.length - 1]}-${strips[0]} / *`], grouped);
  await timed('straight_after_a_run_ms', ['* / *'], () => counted() === 1, 500);
  if (waste) {
    await wait(5_000);
    const from = performance.now();
    await scheduleLineFields(id, (await schedulePaths(id)).processes[0].process, '', waste);
    results.fields_ms = Math.round(performance.now() - from);
  }
  // The whole path written out beside the pad, then what the sort and group editors ask as they're used.
  await wait(3_000);
  const process = (await schedulePaths(id)).processes[0].process;
  const unit = q('[data-slot="unit-path-tab"]')!.dataset.unit!;
  const ask = async (name: string, get: () => Promise<unknown>) => {
    const from = performance.now();
    const got = await get();
    results[name] = Math.round(performance.now() - from);
    return got;
  };
  const whole = performance.now();
  click('[data-slot="path-tasks"]', /^Whole path$/);
  expect('the whole path is written out', !!(await until(() => q('[data-slot="path-tasks"]')?.dataset.of === 'path' && all('[data-slot="path-tasks-row"]').length, 30_000)));
  results.whole_path_listed_ms = Math.round(performance.now() - whole);
  results.tasks_listed = Number(q('[data-slot="path-tasks"]')?.dataset.tasks);
  await picture('t3-whole-path');
  await ask('whole_path_asked_ms', () => schedulePathTasks(id, unit, null, null, 400));
  if (waste) {
    await ask('sort_tried_ms', () => schedulePathTasks(id, unit, null, { process, order: `${waste} ↓` }, 400));
    await ask('sort_tried_again_ms', () => schedulePathTasks(id, unit, null, { process, order: `${waste} ↑, ${strip}` }, 400));
    await ask('split_ms', () => scheduleSplit(id, process, [`${waste}: >=100000`, `${waste}: >=50000`, '']));
  }
}

async function driven(viewport: Viewport, id: string, results: Record<string, unknown>, expect: Expect, show: Show, pick: (ids: string[]) => void, picture: (name: string) => Promise<void>, onlyOwn = false) {
  /** PP4: the tasks in order beside the pad, and sorts and groups of the planner's own. */
  const ownNames = async () => {
    const list = () => q('[data-slot="path-tasks"]');
    const listed = () => all('[data-slot="path-tasks-row"]').map((r) => [...r.children].map((c) => c.textContent ?? ''));
    const heads = () => all('[data-slot="path-tasks"] th').map((h) => h.textContent ?? '');
    const setIn = (at: HTMLInputElement | HTMLSelectElement | null | undefined, w: string) => {
      if (!at) return;
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(at), 'value')!.set!.call(at, w);
      at.dispatchEvent(new Event(at instanceof HTMLSelectElement ? 'change' : 'input', { bubbles: true }));
    };
    const inSide = <T extends Element>(selector: string, n = 0) => document.querySelectorAll<T>(`[data-slot="path-pad-side"] ${selector}`)[n];
    const number = (w: string) => Number(w.replace(/,/g, ''));
    const falls = (xs: number[]) => xs.every((x, i) => !i || x <= xs[i - 1]);
    const side = (says: RegExp) => click('[data-slot="path-pad-side-pick"]', says);

    // The line's tasks in order, the whole path's, and a row that picks its solids.
    await start('process Waste dig\n1\n*', 1);
    let takes = await tasksOf();
    expect("the cursor's line is written out task by task", !!(await until(() => list()?.dataset.tasks === String(takes[0]) && listed().every((r) => r[1] === '1'))), { takes, tasks: list()?.dataset.tasks, first: listed()[0] });
    click('[data-slot="path-tasks"]', /^Whole path$/);
    expect('and the whole path, line under line', !!(await until(() => list()?.dataset.tasks === String(takes[0] + takes[1]))), { tasks: list()?.dataset.tasks, takes });
    await picture('20-whole-path');
    click('[data-slot="path-tasks"]', /^This line$/);
    await until(() => list()?.dataset.tasks === String(takes[0]));
    all('[data-slot="path-tasks-row"]')[2]?.click();
    expect('a task clicked is picked on the pit', !!(await until(() => all('[data-slot="path-tasks-row"].bg-selection').length === 1)), { lit: all('[data-slot="path-tasks-row"].bg-selection').length });
    pick([]);

    // Run: each task has the day it was dug. Another path: the dates are the old one's, said and in grey; undone, they're not.
    await show((await runCommand('schedule.run', { schedule: id })).summary);
    expect('once run, each task has the day it was dug', !!(await until(() => Number(list()?.dataset.dug) > 0 && !list()?.dataset.stale && /^(EX\d )?\d+ \w+ \d{4}$/.test(listed()[0]?.at(-1) ?? ''), 15_000)), { ...list()?.dataset, last: listed()[0]?.at(-1) });
    await picture('21-dug');
    await start('process Waste dig\norder strip ↓\n*', 2);
    expect('the path changed, the dates are said to be the run before it', !!(await until(() => /EX2's path has changed since/.test(list()?.dataset.stale ?? '') && /grey/.test(q('[data-slot="path-tasks-stale"]')?.textContent ?? ''))), { ...list()?.dataset });
    await picture('22-stale');
    await show(await undo());
    expect('undone, they are its own again', !!(await until(() => list()?.dataset.stale === '' && Number(list()?.dataset.dug) > 0)), { ...list()?.dataset });

    // A sort made from the line: the choice, what it goes by, seen before it's saved, then named on the line.
    await start('process Waste dig\n*');
    act(/Order by…/);
    const offered = await until(() => (choices().some(([v]) => v === 'New sort…') ? choices() : null));
    expect('the order choices offer a new sort before the fields', !!offered, choices());
    for (let k = 0; k < (offered ?? []).findIndex(([v]) => v === 'New sort…'); k++) await key('ArrowDown');
    await key('Enter');
    expect('and open it', !!(await until(() => q('[data-slot="path-sort-editor"]'))) && /\norder \n/.test(text()), { text: text() });
    setIn(inSide<HTMLSelectElement>('[data-slot="path-sort-step"] select'), 'waste_bcm');
    const seenSorted = await until(() => list()?.dataset.of === 'waste_bcm ↓' && listed().length > 3 && listed(), 10_000);
    // What the process takes down is the quantity's own column, before the hours; anything else sorted by has one of its own.
    const byAt = heads().indexOf('h') - 1;
    expect("it's seen on the line's tasks before it's saved, highest first", !!seenSorted && falls(seenSorted.map((r) => number(r[byAt]))), { heads: heads(), first: seenSorted?.slice(0, 3) });
    setIn(inSide<HTMLInputElement>('input'), 'strip');
    expect('a name the table has is refused as it is typed', !!(await until(() => /strip is a level/.test(q('[data-slot="path-option-why"]')?.textContent ?? ''))), q('[data-slot="path-option-why"]')?.textContent);
    setIn(inSide<HTMLInputElement>('input'), 'Big first');
    await picture('23-new-sort');
    await wait(100);
    inSide<HTMLButtonElement>('[data-slot="path-option-save"]')?.click();
    expect('saved, the line it was made from goes by it', !!(await until(() => /\norder Big first\n/.test(text()))) && !!(await written()) && (await mine())[0]?.order === 'Big first', { text: text(), state: state() });

    // Listed with where it's used; renamed, the line follows; in use, it isn't deleted.
    side(/My sorts/);
    const item = (name: string) => q(`[data-slot="path-option"][data-name="${name}"]`);
    const press = (name: string, says: RegExp) => [...(item(name)?.querySelectorAll('button') ?? [])].find((b) => says.test(b.textContent ?? ''))?.click();
    expect("it's listed with where it's used", !!(await until(() => /used by EX2's line 1/.test(item('Big first')?.textContent ?? ''))), item('Big first')?.textContent);
    press('Big first', /Delete/);
    await wait(600);
    expect('one in use stays', !!item('Big first') && /order Big first/.test(text()));
    press('Big first', /Edit/);
    await until(() => q('[data-slot="path-sort-editor"]'));
    setIn(inSide<HTMLInputElement>('input'), 'Largest first');
    await wait(100);
    inSide<HTMLButtonElement>('[data-slot="path-option-save"]')?.click();
    expect('renamed, the line follows', !!(await until(() => /\norder Largest first\n/.test(text()))) && !!(await written()), { text: text(), state: state() });

    // A group by cutting a field into bands, its tasks counted, put on the line.
    click('[data-slot="path-options"]', /^New group$/);
    await until(() => q('[data-slot="path-group-editor"]'));
    setIn(inSide<HTMLSelectElement>('[data-slot="path-group-bands"] select'), 'waste_bcm');
    await until(() => (inSide<HTMLInputElement>('[data-slot="path-group-bands"] input')?.value ?? '') !== '');
    await wait(60);
    q<HTMLButtonElement>('[data-slot="path-group-cut"]')?.click();
    const takesOf = () => all('[data-slot="path-group-takes"]').map((x) => number(x.textContent?.replace(/ tasks?/, '') || 'x'));
    const all4 = (await schedulePathTasks(id, 'EX2', null, { process: 'Waste dig', order: 'waste_bcm ↓' }, 1)).tasks;
    const bands = await until(() => takesOf().length > 1 && takesOf().every((n) => n > 0) && takesOf());
    expect('a field cut into bands: each has its tasks counted, every task in one', !!bands && bands.reduce((a, n) => a + n, 0) === all4 && !q('[data-slot="path-group-rest"]'), { bands, all: all4 });
    setIn(inSide<HTMLInputElement>('input'), 'Size');
    await picture('24-new-group');
    await wait(100);
    inSide<HTMLButtonElement>('[data-slot="path-option-save"]')?.click();
    await until(() => item('Size'));
    press('Size', /Use/);
    expect('used from the list, the line is grouped by it', !!(await until(() => /\ngroup Size\n(order .*\n)?\*$/.test(text()))) && !!(await written()) && !!(await until(() => /\d+ sizes?: .*and over/.test(said().at(-1) ?? ''))), { text: text(), said: said().at(-1) });
    side(/Tasks in order/);
    const runs = await until(() => all('[data-slot="path-tasks-run"]').length === bands?.length && all('[data-slot="path-tasks-run"]').map((r) => r.textContent ?? ''));
    expect('and its tasks are listed under its groups', !!runs && /size .*and over/.test(runs[0]), { runs, order: heads() });
    await picture('25-grouped');

    // The Sorts sheet: the same sort a row, renamed there and followed on the line.
    q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="groups"]')?.click();
    await until(() => q('[data-slot="groups-sheets"]'));
    click('[data-slot="groups-sheets"]', /^Sorts$/);
    const name = await until(() => q<HTMLInputElement>('[data-slot="setup-grid"][data-part="sorts"] input'));
    expect('the Sorts sheet has it, with where it is used', name?.value === 'Largest first' && !!(await until(() => /Used by EX2's line 1/.test(q('[data-slot="sort-used"]')?.textContent ?? ''))), { name: name?.value, used: q('[data-slot="sort-used"]')?.textContent });
    await picture('26-sorts-sheet');
    name?.focus();
    setIn(name, 'Most waste first');
    await wait(60);
    name?.blur();
    await until(() => q<HTMLInputElement>('[data-slot="setup-grid"][data-part="sorts"] input')?.value === 'Most waste first');
    q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="equipment"]')?.click();
    expect('renamed there, the line follows', !!(await until(() => pad() && /\norder Most waste first\n/.test(text()))) && !!(await written()), { text: pad() && text() });
    takes = await tasksOf();
    expect('and the check still passes', (await scheduleSetup(id)).ready && takes[0] > 0, { takes });
  };
  const type = async (s: string) => {
    for (const c of s) {
      if (c === '\n') await key('Enter');
      else document.execCommand('insertText', false, c);
      await wait(12);
    }
    await wait(80);
  };
  const key = async (k: string, more: KeyboardEventInit = {}) => {
    const at = document.activeElement?.closest('.cm-editor') ? editor().contentDOM : document.body;
    at.dispatchEvent(new KeyboardEvent('keydown', { key: k, code: k === ' ' ? 'Space' : k, keyCode: { Enter: 13, Escape: 27, ArrowUp: 38, ArrowDown: 40, Tab: 9, ' ': 32, '/': 191, d: 68 }[k] ?? 0, bubbles: true, cancelable: true, ...more } as KeyboardEventInit));
    await wait(120);
  };
  const open = async (unit: string) => {
    q<HTMLElement>(`[data-slot="schedule-unit"][data-unit="${unit}"]`)?.click();
    return until(() => q(`[data-slot="unit-path-tab"][data-unit="${unit}"] [data-slot="path-pad-text"] .cm-content`));
  };
  const table = async () => (await scheduleSetup(id)).tables.find((x) => x.part === 'paths')!;
  const mine = async (unit = 'EX2') => {
    const t = await table();
    return t.rows.filter((r) => r[0] === unit).map((r) => Object.fromEntries(t.columns.map((c, i) => [c.name, r[i] ?? '']).filter(([, w]) => w)));
  };
  const act = (says: RegExp) => click('[data-slot="path-pad-guide"]', says);
  const start = async (words: string, row?: number) => {
    put(words, row);
    await wait(100);
    await written();
  };

  expect('EX2 opens on its path as text', !!(await open('EX2')));
  results.read = text();
  const tasksOf = async () => (await schedulePaths(id)).lines.filter((l) => l.who === 'EX2').map((l) => l.tasks);
  if (onlyOwn) return ownNames();
  const first = await tasksOf();
  await picture('1-read');

  // The text and the table are the same rows.
  click('[data-slot="unit-path-shown"]', /^Table$/);
  const shownRows = await until(() => (all('[data-slot="unit-path-row"]').length ? all('[data-slot="unit-path-row"]') : null));
  expect('the table a click away has its rows', shownRows?.length === (await mine()).length, { rows: shownRows?.length });
  await picture('2-table');
  click('[data-slot="unit-path-shown"]', /^Text$/);
  await until(() => q('[data-slot="path-pad-text"] .cm-content'));
  expect('and back, the text as it was', text() === results.read && state() === 'written', { state: state() });

  // Filtered from the choices alone: the button, a field, a comparison, a number.
  put('process Waste dig\n');
  await wait(100);
  expect('an empty line offers a start', act(/Only some, by value/));
  const fields = await until(() => (choices().some(([, d]) => / to /.test(d)) ? choices() : null));
  expect('the fields come with their range on these tasks', !!fields, fields);
  await picture('3-fields');
  for (let k = 0; k < (fields?.findIndex(([f]) => f === 'waste_bcm') ?? 0); k++) await key('ArrowDown');
  await key('Enter');
  const ops = await until(() => (choices()[0]?.[0] === 'over' ? choices() : null));
  expect('then the comparisons', ops?.map(([v]) => v).join() === 'over,under,between', ops);
  await key('Enter');
  const numbers = await until(() => (choices().some(([, d]) => /keeps/.test(d)) ? choices() : null));
  expect('then numbers with the tasks each keeps', !!numbers, numbers);
  await picture('4-numbers');
  await key('ArrowDown');
  await key('Enter');
  await wait(100);
  await written();
  const keeps = numbers?.[1]?.[1].match(/keeps ([\d,]+)/)?.[1].replace(/,/g, '');
  expect('the count offered is the count the line takes', String((await tasksOf())[0]) === keeps, { offered: numbers?.[1], takes: await tasksOf(), text: text() });
  await picture('5-filtered');
  await type(' and volume under 300000');
  expect('a number typed says what it keeps', !!(await until(() => /volume under 300,000 keeps [\d,]+ of [\d,]+ tasks/.test(guide()), 5_000)), guide());

  // Enter on a finished word goes on; it never takes a choice nobody chose.
  put('');
  await type('1\n2 / B3\n');
  expect('Enter after a finished line starts the next', text() === '1\n2 / B3\n', { text: text() });
  await type('pro');
  await key('Tab');
  await until(() => choices().some(([v]) => v === 'Waste dig'), 5_000);
  await key('Enter');
  expect('a choice taken with Tab lists the next, taken with Enter', text().endsWith('\nprocess Waste dig'), { text: text(), choices: choices().slice(0, 3) });

  // Mistakes, each put right with a click.
  put('');
  await type('claim 2 / b3');
  await key('Escape');
  expect('claim at the front of a line is put right in a click', /claim goes on a line of its own/.test(guide()) && act(/Put "group strip, stay, claim" above it/), guide());
  await wait(100);
  expect('and a block short of its nought or capital', state() !== 'errors' || act(/^Change /), { text: text(), guide: guide() });
  await wait(100);
  await written();
  expect('both written', (await mine())[0]?.claim === 'yes' && /^group strip, stay, claim\n2 \/ b0?3$/i.test(text()), { text: text(), rows: await mine() });
  const kept = await mine();
  await type('\n2 / nowhere');
  await wait(PAUSE);
  expect('a mistake is said on its line and nothing is written', state() === 'errors' && /nowhere isn't a/.test(said()[2]) && JSON.stringify(await mine()) === JSON.stringify(kept), { said: said()[2] });
  await picture('6-mistake');

  // Left with a mistake in it: here when the unit is opened again, and still not written.
  await open('EX1');
  await open('EX2');
  expect('what was not written is still here after another unit', /2 \/ nowhere$/.test(text()) && state() === 'errors', { text: text() });

  // Notes, kept with the line under them and after the last.
  await start('# start in the west\n1\n\n# then the rest\n*\n# ask the surveyor');
  const noted = await mine();
  expect('notes are written on their lines, the last on a row of its own', noted.length === 3 && noted[0].note === 'start in the west' && noted[1].note === 'then the rest' && noted[2].note === 'ask the surveyor' && !noted[2].place, noted);
  expect('and the check still passes', (await scheduleSetup(id)).ready && (await tasksOf()).length === 2, { tasks: await tasksOf() });
  await open('EX1');
  await open('EX2');
  expect('the text comes back as it was laid out', text() === '# start in the west\n1\n\n# then the rest\n*\n# ask the surveyor', { text: text() });
  await picture('7-notes');

  // Moved, copied and made a note from the keys; a line goes with its notes and its blocks by hand.
  await start('# with two\n2 / B1-B3\n  - 2 / B2\n1', 1);
  await key('ArrowDown', { altKey: true });
  await written();
  expect('Alt+down moves a line with its note and its block by hand', text() === '1\n# with two\n2 / B1-B3\n  - 2 / B2', { text: text() });
  const byHand = await mine();
  expect('the block left off is kept by its key', / @ .*2 › B2$/.test(byHand[1]?.['leave out'] ?? ''), byHand[1]);
  put(text(), 0);
  await key('d', { ctrlKey: true });
  await key('/', { ctrlKey: true });
  expect('Ctrl+D copies it, Ctrl+/ makes the copy a note', text().startsWith('1\n# 1\n# with two'), { text: text() });
  await written();

  // The app's undo takes the write back, and the pad follows.
  const before = text();
  await start('1\n3');
  await show(await undo());
  expect('an undo in the app brings the text before it', !!(await until(() => text() === before || /# with two/.test(text()))) && !!(await written()), { text: text() });

  // The path changed elsewhere while a line here isn't finished: asked, then the change taken.
  await start('1-3');
  await type('\n2 where ');
  await key('Escape');
  const row = (await table()).rows.findIndex((r) => r[0] === 'EX2') + 1;
  const split = await runCommand('schedule.split_path_line', { schedule: id, row });
  await show(split.summary);
  expect('a change made elsewhere while typing asks which to keep', !!(await until(() => state() === 'crossed')), { state: state() });
  await picture('8-crossed');
  click('[data-slot="path-pad-crossed"]', /Show the changed path/);
  await written();
  expect('the changed path shown: a line a strip', /\n1\n2\n3$/.test(`\n${text()}`) && (await mine()).length === 3, { text: text() });

  // Left before the pause is up: written all the same.
  put('2');
  await wait(50);
  await open('EX1');
  expect('a line typed is written as the unit is left', !!(await until(() => state() === 'written')) && !!(await (async () => {
    for (let k = 0; k < 40; k++) {
      const rows = await mine();
      if (rows.length === 1 && rows[0].place === 'strip: 2') return true;
      await wait(100);
    }
    return false;
  })()), await mine());
  await open('EX2');

  // The cursor's line lit on the solids, both its rows; Esc lets it go.
  await start('process Waste dig\n1; 3\n*', 1);
  const map = await schedulePathMap(id, 'Waste dig');
  const lines = (await schedulePaths(id)).lines.filter((l) => l.who === 'EX2');
  // The route has a point into each block and one out of it.
  const lit = await until(() => viewport.routePoints === 2 * (lines[0].tasks + lines[1].tasks), 5_000);
  expect("the cursor's line is lit whole, both its places", !!lit, { route: viewport.routePoints, tasks: lines.map((l) => l.tasks) });
  await picture('9-lit');
  await key('Escape');
  await key('Escape');
  expect('Esc lets the line go: the whole path again', !!(await until(() => viewport.routePoints === 2 * lines.reduce((a, l) => a + l.tasks, 0), 5_000)), { route: viewport.routePoints });

  // Solids picked, made a line under the cursor's from the ribbon.
  const ribbon = (slot: string) => q<HTMLButtonElement>(`[data-slot="schedule-ribbon"] [data-slot="${slot}"]`);
  await start('process Waste dig\n1', 1);
  const some = map.ids.filter((_, i) => map.task[i]).slice(-3);
  pick(some);
  await until(() => !ribbon('schedule-line-from-pick')?.disabled, 5_000);
  ribbon('schedule-line-from-pick')?.click();
  await wait(100);
  expect('picked solids are a line under the cursor', text().split('\n').length === 3 && !!(await written()) && (await mine()).length >= 2, { text: text() });
  pick([]);
  ribbon('schedule-new-line')?.click();
  expect('New line on the ribbon starts one, its choices listed', !!(await until(() => choices().some(([v]) => v === '*'))) && text().endsWith('\n'), { text: text(), choices: choices().slice(0, 4) });
  await picture('10-new-line');
  await key('Escape');

  // Edit on the pit: a block clicked goes on the picked line, and the text says so.
  await start('process Waste dig\n1', 1);
  await wait(300);
  ribbon('schedule-edit-on-pit')?.click();
  await until(() => q('[data-slot="pit-bar"]')?.dataset.editing === 'yes');
  await wait(500);
  pick([some[0]]);
  expect('Edit on the pit puts the block on the line, said as text', !!(await until(() => /\n {2}\+ /.test(text()))) && !!(await written()), { text: text() });
  await picture('11-on-pit');
  ribbon('schedule-edit-on-pit')?.click();

  // The line saved as a named range: the text names it.
  await start(text().split('\n').slice(0, 2).join('\n'), 1);
  await wait(300);
  ribbon('schedule-save-range')?.click();
  const box = await until(() => q<HTMLInputElement>('[data-slot="path-pad-naming"] input'));
  if (box) {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(box, 'West end');
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await wait(60);
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  }
  expect('a line saved as a named range is written by its name', !!(await until(() => /\nrange: West end$/.test(text()))) && !!(await written()), { text: text(), state: state() });

  // Group, stay, pick and a label, written and read back.
  const full = 'process Waste dig\ngroup strip, stay 2 days, claim\ngroups by waste_bcm ↓\npick nearest\nlabel Main\nadvance off\n*';
  await start(full);
  const cells = (await mine())[0];
  expect('every set line is written', cells?.group?.toLowerCase() === 'strip' && cells?.stay === '2 days' && cells?.claim === 'yes' && cells?.['groups by'] === 'waste_bcm ↓' && cells?.pick === 'nearest' && cells?.label === 'Main' && cells?.advance === 'no', cells);
  expect('the line says its strips in the order it takes them', !!(await until(() => /\d+ strips: /.test(said()[6] ?? ''), 5_000)), { said: said()[6] });
  await picture('12-groups');

  // A strip and horizon together: the choices lead to it, a button splits a strip's group by it, and it's written so.
  const { levels } = await schedulePathWords(id);
  const low = levels.length > map.to_block ? levels[levels.length - 1].toLowerCase() : null;
  if (low) {
    await start('process Waste dig\ngroup strip, stay, claim\n*');
    expect('a button splits the strip by its horizon', act(new RegExp(`Split by ${low} too`)) && !!(await until(() => new RegExp(`^group strip / ${low}, stay, claim$`, 'm').test(text()))) && !!(await written()), { text: text(), guide: guide() });
    const both = (await mine())[0];
    expect('written as both', both?.group?.toLowerCase() === `strip / ${low}`, both);
    expect('its groups are said by both names', !!(await until(() => new RegExp(`\\d+ strip / ${low} groups: \\S+ / \\S+`).test(said()[2] ?? ''), 5_000)), { said: said()[2] });
    await picture('15-strip-horizon');
  }

  // Solids put in a group of the planner's on the pit, seen in its colour, and a line grouped by it.
  const fill = (slot: string, n: number, w: string) => {
    const at = document.querySelectorAll<HTMLInputElement>(`[data-slot="${slot}"] input:not([type="checkbox"])`)[n];
    if (!at) return;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(at, w);
    at.dispatchEvent(new Event('input', { bubbles: true }));
  };
  // A piece of the table may have several solids: all of them take its group.
  const wordsOf = (id: string) => map.words[map.ids.indexOf(id)].join('|');
  const top = map.words[0][map.words[0].length - 1], few = map.ids.filter((_, i) => map.task[i] && map.words[i][map.words[i].length - 1] === top).slice(0, 10);
  const pieces = new Set(few.map(wordsOf)), alike = map.ids.filter((x) => pieces.has(wordsOf(x))).length;
  ribbon('schedule-put-in-group')?.click();
  await until(() => q('[data-slot="pit-put"]'));
  pick(few);
  await until(() => q('[data-slot="pit-put"]')?.dataset.picked === String(few.length), 5_000);
  fill('pit-put', 0, 'Dig group');
  fill('pit-put', 1, 'East end');
  await wait(100);
  await picture('16-put-in-group');
  q<HTMLButtonElement>('[data-slot="pit-put-go"]')?.click();
  const shownGroups = await until(() => q('[data-slot="pit-groups-legend"]')?.dataset.groups === '1' && q('[data-slot="pit-groups-legend"]'), 10_000);
  expect('the picked solids are in the group, in its colour on the pit, and no others', !!shownGroups && Number(q('[data-slot="pit-groups-legend"]')?.dataset.left) === map.ids.length - alike, { legend: q('[data-slot="pit-groups-legend"]')?.outerHTML?.slice(0, 200), solids: map.ids.length, picked: few.length });
  await wait(300);
  await picture('17-groups-on-pit');
  await start('process Waste dig\ngroup Dig group, stay\n*');
  expect('a line groups by it', !!(await until(() => /dig groups: .*East end/.test(said()[2] ?? ''), 8_000)), { said: said()[2], state: state() });
  ribbon('schedule-put-in-group')?.click();
  await show(await undo());
  await show(await undo());

  // A line under * takes nothing: moved above it in a click.
  await start('*\n2 / B3');
  expect('a line the one above takes whole says so', !!(await until(() => /Move it above line 1/.test(guide()), 5_000)), guide());
  act(/Move it above line 1/);
  await written();
  expect('and moves above it', text() === '2 / B3\n*', { text: text() });

  // The examples, each used, written and taking something.
  const examples = async () => {
    if (!q('[data-slot="path-pad-example-list"]')) q<HTMLElement>('[data-slot="path-pad-examples"]')?.click();
    return until(() => (/ over [\d,]+/.test(q('[data-slot="path-pad-example-list"]')?.textContent ?? '') ? all('[data-slot="path-pad-example"]') : null));
  };
  const count = (await examples())?.length ?? 0;
  expect('the examples are listed with a number of this table', count === 9, { count });
  await picture('13-examples');
  const used: { text: string; takes: number[]; ok: boolean }[] = [];
  for (let k = 0; k < count; k++) {
    (await examples())?.[k]?.click();
    await wait(100);
    const done = await written();
    const takes = await tasksOf();
    used.push({ text: text(), takes, ok: !!done && takes.length > 0 && takes.every((n) => n > 0) });
  }
  expect('every example is written and every line of it takes tasks', used.length === 9 && used.every((u) => u.ok), used);

  await ownNames();

  // Its class given a line: shown under the pad, and the unit's own lines keep numbers of their own beside it.
  const forClass = await runCommand('schedule.set_path', { schedule: id, unit: 'Excavator', lines: [{ process: 'Waste dig', place: 'strip: 6' }] });
  await show(forClass.summary);
  expect("the class's line is shown under the pad", !!(await until(() => /6/.test(q('[data-slot="path-pad-class"]')?.textContent ?? ''))), q('[data-slot="path-pad-class"]')?.textContent);
  await start('process Waste dig\n1\n2');
  const own = (await mine()).map((r) => r.line), klass = (await mine('Excavator')).map((r) => r.line);
  expect("the unit's lines and its class's have numbers of their own", own.length === 2 && klass.length === 1 && !own.includes(klass[0]), { own, klass });
  await picture('14-class');
  await show(await undo());
  await show(await undo());
  await until(() => !q('[data-slot="path-pad-class"]'));

  // Its first path again, the same rows.
  await start(results.read as string);
  expect('its first path typed back takes what it did', JSON.stringify(await tasksOf()) === JSON.stringify(first), { was: first, now: await tasksOf() });
}
