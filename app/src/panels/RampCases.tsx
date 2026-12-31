/**
 * Rolling ramps on the Cases page (decision 0142, RR3): "Ramp options…" makes a case for each first block a ramp could have,
 * from the engine's own try of each one; and a run's ramps strip by strip, when each stands and what's in it, on their own or
 * two runs side by side. The page works out no figure of its own.
 */
import { useEffect, useMemo, useState } from 'react';
import { type CaseRunView, type RampOptions, type RampStart, type ScheduleCasesView, type ScheduleSetupView, scheduleRampOptions, scheduleSetup } from '@/bridge';
import { Check, Choice, KitDialog, PanelButton, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { setCasesLook } from '@/workspace/casesSheet';
import { alike, BlendCard, partOf, rowsFor, TD, TDN, TH, THN } from './blendKit';
import { CASE_COLUMNS } from './caseSums';
import { fmt } from './format';
import { casesFrom, heldIn, heldWords, rampPairs, standsWords, startName, startsFor, startsToMake, type Way, WAY_WORDS } from './rampSums';
import type { BlendHeld } from './ScheduleBlend';

/** Whether a scenario's dependencies have a rolling ramp. */
export function hasRamp(view: ScheduleSetupView): boolean {
  const t = partOf(view, 'dependencies');
  const k = t?.columns.findIndex((c) => alike(c.name, 'rule')) ?? -1;
  return !!t && k >= 0 && t.rows.some((r) => alike(r[k] ?? '', 'rolling ramp'));
}

const keyOf = (s: RampStart) => `${s.block}|${s.other_way}`;

export function RampCasesDialog({ from, view, page, held, onClose }: { from: number | null; view: ScheduleSetupView; page: ScheduleCasesView | null; held: BlendHeld; onClose: () => void }) {
  const taken = useMemo(() => page?.cases.map((c) => c.name) ?? [], [page]);
  const [row, setRow] = useState<number | null>(from);
  const [options, setOptions] = useState<RampOptions | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [way, setWay] = useState<Way>('same');
  const [off, setOff] = useState<ReadonlySet<string>>(new Set());
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    scheduleRampOptions(view.id, row)
      .then((o) => live && (setOptions(o), setError(null), setOff(new Set())))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [view.id, view.generation, row]);
  const ramp = options?.ramp != null ? options.ramps[options.ramp] : null;
  const shown = options ? startsFor(options, way) : [];
  const can = options ? startsToMake(options, way, taken) : [];
  const on = can.filter((s) => !off.has(keyOf(s)));
  const make = async () => {
    if (!options || !on.length || busy) return;
    setBusy(true);
    let first = '';
    const done = await held.asOne(async (run) => {
      if (!partOf(view, 'cases')) await run('schedule.make_part', { schedule: view.id, part: 'cases' });
      const t = partOf(await scheduleSetup(view.id), 'cases');
      if (!t) throw new Error('No Cases table was made');
      await run('table.set_rows', rowsFor(t, CASE_COLUMNS, (now) => {
        const made = casesFrom(now, options, on, taken);
        first = made.names[0];
        return made.rows;
      }));
      return `${on.length === 1 ? 'A case' : `${fmt(on.length)} cases`} to run, each with ramp ${ramp?.name} from another ${options.level.toLowerCase()}`;
    });
    setBusy(false);
    if (!done) return;
    setCasesLook({ sheet: 'cases', pick: first });
    onClose();
  };
  const why = (s: RampStart) => s.refused ?? (s.own ? `${view.name} starts it here` : !can.includes(s) ? `there's a case ${startName(ramp?.name ?? '', s)} already` : '');
  const graded = shown.some((s) => s.grade !== null);
  return (
    <KitDialog
      open
      onClose={onClose}
      width={760}
      title={`A case for each first ${options?.level.toLowerCase() || 'block'} of a ramp`}
      line={`Each is ${view.name} with the ramp starting somewhere else, the rest of its line as written. Run cases then ranks them`}
      foot={
        <>
          <PanelButton onClick={onClose}>Cancel</PanelButton>
          <PanelButton variant="default" disabled={!on.length || busy} onClick={() => void make()} data-slot="ramp-cases-make">
            {on.length === 1 ? 'Make 1 case' : `Make ${fmt(on.length)} cases`}
          </PanelButton>
        </>
      }
    >
      <div className="flex min-h-0 flex-col gap-3 text-xs" data-slot="ramp-cases" data-state={error || options?.refused ? 'refused' : options ? 'shown' : 'working'} data-can={can.length} data-on={on.length}>
        {(error ?? options?.refused) && <p className="text-destructive">{error ?? options?.refused}</p>}
        {!options && !error && <p className="text-muted-foreground">Trying it from every block…</p>}
        {options && !ramp && <p>{view.name} has no rolling ramp. Write one on its Dependencies page first.</p>}
        {options && ramp && (
          <>
            <div className="flex flex-wrap items-center gap-3">
              {options.ramps.length > 1 && (
                <Select className="h-7 w-44" aria-label="Which ramp" value={ramp.row} onChange={(e) => setRow(Number(e.target.value))} data-slot="ramp-cases-ramp">
                  {options.ramps.map((r) => (
                    <option key={r.row} value={r.row}>
                      {r.name}
                      {r.on ? '' : ', switched off'}
                    </option>
                  ))}
                </Select>
              )}
              <span>
                <b>{ramp.name}</b> goes down {ramp.down}
              </span>
              <span className="ml-auto" data-slot="ramp-cases-way">
                <Choice value={way} options={['same', 'other', 'both'] as const} labels={WAY_WORDS} onChange={(w) => (setWay(w), setOff(new Set()))} label="The way it's written, or down the other way along the strip" />
              </span>
            </div>
            <div className="max-h-96 overflow-auto rounded border border-border">
              <table className="w-full">
                <thead>
                  <tr className="border-b border-border">
                    <th className="w-8 px-2 py-1">
                      <Check label="Every one of them" checked={on.length > 0 && on.length === can.length} onChange={(all) => setOff(new Set(all ? [] : can.map(keyOf)))} />
                    </th>
                    <th className={TH}>First {options.level.toLowerCase()}</th>
                    <th className={TH}>Down</th>
                    <th className={THN}>Left standing</th>
                    {graded && <th className={THN}>Steepest</th>}
                    {graded && <th className={THN}>Tallest step</th>}
                    <th className={TH} />
                  </tr>
                </thead>
                <tbody>
                  {shown.map((s) => {
                    const ok = can.includes(s);
                    return (
                      <tr key={keyOf(s)} className={cn('border-b border-border/60 last:border-b-0', !ok && 'text-muted-foreground')} data-slot="ramp-start" data-block={s.block} data-other={s.other_way ? 'yes' : 'no'} data-can={ok ? 'yes' : 'no'} data-pieces={s.pieces}>
                        <td className="px-2 py-0.5">{ok && <Check label={startName(ramp.name, s)} checked={!off.has(keyOf(s))} onChange={(tick) => setOff((was) => new Set(tick ? [...was].filter((k) => k !== keyOf(s)) : [...was, keyOf(s)]))} />}</td>
                        <td className={TD}>{s.block}</td>
                        <td className={TD}>{s.down || '–'}</td>
                        <td className={TDN}>{s.refused ? '–' : `${fmt(s.pieces)} pieces`}</td>
                        {graded && <td className={TDN}>{s.grade === null ? '–' : `${fmt(s.grade, 1)} %`}</td>}
                        {graded && <td className={TDN}>{s.step === null ? '–' : `${fmt(s.step, 1)} m`}</td>}
                        <td className="px-2 py-0.5">{why(s)}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            <p className="text-muted-foreground">A ramp that starts part way along a strip leaves everything behind its start standing until the next strip is dug, so the further along it starts, the more it holds.</p>
          </>
        )}
      </div>
    </KitDialog>
  );
}

/** A run's ramps strip by strip: when each stands and what's in it. Two runs are side by side, each strip by its coal. */
export function RampsCard({ runs, names, coal }: { runs: [CaseRunView] | [CaseRunView, CaseRunView]; names: string[]; coal: string[] }) {
  const pairs = rampPairs(runs[0], runs[1] ?? null);
  if (!pairs.length) return null;
  const two = runs.length === 2;
  const processes = [...new Map(runs.flatMap((r) => r.figures?.ramps?.processes ?? []).map((p) => [p.name, p])).values()].filter((p) => !two || coal.some((n) => alike(n, p.name)));
  const several = new Set(pairs.map((p) => p.ramp)).size > 1;
  return (
    <BlendCard slot="ramps-card" title="The ramps, strip by strip" small={two ? undefined : names[0]} flush>
      <div className="max-h-80 overflow-auto">
        <table className="w-full text-xs">
          <thead>
            <tr className="border-b border-border">
              <th className={TH}>Strip</th>
              {runs.map((_, k) => (
                <th key={k} className={cn(TH, 'whitespace-normal')}>
                  Stands{two ? `, in ${names[k]}` : ''}
                </th>
              ))}
              {processes.flatMap((p) => runs.map((_, k) => (
                <th key={`${p.name}|${k}`} className={cn(THN, 'whitespace-normal')}>
                  {p.name} in it{two ? `, ${names[k]}` : ''}
                </th>
              )))}
            </tr>
          </thead>
          <tbody>
            {pairs.map((p) => (
              <tr key={`${p.ramp}|${p.strip}`} className="border-b border-border/60 last:border-b-0" data-slot="ramp-strip" data-strip={p.strip}>
                <td className={TD}>{several ? `${p.strip}, ${p.ramp}` : p.strip}</td>
                {runs.map((r, k) => (
                  <td key={k} className={TD} data-from={p.of[k]?.from ?? ''} data-until={p.of[k]?.until ?? ''}>
                    {r.figures && standsWords(r.figures, p.of[k])}
                  </td>
                ))}
                {processes.flatMap((q) => runs.map((r, k) => (
                  <td key={`${q.name}|${k}`} className={TDN}>
                    {r.figures?.ramps && p.of[k] ? heldWords(heldIn(r.figures.ramps, p.of[k], q.name), q.unit) : '–'}
                  </td>
                )))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </BlendCard>
  );
}
