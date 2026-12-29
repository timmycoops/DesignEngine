import { open as openFile } from '@tauri-apps/plugin-dialog';
import { ArrowDown, ArrowUp, Plus, RefreshCw, X } from 'lucide-react';
import { type ReactNode, useEffect, useMemo, useState } from 'react';
import { type BuildView as Build, type CheckResult, joinRuns, objectsAttributes, type PlantOn, type ReadyCheck, type RunStep, type ScheduleReady, tableBuildView, tableModel, type TableModelView, tableScheduleReady, undoMark } from '@/bridge';
import { Disclosure, FilterInput, IconButton, type Menu, type MenuLine, ok, PanelButton, refused, RightClickMenu, SAID_CLASS, type Said, Select, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import type { Attributes, When } from '../filters';
import { useWorkspace } from '@/workspace/context';
import { openItem, setTableView, showParam } from '@/workspace/tablesSide';
import { CalculatedEditor } from './CalculatedEditor';
import { CsvMappingDialog } from './CsvMappingDialog';
import { fillsAll, fillWords } from './levelWords';
import { blocksFitting } from './newCase';
import { byHandRow } from './buildWords';
import { useTableAnalyse } from './AnalyseView';
import { CheckForm, CheckPane, CheckRow, useTableChecks } from './ChecksView';
import { TakeInAgain } from './TakeInAgain';
import { DensitiesForm, PlantForm, usePlants } from './PlantForm';
import { WashabilityForm } from './WashabilityForm';
import { askGrid } from './ranges';
import { openSheet, setLook } from './tableLook';
import { READY_MARK, readyFix, type ReadyFix, readyHeadline } from './scheduleReady';
import { revisionsOf } from './objectsOnce';

/**
 * A table's set-up parts, shown in the sheets docked beside the table (decision 0121, decision 7; before it, the Build
 * tab of decision 0117): its inputs, its steps, its checks and whether a schedule can map it, each with its + buttons.
 * Nothing has to come first, and an empty part says what its + buttons do. Every change is a command, the table's next
 * revision, one undo.
 */

/** The table's inputs and steps, and its model, read again whenever the project changes. */
export function useBuild(table: string) {
  const { summary } = useWorkspace();
  const changed = revisionsOf(summary?.objects);
  const [build, setBuild] = useState<Build | null>(null);
  const [model, setModel] = useState<TableModelView | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void Promise.all([tableBuildView(table), tableModel(table)])
      .then(([b, m]) => live && (setBuild(b), setModel(m), setError(null)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [table, changed]);
  return { build, model, error, changed };
}

/**
 * A part: its title, what it is, its + buttons, and what's in it, or what to do where it's empty. Bare, it is a sheet's
 * whole body, the sheet's own title and line said above it, so only its buttons and what's in it show.
 */
function Part({ title, line, add, empty, children, slot, bare = false }: { title: string; line: string; add: ReactNode; empty: string | null; children: ReactNode; slot: string; bare?: boolean }) {
  return (
    <section className={cn('min-h-0', bare ? 'flex flex-1 flex-col gap-2' : 'rounded border border-border bg-card')} data-slot={slot}>
      {bare ? (
        add && <div className="flex flex-wrap items-center gap-1">{add}</div>
      ) : (
        <div className="flex flex-wrap items-center gap-2 border-b border-border px-3 py-1.5">
          <span className="text-sm font-semibold">{title}</span>
          <span className="text-muted-foreground">{line}</span>
          <span className="ml-auto flex flex-wrap items-center gap-1">{add}</span>
        </div>
      )}
      <div className={cn(bare ? 'min-h-0 flex-1 overflow-auto' : 'px-3 py-2')}>{empty ? <div className="text-muted-foreground" data-slot={`${slot}-empty`}>{empty}</div> : children}</div>
    </section>
  );
}

/** The bench's file for + From a CSV in place of the file dialog, which it can't drive (`--csv-mapping`). */
export const benchCsv: { next: string | null } = { next: null };

/**
 * Inputs (decision 6): a row each with its rows; Refresh and Remove; + From solids, + From a CSV, + By hand. Under each,
 * how it fills the table's levels (decision 0118): by name, or a column picked where the names differ.
 */
export function Inputs({ table, build, model, onSaid, bare, opening = null }: { table: { id: string; name: string }; build: Build; model: TableModelView; onSaid: (s: Said | null) => void; bare?: boolean; opening?: 'solids' | 'hand' | null }) {
  const { runRecord } = useWorkspace();
  const [form, setForm] = useState<'solids' | 'hand' | 'again' | null>(opening);
  // The mapping step (decision 0124): a file about to be added, or an input's kept mapping opened again.
  const [mapping, setMapping] = useState<{ path: string; file: string } | { at: number; file: string } | null>(null);
  const fileOf = (path: string) => path.split(/[\\/]/).pop() ?? path;
  const said = (reply: { error?: string; record?: { messages: string[] } }, fallback: string) => onSaid(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') || fallback));
  const csv = async () => {
    const path = benchCsv.next ?? (await openFile({ multiple: false, filters: [{ name: 'Table', extensions: ['csv'] }] }));
    if (typeof path !== 'string') return;
    setMapping({ path, file: fileOf(path) });
  };
  const refresh = async (at: number, how: string) => {
    if (how === 'solids') return setForm('again');
    said(await runRecord('table.refresh_input', { table: table.id, at }), 'read again');
  };
  const remove = async (at: number) => said(await runRecord('table.remove_input', { table: table.id, at }), 'taken off');
  const pick = async (at: number, level: string, column: string) => said(await runRecord('table.input_levels', { table: table.id, at, levels: { [level]: column } }), `${level} ← ${column}`);
  const pickable = model.fields.map((f) => f.name).filter((n) => n !== 'input');
  const hasSolids = build.inputs.some((i) => i.kind === 'solids');
  // An input's right-click (decision 0121, decision 8): read it again or take in again, or take it off.
  const inputMenu = (target: HTMLElement): Menu | null => {
    const at = Number(target.closest('li[data-at]')?.getAttribute('data-at') ?? NaN);
    const input = build.inputs[at];
    if (!input) return null;
    return {
      kind: 'input',
      title: `${input.kind}${input.label !== input.kind ? `: ${input.label}` : ''} · ${input.rows.toLocaleString('en-AU')} rows`,
      lines: [
        { label: input.refresh === 'solids' ? 'Take in again…' : 'Read it again', act: () => input.refresh && void refresh(at, input.refresh), off: !input.refresh && 'Rows typed in are read once', tip: input.refresh === 'solids' ? 'What changed on the design, ticked to take in' : 'The file read again' },
        ...(input.kind === 'a CSV' || input.mappable
          ? [{ label: 'Its mapping…', act: () => setMapping({ at, file: input.label }), off: !input.mappable && 'Given as text, not a file: add it again to map it', tip: 'Which column fills each level, each field and its rule, the row’s name: changed, and the file read again' } as MenuLine]
          : []),
        'line',
        { label: 'Take it off, and its rows', act: () => void remove(at) },
      ],
    };
  };
  return (
    <>
    {mapping && <CsvMappingDialog table={table} source={mapping} onClose={(s) => (setMapping(null), s && onSaid(s))} />}
    <Part
      title="Inputs"
      line="Where its rows come from. Each is read when it's added, and again only on Refresh."
      slot="build-inputs"
      bare={bare}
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
      <RightClickMenu menuFor={inputMenu}>
      <ol className="space-y-0.5">
        {build.inputs.map((input, at) => (
          <li key={`${input.label}:${at}`} className="flex flex-wrap items-center gap-2 border-t border-border py-1 first:border-t-0" data-slot="build-input" data-at={at} data-kind={input.kind} data-label={input.label} data-rows={input.rows}>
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
      </RightClickMenu>
    </Part>
    </>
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
export function Steps({ table, build, model, onSaid, onSettings }: { table: { id: string; name: string }; build: Build; model: TableModelView; onSaid: (s: Said | null) => void; onSettings: () => void }) {
  const { summary, runRecord } = useWorkspace();
  const [form, setForm] = useState<'interrogate' | 'reserves' | 'washability' | 'plant' | 'rows' | 'script' | 'formula' | null>(null);
  const plants = usePlants(table.id);
  // The plant whose densities are being changed, by its dataflow.
  const [densities, setDensities] = useState<string | null>(null);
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
  const plantOf = (step: RunStep) => (step.kind === 'rows' ? plants.find((p) => p.dataflow === step.dataflow) : undefined);
  // A step's right-click (decision 0121, decision 8): open it, move it, take it out.
  const stepMenu = (target: HTMLElement): Menu | null => {
    const at = Number(target.closest('li[data-at]')?.getAttribute('data-at') ?? NaN);
    const s = build.steps[at];
    if (!s) return null;
    const opens: MenuLine[] =
      s.step.kind === 'reserves'
        ? [
            { label: 'A step at a time', act: () => setTableView('recipe', table.id), tip: 'Follow a block through its steps in place of the table' },
            { label: 'Settings…', act: onSettings, tip: 'Its add-ons, settings tables in order and where each field comes from' },
            'line',
          ]
        : s.step.kind === 'script'
          ? [{ label: 'Open its script', act: () => openItem('dataflows', (s.step as { script: string }).script) }, 'line']
          : s.step.kind === 'rows'
            ? [
                ...(plantOf(s.step)
                  ? [
                      { label: 'What it makes', act: () => openSheet(table.id, 'plant', { focus: plantOf(s.step)?.dataflow }), tip: 'Its yield and ash at each density, beside a perfect cut' },
                      { label: 'Densities…', act: () => setDensities(plantOf(s.step)?.dataflow ?? null), tip: 'Put a density on or take one off' },
                    ]
                  : []),
                { label: 'Open its dataflow', act: () => showParam((s.step as { dataflow: string }).dataflow, table.id) },
                'line',
              ]
            : [];
    return {
      kind: 'step',
      title: `${at + 1}. ${s.kind}`,
      lines: [
        ...opens,
        { label: 'Move up', act: () => void move(at, at - 1), off: at === 0 && 'The first step' },
        { label: 'Move down', act: () => void move(at, at + 1), off: at === build.steps.length - 1 && 'The last step' },
        'line',
        { label: 'Take it out', act: () => void remove(at), tip: 'What it wrote stays until Run' },
      ],
    };
  };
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
          {button('washability', 'Washability', hasReserves ? "Each record's density fractions from the seam model's yield and ash grids" : 'It needs a reserves dataflow, whose rows it works on', !hasReserves)}
          {button('plant', 'Plant', model.fraction_sets.length ? 'The yield and ash a real plant makes of each record, at each density it can run' : 'It needs washability, which its yields are worked out from', !model.fraction_sets.length)}
          {button('rows', 'Row dataflow', 'A dataflow on its rows after the reserves dataflow', !hasReserves)}
          {button('script', 'Script', "A table script putting its columns on the table's rows")}
          {button('formula', 'Formula', 'A calculated field, worked out from each row whenever it is shown')}
        </>
      }
    >
      {form === 'interrogate' && <PickOne label="Seam model" none="No seam model yet: build one on Design (Geology)" choices={models} onPick={(id) => void add({ kind: 'interrogate', model: id })} slot="build-interrogate-form" />}
      {form === 'reserves' && <ReservesForm flows={flows} models={models} onAdd={(dataflow, model) => void add({ kind: 'reserves', dataflow, ...(model ? { model } : {}) })} />}
      {form === 'washability' && <WashabilityForm table={table} steps={build.steps.map((s) => s.step)} onDone={(s) => (onSaid(s), s.tone === 'ok' && setForm(null))} />}
      {form === 'plant' && <PlantForm table={table} model={model} onDone={(s) => (onSaid(s), s.tone === 'ok' && setForm(null))} />}
      {form === 'rows' && <PickOne label="Row dataflow" none="No dataflow in the project yet" choices={flows} onPick={(id) => void add({ kind: 'rows', dataflow: id })} slot="build-rows-form" />}
      {form === 'script' && <PickOne label="Script" none="No script yet: + New script on the Library page" choices={scripts} onPick={(id) => void add({ kind: 'script', script: id })} slot="build-script-form" />}
      {form === 'formula' && <CalculatedEditor table={table.id} numbers={numbers} editing={null} picked={null} onClose={() => setForm(null)} />}
      <RightClickMenu menuFor={stepMenu}>
      <ol className="space-y-0.5">
        {build.steps.map((s, at) => (
          <li key={`${s.kind}:${at}`} className="flex flex-wrap items-center gap-2 border-t border-border py-1 first:border-t-0" data-slot="build-step" data-at={at} data-kind={s.step.kind}>
            <span className="w-5 text-right tabular-nums text-muted-foreground">{at + 1}</span>
            <span className={cn('font-semibold', plantOf(s.step) ? 'w-24' : 'w-40')}>{plantOf(s.step) ? 'a plant' : s.kind}</span>
            <span className="min-w-0 flex-1 truncate text-muted-foreground" title={s.detail}>
              {plantOf(s.step)?.name ?? s.detail}
            </span>
            {s.step.kind === 'reserves' && (
              <>
                <PanelButton row onClick={() => setTableView('recipe', table.id)} title="Follow a block through its steps in place of the table: what each read and did" data-slot="build-step-open">
                  A step at a time
                </PanelButton>
                <PanelButton row onClick={onSettings} title="Its add-ons, settings tables in order and where each field comes from" data-slot="build-step-settings">
                  Settings…
                </PanelButton>
              </>
            )}
            {plantOf(s.step) && (
              <>
                <PanelButton row onClick={() => openSheet(table.id, 'plant', { focus: plantOf(s.step)?.dataflow })} title="Its yield and ash at each density, beside a perfect cut of the same coal" data-slot="build-plant-makes">
                  What it makes
                </PanelButton>
                {plantOf(s.step)?.numbers && (
                  <PanelButton
                    row
                    onClick={() => {
                      showParam(plantOf(s.step)?.numbers ?? '', table.id);
                      openSheet(table.id, 'parameters');
                    }}
                    title="Where it cuts, how sharply, its fines, stone and moistures: every number its formula reads"
                    data-slot="build-plant-numbers"
                  >
                    Plant numbers
                  </PanelButton>
                )}
                <PanelButton row onClick={() => setDensities((d) => (d ? null : (plantOf(s.step)?.dataflow ?? null)))} title="Put a density on or take one off" data-slot="build-plant-densities">
                  Densities…
                </PanelButton>
              </>
            )}
            {s.step.kind === 'rows' && !plantOf(s.step) && (
              <PanelButton row onClick={() => showParam((s.step as { dataflow: string }).dataflow, table.id)} title="Its fields and formulas, to read and change" data-slot="build-step-open">
                Open
              </PanelButton>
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
            {densities !== null && plantOf(s.step)?.dataflow === densities && (
              <DensitiesForm
                table={table.id}
                plant={plantOf(s.step) as PlantOn}
                onClose={() => setDensities(null)}
                onDone={(told) => {
                  onSaid(told);
                  if (told.tone === 'ok') setDensities(null);
                }}
              />
            )}
          </li>
        ))}
      </ol>
      </RightClickMenu>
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
 * shown, so a Run updates them. + Check opens the short form; a failed check's rows open under the list, with Select
 * its solids.
 */
export function Checks({ table, onSaid, bare }: { table: { id: string; name: string }; onSaid: (s: Said | null) => void; bare?: boolean }) {
  const { runRecord, setSelection } = useWorkspace();
  const { checks, error } = useTableChecks(table.id);
  const lists = useTableAnalyse(table.id);
  const [form, setForm] = useState<{ editing: CheckResult | null } | null>(null);
  // The check whose rows are open under the list, by its id.
  const [opened, setOpened] = useState<string | null>(null);
  useEffect(() => {
    setForm(null);
    setOpened(null);
  }, [table.id]);
  const openedCheck = checks?.find((c) => c.check.id === opened) ?? null;
  const remove = async (r: CheckResult) => {
    const reply = await runRecord('table.remove_check', { table: table.id, check: r.check.id });
    onSaid(reply.error ? refused(reply.error) : ok(reply.record?.messages.join(' ') || 'taken off'));
  };
  const open = (r: CheckResult) => setOpened(opened === r.check.id ? null : r.check.id);
  const failing = (checks ?? []).filter((c) => c.outcome === 'fails').length;
  return (
    <Part
      title="Checks"
      line={checks && checks.length > 0 ? (failing > 0 ? `${failing} of ${checks.length} failing. A check never stops Run.` : 'Whether its numbers hold, worked out whenever shown.') : 'Whether its numbers hold, worked out whenever shown. None are needed.'}
      slot="build-checks"
      bare={bare}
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
      {openedCheck && lists && (
        <div className="flex max-h-[32rem] min-h-40 flex-col rounded border border-border" data-slot="check-rows-open">
          <CheckPane
            table={table}
            result={openedCheck}
            lists={lists}
            said={null}
            onSelect={(ids) => (setSelection(ids), onSaid(ok(`${ids.length} solid${ids.length === 1 ? '' : 's'} picked on Design`)))}
            onChange={() => setForm({ editing: openedCheck })}
          />
        </div>
      )}
    </Part>
  );
}

/**
 * Ready for a schedule (0117, workstream 5b): the five lines a schedule asks of a table, each a tick or an orange ! with
 * what's missing, and beside one not met the button that fixes it: Levels…, Fields… on the field it names, or the Grid on
 * the first node named twice. Worked out whenever shown; a failing check is said, never a reason it isn't ready.
 */
export function Ready({ table, fields, changed, bare }: { table: { id: string; name: string }; fields: number; changed: string; bare?: boolean }) {
  const [ready, setReady] = useState<ScheduleReady | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void tableScheduleReady(table.id)
      .then((r) => live && (setReady(r), setError(null)))
      .catch((e) => live && (setReady(null), setError(String(e))));
    return () => {
      live = false;
    };
  }, [table.id, changed]);
  // Each fix opens where it's made: the Levels or Fields sheet in this one's place, or the Grid on the node named twice.
  const fix = (f: ReadyFix) => {
    if (f.kind === 'levels') return openSheet(table.id, 'levels');
    if (f.kind === 'fields') return openSheet(table.id, 'fields', { focus: f.focus, needsOnly: f.needsOnly });
    askGrid({ table: table.id, when: f.when, then: 'open' });
    setLook(table.id, { show: 'grid' });
    setTableView('table', table.id);
  };
  const head = ready ? readyHeadline(ready) : null;
  return (
    <Part
      title="Ready for a schedule"
      line="The five lines a schedule asks of it, worked out whenever shown. A failing check is said, not counted."
      slot="build-ready"
      bare={bare}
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
    </Part>
  );
}

/** One of the five lines: its mark, its title, what it found, and the button that fixes it where it isn't met. */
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
