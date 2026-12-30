// The rolling ramps on the pit as it plays (decision 0142): what each leaves standing in its own colour, and the way out
// trucks have from every block being dug, in Release logic by step and in Play by date. A live view: nothing is written
// and no solid is cut. The ground is asked for once and shown by the clock; the way out again as the clock moves.
import { Route } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { type RampGroundView, scheduleRampGround, scheduleWayOut } from '@/bridge';
import { cn } from 'cn';
import { NO_WAY_COLOUR, WAY_COLOUR } from '@/viewport/wayOutShape';
import { RAMP_COLOUR, RAMP_COAL_COLOUR } from '@/viewport/schedulePlay';
import { useWorkspace } from '@/workspace/context';
import { standingAt, standingWords, wayWords } from './rampWords';

const css = (hex: number) => `#${hex.toString(16).padStart(6, '0')}`;

/** Whether they're on show, kept from page to page. */
let shownWas = true;
/** The way out is asked for again at most this often as the clock runs (ms). */
const EVERY_MS = 200;

export interface Ramps {
  /** None: the schedule has no ramp. Unknown until it's asked. */
  state: 'unknown' | 'none' | 'working' | 'shown' | 'off';
  on: boolean;
  setOn: (on: boolean) => void;
  strips: string[];
  digging: number;
  noWay: number;
  legs: number;
  /** Where the clock was for what's drawn, and how long the last took to come (ms). */
  at: number;
  ms: number;
}

/**
 * Draws a schedule's ramps while `live`: by its release logic with the rules at `off` left out, or by its run or a case's
 * (`off` null). `key` changes with what they're worked out from; `clock` is the step or hour now.
 */
export function useRamps(schedule: string | null, by: { off: readonly number[] | null; of: string | null }, live: boolean, key: string, clock: () => number): Ramps {
  const { viewportNow } = useWorkspace();
  const [on, setOn] = useState(shownWas);
  shownWas = on;
  const [ground, setGround] = useState<RampGroundView | null | undefined>(undefined);
  const [now, setNow] = useState({ strips: [] as string[], digging: 0, noWay: 0, legs: 0, at: -1, ms: 0 });
  const read = useRef({ by, clock });
  read.current = { by, clock };

  useEffect(() => {
    if (!schedule || !live) return;
    let mine = true;
    void scheduleRampGround(schedule, read.current.by.off, read.current.by.of)
      .then((g) => mine && setGround(g))
      // What stops the dependencies being read is said on their own page.
      .catch(() => mine && setGround(null));
    return () => {
      mine = false;
    };
  }, [schedule, live, key]);

  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport || !schedule || !live || !on || !ground) return;
    let mine = true;
    viewport.showRamps(new Map(ground.ids.map((id, k) => [id, { from: ground.from[k], coal: ground.coal[k] }])));
    let asking = false;
    let since = 0;
    let last: number | null = null;
    const hook = (time: number) => {
      const at = read.current.clock();
      if (asking || at === last || time - since < EVERY_MS) return;
      asking = true;
      since = time;
      last = at;
      const { off, of } = read.current.by;
      void scheduleWayOut(schedule, off, of, at)
        .then((way) => {
          if (!mine) return;
          const legs = viewport.showWayOut(way);
          setNow({ strips: standingAt(ground.strips, at), digging: way?.digging.length ?? 0, noWay: way?.digging.filter((d) => !d[1]).length ?? 0, legs, at, ms: performance.now() - time });
        })
        .catch(() => mine && viewport.showWayOut(null))
        .finally(() => (asking = false));
    };
    viewport.beforeRender.add(hook);
    return () => {
      mine = false;
      viewport.beforeRender.delete(hook);
      viewport.showRamps(null);
      viewport.showWayOut(null);
      setNow((n) => ({ ...n, at: -1 }));
    };
  }, [viewportNow, schedule, live, on, ground]);

  const state = ground === undefined ? 'unknown' : ground === null ? 'none' : !on ? 'off' : now.at < 0 ? 'working' : 'shown';
  return { state, on, setOn, ...now };
}

export const RAMPS_TIP = 'What each rolling ramp leaves standing, and the way out trucks have from every block being dug: a live view, by the dependencies as they are now';

/** What the pit's ramps are at now, with a key to their colours. */
export function RampCaption({ ramps, className }: { ramps: Ramps; className?: string }) {
  const { state, strips, digging, noWay } = ramps;
  if (state !== 'shown' && state !== 'working') return null;
  const key = (colour: number, words: string) => (
    <span className="flex items-center gap-1 text-muted-foreground">
      <span className="inline-block size-2.5 rounded-sm" style={{ background: css(colour) }} />
      {words}
    </span>
  );
  return (
    <div className={cn('flex flex-wrap items-center gap-x-3 gap-y-0.5', className)} data-slot="ramp-caption" data-state={state} data-strips={strips.join(',')} data-digging={digging} data-no-way={noWay} data-legs={ramps.legs} data-at={ramps.at} data-ms={Math.round(ramps.ms)}>
      <Route className="size-3.5 text-muted-foreground" />
      {state === 'working' ? (
        <span className="text-muted-foreground">Finding the way out…</span>
      ) : (
        <span>
          {standingWords(strips)}; <span className={cn(noWay > 0 && 'font-semibold text-destructive')}>{wayWords(digging, noWay)}</span>
        </span>
      )}
      <span className="flex-1" />
      {key(RAMP_COLOUR, 'left standing as the ramp')}
      {key(RAMP_COAL_COLOUR, 'coal in it')}
      {key(WAY_COLOUR, 'way out')}
      {noWay > 0 && key(NO_WAY_COLOUR, 'no way out')}
    </div>
  );
}
