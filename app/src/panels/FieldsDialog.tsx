import { ChevronDown, ChevronRight, Eye, EyeOff } from 'lucide-react';
import { Fragment, type ReactNode, useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { type Basis, type FieldRule, type FieldView, type FractionSet, tableModel, type TableModelView } from '@/bridge';
import { Check, IconButton, KitDialog, KitSheet, type Menu, ok, PanelButton, refused, RightClickMenu, type Said, SaidLine, saidOf, saidOfError, Select, TextButton, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';
import { BASIS_WORDS, BLOCK_WORDS, KIND_WORDS } from './tableGrid';
import { besideName, folderOf, fullName, lastOf, ruleFor } from './tableFields';
import { lookOf, onLook, setLook } from './tableLook';

type By = FieldRule['by'];
const BYS: readonly By[] = ['sum', 'weighted_by', 'same', 'block', 'from_inputs', 'ratio', 'approximate'];
const BY_WORDS: Record<By, string> = {
  sum: 'adds up',
  weighted_by: 'weighted by',
  same: 'same for all of it',
  from_inputs: 'worked out again (its formula)',
  ratio: 'worked out again (a ratio)',
  approximate: 'approximate',
  block: 'by block',
};
/** How a by-block field totals over blocks (decision 0129), in the engine's order. */
const BLOCK_TOTALS = ['stacked', 'footprint', 'own', 'by_area'] as const;
const BASES: readonly Basis[] = ['in_situ', 'air_dried', 'as_received', 'dry'];
const TOTALS = ['largest', 'smallest', 'words', 'last', 'nothing'] as const;
const TOTAL_WORDS: Record<(typeof TOTALS)[number], string> = { largest: 'the largest', smallest: 'the smallest', words: 'the words', last: 'the last row', nothing: 'nothing' };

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
  const look = useSyncExternalStore(onLook, () => lookOf(table));
  // The field whose settings are open under it, and the folders opened: all closed but the one asked for.
  const [open, setOpen] = useState<string | null>(focus ?? null);
  const [opened, setOpened] = useState<Set<string>>(new Set(focus ? [folderOf(focus)] : []));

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

  // A field's settings, opened under its line: how it splits and adds, its weight or what its total shows, basis, unit.
  const settings = (f: FieldView) => {
    const n = now(f);
    const rule = n.rule;
    const weight = rule && (rule.by === 'weighted_by' || rule.by === 'approximate') ? rule : null;
    const L = 'text-muted-foreground';
    return (
      <div className="mb-1 ml-7 grid grid-cols-[6.5rem_minmax(0,1fr)] items-center gap-x-2 gap-y-1 rounded border border-border bg-muted/30 p-2" data-slot="field-settings" data-field-settings={f.name}>
        <span className={L}>Kind</span>
        <span title={f.name}>{KIND_WORDS[f.kind]}</span>
        <span className={L}>Splits and adds</span>
        {f.text ? (
          <span className={L}>words</span>
        ) : (
          <Select className="h-6 w-full min-w-0" aria-label={`${f.name}: how it splits and adds`} value={rule?.by ?? ''} onChange={(e) => change(f.name, { rule: ruleFor(e.target.value as By, rule, f.name, weights) })}>
            {!rule && <option value="">none</option>}
            {BYS.filter((b) => (b !== 'from_inputs' || f.kind === 'calculated') && (b !== 'ratio' || f.kind !== 'calculated' || rule?.by === 'ratio')).map((b) => (
              <option key={b} value={b}>
                {BY_WORDS[b]}
              </option>
            ))}
          </Select>
        )}
        {weight && (
          <>
            <span className={L}>Weighted by</span>
            <Select className="h-6 w-full min-w-0" aria-label={`${f.name}: weighted by`} value={fullName(f.name, weight.field)} onChange={(e) => change(f.name, { rule: { ...weight, field: besideName(f.name, e.target.value) } })}>
              {[...new Set([...weights, fullName(f.name, weight.field)])].map((w) => (
                <option key={w} value={w}>
                  {w}
                </option>
              ))}
            </Select>
            <span className={L}>× its factor</span>
            <Select
              className="h-6 w-full min-w-0"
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
          </>
        )}
        {rule?.by === 'same' && (
          <>
            <span className={L}>Its total shows</span>
            <Select className="h-6 w-full min-w-0" aria-label={`${f.name}: what its total shows`} value={rule.total ?? 'nothing'} onChange={(e) => change(f.name, { rule: { by: 'same', total: e.target.value as (typeof TOTALS)[number] } })}>
              {TOTALS.map((t) => (
                <option key={t} value={t}>
                  {TOTAL_WORDS[t]}
                </option>
              ))}
            </Select>
          </>
        )}
        {rule?.by === 'block' && (
          <>
            <span className={L}>Over blocks</span>
            <Select className="h-6 w-full min-w-0" aria-label={`${f.name}: how it totals over blocks`} value={rule.total} onChange={(e) => change(f.name, { rule: { by: 'block', total: e.target.value as (typeof BLOCK_TOTALS)[number] } })}>
              {BLOCK_TOTALS.map((t) => (
                <option key={t} value={t}>
                  {BLOCK_WORDS[t]}
                </option>
              ))}
            </Select>
          </>
        )}
        {rule?.by === 'ratio' && (
          <>
            <span className={L}>Ratio</span>
            <span>
              {rule.of} over {rule.per}
            </span>
          </>
        )}
        {rule?.by === 'from_inputs' && (
          <>
            <span className={L}>Worked out</span>
            <span>its formula on the group</span>
          </>
        )}
        <span className={L}>Basis</span>
        {f.text || f.kind === 'calculated' ? (
          <span className={L}>—</span>
        ) : (
          <Select aria-label={`${f.name}: its basis`} className={cn('h-6 w-full min-w-0', !n.basis && f.needs_basis && 'border-warning text-warning')} value={n.basis ?? ''} onChange={(e) => change(f.name, { basis: (e.target.value || null) as Basis | null })}>
            <option value="">{f.needs_basis ? '— set' : '—'}</option>
            {BASES.map((b) => (
              <option key={b} value={b}>
                {BASIS_WORDS[b]}
              </option>
            ))}
          </Select>
        )}
        <span className={L}>Unit</span>
        <TextInput size="sm" className="w-24" label={`${f.name}: its unit`} value={n.unit} onChange={(u) => change(f.name, { unit: u })} />
      </div>
    );
  };

  // A field a line, as the prototype has them (Tim, 8 December): the eye shows or hides it on the table, its name, then its
  // unit and how it adds up; clicked, its settings open under it.
  const row = (f: FieldView, label: string) => {
    const n = now(f);
    const off = look.hidden.includes(f.name);
    const rule = n.rule;
    const adds = f.text ? 'words' : !rule ? 'none' : rule.by === 'weighted_by' || rule.by === 'approximate' ? `by ${lastOf(rule.field)}` : BY_WORDS[rule.by].replace(/ \(.*\)$/, '');
    const opened = open === f.name;
    return (
      <Fragment key={f.name}>
        <div
          role="button"
          tabIndex={0}
          aria-expanded={opened}
          onClick={() => setOpen(opened ? null : f.name)}
          onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), setOpen(opened ? null : f.name))}
          className={cn('flex min-w-0 cursor-pointer items-center gap-1.5 rounded px-1 py-0.5 hover:bg-muted/60', edits.has(f.name) ? 'bg-edited/10' : opened || f.name === focus ? 'bg-primary/10' : undefined)}
          data-field={f.name}
          title={f.name}
        >
          <IconButton
            label={`${off ? 'Show' : 'Hide'} ${f.name} on the table`}
            className={cn('size-5 shrink-0', off && 'text-muted-foreground/60')}
            onClick={(e) => {
              e.stopPropagation();
              setLook(table, { hidden: off ? look.hidden.filter((h) => h !== f.name) : [...look.hidden, f.name] });
            }}
            data-slot="field-eye"
          >
            {off ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
          </IconButton>
          <span className={cn('min-w-0 truncate', off && 'text-muted-foreground')}>{label}</span>
          {f.kind === 'calculated' && <span className="shrink-0 rounded border border-border px-1 text-xs text-muted-foreground">ƒ</span>}
          {f.needs_basis && !n.basis && <span className="shrink-0 rounded border border-warning/60 px-1 text-xs text-warning">basis?</span>}
          <span className="ml-auto shrink-0 pl-2 text-muted-foreground tabular-nums">
            {[n.unit, adds, n.basis ? BASIS_WORDS[n.basis] : ''].filter(Boolean).join(' · ')}
          </span>
        </div>
        {opened && settings(f)}
      </Fragment>
    );
  };

  const needCount = (view?.fields ?? []).filter((f) => f.needs_basis).length;
  // A field's right-click (decision 0121, decision 8): on the table or hidden, the nodes across sorted by it, its name.
  const fieldMenu = (target: HTMLElement): Menu | null => {
    const f = (view?.fields ?? []).find((x) => x.name === target.closest('[data-field]')?.getAttribute('data-field'));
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
  // Folders open when asked for, when filtering, or when a field in them is open; else closed with their count.
  const isOpen = (folder: string) => opened.has(folder) || !!find.trim() || onlyNeeds;
  const flip = (folder: string) => setOpened((o) => (o.has(folder) ? new Set([...o].filter((x) => x !== folder)) : new Set([...o, folder])));
  return (
    <Frame
      open
      onClose={onClose}
      tools={more}
      width={980}
      title={`Fields of ${name}`}
      line="Each field on the table, by folder. The eye shows or hides it; click a field for how it adds up, its basis and unit; right-click for more."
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
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <TextInput size="sm" className="min-w-0 flex-1" label="Filter fields: name or folder" placeholder="Filter fields: name or folder" value={find} onChange={setFind} />
        <Check checked={onlyNeeds} onChange={setOnlyNeeds} label="Needs a basis only">
          Needs a basis only{needCount > 0 ? ` (${needCount})` : ''}
        </Check>
        <TextButton tone="primary" onClick={() => setAdding((a) => !a)}>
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
      <RightClickMenu menuFor={fieldMenu}>
        <div className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden text-xs" data-slot="fields-list">
          {shown.needs.length > 0 && (
            <>
              <div className="mt-1 rounded bg-warning/10 px-1.5 py-1 font-semibold text-warning">Needs a basis · {shown.needs.length}</div>
              {shown.needs.map((f) => row(f, f.name))}
            </>
          )}
          {shown.groups.map(([folder, fields]) => {
            const o = isOpen(folder);
            return (
              <Fragment key={folder || '(none)'}>
                <button
                  type="button"
                  className="mt-1 flex w-full items-center gap-1 rounded px-1 py-0.5 text-left font-semibold text-muted-foreground hover:bg-muted/60"
                  aria-expanded={o}
                  onClick={() => flip(folder)}
                  data-slot="fields-folder"
                  data-folder={folder}
                >
                  {o ? <ChevronDown className="size-3.5 shrink-0" /> : <ChevronRight className="size-3.5 shrink-0" />}
                  <span className="min-w-0 truncate">{folder ? folder.split('\\').join(' › ') : 'No folder'}</span>
                  <span className="ml-auto font-normal tabular-nums">{fields.length}</span>
                </button>
                {o && fields.map((f) => row(f, lastOf(f.name)))}
              </Fragment>
            );
          })}
          {view && shown.needs.length + shown.groups.length === 0 && (
            <div className="px-1.5 py-2 text-muted-foreground" data-slot="fields-none">
              {view.fields.length === 0 ? 'No fields yet. + Field lays one out; Use a template… or + From solids brings them with the rows.' : 'No field fits.'}
            </div>
          )}
        </div>
      </RightClickMenu>
    </Frame>
  );
}

/** + Fraction set: its name, its density cuts lightest first, the qualities each fraction carries, and their basis. */
function AddFractionSet({ table, onDone }: { table: string; onDone: (said: Said) => void }) {
  const { runRecord } = useWorkspace();
  const [name, setName] = useState('Wash');
  const [cuts, setCuts] = useState('1.30 1.40 1.50 1.60 1.70 1.80');
  const [qualities, setQualities] = useState('ash');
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
      <TextInput size="sm" className="w-64" label="Its density cuts, lightest first" title="Its density cuts, lightest first: F1.30, 1.30-1.40 … S1.80" value={cuts} onChange={setCuts} />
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
      <span className="text-muted-foreground">Empty, for values typed or read in. To fill it from yield and ash grids, use + Washability under Steps.</span>
    </div>
  );
}
