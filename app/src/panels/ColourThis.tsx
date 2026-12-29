import { Palette } from 'lucide-react';
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import type { ColourBy, Material, Rgb } from '@/bridge';
import { IconButton, type MenuLine } from '@/design-system/kit';
import { cn } from 'cn';
import { onColourSide, pitInOwnColours, showOwnColours } from '@/workspace/colourSide';
import { useWorkspace } from '@/workspace/context';
import { sideNow } from '@/workspace/sideNow';
import { hexOf, legendField, legendFor, onLegend, placesBy } from './colourSums';

/** A name with no colour yet: its field's legend is still being asked. */
export const NOT_YET = '#94a3b8';

/**
 * The colours a field's legend has for names (decision 0140): the solids', on whatever else shows them, a digger, a chart's
 * bars or a group on the plan. The legend on show first, as that's what the solids are painted by, else asked of the engine;
 * asked again as the legend changes. Null for a name till its colour comes.
 */
export function useNameColours(field: string | null, words: readonly string[]): (word: string) => Rgb | null {
  const { colouring } = useWorkspace();
  const { now, held, names } = colouring;
  const asked = field === null || words.length === 0 ? '' : JSON.stringify([field, words]);
  const legend = asked && field !== null ? JSON.stringify(legendFor(held, field)) : '';
  const [got, setGot] = useState<{ asked: string; colours: Rgb[] }>({ asked: '', colours: [] });
  useEffect(() => {
    if (!asked || field === null) return;
    let live = true;
    names(field, words)
      .then((colours) => live && setGot((was) => (was.asked === asked && JSON.stringify(was.colours) === JSON.stringify(colours) ? was : { asked, colours })))
      .catch(() => {
        // Left as they were: asked again at the next change.
      });
    return () => {
      live = false;
    };
  }, [asked, legend]);
  return useMemo(() => {
    const each = new Map(got.asked === asked ? words.map((w, k) => [w.trim().toLowerCase(), got.colours[k]]) : []);
    return (word) => (field === null ? null : (onLegend(now, field, word) ?? each.get(word.trim().toLowerCase()) ?? null));
  }, [got, asked, now]);
}

/** Names' colours as a page has them, one list as long as they're the same. */
export function useNameFills(field: string | null, words: readonly string[]): string[] {
  const of = useNameColours(field, words);
  const all = words.map((w) => hexOf(of(w) ?? [0x94, 0xa3, 0xb8])).join();
  return useMemo(() => (all ? all.split(',') : []), [all]);
}

export interface ColourThis {
  /** Whether the solids are coloured by it now. */
  on: boolean;
  act: () => void;
  /** The line for a right-click menu. */
  line: MenuLine;
}

/** Colour solids by this, from where it's met; off again where they already are. On the Schedule side the pit shows them, and
 * while the run has the pit they aren't in sight, so it's asked for, not stopped. */
export function useColourThis(): (by: ColourBy, material?: Material | null) => ColourThis {
  const { colouring, summary } = useWorkspace();
  const own = useSyncExternalStore(onColourSide, pitInOwnColours);
  const none = (summary?.solid_layers.length ?? 0) === 0;
  return (by, material = null) => {
    const coloured = placesBy(colouring.held.rules ?? [], by).length > 0;
    const on = coloured && (own || sideNow() !== 'schedule');
    const act = () => {
      if (!on && sideNow() === 'schedule') showOwnColours(true);
      if (on || !coloured) void colouring.toggle(by, material);
    };
    return { on, act, line: { label: on ? 'Stop colouring solids by this' : 'Colour solids by this', act, off: none && 'No solids in the project yet', tip: 'The solids in the view, by its legend: the same colours as here' } };
  };
}

/** The palette beside something the solids can be coloured by. */
export function ColourThisButton({ by, material, name, className }: { by: ColourBy; material?: Material | null; name: string; className?: string }) {
  const { on, act } = useColourThis()(by, material);
  return (
    <IconButton label={on ? `Stop colouring the solids by ${name}` : `Colour the solids in the view by ${name}`} data-slot="colour-by" data-on={on} className={cn('size-5', on && 'text-primary', className)} onClick={act}>
      <Palette />
    </IconButton>
  );
}

/** The colour of a value's solids, beside it. */
export function ColourDot({ colour, className }: { colour: Rgb | null; className?: string }) {
  if (!colour) return null;
  return <span className={cn('mr-1 inline-block size-2 shrink-0 rounded-full align-middle', className)} style={{ background: hexOf(colour) }} data-slot="colour-dot" data-colour={hexOf(colour)} />;
}

/** What a table's columns say of the solids' colours: whether they're coloured by one, and a value's colour. */
export interface ColumnColours {
  on: (column: string) => boolean;
  /** `own`, the value is one leaf's: a number added up over several is no solid's, so it has no colour. */
  dot: (column: string, value: string | number | boolean | null, own: boolean) => Rgb | null;
}

/** A table's columns by the legends on show: its numbers where the solids are coloured by that column, its words wherever
 * their legend is on show. */
export function useColumnColours(byOf: (column: string) => ColourBy): ColumnColours {
  const { colouring } = useWorkspace();
  const { now, held } = colouring;
  const rules = held.rules ?? [];
  const placesOf = (column: string) => placesBy(rules, byOf(column));
  return {
    on: (column) => placesOf(column).length > 0,
    dot: (column, value, own) => {
      if (!now || value === null || typeof value === 'boolean') return null;
      if (typeof value === 'string') return onLegend(now, legendField(column), value);
      const each = own && placesOf(column).some((k) => {
        const by = rules[k].by;
        return by?.from !== 'field' || !by.block;
      });
      return each ? onLegend(now, legendField(column), value) : null;
    },
  };
}
