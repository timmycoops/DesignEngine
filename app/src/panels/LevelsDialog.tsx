import { ArrowDown, ArrowUp, ChevronDown, ChevronRight } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import { tableModel, type TableLevel, type TableModelView } from '@/bridge';
import { Choice, IconButton, KitDialog, KitSheet, type Menu, ok, PanelButton, refused, RightClickMenu, type Said, SaidLine, saidOfError, saidOf, Select, TextButton, TextInput, warning } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cn } from 'cn';
import { numbered } from './format';
import {
  addFromData,
  addLevel,
  insertPositions,
  LEVEL_SETS,
  levelSet,
  listChange,
  listSummary,
  listText,
  movePositions,
  offWords,
  orderPositions,
  pastedPositions,
  POSITION_ORDERS,
  type PositionOrder,
  setFixed,
  sideBySide,
  sideBySideTsv,
} from './levelWords';
import { isBenchLevel as isBench, moved, seamAmong, withSeam } from './tableFields';

const TH = 'sticky top-0 border-b border-border bg-muted px-2 py-1 text-left font-medium text-muted-foreground';
const TD = 'border-b border-border/40 px-2 py-1';

/**
 * A table's levels and their positions as tables (decision 0118; 0119, Levels… as a table): the levels top down on the
 * left, a row each (Open or Fixed, the list in short, its rows, the words off it), moved, added by name or from a
 * words field, or taken out; on a table with none, Strip › Block › Seam or Strip › Block › Bench in one click. The level
 * picked shows its positions on the right, a row each with its order, its table rows and a note where one is needed:
 * put in order (Natural, A–Z, Z–A, Reverse, Most rows, As the data brings them, Top down for a bench, From the seam
 * model for a seam), picked rows moved to the top, up, down or to the bottom or dragged, taken off, positions typed in
 * (a list, a range, a pasted column) at the end or above the pick. As text shows the whole list written short to edit
 * in bulk, what it would change said before Apply. Side by side shows every list in a column, copied as a table to
 * Excel. Rows off a Fixed list show at the foot, added with a click or all by Add what the data brings. One Set runs
 * `table.levels`, one undo.
 */
export function LevelsDialog({ table, name, onClose, docked = false, more }: { table: string; name: string; onClose: () => void; docked?: boolean; more?: ReactNode }) {
  // Docked beside the table on its tab (decision 0121, decision 7), else a dialog in front of it.
  const Frame = docked ? KitSheet : KitDialog;
  const { runRecord } = useWorkspace();
  const [view, setView] = useState<TableModelView | null>(null);
  const [levels, setLevels] = useState<TableLevel[]>([]);
  const [changed, setChanged] = useState(false);
  const [said, setSaid] = useState<Said | null>(null);
  const [at, setAt] = useState(0);
  const [picked, setPicked] = useState<string[]>([]);
  const [shown, setShown] = useState<'one' | 'side'>('one');
  const [mode, setMode] = useState<'table' | 'text'>('table');
  const [adding, setAdding] = useState('');
  const [draft, setDraft] = useState<string | null>(null);
  const [drag, setDrag] = useState<string | null>(null);
  const [typed, setTyped] = useState('');

  const load = () =>
    tableModel(table)
      .then((v) => {
        setView(v);
        setLevels(v.levels.map((l) => ({ ...l, positions: [...(l.positions ?? [])] })));
        setChanged(false);
      })
      .catch((e) => setSaid(saidOfError(e)));
  useEffect(() => {
    void load();
  }, [table]);

  const update = (next: TableLevel[]) => {
    setLevels(next);
    setChanged(true);
  };
  const pick = (i: number) => {
    setAt(i);
    setPicked([]);
    setDraft(null);
  };
  // A position as the table holds it now: its rows and the first row holding it (a seam's place down the blocks); undefined for one typed since.
  const known = (level: string, word: string, of: 'rows_at' | 'first_at') => {
    const i = view?.levels.findIndex((l) => l.name === level) ?? -1;
    const k = i < 0 ? -1 : (view?.levels[i].positions ?? []).indexOf(word);
    return k < 0 ? undefined : view?.[of][i]?.[k];
  };
  const level = levels[Math.min(at, levels.length - 1)] as TableLevel | undefined;
  const list = level?.positions ?? [];
  // What a block's rows stack under, by its mark or its name (decision 0159).
  const seamAt = seamAmong(levels);
  const rowsOf = (w: string) => (level ? (known(level.name, w, 'rows_at') as number | undefined) : undefined);
  const firstOf = (w: string) => (level ? (known(level.name, w, 'first_at') as number | null | undefined) : undefined);
  const isNew = (w: string) => !!level && (view?.new_positions ?? []).some(([l, x]) => l === level.name && x === w);
  const off = level ? offWords(view?.off_lists ?? [], level.name) : [];

  // The picked level's list set; made Fixed where words were added to it, as typing positions does (0119).
  const setList = (next: string[], added: number) => {
    if (!level) return;
    update(levels.map((l, i) => (i === at ? { ...l, positions: next, fixed: l.fixed || added > 0 } : l)));
  };
  const order = (how: PositionOrder) => setList(orderPositions(list, how, { rows: rowsOf, first: firstOf, horizons: view?.horizons }), 0);
  const move = (where: 'top' | 'up' | 'down' | 'bottom', words: string[] = picked) => {
    setList(movePositions(list, words, where), 0);
    setPicked(words);
  };
  const takeOff = (words: string[] = picked) => {
    setList(
      list.filter((w) => !words.includes(w)),
      0,
    );
    const held = words.filter((w) => (rowsOf(w) ?? 0) > 0);
    setSaid(held.length ? warning(`${words.length} taken off; ${held.join(', ')} ${held.length === 1 ? 'has rows' : 'have rows'}: ${level?.fixed ? 'they’ll be off the list' : 'an Open level takes them back on Set'}.`) : ok(`${words.length} taken off.`));
    setPicked([]);
  };
  // Right-click (decision 0121, decision 8): a level's moves and Fixed or Open; a position's moves, the picked ones with
  // it when it's one of them.
  const levelMenu = (target: HTMLElement): Menu | null => {
    const name = target.closest('[data-level]')?.getAttribute('data-level');
    const i = levels.findIndex((l) => l.name === name);
    if (i < 0) return null;
    const l = levels[i];
    return {
      kind: 'level',
      title: `${l.name} · ${l.fixed ? 'Fixed' : 'Open'}`,
      lines: [
        { label: 'Its positions', act: () => pick(i), off: i === at && 'Shown beside it' },
        'line',
        { label: 'Move up', act: () => (update(moved(levels, i, i - 1)), setAt(i - 1)), off: i === 0 && 'The top level' },
        { label: 'Move down', act: () => (update(moved(levels, i, i + 1)), setAt(i + 1)), off: i === levels.length - 1 && 'The bottom level' },
        { label: l.fixed ? 'Make it Open' : 'Make it Fixed', act: () => update(setFixed(levels, i, !l.fixed)), tip: 'Open takes the words its rows bring; Fixed keeps its list as the record, rows off it said' },
        { label: i === seamAt ? 'Not the seam' : 'Make it the seam', act: () => update(withSeam(levels, i === seamAt ? -1 : i)), tip: 'The level a block’s rows stack under, top down: what a schedule digs down the stack by' },
        'line',
        { label: 'Take it out of the levels', act: () => (update(levels.filter((_, k) => k !== i)), pick(0)), off: levels.length === 1 && 'A table keeps one level' },
      ],
    };
  };
  const positionMenu = (target: HTMLElement): Menu | null => {
    const w = target.closest('tr[data-position]')?.getAttribute('data-position');
    if (w == null || !level) return null;
    const words = picked.includes(w) ? picked : [w];
    const k = list.indexOf(w);
    const these = words.length === 1 ? w : `${words.length} picked`;
    return {
      kind: 'position',
      title: `${level.name} ${these}`,
      lines: [
        { label: 'To top', act: () => move('top', words), off: words.length === 1 && k === 0 && 'At the top' },
        { label: 'Up', act: () => move('up', words), off: words.length === 1 && k === 0 && 'At the top' },
        { label: 'Down', act: () => move('down', words), off: words.length === 1 && k === list.length - 1 && 'At the bottom' },
        { label: 'To bottom', act: () => move('bottom', words), off: words.length === 1 && k === list.length - 1 && 'At the bottom' },
        'line',
        { label: words.length === 1 ? 'Take it off the list' : `Take ${words.length} off the list`, act: () => takeOff(words) },
      ],
    };
  };
  const add = (above: boolean) => {
    if (!level || !adding.trim()) return;
    const done = insertPositions(list, adding, above ? (picked[0] ?? null) : null);
    if (typeof done === 'string') return setSaid(refused(`${level.name}: ${done}`));
    setList(done.list, done.added.length);
    setAdding('');
    setPicked(done.added);
    const already = done.already.length ? `; ${done.already.slice(0, 5).join(', ')}${done.already.length > 5 ? '…' : ''} on it already` : '';
    setSaid(ok(`${level.name}: ${done.added.length} added${done.added.length && !level.fixed ? ', its list fixed' : ''}${already}. Set the levels to keep it.`));
  };
  const pickRow = (w: string, more: boolean) => setPicked(more ? (picked.includes(w) ? picked.filter((x) => x !== w) : [...picked, w]) : picked.length === 1 && picked[0] === w ? [] : [w]);
  const dropOn = (w: string) => {
    if (drag && drag !== w) {
      const from = picked.includes(drag) ? picked : [drag];
      const rest = list.filter((x) => !from.includes(x));
      const k = rest.indexOf(w);
      setList([...rest.slice(0, k < 0 ? rest.length : k), ...list.filter((x) => from.includes(x)), ...rest.slice(k < 0 ? rest.length : k)], 0);
    }
    setDrag(null);
  };
  const text = draft ?? listText(list);
  const change = draft === null ? null : listChange(list, draft, rowsOf);
  const applyText = () => {
    if (!change?.next) return;
    const added = change.next.filter((w) => !list.includes(w)).length;
    setList(change.next, added);
    setDraft(null);
    setSaid(ok(`${level?.name}: ${change.said}. Set the levels to keep it.`));
  };
  const addLevelTyped = () => {
    const next = addLevel(levels, typed, view?.words ?? []);
    if (typeof next === 'string') return setSaid(refused(next));
    update(next);
    setTyped('');
    pick(next.length - 1);
  };
  const free = (view?.words ?? []).filter((w) => !levels.some((l) => l.name === w));
  const copySide = async () => {
    await navigator.clipboard.writeText(sideBySideTsv(levels));
    setSaid(ok(`${numbered(levels.length, 'level')} copied side by side: paste them into Excel.`));
  };
  const set = async () => {
    try {
      const reply = await runRecord('table.levels', { table, levels });
      setSaid(saidOf(reply));
      if (!reply.error) await load();
    } catch (e) {
      setSaid(saidOfError(e));
    }
  };
  // A level's rows as the table holds them: every row has one position on it, or none.
  const levelRows = (l: TableLevel) => (view?.rows_at[view.levels.findIndex((v) => v.name === l.name)] ?? []).reduce((a, b) => a + b, 0);

  return (
    <Frame
      open
      onClose={onClose}
      tools={more}
      width={1120}
      title={`Levels of ${name}`}
      line="The table groups its leaves by these, top to bottom. The arrows move a level; click one for its positions; right-click a level or a position for more."
      aside={<SaidLine said={said} inline slot="levels-said" />}
      foot={
        <>
          <span className="mr-auto text-xs text-muted-foreground">{changed ? 'Changes not set yet: Set the levels keeps them, one undo.' : ''}</span>
          <PanelButton onClick={() => void copySide()} disabled={levels.length === 0} data-slot="levels-copy">
            Copy as a table
          </PanelButton>
          <PanelButton onClick={onClose}>Close</PanelButton>
          <PanelButton variant="default" disabled={!changed && (view?.new_positions.length ?? 0) === 0} onClick={() => void set()} data-slot="levels-set">
            Set the levels
          </PanelButton>
        </>
      }
    >
      <div className="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden text-xs" data-slot="levels-list">
        <div className="flex items-center gap-2">
          <Choice value={shown} options={['one', 'side'] as const} labels={{ one: 'One level', side: 'Side by side' }} label="One level's positions to order and edit, or every level's list side by side" onChange={setShown} />
          {levels.length === 0 && (
            <span className="flex flex-wrap items-center gap-2" data-slot="levels-sets">
              <span className="text-muted-foreground">No levels yet. In one click:</span>
              {LEVEL_SETS.map((names) => (
                <PanelButton row key={names.join('›')} onClick={() => update(levelSet(names))} data-slot="levels-set-of" data-names={names.join(' › ')}>
                  {names.join(' › ')}
                </PanelButton>
              ))}
              <span className="text-muted-foreground">or add each at the left, top down.</span>
            </span>
          )}
        </div>

        {shown === 'side' ? (
          <div className="min-h-0 flex-1 overflow-auto rounded border" data-slot="levels-side">
            <table className="border-separate border-spacing-0">
              <thead>
                <tr>
                  <th className={cn(TH, 'w-12')}>#</th>
                  {levels.map((l) => (
                    <th key={l.name} className={cn(TH, 'min-w-40')}>
                      {l.name} <span className="font-normal">· {l.fixed ? 'Fixed' : 'Open'}</span>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {sideBySide(levels).map((row, k) => (
                  <tr key={k}>
                    <td className={cn(TD, 'text-muted-foreground')}>{k + 1}</td>
                    {row.map((w, i) => {
                      const rows = w ? (known(levels[i].name, w, 'rows_at') as number | undefined) : undefined;
                      return (
                        <td key={i} className={cn(TD, rows === 0 && 'text-muted-foreground')} title={rows === 0 ? 'No rows yet: named before the design reaches it' : undefined}>
                          {w}
                          {w && rows !== undefined ? <span className="text-muted-foreground"> · {rows}</span> : null}
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="flex min-h-0 flex-1 flex-col gap-3">
            <div className="flex shrink-0 flex-col gap-1" data-slot="levels-table">
              <RightClickMenu menuFor={levelMenu}>
                <div className="flex flex-col">
                  {levels.map((l, i) => {
                    const offs = offWords(view?.off_lists ?? [], l.name);
                    const n = (l.positions ?? []).length;
                    return (
                      <div
                        key={l.name}
                        role="button"
                        tabIndex={0}
                        aria-pressed={i === at}
                        className={cn('flex min-w-0 cursor-pointer items-center gap-1.5 rounded px-1 py-0.5', i === at ? 'bg-primary/15' : 'hover:bg-muted/60')}
                        onClick={() => pick(i)}
                        onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), pick(i))}
                        data-level={l.name}
                        title={listSummary(l.positions ?? [])}
                      >
                        {i === at ? <ChevronDown className="size-3.5 shrink-0" /> : <ChevronRight className="size-3.5 shrink-0" />}
                        <span className="w-4 shrink-0 text-right text-muted-foreground tabular-nums">{i + 1}</span>
                        <span className="font-semibold">{l.name}</span>
                        <span className={cn('shrink-0 rounded border px-1 text-xs', l.fixed ? 'border-primary/50 text-primary' : 'border-border text-muted-foreground')}>{l.fixed ? 'Fixed' : 'Open'}</span>
                        {i === seamAt && (
                          <span className="shrink-0 rounded border border-border px-1 text-xs text-muted-foreground" title="A block’s rows stack under this level, top down" data-slot="levels-seam-mark">
                            Seam
                          </span>
                        )}
                        {l.default ? (
                          <span className="shrink-0 text-muted-foreground" title={`A solid with no word for ${l.name} is placed in ${l.default}`}>
                            else {l.default}
                          </span>
                        ) : null}
                        {offs.length > 0 && (
                          <span className="min-w-0 truncate text-warning" title={offs.map((o) => `${o.word || '(none)'} · ${o.rows}`).join(', ')}>
                            {offs.length} off its list
                          </span>
                        )}
                        <span className="ml-auto shrink-0 pl-2 text-muted-foreground tabular-nums">
                          {n === 1 ? '1 position' : `${n} positions`} · {levelRows(l).toLocaleString('en-AU')} rows
                        </span>
                        <IconButton label={`Move ${l.name} up`} className="size-5 shrink-0" disabled={i === 0} onClick={(e) => (e.stopPropagation(), update(moved(levels, i, i - 1)), setAt(i - 1))}>
                          <ArrowUp className="size-3" />
                        </IconButton>
                        <IconButton label={`Move ${l.name} down`} className="size-5 shrink-0" disabled={i === levels.length - 1} onClick={(e) => (e.stopPropagation(), update(moved(levels, i, i + 1)), setAt(i + 1))}>
                          <ArrowDown className="size-3" />
                        </IconButton>
                      </div>
                    );
                  })}
                </div>
              </RightClickMenu>
              {levels.length > 0 && (
                <label className="flex items-center gap-2" title="A schedule digs each block from its top seam down, by this level's order">
                  <span className="shrink-0 text-muted-foreground">Seams are in</span>
                  <Select aria-label="The level that is the seam" value={levels[seamAt]?.name ?? ''} onChange={(e) => update(withSeam(levels, levels.findIndex((l) => l.name === e.target.value)))} data-slot="levels-seam">
                    <option value="">No level: nothing is dug down a stack</option>
                    {levels.map((l) => (
                      <option key={l.name} value={l.name}>
                        {l.name}
                      </option>
                    ))}
                  </Select>
                </label>
              )}
              <div className="flex flex-wrap items-center gap-1" data-slot="levels-add">
                <TextInput className="min-w-0 flex-1" value={typed} onChange={setTyped} label="A level's name" placeholder="+ A level: Strip, Block, Seam" onKeyDown={(e) => e.key === 'Enter' && addLevelTyped()} />
                <PanelButton row disabled={!typed.trim()} onClick={addLevelTyped} data-slot="levels-add-typed">
                  Add at the bottom
                </PanelButton>
              </div>
              {free.length > 0 && (
                <Select aria-label="Add a level from a words column" value="" onChange={(e) => e.target.value && (update([...levels, { name: e.target.value, positions: [] }]), pick(levels.length))}>
                  <option value="">+ A level from a words column</option>
                  {free.map((w) => (
                    <option key={w} value={w}>
                      {w}
                    </option>
                  ))}
                </Select>
              )}
            </div>

            {level && (
              <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2 border-t border-border pt-2" data-slot="levels-positions" data-level={level.name}>
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-semibold">
                    {level.name}: {list.length === 1 ? '1 position' : `${list.length} positions`}
                  </span>
                  <Choice
                    value={level.fixed ? 'fixed' : 'open'}
                    options={['open', 'fixed'] as const}
                    labels={{ open: 'Open', fixed: 'Fixed' }}
                    label={`Open: ${level.name} takes the words its rows bring. Fixed: its list is the record, rows off it said`}
                    onChange={(v) => update(setFixed(levels, at, v === 'fixed'))}
                  />
                  <Choice value={mode} options={['table', 'text'] as const} labels={{ table: 'As a table', text: 'As text' }} label="The list as a table to order and edit row by row, or as text to edit in bulk" onChange={(m) => (setMode(m), setDraft(null))} />
                  <span className="flex w-full flex-wrap items-center gap-1" data-slot="levels-order">
                    <span className="text-muted-foreground">Order:</span>
                    {POSITION_ORDERS.map((o) => (
                      <TextButton key={o.order} title={o.tip} onClick={() => order(o.order)}>
                        {o.label}
                      </TextButton>
                    ))}
                    {isBench(level.name) && <TextButton onClick={() => order('bench')}>Top down</TextButton>}
                    {levels[seamAt] === level && (view?.horizons.length ?? 0) > 0 && <TextButton onClick={() => order('model')}>From the seam model</TextButton>}
                  </span>
                  {/* Its default word (decision 0129): where a solid with no word for the level is placed. On a reserves
                      table the dataflow places the blocks, so it's the dataflow's, shown here and changed there. */}
                  <span className="flex w-full flex-wrap items-center gap-1" data-slot="levels-default">
                    <span className="text-muted-foreground">Default word:</span>
                    {view?.defaults_from?.[1].includes(level.name) ? (
                      <span title={`${view.defaults_from[0]} places the blocks: change ${level.name}'s default word in the dataflow's levels, and the next Run brings it here`}>
                        <span className="font-semibold">{level.default || 'none'}</span>
                        <span className="text-muted-foreground"> · from {view.defaults_from[0]}: change it in the dataflow’s levels</span>
                      </span>
                    ) : (
                      <TextInput
                        className="w-40"
                        value={level.default ?? ''}
                        onChange={(v) => update(levels.map((l, i) => (i === at ? { ...l, default: v } : l)))}
                        label={`Where a solid with no word for ${level.name} is placed; blank for none`}
                        placeholder="none"
                      />
                    )}
                  </span>
                </div>

                {mode === 'text' ? (
                  <div className="flex min-h-0 flex-1 flex-col gap-2" data-slot="levels-text">
                    <span className="text-muted-foreground">{level.name}’s whole list as text, in order, runs written as ranges. Retype it, reorder it or paste over it from Excel; Apply replaces the list.</span>
                    <textarea
                      className="min-h-0 flex-1 rounded-md border border-input bg-input/20 p-2 font-mono text-xs leading-5 outline-none focus-visible:border-ring"
                      aria-label={`${level.name}'s list as text`}
                      spellCheck={false}
                      value={text}
                      onChange={(e) => setDraft(e.target.value)}
                      data-slot="levels-text-box"
                    />
                    <div className="flex items-center gap-2">
                      <span className={change?.warn ? 'text-warning' : 'text-muted-foreground'} data-slot="levels-text-said">
                        {change ? change.said : `Written short: ${list.length === 1 ? '1 position' : `${list.length} positions`}`}
                      </span>
                      <PanelButton row className="ml-auto" disabled={draft === null} onClick={() => setDraft(null)}>
                        As it was
                      </PanelButton>
                      <PanelButton row disabled={!change?.next} onClick={applyText} data-slot="levels-text-apply">
                        Apply to the list
                      </PanelButton>
                    </div>
                  </div>
                ) : (
                  <>
                    <div className="flex flex-wrap items-center gap-1" data-slot="levels-type-positions">
                      <TextInput
                        className="min-w-0 flex-1 basis-56"
                        value={adding}
                        onChange={setAdding}
                        label={`Positions to add to ${level.name}: a word, a list, a range, or a column pasted from Excel`}
                        placeholder="+ Type positions: B13, or 1-20, B01-B12, U, M, L, or paste a column; Enter adds"
                        onKeyDown={(e) => e.key === 'Enter' && add(false)}
                        onPaste={(e) => {
                          const pasted = e.clipboardData.getData('text/plain');
                          if (!/[\r\n\t]/.test(pasted)) return;
                          e.preventDefault();
                          setAdding(pastedPositions(adding, pasted));
                        }}
                      />
                      <PanelButton row disabled={!adding.trim()} onClick={() => add(false)} data-slot="levels-add-positions">
                        Add at the end
                      </PanelButton>
                      <PanelButton row disabled={!adding.trim() || picked.length === 0} onClick={() => add(true)}>
                        Add above picked
                      </PanelButton>
                    </div>
                    <div className="flex flex-wrap items-center gap-1" data-slot="levels-moves">
                      <span className="text-muted-foreground">{picked.length ? `${picked.length} picked:` : 'Pick positions to move them:'}</span>
                      <PanelButton row disabled={!picked.length} onClick={() => move('top')}>
                        To top
                      </PanelButton>
                      <PanelButton row disabled={!picked.length} onClick={() => move('up')}>
                        Up
                      </PanelButton>
                      <PanelButton row disabled={!picked.length} onClick={() => move('down')}>
                        Down
                      </PanelButton>
                      <PanelButton row disabled={!picked.length} onClick={() => move('bottom')}>
                        To bottom
                      </PanelButton>
                      <PanelButton row disabled={!picked.length} onClick={() => takeOff()}>
                        Take off the list
                      </PanelButton>
                      <span className="text-muted-foreground">drag rows; Ctrl or Shift+click picks several</span>
                    </div>
                    <RightClickMenu menuFor={positionMenu}>
                    <div className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden rounded border">
                      <table className="w-full border-separate border-spacing-0" data-slot="levels-positions-table">
                        <thead>
                          <tr>
                            <th className={cn(TH, 'w-14')}>Order</th>
                            <th className={TH}>Position</th>
                            <th className={cn(TH, 'w-24 text-right')} title="How many of the table's rows carry this word: for a block, its solids, one a seam or horizon. 0 is a position named before the design reaches it.">
                              Table rows
                            </th>
                            <th className={TH}>Note</th>
                          </tr>
                        </thead>
                        <tbody>
                          {list.map((w, k) => {
                            const rows = rowsOf(w);
                            const note = isNew(w) ? 'new: a run added it since the levels were set' : rows === 0 ? 'no rows yet: named before the design reaches it' : rows === undefined ? 'typed since this opened' : '';
                            return (
                              <tr
                                key={w}
                                draggable
                                onDragStart={() => setDrag(w)}
                                onDragOver={(e) => drag && e.preventDefault()}
                                onDrop={() => dropOn(w)}
                                onClick={(e) => pickRow(w, e.ctrlKey || e.shiftKey || e.metaKey)}
                                className={cn('cursor-pointer select-none', picked.includes(w) ? 'bg-primary/25' : 'hover:bg-muted/50')}
                                data-position={w}
                                data-rows={rows}
                              >
                                <td className={cn(TD, 'text-muted-foreground')}>{k + 1}</td>
                                <td className={cn(TD, 'font-medium')}>{w}</td>
                                <td className={cn(TD, 'text-right')}>{rows === undefined ? '–' : rows.toLocaleString('en-AU')}</td>
                                <td className={cn(TD, isNew(w) ? 'text-warning' : 'text-muted-foreground italic')}>{note}</td>
                              </tr>
                            );
                          })}
                          {off.map((o) =>
                            o.word === '' ? (
                              <tr key="(none)" className="bg-warning/5" title="Rows with no word for this level: fill them at the source, or make the level Open">
                                <td className={TD} />
                                <td className={cn(TD, 'text-warning')}>(none)</td>
                                <td className={cn(TD, 'text-right text-warning')}>{o.rows.toLocaleString('en-AU')}</td>
                                <td className={cn(TD, 'text-warning')}>rows with no word for {level.name}: fill them at the source</td>
                              </tr>
                            ) : (
                              <tr key={`off:${o.word}`} className="cursor-pointer bg-warning/5 hover:bg-warning/10" onClick={() => setList([...list, o.word], 1)} title={`Add ${o.word} to ${level.name}'s list; or fix the source if it's a slip`} data-off={o.word}>
                                <td className={TD} />
                                <td className={cn(TD, 'font-medium text-warning')}>{o.word}</td>
                                <td className={cn(TD, 'text-right text-warning')}>{o.rows.toLocaleString('en-AU')}</td>
                                <td className={cn(TD, 'text-warning')}>rows carry it, not on the list: click to add it</td>
                              </tr>
                            ),
                          )}
                          {list.length === 0 && off.length === 0 && (
                            <tr>
                              <td colSpan={4} className={cn(TD, 'text-muted-foreground')}>
                                No positions yet: type them above, or an input that brings {level.name} by name fills them.
                              </td>
                            </tr>
                          )}
                        </tbody>
                      </table>
                    </div>
                    </RightClickMenu>
                    {off.some((o) => o.word !== '') && (
                      <div className="flex items-center gap-2 text-warning" data-slot="levels-off-list">
                        <span>
                          {off.filter((o) => o.word !== '').length} word{off.filter((o) => o.word !== '').length === 1 ? '' : 's'} off {level.name}’s list, kept as they are: click a row to add it, or fix the source.
                        </span>
                        <TextButton onClick={() => update(addFromData(levels, at, view?.off_lists ?? []))}>Add what the data brings</TextButton>
                      </div>
                    )}
                  </>
                )}
              </div>
            )}
          </div>
        )}
      </div>
    </Frame>
  );
}
