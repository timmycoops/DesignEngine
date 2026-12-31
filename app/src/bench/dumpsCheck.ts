// `--dumps`: the Dumps page driven as Tim would (decision 0139, DH2), on a made-up strip mine: eight strips of three blocks
// dug by two diggers, an out-of-pit dump, and a dump strip in the void of each pit strip, two lifts each with faces at 37
// degrees, all as solids. The table of dumps picked and set up on a press, one undo; a line's swell typed; each dump strip
// released by the pit strip of its name, and a lag; run; every figure held against the engine's own; where a digger could
// tip on a day; and the tab saying old. Then played: the dumps there and their levels against the loads by hand, clicks
// passing over a dump not begun, and the frame rate. With `--pictures <folder>`, stills. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import { newProject, projectSummary, type ProjectSummary, runCommand, scheduleDumpChoices, scheduleDumpRise, scheduleDumpsPage, scheduleSetup, snapRay, undo, type Vec3, writePicture } from '../bridge';
import { showDumpsSheet } from '../workspace/dumpsSheet';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showPanel } from '../workspace/Workspace';
import type { Viewport } from '../viewport/Viewport';
import { frames, setValue } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const near = (a: number, b: number, within = 1) => Math.abs(a - b) <= within;
const WASTE = 'Scheduled\\Prestrip\\volume';
const COAL = 'Scheduled\\Coal\\tonnes';
const [STRIPS, BLOCKS, WIDE, LONG, DEEP] = [8, 3, 60, 200, 40];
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

export async function checkDumps(viewport: Viewport, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`dumps: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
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
  const page = () => q('[data-slot="dumps-page"]')?.dataset ?? ({} as DOMStringMap);
  const result = () => q('[data-slot="dumps-result"]')?.dataset ?? ({} as DOMStringMap);
  const said = () => q('[data-slot="dumps-room-said"]')?.dataset ?? ({} as DOMStringMap);
  const mark = () => q('[data-slot="scenario-tab"][data-part="dumps"]')?.textContent?.trim();
  const press = async (slot: string) => {
    await until(() => !!q(`[data-slot="${slot}"]:not(:disabled)`));
    q<HTMLButtonElement>(`[data-slot="${slot}"]`)?.click();
  };
  const box = (slot: string, label: string) => q<HTMLInputElement>(`[data-slot="${slot}"] input[aria-label="${label}"]`);

  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const cells: { object: string; attribute: string; value: string }[] = [];
  const solid = async (layer: string, words: Record<string, string>, shape: ReturnType<typeof block>) => {
    const id = (await runCommand('solid.from_mesh', { name: Object.values(words).join(' '), layer, ...shape })).record.outputs[0].id;
    for (const [attribute, value] of Object.entries(words)) cells.push({ object: id, attribute, value });
    return id;
  };
  // The pit: 60 m strips to the east, 40 m of waste over 4 m of coal.
  const reserves = [`Strip,Block,${WASTE} (m3),${COAL} (t)`];
  for (let s = 0; s < STRIPS; s++)
    for (let b = 0; b < BLOCKS; b++) {
      await solid('Pit', { Strip: `S${s + 1}`, Block: `B${b + 1}` }, block(WIDE * s, WIDE * (s + 1), LONG * b, LONG * (b + 1), -DEEP, 0, 0));
      reserves.push(`S${s + 1},B${b + 1},${WIDE * LONG * DEEP},${WIDE * LONG * 4 * 1.4}`);
    }
  // The dumps: one out of the pit, and one in the void of each strip.
  const dumps = ['Strip,Lift,room (m3)'];
  const dumpIds: Record<string, string> = {};
  const lift = async (strip: string, name: string, x0: number, x1: number, z0: number, z1: number) => {
    dumpIds[`${strip} ${name}`] = await solid('Dumps', { Strip: strip, Lift: name }, block(x0, x1, 0, LONG * BLOCKS, z0, z1, BACK));
    dumps.push(`${strip},${name},${(x1 - x0) * LONG * BLOCKS * (z1 - z0)}`);
  };
  await lift('Out', 'L1', -420, -180, 0, 20);
  await lift('Out', 'L2', -420, -180, 20, 40);
  for (let s = 0; s < STRIPS; s++) {
    await lift(`S${s + 1}`, 'L1', WIDE * s, WIDE * (s + 1), -DEEP, -10);
    // The second lift stands on the first, its faces the same slope.
    await lift(`S${s + 1}`, 'L2', WIDE * s - 30 * BACK, WIDE * (s + 1) - 30 * BACK, -10, 25);
  }
  await runCommand('object.set_attributes', { cells });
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
  const hauled = {
    trucks: await table('Trucks', 'fleet,from,trucks,calendar,waste,coal\nUltra class,,20,Site,90,180\n'),
    cycles: await table('Cycle times', 'unit,process,where,dump,from,to,minutes\n,Prestrip,,strip: Out,,,32\n,Prestrip,,,,,18\n'),
  };
  const id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await runCommand('schedule.set', { schedule: id, parts: hauled });
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'settings');
  await until(() => all('[data-slot="scenario-tab"]').length === 15);
  const tabs = all('[data-slot="scenario-tab"]').map((t) => t.dataset.part).join();
  expect('Dumps is the first page of Haulage', tabs.includes('groups,dumps,hauls,trucks,play'), tabs);
  q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="dumps"]')?.click();
  expect('no dumps yet: set up offered', await until(() => !!q('[data-slot="dumps-none"]')));
  await picture('dumps-0-none');

  // Set up: the table picked, both of its own made, a line sending any waste to any dump, one undo.
  setValue(q<HTMLSelectElement>('[data-slot="dumps-pick"]'), spoil, 'change');
  await press('dumps-start');
  expect('set up opens where waste goes with a line', await until(() => page().sheet === 'lines' && all('[data-slot="dumps-line"]').length === 1), page());
  await show(await undo());
  expect('one undo takes it all back', await until(() => !!q('[data-slot="dumps-none"]')) && !(await scheduleSetup(id)).parts.some((p) => ['dumps', 'tips', 'releases'].includes(p.part) && p.id));
  setValue(q<HTMLSelectElement>('[data-slot="dumps-pick"]'), spoil, 'change');
  await press('dumps-start');
  const waste = STRIPS * BLOCKS * WIDE * LONG * DEEP;
  expect('the line sends every BCM, 1.25 m³ each', await until(() => near(Number(q('[data-slot="dumps-line"]')?.dataset.bcm), waste) && near(Number(said().needs), 1.25 * waste)), { line: q('[data-slot="dumps-line"]')?.dataset, said: said() });
  await type(box('dumps-line', 'swell of line 1'), '1.3');
  expect('a swell of 1.3 makes more of it', await until(() => near(Number(said().needs), 1.3 * waste)), said());
  await type(box('dumps-line', 'swell of line 1'), '1.25');
  await until(() => near(Number(said().needs), 1.25 * waste));
  await type(box('dumps-line', 'where of line 1'), 'strip: S1-S7');
  expect('waste no line sends has its own row, with where it is', await until(() => near(Number(q('[data-slot="dumps-unsent"]')?.dataset.bcm), waste / STRIPS)), q('[data-slot="dumps-unsent"]')?.textContent);
  await picture('dumps-1-unsent');
  await press('dumps-send');
  expect('Send it gives it a line', await until(() => all('[data-slot="dumps-line"]').length === 2 && !q('[data-slot="dumps-unsent"]')), all('[data-slot="dumps-line"]').map((l) => l.dataset.cells));
  await show(await undo());
  await until(() => all('[data-slot="dumps-line"]').length === 1);
  await type(box('dumps-line', 'where of line 1'), '');
  await until(() => !q('[data-slot="dumps-unsent"]') && near(Number(q('[data-slot="dumps-line"]')?.dataset.bcm), waste));

  // Released by the pit strip of its name, ten days to settle.
  showDumpsSheet('releases');
  await press('dumps-add-release');
  const release = () => q('[data-slot="dumps-release"]');
  expect('+ Release pairs each dump strip that has one with its pit strip, the out-of-pit dump left open', await until(() => release()?.dataset.cells === `strip: S1-S${STRIPS}|strip: same||||` && release()?.dataset.opens === String(2 * STRIPS)), release()?.dataset);
  await type(box('dumps-release', 'lag of release 1'), '10 days');
  expect('ten days to settle kept', await until(() => release()?.dataset.cells === `strip: S1-S${STRIPS}|strip: same|||10 days|`), release()?.dataset.cells);
  await wait(300);
  expect('what it opens is in words', /S1 after everything on/.test(release()?.textContent ?? ''), release()?.textContent);
  await picture('dumps-2-releases');

  // Run, and every figure against the engine's.
  showDumpsSheet('result');
  expect('not run is said', await until(() => !!q('[data-slot="dumps-not-run"]')));
  const before = (await scheduleSetup(id)).logged;
  const runFrom = performance.now();
  q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
  for (let k = 0; k < 400 && (await scheduleSetup(id)).logged === before; k++) await wait(25);
  expect('run, its result shown', await until(() => result().old === 'no', 15_000), page());
  results.run_ms = Math.round(performance.now() - runFrom);
  const own = await scheduleDumpsPage(id);
  const run = own.run;
  if (!run) return { ...results, failed: [...failed, 'no run'], checked: false };
  const tipped = run.blocks.loose.reduce((a, x) => a + x, 0);
  expect('everything dug went in a dump', near(tipped, 1.25 * waste, 5) && near(Number(result().tipped), tipped) && run.nowhere?.[0] === 0, { tipped, nowhere: run.nowhere });
  const [months] = run.periods;
  results.run = { end: run.end, months: months.labels.length, groups: run.groups.length, used: run.blocks.first.filter(Boolean).length, blocks: run.blocks.name.length, stood_h: Math.round(months.stood.flat().reduce((a, x) => a + x, 0)) };
  expect('both charts drawn, a bar a month', q('[data-slot="dumps-chart"]')?.dataset.periods === String(months.labels.length) && !!q('[data-slot="dumps-chart"] canvas') && !!q('[data-slot="dumps-room-chart"] canvas'));
  await picture('dumps-3-result');
  all<HTMLButtonElement>('[data-slot="dumps-by-period"] button').find((b) => b.textContent?.trim() === 'Table')?.click();
  await until(() => all('[data-slot="dumps-row"]').length > 0);
  const rows = all('[data-slot="dumps-row"]').map((r) => (r.dataset.cells ?? '').split('|').map(Number));
  expect("the months' rows are the engine's, and add up to all the waste", rows.length === months.labels.length && rows.every((r, k) => run.groups.every((_, g) => near(r[g], months.bcm[g][k], 1e-6)) && near(r[run.groups.length + 1], months.open[k], 1e-6)) && near(rows.reduce((a, r) => a + run.groups.reduce((x, _, g) => x + r[g], 0), 0), waste, 5), rows.slice(0, 3));

  // Where EX1 could tip, on a day half way.
  const choices = () => q('[data-slot="dumps-choices-body"]')?.dataset ?? ({} as DOMStringMap);
  const days = Math.ceil(run.end_hour / 24);
  for (const day of [0, Math.floor(days / 2)]) {
    setValue(q<HTMLInputElement>('[data-slot="dumps-day"]'), String(day), 'input');
    const t0 = performance.now();
    const theirs = await scheduleDumpChoices(id, 'EX1', 24 * day + 12, 6);
    results[`choices_ms_${day ? 'half' : 'first'}`] = Math.round(performance.now() - t0);
    const shown = () => all('[data-slot="dumps-choice"]').map((c) => `${c.dataset.dump}|${c.dataset.state}|${c.dataset.why}`).join();
    expect(`where EX1 could tip on day ${day ? 'half way' : 'one'} is the engine's, a reason beside each one shut`, (await until(() => choices().at === theirs.at && shown() === theirs.choices.map((c) => `${c.dump}|${c.state}|${c.why ?? ''}`).join())) && theirs.choices.filter((c) => c.state === 'used').length === 1 && theirs.choices.every((c) => c.state === 'used' || c.state === 'open' || !!c.why), { shown: shown(), theirs: theirs.choices });
  }
  q('[data-slot="dumps-choices"]')?.scrollIntoView({ block: 'start' });
  await picture('dumps-4-where-it-could-tip');
  const unused = run.blocks.first.map((f, k) => (f ? -1 : k)).filter((k) => k >= 0);
  all<HTMLButtonElement>('[data-slot="dumps-blocks"] button').find((b) => b.textContent?.trim() === 'Not used')?.click();
  await until(() => all('[data-slot="dumps-block"]').length === unused.length);
  expect('every dump not used is listed with why', unused.length > 0 && all('[data-slot="dumps-block"]').length === unused.length && unused.every((k) => !!run.blocks.why[k]), { unused: unused.length, why: unused.map((k) => run.blocks.why[k]) });
  q('[data-slot="dumps-blocks"]')?.scrollIntoView({ block: 'end' });
  await picture('dumps-5-blocks');

  // Changed since: said on the tab and the page, until it's put back.
  expect('the tab ticks as run', mark() === 'Dumps✓', mark());
  showDumpsSheet('lines');
  await until(() => !!box('dumps-line', 'swell of line 1'));
  await type(box('dumps-line', 'swell of line 1'), '1.3');
  expect('a change since the run is said on the tab and the page', await until(() => mark() === 'Dumpsold' && !!page().stale), { mark: mark(), stale: page().stale });
  await show(await undo());
  expect('undone, it is as run again', await until(() => mark() === 'Dumps✓' && page().stale === ''), { mark: mark(), stale: page().stale });

  // A ramp up the dumps (0142): these lifts have no blocks for one; a table of four blocks a strip, three lifts high, does.
  showDumpsSheet('releases');
  expect('no ramp is offered in dumps with no blocks', await until(() => q<HTMLButtonElement>('[data-slot="dumps-add-ramp"]')?.disabled === true));
  const cut = ['Strip,Block,Lift,room (m3)'];
  for (let k = 0; k < STRIPS * 12; k++) cut.push(`S${Math.floor(k / 12) + 1},D${(Math.floor(k / 3) % 4) + 1},L${(k % 3) + 1},100000`);
  const blocks = await table('Spoil in blocks', `${cut.join('\n')}\n`);
  await runCommand('table.levels', { table: blocks, levels: [{ name: 'Strip' }, { name: 'Block' }, { name: 'Lift' }] });
  await show((await runCommand('schedule.set', { schedule: id, parts: { dumps: blocks } })).summary);
  await press('dumps-add-ramp');
  const ramp = () => q('[data-slot="dumps-ramp"]')?.dataset ?? ({} as DOMStringMap);
  const isRamp = (cells: string, open: number, stays: number) => until(() => ramp().cells === cells && ramp().open === String(open) && ramp().stays === String(stays));
  expect('+ Ramp goes up a lift a block, three left open a strip', await isRamp('|Ramp 1|blocks D1 to D3', 3 * STRIPS, 3), ramp());
  expect('the release beside it is as it was', all('[data-slot="dumps-release"]').length === 1 && release()?.dataset.cells === `strip: S1-S${STRIPS}|strip: same|||10 days|`, release()?.dataset.cells);
  await type(box('dumps-ramp', 'up of release 2'), 'blocks D2 to D4');
  expect('from the second block it goes down both ways: 2 + 1 of its own and 2 in the block behind it', await isRamp('|Ramp 1|blocks D2 to D4', 5 * STRIPS, 5), ramp());
  await picture('dumps-6-ramp');
  await show(await undo());
  await isRamp('|Ramp 1|blocks D1 to D3', 3 * STRIPS, 3);
  await press('dumps-remove-ramp');
  expect('taken out, no ramp is left', await until(() => !q('[data-slot="dumps-ramp"]') && !!release()));
  for (let k = 0; k < 5; k++) await show(await undo());
  expect('undone, the dumps are as they were run', await until(() => mark() === 'Dumps✓' && page().stale === ''), { mark: mark(), stale: page().stale });

  // Played: the dumps at an hour against the loads by hand.
  focusPart(id, 'play');
  const timeline = () => q('[data-slot="schedule-timeline"]');
  await until(() => !!timeline() && Number(q('[data-tool-panel="schedule-side"]')?.dataset.solids) === STRIPS * BLOCKS, 20_000);
  viewport.fitView();
  const rise = await scheduleDumpRise(id);
  expect("every dump's solid found, and no other", rise.ids.length === dumps.length - 1 && rise.ids.every((r) => Object.values(dumpIds).includes(r)), rise.ids.length);
  const end = Number(timeline()?.dataset.end);
  const goTo = async (t: number) => {
    setValue(q<HTMLInputElement>('[data-slot="timeline-slider"]'), String(t), 'input');
    for (let k = 0; k < 3; k++) await viewport.nextFrame();
  };
  const levelsAt = (t: number) => {
    const level = new Map<number, number>();
    rise.to.forEach((b, k) => level.set(b, (level.get(b) ?? 0) + rise.share[k] * Math.min(1, Math.max(0, (t - rise.start[k]) / Math.max(rise.finish[k] - rise.start[k], 1e-6)))));
    const its = [...level.values()].filter((l) => l > 1e-6);
    return { there: its.length, filled: its.reduce((a, l) => a + l, 0) };
  };
  const atEach: unknown[] = [];
  let right = true;
  // On, then back: the stretch shown follows either way.
  for (const share of [0, 0.25, 0.5, 0.75, 1, 0.4]) {
    await goTo(end * share);
    const t = Number(q<HTMLInputElement>('[data-slot="timeline-slider"]')?.value);
    const [drawn, hand] = [viewport.dumpsNow(), levelsAt(t)];
    right &&= drawn.there === hand.there && near(drawn.filled, hand.filled, 1e-3);
    atEach.push([share, drawn.there, Number(drawn.filled.toFixed(3)), Number(hand.filled.toFixed(3))]);
    if (share > 0) await picture(`dumps-play-${Math.round(share * 100)}`);
  }
  expect("the dumps there and how full each is, against its loads by hand", right, atEach);
  results.rising = atEach;

  // A click passes over a dump not begun, and finds one that is: down on the out-of-pit dump's second lift.
  const o = (await projectSummary()).origin ?? [0, 0, 0];
  const down = async () => (await snapRay([EAST - 330 - o[0], NORTH + 300 - o[1], 500 - o[2]] as Vec3, [0, 0, -1]))?.object ?? null;
  const begins = Math.min(...rise.start.filter((_, k) => rise.ids[rise.block.indexOf(rise.to[k])] === dumpIds['Out L2']));
  await goTo(begins - 24);
  const before2 = await down();
  await goTo(begins + 24);
  const after2 = await down();
  expect('a click passes over a lift not begun to the one below it, and finds it once it is', begins > 24 && before2 === dumpIds['Out L1'] && after2 === dumpIds['Out L2'], { begins, before2, after2, ids: [dumpIds['Out L1'], dumpIds['Out L2']] });

  await goTo(end / 4);
  if (timeline()?.dataset.playing !== 'yes') q<HTMLButtonElement>('[data-slot="timeline-play"]')?.click();
  results.playing = await frames(viewport, 4);
  if (timeline()?.dataset.playing === 'yes') q<HTMLButtonElement>('[data-slot="timeline-play"]')?.click();
  q<HTMLButtonElement>('[data-slot="side-switch"] [data-side="design"]')?.click();
  expect('on the Design side, every solid is as it was', (await until(() => !viewport.isPlaying)) && viewport.dumpsNow().there === 0);

  if (failed.length) results.failed = failed;
  results.checked = failed.length === 0;
  return results;
}
