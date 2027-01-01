import { X } from 'lucide-react';
import { createContext, type FormEvent, type MouseEvent, type ReactNode, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { EditorView } from '@codemirror/view';
import { type NumberView, scheduleNumber, type ScheduleSetupView } from '@/bridge';
import { IconButton, PanelButton, ScriptEditor } from '@/design-system/kit';
import { type NumberAt, numberFrom, partWords } from './caseSums';
import { formulaIn, givesSaid, isForBlocks, runsSaid } from './numberWays';
import { unitName } from './format';
import type { PathEdit } from './SchedulePath';
import { useLookupTables, useProjectScripts, useScenarios } from './scriptNames';
import { cellOf, colIndex, same } from './SetupGrid';

/**
 * A formula in any number of a scenario's setup (decision 0155). Typing `=` in a cell marked with its number
 * (`numberCell`), clicking one that holds a formula, or its right-click, opens a card at the cell: the formula in the
 * script box with the names it can read, and what it gives before it's kept. One card for every page, by the cell's mark,
 * so a page has nothing of its own to add.
 */

interface Opened {
  at: NumberAt;
  /** Where the card goes, and whose window it's in. */
  box: DOMRect;
  doc: Document;
  text: string;
  /** The row as it was opened: another row in its place closes the card. */
  was: string;
}

/** Opens the card on a number's cell shown on the page. */
export const FormulaContext = createContext<(at: NumberAt) => void>(() => undefined);

const tableOf = (view: ScheduleSetupView, part: string) => view.tables.find((t) => t.part === part);
const unitOfProcess = (view: ScheduleSetupView, process: string) => {
  const procs = tableOf(view, 'processes');
  const k = procs ? procs.rows.findIndex((_, i) => same(cellOf(procs, i, 'process'), process)) : -1;
  return procs && k >= 0 ? (view.table?.numbers.find((f) => same(f.name, cellOf(procs, k, 'field')))?.unit ?? '') : '';
};
/** What a number is in, as its page says it. */
function unitAt(view: ScheduleSetupView, at: NumberAt): string {
  const t = tableOf(view, at.part);
  if (!t) return '';
  if (at.part === 'rates') {
    const unit = unitName(unitOfProcess(view, cellOf(t, at.row, 'process')));
    return unit ? `${unit} an operating hour` : 'an operating hour';
  }
  if (at.part === 'cycles') return 'minutes';
  return unitName(t.columns.find((c) => same(c.name, at.column))?.unit ?? '');
}

/** What a cell would give, asked as it changes; null while it's worked out. */
function useNumber(view: ScheduleSetupView, at: NumberAt, cell: string): NumberView | null {
  const [got, setGot] = useState<NumberView | null>(null);
  const t = tableOf(view, at.part);
  const place = t && isForBlocks(at.part, at.column) ? cellOf(t, at.row, 'where') : '';
  useEffect(() => {
    let live = true;
    const say = (v: NumberView) => live && setGot(v);
    const wait = setTimeout(() => {
      scheduleNumber(view.id, at.part, at.row, at.column, place, cell)
        .then(say)
        .catch((e) => say({ gives: [], level: '', runs: [], refused: String(e) }));
    }, 250);
    return () => {
      live = false;
      clearTimeout(wait);
    };
  }, [view.id, view.generation, at.part, at.row, at.column, place, cell]);
  return got;
}

function Said({ v, unit }: { v: NumberView; unit: string }) {
  const runs = runsSaid(v);
  return v.refused ? (
    <p className="text-destructive" data-slot="cell-formula-refused">
      {v.refused}
    </p>
  ) : (
    <>
      <p data-slot="cell-formula-gives">{givesSaid(v, unit)}</p>
      {runs && (
        <p className="text-muted-foreground" data-slot="cell-formula-runs">
          {runs}
        </p>
      )}
    </>
  );
}

/** What a number that isn't typed gives, under it: a formula's, a field's or a parameter's. */
export function Gives({ view, at, cell }: { view: ScheduleSetupView; at: NumberAt; cell: string }) {
  const v = useNumber(view, at, cell);
  return (
    <div className="text-muted-foreground" data-slot="number-gives" data-row={at.row}>
      {v ? <Said v={v} unit={unitAt(view, at)} /> : 'Working it out…'}
    </div>
  );
}

function FormulaCard({ view, open, edit, onClose }: { view: ScheduleSetupView; open: Opened; edit: Pick<PathEdit, 'write'>; onClose: () => void }) {
  const { at, box, doc } = open;
  const [text, setText] = useState(open.text);
  const card = useRef<HTMLDivElement>(null);
  const t = tableOf(view, at.part);
  const forBlocks = isForBlocks(at.part, at.column);
  const cell = `=${text.trim()}`;
  const v = useNumber(view, at, cell);
  const scripts = useProjectScripts();
  const tables = useLookupTables(forBlocks ? (view.table?.id ?? null) : (t?.id ?? null));
  const scenarios = useScenarios();
  const names = useMemo(() => {
    const own = (t?.columns ?? []).filter((c) => !same(c.name, at.column));
    return {
      kind: 'formula' as const,
      row: 'row',
      fields: forBlocks ? (view.table?.numbers ?? []).map((f) => ({ name: f.name, unit: f.unit })) : own.filter((c) => c.numbers).map((c) => ({ name: c.name, unit: c.unit ?? '' })),
      labels: forBlocks ? [...(view.table?.levels ?? []), ...(view.table?.words ?? [])].filter((w, i, all) => all.indexOf(w) === i) : own.filter((c) => !c.numbers).map((c) => c.name),
      scripts,
      tables,
      scenarios: scenarios ?? [],
    };
  }, [t, forBlocks, view.table, scripts, tables, scenarios, at.column]);

  // The cursor after what's typed, so a cell's `=` goes straight on.
  useEffect(() => {
    const from = card.current && EditorView.findFromDOM(card.current);
    if (!from) return;
    from.focus();
    from.dispatch({ selection: { anchor: from.state.doc.length } });
  }, []);
  const gone = t?.rows[at.row]?.join('\u0001') !== open.was;
  useEffect(() => {
    if (gone) onClose();
  }, [gone]);
  if (!t || gone) return null;

  const bad = !text.trim() || !!v?.refused;
  const keep = () => {
    const c = colIndex(t, at.column);
    if (bad || c < 0) return;
    void edit.write(t, (rows) => rows.map((r, k) => (k === at.row ? r.map((w, j) => (j === c ? cell : w)) : r)));
    onClose();
  };
  const win = doc.defaultView ?? window;
  const width = Math.min(560, win.innerWidth - 16);
  const below = box.bottom + 260 < win.innerHeight;
  const on = ['unit', 'process', 'calendar', 'who', 'fleet', 'cost', 'rule'].map((c) => cellOf(t, at.row, c)).filter(Boolean).slice(0, 2).join(', ');
  return createPortal(
    <div
      ref={card}
      role="dialog"
      aria-label={`The formula for ${at.column}`}
      className="fixed z-50 flex flex-col gap-2 rounded-md border border-border bg-popover p-2 text-xs text-popover-foreground shadow-lg"
      style={{ width, left: Math.max(8, Math.min(box.left, win.innerWidth - width - 8)), ...(below ? { top: box.bottom + 4 } : { bottom: Math.max(8, win.innerHeight - box.top + 4) }) }}
      data-slot="cell-formula"
      data-at={`${at.part}|${at.row}|${at.column}`}
      onKeyDown={(e) => {
        if (e.defaultPrevented) return;
        if (e.key === 'Escape' || (e.key === 'Enter' && (e.ctrlKey || e.metaKey))) {
          e.preventDefault();
          e.stopPropagation();
          if (e.key === 'Escape') onClose();
          else keep();
        }
      }}
    >
      <div className="flex items-center gap-2">
        <span className="font-semibold">
          {partWords(at.part)}: {at.column}
          {on && <span className="font-normal text-muted-foreground"> · {on}</span>}
        </span>
        <span className="text-muted-foreground">{forBlocks ? 'worked out on each block it digs' : 'worked out on its own row'}</span>
        <span className="ml-auto">
          <IconButton label="Close the formula" onClick={onClose}>
            <X className="size-3.5" />
          </IconButton>
        </span>
      </div>
      <ScriptEditor value={text} onChange={setText} label={`The formula for ${at.column}`} className="max-h-48 min-h-12" names={names} />
      {text.trim() ? v ? <Said v={v} unit={unitAt(view, at)} /> : <p className="text-muted-foreground">Working it out…</p> : <p className="text-muted-foreground">Ctrl+Space lists what it can read: {forBlocks ? "the table's fields by row.name" : "its row's cells by row.name"}, lookup() for another table, schedule() for a run.</p>}
      <div className="flex items-center gap-2">
        <PanelButton onClick={keep} disabled={bad} title="Put it in the cell, one undo (Ctrl+Enter)" data-slot="cell-formula-keep">
          Keep
        </PanelButton>
        <span className="text-muted-foreground">Ctrl+Enter keeps it, Esc leaves the cell as it was</span>
      </div>
    </div>,
    doc.body,
  );
}

/** The card for a page's number cells: `watch` goes on what wraps them, `open` opens it on one, and `card` is drawn beside them. */
export function useCellFormula(view: ScheduleSetupView | null, edit: Pick<PathEdit, 'write'>): { watch: { onInput: (e: FormEvent<HTMLElement>) => void; onClick: (e: MouseEvent<HTMLElement>) => void }; open: (at: NumberAt) => void; card: ReactNode } {
  const [opened, setOpened] = useState<Opened | null>(null);
  const putting = useRef(false);
  const openOn = (at: NumberAt, cell: HTMLElement, typed?: string) => {
    const t = view && tableOf(view, at.part);
    if (!t || !t.own_rows || !t.rows[at.row]) return false;
    setOpened({ at, box: cell.getBoundingClientRect(), doc: cell.ownerDocument, text: typed ?? formulaIn(cellOf(t, at.row, at.column)) ?? '', was: t.rows[at.row].join('\u0001') });
    return true;
  };
  const numberOf = (target: EventTarget) => {
    const input = target instanceof HTMLElement || (target as HTMLElement)?.tagName ? (target as HTMLElement) : null;
    const cell = input?.tagName === 'INPUT' ? input.closest<HTMLElement>('[data-number]') : null;
    const at = numberFrom(cell?.dataset.number);
    return cell && at ? { input: input as HTMLInputElement, cell, at } : null;
  };
  const watch = {
    onInput: (e: FormEvent<HTMLElement>) => {
      const on = putting.current ? null : numberOf(e.target);
      const typed = on && formulaIn(on.input.value);
      const t = on && view && tableOf(view, on.at.part);
      if (!on || typed === null || !t || !openOn(on.at, on.cell, typed)) return;
      // The cell's box goes back to what it holds, so leaving it for the card writes nothing.
      const set = Object.getOwnPropertyDescriptor((on.input.ownerDocument.defaultView ?? window).HTMLInputElement.prototype, 'value')?.set;
      putting.current = true;
      set?.call(on.input, cellOf(t, on.at.row, on.at.column));
      on.input.dispatchEvent(new Event('input', { bubbles: true }));
      putting.current = false;
    },
    onClick: (e: MouseEvent<HTMLElement>) => {
      const on = numberOf(e.target);
      if (on && formulaIn(on.input.value) !== null) openOn(on.at, on.cell);
    },
  };
  const open = (at: NumberAt) => {
    const cell = document.querySelector<HTMLElement>(`[data-slot="schedule-card"] [data-number="${at.part}|${at.row}|${at.column.toLowerCase()}"]`);
    if (cell) openOn(at, cell);
  };
  return { watch, open, card: opened && view ? <FormulaCard key={`${opened.at.part}|${opened.at.row}|${opened.at.column}|${opened.text}`} view={view} open={opened} edit={edit} onClose={() => setOpened(null)} /> : null };
}

/** Opens the card on a number's cell, from a button beside it. */
export const useOpenFormula = () => useContext(FormulaContext);
