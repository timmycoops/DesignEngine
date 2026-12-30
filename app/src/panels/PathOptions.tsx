// The planner's own sorts and groups (decision 0133, decisions 6 to 8), beside the pad: each with what it is, where it's
// used and a button that puts it over the cursor's line. A sort is a name for what comes first and what breaks a tie, tried
// on the line's own tasks before it's saved. A group is made by cutting a field into bands or by writing each group as a
// line, its tasks counted as it's typed. A rename follows everywhere; one in use is not deleted, and says where it is.
import { type ReactNode, useEffect, useMemo, useState } from 'react';
import { scheduleLineFields, scheduleNameUses, type ScheduleSetupView, scheduleSplit, type SetupTableView } from '@/bridge';
import { PanelButton, Select, TextButton, TextInput } from '@/design-system/kit';
import { focusPart } from '@/workspace/scheduleSide';
import { fmt, numbered } from './format';
import { PathTasks } from './PathTasks';
import { bandsOf, cutsOf, type GroupLine, groupPlace, nameRefused, numberShown, numbersTyped, placeToText, type SortStep, stepsFrom, stepsTo, type TextCtx } from './pathText';
import type { PathEdit } from './SchedulePath';

const same = (a: string | undefined, b: string | undefined) => (a ?? '').trim().toLowerCase() === (b ?? '').trim().toLowerCase();
const cell = (t: SetupTableView, r: string[], name: string) => (r[t.columns.findIndex((c) => same(c.name, name))] ?? '').trim();

interface GroupRow {
  group: string;
  value: string;
}
/** The groupings the Groups table makes: `own` for one of ranges alone, which the editor here can hold. */
function groupingsMade(t: SetupTableView | null): { name: string; own: boolean; rows: GroupRow[] }[] {
  const out: { name: string; own: boolean; rows: GroupRow[] }[] = [];
  for (const r of t?.rows ?? []) {
    const name = cell(t!, r, 'grouping');
    if (!name) continue;
    let g = out.find((x) => same(x.name, name));
    if (!g) out.push((g = { name, own: true, rows: [] }));
    g.own &&= same(cell(t!, r, 'how'), 'range') && !cell(t!, r, 'where') && !cell(t!, r, 'order');
    g.rows.push({ group: cell(t!, r, 'group'), value: cell(t!, r, 'value') });
  }
  return out;
}

/** Where each sort and grouping is used, asked again as the setup changes. */
export function useNameUses(view: ScheduleSetupView): (kind: 'sort' | 'grouping', name: string) => string[] | null {
  const [got, setGot] = useState<Awaited<ReturnType<typeof scheduleNameUses>> | null>(null);
  useEffect(() => {
    let live = true;
    scheduleNameUses(view.id)
      .then((g) => live && setGot(g))
      .catch(() => live && setGot(null));
    return () => {
      live = false;
    };
  }, [view]);
  return (kind, name) => got?.find((x) => x.kind === kind && same(x.name, name))?.uses ?? null;
}
export const usedSaid = (uses: string[] | null) => (!uses ? '' : uses.length ? `used by ${uses.slice(0, 3).join(', ')}${uses.length > 3 ? ` and ${uses.length - 3} more` : ''}` : 'not used yet');

/** One being made or changed. `then` is told its name once it's saved. */
export type Editing = { kind: 'sort' | 'group'; was: string | null; called?: string; then?: (name: string) => void };

export function PathOptions({ view, unit, ctx, edit, process, row, editing, onEditing, onUse }: {
  view: ScheduleSetupView;
  unit: string;
  ctx: TextCtx;
  edit: PathEdit;
  process: string;
  /** The line a sort is tried on, any of its rows from 1; none for all of the process's tasks. */
  row: number | null;
  editing: Editing | null;
  onEditing: (e: Editing | null) => void;
  onUse: (line: string) => void;
}) {
  const groups = groupingsMade(view.tables.find((x) => x.part === 'groups') ?? null);
  const sorts = ctx.sorts ?? [];
  const uses = useNameUses(view);
  const run = (command: string, params: Record<string, unknown>) => edit.run(command, { schedule: view.id, ...params });
  const close = () => onEditing(null);
  const saved = (name: string) => {
    close();
    editing?.then?.(name);
  };

  if (editing?.kind === 'sort') {
    const was = sorts.find((s) => same(s.name, editing.was ?? '')) ?? null;
    const save = async (name: string, by: string) => {
      if (was?.name === name && was.by === by) return close();
      if (await run('schedule.save_sort', { name, by, ...(was ? { was: was.name } : {}) })) saved(name);
    };
    return <SortEditor key={`${editing.was ?? 'new'}|${editing.called ?? ''}`} called={editing.called ?? ''} {...{ ctx, was, view, unit, process, row }} onCancel={close} onSave={(name, by) => void save(name, by)} />;
  }
  if (editing?.kind === 'group') {
    const was = groups.find((x) => same(x.name, editing.was ?? '')) ?? null;
    const save = async (name: string, rows: GroupRow[]) => {
      const kept = JSON.stringify(was?.rows) === JSON.stringify(rows);
      if (kept && was?.name === name) return close();
      if (await run('schedule.save_grouping', { name, ...(kept ? {} : { rows: rows.map((r) => ({ ...r, how: 'range' })) }), ...(was ? { was: was.name } : {}) })) saved(name);
    };
    return <GroupEditor key={`${editing.was ?? 'new'}|${editing.called ?? ''}`} called={editing.called ?? ''} {...{ ctx, was, view, process }} onCancel={close} onSave={(name, rows) => void save(name, rows)} />;
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto" data-slot="path-options">
      <Library title="Sorts" what="What comes first. Use one with order." add="New sort" onAdd={() => onEditing({ kind: 'sort', was: null })} empty="None yet. A sort is a name for one or more fields, like big blocks first, then up the strip.">
        {sorts.map((s) => (
          <Item key={s.name} kind="sort" name={s.name} says={s.by.split(',').join(', then')} used={usedSaid(uses('sort', s.name))} onUse={() => onUse(`order ${s.name}`)} onEdit={() => onEditing({ kind: 'sort', was: s.name })} onDelete={() => void run('schedule.delete_sort', { name: s.name })} />
        ))}
      </Library>
      <Library title="Groups" what="Which tasks go together. Use one with group, order or where." add="New group" onAdd={() => onEditing({ kind: 'group', was: null })} empty="None yet. A group puts tasks under names of yours, like Big, Medium and Small, or North and South.">
        {groups.map((x) => (
          <Item
            key={x.name}
            kind="group"
            name={x.name}
            says={x.own ? [...new Set(x.rows.map((r) => r.group))].join(', ') : 'made on the Groups page'}
            used={usedSaid(uses('grouping', x.name))}
            onUse={() => onUse(`group ${x.name}`)}
            onEdit={x.own ? () => onEditing({ kind: 'group', was: x.name }) : () => focusPart(view.id, 'groups')}
            onDelete={() => void run('schedule.delete_grouping', { name: x.name })}
          />
        ))}
      </Library>
      <span className="text-muted-foreground">
        Every unit in this scenario can use these. A line can also name the table's levels ({ctx.slash.join(', ')}) and its {ctx.fields.length} number field{ctx.fields.length === 1 ? '' : 's'} as they are.
      </span>
    </div>
  );
}

function Library({ title, what, add, onAdd, empty, children }: { title: string; what: string; add: string; onAdd: () => void; empty: string; children: ReactNode[] }) {
  return (
    <section className="flex flex-col gap-1">
      <div className="flex items-center gap-2">
        <b>{title}</b>
        <span className="min-w-0 flex-1 text-muted-foreground">{what}</span>
        <PanelButton row onClick={onAdd} data-slot="path-option-new">
          {add}
        </PanelButton>
      </div>
      {children.length ? children : <span className="text-muted-foreground">{empty}</span>}
    </section>
  );
}

function Item({ kind, name, says, used, onUse, onEdit, onDelete }: { kind: string; name: string; says: string; used: string; onUse: () => void; onEdit: () => void; onDelete: () => void }) {
  return (
    <div className="flex items-center gap-2 rounded-md border border-border px-2 py-1" data-slot="path-option" data-kind={kind} data-name={name}>
      <span className="min-w-0 flex-1">
        <b>{name}</b> <span className="font-mono text-[11px]">{says}</span>
        <span className="block text-muted-foreground" data-slot="path-option-used">{used}</span>
      </span>
      <PanelButton row onClick={onUse} title="Put over the line the cursor is on">
        Use
      </PanelButton>
      <TextButton onClick={onEdit}>Edit</TextButton>
      <TextButton tone="danger" onClick={onDelete} title="One undo puts it back; one that's in use stays, and says where">
        Delete
      </TextButton>
    </div>
  );
}

function Save({ why, label, onSave, onCancel }: { why: string | null; label: string; onSave: () => void; onCancel: () => void }) {
  return (
    <div className="flex items-center gap-2">
      <PanelButton variant="default" disabled={!!why} onClick={onSave} data-slot="path-option-save">
        {label}
      </PanelButton>
      <PanelButton onClick={onCancel}>Cancel</PanelButton>
      {why && <span className="text-muted-foreground" data-slot="path-option-why">{why}</span>}
    </div>
  );
}

/** Up a place and off the list, for a step or a group. */
function MoveOff({ i, last, onUp, onOff }: { i: number; last: boolean; onUp: () => void; onOff: () => void }) {
  return (
    <>
      <TextButton disabled={i === 0} aria-label="Move up" title="Move up" onClick={onUp}>
        ↑
      </TextButton>
      <TextButton tone="danger" disabled={last} aria-label="Take it off" title="Take it off" onClick={onOff}>
        ×
      </TextButton>
    </>
  );
}
const raised = <T,>(list: readonly T[], i: number) => list.map((x, k) => (k === i - 1 ? list[i] : k === i ? list[i - 1] : x));

function SortEditor({ called, ctx, was, view, unit, process, row, onSave, onCancel }: { called: string; ctx: TextCtx; was: { name: string; by: string } | null; view: ScheduleSetupView; unit: string; process: string; row: number | null; onSave: (name: string, by: string) => void; onCancel: () => void }) {
  const [name, setName] = useState(was?.name ?? called);
  const [steps, setSteps] = useState<SortStep[]>(was ? stepsFrom(was.by, ctx) : [{ by: '', per: '', down: true }]);
  const set = (i: number, more: Partial<SortStep>) => setSteps(steps.map((s, k) => (k === i ? { ...s, ...more } : s)));
  const isField = (n: string) => ctx.fields.some((f) => same(f, n));
  const own = useMemo(() => (ctx.groupings ?? []).filter((x) => !ctx.levels.some((l) => same(l, x))), [ctx]);
  const { by, why: wrong } = stepsTo(steps, ctx);
  const why = wrong ?? (!by ? 'Pick what comes first' : nameRefused(name, was?.name ?? null, ctx));
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2" data-slot="path-sort-editor">
      <div className="flex items-center gap-2">
        <b>{was ? 'Change the sort' : 'New sort'}</b>
        <TextInput label="The sort's name" placeholder="Name, like Big blocks first" value={name} onChange={setName} className="flex-1" title={was ? 'Every line that names it follows a new name' : undefined} />
      </div>
      {steps.map((s, i) => (
        <div key={i} className="flex flex-wrap items-center gap-1.5" data-slot="path-sort-step">
          <span className="w-7 text-right text-muted-foreground">{i ? 'then' : 'By'}</span>
          <Select aria-label="A field, a level or a group" value={s.by} onChange={(e) => set(i, { by: e.target.value, per: '', down: isField(e.target.value) ? s.down : false })} className="h-7 w-32">
            <option value="">Pick one…</option>
            <optgroup label="Number fields">
              {ctx.fields.map((f) => (
                <option key={f}>{f}</option>
              ))}
            </optgroup>
            <optgroup label="Levels">
              {ctx.slash.map((l) => (
                <option key={l}>{l}</option>
              ))}
            </optgroup>
            {own.length > 0 && (
              <optgroup label="Groups and words">
                {own.map((x) => (
                  <option key={x}>{x}</option>
                ))}
              </optgroup>
            )}
          </Select>
          {isField(s.by) && (
            <Select aria-label="Divided by" value={s.per} onChange={(e) => set(i, { per: e.target.value })} className="h-7 w-24" title="Go by one field over another, like waste over coal">
              <option value="">on its own</option>
              {ctx.fields
                .filter((f) => !same(f, s.by))
                .map((f) => (
                  <option key={f} value={f}>{`÷ ${f}`}</option>
                ))}
            </Select>
          )}
          <Select aria-label="Which way" value={s.down ? 'down' : 'up'} onChange={(e) => set(i, { down: e.target.value === 'down' })} className="h-7 w-[104px]">
            <option value="down">{isField(s.by) || !s.by ? 'highest first' : 'backwards'}</option>
            <option value="up">{isField(s.by) || !s.by ? 'lowest first' : 'in its order'}</option>
          </Select>
          {steps.length > 1 && <MoveOff i={i} last={false} onUp={() => setSteps(raised(steps, i))} onOff={() => setSteps(steps.filter((_, k) => k !== i))} />}
        </div>
      ))}
      <TextButton tone="primary" className="ml-[34px] self-start" onClick={() => setSteps([...steps, { by: '', per: '', down: true }])} data-slot="path-sort-then">
        + Then by, where those are equal
      </TextButton>
      <Save why={why} label={was ? 'Save' : 'Save the sort'} onSave={() => onSave(name.trim(), by)} onCancel={onCancel} />
      {by && <PathTasks view={view} unit={unit} row={row} line={null} piece={ctx.slash[0]?.toLowerCase() ?? ''} tried={{ process, order: by }} />}
    </div>
  );
}

function GroupEditor({ called, ctx, was, view, process, onSave, onCancel }: { called: string; ctx: TextCtx; was: { name: string; rows: GroupRow[] } | null; view: ScheduleSetupView; process: string; onSave: (name: string, rows: GroupRow[]) => void; onCancel: () => void }) {
  const [name, setName] = useState(was?.name ?? called);
  const [rows, setRows] = useState<GroupLine[]>(was ? was.rows.map((r) => ({ group: r.group, text: placeToText(r.value, ctx).text })) : [{ group: '', text: '' }]);
  const [field, setField] = useState('');
  const [cuts, setCuts] = useState('');
  const [highFirst, setHighFirst] = useState(true);
  const set = (i: number, more: Partial<GroupLine>) => setRows(rows.map((r, k) => (k === i ? { ...r, ...more } : r)));
  // A field picked: cut where it splits the tasks in about three, for the planner to change.
  useEffect(() => {
    if (!field) return;
    let live = true;
    scheduleLineFields(view.id, process, '', field)
      .then((v) => {
        const c = cutsOf(v.values);
        if (live) setCuts((c.length > 2 ? [c[1], c[c.length - 2]] : c).map(numberShown).join('  '));
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [field, view.id, process]);
  const numbers = numbersTyped(cuts);
  // As it was where its words weren't touched, so a place the text writes another way isn't changed.
  const places = rows.map((r) => {
    const kept = was?.rows.find((x) => placeToText(x.value, ctx).text === r.text);
    return kept ? { place: kept.value, why: '' } : groupPlace(r.text, ctx);
  });
  const asked = JSON.stringify(places.map((p) => p.place));
  const [split, setSplit] = useState<{ asked: string; takes: number[]; none: number } | null>(null);
  useEffect(() => {
    const list = JSON.parse(asked) as (string | null)[];
    if (list.some((p) => p === null)) return;
    let live = true;
    const wait = window.setTimeout(
      () =>
        scheduleSplit(view.id, process, list as string[])
          .then(([takes, none]) => live && setSplit({ asked, takes, none }))
          .catch(() => undefined),
      200,
    );
    return () => {
      live = false;
      window.clearTimeout(wait);
    };
  }, [asked, view.id, view.generation, process]);
  const now = split?.asked === asked ? split : null;
  const unread = places.findIndex((p) => p.place === null);
  const unnamed = rows.findIndex((r) => !r.group.trim());
  const why = nameRefused(name, was?.name ?? null, ctx) ?? (unnamed >= 0 ? `Name group ${unnamed + 1}` : unread >= 0 ? `Say which tasks ${rows[unread].group || `group ${unread + 1}`} has` : null);
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2 overflow-auto" data-slot="path-group-editor">
      <div className="flex items-center gap-2">
        <b>{was ? 'Change the group' : 'New group'}</b>
        <TextInput label="The group's name" placeholder="Name, like Size or Area" value={name} onChange={setName} className="flex-1" title={was ? 'Every line, rule and parameter table that names it follows a new name' : undefined} />
      </div>
      <div className="flex flex-wrap items-center gap-1.5 rounded-md bg-muted/50 px-2 py-1.5" data-slot="path-group-bands">
        <span>Cut a field into bands:</span>
        <Select aria-label="The field to cut" value={field} onChange={(e) => setField(e.target.value)} className="h-7 w-36">
          <option value="">Pick a field…</option>
          {ctx.fields.map((f) => (
            <option key={f}>{f}</option>
          ))}
        </Select>
        {field && (
          <>
            <span>at</span>
            <TextInput label="The numbers to cut it at" value={cuts} onChange={setCuts} className="w-36" />
            <Select aria-label="Which band is first" value={highFirst ? 'high' : 'low'} onChange={(e) => setHighFirst(e.target.value === 'high')} className="h-7 w-28">
              <option value="high">highest first</option>
              <option value="low">lowest first</option>
            </Select>
            <PanelButton row disabled={!numbers?.length} onClick={() => setRows(bandsOf(field, numbers ?? [], highFirst))} data-slot="path-group-cut">
              Make the groups
            </PanelButton>
          </>
        )}
      </div>
      <span className="text-muted-foreground">Or write each one as you would a line: 1-3, * / B1-B5, * where seam is U. The first to name a task has it, and that's the order they're dug in.</span>
      {rows.map((r, i) => (
        <div key={i} className="flex flex-col" data-slot="path-group-row">
          <div className="flex items-center gap-1.5">
            <TextInput label={`Group ${i + 1}'s name`} placeholder="Big" value={r.group} onChange={(group) => set(i, { group })} className="w-24 font-semibold" />
            <TextInput label={`Which tasks group ${i + 1} has`} placeholder="* where … or 1-3" value={r.text} onChange={(text) => set(i, { text })} className="min-w-0 flex-1 font-mono text-[11px]" />
            <span className="whitespace-nowrap text-right tabular-nums text-muted-foreground" data-slot="path-group-takes">
              {now ? `${fmt(now.takes[i])} task${now.takes[i] === 1 ? '' : 's'}` : ''}
            </span>
            <MoveOff i={i} last={rows.length === 1} onUp={() => setRows(raised(rows, i))} onOff={() => setRows(rows.filter((_, k) => k !== i))} />
          </div>
          {places[i].why && <span className="pl-[102px] text-muted-foreground">{places[i].why}</span>}
        </div>
      ))}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <TextButton tone="primary" onClick={() => setRows([...rows, { group: '', text: '' }])}>
          + Another group
        </TextButton>
        {now && now.none > 0 && (
          <TextButton tone="primary" onClick={() => setRows([...rows, { group: 'The rest', text: '*' }])} data-slot="path-group-rest">
            + The rest ({numbered(now.none, 'task is', 'tasks are')} in none, so each block is on its own)
          </TextButton>
        )}
      </div>
      <Save why={why} label={was ? 'Save' : 'Save the group'} onSave={() => onSave(name.trim(), rows.map((r, i) => ({ group: r.group.trim(), value: places[i].place ?? '' })))} onCancel={onCancel} />
    </div>
  );
}
