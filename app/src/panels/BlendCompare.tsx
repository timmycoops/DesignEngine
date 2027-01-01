/**
 * The Blend page's Compare sheet (decision 0135, CB5; as pictured, 27 December): what each scenario's coal makes, a column
 * a scenario with its difference from one of them under each figure, then each product by period in two of them. Only what
 * was blended is read; what sets two apart besides their digging is said. Its sums are `compareSums.ts`.
 */
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import type { BlendView, TrucksRunTotal } from '@/bridge';
import { scheduleBlend, scheduleTrucksTotal } from '@/bridge';
import { amountsAxis, escaped, inkAt, namesAxis, room, useChart } from '@/design-system/chart';
import { BarRows, Card, Choice, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { onTree, treeNow } from '@/workspace/scheduleSide';
import { Swatch, TD, TDN, TH, THN, useColours } from './blendKit';
import { type BlendColours, oneOf, productColour } from './blendSums';
import { apart, basisWords, byPeriod, type ByPeriod, type Compared, compareLead, compareRows, figure, productsApart, productsIn, unlike, unlikeKind } from './compareSums';
import type { BlendLook } from './ScheduleBlend';
import { kt } from './format';
import { Words } from './ScheduleTrucks';

interface Read {
  id: string;
  name: string;
  view: BlendView | null;
  trucks: TrucksRunTotal | null;
  /** Why it has no column, or its figures may be old. */
  why: string;
}

/** Every scenario's blend, the open one's as the page has it, read again as any scenario or table changes. */
function useBlends(id: string, name: string, blend: BlendView): Read[] | null {
  const tree = useSyncExternalStore(onTree, treeNow);
  const { summary } = useWorkspace();
  const scenarios = tree?.scenarios ?? [];
  const key = `${scenarios.map((s) => `${s.id}${s.name}`).join()}|${(summary?.objects ?? []).filter((o) => o.kind === 'table' || o.kind === 'schedule').map((o) => `${o.id}:${o.revision}`).join()}`;
  const [read, setRead] = useState<Map<string, BlendView | string> | null>(null);
  useEffect(() => {
    let live = true;
    void Promise.all(scenarios.filter((s) => s.id !== id).map(async (s): Promise<[string, BlendView | string]> => [s.id, await scheduleBlend(s.id).catch((e) => String(e))])).then((all) => live && setRead(new Map(all)));
    return () => {
      live = false;
    };
  }, [id, key]);
  // Its trucks are read beside, so a long run's don't hold its blend up.
  const [ran, setRan] = useState<Map<string, TrucksRunTotal | null>>(new Map());
  useEffect(() => {
    let live = true;
    const ids = [...new Set([id, ...scenarios.map((s) => s.id)])];
    void Promise.all(ids.map(async (s): Promise<[string, TrucksRunTotal | null]> => [s, await scheduleTrucksTotal(s).catch(() => null)])).then((all) => live && setRan(new Map(all)));
    return () => {
      live = false;
    };
  }, [id, key]);
  return useMemo(() => {
    if (!read) return null;
    // Its tree may be a moment behind a new scenario: the open one is always there.
    const all = scenarios.some((s) => s.id === id) ? scenarios : [{ id, name }, ...scenarios];
    return all.flatMap((s): Read[] => {
      const got = s.id === id ? blend : read.get(s.id);
      if (got === undefined) return [];
      const [its, trucks] = [{ id: s.id, name: s.name }, ran.get(s.id) ?? null];
      if (typeof got === 'string') return [{ ...its, view: null, trucks, why: got }];
      if (got.state.mode === 'off') return [{ ...its, view: null, trucks, why: 'its blend is off' }];
      if (!got.state.blended || !got.periods.length) return [{ ...its, view: null, trucks, why: 'not blended yet' }];
      return [{ ...its, view: got, trucks, why: got.state.changed ? `out of date: ${got.state.changed}` : '' }];
    });
  }, [read, ran, tree, id, name, blend]);
}

export function CompareSheet({ id, name, blend, look, onLook }: { id: string; name: string; blend: BlendView; look: BlendLook; onLook: (look: BlendLook) => void }) {
  const [root, colours] = useColours();
  const read = useBlends(id, name, blend);
  const all = useMemo(() => (read ?? []).flatMap((r): Compared[] => (r.view ? [{ id: r.id, name: r.name, view: r.view, trucks: r.trucks }] : [])), [read]);
  const base = Math.max(0, all.findIndex((c) => c.id === look.base));
  // Against the one picked, or the one that's open, or the next there is.
  const others = all.filter((_, k) => k !== base);
  const other = others.find((c) => c.id === look.against) ?? others.find((c) => c.id === id) ?? others[0] ?? null;
  const rows = useMemo(() => compareRows(all, base), [all, base]);
  const products = useMemo(() => (all.length ? productsIn(all, base) : []), [all, base]);
  if (!read) return <p className="text-muted-foreground">Reading each scenario's blend…</p>;
  const left = read.filter((r) => r.why);
  // That two aren't the same kind of figure is a warning; what else is different is why they are.
  const warned = others.flatMap((c) => unlikeKind(all[base], c));
  const said = others.flatMap((c) => unlike(all[base], c)).filter((w) => !warned.includes(w));
  const opens = other && compareLead(all[base], other);
  const pick = (c: Compared) => onLook({ ...look, against: c.id });
  return (
    <div ref={root} className="flex flex-col gap-3" data-slot="blend-compare" data-columns={all.length} data-base={all[base]?.name} data-against={other?.name ?? ''}>
      {(left.length > 0 || warned.length > 0) && (
        <ul className="flex flex-col gap-0.5 rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="compare-warned">
          {left.map((r) => (
            <li key={r.id}>
              {r.name}: {r.why}.{!r.view && ' It has no column.'}
            </li>
          ))}
          {warned.map((w) => (
            <li key={w}>{w}.</li>
          ))}
        </ul>
      )}
      {!other && (
        <p data-slot="compare-one">Only {all[base]?.name} is blended. Copy it on the Scenario page, change what differs and run it, and it has a column here.</p>
      )}
      {opens && (
        <p className="max-w-[82ch] text-base" data-slot="compare-opens" data-lead={opens.map((s) => s.words).join('')}>
          <Words said={opens} />
        </p>
      )}
      {said.length > 0 && (
        <p className="max-w-[82ch]" data-slot="compare-said">
          Also different: {said.join('. ')}.
        </p>
      )}
      {other && (
        <Card slot="compare-apart" title={`${other.name}'s product against ${all[base].name}`} small="kt" className="max-w-3xl">
          <BarRows slot="compare-bar" rows={productsApart(all[base], other, products).map((p) => ({ name: p.name, label: <><Swatch colour={productColour(colours, p.product)} />{p.name}</>, value: p.by, words: p.words, length: p.length, colour: productColour(colours, p.product) }))} />
        </Card>
      )}
      <div style={{ maxWidth: `${22 + all.length * 12}rem` }}>
        <Card
          slot="compare-table"
          title="Side by side"
          small={
            other && (
              <label className="flex items-center gap-2">
                under each, its difference from
                <Select value={all[base].id} onChange={(e) => onLook({ ...look, base: e.target.value })} aria-label="The scenario the others are set against" data-slot="compare-base">
                  {all.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </Select>
              </label>
            )
          }
          flush
        >
          <table className="w-full">
            <thead>
              <tr className="border-b border-border align-bottom">
                <th className={TH} />
                {all.map((c, k) => (
                  <th key={c.id} className={cn(THN, c.id === other?.id && 'bg-primary/10')} aria-label={c.name}>
                    {k === base ? (
                      <span className="font-semibold text-foreground">{c.name}</span>
                    ) : (
                      <button type="button" className="cursor-pointer font-semibold text-foreground hover:underline" aria-pressed={c.id === other?.id} onClick={() => pick(c)} title={`Draw ${c.name} by period below`} data-slot="compare-column" data-name={c.name}>
                        {c.name}
                      </button>
                    )}
                    <div className="text-xs font-normal">{basisWords(c.view)}</div>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.key} className="border-b border-border/60 align-top last:border-0" data-slot="compare-row" data-row={r.key}>
                  <td className={cn(TD, r.strong && 'font-semibold', r.under && 'pl-7 text-muted-foreground')}>
                    {r.product !== null && <Swatch colour={productColour(colours, r.product)} />}
                    {r.words}
                    {r.unit && r.unit !== 'day' && <span className="ml-1 font-normal text-muted-foreground">{r.unit}</span>}
                  </td>
                  {r.values.map((v, k) => {
                    const d = k === base ? '' : apart(r.unit, v, r.values[base]);
                    return (
                      <td key={all[k].id} className={cn(TDN, all[k].id === other?.id && 'bg-primary/10', r.strong && 'font-semibold', r.under && 'text-muted-foreground')} data-value={v ?? ''} data-apart={d}>
                        {r.said?.[k] ?? figure(r.unit, v)}
                        {all.length > 1 && <div className="h-4 text-xs font-normal text-muted-foreground">{d}</div>}
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
      </div>
      {other && (
        <>
          <div className="flex flex-wrap items-center gap-3">
            <span>
              By {oneOf(all[base].view.state.by)}, {all[base].name} (dashed) against
            </span>
            {others.length > 1 ? (
              <span data-slot="compare-against">
                <Choice value={other.id} options={others.map((c) => c.id)} labels={Object.fromEntries(others.map((c) => [c.id, c.name]))} onChange={(v) => onLook({ ...look, against: v })} label="The scenario drawn over the dashed one" />
              </span>
            ) : (
              <span className="font-semibold">{other.name}</span>
            )}
          </div>
          {all[base].view.state.by !== other.view.state.by ? (
            <p className="text-muted-foreground" data-slot="compare-no-charts">
              They're blended by different periods, so they can't be drawn over each other. Blend both by the same.
            </p>
          ) : (
            <div className="grid gap-3" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(18rem, 1fr))' }}>
              {products.map((p, k) => {
                const drawn = byPeriod(all[base].view, other.view, p);
                return (
                  drawn && (
                    <Card key={p} slot="compare-product" title={<span><Swatch colour={productColour(colours, k)} />{p}</span>} small={`kt a ${oneOf(all[base].view.state.by)}`}>
                      <ProductLines drawn={drawn} names={[all[base].name, other.name]} product={p} k={k} colours={colours} />
                    </Card>
                  )
                );
              })}
            </div>
          )}
        </>
      )}
    </div>
  );
}

function ProductLines({ drawn, names, product, k, colours }: { drawn: ByPeriod; names: [string, string]; product: string; k: number; colours: BlendColours }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const el = box.current;
    const ink = inkAt(el);
    const one = drawn.labels.length === 1;
    const lines = (name: string, data: (number | null)[], colour: string, dashed: boolean) => ({ type: 'line', name, data, showSymbol: one, symbolSize: 8, lineStyle: { color: colour, width: 2, type: dashed ? 'dashed' : 'solid' }, itemStyle: { color: colour }, z: dashed ? 2 : 3 });
    chart.current.setOption(
      {
        animation: false,
        grid: room(40),
        tooltip: {
          trigger: 'axis',
          confine: true,
          formatter: (at: { dataIndex: number }[]) => {
            const n = at[0]?.dataIndex;
            if (n === undefined) return '';
            const say = (name: string, t: number | null) => `${escaped(name)}: ${t === null ? 'not running' : kt(t)}`;
            return [`<b>${escaped(drawn.labels[n])}</b>`, say(names[0], drawn.base[n]), say(names[1], drawn.other[n])].join('<br/>');
          },
        },
        xAxis: namesAxis(ink, drawn.labels),
        yAxis: amountsAxis(ink, { min: 0, splitNumber: 3, label: { formatter: (v: number) => `${(v / 1000).toLocaleString('en-AU')}` } }),
        series: [lines(names[0], drawn.base, ink.muted, true), lines(names[1], drawn.other, productColour(colours, k), false)],
      },
      { notMerge: true },
    );
  }, [drawn, names[0], names[1], k, colours]);
  return <div ref={box} className="h-36 w-full" role="img" aria-label={`${product} by period, ${names[0]} against ${names[1]}`} data-slot="compare-chart" data-product={product} data-periods={drawn.labels.length} />;
}
