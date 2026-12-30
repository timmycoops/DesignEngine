// `--colours`: colouring solids driven as Tim would (decision 0140, CO2), on a made-up pit of ten strips by four blocks:
// a waste box of 100 × 50 × 10 m over a coal box of 100 × 50 × 4 m, the coal's ash 9 % in strip S1 and half a per cent more
// each strip, so every row of a legend is counted by hand. From the bar over the view: the solids by ash; coal and waste
// apart, the waste by the digger of a run; cut-offs typed and one dragged; a row lit, picked, hidden and all shown again; a
// colour changed; a look saved and shown; a layer its own way; the run made old and run again with nobody asking; then the
// Schedule side, the run let go for the colours and back. `--colours-on <project.zdp>` times it on a big project: counts
// and timings only. With `--pictures <folder>`, stills.
import * as THREE from 'three/webgpu';
import type { DockviewApi } from 'dockview-react';
import { benchConfig, type ColourChoice, colourChoices, nameColours, newProject, openProject, projectSummary, type ProjectSummary, runCommand, setColouring, setHiddenRows, setLegend, setObjectsVisible, solidColours, writePicture } from '../bridge';
import type { SectionView } from '../viewport/section';
import type { Viewport } from '../viewport/Viewport';
import { play } from '../viewport/schedulePlay';
import { pitInOwnColours, showOwnColours } from '../workspace/colourSide';
import { hexOf } from '../panels/colourSums';
import { setLook } from '../panels/tableLook';
import { dateInWords, goToHour } from '../workspace/scheduleDate';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { sideNow } from '../workspace/sideNow';
import { openItem } from '../workspace/tablesSide';
import { showPanel } from '../workspace/Workspace';
import { orbit } from './runChecks';
import { frames as countFrames, setValue } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

/** A test that asks the engine first, its last answer kept for `until`. */
const asked = <T>(ask: () => Promise<T>, test: (got: T) => boolean) => {
  let [good, asking] = [false, false];
  return () => {
    if (!good && !asking) {
      asking = true;
      void ask().then((x) => ([good, asking] = [test(x), false]));
    }
    return good;
  };
};
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const [STRIPS, BLOCKS] = [10, 4];
const COAL = STRIPS * BLOCKS;
const FACES = [[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]];
type Show = (summary: ProjectSummary) => Promise<void> | undefined;

const until = async (test: () => boolean, ms = 10_000) => {
  const t0 = performance.now();
  while (!test() && performance.now() - t0 < ms) await wait(10);
  return test();
};
const legend = (field: string) => q(`[data-slot="colour-legend"][data-field="${field}"]`);
const rowsOf = (field: string) => [...(legend(field)?.querySelectorAll<HTMLElement>('[data-slot="colour-row"]') ?? [])];
const row = (field: string, label: string) => rowsOf(field).find((r) => r.dataset.row === label);
const counts = (field: string) => rowsOf(field).map((r) => `${r.dataset.row}:${r.dataset.solids}`).join(' | ');
const card = () => q('[data-slot="colour-card"]');
const openCard = async () => {
  const bar = sideNow() === 'schedule' ? '[data-tool-panel="schedule-side"] ' : '';
  if (!card()) q<HTMLButtonElement>(`${bar}[data-slot="colour-button"]`)?.click();
  return until(() => all('[data-slot="colour-card"]').length === 1 && all('[data-slot="colour-choice"]').length > 1);
};
/** Finds something in the card's list and picks it with Enter. */
const find = async (words: string) => {
  await openCard();
  const box = q<HTMLInputElement>('[data-slot="colour-find"]');
  if (!box) return false;
  setValue(box, words, 'input');
  await wait(80);
  box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  await wait(80);
  setValue(box, '', 'input');
  return true;
};
const menuLine = (label: string) => all('[data-slot="right-click-line"]').find((l) => l.dataset.line === label);
/** Right-clicks something and picks Colour solids by this. */
const colourThis = async (el: Element | null | undefined) => {
  if (!el) return false;
  const at = el.getBoundingClientRect();
  el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2, clientX: at.left + Math.min(8, at.width / 2), clientY: at.top + at.height / 2 }));
  if (!(await until(() => !!menuLine('Colour solids by this'), 3000))) return false;
  menuLine('Colour solids by this')?.click();
  return until(() => !q('[data-slot="right-click-menu"]'), 3000);
};
/** A swatch's colour as the page has it. */
const paintOf = (el: HTMLElement | null | undefined) => {
  const m = el ? getComputedStyle(el).backgroundColor.match(/\d+/g) : null;
  return m ? hexOf([Number(m[0]), Number(m[1]), Number(m[2])]) : '';
};
const fillsOf = async (field: string, words: string[]) => (await nameColours([{ field, words }])).each[0].map(hexOf);
const line = (who: string) => all('[data-slot="colour-line"]').find((l) => l.dataset.who === who)?.querySelector<HTMLButtonElement>('button');

export async function checkColours(viewport: Viewport, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, selection: () => string[], pick: (ids: string[]) => void, section: () => SectionView | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`colours: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(500);
    await writePicture(name, await windowPicture(viewport));
  };
  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const cells: { object: string; attribute: string; value: string | number }[] = [];
  const name: Record<string, string> = {};
  for (let s = 1; s <= STRIPS; s++) {
    for (let b = 1; b <= BLOCKS; b++) {
      for (const [material, low, high] of [['waste', 4, 14], ['coal', 0, 4]] as const) {
        const [x, y] = [300_000 + 100 * (b - 1), 7_500_000 + 50 * (s - 1)];
        const vertices = Array.from({ length: 8 }, (_, k) => [x + (k & 1 ? 100 : 0), y + (k & 2 ? 50 : 0), k & 4 ? high : low]);
        const id = (await runCommand('solid.from_mesh', { name: `S${s} B${b} ${material}`, layer: `Pit\\${material === 'coal' ? 'Coal' : 'Waste'}`, vertices, triangles: FACES })).record.outputs[0].id;
        name[`S${s} B${b} ${material}`] = id;
        const has: Record<string, string | number> = { strip: `S${s}`, block: `B${b}`, material, ...(material === 'coal' ? { seam: s % 2 ? 'U' : 'L', ash: 8.5 + s / 2 } : {}) };
        cells.push(...Object.entries(has).map(([attribute, value]) => ({ object: id, attribute, value })));
      }
    }
  }
  await runCommand('object.set_attributes', { cells });
  const table = async (as: string, csv: string) => (await runCommand('table.import', { name: as, csv })).record.outputs[0].id;
  const lines = Array.from({ length: COAL }, (_, k) => `S${Math.floor(k / BLOCKS) + 1},B${(k % BLOCKS) + 1},50000,28000`);
  const dug = await table('Reserves', `Strip,Block,Waste\\volume (m3),Coal\\tonnes (t)\n${lines.join('\n')}\n`);
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Strip' }, { name: 'Block' }] });
  const rates = async (rate: number) => table(`Rates ${rate}`, `unit,process,rate\nEX1,Prestrip,${rate}\nLD1,Coal,500\n`);
  const parts = {
    processes: await table('Processes', 'process,field,order,digs\nPrestrip,Waste\\volume,1,yes\nCoal,Coal\\tonnes,2,yes\n'),
    rates: await rates(1000),
    equipment: await table('Equipment', 'unit,class,calendar\nEX1,Digger,Site\nLD1,Loader,Site\n'),
    calendars: await table('Calendars', 'calendar,from,hours\nSite,2027-01-01,24\n'),
  };
  const id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await runCommand('schedule.run', { schedule: id });
  showPanel(api, 'layers');
  // The view in front and as large as it goes, so the stills show the pit and not a dock.
  const view = api.getPanel('viewport');
  view?.api.setActive();
  view?.api.maximize();
  await show(await projectSummary());
  await wait(300);
  viewport.fitView();
  await wait(500);
  const drawn = viewport.renderer.domElement.getBoundingClientRect();
  expect('the view is in sight', drawn.width > 600 && drawn.height > 400, { width: drawn.width, height: drawn.height });

  // The solids by their ash, from the button over the view.
  expect('the card opens with the solids, the table and the scenario to colour by', (await openCard()) && ['ash', 'Digger', 'Date dug'].every((w) => all('[data-slot="colour-choice"]').some((c) => c.textContent?.startsWith(w))), all('[data-slot="colour-choice"]').map((c) => c.textContent));
  await picture('colours-0-card');
  await find('ash');
  expect('by ash: 40 coal solids, and the 40 of waste with no value', (await until(() => legend('ash')?.dataset.solids === String(COAL))) && row('ash', 'No value')?.dataset.solids === String(COAL), counts('ash'));

  // Coal one way and waste another.
  q<HTMLButtonElement>('[data-slot="colour-apart"]')?.click();
  await until(() => !!line('Waste'));
  line('Waste')?.click();
  await wait(50);
  await find('Digger');
  expect("coal by ash and waste by the run's digger", (await until(() => legend('Digger')?.dataset.solids === String(COAL) && !row('ash', 'No value'))) && row('Digger', 'EX1')?.dataset.solids === String(COAL), { ash: counts('ash'), digger: counts('Digger') });
  await picture('colours-1-apart');
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  expect('Esc closes the card', await until(() => !card()));

  // Cut-offs typed: 9 and 9.5 under 10; 10 to 11.5; 12 to 13.5. Then 12 dragged to 13.
  legend('ash')?.querySelector<HTMLButtonElement>('[data-slot="colour-legend-set"]')?.click();
  await until(() => !!q('[data-slot="colour-cuts"]'));
  const cuts = q<HTMLInputElement>('[data-slot="colour-cuts"]');
  if (cuts) {
    setValue(cuts, '10, 12', 'input');
    await wait(50);
    cuts.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  }
  expect('cut-offs typed: 8 under 10, 16 to 12, 16 over', await until(() => counts('ash').startsWith('Under 10:8 | 10 to 12:16 | 12 and over:16')), counts('ash'));
  await picture('colours-2-cut-offs');
  const chart = q<SVGSVGElement>('[data-slot="colour-chart"]');
  const box = chart?.getBoundingClientRect();
  if (chart && box) {
    const at = (v: number) => box.left + ((v - 9) / 4.5) * box.width;
    const point = (type: string, v: number) => chart.dispatchEvent(new PointerEvent(type, { clientX: at(v), clientY: box.top + 10, pointerId: 1, bubbles: true, cancelable: true }));
    point('pointerdown', 12);
    for (const v of [12.3, 12.7, 13]) (point('pointermove', v), await wait(30));
    point('pointerup', 13);
  }
  expect('one dragged from 12 to 13: 8, 24 and 8', await until(() => counts('ash').startsWith('Under 10:8 | 10 to 13:24 | 13 and over:8')), counts('ash'));

  // A row's solids lit, picked, hidden and back.
  row('ash', 'Under 10')?.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
  await picture('colours-3-lit');
  row('ash', 'Under 10')?.querySelector<HTMLButtonElement>('button:not([data-slot])')?.click();
  const under = ['S1', 'S2'].flatMap((s) => [1, 2, 3, 4].map((b) => name[`${s} B${b} coal`])).sort();
  expect("a row's name picks its 8 solids and no others", await until(() => JSON.stringify([...selection()].sort()) === JSON.stringify(under)), selection().length);
  legend('ash')?.querySelector('[data-slot="colour-row"]')?.parentElement?.dispatchEvent(new MouseEvent('mouseout', { bubbles: true }));
  row('ash', 'Under 10')?.querySelector<HTMLButtonElement>('[data-slot="colour-row-hide"]')?.click();
  await until(() => row('ash', 'Under 10')?.dataset.hidden === 'yes');
  const off = (await projectSummary()).objects.filter((o) => o.off_legend).map((o) => o.id).sort();
  expect('hidden, those 8 are off the view and their row still counts them', JSON.stringify(off) === JSON.stringify(under) && row('ash', 'Under 10')?.dataset.solids === '8', { off: off.length, row: counts('ash') });
  await picture('colours-4-hidden');
  q<HTMLButtonElement>('[data-slot="colour-show-all"]')?.click();
  expect('Show all brings them back', (await until(() => row('ash', 'Under 10')?.dataset.hidden === 'no')) && !(await projectSummary()).objects.some((o) => o.off_legend));

  // A colour of a planner's own, kept as the picker closes.
  const picker = row('ash', '13 and over')?.querySelector<HTMLInputElement>('input[type="color"]');
  if (picker) {
    picker.value = '#c81e1e';
    picker.dispatchEvent(new Event('change', { bubbles: true }));
  }
  expect("a row takes a planner's own colour, its cut-offs as they were", (await until(() => row('ash', '13 and over')?.dataset.colour === '#c81e1e')) && counts('ash').startsWith('Under 10:8 | 10 to 13:24'), row('ash', '13 and over')?.dataset);

  // A look saved, something else shown, and the look back.
  await openCard();
  q<HTMLButtonElement>('[data-slot="colour-save-look"]')?.click();
  await until(() => !!q('input[placeholder="Name it, Enter"]'));
  const naming = q<HTMLInputElement>('input[placeholder="Name it, Enter"]');
  if (naming) {
    setValue(naming, 'Ash and diggers', 'input');
    await wait(50);
    naming.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  }
  expect('a look saved is lit as the one on show', await until(() => q('[data-slot="colour-look"]')?.dataset.on === 'yes'));
  q<HTMLButtonElement>('[data-slot="colour-apart"]')?.click();
  await until(() => !!line('Solids'));
  await find('seam');
  expect('everything by seam: 20 of U and 20 of L', await until(() => counts('seam').startsWith('U:20 | L:20') || counts('seam').startsWith('L:20 | U:20')), counts('seam'));
  q<HTMLButtonElement>('[data-slot="colour-look"] button')?.click();
  expect('the look shown again: ash and diggers', await until(() => !!legend('ash') && !!legend('Digger') && !legend('seam')));

  // The Waste layer its own way, by the day it was dug.
  const add = q<HTMLSelectElement>('[data-slot="colour-add-layer"]');
  const waste = (await projectSummary()).layers.find((l) => l.name === 'Pit\\Waste')?.id ?? '';
  if (add) setValue(add, waste, 'change');
  expect('a layer takes a line of its own', await until(() => !!line('Waste layer') && all('[data-slot="colour-line"]').length === 3), all('[data-slot="colour-line"]').map((l) => l.dataset.who));
  await find('Date dug');
  expect('its solids by the day they were dug, in place of the digger', (await until(() => legend('Date dug')?.dataset.solids === String(COAL))) && !legend('Digger'), { date: counts('Date dug') });
  await picture('colours-5-a-layer');
  const dates = counts('Date dug');
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));

  // The rates changed: the legend says the run is old. Run again at half the rate, it recolours with nobody asking.
  await runCommand('schedule.set', { schedule: id, parts: { rates: await rates(500) } });
  await show(await projectSummary());
  expect("the run made old is said over the legends", await until(() => /run is old/.test(q('[data-slot="colour-said"]')?.textContent ?? '')), q('[data-slot="colour-said"]')?.textContent);
  await runCommand('schedule.run', { schedule: id });
  await show(await projectSummary());
  expect('run again, the dates follow and nothing is old', await until(() => !q('[data-slot="colour-said"]') && counts('Date dug') !== dates && legend('Date dug')?.dataset.solids === String(COAL)), { was: dates, now: counts('Date dug') });

  // The Schedule side: the run has the pit; the colours in its place when asked for, and back.
  pick([]);
  api.exitMaximizedGroup();
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'play');
  const side = () => q('[data-tool-panel="schedule-side"]');
  expect('on Play the run has the pit, with no legend over it', (await until(() => side()?.dataset.solids === String(2 * COAL), 20_000)) && !q('[data-slot="stage-legends"]'), side()?.dataset.solids);
  await picture('colours-6-play');
  expect('Colour by is on the bar there too', await openCard());
  const yours = [...(card()?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find((b) => b.textContent === 'your colours');
  expect('its card says the run has the pit and offers your colours', yours?.getAttribute('aria-pressed') === 'false');
  yours?.click();
  expect('your colours take the pit, their legends with them', (await until(() => side()?.dataset.solids === '0' && !!q('[data-slot="stage-legends"] [data-slot="colour-legend"][data-field="ash"]'))) && pitInOwnColours());
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  await picture('colours-7-on-the-pit');
  q<HTMLButtonElement>('[data-slot="stage-play-again"]')?.click();
  expect('and the run back', await until(() => side()?.dataset.solids === String(2 * COAL) && !q('[data-slot="stage-legends"]'), 20_000));

  // The strip ratio left where Play is. EX1 now takes 100 h a block, and LD1 56 h behind it: at 252 h the first is dug out, the second has
  // 2,000 t and no waste, the third 24,000 BCM over 28,000 t, and 37 are whole.
  await show(await setColouring([]));
  goToHour(252);
  expect('Play is at noon on the eleventh day', await until(() => dateInWords() === '2027-01-11 12:00'), dateInWords());
  await find('strip ratio left');
  const LEFT = 'Strip ratio left';
  const dateBox = () => q<HTMLInputElement>('[data-slot="colour-date"]');
  expect("the strip ratio left starts at Play's date", (await until(() => !!legend(LEFT) && pitInOwnColours())) && dateBox()?.value === '2027-01-11 12:00', dateBox()?.value);
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  await show(await setLegend({ field: LEFT, cuts: [0.2, 1] }));
  expect('one block dug out, one with no waste, one part stripped and 37 whole, two solids each', await until(() => counts(LEFT).startsWith('Under 0.2:2 | 0.2 to 1:2 | 1 and over:74 | No value:2')), counts(LEFT));
  await picture('colours-13-ratio-left');
  const typeDate = async (date: string) => {
    const box = dateBox();
    if (!box) return;
    setValue(box, date, 'input');
    await wait(50);
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  };
  await typeDate('31/01/2027');
  expect("a date that isn't one is said, and nothing changes", (await until(() => !!legend(LEFT)?.textContent?.includes("isn't a date"))) && counts(LEFT).startsWith('Under 0.2:2 |'), legend(LEFT)?.textContent?.slice(0, 200));
  await typeDate('2027-01-02');
  expect('another typed: 48 h in, only the first block is part stripped', await until(() => counts(LEFT).startsWith('Under 0.2:0 | 0.2 to 1:2 | 1 and over:78')), counts(LEFT));
  // Back to the run, Play moved on, and the colours on the pit again.
  q<HTMLButtonElement>('[data-slot="stage-play-again"]')?.click();
  await until(() => side()?.dataset.solids === String(2 * COAL) && !pitInOwnColours(), 20_000);
  goToHour(480);
  expect('Play moves on to the end of the twentieth day', await until(() => dateInWords() === '2027-01-20'), dateInWords());
  showOwnColours(true);
  await until(() => !!dateBox());
  expect('the colours stay at their date', dateBox()?.value === '2027-01-02' && counts(LEFT).startsWith('Under 0.2:0 | 0.2 to 1:2 | 1 and over:78'), { date: dateBox()?.value, rows: counts(LEFT) });
  q<HTMLButtonElement>('[data-slot="colour-date-play"]')?.click();
  expect("till they're asked for Play's", await until(() => dateBox()?.value === '2027-01-20'), dateBox()?.value);
  q<HTMLButtonElement>('[data-slot="stage-play-again"]')?.click();
  await until(() => side()?.dataset.solids === String(2 * COAL) && !pitInOwnColours(), 20_000);

  await show(await setColouring([]));
  // The same colours everywhere (CO3): the units under the run, the Gantt's key and a table's cells, each its legend's, and
  // Colour solids by this from each.
  const units = ['EX1', 'LD1'];
  const swatch = (u: string) => paintOf(q(`[data-slot="timeline-unit"][data-unit="${u}"] span`));
  const diggers = await fillsOf('Digger', units);
  expect("the units under the run are their legend's colours", await until(() => units.every((u, k) => swatch(u) === diggers[k])), { swatches: units.map(swatch), diggers });
  expect('a unit right-clicked colours the solids by digger', (await colourThis(q('[data-slot="timeline-unit"]'))) && (await until(() => !!legend('Digger') && pitInOwnColours())));
  expect('each digger the same colour on the legend', await until(() => units.every((u, k) => !row('Digger', u) || row('Digger', u)?.dataset.colour === diggers[k]) && !!row('Digger', 'EX1')), rowsOf('Digger').map((r) => `${r.dataset.row} ${r.dataset.colour}`));
  await picture('colours-8-digger');
  q<HTMLButtonElement>('[data-slot="stage-play-again"]')?.click();
  await until(() => side()?.dataset.solids === String(2 * COAL) && !pitInOwnColours(), 20_000);
  expect('with the run back on the pit, the same right-click brings the colours back and takes none off', (await colourThis(q('[data-slot="timeline-unit"]'))) && (await until(() => !!legend('Digger') && pitInOwnColours())));
  focusPart(id, 'results');
  const strips = Array.from({ length: STRIPS }, (_, k) => `S${k + 1}`);
  const stripFills = await fillsOf('Strip', strips);
  const key = () => all('[data-slot="schedule-gantt-key"] [data-word]').map((w) => `${w.dataset.word} ${w.dataset.colour}`).sort().join();
  const keyed = strips.map((s, k) => `${s} ${stripFills[k]}`).sort().join();
  expect("the Gantt's key is the strips' legend, ten strips in ten colours", await until(() => key() === keyed && new Set(stripFills).size === STRIPS, 20_000), { key: key(), keyed });
  await picture('colours-9-gantt');
  expect('its key right-clicked colours the solids by strip', await colourThis(q('[data-slot="schedule-gantt-key"]')));
  const onSolids = (c: Awaited<ReturnType<typeof solidColours>>) => (c.legends.find((l) => l.field === 'Strip')?.rows ?? []).flatMap((r) => (typeof r.key === 'object' && 'word' in r.key && r.colour ? [`${r.key.word} ${hexOf(r.colour)}`] : [])).sort().join();
  expect('and the solids take the colours the key had', await until(asked(() => solidColours(), (c) => onSolids(c) === keyed)), { solids: onSolids(await solidColours()), keyed });

  // A table: no dots till the solids are coloured by it, then its own column's, and a number's by its heading.
  await show(await setColouring([]));
  showPanel(api, 'case');
  openItem('case', dug);
  setLook(dug, { show: 'grid' });
  const head = (name: string) => q(`th[data-col="${CSS.escape(name)}"]`);
  const dots = () => all('[data-slot="colour-dot"]').map((d) => d.dataset.colour ?? '');
  expect('the table as a grid, with no dots', (await until(() => !!head('Waste\\volume'), 20_000)) && dots().length === 0, { heads: all('th[data-col]').map((h) => h.dataset.col), dots: dots().length });
  expect('a heading right-clicked colours the solids by it', (await colourThis(head('Waste\\volume'))) && (await until(() => head('Waste\\volume')?.dataset.coloured === '')), all('[data-slot="right-click-line"]').map((l) => l.dataset.line));
  expect('totals over several blocks have no dot', dots().length === 0, dots());
  q<HTMLButtonElement>('tr[data-row="group"] button')?.click();
  await until(() => !!q('tr[data-row="leaf"]'));
  const paint = async () => (await solidColours()).legends.find((l) => l.field === 'volume')?.rows.flatMap((r) => (r.colour ? [hexOf(r.colour)] : [])) ?? [];
  const its = await paint();
  expect('its cells have dots in its legend\'s colours, and no other column has any', (await until(() => dots().length > 0)) && dots().every((d) => its.includes(d)) && !head('Coal\\tonnes')?.hasAttribute('data-coloured'), { dots: dots().slice(0, 4), its });
  expect('a dot for each of its four blocks', dots().length === BLOCKS, dots().length);
  await picture('colours-10-table');
  await show(await setColouring([{ by: { from: 'field', table: dug, column: 'Strip' } }]));
  const named = () => all('tr[data-row="group"]').map((r) => r.querySelector<HTMLElement>('[data-slot="colour-dot"]')?.dataset.colour);
  expect("coloured by strip, each strip's name has its colour in the Gantt", await until(() => JSON.stringify(named()) === JSON.stringify(stripFills)), { named: named(), stripFills });
  await picture('colours-11-strips');

  // A section across the strips, each solid cut in its strip's colour and the legend still beside it; then by coal's seams, and plain.
  showPanel(api, 'layers');
  const cut = section();
  if (cut) {
    view?.api.setActive();
    view?.api.maximize();
    await wait(300);
    await cut.show([300_050, 7_499_950], [300_050, 7_500_000 + 50 * STRIPS + 50], await projectSummary());
    const cutIn = () => (cut.lastCut?.groups ?? []).filter((g) => g.kind === 'solid').map((g) => (g.colour ? hexOf(g.colour) : null));
    const strips = async () => [...new Set((await solidColours()).legends.flatMap((l) => l.rows).flatMap((r) => (r.colour && r.solids > 0 ? [hexOf(r.colour)] : [])))].sort();
    const want = await strips();
    expect("a section cuts each strip in its legend's colour", await until(() => JSON.stringify([...new Set(cutIn())].sort()) === JSON.stringify(want)), { cut: cutIn(), want });
    // A strip is 50 m long and 14 m deep, its waste over its coal.
    expect('and fills them all', (cut.lastCut?.groups ?? []).every((g) => g.kind !== 'solid' || g.triangles > 0) && cut.unfilled === 0);
    expect('the legend is beside it', !!q('[data-slot="colour-legend"]') && q('[data-slot="colour-legend"]')!.getBoundingClientRect().height > 0);
    await picture('colours-12-section');
    await show(await setHiddenRows([{ field: 'Strip', row: { word: 'S1' } }]));
    expect('a row hidden isn’t cut', await until(() => new Set(cutIn()).size === want.length - 1), cutIn());
    await show(await setHiddenRows([]));
    await show(await setColouring([]));
    expect('with nothing coloured it cuts them in their layers’ colours', await until(() => cutIn().length > 0 && cutIn().every((c) => c === null)), cutIn());
    cut.close();
    view?.api.exitMaximized();
  }

  // Everything put away.
  showPanel(api, 'layers');
  await show(await setColouring([]));
  expect('with nothing coloured there is no legend', await until(() => !q('[data-slot="colour-legend"]')));
  return { ...results, checks: failed.length === 0 ? 'all ok' : 'some failed', failed, checked: failed.length === 0 };
}

/** How long a big project takes to colour, from the ask to the frame it's drawn in, and the frame rate with it on. */
export async function timeColours(path: string, viewport: Viewport, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, pictures: boolean) {
  await show(await openProject(path));
  const opened = performance.now();
  const summary = await projectSummary();
  // With `--pictures` a folder named for it, only what's left undrawn as it plays: the longest part, most often wanted alone.
  if ((await benchConfig())?.pictures?.includes('buried')) return { buried: await buriedFaces(viewport, summary, show, log, dock) };
  const t = performance.now();
  const choices = await colourChoices();
  const out: Record<string, unknown> = { solids: summary.objects.filter((o) => o.kind === 'solid').length, choices: choices.groups.reduce((n, g) => n + g.choices.length, 0), choices_ms: Math.round(performance.now() - t) };
  // Frames counted as they start, over two seconds. Waiting on each to finish before looking for the next misses every
  // other one once the card takes longer than a refresh, and read half the true rate.
  const frames = async () => Math.round((await countFrames(viewport, 2)).mean_fps * 10) / 10;
  // A big mine's drawing detail is still arriving when its frames start, so the rate before anything is coloured is only
  // read once it's all there: sampled until then, with what's drawn.
  const drawing = async (what: string) => {
    let [shown, held, waiting, view] = [0, 0, 0, 0];
    for (const g of viewport.content.children) {
      if (g.visible && (g.userData.triangles as number) >= 100_000 && !g.userData.detail) waiting++;
      for (const c of g.children) {
        held++;
        if (g.visible && c.visible) shown++;
      }
      if (g.visible) view++;
    }
    const memory = (performance as unknown as { memory?: { usedJSHeapSize: number } }).memory;
    const at = { what, s: Math.round((performance.now() - opened) / 1000), view: [viewport.renderer.domElement.width, viewport.renderer.domElement.height], fps: await frames(), drawn_m: Math.round(viewport.drawnTriangleCount / 1e5) / 10, groups: view, pieces: shown, held, waiting, heap_mb: Math.round((memory?.usedJSHeapSize ?? 0) / 1e6) };
    log(`colours: ${JSON.stringify(at)}`);
    return at;
  };
  const samples = [await drawing('opened')];
  for (let k = 0; k < 40 && samples[samples.length - 1].waiting > 0; k++) {
    await wait(2000);
    samples.push(await drawing('loading'));
  }
  await wait(3000);
  samples.push(await drawing('loaded'));
  // Each side by itself: a project opens on the side it was left on, and on the Schedule side its run is on the pit, which
  // costs the card more than the plain mine. `card_ms` is the card's own time a draw, not held to the screen's refresh.
  const opensOn = sideNow();
  for (const side of ['schedule', 'design'] as const) {
    q<HTMLButtonElement>(`[data-slot="side-switch"] [data-side="${side}"]`)?.click();
    await until(() => sideNow() === side, 10_000);
    dock()?.getPanel('viewport')?.api.maximize();
    await wait(9000);
    const at = await drawing(`the ${side} side`);
    const playing = viewport.content.children.filter((g) => g.visible && g.userData.playing).length;
    samples.push({ ...at, playing, card_ms: [await cardTime(viewport), await cardTime(viewport), await cardTime(viewport)] } as typeof at);
    // Part way through the run, dug, working and not started all on show; a still of each, the view the same each run.
    for (const part of side === 'schedule' && playing > 0 ? [0.25, 0.5, 0.75] : [1]) {
      viewport.fitView();
      if (side === 'schedule') goToHour((play.end.value as number) * part);
      await wait(1500);
      const there = await drawing(side === 'schedule' ? `the run ${part * 100} % through` : 'the design side, whole');
      samples.push({ ...there, card_ms: [await cardTime(viewport), await cardTime(viewport)] } as typeof there);
      viewport.draw();
      if (pictures) await writePicture(`rate-${side}-${part * 100}`, document.querySelector<HTMLCanvasElement>('canvas.viewport-canvas')!.toDataURL('image/png'));
    }
  }
  if (opensOn !== sideNow()) q<HTMLButtonElement>(`[data-slot="side-switch"] [data-side="${opensOn}"]`)?.click();
  out.samples = samples;
  out.fps_plain = samples[samples.length - 1].fps;
  const one = async (what: string, c: ColourChoice | undefined) => {
    if (!c) return;
    const ms: number[] = [];
    const sets: number[] = [];
    for (let k = 0; k < 3; k++) {
      await show(await setColouring([]));
      await until(() => !q('[data-slot="colour-legend"]'));
      const from = performance.now();
      const next = await setColouring([{ by: c.by }]);
      const set = performance.now() - from;
      sets.push(Math.round(set));
      void show(next);
      await until(() => !!q('[data-slot="colour-legend"]'), 30_000);
      await viewport.nextFrame();
      ms.push(Math.round(performance.now() - from));
      log(`colours: ${what}: set in ${Math.round(set)} ms, on show in ${ms[k]} ms`);
    }
    const from = performance.now();
    const got = await solidColours();
    out[what] = { on_show_ms: ms, set_ms: sets, read_ms: Math.round(performance.now() - from), engine_ms: got.ms, rows: got.legends.reduce((n, l) => n + l.rows.length, 0), fps: await frames() };
  };
  for (const g of choices.groups) {
    const by = (from: string) => g.choices.find((c) => c.by.from === from);
    await one(`${g.title.slice(0, 12)} solid`, by('solid'));
    await one(`${g.title.slice(0, 12)} field`, by('field'));
    await one(`${g.title.slice(0, 12)} run`, by('run'));
    await one(`${g.title.slice(0, 12)} ratio left`, g.choices.find((c) => c.by.from === 'run' && c.by.what === 'ratio_left'));
  }
  // Plain again at the end: what a frame rate read before anything was coloured is to be held against.
  await show(await setColouring([]));
  await wait(2000);
  samples.push(await drawing('plain again'));
  out.fps_plain_after = samples[samples.length - 1].fps;
  out.buried = await buriedFaces(viewport, summary, show, log, dock);
  out.same_picture = await outsidesOnly(viewport, summary, show, log);
  return out;
}

/** Milliseconds the card takes a draw: ten in a row with the view's own frames held, none waiting for the screen. */
export async function cardTime(viewport: Viewport): Promise<number> {
  const { queue } = (viewport.renderer.backend as unknown as { device: { queue: { onSubmittedWorkDone(): Promise<void> } } }).device;
  viewport.holdFrames(20_000);
  for (let k = 0; k < 2; k++) viewport.draw();
  await queue.onSubmittedWorkDone();
  const from = performance.now();
  for (let k = 0; k < 10; k++) {
    viewport.draw();
    if (k % 3 === 2) await queue.onSubmittedWorkDone();
  }
  await queue.onSubmittedWorkDone();
  const ms = (performance.now() - from) / 10;
  viewport.holdFrames(0);
  return Math.round(ms * 10) / 10;
}

/**
 * Solids are drawn by their outsides alone (decision 0097): the same views drawn both ways, everything on show, part way
 * in, close in, and with every seventh solid hidden so the holes are looked into. Counts the pixels that differ.
 */
async function outsidesOnly(viewport: Viewport, summary: ProjectSummary, show: Show, log: (line: string) => void) {
  const canvas = document.querySelector<HTMLCanvasElement>('canvas.viewport-canvas')!;
  const materials = viewport.content.children.filter((g) => g.userData.flags).map((g) => (g.children[0] as THREE.Mesh).material as THREE.Material);
  const pixels = async (side: THREE.Side) => {
    for (const m of materials) {
      m.side = side;
      m.needsUpdate = true;
    }
    for (let k = 0; k < 6; k++) await viewport.nextFrame();
    viewport.draw();
    const image = new Image();
    image.src = canvas.toDataURL('image/png');
    await image.decode();
    const into = Object.assign(document.createElement('canvas'), { width: canvas.width, height: canvas.height }).getContext('2d')!;
    into.drawImage(image, 0, 0);
    return into.getImageData(0, 0, canvas.width, canvas.height).data;
  };
  const centre = viewport.bounds.getCenter(new THREE.Vector3());
  const radius = viewport.bounds.getSize(new THREE.Vector3()).length() / 2;
  const solids = summary.objects.filter((o) => o.kind === 'solid').map((o) => o.id);
  const views: Record<string, { pixels: number; differ: number }> = {};
  for (const [name, distance, hide] of [['everything', 0, false], ['part way in', radius / 4, false], ['close in', 300, false], ['holes, part way in', radius / 4, true], ['holes, close in', 300, true]] as const) {
    if (hide && !name.endsWith('close in')) await show(await setObjectsVisible(solids.filter((_, k) => k % 7 === 0), false));
    if (distance === 0) viewport.fitView();
    else viewport.focusOn([centre.x, centre.y, centre.z], distance);
    await wait(1200);
    const [outsides, both] = [await pixels(THREE.FrontSide), await pixels(THREE.DoubleSide)];
    let differ = 0;
    for (let k = 0; k < both.length; k += 4) if (Math.hypot(outsides[k] - both[k], outsides[k + 1] - both[k + 1], outsides[k + 2] - both[k + 2]) > 24) differ++;
    views[name] = { pixels: both.length / 4, differ };
    log(`colours: ${name}: ${differ} of ${both.length / 4} pixels differ drawn by outsides alone`);
  }
  await pixels(THREE.FrontSide);
  return views;
}

/**
 * Faces against another solid are left out until one is hidden or dug, and a piece whose solids are all dug isn't drawn
 * (decision 0097): the same views drawn with and without them, whole, part way in and close in, at four times through the
 * run and with every seventh solid hidden. Counts the pixels that differ, by how much, and times an orbit at each.
 */
async function buriedFaces(viewport: Viewport, summary: ProjectSummary, show: Show, log: (line: string) => void, dock: () => DockviewApi | null) {
  const canvas = document.querySelector<HTMLCanvasElement>('canvas.viewport-canvas')!;
  const out: unknown[] = [];
  const big = () => viewport.content.children.filter((g) => g.visible && (g.userData.triangles as number) >= 100_000);
  await until(() => big().length > 0 && big().every((g) => g.userData.detail), 240_000);
  const pixels = async (leaveOut: boolean) => {
    viewport.leaveOutBuried = leaveOut;
    for (let k = 0; k < 4; k++) await viewport.nextFrame();
    viewport.draw();
    const image = new Image();
    image.src = canvas.toDataURL('image/png');
    await image.decode();
    const into = Object.assign(document.createElement('canvas'), { width: canvas.width, height: canvas.height }).getContext('2d')!;
    into.drawImage(image, 0, 0);
    return { data: into.getImageData(0, 0, canvas.width, canvas.height).data, src: image.src, drawn: viewport.drawnTriangleCount };
  };
  const centre = viewport.bounds.getCenter(new THREE.Vector3());
  const radius = viewport.bounds.getSize(new THREE.Vector3()).length() / 2;
  const compare = async (what: string) => {
    for (const [name, distance] of [['whole', 0], ['part way in', radius / 4], ['close in', 300]] as const) {
      if (distance === 0) viewport.fitView();
      else viewport.focusOn([centre.x, centre.y, centre.z], distance);
      await wait(700);
      const [whole, less] = [await pixels(false), await pixels(true)];
      let [some, much] = [0, 0];
      for (let k = 0; k < whole.data.length; k += 4) {
        const d = Math.hypot(whole.data[k] - less.data[k], whole.data[k + 1] - less.data[k + 1], whole.data[k + 2] - less.data[k + 2]);
        if (d > 24) some++;
        if (d > 60) much++;
      }
      const file = `${what}-${name}`.replace(/[ %]+/g, '_');
      await writePicture(`${file}-all`, whole.src);
      await writePicture(`${file}-less`, less.src);
      const card = await cardTime(viewport);
      const f = await orbit(viewport, 3, distance === 0 ? viewport.rig.position.distanceTo(viewport.controls.target) : distance);
      const at = { what, name, of: whole.data.length / 4, over_24: some, over_60: much, drawn_m: [whole.drawn, less.drawn].map((n) => Math.round(n / 1e5) / 10), card_ms: card, orbit_fps: Math.round(f.mean_fps * 10) / 10, worst_ms: Math.round(f.max_ms) };
      out.push(at);
      log(`buried: ${JSON.stringify(at)}`);
    }
  };
  q<HTMLButtonElement>('[data-slot="side-switch"] [data-side="schedule"]')?.click();
  await until(() => sideNow() === 'schedule', 10_000);
  dock()?.getPanel('viewport')?.api.maximize();
  await wait(9000);
  for (const part of [0.05, 0.25, 0.5, 0.75]) {
    goToHour((play.end.value as number) * part);
    await wait(1200);
    await compare(`run ${part * 100} %`);
  }
  q<HTMLButtonElement>('[data-slot="side-switch"] [data-side="design"]')?.click();
  await until(() => sideNow() === 'design', 10_000);
  dock()?.getPanel('viewport')?.api.maximize();
  await wait(4000);
  const solids = summary.objects.filter((o) => o.kind === 'solid').map((o) => o.id);
  const hidden = solids.filter((_, k) => k % 7 === 0);
  await show(await setObjectsVisible(hidden, false));
  await compare('every seventh hidden');
  await show(await setObjectsVisible(hidden, true));
  return out;
}
