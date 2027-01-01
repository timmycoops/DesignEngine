import { useEffect, useState } from 'react';
import { type ScheduleResultsView, scheduleMeasures } from '@/bridge';
import { type MeasuresHeld, measuresShown } from './measureSums';
import { useReadAgain } from './scriptNames';

/**
 * The scheduled table's own measures on a run (decision 0156), or on a case's, by the periods shown: asked for once the run is
 * on the page, and again when the run, the table or anything a formula reads changes.
 */
export function useMeasures(view: ScheduleResultsView, what: string | undefined, of: string | null = null) {
  const [held, setHeld] = useState<MeasuresHeld | null>(null);
  const asked = `${view.id}|${of ?? ''}|${what ?? ''}`;
  const again = useReadAgain(true, null);
  useEffect(() => {
    if (!what) return;
    let live = true;
    void scheduleMeasures(view.id, what, of)
      .then((m) => live && setHeld({ of: asked, ...m }))
      .catch((e) => live && setHeld({ of: asked, measures: [], said: [`The table's measures can't be worked out: ${String(e)}`] }));
    return () => {
      live = false;
    };
  }, [view, asked, again]);
  return measuresShown(held, asked, view.measured);
}
