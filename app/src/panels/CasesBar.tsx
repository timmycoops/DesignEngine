import { Copy, Plus, Table2, Workflow } from 'lucide-react';
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react';
import { type CaseHeadline, caseHeadlines, type Dataflow, dataflowStarter, objectDetails, objectsAttributes, type ParameterTable, reservesRerunParams, tableSetupView } from '@/bridge';
import { CellInput, Check, Choice, FilterInput, MENU_SURFACE, ok, refused, type Said, SaidLine, Select } from '@/design-system/kit';
import { Button } from '@/design-system/ui/button';
import { cn } from 'cn';
import type { Attributes, When } from '../filters';
import { useWorkspace } from '@/workspace/context';
import { againstBase, blocksFitting, coalOf, EMPTY_ROW_DATAFLOW, freeName, HEADLINES, headlineWords, ownLayerName } from './newCase';

/**
 * The cases (Reserves case plan, decision 13, workstream 7; laid out by the Case tab layout plan, decisions 1 and 2):
 * every reserves table a case, a pill each on the header, Base marked, the open one lit, its four figures in its tip; the
 * open case's figures against Base at the header's right; and one + for the way in, New case, Copy case, Add a dataflow
 * and every case's figures, each a short form under the header, each what it makes its own undo. New case takes the
 * blocks on a layer that a filter keeps into the case (decision 0110), copied or moved onto a layer of its own, the only
 * solids it reads; interrogates their coal with the seam model; and runs a reserves dataflow over them (the starter made
 * from the seam model where the project has none); Copy case runs the case open again into a new table under a new name, its settings tables shared or copied;
 * Add a dataflow puts an empty row dataflow, or a copy of one, after the case's.
 */

type Form = 'new' | 'copy' | 'add' | 'every' | null;
type Reply = { record?: { outputs: { id: string; change: string }[] }; error?: string };

/** The cases' headline figures, read again whenever anything moves, and the form open under the header. */
export function useCases() {
  const { summary } = useWorkspace();
  const [heads, setHeads] = useState<CaseHeadline[]>([]);
  const [form, setForm] = useState<Form>(null);
  const [said, setSaid] = useState<Said | null>(null);
  const [busy, setBusy] = useState(false);
  const changed = (summary?.objects ?? []).map((o) => `${o.id}:${o.revision}`).join(',');
  useEffect(() => {
    let current = true;
    void caseHeadlines()
      .then((h) => current && setHeads(h))
      .catch(() => current && setHeads([]));
    return () => {
      current = false;
    };
  }, [changed]);
  const base = heads.find((h) => h.base) ?? null;
  // Each form's run, its own undos; what it said.
  const go = async (what: () => Promise<string>) => {
    setBusy(true);
    setSaid(null);
    try {
      setSaid(ok(await what()));
      setForm(null);
    } catch (e) {
      setSaid(refused(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusy(false);
    }
  };
  return { heads, base, form, setForm, said, busy, go };
}
export type Cases = ReturnType<typeof useCases>;

const made = (reply: Reply, kind: string) => {
  if (reply.error || !reply.record) throw new Error(reply.error ?? `no ${kind} made`);
  const id = reply.record.outputs.find((o) => o.change === 'created')?.id;
  if (!id) throw new Error(`no ${kind} made`);
  return id;
};

/** A run into a table already there (Run again, 0085): it revises the table, so it's judged by its refusal alone. */
const ranInto = (reply: Reply) => {
  if (reply.error || !reply.record) throw new Error(reply.error ?? 'the run made nothing');
};

/** A case's four figures, a line each, against Base: a pill's tip. */
function figuresTip(c: CaseHeadline | undefined, base: CaseHeadline | null): string {
  if (!c) return 'Not run as a reserves case yet';
  return HEADLINES.map((h) => {
    const change = againstBase(c[h.key], base?.[h.key] ?? null, c.base);
    return `${h.label}: ${headlineWords(c[h.key], h.dp)} ${h.unit}${change ? ` (${change})` : ''}`;
  }).join('\n');
}

/**
 * The cases as pills (decision 1), Base marked, the open one lit, a click opening one; then + (decision 2). `more` is the
 * open case's own tip: its blocks, seam model and steps.
 */
export function CasePills({ cases, tables, open, more, onOpen, pills = true }: { cases: Cases; tables: { id: string; name: string }[]; open: string | null; more: string; onOpen: (table: string) => void; pills?: boolean }) {
  const { heads, base, form, setForm, busy } = cases;
  const byId = new Map(heads.map((h) => [h.table, h]));
  // The reserves tables in the order they were made, with any table opened here that isn't one; none where a list has them.
  const shown = pills ? tables.filter((t) => byId.has(t.id) || t.id === open) : [];
  return (
    <span className="flex flex-wrap items-center gap-1" data-slot="case-pills">
      {shown.map((t) => {
        const c = byId.get(t.id);
        const lit = t.id === open;
        const tip = `${t.name}${c?.base ? ' (Base)' : base ? `, against ${base.name}` : ''}\n${figuresTip(c, base)}${lit && more ? `\n${more}` : ''}`;
        return (
          <button
            key={t.id}
            type="button"
            className={cn('h-6 rounded border px-2 whitespace-nowrap hover:bg-accent', lit ? 'border-primary bg-selection font-semibold text-primary' : 'border-border')}
            onClick={() => onOpen(t.id)}
            title={tip}
            data-slot="case-headline"
            data-case={t.name}
            data-table={t.id}
            data-base={c?.base ? 'yes' : 'no'}
            {...Object.fromEntries(HEADLINES.map((h) => [`data-${h.key}`, c?.[h.key] ?? '']))}
          >
            {t.name}
            {c?.base && <span className="ml-1 text-[10px] font-normal text-muted-foreground uppercase">Base</span>}
          </button>
        );
      })}
      <MoreMenu form={form} busy={busy} open={open} onPick={(f) => setForm(form === f ? null : f)} />
    </span>
  );
}

/** + on the header: New case, Copy case, Add a dataflow, Every case's figures (decision 2). */
function MoreMenu({ form, busy, open, onPick }: { form: Form; busy: boolean; open: string | null; onPick: (f: Exclude<Form, null>) => void }) {
  const [shown, setShown] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!shown) return;
    const away = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setShown(false);
    document.addEventListener('mousedown', away);
    return () => document.removeEventListener('mousedown', away);
  }, [shown]);
  const item = (f: Exclude<Form, null>, slot: string, icon: ReactNode, words: string, needsOpen: boolean) => (
    <button
      type="button"
      className={cn('flex w-full items-center gap-1.5 rounded px-2 py-1 text-left hover:bg-accent disabled:opacity-50', form === f && 'bg-selection')}
      disabled={busy || (needsOpen && !open)}
      onClick={() => (onPick(f), setShown(false))}
      data-slot={slot}
    >
      {icon} {words}
    </button>
  );
  return (
    <span className="relative" ref={box} onKeyDown={(e) => e.key === 'Escape' && shown && (e.stopPropagation(), setShown(false))}>
      <Button size="sm" variant="outline" className="h-6 w-6 p-0" onClick={() => setShown((s) => !s)} title="New case, Copy case, Add a dataflow, every case's figures" aria-label="New case, Copy case, Add a dataflow" data-slot="case-more">
        <Plus className="size-3.5" />
      </Button>
      {shown && (
        <div className={cn(MENU_SURFACE, 'absolute top-7 left-0 z-30 w-52')} data-slot="case-more-menu">
          {item('new', 'case-new', <Plus className="size-3" />, 'New case', false)}
          {item('copy', 'case-copy', <Copy className="size-3" />, 'Copy case', true)}
          {item('add', 'case-add-dataflow', <Workflow className="size-3" />, 'Add a dataflow', true)}
          {item('every', 'case-every', <Table2 className="size-3" />, "Every case's figures", false)}
        </div>
      )}
    </span>
  );
}

/** The open case's four figures against Base, at the header's right (decision 1). */
export function CaseFigures({ cases, open }: { cases: Cases; open: string | null }) {
  const c = cases.heads.find((h) => h.table === open);
  if (!c) return null;
  const base = cases.base;
  return (
    <span className="flex flex-wrap items-baseline gap-x-3 tabular-nums" data-slot="case-figures" title={c.base ? `${c.name} is Base: the others are set against it` : `Against ${base?.name ?? 'Base'}`}>
      {HEADLINES.map((h) => {
        const change = againstBase(c[h.key], base?.[h.key] ?? null, c.base);
        return (
          <span key={h.key} className="whitespace-nowrap" data-field={h.key} data-value={c[h.key] ?? ''}>
            <span className="text-muted-foreground">{h.label} </span>
            {headlineWords(c[h.key], h.dp)} <span className="text-muted-foreground">{h.unit}</span>
            {change && <span className={cn('ml-1 text-[11px]', change.startsWith('−') ? 'text-destructive' : change.startsWith('+') ? 'text-ok' : 'text-muted-foreground')}>{change}</span>}
          </span>
        );
      })}
    </span>
  );
}

/** Under the header: what a form said, the form + opened, or every case's figures. */
export function CaseForms({ cases, open, onOpen, onOpenDataflow }: { cases: Cases; open: string | null; onOpen: (table: string) => void; onOpenDataflow: (dataflow: string) => void }) {
  const { summary, runRecord, openTool } = useWorkspace();
  const { heads, base, form, said, busy, go } = cases;
  const names = (summary?.objects ?? []).map((o) => o.name);
  if (!form && !said) return null;
  return (
    <div className="shrink-0 border-b border-border px-2 py-1.5" data-slot="cases">
      <SaidLine said={said} oneLine slot="cases-said" />
      {form === 'every' && heads.length > 0 && (
        <table className="border-collapse tabular-nums" data-slot="cases-table">
          <thead>
            <tr className="text-muted-foreground">
              <th className="pr-3 text-left font-normal">Case, against {base?.name ?? 'Base'}</th>
              {HEADLINES.map((h) => (
                <th key={h.key} className="px-2 text-right font-normal">
                  {h.label} ({h.unit})
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {heads.map((c) => (
              <tr key={c.table} className={cn(c.table === open && 'bg-selection')}>
                <td className="pr-3">
                  <button type="button" className={cn('hover:underline', c.table === open && 'font-semibold text-primary')} onClick={() => onOpen(c.table)} title={`Open ${c.name}`}>
                    {c.name}
                    {c.base && <span className="ml-1 text-[10px] text-muted-foreground uppercase">Base</span>}
                  </button>
                </td>
                {HEADLINES.map((h) => {
                  const change = againstBase(c[h.key], base?.[h.key] ?? null, c.base);
                  return (
                    <td key={h.key} className="px-2 text-right whitespace-nowrap">
                      {headlineWords(c[h.key], h.dp)}
                      {change && <span className={cn('ml-1 text-[11px]', change.startsWith('−') ? 'text-destructive' : change.startsWith('+') ? 'text-ok' : 'text-muted-foreground')}>{change}</span>}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {form === 'new' && <NewCase busy={busy} names={names} onMake={(run) => void go(() => run(made))} onOpen={onOpen} />}
      {form === 'copy' && (
        <CopyCase
          busy={busy}
          from={heads.find((h) => h.table === open) ?? null}
          names={names}
          onMake={(name, copyTables) =>
            void go(async () => {
              if (!open) throw new Error('Open a case to copy first');
              const setup = await tableSetupView(open);
              let tables = setup.setup.tables;
              if (copyTables) {
                tables = [];
                for (const t of setup.tables) {
                  const d = await objectDetails(t.id);
                  if (d.measures.kind !== 'parameter_table') throw new Error(`${t.name} isn't a parameter table`);
                  tables.push(made(await runRecord('parameters.save', { name: freeName(`${t.name} (${name})`, names), content: d.measures.parameters as ParameterTable }), 'table'));
                }
              }
              const ownLayer = (summary?.layers ?? []).find((l) => l.id === setup.setup.own_layer);
              if (ownLayer) {
                // A case with its own solids (decision 0110): the copy takes its own copy of them, so editing one case's
                // solids never moves the other; the copies share their meshes, so they cost nothing until they change.
                const s = setup.setup;
                const taken = await runRecord('table.take_in', { name, layers: [ownLayer.name], how: 'copy', dataflow: s.dataflow, ...(s.model ? { model: s.model } : { stack: s.stack ?? [] }), layer: 'reserves' });
                if (taken.error || !taken.record) throw new Error(taken.error ?? 'nothing taken in');
                const createdIds = taken.record.outputs.filter((o) => o.change === 'created').map((o) => o.id);
                const id = createdIds[createdIds.length - 1];
                if (!id) throw new Error('no table made');
                const now = await tableSetupView(id);
                const kept = { add_ons: s.add_ons, tables: tables ?? s.tables, parameters: s.parameters, sources: s.sources, row_dataflows: s.row_dataflows };
                const saved = await runRecord('table.setup', { table: id, setup: { ...now.setup, ...Object.fromEntries(Object.entries(kept).filter(([, v]) => v !== undefined)) } });
                if (saved.error) throw new Error(saved.error);
                ranInto(await runRecord('reserves.run', await reservesRerunParams(id, [])));
                onOpen(id);
                return `${name} made from ${setup.table.name}, its solids copied onto ${ownLayerName(name)}${copyTables ? ', its settings tables copied' : ', sharing its settings tables'}.`;
              }
              const p = await reservesRerunParams(open, []);
              const id = made(await runRecord('reserves.run', { ...p, table: null, previous: null, only: [], name, ...(tables ? { tables } : {}) }), 'table');
              // Its dataflows after the reserves one, as the case copied has them, out of date until run.
              if ((setup.setup.row_dataflows ?? []).length > 0) {
                const now = await tableSetupView(id);
                const reply = await runRecord('table.setup', { table: id, setup: { ...now.setup, row_dataflows: setup.setup.row_dataflows } });
                if (reply.error) throw new Error(reply.error);
              }
              onOpen(id);
              return `${name} made from ${setup.table.name}${copyTables ? ', its settings tables copied' : ', sharing its settings tables'}.`;
            })
          }
        />
      )}
      {form === 'add' && (
        <AddDataflow
          busy={busy}
          names={names}
          onMake={(name, from, range) =>
            void go(async () => {
              let content: object = EMPTY_ROW_DATAFLOW;
              if (from) {
                const d = await objectDetails(from);
                if (d.measures.kind !== 'dataflow') throw new Error('that is not a dataflow');
                content = d.measures.dataflow as Dataflow;
              }
              if (!open) throw new Error('Open a case to add a dataflow to first');
              const id = made(await runRecord('dataflow.save', { name, content }), 'dataflow');
              const now = await tableSetupView(open);
              const reply = await runRecord('table.setup', { table: open, setup: { ...now.setup, row_dataflows: [...(now.setup.row_dataflows ?? []), { dataflow: id, ...(Object.keys(range).length ? { range } : {}) }] } });
              if (reply.error) throw new Error(reply.error);
              onOpenDataflow(id);
              if (!from) openTool('params', `show:${id}`);
              return from ? `${name} added after the case's dataflows, out of date until it runs.` : `${name} added with one step to write over: its fields and steps are in the Parameters tab.`;
            })
          }
        />
      )}
    </div>
  );
}

type Made = (reply: { record?: { outputs: { id: string; change: string }[] }; error?: string }, kind: string) => string;

/** New case: a name, the blocks (a layer and a filter) taken in by copy or move, the seam model and the reserves dataflow, or the starter. */
function NewCase({ busy, names, onMake, onOpen }: { busy: boolean; names: string[]; onMake: (run: (made: Made) => Promise<string>) => void; onOpen: (table: string) => void }) {
  const { summary, runRecord } = useWorkspace();
  const objects = summary?.objects ?? [];
  const layerNames = (summary?.layers ?? []).map((l) => l.name);
  const layers = (summary?.layers ?? []).filter((l) => objects.some((o) => o.layer === l.id && o.kind === 'solid'));
  const models = objects.filter((o) => o.kind === 'seam_model');
  const [flows, setFlows] = useState<{ id: string; name: string }[]>([]);
  useEffect(() => {
    let current = true;
    const all = objects.filter((o) => o.kind === 'dataflow');
    void Promise.all(all.map((o) => objectDetails(o.id).then((d) => (d.measures.kind === 'dataflow' && !d.measures.dataflow.rows ? { id: o.id, name: o.name } : null)))).then(
      (got) => current && setFlows(got.filter((x): x is { id: string; name: string } => !!x)),
    );
    return () => {
      current = false;
    };
  }, [objects.length]);
  // A name no object has, nor a case's own layer already (decision 0110).
  const [name, setName] = useState(() => freeName('Reserves New case', [...names, ...layerNames.filter((l) => l.endsWith(' solids')).map((l) => l.slice(0, -' solids'.length))]));
  const [layer, setLayer] = useState(layers[layers.length - 1]?.id ?? '');
  const [when, setWhen] = useState<When>({});
  const [how, setHow] = useState<'copy' | 'move'>('copy');
  const [interrogate, setInterrogate] = useState(true);
  const [model, setModel] = useState(models[0]?.id ?? '');
  const [flow, setFlow] = useState('');
  const solids = useMemo(() => objects.filter((o) => o.kind === 'solid' && o.layer === layer), [objects, layer]);
  const [attributes, setAttributes] = useState<Attributes[]>([]);
  useEffect(() => {
    let current = true;
    void objectsAttributes(solids.map((s) => s.id)).then((a) => current && setAttributes(a as Attributes[]));
    return () => {
      current = false;
    };
  }, [solids.map((s) => s.id).join(',')]);
  const picked = blocksFitting(solids, attributes, layer, when);
  const starter = flow === '' || flows.length === 0;
  const own = ownLayerName(name);
  const layerTaken = layerNames.includes(own);
  const fromLayer = layers.find((l) => l.id === layer)?.name ?? 'their layer';
  const make = () =>
    onMake(async () => {
      if (picked.length === 0) throw new Error('No blocks on that layer fit the filter');
      if (!model) throw new Error('Pick the seam model the blocks were cut from');
      if (layerTaken) throw new Error(`The layer ${own} is taken: give the case another name`);
      let dataflow = flow;
      if (starter) dataflow = (await dataflowStarter(model, freeName('Reserves', names))).dataflow;
      // Taken in (decision 0110): copied or moved onto the case's own layer, the only solids it reads from now on.
      const taken = await runRecord('table.take_in', { name, solids: picked, how, dataflow, model, layer: 'reserves' });
      if (taken.error || !taken.record) throw new Error(taken.error ?? 'nothing taken in');
      const createdIds = taken.record.outputs.filter((o) => o.change === 'created').map((o) => o.id);
      const id = createdIds[createdIds.length - 1];
      if (!id) throw new Error('no table made');
      // Its coal interrogated with the seam model, the first time solids come into a case: the copies, or the blocks moved.
      const byId = new Map(solids.map((s, i) => [s.id, attributes[i] ?? {}]));
      const ownIds = how === 'copy' ? createdIds.slice(0, -1) : picked;
      const coal = coalOf(ownIds, picked.map((p) => byId.get(p) ?? {}));
      if (interrogate && coal.length > 0) {
        const reply = await runRecord('solid.interrogate', { solids: coal, model });
        if (reply.error) throw new Error(`taken in, but Interrogate refused: ${reply.error}`);
      }
      ranInto(await runRecord('reserves.run', await reservesRerunParams(id, [])));
      onOpen(id);
      const interrogated = interrogate && coal.length > 0 ? `, ${coal.length} coal blocks interrogated` : '';
      return `${name} made on ${picked.length} blocks, ${how === 'copy' ? 'copied' : 'moved'} onto ${own}${interrogated}${starter ? ', with the starter dataflow and its settings table' : ''}.`;
    });
  return (
    <div className="mt-1.5 flex flex-wrap items-center gap-2 rounded border border-border p-1.5" data-slot="new-case-form">
      <CellInput className="w-48 border-input" value={name} label="The new case's name" onChange={setName} />
      <span className="text-muted-foreground">takes in</span>
      <Select className="h-6 w-40" aria-label="The layer of blocks it runs on" value={layer} onChange={(e) => setLayer(e.target.value)}>
        {layers.map((l) => (
          <option key={l.id} value={l.id}>
            {l.name}
          </option>
        ))}
      </Select>
      <FilterInput className="w-48" rows={attributes} value={when} onChange={setWhen} label="Which blocks: a filter, none for all" />
      <span className="text-muted-foreground" data-slot="new-case-blocks">
        {picked.length} blocks
      </span>
      <span data-slot="new-case-how" title={`Onto ${own}, the only solids the case reads: cutting the design again doesn't change it. A copy leaves the design as it was; a move takes the blocks off ${fromLayer}`}>
        <Choice value={how} options={['copy', 'move'] as const} labels={{ copy: 'Copy in', move: 'Move in' }} onChange={setHow} label="Copy the blocks onto the case's own layer, or move them there" />
      </span>
      <Select className="h-6 w-36" aria-label="The seam model" value={model} onChange={(e) => setModel(e.target.value)}>
        {models.map((m) => (
          <option key={m.id} value={m.id}>
            {m.name}
          </option>
        ))}
      </Select>
      <label className="flex items-center gap-1" title="Each coal block's seam grids averaged over it and written onto it, matched by its seam name (Interrogate)">
        <Check checked={interrogate} onChange={(v) => setInterrogate(v)} label="Interrogate the coal with the seam model" />
        Interrogate
      </label>
      <Select className="h-6 w-44" aria-label="The reserves dataflow it runs" value={flow} onChange={(e) => setFlow(e.target.value)}>
        <option value="">The starter, made from the seam model</option>
        {flows.map((f) => (
          <option key={f.id} value={f.id}>
            {f.name}
          </option>
        ))}
      </Select>
      <Button size="sm" className="h-6 px-2" disabled={busy || picked.length === 0 || !name.trim() || layerTaken} onClick={make} data-slot="new-case-make" title={layerTaken ? `The layer ${own} is taken: give the case another name` : undefined}>
        {busy ? 'Making…' : 'Make the case'}
      </Button>
    </div>
  );
}

/** Copy case: a name, and whether its settings tables are copied (else shared). */
function CopyCase({ busy, from, names, onMake }: { busy: boolean; from: CaseHeadline | null; names: string[]; onMake: (name: string, copyTables: boolean) => void }) {
  const [name, setName] = useState(() => freeName(`${from?.name ?? 'Reserves'} copy`, names));
  const [copyTables, setCopyTables] = useState(false);
  return (
    <div className="mt-1.5 flex flex-wrap items-center gap-2 rounded border border-border p-1.5" data-slot="copy-case-form">
      <span className="text-muted-foreground">{from?.name ?? 'The case'} as</span>
      <CellInput className="w-48 border-input" value={name} label="The copy's name" onChange={setName} />
      <label className="flex items-center gap-1">
        <Check checked={copyTables} onChange={(v) => setCopyTables(v)} label="Copy its settings tables" />
        Copy its settings tables (else the copy shares them)
      </label>
      <Button size="sm" className="h-6 px-2" disabled={busy || !name.trim() || !from} onClick={() => onMake(name.trim(), copyTables)} data-slot="copy-case-make">
        {busy ? 'Copying…' : 'Copy the case'}
      </Button>
    </div>
  );
}

/** Add a dataflow: a name, empty or a copy of a row dataflow, and the rows it runs on. */
function AddDataflow({ busy, names, onMake }: { busy: boolean; names: string[]; onMake: (name: string, from: string | null, range: When) => void }) {
  const { summary } = useWorkspace();
  const objects = summary?.objects ?? [];
  const [rowFlows, setRowFlows] = useState<{ id: string; name: string }[]>([]);
  useEffect(() => {
    let current = true;
    const all = objects.filter((o) => o.kind === 'dataflow');
    void Promise.all(all.map((o) => objectDetails(o.id).then((d) => (d.measures.kind === 'dataflow' && d.measures.dataflow.rows ? { id: o.id, name: o.name } : null)))).then(
      (got) => current && setRowFlows(got.filter((x): x is { id: string; name: string } => !!x)),
    );
    return () => {
      current = false;
    };
  }, [objects.length]);
  const [name, setName] = useState(() => freeName('Haulage', names));
  const [from, setFrom] = useState('');
  const [range, setRange] = useState<When>({});
  return (
    <div className="mt-1.5 flex flex-wrap items-center gap-2 rounded border border-border p-1.5" data-slot="add-dataflow-form">
      <CellInput className="w-40 border-input" value={name} label="The dataflow's name" onChange={setName} />
      <Select className="h-6 w-48" aria-label="Start it from" value={from} onChange={(e) => setFrom(e.target.value)}>
        <option value="">A first step to write over</option>
        {rowFlows.map((f) => (
          <option key={f.id} value={f.id}>
            A copy of {f.name}
          </option>
        ))}
      </Select>
      <span className="text-muted-foreground">on</span>
      <FilterInput className="w-44" rows={[]} value={range} onChange={setRange} label="The rows it runs on: a filter, none for every row" />
      <Button size="sm" className="h-6 px-2" disabled={busy || !name.trim()} onClick={() => onMake(freeName(name.trim(), names), from || null, range)} data-slot="add-dataflow-make">
        {busy ? 'Adding…' : 'Add after the case’s dataflows'}
      </Button>
    </div>
  );
}
