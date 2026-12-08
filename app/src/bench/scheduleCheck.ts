// `--schedule <project.zdp>`: a schedule's setup page driven as Tim would (0120, workstream 2b). A new project, a small
// reserves table imported (six strips of four blocks, seams U and L, scheduled waste and coal) and its levels set; then
// on the Tables tab's Schedule page: + New schedule of it; its processes typed in (Waste dig and Coal dig, each linked to
// its field); EX1 a PC5500 counted 2 doing Waste dig at 1,000 BCM/h and LD1 doing Coal dig at 500 t/h, made with New
// unit and their cards; the Site calendar filled a month at a time and a CSV read in (one date changed, one added); the
// dependencies' three rules counted, one switched off and on, a loop made and named in the check, then taken out; the
// groups (0122): blocks picked on the plan put in Area North, rows for South and Mining group every Area settings › n,
// the check counting them, the plan coloured by a grouping and the parameter columns offered in the lists; the
// check passing with capacity; Run schedule, its five tables on Results and the event log opened; then the project saved
// at the path given and opened again, the schedule still ready. With `--pictures <folder>`, the window at each stage.
// Prints counts and names only.
import type { DockviewApi } from 'dockview-react';
import { newProject, openProject, type ProjectSummary, runCommand, saveProject, scheduleSetup, scheduleTask, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { itemNow, openItem } from '../workspace/tablesSide';
import { showPanel } from '../workspace/Workspace';
import { ALL_SCHEDULES } from '../panels/SchedulePanel';
import { windowPicture } from './windowPicture';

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
/** What the page's last edit said, for a failure's detail. */
const saidNow = () => q('[data-slot="schedule-setup"] [data-slot="table-ribbon"] [data-slot="said-line"], [data-slot="schedule-setup"] [data-slot="table-ribbon"] [role="status"]')?.textContent ?? q('[data-slot="schedule-setup"] [data-slot="table-ribbon"]')?.textContent?.slice(0, 240);
const showCard = (name: string) => button(name, '[data-slot="schedule-setup"] [data-slot="table-ribbon-row"]')?.click();

const RESERVES = (() => {
  const lines = ['Strip,Block,Seam,Scheduled\\Waste\\volume (m3),Scheduled\\Coal\\tonnes (t)'];
  for (let s = 1; s <= 6; s++) for (let b = 1; b <= 4; b++) for (const [seam, waste, coal] of [['U', 300000, 40000], ['L', 180000, 52000]] as const) lines.push(`S${s},B${b},${seam},${waste},${coal}`);
  return `${lines.join('\n')}\n`;
})();
const CALENDAR_CSV = 'calendar,from,hours,availability,utilisation,count,note\nSite,2027-03-01,20,85,80,,Wet season\nSite,2028-01-01,24,90,85,,\n';

export async function checkSchedule(path: string, log: (line: string) => void, show: Show, dock: () => DockviewApi | null, viewport: Viewport | null = null) {
  const picture = viewport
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

  // The Schedule page: no schedules yet; + New schedule of the table.
  showPanel(api, 'case');
  openItem('schedule', ALL_SCHEDULES);
  const form = await until(() => q('[data-slot="schedule-new"]'));
  expect('the Schedule page lists none and offers New schedule', !!form && /No schedules yet/.test(q('[data-slot="schedule-list"]')?.textContent ?? ''));
  await type(form?.querySelector<HTMLInputElement>('input[aria-label="Its name"]') ?? null, 'Base');
  choose(form?.querySelector<HTMLSelectElement>('select[aria-label="The table it schedules"]') ?? null, table);
  await type(form?.querySelector<HTMLInputElement>('input[aria-label^="Its start"]') ?? null, '2027-01-01');
  await wait(200);
  q<HTMLButtonElement>('[data-slot="schedule-make"]')?.click();
  const made = await until(() => page());
  expect('Make it opens its page, a schedule of the table', made?.dataset.schedule === 'Base' && /a schedule of\s*Sample reserves · Strip › Block › Seam · 48 rows/.test(made?.textContent ?? ''), made?.querySelector('div')?.textContent);
  const refusing = await until(() => [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-check-line"]')].find((l) => l.dataset.refuses === 'yes'));
  expect('the check refuses at first, Run off', !!refusing && !!q<HTMLButtonElement>('[data-slot="schedule-run"]')?.disabled, refusing?.textContent);
  await picture?.('schedule-1-new');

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
    if (count) await type(await until(() => cardOf()?.querySelector<HTMLInputElement>('input[aria-label^="A factor on its hours"]')), count);
    if (count) await until(() => q(`[data-slot="schedule-unit"][data-unit="${unit}"]`)?.textContent?.includes(`×${count}`));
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
  showCard('Dependencies');
  const linksOf = () => [...(grid('dependencies')?.querySelectorAll<HTMLElement>('[data-slot="setup-row"]') ?? [])].map((r) => r.children[r.children.length - 2]?.textContent?.trim() ?? '');
  const three = await until(() => linksOf().join(',') === '48,24,0');
  expect('Dependencies: the three rules, 48, 24 and 0 links', !!three, { links: linksOf(), said: saidNow() });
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
  await type(await until(() => boxIn('dependencies', 'from of row 4')), 'seam: L');
  await until(() => boxIn('dependencies', 'from of row 4')?.value === 'seam: L' && !boxIn('dependencies', 'from of row 4')?.classList.contains('text-edited'));
  await wait(300);
  await type(await until(() => boxIn('dependencies', 'to of row 4')), 'seam: U');
  const depLine = () => q<HTMLElement>('[data-slot="schedule-check-line"][data-part="dependencies"]');
  const loop = await until(() => depLine()?.dataset.ok === 'no' && /make a loop/.test(depLine()?.textContent ?? '') && depLine());
  expect('a link from L back to U: the loop named in the check, Run off', !!loop && /down the stack/.test(loop?.textContent ?? '') && !!q<HTMLButtonElement>('[data-slot="schedule-run"]')?.disabled, { line: depLine()?.textContent?.slice(0, 160), said: saidNow() });
  await picture?.('schedule-5a-dependencies-loop');
  grid('dependencies')?.querySelectorAll<HTMLButtonElement>('[data-slot="setup-row-remove"]')[3]?.click();
  const fixed = await until(() => rowsIn('dependencies') === 3 && depLine()?.dataset.ok === 'yes');
  expect('the link taken out, the check passes the dependencies again', !!fixed, { line: depLine()?.textContent?.slice(0, 160), said: saidNow() });

  // Groups (0122, D2c): Area settings, a parameter table keyed by the grouping Area (North n 2 and a 2 day lag, South n 3
  // and 4 days). On the Groups card the plan has the 24 blocks as strips across and blocks down (the table has no solids);
  // a box over strips S1 to S3 picks 12 blocks, put in Area North in the fewest words (strip: S1-S3; block: B1-B4); a row
  // for South (the rest) and one for Mining group every Area settings › n, offered in the value's list. By hand: North's
  // three strips of four blocks in twos, South's in threes (B1-B3, B4): 12 mining groups on 48 leaves. The dependencies'
  // lag offers Area settings › lag_days.
  await show((await runCommand('parameters.save', { name: 'Area settings', csv: 'when Area,n (blocks),lag_days (days)\nNorth,2,2\nSouth,3,4\n' })).summary);
  showCard('Groups');
  const plan = await until(() => q<HTMLElement>('[data-slot="groups-plan"]'));
  expect('Groups: the plan has the 24 blocks as strips across, blocks down', plan?.dataset.blocks === '24' && plan?.dataset.inPlan === 'no' && rowsIn('groups') === 0, { blocks: plan?.dataset.blocks, inPlan: plan?.dataset.inPlan, rows: rowsIn('groups') });
  const canvas = await until(() => q<HTMLCanvasElement>('[data-slot="groups-canvas"]'));
  if (canvas) {
    const fit = JSON.parse(canvas.dataset.fit ?? '{}') as { ox: number; oy: number; k: number; x0: number; y1: number };
    const r = canvas.getBoundingClientRect();
    const at = (x: number, y: number) => ({ clientX: r.left + fit.ox + (x - fit.x0) * fit.k, clientY: r.top + fit.oy + (fit.y1 - y) * fit.k });
    const press = (type: string, p: { clientX: number; clientY: number }) => canvas.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 7, ...p }));
    press('pointerdown', at(0.5, -0.5));
    await wait(60);
    press('pointermove', at(2.5, -3.5));
    await wait(60);
    press('pointerup', at(2.5, -3.5));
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
  expect('the plan coloured by Mining group: 12 groups over 6 strips', !!byMining, q('[data-slot="groups-legend"]')?.textContent);
  await picture?.('schedule-5b-groups');
  showCard('Dependencies');
  const lagOffered = await until(() => [...(grid('dependencies')?.querySelectorAll('datalist option') ?? [])].some((o) => (o as HTMLOptionElement).value === 'Area settings › lag_days'));
  expect("the dependencies' lag offers Area settings › lag_days", !!lagOffered);

  // The check passes, with capacity; Run schedule; its five tables on Results, the event log opened.
  const ready = await until(() => page()?.dataset.ready === 'yes');
  const capacity = [...document.querySelectorAll('[data-slot="schedule-capacity"] .grid > span:first-child, [data-slot="schedule-capacity"] .grid > span')].length;
  expect('the check passes and says capacity for both processes', !!ready && capacity >= 6, { lines: [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-check-line"]')].map((l) => `${l.dataset.part}:${l.dataset.ok}`) });
  await picture?.('schedule-5-ready');
  q<HTMLButtonElement>('[data-slot="schedule-run"]')?.click();
  const resultButtons = await until(() => (document.querySelectorAll('[data-slot="schedule-result"]').length === 5 ? [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-result"]')] : null), 60_000);
  const said = page()?.querySelector('[data-slot="table-ribbon"]')?.textContent ?? '';
  expect('Run schedule: 96 tasks on 2 units, five tables on Results', !!resultButtons && /96 tasks on 2 units/.test(said), { said: said.match(/Base: [^.]*/)?.[0], tables: resultButtons?.map((b) => b.dataset.what) });
  await picture?.('schedule-6-results');

  // The Results tab (S2): a chart a process by month, every task a bar on its unit coloured by strip, each process equal
  // to the table's total, each unit's hours; the slider to the last month has all 48 leaves dug; bars by process.
  const body = await until(() => q('[data-slot="schedule-results"]'));
  const gantt = await until(() => q('[data-slot="schedule-gantt"]'));
  const bars = q('[data-slot="schedule-period-bars"]');
  expect('Results: 96 tasks on 2 units, a chart a process, the Gantt coloured by the six strips', body?.dataset.tasks === '96' && body?.dataset.units === '2' && bars?.dataset.processes === '2' && gantt?.dataset.tasks === '96' && gantt?.dataset.colours === '6', {
    tasks: body?.dataset.tasks,
    periods: bars?.dataset.periods,
    colours: gantt?.dataset.colours,
  });
  const did = [...document.querySelectorAll<HTMLElement>('[data-slot="schedule-did"]')].map((r) => `${r.dataset.process}:${r.dataset.agrees}`);
  expect('What it did: each process equal to the table', did.join(',') === 'Waste dig:yes,Coal dig:yes', did);
  const unitRows = document.querySelectorAll('[data-slot="schedule-unit-hours"]').length;
  expect("each unit's hours", unitRows === 2, unitRows);
  const slider = q<HTMLInputElement>('[data-slot="schedule-slider"]');
  if (slider) {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(slider, slider.max);
    slider.dispatchEvent(new Event('input', { bubbles: true }));
  }
  const allDug = await until(() => q('[data-slot="schedule-upto"]')?.dataset.dug === '48');
  expect('the slider at the last month: all 48 leaves dug', !!allDug, q('[data-slot="schedule-upto"]')?.textContent);
  await picture?.('schedule-6b-results-last-month');
  choose(q<HTMLSelectElement>('[data-slot="schedule-colour-by"]'), 'process');
  const byProcess = await until(() => q('[data-slot="schedule-gantt"]')?.dataset.colours === '2');
  expect('bars by process: two colours', !!byProcess, q('[data-slot="schedule-gantt"]')?.dataset.colours);
  // The page shows the schedule picked on the Schedule page: its id is the item in front.
  const base = itemNow().section === 'schedule' ? itemNow().id : null;
  const first = base ? await scheduleTask(base, 0).catch(() => null) : null;
  expect("a task's words on hover: the first at the start", first?.why === 'at the start' && first.words.length === 3, { why: first?.why, words: first?.words.length });

  resultButtons?.[0].click();
  const opened = await until(() => (itemNow().section === 'case' ? itemNow().id : null));
  expect('Event log opens its table in a tab of its own', !!opened);
  await picture?.('schedule-7-event-log');

  // Saved and opened again: the schedule there, still ready.
  const saved = await saveProject(path);
  const summary = await openProject(path);
  await show(summary);
  const again = summary.objects.find((o) => o.kind === 'schedule' && o.name === 'Base');
  const view = again ? await scheduleSetup(again.id) : null;
  expect('saved and opened again, the schedule is there and ready, its results listed', !!saved && !!view && view.ready && view.results.length === 5, { ready: view?.ready, results: view?.results.length });
  if (again) {
    showPanel(api, 'case');
    openItem('schedule', again.id);
    await until(() => page());
    await picture?.('schedule-8-reopened');
  }
  return { ...results, failures };
}
