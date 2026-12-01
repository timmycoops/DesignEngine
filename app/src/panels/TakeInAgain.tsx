import { useEffect, useState } from 'react';
import { objectsAttributes, type TakeInChanges, takeInChanges, type TakenFrom, tableSetupView } from '@/bridge';
import { Check, Disclosure, FilterInput, ok, PanelButton, refused, type Said, SaidLine, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { type Attributes, type When, whenText } from '../filters';
import { coalOf } from './newCase';
import { defaultTicks, differing, GROUPS, type Group, groupTicked, takenSolids, takeParams, tickKey, volumeChange, volumeWords } from './takeAgain';

/**
 * Take in again (decision 0114, workstream 4b), on the table's bar: the table's own solids set beside the design as it is
 * now, by block name, in five groups with volumes, each block ticked to take as the design has it. Nothing changes until
 * Take them in, one undo; then the coal it took is interrogated with a seam model, ticked by default as New table does,
 * and the table is out of date until it runs. A table that still follows a design layer takes its blocks in first.
 */
export function TakeInAgain({ table, onDone }: { table: { id: string; name: string }; onDone: (s: Said) => void }) {
  const { summary, runRecord } = useWorkspace();
  const objects = summary?.objects ?? [];
  const layers = summary?.layers ?? [];
  const models = objects.filter((o) => o.kind === 'seam_model');
  const changedKey = objects.map((o) => `${o.id}:${o.revision}`).join(',');
  // Other layers or words in place of those it took its solids in by (decision 1); null for those.
  const [asked, setAsked] = useState<{ layers: string[]; filter: When } | null>(null);
  const askedKey = asked ? `${asked.layers.join(',')}|${whenText(asked.filter)}` : '';
  const [look, setLook] = useState<{ changes: TakeInChanges; from: TakenFrom | null } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ticked, setTicked] = useState<Set<string>>(new Set());
  const [opened, setOpened] = useState<Set<Group>>(new Set());
  const [interrogate, setInterrogate] = useState(true);
  const [model, setModel] = useState('');
  const [own, setOwn] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    void takeInChanges(table.id, asked)
      .then((l) => {
        if (!live) return;
        setLook(l);
        setError(null);
        setTicked(defaultTicks(l.changes));
        // A short group opens on its blocks; a long one folds to its count.
        setOpened(new Set(GROUPS.filter((g) => l.changes[g.key].length > 0 && l.changes[g.key].length <= 12).map((g) => g.key)));
      })
      .catch((e) => live && (setLook(null), setError(String(e))));
    return () => {
      live = false;
    };
  }, [table.id, changedKey, askedKey]);
  // Interrogate with the table's own seam model unless another is picked (decision 7).
  useEffect(() => {
    let live = true;
    void tableSetupView(table.id)
      .then((v) => live && (setOwn(v.setup.own_layer ?? null), setModel((m) => m || v.model?.id || models[0]?.id || '')))
      .catch(() => live && setModel((m) => m || models[0]?.id || ''));
    return () => {
      live = false;
    };
  }, [table.id]);

  const c = look?.changes;
  const solidLayers = layers.filter((l) => l.id !== own && objects.some((o) => o.layer === l.id && o.kind === 'solid'));
  const fromLayer = asked?.layers[0] ?? layers.find((l) => c?.layers[0] === l.name)?.id ?? '';
  const toggle = (key: string, on: boolean) => setTicked((t) => (on ? new Set([...t, key]) : new Set([...t].filter((k) => k !== key))));
  const toggleGroup = (g: Group, on: boolean) =>
    setTicked((t) => {
      const next = new Set(t);
      for (const i of c?.[g] ?? []) {
        if (on) next.add(tickKey(g, i.name));
        else next.delete(tickKey(g, i.name));
      }
      return next;
    });
  const params = c ? takeParams(c, ticked) : { add: [], replace: [], remove: [] };
  const count = params.add.length + params.replace.length + params.remove.length;
  const total = c ? GROUPS.reduce((v, g) => v + groupTicked(c, g.key, ticked).volume, 0) : 0;

  const take = async () => {
    if (!c) return;
    setBusy(true);
    try {
      const reply = await runRecord('table.take_in_again', { table: table.id, ...params, ...(look?.from ? { from: look.from } : {}) });
      if (reply.error || !reply.record) throw new Error(reply.error ?? 'nothing taken in');
      const said = reply.record.messages.join(' ');
      // Its coal interrogated, as New table does: the blocks it copied in, moved in or replaced.
      const taken = takenSolids(reply.record.outputs, table.id);
      let interrogated = '';
      if (interrogate && model && taken.length > 0) {
        const coal = coalOf(taken, (await objectsAttributes(taken)) as Attributes[]);
        if (coal.length > 0) {
          const r = await runRecord('solid.interrogate', { solids: coal, model });
          if (r.error) throw new Error(`${said}. Taken in, but Interrogate refused: ${r.error}`);
          interrogated = ` ${coal.length} coal block${coal.length === 1 ? '' : 's'} interrogated with ${models.find((m) => m.id === model)?.name ?? 'the seam model'}.`;
        }
      }
      onDone(ok(`${said}.${interrogated}`));
    } catch (e) {
      onDone(refused(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusy(false);
    }
  };

  if (error) {
    return (
      <div className="mx-2 mb-1.5 rounded border border-border p-1.5" data-slot="take-again-form" data-state="refused">
        <div className="text-destructive" data-slot="take-again-error">
          {error.replace(/^Error: /, '')}
        </div>
        {error.includes('follows a design layer') && <TakeBlocksIn table={table} onDone={onDone} />}
      </div>
    );
  }
  if (!c) return <div className="mx-2 mb-1.5 text-muted-foreground">Setting the design beside {table.name}…</div>;
  const words = whenText(c.filter);
  return (
    <div className="mx-2 mb-1.5 space-y-1 rounded border border-border p-1.5" data-slot="take-again-form" data-same={c.same} data-differ={differing(c)} {...Object.fromEntries(GROUPS.map((g) => [`data-${g.key}`, c[g.key].length]))}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-muted-foreground">{table.name}'s solids set beside</span>
        <Select
          className="h-6 w-44"
          aria-label="The design layer to set beside"
          value={fromLayer}
          onChange={(e) => setAsked({ layers: [e.target.value], filter: asked?.filter ?? c.filter })}
          title="The layer it took its solids in from; another to set beside in its place"
        >
          {!fromLayer && <option value="">{c.layers.join(', ') || 'no layer'}</option>}
          {solidLayers.map((l) => (
            <option key={l.id} value={l.id}>
              {l.name}
            </option>
          ))}
        </Select>
        <FilterInput className="w-52" rows={[]} value={asked?.filter ?? c.filter} onChange={(f) => setAsked({ layers: asked?.layers ?? (fromLayer ? [fromLayer] : []), filter: f })} label="The blocks it takes there: the words it took them in by" />
        {asked && (
          <button type="button" className="text-muted-foreground hover:underline" onClick={() => setAsked(null)} data-slot="take-again-as-before">
            as taken in
          </button>
        )}
        {c.moved && <span className="text-muted-foreground">Moved in: what it takes leaves the design</span>}
      </div>
      {differing(c) === 0 ? (
        <div className="text-ok" data-slot="take-again-same">
          All {c.same} the same as the design{words ? ` where ${words}` : ''}: nothing to take in.
        </div>
      ) : (
        <>
          <div className="text-muted-foreground" data-slot="take-again-same">
            {c.same} the same as the design.
          </div>
          {GROUPS.filter((g) => c[g.key].length > 0).map((g) => {
            const items = c[g.key];
            const t = groupTicked(c, g.key, ticked);
            const all = t.count === items.length;
            const open = opened.has(g.key);
            return (
              <div key={g.key} data-slot="take-again-group" data-group={g.key} data-count={items.length} data-ticked={t.count}>
                <div className="flex items-center gap-1.5" title={g.line}>
                  <Check checked={all ? true : t.count === 0 ? false : 'indeterminate'} onChange={(on) => toggleGroup(g.key, on)} label={`Take every block ${g.label.toLowerCase()}`} />
                  <Disclosure open={open} onToggle={() => setOpened((o) => (o.has(g.key) ? new Set([...o].filter((k) => k !== g.key)) : new Set([...o, g.key])))}>
                    <span className="font-medium text-foreground">{g.label}</span> {items.length}
                  </Disclosure>
                  <span className="text-muted-foreground tabular-nums">
                    {t.count > 0 ? `${t.count} ticked, ${volumeWords(t.volume)}` : 'kept as the table has them'}
                  </span>
                </div>
                {open && (
                  <ul className={cn('ml-5', items.length > 8 && 'max-h-48 overflow-y-auto')}>
                    {items.map((i) => {
                      const key = tickKey(g.key, i.name);
                      return (
                        <li key={key} className="flex items-center gap-1.5 tabular-nums" data-slot="take-again-block" data-name={i.name}>
                          <Check checked={ticked.has(key)} onChange={(on) => toggle(key, on)} label={`Take ${i.name} as the design has it`} />
                          <span className="w-40 truncate" title={i.name}>
                            {i.name}
                          </span>
                          <span className={cn('w-28 text-right', volumeChange(i) < 0 ? 'text-destructive' : volumeChange(i) > 0 ? 'text-ok' : 'text-muted-foreground')}>{volumeWords(volumeChange(i))}</span>
                        </li>
                      );
                    })}
                  </ul>
                )}
              </div>
            );
          })}
        </>
      )}
      {c.twice.length > 0 && (
        <div className="text-warning" data-slot="take-again-twice">
          Named twice in the design, the first taken: {c.twice.slice(0, 8).join(', ')}
          {c.twice.length > 8 ? ` and ${c.twice.length - 8} more` : ''}
        </div>
      )}
      {differing(c) > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          <label className="flex items-center gap-1" title="Each coal block it takes has its seam grids averaged over it and written onto it, matched by its seam name (Interrogate)">
            <Check checked={interrogate} onChange={setInterrogate} label="Interrogate the coal it takes" />
            Interrogate with
          </label>
          <Select className="h-6 w-40" aria-label="The seam model to interrogate with" value={model} onChange={(e) => setModel(e.target.value)} disabled={!interrogate}>
            {models.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name}
              </option>
            ))}
          </Select>
          <PanelButton row variant="default" disabled={busy || count === 0} onClick={() => void take()} data-slot="take-again-take" title="One undo; the table is out of date until it runs">
            {busy ? 'Taking in…' : `Take ${count} in`}
          </PanelButton>
          <span className="text-muted-foreground tabular-nums">{volumeWords(total)} on the table</span>
        </div>
      )}
    </div>
  );
}

/**
 * Take its blocks in (decision 0114, point 6): a table made before 0110 follows a design layer, so a redesign changes it;
 * this copies the blocks its setup picks onto a layer of its own once, sharing their meshes, and the table reads that
 * layer alone from then on. Its numbers stay the same at its next run.
 */
export function TakeBlocksIn({ table, onDone }: { table: { id: string; name: string }; onDone: (s: Said) => void }) {
  const { runRecord } = useWorkspace();
  const [busy, setBusy] = useState(false);
  const take = async () => {
    setBusy(true);
    try {
      const reply = await runRecord('table.take_blocks_in', { table: table.id });
      onDone(reply.error || !reply.record ? refused(reply.error ?? 'nothing taken in') : ok(`${reply.record.messages.join(' ')}.`));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="flex flex-wrap items-center gap-2" data-slot="take-blocks-in">
      <span className="text-muted-foreground">{table.name} follows a design layer, so cutting the design again changes it at its next run.</span>
      <PanelButton row variant="default" disabled={busy} onClick={() => void take()} data-slot="take-blocks-in-take" title={`Its blocks copied onto ${table.name} solids, sharing their meshes: the only solids it reads from then on`}>
        {busy ? 'Taking its blocks in…' : 'Take its blocks in'}
      </PanelButton>
    </div>
  );
}

/** What Take its blocks in said, for a caller that shows it its own way. */
export function TakeBlocksInSaid({ table }: { table: { id: string; name: string } }) {
  const [said, setSaid] = useState<Said | null>(null);
  return (
    <>
      <TakeBlocksIn table={table} onDone={setSaid} />
      <SaidLine said={said} oneLine slot="take-blocks-in-said" />
    </>
  );
}
