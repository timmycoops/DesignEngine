/**
 * The Hauls page's Against the best (decision 0139, DH6): the truck hours the last run's hauls took beside the least its own loads
 * could have taken, by month and, where it's short enough, over the whole run at once; and the waste that would go elsewhere.
 * Worked out on a press, as a large mine takes a while, and kept till the scenario is run again.
 */
import { useState, useSyncExternalStore } from 'react';
import { type HaulsBestView, scheduleHaulsBest, type ScheduleSetupView } from '@/bridge';
import { Choice, PanelButton } from '@/design-system/kit';
import { cn } from 'cn';
import { BlendCard, Seconds, TD, TDN, TH, THN } from './blendKit';
import { fmt } from './format';
import { type BestOver, bestLead, bestMonths, moveWords, overs, tooMany } from './haulSums';
import { Words } from './ScheduleTrucks';

interface Kept {
  /** The scenario and which of its runs it's of. */
  of: string;
  since: number;
  view: HaulsBestView | null;
  error: string | null;
}
let kept: Kept | null = null;
const listeners = new Set<() => void>();
const keep = (next: Kept | null) => {
  kept = next;
  for (const f of listeners) f();
};
const onKept = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};

const OVER: Record<BestOver, string> = { whole: 'The whole run', months: 'Each month alone' };

export function AgainstTheBest({ view, old }: { view: ScheduleSetupView; old: boolean }) {
  const now = useSyncExternalStore(onKept, () => kept);
  const [picked, setPicked] = useState<BestOver>('whole');
  const of = `${view.id} ${view.logged}`;
  const mine = now?.of === of ? now : null;
  const working = !!mine && !mine.view && !mine.error;
  const work = () => {
    const ask: Kept = { of, since: Date.now(), view: null, error: null };
    keep(ask);
    const done = (next: Partial<Kept>) => kept === ask && keep({ ...ask, ...next });
    scheduleHaulsBest(view.id).then((v) => done({ view: v }), (e) => done({ error: String(e) }));
  };
  const best = mine?.view ?? null;
  const over = best && overs(best).includes(picked) ? picked : 'months';
  const shared = best && (over === 'whole' ? best.whole : best.months);
  return (
    <div className={cn('flex flex-col gap-3', old && best && 'opacity-60')} data-slot="hauls-best" data-state={working ? 'working' : best ? 'done' : 'none'} data-over={best ? over : ''} data-cells={shared ? [shared.hours, shared.least, shared.floor].join('|') : ''}>
      <div className="flex flex-wrap items-center gap-3">
        <span className="max-w-[82ch] min-w-60 flex-1">
          A run sends each load on its own, by its line's pick. This shares them all out again, each by its own digger at its own hour among the dumps open to it then, for the fewest truck hours there could be.
        </span>
        <PanelButton variant={best ? 'outline' : 'default'} disabled={old || working} onClick={work} title={old ? 'Run it again first' : 'On a large mine it takes half a minute or so'} data-slot="hauls-best-work">
          {working ? (
            <>
              Working it out… <Seconds since={mine.since} />
            </>
          ) : best ? (
            'Work it out again'
          ) : (
            'Work out the best'
          )}
        </PanelButton>
      </div>
      {mine?.error && <p className="text-destructive">{mine.error}</p>}
      {best && shared && (
        <>
          {best.whole && (
            <span className="self-start">
              <Choice value={over} options={overs(best)} labels={OVER} onChange={setPicked} label="Every load of the run shared at once, or each month's among themselves" />
            </span>
          )}
          <p className="max-w-[82ch] text-base" data-slot="hauls-best-lead">
            <Words said={bestLead(shared, over)} />
          </p>
          {!best.whole && <p className="max-w-[82ch] text-muted-foreground">{tooMany(best)}</p>}
          {shared.moves.length > 0 && (
            <BlendCard slot="hauls-best-moves" title="What the best sends elsewhere" small={shared.more ? `the ${fmt(shared.moves.length)} that count most, of ${fmt(shared.moves.length + shared.more)}` : undefined} flush>
              <div className="max-h-80 overflow-auto">
                <table className="w-full max-w-[52rem] text-xs">
                  <thead>
                    <tr className="border-b border-border">
                      {['Waste from', 'The run took it to', 'The best takes it to'].map((w) => (
                        <th key={w} className={TH}>
                          {w}
                        </th>
                      ))}
                      {['BCM', 'Truck hours'].map((w) => (
                        <th key={w} className={THN}>
                          {w}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {shared.moves.map((m) => {
                      const said = moveWords(m);
                      return (
                        <tr key={`${m.place}|${m.from}|${m.to}`} className="border-b border-border/60 last:border-b-0" data-slot="hauls-best-move" data-cells={[m.place, m.from, m.to, m.bcm, m.saved].join('|')}>
                          <td className={TD}>{m.place}</td>
                          <td className={TD}>{m.from}</td>
                          <td className={TD}>{said.to}</td>
                          <td className={TDN}>{fmt(m.bcm)}</td>
                          <td className={TDN}>{said.hours}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </BlendCard>
          )}
          {over === 'months' && (
            <BlendCard slot="hauls-best-months" title="By month" flush>
              <div className="max-h-80 overflow-auto">
                <table className="w-full max-w-[44rem] text-xs">
                  <thead>
                    <tr className="border-b border-border">
                      <th className={TH}>Month</th>
                      {['Truck hours', 'The fewest', 'Fewer', 'Fewer, %'].map((w) => (
                        <th key={w} className={THN}>
                          {w}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {bestMonths(best).map((r) => (
                      <tr key={r.label} className="border-b border-border/60 last:border-b-0" data-slot="hauls-best-month" data-cells={[r.hours, r.least].join('|')}>
                        <td className={TD}>{r.label}</td>
                        {[fmt(r.hours), fmt(r.least), fmt(r.hours - r.least), fmt(r.percent, 1)].map((w, k) => (
                          <td key={k} className={TDN}>
                            {w}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </BlendCard>
          )}
          <p className="max-w-[82ch] text-muted-foreground">
            {over === 'months' && "Each month is shared as if the others stayed as the run had them. Two months may count on the same room, so taken together they may save less than this. "}
            Dumps are open when the run had them open, even one the run opened by filling the lift below, so a real plan may not get quite this. The trucks standing less would let some digging go faster, which isn't counted, and coal isn't in it.
          </p>
        </>
      )}
    </div>
  );
}
