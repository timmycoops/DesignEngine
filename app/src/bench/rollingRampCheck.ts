// `--rolling-ramps`: a rolling ramp written and looked at as a planner would (decision 0142), on a made-up pit of four strips
// of eight 100 m blocks and five 10 m benches, the last of them coal. Down a bench a block from B1, a strip leaves 4 + 3 + 2 +
// 1 = 10 pieces standing, and the last strip's 10 stay. A mistake said on its line; the line's figures; what it ties and
// what stays on the pit; made from two picked blocks; its ground and the trucks' way out by step in Release logic and by
// date in Play, off and on; its waste hauled up it by truck, on the Hauls page; and a ramp up dumps built in lifts. With `--pictures <folder>`, stills. Counts and timings only.
// `--rolling-ramps time:<project.zdp>[|the line]`: a ramp line put on any project, on the pit and in Release logic, timed.
import { EditorView } from '@codemirror/view';
import type { DockviewApi } from 'dockview-react';
import { type HaulRouteView, newProject, openProject, projectSummary, type ProjectSummary, runCommand, scheduleCases, scheduleDumpsPage, scheduleHaulRoute, scheduleRelease, scheduleResults, scheduleSetup, setLayerVisible, tableModel, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { travelOf } from '../panels/haulSums';
import { showDumpsSheet } from '../workspace/dumpsSheet';
import { showHaulOnPit, showHaulsSheet } from '../workspace/haulsSheet';
import { goToHour } from '../workspace/scheduleDate';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showPanel } from '../workspace/Workspace';
import { frames, setValue } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const click = (selector: string) => q<HTMLButtonElement>(selector)?.click();
const FACES = [[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]];
const [STRIPS, BLOCKS, BENCHES] = [4, 8, 5];
const LINE = 'rolling ramp West: blocks B1 to B5';
const LEVEL = 'blocks level within 1 horizon';

export async function checkRollingRamps(viewport: Viewport, asked: string, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pick: (ids: string[]) => void, pictures: boolean) {
  const failed: string[] = [];
  const results: Record<string, unknown> = {};
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`rolling ramps: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
  };
  const until = async (test: () => unknown, ms = 10_000) => {
    const t0 = performance.now();
    while (!test() && performance.now() - t0 < ms) await wait(10);
    return !!test();
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(500);
    await writePicture(`rolling-ramps-${name}`, await windowPicture(viewport));
  };
  const state = () => q('[data-slot="dependency-pad"]')?.dataset.state ?? '';
  const editor = () => EditorView.findFromDOM(q('[data-slot="dependency-text"]')!)!;
  const text = () => editor().state.doc.toString();
  const said = () => all('[data-slot="dependency-text"] .cm-line').map((l) => l.querySelector('[data-slot="path-pad-said"]')?.textContent ?? '').at(-1) ?? '';
  const put = (words: string) => {
    const v = editor(), doc = v.state.toText(words);
    v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: doc }, selection: { anchor: doc.length }, userEvent: 'input.paste' });
    v.focus();
  };
  const sheet = (words: string) => all<HTMLButtonElement>('[data-slot="dependencies-sheets"] button').find((b) => b.textContent?.trim() === words)?.click();
  const caption = () => q('[data-slot="ramp-caption"]');
  const drawnAt = (at: number) => () => caption()?.dataset.state === 'shown' && Number(caption()?.dataset.at) === at;
  const goTo = async (step: number) => {
    setValue(q<HTMLInputElement>('[data-slot="release-slider"]'), String(step), 'input');
    return until(drawnAt(step), 60_000);
  };

  const api = dock();
  if (!api) return { error: 'no dock' };

  if (asked.startsWith('time:')) {
    const [path, line = 'rolling ramp West: blocks B1 to B40'] = asked.slice(5).split('|');
    showPanel(api, 'layers');
    let project = await openProject(path);
    const id = project.objects.find((o) => o.kind === 'schedule')!.id;
    // One set of the solids, the ones the schedule digs: a table with its own copy has the pit twice.
    const { layers } = await scheduleRelease(id, [], null);
    const own = project.layers.filter((l) => layers.includes(l.id) && / solids$/i.test(l.name)).map((l) => l.id);
    const shown = own.length ? own : layers;
    for (const l of project.layers) if (l.visible !== shown.includes(l.id)) project = await setLayerVisible(l.id, !l.visible);
    await show(project);
    const big = () => viewport.content.children.filter((g) => g.visible && (g.userData.triangles as number) >= 100_000);
    await until(() => !big().some((g) => !g.userData.detail), 120_000);
    // A mine saved with its seams out of order: named top down here, so put by name. Nothing is saved.
    const of = project.objects.find((o) => o.kind === 'table' && o.name === 'Blocks')?.id;
    if (of) {
      const levels = (await tableModel(of)).levels;
      const last = levels.at(-1)!;
      await runCommand('table.levels', { table: of, levels: [...levels.slice(0, -1), { ...last, positions: [...(last.positions ?? [])].sort() }] });
      await show(await projectSummary());
    }
    showPanel(api, 'schedule');
    pickSchedule(id);
    focusPart(id, 'dependencies');
    await until(() => q('[data-slot="dependency-text"] .cm-content'), 60_000);
    await until(() => said(), 60_000);
    const was = text();
    // The same view playing before there's a ramp, to compare in one sitting.
    sheet('Release logic');
    await until(() => q('[data-slot="release-clock"]')?.dataset.busy === 'no', 60_000);
    viewport.fitView();
    await goTo2(Number(q('[data-slot="release-clock"]')?.dataset.steps) * 0.2);
    click('[data-slot="release-play"]');
    results.playing_before = await frames(viewport, 5);
    results.drawn_before = viewport.drawnTriangleCount;
    click('[data-slot="release-play"]');
    sheet('Lines');
    await until(() => q('[data-slot="dependency-text"] .cm-content') && said(), 60_000);
    let t0 = performance.now();
    put(`${was}\n${line}`);
    await until(() => state() !== 'written');
    // The pause in typing is in it.
    await until(() => state() === 'written' && /standing/.test(said()), 60_000);
    results.written_ms = Math.round(performance.now() - t0);
    results.said = said();
    await until(() => q('[data-slot="dependency-key"]'), 60_000);
    await viewport.nextFrame();
    results.on_the_pit_ms = Math.round(performance.now() - t0);
    if (!/standing/.test(said())) return { ...results, why: q('[data-slot="dependency-problem"]')?.textContent, failed: ['the line is read'] };
    // Changed once it's there: the first also reads every solid's floor.
    t0 = performance.now();
    put(`${was}\n${line}, lag 1 day`);
    await until(() => state() !== 'written');
    await until(() => state() === 'written' && /standing/.test(said()), 60_000);
    results.changed_ms = Math.round(performance.now() - t0);
    viewport.fitView();
    await picture('large-line');
    t0 = performance.now();
    sheet('Release logic');
    await until(() => q('[data-slot="release-clock"]')?.dataset.busy === 'no', 60_000);
    results.release_ms = Math.round(performance.now() - t0);
    await until(() => caption()?.dataset.state === 'shown', 60_000);
    await viewport.nextFrame();
    results.with_ramps_ms = Math.round(performance.now() - t0);
    const steps = Number(q('[data-slot="release-clock"]')?.dataset.steps);
    results.steps = steps;
    results.asks = [];
    for (const share of [0.1, 0.3, 0.5, 0.7, 0.9]) {
      const at = Math.floor(steps * share);
      await goTo(at);
      const c = caption()!.dataset;
      (results.asks as unknown[]).push({ ms: Number(c.ms), digging: Number(c.digging), no_way: Number(c.noWay), legs: Number(c.legs) });
      if (share === 0.3 || share === 0.7) await picture(`large-release-${share * 100}`);
    }
    await goTo(Math.floor(steps * 0.2));
    results.triangles = viewport.triangleCount;
    click('[data-slot="release-play"]');
    results.playing_with = await frames(viewport, 5);
    results.drawn_with = viewport.drawnTriangleCount;
    click('[data-slot="release-play"]');
    click('[data-slot="release-ramps"]');
    await until(() => !caption());
    await goTo2(steps * 0.2);
    click('[data-slot="release-play"]');
    results.playing_without = await frames(viewport, 5);
    click('[data-slot="release-play"]');
    return { ...results, failed };
  }
  async function goTo2(step: number) {
    setValue(q<HTMLInputElement>('[data-slot="release-slider"]'), String(step), 'input');
    for (let i = 0; i < 3; i++) await viewport.nextFrame();
  }

  // ---- The pit ----
  await show(await newProject());
  const cells: { object: string; attribute: string; value: string }[] = [];
  const rows: string[] = [];
  const solids = new Map<string, string>();
  for (let s = 1; s <= STRIPS; s++)
    for (let b = 1; b <= BLOCKS; b++)
      for (let k = 1; k <= BENCHES; k++) {
        const coal = k === BENCHES;
        rows.push(`S${s},B${b},H${k},${coal ? '0,70000' : '50000,0'}`);
        const [x, y, z] = [300_000 + 100 * (b - 1), 7_500_000 + 50 * (s - 1), 200 - 10 * k];
        const vertices = Array.from({ length: 8 }, (_, c) => [x + (c & 1 ? 100 : 0), y + (c & 2 ? 50 : 0), z + (c & 4 ? 10 : 0)]);
        const name = `S${s} B${b} H${k}`;
        const object = (await runCommand('solid.from_mesh', { name, layer: coal ? 'Pit\\coal' : 'Pit\\waste', vertices, triangles: FACES })).record.outputs[0].id;
        solids.set(name, object);
        cells.push(...Object.entries({ strip: `S${s}`, block: `B${b}`, horizon: `H${k}`, material: coal ? 'coal' : 'waste' }).map(([attribute, value]) => ({ object, attribute, value })));
      }
  await runCommand('object.set_attributes', { cells });
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const dug = await table('Reserves', `Strip,Block,Horizon,Waste\\volume (m3),Coal\\tonnes (t)\n${rows.join('\n')}\n`);
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Strip' }, { name: 'Block' }, { name: 'Horizon' }] });
  const parts = {
    processes: await table('Processes', 'process,field,order,digs\nWaste,Waste\\volume,1,yes\nCoal,Coal\\tonnes,2,yes\n'),
    rates: await table('Rates', 'unit,process,rate\nEX1,Waste,1000\nEX2,Waste,1000\nEX3,Waste,800\nLD1,Coal,1500\n'),
    equipment: await table('Equipment', 'unit,class,calendar\nEX1,Digger,Site\nEX2,Digger,Site\nEX3,Digger,Site\nLD1,Loader,Site\n'),
    calendars: await table('Calendars', 'calendar,from,hours\nSite,2027-01-01,24\n'),
    dependencies: await table('Dependencies', 'rule\ndown the stack\n'),
  };
  const id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'dependencies');
  if (!(await until(() => q('[data-slot="dependency-text"] .cm-content')))) return { failed: ['Dependencies opens on its lines'] };
  viewport.fitView();
  const was = text();
  const changes = async () => (await projectSummary()).log.len;

  // ---- The line ----
  let made = await changes();
  put(`${was}\nrolling ramp West: blocks B1 to B9`);
  expect("a block the pit hasn't is said on its line and nothing is written", (await until(() => state() === 'errors')) && /B9/.test(said()) && (await changes()) === made, { state: state(), said: said() });
  await picture('1-mistake');
  put(`${was}\n${LINE}`);
  // 10 m a bench over 100 m a block.
  expect('the line is written, with what it leaves standing and how steep', (await until(() => state() === 'written' && /standing/.test(said()))) && /40 pieces left standing/.test(said()) && /10 % at its steepest/.test(said()) && (await changes()) === made + 1, said());
  const guide = () => q('[data-slot="dependency-says"]')?.textContent ?? '';
  expect('the guide says where and how tall', await until(() => /40 pieces left standing in 4 strips, 10 for good.*10 % at its steepest, on S1, its tallest step 10 m/.test(guide())), guide());
  expect('and offers a grade and a turn back', ['Give it a grade…', 'Turn it back…'].every((w) => all('[data-slot="dependency-act"]').some((b) => b.textContent?.trim() === w)), all('[data-slot="dependency-act"]').map((b) => b.textContent));
  // Strips 1 to 3's 30 pieces wait; the last strip's 10 stay.
  expect('what waits by it, what is first and what stays are on the pit', await until(() => q('[data-slot="dependency-key"]') && /30 leaves wait by it, on \d+ more, and 10 stay/.test(document.body.textContent ?? '')), document.body.textContent?.match(/\d+ leaves wait by it[^;]*/)?.[0]);
  click('[data-slot="dependency-zoom"]');
  await picture('2-line');
  put(`${was}\nrolling ramp West: from block B1 east, at 8 %`);
  await until(() => state() === 'written' && /standing/.test(said()) && !/40 pieces/.test(said()));
  results.at_8 = said();
  await picture('3-at-a-grade');
  // Part way along it goes down both ways: 19 pieces a strip.
  put(`${was}\nrolling ramp Middle: blocks B4 to B8`);
  expect('a ramp that starts part way goes down both ways', await until(() => state() === 'written' && /76 pieces left standing/.test(said())), said());
  await until(() => q('[data-slot="dependency-key"]') && /57 leaves wait by it/.test(document.body.textContent ?? ''));
  await picture('3a-both-ways');
  // ---- Blocks kept level ----
  // On its own, each bench below the first waits for the one above it in each block beside: 7 pairs a strip both ways, 4
  // benches, 4 strips.
  made = await changes();
  put(`${was}\nblocks level within 5 metres`);
  expect("a word that isn't a level is said on its line", (await until(() => state() === 'errors')) && /metres/.test(said()) && (await changes()) === made, said());
  put(`${was}\n${LEVEL}`);
  expect('blocks kept level say what they link', (await until(() => state() === 'written' && /224 links/.test(said()))) && !/left out/.test(said()) && (await changes()) === made + 1, said());
  await until(() => q('[data-slot="dependency-key"]') && /128 leaves wait by it, on 32 more/.test(document.body.textContent ?? ''));
  await picture('3b-level');
  // Block 1 right down before block 2 starts.
  put(`${was}\nS1 / B1 before S1 / B2\n${LEVEL}`);
  // Block 1's four lower benches would each wait for block 2.
  expect('links that would loop are left out and counted', await until(() => state() === 'written' && /220 links/.test(said()) && /4 left out/.test(said())), said());
  await picture('3c-left-out');
  put(was);
  await until(() => state() !== 'written');
  await until(() => state() === 'written' && text() === was);
  viewport.fitView();

  // ---- From the pit ----
  made = await changes();
  pick([solids.get('S1 B1 H1')!]);
  await until(() => q('[data-slot="dependency-pick"]')?.dataset.picked === '1');
  click('[data-slot="dependency-pick-first"]');
  await until(() => q('[data-slot="dependency-pick"]')?.dataset.stage === 'then' && q('[data-slot="dependency-pick"]')?.dataset.picked === '0');
  pick([solids.get('S2 B5 H1')!]);
  await until(() => !q<HTMLButtonElement>('[data-slot="dependency-pick-ramp"]')?.disabled);
  await picture('4-picked');
  click('[data-slot="dependency-pick-ramp"]');
  expect('two blocks picked are a ramp down from one to the other', (await until(() => state() === 'written' && /40 pieces left standing/.test(said()))) && text().split('\n').at(-1) === 'rolling ramp Ramp 1: blocks B1 to B5' && (await changes()) === made + 1, { text: text(), said: said() });

  // ---- Release logic ----
  sheet('Release logic');
  expect('Release logic has the ramps on show', await until(() => caption()?.dataset.state === 'shown'), caption()?.dataset.state);
  const steps = Number(q('[data-slot="release-clock"]')?.dataset.steps);
  let [least, legs] = [Infinity, 0];
  let trapped = 0;
  for (let k = 0; k < steps; k++) {
    if (!(await goTo(k))) break;
    trapped += Number(caption()?.dataset.noWay);
    least = Math.min(least, Number(caption()?.dataset.digging));
    legs = Math.max(legs, Number(caption()?.dataset.legs));
  }
  results.release = { steps, most_legs: legs };
  expect('every step has something dug and a way out of all of it', trapped === 0 && least > 0 && legs > 0, { trapped, least, legs });
  await goTo(0);
  expect('on step 1 the ramp stands in strip 1 alone or with what else is started', /^S1/.test(caption()?.dataset.strips ?? ''), caption()?.dataset.strips);
  for (const share of [0.3, 0.6]) {
    await goTo(Math.floor(steps * share));
    await picture(`5-release-${share * 100}`);
  }
  pick([solids.get('S4 B1 H5')!]);
  expect('a piece that stays says so when picked', await until(() => /left standing by rolling ramp Ramp 1/.test(q('[data-slot="release-why-stays"]')?.textContent ?? '')), q('[data-slot="release-why"]')?.textContent);
  pick([solids.get('S1 B1 H5')!]);
  expect('and one that waits, what for', await until(() => /waits? for|waited for/.test(q('[data-slot="release-why-task"]')?.textContent ?? '')), q('[data-slot="release-why"]')?.textContent);
  await picture('6-picked');
  pick([]);
  click('[data-slot="release-ramps"]');
  expect('Ramps takes them off', await until(() => !caption()));
  await picture('7-off');
  click('[data-slot="release-ramps"]');
  expect('and puts them back', await until(() => caption()?.dataset.state === 'shown'));
  sheet('Lines');

  // ---- Play ----
  await runCommand('schedule.run', { schedule: id });
  await show(await projectSummary());
  click('[data-slot="scenario-tab"][data-part="play"]');
  expect('Play has them too', await until(() => q('[data-slot="schedule-timeline"]')?.dataset.visible === 'yes' && caption()?.dataset.state === 'shown', 20_000), caption()?.dataset.state);
  const end = Number(q('[data-slot="schedule-timeline"]')?.dataset.end);
  let most = 0;
  // By hand, apart from the engine: a block's floor is under what's done from the top down; trucks go a bench at most between
  // blocks beside each other, along a strip or across, to a block nothing is dug from or a strip's end a bench down.
  let run = (await scheduleResults(id))!;
  const byHand = (hour: number) => {
    // Each run lists its leaves in its own order.
    const place = run.leaves.map((l) => l.map((w) => Number(w.slice(1)) - 1));
    const gone = Array.from({ length: STRIPS }, () => Array.from({ length: BLOCKS }, () => Array<boolean>(BENCHES).fill(false)));
    const digging: number[][] = [];
    run.tasks.leaf.forEach((leaf, k) => {
      const [s, b, h] = place[leaf];
      if (run.tasks.finish[k] <= hour) gone[s][b][h] = true;
      else if (run.tasks.start[k] <= hour) digging.push([s, b]);
    });
    const down = gone.map((strip) => strip.map((h) => (h.includes(false) ? h.indexOf(false) : BENCHES)));
    const open = down.map((strip, s) => strip.map((d, b) => d === 0 || (d === 1 && (b === 0 || b === BLOCKS - 1 || s === 0 || s === STRIPS - 1))));
    for (let more = true; more; ) {
      more = false;
      for (let s = 0; s < STRIPS; s++)
        for (let b = 0; b < BLOCKS; b++)
          if (!open[s][b] && [[s - 1, b], [s + 1, b], [s, b - 1], [s, b + 1]].some(([p, q]) => open[p]?.[q] && Math.abs(down[p][q] - down[s][b]) <= 1)) open[s][b] = more = true;
    }
    return { digging: digging.length, none: digging.filter(([s, b]) => !open[s][b]).length };
  };
  const through = async (name: string) => {
    const wrong: unknown[] = [];
    const many = 24, end = Number(q('[data-slot="schedule-timeline"]')?.dataset.end);
    trapped = 0;
    most = 0;
    for (let k = 0; k < many; k++) {
      const hour = Math.round((end * k) / many) + 0.5;
      goToHour(hour);
      if (!(await until(drawnAt(hour)))) {
        failed.push(`the way out at hour ${hour} never came`);
        break;
      }
      const [digging, none] = [Number(caption()?.dataset.digging), Number(caption()?.dataset.noWay)];
      const hand = byHand(hour);
      if (hand.digging !== digging || hand.none !== none) wrong.push({ hour, digging, none, hand });
      trapped += none;
      most = Math.max(most, digging);
      if (k === 8 || k === 16) await picture(`${name}-${k}`);
    }
    return wrong;
  };
  const wrong = await through('8-play');
  // Nothing yet keeps a strip's blocks level as they're dug, so a digger can be let into a hole.
  results.run = { most_at_once: most, trapped };
  expect('through the run, what is dug and has no way out is as worked out by hand', wrong.length === 0 && most >= 2 && most <= 4 && trapped > 0, wrong);
  results.playing = await (async () => {
    goToHour(end * 0.2);
    click('[data-slot="timeline-play"]');
    const f = await frames(viewport, 3);
    click('[data-slot="timeline-play"]');
    return f;
  })();
  // The same with the strip's blocks kept level.
  const ragged = trapped;
  click('[data-slot="scenario-tab"][data-part="dependencies"]');
  await until(() => q('[data-slot="dependency-text"] .cm-content') && said(), 20_000);
  const ramped = text();
  put(`${ramped}\n${LEVEL}`);
  expect('blocks kept level go with a ramp', await until(() => state() === 'written' && /links/.test(said()), 20_000), said());
  results.level_with_a_ramp = said();
  await runCommand('schedule.run', { schedule: id });
  await show(await projectSummary());
  click('[data-slot="scenario-tab"][data-part="play"]');
  await until(() => q('[data-slot="schedule-timeline"]')?.dataset.visible === 'yes' && caption()?.dataset.state === 'shown', 20_000);
  run = (await scheduleResults(id))!;
  const wrongLevel = await through('8b-level');
  results.run_level = { most_at_once: most, trapped, end: Number(q('[data-slot="schedule-timeline"]')?.dataset.end), end_before: end };
  expect('kept level, everything dug has a way out, as worked out by hand', wrongLevel.length === 0 && ragged > 0 && trapped === 0, { wrongLevel, trapped });
  click('[data-slot="show-ramps"]');
  expect('and Show takes them off', await until(() => !caption()));
  click('[data-slot="scenario-tab"][data-part="dependencies"]');
  await until(() => q('[data-slot="dependency-text"] .cm-content') && said(), 20_000);
  put(ramped);
  await until(() => state() !== 'written');
  await until(() => state() === 'written' && text() === ramped);

  // ---- Options side by side (RR3) ----
  // By hand: from block k down 5 benches a strip leaves 4 + 3 + 2 + 1 pieces, and as many again behind it, 4 in the first block
  // there, 3 in the next, as far as the strip goes: 10, 14, 17 and 19.
  click('[data-slot="scenario-tab"][data-part="dependencies"]');
  await until(() => q('[data-slot="dependency-text"] .cm-content') && said(), 20_000);
  const last = editor().state.doc.length;
  editor().dispatch({ selection: { anchor: last } });
  editor().focus();
  const other = () => all('[data-slot="dependency-act"]').find((b) => b.textContent?.trim() === 'Try other first blocks…');
  expect('the ramp line offers its other first blocks', await until(other), all('[data-slot="dependency-act"]').map((b) => b.textContent));
  other()?.click();
  const starts = () => all('[data-slot="ramp-start"]').map((r) => `${r.dataset.block} ${r.dataset.can} ${r.dataset.pieces}`);
  expect('each first block is tried, and what it leaves standing', await until(() => q('[data-slot="ramp-cases"]')?.dataset.state === 'shown', 20_000) && JSON.stringify(starts().slice(0, 4)) === JSON.stringify(['B1 no 40', 'B2 yes 56', 'B3 yes 68', 'B4 yes 76']) && q('[data-slot="ramp-cases"]')?.dataset.on === '3', starts());
  expect('those that run out of blocks say so', all('[data-slot="ramp-start"][data-can="no"]').slice(1).every((r) => (r.lastElementChild?.textContent ?? '').length > 5) && starts().length === 8, all('[data-slot="ramp-start"]').map((r) => r.lastElementChild?.textContent));
  await picture('9-options');
  made = await changes();
  all<HTMLButtonElement>('[data-slot="ramp-cases-way"] button').find((b) => b.textContent?.trim() === 'Both')?.click();
  await until(() => starts().length > 8);
  const both = Number(q('[data-slot="ramp-cases"]')?.dataset.on);
  expect('and the other way along the strip', both === 7, starts());
  click('[data-slot="ramp-cases-make"]');
  expect('a case is made for each', await until(() => all('[data-slot="cases-list-row"]').length === both + 1, 20_000), all('[data-slot="cases-list-row"]').map((r) => r.dataset.case));
  results.changes_to_make = (await changes()) - made;
  await until(() => !q<HTMLButtonElement>('[data-slot="cases-run"]')?.disabled);
  click('[data-slot="cases-run"]');
  await until(() => q('[data-slot="cases-page"]')?.dataset.toRun === '0', 60_000);
  const cases = await scheduleCases(id);
  // The last strip's coal under its ramp: the bottom bench of the blocks behind the ramp's foot, 70,000 t each.
  const left = (name: string) => cases.cases.find((c) => c.name === name)?.run?.measures?.left;
  const lefts = [cases.base?.measures?.left, ...['B2', 'B3', 'B4'].map((b) => left(`Ramp 1 from ${b}`)), left('Ramp 1 from B8, the other way')];
  expect('what is left under the last ramp is as worked out by hand', JSON.stringify(lefts) === JSON.stringify([280_000, 350_000, 420_000, 490_000, 280_000]), lefts);
  const shownLeft = () => all('[data-slot="cases-row"] [data-measure="left"]').map((c) => Number(c.dataset.value));
  expect('and shown a case', await until(() => shownLeft()[0] === 280_000 && shownLeft().includes(490_000)), shownLeft());
  click('[data-slot="cases-list-row"][data-case="Ramp 1 from B2"]');
  expect("a case has its ramps strip by strip", await until(() => all('[data-slot="ramps-card"] [data-slot="ramp-strip"]').length === STRIPS), q('[data-slot="ramps-card"]')?.textContent);
  expect('and it is said that they leave different coal', !!q('[data-slot="cases-left-note"]'));
  await picture('10-cases');
  all<HTMLButtonElement>('[data-slot="cases-sheets"] button').find((b) => b.textContent?.trim() === 'Compare')?.click();
  await until(() => q('[data-slot="compare"]')?.dataset.state === 'done', 60_000);
  expect('Compare has both runs of each strip', await until(() => q('[data-slot="ramps-card"] tbody tr')?.children.length === 5), q('[data-slot="ramps-card"]')?.textContent);
  expect('and says the case leaves 70,000 t more', /leaves 70,000 t more coal/.test(q('[data-slot="compare-lead"]')?.dataset.lead ?? ''), q('[data-slot="compare-lead"]')?.dataset.lead);
  await picture('11-compare');

  // ---- Hauled up it (RR4) ----
  // A road at the pit's top level, 150 m off its west end, to a dump south of it. By hand every ramp leg is up at 10 % at most.
  const at = (points: number[][]) => points.map(([x, y, z]) => [300_000 + x, 7_500_000 + y, z]);
  await runCommand('string.create', { name: 'Top road', layer: 'Roads', points: at([[-150, 200, 200], [-150, -400, 200], [-300, -600, 200]]) });
  const tip = at(Array.from({ length: 8 }, (_, k) => [k & 1 ? -200 : -400, k & 2 ? -500 : -700, k & 4 ? 200 : 180]));
  const spoil = (await runCommand('solid.from_mesh', { name: 'Out of pit', layer: 'Dumps', vertices: tip, triangles: FACES })).record.outputs[0].id;
  await runCommand('object.set_attributes', { cells: [{ object: spoil, attribute: 'dump', value: 'Out' }] });
  const spoils = await table('Spoil', 'Dump,room (m3)\nOut,20000000\n');
  await runCommand('table.levels', { table: spoils, levels: [{ name: 'Dump' }] });
  const haul = {
    dumps: spoils,
    processes: await table('Truck processes', 'process,field,order,digs,truck load\nWaste,Waste\\volume,1,yes,waste\nCoal,Coal\\tonnes,2,yes,\n'),
    trucks: await table('Trucks', 'fleet,from,trucks,calendar,waste,coal,fixed minutes,site factor\n793F,,20,Site,90,180,4.5,0.85\n'),
    tips: await table('Tips', 'process,where,dumps,pick,swell\nWaste,,,,1.25\n'),
    roads: await table('Roads', 'road,from,to,limit,resistance\nTop road,,,,\n'),
    speeds: await table('Speeds', 'fleet,grade,loaded,empty\n,-10,26,34\n,0,32,40\n,10,12,24\n'),
  };
  await runCommand('schedule.set', { schedule: id, parts: haul });
  await show(await projectSummary());
  const roadsSaid = (await scheduleSetup(id)).check.find((l) => l.title === 'Roads and worked-out cycle times');
  expect('the check says loads go up the ramps', !!roadsSaid?.ok && /go up the rolling ramps/.test(roadsSaid.said), roadsSaid);
  await runCommand('schedule.run', { schedule: id });
  await show(await projectSummary());
  const hauled = (await scheduleResults(id))!;
  const ways: { unit: string; day: number; way: HaulRouteView; up: number }[] = [];
  for (let day = 0; 24 * day + 12 < hauled.end_hour; day++)
    for (const unit of ['EX1', 'EX2', 'EX3']) {
      const way = await scheduleHaulRoute(id, unit, 24 * day + 12).catch(() => null);
      if (way?.at) ways.push({ unit, day, way, up: way.legs.filter((l) => l.on === 'ramp').reduce((a, l) => a + l.metres, 0) });
    }
  const off = ways.filter(({ way }) => Math.abs((travelOf(way) + 4.5) / 0.85 - way.cycle) > 1e-6 || way.legs.some((l) => l.on === 'ramp' && Math.abs(l.rise) > 0.1 * l.metres + 1e-6));
  results.hauled = { days: Math.ceil(hauled.end_hour / 24), looked_at: ways.length, up_a_ramp: ways.filter((w) => w.up > 0).length, no_way_out: ways.filter((w) => w.way.legs.some((l) => l.on === 'lifted')).length, longest: Math.max(...ways.map((w) => w.up)) };
  expect("each load's legs add up to its cycle, none over 10 % on a ramp", ways.length > 20 && off.length === 0 && ways.some((w) => w.up >= 300), { off: off.slice(0, 2), ...(results.hauled as object) });
  const longest = ways.reduce((a, w) => (w.up > a.up ? w : a));
  focusPart(id, 'hauls');
  showHaulsSheet('result');
  showHaulOnPit(true);
  await until(() => q('[data-slot="hauls-day"]'), 20_000);
  setValue(q<HTMLSelectElement>('[data-slot="hauls-unit"]') as HTMLSelectElement, longest.unit, 'change');
  setValue(q<HTMLInputElement>('[data-slot="hauls-day"]') as HTMLInputElement, String(longest.day), 'input');
  const legRows = () => all('[data-slot="hauls-leg"]').map((l) => l.firstElementChild?.textContent ?? '');
  expect('the ramp is a leg of the way', await until(() => q('[data-slot="hauls-route-body"]')?.dataset.at === longest.way.at && legRows().some((w) => /^Rolling ramp, up /.test(w)) && legRows().includes('Over the ground')), legRows());
  expect('and it is drawn on the pit', await until(() => viewport.routePoints === longest.way.legs.concat(longest.way.back).reduce((a, l) => a + l.points.length, 0) && viewport.routeInView), viewport.routePoints);
  await picture('12-hauled');

  // ---- Up the dumps (RR5) ----
  // Four strips of eight blocks and five 10 m lifts south of the pit, a ramp up a lift a block from B1. By hand a strip leaves
  // lifts 2 to 5 of B1, 3 to 5 of B2, 4 and 5 of B3 and 5 of B4 open, and what's over a strip's ramp waits for the next strip to be as high.
  const LIFTS = 5;
  const over = (b: number, l: number) => l > b;
  const dumpCells: typeof cells = [];
  const dumpRows = ['Strip,Block,Lift,room (m3)'];
  for (let s = 1; s <= STRIPS; s++)
    for (let b = 1; b <= BLOCKS; b++)
      for (let l = 1; l <= LIFTS; l++) {
        const vertices = at(Array.from({ length: 8 }, (_, c) => [100 * (b - (c & 1 ? 0 : 1)), -150 - 80 * (s - (c & 2 ? 1 : 0)), 200 + 10 * (l - (c & 4 ? 0 : 1))]));
        const object = (await runCommand('solid.from_mesh', { name: `D${s} B${b} L${l}`, layer: 'Dumps\\with a ramp', vertices, triangles: FACES })).record.outputs[0].id;
        dumpCells.push(...Object.entries({ strip: `D${s}`, block: `B${b}`, lift: `L${l}` }).map(([attribute, value]) => ({ object, attribute, value })));
        dumpRows.push(`D${s},B${b},L${l},80000`);
      }
  await runCommand('object.set_attributes', { cells: dumpCells });
  const built = await table('Dump in lifts', `${dumpRows.join('\n')}\n`);
  await runCommand('table.levels', { table: built, levels: [{ name: 'Strip' }, { name: 'Block' }, { name: 'Lift' }] });
  await runCommand('schedule.set', {
    schedule: id,
    parts: {
      dumps: built,
      tips: await table('Tips in order', 'process,where,dumps,pick,swell\nWaste,,,order,1.25\n'),
      releases: await table('Dump releases', 'dump,after dump,ramp,up\n,strip: same; lift: -1,,\n,,Dump road,"from block B1 east, at 10 %"\n'),
      roads: null,
      speeds: null,
      trucks: null,
    },
  });
  // The other dump goes, so the view is on these two.
  await runCommand('object.delete', { object: spoil });
  const ran = await runCommand('schedule.run', { schedule: id });
  await show(await projectSummary());
  const way = ran.record.messages.find((m) => m.startsWith('A way up the dumps')) ?? '';
  expect('every load on the dumps has a way up', /every dump block tipped in had a way up/.test(way), way);
  const dumpPage = await scheduleDumpsPage(id);
  const upDumps = dumpPage.releases[1]?.ramp;
  expect('ten blocks left open a strip, at 10 % from the solids', upDumps?.pieces === 10 * STRIPS && upDumps.stays === 10 && Math.abs((upDumps.grade ?? 0) - 10) < 1e-6, upDumps);
  const filled = dumpPage.run!.blocks;
  const block = (s: number, b: number, l: number) => filled.name.indexOf(`D${s} › B${b} › L${l}`);
  const early: string[] = [];
  let buried = 0;
  for (let s = 1; s <= STRIPS; s++)
    for (let b = 1; b <= BLOCKS; b++)
      for (let l = 1; l <= LIFTS; l++) {
        const first = filled.first[block(s, b, l)];
        if (!over(b, l) || !first) continue;
        buried++;
        const next = Array.from({ length: BLOCKS }, (_, k) => k + 1).filter((k) => !over(k, l));
        if (s === STRIPS || next.some((k) => !filled.full[block(s + 1, k, l)] || filled.full[block(s + 1, k, l)] > first)) early.push(filled.name[block(s, b, l)]);
      }
  results.dump_ramp = { used: filled.first.filter(Boolean).length, of: filled.name.length, buried };
  expect("nothing is tipped over a strip's ramp till the next strip is as high, and some is after", early.length === 0 && buried > 0, { early, buried });
  click('[data-slot="scenario-tab"][data-part="play"]');
  await until(() => q('[data-slot="schedule-timeline"]')?.dataset.visible === 'yes', 20_000);
  viewport.fitView();
  const runEnd = Number(q('[data-slot="schedule-timeline"]')?.dataset.end);
  for (const share of [0.25, 0.5, 0.75]) {
    goToHour(runEnd * share);
    expect(`the dumps rise with it at ${100 * share} %`, await until(() => viewport.dumpsNow().there > 0));
    await picture(`13-dumps-${100 * share}`);
  }
  focusPart(id, 'dumps');
  showDumpsSheet('releases');
  await until(() => q('[data-slot="dumps-ramp"]')?.dataset.open === String(10 * STRIPS));
  await picture('14-dump-releases');
  expect('the check still passes', (await scheduleSetup(id)).check.every((l) => l.ok || !l.refuses));
  return { ...results, failed };
}
