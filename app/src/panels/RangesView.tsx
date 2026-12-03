import { ChevronDown, ChevronRight, Eye, Focus, Pencil, Plus, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { type RangeView, reservesFilterRows, tableModel, tableRanges } from '@/bridge';
import { CellInput, Check, Choice, FilterInput, IconButton, ok, PanelButton, refused, type Said, SaidLine } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { setTableView } from '@/workspace/tablesSide';
import { askGrid, onlyRange, type PickNode, pickTree, placeOf, withRanges } from './ranges';

/** A table's ranges, read again whenever the project changes (decision 0113). */
export function useTableRanges(table: string | null): RangeView[] {
  const { summary } = useWorkspace();
  const [ranges, setRanges] = useState<RangeView[]>([]);
  const changed = (summary?.objects ?? []).map((o) => `${o.id}:${o.revision}`).join(',');
  useEffect(() => {
    let current = true;
    if (!table) return setRanges([]);
    void tableRanges(table)
      .then((r) => current && setRanges(r))
      .catch(() => current && setRanges([]));
    return () => {
      current = false;
    };
  }, [table, changed]);
  return ranges;
}

type Form = { kind: 'new' } | { kind: 'edit'; range: RangeView } | { kind: 'rename'; range: RangeView } | null;

/**
 * Ranges, a view of a table (Ranges plan, decisions 3 to 6): its named filters, each with what it is, what it holds now,
 * the nodes picked that are gone and where it's used; New range, and each one's Show, Isolate, Edit, Rename and Delete,
 * each a run of its own and one undo. Show and Isolate open the grid filtered by the range.
 */
export function RangesView({ table }: { table: { id: string; name: string } }) {
  const { runRecord } = useWorkspace();
  const ranges = useTableRanges(table.id);
  const [form, setForm] = useState<Form>(null);
  const [said, setSaid] = useState<Said | null>(null);
  useEffect(() => {
    setForm(null);
    setSaid(null);
  }, [table.id]);
  const run = async (command: string, params: Record<string, unknown>) => {
    const reply = await runRecord(command, params);
    const s = reply.error || !reply.record ? refused(reply.error ?? 'not done') : ok(reply.record.messages.join(' ') || 'done');
    setSaid(s);
    if (s.tone === 'ok') setForm(null);
  };
  const show = (r: RangeView, then: 'show' | 'isolate') => {
    askGrid({ table: table.id, when: onlyRange(r.name), then });
    setTableView('grid', table.id);
  };
  return (
    <div className="min-h-0 flex-1 overflow-auto p-2 text-xs" data-slot="ranges-view" data-table={table.id}>
      <div className="mb-2 flex items-center gap-2">
        <span className="text-muted-foreground">Named filters on {table.name}, used by name in its Input, the dataflows after it, its steps and its grid.</span>
        <PanelButton row className="ml-auto" variant={form?.kind === 'new' ? 'default' : 'outline'} onClick={() => (setSaid(null), setForm(form?.kind === 'new' ? null : { kind: 'new' }))} data-slot="range-new">
          <Plus className="size-3" /> New range
        </PanelButton>
      </div>
      <SaidLine said={said} oneLine slot="range-said" />
      {form?.kind === 'new' && <RangeForm table={table} ranges={ranges} onSave={(p) => void run('range.save', p)} onCancel={() => setForm(null)} />}
      {ranges.length === 0 && form?.kind !== 'new' && <div className="text-muted-foreground">No ranges yet: New range, or Save as range from the grid's filter.</div>}
      <div className="divide-y divide-border/60">
        {ranges.map((r) => (
          <div key={r.id} className="py-1.5" data-slot="range-row" data-name={r.name} data-nodes={r.nodes.length} data-missing={r.missing.length}>
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-semibold">{r.name}</span>
              <span className="text-muted-foreground" data-slot="range-words">
                {r.said}
              </span>
              <span className="tabular-nums" title={r.nodes.slice(0, 40).join(', ') + (r.nodes.length > 40 ? ', …' : '')}>
                {r.nodes.length} lea{r.nodes.length === 1 ? 'f' : 'ves'}
              </span>
              {r.missing.length > 0 && (
                <span className="text-warning" title={r.missing.join('\n')} data-slot="range-missing">
                  {r.missing.length} picked not in the table now
                </span>
              )}
              {r.used_by.length > 0 && <span className="text-muted-foreground">used by {r.used_by.join(', ')}</span>}
              <span className="ml-auto flex items-center">
                <IconButton label={`Show ${r.name} in the grid, the view filtered too`} onClick={() => show(r, 'show')} data-slot="range-show">
                  <Eye />
                </IconButton>
                <IconButton label={`Isolate ${r.name}'s solids in the view`} onClick={() => show(r, 'isolate')} data-slot="range-isolate">
                  <Focus />
                </IconButton>
                <IconButton label={`Change ${r.name}'s words or nodes`} onClick={() => (setSaid(null), setForm({ kind: 'edit', range: r }))} data-slot="range-edit">
                  <Pencil />
                </IconButton>
                <IconButton label={`Rename ${r.name}`} onClick={() => (setSaid(null), setForm({ kind: 'rename', range: r }))} data-slot="range-rename">
                  <span className="text-[10px]">Aa</span>
                </IconButton>
                <IconButton label={`Delete ${r.name}`} onClick={() => void run('range.delete', { table: table.id, range: r.id })} data-slot="range-delete">
                  <Trash2 />
                </IconButton>
              </span>
            </div>
            {form?.kind === 'edit' && form.range.id === r.id && (
              <RangeForm table={table} ranges={ranges} range={r} onSave={(p) => void run('range.save', p)} onCancel={() => setForm(null)} />
            )}
            {form?.kind === 'rename' && form.range.id === r.id && <RenameRange range={r} onSave={(name) => void run('range.rename', { table: table.id, range: r.id, name })} onCancel={() => setForm(null)} />}
          </div>
        ))}
      </div>
    </div>
  );
}

const FORM = 'my-1 flex flex-col gap-1.5 rounded border border-border p-1.5';

function RenameRange({ range, onSave, onCancel }: { range: RangeView; onSave: (name: string) => void; onCancel: () => void }) {
  const [name, setName] = useState(range.name);
  return (
    <div className={cn(FORM, 'flex-row items-center')} data-slot="range-rename-form">
      <CellInput className="w-48 border-input" value={name} label="The range's new name" onChange={setName} />
      <PanelButton row variant="default" disabled={!name.trim() || name.trim() === range.name} onClick={() => onSave(name.trim())} data-slot="range-rename-make">
        Rename
      </PanelButton>
      <PanelButton row onClick={onCancel}>
        Cancel
      </PanelButton>
    </div>
  );
}

/**
 * A range made or changed (decisions 1 and 5): its name, and its words (the filter's suggestions as they're typed, other
 * ranges by name) or nodes ticked on the table's tree.
 */
function RangeForm({ table, ranges, range, onSave, onCancel }: { table: { id: string }; ranges: RangeView[]; range?: RangeView; onSave: (params: Record<string, unknown>) => void; onCancel: () => void }) {
  const [name, setName] = useState(range?.name ?? '');
  const [how, setHow] = useState<'words' | 'nodes'>(range && range.picked.length > 0 ? 'nodes' : 'words');
  const [words, setWords] = useState<Record<string, string>>(range?.words ?? {});
  const [picked, setPicked] = useState<string[]>(range?.picked ?? []);
  const [rows, setRows] = useState<Record<string, boolean | number | string>[]>([]);
  const [levels, setLevels] = useState<string[]>([]);
  useEffect(() => {
    let live = true;
    void reservesFilterRows(table.id).then((r) => live && setRows(r));
    void tableModel(table.id)
      .then((m) => live && setLevels(m.levels.map((l) => l.name)))
      .catch(() => live && setLevels([]));
    return () => {
      live = false;
    };
  }, [table.id]);
  const others = ranges.filter((r) => r.id !== range?.id);
  const suggest = useMemo(() => withRanges(rows, others) as Record<string, boolean | number | string>[], [rows, others.map((r) => r.name).join()]);
  const tree = useMemo(() => pickTree(rows, levels), [rows, levels.join()]);
  const can = !!name.trim() && (how === 'words' ? Object.keys(words).length > 0 : picked.length > 0);
  const save = () => onSave({ table: table.id, ...(range ? { range: range.id } : {}), name: name.trim(), ...(how === 'words' ? { words } : { nodes: picked }) });
  return (
    <div className={FORM} data-slot="range-form" data-range={range?.name ?? ''}>
      <div className="flex flex-wrap items-center gap-2">
        <CellInput className="w-48 border-input" value={name} label="The range's name" placeholder="Name, such as East strips" onChange={setName} />
        <Choice value={how} options={['words', 'nodes'] as const} labels={{ words: 'By its words', nodes: 'Nodes picked' }} onChange={setHow} label="A range by filter words, or by nodes ticked on the tree" />
      </div>
      {how === 'words' ? (
        <FilterInput rows={suggest} value={words} onChange={setWords} label="The range's words" className="w-full max-w-xl" />
      ) : (
        <PickTree nodes={tree} picked={picked} onChange={setPicked} />
      )}
      {how === 'nodes' && picked.length > 0 && <div className="text-muted-foreground">{picked.length} picked: {picked.map((k) => placeOf(k).join(' › ')).join('; ')}</div>}
      <div className="flex items-center gap-2">
        <PanelButton row variant="default" disabled={!can} onClick={save} data-slot="range-save">
          {range ? 'Save the range' : 'Make the range'}
        </PanelButton>
        <PanelButton row onClick={onCancel}>
          Cancel
        </PanelButton>
      </div>
    </div>
  );
}

/** The table's tree to tick nodes in: a node ticked holds every leaf under it. */
function PickTree({ nodes, picked, onChange }: { nodes: PickNode[]; picked: string[]; onChange: (keys: string[]) => void }) {
  // The top level every leaf shares (the pit) is opened at once.
  const [open, setOpen] = useState<Set<string>>(() => new Set(nodes.length === 1 ? [nodes[0].key] : []));
  useEffect(() => {
    if (nodes.length === 1) setOpen((o) => new Set([...o, nodes[0].key]));
  }, [nodes]);
  const toggle = (key: string) => onChange(picked.includes(key) ? picked.filter((k) => k !== key) : [...picked, key]);
  const row = (n: PickNode, depth: number): React.ReactNode => (
    <div key={n.key}>
      <div className="flex items-center gap-1" style={{ paddingLeft: depth * 14 }} data-slot="pick-node" data-key={n.key}>
        {n.children.length > 0 ? (
          <button type="button" className="size-4 text-muted-foreground" aria-label={open.has(n.key) ? `Close ${n.word}` : `Open ${n.word}`} onClick={() => setOpen((o) => new Set(o.has(n.key) ? [...o].filter((k) => k !== n.key) : [...o, n.key]))}>
            {open.has(n.key) ? <ChevronDown className="size-3" /> : <ChevronRight className="size-3" />}
          </button>
        ) : (
          <span className="size-4" />
        )}
        <Check checked={picked.includes(n.key)} onChange={() => toggle(n.key)} label={`Pick ${n.path.join(' › ')}`} slot="pick-node-tick" />
        <span>{n.word}</span>
        <span className="text-muted-foreground tabular-nums">
          ({n.leaves} lea{n.leaves === 1 ? 'f' : 'ves'})
        </span>
      </div>
      {open.has(n.key) && n.children.map((c) => row(c, depth + 1))}
    </div>
  );
  return (
    <div className="max-h-64 overflow-auto rounded border border-border/60 p-1" data-slot="pick-tree">
      {nodes.length === 0 ? <span className="text-muted-foreground">No leaves yet: run the table first.</span> : nodes.map((n) => row(n, 0))}
    </div>
  );
}
