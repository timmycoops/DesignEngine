/**
 * The Schedule side's pick (decision 0123): which schedule is in front, kept here rather than in its panel so the Tables
 * side, Find a command and the bench can open one, and the side shown with it. Kept free of React.
 */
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
  for (const listener of listeners) listener();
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
export const OWNED_PARTS: readonly string[] = ['processes', 'rates', 'equipment', 'dependencies', 'groups'];

/** The scenario an object is the own of (a setup table or a run's table, 0130), if any. */
export function scheduleOwnerOf(o: { attributes: Record<string, unknown> }, objects: readonly { id: string; kind: string }[]): string | null {
  const owner = o.attributes?.owner;
  return typeof owner === 'string' && objects.some((x) => x.id === owner && x.kind === 'schedule') ? owner : null;
}
