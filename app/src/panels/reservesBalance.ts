import type { BreakdownField } from '../bridge';
import { fmt, listed } from './format.ts';
import type { Said } from './truckSums.ts';

/**
 * The Balance view of a reserves table's node (decision 0086): its coal, waste and total from Imported through Insitu
 * and ROM to Scheduled, what moved between them, and each stage's check against the one before, read from the table's
 * `Summary\Balance` fields as the engine added them up for the node. Laid out here; the numbers are the engine's.
 */

export type BalanceKind = 'stage' | 'move' | 'check';

/** A row of the balance: a stage's volumes, a move's (signed as it changes each part), or a check. */
export interface BalanceRow {
  key: string;
  label: string;
  kind: BalanceKind;
  coal: number | null;
  waste: number | null;
  total: number | null;
  /** A check: whether every part holds, within 1e-6 of the node's imported volume. */
  holds?: boolean;
}

const at = (fields: BreakdownField[], column: number) => (part: string, name: string): number | null =>
  fields.find((f) => f.column === `Summary\\Balance\\${part}\\${name}`)?.values[column] ?? null;

/** A mine's own check (decision 0101, workstream 3), from its `Summary\Checks\<name>` columns. */
export interface MineCheck {
  name: string;
  /** `check()`: parts against equals; `required()`: a value on every leaf of a material. */
  kind: 'adds' | 'required';
  /** The parts less equals, added up over the node; none for a required. */
  difference: number | null;
  unit: string;
  /** Leaves out of tolerance, or missing a value, under the node. */
  leaves: number | null;
  holds: boolean;
}

const CHECKS = 'Summary\\Checks\\';

/** The node's checks (or one of its columns across), in the order the script asked them. */
export function mineChecks(fields: BreakdownField[], column = 0): MineCheck[] {
  const out: MineCheck[] = [];
  for (const f of fields) {
    if (!f.column.startsWith(CHECKS)) continue;
    const rest = f.column.slice(CHECKS.length);
    const at = rest.lastIndexOf('\\');
    if (at < 0) continue;
    const name = rest.slice(0, at);
    const part = rest.slice(at + 1);
    const kind = part === 'leaves missing' ? 'required' : 'adds';
    let c = out.find((x) => x.name === name);
    if (!c) {
      c = { name, kind, difference: null, unit: '', leaves: null, holds: true };
      out.push(c);
    }
    const v = f.values[column] ?? null;
    if (part === 'difference') {
      c.difference = v;
      c.unit = f.unit;
    } else if (part === 'leaves out' || part === 'leaves missing') {
      c.kind = kind;
      c.leaves = v;
      c.holds = (v ?? 0) === 0;
    }
  }
  return out;
}

/** Whether the table has a balance at all: a table made before decision 0086 hasn't, until it's run again. */
export const hasBalance = (fields: BreakdownField[]) => fields.some((f) => f.column.startsWith('Summary\\Balance\\'));

const neg = (x: number | null) => (x === null ? null : -x);
const any = (...xs: (number | null)[]) => xs.some((x) => x !== null && x !== 0);

/**
 * The rows for the node (`column` 0) or one of its columns across: Imported, less small volume, Insitu and its check;
 * to waste (coal down, waste up), to coal (the other way), from outside (coal and total up), not mined (waste and total
 * down); ROM and its check; Scheduled and its check. A move none of the parts made is left out; a check is always there.
 */
export function balanceRows(fields: BreakdownField[], column = 0): BalanceRow[] {
  const v = at(fields, column);
  const part = (name: string) => ({ coal: v('Coal', name), waste: v('Waste', name), total: v('Total', name) });
  const size = Math.max(1, Math.abs(v('Total', 'imported') ?? 0));
  const rows: BalanceRow[] = [];
  const stage = (key: string, label: string) => rows.push({ key, label, kind: 'stage', ...part(key) });
  const move = (key: string, label: string, coal: number | null, waste: number | null, total: number | null) => {
    if (any(coal, waste, total)) rows.push({ key, label, kind: 'move', coal, waste, total });
  };
  const check = (key: string, label: string) => {
    const p = part(key);
    if (p.coal === null && p.waste === null && p.total === null) return;
    const holds = [p.coal, p.waste, p.total].every((x) => x === null || Math.abs(x) <= 1e-6 * size);
    rows.push({ key, label, kind: 'check', ...p, holds });
  };
  stage('imported', 'Imported');
  const small = part('small_volume');
  move('small_volume', 'Small volume set aside', neg(small.coal), neg(small.waste), neg(small.total));
  if (v('Total', 'insitu') !== null || v('Coal', 'insitu') !== null) {
    stage('insitu', 'Insitu');
    check('unaccounted_insitu', 'Unaccounted, imported to insitu');
  }
  const toWaste = v('Coal', 'to_waste');
  move('to_waste', 'Coal to waste (losses, thin, high ROM ash, discarded)', neg(toWaste), toWaste, null);
  const toCoal = v('Coal', 'to_coal');
  move('to_coal', 'Waste to coal (dilution, partings)', toCoal, neg(toCoal), null);
  const outside = v('Coal', 'from_outside');
  move('from_outside', 'From outside the model (underburden)', outside, null, outside);
  const unmined = v('Waste', 'not_mined');
  move('not_mined', 'Not mined (waste below the last coal)', null, neg(unmined), neg(unmined));
  stage('rom', 'ROM');
  check('unaccounted_rom', 'Unaccounted, to ROM');
  stage('scheduled', 'Scheduled');
  check('unaccounted_scheduled', 'Unaccounted, ROM to scheduled');
  return rows;
}

/** What moved a part of the balance a word or two each, in the order the rows have them: the small words of the bars and the sentence. */
const MOVED: Record<string, string> = { small_volume: 'Small volume set aside', to_waste: 'Coal to waste', to_coal: 'Waste to coal', from_outside: 'From underburden', not_mined: 'Not mined' };
export interface MovedBar {
  name: string;
  by: number;
  words: string;
  length: number;
  tone: 'better' | 'worse';
}
/** What moved the coal from Imported to Scheduled, a bar each (0149): what it gained and what it lost. */
export function coalMoved(rows: readonly BalanceRow[]): MovedBar[] {
  const moves = rows.filter((r) => r.kind === 'move' && r.coal);
  const most = Math.max(...moves.map((r) => Math.abs(r.coal ?? 0)), 0);
  return moves.map((r) => ({ name: MOVED[r.key] ?? r.label, by: r.coal ?? 0, words: `${(r.coal ?? 0) < 0 ? '−' : '+'}${fmt(Math.abs(r.coal ?? 0))}`, length: Math.abs(r.coal ?? 0) / most, tone: (r.coal ?? 0) < 0 ? 'worse' : 'better' }));
}

/** What the view opens with (0149): whether every stage holds, the first that doesn't and by how much, then what the node's coal went from and to. */
export function balanceLead(rows: readonly BalanceRow[], node: string): Said {
  const off = rows.filter((r) => r.kind === 'check' && !r.holds);
  const out: Said = [];
  if (off.length) {
    const stages: Record<string, string> = { unaccounted_insitu: 'Insitu', unaccounted_rom: 'ROM', unaccounted_scheduled: 'Scheduled' };
    const [first] = off;
    const parts = (['coal', 'waste', 'total'] as const).filter((p) => p !== 'total' && first[p]).map((p) => `${smallVolume(first[p] as number)} of ${p}`);
    out.push({ words: `${listed(off.map((r) => stages[r.key] ?? r.label))} ${off.length === 1 ? "doesn't" : "don't"} hold`, strong: true }, { words: `: ${parts.length ? listed(parts) : smallVolume(first.total ?? 0)} ${parts.length > 1 ? "aren't" : "isn't"} accounted for${off.length > 1 ? ` by ${stages[first.key] ?? first.label}` : ''}. ` });
  } else if (rows.some((r) => r.kind === 'check')) out.push({ words: 'Every stage holds.', strong: true }, { words: ' ' });
  const [from, to] = ['imported', 'scheduled'].map((k) => rows.find((r) => r.key === k)?.coal ?? null);
  const waste = ['imported', 'scheduled'].map((k) => rows.find((r) => r.key === k)?.waste ?? null);
  if (!from && !to) {
    if (waste[0] !== null && waste[1] !== null) out.push({ words: `${node} has no coal. Its waste goes from ${fmt(waste[0])} to ` }, { words: `${fmt(waste[1])} m³`, strong: true }, { words: '.' });
    return out;
  }
  if (from === null || to === null) return out;
  const moves = coalMoved(rows);
  if (!moves.length) return [...out, { words: `${node} has ` }, { words: `${fmt(to)} m³`, strong: true }, { words: ' of coal at every stage: nothing moves into it or out of it.' }];
  const lost = moves.filter((m) => m.by < 0).reduce((a, m) => a - m.by, 0);
  const gained = moves.filter((m) => m.by > 0).reduce((a, m) => a + m.by, 0);
  const how = [lost ? `loses ${fmt(lost)}` : '', gained ? `gains ${fmt(gained)}` : ''].filter(Boolean).join(' and ');
  return [...out, { words: `${node} goes from ${fmt(from)} to ` }, { words: `${fmt(to)} m³`, strong: true }, { words: ` of coal: it ${how}.` }];
}
/** A volume not accounted for is small: to a tenth under ten. */
const smallVolume = (v: number) => `${fmt(Math.abs(v), Math.abs(v) < 10 ? 1 : 0)} m³`;
