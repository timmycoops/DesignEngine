/**
 * How many of a row's groups fit it (decision 0144): all of them, or as many from the left as leave `more` for the button
 * the rest fold into. Widths and room in CSS px.
 */
export function fitted(widths: readonly number[], room: number, more: number): number {
  const whole = widths.reduce((sum, w) => sum + w, 0);
  if (whole <= room + 0.5) return widths.length;
  let used = 0;
  let count = 0;
  for (const w of widths) {
    if (used + w > room - more) break;
    used += w;
    count++;
  }
  return count;
}
