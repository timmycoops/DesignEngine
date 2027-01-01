import { Check as Tick } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { type BuildView, objectsAttributes, tableBuildView } from '@/bridge';
import { Disclosure, FilterInput, Select } from '@/design-system/kit';
import { cn } from 'cn';
import type { Attributes, When } from '../filters';
import { useWorkspace } from '@/workspace/context';
import { numbered } from './format';
import { blocksFitting } from './newCase';
import { blocksOf, solidsLayer, stripWords } from './templateAsk';

/**
 * What every template on Use a template… asks the same way (decisions 0117, 0160): which blocks, each question's box, and
 * the lines ticked off while it's added.
 */

/** The blocks a template is to work out: the table's own solids where it has them, else some of a design layer's. */
export function useBlocksAsked(table: { id: string; name: string }) {
  const { summary } = useWorkspace();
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
  return { build, hasSolids, ownLayer, layers, layer, setLayer, someOnly, setSomeOnly, when, setWhen, move, setMove, attributes, picked, blocks };
}

/** Which blocks? Every template asks it first, and it's answered already where the table has its solids. */
export function BlocksQuestion({ table, asked, why, done }: { table: { name: string }; asked: ReturnType<typeof useBlocksAsked>; why: string | null; done: boolean }) {
  const { summary } = useWorkspace();
  const { hasSolids, ownLayer, layers, layer, setLayer, someOnly, setSomeOnly, when, setWhen, move, setMove, attributes, blocks } = asked;
  return (
    <Question n={1} title="Which blocks?" why="The block solids to work out, as cut on Design." done={done} current={!done}>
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
  );
}

/** One of the questions: its number, lit while it's the one to answer and ticked once answered. */
export function Question({ n, title, why, done, current, children }: { n: number; title: string; why: string; done: boolean; current: boolean; children: React.ReactNode }) {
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

export function Fact({ children }: { children: React.ReactNode }) {
  return <span className="rounded bg-muted px-1.5 py-0.5 tabular-nums">{children}</span>;
}

/** The lines ticked off as a template is added. */
export function ProgressLines({ lines, at }: { lines: string[]; at: number }) {
  return (
    <ul className="space-y-1" data-slot="template-progress">
      {lines.map((l, i) => (
        <li key={l} className={cn('flex items-center gap-1.5', i < at ? 'text-foreground' : 'text-muted-foreground')} data-done={i < at ? 'yes' : 'no'}>
          <span className={cn('grid size-3.5 place-items-center rounded-full border', i < at ? 'border-ok bg-ok text-primary-foreground' : i === at ? 'border-primary' : 'border-input')}>{i < at && <Tick className="size-2.5" />}</span>
          {l}
        </li>
      ))}
    </ul>
  );
}
