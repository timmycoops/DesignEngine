// The Schedule side's tree (decision 0130, S2), as Spry's: Inputs, shared by any scenario that picks them (the deposit,
// calendars, downtime, parameter tables, starting surfaces; dumps later), each with the scenarios that read it; then
// Scenarios, each opening out into its parts, a part shown in the dock under the view. A part carries the check's mark
// for the scenario open: a tick, or how many lines it has to fix. Right-click: New scenario on the head; open, Run,
// Copy, Rename and Delete on a scenario. New, Copy, Rename and Delete are also the ribbon's Scenarios group, across the
// top as on Design (Tim, 20 December); New and Copy open as forms under the head, Copy may swap any input on the way.
import { ChevronDown, ChevronRight } from 'lucide-react';
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { type CheckLineView, type ObjectSummary, type ScheduleResultsView, scheduleTableState, type ScheduleTreeView, scheduleTree, type TreeInput, type TreeScenario } from '@/bridge';
import { type Menu, ok, PanelButton, refused, RightClickMenu, type Said, SaidLine, Select, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { openItem } from '@/workspace/tablesSide';
import {
  checkNow,
  focusInput,
  focusNow,
  focusPart,
  isOpened,
  onCheck,
  onPicked,
  openedVersion,
  PART_WORDS,
  partOfCheck,
  pickSchedule,
  publishTree,
  SCENARIO_PARTS,
  type ScenarioPart,
  scheduleOwnerOf,
  toggleOpened,
} from '@/workspace/scheduleSide';
import { NewScheduleForm } from './SchedulePanel';

const ROLE_WORDS: Record<TreeInput['role'], string> = { deposit: 'Deposit', calendars: 'Calendars', downtime: 'Downtime', parameters: 'Parameters', surface: 'Surfaces' };
const ROLES: readonly TreeInput['role'][] = ['deposit', 'calendars', 'downtime', 'parameters', 'surface'];

/** A scenario's event log, if it has been run. */
export const ranOf = (objects: readonly ObjectSummary[], name: string) => objects.find((o) => o.kind === 'table' && o.attributes.schedule === name && (o.attributes['schedule table'] === 'output' || o.attributes['schedule table'] === 'events'));

/** Whether a run's table has changed since it ran (SS3): its events table names the table and the revision it read. */
const isOlder = (objects: readonly ObjectSummary[], events: ObjectSummary) => {
  const [table, revision] = [events.attributes['scheduled table'], events.attributes['scheduled revision']];
  if (typeof table !== 'string' || typeof revision !== 'number') return false;
  const now = objects.find((o) => o.id === table);
  return !!now && now.revision !== revision;
};

/** The tree, read again whenever an object changes; published for the Settings part's "also read by". */
function useTree(): ScheduleTreeView | null {
  const { summary } = useWorkspace();
  const [tree, setTree] = useState<ScheduleTreeView | null>(null);
  const changed = (summary?.objects ?? []).map((o) => `${o.id}:${o.revision}:${o.name}`).join(',');
  useEffect(() => {
    let live = true;
    scheduleTree()
      .then((t) => {
        if (!live) return;
        setTree(t);
        publishTree(t);
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [changed]);
  return tree;
}

/** The mark a part carries from the check: a tick, how many to fix, or a note that doesn't stop a run. */
function markOf(lines: readonly CheckLineView[], part: ScenarioPart): { mark: 'ok' | 'fix' | 'note' | ''; words: string; tip: string } {
  const mine = lines.filter((l) => partOfCheck(l) === part);
  if (mine.length === 0) return { mark: '', words: '', tip: '' };
  const fix = mine.filter((l) => !l.ok && l.refuses);
  const note = mine.filter((l) => !l.ok && !l.refuses);
  if (fix.length) return { mark: 'fix', words: String(fix.length), tip: fix.map((l) => `${l.title}: ${l.said}`).join('\n') };
  if (note.length) return { mark: 'note', words: '!', tip: note.map((l) => `${l.title}: ${l.said}`).join('\n') };
  return { mark: 'ok', words: '✓', tip: mine.map((l) => l.title).join('\n') };
}

/** The reporting periods' and fields' marks (0130, S4), from the open scenario's output: what can't be read, or how many fields. */
function reportMark(results: ScheduleResultsView | null, part: 'periods' | 'fields'): { mark: 'ok' | 'fix' | 'note' | ''; words: string; tip: string } {
  if (!results) return { mark: '', words: '', tip: '' };
  if (part === 'periods') return results.reporting_said ? { mark: 'note', words: '!', tip: `${results.reporting_said}; the default used meanwhile` } : { mark: '', words: '', tip: '' };
  if (results.fields_said.length) return { mark: 'note', words: '!', tip: results.fields_said.join('\n') };
  return { mark: '', words: results.fields.length ? String(results.fields.length) : '', tip: results.fields.map((f) => `${f.name}, by ${f.process}: ${f.rule}`).join('\n') };
}

/** A form the tree shows, asked for by the ribbon or a right-click: a new scenario, a copy of one, or one renamed. */
export type TreeForm = { kind: 'new' } | { kind: 'copy'; id: string } | { kind: 'rename'; id: string };

export function ScenarioTree({ picked, objects, results, say, form, onForm }: { picked: ObjectSummary | null; objects: readonly ObjectSummary[]; results: ScheduleResultsView | null; say: (said: Said | null) => void; form: TreeForm | null; onForm: (form: TreeForm | null) => void }) {
  const { runRecord, openTool } = useWorkspace();
  const tree = useTree();
  const focus = useSyncExternalStore(onPicked, focusNow);
  useSyncExternalStore(onPicked, openedVersion);
  const check = useSyncExternalStore(onCheck, checkNow);
  const making = form?.kind === 'new';
  const copying = form?.kind === 'copy' ? form.id : null;
  const renaming = form?.kind === 'rename' ? form.id : null;
  const setMaking = (on: boolean) => onForm(on ? { kind: 'new' } : null);
  const setCopying = (id: string | null) => onForm(id ? { kind: 'copy', id } : null);
  const setRenaming = (id: string | null) => onForm(id ? { kind: 'rename', id } : null);

  // The picked scenario's table out of date since it ran (0123, SS5), asked again as the project changes.
  const [tableSaid, setTableSaid] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    if (!picked) return setTableSaid(null);
    scheduleTableState(picked.id)
      .then((said) => live && setTableSaid(said))
      .catch(() => live && setTableSaid(null));
    return () => {
      live = false;
    };
  }, [picked?.id, objects]);

  const scenarios = tree?.scenarios ?? [];
  const idOf = useMemo(() => new Map(scenarios.map((s) => [s.name, s.id])), [scenarios]);
  const scenarioNamed = (id: string) => scenarios.find((s) => s.id === id) ?? null;

  const run = async (id: string) => {
    const outcome = await runRecord('schedule.run', { schedule: id });
    say(outcome.error ? refused(outcome.error) : ok(outcome.record?.messages?.[0] ?? 'Scheduled'));
  };
  const remove = async (id: string) => {
    const outcome = await runRecord('object.delete', { object: id });
    if (outcome.error) return say(refused(outcome.error));
    say(ok(`${outcome.record?.messages?.join('; ') || 'Deleted'}; one undo brings it back`));
    if (picked?.id === id) pickSchedule(null);
  };
  const rename = async (id: string, name: string) => {
    setRenaming(null);
    const s = scenarioNamed(id);
    if (!s || !name.trim() || name.trim() === s.name) return;
    const outcome = await runRecord('object.rename', { object: id, name: name.trim() });
    say(outcome.error ? refused(outcome.error) : ok(`${outcome.record?.messages?.[0] ?? `Renamed ${s.name} as ${name.trim()}`}; one undo puts it back`));
  };

  // An input picked: the deposit and parameter tables open on the Tables side; a calendar or downtime shows in the dock
  // through a scenario that reads it (the one open, if it does); a surface shows the settings that pick it.
  const openInput = (i: TreeInput) => {
    const through = picked && i.readers.includes(picked.name) ? picked.id : (idOf.get(i.readers[0] ?? '') ?? null);
    if (i.role === 'deposit') {
      openItem('case', i.id);
      return openTool('case');
    }
    if (i.role === 'parameters') {
      openItem('dataflows', i.id);
      return openTool('dataflows');
    }
    if (i.role === 'surface') return through && focusPart(through, 'settings');
    if (!through) return say(refused(`No scenario reads ${i.name} yet: pick it in a scenario's Settings`));
    focusInput(i.role, i.id, through);
  };

  const menuFor = (target: HTMLElement): Menu | null => {
    const at = target.closest<HTMLElement>('[data-scenario-id]');
    const s = at ? scenarioNamed(at.dataset.scenarioId ?? '') : null;
    if (s)
      return {
        kind: 'scenario',
        title: s.name,
        lines: [
          { label: 'Open its settings', act: () => focusPart(s.id, 'settings') },
          { label: 'Run', act: () => void run(s.id), tip: 'Runs it as it is set up; the check says first what stops it' },
          { label: 'Copy…', act: () => setCopying(s.id), tip: 'A copy of each part it owns; the same inputs, any swapped on the way' },
          'line',
          { label: 'Rename', act: () => setRenaming(s.id), tip: 'Its own tables and results follow it' },
          { label: 'Delete', act: () => void remove(s.id), tip: 'With its own tables and results; one undo brings them back' },
        ],
      };
    if (target.closest('[data-slot="scenarios-head"]')) return { kind: 'scenarios', title: 'Scenarios', lines: [{ label: 'New scenario', act: () => setMaking(true) }] };
    return null;
  };

  const end = results ? new Date(Date.parse(`${results.start.slice(0, 10)}T00:00:00Z`) + results.end_hour * 3_600_000) : null;
  const inputs = tree?.inputs ?? [];

  return (
    <RightClickMenu menuFor={menuFor}>
      <nav className="flex min-h-0 flex-1 flex-col overflow-auto p-2" aria-label="Inputs and scenarios" data-slot="schedule-list">
        <div className="flex items-baseline gap-1 px-1 pb-0.5 font-semibold" data-slot="inputs-head">
          Inputs <span className="text-[11px] font-normal text-muted-foreground">shared</span>
        </div>
        {ROLES.map((role) => {
          const mine = inputs.filter((i) => i.role === role);
          if (mine.length === 0) return null;
          return (
            <div key={role} className="flex flex-col" data-slot="inputs-group" data-role={role}>
              <span className="px-1 pt-0.5 text-[11px] text-muted-foreground">{ROLE_WORDS[role]}</span>
              {mine.map((i) => {
                const lit = focus.kind === 'input' && focus.id === i.id;
                return (
                  <button
                    key={`${role}:${i.id}`}
                    type="button"
                    className={cn('flex items-baseline gap-1 rounded px-2 py-0.5 text-left hover:bg-accent', lit && 'bg-selection text-primary')}
                    onClick={() => openInput(i)}
                    title={i.readers.length ? `Read by ${i.readers.join(', ')}: a change here marks ${i.readers.length === 1 ? 'it' : 'each'} out of date` : role === 'parameters' ? 'No scenario names it yet: a setup cell may name it, Area settings › lag_days' : 'Read by no scenario yet'}
                    data-slot="schedule-input"
                    data-role={role}
                    data-name={i.name}
                    data-readers={i.readers.length}
                  >
                    <span className="min-w-0 flex-1 truncate">{i.name}</span>
                    <span className="shrink-0 text-[11px] text-muted-foreground">{i.readers.length ? `read by ${i.readers.length}` : 'read by none'}</span>
                  </button>
                );
              })}
            </div>
          );
        })}
        {inputs.length === 0 && <div className="px-2 text-muted-foreground">None yet: a scenario's Settings picks them.</div>}
        <span className="px-2 py-0.5 text-[11px] text-muted-foreground opacity-60" title="The dump table comes with destination scheduling (the scheduler's stage B), an input like the others" data-slot="inputs-dumps">
          Dumps · later
        </span>

        <div className="mt-2 flex items-center gap-1 px-1 pb-0.5" data-slot="scenarios-head" title="New and Copy are on the ribbon; right-click: New scenario">
          <span className="flex-1 font-semibold">Scenarios</span>
        </div>
        {making && (
          <NewScheduleForm
            onMade={(id) => {
              setMaking(false);
              focusPart(id, 'settings');
            }}
            onCancel={() => setMaking(false)}
          />
        )}
        {copying && scenarioNamed(copying) && <CopyForm key={copying} from={scenarioNamed(copying) as TreeScenario} objects={objects} onDone={() => setCopying(null)} say={say} />}
        {scenarios.length === 0 && <div className="px-2 text-muted-foreground">None yet.</div>}
        {scenarios.map((s) => {
          const lit = s.id === picked?.id;
          const open = lit || isOpened(s.id);
          const events = ranOf(objects, s.name);
          const older = !!events && isOlder(objects, events);
          const lines = check && check.id === s.id ? check.lines : [];
          return (
            <div key={s.id} className="flex flex-col" data-scenario-id={s.id}>
              {renaming === s.id ? (
                <TextInput
                  autoFocus
                  label={`New name for ${s.name}`}
                  defaultValue={s.name}
                  className="mx-1"
                  onBlur={(e) => void rename(s.id, e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void rename(s.id, e.currentTarget.value);
                    if (e.key === 'Escape') {
                      e.preventDefault();
                      setRenaming(null);
                    }
                  }}
                  data-slot="scenario-rename"
                />
              ) : (
                <div className={cn('flex items-start rounded-md hover:bg-accent', lit && focus.kind === 'part' && 'bg-selection/60')}>
                  <button type="button" className="mt-1 shrink-0 px-0.5 text-muted-foreground" onClick={() => toggleOpened(s.id)} aria-label={open ? `Fold ${s.name}` : `Open out ${s.name}`} data-slot="scenario-fold">
                    {open ? <ChevronDown className="size-3" /> : <ChevronRight className="size-3" />}
                  </button>
                  <button type="button" className="flex min-w-0 flex-1 flex-col px-1 py-0.5 text-left" onClick={() => pickSchedule(s.id)} data-slot="schedule-item" data-name={s.name} data-lit={lit ? 'yes' : 'no'}>
                    <span className={cn('truncate font-semibold', lit && 'text-primary')}>{s.name}</span>
                    <span className="truncate text-muted-foreground">
                      {lit && results && end
                        ? `${results.units.length} units · ${results.tasks.start.length.toLocaleString()} tasks · done ${end.toLocaleDateString('en-AU', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })}`
                        : events
                          ? 'run'
                          : 'not run yet'}
                    </span>
                    {lit && tableSaid && (
                      <span className="truncate text-warning" data-slot="schedule-table-out-of-date" title={tableSaid}>
                        its table is out of date
                      </span>
                    )}
                    {older && (
                      <span className="truncate text-warning" data-slot="schedule-older" title="Its table has changed since it ran: Run again to schedule it as it is">
                        run on an older table
                      </span>
                    )}
                  </button>
                </div>
              )}
              {open &&
                SCENARIO_PARTS.map((part) => {
                  const on = lit && focus.kind === 'part' && focus.part === part;
                  const m = part === 'results' ? { mark: '' as const, words: s.results === 1 ? '' : s.results ? `${s.results} tables` : 'not run', tip: '' } : part === 'periods' || part === 'fields' ? reportMark(lit ? results : null, part) : markOf(lines, part);
                  const own = s.parts.find((p) => p.part === part);
                  const none = !!own && !own.id;
                  return (
                    <button
                      key={part}
                      type="button"
                      className={cn('ml-5 flex items-baseline gap-1 rounded px-2 py-0.5 text-left hover:bg-accent', on && 'bg-selection text-primary')}
                      onClick={() => focusPart(s.id, part)}
                      title={m.tip || (none ? `${PART_WORDS[part]}: none yet` : PART_WORDS[part])}
                      data-slot="scenario-part"
                      data-part={part}
                      data-scenario={s.name}
                      data-mark={m.mark}
                    >
                      <span className={cn('min-w-0 flex-1 truncate', none && 'text-muted-foreground')}>{PART_WORDS[part]}</span>
                      <span className={cn('shrink-0 text-[11px]', m.mark === 'fix' ? 'font-semibold text-destructive' : m.mark === 'note' ? 'text-warning' : m.mark === 'ok' ? 'text-ok' : 'text-muted-foreground')}>{none ? 'none' : m.words}</span>
                    </button>
                  );
                })}
            </div>
          );
        })}
      </nav>
    </RightClickMenu>
  );
}

/**
 * Copy scenario (0130, decision 9): its name, and the inputs it reads, each the same unless another is picked (another
 * calendar, next year's reserves, a new survey). What it owns is copied into it, its own from then on.
 */
function CopyForm({ from, objects, onDone, say }: { from: TreeScenario; objects: readonly ObjectSummary[]; onDone: () => void; say: (said: Said | null) => void }) {
  const { runRecord } = useWorkspace();
  const partId = (p: string) => from.parts.find((x) => x.part === p)?.id ?? '';
  const [name, setName] = useState(`${from.name} copy`);
  const [picks, setPicks] = useState<Record<string, string>>({ table: partId('table'), calendars: partId('calendars'), downtime: partId('downtime'), surface: partId('surface') });
  const [said, setSaid] = useState<Said | null>(null);
  const tables = objects.filter((o) => o.kind === 'table' && !o.objects_own && o.attributes.schedule === undefined && !scheduleOwnerOf(o, objects));
  const surfaces = objects.filter((o) => o.kind === 'surface');
  const owned = from.parts.filter((p) => p.owned && p.id).map((p) => p.part);
  const copy = async () => {
    const swapped = Object.fromEntries(Object.entries(picks).filter(([p, id]) => id && id !== partId(p)));
    const outcome = await runRecord('schedule.copy', { schedule: from.id, name: name.trim(), ...swapped });
    if (outcome.error) return setSaid(refused(outcome.error));
    const made = outcome.record?.outputs.find((o) => o.change === 'created' && o.name === name.trim());
    say(ok(`${outcome.record?.messages?.[0] ?? 'Copied'}; one undo takes it away`));
    onDone();
    if (made) focusPart(made.id, 'settings');
  };
  const row = (part: string, label: string, list: readonly ObjectSummary[]) => (
    <label className="flex items-center gap-1" data-slot="schedule-copy-input" data-part={part}>
      <span className="w-20 shrink-0 text-muted-foreground">{label}</span>
      <Select className="h-6 min-w-0 flex-1" aria-label={`The copy's ${label.toLowerCase()}`} value={picks[part] ?? ''} onChange={(e) => setPicks({ ...picks, [part]: e.target.value })}>
        {part !== 'table' && <option value="">none</option>}
        {list.map((o) => (
          <option key={o.id} value={o.id}>
            {o.name}
            {o.id === partId(part) ? ' (the same)' : ''}
          </option>
        ))}
      </Select>
    </label>
  );
  return (
    <div className="mx-1 my-1 flex flex-col gap-1.5 rounded-md border border-border p-2" data-slot="schedule-copy">
      <span className="font-semibold">Copy {from.name}</span>
      <TextInput label="The copy's name" value={name} onChange={setName} />
      <span className="text-muted-foreground" data-slot="schedule-copy-owned">
        Its own copy of {owned.length ? owned.join(', ') : 'nothing'}; no results until it runs. Shared, the same unless swapped:
      </span>
      {row('table', 'Dig from', tables)}
      {row('calendars', 'Calendars', tables)}
      {row('downtime', 'Downtime', tables)}
      {row('surface', 'Surface', surfaces)}
      <div className="flex gap-1">
        <PanelButton variant="default" disabled={!name.trim()} onClick={() => void copy()} data-slot="schedule-copy-make">
          Copy it
        </PanelButton>
        <PanelButton onClick={onDone}>Cancel</PanelButton>
      </div>
      <SaidLine said={said} />
    </div>
  );
}
