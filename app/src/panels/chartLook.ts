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
