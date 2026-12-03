// A table's checks on screen (decision 0117, workstream 4b): what the check form asks for and waits for, the parameters
// it saves, a check's outcome as a mark and words, and the Tables list's line. The engine works every check out; nothing
// here adds a value up.
import type { CheckKind, CheckResult, MarkRows, TableCheck, TableListed } from '../bridge.ts';

export const CHECK_KINDS: readonly CheckKind[] = ['no_rows', 'total', 'balances'];
export const CHECK_KIND_WORDS: Record<CheckKind, string> = { no_rows: 'No rows like these', total: 'A total', balances: 'Every block balances' };
export const CHECK_KIND_HELP: Record<CheckKind, string> = {
  no_rows: 'Passes when no row fits its filter, such as ash: >40; failed, it lists the rows that do',
  total: "A field's total, added up by its own rule, held against a number or another table's total, within a tolerance",
  balances: "Each block: where its material ended, less underburden, adds back to its in situ volume, to a millionth",
};

/** The check a reserves template adds (0117, decision 3 of workstream 4). */
export const STARTER_CHECK = { name: 'Every block balances', kind: 'balances' as CheckKind };

/** A check as the form holds it: every box as typed. */
export interface CheckDraft {
  name: string;
  kind: CheckKind;
  /** No rows like these: the rows it looks for; a total: the rows it adds up. */
  when: Record<string, string>;
  field: string;
  /** A total's other side: a number typed, or another table's total. */
  against: 'number' | 'table';
  number: string;
  other: string;
  /** The other table's field, where it isn't the same; empty for the same. */
  otherField: string;
  otherWhen: Record<string, string>;
  /** The tolerance as typed; empty is exactly. */
  within: string;
  percent: boolean;
}

/** A new check of a kind: a total held against a number, within 0.1 %. */
export function newCheckDraft(kind: CheckKind = 'no_rows'): CheckDraft {
  return { name: kind === 'balances' ? STARTER_CHECK.name : '', kind, when: {}, field: '', against: 'number', number: '', other: '', otherField: '', otherWhen: {}, within: '0.1', percent: true };
}

/** A saved check in the form, its words naming ranges by name as the engine reads them back. */
export function checkDraftOf(c: TableCheck): CheckDraft {
  const d = { ...newCheckDraft(c.kind), name: c.name, when: { ...(c.when ?? {}) }, field: c.field ?? '' };
  if (c.within) Object.assign(d, { within: String(c.within.amount), percent: c.within.percent });
  else Object.assign(d, { within: '' });
  if (c.against && 'number' in c.against) Object.assign(d, { against: 'number', number: String(c.against.number) });
  if (c.against && 'table' in c.against) {
    const t = c.against.table;
    Object.assign(d, { against: 'table', other: t.table, otherField: t.field ?? '', otherWhen: { ...(t.when ?? {}) } });
  }
  return d;
}

const filled = (w: Record<string, string>) => Object.fromEntries(Object.entries(w).filter(([, v]) => v.trim() !== ''));
const number = (s: string) => (s.trim() === '' ? null : Number(s.replace(/,/g, '')));

/** What `table.save_check` is sent, or what the form still waits for, in a planner's words. */
export function saveCheckParams(table: string, d: CheckDraft, check?: string): { params: Record<string, unknown> } | { wait: string } {
  const name = d.name.trim();
  const base: Record<string, unknown> = { table, name, kind: d.kind, ...(check ? { check } : {}) };
  if (d.kind === 'no_rows') {
    const when = filled(d.when);
    if (Object.keys(when).length === 0) return { wait: 'Say the rows it looks for, such as ash: >40' };
    if (!name) return { wait: 'Give the check a name' };
    return { params: { ...base, when } };
  }
  if (d.kind === 'balances') {
    if (!name) return { wait: 'Give the check a name' };
    return { params: base };
  }
  if (!d.field) return { wait: 'Pick the field it adds up' };
  let against: Record<string, unknown>;
  if (d.against === 'number') {
    const n = number(d.number);
    if (n === null || !Number.isFinite(n)) return { wait: 'Type the total it is held against' };
    against = { number: n };
  } else {
    if (!d.other) return { wait: 'Pick the table it is held against' };
    against = { table: d.other, ...(d.otherField ? { field: d.otherField } : {}), when: filled(d.otherWhen) };
  }
  const within = number(d.within);
  if (within !== null && !(Number.isFinite(within) && within >= 0)) return { wait: 'A tolerance is 0 or more, or empty for exactly' };
  if (!name) return { wait: 'Give the check a name' };
  return { params: { ...base, when: filled(d.when), field: d.field, against, ...(within === null ? {} : { within: { amount: within, percent: d.percent } }) } };
}

/** A check's outcome as a mark and its words: a tick, a cross, or a question. */
export const OUTCOME: Record<CheckResult['outcome'], { mark: string; words: string; tone: 'ok' | 'refused' | 'warning' }> = {
  passes: { mark: '✓', words: 'passes', tone: 'ok' },
  fails: { mark: '✗', words: 'fails', tone: 'refused' },
  cant_tell: { mark: '?', words: "can't tell", tone: 'warning' },
};

/** A check's one line: its name, then what it found. */
export function checkLine(r: Pick<CheckResult, 'check' | 'outcome' | 'said'>): string {
  return `${r.check.name} ${OUTCOME[r.outcome].words}: ${r.said}`;
}

/** The Tables list's word for a table's checks: none, all passing, or which fail. */
export function listedChecksWords(t: Pick<TableListed, 'checks' | 'checks_failing' | 'checks_cant_tell'>): { mark: string; words: string; tone: 'ok' | 'refused' | 'warning' | 'none' } {
  if (t.checks === 0) return { mark: '', words: '–', tone: 'none' };
  const n = t.checks_failing.length;
  if (n > 0) return { mark: '✗', words: `${n} of ${t.checks} ${n === 1 ? 'fails' : 'fail'}: ${t.checks_failing.join(', ')}`, tone: 'refused' };
  if (t.checks_cant_tell > 0) return { mark: '?', words: `${t.checks_cant_tell} of ${t.checks} can't tell`, tone: 'warning' };
  return { mark: '✓', words: t.checks === 1 ? 'passes' : `all ${t.checks} pass`, tone: 'ok' };
}

/** The line over a check's rows: how many, how many shown, and their solids. */
export function checkRowsWords(rows: Pick<MarkRows, 'count' | 'rows' | 'solids'>, name: string): string {
  const n = (x: number) => x.toLocaleString('en-AU');
  const head = `${n(rows.count)} row${rows.count === 1 ? '' : 's'} behind ${name}`;
  const shown = rows.rows.length < rows.count ? `, the first ${n(rows.rows.length)} shown` : '';
  return `${head}${shown}; ${n(rows.solids.length)} solid${rows.solids.length === 1 ? '' : 's'} on them`;
}

/** A check asked for on Analyse (from Build's line), taken once as Analyse opens on that table. */
const asked = new Map<string, string>();
export const askCheck = (table: string, check: string) => void asked.set(table, check);
export function takeAskedCheck(table: string): string | null {
  const check = asked.get(table) ?? null;
  asked.delete(table);
  return check;
}
