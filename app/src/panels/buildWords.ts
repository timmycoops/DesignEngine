/**
 * Words the Build tab reads and writes (decision 0117, the Build a table plan's workstream 2b), apart from the bridge so
 * the app's tests read them.
 */

/**
 * A row typed in as `name: stockpile A; volume: 4000`: each field and its value, a number where it reads as one. None
 * where nothing is typed, or a part has no field name.
 */
export function byHandRow(text: string): Record<string, string | number> | null {
  const parts = text
    .split(';')
    .map((p) => p.trim())
    .filter((p) => p.length > 0);
  if (parts.length === 0) return null;
  const row: Record<string, string | number> = {};
  for (const part of parts) {
    const at = part.indexOf(':');
    if (at <= 0) return null;
    const field = part.slice(0, at).trim();
    const value = part.slice(at + 1).trim();
    if (!field) return null;
    const n = Number(value);
    row[field] = value !== '' && Number.isFinite(n) ? n : value;
  }
  return row;
}
