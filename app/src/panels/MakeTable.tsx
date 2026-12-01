import { Check as Tick } from 'lucide-react';
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { type CaseHeadline, caseHeadlines, dataflowStarter, joinRuns, objectDetails, objectsAttributes, reservesRerunParams, tableSetupView, undoMark } from '@/bridge';
import { Check, Disclosure, FilterInput, PanelButton, PanelHead, refused, type Said, SaidLine, Select, TextButton, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import type { Attributes, When } from '../filters';
import { useWorkspace } from '@/workspace/context';
import { caseOpen, itemNow, type MakeFrom, onItem, openItem, setTableView, takeMakeFrom } from '@/workspace/tablesSide';
import { answered, type Answers, balanceWords, blocksOf, plainRefusal, progressLines, type Recipe, solidsLayer, stripWords, whatHappens, whyNot } from './makeTableAsk';
import { blocksFitting, coalOf, freeName, HEADLINES, headlineWords } from './newCase';
import { openReservesAs } from './ReservesTablePanel';

/**
 * Make a table (the Build Plan's "Make a table plan", decision 0116): block solids made a reserves table by four
 * questions in a planner's words, in order. Each says what it found; a box says what Make will do before it does, and
 * why it can't yet; four lines tick off while it's made, one undo for all of it; then the headline figures and four ways
 * to go on. Opened from the list's + under Tables, the empty Tables page, Find a command, or the Solids row with the
 * blocks the tool works on.
 */
export function MakeTable() {
  const { summary, runRecord } = useWorkspace();
  const objects = summary?.objects ?? [];
  const tables = objects.filter((o) => o.kind === 'table');
  // A table's own layer, by layer id: the blocks it took in (decision 0110), not the design's.
  const ownedBy = new Map(tables.flatMap((t) => (t.own_layer ? [[t.own_layer, t.name] as const] : [])));
  const layers = (summary?.layers ?? []).flatMap((l) => {
    const n = objects.filter((o) => o.layer === l.id && o.kind === 'solid').length;
    return n > 0 ? [{ id: l.id, name: l.name, count: n, owner: ownedBy.get(l.id) ?? null }] : [];
  });
  const design = layers.filter((l) => !l.owner);
  const models = objects.filter((o) => o.kind === 'seam_model');
  const names = [...objects.map((o) => o.name), ...(summary?.layers ?? []).map((l) => l.name)];

  // Blocks handed over from Design's Solids row (decision 2), taken as they come.
  const [handed, setHanded] = useState<MakeFrom | null>(() => takeMakeFrom());
  const item = useSyncExternalStore(onItem, itemNow);
  useEffect(() => {
    const from = takeMakeFrom();
    if (from) setHanded(from);
  }, [item]);

  // 1 Which blocks?
  const [layer, setLayer] = useState(() => design.sort((a, b) => b.count - a.count)[0]?.id ?? layers[0]?.id ?? '');
  const [someOnly, setSomeOnly] = useState(false);
  const [when, setWhen] = useState<When>({});
  const onLayer = useMemo(() => objects.filter((o) => o.kind === 'solid' && o.layer === layer), [objects, layer]);
  const asked = handed ? objects.filter((o) => handed.solids.includes(o.id)) : onLayer;
  const [attributes, setAttributes] = useState<Attributes[]>([]);
  const askedKey = asked.map((s) => s.id).join(',');
  useEffect(() => {
    let current = true;
    void objectsAttributes(asked.map((s) => s.id)).then((a) => current && setAttributes(a as Attributes[]));
    return () => {
      current = false;
    };
  }, [askedKey]);
  const picked = handed ? asked.map((s) => s.id) : blocksFitting(asked, attributes, layer, someOnly ? when : {});
  const pickedAttributes = useMemo(() => {
    const byId = new Map(asked.map((s, i) => [s.id, attributes[i] ?? {}]));
    return picked.map((id) => byId.get(id) ?? {});
  }, [picked.join(','), attributes]);
  const blocks = blocksOf(pickedAttributes.length === picked.length ? pickedAttributes : picked.map(() => ({})));
  const layerName = layers.find((l) => l.id === layer)?.name ?? '';

  // 2 Which geology?
  const [model, setModel] = useState(models[0]?.id ?? '');
  const [interrogate, setInterrogate] = useState(true);

  // 3 How should they be worked out? Like the last table, from the library, or a fresh starter.
  const heads = useHeads();
  const last = heads.find((h) => h.table === caseOpen()) ?? heads[heads.length - 1] ?? null;
  const library = useLibraryFlows();
  const [recipe, setRecipe] = useState<Recipe>(null);
  useEffect(() => {
    if (recipe === null && last) setRecipe({ kind: 'like', table: last.table, name: last.name });
  }, [last?.table]);

  // 4 What's it called?
  const [name, setName] = useState(() => freeName(last ? `${last.name} 2` : 'Reserves', names));
  const [moveIn, setMoveIn] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);

  const answers: Answers = { blocks, from: handed ? handed.words : layerName, model: models.find((m) => m.id === model)?.name ?? null, interrogate, recipe, name, move: moveIn, taken: names };
  const done = answered(answers);
  const why = whyNot(answers);

  // Making: the four lines, then what was made.
  const [phase, setPhase] = useState<'asking' | 'making' | 'made'>('asking');
  const [at, setAt] = useState(0);
  const [lines, setLines] = useState<string[]>([]);
  const [said, setSaid] = useState<Said | null>(null);
  const [made, setMade] = useState<{ id: string; name: string; head: CaseHeadline | null; balanced: string } | null>(null);

  const make = async () => {
    if (why) return;
    setLines(progressLines(answers));
    setAt(0);
    setSaid(null);
    setPhase('making');
    const since = await undoMark();
    let first: string | null = null;
    const step = async (name: string, params: Record<string, unknown>) => {
      const reply = await runRecord(name, params);
      if (reply.error || !reply.record) throw new Error(reply.error ?? `${name} made nothing`);
      first ??= reply.record.run;
      return reply.record;
    };
    try {
      // The recipe: the last table's dataflow, the library's, or a starter made for it.
      let dataflow = '';
      let like = null as Awaited<ReturnType<typeof tableSetupView>> | null;
      if (recipe?.kind === 'like') {
        like = await tableSetupView(recipe.table);
        dataflow = like.setup.dataflow;
      } else if (recipe?.kind === 'library') dataflow = recipe.dataflow;
      else dataflow = (await dataflowStarter(model, 'Reserves')).dataflow;
      const taken = await step('table.take_in', { name: name.trim(), solids: picked, how: moveIn ? 'move' : 'copy', dataflow, model, layer: 'reserves' });
      const created = taken.outputs.filter((o) => o.change === 'created').map((o) => o.id);
      const id = created[created.length - 1];
      if (!id) throw new Error('no table made');
      setAt(1);
      const own = moveIn ? picked : created.slice(0, -1);
      const coal = coalOf(own, pickedAttributes);
      if (interrogate && coal.length > 0) await step('solid.interrogate', { solids: coal, model });
      setAt(2);
      // Like a table: its settings tables, add-ons and where its fields come from, as well as its dataflow.
      if (like) {
        const now = await tableSetupView(id);
        const { add_ons, tables: read, parameters, sources } = like.setup;
        await step('table.setup', { table: id, setup: { ...now.setup, add_ons, tables: read, parameters, sources } });
      }
      const ran = await step('reserves.run', await reservesRerunParams(id, []));
      await step('table.own_recipe', { table: id });
      setAt(3);
      const balanced = balanceWords(ran.messages);
      const head = (await caseHeadlines()).find((h) => h.table === id) ?? null;
      setAt(4);
      setMade({ id, name: name.trim(), head, balanced });
      setPhase('made');
    } catch (e) {
      setSaid(refused(plainRefusal(e instanceof Error ? e.message : String(e))));
      setPhase('asking');
    } finally {
      // All of it one undo (decision 6), what was done before a refusal too.
      if (first) await joinRuns(since, first);
    }
  };

  const goOn = (view: 'grid' | 'recipe' | 'parameters' | 'balance') => {
    if (!made) return;
    if (view === 'grid' || view === 'balance') openReservesAs(view === 'balance' ? 'balance' : 'grid');
    setTableView(view === 'balance' ? 'grid' : view);
    openItem('case', made.id);
  };

  if (phase === 'made' && made) {
    return (
      <div className="flex min-h-0 flex-col overflow-auto" data-slot="make-table" data-phase="made">
        <PanelHead line={`${made.name} is made. One undo takes it all back.`} />
        <div className="max-w-3xl space-y-3 p-3">
          <div className="text-muted-foreground" data-slot="make-balanced">
            {plural(blocks.count, 'block')}
            {blocks.strips.length > 0 && `, ${stripWords(blocks.strips)}`}. {made.balanced}
          </div>
          <div className="grid grid-cols-2 gap-2 md:grid-cols-4" data-slot="make-figures">
            {HEADLINES.map((h) => (
              <div key={h.key} className="rounded border border-border bg-card px-2.5 py-1.5" data-figure={h.key}>
                <div className="text-[11px] text-muted-foreground">{h.label}</div>
                <div className="text-sm font-semibold tabular-nums">
                  {headlineWords(made.head?.[h.key] ?? null, h.dp)} <span className="text-[11px] font-normal text-muted-foreground">{h.unit}</span>
                </div>
              </div>
            ))}
          </div>
          <div className="font-semibold">What next</div>
          <div className="grid gap-2 md:grid-cols-2" data-slot="make-next">
            <NextButton words="See the numbers" more="Grid: every block, seam and bench, grouped by strip." onClick={() => goOn('grid')} slot="grid" />
            <NextButton words="Follow a block through" more="Recipe: one block a step at a time, what each step read and did." onClick={() => goOn('recipe')} slot="recipe" />
            <NextButton words="Change a setting" more="Parameters: losses, dilution, densities. Run puts a change through." onClick={() => goOn('parameters')} slot="parameters" />
            <NextButton words="Check it balances" more="Balance: in situ to ROM, where every m³ went." onClick={() => goOn('balance')} slot="balance" />
          </div>
          <TextButton onClick={() => (setPhase('asking'), setMade(null), setName(freeName(`${made.name} 2`, names)))} data-slot="make-another">
            Make another table
          </TextButton>
        </div>
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-col overflow-auto" data-slot="make-table" data-phase={phase}>
      <PanelHead line="Turns block solids into a reserves table: tonnes and qualities for every block, seam and bench." more="Answer the four questions in turn. The box on the right says what will happen before anything does, and one undo takes it all back." />
      <div className="grid gap-3 p-3 lg:grid-cols-[minmax(0,1fr)_18rem]">
        <div className="min-w-0 space-y-2">
          <Question n={1} title="Which blocks?" why="The block solids to work out, as cut on Design." done={done[0]} current={!done[0]}>
            {handed ? (
              <div className="flex flex-wrap items-center gap-2">
                <span>
                  The {plural(picked.length, 'block')} {handed.words}
                </span>
                <TextButton onClick={() => setHanded(null)} data-slot="make-not-handed">
                  Pick a layer instead
                </TextButton>
              </div>
            ) : (
              <>
                <div className="flex flex-wrap items-center gap-2">
                  <span className="w-24 text-muted-foreground">Blocks on</span>
                  <Select className="h-7 w-64" aria-label="The layer the blocks are on" value={layer} onChange={(e) => setLayer(e.target.value)} data-slot="make-layer">
                    {layers.length === 0 && <option value="">No layer has solids yet</option>}
                    {layers.map((l) => (
                      <option key={l.id} value={l.id}>
                        {l.name} ({l.count.toLocaleString('en-AU')} solids{l.owner ? `, ${l.owner}'s own` : ''})
                      </option>
                    ))}
                  </Select>
                </div>
                <Disclosure open={someOnly} onToggle={() => setSomeOnly((s) => !s)} slot="make-some-only">
                  Only some of them…
                </Disclosure>
                {someOnly && (
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="w-24 text-muted-foreground">Keep only</span>
                    <FilterInput className="w-72" rows={attributes} value={when} onChange={setWhen} label="Which of the blocks: a filter, none for all" />
                  </div>
                )}
              </>
            )}
            <Facts slot="make-blocks">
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
            </Facts>
          </Question>

          <Question n={2} title="Which geology?" why="The seam model the blocks were cut from: coal thickness, density and qualities come from its grids." done={done[1]} current={done[0] && !done[1]}>
            <div className="flex flex-wrap items-center gap-2">
              <span className="w-24 text-muted-foreground">Seam model</span>
              <Select className="h-7 w-64" aria-label="The seam model the blocks were cut from" value={model} onChange={(e) => setModel(e.target.value)} data-slot="make-model">
                {models.length === 0 && <option value="">No seam model yet: build one on Design (Geology)</option>}
                {models.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name}
                  </option>
                ))}
              </Select>
            </div>
            <Check checked={interrogate} onChange={setInterrogate} label="Read each coal block's qualities from the seam model now" slot="make-interrogate">
              <span>
                Read each coal block's qualities from it now
                <span className="block text-[11px] text-muted-foreground">Averages its grids over every coal block (Interrogate). Leave it off only where the blocks carry their qualities already.</span>
              </span>
            </Check>
          </Question>

          <Question n={3} title="How should they be worked out?" why="The recipe: the steps in order (losses, dilution, densities, ROM) and the settings they read." done={done[2]} current={done[1] && !done[2]}>
            <div className="grid gap-2 md:grid-cols-3" role="group" aria-label="How the blocks are worked out" data-slot="make-recipes">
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
                <Select className="h-7 w-64" aria-label="The table whose recipe it copies" value={recipe.table} onChange={(e) => setRecipe({ kind: 'like', table: e.target.value, name: heads.find((h) => h.table === e.target.value)?.name ?? '' })} data-slot="make-like">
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
                <Select className="h-7 w-64" aria-label="The library's recipe" value={recipe.dataflow} onChange={(e) => setRecipe({ kind: 'library', dataflow: e.target.value, name: library.find((f) => f.id === e.target.value)?.name ?? '' })} data-slot="make-library">
                  {library.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
                </Select>
              </div>
            )}
            <div className="text-[11px] text-muted-foreground">The new table gets its own copy: changing it later never changes the one it came from.</div>
          </Question>

          <Question n={4} title="What's it called?" why="Its name in the list, and the name of the layer its blocks are kept on." done={done[3]} current={done[2] && !done[3]}>
            <div className="flex flex-wrap items-center gap-2">
              <span className="w-24 text-muted-foreground">Name</span>
              <TextInput className="w-64" label="The new table's name" value={name} onChange={setName} data-slot="make-name" />
            </div>
            <div className="text-[11px] text-muted-foreground">
              Its blocks are {moveIn ? 'moved' : 'copied'} onto a layer of their own, {solidsLayer(name) || '…'}, so cutting the design again doesn't change this table. Take in again brings changes across when you want them.
            </div>
            <Disclosure open={moreOpen} onToggle={() => setMoreOpen((s) => !s)} slot="make-move-more">
              Move the blocks instead of copying them…
            </Disclosure>
            {moreOpen && (
              <Check checked={moveIn} onChange={setMoveIn} label="Move the blocks onto the table's layer" slot="make-move">
                <span>
                  Move them onto the table's layer
                  <span className="block text-[11px] text-muted-foreground">Takes them off {handed ? 'where they are' : layerName}. Copying leaves the design as it was.</span>
                </span>
              </Check>
            )}
          </Question>
        </div>

        <aside className="space-y-2 lg:sticky lg:top-2 lg:self-start">
          <div className="rounded border border-border bg-card p-3" data-slot="make-what">
            <div className="mb-1 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">What will happen</div>
            <p className="mb-2" data-slot="make-said">
              {whatHappens(answers)}
            </p>
            {phase === 'making' ? (
              <ul className="space-y-1" data-slot="make-progress">
                {lines.map((l, i) => (
                  <li key={l} className={cn('flex items-center gap-1.5', i < at ? 'text-foreground' : 'text-muted-foreground')} data-done={i < at ? 'yes' : 'no'}>
                    <span className={cn('grid size-3.5 place-items-center rounded-full border', i < at ? 'border-ok bg-ok text-primary-foreground' : i === at ? 'border-primary' : 'border-input')}>{i < at && <Tick className="size-2.5" />}</span>
                    {l}
                  </li>
                ))}
              </ul>
            ) : (
              <>
                <PanelButton variant="default" className="w-full" disabled={why !== null} onClick={() => void make()} data-slot="make-go">
                  Make the table
                </PanelButton>
                <div className="mt-1 text-[11px] text-muted-foreground" data-slot="make-why">
                  {why ?? 'One undo takes it all back.'}
                </div>
              </>
            )}
            <SaidLine said={said} slot="make-refused" />
          </div>
          <div className="rounded bg-muted p-2.5 text-[11px] text-muted-foreground">
            <b className="text-foreground">Why copy the blocks?</b> The table keeps its own, so cutting the design again or deleting a block on Design doesn't change its numbers.
          </div>
        </aside>
      </div>
    </div>
  );
}

const plural = (n: number, one: string) => `${n.toLocaleString('en-AU')} ${n === 1 ? one : `${one}s`}`;

/** One of the four questions: its number, lit while it's the one to answer and ticked once answered. */
function Question({ n, title, why, done, current, children }: { n: number; title: string; why: string; done: boolean; current: boolean; children: React.ReactNode }) {
  return (
    <section className={cn('grid grid-cols-[1.75rem_minmax(0,1fr)] gap-x-2.5 rounded-md border bg-card px-3 py-2.5', current ? 'border-primary ring-2 ring-selection' : 'border-border')} data-slot="make-question" data-n={n} data-done={done ? 'yes' : 'no'} data-current={current ? 'yes' : 'no'}>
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

/** A recipe to choose (decision 4): its name and what it gives, lit when chosen. */
function RecipeCard({ lit, title, words, onClick, slot }: { lit: boolean; title: string; words: string; onClick: () => void; slot: string }) {
  return (
    <button type="button" aria-pressed={lit} className={cn('flex flex-col gap-0.5 rounded-md border px-2.5 py-2 text-left hover:border-input', lit ? 'border-primary bg-selection' : 'border-border bg-card')} onClick={onClick} data-slot="make-recipe" data-recipe={slot}>
      <span className="font-semibold">{title}</span>
      <span className="text-[11px] text-muted-foreground">{words}</span>
    </button>
  );
}

function Facts({ children, slot }: { children: React.ReactNode; slot: string }) {
  return (
    <div className="flex flex-wrap gap-1.5" data-slot={slot}>
      {children}
    </div>
  );
}

function Fact({ children }: { children: React.ReactNode }) {
  return <span className="rounded bg-muted px-1.5 py-0.5 tabular-nums">{children}</span>;
}

function NextButton({ words, more, onClick, slot }: { words: string; more: string; onClick: () => void; slot: string }) {
  return (
    <button type="button" className="rounded-md border border-border bg-card px-2.5 py-2 text-left hover:border-primary" onClick={onClick} data-slot="make-next-to" data-to={slot}>
      <span className="block font-semibold">{words}</span>
      <span className="text-[11px] text-muted-foreground">{more}</span>
    </button>
  );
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

/** The reserves dataflows no table owns: the library's, to make a table from (decision 4). */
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
