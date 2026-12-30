// How the pit reads in the view (decision 0143): softer light, and a thin line where one solid ends and the next begins.
//
// Edges cost no second drawing of the mine: a solid's pixels carry a number for the solid (and whether the face is up or a
// wall) in the picture's alpha, which nothing else used, and one pass over the finished picture darkens a pixel whose
// neighbour is of another. Where blocks are only a few pixels across every pixel is an edge, so there the lines fade out.
import * as THREE from 'three/webgpu';
import { abs, attribute, float, max, min, mix, normalWorld, output, screenSize, step, texture, uniform, uv, vec2, vec4 } from 'three/tsl';
import { refreshOnce } from './refreshOnce';

/** Solids are told apart by one of these many shades: a half float holds about 2,000 steps between a half and one. */
const SHADES = 499;
/** The least two shades differ by, as a half float keeps them. */
const SAME = 0.0007;
/** Alpha at or over this is no solid: the ground, a string, the background. */
const NOT_SOLID = 0.95;
/** A face flatter than this (its normal's z) is up or down, not a wall. */
const FLAT = 0.6;
/** How much a line darkens the solid under it, and where blocks crowd to a few pixels. */
const [LINE, CROWDED] = [0.62, 0.06];
/** Pixels off at which a block counts as small when all four corners are of another. */
const CROWD_PX = 7;

/** 1 while the picture's alpha is to carry the solids' numbers. */
const tagging = uniform(0);
let layers = 0;

/** A solid layer's pixels carry their solid's number in alpha while a picture is made, unless the layer's seen through. */
export function tagSolids(material: THREE.MeshStandardNodeMaterial): void {
  const seenThrough = uniform(0);
  material.userData.seenThrough = seenThrough;
  // A layer's solids are numbered from nought, so each layer starts somewhere else.
  const from = (layers++ * 131) % SHADES;
  const solid = attribute('solid', 'float').add(0.5).floor();
  const number = solid.mod(SHADES).mul(193).add(from).mod(SHADES).div(SHADES).mul(0.45).toVarying();
  const up = step(float(FLAT), abs(normalWorld.z)).mul(0.45);
  material.outputNode = vec4(output.rgb, mix(output.a, number.add(up), tagging.mul(float(1).sub(seenThrough))));
  refreshOnce(material);
}

/** The view's picture with its solids' edges drawn on. */
export class PitLook {
  private readonly target: THREE.RenderTarget;
  private readonly pipeline: THREE.RenderPipeline;
  private readonly size = new THREE.Vector2();
  /** How much of the line's second pixel shows: none on a plain screen, most of it on a fine one. */
  private readonly fine = uniform(0);

  constructor(private readonly renderer: THREE.WebGPURenderer) {
    this.target = new THREE.RenderTarget(4, 4, { type: THREE.HalfFloatType, samples: renderer.samples, generateMipmaps: false });
    // The samples behind the picture are done with once it's made.
    Object.assign(this.target, { storeMultisampledColorBuffer: false, storeMultisampledDepthBuffer: false, resolveDepthBuffer: false });
    this.pipeline = new THREE.RenderPipeline(renderer, this.withEdges());
  }

  private withEdges(): THREE.Node<'vec4'> {
    const picture = texture(this.target.texture);
    const px = vec2(1, 1).div(screenSize);
    const at = (x: number, y: number) => picture.sample(uv().add(px.mul(vec2(x, y))));
    const own = picture.sample(uv());
    const isSolid = (a: THREE.Node<'float'>) => step(a, float(NOT_SOLID));
    const read = new Map<string, THREE.Node<'float'>>();
    /** 1 where the pixel this far off is of another solid, each place read once. */
    const differs = (x: number, y: number): THREE.Node<'float'> => {
      const had = read.get(`${x},${y}`);
      if (had) return had;
      const a = at(x, y).a;
      const d = step(float(SAME), abs(a.sub(own.a))).mul(isSolid(a)).toVar() as unknown as THREE.Node<'float'>;
      read.set(`${x},${y}`, d);
      return d;
    };
    // An edge is where the pixel behind is this solid and both ahead aren't, so a speck in a crack draws nothing.
    const first = (x: number, y: number) => differs(x, y).mul(differs(2 * x, 2 * y)).mul(float(1).sub(differs(-x, -y)));
    // On a screen of more than one pixel a point the line is two wide, the second lighter, or it's too thin to see.
    const second = (x: number, y: number) => float(1).sub(differs(x, y)).mul(differs(2 * x, 2 * y)).mul(differs(3 * x, 3 * y)).mul(float(1).sub(differs(-x, -y)));
    const edge = max(max(first(1, 0), first(0, 1)), max(second(1, 0), second(0, 1)).mul(this.fine)).mul(isSolid(own.a));
    const [near, far] = [-CROWD_PX, CROWD_PX];
    const crowd = differs(far, far).add(differs(near, far)).add(differs(far, near)).add(differs(near, near)).div(4);
    // Blocks meet to within a hair, and a pixel on the gap lets a little of what's far behind in: with solids all round it,
    // it's brought back between their colours.
    const round = ([[2, 0], [-2, 0], [0, 2], [0, -2]] as const).map(([x, y]) => at(x, y).toVar());
    const inside = round.reduce((all, p) => all.mul(isSolid(p.a)) as typeof all, isSolid(own.a) as unknown as THREE.Node<'float'>);
    const low = min(min(round[0].rgb, round[1].rgb), min(round[2].rgb, round[3].rgb));
    const high = max(max(round[0].rgb, round[1].rgb), max(round[2].rgb, round[3].rgb));
    const between = mix(own.rgb, max(low, min(high, own.rgb)), inside);
    // Looking down a line of them, the pixels before and after are on the gap too: one between two tops and part of
    // neither takes their colours. Never on a wall, where a thin seam is just that.
    const flat = (a: THREE.Node<'float'>) => step(float(0.45), a).mul(isSolid(a));
    const gapOf = (a: THREE.TextureNode, b: THREE.TextureNode, d: THREE.Node<'float'>, e: THREE.Node<'float'>) => flat(own.a).mul(flat(a.a)).mul(flat(b.a)).mul(d).mul(e);
    const [right, left, above, below] = round as unknown as THREE.TextureNode[];
    const across = mix(between, max(min(left.rgb, right.rgb), min(max(left.rgb, right.rgb), between)), gapOf(left, right, differs(-2, 0), differs(2, 0)));
    const filled = mix(across, max(min(above.rgb, below.rgb), min(max(above.rgb, below.rgb), across)), gapOf(above, below, differs(0, -2), differs(0, 2)));
    return vec4(filled.mul(float(1).sub(edge.mul(mix(float(LINE), float(CROWDED), crowd)))), 1) as unknown as THREE.Node<'vec4'>;
  }

  /** Runs `draw` into the look's own picture, then puts it on the canvas with its edges. */
  draw(draw: () => void): void {
    this.renderer.getDrawingBufferSize(this.size);
    this.target.setSize(this.size.x, this.size.y);
    this.fine.value = this.renderer.getPixelRatio() > 1.2 ? 0.7 : 0;
    tagging.value = 1;
    this.renderer.setRenderTarget(this.target);
    try {
      draw();
    } finally {
      this.renderer.setRenderTarget(null);
      tagging.value = 0;
    }
    this.pipeline.render();
  }

  dispose(): void {
    this.target.dispose();
    this.pipeline.dispose();
  }
}

/** The view's lights: most of it from the sky, a warm sun from the south-west, and a little back from behind it. */
export function pitLights(): THREE.Group {
  const sky = new THREE.HemisphereLight(0xf4f7fb, 0x8d877c, 2.6);
  const sun = new THREE.DirectionalLight(0xfff4e4, 1.9);
  sun.position.set(-0.55, -0.6, 1.0);
  const back = new THREE.DirectionalLight(0xdde8ff, 0.7);
  back.position.set(-0.6, 0.7, 0.35);
  return new THREE.Group().add(sky, sun, back);
}
