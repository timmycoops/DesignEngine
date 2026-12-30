import * as THREE from 'three/webgpu';

interface Drawn {
  material: THREE.Material;
  getBindings(): { bindings: { isUniformBuffer?: boolean; groupNode?: { shared: boolean }; buffer?: Float32Array }[] }[];
}
interface Seen {
  render: number;
  first: Drawn | null;
  checked: boolean;
  stamp: number;
  copy: Float32Array[];
}

const NONE = 0;
const FULL = 2;

/**
 * three refreshes every piece whose material has nodes, every frame: over a thousand on a big mine, about half of what a
 * frame costs the page (decision 0097). Every piece on one material has the same settings, so the first drawn each time is
 * refreshed, and the others only once its settings turn out to have changed.
 */
class RefreshOnce {
  private static readonly materials = new WeakMap<THREE.Material, Seen>();
  private static readonly stamps = new WeakMap<object, number>();

  /** three asks this of each piece each frame: what of it to refresh. */
  needsRefresh(drawn: Drawn, frame: { renderId: number }): number {
    let seen = RefreshOnce.materials.get(drawn.material);
    if (!seen) RefreshOnce.materials.set(drawn.material, (seen = { render: -1, first: null, checked: false, stamp: 0, copy: [] }));
    if (seen.render !== frame.renderId) {
      Object.assign(seen, { render: frame.renderId, first: drawn, checked: false });
      return FULL;
    }
    if (!seen.checked) {
      seen.checked = true;
      const own = seen.first!.getBindings().flatMap((g) => g.bindings.filter((b) => b.isUniformBuffer && !b.groupNode?.shared && b.buffer).map((b) => b.buffer!));
      const same = own.length === seen.copy.length && own.every((b, i) => b.length === seen.copy[i].length && b.every((v, k) => v === seen.copy[i][k]));
      if (!same) {
        seen.copy = own.map((b) => b.slice());
        seen.stamp++;
      }
      RefreshOnce.stamps.set(seen.first!, seen.stamp);
    }
    if (RefreshOnce.stamps.get(drawn) === seen.stamp) return NONE;
    RefreshOnce.stamps.set(drawn, seen.stamp);
    return FULL;
  }
}

/** One piece of `material` refreshed a frame, the rest only when it changed. For meshes placed alike, as a tile's are. */
export function refreshOnce(material: THREE.Material): void {
  (material as unknown as { setupObserver: () => RefreshOnce }).setupObserver = () => new RefreshOnce();
}
