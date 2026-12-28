// `--trucks`: the Trucks page driven as Tim would (decision 0136, TH2), on a made-up pit of two pits, 96 blocks, three waste
// diggers, two draglines and two coal loaders, 7 to 8 trucks to keep a waste digger busy. First with no trucks: set up on a
// press, one undo; the fleet's calendar and loads, what each process loads, and the cycle times typed; blocks with none
// stopping the limit, put right on their own row. Run with the limit off, then on; the steady number found, used and run,
// against the engine's own; shared evenly; a fewest number of trucks; and what's old said on the tab. With
// `--pictures <folder>`, stills. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import * as echarts from 'echarts/core';
import { newProject, projectSummary, type ProjectSummary, runCommand, scheduleNoLimit, scheduleResults, scheduleSetup, scheduleSteadyTrucks, scheduleTrucksPage, undo, writePicture } from '../bridge';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showTrucksSheet } from '../workspace/trucksSheet';
import { showPanel } from '../workspace/Workspace';
import type { Viewport } from '../viewport/Viewport';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const COAL = 'Scheduled\\Coal\\tonnes';
const WASTE = 'Scheduled\\Prestrip\\volume';
const DRAG = 'Scheduled\\Dragline\\volume';

/** Blocks much alike, further to haul from strip to strip; the sums are the same every time. */
const reserves = () => {
  const lines = [`Pit,Strip,Block,Seam,${WASTE} (m3),${DRAG} (m3),${COAL} (t),haul (min)`];
  for (const [pit, first, more] of [['North', 17, 0.8], ['South', 19, 1]] as const)
    for (let s = 1; s <= 6; s++)
      for (let b = 1; b <= 8; b++) {
        const about = (k: number) => 0.9 + (0.2 * ((s * 7 + b * k + pit.length) % 11)) / 10;
        lines.push([pit, `${pit[0]}${s}`, `B${b}`, 'U', Math.round(155_000 * (1 + 0.05 * (s - 1)) * about(3)), Math.round(260_000 * about(5)), Math.round(88_000 * about(8)), (first + more * s + 10 * (about(4) - 1)).toFixed(1)].join());
      }
  return `${lines.join('\n')}\n`;
};
const type = async (el: HTMLInputElement | null | undefined, words: string) => {
  if (!el) return false;
  el.focus();
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(el, words);
  el.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(50);
  if (document.activeElement === el) el.blur();
  else el.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  return true;
};
const choose = (el: HTMLSelectElement | null | undefined, value: string) => {
  if (!el) return false;
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(el, value);
  el.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
};

export async function checkTrucks(viewport: Viewport, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`trucks: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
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
  const page = () => q('[data-slot="trucks-page"]')?.dataset ?? ({} as DOMStringMap);
  const result = () => q('[data-slot="trucks-result"]')?.dataset ?? ({} as DOMStringMap);
  const steady = () => q('[data-slot="trucks-steady-body"]')?.dataset ?? ({} as DOMStringMap);
  const mark = () => q('[data-slot="scenario-tab"][data-part="trucks"]')?.textContent?.trim();
  const choice = (slot: string, words: string) => all<HTMLButtonElement>(`[data-slot="${slot}"] button`).find((b) => b.textContent?.trim() === words);
  const press = async (slot: string) => {
    await until(() => !!q(`[data-slot="${slot}"]:not(:disabled)`));
    q<HTMLButtonElement>(`[data-slot="${slot}"]`)?.click();
  };
  const loader = (unit: string) => q(`[data-slot="trucks-loader"][data-unit="${unit}"]`);
  const cycle = (row: number) => q(`[data-slot="trucks-cycle"][data-row="${row}"]`);
  const cycles = () => all('[data-slot="trucks-cycle"]');
  let id = '';
  /** The page as the engine has it now: its reading follows an edit by a moment. */
  const kept = async () => {
    await wait(150);
    for (let k = 0; k < 60; k++) {
      const p = await scheduleTrucksPage(id);
      if (page().read === (p.read ? 'yes' : 'no') && Number(page().missing) === p.missing.reduce((a, m) => a + m.blocks, 0)) break;
      await wait(50);
    }
    await wait(150);
  };
  const ran = async () => {
    const before = (await scheduleSetup(id)).logged;
    q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
    for (let k = 0; k < 400 && (await scheduleSetup(id)).logged === before; k++) await wait(25);
    await until(() => page().changed === '' && result().old === 'no');
  };

  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const dug = await table('Reserves', reserves());
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Pit' }, { name: 'Strip' }, { name: 'Block' }, { name: 'Seam' }] });
  const parts = {
    processes: await table('Processes', `process,field,order,digs\nPrestrip,${WASTE},1,yes\nDragline,${DRAG},2,yes\nCoal,${COAL},3,yes\n`),
    rates: await table('Rates', 'unit,process,where,rate\nEX1,Prestrip,pit: North,1900\nEX2,Prestrip,pit: South,1900\nEX3,Prestrip,pit: South,1700\nDL1,Dragline,pit: North,3000\nDL2,Dragline,pit: South,3000\nLD1,Coal,pit: North,1300\nLD2,Coal,pit: South,1300\n'),
    equipment: await table('Equipment', `unit,calendar\n${['EX1', 'EX2', 'EX3', 'DL1', 'DL2', 'LD1', 'LD2'].map((u) => `${u},Pit roster`).join('\n')}\n`),
    calendars: await table('Site calendar', 'calendar,from,hours,availability,utilisation\nPit roster,2027-01-01,24,85,80\nTrucks,2027-01-01,24,87,82\n'),
  };
  id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'settings');
  await until(() => all('[data-slot="scenario-tab"]').length === 11);
  const tabs = all('[data-slot="scenario-tab"]').map((t) => t.dataset.part).join();
  expect('Trucks is a tab after Rates', tabs.includes('rates,trucks,dependencies'), tabs);
  q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="trucks"]')?.click();
  expect('no trucks yet: set up offered', await until(() => !!q('[data-slot="trucks-none"]')));
  await picture('trucks-0-none');

  // Set up: both tables and the first fleet, one undo.
  await press('trucks-start');
  expect('set up opens Fleets with a fleet to fill in', await until(() => page().sheet === 'fleets' && all('[data-slot="trucks-fleet"]').length === 1));
  await show(await undo());
  expect('one undo takes it all back', await until(() => !!q('[data-slot="trucks-none"]')));
  await press('trucks-start');
  await until(() => all('[data-slot="trucks-fleet"]').length === 1);
  const name = () => q('[data-slot="trucks-fleet-name"]')?.dataset;
  expect('it starts on the calendar named for trucks', q<HTMLSelectElement>('[data-slot="trucks-calendar"]')?.value === 'Trucks', q<HTMLSelectElement>('[data-slot="trucks-calendar"]')?.value);
  await type(q('[data-slot="trucks-waste"] input'), '90');
  await wait(300);
  await type(q('[data-slot="trucks-coal"] input'), '180');
  await wait(300);
  await type(q('[data-slot="trucks-fleet-name"] input'), 'Ultra class');
  expect('its name kept', await until(() => name()?.name === 'Ultra class'), name());
  await type(q('[data-slot="trucks-date"] input'), '28');
  expect('28 from the start', await until(() => name()?.set === ':28'), name()?.set);

  // What each process loads, and a time a pit for coal; the coal of the South left out.
  showTrucksSheet('cycles');
  await until(() => all('[data-slot="trucks-load"]').length === 3);
  choose(q('[data-slot="trucks-load"][data-process="Prestrip"] select'), 'waste');
  await until(() => q('[data-slot="trucks-load"][data-process="Prestrip"]')?.dataset.load === 'waste');
  choose(q('[data-slot="trucks-load"][data-process="Coal"] select'), 'coal');
  await until(() => q('[data-slot="trucks-load"][data-process="Coal"]')?.dataset.load === 'coal');
  await press('trucks-add-cycle');
  await until(() => cycles().length === 1);
  choose(cycle(1)?.querySelectorAll('select')[1], 'Prestrip');
  await until(() => !!cycle(1)?.dataset.cells?.startsWith('|Prestrip|'));
  await type(cycle(1)?.querySelectorAll('input')[3], 'haul');
  await until(() => !!cycle(1)?.dataset.cells?.endsWith('|haul'));
  await press('trucks-add-cycle');
  await until(() => cycles().length === 2);
  choose(cycle(2)?.querySelectorAll('select')[1], 'Coal');
  await until(() => !!cycle(2)?.dataset.cells?.startsWith('|Coal|'));
  await type(cycle(2)?.querySelectorAll('input')[0], 'pit: North');
  await until(() => !!cycle(2)?.dataset.cells?.includes('pit: North'));
  await type(cycle(2)?.querySelectorAll('input')[3], '22');
  await until(() => !!cycle(2)?.dataset.cells?.endsWith('|22'));
  await kept();
  const own = await scheduleTrucksPage(id);
  expect('each row says what it fits, as the engine has it', cycles().map((r) => r.dataset.blocks).join() === own.rows.map((r) => r.blocks).join() && own.rows.map((r) => r.blocks).join() === '96,48', { shown: cycles().map((r) => r.dataset.blocks), own: own.rows });
  expect('the 48 South coal blocks have a row of their own', await until(() => q('[data-slot="trucks-no-time"]')?.dataset.blocks === '48'), own.missing.map((m) => [m.process, m.blocks]));

  // Run with the limit off: it runs, uncounted; with it on it can't.
  showTrucksSheet('result');
  await ran();
  expect('with the limit off it runs, its trucks not counted', await until(() => !!q('[data-slot="trucks-not-counted"]')), q('[data-slot="trucks-page"]')?.textContent?.slice(0, 300));
  await picture('trucks-1-not-counted');
  choice('trucks-limit', 'On')?.click();
  expect("on, it says why it can't run", await until(() => /48 blocks/.test(q('[data-slot="trucks-stops"]')?.textContent ?? '')), q('[data-slot="trucks-stops"]')?.textContent);
  expect('its tab says one to fix, Run off', /1/.test(mark() ?? '') && !!q<HTMLButtonElement>('[data-slot="schedule-run"]')?.disabled, mark());
  showTrucksSheet('cycles');
  await until(() => !!q('[data-slot="trucks-no-time"] input'));
  await picture('trucks-2-cycle-times');
  await type(q('[data-slot="trucks-no-time"] input'), '26');
  expect('typed on their own row, every block has a time', await until(() => cycles().length === 3 && !q('[data-slot="trucks-no-time"]') && !q('[data-slot="trucks-stops"]')), cycles().map((r) => r.dataset.cells));
  choice('trucks-limit', 'Off')?.click();
  await until(() => page().limit === 'off');

  // The limit off, counted.
  showTrucksSheet('result');
  await ran();
  await until(() => result().limited === 'no');
  const off = await scheduleResults(id);
  expect('with the limit off, the most and the fewest wanted are said', /swings from/.test(result().lead ?? '') && result().end === off?.end, result().lead);
  await picture('trucks-3-no-limit');

  // On, with 28.
  choice('trucks-limit', 'On')?.click();
  expect('changed since the run is said, and the tab says old', await until(() => page().changed === 'the limit is on' && /old/.test(mark() ?? '')), { changed: page().changed, mark: mark() });
  await ran();
  const free = await scheduleNoLimit(id);
  await until(() => result().free === free.end);
  const on = await scheduleResults(id);
  expect('held steady at 28, against no limit', result().steady === '28' && result().free === free.end && result().end === on?.end && /With a steady 28 trucks/.test(result().lead ?? ''), result());
  expect('no limit is the run with it off', free.end === off?.end, [free.end, off?.end]);
  choice('trucks-by-period', 'Table')?.click();
  await until(() => all('[data-slot="trucks-row"]').length > 0);
  const month = on?.periods.find((p) => p.what === 'by month');
  const rows = all('[data-slot="trucks-row"]').map((r) => (r.dataset.cells ?? '').split('|').map(Number));
  const near = (a: number, b: number) => Math.abs(a - b) < 1e-6;
  expect("the table is the engine's, month by month", !!month?.trucks && rows.length === month.labels.length && rows.every(([wanted, there, used, short, hours, of], k) => near(wanted, month.trucks?.wanted[0][k] ?? 0) && near(there, 28) && near(used + short, wanted) && near(hours, month.trucks?.used[0][k] ?? 0) && near(of, month.trucks?.there[0][k] ?? 0)), rows.slice(0, 2));
  await picture('trucks-4-table');
  choice('trucks-by-period', 'Chart')?.click();
  await until(() => !!q('[data-slot="trucks-chart"] canvas'));
  const chart = echarts.getInstanceByDom(q('[data-slot="trucks-chart"]') as HTMLElement);
  expect('the chart: a bar a month and the line of how many there are', ((chart?.getOption()?.series as { data: unknown[] }[]) ?? []).map((s) => s.data.length).join() === `${rows.length},${rows.length},${rows.length * 2}`);
  expect("each digger's hours come to its operating hours", all('[data-slot="trucks-unit-hours"]').every((b, u) => near((b.dataset.hours ?? '').split('|').map(Number).reduce((a, x) => a + x, 0), (month?.operating[u] ?? []).reduce((a, x) => a + x, 0))));
  expect('coal so far is drawn against no limit', !!q('[data-slot="trucks-coal-chart"] canvas') && /In the first 6 months/.test(q('[data-slot="trucks-six"]')?.textContent ?? ''), q('[data-slot="trucks-six"]')?.textContent);

  // The steady number.
  const t0 = performance.now();
  showTrucksSheet('fleets');
  await until(() => steady().busy === 'no' && steady().old === 'no' && (q('[data-slot="trucks-steady-chart"]')?.dataset.points ?? '').split(',').every((n) => Number(n) > 0), 30_000);
  results.steady_ms = Math.round(performance.now() - t0);
  const [soonest, evenly] = [await scheduleSteadyTrucks(id, 'Ultra class', 'soonest', [3], [28]), await scheduleSteadyTrucks(id, 'Ultra class', 'evenly', [3], [28])];
  const n = soonest.fewest[0].trucks;
  results.fewest = { soonest: n, evenly: evenly.fewest[0].trucks, busiest: soonest.busiest };
  expect("the fewest held steady is the engine's", steady().fewest === String(n) && steady().share === 'soonest', { shown: steady().fewest, own: n });
  const keep = all('[data-slot="trucks-loader"]').map((r) => [r.dataset.unit, Number(r.dataset.trucks)] as const);
  results.keep_busy = Object.fromEntries(keep.map(([u, k]) => [u, Math.round(k * 10) / 10]));
  expect('7 to 8 trucks keep a waste digger busy', keep.filter(([u]) => u?.startsWith('EX')).every(([, k]) => k >= 6.5 && k <= 8.5), results.keep_busy);
  await picture('trucks-5-fleets');
  await press('trucks-use');
  expect('used, it is the fleet set', await until(() => name()?.set === `:${n}` && /fleet you have set/.test(q('[data-slot="trucks-steady-body"]')?.textContent ?? '')), name()?.set);
  showTrucksSheet('result');
  await ran();
  await until(() => result().free !== '');
  const held = await scheduleResults(id);
  expect(`run on ${n}, it ends as the number was found to`, result().steady === String(n) && held?.end === soonest.tried.find((t) => t.trucks === n)?.finish, { end: held?.end, found: soonest.tried.find((t) => t.trucks === n) });
  await picture('trucks-6-steady');

  // Shared evenly, and a fewest number of trucks.
  showTrucksSheet('fleets');
  await until(() => !!choice('trucks-share', 'All evenly'));
  choice('trucks-share', 'All evenly')?.click();
  expect('shared evenly is changed since the run', await until(() => steady().share === 'evenly' && page().changed === 'trucks go to all the waste diggers evenly'), page().changed);
  await until(() => steady().busy === 'no' && steady().old === 'no', 30_000);
  expect('and its own fewest shown', steady().fewest === String(evenly.fewest[0].trucks ?? ''), { shown: steady().fewest, own: evenly.fewest });
  showTrucksSheet('result');
  await ran();
  await until(() => result().free !== '');
  results.evenly_end = result().end;
  await picture('trucks-7-evenly');
  await runCommand('schedule.set', { schedule: id, truck_share: 'soonest' });
  await show(await projectSummary());
  showTrucksSheet('fleets');
  await until(() => !!loader('EX3')?.querySelector('input'));
  await type(loader('EX3')?.querySelector('input'), '4');
  expect("EX3's fewest kept", await until(() => loader('EX3')?.dataset.fewest === '4'), loader('EX3')?.dataset);
  choose(loader('EX3')?.querySelectorAll('select')[1], '3');
  expect("EX3's place in line kept", await until(() => loader('EX3')?.dataset.place === '3'), loader('EX3')?.dataset);
  await press('trucks-add-date');
  expect('another date, a year on', await until(() => name()?.set === `:${n},2028-01-01:${n}`), name()?.set);
  await until(() => steady().busy === 'no' && steady().old === 'no', 30_000);
  await picture('trucks-8-dates');
  q('[data-slot="trucks-loaders"]')?.scrollIntoView({ block: 'end' });
  await picture('trucks-9-loaders');

  if (failed.length) results.failed = failed;
  results.checked = failed.length === 0;
  return results;
}
