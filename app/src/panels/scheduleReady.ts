// Ready for a schedule on screen (decision 0117, workstream 5b): the Tables list's Schedule cell, what its own
// sheet opens with, and the button beside each line that isn't met. The engine works every line out (table_ready.rs); nothing
// here decides whether a table is ready.
import type { ReadyCheck, ScheduleReady, TableListed } from '../bridge.ts';
import { capital, counted, numbered } from './format.ts';
import type { Said } from './truckSums.ts';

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

/**
 * What the Ready for a schedule sheet opens with (0149): that it can be scheduled and what it can dig, by the table's own
 * names, or how many things it needs. A failing check is said, as it doesn't stop a schedule.
 */
export function readyLead(r: Pick<ScheduleReady, 'ready' | 'lines' | 'schedule_fields' | 'checks_failing'>): Said {
  const checks = r.checks_failing > 0 ? ` ${capital(counted(r.checks_failing))} of its own checks ${r.checks_failing === 1 ? 'fails' : 'fail'}: that doesn't stop a schedule, but look at it first.` : '';
  const short = r.lines.filter((l) => !l.ok).length;
  if (!r.ready) return [{ words: 'This table ' }, { words: "can't be scheduled yet", strong: true }, { words: `. It needs ${short === 1 ? 'one thing' : `${counted(short)} things`}.${checks}` }];
  const dug = r.lines.find((l) => l.line === 'quantities')?.said ?? '';
  const n = r.schedule_fields.length;
  return [{ words: 'This table is ' }, { words: 'ready for a schedule', strong: true }, { words: `.${dug ? ` It can dig ${dug}.` : ''}${n ? ` A schedule can carry its ${numbered(n, 'Scheduled field')}.` : ' It has no Scheduled fields.'}${checks}` }];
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
    case 'quantities':
      return { kind: 'fields', words: 'Fields…', tip: 'Tonnes need a basis, and what a process takes down a field in t or m³ that adds up', focus: l.fields?.[0], needsOnly: l.said.includes('has no basis') };
    case 'qualities':
      return { kind: 'fields', words: 'Fields…', tip: 'Weight each quality by tonnes, or by a volume times its density', focus: l.fields?.[0], needsOnly: false };
  }
}

/** A table's Scheduled fields by what they're of: "Scheduled: 21 fields of Coal, 17 of Waste." Their names are on the line's tip. */
export function scheduledSaid(fields: readonly string[]): string {
  const of = new Map<string, number>();
  for (const f of fields) {
    const parts = f.split('\\');
    const what = parts.length > 2 ? parts[1] : '';
    of.set(what, (of.get(what) ?? 0) + 1);
  }
  return `Scheduled: ${[...of].map(([what, n], i) => `${i === 0 ? numbered(n, 'field') : n}${what ? ` of ${what}` : i === 0 ? '' : ' more'}`).join(', ')}.`;
}
