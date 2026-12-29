import type { ObjectSummary } from '../bridge';

// What panels read off the whole list of objects, worked out once a list: the project store gives the same list while no
// object changes, and a large mine's has 140,000 in it, gone over again by every panel at each redraw otherwise.

const NONE: readonly ObjectSummary[] = [];

function once<T>(work: (objects: readonly ObjectSummary[]) => T): (objects: readonly ObjectSummary[] | undefined) => T {
  const kept = new WeakMap<readonly ObjectSummary[], { is: T }>();
  return (objects = NONE) => {
    let k = kept.get(objects);
    if (!k) kept.set(objects, (k = { is: work(objects) }));
    return k.is;
  };
}

/** Every object at its revision, in one word: what a panel reads the project again on. */
export const revisionsOf = once((objects) => objects.map((o) => `${o.id}:${o.revision}`).join(','));
/** Every object's id. */
export const idsOf = once((objects): ReadonlySet<string> => new Set(objects.map((o) => o.id)));
/** Every object's name, by its id. */
export const namesOf = once((objects): ReadonlyMap<string, string> => new Map(objects.map((o) => [o.id, o.name])));
