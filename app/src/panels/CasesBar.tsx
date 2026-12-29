import { Plus, Table2, Workflow } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { type CaseHeadline, caseHeadlines, type Dataflow, objectDetails, tableSetupView } from '@/bridge';
import { CellInput, FilterInput, MENU_SURFACE, ok, refused, type Said, SaidLine, Select } from '@/design-system/kit';
import { Button } from '@/design-system/ui/button';
import { cn } from 'cn';
import type { When } from '../filters';
import { useWorkspace } from '@/workspace/context';
import { againstBase, EMPTY_ROW_DATAFLOW, freeName, HEADLINES, headlineWords } from './newCase';
import { revisionsOf } from './objectsOnce';

/**
 * The cases (Reserves case plan, decision 13, workstream 7; laid out by the Case tab layout plan, decisions 1 and 2):
 * every reserves table a case, a pill each on the header, Base marked, the open one lit, its four figures in its tip; the
 * open case's figures against Base at the header's right; and one + for Add a dataflow and every case's figures, each a
 * short form under the header, each what it makes its own undo. A new table is + New table, made a reserves table by
 * Use a template… (0117); Copy table is on the table's bar (0112).
 * Add a dataflow puts an empty row dataflow, or a copy of one, after the case's.
 */

type Form = 'add' | 'every' | null;
type Reply = { record?: { outputs: { id: string; change: string }[] }; error?: string };

/** The cases' headline figures, read again whenever anything moves, and the form open under the header. */
export function useCases() {
  const { summary } = useWorkspace();
  const [heads, setHeads] = useState<CaseHeadline[]>([]);
  const [form, setForm] = useState<Form>(null);
  const [said, setSaid] = useState<Said | null>(null);
  const [busy, setBusy] = useState(false);
  const changed = revisionsOf(summary?.objects);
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

/** + on the header: New table, Add a dataflow, Every table's figures (decision 2; Copy table is on the table's bar, 0112). */
function MoreMenu({ form, busy, open, onPick }: { form: Form; busy: boolean; open: string | null; onPick: (f: Exclude<Form, null>) => void }) {
  const [shown, setShown] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!shown) return;
    // On the menu's own page, so it closes in the popped-out Tables window too (0109).
    const page = box.current?.ownerDocument ?? document;
    const away = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setShown(false);
    page.addEventListener('mousedown', away, true);
    return () => page.removeEventListener('mousedown', away, true);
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
      <Button size="sm" variant="outline" className="h-6 w-6 p-0" onClick={() => setShown((s) => !s)} title="Add a dataflow, every table's figures (a new table: + New table, in the list)" aria-label="Add a dataflow, every table's figures" data-slot="case-more">
        <Plus className="size-3.5" />
      </Button>
      {shown && (
        <div className={cn(MENU_SURFACE, 'absolute top-7 left-0 z-30 w-52')} data-slot="case-more-menu">
          {item('add', 'case-add-dataflow', <Workflow className="size-3" />, 'Add a dataflow', true)}
          {item('every', 'case-every', <Table2 className="size-3" />, "Every table's figures", false)}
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
              <th className="pr-3 text-left font-normal">Table, against {base?.name ?? 'Base'}</th>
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
              if (!open) throw new Error('Open a table to add a dataflow to first');
              const id = made(await runRecord('dataflow.save', { name, content }), 'dataflow');
              const now = await tableSetupView(open);
              const reply = await runRecord('table.setup', { table: open, setup: { ...now.setup, row_dataflows: [...(now.setup.row_dataflows ?? []), { dataflow: id, ...(Object.keys(range).length ? { range } : {}) }] } });
              if (reply.error) throw new Error(reply.error);
              onOpenDataflow(id);
              if (!from) openTool('params', `show:${id}`);
              return from ? `${name} added after the table's dataflows, out of date until it runs.` : `${name} added with one step to write over: its fields and steps are in the table's Parameters.`;
            })
          }
        />
      )}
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
