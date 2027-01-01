/**
 * The words and sums behind the Dependencies table (decision 0149): what the rules come to, and which of a table's columns
 * are worth showing. Pure, so the app's tests read them.
 */
import type { CheckLineView, RuleLinksView } from '../bridge';
import { capital, counted, fmt, listed, numbered } from './format.ts';
import type { Said } from './truckSums.ts';

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const strong = (words: string) => ({ words, strong: true });
const plain = (words: string) => ({ words });

/** The columns each rule reads besides its processes and where, which every rule reads. */
const READS: Record<string, readonly string[]> = {
  'process order': ['lag'],
  'down the stack': ['lag'],
  'along the strip': ['group', 'order', 'within', 'lag'],
  'blocks level': ['within'],
  'across strips': ['at', 'group', 'order', 'within', 'lag'],
  before: ['from', 'to', 'lag'],
  'rolling ramp': ['ramp', 'down', 'lag'],
  'blast unit': ['group', 'horizon'],
  hold: ['until'],
  link: ['from', 'to', 'lag'],
};
/** What a rule's settings are, in the order they're read; none for a row with no rule yet. */
export const readsOf = (rule: string): string[] => {
  const own = Object.entries(READS).find(([r]) => same(r, rule))?.[1];
  return own ? [...own, 'processes', 'where'] : [];
};

/** The columns a table's rows leave empty, but those always shown: a page hides them, and the picked row gives the rest. */
export function emptyColumns(columns: readonly { name: string }[], rows: readonly (readonly string[])[], always: readonly string[]): string[] {
  return columns.flatMap((c, i) => (always.some((a) => same(a, c.name)) || rows.some((r) => (r[i] ?? '').trim()) ? [] : [c.name]));
}

/** Rules that hold or gather tasks rather than link them. */
const NOT_LINKS = ['hold', 'blast unit'];

/** What the rules come to: how many links between how many tasks, whether they make a loop, and the rules that link nothing. */
export function rulesLead(rules: readonly Pick<RuleLinksView, 'rule' | 'name' | 'on' | 'links' | 'needed'>[], tasks: number, check: readonly Pick<CheckLineView, 'part' | 'ok' | 'refuses' | 'said'>[]): Said {
  const on = rules.filter((r) => r.on);
  const off = rules.length - on.length;
  const offSaid = off ? ` ${capital(counted(off))} ${off === 1 ? 'is' : 'are'} switched off.` : '';
  const bad = check.find((l) => l.part === 'dependencies' && !l.ok && l.refuses);
  if (bad) {
    const loop = /make a loop/.test(bad.said);
    return loop ? [strong('The rules make a loop'), plain(`, so none of its tasks could start${bad.said.replace(/^.*?could start/, '').replace(/([^.])$/, '$1.')}`)] : [strong('A rule needs putting right'), plain(`: ${bad.said.replace(/([^.])$/, '$1.')}`)];
  }
  if (!on.length) return [strong('No rule is on'), plain(`, so every task is free to start.`)];
  const linking = on.filter((r) => !NOT_LINKS.includes(r.rule.toLowerCase()));
  const links = linking.reduce((n, r) => n + r.links, 0);
  const needed = linking.reduce((n, r) => n + r.needed, 0);
  const out: Said = [plain(`${capital(counted(on.length))} ${on.length === 1 ? 'rule ties' : 'rules tie'} ${tasks ? `the ${numbered(tasks, 'task')}` : 'the tasks'} with `), strong(links ? numbered(links, 'link') : 'no links')];
  // The run leaves out a link the others already make; said once it's most of them or a few.
  if (links && needed < links) out.push(plain(`, ${fmt(needed)} of them needed`));
  out.push(plain(links ? ", and there's no loop." : '.'));
  const none = linking.filter((r) => r.links === 0).map((r) => r.name);
  if (none.length && links) out.push(plain(' '), strong(`${capital(listed(none))} ${none.length === 1 ? 'links' : 'link'} nothing.`));
  if (offSaid) out.push(plain(offSaid));
  return out;
}
