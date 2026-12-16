import { useEffect, useState } from 'react';
import { namesSince } from '@/bridge';

/**
 * The names of objects a saved thing still names that are gone, "Factors (deleted since)", by id (decision 0059). Pass
 * only ids not in the project: nothing is asked when there are none. One the run log doesn't know is left out.
 */
export function useGoneNames(ids: string[]): ReadonlyMap<string, string> {
  const [names, setNames] = useState<ReadonlyMap<string, string>>(new Map());
  const key = ids.join(',');
  useEffect(() => {
    if (!key) return setNames(new Map());
    let live = true;
    const asked = key.split(',');
    void namesSince(asked)
      .then((found) => {
        if (live) setNames(new Map(asked.flatMap((id, i) => (found[i] ? [[id, found[i]] as const] : []))));
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [key]);
  return names;
}
