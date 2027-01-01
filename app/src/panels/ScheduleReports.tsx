// The reports on the right of the Schedule side (decision 0123, point 9; SS4): the period at the timeline's date, what
// each process did in it with Trace down to the solids, the strip ratio and what was dug before it, a bar a period to go
// to, the units in it and what each digs now, and the whole schedule against its table. A block picked in the view goes
// on top: its leaf, what the schedule digs of it and when, why then, and who may dig it. Each figure is the run's own
// tables read back, each Trace step checked against the one above.
import { ChevronDown, ChevronLeft, ChevronRight, PenLine, Search } from 'lucide-react';
import { useEffect, useState } from 'react';
import { type PeriodTraceView, type PeriodsView, type ScheduleResultsView, type SchedulePickView, schedulePeriodTrace, schedulePick } from '@/bridge';
import { Choice, PanelButton, TextButton, ToolSection } from '@/design-system/kit';
import { DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger } from '@/design-system/ui/dropdown-menu';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { goToHour, setPeriodKind } from '@/workspace/scheduleDate';
import { focusPart } from '@/workspace/scheduleSide';
import { datesSaid, fmt, periodWords, timeWords, unitName } from './format';
import { hiddenOf, hideKey, keepHidden, playLead } from './playSums';
import { measureFigure } from './measureSums';
import { PickedProperties } from './PropertiesPanel';
import { deadheadsAt, dugBefore, dugShare, stripRatio, unitTasksAt } from './scheduleNow';
import { fieldWords, PeriodBars, useScheduleDate } from './ScheduleResults';
import { Words } from './ScheduleTrucks';
import { wordsOf } from './truckSums';
import { useMeasures } from './useMeasures';
import { agrees, busy, hourWhen, PERIOD_WORDS, periodAt, shownAt, tickedKeys } from './schedulePeriods';

const share = (x: number | null) => (x === null ? '—' : `${Math.round(x * 100)} %`);

/** A trace asked for: a process's figure in a period. */
interface TraceAsk {
  what: string;
  period: number;
  process: string;
}

export function ScheduleReports({ view, of = null }: { view: ScheduleResultsView; of?: string | null }) {
  const { hour, kind } = useScheduleDate();
  const [open, setOpen] = useState(true);
  const [trace, setTrace] = useState<TraceAsk | null>(null);
  const [hidden, setHidden] = useState(() => hiddenOf(view.id));
  useEffect(() => setHidden(hiddenOf(view.id)), [view.id]);
  const { periods, stopped } = shownAt(view, kind, hour);
  const measures = useMeasures(view, periods?.what, of);
  if (!open) {
    return (
      <div className="flex w-7 shrink-0 flex-col items-center border-l border-border bg-card py-1" data-slot="schedule-reports" data-open="no">
        <PanelButton variant="ghost" className="size-6 p-0" title="Show the reports" onClick={() => setOpen(true)}>
          <ChevronLeft className="size-4" />
        </PanelButton>
      </div>
    );
  }
  if (!periods) return null;
  const pick = periodAt(periods.edges, hour);
  const lead = playLead(view, periods, pick, hidden);
  const show = (key: string, on: boolean) => {
    const next = new Set(hidden);
    if (on) next.delete(key);
    else next.add(key);
    setHidden(next);
    keepHidden(view.id, next);
  };
  return (
    <aside className={cn('flex shrink-0 flex-col overflow-hidden border-l border-border bg-card text-xs', trace ? 'w-[34rem]' : 'w-96')} aria-label="The schedule's reports at the date" data-slot="schedule-reports" data-open="yes" data-period={periods.labels[pick]}>
      <div className="flex shrink-0 items-center gap-2 border-b border-border px-2 py-1">
        <span className="font-semibold">Reports</span>
        <Choice value={(stopped ?? periods).what} options={tickedKeys(view)} labels={PERIOD_WORDS} onChange={setPeriodKind} label="The reports by each period ticked under Reports" />
        <ShowMenu view={view} measures={measures.measures.map((m) => m.name)} hidden={hidden} onShow={show} />
        <PanelButton variant="ghost" className="ml-auto size-6 p-0" title="Fold the reports away" onClick={() => setOpen(false)}>
          <ChevronRight className="size-4" />
        </PanelButton>
      </div>
      <div className="flex min-h-0 flex-1 flex-col overflow-auto py-1" data-slot="schedule-reports-body">
        {trace ? (
          <Trace view={view} of={of} ask={trace} onBack={() => setTrace(null)} />
        ) : (
          <>
            <p className="px-3 pb-1 text-sm" data-slot="play-opens" data-lead={wordsOf(lead)}>
              <Words said={lead} />
            </p>
            {stopped && (
              <p className="px-3 pb-1 text-muted-foreground" data-slot="play-stopped">
                {PERIOD_WORDS[stopped.what]}s stop at {hourWhen(view.start, stopped.until)}, so this is by month.
              </p>
            )}
            <Picked view={view} of={of} hour={hour} />
            <PeriodCard view={view} periods={periods} measures={measures} pick={pick} hidden={hidden} onTrace={(process) => setTrace({ what: periods.what, period: pick, process })} />
            <ReportPart title={`A bar a ${PERIOD_WORDS[periods.what].toLowerCase()}`} note="click one to go to its start">
              <PeriodBars view={view} periods={periods} pick={pick} onPick={(k) => goToHour(periods.edges[k] ?? 0)} each={122} hidden={hidden} />
            </ReportPart>
            <UnitsNow view={view} periods={periods} pick={pick} hour={hour} />
            <WholeSchedule view={view} />
          </>
        )}
      </div>
    </aside>
  );
}

/** What the panel shows: a tick a process, a measure and a reporting field, kept for this schedule; a field is added on Reporting. */
function ShowMenu({ view, measures, hidden, onShow }: { view: ScheduleResultsView; measures: string[]; hidden: ReadonlySet<string>; onShow: (key: string, on: boolean) => void }) {
  const item = (kind: 'process' | 'field' | 'measure', name: string) => (
    <DropdownMenuCheckboxItem key={`${kind}-${name}`} checked={!hidden.has(hideKey(kind, name))} data-slot="play-show-item" data-name={name} onSelect={(e) => e.preventDefault()} onCheckedChange={(on) => onShow(hideKey(kind, name), on === true)}>
      {name}
    </DropdownMenuCheckboxItem>
  );
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <PanelButton variant="ghost" className="h-6 px-1.5" title="Which processes and reporting fields the reports show" data-slot="play-show">
          Show <ChevronDown className="size-3" />
        </PanelButton>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <DropdownMenuLabel>Processes</DropdownMenuLabel>
        {view.processes.map((p) => item('process', p.name))}
        {measures.length > 0 && <DropdownMenuLabel>The table's measures</DropdownMenuLabel>}
        {measures.map((m) => item('measure', m))}
        {view.fields.length > 0 && <DropdownMenuLabel>Reporting fields</DropdownMenuLabel>}
        {view.fields.map((f) => item('field', f.name))}
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={() => focusPart(view.id, 'fields')}>Add a field on Reporting…</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function ReportPart({ title, note, children, slot }: { title: string; note?: string; children: React.ReactNode; slot?: string }) {
  return (
    <div className="min-w-0" data-slot={slot}>
      <ToolSection title={title}>
        {note && <div className="-mt-1 text-muted-foreground">{note}</div>}
        {children}
      </ToolSection>
    </div>
  );
}

/** The period at the date: each process's figure with Trace, the table's measures or the strip ratio, and what was dug before it. */
function PeriodCard({ view, periods, measures, pick, hidden, onTrace }: { view: ScheduleResultsView; periods: PeriodsView; measures: ReturnType<typeof useMeasures>; pick: number; hidden: ReadonlySet<string>; onTrace: (process: string) => void }) {
  const done = view.processes.map((_, k) => periods.done[k]?.[pick] ?? 0);
  const before = dugBefore(periods.done, pick);
  const ratio = measures.own ? null : stripRatio(view.processes, done);
  const ratioBefore = measures.own ? null : stripRatio(view.processes, before);
  return (
    <ReportPart title={periodWords(periods.labels[pick])} note={`${timeWords(periods.from[pick])} to ${timeWords(periods.to[pick])}`} slot="schedule-period-card">
      <table className="w-full tabular-nums">
        <tbody>
          {view.processes.map((p, k) => hidden.has(hideKey('process', p.name)) ? null : (
            <tr key={p.name} className="border-t border-border" data-slot="schedule-period-figure" data-process={p.name} data-done={done[k]}>
              <td className="py-0.5">{p.name}</td>
              <td className="text-right">
                {fmt(done[k])} {unitName(p.unit)}
              </td>
              <td className="w-14 text-right">
                <TextButton tone="primary" onClick={() => onTrace(p.name)} title={`Where ${fmt(done[k])} ${unitName(p.unit)} comes from: the tasks in ${periodWords(periods.labels[pick])}, their leaves, the table's rows and the solids, each step checked`} data-slot="schedule-trace-open" data-process={p.name}>
                  <Search className="inline size-3" /> Trace
                </TextButton>
              </td>
            </tr>
          ))}
          {measures.measures.map((m) => hidden.has(hideKey('measure', m.name)) ? null : (
            <tr key={m.name} className="border-t border-border" data-slot="schedule-period-measure" data-name={m.name} data-value={m.each[pick] ?? ''} title="The table's own measure, on the totals of what was dug in it">
              <td className="py-0.5">{m.name}</td>
              <td className="text-right">
                {measureFigure(m.each[pick])} {unitName(m.unit)}
              </td>
              <td />
            </tr>
          ))}
          {ratio && (
            <tr className="border-t border-border" data-slot="schedule-strip-ratio" data-ratio={ratio.ratio ?? ''}>
              <td className="py-0.5">Strip ratio</td>
              <td className="text-right">{ratio.ratio === null ? '—' : `${fmt(ratio.ratio, 2)} ${unitName(ratio.wasteUnit)}/${unitName(ratio.coalUnit)}`}</td>
              <td />
            </tr>
          )}
          {view.fields.map((f, j) => hidden.has(hideKey('field', f.name)) ? null : (
            <tr key={f.name} className="border-t border-border" data-slot="schedule-period-field" data-field={f.name} data-value={periods.fields[j]?.[pick] ?? ''} title={`${f.field}, carried by ${f.process}: ${f.rule}`}>
              <td className="py-0.5">{f.name}</td>
              <td className="text-right">
                {fieldWords(periods.fields[j]?.[pick])} {unitName(f.unit)}
              </td>
              <td />
            </tr>
          ))}
        </tbody>
      </table>
      {measures.said.length > 0 && (
        <div className="text-warning" data-slot="schedule-measures-said" title={measures.said.join('\n')}>
          {measures.said[0]}
          {measures.said.length > 1 ? ` (and ${measures.said.length - 1} more)` : ''}
        </div>
      )}
      <div className="text-muted-foreground" data-slot="schedule-dug-before">
        Dug before {periodWords(periods.labels[pick])}: {view.processes.map((p, k) => `${p.name} ${fmt(before[k])} ${unitName(p.unit)}`).join(' · ')}
        {ratioBefore?.ratio != null && ` · strip ratio ${fmt(ratioBefore.ratio, 2)}`}
      </div>
    </ReportPart>
  );
}

/** Each unit in the period: how busy, and what it digs at the date. */
function UnitsNow({ view, periods, pick, hour }: { view: ScheduleResultsView; periods: PeriodsView; pick: number; hour: number }) {
  const now = unitTasksAt(view, hour), walking = deadheadsAt(view, hour);
  const walked = view.units.map((_, k) => periods.deadhead[k]?.[pick] ?? 0);
  return (
    <ReportPart title={`Units in ${periodWords(periods.labels[pick])}`} note="busy is hours worked of operating hours">
      <table className="w-full tabular-nums">
        <tbody>
          {view.units.map((u, k) => {
            const task = now[k];
            return (
              <tr key={u} className="border-t border-border" data-slot="schedule-unit-hours" data-unit={u} data-deadhead={walked[k]} data-digging={task === null ? '' : view.leaves[view.tasks.leaf[task]]?.join(' ')}>
                <td className="py-0.5 font-medium">{u}</td>
                <td className="w-12 text-right">{share(busy(periods.worked[k]?.[pick] ?? 0, periods.operating[k]?.[pick] ?? 0))}</td>
                <td className={cn('truncate pl-2', task === null && 'text-muted-foreground')}>{task === null ? (walking[k] ? 'walking a deadhead' : 'idle') : `${view.processes[view.tasks.process[task]]?.name} ${view.leaves[view.tasks.leaf[task]]?.join(' › ')}`}</td>
                {walked.some((h) => h > 0) && <td className="w-24 text-right text-muted-foreground">{walked[k] > 0 ? `${fmt(walked[k])} h deadhead` : ''}</td>}
              </tr>
            );
          })}
        </tbody>
      </table>
    </ReportPart>
  );
}

/** The whole schedule against the table: each process's total, and whether it equals the table's. */
function WholeSchedule({ view }: { view: ScheduleResultsView }) {
  return (
    <ReportPart title="The whole schedule" note="each process against the table it schedules, then its reporting fields">
      <table className="w-full tabular-nums">
        <tbody>
          {view.processes.map((p) => {
            const same = agrees(p.done, p.in_table);
            return (
              <tr key={p.name} className="border-t border-border" data-slot="schedule-did" data-process={p.name} data-agrees={same === null ? 'unknown' : same ? 'yes' : 'no'}>
                <td className="py-0.5" title={`From ${p.field}`}>
                  {p.name}
                </td>
                <td className="text-right">
                  {fmt(p.done)} {unitName(p.unit)}
                </td>
                <td className={cn('w-14 pl-2', same === false ? 'text-destructive' : 'text-ok')}>{same === null ? '' : same ? 'equal' : 'differs'}</td>
              </tr>
            );
          })}
          {view.fields.map((f) => (
            <tr key={f.name} className="border-t border-border" data-slot="schedule-field-total" data-field={f.name} data-total={f.total ?? ''}>
              <td className="py-0.5" title={`${f.field}, carried by ${f.process}: ${f.rule}`}>
                {f.name}
              </td>
              <td className="text-right">
                {fieldWords(f.total)} {unitName(f.unit)}
              </td>
              <td className="w-14 pl-2 text-muted-foreground">{f.rule.startsWith('adds') ? '' : f.rule.split(' ')[0]}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </ReportPart>
  );
}

/** The checks of a trace, each step's two figures agreeing or not. */
function Checks({ checks, names }: { checks: { step: string; ok: boolean; said: string }[]; names: readonly string[] }) {
  return (
    <ul className="flex flex-col gap-0.5">
      {checks.map((c) => (
        <li key={c.step} className="flex gap-1.5" data-slot="trace-check" data-ok={c.ok ? 'yes' : 'no'}>
          <span className={cn('shrink-0 font-semibold', c.ok ? 'text-ok' : 'text-destructive')}>{c.ok ? '✓' : '✗'}</span>
          <span>
            <span className="font-medium">{datesSaid(c.step, names)}</span>: {datesSaid(c.said, names)}
          </span>
        </li>
      ))}
    </ul>
  );
}

/** A period's figure traced: the period table, the tasks in it split at its edges, each leaf against the table, and the
 * solids. A leaf's click picks its solids and frames them. */
function Trace({ view, of, ask, onBack }: { view: ScheduleResultsView; of: string | null; ask: TraceAsk; onBack: () => void }) {
  const { setSelection, zoomTo } = useWorkspace();
  const [traced, setTraced] = useState<PeriodTraceView | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setTraced(null);
    setError(null);
    schedulePeriodTrace(view.id, ask.what, ask.period, ask.process, of)
      .then((t) => live && setTraced(t))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [view, of, ask.what, ask.period, ask.process]);
  const back = (
    <TextButton tone="primary" onClick={onBack} data-slot="schedule-trace-back">
      <ChevronLeft className="inline size-3" /> Reports
    </TextButton>
  );
  if (error) return <div className="flex flex-col gap-2 px-3 py-1">{back}<span className="text-destructive">{error}</span></div>;
  if (!traced) return <div className="flex flex-col gap-2 px-3 py-1">{back}<span className="text-muted-foreground">Tracing…</span></div>;
  const t = traced;
  const pickLeaf = (ids: string[]) => {
    if (ids.length === 0) return;
    setSelection(ids);
    zoomTo(ids);
  };
  return (
    <div className="flex flex-col" data-slot="schedule-trace" data-process={t.process} data-period={t.period} data-tasks={t.tasks.length} data-leaves={t.leaves.length} data-ok={t.checks.every((c) => c.ok) ? 'yes' : 'no'}>
      <div className="flex items-baseline gap-2 px-3 py-1">
        {back}
        <span className="font-semibold">
          Trace: {t.process} in {periodWords(t.period)}
        </span>
        <span className="ml-auto text-muted-foreground">{fmt(t.ms)} ms</span>
      </div>
      <div className="px-3">
        <Checks checks={t.checks} names={[t.schedule, t.table_name]} />
      </div>
      <ReportPart title={`1. ${t.schedule} ${t.what}`} note={`${timeWords(t.from)} to ${timeWords(t.to)}`}>
        <span>
          {t.process} in {periodWords(t.period)}: <b>{fmt(t.in_period_table)} {unitName(t.unit)}</b>, read from {t.field ? `${t.table_name}'s ${t.field}` : t.table_name} by the run
        </span>
      </ReportPart>
      <ReportPart title={`2. The ${t.tasks.length.toLocaleString('en-AU')} task${t.tasks.length === 1 ? '' : 's'} in it`} note="a task over the period's edge split by its unit's operating hours">
        <div className="max-h-64 overflow-auto">
          <table className="w-full tabular-nums">
            <thead className="sticky top-0 bg-card text-muted-foreground">
              <tr>
                <th className="text-left font-normal">Unit</th>
                <th className="text-left font-normal">{t.levels.join(' › ')}</th>
                <th className="text-right font-normal">In {periodWords(t.period)}</th>
                <th className="text-right font-normal">Of the task</th>
              </tr>
            </thead>
            <tbody>
              {t.tasks.map((task) => (
                <tr key={task.index} className="cursor-pointer border-t border-border hover:bg-accent" onClick={() => goToHour(task.start_hour)} title={`${timeWords(task.start)} → ${timeWords(task.finish)}; ${datesSaid(task.why)}. Click: the date to its start`} data-slot="trace-task">
                  <td>{task.unit}</td>
                  <td className="truncate">{task.words.join(' › ')}</td>
                  <td className="text-right">{fmt(task.in_period)}</td>
                  <td className={cn('text-right', Math.abs(task.in_period - task.done) > 1e-9 && 'text-primary')}>{fmt(task.done)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ReportPart>
      <ReportPart title={`3. Their ${t.leaves.length.toLocaleString('en-AU')} lea${t.leaves.length === 1 ? 'f' : 'ves'} in ${t.table_name}, and the solids`} note="click one to pick its solids in the view">
        <div className="max-h-72 overflow-auto">
          <table className="w-full tabular-nums">
            <thead className="sticky top-0 bg-card text-muted-foreground">
              <tr>
                <th className="text-left font-normal">Leaf</th>
                <th className="text-right font-normal">Scheduled</th>
                <th className="text-right font-normal">In the table</th>
                <th className="text-right font-normal">Solids, m³</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {t.leaves.map((l) => {
                const measured = l.solids.reduce((a, s) => a + s.volume, 0);
                return (
                  <tr key={l.words.join('\u0000')} className="cursor-pointer border-t border-border hover:bg-accent" onClick={() => pickLeaf(l.solids.map((s) => s.id))} title={`${l.rows} row${l.rows === 1 ? '' : 's'} in the table; ${l.solids.length} solid${l.solids.length === 1 ? '' : 's'}${l.table_volume === null ? '' : `; the table's volume ${fmt(l.table_volume)} m3`}`} data-slot="trace-leaf" data-ok={l.ok ? 'yes' : 'no'} data-solids={l.solids.length}>
                    <td className="truncate">{l.words.join(' › ')}</td>
                    <td className="text-right">{fmt(l.scheduled)}</td>
                    <td className="text-right">{fmt(l.in_table)}</td>
                    <td className="text-right">{l.solids.length === 0 ? 'none' : `${l.solids.length} · ${fmt(measured)}`}</td>
                    <td className={cn('pl-1', l.ok ? 'text-ok' : 'text-destructive')}>{l.ok ? '✓' : '✗'}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </ReportPart>
    </div>
  );
}

/** What's picked, before the schedule has run and there are no reports (0123, SS5): its Properties, shown only. */
export function PickedAside() {
  const { selection, openPanel } = useWorkspace();
  if (selection.length === 0) return null;
  return (
    <aside className="flex w-80 shrink-0 flex-col overflow-auto border-l border-border bg-card text-xs" aria-label="What's picked" data-slot="schedule-picked-aside">
      <PickedProperties showOnly onEdit={() => openPanel('properties')} />
    </aside>
  );
}

/** A block picked in the view, if it's one of the schedule's: its leaf, what the run digs of it and when, why then, and
 * who may dig it. */
function Picked({ view, of, hour }: { view: ScheduleResultsView; of: string | null; hour: number }) {
  const { selected, selection, summary, openPanel } = useWorkspace();
  const solid = selection.length === 1 && selected && summary?.objects.find((o) => o.id === selected)?.kind === 'solid' ? selected : null;
  const [picked, setPicked] = useState<SchedulePickView | null>(null);
  const [asked, setAsked] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [properties, setProperties] = useState(false);
  useEffect(() => {
    let live = true;
    setPicked(null);
    setAsked(null);
    setError(null);
    if (!solid) return;
    schedulePick(view.id, solid, of)
      .then((p) => live && (setPicked(p), setAsked(solid)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [view, of, solid]);
  const edit = () => openPanel('properties');
  if (selection.length === 0) return null;
  // Anything else picked, or a solid on no leaf of the schedule's table: its Properties, shown only (0123, SS5).
  if (!solid || (asked === solid && !picked)) return <PickedProperties showOnly onEdit={edit} />;
  if (error) return <div className="px-3 py-2 text-destructive">{error}</div>;
  if (!picked) return null;
  const l = picked.leaf;
  const measured = l.solids.reduce((a, s) => a + s.volume, 0);
  return (
    <>
    <ReportPart title={l.words.join(' › ')} note={`picked: its leaf in ${l.table_name}`} slot="schedule-pick">
      <div className="flex flex-wrap gap-1">
        <PanelButton onClick={edit} title="To Design with this picked, the camera as it is; back here, the date where it was" data-slot="edit-in-design">
          <PenLine className="size-3" /> Edit in Design
        </PanelButton>
        <PanelButton variant={properties ? 'default' : 'outline'} onClick={() => setProperties(!properties)} data-slot="schedule-pick-properties" title="The block's name, layer, measures and attributes">
          Properties
        </PanelButton>
      </div>
      <div className="text-muted-foreground">
        {l.rows} row{l.rows === 1 ? '' : 's'} in the table · {l.solids.length} solid{l.solids.length === 1 ? '' : 's'}, {fmt(measured)} m3
      </div>
      {l.processes.map((p) => {
        const dug = p.tasks.reduce((a, t) => a + t.done * dugShare(t.start_hour, t.finish_hour, hour), 0);
        return (
          <div key={p.process} className="flex flex-col gap-0.5 rounded-md border border-border p-1.5" data-slot="schedule-pick-process" data-process={p.process} data-dug={dug}>
            <div className="flex flex-wrap items-baseline gap-x-2">
              <span className="whitespace-nowrap font-medium">{p.process}</span>
              <span className="whitespace-nowrap tabular-nums">
                {fmt(p.scheduled)} of {fmt(p.in_table)} {unitName(p.unit)} scheduled
              </span>
              <span className="ml-auto whitespace-nowrap tabular-nums" title="By clock hours, as the view cuts the block down">
                {share(p.in_table > 0 ? dug / p.in_table : null)} dug at the date
              </span>
            </div>
            {p.tasks.map((t) => (
              <button key={t.index} type="button" className="flex flex-col rounded px-1 text-left hover:bg-accent" onClick={() => goToHour(t.start_hour)} title="Click: the date to its start" data-slot="schedule-pick-task">
                <span className="tabular-nums">
                  {t.unit}: {timeWords(t.start)} → {timeWords(t.finish)}, {fmt(t.done)} {unitName(p.unit)}
                </span>
                <span className="text-muted-foreground">{datesSaid(t.why)}</span>
              </button>
            ))}
          </div>
        );
      })}
      <div className="flex flex-col gap-0.5" data-slot="schedule-pick-diggers" data-diggers={picked.diggers.length}>
        <span className="font-medium">Who may dig it</span>
        {picked.diggers_note && <span className="text-muted-foreground">{picked.diggers_note}</span>}
        {picked.diggers.map((d) => (
          <span key={`${d.process}:${d.unit}`} className={cn('tabular-nums', !d.first && 'text-muted-foreground')} data-slot="schedule-pick-digger" data-unit={d.unit} data-first={d.first ? 'yes' : 'no'}>
            {d.process}: {d.unit}, {d.path_row === null ? 'open to every unit' : `path line ${fmt(d.line, d.line % 1 ? 1 : 0)} (paths row ${d.path_row})`}, rates row {d.row}, {fmt(d.rate)} an hour{d.first ? ' (first choice)' : ''}
          </span>
        ))}
      </div>
      <Checks checks={l.checks} names={[]} />
    </ReportPart>
    {properties && <PickedProperties showOnly />}
    </>
  );
}
