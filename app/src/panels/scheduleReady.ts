// Ready for a schedule on screen (decision 0117, workstream 5b): the Tables list's Schedule cell, the headline of Build's
// last part, and the button beside each line that isn't met. The engine works every line out (table_ready.rs); nothing
// here decides whether a table is ready.
import type { ReadyCheck, ScheduleReady, TableListed } from '../bridge.ts';

export type ReadyTone = 'ok' | 'warning' | 'none';

/** A line's mark: a tick where it's met, an orange ! where something is missing. */
export const READY_MARK: Record<'ok' | 'warning', string> = { ok: '✓', warning: '!' };

/**
 * The Tables list's Schedule cell: a tick and its words, orange naming what's missing, or a dash with no rows yet. A
 * calendars or downtime table says what it is: a schedule reads it, and never digs from it (decision 0147).
 */
export function listedScheduleWords(t: Pick<TableListed, 'rows' | 'schedule_ready' | 'schedule_said' | 'plain'>): { mark: string; words: string; tone: ReadyTone } {
  if (t.plain) return { mark: '', words: t.plain === 'calendars' ? 'Calendars' : 'Downtime', tone: 'none' };
  if (t.rows === 0) return { mark: '', words: '–', tone: 'none' };
  const tone = t.schedule_ready ? 'ok' : 'warning';
  return { mark: READY_MARK[tone], words: t.schedule_said, tone };
}

/** The line beside Build's Ready for a schedule title: ready, ready for coal and waste only, or what's missing. */
export function readyHeadline(r: Pick<ScheduleReady, 'ready' | 'missing' | 'schedule_fields' | 'checks_failing'>): { words: string; tone: 'ok' | 'warning' } {
  const checks = r.checks_failing > 0 ? ` ${r.checks_failing === 1 ? '1 check fails' : `${r.checks_failing} checks fail`}: it doesn't stop a schedule, but look at it first.` : '';
  if (!r.ready) return { words: `${r.missing.length} missing: ${r.missing.join(', ')}. A schedule can't map it until each line has a tick.${checks}`, tone: 'warning' };
  const n = r.schedule_fields.length;
  if (n === 0) return { words: `Ready for coal and waste only: it has no Scheduled fields.${checks}`, tone: 'ok' };
  return { words: `Ready: a schedule can map it, with its ${n} Scheduled field${n === 1 ? '' : 's'}.${checks}`, tone: 'ok' };
}

/** What the button beside a line not met opens: Levels…, Fields… on the field it names, or the Grid on the rows. */
export type ReadyFix =
  | { kind: 'levels'; words: string; tip: string }
  | { kind: 'fields'; words: string; tip: string; focus?: string; needsOnly: boolean }
  | { kind: 'grid'; words: string; tip: string; when: Record<string, string> };

export function readyFix(l: ReadyCheck): ReadyFix | null {
  if (l.ok) return null;
  switch (l.line) {
    case 'levels':
      return { kind: 'levels', words: 'Levels…', tip: 'Set its levels top down: a strip level, then a block level, above the seam' };
    case 'nodes':
      return l.when && Object.keys(l.when).length > 0 ? { kind: 'grid', words: 'Show them', tip: 'Opens the Grid on the first node named twice', when: l.when } : null;
    case 'positions':
      return l.when && Object.keys(l.when).length > 0
        ? { kind: 'grid', words: 'Show them', tip: 'Opens the Grid on the rows of the first word off its level’s list: add it on Levels…, or fix the source', when: l.when }
        : { kind: 'levels', words: 'Levels…', tip: 'Rows with no word for a fixed level: fix the source, or open the level’s list' };
    case 'coal_and_waste':
      return { kind: 'fields', words: 'Fields…', tip: 'Coal tonnes need a basis, and coal and waste each a field that adds up', focus: l.fields?.[0], needsOnly: l.said.includes('has no basis') };
    case 'qualities':
      return { kind: 'fields', words: 'Fields…', tip: 'Weight each quality by tonnes, or by a volume times its density', focus: l.fields?.[0], needsOnly: false };
  }
}
