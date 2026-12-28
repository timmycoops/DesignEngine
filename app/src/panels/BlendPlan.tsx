/**
 * The campaign plan on the Blend page (decision 0135, CB3; as pictured on its prototype, 26 December): what the plant can
 * run beside the most the coal allows. On Result: coal too little for the shortest campaign, the plant's campaigns as a
 * Gantt, what the densities, the campaign rules and, with a feed rate (CB4, `BlendRun.tsx`), its hours, piles and trains
 * each cost a product, and the campaigns as rows. The Plant sheet: its rate and hours, its densities and rules, the coal
 * washed together (kept on Feed), its moistures, and what the run makes with it. Only where the scenario has a Plant
 * table; the page is the ideal's alone without one.
 */
import { Plus, SquareArrowOutUpRight } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { BlendView, ScheduleSetupView, SetupTableView } from '@/bridge';
import { Check, Choice, PanelButton, Select, TextButton } from '@/design-system/kit';
import { showBlendSheet } from '@/workspace/blendSheet';
import { focusInput } from '@/workspace/scheduleSide';
import { openItem } from '@/workspace/tablesSide';
import { cssColour } from './AnalyseView';
import { Line, Makes } from './BlendRun';
import { calendarOf, calendarsIn, hoursOf, hoursWords, shutdownsOf } from './runSums';
import { saidCell } from './caseSums';
import { alike, BlendCard, Box, escaped, FEED_COLUMNS, partOf, PLANT_COLUMNS, PRODUCT_COLUMNS, Swatch, TD, TDN, TH, THN, useColours, wide } from './blendKit';
import {
  addDensity,
  answerColour,
  answersOf,
  answerWords,
  type BlendColours,
  type BlendSum,
  campaignsOf,
  changeCell,
  costWords,
  cutOf,
  dayWords,
  densityRuns,
  COLOURS_DARK,
  groupsWashed,
  kt,
  type MadeSum,
  notWashed,
  notWashedWords,
  oneOf,
  paleColour,
  pastAsh,
  pickDensity,
  plantOf,
  productColour,
  productsOf,
  qualityText,
  qualityWords,
  type Ran,
  setCell,
  setDensity,
  setPlant,
  setTo,
  sourcesOf,
  togetherOf,
  washedAt,
  washWith,
  when,
} from './blendSums';
import { fmt } from './format';
import type { PathEdit } from './SchedulePath';
import { useChart } from './ScheduleResults';

/** The Plant table as its page reads it; null with none. */
const plantRowsOf = (view: ScheduleSetupView) => {
  const t = partOf(view, 'plant');
  return t ? { t, rows: wide(t, PLANT_COLUMNS) } : null;
};
export const hasPlant = (view: ScheduleSetupView) => !!partOf(view, 'plant');

/** What a new Plant table starts with: a density its table's plant was worked at, where it has one. */
const startsWith = (blend: BlendView | null) => (blend?.plant?.densities.length ? `one of ${blend.plant.name}'s densities` : 'one density of 1.45');
/** A plant added: its own table with a first row. On a table with a plant of its own, that's what it runs by. */
export const AddPlant = ({ view, blend, edit }: { view: ScheduleSetupView; blend: BlendView | null; edit: PathEdit }) => (
  <PanelButton variant="default" onClick={() => void edit.run('schedule.make_part', { schedule: view.id, part: 'plant' })} title={`Starts with ${startsWith(blend)}, a day the shortest campaign, 4 density changes a month and 800 t/h: change them on Plant`} data-slot="blend-add-plant">
    {blend?.plant ? 'Plan its campaigns' : 'Add a plant'}
  </PanelButton>
);
/** What the scenario has with no Plant table of its own. */
export const noPlantWords = (view: ScheduleSetupView, blend: BlendView | null) =>
  blend?.plant?.used ? `This is the most ${blend.plant.name}'s densities make. ${view.name} has no feed rate or campaign rules yet, so it isn't what it can run.` : `${view.name} has no plant, so this is only the most its coal allows.`;

// ---- On Result -------------------------------------------------------------------------------------------------------

/** Coal too little for the shortest campaign, so left unwashed, and where to put it with other coal. */
export function NotWashed({ view, blend, at }: { view: ScheduleSetupView; blend: BlendView; at: number | null }) {
  const plant = plantRowsOf(view);
  const shortest = plant ? plantOf(plant.rows).shortest : '';
  const left = useMemo(() => notWashed(blend, at, Number(shortest) || 0), [blend, at, shortest]);
  // With a feed rate it waits on its pile until there's enough of it.
  if (blend.rated || !left.length) return null;
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-not-washed" data-groups={left.length} data-tonnes={left.reduce((a, g) => a + g.tonnes, 0)}>
      <span className="min-w-60 flex-1">
        Under {shortest} day{Number(shortest) === 1 ? '' : 's'} of coal, so not washed: {notWashedWords(left, blend.state.by, at !== null)}.
      </span>
      <PanelButton onClick={() => showBlendSheet('plant')} title="Washed together, on Plant: which coal goes through with which" data-slot="blend-wash-together">
        Wash it with other coal
      </PanelButton>
    </div>
  );
}

const SHADES = ['#e4e8ed', '#c3cad3', '#9da8b5', '#7f8b99', '#66717f', '#4f5964'];
const SHADES_DARK = ['#333b46', '#4f5964', '#66717f', '#7f8b99', '#9da8b5', '#c3cad3'];
const ROW = 32;
const TOP = 40;
const FOOT = 26;
type Api = { value: (i: number) => number; coord: (v: number[]) => number[] };

function campaignHtml(blend: BlendView, c: Ran): string {
  const lot = (l: Ran['lots'][number], j: number) => `${escaped(l.product)}${c.second_density === null ? '' : ` at ${cutOf(c, j)}`}: ${kt(l.tonnes)}${blend.qualities.map((q, k) => `, ${escaped(qualityWords(q.name))} ${qualityText(q.name, l.qualities[k] ?? null)}`).join('')}`;
  return [`<b>${escaped(c.group || 'All the coal')}</b> at ${setTo(c)}`, `${c.from} to ${c.to}, ${c.days.toFixed(1)} ${blend.rated ? 'running ' : ''}days, ${kt(c.fed)} fed`, ...c.lots.map(lot)].join('<br/>');
}

/** The plant's Gantt: a row a feed group, each campaign in the colour of what it makes, two products one over the other;
 * the density it's set to along the top. Over the run a click picks the period; in one, each campaign says its tonnes. */
export function PlantGantt({ blend, at, onPick, colours }: { blend: BlendView; at: number | null; onPick: (k: number) => void; colours: BlendColours }) {
  const ran = useMemo(() => campaignsOf(blend, at), [blend, at]);
  const rows = useMemo(() => groupsWashed(blend), [blend]);
  // Every setting of the run, so a density keeps its grey whichever period is picked.
  const sets = useMemo(() => [...new Set(campaignsOf(blend, null).map(setTo))].sort(), [blend]);
  const runs = useMemo(() => densityRuns(ran), [ran]);
  // Days with no hours, and in a picked period the time after its last campaign: with no feed rate there's neither.
  const greys = useMemo(() => {
    const day = 86_400_000;
    return (at === null ? blend.periods : blend.periods.slice(at, at + 1)).flatMap((p) => {
      if (!p.run) return [];
      const shut = p.run.shut.map(([a, b]) => ({ from: when(a), to: when(b) + day, words: at === null ? 'Shut' : 'Shutdown', off: true }));
      if (at === null) return shut;
      // Idle is what's left between its last campaign, or its start, and its end, less any days shut.
      let from = Math.max(when(p.from), ...p.campaigns.map((c) => when(c.to)));
      const idle: typeof shut = [];
      for (const s of [...shut, { from: when(p.to) + day, to: when(p.to) + day, words: '', off: true }].sort((a, b) => a.from - b.from)) {
        if (s.from - from > day / 24) idle.push({ from, to: s.from, words: 'Idle', off: false });
        from = Math.max(from, s.to);
      }
      return [...shut, ...idle];
    });
  }, [blend, at]);
  const now = useRef({ blend, at, onPick });
  now.current = { blend, at, onPick };
  const { box, chart } = useChart((c) => {
    c.getZr().on('click', (e: { offsetX: number }) => {
      const { blend: b, at: one, onPick: pick } = now.current;
      if (one !== null) return;
      const t = Number(c.convertFromPixel({ xAxisIndex: 0 }, e.offsetX));
      const k = b.periods.findIndex((p) => t >= when(p.from) && t < when(p.to) + 86_400_000);
      if (k >= 0) pick(k);
    });
  });
  const height = TOP + rows.length * ROW + FOOT;
  useEffect(() => {
    const [c, el] = [chart.current, box.current];
    if (!c || !el) return;
    c.resize();
    const muted = cssColour(el, '--muted-foreground', '#777');
    const ink = cssColour(el, '--foreground', '#222');
    const rule = cssColour(el, '--border', '#ddd');
    const dark = colours === COLOURS_DARK;
    const shades = dark ? SHADES_DARK : SHADES;
    const shown = at === null ? blend.periods : blend.periods.slice(at, at + 1);
    const [from, to] = [when(shown[0].from), when(shown[shown.length - 1].to) + 86_400_000];
    const left = Math.min(170, Math.max(64, ...rows.map((r) => (r || 'All of it').length * 6.6 + 12)));
    const colour = (name: string) => productColour(colours, blend.products.findIndex((p) => p.name === name));
    const width = (api: Api, y: number) => {
      const [a, b] = [api.coord([api.value(0), y]), api.coord([api.value(1), y])];
      return { x: a[0], y: a[1], w: b[0] - a[0] };
    };
    c.setOption(
      {
        animation: false,
        useUTC: true,
        tooltip: { trigger: 'item', enterable: false },
        title: { text: 'Density', left: 0, top: 15, padding: 0, textStyle: { color: muted, fontSize: 12, fontWeight: 'normal' } },
        grid: { left, right: 10, top: TOP, bottom: FOOT },
        xAxis: { type: 'time', min: from, max: to, axisTick: { show: false }, axisLine: { lineStyle: { color: rule } }, splitLine: { show: true, lineStyle: { color: rule } }, axisLabel: { color: muted, fontSize: 11, hideOverlap: true, formatter: (v: number) => (at === null && new Date(v).getUTCDate() === 1 ? dayWords(v).slice(2) : dayWords(v, false)) } },
        yAxis: { type: 'category', data: rows.map((r) => r || 'All of it'), inverse: true, axisTick: { show: false }, axisLine: { show: false }, splitLine: { show: true, lineStyle: { color: rule } }, axisLabel: { color: ink, fontSize: 12, width: left - 10, overflow: 'truncate' } },
        series: [
          {
            type: 'custom',
            encode: { x: [0, 1] },
            data: greys.map((g) => [g.from, g.to, 0]),
            tooltip: { formatter: (p: { dataIndex: number }) => (greys[p.dataIndex] ? `${greys[p.dataIndex].words}<br/>${dayWords(greys[p.dataIndex].from)} to ${dayWords(greys[p.dataIndex].to - 1)}` : '') },
            renderItem: (params: { dataIndex: number }, api: Api) => {
              const g = greys[params.dataIndex];
              const { x, w } = width(api, 0);
              const high = rows.length * ROW;
              const words = w > g.words.length * 7 + 6 ? [{ type: 'text', silent: true, style: { text: g.words, x: x + w / 2, y: TOP + high / 2, fill: muted, fontSize: 12, align: 'center', verticalAlign: 'middle' } }] : [];
              return { type: 'group', children: [{ type: 'rect', shape: { x, y: TOP, width: Math.max(1, w), height: high }, style: { fill: g.off ? (dark ? '#3d4550' : '#d5dae0') : dark ? '#262c34' : '#f1f3f5' } }, ...words] };
            },
          },
          {
            type: 'custom',
            encode: { x: [0, 1], y: 2 },
            data: ran.map((r) => [when(r.from), when(r.to), rows.indexOf(r.group)]),
            tooltip: { formatter: (p: { dataIndex: number }) => (ran[p.dataIndex] ? campaignHtml(blend, ran[p.dataIndex]) : '') },
            renderItem: (params: { dataIndex: number }, api: Api) => {
              const r = ran[params.dataIndex];
              const { x, y, w } = width(api, api.value(2));
              const wide = Math.max(1.5, w - 1);
              const h = ROW - 10;
              const first = r.lots.length > 1 ? Math.round(h * 0.58) : h;
              const bar = (top: number, tall: number, name: string) => ({ type: 'rect', shape: { x, y: y - h / 2 + top, width: wide, height: tall, r: 2 }, style: { fill: colour(name) } });
              const words = at !== null && r.lots.length && w > 52 ? [{ type: 'text', silent: true, style: { text: kt(r.lots[0].tonnes), x: x + wide / 2, y: y - h / 2 + first / 2, fill: '#fff', fontSize: 11, fontWeight: 600, align: 'center', verticalAlign: 'middle' } }] : [];
              return { type: 'group', children: [...r.lots.slice(0, 2).map((l, j) => (j ? bar(first + 1, h - first - 1, l.product) : bar(0, first, l.product))), ...words] };
            },
          },
          {
            type: 'custom',
            encode: { x: [0, 1] },
            data: runs.map((r) => [r.from, r.to, 0]),
            tooltip: { formatter: (p: { dataIndex: number }) => (runs[p.dataIndex] ? `Washed at ${runs[p.dataIndex].set}<br/>${dayWords(runs[p.dataIndex].from)} to ${dayWords(runs[p.dataIndex].to)}` : '') },
            renderItem: (params: { dataIndex: number }, api: Api) => {
              const r = runs[params.dataIndex];
              const { x, w } = width(api, 0);
              const k = sets.indexOf(r.set) % shades.length;
              const words = w > r.set.length * 7 + 8 ? [{ type: 'text', silent: true, style: { text: r.set, x: x + w / 2, y: 22, fill: k > 2 === dark ? '#1b1f24' : '#fff', fontSize: 11, align: 'center', verticalAlign: 'middle' } }] : [];
              return { type: 'group', children: [{ type: 'rect', shape: { x, y: 13, width: Math.max(1, w - 1), height: 18, r: 2 }, style: { fill: shades[k] } }, ...words] };
            },
          },
        ],
      },
      { notMerge: true },
    );
  }, [blend, at, ran, runs, greys, rows, sets, colours, height]);
  return (
    <BlendCard slot="blend-plant" title="The plant" small="a row a feed group, coloured by what each campaign makes">
      {rows.length === 0 && <p className="text-muted-foreground">No campaigns: nothing washes at its densities and rules.</p>}
      <div ref={box} className={rows.length === 0 ? 'hidden' : at === null ? 'w-full cursor-pointer' : 'w-full'} style={{ height }} role="img" aria-label="The plant's campaigns by feed group; Campaigns, below, has them as rows" data-slot="blend-plant-gantt" data-campaigns={ran.length} data-groups={rows.length} data-runs={runs.length} data-shut={greys.filter((g) => g.off).length} data-idle={greys.filter((g) => !g.off).length} />
    </BlendCard>
  );
}

/** What a product loses on the way from the ideal to the plan: to the plant's densities, to its campaign rules, then, with a
 * feed rate, to its hours, its piles and the trains. On its table's plant, the first is to the best that plant makes. */
export function PlanSteps({ blend, made, k, colours }: { blend: BlendView; made: MadeSum; k: number; colours: BlendColours }) {
  const { plan, plant } = made;
  const all = answersOf(blend);
  const words = answerWords(blend);
  // None by any of them is said once, under it.
  if ((!plan && !plant) || Math.max(made.tonnes, plant?.tonnes ?? 0, plan?.tonnes ?? 0) <= 0) return null;
  const rules = plan?.byRules ?? null;
  const top = Math.max(made.tonnes, plant?.tonnes ?? 0, plan?.atDensities ?? 0, rules ?? 0, plan?.tonnes ?? 0, 1);
  const before = plant?.tonnes ?? plan?.atDensities ?? 0;
  const bar = (words: string, t: number, colour: string) => (
    <>
      <span>{words}</span>
      <i className="block h-3 min-w-px rounded-sm" style={{ width: `${(100 * t) / top}%`, background: colour }} />
      <span className="text-right tabular-nums">{kt(t)}</span>
    </>
  );
  const cost = (words: string) => <span className="col-start-2 col-end-4 text-muted-foreground">{words}</span>;
  return (
    <div className="grid grid-cols-[6.25rem_minmax(0,1fr)_4rem] items-center gap-x-2 gap-y-0.5 pb-2.5" data-slot="blend-plan-steps" data-ideal={made.tonnes} data-plant={plant?.tonnes ?? ''} data-at-densities={plan?.atDensities ?? ''} data-by-rules={rules ?? ''} data-plan={plan?.tonnes ?? ''}>
      {bar(words.ideal, made.tonnes, paleColour(colours, k))}
      {cost(costWords(plant ? "The plant's cuts and losses" : 'The densities', made.tonnes, before))}
      {plant ? bar(words.plant, plant.tonnes, answerColour(colours, k, all, 'plant')) : bar('Its densities', before, paleColour(colours, k))}
      {plan && cost(costWords('The campaign rules', before, rules ?? plan.tonnes))}
      {rules !== null && bar('Its campaigns', rules, paleColour(colours, k))}
      {plan && rules !== null && cost(costWords('Hours, piles and trains', rules, plan.tonnes))}
      {plan && bar(words.plan, plan.tonnes, productColour(colours, k))}
    </div>
  );
}

/** What of the coal the plant's best washes at each density, as a share of what was dug. */
export function WashedAt({ blend, sum }: { blend: BlendView; sum: BlendSum }) {
  const rows = washedAt(blend, sum);
  if (!rows.length) return null;
  const top = Math.max(1, ...rows.map((r) => r.share));
  return (
    <BlendCard slot="blend-washed-at" title="Densities it would wash at" small="share of the coal">
      <div className="grid grid-cols-[6.25rem_minmax(0,1fr)_3rem] items-center gap-x-2 gap-y-1.5">
        {rows.map((r) => (
          <div key={r.words} className="contents" title={`${kt(r.tonnes)} of coal`} data-slot="blend-washed-row" data-at={r.words} data-tonnes={r.tonnes}>
            <span className="tabular-nums">{r.words}</span>
            <i className={`block h-3 min-w-px rounded-sm ${r.washed ? 'bg-primary' : 'bg-muted-foreground/40'}`} style={{ width: `${(100 * r.share) / top}%` }} />
            <span className="text-right tabular-nums">{r.share > 0 && r.share < 0.5 ? 'under 1' : Math.round(r.share)} %</span>
          </div>
        ))}
      </div>
      <p className="pt-2.5 text-muted-foreground">Each source is split between them where that makes the most.</p>
    </BlendCard>
  );
}

/** Rows drawn at once: a run of a century has thousands, and a period picked has a few. */
const MOST = 400;

export function Campaigns({ blend, at, where, colours }: { blend: BlendView; at: number | null; where: string; colours: BlendColours }) {
  const ran = useMemo(() => campaignsOf(blend, at), [blend, at]);
  const shown = ran.slice(0, MOST);
  return (
    <BlendCard slot="blend-campaigns" title="Campaigns" small={`${fmt(ran.length)} in ${where}`} flush>
      <div className="max-h-80 overflow-auto">
        <table className="w-full text-xs" data-rows={ran.length}>
          <thead className="sticky top-0 bg-card">
            <tr className="border-b border-border">
              <th className={TH}>From</th>
              <th className={THN}>Days</th>
              <th className={TH}>Feed group</th>
              <th className={TH}>Density</th>
              <th className={TH}>Into</th>
              <th className={THN}>Fed, t</th>
              <th className={THN}>Made, t</th>
              <th className={THN}>Yield, %</th>
              {blend.qualities.map((q) => (
                <th key={q.name} className={THN}>
                  {qualityWords(q.name)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {shown.map((c, n) =>
              c.lots.map((l, j) => (
                <tr key={`${n}:${j}`} className={j === c.lots.length - 1 ? 'border-b border-border/60' : ''} data-slot="blend-campaign-row" data-group={c.group}>
                  <td className={TD} title={j ? undefined : `${c.from} to ${c.to}`}>
                    {j ? '' : dayWords(when(c.from))}
                  </td>
                  <td className={TDN}>{j ? '' : c.days.toFixed(1)}</td>
                  <td className={TD}>{j ? '' : c.group || 'All of it'}</td>
                  <td className={`${TD} tabular-nums`}>{j ? `then ${cutOf(c, j)}` : c.density}</td>
                  <td className={TD}>
                    <Swatch colour={productColour(colours, blend.products.findIndex((p) => p.name === l.product))} />
                    {l.product}
                  </td>
                  <td className={TDN}>{j ? '' : fmt(c.fed)}</td>
                  <td className={TDN}>{fmt(l.tonnes)}</td>
                  <td className={TDN}>{c.fed > 0 ? Math.round((100 * l.tonnes) / c.fed) : '–'}</td>
                  {blend.qualities.map((q, k) => (
                    <td key={q.name} className={TDN}>
                      {qualityText(q.name, l.qualities[k] ?? null)}
                    </td>
                  ))}
                </tr>
              )),
            )}
          </tbody>
        </table>
      </div>
      <p className="px-3 py-2 text-muted-foreground">
        {ran.length > MOST && `The first ${MOST} of ${fmt(ran.length)}: pick a ${oneOf(blend.state.by)} for its own, or Its tables, on the ribbon, for all. `}A product meets its limits over the {oneOf(blend.state.by)}, mixed on its stockpile. One campaign may be over.{blend.rated && ' Days are the days the plant runs, its shutdowns out.'}
      </p>
    </BlendCard>
  );
}

// ---- The Plant sheet -------------------------------------------------------------------------------------------------

export function PlantSheet({ view, blend, ran, edit }: { view: ScheduleSetupView; blend: BlendView | null; ran: boolean; edit: PathEdit }) {
  const [root, colours] = useColours();
  const [adding, setAdding] = useState(false);
  const held = plantRowsOf(view);
  const feed = partOf(view, 'feed');
  if (!held)
    return (
      <BlendCard slot="blend-no-plant" title="The plant">
        <div className="flex flex-wrap items-center gap-3">
          <span className="min-w-60 flex-1">
            {blend?.plant ? `${view.name} has no feed rate or campaign rules for ${blend.plant.name}.` : `${view.name} has no plant.`} A new one starts with {startsWith(blend)}, a day the shortest campaign, 4 density changes a month and 800 t/h.
          </span>
          <AddPlant view={view} blend={blend} edit={edit} />
        </div>
      </BlendCard>
    );
  const { t, rows } = held;
  const plant = plantOf(rows);
  const write = (next: (r: typeof rows) => string[][]) => void edit.write(t, (now) => next({ columns: rows.columns, rows: now }), PLANT_COLUMNS);
  const one = plant.densities.length < 2;
  const rated = Number(plant.rate) > 0;
  const table = (part: string) => {
    const x = partOf(view, part);
    return x ? wide(x, []) : null;
  };
  const [calendars, downtime] = [table('calendars'), table('downtime')];
  const calendar = calendarOf(calendars, plant.calendar);
  const hours = hoursOf(calendars, plant.calendar, blend?.periods[0]?.from ?? '');
  const shut = shutdownsOf(downtime, calendar ?? plant.calendar);
  const shared = (role: 'calendars' | 'downtime') => {
    const p = view.parts.find((x) => x.part === role);
    return p?.id && !p.gone ? (
      <TextButton onClick={() => focusInput(role, p.id as string, view.id)} title={role === 'calendars' ? 'The shared calendars, their rows edited there' : 'The shared downtime: a row to the calendar, or to Plant for the plant alone'} data-slot={`blend-plant-${role}`}>
        Edit
      </TextButton>
    ) : null;
  };
  // On its table's own plant the densities are picked from those it was worked at, unless a limit leaves that plant out.
  const products = partOf(view, 'products');
  const on = blend?.plant && !(products && pastAsh(productsOf(wide(products, PRODUCT_COLUMNS)))) ? blend.plant : null;
  const listed = (d: string) => !!on?.densities.some((x) => Math.abs(x - Number(d)) < 1e-6);
  const otherSold = on?.sold.filter((x) => plant.product && Math.abs(x - Number(plant.product)) > 0.005) ?? [];
  const box = (key: 'rate' | 'rom' | 'product' | 'rejects' | 'cost', label: string, placeholder: string, unit: string) => (
    <>
      <span className="w-20" {...(key === 'rate' || key === 'cost' ? saidCell('plant', t, key === 'rate' ? 'feed rate' : 'wash cost') : {})}>
        <Box value={plant[key]} label={label} placeholder={placeholder} onCommit={(w) => write((r) => setPlant(r, { [key]: w }))} />
      </span>
      <span className="text-muted-foreground">{unit}</span>
    </>
  );
  return (
    <div ref={root} className="flex flex-col gap-3" data-slot="blend-plant-sheet" data-densities={plant.densities.join()} data-shortest={plant.shortest} data-changes={plant.changes} data-two={plant.two ? 'yes' : 'no'} data-rate={plant.rate} data-cost={plant.cost} data-calendar={calendar ?? ''} data-moisture={[plant.rom, plant.product, plant.rejects].join()}>
      {t.own_rows && (
        <BlendCard slot="blend-plant-hours" title="Rate and hours" small={`belongs to ${view.name}, copied with it`} flush>
          <Line label="Feed rate" small="coal fed an hour it runs" slot="rate">
            {box('rate', 'The feed rate, t/h', 'none', 't/h')}
            {!rated && <span className="text-muted-foreground">Without one, each {oneOf(blend?.state.by ?? 'month')}'s coal is all washed in it.</span>}
          </Line>
          {rated && (
            <>
              <Line label="Calendar" small="picked from the shared ones, as a digger's is" slot="calendar">
                <Select className="h-6 w-56" aria-label="The plant's calendar" value={calendars && calendarsIn(calendars).find((c) => alike(c, plant.calendar)) ? calendar ?? '' : plant.calendar} onChange={({ target: { value } }) => write((r) => setPlant(r, { calendar: value }))}>
                  <option value="">{calendar && !plant.calendar ? `${calendar || 'the calendar'}, the only one` : 'pick a calendar'}</option>
                  {[...new Set([...(calendars ? calendarsIn(calendars) : []), ...(plant.calendar && !calendar ? [plant.calendar] : [])])].filter(Boolean).map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </Select>
                {hours && <span className="text-muted-foreground">{hoursWords(hours)}</span>}
                {shared('calendars')}
              </Line>
              <Line label="Shutdowns" small="from the shared Downtime" slot="shutdowns">
                <span>{shut.length ? shut.slice(0, 6).join('; ') : 'none'}</span>
                {shut.length > 6 && <span className="text-muted-foreground">and {shut.length - 6} more</span>}
                {shared('downtime')}
              </Line>
              {hours && (
                <Line label="So it washes" small="coal on the ROM moisture" slot="washes">
                  {kt(Number(plant.rate) * hours.run)} a day <span className="text-muted-foreground">{kt(Number(plant.rate) * hours.run * 30)} in a 30-day month</span>
                </Line>
              )}
            </>
          )}
          <Line label="Wash cost" small="$ a tonne of ROM coal fed" slot="cost">
            {box('cost', 'What washing a ROM tonne costs, $', '0', '$ a ROM tonne')}
          </Line>
        </BlendCard>
      )}
      {t.own_rows ? (
        <BlendCard slot="blend-plant-rules" title="Campaigns" flush>
          {on && (
            <Line label="Standard densities" small={`those ${on.name} was worked at`} slot="densities">
              {on.densities.map((d) => {
                const ticked = plant.densities.some((x) => Math.abs(Number(x) - d) < 1e-6);
                return (
                  <Check key={d} checked={ticked} disabled={ticked && plant.densities.filter(listed).length < 2} onChange={(yes) => write((r) => pickDensity(r, on.densities, d, yes))} label={`The plant may be set to ${d}`}>
                    <span className="tabular-nums" data-slot="blend-density" data-density={d} data-on={ticked ? 'yes' : 'no'}>
                      {d.toFixed(2)}
                    </span>
                  </Check>
                );
              })}
              {plant.densities.filter((d) => !listed(d)).map((d) => (
                <span key={d} className="text-warning" data-slot="blend-density-unlisted">
                  {d} isn't one of them: tick those to use.
                </span>
              ))}
              {on.waiting.length > 0 && <span className="text-muted-foreground">{on.waiting.map((d) => d.toFixed(2)).join(', ')} once its table is run again.</span>}
            </Line>
          )}
          {!on && <Line label="Standard densities" small="what it can be set to" slot="densities">
            {plant.densities.map((d, k) => (
              <span key={`${k}:${d}`} className="w-20" {...saidCell('plant', t, 'density', { density: d })}>
                <Box value={d} label={`Density ${k + 1}`} onCommit={(w) => write((r) => setDensity(r, k, w))} />
              </span>
            ))}
            {adding ? (
              <span className="w-20" onBlur={() => setAdding(false)}>
                <Box value="" label="A new density" placeholder="1.6" onCommit={(w) => w && write((r) => addDensity(r, w))} />
              </span>
            ) : (
              <PanelButton row onClick={() => setAdding(true)} title="Another density it can be set to" data-slot="blend-add-density">
                <Plus className="size-3" /> Density
              </PanelButton>
            )}
            {!one && <span className="text-muted-foreground">Empty one to take it out.</span>}
          </Line>}
          <Line label="Shortest campaign" small={rated ? 'running days' : 'days'} slot="shortest">
            <span className="w-20" {...saidCell('plant', t, 'shortest campaign')}>
              <Box value={plant.shortest} label="The shortest campaign, days" placeholder="none" onCommit={(w) => write((r) => setPlant(r, { shortest: w }))} />
            </span>
          </Line>
          <Line label="Most density changes" small="a month" slot="changes">
            <span className="w-20" {...saidCell('plant', t, 'most changes')}>
              <Box value={plant.changes} label="The most density changes a month" placeholder="no limit" onCommit={(w) => write((r) => setPlant(r, { changes: w }))} />
            </span>
          </Line>
          <Line label="Products a wash" small="2 washes the sinks again, heavier" slot="two">
            {one ? <span className="text-muted-foreground">1. Two need a second density.</span> : <Choice value={plant.two ? '2' : '1'} options={['1', '2'] as const} onChange={(v) => (v === '2') !== plant.two && write((r) => setPlant(r, { two: v === '2' }))} label="One product from a wash, or a second from its sinks washed again" />}
          </Line>
        </BlendCard>
      ) : (
        <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>
      )}
      {feed && (
        <BlendCard slot="blend-together" title="Washed together" small={rated ? 'feed groups, kept on Feed; each has a ROM pile' : 'feed groups, kept on Feed'} flush>
          {feed.rows.map((row, r) => (row.some((w) => w.trim()) ? <FeedGroup key={r} view={view} t={feed} r={r} edit={edit} blend={blend} /> : null))}
        </BlendCard>
      )}
      {t.own_rows && rated && (
        <BlendCard slot="blend-plant-moisture" title="Moisture" small="total, %" flush>
          <Line label="ROM coal" small="as the reserves report it" slot="rom">
            {box('rom', "The ROM coal's moisture, %", '9', '%')}
          </Line>
          <Line label="Products" small="as railed" slot="product">
            {box('product', "The products' moisture, %", '10', '%')}
            {on && otherSold.length > 0 && (
              <span className="text-muted-foreground" data-slot="blend-moisture-other">
                {on.name}'s numbers have {otherSold.join(' and ')} %. This one is used.
              </span>
            )}
          </Line>
          <Line label="Rejects" small="" slot="rejects">
            {box('rejects', "The rejects' moisture, %", '20', '%')}
          </Line>
        </BlendCard>
      )}
      {blend?.planned && blend.state.blended && <Makes blend={blend} colours={colours} />}
      {!ran && <p className="text-muted-foreground">{view.name} has not been run, so there is no coal to plan yet.</p>}
      <div className="flex flex-wrap items-center gap-3">
        <PanelButton onClick={() => void edit.run('schedule.set', { schedule: view.id, parts: { plant: null } })} title={`${view.name} goes back to ${blend?.plant?.used ? "the best of its plant's densities" : 'the ideal alone'}; one undo puts it back`} data-slot="blend-remove-plant">
          {on ? 'Take its rate and rules off' : 'Take the plant off'}
        </PanelButton>
        <TextButton onClick={() => openItem('case', t.id)} title="Its rows in a tab of its own on the Tables side">
          <SquareArrowOutUpRight className="size-3" /> Open {t.name} on Tables
        </TextButton>
      </div>
    </div>
  );
}

/** What the plant washes together of one process's coal: each source on its own or with others by name, or by a level,
 * field or grouping. Written in Feed's `feed group`. */
export function FeedGroup({ view, t, r, edit, blend }: { view: ScheduleSetupView; t: SetupTableView; r: number; edit: PathEdit; blend: BlendView | null }) {
  const w = wide(t, FEED_COLUMNS);
  const get = (name: string) => (t.rows[r]?.[w.columns.findIndex((c) => alike(c.name, name))] ?? '').trim();
  const words = get('feed group');
  const groups = togetherOf(words);
  const named = !words || groups.length > 0;
  const set = (value: string) => void edit.write(t, (rows) => setCell({ columns: w.columns, rows }, r, 'feed group', value), FEED_COLUMNS);
  const change = (to: (now: string) => string) => void edit.write(t, (rows) => changeCell({ columns: w.columns, rows }, r, 'feed group', to), FEED_COLUMNS);
  const made = partOf(view, 'groups');
  const at = made?.columns.findIndex((c) => alike(c.name, 'grouping')) ?? -1;
  const groupings = made && at >= 0 ? made.rows.map((x) => (x[at] ?? '').trim()) : [];
  const by = [...new Set([...(named ? [] : [words]), ...(view.table?.levels ?? []), ...groupings, ...(view.table?.words ?? [])].filter(Boolean))];
  const sources = [...new Set([...sourcesOf(blend, get('process')), ...groups.flat()])].filter((s, k, all) => all.findIndex((x) => alike(x, s)) === k);
  const mine = (s: string) => groups.find((g) => g.some((x) => alike(x, s)))?.filter((x) => !alike(x, s)) ?? [];
  /** What a source could go with: each other group, or source on its own, once. */
  const others = (s: string) => {
    const out: { first: string; words: string }[] = [];
    for (const x of sources) {
      if (alike(x, s) || out.some((o) => o.words.split(' + ').some((y) => alike(y, x)))) continue;
      const with_ = [x, ...mine(x)].filter((y) => !alike(y, s));
      out.push({ first: x, words: with_.sort((a, b) => sources.indexOf(a) - sources.indexOf(b)).join(' + ') });
    }
    return out;
  };
  if (!t.own_rows) return <p className="p-3 text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  return (
    <div className="flex flex-col gap-2 border-b border-border/60 px-3 py-2 last:border-b-0" data-slot="blend-feed-group" data-process={get('process')} data-group={words}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="w-52 font-medium">{get('process') || 'Coal dug'}</span>
        <Select className="h-6 w-72" aria-label={`What ${get('process')}'s coal is washed together by`} value={named ? '' : words} onChange={(e) => set(e.target.value)}>
          <option value="">each on its own, or as picked below</option>
          {by.map((n) => (
            <option key={n} value={n}>
              by {n}
            </option>
          ))}
        </Select>
      </div>
      {named && sources.length > 1 && (
        <div className="grid gap-x-6 gap-y-1.5" style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(19rem, 1fr))' }}>
          {sources.map((s) => {
            const with_ = mine(s);
            const offered = others(s);
            const now = with_.length ? (offered.find((o) => o.words.split(' + ').some((x) => with_.some((y) => alike(x, y))))?.first ?? '') : '';
            return (
              <label key={s} className="flex items-center gap-2">
                <span className="w-24 truncate" title={s}>
                  {s}
                </span>
                <Select className="h-6 min-w-0 flex-1" aria-label={`What ${s} is washed with`} value={now} onChange={(e) => {
                    const other = e.target.value || null;
                    change((now) => washWith(now, s, other, sources));
                  }} data-slot="blend-wash-with" data-source={s}>
                  <option value="">on its own</option>
                  {offered.map((o) => (
                    <option key={o.first} value={o.first}>
                      with {o.words}
                    </option>
                  ))}
                </Select>
              </label>
            );
          })}
        </div>
      )}
      {named && sources.length < 2 && <span className="text-muted-foreground">Once it's blended, each source can be put with another here.</span>}
    </div>
  );
}
