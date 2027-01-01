// `--costs`: the Costs page driven as Tim would (decision 0139, DH5), on a made-up pit of 40 strips, each 90,000 BCM and 10,000 t:
// a digger at 1,000 BCM an hour, a loader at 500 t, trucks of 90 BCM and 200 t. The waste of the first ten goes to a dump outside the
// pit on an 18 minute cycle, the rest inside on 12, all of it swelling by a quarter. Set up on a press, one undo; the rates
// typed; run; every figure held against the engine's and one worked by hand; a second rate for ten strips costed with no run;
// and a change said as old. With `--pictures <folder>`, stills. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import { newProject, projectSummary, type ProjectSummary, runCommand, scheduleCostsPage, scheduleSetup, undo, writePicture } from '../bridge';
import { costRows } from '../panels/costSums';
import type { Viewport } from '../viewport/Viewport';
import { showCostsSheet } from '../workspace/costsSheet';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showPanel } from '../workspace/Workspace';
import { setValue } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const near = (a: number, b: number, within = 0.01) => Math.abs(a - b) <= within;
const [STRIPS, OUTSIDE] = [40, 10];
/** What each cost comes to by hand, in the order a new table has them: 9,000 and 1,000 truck hours, 3,600 and 800 unit hours, 3.6 M BCM
 * and 4.5 M m³ tipped. */
const RATES = ['460', '300', '1500', '400', '0.75', '0.2'];
const BY_HAND: Record<string, number> = { 'Truck haul, waste': 4_140_000, 'Truck haul, coal': 300_000, Digger: 5_400_000, Loader: 320_000, 'Drill and blast': 2_700_000, 'Dozers on the dump': 900_000 };
const TOTAL = 13_760_000;
const type = async (el: HTMLInputElement | null | undefined, words: string) => {
  if (!el) return false;
  el.focus();
  setValue(el, words, 'input');
  await wait(50);
  if (document.activeElement === el) el.blur();
  else el.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  return true;
};

export async function checkCosts(viewport: Viewport, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`costs: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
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
  const page = () => q('[data-slot="costs-page"]')?.dataset ?? ({} as DOMStringMap);
  const press = async (slot: string) => {
    await until(() => !!q(`[data-slot="${slot}"]:not(:disabled)`));
    q<HTMLButtonElement>(`[data-slot="${slot}"]`)?.click();
  };
  const box = (label: string) => q<HTMLInputElement>(`[data-slot="costs-page"] input[aria-label="${label}"]`);
  const button = (within: string, words: string) => all<HTMLButtonElement>(`[data-slot="${within}"] button`).find((b) => b.textContent?.trim() === words);
  const rates = () => all('[data-slot="costs-rate"]').map((r) => (r.dataset.cells ?? '').split('|'));

  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const strips = Array.from({ length: STRIPS }, (_, k) => `S${k + 1},B1,90000,10000`);
  const dug = await table('Reserves', `Strip,Block,waste (bcm),coal (t)\n${strips.join('\n')}\n`);
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Strip' }, { name: 'Block' }] });
  const spoil = await table('Spoil', 'Dump,room (m3)\nOutside,2000000\nInside,5000000\n');
  await runCommand('table.levels', { table: spoil, levels: [{ name: 'Dump' }] });
  const parts = {
    processes: await table('Processes', 'process,field,order,digs,truck load\nPrestrip,waste,1,yes,waste\nCoal,coal,2,yes,coal\n'),
    rates: await table('Rates', 'unit,process,rate\nEX1,Prestrip,1000\nLD1,Coal,500\n'),
    equipment: await table('Equipment', 'unit,class,calendar\nEX1,Digger,Site\nLD1,Loader,Site\n'),
    calendars: await table('Calendars', 'calendar,from,hours\nSite,2027-01-01,24\n'),
  };
  const more = {
    dumps: spoil,
    trucks: await table('Trucks', 'fleet,from,trucks,calendar,waste,coal\nUltra class,,8,,90,200\n'),
    cycles: await table('Cycle times', `unit,process,where,from,to,minutes\n,Prestrip,strip: S1-S${OUTSIDE},,,18\n,Prestrip,,,,12\n,Coal,,,,30\n`),
    tips: await table('Tips', `process,where,dumps,pick,swell\nPrestrip,strip: S1-S${OUTSIDE},dump: Outside,,1.25\nPrestrip,,dump: Inside,,1.25\n`),
  };
  const id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await runCommand('schedule.set', { schedule: id, parts: more });
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'settings');
  await until(() => all('[data-slot="scenario-tab"]').length === 15);
  const tabs = all('[data-slot="scenario-tab"]').map((t) => t.dataset.part).join();
  expect('Costs is a page of Results, after Output', tabs.includes('play,output,costs,blend'), tabs);
  q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="costs"]')?.click();
  expect('no costs yet: set up offered', await until(() => !!q('[data-slot="costs-none"]')));
  await picture('costs-0-none');

  // Set up: a line for each thing the scenario has, no rate made up, and one undo.
  await press('costs-start');
  const names = () => rates().map((r) => r[0]).join('; ');
  expect('set up opens the rates, a line a thing it has and none of them priced', await until(() => page().sheet === 'rates' && names() === Object.keys(BY_HAND).join('; ')) && rates().every((r) => r[5] === ''), rates());
  await picture('costs-1-set-up');
  await show(await undo());
  expect('one undo takes it back', await until(() => !!q('[data-slot="costs-none"]')) && !(await scheduleSetup(id)).parts.some((p) => p.part === 'costs' && p.id));
  await press('costs-start');
  await until(() => rates().length === RATES.length);
  for (const [k, rate] of RATES.entries()) {
    await type(box(`rate of cost ${k + 1}`), rate);
    expect(`rate ${k + 1} typed is kept`, await until(() => rates()[k]?.[5] === rate), rates()[k]);
  }
  showCostsSheet('result');
  expect('not run is said', await until(() => (q('[data-slot="costs-page"]')?.textContent ?? '').includes('Run it to see what it costs.')), q('[data-slot="costs-page"]')?.textContent);

  // Run, and the page against the engine and the hand.
  const before = (await scheduleSetup(id)).logged;
  q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
  for (let k = 0; k < 400 && (await scheduleSetup(id)).logged === before; k++) await wait(25);
  expect('run from here stays here, and is costed', await until(() => near(Number(page().total), TOTAL), 15_000), page());
  const own = await scheduleCostsPage(id);
  const run = own.run;
  if (!run) return { ...results, failed: [...failed, 'no run'], checked: false };
  const shown = Object.fromEntries(all('[data-slot="costs-line"]').map((r) => [r.dataset.cost ?? '', Number(r.dataset.total)]));
  expect('each cost is what it is by hand', Object.entries(BY_HAND).every(([name, x]) => near(shown[name], x)) && Object.keys(shown).length === 6, shown);
  const s = q('[data-slot="costs-shares"]')?.dataset;
  expect('hauling and dumping is 38.8 % of it, and 80.4 % with loading', near(Number(s?.moving), 5_340_000 / TOTAL, 1e-9) && near(Number(s?.loaded), 11_060_000 / TOTAL, 1e-9), s);
  // It opens with the whole and the share (0149), then how hauling goes over the run.
  const lead = q('[data-slot="costs-lead"]')?.dataset.lead ?? '';
  expect('it opens with what the run costs, and how much of it is hauling and dumping', lead.startsWith(`The run costs $${(TOTAL / 1e6).toFixed(1)} M: $`) && lead.includes(' Hauling and dumping is 39 % of it, and hauling '), lead);
  const dumps = all('[data-slot="costs-dump"]').map((r) => r.dataset.cells);
  const outside = own.run?.dumps.find((d) => d.dump === 'Outside');
  expect('the dumps told apart: 18 minutes and $1.53 a BCM outside', dumps.length === 2 && !!outside && near(outside.bcm, 900_000) && near(outside.minutes ?? 0, 18, 1e-6) && near(outside.haul, 1_380_000), dumps);
  expect('a bar a month drawn', await until(() => q('[data-slot="costs-chart"]')?.dataset.periods === String(run.periods[0].labels.length) && !!q('[data-slot="costs-chart"] canvas')));
  results.run = { end: run.end, months: run.periods[0].labels.length, total: Math.round(run.total), dumps: dumps.length };
  await picture('costs-2-result');
  button('costs-by-period', 'All of it')?.click();
  expect('the whole cost by month drawn', await until(() => q('[data-slot="costs-chart"]')?.dataset.what === 'total'));
  button('costs-by-period', 'Table')?.click();
  await until(() => all('[data-slot="costs-row"]').length > 0);
  const cells = all('[data-slot="costs-row"]').map((r) => (r.dataset.cells ?? '').split('|').map(Number));
  const months = costRows(run.periods[0]);
  expect("the months' rows are the engine's and add up to the run", cells.length === months.length && months.every((r, k) => near(cells[k][0], r.total) && near(cells[k][3], r.haul ?? 0)) && near(cells.reduce((a, r) => a + r[0], 0), TOTAL), cells);
  await picture('costs-3-table');

  // A second rate of a cost, for ten strips: costed as it's typed, with no run.
  showCostsSheet('rates');
  await until(() => rates().length === 6);
  expect('each rate says what it was for', all('[data-slot="costs-rate"]')[0]?.dataset.said === '9,000 truck hours, $4.14 M', all('[data-slot="costs-rate"]').map((r) => r.dataset.said));
  const logged = (await scheduleSetup(id)).logged;
  all<HTMLButtonElement>('[data-slot="costs-add-rate"]')[4]?.click();
  await until(() => rates().length === 7);
  await type(box('where of cost 5'), `strip: S1-S${OUTSIDE}`);
  await until(() => rates()[4]?.[4] === `strip: S1-S${OUTSIDE}`);
  await type(box('rate of cost 5'), '1');
  const t0 = performance.now();
  expect('ten strips at $1 cost $225,000 more, with no run', (await until(() => near(Number(page().total), TOTAL + 225_000))) && page().stale === '', { page: page(), rates: rates() });
  results.recosted_ms = Math.round(performance.now() - t0);
  expect('the run is the one it was', (await scheduleCostsPage(id)).run?.end === run.end && (await scheduleSetup(id)).logged >= logged);
  await type(box('Another cost'), 'Graders');
  expect('one that fits nothing says so', await until(() => rates().length === 8));
  await type(box('who of cost 8'), 'Grader');
  expect('and is marked on its row', await until(() => all('[data-slot="costs-rate"]')[7]?.dataset.said === 'fits nothing in the run'), all('[data-slot="costs-rate"]').map((r) => r.dataset.said));
  await picture('costs-4-rates');
  all<HTMLButtonElement>('[data-slot="costs-remove-rate"]')[7]?.click();
  expect('a rate taken out goes', await until(() => rates().length === 7));

  // Changed since: a cycle time is, a rate isn't.
  showCostsSheet('result');
  await until(() => !!q('[data-slot="costs-money"]'));
  await show((await runCommand('table.set_rows', { table: more.cycles, columns: ['unit', 'process', 'where', 'from', 'to', 'minutes'], rows: [['', 'Prestrip', '', '', '', '10'], ['', 'Coal', '', '', '', '30']] })).summary);
  expect('a cycle time changed is said, the costs still the run\'s', await until(() => /Cycle times has changed since/.test(page().stale ?? '')) && near(Number(page().total), TOTAL + 225_000), page());
  await picture('costs-5-old');
  await show(await undo());
  expect('undone, it is as run again', await until(() => page().stale === ''), page());

  if (failed.length) results.failed = failed;
  results.checked = failed.length === 0;
  return results;
}
