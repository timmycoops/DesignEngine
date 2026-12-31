/**
 * The Blend page (decision 0135, CB2 and CB3; agreed on their prototypes, 26 December): what products the coal a scenario's run dug
 * makes, a period at a time, against their specs and highest cut densities; what holds each back and what easing it is
 * worth; where every source's coal went; and the products and feed it's blended with, edited in place. Where its table has a
 * plant of its own, the best that plant's densities allow stands beside a perfect cut (the "Plant step plan", PL4). With a plant, what
 * it can run stands beside that (`BlendPlan.tsx`), and with its feed rate its hours, piles and trains (`BlendRun.tsx`). The Washability table is a shared input with a page of its own. `useBlend` keeps the blend: by itself after the run or edit that put it
 * out of date, one undo with it, or when asked. Every tonne here is read back from the tables the blend wrote.
 */
import { LineChart } from 'echarts/charts';
import { GraphicComponent, MarkLineComponent, TitleComponent } from 'echarts/components';
import * as echarts from 'echarts/core';
import { save } from '@tauri-apps/plugin-dialog';
import { ArrowLeft, ChevronLeft, ChevronRight, ClipboardCopy, FileDown, FileUp, FlaskConical, Layers, Plus, SquareArrowOutUpRight, Table2, X } from 'lucide-react';
import { type ReactNode, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/design-system/ui/dropdown-menu';
import { type BlendFraction, type BlendView, joinRuns, runLog, scheduleBlend, scheduleBlendFractions, type ScheduleSetupView, scheduleSetup, type SetupTableView, undoMark, writeCsv } from '@/bridge';
import { Check, Choice, ok, PanelButton, refused, type Said, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { blendSheet, onBlendSheet, showBlendSheet } from '@/workspace/blendSheet';
import { useWorkspace } from '@/workspace/context';
import { focusInput, focusPart, onTree, publishBlend, treeNow } from '@/workspace/scheduleSide';
import { openItem } from '@/workspace/tablesSide';
import { cssColour } from './AnalyseView';
import { CompareSheet } from './BlendCompare';
import { FlowSheet } from './BlendFlow';
import { MassBalance, OverRoom, ProductPile, RunLead, RunPanels, StockpilesSheet } from './BlendRun';
import { balanceOf, pilesOf, runSum } from './runSums';
import { pricesHeld, PricesSheet, Unpriced, WorthCards, WorthLead } from './BlendPrices';
import { numberCell, saidCell } from './caseSums';
import { fromWords, givePrices, leastWords, moneyAt, millions, movesOf, noPriceWords, periodRowsMoney, plainNumber, priceCell, priceChanges, priceLeftOut, pricesFor, pricesOf, pricesUnfinished, renamePrices, setPrice, soldAt, tonnePrice, unpriced } from './priceSums';
import { AddPlant, Campaigns, hasPlant, noPlantWords, NotWashed, PlanSteps, PlantGantt, PlantSheet, WashedAt } from './BlendPlan';
import { alike, BlendCard, Box, escaped, FEED_COLUMNS, LEFT, partOf, PeriodChart, picks, Pill, PLANT_COLUMNS, PRICE_COLUMNS, PRODUCT_COLUMNS, RIGHT, rowsFor, Swatch, TD, TDN, TH, THN, tonnes, useColours, wide } from './blendKit';
import { fmt, numbered } from './format';
import {
  addProduct,
  addSpec,
  allAt,
  type Answer,
  answerColour,
  answerIn,
  answersOf,
  answerWords,
  averageOf,
  BLEND_BYS,
  type BlendBy,
  type BlendColours,
  blendNext,
  type BlendSum,
  BY_WORDS,
  bypassTicks,
  bypassWords,
  changeCell,
  coalAt,
  densitiesRunOut,
  csvOf,
  curvesOf,
  cutWords,
  kt,
  type Looked,
  madeAt,
  oneOf,
  pairsOf,
  pastAsh,
  pasteOf,
  periodWords,
  plannedWords,
  plantLeftOut,
  plantOf,
  plantUnfinished,
  plantWords,
  productColour,
  type ProductSheet,
  productsOf,
  qualityIn,
  qualityRange,
  qualityText,
  qualityWords,
  rawCheck,
  type Rows,
  setCell,
  setOnProduct,
  sinceWords,
  specCell,
  sumOf,
  unfinished,
  washQualities,
  whyWords,
  withPair,
  worthWords,
} from './blendSums';
import type { PathEdit } from './SchedulePath';
import { RibbonButton, RibbonGroup, RibbonRow } from './TableRibbon';

echarts.use([GraphicComponent, LineChart, MarkLineComponent, TitleComponent]);

// ---- The blend, kept -------------------------------------------------------------------------------------------------

/** A run of the workspace's, as the page's steps use it. */
type RunOne = (command: string, params: Record<string, unknown>) => Promise<{ record?: { run: string; outputs: { id: string }[]; messages: string[] }; error?: string }>;

export interface BlendHeld {
  /** The blend read back; null until it's read, or with nothing to blend with. */
  view: BlendView | null;
  /** Whether the scenario has products and a feed to blend with. */
  given: boolean;
  busy: boolean;
  refused: string | null;
  blend: (by?: BlendBy) => Promise<void>;
  /** What a product being typed in still needs: it's blended by itself once it has it. */
  waiting: string | null;
  /** The products it waits for a price of, to be made by price. */
  unpriced: string[];
  /** Several commands as one undo, all taken back if one is refused. */
  asOne: (work: (run: RunOne) => Promise<string>) => Promise<boolean>;
}

/** Whether a scenario has products and a feed to blend with, and what one half typed in still needs. */
function readyToBlend(view: ScheduleSetupView | null): { given: boolean; waiting: string | null; unpriced: string[] } {
  const [products, feed, plant, prices] = ['products', 'feed', 'plant', 'prices'].map((p) => (view ? partOf(view, p) : null));
  const filled = (t: SetupTableView | null) => !!t && t.rows.some((r) => r.some((w) => w.trim()));
  if (!products || !filled(products) || !filled(feed)) return { given: false, waiting: null, unpriced: [] };
  const sheets = productsOf(wide(products, PRODUCT_COLUMNS));
  const names = sheets.map((p) => p.name);
  const waiting = unfinished(sheets) ?? (plant && plantUnfinished(plantOf(wide(plant, PLANT_COLUMNS))));
  if (waiting || view?.made_by !== 'price') return { given: true, waiting, unpriced: [] };
  const from = prices ? pricesOf(wide(prices, PRICE_COLUMNS)) : [];
  const none = unpriced(from, names);
  return { given: true, waiting: none.length ? noPriceWords(none) : pricesUnfinished(from, names), unpriced: none };
}

/**
 * The open scenario's blend, read again as anything it reads changes, and blended by itself where the scenario says so:
 * joined into one undo with the run or the edit that put it out of date (`blendNext` says when). It waits its turn
 * behind the page's edits, so no step comes between the one it joins and it.
 */
export function useBlend(view: ScheduleSetupView | null, onPage: boolean, ran: boolean, inTurn: (work: () => Promise<boolean>) => Promise<boolean>, say: (said: Said) => void): BlendHeld {
  const { summary, runRecord, undoTo } = useWorkspace();
  const id = view?.id ?? null;
  const [blend, setBlend] = useState<BlendView | null>(null);
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<{ key: string; words: string } | null>(null);
  const last = useRef<Looked | null>(null);
  const held = useRef<string | null>(null);
  const { given, waiting, unpriced: noPrice } = readyToBlend(view);

  // What a blend reads, by revision: a change to any of it may put it out of date.
  const reads = new Set([id, view?.table?.id, ...(view?.parts ?? []).filter((p) => ['products', 'prices', 'feed', 'plant', 'stockpiles', 'calendars', 'downtime', 'washability'].includes(p.part)).map((p) => p.id)]);
  const objects = summary?.objects ?? [];
  // Its table's plant is by its numbers, one of the parameter tables.
  const key = objects.filter((o) => reads.has(o.id) || o.kind === 'parameter_table' || (o.kind === 'table' && o.attributes.schedule === view?.name)).map((o) => `${o.id}:${o.revision}`).join(',');

  useEffect(() => {
    last.current = null;
    held.current = null;
    setBlend(null);
    setRefusal(null);
  }, [id]);

  const run = async (by: string, joinTo: string | null, at: string): Promise<boolean> => {
    if (!id) return false;
    setBusy(true);
    const mark = await undoMark();
    const outcome = await runRecord('schedule.blend', { schedule: id, by });
    setBusy(false);
    if (outcome.error) {
      setRefusal({ key: at, words: outcome.error });
      say(refused(outcome.error));
      return false;
    }
    setRefusal(null);
    if (joinTo) await joinRuns(mark - 1, joinTo);
    say(ok(`${outcome.record?.messages?.[0] ?? 'Blended'}; ${joinTo ? 'one undo with the change before it' : 'one undo puts it back'}`));
    return true;
  };

  useEffect(() => {
    if (!id || !given) {
      setBlend(null);
      return;
    }
    let live = true;
    void inTurn(async () => {
      if (!live) return false;
      // Its tables as they are now: the ones on the page may be from before the edit that brought this.
      const [read, mark, setup] = await Promise.all([scheduleBlend(id), undoMark(), scheduleSetup(id)]);
      if (!live) return false;
      setBlend(read);
      // A product half typed in isn't blended, and isn't refused either: the edit that finishes it is the one joined.
      if (readyToBlend(setup).waiting) {
        last.current = { mark, stale: false };
        return false;
      }
      const stale = ran && (!read.state.blended || read.state.changed !== null);
      const next = blendNext(last.current, { mark, stale, key }, { onPage, refused: refusal?.key ?? null, held: held.current });
      last.current = { mark, stale };
      if (next === 'hold') held.current = key;
      if (read.state.mode !== '' || (next !== 'alone' && next !== 'joined')) return false;
      // The step it joins: the last run made.
      const cause = next === 'joined' ? (await runLog()).findLast((l) => l.event === 'run' && l.status === 'ok') : null;
      return run(read.state.by || 'month', cause?.event === 'run' ? cause.run : null, key);
    }).catch((e) => live && setRefusal({ key, words: String(e) }));
    return () => {
      live = false;
    };
  }, [id, key, given, ran, onPage]);

  const words = refusal && refusal.key === key ? refusal.words : null;
  useEffect(() => {
    if (id) publishBlend({ id, given, waiting, refused: words, state: blend?.state ?? { blended: false, by: '', changed: null, mode: '' } });
  }, [id, given, waiting, words, blend]);

  return {
    view: blend,
    given,
    busy,
    refused: words,
    waiting,
    unpriced: noPrice,
    blend: async (by) => void (await inTurn(() => run(by ?? (blend?.state.by || 'month'), null, key))),
    asOne: (work) =>
      inTurn(async () => {
        const mark = await undoMark();
        const runs: string[] = [];
        try {
          const words = await work(async (command, params) => {
            const outcome = await runRecord(command, params);
            if (outcome.error || !outcome.record) throw new Error(outcome.error ?? 'nothing was made');
            runs.push(outcome.record.run);
            return outcome;
          });
          if (runs.length > 1) await joinRuns(mark, runs[0]);
          say(ok(`${words}; one undo puts it back`));
          return true;
        } catch (e) {
          await undoTo(mark);
          say(refused(e instanceof Error ? e.message : String(e)));
          return false;
        }
      }),
  };
}

// ---- What the page is looking at -------------------------------------------------------------------------------------

/** What the Result sheet shows: the chart or the table by period, tonnes or a quality, the period and the source picked. */
export interface BlendLook {
  table: boolean;
  /** Tonnes, `$` what they sell for, or a quality by its name. */
  chart: string;
  period: string | null;
  source: string | null;
  /** Every answer it has beside each other, or one of them. */
  show: PlanShow;
  /** The box picked on the Flow sheet, and on Compare the scenario the others are set against and the one drawn over it. */
  box: string | null;
  base: string | null;
  against: string | null;
}
export type PlanShow = 'both' | Answer;
export const NEW_BLEND_LOOK: BlendLook = { table: false, chart: '', period: null, source: null, show: 'both', box: null, base: null, against: null };

/** Each product's tonnes when the page first showed a blend by these periods this session, for "up 3 kt since opened". */
const opened = new Map<string, Map<string, (number | undefined)[]>>();
const openedKey = (id: string, by: string, lead: Answer) => `${id}|${by}|${lead}`;

const MODES = ['', 'by hand', 'off'] as const;
const MODE_WORDS: Record<(typeof MODES)[number], string> = { '': 'Automatic', 'by hand': 'By hand', off: 'Off' };
const SHEETS = ['result', 'flow', 'compare', 'products', 'prices', 'feed', 'plant', 'stockpiles'] as const;
const SHEET_WORDS: Record<(typeof SHEETS)[number], string> = { result: 'Result', flow: 'Flow', compare: 'Compare', products: 'Products', prices: 'Prices', feed: 'Feed', plant: 'Plant', stockpiles: 'Stockpiles' };

/** The Blend tab's ribbon groups. */
export function BlendRibbon({ view, held, ran, edit }: { view: ScheduleSetupView; held: BlendHeld; ran: boolean; edit: PathEdit }) {
  const { openTool } = useWorkspace();
  const sheet = useSyncExternalStore(onBlendSheet, blendSheet);
  const state = held.view?.state;
  const mode = state?.mode ?? '';
  const by = (BLEND_BYS as readonly string[]).includes(state?.by ?? '') ? (state?.by as BlendBy) : 'month';
  const wash = view.parts.find((p) => p.part === 'washability');
  const shown = held.view?.state.blended && mode !== 'off' ? held.view : null;
  const tables = view.results.filter((r) => r.what.startsWith('blend'));
  const write = async () => {
    if (!shown) return;
    const path = await save({ title: 'Write the blend by period to a CSV', defaultPath: `${view.name} blend.csv`, filters: [{ name: 'CSV', extensions: ['csv'] }] });
    if (!path) return;
    try {
      await writeCsv(path, csvOf(periodRowsMoney(shown)));
      edit.say(ok(`${numbered(shown.periods.length, 'period')} written to ${path}`));
    } catch (e) {
      edit.say(refused(String(e)));
    }
  };
  const copy = async () => {
    if (!shown) return;
    try {
      await navigator.clipboard.writeText(pasteOf(periodRowsMoney(shown)));
      edit.say(ok(`${numbered(shown.periods.length, 'period')} copied, a row each: paste them into Excel`));
    } catch (e) {
      edit.say(refused(`The clipboard wasn't given: ${String(e)}`));
    }
  };
  return (
    <>
      <RibbonGroup name="Blend" slot="blend-group">
        <RibbonRow>
          <RibbonButton icon={<FlaskConical />} primary disabled={!held.given || !ran || held.busy || mode === 'off'} onClick={() => void held.blend()} title={!held.given ? 'It needs products and a feed first' : !ran ? 'Run the scenario first: a blend is of the coal its run dug' : 'Blends the coal its run dug again, over the last blend; the run is only read'} slot="blend-run">
            {held.busy ? 'Blending…' : 'Blend'}
          </RibbonButton>
          <span className="self-center" data-slot="blend-mode" data-on={mode || 'automatic'}>
            <Choice value={mode} options={MODES} labels={MODE_WORDS} onChange={(m) => m !== mode && void edit.run('schedule.set', { schedule: view.id, blend: m || 'automatic' })} label="Automatic: blended again after a run, or as a spec, the feed or the washability changes, one undo with it. By hand: only when Blend is pressed. Off: this scenario isn't blended" />
          </span>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Made by">
        <RibbonRow>
          <span className="self-center" data-slot="blend-made-by" data-on={view.made_by}>
            <Choice value={view.made_by} options={['rank', 'price'] as const} labels={{ rank: 'Rank', price: 'Price' }} onChange={(by) => by !== view.made_by && void edit.run('schedule.set', { schedule: view.id, made_by: by })} label="Rank: 1 is made the most of first, then 2 from the coal left. Price: each month makes the most money it can, after any least tonnes" />
          </span>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Show">
        <RibbonRow>
          <span className="self-center" data-slot="blend-sheets" data-on={sheet}>
            <Choice value={sheet} options={SHEETS} labels={SHEET_WORDS} onChange={showBlendSheet} label="What the coal came to, where it goes, the scenarios side by side, the products and their specs, what they sell for, what feeds the plant, the plant, or its stockpiles and trains" />
          </span>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Blend by">
        <RibbonRow>
          <span className={cn('self-center', (!shown || held.busy) && 'pointer-events-none opacity-50')} data-slot="blend-by" data-on={by}>
            <Choice value={by} options={BLEND_BYS} labels={BY_WORDS} onChange={(next) => next !== by && void held.blend(next)} label="How long coal may be held to blend: each month's on its own, or a quarter's or a year's together. Reporting is the scenario's own periods, a month at the shortest" />
          </span>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Shared">
        <RibbonRow>
          <RibbonButton icon={<Layers />} disabled={!wash?.id || wash.gone} onClick={() => wash?.id && focusInput('washability', wash.id, view.id)} title={wash?.id ? `${wash.name}: how each seam's coal floats and sinks, shared by every scenario that reads it` : 'None picked: Feed picks one'} slot="blend-washability">
            Washability
          </RibbonButton>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Share">
        <RibbonRow>
          <RibbonButton icon={<FileDown />} disabled={!shown} onClick={() => void write()} title="A row a period: the coal fed, each product's tonnes and qualities, rejects and coal not placed, the same at the best of its table's plant, then the plan's with a plant, and its hours, piles and trains; with prices, what each sells for, washing and worth" slot="blend-csv">
            Write a CSV
          </RibbonButton>
          <RibbonButton icon={<ClipboardCopy />} disabled={!shown} onClick={() => void copy()} title="The same rows on the clipboard, to paste into Excel" slot="blend-copy">
            Copy for Excel
          </RibbonButton>
          <DropdownMenu>
            <DropdownMenuTrigger asChild disabled={tables.length === 0}>
              <span>
                <RibbonButton icon={<Table2 />} disabled={tables.length === 0} onClick={() => undefined} title="The tables the blend wrote, on the Tables side: by product, by spec, by source and by density, and with a plant its campaigns, its piles and its mass balance" slot="blend-tables">
                  Its tables
                </RibbonButton>
              </span>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start">
              {tables.map((r) => (
                <DropdownMenuItem
                  key={r.id}
                  data-slot="blend-table"
                  data-what={r.what}
                  onSelect={() => {
                    openItem('results', r.id);
                    openTool('case');
                  }}
                >
                  {r.name}
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        </RibbonRow>
      </RibbonGroup>
    </>
  );
}

// ---- The page --------------------------------------------------------------------------------------------------------

export function BlendPage({ view, held, ran, edit, look, onLook }: { view: ScheduleSetupView; held: BlendHeld; ran: boolean; edit: PathEdit; look: BlendLook; onLook: (look: BlendLook) => void }) {
  const sheet = useSyncExternalStore(onBlendSheet, blendSheet);
  const b = held.view;
  const mode = b?.state.mode ?? '';
  const on = b?.plant?.used ? b.plant.name : null;
  const most = b?.by_price ? 'is worth' : 'allows, first by rank';
  const LINES = {
    flow: b?.rated ? 'Where the coal goes, from the pit to the trains.' : b?.planned ? 'Where the coal goes, from the pit to product.' : on ? `Where the most product ${on}'s densities allow comes from.` : 'Where the most product the coal allows comes from.',
    compare: 'What each scenario makes, side by side.',
    result: on
      ? `The perfect cut is the most the coal ${most}. The plant's best is the most ${on}'s densities make of it.${b?.rated ? ' The plan is what it can run with its hours, its piles and the trains.' : b?.planned ? ' The plan is what it can run.' : ''}`
      : b?.rated ? 'What the plant can run with its hours, its piles and the trains.' : b?.planned ? `The ideal is the most the coal ${most}. The plan is what the plant can run.` : b?.by_price ? 'The most the coal is worth at these specs and prices, so no plant makes more of it.' : 'The most product the coal allows at these specs, so no plant makes more.',
    products: 'What is made, and the specs each must meet.',
    prices: 'What each product sells for, and what washing costs.',
    feed: 'Which coal goes to the plant.',
    plant: 'What the plant can run, and when.',
    stockpiles: 'Coal waiting for the plant, and product waiting for a train.',
  };
  const head = (line: string, children: ReactNode) => (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto p-3" data-slot="blend-page" data-sheet={sheet} data-given={held.given ? 'yes' : 'no'} data-blended={b?.state.blended ? 'yes' : 'no'} data-changed={b?.state.changed ?? ''} data-busy={held.busy ? 'yes' : 'no'} data-by={b?.state.by ?? ''} data-refused={held.refused ?? ''}>
      <p className="text-muted-foreground">{line}</p>
      {held.refused && (
        <p className="rounded-md border border-destructive/50 px-3 py-2 text-destructive" data-slot="blend-refused">
          {held.refused}
        </p>
      )}
      {held.unpriced.length > 0 && mode !== 'off' && !(sheet === 'prices' && !partOf(view, 'prices')?.rows.some((r) => r.some((w) => w.trim()))) && <Unpriced names={held.unpriced} blend={b} byItself={mode === ''} open={sheet !== 'prices'} />}
      {!held.refused && held.waiting && !held.unpriced.length && ran && mode === '' && (
        <p className="rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-waiting">
          {held.waiting}: it's blended again once it has one.
        </p>
      )}
      {children}
    </div>
  );
  const products = partOf(view, 'products');
  const feed = partOf(view, 'feed');
  if (!products || !feed || (!held.given && (sheet === 'result' || sheet === 'flow' || sheet === 'compare'))) return head('What products its coal makes, against your specs.', <FirstProducts view={view} held={held} missing={!products || !feed} />);
  if (sheet === 'products') return head(LINES.products, <ProductsSheet view={view} t={products} edit={edit} blend={b} held={held} />);
  if (sheet === 'prices')
    return head(
      LINES.prices,
      <PricesSheet
        view={view}
        blend={mode === 'off' ? null : b}
        held={held}
        edit={edit}
        csv={
          <CsvButton onRead={readPart(held, view.id, 'prices')} slot="blend-read-prices" title={PRICES_TIP}>
            Read prices from a CSV…
          </CsvButton>
        }
      />,
    );
  if (sheet === 'feed') return head(LINES.feed, <FeedSheet view={view} t={feed} edit={edit} blend={b} held={held} />);
  if (sheet === 'plant') return head(LINES.plant, <PlantSheet view={view} blend={mode === 'off' ? null : b} ran={ran} edit={edit} />);
  if (sheet === 'stockpiles') {
    const plant = partOf(view, 'plant');
    const rated = !!plant && !!plantOf(wide(plant, PLANT_COLUMNS)).rate;
    const offer = rated ? null : (
      <BlendCard slot="blend-no-stockpiles" title="Stockpiles">
        <div className="flex flex-wrap items-center gap-3">
          <span className="min-w-60 flex-1">{plant ? `${view.name}'s plant has no feed rate, so all its coal is washed as it's dug and nothing waits.` : `${view.name} has no plant, so nothing waits for one.`}</span>
          {plant ? (
            <PanelButton variant="default" onClick={() => showBlendSheet('plant')} data-slot="blend-give-rate">
              Give it a feed rate
            </PanelButton>
          ) : (
            <AddPlant view={view} blend={b} edit={edit} />
          )}
        </div>
      </BlendCard>
    );
    return head(LINES.stockpiles, <StockpilesSheet view={view} blend={mode === 'off' ? null : b} held={held} edit={edit} plant={offer} />);
  }
  if (mode === 'off')
    return head(
      `Left out of ${view.name}.`,
      <div>
        <PanelButton variant="default" onClick={() => void edit.run('schedule.set', { schedule: view.id, blend: 'automatic' })} data-slot="blend-on">
          Blend it
        </PanelButton>
      </div>,
    );
  if (!ran) return head(`${view.name} has not been run, so there is no coal to blend.`, <p>Run it, at the top right, and its coal is blended with it.</p>);
  const line = sheet === 'flow' ? LINES.flow : sheet === 'compare' ? LINES.compare : LINES.result;
  if (!b) return head(line, !held.refused && <p className="text-muted-foreground">Reading its blend…</p>);
  if (!b.state.blended)
    return head(
      line,
      !held.refused && !held.waiting && <p className="text-muted-foreground">{held.busy ? 'Blending…' : 'Not blended yet: Blend, on the ribbon, makes the most of its coal.'}</p>,
    );
  return head(
    line,
    <>
      {b.state.changed && !held.busy && !held.refused && !held.unpriced.length && !(held.waiting && mode === '') && (
        <div className="flex items-center gap-3 rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-old">
          <span className="flex-1">Out of date: {b.state.changed}.</span>
          <PanelButton variant="default" onClick={() => void held.blend()} data-slot="blend-again">
            Blend
          </PanelButton>
        </div>
      )}
      {sheet === 'flow' ? (
        <FlowSheet blend={b} look={look} onLook={onLook} />
      ) : sheet === 'compare' ? (
        <CompareSheet id={view.id} name={view.name} blend={b} look={look} onLook={onLook} />
      ) : (
        <Result id={view.id} view={view} blend={b} products={products} held={held} edit={edit} look={look} onLook={onLook} />
      )}
    </>,
  );
}

/** The by-period chart in money, where a quality's name would be. */
const VALUE = '$';
const SPEC_GRID = 'grid grid-cols-[5.5rem_4rem_4rem_minmax(0,1fr)] items-center gap-x-2';
/** With more than one answer they stand side by side, so what holds it back goes underneath. */
const LIMIT_GRID = 'grid grid-cols-[minmax(0,1fr)_4rem_3.25rem_3.25rem] items-center gap-x-2';
const LIMIT_GRID_3 = 'grid grid-cols-[minmax(0,1fr)_3.75rem_3.25rem_3.25rem_3.25rem] items-center gap-x-2';

function Result({ id, view, blend, products, held, edit, look, onLook }: { id: string; view: ScheduleSetupView; blend: BlendView; products: SetupTableView; held: BlendHeld; edit: PathEdit; look: BlendLook; onLook: (look: BlendLook) => void }) {
  const [root, colours] = useColours();
  const by = blend.state.by;
  const found = look.period === null ? -1 : blend.periods.findIndex((p) => p.label === look.period);
  const at = found < 0 ? null : found;
  const sum = useMemo(() => sumOf(blend, at), [blend, at]);
  const pick = (k: number | null) => onLook({ ...look, period: k === null || k === at ? null : (blend.periods[k]?.label ?? null) });
  const go = (k: number) => onLook({ ...look, period: blend.periods[k]?.label ?? null });
  // The products as they were when this page first showed them.
  const whole = useMemo(() => sumOf(blend, null), [blend]);
  // The answers it has, the last the one that counts: the ideal alone without a plant.
  const all = useMemo(() => answersOf(blend), [blend]);
  const several = all.length > 1;
  const lead = all[all.length - 1];
  const words = answerWords(blend);
  const inWords = answerIn(blend);
  const limits = all.length === 3 ? LIMIT_GRID_3 : several ? LIMIT_GRID : SPEC_GRID;
  const was = openedKey(id, by, lead);
  if (!opened.has(was)) opened.set(was, new Map(blend.products.map((p, k) => [p.name, [madeAt(whole.made[k], lead).tonnes, ...blend.periods.map((x) => (lead === 'plan' ? x.made[k]?.plan : lead === 'plant' ? x.made[k]?.plant : x.made[k])?.tonnes)]])));
  // What the charts and the coal's table show.
  const show: PlanShow = !several ? 'ideal' : look.show !== 'both' && all.includes(look.show) ? look.show : 'both';
  const drawn = show === 'both' ? all : [show];
  const made = allAt(sum, lead).inProducts;
  const leftOut = plantLeftOut(blend);
  // What the plant may be set to: those ticked for the scenario, else every one its table's was worked at.
  const ownPlant = partOf(view, 'plant');
  const settings = ownPlant ? plantOf(wide(ownPlant, PLANT_COLUMNS)).densities.map(Number) : (blend.plant?.densities ?? []);
  const shadeWords = `Pale is ${inWords.ideal}, ${all.length === 3 ? `darker ${inWords.plant}, ` : ''}full is ${inWords[lead]}.`;
  const run = useMemo(() => runSum(blend, at), [blend, at]);
  const where = at === null ? 'the run' : periodWords(blend.periods[at].label);
  const since = (name: string) => opened.get(was)?.get(name)?.[at === null ? 0 : at + 1] ?? null;
  const sheets = useMemo(() => productsOf(wide(products, PRODUCT_COLUMNS)), [products]);
  const quality = blend.qualities.some((q) => q.name === look.chart) ? look.chart : '';
  const money = blend.valued && look.chart === VALUE;
  const prices = pricesHeld(view, held, edit);
  const pricing = view.made_by === 'price' || prices.sheets.length > 0;
  const unvalued = blend.valued || view.made_by === 'price' ? '' : givePrices(unpriced(prices.sheets, sheets.map((p) => p.name)), sheets.length);
  // One by rank kept where it's worth more: its ranks count.
  const ranked = !blend.by_price || (!!blend.beside && !blend.plan_by_price);
  const specced = blend.qualities.filter((q) => blend.products.some((p) => p.specs.some((s) => alike(s.quality, q.name)))).map((q) => q.name);
  const source = sum.coal.find((c) => c.source === look.source) ?? sum.coal[0] ?? null;
  const share = (t: number) => (sum.total > 0 ? Math.round((100 * t) / sum.total) : 0);
  const spec = (row: number, column: string, value: string) => void edit.write(products, (rows) => setCell({ columns: wide(products, PRODUCT_COLUMNS).columns, rows }, row, column, value), PRODUCT_COLUMNS);
  const once = (name: string, column: string, value: string) => void edit.write(products, (rows) => setOnProduct({ columns: wide(products, PRODUCT_COLUMNS).columns, rows }, name, column, value), PRODUCT_COLUMNS);
  const soldFor = (name: string, m: { tonnes: number; value: number; qualities: (number | null)[] }) => {
    const move = movesOf(pricesFor(prices.sheets, name)).moves[0];
    const q = move ? blend.qualities.findIndex((x) => alike(x.name, move.quality)) : -1;
    return soldAt(m.value, m.tonnes, move ? { name: move.quality, value: m.qualities[q] ?? null } : null);
  };
  const line = (words: string, small: ReactNode, box: ReactNode, slot: string, number: Record<string, string>) => (
    <div className="grid grid-cols-[minmax(0,1fr)_5.5rem] items-center gap-x-2 py-1" data-slot={slot} {...number}>
      <span>
        {words} {small}
      </span>
      {box}
    </div>
  );
  /** Its price from the start, with any later one beside it: those are on the Prices sheet. */
  const priceLine = (name: string) => {
    const p = pricesFor(prices.sheets, name);
    const next = p?.from.find((f) => f.from && f.price);
    const { price } = priceCell(p, '');
    return line(
      'Price, $',
      next && <span className="text-muted-foreground">{`${tonnePrice(Number(next.price))} from ${fromWords(next.from)}`}</span>,
      prices.editable ? <Box value={price} label={`${name} price`} placeholder="none" onCommit={(w) => prices.write((rows) => setPrice(rows, name, '', plainNumber(w)))} /> : <span className="text-right tabular-nums">{price}</span>,
      'blend-price-line',
      saidCell('prices', partOf(view, 'prices') ?? null, 'price', { product: name, from: '' }),
    );
  };
  const leastLine = (name: string, k: number, least: string) => {
    const said = leastWords(blend, at, k);
    return line(
      'Least, t a month',
      least && said.words && (
        <span className={said.short ? 'text-warning' : 'text-muted-foreground'} data-slot="blend-least-said">
          {said.words}
        </span>
      ),
      products.own_rows ? <Box value={least} label={`${name} least tonnes a month`} placeholder="none" onCommit={(w) => once(name, 'least tonnes', plainNumber(w))} /> : <span className="text-right tabular-nums">{least}</span>,
      'blend-least-line',
      saidCell('products', products, 'least tonnes', { product: name }),
    );
  };

  return (
    <div ref={root} className="flex flex-col gap-3" data-slot="blend-result" data-at={at === null ? 'whole' : blend.periods[at].label} data-coal={sum.total} data-in-products={sum.inProducts} data-rejects={sum.rejects} data-not-placed={sum.notPlaced} data-plant={sum.plant ? sum.plant.inProducts : ''} data-planned={sum.plan ? sum.plan.inProducts : ''} data-campaigns={sum.plan?.campaigns ?? ''} data-changes={sum.plan?.changes ?? ''} data-washed={run?.washed ?? ''} data-could={run?.could ?? ''} data-railed={run?.railed ?? ''}>
      {!hasPlant(view) && (
        <div className="flex flex-wrap items-center gap-3 rounded-md border border-border px-3 py-2" data-slot="blend-plant-offer">
          <span className="min-w-60 flex-1">{noPlantWords(view, blend)}</span>
          <AddPlant view={view} blend={blend} edit={edit} />
        </div>
      )}
      {leftOut && (
        <p className="rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-plant-left-out">
          {leftOut}
        </p>
      )}
      {blend.planned && <NotWashed view={view} blend={blend} at={at} />}
      {unvalued && (
        <p className="max-w-[78ch] text-muted-foreground" data-slot="blend-give-prices">
          {unvalued}
        </p>
      )}
      <WorthLead blend={blend} />
      <WorthCards blend={blend} colours={colours} />
      {blend.rated && (
        <>
          <RunLead blend={blend} />
          <OverRoom blend={blend} open />
          <RunPanels blend={blend} at={at} onPick={pick} colours={colours} />
        </>
      )}
      <BlendCard
        slot="blend-by-period"
        title={blend.rated ? `Products by ${oneOf(by)}` : `By ${oneOf(by)}`}
        small={
          <span className="flex flex-wrap gap-x-3">
            {blend.products.map((p, k) => (
              <span key={p.name} className="whitespace-nowrap">
                {all.map((a) => (
                  <Swatch key={a} colour={answerColour(colours, k, all, a)} />
                ))}
                {p.name}
              </span>
            ))}
            {!several && (
              <span>
                <Swatch colour={colours.rejects} />
                Rejects
              </span>
            )}
            {!several && whole.notPlaced > 1 && (
              <span>
                <Swatch colour={colours.notPlaced} />
                Not placed
              </span>
            )}
          </span>
        }
      >
        <div className="flex flex-wrap items-center gap-3 pb-2">
          <span data-slot="blend-chart-or-table">
            <Choice value={look.table ? 'table' : 'chart'} options={['chart', 'table'] as const} labels={{ chart: 'Chart', table: 'Table' }} onChange={(v) => onLook({ ...look, table: v === 'table' })} label="A chart, or a row a period" />
          </span>
          {!look.table && (
            <span data-slot="blend-chart-of" data-on={money ? 'value' : quality || 'tonnes'}>
              <Choice value={money ? VALUE : quality} options={['', ...(blend.valued ? [VALUE] : []), ...specced]} labels={Object.fromEntries([['', 'Tonnes'], [VALUE, 'Value'], ...specced.map((q) => [q, qualityWords(q)])])} onChange={(chart) => onLook({ ...look, chart })} label={blend.valued ? 'Tonnes, what they sell for, or a quality against its limits' : 'Tonnes, or a quality against its limits'} />
            </span>
          )}
          {!look.table && several && (
            <span data-slot="blend-show" data-on={show}>
              <Choice value={show} options={['both', ...all] as const} labels={{ both: all.length === 3 ? 'All' : 'Both', ...words }} onChange={(show) => onLook({ ...look, show })} label="Every answer beside each other, or one of them" />
            </span>
          )}
          {!look.table && !quality && <span className="text-muted-foreground">{money ? `$M, before washing.${several ? ` ${shadeWords}` : ''}` : several ? `kt. ${shadeWords}` : 'kt. The full height is the coal fed.'}</span>}
          {!look.table && quality && <span className="text-muted-foreground">Each product with a limit on it, the limit dashed.{several && ` ${shadeWords}`}</span>}
        </div>
        {look.table ? <PeriodTable blend={blend} by={by} at={at} onPick={pick} colours={colours} /> : quality ? <QualityChart key="quality" blend={blend} quality={quality} drawn={drawn} at={at} onPick={pick} colours={colours} /> : <TonnesChart key="tonnes" blend={blend} money={money} drawn={drawn} at={at} onPick={pick} colours={colours} />}
      </BlendCard>

      <div className="flex flex-wrap items-center gap-3" data-slot="blend-where">
        <span className="text-sm font-bold">{at === null ? 'The whole run' : periodWords(blend.periods[at].label)}</span>
        <span className="text-muted-foreground" data-slot="blend-headline">
          {run ? (
            <>
              {kt(run.washed)} washed{run.used !== null && `, ${Math.round(run.used)} % of the plant's hours`}
            </>
          ) : (
            <>
              {kt(sum.total)} of coal, {kt(made)} {lead === 'plan' ? 'planned ' : ''}in products{lead === 'plant' && " at the plant's best"} ({share(made)} %)
            </>
          )}
        </span>
        {sum.plan && (
          <span className="text-muted-foreground" data-slot="blend-plan-count">
            {fmt(sum.plan.campaigns)} campaign{sum.plan.campaigns === 1 ? '' : 's'}, {fmt(sum.plan.changes)} density change{sum.plan.changes === 1 ? '' : 's'}
          </span>
        )}
        {at === null ? (
          <span className="text-muted-foreground">Pick a {look.table ? 'row' : 'bar'} for one {oneOf(by)}.</span>
        ) : (
          <span className="flex items-center gap-1">
            <PanelButton row disabled={at === 0} onClick={() => go(at - 1)} aria-label="The period before" data-slot="blend-before">
              <ChevronLeft className="size-3" />
            </PanelButton>
            <PanelButton row disabled={at === blend.periods.length - 1} onClick={() => go(at + 1)} aria-label="The next period" data-slot="blend-after">
              <ChevronRight className="size-3" />
            </PanelButton>
            <PanelButton row onClick={() => pick(null)} data-slot="blend-whole">
              Whole run
            </PanelButton>
          </span>
        )}
      </div>

      {blend.planned && <PlantGantt blend={blend} at={at} onPick={pick} colours={colours} />}

      <div className="grid gap-3" style={{ gridTemplateColumns: `repeat(auto-fit, minmax(${all.length === 3 ? 22 : 19}rem, 1fr))` }}>
        {blend.products.map((p, k) => {
          const m = sum.made[k];
          const { plan, plant } = m;
          // What holds it back is by its own plant's yields where the blend is.
          const by_ = plant ?? m;
          const live = sheets.find((x) => alike(x.name, p.name)) ?? null;
          const changed = sinceWords(madeAt(m, lead).tonnes, since(p.name));
          const none = by_.tonnes <= 0;
          const unmet = p.specs.filter((_, j) => at !== null && m.specs[j].unmet > 0);
          const limit = (s: (typeof p.specs)[number]) => [s.least !== null ? `at least ${s.least}` : '', s.most !== null ? `at most ${s.most}` : ''].filter(Boolean).join(', ');
          const cutSaid = cutWords(p, m, sum.periods, by, blend.by_price);
          return (
            <BlendCard
              key={p.name}
              slot="blend-product"
              title={
                <span data-slot="blend-product-name" data-name={p.name} data-tonnes={m.tonnes} data-plant={plant?.tonnes ?? ''} data-plan={plan?.tonnes ?? ''}>
                  <Swatch colour={productColour(colours, k)} />
                  {p.name}
                </span>
              }
              small={ranked ? `rank ${p.rank}` : undefined}
            >
              <div className="pb-2">
                <span className="text-2xl font-semibold tabular-nums">{kt(madeAt(m, lead).tonnes)}</span>{' '}
                <span className="ml-1 text-muted-foreground" data-slot="blend-product-share">
                  {plan ? plannedWords(plan.tonnes, m.tonnes, inWords.ideal) : plant ? plantWords(plant.tonnes, m.tonnes) : `${share(m.tonnes)} % of the coal`}
                  {changed && ` · ${changed}`}
                </span>
              </div>
              {blend.valued && (
                <div className="pb-2" data-slot="blend-sells" data-value={madeAt(m, lead).value}>
                  {madeAt(m, lead).tonnes > 0.5 ? (
                    <>
                      <b>{millions(madeAt(m, lead).value)}</b>, {soldFor(p.name, madeAt(m, lead))}
                    </>
                  ) : priceLeftOut(blend, k) ? (
                    'None made: its coal is worth more in the others.'
                  ) : (
                    'None to sell.'
                  )}
                </div>
              )}
              {pricing && priceLine(p.name)}
              {leastLine(p.name, k, live?.leastTonnes ?? '')}
              <PlanSteps blend={blend} made={m} k={k} colours={colours} />
              {plant && densitiesRunOut(p, plant, settings) && (
                <p className="pb-1.5 text-muted-foreground" data-slot="blend-densities-run-out">
                  {densitiesRunOut(p, plant, settings)}
                </p>
              )}
              {blend.rated && <ProductPile blend={blend} at={at} name={p.name} />}
              {none && !(at === null && priceLeftOut(blend, k)) && (
                <p className="pb-1.5 text-muted-foreground" data-slot="blend-none">
                  {plan && !plant && 'In the ideal: '}
                  {plant ? (plant.why ? whyWords(blend, plant.why) : "None made at the plant's densities.") : unmet.length ? `No coal here meets ${unmet.map((s) => `${qualityWords(s.quality)} ${limit(s)}`).join(' or ')}, even washed.` : m.why ? `${m.why.charAt(0).toUpperCase()}${m.why.slice(1)}.` : 'None made.'}
                </p>
              )}
              {several && (
                <div className={cn(limits, 'items-end pb-0.5 leading-tight text-muted-foreground')}>
                  <span className="col-span-2">Limit</span>
                  {all.map((a) => (
                    <span key={a} className="text-right">
                      {words[a]}
                    </span>
                  ))}
                </div>
              )}
              {p.specs.flatMap((s, j) =>
                (['least', 'most'] as const)
                  .filter((side) => s[side] !== null)
                  .map((side) => {
                    const met = by_.specs[j];
                    // A spec with both limits is held by the one it came to.
                    const nearer = s.least !== null && s.most !== null && met.came_to !== null ? (Math.abs(met.came_to - s.least) < Math.abs(met.came_to - s.most) ? 'least' : 'most') : side;
                    const holds = !none && met.held > 0 && nearer === side;
                    const approximate = blend.qualities.find((q) => alike(q.name, s.quality))?.approximate;
                    const cell = specCell(sheets, p.name, s.quality, side);
                    return (
                      <div key={`${s.quality}:${j}:${side}`} className={cn(limits, 'border-t border-border py-1.5')} data-slot="blend-spec" data-product={p.name} data-quality={s.quality} data-side={side} data-holds={holds ? 'yes' : 'no'} {...(cell ? numberCell('products', cell.row, `at ${side}`, products) : {})}>
                        <span className="truncate" title={s.quality}>
                          {qualityWords(s.quality)} {side === 'least' ? '≥' : '≤'}
                        </span>
                        {cell && products.own_rows ? <Box value={cell.value} label={`${p.name} ${s.quality} at ${side}`} onCommit={(w) => spec(cell.row, `at ${side}`, w)} /> : <span className="tabular-nums">{s[side]}</span>}
                        <span className={cn('tabular-nums', several ? 'text-right text-muted-foreground' : 'font-semibold')} data-slot="blend-came-to">
                          {qualityText(s.quality, m.specs[j].came_to)}
                        </span>
                        {several ? (
                          all.slice(1).map((a) => (
                            <span key={a} className={cn('text-right tabular-nums', a === lead ? 'font-semibold' : 'text-muted-foreground')} data-slot={`blend-${a}-came-to`}>
                              {qualityText(s.quality, madeAt(m, a).specs[j].came_to)}
                            </span>
                          ))
                        ) : none ? (
                          <Pill tone="plain">none made</Pill>
                        ) : holds ? (
                          <Pill tone="hold">holds it back</Pill>
                        ) : (
                          <Pill tone="ok">met</Pill>
                        )}
                        {(holds || approximate) && (
                          <span className="col-span-full text-muted-foreground" data-slot="blend-worth">
                            {several && holds && <Pill tone="hold">holds {plant ? inWords.plant : inWords.ideal} back</Pill>}{' '}
                            {holds && worthWords(met, sum.periods, by, blend.by_price)} {approximate && 'Averaged by mass, so approximate.'}
                          </span>
                        )}
                      </div>
                    );
                  }),
              )}
              <div className={cn(limits, 'border-t border-border py-1.5')} data-slot="blend-cut" data-product={p.name} data-holds={m.tonnes > 0 && m.cutHeld > 0 ? 'yes' : 'no'} {...saidCell('products', products, 'highest cut', { product: p.name })}>
                <span title="The highest density this product may be washed at; blank for no limit">Cut ≤</span>
                {live && products.own_rows ? <Box value={live.highestCut} label={`${p.name} highest cut density`} onCommit={(w) => once(p.name, 'highest cut', w)} /> : <span className="tabular-nums">{p.highest_cut ?? ''}</span>}
                <span className={cn('tabular-nums', several ? 'text-right text-muted-foreground' : 'font-semibold')} title="The densest cut used">
                  {m.tonnes <= 0 ? '–' : (m.densest ?? 'no cut')}
                </span>
                {several ? (
                  all.slice(1).map((a) => (
                    <span key={a} className={cn('text-right tabular-nums', a === lead ? 'font-semibold' : 'text-muted-foreground')} title="The densest it was washed at">
                      {madeAt(m, a).densest ?? '–'}
                    </span>
                  ))
                ) : p.highest_cut === null ? <Pill tone="plain">no limit</Pill> : none && m.cutHeld === 0 ? <Pill tone="plain">none made</Pill> : m.cutHeld > 0 ? <Pill tone="hold">holds it back</Pill> : <Pill tone="ok">met</Pill>}
                {cutSaid && (
                  <span className="col-span-full text-muted-foreground" data-slot="blend-cut-said">
                    {several && m.tonnes > 0 && m.cutHeld > 0 && <Pill tone="hold">holds {inWords.ideal} back</Pill>} {cutSaid}
                  </span>
                )}
              </div>
              {plan && at !== null && plan.why && (
                <p className="pt-1.5 text-muted-foreground" data-slot="blend-plan-why">
                  In the plan: {whyWords(blend, plan.why)}
                </p>
              )}
            </BlendCard>
          );
        })}
        {lead === 'plant' && <WashedAt blend={blend} sum={sum} />}
      </div>

      {blend.rated && <MassBalance blend={blend} at={at} where={where} colours={colours} />}

      {blend.planned && <Campaigns blend={blend} at={at} where={where} colours={colours} />}

      <div className="@container">
        <div className="grid items-start gap-3 @4xl:grid-cols-[minmax(0,3fr)_minmax(18rem,2fr)]">
          <CoalTable blend={blend} sum={sum} answer={show === 'both' ? lead : show} picked={source?.source ?? null} onPick={(s) => onLook({ ...look, source: s })} colours={colours} />
          {source && <SourceCard key={source.source} id={id} blend={blend} source={source.source} period={at === null ? null : blend.periods[at].label} colours={colours} />}
        </div>
      </div>
      <Checks blend={blend} sum={sum} at={at} view={view} />
    </div>
  );
}

function PeriodTable({ blend, by, at, onPick, colours }: { blend: BlendView; by: string; at: number | null; onPick: (k: number) => void; colours: BlendColours }) {
  const sums = useMemo(() => blend.periods.map((_, k) => sumOf(blend, k)), [blend]);
  const spot = (name: string) => blend.qualities.findIndex((q) => alike(q.name, name));
  const all = answersOf(blend);
  const lead = all[all.length - 1];
  const words = answerWords(blend);
  const inMoney = (k: number) => {
    const m = moneyAt(blend, k, lead);
    return m ? [...m.sells, m.washing, m.worth] : [];
  };
  return (
    <>
      <div className="max-h-[21rem] overflow-auto">
        <table className="w-full text-xs" data-slot="blend-period-table" data-rows={sums.length}>
          <thead className="sticky top-0 bg-card">
            <tr className="border-b border-border">
              <th className={TH}>{by === 'reporting' ? 'Period' : BY_WORDS[by as BlendBy]}</th>
              <th className={THN}>{blend.rated ? 'Coal dug, t' : 'Coal fed, t'}</th>
              {blend.rated && (
                <>
                  <th className={THN}>Washed, t</th>
                  <th className={THN}>Hours for, t</th>
                  <th className={TH}>Held back by</th>
                  <th className={THN}>On ROM piles, t</th>
                </>
              )}
              {blend.products.map((p, k) => [
                <th key={p.name} className={THN}>
                  <Swatch colour={productColour(colours, k)} />
                  {p.name}
                  {all.length > 1 && ` ${words.ideal.toLowerCase()}`}, t
                </th>,
                ...all.slice(1).map((a) => (
                  <th key={`${p.name}:${a}`} className={THN}>
                    {words[a]}, t
                  </th>
                )),
                ...p.specs.map((s, j) => (
                  <th key={`${p.name}:${j}`} className={THN}>
                    {qualityWords(s.quality)}
                  </th>
                )),
              ])}
              <th className={THN}>Rejects, t</th>
              {blend.rated ? <th className={THN}>Railed, t</th> : <th className={THN}>Not placed, t</th>}
              {blend.valued && (
                <>
                  {blend.products.map((p, k) => (
                    <th key={`${p.name}:$`} className={THN}>
                      <Swatch colour={productColour(colours, k)} />
                      {p.name}, $M
                    </th>
                  ))}
                  <th className={THN}>Washing, $M</th>
                  <th className={THN}>Worth, $M</th>
                </>
              )}
            </tr>
          </thead>
          <tbody>
            {sums.map((s, k) => (
              <tr key={blend.periods[k].label} className={cn('cursor-pointer border-b border-border/60 hover:bg-accent', at === k && 'bg-selection')} data-slot="blend-period-row" data-label={blend.periods[k].label} aria-selected={at === k} {...picks(() => onPick(k))}>
                <td className={TD}>{periodWords(blend.periods[k].label)}</td>
                <td className={TDN}>{blend.rated ? tonnes(s.total) : fmt(s.total)}</td>
                {blend.rated && (
                  <>
                    <td className={TDN}>{tonnes(blend.periods[k].run?.washed ?? 0)}</td>
                    <td className={TDN}>{tonnes(blend.periods[k].run?.could_wash ?? 0)}</td>
                    <td className={TD}>{blend.periods[k].run?.held}</td>
                    <td className={TDN}>{tonnes(pilesOf(blend, k, 'ROM').reduce((a, p) => a + p.end, 0))}</td>
                  </>
                )}
                {blend.products.map((p, n) => [
                  <td key={p.name} className={TDN}>
                    {tonnes(s.made[n].tonnes)}
                  </td>,
                  ...all.slice(1).map((a) => (
                    <td key={`${p.name}:${a}`} className={cn(TDN, a === lead && 'font-semibold')}>
                      {tonnes(madeAt(s.made[n], a).tonnes)}
                    </td>
                  )),
                  ...p.specs.map((spec, j) => {
                    if (all.length > 1)
                      return (
                        <td key={`${p.name}:${j}`} className={TDN}>
                          {qualityText(spec.quality, madeAt(s.made[n], lead).specs[j].came_to)}
                        </td>
                      );
                    const holds = s.made[n].specs[j].held > 0;
                    return (
                      <td key={`${p.name}:${j}`} className={cn(TDN, holds && 'font-semibold text-warning')} title={holds ? 'Holds it back' : undefined} data-holds={holds ? 'yes' : undefined}>
                        {qualityText(spec.quality, s.made[n].specs[j].came_to ?? s.made[n].qualities[spot(spec.quality)] ?? null)}
                      </td>
                    );
                  }),
                ])}
                <td className={TDN}>{tonnes(allAt(s, lead).rejects)}</td>
                <td className={TDN}>{tonnes(blend.rated ? (blend.periods[k].run?.railed ?? 0) : allAt(s, lead).notPlaced)}</td>
                {inMoney(k).map((v, n) => (
                  <td key={`$${n}`} className={TDN} data-slot="blend-period-money">
                    {fmt(v / 1e6, 1)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="pt-2 text-muted-foreground">{blend.rated ? "The qualities and rejects are the plan's. Hours for is what the plant's hours could wash; on ROM piles is at the end." : all.length > 1 ? `The qualities, rejects and coal not placed are ${lead === 'plan' ? "the plan's" : "of the plant's best"}.` : 'Bold brown: the quality that held the product back.'}</p>
    </>
  );
}

/** A period in words, as the charts say it on hover. */
function periodHtml(blend: BlendView, k: number, quality: string | null): string {
  const s = sumOf(blend, k);
  const q = quality === null ? -1 : blend.qualities.findIndex((x) => x.name === quality);
  const all = answersOf(blend);
  const words = answerIn(blend);
  const m = moneyAt(blend, k, all[all.length - 1]);
  const sells = (n: number) => (m ? `, ${millions(m.sells[n])}` : '');
  const money = m ? [`Washing ${millions(m.washing)}`, `Worth ${millions(m.worth)}`] : [];
  if (all.length > 1)
    return [
      `<b>${escaped(periodWords(blend.periods[k].label))}</b>: ${fmt(s.total)} t of coal`,
      ...blend.products.map((p, n) => {
        const of = (t: number, values: (number | null)[], what: string) => `${kt(t)} ${what}${q >= 0 && values[q] != null ? ` at ${qualityText(quality as string, values[q])}` : ''}`;
        return `${escaped(p.name)}: ${all.map((a) => of(madeAt(s.made[n], a).tonnes, madeAt(s.made[n], a).qualities, words[a].replace('the ', ''))).join(', ')}${sells(n)}`;
      }),
      ...money,
    ].join('<br/>');
  return [
    `<b>${escaped(periodWords(blend.periods[k].label))}</b>: ${fmt(s.total)} t of coal`,
    ...blend.products.map((p, n) => `${escaped(p.name)} ${fmt(s.made[n].tonnes)} t${q >= 0 && s.made[n].qualities[q] != null ? `, ${escaped(qualityWords(quality as string))} ${qualityText(quality as string, s.made[n].qualities[q])}` : ''}${sells(n)}`),
    `Rejects ${fmt(s.rejects)} t`,
    ...(s.notPlaced > 0.5 ? [`Not placed ${fmt(s.notPlaced)} t`] : []),
    ...money,
  ].join('<br/>');
}

/** Each period's products in tonnes, or by what they sell for, with a dashed line where a price changes. */
function TonnesChart({ blend, money, drawn, at, onPick, colours }: { blend: BlendView; money: boolean; drawn: readonly Answer[]; at: number | null; onPick: (k: number) => void; colours: BlendColours }) {
  const option = useMemo(
    () => (el: HTMLElement) => {
      const muted = cssColour(el, '--muted-foreground', '#777');
      const line = cssColour(el, '--border', '#ddd');
      const surface = cssColour(el, '--background', '#fff');
      const ink = cssColour(el, '--foreground', '#222');
      const changes = priceChanges(blend);
      const sums = blend.periods.map((_, k) => sumOf(blend, k));
      const all = answersOf(blend);
      // With more than one answer the products alone, a stack an answer, the ideal's pale; without, everything fed.
      const bars = all.length > 1
        ? drawn.flatMap((a) => blend.products.map((p, k) => ({ name: `${p.name}, ${a}`, stack: a, colour: answerColour(colours, k, all, a), of: (s: BlendSum) => (money ? madeAt(s.made[k], a).value : madeAt(s.made[k], a).tonnes) })))
        : money
          ? blend.products.map((p, k) => ({ name: p.name, stack: 'coal', colour: productColour(colours, k), of: (s: BlendSum) => s.made[k].value }))
          : [...blend.products.map((p, k) => ({ name: p.name, stack: 'coal', colour: productColour(colours, k), of: (s: BlendSum) => s.made[k].tonnes })), { name: 'Rejects', stack: 'coal', colour: colours.rejects, of: (s: BlendSum) => s.rejects }, { name: 'Not placed', stack: 'coal', colour: colours.notPlaced, of: (s: BlendSum) => s.notPlaced }];
      return {
        tooltip: { trigger: 'axis', axisPointer: { type: 'none' }, formatter: (p: { dataIndex: number }[]) => (p[0] ? periodHtml(blend, p[0].dataIndex, null) : '') },
        grid: { left: LEFT, right: RIGHT, top: 10, bottom: 24 },
        xAxis: { type: 'category', data: blend.periods.map((p) => periodWords(p.label)), axisLabel: { color: muted, fontSize: 11, hideOverlap: true }, axisTick: { show: false }, axisLine: { lineStyle: { color: line } } },
        yAxis: { type: 'value', axisLabel: { color: muted, fontSize: 11, formatter: (v: number) => fmt(v / (money ? 1e6 : 1000), v !== 0 && Math.abs(v) < (money ? 5e6 : 5000) ? 1 : 0) }, splitLine: { lineStyle: { color: line } } },
        series: [...bars.map((b) => ({ type: 'bar', stack: b.stack, name: b.name, barMaxWidth: [46, 46, 24, 18][drawn.length], barGap: '6%', barCategoryGap: '28%', data: sums.map((s) => b.of(s)), itemStyle: { color: b.colour, borderColor: surface, borderWidth: 1 } })), priceMarks(changes, muted, ink, surface)],
      };
    },
    [blend, money, drawn.join(), colours],
  );
  return <PeriodChart blend={blend} at={at} onPick={onPick} height={220} option={option} slot="blend-tonnes-chart" />;
}

/** A dashed line at the start of each period a price changes in, with the new price beside it. */
function priceMarks(changes: { at: number; words: string }[], line: string, ink: string, surface: string) {
  return {
    type: 'custom',
    name: 'Prices',
    silent: true,
    z: 5,
    data: changes.map((c) => [c.at, 0]),
    renderItem: (params: { dataIndex: number; coordSys: { y: number; height: number; x: number; width: number } }, api: { value: (i: number) => number; coord: (v: number[]) => number[]; size: (v: number[]) => number[] }) => {
      const { y, height, x: left, width } = params.coordSys;
      const x = api.coord([api.value(0), 0])[0] - api.size([1, 0])[0] / 2;
      // Beside the line, on the side with room for it.
      const right = x > left + width * 0.75;
      return {
        type: 'group',
        children: [
          { type: 'line', shape: { x1: x, x2: x, y1: y, y2: y + height }, style: { stroke: line, lineDash: [3, 3], lineWidth: 1 } },
          { type: 'text', style: { text: changes[params.dataIndex].words, x: right ? x - 5 : x + 5, y, align: right ? 'right' : 'left', fill: ink, fontSize: 11, stroke: surface, lineWidth: 4 } },
        ],
      };
    },
  };
}

function QualityChart({ blend, quality, drawn: answers, at, onPick, colours }: { blend: BlendView; quality: string; drawn: readonly Answer[]; at: number | null; onPick: (k: number) => void; colours: BlendColours }) {
  const q = blend.qualities.findIndex((x) => x.name === quality);
  const shown = blend.products.map((p, k) => ({ p, k, specs: p.specs.filter((s) => alike(s.quality, quality)) })).filter((x) => x.specs.length);
  const each = 138;
  const option = useMemo(
    () => (el: HTMLElement) => {
      const ink = cssColour(el, '--foreground', '#222');
      const muted = cssColour(el, '--muted-foreground', '#777');
      const line = cssColour(el, '--border', '#ddd');
      const surface = cssColour(el, '--background', '#fff');
      const labels = blend.periods.map((p) => periodWords(p.label));
      const lines = shown.map(({ p, k, specs }) => {
        const limits = specs.flatMap((s) => [s.least, s.most]).filter((v): v is number => v !== null);
        const drawn = answers.map((a) => ({ values: blend.periods.map((x) => (a === 'ideal' ? x.made[k] : x.made[k]?.[a])?.qualities[q] ?? null), colour: answerColour(colours, k, answersOf(blend), a) }));
        return { p, limits, drawn, ...qualityRange(drawn.flatMap((d) => d.values), limits) };
      });
      return {
        tooltip: { trigger: 'axis', formatter: (p: { dataIndex: number }[]) => (p[0] ? periodHtml(blend, p[0].dataIndex, quality) : '') },
        grid: lines.map((_, n) => ({ left: LEFT, right: RIGHT, top: 28 + n * each, height: each - 58 })),
        xAxis: lines.map((_, n) => ({ type: 'category', gridIndex: n, data: labels, axisLabel: { color: muted, fontSize: 11, hideOverlap: true }, axisTick: { show: false }, axisLine: { onZero: false, lineStyle: { color: line } } })),
        yAxis: lines.map((l, n) => ({ type: 'value', gridIndex: n, min: l.min, max: l.max, name: `${l.p.name}, ${qualityIn(quality)}`, nameTextStyle: { color: ink, align: 'left', padding: [0, 0, 0, -44] }, axisLabel: { color: muted, fontSize: 11, showMinLabel: false, showMaxLabel: false, formatter: (v: number) => qualityText(quality, v) }, splitNumber: 2, splitLine: { show: false } })),
        series: lines.flatMap((l, n) => l.drawn.map((d, first) => ({
          type: 'line',
          name: l.p.name,
          xAxisIndex: n,
          yAxisIndex: n,
          data: d.values.map((v) => v ?? '-'),
          symbol: 'circle',
          symbolSize: 8,
          lineStyle: { width: 2 },
          itemStyle: { color: d.colour, borderColor: surface, borderWidth: 1.5 },
          markLine: first > 0 ? undefined : { silent: true, symbol: 'none', lineStyle: { color: ink, type: 'dashed', width: 1 }, label: { position: 'insideEndTop', color: ink, fontSize: 11, formatter: '{c}' }, data: l.limits.map((v) => ({ yAxis: v })) },
        }))),
      };
    },
    [blend, quality, answers.join(), colours],
  );
  return <PeriodChart blend={blend} at={at} onPick={onPick} height={Math.max(1, shown.length) * each} option={option} slot="blend-quality-chart" />;
}

function CoalTable({ blend, sum, answer, picked, onPick, colours }: { blend: BlendView; sum: BlendSum; answer: Answer; picked: string | null; onPick: (source: string) => void; colours: BlendColours }) {
  const first = blend.qualities[0]?.name ?? null;
  const plan = answer === 'plan';
  const piled = plan && blend.rated;
  const none = sum.noYield > 1;
  const all = allAt(sum, answer);
  const on = (of: 'start' | 'end') => sum.coal.reduce((a, c) => a + (c.plan?.[of] ?? 0), 0);
  return (
    <BlendCard slot="blend-coal" title="Where the coal went" small={`${answersOf(blend).length > 1 ? `${answer === 'plant' ? 'at' : 'in'} ${answerIn(blend)[answer]}, ` : ''}tonnes; pick a source`} flush>
      <div className="max-h-[26rem] overflow-auto">
        <table className="w-full text-xs" data-rows={sum.coal.length}>
          <thead className="sticky top-0 bg-card">
            <tr className="border-b border-border">
              <th className={TH}>Coal</th>
              {piled && <th className={THN}>On its pile at the start</th>}
              <th className={THN}>{piled ? 'Dug' : 'Coal fed'}</th>
              {first && <th className={THN}>Raw {qualityIn(first)}</th>}
              {plan && <th className={TH}>Feed group</th>}
              {blend.products.map((p, k) => (
                <th key={p.name} className={THN}>
                  <Swatch colour={productColour(colours, k)} />
                  {p.name}
                </th>
              ))}
              <th className={THN}>Rejects</th>
              <th className={THN}>{piled ? 'Left on its pile' : 'Not placed'}</th>
            </tr>
          </thead>
          <tbody>
            {sum.coal.map((c) => (
              <tr key={c.source} className={cn('cursor-pointer border-b border-border/60 hover:bg-accent', picked === c.source && 'bg-selection')} data-slot="blend-coal-row" data-source={c.source} aria-selected={picked === c.source} {...picks(() => onPick(c.source))}>
                <td className={TD}>
                  {c.source || 'All of it'} {c.on_default > 1 && <Pill tone="hold">default curve</Pill>}
                  {none && c.no_yield > 1 && (
                    <span title={`${kt(c.no_yield)} of it has no yield from ${blend.plant?.name ?? 'the plant'}, so it isn't placed`} data-slot="blend-no-yield">
                      <Pill tone="hold">no plant yield</Pill>
                    </span>
                  )}
                </td>
                {piled && <td className={TDN}>{tonnes(c.plan?.start ?? 0)}</td>}
                <td className={TDN}>{tonnes(c.tonnes)}</td>
                {first && <td className={TDN}>{qualityText(first, c.raw[0] ?? null)}</td>}
                {plan && <td className={TD}>{c.plan?.group}</td>}
                {coalAt(c, answer).into.map((t, k) => (
                  <td key={blend.products[k].name} className={TDN}>
                    {tonnes(t)}
                  </td>
                ))}
                <td className={TDN}>{tonnes(coalAt(c, answer).rejects)}</td>
                <td className={TDN}>{tonnes(piled ? (c.plan?.end ?? 0) : coalAt(c, answer).not_placed)}</td>
              </tr>
            ))}
            <tr className="border-t border-foreground/40 font-semibold" data-slot="blend-coal-all">
              <td className={TD}>All</td>
              {piled && <td className={TDN}>{tonnes(on('start'))}</td>}
              <td className={TDN}>{tonnes(sum.total)}</td>
              {first && <td className={TDN}>{qualityText(first, averageOf(sum.coal, (c) => c.raw[0] ?? null))}</td>}
              {plan && <td />}
              {sum.made.map((m, k) => (
                <td key={blend.products[k].name} className={TDN}>
                  {tonnes(madeAt(m, answer).tonnes)}
                </td>
              ))}
              <td className={TDN}>{tonnes(all.rejects)}</td>
              <td className={TDN}>{tonnes(piled ? on('end') : all.notPlaced)}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </BlendCard>
  );
}

/** One source's coal by density: how much of each fraction went to each product, and what was rejected. */
function SourceCard({ id, blend, source, period, colours }: { id: string; blend: BlendView; source: string; period: string | null; colours: BlendColours }) {
  const [rows, setRows] = useState<BlendFraction[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    scheduleBlendFractions(id, source, period)
      .then((r) => live && (setRows(r), setError(null)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [id, source, period, blend]);
  const first = blend.qualities[0]?.name ?? null;
  const most = Math.max(1, ...(rows ?? []).map((r) => r.tonnes));
  return (
    <BlendCard slot="blend-source" title={<span data-source={source}>{source || 'All the coal'}, by density</span>} small={`where each fraction went${answersOf(blend).length > 1 ? ` in ${answerIn(blend).ideal}` : ''}`}>
      {error ? (
        <p className="text-destructive">{error}</p>
      ) : (
        <div className="grid grid-cols-[6rem_3.5rem_minmax(3.75rem,1fr)] items-center gap-x-3 gap-y-1.5" data-slot="blend-fractions" data-rows={rows?.length ?? 0}>
          <span className="font-semibold">Density</span>
          <span className="font-semibold">{first ? qualityWords(first) : ''}</span>
          <span className="font-semibold">Tonnes</span>
          {(rows ?? []).map((r) => {
            const band = r.fraction.charAt(0).toUpperCase() + r.fraction.slice(1);
            const said = [`${band}: ${fmt(r.tonnes)} t`, ...r.into.map((t, k) => (t > 0.5 ? `${blend.products[k]?.name} ${fmt(t)} t` : '')), r.rejects > 0.5 ? `Rejects ${fmt(r.rejects)} t` : '', r.not_placed > 0.5 ? `Not placed ${fmt(r.not_placed)} t` : ''].filter(Boolean).join('\n');
            const parts = [...r.into.map((t, k) => ({ t, colour: productColour(colours, k) })), { t: r.rejects, colour: colours.rejects }, { t: r.not_placed, colour: colours.notPlaced }].filter((p) => p.t > 0.5);
            return [
              <span key={`${r.fraction}-d`}>{band}</span>,
              <span key={`${r.fraction}-q`} className="tabular-nums">
                {first ? qualityText(first, r.qualities[0] ?? null) : ''}
              </span>,
              <span key={`${r.fraction}-t`} className="flex h-4 gap-0.5" style={{ width: `${(100 * r.tonnes) / most}%` }} title={said} role="img" aria-label={said} data-slot="blend-fraction" data-fraction={r.fraction} data-tonnes={r.tonnes}>
                {parts.map((p, k) => (
                  <i key={k} className="block min-w-px rounded-sm" style={{ flex: p.t, background: p.colour }} />
                ))}
              </span>,
            ];
          })}
        </div>
      )}
      {rows?.length === 0 && <p className="pt-1 text-muted-foreground">None of it is dug then.</p>}
      <p className="pt-2.5 text-muted-foreground">{blend.plant?.used ? 'Grey is rejects, and coal not placed.' : "Grey is rejects, including what the plant's efficiency loses."}</p>
    </BlendCard>
  );
}

function Checks({ blend, sum, at, view }: { blend: BlendView; sum: BlendSum; at: number | null; view: ScheduleSetupView }) {
  const balance = blend.rated ? balanceOf(blend, at) : null;
  // Products and rejects come out wetter than the coal went in, where moistures are given: that water went in too.
  const water = sum.coal.reduce((a, c) => a + c.water, 0);
  const wet = water > 1;
  const gap = Math.abs(sum.total + water - sum.inProducts - sum.rejects - sum.notPlaced);
  const fallback = sum.coal.reduce((a, c) => a + c.on_default, 0);
  const clean = sum.coal.some((c) => c.clean !== null) ? sum.coal.reduce((a, c) => a + (c.clean ?? 0), 0) : null;
  const raws = blend.qualities.map((q, k) => ({ q, c: rawCheck(sum.coal, k) })).filter((x) => x.c !== null);
  const line = (good: boolean, name: string, title: string, words: string) => (
    <div key={name} className="grid grid-cols-[1rem_minmax(0,1fr)] gap-x-2 py-0.5" data-slot="blend-check" data-check={name} data-ok={good ? 'yes' : 'no'}>
      <span className={good ? 'text-ok' : 'font-bold text-warning'}>{good ? '✓' : '!'}</span>
      <span>
        <b>{title}</b> <span className="text-muted-foreground">{words}</span>
      </span>
    </div>
  );
  return (
    <BlendCard slot="blend-checks" title="Checks">
      {line(gap <= Math.max(1, sum.total * 1e-6), 'adds up', 'The coal adds up.', gap <= Math.max(1, sum.total * 1e-6) ? `Products, rejects and coal not placed equal the coal fed${wet ? ` and the ${kt(water)} of water the plant adds` : ''}.` : `${fmt(gap)} t apart.`)}
      {sum.plant &&
        ((apart: number) => line(apart <= Math.max(1, sum.total * 1e-6), 'plant adds up', "The plant's best adds up.", apart <= Math.max(1, sum.total * 1e-6) ? 'Its products, rejects and coal not placed equal the same coal.' : `${fmt(apart)} t apart.`))(Math.abs(sum.total + sum.plant.water - sum.plant.inProducts - sum.plant.rejects - sum.plant.notPlaced))}
      {sum.plant && sum.noYield > 1 && line(false, 'no yield', `${kt(sum.noYield)} of coal has no yield from ${blend.plant?.name}.`, "It isn't placed, in the perfect cut either: look at its washability on the table.")}
      {balance && line(balance.ok, 'plan adds up', 'The plan adds up.', balance.ok ? `${balance.wet ? 'Its solids in, from the piles and the pit,' : 'Its coal in, from the piles and the pit,'} equal what came out and what's left.` : `${fmt(balance.apart)} t apart.`)}
      {sum.plan &&
        !balance &&
        ((apart: number) => line(apart <= Math.max(1, sum.total * 1e-6), 'plan adds up', 'The plan adds up.', apart <= Math.max(1, sum.total * 1e-6) ? 'Its products, rejects and coal not washed equal the coal fed.' : `${fmt(apart)} t apart.`))(Math.abs(sum.total - sum.plan.inProducts - sum.plan.rejects - sum.plan.notPlaced))}
      {raws.map(({ q, c }) => c && line(c.ok, `raw ${q.name}`, `Raw ${qualityIn(q.name)} ${qualityText(q.name, c.curves)} by the curves, ${qualityText(q.name, c.reserves)} in the reserves.`, c.ok ? 'Close enough.' : 'Too far apart: look at the washability or the stone.'))}
      {raws.length === 0 && line(false, 'raw', "Raw quality isn't checked.", "Feed names no field of the reserves' own.")}
      {line(fallback < 1, 'default', fallback < 1 ? 'No coal on a default curve.' : `${kt(fallback)} of coal on the default curve.`, fallback < 1 ? 'All of it has a curve of its own.' : 'It has no washability of its own.')}
      {clean !== null && line(true, 'clean', `The reserves' own clean coal: ${kt(clean)}.`, `${sum.plant ? "The plant's best makes" : 'The blend makes'} ${kt(sum.plant?.inProducts ?? sum.inProducts)}. The reserves' has no specs and no blending.`)}
      <p className="pt-1 text-muted-foreground">
        {view.name}'s run is only read: nothing it dug, or when, changes with a blend.
      </p>
    </BlendCard>
  );
}

// ---- The first time --------------------------------------------------------------------------------------------------

/** A CSV picked and handed on as words. */
function CsvButton({ children, onRead, slot, title, ribbon }: { children: ReactNode; onRead: (name: string, text: string) => void; slot: string; title: string; ribbon?: boolean }) {
  const file = useRef<HTMLInputElement>(null);
  return (
    <>
      <input
        ref={file}
        type="file"
        accept=".csv,text/csv"
        className="hidden"
        aria-label="The CSV"
        onChange={(e) => {
          const f = e.target.files?.[0];
          e.target.value = '';
          if (f) void f.text().then((text) => onRead(f.name.replace(/\.csv$/i, ''), text));
        }}
        data-slot={`${slot}-file`}
      />
      {ribbon ? (
        <RibbonButton icon={<FileUp />} onClick={() => file.current?.click()} title={title} slot={slot}>
          {children}
        </RibbonButton>
      ) : (
        <PanelButton onClick={() => file.current?.click()} title={title} data-slot={slot}>
          <FileUp className="size-3" /> {children}
        </PanelButton>
      )}
    </>
  );
}

/** A CSV made a table and picked as a part, the one before taken out with it where the scenario owned it. */
const readPart = (held: BlendHeld, schedule: string, part: 'products' | 'prices' | 'feed' | 'washability') => (name: string, csv: string) =>
  void held.asOne(async (run) => {
    const made = await run('table.import', { name, csv });
    const id = made.record?.outputs[0]?.id;
    const set = await run('schedule.set', { schedule, parts: { [part]: id } });
    return set.record?.messages[0] ?? 'Read in';
  });

const PRICES_TIP = 'A header of product, from, price, quality, base, off per 1; a row a product and a date, like 2028-01-01, none for from the start. It takes the place of the prices there now';
const PRODUCTS_TIP = 'A header of product, rank, quality, at least, at most, efficiency, highest cut, least tonnes, most tonnes; a row a spec. It takes the place of the products there now';
const WASH_TIP = 'A header of the levels it goes by (Seam), density, mass, then the qualities; a row a fraction, lightest first, a curve ending with a row with no density, its sinks';

/** Nothing to blend with yet: another scenario's products and feed copied, a CSV read, or typed from a first row. */
function FirstProducts({ view, held, missing }: { view: ScheduleSetupView; held: BlendHeld; missing: boolean }) {
  const tree = useSyncExternalStore(onTree, treeNow);
  const others = (tree?.scenarios ?? []).filter((s) => s.id !== view.id && s.parts.some((p) => p.part === 'products' && p.id) && s.parts.some((p) => p.part === 'feed' && p.id));
  // Products alone aren't enough: which coal goes to the plant is still to say.
  const typed = !!partOf(view, 'products')?.rows.some((r) => r.some((w) => w.trim()));
  const procs = partOf(view, 'processes');
  const at = (name: string) => procs?.columns.findIndex((c) => alike(c.name, name)) ?? -1;
  // The process that digs coal, by its name or the field it takes down: a first row to change, not a guess kept quiet.
  const coal = procs?.rows.find((r) => /coal/i.test(`${r[at('process')] ?? ''} ${r[at('field')] ?? ''}`))?.[at('process')] ?? '';
  const type = () =>
    held.asOne(async (run) => {
      for (const part of ['products', 'feed']) if (!partOf(view, part)) await run('schedule.make_part', { schedule: view.id, part });
      const now = await scheduleSetup(view.id);
      // A first row, every column given: the others empty.
      const fill = async (part: string, first: Record<string, string>) => {
        const t = partOf(now, part);
        const columns = t?.columns.map((c) => c.name) ?? [];
        if (t && t.rows.length === 0) await run('table.set_rows', { table: t.id, columns, rows: [columns.map((c) => first[c.trim().toLowerCase()] ?? '')] });
      };
      await fill('products', { product: 'Product 1', rank: '1', quality: 'ash' });
      if (coal) await fill('feed', { process: coal });
      return `${view.name}: products and a feed to fill in`;
    });
  return (
    <BlendCard slot="blend-first" title={`${view.name} has no ${typed ? 'feed' : 'products'} yet`}>
      <div className="flex flex-wrap items-center gap-2">
        {others.map((s) => (
          <PanelButton
            key={s.id}
            variant="default"
            data-slot="blend-copy-from"
            data-from={s.name}
            title={`Its own copy of ${s.name}'s products and feed, and the washability ${s.name} reads`}
            onClick={() =>
              void held.asOne(async (run) => {
                const id = (part: string) => s.parts.find((p) => p.part === part)?.id ?? null;
                const wash = view.parts.find((p) => p.part === 'washability')?.id ? {} : id('washability') ? { washability: id('washability') } : {};
                const set = await run('schedule.set', { schedule: view.id, parts: { products: id('products'), feed: id('feed'), ...wash } });
                return set.record?.messages[0] ?? 'Copied';
              })
            }
          >
            Copy {s.name}&apos;s products and feed
          </PanelButton>
        ))}
        <CsvButton onRead={readPart(held, view.id, 'products')} slot="blend-read-products" title={PRODUCTS_TIP}>
          {typed ? 'Read other products from a CSV…' : 'Read products from a CSV…'}
        </CsvButton>
        <PanelButton onClick={() => void type().then((done) => done && showBlendSheet(typed ? 'feed' : 'products'))} data-slot="blend-type">
          {typed ? 'Set up the feed' : 'Type them'}
        </PanelButton>
        {!missing && <span className="text-muted-foreground">or fill in Products and Feed, on the ribbon.</span>}
      </div>
    </BlendCard>
  );
}

// ---- Products and Feed -----------------------------------------------------------------------------------------------

function ProductsSheet({ view, t, edit, blend, held }: { view: ScheduleSetupView; t: SetupTableView; edit: PathEdit; blend: BlendView | null; held: BlendHeld }) {
  const [root, colours] = useColours();
  const columns = wide(t, PRODUCT_COLUMNS).columns;
  const sheets = useMemo(() => productsOf(wide(t, PRODUCT_COLUMNS)), [t]);
  const wash = partOf(view, 'washability');
  const known = [...new Set([...(wash ? washQualities(wash) : []), ...(blend?.qualities.map((q) => q.name) ?? []), ...sheets.flatMap((p) => p.specs.map((s) => s.quality))].filter(Boolean))];
  const write = (next: (rows: Rows) => string[][]) => void edit.write(t, (rows) => next({ columns, rows }), PRODUCT_COLUMNS);
  const once = (p: ProductSheet, column: string, value: string) => write((rows) => setOnProduct(rows, p.name, column, value));
  const said = (p: ProductSheet, column: string) => saidCell('products', t, column, { product: p.name });
  const prices = partOf(view, 'prices');
  /** Its prices named for it again, or gone with it, one undo with the product's own change. */
  const withPrices = (p: ProductSheet, name: string | null, next: (rows: Rows) => string[][]) => {
    if (!prices?.own_rows || !pricesFor(pricesOf(wide(prices, PRICE_COLUMNS)), p.name)) return write(next);
    void held.asOne(async (run) => {
      const now = await scheduleSetup(view.id);
      const [own, its] = [partOf(now, 'products'), partOf(now, 'prices')];
      if (!own || !its) throw new Error('Its products or prices are gone');
      await run('table.set_rows', rowsFor(own, PRODUCT_COLUMNS, next));
      await run('table.set_rows', rowsFor(its, PRICE_COLUMNS, (rows) => renamePrices(rows, p.name, name)));
      return name === null ? `${p.name} and its prices taken out` : `${p.name} is ${name} now, its prices with it`;
    });
  };
  const rename = (p: ProductSheet, name: string) => {
    if (!name) return edit.say(refused('A product needs a name'));
    if (sheets.some((x) => x !== p && alike(x.name, name))) return edit.say(refused(`${name} is a product already`));
    withPrices(p, name, (rows) => setOnProduct(rows, p.name, 'product', name));
  };
  const past = blend?.plant ? pastAsh(sheets) : null;
  const unused = (p: ProductSheet) => known.find((q) => !p.specs.some((s) => alike(s.quality, q))) ?? '';
  if (!t.own_rows) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  return (
    <div ref={root} className="flex flex-col gap-3">
      <BlendCard slot="blend-products-sheet" title="Products" small={`${view.name}'s own, copied with it`} flush>
        <table className="w-full text-xs" data-products={sheets.length}>
          <thead>
            <tr className="border-b border-border">
              {['Product', 'Rank', 'Efficiency, %', 'Highest cut', 'Least, t a month', 'Most, t a month', 'Quality', 'At least', 'At most', ''].map((h) => (
                <th key={h} className={['Product', 'Quality', ''].includes(h) ? TH : THN}>
                  {h}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {sheets.map((p, k) =>
              p.specs.map((s, j) => (
                <tr key={s.row} className={cn('border-border/60', j === p.specs.length - 1 && 'border-b')} data-slot="blend-product-row" data-product={p.name} data-quality={s.quality}>
                  {j === 0 ? (
                    <>
                      <td className="w-72 min-w-40 px-2 py-1">
                        <span className="flex items-center">
                          <Swatch colour={productColour(colours, k)} />
                          <Box value={p.name} label={`Product ${k + 1}'s name`} numeric={false} onCommit={(w) => rename(p, w)} />
                        </span>
                      </td>
                      <td className="w-20 px-2 py-1" {...said(p, 'rank')}>
                        <Box value={p.rank} label={`${p.name} rank`} placeholder="1" onCommit={(w) => once(p, 'rank', w)} />
                      </td>
                      <td className="w-24 px-2 py-1" {...said(p, 'efficiency')}>
                        <Box value={p.efficiency} label={`${p.name} plant efficiency`} placeholder="100" onCommit={(w) => once(p, 'efficiency', w)} />
                      </td>
                      <td className="w-24 px-2 py-1" {...said(p, 'highest cut')}>
                        <Box value={p.highestCut} label={`${p.name} highest cut`} placeholder="no limit" onCommit={(w) => once(p, 'highest cut', w)} />
                      </td>
                      <td className="w-24 px-2 py-1" {...said(p, 'least tonnes')}>
                        <Box value={p.leastTonnes} label={`${p.name} least tonnes a month`} placeholder="none" onCommit={(w) => once(p, 'least tonnes', plainNumber(w))} />
                      </td>
                      <td className="w-24 px-2 py-1" {...said(p, 'most tonnes')}>
                        <Box value={p.mostTonnes} label={`${p.name} most tonnes a month`} placeholder="no limit" onCommit={(w) => once(p, 'most tonnes', plainNumber(w))} />
                      </td>
                    </>
                  ) : (
                    <td colSpan={6} />
                  )}
                  <td className="w-36 min-w-32 px-2 py-1">
                    {known.length ? (
                      <Select className="h-6 w-full" aria-label={`${p.name} quality, spec ${j + 1}`} value={s.quality} onChange={({ target: { value } }) => write((rows) => setCell(rows, s.row, 'quality', value))}>
                        <option value="">no spec</option>
                        {known.map((q) => (
                          <option key={q} value={q}>
                            {qualityWords(q)}
                          </option>
                        ))}
                      </Select>
                    ) : (
                      <Box value={s.quality} label={`${p.name} quality, spec ${j + 1}`} numeric={false} placeholder="ash" onCommit={(w) => write((rows) => setCell(rows, s.row, 'quality', w))} />
                    )}
                  </td>
                  <td className="w-24 px-2 py-1" {...numberCell('products', s.row, 'at least', t)}>
                    <Box value={s.least} label={`${p.name} ${s.quality} at least, spec ${j + 1}`} onCommit={(w) => write((rows) => setCell(rows, s.row, 'at least', w))} />
                  </td>
                  <td className="w-24 px-2 py-1" {...numberCell('products', s.row, 'at most', t)}>
                    <Box value={s.most} label={`${p.name} ${s.quality} at most, spec ${j + 1}`} onCommit={(w) => write((rows) => setCell(rows, s.row, 'at most', w))} />
                  </td>
                  <td className="w-full px-2 py-1 whitespace-nowrap">
                    {j === p.specs.length - 1 && (
                      <TextButton onClick={() => write((rows) => addSpec(rows, p, unused(p)))} title={`Another spec for ${p.name}`} data-slot="blend-add-spec" data-product={p.name}>
                        <Plus className="size-3" /> Spec
                      </TextButton>
                    )}
                    <TextButton tone="danger" className="ml-2" onClick={() => (p.specs.length === 1 ? withPrices(p, null, (rows) => rows.rows.filter((_, r) => r !== s.row)) : write((rows) => rows.rows.filter((_, r) => r !== s.row)))} title={p.specs.length === 1 ? `Takes ${p.name} out` : `Takes this spec off ${p.name}`} data-slot="blend-remove-spec">
                      <X className="size-3" />
                    </TextButton>
                  </td>
                </tr>
              )),
            )}
          </tbody>
        </table>
        <div className="p-2">
          <PanelButton row onClick={() => write((rows) => addProduct(rows, known[0] ?? 'ash').rows)} data-slot="blend-add-product">
            <Plus className="size-3" /> Product
          </PanelButton>
        </div>
      </BlendCard>
      <p className="max-w-[75ch] text-muted-foreground">
        {view.made_by === 'price' ? 'By price, rank only says whose least tonnes are made first. After that each month makes the most money it can.' : 'Rank says the order: 1 is made the most of first, then 2 from the coal left. Give two products the same rank to make the most of them together.'} The least is made before anything else, by rank or by price, while the pit has coal; any month it falls short is said. Highest cut is the highest density a product may be washed at; leave it blank for no limit. It doesn't apply to coal that bypasses the plant.
      </p>
      {blend?.plant &&
        (past ? (
          <p className="max-w-[75ch] text-warning" data-slot="blend-products-plant" data-used="no">
            {blend.plant.name} gives a yield and an ash alone, and {past.product} has a limit on {qualityIn(past.quality)}: with it, this is blended by perfect cuts, without the plant.
          </p>
        ) : (
          <p className="max-w-[75ch] text-muted-foreground" data-slot="blend-products-plant" data-used="yes">
            Efficiency isn't taken off here: {blend.plant.name}'s yields have its losses in them already.
          </p>
        ))}
      <p className="text-muted-foreground">
        <TextButton onClick={() => openItem('case', t.id)} title="Its rows in a tab of its own on the Tables side: a CSV in, a formula">
          <SquareArrowOutUpRight className="size-3" /> Open {t.name} on Tables
        </TextButton>
      </p>
    </div>
  );
}

function FeedSheet({ view, t, edit, blend, held }: { view: ScheduleSetupView; t: SetupTableView; edit: PathEdit; blend: BlendView | null; held: BlendHeld }) {
  const { summary } = useWorkspace();
  const w = wide(t, FEED_COLUMNS);
  const col = (name: string) => w.columns.findIndex((c) => alike(c.name, name));
  const get = (r: number, name: string) => (t.rows[r]?.[col(name)] ?? '').trim();
  const set = (r: number, name: string, value: string) => void edit.write(t, (rows) => setCell({ columns: w.columns, rows }, r, name, value), FEED_COLUMNS);
  const change = (r: number, name: string, to: (now: string) => string) => void edit.write(t, (rows) => changeCell({ columns: w.columns, rows }, r, name, to), FEED_COLUMNS);
  const procs = partOf(view, 'processes');
  const pc = procs?.columns.findIndex((c) => alike(c.name, 'process')) ?? -1;
  const processes = procs?.rows.map((r) => r[pc] ?? '').filter(Boolean) ?? [];
  const fields = view.table?.numbers.map((f) => f.name) ?? [];
  const wash = partOf(view, 'washability');
  const washPart = view.parts.find((p) => p.part === 'washability') ?? null;
  const qualities = [...new Set([...(wash ? washQualities(wash) : []), ...(blend?.qualities.map((q) => q.name) ?? [])])];
  const bottom = view.table?.levels.at(-1) ?? 'Seam';
  const sources = [...new Set((blend?.periods ?? []).flatMap((p) => p.coal.map((c) => c.source)))];
  const rows = t.rows.map((_, r) => r).filter((r) => t.rows[r].some((x) => x.trim()));
  // Tables that could be a washability: any with a density and a mass, not a scenario's own.
  const curves = (summary?.objects ?? []).filter((o) => o.kind === 'table' && !o.attributes.owner && o.attributes.schedule === undefined && (o.id === washPart?.id || /wash|float|curve/i.test(o.name)));
  const row = (label: string, slot: string, children: ReactNode, tip: string) => (
    <tr className="border-b border-border/60 last:border-b-0" data-slot="blend-feed-line" data-line={slot}>
      <td className="w-56 py-1.5 pr-3 pl-3 align-top font-medium">{label}</td>
      <td className="py-1.5 pr-3">
        <div className="flex max-w-xl flex-wrap items-center gap-2">{children}</div>
      </td>
      <td className="py-1.5 pr-3 align-top text-muted-foreground">{tip}</td>
    </tr>
  );
  const field = (r: number, name: string, none: string, label: string) => (
    <Select className="h-6 w-72" aria-label={label} value={get(r, name)} onChange={(e) => set(r, name, e.target.value)}>
      <option value="">{none}</option>
      {[...new Set([get(r, name), ...fields])].filter(Boolean).map((f) => (
        <option key={f} value={f}>
          {f}
        </option>
      ))}
    </Select>
  );
  if (!t.own_rows) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  return (
    <div className="flex flex-col gap-3">
      {rows.map((r) => {
        const level = get(r, 'source') || bottom;
        const seams = !level.includes(',') && rows.length === 1 ? sources : [];
        const ticks = seams.length ? bypassTicks(get(r, 'bypass'), level, seams) : null;
        const raw = new Map(pairsOf(get(r, 'raw')).map(([n, v]) => [n.toLowerCase(), v]));
        const stone = new Map(pairsOf(get(r, 'stone qualities')).map(([n, v]) => [n.toLowerCase(), v]));
        return (
          <BlendCard
            key={r}
            slot="blend-feed"
            title={get(r, 'process') || 'Coal dug by…'}
            small={
              <span>
                {view.name}'s own
                <TextButton tone="danger" className="ml-3" onClick={() => void edit.write(t, (all) => all.filter((_, k) => k !== r), FEED_COLUMNS)} title="Takes this process's coal out of the feed" data-slot="blend-feed-remove">
                  <X className="size-3" /> Take out
                </TextButton>
              </span>
            }
            flush
          >
            <table className="w-full text-xs">
              <tbody>
                {row(
                  'Coal dug by',
                  'process',
                  <Select className="h-6 w-72" aria-label="The process that digs the coal" value={get(r, 'process')} onChange={(e) => set(r, 'process', e.target.value)}>
                    <option value="">pick a process</option>
                    {[...new Set([get(r, 'process'), ...processes])].filter(Boolean).map((p) => (
                      <option key={p} value={p}>
                        {p}
                      </option>
                    ))}
                  </Select>,
                  'The process whose coal goes to the plant.',
                )}
                {row('Its tonnes', 'tonnes', field(r, 'tonnes', "the process's own field", 'The field of coal tonnes'), 'The coal fed, stone and all.')}
                {row('Stone in it', 'stone', field(r, 'stone', 'none', 'The field of stone tonnes'), 'Tonnes of loss and dilution mined with the coal: part of what is fed, not of the curve.')}
                {get(r, 'stone') && blend?.plant?.used && (
                  <tr className="border-b border-border/60" data-slot="blend-feed-plant">
                    <td />
                    <td colSpan={2} className="py-1.5 pr-3 text-muted-foreground">
                      Not put on again: {blend.plant.name}'s yields are of the ROM coal, stone and all.
                    </td>
                  </tr>
                )}
                {get(r, 'stone') &&
                  row(
                    "The stone's qualities",
                    'stone qualities',
                    qualities.length ? (
                      qualities.map((q) => (
                        <label key={q} className="inline-flex items-center gap-1 text-muted-foreground">
                          {qualityWords(q)}
                          <span className="w-16 text-foreground">
                            <Box value={stone.get(q.toLowerCase()) ?? ''} label={`The stone's ${q}`} onCommit={(v) => change(r, 'stone qualities', (now) => withPair(now, q, v))} />
                          </span>
                        </label>
                      ))
                    ) : (
                      <span className="w-72">
                        <Box value={get(r, 'stone qualities')} label="The stone's qualities" numeric={false} placeholder="ash: 78" onCommit={(v) => set(r, 'stone qualities', v)} />
                      </span>
                    ),
                    'It goes to rejects unless the coal can carry it.',
                  )}
                {row(
                  'Kept apart by',
                  'source',
                  <span className="w-72">
                    <Box value={get(r, 'source')} label="What the coal is kept apart by" numeric={false} placeholder={bottom} onCommit={(v) => set(r, 'source', v)} />
                  </span>,
                  `The levels or fields a source goes by, commas between: ${view.table?.levels.join(', ') ?? 'Seam'}.`,
                )}
                {hasPlant(view) &&
                  row(
                    'Washed together',
                    'feed group',
                    <>
                      <span>{get(r, 'feed group') || 'each on its own'}</span>
                      <PanelButton row onClick={() => showBlendSheet('plant')} data-slot="blend-feed-group-open">
                        Change on Plant
                      </PanelButton>
                    </>,
                    'What the plant puts through as one feed.',
                  )}
                {row(
                  'May bypass the plant',
                  'bypass',
                  ticks ? (
                    seams.map((s) => (
                      <Check key={s} checked={ticks.includes(s)} onChange={(on) => change(r, 'bypass', (now) => bypassWords(level, seams.filter((x) => (x === s ? on : (bypassTicks(now, level, seams) ?? ticks).includes(x))), seams))} label={`${s} may be sold as dug, at its raw qualities`} slot="blend-bypass">
                        <span>{s}</span>
                      </Check>
                    ))
                  ) : (
                    <span className="w-72">
                      <Box value={get(r, 'bypass')} label="Which coal may bypass the plant" numeric={false} placeholder={`no, yes, or ${bottom}: U, L`} onCommit={(v) => set(r, 'bypass', v)} />
                    </span>
                  ),
                  'Sold as dug, at its raw qualities.',
                )}
                {row(
                  "The reserves' own qualities",
                  'raw',
                  qualities.length ? (
                    qualities.map((q) => (
                      <label key={q} className="flex items-center gap-1 text-muted-foreground">
                        <span className="w-20 truncate">{qualityWords(q)}</span>
                        <Select className="h-6 w-64 text-foreground" aria-label={`The reserves' field of ${q}`} value={raw.get(q.toLowerCase()) ?? ''} onChange={(e) => {
                          const field = e.target.value;
                          change(r, 'raw', (now) => withPair(now, q, field));
                        }}>
                          <option value="">not checked</option>
                          {[...new Set([raw.get(q.toLowerCase()) ?? '', ...fields])].filter(Boolean).map((f) => (
                            <option key={f} value={f}>
                              {f}
                            </option>
                          ))}
                        </Select>
                      </label>
                    ))
                  ) : (
                    <span className="w-72">
                      <Box value={get(r, 'raw')} label="The reserves' own qualities" numeric={false} placeholder="ash: Scheduled\Coal\ash" onCommit={(v) => set(r, 'raw', v)} />
                    </span>
                  ),
                  'Only to check the curves against, on Result.',
                )}
                {row("The reserves' own clean coal", 'clean', field(r, 'clean', 'none', "The reserves' field of clean coal"), 'Only to compare with, on Result.')}
              </tbody>
            </table>
          </BlendCard>
        );
      })}
      <div className="flex flex-wrap items-center gap-2">
        <PanelButton row onClick={() => void edit.write(t, (all) => [...all.filter((x) => x.some((c) => c.trim())), w.columns.map((c) => (alike(c.name, 'process') ? (processes.find((p) => !rows.some((r) => alike(get(r, 'process'), p)) && /coal/i.test(p)) ?? processes[0] ?? '') : ''))], FEED_COLUMNS)} title="Another process whose coal goes to the plant" data-slot="blend-feed-add">
          <Plus className="size-3" /> Another process
        </PanelButton>
      </div>
      <BlendCard slot="blend-feed-washability" title="Washability" small="shared by every scenario that reads it">
        <div className="flex flex-wrap items-center gap-2">
          <Select className="h-6 w-72" aria-label="The washability table" value={washPart?.id ?? ''} onChange={(e) => void edit.run('schedule.set', { schedule: view.id, parts: { washability: e.target.value || null } })}>
            <option value="">none: only blocks with fractions of their own</option>
            {[...curves.map((o) => ({ id: o.id, name: o.name })), ...(washPart?.id && !washPart.gone && !curves.some((o) => o.id === washPart.id) ? [{ id: washPart.id, name: washPart.name ?? '' }] : [])].map((o) => (
              <option key={o.id} value={o.id}>
                {o.name}
              </option>
            ))}
          </Select>
          {washPart?.id && !washPart.gone ? (
            <PanelButton onClick={() => focusInput('washability', washPart.id as string, view.id)} data-slot="blend-open-washability">
              Open
            </PanelButton>
          ) : (
            <PanelButton onClick={() => void edit.run('schedule.make_part', { schedule: view.id, part: 'washability' })} title="An empty table for any scenario to share, picked as this one's" data-slot="blend-make-washability">
              Make one
            </PanelButton>
          )}
          <CsvButton onRead={readPart(held, view.id, 'washability')} slot="blend-read-washability" title={WASH_TIP}>
            Read a CSV…
          </CsvButton>
        </div>
      </BlendCard>
    </div>
  );
}

// ---- Washability -----------------------------------------------------------------------------------------------------

/** The shared Washability input's page: a curve at a time, its masses and qualities edited in place, the floats' yield
 * and first quality cumulated down it, and what it adds up to. */
export function WashabilityPage({ view, t, edit, held, ribbonSlot, onOpen }: { view: ScheduleSetupView; t: SetupTableView | null; edit: PathEdit; held: BlendHeld; ribbonSlot: HTMLElement | null; onOpen: () => void }) {
  const curves = useMemo(() => (t ? curvesOf(t) : []), [t]);
  const qualities = t ? washQualities(t) : [];
  const [picked, setPicked] = useState<string | null>(null);
  const curve = curves.find((c) => c.name === picked) ?? curves[0] ?? null;
  const set = (row: number, column: string, value: string) => t && void edit.write(t, (rows) => setCell({ columns: t.columns, rows }, row, column, value));
  const names = [...new Set(curves.map((c) => c.name))];
  const good = curve && !curve.open && Math.abs(curve.sum - 100) <= 0.5;
  return (
    <>
      {ribbonSlot &&
        createPortal(
          <RibbonGroup name="Washability" slot="washability-group">
            <RibbonRow>
              <CsvButton ribbon onRead={readPart(held, view.id, 'washability')} slot="washability-read" title={`${WASH_TIP}. Made a table of its own, and ${view.name} reads it in place of this one`}>
                Read a CSV…
              </CsvButton>
              <RibbonButton icon={<SquareArrowOutUpRight />} onClick={onOpen} title="The table on the Tables side: its rows, its densities, a curve added" slot="input-open">
                Open on Tables
              </RibbonButton>
              <RibbonButton icon={<ArrowLeft />} onClick={() => focusPart(view.id, 'blend')} title={`${view.name}'s blend`} slot="washability-back">
                Back to Blend
              </RibbonButton>
            </RibbonRow>
          </RibbonGroup>,
          ribbonSlot,
        )}
      {!t ? (
        <p className="text-muted-foreground">{view.name} doesn't read this one: Open on Tables shows its rows.</p>
      ) : !curve ? (
        <p className="text-muted-foreground" data-slot="washability-empty">
          No curves yet: Read a CSV, or type them on Tables. {WASH_TIP}.
        </p>
      ) : (
        <div className="flex flex-col gap-2" data-slot="washability" data-curves={curves.length} data-curve={curve.name}>
          {names.length <= 8 ? (
            <div data-slot="washability-curves">
              <Choice value={curve.name} options={names} onChange={setPicked} label="The coal a curve is for" />
            </div>
          ) : (
            <Select className="h-7 w-72" aria-label="The coal a curve is for" value={curve.name} onChange={(e) => setPicked(e.target.value)}>
              {names.map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </Select>
          )}
          <BlendCard slot="washability-curve" title={curve.name} small={curve.isDefault ? 'read by any coal without its own' : 'read for this coal'} flush>
            <table className="w-full text-xs">
              <thead>
                <tr className="border-b border-border">
                  <th className={TH}>Density</th>
                  <th className={THN}>Mass, %</th>
                  {qualities.map((q) => (
                    <th key={q} className={THN}>
                      {qualityWords(q)}
                    </th>
                  ))}
                  <th className={THN}>Floats yield, %</th>
                  {qualities[0] && <th className={THN}>Floats {qualityIn(qualities[0])}</th>}
                </tr>
              </thead>
              <tbody>
                {curve.rows.map((r) => (
                  <tr key={r.row} className="border-b border-border/60" data-slot="washability-row">
                    <td className={TD}>{r.band}</td>
                    <td className="w-24 px-2 py-1">{t.own_rows ? <Box value={(t.rows[r.row]?.[t.columns.findIndex((c) => alike(c.name, 'mass'))] ?? '').trim()} label={`${curve.name}, ${r.band}, mass`} onCommit={(w) => set(r.row, 'mass', w)} /> : r.mass}</td>
                    {qualities.map((q, k) => (
                      <td key={q} className="w-24 px-2 py-1">
                        {t.own_rows ? <Box value={r.values[k]} label={`${curve.name}, ${r.band}, ${q}`} onCommit={(w) => set(r.row, q, w)} /> : r.values[k]}
                      </td>
                    ))}
                    <td className={TDN}>{r.cumMass.toFixed(1)}</td>
                    {qualities[0] && <td className={TDN}>{r.cumFirst === null ? '–' : r.cumFirst.toFixed(2)}</td>}
                  </tr>
                ))}
              </tbody>
            </table>
          </BlendCard>
          <div data-slot="washability-sum" data-ok={good ? 'yes' : 'no'}>
            {curve.open ? <Pill tone="hold">It has no sinks: its last row has a density. Add one with none, on Tables.</Pill> : good ? <Pill tone="ok">Adds up to 100 %</Pill> : <Pill tone="hold">Adds up to {curve.sum.toFixed(1)} %, not 100: a blend is refused until it does.</Pill>}
          </div>
        </div>
      )}
    </>
  );
}
