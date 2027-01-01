// `--cases`: the Cases page driven as Tim would (decision 0137, CL2), on the Trucks check's kind of made-up mine: two pits, 96
// blocks, seven diggers, 28 trucks and the limit on. Levers set up on a press and run; every figure on the page held to the
// engine's; a lever and a case made from numbers right-clicked on their own pages; a case with three changes, one of them a
// unit added; a change that can't be made; another roster, another scenario's path and another reserves table (CL5); a number of the scenario changed, so all are out of date; and what's undone. With
// `--pictures <folder>`, stills. Counts and timings only.
import type { DockviewApi } from 'dockview-react';
import { newProject, projectSummary, type ProjectSummary, runCommand, scheduleCaseNumbers, scheduleCases, type ScheduleCasesView, scheduleSetup, undo, writePicture } from '../bridge';
import { NUMBER_COLUMNS } from '../panels/caseSums';
import { casesLook, setCasesLook } from '../workspace/casesSheet';
import { showBlendSheet } from '../workspace/blendSheet';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showTrucksSheet } from '../workspace/trucksSheet';
import { showPanel } from '../workspace/Workspace';
import type { Viewport } from '../viewport/Viewport';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
const COAL = 'Scheduled\\Coal\\tonnes';
const WASTE = 'Scheduled\\Prestrip\\volume';
const DRAG = 'Scheduled\\Dragline\\volume';
const reserves = () => {
  const lines = [`Pit,Strip,Block,Seam,${WASTE} (m3),${DRAG} (m3),${COAL} (t),haul (min)`];
  for (const [pit, first, more] of [['North', 17, 0.8], ['South', 19, 1]] as const)
    for (let s = 1; s <= 6; s++)
      for (let b = 1; b <= 8; b++) {
        const about = (k: number) => 0.9 + (0.2 * ((s * 7 + b * k + pit.length) % 11)) / 10;
        lines.push([pit, `${pit[0]}${s}`, `B${b}`, 'U', Math.round(155_000 * (1 + 0.05 * (s - 1)) * about(3)), Math.round(260_000 * about(5)), Math.round(88_000 * about(8)), (first + more * s + 10 * (about(4) - 1)).toFixed(1)].join());
      }
  return `${lines.join('\n')}\n`;
};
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

export async function checkCases(viewport: Viewport, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pictures: boolean) {
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, good: boolean, got?: unknown) => {
    if (!good) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got)?.slice(0, 600)}`);
    log(`cases: ${good ? 'ok' : 'FAILED'}: ${what}${good || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
  };
  const until = async (test: () => boolean, ms = 4_000) => {
    const t0 = performance.now();
    while (!test() && performance.now() - t0 < ms) await wait(10);
    return test();
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(500);
    await writePicture(name, await windowPicture(viewport));
  };
  const page = () => q('[data-slot="cases-page"]')?.dataset ?? ({} as DOMStringMap);
  const mark = () => q('[data-slot="scenario-tab"][data-part="cases"] [data-slot="scenario-tab-mark"]')?.textContent?.trim() ?? '';
  const press = async (slot: string) => {
    const there = await until(() => !!q(`[data-slot="${slot}"]:not(:disabled)`));
    q<HTMLButtonElement>(`[data-slot="${slot}"]`)?.click();
    return there;
  };
  const picker = () => q('[data-slot="case-number"]')?.dataset ?? ({} as DOMStringMap);
  const rightClick = (el: HTMLElement | null) => {
    const box = el?.getBoundingClientRect();
    el?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2, clientX: (box?.left ?? 0) + 6, clientY: (box?.top ?? 0) + 6 }));
  };
  const menuLine = (words: string) => all('[data-slot="right-click-line"]').find((l) => l.dataset.line === words);
  let id = '';
  /** The page as the engine has it: its reading follows an edit or a run by a moment. */
  const settled = async (): Promise<ScheduleCasesView> => {
    await wait(150);
    let own = await scheduleCases(id);
    for (let k = 0; k < 100 && !(page().runs === String(own.runs) && page().toRun === String(own.to_run) && page().changed === (own.changed ?? '')); k++) {
      await wait(50);
      own = await scheduleCases(id);
    }
    await wait(150);
    return own;
  };
  const run = async () => {
    const t0 = performance.now();
    await press('cases-run');
    await until(() => page().toRun === '0', 60_000);
    const ms = Math.round(performance.now() - t0);
    return { own: await settled(), ms };
  };
  const near = (a: number, b: number) => Math.abs(a - b) <= 1e-9 * Math.max(1, Math.abs(b));
  /** Every lever's bars against the engine's own runs, on the measure shown. */
  const barsAgree = (own: ScheduleCasesView, of: (r: ScheduleCasesView['base']) => number | null) => {
    const rows = all('[data-slot="lever"]');
    const wrong = own.levers.filter((l) => {
      const row = rows.find((r) => r.dataset.lever === l.name)?.dataset;
      const same = (shown: string | undefined, r: ScheduleCasesView['base']) => (r ? shown !== undefined && shown !== '' && near(Number(shown), of(r) ?? Number.NaN) : shown === '');
      return !row || !same(row.low, l.low) || !same(row.high, l.high);
    });
    return { good: rows.length === own.levers.length && wrong.length === 0, wrong: wrong.map((l) => l.name), order: rows.map((r) => r.dataset.lever) };
  };

  /** The engine's order, then those it says don't move it. */
  const ranked = (order: (string | undefined)[], by: string[] | undefined) => !!by?.length && order.slice(0, by.length).join() === by.join();

  const api = dock();
  if (!api) return { error: 'no dock' };
  await show(await newProject());
  const table = async (name: string, csv: string) => (await runCommand('table.import', { name, csv })).record.outputs[0].id;
  const dug = await table('Reserves', reserves());
  await runCommand('table.levels', { table: dug, levels: [{ name: 'Pit' }, { name: 'Strip' }, { name: 'Block' }, { name: 'Seam' }] });
  const parts = {
    processes: await table('Processes', `process,field,order,digs,truck load\nPrestrip,${WASTE},1,yes,waste\nDragline,${DRAG},2,yes,\nCoal,${COAL},3,yes,coal\n`),
    rates: await table('Rates', 'unit,process,where,rate\nEX1,Prestrip,pit: North,1900\nEX2,Prestrip,pit: South,1900\nEX3,Prestrip,pit: South,1700\nDL1,Dragline,pit: North,3000\nDL2,Dragline,pit: South,3000\nLD1,Coal,pit: North,1300\nLD2,Coal,pit: South,1300\n'),
    equipment: await table('Equipment', `unit,class,calendar\n${['EX1', 'EX2', 'EX3', 'DL1', 'DL2', 'LD1', 'LD2'].map((u) => `${u},${u.startsWith('EX') ? 'Excavator' : ''},Pit roster`).join('\n')}\n`),
    calendars: await table('Site calendar', 'calendar,from,hours,availability,utilisation\nPit roster,2027-01-01,24,85,80\nTrucks,2027-01-01,24,87,82\n'),
    trucks: await table('Fleet', 'fleet,from,trucks,calendar,waste,coal\nUltra class,,28,Trucks,90,180\n'),
    cycles: await table('Cycles', 'unit,process,where,from,to,minutes\n,Prestrip,,,,haul\n,Coal,,,,24\n'),
  };
  const { trucks, cycles, ...rest } = parts;
  id = (await runCommand('schedule.new', { name: 'Base', table: dug, ...rest })).record.outputs.find((o) => o.name === 'Base')?.id ?? '';
  await runCommand('schedule.set', { schedule: id, parts: { trucks, cycles }, truck_limit: true });
  await show(await projectSummary());
  showPanel(api, 'schedule');
  pickSchedule(id);
  focusPart(id, 'settings');
  await until(() => all('[data-slot="scenario-tab"]').length === 15);
  expect('the setup is ready to run', (await scheduleSetup(id)).ready, (await scheduleSetup(id)).check.filter((l) => !l.ok));

  // The numbers the pages mark are the engine's own.
  const offered = await scheduleCaseNumbers(id);
  const lists = offered.filter((n) => n.part in NUMBER_COLUMNS).map((n) => [n.part, n.numbers.map((c) => n.columns[c].toLowerCase()).sort().join(), NUMBER_COLUMNS[n.part].filter((c) => n.columns.some((x) => x.toLowerCase() === c)).sort().join()]);
  expect("the numbers marked to right-click are the ones the engine offers", lists.length >= 6 && lists.every(([, a, b]) => a === b), lists);

  // Nothing yet, then the usual levers.
  q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="cases"]')?.click();
  setCasesLook({ sheet: 'levers', pick: '', measure: 'finish' });
  expect('no levers or cases yet: set up offered, the tab unmarked', (await until(() => !!q('[data-slot="cases-none"]'))) && mark() === '', mark());
  await picture('cases-0-none');
  await press('cases-start');
  await until(() => all('[data-slot="lever"]').length > 0);
  let own = await settled();
  expect('the usual levers, filled in from the scenario, none run', own.levers.length >= 5 && all('[data-slot="lever"]').length === own.levers.length && mark() === `${own.runs} to run`, { levers: own.levers.map((l) => l.name), mark: mark() });
  results.levers = own.levers.length;
  const first = await run();
  own = first.own;
  results.levers_ms = first.ms;
  results.runs = own.runs;
  const days = (r: ScheduleCasesView['base']) => r?.measures?.later ?? null;
  let bars = barsAgree(own, days);
  expect("run, each bar is the engine's days, the most say first", bars.good && ranked(bars.order, own.ranked.later), bars);
  const top = own.ranked.later?.[0] ?? '-';
  expect('which moves it the most is said', !!q('[data-slot="levers-lead"]')?.dataset.lead?.startsWith(`This plan moves the most with ${top}: `), q('[data-slot="levers-lead"]')?.dataset.lead);
  expect('the tab says up to date', await until(() => mark() === '✓'), mark());
  await picture('cases-1-levers');
  q('[data-slot="lever-bar"]')?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, clientX: 700, clientY: 400 }));
  expect('a bar pointed at says its figure and what it did', await until(() => (q('[data-slot="lever-tip"]')?.children.length ?? 0) >= 4), q('[data-slot="lever-tip"]')?.textContent);
  q('[data-slot="lever-bar"]')?.dispatchEvent(new PointerEvent('pointerout', { bubbles: true }));
  setCasesLook({ measure: 'coal' });
  await until(() => page().measure === 'coal');
  await wait(100);
  bars = barsAgree(own, (r) => (r?.measures?.coal ?? Number.NaN) - (own.base?.measures?.coal ?? Number.NaN));
  expect('by coal, the same, ranked by it', bars.good && ranked(bars.order, own.ranked.coal), bars);
  setCasesLook({ measure: 'finish' });

  // A lever changed in the table: only its own ends run again.
  all<HTMLButtonElement>('[data-slot="levers-card"] button').find((b) => b.textContent === 'Table')?.click();
  await until(() => all('[data-slot="lever-row"]').length === own.levers.length);
  await picture('cases-2-lever-table');
  const boxes = all<HTMLInputElement>(`[data-slot="lever-row"][data-lever="${top}"] input`);
  await type(boxes[2], '4');
  own = await settled();
  expect('its high changed: that end alone to run', own.to_run === 1 && mark() === '1 to run' && /To run:/.test(q('[data-slot="cases-old"]')?.textContent ?? ''), { to_run: own.to_run, mark: mark(), said: q('[data-slot="cases-old"]')?.textContent });
  all<HTMLButtonElement>('[data-slot="levers-card"] button').find((b) => b.textContent === 'Chart')?.click();

  // A number right-clicked on Rates, made a lever.
  focusPart(id, 'rates');
  const rate = '[data-slot="schedule-card"] [data-number="rates|0|rate"]';
  await until(() => !!q(rate));
  rightClick(q(rate));
  expect('a rate right-clicked says what it is and what can be done', (await until(() => !!menuLine('Make it a lever…'))) && /^Rates: rate 1900/.test(q('[data-slot="right-click-title"]')?.textContent ?? ''), q('[data-slot="right-click-title"]')?.textContent);
  await picture('cases-3-right-click');
  menuLine('Make it a lever…')?.click();
  expect('the number picked, what it would do said', await until(() => picker().at === '0|rate' && picker().ready === 'yes'), picker());
  expect('low and high, as the engine says them', /Low: .*1900 to 1710.*High: .*1900 to 2090/.test(q('[data-slot="case-number-said"]')?.textContent ?? ''), q('[data-slot="case-number-said"]')?.textContent);
  await picture('cases-4-which-number');
  await press('case-number-add');
  await until(() => !q('[data-slot="case-number"]'));
  own = await scheduleCases(id);
  const mine = own.levers.find((l) => l.name === 'EX1 rate');
  expect("it is a lever of that row alone, the page still every unit's rates", mine?.low_changes[0]?.where === 'unit: EX1' && mine.high_changes[0].to === '10' && q('[data-slot="across-shown"]')?.dataset.on === 'rates', mine);
  // Anywhere else on the page the right-click is the box's own.
  const plain = new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 5, clientY: 5 });
  q('[data-slot="schedule-card"] h2')?.dispatchEvent(plain);
  expect("off a number the right-click isn't taken", !plain.defaultPrevented);

  // The trucks, on their page, into a new case.
  showTrucksSheet('fleets');
  focusPart(id, 'trucks');
  const fleet = '[data-slot="schedule-card"] [data-number="trucks|0|trucks"]';
  await until(() => !!q(fleet));
  rightClick(q(fleet));
  await until(() => all('[data-slot="right-click-more"]').length > 0);
  const more = q('[data-slot="right-click-more"]');
  more?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, pointerType: 'mouse' }));
  more?.click();
  await until(() => !!menuLine('New case…'));
  menuLine('New case…')?.click();
  await until(() => picker().at === '0|trucks');
  await until(() => !!q('[data-slot="case-number-high"] input'));
  await type(q('[data-slot="case-number-high"] input'), '6');
  await type(q('[data-slot="case-number-case"] input'), 'Dig harder');
  expect('six more trucks, said before they are added', await until(() => picker().ready === 'yes' && /28 to 34/.test(q('[data-slot="case-number-said"]')?.textContent ?? '')), q('[data-slot="case-number-said"]')?.textContent);
  await press('case-number-add');
  await until(() => !q('[data-slot="case-number"]'));
  q<HTMLButtonElement>('[data-slot="scenario-tab"][data-part="cases"]')?.click();
  expect('the case is there, picked, on its sheet', await until(() => page().sheet === 'cases' && page().pick === 'Dig harder' && all('[data-slot="case-change"]').length === 1), { page: page(), look: casesLook() });

  // Two more changes from the page: a per cent on every rate, and another excavator like EX1.
  await press('case-add-change');
  await until(() => !!q('[data-slot="case-number-cell"][data-row="1"][data-column="rate"]'));
  q<HTMLButtonElement>('[data-slot="case-number-cell"][data-row="1"][data-column="rate"]')?.click();
  await until(() => all('[data-slot="case-number-place"]').length > 1);
  const place = all<HTMLButtonElement>('[data-slot="case-number-place"]').find((p) => p.dataset.where === 'process: Prestrip');
  expect('the rows it may be made to: that one, its unit, its process, all', !!place && place.dataset.rows === '3', all('[data-slot="case-number-place"]').map((p) => [p.dataset.where, p.dataset.rows]));
  place?.click();
  await until(() => picker().ready === 'yes' && /3 rows/.test(q('[data-slot="case-number-said"]')?.textContent ?? ''));
  await press('case-number-add');
  await until(() => all('[data-slot="case-change"]').length === 2);
  await press('case-add-change');
  await until(() => !!q('[data-slot="case-number-part"][data-part="equipment"]'));
  q<HTMLButtonElement>('[data-slot="case-number-part"][data-part="equipment"]')?.click();
  await until(() => !!q('[data-slot="case-number-like"][data-row="0"]'));
  q<HTMLButtonElement>('[data-slot="case-number-like"][data-row="0"]')?.click();
  await until(() => !!q('[data-slot="case-number-high"] input'));
  await type(q('[data-slot="case-number-high"] input'), 'EX4');
  expect('another like EX1 is said', await until(() => picker().ready === 'yes' && /EX4/.test(q('[data-slot="case-number-said"]')?.textContent ?? '')), { said: q('[data-slot="case-number-said"]')?.textContent, picker: picker() });
  await press('case-number-add');
  await until(() => all('[data-slot="case-change"]').length === 3);
  own = await settled();
  const made = own.cases[0];
  expect('three changes, each saying what it does as the engine does', made.changes.length === 3 && all('[data-slot="case-change"]').every((c, k) => c.dataset.said === made.said[k].said && !!c.dataset.said), made.said);

  // A second case, copied and its trucks fewer; then one that can't be made.
  await press('case-copy');
  await until(() => page().pick === 'Dig harder copy' && all('[data-slot="case-change"]').length === 3);
  await type(q('[data-slot="case-name"] input'), 'Fewer trucks');
  await until(() => page().pick === 'Fewer trucks');
  await type(q('[data-slot="case-change"][data-row="3"] input'), '-14');
  await until(() => /28 to 14/.test(q('[data-slot="case-change"][data-row="3"]')?.dataset.said ?? ''));
  const second = await run();
  own = second.own;
  results.cases_ms = second.ms;
  const cells = (name: string) => all(`[data-slot="cases-row"][data-case="${name}"] [data-measure]`).map((c) => [c.dataset.measure ?? '', c.dataset.value ?? '', c.dataset.apart ?? '']);
  const right = (name: string, r: ScheduleCasesView['base']) => {
    const got = cells(name);
    return got.length === 5 && got.every(([m, v]) => near(Number(v), (m === 'finish' ? r?.figures?.finish_hour : r?.measures?.[m as 'coal']) ?? Number.NaN));
  };
  expect("every case's figures are the engine's", right('', own.base) && own.cases.every((c) => right(c.name, c.run)), { base: cells(''), first: cells('Dig harder') });
  expect('how far apart, too', own.cases.every((c) => cells(c.name).every(([m, , d]) => near(Number(d), m === 'finish' ? (c.run?.measures?.later ?? Number.NaN) : (c.run?.measures?.[m as 'coal'] ?? Number.NaN) - (own.base?.measures?.[m as 'coal'] ?? Number.NaN)))));
  expect('the list says each by the measure picked, the tab how many', all('[data-slot="cases-list-row"]').length === 3 && all('[data-slot="cases-list-row"]').slice(1).every((r) => /sooner|later|no change/.test(r.dataset.said ?? '')) && mark() === '2', { list: all('[data-slot="cases-list-row"]').map((r) => r.dataset.said), mark: mark() });
  expect('with half the trucks it ends later than with more', (own.cases[1].run?.figures?.finish_hour ?? 0) > (own.cases[0].run?.figures?.finish_hour ?? 0));
  results.apart = Object.fromEntries(own.cases.map((c) => [c.name, Math.round((c.run?.measures?.later ?? 0) * 10) / 10]));
  // It opens with which comes first and how far (0149): the soonest finish of the engine's, and a bar a case to match.
  const soonest = [...own.cases].sort((a, b) => (a.run?.measures?.later ?? 0) - (b.run?.measures?.later ?? 0))[0];
  const opening = q('[data-slot="cases-lead"]')?.dataset.lead ?? '';
  expect('it opens with the case that finishes soonest, and a bar a case', opening.startsWith((soonest.run?.measures?.later ?? 0) < 0 ? `${soonest.name} finishes soonest, on ` : 'Base finishes soonest, on ') && all('[data-slot="cases-bar"]').length === 2 && own.cases.every((c) => near(Number(q(`[data-slot="cases-bar"][data-name="${c.name}"]`)?.dataset.value), c.run?.measures?.later ?? Number.NaN)), { opening, bars: all('[data-slot="cases-bar"]').map((b) => [b.dataset.name, b.dataset.value]) });
  await picture('cases-5-cases');

  // The case typed into the scenario by hand comes to what the case said.
  const copy = (await runCommand('schedule.copy', { schedule: id, name: 'By hand' })).record.outputs.find((o) => o.name === 'By hand')?.id ?? '';
  const byHand = {
    trucks: await table('Hand fleet', 'fleet,from,trucks,calendar,waste,coal\nUltra class,,34,Trucks,90,180\n'),
    rates: await table('Hand rates', 'unit,process,where,rate\nEX1,Prestrip,pit: North,2090\nEX2,Prestrip,pit: South,2090\nEX3,Prestrip,pit: South,1870\nDL1,Dragline,pit: North,3000\nDL2,Dragline,pit: South,3000\nLD1,Coal,pit: North,1300\nLD2,Coal,pit: South,1300\nEX4,Prestrip,pit: North,2090\n'),
    equipment: await table('Hand equipment', `unit,class,calendar\n${['EX1', 'EX2', 'EX3', 'DL1', 'DL2', 'LD1', 'LD2', 'EX4'].map((u) => `${u},${u.startsWith('EX') ? 'Excavator' : ''},Pit roster`).join('\n')}\n`),
  };
  await runCommand('schedule.set', { schedule: copy, parts: byHand });
  await runCommand('schedule.run_cases', { schedule: copy });
  const hand = (await scheduleCases(copy)).base;
  const cased = own.cases[0].run;
  expect('the case ends to the hour as the same changes typed in by hand', !!hand?.figures && near(hand.figures.finish_hour, cased?.figures?.finish_hour ?? Number.NaN) && near(hand.figures.waited, cased?.figures?.waited ?? Number.NaN) && near(hand.measures?.coal ?? Number.NaN, cased?.measures?.coal ?? 0), { hand: hand?.figures?.finish_hour, cased: cased?.figures?.finish_hour });
  await show(await projectSummary());
  pickSchedule(id);
  focusPart(id, 'cases');
  await settled();

  // The scenario changed: all of them out of date, and undone, up to date again.
  const setup = await scheduleSetup(id);
  const rates = setup.tables.find((t) => t.part === 'rates');
  await runCommand('table.set_rows', { table: rates?.id, columns: rates?.columns.map((c) => c.name), rows: rates?.rows.map((r, k) => (k === 0 ? [...r.slice(0, 3), '2000'] : r)) });
  await show(await projectSummary());
  own = await settled();
  expect('a rate of the scenario changed: every run is out of date, and what changed is said', own.to_run === own.runs && /Rates/.test(page().changed ?? '') && mark() === `${own.runs} to run` && all('[data-slot="cases-row"]').every((r) => r.dataset.old === 'yes'), { changed: page().changed, mark: mark() });
  await picture('cases-6-old');
  await show(await undo());
  own = await settled();
  expect('undone, they are up to date again', own.to_run === 0 && mark() === '2', { to_run: own.to_run, mark: mark() });

  // One that can't be made says why, and holds up no other.
  setCasesLook({ sheet: 'cases', pick: 'Fewer trucks' });
  await until(() => !!q('[data-slot="case-change"][data-row="3"] input'));
  await type(q('[data-slot="case-change"][data-row="3"] input'), '-40');
  expect("trucks below none can't be made, and it says so", await until(() => !!q('[data-slot="case-change"][data-row="3"]')?.dataset.refused), q('[data-slot="case-change"][data-row="3"]')?.dataset);
  own = (await run()).own;
  expect("it says it can't be run where its figures were; the other keeps its own", !!own.cases[1].run?.refused && q('[data-slot="cases-row"][data-case="Fewer trucks"]')?.textContent?.includes(own.cases[1].run.refused) === true && right('Dig harder', own.cases[0].run), own.cases[1].run?.refused);
  await picture('cases-7-refused');
  await press('case-remove');
  expect('taken out, one case left', await until(() => all('[data-slot="cases-row"]').length === 2), all('[data-slot="cases-row"]').map((r) => r.dataset.case));

  // Whole swaps (CL5): a case on another roster and another scenario's path, held to the scenario set up that way; then one
  // that digs from another reserves table, and Compare saying what it digs that this one hasn't.
  await table('Night roster', 'calendar,from,hours,availability,utilisation\nPit roster,2027-01-01,20,82,74\nTrucks,2027-01-01,20,85,80\n');
  const again = await table('Resurvey', reserves().replaceAll('North,N6,', 'North,N7,'));
  await runCommand('table.levels', { table: again, levels: [{ name: 'Pit' }, { name: 'Strip' }, { name: 'Block' }, { name: 'Seam' }] });
  const pathed = async (name: string) => {
    const to = (await runCommand('schedule.copy', { schedule: id, name })).record.outputs.find((o) => o.name === name)?.id ?? '';
    const paths = async () => (await scheduleSetup(to)).parts.find((p) => p.part === 'paths')?.id;
    if (!(await paths())) await runCommand('schedule.make_part', { schedule: to, part: 'paths' });
    const columns = (await scheduleSetup(to)).tables.find((t) => t.part === 'paths')?.columns.map((c) => c.name) ?? [];
    const lines: Record<string, string>[] = [{ unit: 'EX1', line: '1', process: 'Prestrip', place: 'pit: North' }, { unit: 'EX2', line: '1', process: 'Prestrip', place: 'strip: S4-S6' }, { unit: 'EX2', line: '2', process: 'Prestrip', place: 'pit: South' }];
    await runCommand('table.set_rows', { table: await paths(), columns, rows: lines.map((l) => columns.map((c) => l[c] ?? '')) });
    return to;
  };
  await pathed('Far end first');
  const swapped = await pathed('Set up by hand');
  await runCommand('schedule.set', { schedule: swapped, parts: { calendars: (await projectSummary()).objects.find((o) => o.name === 'Night roster')?.id } });
  await runCommand('schedule.run_cases', { schedule: swapped });
  const setUp = (await scheduleCases(swapped)).base;
  await show(await projectSummary());
  pickSchedule(id);
  focusPart(id, 'cases');
  await settled();
  const useAnother = async (part: string, unit: string, words: string) => {
    await press('case-add-change');
    await until(() => !!q('[data-slot="case-number-part"][data-part="swap"]'));
    q<HTMLButtonElement>('[data-slot="case-number-part"][data-part="swap"]')?.click();
    const box = `[data-slot="case-swap"][data-part="${part}"][data-unit="${unit}"] select`;
    const there = await until(() => !!q(box));
    const select = q<HTMLSelectElement>(box);
    if (select) {
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(select, words);
      select.dispatchEvent(new Event('change', { bubbles: true }));
    }
    const ready = await until(() => picker().ready === 'yes');
    const what = q('[data-slot="case-number-said"]')?.textContent ?? '';
    await picture(`cases-7-use-${part}`);
    await press('case-number-add');
    await until(() => !q('[data-slot="case-number"]'));
    return { there, ready, said: what };
  };
  const newCase = async (name: string) => {
    await press('cases-new');
    await until(() => all('[data-slot="case-change"]').length === 0 && !!q('[data-slot="case-name"] input'));
    await type(q('[data-slot="case-name"] input'), name);
    await until(() => page().pick === name);
  };
  await newCase('Nights');
  const roster = await useAnother('calendars', '', 'Night roster');
  expect('another roster is picked, and said', roster.ready && roster.said === 'Calendars: Night roster in place of Site calendar', roster);
  const far = await useAnother('paths', '', 'Far end first');
  expect('every path as another scenario has it', far.ready && /^Paths: every unit's from Far end first, 3 lines/.test(far.said), far);
  expect('both are in the case', await until(() => all('[data-slot="case-change"]').length === 2 && all('[data-slot="case-change"]').every((c) => !!c.dataset.said)), all('[data-slot="case-change"]').map((c) => c.dataset));
  await newCase('Survey');
  const survey = await useAnother('table', '', 'Resurvey');
  expect('another reserves table too', survey.ready && survey.said === 'Deposit: Resurvey in place of Reserves', survey);
  expect('a table only the new cases use puts no other out of date', (await settled()).to_run === 2 && !page().changed && mark() === '2 to run', { page: page(), mark: mark() });
  own = (await run()).own;
  const nights = own.cases.find((c) => c.name === 'Nights')?.run;
  expect('the case ends to the hour as the scenario set up that way', !!setUp?.figures && near(setUp.figures.finish_hour, nights?.figures?.finish_hour ?? Number.NaN) && near(setUp.figures.waited, nights?.figures?.waited ?? Number.NaN) && right('Nights', nights ?? null), { hand: setUp?.figures?.finish_hour, cased: nights?.figures?.finish_hour, base: own.base?.figures?.finish_hour });
  await picture('cases-7-swapped');
  setCasesLook({ sheet: 'compare', from: '', to: 'Survey' });
  expect('Compare says what the other table has that this one hasn\'t', await until(() => /^Survey digs 8 blocks Reserves hasn't/.test(q('[data-slot="compare-elsewhere"]')?.textContent ?? ''), 10_000), q('[data-slot="compare-pit"]')?.textContent);
  await picture('cases-7-compare-survey');
  setCasesLook({ sheet: 'cases', pick: 'Survey', from: '', to: '' });
  await until(() => page().pick === 'Survey');
  await press('case-remove');
  await until(() => all('[data-slot="cases-row"]').length === 3);
  setCasesLook({ pick: 'Nights' });
  await until(() => page().pick === 'Nights');
  await press('case-remove');
  await until(() => all('[data-slot="cases-row"]').length === 2);

  // Its coal blended (CL4): what a case makes and what that's worth, a price picked on the Blend page, and Compare filling in.
  setCasesLook({ sheet: 'cases', pick: '', measure: 'finish' });
  const judged = () => all<HTMLOptionElement>('[data-slot="cases-measure"] option').map((o) => o.value).join();
  expect('with no blend it has no product to be judged by', judged() === 'finish,coal,waste,ratio,waited', judged());
  const blend = {
    feed: await table('Feed', 'process\nCoal\n'),
    products: await table('Products', 'product,rank,quality,at most,least tonnes\nCoking,1,ash,10,\nThermal,2,ash,30,\n'),
    prices: await table('Prices', 'product,price\nCoking,180\nThermal,95\n'),
    washability: await table('Washability', 'Seam,density,mass,ash\nU,1.4,60,8\n,1.6,15,24\n,,25,60\n'),
  };
  await runCommand('schedule.set', { schedule: id, parts: blend, made_by: 'price' });
  await show(await projectSummary());
  own = await settled();
  expect('a blend given, they are out of date and judged by product and its worth too', own.blended && own.priced && own.to_run === own.runs && judged() === 'finish,coal,waste,ratio,waited,product,worth', { judged: judged(), to_run: own.to_run });
  const marked = await scheduleCaseNumbers(id);
  const blendParts = marked.filter((n) => ['products', 'prices'].includes(n.part)).map((n) => [n.part, n.numbers.map((c) => n.columns[c].toLowerCase()).sort().join(), NUMBER_COLUMNS[n.part].filter((c) => n.columns.some((x) => x.toLowerCase() === c)).sort().join()]);
  expect("the blend's numbers marked are the ones the engine offers", blendParts.length === 2 && blendParts.every(([, a, b]) => a === b), blendParts);
  showBlendSheet('prices');
  focusPart(id, 'blend');
  await until(() => !!q('[data-number="prices|1|price"] input'));
  rightClick(q('[data-number="prices|1|price"] input'));
  await until(() => !!menuLine('Add to a case'));
  expect('a price is right-clicked on the Blend page', !!menuLine('Make it a lever…'), all('[data-slot="right-click-line"]').map((l) => l.dataset.line));
  await picture('cases-8-price-menu');
  menuLine('Make it a lever…')?.click();
  expect('and picked as a lever, 10 % either way', await until(() => picker().at === '1|price' && picker().ready === 'yes' && /95 to 104\.5/.test(q('[data-slot="case-number-said"]')?.textContent ?? '')), { picker: picker(), said: q('[data-slot="case-number-said"]')?.textContent });
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  const caseTable = (await scheduleSetup(id)).parts.find((p) => p.part === 'cases')?.id;
  const changes = [
    ['Dig harder', 'Trucks', 'trucks', '', 'trucks', 'by', '6'],
    ['Dig harder', 'Tighter ash', 'products', 'product: Coking', 'at most', 'by', '-1'],
    ['Dearer thermal', 'Thermal price', 'prices', 'product: Thermal', 'price', 'by %', '120'],
    ["Can't be made", 'No ash', 'products', 'product: Coking', 'efficiency', 'to', '0'],
  ];
  await runCommand('table.set_rows', { table: caseTable, columns: ['case', 'change', 'part', 'where', 'column', 'how', 'to'], rows: changes });
  await show(await projectSummary());
  focusPart(id, 'cases');
  await until(() => !!q('[data-slot="cases-page"]'));
  setCasesLook({ sheet: 'cases', pick: 'Dearer thermal', measure: 'worth' });
  await settled();
  const blended = await run();
  own = blended.own;
  results.blended_ms = blended.ms;
  const cellOf = (name: string, key: string) => q(`[data-slot="cases-row"][data-case="${name}"] td[data-measure="${key}"]`);
  const agrees = (name: string, r: ScheduleCasesView['base']) => (['product', 'worth'] as const).every((k) => near(Number(cellOf(name, k)?.dataset.value), r?.measures?.[k] ?? Number.NaN));
  const [harder, dearer, not] = own.cases.map((c) => c.run);
  expect("each case's product and worth are the engine's", agrees('', own.base) && agrees('Dig harder', harder) && agrees('Dearer thermal', dearer), { base: own.base?.measures, harder: harder?.measures, dearer: dearer?.measures });
  expect('a dearer product is worth more and digs the same', (dearer?.measures?.worth ?? 0) > (own.base?.measures?.worth ?? 0) && dearer?.figures?.finish_hour === own.base?.figures?.finish_hour, dearer?.measures);
  expect("one that can't be blended still has its schedule, and says why", !!not?.figures?.not_blended && not.figures.finish_hour === own.base?.figures?.finish_hour && /can't be blended/.test(cellOf("Can't be made", 'product')?.textContent ?? ''), { said: not?.figures?.not_blended, cell: cellOf("Can't be made", 'product')?.textContent });
  await picture('cases-9-product');
  setCasesLook({ sheet: 'levers' });
  await settled();
  const byWorth = barsAgree(own, (r) => (r?.measures?.worth ?? Number.NaN) - (own.base?.measures?.worth ?? Number.NaN));
  expect('the levers by what the product is worth', byWorth.good && !own.ranked.worth?.length && /^None of these/.test(q('[data-slot="levers-lead"]')?.dataset.lead ?? '') && all('[data-slot="lever-bar"] rect[rx]').every((b) => b.getBoundingClientRect().width < 5), { byWorth, ranked: own.ranked.worth });
  const cost = (await scheduleSetup(id)).parts.find((p) => p.part === 'levers')?.id;
  await runCommand('table.set_rows', { table: cost, columns: ['lever', 'part', 'where', 'column', 'how', 'low', 'high'], rows: [['Coking price', 'prices', 'product: Coking', 'price', 'by %', '-10', '10'], ['Coking ash', 'products', 'product: Coking', 'at most', 'by', '-1', '1'], ['Coal rate', 'rates', 'process: Coal', 'rate', 'by %', '-10', '10']] });
  await show(await projectSummary());
  await settled();
  own = (await run()).own;
  const onBlend = barsAgree(own, (r) => (r?.measures?.worth ?? Number.NaN) - (own.base?.measures?.worth ?? Number.NaN));
  expect('a price and a limit move it, the most first', onBlend.good && onBlend.order[0] === 'Coking price' && own.ranked.worth?.join() === 'Coking price,Coking ash', { onBlend, ranked: own.ranked.worth });
  await picture('cases-10-worth');
  setCasesLook({ sheet: 'compare', from: '', to: 'Dig harder' });
  const comparing = () => q('[data-slot="compare"]')?.dataset ?? ({} as DOMStringMap);
  const states = new Set<string>();
  await until(() => {
    states.add(comparing().state ?? '');
    return comparing().state === 'done' && !!q('[data-slot="compare-lead"]');
  }, 60_000);
  const steps = all('[data-slot="bridge-row"]').map((r) => Number(r.dataset.to));
  expect('Compare fills in the product, and its bridge lands on the case', states.has('blending') && steps.length === 4 && near(steps[0], own.base?.measures?.worth ?? 0) && near(steps[3], harder?.measures?.worth ?? 0), { states: [...states], steps });
  const series = all<HTMLOptionElement>('[data-slot="compare-series"] option').map((o) => o.value);
  expect('by month it has what is made, each product and its worth', ['Product made', 'Product made: Coking', 'Product made: Thermal', 'Product worth'].every((n) => series.includes(n)), series);
  const monthly = q<HTMLSelectElement>('[data-slot="compare-series"]');
  if (monthly) {
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set?.call(monthly, 'Product worth');
    monthly.dispatchEvent(new Event('change', { bubbles: true }));
  }
  await picture('cases-11-compare');

  if (failed.length) results.failed = failed;
  results.checked = failed.length === 0;
  return results;
}
