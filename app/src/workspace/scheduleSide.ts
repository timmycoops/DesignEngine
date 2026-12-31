/**
 * The Schedule side's pick (decision 0123): which schedule is in front, kept here rather than in its panel so the Tables
 * side, Find a command and the bench can open one, and the side shown with it. Kept free of React. Since 0130's tree
 * (S2) also the page shown (a part of the scenario on its tab, 0132, in its group, 0144, or a shared calendar or downtime), the last
 * tree, and the open scenario's check for the tabs' marks.
 */
import type { BlendState, CheckLineView, ScheduleResultsView, ScheduleTreeView } from '@/bridge';

let picked: string | null = null;
const listeners = new Set<() => void>();
/** Set by the workspace: puts the Schedule side in front. */
let showSchedule: (() => void) | null = null;

export const pickedSchedule = (): string | null => picked;

export function onPicked(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** A schedule in front on the Schedule side, or none (the list only). */
export function pickSchedule(id: string | null): void {
  if (id === picked) return;
  picked = id;
  // A shared input shown for one scenario goes back to the next one's settings.
  if (focus.kind === 'input') focus = { kind: 'part', part: 'settings' };
  tell();
}

const tell = () => {
  for (const listener of listeners) listener();
};

/**
 * The parts of a scenario, each shown on its tab's page (0130, S2; reporting periods and fields and the output, S4; the
 * play, decision 0132). Paths has no tab of its own since 0132: it opens Equipment's Across units.
 */
export type ScenarioPart = 'settings' | 'processes' | 'equipment' | 'rates' | 'dumps' | 'hauls' | 'trucks' | 'costs' | 'paths' | 'dependencies' | 'groups' | 'periods' | 'fields' | 'reports' | 'results' | 'cases' | 'blend' | 'play';
export const SCENARIO_PARTS: readonly ScenarioPart[] = ['settings', 'processes', 'equipment', 'rates', 'dumps', 'hauls', 'trucks', 'costs', 'paths', 'dependencies', 'groups', 'periods', 'fields', 'reports', 'results', 'cases', 'blend', 'play'];
export const PART_WORDS: Record<ScenarioPart, string> = {
  settings: 'Scenario',
  processes: 'Processes',
  equipment: 'Equipment',
  rates: 'Rates',
  dumps: 'Dumps',
  hauls: 'Hauls',
  trucks: 'Trucks',
  costs: 'Costs',
  paths: 'Paths',
  dependencies: 'Dependencies',
  groups: 'Groups',
  periods: 'Reporting periods',
  fields: 'Reporting fields',
  reports: 'Report',
  results: 'Output schedule',
  cases: 'Cases',
  blend: 'Blend',
  play: 'Play',
};

/**
 * The Schedule side's groups along the frame's first bar (decision 0144; Tim, 31 December): what's set up, how it's
 * hauled, what the run came to, and what to decide from it. A group opens its page last shown.
 */
export type ScheduleGroup = 'setup' | 'haulage' | 'results' | 'decide';
export const SCHEDULE_GROUPS: readonly { id: ScheduleGroup; words: string; tip: string }[] = [
  { id: 'setup', words: 'Set up', tip: 'What the scenario digs, with what, how fast and in what order' },
  { id: 'haulage', words: 'Haulage', tip: 'Where the waste goes, the roads it takes and the trucks that carry it' },
  { id: 'results', words: 'Results', tip: 'The run played on the pit, its output, what it cost and what its coal makes' },
  { id: 'decide', words: 'Decide', tip: 'Cases set against each other, and the reports made of the run' },
];

/**
 * The Schedule side's pages (decision 0132, decision 1), in their groups (0144): a page a part, each with its own groups
 * of tools on the row. Reports holds the periods, the fields and the reports (0138) as sheets; Equipment holds the paths.
 */
export type ScheduleTab = 'scenario' | 'processes' | 'equipment' | 'rates' | 'dumps' | 'hauls' | 'trucks' | 'costs' | 'dependencies' | 'groups' | 'reporting' | 'output' | 'cases' | 'blend' | 'play';
export const SCHEDULE_TABS: readonly { id: ScheduleTab; group: ScheduleGroup; words: string; parts: readonly ScenarioPart[]; tip: string }[] = [
  { id: 'scenario', group: 'setup', words: 'Scenario', parts: ['settings'], tip: 'What the scenario reads (its table, calendars, downtime, parameters, surface), when it starts, and the check before Run' },
  { id: 'processes', group: 'setup', words: 'Processes', parts: ['processes'], tip: 'What it does to the reserves: each process linked to the field it takes down' },
  { id: 'equipment', group: 'setup', words: 'Equipment', parts: ['equipment', 'paths'], tip: 'The units by class, each unit\'s path as numbered lines on the pit from above, its processes and specifications' },
  { id: 'rates', group: 'setup', words: 'Rates', parts: ['rates'], tip: 'How fast each unit or class does each process, an operating hour' },
  { id: 'dependencies', group: 'setup', words: 'Dependencies', parts: ['dependencies'], tip: 'The rules that release a task' },
  { id: 'groups', group: 'setup', words: 'Groups', parts: ['groups'], tip: 'Blocks gathered for rules and parameters' },
  { id: 'dumps', group: 'haulage', words: 'Dumps', parts: ['dumps'], tip: 'Where the waste goes, what opens each dump, the room there was month by month, and why a dump wasn\'t used' },
  { id: 'hauls', group: 'haulage', words: 'Hauls', parts: ['hauls'], tip: 'The way each load goes on the roads, how long its cycle takes and how far it is lifted, month by month, and the truck speeds behind it' },
  { id: 'trucks', group: 'haulage', words: 'Trucks', parts: ['trucks'], tip: 'How many trucks there are, how long a cycle takes, who loads them, and who waited for them' },
  { id: 'play', group: 'results', words: 'Play', parts: ['play'], tip: 'The run playing on the pit: the timeline under the view, the reports beside it' },
  { id: 'output', group: 'results', words: 'Output', parts: ['results'], tip: 'The run\'s output schedule: a row a process on a block, every report cut from it' },
  { id: 'costs', group: 'results', words: 'Costs', parts: ['costs'], tip: 'What the run cost by the rates typed: where the money goes, by dump and by month' },
  { id: 'blend', group: 'results', words: 'Blend', parts: ['blend'], tip: 'What products the coal the run dug makes, against their specs: the most its washability allows, what holds each back, and where every tonne went' },
  { id: 'cases', group: 'decide', words: 'Cases', parts: ['cases'], tip: 'What would change the schedule, and by how much: levers each tried low and high, and cases that put changes together' },
  { id: 'reporting', group: 'decide', words: 'Reports', parts: ['periods', 'fields', 'reports'], tip: 'The reporting periods the output is cut into, the fields each task carries, and the reports made of it' },
];
/** The tab a part is shown on. */
export const tabOfPart = (part: ScenarioPart): ScheduleTab => SCHEDULE_TABS.find((t) => t.parts.includes(part))?.id ?? 'scenario';

/** Reporting's sheet last shown, for its tab to go back to. */
let reportingAt: 'periods' | 'fields' | 'reports' = 'periods';
/** The part a tab opens: its first, or Reporting's sheet last shown. */
export const partOfTab = (tab: ScheduleTab): ScenarioPart => (tab === 'reporting' ? reportingAt : (SCHEDULE_TABS.find((t) => t.id === tab)?.parts[0] ?? 'settings'));

/** The group a tab is in, and the tab each group last showed, for the group to go back to. */
export const groupOfTab = (tab: ScheduleTab): ScheduleGroup => SCHEDULE_TABS.find((t) => t.id === tab)?.group ?? 'setup';
const tabAt = new Map<ScheduleGroup, ScheduleTab>();
/** The part a group opens: its page last shown, else its first. */
export const partOfGroup = (group: ScheduleGroup): ScenarioPart => partOfTab(tabAt.get(group) ?? SCHEDULE_TABS.find((t) => t.group === group)?.id ?? 'scenario');

/** A tab's mark (decision 0132, decision 1): a tick, how many to fix, a note that doesn't stop a run, or a few words. */
export interface TabMark {
  mark: 'ok' | 'fix' | 'note' | '';
  words: string;
  tip: string;
}
const NO_MARK: TabMark = { mark: '', words: '', tip: '' };

/** A group's mark from its pages' (0144): how many to fix on them all, so a fault on a page out of sight is still seen. */
export function groupMark(pages: readonly { words: string; mark: TabMark }[]): TabMark {
  const fix = pages.filter((p) => p.mark.mark === 'fix');
  if (fix.length === 0) return NO_MARK;
  return { mark: 'fix', words: String(fix.reduce((n, p) => n + (Number(p.mark.words) || 1), 0)), tip: fix.map((p) => `${p.words}: ${p.mark.tip}`).join('\n') };
}

/** The open scenario's blend, for its tab (0135, CB2): its state, whether it has products and a feed, and why it was refused. */
export interface BlendMark {
  id: string;
  state: BlendState;
  given: boolean;
  /** What a product being typed in still needs. */
  waiting?: string | null;
  refused: string | null;
}
let blend: BlendMark | null = null;
const blendListeners = new Set<() => void>();
export const blendNow = (): BlendMark | null => blend;
export function onBlend(listener: () => void): () => void {
  blendListeners.add(listener);
  return () => blendListeners.delete(listener);
}
export function publishBlend(next: BlendMark | null): void {
  blend = next;
  for (const listener of blendListeners) listener();
}

/** The open scenario's trucks, for their tab (0136, TH2): what has changed since its run, if anything has. */
export interface TrucksMark {
  id: string;
  old: string | null;
}
let trucks: TrucksMark | null = null;
const trucksListeners = new Set<() => void>();
export const trucksNow = (): TrucksMark | null => trucks;
export function onTrucks(listener: () => void): () => void {
  trucksListeners.add(listener);
  return () => trucksListeners.delete(listener);
}
export function publishTrucks(next: TrucksMark): void {
  if (trucks?.id === next.id && trucks.old === next.old) return;
  trucks = next;
  for (const listener of trucksListeners) listener();
}

/** The open scenario's run, for the Output tab (0138): each thing that has changed since it was made. */
export interface RunMark {
  id: string;
  changed: readonly string[];
}
let run: RunMark | null = null;
const runListeners = new Set<() => void>();
export const runNow = (): RunMark | null => run;
export function onRun(listener: () => void): () => void {
  runListeners.add(listener);
  return () => runListeners.delete(listener);
}
export function publishRun(next: RunMark): void {
  if (run?.id === next.id && run.changed.join('\n') === next.changed.join('\n')) return;
  run = next;
  for (const listener of runListeners) listener();
}

/** The open scenario's cases and levers, for their tab (0137, CL2): the runs they are, and how many aren't of what's set now. */
export interface CasesMark {
  id: string;
  cases: number;
  runs: number;
  toRun: number;
  changed: string | null;
}
let cases: CasesMark | null = null;
const casesListeners = new Set<() => void>();
export const casesNow = (): CasesMark | null => cases;
export function onCases(listener: () => void): () => void {
  casesListeners.add(listener);
  return () => casesListeners.delete(listener);
}
export function publishCases(next: CasesMark): void {
  if (cases && cases.id === next.id && cases.cases === next.cases && cases.runs === next.runs && cases.toRun === next.toRun && cases.changed === next.changed) return;
  cases = next;
  for (const listener of casesListeners) listener();
}

/** The mark a tab carries from the scenario's check, and for Reporting and Output from its run. */
export function tabMark(tab: ScheduleTab, lines: readonly CheckLineView[], results: ScheduleResultsView | null, ran: boolean, blend: BlendMark | null = null, trucks: TrucksMark | null = null, cases: CasesMark | null = null, run: RunMark | null = null): TabMark {
  if (tab === 'play') return NO_MARK;
  if (tab === 'cases') {
    if (!cases || cases.runs === 0) return NO_MARK;
    if (cases.toRun > 0) return { mark: 'note', words: `${cases.toRun} to run`, tip: cases.changed ? `${cases.changed}: Run cases` : 'Run cases brings them up to date' };
    return cases.cases > 0 ? { mark: '', words: String(cases.cases), tip: 'Its cases, as run' } : { mark: 'ok', words: '✓', tip: 'Its levers, as run' };
  }
  if (tab === 'blend') {
    if (!blend || !blend.given) return NO_MARK;
    if (blend.state.mode === 'off') return { mark: '', words: 'off', tip: 'Left out of this scenario' };
    if (blend.refused) return { mark: 'fix', words: '!', tip: blend.refused };
    if (ran && blend.waiting) return { mark: 'note', words: 'old', tip: blend.waiting };
    if (!ran || !blend.state.blended) return NO_MARK;
    return blend.state.changed ? { mark: 'note', words: 'old', tip: `${blend.state.changed}: Blend again` } : { mark: 'ok', words: '✓', tip: 'Blended as it is now' };
  }
  if (tab === 'output') {
    if (!ran) return { mark: '', words: 'not run', tip: 'Run writes it' };
    if (run?.changed.length) return { mark: 'note', words: 'old', tip: `${run.changed.join('\n')}\nRun it again` };
    if (!results) return NO_MARK;
    const end = new Date(Date.parse(`${results.start.slice(0, 10)}T00:00:00Z`) + results.end_hour * 3_600_000);
    return { mark: '', words: end.toLocaleDateString('en-AU', { month: 'short', year: 'numeric', timeZone: 'UTC' }), tip: `Done ${end.toLocaleDateString('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })}` };
  }
  if (tab === 'reporting') {
    if (!results) return NO_MARK;
    const said = [...(results.reporting_said ? [`${results.reporting_said}; the default used meanwhile`] : []), ...results.fields_said];
    if (said.length) return { mark: 'note', words: '!', tip: said.join('\n') };
    return { mark: '', words: results.fields.length ? String(results.fields.length) : '', tip: results.fields.map((f) => `${f.name}, by ${f.process}: ${f.rule}`).join('\n') };
  }
  const parts = SCHEDULE_TABS.find((t) => t.id === tab)?.parts ?? [];
  const mine = lines.filter((l) => {
    const p = partOfCheck(l);
    return p !== null && parts.includes(p);
  });
  if (mine.length === 0) return NO_MARK;
  const fix = mine.filter((l) => !l.ok && l.refuses);
  const note = mine.filter((l) => !l.ok && !l.refuses);
  if (fix.length) return { mark: 'fix', words: String(fix.length), tip: fix.map((l) => `${l.title}: ${l.said}`).join('\n') };
  if (note.length) return { mark: 'note', words: '!', tip: note.map((l) => `${l.title}: ${l.said}`).join('\n') };
  if ((tab === 'dumps' || tab === 'hauls') && ran && run?.changed.length) return { mark: 'note', words: 'old', tip: `${run.changed.join('\n')}\nRun it again` };
  if (tab === 'trucks' && ran && trucks?.old) return { mark: 'note', words: 'old', tip: `${trucks.old}: Run it again` };
  return { mark: 'ok', words: '✓', tip: mine.map((l) => l.title).join('\n') };
}

/** A shared input's role, as the tree lists it (0130, S2): each opens a page of its own (0132, decision 7; P3). */
export type InputRole = 'deposit' | 'dumps' | 'calendars' | 'downtime' | 'parameters' | 'surface' | 'washability';
/** What the page shows: a part of the scenario, or a shared input on a page of its own, read through a scenario. */
export type Focus = { kind: 'part'; part: ScenarioPart } | { kind: 'input'; role: InputRole; id: string };
let focus: Focus = { kind: 'part', part: 'settings' };
/** The setup part last shown, for the ribbon's Setup tab to go back to from the output schedule. */
let lastSetup: ScenarioPart = 'settings';
/** The group in front (0144): the page's, or while a shared input is shown the one it was opened from. */
let groupAt: ScheduleGroup = 'setup';
export const groupNow = (): ScheduleGroup => (focus.kind === 'part' ? groupOfTab(tabOfPart(focus.part)) : groupAt);
export const focusNow = (): Focus => focus;
export const lastSetupPart = (): ScenarioPart => lastSetup;

/** A part of a scenario on its tab's page, the scenario picked. */
export function focusPart(id: string | null, part: ScenarioPart): void {
  picked = id ?? picked;
  focus = { kind: 'part', part };
  if (part !== 'results' && part !== 'blend' && part !== 'play') lastSetup = part;
  if (part === 'periods' || part === 'fields' || part === 'reports') reportingAt = part;
  groupAt = groupNow();
  tabAt.set(groupAt, tabOfPart(part));
  tell();
}

/** A shared input on a page of its own, read through a scenario that reads it (`through`), else the one open. */
export function focusInput(role: InputRole, id: string, through: string | null): void {
  picked = through ?? picked;
  focus = { kind: 'input', role, id };
  tell();
}

/** The tree as last read, for the Settings part's "also read by". */
let tree: ScheduleTreeView | null = null;
const treeListeners = new Set<() => void>();
export const treeNow = (): ScheduleTreeView | null => tree;
export function onTree(listener: () => void): () => void {
  treeListeners.add(listener);
  return () => treeListeners.delete(listener);
}
export function publishTree(next: ScheduleTreeView): void {
  tree = next;
  for (const listener of treeListeners) listener();
}

/** The open scenario's check, as its setup page last read it: the tree's marks. */
let checked: { id: string; lines: readonly CheckLineView[] } | null = null;
const checkListeners = new Set<() => void>();
export const checkNow = () => checked;
export function onCheck(listener: () => void): () => void {
  checkListeners.add(listener);
  return () => checkListeners.delete(listener);
}
export function publishCheck(id: string, lines: readonly CheckLineView[]): void {
  checked = { id, lines };
  for (const listener of checkListeners) listener();
}

/** The part a check line marks: the setup's inputs, the table and its calendars, under Settings, the rest under their own part. */
export function partOfCheck(line: { part: string }): ScenarioPart | null {
  if (['schedule', 'table', 'calendars', 'downtime'].includes(line.part)) return 'settings';
  // The sorts are a sheet of the Groups page (0133).
  if (line.part === 'sorts') return 'groups';
  // The sets and the shared names are what the dependencies are written with (0134).
  if (line.part === 'sets' || line.part === 'names') return 'dependencies';
  // Where waste goes and what opens a dump are sheets of the Dumps page (0139, DH2).
  if (line.part === 'tips' || line.part === 'releases') return 'dumps';
  // The roads and how fast the trucks go on them are sheets of the Hauls page (0139, DH4).
  if (line.part === 'roads' || line.part === 'speeds') return 'hauls';
  // The cycle times are a sheet of the Trucks page (0136, TH2).
  if (line.part === 'cycles') return 'trucks';
  // What it's blended with is the Blend page's (0135).
  if (['products', 'prices', 'feed', 'plant', 'stockpiles', 'washability'].includes(line.part)) return 'blend';
  return (SCENARIO_PARTS as readonly string[]).includes(line.part) ? (line.part as ScenarioPart) : null;
}

/** The Schedule side in front with a schedule picked: how the Tables side, a table's bar or the bench open one. */
export function openSchedule(id: string | null): void {
  if (id) pickSchedule(id);
  showSchedule?.();
}

/** The workspace's way to put the Schedule side in front. */
export function setScheduleShower(show: (() => void) | null): void {
  showSchedule = show;
}

/** The parts a scenario owns (decision 0130, decision 1); the rest of its setup are inputs any scenario shares. */
export const OWNED_PARTS: readonly string[] = ['processes', 'rates', 'paths', 'equipment', 'dependencies', 'sets', 'names', 'groups', 'sorts', 'periods', 'fields', 'products', 'prices', 'feed', 'plant', 'stockpiles', 'trucks', 'cycles', 'tips', 'releases', 'roads', 'speeds', 'costs', 'levers', 'cases', 'reports'];

/** The scenario an object is the own of (a setup table or a run's table, 0130), if any. */
export function scheduleOwnerOf(o: { attributes: Record<string, unknown> }, objects: readonly { id: string; kind: string }[]): string | null {
  const owner = o.attributes?.owner;
  return typeof owner === 'string' && objects.some((x) => x.id === owner && x.kind === 'schedule') ? owner : null;
}
