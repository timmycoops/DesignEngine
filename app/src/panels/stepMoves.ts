import type { MoveGroup, TableMove } from '@/bridge';

/**
 * A Move step's moves on the block followed (decision 0115, 5d): where the block's material stood before the step and
 * after it, a destination a row, with what the step's moves sent into each and what left it. A move names only where it
 * went, so what left a destination is what balances it: before + in − out = after. The block holds where its total is
 * the same either side (to 1e-9 of it) and nothing grew by more than the moves sent into it.
 */

/** A destination's words without the section it went into: `loss (roof) into 1 waste A` is `loss (roof)`. */
export const destinationOf = (to: string) => to.split(' into ')[0];

export interface EndRow {
  to: string;
  before: number;
  moved_in: number;
  moved_out: number;
  after: number;
}

export interface BlockBalance {
  rows: EndRow[];
  before: number;
  after: number;
  /** The BCM the step's moves sent, added up. */
  moved: number;
  holds: boolean;
  /** Where it doesn't hold, why, in words. */
  why: string | null;
}

/** Ground first, then where material ends in the order first seen, after the step then before it. */
function order(keys: string[]): string[] {
  const seen = [...new Set(keys)];
  return [...seen.filter((k) => k === 'ground'), ...seen.filter((k) => k !== 'ground')];
}

export function blockBalance(before: Record<string, number>, after: Record<string, number>, moves: TableMove[]): BlockBalance {
  const into = new Map<string, number>();
  for (const m of moves) into.set(destinationOf(m.to), (into.get(destinationOf(m.to)) ?? 0) + m.bcm);
  const rows = order([...Object.keys(after), ...Object.keys(before), ...into.keys()]).map((to) => {
    const b = before[to] ?? 0;
    const a = after[to] ?? 0;
    const i = into.get(to) ?? 0;
    return { to, before: b, moved_in: i, moved_out: b + i - a, after: a };
  });
  const sum = (x: Record<string, number>) => Object.values(x).reduce((s, v) => s + v, 0);
  const [b, a] = [sum(before), sum(after)];
  const moved = moves.reduce((s, m) => s + m.bcm, 0);
  const tol = 1e-9 * Math.max(1, Math.abs(b));
  const grew = rows.filter((r) => r.moved_out < -Math.max(tol, 1e-9 * Math.abs(r.after)));
  const why =
    Math.abs(a - b) > tol
      ? `the block is ${a > b ? 'more' : 'less'} after the step by ${Math.abs(a - b).toLocaleString('en-AU', { maximumFractionDigits: 3 })} m³`
      : grew.length > 0
        ? `${grew.map((r) => r.to).join(', ')} grew by more than the moves sent into ${grew.length === 1 ? 'it' : 'them'}`
        : null;
  return { rows, before: b, after: a, moved, holds: why === null, why };
}

/** A group of moves in words: `loss (roof) by loss: 24 moves`. */
export const groupWords = (g: MoveGroup) => `${g.to} by ${g.step}: ${g.count.toLocaleString('en-AU')} move${g.count === 1 ? '' : 's'}`;

/** Where a table's material ended, a destination a row, ground first, the underburden after the rest. */
export function endRows(ends: Record<string, number>): { to: string; bcm: number; underburden: boolean }[] {
  const keys = order(Object.keys(ends));
  const under = (k: string) => k.startsWith('underburden: ');
  return [...keys.filter((k) => !under(k)), ...keys.filter(under)].map((to) => ({ to, bcm: ends[to], underburden: under(to) }));
}
