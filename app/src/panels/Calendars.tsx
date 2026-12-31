import { CalendarPlus, FileUp, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { type RecordsReport, recordsPreview, type SetupTableView, type UpdateRecordsParams } from '@/bridge';
import { Choice, ok, PanelButton, refused, SaidLine, Select, TextButton, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { numbered, periodWords as monthWords } from './format';
import type { PathEdit } from './SchedulePath';
import { allRows, colIndex, countOf, lastRowOf, monthOf, namesOf, operatingDay, rowOf, rowsWhere, same, SetupGrid } from './SetupGrid';
import { RibbonButton } from './TableRibbon';

type Edit = Pick<PathEdit, 'write' | 'say'>;

/**
 * A calendars table: a bar a month for each calendar, then its rows, one calendar's or all; rows read from a CSV or filled
 * a month at a time by the buttons it puts in `ribbonSlot`. `users`, the units on a calendar, where the page knows them.
 */
export function CalendarsCard({ t, users, edit, ribbonSlot }: { t: SetupTableView; users?: (calendar: string) => string[]; edit: Edit; ribbonSlot: HTMLElement | null }) {
  const [only, setOnly] = useState('All');
  const [box, setBox] = useState<'csv' | 'fill' | null>(null);
  const names = namesOf(t);
  const shown = only === 'All' ? names : [only];
  const rows = allRows(t)
    .filter((i) => only === 'All' || same(t.rows[i][colIndex(t, 'calendar')], only))
    .sort((a, b) => (t.rows[a][colIndex(t, 'calendar')] + t.rows[a][colIndex(t, 'from')]).localeCompare(t.rows[b][colIndex(t, 'calendar')] + t.rows[b][colIndex(t, 'from')]));
  return (
    <div className="flex flex-col gap-1" data-slot="calendars-body">
      <p className="text-muted-foreground">{`${numbered(t.rows.length, 'row')}, ${numbered(names.length, 'calendar')}. A row a calendar a date, as many dates as wanted: each holds from its date to the next of its calendar. A unit names its calendar.`}</p>
      {ribbonSlot &&
        createPortal(
          <>
            <RibbonButton icon={<FileUp />} pressed={box === 'csv'} onClick={() => setBox(box === 'csv' ? null : 'csv')} title="Rows read from a CSV, matched on calendar and from, what it would change said before anything's written" slot="calendars-csv">
              Read a CSV…
            </RibbonButton>
            <RibbonButton icon={<CalendarPlus />} pressed={box === 'fill'} onClick={() => setBox(box === 'fill' ? null : 'fill')} title="A row on the first of each month for a calendar, each a copy of its last row, to edit" slot="calendars-fill">
              Fill dates…
            </RibbonButton>
          </>,
          ribbonSlot,
        )}
      <div className="flex flex-wrap items-center gap-2">
        <span className="ml-auto">
          <Choice value={only} options={['All', ...names]} onChange={setOnly} label="Show one calendar, or all" />
        </span>
      </div>
      {box === 'csv' && <ReadCalendars t={t} edit={edit} onDone={() => setBox(null)} />}
      {box === 'fill' && <FillDates t={t} names={names} first={only === 'All' ? (names[0] ?? '') : only} edit={edit} onDone={() => setBox(null)} />}
      <MonthStrips t={t} names={shown} />
      <SetupGrid t={t} rows={rows} edit={edit} fresh={() => lastRowOf(t, only === 'All' ? (names[0] ?? '') : only, {})} addLabel="+ From a date" extra={operatingDay} />
      {users && <div className="mt-2 text-muted-foreground" data-slot="calendars-used-by">Used by: {names.map((c) => `${c} → ${users(c).join(', ') || 'no unit'}`).join(' · ')}</div>}
    </div>
  );
}

/** A calendars CSV read in: matched on calendar and from, what it would change said before anything's written. */
function ReadCalendars({ t, edit, onDone }: { t: SetupTableView; edit: Edit; onDone: () => void }) {
  const { runRecord } = useWorkspace();
  const file = useRef<HTMLInputElement>(null);
  const [csv, setCsv] = useState<{ name: string; text: string } | null>(null);
  const [mode, setMode] = useState<'update' | 'named' | 'all'>('update');
  const [report, setReport] = useState<RecordsReport | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const params: UpdateRecordsParams | null = csv ? { target: { of: 'table', table: t.id }, csv: csv.text, key: ['calendar', 'from'], mode: 'update', add: true, remove: mode === 'all' ? 'all' : mode === 'named' ? { within: 'calendar' } : null } : null;
  const ask = csv ? `${csv.name}:${csv.text.length}:${mode}:${t.id}` : '';
  useEffect(() => {
    if (!params) return setReport(null);
    let live = true;
    recordsPreview(params)
      .then((r) => live && (setReport(r), setProblem(null)))
      .catch((e) => live && (setReport(null), setProblem(String(e))));
    return () => {
      live = false;
    };
    // `ask` stands for the file, the mode and the table.
  }, [ask]);
  const read = async () => {
    if (!params) return;
    const outcome = await runRecord('table.update_records', params as unknown as Record<string, unknown>);
    if (outcome.error) return edit.say(refused(outcome.error));
    edit.say(ok(`${outcome.record?.messages?.[0] ?? 'Read in'}; one undo puts it back`));
    onDone();
  };
  const blocked = !report || report.refused.length > 0 || report.changed + report.added + report.removed === 0;
  const MODES = { update: 'Update and add', named: 'Replace the calendars it names', all: 'Replace the whole table' } as const;
  return (
    <div className="mt-2 flex flex-col gap-1.5 rounded-md border border-primary/40 bg-selection/40 p-2" data-slot="calendars-read">
      <div className="flex flex-wrap items-center gap-2">
        <input ref={file} type="file" accept=".csv,text/csv" className="hidden" aria-label="The calendars CSV" onChange={(e) => void e.target.files?.[0]?.text().then((text) => setCsv({ name: e.target.files?.[0]?.name ?? 'file', text }))} />
        <PanelButton row onClick={() => file.current?.click()} title="A header of calendar, from, and any of hours, availability, utilisation, count, note; a row a calendar a date">
          <FileUp className="size-3" /> {csv ? csv.name : 'Choose a CSV…'}
        </PanelButton>
        <Choice value={mode} options={['update', 'named', 'all'] as const} labels={MODES} onChange={setMode} label="Update and add: rows matched on calendar and from take the file's values (a blank cell leaves one) and new dates are added. Replace the calendars it names: those take exactly the file's rows. Replace the whole table: it takes exactly the file's rows." />
        <TextButton className="ml-auto" onClick={onDone}>
          <X className="size-3" />
        </TextButton>
      </div>
      {problem && <SaidLine said={refused(problem)} />}
      {report && (
        <div className="flex flex-wrap items-center gap-2" data-slot="calendars-read-report" data-changed={report.changed} data-added={report.added} data-removed={report.removed}>
          {report.refused.length > 0 ? (
            <SaidLine said={refused(report.refused.join(' '))} />
          ) : (
            <span>
              {report.rows} rows read: <b>{report.changed} values changed, {report.added} dates added{report.removed ? `, ${report.removed} removed` : ''}</b>
            </span>
          )}
          <PanelButton row variant="default" className="ml-auto" disabled={blocked} onClick={() => void read()} data-slot="calendars-read-go">
            Read it in
          </PanelButton>
        </div>
      )}
    </div>
  );
}

/** A row on the first of each month for a calendar, each a copy of its last row, to edit. */
function FillDates({ t, names, first, edit, onDone }: { t: SetupTableView; names: string[]; first: string; edit: Edit; onDone: () => void }) {
  const [calendar, setCalendar] = useState(first);
  const [from, setFrom] = useState('');
  const [to, setTo] = useState('');
  const go = async () => {
    const [a, b] = [monthOf(from), monthOf(to)];
    if (!a || !b || b < a) return edit.say(refused('From and to are months, yyyy-mm, to no earlier than from'));
    const have = new Set(rowsWhere(t, 'calendar', calendar).map((i) => t.rows[i][colIndex(t, 'from')]));
    const added: string[][] = [];
    for (let m = a; m <= b; m++) {
      const day = `${Math.floor(m / 12)}-${String((m % 12) + 1).padStart(2, '0')}-01`;
      if (!have.has(day)) added.push(rowOf(t, { ...lastRowOf(t, calendar, {}), from: day }));
    }
    if (!added.length) return edit.say(refused(`${calendar} has a row on each of those months already`));
    if (await edit.write(t, (rows) => [...rows, ...added])) onDone();
  };
  return (
    <div className="mt-2 flex flex-wrap items-center gap-2 rounded-md border border-primary/40 bg-selection/40 p-2" data-slot="calendars-fill-box">
      A row on the first of each month for
      <Select className="h-6 w-32" aria-label="The calendar" value={calendar} onChange={(e) => setCalendar(e.target.value)}>
        {names.map((n) => (
          <option key={n} value={n}>
            {n}
          </option>
        ))}
      </Select>
      from
      <TextInput size="sm" className="w-20" label="The first month, yyyy-mm" placeholder="yyyy-mm" value={from} onChange={setFrom} />
      to
      <TextInput size="sm" className="w-20" label="The last month, yyyy-mm" placeholder="yyyy-mm" value={to} onChange={setTo} />
      , each a copy of its last row
      <PanelButton row variant="default" onClick={() => void go()}>
        Add the rows
      </PanelButton>
      <TextButton className="ml-auto" onClick={onDone}>
        <X className="size-3" />
      </TextButton>
    </div>
  );
}

/** Each calendar's operating hours a day along three years from its first date, a bar a month, the count included. */
function MonthStrips({ t, names }: { t: SetupTableView; names: string[] }) {
  const firstYear = Math.min(...t.rows.map((r) => Number(r[colIndex(t, 'from')]?.slice(0, 4))).filter((y) => y > 1900));
  if (!Number.isFinite(firstYear) || names.length === 0) return null;
  const top = Math.max(1, ...t.rows.map((r) => operatingDay.value(r, t) * countOf(r, t)));
  return (
    <div className="mt-2 grid grid-cols-[5rem_1fr] items-end gap-x-2 gap-y-1" data-slot="calendar-strips">
      <span />
      <span className="grid grid-cols-3 text-xs text-muted-foreground">
        {[0, 1, 2].map((k) => (
          <span key={k}>{firstYear + k}</span>
        ))}
      </span>
      {names.map((n) => {
        const own = rowsWhere(t, 'calendar', n)
          .map((i) => t.rows[i])
          .sort((a, b) => a[colIndex(t, 'from')].localeCompare(b[colIndex(t, 'from')]));
        return [
          <span key={`${n}-name`} className="truncate text-muted-foreground">
            {n}
          </span>,
          <span key={`${n}-strip`} className="grid h-6 grid-cols-[repeat(36,1fr)] items-end gap-px rounded-sm bg-muted/40 p-px">
            {Array.from({ length: 36 }, (_, m) => {
              const day = `${firstYear + Math.floor(m / 12)}-${String((m % 12) + 1).padStart(2, '0')}-15`;
              const r = [...own].reverse().find((x) => x[colIndex(t, 'from')] && x[colIndex(t, 'from')] <= day);
              const h = r ? operatingDay.value(r, t) * countOf(r, t) : 0;
              return <i key={m} className="block rounded-[1px] bg-foreground/60" style={{ height: `${Math.min(100, (h / top) * 100)}%` }} title={`${monthWords(day.slice(0, 7))}: ${h.toFixed(1)} operating h a day`} />;
            })}
          </span>,
        ];
      })}
    </div>
  );
}

/** A downtime table: a row a time lost, to one of `who` (the calendars, classes and units there are). */
export function DowntimeCard({ t, who, edit, picked = null, onPick }: { t: SetupTableView; who: string[]; edit: Edit; picked?: number | null; onPick?: (row: number) => void }) {
  return (
    <div className="flex flex-col gap-1" data-slot="downtime-body">
      <p className="text-muted-foreground">Each row to a calendar (every unit on it), a class, a unit or the wash plant, from and to a day (both in), hours lost a day or empty for the whole day.</p>
      <SetupGrid t={t} rows={allRows(t)} edit={edit} choices={{ who: ['', ...who] }} addLabel="+ Downtime" picked={picked} onPick={onPick} />
    </div>
  );
}
