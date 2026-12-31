import { LineChart } from 'echarts/charts';
import { GridComponent, LegendComponent, TooltipComponent } from 'echarts/components';
import * as echarts from 'echarts/core';
import { CanvasRenderer } from 'echarts/renderers';
import { type ReactNode, useEffect, useState, useSyncExternalStore } from 'react';
import { type PlantMade, plantMade, type TableModelView } from '../bridge';
import { KitSheet, PanelButton, type Said, SaidLine, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { showParam } from '@/workspace/tablesSide';
import { SERIES_DARK, SERIES_LIGHT } from './analyse';
import { BlendCard, picks, TDN, THN } from './blendKit';
import { fmt } from './format';
import { DensitiesForm, usePlants } from './PlantForm';
import { perfectYieldAt, plantChecks, setAt } from './plantSums';
import { useChart } from './ScheduleResults';
import { lookOf, onLook, openSheet } from './tableLook';
import { revisionsOf } from './objectsOnce';

echarts.use([LineChart, GridComponent, TooltipComponent, LegendComponent, CanvasRenderer]);

const pc = (v: number | null, d = 1) => (v === null ? '–' : fmt(v, d));

/**
 * What it makes (Plant step plan, 0135): a plant's yield and ash at each density beside a perfect cut of the same coal, for the
 * node picked in the table and one seam or all; a density picked says where it cuts, what it makes and how much of each
 * fraction it keeps. The yields are the table's own columns, added up as the table adds them.
 */
export function PlantSheet({ table, model, focus, run, stale, onClose }: { table: { id: string; name: string }; model: TableModelView | null; focus?: string; run: ReactNode; stale: boolean; onClose: () => void }) {
  const { summary } = useWorkspace();
  const changed = revisionsOf(summary?.objects);
  const plants = usePlants(table.id);
  const node = useSyncExternalStore(onLook, () => lookOf(table.id).node);
  const [wanted, setWanted] = useState(focus);
  const plant = plants.find((p) => p.dataflow === wanted) ?? plants[0];
  const level = model?.levels.find((l) => /^seam$/i.test(l.name));
  const [seam, setSeam] = useState('');
  const [made, setMade] = useState<PlantMade | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pick, setPick] = useState<number | null>(null);
  const [form, setForm] = useState(false);
  const [said, setSaid] = useState<Said | null>(null);
  const flow = plant?.dataflow;
  const at = node.join('\n');
  useEffect(() => {
    if (!flow) return setMade(null);
    let live = true;
    void plantMade(table.id, flow, at ? at.split('\n') : [], seam && level ? { [level.name]: seam } : {})
      .then((m) => live && (setMade(m), setError(null)))
      .catch((e) => live && (setMade(null), setError(String(e))));
    return () => {
      live = false;
    };
  }, [table.id, flow, at, seam, level?.name, changed]);
  const set = made?.at.find((s) => s.density === pick) ?? made?.at[Math.floor((made.at.length - 1) / 2)];
  const theirs = perfectYieldAt(set?.ash ?? null, made?.perfect ?? []);
  const numbers = plant?.numbers;
  return (
    <KitSheet
      title={plant ? `What ${plant.name} makes` : 'What a plant makes'}
      line={`Its yield and ash of ${node.length ? node.join(' › ') : 'all the coal'}, beside a perfect cut of the same coal. Pick in the table to see less.`}
      onClose={onClose}
      tools={
        plant && (
          <>
            {plants.length > 1 && (
              <Select className="h-7 w-36" aria-label="The plant" value={plant.dataflow} onChange={(e) => setWanted(e.target.value)}>
                {plants.map((p) => (
                  <option key={p.dataflow} value={p.dataflow}>
                    {p.name}
                  </option>
                ))}
              </Select>
            )}
            {!!level?.positions?.length && (
              <Select className="h-7 w-36" aria-label="The seam" value={seam} onChange={(e) => setSeam(e.target.value)}>
                <option value="">all seams</option>
                {level.positions.map((p) => (
                  <option key={p} value={p}>
                    seam {p}
                  </option>
                ))}
              </Select>
            )}
            {numbers && (
              <PanelButton
                row
                onClick={() => {
                  showParam(numbers, table.id);
                  openSheet(table.id, 'parameters');
                }}
                title="Where it cuts, how sharply, its fines, stone and moistures: every number its formula reads"
                data-slot="plant-numbers"
              >
                Plant numbers
              </PanelButton>
            )}
            <PanelButton row variant={form ? 'default' : 'outline'} onClick={() => setForm((f) => !f)} data-slot="plant-densities">
              Densities…
            </PanelButton>
            {run}
          </>
        )
      }
    >
      <div className="min-h-0 flex-1 space-y-2 overflow-auto text-xs" data-slot="plant-sheet" data-records={made?.records ?? ''} data-ran={made ? (made.ran ? 'yes' : 'no') : ''}>
        {form && plant && (
          <DensitiesForm
            table={table.id}
            plant={plant}
            onClose={() => setForm(false)}
            onDone={(s) => {
              setSaid(s);
              if (s.tone === 'ok') setForm(false);
            }}
          />
        )}
        <SaidLine said={said} slot="plant-said" />
        {!plant && <p className="text-muted-foreground">No plant on this table yet: + Plant on its Dataflow sheet adds one.</p>}
        {error && (
          <p className="text-muted-foreground" data-slot="plant-error">
            {error}
          </p>
        )}
        {made && !made.ran && <p data-slot="plant-not-run">Not worked out yet: change the plant numbers to your plant’s, then Run.</p>}
        {made?.ran && stale && (
          <p className="text-warning" data-slot="plant-stale">
            Something it reads has changed since the table last ran. Run brings its yields up to date.
          </p>
        )}
        {made?.ran && made.records === 0 && <p className="text-muted-foreground">No coal here to wash{seam ? ` from seam ${seam}` : ''}.</p>}
        {made?.ran && made.records > 0 && set && (
          <>
            <BlendCard slot="plant-against" title="Yield against ash" small="% of ROM coal, air dried">
              <Curve made={made} at={set.density} onPick={setPick} />
            </BlendCard>
            <BlendCard slot="plant-each" title="At each density" small={`${fmt(made.records)} records, ${fmt(made.rom)} t ROM coal, air dried`} flush>
              <table className="w-full" data-slot="plant-densities-table">
                <thead>
                  <tr>
                    {['Set at', 'Yield %', 'Ash %', 'Product t', 'As sold t', 'Rejects t', 'Near gravity %'].map((h) => (
                      <th key={h} className={THN}>
                        {h}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {made.at.map((s) => (
                    <tr key={s.density} {...picks(() => setPick(s.density))} className={cn('cursor-pointer border-t border-border hover:bg-muted', s === set && 'bg-primary/10 font-medium')} aria-selected={s === set} data-slot="plant-density" data-density={setAt(s.density)}>
                      <td className={TDN}>{setAt(s.density)}</td>
                      <td className={TDN}>{pc(s.yield)}</td>
                      <td className={TDN}>{pc(s.ash)}</td>
                      <td className={TDN}>{pc(s.product, 0)}</td>
                      <td className={TDN}>{pc(s.product_ar, 0)}</td>
                      <td className={TDN}>{pc(s.rejects, 0)}</td>
                      <td className={TDN}>{pc(s.near_gravity)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </BlendCard>
            <BlendCard slot="plant-set" title={`Set at ${setAt(set.density)}`} small={cutWords(set.cuts)}>
              <div className="flex flex-wrap gap-6" data-slot="plant-set-at" data-density={setAt(set.density)}>
                <Big value={`${pc(set.yield)} %`} words="yield" />
                <Big value={`${pc(set.ash)} %`} words="ash" />
                {theirs !== null && <Big value={`${pc(theirs)} %`} words="a perfect cut’s yield at that ash" />}
              </div>
              {made.fractions.length > 0 && <Kept made={made} kept={set.kept} />}
            </BlendCard>
          </>
        )}
        {made?.ran && made.records > 0 && (
          <BlendCard slot="plant-check" title="Checks">
            <ul className="space-y-1.5" data-slot="plant-checks">
              {plantChecks(made).map((c) => (
                <li key={c.what} className="flex gap-2" data-ok={c.ok ? 'yes' : 'no'}>
                  <span className={c.ok ? 'text-ok' : 'font-semibold text-warning'} aria-label={c.ok ? 'fine' : 'look at this'}>
                    {c.ok ? '✓' : '!'}
                  </span>
                  <span>
                    {c.what}
                    {c.why && <span className="block text-muted-foreground">{c.why}</span>}
                  </span>
                </li>
              ))}
            </ul>
          </BlendCard>
        )}
      </div>
    </KitSheet>
  );
}

const cutWords = (cuts: [number, number] | null) => (cuts ? `it cuts at ${fmt(cuts[0], 2)}${cuts[1] - cuts[0] > 0.005 ? ` to ${fmt(cuts[1], 2)}, by seam` : ''}` : undefined);

const Big = ({ value, words }: { value: string; words: string }) => (
  <div>
    <div className="text-lg font-semibold tabular-nums">{value}</div>
    <div className="text-muted-foreground">{words}</div>
  </div>
);

/** How much of each fraction fed the coarse circuit keeps at the density picked: a bar as long as its share of the feed. */
function Kept({ made, kept }: { made: PlantMade; kept: (number | null)[] }) {
  const most = Math.max(...made.fractions.map((f) => f.share), 1e-9);
  return (
    <div className="mt-3" data-slot="plant-kept">
      <div className="mb-1">
        What the coarse circuit keeps <span className="text-muted-foreground">of each fraction, stone with the sinks. A bar is its share of the feed, the dark part kept.</span>
      </div>
      <div className="grid grid-cols-[6rem_1fr_9rem] items-center gap-x-2 gap-y-1">
        {made.fractions.map((f, k) => (
          <div key={f.label} className="contents">
            <span className="tabular-nums">{f.label}</span>
            <div className="h-3 rounded-sm bg-primary/20" style={{ width: `${Math.max(0.5, (100 * f.share) / most)}%` }}>
              <div className="h-full rounded-sm bg-primary" style={{ width: `${kept[k] ?? 0}%` }} />
            </div>
            <span className="text-right tabular-nums text-muted-foreground">
              {pc(kept[k], 0)} % of {pc(f.share)} %
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

/** Yield against ash: the plant at its densities, the one picked larger, and a perfect cut at its washability's own cuts. */
function Curve({ made, at, onPick }: { made: PlantMade; at: number; onPick: (density: number) => void }) {
  const [now] = useState<{ onPick: typeof onPick; made: PlantMade }>({ onPick, made });
  Object.assign(now, { onPick, made });
  const { box, chart } = useChart((c) => {
    c.on('click', (e) => {
      const s = e.seriesName === now.made.plant.name ? now.made.at.filter((x) => x.yield !== null && x.ash !== null)[e.dataIndex] : null;
      if (s) now.onPick(s.density);
    });
  });
  useEffect(() => {
    if (!chart.current || !box.current) return;
    const colours = box.current.closest('.dark') ? SERIES_DARK : SERIES_LIGHT;
    const ink = getComputedStyle(box.current).color;
    const plant = made.at.filter((s) => s.yield !== null && s.ash !== null);
    const line = (name: string, colour: string, points: { density: number; yield: number | null; ash: number | null }[], side: 'top' | 'bottom', lit?: number) => ({
      name,
      type: 'line',
      symbol: 'circle',
      color: colour,
      lineStyle: { width: 2, color: colour },
      data: points.map((p, k) => ({
        value: [p.ash, p.yield, p.density],
        symbolSize: p.density === lit ? 14 : 8,
        label: { show: k === 0 || k === points.length - 1 || p.density === lit, position: side, formatter: setAt(p.density), color: ink, fontSize: 12 },
      })),
    });
    chart.current.setOption(
      {
        animation: false,
        grid: { left: 40, right: 16, top: 30, bottom: 34 },
        legend: { top: 0, left: 36, textStyle: { color: ink, fontSize: 12 }, itemHeight: 8 },
        tooltip: { trigger: 'item', formatter: (p: { seriesName: string; value: number[] }) => `${echarts.format.encodeHTML(p.seriesName)} at ${setAt(p.value[2])}<br>${fmt(p.value[1], 1)} % yield, ${fmt(p.value[0], 1)} % ash` },
        xAxis: { type: 'value', scale: true, name: 'ash %', nameLocation: 'middle', nameGap: 20, nameTextStyle: { color: ink, fontSize: 12 }, axisLabel: { color: ink, fontSize: 12 }, splitLine: { show: false } },
        yAxis: { type: 'value', scale: true, name: '', axisLabel: { color: ink, fontSize: 12, formatter: '{value} %' }, splitLine: { lineStyle: { color: ink, opacity: 0.15 } } },
        series: [...(made.perfect.length ? [line('Perfect cut', colours[0], made.perfect, 'top')] : []), line(made.plant.name, colours[1], plant, 'bottom', at)],
      },
      { notMerge: true },
    );
  }, [made, at]);
  return <div ref={box} className="h-64 w-full" role="img" aria-label="Yield against ash for the plant and for a perfect cut; the table under it has the plant's numbers" data-slot="plant-curve" data-points={made.at.length} data-perfect={made.perfect.length} />;
}
