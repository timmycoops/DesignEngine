import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { FilterInput } from '@/design-system/kit';
import { type Attributes, whenText } from '@/filters';
import { cn } from 'cn';
import { rangeOf, rangeWords } from './parametersGrid';

/**
 * A row's range (decision 0157): read in words with how many blocks it's for, and typed in the filter box when it's
 * clicked, its table's own words and saved ranges offered. Enter or a press elsewhere closes the box; a range that
 * doesn't read keeps it open, saying why.
 */
export function ParameterRange({
  value,
  label,
  count,
  counted,
  rows,
  edited,
  why,
  start = false,
  cell,
  onOpen,
  onChange,
  onEnter,
}: {
  value: string;
  label: string;
  /** Blocks it's for; null where that can't be counted. */
  count: number | null;
  counted: string;
  /** What the box suggests from. */
  rows: Attributes[];
  edited: boolean;
  why: string | null;
  /** Opens with its box ready to type in: a row just added. */
  start?: boolean;
  cell: string;
  onOpen: () => void;
  onChange: (range: string) => void;
  onEnter: (up: boolean) => void;
}) {
  const [typing, setTyping] = useState(start);
  const box = useRef<HTMLDivElement>(null);
  const input = () => box.current?.querySelector('input') ?? null;
  const reads = () => input()?.getAttribute('aria-invalid') !== 'true';
  useEffect(() => {
    if (!typing) return;
    onOpen();
    input()?.focus();
    const page = box.current?.ownerDocument ?? document;
    const press = (e: PointerEvent) => {
      const at = e.target as Element | null;
      if (!at || box.current?.contains(at) || at.closest?.('[data-slot="filter-menu"], [data-slot="filter-values-of"], [data-slot="filter-suggestions"]')) return;
      if (reads()) setTyping(false);
    };
    page.addEventListener('pointerdown', press, true);
    return () => page.removeEventListener('pointerdown', press, true);
  }, [typing]);

  if (!typing)
    return (
      <button
        type="button"
        data-slot="parameter-range"
        data-cell={cell}
        data-range={value}
        aria-label={label}
        className={cn('block w-full min-w-0 rounded-sm border border-transparent px-1.5 py-0.5 text-left hover:border-input', why && 'border-destructive ring-1 ring-destructive/40')}
        title={why ?? `${value || 'Every block'}. Click to change what this row is for`}
        onClick={() => setTyping(true)}
        onKeyDown={(e) => {
          if (e.key !== 'F2') return;
          e.preventDefault();
          setTyping(true);
        }}
      >
        <span className={cn('block truncate', edited && 'text-edited')}>{rangeWords(value)}</span>
        {count !== null && (
          <span className={cn('block text-muted-foreground tabular-nums', count === 0 && 'text-warning')} data-slot="parameter-blocks">
            {count === 0 ? `no ${counted}s` : `${count.toLocaleString('en-AU')} ${counted}${count === 1 ? '' : 's'}`}
          </span>
        )}
      </button>
    );
  const read = rangeOf(value);
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    // Esc closes the suggestions first, as the box does, then the box itself: the range stays as it is.
    if (e.key === 'Escape' && input()?.getAttribute('aria-expanded') !== 'true') {
      e.preventDefault();
      e.stopPropagation();
      setTyping(false);
    }
  };
  return (
    <div
      ref={box}
      onKeyDownCapture={keys}
      onKeyDown={(e) => {
        if (e.defaultPrevented || e.ctrlKey || e.metaKey || (e.key !== 'Enter' && e.key !== 'Tab') || !reads()) return;
        setTyping(false);
        if (e.key === 'Enter') {
          e.preventDefault();
          onEnter(e.shiftKey);
        }
      }}
    >
      <FilterInput rows={rows} value={'when' in read ? read.when : {}} onChange={(when) => onChange(whenText(when))} label={label} className="w-full" />
    </div>
  );
}
