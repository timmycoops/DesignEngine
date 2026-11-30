import { useSyncExternalStore } from 'react';

/**
 * The library file (Recipe and library plan, decision 3): one `.zdlib` every project on this machine points at, set once
 * here and remembered on the machine, not in the project. With none set, the library is the project's own: the
 * dataflows and parameter tables no table owns.
 */
const KEY = 'zd.library.file.v1';
const listeners = new Set<() => void>();

let path: string | null = (() => {
  try {
    return localStorage.getItem(KEY) || null;
  } catch {
    return null;
  }
})();

/** The library file set on this machine, or none. */
export const libraryFile = (): string | null => path;

/** Points every project at a library file, or at none. */
export function setLibraryFile(to: string | null) {
  path = to && to.trim() ? to.trim() : null;
  try {
    if (path) localStorage.setItem(KEY, path);
    else localStorage.removeItem(KEY);
  } catch {
    // Storage unavailable: the file is set for this session only.
  }
  for (const f of listeners) f();
}

export function onLibraryFile(f: () => void): () => void {
  listeners.add(f);
  return () => listeners.delete(f);
}

/** The library file, kept current. */
export const useLibraryFile = () => useSyncExternalStore(onLibraryFile, libraryFile);

/** A path's last part, as the list shows the file. */
export const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
