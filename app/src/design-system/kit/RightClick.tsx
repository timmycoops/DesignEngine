import { type MouseEvent, type ReactElement, useRef, useState } from 'react';
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuSeparator, ContextMenuSub, ContextMenuSubContent, ContextMenuSubTrigger, ContextMenuTrigger } from '@/design-system/ui/context-menu';

/**
 * One line of a right-click menu (decision 0121, decision 8): what it does, or why it can't now (shown greyed with that
 * as its tip), a few lines under one, or a rule between.
 */
export type MenuLine = { label: string; act: () => void; tip?: string; off?: string | false } | { label: string; lines: MenuLine[] } | 'line';

/** What was right-clicked, named for its menu's head, and its lines. */
export interface Menu {
  kind: string;
  title: string;
  lines: MenuLine[];
}

/**
 * A right-click menu over a whole area, the menu made for what's under the pointer (`menuFor`, from the element's data),
 * so a table of thousands of cells has one. The menu key or Shift+F10 opens it on what has the focus; arrows walk it,
 * Enter does a line, Esc closes it and the focus goes back where it was. Nothing to say there: no menu, the browser's own
 * left out too.
 */
export function RightClickMenu({ menuFor, children }: { menuFor: (target: HTMLElement) => Menu | null; children: ReactElement }) {
  const [menu, setMenu] = useState<Menu | null>(null);
  const was = useRef<HTMLElement | null>(null);
  const opening = (e: MouseEvent) => {
    const target = e.target as HTMLElement;
    const m = menuFor(target);
    if (!m) return e.preventDefault();
    // From the keyboard, with no pointer: opened again at what has the focus, its bottom left.
    if (e.clientX === 0 && e.clientY === 0) {
      e.preventDefault();
      const at = target.getBoundingClientRect();
      if (at.width > 0 || at.height > 0) setTimeout(() => target.dispatchEvent(new globalThis.MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: at.left + 8, clientY: at.bottom })));
      return;
    }
    was.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setMenu(m);
  };
  return (
    <ContextMenu modal={false}>
      <ContextMenuTrigger asChild onContextMenu={opening}>
        {children}
      </ContextMenuTrigger>
      <ContextMenuContent
        className="max-w-80"
        data-slot="right-click-menu"
        data-menu={menu?.kind}
        onCloseAutoFocus={(e) => {
          e.preventDefault();
          if (was.current?.isConnected) was.current.focus();
        }}
      >
        {menu && (
          <>
            <div className="truncate px-2 py-1 text-xs font-semibold text-muted-foreground" data-slot="right-click-title">
              {menu.title}
            </div>
            {menu.lines.map((line, k) => lineOf(line, k))}
          </>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
}

function lineOf(line: MenuLine, k: number): ReactElement {
  if (line === 'line') return <ContextMenuSeparator key={`line${k}`} />;
  if ('lines' in line)
    return (
      <ContextMenuSub key={line.label}>
        <ContextMenuSubTrigger className="text-xs" data-slot="right-click-more" data-line={line.label}>
          {line.label}
        </ContextMenuSubTrigger>
        <ContextMenuSubContent>{line.lines.map((l, j) => lineOf(l, j))}</ContextMenuSubContent>
      </ContextMenuSub>
    );
  return (
    <ContextMenuItem key={line.label} className="text-xs" disabled={!!line.off} title={line.off || line.tip} onSelect={line.act} data-slot="right-click-line" data-line={line.label}>
      {line.label}
    </ContextMenuItem>
  );
}
