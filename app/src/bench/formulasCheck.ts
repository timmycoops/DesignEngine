// `--formulas <project.zdp>`: a table's formulas typed as Tim would (Table calculations plan, TC1; decision 0150). The
// project (the demo pit saved by testdata/synthetic/workflow_demo.py) is opened at the Base table's Grid, and from
// + Calculated: a revenue a line, a cost whose rate is looked up in a plain table, a margin reading both, a word from a test; each put on, saved formulas
// opened again as the line typed; the total's figures against the grid's own stored columns added up here; a strip and a
// row shown how they were worked out; a running margin best row first, from the example that starts one, its last row the
// whole margin whatever the grid filters to (TC2, decision 0151); two that would read each other refused by name; and all of it undone.
// Then a scenario on the table, run, and its dates and digger ticked in From the schedule: on the grid as its output has them, and moved
// by a run again with the grid left as it was (TC3, decision 0152). Then the grid split by month against the Schedule side's own months,
// a month shown how it was worked out, and the run's output opened as a table, a formula on it there after a run again (TC4, decision 0153). With
// Then a measure written on the table's Measures sheet (TC6, decision 0156): the whole table's figure, every month of it on Output and on
// Play against the run's own waste and coal, a line of it along the months, and a case judged by it. With
// `--pictures <folder>`, the window at each stage.
import { EditorView } from '@codemirror/view';
import type { DockviewApi } from 'dockview-react';
import { calcCheck, openProject, type ProjectSummary, projectSummary, runCommand, scheduleCases, scheduleResults, scheduleSetup, tableChart, tableGrid, undo, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { focusPart, openSchedule } from '../workspace/scheduleSide';
import { setCasesLook } from '../workspace/casesSheet';
import { openItem } from '../workspace/tablesSide';
import { showPanel } from '../workspace/Workspace';
import { tablePart } from './tablePart';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
type Show = (summary: ProjectSummary) => Promise<void> | undefined;

async function until<T>(get: () => T | null | undefined | false, ms = 15_000): Promise<T | null> {
  for (let k = 0; k < ms / 100; k++) {
    const got = get();
    if (got) return got;
    await wait(100);
  }
  return null;
}

const setValue = (el: HTMLInputElement, value: string) => {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(el, value);
  el.dispatchEvent(new Event('input', { bubbles: true }));
};

const COAL = 'ROM\\Coal\\tonnes';
const WASTE = 'ROM\\Waste\\volume';

export async function checkFormulas(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`formulas: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };
  const picture = async (name: string) => {
    if (!viewport) return;
    await wait(500);
    log(`formulas: ${await writePicture(name, await windowPicture(viewport))}`);
  };
  const rateNow = async () => {
    const t = (await scheduleSetup(scenarioNow)).tables.find((x) => x.part === 'rates');
    return t?.rows[0]?.[t.columns.findIndex((c) => c.name === 'rate')] ?? '';
  };
  let scenarioNow = '';
  const api = dock();
  if (!api) return { error: 'no dock' };
  const summary = await openProject(path);
  await show(summary);
  const base = summary.objects.find((o) => o.kind === 'table' && o.name === 'Reserves Base');
  if (!base) return { error: 'the project holds no Reserves Base' };
  showPanel(api, 'case');
  openItem('case', base.id);
  (await until(() => tablePart(base.id, '[data-slot="view-grid"]'), 30_000))?.click();
  const q = <T extends HTMLElement = HTMLElement>(sel: string) => tablePart<T>(base.id, sel);
  const form = () => q('[data-slot="calculated-editor"]');
  const button = (says: RegExp) => [...(form()?.querySelectorAll('button') ?? [])].find((b) => says.test(b.textContent ?? ''));
  const script = () => EditorView.findFromDOM(form()!)!;
  const type = (words: string) => script().dispatch({ changes: { from: 0, to: script().state.doc.length, insert: words }, userEvent: 'input.paste' });
  const problems = () => form()?.querySelector('[data-slot="calculated-problems"]')?.textContent ?? '';
  const head = (name: string) => [...document.querySelectorAll<HTMLElement>('th[data-col]')].find((h) => h.dataset.col === name);

  /** Types a new formula and puts it on the table. */
  const put = async (name: string, line: string, by?: RegExp) => {
    (await until(() => [...(q('[data-slot="add-column"]')?.querySelectorAll('button') ?? [])].find((b) => /Calculated/.test(b.textContent ?? ''))))?.click();
    if (!(await until(form))) return 'the editor did not open';
    setValue(form()!.querySelector<HTMLInputElement>('input[aria-label="The calculated column\'s name"]')!, name);
    type(line);
    await wait(900);
    if (by) button(by)?.click();
    await wait(900);
    if (problems()) return problems();
    await picture(`formulas-${name}`);
    button(/Put on the table/)?.click();
    return (await until(() => !form() && head(name), 20_000)) ? null : `${name} was not put on`;
  };

  expect('revenue, a line', (await put('revenue', `row["${COAL.replaceAll('\\', '\\\\')}"] * 104 / 1000`, /^Sum$/)) === null, problems());
  await runCommand('table.import', { name: 'Costs', csv: 'what,rate\nwaste,7.2\ncoal,30\n' });
  expect('cost, its rate looked up in a plain table', (await put('cost', `row["${WASTE.replaceAll('\\', '\\\\')}"] * lookup("Costs", "rate", what="waste") / 1000`, /^Sum$/)) === null, problems());
  expect('margin reads both by name', (await put('margin', 'row.revenue - row.cost', /^Sum$/)) === null, problems());
  expect('a word is found by trying it', (await put('pays', '"yes" if row.margin > 0 else "no"')) === null, problems());

  // The total against the run's own columns; the margin of every strip its own revenue less its cost.
  const g = await tableGrid({ of: 'table', table: base.id }, { group: ['pit', 'strip'], open: [['Pit']], columns: [COAL, WASTE, 'revenue', 'cost', 'margin', 'pays'] });
  const off = g.rows.filter((r) => r.kind !== 'leaf').reduce((w, r) => {
    const [coal, waste, , , margin] = r.cells as (number | null)[];
    const want = ((coal ?? 0) * 104 - (waste ?? 0) * 7.2) / 1000;
    return Math.max(w, Math.abs((margin ?? NaN) - want) / Math.max(1, Math.abs(want)));
  }, 0);
  expect("every strip's margin and the total's are its own coal and waste's (to 1 part in 1e9)", g.rows.length > 2 && off < 1e-9 && g.said.length === 0, { rows: g.rows.length, off, said: g.said });

  // Opened again from its head: the line as it was typed.
  const open = async (name: string) => {
    head(name)?.querySelector<HTMLElement>('button, [role="button"]')?.click();
    return until(() => form() && script().state.doc.toString());
  };
  await picture('formulas-grid');
  const again = await open('margin');
  expect('opened again it is the line typed', again === 'row.revenue - row.cost', { again });

  // How a group, then a row, was worked out.
  for (const [kind, what] of [['group', 'a group'], ['leaf', 'a row']] as const) {
    // A level opened at a time, each waited for: a second press would close it.
    for (let k = 0; kind === 'leaf' && k < 8 && !q('tr[data-row="leaf"]'); k++) {
      const shut = [...(q('[data-slot="reserves-grid"]')?.querySelectorAll<HTMLElement>('tr[data-row="group"] button[aria-label^="Open "]') ?? [])];
      const rows = [...(q('[data-slot="reserves-grid"]')?.querySelectorAll('tr') ?? [])].length;
      shut[0]?.click();
      await until(() => [...(q('[data-slot="reserves-grid"]')?.querySelectorAll('tr') ?? [])].length !== rows, 3_000);
    }
    const row = await until(() => q(`tr[data-row="${kind}"]`));
    row?.click();
    await wait(400);
    button(/worked out/)?.click();
    const trace = await until(() => form()?.querySelector('[data-slot="calculated-trace"]')?.textContent);
    expect(`how ${what} was worked out`, !!trace && /margin = /.test(trace) && (kind === 'group' ? /worked out on each of [\d,]+ rows, then added up/.test(trace) : /ƒ revenue/.test(trace) && /ƒ cost/.test(trace)), { trace });
    await picture(`formulas-worked-${kind}`);
  }
  form()?.querySelector<HTMLElement>('button[aria-label="Close the calculated column"]')?.click();

  // Other rows: each example starts a formula that checks clean; then a running margin, best row first.
  await until(() => !form());
  (await until(() => [...(q('[data-slot="add-column"]')?.querySelectorAll('button') ?? [])].find((b) => /Calculated/.test(b.textContent ?? ''))))?.click();
  await until(form);
  const examples = () => [...(form()?.querySelectorAll<HTMLElement>('[data-slot="calculated-examples"] button') ?? [])];
  const tried: string[] = [];
  for (let k = 0; k < examples().length; k++) {
    examples()[k].click();
    await wait(1_200);
    tried.push(`${script().state.doc.toString()}${problems() ? ` ${problems()}` : ''}`);
  }
  expect('every example starts a formula with nothing wrong', tried.length === 5 && tried.every((t) => /^[^ ]*.*rows\(.*\)$/.test(t)), { tried });
  await picture('formulas-examples');
  form()?.querySelector<HTMLElement>('button[aria-label="Close the calculated column"]')?.click();
  await until(() => !form());
  expect('a running margin, best row first', (await put('so_far', 'rows(by="margin down", upto=True).total("margin")', /^Last row$/)) === null, problems());
  const flat = (when?: Record<string, string>) => tableGrid({ of: 'table', table: base.id }, { when, group: [], columns: ['margin', 'so_far'], limit: 5_000 });
  const all = (await flat()).rows;
  const leaves = all.filter((r) => r.kind === 'leaf').map((r) => r.cells as number[]);
  const best = leaves.map(([m]) => m).sort((a, b) => b - a);
  const least = leaves.filter(([m]) => m === best[best.length - 1]).map(([, s]) => s);
  const whole = (all[0].cells as number[])[0];
  const top = leaves.find(([m]) => m === best[0])?.[1] ?? NaN;
  expect('the best row starts it and the worst ends it at the whole margin (to 1 part in 1e9)', leaves.length > 100 && Math.abs(top - best[0]) < 1e-6 && least.some((s) => Math.abs(s - whole) < 1e-9 * Math.max(1, Math.abs(whole))), { rows: leaves.length, top, best: best[0], least, whole });
  const some = (await flat({ strip: '1' })).rows.filter((r) => r.kind === 'leaf').map((r) => r.cells as number[]);
  const before = new Set(leaves.map(([m, s]) => `${m}|${s}`));
  expect('a filter takes rows away and changes no number', some.length > 0 && some.length < leaves.length && some.every(([m, s]) => before.has(`${m}|${s}`)), { rows: some.length });
  await open('so_far');
  q('tr[data-row="leaf"]')?.click();
  await wait(400);
  button(/worked out/)?.click();
  const which = await until(() => form()?.querySelector('[data-slot="calculated-trace"]')?.textContent);
  expect('a cell says which rows it read', !!which && /rows by margin down, up to this row \(\d+ rows?\): total margin/.test(which), { which });
  await picture('formulas-other-rows');
  form()?.querySelector<HTMLElement>('button[aria-label="Close the calculated column"]')?.click();

  // Revenue made to read margin: each reads the other.
  await until(() => !form());
  await open('revenue');
  type('row.margin + row.cost');
  const ring = await until(() => problems(), 5_000);
  const now = (await tableGrid({ of: 'table', table: base.id }, { columns: [], limit: 1 })).every.find((c) => c.name === 'revenue')?.calculated;
  const asked = ring || !now ? null : await calcCheck(base.id, { ...now, script: 'row.margin + row.cost' }, 'revenue').then((c) => c.problems, (e) => String(e));
  expect('two that would read each other are refused, both named', !!ring && /read each other/.test(ring) && /margin/.test(ring) && /revenue/.test(ring), { ring, asked });
  await picture('formulas-ring');
  form()?.querySelector<HTMLElement>('button[aria-label="Close the calculated column"]')?.click();

  for (let k = 0; k < 6; k++) await undo();
  const left = (await tableGrid({ of: 'table', table: base.id }, { columns: [], limit: 1 })).every.filter((c) => c.kind === 'calculated').map((c) => c.name);
  expect('undone, they are off the table', !left.some((n) => ['revenue', 'cost', 'margin', 'pays', 'so_far'].includes(n)), { left });

  // The grid forgets them too, and shows the table as it is.
  await show(await projectSummary());
  expect('undone, the grid shows the table without them', !!(await until(() => !head('revenue') && !head('so_far') && !/has no column/.test(document.body.textContent ?? ''), 10_000)), { revenue: !!head('revenue') });

  // From the schedule: a scenario of one digger and one loader on this table.
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const rates = await table('LOM rates', 'unit,process,rate\nEX1,Waste dig,2000\nLD1,Coal dig,1000\n');
  const scenario = (await runCommand('schedule.new', {
    name: 'LOM',
    table: base.id,
    processes: await table('LOM processes', `process,field,order,digs\nWaste dig,${WASTE},1,yes\nCoal dig,${COAL},2,yes\n`),
    rates,
    equipment: await table('LOM equipment', 'unit,calendar\nEX1,Site\nLD1,Site\n'),
    calendars: await table('LOM calendar', 'calendar,from,hours\nSite,2027-01-01,24\n'),
  })).record.outputs.find((o) => o.name === 'LOM')!.id;
  scenarioNow = scenario;
  const first = await runCommand('schedule.run', { schedule: scenario });
  await show(await projectSummary());
  const sheet = () => q('[data-slot="from-schedule"]');
  (await until(() => [...(q('[data-slot="add-column"]')?.querySelectorAll('button') ?? [])].find((b) => /From the schedule/.test(b.textContent ?? ''))))?.click();
  const ticks = await until(() => (sheet()?.querySelectorAll('[role="checkbox"]').length ?? 0) === 10 && sheet());
  expect('the form lists the scenario run and its processes', !!ticks && /run \d+/.test(ticks.querySelector('[data-slot="from-schedule-run"]')?.textContent ?? ''), { said: sheet()?.textContent, ran: first.record.status });
  for (const what of ['Coal dig, Start', 'Coal dig, Finish', 'Coal dig, Digger', 'Coal dig, Done']) sheet()?.querySelector<HTMLElement>(`[role="checkbox"][aria-label="${what}"]`)?.click();
  await wait(300);
  await picture('formulas-from-the-schedule');
  [...(sheet()?.querySelectorAll('button') ?? [])].find((b) => /Put 4 columns on/.test(b.textContent ?? ''))?.click();
  const NAMES = ['coal_dig_start', 'coal_dig_finish', 'coal_dig_digger', 'coal_dig_done'];
  expect('four columns go on', !!(await until(() => !sheet() && NAMES.every((n) => head(n)), 20_000)), { said: sheet()?.textContent });
  // The whole table's row against the run's own output: the coal dug, from its first start to its last finish.
  const whole4 = async () => (await tableGrid({ of: 'table', table: base.id }, { group: [], columns: [COAL, ...NAMES], limit: 1 })).rows[0].cells;
  const out = (await projectSummary()).objects.find((o) => o.kind === 'table' && o.name === 'LOM output')!;
  const ran = async () => {
    const r = (await tableGrid({ of: 'table', table: out.id }, { when: { Process: 'Coal dig' }, group: [], columns: ['Start', 'Finish', 'Done\\Coal dig'], limit: 5_000 })).rows.filter((x) => x.kind === 'leaf').map((x) => x.cells);
    return { start: r.map((c) => String(c[0])).sort()[0], finish: r.map((c) => String(c[1])).sort().at(-1), done: r.reduce((w, c) => w + Number(c[2]), 0) };
  };
  const matches = (c: unknown[], o: { start?: string; finish?: string; done: number }) => c[1] === o.start && c[2] === o.finish && c[3] === 'LD1' && Math.abs(Number(c[4]) - o.done) < 1e-9 * o.done;
  const [c1, o1] = [await whole4(), await ran()];
  expect("the table's dates, digger and coal are the run's own (to 1 part in 1e9)", matches(c1, o1), { cells: c1, run: o1 });
  await picture('formulas-dates');
  // Run again at twice the rate: nothing on the grid is touched, and it shows the new run.
  const shows = () => q('[data-slot="reserves-grid"]')?.textContent ?? '';
  const then = String(c1[2]);
  const had = shows().includes(then);
  await runCommand('table.set_rows', { table: rates, columns: ['unit', 'process', 'rate'], rows: [['EX1', 'Waste dig', '4000'], ['LD1', 'Coal dig', '2000']] });
  await runCommand('schedule.run', { schedule: scenario });
  await show(await projectSummary());
  const [c2, o2] = [await whole4(), await ran()];
  const moved = await until(() => shows().includes(String(c2[2])) && !shows().includes(then), 10_000);
  expect('run again, the grid on screen moves to the new dates by itself', had && !!moved && c2[2] !== c1[2] && matches(c2, o2), { then, now: c2[2], had });
  await picture('formulas-run-again');

  // By month, as picked on the side: each month's coal and waste against the Schedule side's own, and all of them the whole.
  const pick = (sel: HTMLSelectElement | null, value: string) => {
    if (!sel) return;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(sel, value);
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const months = () => [...(q('[data-slot="reserves-grid"]')?.querySelectorAll<HTMLElement>('tr[data-row="group"]') ?? [])].filter((r) => /^\d{4}-\d{2}$/.test(r.dataset.path ?? ''));
  pick(q<HTMLSelectElement>('[data-slot="when-dug"] select'), 'month');
  await until(() => months().length > 0, 20_000);
  const by = { scenario, every: 'month' as const };
  const split = await tableGrid({ of: 'table', table: base.id }, { group: [], columns: [COAL, WASTE], by });
  const view = (await scheduleResults(scenario))!;
  const theirs = view.periods.find((p) => p.what === 'by month')!;
  const process = (name: string) => theirs.done[view.processes.findIndex((p) => p.name === name)];
  const [coals, wastes] = [process('Coal dig'), process('Waste dig')];
  const apart = theirs.labels.reduce((w, label, k) => {
    const mine = split.rows.find((r) => r.depth === 1 && r.label === label)?.cells ?? [];
    return Math.max(w, Math.abs(Number(mine[0] ?? 0) - coals[k]) / Math.max(1, coals[k]), Math.abs(Number(mine[1] ?? 0) - wastes[k]) / Math.max(1, wastes[k]));
  }, 0);
  const monthsSum = split.rows.filter((r) => r.depth === 1).reduce((w, r) => w + Number(r.cells[0]), 0);
  const tableSum = Number(split.rows[0].cells[0]);
  expect("by month, the coal and waste are the Schedule side's own (to 1 part in 1e6) and add to the whole (1e9)", months().length >= theirs.labels.length && apart < 1e-6 && Math.abs(monthsSum - tableSum) < 1e-9 * tableSum, { months: months().length, labels: theirs.labels.length, apart, monthsSum, tableSum, said: split.said, shown: months()[0]?.textContent });
  await picture('formulas-by-month');
  months()[0]?.click();
  await open('coal_dig_done');
  button(/worked out/)?.click();
  const inMonth = await until(() => form()?.querySelector('[data-slot="calculated-trace"]')?.textContent);
  expect('a month is shown how it was worked out', !!inMonth && /[A-Z][a-z]{2} 20\d\d/.test(form()?.textContent ?? ''), { inMonth });
  await picture('formulas-month-worked');
  form()?.querySelector<HTMLElement>('button[aria-label="Close the calculated column"]')?.click();

  // The run's output as a table of its own, from the Output page; a formula on it is there after the next run.
  await runCommand('table.calculate', { table: out.id, column: { name: 'load_cost', unit: '$k', script: 'row["Done\\\\Coal dig"] * 30 / 1000', rule: { by: 'sum' } } });
  await show(await projectSummary());
  openSchedule(scenario);
  focusPart(scenario, 'results');
  (await until(() => document.querySelector<HTMLElement>('[data-slot="schedule-result"][data-what="output"]'), 20_000))?.click();
  const costHead = () => [...document.querySelectorAll<HTMLElement>('th[data-col="load_cost"]')].find((h) => h.offsetParent !== null);
  (await until(() => tablePart(out.id, '[data-slot="view-grid"]'), 20_000))?.click();
  expect('the output opens as a table with its formula', !!(await until(costHead, 20_000)), { shown: document.querySelector('[data-slot="tables-item-view"]')?.textContent?.slice(0, 200) });
  const cost = async () => Number((await tableGrid({ of: 'table', table: out.id }, { group: [], columns: ['load_cost'], limit: 1 })).rows[0].cells[0]);
  const costBefore = await cost();
  await runCommand('table.set_rows', { table: rates, columns: ['unit', 'process', 'rate'], rows: [['EX1', 'Waste dig', '3000'], ['LD1', 'Coal dig', '1500']] });
  await runCommand('schedule.run', { schedule: scenario });
  await show(await projectSummary());
  await wait(1_500);
  const costAfter = await cost();
  expect('run again, its formula is still there and worked out again', !!costHead() && costBefore > 0 && Math.abs(costAfter - costBefore) < 1e-9 * costBefore, { costBefore, costAfter });
  await picture('formulas-output-table');

  const older = async () => (await scheduleSetup(scenario)).check.filter((l) => l.part === 'table' && !l.ok).map((l) => l.said);
  const olderBefore = await older();
  // A measure, written once on the table: waste over coal, by the table's own fields.
  openItem('case', base.id);
  const onAnalyse = async (slot: string) => {
    (await until(() => q('[data-ribbon-tab="analyse"]'), 15_000))?.click();
    (await until(() => q(`[data-slot="${slot}"]`)))?.click();
  };
  await onAnalyse('analyse-measures');
  const list = () => q('[data-slot="measures-sheet"]');
  (await until(() => q('[data-slot="measures-add"]')))?.click();
  await until(() => list()?.querySelector('[data-slot="calculated-editor"]'));
  setValue(form()!.querySelector<HTMLInputElement>('input[aria-label="The calculated column\'s name"]')!, 'waste_coal');
  setValue(form()!.querySelector<HTMLInputElement>('input[aria-label="Its unit"]')!, 'BCM/t');
  type(`row["${WASTE.replaceAll('\\', '\\\\')}"] / row["${COAL.replaceAll('\\', '\\\\')}"]`);
  await wait(900);
  button(/worked out/)?.click();
  const worked = await until(() => form()?.querySelector('[data-slot="calculated-trace"]')?.textContent);
  await picture('formulas-measure-written');
  button(/Put on the table/)?.click();
  const line = await until(() => list()?.querySelector<HTMLElement>('[data-slot="measures-row"][data-name="waste_coal"]'), 20_000);
  const all2 = (await tableGrid({ of: 'table', table: base.id }, { group: ['strip'], columns: [COAL, WASTE, 'waste_coal'] })).rows;
  const ratioOff = all2.filter((r) => r.kind !== 'leaf').reduce((w, r) => Math.max(w, Math.abs(Number(r.cells[2]) - Number(r.cells[1]) / Number(r.cells[0]))), 0);
  expect('a measure is listed with the whole table worked on the totals, and every strip its own (to 1e-9)', !!line && Math.abs(Number(line.dataset.whole) - Number(all2[0].cells[1]) / Number(all2[0].cells[0])) < 1e-9 && all2.length > 2 && ratioOff < 1e-9 && /on the whole table/i.test(worked ?? ''), { whole: line?.dataset.whole, ratioOff, worked });
  await picture('formulas-measures');

  const olderAfter = await older();
  expect("a measure put on doesn't make the run old", olderBefore.length === 0 && olderAfter.length === 0, { olderBefore, olderAfter });

  // Along the months its run dug them, drawn from the chart's own pickers.
  await onAnalyse('analyse-open');
  pick(await until(() => q<HTMLSelectElement>('[data-slot="chart-field"]')), 'waste_coal');
  await wait(300);
  pick(q<HTMLSelectElement>('[data-slot="chart-along"]'), 'dug:month');
  await wait(300);
  pick(q<HTMLSelectElement>('[data-slot="chart-by"]'), '');
  const run3 = (await scheduleResults(scenario))!;
  const byMonth = run3.periods.find((p) => p.what === 'by month')!;
  const did = (name: string, k: number) => byMonth.done[run3.processes.findIndex((p) => p.name === name)][k];
  const wants = byMonth.labels.map((_, k) => (did('Coal dig', k) > 0 ? did('Waste dig', k) / did('Coal dig', k) : null));
  const drew = await until(() => (Number(q('[data-slot="chart-canvas"]')?.dataset.marks) === byMonth.labels.length ? q('[data-slot="analyse-chart"]') : null), 10_000);
  const marks = (await tableChart(base.id, { id: '0'.repeat(32), name: 'Chart', kind: 'bars', fields: ['waste_coal'], period: { scenario, every: 'month' } })).series[0].marks.map((m) => m.value);
  const agree = (mine: (number | null)[]) => mine.length === wants.length && wants.every((w, k) => (w === null ? mine[k] === null : Math.abs((mine[k] ?? Number.NaN) - w) < 1e-6 * Math.max(1, w)));
  expect("drawn by month, each bar the run's own waste over coal (to 1 part in 1e6)", !!drew && agree(marks), { marks, wants, bars: q('[data-slot="chart-canvas"]')?.dataset.marks, said: q('[data-slot="chart-error"]')?.textContent });
  await picture('formulas-measure-by-month');

  // The Output page and Play read it, in place of the strip ratio worked out there.
  await show(await projectSummary());
  openSchedule(scenario);
  focusPart(scenario, 'results');
  const page = (sel: string) => [...document.querySelectorAll<HTMLElement>(sel)].filter((e) => e.offsetParent !== null);
  const period = document.querySelector<HTMLElement>('[data-slot="schedule-results"]');
  const figure = await until(() => page('[data-slot="output-measure"][data-name="waste_coal"]')[0], 20_000);
  const shownMonths = (await until(() => (page('[data-slot="schedule-period-measure"]').length > 0 ? page('[data-slot="schedule-period-measure"]') : null)))?.map((e) => (e.dataset.value ? Number(e.dataset.value) : null)) ?? [];
  const wholeRun = run3.processes.find((p) => p.name === 'Waste dig')!.done / run3.processes.find((p) => p.name === 'Coal dig')!.done;
  expect("Output opens with it and has it every period, the strip ratio gone", !!figure && Math.abs(Number(figure.dataset.whole) - wholeRun) < 1e-6 * wholeRun && shownMonths.length > 0 && !/strip ratio/i.test(document.querySelector('[data-slot="schedule-results"]')?.textContent ?? ''), { whole: figure?.dataset.whole, wholeRun, shownMonths, pick: period?.dataset.pick });
  expect('and nothing there says the run is old', !(await until(() => page('[data-slot="schedule-older"]')[0], 1_000)) && !document.body.innerText.includes('Out of date'));
  await picture('formulas-measure-output');
  focusPart(scenario, 'play');
  const card2 = await until(() => page('[data-slot="schedule-period-card"] [data-slot="schedule-period-measure"][data-name="waste_coal"]')[0], 30_000);
  expect('Play has it for the period at the date', !!card2 && !page('[data-slot="schedule-strip-ratio"]').length, { value: card2?.dataset.value });
  await picture('formulas-measure-play');

  // A case judged by it, over its first twelve months.
  const made = async (part: string, columns: string[], rows: string[][]) => {
    await runCommand('schedule.make_part', { schedule: scenario, part });
    const t = (await scheduleSetup(scenario)).tables.find((x) => x.part === part)!;
    await runCommand('table.set_rows', { table: t.id, columns, rows });
  };
  await made('cases', ['case', 'change', 'part', 'where', 'column', 'how', 'to'], [['Slower coal', '', 'rates', 'unit: LD1', 'rate', 'by %', '-50']]);
  await runCommand('schedule.run_cases', { schedule: scenario });
  await show(await projectSummary());
  focusPart(scenario, 'cases');
  setCasesLook({ sheet: 'cases', measure: 'own:waste_coal' });
  const ranCases = await scheduleCases(scenario);
  const early = (r: { measures: { own: { name: string; value: number | null }[] } | null } | null) => r?.measures?.own.find((o) => o.name === 'waste_coal')?.value ?? null;
  const [b0, c0] = [early(ranCases.base), early(ranCases.cases[0]?.run ?? null)];
  const cellsNow = await until(() => (page('[data-slot="cases-row"] [data-measure="own:waste_coal"]').length === 2 ? page('[data-slot="cases-row"] [data-measure="own:waste_coal"]') : null), 20_000);
  expect('a case is judged by it in place of the strip ratio', b0 !== null && c0 !== null && !!cellsNow && Math.abs(Number(cellsNow[0].dataset.value) - b0) < 1e-9 && Math.abs(Number(cellsNow[1].dataset.value) - c0) < 1e-9 && !page('[data-slot="cases-row"] [data-measure="ratio"]').length, { b0, c0, said: page('[data-slot="cases-lead"]')[0]?.dataset.lead });
  await picture('formulas-measure-cases');

  // A rate by formula, as set on the unit (TC5, decision 0155): EX1 twice as fast on every block but the first of its rows.
  openSchedule(scenario);
  focusPart(scenario, 'equipment');
  const unit = (sel: string) => document.querySelector<HTMLElement>(`[data-slot="schedule-unit-card"][data-unit="EX1"] ${sel}`);
  (await until(() => document.querySelector<HTMLElement>('[data-slot="schedule-unit"][data-unit="EX1"]')))?.click();
  (await until(() => [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-unit-card"][data-unit="EX1"] [role="tab"]')].find((b) => /Processes/.test(b.textContent ?? ''))))?.click();
  const proc = (sel: string) => unit(`[data-slot="schedule-process"][data-process="Waste dig"] ${sel}`);
  const ways = async (words: string) => [...((await until(() => proc('[data-slot="rate-way"]')))?.querySelectorAll('button') ?? [])].find((b) => b.textContent === words)?.click();
  const card = () => document.querySelector<HTMLElement>('[data-slot="cell-formula"]');
  const said = (slot: string) => card()?.querySelector(`[data-slot="cell-formula-${slot}"]`)?.textContent ?? '';
  const typeIn = (words: string) => {
    const v = EditorView.findFromDOM(card()!)!;
    v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: words }, userEvent: 'input.paste' });
  };
  const finishOf = async () => Number((await scheduleResults(scenario))!.end_hour);
  const was = await rateNow();
  await ways('By formula');
  const opened = !!(await until(card));
  typeIn('row.wrong_name * 2');
  const wrong = await until(() => said('refused'));
  typeIn('3000 if row["ROM\\\\Waste\\\\volume"] > 0 else 1500');
  const gives = await until(() => said('gives'));
  await picture('formulas-rate-card');
  expect('By formula opens the card, refuses a name the table has not, and says what it gives on the first block of each level', opened && /wrong_name/.test(wrong ?? '') && /^On the first block of .*strip.* 3,000/.test(gives ?? ''), { wrong, gives });
  card()?.querySelector<HTMLElement>('[data-slot="cell-formula-keep"]')?.click();
  await until(async () => (await rateNow()).startsWith('='));
  const kept = await rateNow();
  const under = await until(() => proc('[data-slot="number-gives"] [data-slot="cell-formula-gives"]')?.textContent);
  expect('kept, it is the cell and the unit says what it gives', was === '3000' && kept.startsWith('=3000 if') && !card() && /3,000/.test(under ?? '') && proc('[data-slot="rate-way"]')?.dataset.way === 'formula', { was, kept, under });
  await picture('formulas-rate-kept');
  const revision = async () => (await projectSummary()).objects.find((o) => o.id === out.id)?.revision ?? 0;
  const [asTyped, runWas] = [await finishOf(), await revision()];
  await runCommand('schedule.run', { schedule: scenario });
  const [byFormula, runNow] = [await finishOf(), await revision()];
  expect('run, a formula that gives the rate typed finishes the same hour', runNow > runWas && Math.abs(byFormula - asTyped) < 1e-9, { asTyped, byFormula, runWas, runNow });

  // Typing = in a cell opens the same card, and Esc leaves the cell as it was.
  await show(await projectSummary());
  const box = await until(() => proc('[data-number$="|rate"] input') as HTMLInputElement | null);
  if (box) setValue(box, '=1');
  const byTyping = !!(await until(card));
  card()?.querySelector<HTMLElement>('button[aria-label="Close the formula"]')?.click();
  await wait(400);
  expect('typing = in the cell opens it too, and closed it writes nothing', byTyping && !card() && (await rateNow()) === kept && box?.value === kept, { byTyping, now: await rateNow(), box: box?.value });

  // Typed again, then by date: the same rate twice, the second from March.
  await ways('Typed');
  await until(async () => !(await rateNow()).startsWith('='));
  const typed = await rateNow();
  await ways('By date');
  (await until(() => [...(unit('[data-slot="schedule-process"][data-process="Waste dig"]')?.querySelectorAll<HTMLElement>('[data-slot="setup-add"]') ?? [])].find((b) => /Date/.test(b.textContent ?? ''))))?.click();
  const unread = await until(() => proc('[data-slot="schedule-process-unread"]')?.textContent);
  await picture('formulas-rate-by-date');
  expect('typed again it is one number, left empty where there was none; a date added says it waits for its day', !typed.startsWith('=') && /Type the day/.test(unread ?? ''), { typed, unread });
  return { ...results, failures };
}
