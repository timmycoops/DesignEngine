/**
 * Compare on the Cases page (decision 0137, CL3; agreed on its picture, 28 December): any two of a scenario's cases, or a case
 * and the scenario as it is. A bridge from one to the other, each change added in turn in the case's order; beside it each
 * change by itself and taken back out, as what one is worth hangs on the others; any process or field of both by month; and the
 * pit beside the page, each block by how many days sooner or later it's dug. Every figure is the engine's own run of the setup
 * as it stands, so nothing here is out of date; nothing is written.
 */
import { LineChart } from 'echarts/charts';
import * as echarts from 'echarts/core';
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { type CasesCompared, type ScheduleCasesView, type ScheduleSetupView, scheduleCompareCases, scheduleLeafValues } from '@/bridge';
import { Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { casesLook, type MeasureKey, onCasesLook, setCasesLook } from '@/workspace/casesSheet';
import { useWorkspace } from '@/workspace/context';
import { cssColour } from './AnalyseView';
import { alike, BlendCard, escaped, Seconds, Swatch, TDN, TH, THN } from './blendKit';
import { apartWords, bridgeRows, type BridgeRow, compareLead, DUG_COLOURS, dugWords, type Measure, measureOf, monthsOf, ofBlend, pitApart, seriesNames, toneOf, valueWords, type Worth, wordsOf, worthOf } from './caseSums';
import { fmt } from './format';
import { RampsCard } from './RampCases';
import { useChart } from './ScheduleResults';

echarts.use([LineChart]);

const LIGHT = { from: '#8b93a0', to: '#1f5fa8', better: '#1e8a4c', worse: '#c4321f', '': '#8b93a0' };
const DARK = { from: '#9aa3b0', to: '#5b9bdc', better: '#4caf7a', worse: '#e2685a', '': '#9aa3b0' };
type Colours = typeof LIGHT;
const TONE = { better: 'text-ok', worse: 'text-destructive', '': 'text-muted-foreground' };
const hex = (c: number) => `#${c.toString(16).padStart(6, '0')}`;

/** The last compared, kept as the page is left and come back to. */
let kept: { key: string; got: Promise<CasesCompared>; blended: Promise<CasesCompared> | null } | null = null;

/** The two picked, held to the cases there are: from the scenario as it is, to the first case, until others are picked. */
export function comparePicks(page: ScheduleCasesView): [string, string] {
  const look = casesLook();
  const there = (name: string) => page.cases.find((c) => alike(c.name, name))?.name;
  const from = there(look.from) ?? '';
  return [from, look.to === '' && from !== '' ? '' : (there(look.to) ?? page.cases[0]?.name ?? '')];
}

export function CompareSheet({ view, page, measure, dark, quiet, overlayAt }: { view: ScheduleSetupView; page: ScheduleCasesView; measure: MeasureKey; dark: boolean; quiet: boolean; overlayAt: HTMLElement | null }) {
  useSyncExternalStore(onCasesLook, casesLook);
  const { summary } = useWorkspace();
  const [from, to] = comparePicks(page);
  const names: [string, string] = [from || view.name, to || view.name];
  const colours = dark ? DARK : LIGHT;
  // Run again only when something a schedule is set up from changes: a table, a parameter table or the scenario itself, not
  // what a run writes, nor a layer shown.
  const setup = useMemo(() => (summary?.objects ?? []).filter((o) => ['table', 'parameter_table', 'schedule'].includes(o.kind) && o.attributes.schedule === undefined).map((o) => `${o.id}:${o.revision}`).join(','), [summary?.objects]);
  const key = `${view.id}|${from}|${to}|${setup}`;
  const [held, setHeld] = useState<{ key: string; c: CasesCompared | null; error: string | null; since: number; blending: boolean }>({ key: '', c: null, error: null, since: 0, blending: false });
  useEffect(() => {
    let live = true;
    const since = Date.now();
    setHeld((h) => ({ ...h, since }));
    if (kept?.key !== key) kept = { key, got: scheduleCompareCases(view.id, from, to, false), blended: null };
    const asked = kept;
    // The schedules first, then the same again with each run's coal blended, which can take far longer: the pit stays as it was.
    asked.got
      .then(async (c) => {
        if (!live) return;
        setHeld({ key, c, error: null, since, blending: c.to_blend });
        if (!c.to_blend) return;
        asked.blended ??= scheduleCompareCases(view.id, from, to, true);
        const b = await asked.blended;
        if (live) setHeld({ key, c: { ...b, dug: c.dug }, error: null, since, blending: false });
      })
      .catch((e) => {
        if (kept === asked) kept = null;
        if (live) setHeld({ key, c: null, error: String(e), since, blending: false });
      });
    return () => {
      live = false;
    };
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  const c = held.key === key ? held.c : null;
  const pick = (which: 'from' | 'to') => (
    <Select className="h-7 w-52" aria-label={which === 'from' ? 'From' : 'To'} value={which === 'from' ? from : to} onChange={(e) => setCasesLook({ from, to, [which]: e.target.value })} data-slot={`compare-${which}`}>
      <option value="">{view.name}, as it is</option>
      {page.cases.map((x) => (
        <option key={x.name} value={x.name}>
          {x.name}
        </option>
      ))}
    </Select>
  );
  return (
    <div className="flex flex-col gap-3" data-slot="compare" data-from={from} data-to={to} data-state={held.key !== key ? 'working' : held.error ? 'refused' : held.blending ? 'blending' : 'done'} data-runs={c?.runs.length ?? 0} data-ms={c ? Math.round(c.ms) : ''}>
      <div className="flex flex-wrap items-center gap-2">
        {pick('from')}
        <span className="text-muted-foreground">to</span>
        {pick('to')}
        <TextButton onClick={() => setCasesLook({ from: to, to: from })} title="From the second to the first" data-slot="compare-swap">
          Swap
        </TextButton>
      </div>
      {held.key !== key && (
        <p className="text-muted-foreground" role="status">
          Running both, and each change between them… <Seconds since={held.since || Date.now()} />
        </p>
      )}
      {held.key === key && held.error && (
        <p className="max-w-[80ch] text-destructive" data-slot="compare-refused">
          {held.error}
        </p>
      )}
      {c && held.blending && (
        <p className="text-muted-foreground" role="status" data-slot="compare-blending">
          Blending each run's coal for what it makes… <Seconds since={held.since} />
        </p>
      )}
      {c && !(held.blending && ofBlend(measure)) && <Compared c={c} names={names} measure={measure} colours={colours} />}
      <PitDays view={view} c={quiet ? null : c} names={names} overlayAt={overlayAt} />
    </div>
  );
}

function Compared({ c, names, measure, colours }: { c: CasesCompared; names: [string, string]; measure: MeasureKey; colours: Colours }) {
  const m = measureOf({ base: c.runs[0], waste: c.waste }, measure);
  const lead = compareLead(c, m, names);
  return (
    <>
      <p className="max-w-[82ch] text-base" data-slot="compare-lead" data-lead={wordsOf(lead)}>
        {lead.map((s, k) => (s.strong ? <b key={k}>{s.words}</b> : <span key={k}>{s.words}</span>))}
      </p>
      {c.differences.length > 0 && (
        <>
          <BlendCard slot="compare-bridge" title={`What moved it: ${m.words.charAt(0).toLowerCase()}${m.words.slice(1)}`} small="each change added in turn, in the case's order">
            <Bridge rows={bridgeRows(c, m, names)} m={m} colours={colours} first={c.runs[0]} />
          </BlendCard>
          <WorthCard rows={worthOf(c, m)} m={m} names={names} c={c} />
          <MonthsCard c={c} names={names} colours={colours} />
          <RampsCard runs={[c.runs[0], c.runs[1]]} names={names} coal={c.coal} />
        </>
      )}
    </>
  );
}

/** The bridge: a mark for either case, and between them a bar a step, from where the one before left it. */
function Bridge({ rows, m, colours, first }: { rows: BridgeRow[]; m: Measure; colours: Colours; first: CasesCompared['runs'][number] }) {
  const all = rows.flatMap((r) => (r.to === null ? [] : [r.to]));
  const [lo, hi] = [Math.min(...all), Math.max(...all)];
  const at = (v: number) => (hi > lo ? 4 + (92 * (v - lo)) / (hi - lo) : 50);
  return (
    <div className="flex flex-col" data-slot="bridge">
      {rows.map((r, k) => {
        const tone = toneOf(m, r.d);
        const before = k > 0 ? rows[k - 1].to : null;
        const colour = r.end ? (k === 0 ? colours.from : colours.to) : colours[tone];
        return (
          <div key={k} className="grid grid-cols-[minmax(6rem,13rem)_minmax(5rem,1fr)_minmax(6.5rem,8rem)] items-center gap-x-3" title={[`${r.words}: ${valueWords(m, r.run)}`, ...r.said].join('\n')} data-slot="bridge-row" data-end={r.end ? 'yes' : 'no'} data-words={r.words} data-from={r.from ?? ''} data-to={r.to ?? ''} data-apart={r.d ?? ''}>
            <span className={cn('min-w-0 truncate py-1 text-right', r.end && 'font-semibold')}>{r.words}</span>
            <svg width="100%" height="30" aria-hidden="true">
              {before !== null && <line x1={`${at(before)}%`} x2={`${at(before)}%`} y1="0" y2="6" stroke="currentColor" strokeOpacity="0.4" strokeDasharray="2 3" />}
              {k < rows.length - 1 && r.to !== null && <line x1={`${at(r.to)}%`} x2={`${at(r.to)}%`} y1="24" y2="30" stroke="currentColor" strokeOpacity="0.4" strokeDasharray="2 3" />}
              {r.to !== null && (r.end ? <rect x={`${at(r.to)}%`} y="4" width="5" height="22" rx="2" transform="translate(-2.5 0)" fill={colour} /> : <rect x={`${Math.min(at(r.from ?? r.to), at(r.to))}%`} y="8" width={`${Math.max(0.6, Math.abs(at(r.to) - at(r.from ?? r.to)))}%`} height="14" rx="2" fill={colour} />)}
            </svg>
            <span className={cn('whitespace-nowrap', r.end ? 'font-semibold' : TONE[tone])}>{r.end ? valueWords(m, r.run) : apartWords(m, r.d, first, r.run)}</span>
          </div>
        );
      })}
    </div>
  );
}

function WorthCard({ rows, m, names, c }: { rows: Worth[]; m: Measure; names: [string, string]; c: CasesCompared }) {
  const cell = (run: Worth['alone'], d: number | null, against: CasesCompared['runs'][number]) =>
    run.refused ? (
      <span className="text-destructive" title={run.refused}>
        can't be run
      </span>
    ) : (
      <span className={TONE[toneOf(m, d)]}>{apartWords(m, d, against, run)}</span>
    );
  return (
    <BlendCard slot="compare-worth" title="What each is worth, whatever the order" flush>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border">
            <th className={TH}>Change</th>
            <th className={cn(THN, 'whitespace-normal')}>By itself, in {names[0]}</th>
            <th className={cn(THN, 'whitespace-normal')}>Undone, in {names[1]}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((w, k) => (
            <tr key={k} className="border-b border-border/60 align-top last:border-b-0" data-slot="worth-row" data-words={w.words} data-alone={w.aloneBy ?? ''} data-out={w.outBy ?? ''}>
              <td className="px-2 py-1">
                <b className="font-medium">{w.words}</b>
                {w.said.map((s, i) => (
                  <span key={i} className="block text-muted-foreground">
                    {s}
                  </span>
                ))}
              </td>
              <td className={TDN}>{cell(w.alone, w.aloneBy, c.runs[0])}</td>
              <td className={TDN}>{cell(w.out, w.outBy, c.runs[1])}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="px-2 py-1.5 text-muted-foreground">Where the two are far apart, that change needs the others, or gets in their way.</p>
    </BlendCard>
  );
}

let seriesAt = '';
function MonthsCard({ c, names, colours }: { c: CasesCompared; names: [string, string]; colours: Colours }) {
  const all = seriesNames(c);
  const [picked, setPicked] = useState(seriesAt);
  const name = all.includes(picked) ? picked : (all.find((n) => c.coal.includes(n)) ?? all[0] ?? '');
  const data = useMemo(() => monthsOf(c, name), [c, name]);
  const { box, chart } = useChart();
  useEffect(() => {
    if (!box.current || !chart.current) return;
    const [muted, line] = [cssColour(box.current, '--muted-foreground', '#777'), cssColour(box.current, '--border', '#ddd')];
    const most = Math.max(0, ...data.of.flat().map((v) => v ?? 0));
    // Waste in place is BCM, and a thousand of any other m3 is never written km3, which is cubic kilometres.
    const cubic = /^(m3|m³|bcm)$/i.test(data.unit.trim());
    const said = cubic && c.waste.some((n) => alike(n, name)) ? 'BCM' : data.unit;
    const [over, unit] = data.unit === '$' ? (most >= 1e6 ? [1e6, '$ M'] : [1, '$']) : most >= 1e6 ? [1e3, cubic && said !== 'BCM' ? `'000 ${said}` : `k${said}`] : [1, said];
    const digits = most / over < 100 ? 1 : 0;
    const series = (k: 0 | 1, colour: string) => ({ type: 'line', name: names[k], data: data.of[k], symbol: 'none', lineStyle: { color: colour, width: 2 }, itemStyle: { color: colour } });
    chart.current.setOption(
      {
        animation: false,
        grid: { left: 52, right: 12, top: 22, bottom: 24 },
        tooltip: {
          trigger: 'axis',
          confine: true,
          formatter: (p: { dataIndex: number }[]) => {
            const k = p[0]?.dataIndex;
            if (k === undefined) return '';
            const said = (v: number | null) => (v === null ? '–' : `${fmt(v / over, digits)} ${unit}`);
            return [`<b>${data.months[k]}</b>`, `${escaped(names[0])}: ${said(data.of[0][k])}`, `${escaped(names[1])}: ${said(data.of[1][k])}`].join('<br/>');
          },
        },
        xAxis: { type: 'category', data: data.months, axisTick: { show: false }, axisLine: { lineStyle: { color: line } }, axisLabel: { color: muted, fontSize: 12, hideOverlap: true } },
        yAxis: { type: 'value', name: unit, nameTextStyle: { color: muted, fontSize: 12 }, splitNumber: 4, axisLabel: { color: muted, fontSize: 12, formatter: (v: number) => fmt(v / over, most / over < 5 ? 1 : 0) }, splitLine: { lineStyle: { color: line } } },
        series: [series(0, colours.from), series(1, colours.to)],
      },
      { notMerge: true },
    );
  }, [data, colours, names[0], names[1]]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <BlendCard
      slot="compare-months"
      title="Month by month"
      small={
        <span className="flex flex-wrap gap-3">
          <span>
            <Swatch colour={colours.from} />
            {names[0]}
          </span>
          <span>
            <Swatch colour={colours.to} />
            {names[1]}
          </span>
        </span>
      }
    >
      <Select
        className="mb-1 h-7 w-64 max-w-full"
        aria-label="What's shown by month"
        value={name}
        onChange={(e) => {
          seriesAt = e.target.value;
          setPicked(e.target.value);
        }}
        data-slot="compare-series"
      >
        {all.map((n) => (
          <option key={n} value={n}>
            {n}
          </option>
        ))}
      </Select>
      <div ref={box} className="h-52 w-full" role="img" aria-label={`${name} by month in ${names[0]} and ${names[1]}`} data-slot="compare-chart" data-months={data.months.length} />
    </BlendCard>
  );
}

/** The pit by days: each block of the table coloured where it's drawn, put back as it's left; the key and a picked block's
 * two dates over the view. */
function PitDays({ view, c, names, overlayAt }: { view: ScheduleSetupView; c: CasesCompared | null; names: [string, string]; overlayAt: HTMLElement | null }) {
  const { viewportNow, summary, selection, setLayerVisible } = useWorkspace();
  const pit = useMemo(() => (c && c.differences.length ? pitApart(c) : null), [c?.dug, c?.differences.length]); // eslint-disable-line react-hooks/exhaustive-deps
  const [rows, setRows] = useState<Map<string, number> | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [shown, setShown] = useState(0);
  // Which row each solid is of: the same for every two cases, so asked again only for another run of the page.
  const many = c?.dug[0].length ?? 0;
  useEffect(() => {
    if (!many) return;
    let live = true;
    scheduleLeafValues(view.id, Array.from({ length: many }, (_, k) => k))
      .then((pairs) => live && (setRows(new Map(pairs)), setError(null)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [view.id, many]);
  const layers = (summary?.layers ?? []).map((l) => `${l.id}:${l.visible ? 1 : 0}`).join(',');
  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport || !pit || !rows) return;
    const paint = new Map<string, number>();
    for (const [id, row] of rows) {
      const colour = pit.colour(row);
      if (colour !== null) paint.set(id, colour);
    }
    setShown(viewport.showReach({ levelOf: new Map(), colour: DUG_COLOURS.sooner, paint }));
    return () => {
      viewport.showReach(null);
    };
  }, [viewportNow, pit, rows, layers]);
  const hidden = useMemo(() => {
    if (!rows || shown > 0) return [];
    const on = new Set((summary?.objects ?? []).filter((o) => rows.has(o.id)).map((o) => o.layer));
    return (summary?.layers ?? []).filter((l) => on.has(l.id) && !l.visible);
  }, [rows, shown, summary]);
  if (!overlayAt || !c || !pit) return null;
  const picked = selection.length === 1 ? rows?.get(selection[0]) : undefined;
  const name = picked === undefined ? '' : (summary?.objects.find((o) => o.id === selection[0])?.name ?? '');
  const n = (k: number) => `${fmt(k)} block${k === 1 ? '' : 's'}`;
  const days = (d: number) => `up to ${fmt(d)} day${Math.round(d) === 1 ? '' : 's'}`;
  const lines: [number, string][] = [
    ...(pit.count.sooner ? [[DUG_COLOURS.sooner, `Sooner, ${days(pit.sooner)}: ${n(pit.count.sooner)}`] as [number, string]] : []),
    ...(pit.count.later ? [[DUG_COLOURS.later, `Later, ${days(pit.later)}: ${n(pit.count.later)}`] as [number, string]] : []),
    ...(pit.count.same ? [[DUG_COLOURS.same, `The same day: ${n(pit.count.same)}`] as [number, string]] : []),
    ...(pit.count.first ? [[DUG_COLOURS.first, `Dug only in ${names[0]}: ${n(pit.count.first)}`] as [number, string]] : []),
    ...(pit.count.second ? [[DUG_COLOURS.second, `Dug only in ${names[1]}: ${n(pit.count.second)}`] as [number, string]] : []),
  ];
  // A case that digs from another table may have blocks this one hasn't, with no solid here to colour.
  const elsewhere = c.elsewhere.map((k, i) => (k ? `${names[i]} digs ${n(k)} ${view.table?.name ?? 'this table'} hasn't` : '')).filter(Boolean);
  return createPortal(
    <div className="pointer-events-auto absolute bottom-2 left-2 max-w-[90%] rounded-md border border-border bg-background/95 px-3 py-2 text-xs shadow-md" data-slot="compare-pit" data-shown={shown} data-sooner={pit.count.sooner} data-later={pit.count.later} data-same={pit.count.same}>
      <b className="block">
        When each block is dug: {names[1]} against {names[0]}
      </b>
      {lines.map(([colour, words]) => (
        <span key={words} className="block">
          <Swatch colour={hex(colour)} />
          {words}
        </span>
      ))}
      {elsewhere.map((w) => (
        <span key={w} className="block text-muted-foreground" data-slot="compare-elsewhere">
          {w}, so they aren't coloured
        </span>
      ))}
      {error && <span className="block text-destructive">{error}</span>}
      {rows && rows.size === 0 && <span className="block text-muted-foreground">This table has no solids to show it on.</span>}
      {hidden.map((l) => (
        <TextButton key={l.id} tone="primary" onClick={() => setLayerVisible(l.id, true)} data-slot="compare-show-layer">
          Show {l.name}
        </TextButton>
      ))}
      {picked !== undefined && (
        <span className="mt-1 block border-t border-border pt-1" data-slot="compare-picked">
          <b>{name}</b>: {dugWords(c, picked, names)}
        </span>
      )}
    </div>,
    overlayAt,
  );
}
