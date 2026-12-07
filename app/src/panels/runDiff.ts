import type { Breakdown, BreakdownField } from '../bridge';
import { fmt } from './format.ts';
import { balanceRows, hasBalance } from './reservesBalance.ts';
import { decimals, unitLabel } from './reservesTable.ts';

/**
 * What a Run changed (decision 0121, decision 9; ws5), from the table's breakdown before it (read at its earlier
 * revision) and after: each number's difference, the leaves that changed, and the line said after it.
 */

const keyOf = (path: string[]) => path.join('\u0001');

/** Two values the same to the last place a field is ever written to: a rounding in the add-up is no change. */
const same = (a: number, b: number) => Math.abs(a - b) <= 1e-9 * Math.max(1, Math.abs(a), Math.abs(b));

/**
 * Each number's difference, by field column, aligned with `after`'s columns: after less before where both have a number
 * and they differ; null where nothing changed, a field of words, or a node or field the table hadn't before.
 */
export function cellDiffs(before: Breakdown | null, after: Breakdown | null): Map<string, (number | null)[]> {
  const out = new Map<string, (number | null)[]>();
  if (!before || !after) return out;
  const at = new Map(before.columns.map((c, i) => [keyOf(c.path), i]));
  const was = new Map(before.fields.map((f) => [f.column, f]));
  for (const f of after.fields) {
    const b = was.get(f.column);
    if (f.words || !b || b.words) continue;
    const diffs = after.columns.map((c, i) => {
      const j = at.get(keyOf(c.path));
      const now = f.values[i];
      const then = j === undefined ? null : b.values[j];
      if (typeof now !== 'number' || typeof then !== 'number' || !Number.isFinite(now) || !Number.isFinite(then) || same(now, then)) return null;
      return now - then;
    });
    if (diffs.some((d) => d !== null)) out.set(f.column, diffs);
  }
  return out;
}

/** A difference as shown under its number: signed, to the field's places, its unit's places. */
export function diffText(d: number, unit: string): string {
  const places = decimals(unit);
  const shown = fmt(Math.abs(d), places);
  // Smaller than the last place shown: said as less than it, so a change never reads as none.
  if (Number(shown.replace(/,/g, '')) === 0) return `${d > 0 ? '+' : '−'}<${(10 ** -places).toFixed(places)}`;
  return `${d > 0 ? '+' : '−'}${shown}`;
}

/** The leaves whose numbers or words changed, by their paths; a leaf only before or only after counts as changed. */
export function leavesChanged(before: Breakdown, after: Breakdown): string[][] {
  const leaves = (b: Breakdown) => new Map(b.columns.flatMap((c, i) => (c.depth > 0 ? [[keyOf(c.path), { path: c.path, i }] as const] : [])));
  const was = leaves(before);
  const now = leaves(after);
  const fieldsWas = new Map(before.fields.map((f) => [f.column, f]));
  const differs = (f: BreakdownField, i: number, b: BreakdownField | undefined, j: number) => {
    if (!b) return false;
    if (f.words || b.words) return (f.words?.[i] ?? null) !== (b.words?.[j] ?? null);
    const x = f.values[i];
    const y = b.values[j];
    if (typeof x !== 'number' || typeof y !== 'number') return (x ?? null) !== (y ?? null);
    return !same(x, y);
  };
  const changed: string[][] = [];
  for (const [k, { path, i }] of now) {
    const then = was.get(k);
    if (!then || after.fields.some((f) => differs(f, i, fieldsWas.get(f.column), then.i))) changed.push(path);
  }
  for (const [k, { path }] of was) if (!now.has(k)) changed.push(path);
  return changed;
}

/** Every node a changed leaf is under, and the leaf itself, by key: what Changed only keeps in the tree and across. */
export function changedNodes(leaves: string[][]): Set<string> {
  const out = new Set<string>();
  for (const p of leaves) for (let k = 0; k <= p.length; k++) out.add(keyOf(p.slice(0, k)));
  return out;
}

/** The fields the line after a Run names first, when the table has them: ROM coal, waste, strip ratio, ROM ash. */
const HEADLINES: { find: RegExp; label: string }[] = [
  { find: /^ROM\\Coal\\tonnes$/, label: 'ROM coal' },
  { find: /^(ROM|Insitu)\\Waste\\volume$/, label: 'Waste' },
  { find: /strip_ratio$/, label: 'Strip ratio' },
  { find: /^ROM\\Coal\\as$/, label: 'ROM ash' },
];

/**
 * The line after a Run, from the whole table's total before and after (the first column): each headline field that
 * changed, before → after with the difference; other fields changed counted; the leaves changed of how many; whether the
 * balance closes. `capped` when only the first leaves were compared.
 */
export function runLine(before: Breakdown, after: Breakdown, changed: number, capped: boolean): string {
  const total = (f: BreakdownField | undefined) => (f && !f.words ? (f.values[0] ?? null) : null);
  const was = new Map(before.fields.map((f) => [f.column, f]));
  const parts: string[] = [];
  const named = new Set<string>();
  for (const h of HEADLINES) {
    const f = after.fields.find((x) => h.find.test(x.column) && !named.has(x.column));
    if (!f) continue;
    named.add(f.column);
    const a = total(was.get(f.column));
    const b = total(f);
    if (a === null || b === null || same(a, b)) continue;
    const places = decimals(f.unit);
    parts.push(`${h.label} ${fmt(a, places)} → ${fmt(b, places)}${f.unit ? ` ${unitLabel(f.unit)}` : ''} (${diffText(b - a, f.unit)})`);
  }
  const others = after.fields.filter((f) => {
    if (named.has(f.column) || f.words) return false;
    const a = total(was.get(f.column));
    const b = total(f);
    return a !== null && b !== null && !same(a, b);
  }).length;
  if (parts.length === 0 && others === 0) parts.push('No total changed');
  else if (others > 0) parts.push(`${others} other total${others === 1 ? '' : 's'} changed`);
  const leaves = after.columns.filter((c) => c.depth > 0).length + after.hidden;
  parts.push(`${fmt(changed, 0)} of ${fmt(leaves, 0)} lea${leaves === 1 ? 'f' : 'ves'} changed${capped ? ' (the first 5,000 compared)' : ''}`);
  if (hasBalance(after.fields)) {
    const open = balanceRows(after.fields, 0).filter((r) => r.kind === 'check' && !r.holds);
    parts.push(open.length === 0 ? 'the balance closes' : `the balance doesn't close: ${open.map((r) => r.label).join(', ')}`);
  }
  return parts.join('; ');
}
