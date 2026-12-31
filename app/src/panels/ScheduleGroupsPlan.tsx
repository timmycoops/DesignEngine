import { Eraser, FolderInput } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { type GroupingView, type ScheduleGroupsView, scheduleGroups } from '@/bridge';
import { cssColour } from '@/design-system/chart';
import { Check, ok, PanelButton, refused, RightClickMenu, type Said, Select, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { rlColour } from '@/viewport/rlColour';
import { useWorkspace } from '@/workspace/context';
import { useColourThis, useNameFills } from './ColourThis';
import { placesBy } from './colourSums';
import { numbered } from './format';
import { blockSaid, blocksIn, colouring, pickSaid, planBoxes, shownLeaves } from './scheduleGroups';

/** The Groups card's plan, worked out again whenever an object changes (`changed`, the objects' revisions). */
export function useGroupsPlan(schedule: string, changed: string): { plan: ScheduleGroupsView | null; error: string | null } {
  const [plan, setPlan] = useState<ScheduleGroupsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    scheduleGroups(schedule)
      .then((v) => live && (setPlan(v), setError(null)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [schedule, changed]);
  return { plan, error };
}

/** Each group's colour, its legend's (decision 0140): always for groups named by hand; for groups made along a strip, in
 * their hundreds, only while the solids are coloured by them, null meaning the few in turn that tell neighbours apart. */
export function useGroupFills(schedule: string, grouping: GroupingView | null): string[] | null {
  const { colouring: solids } = useWorkspace();
  const own = grouping !== null && (!grouping.made || placesBy(solids.held.rules ?? [], { from: 'grouping', schedule, name: grouping.name }).length > 0);
  const fills = useNameFills(own ? grouping.name : null, own ? grouping.groups : NO_GROUPS);
  return own ? fills : null;
}
const NO_GROUPS: readonly string[] = [];

const HEIGHT = 360;
const PAD = 10;
const swatch = (k: number, count: number) => {
  const [r, g, b] = rlColour((k + 0.5) / count).map(Math.round);
  return `rgb(${r} ${g} ${b})`;
};

/**
 * The Groups card's plan (decision 0122, D2c): the schedule's blocks in plan (strips across and blocks down where the
 * table has no solids), coloured by the grouping picked, the strings its rows name dashed over them, and what a block's
 * groups are on hover. A box dragged picks blocks (Shift adds); Put in group writes a range row for them
 * (`schedule.put_in_group`, one undo). The blocks in the view take the same colours when asked. Worked out again as the
 * setup changes (`useGroupsPlan`).
 */
export function GroupsPlan({ schedule, plan, error, say }: { schedule: string; plan: ScheduleGroupsView | null; error: string | null; say: (said: Said) => void }) {
  const { runRecord } = useWorkspace();
  const [by, setBy] = useState('');
  const [horizon, setHorizon] = useState<number | null>(null);
  const [picked, setPicked] = useState<number[]>([]);
  const [hover, setHover] = useState<number | null>(null);
  const [drag, setDrag] = useState<{ from: [number, number]; to: [number, number]; add: boolean } | null>(null);
  const [grouping, setGrouping] = useState('');
  const [group, setGroup] = useState('');
  const [width, setWidth] = useState(600);
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const seen = new ResizeObserver(() => setWidth(Math.max(200, el.clientWidth)));
    seen.observe(el);
    return () => seen.disconnect();
  }, []);

  const groupingNow = plan?.groupings.find((g) => g.name === by) ?? plan?.groupings[0] ?? null;
  const colours = useMemo(() => (plan && groupingNow ? colouring(plan, groupingNow) : null), [plan, groupingNow]);
  const boxes = useMemo(() => (plan ? planBoxes(plan) : null), [plan]);
  const leaves = useMemo(() => (plan ? shownLeaves(plan, horizon) : []), [plan, horizon]);
  // Plan to canvas: one scale both ways, y up.
  const fit = useMemo(() => {
    if (!boxes) return null;
    const [x0, y0, x1, y1] = boxes.bounds;
    const k = Math.min((width - 2 * PAD) / Math.max(x1 - x0, 1e-9), (HEIGHT - 2 * PAD) / Math.max(y1 - y0, 1e-9));
    const ox = PAD + (width - 2 * PAD - (x1 - x0) * k) / 2;
    const oy = PAD + (HEIGHT - 2 * PAD - (y1 - y0) * k) / 2;
    return { at: (x: number, y: number): [number, number] => [ox + (x - x0) * k, oy + (y1 - y) * k], back: (px: number, py: number): [number, number] => [x0 + (px - ox) / k, y1 - (py - oy) / k], k, said: JSON.stringify({ ox, oy, k, x0, y1 }) };
  }, [boxes, width]);

  const own = useGroupFills(schedule, groupingNow);
  const by3d = useColourThis()({ from: 'grouping', schedule, name: groupingNow?.name ?? '' });

  useEffect(() => {
    const c = canvas.current;
    const ctx = c?.getContext('2d');
    if (!c || !ctx || !plan || !boxes || !fit) return;
    const ratio = window.devicePixelRatio || 1;
    c.width = width * ratio;
    c.height = HEIGHT * ratio;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.clearRect(0, 0, width, HEIGHT);
    const none = cssColour(c, '--muted', '#eee');
    const line = cssColour(c, '--border', '#ddd');
    const ink = cssColour(c, '--foreground', '#222');
    const primary = cssColour(c, '--primary', '#b8860b');
    const fills = colours ? Array.from({ length: colours.count }, (_, k) => swatch(k, colours.count)) : [];
    const pickedSet = new Set(picked);
    boxes.boxes.forEach((b, k) => {
      if (!b) return;
      const [ax, ay] = fit.at(b[0], b[3]);
      const [bx, by2] = fit.at(b[2], b[1]);
      const leaf = leaves[k];
      const colour = colours && leaf >= 0 ? colours.leaf[leaf] : -1;
      ctx.fillStyle = colour >= 0 ? ((groupingNow && own?.[groupingNow.leaf_group[leaf]]) ?? fills[colour]) : none;
      ctx.fillRect(ax, ay, bx - ax, by2 - ay);
      if (bx - ax > 5 && by2 - ay > 5) {
        ctx.strokeStyle = line;
        ctx.lineWidth = 0.5;
        ctx.strokeRect(ax, ay, bx - ax, by2 - ay);
      }
    });
    // The picked over the rest, in the gold of what's picked.
    ctx.strokeStyle = primary;
    ctx.lineWidth = 2;
    for (const k of pickedSet) {
      const b = boxes.boxes[k];
      if (!b) continue;
      const [ax, ay] = fit.at(b[0], b[3]);
      const [bx, by2] = fit.at(b[2], b[1]);
      ctx.strokeRect(ax + 1, ay + 1, bx - ax - 2, by2 - ay - 2);
    }
    if (boxes.inPlan) {
      ctx.strokeStyle = ink;
      ctx.lineWidth = 1.5;
      ctx.setLineDash([5, 4]);
      for (const s of plan.strings) {
        ctx.beginPath();
        s.points.forEach((p, i) => {
          const [x, y] = fit.at(p[0], p[1]);
          if (i === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        });
        if (s.closed) ctx.closePath();
        ctx.stroke();
      }
      ctx.setLineDash([]);
    }
    if (drag) {
      ctx.fillStyle = cssColour(c, '--selection', 'rgba(200,160,0,0.2)');
      ctx.strokeStyle = primary;
      ctx.lineWidth = 1;
      const [x, y, w, h] = [Math.min(drag.from[0], drag.to[0]), Math.min(drag.from[1], drag.to[1]), Math.abs(drag.to[0] - drag.from[0]), Math.abs(drag.to[1] - drag.from[1])];
      ctx.fillRect(x, y, w, h);
      ctx.strokeRect(x, y, w, h);
    }
  }, [plan, boxes, fit, colours, leaves, picked, drag, width, own]);

  if (error) return <div className="mt-2 text-destructive">{error}</div>;
  if (!plan || !boxes || !fit) return <div className="mt-2 text-muted-foreground">Working out the groups…</div>;

  const pointAt = (e: React.PointerEvent): [number, number] => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const blockAt = (p: [number, number]) => {
    const [x, y] = fit.back(p[0], p[1]);
    const e = 0.5 / fit.k;
    return blocksIn(boxes.boxes, [x - e, y - e, x + e, y + e])[0] ?? null;
  };
  const finish = (to: [number, number]) => {
    if (!drag) return;
    const small = Math.abs(to[0] - drag.from[0]) < 3 && Math.abs(to[1] - drag.from[1]) < 3;
    const [a, b] = [fit.back(drag.from[0], drag.from[1]), fit.back(to[0], to[1])];
    const got = small ? [blockAt(to)].filter((k): k is number => k !== null) : blocksIn(boxes.boxes, [a[0], a[1], b[0], b[1]]);
    setPicked(drag.add ? [...new Set([...picked, ...got])] : got);
    setDrag(null);
  };
  const groupings = plan.groupings.map((g) => g.name);
  const groupingNameNow = grouping.trim() || groupingNow?.name || '';
  const put = async () => {
    const outcome = await runRecord('schedule.put_in_group', { schedule, grouping: groupingNameNow, group: group.trim(), blocks: picked.map((b) => plan.blocks[b]) });
    if (outcome.error) return say(refused(outcome.error));
    say(ok(`${outcome.record?.messages?.[0] ?? 'Put in the group'}; one undo puts it back`));
    setPicked([]);
  };

  return (
    <div className="mt-3 flex flex-col gap-1.5" data-slot="groups-plan" data-blocks={plan.blocks.length} data-in-plan={boxes.inPlan ? 'yes' : 'no'} data-picked={picked.length} data-colour-by={groupingNow?.name ?? ''}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-semibold">{boxes.inPlan ? 'In plan' : 'Strips across, blocks down'}</span>
        {groupings.length > 0 && (
          <>
            <span className="text-muted-foreground">colour by</span>
            <Select className="h-6 w-40" aria-label="The grouping the blocks are coloured by" value={groupingNow?.name ?? ''} onChange={(e) => setBy(e.target.value)} data-slot="groups-colour-by">
              {groupings.map((g) => (
                <option key={g} value={g}>
                  {g}
                </option>
              ))}
            </Select>
          </>
        )}
        {plan.horizons.length > 1 && (
          <Select className="h-6 w-32" aria-label="The seam or bench each block shows: its groups may differ by horizon" value={horizon === null ? '' : String(horizon)} onChange={(e) => setHorizon(e.target.value === '' ? null : Number(e.target.value))} data-slot="groups-horizon">
            <option value="">its first leaf</option>
            {plan.horizons.map((h, k) => (
              <option key={h} value={String(k)}>
                {h || 'the block'}
              </option>
            ))}
          </Select>
        )}
        {groupingNow && (
          <span className="ml-auto">
            <Check checked={by3d.on} onChange={by3d.act} label="Colour the table's block solids in the view by this grouping, a colour a group; the legend over the view changes or stops it" slot="groups-colour-view">
              Colour the blocks in the view
            </Check>
          </span>
        )}
      </div>
      {plan.refused && <div className="text-destructive" data-slot="groups-refused">{plan.refused}</div>}
      <div ref={box} className="relative w-full overflow-hidden rounded-md border border-border">
        <canvas
          ref={canvas}
          className="block cursor-crosshair touch-none"
          style={{ width, height: HEIGHT }}
          aria-label="The blocks: drag a box to pick them, Shift to add"
          data-slot="groups-canvas"
          data-fit={fit.said}
          onPointerDown={(e) => {
            const p = pointAt(e);
            try {
              (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
            } catch {
              // A pointer the window doesn't know (a test's): the drag still works while over the plan.
            }
            setDrag({ from: p, to: p, add: e.shiftKey });
          }}
          onPointerMove={(e) => {
            const p = pointAt(e);
            if (drag) setDrag({ ...drag, to: p });
            else setHover(blockAt(p));
          }}
          onPointerUp={(e) => finish(pointAt(e))}
          onPointerLeave={() => !drag && setHover(null)}
        />
      </div>
      <div className="min-h-4 truncate text-muted-foreground" data-slot="groups-hover">
        {hover !== null ? blockSaid(plan, hover, leaves[hover]) : 'Point at a block for its groups and the rows that set them; drag a box to pick blocks.'}
      </div>
      {colours && groupingNow && (
        <RightClickMenu menuFor={() => ({ kind: 'grouping', title: groupingNow.name, lines: [by3d.line] })}>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-muted-foreground" data-slot="groups-legend" data-groups={groupingNow.counts[0]} data-left={groupingNow.counts[2]}>
          {colours.legend.slice(0, 16).map((g) => (
            <span key={g.name} className="inline-flex items-center gap-1">
              <i className="inline-block size-2.5 rounded-sm" style={{ background: own?.[g.colour] ?? swatch(g.colour, colours.count) }} />
              <span className="text-foreground">{g.name}</span> {numbered(g.leaves, 'leaf', 'leaves')}
            </span>
          ))}
          <span>
            {groupingNow.name}: {colours.said}
          </span>
        </div>
        </RightClickMenu>
      )}
      <div className={cn('flex flex-wrap items-center gap-2 rounded-md border p-2', picked.length ? 'border-primary/40 bg-selection/40' : 'border-border')} data-slot="groups-pick">
        {picked.length === 0 ? (
          <span className="text-muted-foreground">Drag a box over blocks to pick them, then put them in a group: a range row in the fewest words, ahead of the grouping's rows so it wins.</span>
        ) : (
          <>
            <span className="font-medium">{pickSaid(plan, picked)}</span>
            <span className="text-muted-foreground">into</span>
            <TextInput size="sm" className="w-32" label="The grouping: one of the table's, or a new name" placeholder={groupingNow?.name ?? 'Area'} value={grouping} onChange={setGrouping} list="groups-groupings" />
            <datalist id="groups-groupings">
              {groupings.map((g) => (
                <option key={g} value={g} />
              ))}
            </datalist>
            <TextInput size="sm" className="w-32" label="The group they go in" placeholder="North" value={group} onChange={setGroup} />
            <PanelButton row variant="default" disabled={!group.trim() || !groupingNameNow} onClick={() => void put()} data-slot="groups-put" title="Writes a range row for the picked blocks into the Groups table (one undo)">
              <FolderInput className="size-3" /> Put in group
            </PanelButton>
            <PanelButton row onClick={() => setPicked([])} title="Pick nothing">
              <Eraser className="size-3" /> Clear
            </PanelButton>
          </>
        )}
      </div>
    </div>
  );
}
