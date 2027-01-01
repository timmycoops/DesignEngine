import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Copy, CopyPlus, Plus, Save, Split, Trash2, Undo2, X } from 'lucide-react';
import { type ClipboardEvent, type KeyboardEvent, useEffect, useMemo, useRef, useState } from 'react';
import {
  objectDetails,
  type ObjectSummary,
  type ParameterRows,
  parametersCheck,
  parametersPicked,
  type ParametersPicked,
  parametersRangeOf,
  parametersReadBy,
  parametersRows,
  type ParameterTable,
  type RangeView,
  type ReadBy,
  reservesFilterRows,
  tableRanges,
} from '@/bridge';
import { CellInput, Choice, FilterInput, IconButton, InlineField, type Menu, ok, PanelButton, refused, RightClickMenu, type Said, SaidLine, saidOfError, StatusBadge, TextInput, warning } from '@/design-system/kit';
import { type Attributes, type When, whenWords } from '@/filters';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';
import { addColumn, addRowsFor, cellEdited, columnEdited, copyText, deleteColumn, deleteRows, editColumn, fromGrid, type Grid, gridEdited, moveColumn, moveRow, parseClipboard, paste, RANGE, rangeWords, setCell, toGrid, withTable } from './parametersGrid';
import { paramLabel, tableOwning, takenBy } from './parameterRows';
import { ParameterRange } from './ParameterRange';
import { ParameterSplit } from './ParameterSplit';
import { freeName } from './newCase';
import { revisionsOf } from './objectsOnce';
import { withRanges } from './ranges';

/** Ctrl+Enter saves, as any tool panel's button. */
export const saveKey = (save: () => void) => (e: KeyboardEvent) => {
  if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    save();
  }
};

/** A cell asked for: the row (as saved, from 0) and the column; `n` counts asks, so the same again shows it again. */
export interface OpenCell {
  row: number;
  column: string;
  n: number;
}

/**
 * A parameter on its own page (decision 0157): each row a range of blocks with how many it's for, the parameter's own
 * columns across. A value is the first row's from the top that fits the block and holds that column. Edits are held, in
 * blue, until Save writes the next revision (`parameters.save`), one undo; Save and run does both where it's opened from a
 * table. A solid picked in the view lights the value it takes in each column, and says which row each comes from.
 */
export function ParameterEditor({ object, onMade, openCell, onRun, running = false }: { object: ObjectSummary; onMade: (id: string) => void; openCell: OpenCell | null; onRun?: () => void; running?: boolean }) {
  const { summary, selection, runRecord, setDraft, drafts } = useWorkspace();
  const [saved, setSaved] = useState<ParameterTable | null>(null);
  const [grid, setGrid] = useState<Grid | null>(null);
  const [savedColumns, setSavedColumns] = useState<string[]>([]);
  const [rowsPicked, setRowsPicked] = useState<Set<string>>(new Set());
  const [column, setColumn] = useState<string | null>(null);
  const [engineWhy, setEngineWhy] = useState<string | null>(null);
  const [said, setSaid] = useState<Said | null>(null);
  const [picked, setPicked] = useState<ParametersPicked | null>(null);
  const [splitting, setSplitting] = useState(false);
  // The row just added, its range box opened ready to type in.
  const [fresh, setFresh] = useState<string | null>(null);
  // The edits this grid last gave the workspace, as JSON: an edit that isn't these came from another tab.
  const mine = useRef<string | null>(null);
  // What reads each of its columns, for a column's right-click (decision 0121, decision 8).
  const [readBy, setReadBy] = useState<ReadBy | null>(null);
  useEffect(() => {
    let live = true;
    void parametersReadBy(object.id)
      .then((r) => live && setReadBy(r))
      .catch(() => live && setReadBy(null));
    return () => {
      live = false;
    };
  }, [object.id, object.revision]);
  const draft = drafts[object.id];
  const elsewhere = draft?.kind === 'table' && draft.table ? JSON.stringify(draft.table) : null;

  // The parameter as saved, read again when it's saved anew (from the Reserves case tab too); its edits laid on it.
  useEffect(() => {
    let live = true;
    void objectDetails(object.id).then((d) => {
      if (!live || d.measures.kind !== 'parameter_table') return;
      const g = toGrid(d.measures.parameters);
      setSaved(d.measures.parameters);
      setGrid(draft?.kind === 'table' && draft.table ? withTable(g, draft.table) : g);
      setSavedColumns(g.columns.map((c) => c.key));
      mine.current = elsewhere;
    });
    return () => {
      live = false;
    };
  }, [object.id, object.revision]);

  // The same edits typed in the Reserves case tab (Reserves case plan, decision 11): the grid shows them, and put back
  // there, it's as saved again.
  useEffect(() => {
    if (!saved || !grid || elsewhere === mine.current) return;
    mine.current = elsewhere;
    const g = toGrid(saved);
    setSavedColumns(g.columns.map((c) => c.key));
    setGrid(draft?.kind === 'table' && draft.table ? withTable(g, draft.table) : g);
  }, [elsewhere]);

  const checked = useMemo(() => (grid ? fromGrid(grid) : null), [grid]);
  // The engine's own check, once the grid's own checks pass.
  useEffect(() => {
    if (!checked || checked.problems.length) return setEngineWhy(null);
    let live = true;
    const t = setTimeout(() => {
      parametersCheck(checked.table)
        .then(() => live && setEngineWhy(null))
        .catch((e) => live && setEngineWhy(String(e)));
    }, 150);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [checked]);

  // The blocks each row is for, and which touch the range typed above them, as the rows stand.
  const [looked, setLooked] = useState<When>({});
  const [rows, setRows] = useState<ParameterRows | null>(null);
  const tables = revisionsOf(summary?.objects);
  const lookedText = JSON.stringify(looked);
  useEffect(() => {
    if (!checked) return;
    let live = true;
    const t = setTimeout(() => {
      parametersRows(object.id, checked.table, looked)
        .then((r) => live && setRows(r))
        .catch((e) => live && setSaid(saidOfError(e)));
    }, 150);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [object.id, checked, lookedText, tables]);

  // The last solid picked, and where it takes its values from, the rows as edited.
  const solids = useMemo(() => new Set((summary?.objects ?? []).filter((o) => o.kind === 'solid').map((o) => o.id)), [summary]);
  const pickedSolids = useMemo(() => selection.filter((s) => solids.has(s)), [selection, solids]);
  const solid = pickedSolids[pickedSolids.length - 1] ?? null;
  const readable = checked !== null && checked.problems.length === 0 && engineWhy === null;
  useEffect(() => {
    if (!checked) return;
    let live = true;
    const t = setTimeout(() => void parametersPicked(object.id, solid, readable ? checked.table : null).then((p) => live && setPicked(p)), 100);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [object.id, solid, checked, readable]);

  // What a range box suggests: the words of the table's leaves and its saved ranges, read when one is first typed in.
  const tableId = rows?.table_id ?? null;
  const [leaves, setLeaves] = useState<{ of: string; rows: Attributes[]; ranges: RangeView[] } | null>(null);
  const suggestions = () => {
    if (!tableId || leaves?.of === tableId) return;
    void Promise.all([reservesFilterRows(tableId), tableRanges(tableId)])
      .then(([of, ranges]) => setLeaves({ of: tableId, rows: of, ranges }))
      .catch(() => setLeaves({ of: tableId, rows: [], ranges: [] }));
  };
  const suggest = useMemo(() => (leaves ? (withRanges(leaves.rows, leaves.ranges) as Attributes[]) : []), [leaves]);

  // A cell asked for, once the grid is read: scrolled into sight, focused and ringed for a moment.
  const [asked, setAsked] = useState<string | null>(null);
  const gridRead = grid !== null;
  useEffect(() => {
    if (!openCell || !grid) return;
    const ri = grid.rows.findIndex((r) => r.saved === openCell.row);
    if (ri < 0) return;
    const label = `Row ${ri + 1}, ${openCell.column}`;
    setSplitting(false);
    setLooked({});
    setAsked(label);
    const frame = requestAnimationFrame(() => {
      const input = document.querySelector<HTMLInputElement>(`[data-tool-panel="parameters"] input[aria-label="${CSS.escape(label)}"]`);
      input?.scrollIntoView({ block: 'center', inline: 'center' });
      input?.focus();
      input?.select();
    });
    const t = setTimeout(() => setAsked(null), 2500);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(t);
    };
  }, [openCell?.n, gridRead]);

  // The edits as they stand, for the Dataflow tab to run on live (decision 0082); none once saved, discarded or closed.
  useEffect(() => {
    if (!grid || !saved || !checked || !gridEdited(grid, saved.rows.length, savedColumns)) {
      mine.current = null;
      return setDraft(object.id, null);
    }
    const why = checked.problems[0]?.why ?? engineWhy;
    const table = why ? null : checked.table;
    mine.current = table ? JSON.stringify(table) : null;
    setDraft(object.id, { kind: 'table', name: object.name, table, why });
  }, [checked, engineWhy, saved]);
  useEffect(() => () => setDraft(object.id, null), [object.id]);

  if (!grid || !saved || !checked) return <div className="p-3 text-muted-foreground">Opening {object.name}…</div>;

  const edited = gridEdited(grid, saved.rows.length, savedColumns);
  const why = (row: string | null, c: string) => checked.problems.find((p) => p.row === row && p.column === c)?.why ?? null;
  const blocked = checked.problems.length > 0 || engineWhy !== null;
  const values = grid.columns.filter((c) => c.kind === 'value');
  // A row of the parameter as it stands, by its place in what's checked and counted: blank rows are in neither.
  const place = new Map(checked.kept.map((key, i) => [key, i]));
  const rowAt = (i: number) => grid.rows.find((r) => r.key === checked.kept[i]);
  const here = picked?.tables.findIndex(([t]) => t === object.id) ?? -1;
  const fits = new Set(picked?.picked && here >= 0 ? picked.picked.fits[here] : []);
  const gives = (name: string) => picked?.picked?.gives[name] ?? null;
  const givenHere = (name: string, row: string) => {
    const g = gives(name);
    return !!g && g.table === here && g.row === place.get(row);
  };
  const taken = picked?.picked
    ? takenBy(values, (name) => {
        const g = gives(name);
        if (!g) return null;
        if (g.table !== here) return { value: '', from: `${picked.tables[g.table]?.[1] ?? 'another parameter'}, row ${g.row + 1}`, elsewhere: true, below: false };
        const row = rowAt(g.row);
        const c = values.find((x) => x.name === name);
        return { value: (c && row?.cells[c.key]) ?? '', from: rangeWords(row?.cells[RANGE] ?? ''), elsewhere: false, below: [...fits].some((r) => r < g.row) };
      })
    : null;
  const looking = Object.keys(looked).length > 0;
  const shown = grid.rows.filter((r) => {
    const i = place.get(r.key);
    return !looking || i === undefined || rows?.touches[i] !== false;
  });
  const numberOf = (key: string) => grid.rows.findIndex((r) => r.key === key);

  const update = (g: Grid) => {
    setGrid(g);
    setSaid(null);
  };
  const save = async (run = false) => {
    if (!edited || blocked) return;
    const reply = await runRecord('parameters.save', { table: object.id, name: object.name, content: checked.table });
    if (reply.error) return setSaid(refused(reply.error));
    setSaid(ok(picked?.dataflow ? 'Saved. Tables made before this used the last revision: run them again to see it.' : 'Saved.'));
    if (run) onRun?.();
  };
  const copyAsNew = async () => {
    // The copy belongs to the table this one does, in the same folder, so it's listed beside it.
    const objects = summary?.objects ?? [];
    const table = tableOwning(object, objects);
    const folder = String(object.attributes.folder ?? '');
    const name = freeName(`${object.name} copy`, objects.filter((o) => o.kind === 'parameter_table').map((o) => o.name));
    const reply = await runRecord('parameters.save', { name, content: checked.table, ...(table ? { belongs_to: table } : {}), ...(folder ? { folder } : {}) });
    const made = reply.record?.outputs.find((o) => o.change === 'created')?.id;
    if (!made) return setSaid(refused(reply.error ?? 'not copied'));
    onMade(made);
  };
  const discard = () => {
    const g = toGrid(saved);
    setGrid(g);
    setSavedColumns(g.columns.map((c) => c.key));
    setRowsPicked(new Set());
    setColumn(null);
    setSaid(null);
  };
  const addRow = () => {
    const first = grid.rows.findIndex((r) => rowsPicked.has(r.key));
    const { grid: g, added } = addRowsFor(grid, [''], Math.max(first, 0));
    update(g);
    setLooked({});
    setFresh(added[0]);
  };
  // Blocks picked on the pit: the rows that keep exactly them, at the top, so they're read before the wider ones.
  const addForPicked = async () => {
    try {
      const ranges = await parametersRangeOf(object.id, pickedSolids);
      const { grid: g, added } = addRowsFor(grid, ranges);
      update(g);
      setLooked({});
      setRowsPicked(new Set(added));
      setSaid(ok(`${ranges.length === 1 ? `A row for ${rangeWords(ranges[0])}` : `${ranges.length} rows for the blocks picked`}, at the top so it's read first: type its values.`));
    } catch (e) {
      setSaid(saidOfError(e));
    }
  };
  const onPaste = (row: string, c: string) => (e: ClipboardEvent<HTMLElement>) => {
    const text = e.clipboardData.getData('text/plain');
    if (!/[\t\n]/.test(text.replace(/\r?\n$/, ''))) return;
    e.preventDefault();
    const { grid: g, cut } = paste(grid, row, c, parseClipboard(text));
    update(g);
    if (cut) setSaid(warning(`${cut} pasted cell${cut === 1 ? '' : 's'} past the last column left out`));
  };
  // Enter goes down a row, Shift+Enter up, as in a sheet; Tab goes across.
  const goTo = (r: number, c: number) => {
    const next = document.querySelector<HTMLElement>(`[data-tool-panel="parameters"] [data-cell="${r}:${c}"]`);
    next?.focus();
    if (next instanceof HTMLInputElement) next.select();
  };
  const onCellKey = (r: number, c: number) => (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key !== 'Enter' || e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    goTo(r + (e.shiftKey ? -1 : 1), c);
  };
  const toggleRow = (key: string, add: boolean) =>
    setRowsPicked((s) => {
      const next = new Set(add ? s : []);
      if (s.has(key) && (add || s.size === 1)) next.delete(key);
      else next.add(key);
      return next;
    });
  const copyRows = () =>
    void navigator.clipboard.writeText(copyText(grid, rowsPicked.size ? rowsPicked : null)).then(() => {
      const n = rowsPicked.size || grid.rows.length;
      setSaid(ok(`${n} row${n === 1 ? '' : 's'} copied with the headings, to paste into Excel`));
    });
  const setFolder = async (folder: string) => {
    if (folder.trim() === String(object.attributes.folder ?? '')) return;
    const reply = await runRecord('object.set_attributes', { cells: [{ object: object.id, attribute: 'folder', value: folder.trim() || null }] });
    if (reply.error) setSaid(refused(reply.error));
  };
  const readersOf = (name: string) => readBy?.columns.find((x) => x.column === name)?.read_by ?? null;
  const sayReaders = (name: string) => {
    const readers = readersOf(name);
    setSaid(readers?.length ? ok(`${paramLabel(name)} is read by ${readers.join(', ')}`) : warning(`No step, field or script names ${name}`));
  };
  const one = rowsPicked.size === 1 ? [...rowsPicked][0] : null;
  // A row's or a column's right-click (decision 0121, decision 8): its moves, what reads it, out.
  const menuFor = (target: HTMLElement): Menu | null => {
    const c = values.find((x) => x.key === target.closest('th[data-param]')?.getAttribute('data-key'));
    if (c)
      return {
        kind: 'parameter',
        title: `${paramLabel(c.name)}${c.unit ? `, ${c.unit}` : ''}`,
        lines: [
          { label: 'Name, unit and kind…', act: () => setColumn(c.key) },
          { label: 'Which steps read it', act: () => sayReaders(c.name), off: readersOf(c.name) === null && 'Not saved yet, or still reading' },
          'line',
          { label: 'Move left', act: () => update(moveColumn(grid, c.key, -1)) },
          { label: 'Move right', act: () => update(moveColumn(grid, c.key, 1)) },
          { label: 'Take this column out', act: () => update(deleteColumn(grid, c.key)) },
        ],
      };
    const key = target.closest('tr[data-row]')?.getAttribute('data-key');
    const r = grid.rows.find((x) => x.key === key);
    if (!r) return null;
    const at = numberOf(r.key);
    return {
      kind: 'parameter-row',
      title: rangeWords(r.cells[RANGE] ?? ''),
      lines: [
        { label: 'Add a row above', act: () => { const made = addRowsFor(grid, [''], at); update(made.grid); setFresh(made.added[0]); } },
        'line',
        { label: 'Move up (read earlier)', act: () => update(moveRow(grid, r.key, -1)), off: at === 0 && "It's read first already" },
        { label: 'Move down (read later)', act: () => update(moveRow(grid, r.key, 1)), off: at === grid.rows.length - 1 && "It's read last already" },
        { label: 'Take this row out', act: () => update(deleteRows(grid, new Set([r.key]))) },
      ],
    };
  };
  const at = values.find((c) => c.key === column) ?? null;

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col" onKeyDown={saveKey(() => void save())} data-slot="parameter-editor">
      <div className="flex shrink-0 flex-wrap items-center gap-x-2 gap-y-1 border-b border-border px-3 py-1.5">
        <span className="text-sm font-semibold">{object.name}</span>
        {picked?.dataflow && <span className="text-muted-foreground">read by {picked.dataflow}</span>}
        {edited && <StatusBadge tone="edited">edited</StatusBadge>}
        <InlineField label="Folder">
          <TextInput
            key={String(object.attributes.folder ?? '')}
            size="sm"
            className="w-28"
            defaultValue={String(object.attributes.folder ?? '')}
            placeholder="none"
            label="The folder this parameter is kept in"
            title={edited ? 'Save or discard the edits first' : 'The folder this parameter is kept in; blank for none'}
            disabled={edited}
            onBlur={(e) => void setFolder(e.target.value)}
            onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
          />
        </InlineField>
        <span className="ml-auto flex items-center gap-1">
          <PanelButton row variant="ghost" disabled={!edited} onClick={discard} title="Put the parameter back as saved">
            <Undo2 className="size-3.5" /> Discard
          </PanelButton>
          <PanelButton variant={onRun ? 'outline' : 'default'} row disabled={!edited || blocked} onClick={() => void save()} title="Save as its next revision (Ctrl+Enter); one undo">
            <Save className="size-3.5" /> Save
          </PanelButton>
          {onRun && (
            <PanelButton variant="default" row disabled={!edited || blocked || running} onClick={() => void save(true)} title="Save as its next revision, then run the table" data-slot="parameters-save-run">
              Save and run
            </PanelButton>
          )}
        </span>
      </div>
      {splitting ? (
        <ParameterSplit
          id={object.id}
          name={object.name}
          units={Object.fromEntries(saved.columns.map((c) => [c.name, c.unit ?? '']))}
          onDone={(made) => {
            setSplitting(false);
            if (made) setSaid(ok(made));
          }}
        />
      ) : (
        <>
          <div className="flex shrink-0 flex-wrap items-center gap-1 border-b border-border px-3 py-1.5">
            <PanelButton row onClick={addRow} title="A row for a range you type, at the top so it's read first, or above the row picked" data-slot="parameter-add-row">
              <Plus className="size-3.5" /> Row
            </PanelButton>
            <PanelButton row disabled={pickedSolids.length === 0} onClick={() => void addForPicked()} title={pickedSolids.length ? `A row for the ${pickedSolids.length} solid${pickedSolids.length === 1 ? '' : 's'} picked in the view` : 'Pick blocks in the view first'} data-slot="parameter-add-picked">
              Add row for these{pickedSolids.length ? ` ${pickedSolids.length}` : ''}
            </PanelButton>
            <PanelButton
              row
              onClick={() => {
                const g = addColumn(grid);
                update(g);
                setColumn(g.columns[g.columns.length - 1].key);
              }}
              title="A column of this parameter's own"
              data-slot="parameter-add-column"
            >
              <Plus className="size-3.5" /> Column
            </PanelButton>
            {rowsPicked.size > 0 && (
              <span className="flex items-center gap-0.5" data-slot="parameter-row-tools">
                <IconButton label="Move the row up (read earlier)" disabled={!one} onClick={() => one && update(moveRow(grid, one, -1))}>
                  <ArrowUp />
                </IconButton>
                <IconButton label="Move the row down (read later)" disabled={!one} onClick={() => one && update(moveRow(grid, one, 1))}>
                  <ArrowDown />
                </IconButton>
                <IconButton label={rowsPicked.size === 1 ? 'Take the row out' : `Take the ${rowsPicked.size} rows out`} onClick={() => (update(deleteRows(grid, rowsPicked)), setRowsPicked(new Set()))}>
                  <Trash2 />
                </IconButton>
              </span>
            )}
            <span className="ml-auto flex items-center gap-1">
              <PanelButton row variant="ghost" onClick={copyRows} title="Copy the rows picked, or all of them, with the headings, to paste into Excel">
                <Copy className="size-3.5" /> Copy
              </PanelButton>
              <PanelButton row variant="ghost" disabled={blocked} onClick={() => void copyAsNew()} title="Save this as a new parameter of the same table, as it stands" data-slot="parameter-copy">
                <CopyPlus className="size-3.5" /> Copy as new
              </PanelButton>
              <PanelButton row variant="ghost" disabled={edited || saved.columns.length < 2} onClick={() => setSplitting(true)} title={edited ? 'Save or discard the edits first' : 'Make this table into parameters of their own columns, every block keeping its values'} data-slot="parameter-split-open">
                <Split className="size-3.5" /> Split…
              </PanelButton>
            </span>
          </div>
          {at && (
            <div className="flex shrink-0 flex-wrap items-center gap-2 border-b border-border bg-muted/30 px-3 py-1.5" data-slot="parameter-column">
              <InlineField label="Column">
                <CellInput value={at.name} label="Name of the column" edited={at.was === null || at.was.name !== at.name} why={why(null, at.key)} className="w-40 border-input bg-input/20" autoFocus={at.was === null} onFocus={(e) => at.was === null && e.currentTarget.select()} onChange={(name) => update(editColumn(grid, at.key, { name }))} />
              </InlineField>
              <InlineField label="Unit">
                <CellInput value={at.unit} label={`Unit of ${at.name}`} edited={at.was === null || at.was.unit !== at.unit} className="w-16 border-input bg-input/20" onChange={(unit) => update(editColumn(grid, at.key, { unit }))} />
              </InlineField>
              <Choice label="What the column holds" value={at.text ? 'words' : 'numbers'} options={['numbers', 'words'] as const} labels={{ numbers: 'Numbers', words: 'Words' }} onChange={(v) => update(editColumn(grid, at.key, { text: v === 'words' }))} />
              <span className="flex items-center">
                <IconButton label="Move the column left" onClick={() => update(moveColumn(grid, at.key, -1))}>
                  <ArrowLeft />
                </IconButton>
                <IconButton label="Move the column right" onClick={() => update(moveColumn(grid, at.key, 1))}>
                  <ArrowRight />
                </IconButton>
                <IconButton label="Take the column out" onClick={() => (update(deleteColumn(grid, at.key)), setColumn(null))}>
                  <Trash2 />
                </IconButton>
              </span>
              {at.note && <span className="min-w-0 truncate text-muted-foreground" title={at.note}>{at.note}</span>}
              <IconButton label="Close the column" className="ml-auto" onClick={() => setColumn(null)}>
                <X />
              </IconButton>
            </div>
          )}
          <div className="min-h-0 flex-1 overflow-auto">
            <div className="flex flex-wrap items-center gap-2 px-3 pt-2" onFocus={suggestions}>
              <span className="text-muted-foreground">Filter rows</span>
              <FilterInput rows={suggest} value={looked} onChange={setLooked} label="Show only the rows that touch a range" className="w-64" />
              {looking && (
                <span className="text-muted-foreground" data-slot="parameter-touching">
                  {shown.length} of {grid.rows.length} touch {whenWords(looked)}
                </span>
              )}
            </div>
            {(said || engineWhy || checked.problems.length > 0 || (rows && rows.said.length > 0)) && (
              <div className="flex flex-col gap-0.5 px-3 pt-2">
                {checked.problems.length > 0 && <div className="text-destructive">{checked.problems.length === 1 ? checked.problems[0].why : `${checked.problems.length} cells can't be saved as they are: ${checked.problems[0].why}, …`}</div>}
                {engineWhy && <div className="text-destructive">{engineWhy}</div>}
                {rows?.said.map((s) => (
                  <div key={s} className="text-warning">
                    {s}
                  </div>
                ))}
                <SaidLine said={said} slot="parameters-said" />
              </div>
            )}
            <RightClickMenu menuFor={menuFor}>
              <table className="mx-3 mt-2 border-separate border-spacing-0" data-slot="parameters-grid">
                <thead className="sticky top-0 z-20 bg-card">
                  <tr>
                    <th className="sticky left-0 z-10 w-7 border-b border-border bg-card" aria-label="Row" />
                    <th className="sticky left-7 z-10 min-w-56 border-b border-border bg-card px-1.5 py-1 text-left font-semibold">Range</th>
                    {values.map((c) => (
                      <th key={c.key} data-param={c.name} data-key={c.key} className={cn('min-w-20 border-b border-border px-0.5 py-0.5 font-normal', c.key === column && 'bg-selection')}>
                        <button
                          type="button"
                          className={cn('w-full rounded-sm px-1.5 py-0.5 hover:bg-accent', c.text ? 'text-left' : 'text-right', columnEdited(c) && 'text-edited', why(null, c.key) && 'text-destructive')}
                          title={why(null, c.key) ?? `${c.name}${c.note ? `: ${c.note}` : ''}. Click for its name, unit and what it holds`}
                          onClick={() => setColumn(c.key === column ? null : c.key)}
                        >
                          <span className="font-semibold">{paramLabel(c.name) || 'No name'}</span>
                          {c.unit && <span className="text-muted-foreground">, {c.unit}</span>}
                        </button>
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {shown.map((r) => {
                    const ri = numberOf(r.key);
                    const i = place.get(r.key);
                    const fit = i !== undefined && fits.has(i);
                    const range = r.cells[RANGE] ?? '';
                    return (
                      <tr key={r.key} data-row={ri + 1} data-key={r.key} data-fits={fit || undefined} className={cn('group/row', rowsPicked.has(r.key) && 'bg-accent')}>
                        <td className={cn('sticky left-0 z-10 border-b border-border bg-card text-center align-middle', rowsPicked.has(r.key) && 'bg-accent')}>
                          <button
                            type="button"
                            className={cn('size-6 rounded-sm text-muted-foreground tabular-nums hover:bg-accent hover:text-foreground', fit && 'font-semibold text-primary', r.saved === null && 'text-edited')}
                            title={`Row ${ri + 1}, read ${ri === 0 ? 'first' : `after row ${ri}`}${fit ? '; the picked block fits it' : ''}. Click to pick, Ctrl+click to add`}
                            aria-pressed={rowsPicked.has(r.key)}
                            onClick={(e) => toggleRow(r.key, e.ctrlKey || e.metaKey)}
                          >
                            {ri + 1}
                          </button>
                        </td>
                        <td data-slot="parameter-range-cell" className={cn('sticky left-7 z-10 max-w-80 border-b border-border bg-card py-0.5 align-middle', rowsPicked.has(r.key) && 'bg-accent')} onPasteCapture={onPaste(r.key, RANGE)}>
                          <ParameterRange
                            value={range}
                            label={`Row ${ri + 1}, range`}
                            count={i === undefined ? null : (rows?.blocks[i] ?? null)}
                            counted={rows?.counted ?? 'row'}
                            rows={suggest}
                            edited={cellEdited(r, grid.columns[0])}
                            why={why(r.key, RANGE)}
                            start={fresh === r.key}
                            cell={`${ri}:0`}
                            onOpen={() => {
                              suggestions();
                              setFresh(null);
                            }}
                            onChange={(text) => update(setCell(grid, r.key, RANGE, text))}
                            onEnter={(up) => requestAnimationFrame(() => goTo(ri + (up ? -1 : 0), up ? 0 : 1))}
                          />
                        </td>
                        {values.map((c, ci) => {
                          const label = `Row ${ri + 1}, ${c.name}`;
                          const blank = (r.cells[c.key] ?? '').trim() === '';
                          return (
                            <td key={c.key} className="border-b border-border px-0.5 py-0.5 align-middle">
                              <CellInput
                                value={r.cells[c.key] ?? ''}
                                label={label}
                                data-cell={`${ri}:${ci + 1}`}
                                data-asked={asked === label ? 'yes' : undefined}
                                className={cn(asked === label && 'ring-2 ring-primary', blank && 'placeholder:text-muted-foreground')}
                                numeric={!c.text}
                                placeholder="–"
                                edited={cellEdited(r, c)}
                                why={why(r.key, c.key)}
                                picked={givenHere(c.name, r.key)}
                                onChange={(text) => update(setCell(grid, r.key, c.key, text))}
                                onPaste={onPaste(r.key, c.key)}
                                onKeyDown={onCellKey(ri, ci + 1)}
                              />
                            </td>
                          );
                        })}
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </RightClickMenu>
            {shown.length === 0 && <p className="px-3 py-2 text-muted-foreground">{looking ? `No row touches ${whenWords(looked)}.` : 'No rows yet: add one for a range, or for everywhere.'}</p>}
            {taken && (
              <p className="mx-3 mt-3 rounded border-l-2 border-primary bg-selection/50 px-2.5 py-1.5" data-slot="parameters-picked">
                <span>{picked?.place}: </span>
                {taken.taken.map((t, k) => (
                  <span key={`${t.from}:${t.elsewhere}`}>
                    {k > 0 && ' '}
                    {t.values.map((v, j) => (
                      <span key={v.label}>
                        {j > 0 && ', '}
                        {k === 0 && j === 0 ? v.label.toLowerCase() : j === 0 ? v.label : v.label.toLowerCase()} {v.value && <b>{`${v.value}${v.unit ? ` ${v.unit}` : ''}`}</b>}
                      </span>
                    ))}
                    {t.elsewhere ? ` from ${t.from}, read before this one.` : t.from === 'Everywhere' ? ' from Everywhere' : ` from the row ${t.from}`}
                    {!t.elsewhere && (t.below ? ', as the rows above leave it blank.' : '.')}
                  </span>
                ))}
                {taken.none.length > 0 && ` Nothing gives it ${taken.none.join(', ')}.`}
              </p>
            )}
            <p className="px-3 py-2 text-muted-foreground">The first row from the top that fits a block and has a value in the column gives it. Blank is not set here: a row below gives it. Paste cells from Excel into any cell.</p>
            <ReadByList table={object.id} revision={object.revision} />
          </div>
        </>
      )}
    </div>
  );
}

/**
 * What reads this parameter table (Table setup plan, decision 4): every dataflow, add-on, reserves table and calculated
 * column, through `p` (its place in their list) or by name; then each parameter, who names it, and the tables read
 * before this one that have it too. A parameter nothing names is marked: no built-in step, field or script reads it.
 */
function ReadByList({ table, revision }: { table: string; revision: number }) {
  const { summary } = useWorkspace();
  const [readBy, setReadBy] = useState<ReadBy | null>(null);
  const changed = revisionsOf(summary?.objects);
  useEffect(() => {
    let live = true;
    void parametersReadBy(table)
      .then((r) => live && setReadBy(r))
      .catch(() => live && setReadBy(null));
    return () => {
      live = false;
    };
  }, [table, revision, changed]);
  if (!readBy) return null;
  const unread = readBy.columns.filter((c) => c.read_by.length === 0);
  const shadowed = readBy.columns.filter((c) => c.shadowed_by.length > 0);
  return (
    <section className="space-y-1 px-3 pb-3" data-slot="read-by">
      <div className="font-semibold">Read by</div>
      {readBy.readers.length === 0 ? (
        <p className="text-muted-foreground">Nothing reads this table yet: add it to a dataflow's parameter tables, a table's setup, or look it up by name.</p>
      ) : (
        <ul className="space-y-0.5">
          {readBy.readers.map((r, i) => (
            <li key={i} data-reader={r.name}>
              <span className="text-muted-foreground">{r.kind}</span> {r.name} <span className="text-muted-foreground">· {r.how}</span>
            </li>
          ))}
        </ul>
      )}
      {readBy.readers.length > 0 && unread.length > 0 && (
        <p className="text-warning" data-slot="read-by-unread">
          No step, field or script names {unread.map((c) => c.column).join(', ')}.
        </p>
      )}
      {shadowed.length > 0 && (
        <p className="text-muted-foreground" data-slot="read-by-shadowed">
          Read first from a table before this one, where its rows fit: {shadowed.map((c) => `${c.column} (${c.shadowed_by.join(', ')})`).join('; ')}.
        </p>
      )}
    </section>
  );
}
