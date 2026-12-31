import { Download, Plus, SquareArrowOutUpRight, Trash2, Wrench } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { type ObjectSummary, plainTable, type PlainTableView, type SetupTableView } from '@/bridge';
import { ObjectMenu, ok, PageHead, refused, type Said, SaidLine, TextButton } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { FrameTools, FrameTop } from '@/workspace/Frame';
import { focusInput, openSchedule } from '@/workspace/scheduleSide';
import { onSideChange, sideNow } from '@/workspace/sideNow';
import { itemNow, onItem, poppedNow } from '@/workspace/tablesSide';
import { CalendarsCard, DowntimeCard } from './Calendars';
import { revisionsOf } from './objectsOnce';
import { csvOfRows } from './schedulePages';
import { rowsWritten } from './SetupGrid';
import { RibbonButton, RibbonGroup } from './TableRibbon';

/** A table as the plain grid it opens as (decision 0147): null for any other table, undefined until it's known. */
export function usePlainTable(id: string): { plain: PlainTableView | null | undefined; reload: () => Promise<PlainTableView | null> } {
  const { summary } = useWorkspace();
  const [plain, setPlain] = useState<PlainTableView | null | undefined>(undefined);
  const changed = revisionsOf(summary?.objects);
  const reload = async () => {
    const read = await plainTable(id);
    setPlain(read);
    return read;
  };
  useEffect(() => {
    let live = true;
    void plainTable(id)
      .then((p) => live && setPlain(p))
      // Not read: the table opens as any table does, and says why itself.
      .catch(() => live && setPlain(null));
    return () => {
      live = false;
    };
  }, [id, changed]);
  return { plain, reload };
}

/**
 * A calendars or downtime table on the Tables side (decision 0147): its rows, edited in place as on the Schedule side,
 * with buttons for rows only. None of a reserves table's (levels, dataflow, solids) apply; All table tools shows them.
 */
export function PlainTable({ table, plain, reload, head, tail, onDeleted, onFull }: { table: ObjectSummary; plain: PlainTableView; reload: () => Promise<PlainTableView | null>; head: ReactNode; tail: ReactNode; onDeleted: () => void; onFull: () => void }) {
  const { runRecord } = useWorkspace();
  const side = useSyncExternalStore(onSideChange, sideNow);
  const popped = useSyncExternalStore(onItem, poppedNow);
  const front = useSyncExternalStore(onItem, itemNow);
  const inFrame = popped || (side === 'tables' && front.section === 'case' && front.id === table.id);
  const [said, setSaid] = useState<Said | null>(null);
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const [row, setRow] = useState<number | null>(null);
  const t = plain.table;
  const part = t.part === 'downtime' ? 'downtime' : 'calendars';
  const picked = row !== null && row < t.rows.length ? row : null;

  // Every edit waits for the one before it, on the rows it left, so rows written whole never cross.
  const latest = useRef(t);
  latest.current = t;
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const write = (_: SetupTableView, next: (rows: string[][]) => string[][], more: string[] = []): Promise<boolean> => {
    const turn = queue.current.then(async () => {
      const outcome = await runRecord('table.set_rows', rowsWritten(latest.current, next, more));
      if (outcome.error) {
        setSaid(refused(outcome.error));
        return false;
      }
      setSaid(ok(`${outcome.record?.messages?.[0] ?? 'Written'}; one undo puts it back`));
      const read = await reload();
      if (read) latest.current = read.table;
      return true;
    });
    queue.current = turn.catch(() => undefined);
    return turn;
  };
  const edit = { write, say: setSaid };
  const onSchedule = (id: string) => {
    openSchedule(id);
    focusInput(part, table.id, id);
  };
  const saveCsv = () => {
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([csvOfRows(t.columns.map((c) => c.name), t.rows)], { type: 'text/csv' }));
    link.download = `${table.name}.csv`;
    link.click();
    URL.revokeObjectURL(link.href);
  };
  return (
    <div className="flex h-full min-h-0 flex-col text-xs" data-tool-panel="plain-table" data-table={table.id} data-part={part} data-rows={t.rows.length}>
      {inFrame && (
        <FrameTop inline={popped} slot="table-bar" data={{ table: table.id, view: 'plain' }}>
          <FrameTools
            slot="table-ribbon"
            data={{ tab: 'plain' }}
            start={
              <>
                {head}
                <ObjectMenu object={table} what="table" onDeleted={onDeleted} />
              </>
            }
            end={popped && tail}
          >
            <RibbonGroup name="Rows" className="flex-row items-center gap-0.5">
              {part === 'calendars' ? (
                <span ref={setSlot} className="contents" data-slot="plain-table-buttons" />
              ) : (
                <>
                  <RibbonButton icon={<Plus />} onClick={() => void write(t, (rows) => [...rows, t.columns.map(() => '')]).then((done) => done && setRow(t.rows.length))} title="A downtime row last in the table, to fill in" slot="downtime-new">
                    New downtime
                  </RibbonButton>
                  <RibbonButton icon={<Trash2 />} disabled={picked === null} onClick={() => picked !== null && void write(t, (rows) => rows.filter((_, k) => k !== picked))} title="Takes the picked row out" slot="downtime-remove">
                    Remove
                  </RibbonButton>
                </>
              )}
            </RibbonGroup>
            <RibbonGroup name="Table" className="flex-row items-center gap-0.5">
              <RibbonButton icon={<Download />} onClick={saveCsv} title="Its rows as a CSV file" slot="plain-csv">
                Save as CSV
              </RibbonButton>
              {plain.readers.length > 0 && (
                <RibbonButton icon={<SquareArrowOutUpRight />} onClick={() => onSchedule(plain.readers[0].id)} title={`This table on the Schedule side, with ${plain.readers[0].name}: the same rows, beside what the check says of them`} slot="plain-schedule">
                  On Schedule
                </RibbonButton>
              )}
              <RibbonButton icon={<Wrench />} onClick={onFull} title="This table with every table tool: its levels, fields and inputs, a calculated field, a pivot table or a chart" slot="plain-full">
                All table tools
              </RibbonButton>
            </RibbonGroup>
          </FrameTools>
        </FrameTop>
      )}
      <SaidLine said={said} oneLine className="shrink-0 px-3 pt-2" slot="plain-said" />
      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto p-3">
        <PageHead
          title={part === 'calendars' ? 'Calendars' : 'Downtime'}
          line={
            <span data-slot="plain-readers">
              {plain.readers.length === 0 ? (
                'No scenario reads it yet: one picks it in its Settings.'
              ) : (
                <>
                  Read by{' '}
                  {plain.readers.map((r, k) => (
                    <span key={r.id}>
                      {k > 0 && ', '}
                      <TextButton tone="primary" onClick={() => onSchedule(r.id)} title={`Open it with ${r.name} on the Schedule side`}>
                        {r.name}
                      </TextButton>
                    </span>
                  ))}
                  . A change here is theirs too.
                </>
              )}
            </span>
          }
        />
        {part === 'calendars' ? <CalendarsCard t={t} edit={edit} ribbonSlot={slot} /> : <DowntimeCard t={t} who={plain.who} edit={edit} picked={picked} onPick={setRow} />}
      </div>
    </div>
  );
}
