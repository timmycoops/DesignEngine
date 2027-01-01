// `--blend`: the Blend page driven as Tim would (decision 0135, CB2), on a made-up pit of four seams made by its own
// commands: 48 blocks dug by one loader over some 17 months. First with nothing to blend with: products read from a CSV,
// the feed typed, the washability read from a CSV, and the blend made by itself. Then the result against the engine's
// own; a limit eased and undone, one undo with its blend, and the undo not fought; a highest cut; a period picked by the
// chart and the table; a seam picked; by the quarter; by hand and off; a plant added with its feed rate: its hours, piles,
// trains and mass balance, a shutdown, its coal from pit to trains with every ribbon against the engine's own (CB5), prices
// typed and its products made by them, with what the plan is worth against the engine's own (product pricing, PC2), five prices
// of one tried with nothing written (PC3), piles
// given and washed apart (CB4); with no rate, its campaigns beside the ideal, a seam too small for the shortest campaign
// washed with another, two densities and two products a wash, and the plant taken off (CB3); the products sheet; a
// washability curve broken and put back; a run blended by itself; another scenario's products copied, and the two set side
// by side (CB5), with prices of their own too (PC3). With `--pictures <folder>`, stills. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import * as echarts from 'echarts/core';
import { newProject, projectSummary, type ProjectSummary, redo, runCommand, runLog, scheduleBlend, scheduleSetup, scheduleTryPrices, undo, undoMark, writePicture } from '../bridge';
import { kt } from '../panels/format';
import { showBlendSheet } from '../workspace/blendSheet';
import { focusPart, openSchedule, pickSchedule } from '../workspace/scheduleSide';
import { sideNow } from '../workspace/sideNow';
import { showPanel } from '../workspace/Workspace';
import type { Viewport } from '../viewport/Viewport';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];

const COAL = 'Scheduled\\Coal\\tonnes';
const STONE = 'Scheduled\\Coal\\loss';
const ASH = 'Scheduled\\Coal\\rom_ash';
/** kt a block, and raw ash. */
const SEAMS: Record<string, [number, number]> = { Rider: [14, 33.7], Upper: [52, 22.9], Middle: [34, 27.6], Lower: [60, 24.5] };
/** Floats at, mass %, ash, sulphur, CSN: the sinks' ash is what makes the raw. */
const CURVES: Record<string, [number | null, number, number, number, number][]> = {
  Rider: [[1.35, 22, 7.5, 0.92, 6], [1.45, 24, 14, 1.05, 4], [1.6, 16, 25, 1.2, 1.5], [1.8, 10, 38, 1.4, 0.5], [null, 28, 0, 1.8, 0]],
  Upper: [[1.35, 48, 5.2, 0.48, 7.5], [1.45, 20, 11.5, 0.52, 5], [1.6, 10, 22, 0.58, 2], [1.8, 6, 36, 0.66, 0.5], [null, 16, 0, 0.8, 0]],
  Middle: [[1.35, 34, 6.4, 0.58, 6.5], [1.45, 24, 12.8, 0.62, 4], [1.6, 13, 23.5, 0.7, 1.5], [1.8, 8, 37, 0.8, 0.5], [null, 21, 0, 1, 0]],
  Lower: [[1.35, 38, 6.9, 0.74, 4.5], [1.45, 27, 12.2, 0.8, 3], [1.6, 13, 22.8, 0.9, 1], [1.8, 7, 36, 1, 0.5], [null, 15, 0, 1.3, 0]],
};
const PRODUCTS = 'product,rank,quality,at least,at most,efficiency\nHard coking,1,ash,,9.5,96\nHard coking,,sulphur,,0.6,\nHard coking,,csn,6,,\nSemi-soft,2,ash,,10.5,96\nSemi-soft,,csn,3,,\nThermal,3,ash,,24,98\nThermal,,sulphur,,1,\n';

const washability = () => {
  const lines = ['Seam,density,mass,ash,sulphur,csn'];
  for (const [seam, rows] of Object.entries(CURVES)) {
    const floats = rows.slice(0, -1).reduce((a, r) => a + r[1] * r[2], 0);
    rows.forEach(([density, mass, ash, s, csn], i) => lines.push(`${i ? '' : seam},${density ?? ''},${mass},${density === null ? ((SEAMS[seam][1] * 100 - floats) / mass).toFixed(1) : ash},${s},${csn}`));
  }
  return `${lines.join('\n')}\n`;
};
const reserves = () => {
  const lines = [`Strip,Block,Seam,${COAL} (t),${STONE} (t),${ASH} (%)`];
  for (let s = 1; s <= 8; s++)
    for (let b = 1; b <= 6; b++)
      Object.entries(SEAMS).forEach(([seam, [kt, raw]], k) => {
        if (seam === 'Rider' && (s + b) % 3 === 0) return;
        // Washed out.
        if (seam === 'Upper' && (s === 3 || s === 4) && b > 3) return;
        const t = Math.round(kt * 100 * (1 + (0.18 * (((s * 7 + b * 3 + k * 5) % 9) - 4)) / 4)) * 10;
        const d = Math.round((t * (seam === 'Rider' ? 0.09 : 0.045)) / 10) * 10;
        lines.push(`S${s},B${b},${seam},${t},${d},${((raw * (t - d) + 78 * d) / t + 0.1).toFixed(3)}`);
      });
  return `${lines.join('\n')}\n`;
};

/** A box or a list set as a person sets it, then left. */
const type = async (el: HTMLInputElement | null | undefined, words: string) => {
  if (!el) return false;
  el.focus();
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(el, words);
  el.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(50);
  if (document.activeElement === el) el.blur();
  else el.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
  return true;
};
const choose = (el: HTMLSelectElement | null | undefined, value: string) => {
  if (!el) return false;
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(el, value);
  el.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
};
const give = (slot: string, name: string, text: string) => {
  const box = q<HTMLInputElement>(`[data-slot="${slot}-file"]`);
  if (!box) return false;
  const files = new DataTransfer();
  files.items.add(new File([text], name, { type: 'text/csv' }));
  box.files = files.files;
  box.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
};

export async function checkBlend(viewport: Viewport, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`blend: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
  };
  const until = async (test: () => boolean, ms = 6_000) => {
    const t0 = performance.now();
    while (!test() && performance.now() - t0 < ms) await wait(10);
    return test();
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(500);
    await writePicture(name, await windowPicture(viewport));
  };
  const page = () => q('[data-slot="blend-page"]')?.dataset ?? ({} as DOMStringMap);
  const result = () => q('[data-slot="blend-result"]')?.dataset ?? ({} as DOMStringMap);
  const said = () => q('[data-slot="schedule-ribbon-said"]')?.textContent?.slice(0, 300) ?? '';
  const mark = () => q('[data-slot="scenario-tab"][data-part="blend"]')?.textContent?.trim();
  const settled = () => until(() => page().blended === 'yes' && page().busy === 'no' && page().changed === '' && !!q('[data-slot="blend-result"]'));
  let id = '';
  /** Blended to match by the engine's own word, then shown: the page's may be the last blend's for a moment after an edit. */
  const kept = async () => {
    for (let k = 0; k < 200 && (await scheduleBlend(id)).state.changed !== null; k++) await wait(30);
    await until(() => page().busy === 'no' && page().changed === '');
    await wait(150);
  };
  const choice = (slot: string, words: string) => all<HTMLButtonElement>(`[data-slot="${slot}"] button`).find((b) => b.textContent?.trim() === words);
  const product = (name: string) => q(`[data-slot="blend-product-name"][data-name="${name}"]`)?.closest<HTMLElement>('[data-slot="blend-product"]') ?? null;
  const tonnesOf = (name: string) => Number(product(name)?.querySelector<HTMLElement>('[data-slot="blend-product-name"]')?.dataset.tonnes);
  const spec = (name: string, quality: string) => product(name)?.querySelector<HTMLElement>(`[data-slot="blend-spec"][data-quality="${quality}"]`);
  /** An undo or a redo as Ctrl+Z does it: the project behind the page moved, the page told. */
  const back = async (work: () => Promise<ProjectSummary>) => {
    await show(await work());
    await wait(700);
  };

  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const dug = await table('Reserves', reserves());
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Strip' }, { name: 'Block' }, { name: 'Seam', positions: Object.keys(SEAMS), fixed: true }] });
  const parts = {
    processes: await table('Processes', `process,field,order,digs\nCoal dig,${COAL},1,yes\n`),
    rates: await table('Rates', 'unit,process,rate\nLD1,Coal dig,960\n'),
    equipment: await table('Equipment', 'unit,calendar\nLD1,Site\n'),
    calendars: await table('Site calendar', 'calendar,from,hours,availability,utilisation\nSite,2027-01-01,24,85,72\n'),
  };
  // A shutdown the plant alone takes: no unit's, so the pit digs through it.
  const downtime = await table('Site downtime', 'who,from,to,hours,reason\nPlant,2027-07-01,2027-07-10,,yearly shutdown\n');
  id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...parts, downtime })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await show(await projectSummary());

  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'settings');
  await until(() => all('[data-slot="scenario-tab"]').length === 15);
  const tabs = all('[data-slot="scenario-tab"]').map((t) => t.dataset.part).join();
  expect('Blend is the last page of Results', tabs.includes('play,output,costs,blend,cases'), tabs);
  q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="blend"]')?.click();
  await until(() => page().given === 'no');
  expect('nothing to blend with yet: a CSV or typing offered, Blend off', !!q('[data-slot="blend-first"]') && !!q<HTMLButtonElement>('[data-slot="blend-run"]')?.disabled);
  await picture('blend-0-first');

  give('blend-read-products', 'Site products.csv', PRODUCTS);
  await until(() => /Base/.test(said()) && !!q('[data-slot="blend-type"]'));
  await until(() => q('[data-slot="blend-type"]')?.textContent === 'Set up the feed');
  q<HTMLButtonElement>('[data-slot="blend-type"]')?.click();
  await until(() => page().sheet === 'feed' && page().given === 'yes');
  expect('with products read, the feed is what it asks for, and it opens', page().sheet === 'feed' && page().given === 'yes', { page: { ...page() }, said: said() });
  // Nothing after this means anything without a feed.
  if (page().given !== 'yes') return { ...results, failed };
  /** A sheet's Open … on Tables pressed: whether it brought the Tables side to the front; then back here. */
  const opensTable = async (sheet: Parameters<typeof showBlendSheet>[0]) => {
    showBlendSheet(sheet);
    await until(() => page().sheet === sheet);
    const link = () => all('[data-slot="blend-page"] button').find((b) => /^Open .+ on Tables$/.test(b.textContent?.trim() ?? ''));
    await until(() => !!link());
    link()?.click();
    const there = await until(() => sideNow() === 'tables', 5000);
    openSchedule(id);
    await until(() => sideNow() === 'schedule' && page().sheet === sheet);
    return !!there;
  };
  showBlendSheet('products');
  await until(() => page().sheet === 'products' && all('[data-slot="blend-product-row"]').length === 7);
  expect('products read from a CSV: three, seven specs', all('[data-slot="blend-product-row"]').length === 7 && q('[data-slot="blend-products-sheet"] table')?.dataset.products === '3', { rows: all('[data-slot="blend-product-row"]').length, said: said() });
  showBlendSheet('feed');
  await until(() => !!q('[data-slot="blend-feed"]'));
  const line = (name: string) => q(`[data-slot="blend-feed-line"][data-line="${name}"]`);
  expect('the feed starts with the process that digs coal', line('process')?.querySelector('select')?.value === 'Coal dig');
  choose(line('stone')?.querySelector('select'), STONE);
  await until(() => !!line('stone qualities'));
  give('blend-read-washability', 'Site washability.csv', washability());
  const qualities = await until(() => (line('stone qualities')?.querySelectorAll('input').length ?? 0) === 3);
  expect("the washability read, its qualities offered for the stone's and the reserves' own", qualities, said());
  for (const [k, value] of [['ash', '78'], ['sulphur', '0.1'], ['csn', '0']] as const) {
    // One after another, as they're tabbed through: none may be lost to the one after it.
    await type(line('stone qualities')?.querySelector<HTMLInputElement>(`input[aria-label="The stone's ${k}"]`), value);
  }
  await until(() => ['ash', 'sulphur', 'csn'].every((k) => !!line('stone qualities')?.querySelector<HTMLInputElement>(`input[aria-label="The stone's ${k}"]`)?.value));
  choose(line('raw')?.querySelector<HTMLSelectElement>('select[aria-label="The reserves\' field of ash"]'), ASH);
  await wait(400);
  await picture('blend-1-feed');
  const feed = (await scheduleSetup(id)).tables.find((t) => t.part === 'feed');
  const cell = (name: string) => feed?.rows[0]?.[feed.columns.findIndex((c) => c.name === name)];
  expect('the feed written as the engine reads it', cell('stone qualities') === 'ash: 78; sulphur: 0.1; csn: 0' && cell('raw') === `ash: ${ASH}` && cell('stone') === STONE, feed);

  // Run, and blended by itself as one undo with the run.
  showBlendSheet('result');
  await until(() => page().sheet === 'result');
  expect('not run: it says so', /has not been run/.test(q('[data-slot="blend-page"]')?.textContent ?? ''));
  await until(() => !q<HTMLButtonElement>('[data-slot="schedule-run"]')?.disabled);
  const before = await undoMark();
  let t0 = performance.now();
  q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
  await settled();
  results.run_and_blend_ms = Math.round(performance.now() - t0);
  await wait(300);
  expect('a run is blended by itself, the page still on Blend, one undo with it', page().blended === 'yes' && (await undoMark()) === before + 1 && mark() === 'Blend✓', { page: { ...page() }, mark: mark(), undo: (await undoMark()) - before, said: said() });

  let view = await scheduleBlend(id);
  results.periods = view.periods.length;
  const coal = view.periods.reduce((a, p) => a + p.coal.reduce((b, c) => b + c.tonnes, 0), 0);
  const inProducts = view.periods.reduce((a, p) => a + p.made.reduce((b, m) => b + m.tonnes, 0), 0);
  const shown = result();
  expect("the whole run shown is the engine's, and adds up", Math.abs(Number(shown.coal) - coal) < 0.1 && Math.abs(Number(shown.inProducts) - inProducts) < 0.1 && Math.abs(Number(shown.coal) - Number(shown.inProducts) - Number(shown.rejects) - Number(shown.notPlaced)) < 1, shown);
  expect('every check passes', all('[data-slot="blend-check"]').length >= 3 && all('[data-slot="blend-check"]').every((c) => c.dataset.ok === 'yes'), all('[data-slot="blend-check"]').map((c) => c.textContent));
  expect('the chart is drawn', !!q('[data-slot="blend-tonnes-chart"] canvas'));
  await picture('blend-2-result');

  // A limit eased on its card, the one that holds coking back: blended again by itself, one undo with it, and an undo leaves both as they were.
  const was = tonnesOf('Hard coking');
  const mark0 = await undoMark();
  t0 = performance.now();
  await type(spec('Hard coking', 'csn')?.querySelector('input'), '5.5');
  await until(() => tonnesOf('Hard coking') !== was);
  results.limit_ms = Math.round(performance.now() - t0);
  await settled();
  await wait(400);
  const eased = tonnesOf('Hard coking');
  expect('CSN eased to 5.5: more coking, one undo', eased > was + 500 && (await undoMark()) === mark0 + 1, { was, eased, undo: (await undoMark()) - mark0, said: said() });
  expect('its card says how much more', /up .* since opened/.test(product('Hard coking')?.querySelector('[data-slot="blend-product-share"]')?.textContent ?? ''));
  await picture('blend-3-eased');
  await back(undo);
  expect('undone in one, and not blended again behind it', Math.abs(tonnesOf('Hard coking') - was) < 0.1 && spec('Hard coking', 'csn')?.querySelector('input')?.value === '6' && (await undoMark()) === mark0 && page().changed === '', { now: tonnesOf('Hard coking'), was, page: { ...page() } });
  await back(redo);
  expect('redone in one', Math.abs(tonnesOf('Hard coking') - eased) < 0.1 && page().changed === '');
  await back(undo);

  // A highest cut.
  await type(product('Thermal')?.querySelector<HTMLInputElement>('[data-slot="blend-cut"] input'), '1.5');
  await until(() => /Read as 1.45/.test(product('Thermal')?.querySelector('[data-slot="blend-cut-said"]')?.textContent ?? ''));
  await settled();
  const cutSaid = product('Thermal')?.querySelector('[data-slot="blend-cut-said"]')?.textContent ?? '';
  expect('a highest cut of 1.5 is read as 1.45 and holds thermal back', /Read as 1\.45: the washability has no cut at 1\.5/.test(cutSaid) && product('Thermal')?.querySelector<HTMLElement>('[data-slot="blend-cut"]')?.dataset.holds === 'yes', cutSaid);
  await picture('blend-4-cut');
  await back(undo);

  // A period by a click on the chart, stepped on, then by the table; a quality's chart; a seam picked.
  const third = view.periods[2]?.label ?? '';
  const chart = q('[data-slot="blend-tonnes-chart"]');
  const zr = chart ? echarts.getInstanceByDom(chart)?.getZr() : null;
  if (chart && zr) {
    const [x, y] = [52 + ((chart.clientWidth - 62) / view.periods.length) * 2.5, 100];
    for (const type of ['mousemove', 'mousedown', 'mouseup', 'click']) zr.handler.dispatch(type as 'click', { zrX: x, zrY: y, offsetX: x, offsetY: y, type, which: 1, preventDefault() {}, stopPropagation() {} } as unknown as Parameters<typeof zr.handler.dispatch>[1]);
  }
  await until(() => result().at === third, 3000);
  expect('a click on the chart picks its month', result().at === third, { at: result().at, third });
  await picture('blend-5-month');
  q<HTMLButtonElement>('[data-slot="blend-after"]')?.click();
  await until(() => result().at === view.periods[3]?.label, 3000);
  expect('stepped on to the next', result().at === view.periods[3]?.label, result().at);
  const month = view.periods[3];
  const fed = month?.coal.reduce((a, c) => a + c.tonnes, 0) ?? 0;
  expect("a month's coal is the engine's", Math.abs(Number(result().coal) - fed) < 0.1);
  const last = all('[data-slot="blend-coal-row"]').at(-1);
  last?.click();
  await until(() => q('[data-slot="blend-source"] [data-source]')?.dataset.source === last?.dataset.source && Number(q('[data-slot="blend-fractions"]')?.dataset.rows) > 0, 5000);
  const picked = month?.coal.find((c) => c.source === last?.dataset.source);
  const parted = all('[data-slot="blend-fraction"]').reduce((a, f) => a + Number(f.dataset.tonnes), 0);
  expect("a seam's fractions add up to its coal", !!picked && Math.abs(parted - picked.tonnes) < 1, { parted, tonnes: picked?.tonnes });
  choice('blend-chart-or-table', 'Table')?.click();
  await until(() => !!q('[data-slot="blend-period-table"]'), 3000);
  expect('the table has a row a month', all('[data-slot="blend-period-row"]').length === view.periods.length);
  await picture('blend-6-table');
  all('[data-slot="blend-period-row"]')[0]?.click();
  await until(() => result().at === view.periods[0].label, 3000);
  expect('a row picks its month', result().at === view.periods[0].label);
  q<HTMLButtonElement>('[data-slot="blend-whole"]')?.click();
  choice('blend-chart-or-table', 'Chart')?.click();
  await until(() => !!choice('blend-chart-of', 'Ash'), 3000);
  choice('blend-chart-of', 'Ash')?.click();
  expect('ash by month is drawn', await until(() => !!q('[data-slot="blend-quality-chart"] canvas'), 3000));
  await picture('blend-7-ash');
  choice('blend-chart-of', 'Tonnes')?.click();

  // What's under the fold, the cards above it put away for the picture; then the page dark.
  if (pictures) {
    const away = all('[data-slot="blend-by-period"], [data-slot="blend-product"]');
    for (const el of away) el.style.display = 'none';
    await picture('blend-12-coal');
    for (const el of away) el.style.display = '';
    const root = document.documentElement;
    const was = root.classList.contains('dark');
    root.classList.toggle('dark', !was);
    choice('blend-chart-or-table', 'Table')?.click();
    await wait(100);
    choice('blend-chart-or-table', 'Chart')?.click();
    await picture('blend-13-other-look');
    root.classList.toggle('dark', was);
    choice('blend-chart-or-table', 'Table')?.click();
    await wait(100);
    choice('blend-chart-or-table', 'Chart')?.click();
  }

  // By the quarter, and back.
  const byMonth = tonnesOf('Hard coking');
  choice('blend-by', 'Quarter')?.click();
  await until(() => page().by === 'quarter');
  await settled();
  view = await scheduleBlend(id);
  expect('by the quarter: fewer periods, no less of the first product', view.periods.every((p) => /Q[1-4]$/.test(p.label)) && tonnesOf('Hard coking') >= byMonth - 1, { byMonth, byQuarter: tonnesOf('Hard coking') });
  await back(undo);
  expect('undone, by the month again', page().by === 'month' && page().changed === '');

  // By hand: a change leaves it out of date until Blend is pressed. Off: left out.
  choice('blend-mode', 'By hand')?.click();
  await until(() => q('[data-slot="blend-mode"]')?.dataset.on === 'by hand');
  await type(spec('Hard coking', 'ash')?.querySelector('input'), '9');
  await until(() => !!q('[data-slot="blend-old"]'));
  await wait(500);
  expect('by hand: out of date and said so, not blended', page().changed !== '' && mark() === 'Blendold', { changed: page().changed, mark: mark() });
  await picture('blend-8-old');
  q<HTMLButtonElement>('[data-slot="blend-again"]')?.click();
  await settled();
  expect('Blend brings it up to date', page().changed === '' && mark() === 'Blend✓');
  choice('blend-mode', 'Off')?.click();
  await until(() => !!q('[data-slot="blend-on"]'));
  expect('off: left out of the scenario', await until(() => mark() === 'Blendoff'), mark());
  q<HTMLButtonElement>('[data-slot="blend-on"]')?.click();
  await until(() => q('[data-slot="blend-mode"]')?.dataset.on === 'automatic');
  await settled();

  // A plant (CB3): added with a click, the plan beside the ideal, one undo with its blend.
  const mark2 = await undoMark();
  showBlendSheet('result');
  await until(() => !!q('[data-slot="blend-add-plant"]'));
  q<HTMLButtonElement>('[data-slot="blend-whole"]')?.click();
  await until(() => result().at === 'whole');
  // The page opens with what the coal makes (0149), as the result under it has it: in the thousands they're both said in.
  const opens = q('[data-slot="blend-opens"]')?.dataset.lead ?? '';
  const ktSaid = (w: string) => Number(opens.match(new RegExp(`([\\d,.]+) kt of ${w}`))?.[1].replace(/,/g, '') ?? NaN);
  expect('it opens with the coal and what it makes', Math.abs(ktSaid('coal') - Number(result().coal) / 1000) <= 0.5 && Math.abs(ktSaid('product') - Number(result().inProducts) / 1000) <= 0.5 && all('[data-slot="blend-figures"] > div').length === view.products.length, { opens, coal: result().coal, made: result().inProducts });
  expect('with no plant, one is offered under the ideal', !!q('[data-slot="blend-plant-offer"]') && !q('[data-slot="blend-plant-gantt"]'));
  t0 = performance.now();
  q<HTMLButtonElement>('[data-slot="blend-add-plant"]')?.click();
  await until(() => !!q('[data-slot="blend-plant-gantt"]'));
  await settled();
  results.plant_ms = Math.round(performance.now() - t0);
  await wait(400);
  view = await scheduleBlend(id);
  const planned = (v: typeof view) => v.periods.reduce((a, p) => a + p.made.reduce((b, m) => b + (m.plan?.tonnes ?? 0), 0), 0);
  const ran = (v: typeof view) => v.periods.reduce((a, p) => a + p.campaigns.length, 0);
  const gantt = () => q('[data-slot="blend-plant-gantt"]')?.dataset ?? ({} as DOMStringMap);
  results.campaigns = ran(view);
  expect('a plant added: planned with it, one undo', view.planned && (await undoMark()) === mark2 + 1, { planned: view.planned, undo: (await undoMark()) - mark2, said: said() });
  expect("the plan shown is the engine's, and every campaign is on the Gantt", Math.abs(Number(result().planned) - planned(view)) < 0.1 && Number(result().campaigns) === ran(view) && Number(gantt().campaigns) === ran(view) && ran(view) > 0, { ...result(), gantt: { ...gantt() }, planned: planned(view), ran: ran(view) });
  expect('the ideal and the plan both add up', ['adds up', 'plan adds up'].every((c) => q(`[data-slot="blend-check"][data-check="${c}"]`)?.dataset.ok === 'yes'));
  await picture('blend-14-plan');

  // Its hours, piles and trains (CB4): a new plant has a feed rate, and runs on until its piles are empty.
  /** A picture with the cards above what it's of put away. */
  const without = async (slots: string[], name: string) => {
    if (!pictures) return;
    const away = slots.flatMap((s) => all(`[data-slot="${s}"]`));
    for (const el of away) el.style.display = 'none';
    await picture(name);
    for (const el of away) el.style.display = '';
    await wait(100); // A chart put back takes its width again before it's clicked.
  };
  const runs = (v: typeof view) => v.periods.flatMap((p) => p.run ?? []);
  const romEnds = (v: typeof view) => runs(v).map((r) => r.piles.filter((p) => p.kind === 'ROM').reduce((a, p) => a + p.end, 0));
  const lead = () => q('[data-slot="blend-lead"]')?.textContent ?? '';
  const balanced = () => q('[data-slot="blend-balance"] table')?.dataset.ok;
  results.rated_periods = view.periods.length;
  expect('with a feed rate, its hours and what waits are said and drawn', view.rated && /short of hours in \d+ of \d+ months/.test(lead()) && !!q('[data-slot="blend-run-chart"] canvas'), { rated: view.rated, lead: lead() });
  expect("what it washed is the engine's, within its hours", Math.abs(Number(result().washed) - runs(view).reduce((a, r) => a + r.washed, 0)) < 0.1 && runs(view).every((r) => r.washed <= r.could_wash * (1 + 1e-6)), { ...result() });
  expect('it runs on past the pit until the piles are empty', (romEnds(view).at(-1) ?? 1) < 1 && /until the piles are empty/.test(lead()), { ends: romEnds(view).slice(-3), lead: lead() });
  expect('its solids add up over the run', balanced() === 'yes' && /Solids add up/.test(q('[data-slot="blend-balance-said"]')?.textContent ?? ''));
  const july = view.periods.find((p) => p.label === '2027-07');
  expect('the shutdown is on the Gantt', july?.run?.shut.length === 1 && Number(gantt().shut) === 1, { shut: july?.run?.shut, gantt: { ...gantt() } });
  await without(['blend-by-period', 'blend-run'], 'blend-25-gantt');
  await without(['blend-by-period', 'blend-run', 'blend-plant', 'blend-product'], 'blend-26-balance');

  // What it's worth (product pricing, PC2): by price with none typed it waits and says so; typed, by rank they only value
  // the plan; by price the plan beside the same by rank, a contract's least tonnes, then all of it undone.
  {
    const markP = await undoMark();
    const worth = () => q('[data-slot="blend-worth-figure"][data-figure="worth"]')?.textContent ?? '';
    const step = (key: string) => Number(q(`[data-slot="blend-worth-step"][data-step="${key}"]`)?.dataset.worth);
    const box = (label: string) => q<HTMLInputElement>(`input[aria-label="${label}"]`);
    const priced = () => q('[data-slot="blend-prices-sheet"]')?.dataset ?? ({} as DOMStringMap);
    const sells = (v: typeof view) => v.periods.reduce((a, p) => a + p.made.reduce((b, m) => b + (m.plan?.value ?? 0), 0) - (p.washing?.plan ?? 0), 0);
    expect('with no prices, no worth is said', !view.valued && !q('[data-slot="blend-worth-card"]'));
    choice('blend-made-by', 'Price')?.click();
    await until(() => q('[data-slot="blend-unpriced"]')?.dataset.products === 'Hard coking,Semi-soft,Thermal');
    expect('by price with none typed: it waits, the last blend still shown, nothing refused', /have no price yet\. It's blended by price once each has one; this is the last blend, by rank/.test(q('[data-slot="blend-unpriced"]')?.textContent ?? '') && !!q('[data-slot="blend-result"]') && !page().refused, { said: q('[data-slot="blend-unpriced"]')?.textContent, refused: page().refused });
    await picture('blend-50-unpriced');
    q<HTMLButtonElement>('[data-slot="blend-type-prices"]')?.click();
    await until(() => page().sheet === 'prices' && !!q('[data-slot="blend-no-prices"]'));
    choice('blend-made-by', 'Rank')?.click();
    await until(() => q('[data-slot="blend-made-by"]')?.dataset.on === 'rank');
    // One straight after another, before the page has the first: one table is made, and none is lost.
    for (const [name, value] of [['Hard coking', '$300'], ['Semi-soft', '200'], ['Thermal', '120']]) await type(box(`${name} price from the start`), value);
    expect('three prices typed, all kept', await until(() => priced().priced === '3'), { ...priced(), said: said() });
    q<HTMLButtonElement>('[data-slot="blend-add-date"]')?.click();
    await until(() => !!box('A date prices change from'));
    await type(box('A date prices change from'), 'Jan 2028');
    await until(() => !!box('Thermal price from Jan 2028'));
    expect('a blank date carries the price before it', box('Thermal price from Jan 2028')?.placeholder === '120', box('Thermal price from Jan 2028')?.placeholder);
    choose(q<HTMLSelectElement>('select[aria-label="The quality Thermal\'s price moves with"]'), 'ash');
    await until(() => !!box('Thermal base ash'));
    expect('a quality its price moves with is picked', !!box('Thermal base ash'), { said: said(), rows: (await scheduleSetup(id)).tables.find((t) => t.part === 'prices') });
    await type(box('Thermal base ash'), '18');
    await until(() => box('Thermal base ash')?.value === '18');
    await type(box('Thermal $ off for each 1 ash over'), '1.5');
    await until(() => q('[data-slot="blend-price-row"][data-product="Thermal"]')?.dataset.off === '1.5');
    await type(box('Thermal price from Jan 2028'), '240');
    await until(() => priced().dates === '2028-01-01' && box('Thermal price from Jan 2028')?.value === '240');
    await type(box('What washing a ROM tonne costs, $'), '8');
    await until(() => box('What washing a ROM tonne costs, $')?.value === '8');
    await kept();
    const table = (await scheduleSetup(id)).tables.find((t) => t.part === 'prices');
    const thermal = table?.rows.filter((r) => r[0] === 'Thermal').map((r) => ['from', 'price', 'quality', 'base', 'off per 1'].map((c) => r[table.columns.findIndex((x) => x.name === c)]).join('|'));
    expect('a later date says how it moves for itself', thermal?.join(' ; ') === '|120|ash|18|1.5 ; 2028-01-01|240|ash|18|1.5', { thermal, said: said() });
    view = await scheduleBlend(id);
    expect('by rank, prices only say what the plan is worth', view.valued && !view.by_price && view.beside === null && !!q('[data-slot="blend-prices-by-rank"]') && !page().refused, { valued: view.valued, refused: page().refused });
    await until(() => !!q('[data-slot="blend-prices-worth"]'));
    await picture('blend-51-prices');

    // Five prices of thermal tried (PC3): it starts from its price now to twice it, what comes back is the engine's own, and nothing is written.
    const tried = () => q('[data-slot="blend-try-body"]')?.dataset ?? ({} as DOMStringMap);
    const tryCells = (row: string) => q(`[data-slot="blend-try-row"][data-row="${row}"]`)?.dataset.cells?.split('|') ?? [];
    const markT = await undoMark();
    expect('trying a price starts from the one it has to twice it, and says what it stands in for', q<HTMLSelectElement>('[data-slot="blend-try-product"]')?.value === 'Thermal' && box('The lowest price to try')?.value === '120' && box('The highest price to try')?.value === '240' && /in place of \$120, then \$240 from Jan 2028/.test(q('[data-slot="blend-try-why"]')?.textContent ?? ''), { from: box('The lowest price to try')?.value, to: box('The highest price to try')?.value, said: q('[data-slot="blend-try-why"]')?.textContent });
    t0 = performance.now();
    q<HTMLButtonElement>('[data-slot="blend-try-go"]')?.click();
    await until(() => tried().tried !== '' && tried().busy === 'no', 30_000);
    results.try_five_ms = Math.round(performance.now() - t0);
    const five = await scheduleTryPrices(id, view.state.by, 'Thermal', [120, 150, 180, 210, 240]);
    const kt = (t: number) => (Math.abs(t) < 1000 ? `${Math.round(t)} t` : `${(t / 1000).toLocaleString('en-AU', { maximumFractionDigits: t < 10_000 ? 1 : 0 })} kt`);
    const keeps = five.tries.map((t) => (t.rank_kept ? t.by_rank : t.by_price));
    expect('five prices, each product what the engine makes at each', tried().tried === '120,150,180,210,240' && five.products.every((p, k) => tryCells(`product:${p}`).join() === keeps.map((w) => kt(w.made[k])).join()) && tryCells('worth').length === 5 && !!q('[data-slot="blend-try-chart"] canvas') && !!q('[data-slot="blend-try-words"]')?.textContent, { tried: tried().tried, rows: five.products.map((p) => tryCells(`product:${p}`)), engine: keeps.map((w) => w.made), said: q('[data-slot="blend-try-refused"]')?.textContent });
    expect('more for thermal is never worth less', keeps.every((w, k) => k === 0 || w.worth >= keeps[k - 1].worth * 0.999), keeps.map((w) => w.worth));
    const asWas = await scheduleBlend(id);
    expect('nothing written: no undo step, the blend and its prices as they were', (await undoMark()) === markT && asWas.state.changed === null && Math.abs(sells(asWas) - sells(view)) < 1e-6 && box('Thermal price from the start')?.value === '120', { undo: (await undoMark()) - markT, changed: asWas.state.changed });
    await until(() => tried().old === 'no');
    q('[data-slot="blend-try"]')?.scrollIntoView({ block: 'start' });
    await picture('blend-61-try-price');
    await type(box('The highest price to try'), '100');
    await until(() => q<HTMLButtonElement>('[data-slot="blend-try-go"]')?.disabled === true);
    expect('a range that runs backwards waits, and says why', /must be more than the first/.test(q('[data-slot="blend-try-why"]')?.textContent ?? ''), q('[data-slot="blend-try-why"]')?.textContent);
    await type(box('The highest price to try'), '240');
    if (pictures) {
      const root = document.documentElement;
      const was = root.classList.contains('dark');
      // Its colours are read as it's drawn, so it's drawn again in each look.
      const look = async (dark: boolean) => {
        root.classList.toggle('dark', dark);
        showBlendSheet('products');
        await until(() => page().sheet === 'products');
        showBlendSheet('prices');
        await until(() => !!q('[data-slot="blend-try-chart"] canvas'));
        q('[data-slot="blend-try"]')?.scrollIntoView({ block: 'start' });
      };
      await look(!was);
      await picture('blend-62-try-price-other-look');
      await look(was);
      const narrow = q('[data-slot="blend-prices-sheet"]');
      if (narrow) narrow.style.maxWidth = '520px';
      q('[data-slot="blend-try"]')?.scrollIntoView({ block: 'start' });
      await picture('blend-63-try-price-narrow');
      if (narrow) narrow.style.maxWidth = '';
    }
    showBlendSheet('result');
    await until(() => !!q('[data-slot="blend-worth-card"]'));
    expect("by rank, its worth is the engine's", /Made by rank, this plan is worth/.test(q('[data-slot="blend-worth-lead"]')?.textContent ?? '') && Math.abs(step('plan') - sells(view)) < 1 && !q('[data-slot="blend-price-changed"]'), { step: step('plan'), engine: sells(view) });
    await picture('blend-52-worth-by-rank');
    const byRank = sells(view);
    t0 = performance.now();
    choice('blend-made-by', 'Price')?.click();
    await until(() => q('[data-slot="blend-made-by"]')?.dataset.on === 'price');
    await kept();
    results.by_price_ms = Math.round(performance.now() - t0);
    view = await scheduleBlend(id);
    await until(() => !!q('[data-slot="blend-price-changed"]'));
    expect('by price it is worth no less than by rank, beside it', view.by_price && !!view.beside && sells(view) >= byRank - 1 && Math.abs(view.beside.rank.worth - byRank) < 1 && Math.abs(step('plan') - sells(view)) < 1 && all('[data-slot="blend-changed-row"]').length === 5, { byRank, byPrice: sells(view), beside: view.beside, step: step('plan') });
    const steps = all('[data-slot="blend-worth-step"]').map((s) => s.dataset.step).join();
    expect('from the perfect cut to its campaigns to the plan', steps === 'ideal,even,plan' && !/NaN|undefined|Infinity/.test(q('[data-slot="blend-result"]')?.textContent ?? ''), { steps, worth: worth() });
    await picture('blend-53-by-price');
    choice('blend-chart-of', 'Value')?.click();
    await until(() => q('[data-slot="blend-chart-of"]')?.dataset.on === 'value');
    await without(['blend-worth-card', 'blend-price-changed', 'blend-run'], 'blend-54-value');
    choice('blend-chart-or-table', 'Table')?.click();
    await until(() => all('[data-slot="blend-period-money"]').length > 0, 3000);
    expect('the table has each product, washing and worth in $M', all('[data-slot="blend-period-money"]').length === view.periods.length * 5, all('[data-slot="blend-period-money"]').length);
    await without(['blend-worth-card', 'blend-price-changed', 'blend-run'], 'blend-55-money-table');
    choice('blend-chart-or-table', 'Chart')?.click();
    await until(() => !!choice('blend-chart-of', 'Tonnes'), 3000);
    choice('blend-chart-of', 'Tonnes')?.click();
    await without(['blend-worth-card', 'blend-price-changed', 'blend-run', 'blend-by-period', 'blend-plant'], 'blend-56-price-cards');

    // A contract: more a month than there's coal for, so it's said to fall short.
    const semi = (v: typeof view) => v.periods.reduce((a, p) => a + (p.made[1]?.plan?.tonnes ?? 0), 0);
    const before = semi(view);
    await type(box('Semi-soft least tonnes a month'), '40,000');
    await until(() => box('Semi-soft least tonnes a month')?.value === '40000');
    await kept();
    view = await scheduleBlend(id);
    const short = view.periods.filter((p) => (p.made[1]?.plan?.tonnes ?? 0) < (p.made[1]?.least_tonnes ?? 0) - 10).length;
    const leastSaid = product('Semi-soft')?.querySelector('[data-slot="blend-least-said"]')?.textContent ?? '';
    expect('its least tonnes come before price, and what falls short is said', view.periods.slice(0, 6).every((p) => (p.made[1]?.plan?.tonnes ?? 0) > 39_000 || short > 0) && Math.abs(semi(view) - before) > 1000 && leastSaid === (short ? `short in ${short} month${short === 1 ? '' : 's'}` : 'made every month'), { before, now: semi(view), short, leastSaid });
    showBlendSheet('prices');
    await until(() => tried().old === 'yes');
    expect('what was tried is kept, and says its least tonnes have changed since', tried().tried === '120,150,180,210,240' && !!q('[data-slot="blend-try-old"]'), { ...tried() });
    showBlendSheet('products');
    await until(() => page().sheet === 'products');
    expect('the same box is on Products', box('Semi-soft least tonnes a month')?.value === '40000' && !!box('Semi-soft most tonnes a month') && /rank only says whose least tonnes/.test(q('[data-slot="blend-page"]')?.textContent ?? ''));
    await picture('blend-57-products');
    const fromHere = { prices: await opensTable('prices'), products: await opensTable('products') };
    expect('Products and Prices open their tables on the Tables side', fromHere.prices && fromHere.products, fromHere);
    results.opens_tables = fromHere;
    // Renamed, its price goes with it, one undo.
    const markN = await undoMark();
    await type(box("Product 2's name"), 'PCI');
    await until(() => all('[data-slot="blend-product-row"][data-product="PCI"]').length === 2);
    await kept();
    const named = (await scheduleSetup(id)).tables.find((t) => t.part === 'prices')?.rows.map((r) => r[0]) ?? [];
    expect('a product renamed takes its prices with it, one undo', named.includes('PCI') && !named.includes('Semi-soft') && (await undoMark()) === markN + 1 && !page().refused, { named, undo: (await undoMark()) - markN, refused: page().refused, said: said() });
    showBlendSheet('plant');
    await until(() => page().sheet === 'plant');
    expect('the wash cost is on Plant too', q('[data-slot="blend-plant-sheet"]')?.dataset.cost === '8');
    await picture('blend-58-plant-cost');
    if (pictures) {
      showBlendSheet('result');
      await settled();
      const root = document.documentElement;
      const was = root.classList.contains('dark');
      root.classList.toggle('dark', !was);
      await picture('blend-59-by-price-other-look');
      root.classList.toggle('dark', was);
      const narrow = q('[data-slot="blend-result"]');
      if (narrow) narrow.style.maxWidth = '520px';
      await picture('blend-60-by-price-narrow');
      if (narrow) narrow.style.maxWidth = '';
    }
    for (let k = 0; (await undoMark()) > markP + 1 && k < 60; k++) await undo();
    await back(undo);
    view = await scheduleBlend(id);
    expect('undone back to no prices, by rank', (await undoMark()) === markP && !view.valued && !view.by_price && page().changed === '', { undo: (await undoMark()) - markP, valued: view.valued, changed: page().changed });
  }

  // Piles given: the first makes the table, one undo with it.
  showBlendSheet('stockpiles');
  const piles = () => q('[data-slot="blend-stockpiles-sheet"]')?.dataset ?? ({} as DOMStringMap);
  await until(() => all('[data-slot="blend-pile"]').length === 7);
  expect('a pile a feed group and a product', all('[data-slot="blend-pile"][data-kind="ROM"]').length === 4 && all('[data-slot="blend-pile"][data-kind="Product"]').length === 3, all('[data-slot="blend-pile"]').map((p) => p.dataset.pile));
  const pileBox = (name: string, what: string) => q<HTMLInputElement>(`input[aria-label="${name} ${what}, tonnes"]`);
  const pileRow = (name: string) => q(`[data-slot="blend-pile"][data-pile="${name}"]`)?.dataset ?? ({} as DOMStringMap);
  const mark3 = await undoMark();
  await type(pileBox('Lower', 'room'), '60000');
  await until(() => pileRow('Lower').room === '60000');
  await kept();
  expect('the first room typed makes the Stockpiles table, one undo', (await undoMark()) === mark3 + 1 && !page().refused, { undo: (await undoMark()) - mark3, refused: page().refused, said: said() });
  for (const [name, what, value] of [['Rider', 'room', '60000'], ['Upper', 'room', '60000'], ['Upper', 'on it at the start', '20000'], ['Middle', 'room', '60000'], ['Hard coking', 'on it at the start', '40000'], ['Hard coking', 'room', '120000'], ['Semi-soft', 'room', '120000'], ['Thermal', 'room', '100000']] as const) {
    await type(pileBox(name, what), value);
    await until(() => pileRow(name)[what === 'room' ? 'room' : 'start'] === value);
    await kept();
  }
  await type(q<HTMLInputElement>('input[aria-label="The most railed a month, tonnes"]'), '240000');
  await until(() => piles().trains === '240000');
  t0 = performance.now();
  await kept();
  view = await scheduleBlend(id);
  expect('piles and trains written, and planned with', !page().refused && runs(view)[0]?.trains === 240_000 && runs(view)[0]?.piles.find((p) => p.name === 'Upper' && p.kind === 'ROM')?.start === 20_000 && runs(view).every((r) => r.railed <= 240_000.5), { refused: page().refused, first: runs(view)[0] });
  expect("no product pile is over its room", runs(view).every((r) => r.piles.every((p) => p.kind === 'ROM' || p.room === null || p.end <= p.room + 1)));
  await until(() => all('[data-slot="blend-pile-chart"]').length === 7);
  expect("each pile's chart is drawn", all('[data-slot="blend-pile-chart"]').length === 7, all('[data-slot="blend-pile-chart"]').length);
  const over = all('[data-slot="blend-pile-chart"][data-kind="ROM"]').some((p) => p.dataset.over === 'yes');
  const pilesSaid = q('[data-slot="blend-piles-open"]')?.dataset.lead ?? '';
  expect('it opens with the piles that overfill, or that none does', over === /overfill/.test(pilesSaid) && pilesSaid.length > 0 && all('[data-slot="blend-piles-bar"]').length === 4 && over === all('[data-slot="blend-piles-bar"]').some((b) => b.dataset.tone === 'over'), { pilesSaid });
  await picture('blend-27-stockpiles');
  await without(['blend-rom-piles'], 'blend-28-product-piles');
  showBlendSheet('result');
  await settled();
  await until(() => balanced() === 'yes');
  expect('with piles, it still adds up', balanced() === 'yes' && q('[data-slot="blend-check"][data-check="plan adds up"]')?.dataset.ok === 'yes', q('[data-slot="blend-balance-said"]')?.textContent);
  expect('each product says its pile, and it adds up', all('[data-slot="blend-product-pile"]').length === 3 && all('[data-slot="blend-product-pile"]').every((p) => Math.abs(Number(p.dataset.start) + Number(p.dataset.made) - Number(p.dataset.railed) - Number(p.dataset.left)) < 1), all('[data-slot="blend-product-pile"]').map((p) => ({ ...p.dataset })));
  await picture('blend-29-rated');
  await without(['blend-run', 'blend-by-period', 'blend-plant'], 'blend-30-cards');
  // The month of the shutdown, closer.
  const runChart = q('[data-slot="blend-run-chart"]');
  const runZr = runChart ? echarts.getInstanceByDom(runChart)?.getZr() : null;
  const seventh = view.periods.findIndex((p) => p.label === '2027-07');
  if (runChart && runZr) {
    const [x, y] = [118 + ((runChart.clientWidth - 128) / view.periods.length) * (seventh + 0.5), 60];
    for (const type of ['mousemove', 'mousedown', 'mouseup', 'click']) runZr.handler.dispatch(type as 'click', { zrX: x, zrY: y, offsetX: x, offsetY: y, type, which: 1, preventDefault() {}, stopPropagation() {} } as unknown as Parameters<typeof runZr.handler.dispatch>[1]);
  }
  await until(() => result().at === '2027-07', 3000);
  expect("a click on the plant's chart picks its month, the shutdown on its Gantt", result().at === '2027-07' && Number(gantt().shut) === 1, { at: result().at, gantt: { ...gantt() } });
  expect("a month's solids add up", balanced() === 'yes');
  await without(['blend-run', 'blend-by-period'], 'blend-31-shutdown');
  if (pictures) {
    const root = document.documentElement;
    const was = root.classList.contains('dark');
    root.classList.toggle('dark', !was);
    choice('blend-show', 'Plan')?.click();
    await wait(100);
    choice('blend-show', 'Both')?.click();
    await picture('blend-32-rated-other-look');
    root.classList.toggle('dark', was);
    const wide = q('[data-slot="blend-result"]');
    if (wide) wide.style.maxWidth = '520px';
    choice('blend-show', 'Plan')?.click();
    await wait(100);
    choice('blend-show', 'Both')?.click();
    await picture('blend-33-rated-narrow');
    if (wide) wide.style.maxWidth = '';
  }
  q<HTMLButtonElement>('[data-slot="blend-whole"]')?.click();
  await until(() => result().at === 'whole');
  choice('blend-chart-or-table', 'Table')?.click();
  await until(() => all('[data-slot="blend-period-row"]').length === view.periods.length, 3000);
  expect('the table says what held it back, a row a month', all('[data-slot="blend-period-row"]').every((r) => /Hours|Coal|Trains/.test(r.textContent ?? '')));
  await without(['blend-run'], 'blend-34-rated-table');
  choice('blend-chart-or-table', 'Chart')?.click();

  // Where the coal goes (CB5): every ribbon against the engine's own piles, plant and coal, over the run and a month.
  view = await scheduleBlend(id);
  const flowed = () => q('[data-slot="blend-flow"]')?.dataset ?? ({} as DOMStringMap);
  const ribbons = (test: (from: string, to: string) => boolean) => all<SVGPathElement & HTMLElement>('[data-slot="flow-link"]').filter((l) => test(l.dataset.from ?? '', l.dataset.to ?? '')).reduce((a, l) => a + Number(l.dataset.tonnes), 0);
  const flows = (periods: typeof view.periods) => {
    const add = (of: (r: NonNullable<(typeof view.periods)[number]['run']>) => number) => periods.reduce((a, p) => a + (p.run ? of(p.run) : 0), 0);
    const piled = (kind: string, of: 'into' | 'out') => add((r) => r.piles.filter((x) => x.kind === kind).reduce((a, x) => a + x[of], 0));
    const want = {
      dug: periods.reduce((a, p) => a + p.coal.reduce((b, c) => b + c.tonnes, 0), 0),
      off: piled('ROM', 'out'),
      washed: add((r) => r.washed),
      made: piled('Product', 'into'),
      railed: add((r) => r.railed),
      rejects: add((r) => r.balance.find((b) => b.what === 'Rejects')?.tonnes ?? 0),
    };
    const got = {
      dug: ribbons((a) => a.startsWith('coal:')),
      off: ribbons((a) => a.startsWith('pile:')),
      washed: ribbons((_, b) => b === 'plant'),
      made: ribbons((_, b) => b.startsWith('product:')),
      railed: ribbons((_, b) => b === 'trains'),
      rejects: ribbons((_, b) => b === 'rejects'),
    };
    // A ribbon under a tonne isn't drawn, and there are at most a dozen of them a column.
    return { ok: (Object.keys(want) as (keyof typeof want)[]).every((k) => Math.abs(want[k] - got[k]) < 12), want, got };
  };
  showBlendSheet('flow');
  await until(() => flowed().at === 'whole');
  expect('Flow over the run is what the engine dug, washed, made and railed', flows(view.periods).ok && flows(view.periods).want.railed > 0, flows(view.periods));
  await picture('blend-40-flow-run');
  all<HTMLButtonElement>('[data-slot="flow-what"] button')[0]?.click();
  await until(() => flowed().at === view.periods[0].label);
  let months = 0;
  const scales = new Set<string>();
  for (let k = 0; k < view.periods.length; k++) {
    await until(() => flowed().at === view.periods[k].label, 3000);
    if (flows(view.periods.slice(k, k + 1)).ok) months++;
    const l = all<SVGPathElement & HTMLElement>('[data-slot="flow-link"]').find((x) => Number(x.dataset.wide) > 3);
    if (l) scales.add((Number(l.dataset.wide) / Number(l.dataset.tonnes)).toExponential(4));
    if (k === 6) {
      await picture('blend-41-flow-month');
      for (const b of all<SVGGElement & HTMLElement>('[data-slot="flow-node"]')) {
        const name = b.dataset.box ?? '';
        b.dispatchEvent(new MouseEvent('click', { bubbles: true }));
        await until(() => q('[data-slot="flow-facts"]')?.dataset.box === name, 3000);
        const words = q('[data-slot="flow-facts"]')?.textContent ?? '';
        expect(`${name} picked, its figures said`, q('[data-slot="flow-facts"]')?.dataset.box === name && words.length > 10 && !/NaN|undefined|Infinity/.test(words), words);
      }
      q('[data-slot="flow-node"][data-box="product:Hard coking"]')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
      await until(() => q('[data-slot="flow-facts"]')?.dataset.box === 'product:Hard coking', 3000);
      expect('Enter picks one too', q('[data-slot="flow-facts"]')?.dataset.box === 'product:Hard coking');
      if (pictures) {
        const root = document.documentElement;
        const was = root.classList.contains('dark');
        root.classList.toggle('dark', !was);
        await picture('blend-42-flow-other-look');
        root.classList.toggle('dark', was);
        const narrow = q('[data-slot="blend-flow"]');
        if (narrow) narrow.style.maxWidth = '520px';
        await picture('blend-43-flow-narrow');
        if (narrow) narrow.style.maxWidth = '';
      }
    }
    if (k < view.periods.length - 1) q<HTMLButtonElement>('[data-slot="flow-after"]')?.click();
  }
  expect("every month's ribbons are the engine's, all to one scale", months === view.periods.length && scales.size === 1, { months, of: view.periods.length, scales: [...scales] });
  t0 = performance.now();
  for (let k = view.periods.length - 1; k > 0; k--) {
    q<HTMLButtonElement>('[data-slot="flow-before"]')?.click();
    await until(() => flowed().at === view.periods[k - 1].label, 3000);
  }
  results.flow_step_ms = Math.round((performance.now() - t0) / Math.max(1, view.periods.length - 1));
  choice('flow-what', 'Whole run')?.click();
  await until(() => flowed().at === 'whole');

  // Seams piled together, then washed apart: the pile that's neither's is said, taken out, and it plans again.
  showBlendSheet('plant');
  await until(() => all('[data-slot="blend-wash-with"]').length === 4);
  await picture('blend-35-plant-hours');
  const opened = { stockpiles: await opensTable('stockpiles'), plant: await opensTable('plant') };
  expect('Stockpiles and Plant open their tables on the Tables side', opened.stockpiles && opened.plant, opened);
  results.opens_tables = { ...(results.opens_tables as object), ...opened };
  choose(q<HTMLSelectElement>('[data-slot="blend-wash-with"][data-source="Rider"]'), 'Upper');
  await until(() => q('[data-slot="blend-feed-group"]')?.dataset.group === 'Rider + Upper');
  await kept();
  showBlendSheet('stockpiles');
  await until(() => pileRow('Rider + Upper').room === '120000');
  expect('washed together, their piles are one: rooms and what was on them added', pileRow('Rider + Upper').room === '120000' && pileRow('Rider + Upper').start === '20000' && !page().refused, { ...pileRow('Rider + Upper'), refused: page().refused });
  await type(pileBox('Rider + Upper', 'room'), '150000');
  await until(() => pileRow('Rider + Upper').room === '150000');
  await kept();
  showBlendSheet('plant');
  await until(() => all('[data-slot="blend-wash-with"]').length === 4);
  choose(q<HTMLSelectElement>('[data-slot="blend-wash-with"][data-source="Rider"]'), '');
  await until(() => q('[data-slot="blend-feed-group"]')?.dataset.group === '');
  showBlendSheet('stockpiles');
  await until(() => !!page().refused && !!q('[data-slot="blend-remove-pile"]'));
  expect('washed apart again, their one pile is refused and offered to be taken out', /two feed groups/.test(page().refused ?? '') && all('[data-slot="blend-remove-pile"]').length === 1, { refused: page().refused });
  await picture('blend-36-stray');
  q<HTMLButtonElement>('[data-slot="blend-remove-pile"]')?.click();
  await until(() => !page().refused && !q('[data-slot="blend-stray-piles"]'));
  await kept();
  expect('taken out, it plans again', !page().refused && (await scheduleBlend(id)).state.changed === null, { refused: page().refused, said: said() });

  // With no feed rate, all of a month's coal is washed in it, and nothing waits.
  showBlendSheet('plant');
  await until(() => !!q('input[aria-label="The feed rate, t/h"]'));
  choose(q<HTMLSelectElement>('select[aria-label="The plant\'s calendar"]'), 'Site');
  const plantCalendar = async () => {
    const t = (await scheduleSetup(id)).tables.find((x) => x.part === 'plant');
    return t?.rows[0]?.[t.columns.findIndex((c) => c.name === 'calendar')];
  };
  for (let k = 0; k < 100 && (await plantCalendar()) !== 'Site'; k++) await wait(30);
  expect('a calendar picked for the plant is kept', (await plantCalendar()) === 'Site', { calendar: await plantCalendar(), said: said() });
  await kept();
  expect('its hours a day are its calendar', /24 h a day, 85 % available, 72 % used: 14.7 h a day/.test(q('[data-slot="blend-plant-line"][data-line="calendar"]')?.textContent ?? '') && /1 to 10 Jul 2027, yearly shutdown/.test(q('[data-slot="blend-plant-line"][data-line="shutdowns"]')?.textContent ?? ''), q('[data-slot="blend-plant-hours"]')?.textContent);
  await type(q<HTMLInputElement>('input[aria-label="The rejects\' moisture, %"]'), '');
  await until(() => !!q('[data-slot="blend-waiting"]'));
  expect('a moisture short, it waits and refuses nothing', /needs all three/.test(q('[data-slot="blend-waiting"]')?.textContent ?? '') && !page().refused, { ...page() });
  await type(q<HTMLInputElement>('input[aria-label="The rejects\' moisture, %"]'), '20');
  await until(() => !q('[data-slot="blend-waiting"]'));
  await kept();
  await type(q<HTMLInputElement>('input[aria-label="The feed rate, t/h"]'), '');
  await until(() => q('[data-slot="blend-plant-sheet"]')?.dataset.rate === '');
  await kept();
  showBlendSheet('stockpiles');
  await until(() => !!q('[data-slot="blend-no-stockpiles"]'));
  expect('with no rate, nothing waits, and Stockpiles says so', !!q('[data-slot="blend-give-rate"]') && !(await scheduleBlend(id)).rated);
  showBlendSheet('result');
  await settled();
  expect('and Result is the campaign plan alone', !q('[data-slot="blend-run-chart"]') && !q('[data-slot="blend-balance"]') && !!q('[data-slot="blend-plant-gantt"]'));

  // Its rules on the Plant sheet: a longer shortest campaign leaves the Rider unwashed, then it's washed with the Upper.
  showBlendSheet('plant');
  const sheet = () => q('[data-slot="blend-plant-sheet"]')?.dataset ?? ({} as DOMStringMap);
  await until(() => !!sheet().densities);
  expect('a new plant is 1.45, a day and 4 changes', sheet().densities === '1.45' && sheet().shortest === '1' && sheet().changes === '4' && sheet().two === 'no', { ...sheet() });
  await type(q<HTMLInputElement>('input[aria-label="The shortest campaign, days"]'), '4');
  await until(() => sheet().shortest === '4');
  await kept();
  showBlendSheet('result');
  await settled();
  const left = await until(() => !!q('[data-slot="blend-not-washed"]'));
  const leftSaid = q('[data-slot="blend-not-washed"]')?.textContent ?? '';
  const leftTonnes = Number(q('[data-slot="blend-not-washed"]')?.dataset.tonnes);
  view = await scheduleBlend(id);
  expect('at four days the Rider is too little to wash, and it says so', left && /Under 4 days of coal, so not washed: .*Rider in \d+ months?/.test(leftSaid) && leftTonnes > 0, leftSaid);
  // The engine's own line of it, to the tonne.
  const engineLeft = [...((await runLog()).findLast((l) => l.event === 'run' && l.status === 'ok' && l.command === 'schedule.blend') as { messages?: string[] } | undefined)?.messages ?? []].find((m) => m.startsWith('too little coal')) ?? '';
  const engineTonnes = [...engineLeft.matchAll(/, ([\d,]+) t/g)].reduce((a, m) => a + Number(m[1].replace(/,/g, '')), 0);
  expect("what it leaves is the engine's", !!engineLeft && Math.abs(engineTonnes - leftTonnes) < 3, { engineLeft, leftTonnes });
  await picture('blend-15-not-washed');
  q<HTMLButtonElement>('[data-slot="blend-wash-together"]')?.click();
  await until(() => page().sheet === 'plant' && all('[data-slot="blend-wash-with"]').length === 4);
  choose(q<HTMLSelectElement>('[data-slot="blend-wash-with"][data-source="Rider"]'), 'Upper');
  await until(() => q('[data-slot="blend-feed-group"]')?.dataset.group === 'Rider + Upper');
  await kept();
  choose(q<HTMLSelectElement>('[data-slot="blend-wash-with"][data-source="Lower"]'), 'Middle');
  await until(() => q('[data-slot="blend-feed-group"]')?.dataset.group === 'Rider + Upper; Middle + Lower');
  await kept();
  await wait(300);
  expect('the seams are washed in pairs, written on Feed', q('[data-slot="blend-feed-group"]')?.dataset.group === 'Rider + Upper; Middle + Lower' && !page().refused, { ...q('[data-slot="blend-feed-group"]')?.dataset, refused: page().refused, said: said() });

  // A second density, and two products a wash.
  q<HTMLButtonElement>('[data-slot="blend-add-density"]')?.click();
  await until(() => !!q('input[aria-label="A new density"]'));
  await type(q<HTMLInputElement>('input[aria-label="A new density"]'), '1.6');
  await until(() => sheet().densities === '1.45,1.6');
  all<HTMLButtonElement>('[data-slot="blend-plant-line"][data-line="two"] button').find((b) => b.textContent?.trim() === '2')?.click();
  await until(() => sheet().two === 'yes');
  await kept();
  await wait(300);
  expect('two densities, and two products a wash', sheet().densities === '1.45,1.6' && sheet().two === 'yes' && !page().refused, { ...sheet(), refused: page().refused });
  await picture('blend-16-plant');
  showBlendSheet('result');
  await settled();
  view = await scheduleBlend(id);
  // August digs 51 kt of the two together, still under four days of its coal (56 kt).
  const short = q('[data-slot="blend-not-washed"]')?.textContent ?? '';
  expect('two feed groups on the Gantt, and only the one short month left', gantt().groups === '2' && /not washed: Rider \+ Upper in 1 month, \d+ kt/.test(short), { gantt: { ...gantt() }, short });
  expect('some campaigns make two products', view.periods.some((p) => p.campaigns.some((c) => c.lots.length === 2)), ran(view));
  await picture('blend-17-two');
  if (pictures) {
    const away = all('[data-slot="blend-by-period"], [data-slot="blend-plant"]');
    for (const el of away) el.style.display = 'none';
    await picture('blend-18-cards');
    const more = all('[data-slot="blend-product"]');
    for (const el of more) el.style.display = 'none';
    await picture('blend-19-campaigns');
    for (const el of [...away, ...more]) el.style.display = '';
    // The plan dark, then as narrow as a small window gives it.
    const root = document.documentElement;
    const was = root.classList.contains('dark');
    root.classList.toggle('dark', !was);
    choice('blend-chart-or-table', 'Table')?.click();
    await wait(100);
    choice('blend-chart-or-table', 'Chart')?.click();
    await picture('blend-23-plan-other-look');
    root.classList.toggle('dark', was);
    const page = q('[data-slot="blend-result"]');
    if (page) page.style.maxWidth = '560px';
    choice('blend-chart-of', 'Ash')?.click();
    await picture('blend-24-plan-narrow');
    if (page) page.style.maxWidth = '';
    choice('blend-chart-of', 'Tonnes')?.click();
  }
  const label = view.periods[2]?.label ?? '';
  q<HTMLButtonElement>('[data-slot="blend-whole"]')?.click();
  choice('blend-chart-or-table', 'Table')?.click();
  await until(() => !!q(`[data-slot="blend-period-row"][data-label="${label}"]`), 3000);
  q(`[data-slot="blend-period-row"][data-label="${label}"]`)?.click();
  await until(() => result().at === label, 3000);
  expect("a month's campaigns alone", Number(gantt().campaigns) === view.periods[2]?.campaigns.length && Number(result().campaigns) === view.periods[2]?.campaigns.length, { ...gantt() });
  await picture('blend-20-month-table');
  choice('blend-chart-or-table', 'Chart')?.click();
  await picture('blend-21-month');
  q<HTMLButtonElement>('[data-slot="blend-whole"]')?.click();

  // Taken off, the page is the ideal's again; then all of it undone.
  showBlendSheet('plant');
  await until(() => !!q('[data-slot="blend-remove-plant"]'));
  q<HTMLButtonElement>('[data-slot="blend-remove-plant"]')?.click();
  await until(() => !!q('[data-slot="blend-no-plant"]'));
  await kept();
  await picture('blend-22-no-plant');
  showBlendSheet('result');
  await settled();
  view = await scheduleBlend(id);
  expect('the plant taken off: the ideal alone', !view.planned && !q('[data-slot="blend-plant-gantt"]') && !!q('[data-slot="blend-plant-offer"]'));
  // All but the last undone at once, the page told with it.
  for (let k = 0; (await undoMark()) > mark2 + 1 && k < 60; k++) await undo();
  await back(undo);
  expect('undone back to before the plant', (await undoMark()) === mark2 && !(await scheduleBlend(id)).planned && page().changed === '');

  // The products sheet: a fourth product, a spec more, the product renamed, then all of it taken back.
  showBlendSheet('products');
  await until(() => page().sheet === 'products');
  const mark1 = await undoMark();
  q<HTMLButtonElement>('[data-slot="blend-add-product"]')?.click();
  await until(() => all('[data-slot="blend-product-row"][data-product="Product 4"]').length === 1);
  await type(q<HTMLInputElement>('input[aria-label="Product 4\'s name"]'), 'Low ash');
  await until(() => all('[data-slot="blend-product-row"][data-product="Low ash"]').length === 1);
  q<HTMLButtonElement>('[data-slot="blend-add-spec"][data-product="Low ash"]')?.click();
  await until(() => all('[data-slot="blend-product-row"][data-product="Low ash"]').length === 2);
  // Another quality picked from its list, then put back: a pick is read as it's made, not as it's written.
  const pick = async (quality: string) => {
    choose(q<HTMLSelectElement>('select[aria-label="Low ash quality, spec 1"]'), quality);
    return until(() => all('[data-slot="blend-product-row"][data-product="Low ash"]')[0]?.dataset.quality === quality, 3000);
  };
  expect('a quality picked for a spec is kept', (await pick('csn')) && (await pick('ash')), { said: said() });
  await wait(800);
  const added = all('[data-slot="blend-product-row"][data-product="Low ash"]').map((r) => r.dataset.quality).join();
  expect('half typed in, it waits for a limit and refuses nothing', !!q('[data-slot="blend-waiting"]') && !page().refused && mark() === 'Blendold', { page: { ...page() }, mark: mark() });
  expect('a product added, named and given another spec', added === 'ash,sulphur' || added === 'ash,csn', { added, said: said() });
  await picture('blend-9-products');
  for (let k = 0; (await undoMark()) > mark1 && k < 10; k++) await show(await undo());
  await until(() => all('[data-slot="blend-product-row"]').length === 7);

  // The washability's own page: a curve put out by five, refused in plain words, then put back.
  q<HTMLButtonElement>('[data-slot="blend-washability"]')?.click();
  await until(() => q('[data-slot="washability"]')?.dataset.curves === '4');
  expect('Washability opens on its page, a curve a seam', q('[data-slot="washability"]')?.dataset.curve === 'Rider' && q('[data-slot="washability-sum"]')?.dataset.ok === 'yes', { ...q('[data-slot="washability"]')?.dataset });
  await picture('blend-10-washability');
  await type(q<HTMLInputElement>('[data-slot="washability-row"] input[aria-label$=", mass"]'), '27');
  await until(() => q('[data-slot="washability-sum"]')?.dataset.ok === 'no');
  await until(() => mark() === 'Blend!');
  expect('a curve adding to 105: said there, and the tab says it was refused', /105\.0 %/.test(q('[data-slot="washability-sum"]')?.textContent ?? '') && mark() === 'Blend!', { sum: q('[data-slot="washability-sum"]')?.textContent, mark: mark(), said: said() });
  await type(q<HTMLInputElement>('[data-slot="washability-row"] input[aria-label$=", mass"]'), '22');
  await until(() => q('[data-slot="washability-sum"]')?.dataset.ok === 'yes');
  expect('put right, it blends again from its own page', await until(() => mark() === 'Blend✓'), { mark: mark(), said: said() });
  q<HTMLButtonElement>('[data-slot="washability-back"]')?.click();
  showBlendSheet('result');
  await settled();
  expect('put back, it blends again', mark() === 'Blend✓', { mark: mark(), page: { ...page() }, said: said() });

  // Another scenario with nothing to blend with: Base's products and feed copied, its washability read.
  const other = (await runCommand('schedule.new', { name: 'Two loaders', table: dug, ...parts })).record.outputs.find((o) => o.name === 'Two loaders')?.id ?? '';
  await runCommand('schedule.run', { schedule: other });
  await show(await projectSummary());
  pickSchedule(other);
  focusPart(other, 'blend');
  const copy = () => q<HTMLButtonElement>('[data-slot="blend-copy-from"][data-from="Base"]');
  await until(() => !!copy());
  await picture('blend-11-second');
  copy()?.click();
  await settled();
  const second = await scheduleSetup(other);
  const first = await scheduleSetup(id);
  const partId = (v: typeof first, p: string) => v.parts.find((x) => x.part === p)?.id;
  expect("another scenario: Base's products copied as its own, the washability shared, and blended", !!partId(second, 'products') && partId(second, 'products') !== partId(first, 'products') && partId(second, 'washability') === partId(first, 'washability') && page().blended === 'yes', { page: { ...page() }, said: said() });

  // The two side by side (CB5), the second to a higher CSN, which is what holds its coking coal back: its own limit is said, and every figure is the engine's.
  await type(spec('Hard coking', 'csn')?.querySelector('input'), '6.5');
  for (let k = 0; k < 200 && (await scheduleBlend(other)).state.changed !== null; k++) await wait(30);
  await until(() => page().busy === 'no' && page().changed === '');
  showBlendSheet('compare');
  const compared = () => q('[data-slot="blend-compare"]')?.dataset ?? ({} as DOMStringMap);
  await until(() => compared().columns === '2' && /other limits/.test(q('[data-slot="compare-said"]')?.textContent ?? ''));
  await wait(300);
  const both = await Promise.all([id, other].map((s) => scheduleBlend(s)));
  const cells = (row: string) => [...(q(`[data-slot="compare-row"][data-row="${row}"]`)?.querySelectorAll<HTMLElement>('td[data-value]') ?? [])].map((c) => ({ value: c.dataset.value ? Number(c.dataset.value) : Number.NaN, apart: c.dataset.apart }));
  const makes = (name: string) => both.map((v) => v.periods.reduce((a, p) => a + (p.made[v.products.findIndex((x) => x.name === name)]?.tonnes ?? 0), 0));
  const same = (row: string, want: number[]) => cells(row).length === 2 && cells(row).every((c, k) => Math.abs(c.value - want[k]) < 0.01);
  const sorts = both[0].products.map((p) => p.name);
  expect('Compare: a column a scenario, each product the engine made', compared().base === 'Base' && compared().against === 'Two loaders' && sorts.every((p) => same(`product:${p}`, makes(p))), { compared: { ...compared() }, rows: sorts.map((p) => [cells(`product:${p}`), makes(p)]) });
  expect('its higher CSN makes less hard coking, and says so', makes('Hard coking')[1] < makes('Hard coking')[0] - 1000 && cells('product:Hard coking')[1]?.apart?.startsWith('−') === true && /Two loaders has other limits on Hard coking/.test(q('[data-slot="compare-said"]')?.textContent ?? ''), { made: makes('Hard coking'), said: q('[data-slot="compare-said"]')?.textContent });
  const less = sorts.reduce((a, p) => a + makes(p)[1] - makes(p)[0], 0);
  const opening = q('[data-slot="compare-opens"]')?.dataset.lead ?? '';
  expect('it opens with the product in all against Base, and a bar a product', opening.startsWith(`Two loaders makes ${kt(Math.abs(less))} ${less < 0 ? 'less' : 'more'} product than Base: `) && all('[data-slot="compare-bar"]').length === sorts.length && all('[data-slot="compare-bar"]').every((b) => Math.abs(Number(b.dataset.value) - (makes(b.dataset.name ?? '')[1] - makes(b.dataset.name ?? '')[0])) < 0.01), { opening, less });
  expect('a chart a product', all('[data-slot="compare-chart"]').length === sorts.length && all('[data-slot="compare-chart"]').every((c) => Number(c.dataset.periods) === both[0].periods.length));
  await picture('blend-44-compare');
  choose(q<HTMLSelectElement>('[data-slot="compare-base"]'), other);
  await until(() => compared().base === 'Two loaders');
  expect('set against the other, the signs turn', cells('product:Hard coking')[0]?.apart?.startsWith('+') === true && compared().against === 'Base', cells('product:Hard coking'));
  if (pictures) {
    const root = document.documentElement;
    const was = root.classList.contains('dark');
    root.classList.toggle('dark', !was);
    showBlendSheet('flow');
    await until(() => !!q('[data-slot="blend-flow"]'));
    await picture('blend-45-flow-ideal-other-look');
    showBlendSheet('compare');
    await until(() => compared().columns === '2');
    await picture('blend-46-compare-other-look');
    root.classList.toggle('dark', was);
  }
  // Prices (PC3): on one alone its money has a figure and the other says it has none; on both, each worth is the engine's and the prices are said to differ.
  {
    const markV = await undoMark();
    const priceIt = async (scenario: string, name: string, thermal: number) => {
      const table = (await runCommand('table.import', { name, csv: `product,price\nHard coking,300\nSemi-soft,200\nThermal,${thermal}\n` })).record.outputs[0].id;
      await runCommand('schedule.set', { schedule: scenario, parts: { prices: table } });
      await runCommand('schedule.blend', { schedule: scenario });
      await show(await projectSummary());
    };
    const saysNow = () => q('[data-slot="compare-said"]')?.textContent ?? '';
    const worths = async () => (await Promise.all([id, other].map((s) => scheduleBlend(s)))).map((v) => (v.valued ? v.periods.reduce((a, p) => a + p.made.reduce((b, m) => b + (m.value ?? 0), 0) - (p.washing?.ideal ?? 0), 0) : null));
    expect('with no prices Compare has no money', cells('worth').length === 0 && !/price/.test(saysNow()), saysNow());
    await priceIt(id, 'Base prices', 120);
    await until(() => cells('worth').length > 0);
    expect('with prices on one, it alone has a worth, and that is said', cells('worth').filter((c) => Number.isFinite(c.value)).length === 1 && cells('worth').length === 2 && /Base's products have no prices|Two loaders' products have no prices/.test(saysNow()), { cells: cells('worth'), said: saysNow() });
    await priceIt(other, 'Two loaders prices', 150);
    await until(() => cells('worth').every((c) => Number.isFinite(c.value)) && /other prices/.test(saysNow()));
    const [a, b] = await worths();
    expect("each worth is the engine's, and the different price is said", cells('worth').length === 2 && Math.abs(cells('worth')[0].value - (a ?? 0)) < 1 && Math.abs(cells('worth')[1].value - (b ?? 0)) < 1 && /Base has other prices for Thermal/.test(saysNow()), { cells: cells('worth'), engine: [a, b], said: saysNow() });
    await picture('blend-64-compare-worth');
    for (let k = 0; (await undoMark()) > markV && k < 20; k++) await undo();
    await show(await projectSummary());
    await until(() => cells('worth').length === 0);
    expect('undone, the money goes', (await undoMark()) === markV && cells('worth').length === 0, { undo: (await undoMark()) - markV });
  }

  // One left unblended has no column, and that's said.
  await runCommand('schedule.set', { schedule: id, blend: 'off' });
  await show(await projectSummary());
  await until(() => compared().columns === '1');
  expect('one with its blend off has no column, and is named', compared().columns === '1' && /Base: its blend is off/.test(q('[data-slot="compare-warned"]')?.textContent ?? '') && !!q('[data-slot="compare-one"]') && !q('[data-slot="compare-opens"]'), { compared: { ...compared() }, said: q('[data-slot="compare-warned"]')?.textContent });
  await show(await undo());
  await until(() => compared().columns === '2');

  results.failed = failed;
  log(`blend: ${JSON.stringify(results)}`);
  return results;
}
