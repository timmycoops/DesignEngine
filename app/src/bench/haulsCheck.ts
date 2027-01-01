// `--hauls`: the Hauls page driven as Tim would (decision 0139, DH4), on a made-up strip mine: six strips of three blocks dug by
// two diggers, an out-of-pit dump and a dump strip in the void of each pit strip, all as solids, with a ramp up the endwall, a
// road along the top to the dump and one along the pit floor drawn as strings. Set up on a press from a string named, one undo;
// more roads named and one picked; speeds and the site's own times typed; run; every figure held against the engine's; the way each
// digger's load went on three days against its legs added up by hand, drawn on the pit beside; a typed time said; and the
// tab saying old. With `--pictures <folder>`, stills. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import { newProject, projectSummary, type ProjectSummary, runCommand, scheduleHaulRoute, scheduleHaulsBest, scheduleHaulsPage, scheduleSetup, undo, writePicture } from '../bridge';
import { haulRows, travelOf } from '../panels/haulSums';
import { showHaulOnPit, showHaulsSheet } from '../workspace/haulsSheet';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showPanel } from '../workspace/Workspace';
import { play } from '../viewport/schedulePlay';
import type { Viewport } from '../viewport/Viewport';
import { setValue } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const near = (a: number, b: number, within = 1) => Math.abs(a - b) <= within;
const WASTE = 'Scheduled\\Prestrip\\volume';
const COAL = 'Scheduled\\Coal\\tonnes';
const [STRIPS, BLOCKS, WIDE, LONG, DEEP] = [6, 3, 60, 200, 40];
/** 37 degrees: a metre up, this many back. */
const BACK = 1 / Math.tan((37 * Math.PI) / 180);
const EAST = 650_000;
const NORTH = 7_450_000;

/** A block between two levels, its long faces leaning back `lean` metres a metre up. */
const block = (x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, lean: number) => ({
  vertices: Array.from({ length: 8 }, (_, i) => [EAST + (i & 1 ? x1 : x0) - (i & 4 ? lean * (z1 - z0) : 0), NORTH + (i & 2 ? y1 : y0), i & 4 ? z1 : z0]),
  triangles: [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]],
});
const type = async (el: HTMLInputElement | null | undefined, words: string) => {
  if (!el) return false;
  el.focus();
  setValue(el, words, 'input');
  await wait(50);
  if (document.activeElement === el) el.blur();
  else el.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  return true;
};

export async function checkHauls(viewport: Viewport, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`hauls: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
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
  const page = () => q('[data-slot="hauls-page"]')?.dataset ?? ({} as DOMStringMap);
  const mark = () => q('[data-slot="scenario-tab"][data-part="hauls"]')?.textContent?.trim();
  const press = async (slot: string) => {
    await until(() => !!q(`[data-slot="${slot}"]:not(:disabled)`));
    q<HTMLButtonElement>(`[data-slot="${slot}"]`)?.click();
  };
  const box = (label: string) => q<HTMLInputElement>(`[data-slot="hauls-page"] input[aria-label="${label}"]`);
  const button = (within: string, words: string) => all<HTMLButtonElement>(`[data-slot="${within}"] button`).find((b) => b.textContent?.trim() === words);

  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const cells: { object: string; attribute: string; value: string }[] = [];
  const solid = async (layer: string, words: Record<string, string>, shape: ReturnType<typeof block>) => {
    const id = (await runCommand('solid.from_mesh', { name: Object.values(words).join(' '), layer, ...shape })).record.outputs[0].id;
    for (const [attribute, value] of Object.entries(words)) cells.push({ object: id, attribute, value });
  };
  const reserves = [`Strip,Block,${WASTE} (m3),${COAL} (t)`];
  for (let s = 0; s < STRIPS; s++)
    for (let b = 0; b < BLOCKS; b++) {
      await solid('Pit', { Strip: `S${s + 1}`, Block: `B${b + 1}` }, block(WIDE * s, WIDE * (s + 1), LONG * b, LONG * (b + 1), -DEEP, 0, 0));
      reserves.push(`S${s + 1},B${b + 1},${WIDE * LONG * DEEP},${WIDE * LONG * 4 * 1.4}`);
    }
  // The out-of-pit dump to the west, two lifts, and one in the void of each strip, room for it all at a swell of 1.25.
  const dumps = ['Strip,Lift,room (m3)'];
  const lift = async (strip: string, name: string, x0: number, x1: number, z0: number, z1: number) => {
    await solid('Dumps', { Strip: strip, Lift: name }, block(x0, x1, 0, LONG * BLOCKS, z0, z1, BACK));
    dumps.push(`${strip},${name},${(x1 - x0) * LONG * BLOCKS * (z1 - z0)}`);
  };
  await lift('Out', 'L1', -900, -400, 0, 10);
  await lift('Out', 'L2', -900, -400, 10, 20);
  for (let s = 0; s < STRIPS; s++) await lift(`S${s + 1}`, 'L1', WIDE * s, WIDE * (s + 1), -DEEP, -10);
  await runCommand('object.set_attributes', { cells });
  // A road along the pit floor past the north endwall, the ramp up from it at 8 %, and one over the top to the dump, which
  // climbs its second lift.
  const at = (points: number[][]) => points.map(([x, y, z]) => [EAST + x, NORTH + y, z]);
  const string = async (name: string, points: number[][]) => (await runCommand('string.create', { name, layer: 'Roads', points: at(points) })).record.outputs[0].id;
  await string('Pit floor', [[360, 640, -40], [0, 640, -40]]);
  await string('Endwall ramp', [[0, 640, -40], [-500, 640, 0]]);
  const top = await string('Dump road', [[-500, 640, 0], [-650, 640, 0], [-900, 640, 20]]);
  const dug = await table('Reserves', `${reserves.join('\n')}\n`);
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Strip' }, { name: 'Block' }] });
  const spoil = await table('Spoil', `${dumps.join('\n')}\n`);
  await runCommand('table.levels', { table: spoil, levels: [{ name: 'Strip' }, { name: 'Lift' }] });
  const parts = {
    processes: await table('Processes', `process,field,order,digs,truck load\nPrestrip,${WASTE},1,yes,waste\nCoal,${COAL},2,yes,\n`),
    rates: await table('Rates', 'unit,process,rate\nEX1,Prestrip,1300\nEX2,Prestrip,1300\nLD1,Coal,1500\n'),
    equipment: await table('Equipment', 'unit,calendar\nEX1,Site\nEX2,Site\nLD1,Site\n'),
    calendars: await table('Calendars', 'calendar,from,hours\nSite,2027-01-01,24\n'),
  };
  const more = {
    dumps: spoil,
    trucks: await table('Trucks', 'fleet,from,trucks,calendar,waste,coal\nUltra class,,20,Site,90,180\n'),
    tips: await table('Tips', 'process,where,dumps,pick,swell\nPrestrip,,,shortest,1.25\n'),
    releases: await table('Releases', 'dump,after\nstrip: S1-S6,strip: same\n'),
  };
  const id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await runCommand('schedule.set', { schedule: id, parts: more });
  await show(await projectSummary());
  viewport.fitView();
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'settings');
  await until(() => all('[data-slot="scenario-tab"]').length === 15);
  const tabs = all('[data-slot="scenario-tab"]').map((t) => t.dataset.part).join();
  expect('Hauls is a page between Dumps and Trucks', tabs.includes('dumps,hauls,trucks'), tabs);
  q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="hauls"]')?.click();
  expect('no roads yet: set up offered', await until(() => !!q('[data-slot="hauls-none"]') && !!box('The first road')));
  await picture('hauls-0-none');

  // Set up from a string named: both tables, made-up speeds, and the fleet's fixed minutes and factor, one undo.
  const road = 'Pit floor';
  setValue(box('The first road') as HTMLInputElement, road, 'input');
  await press('hauls-start');
  const speeds = () => all('[data-slot="hauls-speed"]').map((r) => r.dataset.cells).join(' ');
  const fleet = () => q('[data-slot="hauls-fleet"]')?.dataset.cells;
  expect('set up opens the speeds, with some to change', await until(() => page().sheet === 'speeds' && speeds() === '|0|32|40 |8|14|26 |-8|26|34' && fleet() === '4.5|0.85'), { sheet: page().sheet, speeds: speeds(), fleet: fleet() });
  await picture('hauls-1-speeds');
  await show(await undo());
  expect('one undo takes it all back', await until(() => !!q('[data-slot="hauls-none"]')) && !(await scheduleSetup(id)).parts.some((p) => ['roads', 'speeds'].includes(p.part) && p.id));
  await until(() => !!box('The first road'));
  setValue(box('The first road') as HTMLInputElement, road, 'input');
  await press('hauls-start');
  await until(() => fleet() === '4.5|0.85');
  await type(box('Ultra class: site factor'), '0.9');
  expect("the site factor typed is kept on the fleet", await until(() => fleet() === '4.5|0.9'), fleet());
  await press('hauls-add-speed');
  expect('+ Grade adds a steeper one', await until(() => speeds().endsWith('|10|14|26')), speeds());
  await type(box('loaded of speed 4'), '11');
  expect('a speed typed is kept', await until(() => speeds().endsWith('|10|11|26')), speeds());

  // The roads: one more by name, one picked in the view.
  showHaulsSheet('roads');
  const roads = () => all('[data-slot="hauls-road"]').map((r) => r.dataset.said).join('; ');
  expect('the road is as it is drawn', await until(() => roads() === '360 m, level'), roads());
  await type(box('Another road'), 'Dump road');
  expect('one that meets no other says so', await until(() => /^360 m, level, meets no other road; 400 m, 8.0 % at its steepest, meets no other road$/.test(roads())), roads());
  await type(box('Another road'), 'Endwall ramp');
  expect('the ramp between joins them', await until(() => roads() === '360 m, level, meets Endwall ramp; 400 m, 8.0 % at its steepest, meets Endwall ramp; 500 m, 8.0 % at its steepest, meets Dump road, Pit floor'), roads());
  await type(box('limit of road 1'), '30');
  expect('a limit typed is kept', await until(() => all('[data-slot="hauls-road"]')[0]?.dataset.cells === 'Pit floor|||30|'), all('[data-slot="hauls-road"]').map((r) => r.dataset.cells));
  await picture('hauls-2-roads');

  // Run, and the page against the engine's own figures.
  showHaulsSheet('result');
  expect('not run is said', await until(() => !!q('[data-slot="hauls-not-run"]')));
  const before = (await scheduleSetup(id)).logged;
  const runFrom = performance.now();
  q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
  for (let k = 0; k < 400 && (await scheduleSetup(id)).logged === before; k++) await wait(25);
  expect('run, its result shown', await until(() => q('[data-slot="hauls-result"]')?.dataset.old === 'no', 15_000), page());
  results.run_ms = Math.round(performance.now() - runFrom);
  const run = (await scheduleHaulsPage(id)).run;
  if (!run) return { ...results, failed: [...failed, 'no run'], checked: false };
  const waste = STRIPS * BLOCKS * WIDE * LONG * DEEP;
  const months = run.periods[0];
  const loads = months.loads.flat().reduce((a, x) => a + x, 0);
  expect('every BCM went in a truck of 90, by the roads', near(loads, waste / 90, 0.01) && near(run.worked, loads, 0.01) && run.typed === 0, { loads, worked: run.worked, typed: run.typed });
  results.run = { end: run.end, months: months.labels.length, units: run.units.length, loads: Math.round(loads) };
  expect('the bars drawn, one a month', await until(() => q('[data-slot="hauls-chart"]')?.dataset.periods === String(months.labels.length) && !!q('[data-slot="hauls-chart"] canvas')));

  // The way each digger's load went, against its legs by hand, and on the pit.
  const body = () => q('[data-slot="hauls-route-body"]')?.dataset ?? ({} as DOMStringMap);
  const days = Math.ceil(run.end_hour / 24);
  const ways: unknown[] = [];
  for (const unit of ['EX1', 'EX2'])
    for (const day of [0, Math.floor(days / 2), days - 1]) {
      setValue(q<HTMLSelectElement>('[data-slot="hauls-unit"]') as HTMLSelectElement, unit, 'change');
      setValue(q<HTMLInputElement>('[data-slot="hauls-day"]') as HTMLInputElement, String(day), 'input');
      const t0 = performance.now();
      const own = await scheduleHaulRoute(id, unit, Math.min(24 * day + 12, run.end_hour - 1e-3));
      const ms = Math.round(performance.now() - t0);
      const there = await until(() => body().unit === unit && body().at === own.at);
      const legs = all('[data-slot="hauls-leg"]').map((l) => (l.dataset.cells ?? '').split('|'));
      // (travel + 4.5) over 0.9, the travel each leg's minutes there and back.
      const hand = (legs.reduce((a, l) => a + Number(l[4]) + Number(l[5]), 0) + 4.5) / 0.9;
      const count = own.legs.length + own.back.length;
      const right = there && (own.at === '' || (legs.length === count && count > 2 && near(hand, own.cycle, 1e-6) && near((travelOf(own) + own.fixed) / own.factor, own.cycle, 1e-6)));
      const drawn = await until(() => viewport.routePoints === (own.at === '' ? 0 : own.legs.concat(own.back).reduce((a, l) => a + l.points.length, 0)));
      ways.push({ unit, day, dump: own.dump, legs: count, cycle: Number(own.cycle.toFixed(2)), hand: Number(hand.toFixed(2)), points: viewport.routePoints, ms });
      expect(`the pit is as it stood on day ${day + 1}`, await until(() => Math.floor((play.now.value as number) / 24) === day), play.now.value);
      expect(`the way ${unit}'s load went on day ${day + 1} adds up to its cycle and is drawn on the pit`, right && drawn, { ...body(), ...(ways[ways.length - 1] as object), legs });
      if (unit === 'EX1') await picture(`hauls-3-way-day-${day + 1}`);
    }
  results.ways = ways;
  expect('the pit is beside the page', !!q('[data-slot="schedule-stage"]'));
  setValue(q<HTMLInputElement>('[data-slot="hauls-day"]') as HTMLInputElement, '0', 'input');
  await until(() => body().drawn === 'yes');
  expect('the way is in view as the pit opens', await until(() => viewport.routeInView));
  viewport.frameBox([5000, 5000, 0], [5100, 5100, 10]);
  expect('and out of it once the view is moved off', !viewport.routeInView);
  await press('hauls-zoom');
  expect('Zoom to it brings it back', await until(() => viewport.routeInView));
  await picture('hauls-4-zoomed');
  await press('hauls-on-pit');
  expect('Hide the pit puts it away and takes the way off', await until(() => !q('[data-slot="schedule-stage"]') && viewport.routePoints === 0), viewport.routePoints);
  button('hauls-by-period', 'Climb')?.click();
  expect('climb by month drawn', await until(() => q('[data-slot="hauls-chart"]')?.dataset.what === 'climb' && !!q('[data-slot="hauls-chart"] canvas')));
  button('hauls-by-period', 'Table')?.click();
  await until(() => all('[data-slot="hauls-row"]').length > 0);
  const rows = all('[data-slot="hauls-row"]').map((r) => (r.dataset.cells ?? '').split('|').map(Number));
  const own = haulRows(months, null);
  expect("the months' rows are the engine's", rows.length === own.length && own.every((r, k) => near(rows[k][0], r.loads, 1e-6) && near(rows[k][1], r.minutes ?? 0, 1e-6) && near(rows[k][2], r.climb ?? 0, 1e-6) && near(rows[k][3], r.hours, 1e-6)), rows);
  await picture('hauls-5-table');
  showHaulOnPit(true);
  expect('and it comes back', await until(() => !!q('[data-slot="schedule-stage"]') && viewport.routePoints > 0));

  // Against the best: worked out on a press, never worse than the run, the engine's own figures, and kept from sheet to sheet.
  showHaulsSheet('best');
  const best = () => q('[data-slot="hauls-best"]')?.dataset ?? ({} as DOMStringMap);
  expect('the best is worked out only when asked', await until(() => best().state === 'none'), best());
  const bestFrom = performance.now();
  await press('hauls-best-work');
  expect('and is, over the whole run', await until(() => best().state === 'done' && best().over === 'whole', 20_000), { ...best(), page: q('[data-slot="hauls-page"]')?.textContent });
  results.best_ms = Math.round(performance.now() - bestFrom);
  const engine = await scheduleHaulsBest(id);
  const figures = () => (best().cells ?? '').split('|').map(Number);
  const agree = (s: { hours: number; least: number; floor: number }) => [s.hours, s.least, s.floor].every((x, k) => near(figures()[k], x, 1e-6));
  const took = months.hours.flat().reduce((a, x) => a + x, 0);
  expect("its truck hours are the run's, and the best no more", !!engine.whole && agree(engine.whole) && near(engine.whole.hours, took, 1e-3) && engine.whole.least <= engine.whole.hours + 1e-6 && engine.months.least <= engine.months.hours + 1e-6, { page: figures(), took, months: engine.months.least });
  const moved = all('[data-slot="hauls-best-move"]').map((r) => Number(r.dataset.cells?.split('|')[4]));
  expect('what it moves saves what it says', !!engine.whole && (engine.whole.more > 0 || near(moved.reduce((a, x) => a + x, 0), engine.whole.hours - engine.whole.least, 1e-3)), moved);
  results.best = { loads: engine.loads, hours: Math.round(took), least: Math.round(engine.whole?.least ?? 0), by_month: Math.round(engine.months.least), moves: moved.length };
  await picture('hauls-6-best');
  button('hauls-best', 'Each month alone')?.click();
  expect('each month alone has a row a month', await until(() => best().over === 'months' && agree(engine.months) && all('[data-slot="hauls-best-month"]').length === engine.labels.length), best());
  await picture('hauls-6-best-months');
  showHaulsSheet('result');
  await until(() => best().state === undefined);
  showHaulsSheet('best');
  expect('it is kept from sheet to sheet', await until(() => best().state === 'done'));
  showHaulsSheet('result');
  await until(() => viewport.routePoints > 0);

  // Changed since: a road moved is said on the tab and the page, until it's put back.
  expect('the tab ticks as run', mark() === 'Hauls✓', mark());
  await show((await runCommand('object.transform', { objects: [top], transform: { kind: 'move', by: [0, 15, 0] } })).summary);
  expect('a road moved is said, and the way taken off', await until(() => mark() === 'Haulsold' && /Dump road has changed since/.test(page().stale ?? '') && viewport.routePoints === 0), { mark: mark(), stale: page().stale, points: viewport.routePoints });
  await picture('hauls-6-old');
  await show(await undo());
  expect('undone, it is as run again', await until(() => mark() === 'Hauls✓' && page().stale === '' && viewport.routePoints > 0), { mark: mark(), stale: page().stale });

  // A typed time is used, and says so beside what the road would make it.
  await runCommand('schedule.set', { schedule: id, parts: { cycles: await table('Cycle times', 'unit,process,where,from,to,minutes\nEX1,Prestrip,,,,20\n') } });
  await runCommand('schedule.run', { schedule: id });
  await show(await projectSummary());
  setValue(q<HTMLSelectElement>('[data-slot="hauls-unit"]') as HTMLSelectElement, 'EX1', 'change');
  expect('a typed time says its row, and what the roads would make it', await until(() => /^Its 20\.0 minutes are typed, on row 1 of the cycle times\. By the roads it would be /.test(q('[data-slot="hauls-typed"]')?.textContent ?? '')), q('[data-slot="hauls-route"]')?.textContent);
  await picture('hauls-7-typed');
  q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="processes"]')?.click();
  expect('another page takes the way off the pit', await until(() => viewport.routePoints === 0 && !q('[data-slot="schedule-stage"]')));

  if (failed.length) results.failed = failed;
  results.checked = failed.length === 0;
  return results;
}
