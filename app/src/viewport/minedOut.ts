// The mined-out topography drawn as a schedule plays (decision 0123, SS6): one draped grid, sent to the GPU once with
// every drop each node takes and when. A frame only sets the time; the shader lowers each vertex to its last drop by then,
// so it plays at the solids' own rate and nothing is worked out as the date moves.
import * as THREE from 'three/webgpu';
import { float, Fn, If, int, ivec2, Loop, mix, positionGeometry, step, textureLoad, uniform, varying, vec3, vertexIndex } from 'three/tsl';
import { type GroundData, groundTriangles } from './groundMath';
import { bandsFor, colourByRl, type RlUniforms, setBands } from './rlColour';
import { play, whenColour } from './schedulePlay';

/** Texels a row of the tables. */
const WIDTH = 4096;

function pairTable(count: number, pair: (k: number) => [number, number]): THREE.DataTexture {
  const rows = Math.max(1, Math.ceil(count / WIDTH));
  const data = new Float32Array(WIDTH * rows * 2);
  for (let k = 0; k < count; k++) [data[2 * k], data[2 * k + 1]] = pair(k);
  const t = new THREE.DataTexture(data, WIDTH, rows, THREE.RGFormat, THREE.FloatType);
  t.magFilter = t.minFilter = THREE.NearestFilter;
  t.generateMipmaps = false;
  t.needsUpdate = true;
  return t;
}

/** The ground in a picture, pale so every unit's colour reads on it, and where it's dug, a sand that shows the pit's edge. */
const PLAIN_GROUND = 0xffffff;
const PLAIN_DUG = 0xe2c48f;
/** The dug ground as it comes out lit, for a picture's key. */
export const MINED_OUT_KEY = '#b19d76';

/** Every how many nodes the ground can be drawn at, the finest first (decision 0097): the coarser ones for far off, where a
 * cell is less than a couple of pixels. */
const STRIDES = [1, 2, 4, 8];

/** The grid at its starting heights, two triangles a cell where their corners have one, boxed down to its lowest drop: a
 * geometry a stride, all on the one set of nodes, so each node keeps its number and its drops. */
function groundGeometries(data: GroundData): THREE.BufferGeometry[] {
  const { cols, rows, cell, origin, base, dropZ } = data;
  const positions = new Float32Array(cols * rows * 3);
  let [lo, hi] = [Infinity, -Infinity];
  for (let n = 0; n < cols * rows; n++) {
    const z = base[n];
    const known = Number.isFinite(z);
    positions[3 * n] = origin[0] + (n % cols) * cell[0];
    positions[3 * n + 1] = origin[1] + Math.floor(n / cols) * cell[1];
    positions[3 * n + 2] = known ? z : 0;
    if (known) [lo, hi] = [Math.min(lo, z), Math.max(hi, z)];
  }
  for (const z of dropZ) if (z < lo) lo = z;
  const nodes = new THREE.BufferAttribute(positions, 3);
  const box = new THREE.Box3(new THREE.Vector3(origin[0], origin[1], lo), new THREE.Vector3(origin[0] + (cols - 1) * cell[0], origin[1] + (rows - 1) * cell[1], hi));
  return STRIDES.map((stride) => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', nodes);
    geometry.setIndex(new THREE.BufferAttribute(groundTriangles(data, stride), 1));
    geometry.boundingBox = box;
    geometry.boundingSphere = box.getBoundingSphere(new THREE.Sphere());
    return geometry;
  });
}

/** The ground drawn, in the view's content. */
export class MinedOutGround {
  readonly group = new THREE.Group();
  /** At full detail. */
  readonly triangles: number;
  /** A mesh a stride, one drawn at a time. */
  private readonly meshes: THREE.Mesh[];
  private readonly firsts: THREE.DataTexture;
  private readonly drops: THREE.DataTexture;
  private readonly plain = uniform(0);

  /** `key` names what it was worked out from; `surface` is the starting surface it stands in for. */
  constructor(readonly key: string, readonly surface: string, readonly data: GroundData, originZ: number, offset: { factor: number; units: number }) {
    const geometries = groundGeometries(data);
    this.triangles = (geometries[0].index?.count ?? 0) / 3;
    this.firsts = pairTable(data.base.length, (n) => [data.first[n], data.first[n + 1] - data.first[n]]);
    this.drops = pairTable(data.dropStart.length, (k) => [data.dropStart[k], data.dropZ[k]]);
    const material = new THREE.MeshStandardNodeMaterial({ color: 0xffffff, roughness: 0.92, metalness: 0, side: THREE.DoubleSide, flatShading: true, polygonOffset: true, polygonOffsetFactor: offset.factor, polygonOffsetUnits: offset.units });
    material.forceSinglePass = true;
    const { height, dug, gone } = this.lower(material);
    const rl: RlUniforms = colourByRl(material, 0xffffff, height);
    // In the Progress look, ground dug by now in the colour of when, as its blocks were.
    const byWhen = step(float(0.5), play.colourBy).mul(float(1).sub(step(float(1.5), play.colourBy)));
    material.colorNode = mix(material.colorNode as unknown as THREE.Node<'vec3'>, whenColour(dug), byWhen.mul(step(float(0), dug)));
    const plain = mix(uniform(new THREE.Color(PLAIN_GROUND)), uniform(new THREE.Color(PLAIN_DUG)), step(float(0.02), gone));
    material.colorNode = mix(material.colorNode as unknown as THREE.Node<'vec3'>, plain as unknown as THREE.Node<'vec3'>, this.plain);
    this.meshes = geometries.map((geometry, k) => {
      const mesh = new THREE.Mesh(geometry, material);
      mesh.frustumCulled = false;
      mesh.visible = k === 0;
      return mesh;
    });
    const box = geometries[0].boundingBox!;
    const range: [number, number] | null = box.min.z <= box.max.z ? [box.min.z, box.max.z] : null;
    if (range) setBands(rl, bandsFor(range[0] + originZ, range[1] + originZ, originZ, null), true);
    this.group.name = 'Mined-out topography';
    this.group.visible = false;
    Object.assign(this.group.userData, { triangles: this.triangles, rl, zRange: range, meanZ: range ? (range[0] + range[1]) / 2 : 0 });
    this.group.add(...this.meshes);
  }

  /** Plain in place of its RLs, for a picture the solids are to stand out in, or as it was. */
  setPlain(on: boolean): void {
    this.plain.value = on ? 1 : 0;
  }

  /** The ground's box, down to its lowest drop. */
  get box(): THREE.Box3 {
    return this.meshes[0].geometry.boundingBox!;
  }

  /** Draws it at the coarsest whose cells are at most twice `pixels` wide where a metre is `perMetre` pixels, so no node
   * left out is further than `pixels` from one drawn; 0 is full detail. The triangles drawn. */
  drawAt(perMetre: number, pixels: number): number {
    const wide = Math.max(...this.data.cell) * perMetre;
    let pick = 0;
    while (pick + 1 < STRIDES.length && STRIDES[pick + 1] * wide <= 2 * pixels) pick++;
    this.meshes.forEach((mesh, k) => (mesh.visible = k === pick));
    return (this.meshes[pick].geometry.index?.count ?? 0) / 3;
  }

  /** Lowers each vertex to the play's time, once a vertex; the height it's at and when it was last dug (-1 for not yet), for
   * the pixels, and whether it has been: above 0 anywhere on a cell with a corner dug, even one dug at hour 0. Its last drop by now is found by halving its list, in the steps the longest list takes: a column of the
   * large mine has one a seam and parting. */
  private lower(material: THREE.NodeMaterial): { height: THREE.Node<'float'>; dug: THREE.Node<'float'>; gone: THREE.Node<'float'> } {
    const { first } = this.data;
    let longest = 1;
    for (let n = 0; n + 1 < first.length; n++) longest = Math.max(longest, first[n + 1] - first[n]);
    const at = Fn(() => {
      const n = int(vertexIndex);
      const drops = textureLoad(this.firsts, ivec2(n.mod(WIDTH), n.div(WIDTH)));
      const from = int(drops.x);
      const z = positionGeometry.z.toVar();
      const dug = float(-1).toVar();
      const lo = int(0).toVar();
      const hi = int(drops.y).toVar();
      Loop(Math.ceil(Math.log2(longest + 1)), () => {
        If(lo.lessThan(hi), () => {
          const middle = lo.add(hi).div(int(2)).toVar();
          const k = from.add(middle);
          const drop = textureLoad(this.drops, ivec2(k.mod(WIDTH), k.div(WIDTH))).toVar();
          If(drop.x.lessThanEqual(play.now), () => {
            z.assign(drop.y);
            dug.assign(drop.x);
            lo.assign(middle.add(int(1)));
          }).Else(() => {
            hi.assign(middle);
          });
        });
      });
      return vec3(z, dug, step(float(0), dug));
    })();
    material.positionNode = vec3(positionGeometry.x, positionGeometry.y, at.x);
    const passed = varying(at);
    return { height: passed.x as unknown as THREE.Node<'float'>, dug: passed.y as unknown as THREE.Node<'float'>, gone: passed.z as unknown as THREE.Node<'float'> };
  }

  dispose(): void {
    for (const mesh of this.meshes) mesh.geometry.dispose();
    (this.meshes[0].material as THREE.Material).dispose();
    this.firsts.dispose();
    this.drops.dispose();
  }
}
