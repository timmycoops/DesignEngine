/**
 * What every chart is made of (decision 0146), with no screen: its axes, its room at the edges and its tip, so a figure up
 * the side or a month along the foot reads the same on every page. `chart.ts` draws them.
 */

/** The app's colours as a chart reads them: its words, quieter words, light lines, and the page behind it. */
export interface Ink {
  words: string;
  muted: string;
  line: string;
  ground: string;
}

/**
 * What every chart starts from: a tip in the app's look, its page's tokens, so it follows light and dark by itself. The
 * tip is a box on the page, not drawn on the chart, so the tokens reach it.
 */
export const CHART_LOOK = {
  tooltip: {
    backgroundColor: 'var(--popover)',
    borderColor: 'var(--border)',
    textStyle: { color: 'var(--popover-foreground)', fontSize: 12 },
    extraCssText: 'box-shadow: 0 6px 20px rgb(0 0 0 / 18%);',
  },
};

/** An axis's own say over what it's given: `label` for its words, anything else for the axis. */
type More = { label?: Record<string, unknown> } & Record<string, unknown>;

/** Names along the foot, a month or a unit each; those with no room left out. */
export const namesAxis = (ink: Ink, data: readonly string[], { label, ...more }: More = {}) => ({
  type: 'category',
  data,
  axisTick: { show: false },
  axisLine: { lineStyle: { color: ink.line } },
  axisLabel: { color: ink.muted, fontSize: 12, hideOverlap: true, ...label },
  ...more,
});

/** Dates along the foot. */
export const datesAxis = (ink: Ink, { label, ...more }: More = {}) => ({
  type: 'time',
  axisTick: { show: false },
  axisLine: { lineStyle: { color: ink.line } },
  axisLabel: { color: ink.muted, fontSize: 12, hideOverlap: true, ...label },
  ...more,
});

/** Amounts up the side, a light line across at each. */
export const amountsAxis = (ink: Ink, { label, ...more }: More = {}) => ({
  type: 'value',
  splitNumber: 4,
  nameTextStyle: { color: ink.muted, fontSize: 12 },
  axisTick: { show: false },
  axisLine: { show: false },
  axisLabel: { color: ink.muted, fontSize: 12, ...label },
  splitLine: { lineStyle: { color: ink.line } },
  ...more,
});

/** Something measured along the foot, such as a number of trucks, its name under it. */
export const measureAxis = (ink: Ink, name: string, { label, ...more }: More = {}) => ({
  type: 'value',
  name,
  nameLocation: 'middle',
  nameGap: 22,
  nameTextStyle: { color: ink.muted, fontSize: 12 },
  axisTick: { show: false },
  axisLine: { show: true, lineStyle: { color: ink.line } },
  axisLabel: { color: ink.muted, fontSize: 12, hideOverlap: true, ...label },
  splitLine: { show: false },
  ...more,
});

/** The room round a chart: `left` for its figures, the rest for a line of words along the foot. */
export const room = (left: number, more: Record<string, unknown> = {}) => ({ left, right: 10, top: 10, bottom: 24, ...more });

/** A tip over a whole month or name: what `words` says of the one pointed at, nothing where it says nothing. */
export const tipAt = (words: (k: number) => string, pointer: 'line' | 'shadow' | 'none' = 'shadow') => ({
  trigger: 'axis',
  axisPointer: { type: pointer },
  confine: true,
  formatter: (at: { dataIndex: number }[]) => (at[0] === undefined ? '' : words(at[0].dataIndex)),
});

/** Words put in a tip, which is read as HTML. */
export const escaped = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] as string);
