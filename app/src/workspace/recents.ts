/**
 * The projects opened or saved on this machine, newest first (decision 0147): what the start page and the project menu's
 * Open recent list. Kept on the machine by path, never in a project. Kept free of React, so the tests can read it.
 */
import { doneWords } from '../panels/format.ts';

const KEY = 'zd.recent.v1';
/** Where each project's side and Design group are remembered (`stage.ts`): the paths opened before this list was kept. */
const BEFORE = ['zd.side.v1', 'zd.ribbon.stage.v1'];
/** The most listed; the oldest go first. */
const MOST = 12;

export interface Recent {
  path: string;
  /** When it was last opened or saved here, milliseconds since 1970; null for one from before the list was kept. */
  opened: number | null;
}

type Read = Pick<Storage, 'getItem'>;
type Write = Pick<Storage, 'getItem' | 'setItem'>;

const samePath = (a: string, b: string) => a.replace(/\//g, '\\').toLowerCase() === b.replace(/\//g, '\\').toLowerCase();

function parsed(storage: Read, key: string): unknown[] | null {
  try {
    const stored: unknown = JSON.parse(storage.getItem(key) ?? 'null');
    return Array.isArray(stored) ? stored : null;
  } catch {
    return null;
  }
}

/** Those from before the list was kept, by the side and group remembered for each, the last used first. */
function fromBefore(storage: Read): Recent[] {
  const found: Recent[] = [];
  for (const key of BEFORE)
    for (const entry of [...(parsed(storage, key) ?? [])].reverse()) {
      const path = Array.isArray(entry) && typeof entry[0] === 'string' ? entry[0] : '';
      if (path && !found.some((r) => samePath(r.path, path))) found.push({ path, opened: null });
    }
  return found.slice(0, MOST);
}

export function recents(storage: Read = localStorage): Recent[] {
  const kept = parsed(storage, KEY);
  if (!kept) return fromBefore(storage);
  return kept.filter((r): r is Recent => typeof r === 'object' && r !== null && typeof (r as Recent).path === 'string' && ((r as Recent).opened === null || typeof (r as Recent).opened === 'number')).slice(0, MOST);
}

function keep(list: Recent[], storage: Write): void {
  try {
    storage.setItem(KEY, JSON.stringify(list.slice(0, MOST)));
  } catch {
    // Storage unavailable: it just isn't remembered.
  }
}

/** A project opened or saved here now: first on the list. */
export function rememberProject(path: string, now: number = Date.now(), storage: Write = localStorage): void {
  keep([{ path, opened: now }, ...recents(storage).filter((r) => !samePath(r.path, path))], storage);
}

/** One taken off the list; the project itself is left as it is. */
export function forgetProject(path: string, storage: Write = localStorage): void {
  keep(recents(storage).filter((r) => !samePath(r.path, path)), storage);
}

/** A project's name and the folder it's in, from its path. */
export function placeOf(path: string): { name: string; folder: string } {
  const at = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
  return { name: path.slice(at + 1).replace(/\.zdp(roj)?$/i, ''), folder: at < 0 ? '' : path.slice(0, at) };
}

/** When it was opened, in words: today and yesterday by name, then the date. */
export function openedWords(opened: number | null, now: Date = new Date()): string {
  if (opened === null) return 'Before this list';
  const at = new Date(opened);
  const time = at.toLocaleTimeString('en-AU', { hour: '2-digit', minute: '2-digit', hour12: false });
  if (at.toDateString() === now.toDateString()) return `Today ${time}`;
  if (at.toDateString() === new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1).toDateString()) return `Yesterday ${time}`;
  return doneWords(opened);
}

export const sizeWords = (bytes: number | null): string => (bytes === null ? 'Older folder' : bytes < 1e6 ? `${Math.max(1, Math.round(bytes / 1e3))} KB` : bytes < 1e9 ? `${(bytes / 1e6).toFixed(bytes < 1e7 ? 1 : 0)} MB` : `${(bytes / 1e9).toFixed(1)} GB`);
