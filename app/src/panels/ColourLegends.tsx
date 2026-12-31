import { ChevronDown, ChevronRight, Eye, EyeOff, X } from 'lucide-react';
import { type PointerEvent, useEffect, useRef, useState, useSyncExternalStore } from 'react';
import type { ColourRamp, DateStep, FieldLegend, LegendRow, LegendView, SolidColours } from '@/bridge';
import { Check, Choice, IconButton, refused, type Said, SaidLine, Select, TextButton, TextInput, warning } from '@/design-system/kit';
import { cn } from 'cn';
import { css } from '@/viewport/ramp';
import { rowsBefore } from '@/workspace/useSolidColours';
import { useWorkspace } from '@/workspace/context';
import { dateInWords, onDate } from '@/workspace/scheduleDate';
import { byWords } from './ColourBy';
import { amountsOf, bandAt, byBlock, canRecolour, cutsText, dateOf, dragged, hexOf, legendFor, letGo, linesAt, readCuts, readDate, rgbOf, rowWords, solidsOn, targetOf, whoOf, withCuts, withFirstColours, withHidden, withRowColour } from './colourSums';
import { fmt } from './format';

/** Rows a legend draws; a field of more words (every block its own name) says how many it leaves out. */
const MOST_ROWS = 200;
const RAMPS: Record<ColourRamp, string> = { spectral: 'Spectral', batlow: 'Batlow', turbo: 'Rainbow', terrain: 'Terrain' };
const STEPS: readonly DateStep[] = ['month', 'quarter', 'half_year', 'year'];
const STEP_WORDS: Record<DateStep, string> = { month: 'Month', quarter: 'Quarter', half_year: 'Half', year: 'Year' };

/**
 * The legends of what the solids are coloured by (decision 0140), one a field: over the view on Design, and on the
 * Schedule side's pit while it shows a planner's colours. A field's rows light, pick and hide their solids.
 */
export function ColourLegends() {
  const { colouring } = useWorkspace();
  const { now } = colouring;
  if (!now) return null;
  const before = rowsBefore(now);
  const coloured = now.legends.some((l) => l.kind !== 'own');
  return (
    <>
      {now.said.length > 0 && (
        <div className="shrink-0 rounded-md border bg-card/90 p-2 text-xs shadow-md backdrop-blur-sm" data-slot="colour-said">
          {now.said.map((said) => (
            <SaidLine key={said} said={warning(said)} />
          ))}
        </div>
      )}
      {now.legends.map((l, k) => (l.kind !== 'own' || coloured || l.rows.some((r) => r.hidden) ? <Legend key={l.field} now={now} view={l} first={before[k]} /> : null))}
    </>
  );
}

function Legend({ now, view, first }: { now: SolidColours; view: LegendView; first: number }) {
  const { colouring, summary, setSelection, selection } = useWorkspace();
  const [setting, setSetting] = useState(false);
  const [folded, setFolded] = useState(false);
  const [cuts, setCuts] = useState<number[] | null>(null);
  const { held } = colouring;
  const rules = held.rules ?? [];
  const lines = view.rules.map((k) => rules[k]).filter((r) => !!r);
  const own = view.kind === 'own';
  const layerName = (id: string) => summary?.layers.find((l) => l.id === id)?.name ?? 'a layer';
  const who = whoOf(lines.map(targetOf), layerName);
  const from = [...new Set(lines.map((r) => byWords(r.by, summary)).map((w) => (w.what === view.field ? w.from : `${w.what}, ${w.from}`)))].join('; ');
  const amounts = amountsOf(view);
  const date = dateOf(rules, view.rules);
  // No value is counted where any has none, and left out where all have one.
  const all = view.rows.filter((r) => r.key !== 'no_value' || r.solids > 0 || r.hidden);
  const rows = all.slice(0, MOST_ROWS);
  const hiddenHere = view.rows.filter((r) => r.hidden).length;
  const legend = legendFor(held, view.field);
  // Tiles drawn faded stay so if the legend goes while a row is lit.
  useEffect(() => () => colouring.light(null), []);
  const pick = (row: LegendRow, add: boolean) => {
    const ids = solidsOn(now.ids, now.row, first + view.rows.indexOf(row));
    setSelection(add ? [...selection, ...ids] : ids);
  };
  return (
    <div className="shrink-0 rounded-md border bg-card/90 p-2 text-xs shadow-md backdrop-blur-sm" data-slot="colour-legend" data-field={view.field} data-kind={view.kind} data-solids={view.rows.reduce((n, r) => n + (r.key === 'no_value' ? 0 : r.solids), 0)} data-by-block={view.by_block === null ? '' : view.by_block ? 'yes' : 'no'}>
      <div className="flex items-center gap-1">
        <button type="button" className="flex min-w-0 flex-1 items-center gap-0.5 text-left font-medium" aria-expanded={!folded} onClick={() => setFolded(!folded)} title={own ? "The solids in their layer's colour" : `${who} by ${view.field}: ${from}`}>
          {folded ? <ChevronRight className="size-3 shrink-0" /> : <ChevronDown className="size-3 shrink-0" />}
          <span className="truncate">{own ? "In their layer's colour" : `${who} by ${view.field}`}</span>
        </button>
        {!own && (
          <TextButton lit={setting} onClick={() => (setSetting(!setting), setFolded(false))} data-slot="colour-legend-set">
            Edit
          </TextButton>
        )}
        {!own && (
          <IconButton label={`Stop colouring by ${view.field}: the layers' colours again`} className="size-5" onClick={() => void colouring.setRules(letGo(rules, view.rules))} data-slot="colour-legend-stop">
            <X />
          </IconButton>
        )}
      </div>
      {!folded && (
        <>
          {!own && (
            <div className="truncate text-muted-foreground" title={from}>
              {from}
              {view.unit && ` · ${view.unit}`}
            </div>
          )}
          {date !== null && <AtDate date={date} onDate={(d) => void colouring.setRules(linesAt(rules, view.rules, d))} />}
          {view.chart && view.cuts.length > 0 && <CutChart view={view} cuts={cuts ?? view.cuts} onDrag={setCuts} onDone={(c) => (setCuts(null), void colouring.setLegend(withCuts(legend, c)))} />}
          {setting && <Settings view={view} legend={legend} />}
          {view.by_block !== null && (
            <div className="mt-1">
              <Check checked={view.by_block} onChange={(b) => void colouring.setRules(byBlock(rules, view.rules, b))} label="Added up by block" title="Each solid takes its block's value, the field added up over the block's seams and benches, not its own" slot="colour-by-block">
                Added up by block
              </Check>
            </div>
          )}
          <div className="mt-1 max-h-72 overflow-y-auto" onMouseLeave={() => colouring.light(null)}>
            <div className="flex justify-end gap-2 pr-6 text-xs text-muted-foreground">
              <span>Solids</span>
              <span className="w-16 text-right">{amounts.unit}</span>
            </div>
            {rows.map((r) => (
              <div key={JSON.stringify(r.key)} className={cn('flex items-center gap-1.5 rounded-sm hover:bg-accent/60', (r.hidden || r.solids === 0) && 'text-muted-foreground')} onMouseEnter={() => colouring.light(r.hidden || r.solids === 0 ? null : first + view.rows.indexOf(r))} data-slot="colour-row" data-row={r.label} data-solids={r.solids} data-hidden={r.hidden ? 'yes' : 'no'} data-colour={r.colour ? hexOf(r.colour) : ''}>
                <Swatch row={r} onColour={canRecolour(view, r) ? (hex) => void colouring.setLegend(withRowColour(legend, view, r, rgbOf(hex))) : null} />
                <button type="button" className={cn('min-w-0 flex-1 truncate py-px text-left hover:underline', r.hidden && 'line-through')} title={`Pick ${rowWords(view, r)}'s solids; Ctrl adds them`} disabled={r.hidden || r.solids === 0} onClick={(e) => pick(r, e.ctrlKey)}>
                  {rowWords(view, r)}
                </button>
                <span className="tabular-nums">{fmt(r.solids)}</span>
                <span className="w-16 text-right tabular-nums">{amounts.of(r)}</span>
                <IconButton label={r.hidden ? `Show ${rowWords(view, r)}` : `Hide ${rowWords(view, r)}`} className="size-4 [&_svg]:size-3" onClick={() => (colouring.light(null), void colouring.setHidden(withHidden(held.hidden ?? [], view.field, r.key, !r.hidden)))} data-slot="colour-row-hide">
                  {r.hidden ? <EyeOff /> : <Eye />}
                </IconButton>
              </div>
            ))}
            {all.length > rows.length && <div className="text-muted-foreground">and {fmt(all.length - rows.length)} more</div>}
          </div>
          {hiddenHere > 0 && (
            <TextButton tone="primary" onClick={() => void colouring.setHidden((held.hidden ?? []).filter((h) => h.field.toLowerCase() !== view.field.toLowerCase()))} data-slot="colour-show-all">
              Show all ({hiddenHere} hidden)
            </TextButton>
          )}
        </>
      )}
    </div>
  );
}

/** The date a legend's values are at: typed, or the one Play is on. It stays as it is while the run plays. */
function AtDate({ date, onDate: set }: { date: string; onDate: (date: string) => void }) {
  const [text, setText] = useState(date);
  const [said, setSaid] = useState<Said | null>(null);
  const played = useSyncExternalStore(onDate, dateInWords);
  useEffect(() => (setText(date), setSaid(null)), [date]);
  const keep = () => {
    const read = readDate(text);
    if ('why' in read) return setSaid(refused(read.why));
    setSaid(null);
    setText(read.date);
    if (read.date !== date) set(read.date);
  };
  return (
    <div className="mt-1 flex flex-col gap-1">
      <div className="flex items-center gap-1.5">
        <span className="shrink-0 text-muted-foreground">At</span>
        <TextInput size="sm" className="min-w-0 flex-1" value={text} onChange={setText} placeholder="before anything is dug" label="The date it's left at, as 2027-03-31 for the end of that day or 2027-03-31 14:30; blank, before anything is dug" data-slot="colour-date" onBlur={keep} onKeyDown={(e) => e.key === 'Enter' && keep()} />
        {played && played !== date && (
          <TextButton className="whitespace-nowrap" onClick={() => set(played)} title={`At ${played}, where Play is now`} data-slot="colour-date-play">
            Play's date
          </TextButton>
        )}
      </div>
      <SaidLine said={said} />
    </div>
  );
}

/** A row's colour, and the picker it opens. The colour is kept once the picker closes, not at every shade passed through. */
function Swatch({ row, onColour }: { row: LegendRow; onColour: ((hex: string) => void) | null }) {
  const input = useRef<HTMLInputElement>(null);
  const keep = useRef(onColour);
  keep.current = onColour;
  const hex = row.colour ? hexOf(row.colour) : '';
  useEffect(() => {
    const box = input.current;
    const changed = () => box && keep.current?.(box.value);
    box?.addEventListener('change', changed);
    return () => box?.removeEventListener('change', changed);
  }, [hex, onColour === null]);
  if (!row.colour) return <span className="size-3 shrink-0 rounded-sm border border-dashed border-muted-foreground/60" title="Each its layer's colour" />;
  return (
    <label className="relative size-3 shrink-0 overflow-hidden rounded-sm" style={{ background: hex }} title={onColour ? `Change ${row.label}'s colour` : undefined}>
      {onColour && <input ref={input} key={hex} type="color" defaultValue={hex} className="absolute inset-0 cursor-pointer opacity-0" aria-label={`Colour of ${row.label}`} />}
    </label>
  );
}

const CHART = { width: 256, height: 40 };

/** How much is at each value, in the colours of its bands, with a line to drag at each cut-off. */
function CutChart({ view, cuts, onDrag, onDone }: { view: LegendView; cuts: readonly number[]; onDrag: (cuts: number[]) => void; onDone: (cuts: number[]) => void }) {
  const moving = useRef<number | null>(null);
  const { low, high, bars, tonnes } = view.chart!;
  const most = Math.max(...bars, 1e-9);
  const step = (high - low) / bars.length;
  const x = (v: number) => ((v - low) / (high - low)) * CHART.width;
  const at = (e: PointerEvent<SVGSVGElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    return low + ((e.clientX - box.left) / box.width) * (high - low);
  };
  const start = (e: PointerEvent<SVGSVGElement>) => {
    const v = at(e);
    const near = cuts.map((c, k) => [Math.abs(c - v), k]).sort((a, b) => a[0] - b[0])[0];
    if (!near || near[0] > ((high - low) * 6) / CHART.width) return;
    moving.current = near[1];
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // A pointer the window doesn't know (a test's): the drag still works while over the chart.
    }
  };
  return (
    <svg
      viewBox={`0 0 ${CHART.width} ${CHART.height}`}
      preserveAspectRatio="none"
      className="mt-1 block h-10 w-full cursor-ew-resize touch-none"
      role="img"
      aria-label={`${tonnes ? 'Tonnes' : 'BCM'} at each ${view.field} from ${low} to ${high}, cut at ${cutsText(cuts)}`}
      data-slot="colour-chart"
      onPointerDown={start}
      onPointerMove={(e) => moving.current !== null && onDrag(dragged(cuts, moving.current, at(e), low, high))}
      onPointerUp={() => {
        if (moving.current === null) return;
        moving.current = null;
        if (cutsText(cuts) !== cutsText(view.cuts)) onDone([...cuts]);
      }}
    >
      {bars.map((b, k) => (
        <rect key={k} x={(k * CHART.width) / bars.length} width={CHART.width / bars.length + 0.3} y={CHART.height - (b / most) * CHART.height} height={(b / most) * CHART.height} fill={css(view.rows[bandAt(low + (k + 0.5) * step, cuts)]?.colour ?? [200, 200, 200])} />
      ))}
      {cuts.map((c, k) => (
        <line key={k} x1={x(c)} x2={x(c)} y1={0} y2={CHART.height} className="stroke-foreground" strokeWidth={1} vectorEffect="non-scaling-stroke">
          <title>{c}</title>
        </line>
      ))}
    </svg>
  );
}

/** How a field's legend is cut and coloured: kept with the project, wherever the field is met. */
function Settings({ view, legend }: { view: LegendView; legend: FieldLegend }) {
  const { colouring } = useWorkspace();
  const [text, setText] = useState(view.typed ? cutsText(view.cuts) : '');
  const [said, setSaid] = useState<Said | null>(null);
  const cutsNow = cutsText(view.cuts);
  useEffect(() => setText(view.typed ? cutsNow : ''), [cutsNow, view.typed]);
  const keep = () => {
    const read = readCuts(text);
    if ('why' in read) return setSaid(refused(read.why));
    setSaid(null);
    if (cutsText(read.cuts) !== (view.typed ? cutsNow : '')) void colouring.setLegend(withCuts(legend, read.cuts));
  };
  return (
    <div className="mt-1 flex flex-col gap-1.5 rounded-md border border-border p-1.5" data-slot="colour-settings">
      {view.kind === 'numbers' && (
        <label className="flex items-center gap-1.5">
          <span className="shrink-0 text-muted-foreground">Cut-offs</span>
          <TextInput size="sm" className="flex-1" value={text} onChange={setText} placeholder={`${cutsNow || 'none'} (round)`} label="Where the colours change, as 10, 12, 14; blank for round ones" data-slot="colour-cuts" onBlur={keep} onKeyDown={(e) => e.key === 'Enter' && keep()} />
        </label>
      )}
      <SaidLine said={said} />
      {view.kind === 'dates' && <Choice value={view.dates ?? 'month'} options={STEPS} labels={STEP_WORDS} onChange={(dates) => void colouring.setLegend({ ...legend, dates })} label="A colour each month, quarter, half or year" />}
      {view.either && <Choice value={view.kind === 'numbers' ? 'numbers' : 'words'} options={['words', 'numbers'] as const} labels={{ words: 'A colour each', numbers: 'As numbers' }} onChange={(read_as) => void colouring.setLegend({ ...legend, read_as })} label="Whole numbers read as names, a colour each, or as numbers with cut-offs" />}
      <div className="flex items-center gap-2">
        {view.along && (
          <>
            <Select className="h-6 w-24" aria-label="The colours it runs through" value={legend.ramp ?? 'spectral'} onChange={(e) => void colouring.setLegend({ ...legend, ramp: e.target.value as ColourRamp })} data-slot="colour-ramp">
              {(Object.keys(RAMPS) as ColourRamp[]).map((r) => (
                <option key={r} value={r}>
                  {RAMPS[r]}
                </option>
              ))}
            </Select>
            <Check checked={!!legend.reversed} onChange={(reversed) => void colouring.setLegend({ ...legend, reversed })} label="The colours the other way round">
              Reversed
            </Check>
          </>
        )}
        <TextButton className="ml-auto whitespace-nowrap" onClick={() => void colouring.setLegend(withFirstColours(legend))} title="Drops every colour picked by hand">
          First colours
        </TextButton>
      </div>
    </div>
  );
}
