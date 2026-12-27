/**
 * Try a price on the Blend page's Prices sheet (decision 0135, "Product pricing plan" PC3): a product and a range, a button,
 * and what would be made at five prices with where the mix changes. Nothing is written, so the prices typed stay as they
 * are; what came back is kept for this session, and says so once something it was worked from has changed.
 */
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { type BlendTries, type BlendView, type ScheduleSetupView, scheduleTryPrices } from '@/bridge';
import { PanelButton, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { cssColour } from './AnalyseView';
import { alike, BlendCard, Box, escaped, Swatch, TD, TDN, TH, THN } from './blendKit';
import { type BlendColours, kt, productColour } from './blendSums';
import { noPriceWords, plainNumber, pricesFor, type PriceSheet, tonnePrice, unpriced } from './priceSums';
import { useChart } from './ScheduleResults';
import { firstRange, mixStep, mixWords, pricesBetween, standsFor, tryRows } from './trySums';

/** A scenario's own: what's typed, and what came back. */
interface Held {
  product: string | null;
  /** As typed; none, as it starts for the product picked. */
  range: { from: string; to: string } | null;
  /** When the one under way was asked for. */
  since: number | null;
  tries: BlendTries | null;
  /** What `tries` was worked from. */
  read: string;
  refused: string;
}
const NEW: Held = { product: null, range: null, since: null, tries: null, read: '', refused: '' };
const held = new Map<string, Held>();
const listeners = new Set<() => void>();
const listen = (f: () => void) => {
  listeners.add(f);
  return () => void listeners.delete(f);
};
function put(id: string, change: Partial<Held>) {
  held.set(id, { ...(held.get(id) ?? NEW), ...change });
  listeners.forEach((f) => f());
}

/** What a try is worked from, by revision: the run, the table scheduled, the blender's tables and the periods. */
function useReads(view: ScheduleSetupView, by: string): string {
  const { summary } = useWorkspace();
  const parts = new Set([view.table?.id, ...view.parts.filter((p) => ['products', 'prices', 'feed', 'plant', 'stockpiles', 'calendars', 'downtime', 'washability'].includes(p.part)).map((p) => p.id)]);
  const ran = (a: Record<string, unknown>) => a.schedule === view.name && !String(a['schedule table'] ?? '').startsWith('blend');
  const reads = (summary?.objects ?? []).filter((o) => parts.has(o.id) || o.kind === 'parameter_table' || (o.kind === 'table' && ran(o.attributes)));
  return `${by}|${reads.map((o) => `${o.id}:${o.revision}`).join()}`;
}

/** Seconds since, counted on while it's shown. */
function Seconds({ since }: { since: number }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  return <>{Math.max(0, Math.round((now - since) / 1000))} s</>;
}

export function TryPrice({ view, blend, products, sheets, colours }: { view: ScheduleSetupView; blend: BlendView | null; products: readonly string[]; sheets: readonly PriceSheet[]; colours: BlendColours }) {
  const h = useSyncExternalStore(listen, () => held.get(view.id) ?? NEW);
  const by = blend?.state.by || 'month';
  const read = useReads(view, by);
  // It starts on the last by its place, the one the others' coal goes to as its price rises.
  const product = products.find((p) => alike(p, h.product ?? '')) ?? products[products.length - 1];
  if (!product) return null;
  const its = pricesFor(sheets, product);
  const range = h.range ?? firstRange(its);
  const missing = unpriced(sheets, products.filter((p) => p !== product));
  const asked = pricesBetween(range.from, range.to);
  const why = missing.length ? `${noPriceWords(missing)}: each needs one before another's can be tried.` : 'why' in asked ? asked.why : '';
  const go = async () => {
    if ('why' in asked) return;
    const since = Date.now();
    put(view.id, { since, refused: '' });
    try {
      const tries = await scheduleTryPrices(view.id, by, product, asked.prices);
      put(view.id, { since: null, tries, read });
    } catch (e) {
      put(view.id, { since: null, tries: null, refused: String(e) });
    }
  };
  const t = h.tries;
  const old = t !== null && h.read !== read;
  const instead = standsFor(its);
  return (
    <BlendCard slot="blend-try" title="Try a price" small="what would be made at five prices, by price; nothing you've typed changes">
      <div className="flex flex-col gap-3" data-slot="blend-try-body" data-busy={h.since === null ? 'no' : 'yes'} data-old={old ? 'yes' : 'no'} data-tried={t ? t.tries.map((x) => x.price).join() : ''}>
        <div className="flex flex-wrap items-center gap-2">
          <Select className="h-6" value={product} onChange={({ target: { value } }) => put(view.id, { product: value, range: null })} aria-label="The product to try prices of" data-slot="blend-try-product">
            {products.map((p) => (
              <option key={p} value={p}>
                {p}
              </option>
            ))}
          </Select>
          <span className="text-muted-foreground">from $</span>
          <span className="w-20">
            <Box value={range.from} label="The lowest price to try" onCommit={(w) => put(view.id, { range: { ...range, from: plainNumber(w) } })} />
          </span>
          <span className="text-muted-foreground">to $</span>
          <span className="w-20">
            <Box value={range.to} label="The highest price to try" onCommit={(w) => put(view.id, { range: { ...range, to: plainNumber(w) } })} />
          </span>
          <PanelButton variant="default" disabled={!!why || h.since !== null} onClick={() => void go()} data-slot="blend-try-go">
            {h.since === null ? 'Try five prices' : <>Trying… <Seconds since={h.since} /></>}
          </PanelButton>
          <span className="min-w-60 flex-1 text-muted-foreground" data-slot="blend-try-why">
            {why || instead}
          </span>
        </div>
        {h.refused && (
          <p className="rounded-md border border-destructive/50 px-3 py-2 text-destructive" data-slot="blend-try-refused">
            {h.refused}
          </p>
        )}
        {old && (
          <p className="rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-try-old">
            Something these were worked from has changed since: try them again.
          </p>
        )}
        {t && <Tried t={t} old={old} products={products} colours={colours} />}
      </div>
    </BlendCard>
  );
}

function Tried({ t, old, products, colours }: { t: BlendTries; old: boolean; products: readonly string[]; colours: BlendColours }) {
  const [rows, step, words] = useMemo(() => [tryRows(t), mixStep(t), mixWords(t)] as const, [t]);
  // Its colour is by its place on the page, which may have changed since.
  const colour = (k: number) => {
    const at = products.findIndex((p) => alike(p, t.products[k]));
    return productColour(colours, at < 0 ? k : at);
  };
  return (
    <div className={cn('flex flex-col gap-3', old && 'opacity-60')} data-slot="blend-tried" data-ms={Math.round(t.ms)}>
      <p className="max-w-[78ch] text-sm" data-slot="blend-try-words">
        {words}
      </p>
      <div className="grid items-start gap-4" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(min(100%, 26rem), 1fr))' }}>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-border">
                <th className={TH}>{t.products[t.product]} at</th>
                {t.tries.map((x, k) => (
                  <th key={x.price} className={cn(THN, 'font-semibold text-foreground', step !== null && (k === step || k === step + 1) && 'bg-primary/10')}>
                    {tonnePrice(x.price)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.key} className={cn('border-b border-border/60 last:border-b-0', r.strong && 'border-t border-t-foreground/40 font-semibold')} data-slot="blend-try-row" data-row={r.key} data-cells={r.cells.join('|')}>
                  <td className={TD}>
                    {r.product !== null && <Swatch colour={colour(r.product)} />}
                    {r.words}
                  </td>
                  {r.cells.map((c, k) => (
                    <td key={t.tries[k].price} className={cn(TDN, step !== null && (k === step || k === step + 1) && 'bg-primary/10')}>
                      {c}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <TryLines t={t} colour={colour} />
      </div>
    </div>
  );
}

/** Each product's tonnes against the price, in the table's colours. */
function TryLines({ t, colour }: { t: BlendTries; colour: (k: number) => string }) {
  const { box, chart } = useChart();
  const colours = t.products.map((_, k) => colour(k));
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const el = box.current;
    const muted = cssColour(el, '--muted-foreground', '#777');
    const line = cssColour(el, '--border', '#ddd');
    const made = (n: number, k: number) => (t.tries[n].rank_kept ? t.tries[n].by_rank : t.tries[n].by_price).made[k];
    chart.current.setOption(
      {
        animation: false,
        grid: { left: 44, right: 24, top: 24, bottom: 24 },
        title: { text: 'kt over the run', left: 0, top: 0, textStyle: { color: muted, fontSize: 11, fontWeight: 'normal' } },
        tooltip: {
          trigger: 'axis',
          confine: true,
          formatter: (at: { dataIndex: number }[]) => {
            const n = at[0]?.dataIndex;
            return n === undefined ? '' : [`<b>${tonnePrice(t.tries[n].price)} a tonne</b>`, ...t.products.map((p, k) => `${escaped(p)}: ${kt(made(n, k))}`)].join('<br/>');
          },
        },
        xAxis: { type: 'category', boundaryGap: false, data: t.tries.map((x) => tonnePrice(x.price)), axisTick: { show: false }, axisLine: { lineStyle: { color: line } }, axisLabel: { color: muted, fontSize: 11 } },
        yAxis: { type: 'value', min: 0, splitNumber: 3, axisLabel: { color: muted, fontSize: 11, formatter: (v: number) => (v / 1000).toLocaleString('en-AU') }, splitLine: { lineStyle: { color: line } } },
        series: t.products.map((p, k) => ({ type: 'line', name: p, data: t.tries.map((_, n) => made(n, k)), symbol: 'circle', symbolSize: 8, lineStyle: { color: colours[k], width: 2 }, itemStyle: { color: colours[k] } })),
      },
      { notMerge: true },
    );
  }, [t, colours.join()]);
  return <div ref={box} className="h-48 w-full" role="img" aria-label="Each product's tonnes at each price; the table has the same" data-slot="blend-try-chart" />;
}
