/**
 * Where the view's one canvas sits (decision 0123): in Design's view panel, its home, or lent to the Schedule side's
 * stage while that side is in front, so the schedule plays in the same view, the same objects, the same camera. Lent, it
 * goes back home when the Schedule side gives it back. Kept free of React, so the panels and the bench can read it.
 */
let home: HTMLElement | null = null;
let lentTo: HTMLElement | null = null;
let canvas: HTMLElement | null = null;

/** Design's view panel mounted: the canvas sits there unless it's lent. Returns what puts it away as the panel goes. */
export function homeView(at: HTMLElement, host: HTMLElement): () => void {
  home = at;
  canvas = host;
  if (!lentTo) at.appendChild(host);
  return () => {
    if (home === at) home = null;
    if (host.parentElement === at) host.remove();
  };
}

/** The canvas into `at`, the Schedule side's stage, until it's given back. */
export function lendView(at: HTMLElement, host: HTMLElement): void {
  lentTo = at;
  canvas = host;
  at.appendChild(host);
}

/** The canvas back home from `at`; nothing if it isn't lent there. */
export function returnView(at: HTMLElement): void {
  if (lentTo !== at) return;
  lentTo = null;
  if (home && canvas) home.appendChild(canvas);
  else canvas?.remove();
}

/** Whether the canvas is lent out now. */
export const viewLent = (): boolean => !!lentTo;
