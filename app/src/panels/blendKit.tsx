/**
 * What the Blend page's parts share (decision 0135): its cards, boxes, swatches and table looks, and a setup part read
 * with the columns a blend may write on it.
 */
import { type ReactNode, useEffect, useState } from 'react';
import type { ScheduleSetupView, SetupTableView } from '@/bridge';
import { CellInput } from '@/design-system/kit';
import { cn } from 'cn';
import { type BlendColours, COLOURS_DARK, COLOURS_LIGHT, type Rows } from './blendSums';
import { fmt } from './format';

export const PRODUCT_COLUMNS = ['product', 'rank', 'quality', 'at least', 'at most', 'efficiency', 'highest cut', 'note'];
export const FEED_COLUMNS = ['process', 'tonnes', 'raw', 'stone', 'stone qualities', 'clean', 'source', 'feed group', 'bypass', 'note'];
export const PLANT_COLUMNS = ['density', 'shortest campaign', 'most changes', 'products a wash', 'note'];
export const alike = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
export const partOf = (view: ScheduleSetupView, part: string) => view.tables.find((t) => t.part === part) ?? null;
/** A table with the columns a blend may write on it, those it hasn't yet after its own as the write adds them. */
export const wide = (t: SetupTableView, columns: readonly string[]): Rows => ({
  columns: [...t.columns, ...columns.filter((c) => !t.columns.some((x) => alike(x.name, c))).map((name) => ({ name }))],
  rows: t.rows,
});

export function BlendCard({ title, small, slot, children, flush = false }: { title: ReactNode; small?: ReactNode; slot: string; children: ReactNode; flush?: boolean }) {
  return (
    <section className="min-w-0 rounded-md border border-border" data-slot={slot}>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-border px-3 py-2 font-semibold">
        {title}
        {small && <span className="font-normal text-muted-foreground">{small}</span>}
      </div>
      <div className={flush ? 'overflow-x-auto' : 'p-3'}>{children}</div>
    </section>
  );
}

export const Swatch = ({ colour }: { colour: string }) => <i className="mr-1.5 inline-block size-2.5 rounded-sm align-[-1px]" style={{ background: colour }} />;
const PILLS = { ok: 'bg-ok/15 text-ok', hold: 'bg-warning/15 font-semibold text-warning', plain: 'bg-muted text-muted-foreground' };
export const Pill = ({ tone, children }: { tone: keyof typeof PILLS; children: ReactNode }) => (
  <span className={cn('justify-self-start rounded-full px-2 py-px text-[11px] whitespace-nowrap', PILLS[tone])} data-tone={tone}>
    {children}
  </span>
);
/** A box kept when it's left or Enter is pressed; Esc puts it back. */
export function Box({ value, label, numeric = true, placeholder, onCommit }: { value: string; label: string; numeric?: boolean; placeholder?: string; onCommit: (value: string) => void }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  return (
    <CellInput
      value={text}
      onChange={setText}
      label={label}
      numeric={numeric}
      placeholder={placeholder}
      className="border-input"
      edited={text !== value}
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

/** The colours for the page's look, light or dark. */
export function useColours(): [(el: HTMLElement | null) => void, BlendColours] {
  const [dark, setDark] = useState(false);
  return [(el) => el && setDark(!!el.closest('.dark')), dark ? COLOURS_DARK : COLOURS_LIGHT];
}

export const tonnes = (t: number) => (t > 0.5 ? fmt(t) : '–');
export const TH = 'px-2 py-1.5 text-left font-medium whitespace-nowrap text-muted-foreground';
export const THN = `${TH} text-right`;
export const TD = 'px-2 py-1 whitespace-nowrap';
export const TDN = `${TD} text-right tabular-nums`;
/** A row picked with the keyboard as with a click. */
export const picks = (act: () => void) => ({ tabIndex: 0, onClick: act, onKeyDown: (e: React.KeyboardEvent) => e.key === 'Enter' && e.target === e.currentTarget && act() });

export const escaped = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] as string);
/** A period chart's room at its left and right. */
export const LEFT = 52;
export const RIGHT = 10;
