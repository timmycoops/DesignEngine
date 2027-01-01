/**
 * A calculated column's formula as it's typed (decision 0150): one line, `row.revenue - row.cost`, or the whole
 * `def formula(row, p):` where it takes more. The engine writes a line out in full when it's saved; here a formula saved
 * so is shown as the line again.
 */

/** How a formula sets or reads a column on its row: `row.name`, or `row["a name"]`. */
export const onTheRow = (name: string) => (/^[A-Za-z_][A-Za-z0-9_]*$/.test(name) ? `row.${name}` : `row[${JSON.stringify(name)}]`);

/** Whether a formula is typed as one value rather than written out with `def`. */
export const isOneLine = (script: string) => script.trim() !== '' && !script.split('\n').some((l) => l.startsWith('def ') || l.startsWith('load('));

/** A saved formula as the editor shows it: the one line it stands for where all it does is set its column. */
export function shownFormula(name: string, script: string): string {
  const head = `def formula(row, p):\n    ${onTheRow(name)} = `;
  if (!script.startsWith(head)) return script;
  const rest = script.slice(head.length);
  const line = rest.trimEnd();
  if (!line.includes('\n')) return line;
  const over = /^\(([\s\S]*)\n {4}\)\n?$/.exec(rest);
  return over && over[1].includes('\n') ? over[1] : script;
}
