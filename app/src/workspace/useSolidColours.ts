import { type RefObject, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  type ColourBy,
  type ColourLook,
  type ColourRule,
  type Colours,
  type FieldLegend,
  type HiddenRow,
  type Material,
  nameColours,
  type ProjectSummary,
  type Rgb,
  setColouring,
  setColourLooks,
  setHiddenRows,
  setLegend,
  showColourLook,
  solidColours,
  type SolidColours,
} from '../bridge';
import { firstRow, letGo, placesBy, startBy } from '../panels/colourSums';
import { numbered } from '../panels/format';
import type { SceneSync, SolidPaint } from '../viewport/sceneSync';

/** What the solids are coloured by (decision 0140): the colouring as it stands, the legends it gives, and every way to change it. */
export interface SolidColouring {
  /** The lines, rows hidden, legends and looks, each word met with its colour. */
  held: Colours;
  /** The legends on show; null while every solid is its layer's colour. */
  now: SolidColours | null;
  setRules: (rules: ColourRule[]) => Promise<void>;
  setLegend: (legend: FieldLegend) => Promise<void>;
  setHidden: (hidden: HiddenRow[]) => Promise<void>;
  setLooks: (looks: ColourLook[]) => Promise<void>;
  showLook: (name: string) => Promise<void>;
  /** Colours by something from where it's met, a legend set for it first; back to the layers' colours where it already was. */
  toggle: (by: ColourBy, material?: Material | null, legend?: FieldLegend) => Promise<void>;
  /** The colours a field's legend has for names, asked of the engine; a name met first here keeps what it's given. */
  names: (field: string, words: readonly string[]) => Promise<Rgb[]>;
  /** Has a look's colours ready for pictures in it, `without` the solids they leave out, nothing on show changed; null when they're taken. */
  pictureLook: (look: SolidColours | null, without?: readonly string[]) => void;
  /** Fades all but one legend row's solids, by its place through every legend in turn; null, none. */
  light: (row: number | null) => void;
}

const paintOf = (c: SolidColours): SolidPaint => ({ ids: c.ids, row: c.row, colours: c.legends.flatMap((l) => l.rows.map((r) => r.colour)) });

/**
 * Keeps the solids' colours on show in line with the project: asked for again as an object, a layer or the colouring
 * changes, one ask at a time and the latest painted. A table run again or a schedule run recolours with nobody asking.
 * While a run plays the solids are painted plain, so the play's own colours are the only ones in sight.
 */
export function useSolidColours(
  summary: ProjectSummary | null,
  playing: boolean,
  sync: RefObject<SceneSync | null>,
  show: (next: ProjectSummary) => unknown,
  attempt: (work: () => Promise<void>) => Promise<void>,
  say: (status: { text: string; error?: boolean }) => void,
): SolidColouring {
  const [held, setHeld] = useState<Colours>({});
  const [now, setNow] = useState<SolidColours | null>(null);
  const heldNow = useRef<Colours>({});
  const hold = (colours: Colours) => {
    heldNow.current = colours;
    setHeld(colours);
  };
  // Counts the project's changes, so a reply worked out before the last of them isn't put over it.
  const changes = useRef(0);
  const asking = useRef(false);
  const wanted = useRef(false);
  /** What was just asked for, to be said once its colours come. */
  const toSay = useRef<ColourBy | null>(null);

  const paint = useRef<SolidPaint | null>(null);
  const plain = useRef(playing);
  const putOn = useCallback((next: SolidPaint | null) => {
    paint.current = next;
    sync.current?.paintSolids(plain.current ? null : next);
  }, []);
  useEffect(() => {
    if (plain.current === playing) return;
    plain.current = playing;
    putOn(paint.current);
  }, [playing, putOn]);

  const ask = useCallback(async () => {
    if (asking.current) return;
    asking.current = true;
    try {
      for (let at = -1; wanted.current && at !== changes.current; ) {
        at = changes.current;
        const got = await solidColours();
        if (!wanted.current || at !== changes.current) continue;
        hold(got.colours);
        setNow(got);
        putOn(paintOf(got));
        const by = toSay.current;
        toSay.current = null;
        const legend = by && got.legends.find((l) => placesBy(got.colours.rules ?? [], by).some((k) => l.rules.includes(k)));
        if (legend) {
          const solids = legend.rows.reduce((n, r) => n + (r.key === 'no_value' ? 0 : r.solids), 0);
          say(solids > 0 ? { text: `${numbered(solids, 'solid')} coloured by ${legend.field}${got.said.length ? `. ${got.said[0]}` : ''}` } : { text: got.said[0] ?? `No solid on show has a ${legend.field}`, error: true });
        }
      }
    } catch (e) {
      say({ text: String(e), error: true });
    } finally {
      asking.current = false;
    }
  }, []);

  /** What was last asked about, so a change taken as its reply came isn't asked about again once it's drawn. */
  const seen = useRef<{ objects?: unknown; layers?: unknown; key: string }>({ key: '' });
  const follow = useCallback(
    (of: ProjectSummary | null) => {
      const colours = of?.display.colours;
      const next = { objects: of?.objects, layers: of?.layers, key: JSON.stringify(colours ?? {}) };
      if (next.objects === seen.current.objects && next.layers === seen.current.layers && next.key === seen.current.key) return;
      seen.current = next;
      changes.current++;
      hold(colours ?? {});
      wanted.current = !!(colours?.rules?.length || colours?.hidden?.length);
      if (wanted.current) return void ask();
      toSay.current = null;
      setNow(null);
      putOn(null);
    },
    [ask, putOn],
  );
  useEffect(() => follow(summary), [summary, follow]);

  return useMemo<SolidColouring>(() => {
    const set = (work: () => Promise<ProjectSummary>) =>
      attempt(async () => {
        const next = await work();
        // Asked for before the panels are drawn again, not after.
        follow(next);
        void show(next);
      });
    return {
      held,
      now,
      setRules: (rules) => set(() => setColouring(rules)),
      setLegend: (legend) => set(() => setLegend(legend)),
      setHidden: (hidden) => set(() => setHiddenRows(hidden)),
      setLooks: (looks) => set(() => setColourLooks(looks)),
      showLook: (name) => set(() => showColourLook(name)),
      toggle: async (by, material = null, legend) => {
        const rules = heldNow.current.rules ?? [];
        const on = placesBy(rules, by);
        if (on.length > 0 && !legend) return set(() => setColouring(letGo(rules, on)));
        toSay.current = by;
        if (legend) await set(() => setLegend(legend));
        return set(() => setColouring(startBy(rules, by, material)));
      },
      names: async (field, words) => {
        const at = changes.current;
        const got = await nameColours([{ field, words }]);
        const key = JSON.stringify(got.colours);
        // Names newly kept change no solid's colour: held, so a legend sent back whole has them, and nothing painted again.
        if (at === changes.current && key !== JSON.stringify(heldNow.current)) {
          seen.current = { ...seen.current, key };
          hold(got.colours);
        }
        return got.each[0] ?? [];
      },
      pictureLook: (look, without = []) => sync.current?.pictureLook(look && { paint: paintOf(look), without }),
      light: (row) => sync.current?.lightRow(row),
    };
  }, [held, now, attempt, show, follow]);
}

/** The place of each legend's first row, for lighting and picking. */
export const rowsBefore = (now: SolidColours) => now.legends.map((_, k) => firstRow(now.legends, k));
