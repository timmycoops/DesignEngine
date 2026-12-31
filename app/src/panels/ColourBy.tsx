import { ChevronDown, Palette, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { type ColourBy as By, type ColourChoice, type ColourChoices, colourChoices, type ProjectSummary } from '@/bridge';
import { Choice, DropCard, IconButton, MENU_LIT, PanelButton, SaidLine, saidOfError, Select, TextButton, TextInput, ToolButton } from '@/design-system/kit';
import { cn } from 'cn';
import { colourCardOpen, onColourSide, openColourCard, pitInOwnColours, showOwnColours } from '@/workspace/colourSide';
import { useWorkspace } from '@/workspace/context';
import { dateInWords } from '@/workspace/scheduleDate';
import { onSideChange, sideNow } from '@/workspace/sideNow';
import { datesSaid } from './format';
import { atDate, choicesLike, isApart, isLook, linesOf, sameBy, sameTarget, setApart, setTogether, type Target, whoOf, withLine, withoutLine } from './colourSums';

const last = (path: string) => path.split('\\').pop() ?? path;

/** What a colouring reads, in a few words, where the list of choices isn't at hand. */
export function byWords(by: By | null | undefined, summary: ProjectSummary | null): { what: string; from: string } {
  if (!by) return { what: "their layer's colour", from: '' };
  const name = (id: string) => summary?.objects.find((o) => o.id === id)?.name ?? 'deleted since';
  if (by.from === 'solid') return { what: by.name, from: 'on the solids' };
  if (by.from === 'field') return { what: by.column.split('\\').join(' › '), from: name(by.table) };
  if (by.from === 'grouping') return { what: by.name, from: name(by.schedule) };
  if (by.what === 'ratio_left') return { what: `Strip ratio left ${by.date ? `at ${datesSaid(by.date)}` : 'before anything is dug'}`, from: name(by.schedule) };
  const words = by.what.replaceAll('_', ' ');
  return { what: `${words[0].toUpperCase()}${words.slice(1)}${by.level ? `, ${by.level}` : ''}`, from: name(by.schedule) };
}

/** The layers that hold solids, and those over them, in the project's order: what can have a line of its own. */
function layersWithSolids(summary: ProjectSummary | null) {
  if (!summary) return [];
  const names = new Map(summary.layers.map((l) => [l.id, l.name]));
  const holding = [...new Set(summary.solid_layers.map((s) => names.get(s.layer) ?? ''))];
  return summary.layers.filter((l) => holding.some((h) => h === l.name || h.startsWith(`${l.name}\\`)));
}

/**
 * Colour by (decision 0140), on the bar over the view on every side: what the solids are coloured by now, and the card
 * that changes it. `stage` on the Schedule side, where the run has the pit until a planner asks for their own colours.
 */
export function ColourByButton({ stage = false }: { stage?: boolean }) {
  const { colouring, summary } = useWorkspace();
  const open = useSyncExternalStore(onColourSide, colourCardOpen);
  const button = useRef<HTMLSpanElement>(null);
  // Design's bar stays laid out under the Schedule side: only the bar of the side in front opens the card.
  const side = useSyncExternalStore(onSideChange, sideNow);
  const shown = open && stage === (side === 'schedule');
  // A side left behind takes its card with it.
  useEffect(() => () => openColourCard(false), []);
  const lines = (colouring.held.rules ?? []).filter((r) => r.by);
  const words = lines.length === 0 ? '' : lines.length === 1 ? `By ${last(byWords(lines[0].by, summary).what).split(' › ').pop()}` : `Coloured ${lines.length} ways`;
  const solids = (summary?.solid_layers.length ?? 0) > 0;
  return (
    <span ref={button} className="inline-flex">
      <ToolButton
        tip={solids ? 'Colour the solids by a layer, an attribute, a table’s field or what a run says, coal one way and waste another' : 'Colour by: no solids in the project yet'}
        active={shown || lines.length > 0}
        className="max-w-52 px-2"
        disabled={!solids}
        onClick={() => openColourCard(!open)}
        data-slot="colour-button"
        data-lines={lines.length}
      >
        <Palette /> <span className="truncate">{words || 'Colour by'}</span> <ChevronDown className="size-3 opacity-60" />
      </ToolButton>
      {shown && (
        <DropCard anchor={button} onClose={() => openColourCard(false)} label="Colour the solids by" slot="colour-card" className="w-[22rem] p-0">
          <Card stage={stage} />
        </DropCard>
      )}
    </span>
  );
}

type Row = { choice: ColourChoice | null; title?: string };

function Card({ stage }: { stage: boolean }) {
  const { colouring, summary, played } = useWorkspace();
  const own = useSyncExternalStore(onColourSide, pitInOwnColours);
  const [choices, setChoices] = useState<ColourChoices | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [typed, setTyped] = useState('');
  const [lit, setLit] = useState(0);
  const [at, setAt] = useState<Target | null>(null);
  const [naming, setNaming] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const { held } = colouring;
  const rules = held.rules ?? [];

  // Read as it opens and as the project changes under it: a table run again has other ranges.
  useEffect(() => {
    let live = true;
    colourChoices()
      .then((c) => live && (setChoices(c), setError(null)))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [summary?.objects]);

  const lines = linesOf(rules);
  const line = lines.find((l) => at && sameTarget(l.target, at)) ?? lines[0];
  const layerName = (id: string) => summary?.layers.find((l) => l.id === id)?.name ?? 'a layer';
  const layers = layersWithSolids(summary);
  const rows = useMemo<Row[]>(() => {
    const own: Row[] = "their layer's own colour".includes(typed.trim().toLowerCase()) ? [{ choice: null }] : [];
    return [...own, ...choicesLike(choices?.groups ?? [], typed).flatMap((g) => g.choices.map((choice, k): Row => ({ choice, title: k === 0 ? g.title : undefined })))];
  }, [choices, typed]);
  useEffect(() => setLit(typed.trim() && rows[0]?.choice === null && rows.length > 1 ? 1 : 0), [typed]);
  useEffect(() => {
    list.current?.querySelector('[data-lit="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [lit]);

  const pick = (row: Row | undefined) => {
    if (!row) return;
    if (stage && row.choice) showOwnColours(true);
    // What's read at a date starts at the one Play is on.
    void colouring.setRules(withLine(rules, line.target, row.choice ? atDate(row.choice.by, dateInWords()) : null));
  };
  const saveLook = async () => {
    const name = naming?.trim();
    if (!name) return;
    const looks = (held.looks ?? []).filter((l) => l.name.toLowerCase() !== name.toLowerCase());
    await colouring.setLooks([...looks, { name, rules, hidden: held.hidden ?? [] }]);
    setNaming(null);
  };

  return (
    <div className="flex min-h-0 flex-col" data-slot="colour-card-body">
      {stage && (
        <div className="flex items-center gap-2 border-b border-border p-2">
          <span className="text-muted-foreground">The pit shows</span>
          <Choice value={own ? 'colours' : 'run'} options={['run', 'colours'] as const} labels={{ run: played ? 'the run' : 'the solids', colours: 'your colours' }} onChange={(v) => showOwnColours(v === 'colours')} label="Whether the pit here plays the run or shows the colours picked below" />
        </div>
      )}
      <div className="flex flex-col gap-1.5 p-2">
        {((held.looks?.length ?? 0) > 0 || rules.some((r) => r.by)) && (
          <div className="flex flex-wrap items-center gap-1" data-slot="colour-looks">
            {(held.looks ?? []).map((l) => (
              <span key={l.name} className={cn('group inline-flex items-center rounded-full border pr-1 pl-2', isLook(l, held) ? 'border-primary bg-selection text-primary' : 'border-border')} data-slot="colour-look" data-on={isLook(l, held) ? 'yes' : 'no'}>
                <button type="button" className="py-0.5" title={`Show ${l.name}: its lines and the rows it hides`} onClick={() => (stage && showOwnColours(true), void colouring.showLook(l.name))}>
                  {l.name}
                </button>
                <IconButton label={`Delete the look ${l.name}`} className="size-4 opacity-40 hover:opacity-100" onClick={() => void colouring.setLooks((held.looks ?? []).filter((x) => x !== l))}>
                  <X />
                </IconButton>
              </span>
            ))}
            {naming === null ? (
              rules.some((r) => r.by) && !(held.looks ?? []).some((l) => isLook(l, held)) && (
                <TextButton onClick={() => setNaming('')} data-slot="colour-save-look">
                  Save this look
                </TextButton>
              )
            ) : (
              <TextInput
                size="sm"
                autoFocus
                className="w-36"
                value={naming}
                onChange={setNaming}
                label="The look's name: Enter saves it with the project"
                placeholder="Name it, Enter"
                onKeyDown={(e) => {
                  if (e.key === 'Enter') void saveLook();
                  if (e.key === 'Escape') (e.preventDefault(), setNaming(null));
                }}
              />
            )}
          </div>
        )}
        <div className="flex flex-col gap-0.5" role="group" aria-label="What each part of the solids is coloured by">
          {lines.map((l) => {
            const on = l === line;
            const words = byWords(l.by, summary);
            const who = whoOf([l.target], layerName);
            return (
              <div key={`${l.target.on}|${l.target.material}`} className={cn('flex items-center gap-1 rounded-md border px-2', on && lines.length > 1 ? 'border-primary bg-selection' : 'border-border')} data-slot="colour-line" data-who={who}>
                <button type="button" aria-pressed={on} className="flex min-w-0 flex-1 items-baseline gap-1.5 py-1 text-left" onClick={() => setAt(l.target)} title={`${who} by ${words.what}${words.from && `, ${words.from}`}. Pick from the list to change it`}>
                  <span className="shrink-0 font-medium">{who}</span>
                  <span className="shrink-0 text-muted-foreground">by</span>
                  <span className="min-w-0 truncate">{words.what}</span>
                  {words.from && <span className="min-w-0 shrink-[2] truncate text-muted-foreground">{words.from}</span>}
                </button>
                {l.target.on !== null && (
                  <IconButton label={`${who} as the rest`} className="size-5" onClick={() => void colouring.setRules(withoutLine(rules, l.target))}>
                    <X />
                  </IconButton>
                )}
              </div>
            );
          })}
        </div>
        <div className="flex items-center gap-2">
          {(isApart(rules) || choices?.coal_and_waste) && (
            <PanelButton row onClick={() => (setAt(null), void colouring.setRules(isApart(rules) ? setTogether(rules) : setApart(rules)))} title={isApart(rules) ? 'Coal and waste by one thing' : 'Coal by one thing and waste by another'} data-slot="colour-apart">
              {isApart(rules) ? 'Same for both' : 'Coal and waste apart'}
            </PanelButton>
          )}
          {layers.length > 1 && (
            <Select
              className="h-6 min-w-0 flex-1"
              aria-label="Give a layer its own colouring"
              value=""
              data-slot="colour-add-layer"
              onChange={(e) => {
                const target: Target = { on: e.target.value, material: null };
                setAt(target);
                void colouring.setRules(withLine(rules, target, null));
              }}
            >
              <option value="">+ A layer its own way…</option>
              {layers
                .filter((l) => !rules.some((r) => r.on === l.id && !r.material))
                .map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name.split('\\').join(' › ')}
                  </option>
                ))}
            </Select>
          )}
        </div>
        <TextInput
          autoFocus
          value={typed}
          onChange={setTyped}
          label="Find what to colour by: words of its name or where it's from"
          placeholder={lines.length > 1 ? `Find what to colour ${whoOf([line.target], layerName).toLowerCase()} by` : 'Find what to colour by'}
          data-slot="colour-find"
          onKeyDown={(e) => {
            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') (e.preventDefault(), setLit((k) => Math.max(0, Math.min(rows.length - 1, k + (e.key === 'ArrowDown' ? 1 : -1)))));
            else if (e.key === 'Enter') (e.preventDefault(), pick(rows[lit]));
            else if (e.key === 'Escape' && typed) (e.preventDefault(), setTyped(''));
          }}
        />
      </div>
      <div ref={list} role="listbox" aria-label="What the solids can be coloured by" className="min-h-0 flex-1 overflow-y-auto border-t border-border p-1" style={{ maxHeight: 340 }} data-slot="colour-choices" data-choices={rows.length}>
        {error !== null && <SaidLine said={saidOfError(error)} className="p-2" />}
        {!choices && error === null && <div className="p-2 text-muted-foreground">Reading what there is…</div>}
        {choices && rows.length === 0 && <div className="p-2 text-muted-foreground">Nothing named {typed}.</div>}
        {rows.map((row, k) => {
          const on = row.choice ? sameBy(line.by, row.choice.by) : !line.by;
          return (
            <div key={row.choice ? JSON.stringify(row.choice.by) : 'own'}>
              {row.title !== undefined && <div className="mt-1 border-t border-border px-1.5 pt-1.5 pb-0.5 text-xs font-medium tracking-wide text-muted-foreground uppercase">{row.title}</div>}
              <div role="option" aria-selected={on} data-lit={k === lit} data-slot="colour-choice" className={cn('flex cursor-default items-baseline gap-2 rounded-md px-1.5 py-1', k === lit && MENU_LIT, on && 'text-primary')} onMouseEnter={() => setLit(k)} onClick={() => pick(row)}>
                <span className="min-w-0 flex-1 truncate" title={row.choice?.label}>
                  {row.choice?.label ?? "Their layer's own colour"}
                </span>
                <span className="shrink-0 text-muted-foreground">{row.choice?.note}</span>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
