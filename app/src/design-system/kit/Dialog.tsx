import { Dialog as DialogPrimitive } from 'radix-ui';
import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from 'cn';
import { IconButton } from './badges';

/**
 * A dialog over the app, in one frame for all of them (Two sides plan, workstream 6): its title, a line of what it's
 * for, what it shows, and its buttons at the foot, the one that goes on last, with `aside` before them (what's picked). Esc or a click outside closes it as its
 * way out does.
 */
export function KitDialog({ open, onClose, title, line, children, foot, aside, width = 640, tools }: { open: boolean; onClose: () => void; title: ReactNode; line?: ReactNode; children: ReactNode; foot: ReactNode; aside?: ReactNode; width?: number; tools?: ReactNode }) {
  return (
    <DialogPrimitive.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Overlay className="fixed inset-0 z-50 bg-black/50" />
        <DialogPrimitive.Content
          data-slot="kit-dialog"
          className="fixed top-1/2 left-1/2 z-50 flex max-h-[85vh] -translate-x-1/2 -translate-y-1/2 flex-col gap-3 rounded-lg border bg-card p-4 text-sm shadow-lg"
          style={{ width: `min(${width}px, 92vw)` }}
          {...(line ? {} : { 'aria-describedby': undefined })}
        >
          <div>
            <DialogPrimitive.Title className="font-semibold">{title}</DialogPrimitive.Title>
            {line && <DialogPrimitive.Description className="text-xs text-muted-foreground">{line}</DialogPrimitive.Description>}
          </div>
          {tools && <div className="flex flex-wrap items-center gap-1.5 text-xs">{tools}</div>}
          {children}
          <div className="flex items-center justify-between gap-2">
            <span className="min-w-0 text-xs text-muted-foreground">{aside}</span>
            <span className="flex gap-2">{foot}</span>
          </div>
        </DialogPrimitive.Content>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  );
}

/**
 * A dialog's frame docked beside what it sets up rather than in front of it (Table screen plan, decision 7): the same
 * title, line, contents and foot as `KitDialog`, a close in its corner, and `tools` beside its title. It takes
 * `KitDialog`'s props, so a dialog's contents show in either; `open` and `width` are its column's to say.
 */
export function KitSheet({ onClose, title, line, children, foot, aside, tools }: { open?: boolean; onClose: () => void; title: ReactNode; line?: ReactNode; children: ReactNode; foot?: ReactNode; aside?: ReactNode; width?: number; tools?: ReactNode }) {
  return (
    <section data-slot="kit-sheet" className="flex h-full min-h-0 flex-col gap-2 p-3 text-sm">
      <div className="flex items-start gap-2">
        <div className="min-w-0 flex-1">
          <h2 className="font-semibold">{title}</h2>
          {line && <p className="text-xs text-muted-foreground">{line}</p>}
        </div>
        <IconButton label="Close" onClick={onClose} data-slot="kit-sheet-close">
          <X className="size-3.5" />
        </IconButton>
      </div>
      {tools && <div className="flex flex-wrap items-center gap-1.5 text-xs">{tools}</div>}
      {children}
      {(foot || aside) && (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="min-w-0 text-xs text-muted-foreground">{aside}</span>
          <span className="flex flex-wrap gap-2">{foot}</span>
        </div>
      )}
    </section>
  );
}

/** A dialog's list, scrolling inside it when long. */
export function DialogList({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn('min-h-0 flex-1 overflow-auto rounded border text-xs', className)}>{children}</div>;
}
