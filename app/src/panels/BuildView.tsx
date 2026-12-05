import { open as openFile } from '@tauri-apps/plugin-dialog';
import { ArrowDown, ArrowUp, Play, Plus, RefreshCw, X } from 'lucide-react';
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react';
import { type BuildView as Build, type CheckResult, joinRuns, objectsAttributes, type ReadyCheck, type RunStep, type ScheduleReady, tableBuildView, tableModel, type TableModelView, tableScheduleReady, undoMark } from '@/bridge';
import { Disclosure, FilterInput, IconButton, ok, PanelButton, refused, SAID_CLASS, type Said, SaidLine, Select, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import type { Attributes, When } from '../filters';
import { useWorkspace } from '@/workspace/context';
import { onItem, openItem, setTableView, takeSettings } from '@/workspace/tablesSide';
import { CalculatedEditor } from './CalculatedEditor';
import { CaseSetup } from './CaseSetup';
import { FieldsDialog } from './FieldsDialog';
import { LevelsDialog } from './LevelsDialog';
import { SchemaSheet } from './SchemaSheet';
import { fillsAll, fillWords, LEVEL_SETS, levelSet } from './levelWords';
import { blocksFitting } from './newCase';
import { runTableSteps } from './tableRun';
import { byHandRow } from './buildWords';
import { askCheck } from './checks';
import { CheckForm, CheckRow, useTableChecks } from './ChecksView';
import { TakeInAgain } from './TakeInAgain';
import { askGrid } from './ranges';
import { READY_MARK, readyFix, type ReadyFix, readyHeadline } from './scheduleReady';

/**
 * A table's Build tab (decision 0117, decisions 2 and 5 to 8; the Build a table plan's workstream 2b): its schema, its
 * inputs and its steps, each with its + buttons, and Run. Nothing has to come first, and an empty part says what its +
 * buttons do. Every change is a command, the table's next revision, one undo; Run runs the steps one at a time with
 * Cancel between them, as one undo.
 */
export function BuildView({ table }: { table: { id: string; name: string } }) {
  const { summary } = useWorkspace();
  const changed = (summary?.objects ?? []).map((o) => `${o.id}:${o.revision}`).join(',');
  const [build, setBuild] = useState<Build | null>(null);
  const [model, setModel] = useState<TableModelView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [said, setSaid] = useState<Said | null>(null);
  // The reserves dataflow's own settings, today's Setup view, opened from its step (decision 2).
  const [settings, setSettings] = useState(() => takeSettings(table.id));
  // Kept in its tab, so its settings asked for while it shows open here too.
  useEffect(() => onItem(() => takeSettings(table.id) && setSettings(true)), [table.id]);
  useEffect(() => {
    let live = true;
    void Promise.all([tableBuildView(table.id), tableModel(table.id)])
      .then(([b, m]) => live && (setBuild(b), setModel(m), setError(null)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [table.id, changed]);
  // Keyed by its table, so a table opened is a Build made afresh: its settings asked for are read once, as it's made.
  useEffect(() => setSaid(null), [table.id]);

  // Esc leaves its settings for Build, as Done does.
  useEffect(() => {
    if (!settings) return;
    const leave = (e: KeyboardEvent) => e.key === 'Escape' && setSettings(false);
    window.addEventListener('keydown', leave);
    return () => window.removeEventListener('keydown', leave);
  }, [settings]);

  if (settings) return <CaseSetup table={table.id} onDone={() => setSettings(false)} />;
  return (
    <div className="min-h-0 flex-1 overflow-auto text-xs" data-slot="build" data-table={table.id}>
      <RunBar table={table} steps={build?.steps.length ?? 0} onSaid={setSaid} />
      <div className="px-3">
        <SaidLine said={said} slot="build-said" />
        {error && <div className="text-destructive">{error}</div>}
      </div>
      {build && model && (
        <div className="max-w-[72rem] space-y-4 p-3">
          <Schema table={table} model={model} onSaid={setSaid} />
          <Inputs table={table} build={build} model={model} onSaid={setSaid} />
          <Steps table={table} build={build} model={model} onSaid={setSaid} onSettings={() => setSettings(true)} />
          <Checks table={table} onSaid={setSaid} />
          <Ready table={table} fields={model.fields.length} changed={changed} />
        </div>
      )}
    </div>
  );
}

/** A part of Build: its title, what it is, its + buttons, and what's in it, or what to do where it's empty. */
function Part({ title, line, add, empty, children, slot }: { title: string; line: string; add: ReactNode; empty: string | null; children: ReactNode; slot: string }) {
  return (
    <section className="rounded border border-border bg-card" data-slot={slot}>
      <div className="flex flex-wrap items-center gap-2 border-b border-border px-3 py-1.5">
        <span className="text-sm font-semibold">{title}</span>
        <span className="text-muted-foreground">{line}</span>
        <span className="ml-auto flex flex-wrap items-center gap-1">{add}</span>
      </div>
      <div className="px-3 py-2">{empty ? <div className="text-muted-foreground" data-slot={`${slot}-empty`}>{empty}</div> : children}</div>
    </section>
  );
}

/** Run (decision 8): the steps one at a time, each said as it goes, Cancel between them, one undo. */
function RunBar({ table, steps, onSaid }: { table: { id: string; name: string }; steps: number; onSaid: (s: Said | null) => void }) {
  const { runRecord, undoTo } = useWorkspace();
  const [line, setLine] = useState<string | null>(null);
  const cancel = useRef(false);
  const run = async () => {
    cancel.current = false;
    onSaid(null);
    setLine('Starting…');
    try {
      onSaid(await runTableSteps(table, { runRecord, undoTo }, setLine, () => cancel.current));
    } finally {
      setLine(null);
    }
  };
  return (
    <div className="flex flex-wrap items-center gap-2 border-b border-border bg-muted/40 px-3 py-1.5" data-slot="build-run-bar">
      <PanelButton row variant="default" disabled={line !== null} onClick={() => void run()} title="Runs the steps in order, one undo; never reads an input again (Refresh does)" data-slot="build-run">
        <Play className="size-3" /> Run
      </PanelButton>
      {line !== null ? (
        <>
          <span className="text-muted-foreground" data-slot="build-running">
            {line}
          </span>
          <PanelButton row onClick={() => (cancel.current = true)} title="Stops before the next step and takes back what this Run did" data-slot="build-cancel">
            Cancel
          </PanelButton>
        </>
      ) : (
        <span className="text-muted-foreground">{steps === 0 ? 'No steps: Run reads its solids again, if it has any, and nothing else.' : 'Runs its steps in order, one undo.'}</span>
      )}
    </div>
  );
}

const KIND_WORDS: Record<string, string> = { source: 'from its inputs', entered: 'typed in', written: 'by a step', calculated: 'a formula' };

/**
 * Schema (decision 5; decision 0118): two parts, the levels (the table's structure, top down) and then the fields (what
 * sits inside it), each with how it adds up; levels named before any data, Strip › Block › Seam in one click; + Field
 * before or after any data.
 */
function Schema({ table, model, onSaid }: { table: { id: string; name: string }; model: TableModelView; onSaid: (s: Said | null) => void }) {
  const { runRecord } = useWorkspace();
  const [dialog, setDialog] = useState<'levels' | 'schema' | null>(null);
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState('');
  const [words, setWords] = useState(false);
  const [unit, setUnit] = useState('');
  const [kind, setKind] = useState('source');
  // The first ten, so Inputs and Steps stay in sight; the rest a click away.
  const [allFields, setAllFields] = useState(false);
  const shown = allFields ? model.fields : model.fields.slice(0, 10);
  const add = async () => {
    const reply = await runRecord('table.add_field', { table: table.id, name: name.trim(), words, unit: unit.trim(), kind });
    onSaid(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') ?? `${name} added`));
    if (!reply.error) (setName(''), setUnit(''));
  };
  const levels = model.levels;
  const setOf = async (names: string[]) => {
    const reply = await runRecord('table.levels', { table: table.id, levels: levelSet(names) });
    onSaid(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') ?? `levels ${names.join(' › ')}`));
  };
  return (
    <Part
      title="Schema"
      line="Its levels, the structure every row sits in, then its fields, what each row holds."
      slot="build-schema"
      empty={null}
      add={
        <>
          <PanelButton row onClick={() => setDialog('levels')} data-slot="build-levels">
            Levels…
          </PanelButton>
          <PanelButton row onClick={() => setDialog('schema')} title="The whole schema as one sheet: many changes, Excel copy and paste, one Apply, one undo" data-slot="build-edit-schema">
            Edit schema…
          </PanelButton>
          <PanelButton row onClick={() => setAdding((a) => !a)} data-slot="build-add-field">
            <Plus className="size-3" /> Field
          </PanelButton>
        </>
      }
    >
      <div className="space-y-2">
        <div className="rounded border border-border bg-muted/40 px-2 py-1.5" data-slot="build-levels-part">
          <div className="mb-1 text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">Levels</div>
          {levels.length ? (
            <div className="flex flex-wrap items-center gap-1" data-slot="build-levels-chain">
              {levels.map((l, i) => (
                <span key={l.name} className="inline-flex items-center gap-1">
                  {i > 0 && <span className="text-muted-foreground">›</span>}
                  <span className="rounded border border-border bg-card px-1.5 py-0.5 font-semibold" data-slot="build-level" data-name={l.name} title={positionsTip(l.positions ?? [])}>
                    {l.name}
                  </span>
                  <span className="text-muted-foreground tabular-nums">{(l.positions ?? []).length.toLocaleString('en-AU')}</span>
                </span>
              ))}
            </div>
          ) : (
            <div className="flex flex-wrap items-center gap-2" data-slot="build-levels-none">
              <span className="text-muted-foreground">None yet. Name them before any data, top down:</span>
              {LEVEL_SETS.map((names) => (
                <PanelButton row key={names.join('›')} onClick={() => void setOf(names)} data-slot="build-levels-set" data-names={names.join(' › ')}>
                  {names.join(' › ')}
                </PanelButton>
              ))}
              <span className="text-muted-foreground">or Levels… to type your own.</span>
            </div>
          )}
        </div>
        <div className="text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">Fields</div>
        {adding && (
          <div className="flex flex-wrap items-center gap-2 rounded border border-border p-1.5" data-slot="build-field-form">
            <TextInput className="h-6 w-40" value={name} onChange={setName} label="The field's name" placeholder="name" />
            <Select className="h-6 w-28" value={words ? 'words' : 'numbers'} onChange={(e) => setWords(e.target.value === 'words')} aria-label="Numbers or words">
              <option value="numbers">numbers</option>
              <option value="words">words</option>
            </Select>
            {!words && <TextInput className="h-6 w-20" value={unit} onChange={setUnit} label="Its unit" placeholder="unit" />}
            <Select className="h-6 w-40" value={kind} onChange={(e) => setKind(e.target.value)} aria-label="What fills it">
              <option value="source">from its inputs</option>
              <option value="entered">typed in</option>
              <option value="written">by a step</option>
            </Select>
            <PanelButton row variant="default" disabled={!name.trim()} onClick={() => void add()} data-slot="build-field-add">
              Add the field
            </PanelButton>
          </div>
        )}
        {model.fields.length === 0 ? (
          <div className="text-muted-foreground" data-slot="build-schema-empty">
            No fields yet. + Field lays one out before any data; an input or a step that brings fields adds them at the end.
          </div>
        ) : (
          <table className="w-full border-collapse" data-slot="build-fields-table">
            <thead className="text-left text-[11px] text-muted-foreground">
              <tr>
                <th className="py-0.5 pr-2 font-semibold">Field</th>
                <th className="py-0.5 pr-2 font-semibold">Filled</th>
                <th className="py-0.5 pr-2 font-semibold">Unit</th>
                <th className="py-0.5 pr-2 font-semibold">Basis</th>
                <th className="py-0.5 font-semibold">Adds up</th>
              </tr>
            </thead>
            <tbody>
              {shown.map((f) => (
                <tr key={f.name} className="border-t border-border" data-slot="build-field" data-name={f.name}>
                  <td className="py-0.5 pr-2">{f.name}</td>
                  <td className="py-0.5 pr-2 text-muted-foreground">{KIND_WORDS[f.kind] ?? f.kind}</td>
                  <td className="py-0.5 pr-2 text-muted-foreground">{f.text ? 'words' : f.unit || '–'}</td>
                  <td className={cn('py-0.5 pr-2 text-muted-foreground', f.needs_basis && 'text-warning')}>{f.basis ? f.basis.replace('_', ' ') : f.needs_basis ? 'needs one' : '–'}</td>
                  <td className="py-0.5 text-muted-foreground">{f.rule ? ruleWords(f.rule) : '–'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {model.fields.length > 10 && (
          <Disclosure open={allFields} onToggle={() => setAllFields((a) => !a)} slot="build-fields-more">
            {allFields ? 'The first ten only' : `${model.fields.length - shown.length} more fields`}
          </Disclosure>
        )}
      </div>
      {dialog === 'levels' && <LevelsDialog table={table.id} name={table.name} onClose={() => setDialog(null)} />}
      {dialog === 'schema' && <SchemaSheet table={table.id} name={table.name} onClose={() => setDialog(null)} />}
    </Part>
  );
}

/** A level's positions on hover: how many, and the first dozen. */
function positionsTip(positions: string[]): string {
  if (positions.length === 0) return 'No positions yet: an input fills them';
  return `${positions.length.toLocaleString('en-AU')} positions: ${positions.slice(0, 12).join(', ')}${positions.length > 12 ? '…' : ''}`;
}

/** How a field adds up, in a word or two. */
function ruleWords(rule: { by: string; field?: string }): string {
  if (rule.by === 'sum') return 'adds';
  if (rule.by === 'weighted_by') return `weighted by ${rule.field ?? ''}`.trim();
  return rule.by.replace('_', ' ');
}

/**
 * Inputs (decision 6): a row each with its rows; Refresh and Remove; + From solids, + From a CSV, + By hand. Under each,
 * how it fills the table's levels (decision 0118): by name, or a column picked where the names differ.
 */
function Inputs({ table, build, model, onSaid }: { table: { id: string; name: string }; build: Build; model: TableModelView; onSaid: (s: Said | null) => void }) {
  const { runRecord } = useWorkspace();
  const [form, setForm] = useState<'solids' | 'hand' | 'again' | null>(null);
  const said = (reply: { error?: string; record?: { messages: string[] } }, fallback: string) => onSaid(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') || fallback));
  const csv = async () => {
    const path = await openFile({ multiple: false, filters: [{ name: 'Table', extensions: ['csv'] }] });
    if (typeof path !== 'string') return;
    said(await runRecord('table.add_input', { table: table.id, input: { kind: 'csv', path } }), 'the CSV read in');
  };
  const refresh = async (at: number, how: string) => {
    if (how === 'solids') return setForm('again');
    said(await runRecord('table.refresh_input', { table: table.id, at }), 'read again');
  };
  const remove = async (at: number) => said(await runRecord('table.remove_input', { table: table.id, at }), 'taken off');
  const pick = async (at: number, level: string, column: string) => said(await runRecord('table.input_levels', { table: table.id, at, levels: { [level]: column } }), `${level} ← ${column}`);
  const pickable = model.fields.map((f) => f.name).filter((n) => n !== 'input');
  const hasSolids = build.inputs.some((i) => i.kind === 'solids');
  return (
    <Part
      title="Inputs"
      line="Where its rows come from. Each is read when it's added, and again only on Refresh."
      slot="build-inputs"
      empty={build.inputs.length === 0 && !form ? '+ From solids copies block solids onto a layer of its own, a row a solid; + From a CSV reads a file, a row a line; + By hand types rows in.' : null}
      add={
        <>
          <PanelButton row onClick={() => setForm(form === 'solids' ? null : 'solids')} disabled={hasSolids} title={hasSolids ? 'It has its solids: Refresh on them takes in what changed' : 'Block solids copied or moved onto a layer of its own'} data-slot="build-add-solids">
            <Plus className="size-3" /> From solids
          </PanelButton>
          <PanelButton row onClick={() => void csv()} data-slot="build-add-csv">
            <Plus className="size-3" /> From a CSV
          </PanelButton>
          <PanelButton row onClick={() => setForm(form === 'hand' ? null : 'hand')} data-slot="build-add-hand">
            <Plus className="size-3" /> By hand
          </PanelButton>
        </>
      }
    >
      {form === 'solids' && <FromSolids table={table} onDone={(s) => (onSaid(s), s.tone === 'ok' && setForm(null))} />}
      {form === 'hand' && <ByHand table={table} onDone={(s) => (onSaid(s), s.tone === 'ok' && setForm(null))} />}
      {form === 'again' && <TakeInAgain table={table} onDone={(s) => (onSaid(s), s.tone === 'ok' && setForm(null))} />}
      <ol className="space-y-0.5">
        {build.inputs.map((input, at) => (
          <li key={`${input.label}:${at}`} className="flex flex-wrap items-center gap-2 border-t border-border py-1 first:border-t-0" data-slot="build-input" data-kind={input.kind} data-label={input.label} data-rows={input.rows}>
            <span className="w-28 font-semibold">{input.kind}</span>
            <span className="min-w-0 flex-1 truncate text-muted-foreground" title={input.detail}>
              {input.label !== input.kind && input.kind !== 'solids' ? `${input.label}: ` : ''}
              {input.detail}
            </span>
            <span className="tabular-nums text-muted-foreground">{input.rows.toLocaleString('en-AU')} rows</span>
            {input.refresh && (
              <IconButton label={input.refresh === 'solids' ? 'Take in again: what changed on the design, ticked to take in' : 'Read the file again'} onClick={() => void refresh(at, input.refresh)} data-slot="build-input-refresh">
                <RefreshCw className="size-3" />
              </IconButton>
            )}
            <IconButton label="Take this input off, and its rows" onClick={() => void remove(at)} data-slot="build-input-remove">
              <X className="size-3" />
            </IconButton>
            {input.levels.length > 0 && (
              <div className="flex w-full flex-wrap items-center gap-x-3 gap-y-1 pl-28" data-slot="build-input-fills" data-all={fillsAll(input.levels) ? '' : undefined}>
                {input.levels.map((f) => (
                  <span key={f.level} className={cn('inline-flex items-center gap-1', (f.from === null || f.without > 0) && 'text-warning')} data-slot="build-input-fill" data-level={f.level}>
                    {fillWords(f)}
                    {input.picks && (
                      <Select
                        className="h-5 w-32"
                        aria-label={`The column that fills ${f.level}`}
                        value={f.from && pickable.includes(f.from) ? f.from : ''}
                        onChange={(e) => void pick(at, f.level, e.target.value)}
                        data-slot="build-input-pick"
                      >
                        <option value="">{f.from ? 'by its name' : 'pick a column…'}</option>
                        {pickable.map((n) => (
                          <option key={n} value={n}>
                            {n}
                          </option>
                        ))}
                      </Select>
                    )}
                  </span>
                ))}
              </div>
            )}
          </li>
        ))}
      </ol>
    </Part>
  );
}

/** + From solids: which blocks (the Reserves template's first question), copied or moved onto the table's own layer. */
function FromSolids({ table, onDone }: { table: { id: string; name: string }; onDone: (s: Said) => void }) {
  const { summary, runRecord } = useWorkspace();
  const objects = summary?.objects ?? [];
  const owned = new Set(objects.filter((o) => o.kind === 'table' && o.own_layer).map((o) => o.own_layer as string));
  const layers = (summary?.layers ?? []).flatMap((l) => {
    const n = objects.filter((o) => o.layer === l.id && o.kind === 'solid').length;
    return n > 0 && !owned.has(l.id) ? [{ id: l.id, name: l.name, count: n }] : [];
  });
  const [layer, setLayer] = useState(() => [...layers].sort((a, b) => b.count - a.count)[0]?.id ?? '');
  const [some, setSome] = useState(false);
  const [when, setWhen] = useState<When>({});
  const [move, setMove] = useState(false);
  const onLayer = useMemo(() => objects.filter((o) => o.kind === 'solid' && o.layer === layer), [objects, layer]);
  const [attributes, setAttributes] = useState<Attributes[]>([]);
  useEffect(() => {
    let live = true;
    void objectsAttributes(onLayer.map((s) => s.id)).then((a) => live && setAttributes(a as Attributes[]));
    return () => {
      live = false;
    };
  }, [onLayer.map((s) => s.id).join(',')]);
  const picked = blocksFitting(onLayer, attributes, layer, some ? when : {});
  const take = async () => {
    const reply = await runRecord('table.add_input', { table: table.id, input: { kind: 'solids', solids: picked, how: move ? 'move' : 'copy' } });
    onDone(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') ?? 'taken in'));
  };
  return (
    <div className="mb-2 space-y-1.5 rounded border border-border p-2" data-slot="build-solids-form">
      <div className="flex flex-wrap items-center gap-2">
        <span className="w-24 text-muted-foreground">Blocks on</span>
        <Select className="h-7 w-64" aria-label="The layer the blocks are on" value={layer} onChange={(e) => setLayer(e.target.value)}>
          {layers.length === 0 && <option value="">No design layer has solids yet</option>}
          {layers.map((l) => (
            <option key={l.id} value={l.id}>
              {l.name} ({l.count.toLocaleString('en-AU')} solids)
            </option>
          ))}
        </Select>
        <Select className="h-7 w-48" aria-label="Copy or move them" value={move ? 'move' : 'copy'} onChange={(e) => setMove(e.target.value === 'move')}>
          <option value="copy">copied, the design kept</option>
          <option value="move">moved off the design</option>
        </Select>
      </div>
      <Disclosure open={some} onToggle={() => setSome((s) => !s)} slot="build-solids-some">
        Only some of them…
      </Disclosure>
      {some && <FilterInput className="w-72" rows={attributes} value={when} onChange={setWhen} label="Which of the blocks: a filter, none for all" />}
      <div className="flex items-center gap-2">
        <PanelButton row variant="default" disabled={picked.length === 0} onClick={() => void take()} data-slot="build-solids-take">
          Take {picked.length.toLocaleString('en-AU')} solids in
        </PanelButton>
        <span className="text-muted-foreground">onto {table.name} solids, a layer of its own: cutting the design again changes nothing in it.</span>
      </div>
    </div>
  );
}

/** + By hand: a row typed in as `name: value; name: value`, numbers where the field is numbers. */
function ByHand({ table, onDone }: { table: { id: string; name: string }; onDone: (s: Said) => void }) {
  const { runRecord } = useWorkspace();
  const [text, setText] = useState('');
  const row = byHandRow(text);
  const add = async () => {
    if (!row) return;
    const reply = await runRecord('table.add_rows', { table: table.id, rows: [row] });
    onDone(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') ?? 'typed in'));
    if (!reply.error) setText('');
  };
  return (
    <div className="mb-2 flex flex-wrap items-center gap-2 rounded border border-border p-2" data-slot="build-hand-form">
      <TextInput className="h-7 w-96" value={text} onChange={setText} label="A row: each field and its value" placeholder="name: stockpile A; volume: 4000; material: coal" />
      <PanelButton row variant="default" disabled={!row} onClick={() => void add()} data-slot="build-hand-add">
        Add the row
      </PanelButton>
      <span className="text-muted-foreground">A field it hasn't got is added, typed in.</span>
    </div>
  );
}

/** Steps (decision 7): a row each, in order, with up, down and Remove; + Interrogate, + Dataflow, + Script, + Formula. */
function Steps({ table, build, model, onSaid, onSettings }: { table: { id: string; name: string }; build: Build; model: TableModelView; onSaid: (s: Said | null) => void; onSettings: () => void }) {
  const { summary, runRecord } = useWorkspace();
  const [form, setForm] = useState<'interrogate' | 'reserves' | 'rows' | 'script' | 'formula' | null>(null);
  const said = (reply: { error?: string; record?: { messages: string[] } }, fallback: string) => onSaid(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') || fallback));
  const move = async (from: number, to: number) => said(await runRecord('table.move_step', { table: table.id, from, to }), 'moved');
  const remove = async (at: number) => said(await runRecord('table.remove_step', { table: table.id, at }), 'taken out');
  const add = async (step: RunStep) => {
    // A dataflow added is made the table's own (0112), one undo with the step.
    const mark = await undoMark();
    const reply = await runRecord('table.add_step', { table: table.id, step });
    if (!reply.error && reply.record && (step.kind === 'reserves' || step.kind === 'rows')) {
      const owned = await runRecord('table.own_recipe', { table: table.id });
      if (!owned.error) await joinRuns(mark, reply.record.run);
    }
    said(reply, 'added');
    if (!reply.error) setForm(null);
  };
  const objects = summary?.objects ?? [];
  const models = objects.filter((o) => o.kind === 'seam_model');
  const flows = objects.filter((o) => o.kind === 'dataflow' && (!o.attributes?.owner || o.attributes.owner === table.id));
  const scripts = objects.filter((o) => o.kind === 'script');
  const hasReserves = build.steps.some((s) => s.step.kind === 'reserves');
  const numbers = model.fields.filter((f) => !f.text).map((f) => f.name);
  const button = (f: Exclude<typeof form, null>, words: string, tip: string, disabled = false) => (
    <PanelButton row variant={form === f ? 'default' : 'outline'} onClick={() => setForm(form === f ? null : f)} disabled={disabled} title={tip} data-slot={`build-add-${f}`}>
      <Plus className="size-3" /> {words}
    </PanelButton>
  );
  return (
    <Part
      title="Steps"
      line="What Run does to its rows, in order. None are needed."
      slot="build-steps"
      empty={build.steps.length === 0 && !form ? 'No steps: a table of its inputs alone is a finished table. + Interrogate samples seam grids into its solids; + Dataflow works out reserves; + Script and + Formula add columns.' : null}
      add={
        <>
          {button('interrogate', 'Interrogate', 'Seam grids sampled into each of its solids')}
          {button('reserves', 'Reserves dataflow', hasReserves ? 'It has its reserves dataflow' : 'Makes its rows from its solids: tonnes and qualities a block, seam and bench', hasReserves)}
          {button('rows', 'Row dataflow', 'A dataflow on its rows after the reserves dataflow', !hasReserves)}
          {button('script', 'Script', "A table script putting its columns on the table's rows")}
          {button('formula', 'Formula', 'A calculated field, worked out from each row whenever it is shown')}
        </>
      }
    >
      {form === 'interrogate' && <PickOne label="Seam model" none="No seam model yet: build one on Design (Geology)" choices={models} onPick={(id) => void add({ kind: 'interrogate', model: id })} slot="build-interrogate-form" />}
      {form === 'reserves' && <ReservesForm flows={flows} models={models} onAdd={(dataflow, model) => void add({ kind: 'reserves', dataflow, ...(model ? { model } : {}) })} />}
      {form === 'rows' && <PickOne label="Row dataflow" none="No dataflow in the project yet" choices={flows} onPick={(id) => void add({ kind: 'rows', dataflow: id })} slot="build-rows-form" />}
      {form === 'script' && <PickOne label="Script" none="No script yet: + New script on the Library page" choices={scripts} onPick={(id) => void add({ kind: 'script', script: id })} slot="build-script-form" />}
      {form === 'formula' && <CalculatedEditor table={table.id} numbers={numbers} editing={null} picked={null} onClose={() => setForm(null)} />}
      <ol className="space-y-0.5">
        {build.steps.map((s, at) => (
          <li key={`${s.kind}:${at}`} className="flex flex-wrap items-center gap-2 border-t border-border py-1 first:border-t-0" data-slot="build-step" data-kind={s.step.kind}>
            <span className="w-5 text-right tabular-nums text-muted-foreground">{at + 1}</span>
            <span className="w-40 font-semibold">{s.kind}</span>
            <span className="min-w-0 flex-1 truncate text-muted-foreground" title={s.detail}>
              {s.detail}
            </span>
            {s.step.kind === 'reserves' && (
              <>
                <PanelButton row onClick={() => setTableView('recipe', table.id)} title="Follow a block through its steps: what each read and did" data-slot="build-step-open">
                  Its steps
                </PanelButton>
                <PanelButton row onClick={onSettings} title="Its add-ons, settings tables in order and where each field comes from" data-slot="build-step-settings">
                  Settings…
                </PanelButton>
              </>
            )}
            {s.step.kind === 'script' && (
              <PanelButton row onClick={() => openItem('dataflows', (s.step as { script: string }).script)} data-slot="build-step-open">
                Open
              </PanelButton>
            )}
            <IconButton label="Up" disabled={at === 0} onClick={() => void move(at, at - 1)} data-slot="build-step-up">
              <ArrowUp className="size-3" />
            </IconButton>
            <IconButton label="Down" disabled={at === build.steps.length - 1} onClick={() => void move(at, at + 1)} data-slot="build-step-down">
              <ArrowDown className="size-3" />
            </IconButton>
            <IconButton label="Take this step out; what it wrote stays until Run" onClick={() => void remove(at)} data-slot="build-step-remove">
              <X className="size-3" />
            </IconButton>
          </li>
        ))}
      </ol>
      {model.fields.some((f) => f.kind === 'calculated') && (
        <div className={cn('pt-1 text-muted-foreground')} data-slot="build-formulas">
          Formulas, worked out whenever shown: {model.fields.filter((f) => f.kind === 'calculated').map((f) => f.name).join(', ')}
        </div>
      )}
    </Part>
  );
}

/**
 * Checks (0117, workstream 4b): a line each, a tick, cross or question, its name and what it found, worked out whenever
 * shown, so a Run updates them. + Check opens the short form; a failed check's rows open on Analyse.
 */
function Checks({ table, onSaid }: { table: { id: string; name: string }; onSaid: (s: Said | null) => void }) {
  const { runRecord } = useWorkspace();
  const { checks, error } = useTableChecks(table.id);
  const [form, setForm] = useState<{ editing: CheckResult | null } | null>(null);
  useEffect(() => setForm(null), [table.id]);
  const remove = async (r: CheckResult) => {
    const reply = await runRecord('table.remove_check', { table: table.id, check: r.check.id });
    onSaid(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') || 'taken off'));
  };
  const open = (r: CheckResult) => {
    askCheck(table.id, r.check.id);
    setTableView('analyse', table.id);
  };
  const failing = (checks ?? []).filter((c) => c.outcome === 'fails').length;
  return (
    <Part
      title="Checks"
      line={checks && checks.length > 0 ? (failing > 0 ? `${failing} of ${checks.length} failing. A check never stops Run.` : 'Whether its numbers hold, worked out whenever shown.') : 'Whether its numbers hold, worked out whenever shown. None are needed.'}
      slot="build-checks"
      empty={checks && checks.length === 0 && !form ? 'No checks: + Check adds one. No rows like these (ash: >40), a total within a tolerance of a number or another table, or every block balances.' : null}
      add={
        <PanelButton row variant={form && !form.editing ? 'default' : 'outline'} onClick={() => setForm(form && !form.editing ? null : { editing: null })} title="A check on its numbers: no rows like these, a total within a tolerance, or every block balances" data-slot="build-add-check">
          <Plus className="size-3" /> Check
        </PanelButton>
      }
    >
      {form && (
        <CheckForm
          key={form.editing?.check.id ?? 'new'}
          table={table}
          editing={form.editing}
          onDone={(s) => (onSaid(s), setForm(null))}
          onCancel={() => setForm(null)}
        />
      )}
      {error && <div className="text-destructive">{error}</div>}
      <ol className="space-y-0.5" data-slot="build-check-list">
        {(checks ?? []).map((r) => (
          <CheckRow key={r.check.id} result={r} onEdit={() => setForm({ editing: r })} onRemove={() => void remove(r)} onOpen={() => open(r)} />
        ))}
      </ol>
    </Part>
  );
}

/**
 * Ready for a schedule (0117, workstream 5b): the four lines a schedule asks of a table, each a tick or an orange ! with
 * what's missing, and beside one not met the button that fixes it: Levels…, Fields… on the field it names, or the Grid on
 * the first node named twice. Worked out whenever shown; a failing check is said, never a reason it isn't ready.
 */
function Ready({ table, fields, changed }: { table: { id: string; name: string }; fields: number; changed: string }) {
  const [ready, setReady] = useState<ScheduleReady | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dialog, setDialog] = useState<ReadyFix | null>(null);
  useEffect(() => {
    let live = true;
    void tableScheduleReady(table.id)
      .then((r) => live && (setReady(r), setError(null)))
      .catch((e) => live && (setReady(null), setError(String(e))));
    return () => {
      live = false;
    };
  }, [table.id, changed]);
  useEffect(() => setDialog(null), [table.id]);
  const fix = (f: ReadyFix) => {
    if (f.kind !== 'grid') return setDialog(f);
    askGrid({ table: table.id, when: f.when, then: 'open' });
    setTableView('grid', table.id);
  };
  const head = ready ? readyHeadline(ready) : null;
  return (
    <Part
      title="Ready for a schedule"
      line="The four lines a schedule asks of it, worked out whenever shown. A failing check is said, not counted."
      slot="build-ready"
      empty={null}
      add={null}
    >
      {error && <div className="text-destructive">{error}</div>}
      {ready && head && (
        <div className="space-y-1">
          <div className={SAID_CLASS[head.tone]} data-slot="build-ready-head" data-ready={ready.ready}>
            {head.words}
          </div>
          <ol className="space-y-0.5" data-slot="build-ready-lines">
            {ready.lines.map((l) => (
              <ReadyLine key={l.line} line={l} fields={fields} onFix={fix} />
            ))}
          </ol>
          {ready.schedule_fields.length > 0 && (
            <div className="truncate pt-1 text-muted-foreground" title={ready.schedule_fields.join(', ')} data-slot="build-ready-scheduled">
              Scheduled fields: {ready.schedule_fields.join(', ')}
            </div>
          )}
        </div>
      )}
      {dialog?.kind === 'levels' && <LevelsDialog table={table.id} name={table.name} onClose={() => setDialog(null)} />}
      {dialog?.kind === 'fields' && <FieldsDialog table={table.id} name={table.name} focus={dialog.focus} needsOnly={dialog.needsOnly} onClose={() => setDialog(null)} />}
    </Part>
  );
}

/** One of the four lines: its mark, its title, what it found, and the button that fixes it where it isn't met. */
function ReadyLine({ line, fields, onFix }: { line: ReadyCheck; fields: number; onFix: (f: ReadyFix) => void }) {
  const tone = line.ok ? 'ok' : 'warning';
  const f = readyFix(line);
  return (
    <li className="flex flex-wrap items-center gap-2 border-t border-border py-1 first:border-t-0" data-slot="build-ready-line" data-line={line.line} data-ok={line.ok}>
      <span className={cn('w-3 shrink-0 text-center font-semibold', SAID_CLASS[tone])} aria-label={line.ok ? 'met' : 'missing'}>
        {READY_MARK[tone]}
      </span>
      <span className="w-56 shrink-0 font-semibold">{line.title}</span>
      <span className={cn('min-w-0 flex-1', line.ok ? 'text-muted-foreground' : SAID_CLASS.warning)} title={line.said}>
        {line.said}
      </span>
      {f && (
        <PanelButton row onClick={() => onFix(f)} disabled={f.kind === 'fields' && fields === 0} title={f.tip} data-slot="build-ready-fix" data-fix={f.kind}>
          {f.words}
        </PanelButton>
      )}
    </li>
  );
}

/** One of a kind picked from a list, added at once. */
function PickOne({ label, none, choices, onPick, slot }: { label: string; none: string; choices: { id: string; name: string }[]; onPick: (id: string) => void; slot: string }) {
  const [id, setId] = useState(choices[0]?.id ?? '');
  return (
    <div className="mb-2 flex flex-wrap items-center gap-2 rounded border border-border p-2" data-slot={slot}>
      <span className="w-24 text-muted-foreground">{label}</span>
      <Select className="h-7 w-64" aria-label={label} value={id} onChange={(e) => setId(e.target.value)}>
        {choices.length === 0 && <option value="">{none}</option>}
        {choices.map((c) => (
          <option key={c.id} value={c.id}>
            {c.name}
          </option>
        ))}
      </Select>
      <PanelButton row variant="default" disabled={!id} onClick={() => onPick(id)} data-slot={`${slot}-add`}>
        Add the step
      </PanelButton>
    </div>
  );
}

/** + Reserves dataflow: the dataflow and the seam model that orders each column; the table gets its own copy. */
function ReservesForm({ flows, models, onAdd }: { flows: { id: string; name: string }[]; models: { id: string; name: string }[]; onAdd: (dataflow: string, model: string | null) => void }) {
  const [flow, setFlow] = useState(flows[0]?.id ?? '');
  const [model, setModel] = useState(models[0]?.id ?? '');
  return (
    <div className="mb-2 flex flex-wrap items-center gap-2 rounded border border-border p-2" data-slot="build-reserves-form">
      <span className="w-24 text-muted-foreground">Dataflow</span>
      <Select className="h-7 w-56" aria-label="The reserves dataflow" value={flow} onChange={(e) => setFlow(e.target.value)}>
        {flows.length === 0 && <option value="">No dataflow yet: Use a template… makes a starter</option>}
        {flows.map((c) => (
          <option key={c.id} value={c.id}>
            {c.name}
          </option>
        ))}
      </Select>
      <span className="text-muted-foreground">ordered by</span>
      <Select className="h-7 w-48" aria-label="The seam model that orders each column" value={model} onChange={(e) => setModel(e.target.value)}>
        {models.length === 0 && <option value="">No seam model yet</option>}
        {models.map((c) => (
          <option key={c.id} value={c.id}>
            {c.name}
          </option>
        ))}
      </Select>
      <PanelButton row variant="default" disabled={!flow || !model} onClick={() => onAdd(flow, model || null)} data-slot="build-reserves-form-add">
        Add the step
      </PanelButton>
      <span className="text-muted-foreground">The table gets its own copy, so changing it changes no other table.</span>
    </div>
  );
}
