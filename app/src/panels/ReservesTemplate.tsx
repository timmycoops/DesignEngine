import { Check as Tick } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { type BuildView, type CaseHeadline, caseHeadlines, dataflowStarter, joinRuns, objectDetails, objectsAttributes, type RunStep, tableBuildView, tableSetupView, undoMark } from '@/bridge';
import { Check, Disclosure, FilterInput, ok, PanelButton, refused, type Said, SaidLine, Select } from '@/design-system/kit';
import { cn } from 'cn';
import type { Attributes, When } from '../filters';
import { useWorkspace } from '@/workspace/context';
import { setTableView } from '@/workspace/tablesSide';
import { numbered } from './format';
import { openSheet } from './tableLook';
import { blocksFitting } from './newCase';
import { STARTER_CHECK } from './checks';
import { useTableChecks } from './ChecksView';
import { runTableSteps } from './tableRun';
import { answered, blocksOf, interrogates, plainRefusal, progressLines, type Recipe, solidsLayer, stripWords, type TemplateAnswers, whatHappens, whyNot } from './templateAsk';

/**
 * Use a template… on a table's bar (decision 0117, decision 1; the Build a table plan's workstream 2c). One template so
 * far, Reserves: Make a table's questions (decision 0116) asked of the table open, which blocks (only where it has no
 * solids yet), which geology and how they're worked out. It adds the solids input, an Interrogate step and the reserves
 * dataflow, its own copy, then runs it if asked: one undo for all of it. What it will add is said before it does.
 */
export function UseTemplate({ table, onDone }: { table: { id: string; name: string }; onDone: (s: Said) => void }) {
  return (
    <div className="mx-2 mb-1.5 space-y-2 rounded border border-border p-2" data-slot="template">
      <div className="flex flex-wrap items-center gap-2">
        <span className="w-24 text-muted-foreground">Template</span>
        <button type="button" aria-pressed className="flex flex-col gap-0.5 rounded-md border border-primary bg-selection px-2.5 py-1.5 text-left" data-slot="template-card" data-template="reserves">
          <span className="font-semibold">Reserves</span>
          <span className="text-[11px] text-muted-foreground">Tonnes and qualities for every block, seam and bench, from block solids</span>
        </button>
        <span className="text-[11px] text-muted-foreground">Fills in what the table hasn't got. Everything it adds is a step in its Dataflow sheet, changed or taken out there.</span>
      </div>
      <ReservesTemplate table={table} onDone={onDone} />
    </div>
  );
}

function ReservesTemplate({ table, onDone }: { table: { id: string; name: string }; onDone: (s: Said) => void }) {
  const { summary, runRecord, undoTo } = useWorkspace();
  const objects = summary?.objects ?? [];
  const changed = objects.map((o) => `${o.id}:${o.revision}`).join(',');
  const [build, setBuild] = useState<BuildView | null>(null);
  useEffect(() => {
    let live = true;
    void tableBuildView(table.id).then((b) => live && setBuild(b));
    return () => {
      live = false;
    };
  }, [table.id, changed]);

  // What it has: its own solids (decision 0110), and its steps.
  const ownLayer = objects.find((o) => o.id === table.id)?.own_layer ?? null;
  const hasSolids = !!build?.inputs.some((i) => i.kind === 'solids');
  const own = useMemo(() => (ownLayer ? objects.filter((o) => o.kind === 'solid' && o.layer === ownLayer) : []), [ownLayer, changed]);
  const hasReserves = !!build?.steps.some((s) => s.step.kind === 'reserves');
  const hasInterrogate = !!build?.steps.some((s) => s.step.kind === 'interrogate');
  // Its checks (0117, workstream 4b): the starter check is added unless it balances its blocks already or has the name.
  const { checks } = useTableChecks(table.id);
  const hasCheck = !!checks?.some((c) => c.check.kind === 'balances' || c.check.name.toLowerCase() === STARTER_CHECK.name.toLowerCase());

  // 1 Which blocks? Asked only where it has no solids yet; a table's own layer is never offered.
  const owned = new Set(objects.flatMap((o) => (o.kind === 'table' && o.own_layer ? [o.own_layer] : [])));
  const layers = (summary?.layers ?? []).flatMap((l) => {
    const n = objects.filter((o) => o.layer === l.id && o.kind === 'solid').length;
    return n > 0 && !owned.has(l.id) ? [{ id: l.id, name: l.name, count: n }] : [];
  });
  const [layer, setLayer] = useState(() => [...layers].sort((a, b) => b.count - a.count)[0]?.id ?? '');
  const [someOnly, setSomeOnly] = useState(false);
  const [when, setWhen] = useState<When>({});
  const [move, setMove] = useState(false);
  const asked = useMemo(() => (hasSolids ? own : objects.filter((o) => o.kind === 'solid' && o.layer === layer)), [hasSolids, own, layer, changed]);
  const askedKey = asked.map((s) => s.id).join(',');
  const [attributes, setAttributes] = useState<Attributes[]>([]);
  useEffect(() => {
    let live = true;
    void objectsAttributes(asked.map((s) => s.id)).then((a) => live && setAttributes(a as Attributes[]));
    return () => {
      live = false;
    };
  }, [askedKey]);
  const fits = attributes.length === asked.length;
  const picked = hasSolids ? asked.map((s) => s.id) : blocksFitting(asked, attributes, layer, someOnly ? when : {});
  const pickedAttributes = useMemo(() => {
    const byId = new Map(asked.map((s, i) => [s.id, attributes[i] ?? {}]));
    return picked.map((id) => byId.get(id) ?? {});
  }, [picked.join(','), attributes]);
  const blocks = blocksOf(fits ? pickedAttributes : picked.map(() => ({})));

  // 2 Which geology?
  const models = objects.filter((o) => o.kind === 'seam_model');
  const [model, setModel] = useState(models[0]?.id ?? '');
  const [interrogate, setInterrogate] = useState(true);

  // 3 How are they worked out? Like a table already made, from the library, or a fresh starter.
  const heads = useHeads().filter((h) => h.table !== table.id);
  const library = useLibraryFlows();
  const [recipe, setRecipe] = useState<Recipe>(null);
  const last = heads[heads.length - 1] ?? null;
  useEffect(() => {
    if (recipe === null && last) setRecipe({ kind: 'like', table: last.table, name: last.name });
  }, [last?.table]);
  const [run, setRun] = useState(true);

  const answers: TemplateAnswers = {
    table: table.name,
    has: hasSolids ? blocks : null,
    blocks,
    from: layers.find((l) => l.id === layer)?.name ?? '',
    move,
    model: models.find((m) => m.id === model)?.name ?? null,
    interrogate,
    recipe,
    hasReserves,
    hasInterrogate,
    hasCheck,
    run,
  };
  const done = answered(answers);
  const why = build ? whyNot(answers) : 'Reading the table…';

  // Adding: the lines ticked off, one undo for all of it.
  const [lines, setLines] = useState<string[] | null>(null);
  const [at, setAt] = useState(0);
  const [said, setSaid] = useState<Said | null>(null);
  const add = async () => {
    if (why || !build) return;
    setLines(progressLines(answers));
    setAt(0);
    setSaid(null);
    const mark = await undoMark();
    let first: string | null = null;
    let line = 0;
    const step = async (name: string, params: Record<string, unknown>) => {
      const reply = await runRecord(name, params);
      if (reply.error || !reply.record) throw new Error(reply.error ?? `${name} made nothing`);
      first ??= reply.record.run;
      return reply.record;
    };
    let ran: Said | null = null;
    try {
      if (!hasSolids) {
        await step('table.add_input', { table: table.id, input: { kind: 'solids', solids: picked, how: move ? 'move' : 'copy' } });
        setAt(++line);
      }
      const interrogating = interrogates(answers);
      if (interrogating) {
        await step('table.add_step', { table: table.id, step: { kind: 'interrogate', model }, at: 0 });
        setAt(++line);
      }
      // The recipe: a table's dataflow with its settings tables, add-ons and field sources; the library's; or a starter.
      let reserves: RunStep & { kind: 'reserves' };
      if (recipe?.kind === 'like') {
        const s = (await tableSetupView(recipe.table)).setup;
        reserves = { kind: 'reserves', dataflow: s.dataflow, model, add_ons: s.add_ons, tables: s.tables, parameters: s.parameters, sources: s.sources };
      } else if (recipe?.kind === 'library') reserves = { kind: 'reserves', dataflow: recipe.dataflow, model };
      else reserves = { kind: 'reserves', dataflow: (await dataflowStarter(model, 'Reserves')).dataflow, model };
      // After its Interrogate steps, before anything that reads its rows.
      const after = build.steps.filter((s) => s.step.kind === 'interrogate').length + (interrogating ? 1 : 0);
      await step('table.add_step', { table: table.id, step: reserves, at: after });
      await step('table.own_recipe', { table: table.id });
      setAt(++line);
      if (!hasCheck) {
        await step('table.save_check', { table: table.id, name: STARTER_CHECK.name, kind: STARTER_CHECK.kind });
        setAt(++line);
      }
      if (run) {
        ran = await runTableSteps(table, { runRecord, undoTo });
        setAt(++line);
      }
      const words = `Reserves added to ${table.name}: ${progressLines(answers)
        .filter((l) => l !== 'Running it')
        .map((l) => l.replace(/^Adding /, '').replace(/^\w/, (c) => c.toLowerCase()))
        .join('; ')}.`;
      onDone(ran && ran.tone !== 'ok' ? refused(`${words} Run was refused, so its steps are there to change: ${ran.text}`) : ok(ran ? `${words} ${ran.text}` : `${words} Run works it out.`));
      // The table itself shown, its Dataflow beside it: what was added and what Run works out (decision 0121, decision 7).
      setTableView('table', table.id);
      openSheet(table.id, 'dataflow');
    } catch (e) {
      setSaid(refused(plainRefusal(e instanceof Error ? e.message : String(e))));
    } finally {
      if (first) await joinRuns(mark, first);
      setLines(null);
    }
  };

  return (
    <div className="grid gap-3 lg:grid-cols-[minmax(0,1fr)_18rem]" data-slot="template-reserves" data-adding={lines ? 'yes' : 'no'}>
      <div className="min-w-0 space-y-2">
        <Question n={1} title="Which blocks?" why="The block solids to work out, as cut on Design." done={done[0]} current={!done[0]}>
          {hasSolids ? (
            <span data-slot="template-has-solids">Its own solids, on {ownLayer ? (summary?.layers.find((l) => l.id === ownLayer)?.name ?? solidsLayer(table.name)) : solidsLayer(table.name)}</span>
          ) : (
            <>
              <div className="flex flex-wrap items-center gap-2">
                <span className="w-24 text-muted-foreground">Blocks on</span>
                <Select className="h-7 w-64" aria-label="The layer the blocks are on" value={layer} onChange={(e) => setLayer(e.target.value)} data-slot="template-layer">
                  {layers.length === 0 && <option value="">No design layer has solids yet</option>}
                  {layers.map((l) => (
                    <option key={l.id} value={l.id}>
                      {l.name} ({numbered(l.count, 'solid')})
                    </option>
                  ))}
                </Select>
                <Select className="h-7 w-48" aria-label="Copy or move them" value={move ? 'move' : 'copy'} onChange={(e) => setMove(e.target.value === 'move')}>
                  <option value="copy">copied, the design kept</option>
                  <option value="move">moved off the design</option>
                </Select>
              </div>
              <Disclosure open={someOnly} onToggle={() => setSomeOnly((s) => !s)} slot="template-some-only">
                Only some of them…
              </Disclosure>
              {someOnly && <FilterInput className="w-72" rows={attributes} value={when} onChange={setWhen} label="Which of the blocks: a filter, none for all" />}
            </>
          )}
          <div className="flex flex-wrap gap-1.5" data-slot="template-blocks">
            {blocks.count === 0 ? (
              <span className="text-warning">{why}</span>
            ) : (
              <>
                <Fact>
                  <b>{blocks.count.toLocaleString('en-AU')}</b> blocks
                </Fact>
                {(blocks.coal > 0 || blocks.waste > 0) && (
                  <Fact>
                    {blocks.coal.toLocaleString('en-AU')} coal · {blocks.waste.toLocaleString('en-AU')} waste
                  </Fact>
                )}
                {blocks.strips.length > 0 && <Fact>{stripWords(blocks.strips)}</Fact>}
              </>
            )}
          </div>
        </Question>

        <Question n={2} title="Which geology?" why="The seam model the blocks were cut from: it orders each column, and its grids give the coal's thickness, density and qualities." done={done[1]} current={done[0] && !done[1]}>
          <div className="flex flex-wrap items-center gap-2">
            <span className="w-24 text-muted-foreground">Seam model</span>
            <Select className="h-7 w-64" aria-label="The seam model the blocks were cut from" value={model} onChange={(e) => setModel(e.target.value)} data-slot="template-model">
              {models.length === 0 && <option value="">No seam model yet: build one on Design (Geology)</option>}
              {models.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name}
                </option>
              ))}
            </Select>
          </div>
          {hasInterrogate ? (
            <div className="text-muted-foreground">It has an Interrogate step already: Run reads its coal blocks' qualities with it.</div>
          ) : (
            <Check checked={interrogate} onChange={setInterrogate} label="Read each coal block's qualities from the seam model on Run" slot="template-interrogate">
              <span>
                Read each coal block's qualities from it on Run
                <span className="block text-[11px] text-muted-foreground">An Interrogate step, first: its grids averaged over every coal block. Leave it off only where the blocks carry their qualities already.</span>
              </span>
            </Check>
          )}
        </Question>

        <Question n={3} title="How are they worked out?" why="The recipe: the steps in order (losses, dilution, densities, ROM) and the settings they read." done={done[2]} current={done[1] && !done[2]}>
          <div className="grid gap-2 md:grid-cols-3" role="group" aria-label="How the blocks are worked out" data-slot="template-recipes">
            {heads.length > 0 && (
              <RecipeCard
                lit={recipe?.kind === 'like'}
                slot="like"
                title={`Like ${recipe?.kind === 'like' ? recipe.name : (last?.name ?? 'a table')}`}
                words="Its dataflow, settings tables and field sources copied. Its row steps and table scripts stay with it."
                onClick={() => last && setRecipe({ kind: 'like', table: recipe?.kind === 'like' ? recipe.table : last.table, name: recipe?.kind === 'like' ? recipe.name : last.name })}
              />
            )}
            {library.length > 0 && (
              <RecipeCard
                lit={recipe?.kind === 'library'}
                slot="library"
                title="From the library"
                words={`A recipe saved for the site: ${library
                  .slice(0, 3)
                  .map((f) => f.name)
                  .join(', ')}${library.length > 3 ? '…' : ''}.`}
                onClick={() => setRecipe({ kind: 'library', dataflow: library[0].id, name: library[0].name })}
              />
            )}
            <RecipeCard lit={recipe?.kind === 'starter'} slot="starter" title="A fresh starter" words="The standard steps with blank settings, made from the seam model. Fill in losses and dilution after." onClick={() => setRecipe({ kind: 'starter' })} />
          </div>
          {recipe?.kind === 'like' && heads.length > 1 && (
            <div className="flex flex-wrap items-center gap-2">
              <span className="w-24 text-muted-foreground">Like</span>
              <Select className="h-7 w-64" aria-label="The table whose recipe it copies" value={recipe.table} onChange={(e) => setRecipe({ kind: 'like', table: e.target.value, name: heads.find((h) => h.table === e.target.value)?.name ?? '' })} data-slot="template-like">
                {heads.map((h) => (
                  <option key={h.table} value={h.table}>
                    {h.name}
                  </option>
                ))}
              </Select>
            </div>
          )}
          {recipe?.kind === 'library' && library.length > 1 && (
            <div className="flex flex-wrap items-center gap-2">
              <span className="w-24 text-muted-foreground">Recipe</span>
              <Select className="h-7 w-64" aria-label="The library's recipe" value={recipe.dataflow} onChange={(e) => setRecipe({ kind: 'library', dataflow: e.target.value, name: library.find((f) => f.id === e.target.value)?.name ?? '' })} data-slot="template-library">
                {library.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.name}
                  </option>
                ))}
              </Select>
            </div>
          )}
          <div className="text-[11px] text-muted-foreground">The table gets its own copy: changing it later never changes the one it came from.</div>
        </Question>
      </div>

      <aside className="space-y-2 lg:self-start">
        <div className="rounded border border-border bg-card p-3" data-slot="template-what">
          <div className="mb-1 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">What it will add</div>
          <p className="mb-2" data-slot="template-said">
            {whatHappens(answers)}
          </p>
          {lines ? (
            <ul className="space-y-1" data-slot="template-progress">
              {lines.map((l, i) => (
                <li key={l} className={cn('flex items-center gap-1.5', i < at ? 'text-foreground' : 'text-muted-foreground')} data-done={i < at ? 'yes' : 'no'}>
                  <span className={cn('grid size-3.5 place-items-center rounded-full border', i < at ? 'border-ok bg-ok text-primary-foreground' : i === at ? 'border-primary' : 'border-input')}>{i < at && <Tick className="size-2.5" />}</span>
                  {l}
                </li>
              ))}
            </ul>
          ) : (
            <>
              <Check checked={run} onChange={setRun} label="Run it once its steps are added" slot="template-run">
                <span>Run it once its steps are added</span>
              </Check>
              <PanelButton variant="default" className="mt-1 w-full" disabled={why !== null} onClick={() => void add()} data-slot="template-go">
                Add Reserves
              </PanelButton>
              <div className="mt-1 text-[11px] text-muted-foreground" data-slot="template-why">
                {why ?? 'One undo takes it all back.'}
              </div>
            </>
          )}
          <SaidLine said={said} slot="template-refused" />
        </div>
      </aside>
    </div>
  );
}

/** One of the questions: its number, lit while it's the one to answer and ticked once answered. */
function Question({ n, title, why, done, current, children }: { n: number; title: string; why: string; done: boolean; current: boolean; children: React.ReactNode }) {
  return (
    <section className={cn('grid grid-cols-[1.75rem_minmax(0,1fr)] gap-x-2.5 rounded-md border bg-card px-3 py-2.5', current ? 'border-primary ring-2 ring-selection' : 'border-border')} data-slot="template-question" data-n={n} data-done={done ? 'yes' : 'no'} data-current={current ? 'yes' : 'no'}>
      <span className={cn('mt-0.5 grid size-6 place-items-center rounded-full text-xs font-bold', done ? 'bg-ok text-primary-foreground' : current ? 'bg-primary text-primary-foreground' : 'bg-muted text-muted-foreground')}>{done ? <Tick className="size-3.5" /> : n}</span>
      <div className="min-w-0 space-y-1.5">
        <div>
          <div className="text-sm font-semibold">{title}</div>
          <div className="text-muted-foreground">{why}</div>
        </div>
        {children}
      </div>
    </section>
  );
}

/** A recipe to choose (0116, decision 4): its name and what it gives, lit when chosen. */
function RecipeCard({ lit, title, words, onClick, slot }: { lit: boolean; title: string; words: string; onClick: () => void; slot: string }) {
  return (
    <button type="button" aria-pressed={lit} className={cn('flex flex-col gap-0.5 rounded-md border px-2.5 py-2 text-left hover:border-input', lit ? 'border-primary bg-selection' : 'border-border bg-card')} onClick={onClick} data-slot="template-recipe" data-recipe={slot}>
      <span className="font-semibold">{title}</span>
      <span className="text-[11px] text-muted-foreground">{words}</span>
    </button>
  );
}

function Fact({ children }: { children: React.ReactNode }) {
  return <span className="rounded bg-muted px-1.5 py-0.5 tabular-nums">{children}</span>;
}

/** Every reserves table's headline figures, read again as tables come and go. */
function useHeads(): CaseHeadline[] {
  const { summary } = useWorkspace();
  const [heads, setHeads] = useState<CaseHeadline[]>([]);
  const changed = (summary?.objects ?? []).filter((o) => o.kind === 'table').map((o) => `${o.id}:${o.revision}`).join(',');
  useEffect(() => {
    let current = true;
    void caseHeadlines()
      .then((h) => current && setHeads(h))
      .catch(() => current && setHeads([]));
    return () => {
      current = false;
    };
  }, [changed]);
  return heads;
}

/** The reserves dataflows no table owns: the library's (0116, decision 4). */
function useLibraryFlows(): { id: string; name: string }[] {
  const { summary } = useWorkspace();
  const free = (summary?.objects ?? []).filter((o) => o.kind === 'dataflow' && typeof o.attributes.owner !== 'string');
  const key = free.map((o) => `${o.id}:${o.revision}`).join(',');
  const [flows, setFlows] = useState<{ id: string; name: string }[]>([]);
  useEffect(() => {
    let current = true;
    void Promise.all(free.map((o) => objectDetails(o.id).then((d) => (d.measures.kind === 'dataflow' && !d.measures.dataflow.rows ? { id: o.id, name: o.name } : null)))).then(
      (got) => current && setFlows(got.filter((x): x is { id: string; name: string } => !!x)),
    );
    return () => {
      current = false;
    };
  }, [key]);
  return flows;
}
