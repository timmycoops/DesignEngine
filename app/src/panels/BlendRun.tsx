/**
 * The plant's run on the Blend page (decision 0135, CB4; as pictured on its prototype, 26 December): the coal it washes
 * against its hours, its piles and the trains by period with what held it back, coal the piles have no room for, a
 * product's pile, and the mass balance. And the Stockpiles sheet: what's on each pile at the start, its room, the most
 * railed a month, and what each came to. Shown only where the plant has a feed rate. Its sums are `runSums.ts`.
 */
import { SquareArrowOutUpRight, X } from 'lucide-react';
import { type ReactNode, useMemo } from 'react';
import { type BlendView, scheduleSetup, type ScheduleSetupView } from '@/bridge';
import { amountsAxis, escaped, inkAt, namesAxis, tipAt } from '@/design-system/chart';
import { BarRows, Card, Figure, PanelButton, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { showBlendSheet } from '@/workspace/blendSheet';
import { useOpenTable } from '@/workspace/useOpenTable';
import { numberCell, saidCell } from './caseSums';
import { alike, Box, FEED_COLUMNS, partOf, PeriodChart, PRODUCT_COLUMNS, STOCKPILE_COLUMNS, Swatch, TD, TDN, TH, THN, useColours, wide } from './blendKit';
import { balanceOf, type BalanceRow, groupsOf, HELD_WORDS, leadWords, overRoom, overWords, pileGiven, type PileKind, pilesLead, pilesOf, type PileSum, removeRow, setPile, setTrains, shutWords, strayPiles, trainsOf } from './runSums';
import { Words } from './ScheduleTrucks';
import { answerIn, type BlendColours, COLOURS_DARK, oneOf, productColour, productsOf, type Rows, sumOf } from './blendSums';
import { fmt, kt, periodWords } from './format';
import type { BlendHeld } from './ScheduleBlend';
import type { PathEdit } from './SchedulePath';

/** The greys of coal washed and coal waiting, and each reason's ink and ground. */
interface RunColours {
  washed: string;
  waiting: string;
  over: string;
  room: string;
  held: Record<string, [string, string]>;
}
const LIGHT: RunColours = { washed: '#6b7785', waiting: '#a9b2bd', over: '#c0573f', room: '#a3341f', held: { Hours: ['#8a4b00', '#fbeccb'], Coal: ['#46505c', '#e4e8ed'], Trains: ['#8c2f1d', '#f8e2dc'], Kept: ['#1f5a8a', '#dcebf7'] } };
const DARK: RunColours = { washed: '#9da8b5', waiting: '#66717f', over: '#d9735a', room: '#e58a74', held: { Hours: ['#f6cf87', '#4d3913'], Coal: ['#c9d0d8', '#363e49'], Trains: ['#f3b3a3', '#54281d'], Kept: ['#a9d1f0', '#1d3d57'] } };
const runColours = (colours: BlendColours) => (colours === COLOURS_DARK ? DARK : LIGHT);

// ---- On Result -------------------------------------------------------------------------------------------------------

export const RunLead = ({ blend }: { blend: BlendView }) => (
  <p className="max-w-[78ch] text-base" data-slot="blend-lead">
    {leadWords(blend, !blend.valued)}
  </p>
);

/** The ROM piles with more coal than they've room for; the pit isn't held back for it, so it's said. */
export function OverRoom({ blend }: { blend: BlendView }) {
  const said = useMemo(() => overWords(blend), [blend]);
  if (!said) return null;
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-over-room">
      <span className="min-w-60 flex-1">More coal than the ROM piles hold: {said}.</span>
      <PanelButton onClick={() => showBlendSheet('stockpiles')} data-slot="blend-open-stockpiles">
        Open the stockpiles
      </PanelButton>
    </div>
  );
}

/** The room the panels' names take at the left. */
const NAMES = 134;
const HIGH = 74;
const GAP = 18;
type Api = { value: (i: number) => number; coord: (v: number[]) => number[]; size: (v: number[]) => number[] };

function runHtml(blend: BlendView, k: number): string {
  const p = blend.periods[k];
  const run = p?.run;
  if (!run) return '';
  const rom = run.piles.filter((x) => x.kind === 'ROM');
  return [
    `<b>${escaped(periodWords(p.label))}</b>`,
    `Washed ${kt(run.washed)}, hours for ${kt(run.could_wash)}`,
    ...(run.shut.length ? [`Shut ${escaped(shutWords(run.shut))}`] : []),
    `ROM piles ${kt(rom.reduce((a, x) => a + x.end, 0))} at the end`,
    ...run.piles.filter((x) => x.kind === 'Product').map((x) => `${escaped(x.name)}: made ${kt(x.into)}, railed ${kt(x.out)}, pile ${kt(x.end)}`),
    `Held back by ${escaped(run.held.toLowerCase())}: ${HELD_WORDS[run.held] ?? ''}`,
  ].join('<br/>');
}

/** Coal washed against its hours, the ROM piles and the product piles at each period's end, one over another on the same
 * periods, and what held the plant back in each. */
export function RunPanels({ blend, at, onPick, colours }: { blend: BlendView; at: number | null; onPick: (k: number) => void; colours: BlendColours }) {
  const by = oneOf(blend.state.by);
  const option = useMemo(
    () => (el: HTMLElement) => {
      const ink = inkAt(el);
      const fontFamily = getComputedStyle(el).fontFamily;
      const c = runColours(colours);
      const runs = blend.periods.map((p) => p.run);
      const piles = (kind: string, k: number) => runs[k]?.piles.filter((p) => p.kind === kind) ?? [];
      const roms = runs.map((_, k) => piles('ROM', k).reduce((a, p) => a + p.end, 0));
      // One line for all of them only where every pile has a room; drawn only where they come near it, or it squashes the rest.
      const rooms = piles('ROM', runs.findIndex(Boolean)).map((p) => p.room);
      const room = rooms.length && rooms.every((r) => r !== null) ? rooms.reduce<number>((a, r) => a + (r as number), 0) : null;
      const dashed = room !== null && Math.max(...roms) > room * 0.5 ? room : null;
      const top = (n: number) => 6 + n * (HIGH + GAP);
      const pills = top(3) - 4;
      const names = [
        ['Coal washed', 'kt', 'line: its hours'],
        ['ROM piles', `kt at ${by} end`, dashed === null ? '' : 'dashed: room'],
        ['Product piles', `kt at ${by} end`, ''],
      ];
      const text = (words: string, y: number, bold = false) => ({ type: 'text', left: 0, top: y, silent: true, style: { text: words, fill: bold ? ink.words : ink.muted, fontSize: 12, fontWeight: bold ? 600 : 'normal', fontFamily } });
      const labels = blend.periods.map((p) => periodWords(p.label));
      const bar = (grid: number, name: string, colour: string, data: number[]) => ({ type: 'bar', name, stack: `s${grid}`, xAxisIndex: grid, yAxisIndex: grid, barMaxWidth: 34, barCategoryGap: '38%', data, itemStyle: { color: colour, borderColor: ink.ground, borderWidth: 0.5 } });
      return {
        graphic: [...names.flatMap(([a, b, d], n) => [text(a, top(n), true), text(b, top(n) + 17), ...(d ? [text(d, top(n) + 32)] : [])]), text('Held back by', pills + 2, true)],
        tooltip: tipAt((k) => runHtml(blend, k), 'none'),
        grid: [...[0, 1, 2].map((n) => ({ left: NAMES, right: 10, top: top(n), height: HIGH })), { left: NAMES, right: 10, top: pills, height: 18 }],
        xAxis: [0, 1, 2, 3].map((n) => namesAxis(ink, labels, { gridIndex: n, axisLine: { show: n < 3, lineStyle: { color: ink.line } }, label: { show: n === 3 } })),
        yAxis: [0, 1, 2, 3].map((n) => (n === 3 ? { type: 'value', gridIndex: n, min: 0, max: 1, show: false } : amountsAxis(ink, { gridIndex: n, splitNumber: 2, max: (v: { max: number }) => (n === 1 && dashed !== null ? Math.max(v.max, dashed) * 1.04 : v.max > 0 ? undefined : 1000), label: { showMaxLabel: n !== 1 || dashed === null, formatter: (v: number) => fmt(v / 1000, v !== 0 && Math.abs(v) < 5000 ? 1 : 0) } }))),
        series: [
          bar(0, 'Washed', c.washed, runs.map((r) => r?.washed ?? 0)),
          {
            type: 'custom',
            name: 'Its hours',
            silent: true,
            xAxisIndex: 0,
            yAxisIndex: 0,
            z: 5,
            data: runs.map((r, k) => [k, r?.could_wash ?? 0]),
            renderItem: (params: { dataIndex: number }, api: Api) => {
              if (!runs[params.dataIndex]) return null;
              const [x, y] = api.coord([api.value(0), api.value(1)]);
              const w = Math.min(40, api.size([1, 0])[0] * 0.8);
              return { type: 'rect', shape: { x: x - w / 2, y: y - 1, width: w, height: 2 }, style: { fill: ink.words } };
            },
          },
          { ...bar(1, 'ROM piles', c.waiting, roms), markLine: dashed === null ? undefined : { silent: true, symbol: 'none', label: { show: false }, lineStyle: { color: c.room, type: 'dashed', width: 1 }, data: [{ yAxis: dashed }] } },
          ...blend.products.map((p, n) => bar(2, p.name, productColour(colours, n), runs.map((_, k) => piles('Product', k).find((x) => x.name === p.name)?.end ?? 0))),
          {
            type: 'custom',
            name: 'Held back by',
            xAxisIndex: 3,
            yAxisIndex: 3,
            data: runs.map((_, k) => [k, 0.5]),
            renderItem: (params: { dataIndex: number }, api: Api) => {
              const held = runs[params.dataIndex]?.held;
              if (!held) return null;
              const [x, y] = api.coord([api.value(0), 0.5]);
              const each = api.size([1, 0])[0];
              const w = Math.min(Math.max(2, each - 3), 50);
              const [on, ground] = c.held[held] ?? c.held.Coal;
              const words = each > 50 ? held : each > 13 ? held[0] : '';
              return { type: 'group', children: [{ type: 'rect', shape: { x: x - w / 2, y: y - 9, width: w, height: 18, r: Math.min(9, w / 2) }, style: { fill: ground } }, ...(words ? [{ type: 'text', style: { text: words, x, y, fill: on, fontFamily, fontSize: 12, fontWeight: 600, align: 'center', verticalAlign: 'middle' } }] : [])] };
            },
          },
        ],
      };
    },
    [blend, colours, by],
  );
  return (
    <Card slot="blend-run" title="The plant and its piles" small={`pick a ${by} to see it closer`}>
      <PeriodChart blend={blend} at={at} onPick={onPick} height={6 + 3 * (HIGH + GAP) + 42} option={option} slot="blend-run-chart" left={NAMES} label={`Coal washed, stockpiles and what held the plant back, by ${by}; Table, below, has them as rows`} />
    </Card>
  );
}

/** A product's pile over what's picked: on it, made, railed and left. */
export function ProductPile({ blend, at, name }: { blend: BlendView; at: number | null; name: string }) {
  const p = useMemo(() => pilesOf(blend, at, 'Product').find((x) => x.name === name), [blend, at, name]);
  if (!p) return null;
  return (
    <div className="mb-2 grid grid-cols-4 gap-x-3 border-t border-border pt-2 tabular-nums" data-slot="blend-product-pile" data-product={name} data-start={p.start} data-made={p.into} data-railed={p.out} data-left={p.end}>
      {(
        [
          ['On the pile', p.start],
          ['Made', p.into],
          ['Railed', p.out],
          ['Left on it', p.end],
        ] as const
      ).map(([words, t]) => (
        <span key={words}>
          <span className="block text-muted-foreground">{words}</span>
          <b>{kt(t)}</b>
        </span>
      ))}
    </div>
  );
}

/** Every tonne in and out, its solids and its water: solids are what has to add up. */
export function MassBalance({ blend, at, where, colours }: { blend: BlendView; at: number | null; where: string; colours: BlendColours }) {
  const b = useMemo(() => balanceOf(blend, at), [blend, at]);
  if (!b) return null;
  const line = (r: BalanceRow, sum = false) => {
    const k = blend.products.findIndex((p) => p.name === r.what);
    const water = r.solids !== null && r.solids <= 1 && r.tonnes > 1;
    return (
      <tr key={r.what} className={sum ? 'border-t border-foreground/40 font-semibold' : 'border-b border-border/60'} data-slot="blend-balance-row" data-what={r.what} data-tonnes={r.tonnes}>
        <td className={TD}>
          {k >= 0 && <Swatch colour={productColour(colours, k)} />}
          {r.what}
        </td>
        <td className={TDN}>{fmt(r.tonnes)}</td>
        {b.wet && (
          <>
            <td className={TDN}>{r.moisture === null ? '' : `${fmt(r.moisture, Math.abs(r.moisture - Math.round(r.moisture)) < 0.05 ? 0 : 1)} %`}</td>
            <td className={TDN}>{water ? '–' : fmt(r.solids ?? 0)}</td>
            <td className={TDN}>{fmt(r.water ?? 0)}</td>
          </>
        )}
      </tr>
    );
  };
  const part = (words: string) => (
    <tr className="bg-muted/50 font-semibold text-muted-foreground">
      <td className={TD} colSpan={b.wet ? 5 : 2}>
        {words}
      </td>
    </tr>
  );
  return (
    <Card slot="blend-balance" title="Mass balance" small={`${where}, tonnes`} flush>
      <table className="w-full text-xs" data-ok={b.ok ? 'yes' : 'no'}>
        <thead>
          <tr className="border-b border-border">
            <th className={TH} />
            <th className={THN}>Tonnes</th>
            {b.wet && (
              <>
                <th className={THN}>Moisture</th>
                <th className={THN}>Solids</th>
                <th className={THN}>Water</th>
              </>
            )}
          </tr>
        </thead>
        <tbody>
          {part('In')}
          {b.into.map((r) => line(r))}
          {line(b.all.into, true)}
          {part('Out')}
          {b.out.map((r) => line(r))}
          {line(b.all.out, true)}
        </tbody>
      </table>
      <p className="px-3 py-2" data-slot="blend-balance-said">
        <span className={b.ok ? 'text-ok' : 'font-bold text-warning'}>{b.ok ? '✓' : '!'}</span> <b>{!b.ok ? "It doesn't add up." : b.wet ? 'Solids add up.' : 'Tonnes add up.'}</b>{' '}
        <span className="text-muted-foreground">{!b.ok ? `In and out are ${fmt(b.apart)} t apart.` : b.wet ? 'In equals out.' : "In equals out. No moistures are given on Plant, so every tonne is at the coal's own."}</span>
      </p>
    </Card>
  );
}

/** What each product comes to over the run, on the sheets that set up what makes it. */
export function Makes({ blend, colours }: { blend: BlendView; colours: BlendColours }) {
  const sum = useMemo(() => sumOf(blend, null), [blend]);
  const words = answerIn(blend);
  return (
    <Card slot="blend-plant-makes" title="What the run makes with it">
      <div className="grid gap-3" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(11rem, 1fr))' }}>
        {blend.products.map((p, k) => (
          <div key={p.name} data-slot="blend-plant-made" data-product={p.name} data-plan={sum.made[k].plan?.tonnes}>
            <Swatch colour={productColour(colours, k)} />
            {p.name}
            <Figure value={kt(sum.made[k].plan?.tonnes ?? 0)} under>
              {words.ideal} makes {kt(sum.made[k].tonnes)}
              {sum.made[k].plant && `, ${words.plant} ${kt(sum.made[k].plant.tonnes)}`}
            </Figure>
          </div>
        ))}
      </div>
      {blend.rated && <p className="mt-3 border-t border-border pt-2.5">{leadWords(blend)}</p>}
    </Card>
  );
}

// ---- The Stockpiles sheet --------------------------------------------------------------------------------------------

/** A label, what it means, and what it's set to: a row of the Plant and Stockpiles sheets. */
export const Line = ({ label, small, slot, children }: { label: string; small: string; slot: string; children: ReactNode }) => (
  <div className="grid grid-cols-[13rem_minmax(0,1fr)] items-center gap-3 border-b border-border/60 px-3 py-2 last:border-b-0" data-slot="blend-plant-line" data-line={slot}>
    <div>
      <div className="font-medium">{label}</div>
      <div className="text-muted-foreground">{small}</div>
    </div>
    <div className="flex flex-wrap items-center gap-2">{children}</div>
  </div>
);

/** A pile at each period's end against its room, which is dashed. */
function PileChart({ blend, pile, colour, colours, swatch }: { blend: BlendView; pile: PileSum; colour: string; colours: BlendColours; swatch?: string }) {
  const [W, H, FOOT] = [300, 86, 1];
  const c = runColours(colours);
  const periods = blend.periods.filter((p) => p.run);
  const most = Math.max(pile.room ?? 0, pile.most, 1) * 1.08;
  const each = W / Math.max(1, pile.ends.length);
  const y = (t: number) => H - FOOT - (t / most) * (H - FOOT - 2);
  const over = overRoom(pile.most, pile.room);
  const by = oneOf(blend.state.by);
  return (
    <div className="min-w-0" data-slot="blend-pile-chart" data-pile={pile.name} data-kind={pile.kind} data-over={over ? 'yes' : 'no'}>
      <div className="flex flex-wrap justify-between gap-x-2">
        <b>
          {swatch && <Swatch colour={swatch} />}
          {pile.name || 'All the coal'}
        </b>
        <span className={over ? 'font-semibold text-warning' : 'text-muted-foreground'}>
          {by}-end peak {kt(pile.most)}
          {pile.room !== null && ` of ${kt(pile.room)}`}
        </span>
      </div>
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" className="block h-[86px] w-full" role="img" aria-label={`${pile.name || 'The coal'} at each ${by}'s end; the table above has its peak and what's left`}>
        <line x1={0} x2={W} y1={H - FOOT / 2} y2={H - FOOT / 2} className="stroke-border" vectorEffect="non-scaling-stroke" />
        {pile.ends.map((t, k) => (
          <g key={k}>
            {t > 0.5 && <rect x={k * each + each * 0.12} width={each * 0.76} y={y(t)} height={H - FOOT - y(t)} fill={overRoom(t, pile.room) ? c.over : colour} />}
            <rect x={k * each} width={each} y={0} height={H} fill="transparent">
              <title>{`End of ${periodWords(periods[k]?.label ?? '')}: ${kt(t)}${pile.room === null ? '' : `, room for ${kt(pile.room)}`}`}</title>
            </rect>
          </g>
        ))}
        {pile.room !== null && <line x1={0} x2={W} y1={y(pile.room)} y2={y(pile.room)} stroke={c.room} strokeDasharray="4 3" vectorEffect="non-scaling-stroke" pointerEvents="none" />}
      </svg>
      <div className="flex justify-between text-xs text-muted-foreground">
        <span>{periodWords(periods[0]?.label ?? '')}</span>
        <span>{periodWords(periods.at(-1)?.label ?? '')}</span>
      </div>
    </div>
  );
}

/** `plant` is what's said, and offered, with no plant or no feed rate: nothing waits without one. */
export function StockpilesSheet({ view, blend, held, edit, plant }: { view: ScheduleSetupView; blend: BlendView | null; held: BlendHeld; edit: PathEdit; plant: ReactNode }) {
  const openTable = useOpenTable();
  const [root, colours] = useColours();
  const t = partOf(view, 'stockpiles');
  const rows = useMemo(() => (t ? wide(t, STOCKPILE_COLUMNS) : null), [t]);
  const products = partOf(view, 'products');
  const feed = partOf(view, 'feed');
  const groups = useMemo(() => {
    const f = feed && wide(feed, FEED_COLUMNS);
    const its = f?.rows.filter((r) => r.some((w) => w.trim())) ?? [];
    const words = its.length === 1 ? (its[0][f?.columns.findIndex((c) => alike(c.name, 'feed group')) ?? -1] ?? '').trim() : null;
    return groupsOf(blend, words === '' || words?.includes('+') ? words : null);
  }, [blend, feed]);
  const ran = blend?.rated && blend.state.blended ? blend : null;
  const [roms, made] = useMemo(() => (ran ? [pilesOf(ran, null, 'ROM'), pilesOf(ran, null, 'Product')] : [[], []]), [ran]);
  const opens = useMemo(() => (ran ? pilesLead(ran) : []), [ran]);
  const most = Math.max(...roms.map((p) => p.most), 0);
  if (plant) return plant;
  // The table is made with the first thing typed, one undo with it.
  const write = (next: (rows: Rows) => string[][]) =>
    void (t
      ? edit.write(t, (now) => next({ columns: wide(t, STOCKPILE_COLUMNS).columns, rows: now }), STOCKPILE_COLUMNS)
      : held.asOne(async (run) => {
          await run('schedule.make_part', { schedule: view.id, part: 'stockpiles' });
          const fresh = partOf(await scheduleSetup(view.id), 'stockpiles');
          if (!fresh) throw new Error('No Stockpiles table was made');
          await run('table.set_rows', { table: fresh.id, columns: fresh.columns.map((c) => c.name), rows: next({ columns: fresh.columns, rows: fresh.rows }) });
          return `${view.name}'s stockpiles written`;
        }));
  if (t && !t.own_rows) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  const names = products ? productsOf(wide(products, PRODUCT_COLUMNS)).map((p) => p.name) : [];
  const c = runColours(colours);
  const stray = strayPiles(rows, [...groups.map((g) => pileGiven(rows, 'ROM', g.name, g.members)), ...names.map((n) => pileGiven(rows, 'Product', n))]);
  const row = (kind: PileKind, name: string, members: string[], came: PileSum | undefined, swatch?: string) => {
    const given = pileGiven(rows, kind, name, members);
    const label = name || 'All the coal';
    const box = (what: 'start' | 'room', placeholder: string) => (
      // Two rows of one pile are added up, so there's no one number to pick.
      <td className="w-32 px-2 py-1" {...(t && given.rows.length === 1 ? numberCell('stockpiles', given.rows[0], what, t) : {})}>
        <Box value={given[what]} label={`${label} ${what === 'start' ? 'on it at the start' : 'room'}, tonnes`} placeholder={placeholder} onCommit={(w) => write((r) => setPile(r, kind, name, members, { [what]: w }))} />
      </td>
    );
    const over = came && overRoom(came.most, came.room);
    return (
      <tr key={name} className="border-b border-border/60 last:border-b-0" data-slot="blend-pile" data-kind={kind} data-pile={name} data-start={given.start} data-room={given.room} data-left={came?.end ?? ''}>
        <td className={TD}>
          {swatch && <Swatch colour={swatch} />}
          {label}
        </td>
        {box('start', '0')}
        {box('room', 'no limit')}
        {kind === 'ROM' ? (
          <td className={cn(TDN, over && 'font-semibold text-warning')}>{came ? fmt(came.most) : ''}</td>
        ) : (
          <>
            <td className={TDN}>{came ? fmt(came.into) : ''}</td>
            <td className={TDN}>{came ? fmt(came.out) : ''}</td>
          </>
        )}
        <td className={TDN}>{came ? fmt(came.end) : ''}</td>
      </tr>
    );
  };
  const head = (words: string[]) => (
    <thead>
      <tr className="border-b border-border">
        {words.map((w, k) => (
          <th key={w} className={k ? THN : TH}>
            {w}
          </th>
        ))}
      </tr>
    </thead>
  );
  const by = oneOf(blend?.state.by ?? 'month');
  const charts = (piles: PileSum[], of: (p: PileSum) => { colour: string; swatch?: string }) =>
    ran && piles.length > 0 && (
      <div className="grid gap-4 border-b border-border p-3" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(16rem, 1fr))' }}>
        {piles.map((p) => (
          <PileChart key={p.name} blend={ran} pile={p} colours={colours} {...of(p)} />
        ))}
      </div>
    );
  return (
    <div ref={root} className="flex flex-col gap-3" data-slot="blend-stockpiles-sheet" data-trains={trainsOf(rows)} data-piles={roms.length + made.length}>
      {ran && opens.length > 0 && (
        <p className="max-w-[82ch] text-base" data-slot="blend-piles-open" data-lead={opens.map((s) => s.words).join('')}>
          <Words said={opens} />
        </p>
      )}
      {rows && groups.length > 0 && stray.length > 0 && (
        <div className="flex flex-wrap items-center gap-3 rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-stray-piles">
          <span className="min-w-60 flex-1">No feed group or product is called this now. Take it out, then give the piles below their own.</span>
          {stray.map((r) => (
            <PanelButton key={r} row onClick={() => write((now) => removeRow(now, r))} data-slot="blend-remove-pile">
              <X className="size-3" /> {rows.rows[r][rows.columns.findIndex((x) => alike(x.name, 'pile'))]}
            </PanelButton>
          ))}
        </div>
      )}
      {ran && most > 0 && (
        <Card slot="blend-piles-most" title={`The most on each ROM pile at a ${by}'s end`} small="kt" className="max-w-3xl">
          <BarRows slot="blend-piles-bar" rows={roms.map((p) => ({ name: p.name || 'All the coal', value: p.most, words: `${kt(p.most)}${p.room === null ? '' : ` of ${kt(p.room)}`}`, length: p.most / most, tone: overRoom(p.most, p.room) ? 'over' : '' }))} />
        </Card>
      )}
      <Card slot="blend-rom-piles" title="ROM piles" tip="What's on a pile at the start is taken to be as the first of its coal dug is. From the last coal dug, what's left of a pile is washed however little there is." small="one a feed group, its coal mixed as it comes in" flush>
        {charts(roms, () => ({ colour: c.waiting }))}
        <Line label="When one is full" small="" slot="full">
          Its coal is washed first <span className="text-muted-foreground">before better coal elsewhere. The pit isn't held back.</span>
        </Line>
        {groups.length ? (
          <table className="w-full text-xs">
            {head(['Pile', 'On it at the start, t', 'Room, t', `Most at a ${by} end, t`, 'Left at the end, t'])}
            <tbody>{groups.map((g) => row('ROM', g.name, g.members, roms.find((p) => p.name === g.name)))}</tbody>
          </table>
        ) : (
          <p className="px-3 py-2 text-muted-foreground">Once {view.name} is run and blended, each feed group has a pile here.</p>
        )}
      </Card>
      <Card slot="blend-product-piles" title="Product piles and trains" flush>
        {charts(made, (p) => {
          const colour = productColour(colours, ran?.products.findIndex((x) => x.name === p.name) ?? 0);
          return { colour, swatch: colour };
        })}
        <Line label="Trains" small="the most railed a month, all products" slot="trains">
          <span className="w-28" {...saidCell('stockpiles', t ?? null, 'trains')}>
            <Box value={trainsOf(rows)} label="The most railed a month, tonnes" placeholder="no limit" onCommit={(w) => write((r) => setTrains(r, w))} />
          </span>
          <span className="text-muted-foreground">t</span>
        </Line>
        <Line label="Which goes first" small="" slot="first">
          A pile with no room, then by rank
        </Line>
        <table className="w-full text-xs">
          {head(['Pile', 'On it at the start, t', 'Room, t', 'Made, t', 'Railed, t', 'Left at the end, t'])}
          <tbody>{names.map((name, k) => row('Product', name, [], made.find((p) => alike(p.name, name)), productColour(colours, k)))}</tbody>
        </table>
      </Card>
      {ran && <Makes blend={ran} colours={colours} />}
      {t && (
        <p>
          <TextButton onClick={() => openTable(t.id)} title="Its rows in a tab of its own on the Tables side">
            <SquareArrowOutUpRight className="size-3" /> Open {t.name} on Tables
          </TextButton>
        </p>
      )}
    </div>
  );
}
