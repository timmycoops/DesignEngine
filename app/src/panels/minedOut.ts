// The mined-out topography's plain sums for the Schedule side (decision 0123, SS6): the date a surface is made at in the
// words the command takes, a period's colour, and which periods' names there's room for. Tested on their own.
import type { GroundPeriod, ObjectSummary } from '@/bridge';
import type { PeriodKey } from './schedulePeriods';

/** The kinds of period as the ground's commands name them. */
export const GROUND_PERIOD: Record<PeriodKey, GroundPeriod> = { 'by shift': 'shift', 'by day': 'day', 'by week': 'week', 'by month': 'month', 'by quarter': 'quarter', 'by year': 'year' };

/** What a schedule may start from: surfaces, and grids of RLs (not of thicknesses or a quality). */
export const startingSurfaces = (objects: readonly ObjectSummary[]) => objects.filter((o) => o.kind === 'surface' || (o.kind === 'grid' && o.drawn && o.attributes.role !== 'thickness'));

/**
 * A clock hour from the schedule's first midnight as the date the command takes: `2027-03-31 14:30`; at a midnight the day
 * just ended, `2027-03-31`, as a date alone is its end. The start itself is its first minute.
 */
export function dateWords(start: string, hour: number): string {
  const minutes = Math.floor(hour * 60 + 1e-6);
  const at = (m: number) => new Date(Date.parse(`${start.slice(0, 10)}T00:00:00Z`) + m * 60_000).toISOString();
  if (minutes > 0 && minutes % 1440 === 0 && hour * 60 - minutes < 1e-4) return at(minutes - 1440).slice(0, 10);
  return at(minutes).slice(0, 16).replace('T', ' ');
}

/** The colour a share of the way along a ramp of `#rrggbb` colours, 0 the first and 1 the last. */
export function alongRamp(ramp: readonly string[], share: number): string {
  const w = Math.min(1, Math.max(0, share)) * (ramp.length - 1);
  const k = Math.min(Math.floor(w), ramp.length - 2);
  const part = (c: string, i: number) => parseInt(c.slice(1 + 2 * i, 3 + 2 * i), 16);
  const mixed = [0, 1, 2].map((i) => Math.round(part(ramp[k], i) + (w - k) * (part(ramp[k + 1], i) - part(ramp[k], i))));
  return `#${mixed.map((v) => v.toString(16).padStart(2, '0')).join('')}`;
}

/** Which names there's room for, the last first: each clear of those already placed, at most `most`. Their places in `at`. */
export function namesWithRoom(at: readonly ({ x: number; y: number } | null)[], most: number, wide = 56, high = 16): number[] {
  const placed: number[] = [];
  for (let k = at.length - 1; k >= 0 && placed.length < most; k--) {
    const p = at[k];
    if (p && placed.every((o) => Math.abs(at[o]!.x - p.x) >= wide || Math.abs(at[o]!.y - p.y) >= high)) placed.push(k);
  }
  return placed;
}
