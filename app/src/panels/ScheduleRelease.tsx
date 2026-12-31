// The release logic of a scenario (decision 0134): every dependency read together and played on the pit before any
// equipment. Each step does everything released, then sees what that lets go. The side asks for it and plays it
// (`useRelease`), the Dependencies page says what each line adds and what a picked block waits for (`ReleasePanel`), and
// the clock runs over the pit (`ReleaseClock`). A line is left out here to see what the pit does without it: nothing is
// written until it's switched off in the table.
import { Focus, Pause, Play, Route, SkipBack, StepBack, StepForward } from 'lucide-react';
import { createContext, type ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import * as THREE from 'three/webgpu';
import { type ReleaseView, type ReleaseWhyView, scheduleRelease, scheduleReleaseWhy } from '@/bridge';
import { Check, PanelButton, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { play, PLAY_LOOKS, setPlayLook, setPlaySpeed, WHEN_RAMP } from '@/viewport/schedulePlay';
import { useWorkspace } from '@/workspace/context';
import { useNameFills } from './ColourThis';
import { inView } from './colourSums';
import { numbered } from './format';
import { RampCaption, RAMPS_TIP, useRamps } from './ScheduleRamps';
import { doneBefore, lineAdds, lineGaps, placesOf, standing, stepBars } from './releaseSteps';

const n = (x: number) => x.toLocaleString('en-AU');

/** How fast it plays, in steps a second. */
const SPEEDS = [
  { id: 'whole', label: 'the whole logic in 40 seconds', each: (steps: number) => Math.max(1, steps / 40) },
  { id: 'ten', label: '10 steps a second', each: () => 10 },
  { id: 'three', label: '3 steps a second', each: () => 3 },
  { id: 'one', label: 'a step a second', each: () => 1 },
];

/** Where the clock is, in steps: set each frame, told to what shows it ten times a second and on every move. */
class StepClock {
  at = 0;
  running = false;
  private listeners = new Set<() => void>();
  private told = 0;
  on = (f: () => void) => {
    this.listeners.add(f);
    return () => {
      this.listeners.delete(f);
    };
  };
  now = () => this.told;
  tell() {
    this.told = this.at;
    for (const f of this.listeners) f();
  }
}

export interface Release {
  view: ReleaseView | null;
  /** The steps with every line on, to say what leaving one out does. */
  stepsAll: number | null;
  /** The lines left out, by their place in the list. */
  off: readonly number[];
  setOff: (off: readonly number[]) => void;
  busy: boolean;
  error: string | null;
  /** How long the last answer took to come, and to reach the view (ms). */
  took: { ask: number; show: number };
  clock: StepClock;
  /** The table's solids, each one's leaf, and the layers they're on. */
  solids: { ids: readonly string[]; leaf: Uint32Array } | null;
  layers: readonly string[];
}

const NO_NAMES: readonly string[] = [];

export const ReleaseContext = createContext<Release | null>(null);

/**
 * Asks for a scenario's release logic while `on` and plays it on the solids: again as the project changes or a line is
 * left out. The solids are sent once, and their layers and shaders readied once; after that only the steps change.
 * `drawnKey` is what the drawn solids are, so a layer put on show or drawn again is readied again.
 */
export function useRelease(schedule: string | null, on: boolean, drawnKey: string): Release {
  const { summary, viewportNow, viewSettled } = useWorkspace();
  const [off, setOff] = useState<readonly number[]>([]);
  const [view, setView] = useState<ReleaseView | null>(null);
  const [all, setAll] = useState<{ generation: number; steps: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [took, setTook] = useState({ ask: 0, show: 0 });
  const [clock] = useState(() => new StepClock());
  const solids = useRef<{ generation: number; ids: string[]; leaf: Uint32Array; leafOf: Map<string, number>; layers: string[] } | null>(null);
  const shown = useRef<string | null>(null);
  const rules = useRef('');
  const revision = summary?.objects;

  // Another scenario starts again from its own lines, at the first step.
  useEffect(() => {
    setOff([]);
    setView(null);
    setAll(null);
    solids.current = null;
    rules.current = '';
    clock.at = 0;
    clock.running = false;
    clock.tell();
  }, [schedule, clock]);

  useEffect(() => {
    if (!on || !schedule) return;
    let live = true;
    setBusy(true);
    const asked = performance.now();
    void Promise.all([scheduleRelease(schedule, off, solids.current?.generation ?? null), viewSettled()])
      .then(([v]) => {
        const viewport = viewportNow();
        if (!live || !viewport) return;
        const got = performance.now();
        // The lines changed under the ones left out: their places may be other lines' now, so all are read again.
        const now = v.lines.map((l) => `${l.name}|${l.says}|${l.on}`).join('\n');
        const was = rules.current;
        rules.current = now;
        if (off.length > 0 && was !== now) return setOff([]);
        if (v.ids) solids.current = { generation: v.generation, ids: v.ids, leaf: v.leaf, leafOf: new Map(v.ids.map((id, k) => [id, v.leaf[k]])), layers: v.layers };
        const leafOf = solids.current?.leafOf ?? new Map<string, number>();
        play.end.value = Math.max(1, v.steps);
        // Released on step s, done as step s + 1 comes.
        const tasksOf = (id: string) => {
          const l = leafOf.get(id);
          if (l === undefined) return undefined;
          const tasks = [];
          for (let k = v.leaf_from[l]; k < v.leaf_from[l + 1]; k++) tasks.push({ start: v.step[k], finish: v.step[k] + 1, unit: v.process[k] });
          return { tasks };
        };
        if (shown.current === drawnKey && viewport.isPlaying) viewport.retimePlay(tasksOf);
        else {
          viewport.startPlay(tasksOf, true);
          shown.current = drawnKey;
        }
        clock.at = Math.min(clock.at, v.steps);
        clock.tell();
        setView(v);
        if (off.length === 0) setAll({ generation: v.generation, steps: v.steps });
        setError(null);
        setBusy(false);
        setTook({ ask: got - asked, show: performance.now() - got });
      })
      .catch((e) => {
        if (!live) return;
        if (off.length > 0) return setOff([]);
        setError(String(e));
        setView(null);
        setBusy(false);
        viewportNow()?.stopPlay();
        shown.current = null;
      });
    return () => {
      live = false;
    };
  }, [on, schedule, off, revision, drawnKey, viewportNow, viewSettled, clock]);

  // The look while it plays: what's released in its process's colour, the rest grey, what's done gone. Put back on leaving.
  useEffect(() => {
    if (!on) return;
    setPlayLook({ ...PLAY_LOOKS.mining, ahead: 'grey', part: 'colour', onlyUnit: null });
    play.glow.value = 0;
    return () => {
      clock.running = false;
      viewportNow()?.stopPlay();
      shown.current = null;
      setPlayLook(PLAY_LOOKS.mining);
    };
  }, [on, viewportNow, clock]);

  // Each process in its legend's colour (decision 0140).
  const fills = useNameFills(on ? 'Process' : null, view?.processes ?? NO_NAMES);
  useEffect(() => {
    if (on && view) viewportNow()?.colourPlay(fills.map(inView));
  }, [on, view, fills, viewportNow]);

  // Every line's steps, while they're of the project as it is.
  const stepsAll = all && all.generation === view?.generation ? all.steps : null;
  return useMemo(() => ({ view, stepsAll, off, setOff, busy, error, took, clock, solids: solids.current, layers: solids.current?.layers ?? [] }), [view, stepsAll, off, busy, error, took, clock]);
}

/** The Dependencies page's Release logic sheet: where the step stands, what each line adds, and the picked block. */
export function ReleasePanel({ onSwitchOff }: { onSwitchOff: ((rows: number[]) => Promise<boolean>) | null }) {
  const release = useContext(ReleaseContext);
  const { selected } = useWorkspace();
  const now = useSyncExternalStore(release?.clock.on ?? noClock, release?.clock.now ?? zero);
  const [why, setWhy] = useState<ReleaseWhyView[]>([]);
  const view = release?.view ?? null;
  const off = release?.off ?? NONE;
  const fills = useNameFills('Process', view?.processes ?? NO_NAMES);
  const schedule = useContext(ReleaseOf);
  useEffect(() => {
    if (!selected || !view || !schedule) return setWhy([]);
    let live = true;
    void scheduleReleaseWhy(schedule, selected, off)
      .then((w) => live && setWhy(w))
      .catch(() => live && setWhy([]));
    return () => {
      live = false;
    };
    // The view is new whenever the lines left out or the project change.
  }, [schedule, selected, view]);
  const before = useMemo(() => doneBefore(view?.released ?? []), [view]);
  if (!release) return null;
  const { stepsAll, setOff, busy, error } = release;
  const steps = view?.steps ?? 1;
  const step = Math.min(steps, Math.floor(now + 1e-6));
  const at = view ? standing(view.released, before, view.tasks, step) : null;
  const toggle = (i: number) => setOff(off.includes(i) ? off.filter((x) => x !== i) : [...off, i].sort((a, b) => a - b));
  const rows = off.map((i) => view?.lines[i]?.row).filter((r): r is number => typeof r === 'number');
  return (
    <div className="flex flex-col gap-2" data-slot="release-panel" data-busy={busy ? 'yes' : 'no'}>
      <div>
        <h2 className="text-base font-bold">Release logic</h2>
        <p className="text-muted-foreground">Every dependency read together, before any equipment: each step does everything released, then sees what that lets go. It has no rates or dates, so a lag moves no step.</p>
      </div>
      {error && (
        <div className="rounded border border-destructive/40 bg-destructive/5 px-2 py-1 text-destructive" data-slot="release-error">
          {error}
        </div>
      )}
      {view && at && (
        <>
          <div className="grid grid-cols-3 gap-1 text-center" data-slot="release-standing">
            <Tile words="Released" value={at.released} className="text-primary" />
            <Tile words="Not released" value={at.waiting} />
            <Tile words="Done" value={at.done} className="text-muted-foreground" />
          </div>
          <div className="flex flex-wrap gap-x-3 gap-y-0.5">
            {view.processes.map((p, k) => (
              <span key={p} className="flex items-center gap-1">
                <span className="inline-block size-2.5 rounded-sm" style={{ background: fills[k] }} />
                {p} <b className="tabular-nums">{n(at.each[k] ?? 0)}</b>
              </span>
            ))}
          </div>
          <div className="rounded bg-muted px-2 py-1.5" data-slot="release-links" data-made={view.made} data-needed={view.needed}>
            <div>
              <b className="tabular-nums">{n(view.needed)}</b> links needed of the <b className="tabular-nums">{n(view.made)}</b> the lines make.
              {view.needed < view.made && ' The rest are covered by others, so a run leaves them out and no task moves.'}
            </div>
            <div className="mt-0.5 text-muted-foreground">
              {numbered(view.tasks, 'task')} in {numbered(view.steps, 'step')}.
              {view.stopped > 0 && ` On ${numbered(view.stopped, 'task')} the search for covered links was cut short, so a few more may be kept than are needed.`}
            </div>
            {off.length > 0 && stepsAll !== null && (
              <div className="mt-0.5 font-medium" data-slot="release-tried">
                {stepsAll === view.steps ? `${numbered(view.steps, 'step')}, the same as with every line` : `${numbered(stepsAll, 'step')} with every line, ${n(view.steps)} now`}
              </div>
            )}
          </div>
          {why.length > 0 && <Picked why={why} step={step} />}
          <div>
            <h3 className="font-semibold">What each line adds</h3>
            <p className="text-muted-foreground">Untick one to see what the pit does without it. The table is left as it is.</p>
            {view.lines.map((l, i) => (
              <div key={i} className={cn('mt-1 flex gap-2 rounded border border-border px-2 py-1', (l.left_out || !l.on) && 'opacity-60')} data-slot="release-line" data-made={l.made} data-needed={l.needed}>
                <Check checked={l.on && !l.left_out} disabled={!l.on || !l.links || busy} onChange={() => toggle(i)} label={`Line ${l.row ?? i + 1} read with the rest`} />
                <span className="min-w-0 flex-1">
                  <span className="font-medium">
                    {l.row ? `${l.row}. ` : ''}
                    {l.says}
                  </span>
                  <span className="block text-muted-foreground">
                    {lineAdds(l, view.lines)}
                    {lineGaps(l.gaps).map((words) => (
                      <span key={words} className="block">
                        {words}
                      </span>
                    ))}
                  </span>
                </span>
              </div>
            ))}
            {off.length > 0 && (
              <div className="mt-1.5 flex gap-3">
                <TextButton tone="primary" onClick={() => setOff([])} data-slot="release-all-on">
                  Put {off.length === 1 ? 'it' : 'them'} back
                </TextButton>
                {onSwitchOff && rows.length > 0 && (
                  <TextButton tone="plain" title="Writes no under on in the dependencies table (one undo)" onClick={() => void onSwitchOff(rows)} data-slot="release-switch-off">
                    Switch {off.length === 1 ? 'it' : 'them'} off in the table
                  </TextButton>
                )}
              </div>
            )}
          </div>
        </>
      )}
      {busy && !view && <div className="text-muted-foreground">Working it out…</div>}
    </div>
  );
}

const NONE: readonly number[] = [];
const noClock = () => () => undefined;
const zero = () => 0;
/** The scenario the release logic is of. */
export const ReleaseOf = createContext<string | null>(null);

function Tile({ words, value, className }: { words: string; value: number; className?: string }) {
  return (
    <div className="rounded border border-border px-1 py-1.5">
      <div className={cn('text-base font-semibold tabular-nums', className)}>{n(value)}</div>
      <div className="text-muted-foreground">{words}</div>
    </div>
  );
}

/** What each task of the picked block waits for, by the links it needs. */
function Picked({ why, step }: { why: ReleaseWhyView[]; step: number }) {
  const line = (key: string, struck: boolean, children: ReactNode) => (
    <div key={key} className={cn('pl-3', struck && 'text-muted-foreground line-through')}>
      {children}
    </div>
  );
  return (
    <div data-slot="release-why">
      <h3 className="font-semibold">The picked block</h3>
      {why.map((w) => w.stays ? (
        <div key={w.task} className="mt-1" data-slot="release-why-stays">
          <b>{w.task}</b>: left standing by {w.stays}. No strip after it is dug past there, so it stays.
        </div>
      ) : (
        <div key={w.task} className="mt-1" data-slot="release-why-task">
          <div>
            <b>{w.task}</b>: {w.step < step ? `done, released on step ${n(w.step + 1)}` : w.step === step ? 'released now' : `not released until step ${n(w.step + 1)}`}
          </div>
          {w.waits.slice(0, 4).map((x) => line(`${x.task}|${x.rule}`, x.step < step, `${x.step < step ? 'waited' : 'waits'} for ${x.task} (${x.rule}${x.lag ? `, ${x.lag}` : ''})`))}
          {w.waits.length > 4 && <div className="pl-3 text-muted-foreground">and {n(w.waits.length - 4)} more</div>}
          {w.waits.length === 0 && <div className="pl-3 text-muted-foreground">waits for nothing</div>}
          <div className="pl-3 text-muted-foreground">
            {w.covered > 0 && `${n(w.covered)} more ${w.covered === 1 ? 'link' : 'links'} covered by these; `}
            {n(w.lets_go)} {w.lets_go === 1 ? 'task waits' : 'tasks wait'} for it
          </div>
        </div>
      ))}
    </div>
  );
}

/** Milliseconds Space may be held and still play rather than pan. */
const TAP_MS = 250;
const typing = (t: EventTarget | null) => {
  const e = t as HTMLElement | null;
  return !!e && (e.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(e.tagName));
};

/** The clock over the pit: play and pause, a step back and on, the step dragged (Space plays, ← → step), and every block
 * coloured by the step it's released on. */
export function ReleaseClock({ release }: { release: Release }) {
  const { viewportNow, zoomTo } = useWorkspace();
  const { view, clock, took, busy, off } = release;
  const now = useSyncExternalStore(clock.on, clock.now);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState('whole');
  const [byStep, setByStep] = useState(false);
  const each = useRef(1);
  const steps = view?.steps ?? 1;
  // The rolling ramps by step (0142), of the lines being read: asked once for a view, and the way out as the step moves.
  const ramps = useRamps(useContext(ReleaseOf), { off, of: null }, view !== null, view ? `${view.generation}|${view.lines.map((l) => (l.left_out ? 1 : 0)).join('')}` : '', () => Math.floor(clock.at + 1e-6));

  const goTo = useCallback(
    (t: number) => {
      clock.at = Math.max(0, Math.min(steps, t));
      play.now.value = clock.at;
      viewportNow()?.stepPlay(clock.at);
      clock.tell();
    },
    [steps, clock, viewportNow],
  );
  const run = useCallback(
    (on: boolean) => {
      if (on && clock.at >= steps) goTo(0);
      clock.running = on;
      setPlaying(on);
    },
    [steps, clock, goTo],
  );
  const back = useCallback(() => goTo(Math.ceil(clock.at - 1e-6) - 1), [goTo, clock]);
  const on = useCallback(() => goTo(Math.floor(clock.at + 1e-6) + 1), [goTo, clock]);
  useEffect(() => {
    each.current = (SPEEDS.find((s) => s.id === speed) ?? SPEEDS[0]).each(steps);
    // Playing, a block stays lit half a second so none blinks by; paused, only what's released on the step is lit.
    setPlaySpeed(playing ? each.current : 0);
    play.glow.value = 0;
    goTo(clock.at);
  }, [speed, steps, goTo, playing, clock, view]);

  // Each frame: the clock on, and the step to the GPU.
  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport) return;
    let last = performance.now();
    let since = last;
    const hook = (at: number) => {
      const dt = Math.min(0.1, (at - last) / 1000);
      last = at;
      play.now.value = clock.at;
      if (!clock.running) return;
      clock.at = Math.min(steps, clock.at + dt * each.current);
      play.now.value = clock.at;
      viewport.stepPlay(clock.at);
      if (clock.at >= steps) run(false);
      if (at - since > 100 || clock.at >= steps) {
        since = at;
        clock.tell();
      }
    };
    viewport.beforeRender.add(hook);
    return () => {
      viewport.beforeRender.delete(hook);
    };
  }, [viewportNow, steps, run, clock]);

  useEffect(() => {
    let spaceAt = 0;
    let moved = false;
    const down = (e: KeyboardEvent) => {
      if (typing(e.target) || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === ' ' && !e.repeat) {
        spaceAt = performance.now();
        moved = false;
      } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        e.preventDefault();
        (e.key === 'ArrowLeft' ? back : on)();
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.key !== ' ' || typing(e.target) || !spaceAt) return;
      if (!moved && performance.now() - spaceAt < TAP_MS) run(!clock.running);
      spaceAt = 0;
    };
    const drag = (e: PointerEvent) => {
      if (e.buttons) moved = true;
    };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('pointermove', drag);
    return () => {
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
      window.removeEventListener('pointermove', drag);
    };
  }, [back, on, run, clock]);

  // The whole logic in one picture: every solid in the colour of the step it's first released on.
  useEffect(() => {
    const viewport = viewportNow();
    const { solids } = release;
    if (!viewport || !view || !solids || !byStep) return;
    const ramp = WHEN_RAMP.map((h) => new THREE.Color(h));
    const many = 256;
    const colours = Array.from({ length: many }, (_, k) => {
      const at = (k / (many - 1)) * (ramp.length - 1);
      const i = Math.min(ramp.length - 2, Math.floor(at));
      return ramp[i].clone().lerp(ramp[i + 1], at - i).getHex();
    });
    const last = Math.max(1, view.steps - 1);
    const paint = new Map<string, number>();
    solids.ids.forEach((id, k) => {
      const l = solids.leaf[k];
      if (view.leaf_from[l] < view.leaf_from[l + 1]) paint.set(id, colours[Math.round((view.step[view.leaf_from[l]] / last) * (many - 1))]);
    });
    viewport.showReach({ levelOf: new Map(), colour: 0x2563eb, paint });
    return () => {
      viewport.showReach(null);
    };
  }, [byStep, view, viewportNow]);

  const step = Math.min(steps, Math.floor(now + 1e-6));
  // The places the step's released blocks are in, gone to in turn: far out on a big mine they're a few pixels each.
  const [place, setPlace] = useState<{ view: ReleaseView; step: number; at: number; of: number } | null>(null);
  const zoomed = place && place.view === view && place.step === step ? place : null;
  const zoomToReleased = () => {
    const out = viewportNow()?.releasedAt(step);
    if (!view || !out || out.ids.length === 0) return;
    const places = placesOf(out.at, out.reach);
    const at = zoomed ? (zoomed.at + 1) % places.length : 0;
    zoomTo(places[at].map((k) => out.ids[k]));
    setPlace({ view, step, at, of: places.length });
  };
  const bars = useMemo(() => (view ? stepBars(view.released, view.steps) : []), [view]);
  if (!view) return null;
  return (
    <div
      className="absolute right-2 bottom-2 left-2 z-10 flex flex-col gap-1 rounded-md border border-border bg-background px-3 py-2 text-xs shadow-md"
      data-slot="release-clock"
      data-steps={steps}
      data-step={step}
      data-playing={playing ? 'yes' : 'no'}
      data-busy={busy ? 'yes' : 'no'}
      data-ask-ms={Math.round(took.ask)}
      data-show-ms={Math.round(took.show)}
      data-off={off.join(',')}
    >
      <div className="flex items-center gap-1">
        <PanelButton variant="ghost" className="size-7 p-0" title="Back to the first step" onClick={() => goTo(0)}>
          <SkipBack className="size-4" />
        </PanelButton>
        <PanelButton variant="ghost" className="size-7 p-0" title="Back a step (←)" onClick={back} data-slot="release-back">
          <StepBack className="size-4" />
        </PanelButton>
        <PanelButton className="h-7 px-3" title="Play or pause (Space)" onClick={() => run(!playing)} data-slot="release-play">
          {playing ? <Pause className="size-4" /> : <Play className="size-4" />} {playing ? 'Pause' : 'Play the logic'}
        </PanelButton>
        <PanelButton variant="ghost" className="size-7 p-0" title="On a step (→)" onClick={on} data-slot="release-on">
          <StepForward className="size-4" />
        </PanelButton>
        <span className="ml-2 font-semibold tabular-nums">{step >= steps ? 'All done' : `Step ${n(step + 1)} of ${n(steps)}`}</span>
        <PanelButton variant="ghost" className="ml-auto h-7 px-2" disabled={step >= steps} title="Takes the view to the blocks released on this step; again for the next place they're in" onClick={zoomToReleased} data-slot="release-zoom" data-place={zoomed ? `${zoomed.at + 1}/${zoomed.of}` : ''}>
          <Focus className="size-4" /> Zoom to released
          {zoomed && zoomed.of > 1 && (
            <span className="text-muted-foreground tabular-nums">
              {zoomed.at + 1} of {zoomed.of}
            </span>
          )}
        </PanelButton>
        {ramps.state !== 'none' && ramps.state !== 'unknown' && (
          <PanelButton variant="ghost" className={cn('h-7 px-2', ramps.on && 'bg-accent')} aria-pressed={ramps.on} title={RAMPS_TIP} onClick={() => ramps.setOn(!ramps.on)} data-slot="release-ramps">
            <Route className="size-4" /> Ramps
          </PanelButton>
        )}
        <PanelButton variant="ghost" className={cn('h-7 px-2', byStep && 'bg-accent')} aria-pressed={byStep} title="Every block in the colour of the step it is first released on, early blue to late red" onClick={() => setByStep(!byStep)} data-slot="release-by-step">
          {byStep && <span className="inline-block h-2.5 w-20 rounded-sm" style={{ background: `linear-gradient(to right, ${WHEN_RAMP.join(',')})` }} />} Colour by step
        </PanelButton>
        <Select className="h-7 w-52" value={speed} aria-label="How fast it plays" onChange={(e) => setSpeed(e.target.value)} data-slot="release-speed">
          {SPEEDS.map((s) => (
            <option key={s.id} value={s.id}>
              {s.label}
            </option>
          ))}
        </Select>
      </div>
      <RampCaption ramps={ramps} />
      <div className="flex h-5 items-end gap-px" title="Tasks released together, step by step">
        {bars.map((x, k) => (
          <span key={k} className={cn('flex-1', (k + 1) * steps <= step * bars.length ? 'bg-muted-foreground/40' : 'bg-primary/50')} style={{ height: `${Math.max(4, 100 * x)}%` }} />
        ))}
      </div>
      <input type="range" className="w-full" min={0} max={steps} step="any" value={now} onChange={(e) => goTo(Number(e.target.value))} aria-label="The step" data-slot="release-slider" />
    </div>
  );
}
