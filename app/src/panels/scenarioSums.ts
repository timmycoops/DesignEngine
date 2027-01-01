import type { ScheduleSetupView } from '../bridge';
import { capital, counted, fmt, listed, numbered } from './format.ts';
import type { Said } from './truckSums.ts';

/** Whether a check line stops the run. */
export const stops = (l: { ok: boolean; refuses: boolean }) => !l.ok && l.refuses;

/** How long an amount of work keeps its units, at their hours in the first year: `8 months`, `3.8 years`. */
function lasting(years: number): string {
  if (years >= 1) return `${fmt(years, years < 10 ? 1 : 0)} years`;
  const months = Math.max(1, Math.round(years * 12));
  return months === 12 ? '1.0 years' : numbered(months, 'month');
}

const MOST = 3;
/**
 * What the Scenario page opens with (0149): whether it can run, and what stops it if it can't; then the work of each process
 * against its units' operating hours, as shares of the first year where it all fits in one, else how long it lasts them.
 */
export function scenarioLead(view: Pick<ScheduleSetupView, 'name' | 'tasks' | 'check' | 'unit_hours' | 'capacity'>): Said {
  const strong = (words: string) => ({ words, strong: true });
  const stopped = view.check.filter(stops);
  const end = (w: string) => (/[.!?]$/.test(w) ? w : `${w}.`);
  if (stopped.length) {
    const more = stopped.length - 1;
    return [{ words: `${view.name} ` }, strong("can't run yet"), { words: `. ${end(capital(stopped[0].said || stopped[0].title))}${more ? ` ${capital(counted(more))} more ${more === 1 ? 'thing stops' : 'things stop'} it, in the check beside this.` : ''}` }];
  }
  const noted = view.check.filter((l) => !l.ok);
  const n = view.check.length;
  const on = view.unit_hours.length;
  const out: Said = [
    { words: `${view.name} is ` },
    strong('ready to run'),
    { words: `: ${numbered(view.tasks, 'task')}${on ? ` on ${numbered(on, 'unit')}` : ''}${noted.length ? '.' : `, and ${n === 2 ? 'both' : `all ${counted(n)}`} checks pass.`}` },
  ];
  if (noted.length === 1) out.push({ words: ` One thing to look at: ${end(noted[0].said)}` });
  if (noted.length > 1) out.push({ words: ` ${capital(counted(noted.length))} things to look at, in the check beside this.` });
  // The processes with the most of their units' time first: one of them holds the plan.
  const busy = view.capacity.filter((c) => c.work > 0 && c.hours > 0).map((c) => ({ ...c, years: c.work / c.hours })).sort((a, b) => b.years - a.years);
  if (!busy.length) return out;
  const who = (units: readonly string[]) => (units.length > 2 ? `its ${counted(units.length)} units` : listed(units));
  const fits = busy[0].years <= 1;
  const said = busy.slice(0, MOST).map((c, i) => ({ name: i === 0 ? capital(c.process) : c.process.charAt(0).toLowerCase() + c.process.slice(1), who: who(c.units), much: fits ? `${fmt(100 * c.years)} %` : lasting(c.years) }));
  out.push({ words: fits ? ' ' : " At the first year's hours, " });
  said.forEach((c, i) => {
    const last = i === said.length - 1 && i > 0;
    const join = i === 0 ? '' : last ? ' and ' : ', ';
    const name = i === 0 && !fits ? c.name.charAt(0).toLowerCase() + c.name.slice(1) : c.name;
    if (fits) out.push({ words: `${join}${name}${i === 0 ? ' needs' : ''} ` }, strong(c.much), { words: ` of ${c.who}${/s$/i.test(c.who) ? "'" : "'s"}${i === 0 ? ' first year' : ''}` });
    else out.push({ words: `${join}${name}${i === 0 ? ' is' : ''} ` }, strong(c.much), { words: `${i === 0 ? ' of work' : ''} for ${c.who}` });
  });
  out.push({ words: '.' });
  return out;
}

/** The tables and inputs a scenario has, and those it could have and hasn't: these fold into one line. */
export function usedParts<T extends { part: string; id: string | null }>(parts: readonly T[], always: readonly string[] = []): { used: T[]; unused: T[] } {
  const has = (p: T) => p.id !== null || always.includes(p.part);
  return { used: parts.filter(has), unused: parts.filter((p) => !has(p)) };
}
