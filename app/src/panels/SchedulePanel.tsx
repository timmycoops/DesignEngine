import { BookmarkPlus, CalendarPlus, Copy, CopyPlus, Eye, FileUp, SquareArrowOutUpRight, Grid3x3, Link2, ListPlus, Plus, RotateCw, Scissors, SquareFunction, Trash2, TriangleAlert, UserMinus, UserPlus, X } from 'lucide-react';
import { createContext, type ReactNode, useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/design-system/ui/dropdown-menu';
import { type CheckLineView, type ObjectSummary, type RecordsReport, recordsPreview, scheduleLoop, scheduleNamesOnPit, schedulePathMap, scheduleReach, scheduleRunState, type ScheduleSetupView, scheduleSetup, type SetupTableView, type UpdateRecordsParams } from '@/bridge';
import { CellInput, Check, Choice, ObjectMenu, ok, PanelButton, refused, type Said, SaidLine, Select, TextButton, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { openItem } from '@/workspace/tablesSide';
import { focusInput, focusNow, focusPart, lastSetupPart, onPicked, onTree, OWNED_PARTS, PART_WORDS, pickSchedule, publishCheck, publishRun, SCENARIO_PARTS, type InputRole, type ScenarioPart, scheduleOwnerOf, treeNow } from '@/workspace/scheduleSide';
import { showBlendSheet } from '@/workspace/blendSheet';
import { showDumpsSheet } from '@/workspace/dumpsSheet';
import { showCostsSheet } from '@/workspace/costsSheet';
import { showHaulsSheet } from '@/workspace/haulsSheet';
import { showTrucksSheet } from '@/workspace/trucksSheet';
import { setCasesLook } from '@/workspace/casesSheet';
import { BlendPage, BlendRibbon, type BlendHeld, type BlendLook, NEW_BLEND_LOOK, useBlend, WashabilityPage } from './ScheduleBlend';
import { startingSurfaces } from './minedOut';
import { besideRun, ranOf } from './scheduleRan';
import { DumpsPage, useDumps } from './ScheduleDumps';
import { CostsPage, useCosts } from './ScheduleCosts';
import { HaulsPage, useHauls } from './ScheduleHauls';
import { TrucksPage, useTrucks } from './ScheduleTrucks';
import { CasesPage, useCases } from './ScheduleCases';
import { ReportSheet } from './ReportSheet';
import { CaseNumberDialog, type NumberAsk, NumberMenu } from './CaseNumber';
import { numberCell, partWords } from './caseSums';
import { NEW_LOOK, ResultsBody, type ResultsLook, ResultsRibbon, useResultsView } from './ScheduleResults';
import { RibbonButton, RibbonGroup, RibbonRow } from './TableRibbon';
import { FrameRun } from '@/workspace/Frame';
import { usedSaid, useNameUses } from './PathOptions';
import type { PathPadHandle } from './PathPad';
import { DependencyLines, RULE_COLOURS } from './DependencyPad';
import { colourAt, WANTS_NAME } from './nameLook';
import { ReleasePanel } from './ScheduleRelease';
import { lineGaps } from './releaseSteps';
import { dependenciesSheet, type DependenciesSheet, onDependenciesSheet, showDependenciesSheet } from '@/workspace/releaseSheet';
import { NamedRanges, type PathEdit, type PathShown, unitLines, UnitPath, usePathsView } from './SchedulePath';
import { AcrossUnits, PitBar } from './SchedulePit';
import { coverBars, pitLabels } from './pitPaint';
import { nextLine } from './pathLines';
import { fmt, numbered, periodWords as monthWords, unitName } from './format';
import { NOT_YET, useNameFills } from './ColourThis';
import { inView } from './colourSums';
import { GroupsPlan, useGroupsPlan } from './ScheduleGroupsPlan';
import { paramColumns } from './scheduleGroups';
import { cellsNaming, freeName, INPUT_WORDS, type PartRows, paramsOnGrouping, rangedParameterCsv, RATES_SHOW_WORDS, RATES_SHOWS, type RatesShow, ratesGrid, ratesOrder, ratesToFix, rulesOfKind, rulesOfProcess, USUAL_PERIODS } from './schedulePages';
import { revisionsOf } from './objectsOnce';

/** What the Tables side's schedule page was asked for with: kept for older callers, which open the Schedule side now. */
export const ALL_SCHEDULES = 'all-schedules';

// ---- A new schedule ---------------------------------------------------------------------------------------------------

/**
 * New schedule (decision 0120; on the Schedule side's list, 0123): its name, the table it schedules and its start; made
 * with its setup tables empty beside it, then picked.
 */
export function NewScheduleForm({ onMade, onCancel }: { onMade: (id: string) => void; onCancel: () => void }) {
  const { summary, runRecord } = useWorkspace();
  const objects = summary?.objects ?? [];
  // A scenario's own tables aren't one to dig from (0130).
  const tables = objects.filter((o) => o.kind === 'table' && !o.objects_own && !scheduleOwnerOf(o, objects));
  const [name, setName] = useState('');
  const [table, setTable] = useState('');
  const [start, setStart] = useState(`${new Date().getFullYear() + 1}-01-01`);
  const [said, setSaid] = useState<Said | null>(null);
  const make = async () => {
    const outcome = await runRecord('schedule.new', { name: name.trim(), ...(table ? { table } : {}), ...(start.trim() ? { start: start.trim() } : {}) });
    if (outcome.error) return setSaid(refused(outcome.error));
    const made = outcome.record?.outputs.find((o) => o.change === 'created' && o.name === name.trim());
    setName('');
    if (made) onMade(made.id);
    else setSaid(ok(outcome.record?.messages?.[0] ?? 'Made'));
  };
  return (
    <div className="flex flex-col gap-1.5 rounded-md border border-border p-2" data-slot="schedule-new">
      <span className="font-semibold">New schedule</span>
      <TextInput label="Its name" placeholder="Base" value={name} onChange={setName} />
      <Select className="h-7" aria-label="The table it schedules" value={table} onChange={(e) => setTable(e.target.value)}>
        <option value="">the table: pick later</option>
        {tables.map((t) => (
          <option key={t.id} value={t.id}>
            {t.name}
          </option>
        ))}
      </Select>
      <TextInput label="Its start, yyyy-mm-dd: its site calendar's first date" value={start} onChange={setStart} />
      <div className="flex items-center gap-1">
        <PanelButton variant="default" disabled={!name.trim()} onClick={() => void make()} data-slot="schedule-make" title="The schedule, with its setup tables made empty beside it (a site calendar of 24 h from its start), on the Schedules layer">
          <Plus className="size-3" /> Make it
        </PanelButton>
        <PanelButton onClick={onCancel}>Cancel</PanelButton>
      </div>
      <SaidLine said={said} />
    </div>
  );
}

// ---- The setup page -------------------------------------------------------------------------------------------------

type View = 'setup' | 'results' | 'blend' | 'play';

/** The picked unit's tabs under the pit (0131, decision 11). */
type UnitTab = 'path' | 'processes' | 'specifications';
/** What the page shows (0130, S2; a ribbon tab a part, 0132): a part of the scenario, or a shared calendar or downtime. */
type Show = Exclude<ScenarioPart, 'results' | 'blend' | 'play' | 'paths'> | InputRole;
/** The pages that put their own groups on the ribbon (0132, P2 and P3); a shared input's page does too. */
const PAGE_GROUPS: readonly Show[] = ['processes', 'rates', 'dumps', 'hauls', 'trucks', 'costs', 'dependencies', 'groups', 'periods', 'fields', 'reports', 'cases'];

/** Reporting's sheets (0132, decision 6), and the reports made of a run (0138, RP4). */
type ReportingSheet = 'periods' | 'fields' | 'reports';
const REPORTING_SHEETS: readonly ReportingSheet[] = ['periods', 'fields', 'reports'];
const REPORTING_WORDS: Record<ReportingSheet, string> = { periods: 'Periods', fields: 'Fields', reports: 'Report' };

/** The Groups page's two sheets (0133, decision 7), and the one left open. */
/** The Dependencies page's sheets (0134): the rules, and their release logic on the pit. */
const DEPENDENCIES_SHEETS: readonly DependenciesSheet[] = ['lines', 'table', 'release'];
const DEPENDENCIES_WORDS: Record<DependenciesSheet, string> = { lines: 'Lines', table: 'Table', release: 'Release logic' };

const GROUPS_SHEETS: readonly ('groups' | 'sorts')[] = ['groups', 'sorts'];
const GROUPS_WORDS: Record<'groups' | 'sorts', string> = { groups: 'Groups', sorts: 'Sorts' };
let groupsSheetWas: 'groups' | 'sorts' = 'groups';

/** A rates row, a paths row, a dependencies row (each its number in its table, from 1) or a unit shown on the pit
 * (decision 0123, SS3; 0132, P2). */
type Reach =
  | { ratesRow: number; pathRow?: undefined; unit?: undefined; ruleRow?: undefined }
  | { pathRow: number; ratesRow?: undefined; unit?: undefined; ruleRow?: undefined }
  | { unit: string; ratesRow?: undefined; pathRow?: undefined; ruleRow?: undefined }
  | { ruleRow: number; ratesRow?: undefined; pathRow?: undefined; unit?: undefined; loop?: undefined }
  /** The loop the dependencies make (0134, DP3). */
  | { loop: true; ruleRow?: undefined; ratesRow?: undefined; pathRow?: undefined; unit?: undefined }
  /** A level's shared names, or one of them, and what wants one (0134, DP4). */
  | { names: string; only: string | null; ruleRow?: undefined; ratesRow?: undefined; pathRow?: undefined; unit?: undefined };
const NONE_DRAWN: readonly string[] = [];
const ReachContext = createContext<{ asked: Reach | null; ask: (r: Reach | null) => void; ids: readonly string[] } | null>(null);
const sameReach = (a: Reach | null, b: Reach | null) => !!a && !!b && a.ratesRow === b.ratesRow && a.pathRow === b.pathRow && a.unit === b.unit && a.ruleRow === b.ruleRow && ('loop' in a && a.loop) === ('loop' in b && b.loop) && ('names' in a ? 'names' in b && a.names === b.names && a.only === b.only : !('names' in b));

/** A Show on the pit toggle: lit while its reach is shown. */
function ShowReach({ reach, label, row }: { reach: Reach; label: string; row?: boolean }) {
  const r = useContext(ReachContext);
  if (!r) return null;
  const on = sameReach(r.asked, reach);
  return (
    <TextButton tone={on ? 'primary' : 'plain'} className={cn(on && 'font-semibold')} title={on ? 'Showing on the pit: click to put the play back' : label} onClick={() => r.ask(on ? null : reach)} data-slot="schedule-show-reach" data-on={on ? 'yes' : 'no'} data-row={reach.ratesRow} data-rule-row={reach.ruleRow} data-path-row={reach.pathRow} data-unit={reach.unit}>
      <Eye className="size-3" />
      {row ? '' : on ? ' Shown on the pit' : ' Show on the pit'}
    </TextButton>
  );
}
const RESULT_TIPS: Record<string, string> = {
  output: 'Every task: unit, process, block, what it did, hours, rate, start and finish, why then; its periods cut from it when shown',
  events: 'Every task: unit, start, finish, rate, the rates row that let it',
  'by month': 'Quantities and hours a month',
  'by quarter': 'Quantities and hours a quarter',
  'by year': 'Quantities and hours a year',
  dumps: 'Each dump block: its room, what was tipped, when it opened and when it was full',
  'by leaf': "Each leaf's start and finish, to colour its solids by when it's dug",
};

/** The setup view, read again whenever an object changes, or when asked (`reload`). */
function useSetupView(id: string): { view: ScheduleSetupView | null; error: string | null; reload: () => Promise<ScheduleSetupView | null> } {
  const { summary } = useWorkspace();
  const [view, setView] = useState<ScheduleSetupView | null>(null);
  // Read after an edit and again as the project's list changes, mostly the same view: the one shown is kept then, so
  // nothing that hangs on it is asked twice.
  const show = (v: ScheduleSetupView) => setView((was) => (was && was.id === v.id && was.generation === v.generation && was.logged === v.logged ? was : v));
  const [error, setError] = useState<string | null>(null);
  const changed = revisionsOf(summary?.objects);
  useEffect(() => {
    let live = true;
    scheduleSetup(id)
      .then((v) => live && (show(v), setError(null)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [id, changed]);
  const reload = async () => {
    try {
      const v = await scheduleSetup(id);
      show(v);
      return v;
    } catch (e) {
      setError(String(e));
      return null;
    }
  };
  return { view, error, reload };
}

/**
 * What a setup page edits with: a table's rows written whole, and what it said. `next` is given the table's rows as they
 * are when its turn comes, as the edits before it left them: writes go one at a time, each reading the setup back
 * before the next, so two quick edits never write over each other.
 */
type Edit = PathEdit;

/**
 * A scenario's setup and results (decision 0120, workstream 2), under the view on the Schedule side (0123), built a unit
 * at a time. Its head says the table it schedules and the part shown, picked in the tree on the left (0130, S2): its
 * Settings, a unit's card under Equipment, the processes, all rates, the dependencies (D1, a row a rule, each rule's
 * links counted live) or the groups, or a shared calendar or downtime read through it; the ribbon runs it, and Results
 * (the tree's Results part too) opens the tables its last run wrote. Every edit writes the setup table's rows whole
 * (`table.set_rows`, one undo), and the check beside it is worked again from the engine on every change.
 */
export function ScheduleSetup({ schedule, quiet = false, onRan, ribbonAt, rightAt, saidAt, overlayAt = null, onReach, hush = 0, onSaid }: { schedule: ObjectSummary; quiet?: boolean; onRan?: () => void; ribbonAt: HTMLElement | null; rightAt: HTMLElement | null; saidAt: HTMLElement | null; overlayAt?: HTMLElement | null; onReach?: (on: boolean) => void; hush?: number; onSaid?: () => void }) {
  const { runRecord, openTool, viewportNow, summary } = useWorkspace();
  const { view, error, reload } = useSetupView(schedule.id);
  const latest = useRef<ScheduleSetupView | null>(null);
  latest.current = view;
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const focus = useSyncExternalStore(onPicked, focusNow);
  const tab: View = focus.kind === 'part' && focus.part === 'results' ? 'results' : focus.kind === 'part' && focus.part === 'blend' ? 'blend' : focus.kind === 'part' && focus.part === 'play' ? 'play' : 'setup';
  const setTab = (next: View) => focusPart(schedule.id, next === 'setup' ? lastSetupPart() : next);
  const show: Show = focus.kind === 'input' ? focus.role : focus.part === 'results' || focus.part === 'blend' || focus.part === 'play' ? 'settings' : focus.part === 'paths' ? 'equipment' : focus.part;
  // The old Paths part opens Equipment's Across units (decision 0132, decision 8).
  const acrossAsked = focus.kind === 'part' && focus.part === 'paths';
  const [reach, setReach] = useState<Reach | null>(null);
  /** The solids of the reach on show. */
  const [reachIds, setReachIds] = useState<readonly string[]>([]);
  const [pick, setPick] = useState<string | null>(null);
  // The check beside the Scenario page; on the other pages it steps aside until Check asks for it, the tabs' marks saying
  // what to fix meanwhile (Equipment screen plan, decision 1; 0132).
  const [checkOn, setCheckOn] = useState(true);
  const [checkElsewhere, setCheckElsewhere] = useState(false);
  const [said, setSaid] = useState<Said | null>(null);
  // One line said in the foot, the newest: the side's own (the tree's) hushes this page's, and this page's the side's.
  useEffect(() => {
    if (hush) setSaid(null);
  }, [hush]);
  useEffect(() => {
    if (said) onSaid?.();
  }, [said]);
  const [running, setRunning] = useState(false);
  const [look, setLook] = useState<ResultsLook>(NEW_LOOK);
  const [unitTab, setUnitTab] = useState<UnitTab>('path');
  const [pathRow, setPathRow] = useState<number | null>(null);
  const [naming, setNaming] = useState<number | null>(null);
  const [hoverRow, setHoverRow] = useState<number | null>(null);
  const [pathShown, setPathShown] = useState<PathShown>('text');
  const pad = useRef<PathPadHandle | null>(null);
  const [across, setAcross] = useState(false);
  const [pitSlot, setPitSlot] = useState<HTMLElement | null>(null);
  const [pageSlot, setPageSlot] = useState<HTMLElement | null>(null);
  const onTrucksPage = tab === 'setup' && show === 'trucks' && !quiet;
  const results = useResultsView(tab === 'results' || onTrucksPage ? schedule.id : null);
  // Each unit in its legend's colour (decision 0140), before a run and after.
  const diggers = useNameFills('Digger', view ? unitsOf(view).map((u) => u.name) : []);
  const [blendLook, setBlendLook] = useState<BlendLook>(NEW_BLEND_LOOK);

  // Every edit waits for the one before it, so rows written whole never cross.
  const inTurn = (work: () => Promise<boolean>) => {
    const turn = queue.current.then(work);
    queue.current = turn.catch(() => undefined);
    return turn;
  };
  const edit: Edit = {
    write: (t, next, more = []) =>
      inTurn(async () => {
        const now = latest.current?.tables.find((x) => x.id === t.id) ?? t;
        // Columns the table hasn't yet go after its own, each row padded for them (0131: older Paths tables get the new
        // columns as they're first written).
        const extra = more.filter((c) => colIndex(now, c) < 0);
        const rows = next(now.rows.map((r) => [...r, ...extra.map(() => '')]));
        const own = now.columns.filter((c) => !c.calculated);
        const at = [...own.map((c) => now.columns.indexOf(c)), ...extra.map((_, k) => now.columns.length + k)];
        const outcome = await runRecord('table.set_rows', { table: now.id, columns: [...own.map((c) => c.name), ...extra], rows: rows.map((r) => at.map((i) => r[i] ?? '')) });
        if (outcome.error) {
          setSaid(refused(outcome.error));
          return false;
        }
        setSaid(ok(`${outcome.record?.messages?.[0] ?? 'Written'}; one undo puts it back`));
        const read = await reload();
        if (read) latest.current = read;
        return true;
      }),
    run: (command, params) =>
      inTurn(async () => {
        const outcome = await runRecord(command, params);
        if (outcome.error) {
          setSaid(refused(outcome.error));
          return false;
        }
        setSaid(ok(`${outcome.record?.messages?.[0] ?? 'Done'}; one undo puts it back`));
        const read = await reload();
        if (read) latest.current = read;
        return true;
      }),
    say: setSaid,
  };

  // The blend (0135, CB2): kept here, not on its tab, so a run from any page is blended with it.
  const ran = !!ranOf(summary?.objects ?? [], schedule.name);
  const blend = useBlend(view, tab === 'blend' && !quiet, ran, inTurn, setSaid);
  const dumps = useDumps(view, tab === 'setup' && show === 'dumps' && !quiet);
  const hauls = useHauls(view, tab === 'setup' && show === 'hauls' && !quiet);
  const costs = useCosts(view, tab === 'setup' && show === 'costs' && !quiet);
  /** The way a load went is on the pit (0139, DH4). */
  const [haulOn, setHaulOn] = useState(false);
  const trucks = useTrucks(view);
  useRunState(view);
  // Its cases and levers (0137, CL2), and the number being picked for one: from any page, so kept here.
  const cases = useCases(view);
  const [asking, setAsking] = useState<NumberAsk | null>(null);
  const [casesRunning, setCasesRunning] = useState(false);

  // Playing, or the side put away: the reach goes, so the play (or Design) shows as it is; another page, too.
  useEffect(() => {
    if (quiet) setReach(null);
  }, [quiet]);
  useEffect(() => setReach(null), [tab, show]);
  // A page without the view opens the pit beside it while a reach is shown (0132, decision 4).
  useEffect(() => onReach?.(reach !== null || haulOn), [reach, haulOn, onReach]);
  // A row or a unit shown on the pit: asked again as the setup changes, put back as it's let go or the dock goes.
  // The pit's paint on Equipment (S6c) is its own: only a reach shown here is put back here.
  const reachWas = useRef(false);
  const reachSaid = useRef<Said | null>(null);
  const sayReach = (s: Said) => setSaid((reachSaid.current = s));
  useEffect(() => {
    if (!reach || !view) {
      if (reachWas.current) viewportNow()?.showReach(null);
      reachWas.current = false;
      // What it said goes with it, unless something else has been said since.
      setSaid((s) => (s === reachSaid.current ? null : s));
      return;
    }
    reachWas.current = true;
    let live = true;
    if ('names' in reach) {
      const { names: level, only } = reach;
      scheduleNamesOnPit(view.id, level)
        .then((r) => {
          if (!live) return;
          // Each name its colour, or one asked for alone; what wants a name always red, and what needs none laid flat.
          const one = only === null ? -1 : r.names.findIndex((x) => same(x, only));
          const keep = r.ids.flatMap((id, k) => (one < 0 || r.of[k] === one || r.of[k] < 0 ? [[id, r.of[k]] as const] : []));
          const paint = new Map(keep.map(([id, k]) => [id, k < 0 ? WANTS_NAME : colourAt(k)]));
          setReachIds(keep.map(([id]) => id));
          viewportNow()?.showReach({ levelOf: new Map(keep.map(([id]) => [id, 2])), colour: colourAt(0), paint, flat: keep.length > 0 });
          const what = one >= 0 ? `${r.names[one]} on the pit` : `${r.names.length} shared name${r.names.length === 1 ? '' : 's'} on the pit: ${numbered(r.leaves[0], 'leaf', 'leaves')} named`;
          sayReach(ok(`${what}${r.leaves[1] ? `; ${numbered(r.leaves[1], 'leaf wants', 'leaves want')} a name, in red` : ''}`));
        })
        .catch((e) => {
          if (!live) return;
          setReach(null);
          setSaid(refused(String(e)));
        });
      return () => {
        live = false;
      };
    }
    const asked = 'loop' in reach && reach.loop ? scheduleLoop(view.id).then((l) => l?.reach ?? { ids: [], level: [], leaves: [0, 0] as [number, number], said: 'The dependencies make no loop now' }) : scheduleReach(view.id, reach);
    asked
      .then((r) => {
        if (!live) return;
        const levelOf = new Map(r.ids.map((id, k) => [id, r.level[k]]));
        setReachIds(r.ids);
        // A dependency: what's finished first and what waits each its colour, a loop in red, the rest laid flat, as what it
        // ties is mostly buried (0134, DP3).
        const loop = 'loop' in reach && !!reach.loop;
        if (loop || reach.ruleRow) {
          const paint = new Map(r.ids.map((id, k) => [id, loop ? RULE_COLOURS.loop : r.level[k] === 1 ? RULE_COLOURS.first : r.level[k] === 3 ? RULE_COLOURS.stays : RULE_COLOURS.waits]));
          const on = viewportNow()?.showReach({ levelOf, colour: RULE_COLOURS.waits, paint, flat: r.ids.length > 0 }) ?? 0;
          sayReach(ok(`${(dependenciesSheet() === 'lines' ? r.said.replace(/^dependencies row \d+ \(.*?\): /, '') : r.said)}${on < r.ids.length ? `; ${(r.ids.length - on).toLocaleString('en-AU')} on layers not on show` : ''}`));
          return;
        }
        const units = unitsOf(view);
        const unitName = reach.unit ?? (() => {
          const t = view.tables.find((x) => x.part === (reach.pathRow ? 'paths' : 'rates'));
          const row = reach.pathRow ?? reach.ratesRow ?? 0;
          return t ? (t.rows[row - 1]?.[colIndex(t, 'unit')] ?? '') : '';
        })();
        const k = units.findIndex((u) => same(u.name, unitName));
        const shown = viewportNow()?.showReach({ levelOf, colour: k >= 0 ? inView(diggers[k]) : 0x2563eb }) ?? 0;
        sayReach(ok(`${r.said}${shown < r.ids.length ? `; ${(r.ids.length - shown).toLocaleString('en-AU')} on layers not on show` : ''}`));
      })
      .catch((e) => {
        if (!live) return;
        setReach(null);
        setSaid(refused(String(e)));
      });
    return () => {
      live = false;
    };
  }, [reach, view, viewportNow, diggers]);
  useEffect(() => () => void viewportNow()?.showReach(null), [viewportNow]);
  // The check, for the tree's marks on this scenario's parts.
  useEffect(() => {
    if (view) publishCheck(view.id, view.check);
  }, [view]);

  // Equipment opens with the pit in plan from above, north up, framed on the scheduled table's solids; leaving it, or the
  // side, puts the camera back as it was (Equipment screen plan, decision 2).
  const onEquipment = tab === 'setup' && show === 'equipment' && !quiet;
  const origin = useRef<readonly number[]>([0, 0, 0]);
  origin.current = summary?.origin ?? [0, 0, 0];
  const viewId = view?.id ?? null;
  useEffect(() => {
    const viewport = viewportNow();
    if (!onEquipment || !viewId || !viewport) return;
    const pose = viewport.cameraPose();
    viewport.setPlanView(true);
    let live = true;
    schedulePathMap(viewId, null)
      .then((m) => {
        if (!live || m.at.length === 0) return;
        const o = origin.current;
        const min: [number, number, number] = [Infinity, Infinity, Infinity];
        const max: [number, number, number] = [-Infinity, -Infinity, -Infinity];
        for (const p of m.at)
          for (let i = 0; i < 3; i++) {
            min[i] = Math.min(min[i], p[i] - o[i]);
            max[i] = Math.max(max[i], p[i] - o[i]);
          }
        // The places are the blocks' middles: room round them for the outer blocks and the strips' and blocks' names.
        const pad = Math.max(pitLabels(m).spacing, (max[0] - min[0] + max[1] - min[1]) * 0.02);
        for (const i of [0, 1]) {
          min[i] -= pad;
          max[i] += pad;
        }
        // Framed once the page has its new shape (the dock grown, the reports gone), so the plan fits the view as it is.
        requestAnimationFrame(() => requestAnimationFrame(() => live && viewport.frameBox(min, max)));
      })
      .catch(() => undefined);
    return () => {
      live = false;
      viewportNow()?.setCameraPose(pose);
    };
  }, [onEquipment, viewId, viewportNow]);

  if (error && !view) return <div className="p-3 text-destructive">{error}</div>;
  if (!view) return <div className="p-3 text-muted-foreground">Reading the schedule…</div>;

  const part = (p: SetupTableView['part']) => view.tables.find((t) => t.part === p) ?? null;
  const units = unitsOf(view);
  const picked = units.find((u) => u.name === pick) ?? units[0] ?? null;
  const bad = view.check.filter((l) => !l.ok && l.refuses).length;

  const run = async () => {
    setRunning(true);
    setReach(null);
    const outcome = await runRecord('schedule.run', { schedule: view.id });
    setRunning(false);
    if (outcome.error) return setSaid(refused(outcome.error));
    onRan?.();
    setSaid(ok(outcome.record?.messages?.[0] ?? 'Scheduled'));
    // Run from Play keeps playing, from Blend shows it blended again, from Trucks who waited, from Dumps what they took, from Hauls how long it took, from Costs what it cost and from a report the report made
    // of it; from a setup page, its output schedule.
    if (tab !== 'play' && tab !== 'blend' && !onTrucksPage && !(tab === 'setup' && (show === 'dumps' || show === 'hauls' || show === 'costs')) && show !== 'reports') setTab('results');
  };

  const runCases = async () => {
    setCasesRunning(true);
    await edit.run('schedule.run_cases', { schedule: view.id });
    setCasesRunning(false);
  };

  const addUnit = async (copy: boolean) => {
    const eq = part('equipment');
    if (!eq) return setSaid(refused(`${view.name} has no equipment table: make or pick one in its Settings`));
    const taken = new Set(units.map((u) => u.name.toLowerCase()));
    const base = copy && picked ? `${picked.name} copy` : 'NEW';
    let name = base;
    for (let k = 1; taken.has(name.toLowerCase()); k++) name = `${base} ${k}`;
    const from = copy && picked?.row !== undefined ? eq.rows[picked.row] : null;
    const row = eq.columns.map((c) => (lower(c.name) === 'unit' ? name : from ? (from[eq.columns.indexOf(c)] ?? '') : lower(c.name) === 'calendar' ? (firstCalendar(view) ?? '') : ''));
    if (!(await edit.write(eq, (rows) => [...rows, row]))) return;
    // A copy takes the rates its original has by name, as its own.
    const rates = part('rates');
    if (copy && picked && rates) {
      const ui = colIndex(rates, 'unit');
      if (rates.rows.some((r) => same(r[ui], picked.name))) await edit.write(rates, (rows) => [...rows, ...rows.filter((r) => same(r[ui], picked.name)).map((r) => r.map((w, i) => (i === ui ? name : w)))]);
    }
    setPick(name);
    focusPart(view.id, 'equipment');
  };
  const removeUnit = async () => {
    const eq = part('equipment');
    if (!eq || !picked || picked.row === undefined) return;
    const ui = colIndex(eq, 'unit');
    const gone = picked.name;
    if (await edit.write(eq, (rows) => rows.filter((r) => !same(r[ui], gone)))) setPick(null);
  };

  // The picked unit's path (0131): its lines, the line picked on it, a new line after its last.
  const pathsT = part('paths');
  const lines = picked ? unitLines(pathsT, picked.name) : [];
  const linePicked = pathRow !== null && pathsT && picked && same(cellIn(pathsT, pathsT.rows[pathRow] ?? [], 'unit'), picked.name) ? pathRow : null;
  const newLine = async () => {
    if (!pathsT) return setSaid(refused(`${view.name} has no paths table: make or pick one in its Settings`));
    if (!picked) return;
    // The pad starts it as text, its choices listed.
    if (pad.current) return pad.current.newLine();
    const rates = part('rates');
    const last = lines.at(-1);
    const rated = rates ? rates.rows.filter((r) => same(cellIn(rates, r, 'unit'), picked.name) || (picked.cls && same(cellIn(rates, r, 'unit'), picked.cls))).map((r) => cellIn(rates, r, 'process')) : [];
    const process = last ? cellIn(pathsT, pathsT.rows[last.rows[0]], 'process') : (rated.find(Boolean) ?? '');
    if (await edit.write(pathsT, (rows) => [...rows, rowOf(pathsT, { unit: picked.name, line: String(nextLine(lines)), process })])) setPathRow(pathsT.rows.length);
  };
  const others = [...new Set([...units.filter((u) => u.name !== picked?.name).map((u) => u.name), ...units.map((u) => u.cls).filter((c) => c && !same(c, picked?.cls))])];
  const atEquipment = tab === 'setup' && show === 'equipment';
  const acrossShown = across || acrossAsked;
  const checkShown = show === 'settings' ? checkOn : checkElsewhere;
  const toggleCheck = () => {
    if (tab !== 'setup') return focusPart(view.id, 'settings');
    if (show === 'settings') setCheckOn(!checkOn);
    else setCheckElsewhere(!checkElsewhere);
  };
  const closeAcross = () => {
    setAcross(false);
    if (acrossAsked) focusPart(view.id, 'equipment');
  };
  const onReporting = tab === 'setup' && (REPORTING_SHEETS as readonly string[]).includes(show);

  // The check and Run, at the frame's right on every page (0144).
  const right = (
    <>
      <button
        type="button"
        className={cn('shrink-0 rounded border px-1.5 whitespace-nowrap hover:bg-accent', bad ? 'border-destructive text-destructive' : 'border-ok/50 text-ok', tab === 'setup' && checkShown && 'bg-selection')}
        aria-pressed={tab === 'setup' && checkShown}
        title={tab === 'setup' ? 'Show the check beside the page: what Run needs, and what each part says' : 'The check, on the Scenario page'}
        onClick={toggleCheck}
        data-slot="schedule-check-toggle"
      >
        <span data-slot="schedule-check-count">{bad ? `${bad} to fix` : 'Ready to run'}</span>
      </button>
      <FrameRun disabled={!view.ready || running} title={view.ready ? 'Sequences the tasks and writes its output, again in place if it was run before (one undo)' : 'Fix the check first'} onClick={() => void run()} slot="schedule-run">
        {running ? 'Running…' : 'Run'}
      </FrameRun>
    </>
  );

  const ribbon = (
    <>
      {tab === 'setup' && (PAGE_GROUPS.includes(show) || focus.kind === 'input') && <span ref={setPageSlot} className="contents" data-slot="schedule-page-buttons" data-show={show} />}
      {atEquipment && (
        <RibbonGroup name="Units">
          <RibbonRow>
            <RibbonButton icon={<UserPlus />} onClick={() => void addUnit(false)} title="A unit with an empty card on the first calendar" slot="schedule-new-unit">
              New unit
            </RibbonButton>
            <RibbonButton icon={<CopyPlus />} disabled={!picked} onClick={() => void addUnit(true)} title="A copy of the picked unit: its class, calendar and count, and its own rates as the copy's" slot="schedule-copy-unit">
              Copy unit
            </RibbonButton>
            <RibbonButton icon={<UserMinus />} disabled={!picked || picked.row === undefined} onClick={() => void removeUnit()} title="Takes the picked unit out of the equipment table; rates and path lines naming it stay until removed" slot="schedule-remove-unit">
              Remove unit
            </RibbonButton>
            <RibbonButton icon={<Grid3x3 />} pressed={acrossShown} onClick={() => (acrossShown ? closeAcross() : setAcross(true))} title="Across units: each range a row, each unit a column, the line it is on that unit's path" slot="schedule-across-units">
              Across units
            </RibbonButton>
          </RibbonRow>
        </RibbonGroup>
      )}
      {atEquipment && unitTab === 'path' && !acrossShown && (
        <RibbonGroup name="Path">
          <RibbonRow>
            <RibbonButton icon={<ListPlus />} disabled={!picked || !pathsT} onClick={() => void newLine()} title={picked ? `A line last on ${picked.name}'s path, for where it digs next` : 'Pick a unit first'} slot="schedule-new-line">
              New line
            </RibbonButton>
            <RibbonButton icon={<Scissors />} disabled={linePicked === null} onClick={() => linePicked !== null && void edit.run('schedule.split_path_line', { schedule: view.id, row: linePicked + 1 })} title={`The picked line split into a line a ${(view.table?.levels[0] ?? 'strip').toLowerCase()}, in its order, the lines under it moved down`} slot="schedule-split-line">
              Split per {(view.table?.levels[0] ?? 'strip').toLowerCase()}
            </RibbonButton>
          </RibbonRow>
        </RibbonGroup>
      )}
      {/* Its own group, so New line stays on the row where these fold into More. */}
      {atEquipment && unitTab === 'path' && !acrossShown && (
        <RibbonGroup name="Path, copied and shown">
          <RibbonRow>
            <DropdownMenu>
              <DropdownMenuTrigger asChild disabled={!picked || !pathsT || lines.length === 0 || others.length === 0}>
                <span>
                  <RibbonButton icon={<Copy />} disabled={!picked || !pathsT || lines.length === 0 || others.length === 0} onClick={() => undefined} title={picked ? `${picked.name}'s lines copied after another unit's own, as its lines` : 'Pick a unit first'} slot="schedule-copy-path">
                    Copy path to…
                  </RibbonButton>
                </span>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="start">
                {others.map((o) => (
                  <DropdownMenuItem key={o} data-slot="schedule-copy-path-to" data-to={o} onSelect={() => picked && void edit.run('schedule.copy_path', { schedule: view.id, from: picked.name, to: o, replace: false })}>
                    {o}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuContent>
            </DropdownMenu>
            <RibbonButton icon={<BookmarkPlus />} disabled={linePicked === null} onClick={() => setNaming(linePicked)} title="The picked line saved as a named range on the table, the line naming it" slot="schedule-save-range">
              Save as a range
            </RibbonButton>
            <span ref={setPitSlot} className="contents" data-slot="schedule-pit-buttons" />
          </RibbonRow>
        </RibbonGroup>
      )}
      {onReporting && (
        <RibbonGroup name="Show" slot="schedule-reporting-group">
          <RibbonRow>
            <span className="self-center" data-slot="reporting-sheets" data-on={show}>
              <Choice value={show as ReportingSheet} options={REPORTING_SHEETS} labels={REPORTING_WORDS} onChange={(next) => focusPart(view.id, next)} label="The reporting periods, the reporting fields, or a report made of its run" />
            </span>
          </RibbonRow>
        </RibbonGroup>
      )}
      {tab === 'blend' && <BlendRibbon view={view} held={blend} ran={ran} edit={edit} />}
      {tab === 'results' && results.view && <ResultsRibbon view={results.view} look={look} onLook={setLook} />}
      {tab === 'results' && (
        <RibbonGroup name="Its run's output">
          <RibbonRow>
            {!ran && <span className="text-muted-foreground">Not run yet: Run writes it.</span>}
            {/* What a blend wrote is on the Blend tab, and what its cases came to is theirs. */}
            {view.results.filter((r) => !besideRun(r.what)).map((r) => (
              <PanelButton key={r.id} row title={`${r.name}: ${RESULT_TIPS[r.what] ?? r.what}`} onClick={() => {
                  openItem('results', r.id);
                  openTool('case');
                }}
                data-slot="schedule-result" data-what={r.what}>
                {r.what === 'output' ? 'Output' : r.what === 'events' ? 'Event log' : r.what === 'by leaf' ? 'By leaf' : r.what[0].toUpperCase() + r.what.slice(1)}
              </PanelButton>
            ))}
          </RibbonRow>
        </RibbonGroup>
      )}
    </>
  );

  const portals = (
    <>
      {ribbonAt && createPortal(<div className="contents" data-slot="schedule-ribbon-groups" data-schedule={view.name} data-show={tab === 'setup' ? show : tab}>{ribbon}</div>, ribbonAt)}
      {rightAt && createPortal(right, rightAt)}
      {saidAt && createPortal(<SaidLine said={said} inline />, saidAt)}
    </>
  );
  // On Play the page is the view's (0132, decision 4): only Run and what was said.
  if (tab === 'play')
    return (
      <div className="hidden" data-slot="schedule-setup" data-schedule={view.name} data-ready={view.ready ? 'yes' : 'no'}>
        {portals}
      </div>
    );

  const tbl = view.table;
  return (
    <div className="flex min-h-0 flex-1 flex-col" data-slot="schedule-setup" data-schedule={view.name} data-ready={view.ready ? 'yes' : 'no'}>
      <div className="flex shrink-0 flex-wrap items-baseline gap-2 px-3 py-1.5">
        <span className="text-sm font-bold" data-slot="schedule-crumb" data-show={tab === 'setup' ? show : tab}>
          {focus.kind === 'input' ? 'Inputs' : view.name}
          <span className="font-normal text-muted-foreground">
            {' › '}
            {tab === 'results' ? 'Output schedule' : tab === 'blend' ? 'Blend' : focus.kind === 'input' ? `${INPUT_WORDS[focus.role]}, shared by every scenario that reads it` : PART_WORDS[show as ScenarioPart]}
          </span>
        </span>
        <span className={cn('text-muted-foreground', focus.kind === 'input' && 'hidden')}>
          {tbl ? (
            <>
              digs from{' '}
              <TextButton
                tone="plain"
                className="font-medium"
                title="The table on the Tables side"
                onClick={() => {
                  openItem('case', tbl.id);
                  openTool('case');
                }}
              >
                {tbl.name}
              </TextButton>{' '}
              · {tbl.levels.join(' › ') || 'no levels'} · {numbered(tbl.rows, 'row')} · results on {view.layer}
            </>
          ) : (
            'no table picked yet: pick it in its Settings'
          )}
        </span>
        <ObjectMenu object={schedule} what="scenario" onDeleted={() => pickSchedule(null)} />
      </div>
      {portals}
      {tab === 'setup' ? (
        <ReachContext.Provider value={{ asked: reach, ask: setReach, ids: reachIds }}>
        <div className="flex min-h-0 flex-1 gap-3 overflow-hidden p-3">
          {show === 'equipment' && (
            <div className="flex w-56 shrink-0 flex-col gap-2 overflow-auto" data-slot="schedule-equipment-left">
              <UnitList units={units} picked={picked?.name ?? null} view={view} onPick={setPick} />
              {picked && <NamedRanges view={view} unit={picked} edit={edit} />}
            </div>
          )}
          <NumberMenu page={cases.page} onAsk={setAsking} className={cn('min-h-0 min-w-0 flex-1 rounded-md border border-border', show === 'reports' ? 'flex overflow-hidden' : 'overflow-auto p-3')} data-slot="schedule-card" data-show={show}>
            {show === 'settings' && <SettingsCard view={view} say={setSaid} />}
            {show === 'equipment' && acrossShown && (
              <AcrossUnits
                view={view}
                units={units}
                onOpen={(who, row) => {
                  setPick(units.find((u) => same(u.name, who))?.name ?? units.find((u) => same(u.cls, who))?.name ?? null);
                  setUnitTab('path');
                  setPathRow(row);
                  closeAcross();
                }}
              />
            )}
            {show === 'equipment' &&
              !acrossShown &&
              (picked ? (
                <UnitCard key={picked.name} unit={picked} view={view} edit={edit} onRenamed={setPick} tab={unitTab} onTab={setUnitTab} lines={lines.length}>
                  <PitBar view={view} unit={picked} edit={edit} pathRow={linePicked} hoverRow={hoverRow} paused={reach !== null} playing={quiet} ribbonSlot={pitSlot} onPathRow={setPathRow} wholeLine={pathShown === 'text'} pad={pad} labelsInto={overlayAt} />
                  <UnitPath view={view} unit={picked} edit={edit} picked={linePicked} onPick={setPathRow} onHover={setHoverRow} naming={naming} onNaming={setNaming} shown={pathShown} onShown={setPathShown} pad={pad} cover={<CoverBars view={view} units={units} />} />
                </UnitCard>
              ) : (
                <Empty words="No units yet: New unit makes one." />
              ))}
            {show === 'processes' && <ProcessesPage view={view} edit={edit} ribbonSlot={pageSlot} />}
            {show === 'rates' && <RatesPage view={view} edit={edit} ribbonSlot={pageSlot} />}
            {show === 'dumps' && <DumpsPage view={view} held={blend} dumps={dumps} edit={edit} run={{ ran, running, run }} ribbonSlot={pageSlot} />}
            {show === 'hauls' && <HaulsPage view={view} held={blend} hauls={hauls} edit={edit} run={{ ran, running, run }} ribbonSlot={pageSlot} onPit={setHaulOn} />}
            {show === 'costs' && <CostsPage view={view} held={blend} costs={costs} edit={edit} run={{ ran, running, run }} ribbonSlot={pageSlot} />}
            {show === 'trucks' && <TrucksPage view={view} units={units} held={blend} trucks={trucks} edit={edit} run={{ results, ran, running, run }} ribbonSlot={pageSlot} />}
            {focus.kind === 'input' && <InputPage key={focus.id} view={view} edit={edit} role={focus.role} id={focus.id} ribbonSlot={pageSlot} blend={blend} />}
            {show === 'dependencies' && <DependenciesSheets view={view} edit={edit} ribbonSlot={pageSlot} />}
            {show === 'groups' && <GroupsSheets view={view} edit={edit} ribbonSlot={pageSlot} />}
            {show === 'periods' && <PeriodsPage view={view} edit={edit} ribbonSlot={pageSlot} />}
            {show === 'fields' && <FieldsPage view={view} edit={edit} ribbonSlot={pageSlot} />}
            {show === 'reports' && <ReportSheet view={view} held={blend} run={{ ran, running, run }} say={setSaid} ribbonSlot={pageSlot} />}
            {show === 'cases' && <CasesPage view={view} held={blend} cases={cases} edit={edit} run={{ running: casesRunning, run: runCases }} ask={setAsking} ribbonSlot={pageSlot} quiet={quiet} overlayAt={overlayAt} />}
          </NumberMenu>
          {checkShown && focus.kind === 'part' && <CheckColumn view={view} />}
        </div>
        </ReachContext.Provider>
      ) : tab === 'blend' ? (
        <NumberMenu page={cases.page} onAsk={setAsking} className="flex min-h-0 flex-1 flex-col">
          <BlendPage view={view} held={blend} ran={ran} edit={edit} look={blendLook} onLook={setBlendLook} />
        </NumberMenu>
      ) : (
        <Results results={results} look={look} table={view.table?.id ?? null} />
      )}
      {asking && (tab === 'setup' || tab === 'blend') && <CaseNumberDialog view={view} page={cases.page} ask={asking} held={blend} onClose={() => setAsking(null)} />}
    </div>
  );
}

/** What has changed since the scenario's run, read as the scenario changes, for the Output tab's mark (0138). */
function useRunState(view: ScheduleSetupView | null): void {
  const id = view?.id ?? '';
  useEffect(() => {
    if (!id) return;
    let live = true;
    scheduleRunState(id)
      .then((r) => live && publishRun({ id, changed: r.changed.map((c) => c.said) }))
      .catch(() => live && publishRun({ id, changed: [] }));
    return () => {
      live = false;
    };
  }, [id, view?.generation, view?.logged]);
}

/** The Results tab's body: its run read back, or why not. */
function Results({ results, look, table }: { results: ReturnType<typeof useResultsView>; look: ResultsLook; table: string | null }) {
  if (results.error) return <div className="p-3 text-destructive">{results.error}</div>;
  if (results.view === undefined) return <div className="p-3 text-muted-foreground">Reading its run…</div>;
  if (results.view === null) return <div className="p-3 text-muted-foreground">Not run yet: Run on Setup writes its output schedule.</div>;
  return <ResultsBody view={results.view} look={look} table={table} />;
}

// ---- Units -------------------------------------------------------------------------------------------------------------

interface UnitOf {
  name: string;
  cls: string;
  calendar: string;
  count: string;
  /** Its row of the equipment table; none where the fleet is read from the rates. */
  row?: number;
}

/** The fleet: the equipment table's rows, or with none, every unit the rates name. */
function unitsOf(view: ScheduleSetupView): UnitOf[] {
  const eq = view.tables.find((t) => t.part === 'equipment');
  if (eq) {
    const [u, c, k, n] = ['unit', 'class', 'calendar', 'count'].map((w) => colIndex(eq, w));
    return eq.rows.map((r, row) => ({ name: r[u] ?? '', cls: r[c] ?? '', calendar: r[k] ?? '', count: r[n] ?? '', row })).filter((x) => x.name);
  }
  const rates = view.tables.find((t) => t.part === 'rates');
  if (!rates) return [];
  const ui = colIndex(rates, 'unit');
  const names = [...new Set(rates.rows.map((r) => r[ui]).filter(Boolean))];
  return names.map((name) => ({ name, cls: '', calendar: firstCalendar(view) ?? '', count: '' }));
}

/**
 * What the paths cover as bars under the path table (Equipment screen plan, decision 7): a process a block, a bar a unit
 * (its tasks and operating hours on its path), Shared hatched and On no path; a unit's bar clicked shows its blocks on the
 * pit, again to show all.
 */
function CoverBars({ view, units }: { view: ScheduleSetupView; units: UnitOf[] }) {
  const { paths } = usePathsView(view);
  const r = useContext(ReachContext);
  const fills = useNameFills('Digger', units.map((u) => u.name));
  if (!paths) return null;
  const bars = coverBars(paths).filter((b) => !b.open);
  if (bars.length === 0) return null;
  const colourOf = (unit: string) => fills[units.findIndex((u) => same(u.name, unit))] ?? NOT_YET;
  const bar = (share: number, background: string) => (
    <span className="relative h-2.5 flex-1 overflow-hidden rounded-sm bg-muted">
      <span className="absolute inset-y-0 left-0 rounded-sm" style={{ width: `${Math.round(Math.min(1, share) * 1000) / 10}%`, background }} />
    </span>
  );
  return (
    <section className="flex flex-col gap-2 rounded-md border border-border p-2" data-slot="cover-bars">
      {bars.map((b) => (
        <div key={b.process} className="flex flex-col gap-0.5" data-slot="cover-bars-process" data-process={b.process} data-units={b.units.length}>
          <div>
            <span className="font-semibold">What the paths cover: {b.process}</span>
            <span className="text-muted-foreground"> · {numbered(b.units.reduce((n, u) => n + u.tasks, 0), 'task')} on the paths</span>
          </div>
          {b.units.map((u) => {
            const on = r?.asked?.unit !== undefined && same(r.asked.unit, u.unit);
            return (
              <button
                key={u.unit}
                type="button"
                className={cn('grid grid-cols-[5rem_1fr_9rem] items-center gap-2 rounded px-1 text-left hover:bg-accent', on && 'bg-selection')}
                onClick={() => r?.ask(on ? null : { unit: u.unit })}
                title={on ? 'Showing on the pit: click to show all' : `Show ${u.unit}'s blocks on the pit`}
                data-slot="cover-bar"
                data-unit={u.unit}
                data-tasks={u.tasks}
                data-on={on ? 'yes' : 'no'}
              >
                <span className="inline-flex items-center gap-1 truncate">
                  <span className="size-2 shrink-0 rounded-full" style={{ background: colourOf(u.unit) }} />
                  {u.unit}
                </span>
                {bar(u.tasks / b.most, colourOf(u.unit))}
                <span className="text-right text-muted-foreground tabular-nums">
                  {u.tasks.toLocaleString('en-AU')} · {fmt(u.hours, 0)} h
                </span>
              </button>
            );
          })}
          <div className="grid grid-cols-[5rem_1fr_9rem] items-center gap-2 px-1" data-slot="cover-bar-shared" data-blocks={b.shared}>
            <span>Shared</span>
            {bar(b.shared / b.most, 'repeating-linear-gradient(135deg, #94a3b8 0 3px, #e2e8f0 3px 6px)')}
            <span className="text-right text-muted-foreground tabular-nums">{b.shared ? `${b.shared.toLocaleString('en-AU')} shared` : 'none'}</span>
          </div>
          <div className={cn('grid grid-cols-[5rem_1fr_9rem] items-center gap-2 px-1', b.gap ? 'text-destructive' : 'text-ok')} data-slot="cover-bar-gap" data-blocks={b.gap}>
            <span>On no path</span>
            {bar(b.gap / b.most, '#1f2937')}
            <span className="text-right tabular-nums">{b.gap ? `${b.gap.toLocaleString('en-AU')} on no path` : 'none'}</span>
          </div>
        </div>
      ))}
    </section>
  );
}

function UnitList({ units, picked, view, onPick }: { units: UnitOf[]; picked: string | null; view: ScheduleSetupView; onPick: (name: string) => void }) {
  const classes = [...new Set(units.map((u) => u.cls))];
  const hours = new Map(view.unit_hours.map((h) => [h.unit, h.hours]));
  const rates = view.tables.find((t) => t.part === 'rates');
  const paths = view.tables.find((t) => t.part === 'paths') ?? null;
  const procs = (u: UnitOf) => (rates ? [...new Set(rates.rows.filter((r) => same(r[colIndex(rates, 'unit')], u.name) || (u.cls && same(r[colIndex(rates, 'unit')], u.cls))).map((r) => r[colIndex(rates, 'process')]))] : []);
  return (
    <nav className="flex shrink-0 flex-col gap-0.5" aria-label="The units" data-slot="schedule-units">
      {classes.map((k) => (
        <div key={k || '-'} className="flex flex-col gap-0.5">
          <div className="mt-1 px-2 text-xs tracking-wide text-muted-foreground uppercase">{k || 'No class'}</div>
          {units
            .filter((u) => u.cls === k)
            .map((u) => {
              const p = procs(u);
              const idle = p.length === 0;
              return (
                <button
                  key={u.name}
                  type="button"
                  aria-current={u.name === picked ? 'true' : undefined}
                  className={cn('grid grid-cols-[auto_1fr_auto] items-center gap-x-2 rounded-md border border-transparent px-2 py-1 text-left hover:bg-accent', u.name === picked && 'border-primary/50 bg-selection')}
                  onClick={() => onPick(u.name)}
                  data-slot="schedule-unit"
                  data-unit={u.name}
                >
                  <span className={cn('size-2 rounded-full', idle ? 'bg-muted-foreground/50' : 'bg-ok')} />
                  <span className="truncate font-semibold">{u.name}</span>
                  <span className="text-muted-foreground">{u.count && u.count !== '1' ? `×${u.count}` : ''}</span>
                  <span className="col-span-2 col-start-2 truncate text-xs text-muted-foreground">
                    {idle ? 'no process' : p.join(' · ')}
                    {paths ? ` · ${unitLines(paths, u.name).length} line${unitLines(paths, u.name).length === 1 ? '' : 's'}` : ''}
                    {hours.has(u.name) ? ` · ${fmt(hours.get(u.name) ?? 0, 0)} h` : ''}
                  </span>
                </button>
              );
            })}
        </div>
      ))}
    </nav>
  );
}

/**
 * The picked unit (0131, decision 11): its name and class over three tabs, its Path (the lines it goes along, `children`),
 * its Processes (what it does and at what rate) and its Specifications (when it's here, its count, its calendar and its
 * downtime).
 */
function UnitCard({ unit, view, edit, onRenamed, tab, onTab, lines, children }: { unit: UnitOf; view: ScheduleSetupView; edit: Edit; onRenamed: (name: string) => void; tab: UnitTab; onTab: (tab: UnitTab) => void; lines: number; children: ReactNode }) {
  const eq = view.tables.find((t) => t.part === 'equipment') ?? null;
  const cal = view.tables.find((t) => t.part === 'calendars') ?? null;
  const down = view.tables.find((t) => t.part === 'downtime') ?? null;
  const rates = view.tables.find((t) => t.part === 'rates') ?? null;
  const procs = view.tables.find((t) => t.part === 'processes') ?? null;
  const hours = view.unit_hours.find((h) => h.unit === unit.name)?.hours;
  const calendars = calendarNames(view);

  // A cell of the unit's equipment row written; its name changed in the rates and downtime naming it too.
  const setEq = async (column: string, value: string) => {
    if (!eq || unit.row === undefined) return;
    const i = colIndex(eq, column);
    const ui = colIndex(eq, 'unit');
    if (!(await edit.write(eq, (rows) => rows.map((r) => (same(r[ui], unit.name) ? r.map((w, j) => (j === i ? value : w)) : r)))) || column !== 'unit') return;
    // Renamed, it stays the unit picked.
    onRenamed(value);
    for (const [t, col] of [
      [rates, 'unit'],
      [down, 'who'],
    ] as const) {
      if (!t) continue;
      const ci = colIndex(t, col);
      if (t.rows.some((r) => same(r[ci], unit.name))) await edit.write(t, (rows) => rows.map((r) => (same(r[ci], unit.name) ? r.map((w, j) => (j === ci ? value : w)) : r)));
    }
  };

  const calRows = cal ? rowsWhere(cal, 'calendar', unit.calendar) : [];
  const shared = unitsOf(view).filter((u) => u.name !== unit.name && same(u.calendar, unit.calendar)).map((u) => u.name);
  const whoRows = down ? rowsWhere(down, 'who', unit.name) : [];
  const inherited = down ? down.rows.filter((r) => [unit.cls, unit.calendar].some((w) => w && same(r[colIndex(down, 'who')], w))) : [];

  const TABS: readonly { id: UnitTab; title: string; tip: string }[] = [
    { id: 'path', title: `Path (${lines})`, tip: `Where ${unit.name} goes, line by line, and in what order` },
    { id: 'processes', title: 'Processes', tip: `What ${unit.name} does, and its rate an operating hour at each place` },
    { id: 'specifications', title: 'Specifications', tip: `When ${unit.name} is here, its count, its calendar and its downtime` },
  ];
  return (
    <div className="flex flex-col gap-2" data-slot="schedule-unit-card" data-unit={unit.name} data-tab={tab}>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        {eq && unit.row !== undefined ? (
          <>
            <span className="w-28 text-sm font-bold">
              <SetupCell value={unit.name} label="The unit's name" onCommit={(w) => void setEq('unit', w)} />
            </span>
            <InlineLabel label="class">
              <SetupCell value={unit.cls} label="Its class: a rates or paths row may name it for every unit of the class" placeholder="none" onCommit={(w) => void setEq('class', w)} />
            </InlineLabel>
          </>
        ) : (
          <span className="text-sm font-bold">{unit.name}</span>
        )}
        <span className="ml-auto text-muted-foreground">{hours !== undefined ? `${fmt(hours, 0)} operating h in its first year` : ''}</span>
        <ShowReach reach={{ unit: unit.name }} label={`The blocks ${unit.name} may dig, on the pit: strong where it's first choice, pale where it digs after another unit, grey where it can't`} />
      </div>
      <div role="tablist" aria-label={`${unit.name}'s tabs`} className="flex items-stretch border-b border-border" data-slot="schedule-unit-tabs">
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={t.id === tab}
            title={t.tip}
            data-unit-tab={t.id}
            className={cn('px-3 py-1 text-sm transition-colors outline-none focus-visible:bg-muted/50', t.id === tab ? 'font-medium text-foreground shadow-[inset_0_-2px_0_var(--primary)]' : 'text-muted-foreground hover:text-foreground')}
            onClick={() => onTab(t.id)}
          >
            {t.title}
          </button>
        ))}
      </div>
      {!eq && tab !== 'path' && <div className="text-muted-foreground">No equipment table: the rates' units are the fleet, each on the first calendar. Make or pick an equipment table in its Settings to give each its own.</div>}

      {tab === 'path' && children}

      {tab === 'specifications' && (
        <>
          {eq && unit.row !== undefined && (
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1" data-slot="schedule-unit-specs">
              <InlineLabel label="arrives" cell={numberCell('equipment', unit.row, 'arrives', eq)}>
                <SetupCell value={cellOf(eq, unit.row, 'arrives')} label="The day it arrives, yyyy-mm-dd; empty is from the start" placeholder="start" onCommit={(w) => void setEq('arrives', w)} />
              </InlineLabel>
              <InlineLabel label="leaves" cell={numberCell('equipment', unit.row, 'leaves', eq)}>
                <SetupCell value={cellOf(eq, unit.row, 'leaves')} label="The day it leaves, yyyy-mm-dd; empty is never" placeholder="never" onCommit={(w) => void setEq('leaves', w)} />
              </InlineLabel>
              <InlineLabel label="count" cell={numberCell('equipment', unit.row, 'count', eq)}>
                <SetupCell numeric value={unit.count} label="A factor on its hours: 2 is two machines, 0.5 half the hours; empty is 1" placeholder="1" onCommit={(w) => void setEq('count', w)} />
              </InlineLabel>
            </div>
          )}
          <CardSection title="Calendar" line="Rostered hours a day, availability and utilisation (%, empty is 100), and a count, each row from its date to the next of its calendar.">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-muted-foreground">uses</span>
              {eq && unit.row !== undefined ? (
                <Select className="h-6 w-40" aria-label="The calendar it works to" value={unit.calendar} onChange={(e) => void setEq('calendar', e.target.value)}>
                  {[...new Set([unit.calendar, ...calendars])].map((c) => (
                    <option key={c} value={c}>
                      {c || 'none'}
                    </option>
                  ))}
                </Select>
              ) : (
                <span className="font-medium">{unit.calendar}</span>
              )}
              {shared.length > 0 && <span className="text-muted-foreground">shared with {shared.join(', ')}</span>}
              {cal && <span className="text-muted-foreground">· its rows in {cal.name}</span>}
            </div>
            {cal ? (
              <SetupGrid t={cal} rows={calRows} hide={['calendar']} edit={edit} fresh={() => lastRowOf(cal, unit.calendar, { calendar: unit.calendar })} addLabel="+ From a date" extra={operatingDay} empty={`${unit.calendar || 'Its calendar'} has no rows: + From a date gives it one.`} />
            ) : (
              <Empty words="No calendars table." />
            )}
          </CardSection>

          <CardSection title="Downtime" line="Both days in; empty hours is the whole day. Rows naming its class or calendar are its too, shown under its own.">
            {down ? (
              <>
                <SetupGrid t={down} rows={whoRows} hide={['who']} edit={edit} fresh={() => ({ who: unit.name })} addLabel="+ Downtime" empty="None of its own." />
                {inherited.length > 0 && (
                  <div className="mt-1 flex flex-col text-muted-foreground italic" data-slot="schedule-inherited-downtime">
                    {inherited.map((r, k) => (
                      <span key={k}>
                        {cellIn(down, r, 'from')} to {cellIn(down, r, 'to')}, {cellIn(down, r, 'hours') || 'whole day'}
                        {cellIn(down, r, 'reason') ? ` · ${cellIn(down, r, 'reason')}` : ''} · {cellIn(down, r, 'who')}'s
                      </span>
                    ))}
                  </div>
                )}
              </>
            ) : (
              <Empty words="No downtime table: none is taken off." />
            )}
          </CardSection>
        </>
      )}

      {tab === 'processes' && (
        <div className="flex flex-col gap-1" data-slot="schedule-unit-processes">
          <p className="text-muted-foreground">Tick what it does. A rate is a number an operating hour, or a field of the table (a column a lookup works out a block at a time); 0 or empty it can't do the block. Where is a place in the one filter syntax (strip: 1-3; seam: L): the first row that fits a block gives its rate there. Where it goes, and in what order, is its path.</p>
          {procs && rates ? (
            procs.rows
              .map((r) => r[colIndex(procs, 'process')])
              .filter(Boolean)
              .map((p) => <ProcessRates key={p} process={p} unit={unit} rates={rates} edit={edit} view={view} />)
          ) : (
            <Empty words="Needs a processes table and a rates table." />
          )}
        </div>
      )}
    </div>
  );
}

function ProcessRates({ process, unit, rates, edit, view }: { process: string; unit: UnitOf; rates: SetupTableView; edit: Edit; view: ScheduleSetupView }) {
  const [ui, pi] = [colIndex(rates, 'unit'), colIndex(rates, 'process')];
  const mine = rates.rows.map((r, i) => (same(r[ui], unit.name) && same(r[pi], process) ? i : -1)).filter((i) => i >= 0);
  const byClass = unit.cls ? rates.rows.filter((r) => same(r[ui], unit.cls) && same(r[pi], process)) : [];
  const on = mine.length > 0 || byClass.length > 0;
  const tick = (yes: boolean) => {
    if (yes) void edit.write(rates, (rows) => [...rows, rowOf(rates, { unit: unit.name, process })]);
    else void edit.write(rates, (rows) => rows.filter((r) => !(same(r[ui], unit.name) && same(r[pi], process))));
  };
  const fields = view.table?.numbers.map((f) => f.name) ?? [];
  return (
    <div className={cn('mt-2 rounded-md border border-border', !on && 'bg-muted/30')} data-slot="schedule-process" data-process={process} data-on={on ? 'yes' : 'no'}>
      <div className="flex items-center gap-2 px-2 py-1">
        <Check checked={mine.length > 0} disabled={mine.length === 0 && byClass.length > 0} onChange={tick} label={`${unit.name} does ${process}`}>
          <span className="font-semibold">{process}</span>
        </Check>
        {byClass.length > 0 && <span className="text-muted-foreground">by its class {unit.cls}: {byClass.map((r) => `${cellIn(rates, r, 'rate') || '?'}${cellIn(rates, r, 'where') ? ` at ${cellIn(rates, r, 'where')}` : ''}`).join('; ')}</span>}
      </div>
      {mine.length > 0 && <SetupGrid t={rates} rows={mine} hide={['unit', 'process']} edit={edit} fresh={() => ({ unit: unit.name, process })} addLabel="+ Place" suggest={{ rate: fields }} />}
    </div>
  );
}

// ---- The other cards ---------------------------------------------------------------------------------------------------

/** A page's table, the main thing on it, and the card beside it for the row picked and what to fix (0132, decision 3). */
function PageSplit({ title, line, main, side }: { title: string; line: string; main: ReactNode; side: ReactNode }) {
  return (
    <div className="flex flex-col gap-2" data-slot="schedule-page-split">
      <div>
        <h2 className="text-base font-bold">{title}</h2>
        <p className="text-muted-foreground">{line}</p>
      </div>
      {/* The side card beside the page, or under it when the page is narrow (the pit beside it, the check open). */}
      <div className="@container">
      <div className="flex flex-col items-stretch gap-3 @3xl:flex-row @3xl:items-start">
        <div className="min-w-0 flex-1" data-slot="schedule-page-main">
          {main}
        </div>
        <aside className="flex w-full shrink-0 flex-col gap-3 rounded-md border border-border p-2 @3xl:w-72" data-slot="schedule-page-side">
          {side}
        </aside>
      </div>
      </div>
    </div>
  );
}

function SideCard({ title, slot, children }: { title: ReactNode; slot: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1" data-slot={slot}>
      <h3 className="font-semibold">{title}</h3>
      {children}
    </div>
  );
}

/** The check's lines for a part that don't pass, as a side card says them. */
function CheckSays({ view, part }: { view: ScheduleSetupView; part: string }) {
  const lines = view.check.filter((l) => l.part === part && !l.ok);
  return (
    <>
      {lines.map((l) => (
        <div key={l.title} className={cn('rounded border px-1.5 py-1', l.refuses ? 'border-destructive/50 text-destructive' : 'border-amber-500/50')} data-slot="schedule-page-check" data-refuses={l.refuses ? 'yes' : 'no'}>
          <div className="font-medium">{l.title}</div>
          <div>{l.said}</div>
        </div>
      ))}
    </>
  );
}

/** The row picked on a page, kept while the table has it. */
function usePicked(rows: number, first: number | null = 0): [number | null, (row: number | null) => void] {
  const [pick, setPick] = useState<number | null>(first);
  return [pick !== null && pick < rows ? pick : null, setPick];
}

/**
 * The Processes page (0132, P2): the one list every unit picks from, each process linked to a number field of the table;
 * beside it the picked process, what it takes down, the units with a rate for it, its capacity in the first year and the
 * dependencies it's in. Its ribbon: New process, Link field, Remove, and the table in a tab of its own (CSV in and out).
 */
function ProcessesPage({ view, edit, ribbonSlot }: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const t = view.tables.find((x) => x.part === 'processes');
  const [picked, setPick] = usePicked(t?.rows.length ?? 0);
  if (!t) return <Empty words="No processes table: make or pick one in its Settings." />;
  const fields = view.table?.numbers ?? [];
  const rates = view.tables.find((x) => x.part === 'rates');
  const units = unitsOf(view);
  const doers = (process: string) => {
    if (!rates) return [];
    const who = rates.rows.filter((r) => same(cellIn(rates, r, 'process'), process)).map((r) => cellIn(rates, r, 'unit'));
    return units.filter((u) => who.some((w) => same(w, u.name) || (u.cls && same(w, u.cls)))).map((u) => u.name);
  };
  const row = picked === null ? null : t.rows[picked];
  const name = row ? cellIn(t, row, 'process') : '';
  const field = row ? cellIn(t, row, 'field') : '';
  const fieldOf = fields.find((f) => same(f.name, field));
  const deps = view.tables.find((x) => x.part === 'dependencies');
  const depRows = deps && name ? rulesOfProcess(deps.rows.map((r) => ({ rule: cellIn(deps, r, 'rule'), processes: cellIn(deps, r, 'processes'), on: cellIn(deps, r, 'on') })), name) : [];
  const capacity = view.capacity.find((c) => same(c.process, name));
  const fi = colIndex(t, 'field');
  const add = async () => {
    if (await edit.write(t, (rows) => [...rows, rowOf(t, { order: String(t.rows.length + 1), digs: 'no' })])) setPick(t.rows.length);
  };
  const remove = () => picked !== null && void edit.write(t, (rows) => rows.filter((_, k) => k !== picked));
  const link = (f: string) => picked !== null && fi >= 0 && void edit.write(t, (rows) => rows.map((r, k) => (k === picked ? r.map((w, j) => (j === fi ? f : w)) : r)));
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonGroup name="Processes" slot="processes-group">
              <RibbonRow>
                <RibbonButton icon={<Plus />} disabled={!t.own_rows} onClick={() => void add()} title="A process last in the list, its order next, not digging until said" slot="processes-new">
                  New process
                </RibbonButton>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild disabled={picked === null || fields.length === 0 || !t.own_rows}>
                    <span>
                      <RibbonButton icon={<Link2 />} disabled={picked === null || fields.length === 0 || !t.own_rows} onClick={() => undefined} title={picked === null ? 'Pick a process first' : `The number field of ${view.table?.name ?? 'the table'} the picked process takes down`} slot="processes-link">
                        Link field…
                      </RibbonButton>
                    </span>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start">
                    {fields.map((f) => (
                      <DropdownMenuItem key={f.name} data-slot="processes-link-to" data-field={f.name} onSelect={() => link(f.name)}>
                        {f.name}
                        {f.unit ? ` (${unitName(f.unit)})` : ''}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuContent>
                </DropdownMenu>
                <RibbonButton icon={<Trash2 />} disabled={picked === null || !t.own_rows} onClick={remove} title="Takes the picked process out; rates and rules naming it stay until changed" slot="processes-remove">
                  Remove
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Table">
              <RibbonRow>
                <RibbonButton icon={<SquareArrowOutUpRight />} onClick={() => openItem('case', t.id)} title="The processes table in a tab of its own: its grid, a CSV in or out, a formula" slot="processes-open">
                  Open in a tab
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
          </>,
          ribbonSlot,
        )}
      <PageSplit
        title="Processes"
        line="What the scenario does to the reserves: each process takes down a number field of the table, a block whose field is zero has no task for it. Equal orders don't wait on each other; digs says a process digs its block; by blast unit makes one task a blast unit."
        main={
          <SetupGrid
            t={t}
            rows={allRows(t)}
            edit={edit}
            picked={picked}
            onPick={setPick}
            choices={{ field: ['', ...fields.map((f) => f.name)], digs: ['', 'yes', 'no'], by: ['', 'leaf', 'blast unit'], on: ['', 'yes', 'no'] }}
            fresh={() => ({ order: String(t.rows.length + 1), digs: 'no' })}
            addLabel="+ Process"
            extra={{ name: 'units that do it', value: (r) => doers(cellIn(t, r, 'process')).join(', ') || 'none' }}
          />
        }
        side={
          <>
            {row ? (
              <SideCard title={name || `Row ${(picked ?? 0) + 1}`} slot="process-picked">
                <p data-slot="process-field">
                  {field ? (
                    <>
                      Takes down <span className="font-medium">{field}</span>
                      {fieldOf?.unit ? ` (${unitName(fieldOf.unit)})` : ''} on {view.table?.name ?? 'the table'}
                      {!fieldOf && view.table ? <span className="text-destructive">: not a number field of {view.table.name}</span> : null}.
                    </>
                  ) : (
                    <span className="text-destructive">Linked to no field yet: Link field… on the ribbon.</span>
                  )}
                </p>
                <p data-slot="process-units">Units with a rate for it: {doers(name).join(', ') || 'none yet (Rates)'}.</p>
                {capacity && (
                  <p data-slot="process-capacity">
                    First year: {fmt(capacity.work, 0)} h of work at the fastest unit, against {fmt(capacity.hours, 0)} operating h of {capacity.units.join(', ') || 'no unit'}.
                  </p>
                )}
                <div data-slot="process-rules">
                  Its dependencies:{' '}
                  {depRows.length === 0
                    ? 'none'
                    : depRows.map((d, k) => {
                        const rule = view.rules.find((x) => x.row === d + 1);
                        return (
                          <span key={d}>
                            {k > 0 && ' · '}
                            <TextButton onClick={() => focusPart(view.id, 'dependencies')} title="The dependencies page">
                              {rule?.name ?? cellIn(deps!, deps!.rows[d], 'rule')}
                            </TextButton>
                            {rule && !rule.on ? ' (off)' : ''}
                          </span>
                        );
                      })}
                </div>
              </SideCard>
            ) : (
              <Empty words="Pick a process to see what it takes down and who does it." />
            )}
            <CheckSays view={view} part="processes" />
            <p className="text-muted-foreground">Number fields of {view.table?.name ?? 'the table'}: {fields.map((f) => f.name).join(' · ') || 'none'}</p>
          </>
        }
      />
    </>
  );
}

/**
 * The Rates page (0132, decision 5): every rate side by side, as a grid of units and classes by processes or a list by
 * unit or by process; beside it the picked row, Show on the pit, and the rows to fix. The first row that fits a block
 * gives a unit its rate there. Its ribbon: New rate, Remove, From a parameter; Grid, By unit, By process; Rows to fix.
 */
function RatesPage({ view, edit, ribbonSlot }: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const t = view.tables.find((x) => x.part === 'rates');
  const [picked, setPick] = usePicked(t?.rows.length ?? 0, null);
  const [showAs, setShowAs] = useState<RatesShow>('grid');
  const [fixOn, setFixOn] = useState(true);
  if (!t) return <Empty words="No rates table: make or pick one in its Settings." />;
  const units = unitsOf(view);
  const fleet = units.map((u) => ({ name: u.name, cls: u.cls }));
  const procs = view.tables.find((x) => x.part === 'processes');
  const processNames = procs ? procs.rows.map((r) => cellIn(procs, r, 'process')).filter(Boolean) : [];
  const rateRows = t.rows.map((r) => ({ unit: cellIn(t, r, 'unit'), process: cellIn(t, r, 'process'), where: cellIn(t, r, 'where'), rate: cellIn(t, r, 'rate') }));
  const toFix = ratesToFix(rateRows, fleet, processNames);
  const who = [...new Set([...units.map((u) => u.name), ...units.map((u) => u.cls).filter(Boolean)])];
  const params = paramColumns(view.params, true);
  const ri = colIndex(t, 'rate');
  const add = async (values: Record<string, string> = {}) => {
    if (await edit.write(t, (rows) => [...rows, rowOf(t, values)])) setPick(t.rows.length);
  };
  const setRate = (row: number, w: string) => ri >= 0 && void edit.write(t, (rows) => rows.map((r, k) => (k === row ? r.map((x, j) => (j === ri ? w : x)) : r)));
  const remove = () => picked !== null && void edit.write(t, (rows) => rows.filter((_, k) => k !== picked));
  const row = picked === null ? null : rateRows[picked];
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonGroup name="Rates" slot="rates-group">
              <RibbonRow>
                <RibbonButton icon={<Plus />} disabled={!t.own_rows} onClick={() => void add()} title="A rates row last in the table: who, the process, where and the rate typed in it" slot="rates-new">
                  New rate
                </RibbonButton>
                <RibbonButton icon={<Trash2 />} disabled={picked === null || !t.own_rows} onClick={remove} title="Takes the picked rates row out" slot="rates-remove">
                  Remove
                </RibbonButton>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild disabled={picked === null || params.length === 0 || !t.own_rows}>
                    <span>
                      <RibbonButton icon={<SquareFunction />} disabled={picked === null || params.length === 0 || !t.own_rows} onClick={() => undefined} title={params.length === 0 ? 'No parameter table has a number column' : picked === null ? 'Pick a rates row first' : "The picked row's rate read from a parameter table's column, a block at a time"} slot="rates-from-param">
                        From a parameter…
                      </RibbonButton>
                    </span>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start">
                    {params.map((w) => (
                      <DropdownMenuItem key={w} data-slot="rates-param" data-param={w} onSelect={() => picked !== null && setRate(picked, w)}>
                        {w}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuContent>
                </DropdownMenu>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Show" slot="rates-show-group">
              <RibbonRow>
                <span className="self-center" data-slot="rates-show" data-on={showAs}>
                  <Choice value={showAs} options={RATES_SHOWS} labels={RATES_SHOW_WORDS} onChange={setShowAs} label="The rates as a grid, or a list by unit or by process" />
                </span>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Check">
              <RibbonRow>
                <RibbonButton icon={<TriangleAlert />} pressed={fixOn} onClick={() => setFixOn(!fixOn)} title="The rows to fix beside the rates: a unit, a process or a rate the setup hasn't" slot="rates-to-fix-toggle">
                  Rows to fix{toFix.length ? ` (${toFix.length})` : ''}
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
          </>,
          ribbonSlot,
        )}
      <PageSplit
        title="Rates"
        line="How fast each unit or class does each process, an operating hour: a number, or a field or a parameter's column. The first row that fits a block gives a unit its rate there, so a unit's own row above its class's wins; paths say where it goes, dependencies when."
        main={
          showAs === 'grid' ? (
            <RatesGrid rows={rateRows} fleet={fleet} processes={processNames} picked={picked} onPick={setPick} onRate={setRate} onAdd={(unit, process) => void add({ unit, process })} editable={t.own_rows} />
          ) : (
            <SetupGrid
              t={t}
              rows={ratesOrder(rateRows, showAs, fleet, processNames)}
              edit={edit}
              picked={picked}
              onPick={setPick}
              choices={{ unit: ['', ...who], process: ['', ...processNames] }}
              suggest={{ rate: [...(view.table?.numbers.map((f) => f.name) ?? []), ...params] }}
              addLabel="+ Rate"
            />
          )
        }
        side={
          <>
            {row && picked !== null ? (
              <SideCard title={`Row ${picked + 1}: ${row.unit || '—'}, ${row.process || '—'}`} slot="rate-picked">
                <p>
                  Rate: <span className="font-medium tabular-nums">{row.rate || '—'}</span> an operating hour; {row.where.trim() ? `where ${row.where.trim()}` : 'everywhere'}.
                </p>
                <ShowReach reach={{ ratesRow: picked + 1 }} label={`The blocks rates row ${picked + 1}'s where covers, on the pit`} />
              </SideCard>
            ) : (
              <Empty words="Pick a rate to see where it holds and show it on the pit." />
            )}
            {fixOn && (
              <SideCard title={`To fix${toFix.length ? ` (${toFix.length})` : ''}`} slot="rates-to-fix">
                {toFix.length === 0 && <span className="text-muted-foreground">Nothing: every row names a unit or class, a process and a rate.</span>}
                {toFix.map((f) => (
                  <TextButton key={`${f.row}-${f.words}`} tone="danger" className="text-left" onClick={() => setPick(f.row)} data-slot="rates-fix-line" data-row={f.row + 1}>
                    {f.words}
                  </TextButton>
                ))}
                <CheckSays view={view} part="rates" />
              </SideCard>
            )}
          </>
        }
      />
    </>
  );
}

/** The rates as a grid (0132, decision 5): a row a unit or class, a column a process, each cell its first row's rate typed in place. */
function RatesGrid({
  rows,
  fleet,
  processes,
  picked,
  onPick,
  onRate,
  onAdd,
  editable,
}: {
  rows: { unit: string; process: string; where: string; rate: string }[];
  fleet: { name: string; cls: string }[];
  processes: string[];
  picked: number | null;
  onPick: (row: number) => void;
  onRate: (row: number, rate: string) => void;
  onAdd: (unit: string, process: string) => void;
  editable: boolean;
}) {
  const grid = ratesGrid(rows, fleet, processes);
  if (grid.who.length === 0 && grid.columns.length === 0) return <Empty words="No units and no processes yet: New unit on Equipment, New process on Processes." />;
  return (
    <div className="overflow-x-auto" data-slot="rates-grid" data-who={grid.who.length} data-processes={grid.columns.length}>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border text-muted-foreground">
            <th className="px-1 py-0.5 text-left font-medium">Unit or class</th>
            {grid.columns.map((p) => (
              <th key={p} className="px-1 py-0.5 text-right font-medium whitespace-nowrap">
                {p}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {grid.who.map((w) => (
            <tr key={w.name} className="border-b border-border/60" data-slot="rates-grid-row" data-who={w.name} data-kind={w.kind}>
              <td className={cn('px-1 whitespace-nowrap', w.kind === 'unknown' && 'text-destructive')} title={w.kind === 'unknown' ? 'Not a unit or class of the equipment' : w.kind === 'class' ? 'A class: its rate holds for each unit of it with no row of its own above' : undefined}>
                {w.name}
                {w.kind === 'class' ? ' (class)' : w.kind === 'unknown' ? ' ⚠' : ''}
              </td>
              {grid.columns.map((p) => {
                const cell = grid.cell(w.name, p);
                const first = cell[0];
                return (
                  <td key={p} className={cn('px-0.5 text-right', first !== undefined && cell.includes(picked ?? -1) && 'bg-primary/10')} data-slot="rates-cell" {...(first !== undefined ? numberCell('rates', first, 'rate') : {})} data-who={w.name} data-process={p} data-rows={cell.map((r) => r + 1).join(' ')} onClick={first !== undefined ? () => onPick(first) : undefined}>
                    {first === undefined ? (
                      editable ? (
                        <TextButton className="text-muted-foreground" title={`A rates row: ${w.name} on ${p}`} onClick={() => onAdd(w.name, p)} data-slot="rates-cell-add">
                          +
                        </TextButton>
                      ) : (
                        <span className="text-muted-foreground">—</span>
                      )
                    ) : (
                      <span className="inline-flex items-center justify-end gap-1">
                        {editable ? <SetupCell value={rows[first].rate} numeric label={`${w.name}'s rate on ${p}`} onCommit={(r) => onRate(first, r)} /> : <span className="tabular-nums">{rows[first].rate}</span>}
                        {cell.length > 1 && (
                          <span className="text-muted-foreground" title={cell.map((r) => `Row ${r + 1}: ${rows[r].rate} ${rows[r].where.trim() ? `where ${rows[r].where.trim()}` : 'everywhere'}`).join('\n')}>
                            +{cell.length - 1}
                          </span>
                        )}
                        {rows[first].where.trim() && cell.length === 1 && (
                          <span className="text-muted-foreground" title={`where ${rows[first].where.trim()}`}>
                            ⌖
                          </span>
                        )}
                      </span>
                    )}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function DowntimeCard({ view, edit, picked = null, onPick }: { view: ScheduleSetupView; edit: Edit; picked?: number | null; onPick?: (row: number) => void }) {
  const t = view.tables.find((x) => x.part === 'downtime');
  if (!t) return <Empty words="No downtime table: make or pick one in its Settings." />;
  const units = unitsOf(view);
  const who = [...new Set([...calendarNames(view), ...units.map((u) => u.cls).filter(Boolean), ...units.map((u) => u.name), ...(view.tables.some((x) => x.part === 'plant') ? ['Plant'] : [])])];
  return (
    <div className="flex flex-col gap-1" data-slot="downtime-body">
      <p className="text-muted-foreground">Each row to a calendar (every unit on it), a class, a unit or the wash plant, from and to a day (both in), hours lost a day or empty for the whole day.</p>
      <SetupGrid t={t} rows={allRows(t)} edit={edit} choices={{ who: ['', ...who] }} addLabel="+ Downtime" picked={picked} onPick={onPick} />
    </div>
  );
}

/** The rules a dependencies row may be, and what each reads besides `on`, `processes` and `where`. */
const RULES: readonly (readonly [string, string])[] = [
  ['process order', "a leaf's task after its next lower order (drill, charge, blast, dig); lag"],
  ['down the stack', "a leaf's first tasks after the last of the leaf above in its block; lag"],
  ['along the strip', 'digging a block after the one before along its strip; group (a grouping or a field, else each block), order (1 to n, n to 1 or a list), within (order, any, or a grouping: Area), lag'],
  ['across strips', 'a group after the same group on the strip before, dug to the horizon at (a seam or bench); group, order, within (a grouping: Area keeps each strip waiting within its area), lag'],
  ['before', 'everything in from finished before anything in to starts, each a place (pit: North; strip: 1; seam: Upper); in to, strip: +1 is the next strip there is; a missing seam or bench is stood for by the next one; lag'],
  ['rolling ramp', 'ground left standing in each strip for trucks, a bench deeper a block, until the next strip is dug down to there; ramp (its name), down (blocks 1 to 7; blocks 5 to 2, then back 3 to 5; from block 1 east, at 10 %), lag'],
  ['blast unit', 'the blocks blasted at once: group (the blast group field) by horizon (the blast horizon field); processes by blast unit are one task a unit'],
  ['hold', 'the leaves where keeps start no sooner than until (a date)'],
  ['link', 'the first tasks on the leaves to keeps after the last on the leaves from keeps; lag'],
];

/** The rule kinds a dependencies row may be, for the Kinds filter: All and each rule (0132, P2). */
const RULE_KINDS = ['all', ...RULES.map(([r]) => r)];
const RULE_KIND_WORDS: Record<string, string> = Object.fromEntries(RULE_KINDS.map((k) => [k, k === 'all' ? 'All' : k[0].toUpperCase() + k.slice(1)]));

/** The Dependencies page's sheets (0134): the rules a row a rule, or what they all come to, played on the pit beside it. */
function DependenciesSheets(props: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const sheet = useSyncExternalStore(onDependenciesSheet, dependenciesSheet);
  const reach = useContext(ReachContext);
  const t = props.view.tables.find((x) => x.part === 'dependencies');
  const namesT = props.view.tables.find((x) => x.part === 'names');
  // A rule tried without, then wanted: `no` under its `on`.
  const switchOff = async (rows: number[]) => {
    const at = t ? colIndex(t, 'on') : -1;
    return !!t && at >= 0 && (await props.edit.write(t, (rs) => rs.map((r, k) => (rows.includes(k + 1) ? r.map((w, i) => (i === at ? 'no' : w)) : r))));
  };
  return (
    <>
      {props.ribbonSlot &&
        createPortal(
          <RibbonGroup name="Show" slot="dependencies-sheets-group">
            <RibbonRow>
              <span className="self-center" data-slot="dependencies-sheets" data-on={sheet}>
                <Choice
                  value={sheet}
                  options={DEPENDENCIES_SHEETS}
                  labels={DEPENDENCIES_WORDS}
                  onChange={(next) => {
                    reach?.ask(null);
                    showDependenciesSheet(next);
                  }}
                  label="The dependencies as lines, the table they're stored in, or their release logic played on the pit before any equipment"
                />
              </span>
            </RibbonRow>
          </RibbonGroup>,
          props.ribbonSlot,
        )}
      {sheet === 'lines' ? (
        <DependencyLines view={props.view} edit={props.edit} ribbonSlot={props.ribbonSlot} asked={reach?.asked?.ruleRow ?? null} looping={!!reach?.asked && 'loop' in reach.asked} onShow={(ruleRow) => reach?.ask(ruleRow === null ? null : { ruleRow })} drawn={reach?.asked ? reach.ids : NONE_DRAWN} onLoop={() => reach?.ask({ loop: true })} onTable={() => showDependenciesSheet('table')} onNames={(names, only) => reach?.ask({ names, only })} namesGrid={namesT ? <SetupGrid t={namesT} rows={allRows(namesT)} edit={props.edit} addLabel="+ Place" /> : null} />
      ) : sheet === 'table' ? <DependenciesPage {...props} /> : <ReleasePanel onSwitchOff={t?.own_rows ? switchOff : null} />}
    </>
  );
}

/**
 * The Dependencies page (D1; 0132, P2): a row a rule, each switched on or off, every rule's links counted from the check;
 * beside it the picked rule, what it does, its links and Show on the pit (strong where it holds a block back, pale on what
 * that block waits for). Its ribbon: New rule, Copy rule, Remove; the kind shown; Find loops and Show on the pit.
 */
function DependenciesPage({ view, edit, ribbonSlot }: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const { runRecord } = useWorkspace();
  const reach = useContext(ReachContext);
  const t = view.tables.find((x) => x.part === 'dependencies');
  const [picked, setPick] = usePicked(t?.rows.length ?? 0);
  const [kind, setKind] = useState('all');
  const counted = (r: (typeof view.rules)[number]) => (!r.on ? 'off' : r.rule === 'hold' ? `${r.links} held` : r.rule === 'blast unit' ? numbered(r.links, 'unit') : r.needed < r.links ? `${r.links.toLocaleString('en-AU')}, ${r.needed.toLocaleString('en-AU')} needed` : `${r.links}`);
  if (!t) {
    const make = async () => {
      const outcome = await runRecord('schedule.make_part', { schedule: view.id, part: 'dependencies' });
      edit.say(outcome.error ? refused(outcome.error) : ok(`${outcome.record?.messages?.[0] ?? 'Made'}; one undo puts it back`));
    };
    return (
      <CardBody title="Dependencies" line="This schedule has no dependencies table, so its tasks are linked by the three rules: process order, down the stack and along the strip.">
        <div className="flex flex-col gap-0.5" data-slot="schedule-rules">
          {view.rules.map((r) => (
            <span key={r.name}>
              {r.name}: <span className="tabular-nums">{counted(r)}</span> links
            </span>
          ))}
        </div>
        <PanelButton row className="mt-1 self-start" onClick={() => void make()} title="Makes a dependencies table with the three rules, picked as this schedule's (one undo)" data-slot="schedule-make-dependencies">
          <Plus className="size-3" /> Make a dependencies table
        </PanelButton>
      </CardBody>
    );
  }
  const fields = [...(view.table?.words ?? []), ...(view.table?.numbers.map((f) => f.name) ?? [])];
  const procs = view.tables.find((x) => x.part === 'processes');
  const processNames = procs ? procs.rows.map((r) => cellIn(procs, r, 'process')).filter(Boolean) : [];
  const ruleOf = (row: number) => view.rules.find((x) => x.row === row + 1);
  // Each row's rule as the check read it, by its row: rows left blank have none.
  const links = {
    name: 'links',
    value: (row: string[], tt: SetupTableView) => {
      const r = ruleOf(tt.rows.indexOf(row));
      return r ? counted(r) : '';
    },
  };
  const rows = rulesOfKind(t.rows.map((r) => cellIn(t, r, 'rule')), kind);
  const add = async (rule: string) => {
    if (await edit.write(t, (rs) => [...rs, rowOf(t, { rule })])) setPick(t.rows.length);
  };
  const copy = async () => {
    if (picked === null) return;
    if (await edit.write(t, (rs) => [...rs.slice(0, picked + 1), [...rs[picked]], ...rs.slice(picked + 1)])) setPick(picked + 1);
  };
  const remove = () => picked !== null && void edit.write(t, (rs) => rs.filter((_, k) => k !== picked));
  const depLines = view.check.filter((l) => l.part === 'dependencies');
  const findLoops = () => {
    const bad = depLines.find((l) => !l.ok);
    edit.say(bad ? (bad.refuses ? refused(`${bad.title}: ${bad.said}`) : ok(`${bad.title}: ${bad.said}`)) : ok(depLines.length ? `${depLines.map((l) => l.said || l.title).join('; ')}: no loop` : 'The dependencies are checked once the setup before them passes'));
  };
  const picking = picked === null ? null : ruleOf(picked);
  const ruleRow = picked === null ? 0 : picked + 1;
  const shown = !!reach?.asked?.ruleRow && reach.asked.ruleRow === ruleRow;
  const canShow = picking !== undefined && picking !== null && view.ready;
  const words = picked === null ? '' : (RULES.find(([r]) => same(r, cellIn(t, t.rows[picked], 'rule')))?.[1] ?? '');
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonGroup name="Rules" slot="rules-group">
              <RibbonRow>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild disabled={!t.own_rows}>
                    <span>
                      <RibbonButton icon={<Plus />} disabled={!t.own_rows} onClick={() => undefined} title="A rule last in the table, of the kind picked" slot="rules-new">
                        New rule…
                      </RibbonButton>
                    </span>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start">
                    {RULES.map(([r, w]) => (
                      <DropdownMenuItem key={r} data-slot="rules-new-kind" data-rule={r} onSelect={() => void add(r)} title={w}>
                        {r}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuContent>
                </DropdownMenu>
                <RibbonButton icon={<CopyPlus />} disabled={picked === null || !t.own_rows} onClick={() => void copy()} title="A copy of the picked rule under it, to change what it keeps" slot="rules-copy">
                  Copy rule
                </RibbonButton>
                <RibbonButton icon={<Trash2 />} disabled={picked === null || !t.own_rows} onClick={remove} title="Takes the picked rule out (switch it off instead to keep it)" slot="rules-remove">
                  Remove
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Kinds">
              <RibbonRow>
                <Select className="h-7 self-center" aria-label="The kind of rule shown" value={kind} onChange={(e) => setKind(e.target.value)} data-slot="rules-kind">
                  {RULE_KINDS.map((k) => (
                    <option key={k} value={k}>
                      {RULE_KIND_WORDS[k]}
                    </option>
                  ))}
                </Select>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Check">
              <RibbonRow>
                <RibbonButton icon={<RotateCw />} onClick={findLoops} title="Says whether the rules make a loop, as the check finds it, naming the rules in it" slot="rules-find-loops">
                  Find loops
                </RibbonButton>
                <RibbonButton icon={<Eye />} pressed={shown} disabled={!canShow && !shown} onClick={() => reach?.ask(shown ? null : { ruleRow })} title={canShow ? 'The blocks the picked rule holds back, strong, and those they wait for, pale' : view.ready ? 'Pick a rule first' : 'The check must pass first'} slot="rules-show">
                  Show on the pit
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
          </>,
          ribbonSlot,
        )}
      <PageSplit
        title="Dependencies"
        line="The rules that release a task: a row a rule, each switched on or off; every link a rule makes carries its name, so a task's why says which rule held it. Processes empty is the rule's own; where filters the leaves (strip: 1-5; seam: U). A lag is 12 h, 2 days or 50 % (a share of the task before), or a parameter's column."
        main={
          <SetupGrid
            t={t}
            rows={rows}
            edit={edit}
            picked={picked}
            onPick={setPick}
            choices={{ rule: ['', ...RULES.map(([r]) => r)], on: ['', 'yes', 'no'] }}
            suggest={{ processes: processNames, group: [...groupingsOf(view), ...fields], within: ['order', 'any', ...groupingsOf(view)], horizon: fields, order: ['1 to n', 'n to 1'], lag: ['12 h', '1 day', '2 days', '50 %', ...paramColumns(view.params, true)], until: paramColumns(view.params, false) }}
            fresh={() => ({ rule: kind === 'all' ? '' : kind })}
            addLabel="+ Rule"
            extra={links}
            empty={kind === 'all' ? undefined : `No ${kind} rule: New rule… makes one.`}
          />
        }
        side={
          <>
            {picked !== null ? (
              <SideCard
                title={
                  <>
                    {picking?.name ?? (cellIn(t, t.rows[picked], 'rule') || `Row ${picked + 1}`)} <small className="font-normal text-muted-foreground">{picking ? (picking.on ? `${counted(picking)} links` : 'off') : 'not read yet'}</small>
                  </>
                }
                slot="rule-picked"
              >
                {words && <p>{words}.</p>}
                {picking && picking.on && picking.needed < picking.links && !['hold', 'blast unit'].includes(picking.rule) && (
                  <p data-slot="rule-covered">
                    {picking.needed === 0 ? 'It adds nothing: every link it makes is' : `${(picking.links - picking.needed).toLocaleString('en-AU')} of its links are`} covered by {picking.by.join(', ')}, so a run leaves {picking.needed === 0 ? 'them' : 'those'} out and no task moves.
                  </p>
                )}
                {picking && lineGaps(picking.gaps).map((words) => (
                  <p key={words} data-slot="rule-filled">
                    {words}.
                  </p>
                ))}
                <p className="text-muted-foreground">Row {picked + 1}. Each link it makes carries its name, so a task held by it says so in its why.</p>
                {picking && (
                  <TextButton tone={shown ? 'primary' : 'plain'} className={cn('self-start', shown && 'font-semibold')} disabled={!canShow && !shown} onClick={() => reach?.ask(shown ? null : { ruleRow })} data-slot="rule-show" data-on={shown ? 'yes' : 'no'}>
                    <Eye className="size-3" /> {shown ? 'Shown on the pit' : 'Show on the pit'}
                  </TextButton>
                )}
              </SideCard>
            ) : (
              <Empty words="Pick a rule to see what it does and show it on the pit." />
            )}
            <CheckSays view={view} part="dependencies" />
            <SideCard title="The rules" slot="schedule-rule-words">
              <div className="grid grid-cols-[auto_1fr] gap-x-2 gap-y-0.5 text-muted-foreground">
                {RULES.map(([r, w]) => [
                  <span key={`${r}-n`} className="font-medium text-foreground">
                    {r}
                  </span>,
                  <span key={`${r}-w`}>{w}</span>,
                ])}
              </div>
            </SideCard>
          </>
        }
      />
    </>
  );
}

/** The groupings the Groups table names, in its order: words the rules' group, within and where may use. */
const groupingsOf = (view: ScheduleSetupView) => {
  const t = view.tables.find((x) => x.part === 'groups');
  return t ? [...new Set(t.rows.map((r) => cellIn(t, r, 'grouping').trim()).filter(Boolean))] : [];
};

const HOWS: readonly (readonly [string, string])[] = [
  ['range', 'filter words or a named range (strip: 1-12; range: North), the group named in the row'],
  ['inside', 'inside a closed string in plan (its name, or a layer of them), by the block’s centre, so a block is never split'],
  ['every', 'every n blocks along each strip (a number or a parameter’s column), each group named by its first and last block'],
  ['length', 'blocks added along the strip until their length reaches the value: a field and the length (Length: 250)'],
  ['split lines', 'strings crossing the strips: a group ends where a line passes between two blocks'],
  ['field', 'the word in a field of the table, calculated columns too'],
  ['parameter', 'the word a parameter’s column gives each leaf (Area settings › group), so the groups are set in the parameter table'],
];

/** The Groups page's sheets: the groups and, beside them, the sorts (0133, decision 7). It opens on the sorts where they're
 *  what the check says to put right. */
function GroupsSheets(props: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const wrong = (part: string) => props.view.check.some((c) => c.part === part && !c.ok);
  const [sheet, setSheet] = useState(() => (wrong('sorts') && !wrong('groups') ? 'sorts' : groupsSheetWas));
  return (
    <>
      {props.ribbonSlot &&
        createPortal(
          <RibbonGroup name="Show" slot="groups-sheets-group">
            <RibbonRow>
              <span className="self-center" data-slot="groups-sheets" data-on={sheet}>
                <Choice
                  value={sheet}
                  options={GROUPS_SHEETS}
                  labels={GROUPS_WORDS}
                  onChange={(next) => {
                    groupsSheetWas = next;
                    setSheet(next);
                  }}
                  label="The groups tasks go in, or the sorts a path goes by"
                />
              </span>
            </RibbonRow>
          </RibbonGroup>,
          props.ribbonSlot,
        )}
      {sheet === 'groups' ? <GroupsPage {...props} /> : <SortsPage {...props} />}
    </>
  );
}

/**
 * The Sorts sheet (0133, decision 7): the scenario's own sorts, a row a sort, its name and what it goes by, as a path
 * line's order writes it; beside it the picked sort in words and where it's used. A name changed is followed by every line
 * that names it, and one in use isn't deleted. The pad makes them too, tried on a line's tasks first.
 */
function SortsPage({ view, edit, ribbonSlot }: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const t = view.tables.find((x) => x.part === 'sorts');
  const [picked, setPick] = usePicked(t?.rows.length ?? 0);
  const uses = useNameUses(view);
  const line = 'A sort is a name for what comes first and what breaks a tie. A path line names it after order, so it’s changed here once for every line. Each thing it goes by is a level, a group or a number field, or one field over another, with ↑ for lowest first or ↓ for highest first and a comma between.';
  if (!t)
    return (
      <CardBody title="Sorts" line={line}>
        <span className="text-muted-foreground">This scenario has no sorts of its own yet. New sort beside a unit’s path makes one too, tried on the path’s tasks first.</span>
        <PanelButton row className="mt-1 self-start" onClick={() => void edit.run('schedule.make_part', { schedule: view.id, part: 'sorts' })} title="Makes an empty sorts table, this scenario's own (one undo)" data-slot="schedule-make-sorts">
          <Plus className="size-3" /> Make a sorts table
        </PanelButton>
      </CardBody>
    );
  const nameOf = (r: number) => cellIn(t, t.rows[r], 'sort').trim();
  const used = picked === null ? null : uses('sort', nameOf(picked));
  const fields = view.table?.numbers.map((f) => f.name) ?? [];
  const add = async () => {
    if (await edit.write(t, (rows) => [...rows, rowOf(t, {})])) setPick(t.rows.length);
  };
  const remove = (r: number) => void (nameOf(r) ? edit.run('schedule.delete_sort', { schedule: view.id, name: nameOf(r) }) : edit.write(t, (rows) => rows.filter((_, k) => k !== r)));
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <RibbonGroup name="Sorts" slot="sorts-group">
            <RibbonRow>
              <RibbonButton icon={<Plus />} disabled={!t.own_rows} onClick={() => void add()} title="A row last in the table: give it a name, then what it goes by" slot="sorts-new">
                New sort
              </RibbonButton>
              <RibbonButton icon={<Trash2 />} disabled={picked === null || !t.own_rows} onClick={() => picked !== null && remove(picked)} title="Takes the picked sort out; one a path line names stays, and says where" slot="sorts-remove">
                Remove
              </RibbonButton>
            </RibbonRow>
          </RibbonGroup>,
          ribbonSlot,
        )}
      <PageSplit
        title="Sorts"
        line={line}
        main={
          <SetupGrid
            t={t}
            rows={allRows(t)}
            edit={edit}
            picked={picked}
            onPick={setPick}
            suggest={{ by: [...groupingsOf(view), ...(view.table?.levels ?? []), ...fields.flatMap((f) => [`${f} ↓`, `${f} ↑`])] }}
            addLabel="+ Row"
            onRemove={remove}
            onCell={(r, column, value) => {
              const name = nameOf(r);
              // A name or what it goes by goes through the command: the lines follow, and what the table hasn't is refused.
              if (!name || !value) return false;
              if (same(column, 'sort')) return void edit.run('schedule.save_sort', { schedule: view.id, name: value, was: name }), true;
              return same(column, 'by') && (void edit.run('schedule.save_sort', { schedule: view.id, name, by: value }), true);
            }}
            empty="None yet: a name, and what it goes by."
          />
        }
        side={
          <>
            {picked !== null && nameOf(picked) ? (
              <SideCard title={nameOf(picked)} slot="sort-picked">
                <p>{cellIn(t, t.rows[picked], 'by').split(',').map((w) => w.trim()).filter(Boolean).join(', then ') || 'Nothing to go by yet.'}</p>
                <p className="text-muted-foreground" data-slot="sort-used">
                  {used && used.length > 3 ? `Used by ${used.join(', ')}` : usedSaid(used).replace(/^./, (c) => c.toUpperCase())}
                </p>
              </SideCard>
            ) : (
              <Empty words="Pick a sort to see where it's used." />
            )}
            <CheckSays view={view} part="sorts" />
          </>
        }
      />
    </>
  );
}

/**
 * The Groups page (0122, D2c; 0132, P3): the schedule's Groups table, a row a way of making groups, each row's leaves
 * counted, and the plan of the blocks coloured by grouping under it; beside it the picked row, its grouping's groups and
 * the ranged parameters filtered on it. Its ribbon: New group, Copy, Remove; New ranged parameter, Parameters…, Group plan.
 */
function GroupsPage({ view, edit, ribbonSlot }: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const { runRecord, summary } = useWorkspace();
  const t = view.tables.find((x) => x.part === 'groups');
  const [picked, setPick] = usePicked(t?.rows.length ?? 0);
  const [planOn, setPlanOn] = useState(true);
  const changed = revisionsOf(summary?.objects);
  const { plan, error } = useGroupsPlan(view.id, changed);
  const line =
    'A grouping is a column every task carries in this scenario only (Area, Mining group, Blast group), read by the dependencies, the rates and the parameters as a level is. Within a grouping the first row that fits a leaf wins; a leaf no row fits is its own block’s group. The reserves table is never changed.';
  const objects = summary?.objects ?? [];
  const paramObjects = objects.filter((o) => o.kind === 'parameter_table');
  const openParam = (name: string) => {
    const at = paramObjects.find((o) => same(o.name, name));
    if (at) openItem('dataflows', at.id);
  };
  if (!t) {
    const make = async () => {
      const outcome = await runRecord('schedule.make_part', { schedule: view.id, part: 'groups' });
      edit.say(outcome.error ? refused(outcome.error) : ok(`${outcome.record?.messages?.[0] ?? 'Made'}; one undo puts it back`));
    };
    return (
      <CardBody title="Groups" line={line}>
        <span className="text-muted-foreground">This scenario has no groups table, so each block is its own group.</span>
        <PanelButton row className="mt-1 self-start" onClick={() => void make()} title="Makes an empty groups table, this scenario's own (one undo)" data-slot="schedule-make-groups">
          <Plus className="size-3" /> Make a groups table
        </PanelButton>
        {view.table && <GroupsPlan schedule={view.id} plan={plan} error={error} say={edit.say} />}
      </CardBody>
    );
  }
  const strings = objects.filter((o) => o.kind === 'string').map((o) => o.name);
  const layers = (summary?.layers ?? []).map((l) => l.name);
  const fields = [...(view.table?.words ?? []), ...(view.table?.numbers.map((f) => f.name) ?? [])];
  const counted = {
    name: 'leaves',
    value: (row: string[], tt: SetupTableView): string => {
      const n = plan?.row_leaves[tt.rows.indexOf(row)];
      return n === undefined ? '' : n.toLocaleString('en-AU');
    },
  };
  const row = picked === null ? null : t.rows[picked];
  const grouping = row ? cellIn(t, row, 'grouping').trim() : '';
  const how = row ? cellIn(t, row, 'how').trim() : '';
  const made = plan?.groupings.find((g) => same(g.name, grouping)) ?? null;
  const ranged = paramsOnGrouping(view.params, grouping);
  const parts: PartRows[] = view.tables.map((x) => ({ part: x.part, columns: x.columns.map((c) => c.name), rows: x.rows }));
  const add = async () => {
    if (await edit.write(t, (rows) => [...rows, rowOf(t, { how: 'range' })])) setPick(t.rows.length);
  };
  const copy = async () => {
    if (picked === null) return;
    if (await edit.write(t, (rows) => [...rows.slice(0, picked + 1), [...rows[picked]], ...rows.slice(picked + 1)])) setPick(picked + 1);
  };
  const remove = () => picked !== null && void edit.write(t, (rows) => rows.filter((_, k) => k !== picked));
  const newRanged = async () => {
    if (!made) return;
    const name = freeName(`${made.name} settings`, paramObjects.map((o) => o.name));
    const outcome = await runRecord('parameters.save', { name, csv: rangedParameterCsv(made.name, made.groups) });
    if (outcome.error) return edit.say(refused(outcome.error));
    edit.say(ok(`Made ${name}, filtered on ${made.name}, a row for each of its ${made.groups.length} group names: type its values and rename its column, then name it in a setup cell (${name} › value); one undo puts it back`));
  };
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonGroup name="Groups" slot="groups-group">
              <RibbonRow>
                <RibbonButton icon={<Plus />} disabled={!t.own_rows} onClick={() => void add()} title="A row last in the table, made by a range until said" slot="groups-new">
                  New group
                </RibbonButton>
                <RibbonButton icon={<CopyPlus />} disabled={picked === null || !t.own_rows} onClick={() => void copy()} title="A copy of the picked row under it, to change" slot="groups-copy">
                  Copy
                </RibbonButton>
                <RibbonButton icon={<Trash2 />} disabled={picked === null || !t.own_rows} onClick={remove} title="Takes the picked row out; rules naming its grouping read each block as its own group" slot="groups-remove">
                  Remove
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
            <RibbonGroup name="Ranged parameters" slot="groups-ranged-group">
              <RibbonRow>
                <RibbonButton icon={<SquareFunction />} disabled={!made || made.groups.length === 0} onClick={() => void newRanged()} title={made ? `A parameter table filtered on ${made.name}, a row for each of its groups, a value to type for each` : 'Pick a row whose grouping has groups first'} slot="groups-new-ranged">
                  New ranged parameter
                </RibbonButton>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild disabled={view.params.length === 0}>
                    <span>
                      <RibbonButton icon={<SquareArrowOutUpRight />} disabled={view.params.length === 0} onClick={() => undefined} title={view.params.length ? 'A parameter table of the project, open to edit' : 'No parameter tables in the project yet'} slot="groups-params">
                        Parameters…
                      </RibbonButton>
                    </span>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start">
                    {view.params.map((p) => (
                      <DropdownMenuItem key={p.name} data-slot="groups-param" data-name={p.name} onSelect={() => openParam(p.name)}>
                        {p.name}
                        {p.filters.length ? ` (by ${p.filters.join(', ')})` : ''}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuContent>
                </DropdownMenu>
                <RibbonButton icon={<Grid3x3 />} pressed={planOn} onClick={() => setPlanOn(!planOn)} title="The blocks in plan, coloured by a grouping; a box dragged picks blocks to put in a group" slot="groups-plan-toggle">
                  Group plan
                </RibbonButton>
              </RibbonRow>
            </RibbonGroup>
          </>,
          ribbonSlot,
        )}
      <PageSplit
        title="Groups"
        line={line}
        main={
          <>
            <SetupGrid
              t={t}
              rows={allRows(t)}
              edit={edit}
              picked={picked}
              onPick={setPick}
              choices={{ how: ['', ...HOWS.map(([h]) => h)] }}
              suggest={{ grouping: [...new Set([...groupingsOf(view), 'Area', 'Mining group', 'Blast group'])], value: [...paramColumns(view.params, false), ...strings, ...layers, ...fields], order: paramColumns(view.params, true) }}
              fresh={() => ({ how: 'range' })}
              addLabel="+ Row"
              extra={counted}
              // A grouping's only row given another name renames it everywhere; one of several goes to another grouping.
              onCell={(r, column, value) => {
                const was = cellIn(t, t.rows[r], 'grouping').trim();
                if (!same(column, 'grouping') || !was || !value || groupingsOf(view).some((g) => same(g, value) && !same(g, was)) || t.rows.filter((x) => same(cellIn(t, x, 'grouping'), was)).length > 1) return false;
                return void edit.run('schedule.save_grouping', { schedule: view.id, name: value, was }), true;
              }}
            />
            {planOn && view.table && (
              <div className="mt-3" data-slot="groups-plan-wrap">
                <GroupsPlan schedule={view.id} plan={plan} error={error} say={edit.say} />
              </div>
            )}
          </>
        }
        side={
          <>
            {row ? (
              <SideCard title={grouping ? `${grouping}${cellIn(t, row, 'group').trim() ? `: ${cellIn(t, row, 'group').trim()}` : ''}` : `Row ${(picked ?? 0) + 1}`} slot="group-picked">
                <p data-slot="group-how">
                  {how ? (
                    <>
                      <span className="font-medium">{how}</span>: {HOWS.find(([h]) => same(h, how))?.[1] ?? 'not a way the table knows'}
                    </>
                  ) : (
                    <span className="text-destructive">No how yet: range, inside, every, length, split lines, field or parameter.</span>
                  )}
                </p>
                <p data-slot="group-leaves">{plan ? `This row puts ${numbered(plan.row_leaves[picked ?? 0] ?? 0, 'leaf', 'leaves')} in a group.` : 'Counting its leaves…'}</p>
                {made && (
                  <p data-slot="group-grouping" data-groups={made.groups.length}>
                    {made.name}: {made.counts[0].toLocaleString('en-AU')} group{made.counts[0] === 1 ? '' : 's'} on {numbered(made.counts[1], 'leaf', 'leaves')}
                    {made.counts[2] ? `, ${made.counts[2].toLocaleString('en-AU')} left to their block` : ''}
                    {made.groups.length && made.groups.length <= 12 ? ` (${made.groups.join(', ')})` : ''}.
                  </p>
                )}
              </SideCard>
            ) : (
              <Empty words="Pick a row to see what it makes." />
            )}
            <SideCard title="Ranged parameters" slot="groups-ranged">
              {!grouping ? (
                <span className="text-muted-foreground">A parameter table filtered on a grouping gives each group its own value: a lag, an every count, an order.</span>
              ) : ranged.length === 0 ? (
                <span className="text-muted-foreground" data-slot="groups-ranged-none">
                  No parameter table is filtered on {grouping} yet{made ? ': New ranged parameter makes one, a row a group.' : '.'}
                </span>
              ) : (
                ranged.map((p) => {
                  const by = cellsNaming(parts, p.name);
                  return (
                    <div key={p.name} data-slot="groups-ranged-table" data-name={p.name}>
                      <TextButton onClick={() => openParam(p.name)} title="Open it to edit" className="font-medium">
                        {p.name}
                      </TextButton>{' '}
                      by {p.filters.join(', ')}: {p.columns.map((c) => c.name).join(', ') || 'no columns'}.{' '}
                      <span className="text-muted-foreground">{by.length ? `Read by ${by.map((c) => `${c.part} row ${c.row} ${c.column}`).join(', ')}.` : 'No setup cell names it yet.'}</span>
                    </div>
                  );
                })
              )}
            </SideCard>
            <CheckSays view={view} part="groups" />
            <div className="grid grid-cols-[auto_1fr] gap-x-2 gap-y-0.5 text-muted-foreground" data-slot="schedule-how-words">
              {HOWS.map(([h, w]) => [
                <span key={`${h}-n`} className="font-medium text-foreground">
                  {h}
                </span>,
                <span key={`${h}-w`}>{w}</span>,
              ])}
              <span className="font-medium text-foreground">where, order</span>
              <span>where keeps a row to some leaves (seam: U), and may name a grouping made above it (Area: North); order is a number or a parameter’s column, else block order.</span>
            </div>
          </>
        }
      />
    </>
  );
}

const GRAINS = ['shift', 'day', 'week', 'month', 'quarter', 'year'];

/** A reporting periods row in words, for the side card: `12-hour shifts to 6 months after the start`. */
function periodWords(period: string, length: string, to: string): string {
  const p = period.trim().toLowerCase();
  const n = length.trim();
  const what = p === 'shift' ? `${n || '12'}-hour shifts` : p === 'day' || p === 'week' ? `${n && n !== '1' ? `${n}-${p} ` : ''}${p}s` : p ? `${p}s` : 'no grain yet';
  const till = to.trim() ? (/^\d{4}-/.test(to.trim()) ? `to ${to.trim()}` : `to ${to.trim()} after the start`) : 'to the end';
  return `${what[0]?.toUpperCase() ?? ''}${what.slice(1)} ${till}`;
}

/**
 * The reporting periods (0130, S3 and S4; 0132, P3 a sheet of the Reporting page): the periods the output is cut into
 * when shown beside months, quarters and years, a row a grain and how far it runs; the last runs to the end. Beside them
 * the picked row in words and what its last run was cut into, or the row that can't be read, the default used meanwhile.
 * Its ribbon: New period, Remove, The usual horizon.
 */
function PeriodsPage({ view, edit, ribbonSlot }: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const { runRecord } = useWorkspace();
  const t = view.tables.find((x) => x.part === 'periods');
  const [picked, setPick] = usePicked(t?.rows.length ?? 0);
  const results = useResultsView(view.id);
  const reporting = results.view?.periods.find((p) => p.what === 'reporting');
  const line =
    "The periods the output schedule is cut into when shown, beside months, quarters and years: a row a grain (shift, day, week, month, quarter, year), its length (a shift's hours, 6, 8, 12 or 24, changing at 6 am; days or weeks a period) and how far it runs (a date, or a time after the start: 6 months, 2 years). The last runs to the end. A task across an edge is shared by its unit's operating hours either side.";
  const make = async () => {
    const outcome = await runRecord('schedule.make_part', { schedule: view.id, part: 'periods' });
    edit.say(outcome.error ? refused(outcome.error) : ok(`${outcome.record?.messages?.[0] ?? 'Made'}; one undo puts it back`));
  };
  const add = async () => {
    if (!t) return;
    if (await edit.write(t, (rows) => [...rows, rowOf(t, { period: 'month' })])) setPick(t.rows.length);
  };
  const remove = () => t && picked !== null && void edit.write(t, (rows) => rows.filter((_, k) => k !== picked));
  const usualRows = t ? USUAL_PERIODS.map((u) => rowOf(t, u)) : [];
  const isUsual = !!t && t.rows.length === usualRows.length && t.rows.every((r, i) => t.columns.every((c, j) => c.calculated || (r[j] ?? '').trim().toLowerCase() === (usualRows[i][j] ?? '').toLowerCase()));
  const usual = () => {
    if (!t) return void make();
    if (isUsual) return edit.say(ok('Its rows are the usual horizon already: 12-hour shifts to six months, days to two years, months to five years, years after'));
    void edit.write(t, () => usualRows);
  };
  const ribbon =
    ribbonSlot &&
    createPortal(
      <RibbonGroup name="Periods" slot="periods-group">
        <RibbonRow>
          <RibbonButton icon={<Plus />} disabled={!t?.own_rows} onClick={() => void add()} title="A row last in the table, months until said" slot="periods-new">
            New period
          </RibbonButton>
          <RibbonButton icon={<Trash2 />} disabled={picked === null || !t?.own_rows} onClick={remove} title="Takes the picked row out; the row before it then runs on" slot="periods-remove">
            Remove
          </RibbonButton>
          <RibbonButton icon={<RotateCw />} disabled={!!t && !t.own_rows} onClick={usual} title="The usual horizon in place of the rows: 12-hour shifts to six months, days to two years, months to five years, years after (one undo)" slot="periods-usual">
            The usual horizon
          </RibbonButton>
        </RibbonRow>
      </RibbonGroup>,
      ribbonSlot,
    );
  if (!t)
    return (
      <>
        {ribbon}
        <CardBody title="Reporting periods" line={line}>
          <span className="text-muted-foreground">This scenario has no reporting periods table, so it reads the default: 12-hour shifts to six months, days to two years, months to five years, years after.</span>
          <PanelButton row className="mt-1 self-start" onClick={() => void make()} title="Makes a reporting periods table with the default rows, this scenario's own (one undo)" data-slot="schedule-make-periods">
            <Plus className="size-3" /> Make a reporting periods table
          </PanelButton>
        </CardBody>
      </>
    );
  const row = picked === null ? null : t.rows[picked];
  return (
    <>
      {ribbon}
      <PageSplit
        title="Reporting periods"
        line={line}
        main={<SetupGrid t={t} rows={allRows(t)} edit={edit} picked={picked} onPick={setPick} choices={{ period: ['', ...GRAINS] }} suggest={{ length: ['12', '8', '6', '24', '2'], to: ['6 months', '1 year', '2 years', '5 years'] }} fresh={() => ({ period: 'month' })} addLabel="+ Row" />}
        side={
          <>
            {row ? (
              <SideCard title={`Row ${(picked ?? 0) + 1}`} slot="period-picked">
                <p data-slot="period-words">{periodWords(cellIn(t, row, 'period'), cellIn(t, row, 'length'), cellIn(t, row, 'to'))}.</p>
              </SideCard>
            ) : (
              <Empty words="Pick a row to read it in words." />
            )}
            <SideCard title="Its last run" slot="periods-run">
              {results.view?.reporting_said ? (
                <div className="text-warning" data-slot="schedule-periods-said">
                  {results.view.reporting_said}: the default is used meanwhile.
                </div>
              ) : reporting ? (
                <div data-slot="schedule-periods-count" data-periods={reporting.labels.length}>
                  Cut into {reporting.labels.length.toLocaleString('en-AU')} reporting periods, {monthWords(reporting.labels[0])} to {monthWords(reporting.labels[reporting.labels.length - 1])}.
                </div>
              ) : (
                <span className="text-muted-foreground">Not run yet: Run cuts its output into these.</span>
              )}
            </SideCard>
            <CheckSays view={view} part="periods" />
          </>
        }
      />
    </>
  );
}

/** The folder a field is in (`Scheduled\Coal\ash` → `scheduled\coal`), lower case; none for a field in no folder. */
const folderOf = (field: string) => (field.includes('\\') ? field.slice(0, field.lastIndexOf('\\')).toLowerCase() : '');

/**
 * The reporting fields (0130, S4; 0132, P3 a sheet of the Reporting page): fields of the table it digs from, each carried
 * by a process's tasks in proportion to what each dug of its leaf, beyond each process's quantity and the strip ratio.
 * Ticked from the table's fields of numbers (the process guessed from the folder the field shares with a process's own),
 * or written in the grid; beside them the picked field, its process, how it adds up and its whole-schedule value. Worked
 * out when the output is shown, so no run is needed. Its ribbon: Pick fields…, Remove.
 */
function FieldsPage({ view, edit, ribbonSlot }: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const { runRecord } = useWorkspace();
  const t = view.tables.find((x) => x.part === 'fields');
  const [picked, setPick] = usePicked(t?.rows.length ?? 0);
  const [picksOn, setPicksOn] = useState(true);
  const results = useResultsView(view.id);
  const line =
    "Each process's quantity and the strip ratio are always reported. Add any other field of the table it digs from (ash, CV, ROM t, product t): each task of the process named carries it in proportion to what the task dug of its block, and a period's value is made by the field's own rule: tonnes added, a quality weighted by its tonnes, a ratio worked out again from its sums, never an average. Worked out as the output is shown, from the table as it is: no run needed.";
  const remove = () => t && picked !== null && void edit.write(t, (rows) => rows.filter((_, k) => k !== picked));
  const ribbon =
    ribbonSlot &&
    createPortal(
      <RibbonGroup name="Fields" slot="fields-group">
        <RibbonRow>
          <RibbonButton icon={<ListPlus />} pressed={!!t && picksOn} disabled={!t} onClick={() => setPicksOn(!picksOn)} title="The table's fields of numbers, each ticked to report it" slot="fields-pick">
            Pick fields…
          </RibbonButton>
          <RibbonButton icon={<Trash2 />} disabled={picked === null || !t?.own_rows} onClick={remove} title="Stops reporting the picked field" slot="fields-remove">
            Remove
          </RibbonButton>
        </RibbonRow>
      </RibbonGroup>,
      ribbonSlot,
    );
  if (!t) {
    const make = async () => {
      const outcome = await runRecord('schedule.make_part', { schedule: view.id, part: 'fields' });
      edit.say(outcome.error ? refused(outcome.error) : ok(`${outcome.record?.messages?.[0] ?? 'Made'}; one undo puts it back`));
    };
    return (
      <>
        {ribbon}
        <CardBody title="Reporting fields" line={line}>
          <span className="text-muted-foreground">This scenario has no reporting fields table, so it reports each process's quantity and the strip ratio.</span>
          <PanelButton row className="mt-1 self-start" onClick={() => void make()} title="Makes an empty reporting fields table, this scenario's own (one undo)" data-slot="schedule-make-fields">
            <Plus className="size-3" /> Make a reporting fields table
          </PanelButton>
        </CardBody>
      </>
    );
  }
  const procs = view.tables.find((x) => x.part === 'processes');
  const processes = procs ? procs.rows.map((r) => ({ name: cellIn(procs, r, 'process').trim(), field: cellIn(procs, r, 'field').trim() })).filter((p) => p.name) : [];
  const digs = new Set(processes.map((p) => p.field.toLowerCase()));
  const numbers = (view.table?.numbers ?? []).filter((f) => !digs.has(f.name.toLowerCase()));
  const fi = colIndex(t, 'field');
  const pi = colIndex(t, 'process');
  const rowOfField = (name: string) => t.rows.findIndex((r) => same(r[fi], name));
  const guess = (field: string) => processes.find((p) => folderOf(p.field) && folderOf(p.field) === folderOf(field))?.name ?? processes[processes.length - 1]?.name ?? '';
  const tick = (field: string, on: boolean) =>
    void edit.write(t, (rows) => (on ? [...rows, t.columns.map((_, i) => (i === fi ? field : i === pi ? guess(field) : ''))] : rows.filter((r) => !same(r[fi], field))));
  const shown = results.view?.fields ?? [];
  const row = picked === null ? null : t.rows[picked];
  const field = row ? (row[fi] ?? '').trim() : '';
  const got = shown.find((x) => same(x.field, field));
  return (
    <>
      {ribbon}
      <PageSplit
        title="Reporting fields"
        line={line}
        main={
          <>
            {picksOn && (
              <div className="mb-2 grid grid-cols-[repeat(auto-fill,minmax(20rem,1fr))] gap-x-3 gap-y-0.5" data-slot="schedule-field-picks">
                {numbers.length === 0 && <span className="text-muted-foreground">{view.table ? `${view.table.name} has no other fields of numbers.` : 'Pick the table it digs from in its Settings first.'}</span>}
                {numbers.map((f) => {
                  const at = rowOfField(f.name);
                  const by = at >= 0 ? t.rows[at][pi] : '';
                  const total = shown.find((x) => same(x.field, f.name));
                  return (
                    <Check key={f.name} className="min-w-0 whitespace-nowrap" title={f.name} checked={at >= 0} onChange={(on) => tick(f.name, on)} label={at >= 0 ? `${f.name}, carried by ${by}: untick to stop reporting it` : `Report ${f.name}, carried by ${guess(f.name)}`} slot="schedule-field-pick">
                      <span className="min-w-0 truncate">{f.name}</span>
                      {f.unit && <span className="text-muted-foreground">{unitName(f.unit)}</span>}
                      {at >= 0 && <span className="text-muted-foreground">· {by}</span>}
                      {total?.total != null && <span className="text-muted-foreground tabular-nums">· {fmt(total.total, Math.abs(total.total) < 100 ? 2 : 0)}</span>}
                    </Check>
                  );
                })}
              </div>
            )}
            <SetupGrid t={t} rows={allRows(t)} edit={edit} picked={picked} onPick={setPick} suggest={{ field: (view.table?.numbers ?? []).map((f) => f.name), process: processes.map((p) => p.name) }} fresh={() => ({ process: processes[processes.length - 1]?.name ?? '' })} addLabel="+ Field" empty="None added: tick a field above, or + Field." />
          </>
        }
        side={
          <>
            {row ? (
              <SideCard title={field || `Row ${(picked ?? 0) + 1}`} slot="field-picked">
                <p data-slot="field-carried">Carried by {(row[pi] ?? '').trim() || <span className="text-destructive">no process yet</span>}.</p>
                {got ? (
                  <p data-slot="field-rule" data-total={got.total ?? ''}>
                    {got.rule[0]?.toUpperCase()}
                    {got.rule.slice(1)}
                    {got.total != null ? `; the whole schedule ${fmt(got.total, Math.abs(got.total) < 100 ? 2 : 0)}${got.unit ? ` ${unitName(got.unit)}` : ''}` : ''}.
                  </p>
                ) : (
                  <p className="text-muted-foreground">{results.view ? 'Not read: see what to fix below.' : 'Its value shows once the scenario is run.'}</p>
                )}
              </SideCard>
            ) : (
              <Empty words="Pick a field to see how it adds up." />
            )}
            {(results.view?.fields_said ?? []).map((w) => (
              <div key={w} className="text-warning" data-slot="schedule-fields-said">
                {w}
              </div>
            ))}
            <CheckSays view={view} part="fields" />
          </>
        }
      />
    </>
  );
}

/**
 * A shared input on a page of its own (0132, decision 7; P3): the deposit it digs from, a calendars or downtime table, a
 * parameter table, or the starting surface, picked in the tree. No scenario tab is lit; the crumb says Inputs. Its rows
 * are edited for every scenario that reads it, and beside them the scenarios that do. Its ribbon: the Input group, its
 * own buttons and Open on Tables.
 */
function InputPage({ view, edit, role, id, ribbonSlot, blend }: { view: ScheduleSetupView; edit: Edit; role: InputRole; id: string; ribbonSlot: HTMLElement | null; blend: BlendHeld }) {
  const { summary, openTool } = useWorkspace();
  const tree = useSyncExternalStore(onTree, treeNow);
  const [inner, setInner] = useState<HTMLElement | null>(null);
  const objects = summary?.objects ?? [];
  const object = objects.find((o) => o.id === id) ?? null;
  const input = tree?.inputs.find((i) => i.id === id) ?? null;
  const name = input?.name ?? object?.name ?? 'an input';
  const readers = input?.readers ?? [];
  const scenarioId = (n: string) => tree?.scenarios.find((x) => x.name === n)?.id ?? null;
  const t = role === 'calendars' || role === 'downtime' ? (view.tables.find((x) => x.part === role && x.id === id) ?? view.tables.find((x) => x.part === role) ?? null) : null;
  const [picked, setPick] = usePicked(t?.rows.length ?? 0, null);
  const open = () => {
    if (role === 'parameters') {
      openItem('dataflows', id);
      return openTool('dataflows');
    }
    openItem('case', id);
    openTool('case');
  };
  // Washability puts its own group there.
  const ribbon =
    ribbonSlot &&
    role !== 'washability' &&
    createPortal(
      <RibbonGroup name="Input" slot="input-group">
        <RibbonRow>
          {role === 'calendars' && <span ref={setInner} className="contents" data-slot="schedule-calendars-buttons" />}
          {role === 'downtime' && t && (
            <>
              <RibbonButton icon={<Plus />} disabled={!t.own_rows} onClick={() => void edit.write(t, (rows) => [...rows, t.columns.map(() => '')]).then((done) => done && setPick(t.rows.length))} title="A downtime row last in the table, to fill in" slot="downtime-new">
                New downtime
              </RibbonButton>
              <RibbonButton icon={<Trash2 />} disabled={picked === null || !t.own_rows} onClick={() => picked !== null && void edit.write(t, (rows) => rows.filter((_, k) => k !== picked))} title="Takes the picked row out" slot="downtime-remove">
                Remove
              </RibbonButton>
            </>
          )}
          {role === 'surface' ? (
            <RibbonButton icon={<SquareArrowOutUpRight />} onClick={() => focusPart(view.id, 'settings')} title="The scenario's Settings, where its starting surface is picked" slot="input-open">
              Pick in Settings
            </RibbonButton>
          ) : (
            <RibbonButton icon={<SquareArrowOutUpRight />} disabled={!object} onClick={open} title={role === 'parameters' ? 'The parameter table, open to edit its rows' : 'The table on the Tables side: its grid, its columns, a CSV in or out, a formula'} slot="input-open">
              {role === 'parameters' ? 'Open to edit' : 'Open on Tables'}
            </RibbonButton>
          )}
        </RibbonRow>
      </RibbonGroup>,
      ribbonSlot,
    );
  const LINES: Record<InputRole, string> = {
    deposit: 'The table a scenario digs: a leaf a task, its levels the places, its fields what each process takes down, its solids what plays on the pit.',
    calendars: 'The hours each unit works: a row a calendar a date, each holding to the next date of its calendar.',
    downtime: 'Days lost: a row to a calendar, a class or a unit, from and to a day.',
    parameters: 'Numbers a setup cell may read by name (Area settings › lag_days), the first row whose filters fit a leaf giving it.',
    surface: 'The ground the pit starts from: the topography or the last survey.',
    dumps: 'Where waste can go: a row a dump block, its levels the places, with the room in each.',
    washability: "How each seam's coal floats and sinks: a curve a seam, its mass and qualities by density. Every scenario that reads it changes with it.",
  };
  const deposit = role === 'deposit' && view.table && view.table.id === id ? view.table : null;
  const param = role === 'parameters' ? (view.params.find((p) => same(p.name, name)) ?? null) : null;
  const naming = param ? cellsNaming(view.tables.map((x) => ({ part: x.part, columns: x.columns.map((c) => c.name), rows: x.rows })), param.name) : [];
  const main =
    role === 'washability' ? (
      <WashabilityPage view={view} t={view.tables.find((x) => x.part === 'washability' && x.id === id) ?? null} edit={edit} held={blend} ribbonSlot={ribbonSlot} onOpen={open} />
    ) : role === 'calendars' ? (
      <CalendarsCard view={view} edit={edit} ribbonSlot={inner} />
    ) : role === 'downtime' ? (
      <DowntimeCard view={view} edit={edit} picked={picked} onPick={setPick} />
    ) : role === 'deposit' ? (
      deposit ? (
        <div className="flex flex-col gap-2" data-slot="input-deposit" data-rows={deposit.rows}>
          <p>
            {deposit.levels.join(' › ') || 'No levels'} · {numbered(deposit.rows, 'row')} · {numbered(deposit.numbers.length, 'field')} of numbers · {deposit.words.length} of words
          </p>
          <table className="w-full max-w-xl text-xs">
            <thead>
              <tr className="border-b border-border text-left text-muted-foreground">
                <th className="py-1 pr-3 font-medium">Field of numbers</th>
                <th className="py-1 pr-3 font-medium">Unit</th>
                <th className="py-1 font-medium">Calculated</th>
              </tr>
            </thead>
            <tbody>
              {deposit.numbers.map((f) => (
                <tr key={f.name} className="border-b border-border" data-slot="input-field">
                  <td className="py-1 pr-3">{f.name}</td>
                  <td className="py-1 pr-3">{unitName(f.unit)}</td>
                  <td className="py-1">{f.calculated ? 'yes' : ''}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {deposit.words.length > 0 && <p className="text-muted-foreground">Fields of words: {deposit.words.join(' · ')}</p>}
          {deposit.not_ready.map((w) => (
            <p key={w} className="text-warning">
              {w}
            </p>
          ))}
        </div>
      ) : (
        <Empty words={`${name} isn't read by ${view.name}: Open on Tables shows its grid.`} />
      )
    ) : role === 'parameters' ? (
      param ? (
        <div className="flex flex-col gap-2" data-slot="input-parameters" data-columns={param.columns.length}>
          <p>Filtered on {param.filters.join(', ') || 'nothing: its first row gives every leaf its values'}.</p>
          <table className="w-full max-w-xl text-xs">
            <thead>
              <tr className="border-b border-border text-left text-muted-foreground">
                <th className="py-1 pr-3 font-medium">Column</th>
                <th className="py-1 pr-3 font-medium">Unit</th>
                <th className="py-1 font-medium">Read as</th>
              </tr>
            </thead>
            <tbody>
              {param.columns.map((c) => (
                <tr key={c.name} className="border-b border-border" data-slot="input-param-column">
                  <td className="py-1 pr-3">{c.name}</td>
                  <td className="py-1 pr-3">{unitName(c.unit)}</td>
                  <td className="py-1 text-muted-foreground">{c.numbers ? `${param.name} › ${c.name}` : 'words'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <Empty words={`${name}: its columns show once it holds a row.`} />
      )
    ) : (
      <div className="flex flex-col gap-1" data-slot={`input-${role}`}>
        <p>
          {role === 'dumps' ? `${name}: Open on Tables shows its dump blocks and the room in each. A run writes how each filled.` : object ? `${object.name}, on ${summary?.layers.find((l) => l.id === object.layer)?.name ?? 'its layer'}.` : `${name}, deleted since.`}
        </p>
      </div>
    );
  return (
    <>
      {ribbon}
      <PageSplit
        title={name}
        line={LINES[role]}
        main={main}
        side={
          <>
            <SideCard title="Read by" slot="input-readers">
              <p data-slot="input-read-by" data-readers={readers.length}>
                {readers.length === 0
                  ? role === 'parameters'
                    ? 'No scenario names it yet.'
                    : 'No scenario reads it yet: pick it in a scenario’s Settings.'
                  : readers.map((r, k) => {
                      const sid = scenarioId(r);
                      return (
                        <span key={r}>
                          {k > 0 && ', '}
                          <TextButton onClick={() => sid && focusPart(sid, 'settings')} title={`${r}'s Settings`}>
                            {r}
                          </TextButton>
                        </span>
                      );
                    })}
              </p>
              {readers.length > 1 && <p className="text-muted-foreground">A change here marks each of them out of date.</p>}
            </SideCard>
            {param && (
              <SideCard title={`Named in ${view.name}`} slot="input-named-by">
                {naming.length === 0 ? <span className="text-muted-foreground">No setup cell of {view.name} names it.</span> : naming.map((c) => <div key={`${c.part}:${c.row}:${c.column}`}>{`${c.part} row ${c.row}, ${c.column}: ${c.reads}`}</div>)}
              </SideCard>
            )}
            {role === 'downtime' && t && picked !== null && (
              <SideCard title={`Row ${picked + 1}`} slot="downtime-picked">
                <p>
                  {cellIn(t, t.rows[picked], 'who') || 'No one yet'}: {cellIn(t, t.rows[picked], 'from') || '?'} to {cellIn(t, t.rows[picked], 'to') || '?'}
                  {cellIn(t, t.rows[picked], 'hours') ? `, ${cellIn(t, t.rows[picked], 'hours')} h a day` : ', the whole day'}.
                </p>
              </SideCard>
            )}
            <CheckSays view={view} part={role === 'deposit' ? 'table' : role} />
          </>
        }
      />
    </>
  );
}

function CalendarsCard({ view, edit, ribbonSlot }: { view: ScheduleSetupView; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const t = view.tables.find((x) => x.part === 'calendars');
  const [only, setOnly] = useState('All');
  const [box, setBox] = useState<'csv' | 'fill' | null>(null);
  if (!t) return <Empty words="No calendars table: make or pick one in its Settings." />;
  const names = calendarNames(view);
  const shown = only === 'All' ? names : [only];
  const rows = allRows(t)
    .filter((i) => only === 'All' || same(t.rows[i][colIndex(t, 'calendar')], only))
    .sort((a, b) => (t.rows[a][colIndex(t, 'calendar')] + t.rows[a][colIndex(t, 'from')]).localeCompare(t.rows[b][colIndex(t, 'calendar')] + t.rows[b][colIndex(t, 'from')]));
  const users = (c: string) => unitsOf(view).filter((u) => same(u.calendar, c)).map((u) => u.name);
  return (
    <div className="flex flex-col gap-1" data-slot="calendars-body">
      <p className="text-muted-foreground">{`${numbered(t.rows.length, 'row')}, ${numbered(names.length, 'calendar')}. A row a calendar a date, as many dates as wanted: each holds from its date to the next of its calendar. A unit names its calendar.`}</p>
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonButton icon={<FileUp />} pressed={box === 'csv'} onClick={() => setBox(box === 'csv' ? null : 'csv')} title="Rows read from a CSV, matched on calendar and from, what it would change said before anything's written" slot="calendars-csv">
              Read a CSV…
            </RibbonButton>
            <RibbonButton icon={<CalendarPlus />} pressed={box === 'fill'} onClick={() => setBox(box === 'fill' ? null : 'fill')} title="A row on the first of each month for a calendar, each a copy of its last row, to edit" slot="calendars-fill">
              Fill dates…
            </RibbonButton>
          </>,
          ribbonSlot,
        )}
      <div className="flex flex-wrap items-center gap-2">
        <span className="ml-auto">
          <Choice value={only} options={['All', ...names]} onChange={setOnly} label="Show one calendar, or all" />
        </span>
      </div>
      {box === 'csv' && <ReadCalendars t={t} edit={edit} onDone={() => setBox(null)} />}
      {box === 'fill' && <FillDates t={t} names={names} first={only === 'All' ? (names[0] ?? '') : only} edit={edit} onDone={() => setBox(null)} />}
      <MonthStrips t={t} names={shown} />
      <SetupGrid t={t} rows={rows} edit={edit} fresh={() => lastRowOf(t, only === 'All' ? (names[0] ?? '') : only, {})} addLabel="+ From a date" extra={operatingDay} />
      <div className="mt-2 text-muted-foreground" data-slot="calendars-used-by">Used by: {names.map((c) => `${c} → ${users(c).join(', ') || 'no unit'}`).join(' · ')}</div>
    </div>
  );
}

/** A calendars CSV read in: matched on calendar and from, what it would change said before anything's written. */
function ReadCalendars({ t, edit, onDone }: { t: SetupTableView; edit: Edit; onDone: () => void }) {
  const { runRecord } = useWorkspace();
  const file = useRef<HTMLInputElement>(null);
  const [csv, setCsv] = useState<{ name: string; text: string } | null>(null);
  const [mode, setMode] = useState<'update' | 'named' | 'all'>('update');
  const [report, setReport] = useState<RecordsReport | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const params: UpdateRecordsParams | null = csv ? { target: { of: 'table', table: t.id }, csv: csv.text, key: ['calendar', 'from'], mode: 'update', add: true, remove: mode === 'all' ? 'all' : mode === 'named' ? { within: 'calendar' } : null } : null;
  const ask = csv ? `${csv.name}:${csv.text.length}:${mode}:${t.id}` : '';
  useEffect(() => {
    if (!params) return setReport(null);
    let live = true;
    recordsPreview(params)
      .then((r) => live && (setReport(r), setProblem(null)))
      .catch((e) => live && (setReport(null), setProblem(String(e))));
    return () => {
      live = false;
    };
    // `ask` stands for the file, the mode and the table.
  }, [ask]);
  const read = async () => {
    if (!params) return;
    const outcome = await runRecord('table.update_records', params as unknown as Record<string, unknown>);
    if (outcome.error) return edit.say(refused(outcome.error));
    edit.say(ok(`${outcome.record?.messages?.[0] ?? 'Read in'}; one undo puts it back`));
    onDone();
  };
  const blocked = !report || report.refused.length > 0 || report.changed + report.added + report.removed === 0;
  const MODES = { update: 'Update and add', named: 'Replace the calendars it names', all: 'Replace the whole table' } as const;
  return (
    <div className="mt-2 flex flex-col gap-1.5 rounded-md border border-primary/40 bg-selection/40 p-2" data-slot="calendars-read">
      <div className="flex flex-wrap items-center gap-2">
        <input ref={file} type="file" accept=".csv,text/csv" className="hidden" aria-label="The calendars CSV" onChange={(e) => void e.target.files?.[0]?.text().then((text) => setCsv({ name: e.target.files?.[0]?.name ?? 'file', text }))} />
        <PanelButton row onClick={() => file.current?.click()} title="A header of calendar, from, and any of hours, availability, utilisation, count, note; a row a calendar a date">
          <FileUp className="size-3" /> {csv ? csv.name : 'Choose a CSV…'}
        </PanelButton>
        <Choice value={mode} options={['update', 'named', 'all'] as const} labels={MODES} onChange={setMode} label="Update and add: rows matched on calendar and from take the file's values (a blank cell leaves one) and new dates are added. Replace the calendars it names: those take exactly the file's rows. Replace the whole table: it takes exactly the file's rows." />
        <TextButton className="ml-auto" onClick={onDone}>
          <X className="size-3" />
        </TextButton>
      </div>
      {problem && <SaidLine said={refused(problem)} />}
      {report && (
        <div className="flex flex-wrap items-center gap-2" data-slot="calendars-read-report" data-changed={report.changed} data-added={report.added} data-removed={report.removed}>
          {report.refused.length > 0 ? (
            <SaidLine said={refused(report.refused.join(' '))} />
          ) : (
            <span>
              {report.rows} rows read: <b>{report.changed} values changed, {report.added} dates added{report.removed ? `, ${report.removed} removed` : ''}</b>
            </span>
          )}
          <PanelButton row variant="default" className="ml-auto" disabled={blocked} onClick={() => void read()} data-slot="calendars-read-go">
            Read it in
          </PanelButton>
        </div>
      )}
    </div>
  );
}

/** A row on the first of each month for a calendar, each a copy of its last row, to edit. */
function FillDates({ t, names, first, edit, onDone }: { t: SetupTableView; names: string[]; first: string; edit: Edit; onDone: () => void }) {
  const [calendar, setCalendar] = useState(first);
  const [from, setFrom] = useState('');
  const [to, setTo] = useState('');
  const go = async () => {
    const [a, b] = [monthOf(from), monthOf(to)];
    if (!a || !b || b < a) return edit.say(refused('From and to are months, yyyy-mm, to no earlier than from'));
    const have = new Set(rowsWhere(t, 'calendar', calendar).map((i) => t.rows[i][colIndex(t, 'from')]));
    const added: string[][] = [];
    for (let m = a; m <= b; m++) {
      const day = `${Math.floor(m / 12)}-${String((m % 12) + 1).padStart(2, '0')}-01`;
      if (!have.has(day)) added.push(rowOf(t, { ...lastRowOf(t, calendar, {}), from: day }));
    }
    if (!added.length) return edit.say(refused(`${calendar} has a row on each of those months already`));
    if (await edit.write(t, (rows) => [...rows, ...added])) onDone();
  };
  return (
    <div className="mt-2 flex flex-wrap items-center gap-2 rounded-md border border-primary/40 bg-selection/40 p-2" data-slot="calendars-fill-box">
      A row on the first of each month for
      <Select className="h-6 w-32" aria-label="The calendar" value={calendar} onChange={(e) => setCalendar(e.target.value)}>
        {names.map((n) => (
          <option key={n} value={n}>
            {n}
          </option>
        ))}
      </Select>
      from
      <TextInput size="sm" className="w-20" label="The first month, yyyy-mm" placeholder="yyyy-mm" value={from} onChange={setFrom} />
      to
      <TextInput size="sm" className="w-20" label="The last month, yyyy-mm" placeholder="yyyy-mm" value={to} onChange={setTo} />
      , each a copy of its last row
      <PanelButton row variant="default" onClick={() => void go()}>
        Add the rows
      </PanelButton>
      <TextButton className="ml-auto" onClick={onDone}>
        <X className="size-3" />
      </TextButton>
    </div>
  );
}

/** Each calendar's operating hours a day along three years from its first date, a bar a month, the count included. */
function MonthStrips({ t, names }: { t: SetupTableView; names: string[] }) {
  const firstYear = Math.min(...t.rows.map((r) => Number(r[colIndex(t, 'from')]?.slice(0, 4))).filter((y) => y > 1900));
  if (!Number.isFinite(firstYear) || names.length === 0) return null;
  const top = Math.max(1, ...t.rows.map((r) => operatingDay.value(r, t) * countOf(r, t)));
  return (
    <div className="mt-2 grid grid-cols-[5rem_1fr] items-end gap-x-2 gap-y-1" data-slot="calendar-strips">
      <span />
      <span className="grid grid-cols-3 text-xs text-muted-foreground">
        {[0, 1, 2].map((k) => (
          <span key={k}>{firstYear + k}</span>
        ))}
      </span>
      {names.map((n) => {
        const own = rowsWhere(t, 'calendar', n)
          .map((i) => t.rows[i])
          .sort((a, b) => a[colIndex(t, 'from')].localeCompare(b[colIndex(t, 'from')]));
        return [
          <span key={`${n}-name`} className="truncate text-muted-foreground">
            {n}
          </span>,
          <span key={`${n}-strip`} className="grid h-6 grid-cols-[repeat(36,1fr)] items-end gap-px rounded-sm bg-muted/40 p-px">
            {Array.from({ length: 36 }, (_, m) => {
              const day = `${firstYear + Math.floor(m / 12)}-${String((m % 12) + 1).padStart(2, '0')}-15`;
              const r = [...own].reverse().find((x) => x[colIndex(t, 'from')] && x[colIndex(t, 'from')] <= day);
              const h = r ? operatingDay.value(r, t) * countOf(r, t) : 0;
              return <i key={m} className="block rounded-[1px] bg-foreground/60" style={{ height: `${Math.min(100, (h / top) * 100)}%` }} title={`${monthWords(day.slice(0, 7))}: ${h.toFixed(1)} operating h a day`} />;
            })}
          </span>,
        ];
      })}
    </div>
  );
}

/**
 * A scenario's Settings (decision 0130, S2), the first of its parts in the tree: the inputs it reads, each one any
 * scenario may share and saying which others do (the table it digs from, its starting surface, its calendars and
 * downtime; the dumps its waste goes to), then the parts it owns, copied with it and deleted with it, each picked,
 * made or opened. The parameter tables its setup names are listed under Inputs in the tree.
 */
function SettingsCard({ view, say }: { view: ScheduleSetupView; say: (said: Said) => void }) {
  const { summary, runRecord } = useWorkspace();
  const tree = useSyncExternalStore(onTree, treeNow);
  const objects = summary?.objects ?? [];
  const inputTables = objects.filter((o) => o.kind === 'table' && !o.objects_own && o.attributes.schedule === undefined && !scheduleOwnerOf(o, objects));
  const surfaces = startingSurfaces(objects);
  const part = (p: string) => view.parts.find((x) => x.part === p) ?? null;
  const set = async (p: string, id: string) => {
    const outcome = await runRecord('schedule.set', { schedule: view.id, parts: { [p]: id || null } });
    say(outcome.error ? refused(outcome.error) : ok(`${outcome.record?.messages?.[0] ?? 'Picked'}; one undo puts it back`));
  };
  const make = async (p: string) => {
    const outcome = await runRecord('schedule.make_part', { schedule: view.id, part: p });
    say(outcome.error ? refused(outcome.error) : ok(`${outcome.record?.messages?.[0] ?? 'Made'}: Open it to fill its rows; one undo takes it away`));
  };
  // The other scenarios reading an input, from the tree.
  const alsoRead = (id: string | null) => (id ? (tree?.inputs.find((i) => i.id === id)?.readers ?? []).filter((r) => r !== view.name) : []);
  const ROLE: Record<string, InputRole> = { table: 'deposit', dumps: 'dumps', surface: 'surface', calendars: 'calendars', downtime: 'downtime', washability: 'washability' };
  const input = (p: string, label: string, list: readonly { id: string; name: string }[], line: string, none: string) => {
    const at = part(p);
    const others = alsoRead(at?.id ?? null);
    const editable = ROLE[p] !== undefined && at?.id && !at.gone;
    return (
      <tr className="border-b border-border" data-slot="schedule-tables-row" data-part={p} data-picked={at?.name ?? ''} data-role={ROLE[p]} data-shared={others.length}>
        <td className="py-1.5 pr-3 font-semibold whitespace-nowrap">{label}</td>
        <td className="py-1.5 pr-3">
          <Select className="h-6 w-56" aria-label={label} value={at?.id ?? ''} onChange={(e) => void set(p, e.target.value)}>
            <option value="">{none}</option>
            {[...list, ...(at?.id && !list.some((o) => o.id === at.id) && !at.gone ? [{ id: at.id, name: at.name ?? at.id }] : [])].map((o) => (
              <option key={o.id} value={o.id}>
                {o.name}
              </option>
            ))}
          </Select>
          {at?.gone && <span className="ml-2 text-destructive">{at.name ? `${at.name}, deleted since` : 'deleted since'}</span>}
        </td>
        <td className="py-1.5 pr-3 whitespace-nowrap" data-slot="schedule-shared-with">
          {at?.id && !at.gone ? (others.length ? <span title={`A change to it marks ${others.join(', ')} out of date too`}>shared with {others.join(', ')}</span> : <span className="text-muted-foreground">read by it alone</span>) : null}
          {editable && (
            <TextButton className="ml-2" onClick={() => focusInput(ROLE[p], at.id as string, view.id)} title={`Its own page${p === 'calendars' || p === 'downtime' ? ', its rows edited there' : ''}: ${others.length ? `${others.join(', ')} read${others.length === 1 ? 's' : ''} it too` : 'only this scenario reads it'}`} data-slot="schedule-input-edit">
              {p === 'calendars' || p === 'downtime' ? 'Edit' : 'Open'}
            </TextButton>
          )}
        </td>
        <td className="py-1.5 text-muted-foreground">{line}</td>
      </tr>
    );
  };
  // A part it owns may be one of its own or a table no scenario owns (taken as its own, or copied; 0130, decision 2).
  const offered = inputTables.concat(objects.filter((o) => o.kind === 'table' && scheduleOwnerOf(o, objects) === view.id));
  const WHAT: Record<string, string> = {
    processes: 'process, order, digs, field, by (leaf or blast unit), on',
    equipment: 'unit, class, calendar, arrives, leaves, count (optional: without it the rates name the units)',
    rates: 'unit (or class), process, where, rate',
    paths: 'unit (or class), line, process, place, advance (optional: without rows, each unit digs wherever its rates allow)',
    dependencies: 'rule, on, processes, where, group, horizon, order, within, at, lag, until, from, to, set, note (optional: without it, the three rules)',
    sets: 'set, pits: a set of dependencies and the pits that use it; a rule names its set, and one in no set is for every pit (optional)',
    names: 'name, where: a name the dependencies use and a place it stands for (pit: South; seam: VU1-VU2), a row a place, top down in the deposit\'s order (optional)',
    groups: 'grouping, group, how, value, where, order (optional: without it, a block is its own group)',
    sorts: 'sort, by: a name a path line\'s order may use, and what it goes by, like waste / coal_t down, strip (optional)',
    periods: 'period (shift, day, week, month, quarter, year), length, to: the reporting periods its output is cut into when shown; none reads shifts to six months, days to two years, months to five, years after',
    fields: "field, process, as: fields of the table it digs from each task of the process carries, beyond each process's quantity and the strip ratio (optional)",
    products: 'product, rank, quality, at least, at most, efficiency, highest cut, least tonnes, most tonnes: what its coal is blended into, a row a spec; tonnes are a month (optional)',
    prices: 'product, from, price, quality, base, off per 1: what a tonne of each product sells for after rail, port and royalties, a row a product and a start date (optional)',
    feed: 'process, tonnes, stone, source, feed group, bypass: which coal goes to the plant (optional)',
    plant: 'density, shortest campaign, most changes, products a wash, feed rate, calendar, rom moisture, product moisture, reject moisture, wash cost: what the plant can run, for the campaign plan (optional)',
    stockpiles: 'pile, kind (ROM or product), start, room, trains: what waits for the plant and for a train, with a feed rate on the plant (optional: without it, nothing on them and no limit)',
    trucks: 'fleet, from, trucks, calendar, waste, coal, fixed minutes, site factor: how many trucks there are from each date, what one carries, and what its worked-out cycle times add for loading and tipping and are divided by to match the site (optional)',
    cycles: 'unit, process, where, dump, from, to, minutes: a truck\'s cycle time, to a dump where one is named, the first row that fits (optional)',
    tips: 'process, where, dumps, from, to, pick, swell: which waste goes to which dumps, by the first row that fits and has room; pick is shortest, order or low to low (optional: without it, nothing is tipped; one row left empty sends any waste to any dump)',
    releases: 'dump, after, process, after dump, lag, from: what must be dug or filled before a dump opens; strip: same pairs each dump strip with its pit strip (optional)',
    roads: 'road, from, to, limit, resistance: the strings its waste is hauled on, each with the days it is open, its speed limit in km/h and its rolling resistance in % (optional: without it, every cycle time is typed)',
    costs: 'cost, per, who, process, where, rate, part: what a truck hour, a unit hour, a BCM, a tonne or a m³ tipped costs, the first row of a cost that fits; it changes nothing in the schedule (optional)',
    speeds: 'fleet, grade, loaded, empty: how fast its trucks go in km/h, a row a grade in %, down below zero; a row with no fleet is for them all (optional)',
    levers: 'lever, part, where, column, how, low, high: what is tried low and high to see what moves the plan (optional)',
    cases: 'case, change, part, where, column, how, to: each case the scenario with its changes made (optional)',
    reports: 'report, section, periods, year starts, view, look: the reports made of its run, where their pit pictures are from and the saved look they are in, a row a section in order (optional: without it, one with what it has the figures of)',
  };
  return (
    <CardBody title="Settings" line="What it reads, each an input any scenario may share, and the parts it owns: copied with it, deleted with it, never another scenario's.">
      <div className="mb-1 font-semibold text-muted-foreground">Inputs, shared</div>
      <table className="mb-3 w-full text-xs">
        <tbody>
          {input('table', 'Dig from', inputTables, 'The table it schedules: a leaf a task, its levels the places, its solids what plays on the pit.', 'none picked')}
          {input('dumps', 'Dump to', inputTables, 'The table of dumps its waste goes to: a leaf a dump block, its room column how much each takes (optional).', 'none')}
          {input('surface', 'Starting surface', surfaces, 'The ground the pit starts from: the topography or the last survey.', 'none')}
          {input('calendars', 'Calendars', inputTables, 'calendar, from, hours, availability, utilisation, count, note', 'none')}
          {input('downtime', 'Downtime', inputTables, 'who, from, to, hours, reason (optional)', 'none')}
          {input('washability', 'Washability', inputTables, 'its levels, density, mass, then the qualities: what the blend washes its coal by (optional)', 'none')}
        </tbody>
      </table>
      <div className="mb-1 font-semibold text-muted-foreground">Its own</div>
      <table className="w-full text-xs">
        <tbody>
          {view.parts
            .filter((p) => OWNED_PARTS.includes(p.part))
            .map((p) => (
              <tr key={p.part} className="border-b border-border" data-slot="schedule-part" data-part={p.part}>
                <td className="py-1 pr-2 font-semibold whitespace-nowrap">{partWords(p.part)}</td>
                <td className="py-1 pr-2">
                  <Select className="h-6 w-56" aria-label={`The ${p.part} table`} value={p.id ?? ''} onChange={(e) => void set(p.part, e.target.value)}>
                    <option value="">none</option>
                    {offered.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.name}
                      </option>
                    ))}
                  </Select>
                </td>
                <td className="py-1 pr-2 whitespace-nowrap">
                  {p.id && !p.gone && (p.part === 'trucks' || p.part === 'cycles') && (
                    <TextButton
                      onClick={() => {
                        showTrucksSheet(p.part === 'trucks' ? 'fleets' : 'cycles');
                        focusPart(view.id, 'trucks');
                      }}
                      title="Its rows, on the Trucks page"
                    >
                      Show
                    </TextButton>
                  )}
                  {p.id && !p.gone && (p.part === 'tips' || p.part === 'releases') && (
                    <TextButton
                      onClick={() => {
                        showDumpsSheet(p.part === 'tips' ? 'lines' : 'releases');
                        focusPart(view.id, 'dumps');
                      }}
                      title="Its rows, on the Dumps page"
                    >
                      Show
                    </TextButton>
                  )}
                  {p.id && !p.gone && (p.part === 'roads' || p.part === 'speeds') && (
                    <TextButton
                      onClick={() => {
                        showHaulsSheet(p.part as 'roads' | 'speeds');
                        focusPart(view.id, 'hauls');
                      }}
                      title="Its rows, on the Hauls page"
                    >
                      Show
                    </TextButton>
                  )}
                  {p.id && !p.gone && p.part === 'costs' && (
                    <TextButton
                      onClick={() => {
                        showCostsSheet('rates');
                        focusPart(view.id, 'costs');
                      }}
                      title="Its rows, on the Costs page"
                    >
                      Show
                    </TextButton>
                  )}
                  {p.id && !p.gone && (p.part === 'levers' || p.part === 'cases') && (
                    <TextButton
                      onClick={() => {
                        setCasesLook({ sheet: p.part as 'levers' | 'cases' });
                        focusPart(view.id, 'cases');
                      }}
                      title="Its rows, on the Cases page"
                    >
                      Show
                    </TextButton>
                  )}
                  {p.id && !p.gone && p.part !== 'trucks' && p.part !== 'cases' && p.part !== 'costs' && (SCENARIO_PARTS as readonly string[]).includes(p.part) && (
                    <TextButton onClick={() => focusPart(view.id, p.part as ScenarioPart)} title="Its rows, on its tab's page">
                      Show
                    </TextButton>
                  )}
                  {p.id && !p.gone && (p.part === 'products' || p.part === 'prices' || p.part === 'feed' || p.part === 'plant' || p.part === 'stockpiles') && (
                    <TextButton
                      onClick={() => {
                        showBlendSheet(p.part as 'products' | 'prices' | 'feed' | 'plant' | 'stockpiles');
                        focusPart(view.id, 'blend');
                      }}
                      title="Its rows, on the Blend page"
                    >
                      Show
                    </TextButton>
                  )}
                  {p.id && !p.gone && (
                    <TextButton className="ml-2" onClick={() => openItem('case', p.id)} title="Open it in a tab of its own on the Tables side">
                      Open
                    </TextButton>
                  )}
                  {!p.id && ['tips', 'releases', 'roads', 'speeds', 'costs'].includes(p.part) && (
                    <TextButton onClick={() => void make(p.part)} title={p.part === 'costs' ? 'A table of its own, a line for each thing this scenario has, its rates to type' : 'An empty table of its own, to fill in'} data-slot="schedule-make-part">
                      Make
                    </TextButton>
                  )}
                  {p.gone && <span className="text-destructive">{p.name ? `${p.name}, deleted since` : 'deleted since'}</span>}
                </td>
                <td className="py-1 text-muted-foreground">{WHAT[p.part]}</td>
              </tr>
            ))}
        </tbody>
      </table>
    </CardBody>
  );
}

// ---- The check -----------------------------------------------------------------------------------------------------

function CheckColumn({ view }: { view: ScheduleSetupView }) {
  const tone = (l: CheckLineView) => (l.ok ? 'border-ok bg-ok/5' : l.refuses ? 'border-destructive bg-destructive/5' : 'border-muted-foreground bg-muted/40');
  return (
    <aside className="flex w-80 shrink-0 flex-col gap-2 overflow-auto rounded-md border border-border p-3" aria-label="The check before the run" data-slot="schedule-check">
      <div className="font-semibold">Check before the run</div>
      {view.check.map((l, k) => (
        <div key={k} className={cn('rounded-r-md border-l-[3px] px-2 py-1.5', tone(l))} data-slot="schedule-check-line" data-ok={l.ok ? 'yes' : 'no'} data-refuses={l.refuses ? 'yes' : 'no'} data-part={l.part}>
          <div className="font-semibold">{l.title}</div>
          {l.said && <div className="text-muted-foreground">{l.said}</div>}
        </div>
      ))}
      {view.capacity.length > 0 && (
        <div className="rounded-r-md border-l-[3px] border-muted-foreground bg-muted/40 px-2 py-1.5" data-slot="schedule-capacity">
          <div className="mb-1 text-muted-foreground">Hours of work against operating hours, first year</div>
          <div className="grid grid-cols-[auto_1fr_auto] items-center gap-x-2 gap-y-1">
            {view.capacity.map((c) => {
              const share = c.hours > 0 ? c.work / c.hours : c.work > 0 ? Infinity : 0;
              return [
                <span key={`${c.process}-n`}>{c.process}</span>,
                <span key={`${c.process}-m`} className="h-2 overflow-hidden rounded bg-muted" title={`${c.units.join(', ') || 'no unit'}`}>
                  <i className={cn('block h-full', share > 1 ? 'bg-destructive' : 'bg-foreground')} style={{ width: `${Math.min(100, share * 100)}%` }} />
                </span>,
                <span key={`${c.process}-w`} className="text-muted-foreground tabular-nums">
                  {c.units.length ? `${fmt(Math.abs(c.work), 0)} / ${fmt(Math.abs(c.hours), 0)} h` : 'no unit'}
                </span>,
              ];
            })}
          </div>
        </div>
      )}
    </aside>
  );
}

// ---- A setup table edited in place ---------------------------------------------------------------------------------

/** A column worked out beside a table's own, from its row. */
interface Extra {
  name: string;
  value: (row: string[], t: SetupTableView) => string | number;
}

const operatingDay = {
  name: 'operating h a day',
  value: (row: string[], t: SetupTableView): number => {
    const n = (w: string | undefined, blank: number) => (w === undefined || w.trim() === '' ? blank : Number(w));
    const v = n(cellIn(t, row, 'hours'), 0) * (n(cellIn(t, row, 'availability'), 100) / 100) * (n(cellIn(t, row, 'utilisation'), 100) / 100);
    return Number.isFinite(v) ? v : 0;
  },
};

const countOf = (row: string[], t: SetupTableView) => {
  const w = cellIn(t, row, 'count');
  return w.trim() === '' ? 1 : Number(w) || 0;
};

/**
 * Rows of a setup table, edited in place: a cell kept when it's left, a row taken out with its ✕, `+` a row with `fresh`'s
 * values; calculated columns shown worked out, their formula in the tip. Each edit writes the table's rows whole.
 */
function SetupGrid({
  t,
  rows,
  hide = [],
  edit,
  fresh,
  addLabel,
  extra,
  choices = {},
  suggest = {},
  empty,
  picked,
  onPick,
  onCell,
  onRemove,
}: {
  t: SetupTableView;
  rows: number[];
  /** A cell changed or a row taken out some other way than by writing the table's rows; false where it's written. */
  onCell?: (row: number, column: string, value: string) => boolean;
  onRemove?: (row: number) => void;
  /** The row picked (from 0), lit; clicking a row picks it (0132, P2: the page's side card says it). */
  picked?: number | null;
  onPick?: (row: number) => void;
  hide?: string[];
  edit: Edit;
  fresh?: () => Record<string, string>;
  addLabel: string;
  extra?: Extra;
  choices?: Record<string, string[]>;
  suggest?: Record<string, string[]>;
  empty?: string;
}) {
  const columns = t.columns.map((c, i) => ({ ...c, i })).filter((c) => !hide.some((h) => same(h, c.name)));
  const listId = useMemo(() => `suggest-${Math.random().toString(36).slice(2)}`, []);
  const set = (row: number, col: number, value: string) => onCell?.(row, t.columns[col].name, value) || void edit.write(t, (rows) => rows.map((r, k) => (k === row ? r.map((w, j) => (j === col ? value : w)) : r)));
  const remove = (row: number) => (onRemove ? onRemove(row) : void edit.write(t, (rows) => rows.filter((_, k) => k !== row)));
  const add = () => void edit.write(t, (rows) => [...rows, rowOf(t, fresh?.() ?? {})]);
  return (
    <div className="mt-1 overflow-x-auto" data-slot="setup-grid" data-part={t.part} data-rows={rows.length}>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border text-muted-foreground">
            {columns.map((c) => (
              <th key={c.name} className={cn('px-1 py-0.5 text-left font-medium whitespace-nowrap', c.numbers && 'text-right')} title={c.calculated ? `Calculated: ${c.formula}` : undefined}>
                {c.name}
                {c.unit ? ` (${unitName(c.unit)})` : ''}
                {c.calculated ? ' ƒ' : ''}
              </th>
            ))}
            {extra && <th className="px-1 py-0.5 text-right font-medium whitespace-nowrap">{extra.name}</th>}
            {(t.part === 'rates' || t.part === 'paths') && <th className="w-6" />}
            <th className="w-6" />
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r} className={cn('border-b border-border/60', onPick && 'cursor-pointer', picked === r && 'bg-primary/10')} data-slot="setup-row" data-row={r} data-picked={picked === r ? 'yes' : undefined} onClick={onPick ? () => onPick(r) : undefined}>
              {columns.map((c) => (
                <td key={c.name} {...numberCell(t.part, r, c.name)} className={cn('px-0.5', c.calculated && 'px-1 text-right text-muted-foreground tabular-nums')} title={c.calculated ? c.formula : undefined}>
                  {c.calculated || !t.own_rows ? (
                    (t.rows[r][c.i] ?? '')
                  ) : choices[c.name] ? (
                    <Select className="h-6 w-full min-w-24" style={{ minWidth: `${Math.min(32, Math.max(...choices[c.name].map((w) => w.length)) + 5)}ch` }} aria-label={`${c.name} of row ${r + 1}`} value={t.rows[r][c.i] ?? ''} onChange={(e) => set(r, c.i, e.target.value)}>
                      {[...new Set([t.rows[r][c.i] ?? '', ...choices[c.name]])].map((w) => (
                        <option key={w} value={w}>
                          {w || '—'}
                        </option>
                      ))}
                    </Select>
                  ) : (
                    <SetupCell value={t.rows[r][c.i] ?? ''} numeric={c.numbers} label={`${c.name} of row ${r + 1}`} list={suggest[c.name] ? listId + c.name : undefined} onCommit={(w) => set(r, c.i, w)} />
                  )}
                </td>
              ))}
              {extra && <td className="px-1 text-right whitespace-nowrap text-muted-foreground tabular-nums">{show(extra.value(t.rows[r], t))}</td>}
              {t.part === 'rates' && (
                <td className="w-6">
                  <ShowReach row reach={{ ratesRow: r + 1 }} label={`The blocks rates row ${r + 1}'s where covers, on the pit`} />
                </td>
              )}
              {t.part === 'paths' && (
                <td className="w-6">
                  <ShowReach row reach={{ pathRow: r + 1 }} label={`The blocks paths row ${r + 1}'s line takes, on the pit (pale where a line above took them)`} />
                </td>
              )}
              <td>
                {t.own_rows && (
                  <TextButton tone="danger" title="Take this row out" onClick={() => remove(r)} data-slot="setup-row-remove">
                    <X className="size-3" />
                  </TextButton>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {Object.entries(suggest).map(([name, words]) => (
        <datalist key={name} id={listId + name}>
          {words.map((w) => (
            <option key={w} value={w} />
          ))}
        </datalist>
      ))}
      {rows.length === 0 && empty && <div className="py-1 text-muted-foreground">{empty}</div>}
      {t.own_rows ? (
        <PanelButton row className="mt-1" onClick={add} data-slot="setup-add" data-part={t.part}>
          {addLabel}
        </PanelButton>
      ) : (
        <div className="mt-1 text-muted-foreground">{t.name}'s rows come from its run or its solids: edit them in its own tab.</div>
      )}
    </div>
  );
}

/** A cell of a setup table: typed in, kept when it's left or Enter is pressed, Esc puts it back. */
function SetupCell({ value, label, numeric, placeholder, list, onCommit }: { value: string; label: string; numeric?: boolean; placeholder?: string; list?: string; onCommit: (value: string) => void }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  return (
    <CellInput
      value={text}
      onChange={setText}
      label={label}
      numeric={numeric}
      placeholder={placeholder}
      list={list}
      edited={text !== value}
      // What the box holds when it's left, not the last render's words: a paste or a quick Tab keeps the same.
      onBlur={(e) => {
        const w = e.currentTarget.value.trim();
        if (w !== value.trim()) onCommit(w);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') e.currentTarget.blur();
        if (e.key === 'Escape') setText(value);
      }}
    />
  );
}

function CardSection({ title, line, children }: { title: string; line: string; children: ReactNode }) {
  return (
    <section className="border-t border-border pt-2" data-slot="schedule-card-section" data-section={title}>
      <h3 className="font-semibold">{title}</h3>
      <p className="mb-1 text-muted-foreground">{line}</p>
      {children}
    </section>
  );
}

function CardBody({ title, line, children }: { title: string; line: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <h2 className="text-base font-bold">{title}</h2>
      <p className="text-muted-foreground">{line}</p>
      {children}
    </div>
  );
}

function InlineLabel({ label, cell = {}, children }: { label: string; cell?: Record<string, string>; children: ReactNode }) {
  return (
    <span className="inline-flex items-center gap-1 text-muted-foreground">
      {label}
      <span className="w-24 text-foreground" {...cell}>{children}</span>
    </span>
  );
}

function Empty({ words }: { words: string }) {
  return <div className="text-muted-foreground">{words}</div>;
}

// ---- Rows and cells ---------------------------------------------------------------------------------------------------

const lower = (w: string) => w.toLowerCase();
const same = (a: string | undefined, b: string | undefined) => !!a && !!b && a.trim().toLowerCase() === b.trim().toLowerCase();
const colIndex = (t: SetupTableView, name: string) => t.columns.findIndex((c) => same(c.name, name));
const cellIn = (t: SetupTableView, row: string[], name: string) => {
  const i = colIndex(t, name);
  return i < 0 ? '' : (row[i] ?? '');
};
const cellOf = (t: SetupTableView, row: number, name: string) => cellIn(t, t.rows[row] ?? [], name);
const allRows = (t: SetupTableView) => t.rows.map((_, i) => i);
const rowsWhere = (t: SetupTableView, column: string, value: string) => allRows(t).filter((i) => same(t.rows[i][colIndex(t, column)], value));
/** A row of a table: each column's value from `values` by name, the rest empty. */
const rowOf = (t: SetupTableView, values: Record<string, string>) => t.columns.map((c) => Object.entries(values).find(([k]) => same(k, c.name))?.[1] ?? '');
/** A calendar's last row by date as values by name (its from left empty to type), with `over` on top. */
function lastRowOf(t: SetupTableView, calendar: string, over: Record<string, string>): Record<string, string> {
  const fi = colIndex(t, 'from');
  const last = rowsWhere(t, 'calendar', calendar)
    .map((i) => t.rows[i])
    .sort((a, b) => (a[fi] ?? '').localeCompare(b[fi] ?? ''))
    .at(-1);
  const values: Record<string, string> = { calendar };
  if (last) t.columns.forEach((c, i) => !c.calculated && !same(c.name, 'from') && !same(c.name, 'note') && (values[c.name] = last[i] ?? ''));
  return { ...values, ...over };
}
const calendarNames = (view: ScheduleSetupView) => {
  const t = view.tables.find((x) => x.part === 'calendars');
  return t ? [...new Set(t.rows.map((r) => cellIn(t, r, 'calendar')).filter(Boolean))] : [];
};
const firstCalendar = (view: ScheduleSetupView) => calendarNames(view)[0] ?? null;
const monthOf = (w: string) => {
  const m = w.trim().match(/^(\d{4})-(\d{2})/);
  return m ? Number(m[1]) * 12 + Number(m[2]) - 1 : null;
};
const show = (v: string | number) => (typeof v === 'number' ? fmt(v, 1) : v);
