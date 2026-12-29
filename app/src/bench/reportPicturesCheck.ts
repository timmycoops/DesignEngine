// `--report-pictures <project.zdp>`: a report's pictures of the pit (decision 0138, RP5) taken on a project with a run and its
// solids: how long they take, that each is of its own date and has the pit in it, that the view, the play and the canvas are left
// as they were, and the view on Play saved to the report and let go. With `--pictures <folder>`, each picture as it's taken and
// the sheet. The project isn't saved. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import * as THREE from 'three/webgpu';
import { colourChoices, lookColours, openProject, projectSummary, runCommand, type ProjectSummary, scheduleReportDays, scheduleReportList, scheduleReportPage, setColourLooks, setLayerVisible, writePicture } from '../bridge';
import { hexOf } from '../panels/colourSums';
import { PICTURE, readView, viewWords } from '../viewport/pictureView';
import { play } from '../viewport/schedulePlay';
import { lookPicture } from '../viewport/solidFlags';
import type { Viewport } from '../viewport/Viewport';
import { setReportLook } from '../workspace/reportSheet';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showPanel } from '../workspace/Workspace';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);

/** A picture read back: its size, and how much of it isn't paper. */
async function seen(url: string): Promise<{ width: number; height: number; inked: number; box: [number, number, number, number]; canvas: HTMLCanvasElement }> {
  const image = new Image();
  image.src = url;
  await image.decode();
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [image.naturalWidth, image.naturalHeight];
  const on = canvas.getContext('2d')!;
  on.drawImage(image, 0, 0);
  const { data } = on.getImageData(0, 0, canvas.width, canvas.height);
  let inked = 0;
  const box: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let k = 0; k < data.length; k += 4) {
    if (Math.min(data[k], data[k + 1], data[k + 2]) >= 235) continue;
    inked++;
    const [x, y] = [(k / 4) % canvas.width, Math.floor(k / 4 / canvas.width)];
    [box[0], box[1], box[2], box[3]] = [Math.min(box[0], x), Math.min(box[1], y), Math.max(box[2], x + 1), Math.max(box[3], y + 1)];
  }
  return { width: canvas.width, height: canvas.height, inked: Number((inked / (data.length / 4)).toFixed(3)), box, canvas };
}

/** How many of two pictures' pixels differ by more than a JPEG's own rounding, and the box they're in. */
async function apart(a: string, b: string): Promise<{ pixels: number; box: number[] }> {
  const [x, y] = [await seen(a), await seen(b)];
  const [p, q] = [x, y].map((s) => s.canvas.getContext('2d')!.getImageData(0, 0, s.width, s.height).data);
  let pixels = 0;
  const box = [Infinity, Infinity, -Infinity, -Infinity];
  for (let k = 0; k < p.length; k += 4) {
    if (Math.max(Math.abs(p[k] - q[k]), Math.abs(p[k + 1] - q[k + 1]), Math.abs(p[k + 2] - q[k + 2])) <= 8) continue;
    pixels++;
    const [i, j] = [(k / 4) % x.width, Math.floor(k / 4 / x.width)];
    [box[0], box[1], box[2], box[3]] = [Math.min(box[0], i), Math.min(box[1], j), Math.max(box[2], i), Math.max(box[3], j)];
  }
  return { pixels, box };
}

export async function checkReportPictures(viewport: Viewport, path: string, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 400)}`);
    log(`report pictures: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)?.slice(0, 400)}`}`);
  };
  const until = async (test: () => boolean, ms = 30_000) => {
    const t0 = performance.now();
    while (!test() && performance.now() - t0 < ms) await wait(20);
    return test();
  };
  const press = async (selector: string) => {
    const there = await until(() => !!q(`${selector}:not(:disabled)`));
    q(selector)?.click();
    return there;
  };
  const api = dock();
  if (!api) return { error: 'no dock' };
  showPanel(api, 'layers');
  let project = await openProject(path);
  await show(project);
  const schedule = project.objects.find((o) => o.kind === 'schedule');
  const own = project.layers.find((l) => / solids$/i.test(l.name));
  if (!schedule || !own) return { error: 'no run with solids in the project' };
  showPanel(api, 'schedule');
  pickSchedule(schedule.id);
  focusPart(schedule.id, 'play');
  const side = () => q('[data-tool-panel="schedule-side"]');
  for (const l of project.layers) if (l.visible !== (l.id === own.id)) project = await setLayerVisible(l.id, !l.visible);
  await show(project);
  expect('the run is ready to play', await until(() => Number(side()?.dataset.solids ?? 0) > 0, 120_000));
  results.solids = Number(side()?.dataset.solids ?? 0);
  viewport.fitView();
  for (let k = 0; k < 4; k++) await viewport.nextFrame();
  await until(() => ['shown', 'none', 'off'].includes(q('[data-slot="schedule-timeline"]')?.dataset.ground ?? ''), 60_000);
  results.ground = q('[data-slot="schedule-timeline"]')?.dataset.ground;

  // Play's view in plan over the solids, kept for later: the metres a pixel of it, by the camera that draws it.
  const solids = new THREE.Box3();
  for (const g of viewport.content.children) if (g.visible) solids.expandByObject(g);
  viewport.setPlanView(true);
  viewport.frameBox(solids.min.toArray() as [number, number, number], solids.max.toArray() as [number, number, number]);
  for (let k = 0; k < 4; k++) await viewport.nextFrame();
  const onPlay = viewport.pictureView();
  const tall = Math.abs(new THREE.Vector3(0, 1, 0).unproject(viewport.camera).y - new THREE.Vector3(0, -1, 0).unproject(viewport.camera).y);
  const across = Math.abs(new THREE.Vector3(1, 0, 0).unproject(viewport.camera).x - new THREE.Vector3(-1, 0, 0).unproject(viewport.camera).x);
  expect("a picture has all of Play's view in, and no more than it needs", Math.abs(onPlay.high - Math.max(tall, (across * PICTURE.height) / PICTURE.width)) < 0.01 * onPlay.high, { high: onPlay.high, tall, across });

  // ---- Ticked on the sheet
  focusPart(schedule.id, 'reports');
  setReportLook({ pick: '', shown: 'page' });
  const sheet = () => q('[data-slot="report-sheet"]')?.dataset;
  const still = () => until(() => sheet()?.waiting === 'no', 60_000);
  await still();
  const first = (await scheduleReportList(schedule.id)).reports[0];
  const images = () => [...(q<HTMLIFrameElement>('[data-slot="report-page"]')?.contentDocument?.querySelectorAll<HTMLImageElement>('#pictures img') ?? [])];
  const uniforms = () => [play.now, play.hideDone, play.greyAhead, play.part, play.colourBy, play.onlyUnit, play.minSpan, play.glow, play.ground, play.reach].map((u) => u.value as number);
  const canvas = viewport.renderer.domElement;
  const state = () => JSON.stringify([viewWords(viewport.pictureView()), uniforms().slice(1), canvas.width, canvas.height, canvas.style.width, viewport.renderer.getPixelRatio()]);
  const before = state();
  const t0 = performance.now();
  await press('[data-slot="report-section"][data-section="Pit pictures"] [data-slot="report-tick"]');
  const why = () => q('[data-slot="report-section"][data-section="Pit pictures"]')?.dataset.left;
  expect('ticked, the page has them', await until(() => images().length > 0, 120_000), why());
  results.ticked_ms = Math.round(performance.now() - t0);
  await still();
  const days = await scheduleReportDays(schedule.id, first.name);
  results.pictures = days.length;
  results.dug = days.map((d) => Number((d.dug / Math.max(1, d.of)).toFixed(3)));
  expect('one a day it asks for', images().length === days.length && days.length > 0 && days.length <= 6, { images: images().length, days: days.length });
  expect('the view, the play and the canvas are as they were', state() === before, { before, after: state() });

  // ---- Each one: its size, and the pit in it, less of it as it goes unless its ground's on show
  const looks: Awaited<ReturnType<typeof seen>>[] = [];
  for (const i of images()) looks.push(await seen(i.src));
  expect('each is the size it should be', looks.every((l) => l.width === PICTURE.width && l.height === PICTURE.height));
  expect('each has the pit in it', looks.every((l) => l.inked > 0.02), looks.map((l) => l.inked));
  expect('no two are the same', new Set(images().map((i) => i.src)).size === days.length);
  results.inked = looks.map((l) => l.inked);
  results.kb = images().map((i) => Math.round((i.src.length * 0.75) / 1024));
  if (pictures) for (const [k, l] of looks.entries()) log(`report pictures: ${await writePicture(`pit-${k + 1}`, l.canvas.toDataURL('image/png'))}`);

  // ---- What the wait is made of: the days asked for, the page with no pictures, and each picture off the view
  const timed = async (work: () => Promise<unknown>) => {
    const from = performance.now();
    await work();
    return Math.round(performance.now() - from);
  };
  results.days_ms = await timed(() => scheduleReportDays(schedule.id, first.name));
  results.page_without_ms = await timed(() => scheduleReportPage(schedule.id, first.name, null));
  results.list_ms = await timed(() => scheduleReportList(schedule.id));

  // ---- How long one takes, off the view as it's hidden
  const whole = viewport.wholePit();
  if (whole) {
    const each: number[] = [];
    for (const d of days) {
      const from = performance.now();
      viewport.takePicture(whole, d.hour);
      each.push(Math.round(performance.now() - from));
      await wait(0);
    }
    results.each_ms = each;
  }
  if (pictures) {
    q<HTMLIFrameElement>('[data-slot="report-page"]')?.contentDocument?.querySelector('#pictures')?.scrollIntoView();
    await wait(400);
    await writePicture('sheet-pictures', await windowPicture(viewport));
    q<HTMLIFrameElement>('[data-slot="report-page"]')?.contentDocument?.querySelector('#gantt')?.scrollIntoView();
    await wait(400);
    await writePicture('sheet-gantt', await windowPicture(viewport));
  }

  // ---- From the view on Play
  const was = images().map((i) => i.src);
  await press('[data-slot="report-use-view"]');
  const saved = async () => (await scheduleReportList(schedule.id)).reports[0].view;
  let words = '';
  for (let k = 0; k < 200 && !words; k++) {
    words = await saved();
    await wait(25);
  }
  expect("the view on Play is saved in the report's words", readView(words)?.plan === true && words === viewWords(onPlay), words.slice(0, 5));
  expect('and its pictures are from there', await until(() => images().length === days.length && images().every((i, k) => i.src !== was[k]), 60_000));
  await still();
  // By hand: in plan, the solids' own easting and northing against where they're drawn, to two pixels; the ground reaches further.
  // The last, as every block is still in it there.
  const plan = await seen(images()[days.length - 1].src);
  if (results.ground === 'none') {
    const metre = PICTURE.height / onPlay.high;
    const px = (e: number, n: number) => [PICTURE.width / 2 + (e - onPlay.at[0]) * metre, PICTURE.height / 2 - (n - onPlay.at[1]) * metre];
    const [o, a, b] = [viewport.origin, solids.min, solids.max];
    const should = [...px(a.x + o[0], b.y + o[1]), ...px(b.x + o[0], a.y + o[1])];
    expect('in plan the solids are where their eastings and northings say', should.every((v, k) => Math.abs(v - plan.box[k]) <= 2), { should: should.map(Math.round), drawn: plan.box });
  }
  if (pictures) await writePicture('pit-plan', plan.canvas.toDataURL('image/png'));
  await press('[data-slot="report-whole-pit"]');
  expect('the whole pit again', await until(() => images().length === days.length && images().every((i, k) => i.src === was[k]), 60_000));
  viewport.setPlanView(false);

  // ---- In a saved look (0140): by the field with the most names up to twelve, whole and with its first row hidden
  let by: { field: string; label: string; rows: number } | null = null;
  const addLook = async (name: string, more: object) => show(await setColourLooks([...((await projectSummary()).display.colours?.looks ?? []), { name, ...more }]));
  let rules: object[] = [];
  for (const c of (await colourChoices()).groups.flatMap((g) => g.choices).filter((c) => c.by.from === 'field' && !c.adds_up)) {
    await addLook('Try', { rules: [{ by: c.by }] });
    const got = (await lookColours('Try')).legends.filter((l) => l.kind === 'words').map((l) => ({ field: l.field, rows: l.rows.filter((r) => r.solids > 0 && r.key !== 'no_value') }))[0];
    await show(await setColourLooks([]));
    if (!got || got.rows.length < 2 || got.rows.length > 12 || (by && got.rows.length <= by.rows)) continue;
    by = { field: got.field, label: got.rows[0].label, rows: got.rows.length };
    rules = [{ by: c.by }];
  }
  expect('something names its solids', by !== null);
  if (by) {
    results.look_rows = by.rows;
    await addLook('Named', { rules });
    await addLook('Named less one', { rules, hidden: [{ field: by.field, row: { word: by.label } }] });
    const pickLook = async (to: string) => {
      const [box, had] = [q<HTMLSelectElement>('[data-slot="report-look"]')!, images().map((i) => i.src)];
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!.call(box, to);
      box.dispatchEvent(new Event('change', { bubbles: true }));
      // Any of them: what's hidden can be out of sight in some.
      const got = await until(() => images().length === days.length && images().some((i, k) => i.src !== had[k]), 60_000);
      await still();
      return got;
    };
    const keyed = () => [...(q<HTMLIFrameElement>('[data-slot="report-page"]')?.contentDocument?.querySelectorAll<HTMLElement>('#pictures .key span i') ?? [])].map((i) => i.getAttribute('style')!.slice(-7));
    const [plainKey, asWas] = [keyed(), state()];
    const t1 = performance.now();
    expect('picked, every picture is in the look', await pickLook('Named'));
    results.look_ms = Math.round(performance.now() - t1);
    const look = await lookColours('Named');
    const colours = look.legends.flatMap((l) => l.rows).flatMap((r) => (r.colour ? [hexOf(r.colour)] : []));
    const inKey = keyed().filter((c) => colours.includes(c));
    expect("their key is the look's legend, under its field", inKey.length === Math.min(by.rows, 24) && (q<HTMLIFrameElement>('[data-slot="report-page"]')?.contentDocument?.querySelector('#pictures .key b')?.textContent ?? '').startsWith(by.field), { inKey: inKey.length, rows: by.rows });
    const whole = await Promise.all(images().map((i) => seen(i.src)));
    if (pictures) for (const [k, l] of whole.entries()) await writePicture(`look-${k + 1}`, l.canvas.toDataURL('image/png'));
    expect('the view and the play are as they were', state() === asWas && lookPicture.shown.value === 1 && lookPicture.look.value === 0, { before: asWas, after: state() });
    if (pictures) {
      q<HTMLIFrameElement>('[data-slot="report-page"]')?.contentDocument?.querySelector('#pictures')?.scrollIntoView();
      await wait(400);
      await writePicture('sheet-look', await windowPicture(viewport));
    }
    expect('a look with a row hidden leaves its solids out', (await pickLook('Named less one')) && keyed().filter((c) => colours.includes(c)).length === inKey.length - 1);
    const less = await Promise.all(images().map((i) => seen(i.src)));
    results.look_inked = [whole.map((w) => w.inked), less.map((w) => w.inked)];
    if (results.ground === 'none') expect('and there is less in them', less[0].inked < whole[0].inked, results.look_inked);
    if (pictures) await writePicture('look-less-one', less[0].canvas.toDataURL('image/png'));
    expect('with no look, the diggers at work again', (await pickLook('')) && JSON.stringify(keyed()) === JSON.stringify(plainKey) && (await Promise.all(images().map((i, k) => apart(i.src, was[k])))).every((x) => x.pixels === 0));
    await pickLook('Named');
  }

  // ---- In the workbook
  await press('[data-slot="report-shown"] button:last-of-type');
  await until(() => !!q('[data-slot="report-tab"][data-name="Pit pictures"]'), 60_000);
  await press('[data-slot="report-tab"][data-name="Pit pictures"]');
  const inBook = () => [...document.querySelectorAll<HTMLImageElement>('[data-slot="report-book-picture"]')];
  expect("the workbook's sheet has them", await until(() => inBook().length === days.length && inBook().every((i) => i.complete && i.naturalWidth === PICTURE.width)), inBook().length);
  expect('each is under its date, over nothing else', inBook().every((i) => {
    const [row, at] = [i.closest('tr')!, i.closest('td')!];
    const over = row.previousElementSibling?.children[at.cellIndex]?.textContent ?? '';
    const [box, cells] = [i.getBoundingClientRect(), [...document.querySelectorAll('[data-slot="report-cell"]')]];
    return /^\d+ \w+ \d{4}$/.test(over) && cells.every((c) => { const b = c.getBoundingClientRect(); return !c.textContent || b.bottom <= box.top + 1 || b.top >= box.bottom - 1 || b.right <= box.left + 1 || b.left >= box.right - 1; });
  }));
  if (pictures) {
    await wait(300);
    await writePicture('book-pictures', await windowPicture(viewport));
    await press('[data-slot="report-tab"][data-name="Gantt"]');
    await wait(300);
    await writePicture('book-gantt', await windowPicture(viewport));
  }

  // ---- Strings on show stay out of them, a solid seen through or not
  const lines = project.layers.find((l) => l.name === '7 block polygons');
  if (lines) {
    await press('[data-slot="report-shown"] button:first-of-type');
    await until(() => images().length === days.length);
    const [none, from] = [images().map((i) => i.src), viewport.wholePit()!];
    const plain = viewport.takePicture(from, days[0].hour);
    await show(await setLayerVisible(lines.id, true));
    for (let k = 0; k < 4; k++) await viewport.nextFrame();
    expect('the block polygons are on show in the view', viewport.overlay.visible && viewport.overlay.children.some((c) => c.visible));
    const over = viewport.takePicture(from, days[0].hour);
    // By their pixels: the same drawing twice can round a few of them another way.
    const same = async (what: string, a: string, b: string) => {
      const by = await apart(a, b);
      expect(what, by.pixels === 0, by);
    };
    await same('and in none of the pictures', over, plain);
    const seenThrough = viewport.content.children.filter((c) => c.visible && !c.userData.seeThrough);
    for (const c of seenThrough) c.userData.seeThrough = true;
    const through = viewport.takePicture(from, days[0].hour);
    for (const c of seenThrough) c.userData.seeThrough = false;
    await same('nor with the solids seen through', through, plain);
    await show(await setLayerVisible(lines.id, false));
    await still();
    await until(() => images().length === days.length);
    for (const [k, i] of images().entries()) await same(`with them off again picture ${k + 1} is as it was`, i.src, none[k]);
  }

  // ---- With a starting surface: given the topography the solids were cut from where it has none, its ground is in every picture
  const topo = project.objects.find((o) => o.kind === 'grid' && /^topo/i.test(o.name));
  if (results.ground === 'none' && topo) {
    await press('[data-slot="report-shown"] button:first-of-type');
    await until(() => images().length === days.length);
    const bare = images().map((i) => i.src);
    const { summary } = await runCommand('schedule.set', { schedule: schedule.id, parts: { surface: topo.id } });
    await show(summary);
    expect('with a starting surface, every picture is another', await until(() => images().length === days.length && images().every((i, k) => i.src !== bare[k]), 90_000));
    await still();
    expect('and none is pale blocks', !q<HTMLIFrameElement>('[data-slot="report-page"]')?.contentDocument?.querySelector('#pictures .key')?.textContent?.includes('Dug'));
    expect('the ground is off the view again as it was', JSON.stringify([viewport.groundShown !== null, play.ground.value === 1]) === JSON.stringify([q('[data-slot="schedule-timeline"]')?.dataset.ground === 'shown', q('[data-slot="schedule-timeline"]')?.dataset.ground === 'shown']), [viewport.groundShown !== null, play.ground.value, q('[data-slot="schedule-timeline"]')?.dataset.ground]);
    // All dug at the finish, so there's only ground: pale, and sand where it's dug, with none of the RLs' reds and blues.
    const finish = await seen(images()[days.length - 1].src);
    const { data } = finish.canvas.getContext('2d')!.getImageData(0, 0, finish.width, finish.height);
    let strongest = 0;
    let darkest = 255;
    for (let k = 0; k < data.length; k += 4) {
      strongest = Math.max(strongest, Math.max(data[k], data[k + 1], data[k + 2]) - Math.min(data[k], data[k + 1], data[k + 2]));
      darkest = Math.min(darkest, data[k], data[k + 1], data[k + 2]);
    }
    results.ground_colour = { strongest, darkest };
    expect('the ground is plain', strongest <= 80, results.ground_colour);
    expect('and its key says what the sand is', !!q<HTMLIFrameElement>('[data-slot="report-page"]')?.contentDocument?.querySelector('#pictures .key')?.textContent?.includes('Mined out'));
    if (pictures) for (const [k, i] of images().entries()) await writePicture(`ground-${k + 1}`, (await seen(i.src)).canvas.toDataURL('image/png'));
    results.ground_kb = images().map((i) => Math.round((i.src.length * 0.75) / 1024));
  }

  // ---- With their layer off
  await show(await setLayerVisible(own.id, false));
  expect('its layer off, it says which', await until(() => !!why()?.startsWith('its solids are on layers not on show: '), 60_000), why()?.slice(0, 40));
  if (failed.length) results.failed = failed;
  results.checked = failed.length === 0;
  return results;
}
