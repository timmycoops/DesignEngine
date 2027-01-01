import { useEffect, useState } from 'react';
import { type AddPreview, type BlockRead, type BlockReads, joinRuns, type LibraryItem, libraryAddPreview, templateReads, undoMark } from '@/bridge';
import { Check, ok, PanelButton, refused, type Said, SaidLine, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { setTableView } from '@/workspace/tablesSide';
import { openSheet } from './tableLook';
import { runTableSteps } from './tableRun';
import { BlocksQuestion, ProgressLines, Question, useBlocksAsked } from './templateParts';
import { levelPicks, plainRefusal, readPicks, readUse, readWords, type SiteAnswers, siteLines, whySiteNot } from './templateAsk';

/**
 * A template the site saved, or one that comes with the app (decision 0161), put on a table with no rows of its own (decision 0160): which blocks, which geology, and what
 * these blocks call each thing the template reads. The table keeps the template's own names, so its dataflow, formulas and
 * scenarios read them as written. One without a dataflow has nothing to ask: it gives its levels, fields and formulas.
 */
export function SiteTemplate({ table, library, item, onDone }: { table: { id: string; name: string }; library: string; item: LibraryItem; onDone: (s: Said) => void }) {
  const { summary, runRecord, undoTo } = useWorkspace();
  const b = useBlocksAsked(table);
  const revision = summary?.objects.find((o) => o.id === table.id)?.revision;
  const hasFlow = !!item.body.flow;

  const [preview, setPreview] = useState<AddPreview | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void libraryAddPreview(table.id, library, item.name, {}, [])
      .then((p) => live && setPreview(p))
      .catch((e) => live && setFailed(plainRefusal(String(e))));
    return () => {
      live = false;
    };
  }, [table.id, revision, library, item.name, item.revision]);

  const models = (summary?.objects ?? []).filter((o) => o.kind === 'seam_model');
  const [model, setModel] = useState(models[0]?.id ?? '');

  // What each thing it reads is called here: by name, or as picked.
  const [asked, setAsked] = useState<Record<string, string>>({});
  const [reads, setReads] = useState<BlockReads | null>(null);
  const pickedKey = b.picked.join(',');
  useEffect(() => {
    if (!hasFlow || !b.build) return;
    let live = true;
    void templateReads(library, item.name, b.picked, model || null, asked)
      .then((r) => live && setReads(r))
      .catch((e) => live && setFailed(plainRefusal(String(e))));
    return () => {
      live = false;
    };
  }, [hasFlow, !!b.build, library, item.name, item.revision, pickedKey, model, JSON.stringify(asked)]);

  const [run, setRun] = useState(true);
  const answers: SiteAnswers = {
    table: table.name,
    template: item.name,
    parts: preview?.parts ?? [],
    hasFlow,
    hasSolids: b.hasSolids,
    blocks: b.picked.length,
    from: b.layers.find((l) => l.id === b.layer)?.name ?? '',
    move: b.move,
    model: models.find((m) => m.id === model)?.name ?? null,
    reads,
    run,
  };
  const why = failed ?? (!b.build || !preview ? 'Reading the table…' : whySiteNot(answers));
  const missing = reads?.reads.filter((r) => readWords(r, reads.blocks).missing).map((r) => r.name) ?? [];
  const done = [b.picked.length > 0, !!reads && (!reads.wants_model || !!model), !!reads && missing.length === 0];

  const [lines, setLines] = useState<string[] | null>(null);
  const [at, setAt] = useState(0);
  const [said, setSaid] = useState<Said | null>(null);
  const add = async () => {
    if (why || !b.build) return;
    setLines(siteLines(answers));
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
    try {
      const added = await step('library.add', { table: table.id, library, item: item.name, ...(hasFlow ? { model: model || undefined, reads: readPicks(reads?.reads ?? []) } : {}) });
      setAt(++line);
      let ran: Said | null = null;
      if (hasFlow) {
        const levels = levelPicks(reads?.reads ?? []);
        if (!b.hasSolids) await step('table.add_input', { table: table.id, input: { kind: 'solids', solids: b.picked, how: b.move ? 'move' : 'copy', levels } });
        else if (Object.keys(levels).length > 0) await step('table.input_levels', { table: table.id, at: b.build.inputs.findIndex((i) => i.kind === 'solids'), levels });
        setAt(++line);
        if (run) {
          ran = await runTableSteps(table, { runRecord, undoTo });
          setAt(++line);
        }
      }
      const words = added.messages.join(' ');
      const next = hasFlow ? 'Run works it out.' : 'Its rows come in on Inputs: + From a CSV.';
      onDone(ran && ran.tone !== 'ok' ? refused(`${words} Run was refused, so its steps are there to change: ${ran.text}`) : ok(`${words} ${ran ? ran.text : next}`));
      setTableView('table', table.id);
      openSheet(table.id, hasFlow ? 'dataflow' : 'inputs');
    } catch (e) {
      // All of it or none: a step refused takes back what went in before it.
      if (first) await undoTo(mark);
      first = null;
      setSaid(refused(plainRefusal(e instanceof Error ? e.message : String(e))));
    } finally {
      if (first) await joinRuns(mark, first);
      setLines(null);
    }
  };

  return (
    <div className="grid gap-3 lg:grid-cols-[minmax(0,1fr)_18rem]" data-slot="template-site" data-item={item.name} data-adding={lines ? 'yes' : 'no'}>
      <div className="min-w-0 space-y-2">
        {hasFlow && (
          <>
            <BlocksQuestion table={table} asked={b} why={why} done={done[0]} />
            <Question n={2} title="Which geology?" why={reads?.interrogates ? 'The seam model the blocks were cut from: it orders each column, and its grids give the coal its thickness, density and qualities.' : 'The seam model the blocks were cut from: it orders each column.'} done={done[1]} current={done[0] && !done[1]}>
              <div className="flex flex-wrap items-center gap-2">
                <span className="w-24 text-muted-foreground">Seam model</span>
                <Select className="h-7 w-64" aria-label="The seam model the blocks were cut from" value={model} onChange={(e) => setModel(e.target.value)} data-slot="template-model">
                  {(models.length === 0 || (reads && !reads.wants_model)) && <option value="">{models.length === 0 ? 'No seam model yet: build one on Design (Geology)' : "None: the template's own order"}</option>}
                  {models.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name}
                    </option>
                  ))}
                </Select>
              </div>
            </Question>
            <Question n={3} title="What are they called here?" why="Each thing the template reads, and what these blocks call it. The table keeps the template's names, so its formulas and schedule read them as they are." done={done[2]} current={done[0] && done[1] && !done[2]}>
              {reads && <Reads reads={reads} onPick={(name, from) => setAsked({ ...asked, [name]: from })} />}
            </Question>
          </>
        )}
        {!hasFlow && <p className="text-muted-foreground">It has no dataflow, so there's nothing to match: it gives the table its levels, fields and formulas, and a CSV read in after fills them by name.</p>}
      </div>
      <aside className="space-y-2 lg:self-start">
        <div className="rounded border border-border bg-card p-3" data-slot="template-what">
          <div className="mb-1 text-xs font-semibold tracking-wide text-muted-foreground uppercase">What it will add</div>
          {item.note && (
            <p className="mb-2" data-slot="template-note">
              {item.note}
            </p>
          )}
          <ul className="mb-2 space-y-0.5" data-slot="template-holds">
            {(preview?.holds ?? []).map((h) => (
              <li key={h}>{h}</li>
            ))}
          </ul>
          {lines ? (
            <ProgressLines lines={lines} at={at} />
          ) : (
            <>
              {hasFlow && (
                <Check checked={run} onChange={setRun} label="Run it once it's added" slot="template-run">
                  <span>Run it once it's added</span>
                </Check>
              )}
              <PanelButton variant="default" className="mt-1 w-full" disabled={why !== null} onClick={() => void add()} data-slot="template-go">
                Add {item.name}
              </PanelButton>
              <div className="mt-1 text-xs text-muted-foreground" data-slot="template-why">
                {why ?? `${missing.length > 0 ? `Not found on these blocks: ${missing.join(', ')}. ` : ''}One undo takes it all back.`}
              </div>
            </>
          )}
          <SaidLine said={said} slot="template-refused" />
        </div>
      </aside>
    </div>
  );
}

/** What the template reads off the blocks, a row each: its name, what gives it here, and how many blocks have it. */
function Reads({ reads, onPick }: { reads: BlockReads; onPick: (name: string, from: string) => void }) {
  const row = (r: BlockRead) => {
    const words = readWords(r, reads.blocks);
    const given = r.level ? reads.attributes : [...reads.attributes, ...reads.variables.filter((v) => !reads.attributes.includes(v))];
    return (
      <tr key={r.name} data-read={r.name} data-from={r.from ?? ''} data-missing={words.missing ? 'yes' : 'no'}>
        <td className="pr-3 whitespace-nowrap" title={readUse(r)}>
          {r.name}
        </td>
        <td className="pr-3">
          <Select className="h-6 w-40" aria-label={`What these blocks call ${r.name}`} value={r.from ?? ''} onChange={(e) => onPick(r.name, e.target.value)} data-slot="template-read">
            {!r.from && <option value="">pick one…</option>}
            {given.map((g) => (
              <option key={g} value={g}>
                {g}
              </option>
            ))}
          </Select>
        </td>
        <td className={cn('pr-3 whitespace-nowrap', words.missing ? 'text-warning' : 'text-muted-foreground')}>{words.text}</td>
        <td className="max-w-64 truncate text-muted-foreground" title={readUse(r)}>
          {readUse(r)}
        </td>
      </tr>
    );
  };
  return (
    <div className="max-h-80 overflow-auto">
      <table className="border-collapse" data-slot="template-reads">
        <thead>
          <tr className="text-muted-foreground">
            <th className="pr-3 text-left font-normal whitespace-nowrap">The template's</th>
            <th className="pr-3 text-left font-normal whitespace-nowrap">These blocks'</th>
            <th className="pr-3 text-left font-normal">Found</th>
            <th className="text-left font-normal whitespace-nowrap">Used for</th>
          </tr>
        </thead>
        <tbody>{reads.reads.map(row)}</tbody>
      </table>
    </div>
  );
}
