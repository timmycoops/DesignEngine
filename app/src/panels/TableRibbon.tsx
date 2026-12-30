import { type ReactNode, type RefObject, useLayoutEffect, useRef } from 'react';
import { cn } from 'cn';

/**
 * A table's ribbon (decision 0121, decision 3): four tabs, Home, Set up, Analyse and Share, each a row of groups with
 * their names under them, as the app's ribbon looks. What each group holds is the table's to say.
 */

export type RibbonTab = 'home' | 'setup' | 'analyse' | 'share';
const TABS: { id: RibbonTab; title: string; tip: string }[] = [
  { id: 'home', title: 'Home', tip: 'Run, how the table is shown, its nodes, and the node picked' },
  { id: 'setup', title: 'Set up', tip: 'Its levels, fields, parameters, dataflow and inputs, and a template' },
  { id: 'analyse', title: 'Analyse', tip: 'A pivot table and charts in the table’s place; saved views, ranges, checks, another table beside it, and reports' },
  { id: 'share', title: 'Share', tip: 'CSV, a copy of the table, and the library' },
];

/** A ribbon's tab: its id, its title and its tip. */
export interface RibbonTabOf<T extends string> {
  id: T;
  title: string;
  tip: string;
}

/**
 * A ribbon in the table's look: the table's four tabs, or `tabs` of its own (a schedule's Setup and Results), and
 * `after` the tabs (what a run said).
 */
export function TableRibbon<T extends string = RibbonTab>({ tab, onTab, children, tabs, label = "The table's ribbon", after }: { tab: T; onTab: (tab: T) => void; children: ReactNode; tabs?: readonly RibbonTabOf<T>[]; label?: string; after?: ReactNode }) {
  const row = useRibbonFit();
  const shown = tabs ?? (TABS as unknown as readonly RibbonTabOf<T>[]);
  return (
    <div className="shrink-0 border-b border-border bg-card" data-slot="table-ribbon" data-tab={tab}>
      <div className="flex h-7 items-stretch gap-0.5 px-2">
        <div role="tablist" aria-label={label} className="flex items-stretch">
          {shown.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={t.id === tab}
              data-ribbon-tab={t.id}
              title={t.tip}
              className={cn(
                'px-3 text-[0.8rem] transition-colors outline-none focus-visible:bg-muted/50',
                t.id === tab ? 'bg-background font-medium text-foreground shadow-[inset_0_2px_0_var(--primary)]' : 'text-muted-foreground hover:text-foreground',
              )}
              onClick={() => onTab(t.id)}
            >
              {t.title}
            </button>
          ))}
        </div>
        {after && <div className="ml-3 flex min-w-0 items-center">{after}</div>}
      </div>
      <div ref={row} role="tabpanel" className="ribbon-fit flex min-h-[4.75rem] items-stretch overflow-x-auto border-t border-border bg-background px-1" data-slot="table-ribbon-row">
        {children}
      </div>
    </div>
  );
}

/**
 * A ribbon's row kept inside the window: with no room for it all, first its spaces close up and the groups that fold
 * (the scenarios' New, Copy, Rename, Delete) drop their words, then every button does, its name on hover; past that the
 * words come back and it goes on to a second row. How tight is on the row's `data-tight` (none, 1, 2, 3), its styles in
 * app.css.
 */
export function useRibbonFit(): RefObject<HTMLDivElement | null> {
  const row = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = row.current;
    if (!el) return;
    const fit = () => {
      delete el.dataset.tight;
      for (const tight of ['1', '2', '3']) {
        if (el.scrollWidth <= el.clientWidth + 1) return;
        el.dataset.tight = tight;
      }
    };
    fit();
    // The window's width, and a page's own groups put in or taken out. The row's own box is no guide to the first: it
    // shrinks as the row tightens, so what holds it is watched.
    const size = new ResizeObserver(fit);
    if (el.parentElement) size.observe(el.parentElement);
    const inside = new MutationObserver(fit);
    inside.observe(el, { childList: true, subtree: true, characterData: true });
    return () => {
      size.disconnect();
      inside.disconnect();
    };
  }, []);
  return row;
}

/** A group of the ribbon: its controls in a row or two, its name under them; `folds` for buttons known by their icons, which lose their words first. */
export function RibbonGroup({ name, children, slot, className, folds = false }: { name: string; children: ReactNode; slot?: string; className?: string; folds?: boolean }) {
  return (
    <div role="group" aria-label={name} className="flex shrink-0 flex-col border-r border-border px-2 pt-1.5 last:border-r-0" data-slot={slot ?? 'ribbon-group'} data-group={name} data-folds={folds ? '' : undefined}>
      <div className={cn('flex flex-1 flex-col justify-center gap-1', className)}>{children}</div>
      <div className="pb-0.5 text-center text-[10px] text-muted-foreground">{name}</div>
    </div>
  );
}

/** A row inside a group. */
export function RibbonRow({ children }: { children: ReactNode }) {
  return <div className="flex items-center gap-1.5">{children}</div>;
}

/**
 * A ribbon button as the prototype has them (Tim, 8 December: "All the UI is still wrong"): its icon over its words,
 * pressed while what it opens is open. Every button of a group the same height, so the groups line up.
 */
export function RibbonButton({
  icon,
  children,
  onClick,
  pressed = false,
  primary = false,
  disabled = false,
  title,
  slot,
  badge,
}: {
  icon: ReactNode;
  children: ReactNode;
  onClick: () => void;
  pressed?: boolean;
  primary?: boolean;
  disabled?: boolean;
  title?: string;
  slot?: string;
  badge?: ReactNode;
}) {
  return (
    <button
      type="button"
      className={cn(
        'relative flex h-[3.5rem] min-w-[3rem] shrink-0 flex-col items-center justify-center gap-1 rounded-md border border-transparent px-1 text-[11px] leading-none whitespace-nowrap transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40 [&_svg]:size-5 [&_svg]:shrink-0',
        pressed ? 'border-primary/60 bg-primary/15 text-foreground' : 'text-foreground hover:bg-accent',
        primary && !pressed && 'text-primary [&_svg]:text-primary',
      )}
      aria-pressed={pressed}
      disabled={disabled}
      title={title}
      onClick={onClick}
      data-slot={slot}
      data-ribbon-button=""
    >
      {icon}
      {/* Long words wrap to a second line under the icon, as the prototype's "Show its solids" does. */}
      <span data-ribbon-words="" className="flex max-w-[4.25rem] items-center justify-center gap-0.5 text-center leading-[1.15] whitespace-normal">{children}</span>
      {badge && <span className="absolute top-0.5 right-0.5">{badge}</span>}
    </button>
  );
}
