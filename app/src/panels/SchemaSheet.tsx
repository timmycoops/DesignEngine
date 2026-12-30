import { GripVertical } from 'lucide-react';
import { type ClipboardEvent, type KeyboardEvent, useEffect, useMemo, useState } from 'react';
import { tableModel, tableSchemaCheck, tableSchemaFromText, tableSchemaText } from '@/bridge';
import { Choice, KitDialog, ok, PanelButton, refused, type Said, SaidLine, saidOf, saidOfError, Select, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';
import { numbered } from './format';
import {
  blankRow,
  cellText,
  CHOICES,
  type Column,
  COLUMNS,
  changeCounts,
  copyFrom,
  countWords,
  fillDown,
  found,
  HEADS,
  moveRow,
  pasteCells,
  rowState,
  schemaChange,
  setCell,
  setPicked,
  type SheetRow,
  sheetOf,
  sheetProblems,
  toTsv,
} from './schemaRows';

/** Cells typed in, as against picked from a list. */
const TYPED: readonly Column[] = ['name', 'unit', 'weight'];

/**
 * Edit schema (decision 0118, decision 6; the Levels and fields plan's workstream 3): a table's whole schema as one
 * sheet, a row a level then a row a field. Type over a cell; Find picks many and one cell sets them all; Ctrl+D fills
 * down; drag ⋮ to reorder; Delete takes the picked rows out; a row added at the end; Ctrl+C and Ctrl+V to and from Excel
 * with the same columns; Copy from a table…. Nothing is written until Apply: the engine checks the whole change as it's
 * made, said under the sheet, and Apply runs `table.schema` once, one undo.
 */
export function SchemaSheet({ table, name, onClose }: { table: string; name: string; onClose: () => void }) {
  const { runRecord, summary } = useWorkspace();
  const [before, setBefore] = useState<SheetRow[]>([]);
  const [rows, setRows] = useState<SheetRow[]>([]);
  const [picked, setPick] = useState<Set<string>>(new Set());
  const [anchor, setAnchor] = useState<number | null>(null);
  const [focus, setFocus] = useState<{ row: number; column: Column } | null>(null);
  const [find, setFind] = useState('');
  const [said, setSaid] = useState<Said | null>(null);
  const [check, setCheck] = useState<{ ok: boolean; text: string } | null>(null);
  const [drag, setDrag] = useState<number | null>(null);
  // The row just added by typing at the end, its name cell taking the typing on.
  const [fresh, setFresh] = useState<string | null>(null);
  // The Text view (workstream 4): the schema a line a field, as read from the table, as typed, and the engine's reading.
  const [mode, setMode] = useState<'sheet' | 'text'>('sheet');
  const [text, setText] = useState('');
  const [textFrom, setTextFrom] = useState('');
  const [brief, setBrief] = useState('');
  const [textCheck, setTextCheck] = useState<{ ok: boolean; text: string; schema?: Record<string, unknown> } | null>(null);
  // The reserves dataflow that gives its levels their default words, and those levels (decision 0129): shown, not typed.
  const [defaultsFrom, setDefaultsFrom] = useState<[string, string[]] | null>(null);

  const load = () =>
    tableModel(table)
      .then((m) => {
        setDefaultsFrom(m.defaults_from);
        const r = sheetOf(m);
        setBefore(r);
        setRows(r);
        setPick(new Set());
      })
      .catch((e) => setSaid(saidOfError(e)));
  const loadText = () =>
    tableSchemaText(table)
      .then((t) => {
        setText(t.text);
        setTextFrom(t.text);
        setBrief(t.brief);
        setTextCheck(null);
      })
      .catch((e) => setSaid(saidOfError(e)));
  useEffect(() => {
    void load();
    if (mode === 'text') void loadText();
  }, [table]);

  const counts = useMemo(() => changeCounts(rows, before), [rows, before]);
  const local = useMemo(() => sheetProblems(rows), [rows]);
  const change = useMemo(() => schemaChange(rows, before), [rows, before]);
  // The engine checks the whole change on a copy as it's made: what Apply would do, or the row it refuses.
  useEffect(() => {
    if (!counts.any || local.length > 0) return setCheck(null);
    let live = true;
    const wait = setTimeout(() => {
      tableSchemaCheck(table, { ...change })
        .then((s) => live && setCheck({ ok: true, text: s.length ? s.join('; ') : 'nothing changes' }))
        .catch((e) => live && setCheck({ ok: false, text: String(e) }));
    }, 250);
    return () => {
      live = false;
      clearTimeout(wait);
    };
  }, [change, counts.any, local.length, table]);

  const showText = () => {
    if (counts.any) return setSaid(refused('Apply or Undo all the sheet’s changes first: the text is read from the table as it stands.'));
    setSaid(null);
    setMode('text');
    void loadText();
  };
  const showSheet = () => {
    if (text !== textFrom) return setSaid(refused('Apply or Undo all the text’s changes first: the sheet is read from the table as it stands.'));
    setSaid(null);
    setMode('sheet');
  };
  const textChanged = mode === 'text' && text !== textFrom;
  // The text read as one change and checked on a copy as it's typed: what Apply would do, or the line it refuses.
  useEffect(() => {
    if (!textChanged) return setTextCheck(null);
    let live = true;
    const wait = setTimeout(() => {
      tableSchemaFromText(table, text)
        .then((r) => live && setTextCheck({ ok: true, text: r.said.length ? r.said.join('; ') : 'nothing changes', schema: r.schema }))
        .catch((e) => live && setTextCheck({ ok: false, text: String(e) }));
    }, 250);
    return () => {
      live = false;
      clearTimeout(wait);
    };
  }, [text, textChanged, table]);
  const copyForAi = async () => {
    await navigator.clipboard.writeText(brief.replace(textFrom, text));
    setSaid(ok('The schema and how to write it copied: paste it to an AI, then paste its answer back over the text'));
  };
  const applyText = async () => {
    if (!textCheck?.schema) return;
    try {
      const reply = await runRecord('table.schema', textCheck.schema);
      setSaid(saidOf(reply));
      if (!reply.error) await Promise.all([load(), loadText()]);
    } catch (e) {
      setSaid(saidOfError(e));
    }
  };
  const problems = (list: string[], done: string) => setSaid(list.length ? refused(`${list.length} not set: ${list.slice(0, 3).join('; ')}${list.length > 3 ? '…' : ''}`) : done ? ok(done) : null);
  const edit = (at: number, column: Column, text: string) => {
    const row = rows[at];
    if (picked.has(row.key) && picked.size > 1) {
      const set = setPicked(rows, picked, column, text);
      setRows(set.rows);
      return problems(set.problems, '');
    }
    const next = setCell(row, column, text);
    if (typeof next === 'string') return setSaid(refused(next));
    setRows(rows.map((r, i) => (i === at ? next : r)));
    setSaid(null);
  };
  const pickRow = (at: number, how: { ctrl: boolean; shift: boolean }) => {
    const key = rows[at].key;
    if (how.shift && anchor !== null) {
      const [a, b] = anchor < at ? [anchor, at] : [at, anchor];
      setPick(new Set(rows.slice(a, b + 1).map((r) => r.key)));
      return;
    }
    const next = new Set(how.ctrl ? picked : []);
    if (how.ctrl && next.has(key)) next.delete(key);
    else next.add(key);
    setPick(next);
    setAnchor(at);
  };
  const findPick = (words: string) => {
    setFind(words);
    setPick(found(rows, words));
  };
  const takeOut = () => {
    if (picked.size === 0) return;
    const gone = rows.filter((r) => picked.has(r.key));
    setRows(rows.filter((r) => !picked.has(r.key)));
    setPick(new Set());
    const withData = gone.filter((r) => r.was !== null && !r.level);
    setSaid(ok(`${gone.map((r) => r.name || 'a blank row').join(', ')} taken out${withData.length ? ': their values go on Apply' : ''}`));
  };
  const copyOut = async (only: boolean) => {
    const out = only && picked.size > 0 ? rows.filter((r) => picked.has(r.key)) : rows;
    await navigator.clipboard.writeText(toTsv(out));
    setSaid(ok(`${numbered(out.length, 'row')} copied with the headings: paste them into Excel`));
  };
  const pasteIn = (text: string) => {
    const at = focus ?? { row: rows.length, column: 'name' as Column };
    const set = pasteCells(rows, at, text);
    setRows(set.rows);
    problems(set.problems, `pasted from ${HEADS[at.column]} on row ${at.row + 1}`);
  };
  const onPaste = (e: ClipboardEvent) => {
    const text = e.clipboardData.getData('text/plain');
    // A word typed into one cell pastes as any text does; lines or tabs are Excel's, laid over the sheet.
    if (!/[\t\n]/.test(text)) return;
    e.preventDefault();
    pasteIn(text);
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const inCell = e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'd') {
      e.preventDefault();
      if (!focus) return setSaid(refused('Click a cell first: Ctrl+D fills its column down the picked rows.'));
      const set = fillDown(rows, picked, focus.column);
      setRows(set.rows);
      problems(set.problems, `${HEADS[focus.column]} filled down ${Math.max(0, picked.size - 1)} rows`);
    } else if (e.key === 'Delete' && !inCell) {
      e.preventDefault();
      takeOut();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'c' && !inCell && picked.size > 0) {
      e.preventDefault();
      void copyOut(true);
    }
  };
  const copyTable = async (id: string) => {
    const other = summary?.objects.find((o) => o.id === id);
    if (!other) return;
    try {
      const set = copyFrom(rows, sheetOf(await tableModel(id)));
      setRows(set.rows);
      setSaid(ok(`From ${other.name}: ${set.set} rows set, ${set.added} added. Apply to keep them.`));
    } catch (e) {
      setSaid(saidOfError(e));
    }
  };
  const apply = async () => {
    try {
      const reply = await runRecord('table.schema', { table, ...change });
      setSaid(saidOf(reply));
      if (!reply.error) await load();
    } catch (e) {
      setSaid(saidOfError(e));
    }
  };

  const others = (summary?.objects ?? []).filter((o) => o.kind === 'table' && o.id !== table);
  const firstField = rows.findIndex((r) => !r.level);
  const ready = counts.any && local.length === 0 && check?.ok === true;
  return (
    <KitDialog
      open
      onClose={onClose}
      width={1180}
      title={`Schema of ${name}`}
      line={
        mode === 'sheet'
          ? 'A row a level, then a row a field. Type over a cell, or pick many (Find, Ctrl or Shift on ⋮) and set them from one. Ctrl+D fills down, Delete takes rows out, Ctrl+C and Ctrl+V go to and from Excel. Nothing is written until Apply.'
          : 'The levels on one line, then a line a field: what it holds, its unit, basis, how it adds up and what fills it. A field left out is taken out; was renames. Copy for AI takes the text and how to write it. Nothing is written until Apply.'
      }
      aside={<SaidLine said={said} inline slot="schema-said" />}
      foot={
        mode === 'text' ? (
          <>
            <span className={cn('mr-auto min-w-0 truncate text-xs', textCheck && !textCheck.ok ? 'text-destructive' : 'text-muted-foreground')} data-slot="schema-text-check" title={textCheck?.text}>
              {!textChanged ? 'No changes.' : textCheck ? (textCheck.ok ? `Checked: ${textCheck.text}.` : `Refused: ${textCheck.text}`) : 'Checking…'}
            </span>
            <PanelButton disabled={!textChanged} onClick={() => (setText(textFrom), setSaid(null))} data-slot="schema-undo-all">
              Undo all
            </PanelButton>
            <PanelButton onClick={onClose}>Close</PanelButton>
            <PanelButton variant="default" disabled={!textChanged || !textCheck?.schema} onClick={() => void applyText()} data-slot="schema-apply">
              Apply
            </PanelButton>
          </>
        ) : (
          <>
          <span className={cn('mr-auto min-w-0 truncate text-xs', check && !check.ok ? 'text-destructive' : 'text-muted-foreground')} data-slot="schema-check" title={check?.text}>
            {countWords(counts)}.{' '}
            {local.length > 0 ? <span className="text-destructive">{local.join('; ')}</span> : check ? (check.ok ? `Checked: ${check.text}.` : `Refused: ${check.text}`) : counts.any ? 'Checking…' : ''}
          </span>
          <PanelButton disabled={!counts.any} onClick={() => (setRows(before), setPick(new Set()), setSaid(null))} data-slot="schema-undo-all">
            Undo all
          </PanelButton>
          <PanelButton onClick={onClose}>Close</PanelButton>
          <PanelButton variant="default" disabled={!ready} onClick={() => void apply()} data-slot="schema-apply">
            {applyWords(counts)}
          </PanelButton>
          </>
        )
      }
    >
      <div className="flex min-h-0 flex-col gap-2 text-xs" onKeyDown={onKeyDown} onPaste={onPaste} data-slot="schema-sheet">
        <div className="flex flex-wrap items-center gap-2">
          <Choice
            value={mode}
            options={['sheet', 'text'] as const}
            labels={{ sheet: 'Sheet', text: 'Text' }}
            label="The schema as a sheet, a row a field, or as text, a line a field"
            onChange={(m) => (m === 'text' ? showText() : showSheet())}
          />
          {mode === 'text' ? (
            <span className="ml-auto flex flex-wrap items-center gap-1">
              <PanelButton row onClick={() => void copyForAi()} title="The text with how to write it, to paste to an AI; paste its answer back over the text" data-slot="schema-copy-ai">
                Copy for AI
              </PanelButton>
            </span>
          ) : (
          <>
          <TextInput className="w-56" value={find} onChange={findPick} label="Find: picks every row whose name holds it" placeholder="Find: ash picks every ash field" data-slot="schema-find" />
          <span className="text-muted-foreground" data-slot="schema-picked">
            {picked.size === 0 ? 'none picked' : `${picked.size} row${picked.size === 1 ? '' : 's'} picked: a cell typed in one sets them all`}
          </span>
          <span className="ml-auto flex flex-wrap items-center gap-1">
            {others.length > 0 && (
              <Select className="h-7 w-48" aria-label="Copy levels and field settings from another table" value="" onChange={(e) => e.target.value && void copyTable(e.target.value)} data-slot="schema-copy-from">
                <option value="">Copy from a table…</option>
                {others.map((o) => (
                  <option key={o.id} value={o.id}>
                    {o.name}
                  </option>
                ))}
              </Select>
            )}
            <PanelButton row onClick={() => void copyOut(false)} title="The whole sheet, with its headings, for Excel" data-slot="schema-copy-excel">
              Copy to Excel
            </PanelButton>
            <PanelButton
              row
              onClick={() =>
                void navigator.clipboard
                  .readText()
                  .then(pasteIn)
                  .catch(() => setSaid(refused('The clipboard can’t be read from here: click a cell and press Ctrl+V.')))
              }
              title="Cells copied in Excel laid over the sheet from the cell clicked, or added at the end"
              data-slot="schema-paste-excel"
            >
              Paste from Excel
            </PanelButton>
          </span>
          </>
          )}
        </div>
        {mode === 'text' ? (
          <textarea
            className={cn('h-[60vh] w-full rounded-md border border-input bg-input/20 p-2 font-mono text-xs leading-5 outline-none focus-visible:border-ring', textCheck && !textCheck.ok && 'border-destructive')}
            aria-label="The schema as text, a line a field"
            spellCheck={false}
            value={text}
            onChange={(e) => setText(e.target.value)}
            data-slot="schema-text"
          />
        ) : (
        <div className="max-h-[60vh] min-h-0 overflow-auto rounded border border-border">
          <table className="w-full border-separate border-spacing-0" data-slot="schema-rows">
            <thead className="sticky top-0 z-10 bg-card text-left text-[11px] text-muted-foreground">
              <tr>
                <th className="w-10 border-b border-border px-1 py-1" />
                {COLUMNS.map((c) => (
                  <th key={c} className="border-b border-border px-1 py-1 font-semibold">
                    {HEADS[c]}
                  </th>
                ))}
                <th className="w-16 border-b border-border px-1 py-1" />
              </tr>
            </thead>
            <tbody>
              {rows.map((r, at) => {
                const state = rowState(r, before);
                const isPicked = picked.has(r.key);
                return (
                  <tr
                    key={r.key}
                    className={cn(r.level && 'bg-muted/40', isPicked && 'bg-selection', at === firstField && at > 0 && '[&>td]:border-t-2 [&>td]:border-t-border')}
                    data-slot="schema-row"
                    data-name={r.name}
                    data-is={r.level ? 'level' : 'field'}
                    data-state={state || undefined}
                    onDragOver={(e) => drag !== null && e.preventDefault()}
                    onDrop={() => {
                      if (drag !== null && drag !== at) setRows(moveRow(rows, drag, at));
                      setDrag(null);
                    }}
                  >
                    <td className="border-b border-border/40 px-1">
                      <button
                        type="button"
                        draggable
                        onDragStart={() => setDrag(at)}
                        onClick={(e) => pickRow(at, { ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey })}
                        className="inline-flex cursor-grab items-center text-muted-foreground hover:text-foreground"
                        aria-label={`Pick row ${at + 1}, or drag it`}
                        title="Click to pick, Ctrl or Shift to pick more; drag to move it"
                      >
                        <GripVertical className="size-3" />
                        <span className="tabular-nums">{at + 1}</span>
                      </button>
                    </td>
                    {COLUMNS.map((c) => (
                      <td key={c} className="border-b border-border/40 px-1 py-px" onFocus={() => setFocus({ row: at, column: c })}>
                        <SheetCell row={r} column={c} onSet={(text) => edit(at, c, text)} autoFocus={c === 'name' && r.key === fresh} dataflow={c === 'default' && r.was !== null && defaultsFrom?.[1].includes(r.was) ? defaultsFrom[0] : undefined} />
                      </td>
                    ))}
                    <td className={cn('border-b border-border/40 px-1 text-[11px]', state === 'new' ? 'text-edited' : 'text-warning')}>{state}</td>
                  </tr>
                );
              })}
              <tr>
                <td />
                <td colSpan={COLUMNS.length + 1} className="px-1 py-1">
                  <TextInput
                    className="w-64"
                    value=""
                    onChange={(text) => {
                      if (!text) return;
                      const row = { ...blankRow(), name: text };
                      setRows([...rows, row]);
                      setFresh(row.key);
                    }}
                    label="Type here to add a row at the end"
                    placeholder="type here to add a row…"
                    data-slot="schema-add-row"
                  />
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        )}
      </div>
    </KitDialog>
  );
}

/** Apply's button: how many rows it changes, or the new order alone. */
function applyWords(c: { changed: number; added: number; renamed: number; takenOut: number; moved: boolean }): string {
  const n = c.changed + c.added + c.renamed + c.takenOut;
  if (n === 0) return c.moved ? 'Apply the new order' : 'Apply';
  return `Apply ${n} ${n === 1 ? 'change' : 'changes'}`;
}

/** One cell: typed for a name, unit or weight; picked from its choices for the rest; shown only where it can't be set. */
function SheetCell({ row, column, onSet, autoFocus, dataflow }: { row: SheetRow; column: Column; onSet: (text: string) => void; autoFocus?: boolean; dataflow?: string }) {
  const text = cellText(row, column);
  const label = `${HEADS[column]} of ${row.name || 'the new row'}`;
  if (column === 'default') {
    if (!row.level) return <span className="block px-1 text-muted-foreground">–</span>;
    // A reserves table's level: its default word is the dataflow's, which places the blocks (decision 0129).
    if (dataflow) {
      return (
        <span className="block truncate px-1 text-muted-foreground" title={`From ${dataflow}, which places the blocks: change it in the dataflow's levels, and the next Run brings it here`} data-slot="schema-default-from">
          {text || '–'} · {dataflow}
        </span>
      );
    }
    return <TextInput size="sm" className="w-full min-w-16 border-transparent bg-transparent hover:border-input" value={text} label={label} placeholder="none" onChange={onSet} />;
  }
  const fixed = (row.level && ['unit', 'basis', 'adds', 'weight', 'filled', 'holds'].includes(column)) || (row.kind === 'calculated' && ['holds', 'basis', 'filled', 'is'].includes(column));
  if (column === 'positions') {
    if (!row.level) return <span className="block px-1 text-muted-foreground">–</span>;
    return <PositionsCell key={text} row={row} text={text} label={label} onSet={onSet} />;
  }
  const unweighted = column === 'weight' && !(row.rule && (row.rule.by === 'weighted_by' || row.rule.by === 'approximate'));
  if (fixed || unweighted || (column === 'adds' && (row.rule?.by === 'ratio' || row.rule?.by === 'from_inputs'))) {
    return (
      <span className="block truncate px-1 text-muted-foreground" title={text}>
        {text || '–'}
      </span>
    );
  }
  if (TYPED.includes(column)) {
    return <TextInput size="sm" className="w-full min-w-16 border-transparent bg-transparent hover:border-input" value={text} label={label} autoFocus={autoFocus} onChange={onSet} />;
  }
  const choices = CHOICES[column] ?? [];
  const words = (column === 'holds' || column === 'adds') && row.words && !row.level;
  return (
    <Select className="h-6 w-full border-transparent bg-transparent hover:border-input" value={text} aria-label={label} onChange={(e) => onSet(e.target.value)} disabled={words && column === 'adds'}>
      {!choices.includes(text) && <option value={text}>{text}</option>}
      {choices.map((c) => (
        <option key={c} value={c}>
          {c}
        </option>
      ))}
    </Select>
  );
}

/**
 * A level's positions (decision 0119): a Fixed level's list, ranges kept short (`B01-B12`), typed over as a list or a
 * range and set when Enter is pressed or the cell is left, since a list half typed (`1-3, 1` before `12`) may not read;
 * blank for an Open level, its rows' words, and blanked to make one Open.
 */
function PositionsCell({ row, text, label, onSet }: { row: SheetRow; text: string; label: string; onSet: (text: string) => void }) {
  const [typed, setTyped] = useState(text);
  const set = () => typed !== text && onSet(typed);
  return (
    <TextInput
      size="sm"
      className="w-full min-w-24 border-transparent bg-transparent hover:border-input"
      value={typed}
      label={`${label}: a list or a range makes it Fixed, blank makes it Open`}
      placeholder={row.fixed ? 'none yet' : `open, ${row.positions.length} from its rows`}
      onChange={setTyped}
      onBlur={set}
      onKeyDown={(e) => e.key === 'Enter' && set()}
      data-slot="schema-positions"
    />
  );
}
