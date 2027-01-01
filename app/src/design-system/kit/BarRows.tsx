import type { ReactNode } from 'react';
import { cn } from 'cn';

const TONE = { better: 'bg-ok', worse: 'bg-destructive', over: 'bg-warning', '': 'bg-muted-foreground' };
const SAID = { better: 'text-ok', worse: 'text-destructive', over: 'text-warning', '': 'text-muted-foreground' };

export interface BarRow {
  name: string;
  /** What it's called, where that's more than its name. */
  label?: ReactNode;
  /** Its share of the longest, 0 to 1. */
  length: number;
  /** The figure at its end, as it's said and as it is. */
  words: string;
  value?: number | null;
  tone?: keyof typeof TONE;
  /** Its own colour, a product's or a unit's, in place of its tone's. */
  colour?: string;
}
/** A bar a thing (decision 0149): its name, its bar and its figure, a click on one picking it where there's an `onPick`. */
export function BarRows({ rows, slot, pick, onPick }: { rows: readonly BarRow[]; slot: string; pick?: string; onPick?: (name: string) => void }) {
  return (
    <div className="flex flex-col">
      {rows.map((r) => {
        const tone = r.tone ?? '';
        const its = {
          className: cn('grid grid-cols-[minmax(7rem,12rem)_minmax(0,1fr)_9rem] items-center gap-x-3 rounded px-1 py-1 text-left', onPick && 'outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring', r.name === pick && 'bg-selection'),
          'data-slot': slot,
          'data-name': r.name,
          'data-value': r.value ?? '',
          'data-tone': tone,
        };
        const inside = (
          <>
            <span className="truncate" title={r.name}>
              {r.label ?? r.name}
            </span>
            <span className={cn('h-3 min-w-0.5 rounded-r-[3px]', !r.colour && TONE[tone])} style={{ width: `${100 * r.length}%`, background: r.colour }} />
            <span className={cn('text-right tabular-nums', (tone || !r.colour) && SAID[tone])}>{r.words}</span>
          </>
        );
        return onPick ? (
          <button key={r.name} type="button" onClick={() => onPick(r.name)} {...its}>
            {inside}
          </button>
        ) : (
          <div key={r.name} {...its}>
            {inside}
          </div>
        );
      })}
    </div>
  );
}
