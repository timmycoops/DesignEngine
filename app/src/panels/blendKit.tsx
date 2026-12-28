/**
 * What the Blend page's parts share (decision 0135): its cards, boxes, swatches and table looks, and a setup part read
 * with the columns a blend may write on it.
 */
import type { ECharts, EChartsCoreOption } from 'echarts/core';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { BlendView, ScheduleSetupView, SetupTableView } from '@/bridge';
import { CellInput } from '@/design-system/kit';
import { cn } from 'cn';
import { type BlendColours, COLOURS_DARK, COLOURS_LIGHT, type Rows } from './blendSums';
import { fmt } from './format';
import { useChart } from './ScheduleResults';

export const PRODUCT_COLUMNS = ['product', 'rank', 'quality', 'at least', 'at most', 'efficiency', 'highest cut', 'least tonnes', 'most tonnes', 'note'];
export const PRICE_COLUMNS = ['product', 'from', 'price', 'quality', 'base', 'off per 1', 'note'];
export const FEED_COLUMNS = ['process', 'tonnes', 'raw', 'stone', 'stone qualities', 'clean', 'source', 'feed group', 'bypass', 'note'];
export const PLANT_COLUMNS = ['density', 'shortest campaign', 'most changes', 'products a wash', 'feed rate', 'calendar', 'rom moisture', 'product moisture', 'reject moisture', 'wash cost', 'note'];
export const STOCKPILE_COLUMNS = ['pile', 'kind', 'start', 'room', 'trains', 'note'];
export const alike = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
export const partOf = (view: ScheduleSetupView, part: string) => view.tables.find((t) => t.part === part) ?? null;
/** A table with the columns a blend may write on it, those it hasn't yet after its own as the write adds them. */
export const wide = (t: SetupTableView, columns: readonly string[]): Rows => ({
  columns: [...t.columns, ...columns.filter((c) => !t.columns.some((x) => alike(x.name, c))).map((name) => ({ name }))],
  rows: t.rows,
});

/** What `table.set_rows` takes to write a table's rows as `next` makes them, those columns with it; what it calculates is left out. */
export function rowsFor(t: SetupTableView, columns: readonly string[], next: (t: Rows) => string[][]) {
  const all = wide(t, columns).columns;
  const rows = next({ columns: all, rows: t.rows.map((r) => all.map((_, i) => r[i] ?? '')) });
  const own = all.map((_, i) => i).filter((i) => !t.columns[i]?.calculated);
  return { table: t.id, columns: own.map((i) => all[i].name), rows: rows.map((r) => own.map((i) => r[i] ?? '')) };
}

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
export function Box({ value, label, numeric = true, placeholder, list, onCommit }: { value: string; label: string; numeric?: boolean; placeholder?: string; list?: string; onCommit: (value: string) => void }) {
  const [text, setText] = useState(value);
  // Taken up as it's drawn, not after: an effect would undo what's typed as the box first shows.
  const [was, setWas] = useState(value);
  if (was !== value) {
    setWas(value);
    setText(value);
  }
  return (
    <CellInput
      value={text}
      onChange={setText}
      label={label}
      numeric={numeric}
      placeholder={placeholder}
      list={list}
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

/** Seconds since, counted on while it's shown. */
export function Seconds({ since }: { since: number }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  return <>{Math.max(0, Math.round((now - since) / 1000))} s</>;
}

export const escaped = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] as string);
/** A period chart's room at its left and right. */
export const LEFT = 52;
export const RIGHT = 10;

/** A chart a period along its foot: a click anywhere over a period picks it, the picked one under a band. */
export function PeriodChart({ blend, at, onPick, height, option, slot, left = LEFT, label = 'The blend by period; Table shows the same as rows' }: { blend: BlendView; at: number | null; onPick: (k: number) => void; height: number; option: (el: HTMLElement) => EChartsCoreOption; slot: string; left?: number; label?: string }) {
  const band = useRef<HTMLDivElement>(null);
  const now = useRef({ at, onPick, n: blend.periods.length });
  now.current = { at, onPick, n: blend.periods.length };
  const place = (c: ECharts) => {
    const b = band.current;
    if (!b) return;
    const width = (c.getWidth() - left - RIGHT) / Math.max(1, now.current.n);
    b.style.display = now.current.at === null ? 'none' : '';
    b.style.left = `${left + width * (now.current.at ?? 0)}px`;
    b.style.width = `${width}px`;
  };
  const { box, chart } = useChart((c) => {
    c.getZr().on('click', (e: { offsetX: number }) => {
      const width = (c.getWidth() - left - RIGHT) / Math.max(1, now.current.n);
      const k = Math.floor((e.offsetX - left) / width);
      if (k >= 0 && k < now.current.n) now.current.onPick(k);
    });
    c.on('finished', () => place(c));
  });
  useEffect(() => {
    if (!chart.current || !box.current) return;
    chart.current.resize();
    chart.current.setOption({ animation: false, ...option(box.current) }, { notMerge: true });
  }, [option, height]);
  useEffect(() => {
    if (chart.current) place(chart.current);
  }, [at, blend]);
  return (
    <div className="relative w-full cursor-pointer">
      <div ref={band} className="pointer-events-none absolute inset-y-0 rounded-sm bg-primary/15" data-slot="blend-band" />
      <div ref={box} className="relative w-full" style={{ height }} role="img" aria-label={label} data-slot={slot} data-periods={blend.periods.length} />
    </div>
  );
}
