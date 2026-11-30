/**
 * A table's Fields dialog asked for from elsewhere (Fields and levels in the app plan, decision 6): What opening
 * changed's Set them… opens the table and asks for its fields needing a basis. The table's panel takes the ask when it
 * shows that table.
 */
let pending: { table: string; needs: boolean } | null = null;
const listeners = new Set<() => void>();

export function askFields(table: string, needs: boolean) {
  pending = { table, needs };
  for (const f of listeners) f();
}

/** The ask for this table, taken so it's answered once. */
export function takeFieldsAsk(table: string): { needs: boolean } | null {
  if (pending?.table !== table) return null;
  const p = pending;
  pending = null;
  return { needs: p.needs };
}

export function onFieldsAsk(f: () => void): () => void {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
}
