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

/** A formula to start from, and what a group shows with it. */
export interface FormulaExample {
  label: string;
  what: string;
  script: string;
  by: 'last' | 'nothing';
}

/**
 * Formulas that read other rows, in the table's own names, to start from and change (decision 0151). `numbers` are its
 * number columns, `levels` its levels top down. A level is named with those above it: strips are often numbered again in
 * each pit. A group shows nothing for most: its last row is by the table's own order, not the formula's.
 */
export function rowsExamples(numbers: readonly string[], levels: readonly string[]): FormulaExample[] {
  if (numbers.length === 0) return [];
  const q = (name: string) => JSON.stringify(name);
  const a = numbers[0];
  const at = Math.floor((levels.length - 1) / 2);
  const level = levels[at];
  const within = at > 0 ? `[${levels.slice(0, at + 1).map(q).join(', ')}]` : q(level ?? '');
  return [
    { label: 'Every row so far', what: 'A running total: change the order it goes in, or what it adds', script: `rows(by=${q(`${a} down`)}, upto=True).total(${q(a)})`, by: 'nothing' },
    ...(level ? [{ label: `Share of its ${level.toLowerCase()}`, what: `This row over all those in its ${level.toLowerCase()}`, script: `${onTheRow(a)} / rows(within=${within}).total(${q(a)})`, by: 'nothing' as const }] : []),
    { label: 'The next four rows', what: 'What comes after this row, in the order the table lists them', script: `rows(next=4).total(${q(a)})`, by: 'nothing' },
    { label: 'Only some rows', what: 'Those a filter keeps, in the words of the table\u2019s filter box', script: `rows(where=${q(`${a}: >0`)}).count()`, by: 'last' },
    { label: 'Where it ranks', what: 'This row\u2019s place, 1 the most', script: `rows(by=${q(`${a} down`)}).place()`, by: 'nothing' },
  ];
}
