// The Schedule side (decision 0123, SS1): a third side round the view. Its inputs and scenarios down the left as a tree
// (0130, S2), a part picked there shown in the dock; the
// view itself in the middle, lent by Design while this side is in front, the schedule's run playing on its table's
// solids; the timeline always under it (play, back and on a period, drag the date, speed, Follow the work; Space plays,
// ← → step a period); and the schedule's setup and results under that, folded to the timeline while it plays. One set of
// objects: the solids are the table's own, coloured where they're drawn, never written to, put back on leaving.
import { CopyPlus, Crosshair, MapPin, Pause, PencilLine, Play, Plus, SkipBack, StepBack, StepForward, Trash2 } from 'lucide-react';
import { type ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import type * as THREE from 'three/webgpu';
import { type ObjectSummary, type ScheduleResultsView, scheduleResults } from '@/bridge';
import { Choice, ok, PanelButton, refused, type Said, SaidLine, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { PLAY_COLOURS, PLAY_LOOKS, PLAY_UNITS, play, type PlayLookName, setPlayLook, setPlaySpeed } from '@/viewport/schedulePlay';
import { lendView, returnView } from '@/viewport/viewHome';
import { useWorkspace } from '@/workspace/context';
import { focusNow, onPicked, pickSchedule, pickedSchedule } from '@/workspace/scheduleSide';
import { publishDate, setDateGoer } from '@/workspace/scheduleDate';
import { onSideChange, sideNow } from '@/workspace/sideNow';
import { LayersPanel } from './LayersPanel';
import { finishMoved } from './runAgain';
import { PickedAside, ScheduleReports } from './ScheduleReports';
import { ScheduleSetup } from './SchedulePanel';
import { ranOf, ScenarioTree, type TreeForm } from './ScenarioTree';
import { RibbonButton, RibbonGroup, RibbonRow } from './TableRibbon';
import { ViewBar, ViewToolsContext } from './ViewBar';

/** How fast the clock runs: the whole schedule in a minute by default, or a month, a week or a day a second. */
const SPEEDS: readonly { id: string; label: string; hours: (end: number) => number }[] = [
  { id: 'whole', label: 'the whole schedule in a minute', hours: (end) => Math.max(1, end / 60) },
  { id: 'month', label: 'a month a second', hours: () => 730.5 },
  { id: 'week', label: 'a week a second', hours: () => 168 },
  { id: 'day', label: 'a day a second', hours: () => 24 },
];

/** The three looks (decision 0123, point 3). */
const LOOKS: readonly { id: PlayLookName; label: string; tip: string }[] = [
  { id: 'mining', label: 'Mining', tip: 'Mining: each block cut down from its top as it is dug, its floor glowing in its unit\'s colour, then gone' },
  { id: 'progress', label: 'Progress', tip: 'Progress: every block dug by the date coloured by when it was dug, early blue to late red' },
  { id: 'ghost', label: 'Ghost', tip: 'Ghost: each block fades from its unit\'s colour to a pale ghost as it is dug, and stays' },
];

/** The look, kept as the schedule picked changes. */
let lookAt: PlayLookName = 'mining';

/** Hours a tap of Space may be held and still play rather than pan (the view pans while Space is held and dragged). */
const TAP_MS = 250;

/** The date the clock is at, kept as the schedule picked changes: picking another keeps the date (and the camera). */
let dateAt: number | null = null;

/** The first index whose value is past `t`, in a sorted list. */
function after(sorted: readonly number[], t: number): number {
  let lo = 0;
  let hi = sorted.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (sorted[mid] <= t) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

const hex = (colour: number) => `#${colour.toString(16).padStart(6, '0')}`;

const typing = (t: EventTarget | null) => {
  const e = t as HTMLElement | null;
  return !!e && (e.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(e.tagName));
};

export function ScheduleSidePanel() {
  const side = useSyncExternalStore(onSideChange, sideNow);
  const shown = side === 'schedule';
  const asked = useSyncExternalStore(onPicked, pickedSchedule);
  const { summary, viewportHost, playSchedule, played, setLayerVisible } = useWorkspace();
  const objects = useMemo(() => summary?.objects ?? [], [summary]);
  const schedules = objects.filter((o) => o.kind === 'schedule');
  const schedule = schedules.find((s) => s.id === asked) ?? schedules[0] ?? null;

  // The view: lent to the stage while this side is in front, back to Design as it goes.
  const stage = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const at = stage.current;
    if (!shown || !at) return;
    lendView(at, viewportHost);
    return () => returnView(at);
  }, [shown, viewportHost]);

  // The run readied to play whenever this side is in front with a schedule, again as its run or its solids' layers
  // change; stopped as the side goes, so Design shows the solids as they are.
  const runKey = schedule
    ? objects
        .filter((o) => o.kind === 'table' && o.attributes.schedule === schedule.name)
        .map((o) => `${o.id}:${o.revision}`)
        .join(',')
    : '';
  const layersKey = (summary?.layers ?? []).map((l) => `${l.id}:${l.visible ? 1 : 0}`).join(',');
  const solidsKey = (summary?.solid_layers ?? []).map((l) => JSON.stringify(l)).join(',');
  // Only once this side's list of what's on show is in front (SS5): before that, the view still shows Design's.
  const inFront = shown && (summary?.display.front ?? 'design') === 'schedule';
  useEffect(() => {
    if (!inFront || !schedule) {
      playSchedule(null);
      return;
    }
    playSchedule(schedule.id);
  }, [inFront, schedule?.id, runKey, layersKey, solidsKey, playSchedule]);
  useEffect(() => () => playSchedule(null), [playSchedule]);
  const playedResults = played && played.schedule === schedule?.id ? played.results : null;
  // The reports read the run again as the scenario's own parts change (its reporting fields and periods, 0130 S4), without
  // readying the play again: what was dug and when stays the run's.
  const partsKey = schedule
    ? objects
        .filter((o) => o.kind === 'table' && o.attributes.owner === schedule.id && o.attributes.schedule === undefined)
        .map((o) => `${o.id}:${o.revision}`)
        .join(',')
    : '';
  // The parts as the play read them, kept with the run it read.
  const base = useRef<{ of: ScheduleResultsView; key: string } | null>(null);
  if (playedResults && base.current?.of !== playedResults) base.current = { of: playedResults, key: partsKey };
  const [reread, setReread] = useState<{ of: ScheduleResultsView; key: string; view: ScheduleResultsView } | null>(null);
  useEffect(() => {
    if (!playedResults || !base.current || partsKey === base.current.key) return;
    let live = true;
    void scheduleResults(playedResults.id)
      .then((v) => live && v && setReread({ of: playedResults, key: partsKey, view: v }))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [partsKey, playedResults]);
  const results = playedResults && reread?.of === playedResults && partsKey !== base.current?.key ? reread.view : playedResults;

  const [playing, setPlaying] = useState(false);
  const [pinsInto, setPinsInto] = useState<HTMLDivElement | null>(null);
  const [dockHeight, setDockHeight] = useState(320);
  // On Equipment the page is the equipment's (Equipment screen plan, decision 1): the timeline, the reports and the check
  // step aside, the pit above and the equipment under it taking the larger share, the edge still dragged.
  const focus = useSyncExternalStore(onPicked, focusNow);
  const atEquipment = !!schedule && focus.kind === 'part' && focus.part === 'equipment';
  const column = useRef<HTMLDivElement>(null);
  const [equipHeight, setEquipHeight] = useState<number | null>(null);
  const equipmentHeight = equipHeight ?? Math.max(320, Math.round((column.current?.clientHeight ?? 900) * 0.6));
  const [said, setSaid] = useState<Said | null>(null);
  // The ribbon across the top (0131, decision 11; Tim, 20 December: the buttons in a ribbon as on Design): the open
  // scenario's page puts its groups and what it said there.
  const [ribbonAt, setRibbonAt] = useState<HTMLDivElement | null>(null);
  const [saidAt, setSaidAt] = useState<HTMLDivElement | null>(null);
  // The tree's New, Copy and Rename forms, asked for from the ribbon's Scenarios group or a right-click on the tree.
  const [form, setForm] = useState<TreeForm | null>(null);

  // Run again (SS3): the view and the date stay put, and the side says how the finish moved, once the run's results
  // come back to play.
  const lastEnd = useRef(new Map<string, number>());
  const ranNow = useRef<string | null>(null);
  useEffect(() => {
    if (!results || !schedule || results.id !== schedule.id) return;
    const was = lastEnd.current.get(schedule.id);
    lastEnd.current.set(schedule.id, results.end_hour);
    if (ranNow.current !== schedule.id) return;
    ranNow.current = null;
    if (was !== undefined) setSaid(ok(finishMoved(schedule.name, results, was)));
  }, [results, schedule]);

  // The layers a run's solids are on, but none on show.
  const layerName = (id: string) => summary?.layers.find((l) => l.id === id)?.name ?? id;
  const hiddenLayers = played && played.solids === 0 ? played.solidLayers.filter((id) => !summary?.layers.find((l) => l.id === id)?.visible) : [];

  return (
    <div className="flex h-full min-h-0 flex-col text-xs" data-tool-panel="schedule-side" data-schedule={schedule?.name ?? ''} data-shown={shown ? 'yes' : 'no'} data-front={summary?.display.front ?? 'design'} data-solids={played?.schedule === schedule?.id ? played?.solids : 0}>
      <div className="flex shrink-0 items-stretch border-b border-border bg-background" data-slot="schedule-ribbon" role="toolbar" aria-label="The scenario's ribbon">
        <div className="flex min-h-[4.75rem] min-w-0 items-stretch overflow-x-auto px-1" data-slot="schedule-ribbon-row">
          <ScenariosGroup schedule={schedule} form={form} onForm={setForm} say={setSaid} />
          {/* The open scenario's own groups (its check and Run, units, path, output), put here by its page. */}
          <div ref={setRibbonAt} className="flex items-stretch" data-slot="schedule-ribbon-scenario">
            {!schedule && <span className="self-center px-2 text-muted-foreground">New makes a scenario; its own buttons come here.</span>}
          </div>
        </div>
        <div ref={setSaidAt} className="ml-auto flex max-w-[40%] min-w-0 items-center px-3" data-slot="schedule-ribbon-said" />
      </div>
      <div className="flex min-h-0 flex-1">
      <SideLeft>
        <ScenarioTree picked={schedule} objects={objects} results={results} say={setSaid} form={form} onForm={setForm} />
      </SideLeft>
      <div ref={column} className="flex min-w-0 flex-1 flex-col" data-slot="schedule-column" data-equipment={atEquipment ? 'yes' : 'no'}>
        <div className="flex min-h-0 flex-1">
          <div className="view-panel relative min-h-0 min-w-0 flex-1 bg-[var(--view-background)]" data-slot="schedule-stage">
            <div ref={stage} className="absolute inset-0" />
            {shown && <StageTools />}
            <div ref={setPinsInto} className="pointer-events-none absolute inset-0 z-[5] overflow-hidden" data-slot="schedule-pins" />
            <StageNote schedule={schedule} ran={!!schedule && !!ranOf(objects, schedule.name)} results={results} hidden={hiddenLayers.map((id) => ({ id, name: layerName(id) }))} onShow={(id) => setLayerVisible(id, true)} />
            <div className="absolute bottom-2 left-2 z-10 max-w-[60%]">
              <SaidLine said={said} oneLine inline />
            </div>
          </div>
          {/* The reports follow the date, on show while it plays (0123, point 9). */}
          {atEquipment ? null : results && played ? <ScheduleReports key={results.id} view={results} /> : shown && <PickedAside />}
        </div>
        {results && played && !atEquipment && <Timeline key={results.id} results={results} shown={shown} playing={playing} onPlaying={setPlaying} pinsInto={pinsInto} />}
        {/* Folded to the timeline while it plays, back on pause, as it was left. */}
        {schedule && (
          <div className={cn('flex min-h-0 shrink-0 flex-col', playing && 'hidden')} data-slot="schedule-dock-wrap">
            <DockEdge height={atEquipment ? equipmentHeight : dockHeight} onHeight={atEquipment ? setEquipHeight : setDockHeight} />
            <div className="flex min-h-0 shrink-0 flex-col overflow-hidden border-t border-border bg-background" style={{ height: atEquipment ? equipmentHeight : dockHeight }} data-slot="schedule-dock">
              <ScheduleSetup key={schedule.id} schedule={schedule} quiet={playing || !shown} onRan={() => (ranNow.current = schedule.id)} ribbonAt={ribbonAt} saidAt={saidAt} overlayAt={pinsInto} />
            </div>
          </div>
        )}
      </div>
      </div>
    </div>
  );
}

/**
 * The ribbon's first group, there with or without a scenario open (Tim, 20 December: the Schedule side's buttons across
 * its top, as Design's): New and Copy open their forms under the tree's Scenarios head, Rename its name in the tree,
 * Delete takes the scenario open with its own tables and results (one undo).
 */
function ScenariosGroup({ schedule, form, onForm, say }: { schedule: ObjectSummary | null; form: TreeForm | null; onForm: (form: TreeForm | null) => void; say: (said: Said | null) => void }) {
  const { runRecord } = useWorkspace();
  const asked = (kind: TreeForm['kind']) => form?.kind === kind && (kind === 'new' || (form as { id: string }).id === schedule?.id);
  const toggle = (kind: TreeForm['kind']) => {
    if (asked(kind)) return onForm(null);
    if (kind === 'new') return onForm({ kind });
    if (schedule) onForm({ kind, id: schedule.id });
  };
  const remove = async () => {
    if (!schedule) return;
    const outcome = await runRecord('object.delete', { object: schedule.id });
    if (outcome.error) return say(refused(outcome.error));
    say(ok(`${outcome.record?.messages?.join('; ') || `Deleted ${schedule.name}`}; one undo brings it back`));
    pickSchedule(null);
  };
  const open = schedule ? ` ${schedule.name}` : '';
  return (
    <RibbonGroup name="Scenarios" slot="schedule-scenarios-group">
      <RibbonRow>
        <RibbonButton icon={<Plus />} pressed={asked('new')} onClick={() => toggle('new')} title="A new scenario digging from a table, its own parts made empty, the site calendar shared" slot="schedule-new-open">
          New
        </RibbonButton>
        <RibbonButton icon={<CopyPlus />} pressed={asked('copy')} disabled={!schedule} onClick={() => toggle('copy')} title={`A copy of${open || ' the scenario open'}: its own copy of each part, the same inputs unless swapped`} slot="schedule-copy-open">
          Copy
        </RibbonButton>
        <RibbonButton icon={<PencilLine />} pressed={asked('rename')} disabled={!schedule} onClick={() => toggle('rename')} title={`Renames${open || ' the scenario open'}; its own tables and results follow it`} slot="schedule-rename-open">
          Rename
        </RibbonButton>
        <RibbonButton icon={<Trash2 />} disabled={!schedule} onClick={() => void remove()} title={`Deletes${open || ' the scenario open'} with its own tables and results; one undo brings them back`} slot="schedule-delete">
          Delete
        </RibbonButton>
      </RibbonRow>
    </RibbonGroup>
  );
}

/**
 * The view's own tools on the stage, but none that makes a string (0123, SS5): select, measure, snap, the camera,
 * Section. A string being drawn on Design is left as the view comes over. Its own component, so the view's tools
 * changing redraws the bar, not the side.
 */
function StageTools() {
  const viewTools = useContext(ViewToolsContext);
  const drawingNow = viewTools?.mode === 'draw';
  useEffect(() => {
    if (drawingNow) viewTools?.setMode('select');
  }, [drawingNow]);
  return <ViewBar drawing={false} />;
}

/** What the left shows: the inputs and scenarios (0130), or the project's layers as this side has them on show (SS5). */
type LeftTab = 'schedules' | 'layers';
const LEFT_TABS: readonly LeftTab[] = ['schedules', 'layers'];
const LEFT_WORDS: Record<LeftTab, string> = { schedules: 'Scenarios', layers: 'Layers' };
let leftAt: LeftTab = 'schedules';

/** The left of the side: Scenarios or Layers, as last left. */
function SideLeft({ children }: { children: ReactNode }) {
  const [tab, setTab] = useState<LeftTab>(leftAt);
  const pick = (next: LeftTab) => {
    leftAt = next;
    setTab(next);
  };
  return (
    <div className="flex w-60 shrink-0 flex-col border-r border-border bg-card" data-slot="schedule-left" data-tab={tab}>
      <div className="shrink-0 border-b border-border px-2 py-1">
        <Choice value={tab} options={LEFT_TABS} labels={LEFT_WORDS} onChange={pick} label="The scenarios or the layers" />
      </div>
      <div className="flex min-h-0 flex-1 flex-col">{tab === 'schedules' ? children : <LayersPanel showOnly />}</div>
    </div>
  );
}

/** What the stage says over the view when there's nothing to play: no schedule, not run, or its solids not on show. */
function StageNote({ schedule, ran, results, hidden, onShow }: { schedule: ObjectSummary | null; ran: boolean; results: ScheduleResultsView | null; hidden: { id: string; name: string }[]; onShow: (layer: string) => void }) {
  const box = 'absolute left-1/2 top-12 z-10 -translate-x-1/2 rounded-md border border-border bg-background/95 px-3 py-1.5 shadow-sm';
  if (!schedule) return <div className={box}>No scenarios yet: New under Scenarios on the left makes one.</div>;
  if (!ran) return <div className={box} data-slot="schedule-not-run">{schedule.name} hasn't been run: set it up below and Run, and it plays here.</div>;
  if (!results) return null;
  if (hidden.length === 0) return null;
  return (
    <div className={box} data-slot="schedule-hidden-layers">
      {schedule.name}'s solids are on {hidden.length === 1 ? 'a layer' : 'layers'} not on show:{' '}
      {hidden.map((l) => (
        <TextButton key={l.id} tone="primary" onClick={() => onShow(l.id)} data-slot="schedule-show-layer">
          Show {l.name}
        </TextButton>
      ))}
    </div>
  );
}

/** The edge between the stage and the dock: dragged to give either more room. */
function DockEdge({ height, onHeight }: { height: number; onHeight: (h: number) => void }) {
  const drag = (e: React.PointerEvent) => {
    const from = e.clientY;
    const was = height;
    const move = (m: PointerEvent) => onHeight(Math.max(120, Math.min(window.innerHeight - 220, was + from - m.clientY)));
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  };
  return <div className="h-1 shrink-0 cursor-row-resize bg-border hover:bg-primary/40" onPointerDown={drag} title="Drag: more room for the view or for the setup" />;
}

// ---- The timeline -----------------------------------------------------------------------------------------------------

/**
 * The timeline under the view: play and pause, back and on a period, the date dragged, the speed, Follow the work, and
 * each unit's colour with what it digs now (a click shows that unit's solids only). One number a frame goes to the GPU,
 * the time; the words change a few times a second.
 */
function Timeline({ results, shown, playing, onPlaying, pinsInto }: { results: ScheduleResultsView; shown: boolean; playing: boolean; onPlaying: (on: boolean) => void; pinsInto: HTMLDivElement | null }) {
  const { viewportNow } = useWorkspace();
  const fixed = useMemo(() => {
    const origin = Date.parse(`${results.start.slice(0, 10)}T00:00:00Z`);
    // Back and on a month at a time: the finest of months, quarters and years; the reporting periods' shifts are shown, not stepped.
    const finest = results.periods.filter((p) => p.what !== 'reporting').reduce<(typeof results.periods)[number] | null>((best, p) => (!best || p.edges.length > best.edges.length ? p : best), null);
    const years = results.periods.find((p) => p.what === 'by year') ?? null;
    const byUnit: number[][] = results.units.map(() => []);
    results.tasks.unit.forEach((u, k) => byUnit[u]?.push(k));
    for (const list of byUnit) list.sort((a, b) => results.tasks.start[a] - results.tasks.start[b]);
    const unitStarts = byUnit.map((list) => list.map((k) => results.tasks.start[k]));
    return { origin, finest, years, byUnit, unitStarts, end: Math.max(results.end_hour, 1e-6) };
  }, [results]);
  const edges = fixed.finest?.edges ?? [];

  const time = useRef(0);
  const running = useRef(false);
  const [speed, setSpeed] = useState(SPEEDS[0].id);
  const speedRef = useRef(SPEEDS[0].hours(fixed.end));
  const [follow, setFollow] = useState(false);
  const followRef = useRef(false);
  const [only, setOnly] = useState<number | null>(null);
  const [look, setLook] = useState<PlayLookName>(lookAt);
  const [pins, setPins] = useState(true);
  const [now, setNow] = useState({ t: 0, fps: 0 });

  const goTo = useCallback(
    (t: number) => {
      time.current = Math.max(0, Math.min(fixed.end, t));
      play.now.value = time.current;
      dateAt = fixed.origin + time.current * 3_600_000;
      setNow((n) => ({ ...n, t: time.current }));
      publishDate(time.current);
    },
    [fixed],
  );
  // The dock's rows and the reports ask the timeline to go to a date (a bar, a row, a task).
  useEffect(() => {
    setDateGoer(goTo);
    return () => setDateGoer(null);
  }, [goTo]);
  const setRunning = useCallback(
    (on: boolean) => {
      running.current = on;
      onPlaying(on);
    },
    [onPlaying],
  );
  const toggle = useCallback(() => {
    if (!running.current && time.current >= fixed.end) goTo(0);
    setRunning(!running.current);
  }, [fixed, goTo, setRunning]);
  // Back: to the start of the period it's in, or, on its start, of the one before.
  const back = useCallback(() => goTo(edges[Math.max(0, after(edges, time.current - 1e-6) - 1)] ?? 0), [edges, goTo]);
  const on = useCallback(() => goTo(edges[after(edges, time.current)] ?? fixed.end), [edges, fixed, goTo]);

  // A new run: the clock where the date was, paused; every unit's solids.
  useEffect(() => {
    goTo(dateAt === null ? 0 : (dateAt - fixed.origin) / 3_600_000);
    setRunning(false);
    setOnly(null);
  }, [fixed, goTo, setRunning]);
  useEffect(() => {
    speedRef.current = (SPEEDS.find((s) => s.id === speed) ?? SPEEDS[0]).hours(fixed.end);
    // The half-second floor and the glow at this speed, kept while paused, so stepping shows what playing shows.
    setPlaySpeed(speedRef.current);
  }, [speed, fixed]);
  useEffect(() => {
    followRef.current = follow;
  }, [follow]);
  useEffect(() => {
    lookAt = look;
    setPlayLook({ ...PLAY_LOOKS[look], onlyUnit: only });
  }, [look, only]);
  // Leaving the side pauses it.
  useEffect(() => {
    if (!shown) setRunning(false);
  }, [shown, setRunning]);

  // Each frame: the clock on, the time to the GPU, and, following the work, the view slid toward it.
  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport || !shown) return;
    let last = performance.now();
    let frames = 0;
    let since = last;
    let target: THREE.Vector3 | null = null;
    let sought = 0;
    const hook = (at: number) => {
      const dt = Math.min(0.1, (at - last) / 1000);
      last = at;
      if (running.current) {
        time.current = Math.min(fixed.end, time.current + dt * speedRef.current);
        dateAt = fixed.origin + time.current * 3_600_000;
        if (time.current >= fixed.end) setRunning(false);
      }
      play.now.value = time.current;
      if (followRef.current) {
        if (at - sought > 250) {
          sought = at;
          target = viewport.workAt(time.current) ?? target;
        }
        if (target) viewport.followTowards(target, dt * 1.5);
      }
      frames++;
      if (at - since >= 250) {
        setNow({ t: time.current, fps: (frames * 1000) / (at - since) });
        publishDate(time.current);
        frames = 0;
        since = at;
      }
    };
    viewport.beforeRender.add(hook);
    return () => {
      viewport.beforeRender.delete(hook);
    };
  }, [fixed, shown, viewportNow, setRunning]);

  // Space plays (a tap: held and dragged, it pans the view); ← → step a period. Only while this side is in front.
  useEffect(() => {
    if (!shown) return;
    let spaceAt = 0;
    let moved = false;
    const down = (e: KeyboardEvent) => {
      if (typing(e.target) || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === ' ' && !e.repeat) {
        spaceAt = performance.now();
        moved = false;
      } else if (e.key === 'ArrowLeft') {
        e.preventDefault();
        back();
      } else if (e.key === 'ArrowRight') {
        e.preventDefault();
        on();
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.key !== ' ' || typing(e.target) || !spaceAt) return;
      if (!moved && performance.now() - spaceAt < TAP_MS) toggle();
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
  }, [shown, back, on, toggle]);

  const periodAt = Math.max(0, after(edges, now.t) - 1);
  const date = new Date(fixed.origin + now.t * 3_600_000).toLocaleDateString('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });
  const yearEdges = fixed.years?.edges ?? [];
  // A tick a year; a name every few years on a long schedule, a dozen or so across.
  const yearEvery = Math.max(1, Math.ceil(yearEdges.length / 12));

  return (
    <div className="flex shrink-0 flex-col gap-1 border-t border-border bg-card px-2 py-1.5" data-slot="schedule-timeline" data-end={fixed.end} data-time={now.t} data-playing={playing ? 'yes' : 'no'}>
      <div className="flex items-center gap-1">
        <PanelButton variant="ghost" className="size-7 p-0" title="Back to the start" onClick={() => goTo(0)} data-slot="timeline-start">
          <SkipBack className="size-4" />
        </PanelButton>
        <PanelButton variant="ghost" className="size-7 p-0" title="Back a period (←)" onClick={back} data-slot="timeline-back">
          <StepBack className="size-4" />
        </PanelButton>
        <PanelButton variant="default" className="size-7 p-0" title={playing ? 'Pause (Space)' : 'Play (Space)'} onClick={toggle} data-slot="timeline-play">
          {playing ? <Pause className="size-4" /> : <Play className="size-4" />}
        </PanelButton>
        <PanelButton variant="ghost" className="size-7 p-0" title="On a period (→)" onClick={on} data-slot="timeline-on">
          <StepForward className="size-4" />
        </PanelButton>
        <span className="ml-1 w-24 font-semibold tabular-nums" data-slot="timeline-date">
          {date}
        </span>
        <span className="w-16 truncate text-muted-foreground" title={fixed.finest?.what}>
          {fixed.finest?.labels[periodAt] ?? ''}
        </span>
        <div className="relative mx-1 flex min-w-0 flex-1 flex-col">
          <input type="range" className="w-full" min={0} max={fixed.end} step="any" value={now.t} onChange={(e) => goTo(Number(e.target.value))} aria-label="The date: drag to any time in the schedule" data-slot="timeline-slider" />
          <div className="pointer-events-none relative h-3 text-[10px] text-muted-foreground">
            {yearEdges.map((e, k) => (
              <span key={e} className="absolute top-0 border-l border-border pl-0.5" style={{ left: `${(100 * e) / fixed.end}%` }}>
                {k % yearEvery === 0 ? fixed.years?.labels[k] : ''}
              </span>
            ))}
          </div>
        </div>
        <Select className="h-7 w-52" aria-label="How fast it plays" value={speed} onChange={(e) => setSpeed(e.target.value)} data-slot="timeline-speed">
          {SPEEDS.map((s) => (
            <option key={s.id} value={s.id}>
              {s.label}
            </option>
          ))}
        </Select>
        <Select className="h-7 w-28" aria-label="How the schedule looks" title={LOOKS.find((l) => l.id === look)?.tip} value={look} onChange={(e) => setLook(e.target.value as PlayLookName)} data-slot="timeline-look">
          {LOOKS.map((l) => (
            <option key={l.id} value={l.id}>
              {l.label}
            </option>
          ))}
        </Select>
        <PanelButton variant={pins ? 'default' : 'outline'} onClick={() => setPins(!pins)} title="Pins: one over each unit, on the block it digs" data-slot="timeline-pins">
          <MapPin className="size-3" /> Pins
        </PanelButton>
        <PanelButton variant={follow ? 'default' : 'outline'} onClick={() => setFollow(!follow)} title="Follow the work: the view slides to where the units are digging, its angle and distance kept" data-slot="timeline-follow">
          <Crosshair className="size-3" /> Follow
        </PanelButton>
        <span className="w-12 text-right tabular-nums text-muted-foreground" title="Frames a second">
          {Math.round(now.fps)} fps
        </span>
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5" data-slot="timeline-units">
        {results.units.map((unit, u) => {
          const list = fixed.byUnit[u];
          const k = after(fixed.unitStarts[u], now.t) - 1;
          const task = k >= 0 ? list[k] : undefined;
          const working = task !== undefined && results.tasks.finish[task] > now.t;
          const words = working ? results.leaves[results.tasks.leaf[task]]?.join(' ') : 'idle';
          return (
            <button
              type="button"
              key={unit}
              className={cn('flex min-w-0 max-w-64 items-center gap-1 rounded px-0.5 text-left hover:bg-accent', only === u && 'ring-1 ring-ring')}
              title={`Click: ${unit}'s solids only; again, every unit's${u >= PLAY_UNITS ? '. More units than colours: this one shares a colour' : ''}`}
              onClick={() => setOnly(only === u ? null : u)}
              data-slot="timeline-unit"
              data-unit={unit}
            >
              <span className="inline-block size-2.5 shrink-0 rounded-sm" style={{ background: hex(PLAY_COLOURS[u % PLAY_UNITS]) }} />
              <span className="font-medium">{unit}</span>
              <span className={cn('truncate', !working && 'text-muted-foreground')}>{words}</span>
            </button>
          );
        })}
      </div>
      {pinsInto && pins && shown && createPortal(<Pins units={results.units} only={only} into={pinsInto} />, pinsInto)}
    </div>
  );
}

/**
 * A pin over each unit, on the top of the block it's shown digging (as the view shows it, with the half-second floor),
 * in its colour; none for a unit at rest, or past the edge of the view. Moved each frame without React: a style a pin.
 */
/** A pin's stem, in pixels, before any is raised clear of another's name. */
const STEM = 20;

function Pins({ units, only, into }: { units: readonly string[]; only: number | null; into: HTMLDivElement }) {
  const { viewportNow } = useWorkspace();
  const refs = useRef<(HTMLDivElement | null)[]>([]);
  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport) return;
    const hook = () => {
      const box = into.getBoundingClientRect();
      const at = viewport.pinsAt(play.now.value as number, units.length);
      // Names that would cover each other (units digging close together, seen from far off) stand on taller stems.
      const placed: { x: number; y: number; stem: number }[] = [];
      at.forEach((p, u) => {
        const pin = refs.current[u];
        if (!pin) return;
        const where = p && (only === null || only === u) ? viewport.clientOf(p) : null;
        if (!where || where.off) {
          if (pin.style.display !== 'none') pin.style.display = 'none';
          pin.dataset.at = '';
          return;
        }
        const [x, y] = [where.x - box.left, where.y - box.top];
        let stem = STEM;
        while (placed.some((o) => Math.abs(o.x - x) < 56 && Math.abs(o.y - o.stem - (y - stem)) < 16)) stem += 16;
        placed.push({ x, y, stem });
        pin.style.display = '';
        pin.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
        pin.style.setProperty('--stem', `${stem}px`);
        // The shorter in front, so a taller stem passes behind the names below it.
        pin.style.zIndex = String(1000 - stem);
        pin.dataset.at = `${Math.round(x)},${Math.round(y)}`;
      });
    };
    viewport.beforeRender.add(hook);
    return () => {
      viewport.beforeRender.delete(hook);
    };
  }, [viewportNow, units, only, into]);
  return (
    <>
      {units.map((unit, u) => (
        <div
          key={unit}
          ref={(el) => {
            refs.current[u] = el;
          }}
          className="absolute left-0 top-0"
          style={{ display: 'none' }}
          data-slot="schedule-pin"
          data-unit={unit}
        >
          {/* The point at the pin's foot; the stem and the name above it. */}
          <div className="absolute -left-px bottom-0 h-[var(--stem,20px)] w-0.5" style={{ background: hex(PLAY_COLOURS[u % PLAY_UNITS]) }} />
          <div className="absolute -left-1 -bottom-1 size-2 rounded-full border border-white" style={{ background: hex(PLAY_COLOURS[u % PLAY_UNITS]) }} />
          <div className="absolute bottom-[var(--stem,20px)] -translate-x-1/2 whitespace-nowrap rounded px-1 py-px text-[10px] font-semibold text-white shadow-sm" style={{ background: hex(PLAY_COLOURS[u % PLAY_UNITS]) }}>
            {unit}
          </div>
        </div>
      ))}
    </>
  );
}
