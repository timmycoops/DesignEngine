// What the Report sheet of Reporting shows (decision 0138, RP4): the report picked, its preview as the page or the workbook, and
// the workbook's sheet and cell. Remembered from page to page.
export interface ReportLook {
  /** The report picked, by name; empty is the first. */
  pick: string;
  shown: 'page' | 'workbook';
  /** The workbook's sheet, by name; empty is the first. */
  sheet: string;
  /** Its cell, the row from 1 and the column from 0. */
  cell: { row: number; column: number };
}
let look: ReportLook = { pick: '', shown: 'page', sheet: '', cell: { row: 1, column: 0 } };
const listeners = new Set<() => void>();
export const reportLook = () => look;
export const onReportLook = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export function setReportLook(next: Partial<ReportLook>) {
  look = { ...look, ...next };
  for (const f of listeners) f();
}
