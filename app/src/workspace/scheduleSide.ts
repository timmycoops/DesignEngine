/**
 * The Schedule side's pick (decision 0123): which schedule is in front, kept here rather than in its panel so the Tables
 * side, Find a command and the bench can open one, and the side shown with it. Kept free of React. Since 0130's tree
 * (S2) also what the dock under the view shows (a part of the scenario, or a shared calendar or downtime), which
 * scenarios are opened out, the last tree, and the open scenario's check for the tree's marks.
 */
import type { CheckLineView, ScheduleTreeView } from '@/bridge';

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
  if (id) opened.add(id);
  tell();
}

const tell = () => {
  for (const listener of listeners) listener();
};

/** The parts of a scenario the tree lists and the dock shows (0130, S2; reporting periods and fields and the output, S4). */
export type ScenarioPart = 'settings' | 'processes' | 'equipment' | 'rates' | 'paths' | 'dependencies' | 'groups' | 'periods' | 'fields' | 'results';
export const SCENARIO_PARTS: readonly ScenarioPart[] = ['settings', 'processes', 'equipment', 'rates', 'paths', 'dependencies', 'groups', 'periods', 'fields', 'results'];
export const PART_WORDS: Record<ScenarioPart, string> = {
  settings: 'Settings',
  processes: 'Processes',
  equipment: 'Equipment',
  rates: 'Rates',
  paths: 'Paths',
  dependencies: 'Dependencies',
  groups: 'Groups',
  periods: 'Reporting periods',
  fields: 'Reporting fields',
  results: 'Output schedule',
};

/** What the dock shows: a part of the scenario picked, or a shared calendar or downtime table read through it. */
export type Focus = { kind: 'part'; part: ScenarioPart } | { kind: 'input'; role: 'calendars' | 'downtime'; id: string };
let focus: Focus = { kind: 'part', part: 'settings' };
/** The setup part last shown, for the ribbon's Setup tab to go back to from the output schedule. */
let lastSetup: ScenarioPart = 'settings';
export const focusNow = (): Focus => focus;
export const lastSetupPart = (): ScenarioPart => lastSetup;

/** A part of a scenario in the dock, the scenario picked and opened out in the tree. */
export function focusPart(id: string | null, part: ScenarioPart): void {
  picked = id ?? picked;
  if (picked) opened.add(picked);
  focus = { kind: 'part', part };
  if (part !== 'results') lastSetup = part;
  tell();
}

/** A shared calendar or downtime table in the dock, read through a scenario that reads it (`through`). */
export function focusInput(role: 'calendars' | 'downtime', id: string, through: string | null): void {
  picked = through ?? picked;
  focus = { kind: 'input', role, id };
  tell();
}

/** The scenarios opened out in the tree; the picked one always is. */
const opened = new Set<string>();
let openedAt = 0;
export const openedVersion = (): number => openedAt;
export const isOpened = (id: string): boolean => opened.has(id);
export function toggleOpened(id: string): void {
  if (opened.has(id)) opened.delete(id);
  else opened.add(id);
  openedAt++;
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

/** The tree part a check line marks: the setup's inputs and the table under Settings, the rest under their own part. */
export function partOfCheck(line: { part: string }): ScenarioPart | null {
  if (['schedule', 'table', 'calendars', 'downtime'].includes(line.part)) return 'settings';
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
export const OWNED_PARTS: readonly string[] = ['processes', 'rates', 'paths', 'equipment', 'dependencies', 'groups', 'periods', 'fields'];

/** The scenario an object is the own of (a setup table or a run's table, 0130), if any. */
export function scheduleOwnerOf(o: { attributes: Record<string, unknown> }, objects: readonly { id: string; kind: string }[]): string | null {
  const owner = o.attributes?.owner;
  return typeof owner === 'string' && objects.some((x) => x.id === owner && x.kind === 'schedule') ? owner : null;
}
