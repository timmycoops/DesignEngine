import * as THREE from 'three/webgpu';

/** The longest the scale bar is drawn (px). */
const BAR_PX = 130;

/** The length a scale bar shows (m): the most of 1, 2 or 5 times a power of ten that fits `BAR_PX` at `metres` a pixel. */
export function barLength(metres: number): number {
  const ten = 10 ** Math.floor(Math.log10(metres * BAR_PX));
  return [5, 2].map((m) => m * ten).find((m) => m <= metres * BAR_PX) ?? ten;
}

/** The north arrow and the scale bar in the view's bottom right corner, going where the canvas goes. */
export class ViewMarks {
  private readonly box = document.createElement('div');
  private last = '';

  constructor(host: HTMLElement) {
    this.box.style.cssText = 'position:absolute;right:14px;bottom:12px;z-index:5;display:flex;align-items:flex-end;gap:14px;color:var(--foreground);font-size:12px;pointer-events:none;user-select:none';
    this.box.dataset.slot = 'view-marks';
    this.box.innerHTML = `
      <div style="text-align:center"><div data-slot="scale-words" style="margin-bottom:3px;font-variant-numeric:tabular-nums"></div><div data-slot="scale-bar" style="height:6px;border:1.5px solid currentColor;border-top:0"></div></div>
      <div style="width:46px;height:46px;perspective:160px"><svg data-slot="north-arrow" viewBox="-23 -23 46 46" width="46" height="46" style="overflow:visible">
        <circle r="21" fill="var(--card)" fill-opacity=".75" stroke="currentColor" stroke-opacity=".35"/>
        <path d="M0-15 5 1H-5Z" fill="#c0392b"/><path d="M0 15 5 1H-5Z" fill="currentColor" fill-opacity=".35"/>
        <text y="-16" text-anchor="middle" font-size="12" font-weight="700" fill="currentColor" stroke="var(--card)" stroke-width="2.5" paint-order="stroke">N</text></svg></div>`;
    host.appendChild(this.box);
  }

  /** Each frame: `metres` a pixel where the view turns about, the way it looks and the screen's up; hidden in a section. */
  show(metres: number, looking: THREE.Vector3, up: THREE.Vector3, section: boolean): void {
    const down = Math.asin(Math.min(1, Math.max(-1, -looking.z)));
    // Straight down the way it looks has no bearing, so the screen's up gives it.
    const flat = Math.abs(looking.z) > 0.999 ? up : looking;
    const turn = -Math.atan2(flat.x, flat.y);
    const long = barLength(metres);
    const now = `${long}|${(long / metres).toFixed(0)}|${turn.toFixed(3)}|${down.toFixed(2)}|${section}`;
    if (now === this.last) return;
    this.last = now;
    const part = (slot: string) => this.box.querySelector<HTMLElement>(`[data-slot="${slot}"]`)!;
    this.box.style.visibility = section ? 'hidden' : 'visible';
    part('scale-words').textContent = long >= 1000 ? `${long / 1000} km` : `${long} m`;
    part('scale-bar').style.width = `${(long / metres).toFixed(0)}px`;
    part('north-arrow').style.transform = `rotateX(${Math.min(68, 90 - THREE.MathUtils.radToDeg(Math.abs(down)))}deg) rotateZ(${THREE.MathUtils.radToDeg(turn)}deg)`;
  }

  dispose(): void {
    this.box.remove();
  }
}
