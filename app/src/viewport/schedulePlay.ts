// A schedule played in the view on the Schedule side (decision 0123, SS1; from the play spike): each solid's tasks sit in tables beside its layer's mesh,
// a texel a solid, sent to the GPU once; a frame only sets the time. The shader works out every solid's state from the
// time: not started, being dug by a unit (its colour), between tasks, or dug. Nothing is written on a solid, and no
// solid is cut: a block part dug is clipped where it's drawn, the dug share along its advance or down from its top.
//
// The motion (SS2): a block eases to its share dug and is on screen at least half a second at any speed, so faces advance
// rather than blink out; once dug, its floor glows in its unit's colour and fades.
import * as THREE from 'three/webgpu';
import { abs, attribute, clamp, dot, float, fract, int, ivec2, length, max, min, mix, positionLocal, positionWorld, step, textureLoad, uniform, varying, vec2, vec3 } from 'three/tsl';
import { GLOW_SECONDS, MIN_SECONDS, pairAt, type PlayTask, shownFinish, shownTasks, UnitTasks } from './playMotion';
import { type Box, openFrom, type PieceSpan, pieceSpan } from './playPieces';
import type { SolidFlags } from './solidFlags';

/** Texels a row, as the solid flags have it. */
export const WIDTH = 2048;
/** Units the palette holds; more wrap round. */
export const PLAY_UNITS = 256;
/** Colours far apart and none grey, for groups made along a strip: only so that those side by side differ. */
export const PLAY_COLOURS: readonly number[] = [
  0xe6194b, 0x3cb44b, 0x4363d8, 0xf58231, 0x911eb4, 0x42d4f4, 0xf032e6, 0xbfef45,
  0xfabed4, 0x469990, 0xdcbeff, 0x9a6324, 0xffe119, 0x800000, 0xaaffc3, 0x000075,
];

/** How a played schedule looks; switched while it plays, no new tables. */
export interface PlayLook {
  /** Dug solids: gone, or a pale ghost. */
  done: 'hide' | 'ghost';
  /** Solids not started: their own colour, or grey so the working ones stand out. */
  ahead: 'own' | 'grey';
  /** A solid being dug: clipped down from its top, clipped along its long side, faded, or its unit's colour only. */
  part: 'down' | 'along' | 'fade' | 'colour';
  /** What colours a solid: its state now (the animation), or, for every solid started by now, when it was started or the unit that started it. */
  colourBy?: 'state' | 'when' | 'unit';
  /** One unit's solids only, by its index; none for all. */
  onlyUnit?: number | null;
}

/** The time and the look, shared by every layer that plays: setting them is all a frame does. */
export const play = {
  now: uniform(0),
  hideDone: uniform(1),
  greyAhead: uniform(0),
  /** 0 down, 1 along, 2 fade, 3 colour. */
  part: uniform(0),
  /** 0 state, 1 when started, 2 unit. */
  colourBy: uniform(0),
  /** 1 for a solid being dug to keep its own colour, not its unit's: a picture in a saved look (0140). */
  ownWork: uniform(0),
  /** A unit's index, or -1 for every unit. */
  onlyUnit: uniform(-1),
  /** The run's last hour, for the when-started colours. */
  end: uniform(1),
  /** The fewest hours a task is shown being dug: half a second at the speed it plays (SS2), so none blinks out. */
  minSpan: uniform(0),
  /** Hours a dug block's floor glows in its unit's colour before it fades (SS2); 0 for none. */
  glow: uniform(0),
  /** A rates row or a unit shown on the pit (SS3): 1 while one is, its layers on the reach's own shader. */
  reach: uniform(0),
  /** 1 while a reach lays every solid it hasn't flat on the floor under them all, so what it has is seen though it's buried
   * (0134, DP3). */
  flat: uniform(0),
  /** 1 while the mined-out topography is on show (SS6): dug blocks go in every look, since the ground shows what's dug. */
  ground: uniform(0),
  /** 1 for ramp ground in its own colour while it stands (0142); 0 for a report's pictures. */
  ramps: uniform(1),
  /** The colour a reach is shown in: strong where it's first, pale where it's after another. */
  reachColour: uniform(new THREE.Color(0x2563eb)),
};

/** Sets the floor and the glow for a speed in hours a second: the clock's speed, kept while paused. */
export function setPlaySpeed(hoursPerSecond: number): void {
  play.minSpan.value = MIN_SECONDS * hoursPerSecond;
  play.glow.value = GLOW_SECONDS * hoursPerSecond;
}

/** The three looks (decision 0123, point 3): Mining, Progress (coloured by when dug) and Ghost. */
export type PlayLookName = 'mining' | 'progress' | 'ghost';
export const PLAY_LOOKS: Record<PlayLookName, PlayLook> = {
  mining: { done: 'hide', ahead: 'own', part: 'down', colourBy: 'state' },
  progress: { done: 'ghost', ahead: 'own', part: 'down', colourBy: 'when' },
  ghost: { done: 'ghost', ahead: 'own', part: 'fade', colourBy: 'state' },
};



export function setPlayLook(look: PlayLook): void {
  play.hideDone.value = look.done === 'hide' ? 1 : 0;
  play.greyAhead.value = look.ahead === 'grey' ? 1 : 0;
  play.part.value = { down: 0, along: 1, fade: 2, colour: 3 }[look.part];
  play.colourBy.value = { state: 0, when: 1, unit: 2 }[look.colourBy ?? 'state'];
  play.onlyUnit.value = look.onlyUnit ?? -1;
}

/** The when-started colours, early to late: blue, teal, green, yellow, red. */
export const WHEN_RAMP = ['#2c7bb6', '#2bb3a8', '#7fc97f', '#f4d35e', '#d7191c'];

/** The Progress look's colour for a start (clock hours): along the ramp from the schedule's start to its end. */
export function whenColour(start: THREE.Node<'float'>): THREE.Node<'vec3'> {
  const w = clamp(start.div(max(play.end, float(1))), 0, 1).mul(4);
  const [r0, r1, r2, r3, r4] = WHEN_RAMP.map((h) => {
    const k = new THREE.Color(h);
    return vec3(k.r, k.g, k.b);
  });
  return mix(mix(mix(mix(r0, r1, clamp(w, 0, 1)), r2, clamp(w.sub(1), 0, 1)), r3, clamp(w.sub(2), 0, 1)), r4, clamp(w.sub(3), 0, 1)) as unknown as THREE.Node<'vec3'>;
}

/** The hour a dump has to have begun by to be there for a snap, a click or a box: drawn so in every look. */
export const begunBy = (): number | null => (play.reach.value === 0 ? (play.now.value as number) : null);

/** The hour a snap, a click or a box takes the play to be at: none while dug blocks are still drawn, or nothing's dug. */
export const goneBy = (): number | null => (play.reach.value === 0 && (play.ground.value === 1 || (play.hideDone.value === 1 && play.colourBy.value === 0)) ? (play.now.value as number) : null);

/** A solid left standing as a ramp: the step or hour it's one from, and whether it's coal. */
export interface RampGround {
  from: number;
  coal: boolean;
}

/** One solid's tasks by start, each with its unit. Two are on the GPU at a time: a third and later fold into the second,
 * or, played in steps (`PlayTable.stepTo`), take their turn. */
export interface SolidTasks {
  tasks: PlayTask[];
}

/** Ground a rolling ramp leaves standing, and the coal in it (0142). */
export const RAMP_COLOUR = 0xe79a3c;
export const RAMP_COAL_COLOUR = 0x7a4a12;

/** Added to a task's unit in the table where it doesn't dig: units are whole numbers, so the shader reads both. */
const NO_DIG = 0.25;
/** The colour a dug floor's glow fades to with the mined-out topography under it. */
const GROUND_COLOUR = vec3(0.8, 0.76, 0.68);

/** The unit colours, one texel a unit. */
export function unitPalette(colours: readonly number[]): THREE.DataTexture {
  const data = new Uint8Array(PLAY_UNITS * 4);
  const t = new THREE.DataTexture(data, PLAY_UNITS, 1, THREE.RGBAFormat, THREE.UnsignedByteType);
  t.magFilter = t.minFilter = THREE.NearestFilter;
  t.generateMipmaps = false;
  paintPalette(t, colours);
  return t;
}

/** Other colours on a palette that's in use: what plays takes them on the next frame. */
export function paintPalette(palette: THREE.DataTexture, colours: readonly number[]): void {
  const data = palette.image.data as Uint8Array;
  for (let k = 0; k < PLAY_UNITS; k++) {
    const c = new THREE.Color(colours[k % Math.max(1, colours.length)] ?? 0x888888);
    data.set([Math.round(c.r * 255), Math.round(c.g * 255), Math.round(c.b * 255), 255], 4 * k);
  }
  palette.needsUpdate = true;
}

function floatTable(rows: number): { data: Float32Array; texture: THREE.DataTexture } {
  const data = new Float32Array(WIDTH * rows * 4);
  const texture = new THREE.DataTexture(data, WIDTH, rows, THREE.RGBAFormat, THREE.FloatType);
  texture.magFilter = texture.minFilter = THREE.NearestFilter;
  texture.generateMipmaps = false;
  return { data, texture };
}

/** A solid's extent in local coordinates: down (its z) and along its longer side in plan; and its middle, to follow. */
interface Extent {
  cx: number;
  cy: number;
  cz: number;
  zlo: number;
  zhi: number;
  ax: number;
  ay: number;
  alo: number;
  ahi: number;
  box: Box;
}

/** Each solid's extent from a layer's full-detail chunks, walked once. */
export function solidExtents(group: THREE.Group, count: number): Extent[] {
  const box = Array.from({ length: count }, () => [Infinity, -Infinity, Infinity, -Infinity, Infinity, -Infinity]);
  for (const child of group.children) {
    const mesh = child as THREE.Mesh;
    if (child.userData.level || !mesh.geometry) continue;
    const pos = mesh.geometry.getAttribute('position');
    const sol = mesh.geometry.getAttribute('solid');
    if (!pos || !sol) continue;
    const p = pos.array as Float32Array;
    const s = sol.array as ArrayLike<number>;
    for (let v = 0; v < s.length; v++) {
      const b = box[Math.round(s[v])];
      if (!b) continue;
      const x = p[3 * v], y = p[3 * v + 1], z = p[3 * v + 2];
      if (x < b[0]) b[0] = x;
      if (x > b[1]) b[1] = x;
      if (y < b[2]) b[2] = y;
      if (y > b[3]) b[3] = y;
      if (z < b[4]) b[4] = z;
      if (z > b[5]) b[5] = z;
    }
  }
  return box.map(([x0, x1, y0, y1, z0, z1]) => {
    const alongX = x1 - x0 >= y1 - y0;
    return { cx: (x0 + x1) / 2, cy: (y0 + y1) / 2, cz: (z0 + z1) / 2, zlo: z0, zhi: z1, ax: alongX ? 1 : 0, ay: alongX ? 0 : 1, alo: alongX ? x0 : y0, ahi: alongX ? x1 : y1, box: [x0, x1, y0, y1, z0, z1] };
  });
}

/** A layer's played tables, beside its solid flags. */
export class PlayTable {
  readonly times: THREE.DataTexture;
  readonly units: THREE.DataTexture;
  readonly axes: THREE.DataTexture;
  /** Each solid's reach (SS3) in its first number: 2 strong, 1 pale, 0 none; 3 its own colour in the other three (0131,
   * S6c), -1 dotted (a block with nothing to dig). */
  readonly reach: THREE.DataTexture;
  private readonly reachData: Float32Array;
  /** Each solid's ramp ground (0142): the step or hour it's ramp from (-1 for none), and 1 for coal. None with no ramp here, so the shader
   * carries nothing for it. */
  ramp: THREE.DataTexture | null = null;
  /** Where a flat reach lays the rest: just under the layer's lowest point. */
  readonly floor = uniform(0);
  protected readonly ids: readonly string[];
  /** Solids of this layer the run reached. */
  reached = 0;
  /** Each solid's first start (hours), or -1 for one the run didn't reach. */
  readonly startOf: Float32Array;
  /** The start and finish of each solid's last digging, Infinity for one never dug: when a piece of them is gone. */
  private readonly lastStart: Float32Array;
  private readonly lastFinish: Float32Array;
  private readonly boxes: readonly Box[];
  /** `openFrom` for the tasks as they are, worked out on the first ask. */
  private opens: Float32Array | null = null;
  /** The solids with more than two tasks, played in steps: each one, where its tasks start in `starts` (and end, one on),
   * and the first of the two shown. None where they fold. */
  private many: { solid: Int32Array; from: Int32Array; starts: Float32Array; finishes: Float32Array; units: Float32Array; at: Int32Array } | null = null;
  /** Each solid's two tasks' start and finish, four to a solid, as the GPU has them: for Follow the work. */
  protected readonly spans: Float32Array;
  /** Their two units, and its floor and top. */
  protected readonly unitData: Float32Array;
  /** Each solid's middle in the layer's coordinates, three to a solid. */
  private readonly middles: Float32Array;
  /** Each solid's top. */
  private readonly tops: Float32Array;
  /** Each unit's tasks on this layer's solids, by start: for the pin over the block it digs. */
  private unitTasks: UnitTasks = new UnitTasks([]);

  constructor(flags: SolidFlags, extents: Extent[], tasksOf: (id: string) => SolidTasks | undefined, stepped = false) {
    const rows = Math.max(1, Math.ceil(flags.ids.length / WIDTH));
    const t = floatTable(rows), u = floatTable(rows), a = floatTable(rows), r = floatTable(rows);
    const middles = new Float32Array(flags.ids.length * 3);
    const tops = new Float32Array(flags.ids.length);
    flags.ids.forEach((_, k) => {
      const e = extents[k];
      u.data.set([0, 0, e?.zlo ?? 0, e?.zhi ?? 0], 4 * k);
      a.data.set([e?.ax ?? 1, e?.ay ?? 0, e?.alo ?? 0, e?.ahi ?? 0], 4 * k);
      if (e) middles.set([e.cx, e.cy, e.cz], 3 * k);
      if (e) tops[k] = e.zhi;
    });
    a.texture.needsUpdate = true;
    this.times = t.texture;
    this.units = u.texture;
    this.axes = a.texture;
    this.reach = r.texture;
    this.reachData = r.data;
    this.ids = flags.ids;
    this.startOf = new Float32Array(flags.ids.length);
    this.lastStart = new Float32Array(flags.ids.length);
    this.lastFinish = new Float32Array(flags.ids.length);
    this.boxes = extents.map((e) => e.box);
    this.spans = t.data;
    this.unitData = u.data;
    this.middles = middles;
    this.tops = tops;
    this.setTasks(tasksOf, stepped);
  }

  /** Every solid's tasks written again, on the tables and the shader already there: what a change to the tasks alone needs. */
  setTasks(tasksOf: (id: string) => SolidTasks | undefined, stepped = false): void {
    this.reached = 0;
    this.startOf.fill(-1);
    this.opens = null;
    const all: { unit: number; start: number; finish: number; solid: number }[] = [];
    const many: { solid: number[]; from: number[]; tasks: SolidTasks['tasks'] } = { solid: [], from: [], tasks: [] };
    this.ids.forEach((id, k) => {
      const tasks = tasksOf(id)?.tasks ?? [];
      const digs = tasks.filter((x) => x.digs !== false);
      this.lastStart[k] = digs.length ? Math.max(...digs.map((x) => x.start)) : Infinity;
      this.lastFinish[k] = digs.length ? Math.max(...digs.map((x) => x.finish)) : Infinity;
      // Steps have no units to pin over a block, so none are listed.
      if (!stepped) for (const task of tasks) all.push({ ...task, solid: k });
      if (stepped && tasks.length > 2) {
        many.solid.push(k);
        many.from.push(many.tasks.length);
        many.tasks.push(...tasks);
      }
      // In steps every task takes its turn; else the two shownTasks has.
      const [one, two] = stepped ? tasks : shownTasks(tasks);
      if (one) {
        this.reached++;
        this.startOf[k] = one.start;
      }
      this.show(k, one, two);
    });
    this.many = many.solid.length
      ? { solid: Int32Array.from(many.solid), from: Int32Array.from([...many.from, many.tasks.length]), starts: Float32Array.from(many.tasks, (x) => x.start), finishes: Float32Array.from(many.tasks, (x) => x.finish), units: Float32Array.from(many.tasks, (x) => x.unit), at: Int32Array.from(many.from) }
      : null;
    this.times.needsUpdate = true;
    this.units.needsUpdate = true;
    this.unitTasks = new UnitTasks(all);
  }

  private show(k: number, one?: SolidTasks['tasks'][number], two?: SolidTasks['tasks'][number]): void {
    this.spans[4 * k] = one ? one.start : -1;
    this.spans[4 * k + 1] = one ? one.finish : -1;
    this.spans[4 * k + 2] = two ? two.start : -1;
    this.spans[4 * k + 3] = two ? two.finish : -1;
    const unitOf = (t?: PlayTask) => (t ? t.unit + (t.digs === false ? NO_DIG : 0) : 0);
    this.unitData[4 * k] = unitOf(one);
    this.unitData[4 * k + 1] = unitOf(two);
  }

  /** Played in steps: each solid of more than two tasks shows the two about `now`, sent again only where one changed. */
  stepTo(now: number): void {
    const m = this.many;
    if (!m) return;
    let changed = false;
    for (let i = 0; i < m.solid.length; i++) {
      const at = pairAt(m.starts, m.from[i], m.from[i + 1], now, m.at[i]);
      if (at === m.at[i]) continue;
      m.at[i] = at;
      const task = (k: number) => ({ start: m.starts[k], finish: m.finishes[k], unit: m.units[k] });
      this.show(m.solid[i], task(at), task(at + 1));
      changed = true;
    }
    if (!changed) return;
    this.times.needsUpdate = true;
    this.units.needsUpdate = true;
  }

  /**
   * Each solid's reach from `levelOf` by id (none for every solid at 0), or its own colour from `paint` (0131, S6c), or
   * dotted where `dotted` has it; how many this layer shows strong, pale or painted.
   */
  setReach(levelOf: ReadonlyMap<string, number> | null, paint?: ReadonlyMap<string, number> | null, dotted?: ReadonlySet<string> | null): number {
    this.reachData.fill(0);
    let shown = 0;
    const colour = new THREE.Color();
    this.ids.forEach((id, k) => {
      const hex = paint?.get(id);
      if (hex !== undefined) {
        colour.setHex(hex);
        this.reachData.set([3, colour.r, colour.g, colour.b], 4 * k);
        shown++;
        return;
      }
      const l = levelOf?.get(id);
      if (l) {
        this.reachData[4 * k] = l;
        shown++;
      } else if (dotted?.has(id)) this.reachData[4 * k] = -1;
    });
    this.reach.needsUpdate = true;
    return shown;
  }

  /** Each solid's ramp ground by id, or none; whether the shader has to be put on again for it. */
  setRamps(rampOf: ReadonlyMap<string, RampGround> | null): boolean {
    const some = !!rampOf && this.ids.some((id) => rampOf.has(id));
    const had = this.ramp !== null;
    if (!some) {
      this.ramp?.dispose();
      this.ramp = null;
      return had;
    }
    if (!this.ramp) this.ramp = floatTable(Math.max(1, Math.ceil(this.ids.length / WIDTH))).texture;
    const data = this.ramp.image.data as Float32Array;
    this.ids.forEach((id, k) => {
      const r = rampOf!.get(id);
      data[4 * k] = r ? r.from : -1;
      data[4 * k + 1] = r?.coal ? 1 : 0;
    });
    this.ramp.needsUpdate = true;
    return !had;
  }

  /** The solid `unit` is shown digging at `now` on this layer (playMotion's `digging`); -1 for none. */
  digging(unit: number, now: number, minSpan: number): number {
    return this.unitTasks.digging(unit, now, minSpan);
  }

  /** A solid's top middle, in the layer's coordinates: where a unit's pin stands. */
  topOf(k: number): [number, number, number] {
    return [this.middles[3 * k], this.middles[3 * k + 1], this.tops[k]];
  }

  /**
   * Adds the middles of the solids being dug at `now` to `sum` (x, y, z, then how many), for the view to follow the work:
   * a walk over the layer's solids, a few times a second, not a frame.
   */
  addWorking(now: number, sum: [number, number, number, number], minSpan = 0): void {
    const n = this.startOf.length;
    for (let k = 0; k < n; k++) {
      const [s1, s2] = [this.spans[4 * k], this.spans[4 * k + 2]];
      const [f1, f2] = [shownFinish(s1, this.spans[4 * k + 1], minSpan), shownFinish(s2, this.spans[4 * k + 3], minSpan)];
      const working = (s1 >= 0 && s1 <= now && now < f1) || (s2 >= 0 && s2 <= now && now < f2);
      if (!working) continue;
      sum[0] += this.middles[3 * k];
      sum[1] += this.middles[3 * k + 1];
      sum[2] += this.middles[3 * k + 2];
      sum[3]++;
    }
  }

  /** Adds the solids with a task on at `now` to `out`: their ids and their middles in plan, `out.reach` the longest of
   * their long sides. */
  addReleased(now: number, middle: (x: number, y: number, z: number) => THREE.Vector3, out: { ids: string[]; at: number[]; reach: number }): void {
    const axes = this.axes.image.data as Float32Array;
    this.ids.forEach((id, k) => {
      const on = [0, 2].some((i) => this.spans[4 * k + i] >= 0 && this.spans[4 * k + i] <= now && now < this.spans[4 * k + i + 1]);
      if (!on) return;
      const m = middle(this.middles[3 * k], this.middles[3 * k + 1], this.middles[3 * k + 2]);
      out.ids.push(id);
      out.at.push(m.x, m.y);
      out.reach = Math.max(out.reach, axes[4 * k + 3] - axes[4 * k + 2]);
    });
  }

  /** When a mesh's solids can show: a face against another from the first start of either, and until the last is dug. */
  spanOf(mesh: THREE.Mesh): PieceSpan {
    this.opens ??= openFrom(this.boxes, this.startOf);
    return pieceSpan(this.solidsIn(mesh), this.opens, this.lastStart, this.lastFinish);
  }

  /** The first start of any solid in a mesh (Infinity for none): a tile's shared walls are needed from then on. */
  firstStartIn(mesh: THREE.Mesh): number {
    let first = Infinity;
    for (const k of this.solidsIn(mesh)) {
      const t = this.startOf[k];
      if (t !== undefined && t >= 0 && t < first) first = t;
    }
    return first;
  }

  /**
   * Puts the played look on a layer's material, keeping what it had to put back. The colour it had stays for solids
   * not started (or grey), its unit's for one being dug, a lighter one between its tasks, a ghost or nothing once dug.
   */
  apply(material: THREE.NodeMaterial, flags: SolidFlags, palette: THREE.DataTexture): void {
    if (!material.userData.beforePlay) material.userData.beforePlay = { colorNode: material.colorNode, positionNode: material.positionNode, maskNode: material.maskNode };
    const before = material.userData.beforePlay as { colorNode: THREE.Node | null; maskNode: THREE.Node | null };
    // Everything a solid's state needs is worked out at its vertices (all of one solid's vertices agree) and handed to
    // the pixels as the one colour it comes to: no table read a pixel, and nothing discarded, so the card's early depth
    // test holds. Handing over five colours and states to pick from was a third of the card's time on a mine of 282,000
    // blocks, whose triangles are mostly smaller than a pixel (decision 0097).
    const solid = attribute('solid', 'float').add(0.5).floor();
    const at = ivec2(int(solid.mod(WIDTH)), int(solid.div(WIDTH).floor()));
    const time = textureLoad(this.times, at);
    const unit = textureLoad(this.units, at);
    const axis = textureLoad(this.axes, at);
    const { now, minSpan } = play;
    // Each task shown at least `minSpan` hours (half a second at the speed it plays).
    const [s1, s2] = [time.x, time.z];
    const f1 = max(time.y, s1.add(minSpan));
    const f2 = max(time.w, s2.add(minSpan));
    const has = step(float(0), s1);
    const has2 = step(float(0), s2);
    const act1 = has.mul(step(s1, now)).mul(float(1).sub(step(f1, now)));
    const act2 = has2.mul(step(s2, now)).mul(float(1).sub(step(f2, now)));
    const digs = (u: THREE.Node<'float'>) => float(1).sub(step(float(NO_DIG / 2), fract(u)));
    const working = clamp(act1.add(act2), 0, 1);
    const digging = mix(act1.mul(digs(unit.x)), digs(unit.y), act2);
    // Only digging cuts a block or takes it away: done is when the last of its digging is.
    const dig1 = has.mul(digs(unit.x));
    const dig2 = has2.mul(digs(unit.y));
    const dug = max(dig1, dig2);
    const last = max(mix(float(-1), f1, dig1), mix(float(-1), f2, dig2));
    const done = dug.mul(step(last, now));
    const firstDig = mix(s2, s1, dig1);
    const started = has.mul(step(s1, now));
    const between = started.mul(float(1).sub(working)).mul(float(1).sub(done));
    const sNow = mix(s1, s2, act2);
    const fNow = mix(f1, f2, act2);
    const raw = clamp(now.sub(sNow).div(max(fNow.sub(sNow), float(1e-6))), 0, 1);
    // Eased in and out, so a face starts and stops rather than jumps.
    const share = raw.mul(raw).mul(float(3).sub(raw.mul(2)));
    // Dug: its floor glows in the unit that finished it for `glow` hours, fading.
    const glowFor = play.glow;
    const glowing = done.mul(step(float(1e-6), glowFor)).mul(float(1).sub(step(last.add(glowFor), now)));
    const glowShare = clamp(float(1).sub(now.sub(last).div(max(glowFor, float(1e-6)))), 0, 1).mul(glowing);
    const lastUnit = mix(unit.x, unit.y, dig2);
    const unitNow = mix(mix(unit.x, unit.y, act2), lastUnit, glowing);
    const ghost = vec3(0.93, 0.93, 0.93);
    const unitColour = textureLoad(palette, ivec2(int(unitNow.mod(PLAY_UNITS)), int(0))).rgb;
    // Faded: the unit's colour going toward the ghost as the share dug grows.
    const fading = step(float(1.5), play.part).mul(float(1).sub(step(float(2.5), play.part)));
    const workColour = mix(unitColour, ghost, share.mul(fading).mul(digging).mul(0.85));
    // The glow: from the unit's colour (as faded, in the fade look) to what a dug block shows.
    const glowColour = mix(mix(ghost, GROUND_COLOUR, play.ground), mix(unitColour, workColour, fading), glowShare);
    // Coloured by a schedule field (colourBy 1 or 2): its digging started by now, in that start's colour or that unit's.
    const byField = step(float(0.5), play.colourBy);
    const when = whenColour(firstDig);
    const firstUnit = textureLoad(palette, ivec2(int(mix(unit.y, unit.x, dig1).mod(PLAY_UNITS)), int(0))).rgb;
    const field = mix(when, firstUnit, step(float(1.5), play.colourBy));
    const own = (before.colorNode ?? vec3(0.7, 0.7, 0.7)) as unknown as THREE.Node<'vec3'>;
    let ahead: THREE.Node<'vec3'> = mix(own, vec3(0.8, 0.8, 0.8), play.greyAhead);
    let lighter: THREE.Node<'vec3'> = mix(own, vec3(1, 1, 1), float(0.55));
    if (this.ramp) {
      // Left standing as a ramp from when its strip is started until it's dug itself.
      const ramp = textureLoad(this.ramp, at);
      const [ground, coal] = [RAMP_COLOUR, RAMP_COAL_COLOUR].map((h) => {
        const k = new THREE.Color(h);
        return vec3(k.r, k.g, k.b);
      });
      const colour = mix(ground, coal, ramp.y);
      const stands = step(float(0), ramp.x).mul(step(ramp.x, now)).mul(play.ramps);
      ahead = mix(ahead, colour, stands);
      lighter = mix(lighter, colour, stands);
    }
    let c = mix(ahead, lighter, between);
    c = mix(c, mix(workColour, own, play.ownWork), working);
    c = mix(c, ghost, done);
    c = mix(c, glowColour, glowing);
    c = mix(c, mix(ahead, field, dug.mul(step(firstDig, now))), byField);
    material.colorNode = varying(c) as unknown as THREE.Node<'vec3'>;
    // One unit's solids only: the rest folded away, as are solids the run never reached.
    const all = step(play.onlyUnit, float(-0.5));
    const isUnit = float(1).sub(step(float(0.5), abs(unit.x.sub(play.onlyUnit)))).mul(has);
    const isUnit2 = float(1).sub(step(float(0.5), abs(unit.y.sub(play.onlyUnit)))).mul(has2);
    const keep = max(all, clamp(isUnit.add(isUnit2), 0, 1));
    // Being dug: the solid squashed to what's left, down from its top or along its long side, so it stays closed. A
    // vertex past the cut is moved onto it; one short of it stays where it is.
    // Glowing, it stays cut to its floor: a slab a few per cent of its height (at least 15 cm), just above the ground
    // under it, so it doesn't fight the solid below for the pixels.
    const cutting = clamp(digging.add(glowing), 0, 1);
    const clipping = cutting.mul(float(1).sub(step(float(1.5), play.part))).mul(float(1).sub(byField));
    const downing = clipping.mul(float(1).sub(step(float(0.5), play.part)));
    const alonging = clipping.mul(step(float(0.5), play.part));
    const cutShare = mix(share, float(1), glowing);
    const height = unit.w.sub(unit.z);
    const slab = min(max(height.mul(0.03), float(0.15)), height.mul(0.5));
    const cutZ = unit.w.sub(cutShare.mul(height.sub(slab)));
    const z = mix(positionLocal.z, min(positionLocal.z, cutZ), downing);
    const along = dot(vec2(positionLocal.x, positionLocal.y), vec2(axis.x, axis.y));
    const length = axis.w.sub(axis.z);
    const slabA = min(max(length.mul(0.03), float(0.15)), length.mul(0.5));
    const cutA = axis.z.add(cutShare.mul(length.sub(slabA)));
    const moveA = max(along, cutA).sub(along).mul(alonging);
    const squashed = vec3(positionLocal.x.add(axis.x.mul(moveA)), positionLocal.y.add(axis.y.mul(moveA)), z);
    // Dug and hidden: folded to a point as a hidden solid is, its flags still honoured.
    const hideDug = done.mul(float(1).sub(glowing)).mul(max(play.hideDone.mul(float(1).sub(byField)), play.ground));
    material.positionNode = squashed.mul(float(1).sub(flags.hidden)).mul(float(1).sub(hideDug)).mul(keep);
    material.maskNode = before.maskNode;
    material.needsUpdate = true;
  }

  /**
   * Puts the reach's own look on a layer's material (SS3), in place of the play's while a row or a unit is shown, so the
   * play's shader carries nothing for it: every solid whole, strong where the reach is first, pale where it's after
   * another unit, grey elsewhere. `apply` puts the play back.
   */
  applyReach(material: THREE.NodeMaterial, flags: SolidFlags): void {
    if (!material.userData.beforePlay) material.userData.beforePlay = { colorNode: material.colorNode, positionNode: material.positionNode, maskNode: material.maskNode };
    const before = material.userData.beforePlay as { maskNode: THREE.Node | null };
    const solid = attribute('solid', 'float').add(0.5).floor();
    const at = ivec2(int(solid.mod(WIDTH)), int(solid.div(WIDTH).floor()));
    const texel = textureLoad(this.reach, at);
    const level = texel.x;
    const strong = step(float(1.5), level).mul(step(level, float(2.5)));
    const pale = step(float(0.5), level).mul(step(level, float(1.5)));
    const painted = step(float(2.5), level);
    const dotted = step(level, float(-0.5));
    const colour = mix(mix(mix(vec3(0.86, 0.86, 0.86), mix(play.reachColour, vec3(1, 1, 1), float(0.6)), pale), play.reachColour, strong), texel.yzw, painted);
    // A block with nothing to dig (0131, decision 9): grey, dotted darker every 4 m in plan, worked out where it's drawn.
    const cell = fract(positionWorld.xy.div(4)).sub(0.5);
    const dot = float(1).sub(step(float(0.18), length(cell))).mul(dotted);
    material.colorNode = mix(varying(colour) as unknown as THREE.Node<'vec3'>, vec3(0.55, 0.55, 0.55), dot) as unknown as THREE.Node<'vec3'>;
    const laid = play.flat.mul(float(1).sub(step(float(0.5), abs(level))));
    material.positionNode = vec3(positionLocal.xy, mix(positionLocal.z, this.floor, laid)).mul(float(1).sub(flags.hidden));
    material.maskNode = before.maskNode;
    material.needsUpdate = true;
  }

  /** Whether the reach has any solid of a mesh: laid flat round them, the walls it shares with others show. */
  reachesIn(mesh: THREE.Mesh): boolean {
    return this.solidsIn(mesh).some((k) => this.reachData[4 * k] !== 0);
  }

  /** The solids of a mesh, once each, found on the first ask. */
  private solidsIn(mesh: THREE.Mesh): Int32Array {
    const sol = mesh.geometry?.getAttribute('solid');
    return (mesh.userData.solidsIn ??= Int32Array.from(new Set(Array.from((sol?.array ?? []) as ArrayLike<number>, Math.round)))) as Int32Array;
  }

  dispose(): void {
    this.times.dispose();
    this.units.dispose();
    this.axes.dispose();
    this.reach.dispose();
    this.ramp?.dispose();
  }
}

/** Puts a layer's material back as it was before it played. */
export function stopPlaying(material: THREE.NodeMaterial): void {
  const before = material.userData.beforePlay as { colorNode: THREE.Node | null; positionNode: THREE.Node | null; maskNode: THREE.Node | null } | undefined;
  if (!before) return;
  material.colorNode = before.colorNode as THREE.Node<'vec3'> | null;
  material.positionNode = before.positionNode;
  material.maskNode = before.maskNode;
  delete material.userData.beforePlay;
  material.needsUpdate = true;
}
