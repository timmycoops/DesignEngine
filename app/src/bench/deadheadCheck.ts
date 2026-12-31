// `--deadheads`: a deadhead put on a digger's path as a planner would (decision 0141), on a made-up pit of three strips by two
// blocks. EX1 digs a strip in 100 h: S1, a deadhead of 36 h, then S3 and S2, so it's away from 100 to 136 h. The line offered,
// typed and read back; a time that can't be read said on its line; the run's dates beside it; its path's colours on the pit;
// its bar on the Gantt; and the unit's hours. With `--pictures <folder>`, stills. Counts and timings only.
import { EditorView } from '@codemirror/view';
import type { DockviewApi } from 'dockview-react';
import { newProject, projectSummary, type ProjectSummary, runCommand, scheduleResults, scheduleSetup, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { pickSchedule } from '../workspace/scheduleSide';
import { goToHour } from '../workspace/scheduleDate';
import { showPanel } from '../workspace/Workspace';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const FACES = [[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]];
const [STRIPS, BLOCKS] = [3, 2];
const PATH = 'process Prestrip\nS1\ndeadhead 36h    # walk to S3\nS3\nS2';

export async function checkDeadheads(viewport: Viewport, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const failed: string[] = [];
  const results: Record<string, unknown> = {};
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`deadheads: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
  };
  const until = async (test: () => boolean, ms = 8_000) => {
    const t0 = performance.now();
    while (!test() && performance.now() - t0 < ms) await wait(20);
    return test();
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(500);
    await writePicture(`deadheads-${name}`, await windowPicture(viewport));
  };
  const tab = (part: string) => q<HTMLButtonElement>(`[data-slot="scenario-tab"][data-part="${part}"]`)?.click();
  const state = () => q('[data-slot="path-pad"]')?.dataset.state ?? '';
  const editor = () => EditorView.findFromDOM(q('[data-slot="path-pad-text"]')!)!;
  const text = () => editor().state.doc.toString();
  const said = (line: number) => all('[data-slot="path-pad-text"] .cm-line')[line]?.querySelector('[data-slot="path-pad-said"]')?.textContent ?? '';
  const put = (words: string) => {
    const v = editor();
    const doc = v.state.toText(words);
    v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: doc }, selection: { anchor: doc.length }, userEvent: 'input.paste' });
    v.focus();
  };

  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const cells: { object: string; attribute: string; value: string | number }[] = [];
  const rows: string[] = [];
  for (let s = 1; s <= STRIPS; s++)
    for (let b = 1; b <= BLOCKS; b++) {
      rows.push(`S${s},B${b},50000,20000`);
      for (const [material, low, high] of [['waste', 4, 14], ['coal', 0, 4]] as const) {
        const [x, y] = [300_000 + 100 * (b - 1), 7_500_000 + 50 * (s - 1)];
        const vertices = Array.from({ length: 8 }, (_, k) => [x + (k & 1 ? 100 : 0), y + (k & 2 ? 50 : 0), k & 4 ? high : low]);
        const object = (await runCommand('solid.from_mesh', { name: `S${s} B${b} ${material}`, layer: `Pit\\${material}`, vertices, triangles: FACES })).record.outputs[0].id;
        cells.push(...Object.entries({ strip: `S${s}`, block: `B${b}`, material }).map(([attribute, value]) => ({ object, attribute, value })));
      }
    }
  await runCommand('object.set_attributes', { cells });
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const dug = await table('Reserves', `Strip,Block,Waste\\volume (m3),Coal\\tonnes (t)\n${rows.join('\n')}\n`);
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Strip' }, { name: 'Block' }] });
  const parts = {
    processes: await table('Processes', 'process,field,order,digs\nPrestrip,Waste\\volume,1,yes\nCoal,Coal\\tonnes,2,yes\n'),
    rates: await table('Rates', 'unit,process,rate\nEX1,Prestrip,1000\nLD1,Coal,500\n'),
    equipment: await table('Equipment', 'unit,class,calendar\nEX1,Digger,Site\nLD1,Loader,Site\n'),
    calendars: await table('Calendars', 'calendar,from,hours\nSite,2027-01-01,24\n'),
  };
  const id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  await until(() => !!q('[data-slot="scenario-tab"][data-part="equipment"]'));
  tab('equipment');
  if (!(await until(() => !!q('[data-slot="path-pad-text"] .cm-content')))) return { failed: ['EX1 opens on its path as text'] };

  // Offered, then a time that can't be read, then the path as it should be.
  put('process Prestrip\nS1\n');
  await until(() => state() === 'written');
  put('process Prestrip\nS1\ndead');
  document.execCommand('insertText', false, 'h');
  expect('a deadhead is offered as a line', await until(() => all('.cm-tooltip-autocomplete li').some((l) => /deadhead/.test(l.textContent ?? ''))), all('.cm-tooltip-autocomplete li').map((l) => l.textContent));
  put('process Prestrip\nS1\ndeadhead soon\nS3\nS2');
  await wait(1_500);
  expect("a time that can't be read is said on its line, and nothing is written", state() !== 'written' && /36 ?h/.test(said(2)), { state: state(), said: said(2) });
  await picture('1-not-a-time');
  put(PATH);
  expect('the path is written', await until(() => state() === 'written'), state());
  const stored = (await scheduleSetup(id)).tables.find((t) => t.part === 'paths');
  expect('its note is after it, as typed', text().includes('deadhead 36h    # walk to S3'), text());
  const kept = (column: string) => stored?.rows.filter((r) => r[stored.columns.findIndex((c) => c.name === 'unit')] === 'EX1').map((r) => r[stored.columns.findIndex((c) => c.name === column)] ?? '');
  expect('as a row of its own in the table, digging nothing', kept('deadhead')?.join('|') === '|36 h||' && kept('process')?.join('|') === 'Prestrip||Prestrip|Prestrip', { deadhead: kept('deadhead'), process: kept('process') });

  // Run: 100 h is 5 January at 04:00, 136 h the 6th at 16:00.
  q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
  // A run shows its output: back to the path.
  await until(() => q('[data-slot="schedule-gantt"]')?.dataset.deadheads === '1');
  tab('equipment');
  expect('the run says when it was walked beside the line', await until(() => /last run: 5 Jan 2027 04:00 to 6 Jan 2027 16:00/.test(said(2))), said(2));
  await picture('2-path');
  all<HTMLButtonElement>('[data-slot="unit-path-shown"] button').find((b) => b.textContent?.trim() === 'Table')?.click();
  expect('the table has it across its row, its time to type', (await until(() => all('[data-slot="unit-path-deadhead"]').length === 1)) && /36/.test(q<HTMLInputElement>('[data-slot="unit-path-deadhead-time"] input, input[data-slot="unit-path-deadhead-time"]')?.value ?? q('[data-slot="unit-path-deadhead-time"]')?.textContent ?? ''));
  all<HTMLButtonElement>('[data-slot="pit-shown"] button').find((b) => /line/i.test(b.textContent ?? ''))?.click();
  const keys = () => all('[data-slot="pit-line-key"]').map((k) => k.textContent?.trim());
  expect("the pit's key has the lines that dig, and not the deadhead's", await until(() => keys().length === 3 && !keys().some((k) => /line 2$/.test(k ?? ''))), keys());
  await picture('3-table');
  all<HTMLButtonElement>('[data-slot="unit-path-shown"] button').find((b) => b.textContent?.trim() === 'Text')?.click();

  // By the run: one deadhead, 36 h, and EX1's 300 h dug.
  const run = await scheduleResults(id);
  const hours = run?.unit_hours.find((u) => u.unit === 'EX1');
  expect('its hours are kept apart from those worked', run?.deadheads.length === 1 && hours?.deadhead === 36 && hours.worked === 300 && run.unit_hours.find((u) => u.unit === 'LD1')?.deadhead === 0, { deadheads: run?.deadheads, hours });
  tab('output');
  expect('a dashed bar of its own on the Gantt, and in its key', (await until(() => q('[data-slot="schedule-gantt"]')?.dataset.deadheads === '1')) && !!q('[data-slot="schedule-gantt-deadhead"]'));
  goToHour(118);
  await picture('4-gantt');
  tab('play');
  const ex1 = () => q('[data-slot="schedule-unit-hours"][data-unit="EX1"]');
  expect("at the date it's walking, its deadhead hours beside its share worked", (await until(() => /walking a deadhead/.test(ex1()?.textContent ?? ''))) && ex1()?.dataset.deadhead === '36', ex1()?.textContent);
  expect("Play's strip says so too", await until(() => /deadhead/.test(q('[data-slot="timeline-unit"][data-unit="EX1"]')?.textContent ?? '')), q('[data-slot="timeline-unit"][data-unit="EX1"]')?.textContent);
  await picture('5-units');
  return { ...results, failed };
}
