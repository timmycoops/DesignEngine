// The Schedule side (decision 0123, SS1): a third side round the view. Across its top a ribbon tab a part of the scenario
// (decision 0132), each tab its own groups after the Scenarios and Run groups, each part a page of its own filling the
// side; its scenarios and shared inputs down the left as a tree (0130, S2). The view, lent by Design while this side is
// in front, shows only where the pit matters: on Equipment above the path, and on Play, where the run plays on its
// table's solids with the timeline under it (back and on a period, drag the date, the units; Space plays, ← → step a
// period) and the reports beside it. One set of objects: the solids are the table's own, coloured where they're drawn,
// never written to, put back on leaving.
import { CopyPlus, Crosshair, MapPin, Pause, PencilLine, Play, Plus, SkipBack, StepBack, StepForward, Trash2 } from 'lucide-react';
import { type ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import type * as THREE from 'three/webgpu';
import { type ObjectSummary, type ScheduleResultsView, scheduleResults } from '@/bridge';
import { Choice, ok, refused, type Said, RightClickMenu, SaidLine, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { PLAY_LOOKS, play, type PlayLookName, setPlayLook, setPlaySpeed } from '@/viewport/schedulePlay';
import { lendView, returnView } from '@/viewport/viewHome';
import { useWorkspace } from '@/workspace/context';
import { onColourSide, pitInOwnColours, showOwnColours } from '@/workspace/colourSide';
import { blendNow, casesNow, onBlend, onCases, onRun, onTrucks, runNow, trucksNow, checkNow, focusNow, focusPart, onCheck, onPicked, partOfTab, pickSchedule, pickedSchedule, SCHEDULE_GROUPS, SCHEDULE_TABS, groupMark, groupNow, partOfGroup, tabMark, tabOfPart } from '@/workspace/scheduleSide';
import { casesLook, onCasesLook, setCasesLook } from '@/workspace/casesSheet';
import { publishDate, setDateGoer } from '@/workspace/scheduleDate';
import { dependenciesSheet, onDependenciesSheet } from '@/workspace/releaseSheet';
import { onSideChange, sideNow } from '@/workspace/sideNow';
import { FrameGroups, FrameRight, FrameSaid, FrameTools, FrameTop } from '@/workspace/Frame';
import { WhileShown } from '@/workspace/WhileShown';
import { ColourLegends } from './ColourLegends';
import { useColourThis, useNameFills } from './ColourThis';
import { inView } from './colourSums';
import { LayersPanel } from './LayersPanel';
import { dateWords } from './minedOut';
import { finishMoved } from './runAgain';
import { MakeGroups, PeriodNames, ShowGroup, useLiveGround } from './ScheduleGround';
import { RampCaption, useRamps } from './ScheduleRamps';
import { PickedAside, ScheduleReports } from './ScheduleReports';
import { ScheduleSetup } from './SchedulePanel';
import { ReleaseClock, ReleaseContext, ReleaseOf, useRelease } from './ScheduleRelease';
import { ScenarioTree, type TreeForm } from './ScenarioTree';
import { deadheadsAt } from './scheduleNow';
import { ranOf, runKeyOf, solidsKeyOf } from './scheduleRan';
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


const typing = (t: EventTarget | null) => {
  const e = t as HTMLElement | null;
  return !!e && (e.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(e.tagName));
};

export function ScheduleSidePanel() {
  const side = useSyncExternalStore(onSideChange, sideNow);
  const shown = side === 'schedule';
  const asked = useSyncExternalStore(onPicked, pickedSchedule);
  const { summary, viewportHost, playSchedule, played, setLayerVisible, viewportNow, colouring } = useWorkspace();
  const objects = useMemo(() => summary?.objects ?? [], [summary?.objects]);
  const schedules = objects.filter((o) => o.kind === 'schedule');
  const schedule = schedules.find((s) => s.id === asked) ?? schedules[0] ?? null;

  // The page the tab shows (decision 0132): Equipment with the pit above it, Play with the view filling the page, a shared
  // input's page, or a part's page filling the side with no view; with no scenario, the view and what to do first.
  const focus = useSyncExternalStore(onPicked, focusNow);
  const page: 'none' | 'equipment' | 'play' | 'input' | 'part' = !schedule ? 'none' : focus.kind === 'input' ? 'input' : focus.part === 'play' ? 'play' : focus.part === 'equipment' || focus.part === 'paths' ? 'equipment' : 'part';
  // A part's page opens the pit beside it while a row or a unit is shown on it (a rates row's Show).
  const [reachOn, setReachOn] = useState(false);
  // The release logic (0134) plays on the pit beside its sheet, in place of the run.
  const sheet = useSyncExternalStore(onDependenciesSheet, dependenciesSheet);
  const onRelease = page === 'part' && focus.kind === 'part' && focus.part === 'dependencies' && sheet === 'release';
  // The lines are written beside the pit: the cursor's drawn on it, and picked places made into one.
  const onLines = page === 'part' && focus.kind === 'part' && focus.part === 'dependencies' && sheet === 'lines';
  // Compare paints the pit beside its page by how many days sooner or later each block is dug (0137, CL3), in place of the run.
  const caseLook = useSyncExternalStore(onCasesLook, casesLook);
  const cases = useSyncExternalStore(onCases, casesNow);
  const comparing = page === 'part' && focus.kind === 'part' && focus.part === 'cases' && caseLook.sheet === 'compare' && (cases?.id === schedule?.id ? (cases?.cases ?? 0) : 0) > 0;
  // One of its cases played in place of its own run, on Play only: every other page is the scenario's.
  const playedCase = page === 'play' && schedule && caseLook.played?.schedule === schedule.id ? caseLook.played.name : null;
  const besideView = page === 'part' && (reachOn || onRelease || onLines || comparing);
  const withReports = page === 'play' || page === 'none';
  const withView = page === 'equipment' || page === 'play' || page === 'none' || besideView;

  // The view: lent to the stage while this side is in front on a page that shows it, back to Design otherwise.
  const stage = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const at = stage.current;
    if (!shown || !withView || !at) return;
    lendView(at, viewportHost);
    return () => returnView(at);
  }, [shown, withView, viewportHost]);

  // Play's own view shape, for a report's pictures taken from it; asked again once the run plays, as the view may come later than this.
  useEffect(() => {
    const viewport = viewportNow();
    viewport?.showsPlay(shown && page === 'play');
    return () => viewport?.showsPlay(false);
  }, [shown, page, played, viewportNow]);

  // The run readied to play whenever this side is in front with a schedule, again as its run or its solids' layers
  // change; stopped as the side goes, so Design shows the solids as they are.
  const runKey = schedule ? runKeyOf(objects, schedule.name) : '';
  const layersKey = (summary?.layers ?? []).map((l) => `${l.id}:${l.visible ? 1 : 0}`).join(',');
  const solidsKey = solidsKeyOf(summary);
  // Only once this side's list of what's on show is in front (SS5): before that, the view still shows Design's.
  const inFront = shown && (summary?.display.front ?? 'design') === 'schedule';
  const releasing = onRelease && inFront;
  const drawnKey = `${layersKey}|${solidsKey}`;
  const release = useRelease(schedule?.id ?? null, releasing, drawnKey);
  // While the release logic has the solids the run is let go, once: what's drawn changing is the release logic's to follow.
  // A planner's own colours on the pit in place of the run (decision 0140): the run is let go for them too.
  const ownColours = useSyncExternalStore(onColourSide, pitInOwnColours) && !releasing && !comparing;
  const letGo = releasing || comparing || ownColours;
  // A case is run from the setup as it stands, so it's readied again as any of that changes too.
  const caseKey = useMemo(
    () =>
      playedCase === null
        ? ''
        : objects
            .filter((o) => ['table', 'parameter_table', 'schedule'].includes(o.kind) && o.attributes.schedule === undefined)
            .map((o) => `${o.id}:${o.revision}`)
            .join(','),
    [playedCase, objects],
  );
  const runDrawn = letGo ? '' : `${playedCase === null ? runKey : caseKey}|${drawnKey}`;
  const [caseSaid, setCaseSaid] = useState<string | null>(null);
  useEffect(() => {
    setCaseSaid(null);
    if (!inFront || !schedule || letGo) {
      void playSchedule(null);
      return;
    }
    let live = true;
    void playSchedule(schedule.id, playedCase).then((e) => live && setCaseSaid(playedCase === null ? null : e));
    return () => {
      live = false;
    };
  }, [inFront, schedule?.id, letGo, playedCase, runDrawn, playSchedule]);
  useEffect(() => () => void playSchedule(null), [playSchedule]);
  const playedResults = played && played.schedule === schedule?.id && played.of === playedCase ? played.results : null;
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
    // Off Play the reports aren't on show, so they wait: read again once as Play opens, not after every edit to a path.
    if (!withReports || !playedResults || !base.current || partsKey === base.current.key) return;
    let live = true;
    void scheduleResults(playedResults.id, playedCase)
      .then((v) => live && v && setReread({ of: playedResults, key: partsKey, view: v }))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [partsKey, playedResults, withReports]);
  const results = playedResults && reread?.of === playedResults && partsKey !== base.current?.key ? reread.view : playedResults;

  const [playing, setPlaying] = useState(false);
  const [pinsInto, setPinsInto] = useState<HTMLDivElement | null>(null);
  // On Equipment the pit is above and the equipment under it takes the larger share (Equipment screen plan, decision 1),
  // the edge still dragged.
  const column = useRef<HTMLDivElement>(null);
  const [equipHeight, setEquipHeight] = useState<number | null>(null);
  const equipmentHeight = equipHeight ?? Math.max(320, Math.round((column.current?.clientHeight ?? 900) * 0.6));
  const [said, setSideSaid] = useState<Said | null>(null);
  // The newest line said wins the foot: the side's hushes the page's, the page's clears the side's.
  const [hush, setHush] = useState(0);
  const setSaid = (s: Said | null) => {
    setSideSaid(s);
    if (s) setHush((h) => h + 1);
  };
  // The frame's row of tools (0144; Tim, 20 December: the buttons in a ribbon as on Design): the open page puts its groups
  // there, the check and Run at the first bar's right, and what it said in the foot.
  const [ribbonAt, setRibbonAt] = useState<HTMLDivElement | null>(null);
  const [rightAt, setRightAt] = useState<HTMLSpanElement | null>(null);
  // Play's own groups (the clock, the look, pins and Follow, the speed), put there by the timeline.
  const [playRibbonAt, setPlayRibbonAt] = useState<HTMLDivElement | null>(null);
  const [saidAt, setSaidAt] = useState<HTMLSpanElement | null>(null);
  // The tree's New, Copy and Rename forms, asked for from the ribbon's Scenarios group or a right-click on the tree.
  const [form, setForm] = useState<TreeForm | null>(null);

  // Run again (SS3): the view and the date stay put, and the side says how the finish moved, once the run's results
  // come back to play.
  const lastEnd = useRef(new Map<string, number>());
  const ranNow = useRef<string | null>(null);
  useEffect(() => {
    if (!results || !schedule || results.id !== schedule.id || playedCase !== null) return;
    const was = lastEnd.current.get(schedule.id);
    lastEnd.current.set(schedule.id, results.end_hour);
    if (ranNow.current !== schedule.id) return;
    ranNow.current = null;
    if (was !== undefined) setSaid(ok(finishMoved(schedule.name, results, was)));
  }, [results, schedule, playedCase]);

  // The layers a run's solids are on, but none on show.
  const layerName = (id: string) => summary?.layers.find((l) => l.id === id)?.name ?? id;
  const notShown = (ids: readonly string[]) => ids.filter((id) => !summary?.layers.find((l) => l.id === id)?.visible);
  const releaseHidden = releasing ? notShown(release.layers) : [];
  const hiddenLayers = releasing ? (releaseHidden.length === release.layers.length ? releaseHidden : []) : played && played.solids === 0 ? notShown(played.solidLayers) : [];

  const hiddenByLegend = useMemo(() => objects.reduce((n, o) => n + (o.off_legend ? 1 : 0), 0), [objects]);
  const ran = !!schedule && !!ranOf(objects, schedule.name);
  // The tabs and the tree keep what the scenario's own run said while the release logic, Compare or a case has the solids.
  const lastResults = useRef<{ of: string; results: ScheduleResultsView } | null>(null);
  const ownResults = playedCase === null ? results : null;
  if (ownResults) lastResults.current = { of: `${schedule?.id}|${runKey}`, results: ownResults };
  const tabResults = ownResults ?? ((letGo || playedCase !== null) && lastResults.current?.of === `${schedule?.id}|${runKey}` ? lastResults.current.results : null);
  return (
    <div className="flex h-full min-h-0 flex-col text-xs" data-tool-panel="schedule-side" data-schedule={schedule?.name ?? ''} data-shown={shown ? 'yes' : 'no'} data-front={summary?.display.front ?? 'design'} data-solids={played?.schedule === schedule?.id ? played?.solids : 0} data-page={page}>
      {shown && (
        <ScheduleFrame schedule={schedule} results={tabResults} ran={ran} rightAt={setRightAt}>
          {/* New, Copy, Rename and Delete are the Scenario page's; elsewhere a right-click on the tree has them. */}
          {(!schedule || (focus.kind === 'part' && focus.part === 'settings')) && <ScenariosGroup schedule={schedule} form={form} onForm={setForm} say={setSaid} />}
          {/* The open page's own groups (units, path, output), put here by the page. */}
          <div ref={setRibbonAt} className="contents" data-slot="schedule-ribbon-scenario">
            {!schedule && <span className="self-center px-2 text-muted-foreground">New makes a scenario; its own buttons come here.</span>}
          </div>
          <div ref={setPlayRibbonAt} className="contents" data-slot="schedule-ribbon-play" />
        </ScheduleFrame>
      )}
      {shown && (
        <FrameSaid slot="schedule-foot">
          {said && (
            <span data-slot="schedule-side-said">
              <SaidLine said={said} inline />
            </span>
          )}
          <span ref={setSaidAt} data-slot="schedule-ribbon-said" />
        </FrameSaid>
      )}
      <div className="flex min-h-0 flex-1">
      {/* The tree and the scenario's page follow the project only while the side is in front; what lends the view and plays always does. */}
      <WhileShown shown={shown}>
        <SideLeft>
          <ScenarioTree picked={schedule} objects={objects} results={tabResults} say={setSaid} form={form} onForm={setForm} />
        </SideLeft>
      </WhileShown>
      <ReleaseOf.Provider value={schedule?.id ?? null}>
      <ReleaseContext.Provider value={release}>
      <div ref={column} className={cn('flex min-w-0 flex-1', besideView ? 'flex-row' : 'flex-col')} data-slot="schedule-column" data-equipment={page === 'equipment' ? 'yes' : 'no'} data-beside={besideView ? 'yes' : 'no'}>
        {withView && (
          <div className={cn('flex min-h-0', onRelease ? 'order-2 flex-1 border-l border-border' : besideView ? 'order-2 w-[42%] shrink-0 border-l border-border' : 'flex-1')}>
            <div className="view-panel relative min-h-0 min-w-0 flex-1 bg-[var(--view-background)]" data-slot="schedule-stage">
              <div ref={stage} className="absolute inset-0" />
              {shown && <StageTools />}
              <div ref={setPinsInto} className="pointer-events-none absolute inset-0 z-[5] overflow-hidden" data-slot="schedule-pins" />
              {releasing && <ReleaseClock key={schedule?.id} release={release} />}
              {ownColours && shown && (
                <>
                  <div className="absolute bottom-3 left-3 z-10 flex max-h-[calc(100%-4rem)] w-72 flex-col gap-2 overflow-auto" data-slot="stage-legends">
                    <ColourLegends />
                  </div>
                  <div className="absolute top-12 left-1/2 z-10 flex max-w-[80%] -translate-x-1/2 items-center gap-3 rounded-md border border-border bg-background/95 px-3 py-1.5 shadow-sm" role="status" data-slot="stage-own-colours">
                    <span>The pit is in your colours</span>
                    <TextButton tone="primary" onClick={() => showOwnColours(false)} data-slot="stage-play-again">
                      {ran ? 'Show the run again' : 'Put them away'}
                    </TextButton>
                  </div>
                </>
              )}
              {!ownColours && shown && hiddenByLegend > 0 && (
                <div className="absolute bottom-3 left-3 z-10 flex items-center gap-3 rounded-md border border-border bg-background/95 px-3 py-1.5 shadow-sm" role="status" data-slot="stage-hidden-rows">
                  <span>
                    {hiddenByLegend.toLocaleString()} solid{hiddenByLegend === 1 ? ' is' : 's are'} hidden by a colour legend
                  </span>
                  <TextButton tone="primary" onClick={() => void colouring.setHidden([])}>
                    Show {hiddenByLegend === 1 ? 'it' : 'them'}
                  </TextButton>
                </div>
              )}
              {playedCase !== null && schedule && !ownColours && <CaseNote name={playedCase} schedule={schedule.name} said={caseSaid} ready={results !== null} />}
              <StageNote schedule={schedule} ran={ran || playedCase !== null} releasing={onRelease || comparing || ownColours} results={results} hidden={hiddenLayers.map((id) => ({ id, name: layerName(id) }))} onShow={(id) => setLayerVisible(id, true)} />
            </div>
            {/* The reports follow the date beside the play (0123, point 9). */}
            {withReports && (results && played ? <ScheduleReports key={`${results.id}|${playedCase ?? ''}`} view={results} of={playedCase} /> : shown && <PickedAside />)}
          </div>
        )}
        {/* Kept while the run is ready, so the date carries from page to page (a row of the output takes it there); on show,
            its keys and pins and its groups on the ribbon, on Play only. */}
        {results && played && <Timeline key={results.id} results={results} of={playedCase} shown={shown} visible={page === 'play'} playing={playing} onPlaying={setPlaying} pinsInto={pinsInto} ribbonAt={playRibbonAt} basis={`${playedCase === null ? runKey : `${playedCase}|${caseKey}`}|${solidsKey}`} say={setSaid} />}
        {schedule && (
          <div className={cn('flex min-h-0 min-w-0 flex-col', page === 'equipment' ? 'shrink-0' : page === 'play' ? 'hidden' : onRelease ? 'w-[27rem] shrink-0' : 'flex-1', besideView && 'order-1')} data-slot="schedule-page-wrap">
            {page === 'equipment' && <DockEdge height={equipmentHeight} onHeight={setEquipHeight} />}
            <div className={cn('flex min-h-0 flex-col overflow-hidden bg-background', page === 'equipment' ? 'shrink-0 border-t border-border' : 'flex-1')} style={page === 'equipment' ? { height: equipmentHeight } : undefined} data-slot="schedule-page" data-page={page}>
              <WhileShown shown={shown}>
                <ScheduleSetup key={schedule.id} schedule={schedule} quiet={playing || !shown} onRan={() => (ranNow.current = schedule.id)} ribbonAt={ribbonAt} rightAt={rightAt} saidAt={saidAt} overlayAt={pinsInto} onReach={setReachOn} hush={hush} onSaid={() => setSideSaid(null)} />
              </WhileShown>
            </div>
          </div>
        )}
      </div>
      </ReleaseContext.Provider>
      </ReleaseOf.Provider>
      </div>
    </div>
  );
}

/**
 * The side's parts in the frame (decision 0144): its four groups along the first bar with how the run stands, the check
 * and Run at its right, then the open group's pages at the left of the row with the page's own tools after them. Each page
 * carries its mark (decision 0132, decision 1) from the check (a tick, how many to fix, a note) or, for Output, when the
 * run is done or that it's older than the setup; a group says how many are to fix on its pages. No page is lit while a
 * shared input's is open.
 */
function ScheduleFrame({ schedule, results, ran, rightAt, children }: { schedule: ObjectSummary | null; results: ScheduleResultsView | null; ran: boolean; rightAt: (at: HTMLSpanElement | null) => void; children: ReactNode }) {
  const focus = useSyncExternalStore(onPicked, focusNow);
  const group = useSyncExternalStore(onPicked, groupNow);
  const check = useSyncExternalStore(onCheck, checkNow);
  const blend = useSyncExternalStore(onBlend, blendNow);
  const trucks = useSyncExternalStore(onTrucks, trucksNow);
  const cases = useSyncExternalStore(onCases, casesNow);
  const run = useSyncExternalStore(onRun, runNow);
  const lines = schedule && check?.id === schedule.id ? check.lines : [];
  const on = schedule && focus.kind === 'part' ? tabOfPart(focus.part) : null;
  const of = <T extends { id: string }>(mark: T | null): T | null => (mark && mark.id === schedule?.id ? mark : null);
  const pages = SCHEDULE_TABS.map((t) => ({ ...t, mark: schedule ? tabMark(t.id, lines, results, ran, of(blend), of(trucks), of(cases), of(run)) : ({ mark: '', words: '', tip: '' } as const) }));
  const groups = SCHEDULE_GROUPS.map((g) => {
    const m = groupMark(pages.filter((p) => p.group === g.id));
    return { id: g.id, title: g.words, tip: m.tip ? `${g.tip}\n\n${m.tip}` : g.tip, toFix: m.words || undefined };
  });
  const changed = of(run)?.changed ?? null;
  return (
    <FrameTop slot="schedule-bar" data={{ schedule: schedule?.name ?? '' }}>
      <FrameGroups groups={groups} on={group} onPick={(g) => schedule && focusPart(schedule.id, partOfGroup(g))} label="The scenario's groups" mark="data-schedule-group" />
      <FrameRight>
        {schedule && (!ran || changed) && (
          <span
            className={cn('shrink-0 rounded border px-1.5', !ran ? 'border-border text-muted-foreground' : changed?.length ? 'border-warning text-warning' : 'border-ok/50 text-ok')}
            title={!ran ? 'Run writes its output' : changed?.length ? `${changed.join('\n')}\nRun it again` : 'Nothing it reads has changed since it last ran'}
            data-slot="schedule-date"
          >
            {!ran ? 'Not run yet' : changed?.length ? 'Out of date' : 'Up to date'}
          </span>
        )}
        <span ref={rightAt} className="contents" data-slot="schedule-right" />
      </FrameRight>
      <FrameTools
        slot="schedule-ribbon"
        start={
          <div className="contents" role="tablist" aria-label="The group's pages" data-slot="schedule-tabs" data-on={on ?? ''} data-open={group}>
            {pages.map((t) => (
              <button
                key={t.id}
                type="button"
                role="tab"
                aria-selected={t.id === on}
                disabled={!schedule}
                hidden={t.group !== group}
                title={t.mark.tip ? `${t.tip}\n\n${t.mark.tip}` : t.tip}
                className={cn(
                  'h-7 items-center gap-1.5 rounded-md px-2 text-[0.8rem] whitespace-nowrap outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-40',
                  t.group === group && 'flex',
                  t.id === on ? 'bg-selection font-semibold text-primary' : 'text-foreground hover:bg-accent',
                )}
                onClick={() => schedule && focusPart(schedule.id, partOfTab(t.id))}
                data-slot="scenario-tab"
                data-part={t.id}
                data-group-of={t.group}
                data-mark={t.mark.mark}
              >
                {t.words}
                {t.mark.words && (
                  <span
                    className={cn('rounded-full px-1.5 text-[10px] leading-4 font-semibold', t.mark.mark === 'fix' ? 'bg-destructive text-white' : t.mark.mark === 'note' ? 'bg-warning/15 text-warning' : t.mark.mark === 'ok' ? 'bg-ok/15 text-ok' : 'bg-muted text-muted-foreground')}
                    data-slot="scenario-tab-mark"
                  >
                    {t.mark.words}
                  </span>
                )}
              </button>
            ))}
          </div>
        }
      >
        {children}
      </FrameTools>
    </FrameTop>
  );
}

/**
 * The Scenario page's first group, there with no scenario too (Tim, 20 December: the Schedule side's buttons across its
 * top, as Design's): New and Copy open their forms under the tree's Scenarios head, Rename its name in the tree,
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

/** Which case plays in place of the scenario's own run, and the way back to it. */
function CaseNote({ name, schedule, said, ready }: { name: string; schedule: string; said: string | null; ready: boolean }) {
  return (
    <div className="absolute top-12 left-1/2 z-10 flex max-w-[80%] -translate-x-1/2 items-center gap-3 rounded-md border border-border bg-background/95 px-3 py-1.5 shadow-sm" role="status" data-slot="playing-case" data-case={name} data-state={said ? 'refused' : ready ? 'playing' : 'running'}>
      <span className={said ? 'text-destructive' : undefined}>
        {said ?? (
          <>
            {ready ? 'Playing' : 'Running'} <b>{name}</b>, a case of {schedule}
            {ready ? '. Nothing is saved' : '…'}
          </>
        )}
      </span>
      <TextButton tone="primary" onClick={() => setCasesLook({ played: null })} data-slot="playing-case-back">
        Back to {schedule}
      </TextButton>
    </div>
  );
}

/** What the stage says over the view when there's nothing to play: no schedule, not run, or its solids not on show. */
function StageNote({ schedule, ran, releasing, results, hidden, onShow }: { schedule: ObjectSummary | null; ran: boolean; releasing: boolean; results: ScheduleResultsView | null; hidden: { id: string; name: string }[]; onShow: (layer: string) => void }) {
  const box = 'absolute left-1/2 top-12 z-10 -translate-x-1/2 rounded-md border border-border bg-background/95 px-3 py-1.5 shadow-sm';
  if (!schedule) return <div className={box}>No scenarios yet: New under Scenarios on the left makes one.</div>;
  if (!ran && !releasing) return <div className={box} data-slot="schedule-not-run">{schedule.name} hasn't been run: set it up on its tabs and Run, and it plays here.</div>;
  if (!results && !releasing) return null;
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

/** The edge between the pit and the equipment: dragged to give either more room. */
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
  return <div className="h-1 shrink-0 cursor-row-resize bg-border hover:bg-primary/40" onPointerDown={drag} title="Drag: more room for the pit or for the equipment" />;
}

// ---- The timeline -----------------------------------------------------------------------------------------------------

/**
 * The timeline under the view: play and pause, back and on a period, the date dragged, the speed, Follow the work, and
 * each unit's colour with what it digs now (a click shows that unit's solids only). One number a frame goes to the GPU,
 * the time; the words change a few times a second.
 */
function Timeline({ results, of, shown, visible, playing, onPlaying, pinsInto, ribbonAt, basis, say }: { results: ScheduleResultsView; of: string | null; shown: boolean; visible: boolean; playing: boolean; onPlaying: (on: boolean) => void; pinsInto: HTMLDivElement | null; ribbonAt: HTMLElement | null; basis: string; say: (said: Said) => void }) {
  const { viewportNow, played } = useWorkspace();
  // Each unit in its legend's colour (decision 0140), on the pit as it plays, its pin and its name here.
  const fills = useNameFills('Digger', results.units);
  useEffect(() => viewportNow()?.colourPlay(fills.map(inView)), [played, fills, viewportNow]);
  const byDigger = useColourThis()({ from: 'run', schedule: results.id, what: 'digger' });
  const live = useLiveGround(results, of, basis, shown && visible, say);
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
  const ramps = useRamps(results.id, { off: null, of }, shown && visible, basis, () => time.current);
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
      publishDate(time.current, time.current > 0 ? dateWords(results.start, time.current) : '');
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
  // Leaving the side pauses it, and leaving Play.
  useEffect(() => {
    if (!shown || !visible) setRunning(false);
  }, [shown, visible, setRunning]);
  useEffect(
    () => () => {
      running.current = false;
      onPlaying(false);
    },
    [onPlaying],
  );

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
        publishDate(time.current, time.current > 0 ? dateWords(results.start, time.current) : '');
        frames = 0;
        since = at;
      }
    };
    viewport.beforeRender.add(hook);
    return () => {
      viewport.beforeRender.delete(hook);
    };
  }, [fixed, shown, viewportNow, setRunning]);

  // Space plays (a tap: held and dragged, it pans the view); ← → step a period. Only while Play is in front.
  useEffect(() => {
    if (!shown || !visible) return;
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
  }, [shown, visible, back, on, toggle]);

  const periodAt = Math.max(0, after(edges, now.t) - 1);
  const date = new Date(fixed.origin + now.t * 3_600_000).toLocaleDateString('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });
  const yearEdges = fixed.years?.edges ?? [];
  // A tick a year; a name every few years on a long schedule, a dozen or so across.
  const yearEvery = Math.max(1, Math.ceil(yearEdges.length / 12));

  const walking = deadheadsAt(results, now.t);
  return (
    <div className={cn('flex shrink-0 flex-col gap-1 border-t border-border bg-card px-2 py-1.5', !visible && 'hidden')} data-slot="schedule-timeline" data-end={fixed.end} data-time={now.t} data-playing={playing ? 'yes' : 'no'} data-visible={visible ? 'yes' : 'no'} data-ground={live.surface === null ? 'none' : live.ground} data-outlines={live.outlines === 'shown' ? live.periods.length : live.outlines}>
      <div className="flex items-center gap-1">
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
        <span className="w-12 text-right tabular-nums text-muted-foreground" title="Frames a second">
          {Math.round(now.fps)} fps
        </span>
      </div>
      <RampCaption ramps={ramps} className="px-0.5" />
      <RightClickMenu menuFor={() => (of === null ? { kind: 'digger', title: 'Digger', lines: [byDigger.line] } : null)}>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5" data-slot="timeline-units">
        {results.units.map((unit, u) => {
          const list = fixed.byUnit[u];
          const k = after(fixed.unitStarts[u], now.t) - 1;
          const task = k >= 0 ? list[k] : undefined;
          const working = task !== undefined && results.tasks.finish[task] > now.t;
          const words = working ? results.leaves[results.tasks.leaf[task]]?.join(' ') : walking[u] ? 'deadhead' : 'idle';
          return (
            <button
              type="button"
              key={unit}
              className={cn('flex min-w-0 max-w-64 items-center gap-1 rounded px-0.5 text-left hover:bg-accent', only === u && 'ring-1 ring-ring')}
              title={`Click: ${unit}'s solids only; again, every unit's`}
              onClick={() => setOnly(only === u ? null : u)}
              data-slot="timeline-unit"
              data-unit={unit}
            >
              <span className="inline-block size-2.5 shrink-0 rounded-sm" style={{ background: fills[u] }} />
              <span className="font-medium">{unit}</span>
              <span className={cn('truncate', !working && 'text-muted-foreground')}>{words}</span>
            </button>
          );
        })}
      </div>
      </RightClickMenu>
      {ribbonAt &&
        visible &&
        createPortal(
          <>
            <RibbonGroup name="Play" slot="schedule-play-group">
              <RibbonRow>
                <RibbonButton icon={<SkipBack />} onClick={() => goTo(0)} title="Back to the start" slot="timeline-start">
                  Start
                </RibbonButton>
                <RibbonButton icon={<StepBack />} onClick={back} title="Back a period (←)" slot="timeline-back">
                  Back
                </RibbonButton>
                <RibbonButton icon={playing ? <Pause /> : <Play />} primary onClick={toggle} title={playing ? 'Pause (Space)' : 'Play (Space)'} slot="timeline-play">
                  {playing ? 'Pause' : 'Play'}
                </RibbonButton>
                <RibbonButton icon={<StepForward />} onClick={on} title="On a period (→)" slot="timeline-on">
                  Next period
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Look" slot="schedule-look-group">
              <RibbonRow>
                <Select className="h-7 w-28 self-center" aria-label="How the schedule looks" title={LOOKS.find((l) => l.id === look)?.tip} value={look} onChange={(e) => setLook(e.target.value as PlayLookName)} data-slot="timeline-look">
                  {LOOKS.map((l) => (
                    <option key={l.id} value={l.id}>
                      {l.label}
                    </option>
                  ))}
                </Select>
              </RibbonRow>
            </RibbonGroup>
            <ShowGroup live={live} ramps={ramps} say={say} />
            <RibbonGroup name="Follow" slot="schedule-follow-group">
              <RibbonRow>
                <RibbonButton icon={<MapPin />} pressed={pins} onClick={() => setPins(!pins)} title="Pins: one over each unit, on the block it digs" slot="timeline-pins">
                  Pins
                </RibbonButton>
                <RibbonButton icon={<Crosshair />} pressed={follow} onClick={() => setFollow(!follow)} title="Follow the work: the view slides to where the units are digging, its angle and distance kept" slot="timeline-follow">
                  Follow
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Speed" slot="schedule-speed-group">
              <RibbonRow>
                <Select className="h-7 w-52 self-center" aria-label="How fast it plays" value={speed} onChange={(e) => setSpeed(e.target.value)} data-slot="timeline-speed">
                  {SPEEDS.map((sp) => (
                    <option key={sp.id} value={sp.id}>
                      {sp.label}
                    </option>
                  ))}
                </Select>
              </RibbonRow>
            </RibbonGroup>
            <MakeGroups results={results} of={of} live={live} say={say} />
          </>,
          ribbonAt,
        )}
      {pinsInto && live.periods.length > 0 && shown && visible && createPortal(<PeriodNames periods={live.periods} into={pinsInto} />, pinsInto)}
      {pinsInto && pins && shown && visible && createPortal(<Pins units={results.units} fills={fills} only={only} into={pinsInto} />, pinsInto)}
    </div>
  );
}

/**
 * A pin over each unit, on the top of the block it's shown digging (as the view shows it, with the half-second floor),
 * in its colour; none for a unit at rest, or past the edge of the view. Moved each frame without React: a style a pin.
 */
/** A pin's stem, in pixels, before any is raised clear of another's name. */
const STEM = 20;

function Pins({ units, fills, only, into }: { units: readonly string[]; fills: readonly string[]; only: number | null; into: HTMLDivElement }) {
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
          <div className="absolute -left-px bottom-0 h-[var(--stem,20px)] w-0.5" style={{ background: fills[u] }} />
          <div className="absolute -left-1 -bottom-1 size-2 rounded-full border border-white" style={{ background: fills[u] }} />
          <div className="absolute bottom-[var(--stem,20px)] -translate-x-1/2 whitespace-nowrap rounded px-1 py-px text-[10px] font-semibold text-white shadow-sm" style={{ background: fills[u] }}>
            {unit}
          </div>
        </div>
      ))}
    </>
  );
}
