/**
 * What the Blend page says in money (decision 0135, "Product pricing plan" PC2; as pictured on its prototype, 27
 * December): on Result what the plan is worth, what each step down from the perfect cut costs and what price changed
 * against rank; and the Prices sheet, a product a row and a date a column, with what washing costs. Its sums, and the
 * Prices table's rows, are `priceSums.ts`.
 */
import { Plus, SquareArrowOutUpRight, X } from 'lucide-react';
import { type ReactNode, useMemo, useState } from 'react';
import { type BlendView, type ScheduleSetupView, scheduleSetup } from '@/bridge';
import { PanelButton, refused, Select, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { showBlendSheet } from '@/workspace/blendSheet';
import { openItem } from '@/workspace/tablesSide';
import { saidCell } from './caseSums';
import { BlendCard, Box, partOf, PLANT_COLUMNS, PRICE_COLUMNS, PRODUCT_COLUMNS, rowsFor, Swatch, TD, TDN, TH, THN, useColours, wide } from './blendKit';
import { alike, answersOf, type BlendColours, leadView, plantOf, productColour, productsOf, qualityWords, type Rows, setPlant, sumOf, washQualities } from './blendSums';
import { changedRows, dateTyped, fromWords, millions, movesOf, plainNumber, priceCell, priceDates, type PriceSheet, pricesFor, pricesOf, removeDate, renamePrices, setMove, setPrice, soldAt, unpriced, unpricedWords, worthLead, worthSum } from './priceSums';
import type { BlendHeld } from './ScheduleBlend';
import { TryPrice } from './BlendTry';
import type { PathEdit } from './SchedulePath';

// ---- The Prices table, read and written ------------------------------------------------------------------------------

export interface Prices {
  /** False where its rows come from a run, or with a table picked from another tab's. */
  editable: boolean;
  sheets: PriceSheet[];
  write: (next: (t: Rows) => string[][]) => void;
}
/** A scenario's prices, its table made with the first one typed, one undo with it. */
export function pricesHeld(view: ScheduleSetupView, held: BlendHeld, edit: PathEdit): Prices {
  const t = partOf(view, 'prices');
  return {
    editable: !t || t.own_rows,
    sheets: t ? pricesOf(wide(t, PRICE_COLUMNS)) : [],
    write: (next) =>
      void (t
        ? edit.write(t, (rows) => next({ columns: wide(t, PRICE_COLUMNS).columns, rows }), PRICE_COLUMNS)
        : held.asOne(async (run) => {
            // Looked for again: the box before may have made it while this one waited its turn.
            if (!partOf(await scheduleSetup(view.id), 'prices')) await run('schedule.make_part', { schedule: view.id, part: 'prices' });
            const fresh = partOf(await scheduleSetup(view.id), 'prices');
            if (!fresh) throw new Error('No Prices table was made');
            await run('table.set_rows', rowsFor(fresh, PRICE_COLUMNS, next));
            return `${view.name}'s prices written`;
          })),
  };
}

/** The scenario waits for prices to be made by them: which products have none, and what's shown meanwhile. */
export function Unpriced({ names, blend, byItself, open }: { names: readonly string[]; blend: BlendView | null; byItself: boolean; open: boolean }) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-unpriced" data-products={names.join()}>
      <span className="min-w-60 flex-1">{unpricedWords(names, blend?.state.blended ? (blend.by_price ? 'price' : 'rank') : null, byItself)}</span>
      {open && (
        <PanelButton onClick={() => showBlendSheet('prices')} data-slot="blend-type-prices">
          Type the prices
        </PanelButton>
      )}
    </div>
  );
}

// ---- On Result -------------------------------------------------------------------------------------------------------

export function WorthLead({ blend }: { blend: BlendView }) {
  const said = useMemo(() => worthLead(blend), [blend]);
  if (!said) return null;
  return (
    <p className="max-w-[78ch] text-base" data-slot="blend-worth-lead" data-kept={said.rank ? 'rank' : blend.by_price ? 'price' : ''}>
      {said.rank ? <b>{said.before}</b> : said.before} {said.rank ? said.worth : <b>{said.worth}</b>}
      {said.against && (
        <>
          , {said.more ? <b>{said.against}</b> : said.against}
        </>
      )}
      .{said.after && ` ${said.after}`}
    </p>
  );
}

/** The whole run's money: from the most the coal allows down to the plan, then what it sells for, washes at and is worth. */
function WorthCard({ blend }: { blend: BlendView }) {
  const s = useMemo(() => worthSum(blend), [blend]);
  if (!s) return null;
  const top = Math.max(1, ...s.steps.map((x) => x.worth));
  const figures: [string, string, string][] = [
    ['sells', 'Products sell for', millions(s.sells)],
    ['washing', 'Washing costs', millions(s.washing)],
    ['worth', 'Worth', millions(s.worth)],
    ['tonne', s.per, s.tonne === null ? '–' : `${s.tonne < 0 ? '−' : ''}$${Math.abs(s.tonne).toFixed(2)}`],
  ];
  return (
    <BlendCard slot="blend-worth-card" title="What it's worth" small="the whole run, products less washing">
      <div className="grid grid-cols-[6.25rem_minmax(0,1fr)_5rem] items-center gap-x-2 gap-y-0.5 pb-3" data-slot="blend-worth-steps">
        {s.steps.map((x, n) => (
          <div key={x.key} className="contents" data-slot="blend-worth-step" data-step={x.key} data-worth={x.worth}>
            {x.cost && <span className="col-start-2 col-end-4 text-muted-foreground">{x.cost}</span>}
            <span>{x.words}</span>
            <i className={cn('block h-3 min-w-px rounded-sm', n === s.steps.length - 1 ? 'bg-foreground/70' : 'bg-muted-foreground/40')} style={{ width: `${Math.max(0, (100 * x.worth) / top)}%` }} />
            <span className="text-right tabular-nums">{millions(x.worth)}</span>
          </div>
        ))}
      </div>
      <div className="flex flex-wrap gap-x-6 gap-y-2 border-t border-border pt-2.5">
        {figures.map(([key, words, value]) => (
          <div key={key} data-slot="blend-worth-figure" data-figure={key}>
            <div className="text-muted-foreground">{words}</div>
            <div className="text-sm font-semibold tabular-nums">{value}</div>
          </div>
        ))}
      </div>
    </BlendCard>
  );
}

/** The plan by rank beside the same by price. */
function ChangedCard({ blend, colours }: { blend: BlendView; colours: BlendColours }) {
  const rows = useMemo(() => changedRows(blend), [blend]);
  if (!rows.length) return null;
  return (
    <BlendCard slot="blend-price-changed" title="What price changed" small={blend.plan_by_price ? 'the whole run' : 'nothing: the plan by rank was worth more and is kept'} flush>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-border">
            {['', 'By rank', 'By price', 'Change'].map((h) => (
              <th key={h} className={h ? THN : TH}>
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={`${r.product ?? ''}:${r.what}`} className={r.what === 'Worth' && r.product === null ? 'border-t border-foreground/40 font-semibold' : 'border-b border-border/60 last:border-b-0'} data-slot="blend-changed-row" data-what={r.what} data-change={r.change}>
              <td className={TD}>
                {r.product !== null && <Swatch colour={productColour(colours, r.product)} />}
                {r.what}
              </td>
              <td className={TDN}>{r.rank}</td>
              <td className={TDN}>{r.price}</td>
              <td className={TDN}>{r.change}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </BlendCard>
  );
}

export function WorthCards({ blend, colours }: { blend: BlendView; colours: BlendColours }) {
  if (!blend.valued) return null;
  return (
    <div className="grid items-start gap-3" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(min(100%, 24rem), 1fr))' }}>
      <WorthCard blend={blend} />
      <ChangedCard blend={blend} colours={colours} />
    </div>
  );
}

// ---- The Prices sheet ------------------------------------------------------------------------------------------------

/** A box of dollars: what's typed with a $ or a comma is kept as the number. */
const Money = ({ value, label, placeholder, onCommit }: { value: string; label: string; placeholder?: string; onCommit: (w: string) => void }) => (
  <span className="flex w-24 items-center gap-1">
    <span className="text-muted-foreground">$</span>
    <Box value={value} label={label} placeholder={placeholder} onCommit={(w) => onCommit(plainNumber(w))} />
  </span>
);

/** `csv` reads a CSV as the prices: the button that does, made by the page. */
export function PricesSheet({ view, blend, held, edit, csv }: { view: ScheduleSetupView; blend: BlendView | null; held: BlendHeld; edit: PathEdit; csv: ReactNode }) {
  const [root, colours] = useColours();
  // Dates put on with nothing typed under them yet.
  const [more, setMore] = useState<string[]>([]);
  const [adding, setAdding] = useState(false);
  const t = partOf(view, 'prices');
  const { sheets, editable, write } = pricesHeld(view, held, edit);
  const products = useMemo(() => {
    const p = partOf(view, 'products');
    return p ? productsOf(wide(p, PRODUCT_COLUMNS)).map((x) => x.name) : [];
  }, [view]);
  const wash = partOf(view, 'washability');
  const plantTable = partOf(view, 'plant');
  const cost = plantTable ? plantOf(wide(plantTable, PLANT_COLUMNS)).cost : '';
  if (!editable && t) return <p className="text-muted-foreground">{t.name}'s rows come from its run: edit them in its own tab.</p>;
  const none = !sheets.length;
  const dates = [...new Set([...priceDates(sheets), ...more])].sort();
  const known = [...new Set([...(wash ? washQualities(wash) : []), ...(blend?.qualities.map((q) => q.name) ?? []), ...sheets.flatMap((p) => p.from.flatMap((f) => f.moves.map((m) => m.quality)))].filter(Boolean))];
  const strays = sheets.filter((p) => !products.some((n) => alike(n, p.product)));
  // What each sold for on average, by the answer that counts; nothing while the blend is behind the prices.
  const sold = blend?.valued && blend.state.changed === null ? leadView(blend) : null;
  const sum = sold && sumOf(sold, null);
  const average = (name: string) => {
    const k = sold?.products.findIndex((p) => alike(p.name, name)) ?? -1;
    const m = k < 0 ? null : sum?.made[k];
    const counts = m && sold && answersOf(sold).at(-1) === 'plan' ? m.plan : m;
    return counts && counts.tonnes > 0.5 ? soldAt(counts.value, counts.tonnes, movesOf(pricesFor(sheets, name)).moves.length ? { name: '', value: null } : null).replace(' a tonne', '') : '–';
  };
  const addDate = (w: string) => {
    if (!w) return;
    const date = dateTyped(w);
    if (!date) return edit.say(refused(`${w} isn't a date: type a month, like Jan 2028`));
    if (dates.includes(date)) return edit.say(refused(`There are prices from ${fromWords(date)} already`));
    setMore([...more, date]);
  };
  const takeOut = (date: string) => {
    setMore(more.filter((d) => d !== date));
    if (priceDates(sheets).includes(date)) write((rows) => removeDate(rows, date));
  };
  const lead = blend && sold ? worthLead(sold) : null;
  return (
    <div ref={root} className="flex flex-col gap-3" data-slot="blend-prices-sheet" data-priced={products.length - unpriced(sheets, products).length} data-dates={dates.join()}>
      {view.made_by === 'rank' && !none && (
        <div className="flex flex-wrap items-center gap-3 rounded-md border border-border px-3 py-2" data-slot="blend-prices-by-rank">
          <span className="min-w-60 flex-1">Products are made by rank, so these prices only say what the plan is worth.</span>
          <PanelButton onClick={() => void edit.run('schedule.set', { schedule: view.id, made_by: 'price' })} data-slot="blend-make-by-price">
            Make them by price
          </PanelButton>
        </div>
      )}
      {none && (
        <div className="flex flex-wrap items-center gap-3 rounded-md border border-border px-3 py-2" data-slot="blend-no-prices">
          <span className="min-w-60 flex-1">Nothing has a price yet. Type one for each product, or read a CSV.</span>
          {csv}
        </div>
      )}
      {strays.length > 0 && (
        <div className="flex flex-wrap items-center gap-3 rounded-md bg-warning/15 px-3 py-2 text-warning" data-slot="blend-stray-prices">
          <span className="min-w-60 flex-1">No product is called this now. Take its prices out, or name a product for them.</span>
          {strays.map((p) => (
            <PanelButton key={p.product} row onClick={() => write((rows) => renamePrices(rows, p.product, null))} data-slot="blend-remove-prices">
              <X className="size-3" /> {p.product || 'a row with no product'}
            </PanelButton>
          ))}
        </div>
      )}
      <BlendCard slot="blend-prices" title="Prices" small={`${view.name}'s own, copied with it. Net $ a product tonne, after rail, port and royalties`} flush>
        <table className="w-full text-xs">
          <thead>
            <tr className="border-b border-border">
              <th className={TH} />
              <th className={TH}>From the start</th>
              {dates.map((d) => (
                <th key={d} className={TH} data-slot="blend-price-date" data-date={d}>
                  From {fromWords(d)}
                  <TextButton tone="danger" className="ml-1.5 align-middle" onClick={() => takeOut(d)} title="Take this date out" data-slot="blend-remove-date">
                    <X className="size-3" />
                  </TextButton>
                </th>
              ))}
              <th className={TH}>
                {adding ? (
                  <span className="block w-24" onBlur={() => setAdding(false)}>
                    <Box value="" label="A date prices change from" numeric={false} placeholder="Jan 2028" onCommit={addDate} />
                  </span>
                ) : (
                  <PanelButton row onClick={() => setAdding(true)} title="Prices from another date on" data-slot="blend-add-date">
                    <Plus className="size-3" /> Date
                  </PanelButton>
                )}
              </th>
              <th className={TH}>Moves with</th>
              <th className={TH}>Base</th>
              <th className={TH}>$ off for each 1 over</th>
              <th className={THN}>Sold for, on average</th>
            </tr>
          </thead>
          <tbody>
            {products.map((name, k) => {
              const p = pricesFor(sheets, name);
              const { moves, differ } = movesOf(p);
              const lines = moves.length && !differ ? moves : [{ quality: '', base: '', off: '' }];
              const priceBox = (from: string) => {
                const { price, carried } = priceCell(p, from);
                return <Money value={price} label={`${name} price ${from ? `from ${fromWords(from)}` : 'from the start'}`} placeholder={carried} onCommit={(w) => write((rows) => setPrice(rows, name, from, w))} />;
              };
              return lines.map((m, n) => (
                <tr key={`${name}:${n}`} className={cn('border-border/60', n === lines.length - 1 && 'border-b')} data-slot="blend-price-row" data-product={name} data-quality={m.quality} data-base={m.base} data-off={m.off}>
                  <td className={TD}>
                    {n === 0 && (
                      <>
                        <Swatch colour={productColour(colours, k)} />
                        {name}
                      </>
                    )}
                  </td>
                  {['', ...dates].map((from) => (
                    <td key={from} className="px-2 py-1" {...(n === 0 ? saidCell('prices', t ?? null, 'price', { product: name, from }) : {})}>
                      {n === 0 && priceBox(from)}
                    </td>
                  ))}
                  <td />
                  {differ ? (
                    <td colSpan={3} className="px-2 py-1 text-muted-foreground" data-slot="blend-moves-differ">
                      Otherwise from each date: change it on Tables.
                    </td>
                  ) : (
                    <>
                      <td className="w-32 px-2 py-1">
                        {known.length ? (
                          <Select className="h-6 w-full" aria-label={`The quality ${name}'s price moves with${n ? `, ${n + 1}` : ''}`} value={known.find((q) => alike(q, m.quality)) ?? ''} onChange={({ target: { value } }) => write((rows) => setMove(rows, name, n, { quality: value }))}>
                            <option value="">none</option>
                            {known.map((q) => (
                              <option key={q} value={q}>
                                {qualityWords(q)}
                              </option>
                            ))}
                          </Select>
                        ) : (
                          <Box value={m.quality} label={`The quality ${name}'s price moves with`} numeric={false} placeholder="none" onCommit={(w) => write((rows) => setMove(rows, name, n, { quality: w }))} />
                        )}
                      </td>
                      <td className="w-24 px-2 py-1" {...(m.quality ? saidCell('prices', t ?? null, 'base', { product: name, quality: m.quality }) : {})}>{m.quality && <Box value={m.base} label={`${name} base ${m.quality}`} placeholder="–" onCommit={(w) => write((rows) => setMove(rows, name, n, { base: plainNumber(w) }))} />}</td>
                      <td className="w-32 px-2 py-1" {...(m.quality ? saidCell('prices', t ?? null, 'off per 1', { product: name, quality: m.quality }) : {})}>{m.quality && <Money value={m.off} label={`${name} $ off for each 1 ${m.quality} over`} placeholder="–" onCommit={(w) => write((rows) => setMove(rows, name, n, { off: plainNumber(w) }))} />}</td>
                    </>
                  )}
                  <td className={TDN} data-slot={n === 0 ? 'blend-sold-for' : undefined}>
                    {n === 0 && average(name)}
                  </td>
                </tr>
              ));
            })}
          </tbody>
        </table>
      </BlendCard>
      <p className="max-w-[75ch] text-muted-foreground">
        A blank date carries the price before it on. The price as a {blend?.state.by === 'year' || blend?.state.by === 'quarter' ? blend.state.by : 'month'} starts holds for all of it, for what is made in it. A quality moves a price both ways: under its base, a tonne sells for more.
      </p>
      <BlendCard slot="blend-washing" title="Washing">
        {plantTable?.own_rows ? (
          <div className="flex flex-wrap items-center gap-3">
            <span className="font-medium">Cost a ROM tonne</span>
            <Money value={cost} label="What washing a ROM tonne costs, $" placeholder="0" onCommit={(w) => void edit.write(plantTable, (rows) => setPlant({ columns: wide(plantTable, PLANT_COLUMNS).columns, rows }, { cost: plainNumber(w) }), PLANT_COLUMNS)} />
            <span className="min-w-60 flex-1 text-muted-foreground">The same box as on Plant. By price, coal that makes less than this is left unwashed and named, unless a contract needs it.</span>
          </div>
        ) : (
          <p className="text-muted-foreground">{plantTable ? `${plantTable.name}'s rows come from its run: its wash cost is edited in its own tab.` : `${view.name} has no plant, so washing is taken to cost nothing. Its cost goes on Plant.`}</p>
        )}
      </BlendCard>
      {!none && <TryPrice view={view} blend={blend} products={products} sheets={sheets} colours={colours} />}
      <div className="flex flex-wrap items-center gap-3">
        {lead && (
          <span data-slot="blend-prices-worth">
            <span className="text-muted-foreground">With these prices:</span> <b>{lead.worth}</b>
            {lead.against && <span className="text-muted-foreground">, {lead.against}</span>}
            {lead.rank && <span className="text-muted-foreground">, by rank, as that's worth more</span>}
          </span>
        )}
        {lead && (
          <PanelButton onClick={() => showBlendSheet('result')} data-slot="blend-see-result">
            See the result
          </PanelButton>
        )}
        {!none && csv}
        {t && (
          <TextButton onClick={() => openItem('case', t.id)} title="Its rows in a tab of its own on the Tables side">
            <SquareArrowOutUpRight className="size-3" /> Open {t.name} on Tables
          </TextButton>
        )}
      </div>
    </div>
  );
}
