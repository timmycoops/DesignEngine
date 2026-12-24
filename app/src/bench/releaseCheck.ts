// `--release-logic <project.zdp>`: the Dependencies page's Release logic sheet driven as Tim would (decision 0134) on a
// project whose first schedule has its solids. Opened from the ribbon, the steps shown against the engine's own; played,
// stepped on by button and key, dragged; each line left out and put back, nothing written; a block picked that isn't
// released yet; coloured by step; then back to the lines, the solids as they were. Its times: opened, a line left out,
// frames playing. With `--pictures <folder>`, stills, and with `film:` before the project a run of frames too. Counts and
// timings only.
import type { DockviewApi } from 'dockview-react';
import { openProject, projectSummary, type ProjectSummary, scheduleRelease, setLayerVisible, writePicture } from '../bridge';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showPanel } from '../workspace/Workspace';
import type { Viewport } from '../viewport/Viewport';
import { play } from '../viewport/schedulePlay';
import { frames, setValue } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const click = (selector: string) => q<HTMLButtonElement>(selector)?.click();

export async function checkRelease(viewport: Viewport, given: string, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pick: (ids: string[]) => void, pictures: boolean) {
  const film = given.startsWith('film:');
  const path = film ? given.slice(5) : given;
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, ok: boolean, got?: unknown) => {
    if (!ok) failed.push(what);
    log(`release: ${ok ? 'ok' : 'FAILED'}: ${what}${ok || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
  };
  const api = dock();
  if (!api) return { error: 'no dock' };
  showPanel(api, 'layers');
  let t0 = performance.now();
  let project = await openProject(path);
  await show(project);
  results.open_s = Number(((performance.now() - t0) / 1000).toFixed(1));
  const schedule = project.objects.find((o) => o.kind === 'schedule');
  if (!schedule) throw new Error('no schedule in the project');
  const engine = await scheduleRelease(schedule.id, [], null);
  showPanel(api, 'schedule');
  pickSchedule(schedule.id);
  focusPart(schedule.id, 'dependencies');
  for (let k = 0; k < 100 && q('[data-tool-panel="schedule-side"]')?.dataset.front !== 'schedule'; k++) await wait(100);
  // One set of the solids: a table with its own copy has the pit twice, its blocks and that.
  const own = project.layers.filter((l) => engine.layers.includes(l.id) && / solids$/i.test(l.name)).map((l) => l.id);
  const shown = own.length ? own : engine.layers;
  for (const l of project.layers) if (l.visible !== shown.includes(l.id)) project = await setLayerVisible(l.id, !l.visible);
  await show(project);
  const big = () => viewport.content.children.filter((g) => g.visible && (g.userData.triangles as number) >= 100_000);
  for (let k = 0; k < 600 && big().some((g) => !g.userData.detail); k++) await wait(250);
  await wait(1000);
  const generation = (await projectSummary()).log.len;

  const clock = () => q('[data-slot="release-clock"]');
  const lines = () => [...document.querySelectorAll<HTMLElement>('[data-slot="release-line"]')];
  const said = () => ({ ask_ms: Number(clock()?.dataset.askMs), show_ms: Number(clock()?.dataset.showMs), steps: Number(clock()?.dataset.steps), made: Number(q('[data-slot="release-links"]')?.dataset.made), needed: Number(q('[data-slot="release-links"]')?.dataset.needed) });
  const ready = async (off: string) => {
    for (let k = 0; k < 6000 && !(clock()?.dataset.busy === 'no' && clock()?.dataset.off === off); k++) await wait(10);
    if (clock()?.dataset.off !== off) throw new Error(`the release logic never came: ${q('[data-slot="release-panel"]')?.textContent?.slice(0, 200)}`);
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(250);
    await writePicture(name, await windowPicture(viewport));
  };
  const goTo = async (step: number) => {
    setValue(q<HTMLInputElement>('[data-slot="release-slider"]'), String(step), 'input');
    for (let i = 0; i < 3; i++) await viewport.nextFrame();
  };
  const sheet = (words: string) => [...document.querySelectorAll<HTMLButtonElement>('[data-slot="dependencies-sheets"] button')].find((b) => b.textContent?.trim() === words)?.click();
  await picture('release-0-rules');

  t0 = performance.now();
  sheet('Release logic');
  await ready('');
  results.opened = { ...said(), all_ms: Math.round(performance.now() - t0) };
  const steps = engine.steps;
  expect('the steps and links shown are the engine\'s', said().steps === steps && said().made === engine.made && said().needed === engine.needed, said());
  expect('the pit plays the release logic, in place of the run', viewport.isPlaying && !q('[data-slot="schedule-timeline"]'));
  viewport.fitView();
  await goTo(0);
  results.triangles = viewport.triangleCount;
  const tiles = () => [...document.querySelectorAll('[data-slot="release-standing"] b, [data-slot="release-standing"] .text-base')].map((e) => Number(e.textContent?.replace(/,/g, '')));
  const first = engine.released.reduce((a, p) => a + (p[0] ?? 0), 0);
  await wait(150);
  expect('on step 1, what waits for nothing is released and nothing is done', tiles()[0] === first && tiles()[2] === 0 && tiles()[1] === engine.tasks - first, tiles());
  click('[data-slot="release-on"]');
  await wait(150);
  expect('a step on', clock()?.dataset.step === '1' && tiles()[2] === first, { step: clock()?.dataset.step, tiles: tiles() });
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
  await wait(150);
  expect('the arrows step on and back', clock()?.dataset.step === '1', clock()?.dataset.step);
  await goTo(steps * 0.1);
  click('[data-slot="release-play"]');
  results.playing = await frames(viewport, 6);
  click('[data-slot="release-play"]');
  await wait(150);
  const played = Number(clock()?.dataset.step);
  expect('played on, then paused', played > Math.floor(steps * 0.1) && clock()?.dataset.playing === 'no', played);
  log(`release: ${JSON.stringify(results)}`);
  for (const share of [0, 0.25, 0.5, 0.8]) {
    await goTo(Math.floor(steps * share));
    await picture(`release-${Math.round(share * 100)}`);
  }
  // Far out the released blocks are a few pixels each: the button takes the view to them, place by place.
  await goTo(Math.floor(steps * 0.5));
  viewport.fitView();
  await wait(150);
  const eye = () => viewport.camera.position.distanceTo(viewport.controls.target);
  const far = eye();
  const seen: string[] = [];
  for (let k = 0; k < 2; k++) {
    const was = q('[data-slot="release-zoom"]')?.dataset.place;
    click('[data-slot="release-zoom"]');
    for (let i = 0; i < 100 && q('[data-slot="release-zoom"]')?.dataset.place === was; i++) await wait(10);
    await wait(400);
    seen.push(q('[data-slot="release-zoom"]')?.dataset.place ?? '');
    if (k === 0) results.zoom = { place: seen[0], from_m: Math.round(far), to_m: Math.round(eye()) };
    await picture(`release-zoomed-${k + 1}`);
  }
  const places = Number(seen[0].split('/')[1]);
  expect('Zoom to released goes to the first place, then the next', places >= 1 && places <= 9 && seen[0] === `1/${places}` && seen[1] === `${places > 1 ? 2 : 1}/${places}`, seen);
  viewport.fitView();
  await goTo(steps);
  await wait(150);
  expect('past the last step every task is done', tiles()[2] === engine.tasks && tiles()[0] === 0 && tiles()[1] === 0, tiles());

  click('[data-slot="release-by-step"]');
  await goTo(0);
  await picture('release-by-step');
  click('[data-slot="release-by-step"]');

  // Each line left out in turn, against the engine's own, then put back.
  const without: unknown[] = [];
  let agrees = true;
  for (let i = 0; i < engine.lines.length; i++) {
    const box = () => lines()[i]?.querySelector<HTMLButtonElement>('[role="checkbox"], input[type="checkbox"]');
    if (!box() || !engine.lines[i].on || !engine.lines[i].links) continue;
    t0 = performance.now();
    box()?.click();
    await ready(String(i));
    const out = { line: i + 1, ...said(), all_ms: Math.round(performance.now() - t0) };
    const own = await scheduleRelease(schedule.id, [i], engine.generation);
    agrees &&= out.steps === own.steps && out.needed === own.needed && lines()[i].dataset.made === '0';
    if (pictures && own.steps !== steps) {
      await goTo(Math.floor(own.steps * 0.25));
      await picture(`release-without-${i + 1}`);
    }
    t0 = performance.now();
    box()?.click();
    await ready('');
    without.push({ ...out, back_ms: Math.round(performance.now() - t0) });
  }
  results.without = without;
  log(`release: lines left out ${JSON.stringify(without)}`);
  expect('each line left out shows the engine\'s steps and links without it', agrees);
  expect('all back as they were', said().steps === steps && said().needed === engine.needed, said());
  expect('nothing written', (await projectSummary()).log.len === generation);

  // A block that isn't released yet a quarter of the way in.
  await goTo(Math.floor(steps * 0.25));
  const ids = engine.ids ?? [];
  const solid = ids.findIndex((_, k) => engine.leaf_from[engine.leaf[k] + 1] - engine.leaf_from[engine.leaf[k]] > 0 && engine.step[engine.leaf_from[engine.leaf[k]]] > steps * 0.25);
  if (solid >= 0) {
    t0 = performance.now();
    pick([ids[solid]]);
    for (let k = 0; k < 500 && !q('[data-slot="release-why"]'); k++) await wait(10);
    results.why_ms = Math.round(performance.now() - t0);
    expect('a picked block says what each of its tasks waits for', document.querySelectorAll('[data-slot="release-why-task"]').length === engine.leaf_from[engine.leaf[solid] + 1] - engine.leaf_from[engine.leaf[solid]] && /not released until step/.test(q('[data-slot="release-why"]')?.textContent ?? ''), q('[data-slot="release-why"]')?.textContent?.length);
    await picture('release-picked');
    pick([]);
  }
  if (film && pictures) {
    // As it looks playing: each block lit half a second of the 40 the whole takes.
    const many = 60;
    for (let k = 0; k <= many; k++) {
      await goTo(Math.floor((steps * k) / many));
      play.minSpan.value = steps / 80;
      await viewport.nextFrame();
      await writePicture(`film-${String(k).padStart(3, '0')}`, await windowPicture(viewport));
    }
  }
  sheet('Lines');
  await wait(500);
  expect('back on the lines, the release logic is off the pit', !clock());
  results.failed = failed;
  return results;
}
