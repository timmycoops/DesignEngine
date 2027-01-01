// The pit as a schedule leaves it, on the Schedule side's Play (decision 0123, SS6): Show's mined-out topography, on from
// the start where the scenario has a starting surface, and Period outlines, both live views and not layers; and Make, which
// saves either as ordinary objects on a layer through the engine's own commands, one undo each.
import { CalendarRange, Mountain, Route, Shapes, SquareDashed } from 'lucide-react';
import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import * as THREE from 'three/webgpu';
import { playDug, type ScheduleGround, scheduleGround, type ScheduleOutlines, scheduleOutlines, type ScheduleResultsView, scheduleStartingSurface } from '@/bridge';
import { ok, refused, type Said, Select } from '@/design-system/kit';
import { play, WHEN_RAMP } from '@/viewport/schedulePlay';
import type { Viewport } from '@/viewport/Viewport';
import { useWorkspace } from '@/workspace/context';
import { onDate, periodKind, setPeriodKind } from '@/workspace/scheduleDate';
import { alongRamp, dateWords, GROUND_PERIOD, namesWithRoom } from './minedOut';
import { type Ramps, RAMPS_TIP } from './ScheduleRamps';
import { PERIOD_WORDS, type PeriodKey, shownBy, tickedKeys } from './schedulePeriods';
import { RibbonButton, RibbonGroup, RibbonRow } from './TableRibbon';
import { periodWords } from './format';

/** What's on show and how Make makes it, kept as the scenario picked changes. */
const kept = { ground: true, outlines: false, as: 'grid' as 'grid' | 'surface' };
/** The last asked of the shell, kept so leaving Play and coming back asks nothing again. */
let groundAsked: { key: string; got: Promise<ScheduleGround | null> } | null = null;
let outlinesHeld: { key: string; got: ScheduleOutlines } | null = null;
let outlinesAsked = 0;

/** The mined-out topography of a run put in the view, not on show yet: at once where it's there already. False with none. */
export async function readyGround(viewport: Viewport, schedule: string, of: string | null, key: string): Promise<ScheduleGround | boolean> {
  if (viewport.groundKey === key) return true;
  if (groundAsked?.key !== key) groundAsked = { key, got: scheduleGround(schedule, of) };
  const asked = groundAsked;
  try {
    const got = await asked.got;
    // Another asked for since, or this one put there meanwhile.
    if (got && viewport.groundKey !== key) viewport.setGround({ key, surface: got.surface, data: got });
    return got ?? false;
  } finally {
    if (groundAsked === asked) groundAsked = null;
  }
}

const count = (n: number, one: string) => `${n.toLocaleString('en-AU')} ${one}${n === 1 ? '' : 's'}`;

export type Live = 'off' | 'working' | 'shown';
export interface LiveGround {
  /** The starting surface: undefined until it's read, null with none picked. */
  surface: string | null | undefined;
  ground: Live;
  outlines: Live;
  groundOn: boolean;
  outlinesOn: boolean;
  setGroundOn: (on: boolean) => void;
  setOutlinesOn: (on: boolean) => void;
  periods: ScheduleOutlines['periods'];
}

/** Draws them as asked while Play is in front, of the run or, with `of`, of that case of it. `basis` changes with the run and the solids it's drawn on. */
export function useLiveGround(results: ScheduleResultsView, of: string | null, basis: string, visible: boolean, say: (said: Said) => void): LiveGround {
  const { summary, viewportNow } = useWorkspace();
  const saying = useRef(say);
  saying.current = say;
  const schedule = results.id;
  const asked = useSyncExternalStore(onDate, periodKind);
  const kind = shownBy(results, asked)?.what ?? asked;
  const [groundOn, setGroundOn] = useState(kept.ground);
  const [outlinesOn, setOutlinesOn] = useState(kept.outlines);
  const [surface, setSurface] = useState<string | null | undefined>(undefined);
  const [ground, setGround] = useState<Live>('off');
  const [outlines, setOutlines] = useState<Live>('off');
  const [periods, setPeriods] = useState<ScheduleOutlines['periods']>([]);
  kept.ground = groundOn;
  kept.outlines = outlinesOn;

  // The shell told when each solid is dug, so a snap or a click passes over what's gone.
  useEffect(() => {
    void playDug(schedule, of).catch(() => undefined);
    return () => void playDug(null).catch(() => undefined);
  }, [schedule, of, basis]);

  const revision = summary?.objects.find((o) => o.id === schedule)?.revision;
  useEffect(() => {
    let live = true;
    void scheduleStartingSurface(schedule)
      .then((id) => live && setSurface(id))
      .catch(() => live && setSurface(null));
    return () => {
      live = false;
    };
  }, [schedule, revision]);
  const surfaceKey = surface ? summary?.objects.find((o) => o.id === surface)?.geometry_key : undefined;
  const groundKey = surfaceKey === undefined ? null : `${schedule}|${basis}|${surface}:${surfaceKey}`;

  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport || !visible || !groundOn || !groundKey) return;
    let live = true;
    const show = () => {
      viewport.showGround(true);
      setGround('shown');
    };
    if (viewport.groundKey === groundKey) show();
    else {
      setGround('working');
      if (groundAsked?.key !== groundKey) groundAsked = { key: groundKey, got: scheduleGround(schedule, of) };
      const asked = groundAsked;
      void asked.got
        .then((g) => {
          if (groundAsked === asked) groundAsked = null;
          if (!live) return;
          if (!g) return setGround('off');
          viewport.setGround({ key: groundKey, surface: g.surface, data: g });
          show();
          if (g.said.length > 0) saying.current(ok(`Mined-out topography from ${g.name}: ${g.said.join('; ')}`));
        })
        .catch((e) => {
          if (groundAsked === asked) groundAsked = null;
          if (!live) return;
          setGround('off');
          saying.current(refused(String(e)));
        });
    }
    return () => {
      live = false;
      viewport.showGround(false);
      setGround('off');
    };
  }, [visible, groundOn, groundKey, schedule, viewportNow]);

  const outlinesKey = `${schedule}|${basis}|${kind}`;
  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport || !visible || !outlinesOn) return;
    let live = true;
    const mine = ++outlinesAsked;
    const show = (got: ScheduleOutlines) => {
      if (viewport.outlinesKey !== outlinesKey) {
        const end = Math.max(results.end_hour, 1e-6);
        viewport.setOutlines({ key: outlinesKey, positions: got.positions, periods: got.periods.map((p) => ({ end: p.end, colour: alongRamp(WHEN_RAMP, p.end / end), count: p.count })) });
      }
      setPeriods(got.periods);
      setOutlines('shown');
    };
    const ask = async () => {
      // One stopped by an ask before this one gives nothing: asked once more.
      const got = (await scheduleOutlines(schedule, GROUND_PERIOD[kind], of)) ?? (live ? await scheduleOutlines(schedule, GROUND_PERIOD[kind], of) : null);
      if (!live) return;
      if (!got) return setOutlines('off');
      outlinesHeld = { key: outlinesKey, got };
      show(got);
      saying.current(ok([`Outlined what was dug in ${count(got.periods.length, PERIOD_WORDS[kind].toLowerCase())}, each on show from its period's end`, ...got.said].join('; ')));
    };
    if (outlinesHeld?.key === outlinesKey) show(outlinesHeld.got);
    else {
      setOutlines('working');
      void ask().catch((e) => {
        if (!live) return;
        setOutlines('off');
        saying.current(refused(String(e)));
      });
    }
    const hook = () => viewport.outlinesTo(play.now.value as number);
    viewport.beforeRender.add(hook);
    return () => {
      live = false;
      viewport.beforeRender.delete(hook);
      viewport.outlinesTo(null);
      setOutlines('off');
      setPeriods([]);
      // Turned off, not asked again in another kind of period: what's still being worked out is stopped.
      setTimeout(() => mine === outlinesAsked && void scheduleOutlines(schedule, null).catch(() => undefined));
    };
  }, [visible, outlinesOn, outlinesKey, kind, schedule, results.end_hour, viewportNow]);

  return { surface, ground, outlines, groundOn, outlinesOn, setGroundOn, setOutlinesOn, periods };
}

/** Show: the mined-out topography, the period outlines, and the rolling ramps where the scenario has any. */
export function ShowGroup({ live, ramps, say }: { live: LiveGround; ramps: Ramps; say: (said: Said) => void }) {
  const none = live.surface === null;
  return (
    <RibbonGroup name="Show" slot="schedule-show-group">
      <RibbonRow>
        <RibbonButton
          icon={<Mountain />}
          pressed={live.groundOn && !none}
          onClick={() => (none ? say(refused('No starting surface to dig out of: pick one under Settings')) : live.setGroundOn(!live.groundOn))}
          title={none ? 'The mined-out topography needs a starting surface: pick one under Settings' : "The mined-out topography: the starting surface dug down to each block's floor as its digging starts. A live view, saved by Make"}
          badge={live.ground === 'working' ? '…' : undefined}
          slot="show-ground"
        >
          Mined-out
        </RibbonButton>
        <RibbonButton icon={<SquareDashed />} pressed={live.outlinesOn} onClick={() => live.setOutlinesOn(!live.outlinesOn)} title="Period outlines: what was dug in each period, outlined from the period's end, early blue to late red. A live view, saved by Make" badge={live.outlines === 'working' ? '…' : undefined} slot="show-outlines">
          Outlines
        </RibbonButton>
        {ramps.state !== 'none' && ramps.state !== 'unknown' && (
          <RibbonButton icon={<Route />} pressed={ramps.on} onClick={() => ramps.setOn(!ramps.on)} title={RAMPS_TIP} badge={ramps.state === 'working' ? '…' : undefined} slot="show-ramps">
            Ramps
          </RibbonButton>
        )}
      </RibbonRow>
    </RibbonGroup>
  );
}

/** Periods, which the outlines, the reports and Make go by; then Make. */
export function MakeGroups({ results, of, live, say }: { results: ScheduleResultsView; of: string | null; live: LiveGround; say: (said: Said) => void }) {
  const { summary, runRecord, setLayerVisible } = useWorkspace();
  const asked = useSyncExternalStore(onDate, periodKind);
  const kind = shownBy(results, asked)?.what ?? asked;
  const [as, setAs] = useState(kept.as);
  const [making, setMaking] = useState(false);
  kept.as = as;
  const each = PERIOD_WORDS[kind].toLowerCase();
  const make = async (command: string, layer: string, params: Record<string, unknown>) => {
    if (live.surface === null && command === 'schedule.surface_at') return say(refused('No starting surface to dig out of: pick one under Settings'));
    const had = new Set(summary?.layers.map((l) => l.name));
    setMaking(true);
    const outcome = await runRecord(command, { schedule: results.id, layer, ...params }).finally(() => setMaking(false));
    if (outcome.error) return say(refused(outcome.error));
    // A layer it made is left off on this side, where it would lie over the play.
    const made = had.has(layer) ? undefined : outcome.summary?.layers.find((l) => l.name === layer);
    if (made) setLayerVisible(made.id, false);
    say(ok([outcome.record?.messages?.join('; ') || 'Made', `on the layer ${layer}${made ? ', off here and on show on Design' : ''}`, 'one undo takes it back'].join('; ')));
  };
  const surfaces = 'Mined-out topography';
  return (
    <>
      <RibbonGroup name="Periods" slot="schedule-periods-group">
        <RibbonRow>
          <Select className="h-7 w-32 self-center" aria-label="The periods the outlines, the reports and Make go by" title="The periods the outlines, the reports and Make go by" value={kind} onChange={(e) => setPeriodKind(e.target.value as PeriodKey)} data-slot="play-periods">
            {tickedKeys(results).map((k) => (
              <option key={k} value={k}>
                {PERIOD_WORDS[k]}
              </option>
            ))}
          </Select>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Make" slot="schedule-make-group">
        <RibbonRow>
          {of !== null && <span className="max-w-32 self-center text-muted-foreground" data-slot="make-of-case">Make {of} a scenario to save these.</span>}
          <RibbonButton icon={<Mountain />} disabled={making || of !== null} onClick={() => void make('schedule.surface_at', surfaces, { at: dateWords(results.start, play.now.value as number), output: as })} title="Saves the mined-out topography at the date, on its layer. A block part dug is left standing whole" slot="make-surface-now">
            Surface now
          </RibbonButton>
          <RibbonButton icon={<CalendarRange />} disabled={making || of !== null} onClick={() => void make('schedule.surface_at', surfaces, { every: GROUND_PERIOD[kind], output: as })} title={`Saves the mined-out topography at the end of each ${each}, on its layer`} slot="make-surface-each">
            Each period
          </RibbonButton>
          <RibbonButton icon={<Shapes />} disabled={making || of !== null} onClick={() => void make('schedule.period_polygons', 'Period polygons', { every: GROUND_PERIOD[kind] })} title={`Saves what was dug in each ${each} as closed strings, its period and units on each`} slot="make-polygons">
            Polygons
          </RibbonButton>
          <Select className="h-7 w-24 self-center" aria-label="Surfaces as a grid or exact" title="Surfaces as a grid (quick) or exact (every block's own floor and walls, slower)" value={as} onChange={(e) => setAs(e.target.value as 'grid' | 'surface')} data-slot="make-as">
            <option value="grid">as a grid</option>
            <option value="surface">exact</option>
          </Select>
        </RibbonRow>
      </RibbonGroup>
    </>
  );
}

/** The most period names on show at once. */
const MOST_NAMES = 40;

/** The names of the periods outlined by now, each at the middle of its largest part, the latest first where there's no room
 * for them all. Moved each frame without React, as the pins are. */
export function PeriodNames({ periods, into }: { periods: ScheduleOutlines['periods']; into: HTMLDivElement }) {
  const { viewportNow } = useWorkspace();
  const refs = useRef<(HTMLDivElement | null)[]>([]);
  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport) return;
    const point = new THREE.Vector3();
    const hook = () => {
      const box = into.getBoundingClientRect();
      const now = play.now.value as number;
      const at = periods.map((p) => {
        if (p.end > now + 1e-6) return null;
        const c = viewport.clientOf(point.set(...p.middle));
        return c.off || c.x < box.left || c.x > box.right || c.y < box.top || c.y > box.bottom ? null : { x: c.x - box.left, y: c.y - box.top };
      });
      const shown = namesWithRoom(at, MOST_NAMES);
      refs.current.forEach((name, k) => {
        if (!name) return;
        const p = shown[k];
        const display = p === undefined ? 'none' : '';
        if (name.style.display !== display) name.style.display = display;
        if (p === undefined) return;
        const words = periodWords(periods[p].label);
        if (name.textContent !== words) name.textContent = words;
        name.style.transform = `translate(${Math.round(at[p]!.x)}px, ${Math.round(at[p]!.y)}px) translate(-50%, -50%)`;
      });
    };
    viewport.beforeRender.add(hook);
    return () => {
      viewport.beforeRender.delete(hook);
    };
  }, [viewportNow, periods, into]);
  return (
    <>
      {Array.from({ length: Math.min(MOST_NAMES, periods.length) }, (_, k) => (
        <div
          key={k}
          ref={(el) => {
            refs.current[k] = el;
          }}
          className="absolute left-0 top-0 rounded bg-background/80 px-1 text-xs font-semibold whitespace-nowrap text-foreground"
          style={{ display: 'none' }}
          data-slot="period-name"
        />
      ))}
    </>
  );
}
