import type { ReactNode } from 'react';
import { cn } from 'cn';
import type { FrameGroup } from '@/workspace/Frame';

/**
 * What the frame's row is made of on Tables and Schedule (decision 0144): groups of buttons and boxes in one line, as
 * Design's tools are. A table's four groups on the bar above it are Home, Set up, Analyse and Share (0121).
 */

export type RibbonTab = 'home' | 'setup' | 'analyse' | 'share';
export const TABLE_GROUPS: readonly FrameGroup<RibbonTab>[] = [
  { id: 'home', title: 'Home', tip: 'How the table is shown, its filter, its nodes, and the node picked' },
  { id: 'setup', title: 'Set up', tip: 'Its levels, fields, parameters, dataflow and inputs, and a template' },
  { id: 'analyse', title: 'Analyse', tip: 'A pivot table and charts in the table’s place; saved views, ranges, checks, another table beside it, and reports' },
  { id: 'share', title: 'Share', tip: 'CSV, a copy of the table, and the library' },
];

/** A group of the row: its controls in a line, a rule after it; its name is said to a screen reader, and shown over it in More. */
export function RibbonGroup({ name, children, slot, className }: { name: string; children: ReactNode; slot?: string; className?: string }) {
  return (
    <div role="group" aria-label={name} className="flex shrink-0 items-center border-r border-border px-1.5 first:pl-0 last:border-r-0" data-slot={slot ?? 'ribbon-group'} data-group={name}>
      <div className="hidden text-[11px] text-muted-foreground" data-group-name="">
        {name}
      </div>
      <div className={cn('flex items-center gap-1.5', className)} data-group-body="">
        {children}
      </div>
    </div>
  );
}

/** Controls of a group kept together. */
export function RibbonRow({ children }: { children: ReactNode }) {
  return <div className="flex items-center gap-2">{children}</div>;
}

/** A button of the row, as Design's tools are drawn: its icon, then its words, lit while what it opens is open. */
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
        'inline-flex h-7 shrink-0 items-center gap-1 rounded-md px-2 text-[0.8rem] whitespace-nowrap transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40 [&_svg]:size-4 [&_svg]:shrink-0',
        pressed ? 'bg-selection text-primary' : 'text-foreground hover:bg-accent',
        primary && !pressed && 'font-medium text-primary',
      )}
      aria-pressed={pressed}
      disabled={disabled}
      title={title}
      onClick={onClick}
      data-slot={slot}
      data-ribbon-button=""
    >
      {icon}
      <span data-ribbon-words="" className="flex items-center gap-1">
        {children}
      </span>
      {badge}
    </button>
  );
}
