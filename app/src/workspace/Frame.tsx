import { type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { ChevronDown, Ellipsis } from 'lucide-react';
import { cn } from 'cn';
import { fitted } from './frameFit';

/**
 * The one frame (decision 0144): two bars, 40 px each, the same on Design, Tables and Schedule. The first holds the
 * project and the side switch, then the side's groups, then how things stand and Run, then Find a command; the second is
 * one row of the group's tools. The ribbon draws the bars; what's in front on a side puts its own parts into them with
 * `FrameTop`, so its state stays with it. In a window of its own (the Tables side popped out) or in a dock (the Reserves
 * table on Design) the same parts draw as two bars of its own.
 */
let host: HTMLElement | null = null;
const listeners = new Set<() => void>();
const hostNow = () => host;
const onHost = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};
/** The ribbon's place for a side's parts. */
export function setFrameHost(at: HTMLElement | null): void {
  if (at === host) return;
  host = at;
  for (const listener of listeners) listener();
}

/** A side's parts in the frame: in the ribbon's bars, or with `inline` two bars where it stands. `slot` and `data` mark them for a check to find. */
export function FrameTop({ inline = false, slot, data = {}, children }: { inline?: boolean; slot: string; data?: Record<string, string>; children: ReactNode }) {
  const at = useSyncExternalStore(onHost, hostNow);
  const marks = Object.fromEntries(Object.entries(data).map(([k, v]) => [`data-${k}`, v]));
  if (inline)
    return (
      <div className="side-frame shrink-0 border-b border-border" data-slot={slot} data-inline="yes" {...marks}>
        {children}
      </div>
    );
  return at
    ? createPortal(
        <div className="contents text-xs" data-slot={slot} {...marks}>
          {children}
        </div>,
        at,
      )
    : null;
}

let foot: HTMLElement | null = null;
const footNow = () => foot;
export function setFootHost(at: HTMLElement | null): void {
  if (at === foot) return;
  foot = at;
  for (const listener of listeners) listener();
}

/** What a side's run, save or edit said, in the app's foot (decision 0144); with `inline` where it stands, for a window or dock of its own. */
export function FrameSaid({ inline = false, slot, data = {}, children }: { inline?: boolean; slot: string; data?: Record<string, string>; children: ReactNode }) {
  const at = useSyncExternalStore(onHost, footNow);
  if (inline) return <>{children}</>;
  const marks = Object.fromEntries(Object.entries(data).map(([k, v]) => [`data-${k}`, v]));
  return at
    ? createPortal(
        <span data-slot={slot} {...marks}>
          {children}
        </span>,
        at,
      )
    : null;
}

/**
 * The foot's line (decision 0144): what the side in front said, then what the app did last, cut to a line; a click opens
 * the whole of it over the foot, and another, Esc or a click elsewhere closes it. An error of the app's comes first.
 */
export function FootLine({ status }: { status: { text: string; error?: boolean } }) {
  const box = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      setOpen(false);
    };
    document.addEventListener('mousedown', away);
    document.addEventListener('keydown', esc, true);
    return () => {
      document.removeEventListener('mousedown', away);
      document.removeEventListener('keydown', esc, true);
    };
  }, [open]);
  return (
    <div ref={box} className="relative h-4 min-w-0 flex-1">
      <div
        role="button"
        tabIndex={0}
        aria-expanded={open}
        title={open ? undefined : 'Click for the whole of it'}
        className={cn(
          'flex cursor-pointer gap-x-3 outline-none focus-visible:ring-1 focus-visible:ring-ring',
          open ? 'absolute bottom-[-4px] left-[-8px] z-50 max-h-[50vh] max-w-[60rem] flex-col gap-y-1 overflow-auto rounded-md border border-border bg-popover px-2 py-1.5 whitespace-pre-line select-text' : 'h-4 overflow-hidden whitespace-nowrap',
        )}
        onClick={() => window.getSelection()?.isCollapsed !== false && setOpen((o) => !o)}
        onKeyDown={(e) => {
          if (e.key !== 'Enter' && e.key !== ' ') return;
          e.preventDefault();
          setOpen((o) => !o);
        }}
        data-slot="foot-line"
        data-open={open ? 'yes' : 'no'}
      >
        <span ref={setFootHost} className={cn('empty:hidden', status.error && 'order-2', !open && 'min-w-0 shrink-0 max-w-full truncate')} data-slot="foot-said" />
        <span className={cn(status.error ? 'text-destructive' : 'text-muted-foreground', !open && 'min-w-0 truncate')} data-slot="foot-status">
          {status.text}
        </span>
      </div>
    </div>
  );
}

/** A group of the frame's first bar: its id, its title, its tip, and how many on it are to fix. */
export interface FrameGroup<T extends string> {
  id: T;
  title: string;
  tip?: string;
  toFix?: string;
}

/** The side's groups along the first bar; the one open is underlined, and its tools are the row under it. `mark` names the attribute a check finds each by. */
export function FrameGroups<T extends string>({ groups, on, onPick, label, mark }: { groups: readonly FrameGroup<T>[]; on: T | null; onPick: (id: T) => void; label: string; mark: string }) {
  return (
    <div role="tablist" aria-label={label} className="frame-groups flex min-w-0 items-stretch overflow-hidden pl-2">
      {groups.map((g) => (
        <button
          key={g.id}
          type="button"
          role="tab"
          aria-selected={g.id === on}
          title={g.tip}
          className={cn(
            'shrink-0 px-3 text-[0.8rem] whitespace-nowrap transition-colors outline-none focus-visible:bg-muted/50',
            g.id === on ? 'font-semibold text-foreground shadow-[inset_0_-2px_0_var(--primary)]' : 'text-muted-foreground hover:bg-accent hover:text-foreground',
          )}
          onClick={() => onPick(g.id)}
          {...{ [mark]: g.id }}
        >
          {g.title}
          {g.toFix && (
            <span className="ml-1.5 rounded-full bg-destructive px-1.5 text-[10px] leading-4 font-semibold text-white" data-slot="group-to-fix">
              {g.toFix}
            </span>
          )}
        </button>
      ))}
    </div>
  );
}

/** How things stand and Run, at the first bar's right. */
export function FrameRight({ children }: { children: ReactNode }) {
  return <div className="frame-right flex shrink-0 items-center gap-2 px-2">{children}</div>;
}

/** Run, the one filled button of the frame, at its right on every side that has one. */
export function FrameRun({ children, onClick, disabled = false, title, slot }: { children: ReactNode; onClick: () => void; disabled?: boolean; title: string; slot: string }) {
  return (
    <button
      type="button"
      className="h-7 rounded-md bg-primary px-3.5 text-[0.8rem] font-semibold text-primary-foreground outline-none hover:bg-primary/90 focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40"
      disabled={disabled}
      title={title}
      onClick={onClick}
      data-slot={slot}
    >
      {children}
    </button>
  );
}

/** The second bar. `start` is held at its left whatever folds (a table's name), `end` at its right. */
export function FrameTools({ children, start, end, slot = 'frame-tools', data = {} }: { children: ReactNode; start?: ReactNode; end?: ReactNode; slot?: string; data?: Record<string, string> }) {
  return (
    <div className="frame-tools flex min-w-0 items-center border-t border-border bg-background px-2" data-slot={slot} {...Object.fromEntries(Object.entries(data).map(([k, v]) => [`data-${k}`, v]))}>
      {start && <div className="mr-1 flex shrink-0 items-center gap-1 border-r border-border pr-2">{start}</div>}
      <FoldingRow>{children}</FoldingRow>
      {end && <div className="ml-auto flex shrink-0 items-center gap-1 pl-2">{end}</div>}
    </div>
  );
}

/** The room More takes at a row's end (CSS px). */
const MORE_ROOM = 84;

/**
 * One row of groups (`RibbonGroup`) that never scrolls, wraps or clips: from the first group with no room on, they fold
 * into More, a panel under the row with each group under its name. A group stays where it is in the page either way
 * (`data-over`, its look in app.css), so a page's own groups, put in through a portal, fold like any other.
 */
export function FoldingRow({ children }: { children: ReactNode }) {
  const row = useRef<HTMLDivElement>(null);
  const [over, setOver] = useState(0);
  const [lit, setLit] = useState(false);
  const [open, setOpen] = useState(false);

  const fit = useCallback(() => {
    const el = row.current;
    if (!el) return;
    const groups = [...el.querySelectorAll<HTMLElement>('[data-group]')];
    for (const g of groups) {
      delete g.dataset.over;
      g.style.top = '';
    }
    const count = fitted(groups.map((g) => g.getBoundingClientRect().width), el.clientWidth, MORE_ROOM);
    const folded = groups.slice(count);
    for (const g of folded) g.dataset.over = '';
    setOver(folded.length);
    setLit(folded.some((g) => g.querySelector('[aria-pressed="true"]')));
  }, []);

  useLayoutEffect(() => {
    const el = row.current;
    if (!el) return;
    fit();
    const size = new ResizeObserver(fit);
    size.observe(el);
    const inside = new MutationObserver(fit);
    inside.observe(el, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['aria-pressed'] });
    return () => {
      size.disconnect();
      inside.disconnect();
    };
  }, [fit]);

  // The groups in More stand one under another, each as tall as it is.
  useLayoutEffect(() => {
    const el = row.current;
    if (!el || !open) return;
    const stack = () => {
      let top = el.offsetHeight + 4;
      const inIt = [...el.querySelectorAll<HTMLElement>('[data-group][data-over]')];
      for (const g of inIt) {
        g.toggleAttribute('data-last', g === inIt.at(-1));
        g.style.top = `${top}px`;
        top += g.offsetHeight;
        size.observe(g);
      }
    };
    // A group that takes another line once its width is settled moves those under it down.
    const size = new ResizeObserver(() => stack());
    stack();
    const inside = new MutationObserver(stack);
    inside.observe(el, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['aria-pressed', 'data-over'] });
    return () => {
      size.disconnect();
      inside.disconnect();
    };
  }, [open, over]);

  // A click elsewhere or Esc closes it, and so does a button in it, as a menu's item would; a tick or a box leaves it open.
  useEffect(() => {
    const el = row.current;
    if (!open || !el) return;
    const page = el.ownerDocument;
    const more = () => el.parentElement?.querySelector('[data-slot="frame-more"]');
    const away = (e: MouseEvent) => {
      const at = e.target as Element;
      if (at.closest('[data-group][data-over]') && el.contains(at)) return;
      // A list or menu opened from a group in it is drawn at the page's end.
      if (more()?.contains(at) || at.closest('[role="menu"], [role="listbox"], [data-radix-popper-content-wrapper]')) return;
      setOpen(false);
    };
    const done = (e: MouseEvent) => {
      const button = (e.target as Element).closest('[data-ribbon-button]');
      if (button?.closest('[data-over]') && !button.hasAttribute('aria-haspopup')) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || page.querySelector('[role="menu"], [role="listbox"]')) return;
      e.preventDefault();
      e.stopPropagation();
      setOpen(false);
    };
    page.addEventListener('mousedown', away, true);
    el.addEventListener('click', done);
    page.addEventListener('keydown', esc, true);
    return () => {
      page.removeEventListener('mousedown', away, true);
      el.removeEventListener('click', done);
      page.removeEventListener('keydown', esc, true);
    };
  }, [open]);
  useEffect(() => {
    if (over === 0) setOpen(false);
  }, [over]);

  return (
    <div className="relative flex min-w-0 flex-1 items-center">
      <div ref={row} className="folding-row flex h-8 min-w-0 flex-1 items-center" data-slot="folding-row" data-open={open ? '' : undefined} data-folded={over}>
        {children}
      </div>
      {over > 0 && (
        <button
          type="button"
          className={cn('absolute right-0 inline-flex h-7 items-center gap-1 rounded-md px-2 text-[0.8rem] outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring [&_svg]:size-4', (open || lit) && 'bg-selection text-primary')}
          aria-expanded={open}
          title={lit ? 'One of these is on; the groups that don’t fit the row' : 'The groups that don’t fit the row'}
          onClick={() => setOpen((o) => !o)}
          data-slot="frame-more"
        >
          <Ellipsis /> More <ChevronDown className="size-3! text-muted-foreground" />
        </button>
      )}
    </div>
  );
}
