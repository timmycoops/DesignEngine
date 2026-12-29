import { type CSSProperties, type ReactNode, type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { cn } from 'cn';
import { MENU_SURFACE } from './Select';

/** Space kept to the window's edges. */
const EDGE = 8;

/**
 * A card that opens under a button and stays open while it's worked in: drawn on the page as the menus are, over the docks,
 * within the window. A press outside it closes it, or Esc once nothing in it takes the press (decision 0080); a list or a
 * menu opened from it is part of it.
 */
export function DropCard({ anchor, onClose, label, slot, className, children }: { anchor: RefObject<HTMLElement | null>; onClose: () => void; label: string; slot?: string; className?: string; children: ReactNode }) {
  const card = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<CSSProperties>({ visibility: 'hidden' });
  const page = anchor.current?.ownerDocument ?? document;
  useLayoutEffect(() => {
    const win = page.defaultView ?? window;
    const place = () => {
      const r = anchor.current?.getBoundingClientRect();
      if (!r || !card.current) return;
      const left = Math.max(EDGE, Math.min(r.left, win.innerWidth - card.current.offsetWidth - EDGE));
      setAt({ left, top: r.bottom + 6, maxHeight: Math.max(160, win.innerHeight - r.bottom - 6 - EDGE) });
    };
    place();
    win.addEventListener('resize', place);
    return () => win.removeEventListener('resize', place);
  }, [anchor, page]);
  useEffect(() => {
    const press = (e: PointerEvent) => {
      const on = e.target instanceof (page.defaultView ?? window).Element ? e.target : null;
      if (!on || card.current?.contains(on) || anchor.current?.contains(on) || on.closest('[data-slot="select-menu"], [role="menu"]')) return;
      onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented) return;
      // The press is the card's: it doesn't also let go of a tool or what's picked.
      e.preventDefault();
      e.stopPropagation();
      onClose();
    };
    page.addEventListener('pointerdown', press, true);
    page.addEventListener('keydown', key);
    return () => {
      page.removeEventListener('pointerdown', press, true);
      page.removeEventListener('keydown', key);
    };
  }, [anchor, page, onClose]);
  return createPortal(
    <div ref={card} role="dialog" aria-label={label} data-slot={slot} className={cn(MENU_SURFACE, 'fixed z-40 flex flex-col overflow-hidden', className)} style={at}>
      {children}
    </div>,
    page.body,
  );
}
