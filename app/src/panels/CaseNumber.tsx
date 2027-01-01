/**
 * Picking a number for a lever or a case (decision 0137, CL2): "Which number?", from every number of the scenario's setup the
 * engine offers, which rows it's made to, how far it goes, and what it would do, said by the engine before it's added; or, in
 * a case, another table for one the scenario reads, or another scenario's path (CL5). Opened
 * from the Cases page, or by a right-click on the number itself on its own page (`NumberMenu`, over the cells marked with
 * `numberCell`).
 */
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react';
import { type CaseChange, type CaseNumbers, type CasePlace, type CaseSwap, type ChangeSaid, type ScheduleCasesView, type ScheduleSetupView, scheduleCaseNumbers, scheduleCasePlaces, scheduleCaseSwaps, scheduleChangesSaid, scheduleSetup } from '@/bridge';
import { Choice, KitDialog, type Menu, PanelButton, RightClickMenu, Select, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { setCasesLook } from '@/workspace/casesSheet';
import { alike, partOf, rowsFor } from './blendKit';
import { addChange, addLever, CASE_COLUMNS, choicesFor, firstMove, firstPlace, freeName, type How, HOW_WORDS, howsFor, LEVER_COLUMNS, nameFor, nextCase, type NumberAt, numberFrom, partWords, rowsHolding, rowsWords, swapName, swapWords } from './caseSums';
import type { BlendHeld } from './ScheduleBlend';

/** What a number is picked for: a lever, or a change to a case (a new one with no name), and the number where one's picked. */
export type NumberAsk = ({ for: 'lever' } | { for: 'case'; name: string | null }) & { at?: NumberAt };

/** Rows shown at once; the rest are found by typing. */
const SHOWN = 200;
const ADD_LIKE = 'add like';
/** The list's last line, in a case: another table, or another scenario's path. */
const SWAP = 'swap';

export function CaseNumberDialog({ view, page, ask, held, onClose }: { view: ScheduleSetupView; page: ScheduleCasesView | null; ask: NumberAsk; held: BlendHeld; onClose: () => void }) {
  const lever = ask.for === 'lever';
  const cases = page?.cases ?? [];
  const into = ask.for === 'case' ? (cases.find((c) => ask.name !== null && alike(c.name, ask.name)) ?? null) : null;
  const [numbers, setNumbers] = useState<CaseNumbers[] | null>(null);
  const [swaps, setSwaps] = useState<CaseSwap[]>([]);
  const [swap, setSwap] = useState<CaseSwap | null>(null);
  const [part, setPart] = useState(ask.at?.part ?? 'rates');
  const [typed, setTyped] = useState('');
  const [at, setAt] = useState<{ row: number; column: string } | null>(ask.at ? { row: ask.at.row, column: ask.at.column } : null);
  const [places, setPlaces] = useState<CasePlace[]>([]);
  const [placeAt, setPlaceAt] = useState(0);
  const [how, setHow] = useState<How>('by %');
  const [low, setLow] = useState('');
  const [high, setHigh] = useState('');
  const [name, setName] = useState<string | null>(null);
  const [caseName, setCaseName] = useState(ask.for === 'case' && !into ? (ask.name ?? nextCase(cases.map((c) => c.name))) : '');
  const [said, setSaid] = useState<{ of: string; low: ChangeSaid | null; high: ChangeSaid | null } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    scheduleCaseNumbers(view.id)
      .then((n) => {
        if (!live) return;
        setNumbers(n);
        if (part !== SWAP && !n.some((x) => alike(x.part, part)) && n[0]) setPart(n[0].part);
      })
      .catch((e) => live && setError(String(e)));
    if (!lever)
      scheduleCaseSwaps(view.id)
        .then((s) => live && setSwaps(s))
        .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [view.id, view.generation]);
  const table = numbers?.find((n) => alike(n.part, part)) ?? null;
  const now = table && at && at.column !== ADD_LIKE ? (table.rows[at.row]?.[table.columns.findIndex((c) => alike(c, at.column))] ?? '') : '';

  // A number picked: the rows it may be made to, and how far a lever on it usually goes.
  useEffect(() => {
    if (!table || !at) return;
    let live = true;
    setPlaces([]);
    scheduleCasePlaces(view.id, table.part, at.row)
      .then((p) => {
        if (!live) return;
        setPlaces(at.column === ADD_LIKE ? p.slice(0, 1) : p);
        setPlaceAt(at.column === ADD_LIKE ? 0 : firstPlace(at.column, p));
      })
      .catch((e) => live && setError(String(e)));
    const first = at.column === ADD_LIKE ? { how: 'add like' as How, low: '', high: '' } : firstMove(at.column, now);
    setHow(first.how);
    setLow(first.low);
    setHigh(first.high);
    setName(null);
    return () => {
      live = false;
    };
  }, [table?.part, at?.row, at?.column]);

  const place = places[placeAt];
  const change = (to: string): CaseChange => (swap ? { part: swap.part, where: swap.where, column: '', how: 'use', to: to.trim() } : { part: table?.part ?? '', where: place?.where ?? '', column: how === 'add like' ? '' : (at?.column ?? ''), how, to: to.trim() });
  const picked = !!swap || !!(table && at && place);
  const key = JSON.stringify([change(low), change(high), picked]);
  // What it would do, said by the engine a moment after it's typed: a case's after the changes it has already.
  useEffect(() => {
    if (!picked) return setSaid(null);
    let live = true;
    const one = async (to: string, before: CaseChange[]) => (to.trim() ? ((await scheduleChangesSaid(view.id, [...before.map(({ row: _, ...c }) => c), change(to)])).pop() ?? null) : null);
    const t = setTimeout(() => {
      Promise.all([lever ? one(low, []) : null, one(high, into?.changes ?? [])])
        .then(([a, b]) => live && setSaid({ of: key, low: a, high: b }))
        .catch((e) => live && setError(String(e)));
    }, 150);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [key, view.generation]);

  const taken = lever ? (page?.levers.map((l) => l.name) ?? []) : [];
  const shownName = name ?? (swap ? swapName(swap, high) : table && at ? (lever ? freeName(nameFor(table, place, at.column, how, high), taken) : nameFor(table, place, at.column, how, high)) : '');
  const fresh = said?.of === key ? said : null;
  const wrong = fresh?.low?.refused ?? fresh?.high?.refused ?? null;
  const nameTaken = lever ? taken.some((n) => alike(n, shownName)) : !into && cases.some((c) => alike(c.name, caseName));
  const ready = !!fresh && !wrong && !!(fresh.low || fresh.high) && !!shownName.trim() && !nameTaken && (lever || !!into || !!caseName.trim()) && !busy;
  const add = async () => {
    if (!ready) return;
    setBusy(true);
    const c = change(high);
    const part = lever ? 'levers' : 'cases';
    const target = into?.name ?? caseName.trim();
    const done = await held.asOne(async (run) => {
      if (!partOf(view, part)) await run('schedule.make_part', { schedule: view.id, part });
      const t = partOf(await scheduleSetup(view.id), part);
      if (!t) throw new Error(`No ${part} table was made`);
      const values = { part: c.part, where: c.where ?? '', column: c.column ?? '', how: c.how ?? '' };
      await run('table.set_rows', rowsFor(t, lever ? LEVER_COLUMNS : CASE_COLUMNS, (now) => (lever ? addLever(now, { ...values, lever: shownName.trim(), low: low.trim(), high: high.trim() }) : addChange(now, target, { ...values, change: shownName.trim(), to: c.to ?? '' }))));
      return lever ? `${shownName.trim()} is a lever` : `${shownName.trim()} is in ${target}`;
    });
    setBusy(false);
    if (!done) return;
    if (!lever) setCasesLook({ sheet: 'cases', pick: target });
    onClose();
  };

  const calendars = useMemo(() => {
    const t = numbers?.find((n) => alike(n.part, 'calendars'));
    const k = t?.columns.findIndex((c) => alike(c, 'calendar')) ?? -1;
    return [...new Set((t?.rows ?? []).map((r) => (r[k] ?? '').trim()).filter(Boolean))];
  }, [numbers]);
  const swapping = part === SWAP;
  const rows = useMemo(() => (table ? rowsHolding(table, typed) : []), [table, typed]);
  const amount = (value: string, set: (w: string) => void, label: string, slot: string) => {
    const choices = at ? choicesFor(at.column, calendars) : [];
    return (
      <label className="flex items-center gap-1.5">
        <span className="text-muted-foreground">{label}</span>
        <span className="w-28" data-slot={slot}>
          {choices.length ? (
            <Select className="h-7 w-full" aria-label={label} value={value} onChange={(e) => set(e.target.value)}>
              {['', ...choices].map((c) => (
                <option key={c} value={c}>
                  {c || '—'}
                </option>
              ))}
            </Select>
          ) : (
            <TextInput className="w-full" label={label} value={value} onChange={set} />
          )}
        </span>
        {how === 'by %' && '%'}
      </label>
    );
  };
  const line = (what: string, s: ChangeSaid | null) => s && <div className={s.refused ? 'text-destructive' : undefined}>{what}{s.refused ?? s.said}</div>;
  const hows: How[] = at?.column === ADD_LIKE ? ['add like'] : at ? howsFor(at.column, now) : [];
  return (
    <KitDialog
      open
      onClose={onClose}
      width={860}
      title={lever ? 'A lever: which number?' : `A change to ${into ? into.name : 'a new case'}: ${swapping ? 'use what instead?' : 'which number?'}`}
      line={lever ? `Tried low, then high, with everything else as it is in ${view.name}` : `The case is ${view.name} with this changed; ${view.name} itself is left alone`}
      aside={nameTaken ? `There is a ${lever ? 'lever' : 'case'} ${lever ? shownName : caseName} already` : undefined}
      foot={
        <>
          <PanelButton onClick={onClose}>Cancel</PanelButton>
          <PanelButton variant="default" disabled={!ready} onClick={() => void add()} data-slot="case-number-add">
            {lever ? 'Add the lever' : 'Add the change'}
          </PanelButton>
        </>
      }
    >
      <div className="flex min-h-0 flex-col gap-3 text-xs" data-slot="case-number" data-part={swapping ? SWAP : (table?.part ?? '')} data-at={at ? `${at.row}|${at.column}` : ''} data-ready={ready ? 'yes' : 'no'}>
        {error && <p className="text-destructive">{error}</p>}
        <div className="flex h-64 gap-3">
          <div className="flex w-40 shrink-0 flex-col gap-0.5 overflow-auto" role="group" aria-label="Which part of the setup">
            {(numbers ?? []).map((n) => (
              <button
                key={n.part}
                type="button"
                className={cn('rounded px-2 py-1 text-left hover:bg-accent', alike(n.part, part) && 'bg-selection font-semibold')}
                aria-pressed={alike(n.part, part)}
                onClick={() => {
                  setPart(n.part);
                  setAt(null);
                  setSwap(null);
                  setTyped('');
                }}
                data-slot="case-number-part"
                data-part={n.part}
              >
                {partWords(n.words || n.part)}
              </button>
            ))}
            {!lever && (
              <button
                type="button"
                className={cn('mt-1 border-t border-border px-2 pt-2 pb-1 text-left hover:bg-accent', swapping && 'bg-selection font-semibold')}
                aria-pressed={swapping}
                title="Another reserves table, calendars or downtime, or another scenario's path for a unit"
                onClick={() => {
                  setPart(SWAP);
                  setAt(null);
                  setSwap(null);
                  setHigh('');
                  setName(null);
                }}
                data-slot="case-number-part"
                data-part={SWAP}
              >
                Use another…
              </button>
            )}
          </div>
          <div className="flex min-w-0 flex-1 flex-col gap-1.5">
            {!swapping && (table?.rows.length ?? 0) > 12 && <TextInput label="Find a row" placeholder="find a row" value={typed} onChange={setTyped} />}
            <div className="min-h-0 flex-1 overflow-auto rounded border border-border">
              {swapping && <Swaps view={view} swaps={swaps} picked={swap} to={high} onPick={(s, to) => (setSwap(to ? s : null), setHigh(to), setName(null))} />}
              {!swapping && table && (
                <table className="w-full">
                  <thead>
                    <tr className="border-b border-border text-muted-foreground">
                      {[...table.keys, ...table.numbers.filter((c) => !table.keys.includes(c))].map((c) => (
                        <th key={c} className={cn('px-2 py-1 font-medium whitespace-nowrap', table.numbers.includes(c) ? 'text-right' : 'text-left')}>
                          {table.columns[c]}
                        </th>
                      ))}
                      {table.part === 'equipment' && !lever && <th />}
                    </tr>
                  </thead>
                  <tbody>
                    {rows.slice(0, SHOWN).map((r) => (
                      <tr key={r} className="border-b border-border/60 last:border-b-0">
                        {[...table.keys, ...table.numbers.filter((c) => !table.keys.includes(c))].map((c) => {
                          const w = table.rows[r][c];
                          const on = at?.row === r && alike(at.column, table.columns[c]);
                          return table.numbers.includes(c) ? (
                            <td key={c} className="px-1 py-0.5 text-right">
                              <button type="button" className={cn('min-w-12 rounded border border-transparent px-1.5 py-0.5 text-right tabular-nums hover:border-primary', on ? 'bg-primary text-primary-foreground' : 'bg-muted/60')} aria-pressed={on} onClick={() => setAt({ row: r, column: table.columns[c] })} data-slot="case-number-cell" data-row={r} data-column={table.columns[c]}>
                                {w || '–'}
                              </button>
                            </td>
                          ) : (
                            <td key={c} className="max-w-48 truncate px-2 py-0.5" title={w}>
                              {w}
                            </td>
                          );
                        })}
                        {table.part === 'equipment' && !lever && (
                          <td className="px-1 text-right">
                            <button type="button" className={cn('rounded border border-transparent px-1.5 py-0.5 whitespace-nowrap hover:border-primary', at?.row === r && at.column === ADD_LIKE ? 'bg-primary text-primary-foreground' : 'bg-muted/60')} onClick={() => setAt({ row: r, column: ADD_LIKE })} data-slot="case-number-like" data-row={r}>
                              + another like it
                            </button>
                          </td>
                        )}
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
            {!swapping && rows.length > SHOWN && <span className="text-muted-foreground">The first {SHOWN} of {rows.length.toLocaleString('en-AU')} rows: type to find another.</span>}
          </div>
        </div>
        {!picked && !at && <p className="text-muted-foreground">{swapping ? 'Pick what to use instead.' : 'Click the number to move.'}</p>}
        {picked && (
          <div className="flex flex-col gap-2 border-t border-border pt-2">
            {!swap && table && places.length > 1 && (
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="w-16 text-muted-foreground">Which rows</span>
                {places.map((p, k) => (
                  <button key={p.where} type="button" className={cn('rounded-md border px-2 py-1', k === placeAt ? 'border-primary bg-selection' : 'border-input hover:bg-accent')} aria-pressed={k === placeAt} onClick={() => setPlaceAt(k)} data-slot="case-number-place" data-where={p.where} data-rows={p.rows.length}>
                    {rowsWords(p, table.rows.length, k === 0)}
                  </button>
                ))}
              </div>
            )}
            {!swap && at && <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <span className="w-16 text-muted-foreground">How far</span>
              {hows.length > 1 && (
                <span data-slot="case-number-how" data-on={how}>
                  <Choice
                    value={how}
                    options={hows}
                    labels={HOW_WORDS}
                    onChange={(h) => {
                      setHow(h);
                      // A number to go to isn't a number to go by.
                      if ((h === 'to') !== (how === 'to')) {
                        const first = firstMove(at.column, now);
                        setLow(h === 'to' || first.how === 'to' ? '' : first.low);
                        setHigh(h === 'to' ? '' : first.high);
                      }
                    }}
                    label="To a number, up or down by one, or by a per cent of what it is"
                  />
                </span>
              )}
              {lever && amount(low, setLow, 'Low', 'case-number-low')}
              {amount(high, setHigh, lever ? 'High' : how === 'add like' ? 'Its name' : how === 'to' ? 'To' : 'By', 'case-number-high')}
              {now && <span className="text-muted-foreground">now {now}</span>}
            </div>}
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <span className="w-16 text-muted-foreground">{lever ? 'Its name' : 'Called'}</span>
              <span className="w-64" data-slot="case-number-name">
                <TextInput className="w-full" label={lever ? "The lever's name" : 'What the change is called'} value={shownName} onChange={setName} />
              </span>
              {!lever && !into && (
                <label className="flex items-center gap-1.5">
                  <span className="text-muted-foreground">in the new case</span>
                  <span className="w-44" data-slot="case-number-case">
                    <TextInput className="w-full" label="The new case's name" value={caseName} onChange={setCaseName} />
                  </span>
                </label>
              )}
            </div>
            <div className="min-h-9 rounded-md bg-muted/50 px-2 py-1.5" aria-live="polite" data-slot="case-number-said" data-refused={wrong ? 'yes' : 'no'}>
              {fresh && (fresh.low || fresh.high) ? (
                <>
                  {line(lever ? 'Low: ' : '', fresh.low)}
                  {line(lever ? 'High: ' : '', fresh.high)}
                </>
              ) : (
                <span className="text-muted-foreground">{how === 'add like' ? "Type the new unit's name." : 'Type how far it goes.'}</span>
              )}
            </div>
          </div>
        )}
      </div>
    </KitDialog>
  );
}

/** What the scenario uses that a case could use another of, each with the tables or scenarios there are to pick. */
function Swaps({ view, swaps, picked, to, onPick }: { view: ScheduleSetupView; swaps: CaseSwap[]; picked: CaseSwap | null; to: string; onPick: (swap: CaseSwap, to: string) => void }) {
  if (!swaps.length) return <p className="p-2 text-muted-foreground">There's nothing else to use yet. Import another table like one {view.name} reads (a new survey's reserves, another roster), or make another scenario with its own paths.</p>;
  return (
    <table className="w-full" data-slot="case-swaps">
      <thead>
        <tr className="border-b border-border text-left text-muted-foreground">
          {['What', `${view.name} uses`, 'This case uses'].map((h) => (
            <th key={h} className="px-2 py-1 font-medium">
              {h}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {swaps.map((s) => (
          <tr key={`${s.part}|${s.where}`} className="border-b border-border/60 last:border-b-0">
            <td className="px-2 py-0.5 whitespace-nowrap">{swapWords(s)}</td>
            <td className="max-w-48 truncate px-2 py-0.5" title={s.now}>
              {s.now || 'none'}
            </td>
            <td className="px-2 py-0.5" data-slot="case-swap" data-part={s.part} data-unit={s.unit}>
              <Select className="h-7 w-56" aria-label={`${swapWords(s)}: what the case uses`} value={picked === s ? to : ''} onChange={(e) => onPick(s, e.target.value)}>
                <option value="">the same</option>
                {s.choices.map((c) => (
                  <option key={c} value={c}>
                    {alike(s.part, 'paths') ? `as in ${c}` : c}
                  </option>
                ))}
              </Select>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/**
 * The right-click on a number of a scenario's page: it made a lever, or put in a case. Only over the cells that hold one
 * (`numberCell`); anywhere else the right-click is what it was.
 */
export function NumberMenu({ page, onAsk, onFormula, children, ...rest }: { page: ScheduleCasesView | null; onAsk: (what: NumberAsk) => void; /** Opens the number's formula (0155). */ onFormula?: (at: NumberAt) => void; children: ReactNode } & React.HTMLAttributes<HTMLDivElement>) {
  const menu = useRef<Menu | null>(null);
  const opener = useRef<HTMLSpanElement | null>(null);
  const open = (e: React.MouseEvent) => {
    const cell = (e.target as HTMLElement).closest<HTMLElement>('[data-number]');
    const at = numberFrom(cell?.dataset.number);
    if (!cell || !at || e.defaultPrevented) return;
    e.preventDefault();
    const box = cell.getBoundingClientRect();
    const value = cell.querySelector('input')?.value ?? '';
    menu.current = {
      kind: 'number',
      title: `${partWords(at.part)}: ${at.column}${value ? ` ${value}` : ''}`,
      lines: [
        ...(onFormula ? [{ label: value.startsWith('=') ? 'Its formula…' : 'By a formula…', act: () => onFormula(at), tip: 'Worked out from the table, another table or a run; typing = in the cell does the same' }, 'line' as const] : []),
        { label: 'Make it a lever…', act: () => onAsk({ for: 'lever', at }), tip: 'Tried low, then high, with everything else as it is' },
        { label: 'Add to a case', lines: [...(page?.cases ?? []).map((c) => ({ label: `${c.name}…`, act: () => onAsk({ for: 'case', name: c.name, at }) })), ...(page?.cases.length ? (['line'] as const) : []), { label: 'New case…', act: () => onAsk({ for: 'case', name: null, at }) }] },
      ],
    };
    // From the menu key there's no pointer: at the number's foot.
    const [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : [box.left + 8, box.bottom];
    opener.current?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: x, clientY: y }));
  };
  return (
    <div {...rest} onContextMenu={open}>
      {children}
      <RightClickMenu menuFor={() => menu.current}>
        <span ref={opener} className="hidden" aria-hidden />
      </RightClickMenu>
    </div>
  );
}
