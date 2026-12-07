import { Fragment, type ReactNode, useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { type Basis, type FieldRule, type FieldView, type FractionSet, tableModel, type TableModelView } from '@/bridge';
import { Check, DialogList, KitDialog, KitSheet, type Menu, ok, PanelButton, refused, RightClickMenu, type Said, SaidLine, saidOf, saidOfError, Select, TextButton, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';
import { BASIS_WORDS, KIND_WORDS } from './tableGrid';
import { besideName, folderOf, fullName, lastOf, ruleFor } from './tableFields';
import { lookOf, onLook, setLook } from './tableLook';

type By = FieldRule['by'];
const BYS: readonly By[] = ['sum', 'weighted_by', 'same', 'from_inputs', 'ratio', 'approximate'];
const BY_WORDS: Record<By, string> = {
  sum: 'adds up',
  weighted_by: 'weighted by',
  same: 'same for all of it',
  from_inputs: 'worked out again (its formula)',
  ratio: 'worked out again (a ratio)',
  approximate: 'approximate',
};
const BASES: readonly Basis[] = ['in_situ', 'air_dried', 'as_received', 'dry'];
const TOTALS = ['largest', 'smallest', 'words', 'nothing'] as const;
const TOTAL_WORDS: Record<(typeof TOTALS)[number], string> = { largest: 'the largest', smallest: 'the smallest', words: 'the words', nothing: 'nothing' };

/** What a person changed on one field: left out, as it was. `basis` null takes it off. */
interface Edit {
  rule?: FieldRule;
  basis?: Basis | null;
  unit?: string;
}

/**
 * A table's fields set in one go (the Build Plan's "Fields and levels in the app plan", decisions 3 and 4): every field
 * grouped by folder, those needing a basis first, each with its kind (shown), how it splits and adds, its weight and
 * factor or what its total shows, its basis and its unit. One Set runs `table.fields` once, one undo; a refusal is said
 * with the field named and nothing written. + Fraction set adds a set's empty columns (`table.fraction_set`).
 */
export function FieldsDialog({ table, name, focus, needsOnly, onClose, docked = false, more }: { table: string; name: string; focus?: string; needsOnly?: boolean; onClose: () => void; docked?: boolean; more?: ReactNode }) {
  // Docked beside the table on its tab (decision 0121, decision 7), else a dialog in front of it.
  const Frame = docked ? KitSheet : KitDialog;
  const { runRecord } = useWorkspace();
  const [view, setView] = useState<TableModelView | null>(null);
  const [edits, setEdits] = useState<Map<string, Edit>>(new Map());
  const [find, setFind] = useState(focus ? lastOf(focus) : '');
  const [onlyNeeds, setOnlyNeeds] = useState(!!needsOnly);
  const [said, setSaid] = useState<Said | null>(null);
  const [adding, setAdding] = useState(false);
  const [busy, setBusy] = useState(false);

  const load = () =>
    tableModel(table)
      .then(setView)
      .catch((e) => setSaid(saidOfError(e)));
  useEffect(() => {
    void load();
  }, [table]);

  const weights = useMemo(() => (view?.fields ?? []).filter((f) => f.adds_up).map((f) => f.name), [view]);
  const numbers = useMemo(() => (view?.fields ?? []).filter((f) => !f.text && f.kind !== 'calculated').map((f) => f.name), [view]);
  const now = (f: FieldView) => {
    const e = edits.get(f.name);
    return { rule: e?.rule ?? f.rule, basis: e && 'basis' in e ? (e.basis ?? null) : f.basis, unit: e?.unit ?? f.unit };
  };
  const change = (name: string, e: Edit) => setEdits((m) => new Map(m).set(name, { ...m.get(name), ...e }));

  const shown = useMemo(() => {
    const words = find.trim().toLowerCase();
    const fields = (view?.fields ?? []).filter((f) => (!onlyNeeds || f.needs_basis) && (!words || f.name.toLowerCase().includes(words)));
    const needs = fields.filter((f) => f.needs_basis);
    const rest = fields.filter((f) => !f.needs_basis);
    const groups = new Map<string, FieldView[]>();
    for (const f of rest) groups.set(folderOf(f.name), [...(groups.get(folderOf(f.name)) ?? []), f]);
    return { needs, groups: [...groups.entries()] };
  }, [view, find, onlyNeeds]);

  const set = async () => {
    const fields = [...edits.entries()].map(([name, e]) => ({
      name,
      ...(e.rule ? { rule: e.rule } : {}),
      ...('basis' in e ? (e.basis ? { basis: e.basis } : { no_basis: true }) : {}),
      ...(e.unit !== undefined ? { unit: e.unit } : {}),
    }));
    setBusy(true);
    try {
      const reply = await runRecord('table.fields', { table, fields });
      setSaid(saidOf(reply, `${fields.length} field${fields.length === 1 ? '' : 's'} set: one undo puts them back`));
      if (!reply.error) {
        setEdits(new Map());
        await load();
      }
    } catch (e) {
      setSaid(saidOfError(e));
    } finally {
      setBusy(false);
    }
  };

  const row = (f: FieldView, label: string) => {
    const n = now(f);
    const edited = edits.has(f.name);
    const rule = n.rule;
    const weight = rule && (rule.by === 'weighted_by' || rule.by === 'approximate') ? rule : null;
    return (
      <tr key={f.name} data-field={f.name} className={edited ? 'bg-edited/10' : f.name === focus ? 'bg-primary/10' : undefined}>
        <td className="px-2 py-0.5 whitespace-nowrap" title={f.name}>
          {label}
        </td>
        <td className="px-2 py-0.5 whitespace-nowrap text-muted-foreground" title={KIND_WORDS[f.kind]}>
          {f.kind}
        </td>
        <td className="px-2 py-0.5">
          {f.text ? (
            <span className="text-muted-foreground">words</span>
          ) : (
            <Select
              className="h-6 w-44"
              aria-label={`${f.name}: how it splits and adds`}
              value={rule?.by ?? ''}
              onChange={(e) => change(f.name, { rule: ruleFor(e.target.value as By, rule, f.name, weights) })}
            >
              {!rule && <option value="">none</option>}
              {BYS.filter((b) => (b !== 'from_inputs' || f.kind === 'calculated') && (b !== 'ratio' || f.kind !== 'calculated' || rule?.by === 'ratio')).map((b) => (
                <option key={b} value={b}>
                  {BY_WORDS[b]}
                </option>
              ))}
            </Select>
          )}
        </td>
        <td className="px-2 py-0.5">
          {f.text || f.kind === 'calculated' ? (
            <span className="text-muted-foreground">—</span>
          ) : (
            <Select
              aria-label={`${f.name}: its basis`}
              className={cn('h-6 w-32', !n.basis && f.needs_basis && 'border-warning text-warning')}
              value={n.basis ?? ''}
              onChange={(e) => change(f.name, { basis: (e.target.value || null) as Basis | null })}
            >
              <option value="">{f.needs_basis ? '— set' : '—'}</option>
              {BASES.map((b) => (
                <option key={b} value={b}>
                  {BASIS_WORDS[b]}
                </option>
              ))}
            </Select>
          )}
        </td>
        <td className="px-2 py-0.5">
          <TextInput size="sm" className="w-16" label={`${f.name}: its unit`} value={n.unit} onChange={(u) => change(f.name, { unit: u })} />
        </td>
        <td className="px-2 py-0.5 whitespace-nowrap">
          {weight && (
            <span className="flex items-center gap-1">
              <Select className="h-6 w-48" aria-label={`${f.name}: weighted by`} value={fullName(f.name, weight.field)} onChange={(e) => change(f.name, { rule: { ...weight, field: besideName(f.name, e.target.value) } })}>
                {[...new Set([...weights, fullName(f.name, weight.field)])].map((w) => (
                  <option key={w} value={w}>
                    {w}
                  </option>
                ))}
              </Select>
              ×
              <Select
                className="h-6 w-48"
                aria-label={`${f.name}: the weight's factor`}
                value={weight.times ? fullName(f.name, weight.times) : ''}
                onChange={(e) => change(f.name, { rule: { ...weight, times: e.target.value ? besideName(f.name, e.target.value) : undefined } })}
              >
                <option value="">nothing</option>
                {[...new Set([...numbers, ...(weight.times ? [fullName(f.name, weight.times)] : [])])].map((w) => (
                  <option key={w} value={w}>
                    {w}
                  </option>
                ))}
              </Select>
            </span>
          )}
          {rule?.by === 'same' && (
            <span className="flex items-center gap-1 text-muted-foreground">
              total shows
              <Select className="h-6 w-32" aria-label={`${f.name}: what its total shows`} value={rule.total ?? 'nothing'} onChange={(e) => change(f.name, { rule: { by: 'same', total: e.target.value as (typeof TOTALS)[number] } })}>
                {TOTALS.map((t) => (
                  <option key={t} value={t}>
                    {TOTAL_WORDS[t]}
                  </option>
                ))}
              </Select>
            </span>
          )}
          {rule?.by === 'ratio' && (
            <span className="text-muted-foreground">
              {rule.of} over {rule.per}
            </span>
          )}
          {rule?.by === 'from_inputs' && <span className="text-muted-foreground">its formula on the group</span>}
        </td>
      </tr>
    );
  };

  const needCount = (view?.fields ?? []).filter((f) => f.needs_basis).length;
  // A field's right-click (decision 0121, decision 8): on the table or hidden, the nodes across sorted by it, its name.
  const look = useSyncExternalStore(onLook, () => lookOf(table));
  const fieldMenu = (target: HTMLElement): Menu | null => {
    const f = (view?.fields ?? []).find((x) => x.name === target.closest('tr[data-field]')?.getAttribute('data-field'));
    if (!f) return null;
    const off = look.hidden.includes(f.name);
    return {
      kind: 'field',
      title: f.name,
      lines: [
        off
          ? { label: 'Show it on the table', act: () => setLook(table, { hidden: look.hidden.filter((h) => h !== f.name) }) }
          : { label: 'Hide it on the table', act: () => setLook(table, { hidden: [...look.hidden, f.name] }) },
        { label: 'Sort the nodes across by it', act: () => setLook(table, { sort: { field: f.name, down: true } }), off: f.text && 'A field of words', tip: 'Largest first, on the table beside this' },
        'line',
        { label: 'Copy its name', act: () => void navigator.clipboard.writeText(f.name).then(() => setSaid(ok(`${f.name} copied`))) },
      ],
    };
  };
  return (
    <Frame
      open
      onClose={onClose}
      tools={more}
      width={980}
      title={`Fields of ${name}`}
      line="How each field splits and adds, its basis and unit. Its kind is where it came from and isn't set here."
      aside={<SaidLine said={said} inline slot="fields-said" />}
      foot={
        <>
          <PanelButton onClick={onClose}>Close</PanelButton>
          <PanelButton variant="default" disabled={edits.size === 0 || busy} onClick={() => void set()} data-slot="fields-set">
            {edits.size === 0 ? 'Set' : `Set ${edits.size} field${edits.size === 1 ? '' : 's'}`}
          </PanelButton>
        </>
      }
    >
      <div className="flex items-center gap-3">
        <TextInput size="sm" className="w-64" label="Filter fields: name or folder" placeholder="Filter fields: name or folder" value={find} onChange={setFind} />
        <Check checked={onlyNeeds} onChange={setOnlyNeeds} label="Needs a basis only">
          Needs a basis only{needCount > 0 ? ` (${needCount})` : ''}
        </Check>
        <TextButton className="ml-auto" tone="primary" onClick={() => setAdding((a) => !a)}>
          + Fraction set…
        </TextButton>
      </div>
      {adding && (
        <AddFractionSet
          table={table}
          onDone={(s) => {
            setSaid(s);
            if (s.tone === 'ok') {
              setAdding(false);
              void load();
            }
          }}
        />
      )}
      <DialogList className="max-h-[56vh]">
        <RightClickMenu menuFor={fieldMenu}>
        <table className="border-separate border-spacing-0" data-slot="fields-list">
          <thead className="sticky top-0 bg-card text-left text-muted-foreground">
            <tr>
              {['Field', 'Kind', 'Splits and adds', 'Basis', 'Unit', 'Weighted by / total'].map((h) => (
                <th key={h} className="border-b px-2 py-1 font-medium">
                  {h}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {shown.needs.length > 0 && (
              <>
                <tr>
                  <td colSpan={6} className="bg-warning/10 px-2 py-1 font-semibold text-warning">
                    Needs a basis · {shown.needs.length}
                  </td>
                </tr>
                {shown.needs.map((f) => row(f, f.name))}
              </>
            )}
            {shown.groups.map(([folder, fields]) => (
              <Fragment key={folder || '(none)'}>
                <tr>
                  <td colSpan={6} className="bg-muted px-2 py-1 font-semibold text-muted-foreground">
                    {folder ? folder.split('\\').join(' \\ ') : 'No folder'}
                  </td>
                </tr>
                {fields.map((f) => row(f, lastOf(f.name)))}
              </Fragment>
            ))}
            {view && shown.needs.length + shown.groups.length === 0 && (
              <tr>
                <td colSpan={6} className="px-2 py-2 text-muted-foreground" data-slot="fields-none">
                  {view.fields.length === 0 ? 'No fields yet. + Field lays one out; Use a template… or + From solids brings them with the rows.' : 'No field fits.'}
                </td>
              </tr>
            )}
          </tbody>
        </table>
        </RightClickMenu>
      </DialogList>
    </Frame>
  );
}

/** + Fraction set: its name, its density cuts lightest first, the qualities each fraction carries, and their basis. */
function AddFractionSet({ table, onDone }: { table: string; onDone: (said: Said) => void }) {
  const { runRecord } = useWorkspace();
  const [name, setName] = useState('Wash');
  const [cuts, setCuts] = useState('1.30 1.40 1.50 1.60 1.80 2.00');
  const [qualities, setQualities] = useState('ash cv sulphur');
  const [basis, setBasis] = useState<Basis | ''>('air_dried');
  const add = async () => {
    const read = cuts.split(/[\s,]+/).filter(Boolean).map(Number);
    if (read.some((c) => !Number.isFinite(c))) return onDone(refused('The cuts are densities, numbers apart by spaces: 1.30 1.40 1.60'));
    const set: FractionSet = { name: name.trim(), cuts: read, qualities: qualities.split(/[\s,]+/).filter(Boolean) };
    try {
      const reply = await runRecord('table.fraction_set', { table, set, ...(basis ? { basis } : {}) });
      onDone(saidOf(reply));
    } catch (e) {
      onDone(saidOfError(e));
    }
  };
  return (
    <div className="flex flex-wrap items-center gap-2 rounded border p-2 text-xs" data-slot="fraction-set">
      <TextInput size="sm" className="w-24" label="The fraction set's name" value={name} onChange={setName} />
      <TextInput size="sm" className="w-64" label="Its density cuts, lightest first" title="Its density cuts, lightest first: F1.30, 1.30-1.40 … S2.00" value={cuts} onChange={setCuts} />
      <TextInput size="sm" className="w-40" label="The qualities each fraction carries" value={qualities} onChange={setQualities} />
      <Select aria-label="Their basis" value={basis} onChange={(e) => setBasis(e.target.value as Basis | '')}>
        <option value="">no basis</option>
        {BASES.map((b) => (
          <option key={b} value={b}>
            {BASIS_WORDS[b]}
          </option>
        ))}
      </Select>
      <PanelButton row onClick={() => void add()}>
        Add the set
      </PanelButton>
      <span className="text-muted-foreground">Empty until filled (workstream 5).</span>
    </div>
  );
}
