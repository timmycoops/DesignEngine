// The equipment window's Path tab: a unit's path under the pit as text (the pad, decision 0133), or a click away as the
// table it's stored in (decision 0131, S6b), typed in like a spreadsheet, a row a line. A cell a level of the scheduled table (its words split from the line's place and joined back), the
// process, the named range, any other words, the changes by hand, the order, Advance and what the line takes. Cells take
// typing; Tab moves on; a row drags by its grip or moves with Alt+↑ and Alt+↓. A short guide to how the cells read sits
// above, the table's named ranges under it. Every edit is one revision of the Paths table, one undo.
import { ArrowDown, ArrowUp, Copy, GripVertical, Scissors, X } from 'lucide-react';
import { type DragEvent, type KeyboardEvent, type ReactNode, type RefObject, useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import { type PathLineView, type PathsView, type RangeView, schedulePaths, type ScheduleSetupView, type SetupTableView, tableRanges } from '@/bridge';
import { CellInput, Check, Choice, IconButton, PanelButton, type Said, Select, TextButton, TextInput, Tip } from '@/design-system/kit';
import { cn } from 'cn';
import { focusPart } from '@/workspace/scheduleSide';
import { fmt, numbered } from './format';
import { changesWords, keyWhere, linesOf, moveLine, nextLine, orderChoices, placeWithCell, splitPlace, turnedRound, type UnitLine } from './pathLines';
import { PathPad, type PathPadHandle } from './PathPad';
import { hexOf, lineColour } from './pitPaint';

/** How a card writes: rows whole (with any columns the table hasn't yet, after its own), or a command run. */
export interface PathEdit {
  write: (t: SetupTableView, next: (rows: string[][]) => string[][], more?: string[]) => Promise<boolean>;
  run: (command: string, params: Record<string, unknown>) => Promise<boolean>;
  say: (said: Said) => void;
}

/** The unit whose path is shown: its name and class (a class's lines are its too). */
export interface PathUnit {
  name: string;
  cls: string;
}

const same = (a: string | undefined, b: string | undefined) => !!a && !!b && a.trim().toLowerCase() === b.trim().toLowerCase();
const colIndex = (t: SetupTableView, name: string) => t.columns.findIndex((c) => same(c.name, name));
const cellIn = (t: SetupTableView, row: string[] | undefined, name: string) => {
  const i = colIndex(t, name);
  return i < 0 || !row ? '' : (row[i] ?? '');
};

/** The last paths view asked for: every part of the page showing it asks as the setup changes, the engine once. */
let pathsHeld: { of: string; asked: Promise<PathsView> } | null = null;
function askPaths(view: ScheduleSetupView): Promise<PathsView> {
  const of = `${view.id}|${view.generation}|${view.logged}`;
  if (pathsHeld?.of !== of) pathsHeld = { of, asked: schedulePaths(view.id) };
  return pathsHeld.asked;
}

/** What the paths view says, read again as the setup changes; null while the check refuses, with why. */
export function usePathsView(view: ScheduleSetupView): { paths: PathsView | null; why: string } {
  const [state, setState] = useState<{ paths: PathsView | null; why: string }>({ paths: null, why: '' });
  useEffect(() => {
    let live = true;
    askPaths(view)
      .then((v) => live && setState({ paths: v, why: '' }))
      .catch((e) => live && setState({ paths: null, why: String(e) }));
    return () => {
      live = false;
    };
  }, [view]);
  return state;
}

const NO_RANGES: RangeView[] = [];
/** The scheduled table's ranges (0113), read again as the setup changes; none until they're read. */
export const useRanges = (view: ScheduleSetupView): RangeView[] => useRangesRead(view) ?? NO_RANGES;
/** The same, null until they're read. */
function useRangesRead(view: ScheduleSetupView): RangeView[] | null {
  const [ranges, setRanges] = useState<RangeView[] | null>(null);
  const table = view.table?.id ?? null;
  useEffect(() => {
    if (!table) return setRanges([]);
    let live = true;
    tableRanges(table)
      .then((r) => live && setRanges(r))
      .catch(() => live && setRanges([]));
    return () => {
      live = false;
    };
  }, [table, view]);
  return ranges;
}

/** A unit's lines: the rows naming it in the Paths table, in line order. A row with only a note (one after the path's last
 *  line, 0133) is none, unless `notes`. */
export function unitLines(t: SetupTableView | null, unit: string, notes = false): UnitLine[] {
  if (!t) return [];
  const ui = colIndex(t, 'unit');
  const says = t.columns.map((c, i) => (['unit', 'line', 'note', 'advance'].some((n) => same(n, c.name)) || c.calculated ? -1 : i)).filter((i) => i >= 0);
  const digs = (r: string[]) => notes || !cellIn(t, r, 'note').trim() || says.some((i) => r[i]?.trim());
  return linesOf(t.rows.map((r, row) => ({ row, line: cellIn(t, r, 'line'), who: r[ui] ?? '', digs: digs(r) })).filter((r) => same(r.who, unit) && r.digs));
}

/** The rows a unit's lines hold, in the order the path takes them. */
const rowsInOrder = (lines: readonly UnitLine[]) => lines.flatMap((l) => l.rows);

/** How the Path tab shows a path: as text, or as the table it's stored in. Kept from unit to unit. */
export type PathShown = 'text' | 'table';
const SHOWN: readonly PathShown[] = ['text', 'table'];
const SHOWN_WORDS: Record<PathShown, string> = { text: 'Text', table: 'Table' };

interface UnitPathProps {
  view: ScheduleSetupView;
  unit: PathUnit;
  edit: PathEdit;
  picked: number | null;
  onPick: (row: number | null) => void;
  onHover?: (row: number | null) => void;
  naming: number | null;
  onNaming: (row: number | null) => void;
}

/** A unit's Path tab under the pit bar: its path as text or as its table, then what the paths cover. */
export function UnitPath({ cover, shown, onShown, pad, headAt = null, ...props }: UnitPathProps & { cover?: ReactNode; shown: PathShown; onShown: (shown: PathShown) => void; pad?: RefObject<PathPadHandle | null>; /** The pit bar's row, where the path's own buttons go beside it (0149). */ headAt?: HTMLElement | null }) {
  const { view, unit, edit, picked, onPick, onHover, naming, onNaming } = props;
  const t = view.tables.find((x) => x.part === 'paths') ?? null;
  const { paths, why } = usePathsView(view);
  const ranges = useRangesRead(view);
  const lines = useMemo(() => unitLines(t, unit.name, true), [t, unit.name]);
  const byClass = useMemo(() => (unit.cls && !same(unit.cls, unit.name) ? unitLines(t, unit.cls) : []), [t, unit.cls, unit.name]);
  if (!t) return <NoPaths view={view} unit={unit} />;
  const choice = (
    <span data-slot="unit-path-shown">
      <Choice value={shown} options={SHOWN} labels={SHOWN_WORDS} onChange={onShown} label="The path as lines of text, or as the table it's stored in" />
    </span>
  );
  return (
    <div className="flex flex-col gap-2" data-slot="unit-path-tab" data-shown={shown} data-unit={unit.name}>
      {shown === 'table' && (headAt ? createPortal(choice, headAt) : choice)}
      {shown === 'text' && naming !== null && (
        <span className="flex items-center gap-2" data-slot="path-pad-naming">
          <span className="text-muted-foreground">Save the line as a named range:</span>
          <NameRange
            onSave={(name) => {
              onNaming(null);
              void edit.run('schedule.save_path_range', { schedule: view.id, row: naming + 1, name });
            }}
            onCancel={() => onNaming(null)}
          />
        </span>
      )}
      {shown === 'text' ? (
        <PathPad view={view} unit={unit} edit={edit} table={t} lines={lines} byClass={byClass} ranges={ranges} paths={paths} why={why} picked={picked} onPick={onPick} onHover={onHover} onTable={() => onShown('table')} shownAs={choice} headAt={headAt} handle={pad} />
      ) : (
        <PathTable {...props} t={t} paths={paths} why={why} ranges={ranges ?? NO_RANGES} />
      )}
      {cover}
      {paths && <PathCover paths={paths} unit={unit} />}
    </div>
  );
}

function NoPaths({ view, unit }: { view: ScheduleSetupView; unit: PathUnit }) {
  return (
    <div className="flex flex-col gap-2 text-muted-foreground" data-slot="unit-path" data-unit={unit.name}>
      <span>No paths table: each unit digs wherever its rates allow, in the table's order.</span>
      <span>
        <TextButton onClick={() => focusPart(view.id, 'settings')}>Make or pick one in its Settings</TextButton>
      </span>
    </div>
  );
}

/** What the pad writes on a row beside its place, order and changes: its groups, stay, claim, pick and label. */
function padWords(t: SetupTableView, r: string[]): string {
  const cell = (c: string) => cellIn(t, r, c).trim();
  const yes = (c: string) => cell(c) && !/^(no|n|false|0)$/i.test(cell(c));
  return [
    cell('group') && `group ${cell('group')}${yes('stay') ? `, stay${/^(yes|y|true)$/i.test(cell('stay')) ? '' : ` ${cell('stay')}`}` : ''}${yes('claim') ? ', claim' : ''}`,
    cell('groups by') && `groups by ${cell('groups by')}`,
    cell('pick') && `pick ${cell('pick')}`,
    cell('label') && `label ${cell('label')}`,
    ...cell('note').split('\n').filter(Boolean).map((n) => `# ${n}`),
  ].filter(Boolean).join('\n');
}

function PathTable({ view, unit, edit, picked, onPick, onHover, naming, onNaming, t, paths, why, ranges }: UnitPathProps & { t: SetupTableView; paths: PathsView | null; why: string; ranges: RangeView[] }) {
  const [dragging, setDragging] = useState<number | null>(null);
  const levels = view.table?.levels ?? [];
  const procs = view.tables.find((x) => x.part === 'processes');
  const processes = procs ? procs.rows.map((r) => cellIn(procs, r, 'process')).filter(Boolean) : [];

  const lines = unitLines(t, unit.name);
  const order = rowsInOrder(lines);
  const lineOf = new Map<number, PathLineView>(paths?.lines.map((l) => [l.row - 1, l]) ?? []);
  const byClass = unit.cls ? unitLines(t, unit.cls) : [];
  const saysMore = order.some((row) => padWords(t, t.rows[row]));
  // The notes after the path's last line, on rows of their own.
  const after = unitLines(t, unit.name, true).flatMap((l) => l.rows).filter((row) => !order.includes(row)).flatMap((row) => cellIn(t, t.rows[row], 'note').split('\n'));

  /** A row's cells set by column name, any column the table hasn't yet given after its own. */
  const setCells = (row: number, values: Record<string, string>) => {
    const more = Object.keys(values).filter((c) => colIndex(t, c) < 0);
    const at = (c: string) => (colIndex(t, c) >= 0 ? colIndex(t, c) : t.columns.length + more.indexOf(c));
    return edit.write(t, (rows) => rows.map((r, i) => {
      const next = [...r, ...more.map(() => '')];
      if (i === row) for (const [c, v] of Object.entries(values)) next[at(c)] = v;
      return next;
    }), more);
  };
  const setLines = (renumbered: Map<number, number>) => {
    const li = colIndex(t, 'line');
    return edit.write(t, (rows) => rows.map((r, i) => (renumbered.has(i) ? r.map((w, j) => (j === li ? String(renumbered.get(i)) : w)) : r)));
  };
  const lineIndex = (row: number) => lines.findIndex((l) => l.rows.includes(row));
  const move = (row: number, by: number) => {
    const k = lineIndex(row);
    if (k < 0 || k + by < 0 || k + by >= lines.length) return;
    void setLines(moveLine(lines, k, k + by));
  };
  const duplicate = (row: number) => {
    const k = lineIndex(row);
    const li = colIndex(t, 'line');
    const copies = lines[k].rows.map((r) => t.rows[r].map((w, j) => (j === li ? String(nextLine(lines)) : w)));
    void edit.write(t, (rows) => [...rows, ...copies]);
  };
  const remove = (row: number) => {
    void edit.write(t, (rows) => rows.filter((_, i) => i !== row));
    if (picked === row) onPick(null);
  };
  const onKey = (e: KeyboardEvent, row: number) => {
    // Esc lets the picked line go (0080), so the pit shows the whole path again.
    if (e.key === 'Escape' && picked === row && !(e.target as HTMLElement).closest('input, select')) {
      e.preventDefault();
      return onPick(null);
    }
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
    e.preventDefault();
    move(row, e.key === 'ArrowUp' ? -1 : 1);
  };
  const drop = (e: DragEvent, row: number) => {
    e.preventDefault();
    if (dragging === null || dragging === row) return setDragging(null);
    const [from, to] = [lineIndex(dragging), lineIndex(row)];
    setDragging(null);
    if (from >= 0 && to >= 0 && from !== to) void setLines(moveLine(lines, from, to));
  };

  const n = lines.length;
  return (
    <div className="flex flex-col gap-2" data-slot="unit-path" data-unit={unit.name} data-lines={n}>
      <RangeGuide levels={levels} />
      {n === 0 ? (
        <div className="text-muted-foreground" data-slot="unit-path-empty">
          {unit.name} has no lines of its own{byClass.length ? `, only its class's` : processes.length ? ': New line on the ribbon gives it one' : ''}. A unit with no line on a process another unit's path names digs none of it; a process no path names is open to every unit with a rate.
        </div>
      ) : (
        <div className="overflow-x-auto rounded-md border border-border">
          <table className="w-full border-collapse text-xs" data-slot="unit-path-table">
            <thead className="bg-muted/40 text-left text-muted-foreground">
              <tr>
                <th className="w-5" />
                <th className="w-8 px-1">#</th>
                {levels.map((l) => (
                  <th key={l} className="min-w-14 px-1">
                    {l}
                  </th>
                ))}
                <th className="px-1">Process</th>
                <th className="px-1">Named range</th>
                <th className="min-w-20 px-1" title="Fields and groupings, in the filter's words: area: North; thickness: < 2">
                  Other words
                </th>
                <th className="px-1" title="Blocks put on the line (+) and left off it (−) by hand, kept by node key">
                  Changes
                </th>
                <th className="px-1">Order</th>
                <th className="px-1" title="When the next block isn't released, take the next released one on the path and come back">
                  Advance
                </th>
                {saysMore && (
                  <th className="px-1" title="Its groups, stay, claim, pick, label and note, as the text says them: change them there">
                    As text
                  </th>
                )}
                <th className="px-1">Takes</th>
                <th className="w-28" />
              </tr>
            </thead>
            <tbody>
              {order.map((row) => {
                const r = t.rows[row];
                const k = lineIndex(row);
                const line = lines[k];
                const place = cellIn(t, r, 'place');
                const cells = splitPlace(place, levels);
                const range = ranges.find((x) => x.id === cells.range || same(x.name, cells.range)) ?? null;
                const said = lineOf.get(row);
                const advance = cellIn(t, r, 'advance');
                const add = cellIn(t, r, 'add');
                const leave = cellIn(t, r, 'leave out');
                const changed = changesWords(add, leave);
                const firstOfLine = line.rows[0] === row;
                const walk = cellIn(t, r, 'deadhead').trim();
                return (
                  <tr
                    key={row}
                    className={cn('border-t border-border', picked === row && 'bg-selection', dragging !== null && 'cursor-grabbing')}
                    onClick={() => onPick(row)}
                    title="Click to pick the line; Esc lets it go"
                    onMouseEnter={() => onHover?.(row)}
                    onMouseLeave={() => onHover?.(null)}
                    onKeyDown={(e) => onKey(e, row)}
                    onDragOver={(e) => dragging !== null && e.preventDefault()}
                    onDrop={(e) => drop(e, row)}
                    data-slot="unit-path-row"
                    data-row={row + 1}
                    data-line={line.line}
                    data-picked={picked === row ? 'yes' : 'no'}
                  >
                    <td className="px-0.5 text-muted-foreground">
                      <span draggable title="Drag to move the line; Alt+↑ and Alt+↓ move it too" className="cursor-grab" onDragStart={() => setDragging(row)} onDragEnd={() => setDragging(null)} data-slot="unit-path-grip">
                        <GripVertical className="size-3.5" />
                      </span>
                    </td>
                    <td className="px-1">
                      <span
                        className="inline-flex min-w-5 justify-center rounded px-1 font-semibold text-white"
                        style={{ background: hexOf(lineColour(k)) }}
                        data-slot="unit-path-line"
                        data-colour={hexOf(lineColour(k))}
                        title={firstOfLine ? `Line ${fmt(line.line, line.line % 1 ? 1 : 0)}: the path takes its released tasks before those of the lines under it` : 'Worked together with the row above, as one line'}
                      >
                        {Number.isFinite(line.line) ? fmt(line.line, line.line % 1 ? 1 : 0) : '?'}
                      </span>
                    </td>
                    {walk ? (
                      <td colSpan={levels.length + 7 + (saysMore ? 1 : 0)} className="px-1" data-slot="unit-path-deadhead" data-time={walk}>
                        <div className="flex items-center gap-2">
                          <span>deadhead</span>
                          <PathCell value={walk} label={`How long the walk on line ${line.line} takes, in operating hours, like 36 h or 2 days: once everything above is dug it walks, then starts on the lines below`} placeholder="36 h" onCommit={(w) => void setCells(row, { deadhead: w })} slot="unit-path-deadhead-time" />
                          <span className="min-w-0 truncate text-muted-foreground">{cellIn(t, r, 'note').split('\n').filter(Boolean).join(' · ')}</span>
                        </div>
                      </td>
                    ) : (
                    <>
                    {levels.map((l) => {
                      const own = cells.levels[l] ?? '';
                      const fromRange = !own && range ? rangeList(range, l) : '';
                      return (
                        <td key={l} className={cn('px-0.5', fromRange && 'bg-primary/10')}>
                          <div className="flex items-center">
                            <PathCell
                              value={own || fromRange}
                              label={fromRange ? `${l} of line ${line.line}, from the named range ${range?.name}: changing it changes the range for every path that names it` : `${l} of line ${line.line}: the ${l.toLowerCase()}s it digs, in the order written; empty or * is all of them`}
                              placeholder="*"
                              onCommit={(w) => {
                                if (fromRange && range) void edit.run('range.save', { table: view.table?.id, range: range.id, name: range.name, words: rangeWordsWith(range, l, w) });
                                else void setCells(row, { place: placeWithCell(place, levels, { level: l }, w) });
                              }}
                              slot="unit-path-level"
                              level={l}
                            />
                            {turnedRound(own || fromRange) !== (own || fromRange) && (
                            <IconButton
                              label={`Turn ${l.toLowerCase()} round: ${turnedRound(own || fromRange)}`}
                              onClick={(e) => {
                                e.stopPropagation();
                                const w = turnedRound(own || fromRange);
                                if (fromRange && range) void edit.run('range.save', { table: view.table?.id, range: range.id, name: range.name, words: rangeWordsWith(range, l, w) });
                                else void setCells(row, { place: placeWithCell(place, levels, { level: l }, w) });
                              }}
                              data-slot="unit-path-turn"
                            >
                              ⇄
                            </IconButton>
                            )}
                          </div>
                        </td>
                      );
                    })}
                    <td className="px-0.5">
                      <Select className="h-6 w-24" aria-label={`Process of line ${line.line}`} value={cellIn(t, r, 'process')} onChange={(e) => void setCells(row, { process: e.target.value })}>
                        {[...new Set([cellIn(t, r, 'process'), ...processes])].map((p) => (
                          <option key={p || '-'} value={p}>
                            {p || '—'}
                          </option>
                        ))}
                      </Select>
                    </td>
                    <td className="px-0.5">
                      {naming === row ? (
                        <NameRange
                          onSave={(name) => {
                            onNaming(null);
                            void edit.run('schedule.save_path_range', { schedule: view.id, row: row + 1, name });
                          }}
                          onCancel={() => onNaming(null)}
                        />
                      ) : (
                        <Select
                          className="h-6 w-28"
                          aria-label={`Named range of line ${line.line}`}
                          value={range?.id ?? cells.range}
                          onChange={(e) => {
                            if (e.target.value === '+save') return onNaming(row);
                            void setCells(row, { place: placeWithCell(place, levels, 'range', e.target.value) });
                          }}
                          data-slot="unit-path-range"
                        >
                          <option value="">—</option>
                          {cells.range && !range && <option value={cells.range}>{cells.range} (not on the table)</option>}
                          {ranges.map((x) => (
                            <option key={x.id} value={x.id}>
                              {x.name}
                            </option>
                          ))}
                          <option value="+save">Save as a named range…</option>
                        </Select>
                      )}
                    </td>
                    <td className="px-0.5">
                      <PathCell value={cells.other} label={`Other words of line ${line.line}: fields and groupings, as area: North; thickness: < 2`} placeholder="" onCommit={(w) => void setCells(row, { place: placeWithCell(place, levels, 'other', w) })} slot="unit-path-other" />
                    </td>
                    <td className="px-1 whitespace-nowrap" data-slot="unit-path-changes" data-changes={changed}>
                      {changed ? (
                        <span className="inline-flex items-center gap-1" title={[add && `Put on by hand: ${add.split(',').map(keyWhere).join(', ')}`, leave && `Left out by hand: ${leave.split(',').map(keyWhere).join(', ')}`].filter(Boolean).join('\n')}>
                          {changed.split(' ').map((c) => (
                            <span key={c} className={c.startsWith('+') ? 'text-ok' : 'text-destructive'}>
                              {c}
                            </span>
                          ))}
                          {said && said.gone.length > 0 && <span className="text-warning" title={`Named by hand but not on the table now: ${said.gone.map(keyWhere).join(', ')}`}>{said.gone.length} gone</span>}
                          <IconButton label={`Clear line ${line.line}'s changes by hand: the range alone again`} onClick={(e) => (e.stopPropagation(), void setCells(row, { add: '', 'leave out': '' }))} data-slot="unit-path-clear">
                            <X />
                          </IconButton>
                        </span>
                      ) : (
                        <span className="text-muted-foreground">—</span>
                      )}
                    </td>
                    <td className="px-0.5">
                      <Select className="h-6 w-32" aria-label={`Order of line ${line.line}`} value={orderChoices(levels, cellIn(t, r, 'order')).find((o) => o.value.replace(/\s/g, '') === cellIn(t, r, 'order').toLowerCase().replace(/\s/g, ''))?.value ?? cellIn(t, r, 'order')} onChange={(e) => void setCells(row, { order: e.target.value })} data-slot="unit-path-order">
                        {orderChoices(levels, cellIn(t, r, 'order')).map((o) => (
                          <option key={o.value || '-'} value={o.value}>
                            {o.label}
                          </option>
                        ))}
                      </Select>
                    </td>
                    <td className="px-1 text-center">
                      <Check checked={!same(advance, 'no')} onChange={(yes) => void setCells(row, { advance: yes ? 'yes' : 'no' })} label={`Line ${line.line} may advance: when its next block isn't released, take the next released one and come back`} />
                    </td>
                    {saysMore && (
                      <td className="max-w-56 truncate px-1 text-muted-foreground" title={padWords(t, r)} data-slot="unit-path-more">
                        {padWords(t, r).split('\n').join(' · ') || '—'}
                      </td>
                    )}
                    <td className="px-1 whitespace-nowrap" data-slot="unit-path-takes" data-tasks={said?.tasks ?? ''}>
                      {said ? (
                        <span className={cn(!said.tasks && 'text-warning')} title={said.tasks ? `${numbered(said.tasks, 'task')}, ${fmt(said.quantity)} ${paths?.processes.find((p) => p.process === said.process)?.unit ?? ''}, ${fmt(said.hours)} operating hours` : undefined}>
                          {said.tasks ? `${said.tasks.toLocaleString('en-AU')} · ${fmt(said.hours, 0)} h` : said.held_above ? 'covered above' : 'fits no blocks'}
                        </span>
                      ) : (
                        <span className="text-muted-foreground">—</span>
                      )}
                    </td>
                    </>
                    )}
                    <td className="px-0.5 whitespace-nowrap">
                      <IconButton label={`Line ${line.line} up`} disabled={k === 0} onClick={(e) => (e.stopPropagation(), move(row, -1))} data-slot="unit-path-up">
                        <ArrowUp />
                      </IconButton>
                      <IconButton label={`Line ${line.line} down`} disabled={k === n - 1} onClick={(e) => (e.stopPropagation(), move(row, 1))} data-slot="unit-path-down">
                        <ArrowDown />
                      </IconButton>
                      <IconButton label={`A copy of line ${line.line}, last on the path`} onClick={(e) => (e.stopPropagation(), duplicate(row))} data-slot="unit-path-copy">
                        <Copy />
                      </IconButton>
                      <IconButton label={`Split line ${line.line} into a line a ${(levels[0] ?? 'strip').toLowerCase()}, in its order`} onClick={(e) => (e.stopPropagation(), void edit.run('schedule.split_path_line', { schedule: view.id, row: row + 1 }))} data-slot="unit-path-split">
                        <Scissors />
                      </IconButton>
                      <IconButton label={`Take out row ${row + 1} (line ${line.line})`} onClick={(e) => (e.stopPropagation(), remove(row))} data-slot="unit-path-remove">
                        <X />
                      </IconButton>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {after.map((words, i) => (
        <div key={i} className="italic text-muted-foreground" data-slot="unit-path-after">
          {words ? `# ${words}` : ' '}
        </div>
      ))}
      {byClass.length > 0 && (
        <div className="text-muted-foreground" data-slot="unit-path-class">
          By its class {unit.cls}:{' '}
          {byClass.map((l) => `line ${fmt(l.line, l.line % 1 ? 1 : 0)} ${l.rows.map((r) => cellIn(t, t.rows[r], 'place') || 'everywhere').join(' + ')}`).join('; ')}
          , on the Paths part.
        </div>
      )}
      {!paths && why && n > 0 && <div className="text-muted-foreground">What each line takes waits for the check: {why}</div>}
      <p className="text-muted-foreground">
        Tinted cells come from a named range: changing them changes the range for every path that names it. Of the released tasks on its path, {unit.name} takes the one on its earliest line, then in that line's order; dependencies still decide when a task is released.
      </p>
    </div>
  );
}

/** A range's list for a level, whatever case its key is in; empty where it says nothing of it. */
const rangeList = (range: RangeView, level: string) => Object.entries(range.words).find(([k]) => same(k, level))?.[1] ?? '';

/** A range's words with one level's list set (an empty or `*` list taken off), in the filter's syntax. */
function rangeWordsWith(range: RangeView, level: string, list: string): string {
  const words = { ...range.words };
  const key = Object.keys(words).find((k) => same(k, level)) ?? level.toLowerCase();
  if (!list.trim() || list.trim() === '*') delete words[key];
  else words[key] = list.trim();
  return Object.entries(words)
    .map(([k, v]) => `${k}: ${v}`)
    .join('; ');
}

/** A cell of the path table: typed in, kept when left or on Enter, Esc puts it back. */
function PathCell({ value, label, placeholder, onCommit, slot, level }: { value: string; label: string; placeholder: string; onCommit: (value: string) => void; slot: string; level?: string }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  return (
    <CellInput
      value={text}
      onChange={setText}
      label={label}
      placeholder={placeholder}
      edited={text !== value}
      onBlur={(e) => {
        const w = e.currentTarget.value.trim();
        if (w !== value.trim()) onCommit(w);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') e.currentTarget.blur();
        if (e.key === 'Escape') setText(value);
      }}
      data-slot={slot}
      data-level={level}
    />
  );
}

/** A name typed for a line saved as a named range. */
function NameRange({ onSave, onCancel }: { onSave: (name: string) => void; onCancel: () => void }) {
  const [name, setName] = useState('');
  return (
    <span className="flex items-center gap-1" data-slot="unit-path-name-range">
      <TextInput size="sm" className="h-6 w-28" value={name} onChange={setName} placeholder="Name the range" label="The range's name" autoFocus onKeyDown={(e) => {
          if (e.key === 'Enter' && name.trim()) onSave(name.trim());
          if (e.key === 'Escape') onCancel();
        }} />
      <PanelButton row variant="default" disabled={!name.trim()} onClick={() => onSave(name.trim())}>
        Save
      </PanelButton>
    </span>
  );
}

/** How the level cells read, folded above the table. */
function RangeGuide({ levels }: { levels: readonly string[] }) {
  const [top, next] = [(levels[0] ?? 'strip').toLowerCase(), (levels[1] ?? 'block').toLowerCase()];
  return (
    <details className="rounded-md border border-border px-2 py-1" data-slot="unit-path-guide">
      <summary className="cursor-pointer text-muted-foreground">How the {levels.slice(0, 2).join(' and ') || 'level'} cells work</summary>
      <dl className="mt-1 grid grid-cols-[5rem_1fr] gap-x-3 gap-y-0.5">
        <dt className="font-mono">*</dt>
        <dd>all of them (an empty cell means the same)</dd>
        <dt className="font-mono">1-3</dt>
        <dd>{top}s 1, 2 and 3, dug in that order</dd>
        <dt className="font-mono">3-1</dt>
        <dd>the same {top}s the other way round: 3, then 2, then 1</dd>
        <dt className="font-mono">1-3, 8</dt>
        <dd>{top}s 1 to 3, then {top} 8</dd>
        <dt className="font-mono">B02-B05</dt>
        <dd>{next}s 2 to 5 as the table names them</dd>
      </dl>
      <p className="mt-1 text-muted-foreground">
        The order you write is the order the unit digs. <b>Along each {top}</b> finishes a {top}'s {next}s before the next {top}; <b>across the {top}s</b> takes a {next} row across every {top} first. Blocks with nothing to dig for the line's process have no task, so a range runs straight over them. For a messy edge keep the range simple and put blocks on or off the line by hand: they show in Changes as + and −.
      </p>
    </details>
  );
}

/**
 * The table's named ranges down the Equipment screen's left under the units (Equipment screen plan, decision 5): each
 * with what it says, the paths using it, and Add to the picked unit (a line naming it, last on its path).
 */
export function NamedRanges({ view, unit, edit }: { view: ScheduleSetupView; unit: PathUnit; edit: PathEdit }) {
  const ranges = useRanges(view);
  const t = view.tables.find((x) => x.part === 'paths') ?? null;
  const lines = unitLines(t, unit.name);
  // Shown once there's one: a line is saved as one from the ribbon (0149).
  if (!view.table || ranges.length === 0) return null;
  const usersOf = (r: RangeView) => {
    if (!t) return [];
    const levels = view.table?.levels ?? [];
    const who = t.rows.filter((row) => {
      const c = splitPlace(cellIn(t, row, 'place'), levels).range;
      return c === r.id || same(c, r.name);
    });
    return [...new Set(who.map((row) => cellIn(t, row, 'unit')))];
  };
  const procs = view.tables.find((x) => x.part === 'processes');
  const firstProcess = procs ? (procs.rows.map((r) => cellIn(procs, r, 'process')).find(Boolean) ?? '') : '';
  const add = (r: RangeView) => {
    if (!t) return;
    const last = lines.filter((l) => cellIn(t, t.rows[l.rows[0]], 'process')).at(-1);
    const process = last ? cellIn(t, t.rows[last.rows[0]], 'process') : firstProcess;
    const row = t.columns.map((c) => (same(c.name, 'unit') ? unit.name : same(c.name, 'line') ? String(nextLine(lines)) : same(c.name, 'process') ? process : same(c.name, 'place') ? `range: ${r.id}` : ''));
    void edit.write(t, (rows) => [...rows, row]);
  };
  return (
    <section className="flex flex-col gap-1 border-t border-border pt-2" data-slot="unit-path-ranges" data-ranges={ranges.length}>
      <h3 className="flex items-center gap-3 px-2 font-semibold">
        Named ranges <Tip words="A saved range of reserves records several paths share. It keeps the rule, not a list, so change it once and every path naming it follows. Save as a range on the ribbon saves the picked line as one." />
      </h3>
      {ranges.map((r) => {
        const users = usersOf(r);
        return (
          <div key={r.id} className="flex flex-col gap-0.5 rounded-md border border-border px-2 py-1" data-slot="unit-path-range-item" data-range={r.name}>
            <span className="font-semibold">{r.name}</span>
            <span className="text-xs text-muted-foreground">{r.said}</span>
            <span className="text-xs text-muted-foreground">{users.length ? `Used by ${users.join(', ')}` : 'Not used by a path yet'}</span>
            <span>
              <TextButton disabled={!t} onClick={() => add(r)} title={`A line naming ${r.name}, last on ${unit.name}'s path`} data-slot="unit-path-range-add">
                Add to {unit.name}
              </TextButton>
            </span>
          </div>
        );
      })}
    </section>
  );
}

/**
 * What the paths cover and why (0131, decision 13), from S5's view: each process open to every unit with a rate, or its
 * shared blocks and blocks on no path; and every line changed by hand, by what it took on and left off.
 */
function PathCover({ paths, unit }: { paths: PathsView; unit: PathUnit }) {
  const changed = paths.lines.filter((l) => l.add.length > 0 || l.leave_out.length > 0 || l.gone.length > 0);
  return (
    <section className="border-t border-border pt-2" data-slot="unit-path-cover">
      <h3 className="font-semibold">What the paths cover</h3>
      <div className="flex flex-col gap-0.5">
        {paths.processes.map((p) => (
          <div key={p.process} data-slot="unit-path-cover-process" data-process={p.process} data-gap={p.gap} data-shared={p.shared} data-open={p.open ? 'yes' : 'no'}>
            <span className="font-medium">{p.process}</span>
            <span className="text-muted-foreground">
              {': '}
              {p.open
                ? 'open: no path names it, so every unit with a rate digs it anywhere'
                : [p.shared ? `${p.shared.toLocaleString('en-AU')} block${p.shared === 1 ? '' : 's'} on more than one path (${p.shared_where})` : 'no block on two paths', p.gap ? `${p.gap.toLocaleString('en-AU')} on no path (${p.gap_where}; ${fmt(p.gap_quantity, 0)} ${p.unit})` : 'none on no path'].join('; ')}
            </span>
          </div>
        ))}
      </div>
      {changed.length > 0 && (
        <div className="mt-1 flex flex-col gap-0.5" data-slot="unit-path-cover-changes">
          <span className="text-muted-foreground">Changed by hand:</span>
          {changed.map((l) => (
            <div key={l.row} className={cn(same(l.who, unit.name) && 'font-medium')} data-slot="unit-path-cover-change" data-row={l.row}>
              {l.who} line {fmt(l.line, l.line % 1 ? 1 : 0)}: {[l.add.length ? `took on ${l.add.map(keyWhere).join(', ')}` : '', l.leave_out.length ? `left off ${l.leave_out.map(keyWhere).join(', ')}` : '', l.gone.length ? `${l.gone.length} no longer in the table` : ''].filter(Boolean).join('; ')}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
