import type { ObjectKind, ObjectSummary } from '@/bridge';

const formats = new Map<number, Intl.NumberFormat>();

/** A number with thousands separators and a fixed number of decimals. */
export function fmt(value: number, decimals = 0): string {
  let format = formats.get(decimals);
  if (!format) {
    format = new Intl.NumberFormat('en-AU', { minimumFractionDigits: decimals, maximumFractionDigits: decimals });
    formats.set(decimals, format);
  }
  return format.format(value);
}

/** A count with its word: `1 task`, `2,000 tasks`; `many` where an s won't do (`1 leaf`, `2 leaves`). */
export const numbered = (n: number, one: string, many = `${one}s`) => `${fmt(n)} ${n === 1 ? one : many}`;

/** Mine grid coordinates to the millimetre. */
export const coord = (value: number) => value.toFixed(3);

const day = new Intl.DateTimeFormat('en-AU', { day: 'numeric', month: 'short', year: '2-digit', timeZone: 'UTC' });
/** The day of a schedule's date and time as its output writes it: `2027-01-02 06:00` as `2 Jan 27`. */
export function dayOf(stamp: string): string {
  const at = Date.parse(`${stamp.slice(0, 10)}T00:00:00Z`);
  return Number.isNaN(at) ? stamp : day.format(at);
}

export const clock = (unixMs: number) => new Date(unixMs).toLocaleTimeString('en-AU', { hour12: false });

export const kindLabel: Record<ObjectKind, string> = {
  string: 'String',
  surface: 'Surface',
  solid: 'Solid',
  grid: 'Grid',
  seam_model: 'Seam model',
  face_design: 'Face design',
  workflow: 'Workflow',
  parameter_table: 'Parameter table',
  dataflow: 'Dataflow',
  table: 'Table',
  script: 'Script',
  schedule: 'Schedule',
};

/** Coloured by RL or its layer's colour on its own: surfaces and elevation grids. A solid goes by its layer. */
export const canColour = (o: ObjectSummary) => o.drawn && o.kind !== 'solid';
/** Seen through on its own: what canColour takes, and seam horizons. A layer's solids go by the layer. */
export const canSeeThrough = (o: ObjectSummary) => canColour(o) || o.kind === 'seam_model';
