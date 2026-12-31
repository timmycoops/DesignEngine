/** A chart on the page (decision 0146), made of `chartParts`: drawn in its box, resized with it, in the look in use. */
import * as echarts from 'echarts/core';
import { useEffect, useRef } from 'react';
import { CHART_LOOK, type Ink } from './chartParts';

export { amountsAxis, datesAxis, escaped, type Ink, measureAxis, namesAxis, room, tipAt } from './chartParts';

/** A colour of the app's look as `rgb(...)`, for ECharts, which reads no `oklch`. */
export function cssColour(at: Element, name: string, fallback: string): string {
  const value = getComputedStyle(at).getPropertyValue(name).trim();
  if (!value) return fallback;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 1;
  const ctx = canvas.getContext('2d');
  if (!ctx) return fallback;
  ctx.fillStyle = fallback;
  ctx.fillStyle = value;
  ctx.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
  return `rgba(${r}, ${g}, ${b}, ${(a / 255).toFixed(3)})`;
}

/** The look in use where a chart is, for its words and lines. */
export const inkAt = (el: Element): Ink => ({
  words: cssColour(el, '--foreground', '#222'),
  muted: cssColour(el, '--muted-foreground', '#777'),
  line: cssColour(el, '--border', '#ddd'),
  ground: cssColour(el, '--background', '#fff'),
});

/** A chart that lives as long as its box, resized with it. */
export function useChart(onReady?: (c: echarts.ECharts) => void) {
  const box = useRef<HTMLDivElement>(null);
  const chart = useRef<echarts.ECharts | null>(null);
  useEffect(() => {
    if (!box.current) return;
    // In the page's own letters: ECharts' are wider.
    const c = echarts.init(box.current, { ...CHART_LOOK, textStyle: { fontFamily: getComputedStyle(box.current).fontFamily } }, { renderer: 'canvas' });
    chart.current = c;
    onReady?.(c);
    // Drawn again only at a new size: folded away it has none, and back at the size it had there's nothing to draw. A Gantt
    // of the large mine's 140,000 tasks takes over a second.
    let drawnAt = `${box.current.clientWidth}x${box.current.clientHeight}`;
    const resize = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      const size = `${Math.round(width)}x${Math.round(height)}`;
      if (width < 1 || height < 1 || size === drawnAt) return;
      drawnAt = size;
      c.resize();
    });
    resize.observe(box.current);
    return () => {
      resize.disconnect();
      c.dispose();
      chart.current = null;
    };
  }, []);
  return { box, chart };
}
