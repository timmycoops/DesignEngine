// The pit on the Schedule side's Equipment (decision 0131, S6c): the picked unit's paths seen on the view of the table's
// solids from above, coloured by units, lines or order (Order plays), a hovered or picked line's blocks lit and its route
// drawn block to block; Edit on the pit, where a click or a box over the solids takes a block on the picked line off it
// and puts one off it on, a stroke one revision; a pick made into a line; a picked block's why; and Across units.
import { FolderInput, Pause, Pencil, Play, SquareDashedMousePointer } from 'lucide-react';
import { type RefObject, useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import * as THREE from 'three/webgpu';
import { type PathMapView, type PathOrderView, scheduleGroups, type ScheduleGroupsView, schedulePathMap, schedulePathOrder, schedulePick, type SchedulePickView, scheduleReach, type ScheduleSetupView } from '@/bridge';
import { Check, Choice, PanelButton, RightClickMenu, Select, TextButton, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { PLAY_COLOURS } from '@/viewport/schedulePlay';
import type { PathPadHandle } from './PathPad';
import { type PathEdit, type PathUnit, unitLines, usePathsView } from './SchedulePath';
import { useColourThis, useNameFills } from './ColourThis';
import { inView } from './colourSums';
import { useGroupFills } from './ScheduleGroupsPlan';
import { colouring } from './scheduleGroups';
import { acrossUnits, blocksPicked, hexOf, leavesPicked, lineColour, lineLabels, ON_NO_PATH, paintByGroups, paintByLines, paintByOrder, paintByUnits, type PitBy, type PitLabel, pitLabels, PIT_WORDS, routeOf, strokeOn } from './pitPaint';
import { RibbonButton } from './TableRibbon';

const NO_NAMES: readonly string[] = [];
type PitShown = PitBy | 'off';
const SHOWN: readonly PitShown[] = ['off', 'units', 'lines', 'order', 'groups'];
const SHOWN_WORDS: Record<PitShown, string> = { off: 'Off', ...PIT_WORDS };
const SHOWN_TIPS: Record<PitShown, string> = {
  off: 'The pit as it is',
  units: 'Each block in the colour of the unit whose path takes it first (charcoal: a task no path takes; dotted: nothing to dig)',
  lines: "The unit's path, each line its own colour as in the table, each block named by its line",
  order: 'The order the unit digs its blocks, dark first to pale last; Play walks it',
  groups: 'Your own groups, a colour each; pick solids and Put in group to change them',
};

const groupCell = (t: ScheduleSetupView['tables'][number] | null, row: string[], column: string) => row[t?.columns.findIndex((c) => c.name.toLowerCase() === column) ?? -1]?.trim() ?? '';
const same = (a: string | undefined, b: string | undefined) => !!a && !!b && a.trim().toLowerCase() === b.trim().toLowerCase();

/** A view read again as the setup changes; null while the check refuses it, with why. */
function useAsked<T>(ask: (() => Promise<T>) | null, deps: unknown[]): { value: T | null; why: string } {
  const [state, setState] = useState<{ value: T | null; why: string }>({ value: null, why: '' });
  useEffect(() => {
    if (!ask) return setState({ value: null, why: '' });
    let live = true;
    ask()
      .then((value) => live && setState({ value, why: '' }))
      .catch((e) => live && setState({ value: null, why: String(e) }));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return state;
}

/**
 * The pit bar over a unit's Path tab: what colours the pit, the process, Play, and what it says; Edit on the pit and Line
 * from pick in the ribbon's Path group (`ribbonSlot`). `pathRow` and `hoverRow` count the Paths table's rows from 0.
 * `paused` while a row or unit is shown from a Show button, or the run plays: the pit is theirs then.
 */
export function PitBar({
  view,
  unit,
  edit,
  pathRow,
  hoverRow,
  paused,
  playing,
  ribbonSlot,
  onPathRow,
  wholeLine = false,
  pad,
  labelsInto = null,
  headSlot,
}: {
  view: ScheduleSetupView;
  unit: PathUnit;
  edit: PathEdit;
  pathRow: number | null;
  hoverRow: number | null;
  paused: boolean;
  playing: boolean;
  ribbonSlot: HTMLElement | null;
  onPathRow: (row: number | null) => void;
  /** A row lights every row of its line, as the text shows them: one line. */
  wholeLine?: boolean;
  /** The path pad, while it's shown: a pick made a line goes there. */
  pad?: RefObject<PathPadHandle | null>;
  /** Over the view, where the strips', blocks' and lines' names go (Equipment screen plan, decision 3). */
  labelsInto?: HTMLElement | null;
  /** Where the path's own buttons go, first on the bar's row (0149). */
  headSlot?: (at: HTMLElement | null) => void;
}) {
  const { viewportNow, selection, summary, select } = useWorkspace();
  const [shown, setShown] = useState<PitShown>('lines');
  const [process, setProcess] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const [upTo, setUpTo] = useState<number | null>(null);
  const [painted, setPainted] = useState(0);
  const map = useAsked<PathMapView>(() => schedulePathMap(view.id, process), [view, process]);
  const order = useAsked<PathOrderView>(() => schedulePathOrder(view.id, unit.name), [view, unit.name]);
  // Your own groups: which grouping the pit shows, and the solids picked going into one.
  const [grouping, setGrouping] = useState('');
  const [group, setGroup] = useState('');
  const [whole, setWhole] = useState(false);
  const [putting, setPutting] = useState(false);
  const groups = useAsked<ScheduleGroupsView>(shown === 'groups' ? () => scheduleGroups(view.id) : null, [view, shown === 'groups']);
  const groupsTable = view.tables.find((x) => x.part === 'groups') ?? null;
  const groupings = useMemo(() => [...new Set((groupsTable?.rows ?? []).map((r) => groupCell(groupsTable, r, 'grouping')).filter(Boolean))], [groupsTable]);
  const groupingNow = grouping.trim() || groupings[0] || '';
  const inGrouping = [...new Set((groupsTable?.rows ?? []).filter((r) => same(groupCell(groupsTable, r, 'grouping'), groupingNow)).map((r) => groupCell(groupsTable, r, 'group')).filter(Boolean))];
  const row1 = pathRow === null ? null : pathRow + 1;
  const k = map.value ? map.value.units.findIndex((u) => same(u, unit.name)) : -1;
  // Each unit and group in its legend's colour (decision 0140).
  const fills = useNameFills('Digger', map.value?.units ?? NO_NAMES);
  const diggers = useMemo(() => fills.map(inView), [fills]);
  const colourThis = useColourThis();
  const colour = k >= 0 ? diggers[k] : 0x2563eb;
  // The unit's line numbers as its paths table has them, so a line is one colour on the pit and in the table.
  const pathsTable = view.tables.find((x) => x.part === 'paths') ?? null;
  const itsLines = useMemo(() => unitLines(pathsTable, unit.name), [pathsTable, unit.name]);
  const tableLines = useMemo(() => itsLines.map((l) => l.line), [itsLines]);
  // Those that dig something: a deadhead (0141) keeps its number, and none of the pit is its colour.
  const digs = useMemo(() => itsLines.map((l) => !l.rows.some((r) => groupCell(pathsTable, pathsTable?.rows[r] ?? [], 'deadhead').trim())), [itsLines, pathsTable]);
  const rowsLit = (row: number | null) => (row === null ? null : ((wholeLine && itsLines.find((l) => l.rows.includes(row))?.rows) || [row]).map((r) => r + 1));
  const hoverLit = rowsLit(hoverRow), pickLit = rowsLit(pathRow);
  const litKey = (hoverLit ?? pickLit)?.join() ?? '';
  const lit = useMemo(() => (litKey ? litKey.split(',').map(Number) : null), [litKey]);
  // Each solid the picked line takes, by the row of it that does.
  const pickKey = pickLit?.join() ?? '';
  const kept = useAsked<Map<string, number>>(editing && pickLit ? () => Promise.all(pickLit.map((row) => scheduleReach(view.id, { pathRow: row }).then((r) => r.ids.map((id) => [id, row] as const)))).then((all) => new Map(all.flat().reverse())) : null, [view, editing, pickKey]);
  const named = groups.value?.groupings.find((x) => same(x.name, groupingNow)) ?? null;
  const groupFills = useGroupFills(view.id, named);
  const byGroup = useMemo(() => {
    const m = map.value, g = groups.value;
    if (!m || !g || !named) return null;
    const colours = colouring(g, named);
    const own = groupFills && named.leaf_group.map((x, i) => (named.leaf_row[i] === 0 ? -1 : x));
    return { colours, paint: paintByGroups(m, g, own ?? colours.leaf, groupFills?.map(inView) ?? PLAY_COLOURS) };
  }, [map.value, groups.value, named, groupFills]);
  const inMap = useMemo(() => new Set(map.value?.ids ?? []), [map.value]);
  const pickedSolids = selection.filter((id) => inMap.has(id));

  // The pit painted, and the route drawn, as what it shows changes; put back as the bar goes.
  const origin = summary?.origin ?? [0, 0, 0];
  useEffect(() => {
    const viewport = viewportNow();
    if (!viewport || paused) return;
    if (playing) {
      viewport.showReach(null);
      viewport.showRoute(null);
      return;
    }
    const m = map.value, o = order.value;
    let paint = null;
    if (editing && kept.value) {
      paint = { paint: new Map<string, number>(), levelOf: new Map([...kept.value.keys()].map((id) => [id, 2])), dotted: new Set(m ? m.ids.filter((_, i) => !m.task[i]) : []) };
    } else if (shown === 'units' && m) paint = paintByUnits(m, diggers);
    else if (shown === 'lines' && o) paint = paintByLines(o, m, tableLines, lit);
    else if (shown === 'order' && o) paint = paintByOrder(o, m, lit, upTo);
    else if (shown === 'groups') paint = byGroup?.paint ?? null;
    if (!paint) {
      viewport.showReach(null);
      viewport.showRoute(null);
      setPainted(0);
      return;
    }
    setPainted(viewport.showReach({ ...paint, colour }));
    const route = o && (editing || (shown !== 'units' && shown !== 'groups')) ? routeOf(o, lit, upTo) : [];
    const at = new Map(o?.ids.map((id, i) => [id, o.at[i]]) ?? []);
    const points = route.flatMap((id) => {
      const p = at.get(id);
      return p ? [new THREE.Vector3(p[0] - origin[0], p[1] - origin[1], p[2] - origin[2] + 0.5)] : [];
    });
    viewport.showRoute(points.length > 1 ? points : null, 0x111827);
  }, [viewportNow, paused, playing, map.value, order.value, editing, kept.value, shown, colour, tableLines, lit, upTo, byGroup, origin[0], origin[1], origin[2]]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(
    () => () => {
      viewportNow()?.showReach(null);
      viewportNow()?.showRoute(null);
    },
    [viewportNow],
  );

  // The strips and blocks named on the pit, and each block on the path by its line or its place in the order.
  const places = useMemo(() => (map.value ? pitLabels(map.value) : { labels: [], spacing: 0 }), [map.value]);
  const labels = useMemo<PitLabel[]>(() => {
    const own = order.value && !paused && !playing && (shown === 'lines' || shown === 'order') ? lineLabels(order.value, shown) : [];
    return [...places.labels, ...own];
  }, [places, order.value, shown, paused, playing]);

  // Order plays: the path walked block by block, those not reached yet pale, the route drawn as far as it's got.
  const frame = useRef(0);
  const play = () => {
    const o = order.value;
    if (!o || o.order.length === 0) return;
    if (upTo !== null) {
      cancelAnimationFrame(frame.current);
      return setUpTo(null);
    }
    const n = Math.max(...o.order);
    const seconds = Math.min(12, Math.max(3, n / 40));
    const start = performance.now();
    const step = (now: number) => {
      const at = Math.min(n, Math.floor(((now - start) / 1000 / seconds) * n) + 1);
      setUpTo(at);
      if (at < n) frame.current = requestAnimationFrame(step);
      else frame.current = requestAnimationFrame(() => setUpTo(null));
    };
    frame.current = requestAnimationFrame(step);
  };
  useEffect(() => () => cancelAnimationFrame(frame.current), []);

  // Edit on the pit: each pick in the view while a line is picked is a stroke, one revision; the pick let go after.
  const done = useRef('');
  useEffect(() => {
    const m = map.value;
    if (!editing || row1 === null || !m || !kept.value || pickedSolids.length === 0) return;
    const key = `${row1}:${pickedSolids.join(',')}`;
    if (done.current === key) return;
    done.current = key;
    select(null);
    // Blocks come off the row of the line that takes them, and go on the one picked.
    const { putOn, takeOff } = strokeOn(m, pickedSolids, new Set(kept.value.keys()));
    const rowOf = new Map(m.ids.flatMap((id, i) => (kept.value!.has(id) ? [[m.words[i].slice(0, m.to_block).join('\u0001'), kept.value!.get(id)!] as const] : [])));
    const off = new Map<number, string[][]>();
    for (const b of takeOff) {
      const row = rowOf.get(b.join('\u0001')) ?? row1;
      off.set(row, [...(off.get(row) ?? []), b]);
    }
    for (const row of new Set([...(putOn.length ? [row1] : []), ...off.keys()])) void edit.run('schedule.path_line_blocks', { schedule: view.id, row, put_on: row === row1 ? putOn : [], take_off: off.get(row) ?? [] });
  }, [editing, row1, map.value, kept.value, pickedSolids.join(',')]); // eslint-disable-line react-hooks/exhaustive-deps

  const pathsT = view.tables.find((x) => x.part === 'paths') ?? null;
  const lineFromPick = async () => {
    const m = map.value;
    if (!m) return;
    const blocks = blocksPicked(m, pickedSolids);
    if (blocks.length === 0) return;
    if (pad?.current) {
      select(null);
      return pad.current.putBlocks(blocks, m.process);
    }
    const at = pathsT?.rows.length ?? 0;
    if (await edit.run('schedule.add_to_path', { schedule: view.id, unit: unit.name, process: m.process, blocks })) {
      select(null);
      onPathRow(at);
    }
  };

  // The solids picked put in a group of the planner's: those horizons, or their whole blocks.
  const putPicked = async () => {
    const m = map.value;
    if (!m || !group.trim() || !groupingNow) return;
    const what = whole ? { blocks: blocksPicked(m, pickedSolids) } : { leaves: leavesPicked(m, pickedSolids) };
    if (await edit.run('schedule.put_in_group', { schedule: view.id, grouping: groupingNow, group: group.trim(), ...what })) {
      select(null);
      setGrouping(groupingNow);
      setShown('groups');
    }
  };

  // A picked block's why: who may dig it, by the line it's on, the first choice and changes by hand named.
  const one = !editing && pickedSolids.length === 1 ? pickedSolids[0] : null;
  const why = useAsked<SchedulePickView | null>(one ? () => schedulePick(view.id, one) : null, [view, one]);

  const said = editing
    ? row1 === null
      ? 'Edit on the pit: pick a line of the path first'
      : `Edit on the pit: a click or a box over the blocks takes those on line row ${row1} off it and puts the rest on, one undo each`
    : shown === 'units'
      ? (map.value?.said ?? map.why)
      : shown === 'groups'
        ? byGroup
          ? `${groupingNow}: ${byGroup.colours.said}`
          : (groups.value?.refused ?? groups.why) || (groupings.length ? '' : 'No groups yet: pick solids on the pit, then Put in group')
        : shown === 'off'
        ? ''
        : `${order.value?.said ?? order.why}${upTo !== null ? ` — playing, ${upTo.toLocaleString('en-AU')} of ${Math.max(...(order.value?.order ?? [0])).toLocaleString('en-AU')}` : ''}`;
  const processes = map.value?.processes ?? [];

  return (
    <div className="mb-2 flex flex-col gap-1.5" data-slot="pit-bar" data-shown={shown} data-editing={editing ? 'yes' : 'no'} data-painted={painted} data-process={map.value?.process ?? ''} data-up-to={upTo ?? ''}>
      <div className="flex flex-wrap items-center gap-2 rounded-md border border-border bg-muted/30 px-2 py-1">
        {headSlot && <span ref={headSlot} className="flex flex-wrap items-center gap-x-3 gap-y-1" data-slot="pit-bar-head" />}
        <span className="font-semibold">On the pit</span>
        <span data-slot="pit-shown">
          <Choice value={shown} options={SHOWN} labels={SHOWN_WORDS} onChange={(v) => (setShown(v), setUpTo(null))} label={SHOWN_TIPS[shown]} />
        </span>
        <Select className="h-7 w-32" aria-label="The process the pit and a pick's line are for" value={map.value?.process ?? process ?? ''} onChange={(e) => setProcess(e.target.value)} data-slot="pit-process">
          {processes.map((p) => (
            <option key={p} value={p}>
              {p}
            </option>
          ))}
        </Select>
        {shown === 'groups' && groupings.length > 0 && (
          <Select className="h-7 w-32" aria-label="The groups the pit shows" value={groupings.find((g) => same(g, groupingNow)) ?? ''} onChange={(e) => setGrouping(e.target.value)} data-slot="pit-grouping">
            {!groupings.some((g) => same(g, groupingNow)) && <option value="">{groupingNow}</option>}
            {groupings.map((g) => (
              <option key={g} value={g}>
                {g}
              </option>
            ))}
          </Select>
        )}
        {shown === 'order' && (
          <PanelButton row variant={upTo !== null ? 'default' : 'outline'} disabled={!order.value?.ids.length} onClick={play} title="Walks the path block by block, the route drawn as far as it's got" data-slot="pit-play">
            {upTo !== null ? <Pause /> : <Play />}
            {upTo !== null ? 'Stop' : 'Play'}
          </PanelButton>
        )}
      </div>
      <div className="truncate px-1 text-muted-foreground" title={said} data-slot="pit-said">
        {said}
        {shown === 'lines' && !editing && wholeLine && ` · grey: not on ${unit.name}'s path · dotted: nothing to dig`}
      </div>
      {!editing && putting && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-primary/40 bg-selection/40 px-2 py-1" data-slot="pit-put" data-picked={pickedSolids.length}>
          <span className="font-medium">{pickedSolids.length ? `${pickedSolids.length.toLocaleString('en-AU')} solid${pickedSolids.length === 1 ? '' : 's'} picked` : 'Pick solids on the pit'}</span>
          <span className="text-muted-foreground">into</span>
          <TextInput size="sm" className="w-32" label="The grouping: one you have, or a new name" placeholder={groupingNow || 'Area'} value={grouping} onChange={setGrouping} list="pit-groupings" />
          <datalist id="pit-groupings">
            {groupings.map((g) => (
              <option key={g} value={g} />
            ))}
          </datalist>
          <TextInput size="sm" className="w-32" label="The group they go in: one it has, or a new name" placeholder={inGrouping[0] ?? 'North'} value={group} onChange={setGroup} list="pit-groups" />
          <datalist id="pit-groups">
            {inGrouping.map((g) => (
              <option key={g} value={g} />
            ))}
          </datalist>
          <Check checked={whole} onChange={setWhole} label="Every horizon of the blocks picked, not only the solids picked" slot="pit-put-whole">
            Whole blocks
          </Check>
          <PanelButton row variant="default" disabled={!pickedSolids.length || !group.trim() || !groupingNow} onClick={() => void putPicked()} title="Writes a row in this scenario's Groups table, ahead of the grouping's others so it wins (one undo)" data-slot="pit-put-go">
            <FolderInput /> Put in group
          </PanelButton>
        </div>
      )}
      {shown === 'groups' && byGroup && !editing && (
        <RightClickMenu menuFor={() => ({ kind: 'grouping', title: groupingNow, lines: [colourThis({ from: 'grouping', schedule: view.id, name: groupingNow }).line] })}>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted-foreground" data-slot="pit-groups-legend" data-groups={byGroup.colours.legend.length} data-left={byGroup.paint.left}>
          {byGroup.colours.legend.slice(0, 16).map((g) => (
            <span key={g.name} className="inline-flex items-center gap-1">
              <span className="inline-block size-2.5 rounded-sm" style={{ background: groupFills?.[g.colour] }} />
              {g.name}
            </span>
          ))}
          {byGroup.paint.left > 0 && <span>pale: in no group, so its own block</span>}
        </div>
        </RightClickMenu>
      )}
      {shown === 'units' && map.value && !editing && (
        <RightClickMenu menuFor={() => ({ kind: 'digger', title: 'Digger', lines: [colourThis({ from: 'run', schedule: view.id, what: 'digger' }).line] })}>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted-foreground" data-slot="pit-legend">
          {map.value.units.map((u, i) => (
            <span key={u} className="inline-flex items-center gap-1">
              <span className="inline-block size-2.5 rounded-sm" style={{ background: fills[i] }} />
              {u}
            </span>
          ))}
          <span className="inline-flex items-center gap-1">
            <span className="inline-block size-2.5 rounded-sm" style={{ background: `#${ON_NO_PATH.toString(16)}` }} />
            on no path
          </span>
          <span>dotted: nothing to dig · a shared block shows its first choice</span>
        </div>
        </RightClickMenu>
      )}
      {shown === 'lines' && !editing && !wholeLine && tableLines.length > 0 && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted-foreground" data-slot="pit-line-legend" data-lines={digs.filter(Boolean).length}>
          {tableLines.map((l, i) => digs[i] && (
            <span key={l} className="inline-flex items-center gap-1" data-slot="pit-line-key" data-colour={hexOf(lineColour(i))}>
              <span className="inline-flex min-w-4 justify-center rounded px-1 text-xs font-semibold text-white" style={{ background: hexOf(lineColour(i)) }}>
                {Number.isInteger(l) ? l : l.toFixed(1)}
              </span>
              line {Number.isInteger(l) ? l : l.toFixed(1)}
            </span>
          ))}
          <span>grey: not on {unit.name}'s path · dotted: nothing to dig</span>
        </div>
      )}
      {why.value && one && <BlockWhy pick={why.value} />}
      {labelsInto && createPortal(<PitLabels labels={labels} spacing={places.spacing} origin={origin} />, labelsInto)}
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonButton icon={<Pencil />} pressed={editing} disabled={!pathsT} onClick={() => (setEditing(!editing), select(null))} title="With a line picked, a click or a box over the blocks takes those on the line off it and puts the rest on (one undo a stroke)" slot="schedule-edit-on-pit">
              Edit on the pit
            </RibbonButton>
            <RibbonButton icon={<SquareDashedMousePointer />} disabled={editing || !pathsT || pickedSolids.length === 0} onClick={() => void lineFromPick()} title={wholeLine ? "The blocks picked on the pit as a line under the cursor's, in the order picked" : `The blocks picked on the pit as a line last on ${unit.name}'s path: the range round them, those inside it not picked left out`} slot="schedule-line-from-pick">
              Line from pick
            </RibbonButton>
            <RibbonButton icon={<FolderInput />} pressed={putting} disabled={editing || !map.value} onClick={() => setPutting(!putting)} title="The solids picked on the pit put in a group of your own, which a line groups by, like group Area or group Area / horizon" slot="schedule-put-in-group">
              Put in group
            </RibbonButton>
          </>,
          ribbonSlot,
        )}
    </div>
  );
}

/**
 * The strips', blocks' and lines' names over the view (Equipment screen plan, decision 3), placed each frame as the
 * camera moves. A block smaller than 16 px on screen drops the line names; smaller than 22 px, the strips' and blocks'
 * thin out evenly, so names never pile up and the large mine stays smooth.
 */
function PitLabels({ labels, spacing, origin }: { labels: readonly PitLabel[]; spacing: number; origin: readonly number[] }) {
  const { viewportNow } = useWorkspace();
  const refs = useRef<(HTMLDivElement | null)[]>([]);
  const box = useRef<HTMLDivElement>(null);
  const points = useMemo(() => labels.map((l) => new THREE.Vector3(l.at[0] - origin[0], l.at[1] - origin[1], l.at[2] - origin[2] + 0.5)), [labels, origin[0], origin[1], origin[2]]); // eslint-disable-line react-hooks/exhaustive-deps
  const lineCount = labels.filter((l) => l.kind === 'line').length;
  useEffect(() => {
    const viewport = viewportNow();
    const host = box.current;
    if (!viewport || !host) return;
    const hook = () => {
      const rect = host.getBoundingClientRect();
      const px = points.length && spacing > 0 ? spacing / Math.max(viewport.pixelSize(points[0]), 1e-9) : 0;
      const lines = px >= 16;
      const every = px >= 22 ? 1 : Math.ceil(22 / Math.max(px, 0.5));
      let on = 0;
      labels.forEach((l, i) => {
        const el = refs.current[i];
        if (!el) return;
        const wanted = l.kind === 'line' ? lines : l.step % every === 0;
        const where = wanted ? viewport.clientOf(points[i]) : null;
        const [x, y] = where ? [where.x - rect.left, where.y - rect.top] : [0, 0];
        if (!where || where.off || x < -20 || y < -20 || x > rect.width + 20 || y > rect.height + 20) {
          if (el.style.display !== 'none') el.style.display = 'none';
          return;
        }
        on++;
        el.style.display = '';
        el.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
      });
      host.dataset.on = String(on);
      host.dataset.blockPx = String(Math.round(px));
    };
    viewport.beforeRender.add(hook);
    return () => {
      viewport.beforeRender.delete(hook);
    };
  }, [viewportNow, labels, points, spacing]);
  return (
    <div ref={box} className="absolute inset-0" data-slot="pit-labels" data-labels={labels.length} data-strips={labels.filter((l) => l.kind === 'strip').length} data-blocks={labels.filter((l) => l.kind === 'block').length} data-lines={lineCount}>
      {labels.map((l, i) => (
        <div
          key={`${l.kind}-${i}`}
          ref={(el) => {
            refs.current[i] = el;
          }}
          className="absolute left-0 top-0"
          style={{ display: 'none' }}
          data-slot="pit-label"
          data-kind={l.kind}
          data-text={l.text}
        >
          <span
            className={cn(
              'block -translate-x-1/2 -translate-y-1/2 whitespace-nowrap text-xs leading-none font-semibold',
              l.kind === 'line' ? 'text-white [text-shadow:0_0_2px_rgba(0,0,0,0.9),0_0_1px_rgba(0,0,0,0.9)]' : 'rounded bg-background/80 px-1 py-0.5 text-foreground shadow-sm',
            )}
          >
            {l.text}
          </span>
        </div>
      ))}
    </div>
  );
}

/** Who may dig a picked block, by process, each unit by the line it's on, the first choice first. */
function BlockWhy({ pick }: { pick: SchedulePickView }) {
  const by = new Map<string, SchedulePickView['diggers']>();
  for (const d of pick.diggers) by.set(d.process, [...(by.get(d.process) ?? []), d]);
  return (
    <div className="rounded-md border border-border px-2 py-1" data-slot="pit-why" data-words={pick.leaf.words.join(' › ')}>
      <div className="font-semibold">{pick.leaf.words.join(' › ')}</div>
      {by.size === 0 && <div className="text-muted-foreground">{pick.diggers_note ?? "No unit's path takes it."}</div>}
      {[...by].map(([process, ds]) => (
        <div key={process} className="flex flex-wrap gap-x-2" data-slot="pit-why-process" data-process={process}>
          <span className="text-muted-foreground">{process}:</span>
          {ds.map((d) => (
            <span key={`${d.unit}-${d.line}`} className={cn(d.first && 'font-semibold', d.left_out && 'line-through text-muted-foreground')}>
              {d.unit} {d.path_row === null ? '(open: no path names it)' : `line ${d.line}`}
              {d.first ? ', first choice' : ''}
              {d.added ? ', taken on by hand' : ''}
              {d.left_out ? ', left off by hand' : ''}
            </span>
          ))}
        </div>
      ))}
      {pick.diggers_note && by.size > 0 && <div className="text-muted-foreground">{pick.diggers_note}</div>}
    </div>
  );
}

/**
 * Across units (decision 12): a range a row, a unit a column, each cell the line it's on that unit's path. A cell opens
 * that unit's path with the line picked.
 */
export function AcrossUnits({ view, units, onOpen }: { view: ScheduleSetupView; units: readonly PathUnit[]; onOpen: (unit: string, row: number) => void }) {
  const { paths, why } = usePathsView(view);
  if (!paths) return <div className="text-muted-foreground" data-slot="across-units">{why ? `Across units waits for the check: ${why}` : 'Reading the paths…'}</div>;
  const across = acrossUnits(paths.lines, units.map((u) => u.name));
  if (across.rows.length === 0) return <div className="text-muted-foreground" data-slot="across-units">No path lines yet: a unit's Path tab writes them.</div>;
  const isUnit = new Set(units.map((u) => u.name.toLowerCase()));
  return (
    <div className="flex flex-col gap-2" data-slot="across-units" data-rows={across.rows.length} data-columns={across.columns.length}>
      <p className="text-muted-foreground">Each range a row, each unit a column: the line it is on that unit's path. A class's column holds the lines every unit of it shares. Click a line to open it.</p>
      <div className="overflow-auto">
        <table className="text-xs">
          <thead>
            <tr className="text-left text-muted-foreground">
              <th className="px-2 py-1 font-medium">Process</th>
              <th className="px-2 py-1 font-medium">Range</th>
              {across.columns.map((c) => (
                <th key={c} className={cn('px-2 py-1 text-center font-medium', !isUnit.has(c.toLowerCase()) && 'italic')}>
                  {c}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {across.rows.map((r) => (
              <tr key={`${r.process}|${r.place}`} className="border-t border-border" data-slot="across-row" data-place={r.place}>
                <td className="px-2 py-1 text-muted-foreground">{r.process}</td>
                <td className="px-2 py-1">{r.place}</td>
                {r.cells.map((cell, c) => (
                  <td key={across.columns[c]} className="px-2 py-1 text-center" data-slot="across-cell" data-unit={across.columns[c]} data-lines={cell.map((x) => x.line).join(',')}>
                    {cell.map((x) => (
                      <TextButton key={x.row} onClick={() => onOpen(across.columns[c], x.row - 1)} title={`Open ${across.columns[c]}'s path at this line`}>
                        {x.line}
                      </TextButton>
                    ))}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
