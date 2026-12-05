import { ArrowDown, ArrowUp, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { levelPositions, tableModel, type TableLevel, type TableModelView } from '@/bridge';
import { Choice, IconButton, KitDialog, ok, PanelButton, refused, type Said, SaidLine, saidOf, saidOfError, Select, TextButton, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';
import { addFromData, addLevel, addPositions, LEVEL_SETS, levelSet, offWords, pastedPositions, rowsWords, setFixed, takePosition } from './levelWords';
import { isBenchLevel as isBench, isSeamLevel as isSeam, moved, ordered } from './tableFields';

/**
 * A table's levels and their positions (the Build Plan's "Fields and levels in the app plan", decision 5; decision 0118):
 * the levels top down, each moved up or down or taken out, one added by name before any data (its words column made,
 * empty, filled by an input bringing it by name) or from a words field; on a table with none, Strip › Block › Seam or
 * Strip › Block › Bench in one click. Each level's positions as chips dragged
 * into order, with Natural order, From the seam model for a seam and Top down for a bench; a position a run added since
 * flagged new. One Set runs `table.levels`, one undo. The tree, breakdown and grid follow.
 *
 * Positions are typed too (decision 0119, the Positions plan's workstream 2): a list, a range (`1-20`, `B01-B12`) or a
 * column pasted from Excel, read by the engine, which makes the level Fixed, its list the record. Open or Fixed is
 * switched on each level; each position says its rows, `no rows yet` for one named before the design; a Fixed level's
 * rows off its list show beside it, each added with a click or all by Add what the data brings.
 */
export function LevelsDialog({ table, name, onClose }: { table: string; name: string; onClose: () => void }) {
  const { runRecord } = useWorkspace();
  const [view, setView] = useState<TableModelView | null>(null);
  const [levels, setLevels] = useState<TableLevel[]>([]);
  const [changed, setChanged] = useState(false);
  const [said, setSaid] = useState<Said | null>(null);
  const [drag, setDrag] = useState<{ level: number; at: number } | null>(null);
  const [typed, setTyped] = useState('');
  // The positions being typed on each level, by its name.
  const [typing, setTyping] = useState<Record<string, string>>({});

  const load = () =>
    tableModel(table)
      .then((v) => {
        setView(v);
        setLevels(v.levels.map((l) => ({ ...l, positions: [...(l.positions ?? [])] })));
        setChanged(false);
      })
      .catch((e) => setSaid(saidOfError(e)));
  useEffect(() => {
    void load();
  }, [table]);

  const update = (next: TableLevel[]) => {
    setLevels(next);
    setChanged(true);
  };
  // A position's rows as the table holds them now; undefined for one typed since the dialog opened.
  const rowsOf = (level: string, word: string) => {
    const at = view?.levels.findIndex((l) => l.name === level) ?? -1;
    const k = at < 0 ? -1 : (view?.levels[at].positions ?? []).indexOf(word);
    return k < 0 ? undefined : view?.rows_at[at]?.[k];
  };
  const typePositions = async (i: number) => {
    const text = typing[levels[i].name] ?? '';
    if (!text.trim()) return;
    try {
      const words = await levelPositions(text);
      const done = addPositions(levels, i, words);
      update(done.levels);
      setTyping({ ...typing, [levels[i].name]: '' });
      const added = words.length - done.already.length;
      setSaid(
        ok(
          `${levels[i].name}: ${added} position${added === 1 ? '' : 's'} added, its list fixed${done.already.length ? `; ${done.already.slice(0, 5).join(', ')}${done.already.length > 5 ? '…' : ''} on it already` : ''}. Set the levels to keep it.`,
        ),
      );
    } catch (e) {
      setSaid(saidOfError(e));
    }
  };
  const isNew = (level: string, word: string) => (view?.new_positions ?? []).some(([l, w]) => l === level && w === word);
  const free = (view?.words ?? []).filter((w) => !levels.some((l) => l.name === w));
  const add = () => {
    const next = addLevel(levels, typed, view?.words ?? []);
    if (typeof next === 'string') return setSaid(refused(next));
    update(next);
    setTyped('');
    setSaid(null);
  };

  const set = async () => {
    try {
      const reply = await runRecord('table.levels', { table, levels });
      setSaid(saidOf(reply));
      if (!reply.error) await load();
    } catch (e) {
      setSaid(saidOfError(e));
    }
  };

  return (
    <KitDialog
      open
      onClose={onClose}
      width={820}
      title={`Levels of ${name}`}
      line="The table's structure, top down: every row is a node, a position on each level. Name them and type their positions before any data, or let an input fill them by name. An Open level takes the words its rows bring, flagged new; a Fixed level's list is the record, and rows off it are said, never added."
      aside={<SaidLine said={said} inline slot="levels-said" />}
      foot={
        <>
          <PanelButton onClick={onClose}>Close</PanelButton>
          <PanelButton variant="default" disabled={!changed && (view?.new_positions.length ?? 0) === 0} onClick={() => void set()} data-slot="levels-set">
            Set the levels
          </PanelButton>
        </>
      }
    >
      <div className="flex max-h-[60vh] min-h-0 flex-col gap-2 overflow-auto" data-slot="levels-list">
        {levels.length === 0 && (
          <div className="flex flex-wrap items-center gap-2 rounded border border-dashed p-2 text-xs" data-slot="levels-sets">
            <span className="text-muted-foreground">No levels yet. In one click:</span>
            {LEVEL_SETS.map((names) => (
              <PanelButton row key={names.join('›')} onClick={() => update(levelSet(names))} data-slot="levels-set-of" data-names={names.join(' › ')}>
                {names.join(' › ')}
              </PanelButton>
            ))}
            <span className="text-muted-foreground">or type each below, top down.</span>
          </div>
        )}
        {levels.map((l, i) => (
          <div key={l.name} className="rounded border p-2 text-xs" data-level={l.name}>
            <div className="flex items-center gap-1">
              <span className="font-semibold">{l.name}</span>
              <IconButton label={`Move ${l.name} up`} disabled={i === 0} onClick={() => update(moved(levels, i, i - 1))}>
                <ArrowUp className="size-3" />
              </IconButton>
              <IconButton label={`Move ${l.name} down`} disabled={i === levels.length - 1} onClick={() => update(moved(levels, i, i + 1))}>
                <ArrowDown className="size-3" />
              </IconButton>
              <IconButton label={`Take ${l.name} out of the levels`} disabled={levels.length === 1} onClick={() => update(levels.filter((_, k) => k !== i))}>
                <X className="size-3" />
              </IconButton>
              <span className="ml-2">
                <Choice
                  value={l.fixed ? 'fixed' : 'open'}
                  options={['open', 'fixed'] as const}
                  labels={{ open: 'Open', fixed: 'Fixed' }}
                  label={`Open: ${l.name} takes the words its rows bring. Fixed: its list is the record, rows off it said`}
                  onChange={(v) => update(setFixed(levels, i, v === 'fixed'))}
                />
              </span>
              <span className="ml-2 flex gap-1">
                <TextButton onClick={() => update(levels.map((m, k) => (k === i ? { ...m, positions: ordered(m.positions ?? [], 'natural') } : m)))}>Natural order</TextButton>
                {isBench(l.name) && <TextButton onClick={() => update(levels.map((m, k) => (k === i ? { ...m, positions: ordered(m.positions ?? [], 'bench') } : m)))}>Top down</TextButton>}
                {isSeam(l.name) && (view?.horizons.length ?? 0) > 0 && (
                  <TextButton onClick={() => update(levels.map((m, k) => (k === i ? { ...m, positions: ordered(m.positions ?? [], 'model', view?.horizons) } : m)))}>From the seam model</TextButton>
                )}
              </span>
              <span className="ml-auto text-muted-foreground">drag a position to move it</span>
            </div>
            <div className="mt-1 flex flex-wrap gap-1">
              {(l.positions ?? []).map((w, k) => {
                const rows = rowsOf(l.name, w);
                return (
                <span
                  key={w}
                  draggable
                  data-position={w}
                  onDragStart={() => setDrag({ level: i, at: k })}
                  onDragOver={(e) => drag?.level === i && e.preventDefault()}
                  onDrop={() => {
                    if (drag?.level === i && drag.at !== k) update(levels.map((m, n) => (n === i ? { ...m, positions: moved(m.positions ?? [], drag.at, k) } : m)));
                    setDrag(null);
                  }}
                  className={cn('inline-flex cursor-grab items-center gap-0.5 rounded border bg-card px-1.5 py-0.5', isNew(l.name, w) && 'border-warning text-warning', rows === 0 && 'border-dashed text-muted-foreground')}
                  title={isNew(l.name, w) ? 'Added at the end by a run since the levels were set' : rows === 0 ? 'No rows yet: a node named before the design reaches it' : rowsWords(rows) || 'Typed since the dialog opened'}
                  data-rows={rows}
                >
                  {w}
                  {isNew(l.name, w) ? ' · new' : ''}
                  <button type="button" className="ml-0.5 text-muted-foreground hover:text-foreground" aria-label={`Take ${w} off ${l.name}'s list`} onClick={() => update(takePosition(levels, i, w))}>
                    <X className="size-3" />
                  </button>
                </span>
                );
              })}
              {(l.positions ?? []).length === 0 && <span className="text-muted-foreground">No positions yet: type them below, or an input that brings {l.name} by name fills them.</span>}
            </div>
            {offWords(view?.off_lists ?? [], l.name).length > 0 && (
              <div className="mt-1 flex flex-wrap items-center gap-1" data-slot="levels-off-list">
                <span className="text-warning">Rows off the list, kept as they are:</span>
                {offWords(view?.off_lists ?? [], l.name).map((o) =>
                  o.word === '' ? (
                    <span key="(none)" className="rounded border border-dashed border-warning px-1.5 py-0.5 text-warning" title="Rows with no word for this level: fill them at the source, or make the level Open">
                      {rowsWords(o.rows)} with none
                    </span>
                  ) : (
                    <button
                      type="button"
                      key={o.word}
                      className="rounded border border-dashed border-warning px-1.5 py-0.5 text-warning hover:bg-warning/10"
                      title={`Add ${o.word} to ${l.name}'s list; or fix the source if it's a slip`}
                      data-off={o.word}
                      onClick={() => update(addPositions(levels, i, [o.word]).levels)}
                    >
                      + {o.word} · {rowsWords(o.rows)}
                    </button>
                  ),
                )}
                {offWords(view?.off_lists ?? [], l.name).some((o) => o.word !== '') && (
                  <TextButton onClick={() => update(addFromData(levels, i, view?.off_lists ?? []))}>Add what the data brings</TextButton>
                )}
              </div>
            )}
            <div className="mt-1 flex items-center gap-1" data-slot="levels-type-positions">
              <TextInput
                className="h-7 w-72"
                value={typing[l.name] ?? ''}
                onChange={(v) => setTyping({ ...typing, [l.name]: v })}
                label={`${l.name}'s positions: a list, a range, or a column pasted from Excel`}
                placeholder="+ Positions: 1-20, B01-B12, U, M, L or paste a column"
                onKeyDown={(e) => e.key === 'Enter' && void typePositions(i)}
                onPaste={(e) => {
                  const text = e.clipboardData.getData('text/plain');
                  if (!/[\r\n\t]/.test(text)) return;
                  e.preventDefault();
                  setTyping({ ...typing, [l.name]: pastedPositions(typing[l.name] ?? '', text) });
                }}
              />
              <PanelButton row disabled={!(typing[l.name] ?? '').trim()} onClick={() => void typePositions(i)} data-slot="levels-add-positions">
                Add to the list
              </PanelButton>
            </div>
          </div>
        ))}
        <div className="flex flex-wrap items-center gap-2" data-slot="levels-add">
          <TextInput className="h-7 w-48" value={typed} onChange={setTyped} label="A level's name" placeholder="+ A level: Strip, Block, Seam" onKeyDown={(e) => e.key === 'Enter' && add()} />
          <PanelButton row disabled={!typed.trim()} onClick={add} data-slot="levels-add-typed">
            Add at the bottom
          </PanelButton>
        </div>
        {free.length > 0 && (
          <Select
            aria-label="Add a level from a words column"
            value=""
            onChange={(e) => e.target.value && update([...levels, { name: e.target.value, positions: [] }])}
          >
            <option value="">+ A level from a words column</option>
            {free.map((w) => (
              <option key={w} value={w}>
                {w}
              </option>
            ))}
          </Select>
        )}
      </div>
    </KitDialog>
  );
}
