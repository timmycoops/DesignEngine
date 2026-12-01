import type { TakeInChanges, TakeItem } from '../bridge';

/**
 * Take in again (decision 0114, workstream 4b): a table's own solids set beside the design, by block name, in five groups,
 * each block ticked to take as the design has it. Added, gone and changed in the design are ticked by default; a block
 * changed in the table, or in both, stays as the table has it unless ticked (decision 3), as Update from library keeps a
 * table's own rows.
 */
export type Group = 'added' | 'gone' | 'design' | 'table_changed' | 'both';

export const GROUPS: readonly { key: Group; label: string; line: string; ticked: boolean }[] = [
  { key: 'added', label: 'Added', line: 'In the design, not the table: copied in, or moved in for a table that moved its solids in', ticked: true },
  { key: 'gone', label: 'Gone', line: "In the table, not the design: taken off the table's layer", ticked: true },
  { key: 'design', label: 'Changed in the design', line: "Cut again since it was taken in: replaced by the design's mesh and attributes, its interrogated qualities kept", ticked: true },
  { key: 'table_changed', label: 'Changed in the table', line: "Edited on the table's layer since it was taken in: kept as the table has it unless ticked", ticked: false },
  { key: 'both', label: 'Changed in both', line: 'Edited on the table and cut again in the design: kept as the table has it unless ticked', ticked: false },
];

/** A block's tick key: its group and name (a name is in one group only). */
export const tickKey = (group: Group, name: string) => `${group}:${name}`;

/** The ticks each group starts with. */
export function defaultTicks(c: TakeInChanges): Set<string> {
  const out = new Set<string>();
  for (const g of GROUPS) if (g.ticked) for (const i of c[g.key]) out.add(tickKey(g.key, i.name));
  return out;
}

/** What a block taken as the design has it adds to the table's volume: the design's less the table's. */
export const volumeChange = (i: TakeItem) => (i.design_volume ?? 0) - (i.table_volume ?? 0);

/** A group's ticked blocks and what they add to the table's volume together. */
export function groupTicked(c: TakeInChanges, group: Group, ticked: ReadonlySet<string>): { count: number; volume: number } {
  let count = 0;
  let volume = 0;
  for (const i of c[group]) {
    if (!ticked.has(tickKey(group, i.name))) continue;
    count++;
    volume += volumeChange(i);
  }
  return { count, volume };
}

/** `table.take_in_again`'s lists from the ticks: design solids to add, [table's, design's] pairs to replace, table's to remove. */
export function takeParams(c: TakeInChanges, ticked: ReadonlySet<string>): { add: string[]; replace: [string, string][]; remove: string[] } {
  const on = (g: Group) => c[g].filter((i) => ticked.has(tickKey(g, i.name)));
  const add = on('added').flatMap((i) => (i.design ? [i.design] : []));
  const replace = (['design', 'table_changed', 'both'] as const).flatMap((g) => on(g).flatMap((i) => (i.own && i.design ? [[i.own, i.design] as [string, string]] : [])));
  const remove = on('gone').flatMap((i) => (i.own ? [i.own] : []));
  return { add, replace, remove };
}

/** Blocks that differ from the design: every group's. */
export const differing = (c: TakeInChanges) => GROUPS.reduce((n, g) => n + c[g.key].length, 0);

/**
 * The solids a run of `table.take_in_again` left on the table's layer as the design has them: those it made (copies) or
 * revised (replaced, or moved in), not the table, nor those it deleted. What Interrogate after writes onto.
 */
export function takenSolids(outputs: readonly { id: string; change: string }[], table: string): string[] {
  return outputs.filter((o) => o.id !== table && (o.change === 'created' || o.change === 'revised')).map((o) => o.id);
}

/** A volume change in words: `+20,000 m³`, `−15,000 m³`, `0 m³`. */
export function volumeWords(v: number): string {
  const n = Math.round(v);
  const words = Math.abs(n).toLocaleString('en-AU');
  return `${n > 0 ? '+' : n < 0 ? '−' : ''}${words} m³`;
}
