import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { confirm, message, open, save } from '@tauri-apps/plugin-dialog';
import type { DockviewApi } from 'dockview-react';
import { cn } from 'cn';
import { concealed,
  benchConfig,
  blockValues,
  buildSnapIndex,
  type Colouring,
  type Contours,
  type DeswikLayer,
  type Display,
  type ReservesFilter,
  deswikLayers,
  spryContents,
  type LogEntry,
  type Note,
  newProject,
  objectsBounds,
  objectsInBox,
  type ObjectSummary,
  openProject,
  type ProjectSummary,
  projectSummary,
  redo,
  reservesFieldValues,
  scheduleLeafValues,
  scheduleResults,
  scheduleDumpRise,
  scheduleSolidLeaves,
  type RunRecord,
  type WorkflowRecord,
  type ModelLinks,
  runCommand,
  runWorkflow as runWorkflowCall,
  addPlant as addPlantCall,
  addWashability as addWashabilityCall,
  addWasteAllocation as addWasteAllocationCall,
  type PlantStep,
  type WashGrids,
  runAllCases as runAllCasesCall,
  captureWorkflow as captureWorkflowCall,
  addWorkflowStep,
  checkLinks,
  runLog,
  saveProject,
  exitApp,
  projectUnsaved,
  setContours,
  setLayerOpacity,
  setLayerFilter,
  setReservesFilter,
  setLayerVisible,
  showSide,
  setLooks,
  setObjectsVisible,
  type SnapHit,
  snapRay,
  snapRays,
  undo,
  joinRuns,
  undoMark,
  type Vec3,
  withLayerOpacity,
  withLooks,
  licenceStatus,
} from './bridge';
import { isViewKey } from './viewport/viewControls';
import { LICENCE_CHANGED, licenceWarning } from './licence';
import { runChecks } from './bench/runChecks';
import { type Bands, valueBands } from './viewport/bands';
import { lookAt, RunGoing, ShowNote } from './design-system/kit';
import { TooltipProvider } from './design-system/ui/tooltip';
import { CsvMappingDialog } from './panels/CsvMappingDialog';
import { benchCsv } from './panels/TableSetup';
import type { Said } from '@/design-system/kit';
import { type DeswikChoice, DeswikImportDialog, type ImportSource, type PickableLayer } from './panels/DeswikImportDialog';
import { ExportSolidsDialog, type SolidExportOptions } from './panels/ExportSolidsDialog';
import { type NotASolid, RepairDialog } from './panels/RepairDialog';
import { type ViewTools, ViewToolsContext } from './panels/ViewBar';
import { IssueMarkers } from './viewport/markers';
import { fanRings } from './viewport/pivot';
import { type RlShown, type SeamShown, SceneSync } from './viewport/sceneSync';
import { planPoint, SectionView } from './viewport/section';
import { RoadLayer } from './viewport/roads';
import { type Mode, StringLayer } from './viewport/strings';
import { typing } from './viewport/camera';
import { dumpsRising } from './viewport/playMotion';
import { play, PLAY_COLOURS } from './viewport/schedulePlay';
import { DETAIL_DEFAULT, FIELD_OF_VIEW_DEFAULT, type FrameStats, triangleWords, Viewport } from './viewport/Viewport';
import { type AddingTo, type Draft, type FieldColour, type GroupColour, type NotebookEdit, type Played, type ViewMenuAt, type Workspace as WorkspaceState, WorkspaceContext } from './workspace/context';
import { ALL_PANELS_KEY, isBeside, type PanelId, placeBeside, resetLayout, showPanel, toggleAllPanels, Workspace } from './workspace/Workspace';
import { inUse, type Tool, type ToolAction, toolByKey, type ToolNeeds } from './tools';
import { listenForChords } from './workspace/chords';
import { FindCommand } from './workspace/FindCommand';
import { Ribbon, type StageId } from './workspace/Ribbon';
import { keepStage, rememberSide, rememberStage, sideOf, stageOf } from './workspace/stage';
import { nameOnOpen, openItem, setTableView } from './workspace/tablesSide';
import { OpeningChanged } from './panels/OpeningChanged';
import { askFields } from './panels/fieldsAsk';
import type { Side } from './tools';
import type { ToolUse } from './workspace/ToolMenu';
import { solidsWorkedOn, type WorksOn } from './panels/worksOn';
import { onLook } from './viewport/look';

interface Status {
  text: string;
  error?: boolean;
}

/** One line per run: what it made or changed, how long it took, how many of its notes to look at, and its first few. */
/** A workflow run in a line for the status line: its case, how many steps ran and how it ended. */
function workflowWords(r: WorkflowRecord): string {
  const ran = r.steps.filter((s) => s.outcome === 'ran').length;
  const ended = r.status === 'finished' ? 'finished' : r.status === 'paused' ? `paused at step ${r.at}` : `refused at step ${r.at}`;
  const which = r.case && r.case !== 'Base' ? ` (${r.case})` : '';
  return `${r.name}${which}: ${ran} step${ran === 1 ? '' : 's'} run from step ${r.from} in ${(r.duration_ms / 1000).toFixed(1)} s, ${ended}`;
}

function describe(record: RunRecord): string {
  const outputs = record.outputs.map((o) => `${o.name} (${o.change})`);
  const head = `${record.command}: ${outputs.slice(0, 4).join(', ') || 'done'}${outputs.length > 4 ? ` and ${outputs.length - 4} more` : ''} in ${record.duration_ms.toFixed(0)} ms`;
  const look = lookAt(record.notes);
  const messages = record.messages.slice(0, 2);
  const more = record.messages.length > 2 ? [`(${record.messages.length - 2} more messages in the run log)`] : [];
  return [head, ...(look ? [`${look} to look at`] : []), ...messages, ...more].join(' · ');
}

/** A file name from an object or project name: characters Windows refuses become underscores. */
function fileName(name: string, extension: string): string {
  const stem = name.replace(/[<>:"/\\|?*\u0000-\u001f]/g, '_').trim() || 'export';
  return `${stem}.${extension}`;
}

/** What goes out to DXF: strings, surfaces and solids. */
const DXF_KINDS = new Set(['string', 'surface', 'solid']);

/** Splits a file path into its folder and name, for either separator. */
function splitPath(path: string): [string, string] {
  const cut = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
  return [path.slice(0, cut), path.slice(cut + 1)];
}

/** How near a click on a section must be to a line to pick it (px). */
const PICK_PX = 8;

/** What a click in the viewport picks: the nearest surface, solid or seam horizon on show. */
async function objectAt(viewport: Viewport, sync: SceneSync, section: SectionView, x: number, y: number): Promise<string | null> {
  if (section.open) return section.tools.pick(x, y, PICK_PX);
  const [nx, ny] = viewport.clientToNdc(x, y);
  const ray = viewport.rayFromNdc(nx, ny);
  const hit = await snapRay(ray.origin, ray.direction);
  const distance = hit ? Math.hypot(hit.local[0] - ray.origin[0], hit.local[1] - ray.origin[1], hit.local[2] - ray.origin[2]) : Infinity;
  const seam = sync.seamAt(nx, ny);
  // The mined-out topography in front: the starting surface it stands in for.
  const ground = viewport.groundHit(ray.origin, ray.direction);
  if (ground && ground.distance < Math.min(distance, seam?.distance ?? Infinity)) return ground.surface;
  return seam && seam.distance < distance ? seam.id : (hit?.object ?? null);
}


/** A ray's hit, or the mined-out topography's where that's nearer: drawn by the view as a schedule plays, so the engine has
 * no index of it (decision 0123, SS6). */
function orGround(viewport: Viewport, ray: { origin: Vec3; direction: Vec3 }, hit: SnapHit | null): SnapHit | null {
  const ground = viewport.groundHit(ray.origin, ray.direction);
  if (!ground || (hit && Math.hypot(...hit.local.map((v, k) => v - ray.origin[k])) <= ground.distance)) return hit;
  const { local, surface } = ground;
  const o = viewport.origin;
  return { local, world: [local[0] + o[0], local[1] + o[1], local[2] + o[2]], object: surface };
}

/** How the import dialog speaks of a Spry project (decision 0039). */
const SPRY: ImportSource = {
  from: 'Spry',
  description:
    "Pick the Solid fields and design layers to read. A block solid is named by its node path and keeps its position on each level, the values beside its Solid field and Spry's volume; strings and layer solids keep their attributes.",
  placeholder: 'Filter: words in any order, e.g. coal solid or design toe',
};
export default function App() {
  const viewportRef = useRef<Viewport | null>(null);
  const syncRef = useRef<SceneSync | null>(null);
  const stringsRef = useRef<StringLayer | null>(null);
  const roadsRef = useRef<RoadLayer | null>(null);
  const layerRef = useRef('design');
  const dockRef = useRef<DockviewApi | null>(null);
  const [viewportHost] = useState(() => Object.assign(document.createElement('div'), { className: 'viewport-host' }));
  const [hostMounted, setHostMounted] = useState(false);
  const [summary, setSummary] = useState<ProjectSummary | null>(null);
  // What opening converted (Fields and levels in the app plan, decision 6), shown once as the project opens.
  const [opening, setOpening] = useState<string[] | null>(null);
  const [importing, setImporting] = useState<{ path: string; file: string } | null>(null);
  const [log, setLog] = useState<LogEntry[]>([]);
  const [stats, setStats] = useState<FrameStats | null>(null);
  const [backend, setBackend] = useState('starting…');
  const [status, setStatus] = useState<Status>({ text: 'Open a project or import a surface to start.' });
  const [mode, setModeState] = useState<Mode>('select');
  const [plan, setPlan] = useState(false);
  const [orthographic, setOrthographic] = useState(false);
  const [fieldOfView, setFieldOfView] = useState(FIELD_OF_VIEW_DEFAULT);
  const [detail, setDetail] = useState(DETAIL_DEFAULT);
  const [stringsOver, setStringsOver] = useState(false);
  const [snapping, setSnapping] = useState(true);
  /** Snap indexes being built: till they're in, a press can't find what's under it (a 1 m lidar takes a while). */
  const [indexing, setIndexing] = useState(0);
  /** The licence's word for the status bar (decision 0098): none while it simply runs. */
  const [licenceWord, setLicenceWord] = useState<string | null>(null);
  useEffect(() => {
    const read = () => licenceStatus().then((s) => setLicenceWord(licenceWarning(s)), () => setLicenceWord(null));
    read();
    window.addEventListener(LICENCE_CHANGED, read);
    return () => window.removeEventListener(LICENCE_CHANGED, read);
  }, []);
  const [sectionOpen, setSectionOpen] = useState(false);
  const [sectionStep, setSectionStep] = useState('25');
  const [sectionFill, setSectionFill] = useState(true);
  const sectionRef = useRef<SectionView | null>(null);
  const [activeLayer, setActiveLayerState] = useState('design');
  /** Everything selected, the last picked last. */
  const [selection, setSelectionState] = useState<string[]>([]);
  const selected = selection.at(-1) ?? null;
  /** Vertices picked by Alt and a box on the strings picked, each string's by number from 0 (String tools plan, ws4). */
  const [vertexPicks, setVertexPicks] = useState<Record<string, number[]>>({});
  const [seamViews, setSeamViews] = useState<SeamShown[]>([]);
  const [rlShown, setRlShown] = useState<RlShown>({ shared: false, objects: [] });
  const summaryRef = useRef(summary);
  summaryRef.current = summary;
  const seamsRef = useRef<SeamShown[]>([]);
  const selectionRef = useRef<string[]>([]);
  const [viewMenu, setViewMenu] = useState<ViewMenuAt | null>(null);
  const [deswikFile, setDeswikFile] = useState<{ path: string; layers: DeswikLayer[] } | null>(null);
  const [spryFile, setSpryFile] = useState<{ path: string; layers: PickableLayer[]; solidFields: Set<string> } | null>(null);
  const [notSolids, setNotSolids] = useState<NotASolid[] | null>(null);
  /** The solids the Export solids dialog is open on, with a name to offer for the zip. */
  const [solidsOut, setSolidsOut] = useState<{ solids: ObjectSummary[]; suggested: string } | null>(null);
  const markersRef = useRef<IssueMarkers | null>(null);
  const crossingMarkersRef = useRef<IssueMarkers | null>(null);
  /** An issue to fly to once its horizon has loaded. */
  const pendingFocus = useRef<{ id: string; horizon: string; issue: number } | null>(null);

  /** The seam models on show changed. */
  const onSeams = useCallback((showing: SeamShown[]) => {
    seamsRef.current = showing;
    setSeamViews(showing);
    markersRef.current?.set(showing.flatMap((s) => s.result.markers.map((m) => m.position)));
    const pending = pendingFocus.current;
    const view = showing.find((s) => s.id === pending?.id && s.result.horizon === pending.horizon);
    if (pending && view) {
      pendingFocus.current = null;
      const marker = view.result.markers.find((m) => m.issue === pending.issue);
      if (marker) viewportRef.current?.focusOn(marker.position);
    }
  }, []);

  /** The blocks coloured by a seam grid's value, as `model#horizon#variable`. */
  const [blocksColouredBy, setBlocksColouredBy] = useState<string | null>(null);

  /** The grouping of a schedule the blocks are coloured by (0122, D2c), a colour a group. */
  const [groupColoured, setGroupColoured] = useState<(GroupColour & { solids: number }) | null>(null);
  const colourBlocksByGroup = useCallback((g: GroupColour | null) => {
    if (!g) {
      setGroupColoured(null);
      void syncRef.current?.colourBlocks(null);
      return;
    }
    void scheduleLeafValues(g.schedule, g.leaf)
      .then(async (pairs) => {
        // A leaf left to its block (-1) keeps its layer's colour.
        const shown = pairs.filter(([, v]) => v >= 0);
        if (shown.length === 0) {
          setStatus({ text: `No block solid of the schedule's table is in a ${g.grouping} group`, error: true });
          return;
        }
        await syncRef.current?.colourBlocks({ values: new Map(shown), bands: { base: 0, interval: 1, count: g.count, low: 0, high: g.count } });
        setBlocksColouredBy(null);
        setFieldColoured(null);
        setGroupColoured({ ...g, solids: shown.length });
        setStatus({ text: `${shown.length} blocks coloured by ${g.grouping}: ${g.said}` });
      })
      .catch((e) => setStatus({ text: String(e), error: true }));
  }, []);

  /** The schedule playing in the view on the Schedule side (decision 0123): its run, and the solids it reached. */
  const [played, setPlayed] = useState<Played | null>(null);
  const viewportNow = useCallback(() => viewportRef.current, []);
  const viewSettled = useCallback(() => syncRef.current?.settled() ?? Promise.resolve(), []);
  // Each ask to play is numbered: one asked since supersedes it, so a slow read never starts an old play over a new one.
  const playAsked = useRef(0);
  const playSchedule = useCallback(async (schedule: string | null, of: string | null = null): Promise<string | null> => {
    const viewport = viewportRef.current;
    const ask = ++playAsked.current;
    if (!schedule || !viewport) {
      viewport?.stopPlay();
      setPlayed(null);
      return null;
    }
    const asked = performance.now();
    // The run read, and the view drawn as the project is: a play readied while the solids' tiles were still loading
    // (a project opened on the Schedule side, a side's own list just put in front) would find none of them.
    return Promise.all([scheduleResults(schedule, of), scheduleSolidLeaves(schedule, of), scheduleDumpRise(schedule, of), syncRef.current?.settled()])
      .then(([r, s, d]) => {
        if (ask !== playAsked.current) return;
        // Not run yet: nothing to play, the side says so.
        if (!r) {
          viewport.stopPlay();
          setPlayed(null);
          return;
        }
        const fetched = performance.now();
        const indexes: number[][] = r.leaves.map(() => []);
        r.tasks.leaf.forEach((l, k) => indexes[l]?.push(k));
        for (const list of indexes) list.sort((a, b) => r.tasks.start[a] - r.tasks.start[b]);
        const byLeaf = indexes.map((list) => list.map((k) => ({ start: r.tasks.start[k], finish: r.tasks.finish[k], unit: r.tasks.unit[k], digs: r.processes[r.tasks.process[k]]?.digs !== false })));
        play.end.value = r.end_hour;
        const leafOf = new Map(s.ids.map((id, k) => [id, s.leaf[k]]));
        const got = viewport.startPlay((id) => {
          const l = leafOf.get(id);
          return l === undefined ? undefined : { tasks: byLeaf[l] };
        }, PLAY_COLOURS, false, dumpsRising(d, r.units));
        if (got.solids === 0) {
          viewport.stopPlay();
          setPlayed({ schedule, of, results: r, solids: 0, layers: 0, ms: 0, tasksOf: () => [], solidLayers: s.layers });
          return;
        }
        const tasksOf = (id: string) => {
          const l = leafOf.get(id);
          return l === undefined ? [] : (indexes[l] ?? []);
        };
        setPlayed({ schedule, of, results: r, solids: got.solids, layers: got.layers, ms: performance.now() - fetched, tasksOf, solidLayers: s.layers });
        setStatus({ text: `${of ? `${of}, a case of ${r.name}` : r.name}: ${got.solids.toLocaleString()} solids on ${got.layers} layer${got.layers === 1 ? '' : 's'}${got.dumps ? ` and ${got.dumps.toLocaleString()} dump solid${got.dumps === 1 ? '' : 's'}` : ''}; run read in ${Math.round(fetched - asked)} ms, made ready to play in ${Math.round(got.ms)} ms` });
      })
      .then(() => null)
      .catch((e) => {
        if (ask !== playAsked.current) return null;
        viewport.stopPlay();
        setPlayed(null);
        setStatus({ text: String(e), error: true });
        return String(e);
      });
  }, []);

  /** The reserves field the blocks are coloured by (decision 0075, point 7). */
  const [fieldColoured, setFieldColoured] = useState<(FieldColour & { bands: Bands; count: number }) | null>(null);
  const colourBlocksByField = useCallback((field: FieldColour | null) => {
    if (!field) {
      setFieldColoured(null);
      void syncRef.current?.colourBlocks(null);
      return;
    }
    void (field.pairs ? Promise.resolve(field.pairs) : reservesFieldValues(field.table, field.column, field.byBlock))
      .then(async (pairs) => {
        if (pairs.length === 0) {
          setStatus({ text: `No block has a ${field.column}: run the reserves (or Run again) so the table holds it`, error: true });
          return;
        }
        const values = pairs.map(([, v]) => v);
        const bands = valueBands(Math.min(...values), Math.max(...values));
        // Up to a value, the bands stay every block's, so a block keeps its colour as the slider moves on.
        const shown = field.upTo === undefined ? pairs : pairs.filter(([, v]) => v <= (field.upTo as number) + 1e-9);
        await syncRef.current?.colourBlocks({ values: new Map(shown), bands });
        // One colouring of the blocks at a time: a seam grid's goes.
        setBlocksColouredBy(null);
        setGroupColoured(null);
        setFieldColoured({ ...field, bands, count: shown.length });
        const upTo = field.upTo === undefined ? '' : ` up to ${field.upTo}`;
        setStatus({ text: `${shown.length} blocks coloured by ${field.column}${upTo}, ${field.byBlock ? "each its block's" : 'each its own leaf'}` });
      })
      .catch((e) => setStatus({ text: String(e), error: true }));
  }, []);

  // The table run again (a revision): the blocks take its new values.
  const colouredTable = fieldColoured ? summary?.objects.find((o) => o.id === fieldColoured.table) : undefined;
  const colouredRevision = colouredTable?.revision ?? null;
  const colouredAt = useRef<number | null>(null);
  useEffect(() => {
    if (!fieldColoured) {
      colouredAt.current = null;
      return;
    }
    if (colouredRevision === null) return colourBlocksByField(null);
    // Values given (a schedule's blocks by when dug): whoever gave them gives them again.
    if (fieldColoured.pairs) return;
    if (colouredAt.current !== null && colouredAt.current !== colouredRevision) colourBlocksByField({ table: fieldColoured.table, column: fieldColoured.column, byBlock: fieldColoured.byBlock, upTo: fieldColoured.upTo });
    colouredAt.current = colouredRevision;
  }, [colouredRevision, fieldColoured?.table]);

  const showSeamHorizon = useCallback((id: string, code: string, variable: string | null = null) => {
    setStatus({ text: `Reading the grids for ${code}…` });
    // Blocks coloured by another grid's bands would no longer read against what's shown.
    setBlocksColouredBy(null);
    setFieldColoured(null);
    setGroupColoured(null);
    void syncRef.current?.colourBlocks(null);
    void syncRef.current?.showHorizon(id, code, variable).then(() => setStatus({ text: `Side ${code}, coloured by ${variable ?? 'thickness'}` }));
  }, []);

  const colourSeamBlocks = useCallback((view: SeamShown | null) => {
    const r = view?.result;
    if (!view || !r?.variable) {
      setBlocksColouredBy(null);
      void syncRef.current?.colourBlocks(null);
      return;
    }
    const variable = r.variable;
    void blockValues(view.id, r.horizon, 'seam', variable)
      .then(async (pairs) => {
        await syncRef.current?.colourBlocks({ values: new Map(pairs), bands: valueBands(r.value_range[0], r.value_range[1]) });
        setBlocksColouredBy(`${view.id}#${r.horizon}#${variable}`);
        setFieldColoured(null);
        setGroupColoured(null);
        setStatus({
          text:
            pairs.length === 0
              ? `No blocks of ${r.horizon} have a ${variable}: interrogate them first (Reserves)`
              : `${pairs.length} blocks of ${r.horizon} coloured by their ${variable}, on the grid's bands`,
        });
      })
      .catch((e) => setStatus({ text: String(e), error: true }));
  }, []);

  /** Shows the horizon an issue is on and flies to its worst node. */
  const typeVertex = useCallback(async (text: string) => (stringsRef.current ? stringsRef.current.addTyped(text) : 'The viewport is not ready'), []);
  const pickPoint = useCallback((prompt: string) => stringsRef.current?.pickPoint(prompt) ?? Promise.resolve(null), []);
  const pickLine = useCallback((first: string, second: string) => stringsRef.current?.pickLine(first, second) ?? Promise.resolve(null), []);
  const pickString = useCallback((prompt: string) => stringsRef.current?.pickString(prompt) ?? Promise.resolve(null), []);
  const pickObjects = useCallback((prompt: string) => stringsRef.current?.pickObjects(prompt) ?? Promise.resolve(false), []);
  const finishObjects = useCallback(() => stringsRef.current?.finishObjects(), []);
  const cancelPicks = useCallback(() => stringsRef.current?.cancelPicks(), []);

  const focusIssue = useCallback(
    (id: string, horizon: string, issue: number) => {
      const view = seamsRef.current.find((s) => s.id === id);
      if (view?.result.horizon === horizon) {
        const marker = view.result.markers.find((m) => m.issue === issue);
        if (marker) viewportRef.current?.focusOn(marker.position);
        return;
      }
      pendingFocus.current = { id, horizon, issue };
      showSeamHorizon(id, horizon);
    },
    [showSeamHorizon],
  );

  /** World coordinates to the scene's local frame, which the viewport draws in. */
  const toLocal = useCallback((p: Vec3): Vec3 => {
    const o = summaryRef.current?.origin ?? [0, 0, 0];
    return [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
  }, []);
  /** Runs a zoom; what it says back, if anything, goes on the status line. */
  const attemptZoom = async (zoom: () => Promise<string | null>) => {
    try {
      const why = await zoom();
      if (why) setStatus({ text: why });
    } catch (e) {
      setStatus({ text: String(e), error: true });
    }
  };
  const markCrossings = useCallback((sites: Vec3[]) => crossingMarkersRef.current?.set(sites.map(toLocal)), [toLocal]);
  const flyTo = useCallback((point: Vec3) => viewportRef.current?.focusOn(toLocal(point)), [toLocal]);
  const frameLine = useCallback(
    (points: Vec3[]) => {
      if (points.length === 0) return;
      const local = points.map(toLocal);
      const min = [0, 1, 2].map((k) => Math.min(...local.map((p) => p[k]))) as Vec3;
      const max = [0, 1, 2].map((k) => Math.max(...local.map((p) => p[k]))) as Vec3;
      viewportRef.current?.frameBox(min, max);
    },
    [toLocal],
  );
  const preferLines = useCallback((ids: string[]) => stringsRef.current?.setPreferred(ids), []);

  /** Shows a new project summary: panels, strings, and any surfaces whose geometry changed. */
  const show = useCallback((next: ProjectSummary) => {
    // At once, not at the next render: a panel selecting what a command just made looks it up here straight after.
    summaryRef.current = next;
    setSummary(next);
    void runLog().then(setLog);
    stringsRef.current?.sync(next);
    roadsRef.current?.sync(next);
    void sectionRef.current?.refresh(next);
    const sync = syncRef.current;
    const viewport = viewportRef.current;
    if (!sync || !viewport) return;
    const first = sync.count === 0;
    return sync.apply(next).then(async (loaded) => {
      if (loaded > 0 && first) viewport.fitView();
      if (loaded > 0) viewport.reachAgain();
      // Only what's on show is indexed for snapping, after every change, so a layer shown later is indexed then (a 1 m
      // lidar in about 3 s on four cores) and nothing hidden holds the cores while the view makes its coarser versions.
      // The status bar says so when it takes more than a moment.
      let said = false;
      const slow = setTimeout(() => {
        said = true;
        setIndexing((n) => n + 1);
      }, 250);
      try {
        await buildSnapIndex(true);
      } finally {
        clearTimeout(slow);
        if (said) setIndexing((n) => n - 1);
      }
    });
  }, []);

  /** Opens the section through two picked points, in place of the view it was picked in. */
  const openSection = useCallback((a: Vec3, b: Vec3) => {
    const [section, strings, project] = [sectionRef.current, stringsRef.current, summaryRef.current];
    if (!section || !project) return;
    strings?.setMode('select');
    strings?.setSection(section.tools);
    roadsRef.current?.setShown(false);
    setModeState('select');
    setSectionOpen(true);
    setStatus({ text: 'Section: [ and ] step along it, or drag on the plan map; Draw string works on the plane; the wheel zooms where the cursor is, left drag pans' });
    void section.show(planPoint(a), planPoint(b), project).catch((e) => setStatus({ text: String(e), error: true }));
  }, []);

  const closeSection = useCallback(() => {
    sectionRef.current?.close();
    stringsRef.current?.setSection(null);
    roadsRef.current?.setShown(true);
    setSectionOpen(false);
  }, []);

  const runRecord = useCallback(
    async (name: string, params: Record<string, unknown>) => {
      try {
        const reply = await runCommand(name, params);
        show(reply.summary);
        setStatus({ text: describe(reply.record) });
        return { record: reply.record, summary: reply.summary };
      } catch (e) {
        setStatus({ text: String(e), error: true });
        // A failed run is in the log too.
        void runLog().then(setLog);
        return { error: String(e) };
      }
    },
    [show],
  );

  const run = useCallback(async (name: string, params: Record<string, unknown>) => !!(await runRecord(name, params)).record, [runRecord]);

  const clearRefusal = useCallback(() => setStatus((was) => (was.error ? { text: '' } : was)), []);

  // A run of several steps taken back (decision 0117, decision 8): undone to the mark, the project shown after each.
  const undoTo = useCallback(
    async (mark: number) => {
      for (let k = 0; k < 64 && (await undoMark()) > mark; k++) show(await undo());
    },
    [show],
  );

  // Workflows (decision 0065): run, capture and add a step, each showing the project after it as any run does.
  const runWorkflow = useCallback(
    async (workflow: string, from: number, workflowCase?: string) => {
      try {
        const reply = await runWorkflowCall(workflow, from, workflowCase);
        show(reply.summary);
        const r = reply.record;
        setStatus({ text: workflowWords(r), error: r.status === 'refused' });
        return { record: reply.record };
      } catch (e) {
        setStatus({ text: String(e), error: true });
        void runLog().then(setLog);
        return { error: String(e) };
      }
    },
    [show],
  );
  // Waste allocation added to a dataflow (Waste allocation plan, decision 7), shown as any run is.
  const addWasteAllocation = useCallback(
    async (dataflow: string) => {
      try {
        show(await addWasteAllocationCall(dataflow));
        setStatus({ text: 'Added waste allocation: its parameter tables, schedule fields, allocation steps and checks' });
        void runLog().then(setLog);
        return {};
      } catch (e) {
        setStatus({ text: String(e), error: true });
        return { error: String(e) };
      }
    },
    [show],
  );
  // A table's washability filled from its seam model's grids (0135), shown as any run is.
  const addWashability = useCallback(
    async (table: string, grids: WashGrids) => {
      try {
        show(await addWashabilityCall(table, grids));
        setStatus({ text: 'Added washability: run the table to fill it in' });
        void runLog().then(setLog);
        return {};
      } catch (e) {
        setStatus({ text: String(e), error: true });
        return { error: String(e) };
      }
    },
    [show],
  );
  // A plant put on a table that has washability (Plant step plan, 0135), shown as any run is.
  const addPlant = useCallback(
    async (table: string, step: PlantStep) => {
      try {
        show(await addPlantCall(table, step));
        setStatus({ text: 'Added the plant: run the table to work its yields out' });
        void runLog().then(setLog);
        return {};
      } catch (e) {
        setStatus({ text: String(e), error: true });
        return { error: String(e) };
      }
    },
    [show],
  );
  const runAllCases = useCallback(
    async (workflow: string, from?: { case: string; step: number }) => {
      try {
        const reply = await runAllCasesCall(workflow, from);
        show(reply.summary);
        setStatus({ text: reply.records.map(workflowWords).join(' · '), error: reply.records.some((r) => r.status === 'refused') });
        return { records: reply.records };
      } catch (e) {
        setStatus({ text: String(e), error: true });
        void runLog().then(setLog);
        return { error: String(e) };
      }
    },
    [show],
  );
  const workflowRun = useCallback(
    async (call: () => Promise<{ record: RunRecord; summary: ProjectSummary }>) => {
      try {
        const reply = await call();
        show(reply.summary);
        setStatus({ text: describe(reply.record) });
        return { record: reply.record };
      } catch (e) {
        setStatus({ text: String(e), error: true });
        void runLog().then(setLog);
        return { error: String(e) };
      }
    },
    [show],
  );
  const captureWorkflow = useCallback(
    async (name: string, runs: string[]) => {
      const outcome = await workflowRun(() => captureWorkflowCall(name, runs));
      if (outcome.record && dockRef.current) showPanel(dockRef.current, 'workflow');
      return outcome;
    },
    [workflowRun],
  );
  const [addingTo, setAddingTo] = useState<AddingTo | null>(null);
  const [toolAsk, setToolAsk] = useState<{ panel: PanelId; mode?: string; n: number } | null>(null);
  const openTool = useCallback((panel: PanelId, mode?: string) => {
    if (dockRef.current) showPanel(dockRef.current, panel);
    setToolAsk((was) => ({ panel, mode, n: (was?.n ?? 0) + 1 }));
  }, []);
  // The case and block the Reserves case tab follows (decision 0081's column; the Dataflow tab's until the Reserves case
  // plan, workstream 7), asked for from the Reserves table's Open in the case.
  const [notebookOf, setNotebookOf] = useState<{ table: string; node: string[]; n: number; edited: NotebookEdit | null } | null>(null);
  const openNotebook = useCallback((table: string, node: string[]) => {
    // The table opened in the Tables side's list (decision 0108, workstream 4), on its Recipe (0112).
    openItem('case', table);
    setTableView('recipe');
    if (dockRef.current) showPanel(dockRef.current, 'case');
    setNotebookOf((was) => ({ table, node, n: (was?.n ?? 0) + 1, edited: null }));
  }, []);
  // A formula's step in the Reserves case tab, run on the formula as it's typed (decision 0081, point 7).
  const runInNotebook = useCallback((edited: NotebookEdit | null) => {
    setTableView('recipe');
    if (dockRef.current) showPanel(dockRef.current, 'case');
    setNotebookOf((was) => ({ table: was?.table ?? '', node: was?.node ?? [], n: (was?.n ?? 0) + 1, edited }));
  }, []);
  // The block picked in the Reserves table: the Notebook follows it, a formula run as edited carried on to it.
  const followInNotebook = useCallback((table: string, node: string[]) => {
    setNotebookOf((was) =>
      was && was.table === table && was.node.length === node.length && was.node.every((w, i) => w === node[i]) ? was : { table, node, n: (was?.n ?? 0) + 1, edited: was?.edited ?? null },
    );
  }, []);
  // The Parameters tab's unsaved edits, by object (decision 0082): the Dataflow tab runs on them live.
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const setDraft = useCallback((id: string, draft: Draft | null) => {
    setDrafts((was) => {
      if (draft === null) {
        if (!(id in was)) return was;
        const { [id]: _gone, ...rest } = was;
        return rest;
      }
      return { ...was, [id]: draft };
    });
  }, []);
  const [workflowPick, setWorkflowPick] = useState<{ id: string | null; case: string }>({ id: null, case: 'Base' });
  // What the ribbon lights: the panels in front in their docks, and what each is set to do, as the panels say.
  const [panelsShown, setPanelsShown] = useState<PanelId[]>([]);
  const [panelModes, setPanelModes] = useState<Partial<Record<PanelId, string>>>({});
  const [worksOn, setWorksOn] = useState<WorksOn>('picked');
  const toolMode = useCallback((panel: PanelId, mode: string | null) => {
    // The tool slot's tab says the tool in it (Offset, By seams), not the panel that holds it (decision 0108).
    const named = mode ? toolByKey(`${panel}:${mode}`) : undefined;
    if (named) dockRef.current?.getPanel(panel)?.api.setTitle(named.label);
    setPanelModes((was) => {
      if ((was[panel] ?? null) === mode) return was;
      const { [panel]: _gone, ...rest } = was;
      return mode === null ? rest : { ...rest, [panel]: mode };
    });
  }, []);
  // Find a command, open or not.
  const [finding, setFinding] = useState(false);
  // The stage whose tools the ribbon shows, remembered for each project on this machine.
  const [stage, setStageState] = useState<StageId>(() => stageOf(null));
  const setStage = useCallback((next: StageId) => {
    setStageState(next);
    rememberStage(summaryRef.current?.path ?? null, next);
  }, []);
  // The side of the app in front, Design or Tables (decision 0108), remembered for each project the same way. A panel
  // of the other side asked for switches it too (the workspace says so through `onSide`).
  const [side, setSideState] = useState<Side>(() => sideOf(null));
  const setSide = useCallback((next: Side) => {
    setSideState(next);
    rememberSide(summaryRef.current?.path ?? null, next);
  }, []);

  const addStep = useCallback(
    async (command: string, params: Record<string, unknown>) => {
      if (!addingTo) return { error: 'Pick a workflow to add to first' };
      const outcome = await workflowRun(() => addWorkflowStep(addingTo.id, command, params, undefined, addingTo.at));
      // The next step added goes after this one, so steps added one after another stay in that order.
      if (outcome.record && addingTo.at !== undefined) setAddingTo({ ...addingTo, at: addingTo.at + 1 });
      return outcome;
    },
    [addingTo, workflowRun],
  );

  const viewportMounted = useCallback(() => setHostMounted(true), []);

  const setSelection = useCallback((ids: string[]) => {
    // Once each, where it was last: the last is the one a panel showing one takes.
    const once = ids.filter((id, k) => ids.lastIndexOf(id) === k);
    selectionRef.current = once;
    setSelectionState(once);
  }, []);

  const select = useCallback((id: string | null) => setSelection(id ? [id] : []), [setSelection]);

  const toggleSelected = useCallback(
    (id: string) => {
      const was = selectionRef.current;
      setSelection(was.includes(id) ? was.filter((other) => other !== id) : [...was, id]);
    },
    [setSelection],
  );

  /** Frames objects from the current direction, as a line from a panel is; in plan, straight above them. */
  const zoomTo = useCallback(
    (ids: string[]) =>
      void attemptZoom(async () => {
        if (sectionRef.current?.open) return 'Close the section to zoom to what is selected';
        if (ids.length === 0) return 'Nothing is selected to zoom to';
        const box = await objectsBounds(ids);
        if (!box) return 'Nothing selected has a place to zoom to';
        viewportRef.current?.frameBox(toLocal(box[0]), toLocal(box[1]));
        return null;
      }),
    [toLocal],
  );

  /**
   * Show for a note (decision 0059): picks what it's about and takes the view to its place, a point, the stretch it
   * names, or a point in plan at the middle of its object's RLs, as a point in plan has none of its own.
   */
  const showNote = useCallback(
    (note: Note) => {
      if (note.object) select(note.object);
      const place = note.place;
      if (!place) {
        if (note.object) zoomTo([note.object]);
        return;
      }
      if (place.kind === 'point') return flyTo(place.at);
      if (place.kind === 'stretch') return frameLine([place.from, place.to]);
      void attemptZoom(async () => {
        const box = note.object ? await objectsBounds([note.object]) : null;
        flyTo([place.at[0], place.at[1], box ? (box[0][2] + box[1][2]) / 2 : 0]);
        return null;
      });
    },
    [select, zoomTo, flyTo, frameLine],
  );

  /** Frames everything loaded (Shift+F). */
  const zoomToExtents = useCallback(() => {
    if (sectionRef.current?.open) return setStatus({ text: 'Close the section to zoom to everything' });
    viewportRef.current?.fitView();
  }, []);
  /** F: the selection if there is one, else everything, as Spry's F. */
  const zoomToSelection = useCallback(() => (selectionRef.current.length > 0 ? zoomTo(selectionRef.current) : zoomToExtents()), [zoomTo, zoomToExtents]);

  /** Selects what lies wholly inside a box on the viewport, or adds it to what's selected. */
  const boxSelect = useCallback(
    async (min: [number, number], max: [number, number], add: boolean) => {
      const viewport = viewportRef.current;
      if (!viewport) return;
      const camera = viewport.camera;
      camera.updateMatrixWorld();
      const matrix = camera.projectionMatrix.clone().multiply(camera.matrixWorldInverse).elements;
      try {
        const inside = await objectsInBox([...matrix], min, max);
        setSelection(add ? [...selectionRef.current, ...inside] : inside);
        const count = inside.length === 1 ? 'One object' : `${inside.length} objects`;
        setStatus({ text: inside.length === 0 ? 'Nothing on show lies wholly inside that box' : `${count} inside the box${add ? ' added' : ''}` });
      } catch (e) {
        setStatus({ text: String(e), error: true });
      }
    },
    [setSelection],
  );

  // The viewport is made once its canvas host is in the page (the viewport panel mounts it).
  useEffect(() => {
    if (!hostMounted) return;
    let viewport: Viewport | null = null;
    let detach = () => {};
    let stopLook = () => {};
    let cancelled = false;
    // In bench mode `--webgl` runs the viewport on WebGL2, so the fallback can be checked where WebGPU is there.
    void benchConfig().then((config) => Viewport.create(viewportHost, { webgl: config?.webgl ?? false })).then(async (created) => {
      if (cancelled) return created.dispose();
      viewport = created;
      viewportRef.current = created;
      setFieldOfView(created.fieldOfView);
      setDetail(created.detail);
      setStringsOver(created.stringsOver);
      created.onPlanChange = setPlan;
      setOrthographic(created.orthographic3D);
      created.onOrthographicChange = setOrthographic;
      created.onStats = setStats;
      setBackend(`${created.backend} · ${created.adapter}`);
      markersRef.current = new IssueMarkers(created);
      crossingMarkersRef.current = new IssueMarkers(created);
      const sync = new SceneSync(created);
      sync.onSeams = onSeams;
      sync.onRl = setRlShown;
      sync.onError = (text) => setStatus({ text, error: true });
      syncRef.current = sync;
      const section = new SectionView(created);
      sectionRef.current = section;
      const strings = new StringLayer(created, {
        run,
        section: (a, b) => void openSection(a, b),
        snap: async (x, y) => {
          const [nx, ny] = created.clientToNdc(x, y);
          const ray = created.rayFromNdc(nx, ny);
          return orGround(created, ray, await snapRay(ray.origin, ray.direction));
        },
        snapNear: async (x, y) => {
          const rays = fanRings(x, y).map((ring) => ring.map(([px, py]) => created.rayFromNdc(...created.clientToNdc(px, py))));
          const near = rays[0]?.[0] ? await snapRays(rays[0][0].origin, rays.map((ring) => ring.map((r) => r.direction))) : null;
          // The mined-out topography, on a ring as near the cursor or nearer.
          for (const ring of created.groundShown ? rays.slice(0, near ? near[0] + 1 : rays.length) : []) {
            const same = near && ring === rays[near[0]] ? near[1] : null;
            const best = ring.reduce<SnapHit | null>((was, ray) => orGround(created, ray, was), same);
            if (best) return best;
          }
          return near?.[1] ?? null;
        },
        snapDown: async (x, y) => orGround(created, { origin: [x, y, 1e6], direction: [0, 0, -1] }, await snapRay([x, y, 1e6], [0, 0, -1])),
        status: (text, error) => setStatus({ text, error }),
        layer: () => layerRef.current,
        toSelect: () => setMode('select'),
        remove: () => void deleteSelection(),
        pick: (x, y, add) =>
          void objectAt(created, sync, section, x, y).then((id) => {
            if (!add) select(id);
            else if (id) toggleSelected(id);
          }),
        choose: (id, add) => (add && id ? toggleSelected(id) : select(id)),
        box: (min, max, add) => void boxSelect(min, max, add),
        menu: (x, y, string) =>
          void (string ? Promise.resolve(string) : objectAt(created, sync, section, x, y)).then((id) => {
            const now = selectionRef.current;
            // A right click on something not picked picks it alone, as a left click would; on nothing, the menu is for what's picked.
            if (id && !now.includes(id)) select(id);
            setViewMenu({ x, y, ids: id && !now.includes(id) ? [id] : now, n: Date.now() });
          }),
      });
      strings.onSnapping = setSnapping;
      strings.onVertices = setVertexPicks;
      section.mapShows = [strings.lines];
      section.onUnfilled = (count) => setStatus({ text: `${count === 1 ? 'A closed loop' : `${count} closed loops`} in this section could not be filled: the lines show as cut` });
      created.pickPoint = (x, y) => strings.pivot(x, y);
      stringsRef.current = strings;
      roadsRef.current = new RoadLayer(created);
      detach = strings.attach();
      // A change of look recolours the view's ground, lines and picks as they stand (Two sides plan ws1).
      stopLook = onLook(() => {
        created.applyLook();
        strings.applyLook();
      });
      show(await projectSummary());
      const config = await benchConfig();
      if (config) {
        // Phase 0 timings were taken with the viewport filling the window; solids go through the panels.
        if (!config.solids && !config.shell) dockRef.current?.getPanel('viewport')?.api.maximize();
        await created.nextFrame();
        await created.nextFrame();
        await runChecks(created, config, (text) => setStatus({ text }), show, () => sectionRef.current, () => stringsRef.current, () => selectionRef.current, () => dockRef.current, (ids) => setSelection(ids));
      }
    });
    return () => {
      cancelled = true;
      detach();
      stopLook();
      viewport?.dispose();
    };
  }, [hostMounted, viewportHost, run, show, onSeams, openSection, select, toggleSelected, boxSelect]);

  // What's selected lights up. A section shows the last one's cut lines over the rest.
  useEffect(() => {
    void syncRef.current?.select(selection);
    sectionRef.current?.setSelected(selection.at(-1) ?? null);
  }, [selection]);

  // The last one picked, if it's a string, gets handles to drag; the other strings light up over their layers.
  useEffect(() => {
    const strings = stringsRef.current;
    const last = selection.at(-1) ?? null;
    strings?.showSelected(last);
    strings?.setMarked(selection.filter((id) => id !== last));
  }, [selection, summary]);

  // What a run deleted, or an undo took back, isn't selected any longer.
  useEffect(() => {
    if (!summary) return;
    const live = new Set(summary.objects.map((o) => o.id));
    if (selectionRef.current.some((id) => !live.has(id))) setSelection(selectionRef.current.filter((id) => live.has(id)));
  }, [summary, setSelection]);

  const attempt = useCallback(async (work: () => Promise<void>) => {
    try {
      await work();
    } catch (e) {
      setStatus({ text: String(e), error: true });
    }
  }, []);

  const setActiveLayer = useCallback((name: string) => {
    layerRef.current = name.trim() || 'design';
    setActiveLayerState(name);
  }, []);

  const onUndo = () => attempt(async () => show(await undo()));
  const onRedo = () => attempt(async () => show(await redo()));

  /** Saves, to a file asked for when `saveAs` or never saved; false when no file was picked. */
  const saveNow = async (saveAs: boolean) => {
    let path: string | undefined;
    if (saveAs || !summary?.path) {
      const chosen = await save({ title: 'Save project as', defaultPath: 'project.zdp', filters: [{ name: 'Project', extensions: ['zdp'] }] });
      if (!chosen) return false;
      path = chosen.toLowerCase().endsWith('.zdp') ? chosen : `${chosen}.zdp`;
    }
    setStatus({ text: 'Saving…' });
    const reply = await saveProject(path);
    setStatus({
      text: reply.unchanged
        ? `Nothing has changed since the last save of ${reply.path}`
        : `Saved ${reply.path}: ${(reply.bytes / 1e6).toFixed(1)} MB in ${reply.ms.toFixed(0)} ms`,
    });
    if (path) keepStage(summary?.path ?? null, path);
    show(await projectSummary());
    return true;
  };
  const saveNowRef = useRef(saveNow);
  saveNowRef.current = saveNow;

  const onSave = (saveAs: boolean) =>
    attempt(async () => {
      await saveNow(saveAs);
    });

  /**
   * Before closing, or starting or opening another project (app review brief, 17 Nov, item 1): with work unsaved, asks
   * Save, Don't save or Cancel. True to go on: nothing to lose, saved, or Don't save; false for Cancel or a save not made.
   */
  const keepWork = useCallback(async (before: string) => {
    if (!(await projectUnsaved())) return true;
    const answer = await message(`This project has changes that haven't been saved. Save them before ${before}?`, {
      title: 'Unsaved changes',
      kind: 'warning',
      buttons: { yes: 'Save', no: "Don't save", cancel: 'Cancel' },
    });
    if (answer === 'Yes' || answer === 'Save') return saveNowRef.current(false);
    return answer === 'No' || answer === "Don't save";
  }, []);

  // The window's close button, with work unsaved: the shell keeps the window and asks here (it closes at once otherwise).
  useEffect(() => {
    const stop = listen('close-asked', () =>
      void attempt(async () => {
        if (await keepWork('closing')) await exitApp();
      }),
    );
    return () => void stop.then((unlisten) => unlisten());
  }, [attempt, keepWork]);

  /**
   * Seam models' grids checked where they are now (decision 0058, stage 4). What opening relinked is said; a folder
   * with grids missing is pointed at where it is now, the whole folder in one step, every file checked there first.
   * `asked` is the menu's Relink geology, which says so when everything is where it was.
   */
  const relinkGeology = async (asked: boolean) => {
    const { notes, converted, models } = await checkLinks();
    // What opening converted, said on its own (Fields and levels in the app plan, decision 6).
    if (!asked && converted.length > 0) setOpening(converted);
    const lost = new Map<string, { missing: number; files: number; models: ModelLinks[] }>();
    for (const m of models)
      for (const f of m.folders.filter((f) => f.missing > 0)) {
        const was = lost.get(f.folder) ?? { missing: 0, files: 0, models: [] };
        lost.set(f.folder, { missing: was.missing + f.missing, files: was.files + f.files, models: [...was.models, m] });
      }
    const changed = models.filter((m) => m.changed.length > 0);
    if (notes.length > 0) void runLog().then(setLog);
    const lines = [...notes];
    for (const [folder, { missing, files, models: by }] of lost)
      lines.push(`${by.map((m) => m.name).join(', ')}: ${missing} of ${files} grid files aren't in ${folder}`);
    for (const m of changed)
      lines.push(`${m.name}: ${m.changed.length} grid files have changed since it was built, so it is out of date until it is rebuilt`);
    if (lines.length === 0) {
      if (asked) await message(models.length ? "Every seam model's grids are where they were, as they were." : 'This project has no seam models.', { title: 'Geology links' });
      return;
    }
    if (lost.size === 0) {
      await message(lines.join('\n\n'), { title: 'Geology links', kind: changed.length > 0 ? 'warning' : 'info' });
      return;
    }
    const go = await confirm(`${lines.join('\n\n')}\n\nPick where each folder is now?`, { title: 'Geology links', kind: 'warning', okLabel: 'Relink…', cancelLabel: 'Not now' });
    if (!go) return;
    for (const [folder, { models: by }] of lost) {
      const to = await open({ directory: true, title: `Where are the grids that were in ${folder}?` });
      if (!to || Array.isArray(to)) continue;
      setStatus({ text: `Checking the grids in ${to}…` });
      await runRecord('seam.relink', { from: folder, to, models: by.map((m) => m.object) });
    }
  };

  /** Opens a `.zdp` project file, or an older `.zdproj` folder, which saves as a `.zdp` beside it (decision 0058). */
  const onOpen = (folder: boolean) =>
    attempt(async () => {
      if (!(await keepWork('opening another'))) return;
      const path = folder
        ? await open({ directory: true, title: 'Open an older project folder (.zdproj)' })
        : await open({ title: 'Open project', filters: [{ name: 'Project', extensions: ['zdp'] }] });
      if (!path) return;
      setStatus({ text: `Opening ${path}…` });
      select(null);
      const opened = await openProject(path);
      show(opened);
      setStatus({ text: `Opened ${path}` });
      if (opened.locked_by)
        await message(`${opened.locked_by} has this project open. You can look and work, but a save to it is refused: use Save as to keep your changes in another file.`, {
          title: 'Project in use',
          kind: 'warning',
        });
      await relinkGeology(false);
    });

  const onNew = () =>
    attempt(async () => {
      if (!(await keepWork('starting a new one'))) return;
      select(null);
      show(await newProject());
      setStatus({ text: 'New project' });
    });

  const onImportSurface = () =>
    attempt(async () => {
      const picked = await open({ multiple: true, filters: [{ name: 'Surfaces', extensions: ['00t', 'dxf', 'xyz', 'csv', 'txt', 'asc'] }] });
      const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
      for (const path of paths) {
        setStatus({ text: `Importing ${path}…` });
        await run('surface.import', { path, layer: 'surfaces' });
      }
    });

  /**
   * Imports solids from files and zips, or from folders, all in one run (decision 0019); a refused
   * file says why in the run log. With `repair`, hanging sheets and fins come off, cracks are joined
   * and holes up to 10 % of the surface are filled, each noted on the solid (decisions 0013, 0015).
   */
  const onImportSolids = (from: 'files' | 'folder', repair: boolean) =>
    attempt(async () => {
      const picked = await open(
        from === 'folder' ? { directory: true, multiple: true } : { multiple: true, filters: [{ name: 'Solids', extensions: ['zip', '00t', 'dxf'] }] },
      );
      const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
      if (paths.length === 0) return;
      setStatus({ text: `Importing solids${repair ? ', repairing' : ''} from ${paths.length === 1 ? paths[0] : `${paths.length} places`}…` });
      await run('solid.import_many', { paths, layer: 'solids', repair });
    });

  /** Lists a Deswik drawing's layers to pick from; the dialog then imports those ticked (decision 0036). */
  const onImportDeswik = () =>
    attempt(async () => {
      const picked = await open({ title: 'Pick a Deswik drawing', filters: [{ name: 'Deswik drawings', extensions: ['dcf'] }] });
      if (!picked || Array.isArray(picked)) return;
      setStatus({ text: `Listing the layers of ${picked}…` });
      const layers = await deswikLayers(picked);
      setStatus({ text: `${layers.length} layers in ${picked}: tick those to import` });
      setDeswikFile({ path: picked, layers });
    });

  const importDeswik = (choice: DeswikChoice) => {
    const file = deswikFile;
    setDeswikFile(null);
    if (!file) return;
    void attempt(async () => {
      setStatus({ text: `Importing ${choice.layers.length} layers from ${file.path}…` });
      offerRepair(await runRecord('deswik.import', { path: file.path, layers: choice.layers, meshes: choice.meshes, repair: choice.repair, layer: choice.layer || null }));
    });
  };

  /** Lists a Spry project's Solid fields and design layers to pick from; the dialog then imports those ticked (decision 0039). */
  const onImportSpry = () =>
    attempt(async () => {
      const picked = await open({ title: 'Pick a Spry project', filters: [{ name: 'Spry projects', extensions: ['spry'] }] });
      if (!picked || Array.isArray(picked)) return;
      setStatus({ text: `Listing what ${picked} holds…` });
      const contents = await spryContents(picked);
      const fields = contents.solidFields.map((f) => ({ name: f.name, bytes: f.bytes, detail: `${f.solids.toLocaleString()} solids` }));
      setStatus({ text: `${fields.length} Solid fields and ${contents.layers.length} layers in ${picked}: tick those to import` });
      setSpryFile({ path: picked, layers: [...fields, ...contents.layers], solidFields: new Set(fields.map((f) => f.name)) });
    });

  const importSpry = (choice: DeswikChoice) => {
    const file = spryFile;
    setSpryFile(null);
    if (!file) return;
    void attempt(async () => {
      setStatus({ text: `Importing ${choice.layers.length} Solid fields and layers from ${file.path}…` });
      offerRepair(await runRecord('spry.import', {
        path: file.path,
        solid_fields: choice.layers.filter((name) => file.solidFields.has(name)),
        layers: choice.layers.filter((name) => !file.solidFields.has(name)),
        meshes: choice.meshes,
        repair: choice.repair,
        layer: choice.layer || null,
      }));
    });
  };

  /** After an import, offers to fix the closed meshes it kept as surfaces, as they couldn't be solids (decision 0040). */
  const offerRepair = (reply: { record?: RunRecord; summary?: ProjectSummary }) => {
    if (!reply.record || !reply.summary) return;
    const made = new Set(reply.record.outputs.filter((o) => o.change === 'created').map((o) => o.id));
    const flagged = reply.summary.objects.flatMap((o) => {
      const why = o.attributes.not_a_solid;
      return made.has(o.id) && typeof why === 'string' ? [{ id: o.id, name: o.name, why }] : [];
    });
    if (flagged.length > 0) setNotSolids(flagged);
  };

  /** Repairs those alone, each one fixed replacing its surface; undo brings them back. */
  const fixNotSolids = (ids: string[]) => {
    setNotSolids(null);
    void attempt(async () => {
      setStatus({ text: `Repairing ${ids.length} closed meshes into solids…` });
      await run('solid.repair', { surfaces: ids });
    });
  };

  const onImportStrings = () =>
    attempt(async () => {
      const picked = await open({ multiple: true, filters: [{ name: 'Strings', extensions: ['dxf', 'csv'] }] });
      const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
      for (const path of paths) {
        setStatus({ text: `Importing strings from ${path}…` });
        // Each string keeps its DXF or CSV layer.
        await run('string.import', { path });
      }
    });

  /** A CSV read in as a table of the project (Tables and scripts plan, decision 12), shown in the Tables tab. */
  const onImportTable = () =>
    attempt(async () => {
      const picked = benchCsv.next ?? (await open({ multiple: false, filters: [{ name: 'Table', extensions: ['csv'] }] }));
      if (typeof picked !== 'string') return;
      // Its mapping seen first (decision 0124, ws3): each column a level, a field, the row's name or left out.
      setImporting({ path: picked, file: picked.split(/[\\/]/).pop() ?? picked });
    });
  /** The mapping step's close: an imported table is a table like any other, listed on the Tables side's front screen (decision 0117, decision 3). */
  const importedTable = (s: Said | null) => {
    setImporting(null);
    if (!s) return;
    setStatus({ text: s.text });
    openItem('home');
    openTool('tables');
  };

  /** Writes objects to a file picked in the save dialog, which has already asked before replacing one. */
  const exportObjects = (objects: ObjectSummary[], format: 'dxf' | 'csv', suggested: string) =>
    attempt(async () => {
      if (objects.length === 0) {
        setStatus({ text: format === 'dxf' ? 'Nothing to export: no strings, surfaces or solids are visible.' : 'Nothing to export: no strings are visible.' });
        return;
      }
      const name = format === 'dxf' ? 'DXF R12' : 'CSV';
      const path = await save({ title: `Export to ${name}`, defaultPath: fileName(suggested, format), filters: [{ name, extensions: [format] }] });
      if (!path) return;
      setStatus({ text: `Writing ${path}…` });
      await run(`export.${format}`, { objects: objects.map((o) => o.id), path, overwrite: true });
    });

  /** Opens the Export solids dialog on these solids, to pick how their files are named (decision 0057). */
  const askSolidsOut = (solids: ObjectSummary[], suggested: string) => {
    if (solids.length === 0) setStatus({ text: 'Nothing to export: no solids are visible.' });
    else setSolidsOut({ solids, suggested });
  };

  /** Writes the dialog's solids to a zip picked in the save dialog: a DXF a solid, with a list of them. */
  const exportSolids = (options: SolidExportOptions) =>
    attempt(async () => {
      if (!solidsOut) return;
      const { solids, suggested } = solidsOut;
      const path = await save({ title: 'Export solids to a zip', defaultPath: fileName(suggested, 'zip'), filters: [{ name: 'Zip of DXF R12, a file a solid', extensions: ['zip'] }] });
      if (!path) return;
      setSolidsOut(null);
      setStatus({ text: `Writing ${solids.length} solids to ${path}…` });
      await run('solid.export_many', { objects: solids.map((o) => o.id), path, overwrite: true, ...options });
    });

  // A set: a box over a pit's blocks selects tens of thousands.
  const selectedObjects = useMemo(() => {
    const ids = new Set(selection);
    return summary?.objects.filter((o) => ids.has(o.id)) ?? [];
  }, [summary, selection]);
  const selectedDxf = selectedObjects.filter((o) => DXF_KINDS.has(o.kind));
  const selectedStrings = selectedObjects.filter((o) => o.kind === 'string');
  const selectedSolids = selectedObjects.filter((o) => o.kind === 'solid');
  const visibleObjects = (kinds: Set<string>) => {
    // Objects carry their layer's id.
    const shown = new Set(summary?.layers.filter((l) => l.visible).map((l) => l.id));
    return summary?.objects.filter((o) => kinds.has(o.kind) && shown.has(o.layer) && !concealed(o)) ?? [];
  };

  const onImportVulcan = () =>
    attempt(async () => {
      const picked = await open({ title: 'Pick a roof, floor or topography grid: the grids of that name come with it', filters: [{ name: 'Vulcan grids', extensions: ['srg', 'sfg', 'tpg'] }] });
      if (!picked || Array.isArray(picked)) return;
      const [dir, file] = splitPath(picked);
      const stem = file.slice(0, file.lastIndexOf('.'));
      setStatus({ text: `Importing ${stem}…` });
      await run('grid.import_vulcan_seam', { dir, prefix: '', seam: stem, layer: stem.toUpperCase() });
    });

  /** Writes a starting stack definition for a folder of Vulcan grids, to check and edit in Excel. */
  const onSuggestSeamDefinition = () =>
    attempt(async () => {
      const picked = await open({ title: 'Pick any grid in the folder of seam grids: roofs and floors are found from there', filters: [{ name: 'Vulcan roof and floor grids', extensions: ['srg', 'sfg'] }] });
      if (!picked || Array.isArray(picked)) return;
      const [dir] = splitPath(picked);
      const path = await save({ title: 'Save the seam stack definition (CSV)', defaultPath: 'seam-stack.csv', filters: [{ name: 'CSV', extensions: ['csv'] }] });
      if (!path) return;
      setStatus({ text: `Reading the seam grids in ${dir}…` });
      // The save dialog has already asked before replacing a file.
      await run('seam.suggest_definition', { dir, prefix: '', path, overwrite: true });
    });

  /** Builds and checks a seam model from a stack definition, then selects it to show its issues. */
  const onBuildSeamModel = () =>
    attempt(async () => {
      const picked = await open({ title: 'Pick a seam stack definition (CSV)', filters: [{ name: 'CSV', extensions: ['csv'] }] });
      if (!picked || Array.isArray(picked)) return;
      setStatus({ text: `Building the seam model from ${picked}…` });
      try {
        // Each model on a layer of its own, so it can be told apart and hidden.
        const [, file] = splitPath(picked);
        const reply = await runCommand('seam.build_model', { definition: picked, layer: `Seam models\\${file.slice(0, file.lastIndexOf('.'))}` });
        show(reply.summary);
        setStatus({ text: describe(reply.record) });
        const made = reply.record.outputs.find((o) => o.change === 'created');
        if (made) select(made.id);
      } finally {
        void runLog().then(setLog);
      }
    });

  const setMode = (next: Mode) => {
    stringsRef.current?.setMode(next);
    setModeState(next);
    setStatus({
      text:
        next === 'section'
          ? 'Section: pick the first point'
          : next === 'measure'
            ? 'Measure: click two points for the distance, RL difference, grade and bearing between them; click on for a running total; right-click ends one. Backspace takes a point off, Esc clears, M stops measuring'
          : next === 'draw'
            ? 'Draw: click on a surface to add vertices; right-click, Enter or double-click finishes, Backspace removes the last, Esc abandons'
            : 'Select: click a string, drag its handles; Alt+click inserts a vertex, Delete removes the one under the cursor',
    });
  };

  /**
   * Delete (the key, or Find a command): everything selected, as one run and one undo (decision 0080), and it says so.
   * The Delete key over a handle of the selected string deletes that vertex instead (`strings.ts`).
   */
  const deleteSelection = async () => {
    const ids = selectionRef.current;
    if (ids.length === 0) return setStatus({ text: 'Nothing selected to delete' });
    if (!(await run('object.delete_many', { objects: ids }))) return;
    select(null);
    setStatus({ text: `Deleted ${ids.length === 1 ? '1 object' : `${ids.length} objects`}: Ctrl+Z brings ${ids.length === 1 ? 'it' : 'them'} back` });
  };

  /** Plan or 3D over the same spot (T, or the view bar). A section open is closed first. */
  const togglePlan = () => {
    const viewport = viewportRef.current;
    if (!viewport) return;
    if (sectionOpen) closeSection();
    viewport.setPlanView(!viewport.planView);
  };

  /** The 3D view orthographic or back to perspective (P, or the view bar); in plan or a section it's kept for the 3D view. */
  const toggleOrthographic = () => {
    const viewport = viewportRef.current;
    if (viewport) viewport.setOrthographic3D(!viewport.orthographic3D);
  };

  /** Section (2, or the view bar): picking its two points starts, or stops if it had started; an open one closes. */
  const toggleSection = () => {
    if (sectionOpen) return closeSection();
    setMode(mode === 'section' ? 'select' : 'section');
  };

  /** Measure (M, or the view bar): starts measuring between clicks, or ends it. */
  const toggleMeasure = () => setMode(mode === 'measure' ? 'select' : 'measure');

  const stepSection = (direction: number) => {
    const distance = Number(sectionStep);
    if (Number.isFinite(distance) && distance > 0) void sectionRef.current?.step(direction * distance);
  };

  // Shortcuts: undo, redo, save, zoom, and stepping a section.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      // Find a command, from anywhere, typing in a box included.
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        return setFinding((was) => !was);
      }
      if (e.target instanceof HTMLInputElement) return;
      if (sectionOpen && (e.key === '[' || e.key === ']')) return stepSection(e.key === ']' ? 1 : -1);
      const plain = !(e.ctrlKey || e.metaKey || e.altKey) && !typing(e.target);
      // The view's keys, as set in View controls (0044): F, Shift+F, T, P and E by default.
      if (plain && isViewKey(e, 'selection')) {
        e.preventDefault();
        return e.shiftKey ? zoomToExtents() : zoomToSelection();
      }
      if (plain && !e.shiftKey && isViewKey(e, 'plan')) {
        e.preventDefault();
        return togglePlan();
      }
      if (plain && !e.shiftKey && isViewKey(e, 'orthographic')) {
        e.preventDefault();
        return toggleOrthographic();
      }
      if (e.key === ALL_PANELS_KEY && plain) {
        e.preventDefault();
        return dockRef.current && toggleAllPanels(dockRef.current);
      }
      if (e.key === '2' && plain) {
        e.preventDefault();
        return toggleSection();
      }
      if (e.key.toLowerCase() === 'm' && plain && !e.shiftKey) {
        e.preventDefault();
        return toggleMeasure();
      }
      if (plain && !e.shiftKey && isViewKey(e, 'extents')) {
        e.preventDefault();
        return zoomToExtents();
      }
      if (!(e.ctrlKey || e.metaKey)) return;
      const k = e.key.toLowerCase();
      if (k === 'z' && !e.shiftKey) {
        e.preventDefault();
        void onUndo();
      } else if (k === 'y' || (k === 'z' && e.shiftKey)) {
        e.preventDefault();
        void onRedo();
      } else if (k === 's') {
        e.preventDefault();
        void onSave(false);
      }
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  });

  const setVisible = useCallback(
    (layer: string, visible: boolean) => void attempt(async () => show(await setLayerVisible(layer, visible))),
    [attempt, show],
  );

  const setLayersShown = useCallback(
    async (on: string[], off: string[]) => {
      let last: ProjectSummary | null = null;
      try {
        for (const layer of on) last = await setLayerVisible(layer, true);
        for (const layer of off) last = await setLayerVisible(layer, false);
      } catch (e) {
        setStatus({ text: String(e), error: true });
      }
      if (last) await show(last);
    },
    [show],
  );

  const changeLayerFilter = useCallback(
    (layer: string, when: Record<string, string>) => void attempt(async () => show(await setLayerFilter(layer, when))),
    [attempt, show],
  );

  const changeReservesFilter = useCallback(
    (filter: ReservesFilter | null) => attempt(async () => show(await setReservesFilter(filter))),
    [attempt, show],
  );

  const setObjectsShown = useCallback(
    (objects: string[], visible: boolean) => attempt(async () => show(await setObjectsVisible(objects, visible))),
    [attempt, show],
  );

  /** Puts new looks on screen: no geometry moves, so only the summary's display and the materials change. */
  const restyle = useCallback((display: Display) => {
    const current = summaryRef.current;
    if (!current) return;
    const next = { ...current, display };
    summaryRef.current = next;
    setSummary(next);
    void syncRef.current?.apply(next);
  }, []);

  const changeLooks = useCallback(
    (objects: string[], colouring: Colouring | null, opacity: number | null, commit = true) => {
      const current = summaryRef.current;
      if (!current) return;
      restyle(withLooks(current.display, objects, colouring, opacity));
      if (commit) void attempt(async () => restyle(await setLooks(objects, colouring, opacity)));
    },
    [attempt, restyle],
  );

  const changeLayerOpacity = useCallback(
    (layer: string, opacity: number, commit = true) => {
      const current = summaryRef.current;
      if (!current) return;
      restyle(withLayerOpacity(current.display, layer, opacity));
      if (commit) void attempt(async () => restyle(await setLayerOpacity(layer, opacity)));
    },
    [attempt, restyle],
  );

  const changeContours = useCallback(
    (contours: Contours) => {
      const current = summaryRef.current;
      if (!current) return;
      restyle({ ...current.display, contours });
      void attempt(async () => restyle(await setContours(contours)));
    },
    [attempt, restyle],
  );

  const workspace = useMemo<WorkspaceState>(
    () => ({
      summary,
      log,
      selected,
      selection,
      activeLayer,
      viewportHost,
      viewportMounted,
      select,
      setSelection,
      toggleSelected,
      zoomTo,
      setActiveLayer,
      setLayerVisible: setVisible,
      setLayersVisible: setLayersShown,
      setObjectsVisible: setObjectsShown,
      setLayerFilter: changeLayerFilter,
      setReservesFilter: changeReservesFilter,
      setLooks: changeLooks,
      setLayerOpacity: changeLayerOpacity,
      setContours: changeContours,
      rlShown,
      openPanel: (id) => dockRef.current && showPanel(dockRef.current, id),
      openTool,
      toolAsk,
      toolMode,
      worksOn,
      setWorksOn,
      panelsShown,
      notebookOf,
      openNotebook,
      runInNotebook,
      followInNotebook,
      drafts,
      setDraft,
      placeBeside: (id, beside) => dockRef.current && placeBeside(dockRef.current, id, beside),
      isBeside: (id, beside) => !!dockRef.current && isBeside(dockRef.current, id, beside),
      run,
      runRecord,
      undoTo,
      seamViews,
      colourSeamBlocks,
      blocksColouredBy,
      colourBlocksByField,
      fieldColoured,
      colourBlocksByGroup,
      groupColoured,
      playSchedule,
      played,
      viewportNow,
      viewSettled,
      sectionOpen,
      sectionPlane: () => (sectionRef.current?.open ? sectionRef.current.plane : null),
      lineWeight: (layer) => sectionRef.current?.weightOf(layer) ?? null,
      setLineWeight: (layer, px) => sectionRef.current?.setWeight(layer, px),
      showSeamHorizon,
      focusIssue,
      clearRefusal,
      runWorkflow,
      runAllCases,
      addWasteAllocation,
      addWashability,
      addPlant,
      captureWorkflow,
      addingTo,
      setAddingTo,
      workflowPick,
      setWorkflowPick,
      addStep,
      markCrossings,
      flyTo,
      frameLine,
      preferLines,
      pickPoint,
      pickLine,
      pickString,
      pickObjects,
      finishObjects,
      cancelPicks,
      vertexPicks,
      letVerticesGo: () => stringsRef.current?.letVerticesGo(),
      drawing: mode === 'draw',
      typeVertex,
      viewMenu,
      closeViewMenu: () => setViewMenu(null),
    }),
    [viewMenu, summary, log, selected, selection, activeLayer, viewportHost, viewportMounted, select, setSelection, toggleSelected, zoomTo, setActiveLayer, setVisible, setLayersShown, setObjectsShown, changeLayerFilter, changeReservesFilter, changeLooks, changeLayerOpacity, changeContours, rlShown, run, runRecord, undoTo, clearRefusal, runWorkflow, runAllCases, addWasteAllocation, captureWorkflow, addingTo, workflowPick, addStep, seamViews, colourSeamBlocks, blocksColouredBy, colourBlocksByField, fieldColoured, colourBlocksByGroup, groupColoured, playSchedule, played, viewportNow, viewSettled, sectionOpen, showSeamHorizon, focusIssue, markCrossings, flyTo, frameLine, preferLines, pickPoint, pickLine, pickString, pickObjects, finishObjects, cancelPicks, vertexPicks, mode, typeVertex, openTool, toolAsk, toolMode, worksOn, panelsShown, notebookOf, openNotebook, runInNotebook, drafts],
  );

  /** The view's own tools, for the bar on the view (decision 0076). The keys below do the same. */
  const viewTools: ViewTools = {
    mode,
    setMode,
    snapping,
    toggleSnapping: () => stringsRef.current?.toggleSnapping(),
    plan,
    togglePlan,
    orthographic,
    toggleOrthographic,
    openViewControls: () => dockRef.current && showPanel(dockRef.current, 'viewcontrols'),
    hasSelection: selection.length > 0,
    zoomToSelection: () => zoomTo(selection),
    zoomToExtents,
    detail,
    setDetail: (pixels) => {
      viewportRef.current?.setDetail(pixels);
      setDetail(viewportRef.current?.detail ?? pixels);
    },
    stringsOver,
    setStringsOver: (on) => {
      viewportRef.current?.setStringsOver(on);
      setStringsOver(on);
    },
    fieldOfView,
    setFieldOfView: (degrees) => {
      viewportRef.current?.setFieldOfView(degrees);
      setFieldOfView(viewportRef.current?.fieldOfView ?? degrees);
    },
    sectionOpen,
    toggleSection,
    stepSection,
    sectionStep,
    setSectionStep: (text) => {
      setSectionStep(text);
      const distance = Number(text);
      if (sectionRef.current && Number.isFinite(distance) && distance > 0) sectionRef.current.stepSize = distance;
    },
    sectionFill,
    setSectionFill: (on) => {
      setSectionFill(on);
      if (sectionRef.current) sectionRef.current.filled = on;
    },
  };

  const projectPath = summary?.path ?? null;
  useEffect(() => {
    setStageState(stageOf(projectPath));
    setSideState(sideOf(projectPath));
  }, [projectPath]);

  // Each side its own list of what's on show (decision 0123, SS5): Design's or the Schedule side's put in front as the
  // view moves between them, and as a project opens. Tables shows no view, so the last of the two stays in front.
  // Each side its own list of what's on show (0123, SS5): the engine's side in front follows the side on screen, asked
  // only when they differ, so a project opened or a side switched swaps once, and nothing stale comes back after.
  const viewSide = side === 'schedule' ? 'schedule' : side === 'design' ? 'design' : null;
  const engineFront = summary ? (summary.display.front ?? 'design') : null;
  useEffect(() => {
    if (!viewSide || !engineFront || engineFront === viewSide) return;
    void attempt(async () => show(await showSide(viewSide)));
  }, [viewSide, engineFront]);

  const projectName = summary?.path ? splitPath(summary.path)[1] : 'Untitled project';
  /** A file name for what's selected: its name if it's one, else the project's. */
  const selectionName = (objects: ObjectSummary[]) => (objects.length === 1 ? objects[0].name : `${projectName} selection`);

  /** What App does for each tool that opens no panel (the tool list, decision 0076). One with nothing here doesn't compile. */
  const toolActions: Record<ToolAction, () => unknown> = {
    'project.new': onNew,
    'project.open': () => onOpen(false),
    'project.open_folder': () => onOpen(true),
    'project.save': () => onSave(false),
    'project.save_as': () => onSave(true),
    'edit.undo': onUndo,
    'edit.delete': () => void deleteSelection(),
    'edit.redo': onRedo,
    'import.surfaces': onImportSurface,
    'import.vulcan_grid': onImportVulcan,
    'import.strings': onImportStrings,
    'import.table': onImportTable,
    'import.solids': () => onImportSolids('files', false),
    'import.solids_folder': () => onImportSolids('folder', false),
    'import.solids_repaired': () => onImportSolids('files', true),
    'import.solids_folder_repaired': () => onImportSolids('folder', true),
    'import.deswik': onImportDeswik,
    'import.spry': onImportSpry,
    'seam.suggest': onSuggestSeamDefinition,
    'seam.build': onBuildSeamModel,
    'seam.relink': () => attempt(() => relinkGeology(true)),
    'export.selected_dxf': () => exportObjects(selectedDxf, 'dxf', selectionName(selectedDxf)),
    'export.selected_strings': () => exportObjects(selectedStrings, 'csv', selectionName(selectedStrings)),
    'export.selected_solids': () => askSolidsOut(selectedSolids, selectionName(selectedSolids)),
    'export.visible_dxf': () => exportObjects(visibleObjects(DXF_KINDS), 'dxf', projectName),
    'export.visible_strings': () => exportObjects(visibleObjects(new Set(['string'])), 'csv', projectName),
    'export.visible_solids': () => askSolidsOut(visibleObjects(new Set(['solid'])), projectName),
    'solids.repair': () => {
      // Every closed mesh kept as a surface because it couldn't be a solid (decision 0040), wherever it came from.
      const flagged = (summary?.objects ?? []).flatMap((o) => (typeof o.attributes.not_a_solid === 'string' ? [{ id: o.id, name: o.name, why: o.attributes.not_a_solid }] : []));
      if (flagged.length > 0) setNotSolids(flagged);
      else setStatus({ text: 'Nothing to repair: no closed mesh is kept as a surface for not being a solid.' });
    },
    'solids.make_table': async () => {
      // New table from these blocks (decision 0117, decision 1): an empty table with the blocks the tool works on as its
      // first input, opened with its Inputs beside it and its name ready to type over; one undo.
      const { chosen } = solidsWorkedOn(summary?.objects ?? [], summary?.layers ?? [], selection, worksOn, concealed);
      if (chosen.length === 0) {
        setStatus({ text: 'No blocks to make a table from: pick them in the view, or choose Its layer or On show at the foot of the view.' });
        return;
      }
      const mark = await undoMark();
      const made = await runRecord('table.new', {});
      const id = made.record?.outputs.find((o) => o.change === 'created')?.id;
      if (!made.record || !id) return;
      const taken = await runRecord('table.add_input', { table: id, input: { kind: 'solids', solids: chosen.map((o) => o.id), how: 'copy' } });
      if (!taken.record) {
        await undoTo(mark);
        return;
      }
      await joinRuns(mark, made.record.run);
      nameOnOpen(id);
      openItem('case', id);
      if (dockRef.current) showPanel(dockRef.current, 'case');
    },
    'panels.hide': () => dockRef.current && toggleAllPanels(dockRef.current),
    'panels.reset': () => dockRef.current && resetLayout(dockRef.current),
    'view.select': () => setMode('select'),
    'view.draw': () => setMode('draw'),
    'view.snap': () => stringsRef.current?.toggleSnapping(),
    'view.plan': togglePlan,
    'view.orthographic': toggleOrthographic,
    'view.zoom_selection': zoomToSelection,
    'view.zoom_all': zoomToExtents,
    'view.section': toggleSection,
    'view.measure': toggleMeasure,
  };
  const toolCounts: Record<ToolNeeds, number> = {
    undo: summary?.can_undo ? 1 : 0,
    redo: summary?.can_redo ? 1 : 0,
    selected: selection.length,
    'selected-dxf': selectedDxf.length,
    'selected-strings': selectedStrings.length,
    'selected-solids': selectedSolids.length,
  };
  /** Carries a tool out: its action, or its panel opened and set to it. */
  const runTool = (tool: Tool) => {
    if (tool.action) return void toolActions[tool.action]();
    if (tool.panel) openTool(tool.panel, tool.mode);
  };
  const toolUse: ToolUse = {
    run: runTool,
    count: (needs) => toolCounts[needs],
    // The tool in use: its panel in front in its dock, set to it.
    lit: (tool) => !!tool.panel && panelsShown.includes(tool.panel) && inUse(tool, panelModes[tool.panel]),
  };
  // Two-letter shortcuts (NS, decision 0080), carried out as a click on their tool would be.
  const runToolRef = useRef(runTool);
  runToolRef.current = runTool;
  useEffect(() => listenForChords((tool) => runToolRef.current(tool), (text) => setStatus({ text })), []);

  return (
    <TooltipProvider delayDuration={400}>
      <div className="flex h-full flex-col">
        {/* The ribbon reads the workspace too: on Tables it holds the case and its Run (decision 0108, workstream 4). */}
        <WorkspaceContext.Provider value={workspace}>
          <Ribbon projectName={projectName} projectPath={summary?.path ?? null} side={side} onSide={setSide} stage={stage} onStage={setStage} onFind={() => setFinding(true)} use={toolUse} />
        </WorkspaceContext.Provider>
        <FindCommand open={finding} onOpenChange={setFinding} use={toolUse} />

        <main className="min-h-0 flex-1">
          <WorkspaceContext.Provider value={workspace}>
            <ViewToolsContext.Provider value={viewTools}>
              <ShowNote.Provider value={showNote}>
                <Workspace side={side} onSide={setSide} onReady={(api) => (dockRef.current = api)} onShown={setPanelsShown} />
              </ShowNote.Provider>
            </ViewToolsContext.Provider>
          </WorkspaceContext.Provider>
        </main>

        <footer className="flex shrink-0 items-center gap-3 border-t bg-card px-3 py-1 text-xs">
          <span className={cn('min-w-0 flex-1 truncate', status.error ? 'text-destructive' : 'text-muted-foreground')} title={status.text}>
            {status.text}
          </span>
          <RunGoing />
          {licenceWord && (
            <button
              type="button"
              className="shrink-0 text-warning hover:underline"
              title="Opens the Licence panel: who this copy is licensed to, its modules and dates, and this machine's code"
              onClick={() => dockRef.current && showPanel(dockRef.current, 'licence')}
            >
              {licenceWord}
            </button>
          )}
          {indexing > 0 && (
            <span
              className="shrink-0 text-warning"
              title="The surfaces and solids just drawn are being indexed for snapping. Each snaps as soon as it's in; till then a turn over it goes about the last point turned about, or the view's centre."
            >
              Snapping getting ready…
            </span>
          )}
          <span className="shrink-0 text-muted-foreground tabular-nums" title={backend}>
            {stats ? `${stats.fps.toFixed(0)} fps · ${triangleWords(stats.drawn)} drawn of ${triangleWords(stats.triangles)}` : '–'}
          </span>
        </footer>
      </div>
      {importing && (
        <WorkspaceContext.Provider value={workspace}>
          <CsvMappingDialog table={null} source={importing} onClose={importedTable} />
        </WorkspaceContext.Provider>
      )}
      <DeswikImportDialog file={deswikFile} onCancel={() => setDeswikFile(null)} onImport={importDeswik} />
      <DeswikImportDialog file={spryFile} source={SPRY} onCancel={() => setSpryFile(null)} onImport={importSpry} />
      <RepairDialog meshes={notSolids} onLeave={() => setNotSolids(null)} onFix={fixNotSolids} />
      <OpeningChanged
        lines={opening}
        onClose={() => setOpening(null)}
        onSet={(name) => {
          const table = summary?.objects.find((o) => o.kind === 'table' && o.name === name);
          setOpening(null);
          if (!table) return;
          openItem('results', table.id);
          if (dockRef.current) showPanel(dockRef.current, 'results');
          askFields(table.id, true);
        }}
      />
      <ExportSolidsDialog
        solids={solidsOut?.solids ?? null}
        layerName={(solid) => summary?.layers.find((l) => l.id === solid.layer)?.name ?? ''}
        onCancel={() => setSolidsOut(null)}
        onExport={exportSolids}
      />
    </TooltipProvider>
  );
}
