// `--schedule <project.zdp>`: a schedule set up, run and played on the Schedule side as Tim would (0120 workstream 2b,
// 0123 SS1). A new project, a small reserves table imported (six strips of four blocks, seams U and L, scheduled waste
// and coal) and its levels set, and a box solid for each of its 48 leaves on the Blocks layer; then on the Schedule side:
// New schedule of it; its processes typed in (Waste dig and Coal dig, each linked to
// its field); EX1 a PC5500 counted 2 doing Waste dig at 1,000 BCM/h and LD1 doing Coal dig at 500 t/h, made with New
// unit and their cards; the Site calendar filled a month at a time and a CSV read in (one date changed, one added); the
// dependencies' three rules counted, one switched off and on, a loop made and named in the check, then taken out; the
// groups (0122): blocks picked on the plan put in Area North, rows for South and Mining group every Area settings › n,
// the check counting them, the plan coloured by a grouping and the parameter columns offered in the lists; the
// check passing with capacity; Run schedule, its output on Results; the run played in the view on its 48 solids,
// stepped a period on and back by button and key, played and paused (the dock folded while it plays), a copy made and
// picked and the date kept picking back; the event log opened on the Tables side; then the project saved at the path
// given and opened again, the schedule still ready. With `--pictures <folder>`, the window at each stage. Prints counts,
// names and timings only.
import type { DockviewApi } from 'dockview-react';
import * as THREE from 'three/webgpu';
import { newProject, openProject, projectSummary, type ProjectSummary, runCommand, saveProject, scheduleOutlines, scheduleResults, scheduleSetup, scheduleSolidLeaves, scheduleTask, setLooks, snapRay, undo, type Vec3, writePicture } from '../bridge';
import type { SectionView } from '../viewport/section';
import type { Viewport } from '../viewport/Viewport';
import { dateHour, goToHour } from '@/workspace/scheduleDate';
import { itemNow } from '../workspace/tablesSide';
import { showPanel } from '../workspace/Workspace';
import { focusPart, openSchedule, pickedSchedule, pickSchedule } from '../workspace/scheduleSide';
import { sideNow } from '../workspace/sideNow';
import { showDependenciesSheet } from '../workspace/releaseSheet';
import { windowPicture } from './windowPicture';
import { play } from '../viewport/schedulePlay';
import { offLook } from './lookScan';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
type Show = (summary: ProjectSummary) => Promise<void> | undefined;

async function until<T>(get: () => T | null | undefined | false, ms = 20_000): Promise<T | null> {
  for (let k = 0; k < ms / 100; k++) {
    const got = get();
    if (got) return got;
    await wait(100);
  }
  return null;
}

const q = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector<T>(sel);
const page = () => q('[data-slot="schedule-setup"]');
/** A button of the page by its words. */
const button = (words: string, within = '[data-slot="schedule-setup"]') => [...document.querySelectorAll<HTMLButtonElement>(`${within} button`)].find((b) => b.textContent?.trim() === words) ?? null;
/** A box typed in as a person would: focused, its words set, then left (which keeps it). */
const type = async (el: HTMLInputElement | null, words: string) => {
  if (!el) return false;
  el.focus();
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(el, words);
  el.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(60);
  // Left as a person leaves it; a window without the keyboard's focus never gave it focus, so it's told it's left.
  if (document.activeElement === el) el.blur();
  else el.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  await wait(60);
  return true;
};
const choose = (el: HTMLSelectElement | null, value: string) => {
  if (!el) return false;
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(el, value);
  el.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
};
const grid = (part: string, nth = 0) => document.querySelectorAll<HTMLElement>(`[data-slot="setup-grid"][data-part="${part}"]`)[nth] ?? null;
const rowsIn = (part: string, nth = 0) => Number(grid(part, nth)?.dataset.rows ?? -1);
const boxIn = (part: string, label: string, nth = 0) => grid(part, nth)?.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`) ?? null;
const selectIn = (part: string, label: string, nth = 0) => grid(part, nth)?.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`) ?? null;
/** A setup table's cell as the engine has it, from the open scenario's setup (row from 0, column by name). */
let setupNow: { tables: { part: string; columns: { name: string }[]; rows: string[][] }[] } | null = null;
const cellOf = (part: string, row: number, column: string) => {
  const t = setupNow?.tables.find((x) => x.part === part);
  const i = t ? t.columns.findIndex((c) => c.name.toLowerCase() === column.toLowerCase()) : -1;
  return t && i >= 0 ? (t.rows[row]?.[i] ?? '') : '';
};
/** What the page's last edit said, for a failure's detail. */
const saidNow = () => q('[data-slot="schedule-ribbon-said"]')?.textContent?.slice(0, 400) ?? '';
/** A choice's button by its words, clicked. */
const pickChoice = (slot: string, words: string) => [...(q(`[data-slot="${slot}"]`)?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find((b) => b.textContent?.trim() === words)?.click();
/** A part of the scenario open, its tab on the ribbon (0132); the calendars through its Scenario page's Edit. */
const TABS: Record<string, string> = { Processes: 'processes', Units: 'equipment', Dependencies: 'dependencies', Groups: 'groups', Settings: 'scenario', Reporting: 'reporting', Output: 'output', Play: 'play' };
const tabOf = (id: string) => q<HTMLButtonElement>(`[data-slot="scenario-tab"][data-part="${id}"]`);
const showCard = (name: string) => {
  // Every unit's rates side by side, under Equipment's Across units (0149).
  if (name === 'All rates') return focusPart(pickedSchedule(), 'rates');
  if (name === 'Calendars') {
    tabOf('scenario')?.click();
    setTimeout(() => q<HTMLButtonElement>('[data-slot="schedule-tables-row"][data-part="calendars"] [data-slot="schedule-input-edit"]')?.click(), 150);
    return;
  }
  tabOf(TABS[name] ?? name.toLowerCase())?.click();
};
/** Reporting's sheet, from the ribbon's Show group. */
const reportingSheet = (words: string) => [...document.querySelectorAll<HTMLButtonElement>('[data-slot="reporting-sheets"] button')].find((b) => b.textContent?.trim() === words)?.click();
/** A right-click on an element, then a line of its menu by its words. */
const rightClick = async (el: HTMLElement | null, line: string) => {
  if (!el) return false;
  const at = el.getBoundingClientRect();
  el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2, clientX: at.left + 20, clientY: at.top + at.height / 2 }));
  const item = await until(() => q(`[data-slot="right-click-line"][data-line="${line}"]`), 5_000);
  item?.click();
  return !!item;
};
/** The tree's inputs of a role, name:readers. */
const inputsOf = (role: string) => [...document.querySelectorAll<HTMLElement>(`[data-slot="schedule-input"][data-role="${role}"]`)].map((i) => `${i.dataset.name}:${i.dataset.readers}`);
const marks = () => Object.fromEntries([...document.querySelectorAll<HTMLElement>('[data-slot="scenario-tab"]')].map((p) => [p.dataset.part, p.dataset.mark]));

const RESERVES = (() => {
  const lines = ['Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t),Scheduled\\Coal\\ash (%)'];
  for (let s = 1; s <= 6; s++) for (let b = 1; b <= 4; b++) for (const [seam, waste, coal, ash] of [['U', 300000, 40000, 12], ['L', 180000, 52000, 18]] as const) lines.push(`S${s},B${b},${seam},${waste},${coal},${ash}`);
  return `${lines.join('\n')}\n`;
})();
const CALENDAR_CSV = 'calendar,from,hours,availability,utilisation,count,note\nSite,2027-03-01,20,85,80,,Wet season\nSite,2028-01-01,24,90,85,,\n';

/** The view's own handles, for the steps that click in it (0123, SS5). */
interface InView {
  section: () => SectionView | null;
  selection: () => string[];
  pick: (ids: string[]) => void;
}

interface GroundCheck {
  expect: (what: string, ok: boolean, detail?: unknown) => void;
  show: Show;
  picture?: ((name: string) => Promise<void>) | null;
  timeline: () => HTMLElement | null;
  goTo: (t: number) => Promise<void>;
  end: number;
}

/** The date dragged to `t`. */
async function slide(t: number) {
  const s = q<HTMLInputElement>('[data-slot="timeline-slider"]');
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(s, String(t));
  s?.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(150);
}

/**
 * The mined-out topography, the period outlines and Make (0123, SS6), on a survey at RL 10 over the blocks: 24 columns of
 * 100 by 50 m, the U block's floor at RL 0 and the L block's at RL -20.
 */
async function checkGround(viewport: Viewport, { expect, show, picture, timeline, goTo, end }: GroundCheck) {
  const id = pickedSchedule() ?? '';
  const was = (await scheduleSetup(id)).parts.find((p) => p.part === 'surface')?.id ?? null;
  const surveyed = await runCommand('surface.from_mesh', { name: 'Survey over the pit', layer: 'Surveys', vertices: [[-50, -50, 10], [450, -50, 10], [450, 350, 10], [-50, 350, 10]], triangles: [[0, 1, 2], [0, 2, 3]] });
  const over = surveyed.record.outputs[0].id;
  await show((await runCommand('schedule.set', { schedule: id, parts: { surface: over } })).summary);
  const shown = await until(() => (timeline()?.dataset.ground === 'shown' && viewport.groundSurface === over ? true : null));
  const survey = () => viewport.content.children.find((g) => g.name === 'Survey over the pit');
  expect('Mined-out on from the start: the ground drawn in place of the survey', !!shown && survey()?.visible === false && viewport.groundShown !== null, { ground: timeline()?.dataset.ground, survey: survey()?.visible });

  // The survey seen through, as a topography often is: the ground in its place stays solid.
  await setLooks([over], null, 0.2);
  await show(await projectSummary());
  const solid = survey()?.userData.seeThrough === true && viewport.groundShown?.userData.seeThrough === false;
  expect('over a see-through survey the ground is solid', solid, { survey: survey()?.userData.seeThrough, ground: viewport.groundShown?.userData.seeThrough });
  await setLooks([over], null, 1);
  await show(await projectSummary());

  // Every column's middle at five dates: the lowest floor whose block's digging has started, else the survey.
  const results = await scheduleResults(id);
  const found = await scheduleSolidLeaves(id);
  const o = viewport.origin;
  if (!results || !shown) return;
  const starts = results.leaves.map(() => Infinity);
  const finishes = results.leaves.map(() => -Infinity);
  results.tasks.leaf.forEach((l, k) => {
    starts[l] = Math.min(starts[l], results.tasks.start[k]);
    finishes[l] = Math.max(finishes[l], results.tasks.finish[k]);
  });
  const columns = new Map<string, { x: number; y: number; floors: { z: number; start: number; finish: number }[] }>();
  found.leaf.forEach((l) => {
    const [strip, block, seam] = results.leaves[l];
    const at = columns.get(`${strip} ${block}`) ?? { x: 100 * Number(block.slice(1)) - 50, y: 50 * Number(strip.slice(1)) - 25, floors: [] };
    at.floors.push({ z: seam === 'U' ? 0 : -20, start: starts[l], finish: finishes[l] });
    columns.set(`${strip} ${block}`, at);
  });
  let wrong = 0;
  let dugThen = 0;
  for (const share of [0, 0.2, 0.45, 0.7, 1]) {
    await goTo(end * share);
    const now = play.now.value as number;
    for (const c of columns.values()) {
      const expected = Math.min(10, ...c.floors.filter((f) => f.start <= now).map((f) => f.z));
      const hit = viewport.groundHit([c.x - o[0], c.y - o[1], 1000], [0, 0, -1]);
      if (expected < 10) dugThen++;
      if (!hit || Math.abs(hit.local[2] + o[2] - expected) > 1e-3) wrong++;
    }
  }
  expect('the ground at every column at five dates: the floor of the lowest block started, else the survey, to a millimetre', columns.size === 24 && wrong === 0 && dugThen > 24, { columns: columns.size, wrong, dugThen });

  // A ray straight down a column: the block on the way before anything's dug, nothing of the pit at the end.
  const down = () => snapRay([50 - o[0], 25 - o[1], 1000], [0, 0, -1]);
  await goTo(0);
  let before: string | null = null;
  for (let k = 0; k < 50 && !before; k++) {
    before = (await down())?.object ?? null;
    if (!before) await wait(200);
  }
  await goTo(end);
  const after = await down();
  expect('a snap down a column: on its block at the start, past both dug blocks and the hidden survey at the end', !!before && found.ids.includes(before) && after === null, { before: !!before, after: after?.object ?? null });

  // The outlines by month: a period each month something was finished in, their area its columns' footprints.
  const months = results.periods.find((p) => p.what === 'by month')!;
  const footprint = new Map<number, Set<string>>();
  for (const [name, c] of columns) for (const f of c.floors) {
    let k = 0;
    while (k + 1 < months.edges.length && months.edges[k + 1] < f.finish) k++;
    footprint.set(k, (footprint.get(k) ?? new Set()).add(name));
  }
  const expected = [...footprint.entries()].sort((a, b) => a[0] - b[0]).map(([, names]) => 5000 * names.size);
  q<HTMLButtonElement>('[data-slot="show-outlines"]')?.click();
  const outlined = await until(() => (Number(timeline()?.dataset.outlines) > 0 ? Number(timeline()?.dataset.outlines) : null));
  const areas = (await scheduleOutlines(id, 'month'))?.periods.map((p) => p.area) ?? [];
  await goTo(end * 0.5);
  const half = viewport.outlinesTo(play.now.value as number);
  await picture?.('schedule-6f2-ground-half');
  await goTo(end);
  const names = await until(() => ([...document.querySelectorAll<HTMLElement>('[data-slot="period-name"]')].filter((n) => n.style.display !== 'none').length || null), 3000);
  await picture?.('schedule-6f3-ground-end');
  expect("Outlines: a period each month's digging, as big as its columns, on show from its end, named", outlined === expected.length && areas.length === expected.length && areas.every((a, k) => Math.abs(a - expected[k]) < 1e-3) && half < expected.length && viewport.outlinesTo(end) === expected.length && !!names, { outlined, expected, areas, half, names });

  // Make: each on its layer, off on this side, one undo each.
  const make = async (slot: string, layer: string, least: number, kind: string) => {
    const had = new Set((await projectSummary()).objects.map((x) => x.id));
    q<HTMLButtonElement>(`[data-slot="${slot}"]`)?.click();
    let made: ProjectSummary | null = null;
    for (let k = 0; k < 100; k++) {
      await wait(100);
      made = await projectSummary();
      if (made.objects.length >= had.size + least && made.layers.find((l) => l.name === layer)?.visible === false) break;
    }
    const fresh = made?.objects.filter((x) => !had.has(x.id)) ?? [];
    const off = made?.layers.find((l) => l.name === layer)?.visible === false;
    const said = q('[data-slot="schedule-side-said"]')?.textContent ?? '';
    await show(await undo());
    const left = (await projectSummary()).objects.length;
    return { ok: fresh.length >= least && fresh.every((x) => x.kind === kind) && off && left === had.size && said.includes(layer), made: fresh.length, off, left: left - had.size, said: said.slice(0, 160) };
  };
  const now = await make('make-surface-now', 'Mined-out topography', 1, 'grid');
  const each = await make('make-surface-each', 'Mined-out topography', months.edges.length, 'grid');
  const polygons = await make('make-polygons', 'Period polygons', expected.length, 'string');
  // A month's digging in places apart is a polygon each; together they're as big as every month's columns.
  const inPlan = expected.reduce((a, b) => a + b, 0).toFixed(1);
  expect('Make: a surface now, one a month and the polygons, each of all 48 blocks, on its layer off here, one undo each', now.ok && now.made === 1 && each.ok && each.made === months.edges.length && polygons.ok && polygons.said.includes(`for ${expected.length} periods, 48 blocks, ${inPlan} m²`) && /: 48 blocks dug/.test(now.said) && /48 blocks dug/.test(each.said), { now, each, polygons });

  // Off, the survey is back and the dug blocks still go; on again from what was worked out.
  q<HTMLButtonElement>('[data-slot="show-outlines"]')?.click();
  q<HTMLButtonElement>('[data-slot="show-ground"]')?.click();
  const off = await until(() => (timeline()?.dataset.ground === 'off' && survey()?.visible === true && play.ground.value === 0 && viewport.outlinesTo(null) === 0 ? true : null), 5000);
  const t0 = performance.now();
  q<HTMLButtonElement>('[data-slot="show-ground"]')?.click();
  const on = await until(() => (timeline()?.dataset.ground === 'shown' ? true : null), 5000);
  expect('Mined-out off puts the survey back; on again at once', !!off && !!on && performance.now() - t0 < 1000 && survey()?.visible === false, { off, on });
  // Its starting surface as it was, and the survey made here taken away.
  await show((await runCommand('schedule.set', { schedule: id, parts: { surface: was } })).summary);
  await show((await runCommand('object.delete', { object: over })).summary);
  await until(() => (viewport.groundSurface !== over ? true : null), 5000);
  await goTo(end / 2);
}

export async function checkSchedule(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null, pictures = false, inView: InView | null = null) {
  const picture = viewport && pictures
    ? async (name: string) => {
        await wait(700);
        log(`schedule: ${await writePicture(name, await windowPicture(viewport))}`);
      }
    : null;
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`schedule: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };

  // A new project and its table: imported, its levels Strip › Block › Seam.
  await show(await newProject());
  const imported = await runCommand('table.import', { name: 'Sample reserves', csv: RESERVES });
  const table = imported.record.outputs.find((o) => o.change === 'created')?.id ?? '';
  await show(imported.summary);
  await show((await runCommand('table.levels', { table, levels: [{ name: 'Strip' }, { name: 'Block' }, { name: 'Seam', positions: ['U', 'L'], fixed: true }] })).summary);
  // Its coal's ash weighted by the coal's tonnes, for a reporting field (0130, S4).
  await show((await runCommand('table.fields', { table, fields: [{ name: 'Scheduled\\Coal\\tonnes', rule: { by: 'sum' } }, { name: 'Scheduled\\Coal\\ash', rule: { by: 'weighted_by', field: 'tonnes' } }] })).summary);
  // A box solid a leaf, strip s at y 50(s-1), block b at x 100(b-1), U from 0 to 10 m down to L from -20 to -10 m.
  const faces = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
  const cells: { object: string; attribute: string; value: string }[] = [];
  for (let st = 1; st <= 6; st++)
    for (let b = 1; b <= 4; b++)
      for (const [seam, z0] of [['U', 0], ['L', -20]] as const) {
        const [x, y] = [100 * (b - 1), 50 * (st - 1)];
        const vertices = Array.from({ length: 8 }, (_, i) => [i & 1 ? x + 100 : x, (i >> 1) & 1 ? y + 50 : y, (i >> 2) & 1 ? z0 + 10 : z0]);
        const id = (await runCommand('solid.from_mesh', { name: `S${st} B${b} ${seam}`, layer: 'Blocks', vertices, triangles: faces })).record.outputs[0].id;
        cells.push({ object: id, attribute: 'Strip', value: `S${st}` }, { object: id, attribute: 'Block', value: `B${b}` }, { object: id, attribute: 'Seam', value: seam });
      }
  await show((await runCommand('object.set_attributes', { cells })).summary);
  // A survey to start from (SS3), off to the east of the blocks so it hides none of them.
  await show((await runCommand('surface.from_mesh', { name: 'Survey Dec 2026', layer: 'Surveys', vertices: [[600, 0, 12], [700, 0, 12], [700, 100, 12], [600, 100, 12]], triangles: [[0, 1, 2], [0, 2, 3]] })).summary);

  // The Schedule side: no schedules yet; New schedule of the table.
  showPanel(api, 'schedule');
  pickSchedule(null);
  const list = await until(() => q('[data-slot="schedule-list"]'));
  expect('the Schedule side is in front, listing none', sideNow() === 'schedule' && /None yet/.test(list?.textContent ?? '') && !!q('[data-slot="schedule-stage"] .viewport-host'), { side: sideNow() });
  // The Scenarios group first on the ribbon across the top (Tim, 20 December), there with no scenario: New on, the rest
  // off; the tree's head holds no buttons.
  const scenariosGroup = q('[data-slot="schedule-ribbon"] [data-slot="schedule-scenarios-group"]');
  const groupButtons = [...(scenariosGroup?.querySelectorAll<HTMLButtonElement>('button[data-ribbon-button]') ?? [])].map((b) => `${b.dataset.slot}:${b.disabled ? 'off' : 'on'}`);
  expect('the ribbon starts with Scenarios: New, Copy, Rename, Delete, only New on with none; none on the tree head', groupButtons.join() === 'schedule-new-open:on,schedule-copy-open:off,schedule-rename-open:off,schedule-delete:off' && !q('[data-slot="scenarios-head"] button'), { groupButtons });
  q<HTMLButtonElement>('[data-slot="schedule-new-open"]')?.click();
  const form = await until(() => q('[data-slot="schedule-new"]'));
  await type(form?.querySelector<HTMLInputElement>('input[aria-label="Its name"]') ?? null, 'Base');
  choose(form?.querySelector<HTMLSelectElement>('select[aria-label="The table it schedules"]') ?? null, table);
  await type(form?.querySelector<HTMLInputElement>('input[aria-label^="Its start"]') ?? null, '2027-01-01');
  await wait(200);
  q<HTMLButtonElement>('[data-slot="schedule-make"]')?.click();
  const made = await until(() => page());
  expect('Make it opens its page, digging from the table', made?.dataset.schedule === 'Base' && /digs from\s*Sample reserves · Strip › Block › Seam · 48 rows/.test(made?.textContent ?? ''), made?.querySelector('div')?.textContent);
  const refusing = await until(() => [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-check-line"]')].find((l) => l.dataset.refuses === 'yes'));
  expect('the check refuses at first, Run off', !!refusing && !!q<HTMLButtonElement>('[data-slot="schedule-run"]')?.disabled, refusing?.textContent);
  await picture?.('schedule-1-new');

  // The ribbon's tabs (0132): a tab a part, Scenario open; its page fills the side, no view on it; the tree only the
  // scenarios and the inputs. Under Inputs the reserves it digs from and the site calendar and downtime, each read by
  // Base; the check's marks on the tabs, some to fix.
  const tabIds = await until(() => (document.querySelectorAll('[data-slot="scenario-tab"]:not([disabled])').length === 14 ? [...document.querySelectorAll<HTMLElement>('[data-slot="scenario-tab"]')].map((p) => p.dataset.part) : null));
  const crumb = q<HTMLElement>('[data-slot="schedule-crumb"]');
  expect('the row: a page a part, Scenario open, its page the whole side with no view; the tree without parts', tabIds?.join(',') === 'scenario,processes,equipment,dependencies,groups,dumps,hauls,trucks,play,output,costs,blend,cases,reporting' && q('[data-slot="schedule-tabs"]')?.getAttribute('data-on') === 'scenario' && crumb?.dataset.show === 'settings' && /Base › Scenario/.test(crumb?.textContent ?? '') && !q('[data-slot="schedule-stage"]') && q('[data-tool-panel="schedule-side"]')?.getAttribute('data-page') === 'part' && !q('[data-slot="scenario-part"]') && !q('[data-slot="scenario-fold"]'), { tabIds, on: q('[data-slot="schedule-tabs"]')?.getAttribute('data-on'), crumb: crumb?.textContent, stage: !!q('[data-slot="schedule-stage"]') });
  const groupsNow = () => [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-ribbon"] [data-slot$="-group"]')].map((g) => g.dataset.slot);
  expect('Scenarios first on the row, Run off it, at the right of the first bar', groupsNow()[0] === 'schedule-scenarios-group' && !q('[data-slot="schedule-ribbon"] [data-slot="schedule-run"]') && !!q('[data-slot="ribbon"] [data-slot="schedule-right"] [data-slot="schedule-run"]'), groupsNow());

  // The frame (0144): four groups along the first bar, only the open one's pages on the row, each group back to its page
  // last shown; how many are to fix said on the group; the page starting where a table's does.
  const pagesShown = () => [...document.querySelectorAll<HTMLElement>('[data-slot="scenario-tab"]')].filter((t) => t.offsetParent !== null).map((t) => t.dataset.part).join();
  const groupTab = (id: string) => q<HTMLButtonElement>(`[data-schedule-group="${id}"]`);
  const openGroup = async (id: string) => {
    groupTab(id)?.click();
    return (await until(() => (groupTab(id)?.getAttribute('aria-selected') === 'true' ? pagesShown() : null), 5_000)) ?? '';
  };
  const shownBy: Record<string, string> = {};
  for (const id of ['haulage', 'results', 'decide', 'setup']) shownBy[id] = await openGroup(id);
  const groupIds = [...document.querySelectorAll<HTMLElement>('[data-schedule-group]')].map((g) => g.textContent?.replace(/\d+$/, '')).join();
  expect("four groups along the first bar, each with its own pages on the row", groupIds === 'Set up,Haulage,Results,Decide' && shownBy.setup === 'scenario,processes,equipment,dependencies,groups' && shownBy.haulage === 'dumps,hauls,trucks' && shownBy.results === 'play,output,costs,blend' && shownBy.decide === 'cases,reporting', { groupIds, shownBy });
  await openGroup('haulage');
  tabOf('trucks')?.click();
  await until(() => (tabOf('trucks')?.getAttribute('aria-selected') === 'true' ? true : null), 5_000);
  await openGroup('setup');
  await openGroup('haulage');
  expect('a group opens its page last shown', tabOf('trucks')?.getAttribute('aria-selected') === 'true', { on: q('[data-slot="schedule-tabs"]')?.getAttribute('data-on') });
  const setupToFix = await until(() => groupTab('setup')?.querySelector('[data-slot="group-to-fix"]')?.textContent ?? null, 5_000);
  expect('from Haulage, Set up says how many are to fix on its pages', Number(setupToFix) > 0, { setupToFix });
  await openGroup('setup');
  tabOf('scenario')?.click();
  await until(() => q('[data-slot="schedule-check-line"]'));
  const pageTop = Math.round(q('[data-slot="schedule-page"]')?.getBoundingClientRect().top ?? 999);
  const sideTop = Math.round(q('[data-tool-panel="schedule-side"]')?.getBoundingClientRect().top ?? 999);
  expect('the side starts under two bars, 81 px down', sideTop <= 82, { sideTop, pageTop });
  const deposit = await until(() => (inputsOf('deposit').length ? inputsOf('deposit') : null));
  expect('Inputs: Sample reserves to dig from, the Site calendar and downtime, each read by Base', deposit?.join() === 'Sample reserves:1' && inputsOf('calendars').join() === 'Site calendar:1' && inputsOf('downtime').join() === 'Site downtime:1', { deposit, calendars: inputsOf('calendars'), downtime: inputsOf('downtime') });
  const fixMarks = await until(() => (Object.values(marks()).includes('fix') ? marks() : null));
  expect('the check marks the parts with something to fix', !!fixMarks, marks());

  // The Tables card first (SS3): it digs from the table; a starting surface picked; no dumps picked.
  const tablesRow = (part: string) => q<HTMLElement>(`[data-slot="schedule-tables-row"][data-part="${part}"]`);
  await until(() => tablesRow('table'));
  // It opens with what stops it, and what it could have and hasn't is a line that opens (0149).
  const stopped = q<HTMLElement>('[data-slot="scenario-opens"]')?.dataset.lead ?? '';
  const tucked = !tablesRow('dumps') && !q('[data-slot="schedule-part"][data-part="tips"]');
  q<HTMLButtonElement>('[data-slot="scenario-more"]')?.click();
  await until(() => tablesRow('dumps'));
  expect("the page opens with what stops the run, and what it hasn't folds into a line", /^Base can't run yet\. \S/.test(stopped) && tucked && !!tablesRow('dumps'), { stopped, spare: q<HTMLElement>('[data-slot="scenario-spare"]')?.dataset.count });
  expect('Settings first: digs from Sample reserves, Dump to is there to pick, with none', q('[data-slot="schedule-card"]')?.getAttribute('data-show') === 'settings' && tablesRow('table')?.dataset.picked === 'Sample reserves' && tablesRow('dumps')?.dataset.picked === '' && !!tablesRow('dumps')?.querySelector('select:enabled'), { picked: tablesRow('table')?.dataset.picked });
  // Where its waste goes, made there and taken back with one undo (0139).
  const tipsRow = () => q<HTMLElement>('[data-slot="schedule-part"][data-part="tips"]');
  const tipsNamed = tipsRow()?.querySelector('td')?.textContent;
  tipsRow()?.querySelector<HTMLButtonElement>('[data-slot="schedule-make-part"]')?.click();
  const tipsMade = await until(() => (tipsRow()?.querySelector<HTMLSelectElement>('select')?.selectedOptions[0]?.textContent === 'Base where waste goes' ? saidNow() : null));
  expect('Where waste goes: Make makes Base its own, to open and fill', tipsNamed === 'Where waste goes' && !!tipsMade && !tipsRow()?.querySelector('[data-slot="schedule-make-part"]'), { tipsNamed, tipsMade });
  await show(await undo());
  const tipsBack = await until(() => tipsRow()?.querySelector('[data-slot="schedule-make-part"]'));
  expect('one undo takes it away', !!tipsBack, { options: tipsRow()?.querySelector('select')?.value });
  const survey = made ? (await scheduleSetup(pickedSchedule() ?? '')).parts.find((x) => x.part === 'surface') : null;
  const surveyId = (document.querySelectorAll<HTMLOptionElement>('[data-slot="schedule-tables-row"][data-part="surface"] option'))[1]?.value ?? '';
  choose(tablesRow('surface')?.querySelector('select') ?? null, surveyId);
  const surfaced = await until(() => tablesRow('surface')?.dataset.picked === 'Survey Dec 2026');
  expect('Starting surface: Survey Dec 2026 picked', !!surfaced && survey?.id === null, { picked: tablesRow('surface')?.dataset.picked, said: saidNow() });

  // Its processes typed in, each linked to its field. Each step waits for what it acts on, as a person looks first.
  showCard('Processes');
  for (const [k, name, field] of [
    [0, 'Waste dig', 'Scheduled\\Waste\\volume'],
    [1, 'Coal dig', 'Scheduled\\Coal\\tonnes'],
  ] as const) {
    (await until(() => q<HTMLButtonElement>('[data-slot="setup-add"][data-part="processes"]')))?.click();
    await until(() => rowsIn('processes') === k + 1);
    await type(await until(() => boxIn('processes', `process of row ${k + 1}`)), name);
    await until(() => boxIn('processes', `process of row ${k + 1}`)?.value === name && !boxIn('processes', `process of row ${k + 1}`)?.classList.contains('text-edited'));
    choose(await until(() => selectIn('processes', `field of row ${k + 1}`)), field);
    await until(() => selectIn('processes', `field of row ${k + 1}`)?.value === field && !/Base processes: nothing/.test(saidNow() ?? ''));
    await wait(300);
  }
  expect('two processes, each linked to its field', rowsIn('processes') === 2 && selectIn('processes', 'field of row 2')?.value === 'Scheduled\\Coal\\tonnes', { rows: rowsIn('processes'), said: saidNow() });
  // The Processes page (0132, P2): its own ribbon group; the row clicked is picked and said beside: what it takes down.
  grid('processes')?.querySelector<HTMLElement>('[data-slot="setup-row"][data-row="1"]')?.click();
  const coalSide = await until(() => (/Takes down Scheduled\\Coal\\tonnes \(t\) on /.test(q('[data-slot="process-field"]')?.textContent ?? '') && q('[data-slot="setup-row"][data-row="1"]')?.dataset.picked === 'yes' ? true : null), 5000);
  const processButtons = ['processes-new', 'processes-link', 'processes-remove', 'processes-open'].every((k) => q(`[data-slot="schedule-page-buttons"] [data-slot="${k}"]`));
  expect('Processes page: New process, Link field, Remove, Open in a tab on the ribbon; Coal dig picked, what it takes down said beside', !!coalSide && processButtons, { side: q('[data-slot="process-picked"]')?.textContent?.slice(0, 160), buttons: processButtons });
  await picture?.('schedule-2b-processes-page');
  await picture?.('schedule-2-processes');

  // EX1, a PC5500 counted 2, doing Waste dig at 1,000; LD1 doing Coal dig at 500: New unit, then its card.
  showCard('Units');
  for (const [unit, cls, count, process, rate] of [
    ['EX1', 'PC5500', '2', 'Waste dig', '1000'],
    ['LD1', '', '', 'Coal dig', '500'],
  ] as const) {
    const cardOf = () => q(`[data-slot="schedule-unit-card"][data-unit="${unit}"]`);
    (await until(() => q<HTMLButtonElement>('[data-slot="schedule-new-unit"]:not(:disabled)')))?.click();
    await type(await until(() => q<HTMLInputElement>('[data-slot="schedule-unit-card"][data-unit="NEW"] input[aria-label="The unit\'s name"]')), unit);
    if (!(await until(cardOf))) break;
    if (cls) await type(await until(() => cardOf()?.querySelector<HTMLInputElement>('input[aria-label^="Its class"]')), cls);
    if (cls) await until(() => q('[data-slot="schedule-units"]')?.textContent?.includes(cls));
    // Its count on Specifications, what it does on Processes (0131: the unit's three tabs).
    if (count) (await until(() => cardOf()?.querySelector<HTMLButtonElement>('[data-unit-tab="specifications"]')))?.click();
    if (count) await type(await until(() => cardOf()?.querySelector<HTMLInputElement>('input[aria-label^="A factor on its hours"]')), count);
    if (count) await until(() => q(`[data-slot="schedule-unit"][data-unit="${unit}"]`)?.textContent?.includes(`×${count}`));
    (await until(() => cardOf()?.querySelector<HTMLButtonElement>('[data-unit-tab="processes"]')))?.click();
    const procOf = () => cardOf()?.querySelector<HTMLElement>(`[data-slot="schedule-process"][data-process="${process}"]`);
    (await until(() => procOf()?.querySelector<HTMLButtonElement>(`[aria-label="${unit} does ${process}"]`)))?.click();
    await type(await until(() => procOf()?.querySelector<HTMLInputElement>('[data-slot="setup-grid"] input[aria-label^="rate of row"]')), rate);
    await until(() => procOf()?.querySelector<HTMLInputElement>('input[aria-label^="rate of row"]')?.value === rate && !procOf()?.querySelector('input.text-edited'));
    await wait(300);
  }
  const units = [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-unit"]')].map((u) => u.dataset.unit);
  expect('two units on the list, EX1 counted 2', units.join(',') === 'EX1,LD1' && !!q('[data-slot="schedule-unit"][data-unit="EX1"]')?.textContent?.includes('×2'), { units, said: saidNow() });
  q<HTMLButtonElement>('[data-slot="schedule-unit"][data-unit="EX1"]')?.click();
  await until(() => q('[data-slot="schedule-unit-card"][data-unit="EX1"]'));
  await picture?.('schedule-3-unit');

  // The Site calendar: a row a month filled from February to April, then a CSV read in, one date changed and one added.
  showCard('Calendars');
  const calendarButtons = await until(() => (q('[data-slot="input-group"] [data-slot="calendars-fill"]') ? [...document.querySelectorAll<HTMLElement>('[data-slot="input-group"] button[data-ribbon-button]')].map((b) => b.dataset.slot) : null));
  const inputCrumb = q<HTMLElement>('[data-slot="schedule-crumb"]')?.textContent ?? '';
  expect("the calendars a page of its own (0132, P3): its buttons on the ribbon's Input group, no tab lit, the crumb Inputs, read by Base beside it", calendarButtons?.join() === 'calendars-csv,calendars-fill,input-open' && !q('[data-slot="schedule-page"] [data-slot="calendars-fill"]') && q('[data-slot="schedule-tabs"]')?.getAttribute('data-on') === '' && /^Inputs › Calendars/.test(inputCrumb) && q<HTMLElement>('[data-slot="input-read-by"]')?.dataset.readers === '1', { calendarButtons, inputCrumb, readers: q<HTMLElement>('[data-slot="input-read-by"]')?.dataset.readers });
  (await until(() => q<HTMLButtonElement>('[data-slot="calendars-fill"]')))?.click();
  const fill = await until(() => q('[data-slot="calendars-fill-box"]'));
  await type(fill?.querySelector<HTMLInputElement>('input[aria-label^="The first month"]') ?? null, '2027-02');
  await type(fill?.querySelector<HTMLInputElement>('input[aria-label^="The last month"]') ?? null, '2027-04');
  await wait(200);
  button('Add the rows')?.click();
  const filled = await until(() => rowsIn('calendars') === 4);
  expect('Fill dates adds a row a month, February to April', !!filled, { rows: rowsIn('calendars'), said: saidNow() });
  (await until(() => q<HTMLButtonElement>('[data-slot="calendars-csv"]')))?.click();
  const fileBox = await until(() => q<HTMLInputElement>('[data-slot="calendars-read"] input[type="file"]'));
  if (fileBox) {
    const files = new DataTransfer();
    files.items.add(new File([CALENDAR_CSV], 'Site calendar 2027.csv', { type: 'text/csv' }));
    fileBox.files = files.files;
    fileBox.dispatchEvent(new Event('change', { bubbles: true }));
  }
  const report = await until(() => q('[data-slot="calendars-read-report"]'));
  expect('the CSV says what it would change before anything is written', report?.dataset.added === '1' && Number(report?.dataset.changed) > 0 && report?.dataset.removed === '0', { added: report?.dataset.added, changed: report?.dataset.changed });
  await picture?.('schedule-4-calendar-csv');
  (await until(() => q<HTMLButtonElement>('[data-slot="calendars-read-go"]:not(:disabled)')))?.click();
  const read = await until(() => rowsIn('calendars') === 5);
  expect('Read it in: five dates on Site', !!read, rowsIn('calendars'));

  // The dependencies (D1): the new schedule's three rules, each with its links (48 leaves each coal after waste; 24 blocks
  // each L after U; none along the strip, the processes typed in left as not digging); down the stack switched off and
  // on again; a link by hand from seam L to seam U makes a loop with down the stack, named in the check, then taken out.
  showDependenciesSheet('table');
  showCard('Dependencies');
  // The check steps aside off the Scenario page (0132), the tabs' marks standing for it; Check puts it beside the page.
  await until(() => grid('dependencies'));
  const asideFirst = !q('[data-slot="schedule-check"]');
  q<HTMLButtonElement>('[data-slot="schedule-check-toggle"]')?.click();
  const beside = await until(() => q('[data-slot="schedule-check"]'));
  expect('off the Scenario page the check steps aside until Check puts it beside the page', asideFirst && !!beside);
  const linksOf = () => [...(grid('dependencies')?.querySelectorAll<HTMLElement>('[data-slot="setup-row"]') ?? [])].map((r) => r.children[r.children.length - 2]?.textContent?.trim() ?? '');
  const three = await until(() => linksOf().join(',') === '48,24,0');
  expect('Dependencies: the three rules, 48, 24 and 0 links', !!three, { links: linksOf(), said: saidNow() });
  const ties = () => q<HTMLElement>('[data-slot="page-opens"]')?.dataset.lead ?? '';
  expect('it opens with the 72 links that tie the 96 tasks, no loop, and the rule that links nothing', /^Three rules tie the (96 )?tasks with 72 links.*, and there's no loop\. Along the strip links nothing\.$/.test(ties()), ties());
  choose(await until(() => selectIn('dependencies', 'on of row 2')), 'no');
  const off = await until(() => linksOf()[1] === 'off');
  choose(await until(() => selectIn('dependencies', 'on of row 2')), '');
  const on = await until(() => linksOf()[1] === '24');
  expect('down the stack switched off and on, its links counted live', !!off && !!on, { links: linksOf(), said: saidNow() });
  (await until(() => q<HTMLButtonElement>('[data-slot="setup-add"][data-part="dependencies"]')))?.click();
  await until(() => rowsIn('dependencies') === 4);
  choose(await until(() => selectIn('dependencies', 'rule of row 4')), 'link');
  await until(() => selectIn('dependencies', 'rule of row 4')?.value === 'link' && !/nothing changed/.test(saidNow() ?? ''));
  await wait(300);
  // The table shows only the columns with something in them; the picked rule gives the rest of its own (0149).
  const setting = (column: string) => q<HTMLInputElement>(`[data-slot="rule-picked"] input[aria-label="${column} of row 4"]`);
  const fewer = !boxIn('dependencies', 'from of row 4') && !boxIn('dependencies', 'lag of row 1');
  await type(await until(() => setting('from')), 'seam: L');
  const fromShown = await until(() => (boxIn('dependencies', 'from of row 4')?.value === 'seam: L' ? true : null));
  expect('the table shows only the columns with something in them, and from once the picked rule has it', fewer && !!fromShown);
  await wait(300);
  await type(await until(() => setting('to')), 'seam: U');
  const depLine = () => q<HTMLElement>('[data-slot="schedule-check-line"][data-part="dependencies"]');
  const loop = await until(() => depLine()?.dataset.ok === 'no' && /make a loop/.test(depLine()?.textContent ?? '') && depLine());
  expect('a link from L back to U: the loop named in the check, Run off', !!loop && /down the stack/.test(loop?.textContent ?? '') && !!q<HTMLButtonElement>('[data-slot="schedule-run"]')?.disabled, { line: depLine()?.textContent?.slice(0, 160), said: saidNow() });
  q<HTMLButtonElement>('[data-slot="rules-find-loops"]')?.click();
  const loopSaid = await until(() => (/make a loop/.test(saidNow()) ? true : null), 5000);
  expect('Find loops on the ribbon says the loop, naming its rules', !!loopSaid && /down the stack/.test(saidNow()), saidNow().slice(0, 200));
  expect('the page opens with the loop', /^The rules make a loop, so none of its tasks could start/.test(ties()), ties());
  await picture?.('schedule-5a-dependencies-loop');
  grid('dependencies')?.querySelectorAll<HTMLButtonElement>('[data-slot="setup-row-remove"]')[3]?.click();
  const fixed = await until(() => rowsIn('dependencies') === 3 && depLine()?.dataset.ok === 'yes');
  expect('the link taken out, the check passes the dependencies again', !!fixed, { line: depLine()?.textContent?.slice(0, 160), said: saidNow() });

  // Groups (0122, D2c): Area settings, a parameter table keyed by the grouping Area (North n 2 and a 2 day lag, South n 3
  // and 4 days). On the Groups card the plan has the 24 blocks in plan, from their solids; a box over strips S1 to S3
  // (y 0 to 150 m) picks 12 blocks, put in Area North in the fewest words (strip: S1-S3; block: B1-B4); a row
  // for South (the rest) and one for Mining group every Area settings › n, offered in the value's list. By hand: North's
  // three strips of four blocks in twos, South's in threes (B1-B3, B4): 12 mining groups on 48 leaves. The dependencies'
  // lag offers Area settings › lag_days.
  await show((await runCommand('parameters.save', { name: 'Area settings', csv: 'when Area,n (blocks),lag_days (days)\nNorth,2,2\nSouth,3,4\n' })).summary);
  showCard('Groups');
  const plan = await until(() => q<HTMLElement>('[data-slot="groups-plan"]'));
  expect('Groups: the plan has the 24 blocks in plan, from their solids', plan?.dataset.blocks === '24' && plan?.dataset.inPlan === 'yes' && rowsIn('groups') === 0, { blocks: plan?.dataset.blocks, inPlan: plan?.dataset.inPlan, rows: rowsIn('groups') });
  const canvas = await until(() => q<HTMLCanvasElement>('[data-slot="groups-canvas"]'));
  if (canvas) {
    const fit = JSON.parse(canvas.dataset.fit ?? '{}') as { ox: number; oy: number; k: number; x0: number; y1: number };
    const r = canvas.getBoundingClientRect();
    const at = (x: number, y: number) => ({ clientX: r.left + fit.ox + (x - fit.x0) * fit.k, clientY: r.top + fit.oy + (fit.y1 - y) * fit.k });
    const press = (type: string, p: { clientX: number; clientY: number }) => canvas.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 7, ...p }));
    press('pointerdown', at(10, 10));
    await wait(60);
    press('pointermove', at(390, 140));
    await wait(60);
    press('pointerup', at(390, 140));
  }
  const pickedTwelve = await until(() => q<HTMLElement>('[data-slot="groups-plan"]')?.dataset.picked === '12');
  expect('a box over strips S1 to S3 picks their 12 blocks', !!pickedTwelve, q<HTMLElement>('[data-slot="groups-plan"]')?.dataset.picked);
  await type(await until(() => q<HTMLInputElement>('[data-slot="groups-pick"] input[aria-label^="The grouping"]')), 'Area');
  await type(await until(() => q<HTMLInputElement>('[data-slot="groups-pick"] input[aria-label="The group they go in"]')), 'North');
  (await until(() => q<HTMLButtonElement>('[data-slot="groups-put"]:not(:disabled)')))?.click();
  const northRow = await until(() => rowsIn('groups') === 1 && boxIn('groups', 'value of row 1')?.value === 'strip: S1-S3; block: B1-B4');
  expect('Put in group writes Area North as strip: S1-S3; block: B1-B4', !!northRow, { value: boxIn('groups', 'value of row 1')?.value, said: saidNow() });
  for (const [k, cells] of [
    [2, { grouping: 'Area', group: 'South' }],
    [3, { grouping: 'Mining group', value: 'Area settings › n' }],
  ] as const) {
    (await until(() => q<HTMLButtonElement>('[data-slot="setup-add"][data-part="groups"]')))?.click();
    await until(() => rowsIn('groups') === k);
    if (k === 3) choose(await until(() => selectIn('groups', 'how of row 3')), 'every');
    if (k === 3) await until(() => selectIn('groups', 'how of row 3')?.value === 'every' && !/nothing changed/.test(saidNow() ?? ''));
    for (const [col, words] of Object.entries(cells)) {
      await type(await until(() => boxIn('groups', `${col} of row ${k}`)), words);
      await until(() => boxIn('groups', `${col} of row ${k}`)?.value === words && !boxIn('groups', `${col} of row ${k}`)?.classList.contains('text-edited'));
      await wait(300);
    }
  }
  const offered = [...(grid('groups')?.querySelectorAll('datalist option') ?? [])].some((o) => (o as HTMLOptionElement).value === 'Area settings › n');
  expect("the value's list offers Area settings › n", offered);
  const groupsLine = () => q<HTMLElement>('[data-slot="schedule-check-line"][data-part="groups"]');
  const counted = await until(() => /Area: 2 groups on 48 leaves; Mining group: 12 groups on 48 leaves/.test(groupsLine()?.textContent ?? '') && groupsLine());
  const leavesOf = () => [...(grid('groups')?.querySelectorAll<HTMLElement>('[data-slot="setup-row"]') ?? [])].map((r) => r.children[r.children.length - 2]?.textContent?.trim() ?? '');
  expect('the check: Area 2 groups and Mining group 12, every leaf in each; each row its leaves', !!counted && leavesOf().join(',') === '24,24,48', { line: groupsLine()?.textContent?.slice(0, 160), leaves: leavesOf(), said: saidNow() });
  choose(await until(() => q<HTMLSelectElement>('[data-slot="groups-colour-by"]')), 'Mining group');
  const byMining = await until(() => q<HTMLElement>('[data-slot="groups-legend"]')?.dataset.groups === '12' && /12 groups over 6 strips/.test(q('[data-slot="groups-legend"]')?.textContent ?? ''));
  const splits = q<HTMLElement>('[data-slot="page-opens"]')?.dataset.lead ?? '';
  expect('the Groups page opens with how each grouping splits the 48 leaves', /^Area splits the 48 leaves into North and South, 24 each\. Mining group splits them into 12\.$/.test(splits), splits);
  expect('the plan coloured by Mining group: 12 groups over 6 strips', !!byMining, q('[data-slot="groups-legend"]')?.textContent);
  // The Groups page (0132, P3): its own groups on the ribbon; Area South picked says Area's two groups, and Area settings
  // beside it as a ranged parameter on Area, read by the Mining group row's value.
  const groupsGroups = [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-page-buttons"] [data-slot$="-group"]')].map((g) => g.dataset.slot);
  grid('groups')?.querySelector<HTMLElement>('[data-slot="setup-row"][data-row="1"]')?.click();
  const southSide = await until(() => (q<HTMLElement>('[data-slot="group-grouping"]')?.dataset.groups === '2' && q('[data-slot="groups-ranged-table"][data-name="Area settings"]') ? true : null), 5000);
  expect('the Groups page: Groups and Ranged parameters on the ribbon; Area South picked, Area 2 groups, Area settings ranged on it and read by groups row 3', groupsGroups.join() === 'groups-sheets-group,groups-group,groups-ranged-group' && !!southSide && /Read by groups row 3 value/.test(q('[data-slot="groups-ranged-table"]')?.textContent ?? ''), { groupsGroups, side: q('[data-slot="schedule-page-side"]')?.textContent?.slice(0, 300) });
  await picture?.('schedule-5b-groups');
  // New ranged parameter on the Mining group row: a parameter table filtered on Mining group, a row for each of its 12.
  grid('groups')?.querySelector<HTMLElement>('[data-slot="setup-row"][data-row="2"]')?.click();
  await until(() => q('[data-slot="groups-ranged-none"]'), 5000);
  (await until(() => q<HTMLButtonElement>('[data-slot="groups-new-ranged"]:not(:disabled)'), 5000))?.click();
  const rangedMade = await until(() => (/Made Mining group settings, filtered on Mining group, a row for each of its 4 group names/.test(saidNow() ?? '') && q('[data-slot="groups-ranged-table"][data-name="Mining group settings"]') ? true : null), 10_000);
  expect('New ranged parameter: Mining group settings, filtered on Mining group, a row for each of its 4 names (B1-B2, B3-B4 north; B1-B3, B4 south), beside the row', !!rangedMade, saidNow());
  // Two inputs on pages of their own (0132, decision 7; P3): Area settings, its columns and the cell naming it; and the
  // reserves, its 48 rows and three fields of numbers; no tab lit, the crumb Inputs.
  q<HTMLButtonElement>('[data-slot="schedule-input"][data-role="parameters"][data-name="Area settings"]')?.click();
  const paramPage = await until(() => (q<HTMLElement>('[data-slot="input-parameters"]')?.dataset.columns === '2' && /groups row 3, value: n/.test(q('[data-slot="input-named-by"]')?.textContent ?? '') ? true : null), 5000);
  expect('Area settings on its own page: filtered on Area, two columns, named by groups row 3; Open to edit on the Input group', !!paramPage && q('[data-slot="schedule-tabs"]')?.getAttribute('data-on') === '' && /^Inputs › Parameters/.test(q('[data-slot="schedule-crumb"]')?.textContent ?? '') && q('[data-slot="input-group"] [data-slot="input-open"]')?.textContent?.trim() === 'Open to edit', { named: q('[data-slot="input-named-by"]')?.textContent, crumb: q('[data-slot="schedule-crumb"]')?.textContent });
  await picture?.('schedule-5d-input-parameters');
  q<HTMLButtonElement>('[data-slot="schedule-input"][data-role="deposit"]')?.click();
  const depositPage = await until(() => (q<HTMLElement>('[data-slot="input-deposit"]')?.dataset.rows === '48' ? true : null), 5000);
  expect('the reserves on their own page: 48 rows, three fields of numbers, read by Base; Open on Tables', !!depositPage && document.querySelectorAll('[data-slot="input-field"]').length === 3 && q<HTMLElement>('[data-slot="input-read-by"]')?.dataset.readers === '1' && q('[data-slot="input-group"] [data-slot="input-open"]')?.textContent?.trim() === 'Open on Tables', { fields: document.querySelectorAll('[data-slot="input-field"]').length, readers: q<HTMLElement>('[data-slot="input-read-by"]')?.dataset.readers });
  await picture?.('schedule-5e-input-deposit');
  showDependenciesSheet('table');
  showCard('Dependencies');
  (await until(() => grid('dependencies')?.querySelector<HTMLElement>('[data-slot="setup-row"][data-row="1"]')))?.click();
  const lagOffered = await until(() => [...(q('[data-slot="rule-picked"]')?.querySelectorAll('datalist option') ?? [])].some((o) => (o as HTMLOptionElement).value === 'Area settings › lag_days'));
  expect("the dependencies' lag offers Area settings › lag_days", !!lagOffered);

  // The check passes, with capacity; Run schedule; its output on Results (0130, S3), opened.
  const ready = await until(() => page()?.dataset.ready === 'yes');
  const capacity = [...document.querySelectorAll('[data-slot="schedule-capacity"] .grid > span:first-child, [data-slot="schedule-capacity"] .grid > span')].length;
  expect('the check passes and says capacity for both processes', !!ready && capacity >= 6, { lines: [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-check-line"]')].map((l) => `${l.dataset.part}:${l.dataset.ok}`) });
  // The Scenario page says so: its 96 tasks, its units, and how much of each first year the work takes, a bar a process.
  tabOf('scenario')?.click();
  const opens = await until(() => (/ready to run/.test(q<HTMLElement>('[data-slot="scenario-opens"]')?.dataset.lead ?? '') ? (q<HTMLElement>('[data-slot="scenario-opens"]')?.dataset.lead ?? null) : null));
  const workBars = [...document.querySelectorAll<HTMLElement>('[data-slot="scenario-hours-bar"]')].map((b) => `${b.dataset.name}:${Math.round(Number(b.dataset.value))}`);
  expect('the Scenario page opens ready to run: its tasks, its units, and the share of each first year its work takes', /^Base is ready to run: 96 tasks on 2 units.* Waste dig needs \d+ % of EX1's first year and coal dig \d+ % of LD1's\.$/.test(opens ?? '') && workBars.length === 2, { opens, workBars });
  await picture?.('schedule-5f-scenario');
  showCard('Dependencies');
  await until(() => grid('dependencies'));
  // Dependencies' Show on the pit (0132, P2): down the stack picked, its 24 L leaves strong and the 24 U leaves they wait
  // for pale, the pit opened beside the page; the kinds filter shows its rows alone.
  grid('dependencies')?.querySelector<HTMLElement>('[data-slot="setup-row"][data-row="1"]')?.click();
  await until(() => /down the stack/.test(q('[data-slot="rule-picked"]')?.textContent ?? ''), 5000);
  q<HTMLButtonElement>('[data-slot="rules-show"]')?.click();
  const ruleShown = await until(() => (/dependencies row 2 \(down the stack\): 24 leaves wait by it, on 24 more; 48 solids shown/.test(saidNow()) && q('[data-slot="schedule-column"]')?.getAttribute('data-beside') === 'yes' ? true : null), 10_000);
  expect("down the stack shown on the pit: 24 leaves held back, on the 24 they wait for, beside the page", !!ruleShown && q('[data-slot="rules-show"]')?.getAttribute('aria-pressed') === 'true', { said: saidNow().slice(0, 200), beside: q('[data-slot="schedule-column"]')?.getAttribute('data-beside') });
  await picture?.('schedule-5c-dependencies-show');
  q<HTMLButtonElement>('[data-slot="rules-show"]')?.click();
  await until(() => (q('[data-slot="schedule-column"]')?.getAttribute('data-beside') !== 'yes' ? true : null), 5000);
  choose(q<HTMLSelectElement>('[data-slot="rules-kind"]'), 'down the stack');
  const oneKind = await until(() => (rowsIn('dependencies') === 1 ? true : null), 5000);
  choose(q<HTMLSelectElement>('[data-slot="rules-kind"]'), 'all');
  const allKinds = await until(() => (rowsIn('dependencies') === 3 ? true : null), 5000);
  expect('Kinds: down the stack alone, then all three', !!oneKind && !!allKinds, { rows: rowsIn('dependencies') });
  const ticked = await until(() => (!Object.values(marks()).includes('fix') && marks().processes === 'ok' && marks().scenario === 'ok' ? marks() : null));
  expect('the tabs mark every part ticked or noted, none to fix', !!ticked, marks());
  await picture?.('schedule-5-ready');
  q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
  const resultButtons = await until(() => (document.querySelectorAll('[data-slot="schedule-result"]').length === 1 ? [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-result"]')] : null), 60_000);
  const said = saidNow();
  expect('Run schedule: 96 tasks on 2 units, its output on Results', !!resultButtons && resultButtons[0].dataset.what === 'output' && /96 tasks on 2 units/.test(said), { said: said.match(/Base: [^.]*/)?.[0], tables: resultButtons?.map((b) => b.dataset.what) });
  // Output opens with what the run came to (0149): its sentence, the strip ratio and its work, then bars that add to the
  // waste it dug, the Gantt and a row a month, all on the one page.
  const opening = await until(() => q<HTMLElement>('[data-slot="output-lead"]'));
  const runOf = pickedSchedule();
  const whole = runOf ? await scheduleResults(runOf) : null;
  const dug = (unit: RegExp) => (whole?.processes ?? []).filter((p) => p.digs !== false && unit.test(p.unit)).reduce((a, p) => a + p.done, 0);
  const wasteBars = await until(() => q<HTMLElement>('[data-slot="output-bars"]'));
  const drawn = Number(wasteBars?.dataset.total) * (wasteBars?.dataset.unit?.startsWith('k') ? 1000 : 1);
  const months = whole?.periods.find((p) => p.what === 'by month');
  expect('Output opens with what it dug and when it finishes', /^Base digs [\d.,]+ (k|M)?BCM of waste for [\d.,]+ (k|M)?t of coal and finishes on \d+ \w{3} \d{4}\./.test(opening?.dataset.lead ?? ''), opening?.dataset.lead);
  expect("its bars add to the waste it dug, a bar and a row a month, on the Gantt's page", dug(/^(bcm|m3)$/i) > 0 && Math.abs(drawn - dug(/^(bcm|m3)$/i)) < 1 && Number(wasteBars?.dataset.periods) === months?.labels.length && Number(q('[data-slot="schedule-period-rows"]')?.dataset.rows) === months?.labels.length && !!q('[data-slot="schedule-gantt"]'), { drawn, dug: dug(/^(bcm|m3)$/i), bars: wasteBars?.dataset.periods, rows: q('[data-slot="schedule-period-rows"]')?.dataset.rows });
  await picture?.('schedule-6-results');

  // The Results tab (S2; SS4): every task a bar on its unit coloured by strip; the reports on the right have a chart a
  // process by month, each process equal to the table's total, and each unit; the date at the end has all 48 leaves dug;
  // bars by process.
  const body = await until(() => q('[data-slot="schedule-results"]'));
  const gantt = await until(() => q('[data-slot="schedule-gantt"]'));
  // The reports beside the play (0132, decision 4).
  showCard('Play');
  const bars = await until(() => q('[data-slot="schedule-reports"] [data-slot="schedule-period-bars"]'));
  expect('Results: 96 tasks on 2 units, a chart a process, the Gantt coloured by the six strips', body?.dataset.tasks === '96' && body?.dataset.units === '2' && bars?.dataset.processes === '2' && gantt?.dataset.tasks === '96' && gantt?.dataset.colours === '6', {
    tasks: body?.dataset.tasks,
    periods: bars?.dataset.periods,
    colours: gantt?.dataset.colours,
  });
  const did = [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-did"]')].map((r) => `${r.dataset.process}:${r.dataset.agrees}`);
  expect('What it did: each process equal to the table', did.join(',') === 'Waste dig:yes,Coal dig:yes', did);
  const unitRows = document.querySelectorAll('[data-slot="schedule-unit-hours"]').length;
  expect("each unit's hours", unitRows === 2, unitRows);
  showCard('Output');
  await until(() => q('[data-slot="schedule-results"]'));
  const slider = await until(() => q<HTMLInputElement>('[data-slot="timeline-slider"]'));
  if (slider) {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(slider, slider.max);
    slider.dispatchEvent(new Event('input', { bubbles: true }));
  }
  const allDug = await until(() => q('[data-slot="schedule-upto"]')?.dataset.dug === '48');
  expect('the date at the end: all 48 leaves dug', !!allDug, q('[data-slot="schedule-upto"]')?.textContent);
  await picture?.('schedule-6b-results-last-month');
  // The solids by when dug (decision 0140): all 48 on a period's row, a colour a period; unticked, their layers' again.
  const byDate = () => q('[data-slot="colour-legend"][data-kind="dates"], [data-slot="colour-legend"][data-kind="words"]');
  q<HTMLElement>('[data-slot="schedule-blocks"]')?.click();
  const coloured = await until(() => (byDate()?.dataset.solids === '48' ? true : null), 10_000);
  expect('Solids by when dug: all 48 on a period', !!coloured, { solids: byDate()?.dataset.solids, field: byDate()?.dataset.field });
  q<HTMLElement>('[data-slot="schedule-blocks"]')?.click();
  const uncoloured = await until(() => (byDate() ? null : true), 10_000);
  expect('unticked, the solids back to their layers', !!uncoloured);
  choose(q<HTMLSelectElement>('[data-slot="schedule-colour-by"]'), 'process');
  const byProcess = await until(() => q('[data-slot="schedule-gantt"]')?.dataset.colours === '2');
  expect('bars by process: two colours', !!byProcess, q('[data-slot="schedule-gantt"]')?.dataset.colours);
  // Reporting fields (0130, S4): ash ticked on the Reporting fields part, carried by Coal dig; on the output schedule it
  // is a column of the months' rows and a chart and a figure of the reports, weighted by tonnes over the whole schedule:
  // (40,000 t × 12 % + 52,000 t × 18 %) / 92,000 t = 15.39 %, not the 15 % its seams averaged give.
  showCard('Reporting');
  await until(() => q('[data-slot="reporting-sheets"]'));
  reportingSheet('Fields');
  const all = <T extends HTMLElement>(sel: string) => [...document.querySelectorAll<T>(sel)];
  const ashPick = await until(() => all('[data-slot="schedule-field-pick"]').find((e) => e.getAttribute('aria-label')?.startsWith('Report Scheduled\\Coal\\ash, carried by Coal dig')) ?? null);
  expect('Reporting fields: ash offered, carried by Coal dig, the fields each process digs left out', !!ashPick && !q('[data-slot="schedule-field-pick"][aria-label*="tonnes"]'), document.querySelectorAll('[data-slot="schedule-field-pick"]').length);
  ashPick?.click();
  await until(() => /Base fields/.test(saidNow()), 10_000);
  showCard('Play');
  const ashTotal = await until(() => all('[data-slot="schedule-field-total"]').find((e) => e.dataset.field === 'Scheduled\\Coal\\ash') ?? null, 10_000);
  const ash = Number(ashTotal?.dataset.total ?? NaN);
  expect('ticked: the whole schedule\'s ash weighted by tonnes, 15.39 %', Math.abs(ash - 1_416_000 / 92_000) < 1e-9, ash);
  showCard('Reporting');
  await until(() => q('[data-slot="reporting-sheets"]'));
  const reportingTab = await until(() => (marks().reporting === '' && tabOf('reporting')?.textContent?.endsWith('1') ? tabOf('reporting')?.textContent : null));
  expect('the Reports page counts one reporting field', !!reportingTab, tabOf('reporting')?.textContent);
  // The Fields sheet's own group on the ribbon; ash picked says how it adds up and the whole schedule's value (0132, P3).
  grid('fields')?.querySelector<HTMLElement>('[data-slot="setup-row"][data-row="0"]')?.click();
  const ashSide = await until(() => q<HTMLElement>('[data-slot="field-rule"]'), 10_000);
  expect('the Fields group on the ribbon; ash picked: weighted by tonnes, 15.39 % for the whole schedule', !!q('[data-slot="schedule-page-buttons"] [data-slot="fields-group"]') && /weighted by/i.test(ashSide?.textContent ?? '') && Math.abs(Number(ashSide?.dataset.total) - 1_416_000 / 92_000) < 1e-9, { side: ashSide?.textContent, total: ashSide?.dataset.total });
  await picture?.('schedule-6c-reporting-fields');
  // The reports beside the play (0132, decision 4): ash a chart there.
  showCard('Play');
  const fieldBars = await until(() => (q('[data-slot="schedule-reports"] [data-slot="schedule-period-bars"]')?.getAttribute('data-fields') === '1' ? true : null));
  showCard('Output');
  await until(() => q('[data-slot="schedule-results"]'));
  const fieldCells = await until(() => (document.querySelectorAll('[data-slot="schedule-period-rows"] [data-slot="schedule-period-field"]').length > 0 ? document.querySelectorAll<HTMLElement>('[data-slot="schedule-period-rows"] [data-slot="schedule-period-field"]') : null));
  const firstAsh = fieldCells?.[0]?.textContent ?? '';
  expect('the output schedule: ash a chart of the reports and a column of its months, between 12 and 18 %', !!fieldBars && !!fieldCells && Number(firstAsh) >= 12 && Number(firstAsh) <= 18, { bars: !!fieldBars, first: firstAsh });
  q('[data-slot="schedule-periods"]')?.scrollIntoView();
  await picture?.('schedule-6d-by-period-fields');
  showCard('Reporting');
  await until(() => q('[data-slot="reporting-sheets"]'));
  reportingSheet('Periods');
  // A tick for each (0154): day, month and year to start with, how many of each the run makes beside it.
  const tickOf = (p: string) => q<HTMLElement>(`[data-slot="period-tick"][data-period="${p}"]`);
  const tickedNow = () => [...document.querySelectorAll<HTMLElement>('[data-slot="period-tick"][data-on="yes"]')].map((r) => r.dataset.period).join(', ');
  const howMany = (p: string) => Number(tickOf(p)?.dataset.count || 'x');
  await until(() => (howMany('year') > 0 ? true : null));
  const reportedBy = q('[data-slot="periods-page"] [data-slot="page-opens"]')?.textContent;
  expect('Reporting periods: day, month and year ticked, and twice as many shifts as days', tickedNow() === 'day, month, year' && reportedBy === 'The run is reported by day, month and year.' && howMany('day') > 30 && howMany('shift') === 2 * howMany('day') + 1, { on: tickedNow(), reportedBy, days: howMany('day'), shifts: howMany('shift') });
  for (const p of ['shift', 'quarter']) {
    tickOf(p)?.querySelector<HTMLElement>('[role="checkbox"]')?.click();
    await until(() => (tickOf(p)?.dataset.on === 'yes' ? true : null), 10_000);
  }
  expect('two more ticked', tickedNow() === 'shift, day, month, quarter, year', { on: tickedNow(), said: saidNow() });
  await picture?.('schedule-6q-reporting-periods');
  showCard('Output');
  await until(() => q('[data-slot="schedule-results"]'));
  // On Output at once, the run as it was: its shifts, as many as the page said.
  const byChoice = () => [...document.querySelectorAll<HTMLButtonElement>('[aria-label^="What the reports, the period rows"] button')];
  await until(() => (byChoice().length === 5 ? true : null), 10_000);
  const byOffered = byChoice().map((b) => b.textContent?.trim()).join(', ');
  byChoice().find((b) => b.textContent?.trim() === 'Shift')?.click();
  const everyShift = await until(() => [...document.querySelectorAll('[data-slot="schedule-periods"] h3')].find((h) => h.textContent?.startsWith('Every shift'))?.textContent ?? null, 5000);
  expect('Output offers the five ticked, and a row a shift, without a run', byOffered === 'Shift, Day, Month, Quarter, Year' && !!everyShift, { byOffered, everyShift });
  q('[data-slot="schedule-periods"]')?.scrollIntoView();
  await picture?.('schedule-6r-by-shift');
  // Past where the shifts stop, no shift is at the date. Then to a shift in the middle: its row in sight.
  const upto = () => q('[data-slot="schedule-upto"]')?.parentElement?.textContent ?? '';
  const rowsBox = () => q<HTMLElement>('[data-slot="schedule-period-rows"]');
  const nowInSight = () => {
    const [b, r] = [rowsBox()?.getBoundingClientRect(), q('[data-slot="schedule-period-row"][data-now="yes"]')?.getBoundingClientRect()];
    return !!b && !!r && r.top >= b.top && r.bottom <= b.bottom + 1;
  };
  const before = { said: upto(), rows: document.querySelectorAll('[data-slot="schedule-period-row"]').length, scrolled: rowsBox()?.scrollTop };
  expect('past the last shift, it says they have stopped', /after its shifts stop on/.test(before.said) && before.rows > 5, before);
  const was = dateHour();
  goToHour(100 * 12);
  await until(() => (nowInSight() ? true : null), 5000);
  expect('at a shift in the middle, its row is in sight', nowInSight() && /in .*18 Feb|in .*19 Feb|in .*20 Feb/.test(upto()), { said: upto(), scrolled: rowsBox()?.scrollTop, now: rowsBox()?.dataset.now });
  await picture?.('schedule-6s-by-shift-middle');
  goToHour(was);
  byChoice().find((b) => b.textContent?.trim() === 'Month')?.click();
  showCard('Reporting');
  await until(() => q('[data-slot="reporting-sheets"]'));
  reportingSheet('Periods');
  (await until(() => q<HTMLButtonElement>('[data-slot="periods-usual"]:not(:disabled)'), 5000))?.click();
  await until(() => (tickedNow() === 'day, month, year' ? true : null), 10_000);
  expect('The usual puts the three back', tickedNow() === 'day, month, year', { on: tickedNow(), said: saidNow() });
  showCard('Output');
  await until(() => q('[data-slot="schedule-results"]'));

  // The page shows the schedule picked on the Schedule side.
  const base = pickedSchedule();
  const first = base ? await scheduleTask(base, 0).catch(() => null) : null;
  expect("a task's words on hover: the first at the start", first?.why === 'at the start' && first.words.length >= 3, { why: first?.why, words: first?.words.length });

  // The run played in the view (0123, SS1), on Play (0132): all 48 solids reached, the view the page with the timeline
  // under it and the reports beside it, Play's own groups on the ribbon.
  const side = () => q('[data-tool-panel="schedule-side"]');
  const timeline = () => q('[data-slot="schedule-timeline"]');
  const timeNow = () => Number(timeline()?.dataset.time ?? -1);
  showCard('Play');
  const readied = await until(() => (Number(side()?.dataset.solids ?? 0) === 48 && timeline()?.dataset.visible === 'yes' && q('[data-slot="schedule-stage"]') && q('[data-slot="schedule-reports"]') ? true : null), 20_000);
  expect('Play: the run on its 48 solids, the view the page, the timeline under it, the reports beside it', !!readied, { solids: side()?.dataset.solids, end: timeline()?.dataset.end, visible: timeline()?.dataset.visible });
  const playGroups = groupsNow();
  expect("Play's groups on the row: Play, Look, Show, Follow, Speed, Periods, Make", playGroups.join() === 'schedule-play-group,schedule-look-group,schedule-show-group,schedule-follow-group,schedule-speed-group,schedule-periods-group,schedule-make-group' && q('[data-slot="schedule-page-wrap"]')?.classList.contains('hidden') === true, playGroups);
  const tap = async (key: string) => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
    await wait(40);
    window.dispatchEvent(new KeyboardEvent('keyup', { key, bubbles: true }));
    await wait(300);
  };
  q<HTMLButtonElement>('[data-slot="timeline-start"]')?.click();
  await until(() => (timeNow() === 0 ? true : null), 3000);
  q<HTMLButtonElement>('[data-slot="timeline-on"]')?.click();
  const firstEdge = await until(() => (timeNow() > 0 ? timeNow() : null), 3000);
  expect('On a period: to the start of February, 744 h in', firstEdge === 744, firstEdge);
  await tap('ArrowRight');
  const twoOn = timeNow();
  await tap('ArrowLeft');
  expect('→ and ← step a period on and back', twoOn === 744 + 672 && timeNow() === 744, { on: twoOn, back: timeNow() });
  q<HTMLButtonElement>('[data-slot="timeline-play"]')?.click();
  await wait(1200);
  const folded = q('[data-slot="schedule-page-wrap"]')?.classList.contains('hidden');
  const fps = Number(timeline()?.textContent?.match(/(\d+) fps/)?.[1] ?? 0);
  await picture?.('schedule-6c-playing');
  await tap(' ');
  const paused = timeNow();
  await wait(400);
  expect('Play runs the clock, the view the whole page; a tap of Space pauses it', paused > 744 && timeNow() === paused && !!folded && timeline()?.dataset.playing === 'no', { at: Math.round(paused), folded, fps });
  log(`schedule: playing at ${fps} fps`);

  // The motion (0123, SS2): each task shown half a second at the least, at the speed it plays (the whole schedule in a
  // minute: end / 60 h a second), the floor's glow three times that; a pin over each unit at work, on the stage; the looks.
  const end = Number(timeline()?.dataset.end ?? 0);
  const floorOk = Math.abs((play.minSpan.value as number) - 0.5 * (end / 60)) < 1e-6 && Math.abs((play.glow.value as number) - 1.5 * (end / 60)) < 1e-6;
  expect('the half-second floor and the glow at the speed it plays', floorOk, { minSpan: play.minSpan.value, glow: play.glow.value, end });
  const pinsShown = () => [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-pin"]')].filter((p) => p.style.display !== 'none' && p.dataset.at);
  const stageBox = q('[data-slot="schedule-stage"]')?.getBoundingClientRect();
  const pinned = await until(() => (pinsShown().length > 0 ? pinsShown() : null), 3000);
  const onStage = (pinned ?? []).every((p) => {
    const [x, y] = (p.dataset.at ?? '').split(',').map(Number);
    return !!stageBox && x >= 0 && y >= 0 && x <= stageBox.width && y <= stageBox.height;
  });
  expect('a pin over each unit at work, on the stage', !!pinned && onStage, { pins: pinned?.map((p) => `${p.dataset.unit}@${p.dataset.at}`) });
  await picture?.('schedule-6d-pins');
  choose(await until(() => q<HTMLSelectElement>('[data-slot="timeline-speed"]')), 'day');
  await wait(200);
  expect('a day a second: each task shown 12 h at the least, its floor glowing 36 h', play.minSpan.value === 12 && play.glow.value === 36, { minSpan: play.minSpan.value, glow: play.glow.value });
  choose(q<HTMLSelectElement>('[data-slot="timeline-speed"]'), 'whole');
  choose(await until(() => q<HTMLSelectElement>('[data-slot="timeline-look"]')), 'progress');
  await wait(200);
  const progress = play.colourBy.value === 1 && play.hideDone.value === 0;
  await picture?.('schedule-6e-progress');
  choose(q<HTMLSelectElement>('[data-slot="timeline-look"]'), 'ghost');
  await wait(200);
  const ghost = play.colourBy.value === 0 && play.part.value === 2 && play.hideDone.value === 0;
  await picture?.('schedule-6f-ghost');
  choose(q<HTMLSelectElement>('[data-slot="timeline-look"]'), 'mining');
  await wait(200);
  const mining = play.colourBy.value === 0 && play.part.value === 0 && play.hideDone.value === 1;
  expect('the looks: Progress coloured by when dug, Ghost faded and kept, Mining cut down and gone', progress && ghost && mining, { progress, ghost, mining });
  q<HTMLButtonElement>('[data-slot="timeline-pins"]')?.click();
  const pinsOff = await until(() => (document.querySelectorAll('[data-slot="schedule-pin"]').length === 0 ? true : null), 2000);
  q<HTMLButtonElement>('[data-slot="timeline-pins"]')?.click();
  const pinsBack = await until(() => (pinsShown().length > 0 ? true : null), 3000);
  expect('Pins off takes them away, on puts them back', !!pinsOff && !!pinsBack);
  if (viewport) await checkGround(viewport, { expect, show, picture, timeline, goTo: (t) => slide(t), end });
  const kept = timeNow();

  // A copy (0130, S2): from Base's right-click, the wet calendar swapped in on the way; its own parts, the same reserves;
  // picked, not run, its Settings saying the reserves are shared with Base and the wet calendar read by it alone. Then
  // renamed Wet season from its right-click, its own tables named for it; Base picked back, the date as it was.
  const wet = (await runCommand('table.import', { name: 'Wet calendar', csv: 'calendar,from,hours,availability,utilisation\nSite,2027-01-01,18,80,75\n' })).record.outputs.find((o) => o.change === 'created')?.id ?? '';
  await show(await projectSummary());
  await rightClick(q('[data-slot="schedule-item"][data-name="Base"]'), 'Copy…');
  const copyForm = await until(() => q('[data-slot="schedule-copy"]'));
  const owned = copyForm?.querySelector('[data-slot="schedule-copy-owned"]')?.textContent ?? '';
  choose(await until(() => copyForm?.querySelector<HTMLSelectElement>('[data-slot="schedule-copy-input"][data-part="calendars"] select') ?? null), wet);
  await wait(200);
  q<HTMLButtonElement>('[data-slot="schedule-copy-make"]')?.click();
  const copied = await until(() => (q('[data-slot="schedule-item"][data-name="Base copy"]')?.dataset.lit === 'yes' ? true : null));
  const notRun = await until(() => (/not run yet/.test(q('[data-slot="schedule-item"][data-name="Base copy"]')?.textContent ?? '') ? true : null));
  expect('Copy… from the right-click makes Base copy, picked, not run yet; its own copy of its parts', !!copied && !!notRun && /processes, equipment, rates, paths, dependencies, sets, shared names, groups/.test(owned), { owned });
  const sharedWith = await until(() => (q<HTMLElement>('[data-slot="schedule-tables-row"][data-part="table"]')?.dataset.shared === '1' && q<HTMLElement>('[data-slot="schedule-tables-row"][data-part="calendars"]')?.dataset.picked === 'Wet calendar' ? true : null));
  const calendarsNow = inputsOf('calendars');
  expect("its Settings: the reserves shared with Base, the wet calendar its own; Inputs list both calendars, each read by one", !!sharedWith && calendarsNow.join() === 'Site calendar:1,Wet calendar:1' && inputsOf('deposit').join() === 'Sample reserves:2', { calendars: calendarsNow, deposit: inputsOf('deposit'), shared: q('[data-slot="schedule-tables-row"][data-part="table"] [data-slot="schedule-shared-with"]')?.textContent });
  await picture?.('schedule-6g0-copy-settings');
  await rightClick(q('[data-slot="schedule-item"][data-name="Base copy"]'), 'Rename');
  const box = await until(() => q<HTMLInputElement>('[data-slot="scenario-rename"]'));
  if (box) {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(box, 'Wet season');
    box.dispatchEvent(new Event('input', { bubbles: true }));
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  }
  const renamed = await until(() => q('[data-slot="schedule-item"][data-name="Wet season"]'));
  const ownNamed = (await projectSummary()).objects.filter((o) => o.name.startsWith('Wet season ')).map((o) => o.name).sort();
  expect('Rename from the right-click: Wet season, its own tables named for it', !!renamed && ownNamed.includes('Wet season equipment') && ownNamed.includes('Wet season groups'), { ownNamed });
  q<HTMLButtonElement>('[data-slot="schedule-item"][data-name="Base"]')?.click();
  await until(() => (q('[data-slot="schedule-item"][data-name="Base"]')?.dataset.lit === 'yes' && q('[data-tool-panel="schedule-side"]')?.getAttribute('data-schedule') === 'Base' ? true : null));
  showCard('Play');
  const back = await until(() => (timeline()?.dataset.visible === 'yes' && Math.abs(timeNow() - kept) < 1e-6 ? true : null), 10_000);
  expect('Base picked back plays from the same date', !!back, { kept: Math.round(kept), now: Math.round(timeNow()) });

  // A rates row and a unit shown on the pit (SS3). A third rates row, LD1 digging waste on strips S1 and S2 (no paths, so
  // the waste is open to it), lights those strips' 16 solids exactly; LD1 itself is first choice on all 48 (the coal); Play puts the play back.
  const stageSaid = saidNow;
  showCard('All rates');
  // Every unit's rates (0132, decision 5; 0149) opens as a grid: a row a unit, a column a process, each cell its rate; LD1 has none
  // for Waste dig, so its cell's + makes the row, picked, its rate said to fix beside.
  const rateGrid = await until(() => (q('[data-slot="rates-grid"]')?.getAttribute('data-processes') === '2' ? q('[data-slot="rates-grid"]') : null));
  const ex1Waste = q<HTMLInputElement>('[data-slot="rates-cell"][data-who="EX1"][data-process="Waste dig"] input')?.value;
  expect('Across units, Rates: a grid of the units by the two processes, EX1 1000 on Waste dig, LD1 none', !!rateGrid && ex1Waste === '1000' && !!q('[data-slot="rates-cell"][data-who="LD1"][data-process="Waste dig"] [data-slot="rates-cell-add"]'), { who: rateGrid?.getAttribute('data-who'), ex1Waste });
  await picture?.('schedule-6f-rates-grid');
  q<HTMLButtonElement>('[data-slot="rates-cell"][data-who="LD1"][data-process="Waste dig"] [data-slot="rates-cell-add"]')?.click();
  const fixRate = await until(() => (q('[data-slot="rates-fix-line"][data-row="3"]') && /Row 3: LD1, Waste dig/.test(q('[data-slot="rate-picked"]')?.textContent ?? '') ? true : null), 5000);
  expect("a cell's + makes LD1's Waste dig row, picked, 'Row 3 has no rate' to fix", !!fixRate && /Row 3 has no rate/.test(q('[data-slot="rates-to-fix"]')?.textContent ?? ''), q('[data-slot="rates-to-fix"]')?.textContent?.slice(0, 160));
  pickChoice('rates-show', 'By unit');
  await until(() => rowsIn('rates') === 3);
  for (const [col, words, pick] of [
    ['unit', 'LD1', true],
    ['process', 'Waste dig', true],
    ['where', 'strip: S1-S2', false],
    ['rate', '800', false],
  ] as const) {
    if (pick) choose(await until(() => selectIn('rates', `${col} of row 3`)), words);
    else await type(await until(() => boxIn('rates', `${col} of row 3`)), words);
    await until(() => (pick ? selectIn('rates', `${col} of row 3`)?.value === words : boxIn('rates', `${col} of row 3`)?.value === words && !boxIn('rates', `${col} of row 3`)?.classList.contains('text-edited')));
    await wait(300);
  }
  await until(() => page()?.dataset.ready === 'yes');
  (await until(() => grid('rates')?.querySelector<HTMLButtonElement>('[data-slot="schedule-show-reach"][data-row="3"]')))?.click();
  const rowShown = await until(() => (play.reach.value === 1 && /rates row 3 \(LD1, Waste dig, strip: S1-S2\): 16 leaves, 16 solids shown/.test(stageSaid()) ? true : null));
  const besideNow = await until(() => (q('[data-slot="schedule-column"]')?.getAttribute('data-beside') === 'yes' && q('[data-slot="schedule-stage"] .viewport-host') ? true : null), 5000);
  expect('Show rates row 3 on the pit: strips S1 and S2, 16 solids exactly, the pit opened beside the page', !!rowShown && !!besideNow, { reach: play.reach.value, said: stageSaid().match(/rates row[^;]*/)?.[0], beside: !!besideNow });
  await picture?.('schedule-6g-reach-row');
  showCard('Units');
  (await until(() => q<HTMLButtonElement>('[data-slot="schedule-unit"][data-unit="LD1"]')))?.click();
  (await until(() => q<HTMLButtonElement>('[data-slot="schedule-unit-card"][data-unit="LD1"] [data-slot="schedule-show-reach"][data-unit="LD1"]')))?.click();
  const unitShown = await until(() => (/LD1: first choice on 48 leaves, after another unit on 0; 48 solids shown/.test(stageSaid()) ? true : null));
  expect('Show LD1 on the pit: first choice on all 48 (the coal)', !!unitShown && play.reach.value === 1, stageSaid().match(/LD1:[^;]*;[^;]*/)?.[0]);
  await picture?.('schedule-6h-reach-unit');
  // Another tab lets the reach go (0132): Play shows the play as it is, and plays.
  showCard('Play');
  const reachGone = await until(() => (play.reach.value === 0 ? true : null), 3000);
  (await until(() => q<HTMLButtonElement>('[data-slot="timeline-play"]')))?.click();
  await wait(300);
  await tap(' ');
  expect('Play lets the reach go and plays', !!reachGone && timeline()?.dataset.playing === 'no', { reach: play.reach.value });
  showCard('All rates');
  (await until(() => q<HTMLElement>('[data-slot="rates-cell"][data-who="LD1"][data-process="Waste dig"]')))?.click();
  await until(() => /Row 3: LD1, Waste dig/.test(q('[data-slot="rate-picked"]')?.textContent ?? ''), 5000);
  q<HTMLButtonElement>('[data-slot="rates-remove"]')?.click();
  const removedRate = await until(() => (q('[data-slot="rates-cell"][data-who="LD1"][data-process="Waste dig"] [data-slot="rates-cell-add"]') && !q('[data-slot="rate-picked"]') ? true : null), 10_000);
  expect("a grid cell picks its row, Remove on the ribbon takes it out", !!removedRate);

  // The old Paths part opens Equipment's Across units (0132, decision 8); no path lines yet.
  focusPart(pickedSchedule(), 'paths');
  const acrossOpen = await until(() => (q('[data-slot="schedule-tabs"]')?.getAttribute('data-on') === 'equipment' && q('[data-slot="schedule-across-units"]')?.getAttribute('aria-pressed') === 'true' && q('[data-slot="across-units"]') ? true : null), 5000);
  expect("Paths opens Equipment's Across units", !!acrossOpen, { on: q('[data-slot="schedule-tabs"]')?.getAttribute('data-on'), across: q('[data-slot="schedule-across-units"]')?.getAttribute('aria-pressed') });
  q<HTMLButtonElement>('[data-slot="schedule-across-units"]')?.click();
  await until(() => (q('[data-slot="schedule-across-units"]')?.getAttribute('aria-pressed') === 'false' ? true : null), 5000);

  // The equipment window (0131, S6b): the buttons in the ribbon across the top, EX1's Path tab a table typed in like a
  // spreadsheet. New line puts EX1 on the waste everywhere (48 tasks); strip S3, S1-S2 typed takes 24; across the strips
  // written as its order; Split per strip makes three lines of 8, S3, S1 and S2, in the written order; line 3 up gives S3,
  // S2, S1; line 1 saved as the named range East names it, its strip tinted from the range; Copy path to LD1 gives LD1
  // the three lines. Every row taken out again after, so the run below digs as before.
  // The setup as the engine has it, read every 200 ms while these steps run, for what a cell wrote.
  const reading = setInterval(() => void scheduleSetup(pickedSchedule() ?? '').then((v) => (setupNow = v)).catch(() => undefined), 200);
  const planBefore = viewport?.planView ?? null;
  showCard('Units');
  (await until(() => q<HTMLButtonElement>('[data-slot="schedule-unit"][data-unit="EX1"]')))?.click();
  const ex1 = () => q('[data-slot="schedule-unit-card"][data-unit="EX1"]');
  (await until(() => ex1()?.querySelector<HTMLButtonElement>('[data-unit-tab="path"]')))?.click();
  // The path opens as text (0133); its table, a click away, is what these steps drive.
  [...((await until(() => q('[data-slot="unit-path-shown"]')))?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find((b) => b.textContent === 'Table')?.click();
  const pathOf = () => q<HTMLElement>('[data-slot="unit-path"]');
  const pathRows = () => [...document.querySelectorAll<HTMLElement>('[data-slot="unit-path-row"]')];
  const levelIn = (row: HTMLElement | undefined, level: string) => row?.querySelector<HTMLInputElement>(`input[data-slot="unit-path-level"][data-level="${level}"]`) ?? null;
  const strips = () => pathRows().map((r) => levelIn(r, 'Strip')?.value ?? '');
  const takes = () => pathRows().map((r) => r.querySelector<HTMLElement>('[data-slot="unit-path-takes"]')?.dataset.tasks ?? '');
  const inRibbon = (slot: string) => q<HTMLButtonElement>(`[data-slot="schedule-ribbon"] [data-slot="${slot}"]`);
  const empty = await until(() => (pathOf()?.dataset.lines === '0' && !!inRibbon('schedule-new-line') && !!inRibbon('schedule-new-unit') ? true : null));
  expect('the row: Units and Path; EX1 has no lines yet', !!empty && !q('[data-slot="schedule-setup"] [data-slot="table-ribbon"]'), { lines: pathOf()?.dataset.lines, groups: [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-ribbon"] [data-group]')].map((g) => g.dataset.group) });
  inRibbon('schedule-new-line')?.click();
  const oneLine = await until(() => (pathRows().length === 1 && takes()[0] === '48' ? true : null), 10_000);
  expect('New line: EX1 line 1 on the waste everywhere, taking all 48 waste tasks', !!oneLine, { rows: pathRows().length, takes: takes(), said: saidNow() });
  await type(await until(() => levelIn(pathRows()[0], 'Strip')), 'S3, S1-S2');
  const typed = await until(() => (cellOf('paths', 0, 'place') === 'strip: S3, S1-S2' && takes()[0] === '24' ? true : null), 10_000);
  expect('strip S3, S1-S2 typed in its cell: written as the place, taking 24', !!typed, { place: cellOf('paths', 0, 'place'), takes: takes() });
  choose(await until(() => pathRows()[0]?.querySelector<HTMLSelectElement>('select[data-slot="unit-path-order"]') ?? null), 'block, strip');
  const across = await until(() => (cellOf('paths', 0, 'order') === 'block, strip' ? true : null), 10_000);
  expect('across the strips: the order column written block, strip', !!across, { order: cellOf('paths', 0, 'order'), said: saidNow() });
  pathRows()[0]?.click();
  await until(() => (pathRows()[0]?.dataset.picked === 'yes' && !inRibbon('schedule-split-line')?.disabled ? true : null));
  inRibbon('schedule-split-line')?.click();
  const split = await until(() => (strips().join('|') === 'S3|S1|S2' && takes().join() === '8,8,8' ? true : null), 10_000);
  expect('Split per strip: three lines, S3, S1 and S2 in the written order, 8 tasks each', !!split, { strips: strips(), takes: takes(), said: saidNow() });
  await picture?.('schedule-6h3-path-table');
  pathRows()[2]?.querySelector<HTMLButtonElement>('[data-slot="unit-path-up"]')?.click();
  const moved3 = await until(() => (strips().join('|') === 'S3|S2|S1' ? true : null), 10_000);
  expect('line 3 up: S3, S2, S1', !!moved3, { strips: strips(), lines: pathRows().map((r) => r.dataset.line) });
  pathRows()[0]?.click();
  await until(() => (!inRibbon('schedule-save-range')?.disabled ? true : null));
  inRibbon('schedule-save-range')?.click();
  const nameBox = await until(() => q<HTMLInputElement>('[data-slot="unit-path-name-range"] input'));
  if (nameBox) {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(nameBox, 'East');
    nameBox.dispatchEvent(new Event('input', { bubbles: true }));
    await wait(60);
    nameBox.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  }
  const named = await until(() => {
    const strip = levelIn(pathRows()[0], 'Strip');
    return q('[data-slot="unit-path-range-item"][data-range="East"]') && /^range: /.test(cellOf('paths', 0, 'place')) && strip?.value === 'S3' && strip.closest('td')?.className.includes('bg-primary') ? true : null;
  }, 10_000);
  expect('line 1 saved as the named range East: it names it, its strip S3 tinted from the range', !!named, { place: cellOf('paths', 0, 'place'), strip: levelIn(pathRows()[0], 'Strip')?.value, said: saidNow() });
  const trigger = inRibbon('schedule-copy-path')?.parentElement;
  trigger?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, buttons: 1, pointerId: 1, pointerType: 'mouse', isPrimary: true, bubbles: true, cancelable: true }));
  (await until(() => q<HTMLElement>('[data-slot="schedule-copy-path-to"][data-to="LD1"]')))?.click();
  await until(() => /copied to LD1/.test(saidNow()), 10_000);
  (await until(() => q<HTMLButtonElement>('[data-slot="schedule-unit"][data-unit="LD1"]')))?.click();
  const pathCopied = await until(() => (q('[data-slot="unit-path"][data-unit="LD1"]')?.getAttribute('data-lines') === '3' ? true : null), 10_000);
  expect('Copy path to LD1: LD1 has the three lines', !!pathCopied, { lines: q('[data-slot="unit-path"]')?.getAttribute('data-lines'), said: saidNow() });

  // The pit (0131, S6c): EX1's three lines (S3 by the range East, S2, S1) coloured by lines, its 24 blocks and the route
  // through them; by units all 48 with a task, the first choice's colour; by order, and Play walks it; line 2 picked
  // lights its 8 and draws its route alone. Edit on the pit with line 1 picked: S4 B1 put on (two seams, 10 tasks), S3
  // B2 taken off (8 again), kept on the line by hand; S4 B1's why says so. Two blocks of S5 picked make a line in the
  // fewest words (4 tasks). Across units: a range a row, EX1 and LD1 on the same ranges; a cell opens LD1's path at its line.
  (await until(() => q<HTMLButtonElement>('[data-slot="schedule-unit"][data-unit="EX1"]')))?.click();
  const bar = () => q<HTMLElement>('[data-slot="pit-bar"]');
  const pitSaid = () => q('[data-slot="pit-said"]')?.textContent ?? '';
  const shownAs = (words: string) => [...(q('[data-slot="pit-shown"]')?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find((b) => b.textContent === words)?.click();
  await until(() => q('[data-slot="unit-path"][data-unit="EX1"]'));
  pathRows().find((r) => r.dataset.picked === 'yes')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  await until(() => (pathRows().every((r) => r.dataset.picked === 'no') ? true : null));
  const byLines = await until(() => (bar()?.dataset.shown === 'lines' && bar()?.dataset.painted === '24' && viewport?.routePoints === 24 && /24 solids shown/.test(pitSaid()) ? true : null), 10_000);
  expect("the pit by EX1's lines: its 24 blocks a shade a line, the route through all 24", !!byLines, { painted: bar()?.dataset.painted, route: viewport?.routePoints, said: pitSaid() });
  await picture?.('schedule-6h4-pit-lines');
  // The Equipment screen as the prototype (Equipment screen plan): the page the equipment's, the pit in plan with its
  // strips, blocks and lines named, a colour a line as in the table, every path column on screen, the coverage as bars.
  const column = q<HTMLElement>('[data-slot="schedule-column"]');
  expect('on Equipment the page is the equipment\'s: no timeline, reports or check beside it, the equipment the larger share', column?.dataset.equipment === 'yes' && timeline()?.dataset.visible !== 'yes' && !q('[data-slot="schedule-reports"]') && !q('[data-slot="schedule-check"]') && (q<HTMLElement>('[data-slot="schedule-page"]')?.clientHeight ?? 0) > (q<HTMLElement>('[data-slot="schedule-stage"]')?.clientHeight ?? 0), {
    equipment: column?.dataset.equipment,
    timeline: timeline()?.dataset.visible,
    reports: !!q('[data-slot="schedule-reports"]'),
    check: !!q('[data-slot="schedule-check"]'),
    dock: q<HTMLElement>('[data-slot="schedule-page"]')?.clientHeight,
    stage: q<HTMLElement>('[data-slot="schedule-stage"]')?.clientHeight,
  });
  expect('the pit in plan from above on Equipment', viewport?.planView === true, { plan: viewport?.planView, before: planBefore });
  const labelsBox = () => q<HTMLElement>('[data-slot="pit-labels"]');
  const labelled = await until(() => (labelsBox()?.dataset.strips === '6' && Number(labelsBox()?.dataset.blocks) > 0 && Number(labelsBox()?.dataset.lines) > 0 && labelsBox()?.dataset.on === labelsBox()?.dataset.labels ? true : null), 10_000);
  expect("strips and blocks named on the pit, each of EX1's blocks by its line, every name on screen", !!labelled, { ...labelsBox()?.dataset });
  const chips = pathRows().map((r) => r.querySelector<HTMLElement>('[data-slot="unit-path-line"]')?.dataset.colour ?? '');
  const keys = [...document.querySelectorAll<HTMLElement>('[data-slot="pit-line-key"]')].map((k) => k.dataset.colour ?? '');
  expect('a colour a line, the same in the table and the legend', chips.length === 3 && new Set(chips).size === 3 && keys.join() === chips.join(), { chips, keys });
  const tableBox = q<HTMLElement>('[data-slot="unit-path-table"]')?.parentElement;
  expect('every path column on screen without scrolling sideways', !!tableBox && tableBox.scrollWidth <= tableBox.clientWidth + 1, { scroll: tableBox?.scrollWidth, width: tableBox?.clientWidth, window: [innerWidth, innerHeight] });
  const coverShown = await until(() => (q<HTMLElement>('[data-slot="cover-bar"][data-unit="EX1"]')?.dataset.tasks === '24' && q('[data-slot="cover-bar-shared"]') && q('[data-slot="cover-bar-gap"]') ? true : null), 10_000);
  expect('what the paths cover as bars: EX1 24 tasks, Shared and On no path', !!coverShown, { bars: [...document.querySelectorAll<HTMLElement>('[data-slot="cover-bar"]')].map((b) => `${b.dataset.unit}:${b.dataset.tasks}`), shared: q<HTMLElement>('[data-slot="cover-bar-shared"]')?.dataset.blocks, gap: q<HTMLElement>('[data-slot="cover-bar-gap"]')?.dataset.blocks });
  q<HTMLButtonElement>('[data-slot="cover-bar"][data-unit="EX1"]')?.click();
  const barShown = await until(() => (play.reach.value === 1 && q<HTMLElement>('[data-slot="cover-bar"][data-unit="EX1"]')?.dataset.on === 'yes' && /EX1: first choice on/.test(stageSaid()) ? true : null), 10_000);
  q<HTMLButtonElement>('[data-slot="cover-bar"][data-unit="EX1"]')?.click();
  const barGone = await until(() => (play.reach.value === 0 ? true : null), 5000);
  expect("EX1's bar clicked shows its blocks on the pit, again shows all", !!barShown && !!barGone, { said: stageSaid().match(/EX1:[^;]*/)?.[0] });
  const ranges = q<HTMLElement>('[data-slot="schedule-equipment-left"] [data-slot="unit-path-ranges"]');
  expect('Named ranges down the left under the units, East among them', !!ranges && !!ranges.querySelector('[data-range="East"]') && !q('[data-slot="unit-path"] [data-slot="unit-path-ranges"]'), { ranges: ranges?.dataset.ranges });
  shownAs('Units');
  const byUnits = await until(() => (bar()?.dataset.painted === '48' && /Waste dig: 48 solids with a task/.test(pitSaid()) && viewport?.routePoints === 0 && !!q('[data-slot="pit-legend"]') ? true : null), 10_000);
  expect("the pit by units: all 48 blocks with a waste task in their first choice's colour, the legend under it", !!byUnits, { painted: bar()?.dataset.painted, said: pitSaid() });
  await picture?.('schedule-6h5-pit-units');
  shownAs('Order');
  (await until(() => q<HTMLButtonElement>('[data-slot="pit-play"]')))?.click();
  const playingOrder = await until(() => (Number(bar()?.dataset.upTo) > 0 && Number(bar()?.dataset.upTo) < 24 ? Number(bar()?.dataset.upTo) : null), 5000);
  const played = await until(() => (bar()?.dataset.upTo === '' && viewport?.routePoints === 24 ? true : null), 20_000);
  expect("the pit by order: Play walks EX1's 24 blocks and ends with the whole route", !!playingOrder && !!played, { midway: playingOrder, route: viewport?.routePoints });
  await picture?.('schedule-6h6-pit-order');
  shownAs('Lines');
  pathRows()[1]?.click();
  const lit2 = await until(() => (pathRows()[1]?.dataset.picked === 'yes' && viewport?.routePoints === 8 ? true : null), 10_000);
  expect('line 2 picked: its 8 blocks lit, its route alone', !!lit2, { route: viewport?.routePoints });
  await picture?.('schedule-6h7-pit-line-route');
  const solidNamed = new Map((await projectSummary()).objects.map((o) => [o.name, o.id]));
  if (inView) {
    pathRows()[0]?.click();
    await until(() => (pathRows()[0]?.dataset.picked === 'yes' ? true : null));
    const row0 = () => Number(pathRows()[0]?.dataset.row ?? 0) - 1;
    inRibbon('schedule-edit-on-pit')?.click();
    await until(() => (bar()?.dataset.editing === 'yes' && bar()?.dataset.painted === '8' ? true : null), 10_000);
    inView.pick([solidNamed.get('S4 B1 U') ?? '']);
    const putOn = await until(() => (takes()[0] === '10' && /S4/.test(cellOf('paths', row0(), 'add')) ? true : null), 10_000);
    expect('Edit on the pit: S4 B1 clicked goes on line 1 by hand, two seams, 10 tasks', !!putOn, { takes: takes(), add: cellOf('paths', row0(), 'add'), said: saidNow() });
    await until(() => (bar()?.dataset.painted === '10' ? true : null), 10_000);
    inView.pick([solidNamed.get('S3 B2 L') ?? '']);
    const takenOff = await until(() => (takes()[0] === '8' && /S3/.test(cellOf('paths', row0(), 'leave out')) ? true : null), 10_000);
    expect('Edit on the pit: S3 B2 clicked comes off line 1, left out by hand, 8 tasks again', !!takenOff, { takes: takes(), leave: cellOf('paths', row0(), 'leave out'), said: saidNow() });
    await picture?.('schedule-6h8-pit-edit');
    inRibbon('schedule-edit-on-pit')?.click();
    await until(() => (bar()?.dataset.editing === 'no' ? true : null));
    inView.pick([solidNamed.get('S4 B1 U') ?? '']);
    const why = await until(() => {
      const w = q<HTMLElement>('[data-slot="pit-why"]');
      return w?.dataset.words === 'S4 › B1 › U' && /EX1 line 1[^,]*, first choice, taken on by hand/.test(w.textContent ?? '') ? w.textContent : null;
    }, 10_000);
    expect('S4 B1 picked: its why names EX1 line 1, first choice, taken on by hand', !!why, { why: q('[data-slot="pit-why"]')?.textContent?.slice(0, 200) });
    const changes = await until(() => (q('[data-slot="unit-path-cover-change"]') ? q('[data-slot="unit-path-cover-changes"]')?.textContent : null), 5000);
    expect("what the paths cover names line 1's changes by hand", !!changes && /took on/.test(changes) && /left off/.test(changes), { changes: changes?.slice(0, 160) });
    inView.pick([solidNamed.get('S5 B1 U') ?? '', solidNamed.get('S5 B3 U') ?? '']);
    await until(() => (!q('[data-slot="pit-why"]') && !inRibbon('schedule-line-from-pick')?.disabled ? true : null));
    inRibbon('schedule-line-from-pick')?.click();
    const fromPick = await until(() => (pathRows().length === 4 && takes()[3] === '4' ? true : null), 10_000);
    expect('Line from pick: S5 B1 and B3 make line 4 in the fewest words, 4 tasks', !!fromPick, { rows: pathRows().length, takes: takes(), said: saidNow() });
    inView.pick([]);
  }
  inRibbon('schedule-across-units')?.click();
  const acrossShared = await until(() => {
    const t = q<HTMLElement>('[data-slot="across-units"]');
    const both = [...document.querySelectorAll<HTMLElement>('[data-slot="across-row"]')].filter((r) => r.querySelector('[data-unit="EX1"]')?.getAttribute('data-lines') && r.querySelector('[data-unit="LD1"]')?.getAttribute('data-lines'));
    return t && both.length >= 2 ? both.length : null;
  }, 10_000);
  expect('Across units: a range a row, EX1 and LD1 on the same ranges', !!acrossShared, { rows: q('[data-slot="across-units"]')?.getAttribute('data-rows'), shared: acrossShared });
  await picture?.('schedule-6h9-across-units');
  q<HTMLElement>('[data-slot="across-cell"][data-unit="LD1"] button')?.click();
  const ld1Opened = await until(() => (q('[data-slot="unit-path"][data-unit="LD1"]') && pathRows().some((r) => r.dataset.picked === 'yes') ? true : null), 10_000);
  expect("a cell opens LD1's path at its line", !!ld1Opened);
  showCard('Processes');
  const putBack = await until(() => (viewport?.planView === planBefore ? true : null), 5000);
  expect('leaving Equipment puts the camera back as it was', !!putBack, { plan: viewport?.planView, before: planBefore });
  // Every path line taken out at once, the paths table's rows written empty (one undo would put them back).
  const pathsTable = (await scheduleSetup(pickedSchedule() ?? '')).tables.find((t) => t.part === 'paths');
  if (pathsTable) await show((await runCommand('table.set_rows', { table: pathsTable.id, columns: pathsTable.columns.filter((c) => !c.calculated).map((c) => c.name), rows: [] })).summary);
  const cleared = await until(() => ((setupNow?.tables.find((t) => t.part === 'paths')?.rows.length ?? -1) === 0 ? true : null), 10_000);
  expect('every path line taken out again', !!cleared, { rows: setupNow?.tables.find((t) => t.part === 'paths')?.rows.length });
  await until(() => page()?.dataset.ready === 'yes');
  clearInterval(reading);

  // A run on an older table (SS3): the table changed after the run is said on the list and in the check (on the Scenario
  // page), never refused; Run again keeps the date and says how the finish moved (as before: nothing it digs changed).
  showCard('Settings');
  const dated = timeNow();
  await show((await runCommand('object.set_attributes', { cells: [{ object: table, attribute: 'note', value: 'survey moved' }] })).summary);
  const older = await until(() => q('[data-slot="schedule-item"][data-name="Base"] [data-slot="schedule-older"]'));
  const tableLine = await until(() => q<HTMLElement>('[data-slot="schedule-check-line"][data-part="table"]'));
  expect('the table changed: "run on an older table" on the list, said in the check, Run still on', !!older && tableLine?.dataset.refuses === 'no' && page()?.dataset.ready === 'yes', { line: tableLine?.textContent?.slice(0, 120) });
  await picture?.('schedule-6i-older-table');
  q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
  const moved = await until(() => q('[data-slot="schedule-side-said"]')?.textContent?.match(/Base finishes [^;]*?(as before|sooner|later)/)?.[0], 30_000);
  const fresh = await until(() => (!q('[data-slot="schedule-item"][data-name="Base"] [data-slot="schedule-older"]') ? true : null));
  expect('Run again: the date kept, the finish said, the list no longer older', !!moved && /as before/.test(moved) && !!fresh && Math.abs(timeNow() - dated) < 1e-6, { moved, kept: Math.round(dated), now: Math.round(timeNow()) });
  await picture?.('schedule-6j-run-again');

  // Results following the date and the reports on the right (0123, SS4): at the start of February the reports say
  // February; its month's row is marked, the event log and By leaf mark what's under way and keep it in sight; a period's row
  // takes the date there. Trace February's waste: every step checks; a leaf's click picks its solids, and the picked block
  // says its leaf, its tasks, who may dig it (EX1 first) and its checks.
  const ribbonOf = '[data-slot="schedule-ribbon"]';
  showCard('Play');
  (await until(() => q<HTMLButtonElement>('[data-slot="timeline-start"]')))?.click();
  await until(() => (timeNow() === 0 ? true : null), 3000);
  q<HTMLButtonElement>('[data-slot="timeline-on"]')?.click();
  const feb = await until(() => (q('[data-slot="schedule-reports"]')?.dataset.period === '2027-02' ? true : null), 5000);
  const febWaste = Number(q<HTMLElement>('[data-slot="schedule-period-figure"][data-process="Waste dig"]')?.dataset.done ?? -1);
  // Play opens by the processes' own names, and Show leaves one out of the sentence, the rows and the charts (0149).
  const playSaid = () => q<HTMLElement>('[data-slot="play-opens"]')?.dataset.lead ?? '';
  const opensFeb = playSaid();
  expect("Play opens with February by the processes' own names, and how busy each unit is", /^In Feb 2027: Waste dig [\d.,]+ .*BCM.*\. EX1 is .*; LD1 is .*\.$/.test(opensFeb), opensFeb);
  const chartCount = () => q<HTMLElement>('[data-slot="schedule-reports"] [data-slot="schedule-period-bars"]')?.dataset.charts;
  const chartsWas = Number(chartCount());
  const tickShow = async (name: string) => {
    q<HTMLButtonElement>('[data-slot="play-show"]')?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0, pointerType: 'mouse' }));
    (await until(() => q<HTMLElement>(`[data-slot="play-show-item"][data-name="${name}"]`), 3000))?.click();
    document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    await until(() => (q('[data-slot="play-show-item"]') ? null : true), 3000);
  };
  await tickShow('Waste dig');
  const without = await until(() => (!/Waste dig/.test(playSaid()) && !q('[data-slot="schedule-period-figure"][data-process="Waste dig"]') && Number(chartCount()) === chartsWas - 1 ? true : null), 3000);
  await picture?.('schedule-6k-play-show');
  await tickShow('Waste dig');
  const withIt = await until(() => (playSaid() === opensFeb && Number(chartCount()) === chartsWas ? true : null), 3000);
  expect('Show leaves Waste dig out and puts it back', !!without && !!withIt, { said: playSaid(), charts: chartCount() });
  expect('the reports follow the date: February, its waste', !!feb && febWaste > 0, { period: q('[data-slot="schedule-reports"]')?.dataset.period, waste: febWaste });
  showCard('Output');
  (await until(() => button('Summary', ribbonOf)))?.click();
  const periodNow = await until(() => (q('[data-slot="schedule-period-rows"]')?.dataset.now === '2027-02' && q('[data-slot="schedule-period-row"][data-now="yes"]') ? true : null), 5000);
  expect('a row a month: February marked now', !!periodNow, q('[data-slot="schedule-period-rows"]')?.dataset.now);
  q<HTMLElement>('[data-slot="schedule-period-row"]')?.click();
  const toJan = await until(() => (timeNow() === 0 ? true : null), 3000);
  showCard('Play');
  (await until(() => q<HTMLButtonElement>('[data-slot="timeline-on"]')))?.click();
  await until(() => (timeNow() === 744 ? true : null), 3000);
  expect("a period's row takes the date to its start", !!toJan);
  showCard('Output');
  (await until(() => button('Lines', ribbonOf)))?.click();
  // In sight: the row's box inside the list's, below its head row.
  const inSight = (list: string, row: string) => {
    const box = q(list)?.getBoundingClientRect();
    const r = q(row)?.getBoundingClientRect();
    return !!box && !!r && r.top >= box.top + 18 && r.bottom <= box.bottom + 1;
  };
  const logNow = await until(() => (Number(q('[data-slot="schedule-log"]')?.dataset.now ?? 0) >= 1 && inSight('[data-slot="schedule-log"]', '[data-slot="schedule-log-row"][data-now="yes"]') ? q('[data-slot="schedule-log"]') : null), 5000);
  expect('Lines: 96 rows, those under way at the date marked and in sight', logNow?.dataset.rows === '96', { rows: logNow?.dataset.rows, now: logNow?.dataset.now });
  await picture?.('schedule-6k-event-log');
  button('By leaf', ribbonOf)?.click();
  const leafNow = await until(() => (Number(q('[data-slot="schedule-leaf-rows"]')?.dataset.now ?? 0) >= 1 && inSight('[data-slot="schedule-leaf-rows"]', '[data-slot="schedule-leaf-row"][data-state="digging"]') ? q('[data-slot="schedule-leaf-rows"]') : null), 5000);
  expect('By leaf: 48 leaves, those being dug at the date marked and in sight', leafNow?.dataset.rows === '48', { rows: leafNow?.dataset.rows, now: leafNow?.dataset.now });
  button('Summary', ribbonOf)?.click();
  const nowLine = await until(() => (q<HTMLElement>('[data-slot="schedule-gantt-now"]')?.style.display === '' ? true : null), 5000);
  expect('Gantt: the date a line over the bars', !!nowLine);
  showCard('Play');
  (await until(() => q<HTMLElement>('[data-slot="schedule-trace-open"][data-process="Waste dig"]')))?.click();
  const traced = await until(() => q('[data-slot="schedule-trace"]'), 10_000);
  const traceChecks = [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-trace"] [data-slot="trace-check"]')].map((c) => c.dataset.ok);
  expect("Trace February's waste: its tasks and leaves, every step checked", traced?.dataset.ok === 'yes' && Number(traced.dataset.tasks) > 0 && Number(traced.dataset.leaves) > 0 && traceChecks.length >= 2, { ok: traced?.dataset.ok, tasks: traced?.dataset.tasks, leaves: traced?.dataset.leaves, checks: traceChecks, said: traced?.querySelector('[data-slot="trace-check"][data-ok="no"]')?.textContent });
  await picture?.('schedule-6l-trace');
  q<HTMLElement>('[data-slot="trace-leaf"]')?.click();
  q<HTMLElement>('[data-slot="schedule-trace-back"]')?.click();
  const pickCard = await until(() => (q('[data-slot="schedule-pick-diggers"]') ? q('[data-slot="schedule-pick"]') : null), 10_000);
  const firstDigger = q<HTMLElement>('[data-slot="schedule-pick-digger"][data-first="yes"]')?.dataset.unit;
  const pickChecks = [...(pickCard?.querySelectorAll<HTMLElement>('[data-slot="trace-check"]') ?? [])].map((c) => c.dataset.ok);
  expect('the picked block: its tasks, who may dig it (EX1 first for the waste), its checks', !!pickCard && firstDigger === 'EX1' && (pickCard?.querySelectorAll('[data-slot="schedule-pick-task"]').length ?? 0) >= 1 && pickChecks.length >= 2 && pickChecks.every((c) => c === 'yes'), { firstDigger, checks: pickChecks });
  await picture?.('schedule-6m-picked');

  // Design layers on the Schedule side (0123, SS5): the view bar without Draw string; Measure across the survey, 80 m in
  // plan; a section through the pit from the stage; the Layers tab, the project's tree shown only, Surveys ticked off
  // here and still on in Design, off again back here; the survey picked shows its Properties, shown only; Edit in Design
  // keeps it picked with its Properties there and the camera as it was; back here, the date where it was.
  if (viewport && inView) {
    const dated = timeNow();
    const origin = (await projectSummary()).origin ?? [0, 0, 0];
    const canvas = viewport.renderer.domElement;
    const screen = (p: Vec3) => viewport.projectToClient(new THREE.Vector3(p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]));
    const pointer = (kind: string, x: number, y: number) =>
      canvas.dispatchEvent(new PointerEvent(kind, { clientX: x, clientY: y, button: 0, buttons: kind === 'pointerup' || kind === 'pointermove' ? 0 : 1, pointerId: 1, pointerType: 'mouse', isPrimary: true, bubbles: true, cancelable: true }));
    const settle = async () => {
      await wait(400);
      await viewport.nextFrame();
    };
    const click = async (at: Vec3) => {
      const [x, y] = screen(at);
      pointer('pointerdown', x, y);
      pointer('pointerup', x, y);
      await settle();
    };
    const footer = () => document.querySelector('footer')?.textContent ?? '';
    const stageBar = () => q('[data-slot="schedule-stage"] [data-slot="view-bar"]');
    const onBar = (label: string) => stageBar()?.querySelector<HTMLButtonElement>(`[aria-label="${label}"]`) ?? null;
    const sectionButton = () => [...(stageBar()?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find((b) => b.textContent?.trim() === 'Section') ?? null;
    expect('the view bar on the stage, without Draw string', !!stageBar() && !onBar('Draw string') && !!onBar('Measure distance') && !!sectionButton());

    viewport.setPlanView(true);
    viewport.fitView();
    await settle();
    onBar('Measure distance')?.click();
    await settle();
    await click([610, 50, 12]);
    await click([690, 50, 12]);
    const plan = Number(footer().match(/plan (\d+\.\d\d) m/)?.[1] ?? Number.NaN);
    expect('Measure across the survey from the stage: 80 m in plan', Math.abs(plan - 80) < 0.5, { plan, said: footer().slice(0, 90) });
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    onBar('Measure distance')?.click();
    await settle();

    sectionButton()?.click();
    await settle();
    await click([-20, 25, 0]);
    await click([620, 25, 0]);
    const opened = await until(() => (inView.section()?.open ? true : null), 5000);
    expect('a section through the pit from the stage', !!opened);
    await picture?.('schedule-6n-section');
    sectionButton()?.click();
    await until(() => (!inView.section()?.open ? true : null), 5000);
    viewport.setPlanView(false);
    viewport.fitView();
    await settle();

    const leftTab = (words: string) => button(words, '[data-slot="schedule-left"]');
    const here = '[data-slot="schedule-left"] [data-slot="layers"]';
    const onDesign = '[data-slot="layers"][data-show-only="no"]';
    const row = (within: string, name: string) => q(`${within} [data-slot="tree-row"][data-layer="${name}"]`);
    const ticked = (within: string, name: string) => row(within, name)?.querySelector('button[role="checkbox"]')?.getAttribute('data-state') === 'checked';
    const tick = (within: string, name: string) => row(within, name)?.querySelector<HTMLButtonElement>('button[role="checkbox"]')?.click();
    leftTab('Layers')?.click();
    const surveys = await until(() => row(here, 'Surveys'));
    const showOnly = q(here)?.dataset.showOnly === 'yes';
    tick(here, 'Surveys');
    const offHere = await until(() => (!ticked(here, 'Surveys') ? true : null), 5000);
    expect("the Layers tab: the project's tree, shown only; Surveys ticked off on this side", !!surveys && showOnly && !!offHere, { showOnly });
    await picture?.('schedule-6o-layers');
    showPanel(api, 'layers');
    const onThere = await until(() => (sideNow() === 'design' && row(onDesign, 'Surveys') && ticked(onDesign, 'Surveys') ? true : null), 5000);
    expect('on Design, Surveys still on: each side its own list', !!onThere, { side: sideNow() });
    showPanel(api, 'schedule');
    const offAgain = await until(() => (sideNow() === 'schedule' && row(here, 'Surveys') && !ticked(here, 'Surveys') ? true : null), 5000);
    expect('back on Schedule, Surveys off again', !!offAgain);
    tick(here, 'Surveys');
    await until(() => (ticked(here, 'Surveys') ? true : null), 5000);
    leftTab('Scenarios')?.click();

    const survey = (await projectSummary()).objects.find((o) => o.name === 'Survey Dec 2026')?.id ?? '';
    inView.pick([survey]);
    const props = await until(() => q('[data-slot="schedule-reports"] [data-slot="properties"][data-show-only="yes"]'));
    const named = props?.querySelector<HTMLElement>('[data-slot="properties-head"]')?.dataset.name;
    const shownOnly = !!props && !props.querySelector('input[aria-label="Name"]') && !props.querySelector('button[title^="Delete"]');
    expect('the survey picked: its Properties on the right, shown only', named === 'Survey Dec 2026' && shownOnly, { named, shownOnly });
    await picture?.('schedule-6p-properties');
    const camera = viewport.camera.position.clone();
    props?.querySelector<HTMLButtonElement>('[data-slot="edit-in-design"]')?.click();
    const editable = () => [...document.querySelectorAll<HTMLElement>('[data-slot="properties-head"][data-name="Survey Dec 2026"]')].some((h) => !h.closest('[data-show-only="yes"]') && !!h.querySelector('input'));
    const inDesign = await until(() => (sideNow() === 'design' && editable() ? true : null), 5000);
    const still = inView.selection().includes(survey);
    const moved = viewport.camera.position.distanceTo(camera);
    expect('Edit in Design: Design in front, the survey still picked, its Properties there, the camera as it was', !!inDesign && still && moved < 1e-6, { side: sideNow(), still, moved });
    showPanel(api, 'schedule');
    const sameDate = await until(() => (sideNow() === 'schedule' && Math.abs(timeNow() - dated) < 1e-6 ? true : null), 10_000);
    expect('back on Schedule, the date where it was', !!sameDate, { was: Math.round(dated), now: Math.round(timeNow()) });
    inView.pick([]);
  }

  // The row on every part cuts nothing off, on a wide window and a laptop's: what doesn't fit is in More (0144).
  const ribbonBox = () => q<HTMLElement>('[data-slot="ribbon"]');
  const ribbonFits: Record<string, string> = {};
  const scrolls: string[] = [];
  let newLineOut = false;
  const offIt = { sizes: [] as string[], dates: [] as string[] };
  for (const wide of [0, 1280]) {
    const box = ribbonBox();
    if (box) box.style.width = wide ? `${wide}px` : '';
    for (const id of [...document.querySelectorAll<HTMLElement>('[data-slot="scenario-tab"]')].map((t) => t.dataset.part ?? '')) {
      tabOf(id)?.click();
      await new Promise((r) => setTimeout(r, 400));
      const rowNow = q<HTMLElement>('[data-slot="schedule-ribbon"] [data-slot="folding-row"]');
      if (!rowNow) continue;
      const at = `${id} at ${wide || innerWidth}`;
      const groups = [...rowNow.querySelectorAll<HTMLElement>('[data-group]')];
      const edge = rowNow.getBoundingClientRect().right + 1;
      ribbonFits[at] = `${groups.filter((g) => g.dataset.over === undefined).length} of ${groups.length} on the row`;
      if (groups.some((g) => g.dataset.over === undefined && g.getBoundingClientRect().right > edge)) scrolls.push(at);
      const bar = q<HTMLElement>('.frame-groups');
      if (bar && bar.scrollWidth > bar.clientWidth + 1) scrolls.push(`${at}, the groups`);
      if (!wide && id === 'equipment') newLineOut = !!rowNow.querySelector('[data-group]:not([data-over]) [data-slot="schedule-new-line"]');
      if (!wide) {
        const off = offLook();
        offIt.sizes.push(...off.sizes.map((w) => `${id}: ${w}`));
        offIt.dates.push(...off.dates.map((w) => `${id}: ${w}`));
        await picture?.(`schedule-6q-ribbon-${id}`);
      }
    }
    if (box) box.style.width = '';
  }
  expect('New line on the row at 1,600 px, not in More', innerWidth < 1590 || newLineOut, { innerWidth, equipment: ribbonFits[`equipment at ${innerWidth}`] });
  expect('no page has a tool or a group cut off, at this window or 1,280 px', scrolls.length === 0 && Object.keys(ribbonFits).length === 28, { scrolls, ribbonFits });

  expect('every page is in the four text sizes', offIt.sizes.length === 0, offIt.sizes);
  expect('every page writes a date as 31 May 2027', offIt.dates.length === 0, offIt.dates);

  // The output, from its tab again.
  showCard('Output');
  (await until(() => q<HTMLButtonElement>('[data-slot="schedule-result"][data-what="output"]')))?.click();
  const opened = await until(() => (itemNow().section === 'case' ? itemNow().id : null));
  expect('Output opens its table in a tab of its own on the Tables side', !!opened && sideNow() === 'tables', { side: sideNow() });
  await picture?.('schedule-7-output');
  // The Processes page's Open in a tab, and a table's Open on Scenario: the Tables side to the front for each.
  const openedFrom: Record<string, boolean> = {};
  for (const [part, press] of [['processes', () => q('[data-slot="processes-open"]')], ['settings', () => [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-part"][data-part="processes"] button')].find((b) => b.textContent?.trim() === 'Open')]] as const) {
    openSchedule(pickedSchedule());
    focusPart(pickedSchedule(), part);
    await until(() => sideNow() === 'schedule');
    (await until(press, 5000))?.click();
    openedFrom[part] = !!(await until(() => sideNow() === 'tables', 5000));
  }
  expect('Processes and Scenario open a table on the Tables side', openedFrom.processes && openedFrom.settings, openedFrom);

  // Saved and opened again: the schedule there, still ready.
  const saved = await saveProject(path);
  const summary = await openProject(path);
  await show(summary);
  const again = summary.objects.find((o) => o.kind === 'schedule' && o.name === 'Base');
  const view = again ? await scheduleSetup(again.id) : null;
  expect('saved and opened again, the schedule is there and ready, its results listed', !!saved && !!view && view.ready && view.results.length === 1, { ready: view?.ready, results: view?.results.length });
  if (again) {
    openSchedule(again.id);
    await until(() => page());
    await picture?.('schedule-8-reopened');
  }
  return { ...results, failures };
}
