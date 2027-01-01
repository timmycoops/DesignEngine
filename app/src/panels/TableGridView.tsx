import { ChevronDown, ChevronRight, ChevronUp, Palette, X } from 'lucide-react';
import type { Grid, GridColumn, GridRow } from '@/bridge';
import { EditableCell, type MenuLine, RightClickMenu } from '@/design-system/kit';
import { ROW_HEIGHT, useRowWindow } from '@/design-system/DataTable';
import { cn } from 'cn';
import { type ColumnColours, ColourDot } from './ColourThis';
import { fmt, periodWords, unitName } from './format';
import { BASIS_TAGS, BASIS_WORDS, cellText, columnTip, heldText, needsBasis, pastedLines, type Sort } from './tableGrid';
import { levelsFirst } from './levelWords';

/**
 * Any table as a grid (Tables and scripts plan, decision 1): the total, a row a group with its subtotal (each added up
 * by the column's own rule, in the engine), and the leaves of the groups opened. A header sorts each group's rows by it;
 * only the rows on screen are drawn, so thousands cost no more than a screenful.
 *
 * Where the panel says a leaf's cell can be typed in (decisions 2 and 4: an attribute, an entered column), a double-click
 * types it and a pasted column fills the leaves below in the order shown; `onEdit` gets every cell at once, one run.
 * An entered column's head is blue, with a cross to take it out where `onRemove` is given.
 */
export function TableGrid({
  grid,
  sort,
  onSort,
  onToggle,
  onRow,
  lit,
  rowWords,
  empty,
  editable,
  onEdit,
  onRemove,
  onEditCalc,
  headLines,
  colours,
  groupedBy,
}: {
  grid: Grid;
  sort: Sort;
  onSort: (column: string) => void;
  onToggle: (path: string[]) => void;
  onRow?: (row: GridRow) => void;
  /** Whether a row is the one picked, lit gold. */
  lit?: (row: GridRow) => boolean;
  /** What a row holds, in the words for one and many ("block", "blocks"). */
  rowWords: [string, string];
  empty?: string;
  /** Whether a leaf's cell in this column can be typed in. */
  editable?: (row: GridRow, column: GridColumn) => boolean;
  /** Cells typed or pasted in a column: each leaf row and what was typed, in one go. */
  onEdit?: (column: GridColumn, cells: { row: GridRow; text: string }[]) => void;
  /** An entered or calculated column taken out. */
  onRemove?: (column: GridColumn) => void;
  /** A calculated column's formula opened (decision 6). */
  onEditCalc?: (column: GridColumn) => void;
  /** A header's right-click menu: colour the solids by it, sort by it, its field's settings. */
  headLines?: (column: GridColumn) => MenuLine[];
  /** The columns the solids are coloured by, and each value's colour on their legends (decision 0140). */
  colours?: ColumnColours;
  /** What the rows are grouped by, the outermost first: a group's name has its colour. */
  groupedBy?: readonly string[];
}) {
  // A column pasted from this leaf down: it and the leaves after it, as shown, one value each.
  const pasteDown = (from: GridRow, column: GridColumn, text: string) => {
    if (!onEdit) return;
    const lines = pastedLines(text);
    const start = grid.rows.indexOf(from);
    const targets = grid.rows.slice(start).filter((r) => r.kind === 'leaf' && (editable?.(r, column) ?? false)).slice(0, lines.length);
    onEdit(column, targets.map((row, i) => ({ row, text: lines[i] })));
  };
  const { scroller, first, last, onScroll } = useRowWindow(grid.rows.length, true);
  // The structure first (decision 0118): the level columns at the left, shaded, under a Levels heading; then the fields.
  const order = levelsFirst(grid.columns, grid.levels ?? []);
  const isLevel = (c: GridColumn) => (grid.levels ?? []).includes(c.name);
  const levelsShown = grid.columns.filter(isLevel).length;
  const headMenu = (target: HTMLElement) => {
    const c = grid.columns.find((x) => x.name === target.closest<HTMLElement>('th[data-col]')?.dataset.col);
    const lines = c ? (headLines?.(c) ?? []) : [];
    return c && lines.length > 0 ? { kind: 'field', title: c.name.split('\\').join(' › '), lines } : null;
  };
  return (
    <div ref={scroller} onScroll={onScroll} className="h-full overflow-auto" data-slot="table-grid">
      <table className="border-separate border-spacing-0 text-xs tabular-nums">
        <thead className="sticky top-0 z-10 bg-card">
          {levelsShown > 0 && (
            <tr data-slot="grid-parts">
              <th className="sticky left-0 z-20 bg-card" colSpan={1} />
              <th />
              <th colSpan={levelsShown} className="border-b border-border bg-muted/60 px-2 py-0.5 text-left text-xs font-semibold tracking-wide text-muted-foreground uppercase" data-slot="grid-levels-head" title="The table's structure: every row is a node, a position on each level">
                Levels
              </th>
              {grid.columns.length > levelsShown && (
                <th colSpan={grid.columns.length - levelsShown} className="border-b border-border px-2 py-0.5 text-left text-xs font-semibold tracking-wide text-muted-foreground uppercase" data-slot="grid-fields-head" title="What each node holds">
                  Fields
                </th>
              )}
            </tr>
          )}
          <RightClickMenu menuFor={headMenu}>
          <tr>
            <th className="sticky left-0 z-20 min-w-56 border-b border-border bg-card px-2 py-1 text-left font-medium text-muted-foreground">{grid.rows.length > 1 ? '' : empty}</th>
            <th className="min-w-16 border-b border-border px-2 py-1 text-right font-medium text-muted-foreground">{rowWords[1]}</th>
            {order.map((k) => grid.columns[k]).map((c) => (
              <th
                key={c.name}
                data-col={c.name}
                data-level={isLevel(c) ? '' : undefined}
                title={`${columnTip(c)}. Click to sort each group's rows by it`}
                className={cn('min-w-24 cursor-pointer border-b border-border px-2 py-1 text-right font-medium whitespace-nowrap select-none hover:text-foreground', c.kind === 'entered' && 'text-edited', c.kind === 'calculated' && 'italic', isLevel(c) && 'bg-muted/60 text-left')}
                data-kind={c.kind}
                onClick={() => onSort(c.name)}
                data-coloured={colours?.on(c.name) ? '' : undefined}
              >
                <span className="inline-flex items-center gap-0.5">
                  {c.folders.length > 0 && <span className="font-normal text-muted-foreground">{c.folders.join(' ')}</span>}
                  {c.label}
                  {c.unit && <span className="font-normal text-muted-foreground">{unitName(c.unit)}</span>}
                  {colours?.on(c.name) && <Palette className="size-3 text-primary" aria-label="The solids are coloured by it" />}
                  <FieldTags column={c} />
                  {sort?.column === c.name && (sort.descending ? <ChevronDown className="size-3" /> : <ChevronUp className="size-3" />)}
                  {c.kind === 'calculated' && onEditCalc && (
                    <button
                      type="button"
                      className="rounded px-0.5 font-serif text-muted-foreground not-italic hover:bg-accent hover:text-foreground"
                      aria-label={`Open the calculated column ${c.name}`}
                      title="A calculated column: its formula and how a group adds it up"
                      onClick={(e) => {
                        e.stopPropagation();
                        onEditCalc(c);
                      }}
                    >
                      ƒ
                    </button>
                  )}
                  {(c.kind === 'entered' || c.kind === 'calculated') && onRemove && (
                    <button
                      type="button"
                      className="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
                      aria-label={`Take the ${c.kind} column ${c.name} out`}
                      title={`Take this ${c.kind} column out of the table (one undo puts it back)`}
                      onClick={(e) => {
                        e.stopPropagation();
                        onRemove(c);
                      }}
                    >
                      <X className="size-3" />
                    </button>
                  )}
                </span>
              </th>
            ))}
          </tr>
          </RightClickMenu>
        </thead>
        <tbody>
          {first > 0 && <tr style={{ height: first * ROW_HEIGHT }} />}
          {grid.rows.slice(first, last).map((r) => {
            const picked = lit?.(r) ?? false;
            return (
              <tr
                key={`${r.kind}:${r.path.join('\u0001')}:${r.row ?? ''}`}
                data-row={r.kind}
                data-path={r.path.join(' > ')}
                style={{ height: ROW_HEIGHT }}
                className={cn('group', onRow && 'cursor-pointer', picked ? 'bg-selection text-primary' : 'hover:bg-accent/40', r.kind === 'total' && 'font-semibold', r.kind === 'group' && 'font-medium')}
                onClick={onRow && (() => onRow(r))}
              >
                <td className={cn('sticky left-0 border-b border-border/40 py-px pr-2 whitespace-nowrap', picked ? 'bg-selection' : 'bg-card', r.kind === 'total' && 'bg-muted/50')} style={{ paddingLeft: 6 + r.depth * 14 }}>
                  {r.kind === 'group' ? (
                    <button
                      type="button"
                      className="inline-flex items-center gap-0.5"
                      aria-label={`${r.open ? 'Close' : 'Open'} ${r.label}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        onToggle(r.path);
                      }}
                    >
                      {r.open ? <ChevronDown className="size-3" /> : <ChevronRight className="size-3" />}
                      {colours && <ColourDot colour={colours.dot(groupedBy?.[r.path.length - 1] ?? '', r.label, false)} />}
                      {grid.period && r.depth === 1 ? periodWords(r.label) : r.label}
                    </button>
                  ) : (
                    <span className={cn(r.kind === 'leaf' && 'pl-3.5')}>{r.label}</span>
                  )}
                </td>
                <td className={cn('border-b border-border/40 px-2 py-px text-right text-muted-foreground', r.kind === 'total' && 'bg-muted/50')} title={heldText(r, rowWords[0], rowWords[1])}>
                  {r.kind === 'leaf' ? '' : fmt(r.leaves)}
                </td>
                {order.map((k) => {
                  const v = r.cells[k];
                  const c = grid.columns[k];
                  const typed = r.kind === 'leaf' && !!onEdit && (editable?.(r, c) ?? false);
                  return (
                    <td
                      key={c.name}
                      className={cn('border-b border-border/40 px-2 py-px text-right whitespace-nowrap', r.kind === 'total' && 'bg-muted/50', isLevel(c) && 'bg-muted/30 text-left', r.kind === 'leaf' && 'text-muted-foreground', c.kind === 'entered' && 'text-edited', picked && 'text-primary')}
                    >
                      {colours && <ColourDot colour={colours.dot(c.name, v, r.kind === 'leaf')} />}
                      {typed ? (
                        <EditableCell
                          shown={cellText(v, c.unit)}
                          raw={v === null ? '' : String(v)}
                          numeric={!c.text}
                          label={`${c.name} of ${r.label}`}
                          onCommit={(text) => onEdit?.(c, [{ row: r, text }])}
                          onPasteLines={(text) => pasteDown(r, c, text)}
                        />
                      ) : (
                        cellText(v, c.unit)
                      )}
                    </td>
                  );
                })}
              </tr>
            );
          })}
          {last < grid.rows.length && <tr style={{ height: (grid.rows.length - last) * ROW_HEIGHT }} />}
        </tbody>
      </table>
      {grid.cut > 0 && (
        <div className="sticky left-0 px-2 py-1 text-warning" data-slot="grid-cut">
          {fmt(grid.cut)} more {grid.cut === 1 ? rowWords[0] : rowWords[1]} not shown: group them, or close a group, to see the rest. Every total holds them all.
        </div>
      )}
    </div>
  );
}

/** A header's tags after its unit (Fields and levels in the app plan, decision 2): its basis, ≈ for an approximate field,
 * source for one from the table's input, and basis? where a tonnage or quality has none. */
function FieldTags({ column: c }: { column: GridColumn }) {
  const tag = 'ml-0.5 rounded border px-1 text-xs leading-4 font-semibold';
  const approx = c.rule?.by === 'approximate';
  return (
    <>
      {c.kind === 'source' && (
        <span className={cn(tag, 'border-border text-muted-foreground')} data-tag="source" title="From the table's input: changed by taking it in again, not typed over">
          source
        </span>
      )}
      {c.basis && (
        <span className={cn(tag, 'border-border text-muted-foreground')} data-tag="basis" title={`On an ${BASIS_WORDS[c.basis]} basis${approx ? '; approximate: it doesn\'t blend linearly' : ''}`}>
          {approx ? '≈ ' : ''}
          {BASIS_TAGS[c.basis]}
        </span>
      )}
      {!c.basis && approx && (
        <span className={cn(tag, 'border-border text-muted-foreground')} data-tag="approximate" title="Approximate: it doesn't blend linearly">
          ≈
        </span>
      )}
      {needsBasis(c) && (
        <span className={cn(tag, 'border-warning text-warning')} data-tag="needs-basis" title="A tonnage or quality with no basis: set it in Fields…">
          basis?
        </span>
      )}
    </>
  );
}
