/**
 * The words and edits behind the narrow set-up sheets (Tim, 8 December, beside the prototype): a parameter table read a
 * row at a time, its values typed and laid back on it. Kept apart from React so the tests run on them.
 */

type Value = number | string;
interface Table {
  filters: string[];
  columns: { name: string; unit?: string; text?: boolean; note?: string }[];
  rows: { when?: Record<string, string>; values: Record<string, Value> }[];
}

/** A parameter's name in words: `roof_loss` reads Roof loss, `ws_strip_ratio` Ws strip ratio. */
export function paramLabel(name: string): string {
  const words = name.replace(/_/g, ' ').trim();
  return words ? words[0].toUpperCase() + words.slice(1) : name;
}

/** A row of the table named by what it's for: `coal`, `coal · seam U`, or `every row` where it says nothing. */
export function rowLabel(table: Table, row: Table['rows'][number] | undefined): string {
  if (!row) return '';
  const said = table.filters.map((f) => row.when?.[f]).filter((w): w is string => !!w && w !== '*' && w.toLowerCase() !== 'any');
  return said.length ? said.join(' · ') : 'every row';
}

/** The row a sheet opens on: the one giving the most values, the first of equals. */
export function valuesRow(table: Table): number {
  let best = 0;
  table.rows.forEach((r, i) => {
    if (Object.keys(r.values).length > Object.keys(table.rows[best].values).length) best = i;
  });
  return best;
}

/** Typed values, keyed `row|column`, that differ from the table's: what Save and run would write. */
export function changedValues(table: Table, typed: ReadonlyMap<string, string>): string[] {
  return [...typed.entries()]
    .filter(([key, text]) => {
      const [r, column] = split(key);
      const saved = table.rows[r]?.values[column];
      return text.trim() !== (saved === undefined ? '' : String(saved));
    })
    .map(([key]) => key);
}

/**
 * The table with the typed values laid on it: a number column takes a number, a blank takes the value out of that row.
 * A word in a number column is refused, its parameter named.
 */
export function withValues(table: Table, typed: ReadonlyMap<string, string>): Table | string {
  const rows = table.rows.map((r) => ({ ...r, values: { ...r.values } }));
  for (const key of changedValues(table, typed)) {
    const [r, column] = split(key);
    const text = (typed.get(key) ?? '').trim();
    const c = table.columns.find((x) => x.name === column);
    if (!c || !rows[r]) continue;
    if (text === '') delete rows[r].values[column];
    else if (c.text) rows[r].values[column] = text;
    else {
      const n = Number(text);
      if (!Number.isFinite(n)) return `${paramLabel(column)} takes a number, not “${text}”`;
      rows[r].values[column] = n;
    }
  }
  return { ...table, rows };
}

function split(key: string): [number, string] {
  const bar = key.indexOf('|');
  return [Number(key.slice(0, bar)), key.slice(bar + 1)];
}
