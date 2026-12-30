// The Schedule side's date (decision 0123, SS4): the timeline sets it, and the dock's results and the reports on the
// right follow it. The timeline publishes a few times a second while it plays and on every step or drag, never a frame;
// anything may ask it to go to an hour (a period's bar, a row of the event log). The kind of period the reports go by is
// kept here too, so the dock and the right agree.
import type { PeriodKey } from '@/panels/schedulePeriods';

let hour = 0;
let words = '';
let kind: PeriodKey = 'by month';
const listeners = new Set<() => void>();
let goer: ((hour: number) => void) | null = null;

const told = () => {
  for (const f of listeners) f();
};

/** The date, in clock hours from the schedule's start. */
export const dateHour = () => hour;
/** The date as a command takes it (`dateWords`), whichever scenario played last; blank at the start, or with none played. */
export const dateInWords = () => words;
/** The kind of period the reports go by. */
export const periodKind = () => kind;
export const onDate = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};

/** The timeline says where its clock is, in hours and as a date. */
export function publishDate(at: number, said: string) {
  if (at === hour && said === words) return;
  hour = at;
  words = said;
  told();
}

export function setPeriodKind(k: PeriodKey) {
  if (k === kind) return;
  kind = k;
  told();
}

/** The timeline takes asks to go to an hour while it's there; null as it goes. */
export function setDateGoer(go: ((hour: number) => void) | null) {
  goer = go;
}

/** Moves the timeline to an hour, if one is there. */
export const goToHour = (at: number) => goer?.(at);
