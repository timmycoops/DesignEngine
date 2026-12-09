// Run again (decision 0123, SS3): the side says how a run's finish moved against the one before.

const trim = (w: string) => w.replace(/\.0$/, '');

/** The finish of a run again against the one before: `finishes 16 Sept 2027, 3 days sooner`. */
export function finishMoved(name: string, results: { start: string; end_hour: number }, before: number): string {
  const end = new Date(Date.parse(`${results.start.slice(0, 10)}T00:00:00Z`) + results.end_hour * 3_600_000);
  const day = end.toLocaleDateString('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });
  const hours = results.end_hour - before;
  const by = Math.abs(hours);
  const days = by / 24;
  const amount =
    by < 0.05 ? '' : by < 24 ? `${by < 10 ? trim(by.toFixed(1)) : Math.round(by)} hour${trim(by.toFixed(1)) === '1' ? '' : 's'}` : `${days < 10 ? trim(days.toFixed(1)) : Math.round(days).toLocaleString('en-AU')} day${trim(days.toFixed(1)) === '1' ? '' : 's'}`;
  return amount ? `${name} finishes ${day}, ${amount} ${hours < 0 ? 'sooner' : 'later'}` : `${name} finishes ${day}, as before`;
}
