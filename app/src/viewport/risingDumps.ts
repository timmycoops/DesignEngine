// The dumps rising as a schedule plays (decision 0139, DH2), beside the pit coming down (`schedulePlay.ts`): a dump block
// isn't there until its first load, then rises from its floor by the part of its room filled, in the colour of the unit
// tipping there, and stands in its own once nobody is. The part filled is shown as a part of its height, and no solid is
// cut or written: it's held down where it's drawn. A solid has one stretch of its rise on the GPU at a time.
import type * as THREE from 'three/webgpu';
import { attribute, clamp, float, int, ivec2, max, min, mix, positionLocal, step, textureLoad, varying, vec3, vec4 } from 'three/tsl';
import { levelAt, type Rise, stretchAt } from './playMotion';
import { play, PLAY_UNITS, PlayTable, type solidExtents, WIDTH } from './schedulePlay';
import type { SolidFlags } from './solidFlags';

/** Below this part of its room a dump block isn't there. */
const NONE = 1e-6;

export class RisingTable extends PlayTable {
  /** Every dump solid's stretches in turn: each solid, where its own start (and end, one on), and the one shown. */
  private readonly solid: Int32Array;
  private readonly from: Int32Array;
  private readonly starts: Float32Array;
  private readonly rises: readonly Rise[];
  private readonly at: Int32Array;

  /** `riseOf` gives a dump solid's stretches, none of them for one nothing went into; undefined for a solid that isn't one. */
  constructor(flags: SolidFlags, extents: ReturnType<typeof solidExtents>, riseOf: (id: string) => readonly Rise[] | undefined) {
    // Its first load is when its tile's shared walls are needed from.
    super(flags, extents, (id) => {
      const r = riseOf(id);
      return r?.length ? { tasks: [{ start: r[0].start, finish: r[r.length - 1].finish, unit: 0, digs: false }] } : undefined;
    }, true);
    const [solid, from, rises]: [number[], number[], Rise[]] = [[], [], []];
    this.reached = 0;
    this.ids.forEach((id, k) => {
      const r = riseOf(id);
      if (r) this.reached++;
      // Not a dump: whole from the start. A dump nothing went into: never there.
      this.put(k, { start: 0, finish: 1, from: r ? 0 : 1, to: r ? 0 : 1, unit: 0 });
      if (!r?.length) return;
      this.put(k, r[0]);
      solid.push(k);
      from.push(rises.length);
      rises.push(...r);
    });
    this.solid = Int32Array.from(solid);
    this.from = Int32Array.from([...from, rises.length]);
    this.starts = Float32Array.from(rises, (r) => r.start);
    this.rises = rises;
    this.at = Int32Array.from(from);
  }

  private put(k: number, r: Rise): void {
    this.spans.set([r.start, r.finish, r.from, r.to], 4 * k);
    this.unitData[4 * k] = r.unit;
    this.times.needsUpdate = true;
    this.units.needsUpdate = true;
  }

  /** Each dump solid on the stretch it's in at `now`, sent again only where one changed. */
  override stepTo(now: number): void {
    for (let i = 0; i < this.solid.length; i++) {
      const at = stretchAt(this.starts, this.from[i], this.from[i + 1], now, this.at[i]);
      if (at === this.at[i]) continue;
      this.at[i] = at;
      this.put(this.solid[i], this.rises[at]);
    }
  }

  /** How many dump solids are there at `now`, and the parts of their room filled added up: for the checks. */
  levels(now: number): { there: number; filled: number } {
    this.stepTo(now);
    let [there, filled] = [0, 0];
    this.at.forEach((at) => {
      const l = levelAt(this.rises[at], now);
      if (l > NONE) there++;
      filled += l;
    });
    return { there, filled };
  }

  /** Nobody digs a dump: Follow the work stays with the diggers. */
  override addWorking(): void {}

  override apply(material: THREE.NodeMaterial, flags: SolidFlags, palette: THREE.DataTexture): void {
    if (!material.userData.beforePlay) material.userData.beforePlay = { colorNode: material.colorNode, positionNode: material.positionNode, maskNode: material.maskNode };
    const before = material.userData.beforePlay as { colorNode: THREE.Node | null; maskNode: THREE.Node | null };
    const solid = attribute('solid', 'float').add(0.5).floor();
    const at = ivec2(int(solid.mod(WIDTH)), int(solid.div(WIDTH).floor()));
    const rise = textureLoad(this.times, at);
    const unit = textureLoad(this.units, at);
    const { now } = play;
    const level = mix(rise.z, rise.w, clamp(now.sub(rise.x).div(max(rise.y.sub(rise.x), float(1e-6))), 0, 1));
    // Tipping: a stretch that rises, under way.
    const tipping = step(rise.x, now).mul(float(1).sub(step(rise.y, now))).mul(step(float(1e-9), rise.w.sub(rise.z)));
    const unitColour = textureLoad(palette, ivec2(int(unit.x.mod(PLAY_UNITS)), int(0))).rgb;
    const shown = varying(vec4(unitColour, tipping));
    const own = (before.colorNode ?? vec3(0.7, 0.7, 0.7)) as unknown as THREE.Node<'vec3'>;
    material.colorNode = mix(own, shown.xyz, shown.w) as unknown as THREE.Node<'vec3'>;
    // Held down to its level, never thinner than a slab, so it doesn't fight the ground under it for the pixels.
    const height = unit.w.sub(unit.z);
    const top = unit.z.add(max(level.mul(height), min(float(0.15), height)));
    const there = step(float(NONE), level).mul(step(play.onlyUnit, float(-0.5)));
    material.positionNode = vec3(positionLocal.xy, min(positionLocal.z, top)).mul(float(1).sub(flags.hidden)).mul(there);
    material.maskNode = before.maskNode;
    material.needsUpdate = true;
  }
}
