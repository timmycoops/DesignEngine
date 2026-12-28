/**
 * Try a fleet on the Trucks page's Fleets sheet (decision 0136, TH3): a range, a button, and what the schedule would come to
 * at five numbers of trucks held from start to finish, with what one more truck does at each. Nothing is written, so the
 * fleet stays as it's set; what came back is kept for the session, and says so once something it was worked from has changed.
 */
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { type FleetTries, type ScheduleSetupView, scheduleTryFleet } from '@/bridge';
import { PanelButton } from '@/design-system/kit';
import { cn } from 'cn';
import { cssColour } from './AnalyseView';
import { BlendCard, Box, Seconds, TD, TDN, TH, THN } from './blendKit';
import { fmt } from './format';
import { Kept } from './kept';
import { useChart } from './ScheduleResults';
import { firstSizes, fleetRows, type FleetSheet, fleetWords, setNumber, sizesBetween, standsIn, triedWords, tryButton } from './truckSums';

const tries = new Kept<FleetTries>();
/** The range typed for a scenario's fleet, kept for the session. */
const ranges = new Map<string, { from: string; to: string }>();

export function TryFleet({ view, fleet, read, colour }: { view: ScheduleSetupView; fleet: FleetSheet; read: string; colour: string }) {
  const of = `${view.id}|${fleet.name.toLowerCase()}`;
  const h = useSyncExternalStore(tries.listen, () => tries.get(of));
  const [typed, setTyped] = useState(ranges.get(of) ?? null);
  const range = typed ?? firstSizes(fleet);
  const type = (change: Partial<typeof range>) => {
    ranges.set(of, { ...range, ...change });
    setTyped({ ...range, ...change });
  };
  const asked = sizesBetween(range.from, range.to);
  const share = view.truck_share;
  const key = `${read}|${share}`;
  const busy = h?.since ?? null;
  const why = !view.ready ? 'The check has to pass before one can be tried.' : 'why' in asked ? asked.why : '';
  const old = !!h?.got && busy === null && h.key !== key;
  const go = () => 'sizes' in asked && void tries.ask(of, key, () => scheduleTryFleet(view.id, fleet.name, share, asked.sizes));
  return (
    <BlendCard slot="trucks-try" title="Try a fleet" small="what each number of trucks would do, held the whole way; nothing you've set changes">
      <div className="flex flex-col gap-3" data-slot="trucks-try-body" data-busy={busy === null ? 'no' : 'yes'} data-old={old ? 'yes' : 'no'} data-tried={(h?.got?.tries ?? []).map((t) => t.trucks).join()}>
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-muted-foreground">from</span>
          <span className="w-16">
            <Box value={range.from} label="The fewest trucks to try" onCommit={(from) => type({ from })} />
          </span>
          <span className="text-muted-foreground">to</span>
          <span className="w-16">
            <Box value={range.to} label="The most trucks to try" onCommit={(to) => type({ to })} />
          </span>
          <span className="text-muted-foreground">trucks</span>
          <PanelButton variant="default" disabled={!!why || busy !== null} onClick={go} data-slot="trucks-try-go">
            {busy === null ? tryButton(asked) : <>Trying… <Seconds since={busy} /></>}
          </PanelButton>
          <span className="min-w-60 flex-1 text-muted-foreground" data-slot="trucks-try-why">
            {why || standsIn(fleet)}
          </span>
        </div>
        {h?.refused && (
          <p className="text-destructive" data-slot="trucks-try-refused">
            {h.refused}
          </p>
        )}
        {old && (
          <p className="rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="trucks-try-old">
            Something these were worked from has changed since: try them again.
          </p>
        )}
        {h?.got && <Tried t={h.got} set={setNumber(fleet)} dim={old || busy !== null} colour={colour} />}
      </div>
    </BlendCard>
  );
}

function Tried({ t, set, dim, colour }: { t: FleetTries; set: number | null; dim: boolean; colour: string }) {
  const [rows, words] = useMemo(() => [fleetRows(t), fleetWords(t)] as const, [t]);
  const now = (n: number | null) => n !== null && n === set;
  const all = [t.no_limit, ...t.tries];
  return (
    <div className={cn('flex flex-col gap-3', dim && 'opacity-60')} data-slot="trucks-tried" data-ms={Math.round(t.ms)}>
      {words && (
        <p className="max-w-[78ch] text-sm" data-slot="trucks-try-words">
          {words}
        </p>
      )}
      <div className="flex flex-wrap items-start gap-4">
        <div className="min-w-0 overflow-x-auto" style={{ flex: '1 1 48rem' }} data-slot="trucks-try-table">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-border align-bottom">
                <th className={TH}>Trucks</th>
                {all.map((x) => (
                  <th key={x.trucks ?? 'none'} className={cn(THN, 'font-semibold text-foreground', now(x.trucks) && 'bg-primary/10')}>
                    {x.trucks === null ? 'No limit' : fmt(x.trucks)}
                    {now(x.trucks) && <div className="text-[11px] font-normal text-muted-foreground">set now</div>}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.key} className={cn('border-b border-border/60 last:border-b-0', r.strong && 'font-semibold', r.next && 'border-t border-t-foreground/40')} data-slot="trucks-try-row" data-row={r.key} data-cells={r.cells.join('|')}>
                  <td className={TD}>{r.words}</td>
                  {r.cells.map((c, k) => (
                    <td key={all[k].trucks ?? 'none'} className={cn(TDN, now(all[k].trucks) && 'bg-primary/10')}>
                      {c}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {t.no_limit.coal !== null && t.tries.length > 1 && <CoalByTrucks t={t} free={t.no_limit.coal} colour={colour} />}
      </div>
    </div>
  );
}

/** The early coal by how many trucks, under no limit's. */
function CoalByTrucks({ t, free, colour }: { t: FleetTries; free: number; colour: string }) {
  const { box, chart } = useChart();
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const el = box.current;
    const [muted, line] = [cssColour(el, '--muted-foreground', '#777'), cssColour(el, '--border', '#ddd')];
    const at = t.tries.map((x) => [x.trucks ?? 0, (x.coal ?? 0) / 1e6]);
    const ends = [at[0][0], at[at.length - 1][0]];
    chart.current.setOption(
      {
        animation: false,
        grid: { left: 44, right: 16, top: 10, bottom: 38 },
        tooltip: {
          trigger: 'axis',
          confine: true,
          formatter: (p: { value: [number, number] }[]) => {
            const x = t.tries.find((k) => k.trucks === p[0]?.value[0]);
            return x ? [`<b>${x.trucks} trucks</b>`, `${fmt((x.coal ?? 0) / 1e6, 2)} Mt, ${fmt(free / 1e6, 2)} with no limit`, `Finishes ${triedWords(x)}`].join('<br/>') : '';
          },
        },
        xAxis: { type: 'value', name: 'trucks, held steady', nameLocation: 'middle', nameGap: 22, nameTextStyle: { color: muted, fontSize: 11 }, min: ends[0], max: ends[1], minInterval: 1, axisLabel: { color: muted, fontSize: 11, hideOverlap: true }, axisLine: { lineStyle: { color: line } }, splitLine: { show: false } },
        yAxis: { type: 'value', scale: true, splitNumber: 3, axisLabel: { color: muted, fontSize: 11 }, splitLine: { lineStyle: { color: line } } },
        series: [
          { type: 'line', name: 'No limit', data: ends.map((n) => [n, free / 1e6]), symbol: 'none', lineStyle: { color: muted, width: 2, type: 'dashed' }, itemStyle: { color: muted } },
          { type: 'line', name: 'These trucks', data: at, symbol: 'circle', symbolSize: 8, lineStyle: { color: colour, width: 2.5 }, itemStyle: { color: colour } },
        ],
      },
      { notMerge: true },
    );
  }, [t, free, colour]);
  return (
    <div className="min-w-0" style={{ flex: '1 1 20rem' }}>
      <p className="mb-1 font-medium">Coal in the first {t.months === 1 ? 'month' : `${t.months} months`}, Mt</p>
      <p className="mb-1 text-muted-foreground">dashed: no limit</p>
      <div ref={box} className="h-44 w-full" role="img" aria-label="Early coal by number of trucks, against no limit; the table has the same" data-slot="trucks-try-chart" data-points={t.tries.length} />
    </div>
  );
}
