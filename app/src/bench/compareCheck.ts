// `--compare <project.zdp>` (decision 0137, CL3): a made-up project with a schedule run and its solids, given a case of two
// changes. Compare driven as Tim would: the bridge, each change by itself and taken out, held to the engine's own runs; the pit
// by how many days sooner or later each block is dug; a block picked; the case played on the pit and put back; and the case
// made a scenario of its own, which runs to the same hour. Nothing is saved to the project. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import { openProject, projectSummary, type ProjectSummary, runCommand, scheduleCompareCases, scheduleLeafValues, scheduleResults, scheduleSetup, setLayerVisible, writePicture } from '../bridge';
import { play } from '../viewport/schedulePlay';
import type { Viewport } from '../viewport/Viewport';
import { casesLook, setCasesLook } from '../workspace/casesSheet';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showPanel } from '../workspace/Workspace';
import { frames } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];

export async function checkCompare(viewport: Viewport, path: string, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, select: (ids: string[]) => void, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`compare: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)?.slice(0, 600)}`}`);
  };
  const until = async (test: () => boolean, ms = 60_000) => {
    const t0 = performance.now();
    while (!test() && performance.now() - t0 < ms) await wait(10);
    return test();
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(700);
    await writePicture(name, await windowPicture(viewport));
  };
  const press = async (slot: string) => {
    const there = await until(() => !!q(`[data-slot="${slot}"]:not(:disabled)`), 5_000);
    q<HTMLButtonElement>(`[data-slot="${slot}"]`)?.click();
    return there;
  };
  const near = (a: number, b: number, within = 1e-6) => Math.abs(a - b) <= within;

  const api = dock();
  if (!api) return { error: 'no dock' };
  showPanel(api, 'layers');
  let project = await openProject(path);
  await show(project);
  const id = project.objects.find((o) => o.kind === 'schedule')?.id ?? '';
  const own = project.layers.find((l) => / solids$/i.test(l.name));
  if (!id || !own) throw new Error('no schedule run, or no solids layer of its table');
  for (const l of project.layers) if (l.visible !== (l.id === own.id)) project = await setLayerVisible(l.id, !l.visible);
  await show(project);
  // Run as it stands first: the project's own run may be from before its last edits, and Compare always runs the setup now.
  await runCommand('schedule.run', { schedule: id });
  await show(await projectSummary());
  const was = await scheduleResults(id);
  await runCommand('schedule.make_part', { schedule: id, part: 'cases' });
  const cases = (await scheduleSetup(id)).parts.find((p) => p.part === 'cases')?.id;
  const rows = [
    ['Dig harder', 'Faster diggers', 'rates', '', 'rate', 'by %', '20'],
    ['Dig harder', 'Fewer hours', 'calendars', '', 'utilisation', 'by', '-5'],
    ['Only faster', 'Faster diggers', 'rates', '', 'rate', 'by %', '20'],
    ['Only fewer', 'Fewer hours', 'calendars', '', 'utilisation', 'by', '-5'],
  ];
  await runCommand('table.set_rows', { table: cases, columns: ['case', 'change', 'part', 'where', 'column', 'how', 'to'], rows });
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  // The run ready to play first, so the mine's solids are all in the view before anything is timed.
  focusPart(id, 'play');
  await until(() => Number(q('[data-tool-panel="schedule-side"]')?.dataset.solids) > 0, 200_000);
  focusPart(id, 'cases');
  setCasesLook({ sheet: 'compare', from: '', to: 'Dig harder', pick: 'Dig harder', measure: 'finish', played: null });
  const t0 = performance.now();
  // Timed as it happens: the hours worked out below take longer than the paint.
  const painted = until(() => Number(q('[data-slot="compare-pit"]')?.dataset.shown) > 0).then(() => Math.round(performance.now() - t0));
  const sheet = () => q('[data-slot="compare"]')?.dataset ?? ({} as DOMStringMap);
  expect('the two are compared', await until(() => sheet().state === 'done'), { state: sheet().state, said: q('[data-slot="compare-refused"]')?.textContent });
  results.compare_ms = Math.round(performance.now() - t0);
  results.engine_ms = Number(sheet().ms);
  results.runs = Number(sheet().runs);

  // The bridge against each change played as a case of its own, another way to the same hours.
  const hand: number[] = [];
  for (const name of [null, 'Only faster', 'Dig harder', 'Only fewer']) hand.push((await scheduleResults(id, name))?.end_hour ?? Number.NaN);
  const steps = all('[data-slot="bridge-row"]').map((r) => r.dataset);
  const apart = steps.map((s) => Number(s.apart || 0) * 24);
  expect('a step a change, each the engine\'s own hours', steps.length === 4 && near(apart[1], hand[1] - hand[0]) && near(apart[2], hand[2] - hand[1]), { apart, hand });
  expect('the steps add up to the whole difference', near(apart.reduce((a, b) => a + b, 0), hand[2] - hand[0]), apart);
  const worth = all('[data-slot="worth-row"]').map((r) => [Number(r.dataset.alone) * 24, Number(r.dataset.out) * 24]);
  expect('each by itself and undone', worth.length === 2 && near(worth[0][0], hand[1] - hand[0]) && near(worth[0][1], hand[3] - hand[2]) && near(worth[1][0], hand[3] - hand[0]) && near(worth[1][1], hand[1] - hand[2]), { worth, hand });
  expect('the lead says both and the months are drawn', /^Dig harder ends .* than /.test(q('[data-slot="compare-lead"]')?.dataset.lead ?? '') && Number(q('[data-slot="compare-chart"]')?.dataset.months) > 1, q('[data-slot="compare-lead"]')?.dataset.lead);

  // The pit: every solid dug in either on show in its colour, counted as the engine has them.
  const pit = () => q('[data-slot="compare-pit"]')?.dataset ?? ({} as DOMStringMap);
  expect('the pit is painted by days', await until(() => Number(pit().shown) > 0), pit());
  results.painted_ms = await painted;
  results.solids_painted = Number(pit().shown);
  const c = await scheduleCompareCases(id, '', 'Dig harder', false);
  const days = c.dug[0].map((a, r) => (a === null || c.dug[1][r] === null ? null : ((c.dug[1][r] as number) - a) / 24));
  const count = (is: (d: number) => boolean) => days.filter((d) => d !== null && is(d)).length;
  expect('its key counts the blocks', Number(pit().sooner) === count((d) => d < -0.5) && Number(pit().later) === count((d) => d > 0.5) && Number(pit().same) === count((d) => Math.abs(d) <= 0.5), { pit: { ...pit() }, sooner: count((d) => d < -0.5) });
  results.blocks = { sooner: Number(pit().sooner), later: Number(pit().later), same: Number(pit().same) };
  viewport.fitView();
  await picture('compare-1');
  const l0 = performance.now();
  const solids = await scheduleLeafValues(id, c.dug[0].map((_, r) => r));
  results.leaves_ms = Math.round(performance.now() - l0);
  const one = solids.find(([, r]) => (days[r] ?? 0) < -0.5);
  if (one) {
    select([one[0]]);
    expect('a block picked says when it is dug in both', await until(() => /in Dig harder, \d+ days? sooner$/.test(q('[data-slot="compare-picked"]')?.textContent ?? ''), 5_000), q('[data-slot="compare-picked"]')?.textContent);
    select([]);
  }
  // Swapped, it's the same bridge the other way; a sheet away, the pit is put back.
  await press('compare-swap');
  await until(() => sheet().from === 'Dig harder' && sheet().state === 'done');
  const back = all('[data-slot="bridge-row"]').map((r) => Number(r.dataset.apart || 0) * 24);
  expect('swapped, the changes come out again and it is as far the other way', near(back.reduce((a, b) => a + b, 0), hand[0] - hand[2]) && all('[data-slot="bridge-row"]')[1]?.dataset.words?.startsWith('Without ') === true, back);
  await press('compare-swap');
  await until(() => sheet().from === '' && sheet().state === 'done');

  // Played on the pit in place of the scenario's own run, then put back.
  const p0 = performance.now();
  await press('cases-play');
  const note = () => q('[data-slot="playing-case"]')?.dataset ?? ({} as DOMStringMap);
  const timeline = () => q('[data-slot="schedule-timeline"]')?.dataset ?? ({} as DOMStringMap);
  expect('the case plays, and it is said', await until(() => note().state === 'playing' && Number(timeline().end) > 0), { note: { ...note() }, text: q('[data-slot="playing-case"]')?.textContent });
  results.play_ms = Math.round(performance.now() - p0);
  expect('to the hour the case ends', near(Number(timeline().end), hand[2]), { end: timeline().end, hand: hand[2] });
  expect('every solid playing', Number(q('[data-tool-panel="schedule-side"]')?.dataset.solids) > 0);
  expect('the pit is no longer painted', !q('[data-slot="compare-pit"]'));
  results.ground = (await until(() => ['shown', 'none', 'off'].includes(timeline().ground ?? ''), 20_000)) ? timeline().ground : 'waited';
  const paused = () => /^Play/.test(q('[data-slot="timeline-play"]')?.title ?? '');
  // The timeline a beat old, as it would be to a hand: a press in its first frame is undone as it sets itself up.
  await wait(300);
  const from = play.now.value as number;
  await press('timeline-play');
  await wait(500);
  results.playing = await frames(viewport, 4);
  expect('it plays on until paused', !paused() && (play.now.value as number) > from, { paused: paused(), from, now: play.now.value });
  await press('timeline-play');
  expect('and pauses', await until(paused, 2_000));
  expect('nothing is saved of it', near((await scheduleResults(id))?.end_hour ?? Number.NaN, was?.end_hour ?? Number.NaN) && (await scheduleResults(id, 'dig harder'))?.end_hour === Number(timeline().end));
  await picture('compare-2-playing');
  expect("Make waits for it to be a scenario", !!q<HTMLButtonElement>('[data-slot="make-surface-now"]')?.disabled && !!q('[data-slot="make-of-case"]'));
  await press('playing-case-back');
  expect("back to the scenario's own run", await until(() => !q('[data-slot="playing-case"]') && near(Number(timeline().end), was?.end_hour ?? Number.NaN)), { end: timeline().end, was: was?.end_hour, look: casesLook().played });

  // The scenario's own run played the same way, for the case's frame rate to be read against.
  await wait(300);
  await press('timeline-play');
  await wait(500);
  results.playing_own = await frames(viewport, 4);
  await press('timeline-play');

  // Made a scenario of its own.
  focusPart(id, 'cases');
  await until(() => sheet().state === 'done');
  const had = new Set((await projectSummary()).objects.map((o) => o.id));
  await press('cases-make-scenario');
  let made: ProjectSummary['objects'][number] | undefined;
  for (let k = 0; k < 200 && !made; k++) {
    await wait(50);
    made = (await projectSummary()).objects.find((o) => o.kind === 'schedule' && !had.has(o.id));
  }
  expect('made a scenario, named for the case', made?.name === 'Dig harder', made?.name);
  await wait(300);
  await picture('compare-3-made');
  if (made) {
    await runCommand('schedule.run', { schedule: made.id });
    const r = await scheduleResults(made.id);
    expect('which runs to the same hour, task for task as many', near(r?.end_hour ?? Number.NaN, hand[2]) && r?.tasks.start.length === (await scheduleResults(id, 'Dig harder'))?.tasks.start.length, { end: r?.end_hour, hand: hand[2] });
  }
  expect('the scenario it came from as it was', near((await scheduleResults(id))?.end_hour ?? Number.NaN, was?.end_hour ?? Number.NaN));

  if (failed.length) results.failed = failed;
  results.checked = failed.length === 0;
  return results;
}
