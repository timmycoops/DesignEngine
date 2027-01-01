import type { CalculatedColumn, ScenarioToRead } from '@/bridge';

/**
 * Columns read from a scenario's last run (decision 0152), as the From the schedule form makes them: which process and
 * what of it, each written as the formula a planner would type, so it can be opened and changed like any other.
 */

/** What's read of a process, in the order the form lists them. */
export const READS = ['start', 'finish', 'unit', 'done', 'hours'] as const;
export type Read = (typeof READS)[number];
export const READ_LABELS: Record<Read, string> = { start: 'Start', finish: 'Finish', unit: 'Digger', done: 'Done', hours: 'Hours' };
export const READ_TIPS: Record<Read, string> = {
  start: 'When the first of it started; a group shows its earliest',
  finish: 'When the last of it finished; a group shows its latest',
  unit: 'The digger, drill or other unit that did it; several by who started first',
  done: "How much was done, in the process's own unit; blank on a row that shares a task with others",
  hours: 'The hours worked on it; blank on a row that shares a task with others',
};

/** One ticked: a process, and what of it. */
export interface Ticked {
  process: string;
  read: Read;
}

/** A name as a formula types it: `Coal dig` is `coal_dig`. */
const typed = (words: string) => words.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '_').replace(/^_+|_+$/g, '');

/**
 * The ticked as calculated columns, by process then what's read. Each is named for its process, and for its scenario too
 * where the project has others, so two side by side are told apart; a name the table has gets a number.
 */
export function scheduleColumns(scenario: ScenarioToRead, ticked: readonly Ticked[], others: boolean, taken: readonly string[]): CalculatedColumn[] {
  const used = new Set(taken);
  return scenario.processes.flatMap(([process, unit]) =>
    READS.filter((r) => ticked.some((t) => t.process === process && t.read === r)).map((read) => {
      const base = [...(others ? [typed(scenario.name)] : []), typed(process), read === 'unit' ? 'digger' : read].filter(Boolean).join('_');
      let name = base;
      for (let k = 2; used.has(name); k++) name = `${base}_${k}`;
      used.add(name);
      return {
        name,
        unit: read === 'done' ? unit : read === 'hours' ? 'h' : '',
        script: `schedule(${JSON.stringify(scenario.name)}, process=${JSON.stringify(process)}).${read}()`,
        words: read !== 'done' && read !== 'hours',
        rule: { by: 'from_inputs' as const },
        parameters: [],
      };
    }),
  );
}
