// `--play <project.zdp>` (decision 0123, SS2): a project with a schedule run opened, only its table's solids on show, and
// the schedule played on the Schedule side: how long it takes to be ready, the frame rate still and playing (the whole
// schedule in a minute, then a month a second), orbiting while it plays, following the work, and a year scrubbed a day a
// step on the slider; and a unit shown on the pit (SS3). With `--pictures <folder>`, the window at a quarter, half and three quarters in each look. Counts
// and timings only: no names or values from the project are printed.
import type { DockviewApi } from 'dockview-react';
import { openProject, type ProjectSummary, scheduleDumpRise, scheduleGround, schedulePeriodTrace, schedulePick, scheduleReach, scheduleResults, setLayerVisible, writePicture } from '../bridge';
import { play } from '../viewport/schedulePlay';
import type { Viewport } from '../viewport/Viewport';
import { showPanel } from '../workspace/Workspace';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { orbit } from './runChecks';
import { windowPicture } from './windowPicture';

type Show = (summary: ProjectSummary) => Promise<void> | undefined;
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const THINNED_FROM = 100_000;
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);

/** Frame intervals for `seconds`, as the view draws them. */
export async function frames(viewport: Viewport, seconds: number) {
  const intervals: number[] = [];
  await new Promise<void>((resolve) => {
    const start = performance.now();
    let last = -1;
    const hook = (now: number) => {
      if (now - start > seconds * 1000) {
        viewport.beforeRender.delete(hook);
        resolve();
        return;
      }
      if (last >= 0) intervals.push(now - last);
      last = now;
    };
    viewport.beforeRender.add(hook);
  });
  return summarise(intervals);
}

function summarise(intervals: number[]) {
  const sorted = [...intervals].sort((a, b) => a - b);
  const at = (p: number) => Number((sorted[Math.min(sorted.length - 1, Math.floor(p * sorted.length))] ?? 0).toFixed(1));
  const mean = intervals.reduce((a, b) => a + b, 0) / Math.max(1, intervals.length);
  return { frames: intervals.length, mean_fps: Number((1000 / Math.max(mean, 1e-6)).toFixed(1)), p50_ms: at(0.5), p95_ms: at(0.95), max_ms: at(1), over_33ms: intervals.filter((i) => i > 33.4).length };
}

/** Sets a React-held input or select as a person would, so its onChange runs. */
export function setValue(el: HTMLInputElement | HTMLSelectElement | null, value: string, event: 'input' | 'change') {
  if (!el) return;
  const proto = el instanceof HTMLSelectElement ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(proto, 'value')?.set?.call(el, value);
  el.dispatchEvent(new Event(event, { bubbles: true }));
}

export async function checkSidePlay(viewport: Viewport, path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const api = dock();
  if (!api) return { error: 'no dock' };
  const settle = async () => {
    for (let i = 0; i < 4; i++) await viewport.nextFrame();
  };
  // From Design, whatever side the app was left on, so the Schedule side readies its play as it's asked for.
  showPanel(api, 'layers');
  const opened = performance.now();
  let project = await openProject(path);
  await show(project);
  results.open_s = Number(((performance.now() - opened) / 1000).toFixed(1));
  const schedule = project.objects.find((o) => o.kind === 'schedule');
  if (!schedule) throw new Error('no schedule in the project');
  // The table's own solids only: the layer the table took them onto.
  const own = project.layers.find((l) => / solids$/i.test(l.name));
  if (!own) throw new Error("no table's solids layer");
  // And the dumps it tips in, where it has any (0139): asked for once the project's own table and run are there.
  const riseFrom = performance.now();
  const rise = await scheduleDumpRise(schedule.id);
  const riseMs = performance.now() - riseFrom;
  const dumpLayers = new Set(rise.ids.length > 0 ? rise.layers : []);
  const shown = (id: string) => id === own.id || dumpLayers.has(id);
  for (const l of project.layers) if (l.visible !== shown(l.id)) project = await setLayerVisible(l.id, !l.visible);
  await show(project);
  results.solids_on_layer = project.objects.filter((o) => o.layer === own.id).length;

  // The Schedule side, the schedule picked: ready once the timeline is there and its solids counted.
  const asked = performance.now();
  showPanel(api, 'schedule');
  pickSchedule(schedule.id);
  focusPart(schedule.id, 'play');
  const side = () => q('[data-tool-panel="schedule-side"]');
  const timeline = () => q('[data-slot="schedule-timeline"]');
  for (let k = 0; k < 1200 && !(Number(side()?.dataset.solids ?? 0) > 0 && timeline()); k++) await wait(100);
  if (!timeline()) throw new Error('the schedule never got ready to play');
  results.ready_ms = Math.round(performance.now() - asked);
  results.solids_playing = Number(side()?.dataset.solids ?? 0);
  log(`play: ${results.solids_playing} solids ready in ${results.ready_ms} ms`);
  if (rise.ids.length > 0) results.dumps = { solids: rise.ids.length, loads: rise.to.length, read_ms: Math.round(riseMs) };
  // The mined-out topography (SS6), on from the start where there's a starting surface.
  for (let k = 0; k < 600 && !['shown', 'none'].includes(timeline()?.dataset.ground ?? ''); k++) await wait(100);
  results.ground = timeline()?.dataset.ground;
  results.ground_ms = Math.round(performance.now() - asked);
  results.ground_triangles = viewport.groundShown?.userData.triangles ?? 0;
  log(`play: the mined-out topography ${results.ground} ${results.ground_ms} ms after the side was asked for, ${results.ground_triangles} triangles`);
  const groundButton = () => q<HTMLButtonElement>('[data-slot="show-ground"]');
  // The left on Layers (0123, SS5): the tree drawn beside the play, as a planner would have it, costs nothing.
  [...document.querySelectorAll<HTMLButtonElement>('[data-slot="schedule-left"] button')].find((b) => b.textContent?.trim() === 'Layers')?.click();
  for (let k = 0; k < 50 && !q('[data-slot="schedule-left"] [data-slot="layers"]'); k++) await wait(100);
  results.layers_tab = !!q('[data-slot="schedule-left"] [data-slot="layers"]');
  // Every big layer at its drawn detail before anything is timed.
  const big = () => viewport.content.children.filter((g) => g.visible && (g.userData.triangles as number) >= THINNED_FROM);
  for (let k = 0; k < 1200 && big().some((g) => !g.userData.detail); k++) await wait(250);
  viewport.fitView();
  await settle();
  results.triangles = viewport.triangleCount;
  if (results.ground === 'shown') {
    const g = await scheduleGround(schedule.id);
    if (g) results.ground_made = { cols: g.cols, rows: g.rows, cell: g.cell, drops: g.drops, solids: g.solids, engine_ms: Math.round(g.ms), said: g.said.length };
    log(`play: ground ${JSON.stringify(results.ground_made)}`);
  }

  const end = Number(timeline()?.dataset.end ?? 0);
  results.end_h = Math.round(end);
  const slider = () => q<HTMLInputElement>('[data-slot="timeline-slider"]');
  const goTo = (t: number) => setValue(slider(), String(t), 'input');
  const playButton = () => q<HTMLButtonElement>('[data-slot="timeline-play"]');
  const playing = () => timeline()?.dataset.playing === 'yes';
  const run = async (seconds: number) => {
    if (!playing()) playButton()?.click();
    const out = { ...(await frames(viewport, seconds)), drawn: viewport.drawnTriangleCount };
    if (playing()) playButton()?.click();
    return out;
  };
  const speed = (id: string) => setValue(q<HTMLSelectElement>('[data-slot="timeline-speed"]'), id, 'change');

  // Still, at the start: what the view costs whatever plays.
  goTo(0);
  await settle();
  results.still = { ...(await frames(viewport, 4)), drawn: viewport.drawnTriangleCount };
  // Playing: the whole schedule in a minute, then a month a second, from a quarter in.
  speed('whole');
  goTo(end / 4);
  await settle();
  results.playing_whole = await run(8);
  log(`play: whole schedule in a minute ${JSON.stringify(results.playing_whole)}`);

  // The dumps (0139): those there and how full, drawn against their loads added up here, on through the run and back; then
  // the play without them on show, all else the same.
  if (rise.ids.length > 0) {
    const solidsOf = new Map<number, number>();
    for (const b of rise.block) solidsOf.set(b, (solidsOf.get(b) ?? 0) + 1);
    const at = (t: number) => {
      const level = new Map<number, number>();
      rise.to.forEach((b, k) => level.set(b, (level.get(b) ?? 0) + rise.share[k] * Math.min(1, Math.max(0, (t - rise.start[k]) / Math.max(rise.finish[k] - rise.start[k], 1e-6)))));
      let [there, filled] = [0, 0];
      for (const [b, l] of level) if (l > 1e-6) [there, filled] = [there + (solidsOf.get(b) ?? 0), filled + l * (solidsOf.get(b) ?? 0)];
      return { there, filled };
    };
    const each: unknown[] = [];
    let right = true;
    for (const share of [0, 0.25, 0.5, 0.75, 1, 0.4]) {
      goTo(end * share);
      await settle();
      const t = Number(slider()?.value);
      const [drawn, hand] = [viewport.dumpsNow(), at(t)];
      right &&= Math.abs(drawn.there - hand.there) <= 1 && Math.abs(drawn.filled - hand.filled) <= 1e-3 * Math.max(1, hand.filled);
      each.push([share, drawn.there, hand.there, Number(drawn.filled.toFixed(2)), Number(hand.filled.toFixed(2))]);
      if (pictures) await writePicture(`play-dumps-${Math.round(share * 100)}`, await windowPicture(viewport));
    }
    const turn = async (on: boolean) => {
      for (const l of dumpLayers) project = await setLayerVisible(l, on);
      await show(project);
      goTo(end / 2);
      await settle();
    };
    goTo(end / 2);
    await settle();
    const withThem = await run(6);
    await turn(false);
    const without = await run(6);
    await turn(true);
    results.dumps = { ...(results.dumps as object), right, each, playing_half_way: withThem, playing_without: without };
    log(`play: dumps ${JSON.stringify(results.dumps)}`);
  }

  // The same without the ground, and with it and every year's outline on show.
  if (results.ground === 'shown') {
    groundButton()?.click();
    goTo(end / 4);
    await settle();
    results.playing_no_ground = await run(6);
    groundButton()?.click();
    log(`play: without the ground ${JSON.stringify(results.playing_no_ground)}`);
  }
  setValue(q<HTMLSelectElement>('[data-slot="play-periods"]'), 'by year', 'change');
  const outlinesFrom = performance.now();
  q<HTMLButtonElement>('[data-slot="show-outlines"]')?.click();
  for (let k = 0; k < 1200 && !(Number(timeline()?.dataset.outlines) > 0); k++) await wait(100);
  results.outlines = { periods: Number(timeline()?.dataset.outlines), ms: Math.round(performance.now() - outlinesFrom) };
  goTo(end * 0.75);
  await settle();
  results.playing_outlines = await run(6);
  log(`play: outlined ${JSON.stringify(results.outlines)}, playing ${JSON.stringify(results.playing_outlines)}`);
  if (pictures) {
    viewport.fitView();
    for (const share of [0.25, 0.5, 1]) {
      goTo(end * share);
      await settle();
      await wait(500);
      log(`play: ${await writePicture(`play-outlines-${Math.round(share * 100)}`, await windowPicture(viewport))}`);
    }
  }
  q<HTMLButtonElement>('[data-slot="show-outlines"]')?.click();

  speed('month');
  goTo(end / 4);
  await settle();
  results.playing_month = await run(8);
  log(`play: a month a second ${JSON.stringify(results.playing_month)}`);
  // Orbiting while it plays, half way.
  speed('whole');
  goTo(end / 2);
  playButton()?.click();
  results.orbit_playing = await orbit(viewport, 6);
  if (playing()) playButton()?.click();
  log(`play: orbit while playing ${JSON.stringify(results.orbit_playing)}`);
  // Following the work, a quarter in, close in.
  viewport.fitView();
  goTo(end / 4);
  q<HTMLButtonElement>('[data-slot="timeline-follow"]')?.click();
  await settle();
  results.following = await run(6);
  q<HTMLButtonElement>('[data-slot="timeline-follow"]')?.click();
  log(`play: following the work ${JSON.stringify(results.following)}`);
  // A year scrubbed: the slider a day a step from a quarter in, each step's date drawn before the next.
  viewport.fitView();
  goTo(end / 4);
  await settle();
  const steps: number[] = [];
  const from = end / 4;
  const scrubStart = performance.now();
  for (let d = 1; d <= 365 && from + 24 * d <= end; d++) {
    const t0 = performance.now();
    goTo(from + 24 * d);
    await viewport.nextFrame();
    steps.push(performance.now() - t0);
  }
  results.scrub_year = { days: steps.length, total_ms: Math.round(performance.now() - scrubStart), ...summarise(steps) };
  results.pins_shown = [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-pin"]')].filter((p) => p.style.display !== 'none').length;
  log(`play: a year scrubbed ${JSON.stringify(results.scrub_year)}`);

  if (pictures) {
    viewport.fitView();
    for (const look of ['mining', 'progress', 'ghost']) {
      setValue(q<HTMLSelectElement>('[data-slot="timeline-look"]'), look, 'change');
      for (const share of [0.25, 0.5, 0.75]) {
        goTo(end * share);
        await settle();
        await wait(500);
        log(`play: ${await writePicture(`play-${look}-${Math.round(share * 100)}`, await windowPicture(viewport))}`);
      }
    }
    setValue(q<HTMLSelectElement>('[data-slot="timeline-look"]'), 'mining', 'change');
  }
  // A unit shown on the pit (SS3): asked of the engine (the setup checked, each task's fit), shown, and the view's frame
  // rate with it; then put back.
  const firstUnit = (await scheduleResults(schedule.id))?.units[0];
  if (firstUnit) {
    const t0 = performance.now();
    const reach = await scheduleReach(schedule.id, { unit: firstUnit });
    const asked = performance.now() - t0;
    const t1 = performance.now();
    const shown = viewport.showReach({ levelOf: new Map(reach.ids.map((id, k) => [id, reach.level[k]])), colour: 0x2563eb });
    await settle();
    const drawn = performance.now() - t1;
    viewport.fitView();
    await settle();
    results.reach_unit = { asked_ms: Math.round(asked), shown_ms: Math.round(drawn), solids: shown, strong_leaves: reach.leaves[0], pale_leaves: reach.leaves[1], ...(await frames(viewport, 4)), drawn: viewport.drawnTriangleCount };
    if (pictures) log(`play: ${await writePicture('play-reach-unit', await windowPicture(viewport))}`);
    viewport.showReach(null);
    log(`play: a unit shown ${JSON.stringify(results.reach_unit)}`);
  }
  // Trace and a pick (SS4): a month's first process traced to the solids, first after the run is read and again; a
  // block of the traced month picked, first (the setup checked once) and again. Counts, checks and timings only.
  const view = await scheduleResults(schedule.id);
  const months = view?.periods.find((p) => p.what === 'by month');
  if (view && months && view.processes[0]) {
    const k = Math.min(3, months.labels.length - 1);
    const timed = async <T,>(f: () => Promise<T>) => {
      const t0 = performance.now();
      const v = await f();
      return { v, ms: Math.round(performance.now() - t0) };
    };
    const first = await timed(() => schedulePeriodTrace(schedule.id, 'by month', k, view.processes[0].name));
    const again = await timed(() => schedulePeriodTrace(schedule.id, 'by month', k, view.processes[0].name));
    const solid = first.v.leaves.find((l) => l.solids.length > 0)?.solids[0]?.id;
    const pickFirst = solid ? await timed(() => schedulePick(schedule.id, solid)) : null;
    const pickAgain = solid ? await timed(() => schedulePick(schedule.id, solid)) : null;
    results.trace = {
      first_ms: first.ms,
      again_ms: again.ms,
      engine_ms: Math.round(again.v.ms),
      tasks: first.v.tasks.length,
      leaves: first.v.leaves.length,
      checks_ok: first.v.checks.filter((c) => c.ok).length,
      checks: first.v.checks.length,
      pick_first_ms: pickFirst?.ms ?? null,
      pick_again_ms: pickAgain?.ms ?? null,
      pick_diggers: pickAgain?.v?.diggers.length ?? null,
      pick_checks_ok: pickAgain?.v?.leaf.checks.every((c) => c.ok) ?? null,
    };
    log(`play: a month traced and a block picked ${JSON.stringify(results.trace)}`);
  }
  // Playing with the reports on show at the date, and the dock's event log mounted (SS4): the frame rate as before.
  const reports = q('[data-slot="schedule-reports"]');
  results.reports_shown = reports?.dataset.open === 'yes';
  results.minSpan_h = Number((play.minSpan.value as number).toFixed(2));
  return results;
}
