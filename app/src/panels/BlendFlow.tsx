/**
 * The Blend page's Flow sheet (decision 0135, CB5; as pictured, 27 December): the coal from the pit to the trains over a
 * period or the run, a ribbon as wide as its tonnes, and a picked box's figures beside it. The period is the one the Result
 * sheet is on. Its sums are `flowSums.ts`.
 */
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { BlendView } from '@/bridge';
import { Choice, PanelButton } from '@/design-system/kit';
import { cn } from 'cn';
import { BlendCard, Swatch, useColours } from './blendKit';
import { type BlendColours, COLOURS_DARK, leadView, oneOf, productColour } from './blendSums';
import { BOX, boxWords, drawFlow, factsOf, type Flow, type FlowBox, flowOf, type FlowSize, heldWords, sizeOf } from './flowSums';
import { leadWords } from './runSums';
import type { BlendLook } from './ScheduleBlend';
import { kt, periodWords } from './format';

const WHAT = ['one', 'whole'] as const;
/** The least it's drawn across: narrower and its names run into each other, so it's scrolled. */
const LEAST = 620;

export function FlowSheet({ blend: whole, look, onLook }: { blend: BlendView; look: BlendLook; onLook: (look: BlendLook) => void }) {
  // The answer that counts: with nothing planned, the best of its table's plant.
  const blend = useMemo(() => leadView(whole), [whole]);
  const [root, colours] = useColours();
  const by = blend.state.by;
  const last = blend.periods.length - 1;
  const found = look.period === null ? -1 : blend.periods.findIndex((p) => p.label === look.period);
  const at = found < 0 ? null : found;
  // The period gone back to from the whole run.
  const was = useRef(0);
  if (at !== null) was.current = at;
  const go = (k: number | null) => onLook({ ...look, period: k === null ? null : (blend.periods[Math.max(0, Math.min(last, k))]?.label ?? null) });
  const flow = useMemo(() => flowOf(blend, at), [blend, at]);
  // Every period at one scale, so the ribbons thin and swell as the periods go by; the run at its own.
  const each = useMemo(() => sizeOf(blend.periods.map((_, k) => flowOf(blend, k))), [blend]);
  const box = flow.boxes.find((b) => b.id === look.box) ?? flow.boxes.find((b) => b.kind === 'plant') ?? null;
  const facts = useMemo(() => (box ? factsOf(blend, at, box) : []), [blend, at, box]);
  const where = at === null ? 'the whole run' : periodWords(blend.periods[at].label);
  const said = at === null ? (blend.rated ? leadWords(blend) : '') : heldWords(blend, at);
  return (
    <div ref={root} className="flex flex-col gap-3" data-slot="blend-flow" data-at={at === null ? 'whole' : blend.periods[at].label} data-boxes={flow.boxes.length} data-links={flow.links.length}>
      <div className="flex flex-wrap items-center gap-3">
        <span data-slot="flow-what">
          <Choice value={at === null ? 'whole' : 'one'} options={WHAT} labels={{ one: `One ${oneOf(by)}`, whole: 'Whole run' }} onChange={(w) => go(w === 'whole' ? null : was.current)} label="One period, or all of them together" />
        </span>
        {at !== null && (
          <>
            <span className="flex items-center gap-1">
              <PanelButton row disabled={at === 0} onClick={() => go(at - 1)} aria-label="The period before" data-slot="flow-before">
                <ChevronLeft className="size-3" />
              </PanelButton>
              <PanelButton row disabled={at === last} onClick={() => go(at + 1)} aria-label="The next period" data-slot="flow-after">
                <ChevronRight className="size-3" />
              </PanelButton>
            </span>
            <span className="w-20 text-sm font-bold">{where}</span>
            {last > 0 && <input type="range" className="min-w-40 flex-1" min={0} max={last} step={1} value={at} onChange={(e) => go(Number(e.target.value))} aria-label={`The ${oneOf(by)} on show`} aria-valuetext={where} data-slot="flow-slider" />}
          </>
        )}
      </div>
      {said && (
        <p className="max-w-[78ch] text-base" data-slot="flow-lead">
          {said}
        </p>
      )}
      <div className="flex flex-wrap items-start gap-3">
        <div className="min-w-[min(100%,34rem)] flex-[3]">
          <BlendCard slot="flow-drawn" title={blend.rated ? 'Pit to trains' : 'Pit to product'} small="width is tonnes; pick a box for its figures" flush>
            <Drawn blend={blend} at={at} flow={flow} size={at === null ? sizeOf([flow]) : each} picked={box?.id ?? null} onPick={(id) => onLook({ ...look, box: id })} colours={colours} />
          </BlendCard>
        </div>
        {box && (
          <div className="min-w-64 flex-1">
            <BlendCard slot="flow-box" title={box.name} small={where}>
              <dl className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-3 gap-y-1" data-slot="flow-facts" data-box={box.id}>
                {facts.map((f, n) => (
                  <div key={`${f.words}${n}`} className="contents">
                    <dt className="text-muted-foreground">
                      {f.product !== undefined && <Swatch colour={productColour(colours, f.product)} />}
                      {f.words}
                    </dt>
                    <dd className={cn('text-right tabular-nums', f.over && 'font-semibold text-warning')}>{f.value}</dd>
                  </div>
                ))}
              </dl>
            </BlendCard>
          </div>
        )}
      </div>
    </div>
  );
}

/** Coal before it's washed, and the plant and the trains. */
const inks = (colours: BlendColours) => (colours === COLOURS_DARK ? { coal: '#9da8b5', rejects: '#66717f' } : { coal: '#5b6673', rejects: '#aab1bb' });

function Drawn({ blend, at, flow, size, picked, onPick, colours }: { blend: BlendView; at: number | null; flow: Flow; size: FlowSize; picked: string | null; onPick: (id: string) => void; colours: BlendColours }) {
  const outer = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(LEAST);
  useEffect(() => {
    if (!outer.current) return;
    const seen = new ResizeObserver(([e]) => setWidth(Math.max(LEAST, Math.floor(e.contentRect.width))));
    seen.observe(outer.current);
    return () => seen.disconnect();
  }, []);
  const drawn = useMemo(() => drawFlow(flow, width, size), [flow, width, size.tonnes, size.boxes]);
  const ink = inks(colours);
  const names = new Map(flow.boxes.map((b) => [b.id, b.name]));
  const fill = (b: FlowBox) => (b.product !== null ? productColour(colours, b.product) : b.kind === 'rejects' ? ink.rejects : b.kind === 'plant' || b.kind === 'trains' ? 'var(--foreground)' : ink.coal);
  return (
    <div ref={outer} className="w-full" data-slot="flow-room">
      <svg width={drawn.width} height={drawn.height} role="group" aria-label={`Coal from the pit to ${blend.rated ? 'the trains' : 'product'}, ${at === null ? 'the whole run' : periodWords(blend.periods[at].label)}`} className="block select-none" data-slot="flow-chart">
        {flow.stages.map((s, k) => (
          <text key={s} x={drawn.stages[k]} y={20} textAnchor="middle" className="fill-muted-foreground text-xs">
            {s}
          </text>
        ))}
        {drawn.links.map((l) => (
          <path key={`${l.from}|${l.to}`} d={l.path} fill={l.product !== null ? productColour(colours, l.product) : l.to === 'rejects' ? ink.rejects : ink.coal} className="opacity-35 hover:opacity-60" data-slot="flow-link" data-from={l.from} data-to={l.to} data-tonnes={l.tonnes} data-wide={l.wide}>
            <title>{`${names.get(l.from)} to ${names.get(l.to)}: ${kt(l.tonnes)}`}</title>
          </path>
        ))}
        {drawn.boxes.map((b) => {
          const words = boxWords(b, flow);
          const left = b.stage === 0;
          const x = left ? b.x - 6 : b.x + BOX + 6;
          const y = b.y + b.high / 2;
          const on = b.id === picked;
          return (
            <g
              key={b.id}
              role="button"
              tabIndex={0}
              aria-pressed={on}
              aria-label={`${b.name}, ${words}`}
              onClick={() => onPick(b.id)}
              onKeyDown={(e) => {
                if (e.key !== 'Enter' && e.key !== ' ') return;
                e.preventDefault();
                onPick(b.id);
              }}
              className="group cursor-pointer outline-none"
              data-slot="flow-node"
              data-box={b.id}
              data-tonnes={b.tonnes}
              data-left={b.left ?? undefined}
              data-high={b.high}
            >
              <title>{b.members.length > 1 ? `${b.members.join(', ')}: ${words}` : `${b.name}: ${words}`}</title>
              {/* Room to click a thin box, and its words. */}
              <rect x={left ? b.x - 90 : b.x} y={Math.min(b.y, y - 15)} width={BOX + 90} height={Math.max(b.high, 30)} fill="transparent" />
              <rect x={b.x} y={b.y} width={BOX} height={b.high} rx={2} fill={fill(b)} className={cn('group-focus-visible:stroke-ring group-focus-visible:stroke-[3]', on && 'stroke-primary stroke-[3]')} />
              <text x={x} y={y - 2} textAnchor={left ? 'end' : 'start'} className={cn('fill-foreground stroke-background text-xs font-semibold', on && 'underline')} strokeWidth={4} paintOrder="stroke">
                {b.name.length > 18 ? `${b.name.slice(0, 17)}…` : b.name}
              </text>
              <text x={x} y={y + 12} textAnchor={left ? 'end' : 'start'} className="fill-muted-foreground stroke-background text-xs tabular-nums" strokeWidth={4} paintOrder="stroke">
                {words}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}
