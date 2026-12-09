// A schedule played in the view on the Schedule side (decision 0123, SS1; from the play spike): each solid's tasks sit in tables beside its layer's mesh,
// a texel a solid, sent to the GPU once; a frame only sets the time. The shader works out every solid's state from the
// time: not started, being dug by a unit (its colour), between tasks, or dug. Nothing is written on a solid, and no
// solid is cut: a block part dug is clipped where it's drawn, the dug share along its advance or down from its top.
import * as THREE from 'three/webgpu';
import { abs, attribute, clamp, dot, float, int, ivec2, max, min, mix, positionLocal, step, textureLoad, uniform, varying, vec2, vec3, vec4 } from 'three/tsl';
import type { SolidFlags } from './solidFlags';

/** Texels a row, as the solid flags have it. */
const WIDTH = 2048;
/** Units the palette holds; more wrap round. */
export const PLAY_UNITS = 16;
/** A colour a unit, far apart and none grey, so a unit at work stands out from the solids at rest. */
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
  /** A unit's index, or -1 for every unit. */
  onlyUnit: uniform(-1),
  /** The run's last hour, for the when-started colours. */
  end: uniform(1),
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

/** One solid's tasks: the first two by start (a third and later fold into the second), each with its unit. */
export interface SolidTasks {
  tasks: { start: number; finish: number; unit: number }[];
}

/** The unit colours, one texel a unit. */
export function unitPalette(colours: readonly number[]): THREE.DataTexture {
  const data = new Uint8Array(PLAY_UNITS * 4);
  for (let k = 0; k < PLAY_UNITS; k++) {
    const c = new THREE.Color(colours[k % Math.max(1, colours.length)] ?? 0x888888);
    data.set([Math.round(c.r * 255), Math.round(c.g * 255), Math.round(c.b * 255), 255], 4 * k);
  }
  const t = new THREE.DataTexture(data, PLAY_UNITS, 1, THREE.RGBAFormat, THREE.UnsignedByteType);
  t.magFilter = t.minFilter = THREE.NearestFilter;
  t.generateMipmaps = false;
  t.needsUpdate = true;
  return t;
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
    return { cx: (x0 + x1) / 2, cy: (y0 + y1) / 2, cz: (z0 + z1) / 2, zlo: z0, zhi: z1, ax: alongX ? 1 : 0, ay: alongX ? 0 : 1, alo: alongX ? x0 : y0, ahi: alongX ? x1 : y1 };
  });
}

/** A layer's played tables, beside its solid flags. */
export class PlayTable {
  readonly times: THREE.DataTexture;
  readonly units: THREE.DataTexture;
  readonly axes: THREE.DataTexture;
  /** Solids of this layer the run reached. */
  readonly reached: number;
  /** Each solid's first start (hours), or -1 for one the run didn't reach. */
  readonly startOf: Float32Array;
  /** Each solid's two tasks' start and finish, four to a solid, as the GPU has them: for Follow the work. */
  private readonly spans: Float32Array;
  /** Each solid's middle in the layer's coordinates, three to a solid. */
  private readonly middles: Float32Array;

  constructor(flags: SolidFlags, extents: Extent[], tasksOf: (id: string) => SolidTasks | undefined) {
    const rows = Math.max(1, Math.ceil(flags.ids.length / WIDTH));
    const t = floatTable(rows), u = floatTable(rows), a = floatTable(rows);
    let reached = 0;
    const startOf = new Float32Array(flags.ids.length).fill(-1);
    const middles = new Float32Array(flags.ids.length * 3);
    flags.ids.forEach((id, k) => {
      const e = extents[k];
      const tasks = tasksOf(id)?.tasks ?? [];
      const [one, two] = [tasks[0], tasks.length > 1 ? { start: tasks[1].start, finish: Math.max(...tasks.slice(1).map((x) => x.finish)), unit: tasks[1].unit } : undefined];
      if (one) {
        reached++;
        startOf[k] = one.start;
      }
      t.data.set([one ? one.start : -1, one ? one.finish : -1, two ? two.start : -1, two ? two.finish : -1], 4 * k);
      u.data.set([one?.unit ?? 0, two?.unit ?? 0, e?.zlo ?? 0, e?.zhi ?? 0], 4 * k);
      a.data.set([e?.ax ?? 1, e?.ay ?? 0, e?.alo ?? 0, e?.ahi ?? 0], 4 * k);
      if (e) middles.set([e.cx, e.cy, e.cz], 3 * k);
    });
    for (const x of [t, u, a]) x.texture.needsUpdate = true;
    this.times = t.texture;
    this.units = u.texture;
    this.axes = a.texture;
    this.reached = reached;
    this.startOf = startOf;
    this.spans = t.data;
    this.middles = middles;
  }

  /**
   * Adds the middles of the solids being dug at `now` to `sum` (x, y, z, then how many), for the view to follow the work:
   * a walk over the layer's solids, a few times a second, not a frame.
   */
  addWorking(now: number, sum: [number, number, number, number]): void {
    const n = this.startOf.length;
    for (let k = 0; k < n; k++) {
      const [s1, f1, s2, f2] = [this.spans[4 * k], this.spans[4 * k + 1], this.spans[4 * k + 2], this.spans[4 * k + 3]];
      const working = (s1 >= 0 && s1 <= now && now < f1) || (s2 >= 0 && s2 <= now && now < f2);
      if (!working) continue;
      sum[0] += this.middles[3 * k];
      sum[1] += this.middles[3 * k + 1];
      sum[2] += this.middles[3 * k + 2];
      sum[3]++;
    }
  }

  /** The first start of any solid in a mesh (Infinity for none): a tile's shared walls are needed from then on. */
  firstStartIn(mesh: THREE.Mesh): number {
    const sol = mesh.geometry?.getAttribute('solid');
    if (!sol) return Infinity;
    const s = sol.array as ArrayLike<number>;
    let first = Infinity;
    for (let v = 0; v < s.length; v++) {
      const t = this.startOf[Math.round(s[v])];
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
    // the pixels as a few numbers: no table read a pixel, and nothing discarded, so the card's early depth test holds.
    const solid = attribute('solid', 'float').add(0.5).floor();
    const at = ivec2(int(solid.mod(WIDTH)), int(solid.div(WIDTH).floor()));
    const time = textureLoad(this.times, at);
    const unit = textureLoad(this.units, at);
    const axis = textureLoad(this.axes, at);
    const { now } = play;
    const [s1, f1, s2, f2] = [time.x, time.y, time.z, time.w];
    const has = step(float(0), s1);
    const has2 = step(float(0), s2);
    const act1 = has.mul(step(s1, now)).mul(float(1).sub(step(f1, now)));
    const act2 = has2.mul(step(s2, now)).mul(float(1).sub(step(f2, now)));
    const working = clamp(act1.add(act2), 0, 1);
    const last = mix(f1, max(f1, f2), has2);
    const done = has.mul(step(last, now));
    const started = has.mul(step(s1, now));
    const between = started.mul(float(1).sub(working)).mul(float(1).sub(done));
    const sNow = mix(s1, s2, act2);
    const fNow = mix(f1, f2, act2);
    const share = clamp(now.sub(sNow).div(max(fNow.sub(sNow), float(1e-6))), 0, 1);
    const unitNow = mix(unit.x, unit.y, act2);
    const ghost = vec3(0.93, 0.93, 0.93);
    const unitColour = textureLoad(palette, ivec2(int(unitNow.mod(PLAY_UNITS)), int(0))).rgb;
    // Faded: the unit's colour going toward the ghost as the share dug grows.
    const fading = step(float(1.5), play.part).mul(float(1).sub(step(float(2.5), play.part)));
    const digging = mix(unitColour, ghost, share.mul(fading).mul(0.85));
    // Coloured by a schedule field (colourBy 1 or 2): started by now, in its start's colour or its first unit's.
    const byField = step(float(0.5), play.colourBy);
    const w = clamp(s1.div(max(play.end, float(1))), 0, 1).mul(4);
    const [r0, r1, r2, r3, r4] = WHEN_RAMP.map((h) => {
      const k = new THREE.Color(h);
      return vec3(k.r, k.g, k.b);
    });
    const when = mix(mix(mix(mix(r0, r1, clamp(w, 0, 1)), r2, clamp(w.sub(1), 0, 1)), r3, clamp(w.sub(2), 0, 1)), r4, clamp(w.sub(3), 0, 1));
    const firstUnit = textureLoad(palette, ivec2(int(unit.x.mod(PLAY_UNITS)), int(0))).rgb;
    const field = mix(when, firstUnit, step(float(1.5), play.colourBy));
    // To the pixels: the state (working, done, between, started) and the two colours it may take.
    const vState = varying(vec4(working, done, between, started));
    const vDigging = varying(digging);
    const vField = varying(field);
    const own = (before.colorNode ?? vec3(0.7, 0.7, 0.7)) as unknown as THREE.Node<'vec3'>;
    const ahead = mix(own, vec3(0.8, 0.8, 0.8), play.greyAhead);
    const lighter = mix(own, vec3(1, 1, 1), float(0.55));
    let c = mix(ahead, lighter, vState.z);
    c = mix(c, vDigging, vState.x);
    c = mix(c, ghost, vState.y);
    c = mix(c, mix(ahead, vField, vState.w), byField);
    material.colorNode = c as unknown as THREE.Node<'vec3'>;
    // One unit's solids only: the rest folded away, as are solids the run never reached.
    const all = step(play.onlyUnit, float(-0.5));
    const isUnit = float(1).sub(step(float(0.5), abs(unit.x.sub(play.onlyUnit)))).mul(has);
    const isUnit2 = float(1).sub(step(float(0.5), abs(unit.y.sub(play.onlyUnit)))).mul(has2);
    const keep = max(all, clamp(isUnit.add(isUnit2), 0, 1));
    // Being dug: the solid squashed to what's left, down from its top or along its long side, so it stays closed. A
    // vertex past the cut is moved onto it; one short of it stays where it is.
    const clipping = working.mul(float(1).sub(step(float(1.5), play.part))).mul(float(1).sub(byField));
    const downing = clipping.mul(float(1).sub(step(float(0.5), play.part)));
    const alonging = clipping.mul(step(float(0.5), play.part));
    const cutZ = unit.w.sub(share.mul(unit.w.sub(unit.z)));
    const z = mix(positionLocal.z, min(positionLocal.z, cutZ), downing);
    const along = dot(vec2(positionLocal.x, positionLocal.y), vec2(axis.x, axis.y));
    const cutA = axis.z.add(share.mul(axis.w.sub(axis.z)));
    const moveA = max(along, cutA).sub(along).mul(alonging);
    const squashed = vec3(positionLocal.x.add(axis.x.mul(moveA)), positionLocal.y.add(axis.y.mul(moveA)), z);
    // Dug and hidden: folded to a point as a hidden solid is, its flags still honoured.
    const hideDug = done.mul(play.hideDone).mul(float(1).sub(byField));
    material.positionNode = squashed.mul(float(1).sub(flags.hidden)).mul(float(1).sub(hideDug)).mul(keep);
    material.maskNode = before.maskNode;
    material.needsUpdate = true;
  }

  dispose(): void {
    this.times.dispose();
    this.units.dispose();
    this.axes.dispose();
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
