import { ArrowDown, ArrowUp, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { tableModel, type TableLevel, type TableModelView } from '@/bridge';
import { IconButton, KitDialog, PanelButton, refused, type Said, SaidLine, saidOf, saidOfError, Select, TextButton, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';
import { addLevel, LEVEL_SETS, levelSet } from './levelWords';
import { isBenchLevel as isBench, isSeamLevel as isSeam, moved, ordered } from './tableFields';

/**
 * A table's levels and their positions (the Build Plan's "Fields and levels in the app plan", decision 5; decision 0118):
 * the levels top down, each moved up or down or taken out, one added by name before any data (its words column made,
 * empty, filled by an input bringing it by name) or from a words field; on a table with none, Strip › Block › Seam or
 * Strip › Block › Bench in one click. Each level's positions as chips dragged
 * into order, with Natural order, From the seam model for a seam and Top down for a bench; a position a run added since
 * flagged new. One Set runs `table.levels`, one undo. The tree, breakdown and grid follow.
 */
export function LevelsDialog({ table, name, onClose }: { table: string; name: string; onClose: () => void }) {
  const { runRecord } = useWorkspace();
  const [view, setView] = useState<TableModelView | null>(null);
  const [levels, setLevels] = useState<TableLevel[]>([]);
  const [changed, setChanged] = useState(false);
  const [said, setSaid] = useState<Said | null>(null);
  const [drag, setDrag] = useState<{ level: number; at: number } | null>(null);
  const [typed, setTyped] = useState('');

  const load = () =>
    tableModel(table)
      .then((v) => {
        setView(v);
        setLevels(v.levels.map((l) => ({ name: l.name, positions: [...(l.positions ?? [])] })));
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
      line="The table's structure, top down: every row is a node, a position on each level. Name them before any data; an input fills each by name. The tree, breakdown and grid follow them; a word a run adds goes at the end, flagged new."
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
              {(l.positions ?? []).map((w, k) => (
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
                  className={cn('cursor-grab rounded border bg-card px-1.5 py-0.5', isNew(l.name, w) && 'border-warning text-warning')}
                  title={isNew(l.name, w) ? 'Added at the end by a run since the levels were set' : undefined}
                >
                  {w}
                  {isNew(l.name, w) ? ' · new' : ''}
                </span>
              ))}
              {(l.positions ?? []).length === 0 && <span className="text-muted-foreground">No positions yet: an input that brings {l.name} by name fills them, or Build picks the column that does.</span>}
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
