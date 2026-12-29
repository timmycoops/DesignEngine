// A layer's solids are one mesh (decision 0060, workstream 3). Each vertex says which solid it's of, and this table
// beside the mesh, one texel a solid, says whether that solid is hidden and whether it's selected. The shader reads it
// per vertex: a hidden solid's triangles fold to a point and draw nothing, and the highlight draws the same geometry
// again with only the selected solids left standing. Hiding a solid or box-selecting a pit's worth of them changes a
// few bytes a solid here, never the mesh. A second table holds the colour of each solid coloured by a field (decision
// 0140), so there's no end to how many colours are on show at once, and recolouring is four bytes a solid.
import * as THREE from 'three/webgpu';
import { attribute, float, int, ivec2, max, mix, positionLocal, textureLoad, uniform, vec3 } from 'three/tsl';

/** Texels a row: 2,048 solids a row, so 200,000 solids are 98 rows. A power of two, so the sums below are exact. */
const WIDTH = 2048;

/** How far a solid off the legend's row under the pointer goes to pale grey, and how pale. */
const FADE = 0.8;
const PALE = 0.82;

/**
 * A picture taken in a saved look (decision 0140): the look's colours are put in the tables beforehand, `shown` 0 so the view
 * itself stays plain, and `look` is 1 while each picture is drawn, with the look's own solids left out in place of those hidden.
 */
export const lookPicture = { shown: uniform(1), look: uniform(0) };

/** A table's texel for the solid a vertex is of. */
function texelIn(table: THREE.DataTexture) {
  // Rounded: read per pixel, the number comes interpolated, and 5 can come as 4.99999.
  const solid = attribute('solid', 'float').add(0.5).floor();
  return textureLoad(table, ivec2(int(solid.mod(WIDTH)), int(solid.div(WIDTH).floor())));
}

/** The flags of the solid a vertex is of, read from the table in the vertex stage: 1 or 0 each. */
function flagsOf(table: THREE.DataTexture) {
  const texel = texelIn(table);
  return { hidden: mix(texel.r, texel.a, lookPicture.look), selected: texel.g, faded: texel.b };
}

/** A table of four bytes a solid. */
function tableOf(data: Uint8Array, rows: number): THREE.DataTexture {
  const t = new THREE.DataTexture(data, WIDTH, rows, THREE.RGBAFormat, THREE.UnsignedByteType);
  t.magFilter = THREE.NearestFilter;
  t.minFilter = THREE.NearestFilter;
  t.generateMipmaps = false;
  t.needsUpdate = true;
  return t;
}

export class SolidFlags {
  /** Each solid's number in the mesh, by id. */
  readonly index: Map<string, number>;
  readonly texture: THREE.DataTexture;
  private readonly data: Uint8Array;
  /** 1 where the vertex's solid is hidden, else 0; and the same for selected. Vertex stage. */
  readonly hidden: ReturnType<typeof flagsOf>['hidden'];
  readonly selected: ReturnType<typeof flagsOf>['selected'];
  /** 1 where the solid is off the legend's row under the pointer. */
  readonly faded: ReturnType<typeof flagsOf>['faded'];
  /** Each solid's own colour, its last byte 255 where it has one. */
  private readonly colours: Uint8Array;
  private readonly colourTexture: THREE.DataTexture;
  /** Which painting its colours are from, so tables drawn since are the only ones filled again. */
  painted = 0;
  /** How many are selected, as last set. */
  selectedCount = 0;
  /** How many are hidden, as last set: the walls two solids share are drawn only when one is (decision 0097). */
  hiddenCount = 0;
  /** How many a look's pictures leave out. */
  leftOut = 0;

  constructor(readonly ids: readonly string[]) {
    this.index = new Map(ids.map((id, k) => [id, k]));
    const rows = Math.max(1, Math.ceil(ids.length / WIDTH));
    this.data = new Uint8Array(WIDTH * rows * 4);
    this.texture = tableOf(this.data, rows);
    this.colours = new Uint8Array(WIDTH * rows * 4);
    this.colourTexture = tableOf(this.colours, rows);
    this.colourTexture.colorSpace = THREE.SRGBColorSpace;
    ({ hidden: this.hidden, selected: this.selected, faded: this.faded } = flagsOf(this.texture));
  }

  private changed = false;
  private counting = 0;

  /** Starts a pass of `put`s over the solids; `end` sends what changed to the GPU. */
  begin(): void {
    this.changed = false;
    this.counting = 0;
  }

  /** One solid's flags: hidden and selected. */
  put(id: string, hidden: boolean, selected: boolean): void {
    const k = this.index.get(id);
    if (k === undefined) return;
    const [h, s] = [hidden ? 255 : 0, selected ? 255 : 0];
    if (s && !h) this.counting++;
    if (this.data[4 * k] !== h || this.data[4 * k + 1] !== s) {
      this.data[4 * k] = h;
      this.data[4 * k + 1] = s;
      this.changed = true;
    }
  }

  /** One solid's colour, as sRGB bytes, or its layer's with null; and whether it's faded. `showPaint` sends them. */
  paint(id: string, colour: readonly [number, number, number] | null, faded: boolean): void {
    const k = this.index.get(id);
    if (k === undefined) return;
    const at = 4 * k;
    this.colours[at] = colour ? colour[0] : 0;
    this.colours[at + 1] = colour ? colour[1] : 0;
    this.colours[at + 2] = colour ? colour[2] : 0;
    this.colours[at + 3] = colour ? 255 : 0;
    this.data[at + 2] = faded ? 255 : 0;
  }

  /** A solid a look's pictures leave out. `showPaint` sends it. */
  leaveOut(id: string): void {
    const k = this.index.get(id);
    if (k === undefined || this.data[4 * k + 3] === 255) return;
    this.data[4 * k + 3] = 255;
    this.leftOut++;
  }

  /** Every solid back to its layer's colour, for a painting to start from. */
  clearPaint(): void {
    this.colours.fill(0);
    for (let k = 0; k < this.ids.length; k++) this.data[4 * k + 2] = this.data[4 * k + 3] = 0;
    this.leftOut = 0;
  }

  showPaint(): void {
    this.colourTexture.needsUpdate = true;
    this.texture.needsUpdate = true;
  }

  /** The material takes a solid's own colour where its table gives one, its layer's where not, and pales a faded one. */
  colourBySolid(material: THREE.NodeMaterial): void {
    const own = texelIn(this.colourTexture);
    // colourByRl has set the material's colour as a colour; it stays that where a solid has none of its own.
    const colour = mix(material.colorNode as unknown as THREE.Node<'vec3'>, own.rgb, own.a.mul(max(lookPicture.shown, lookPicture.look)));
    material.colorNode = mix(colour, vec3(PALE), this.faded.mul(FADE));
  }

  /** Ends a pass: an unchanged table isn't sent to the GPU again. Returns whether it changed. */
  end(): boolean {
    this.selectedCount = this.counting;
    if (this.changed) {
      this.texture.needsUpdate = true;
      let hidden = 0;
      for (let k = 0; k < this.ids.length; k++) if (this.data[4 * k] !== 0) hidden++;
      this.hiddenCount = hidden;
    }
    return this.changed;
  }

  /** The material draws only the solids not hidden: the rest fold to a point. */
  hideHidden(material: THREE.NodeMaterial): void {
    material.positionNode = positionLocal.mul(float(1).sub(this.hidden));
  }

  /** The material draws only the solids selected and not hidden. */
  onlySelected(material: THREE.NodeMaterial): void {
    material.positionNode = positionLocal.mul(this.selected.mul(float(1).sub(this.hidden)));
  }

  dispose(): void {
    this.texture.dispose();
    this.colourTexture.dispose();
  }
}

/** Where a solid's flags sit in the table, as the shader finds them: for the tests. */
export function texelOf(solid: number): [number, number] {
  return [solid % WIDTH, Math.floor(solid / WIDTH)];
}
