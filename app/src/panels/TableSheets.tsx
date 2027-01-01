import { Play, Plus, Workflow } from 'lucide-react';
import { type PointerEvent as ReactPointerEvent, type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { KitSheet, PanelButton, refused, type Said, SaidLine, Select, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { onItem, paramOf, showParam } from '@/workspace/tablesSide';
import { Reports, SavedViews } from './AnalyseView';
import { CaseSetup } from './CaseSetup';
import { FieldsDialog } from './FieldsDialog';
import { LevelsDialog } from './LevelsDialog';
import { Parameters, paramsAskOpen } from './ParametersPanel';
import { MeasuresSheet } from './MeasuresSheet';
import { ParameterNew } from './ParameterNew';
import { PlantSheet } from './PlantSheet';
import { SchemaSheet } from './SchemaSheet';
import { DataflowSteps } from './SheetLists';
import { RangesView } from './RangesView';
import { CompareTables, OwnObjects, useOwnObjects } from './TableItem';
import { closeSheet, lookOf, onLook, openSheet, type Sheet, SHEET_WIDTH, type SheetAsk, sheetAskOf, sheetWidth, setLook } from './tableLook';
import { Checks, Inputs, Ready, Steps, useBuild } from './TableSetup';

type Table = { id: string; name: string };

/**
 * The sheet docked on the right of a table (Table screen plan, decision 7): Levels, Fields, Parameters, Dataflow or
 * Inputs, Checks or Ready for a schedule, and Analyse's Saved views, Ranges, Measures, Report and Compare with… (decision 10), never
 * a dialog in front of the table. One at a time, the table still in
 * sight and still picked; its left edge dragged to widen it. Which one is open and how wide is kept with the project.
 */
export function TableSheets({ table, onRun, running, stale }: { table: Table; onRun: () => void; running: boolean; stale: boolean }) {
  const look = useSyncExternalStore(onLook, () => lookOf(table.id));
  const ask = useSyncExternalStore(onLook, () => sheetAskOf(table.id));
  const sheet = look.sheet;
  if (!sheet) return null;
  const width = look.width ?? SHEET_WIDTH[sheet];
  return (
    <aside className="relative flex min-h-0 max-w-[75%] shrink-0 flex-col border-l border-border bg-card" style={{ width }} data-slot="table-sheet" data-sheet={sheet} data-table={table.id}>
      <SheetEdge table={table.id} width={width} />
      <SheetBody key={`${sheet}:${ask.n}`} table={table} sheet={sheet} ask={ask} onRun={onRun} running={running} stale={stale} />
    </aside>
  );
}

/** The sheet's left edge: dragged, it widens or narrows the sheet; a double click puts the sheet's own width back. */
function SheetEdge({ table, width }: { table: string; width: number }) {
  const from = useRef<{ x: number; width: number } | null>(null);
  const down = (e: ReactPointerEvent<HTMLDivElement>) => {
    from.current = { x: e.clientX, width };
    e.currentTarget.setPointerCapture(e.pointerId);
  };
  const move = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (from.current) setLook(table, { width: sheetWidth(from.current.width + from.current.x - e.clientX) });
  };
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label="The sheet's width: drag to widen, double click for its own"
      title="Drag to widen; double click for its own width"
      className="absolute inset-y-0 -left-1 z-10 w-2 cursor-col-resize hover:bg-primary/20"
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={() => (from.current = null)}
      onDoubleClick={() => setLook(table, { width: null })}
      data-slot="table-sheet-edge"
    />
  );
}

function SheetBody({ table, sheet, ask, onRun, running, stale }: { table: Table; sheet: Sheet; ask: SheetAsk; onRun: () => void; running: boolean; stale: boolean }) {
  const close = () => closeSheet(table.id);
  const run = (
    <PanelButton row variant="default" disabled={running} onClick={onRun} title="Runs the table's steps in order, one undo" data-slot="sheet-run">
      <Play className="size-3" /> Run
    </PanelButton>
  );
  switch (sheet) {
    case 'levels':
      return <LevelsDialog docked table={table.id} name={table.name} onClose={close} more={<SchemaButton table={table} />} />;
    case 'fields':
      return (
        <FieldsDialog
          docked
          table={table.id}
          name={table.name}
          focus={ask.focus}
          needsOnly={ask.needsOnly}
          onClose={close}
          more={
            <>
              <AddField table={table} />
              <SchemaButton table={table} />
            </>
          }
        />
      );
    case 'parameters':
      return <ParametersSheet table={table} onClose={close} run={run} onRun={onRun} running={running} />;
    case 'dataflow':
      return <DataflowSheet table={table} onClose={close} run={run} settings={ask.form === 'settings'} />;
    case 'plant':
      return <PlantMakes table={table} onClose={close} run={run} stale={stale} focus={ask.focus} />;
    case 'inputs':
      return <InputsSheet table={table} onClose={close} opening={ask.form === 'solids' || ask.form === 'hand' ? ask.form : null} />;
    case 'checks':
      return <ChecksSheet table={table} onClose={close} />;
    case 'ready':
      return <ReadySheet table={table} onClose={close} />;
    case 'views':
      return (
        <KitSheet title={`Saved views of ${table.name}`} line="Each opens the Grid with its filter, groups, fields and sort. Save view… on the Grid adds one." onClose={close}>
          <SheetScroll>
            <SavedViews table={table} />
          </SheetScroll>
        </KitSheet>
      );
    case 'ranges':
      return (
        <KitSheet title={`Ranges of ${table.name}`} line="Named filters of its leaves, used by name in its inputs, the dataflows after it, its steps and its grid." onClose={close}>
          <RangesView table={table} />
        </KitSheet>
      );
    case 'measures':
      return <MeasuresSheet table={table} onClose={close} />;
    case 'report':
      return <ReportSheet table={table} onClose={close} />;
    case 'compare':
      return (
        <KitSheet title={`Compare ${table.name} with…`} line="Another table set beside this one: its recipe's differences first, then the totals." onClose={close}>
          <SheetScroll>
            <CompareTables table={table} />
          </SheetScroll>
        </KitSheet>
      );
  }
}

/** What a plant on the table makes, its seams the table's own. */
function PlantMakes(p: { table: Table; onClose: () => void; run: ReactNode; stale: boolean; focus?: string }) {
  const { model } = useBuild(p.table.id);
  return <PlantSheet {...p} model={model} />;
}

/** A sheet's contents under its title, scrolling inside it when long. */
function SheetScroll({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn('min-h-0 flex-1 space-y-2 overflow-auto text-xs', className)}>{children}</div>;
}

/** Edit schema…: the whole schema as one sheet in front of the table, many changes and one Apply (decision 0118). */
function SchemaButton({ table }: { table: Table }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <PanelButton row onClick={() => setOpen(true)} title="The whole schema as one sheet: many changes, Excel copy and paste, one Apply, one undo" data-slot="sheet-edit-schema">
        Edit schema…
      </PanelButton>
      {open && <SchemaSheet table={table.id} name={table.name} onClose={() => setOpen(false)} />}
    </>
  );
}

/** + Field: one laid out before any data, or after it (decision 0117, decision 5). */
function AddField({ table }: { table: Table }) {
  const { runRecord } = useWorkspace();
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState('');
  const [words, setWords] = useState(false);
  const [unit, setUnit] = useState('');
  const [kind, setKind] = useState('source');
  const [said, setSaid] = useState<Said | null>(null);
  const add = async () => {
    const reply = await runRecord('table.add_field', { table: table.id, name: name.trim(), words, unit: unit.trim(), kind });
    if (reply.error) return setSaid(refused(reply.error));
    // The sheet made afresh on the new field, so it's listed and lit.
    openSheet(table.id, 'fields', { focus: name.trim() });
  };
  return (
    <>
      <PanelButton row variant={adding ? 'default' : 'outline'} onClick={() => setAdding((a) => !a)} data-slot="sheet-add-field">
        <Plus className="size-3" /> Field
      </PanelButton>
      {adding && (
        <span className="flex w-full flex-wrap items-center gap-2 rounded border border-border p-1.5" data-slot="sheet-field-form">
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
          <PanelButton row variant="default" disabled={!name.trim()} onClick={() => void add()} data-slot="sheet-field-add">
            Add the field
          </PanelButton>
          <SaidLine said={said} inline slot="sheet-field-said" />
        </span>
      )}
    </>
  );
}

/**
 * Parameters (decision 0157): the table's own parameters listed in their folders, each with its rows and columns, and the
 * one picked open beside them as its grid; its dataflows and scripts below them, opening in the same place.
 */
function ParametersSheet({ table, onClose, run, onRun, running }: { table: Table; onClose: () => void; run: ReactNode; onRun: () => void; running: boolean }) {
  const own = useOwnObjects(table.id);
  const param = useSyncExternalStore(onItem, () => paramOf(table.id));
  const shown = own.find((o) => o.id === param) ?? own.find((o) => o.kind === 'parameter table') ?? own[0] ?? null;
  // One asked for that isn't among its own yet (a dataflow just added, before the table's own are read again) opens
  // in the editor, not its first parameter in its place.
  const pending = !!param && !own.some((o) => o.id === param);
  // One of its own picked again: back in the editor after something else picked in the view took its place.
  const [again, setAgain] = useState(0);
  // Asked for from elsewhere (the Setup's Edit, a formula's Edit, a setting's cell, Add a dataflow) before the editor is
  // here to take it: the object asked for shown, and the editor takes the rest once it's in sight.
  const { toolAsk, drafts } = useWorkspace();
  useEffect(() => {
    if (toolAsk?.panel !== 'params' || !toolAsk.mode || !paramsAskOpen(toolAsk.n)) return;
    const id = toolAsk.mode.split(':')[1];
    if (id) showParam(id, table.id);
  }, [toolAsk]);
  // New parameter's form, in the place of the one open; edits not saved yet are kept by asking for them first.
  const [adding, setAdding] = useState(false);
  useEffect(() => setAdding(false), [table.id]);
  const unsaved = !adding && shown && drafts[shown.id] ? shown.name : null;
  const add = (
    <PanelButton row className="w-full justify-start" disabled={!!unsaved} aria-pressed={adding} onClick={() => setAdding(true)} title={unsaved ? `Save or discard the edits to ${unsaved} first` : "A parameter of this table's own: its name, first column and unit"} data-slot="parameter-new">
      <Plus className="size-3.5" /> New parameter
    </PanelButton>
  );
  return (
    <KitSheet title={`Parameters of ${table.name}`} line="Each parameter has its own columns; its rows are ranges of blocks, read from the top." onClose={onClose} foot={run}>
      {own.length === 0 && !pending ? (
        adding ? (
          <ParameterNew table={table.id} onDone={() => setAdding(false)} />
        ) : (
          <div className="flex flex-col items-start gap-2 text-xs text-muted-foreground" data-slot="sheet-parameters-none">
            Nothing of its own yet: make a new one here, or use Add from library or Use a template….
            <div>{add}</div>
          </div>
        )
      ) : (
        <div className="@container min-h-0 flex-1">
          <div className="flex h-full min-h-0 flex-col rounded border border-border @2xl:flex-row">
            <OwnObjects
              table={table.id}
              own={own}
              shown={adding ? null : (shown?.id ?? null)}
              head={add}
              onShow={(id) => {
                setAdding(false);
                showParam(id, table.id);
                setAgain((n) => n + 1);
              }}
            />
            <div className="min-h-0 min-w-0 flex-1">
              {adding ? <ParameterNew table={table.id} onDone={() => setAdding(false)} /> : <Parameters shown={pending ? param : (shown?.id ?? null)} again={again} onRun={onRun} running={running} />}
            </div>
          </div>
        </div>
      )}
    </KitSheet>
  );
}

/**
 * Dataflow (decision 7), as the prototype has it (Tim, 8 December): what Run does to its rows in order, each with A step
 * at a time, then its reserves dataflow's steps top down, each ticked on or off. Its levels, fields and tables opens the
 * whole dataflow in the editor, as it was; Settings… shows its add-ons and settings tables here.
 */
function DataflowSheet({ table, onClose, run, settings: asked }: { table: Table; onClose: () => void; run: ReactNode; settings: boolean }) {
  const { build, model, error } = useBuild(table.id);
  const flows = useOwnObjects(table.id).filter((o) => o.kind === 'dataflow');
  const [settings, setSettings] = useState(asked);
  const [whole, setWhole] = useState(false);
  const [said, setSaid] = useState<Said | null>(null);
  // The one asked for from elsewhere (a dataflow it owns opened from the Library or a formula's Edit), else its first.
  const param = useSyncExternalStore(onItem, () => paramOf(table.id));
  const flow = flows.find((f) => f.id === param) ?? flows[0] ?? null;
  // The reserves dataflow reads as its steps ticked on or off; a row dataflow, or one being written (Add a dataflow, a
  // formula's Edit), opens in the editor.
  const reserves = new Set((build?.steps ?? []).flatMap((s) => (s.step.kind === 'reserves' ? [s.step.dataflow] : [])));
  const editor = whole || (!!flow && !reserves.has(flow.id));
  // Esc leaves its settings for its steps, as Done does.
  useEffect(() => {
    if (!settings) return;
    const leave = (e: KeyboardEvent) => e.key === 'Escape' && setSettings(false);
    window.addEventListener('keydown', leave);
    return () => window.removeEventListener('keydown', leave);
  }, [settings]);
  if (settings)
    return (
      <div className="flex min-h-0 flex-1 flex-col overflow-auto" data-slot="sheet-settings">
        <CaseSetup table={table.id} onDone={() => setSettings(false)} />
      </div>
    );
  return (
    <KitSheet
      title={`Dataflow of ${table.name}`}
      line="What Run does to its rows, in order, then its reserves dataflow's steps, top to bottom on every leaf: untick a step to run without it."
      onClose={onClose}
      aside={<SaidLine said={said} inline slot="sheet-dataflow-said" />}
      foot={
        <>
          {flow && reserves.has(flow.id) && (
            <PanelButton row onClick={() => setWhole((w) => !w)} aria-pressed={whole} data-slot="sheet-dataflow-whole" title="The whole dataflow in the editor: its levels, fields, parameter tables and every step's settings and formulas">
              <Workflow className="size-3" /> {whole ? 'Its steps' : 'Its levels, fields and tables'}
            </PanelButton>
          )}
          {run}
        </>
      }
    >
      <SheetScroll className="overflow-x-hidden">
        {error && <div className="text-destructive">{error}</div>}
        {build && model && <Steps table={table} build={build} model={model} onSaid={setSaid} onSettings={() => setSettings(true)} />}
        {flows.length > 1 && (
          <div className="flex flex-wrap items-center gap-1" data-slot="sheet-dataflows">
            {flows.map((f) => (
              <PanelButton key={f.id} row variant={f.id === flow?.id ? 'default' : 'outline'} onClick={() => showParam(f.id, table.id)}>
                {f.name}
              </PanelButton>
            ))}
          </div>
        )}
        {flow &&
          (editor ? (
            <div className="h-[32rem] min-h-0 rounded border border-border" data-slot="sheet-dataflow-editor">
              <Parameters shown={flow.id} />
            </div>
          ) : (
            <section className="border-t border-border pt-2" data-slot="sheet-dataflow-list">
              <div className="mb-1 font-semibold">{flow.name}</div>
              <DataflowSteps key={flow.id} id={flow.id} name={flow.name} />
            </section>
          ))}
      </SheetScroll>
    </KitSheet>
  );
}

/** Inputs (decision 7): where its rows come from, each with Refresh and Remove, and + From solids, a CSV or by hand. */
function InputsSheet({ table, onClose, opening }: { table: Table; onClose: () => void; opening: 'solids' | 'hand' | null }) {
  const { build, model, error } = useBuild(table.id);
  const [said, setSaid] = useState<Said | null>(null);
  return (
    <KitSheet title={`Inputs of ${table.name}`} line="Where its rows come from. Each is read when it's added, and again only on Refresh." onClose={onClose} aside={<SaidLine said={said} inline slot="build-said" />}>
      {error && <div className="text-xs text-destructive">{error}</div>}
      {build && model && <Inputs table={table} build={build} model={model} onSaid={setSaid} bare opening={opening} />}
    </KitSheet>
  );
}

/** Checks (0117, workstream 4b), beside the table so a Run's change to them is seen at once. */
function ChecksSheet({ table, onClose }: { table: Table; onClose: () => void }) {
  const [said, setSaid] = useState<Said | null>(null);
  return (
    <KitSheet title={`Checks on ${table.name}`} line="Whether its numbers hold, worked out whenever shown. A check never stops Run." onClose={onClose} aside={<SaidLine said={said} inline slot="build-said" />}>
      <Checks table={table} onSaid={setSaid} bare />
    </KitSheet>
  );
}

/** Report (0117, workstream 4): + Report writes one beside the project and opens it in the browser. */
function ReportSheet({ table, onClose }: { table: Table; onClose: () => void }) {
  const [said, setSaid] = useState<Said | null>(null);
  return (
    <KitSheet title={`Reports on ${table.name}`} line="Every saved chart drawn with its numbers under it, written beside the project." onClose={onClose} aside={<SaidLine said={said} inline slot="analyse-said" />}>
      <SheetScroll>
        <Reports table={table} onSaid={setSaid} />
      </SheetScroll>
    </KitSheet>
  );
}

/** Ready for a schedule (0117, workstream 5b): the five lines a schedule asks of it, each fix a click away. */
function ReadySheet({ table, onClose }: { table: Table; onClose: () => void }) {
  const { model, changed } = useBuild(table.id);
  return (
    <KitSheet title="Ready for a schedule" line="What a schedule asks of a table, worked out whenever shown." onClose={onClose}>
      <SheetScroll>
        <Ready table={table} fields={model?.fields.length ?? 0} changed={changed} />
      </SheetScroll>
    </KitSheet>
  );
}
