// Colour by RL: bands of colour between round RLs, with a thin contour line at each band edge, worked
// out in the fragment shader (TSL, so the same node graph runs on WebGPU and WebGL2). Nothing per vertex
// is built in JS, so a surface of millions of triangles changes colour by changing a few uniforms.
//
// The GPU has f32 positions less the scene origin. Band edges are at whole multiples of the interval in
// true RL, so the first edge is passed in local z: the origin's z is a whole metre (state.rs `origin`),
// so `base` below is exact and every edge lands on a round RL.
import * as THREE from 'three/webgpu';
import { attribute, clamp, float, floor, fract, fwidth, max, min, mix, positionLocal, smoothstep, step, texture, uniform, vec2 } from 'three/tsl';
import { type Bands, MIN_PER_PIXEL, ON_EDGE } from './bands';
import { DEFAULT_RL_PALETTE, paletteColour, RL_PALETTES, type RlPaletteName } from './rlPalettes';

export { autoInterval, type Bands, bandsFor, INTERVALS } from './bands';

/** The ramp RLs are coloured on (`rlPalettes.ts`), one for every surface at once. */
let palette: RlPaletteName = DEFAULT_RL_PALETTE;

export const rlPalette = (): RlPaletteName => palette;

/** Colours every surface on another ramp: the one texture they all sample is rewritten, no shader is rebuilt. */
export function setRlPalette(name: RlPaletteName): void {
  if (name === palette || !(name in RL_PALETTES)) return;
  palette = name;
  if (rampTexture) {
    fillRamp(rampTexture.image.data as Uint8Array);
    rampTexture.needsUpdate = true;
  }
}

/** The ramp colour at `t` in [0, 1], as sRGB bytes. */
export function rlColour(t: number): [number, number, number] {
  return paletteColour(RL_PALETTES[palette].stops, t);
}

/** The ramp as a CSS gradient, low RL on the left. */
export function rlRampCss(): string {
  const stops = RL_PALETTES[palette].stops;
  const css = stops.map(([r, g, b], i) => `rgb(${r} ${g} ${b}) ${((100 * i) / (stops.length - 1)).toFixed(1)}%`);
  return `linear-gradient(to right, ${css.join(', ')})`;
}

const RAMP_WIDTH = 256;

function fillRamp(data: Uint8Array): void {
  for (let i = 0; i < RAMP_WIDTH; i++) {
    const [r, g, b] = rlColour(i / (RAMP_WIDTH - 1));
    data.set([Math.round(r), Math.round(g), Math.round(b), 255], 4 * i);
  }
}

/** The ramp as a texture the shader samples, made once and shared by every surface. */
let rampTexture: THREE.DataTexture | null = null;
function ramp(): THREE.DataTexture {
  if (rampTexture) return rampTexture;
  const data = new Uint8Array(RAMP_WIDTH * 4);
  fillRamp(data);
  const t = new THREE.DataTexture(data, RAMP_WIDTH, 1, THREE.RGBAFormat);
  t.colorSpace = THREE.SRGBColorSpace;
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearFilter;
  t.needsUpdate = true;
  rampTexture = t;
  return t;
}

/** The uniforms one surface's material is drawn with. */
export interface RlUniforms {
  layerColour: THREE.UniformNode<"color", THREE.Color>;
  /** 1 colours by RL, 0 by the layer. */
  byRl: THREE.UniformNode<"float", number>;
  base: THREE.UniformNode<"float", number>;
  interval: THREE.UniformNode<"float", number>;
  count: THREE.UniformNode<"float", number>;
  /** 1 draws contour lines. */
  lines: THREE.UniformNode<"float", number>;
}

/** How dark a contour line is against its band. */
const LINE_SHADE = 0.42;

/**
 * Sets a material's colour to the RL bands, or the layer's colour, by uniform: switching between the two
 * or moving the bands never rebuilds the shader. `height` is the local z it's coloured by, its own unless given.
 */
export function colourByRl(material: THREE.MeshStandardNodeMaterial, colour: number, height: THREE.Node<'float'> = positionLocal.z as unknown as THREE.Node<'float'>): RlUniforms {
  const u = uniforms(colour);
  // Bands from the lowest edge: whole numbers at the edges. What lies on an edge, to ON_EDGE, is in the band above
  // it, so a berm on a round RL is one colour (bands.ts; tests/bands.test.mjs does the same sums in f32).
  material.colorNode = mix(u.layerColour, banded(height, u, float(ON_EDGE)), u.byRl);
  return u;
}

/**
 * Sets a material's colour to its layer's alone, for solids, which never show RL bands: working the bands out at every
 * pixel only to drop them took a third of the graphics card's time on a mine of 282,000 blocks (decision 0097).
 */
export function colourByLayer(material: THREE.MeshStandardNodeMaterial, colour: number): RlUniforms {
  const u = uniforms(colour);
  u.byRl.value = 0;
  material.colorNode = u.layerColour;
  return u;
}

/** What a grid's `value` attribute holds where a node has no value: below any value a grid holds. */
export const NO_VALUE = -1e30;

/**
 * Colours a grid by its values (decision 0061, workstream 6): the same bands and contour lines as by RL, over the
 * `value` attribute in the value's own units, grey where a node has no value. Its bands are set with `setBands`.
 */
export function colourByValue(material: THREE.MeshStandardNodeMaterial, noValue: number): RlUniforms {
  const u = uniforms(noValue);
  const value = attribute('value', 'float');
  const known = step(float(NO_VALUE / 2), value);
  material.colorNode = mix(u.layerColour, banded(value, u, u.interval.mul(1e-6)), known);
  return u;
}

function uniforms(colour: number): RlUniforms {
  return {
    layerColour: uniform(new THREE.Color(colour)),
    byRl: uniform(1),
    base: uniform(0),
    interval: uniform(10),
    count: uniform(1),
    lines: uniform(1),
  };
}

/** Bands of `height` from the lowest edge, smoothed where they crowd, with a contour line at each edge. */
function banded(height: THREE.Node<'float'>, u: RlUniforms, onEdge: THREE.Node<'float'>) {
  const b = height.sub(u.base).add(onEdge).div(u.interval);
  const band = clamp(floor(b), float(0), u.count.sub(1));
  const map = ramp();
  const stepped = texture(map, vec2(band.add(0.5).div(u.count), 0.5)).rgb;
  // Zoomed out until a band is under a few pixels, the bands blur into the smooth ramp, not a moire.
  const perPixel = max(fwidth(b), float(MIN_PER_PIXEL));
  const smooth = texture(map, vec2(clamp(b.div(u.count), float(0), float(1)), 0.5)).rgb;
  const bandedColour = mix(stepped, smooth, smoothstep(0.25, 0.6, perPixel));
  // A line about a pixel wide either side of each edge, faded out where edges crowd closer than a few pixels.
  const fromEdge = min(fract(b), float(1).sub(fract(b)));
  const onLine = float(1).sub(smoothstep(perPixel.mul(0.5), perPixel.mul(1.5), fromEdge));
  const crowded = float(1).sub(smoothstep(0.12, 0.3, perPixel));
  return mix(bandedColour, bandedColour.mul(LINE_SHADE), onLine.mul(crowded).mul(u.lines));
}

/** Puts one surface's bands into its uniforms. */
export function setBands(u: RlUniforms, bands: Bands, lines: boolean): void {
  u.base.value = bands.base;
  u.interval.value = bands.interval;
  u.count.value = bands.count;
  u.lines.value = lines ? 1 : 0;
}
