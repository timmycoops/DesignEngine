import { X } from 'lucide-react';
import { Fragment, type ReactNode, useEffect, useMemo, useState } from 'react';
import type { SetupTableView } from '@/bridge';
import { CellInput, PanelButton, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { numberCell } from './caseSums';
import { fmt, unitName } from './format';
import type { PathEdit } from './SchedulePath';

/**
 * A setup table's rows edited in place, on Schedule's pages and, for a calendars or downtime table, on the Tables side
 * (decision 0147), with what reads a row's cells by their columns' names.
 */

export const lower = (w: string) => w.toLowerCase();
export const same = (a: string | undefined, b: string | undefined) => !!a && !!b && a.trim().toLowerCase() === b.trim().toLowerCase();
export const colIndex = (t: SetupTableView, name: string) => t.columns.findIndex((c) => same(c.name, name));
export const cellIn = (t: SetupTableView, row: string[], name: string) => {
  const i = colIndex(t, name);
  return i < 0 ? '' : (row[i] ?? '');
};
export const cellOf = (t: SetupTableView, row: number, name: string) => cellIn(t, t.rows[row] ?? [], name);
export const allRows = (t: SetupTableView) => t.rows.map((_, i) => i);
export const rowsWhere = (t: SetupTableView, column: string, value: string) => allRows(t).filter((i) => same(t.rows[i][colIndex(t, column)], value));
/** A row of a table: each column's value from `values` by name, the rest empty. */
export const rowOf = (t: SetupTableView, values: Record<string, string>) => t.columns.map((c) => Object.entries(values).find(([k]) => same(k, c.name))?.[1] ?? '');
/** A calendar's last row by date as values by name (its from left empty to type), with `over` on top. */
export function lastRowOf(t: SetupTableView, calendar: string, over: Record<string, string>): Record<string, string> {
  const fi = colIndex(t, 'from');
  const last = rowsWhere(t, 'calendar', calendar)
    .map((i) => t.rows[i])
    .sort((a, b) => (a[fi] ?? '').localeCompare(b[fi] ?? ''))
    .at(-1);
  const values: Record<string, string> = { calendar };
  if (last) t.columns.forEach((c, i) => !c.calculated && !same(c.name, 'from') && !same(c.name, 'note') && (values[c.name] = last[i] ?? ''));
  return { ...values, ...over };
}
/** A calendars table's calendars, each once, in its rows' order. */
export const namesOf = (t: SetupTableView | undefined) => (t ? [...new Set(t.rows.map((r) => cellIn(t, r, 'calendar')).filter(Boolean))] : []);
export const monthOf = (w: string) => {
  const m = w.trim().match(/^(\d{4})-(\d{2})/);
  return m ? Number(m[1]) * 12 + Number(m[2]) - 1 : null;
};
const show = (v: ReactNode) => (typeof v === 'number' ? fmt(v, 1) : v);

/**
 * What `table.set_rows` takes to write a table's rows as `next` makes them. Columns it hasn't yet (`more`) go after its
 * own, each row padded for them (0131: older Paths tables get the new columns as they're first written); what it
 * calculates is left out.
 */
export function rowsWritten(now: SetupTableView, next: (rows: string[][]) => string[][], more: string[] = []): { table: string; columns: string[]; rows: string[][] } {
  const extra = more.filter((c) => colIndex(now, c) < 0);
  const rows = next(now.rows.map((r) => [...r, ...extra.map(() => '')]));
  const own = now.columns.filter((c) => !c.calculated);
  const at = [...own.map((c) => now.columns.indexOf(c)), ...extra.map((_, k) => now.columns.length + k)];
  return { table: now.id, columns: [...own.map((c) => c.name), ...extra], rows: rows.map((r) => at.map((i) => r[i] ?? '')) };
}

/** A column worked out beside a table's own, from its row. */
export interface Extra {
  name: string;
  value: (row: string[], t: SetupTableView) => ReactNode;
}

export const operatingDay = {
  name: 'operating h a day',
  value: (row: string[], t: SetupTableView): number => {
    const n = (w: string | undefined, blank: number) => (w === undefined || w.trim() === '' ? blank : Number(w));
    const v = n(cellIn(t, row, 'hours'), 0) * (n(cellIn(t, row, 'availability'), 100) / 100) * (n(cellIn(t, row, 'utilisation'), 100) / 100);
    return Number.isFinite(v) ? v : 0;
  },
};

export const countOf = (row: string[], t: SetupTableView) => {
  const w = cellIn(t, row, 'count');
  return w.trim() === '' ? 1 : Number(w) || 0;
};

/**
 * Rows of a setup table, edited in place: a cell kept when it's left, a row taken out with its ✕, `+` a row with `fresh`'s
 * values; calculated columns shown worked out, their formula in the tip. Each edit writes the table's rows whole.
 */
export function SetupGrid({
  t,
  rows,
  hide = [],
  edit,
  fresh,
  addLabel,
  onAdd,
  extra,
  choices = {},
  suggest = {},
  empty,
  picked,
  onPick,
  onCell,
  onRemove,
  rowEnd,
}: {
  t: SetupTableView;
  rows: number[];
  /** A cell changed or a row taken out some other way than by writing the table's rows; false where it's written. */
  onCell?: (row: number, column: string, value: string) => boolean;
  onRemove?: (row: number) => void;
  /** The row picked (from 0), lit; clicking a row picks it (0132, P2: the page's side card says it). */
  picked?: number | null;
  onPick?: (row: number) => void;
  hide?: string[];
  edit: Pick<PathEdit, 'write'>;
  fresh?: () => Record<string, string>;
  /** What adds a row; null, none is added here. */
  addLabel: string | null;
  /** A row put in some other way than last in the table. */
  onAdd?: () => void;
  extra?: Extra;
  choices?: Record<string, string[]>;
  suggest?: Record<string, string[]>;
  empty?: string;
  /** What a row ends with, before its cross. */
  rowEnd?: (row: number) => ReactNode;
}) {
  const columns = t.columns.map((c, i) => ({ ...c, i })).filter((c) => !hide.some((h) => same(h, c.name)));
  const listId = useMemo(() => `suggest-${Math.random().toString(36).slice(2)}`, []);
  const set = (row: number, col: number, value: string) => onCell?.(row, t.columns[col].name, value) || void edit.write(t, (rows) => rows.map((r, k) => (k === row ? r.map((w, j) => (j === col ? value : w)) : r)));
  const remove = (row: number) => (onRemove ? onRemove(row) : void edit.write(t, (rows) => rows.filter((_, k) => k !== row)));
  const add = () => (onAdd ? onAdd() : void edit.write(t, (rows) => [...rows, rowOf(t, fresh?.() ?? {})]));
  return (
    <div className="mt-1 overflow-x-auto" data-slot="setup-grid" data-part={t.part} data-rows={rows.length}>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border text-muted-foreground">
            {columns.map((c) => (
              <th key={c.name} className={cn('px-1 py-0.5 text-left font-medium whitespace-nowrap', c.numbers && 'text-right')} title={c.calculated ? `Calculated: ${c.formula}` : undefined}>
                {c.name}
                {c.unit ? ` (${unitName(c.unit)})` : ''}
                {c.calculated ? ' ƒ' : ''}
              </th>
            ))}
            {extra && <th className="px-1 py-0.5 text-right font-medium whitespace-nowrap">{extra.name}</th>}
            {rowEnd && <th className="w-6" />}
            <th className="w-6" />
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r} className={cn('border-b border-border/60', onPick && 'cursor-pointer', picked === r && 'bg-primary/10')} data-slot="setup-row" data-row={r} data-picked={picked === r ? 'yes' : undefined} onClick={onPick ? () => onPick(r) : undefined}>
              {columns.map((c) => (
                <td key={c.name} {...numberCell(t.part, r, c.name)} className={cn('px-0.5', c.calculated && 'px-1 text-right text-muted-foreground tabular-nums')} title={c.calculated ? c.formula : undefined}>
                  {c.calculated || !t.own_rows ? (
                    (t.rows[r][c.i] ?? '')
                  ) : choices[c.name] ? (
                    <Select className="h-6 w-full min-w-24" style={{ minWidth: `${Math.min(32, Math.max(...choices[c.name].map((w) => w.length)) + 5)}ch` }} aria-label={`${c.name} of row ${r + 1}`} value={t.rows[r][c.i] ?? ''} onChange={(e) => set(r, c.i, e.target.value)}>
                      {[...new Set([t.rows[r][c.i] ?? '', ...choices[c.name]])].map((w) => (
                        <option key={w} value={w}>
                          {w || '—'}
                        </option>
                      ))}
                    </Select>
                  ) : (
                    <SetupCell value={t.rows[r][c.i] ?? ''} numeric={c.numbers} label={`${c.name} of row ${r + 1}`} list={suggest[c.name] ? listId + c.name : undefined} onCommit={(w) => set(r, c.i, w)} />
                  )}
                </td>
              ))}
              {extra && <td className="px-1 text-right whitespace-nowrap text-muted-foreground tabular-nums">{show(extra.value(t.rows[r], t))}</td>}
              {rowEnd && <td className="w-6">{rowEnd(r)}</td>}
              <td>
                {t.own_rows && (
                  <TextButton tone="danger" title="Take this row out" onClick={() => remove(r)} data-slot="setup-row-remove">
                    <X className="size-3" />
                  </TextButton>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {Object.entries(suggest).map(([name, words]) => (
        <datalist key={name} id={listId + name}>
          {words.map((w) => (
            <option key={w} value={w} />
          ))}
        </datalist>
      ))}
      {rows.length === 0 && empty && <div className="py-1 text-muted-foreground">{empty}</div>}
      {t.own_rows ? addLabel !== null && (
        <PanelButton row className="mt-1" onClick={add} data-slot="setup-add" data-part={t.part}>
          {addLabel}
        </PanelButton>
      ) : (
        <div className="mt-1 text-muted-foreground">{t.name}'s rows come from its run or its solids: edit them in its own tab.</div>
      )}
    </div>
  );
}

/**
 * Some of one row's cells, a line each, for the card beside a table that shows only the columns with something in them (0149).
 * A column the table hasn't yet is given to it as it's first typed in.
 */
export function RowSettings({ t, row, columns, edit, suggest = {} }: { t: SetupTableView; row: number; columns: readonly string[]; edit: Pick<PathEdit, 'write'>; suggest?: Record<string, string[]> }) {
  const listId = useMemo(() => `setting-${Math.random().toString(36).slice(2)}`, []);
  const set = (column: string, value: string) => {
    const has = colIndex(t, column);
    const at = has >= 0 ? has : t.columns.length;
    void edit.write(t, (rows) => rows.map((r, k) => (k === row ? Array.from({ length: Math.max(r.length, at + 1) }, (_, j) => (j === at ? value : (r[j] ?? ''))) : r)), has >= 0 ? [] : [column]);
  };
  return (
    <div className="grid grid-cols-[5.5rem_1fr] items-center gap-x-2 gap-y-1" data-slot="row-settings" data-row={row}>
      {columns.map((c) => (
        <Fragment key={c}>
          <span className="text-muted-foreground">{c}</span>
          <span className="min-w-0">
            <SetupCell value={cellOf(t, row, c)} label={`${c} of row ${row + 1}`} placeholder="not set" list={suggest[c] ? listId + c : undefined} onCommit={(w) => set(c, w)} />
            {suggest[c] && (
              <datalist id={listId + c}>
                {suggest[c].map((w) => (
                  <option key={w} value={w} />
                ))}
              </datalist>
            )}
          </span>
        </Fragment>
      ))}
    </div>
  );
}

/** A cell of a setup table: typed in, kept when it's left or Enter is pressed, Esc puts it back. */
export function SetupCell({ value, label, numeric, placeholder, list, onCommit }: { value: string; label: string; numeric?: boolean; placeholder?: string; list?: string; onCommit: (value: string) => void }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  return (
    <CellInput
      value={text}
      onChange={setText}
      label={label}
      numeric={numeric}
      placeholder={placeholder}
      list={list}
      edited={text !== value}
      // What the box holds when it's left, not the last render's words: a paste or a quick Tab keeps the same.
      onBlur={(e) => {
        const w = e.currentTarget.value.trim();
        if (w !== value.trim()) onCommit(w);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') e.currentTarget.blur();
        if (e.key === 'Escape') setText(value);
      }}
    />
  );
}
