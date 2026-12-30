// The trucks' way out in the view (decision 0142): a ribbon a road wide from every block being dug, block to block down or
// up the steps to the surface, and a red mark on a block with none. Drawn over the solids, with a line along it so it's
// seen from far out. Asked for a few times a second as the clock runs, so its buffers stay and are filled again, made
// anew only as they have to grow: a new geometry each time costs the frame it lands on.
import * as THREE from 'three/webgpu';
import { LineSegments2 } from 'three/addons/lines/webgpu/LineSegments2.js';
import { LineSegmentsGeometry } from 'three/addons/lines/LineSegmentsGeometry.js';
import { MANY, ribbonsOf, type WayOut } from './wayOutShape';

const LINE_PX = 3;
/** The stretches of a way with few, and a cross on each of as many blocks with none. */
const MOST_LINES = 3 * MANY;

export class WayOutLayer {
  readonly group = new THREE.Group();
  private readonly ribbons: THREE.Mesh;
  private readonly lines: LineSegments2;

  constructor() {
    this.group.name = 'Way out';
    this.ribbons = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshBasicNodeMaterial({ vertexColors: true, side: THREE.DoubleSide, depthTest: false }));
    this.grow(9 * 2_000);
    const geometry = new LineSegmentsGeometry();
    geometry.setPositions(new Float32Array(6 * MOST_LINES));
    geometry.setColors(new Float32Array(6 * MOST_LINES));
    this.lines = new LineSegments2(geometry, new THREE.Line2NodeMaterial({ vertexColors: true, linewidth: LINE_PX, worldUnits: false, depthTest: false }));
    [this.ribbons, this.lines].forEach((o, k) => {
      o.frustumCulled = false;
      o.renderOrder = 8 + k / 10;
      this.group.add(o);
    });
    this.group.visible = false;
  }

  private grow(floats: number): void {
    const geometry = new THREE.BufferGeometry();
    for (const name of ['position', 'color']) geometry.setAttribute(name, new THREE.BufferAttribute(new Float32Array(floats), 3).setUsage(THREE.DynamicDrawUsage));
    this.ribbons.geometry.dispose();
    this.ribbons.geometry = geometry;
  }

  /** Draws a way out given in the project's coordinates; how many stretches it has. */
  show(way: WayOut | null, origin: readonly number[]): number {
    const shape = way ? ribbonsOf(way, origin) : null;
    this.group.visible = !!shape && shape.positions.length > 0;
    if (!shape || !this.group.visible) return 0;
    const room = this.ribbons.geometry.getAttribute('position').array.length;
    // Twice what's needed, in whole triangles.
    if (shape.positions.length > room) this.grow(2 * shape.positions.length);
    for (const [name, values] of [['position', shape.positions], ['color', shape.colours]] as const) {
      const into = this.ribbons.geometry.getAttribute(name) as THREE.BufferAttribute;
      (into.array as Float32Array).set(values);
      into.clearUpdateRanges();
      into.addUpdateRange(0, values.length);
      into.needsUpdate = true;
    }
    this.ribbons.geometry.setDrawRange(0, shape.positions.length / 3);
    const geometry = this.lines.geometry as LineSegmentsGeometry;
    for (const [name, values] of [['instanceStart', shape.lines], ['instanceColorStart', shape.lineColours]] as const) {
      const { data } = geometry.getAttribute(name) as THREE.InterleavedBufferAttribute;
      (data.array as Float32Array).set(values);
      data.needsUpdate = true;
    }
    geometry.instanceCount = shape.lines.length / 6;
    this.lines.visible = shape.lines.length > 0;
    return way!.legs.length;
  }
}
