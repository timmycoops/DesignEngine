import { type ReactNode, useContext, useRef, useSyncExternalStore } from 'react';
import { WorkspaceContext, type Workspace } from './context';
import { type Seen, seenNow } from './seen';
import { onSideChange, sideNow } from './sideNow';
import { onItem, poppedNow } from './tablesSide';

/**
 * Its panels follow the project only while they're in sight. Out of sight they stay in the page as they were left, edits
 * not saved with them, on the project as they last saw it: an edit made on another side is read once, when they're next
 * shown, and not after every change behind it (a large mine's tables take over a second to read, and what's on show
 * waited its turn after them). Work that must go on out of sight belongs outside it.
 */
export function WhileShown({ shown, children }: { shown: boolean; children: ReactNode }) {
  const now = useContext(WorkspaceContext);
  const seen = useRef<Seen<Workspace | null> | null>(null);
  seen.current = seenNow(seen.current, { value: now, session: now?.summary?.log.session ?? null }, shown);
  if (!seen.current) return null;
  return <WorkspaceContext.Provider value={seen.current.value}>{children}</WorkspaceContext.Provider>;
}

/** A panel of Design's docks: in sight while Design is in front. */
export function OnDesign({ children }: { children: ReactNode }) {
  return <WhileShown shown={useSyncExternalStore(onSideChange, sideNow) === 'design'}>{children}</WhileShown>;
}

/**
 * A tab of the Tables side: in sight while the side is in front or in a window of its own. A tab behind another there
 * follows too, so going between a table and the list of them never shows either as it was.
 */
export function OnTables({ children }: { children: ReactNode }) {
  const side = useSyncExternalStore(onSideChange, sideNow);
  const popped = useSyncExternalStore(onItem, poppedNow);
  return <WhileShown shown={popped || side === 'tables'}>{children}</WhileShown>;
}
