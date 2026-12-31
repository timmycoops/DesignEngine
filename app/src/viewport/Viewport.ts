// Full-window three.js viewport on WebGPURenderer (falls back to WebGL2 by itself).
// The scene is in local coordinates: offsets from the shell's scene origin, so f32 is enough.
import * as THREE from 'three/webgpu';
import { cameraPosition, positionLocal } from 'three/tsl';
import { LineSegments2 } from 'three/addons/lines/webgpu/LineSegments2.js';
import { LineSegmentsGeometry } from 'three/addons/lines/LineSegmentsGeometry.js';
import { type DecodedMesh, playOver, snapAtPlayHour, type Vec3 } from '../bridge';
import { CameraController } from './camera';
import { PointMark } from './markers';
import { valueColours } from './ramp';
import { type Bands, bandsFor, colourByLayer, colourByRl, colourByValue, NO_VALUE, type RlUniforms, setBands } from './rlColour';
import { valueBands } from './bands';
import { lookPicture, SolidFlags } from './solidFlags';
import { type GroundData, rayOnGround } from './groundMath';
import { MinedOutGround } from './minedOut';
import { ACROSS, PICTURE, type PictureView, towards, viewOf, wholeView } from './pictureView';
import { RisingTable } from './risingDumps';
import { WayOutLayer } from './wayOut';
import type { WayOut } from './wayOutShape';
import type { Rise } from './playMotion';
import { pitLights, PitLook, tagSolids } from './pitLook';
import { type PieceSpan, pieceGone } from './playPieces';
import { begunBy, goneBy, paintPalette, play, PLAY_LOOKS, PlayTable, type RampGround, setPlayLook, setPlaySpeed, type SolidTasks, solidExtents, stopPlaying, unitPalette } from './schedulePlay';
import { ViewMarks } from './viewMarks';
import { view } from './look';
import type { ChunkLevel, DecodedLevels } from './levels';

interface GpuAdapterLike {
  limits: Record<string, number>;
  info?: { vendor?: string; architecture?: string; device?: string; description?: string };
}

interface GpuLike {
  requestAdapter(options?: { powerPreference?: string }): Promise<GpuAdapterLike | null>;
}

interface DeviceBackend {
  isWebGPUBackend?: boolean;
  device?: { queue: { onSubmittedWorkDone(): Promise<void> } };
}

export interface FrameStats {
  fps: number;
  worstFrameMs: number;
  /** Triangles held in what's on show. */
  triangles: number;
  /** Triangles drawn in the last frame: in view, at the version each chunk was drawn with (decision 0097). */
  drawn: number;
}

/** `performance.now()` when a frame's render was submitted, and when the GPU reported it done. */
export interface FrameTiming {
  submitted: number;
  gpuDone: number;
}

const SURFACE_COLOURS = [0xa8916b, 0x5b6b7d, 0x8c9aa6, 0xc9a227, 0x6f8f5f];

const PIVOT_MARK_PX = 9;
/** Frames the view lets queue on the GPU before it skips one (0123, SS6). */
const MOST_FRAMES_IN_FLIGHT = 2;
/** How thick a period's outline is drawn (px). */
const OUTLINE_PX = 2.5;

/** A line through points, `width` pixels wide at any zoom. */
function wideLine(points: readonly THREE.Vector3[], color: number, width: number): LineSegments2 {
  const geometry = new LineSegmentsGeometry();
  geometry.setPositions(new Float32Array(points.slice(1).flatMap((p, k) => [...points[k].toArray(), ...p.toArray()])));
  const line = new LineSegments2(geometry, new THREE.Line2NodeMaterial({ color, linewidth: width, worldUnits: false, depthTest: false }));
  line.frustumCulled = false;
  return line;
}

/**
 * The 3D view's field of view, top to bottom of the screen, in degrees. Narrow by default (0044): a narrow lens
 * from further back draws the far side of a pit near the size of the near side, so walls read at their height
 * as they do in Spry. 45 was the old value.
 */
export const FIELD_OF_VIEW_DEFAULT = 6;
export const FIELD_OF_VIEW_MIN = 2;
export const FIELD_OF_VIEW_MAX = 60;
const FIELD_OF_VIEW_KEY = 'zd.view.fieldOfView';
/** Where the camera is (`cameraPose`), in plan or out of it, to be put back by `setCameraPose`. */
export interface CameraPose {
  plan: boolean;
  target: THREE.Vector3;
  position: THREE.Vector3;
  direction: THREE.Vector3;
  half: number;
  zoom: number;
}

/** How far from straight down the view starts when it tilts out of plan (radians): just past where a turn stops. */
const TILT_FROM_PLAN = 0.011;
/** How far off the 3D view frames the scene, in scene radii, at 45 degrees; other fields of view scale it. */
const FIT_RADII_AT_45 = 1.9;
/** The least a framed box is taken to span either side of its middle, so a short line isn't filled to the edges (m). */
const MIN_FRAME_RADIUS = 25;
/** A framed box's width on screen is this much less than the view's. */
const FRAME_MARGIN = 1.2;
const TAN_22_5 = Math.tan(THREE.MathUtils.degToRad(22.5));

const DETAIL_KEY = 'zd.view.detail';
/** How far, in pixels on screen, a chunk drawn coarser may look wrong far off (decision 0097); 0 is always full detail. */
export const DETAIL_DEFAULT = 1;
export const DETAIL_CHOICES = [0, 1, 2, 4];

/** A count of triangles as the status bar says it: millions to one place, else whole. */
export function triangleWords(n: number): string {
  return n >= 1e6 ? `${(n / 1e6).toFixed(1)} M` : Math.round(n).toLocaleString('en-AU');
}

/** The detail saved on this machine, else the default. */
const STRINGS_OVER_KEY = 'zd.view.stringsOver';
/**
 * How much nearer a string is drawn than it is, as a share of its distance from the camera, while strings are hidden
 * behind what's in front of them: enough that a string lying on a solid or surface shows on it, not in patches.
 */
const STRING_NEARER = 0.0005;

/** Whether strings are drawn over everything, as saved on this machine; by default they're hidden behind what's in front. */
function savedStringsOver(): boolean {
  try {
    return globalThis.localStorage?.getItem(STRINGS_OVER_KEY) === 'true';
  } catch {
    return false;
  }
}

function savedDetail(): number {
  const saved = globalThis.localStorage?.getItem(DETAIL_KEY);
  const value = saved === null || saved === undefined ? NaN : Number(saved);
  return DETAIL_CHOICES.includes(value) ? value : DETAIL_DEFAULT;
}

/** A drawn chunk and its coarser versions: meshes beside it in its group, sharing its vertices, one shown a frame. */
interface ChunkDetail {
  full: THREE.Mesh;
  levels: THREE.Mesh[];
  /** Each version's error (m), coarser as they go. */
  errors: number[];
  /** Triangles in the full chunk, then in each version. */
  triangles: number[];
  /** Its faces against another solid, versions of their own, the first whole: then the first of `levels` is the rest whole. */
  covered?: { levels: THREE.Mesh[]; errors: number[]; triangles: number[] };
}

const ORTHOGRAPHIC_KEY = 'zd.view.orthographic';

/** Whether the 3D view is orthographic, as saved on this machine; perspective by default. */
function savedOrthographic(): boolean {
  try {
    return globalThis.localStorage?.getItem(ORTHOGRAPHIC_KEY) === 'true';
  } catch {
    return false;
  }
}

/** The field of view saved on this machine, else the default. */
function savedFieldOfView(): number {
  const saved = Number(globalThis.localStorage?.getItem(FIELD_OF_VIEW_KEY));
  return Number.isFinite(saved) && saved >= FIELD_OF_VIEW_MIN && saved <= FIELD_OF_VIEW_MAX ? saved : FIELD_OF_VIEW_DEFAULT;
}

/** How much of a picture its JPEG keeps: edges between blocks stay clean, at a few hundred kB. */
const PICTURE_QUALITY = 0.88;
/** How strongly something selected glows: enough to find it, with its shading and colours still readable. */
const LIT = 0.15;
/** A copy drawn over everything comes after the opaque surfaces and the see-through ones, which sort below 1. */
const OVER_ORDER = 20;
/**
 * How much farther surfaces and grids are drawn than they are, so a solid lying on a surface shows and the surface
 * doesn't: by the slope of each triangle across a pixel, and in the depth buffer's least steps. Enough to settle a tie; a
 * solid within about a pixel's depth under a surface shows through it too. It's the surfaces that move, not the solids:
 * moved nearer by slope, a block's floor seen edge-on came through the wall of the block beside it, in dashes along the
 * seams (Tim, 21 November, on the large mine).
 */
const SURFACE_FARTHER_SLOPE = 1;
const SURFACE_FARTHER_UNITS = 2;

/** How a drawn surface looks; see `Viewport.setLook`. */
/**
 * A row's or a unit's reach on the pit (0123, SS3): solids in `levelOf` strong (2) or pale (1) in `colour`; since 0131's
 * S6c also solids each in their own colour (`paint`, by units, lines or order) and blocks with nothing to dig dotted.
 * `flat` lays the rest flat on the floor under them all, so buried ones are seen, where the reach has less than half of
 * them: with more there's little over it to clear (0134, DP3).
 */
export interface Reach {
  levelOf: ReadonlyMap<string, number>;
  colour: number;
  paint?: ReadonlyMap<string, number>;
  dotted?: ReadonlySet<string>;
  flat?: boolean;
}

export interface SurfaceLook {
  /** The layer's colour, drawn when not by RL. */
  colour: number;
  /** In bands by RL, where the surface can be: a seam horizon keeps its thickness colours. */
  byRl: boolean;
  bands?: Bands;
  lines: boolean;
  /** 1 is solid. */
  opacity: number;
}

function lightUp(material: THREE.MeshStandardMaterial | THREE.MeshStandardNodeMaterial, colour: number | null): void {
  material.emissive.setHex(colour ?? 0x000000);
  material.emissiveIntensity = colour === null ? 1 : LIT;
}

/** A grid coloured by one of its values shows nodes with no value in this grey, as the thickness ramp does. */
const NO_VALUE_GREY = 0x70747a;

/** A grid's quantised values back as numbers, NO_VALUE where a node has none. */
function nodeValues(values: Uint16Array, value: { min: number; step: number; null: number; flag: number }): Float32Array {
  const out = new Float32Array(values.length);
  for (let i = 0; i < values.length; i++) {
    const q = values[i];
    out[i] = q === value.null || q === value.flag ? NO_VALUE : value.min + q * value.step;
  }
  return out;
}

export class Viewport {
  readonly scene = new THREE.Scene();
  /** Loaded surfaces and their scale-test copies. */
  readonly content = new THREE.Group();
  /** Editing overlays (polylines, handles), drawn on top. */
  readonly overlay = new THREE.Group();
  /** Hooks run at the start of every frame with `performance.now()`. */
  readonly beforeRender = new Set<(now: number) => void>();
  /** Runs each frame once the camera has moved, so what follows it is not a frame behind. */
  readonly cameraMoved = new Set<() => void>();
  onStats?: (stats: FrameStats) => void;
  /** What is drawn under a screen point, scene-local: what the view turns on and zooms to. */
  pickPoint?: (clientX: number, clientY: number) => Promise<Vec3 | null>;
  /** The rotation point, shown while a drag turns the view. */
  readonly pivotMark: PointMark;
  /** Turns, pans and zooms whichever camera is in use (decision 0044). */
  readonly controls: CameraController;

  private surfaces: THREE.Group[] = [];
  /** The layers a schedule is playing on, with their tables (decision 0123). */
  private playing: { group: THREE.Group; table: PlayTable; material: THREE.NodeMaterial; reachOnly?: boolean; reachOn?: boolean }[] = [];
  /** A rates row or a unit shown on the pit (SS3), kept as a run starts or stops playing. */
  private reachShown: Reach | null = null;
  /** A unit's route through its path's blocks (0131, S6c), drawn over the solids. */
  private route: THREE.Group | null = null;
  private playPalette: THREE.DataTexture | null = null;
  /** Ground rolling ramps leave standing, kept as what plays changes (0142), and the way out over it. */
  private ramps: ReadonlyMap<string, RampGround> | null = null;
  private wayOut: WayOutLayer | null = null;
  private playColours: readonly number[] = [];
  private copies: THREE.Object3D[] = [];
  private frameWaiters: Array<(timing: FrameTiming) => void> = [];
  /** Frames the GPU has yet to finish. */
  private inFlight = 0;
  /** The mined-out topography, kept while hidden (0123, SS6), and what's told as it comes on show or goes. */
  private ground: MinedOutGround | null = null;
  onGround?: (surface: string | null) => void;
  /** What was dug in each period, outlined, the periods in order of their ends. */
  private outlines: { key: string; lines: LineSegments2; ends: readonly number[]; counts: readonly number[] } | null = null;
  private statFrames = 0;
  private statStart = performance.now();
  private lastFrame = performance.now();
  private worstFrame = 0;
  private sceneRadius = 1000;
  /** The scene origin's RL, a whole metre: local z plus this is the true RL. */
  originZ = 0;
  /** The view's origin on the mine grid, `originZ` its RL. */
  origin: Vec3 = [0, 0, 0];
  private raycaster = new THREE.Raycaster();
  /** Pixels a chunk far off may be drawn out by (decision 0097). */
  private detailPixels = savedDetail();
  /** Triangles the last frame drew, in view and at the versions chosen. */
  private drawnTriangles = 0;
  private readonly frustum = new THREE.Frustum();
  private readonly viewProjection = new THREE.Matrix4();
  private resizeObserver: ResizeObserver;

  /** Plan view: looking straight down, north up, no perspective. */
  readonly orthographic = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 100_000);
  private plan = false;
  /** The section view: flat too, square onto a vertical plane with RL up. */
  readonly sectionCamera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 100_000);
  private sectioned = false;
  /** Whether the Play page is in front, and how much wider than high its view last was: on a page with no view it's kept elsewhere, a strip. */
  private onPlay = false;
  private playAcross: number = ACROSS;
  /** The camera a picture is being taken from; null but for that. */
  private pictured: THREE.PerspectiveCamera | THREE.OrthographicCamera | null = null;
  /**
   * The 3D view with no perspective (0044): it copies the 3D camera after every move (`syncCamera`), looking the same way
   * at the same target, its half height the 3D camera's distance to the target times tan of half the field of view, so the
   * target keeps its size on screen through a switch. The 3D camera stays the one every move works on (`rig`).
   */
  readonly orthographic3d = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 100_000);
  private ortho3d = savedOrthographic();
  /** The 3D view went orthographic or back to perspective, by the view bar or the key. */
  onOrthographicChange?: (on: boolean) => void;
  /** The view's centre before a section, to come back to. */
  private beforeSection = new THREE.Vector3();
  /** The 3D view's direction from its target, kept while in plan view. */
  private savedDirection = new THREE.Vector3(0.45, -0.75, 0.6).normalize();
  /** The view went into plan or out of it, by a button, a key or a turn. */
  onPlanChange?: (plan: boolean) => void;

  private readonly pitLook: PitLook;
  private readonly marks: ViewMarks;
  /** Off, faces nobody can see are drawn as well: for a check to hold the picture against (`coloursCheck.ts`). */
  leaveOutBuried = true;

  private constructor(
    readonly renderer: THREE.WebGPURenderer,
    readonly perspective: THREE.PerspectiveCamera,
    readonly backend: string,
    readonly adapter: string,
    private host: HTMLElement,
  ) {
    // Snaps, clicks and boxes pass over what the play has taken off show.
    snapAtPlayHour(() => (this.isPlaying ? { now: goneBy(), tipped: begunBy() } : { now: null, tipped: null }));
    this.orthographic.up.set(0, 1, 0);
    this.sectionCamera.up.set(0, 0, 1);
    this.orthographic3d.up.set(0, 0, 1);
    this.scene.background = new THREE.Color(view.background);
    this.scene.add(pitLights(), this.content, this.overlay);
    this.pitLook = new PitLook(renderer);
    this.marks = new ViewMarks(host);
    this.pivotMark = new PointMark(this, PIVOT_MARK_PX);
    this.resizeObserver = new ResizeObserver(() => this.resize());
    this.resizeObserver.observe(host);
    this.controls = new CameraController(this);
    renderer.setAnimationLoop(this.frame);
  }

  /** With `webgl`, three's WebGL2 backend even where WebGPU is there: what a machine without WebGPU gets. */
  static async create(host: HTMLElement, { webgl = false }: { webgl?: boolean } = {}): Promise<Viewport> {
    // Ask for the adapter's real buffer limits: the defaults (256 MB) are below one
    // multi-million-triangle index buffer.
    const gpu = (navigator as Navigator & { gpu?: GpuLike }).gpu;
    const adapter = gpu ? await gpu.requestAdapter({ powerPreference: 'high-performance' }) : null;
    const requiredLimits = adapter
      ? {
          maxBufferSize: adapter.limits.maxBufferSize,
          maxStorageBufferBindingSize: adapter.limits.maxStorageBufferBindingSize,
        }
      : undefined;
    const options = { antialias: true, powerPreference: 'high-performance', requiredLimits, reversedDepthBuffer: true, forceWebGL: webgl };
    const renderer = new THREE.WebGPURenderer(options as ConstructorParameters<typeof THREE.WebGPURenderer>[0]);
    renderer.setPixelRatio(window.devicePixelRatio);
    renderer.setSize(host.clientWidth, host.clientHeight);
    renderer.domElement.classList.add('viewport-canvas');
    host.appendChild(renderer.domElement);
    await renderer.init();

    const camera = new THREE.PerspectiveCamera(savedFieldOfView(), host.clientWidth / host.clientHeight, 1, 100_000);
    camera.up.set(0, 0, 1); // mine grid: z is up
    camera.position.set(0, -2000, 1500);

    const backend = (renderer.backend as DeviceBackend).isWebGPUBackend ? 'WebGPU' : 'WebGL2';
    const info = adapter?.info;
    const adapterName = info
      ? info.description || [info.vendor, info.architecture, info.device].filter(Boolean).join(' ') || 'unknown'
      : 'no WebGPU adapter';
    return new Viewport(renderer, camera, backend, adapterName, host);
  }

  /** The camera in use: the 3D one (perspective or orthographic), the plan one or the section one; a picture's own while one is taken. */
  get camera(): THREE.PerspectiveCamera | THREE.OrthographicCamera {
    if (this.pictured) return this.pictured;
    return this.sectioned ? this.sectionCamera : this.plan ? this.orthographic : this.ortho3d ? this.orthographic3d : this.perspective;
  }

  /** The camera a move works on: the one in use, except in orthographic 3D, where it's the 3D camera the orthographic one copies. */
  get rig(): THREE.PerspectiveCamera | THREE.OrthographicCamera {
    return this.sectioned ? this.sectionCamera : this.plan ? this.orthographic : this.perspective;
  }

  get planView(): boolean {
    return this.plan;
  }

  /** Plan or section: a view that pans with the left button and doesn't turn. */
  get flatView(): boolean {
    return this.plan || this.sectioned;
  }

  /** No perspective: plan, section or orthographic 3D. A pixel measures the same everywhere in it. */
  get noPerspective(): boolean {
    if (this.pictured) return this.pictured instanceof THREE.OrthographicCamera;
    return this.plan || this.sectioned || this.ortho3d;
  }

  /** The 3D view is orthographic (it may be in plan or a section just now). */
  get orthographic3D(): boolean {
    return this.ortho3d;
  }

  /**
   * Switches the 3D view between perspective and orthographic, keeping the target the same size on screen, and saves it on
   * this machine unless `save` is false (the bench). Plan and section are flat either way.
   */
  setOrthographic3D(on: boolean, save = true): void {
    if (on === this.ortho3d) return;
    this.ortho3d = on;
    this.controls.update();
    if (save) {
      try {
        globalThis.localStorage?.setItem(ORTHOGRAPHIC_KEY, String(on));
      } catch {
        // Not saved: it still holds for this run.
      }
    }
    this.onOrthographicChange?.(on);
  }

  /**
   * Puts the orthographic 3D camera where the 3D camera says: the same way, at the same target, at the same scale there,
   * and well back, so nothing in the scene is behind it. Run after every move (`CameraController.update`).
   */
  syncCamera(): void {
    if (!this.ortho3d || this.plan || this.sectioned) return;
    const rig = this.perspective;
    const target = this.controls.target;
    rig.updateMatrixWorld();
    const distance = rig.position.distanceTo(target);
    const half = distance * this.halfTan;
    const camera = this.orthographic3d;
    Object.assign(camera, { left: -half * rig.aspect, right: half * rig.aspect, top: half, bottom: -half, zoom: 1 });
    const forward = rig.getWorldDirection(new THREE.Vector3());
    camera.position.copy(target).addScaledVector(forward, -(distance + this.sceneRadius * 4));
    camera.quaternion.copy(rig.quaternion);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
  }

  get sectionView(): boolean {
    return this.sectioned;
  }

  /**
   * Looks square onto the vertical plane through scene-local plan points `a` and `b`, with `a` to the
   * left, framing the distances along it and the RLs. The solid view is hidden: only what is cut shows.
   */
  showSection(a: [number, number], b: [number, number], along: [number, number], rl: [number, number]): void {
    if (!this.sectioned) this.beforeSection.copy(this.controls.target);
    const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const [dx, dy] = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    const middle = (along[0] + along[1]) / 2;
    const centre = new THREE.Vector3(a[0] + dx * middle, a[1] + dy * middle, (rl[0] + rl[1]) / 2);
    const { clientWidth: w, clientHeight: h } = this.host;
    const aspect = w > 0 && h > 0 ? w / h : 1;
    const half = Math.max((rl[1] - rl[0]) / 2, (along[1] - along[0]) / 2 / aspect, 1) * 1.1;
    const camera = this.sectionCamera;
    Object.assign(camera, { left: -half * aspect, right: half * aspect, top: half, bottom: -half, zoom: 1 });
    camera.updateProjectionMatrix();
    // Standing to the right of the line from `a` to `b`, so it runs left to right on screen.
    const stand = Math.max(this.sceneRadius * 4, 1000);
    camera.position.set(centre.x + dy * stand, centre.y - dx * stand, centre.z);
    camera.lookAt(centre);
    this.sectioned = true;
    this.content.visible = false;
    this.controls.target.copy(centre);
    this.controls.update();
  }

  /**
   * Draws the plan around scene-local (`x`, `y`), `half` metres each way, onto a 2D canvas, whatever
   * view is showing: the scene is rendered once from above and copied before the frame is shown, with
   * `parts.show` drawn and `parts.hide` left out. The surfaces show even under a section.
   */
  planPicture(target: CanvasRenderingContext2D, x: number, y: number, half: number, parts: { show: THREE.Object3D[]; hide: THREE.Object3D[] }): void {
    const source = this.renderer.domElement;
    const aspect = source.width / source.height;
    const camera = new THREE.OrthographicCamera(-half * aspect, half * aspect, half, -half, 0.1, 1_000_000);
    camera.up.set(0, 1, 0);
    camera.position.set(x, y, 200_000);
    camera.lookAt(x, y, 0);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    const changed = [...parts.show.map((o) => [o, o.visible] as const), ...parts.hide.map((o) => [o, o.visible] as const), [this.content, this.content.visible] as const];
    for (const o of parts.show) o.visible = true;
    for (const o of parts.hide) o.visible = false;
    this.content.visible = true;
    this.renderer.render(this.scene, camera);
    const side = Math.min(source.width, source.height);
    target.drawImage(source, (source.width - side) / 2, (source.height - side) / 2, side, side, 0, 0, target.canvas.width, target.canvas.height);
    for (const [o, visible] of changed) o.visible = visible;
    // What the canvas shows at the end of this task is the frame, not the picture.
    this.draw();
  }

  /** Slides the section's camera with its plane, so a step keeps the same view of the section. */
  moveSection(x: number, y: number): void {
    this.sectionCamera.position.x += x;
    this.sectionCamera.position.y += y;
    this.controls.target.x += x;
    this.controls.target.y += y;
  }

  /** Back to the view the section replaced. */
  closeSection(): void {
    this.sectioned = false;
    this.content.visible = true;
    this.controls.target.copy(this.beforeSection);
    this.controls.update();
  }

  /** The 3D view's field of view in degrees. */
  get fieldOfView(): number {
    return this.perspective.fov;
  }

  /**
   * Sets the 3D view's field of view, clamped to its range, and saves it on this machine unless `save` is
   * false (the bench). The camera moves along its line of sight so the view centre stays the same size on
   * screen: only the perspective changes.
   */
  setFieldOfView(degrees: number, save = true): void {
    const next = THREE.MathUtils.clamp(degrees, FIELD_OF_VIEW_MIN, FIELD_OF_VIEW_MAX);
    const camera = this.perspective;
    const target = this.controls.target;
    const half = camera.position.distanceTo(target) * this.halfTan;
    const direction = camera.position.clone().sub(target).normalize();
    camera.fov = next;
    camera.position.copy(target).addScaledVector(direction, half / this.halfTan);
    camera.updateProjectionMatrix();
    if (save) globalThis.localStorage?.setItem(FIELD_OF_VIEW_KEY, String(next));
    this.controls.update();
  }

  /** Pixels a chunk far off may be drawn out by; 0 always draws full detail. */
  get detail(): number {
    return this.detailPixels;
  }

  /** Strings and polygons drawn over everything, not hidden behind the solids and surfaces in front of them. */
  get stringsOver(): boolean {
    return this.stringsOverAll;
  }
  private stringsOverAll = savedStringsOver();

  /** Draws strings over everything or hides them behind what's in front, and saves it on this machine unless `save` is false. */
  setStringsOver(on: boolean, save = true): void {
    this.stringsOverAll = on;
    this.scene.traverse((o) => {
      if (!o.userData.stringLine) return;
      const material = (o as THREE.LineSegments).material as THREE.Material;
      material.depthTest = !on;
      material.needsUpdate = true;
    });
    if (save) {
      try {
        globalThis.localStorage?.setItem(STRINGS_OVER_KEY, String(on));
      } catch {
        // Not saved: it still holds for this run.
      }
    }
  }

  /**
   * The lines of a string layer or a road: hidden behind the solids and surfaces in front of them, a hair nearer than they
   * are so one lying on a solid or surface shows; or over everything, as `setStringsOver` says.
   */
  /** The look changed: the ground in the new one (lines and picks are recoloured by whoever drew them). */
  applyLook(): void {
    this.scene.background = new THREE.Color(view.background);
  }

  stringLines(geometry: THREE.BufferGeometry, colour = view.ink): THREE.LineSegments {
    const material = new THREE.LineBasicNodeMaterial({ color: colour, depthTest: !this.stringsOverAll });
    material.positionNode = positionLocal.add(cameraPosition.sub(positionLocal).mul(STRING_NEARER));
    const lines = new THREE.LineSegments(geometry, material);
    lines.userData.stringLine = true;
    return lines;
  }

  /** Sets the detail, one of `DETAIL_CHOICES`, and saves it on this machine unless `save` is false (the bench). */
  setDetail(pixels: number, save = true): void {
    if (!DETAIL_CHOICES.includes(pixels)) return;
    this.detailPixels = pixels;
    if (save) globalThis.localStorage?.setItem(DETAIL_KEY, String(pixels));
  }

  /** Triangles the last frame drew. */
  get drawnTriangleCount(): number {
    return this.drawnTriangles;
  }

  /**
   * Puts the coarser versions of a drawn surface's chunks beside them (decision 0097): a mesh a version, sharing its
   * chunk's vertices and material, hidden until a frame picks it. `release` frees their buffer when the surface goes.
   * Returns how many versions went on, none if the chunks don't match (the surface has been sent again since).
   */
  attachLevels(group: THREE.Group, decoded: DecodedLevels, release?: () => void): number {
    const chunks = group.children.filter((c) => !c.userData.level) as THREE.Mesh[];
    if (!group.parent || group.userData.detail || chunks.length !== decoded.chunks.length) {
      release?.();
      return 0;
    }
    let count = 0;
    const details: ChunkDetail[] = chunks.map((full, k) => {
      const meshOf = (level: ChunkLevel) => {
        const geometry = new THREE.BufferGeometry();
        for (const [name, attribute] of Object.entries(full.geometry.attributes)) geometry.setAttribute(name, attribute);
        const index = new THREE.BufferAttribute(level.indices, 1);
        index.normalized = true;
        geometry.setIndex(index);
        geometry.boundingBox = full.geometry.boundingBox;
        geometry.boundingSphere = full.geometry.boundingSphere;
        const mesh = new THREE.Mesh(geometry, full.material);
        mesh.renderOrder = full.renderOrder;
        mesh.visible = false;
        mesh.userData.level = true;
        group.add(mesh);
        count++;
        return mesh;
      };
      const levels = decoded.chunks[k].map(meshOf);
      const under = decoded.covered[k];
      const covered = under ? { levels: under.map(meshOf), errors: under.map((l) => l.error), triangles: under.map((l) => l.indices.length / 3) } : undefined;
      const triangles = [(full.geometry.index?.count ?? 0) / 3, ...decoded.chunks[k].map((l) => l.indices.length / 3)];
      return { full, levels, errors: decoded.chunks[k].map((l) => l.error), triangles, covered };
    });
    group.userData.detail = details;
    group.userData.releaseLevels = release;
    return count;
  }

  /**
   * Each chunk of each surface on show drawn with the coarsest version that's out by no more than the detail in
   * pixels, from where the camera is; and the triangles drawn counted, chunk by chunk in view.
   */
  private chooseDetail(): void {
    this.raiseDumps();
    const camera = this.camera;
    camera.updateMatrixWorld();
    this.frustum.setFromProjectionMatrix(this.viewProjection.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    const height = this.renderer.domElement.height || 1;
    const flat = this.noPerspective ? (camera as THREE.OrthographicCamera) : null;
    const flatPerMetre = flat ? (height * flat.zoom) / (flat.top - flat.bottom) : 0;
    const position = camera.position;
    const perMetre = (box: THREE.Box3) => flatPerMetre || height / (2 * Math.max(box.distanceToPoint(position), this.perspective.near) * this.halfTan);
    let drawn = this.ground?.group.visible ? this.ground.drawAt(perMetre(this.ground.box), this.detailPixels) : 0;
    for (const group of this.surfaces) {
      if (!group.visible) continue;
      // The walls two solids share are inside while both are drawn: shown when one of the tile's solids is hidden, or
      // the layer is seen through.
      const flags = group.userData.flags as SolidFlags | null | undefined;
      const walls = !flags || (lookPicture.look.value === 1 ? flags.leftOut : flags.hiddenCount) > 0 || !!group.userData.seeThrough;
      // Playing, a tile's walls show from its first start on; with one unit's solids only, everywhere.
      // A reach shown draws every solid whole, as a layer not playing.
      const playing = !!group.userData.playing && (play.reach.value as number) === 0;
      const rising = playing && !!group.userData.rising;
      const laid = !!group.userData.playing && !playing && (play.flat.value as number) === 1;
      const playAll = playing && (play.onlyUnit.value as number) >= 0;
      // Whether what's dug opens a face at all: cut down or along as it's dug, or gone after, not only coloured.
      const ground = (play.ground.value as number) === 1;
      const opening = playing && (ground || ((play.colourBy.value as number) === 0 && ((play.part.value as number) < 2 || (play.hideDone.value as number) === 1)));
      const now = play.now.value as number;
      const going = playing && !rising && goneBy() !== null;
      const gone = (mesh: THREE.Object3D) => this.leaveOutBuried && going && !!mesh.userData.playSpan && pieceGone(mesh.userData.playSpan as PieceSpan, now, play.minSpan.value as number, play.glow.value as number);
      const wallsOf = (mesh: THREE.Object3D) => walls || playAll || (laid && !!mesh.userData.reachWalls) || ((opening || rising) && now >= ((mesh.userData.playFrom as number | undefined) ?? Infinity));
      // A dump not begun isn't there, so what stands against it shows from the start.
      const coverWanted = (mesh: THREE.Object3D) => !this.leaveOutBuried || walls || playAll || laid || rising || (opening && now >= ((mesh.userData.playSpan as PieceSpan | undefined)?.opens ?? -Infinity));
      const details = group.userData.detail as ChunkDetail[] | undefined;
      if (!details) {
        for (const child of group.children) {
          child.visible = !gone(child) && (!child.userData.shared || wallsOf(child));
          const geometry = (child as THREE.Mesh).geometry;
          if (child.visible && geometry?.boundingBox && this.frustum.intersectsBox(geometry.boundingBox)) drawn += (geometry.index?.count ?? 0) / 3;
        }
        continue;
      }
      for (const chunk of details) {
        const box = chunk.full.geometry.boundingBox!;
        if (gone(chunk.full)) {
          for (const mesh of [chunk.full, ...chunk.levels, ...(chunk.covered?.levels ?? [])]) mesh.visible = false;
          continue;
        }
        if (chunk.full.userData.shared) {
          chunk.full.visible = wallsOf(chunk.full);
          if (chunk.full.visible && this.frustum.intersectsBox(box)) drawn += chunk.triangles[0];
          continue;
        }
        const scale = this.detailPixels > 0 ? perMetre(box) : 0;
        const coarsest = (errors: number[]) => {
          if (this.detailPixels > 0) for (let k = errors.length - 1; k >= 0; k--) if (errors[k] * scale <= this.detailPixels) return k + 1;
          return 0;
        };
        let pick = coarsest(chunk.errors);
        if (chunk.covered) {
          // Faces against another solid are drawn only when the shared walls are; the rest is then drawn without them.
          const { levels, errors, triangles } = chunk.covered;
          pick = Math.max(pick, 1);
          const under = coverWanted(chunk.full) ? Math.max(coarsest(errors), 1) : 0;
          levels.forEach((mesh, k) => (mesh.visible = under === k + 1));
          if (under > 0 && this.frustum.intersectsBox(box)) drawn += triangles[under - 1];
        }
        chunk.full.visible = pick === 0;
        chunk.levels.forEach((mesh, k) => (mesh.visible = pick === k + 1 && chunk.triangles[k + 1] > 0));
        if (this.frustum.intersectsBox(box)) drawn += chunk.triangles[pick];
      }
    }
    this.drawnTriangles = drawn;
  }

  /** The dumps at the play's hour, wherever it was set from: the clock, the slider or a picture (0139, DH2). */
  private raiseDumps(): void {
    for (const { group, table } of this.playing) if (table instanceof RisingTable && group.visible) table.stepTo(play.now.value as number);
  }

  /** How many dump solids playing are there at the play's hour, and the parts of their room filled added up. */
  dumpsNow(): { there: number; filled: number } {
    const out = { there: 0, filled: 0 };
    for (const { table } of this.playing) {
      if (!(table instanceof RisingTable)) continue;
      const l = table.levels(play.now.value as number);
      out.there += l.there;
      out.filled += l.filled;
    }
    return out;
  }

  /** tan of half the 3D field of view: half the screen height over the distance. */
  private get halfTan(): number {
    return Math.tan(THREE.MathUtils.degToRad((this.pictured instanceof THREE.PerspectiveCamera ? this.pictured : this.perspective).fov / 2));
  }

  /** How far the 3D camera sits so a distance it would have at 45 degrees shows the same on screen. */
  private atFieldOfView(distanceAt45: number): number {
    return (distanceAt45 * TAN_22_5) / this.halfTan;
  }

  /**
   * Switches between 3D and plan view over the same spot at about the same scale. Plan view pans
   * with the left button and zooms; it does not rotate (`CameraController`).
   */
  setPlanView(on: boolean): void {
    if (on === this.plan) return;
    this.switchPlan(on);
    this.onPlanChange?.(on);
  }

  /**
   * Where the camera is, to put it back after a page that looks from above (the Equipment screen opens in plan, and
   * leaving it puts the view back as it was).
   */
  cameraPose(): CameraPose {
    return {
      plan: this.plan,
      target: this.controls.target.clone(),
      position: this.perspective.position.clone(),
      direction: this.savedDirection.clone(),
      half: (this.orthographic.top - this.orthographic.bottom) / 2,
      zoom: this.orthographic.zoom,
    };
  }

  /** Puts the camera back where `cameraPose` found it, in plan or out of it; nothing while a section is open. */
  setCameraPose(pose: CameraPose): void {
    if (this.sectioned) return;
    const was = this.plan;
    this.controls.target.copy(pose.target);
    this.perspective.position.copy(pose.position);
    this.savedDirection.copy(pose.direction);
    if (pose.plan) {
      this.setPlanHalfHeight(pose.half);
      this.orthographic.zoom = pose.zoom;
      this.orthographic.updateProjectionMatrix();
      this.placePlanCamera(pose.target);
    }
    this.plan = pose.plan;
    this.controls.update();
    if (was !== pose.plan) this.onPlanChange?.(pose.plan);
  }

  /** The Play page comes in front, or goes: its view's shape is kept for a report's pictures. */
  showsPlay(on: boolean): void {
    this.onPlay = on;
    this.keepPlayShape();
  }

  private keepPlayShape(): void {
    const { clientWidth: w, clientHeight: h } = this.host;
    if (this.onPlay && w > 0 && h > 0) this.playAcross = w / h;
  }

  /** The view as Play has it, for a report's pictures (0138, RP5). */
  pictureView(): PictureView {
    const { target } = this.controls;
    const offset = this.perspective.position.clone().sub(target);
    const flat = this.orthographic;
    const high = this.plan ? (flat.top - flat.bottom) / flat.zoom : 2 * offset.length() * this.halfTan;
    return viewOf(this.plan, target.toArray().map((v, k) => v + this.origin[k]) as Vec3, offset.toArray(), high, this.playAcross);
  }

  /** The solids that play and are on show, all of them in a picture; null with none. */
  wholePit(): PictureView | null {
    const box = new THREE.Box3();
    for (const { group } of this.playing) {
      if (!group.visible) continue;
      for (const child of group.children) {
        const own = (child as THREE.Mesh).geometry?.boundingBox;
        if (own) box.union(own);
      }
    }
    if (box.isEmpty()) return null;
    const on = (v: THREE.Vector3) => v.toArray().map((x, k) => x + this.origin[k]);
    return wholeView(on(box.min), on(box.max));
  }

  /**
   * The pit as the run played has it at `hour`, from `from`, as a JPEG's data URL (0138, RP5): the layers on show in the Mining
   * look on white, whatever the view itself has, the ground plain, with no string, outline, route or mark over them; `ghost` leaves the dug blocks in, pale.
   * With `look`, in the colours of the look `SceneSync.pictureLook` has ready, what's being dug among them.
   * Drawn on the view's own canvas at the
   * picture's size and read in one go, then all of it put back, so nothing is seen of it.
   */
  takePicture(from: PictureView, hour: number, ghost = false, look = false): string {
    const middle = new THREE.Vector3(...from.at.map((v, k) => v - this.origin[k]));
    const half = from.high / 2;
    const reach = this.sceneRadius * 6 + from.high;
    const camera = from.plan ? new THREE.OrthographicCamera(-half * ACROSS, half * ACROSS, half, -half, 0.1, 2 * reach) : new THREE.PerspectiveCamera(FIELD_OF_VIEW_DEFAULT, ACROSS, 1, 1);
    if (camera instanceof THREE.PerspectiveCamera) {
      const far = half / Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
      camera.up.set(0, 0, 1);
      camera.position.copy(middle).addScaledVector(new THREE.Vector3(...towards(from)), far);
      [camera.near, camera.far] = [Math.max(0.05, far / 5000), far + reach];
    } else {
      camera.up.set(0, 1, 0);
      camera.position.set(middle.x, middle.y, middle.z + reach);
    }
    // Straight down has no up of its own but north.
    if (from.down > 89.9) camera.up.set(0, 1, 0);
    camera.lookAt(middle);
    camera.updateProjectionMatrix();

    const size = this.renderer.getSize(new THREE.Vector2());
    const ratio = this.renderer.getPixelRatio();
    const background = this.scene.background;
    const uniforms = [play.now, play.hideDone, play.greyAhead, play.part, play.colourBy, play.onlyUnit, play.minSpan, play.glow, play.reach, play.ownWork, play.ramps, lookPicture.look] as { value: number }[];
    const held = uniforms.map((u) => u.value);
    const over = this.overlay.visible;
    try {
      this.pictured = camera;
      setPlayLook(ghost ? { ...PLAY_LOOKS.mining, done: 'ghost' } : PLAY_LOOKS.mining);
      setPlaySpeed(0);
      play.reach.value = play.ramps.value = 0;
      play.now.value = hour;
      play.ownWork.value = lookPicture.look.value = look ? 1 : 0;
      this.overlay.visible = false;
      this.ground?.setPlain(true);
      this.scene.background = new THREE.Color(0xffffff);
      this.renderer.setPixelRatio(1);
      this.renderer.setSize(PICTURE.width, PICTURE.height, false);
      this.chooseDetail();
      this.draw();
      return this.renderer.domElement.toDataURL('image/jpeg', PICTURE_QUALITY);
    } finally {
      this.pictured = null;
      uniforms.forEach((u, k) => (u.value = held[k]));
      this.overlay.visible = over;
      this.ground?.setPlain(false);
      this.scene.background = background;
      this.renderer.setPixelRatio(ratio);
      this.renderer.setSize(size.x, size.y);
      if (this.host.clientWidth > 0 && this.host.clientHeight > 0) {
        this.chooseDetail();
        this.draw();
      }
    }
  }

  /**
   * Leaves plan for 3D looking straight down on the same spot at the same scale, north up, as holding the turn key
   * and dragging does: the turn then tilts it from there. Just short of straight down, where a turn stops.
   */
  tiltFromPlan(): void {
    if (!this.plan || this.sectioned) return;
    this.savedDirection.set(0, -Math.sin(TILT_FROM_PLAN), Math.cos(TILT_FROM_PLAN));
    this.setPlanView(false);
    this.perspective.updateMatrixWorld();
  }

  private switchPlan(on: boolean): void {
    const target = this.controls.target.clone();
    const tan = this.halfTan;
    if (on) {
      const offset = this.perspective.position.clone().sub(target);
      this.savedDirection.copy(offset).normalize();
      this.setPlanHalfHeight(offset.length() * tan);
      this.orthographic.zoom = 1;
      this.placePlanCamera(target);
    } else {
      const half = (this.orthographic.top - this.orthographic.bottom) / 2 / this.orthographic.zoom;
      this.perspective.position.copy(target).addScaledVector(this.savedDirection, half / tan);
    }
    this.plan = on;
    this.controls.update();
  }

  /** World units per screen pixel at `p`: keeps handles and markers one size on screen. */
  pixelSize(p: THREE.Vector3): number {
    const h = this.renderer.domElement.clientHeight || 1;
    if (this.noPerspective) {
      const flat = this.camera as THREE.OrthographicCamera;
      return (flat.top - flat.bottom) / flat.zoom / h;
    }
    return (this.perspective.position.distanceTo(p) * 2 * this.halfTan) / h;
  }

  private setPlanHalfHeight(half: number): void {
    const { clientWidth: w, clientHeight: h } = this.host;
    const aspect = w > 0 && h > 0 ? w / h : 1;
    Object.assign(this.orthographic, { left: -half * aspect, right: half * aspect, top: half, bottom: -half });
    this.orthographic.updateProjectionMatrix();
  }

  /** The plan camera straight above `target`, high enough to see everything below it. */
  private placePlanCamera(target: THREE.Vector3): void {
    this.orthographic.position.set(target.x, target.y, target.z + Math.max(this.sceneRadius * 4, 1000));
    this.orthographic.lookAt(target);
  }

  /** Triangles in the visible surfaces and copies. */
  get triangleCount(): number {
    let total = 0;
    for (const m of [...this.surfaces, ...this.copies, ...(this.ground ? [this.ground.group] : [])]) if (m.visible) total += m.userData.triangles as number;
    return total;
  }

  get baseTriangleCount(): number {
    return this.surfaces.reduce((sum, m) => sum + (m.userData.triangles as number), 0);
  }

  /**
   * Adds a surface as one mesh per chunk, all sharing one material. Normals are left out: with no
   * normal attribute three shades flat from screen-space derivatives. `release` runs when the
   * surface is removed (frees a shared buffer the chunks still view). A surface is coloured by RL
   * over its own range unless `byRl` is false; `setLook` changes that afterwards.
   */
  addMesh(decoded: DecodedMesh, release?: () => void, options: { colour?: number; over?: boolean; byRl?: boolean } = {}): THREE.Group {
    const { colour = SURFACE_COLOURS[this.surfaces.length % SURFACE_COLOURS.length], over = false } = options;
    // A grid that carries values is coloured by them, still shaded by the light: its thickness on the smooth ramp, or one
    // of its grids (ash, RD) in bands with contour lines, to check blocks against by eye (decision 0061).
    const value = decoded.header.value;
    const byValue = value?.name === 'variable';
    const material = new (over ? THREE.MeshStandardMaterial : THREE.MeshStandardNodeMaterial)({
      color: value ? 0xffffff : colour,
      vertexColors: value !== undefined && !byValue,
      roughness: 0.92,
      metalness: 0,
      // A copy drawn over everything, as a selected string is, so a solid inside the pit still shows.
      // A solid is closed, so its walls' insides are never seen: only their outsides are drawn (decision 0097).
      side: over || decoded.header.solids ? THREE.FrontSide : THREE.DoubleSide,
      depthTest: !over,
      depthWrite: !over,
      flatShading: true,
    });
    // Seen through, a surface is drawn once, not back faces then front: it's open, so that order buys nothing.
    material.forceSinglePass = true;
    // A copy over everything goes with the see-through surfaces, last, so none of them draws over it.
    if (over) material.transparent = true;
    if (over) lightUp(material, colour);
    const group = new THREE.Group();
    group.name = decoded.header.name;
    group.userData.triangles = decoded.header.triangles;
    group.userData.release = release;
    const z = decoded.chunks.reduce((r, c) => [Math.min(r[0], c.min[2]), Math.max(r[1], c.max[2])], [Infinity, -Infinity]);
    group.userData.zRange = z[0] <= z[1] ? z : null;
    // Where the surface lies up and down, by its chunks weighted by triangles: what see-through surfaces sort by.
    const weight = decoded.chunks.reduce((n, c) => n + c.indices.length, 0);
    group.userData.meanZ = weight > 0 ? decoded.chunks.reduce((sum, c) => sum + ((c.min[2] + c.max[2]) / 2) * c.indices.length, 0) / weight : 0;
    // A layer's solids: a table of which are hidden and selected, read by the shader (decision 0060).
    const flags = decoded.header.solids ? new SolidFlags(decoded.header.solids) : null;
    // Surfaces and grids are drawn a hair farther than they are, so where a solid lies on one it's the solid that
    // shows: the overburden's top is the topography and a coal block's floor its seam grid, and two things in one place
    // otherwise show in patches of each, changing as the view moves. Solids are drawn where they are, so one solid's
    // faces never come through another's.
    if (!flags && !over) {
      const farther = this.renderer.reversedDepthBuffer ? -1 : 1;
      material.polygonOffset = true;
      material.polygonOffsetFactor = farther * SURFACE_FARTHER_SLOPE;
      material.polygonOffsetUnits = farther * SURFACE_FARTHER_UNITS;
    }
    if (flags && material instanceof THREE.MeshStandardNodeMaterial) flags.hideHidden(material);
    group.userData.flags = flags;
    if (!over && !value && material instanceof THREE.MeshStandardNodeMaterial) {
      const rl = flags ? colourByLayer(material, colour) : colourByRl(material, colour);
      if (!flags) rl.byRl.value = options.byRl === false ? 0 : 1;
      if (group.userData.zRange) setBands(rl, bandsFor(z[0] + this.originZ, z[1] + this.originZ, this.originZ, null), true);
      group.userData.rl = rl;
      // A solid coloured by a field takes the colour its table gives it (decision 0140).
      if (flags) flags.colourBySolid(material);
      if (flags) tagSolids(material);
    }
    if (byValue && value && material instanceof THREE.MeshStandardNodeMaterial) {
      const bands = valueBands(value.min, value.max);
      setBands(colourByValue(material, NO_VALUE_GREY), bands, true);
      group.userData.valueBands = bands;
    }
    // Grid tiles of one size share an index array; share the attribute so it uploads once.
    const indexAttributes = new Map<Uint16Array, THREE.BufferAttribute>();
    for (const chunk of decoded.chunks) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute('position', new THREE.BufferAttribute(chunk.positions, 3));
      if (value && chunk.values && !byValue) geometry.setAttribute('color', new THREE.BufferAttribute(valueColours(chunk.values, value), 3, true));
      if (value && chunk.values && byValue) geometry.setAttribute('value', new THREE.BufferAttribute(nodeValues(chunk.values, value), 1));
      if (chunk.solids) geometry.setAttribute('solid', new THREE.BufferAttribute(chunk.solids, 1));
      let index = indexAttributes.get(chunk.indices);
      if (!index) {
        index = new THREE.BufferAttribute(chunk.indices, 1);
        // Without this, three's WebGPU backend widens u16 indices to u32 on upload.
        index.normalized = true;
        indexAttributes.set(chunk.indices, index);
      }
      geometry.setIndex(index);
      // Bounds come from the shell, so three never walks the positions to find them.
      geometry.boundingBox = new THREE.Box3(new THREE.Vector3(...chunk.min), new THREE.Vector3(...chunk.max));
      geometry.boundingSphere = geometry.boundingBox.getBoundingSphere(new THREE.Sphere());
      const mesh = new THREE.Mesh(geometry, material);
      mesh.renderOrder = over ? OVER_ORDER : 0;
      // The walls two solids share: shown each frame only when one of the tile's solids is hidden (chooseDetail).
      if (chunk.shared) mesh.userData.shared = true;
      group.add(mesh);
    }
    this.surfaces.push(group);
    this.content.add(group);
    return group;
  }

  /**
   * The selected solids of a layer drawn over everything, so one inside the pit still shows: the layer's own geometry
   * again, with all but the selected solids folded away by its table. Nothing is fetched or copied.
   */
  addSolidHighlight(group: THREE.Group, colour: number): THREE.Group | null {
    const flags = group.userData.flags as SolidFlags | null | undefined;
    if (!flags) return null;
    const material = new THREE.MeshStandardNodeMaterial({ color: colour, roughness: 0.92, metalness: 0, side: THREE.FrontSide, depthTest: false, depthWrite: false, flatShading: true });
    material.forceSinglePass = true;
    material.transparent = true;
    lightUp(material, colour);
    flags.onlySelected(material);
    const over = new THREE.Group();
    over.name = `${group.name} selected`;
    // Full detail and the shared walls, so a picked solid shows whole with its outline exact; not the coarser versions.
    for (const child of group.children) {
      if (child.userData.level) continue;
      const mesh = new THREE.Mesh((child as THREE.Mesh).geometry, material);
      mesh.renderOrder = OVER_ORDER;
      over.add(mesh);
    }
    this.content.add(over);
    return over;
  }

  /** Takes a highlight off: its material only, as the geometry is its layer's. */
  removeSolidHighlight(over: THREE.Group): void {
    this.content.remove(over);
    const first = over.children[0] as THREE.Mesh | undefined;
    (first?.material as THREE.Material | undefined)?.dispose();
  }

  removeMesh(group: THREE.Group): void {
    this.setCopies(1);
    this.surfaces = this.surfaces.filter((s) => s !== group);
    this.content.remove(group);
    let material: THREE.Material | undefined;
    for (const child of group.children) {
      const mesh = child as THREE.Mesh;
      mesh.geometry.dispose();
      material = mesh.material as THREE.Material;
    }
    material?.dispose();
    (group.userData.flags as SolidFlags | null | undefined)?.dispose();
    (group.userData.release as (() => void) | undefined)?.();
    (group.userData.releaseLevels as (() => void) | undefined)?.();
  }

  /** The local z a drawn surface spans, or null if it has nothing in it. */
  zRange(group: THREE.Group): [number, number] | null {
    return (group.userData.zRange as [number, number] | null | undefined) ?? null;
  }

  /**
   * How a drawn surface looks: by RL in `look.bands` or in the layer's colour, and how see-through.
   * Colour is uniforms only. Seen-through surfaces draw after the solid ones, back to front by chunk,
   * and don't hide what's behind them from the depth test.
   */
  setLook(group: THREE.Group, look: SurfaceLook): void {
    const mesh = group.children[0] as THREE.Mesh | undefined;
    const material = mesh?.material as THREE.MeshStandardNodeMaterial | undefined;
    if (!material) return;
    const rl = group.userData.rl as RlUniforms | undefined;
    if (rl) {
      rl.layerColour.value.setHex(look.colour);
      rl.byRl.value = look.byRl ? 1 : 0;
      if (look.bands) setBands(rl, look.bands, look.lines);
    } else if (!material.vertexColors) {
      material.color.setHex(look.colour);
    }
    const through = look.opacity < 1;
    if (material.transparent !== through) {
      material.transparent = through;
      material.depthWrite = !through;
      // Seen through, a solid's far walls show their insides too.
      if (group.userData.flags) material.side = through ? THREE.DoubleSide : THREE.FrontSide;
      material.needsUpdate = true;
      if (!through) for (const child of group.children) child.renderOrder = 0;
    }
    material.opacity = look.opacity;
    // A solid seen through has no edges drawn: its pixels are a mix of it and what's behind.
    if (material.userData.seenThrough) material.userData.seenThrough.value = through ? 1 : 0;
    group.userData.seeThrough = through;
  }

  /**
   * Orders the see-through surfaces on show a whole surface at a time, farthest up or down from the camera
   * first: looking down on a pit, the floor, then the roof, then the topography. Left to three, each chunk
   * sorts on its own and grid tiles of two surfaces interleave, a patchwork of which is on top. Returns how
   * many there are.
   */
  private orderSeeThrough(): number {
    const through = [...this.surfaces, ...(this.ground ? [this.ground.group] : [])].filter((s) => s.visible && s.userData.seeThrough);
    const height = this.camera.position.z;
    const far = (g: THREE.Group) => Math.abs(height - (g.userData.meanZ as number));
    through.sort((a, b) => far(b) - far(a));
    through.forEach((group, k) => {
      for (const child of group.children) child.renderOrder = (k + 1) / (through.length + 1);
    });
    return through.length;
  }

  /** Lights a drawn surface up in `colour`, or with null puts it back. */
  setLit(group: THREE.Group, colour: number | null): void {
    const mesh = group.children[0] as THREE.Mesh | undefined;
    if (mesh) lightUp(mesh.material as THREE.MeshStandardNodeMaterial, colour);
  }

  /** How far along the ray through a point on screen it first meets a group, if it does. */
  distanceTo(group: THREE.Group, x: number, y: number): number | null {
    this.raycaster.setFromCamera(new THREE.Vector2(x, y), this.camera);
    const { ray } = this.raycaster;
    const [a, b, c, hit] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    let nearest: number | null = null;
    // Not three's own raycast: it reads the index through `normalized`, which is on for the WebGPU upload.
    for (const child of group.children) {
      // The full chunks only: a coarser version drawn far off isn't where the surface is.
      if (child.userData.level) continue;
      const { geometry } = child as THREE.Mesh;
      if (!geometry.boundingBox || !geometry.index || !ray.intersectsBox(geometry.boundingBox)) continue;
      const corners = geometry.getAttribute('position').array;
      const index = geometry.index.array;
      for (let k = 0; k < index.length; k += 3) {
        a.fromArray(corners, index[k] * 3);
        b.fromArray(corners, index[k + 1] * 3);
        c.fromArray(corners, index[k + 2] * 3);
        if (!ray.intersectTriangle(a, b, c, false, hit)) continue;
        const distance = hit.distanceTo(ray.origin);
        if (nearest === null || distance < nearest) nearest = distance;
      }
    }
    return nearest;
  }

  /** Tiles `n - 1` copies of the loaded surfaces beside them, sharing GPU buffers. Returns the scene's triangle count. */
  setCopies(n: number): number {
    for (const c of this.copies) this.content.remove(c);
    this.copies = [];
    if (n > 1 && this.surfaces.length > 0) {
      const box = new THREE.Box3();
      for (const s of this.surfaces) box.expandByObject(s);
      const size = box.getSize(new THREE.Vector3());
      const columns = Math.ceil(Math.sqrt(n));
      for (let k = 1; k < n; k++) {
        const offset = new THREE.Vector3((k % columns) * size.x * 1.05, Math.floor(k / columns) * size.y * 1.05, 0);
        for (const s of this.surfaces) {
          // Cloned chunk meshes share the original geometry and material: the full chunks only, drawn whole, so the
          // copies measure the card on every triangle (a copy isn't given coarser versions, decision 0097).
          const copy = new THREE.Group();
          for (const child of s.children) {
            if (child.userData.level) continue;
            const mesh = (child as THREE.Mesh).clone();
            mesh.visible = !child.userData.shared;
            copy.add(mesh);
          }
          copy.position.copy(offset);
          copy.userData.triangles = s.userData.triangles;
          this.copies.push(copy);
          this.content.add(copy);
        }
      }
    }
    return this.triangleCount;
  }

  /** Frames everything loaded from the south-east, looking down at about 35 degrees. */
  fitView(): void {
    const box = new THREE.Box3().setFromObject(this.content);
    if (box.isEmpty()) return;
    const centre = box.getCenter(new THREE.Vector3());
    const size = box.getSize(new THREE.Vector3());
    this.sceneRadius = size.length() / 2;
    this.controls.target.copy(centre);
    if (this.plan) {
      const { clientWidth: w, clientHeight: h } = this.host;
      this.setPlanHalfHeight(Math.max(size.y / 2, size.x / 2 / (w > 0 && h > 0 ? w / h : 1)) * 1.1);
      this.orthographic.zoom = 1;
      this.placePlanCamera(centre);
    } else {
      const direction = new THREE.Vector3(0.45, -0.75, 0.6).normalize();
      this.perspective.position.copy(centre).addScaledVector(direction, this.atFieldOfView(this.sceneRadius * FIT_RADII_AT_45));
    }
    this.controls.update();
  }

  /**
   * Frames a box (local coordinates) from the current direction, as `fitView` frames everything: in plan, straight
   * above it. What ✎ in the Face design panel does with the line it gives you.
   */
  frameBox(min: Vec3, max: Vec3): void {
    const box = new THREE.Box3(new THREE.Vector3(...min), new THREE.Vector3(...max));
    const centre = box.getCenter(new THREE.Vector3());
    const size = box.getSize(new THREE.Vector3());
    const radius = Math.max(size.length() / 2, MIN_FRAME_RADIUS);
    const direction = this.perspective.position.clone().sub(this.controls.target).normalize();
    this.controls.target.copy(centre);
    if (this.plan) {
      const { clientWidth: w, clientHeight: h } = this.host;
      this.setPlanHalfHeight(Math.max(size.y / 2, size.x / 2 / (w > 0 && h > 0 ? w / h : 1), MIN_FRAME_RADIUS) * 1.2);
      this.orthographic.zoom = 1;
      this.placePlanCamera(centre);
    } else {
      // Far enough back for its height, as fitView, and for its width too: a long line across a narrow view.
      const across = (2 * radius * FRAME_MARGIN) / (2 * this.halfTan * Math.max(this.perspective.aspect, 0.1));
      this.perspective.position.copy(centre).addScaledVector(direction, Math.max(this.atFieldOfView(radius * FIT_RADII_AT_45), across));
    }
    this.controls.update();
  }

  /**
   * Moves the view to look at `point` from the current direction, no farther than `distance` would be at 45
   * degrees (so it shows the same width whatever the field of view).
   */
  focusOn(point: Vec3, distance = 600): void {
    const target = new THREE.Vector3(...point);
    const offset = this.perspective.position.clone().sub(this.controls.target);
    this.controls.target.copy(target);
    if (this.plan) {
      this.placePlanCamera(target);
    } else {
      offset.setLength(Math.min(offset.length(), this.atFieldOfView(distance)));
      this.perspective.position.copy(target).add(offset);
    }
    this.controls.update();
  }

  get bounds(): THREE.Box3 {
    return new THREE.Box3().setFromObject(this.content);
  }

  /** Resolves once the next frame has rendered and the GPU has finished it. */
  nextFrame(): Promise<FrameTiming> {
    return new Promise((resolve) => this.frameWaiters.push(resolve));
  }

  /** Shows only the surfaces whose names pass `keep` (all of them when `keep` is omitted). */
  showOnly(keep?: (name: string) => boolean): void {
    for (const s of this.surfaces) s.visible = keep ? keep(s.name) : true;
  }

  rayFromNdc(x: number, y: number): { origin: Vec3; direction: Vec3 } {
    this.raycaster.setFromCamera(new THREE.Vector2(x, y), this.camera);
    const { origin, direction } = this.raycaster.ray;
    return { origin: [origin.x, origin.y, origin.z], direction: [direction.x, direction.y, direction.z] };
  }

  clientToNdc(clientX: number, clientY: number): [number, number] {
    const rect = this.renderer.domElement.getBoundingClientRect();
    return [((clientX - rect.left) / rect.width) * 2 - 1, -((clientY - rect.top) / rect.height) * 2 + 1];
  }

  /** A point in the view's coordinates on the screen, and whether it's behind the camera or past its far plane. */
  clientOf(p: THREE.Vector3): { x: number; y: number; off: boolean } {
    const rect = this.renderer.domElement.getBoundingClientRect();
    const ndc = p.clone().project(this.camera);
    return { x: rect.left + ((ndc.x + 1) / 2) * rect.width, y: rect.top + ((1 - ndc.y) / 2) * rect.height, off: ndc.z < -1 || ndc.z > 1 };
  }

  projectToClient(p: THREE.Vector3): [number, number] {
    const rect = this.renderer.domElement.getBoundingClientRect();
    const ndc = p.clone().project(this.camera);
    return [rect.left + ((ndc.x + 1) / 2) * rect.width, rect.top + ((1 - ndc.y) / 2) * rect.height];
  }

  dispose(): void {
    this.renderer.setAnimationLoop(null);
    this.resizeObserver.disconnect();
    this.controls.dispose();
    this.pitLook.dispose();
    this.marks.dispose();
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }

  /** `performance.now()` until which frames aren't drawn: a turn or zoom waiting for its pick (camera.ts). */
  private heldUntil = 0;

  holdFrames(ms: number): void {
    this.heldUntil = ms > 0 ? performance.now() + ms : 0;
  }

  /**
   * Plays a schedule on the solid layers it reached (decision 0123): each layer's solids take their tasks from `tasksOf` by id,
   * coloured a unit as `colourPlay` was last told; `stepped` for the release logic (0134), where every task of a solid takes its turn as
   * `stepPlay` goes on. Returns how many solids it reached and how long the tables took to make.
   */
  startPlay(tasksOf: (id: string) => SolidTasks | undefined, stepped = false, riseOf?: (id: string) => readonly Rise[] | undefined): { solids: number; layers: number; dumps: number; ms: number } {
    this.stopPlay(false);
    const t0 = performance.now();
    this.playPalette = unitPalette(this.playColours);
    let solids = 0;
    let layers = 0;
    let dumps = 0;
    for (const group of this.surfaces) {
      const flags = group.userData.flags as SolidFlags | null | undefined;
      const first = group.children.find((c) => !c.userData.level) as THREE.Mesh | undefined;
      if (!flags || !first || !(first.material instanceof THREE.MeshStandardNodeMaterial)) continue;
      const extents = solidExtents(group, flags.ids.length);
      let table = new PlayTable(flags, extents, tasksOf, stepped);
      if (table.reached === 0) {
        table.dispose();
        // A layer of dumps rises; one that has solids the run digs plays as the pit does.
        if (!riseOf || !flags.ids.some((id) => riseOf(id) !== undefined)) continue;
        table = new RisingTable(flags, extents, riseOf);
      }
      const rising = table instanceof RisingTable;
      if (!rising) table.setRamps(this.ramps);
      table.apply(first.material, flags, this.playPalette);
      group.userData.playing = true;
      group.userData.rising = rising;
      this.timePieces(group, table);
      this.playing.push({ group, table, material: first.material });
      // Hidden layers play too (shown later, they're at the same time), but only those on show are counted.
      if (group.visible) {
        if (rising) dumps += table.reached;
        else {
          solids += table.reached;
          layers++;
        }
      }
    }
    if (this.reachShown) this.showReach(this.reachShown);
    return { solids, layers, dumps, ms: performance.now() - t0 };
  }

  /** When each piece of a tile can show as it plays: its shared walls from the first of its solids to start, its faces against
   * another from the first of either, and nothing of it once all its solids are dug. */
  private timePieces(group: THREE.Group, table: PlayTable): void {
    for (const child of group.children) {
      if (child.userData.level) continue;
      if (child.userData.shared) child.userData.playFrom = table.firstStartIn(child as THREE.Mesh);
      child.userData.playSpan = table.spanOf(child as THREE.Mesh);
    }
  }

  /** A colour a unit of what plays, as their legend has them (decision 0140), now and for the next play. */
  colourPlay(colours: readonly number[]): void {
    this.playColours = colours;
    if (this.playPalette) paintPalette(this.playPalette, colours);
  }

  /** What plays given other tasks (a dependency left out to try, 0134), the layers and their shaders as they are; the
   * milliseconds it took. */
  retimePlay(tasksOf: (id: string) => SolidTasks | undefined): number {
    const t0 = performance.now();
    for (const { group, table, reachOnly } of this.playing) {
      if (reachOnly) continue;
      table.setTasks(tasksOf, true);
      this.timePieces(group, table);
    }
    return performance.now() - t0;
  }

  /** Colours the ground rolling ramps leave standing on what plays, by the clock, from when its strip is started (0142);
   * none puts it back. */
  showRamps(rampOf: ReadonlyMap<string, RampGround> | null): void {
    this.ramps = rampOf;
    for (const { group, table, material, reachOnly, reachOn } of this.playing) {
      if (reachOnly || group.userData.rising || !table.setRamps(rampOf)) continue;
      // Under a reach the play's shader is put back, with this, when the reach goes.
      if (!reachOn && this.playPalette) table.apply(material, group.userData.flags as SolidFlags, this.playPalette);
    }
  }

  /** Draws the trucks' way out over the solids (0142), or none; how many stretches it has. */
  showWayOut(way: WayOut | null): number {
    if (!way && !this.wayOut) return 0;
    if (!this.wayOut) this.overlay.add((this.wayOut = new WayOutLayer()).group);
    return this.wayOut.show(way, this.origin);
  }

  /** Each solid of several tasks on the one released at `now`, for a play in steps. */
  stepPlay(now: number): void {
    for (const { table, reachOnly } of this.playing) if (!reachOnly) table.stepTo(now);
  }

  /** Puts every played layer back as it was; a reach shown stays shown unless `keepReach` is false. */
  stopPlay(keepReach = true): void {
    for (const { group, table, material } of this.playing) {
      stopPlaying(material);
      table.dispose();
      group.userData.playing = false;
      group.userData.rising = false;
    }
    this.playing = [];
    this.playPalette?.dispose();
    this.playPalette = null;
    if (keepReach && this.reachShown) this.showReach(this.reachShown);
  }

  /** Shows the reach on show again, for solids loaded since: a big mine's tiles still arrive after the pit is painted. */
  reachAgain(): void {
    if (!this.reachShown) return;
    // A tile drawn again took its place: the table the old one had for the reach goes with it.
    const gone = this.playing.filter((p) => p.reachOnly && !this.surfaces.includes(p.group));
    for (const { table } of gone) table.dispose();
    this.playing = this.playing.filter((p) => !gone.includes(p));
    this.showReach(this.reachShown);
  }

  /**
   * Shows a rates row's or a unit's reach on the pit (decision 0123, SS3): every solid whole, those in `levelOf` strong
   * (2) or pale (1) in `colour`, the rest grey, over whatever plays; none puts the play back. Layers not playing take a
   * table of their own for it. Returns how many solids it shows on layers on show.
   */
  showReach(reach: Reach | null): number {
    this.reachShown = reach;
    if (!reach) {
      play.reach.value = 0;
      play.flat.value = 0;
      const own = this.playing.filter((p) => p.reachOnly);
      for (const { group, table, material } of own) {
        stopPlaying(material);
        table.dispose();
        group.userData.playing = false;
      }
      this.playing = this.playing.filter((p) => !p.reachOnly);
      // The play's own look back on the layers that play.
      for (const p of this.playing) {
        p.table.setReach(null);
        if (p.reachOn && this.playPalette) p.table.apply(p.material, p.group.userData.flags as SolidFlags, this.playPalette);
        p.reachOn = false;
      }
      if (this.playing.length === 0) {
        this.playPalette?.dispose();
        this.playPalette = null;
      }
      return 0;
    }
    (play.reachColour.value as THREE.Color).setHex(reach.colour);
    play.reach.value = 1;
    this.playPalette ??= unitPalette(this.playColours);
    for (const group of this.surfaces) {
      if (this.playing.some((p) => p.group === group)) continue;
      const flags = group.userData.flags as SolidFlags | null | undefined;
      const first = group.children.find((c) => !c.userData.level) as THREE.Mesh | undefined;
      if (!flags || !first || !(first.material instanceof THREE.MeshStandardNodeMaterial)) continue;
      if (!flags.ids.some((id) => reach.levelOf.has(id) || reach.paint?.has(id) || reach.dotted?.has(id))) continue;
      const table = new PlayTable(flags, [], () => undefined);
      group.userData.playing = true;
      this.playing.push({ group, table, material: first.material, reachOnly: true });
    }
    let shown = 0;
    let all = 0;
    for (const p of this.playing) {
      const n = p.table.setReach(reach.levelOf, reach.paint, reach.dotted);
      // Its shader put on once; a reach asked again only rewrites the numbers.
      if (p.group.visible) all += (p.group.userData.flags as SolidFlags).ids.length;
      if (reach.flat) {
        let [low, high] = [Infinity, -Infinity];
        for (const child of p.group.children) {
          const box = (child as THREE.Mesh).geometry?.boundingBox;
          if (box) [low, high] = [Math.min(low, box.min.z), Math.max(high, box.max.z)];
          if (child.userData.shared) child.userData.reachWalls = p.table.reachesIn(child as THREE.Mesh);
        }
        p.table.floor.value = low - 0.02 * (high - low);
      }
      if (!p.reachOn) p.table.applyReach(p.material, p.group.userData.flags as SolidFlags);
      p.reachOn = true;
      if (p.group.visible) shown += n;
    }
    play.flat.value = reach.flat && 2 * shown < all ? 1 : 0;
    return shown;
  }

  /**
   * A route through points in the view's coordinates (0131, S6c): a line from block to block in the path's order, a dot
   * on each and a bigger one where it starts, over the solids; none takes it away. `width` in pixels, to stand out from the
   * strings it lies along.
   */
  showRoute(points: readonly THREE.Vector3[] | null, colour = 0x111827, width = 1): void {
    if (this.route) {
      this.overlay.remove(this.route);
      this.route.traverse((o) => {
        const m = o as THREE.Mesh;
        m.geometry?.dispose();
        (m.material as THREE.Material | undefined)?.dispose();
      });
      this.route = null;
    }
    if (!points || points.length === 0) return;
    const group = new THREE.Group();
    group.name = 'route';
    const line = width > 1 ? wideLine(points, colour, width) : new THREE.Line(new THREE.BufferGeometry().setFromPoints(points as THREE.Vector3[]), new THREE.LineBasicNodeMaterial({ color: colour, depthTest: false, transparent: true, opacity: 0.85 }));
    const dots = new THREE.Points(new THREE.BufferGeometry().setFromPoints(points as THREE.Vector3[]), new THREE.PointsNodeMaterial({ color: colour, size: 5, sizeAttenuation: false, depthTest: false }));
    const start = new THREE.Points(new THREE.BufferGeometry().setFromPoints([points[0]]), new THREE.PointsNodeMaterial({ color: colour, size: 11, sizeAttenuation: false, depthTest: false }));
    for (const o of [line, dots, start]) {
      o.renderOrder = 10;
      group.add(o);
    }
    this.route = group;
    this.overlay.add(group);
  }

  /** How many points the route on show has; 0 for none. */
  get routePoints(): number {
    const dots = this.route?.children[1] as THREE.Points | undefined;
    return dots ? dots.geometry.getAttribute('position').count : 0;
  }

  /** Whether every point of the route on show is inside the view. */
  get routeInView(): boolean {
    const at = (this.route?.children[1] as THREE.Points | undefined)?.geometry.getAttribute('position');
    if (!at) return false;
    const p = new THREE.Vector3();
    return Array.from({ length: at.count }, (_, k) => p.fromBufferAttribute(at, k).project(this.camera)).every((q) => Math.abs(q.x) <= 1 && Math.abs(q.y) <= 1);
  }

  /**
   * Takes a schedule's mined-out topography (decision 0123, SS6), hidden until `showGround`, in place of any it had;
   * null takes it away. `key` names what it was worked out from, `surface` the starting surface it stands in for.
   */
  setGround(ground: { key: string; surface: string; data: GroundData } | null): { triangles: number; ms: number } {
    const t0 = performance.now();
    this.showGround(false);
    if (this.ground) {
      this.content.remove(this.ground.group);
      this.ground.dispose();
      this.ground = null;
    }
    if (!ground) return { triangles: 0, ms: 0 };
    const farther = this.renderer.reversedDepthBuffer ? -1 : 1;
    this.ground = new MinedOutGround(ground.key, ground.surface, ground.data, this.originZ, { factor: farther * SURFACE_FARTHER_SLOPE, units: farther * SURFACE_FARTHER_UNITS });
    this.content.add(this.ground.group);
    return { triangles: this.ground.triangles, ms: performance.now() - t0 };
  }

  /** What the ground held was worked out from, or null. */
  get groundKey(): string | null {
    return this.ground?.key ?? null;
  }

  /** The starting surface the ground held stands in for, or null. */
  get groundSurface(): string | null {
    return this.ground?.surface ?? null;
  }

  /** The ground as a drawn surface, for its look; null with none on show. */
  get groundShown(): THREE.Group | null {
    return this.ground?.group.visible ? this.ground.group : null;
  }

  /** Puts the mined-out topography on show in place of its starting surface, or takes it off and the surface back. */
  showGround(on: boolean): void {
    const next = on && this.ground !== null;
    if (next === (this.groundShown !== null)) return;
    this.ground!.group.visible = next;
    play.ground.value = next ? 1 : 0;
    void playOver(next ? this.ground!.surface : null);
    this.onGround?.(next ? this.ground!.surface : null);
  }

  /** Where a ray (view coordinates) first meets the mined-out topography on show, as it stands at the play's hour. */
  groundHit(origin: Vec3, direction: Vec3): { local: Vec3; distance: number; surface: string } | null {
    if (!this.ground?.group.visible) return null;
    const hit = rayOnGround(this.ground.data, play.now.value as number, origin, direction);
    return hit && { ...hit, surface: this.ground.surface };
  }

  /**
   * Draws what was dug in each period (decision 0123, SS6), over the solids; null takes them away. `positions` holds each
   * segment's two ends, the periods in order, `periods` each one's end, colour and how many ends it has. None is on show
   * until `outlinesTo` reaches its end.
   */
  setOutlines(outlines: { key: string; positions: Float32Array; periods: readonly { end: number; colour: string; count: number }[] } | null): void {
    if (this.outlines) {
      this.overlay.remove(this.outlines.lines);
      this.outlines.lines.geometry.dispose();
      (this.outlines.lines.material as THREE.Material).dispose();
      this.outlines = null;
    }
    if (!outlines || outlines.positions.length === 0) return;
    const colours = new Float32Array(outlines.positions.length);
    const colour = new THREE.Color();
    const counts: number[] = [];
    let at = 0;
    for (const p of outlines.periods) {
      colour.set(p.colour);
      for (let k = 0; k < p.count; k++) colours.set([colour.r, colour.g, colour.b], 3 * (at + k));
      at += p.count;
      counts.push(at / 2);
    }
    const geometry = new LineSegmentsGeometry();
    geometry.setPositions(outlines.positions);
    geometry.setColors(colours);
    const lines = new LineSegments2(geometry, new THREE.Line2NodeMaterial({ vertexColors: true, linewidth: OUTLINE_PX, worldUnits: false, depthTest: false }));
    lines.name = 'Period outlines';
    lines.frustumCulled = false;
    lines.renderOrder = 9;
    lines.visible = false;
    this.overlay.add(lines);
    this.outlines = { key: outlines.key, lines, ends: outlines.periods.map((p) => p.end), counts };
  }

  /** What the outlines held were worked out from, or null. */
  get outlinesKey(): string | null {
    return this.outlines?.key ?? null;
  }

  /** Shows the outlines of the periods ended by `now`, or none; how many periods that is. */
  outlinesTo(now: number | null): number {
    const o = this.outlines;
    if (!o) return 0;
    let ended = 0;
    if (now !== null) while (ended < o.ends.length && o.ends[ended] <= now + 1e-6) ended++;
    o.lines.visible = ended > 0;
    if (ended > 0) (o.lines.geometry as LineSegmentsGeometry).instanceCount = o.counts[ended - 1];
    return ended;
  }

  get isPlaying(): boolean {
    return this.playing.some((p) => !p.reachOnly);
  }

  /** The solids on show released on a step of the release logic (0134), their middles in plan (x, y in turn, in the view's
   * coordinates) and the longest one's length: what Zoom to released goes round. */
  releasedAt(step: number): { ids: string[]; at: number[]; reach: number } {
    const out = { ids: [], at: [], reach: 0 };
    for (const { group, table, reachOnly } of this.playing) {
      if (!group.visible || reachOnly) continue;
      table.addReleased(step, (x, y, z) => new THREE.Vector3(x, y, z).applyMatrix4(group.matrixWorld), out);
    }
    return out;
  }

  /**
   * The middle of the work at `now`, in the view's coordinates: the solids being dug, on every layer playing and on show;
   * null with none being dug.
   */
  workAt(now: number): THREE.Vector3 | null {
    const sum: [number, number, number, number] = [0, 0, 0, 0];
    for (const { group, table } of this.playing) {
      if (!group.visible) continue;
      const part: [number, number, number, number] = [0, 0, 0, 0];
      table.addWorking(now, part, play.minSpan.value as number);
      if (part[3] === 0) continue;
      const middle = new THREE.Vector3(part[0] / part[3], part[1] / part[3], part[2] / part[3]).applyMatrix4(group.matrixWorld);
      sum[0] += middle.x * part[3];
      sum[1] += middle.y * part[3];
      sum[2] += middle.z * part[3];
      sum[3] += part[3];
    }
    return sum[3] > 0 ? new THREE.Vector3(sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]) : null;
  }

  /**
   * Where each unit's pin stands at `now`, in the view's coordinates: over the top of the block it's shown digging, on a
   * layer playing and on show; null for a unit at rest. `units` is how many the run has.
   */
  pinsAt(now: number, units: number): (THREE.Vector3 | null)[] {
    const minSpan = play.minSpan.value as number;
    const out: (THREE.Vector3 | null)[] = Array.from({ length: units }, () => null);
    for (let u = 0; u < units; u++) {
      for (const { group, table } of this.playing) {
        if (!group.visible) continue;
        const k = table.digging(u, now, minSpan);
        if (k < 0) continue;
        out[u] = new THREE.Vector3(...table.topOf(k)).applyMatrix4(group.matrixWorld);
        break;
      }
    }
    return out;
  }

  /** Slides the view a `share` of the way from its target toward `point` (Follow the work): its angle and distance kept. */
  followTowards(point: THREE.Vector3, share: number): void {
    const by = point.clone().sub(this.controls.target).multiplyScalar(Math.min(1, Math.max(0, share)));
    if (by.lengthSq() > 1e-6) this.slideBy(by);
  }

  /** Moves the camera's target, and the camera with it, by `by`: the view slid along, its angle and distance kept. */
  slideBy(by: THREE.Vector3): void {
    this.controls.target.add(by);
    this.perspective.position.add(by);
    if (this.plan) this.placePlanCamera(this.controls.target);
    this.controls.update();
  }

  private frame = (): void => {
    const now = performance.now();
    // Held: nothing moves while the pick comes back, and a frame of thousands of chunks would keep the page from
    // taking the pick's answer for several frames.
    if (now < this.heldUntil) return;
    // Where the GPU falls behind, a frame is skipped rather than queued, so the picture stays near the mouse: six queued
    // is 100 ms behind it on the large mine.
    if (this.inFlight >= MOST_FRAMES_IN_FLIGHT) return;
    for (const hook of this.beforeRender) hook(now);
    this.controls.update();
    for (const hook of this.cameraMoved) hook();
    this.updateClipPlanes();
    this.chooseDetail();
    this.draw();
    const flat = this.camera as THREE.OrthographicCamera;
    const high = this.noPerspective ? (flat.top - flat.bottom) / flat.zoom : 2 * this.camera.position.distanceTo(this.controls.target) * this.halfTan;
    this.marks.show(high / (this.host.clientHeight || 1), this.camera.getWorldDirection(new THREE.Vector3()), new THREE.Vector3(0, 1, 0).applyQuaternion(this.camera.quaternion), this.sectioned);
    const submitted = performance.now();
    this.tickStats(now);
    const waiters = this.frameWaiters;
    this.frameWaiters = [];
    const device = (this.renderer.backend as DeviceBackend).device;
    if (device) this.inFlight++;
    const finished = () => {
      if (device) this.inFlight--;
      const gpuDone = performance.now();
      waiters.forEach((w) => w({ submitted, gpuDone }));
    };
    void (device ? device.queue.onSubmittedWorkDone() : Promise.resolve()).then(finished, finished);
  };

  /**
   * Draws the scene as it stands with the camera in use. Strings, handles and markers draw over everything,
   * in the solid pass; a see-through surface comes after that and would dim them, so with one on show they're
   * drawn again on top, in a pass of their own; hidden, as in a picture, they stay so.
   */
  draw(): void {
    this.pitLook.draw(() => this.drawScene());
  }

  private drawScene(): void {
    if (this.orderSeeThrough() === 0 || !this.content.visible || !this.overlay.visible || this.overlay.children.length === 0) {
      this.renderer.render(this.scene, this.camera);
      return;
    }
    this.overlay.visible = false;
    this.renderer.render(this.scene, this.camera);
    this.overlay.visible = true;
    this.content.visible = false;
    // A background colour clears the frame whatever autoClear says, so it's off for the second pass.
    const [autoClear, background] = [this.renderer.autoClear, this.scene.background];
    this.renderer.autoClear = false;
    this.scene.background = null;
    this.renderer.render(this.scene, this.camera);
    this.renderer.autoClear = autoClear;
    this.scene.background = background;
    this.content.visible = true;
  }

  /** Near and far planes follow the orbit distance; the reversed depth buffer keeps precision. */
  private updateClipPlanes(): void {
    const distance = this.camera.position.distanceTo(this.controls.target);
    if (this.noPerspective) {
      const flat = this.camera as THREE.OrthographicCamera;
      flat.near = 0.1;
      flat.far = distance + this.sceneRadius * 6;
      flat.updateProjectionMatrix();
      return;
    }
    this.perspective.near = Math.max(0.05, distance / 5000);
    this.perspective.far = distance + this.sceneRadius * 6;
    this.perspective.updateProjectionMatrix();
  }

  private tickStats(now: number): void {
    this.statFrames++;
    this.worstFrame = Math.max(this.worstFrame, now - this.lastFrame);
    this.lastFrame = now;
    const elapsed = now - this.statStart;
    if (elapsed >= 500) {
      this.onStats?.({ fps: (this.statFrames * 1000) / elapsed, worstFrameMs: this.worstFrame, triangles: this.triangleCount, drawn: this.drawnTriangles });
      this.statFrames = 0;
      this.statStart = now;
      this.worstFrame = 0;
    }
  }

  private resize(): void {
    const { clientWidth: w, clientHeight: h } = this.host;
    if (w === 0 || h === 0) return;
    this.keepPlayShape();
    this.renderer.setSize(w, h);
    this.perspective.aspect = w / h;
    this.perspective.updateProjectionMatrix();
    this.setPlanHalfHeight((this.orthographic.top - this.orthographic.bottom) / 2);
    const section = this.sectionCamera;
    const half = (section.top - section.bottom) / 2;
    Object.assign(section, { left: (-half * w) / h, right: (half * w) / h });
    section.updateProjectionMatrix();
  }
}
