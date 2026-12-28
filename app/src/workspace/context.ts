import { createContext, useContext } from 'react';
import type { Colouring, Contours, Dataflow, LogEntry, ParameterTable, PlantStep, ProjectSummary, ReservesFilter, RunRecord, Vec3, WashGrids, WorkflowRecord } from '@/bridge';
import type { Bands } from '@/viewport/rlColour';
import type { RlShown, SeamShown } from '@/viewport/sceneSync';
import type { WorksOn } from '@/panels/worksOn';
import type { PanelId } from './panels';

/** The workflow steps are being added to, and where the next goes (from 0; the end when left out). */
export interface AddingTo {
  id: string;
  name: string;
  at?: number;
}

/** A formula's Show in Dataflow (decision 0081, point 7; 0082): the step the Dataflow tab picks. It runs on the edits live. */
export interface NotebookEdit {
  dataflowId: string;
  dataflow: Dataflow;
  step: string;
}

/**
 * An object open in the Parameters tab with edits not yet saved (decision 0082, points 4 and 5): the Dataflow tab runs
 * its column on it live. `why` says what stops it running (a cell that doesn't check), and the last good run stays.
 */
export type Draft = { name: string; why: string | null } & ({ kind: 'table'; table: ParameterTable | null } | { kind: 'dataflow'; dataflow: Dataflow | null });

/** A reserves field to colour the blocks by: the table, the field's column, and whether by each solid's leaf or its block. */
/** A schedule's grouping the blocks are coloured by (0122, D2c): each leaf of its table a colour (-1, none). */
export interface GroupColour {
  schedule: string;
  grouping: string;
  leaf: number[];
  /** How many colours the ramp is cut in. */
  count: number;
  legend: { name: string; colour: number; leaves: number }[];
  said: string;
}

/** A schedule playing in the view on the Schedule side (decision 0123): its run, and how many solids it reached. */
export interface Played {
  schedule: string;
  /** The case played in place of its own run (0137, CL3); none for its own. */
  of: string | null;
  results: import('../bridge').ScheduleResultsView;
  solids: number;
  layers: number;
  /** Milliseconds the tables took to make and send. */
  ms: number;
  /** A solid's tasks in the run, by index, first started first; none for a solid the run didn't reach. */
  tasksOf: (solid: string) => number[];
  /** The layers the run's solids are on, shown or not: none on show plays nothing, and the side says which to show. */
  solidLayers: string[];
}

export interface FieldColour {
  table: string;
  column: string;
  byBlock: boolean;
  /**
   * Only blocks whose value is at most this take a colour, on the bands of every block's; the rest keep their layer's.
   * A schedule's slider colours the blocks dug up to a period so (S2).
   */
  upTo?: number;
  /** Each solid's value given, by id, in place of reading the table's column: a schedule's blocks by when dug, worked
   * out from its output's tasks (0130, S3). `table` is then the output, for a run again to be seen. */
  pairs?: [string, number][];
}

/** Where a right click in the view opened its menu, in client pixels, and what the menu acts on; `n` tells two apart. */
export interface ViewMenuAt {
  x: number;
  y: number;
  ids: string[];
  n: number;
}

/** What every panel reads, and the actions they share. App owns the state. */
export interface Workspace {
  summary: ProjectSummary | null;
  log: LogEntry[];
  /** The selected object a panel showing one takes: the last one picked. */
  selected: string | null;
  /** Everything selected, any kind, the last picked last; highlighted wherever it is drawn. */
  selection: string[];
  /** The layer new strings are drawn on; created by the first string drawn on it. */
  activeLayer: string;
  /** Holds the viewport canvas. The viewport panel mounts it, so the canvas outlives panel moves. */
  viewportHost: HTMLDivElement;
  viewportMounted: () => void;
  /** Selects one object alone, or with null nothing. */
  select: (id: string | null) => void;
  /** Selects these, the last as the one a panel showing one takes. */
  setSelection: (ids: string[]) => void;
  /** Adds an object to the selection, or takes it off if it's there (Ctrl-click). */
  toggleSelected: (id: string) => void;
  /** Frames these objects from the current direction (in plan, straight above them). */
  zoomTo: (ids: string[]) => void;
  setActiveLayer: (name: string) => void;
  setLayerVisible: (layer: string, visible: boolean) => void;
  /** Shows and hides several layers in one go, drawn once when they're all set. Display only: not undone. */
  setLayersVisible: (show: string[], hide: string[]) => Promise<void>;
  /**
   * A layer's filter by attributes and measures (decision 0088): what doesn't fit, on it and the layers under it, isn't
   * drawn, snapped to or cut by a section. {} takes it away. Display only: saved, not undone.
   */
  setLayerFilter: (layer: string, when: Record<string, string>) => void;
  /** A reserves table's leaves filter in the view (decision 0090), null to take it away. Display only: saved, not undone. */
  setReservesFilter: (filter: ReservesFilter | null) => Promise<void>;
  /** Shows or hides objects one by one, under their layer's tick, settled when shown. Display only: not undone. */
  setObjectsVisible: (objects: string[], visible: boolean) => Promise<void>;
  /**
   * Colours objects by RL or their layer, sets their opacity (0 to 1), or both; null leaves that part.
   * Display only: saved with the project, not undone. It shows at once; `commit` false is a preview, as a
   * slider moves, that the engine doesn't keep until a call that commits.
   */
  setLooks: (objects: string[], colouring: Colouring | null, opacity: number | null, commit?: boolean) => void;
  /** A layer's opacity, which multiplies its objects'; for solids it's the only one. As above. */
  setLayerOpacity: (layer: string, opacity: number, commit?: boolean) => void;
  /** The bands of colour by RL. Display only. */
  setContours: (contours: Contours) => void;
  /** What's coloured by RL on show, with its bands, for the legend. */
  rlShown: RlShown;
  /** Brings a tool panel to the front, opening it where it belongs if it's closed. */
  openPanel: (id: PanelId) => void;
  /** The same, and asks the panel to show one of what it does (Cut solids' By blocks, say), as a tool dropped on the canvas does. */
  openTool: (id: PanelId, mode?: string) => void;
  /** The last ask to a panel to show one of what it does; `n` counts asks, so asking the same again shows it again. */
  toolAsk: { panel: PanelId; mode?: string; n: number } | null;
  /** The column the Notebook tab shows (decision 0081): a reserves table and a node at a block or below; `n` counts asks. */
  notebookOf: { table: string; node: string[]; n: number; edited: NotebookEdit | null } | null;
  /** Opens the Notebook tab on a reserves table's node: its block column, a cell a step, on the saved dataflow. */
  openNotebook: (table: string, node: string[]) => void;
  /** Brings the Dataflow tab forward on a formula's step; its column runs on the Parameters tab's edits as they're typed. */
  runInNotebook: (edit: NotebookEdit | null) => void;
  /**
   * The block picked in the Reserves table, which the Notebook follows without a press: its column, keeping a formula
   * run as edited. Brings no tab to the front.
   */
  followInNotebook: (table: string, node: string[]) => void;
  /** The objects being edited in the Parameters tab, by id, not yet saved (decision 0082): what the Dataflow tab runs on. */
  drafts: Record<string, Draft>;
  /** An object's edits as they stand, or null once it's saved, discarded or closed. */
  setDraft: (id: string, draft: Draft | null) => void;
  /** Puts one tab beside another, its own half of the other's dock, or back in with it as a tab if it's beside already. */
  placeBeside: (id: PanelId, beside: PanelId) => void;
  /** Whether a tab is open in a group of its own beside another's, rather than a tab behind it. */
  isBeside: (id: PanelId, beside: PanelId) => boolean;
  /** A panel that does several things says which it's set to, so the ribbon lights that tool; null as it closes. */
  toolMode: (panel: PanelId, mode: string | null) => void;
  /** The tool panels showing now, each the tab in front of its dock: a tool asks in turn only while it's there (decision 0092). */
  panelsShown: PanelId[];
  /** What the tool in front works on: picked, its layer or on show (decision 0108), set at the foot of the view. */
  worksOn: WorksOn;
  setWorksOn: (worksOn: WorksOn) => void;
  /** Runs an engine command; reports the outcome on the status line. False if it failed. */
  run: (name: string, params: Record<string, unknown>) => Promise<boolean>;
  /** The same, handing back the run's record, or why it failed, for a panel to show. */
  runRecord: (name: string, params: Record<string, unknown>) => Promise<{ record?: RunRecord; summary?: ProjectSummary; error?: string }>;
  /** Takes a refusal off the status line, once what it was about has changed. */
  clearRefusal: () => void;
  /** Undoes back to where undo could take off `mark` runs (`undoMark`), showing the project after: a run of several steps taken back. */
  undoTo: (mark: number) => Promise<void>;
  /** Runs a workflow from a step (from 1), handing back its record, or why it couldn't start (decision 0065). */
  runWorkflow: (workflow: string, from: number, workflowCase?: string) => Promise<{ record?: WorkflowRecord; error?: string }>;
  /** Runs every case of a workflow, Base first, as one undo (decision 0066). */
  runAllCases: (workflow: string, from?: { case: string; step: number }) => Promise<{ records?: WorkflowRecord[]; error?: string }>;
  /** Adds waste allocation to a saved dataflow (Waste allocation plan, decision 7); the refusal, if any. */
  addWasteAllocation: (dataflow: string) => Promise<{ error?: string }>;
  /** Fills a table's washability from its seam model's yield and ash grids (0135); the refusal, if any. */
  addWashability: (table: string, grids: WashGrids) => Promise<{ error?: string }>;
  /** Puts a plant on a table that has washability (Plant step plan, 0135); the refusal, if any. */
  addPlant: (table: string, step: PlantStep) => Promise<{ error?: string }>;
  /** Captures runs from the run log as a new workflow, and opens the Workflow panel on it. */
  captureWorkflow: (name: string, runs: string[]) => Promise<{ record?: RunRecord; error?: string }>;
  /** The workflow and case the Workflow panel and the canvas show (decision 0067); a null id is the last one made. */
  workflowPick: { id: string | null; case: string };
  setWorkflowPick: (pick: { id: string | null; case: string }) => void;
  /**
   * The workflow the tool panels add steps to, their button reading Add to workflow; null when not adding. `at` is where
   * the next step goes (from 0), after the step a tool was dropped on in the canvas; the end when left out.
   */
  addingTo: AddingTo | null;
  setAddingTo: (workflow: AddingTo | null) => void;
  /** Adds a tool panel's command and settings to the workflow being added to, at `at` or as its last step; the next goes after it. */
  addStep: (command: string, params: Record<string, unknown>) => Promise<{ record?: RunRecord; error?: string }>;
  /** Each seam model the viewport shows, on the horizon it shows coloured by thickness. */
  seamViews: SeamShown[];
  /** A section is showing in place of the plan view. */
  sectionOpen: boolean;
  /** The open section's two plan points as it stands, stepped or not (mine grid), or null with none open. */
  sectionPlane: () => [[number, number], [number, number]] | null;
  /** A layer's own line weight in the section (px), or null for the defaults. Display only. */
  lineWeight: (layer: string) => number | null;
  setLineWeight: (layer: string, px: number | null) => void;
  /** Shows another horizon of a seam model, by its thickness or one of its grids. Display only: not a command, not undone. */
  showSeamHorizon: (id: string, horizon: string, variable?: string | null) => void;
  /**
   * Colours the blocks of a seam model's horizon on show by their value of the grid it's coloured by, on the grid's own
   * bands, to check them by eye against its contours (decision 0061); with null, by their layers again. Display only.
   */
  colourSeamBlocks: (seamView: SeamShown | null) => void;
  /** Which horizon's grid the blocks are coloured by, as `model#horizon#variable`, or null. */
  blocksColouredBy: string | null;
  /**
   * Colours the blocks by a reserves table's field (decision 0075, point 7): each solid its leaf's value, or its block's;
   * null puts them back. Replaces colouring by a seam grid, and the other way round.
   */
  colourBlocksByField: (field: FieldColour | null) => void;
  /** The reserves field the blocks are coloured by, with its bands and how many took a colour; or null. */
  fieldColoured: (FieldColour & { bands: Bands; count: number }) | null;
  /** Colours the blocks by a schedule's grouping, a colour a group (0122, D2c); null puts them back. Replaces the other
   * colourings of the blocks. */
  colourBlocksByGroup: (g: GroupColour | null) => void;
  /** The grouping the blocks are coloured by, and how many solids took a colour; or null. */
  groupColoured: (GroupColour & { solids: number }) | null;
  /** Readies a schedule's last run to play in the view (decision 0123); null stops it and puts the solids back as they were. */
  playSchedule: (schedule: string | null, of?: string | null) => Promise<string | null>;
  /** The schedule playing in the view, or null. */
  played: Played | null;
  /** The view itself, for the play bar to set the time each frame. */
  viewportNow: () => import('../viewport/Viewport').Viewport | null;
  /** Resolves once the view is drawn as the project is, every solid tile loaded. */
  viewSettled: () => Promise<unknown>;
  /** Shows the horizon an issue is on and flies the view to its worst node. */
  focusIssue: (id: string, horizon: string, issue: number) => void;
  /** Marks crossing sites (world coordinates) in the viewport, replacing any marked; [] clears them. */
  markCrossings: (sites: Vec3[]) => void;
  /** Flies the view to a point in world coordinates. */
  flyTo: (point: Vec3) => void;
  /** Frames a line (world coordinates) from the current direction. */
  frameLine: (points: Vec3[]) => void;
  /** Strings a click takes first where strings lie on each other (after the selected one): the lines on a step design's rows. */
  preferLines: (ids: string[]) => void;
  /** The next click in the viewport, snapped, in world coordinates. Null if it's cancelled with Esc. */
  pickPoint: (prompt: string) => Promise<Vec3 | null>;
  /** Two clicks in the viewport, with a line following the cursor from the first. Null if it's cancelled. */
  pickLine: (first: string, second: string) => Promise<[Vec3, Vec3] | null>;
  /**
   * Asks what to work on (decision 0092): picks as ever until a right click or `finishObjects` (true), or Esc (false).
   */
  pickObjects: (prompt: string) => Promise<boolean>;
  /** What's picked is all a tool asked for, as a right click. */
  finishObjects: () => void;
  /** Lets go whatever a tool is waiting on in the view. */
  cancelPicks: () => void;
  /**
   * Vertices picked in the view by Alt and a box on the strings picked (String tools plan, workstream 4), each string's
   * by number from 0, in order. Set elevation, Set grade and Drape act on them alone.
   */
  vertexPicks: Record<string, number[]>;
  /** Lets every vertex picked go. */
  letVerticesGo: () => void;
  /** Clicks in the viewport until Enter, with a line following the cursor. Null if it's cancelled. */
  pickString: (prompt: string) => Promise<Vec3[] | null>;
  /** In Draw string mode. */
  drawing: boolean;
  /** Adds a typed vertex while drawing (`E N [RL]` or `@distance<bearing [RL|grade%]`); an error to show, or null. */
  typeVertex: (text: string) => Promise<string | null>;
  /** The view's right-click menu (Filtering plan, L2), open where it was asked for; null when shut. */
  viewMenu: ViewMenuAt | null;
  closeViewMenu: () => void;
}

export const WorkspaceContext = createContext<Workspace | null>(null);

export function useWorkspace(): Workspace {
  const workspace = useContext(WorkspaceContext);
  if (!workspace) throw new Error('useWorkspace outside the workspace');
  return workspace;
}
