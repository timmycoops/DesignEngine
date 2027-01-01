import { RotateCcw } from 'lucide-react';
import type { ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { type ScheduleSetupView, scheduleSetup } from '@/bridge';
import { Check, PageHead, Select } from '@/design-system/kit';
import { Box, partOf, rowsFor } from './blendKit';
import { capital, fmt } from './format';
import { changed, isDate, MAY_STOP, type Period, PERIOD_COLUMNS, periodsLead, ticked, ticksOf, usualRows } from './periodTicks';
import type { BlendHeld } from './ScheduleBlend';
import { useResultsView } from './ScheduleResults';
import { Words } from './ScheduleTrucks';
import { RibbonButton, RibbonGroup, RibbonRow } from './TableRibbon';
import { type Rows, wordsOf } from './truckSums';

const TIP =
  "Output, Play and the report show the run by each period ticked, each a list of its own. Shifts change at 6 am. A shift, day or week may stop early, at a time after the start (6 months, 2 years) or a date (2028-01-01); empty runs to the end, as months, quarters and years always do. A task across an edge is shared by its unit's operating hours either side.";

/**
 * The reporting periods (decision 0154): a tick for each the run is reported by, how long a shift is, how far shifts, days and
 * weeks go, and how many of each the run makes. A scenario with no table of its own is given one by its first tick.
 */
export function ReportingPeriods({ view, held, ribbonSlot, children }: { view: ScheduleSetupView; held: BlendHeld; ribbonSlot: HTMLElement | null; children?: ReactNode }) {
  const t = partOf(view, 'periods');
  const results = useResultsView(view.id).view;
  const ticks = ticksOf(t);
  const on = ticks.filter((k) => k.on).length;
  const lead = periodsLead(ticks);
  // Read afresh in its turn, so two quick ticks both hold.
  const write = (next: (t: Rows) => string[][], said: string) =>
    void held.asOne(async (run) => {
      if (!partOf(await scheduleSetup(view.id), 'periods')) await run('schedule.make_part', { schedule: view.id, part: 'periods' });
      const now = partOf(await scheduleSetup(view.id), 'periods');
      if (!now) throw new Error('No reporting periods table was made');
      await run('table.set_rows', rowsFor(now, PERIOD_COLUMNS, next));
      return said;
    });
  const tick = (period: Period, yes: boolean) => write((now) => ticked(now, period, yes), yes ? `${view.name} is reported by ${period} too` : `${view.name} is no longer reported by ${period}`);
  const set = (period: Period, what: 'length' | 'to', value: string) => write((now) => changed(now, period, what, value), what === 'length' ? `Shifts of ${value} h` : value ? `${capital(period)}s to ${value}` : `${capital(period)}s for the whole run`);
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <RibbonGroup name="Periods" slot="periods-group">
            <RibbonRow>
              <RibbonButton icon={<RotateCcw />} onClick={() => write(usualRows, `${view.name} is reported by the usual: day for 6 months, month and year`)} title="Day for the first 6 months, month and year, in place of what's ticked" slot="periods-usual">
                The usual
              </RibbonButton>
            </RibbonRow>
          </RibbonGroup>,
          ribbonSlot,
        )}
      <div className="flex max-w-2xl flex-col gap-3" data-slot="periods-page">
        <PageHead title="Reporting periods" line="" tip={TIP} />
        <p className="text-base" data-slot="page-opens" data-lead={wordsOf(lead)}>
          <Words said={lead} />
        </p>
        {results?.reporting_said && (
          <p className="text-warning" data-slot="schedule-periods-said">
            {results.reporting_said}. The usual is used until it's put right.
          </p>
        )}
        <datalist id="periods-to">
          {['1 month', '3 months', '6 months', '1 year', '2 years'].map((w) => (
            <option key={w} value={w} />
          ))}
        </datalist>
        <div data-slot="period-ticks">
          <div className="flex justify-end border-b border-border pb-1 text-muted-foreground">How many</div>
          {ticks.map((k) => {
            const made = results?.reporting.find((r) => r.period === k.period);
            return (
              <div key={k.period} className="flex min-h-9 items-center gap-3 border-b border-border py-1" data-slot="period-tick" data-period={k.period} data-on={k.on ? 'yes' : 'no'} data-count={made?.count ?? ''}>
                <Check className="w-28" checked={k.on} disabled={k.on && on === 1} onChange={(yes) => tick(k.period, yes)} label={`Report by ${k.period}`} title={k.on && on === 1 ? 'The run is reported by one period at least' : undefined}>
                  {capital(k.period)}
                </Check>
                <div className="flex flex-1 items-center gap-1.5 text-muted-foreground">
                  {k.on && k.period === 'shift' && (
                    <Select className="h-6 w-16" aria-label="How long a shift is" value={k.length || '12'} onChange={(e) => set('shift', 'length', e.target.value)} data-slot="shift-length">
                      {[...new Set([k.length || '12', '6', '8', '12', '24'])].sort((a, b) => Number(a) - Number(b)).map((h) => (
                        <option key={h} value={h}>
                          {h} h
                        </option>
                      ))}
                    </Select>
                  )}
                  {k.on && k.period !== 'shift' && k.length && k.length !== '1' && <span>{k.length} at a time,</span>}
                  {k.on && MAY_STOP.includes(k.period) ? (
                    <>
                      {k.to ? (isDate(k.to) ? 'to' : 'for the first') : 'for'}
                      <span className="w-28" data-slot="period-to">
                        <Box value={k.to} numeric={false} label={`How far ${k.period}s run`} placeholder="the whole run" list="periods-to" onCommit={(w) => set(k.period, 'to', w)} />
                      </span>
                    </>
                  ) : (
                    k.on && 'the whole run'
                  )}
                </div>
                <span className="w-20 text-right font-semibold tabular-nums">{made ? fmt(made.count) : '–'}</span>
              </div>
            );
          })}
        </div>
        <p className="text-muted-foreground">{results ? "A tick shows on Output, Play and the report at once: the schedule isn't run again." : 'Not run yet: Run says how many of each it makes.'}</p>
        {children}
      </div>
    </>
  );
}
