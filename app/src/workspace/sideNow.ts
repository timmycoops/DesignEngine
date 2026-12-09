import type { Side } from '../tools.ts';

/**
 * The side of the app in front (decisions 0108, 0123), as the workspace last put it: for a panel to follow it, as the
 * Schedule side lends itself the view only while it's in front. Kept free of React.
 */
let side: Side = 'design';
const listeners = new Set<() => void>();

export const sideNow = (): Side => side;

export function onSideChange(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Said by the workspace as it puts a side on the layout. */
export function setSideNow(next: Side): void {
  if (next === side) return;
  side = next;
  for (const listener of listeners) listener();
}
