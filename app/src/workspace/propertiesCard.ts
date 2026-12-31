/**
 * Properties over the view (decision 0148): a card while something's picked, folded to a tag by its Fold button or by a tool
 * opening, and nothing with nothing picked. Docked, it's a panel at the side as before. Kept here, free of React, so the
 * layout, the card on the view and the tests read one answer.
 */
export type CardShown = 'none' | 'card' | 'tag';

export interface CardNow {
  /** Properties is at the side, in sight there: no card over the view. */
  atSide: boolean;
  /** A tool is open in the slot at the right. */
  tool: boolean;
  /** Folded by its button, kept as picks change. */
  folded: boolean;
  /** Opened from its tag over an open tool. */
  lookedAt: boolean;
}

/** What the view shows of what's picked. */
export function cardShown(picked: number, now: CardNow): CardShown {
  if (picked === 0 || now.atSide) return 'none';
  if (now.tool) return now.lookedAt ? 'card' : 'tag';
  return now.folded ? 'tag' : 'card';
}

let now: CardNow = { atSide: false, tool: false, folded: false, lookedAt: false };
const listeners = new Set<() => void>();
const say = (next: Partial<CardNow>) => {
  const after = { ...now, ...next };
  if ((Object.keys(after) as (keyof CardNow)[]).every((k) => after[k] === now[k])) return;
  now = after;
  for (const f of listeners) f();
};

export const cardNow = () => now;
export function onCard(f: () => void) {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
}

/** Said by the workspace as its layout changes. A tool opened folds the card to its tag; closed, the card is back whole. */
export const setCardRoom = (room: { atSide: boolean; tool: boolean }) => say(room.tool === now.tool ? room : { ...room, folded: false, lookedAt: false });
/** Folded to its tag, or opened from it. */
export const foldCard = () => say({ folded: true, lookedAt: false });
export const openCard = () => say(now.tool ? { lookedAt: true } : { folded: false });

let docker: ((dock: boolean) => void) | null = null;
/** The workspace's own hand on its layout, for the card's Dock and the panel's Undock. */
export const setDocker = (f: typeof docker) => {
  docker = f;
};
export const dockProperties = (dock: boolean) => docker?.(dock);
