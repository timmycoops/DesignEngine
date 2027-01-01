// Typed wrappers around the Tauri commands in app/src-tauri/src/commands.rs, and decoding of the
// compact render buffers described in app/src-tauri/src/render.rs.
import { readRelease } from '@/panels/releaseSteps';
import type { GroundData } from '@/viewport/groundMath';
import type { WayOut } from '@/viewport/wayOutShape';
import { invoke } from '@tauri-apps/api/core';
import { type LogPart, LogStore, ProjectStore } from './projectStore';
import { running, waitingOn } from './running';
import type { LicenceStatus } from './licence';

export type Vec3 = [number, number, number];

interface ChunkMeta {
  vertex_start: number;
  vertex_count: number;
  index_start: number;
  index_count: number;
  min: Vec3;
  max: Vec3;
  /** The walls two solids share (decision 0097): drawn only when a solid of the tile is hidden or it's seen through. */
  shared?: boolean;
}

interface TileMeta {
  col: number;
  row: number;
  cols: number;
  rows: number;
  offset: number;
  nulls: boolean;
  triangles: number;
  min: Vec3;
  max: Vec3;
}

export interface MeshHeader {
  id: number;
  name: string;
  kind: 'triangulation' | 'grid';
  vertices: number;
  triangles: number;
  bounds_local?: { min: Vec3; max: Vec3 };
  timings: Record<string, number>;
  chunks?: ChunkMeta[];
  lattice?: { origin: [number, number]; cell_size: [number, number] };
  z?: { min: number; step: number; null: number };
  /** A second number per node to colour by (seam thickness); `flag` marks a node with an issue. */
  value?: { name: string; min: number; max: number; step: number; null: number; flag: number };
  tiles?: TileMeta[];
  /** A layer's solids: their ids, in the order each vertex numbers its solid (`ChunkGeometry.solids`). */
  solids?: string[];
}

/** One draw call's worth of geometry: f32 positions in scene-local coordinates, u16 indices. */
export interface ChunkGeometry {
  positions: Float32Array;
  indices: Uint16Array;
  min: Vec3;
  max: Vec3;
  /** Quantised values per vertex, when the buffer carries them (see `MeshHeader.value`). */
  values?: Uint16Array;
  /** A layer's solids: which solid each vertex is of, by its place in `MeshHeader.solids`. */
  solids?: Float32Array;
  /** The walls two solids share: inside while both are drawn (decision 0097). */
  shared?: boolean;
}

export interface DecodedMesh {
  header: MeshHeader;
  bytes: number;
  chunks: ChunkGeometry[];
}

/** Views over a render buffer (arrays first, then the JSON header, then its u32 length). */
export function decodeMesh(buffer: ArrayBuffer): DecodedMesh {
  const view = new DataView(buffer);
  const headerLength = view.getUint32(buffer.byteLength - 4, true);
  const headerStart = buffer.byteLength - 4 - headerLength;
  const header = JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, headerStart, headerLength))) as MeshHeader;
  const chunks = header.kind === 'grid' ? decodeGrid(buffer, header) : decodeTriangulation(buffer, header);
  return { header, bytes: buffer.byteLength, chunks };
}

/** Chunk views straight onto the buffer: no copying. */
function decodeTriangulation(buffer: ArrayBuffer, header: MeshHeader): ChunkGeometry[] {
  const chunks = header.chunks ?? [];
  const indexTotal = chunks.reduce((n, c) => n + c.index_count, 0);
  const positions = new Float32Array(buffer, 0, header.vertices * 3);
  const indices = new Uint16Array(buffer, header.vertices * 12, indexTotal);
  // A layer's solids: after the indices, padded to 4 bytes, the solid each vertex is of.
  const after = Math.ceil((header.vertices * 12 + indexTotal * 2) / 4) * 4;
  const solids = header.solids ? new Float32Array(buffer, after, header.vertices) : null;
  return chunks.map((c) => ({
    positions: positions.subarray(c.vertex_start * 3, (c.vertex_start + c.vertex_count) * 3),
    indices: indices.subarray(c.index_start, c.index_start + c.index_count),
    min: c.min,
    max: c.max,
    solids: solids?.subarray(c.vertex_start, c.vertex_start + c.vertex_count),
    shared: c.shared,
  }));
}

/**
 * Rebuilds grid tiles: x and y from the lattice, z from the quantised elevations, and triangles by
 * the same rule as zd_geom::triangulate_grid (cell corners SW, SE, NE, NW; two triangles for four
 * live corners, one for three). Tiles without nulls share one index array per tile size.
 */
function decodeGrid(buffer: ArrayBuffer, header: MeshHeader): ChunkGeometry[] {
  const { lattice, z: zq, tiles = [] } = header;
  if (!lattice || !zq) throw new Error('grid buffer without lattice');
  const z = new Uint16Array(buffer, 0, header.vertices);
  // Values follow the elevations in the same tile order; copied, because the buffer is released.
  const values = header.value ? new Uint16Array(buffer, header.vertices * 2, header.vertices) : null;
  const [ox, oy] = lattice.origin;
  const [dx, dy] = lattice.cell_size;
  const fullIndices = new Map<string, Uint16Array>();
  let triangles = 0;
  const chunks = tiles.map((t) => {
    const positions = new Float32Array(t.cols * t.rows * 3);
    for (let r = 0, i = 0; r < t.rows; r++) {
      const y = oy + (t.row + r) * dy;
      for (let c = 0; c < t.cols; c++, i++) {
        const q = z[t.offset + i];
        positions[3 * i] = ox + (t.col + c) * dx;
        positions[3 * i + 1] = y;
        positions[3 * i + 2] = q === zq.null ? 0 : zq.min + q * zq.step;
      }
    }
    let indices: Uint16Array;
    if (t.nulls) {
      indices = tileIndices(t.cols, t.rows, (i) => z[t.offset + i] !== zq.null);
    } else {
      const key = `${t.cols}x${t.rows}`;
      indices = fullIndices.get(key) ?? tileIndices(t.cols, t.rows, () => true);
      fullIndices.set(key, indices);
    }
    triangles += indices.length / 3;
    const tileValues = values?.slice(t.offset, t.offset + t.cols * t.rows);
    return { positions, indices, min: t.min, max: t.max, values: tileValues };
  });
  if (triangles !== header.triangles) {
    throw new Error(`grid decode made ${triangles} triangles but the engine made ${header.triangles}`);
  }
  return chunks;
}

function tileIndices(cols: number, rows: number, live: (node: number) => boolean): Uint16Array {
  const out = new Uint16Array((cols - 1) * (rows - 1) * 6);
  let n = 0;
  const ring = [0, 0, 0, 0];
  for (let r = 0; r < rows - 1; r++) {
    for (let c = 0; c < cols - 1; c++) {
      const sw = r * cols + c;
      let k = 0;
      for (const v of [sw, sw + 1, sw + cols + 1, sw + cols]) if (live(v)) ring[k++] = v;
      if (k >= 3) {
        out[n++] = ring[0];
        out[n++] = ring[1];
        out[n++] = ring[2];
      }
      if (k === 4) {
        out[n++] = ring[0];
        out[n++] = ring[2];
        out[n++] = ring[3];
      }
    }
  }
  return n === out.length ? out : out.slice(0, n);
}

// WebView2 delivers shared buffers as page events; match them to requests by handle.
interface SharedBufferEvent {
  getBuffer(): ArrayBuffer;
  additionalData: { handle?: number } | null;
}

interface WebView2Bridge {
  addEventListener(type: 'sharedbufferreceived', listener: (e: SharedBufferEvent) => void): void;
  releaseBuffer(buffer: ArrayBuffer): void;
}

const webview2 = (window as unknown as { chrome?: { webview?: WebView2Bridge } }).chrome?.webview;
const awaitingBuffers = new Map<number, (buffer: ArrayBuffer) => void>();
webview2?.addEventListener('sharedbufferreceived', (e) => {
  const handle = e.additionalData?.handle;
  const resolve = handle === undefined ? undefined : awaitingBuffers.get(handle);
  if (handle !== undefined && resolve) {
    awaitingBuffers.delete(handle);
    resolve(e.getBuffer());
  } else {
    webview2.releaseBuffer(e.getBuffer());
  }
});

export type Transport = 'shared' | 'ipc';
export const defaultTransport: Transport = webview2 ? 'shared' : 'ipc';

export interface FetchedBuffer {
  buffer: ArrayBuffer;
  transport: Transport;
  /** Frees a shared buffer's memory; call once nothing views the buffer. No-op for IPC. */
  release: () => void;
}

export async function fetchMesh(handle: number, transport: Transport = defaultTransport): Promise<FetchedBuffer> {
  if (transport === 'shared') {
    if (!webview2) throw new Error('shared buffers need WebView2');
    const received = new Promise<ArrayBuffer>((resolve) => awaitingBuffers.set(handle, resolve));
    await invoke<void>('fetch_mesh_shared', { handle });
    const buffer = await received;
    return { buffer, transport, release: () => webview2.releaseBuffer(buffer) };
  }
  const buffer = await invoke<ArrayBuffer>('fetch_mesh_ipc', { handle });
  return { buffer, transport, release: () => {} };
}

export interface StagedMesh {
  handle: number;
  name: string;
  kind: 'triangulation' | 'grid';
  triangles: number;
  bytes: number;
  log: string;
  timings: Record<string, number>;
}

/** Encodes a drawn object's geometry for fetching. */
export const stageObject = (id: string) => invoke<StagedMesh>('stage_object', { id });
export const stageLayerSolids = (layer: string, tile: [number, number]) => invoke<StagedMesh>('stage_layer_solids', { layer, tile });
/** The coarser versions of a drawn surface's chunks, made after it's drawn (decision 0097); decode with `decodeLevels`. */
export const stageLevels = (id: string) => invoke<StagedLevels>('stage_levels', { id });
/** The coarser versions of a tile of a layer's solids, block walls kept as they are (decision 0097, workstream 4). */
export const stageLayerLevels = (layer: string, tile: [number, number]) => invoke<StagedLevels>('stage_layer_levels', { layer, tile });
export type StagedLevels = Omit<StagedMesh, 'kind'> & { kind: 'levels' };
/** The selected solids on show as one mesh, to light up over their layers'. */
/** The box round these objects together, world coordinates, for zoom to selection; null if none has a place. */
export const objectsBounds = (objects: string[]) => invoke<[Vec3, Vec3] | null>('objects_bounds', { objects });
/** The solids among these holding less than `volume` m³, in the order given: small pieces to look at and delete by hand. */
export const solidsUnder = (objects: string[], volume: number) => invoke<string[]>('solids_under', { objects, volume });
/** What the solids among these hold (m³): how many, their total, and the first `most` one by one, null for anything that's no solid. */
export const solidVolumes = (objects: string[], most: number) => invoke<{ solids: number; total: number; each: (number | null)[] }>('solid_volumes', { objects, most });
/** What slicing these solids by these faces would refuse, found before the cut: a warning for each face that doesn't pass right through a solid. */
export const checkSlice = (solids: string[], faces: string[]) => invoke<Note[]>('check_slice', { solids, faces });
/** What cutting these solids by these block polygons would refuse, found before the cut: a warning for each part of a solid outside them all. */
export const checkCutByPolygons = (solids: string[], polygons: string[]) => invoke<Note[]>('check_cut_by_polygons', { solids, polygons });
/** What cutting these solids by a seam model would refuse, found before the cut: a warning for each part of a solid past the edge of its grids or over a hole in them. */
export const checkCutBySeams = (solids: string[], model: string) => invoke<Note[]>('check_cut_by_seams', { solids, model });
/**
 * Everything on show lying wholly inside a box on the viewport: the camera's view-projection matrix in the scene's
 * local frame (column-major) and the box's corners in normalised device coordinates.
 */
export const objectsInBox = (matrix: number[], min: [number, number], max: [number, number]) => invoke<string[]>('objects_in_box', { matrix, min, max, ...playHours() });

export type SectionKind = 'surface' | 'solid' | 'seam' | 'string' | 'selected';

/** Where a section cuts one layer's objects of one kind. */
export interface SectionGroup {
  layer: string;
  kind: SectionKind;
  /** The surface or seam model the lines belong to, or the selected object. */
  object: string | null;
  /** The colour the view has these solids in by a legend; null is their layer's, and for anything else. */
  colour: Rgb | null;
  /** A seam horizon's material in lower case; empty for anything else. */
  material: string;
  segments: number;
  /** What its closed loops fill, and the loops that could not be filled. */
  triangles: number;
  unfilled: number;
}

export interface SectionLines {
  groups: SectionGroup[];
  /** Six floats a segment, scene-local, group after group. */
  positions: Float32Array;
  /** Nine floats a triangle, scene-local, group after group. */
  fills: Float32Array;
  /** Distance along the section and RLs of everything cut (m). */
  bounds: { along: [number, number]; rl: [number, number] } | null;
  ms: number;
}

/** The section through two plan points (mine grid): lines and fills as `f32`, then a JSON header and its length. */
export async function sectionLines(a: [number, number], b: [number, number], width: number, fill: boolean, coloured: boolean, selected: string | null): Promise<SectionLines> {
  const buffer = await invoke<ArrayBuffer>('section_lines', { a, b, width, fill, coloured, selected });
  const length = new DataView(buffer).getUint32(buffer.byteLength - 4, true);
  const start = buffer.byteLength - 4 - length;
  const header = JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, start, length)));
  const floats = new Float32Array(buffer, 0, start / 4);
  const lineFloats = (header.groups as SectionGroup[]).reduce((sum, group) => sum + group.segments * 6, 0);
  return { ...header, positions: floats.subarray(0, lineFloats), fills: floats.subarray(lineFloats) };
}

export const prepareSynthetic = (cells: number, kind: 'triangulation' | 'grid') =>
  invoke<StagedMesh>('prepare_synthetic', { cells, kind });

// The project, as the engine session holds it (app/src-tauri/src/commands.rs).

export interface Layer {
  id: string;
  name: string;
  colour: [number, number, number];
  visible: boolean;
}

export type ObjectKind = 'string' | 'surface' | 'solid' | 'grid' | 'seam_model' | 'face_design' | 'workflow' | 'parameter_table' | 'dataflow' | 'table' | 'script' | 'schedule';

export interface ObjectSummary {
  id: string;
  revision: number;
  name: string;
  /** The layer's id (see `Layer.id`), not its name. */
  layer: string;
  kind: ObjectKind;
  /**
   * The attributes the app reads by name (`ROW_ATTRIBUTES` in changes.rs, and the `road_top` ones), not all of them:
   * `objectDetails` and `objectsAttributes` have the rest.
   */
  attributes: Record<string, boolean | number | string>;
  /** Drawn as a surface: surfaces, solids and elevation grids. */
  drawn: boolean;
  /** Hidden on its own: not drawn, snapped to or cut by a section. */
  hidden: boolean;
  /** Left out by a layer's filter (decision 0088): drawn, snapped to and cut as hidden, but not hidden on its own. */
  filtered: boolean;
  /** On a row the colours' legend hides (decision 0140): not drawn, snapped to or cut, but not hidden on its own. */
  off_legend?: boolean;
  /** Changes only when the geometry does. */
  geometry_key: string;
  /** String vertices, offset from the scene origin. Strings only: other rows leave it out. */
  vertices_local?: Vec3[] | null;
  closed?: boolean | null;
  /** The table holding the Objects table's calculated columns (Table setup plan, decision 9): never listed as a table. */
  objects_own?: boolean;
  /** A table's own layer's id (decision 0110): the solids it took in, the only ones it reads. Tables only. */
  own_layer?: string;
  /** The revision a table's values have stood since, where only new formulas have been put on it since (0152). */
  unchanged_since?: number;
}

export interface ProjectSummary {
  path: string | null;
  can_undo: boolean;
  can_redo: boolean;
  origin: Vec3 | null;
  layers: Layer[];
  objects: ObjectSummary[];
  /** The layers holding solids, each drawn as one mesh. */
  solid_layers: SolidLayer[];
  /** How objects and layers look. */
  display: Display;
  /** Who else had the project file open when it was opened: a save to it is refused. */
  locked_by: string | null;
  /** The run log as it stands: which session's, and how many entries. */
  log: LogMark;
}

export interface LogMark {
  session: number;
  len: number;
}

/**
 * What the shell sends after a change (`changes.rs`): the objects added or changed and those gone since what it sent as
 * `base`, or the whole project when `base` is null. `ProjectStore` takes it and gives back the whole project.
 */
export interface ProjectChanges extends Omit<ProjectSummary, 'objects'> {
  base: number | null;
  epoch: number;
  objects: ObjectSummary[];
  removed: string[];
  /** Every object's id in order, when it isn't what was held, less what's gone, with the new at the end. */
  order: string[] | null;
}

/** In bands by RL, or one colour, the layer's. */
export type Colouring = 'by_rl' | 'layer';

/** How one object looks: colour and how see-through it is (1 is solid). */
export interface Look {
  colouring: Colouring;
  opacity: number;
}

/** The bands of colour by RL. */
export interface Contours {
  /** Metres between band edges; null picks one from the RL range. */
  interval: number | null;
  /** Thin lines at the band edges: off unless turned on. */
  edge_lines: boolean;
  /** One colour range across everything on show, rather than each object's own. */
  shared: boolean;
}

/** Display state saved with the project: only looks that differ from the default are listed. */
export interface Display {
  objects?: Record<string, Look>;
  /** A layer's opacity, which multiplies its objects'. */
  layers?: Record<string, number>;
  contours: Contours;
  /** A layer's filter by attributes and measures, by layer id (decision 0088): what doesn't fit isn't drawn. */
  filters?: Record<string, Record<string, string>>;
  /** A reserves table's leaves filter carried to the view (decision 0090). */
  reserves?: ReservesFilter;
  /** The side whose list of what's on show is live (0123, SS5); `design` when left out. */
  front?: string;
  /** What the solids are coloured by, their legends and the saved looks (decision 0140). */
  colours?: Colours;
}

/** A colour as sRGB bytes. */
export type Rgb = [number, number, number];
export type Material = 'coal' | 'waste';
export type RunField = 'digger' | 'truck_fleet' | 'date_dug' | 'date_started' | 'period' | 'process' | 'state' | 'went_to' | 'came_from' | 'rate' | 'rate_share' | 'cycle_time' | 'cycle_from' | 'trucks_wanted' | 'truck_wait' | 'tip_wait' | 'cost_bcm' | 'cost_tonne' | 'ratio_left';

/** Where a colouring reads each solid's value (`colours.rs`): on the solid, a table's field, a run, or a grouping. */
export type ColourBy =
  | { from: 'solid'; name: string }
  | { from: 'field'; table: string; column: string; block?: boolean }
  /** `date` is for the strip ratio left: a day is its end, `2027-03-31`, or a time on it; none, before anything is dug. */
  | { from: 'run'; schedule: string; what: RunField; level?: string; date?: string }
  | { from: 'grouping'; schedule: string; name: string };

/** One line of what's coloured by what; the nearest a solid counts. No `on`, every solid; no `by`, its layer's colour. */
export interface ColourRule {
  on?: string | null;
  material?: Material | null;
  by?: ColourBy | null;
}

export type ColourRamp = 'spectral' | 'batlow' | 'turbo' | 'terrain';
export type DateStep = 'month' | 'quarter' | 'half_year' | 'year';

/** A field's legend, one for the whole project: what a planner chose, and the colour each word was first given. */
export interface FieldLegend {
  field: string;
  read_as?: 'words' | 'numbers' | null;
  words?: Record<string, Rgb>;
  cuts?: number[];
  /** A band's own colour, by its place from the lowest. */
  bands?: Record<string, Rgb>;
  ramp?: ColourRamp;
  reversed?: boolean;
  dates?: DateStep | null;
  no_value?: Rgb | null;
}

export type RowKey = { word: string } | { from: number } | 'under' | 'no_value';
/** A legend's row hidden; a blank field is the solids in their layer's colour. */
export interface HiddenRow {
  field: string;
  row: RowKey;
}
export interface ColourLook {
  name: string;
  rules?: ColourRule[];
  hidden?: HiddenRow[];
}
export interface Colours {
  rules?: ColourRule[];
  hidden?: HiddenRow[];
  legends?: FieldLegend[];
  looks?: ColourLook[];
}

/** A reserves table's filter in the view (decision 0090): the solids on its leaves `when` leaves out, and with `coal_only` its waste, aren't drawn. */
export interface ReservesFilter {
  table: string;
  when?: Record<string, string>;
  coal_only?: boolean;
}

/** Not drawn, snapped to or cut by a section: hidden on its own, left out by a layer's filter, or on a legend's hidden row. */
export const concealed = (o: { hidden: boolean; filtered?: boolean; off_legend?: boolean }) => o.hidden || !!o.filtered || !!o.off_legend;

export const DEFAULT_LOOK: Look = { colouring: 'by_rl', opacity: 1 };
export const lookOf = (display: Display | undefined, id: string): Look => display?.objects?.[id] ?? DEFAULT_LOOK;
export const layerOpacityOf = (display: Display | undefined, id: string): number => display?.layers?.[id] ?? 1;

/** `display` with these objects' looks changed as the engine changes them (null leaves that part), for showing at once. */
export function withLooks(display: Display, ids: string[], colouring: Colouring | null, opacity: number | null): Display {
  const objects = { ...display.objects };
  for (const id of ids) {
    const was = objects[id] ?? DEFAULT_LOOK;
    const look = { colouring: colouring ?? was.colouring, opacity: opacity === null ? was.opacity : Math.min(Math.max(opacity, 0), 1) };
    if (look.colouring === DEFAULT_LOOK.colouring && look.opacity === DEFAULT_LOOK.opacity) delete objects[id];
    else objects[id] = look;
  }
  return { ...display, objects };
}

/** `display` with a layer's opacity changed, for showing at once. */
export function withLayerOpacity(display: Display, layer: string, opacity: number): Display {
  const layers = { ...display.layers };
  if (opacity >= 1) delete layers[layer];
  else layers[layer] = Math.max(opacity, 0);
  return { ...display, layers };
}

/** A layer's solids as the viewport draws them. */
/** A tile of a layer's solids, drawn as one mesh (decision 0060, workstream 4). */
export interface SolidLayer {
  layer: string;
  /** Column and row of the 1,000 m square holding the middle of each solid's plan. */
  tile: [number, number];
  /** Changes only when the geometry of a solid in the tile does, or one comes or goes. */
  key: string;
}

export interface RunRecord {
  run: string;
  command: string;
  params: unknown;
  inputs: { id: string; revision: number }[];
  outputs: { id: string; revision: number; change: 'created' | 'revised' | 'deleted'; name: string }[];
  layers_created: string[];
  started_unix_ms: number;
  duration_ms: number;
  /** What the run reported, each line a note (decision 0059). */
  notes: Note[];
  /** The notes' sentences, in order. */
  messages: string[];
  status: 'ok' | { failed: string };
  /** The kind of refusal, such as `refused.invalid`, when the run was refused. */
  refused?: string;
}

/** How much a note matters. */
export type Severity = 'info' | 'warning' | 'blocking';

/** Where a note is, in mine grid coordinates. */
export type Place =
  | { kind: 'point'; at: [number, number, number] }
  | { kind: 'plan'; at: [number, number] }
  | { kind: 'stretch'; from: [number, number, number]; to: [number, number, number] };

/** One line of what a run reports: its severity, a fixed code for what happened, the sentence, and where. */
export interface Note {
  severity: Severity;
  /** A fixed name, such as `wall.no_height`; none for a line not yet given one. */
  code?: string;
  text: string;
  /** The object it's about. */
  object?: string;
  place?: Place;
  value?: { value: number; unit: string };
}

export interface RunReply {
  record: RunRecord;
  summary: ProjectSummary;
}

export interface SaveReply {
  /** The `.zdp` file written: a project opened from an older `.zdproj` folder saves beside it. */
  path: string;
  /** Nothing had changed since the last save, so nothing was written. */
  unchanged: boolean;
  entries: number;
  /** Entries encoded this time; the rest were kept from the last save. */
  encoded: number;
  /** The file's size. */
  bytes: number;
  ms: number;
}

const held = new ProjectStore();

/** The project after a reply's changes, asking for the whole of it if they don't follow on from what the app holds. */
async function summaryAfter(changes: ProjectChanges): Promise<ProjectSummary> {
  return held.take(changes) ?? held.take(await invoke<ProjectChanges>('project_summary'))!;
}

/** The whole project, sent whole. */
export const projectSummary = async () => held.take(await invoke<ProjectChanges>('project_summary'))!;

/** Runs an engine command by name; rejects with the error text if the command fails. */
/**
 * One run at a time (decision 0060): it reads the project off the shell's lock, so the view answers while it goes, and
 * while it goes nothing else may change the project. The shell refuses that too; this says so before asking.
 */
export const runCommand = async (name: string, params: Record<string, unknown>): Promise<RunReply> => {
  if (!running.start(name, performance.now())) throw new Error(waitingOn() ?? 'Waiting on a run');
  try {
    const reply = await invoke<{ record: RunRecord; changes: ProjectChanges }>('run_command', { name, params });
    return { record: reply.record, summary: await summaryAfter(reply.changes) };
  } finally {
    running.end();
  }
};

/** A workflow run's record and the project after it (decision 0065). */
export interface WorkflowReply {
  record: WorkflowRecord;
  summary: ProjectSummary;
}

/**
 * Runs a workflow from step `from` (from 1) to its end, a pause or the first refusal; one undo. One run at a time, as
 * any command: the status line names each step's command as it goes, and Cancel stops it.
 */
export const runWorkflow = async (workflow: string, from: number, workflowCase = 'Base'): Promise<WorkflowReply> => {
  if (!running.start('workflow', performance.now())) throw new Error(waitingOn() ?? 'Waiting on a run');
  try {
    const reply = await invoke<{ record: WorkflowRecord; changes: ProjectChanges }>('run_workflow', { workflow, from, case: workflowCase });
    return { record: reply.record, summary: await summaryAfter(reply.changes) };
  } finally {
    running.end();
  }
};

/** Adds waste allocation to a dataflow (Waste allocation plan, decision 7): its tables, fields, steps and checks. */
export const addWasteAllocation = async (dataflow: string): Promise<ProjectSummary> => {
  if (!running.start('add waste allocation', performance.now())) throw new Error(waitingOn() ?? 'Waiting on a run');
  try {
    return await summaryAfter(await invoke<ProjectChanges>('add_waste_allocation', { dataflow }));
  } finally {
    running.end();
  }
};

/** A plant put on a table (Plant step plan, 0135): the densities it can be set to, the washability it washes, the coal it's fed. */
export interface PlantStep {
  name: string;
  densities: number[];
  wash: string;
  feed: string;
  clean: string;
}

/** Puts a plant on a table: its numbers and its formula, after its steps, one undo; Run works its yields out. */
export const addPlant = async (table: string, step: PlantStep): Promise<ProjectSummary> => {
  if (!running.start('add a plant', performance.now())) throw new Error(waitingOn() ?? 'Waiting on a run');
  try {
    return await summaryAfter(await invoke<ProjectChanges>('add_plant', { table, step }));
  } finally {
    running.end();
  }
};

/** A plant on a table: its step's dataflow, its numbers and the densities it can be set to. */
export interface PlantOn {
  name: string;
  dataflow: string;
  numbers: string | null;
  densities: number[];
}

/** The plants on a table, in its steps' order. */
export const tablePlants = (table: string) => invoke<PlantOn[]>('table_plants', { table });

/** What a plant makes of the coal under a node, a density at a time, beside a perfect cut of the same coal. */
export interface PlantMade {
  plant: PlantOn;
  /** Records with ROM coal, and its air-dried tonnes; those given no yield. */
  records: number;
  rom: number;
  without: number;
  without_tonnes: number;
  /** Records with no dilution of their own, the plant's used. */
  undiluted: number;
  /** Whether the table has been run with it, and the densities put on since. */
  ran: boolean;
  waiting: number[];
  at: {
    density: number;
    /** The lightest and densest it cuts at, as seams' numbers differ; the records whose cut a limit holds. */
    cuts: [number, number] | null;
    held: number;
    yield: number | null;
    ash: number | null;
    product: number | null;
    product_ar: number | null;
    rejects: number | null;
    near_gravity: number | null;
    /** How much of each of `fractions` the coarse circuit keeps, %. */
    kept: (number | null)[];
  }[];
  perfect: { density: number; yield: number; ash: number }[];
  /** Each density fraction's share of the feed, %, the stone with the sinks. */
  fractions: { label: string; share: number }[];
  /** Why there's no perfect cut beside it, where its formula was changed past following. */
  said: string | null;
}

export const plantMade = (table: string, dataflow: string, node: string[], when: Record<string, string>) => invoke<PlantMade>('plant_made', { table, dataflow, node, when });

/** Where a table's washability comes from (0135): a yield and an ash grid a cut, cumulative floats, and the raw ash's. */
export interface WashGrids {
  cuts: { density: number; yield: string; ash: string }[];
  raw_ash: string;
}

/** Fills a table's fraction set from its seam model's grids: its dataflows, set, weights and step, one undo; Run fills it. */
export const addWashability = async (table: string, grids: WashGrids): Promise<ProjectSummary> => {
  if (!running.start('add washability', performance.now())) throw new Error(waitingOn() ?? 'Waiting on a run');
  try {
    return await summaryAfter(await invoke<ProjectChanges>('add_washability', { table, grids }));
  } finally {
    running.end();
  }
};

/** Every case of a workflow, Base first, as one undo; `from` carries on after a pause: that case from that step, then the rest. */
export const runAllCases = async (workflow: string, from?: { case: string; step: number }): Promise<{ records: WorkflowRecord[]; summary: ProjectSummary }> => {
  if (!running.start('workflow', performance.now())) throw new Error(waitingOn() ?? 'Waiting on a run');
  try {
    const reply = await invoke<{ records: WorkflowRecord[]; changes: ProjectChanges }>('run_all_cases', { workflow, from: from ?? null });
    return { records: reply.records, summary: await summaryAfter(reply.changes) };
  } finally {
    running.end();
  }
};

/** Captures runs from the run log as a new workflow, each object id a rule; saved by a `workflow.save` run. */
export const captureWorkflow = async (name: string, runs: string[]): Promise<RunReply> => {
  idle();
  const reply = await invoke<{ record: RunRecord; changes: ProjectChanges }>('capture_workflow', { name, runs });
  return { record: reply.record, summary: await summaryAfter(reply.changes) };
};

/** Adds a tool panel's command and settings to a workflow as its last step, its objects turned into rules. */
export const addWorkflowStep = async (workflow: string, command: string, params: Record<string, unknown>, note?: string, at?: number): Promise<RunReply> => {
  idle();
  const reply = await invoke<{ record: RunRecord; changes: ProjectChanges }>('add_workflow_step', { workflow, at: at ?? null, command, params, note: note ?? null });
  return { record: reply.record, summary: await summaryAfter(reply.changes) };
};

/** A report, a workflow's (decision 0068) or a table's (0117), an HTML page in the reports folder beside the project. */
export interface ReportFile {
  path: string;
  name: string;
  modified_unix_ms: number;
}

/** Writes a workflow's report, every case from its latest run, and opens it in the browser. */
export const writeWorkflowReport = (workflow: string): Promise<ReportFile> =>
  invoke<ReportFile>('write_workflow_report', { workflow, utcOffsetMinutes: -new Date().getTimezoneOffset() });

/** The reports written for a workflow, newest first; none while the project isn't saved. */
export const workflowReports = (workflow: string): Promise<ReportFile[]> => invoke<ReportFile[]>('workflow_reports', { workflow });

/** Writes a table's own report (decision 0117, workstream 3c) and opens it in the browser. */
export const writeTableReport = (table: string): Promise<ReportFile> =>
  invoke<ReportFile>('write_table_report', { table, utcOffsetMinutes: -new Date().getTimezoneOffset() });

/** The reports written for a table, newest first; none while the project isn't saved. */
export const tableReports = (table: string): Promise<ReportFile[]> => invoke<ReportFile[]>('table_reports', { table });

/** Opens a report in the browser, or a workbook in Excel. */
export const openReport = (path: string): Promise<void> => invoke<void>('open_report', { path });

/** Throws, saying what it's waiting on, while a run goes: a change to the project waits until it ends. */
function idle() {
  const waiting = waitingOn();
  if (waiting) throw new Error(waiting);
}

/** How far the run going has got, if one is. */
export interface RunProgress {
  command: string;
  seconds: number;
  done: number;
  /** 0 until the run says what it's counting. */
  total: number;
  of: string;
  cancelled: boolean;
}

export const runProgress = () => invoke<RunProgress | null>('run_progress');
/** Asks the run going to stop at the next solid, strip or file; it applies nothing. */
export const cancelRun = () => invoke<boolean>('cancel_run');

export const undo = async () => (idle(), summaryAfter(await invoke<ProjectChanges>('undo')));
export const redo = async () => (idle(), summaryAfter(await invoke<ProjectChanges>('redo')));
/** How many runs undo can take off now: where several runs the app makes as one start (decision 0116). */
export const undoMark = () => invoke<number>('undo_mark');
/** The runs since `since` made one undo step under `run` (decision 0116). */
export const joinRuns = (since: number, run: string) => invoke<number>('join_runs', { since, run });
export const newProject = async () => (idle(), summaryAfter(await invoke<ProjectChanges>('new_project')));
export const openProject = async (path: string) => (idle(), summaryAfter(await invoke<ProjectChanges>('open_project', { path })));

/** Every attribute of each object, in the order given (a row carries only those the app reads by name). */
export const objectsAttributes = (objects: string[]) => invoke<Record<string, boolean | number | string>[]>('objects_attributes', { objects });

/** Each solid's own volume and every attribute, in the order asked, for the block table; null volume if it's gone. */
export const solidsTable = (objects: string[]) => invoke<{ volume: number | null; attributes: Record<string, boolean | number | string> }[]>('solids_table', { objects });

/** What a weighted field is weighted by (Table model, Nodes and fields plan, decision 4): a field that adds up, times a
 * factor on each node where one is named (volume × rd is tonnes). */
export interface WeightBy {
  field: string;
  times?: string;
}

/** How a table's field splits and adds (Nodes and fields plan, decision 3): one rule a field, written or calculated. */
export type FieldRule =
  | { by: 'sum' }
  | ({ by: 'weighted_by' } & WeightBy)
  | { by: 'same'; total?: 'largest' | 'smallest' | 'words' | 'last' | 'nothing' }
  | { by: 'ratio'; of: string; per: string }
  | { by: 'from_inputs' }
  | ({ by: 'approximate' } & WeightBy)
  | { by: 'block'; total: BlockTotal };

/** How a block's own measure totals over blocks (decision 0129): a thickness stacked down a block and averaged over
 * blocks by area, an area a block's footprint added over blocks, a length a block's own, a width or a dip a block's
 * own averaged by area. */
export type BlockTotal = 'stacked' | 'footprint' | 'own' | 'by_area';

/** The basis a tonnage or quality is on (decision 5). */
export type Basis = 'in_situ' | 'air_dried' | 'as_received' | 'dry';

/** A column of a grid (Tables and scripts plan, decision 1): its full name, last part, folders, unit, rule and basis. */
export interface GridColumn {
  name: string;
  label: string;
  folders: string[];
  unit: string;
  text: boolean;
  rule: FieldRule | null;
  basis?: Basis | null;
  /** Written by a run, from its input (source), entered by a person, or calculated: only an entered column's cells are
   * typed in (decision 2). */
  kind: 'written' | 'source' | 'entered' | 'calculated';
  /** A calculated column's script and rule, for its editor (decision 6). */
  calculated?: CalculatedColumn;
}


/** A column worked out from each row by a formula, `def formula(row, p): row.name = …`, kept as its script. */
export interface CalculatedColumn {
  name: string;
  unit?: string;
  script: string;
  /** Whether it gives words (a stage, a date) rather than a number (decision 0150). */
  words?: boolean;
  /** How it adds up over a group (decision 6, the Nodes and fields plan's one rule): worked out again from the group's
   * own inputs, or its rows' values by a rule. */
  rule: FieldRule;
  /** Whether it's one of the table's measures (decision 0156): a number written once, worked on the totals of whatever it's
   * shown for, that the Schedule pages, the cases and the report read from here. */
  measure?: boolean;
  /** The parameter tables its `p` reads, by id, in order. */
  parameters?: string[];
}

/** A calculated column checked against its table: each problem on its line as typed, the names it may use (no values),
 * those of them that are formulas, and whether it gives words, found by trying it (null where it gave nothing). */
export interface CalcCheck {
  problems: { message: string; line: number | null }[];
  names: { fields: [string, string][]; labels: string[]; parameters: [string, string, boolean][]; calculated: string[] };
  gives_words: boolean | null;
}

/** What a formula is traced on: a row of its table, or a group of the grid as it's shown (decision 0150). */
export type TraceOn = ({ row: number } | { when: Record<string, string>; group: string[]; path: string[] }) & { dug?: { by: ByPeriod; period: string } };

/** `object` null: the Objects table (Table setup plan, decision 9). `replaces`: the name it had before this edit. */
export const calcCheck = (object: string | null, column: CalculatedColumn, replaces: string | null = null) => invoke<CalcCheck>('calc_check', { object, column, replaces });
/** A calculated column traced on one row of its table, or a group of them, line by line; nothing kept. On the Objects
 * table (`object` null), traced on `solid`'s row. */
export const calcTrace = (object: string | null, column: CalculatedColumn, on: TraceOn, label: string, solid: string | null = null, replaces: string | null = null) =>
  invoke<FormulaTrace>('calc_trace', { object, column, replaces, on, label, solid });
/** The parameter tables a reserves table's dataflow reads, by id and name. */
export const calcParameters = (object: string | null) => invoke<[string, string][]>('calc_parameters', { object });

/** A scenario a formula may read the last run of (decision 0152): which run it is, null where it hasn't been run, and
 * its processes, each with what it's measured in. */
export interface ScenarioToRead {
  id: string;
  name: string;
  run: number | null;
  processes: [string, string][];
  /** The table it schedules, and its last run's output. */
  table: string | null;
  output: string | null;
}
/** A table's rows split by when a scenario's last run dug them (decision 0153). */
export interface ByPeriod {
  scenario: string;
  every: 'month' | 'quarter' | 'year';
}
export const scenariosToRead = () => invoke<ScenarioToRead[]>('scenarios_to_read');

/** A script of the project as edited, checked as a library against the others (decision 9): its problems, each on its line. */
export const scriptCheck = (name: string, source: string, script: string | null) => invoke<{ message: string; line: number | null }[]>('script_check', { name, source, script });

/** One row of a grid: the total, a group's subtotal, or a leaf (a row of the table). */
export interface GridRow {
  kind: 'total' | 'group' | 'leaf';
  path: string[];
  label: string;
  depth: number;
  leaves: number;
  open: boolean;
  row: number | null;
  /** A leaf's words for the table's levels, top down. */
  words: string[] | null;
  cells: (number | string | null)[];
}

/** A table as a grid: the columns shown, every column, what it can be grouped by, and its rows. */
export interface Grid {
  columns: GridColumn[];
  every: GridColumn[];
  groups: string[];
  levels: string[];
  rows: GridRow[];
  /** What its outermost groups are, where it's split by when its rows were dug: `Month`. A row dug over two of them is a leaf in each. */
  period?: string;
  leaves: number;
  /** Leaf rows left out past the limit. */
  cut: number;
  /** What working out its calculated columns said: a formula that doesn't compile, rows it stopped on. */
  said: string[];
}

export type GridSource = { of: 'table'; table: string } | { of: 'objects'; objects: string[]; density: string | null };

export interface GridAsk {
  when?: Record<string, string>;
  group?: string[];
  open?: string[][];
  columns?: string[];
  sort?: { column: string; descending: boolean } | null;
  limit?: number;
  by?: ByPeriod | null;
}

/** What a reserves table was made from that has changed since its run (Tables and scripts plan, decision 4). */
export interface ChangedSince {
  blocks: number;
  others: string[];
  gone: number;
  /** Row dataflows put on its steps since, by name, which haven't run. */
  not_run: string[];
}

export const reservesChanged = (object: string) => invoke<ChangedSince>('reserves_changed', { object });

/** What a CSV updates (Tables and scripts plan, decision 5): objects' attributes, or a table's entered columns. */
export type RecordsTarget = { of: 'objects'; objects: string[] } | { of: 'table'; table: string };

export interface UpdateRecordsParams {
  target: RecordsTarget;
  csv: string;
  key: string[];
  mode: 'update' | 'replace';
  /** The file's records the table hasn't become new rows (a table whose rows are its own). */
  add?: boolean;
  /** Rows the file hasn't taken out: every one, or those whose `within` column holds a word the file names. */
  remove?: null | 'all' | { within: string };
}

/** What a CSV matches and would change, before anything is written. */
export interface RecordsReport {
  columns: string[];
  rows: number;
  matched: number;
  targets: number;
  file_only: string[];
  file_only_count: number;
  target_only: number;
  changes: { record: string; column: string; old: string | null; new: string | null }[];
  changed: number;
  added: number;
  removed: number;
  refused: string[];
}

export const recordsPreview = (params: UpdateRecordsParams) => invoke<RecordsReport>('records_preview', { params });

/** What a CSV's column becomes (decision 0124): a level, a field (its name with folders, unit, rule, words), the row's name, or left out. */
export type ColumnAs =
  | { as: 'level'; level: string }
  | { as: 'field'; name: string; unit?: string; rule?: FieldRule | null; words?: boolean }
  | { as: 'row_name' }
  | { as: 'leave_out' };

/** How a CSV is read into a table (decision 0124): a column each, the levels top down, a word for a level the file hasn't got. */
export interface CsvMapping {
  columns: ({ column: string } & ColumnAs)[];
  levels?: string[];
  words?: Record<string, string>;
}

/** A column of the file as the mapping step shows it: what it holds, its guess and why, and what the mapping makes it. */
export interface CsvColumnSeen {
  column: string;
  unit: string;
  numbers: boolean;
  filled: number;
  different: number;
  first: string[];
  guess: ColumnAs;
  reason: string;
  becomes: ColumnAs;
  by_you: boolean;
}

/** What fills a level: a column of the file, or one word for every row. */
export type CsvFilled = { by: 'column'; column: string } | { by: 'word'; word: string };

/** A level of the chain: what fills it, whether it's new to the table, its nodes, its rows without a word. */
export interface CsvChainLevel {
  level: string;
  filled_by: CsvFilled | null;
  new: boolean;
  nodes: number;
  without: number;
}

/** What reading a CSV through a mapping would do (decision 0124, decision 7), nothing written. */
export interface CsvPreview {
  rows: number;
  mapping: CsvMapping;
  columns: CsvColumnSeen[];
  levels: CsvChainLevel[];
  leaves: number;
  checks: { stops: boolean; words: string }[];
  tree: { depth: number; word: string; rows: number; total: number | null }[];
  more_nodes: number;
  total_of: [string, string] | null;
  headers: string[];
  first_rows: (string | null)[][];
}

/** The preview of a file about to be added (`path`; with no table, into a new one) or of the table's CSV input `at` read again, through `mapping` (else the kept one, else the guess). */
export const tableCsvPreview = (table: string | null, source: { path: string } | { at: number }, mapping: CsvMapping | null) =>
  invoke<CsvPreview>('table_csv_preview', { table, path: 'path' in source ? source.path : null, at: 'at' in source ? source.at : null, mapping });

/** A schedule's part as its setup page names it: which table, or none, or one since deleted, by its last name (0120, workstream 2). */
export interface SetupPartView {
  part: 'table' | 'dumps' | 'processes' | 'equipment' | 'rates' | 'paths' | 'calendars' | 'downtime' | 'dependencies' | 'sets' | 'names' | 'groups' | 'sorts' | 'periods' | 'fields' | 'products' | 'prices' | 'feed' | 'plant' | 'stockpiles' | 'trucks' | 'cycles' | 'tips' | 'releases' | 'roads' | 'speeds' | 'costs' | 'levers' | 'cases' | 'reports' | 'washability' | 'surface';
  id: string | null;
  name: string | null;
  gone: boolean;
}

export interface SetupColumnView {
  name: string;
  numbers: boolean;
  unit: string;
  calculated: boolean;
  formula: string;
}

/** A setup table: its columns, its rows as words (calculated columns worked out), and whether they're its own to edit. */
export interface SetupTableView {
  part: Exclude<SetupPartView['part'], 'table'>;
  id: string;
  name: string;
  columns: SetupColumnView[];
  rows: string[][];
  own_rows: boolean;
}

/** The table a schedule schedules: its levels, its fields, and why it isn't ready, if it isn't. */
export interface ScheduledView {
  id: string;
  name: string;
  levels: string[];
  rows: number;
  numbers: { name: string; unit: string; calculated: boolean }[];
  words: string[];
  not_ready: string[];
}

export interface CheckLineView {
  part: string;
  title: string;
  ok: boolean;
  refuses: boolean;
  said: string;
}

/** A schedule's setup page: its parts, its tables, the check before a run, capacity, and the tables its last run wrote. */
export interface ScheduleSetupView {
  /** The project's generation as it was read, and how long its run log was: alike in both, the same view. */
  generation: number;
  logged: number;
  id: string;
  name: string;
  layer: string;
  /** What its products are made by (0135). */
  made_by: 'rank' | 'price';
  /** Whether its trucks limit it, or are only counted (0136). */
  truck_limit: boolean;
  /** Who has them when there aren't enough, after coal: the waste needed soonest, or each short alike. */
  truck_share: 'soonest' | 'evenly';
  parts: SetupPartView[];
  table: ScheduledView | null;
  tables: SetupTableView[];
  check: CheckLineView[];
  ready: boolean;
  /** How many tasks a run would dig, 0 till the check gets as far as making them. */
  tasks: number;
  capacity: { process: string; work: number; units: string[]; hours: number }[];
  unit_hours: { unit: string; hours: number }[];
  /** Each dependency rule as the check read it, by its row (none for the three a schedule has with no table), and its
   * links: tasks held for a hold, blast units for the blast unit rule. */
  rules: RuleLinksView[];
  results: { what: string; id: string; name: string }[];
  /** The project's parameter tables, what a setup cell may name (`Area settings › lag_days`, 0122). */
  params: ParamTableView[];
}

export interface ParamTableView {
  name: string;
  filters: string[];
  columns: { name: string; unit: string; numbers: boolean }[];
}

/** A grouping as the Groups card's plan colours it (0122, D2c): its groups' words, each leaf's group (an index into
 * them) and the Groups row that set it (from 1; 0 where the leaf is left to its block). */
export interface GroupingView {
  name: string;
  groups: string[];
  leaf_group: number[];
  leaf_row: number[];
  made: boolean;
  /** Groups (a strip each for made ones), leaves in a group, leaves left to their block. */
  counts: [number, number, number];
}

/** The Groups card's plan (0122, D2c): the table's blocks in plan, each leaf's block, horizon and groups. */
export interface ScheduleGroupsView {
  levels: string[];
  strip: number;
  block: number;
  /** Each block's words down to its block level, and its extent in plan `[x min, y min, x max, y max]`. */
  blocks: string[][];
  extents: ([number, number, number, number] | null)[];
  leaf_block: number[];
  horizons: string[];
  leaf_horizon: number[];
  groupings: GroupingView[];
  /** Leaves each Groups row put in a group, at index row - 1. */
  row_leaves: number[];
  strings: { name: string; closed: boolean; points: [number, number][] }[];
  refused: string | null;
}

export const scheduleGroups = (schedule: string) => invoke<ScheduleGroupsView>('schedule_groups', { schedule });
/** Each block solid of the schedule's table with the number its leaf is given (a leaf a row), to colour them. */
export const scheduleLeafValues = (schedule: string, values: number[]) => invoke<[string, number][]>('schedule_leaf_values', { schedule, values });

export interface RuleLinksView {
  row: number | null;
  rule: string;
  name: string;
  on: boolean;
  links: number;
  /** How many of them are needed read with the other rules, the names of those that cover the rest, and the gaps it
   * filled (0134). */
  needed: number;
  by: string[];
  gaps: RuleGaps;
  ramp: RampFigures | null;
}

/** What a rolling ramp leaves standing and how steep it is (0142): the pieces, those of them that stay for good, its
 * steepest grade (per cent) and the strip that's on, its tallest step (m), the strips without a block it names, and those with no grade as their blocks double back, in words. */
export interface RampFigures {
  strips: number;
  pieces: number;
  stays: number;
  grade: number | null;
  on: string;
  step: number | null;
  filled: number;
  doubled: string | null;
}

/** What a dependency filled in for (0134): blocks without the seam or bench it finishes, those without the one that waits,
 * times a strip hadn't the group, blocks passed over as nothing says what is above or below there, and pieces of ramp
 * ground it leaves to a rolling ramp (0142). */
export interface RuleGaps {
  up: number;
  down: number;
  groups: number;
  unplaced: number;
  ramp: number;
  /** For blocks level: links left out as they'd go round in a loop, and pieces with no bench. */
  loops: number;
  bare: number;
}

export const scheduleSetup = (schedule: string) => invoke<ScheduleSetupView>('schedule_setup', { schedule });

/** A part under a scenario in the Schedule side's tree (0130, S2): its own table or an input it reads. */
export interface TreePart {
  part: SetupPartView['part'];
  id: string | null;
  name: string | null;
  owned: boolean;
}
export interface TreeScenario {
  id: string;
  name: string;
  parts: TreePart[];
  results: number;
}
/** An input any scenario may share, with the scenarios that read it. */
export interface TreeInput {
  role: 'deposit' | 'dumps' | 'calendars' | 'downtime' | 'parameters' | 'surface' | 'washability';
  id: string;
  name: string;
  readers: string[];
}
export interface ScheduleTreeView {
  scenarios: TreeScenario[];
  inputs: TreeInput[];
}
export const scheduleTree = () => invoke<ScheduleTreeView>('schedule_tree');

/**
 * The output cut into periods when shown (0130, S3), as columns: a row a period; `done[process][period]`, `worked` and
 * `operating` `[unit][period]`. Months, quarters and years are always there, `ticked` or not; shifts, days and weeks only ticked.
 */
export interface PeriodsView {
  what: 'by shift' | 'by day' | 'by week' | 'by month' | 'by quarter' | 'by year';
  /** Whether the scenario is reported by them (decision 0154). */
  ticked: boolean;
  /** The clock hour they run to: the schedule's end, or where its shifts, days or weeks stop. */
  until: number;
  labels: string[];
  from: string[];
  to: string[];
  /** Each period's first clock hour. */
  edges: number[];
  done: number[][];
  worked: number[][];
  operating: number[][];
  /** Those of a unit's operating hours it spent walking deadheads (0141), `[unit][period]`: neither worked nor waiting. */
  deadhead: number[][];
  /** Leaves finished in each period. */
  dug: number[];
  /** Each reporting field's value in each period, by its rule: `fields[field][period]` (0130, S4). */
  fields: (number | null)[][];
  /** The run's trucks in each period, none for a run with no Trucks table. */
  trucks: PeriodTrucksView | null;
}

/**
 * A period's trucks (0136): the truck hours each fleet had, used and was short of, and how many trucks would have kept every
 * unit going, `[fleet][period]`; the operating hours each unit waited, `[unit][period]`.
 */
export interface PeriodTrucksView {
  /** How many trucks there were, on average; none in a period they work no hours. */
  trucks: (number | null)[][];
  there: number[][];
  used: number[][];
  short: number[][];
  wanted: (number | null)[][];
  waited: number[][];
}

/** A reporting field (0130, S4): a field of the scheduled table carried by a process's tasks, totalled by its rule. */
export interface ReportFieldView {
  name: string;
  field: string;
  process: string;
  unit: string;
  /** Its rule in words: `adds up`, `weighted by tonnes`. */
  rule: string;
  total: number | null;
  /** Each task's own value: what it carried of a field that adds up, its leaf's value of a quality or a ratio. */
  each: (number | null)[];
}

/** A schedule's Results tab, read from the output its last run wrote. Clock hours count from `start`'s midnight. */
export interface ScheduleResultsView {
  id: string;
  name: string;
  start: string;
  end: string;
  end_hour: number;
  levels: string[];
  units: string[];
  processes: { name: string; unit: string; done: number; in_table: number | null; field: string; digs: boolean | null }[];
  unit_hours: { unit: string; worked: number; operating: number; deadhead: number; tasks: number }[];
  /** Finest first. */
  periods: PeriodsView[];
  /** Every period it could be reported by, finest first: whether it is, and how many of each the run makes. */
  reporting: { period: string; length: number; to: string; ticked: boolean; count: number }[];
  /** Why the scenario's reporting periods table doesn't read, its default used meanwhile. */
  reporting_said: string | null;
  /** Whether its table has measures of its own (0156), shown in place of the strip ratio worked out here. */
  measured: boolean;
  /** False for an older output whose setup no longer checks: its periods split a task by clock hours. */
  by_operating_hours: boolean;
  /** Its reporting fields beyond each process's quantity and the strip ratio, what of them can't be read, and its part. */
  fields: ReportFieldView[];
  fields_said: string[];
  fields_part: string | null;
  /** Its truck fleets, and whether they limited the run or were only counted; none for a run with no Trucks table. */
  trucks: { limited: boolean; share: 'soonest' | 'evenly'; fleets: string[] } | null;
  /** The deadheads its units walked (0141), in clock hours, and the operating hours each took. */
  deadheads: { unit: string; row: number; start: number; finish: number; hours: number }[];
  /** Every task, a column each: indexes into `units`, the processes and `leaves`, and its start and finish hours. */
  tasks: { unit: number[]; process: number[]; leaf: number[]; start: number[]; finish: number[]; done: number[] };
  leaves: string[][];
  /** The output table, a row a task. */
  output: string;
  results: { what: string; id: string; name: string }[];
}

/** One task in words, as the Gantt says it on hover. */
export interface TaskWordsView {
  unit: string;
  process: string;
  words: string[];
  done: number | null;
  done_unit: string;
  hours: number | null;
  rate: number | null;
  start: string;
  finish: string;
  why: string;
}

/** With a `of`, one of its cases by name: the case's own run, worked out and never saved (0137, CL3). So for all that reads a run. */
export const scheduleResults = (schedule: string, of?: string | null) => invoke<ScheduleResultsView | null>('schedule_results', { schedule, case: of });
/** One of a table's measures on what a run dug (0156): a figure a period, and the whole run's. */
export interface MeasureDug {
  name: string;
  unit: string;
  each: (number | null)[];
  whole: number | null;
}
/** The measures of the table a scenario schedules on its run, or a case's, by the periods of one of its lists (`by month`). */
export const scheduleMeasures = (schedule: string, what: string, of?: string | null) => invoke<{ measures: MeasureDug[]; said: string[] }>('schedule_measures', { schedule, what, case: of });

/** Whether a scenario is blended (0135), by which periods, what has changed since, and how it's kept up: '' by itself,
 * 'by hand', or 'off'. */
export interface BlendState {
  blended: boolean;
  by: string;
  changed: string | null;
  mode: '' | 'by hand' | 'off';
}
export interface BlendProduct {
  name: string;
  rank: number;
  highest_cut: number | null;
  /** The highest cut the washability gives at or under its own; none where it's under them all. */
  cut_read_as: number | null;
  specs: { quality: string; least: number | null; most: number | null }[];
  /** The tonnes a month a contract wants of it and the most that sells, and its prices, as its tables have them now; a move is a quality, its base and $ off for each one over. */
  least: number | null;
  most: number | null;
  prices: { from: string | null; price: number; moves: [string, number, number][] }[];
}
/** A product in a period: its qualities by the view's, its specs by the product's; `worth` and `cut_costs` the
 * tonnes easing one by one, or no highest cut, adds; by price (`BlendView.by_price`), the money. */
export interface BlendMade {
  tonnes: number;
  qualities: (number | null)[];
  densest: number | null;
  cut_costs: number;
  why: string;
  specs: { came_to: number | null; worth: number | null; unmet: boolean }[];
  /** Its price a tonne as the period starts, before its quality moves it, and what it sells for: none, and 0, with no prices. */
  price: number | null;
  value: number;
  /** The least a contract wants of it and the most that sells, for the period. */
  least_tonnes: number | null;
  most_tonnes: number | null;
  /** The best at the densities of its table's own plant, with no campaigns, where the blend is of its yields. */
  plant: { tonnes: number; qualities: (number | null)[]; densest: number | null; why: string; specs: { came_to: number | null; worth: number | null; unmet: boolean }[]; value: number } | null;
  /** In the campaign plan, where the scenario has a plant: its tonnes at the plant's densities alone, by its rules too
   * (`by_rules`, given only with a feed rate), then planned. */
  plan: { at_densities: number; by_rules: number | null; tonnes: number; qualities: (number | null)[]; why: string; specs: { came_to: number | null; worth: number | null; unmet: boolean }[]; value: number; by_rules_value: number | null } | null;
}
/** A campaign of the plan: one feed group at one density, its times `2027-01-30 14:30`; `lots` the first wash's, then the second's. */
export interface BlendCampaign {
  group: string;
  density: number;
  second_density: number | null;
  from: string;
  to: string;
  /** Days into its period. */
  starts: number;
  days: number;
  fed: number;
  lots: { product: string; tonnes: number; qualities: (number | null)[] }[];
}
export interface BlendCoal {
  source: string;
  tonnes: number;
  stone: number;
  on_default: number;
  raw: (number | null)[];
  reserves: (number | null)[];
  into: number[];
  rejects: number;
  not_placed: number;
  /** The water the plant adds to it. */
  water: number;
  clean: number | null;
  /** Coal its table's plant gives no yield, so not placed by any of them. */
  no_yield: number;
  /** At the best of its table's plant; `washed` the tonnes of it at each of the plant's `washes`. */
  plant: { into: number[]; rejects: number; not_placed: number; water: number; washed: number[] } | null;
  /** With a feed rate, `start` and `end` are what's on its pile, and `not_placed` what's left when the run ends. */
  plan: { group: string; into: number[]; rejects: number; not_placed: number; water: number; start: number; end: number } | null;
}
/** What the plant ran in a period, where it has a feed rate (0135, CB4): `held` is Hours, Coal, Trains or Kept; `shut` the first and
 * last day of each run of days with no hours; solids and water none where no moistures are given. */
export interface BlendRun {
  hours: number;
  could_wash: number;
  washed: number;
  held: string;
  shut: [string, string][];
  trains: number | null;
  railed: number;
  /** Tonnes it had hours for and kept for later, as they're worth more then. */
  kept: number;
  piles: { kind: string; name: string; start: number; into: number; out: number; end: number; room: number | null }[];
  balance: { side: string; what: string; tonnes: number; solids: number | null; water: number | null }[];
}
/** A scenario's blend for its page (0135, CB2): with none, its state alone. */
/** The plant on a scenario's table: the densities it was worked out at, those put on since, and the product moistures its
 * numbers have. `used` is whether the blend is of its yields, `washes` what the best at them washes at. */
export interface BlendPlant {
  name: string;
  densities: number[];
  waiting: number[];
  sold: number[];
  used: boolean;
  washes: string[];
}
/** A plan over the whole run by one way of choosing: a product each, then what washing costs and what it's worth, $. */
export interface BlendWay {
  made: number[];
  value: number[];
  /** Tonnes each is short of the least wanted. */
  short: number[];
  washing: number;
  worth: number;
}
export interface BlendView {
  state: BlendState;
  plant: BlendPlant | null;
  /** Whether the plant's campaigns were worked out beside the ideal. */
  planned: boolean;
  /** Whether that plan is what the plant's hours, its piles and the trains allow. */
  rated: boolean;
  /** Whether its products were made by price, and the same of the plan: one by rank is kept where that's worth more. */
  by_price: boolean;
  plan_by_price: boolean;
  /** Whether every product has a price, whichever way they're made; by price with a feed rate, the plan by price beside the same by rank. */
  valued: boolean;
  beside: { price: BlendWay; rank: BlendWay } | null;
  /** $ a tonne of coal fed to the plant, as its table has it now. */
  wash_cost: number;
  qualities: { name: string; approximate: boolean }[];
  products: BlendProduct[];
  /** `from` and `to` its first and last day; `washing` what it costs by each answer, `by_rules` the plan's campaigns alone, where products are valued. */
  periods: { label: string; from: string; to: string; made: BlendMade[]; coal: BlendCoal[]; campaigns: BlendCampaign[]; run: BlendRun | null; washing: { ideal: number; plant: number | null; by_rules: number | null; plan: number | null } | null }[];
}
export interface BlendFraction {
  fraction: string;
  floats_at: number | null;
  tonnes: number;
  qualities: (number | null)[];
  into: number[];
  rejects: number;
  not_placed: number;
}
export const scheduleBlend = (schedule: string) => invoke<BlendView>('schedule_blend', { schedule });
/** A scenario blended by price with one product at each of several prices, over the whole run; nothing is written. */
export interface BlendTries {
  /** Its place in `products`. */
  product: number;
  products: string[];
  by: string;
  /** What's counted: what the plant can run, the best of its table's plant, or the ideal. */
  answer: 'plan' | 'plant' | 'ideal';
  /** `rank_kept` where by rank is worth more, so it's what a blend by price would keep. */
  tries: { price: number; by_price: BlendWay; by_rank: BlendWay; rank_kept: boolean }[];
  ms: number;
}
export const scheduleTryPrices = (schedule: string, by: string, product: string, prices: number[]) => invoke<BlendTries>('schedule_try_prices', { schedule, by, product, prices });
/** What the Dumps page shows beside its tables (0139, DH2): BCM in the ground, m³ in a dump. */
export interface DumpsPageView {
  /** Whether its dumps, lines and releases read; the check says why not. */
  read: boolean;
  levels: string[];
  blocks: number;
  /** What the dump blocks hold, the field that says so, and what the waste sent to them makes. */
  room: number;
  room_field: string;
  needs: number;
  /** What each line of where waste goes (from 1) fits, and what of it no line above does. */
  lines: { row: number; tasks: number; first: number; bcm: number; loose: number; blocks: number; room: number }[];
  /** Waste no line sends anywhere, and where in filter words. */
  unsent: { process: string; tasks: number; bcm: number; place: string | null }[];
  /** What each releases row opens and waits for, the first few places in words. */
  releases: { row: number; blocks: number; tasks: number; dumps: number; places: number; said: [string, string][]; ramp: RampFigures | null }[];
  /** Dump blocks no release holds. */
  unheld: number;
  /** The m³ of room over the last ramps, never filled, and a way up for a new ramp that fits these dumps (0142); none where they have
   * no strips of blocks of lifts. */
  over_ramps: number;
  ramp_up: string | null;
  /** The dumps with a place of their own name in the pit, for a release to pair: which, empty for every one. */
  pairs: { level: string; dumps: string } | null;
  run: DumpsRunView | null;
  /** What has changed since the run. */
  stale: string | null;
}
/** What the last run did with its dumps. */
export interface DumpsRunView {
  end: string;
  /** The dumps told apart, five and the rest, and the level that does. */
  groups: string[];
  level: string;
  units: string[];
  /** Which units sent any to a dump, and the hours each unit waited for trucks. */
  tippers: number[];
  waited: number[];
  start: string;
  end_hour: number;
  periods: DumpPeriodsView[];
  /** A column each, in the dumps table's order; a time not reached is empty. */
  blocks: { name: string[]; group: number[]; room: number[]; loose: number[]; opened: string[]; first: string[]; last: string[]; full: string[]; why: string[] };
  /** Tasks left with nowhere to tip, and their BCM; none for a run from before it was kept. */
  nowhere: [number, number] | null;
}
export interface DumpPeriodsView {
  what: 'month' | 'quarter' | 'year';
  labels: string[];
  /** `[group][period]`. */
  bcm: number[][];
  loose: number[][];
  /** The room in the dump blocks open at each period's end. */
  open: number[];
  /** The hours each unit stood with nowhere to tip: `[unit][period]`. */
  stood: number[][];
}
/** Where a unit could tip at an hour of the last run: the dump used, then the nearest open, then the nearest of the rest. */
export interface DumpChoicesView {
  unit: string;
  at: string;
  /** What it was digging; empty where it digs nothing more. */
  task: string;
  standing: boolean;
  open: number;
  shut: number;
  choices: { dump: string; line: number; minutes: number | null; left: number; state: 'used' | 'open' | 'shut' | 'off'; why: string | null }[];
}
export const scheduleDumpsPage = (schedule: string) => invoke<DumpsPageView>('schedule_dumps_page', { schedule });
export const scheduleDumpChoices = (schedule: string, unit: string, hour: number, most: number) => invoke<DumpChoicesView>('schedule_dump_choices', { schedule, unit, hour, most });
/** What the Hauls page shows beside its tables (0139, DH4). */
export interface HaulsPageView {
  /** Whether its roads and truck speeds read; the check says why not. */
  read: boolean;
  /** Each row of the roads table: metres in plan, its steepest grade in per cent, and the roads it meets. */
  roads: { metres: number; steepest: number; meets: string[] }[];
  run: HaulsRunView | null;
  /** What has changed since the run. */
  stale: string | null;
}
/** What the last run hauled to its dumps. */
export interface HaulsRunView {
  units: string[];
  start: string;
  end: string;
  end_hour: number;
  /** Loads by the roads, and by a typed cycle time. */
  worked: number;
  typed: number;
  periods: HaulPeriodsView[];
}
/** Each `[unit][period]`: truck loads, their hours, their loads by the metres lifted, and the loads that's known of. */
export interface HaulPeriodsView {
  what: 'month' | 'quarter' | 'year';
  labels: string[];
  loads: number[][];
  hours: number[][];
  climb: number[][];
  climbed: number[][];
}
/** The way the load a unit was on at an hour of the last run went; `at` empty where it hauls nothing more. */
export interface HaulRouteView {
  unit: string;
  at: string;
  task: string;
  dump: string;
  fleet: string;
  /** The minutes the run used, the row they were typed in (from 1), and the trucks that keep the unit busy. */
  cycle: number;
  typed: number | null;
  trucks: number;
  /** There, each with its empty minutes too where it comes back the way it went; else the way back. */
  legs: HaulLegView[];
  back: HaulLegView[];
  fixed: number;
  factor: number;
  /** The cycle the legs come to. */
  worked: number | null;
  /** Why there are no legs. */
  why: string | null;
}
export interface HaulLegView {
  /** `ramp` is up a rolling ramp, `ground` over the ground from its top to the road, `lifted` straight up at the ramp's grade from a
   * block with no way out (0142). */
  on: 'bench' | 'road' | 'dump' | 'ramp' | 'ground' | 'lifted';
  road: string | null;
  metres: number;
  rise: number;
  /** Minutes over it, before the site factor. */
  loaded: number | null;
  empty: number | null;
  points: Vec3[];
}
export const scheduleHaulsPage = (schedule: string) => invoke<HaulsPageView>('schedule_hauls_page', { schedule });
export const scheduleHaulRoute = (schedule: string, unit: string, hour: number) => invoke<HaulRouteView>('schedule_haul_route', { schedule, unit, hour });
/** The last run's hauls against the best its own loads could have done (0139, DH6): truck hours and the least they could have been
 * by month, together, and with the whole run shared at once, none over `at_once` loads. */
export interface HaulsBestView {
  loads: number;
  at_once: number;
  labels: string[];
  hours: number[];
  least: number[];
  months: HaulsSharedView;
  whole: HaulsSharedView | null;
}
export interface HaulsSharedView {
  hours: number;
  least: number;
  /** What they could be no less than: `least`, but where too many ways were too alike to settle. */
  floor: number;
  moves: HaulMoveView[];
  more: number;
}
/** Waste of one place the best sends to another dump; `saved` truck hours, under 0 where it goes further to make room. */
export interface HaulMoveView {
  place: string;
  from: string;
  to: string;
  bcm: number;
  saved: number;
}
export const scheduleHaulsBest = (schedule: string) => invoke<HaulsBestView>('schedule_hauls_best', { schedule });
/** What a scenario costs by its Costs table, read from its last run (0139, DH5): a rate changed needs no run. */
export interface CostsPageView {
  lines: CostLineView[];
  /** Why its table can't be read. */
  refused: string | null;
  /** A cost with no rate yet, a row that fits nothing. */
  said: string[];
  run: CostsRunView | null;
  /** What has changed since the run. */
  stale: string | null;
}
export interface CostLineView {
  name: string;
  part: 'haul' | 'dump' | 'load' | 'other';
  total: number;
  /** Its rows of the table, `row` from 1: how many of what it's per, and what they came to. */
  rows: { row: number; per: string; rate: number | null; quantity: number; cost: number }[];
}
export interface CostsRunView {
  start: string;
  end: string;
  total: number;
  /** The waste in BCM, the coal in tonnes, and the waste that went in trucks. */
  waste: number;
  coal: number;
  trucked: number;
  periods: CostPeriodsView[];
  dumps: { dump: string; bcm: number; minutes: number | null; haul: number }[];
}
/** `cost` is `[line][period]`; `hauled` what the waste trucked cost to haul. */
export interface CostPeriodsView {
  what: 'month' | 'quarter' | 'year';
  labels: string[];
  cost: number[][];
  waste: number[];
  coal: number[];
  trucked: number[];
  hauled: number[];
}
export const scheduleCostsPage = (schedule: string) => invoke<CostsPageView>('schedule_costs_page', { schedule });
/** What the Trucks page shows beside its tables and its run (0136, TH2). */
export interface TrucksPageView {
  /** Whether its trucks and cycle times read as tables; the check says why not. */
  read: boolean;
  fleets: string[];
  /** Each unit's loading of each process it digs into trucks. */
  loading: { unit: string; process: string; load: 'waste' | 'coal'; fleet: string | null; priority: number; rate: number; loads: number | null; minutes: number | null; trucks: number | null }[];
  /** The blocks each cycles row (from 1) gives a time to, its shortest and its longest. */
  rows: { row: number; blocks: number; least: number | null; most: number | null }[];
  /** Blocks with no cycle time: from what day, who digs them, and where in filter words. */
  missing: { process: string; from: string | null; units: string[]; blocks: number; place: string | null }[];
  /** What has changed since the run. */
  stale: string | null;
}
export const scheduleTrucksPage = (schedule: string) => invoke<TrucksPageView>('schedule_trucks_page', { schedule });
/** A scenario's schedule with no truck limit, by month: `done[process][month]`; nothing is written. */
export interface NoLimitView {
  end: string;
  end_hour: number;
  undone: number;
  labels: string[];
  edges: number[];
  processes: string[];
  done: number[][];
  ms: number;
}
export const scheduleNoLimit = (schedule: string) => invoke<NoLimitView>('schedule_no_limit', { schedule });
/** The fewest trucks a fleet can hold the whole way and end within each of `days` of no limit; nothing is written. */
export interface SteadyTrucks {
  fleet: string;
  share: 'soonest' | 'evenly';
  no_limit: string;
  busiest: number;
  fewest: { days: number; trucks: number | null }[];
  /** Every number tried, fewest first: `later` in days, `waited` in hours, `used` a share of the fleet's hours. */
  tried: { trucks: number; finish: string; later: number; undone: number; waited: number; used: number }[];
  ms: number;
}
/** A schedule with a fleet at one number, or with no limit (`trucks` none): `later` in days, `coal` the tonnes loaded in the first months. */
export interface FleetTry {
  trucks: number | null;
  finish: string;
  later: number;
  undone: number;
  waited: number;
  used: number | null;
  coal: number | null;
  /** The days sooner one more truck ends and the tonnes more in those months; none where either leaves tasks undone. */
  sooner: number | null;
  more_coal: number | null;
}
export interface FleetTries {
  fleet: string;
  share: 'soonest' | 'evenly';
  months: number;
  no_limit: FleetTry;
  tries: FleetTry[];
  ms: number;
}
/** A scenario run with a fleet at each of `sizes` from start to finish; nothing is written (0136, TH3). */
export const scheduleTryFleet = (schedule: string, fleet: string, share: 'soonest' | 'evenly', sizes: number[]) => invoke<FleetTries>('schedule_try_fleet', { schedule, fleet, share, sizes });
/** One change of a case, or an end of a lever: a number of the setup and how it moves (0137). */
export interface CaseChange {
  change?: string;
  part: string;
  where?: string;
  column?: string;
  how?: string;
  to?: string;
  row?: number | null;
}
/** What a change does to the setup, or why it can't be made. */
export interface ChangeSaid {
  said: string | null;
  refused: string | null;
}
export interface CaseSeries {
  name: string;
  unit: string;
  months: (number | null)[];
}
export interface CaseFigures {
  start: string;
  finish: string;
  finish_hour: number;
  tasks: number;
  undone: number;
  waited: number;
  months: string[];
  from: string[];
  done: CaseSeries[];
  fields: CaseSeries[];
  waiting: number[];
  /** What its coal makes, where the scenario has a blend; or why it couldn't be blended. */
  product: CaseProduct | null;
  not_blended: string | null;
  /** What each cost with a rate came to, $; or why they can't be worked out (0139). */
  costs: CaseSeries[];
  not_costed: string | null;
  /** Its table's measures by month, each on that month's totals, and over its first twelve months; or why they can't be (0156). */
  measures: { name: string; unit: string; months: (number | null)[]; early: number | null }[];
  not_measured: string | null;
  /** What its rolling ramps came to (0142); none where it has none. */
  ramps: RunRamps | null;
}
/** One strip's ramp in a run: when it stands, in clock hours, and an amount a process of what the next strip lets go (`holds`)
 * and what stays for good (`left`). */
export interface StripRampFigures {
  ramp: string;
  strip: string;
  pieces: number;
  from: number | null;
  until: number | null;
  stays: boolean;
  holds: number[];
  left: number[];
}
export interface RunRamps {
  processes: { name: string; unit: string }[];
  strips: StripRampFigures[];
  ramps: { ramp: string; grade: number | null; on: string; step: number | null }[];
  /** What's standing at each month's end for the next strip to let go, a series a process. */
  waiting: CaseSeries[];
  /** Pieces dug with no way out for trucks. */
  no_way_out: number;
}
/** A first block a ramp could have: `to` is what a case's change to its way down says. */
export interface RampStart {
  block: string;
  other_way: boolean;
  to: string;
  down: string;
  /** Whether the scenario's own starts there. */
  own: boolean;
  refused: string | null;
  pieces: number;
  grade: number | null;
  step: number | null;
}
/** A scenario's rolling ramps by their row of the dependencies, and every first block the one at `ramp` could have. */
export interface RampOptions {
  ramps: { row: number; name: string; down: string; on: boolean }[];
  ramp: number | null;
  where: string;
  level: string;
  starts: RampStart[];
  refused: string | null;
}
export const scheduleRampOptions = (schedule: string, row: number | null) => invoke<RampOptions>('schedule_ramp_options', { schedule, row });
/** What a run's coal makes, by its months (0137, CL4): `answer` is the one that counts, what the plant can run (`plan`), the
 * best of the table's own plant, or perfect cuts. */
export interface CaseProduct {
  answer: 'plan' | 'plant' | 'ideal';
  made: CaseSeries[];
  /** What they sell for less what washing costs, $; empty where the scenario has no prices. */
  worth: (number | null)[];
  /** Tonnes short of the least wanted. */
  short: number;
}
/** What a run is judged by: the days it ends after the scenario as it is (none where it leaves other tasks undone), the coal,
 * waste and strip ratio of its first twelve months, the hours its units waited for trucks, and the product of those months
 * and what it's worth, where its coal is blended. */
export interface CaseMeasures {
  later: number | null;
  coal: number | null;
  waste: number | null;
  ratio: number | null;
  waited: number;
  product: number | null;
  worth: number | null;
  /** $ over those months, and $ a BCM of their waste, where it has costs. */
  cost: number | null;
  a_bcm: number | null;
  /** The most coal standing in ramps at a month's end and what's left under the last ones, in the whole run, and the pieces dug
   * with no way out, where it has a ramp. */
  in_ramps: number;
  left: number;
  no_way_out: number | null;
  /** Its table's own measures over those months (0156), worked on their totals. */
  own: { name: string; unit: string; value: number | null }[];
}
export interface CaseRunView {
  kind: 'base' | 'case' | 'low' | 'high';
  name: string;
  said: string[];
  refused: string | null;
  figures: CaseFigures | null;
  measures: CaseMeasures | null;
  /** Whether its changes are other than those it was run with, or what they use isn't as it was. */
  changed: boolean;
  /** Which of what they use in place of the scenario's own has changed since, by name (CL5). */
  used_changed: string | null;
}
export interface LeverView {
  name: string;
  low_changes: CaseChange[];
  high_changes: CaseChange[];
  low_said: ChangeSaid[];
  high_said: ChangeSaid[];
  low: CaseRunView | null;
  high: CaseRunView | null;
}
export interface CaseView {
  name: string;
  changes: CaseChange[];
  said: ChangeSaid[];
  run: CaseRunView | null;
}
/** A scenario's levers and cases, and what each came to when they were last run (0137). */
export interface ScheduleCasesView {
  name: string;
  base: CaseRunView | null;
  levers: LeverView[];
  cases: CaseView[];
  changed: string | null;
  /** How many runs they are with the scenario as it is, and how many aren't of what's set now. */
  runs: number;
  to_run: number;
  coal: string[];
  waste: string[];
  /** The levers with the most say first, for each measure. */
  ranked: Partial<Record<'later' | 'coal' | 'waste' | 'ratio' | 'waited' | 'product' | 'worth' | 'cost' | 'a_bcm' | 'in_ramps' | 'left' | 'no_way_out' | `own:${string}`, string[]>>;
  /** Whether its cases are blended, so are judged by their product too; and whether that has prices. */
  blended: boolean;
  priced: boolean;
  /** Whether any run has costs, so they're judged by those too. */
  costed: boolean;
  /** Whether the scenario, or a case of it, has a rolling ramp (0142). */
  ramped: boolean;
}
export const scheduleCases = (schedule: string) => invoke<ScheduleCasesView>('schedule_cases', { schedule });
/** Something a run's dates hang on that has changed since: `id` is the table, or none where it's gone. */
export interface RunChange {
  id: string | null;
  said: string;
}
/** Whether a scenario has been run, and what has changed since (0138). */
export const scheduleRunState = (schedule: string) => invoke<{ ran: boolean; changed: RunChange[] }>('schedule_run_state', { schedule });
/** A report of a scenario (0138, RP4): its sections in order, and the periods it's by. */
export interface ReportListed {
  name: string;
  sections: string[];
  by: string;
  year_starts: string;
  /** Where its pictures of the pit are taken from (`pictureView.ts`); empty is the whole pit. */
  view: string;
  /** The saved look they're in; empty is plain, with what's being dug in its digger's colour. */
  look: string;
}
/** A day a report wants a picture of the pit at. */
export interface PictureAt {
  /** The run's clock hour. */
  hour: number;
  day: string;
  dug: number;
  of: number;
  by: string;
}
/** The pit drawn at each of them, a JPEG in base64, and what its colours are; or why it couldn't be. */
export interface ReportPictures {
  each: { hour: number; file: string }[];
  /** `of` is the legend it's a row of; none for one on its own. */
  key: { words: string; colour: string; of?: string }[];
  none: string | null;
}
export const scheduleReportDays = (schedule: string, report: string) => invoke<PictureAt[]>('schedule_report_days', { schedule, report });
/** A scenario's reports, and what one may have. `own` is false while it has none, the one listed what it has the figures of. */
export interface ReportsListed {
  own: boolean;
  reports: ReportListed[];
  sections: string[];
  /** What its By pit section is headed: `By strip` where its table's top level is a strip. */
  by_pit: string;
  by: string[];
  years: string[];
}
export const scheduleReportList = (schedule: string) => invoke<ReportsListed>('schedule_report_list', { schedule });
/** A report as it would be made now: its page whole, or its workbook's sheets. */
export interface ReportPreview<T> {
  made: T;
  /** The sections asked for that aren't in it, and why. */
  left_out: { section: string; why: string }[];
  changed: string[];
}
const utcOffsetMinutes = () => -new Date().getTimezoneOffset();
/** A report's page as it would be made now; nothing is written. */
export const scheduleReportPage = (schedule: string, report: string, pictures: ReportPictures | null = null) => invoke<ReportPreview<string>>('schedule_report_page', { schedule, report, pictures, utcOffsetMinutes: utcOffsetMinutes() });
/** A cell of a workbook's preview, its row from 1 and its column from 0. `holds` is its formula, or its number to the last digit. */
export interface BookCell {
  row: number;
  column: number;
  shown: string;
  holds: string | null;
  look: 'title' | 'quiet' | 'warn' | 'head' | 'group' | 'bar' | 'bold' | 'text';
  right: boolean;
  /** The colour it's filled with where that's a key's. */
  fill: string | null;
}
export interface BookSheet {
  name: string;
  /** How many rows the file has, however few are here. */
  rows: number;
  /** In Excel's characters. */
  widths: number[];
  cells: BookCell[];
  charts: string[];
  /** The report's pictures on it, each by its place among them: the cell its corner is at, its width in pixels and the rows it covers. */
  pictures: { which: number; row: number; column: number; wide: number; rows: number }[];
}
/** A report's workbook as it would be made now, the first `rows` of each sheet; nothing is written. */
export const scheduleReportSheets = (schedule: string, report: string, rows: number, pictures: ReportPictures | null = null) => invoke<ReportPreview<BookSheet[]>>('schedule_report_sheets', { schedule, report, rows, pictures, utcOffsetMinutes: utcOffsetMinutes() });
/** Writes a report as a page, a workbook or both beside the project, and opens each. */
export const makeScheduleReport = (schedule: string, report: string, what: { page: boolean; workbook: boolean }, pictures: ReportPictures | null = null) => invoke<ReportFile[]>('make_schedule_report', { schedule, report, pictures, ...what, utcOffsetMinutes: utcOffsetMinutes() });
/** The pages and workbooks made of a report, newest first; none while the project isn't saved. */
export const scheduleReportFiles = (schedule: string, report: string) => invoke<ReportFile[]>('schedule_report_files', { schedule, report });
/** A change one case has and the other hasn't. `alone` and `out` are places in `runs`: the first case with it made (or taken
 * out) by itself, and the second with it taken back out (or put back). */
export interface CaseDifference {
  name: string;
  /** Whether it's the first case's, so going to the second takes it out. */
  off: boolean;
  changes: CaseChange[];
  said: string[];
  alone: number;
  out: number;
}
/** A step of the bridge: more than one difference where a run between them can't be made. */
export interface CaseStep {
  differences: number[];
  from: number;
  to: number;
}
/** Two cases side by side (0137, CL3): `runs[0]` is the first and `runs[1]` the second, every measure against the first. */
export interface CasesCompared {
  from: string;
  to: string;
  runs: CaseRunView[];
  differences: CaseDifference[];
  bridge: CaseStep[];
  coal: string[];
  waste: string[];
  /** When each row of the scheduled table is dug out in each, in hours from the first's first day; none where it isn't. */
  dug: [(number | null)[], (number | null)[]];
  /** How many blocks each digs that the scenario's table hasn't, where a case digs from another. */
  elsewhere: [number, number];
  /** Whether their coal is blended but wasn't here, as it wasn't asked for. */
  to_blend: boolean;
  ms: number;
}
/** An empty name is the scenario as it is. */
/** `product` blends each run's coal too, which can take far longer than the runs. */
export const scheduleCompareCases = (schedule: string, from: string, to: string, product: boolean) => invoke<CasesCompared>('schedule_compare_cases', { schedule, from, to, product });
/** A table of the setup, or a parameter table it reads, with the columns a change may be picked on (`numbers`) and those that
 * say which row is which (`keys`), by their place in `columns`. */
export interface CaseNumbers {
  part: string;
  words: string;
  columns: string[];
  rows: string[][];
  numbers: number[];
  keys: number[];
}
export const scheduleCaseNumbers = (schedule: string) => invoke<CaseNumbers[]>('schedule_case_numbers', { schedule });
/** Rows a change may be made to: `where` as it's written, the values it stands for, and the rows, from 0. */
export interface CasePlace {
  where: string;
  on: string[];
  rows: number[];
}
export const scheduleCasePlaces = (schedule: string, part: string, row: number) => invoke<CasePlace[]>('schedule_case_places', { schedule, part, row });
/** What a case could use in place of its scenario's own (CL5): `now`, and the tables, or for a path the scenarios, to pick from. */
export interface CaseSwap {
  part: string;
  words: string;
  where: string;
  unit: string;
  now: string;
  choices: string[];
}
export const scheduleCaseSwaps = (schedule: string) => invoke<CaseSwap[]>('schedule_case_swaps', { schedule });
/** What changes would do, one after another, in words; nothing is run or written. */
export const scheduleChangesSaid = (schedule: string, changes: CaseChange[]) => invoke<ChangeSaid[]>('schedule_changes_said', { schedule, changes });
/** What a scenario's last run came to with its trucks, for Compare; `trucks` none where they weren't counted. */
export interface TrucksRunTotal {
  end: string;
  /** Each fleet's fewest and most trucks on any day, and its truck hours there and used; `waited` the hours its units did. */
  trucks: { limited: boolean; share: 'soonest' | 'evenly'; fleets: { name: string; least: number; most: number; there: number; used: number }[]; waited: number } | null;
}
export const scheduleTrucksTotal = (schedule: string) => invoke<TrucksRunTotal | null>('schedule_trucks_total', { schedule });
export const scheduleSteadyTrucks = (schedule: string, fleet: string, share: 'soonest' | 'evenly', days: number[], also: number[]) => invoke<SteadyTrucks>('schedule_steady_trucks', { schedule, fleet, share, days, also });
/** Rows as a CSV written to a path the save dialog gave. */
export const writeCsv = (path: string, text: string) => invoke<void>('write_csv', { path, text });
/** One source's coal by density, in a period by its label or, with none, over the run. */
export const scheduleBlendFractions = (schedule: string, source: string, period: string | null) => invoke<BlendFraction[]>('schedule_blend_fractions', { schedule, source, period });

export const scheduleTask = (schedule: string, index: number) => invoke<TaskWordsView>('schedule_task', { schedule, index });

/** A task on a leaf, as a trace shows it (decision 0123, SS4). */
export interface TraceTaskView {
  index: number;
  process: string;
  unit: string;
  words: string[];
  done: number;
  /** What it dug in the period traced; all of it outside a period trace. */
  in_period: number;
  start: string;
  finish: string;
  start_hour: number;
  finish_hour: number;
  why: string;
}

export interface TraceSolidView {
  id: string;
  name: string;
  volume: number;
}

/** A step of a trace: what it compares, and whether the two agree. */
export interface TraceCheckView {
  step: string;
  ok: boolean;
  said: string;
}

/** A period's figure for a process, traced to its tasks, their leaves, the table's rows and the solids. */
export interface PeriodTraceView {
  schedule: string;
  table_name: string;
  levels: string[];
  what: string;
  period: string;
  from: string;
  to: string;
  process: string;
  field: string;
  unit: string;
  in_period_table: number;
  tasks: TraceTaskView[];
  leaves: { words: string[]; in_period: number; scheduled: number; in_table: number; rows: number; solids: TraceSolidView[]; table_volume: number | null; ok: boolean }[];
  checks: TraceCheckView[];
  ms: number;
}

/** A unit whose path reaches a block, by the line it's on (0130 S5): the paths row that puts it there (none where the process is open to every unit) and the rates row that gives its rate. */
export interface DiggerView {
  process: string;
  unit: string;
  line: number;
  path_row: number | null;
  row: number;
  rate: number;
  first: boolean;
  /** Whether the line took it on by hand, or leaves it off by hand, the unit not digging it there (0131). */
  added: boolean;
  left_out: boolean;
}

/** A picked block in a schedule: its leaf traced, and who may dig it. */
export interface SchedulePickView {
  leaf: {
    schedule: string;
    table: string;
    table_name: string;
    levels: string[];
    words: string[];
    rows: number;
    table_volume: number | null;
    solids: TraceSolidView[];
    processes: { process: string; field: string; unit: string; in_table: number; scheduled: number; tasks: TraceTaskView[] }[];
    checks: TraceCheckView[];
  };
  diggers: DiggerView[];
  diggers_note: string | null;
}

export const schedulePeriodTrace = (schedule: string, what: string, period: number, process: string, of?: string | null) => invoke<PeriodTraceView>('schedule_period_trace', { schedule, case: of, what, period, process });
/** A picked solid in a schedule; null for one not in its table. */
export const schedulePick = (schedule: string, solid: string, of?: string | null) => invoke<SchedulePickView | null>('schedule_pick', { schedule, case: of, solid });
/**
 * The scheduled table's solids each leaf of a schedule's last run is, for the Schedule side to play it in the view
 * (decision 0123): a solid's id and its leaf among the results' leaves, and the layers those solids are on.
 */
export interface SolidLeavesView {
  ids: string[];
  leaf: number[];
  layers: string[];
}
/** A schedule's starting surface, by id; null with none picked. */
export const scheduleStartingSurface = (schedule: string) => invoke<string | null>('schedule_starting_surface', { schedule });

/** A reply's JSON header, last in it with its length after, and where the header starts. */
function headerOf<T>(buffer: ArrayBuffer): { header: T; end: number } {
  const length = new DataView(buffer).getUint32(buffer.byteLength - 4, true);
  const end = buffer.byteLength - 4 - length;
  return { header: JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, end, length))) as T, end };
}

/** A run's mined-out topography for the view (0123, SS6), dropping to a block's floor as its digging starts. */
export interface ScheduleGround extends GroundData {
  surface: string;
  name: string;
  drops: number;
  solids: number;
  said: string[];
  ms: number;
}
/** Null with no starting surface picked, or not run. */
export async function scheduleGround(schedule: string, of?: string | null): Promise<ScheduleGround | null> {
  const buffer = await invoke<ArrayBuffer>('schedule_ground', { schedule, case: of });
  if (buffer.byteLength === 0) return null;
  const { header } = headerOf<Omit<ScheduleGround, 'base' | 'first' | 'dropStart' | 'dropZ'>>(buffer);
  const [nodes, drops] = [header.cols * header.rows, header.drops];
  return {
    ...header,
    base: new Float32Array(buffer, 0, nodes),
    first: new Uint32Array(buffer, 4 * nodes, nodes + 1),
    dropStart: new Float32Array(buffer, 4 * (2 * nodes + 1), drops),
    dropZ: new Float32Array(buffer, 4 * (2 * nodes + 1 + drops), drops),
  };
}

/** The periods the ground commands go by, as the engine names them. */
export type GroundPeriod = 'shift' | 'day' | 'week' | 'month' | 'quarter' | 'year';
/** What a run dug in each period, outlined: each segment's two ends, the periods in order, from the view's origin. */
export interface ScheduleOutlines {
  positions: Float32Array;
  /** `end` the clock hour it's on show from; `middle` where its name goes. */
  periods: { label: string; end: number; first: number; count: number; middle: Vec3; area: number; blocks: number }[];
  said: string[];
  ms: number;
}
/** Null when not run, or stopped by a later ask; no period stops one still being worked out. */
export async function scheduleOutlines(schedule: string, every: GroundPeriod | null, of?: string | null): Promise<ScheduleOutlines | null> {
  const buffer = await invoke<ArrayBuffer>('schedule_outlines', { schedule, case: of, every });
  if (buffer.byteLength === 0) return null;
  const { header, end } = headerOf<Omit<ScheduleOutlines, 'positions'>>(buffer);
  return { ...header, positions: new Float32Array(buffer, 0, end / 4) };
}
export const scheduleSolidLeaves = (schedule: string, of?: string | null) => invoke<SolidLeavesView>('schedule_solid_leaves', { schedule, case: of });
/** A run's dumps rising, for Play (0139, DH2): each dump solid's block, and a row a load with the part of its room it filled. */
export interface DumpRiseView {
  ids: string[];
  block: number[];
  layers: string[];
  units: string[];
  to: number[];
  unit: number[];
  start: number[];
  finish: number[];
  share: number[];
}
export const scheduleDumpRise = (schedule: string, of?: string | null) => invoke<DumpRiseView>('schedule_dump_rise', { schedule, case: of });
/**
 * Where a rates row reaches or a unit may dig, on the scheduled table's solids (decision 0123, SS3): each solid shown
 * with its level, 2 strong (the row keeps it; the unit is first choice there), 1 pale (the unit may dig it after another).
 */
export interface ReachView {
  ids: string[];
  level: number[];
  leaves: [number, number];
  said: string;
}
export const scheduleReach = (schedule: string, ask: { ratesRow?: number; pathRow?: number; unit?: string; ruleRow?: number }) =>
  invoke<ReachView>('schedule_reach', { schedule, ratesRow: ask.ratesRow ?? null, pathRow: ask.pathRow ?? null, unit: ask.unit ?? null, ruleRow: ask.ruleRow ?? null });

/** What a cell of a scenario's setup would give, before or after it's written (decision 0155): on the first block of each of
 *  the table's first level for a rate or a cycle time, else on its own row; the scenarios it reads, each with its last run. */
export interface NumberView {
  gives: [string, string | null][];
  level: string;
  runs: [string, number | null][];
  refused: string | null;
}
export const scheduleNumber = (schedule: string, part: string, row: number, column: string, place: string, cell: string) =>
  invoke<NumberView>('schedule_number', { schedule, part, row, column, place, cell });

/** The loop a schedule's dependencies make (0134, DP3): the Dependencies table's rows in it, from 1, and its blocks; null
 *  where they make none. */
export const scheduleLoop = (schedule: string) => invoke<{ rows: number[]; reach: ReachView } | null>('schedule_loop', { schedule });
/** A shared name of a scenario: the level it's of, its leaves, and where it's used, in words. */
export interface SharedNameView {
  name: string;
  level: string;
  leaves: number;
  uses: string[];
}
/** A level the pits stack (0134, DP4): each stretch that goes by its own words, top down, with names suggested. */
export interface StackLevelView {
  level: string;
  /** Only its coal seams want a name. */
  seams: boolean;
  /** Every pit goes by the same words. */
  agree: boolean;
  stretches: { at: string; blocks: number; words: { word: string; coal: boolean; name: string | null; leaves: number; unnamed: number; place: string }[] }[];
  suggested: { name: string; new: boolean; place: string; at: string; by_word: boolean; leaves: number }[];
  /** Its names top down, the suggested ones where they'd go. */
  order: string[];
  unmatched: string[];
  /** Columns of the table that could name them. */
  columns: { column: string; names: { name: string; place: string }[]; leaves: number; without: number; used: boolean }[];
  unnamed: number;
}
export interface NameStacksView {
  names: SharedNameView[];
  /** Rows of the Names table that can't be read, from 1, and why. */
  refused: [number, string][];
  levels: StackLevelView[];
}
export const scheduleNameStacks = (schedule: string) => invoke<NameStacksView>('schedule_name_stacks', { schedule });
/** A level's shared names on the pit: each solid's by its place in `names`, -1 for one that wants a name. */
export const scheduleNamesOnPit = (schedule: string, level: string) => invoke<{ ids: string[]; of: number[]; names: string[]; leaves: [number, number] }>('schedule_names_on_pit', { schedule, level });
/** Solids as places in the scheduled table, each its words from the top level down; empty for one that isn't in it. */
export const schedulePlaces = (schedule: string, solids: readonly string[]) => invoke<string[][]>('schedule_places', { schedule, solids });

/** A line of a unit's path and what it takes (0130 S5): tasks a line above doesn't, their quantity and hours. */
export interface PathLineView {
  row: number;
  who: string;
  units: string[];
  line: number;
  process: string;
  place: string;
  /** Its place with each range it names by name (0113). */
  place_said: string;
  /** The levels it walks first, and the nodes taken onto it and left off it by hand, by key (0131). */
  order: string[];
  add: string[];
  leave_out: string[];
  /** Leaves taken on by hand, leaves left off by hand, and nodes named by hand that the table hasn't now. */
  added: number;
  left: number;
  gone: string[];
  advance: boolean;
  tasks: number;
  quantity: number;
  hours: number;
  held_above: boolean;
  /** What its tasks are in groups by (0133), how many, and the first few in the order they're dug. */
  group: string;
  groups: number;
  first_groups: string[];
  /** What its stays came to in the last run, a unit each: clock hours waited, the groups left early and those given up. */
  stays: { row: number; unit: string; waited: number; left: string[]; broken: string[] }[];
}
/** What the paths cover of a process: open to every unit when no row names it, shared blocks, blocks on no path. */
export interface PathProcessView {
  process: string;
  unit: string;
  open: boolean;
  shared: number;
  shared_where: string;
  gap: number;
  gap_quantity: number;
  gap_where: string;
}
export interface PathsView {
  lines: PathLineView[];
  units: { unit: string; process: string; tasks: number; quantity: number; hours: number }[];
  processes: PathProcessView[];
  /** The deadheads walked in the last run (0141): a row of the Paths table, from 1, and when. */
  deadheads: { row: number; unit: string; from: string; to: string }[];
}
/** A schedule's paths worked out against its table, as its check reads its setup now; refused while the check doesn't pass. */
export const schedulePaths = (schedule: string) => invoke<PathsView>('schedule_paths', { schedule });

/** A unit's path on the scheduled table's solids, in its order (0131): each solid's number, line and paths row, and
 *  whether it was taken on by hand; listed in the path's order, so the route runs down the list. */
export interface PathOrderView {
  unit: string;
  ids: string[];
  order: number[];
  line: number[];
  row: (number | null)[];
  added: boolean[];
  /** Each solid's place for the route: the middle of its box in plan, at its top, in mine grid coordinates (S6c). */
  at: Vec3[];
  tasks: number;
  said: string;
}
/** The pit by who takes what for a process (0131, S6c): every solid of the scheduled table, its leaf's words (the first
 *  `to_block` name its block), whether it has a task for the process, and the units whose paths take it, the first choice
 *  first. A process no paths row names is open. */
export interface PathMapView {
  units: string[];
  processes: string[];
  process: string;
  open: boolean;
  ids: string[];
  words: string[][];
  to_block: number;
  task: boolean[];
  takers: number[][];
  at: Vec3[];
  said: string;
}
/** A dependency in the release logic (0134): what it asks for and what it adds, read with the rest. */
export interface ReleaseLine {
  row: number | null;
  name: string;
  says: string;
  on: boolean;
  /** Whether it makes links, so it can be left out to try. */
  links: boolean;
  left_out: boolean;
  made: number;
  needed: number;
  gaps: RuleGaps;
  /** The set of pits it's for; empty is every pit. */
  set: string;
  /** The lines that cover its other links, by their place in the list. */
  by: number[];
}
/** A schedule's release logic: each task's step before any equipment. */
export interface ReleaseView {
  generation: number;
  /** The table's solids and each one's leaf; none where this side has them of the same generation. */
  ids: string[] | null;
  leaf: Uint32Array;
  layers: string[];
  processes: string[];
  /** Tasks released on each step, a list a process. */
  released: number[][];
  tasks: number;
  steps: number;
  made: number;
  needed: number;
  lines: ReleaseLine[];
  stopped: number;
  ms: number;
  /** Each leaf's tasks are those from `leaf_from[k]` to `leaf_from[k + 1]`, by step: the step and process of each. */
  leaf_from: Uint32Array;
  step: Uint32Array;
  process: Uint32Array;
}
/** What a task of a picked block waits for, by the links it needs. */
export interface ReleaseWhyView {
  task: string;
  step: number;
  waits: { task: string; step: number; rule: string; lag: string }[];
  covered: number;
  lets_go: number;
  /** The rolling ramp that leaves it standing for good (0142). */
  stays: string | null;
}
/** The solids a schedule's rolling ramps leave standing, the step or hour each is one from, and the strips they're in. */
export interface RampGroundView {
  ids: string[];
  from: number[];
  coal: boolean[];
  strips: { strip: string; from: number; until: number | null }[];
}
/** By the release logic with the rules at `off` left out, or by the run, or `of` a case of it, with none; null for none. */
export const scheduleRampGround = (schedule: string, off: readonly number[] | null, of: string | null) => invoke<RampGroundView | null>('schedule_ramp_ground', { schedule, off, case: of });
export const scheduleWayOut = (schedule: string, off: readonly number[] | null, of: string | null, at: number) => invoke<WayOut | null>('schedule_way_out', { schedule, off, case: of, at });
export const scheduleRelease = async (schedule: string, off: readonly number[], have: number | null) => readRelease(await invoke<ArrayBuffer>('schedule_release', { schedule, off, have }));
export const scheduleReleaseWhy = (schedule: string, solid: string, off: readonly number[]) => invoke<ReleaseWhyView[]>('schedule_release_why', { schedule, solid, off });
export const schedulePathMap = (schedule: string, process: string | null) => invoke<PathMapView>('schedule_path_map', { schedule, process });
export const schedulePathOrder = (schedule: string, unit: string) => invoke<PathOrderView>('schedule_path_order', { schedule, unit });
/** The scheduled table's words as a path line names them (0133): each level's, once each in the table's order, and each
 *  block by its words' places in them. Read whether or not the check passes. */
export interface PathWordsView {
  levels: string[];
  words: string[][];
  blocks: number[][];
}
export const schedulePathWords = (schedule: string) => invoke<PathWordsView>('schedule_path_words', { schedule });
/** What a line's tasks can be filtered by, for a process at a place: each field they differ in with its range or its words
 *  (each with how many tasks), and the asked field's values, low first. */
export interface LineFieldsView {
  tasks: number;
  fields: { name: string; unit: string; range: [number, number] | null; words: [string, number][] }[];
  values: number[];
}
export const scheduleLineFields = (schedule: string, process: string, place: string, field: string | null) => invoke<LineFieldsView>('schedule_line_fields', { schedule, process, place, field });

/** A unit's line or whole path written out (0133): its tasks in the order the unit goes after them, in runs (a group of
 *  the line's, or a strip), each with what it was sorted by and when the last run dug it. `stale` says why those dates may
 *  not be this path's. */
export interface PathTasksView {
  tasks: number;
  quantity: number;
  hours: number;
  unit: string;
  levels: string[];
  by: [string, string][];
  runs: { name: string; line: number; start: number; tasks: number; quantity: number; hours: number; total: number | null; dug: number; from: string; to: string }[];
  rows: { line: number; words: string[]; process: string; quantity: number; hours: number; by: (number | string | null)[]; solids: string[]; dug: { unit: string; start: string; finish: string } | null }[];
  ran: boolean;
  dug: number;
  stale: string | null;
}
/** `row` is any row of the line in the Paths table, from 1, none for the whole path; `tried`, an order to see it in before
 *  that's saved. */
export const schedulePathTasks = (schedule: string, unit: string, row: number | null, tried: { process: string; order: string } | null, most: number) => invoke<PathTasksView>('schedule_path_tasks', { schedule, unit, row, tried, most });
/** How many of a process's tasks each place takes, the first that keeps one having it, and how many none does. */
export const scheduleSplit = (schedule: string, process: string, places: string[]) => invoke<[number[], number]>('schedule_split', { schedule, process, places });

/** Every sort, grouping, set and shared name of a schedule and where it's used, in words: what a delete is refused by. */
export const scheduleNameUses = (schedule: string) => invoke<{ kind: 'sort' | 'grouping' | 'set' | 'name'; name: string; uses: string[] }[]>('schedule_name_uses', { schedule });

/** Any table as a grid, grouped and added up by each column's own rule (Tables and scripts plan, decision 1). */
export const tableGrid = (source: GridSource, ask: GridAsk) => invoke<Grid>('table_grid', { source, ask });

/** What a chart draws (decision 0117, workstream 3). */
export type ChartKind = 'bars' | 'line' | 'scatter' | 'histogram';

/** A chart kept on a table: saved by `table.save_chart`, or one being set. */
export interface TableChart {
  id: string;
  name: string;
  kind: ChartKind;
  when?: Record<string, string>;
  /** Bars and histogram one field, a line one or more, a scatter two (across, then up). */
  fields: string[];
  along?: string;
  /** Along the periods a scenario's last run dug the rows in, in place of `along` (0156). */
  period?: ByPeriod;
  step?: number;
  by?: string;
  count_rows?: boolean;
}

/** A view kept on a table: the Grid's filter, grouping, fields and sort, saved by `table.save_view`. */
export interface TableView {
  id: string;
  name: string;
  when?: Record<string, string>;
  group?: string[];
  columns?: string[];
  sort?: { column: string; descending?: boolean };
  by?: ByPeriod;
}

/** A bar, a step of a line or a bin: its value by the field's own rule, the rows under it and the words that pick them. */
export interface ChartMark {
  value: number | null;
  rows: number;
  words: Record<string, string>;
}

export interface ChartSeries {
  name: string;
  unit: string;
  /** Its values add up (tonnes, BCM), so bars of it stack; a quality's sit side by side. */
  adds_up: boolean;
  marks: ChartMark[];
}

/** A chart worked out in the engine. */
export interface ChartView {
  name: string;
  kind: ChartKind;
  rows: number;
  across: string;
  categories: string[];
  edges?: [number, number][];
  series: ChartSeries[];
  points?: { x: number; y: number; by?: number; row: number }[];
  colours?: string[];
  /** The field its series, or a scatter's points, are the words of, as its legend is named (decision 0140). */
  by?: string;
  of?: number;
  said: string[];
}

/** A chart on a table worked out, every mark added up by its field's own rule (decision 0117, workstream 3). */
export const tableChart = (table: string, chart: TableChart) => invoke<ChartView>('table_chart', { table, chart });

/** One of a table's measures as its list shows it (0156): the whole table's figure, or why there's none. */
export interface TableMeasure {
  column: CalculatedColumn;
  whole: number | null;
  said: string | null;
}
export const tableMeasures = (table: string) => invoke<TableMeasure[]>('table_measures', { table });

/** What to pivot: the node whose leaves go in (none for every leaf), a level down, a level across, one field. */
export interface PivotAsk {
  node: string[];
  down: string;
  across: string;
  field: string;
  when?: Record<string, string>;
}

/** A pivot worked out in the engine: every cell and total added up by the field's own rule (decision 0121). */
export interface Pivot {
  field: string;
  unit: string;
  /** Its totals are the sums of its cells; else (a quality, a ratio) worked out again on each total's own leaves. */
  adds_up: boolean;
  node: string[];
  down: string;
  across: string;
  rows: string[];
  columns: string[];
  cells: (number | null)[][];
  leaves_in: number[][];
  row_totals: (number | null)[];
  column_totals: (number | null)[];
  total: number | null;
  leaves: number;
  said: string[];
}

/** A table's pivot: a level down, a level across, one field, over the leaves under a node (decision 0121, ws1). */
export const tablePivot = (table: string, ask: PivotAsk) => invoke<Pivot>('table_pivot', { table, ask });

/** One row under a mark: its row number, its name or level words, and the chart's fields on it. */
export interface MarkRow {
  row: number;
  label: string;
  values: (number | null)[];
}

/** The rows under a mark (how many, the first `limit` shown) and the solids on their leaves, for Select its solids. */
export interface MarkRows {
  count: number;
  columns: string[];
  rows: MarkRow[];
  solids: string[];
}

/** The rows under one of a chart's marks, as the chart counted them; a scatter's point by its row (`mark`). */
export const tableChartRows = (table: string, chart: TableChart, series: number, mark: number, limit = 200) =>
  invoke<MarkRows>('table_chart_rows', { table, chart, series, mark, limit });

/** A field of numbers a chart may draw, with its rule in words. */
export interface ChartField {
  name: string;
  unit: string;
  rule: string;
  adds_up: boolean;
  calculated: boolean;
}

/** What Analyse lists of a table: views and charts (filters naming ranges by name), columns of words a chart
 *  goes along, fields of numbers it draws, and the table's ranges. */
export interface AnalyseLists {
  views: TableView[];
  charts: TableChart[];
  words: string[];
  fields: ChartField[];
  ranges: string[];
}

export const tableAnalyse = (table: string) => invoke<AnalyseLists>('table_analyse', { table });

/** What a check tests (decision 0117, workstream 4). */
export type CheckKind = 'no_rows' | 'total' | 'balances';

/** What a total is held against: a number, or another table's total of a field over its own filter. */
export type CheckAgainst = { number: number } | { table: { table: string; name: string; field?: string; when?: Record<string, string> } };

/** A check kept on a table: saved by `table.save_check`, taken off by `table.remove_check`. */
export interface TableCheck {
  id: string;
  name: string;
  kind: CheckKind;
  when?: Record<string, string>;
  field?: string;
  against?: CheckAgainst;
  /** A percent of the other total, or an amount in the field's unit; none is exactly. */
  within?: { amount: number; percent: boolean };
}

/** A check worked out: whether it passes, what it found in words, the rows behind it, and a total's two totals. */
export interface CheckResult {
  check: TableCheck;
  outcome: 'passes' | 'fails' | 'cant_tell';
  said: string;
  rows: number;
  ours?: number;
  theirs?: number;
  unit: string;
}

export const tableChecks = (table: string) => invoke<CheckResult[]>('table_checks', { table });

/** One of the lines a schedule asks of a table (0117, workstream 5). */
export interface ReadyCheck {
  line: 'levels' | 'nodes' | 'positions' | 'quantities' | 'qualities';
  title: string;
  ok: boolean;
  said: string;
  fields?: string[];
  /** The first repeated or blank rows, counted from 0. */
  rows?: number[];
  /** A filter picking the first node named twice, for the Grid to open on (workstream 5b). */
  when?: Record<string, string>;
}

/** Whether a schedule can map a table: its lines (levels, nodes, positions, coal and waste, qualities), what's missing, its schedule fields, its failing checks. */
export interface ScheduleReady {
  ready: boolean;
  lines: ReadyCheck[];
  missing: string[];
  schedule_fields: string[];
  checks_failing: number;
  said: string;
}

export const tableScheduleReady = (table: string) => invoke<ScheduleReady>('table_schedule_ready', { table });

/** The rows behind a check, by its name or id: the first `limit` with the field it reads, and their solids. */
export const tableCheckRows = (table: string, check: string, limit = 200) => invoke<MarkRows>('table_check_rows', { table, check, limit });

/** Every block of a reserves table's case at one step (Tables and scripts plan, decision 10), as a grid. */
export interface StepGrid {
  /** The step the units are after: `as input` for none. */
  step: string;
  /** The levels above the seam, which make a column. */
  upper: string[];
  /** Block columns run to the step. */
  columns: number;
  /** Columns that stopped before the step, each with why. */
  stopped: string[];
  grid: Grid;
}

/** The units after `step` steps (0, the columns as input) for every block of the table's case, run on what's saved. */
export const reservesStepGrid = (object: string, step: number, ask: GridAsk) => invoke<StepGrid>('reserves_step_grid', { object, step, ask });

/** A node of a reserves table's tree of levels (decision 0075): its level values, label, leaves under it and children. */
export interface ReservesNode {
  path: string[];
  label: string;
  leaves: number;
  /** The coal tonnes under it, the leaves' added up; null where the table has none. */
  coal: number | null;
  /** On the root: the field the tonnes are of (Scheduled, else ROM, else Insitu coal tonnes). */
  coal_of?: string;
  children: ReservesNode[];
}

/** One column of a node's breakdown: the node's total (depth 0), a child (1), or an opened child's child (2, …). */
export interface BreakdownColumn {
  label: string;
  path: string[];
  depth: number;
  leaves: number;
  opens: boolean;
  open: boolean;
}

/** One field of a breakdown, a value per column added up by its rule; a field of words has words instead. */
export interface BreakdownField {
  column: string;
  folders: string[];
  name: string;
  unit: string;
  values: (number | null)[];
  words: (string | null)[] | null;
}

export interface Breakdown {
  levels: string[];
  /** The one of them that's the seam, by its mark or its name (decision 0159). */
  seam: string | null;
  node: string[];
  columns: BreakdownColumn[];
  fields: BreakdownField[];
  /** Leaves past the first 5,000 not shown, broken down to its leaves (decision 0121, question 1). */
  hidden: number;
}

export const reservesTree = (object: string, when: Record<string, string> = {}) => invoke<ReservesNode>('reserves_tree', { object, when });
/** A reserves table's leaves as attributes, a leaf a row: what the filter box counts to tick (decision 0088). */
/** A field set of the Reserves case tab's units table a planner named (Reserves case plan, decision 12). */
export interface FieldSet {
  name: string;
  fields: string[];
}

/** The units table's field sets a planner named, saved with the project. */
export const fieldSets = () => invoke<FieldSet[]>('field_sets');
/** The units table's field sets in place of those there: display state, saved with the project, not undone. */
export const setFieldSets = (sets: FieldSet[]) => invoke<FieldSet[]>('set_field_sets', { sets });
/** The Tables side's tabs and their layout as kept with the project (decision 0117, decision 4); none at first. */
export const tableTabs = () => invoke<unknown | null>('table_tabs');
/** The Tables side's tabs and their layout, kept with the project: display state, never a revision. */
export const setTableTabs = (layout: unknown) => invoke<void>('set_table_tabs', { layout });

export const reservesFilterRows = (object: string) => invoke<Record<string, boolean | number | string>[]>('reserves_filter_rows', { object });
/**
 * A reserves table's node with its fields down the side and across its children, each in `open` opened; or, with
 * `leaves`, every leaf under it in stack order with no subtotals.
 */
/** With `revision`, the table as it was then while undo keeps it: the numbers before a Run (decision 0121, ws5). */
export const reservesBreakdown = (object: string, node: string[], open: string[][], leaves = false, when: Record<string, string> = {}, revision: number | null = null) =>
  invoke<Breakdown>('reserves_breakdown', { object, node, open, leaves, when, revision });
/** The solids a reserves table's node was made from, to select. */
/** A node's solids (decisions 0075, 0090): those on the table's leaves under it, and with `when` on the leaves it keeps. */
export const reservesSolids = (object: string, node: string[], when?: Record<string, string>) => invoke<string[]>('reserves_solids', { object, node, when });
/** The moves a table's last run made under a node of its tree (decision 0115, 5d), sent apart from its other details. */
export const tableMoves = (object: string, node: string[], limit: number) => invoke<MovesUnder>('table_moves', { object, node, limit });
/** Where a table's material ended under a node of its tree (decision 0115, 5d). */
export const tableBalance = (object: string, node: string[]) => invoke<TableBalance>('table_balance', { object, node });
/** Where a solid sits in a reserves table, or null if it isn't in it. */
export const reservesNodeOf = (object: string, solid: string) => invoke<string[] | null>('reserves_node_of', { object, solid });

/** A unit of a block's column after a step (decision 0075, 5b): its id, kept through the steps, its labels and values. */
export interface ColumnUnit {
  id: number;
  horizon: string;
  material: string;
  seam: string;
  bench: string | null;
  /** For a joined unit, its benches and their shares. */
  joined: [string, number][];
  became: string | null;
  section: string | null;
  rom: string | null;
  /** A value a field; null where it has none. */
  values: Record<string, number | null>;
  /** Its words by word field (Waste allocation plan, decision 2); left out where it has none. */
  words?: Record<string, string>;
}

/** A parameter a built-in step read for a unit (decision 0081): what it found, and the table (its place in `tables`) and row. */
export interface ParamRead {
  unit: number;
  column: string;
  value: number | null;
  text: string | null;
  table: number | null;
  row: number | null;
}

/**
 * The column after one step, and what the step said of it; with, for the notebook (decision 0081), what the step is: its
 * rule in words (built in) or its filter and script (a formula), the units it took, and the parameters it read.
 */
export interface ColumnStep {
  step: string;
  /** The add-on dataflow the step came from (Table setup plan, decision 2), where it isn't the main dataflow's. */
  dataflow?: string;
  units: ColumnUnit[];
  said: string[];
  kind: 'input' | 'built_in' | 'formula' | 'allocation';
  rule: string;
  when: Record<string, string>;
  source: string | null;
  fits: number[];
  reads: ParamRead[];
  /** A built-in step's arithmetic, unit by unit (decision 0082); none for a formula or the column as input. */
  workings: Working[];
  /** What the step wrote to the reserves table for this column, a folder each (decision 0084); the column as input writes Imported. */
  writes: StepWrite[];
  /** The fields of the units the step reads (decision 0084): a built-in step's as declared, a formula's off its source. */
  fields_read: string[];
  /** The moves the step made in this column (decision 0115, 5d), in the order made; none for a step that moves nothing. */
  moves?: TableMove[];
  /** Where the column's material stands after the step, BCM by destination in words, the underburden apart (`underburden: ground`). */
  ends: Record<string, number>;
}

/**
 * A move a step made (decision 0115): the block column it was made in (`Base › Pit › 3 › B1`), the unit it came off, where
 * it went in words (`loss (roof) into 1 waste A`) and into which unit, BCM and tonnes, the step, the line and the
 * parameter rows read.
 */
export interface TableMove {
  column: string;
  from: string;
  to: string;
  into?: string;
  bcm: number;
  tonnes?: number;
  step: string;
  line?: number;
  read?: string;
}

/** Moves of one step to one destination (without the section it went into), added up; tonnes where each had a density. */
export interface MoveGroup {
  step: string;
  to: string;
  count: number;
  bcm: number;
  tonnes: number | null;
}

/** The moves under a node of a table's tree: how many, the first few asked for, and all of them by step and destination. */
export interface MovesUnder {
  count: number;
  moves: TableMove[];
  groups: MoveGroup[];
}

/** Where a table's material ended under a node (decision 0115): BCM by destination, their total (the blocks' in situ), the underburden apart. */
export interface TableBalance {
  ends: Record<string, number>;
  total: number;
  underburden: number;
  columns: number;
  moves: number;
}

/** What a step wrote to one folder of the reserves table (decision 0084): the units its pieces came from, or went onto, and the volume. */
export interface StepWrite {
  folder: string;
  units: number[];
  volume: number;
}

/**
 * A line of a built-in step's arithmetic for a unit (decision 0082): what was worked out or tested, the numbers that went
 * in, what it came to (none for a test) and what followed.
 */
export interface Working {
  unit: number;
  what: string;
  sum: string;
  value: number | null;
  measure: string;
  then: string | null;
}

/** A field of a block's column, in the dataflow's order, with its unit and kind. */
export interface ColumnField {
  name: string;
  unit: string;
  kind: string;
  /** Its rule, the one its column in a table shows (decision 0129): how it adds up over a group of units. */
  rule?: FieldRule;
}

/** A reserves table's block column run again step by step, with what has changed since the table was made. */
export interface ColumnSteps {
  column: string[];
  case: string;
  dataflow: string;
  /** The saved dataflow's id: where its formulas are edited. */
  dataflow_id: string;
  fields: ColumnField[];
  /** The parameter tables read, in order, by name: what a read's `table` counts in. */
  tables: string[];
  /** Each of those tables' ids, where it's an object of the project: where a setting read is edited (decision 0082, point 7). */
  table_ids: (string | null)[];
  /** The column's block solids by name, top down: what the column as input is made of (decision 0084). */
  blocks: string[];
  /** The seam model whose stack orders the column; null where the run gave its own stack. */
  model: string | null;
  /** How many horizons the stack holds. */
  horizons: number;
  /** Run on anything given as edited, not as saved. */
  edited: boolean;
  /** What it was run on as edited, by name: the dataflow and the parameter tables it reads (decision 0082). */
  unsaved: string[];
  /** The edited dataflow's worked examples that don't hold, each with its step and test: run anyway (decision 0081). */
  failing: string[];
  steps: ColumnStep[];
  changed: string[];
}

/**
 * Open its column: the block column a reserves table's node sits in, run again through its dataflow, every step; with
 * `dataflow`, through that dataflow as edited, not the one saved (decision 0081).
 */
export const reservesColumn = (object: string, node: string[], dataflow: Dataflow | null = null, tables: [string, ParameterTable][] = []) =>
  invoke<ColumnSteps>('reserves_column', { object, node, dataflow, tables: tables.length ? tables : null });
/** A notebook cell's formula traced on one unit (by id), the column run up to it: `step` 1 is the first after the column as input. */
/**
 * The settings to run a reserves table's blocks under `only` again into it (decision 0085): its own run's, read from the
 * log; [] every block, a column's path its block, the path less its last word its strip. Run them with `reserves.run`.
 */
export const reservesRerunParams = (object: string, only: string[]) => invoke<Record<string, unknown>>('reserves_rerun_params', { object, only });
export const reservesColumnTrace = (object: string, node: string[], step: number, unit: number, dataflow: Dataflow | null = null, tables: [string, ParameterTable][] = []) =>
  invoke<FormulaTrace>('reserves_column_trace', { object, node, step, unit, dataflow, tables: tables.length ? tables : null });

/** One step's time over the whole case (Reserves case plan, decision 9): 0 the blocks as read, 1 the first step. */
export interface StepTime {
  step: number;
  name: string;
  ms: number;
}

/** A group of units or a folder written, added up: each field by its own rule, its tonnes as the table works them. */
export interface CaseTotals {
  group: string;
  count: number;
  values: Record<string, number | null>;
  tonnes: number | null;
}

/** What a step said over the case: units and volume, or a check and the blocks it names. */
export interface SaidTotal {
  what: string;
  units: number;
  volume: number | null;
  blocks?: string[];
}

/** No ground made or lost at a step (decision 8). */
export interface CaseBalance {
  volume_in: number;
  volume_now: number;
  added: number;
  worst: number;
  balanced: boolean;
  unbalanced: string[];
}

/** The whole case at a step (Reserves case plan, decisions 8 and 9). */
export interface StepTotals {
  table: string;
  step: number;
  name: string;
  steps: string[];
  columns: number;
  stopped: string[];
  fields: ColumnField[];
  units: CaseTotals[];
  written: CaseTotals[];
  said: SaidTotal[];
  balance: CaseBalance;
  ran_from: number | null;
  ran: StepTime[];
  kept_mb: number;
}

/** What a step did to one block column, for the block map: the volume it moved and wrote, its coal before and after. */
export interface ColumnDid {
  path: string[];
  stopped: string | null;
  moved: number;
  written: number;
  coal_before: number;
  coal_after: number;
}

/** The Reserves case tab at a step: the case as saved, as edited where there are edits, and each block column. */
export interface CaseStepView {
  saved: StepTotals;
  now: StepTotals | null;
  blocks: ColumnDid[];
  /** The case through every step as saved, and as edited where there are edits (the flow). */
  saved_flow: FlowStep[];
  now_flow: FlowStep[] | null;
}

/** Units of one material and what became of them over the whole case after a step: `coal` lost to `loss` (`roof`). */
export interface FlowGroup {
  material: string;
  became: string | null;
  detail: string;
  units: number;
  volume: number;
  tonnes: number | null;
}

/** The case after a step (0 its blocks as read), its units by material and what became of them. */
export interface FlowStep {
  step: number;
  name: string;
  groups: FlowGroup[];
  stopped: number;
}

/** One of a case's dataflows as it stands (decision 6): its range, its last run and whether it's up to date, and why not. */
export interface DataflowState {
  dataflow: string;
  name: string;
  reserves: boolean;
  range?: Record<string, string>;
  run: string | null;
  ran: string | null;
  up_to_date: boolean;
  why: string[];
  /** The settings tables it reads, by name, in the order read. */
  tables: string[];
}

/** A case, a reserves table, and its dataflows in run order, the reserves dataflow first. */
export interface CaseState {
  table: string;
  name: string;
  dataflows: DataflowState[];
}

export const caseState = (table: string) => invoke<CaseState>('case_state', { table });

/** A case's headline figures, its table's own summary columns added up: tonnes, BCM and BCM/t; null where it hasn't one. */
export interface CaseHeadline {
  table: string;
  name: string;
  base: boolean;
  insitu_coal: number | null;
  rom_coal: number | null;
  rom_waste: number | null;
  strip_ratio: number | null;
}

/** Every reserves table's headline figures, Base marked: the first named … Base, else the first. */
export const caseHeadlines = () => invoke<CaseHeadline[]>('case_headlines');

/** A table as the Tables front screen lists it (decision 0117, decision 3). */
export interface TableListed {
  id: string;
  name: string;
  /** Its levels, top down. */
  levels: string[];
  rows: number;
  /** Its inputs in words, in order: `solids`, `a CSV`, `rows by hand`, `another table`. */
  inputs: string[];
  /** Its steps in words, in order. */
  steps: string[];
  /** When a run last wrote it, milliseconds since 1970; null if nothing has run on it. */
  last_run_unix_ms: number | null;
  /** How many checks it keeps (0117, workstream 4), the names of those failing now, and how many can't tell. */
  checks: number;
  checks_failing: string[];
  checks_cant_tell: number;
  /** Whether a schedule can map it (0117, workstream 5), the short words of what's missing, and the whole in words. */
  schedule_ready: boolean;
  schedule_missing: string[];
  schedule_said: string;
  /** `calendars` or `downtime` for one of those, which opens as a plain grid (0147); null for any other. */
  plain: 'calendars' | 'downtime' | null;
}

/** One run a table's Run makes (decision 0117, decision 8): the command, its settings, the step it is, in words. */
export interface PlannedRun {
  command: string;
  params: Record<string, unknown>;
  /** The step of the table's list, from 0; null for reading its solids, which Run does itself. */
  step: number | null;
  what: string;
}

/** An input as its Inputs sheet shows it (decision 0117, decision 6; 0121, decision 7). */
export interface TableInputView {
  /** `solids`, `a CSV`, `rows by hand`, `another table`. */
  kind: string;
  /** What its rows say in the `input` column. */
  label: string;
  detail: string;
  rows: number;
  /** `csv`: read again from its file; `solids`: Take in again; empty: nothing to read again. */
  refresh: string;
  /** How it fills each of the table's levels (decision 0118); a reserves table's solids, how many have each (0160). */
  levels: LevelFill[];
  /** What a reserves table's solids have to fill a level with, where that isn't the table's own fields. */
  columns?: string[];
  /** Whether a column can be picked to fill a level (`table.input_levels`): solids and a CSV read before 0124. */
  picks: boolean;
  /** A CSV read through a mapping (decision 0124): its mapping says how each level is filled. */
  mapped: boolean;
  /** Whether Its mapping… can open it: a CSV read from a file. */
  mappable: boolean;
}

/** How an input fills one level (decision 0118): the column that does, picked or of its name, and its rows with a word there and without. */
export interface LevelFill {
  level: string;
  from: string | null;
  filled: number;
  without: number;
}

/** A step of a table's list as `table.add_step` and `table.set_step` take it. */
export type RunStep =
  | { kind: 'interrogate'; model: string; seam_attribute?: string; variables?: string[]; weights?: Record<string, string[]>; prefix?: string }
  | { kind: 'reserves'; dataflow: string; add_ons?: string[]; tables?: string[]; model?: string; stack?: string[]; parameters?: ParameterTable; sources?: Record<string, FieldSource> }
  | { kind: 'rows'; dataflow: string; tables?: string[]; range?: Record<string, string> }
  | { kind: 'script'; script: string; parameters?: string[] };

/** A step as its Dataflow sheet shows it. */
export interface TableStepView {
  kind: string;
  detail: string;
  step: RunStep;
}

/** A table's inputs and steps for its Inputs and Dataflow sheets, names filled in (decision 0117, decision 2). */
export interface BuildView {
  table: string;
  name: string;
  rows: number;
  inputs: TableInputView[];
  steps: TableStepView[];
}

export const tableBuildView = (table: string) => invoke<BuildView>('table_build_view', { table });

/** What Run on a table will run, in order; with `only` (a block or strip), its reserves dataflow on those blocks. */
export const tableRunSteps = (table: string, only: string[] = []) => invoke<PlannedRun[]>('table_run_steps', { table, only });

/** Every table of the project, the Objects table's own formulas left out, in the project's order. */
export const tablesList = () => invoke<TableListed[]>('tables_list');

/** A calendars or downtime table as a plain page (0147): its rows, who reads it, and the names a downtime row may be for. */
export interface PlainTableView {
  table: SetupTableView;
  readers: { id: string; name: string }[];
  who: string[];
}

/** The table as a plain page, or null when it isn't a calendars or downtime table. */
export const plainTable = (table: string) => invoke<PlainTableView | null>('plain_table', { table });

/** A project on the start page's list, still where it was: its file's size, null for an older project folder. */
export interface ProjectThere {
  bytes: number | null;
}

export const projectThere = (path: string) => invoke<ProjectThere | null>('project_there', { path });

/** The starter dataflow and its settings table from a seam model (0073), for New case with no dataflow in the project. */
export const dataflowStarter = async (model: string, name: string): Promise<{ dataflow: string; parameters: string; summary: ProjectSummary }> => {
  if (!running.start('make the starter dataflow', performance.now())) throw new Error(waitingOn() ?? 'Waiting on a run');
  try {
    const reply = await invoke<{ dataflow: string; parameters: string; changes: ProjectChanges }>('dataflow_starter', { model, name });
    return { dataflow: reply.dataflow, parameters: reply.parameters, summary: await summaryAfter(reply.changes) };
  } finally {
    running.end();
  }
};

/** One step of a row dataflow: a formula on each row or a table script, what it reads and the fields it sets. */
export interface RowStepInfo {
  name: string;
  kind: 'formula' | 'table';
  script: string;
  when?: Record<string, string>;
  reads: string[];
  sets: string[];
}

/** A row dataflow's column at a step, added up over its range before and after the step and as the last run left it. */
export interface RowColumnAt {
  field: string;
  column: string;
  unit: string;
  rule: FieldRule | null;
  words: boolean;
  before: number | null;
  after: number | null;
  last_run: number | null;
}

/** A row in a row dataflow's range, its columns before and after the step in the order of `columns`. */
export interface RowAt {
  row: number;
  label: string;
  before: (number | string | null)[];
  after: (number | string | null)[];
}

/** A case's row dataflow at a step (0 before its first): its steps, range, rows before and after, settings tables. */
export interface RowDataflowAtStep {
  table: string;
  dataflow: string;
  name: string;
  step: number;
  steps: RowStepInfo[];
  range?: Record<string, string>;
  rows_in_range: number;
  outside: number;
  columns: RowColumnAt[];
  rows: RowAt[];
  tables: [string, string][];
  stopped: string[];
  said: string[];
  ms: number;
}

/** A row dataflow of a case at a step, on what's saved or as edited (`edited`, the dataflow itself; `tables`). */
export const rowDataflowStep = (table: string, dataflow: string, step: number, edited: Dataflow | null = null, tables: [string, ParameterTable][] = []) =>
  invoke<RowDataflowAtStep>('row_dataflow_step', { table, dataflow, step, edited, tables: tables.length ? tables : null });

/**
 * A reserves table's case at step `step` (0 its blocks as read), kept between asks as saved and as edited (`dataflow`,
 * `tables`), each run again from the first step a change reaches. Nothing goes in the project.
 */
export const reservesCaseStep = (table: string, step: number, dataflow: Dataflow | null = null, tables: [string, ParameterTable][] = []) =>
  invoke<CaseStepView>('reserves_case_step', { table, step, dataflow, tables: tables.length ? tables : null });

/** One folder a seam model reads its grids from, with how many of them are there (decision 0058, stage 4). */
export interface FolderCheck {
  folder: string;
  files: number;
  missing: number;
}

/** A seam model's grid files checked where they are now. */
export interface ModelLinks {
  object: string;
  name: string;
  folders: FolderCheck[];
  /** Files whose content differs from when the model was built. */
  changed: string[];
}

export interface LinksReply {
  /** What opening did: models relinked to grid folders found beside the project, and folders found neither way. */
  notes: string[];
  /** What opening converted, a line a table saved before (Fields and levels in the app plan, decision 6). */
  converted: string[];
  models: ModelLinks[];
}

/** Every seam model's grids checked where they are now. */
export const checkLinks = () => invoke<LinksReply>('check_links');

/** One of a table's levels and its positions in order (Nodes and fields plan, decision 1). */
export interface TableLevel {
  name: string;
  positions?: string[];
  /** Its positions are the record (decision 0119): a word a row brings off the list is said, never added. */
  fixed?: boolean;
  /** Its default word (decision 0129): where a solid with no word for the level is placed. Kept unless given; '' for none. */
  default?: string;
  /** Marked as the level a block's rows stack under, or as not it (decision 0159); unmarked, one named Seam or Horizon is. */
  seam?: boolean;
}

/** A word rows hold for a Fixed level that isn't on its list ("" for none), and the rows, counted from 0 (0119). */
export interface OffList {
  level: string;
  word: string;
  rows: number[];
}

/** A table's fraction set: washability by density fraction (decision 6). */
export interface FractionSet {
  name: string;
  cuts: number[];
  qualities?: string[];
}

/** One field as the Fields dialog shows it (Fields and levels in the app plan, decision 3). */
export interface FieldView {
  name: string;
  unit: string;
  kind: 'written' | 'source' | 'entered' | 'calculated';
  text: boolean;
  rule: FieldRule | null;
  basis: Basis | null;
  /** A tonnage or weighted quality with no basis. */
  needs_basis: boolean;
  /** Adds up, so it can be a weight. */
  adds_up: boolean;
}

/** A table's levels and fields for the Levels and Fields dialogs. */
export interface TableModelView {
  levels: TableLevel[];
  /** Positions a run added since the levels were set: [level, word]. */
  new_positions: [string, string][];
  /** Rows off a Fixed level's list (0119). */
  off_lists: OffList[];
  /** How many rows hold each level's positions, in order: 0 is an empty node, named before the design (0119). */
  rows_at: number[][];
  /** The first row holding each level's positions, in order; null for an empty node (0119). */
  first_at: (number | null)[][];
  /** Words columns that could be a level. */
  words: string[];
  fields: FieldView[];
  fraction_sets: FractionSet[];
  /** The horizons top down the table's setup stacks them in. */
  horizons: string[];
  /** The reserves dataflow that places the table's blocks, by name, and the levels it writes: their default words are
   * its own, shown here and changed there (decision 0129). Null on any other table, where they're set on the table. */
  defaults_from: [string, string[]] | null;
}

export const tableModel = (table: string) => invoke<TableModelView>('table_model', { table });
/** The Edit schema sheet's check before Apply (decision 0118): `table.schema` worked out on a copy, nothing written; what
 * it would do, or the first refusal (thrown) naming its row. */
export const tableSchemaCheck = (table: string, schema: Record<string, unknown>) => invoke<string[]>('table_schema_check', { table, schema });
/** The schema as text (decision 0118, workstream 4): a line for the levels, then a line a field; and Copy for AI's brief. */
export const tableSchemaText = (table: string) => invoke<{ text: string; brief: string }>('table_schema_text', { table });
/** Text read as one `table.schema` change, checked on a copy: the change Apply sends and what it would do; a line or row
 * refused is thrown. */
export const tableSchemaFromText = (table: string, text: string) => invoke<{ schema: Record<string, unknown>; said: string[] }>('table_schema_from_text', { table, text });
/** A level's positions as typed (decision 0119): a list, a range (`1-20`, `B01-B12`) or a column pasted from Excel, in
 * order; a word twice or a range past 10,000 is thrown, named. */
export const levelPositions = (text: string) => invoke<string[]>('level_positions', { text });

/** A library file's item (Recipe and library plan, decision 4): its name, what it's for, its revision and what it holds. */
export interface LibraryItem {
  name: string;
  note?: string;
  revision: number;
  saved?: string;
  /** It comes with the app, not from the library file (decision 0161). */
  shipped?: boolean;
  body: { kind: 'parameter_table' | 'dataflow' | 'recipe' } & Record<string, unknown>;
}
/** What a library item is, in words: as the engine's `LibraryItem::kind`. A template is written in the file as `recipe`, as it
 * was before it held formulas and scenarios (decision 0158). */
export const libraryKind = (i: LibraryItem) => (i.body.kind === 'parameter_table' ? 'parameter table' : i.body.kind === 'recipe' ? 'template' : i.body.kind);
/** A part of a template that can be taken without the others (decision 0158). */
export type TemplatePart = 'structure' | 'dataflow' | 'formulas' | 'analysis' | 'scenarios';
/** What a field a template reads may be matched to on a table: a level or a column. */
export interface FieldChoice {
  name: string;
  unit: string;
  words: boolean;
}
/** A field a template reads, what reads it, and where it goes on the table: none is left as it's written. */
export interface FieldMatch {
  name: string;
  unit?: string;
  words?: boolean;
  read_by: string[];
  to: string | null;
}
/** A template noted on the table it was put on, in its `templates` attribute: for the library's next revision of it. */
export interface TemplateAdded {
  item: string;
  revision: number;
}
/** What saving a table as a template would keep, and what it wouldn't, a line each. */
export interface TemplateHolds {
  holds: string[];
  left: string[];
}
/** Add from library previewed (decision 5): each key and where it goes, what it could go to, the rows in and left out. */
export interface AddPreview {
  item: string;
  revision: number;
  kind: string;
  note: string;
  keys: { key: string; to: string | null }[];
  choices: string[];
  rows_in: number;
  rows_left: string[];
  /** A template's: what it holds, the parts it has to take, and its fields with what each may go to (decision 0158). */
  holds?: string[];
  parts?: TemplatePart[];
  fields?: FieldMatch[];
  field_choices?: FieldChoice[];
}
/** What Update from library would do (decision 6): rows the library changed, the table changed, and both. For a template
 * (decision 0158), its formulas, views, charts, checks and scenarios' tables, and what there is to say of taking it. */
export interface LibraryChanges {
  item: string;
  from: number;
  to: number;
  library: string[];
  local: string[];
  both: string[];
  said?: string[];
}
/** Two tables compared (decision 8): the recipe's differences, then the totals that differ. */
export interface TableComparison {
  recipe: string[];
  totals: { field: string; a: number | null; b: number | null }[];
}
/** One of a table's recipe objects (decision 1): its own or not, and the library item it came from. */
export interface OwnObject {
  id: string;
  name: string;
  kind: string;
  library_item: string | null;
  library_revision: number | null;
  owned: boolean;
  /** A parameter's rows and columns, and the folder it's kept in (decision 0157). */
  rows: number | null;
  columns: number | null;
  folder: string | null;
}
/** A library file's items, the latest of each; an empty list for a file not made yet. */
export const libraryItems = (library: string) => invoke<LibraryItem[]>('library_items', { library });
/** Add from library previewed; `parts` those of a template to take, all of them where it's empty. */
export const libraryAddPreview = (table: string, library: string, item: string, map: Record<string, string | null>, parts: TemplatePart[]) => invoke<AddPreview>('library_add_preview', { table, library, item, map, parts });
/** Something a template reads off a pit's blocks (decision 0160): a level, whether it's coal or its place in the stack, or a
 * field's attribute; and what gives it here. */
export interface BlockRead {
  name: string;
  level: boolean;
  default?: string;
  words: boolean;
  fields?: string[];
  from: string | null;
  /** The seam model gives it as the blocks are interrogated, so none has it yet. */
  interrogated: boolean;
  /** Measured off each solid as the table runs, as none has a volume yet (decision 0161). */
  measured: boolean;
  blocks: number;
}
/** What a template reads off a pit's blocks, and what those and its seam model have to give. */
export interface BlockReads {
  blocks: number;
  reads: BlockRead[];
  attributes: string[];
  variables: string[];
  interrogates: boolean;
  wants_model: boolean;
}
/** What a library template reads, matched to these solids and this seam model: as `asked`, else by name. */
export const templateReads = (library: string, item: string, solids: string[], model: string | null, asked: Record<string, string>) => invoke<BlockReads>('template_reads', { library, item, solids, model, asked });
/** What saving a table as a template would keep, and what it wouldn't; refused where it has nothing to keep. */
export const templateHolds = (table: string) => invoke<TemplateHolds>('template_holds', { table });
/** Save to library (decision 7): one of the table's objects, or with none the table as a template; the revision written. */
export const librarySave = (library: string, table: string, object: string | null, name: string, note: string) => invoke<number>('library_save', { library, table, object, name, note });
/** One of a table's parameter tables against the library, or a table's template, named by `item`. */
export const libraryChanges = (object: string, library: string, item: string | null = null) => invoke<LibraryChanges>('library_changes', { object, item, library });
export const tableCompare = (a: string, b: string) => invoke<TableComparison>('table_compare', { a, b });
export const tableRecipe = (table: string) => invoke<OwnObject[]>('table_recipe', { table });
/** One of a table's ranges (decision 0113): a named filter by its words or the nodes picked, what it holds now. */
export interface RangeView {
  id: string;
  name: string;
  /** Its words, other ranges by name; empty for one of picked nodes. */
  words: Record<string, string>;
  /** The node keys picked, `3_B1 @ Pit › 3 › B1`; empty for one of words. */
  picked: string[];
  /** What it is in a few words. */
  said: string;
  /** The nodes it holds now, by name. */
  nodes: string[];
  /** Keys picked that the table no longer has: kept and listed. */
  missing: string[];
  /** Where it's used: its Input, a row dataflow's range, a step, another range. */
  used_by: string[];
}
export const tableRanges = (table: string) => invoke<RangeView[]>('table_ranges', { table });
/** One block set beside the design by name (decision 0114): the design's solid and the table's, with their volumes. */
export interface TakeItem {
  name: string;
  design: string | null;
  own: string | null;
  design_volume: number | null;
  table_volume: number | null;
}
/** A table's own solids set beside the design (decision 0114): five groups by block name, and how many are the same. */
export interface TakeInChanges {
  table: string;
  /** The design layers by name, and the words (ranges by name), it was set beside. */
  layers: string[];
  filter: Record<string, string>;
  moved: boolean;
  added: TakeItem[];
  gone: TakeItem[];
  design: TakeItem[];
  table_changed: TakeItem[];
  both: TakeItem[];
  same: number;
  twice: string[];
}
/** Where a table took its solids in from (decision 0114): layer ids, words with its ranges by id, and whether moved. */
export interface TakenFrom {
  layers?: string[];
  filter?: Record<string, string>;
  moved?: boolean;
}
/**
 * The five groups, from where the table took its solids in, or other layers and words (ranges by name) asked in their
 * place: then `from` is them as `table.take_in_again` keeps them.
 */
export const takeInChanges = (table: string, from: { layers: string[]; filter: Record<string, string> } | null = null) =>
  invoke<{ changes: TakeInChanges; from: TakenFrom | null }>('take_in_changes', { table, from });
/** The table and node one of a table's own solids belongs to (decision 0114, point 8); null for any other solid. */
export interface SolidTable {
  table: string;
  name: string;
  node: string[];
  /** The ROM coal on its leaf at the table's last run (t), where it's the only coal solid there. */
  rom_t: number | null;
}
export const solidTable = (solid: string) => invoke<SolidTable | null>('solid_table', { solid });
/** Saves to `path` (a `.zdp` file), or to the file last opened or saved. */
export const saveProject = (path?: string) => invoke<SaveReply>('save_project', { path: path ?? null });
export const setLayerVisible = async (layer: string, visible: boolean) =>
  (idle(), summaryAfter(await invoke<ProjectChanges>('set_layer_visible', { layer, visible })));
/** The schedule's table out of date since it ran (0123, SS5), in words; null when it isn't. */
export const scheduleTableState = (schedule: string) => invoke<string | null>('schedule_table_state', { schedule });
/** Puts `side`'s own list of what's on show in front (0123, SS5): the layers' ticks and hidden objects it last left. */
export const showSide = async (side: 'design' | 'schedule') => (idle(), summaryAfter(await invoke<ProjectChanges>('show_side', { side })));
export const setObjectsVisible = async (objects: string[], visible: boolean) =>
  (idle(), summaryAfter(await invoke<ProjectChanges>('set_objects_visible', { objects, visible })));
/** A layer's filter (decision 0088): attribute or measure name to the list it may hold; {} takes it away. Display state. */
export const setLayerFilter = async (layer: string, when: Record<string, string>) =>
  (idle(), summaryAfter(await invoke<ProjectChanges>('set_layer_filter', { layer, when })));
/** A reserves table's leaves filter in the view (decision 0090); null takes it away. Display state. */
export const setReservesFilter = async (filter: ReservesFilter | null) =>
  (idle(), summaryAfter(await invoke<ProjectChanges>('set_reserves_filter', { filter })));
/** Every attribute of what's on a layer and the layers under it, an object a row: what the filter box counts. */
export const layerAttributes = (layer: string) => invoke<Record<string, boolean | number | string>[]>('layer_attributes', { layer });
/** What one input of a workflow step finds before its filter, as the case sees it, an object a row with its measures. */
export const workflowInputRows = (workflow: string, step: number, input: string, caseName?: string) =>
  invoke<Record<string, boolean | number | string>[]>('workflow_input_rows', { workflow, step, input, case: caseName });

/** A legend's row (decision 0140): its solids and amounts are what's on show on it, or would be were it not hidden. */
export interface LegendRow {
  key: RowKey;
  label: string;
  /** None, the layer's own. */
  colour: Rgb | null;
  solids: number;
  bcm: number;
  tonnes: number | null;
  hidden: boolean;
}
/** A field's legend over what's coloured by it. */
export interface LegendView {
  field: string;
  unit: string;
  kind: 'words' | 'numbers' | 'dates' | 'own';
  /** A number's cut-offs, and whether a planner typed them. */
  cuts: number[];
  typed: boolean;
  dates: DateStep | null;
  /** Whole numbers that read as names or numbers, whichever a planner says. */
  either: boolean;
  /** Its rows run along its ramp. */
  along: boolean;
  /** Added up over each block, or could be; null where it can't. */
  by_block: boolean | null;
  rows: LegendRow[];
  /** The places of the colouring's lines it's for. */
  rules: number[];
  /** How much is at each value, for its cut-offs to be dragged on. */
  chart: { low: number; high: number; bars: number[]; tonnes: boolean } | null;
}
/** Every solid's colour and the legends that say why. */
export interface SolidColours {
  ids: readonly string[];
  /** Each solid's row, counted through every legend in turn. */
  row: Uint32Array;
  legends: LegendView[];
  /** What to know of them: a field gone, a run that's old. */
  said: string[];
  /** The colouring as it stands, each word met given its colour: an edited legend goes back from here, whole. */
  colours: Colours;
  ms: number;
}
let solidIds: { words: Uint32Array; ids: string[] } = { words: new Uint32Array(), ids: [] };
/** Each solid's id from its 16 bytes, those of the last reply again where they're the same: making 140,000 takes longer than reading the rest. */
function solidIdsIn(buffer: ArrayBuffer, solids: number): string[] {
  const words = new Uint32Array(buffer, 0, 4 * solids);
  if (words.length === solidIds.words.length && words.every((w, k) => w === solidIds.words[k])) return solidIds.ids;
  const view = new DataView(buffer);
  const hex = (at: number) => view.getUint32(at).toString(16).padStart(8, '0');
  const ids = Array.from({ length: solids }, (_, k) => hex(16 * k) + hex(16 * k + 4) + hex(16 * k + 8) + hex(16 * k + 12));
  solidIds = { words: words.slice(), ids };
  return ids;
}
export const solidColours = async () => coloursIn(await invoke<ArrayBuffer>('solid_colours'));
/** Every solid's colour as a saved look has it, whatever's on show; nothing changes. */
export const lookColours = async (look: string) => coloursIn(await invoke<ArrayBuffer>('look_colours', { look }));
function coloursIn(buffer: ArrayBuffer): SolidColours {
  const { header } = headerOf<Omit<SolidColours, 'ids' | 'row'> & { solids: number }>(buffer);
  return { ...header, ids: solidIdsIn(buffer, header.solids), row: new Uint32Array(buffer, 16 * header.solids, header.solids) };
}
export interface ColourChoice {
  by: ColourBy;
  label: string;
  /** Its range or how many it has. */
  note: string;
  /** A table's number, that can be added up over the block a solid is in. */
  adds_up: boolean;
}
/** Everything the solids can be coloured by, a group a place it's from. */
export interface ColourChoices {
  groups: { title: string; choices: ColourChoice[] }[];
  coal_and_waste: boolean;
}
export const colourChoices = () => invoke<ColourChoices>('colour_choices');
/** What solids are coloured by, a line a layer and material. Display state, as every one of these is: not a run, not undone. */
export const setColouring = async (rules: ColourRule[]) => (idle(), summaryAfter(await invoke<ProjectChanges>('set_colouring', { rules })));
export const setLegend = async (legend: FieldLegend) => (idle(), summaryAfter(await invoke<ProjectChanges>('set_legend', { legend })));
export const setHiddenRows = async (rows: HiddenRow[]) => (idle(), summaryAfter(await invoke<ProjectChanges>('set_hidden_rows', { rows })));
export const setColourLooks = async (looks: ColourLook[]) => (idle(), summaryAfter(await invoke<ProjectChanges>('set_colour_looks', { looks })));
export const showColourLook = async (name: string) => (idle(), summaryAfter(await invoke<ProjectChanges>('show_colour_look', { name })));

/** Names of a field, to be given the colours its legend has for them: the solids', whether any is coloured by it or not. */
export interface NamesAsked {
  field: string;
  words: readonly string[];
}
/** A colour a name of each field asked about, and the colouring as it stands, a name met first here kept on its legend. */
export const nameColours = (asked: readonly NamesAsked[]) => invoke<{ each: Rgb[][]; colours: Colours }>('name_colours', { asked });

/** Colours objects by RL or their layer, sets their opacity, or both (null leaves it). Display state, not a run. */
export const setLooks = async (objects: string[], colouring: Colouring | null, opacity: number | null) =>
  (idle(), invoke<Display>('set_looks', { objects, colouring, opacity }));
export const setLayerOpacity = async (layer: string, opacity: number) => (idle(), invoke<Display>('set_layer_opacity', { layer, opacity }));
export const setContours = async (contours: Contours) => (idle(), invoke<Display>('set_contours', { contours }));

/** A layer of a Deswik drawing, named as Deswik shows it (levels joined by `\`), and its size unzipped. */
export interface DeswikLayer {
  name: string;
  bytes: number;
}

/** The layers of a Deswik `.dcf`, read from its zip's directory alone (decision 0036). */
export const deswikLayers = (path: string) => invoke<DeswikLayer[]>('deswik_layers', { path });

/** What a Spry project holds to import, listed without unpacking any geometry (decision 0039). */
export interface SpryContents {
  databaseVersion: number;
  /** A table's Solid fields, named by table, folders and field joined by `\`, with how many nodes have a solid. */
  solidFields: { name: string; solids: number; bytes: number }[];
  /** Design layers, folders and layer joined by `\`, with their size as stored. */
  layers: { name: string; bytes: number }[];
}

export const spryContents = (path: string) => invoke<SpryContents>('spry_contents', { path });

/** The session's run log, oldest first: every run (failed ones too), undo, redo, save and open. */
export type LogEntry =
  | ({ event: 'run' } & RunRecord)
  | { event: 'undo' | 'redo'; run: string; at_unix_ms: number }
  | { event: 'saved' | 'opened'; path: string; at_unix_ms: number }
  | ({ event: 'workflow' } & WorkflowRecord);

/** One step of a workflow run (decision 0065). */
export interface StepRun {
  step: number;
  /** Where it is in the order, from 1. */
  position: number;
  command?: string;
  outcome: 'ran' | 'off' | 'paused' | 'refused';
  /** Its command's run in the log. */
  run?: string;
  refused?: string;
  /** What the check before a cut found. */
  checked?: Note[];
  ms: number;
}

/** A workflow run, in the run log after its steps' own runs. */
export type WorkflowRecord = {
  run: string;
  workflow: string;
  name: string;
  /** Base, or one of its cases. */
  case: string;
  from: number;
  steps: StepRun[];
  started_unix_ms: number;
  duration_ms: number;
} & ({ status: 'finished' } | { status: 'paused' | 'refused'; at: number });

const log = new LogStore();

/** The whole run log, fetching only the entries the app hasn't got. */
export const runLog = async () => log.take(await invoke<LogPart>('run_log', { session: log.session, from: log.entries.length }));

/** Validity flags in Seequent Evo vocabulary, with the counts behind them. */
export interface MeshValidity {
  closed: boolean;
  manifold: boolean;
  consistent_winding: boolean;
  non_degenerate: boolean;
  /** Null until a crossing check has run. */
  non_self_intersecting: boolean | null;
  boundary_edges: number;
  non_manifold_edges: number;
  inconsistent_edges: number;
  degenerate_triangles: number;
}

/**
 * A crossing check: pairs of triangles that pass through or fold back onto each other. By the solid
 * rules (decision 0014), faces within the tolerance facing opposite ways and apart are thin instead.
 */
export interface Crossings {
  check: { by: 'search' | 'solid_search'; tolerance: number } | { by: 'lattice' };
  pairs: number;
  /** Where the first pairs cross (up to 100), in world coordinates. */
  at: Vec3[];
  /** Thin pairs (solid rules only): knife edges or hairline gaps, kept as they are. */
  thin: number;
  /** Where the first thin pairs are (up to 100). */
  thin_at: Vec3[];
}

/** A grid file a seam model reads in place, with its fingerprint from when the model was built. */
export interface GridLink {
  file: string;
  fingerprint: { bytes: number; modified_unix_ms: number; checksum: number };
}

export interface Horizon {
  code: string;
  parent: string | null;
  material: string;
  /** Stacked, in order, for solids and reserves. */
  working: boolean;
  roof: GridLink;
  floor: GridLink;
  /** Quality, density and thickness grids by variable code. */
  grids: Record<string, GridLink>;
}

export type IssueKind = 'floor_above_roof' | 'crossing' | 'outside_parent' | 'unpaired' | 'no_density' | 'holes';

/** A problem found when the stack was checked; the grids are never changed to hide it. */
export interface StackIssue {
  kind: IssueKind;
  horizon: string;
  /** The horizon above for a crossing, the parent for outside_parent. */
  other: string | null;
  nodes: number;
  /** Largest overlap in metres; 0 where the issue is not a distance. */
  worst: number;
  /** Easting and northing of the worst node. */
  at: [number, number] | null;
  blocking: boolean;
}

export type WallSide = 'left' | 'right';

export type StepTarget = { kind: 'surface'; id: string } | { kind: 'rl'; rl: number };

/** A step's batter or width: a number typed on the row, or a rule's name. */
export type StepValue = number | string;

/** `condition` is how far the line may move in plan when it's cleaned (m); null leaves it as it is. */
export type ProfileStep =
  /** `ramps` names the ramps that climb this wall, lowest first. `turns` names those of them that turn back before it, on
   * a flat pad across the berm below: each is on the wall before too. */
  | { step: 'project'; to: StepTarget; batter: StepValue; condition: number | null; ramps?: string[]; turns?: string[] }
  | { step: 'berm'; on: StepTarget | null; width: StepValue; register: boolean; condition: number | null; min_bench?: number | null; /** On, off, or left out for the berm to join only boxes within a road's width (0047). */ join?: boolean };

/** The way a road runs along its string. */
export type RampHeading = 'along' | 'back';

/** Which end of a road is where its string crosses. With its end there, the run moves its start along the toe until it comes out there.
 * `line`: it has no string, and carries on the road of its name from where the design below left it on each line. */
export type RampFixed = 'start' | 'end' | 'line';

/** How a road gets past a berm between two walls it climbs: after it, crossing the full berm level and straight across
 * to start up the next wall from its toe, or through it at its grade, with the berm narrowing to nothing at the road. */
export type RampBerm = 'after' | 'through';

/** A road up the walls that name it, on every strip its string crosses. */
export interface Ramp {
  /** What a wall row calls it: a letter, usually. */
  name: string;
  /** A string drawn across the strips. Each line it crosses gets a road. A ramp from the line has none. */
  string?: string | null;
  fixed: RampFixed;
  heading: RampHeading;
  /** Square to the road, in metres. */
  width: number;
  /** Rise over plan run on the inside edge, the pit side, in percent. */
  grade: number;
  /** After the berm if it's left out, as designs saved before it could be set. */
  berm?: RampBerm;
  /** Where it turns back with no box past its top (a flat of 0), how far on from the turn, along the road, the toe of the
   * wall above joins back to the berm's line, in metres. 50 m if it's left out, as designs saved before it could be set. */
  turn_join?: number;
  /** Where it turns back, how far the flat box it turns on runs past its top, in line with it and on the floor on a grid,
   * in metres: the road, the berm and the next road wide. The next road climbs the other way from its near end, straight
   * across the berm from the top, and the wall above goes round the box. Its width if it's left out, as designs saved
   * before it could be set; 0 turns at the top with no box. */
  turn_flat?: number | null;
  /** Where it turns back on a box, the angle in plan between the box's far end and the strip, in degrees, 30 to 90: 90,
   * square across, if it's left out, as designs saved before it could be set. Less flares the far end out past the box,
   * from its back corner to the berm's line past it. */
  turn_end?: number | null;
}

/** One step of the manual builder, as `face.build_step` takes it (decision 0048): a wall from the line, with the roads on
 * it climbing it but for those in `stop`, and new ones in `ramps`; or a berm, with the roads on the line crossing it,
 * turning on it (`turns`) or ending (`stop`), and `join` to make their boxes one pad: on, off, or left out for the berm to
 * join only boxes within a road's width of each other. */
export type BuildOp =
  | { op: 'project'; to: StepTarget; batter: number; condition?: number | null; ramps?: Ramp[]; stop?: string[] }
  | { op: 'berm'; width: number; on?: StepTarget | null; condition?: number | null; turns?: string[]; join?: boolean | null; stop?: string[] };

/** How a step built a line, as the line keeps it in its `build_record` attribute. */
export interface BuildRecord {
  /** The line it was built from, what that lies on, and that line's revision then. */
  from: string;
  from_on: StepTarget;
  from_revision?: number;
  /** The revision the line it made had then (1 if it doesn't say): a later one means it's been edited by hand since. */
  made_revision?: number;
  side: WallSide;
  step: BuildOp;
  run_on?: [number, number];
  condition?: number | null;
}

export type FaceDirection = 'up' | 'down';

export interface FaceProfile {
  name: string;
  direction: FaceDirection;
  /** What a toe registers to: a surface or grid it follows, or an RL it lies flat on. */
  register: StepTarget;
  condition: number | null;
  steps: ProfileStep[];
  ramps?: Ramp[];
}

export interface FaceLine {
  /** One string to run on; or, in its place, `layer`. */
  string?: string;
  /** Every string on this layer (its id) as it stands at each run. */
  layer?: string;
  profile: string;
  side: WallSide;
  /** Past the string's start and end, in metres. */
  run_on: [number, number];
  /** Lines of a step design redrawn by hand (decision 0046), one to a row. */
  edits?: LineEdit[];
}

/** A line redrawn by hand: the line row `row` (from 1) ends on, a wall's crest or a berm's line, is this string. The row
 * re-forms to meet it and the rows above carry on from it. */
export interface LineEdit {
  row: number;
  string: string;
}

/** Azimuths clockwise from `from` to `to`, in degrees from grid north, and their value. */
export interface AzimuthSector {
  from: number;
  to: number;
  value: number;
}

export interface HorizonValue {
  surface: string;
  value: number;
}

/** How a rule gives its value: one value for each edge of the line a step works from. */
export type RuleValue =
  | { type: 'fixed'; value: number }
  | { type: 'fixed_list'; values: number[] }
  | { type: 'inside_polygon'; polygon: string; inside: number; outside: number }
  | { type: 'inside_solid'; solid: string; inside: number; outside: number }
  | { type: 'segment_azimuth'; sectors: AzimuthSector[]; otherwise: number }
  | { type: 'by_horizon'; values: HorizonValue[]; otherwise: number };

export interface WallRule {
  name: string;
  value: RuleValue;
}

export interface FaceDesign {
  layer: string;
  lines: FaceLine[];
  profiles: FaceProfile[];
  rules: WallRule[];
}

export interface SeamModel {
  folder: string;
  density: string;
  tolerance: number;
  lattice: { origin: [number, number]; cell_size: [number, number]; cols: number; rows: number };
  /** An RL that means the seam is absent. */
  no_seam: number | null;
  /** Top of the stack first. */
  horizons: Horizon[];
  issues: StackIssue[];
}

/** What a solid is made of: closed shells wound outward (pieces) and inward (cavities), volumes in m³. */
export interface Pieces {
  pieces: number;
  cavities: number;
  smallest_piece: number;
  largest_piece: number;
  cavity_volume: number;
}

export type Measures =
  | { kind: 'string'; points: Vec3[]; closed: boolean; length: number; plan_length: number; plan_area: number | null }
  | { kind: 'surface'; vertices: number; triangles: number; area: number; validity: MeshValidity; crossings: Crossings | null }
  | { kind: 'solid'; vertices: number; triangles: number; area: number; volume: number; pieces: Pieces; validity: MeshValidity; crossings: Crossings | null }
  | {
      kind: 'grid';
      origin: [number, number];
      cell_size: [number, number];
      cols: number;
      rows: number;
      nulls: number;
      z_range: [number, number] | null;
    }
  | { kind: 'seam_model'; model: SeamModel }
  | { kind: 'face_design'; design: FaceDesign }
  | { kind: 'workflow'; workflow: Workflow }
  | { kind: 'parameter_table'; parameters: ParameterTable; csv: string }
  | { kind: 'dataflow'; dataflow: Dataflow }
  | { kind: 'script'; script: { source: string; note?: string } }
  | { kind: 'table'; rows: number; columns: { name: string; unit?: string; text?: boolean; rule?: FieldRule }[]; figures: { writes: WriteFigures[] } };

/** A reserves dataflow (decisions 0070, 0072): its fields, where each value comes from, its steps and its tables. */
export interface Dataflow {
  /** The reserves table's levels top down (decision 0074): those above `seam` make a column. */
  levels?: { attribute: string; default?: string }[];
  /** Each field's rule is the one its column in a table shows (decision 0129). */
  fields: { name: string; kind: string; rule: FieldRule; from: string; attribute?: string; column?: string }[];
  /** Fields of words (Waste allocation plan, decision 2): a process, a method, a zone, set by a step's script. */
  words?: WordField[];
  steps: DataflowStep[];
  parameters: string[];
  /** An add-on (Table setup plan, decision 2): its fields, words, tables and steps run with a main dataflow that lists it. */
  add_on?: boolean;
  /** The add-ons a main dataflow runs, in order. */
  add_ons?: string[];
  /** A row dataflow (Reserves case plan, decision 2): run on a case's table rows after its reserves dataflow. */
  rows?: boolean;
  /** A field's unit by name, where its kind gives none (a row dataflow's haul distance in km). */
  units?: Record<string, string>;
}

/** A field of words on each unit: from a block attribute, a parameter column, or worked by a step. */
export interface WordField {
  name: string;
  from: 'attribute' | 'parameter' | 'worked';
  attribute?: string;
  column?: string;
}

/** A value a formula's worked example gives or expects. */
export type ParamCell = number | string;

/** A formula's worked example (decision 0077): a unit's fields and labels, its block and parameters, the ROM section's
 * coal where it's in one, and the fields the formula must leave it with. */
export interface FormulaTest {
  name: string;
  unit?: Record<string, ParamCell>;
  block?: Record<string, ParamCell>;
  parameters?: Record<string, ParamCell>;
  rom_coal?: Record<string, ParamCell>;
  /** The fields it must leave the unit with; `null`, with no value. */
  expect?: Record<string, number | null>;
  /** Words it must stop the block with. */
  stops?: string;
}

/** A dataflow step: a built-in by name, or a formula step with its filter, Starlark and worked examples (0077). */
export interface DataflowStep {
  step: string;
  on?: boolean;
  settings?: Record<string, string>;
  formula?: { when?: Record<string, string>; script: string; tests?: FormulaTest[] };
  /** A table script step (decision 0099, workstream 7): `def run(t, p):` on the case's table after the final writes. */
  table?: { script: string };
  /** An allocation step (Waste allocation plan, decision 4): `def allocate(column, p):` on each column after rom. */
  allocation?: { script: string };
}

/** A formula as edited, checked (decision 0077, 7d). */
export interface FormulaReport {
  stage: string | null;
  problems: { message: string; line: number | null }[];
  tests: { name: string; ok: boolean; why: string | null }[];
  names: { fields: [string, string][]; labels: string[]; parameters: [string, string, boolean][] };
}

/** A formula traced on a picked solid's unit (decision 0077, 7d). */
export interface FormulaTrace {
  block: string;
  unit: string;
  fits: boolean;
  before: [string, number | null][];
  lines: { line: number; text: string; values: [string, string][] }[];
  reads: [string, string][];
  sets: [string, string][];
  said: string[];
  stopped: { message: string; line: number | null } | null;
}

/** Rows of a results table added up by each column's rule. */
export interface ResRow {
  label: string;
  material: string;
  rows: number;
  values: (number | null)[];
}

export interface WriteFigures {
  /** The top folder: Imported, Insitu, Loss. */
  write: string;
  columns: [string, string][];
  /** A row a seam and the folder below the top (material or kind of loss), top down. */
  seams: ResRow[];
  totals: ResRow[];
  benches: ResRow[];
}

/** Assumptions any tool reads, rows read top down, the first that fits and holds a value giving it (decision 0072). */
export interface ParameterTable {
  filters: string[];
  columns: { name: string; unit?: string; text?: boolean; note?: string }[];
  rows: { when?: Record<string, string>; values: Record<string, number | string> }[];
}

/** Where a picked solid takes its values from (decision 0075, 5d): each table's rows it fits, each column's table and row. */
export interface Picked {
  fits: number[][];
  gives: Record<string, { table: number; row: number }>;
}

/** The tables read with a parameter table, in order (its dataflow's, or it alone), and where a picked solid's values come from. */
export interface ParametersPicked {
  tables: [string, string][];
  dataflow: string | null;
  picked: Picked | null;
  /** The picked solid's place in words: `Strip 5, block B2, seam L`. */
  place: string | null;
}

/** As saved, or with this table as edited in place of the saved one. */
export const parametersPicked = (table: string, solid: string | null, content: ParameterTable | null = null) => invoke<ParametersPicked>('parameters_picked', { table, solid, content });

/** Each row of a parameter with the blocks it's for, and whether it touches the range asked about (decision 0157). */
export interface ParameterRows {
  /** The table its rows are counted on; none where none reads it. */
  table: string | null;
  table_id: string | null;
  /** What's counted: `block`, or `row` where the table has no blocks. */
  counted: string;
  /** None where a row filters by something the table has no column for, such as a piece's material. */
  blocks: (number | null)[];
  touches: boolean[];
  said: string[];
}
export const parametersRows = (table: string, content: ParameterTable, looked: Record<string, string>) => invoke<ParameterRows>('parameters_rows', { table, content, looked });
/** Picked solids as the ranges a new row is for, in words: `strip: 4-6; seam: L`. */
export const parametersRangeOf = (table: string, solids: string[]) => invoke<string[]>('parameters_range_of', { table, solids });

/** How a parameter table could be split (decision 0157), and the columns something reads by its name, with what. */
export interface SplitSuggestion {
  parts: { name: string; columns: string[] }[];
  by_name: Record<string, string[]>;
}
export const parametersSplitSuggestion = (table: string) => invoke<SplitSuggestion>('parameters_split_suggestion', { table });

/** What reads a parameter table (Table setup plan, decision 4): each reader and how, each column and who reads it. */
export interface ReadBy {
  table: string;
  readers: { kind: string; name: string; id: string; how: string }[];
  columns: { column: string; read_by: string[]; shadowed_by: string[] }[];
}
export const parametersReadBy = (table: string) => invoke<ReadBy>('parameters_read_by', { table });

/** Where a field's value comes from (decision 0070): the solid's measures, a block attribute, a parameter column, a step. */
export type FieldSource =
  | { from: 'volume' }
  | { from: 'plan_area' }
  | { from: 'thickness' }
  | { from: 'attribute'; attribute: string }
  | { from: 'parameter'; column: string }
  | { from: 'worked' };

/** What fills a reserves table (Table setup plan, decision 1), as `table.setup` saves it. */
export interface TableSetup {
  dataflow: string;
  add_ons?: string[];
  tables?: string[];
  blocks: { layers?: string[]; filter?: Record<string, string>; ids?: string[] };
  /** The table's own layer (decision 0110): the solids it took in, the only ones it reads. */
  own_layer?: string;
  model?: string;
  stack?: string[];
  parameters?: ParameterTable;
  sources?: Record<string, FieldSource>;
  /** A table read in place of the blocks (Tables and scripts plan, decision 12): a row a piece, its columns mapped. */
  input?: TableInput;
  /** The case's dataflows after its reserves dataflow (Reserves case plan, decision 2), each on the table's rows. */
  row_dataflows?: RowDataflow[];
}

/** A row dataflow of a case: its own parameter tables (none, its own list) and the rows it runs on, a filter. */
export interface RowDataflow {
  dataflow: string;
  tables?: string[];
  range?: Record<string, string>;
}

/** A table read as block pieces: which column is the volume, the thickness or area, and each attribute the run reads. */
export interface TableInput {
  table: string;
  map: { volume: string; thickness?: string; area?: string; columns?: Record<string, string>; order?: string };
}

/** An object a setup names, as it is now; `missing` where it's been deleted since. */
export interface SetupNamed {
  id: string;
  name: string;
  revision: number;
  missing?: boolean;
}

/** A reserves table's setup as the Setup tab shows it (Table setup plan, decision 5). */
export interface SetupView {
  table: SetupNamed;
  setup: TableSetup;
  dataflow: SetupNamed;
  add_ons: SetupNamed[];
  own_add_ons: boolean;
  tables: (SetupNamed & { from: string; read: string[]; unread: string[]; shadowed: [string, string][] })[];
  own_tables: boolean;
  looked_up: SetupNamed[];
  blocks: { layers: [string, string][]; filter: Record<string, string>; named: number; picked: number };
  /** The table read in place of the blocks: its rows, its columns (name, numbers or not), and what the run reads. */
  input?: { table: SetupNamed; rows: number; columns: [string, boolean][]; reads: string[] };
  model?: SetupNamed;
  stack: string[];
  own_rows: number;
  fields: { name: string; words: boolean; source: FieldSource; from: string; own?: FieldSource }[];
  steps: { step: string; kind: string; on: boolean; from: string }[];
  calculated: string[];
  problems: string[];
  mains: SetupNamed[];
  add_on_choices: SetupNamed[];
}
export const tableSetupView = (table: string) => invoke<SetupView>('table_setup_view', { table });

/** The Objects table's calculated columns (Table setup plan, decision 9) worked out on these objects: a value each. */
export interface ObjectsCalculated {
  columns: CalculatedColumn[];
  values: (number | string | null)[][];
  said: { column: string; stopped: number; first: string | null }[];
  /** The scenarios they read that haven't run, or ran before something changed (decision 0152). */
  runs: string[];
}
export const objectsCalculated = (objects: string[]) => invoke<ObjectsCalculated>('objects_calculated', { objects });

/** What an AI brief is for (decision 0104): the kind of script, what it runs on, the script, and the ask. */
export interface BriefFor {
  kind: 'formula' | 'allocation' | 'calculated' | 'object' | 'table' | 'library';
  dataflow?: string;
  /** The dataflow as edited, its names read from it. */
  content?: Dataflow;
  table?: string;
  objects?: boolean;
  layers?: string[];
  source?: string;
  name?: string;
  /** The words each word column holds (seam, horizon names): off unless asked. */
  words?: boolean;
  ask?: 'write' | 'explain' | 'fix';
  problems?: [number | null, string][];
}
/** The brief as Markdown: how scripts are written, what this kind may set, every name with its meaning, the ask. */
export const scriptBrief = (brief: BriefFor) => invoke<string>('script_brief', { brief });
/** The script checked as its kind's editor checks it: each problem on its line, none where it holds. */
export const briefCheck = (brief: BriefFor) => invoke<{ message: string; line: number | null }[]>('brief_check', { brief });
/** The engine's check of a parameter table as edited, before it's saved: resolves, or rejects with why. */
export const parametersCheck = (content: ParameterTable) => invoke<null>('parameters_check', { content });
/** The engine's check of a dataflow as edited, before it's saved. */
export const dataflowCheck = (content: Dataflow) => invoke<null>('dataflow_check', { content });
/** A formula step of a dataflow as edited, checked: where it sits, every problem with its line, its worked examples. */
export const formulaCheck = (content: Dataflow, index: number) => invoke<FormulaReport>('formula_check', { content, index });
/** A formula step of a dataflow as edited, traced on a picked solid's unit; nothing kept. */
export const formulaTrace = (content: Dataflow, step: string, solid: string) => invoke<FormulaTrace>('formula_trace', { content, step, solid });
/** How to write a formula: the panel's help and what Copy for AI hands over. */
export const formulaReference = () => invoke<string>('formula_reference');

/** A call a script can make: its name, how it's called, what it gives. */
export interface ScriptCall {
  name: string;
  signature: string;
  what: string;
}

/** What a script can call, for the editors' completions and hover help (the engine's lists, tested against what runs). */
export interface ScriptHelp {
  table: ScriptCall[];
  tableGlobals: ScriptCall[];
  library: ScriptCall[];
  unitParts: ScriptCall[];
  starlark: ScriptCall[];
  /** A calculated column's `rows(…)`, and what's read of the rows it picks (decision 0151). */
  rowGlobals: ScriptCall[];
  rows: ScriptCall[];
  /** And its `schedule(…)`, and what's read of a scenario's last run (decision 0152). */
  scheduleGlobals: ScriptCall[];
  schedule: ScriptCall[];
  /** An allocation step's column and unit (Waste allocation plan, decision 4). */
  column: ScriptCall[];
  allocationUnit: ScriptCall[];
}

let helpAsked: Promise<ScriptHelp> | null = null;
/** Asked for once a session: it never changes while the app runs. */
export const scriptHelp = () => (helpAsked ??= invoke<ScriptHelp>('script_help'));

/** Saved steps run again in one go (decision 0065), and its cases (decision 0066). */
export interface Workflow {
  steps: WorkflowStep[];
  cases?: Case[];
}

/** A case: the steps with some settings changed, on its own layers, tagged `case`. */
export interface Case {
  name: string;
  /** What it changes, by step id (as text) and setting name. */
  settings?: Record<string, Record<string, unknown>>;
  /** Each step's last run in this case, by step id (as text). */
  last?: Record<string, LastStepRun>;
}

export interface WorkflowStep {
  id: number;
  note?: string;
  /** Left out when on. */
  on?: boolean;
  action: { kind: 'command'; command: string; settings: Record<string, unknown>; inputs: Record<string, InputRule> } | { kind: 'pause' };
  last?: LastStepRun;
}

/** How a step finds an input each time it runs. */
export interface InputRule {
  from: { step: number } | { layer: string } | { named: string } | { picked: string[] };
  kind?: ObjectKind;
  where?: Record<string, string | number | boolean>;
  many: boolean;
}

export interface LastStepRun {
  run: string;
  workflow_run?: string;
  at_unix_ms: number;
  ms: number;
  made: string[];
  revised?: string[];
  deleted?: number;
  warnings?: number;
  refused?: boolean;
}

/** One revision of an object and the run that wrote it. */
export interface RevisionSummary {
  revision: number;
  run: string;
  /** Null when the run is not in this session's log. */
  command: string | null;
  at_unix_ms: number | null;
}

/** The current revision of one object, in world coordinates. */
export interface ObjectDetails {
  id: string;
  name: string;
  layer: string;
  attributes: Record<string, boolean | number | string>;
  bounds: [Vec3, Vec3] | null;
  /** Oldest first; the last entry is the current revision. */
  history: RevisionSummary[];
  measures: Measures;
}

export const objectDetails = (id: string) => invoke<ObjectDetails>('object_details', { id });

/** The name of each object that's gone, "Factors (deleted since)"; null for one that's there, or the run log doesn't know. */
export const namesSince = (ids: string[]) => invoke<(string | null)[]>('names_since', { ids });

/** One horizon of a seam model, staged as its roof coloured by thickness. */
export interface StagedHorizon {
  staged: StagedMesh;
  horizon: string;
  /** The thickest coal on the horizon (m): the top of the colour ramp. */
  thickness_max: number;
  coal_nodes: number;
  nodes: number;
  /** Nodes marked for an issue beyond the model's tolerance. */
  flagged_nodes: number;
  /** The worst node of each blocking issue on this horizon, scene-local; `issue` indexes the model's issues. */
  markers: { issue: number; position: Vec3 }[];
  /** Grid files changed since the model was built. */
  changed: string[];
  /** Every horizon, top first, to choose from, with the grids it can be coloured by. */
  horizons: { code: string; material: string; working: boolean; variables: string[] }[];
  /** The grid the horizon is coloured by, by its code; null for its thickness. */
  variable: string | null;
  /** The values the colours span. */
  value_range: [number, number];
}

/**
 * Reads a seam model's grids in place and stages one horizon (the first working one if none is named), coloured by its
 * thickness or by one of its grids (decision 0061, workstream 6).
 */
export const stageSeamHorizon = (id: string, horizon: string | null, variable: string | null = null) =>
  invoke<StagedHorizon>('stage_seam_horizon', { id, horizon, variable });

export interface SnapIndex {
  ms: number;
  surfaces: number;
  triangles: number;
}

/** The last snap index of what's on show, for the benches: how long a project just drawn couldn't snap. */
export let lastSnapIndex: SnapIndex | null = null;
/** With `shown`, only what's on show; else that first, then what's hidden. */
export const buildSnapIndex = (shown = false) =>
  invoke<SnapIndex>('build_snap_index', { shown }).then((index) => {
    if (shown) lastSnapIndex = index;
    return index;
  });

export interface SnapHit {
  /** Offset from the scene origin, for drawing. */
  local: Vec3;
  /** Mine grid coordinates, for commands. */
  world: Vec3;
  /** The surface or grid hit; null for a solid, which is searched with the rest of its layer. */
  object: string | null;
  /**
   * What was snapped to: a string's vertex, segment or crossing, a surface (the default), or the level
   * working plane when nothing is under the cursor.
   */
  kind?: 'vertex' | 'segment' | 'intersection' | 'surface' | 'plane';
  /** For the status line, e.g. "vertex 3 of toe". */
  label?: string;
}

/** The clock hour a schedule plays at while its dug blocks are off show, or null: a snap, a click or a box passes over what's
 * gone by then, as the view does (0123, SS6). */
/** The play's hours a snap, a click or a box asks with: `now` what's dug is gone by, `tipped` a dump has begun by. */
export interface PlayHours {
  now: number | null;
  tipped: number | null;
}
let playHours: () => PlayHours = () => ({ now: null, tipped: null });
export function snapAtPlayHour(of: () => PlayHours): void {
  playHours = of;
}
let turn = 0;
/** Which ask is the later: calls sent one after another can reach the shell in either order. Goes on rising when the page
 * is loaded again. */
const nextTurn = () => (turn = Math.max(turn + 1, Date.now()));
/** The schedule the view plays, so the shell knows when each of its solids is dug; null for none. How many it has. */
export const playDug = (schedule: string | null, of?: string | null) => invoke<number>('play_dug', { schedule, case: of, turn: nextTurn() });
/** The starting surface the mined-out topography stands in for on show, or null. */
export const playOver = (surface: string | null) => invoke<void>('play_over', { surface, turn: nextTurn() });

export const snapRay = (origin: Vec3, direction: Vec3) => invoke<SnapHit | null>('snap_ray', { origin, direction, ...playHours() });
/**
 * Over empty space, the nearest thing to the cursor (decision 0044): rings of rays from one origin, nearest the cursor
 * first. The first ring with a hit gives its number and its hit nearest the camera.
 */
export const snapRays = (origin: Vec3, rings: Vec3[][]) => invoke<[number, SnapHit] | null>('snap_rays', { origin, rings, ...playHours() });

/** Where a cursor at a distance along the section and an RL snaps to the last cut, if anywhere near. */
export const sectionPick = (along: number, rl: number, reach: number) => invoke<string | null>('section_pick', { along, rl, reach });
export const sectionSnap = (along: number, rl: number, vertexReach: number, segmentReach: number, ignoring: [number, number] | null) =>
  invoke<SnapHit | null>('section_snap', { along, rl, vertexReach, segmentReach, ignoring });

export interface BenchConfig {
  surfaces: string[];
  /** A zip or folder of solids: time this import and nothing else. */
  solids: string | null;
  /** Strings to load into the same scene first. */
  strings: string[];
  seam: string | null;
  /** Grids to step a wall up on the section, bottom first. */
  walls: string[];
  results_path: string;
  scale_targets: number[];
  transfer_cells: number[];
  orbit_seconds: number;
  drag_updates: number;
  /** With `--opacity`, every surface is drawn this see-through, to time stacked see-through surfaces. */
  opacity: number | null;
  /** With `--pictures <folder>`, the surfaces are drawn in their looks and saved there as pictures. */
  pictures: string | null;
  /** With `--webgl`, the viewport runs on three's WebGL2 backend, as it does without WebGPU. */
  webgl: boolean;
  /** With `--pictures` and `--palettes`, a few views are drawn on every RL ramp, and on one sheet. */
  palettes: boolean;
  /** With `--design-lines`, a step design's own line and a copy of it on top: what a click picks, and Delete on each. */
  design_lines: boolean;
  /** With `--select`, selecting several and zooming to them. */
  select: boolean;
  /** With `--shell`, panels minimised and brought back, and the toolbar's groups. */
  shell: boolean;
  /** With `--workflow`, the Run log's Capture and the Workflow panel driven as Tim would (decision 0065). */
  workflow: boolean;
  /** A project with a parameter table, a dataflow and a results table, for Properties' views of them (decision 0072). */
  dataflow: string | null;
  /** With `--case <project.zdp>`, the Reserves case tab driven: a setting typed and the case read as it runs again. */
  case: string | null;
  /** With `--fields <project.zdp>`, a table's Fields and Levels dialogs driven (Fields and levels in the app plan). */
  fields: string | null;
  /** With `--library <project.zdp>`, the Tables side's tables and library driven (Recipe and library plan, 2b). */
  library: string | null;
  /** With `--formulas <project.zdp>`, a table's formulas typed, read and worked through (Table calculations plan, TC1). */
  formulas: string | null;
  /** With `--ranges <project.zdp>`, a table's ranges driven (Ranges plan, 3b). */
  ranges: string | null;
  /** With `--analyse <project.zdp>`, a table's Analyse tab driven (Build a table plan, 3b). */
  analyse: string | null;
  /** With `--checks <project.zdp>`, a table's checks driven on Build, Analyse and the Tables list (Build a table plan, 4b). */
  checks: string | null;
  /** With `--washability <project.zdp>`, a table's washability filled from its seam model's grids (0135). */
  washability: string | null;
  /** With `--plant <project.zdp>`, a plant put on a table that has washability, run and looked at (0135). */
  plant: string | null;
  /** With `--take-in-again <project.zdp>`, Take its blocks in and Take in again driven (Take in plan, 4b). */
  take_in_again: string | null;
  csv_mapping: string | null;
  /** With `--ready <project.zdp>`, Ready for a schedule driven on Build and the Tables list (Build a table plan, 5b). */
  ready: string | null;
  /** With `--schedule <project.zdp>`, a schedule made, set up on its page, run and opened again there (0120, 2b). */
  schedule: string | null;
  /** With `--play <project.zdp>`, its schedule played on the Schedule side: ready, frames playing, a year scrubbed (0123, SS2). */
  play: string | null;
  compare: string | null;
  /** With `--path-pad <project.zdp>`, a unit's path written on the path pad; `time:<project.zdp>`, timed (0133, PP3). */
  path_pad: string | null;
  /** The start page and the plain calendar and downtime tables, on this project (0147). */
  first_minute: string | null;
  properties: string | null;
  release_logic: string | null;
  /** The Blend page driven on a made-up pit (0135, CB2). */
  blend: boolean;
  /** The Dumps page driven and its dumps played on a made-up strip mine (0139, DH2). */
  dumps: boolean;
  /** The Hauls page driven on a made-up strip mine with a haul road (0139, DH4). */
  hauls: boolean;
  /** The Costs page driven on a made-up pit with dumps (0139, DH5). */
  colours: boolean;
  colours_on: string | null;
  costs: boolean;
  /** The Trucks page driven on a made-up pit (0136, TH2). */
  trucks: boolean;
  /** With `--rolling-ramps`, a rolling ramp on a made-up pit; `time:<project.zdp>`, timed (0142). Empty for the made-up pit. */
  rolling_ramps: string | null;
  /** With `--deadheads`, a deadhead put on a path on a made-up pit (0141). */
  deadheads: boolean;
  /** With `--cases`, the Cases page driven on a made-up pit (0137, CL2). */
  cases: boolean;
  /** With `--report-pictures <project.zdp>`, a report's pit pictures taken on a project with a run (0138, RP5). Counts and timings only. */
  report_pictures: string | null;
  /** With `--reports`, the Report sheet driven on a made-up pit saved in this folder (0138, RP4). */
  reports: string | null;
  /** With `--dependency-pad <project.zdp>`, the Dependencies page's lines driven; `time:<project.zdp>`, timed (0134, DP3). */
  dependency_pad: string | null;
  /** With `--builder`, the Builder panel driven as Tim would, from a toe up, with an edit between steps (decision 0048). */
  builder: boolean;
  /** With `--project`, Project on the Strings tab driven as Tim would, through the panel and clicks in the view (decision 0079). */
  project: boolean;
  /** With `--measure`, the distance measure on the view bar driven as Tim would, by its key, its button and clicks (decision 0079). */
  measure: boolean;
  /** With `--clicks`, how the view takes clicks and Esc driven as Tim would: NS, right-click to finish, Esc a step a press (decision 0080). */
  clicks: boolean;
  /** With `--string-edits`, Trim, Extend, Split at a click and Join driven as Tim would, by picks and clicks (String tools plan, workstream 1). */
  string_edits: boolean;
  /** With `--ramp`, a ramp made by hand from the Walls row: Set grade, Offset, Project and a surface between the strings (decision 0079). */
  ramp: boolean;
  /** With `--ramp-start`, Ramp from a start driven as Tim would: placed, moved, undone, and to a surface (decision 0079). */
  ramp_start: boolean;
  /** With `--cut`, the Cut solids panel driven as Tim would: a pit between two surfaces, sliced into strips, cut at an RL (decision 0049). */
  cut: boolean;
  /** With `--section-guide`, the dashed line from a section's first point to the cursor, on a made-up topography. */
  section_guide: boolean;
  /** With `--lod <project>`, a big project opened and orbited at Full and at 1 px (decision 0097). */
  lod: string | null;
}

/** Saves a PNG data URL of the viewport as `<name>.png` in the `--pictures` folder. Bench only. */
export const writePicture = (name: string, dataUrl: string) => invoke<string>('write_picture', { name, dataUrl });

export const benchConfig = () => invoke<BenchConfig | null>('bench_config');

export const writeResults = (text: string) => invoke<string>('write_results', { text });

export const exitApp = () => invoke<void>('exit_app');

/** Whether closing, or starting or opening another project, would lose work: runs since the last save or open, or a run going. */
export const projectUnsaved = () => invoke<boolean>('project_unsaved');

/** Where this copy's licence stands (decision 0098). */
export const licenceStatus = () => invoke<LicenceStatus>('licence_status');

/** Puts a licence file on this machine and applies it; refused with the reason if it isn't one this version trusts. */
export const loadLicence = (path: string) => invoke<LicenceStatus>('load_licence', { path });

/** Every command's module by name. */
export const commandModules = () => invoke<Record<string, string>>('command_modules');
