import { BookOpen, PictureInPicture2, Plus, SquareArrowOutUpRight } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { ObjectMenu, PanelButton, PanelHead, refused, type Said, SaidLine } from '@/design-system/kit';
import { cn } from 'cn';
import { type CaseHeadline, type ObjectSummary, type TableListed, tablesList } from '@/bridge';
import { useWorkspace } from '@/workspace/context';
import { isLibraryItem, itemNow, lastRunWords, LIBRARY_PREFIX, libraryRows, type ListRow, madeFromWords, nameOnOpen, onItem, openHome, openItem, paramNow, popBack, popOut, poppedNow, type Section, showParam, tableViewNow } from '@/workspace/tablesSide';
import { PortalRoot } from '@/design-system/portalRoot';
import { useCases } from './CasesBar';
import { Parameters } from './ParametersPanel';
import { ReservesCasePanel } from './ReservesCasePanel';
import { ReservesTable } from './ReservesTablePanel';
import { LibraryFileLine, LibraryItemView, OwnObjects, TableBar, useLibraryItems, useOwnObjects } from './TableItem';
import { RangesView } from './RangesView';
import { MakeTable } from './MakeTable';
import { BuildView } from './BuildView';

/** A new script being written, as Parameters names it. */
const NEW_SCRIPT = 'new-script';

/**
 * The Tables side (decision 0108; decision 0117, decision 3), one panel filling the window. It opens on the front screen:
 * the project's tables and nothing else, + New table at the top. A table opens over it, ‹ All tables going back; the
 * library is a page of its own, reached from the front screen. A table opens on its grid, with its recipe a step at a time
 * and its own parameters a switch away. The recipe and the parameters stay in the page once opened, as they hold where you
 * were and any edit not yet saved.
 */
export function TablesSidePanel() {
  const { summary } = useWorkspace();
  const cases = useCases();
  const open = useSyncExternalStore(onItem, itemNow);
  const library = useLibraryItems();
  const libraryList = useMemo(() => libraryRows(summary?.objects ?? [], library.items.map((i) => ({ name: i.name, kind: i.body.kind === 'parameter_table' ? 'parameter table' : i.body.kind, revision: i.revision }))), [summary, library.items]);
  const view = useSyncExternalStore(onItem, tableViewNow);
  const param = useSyncExternalStore(onItem, paramNow);
  const byId = new Map((summary?.objects ?? []).map((o) => [o.id, o]));
  const section = open.section;
  // The table open, if it's still there; asked for and gone, the front screen.
  const table = section === 'case' && open.id ? byId.get(open.id) : undefined;
  const shows: Section = section === 'case' && !table ? 'home' : section;
  const id = shows === 'dataflows' ? (open.id && (open.id === NEW_SCRIPT || libraryList.some((r) => r.id === open.id)) ? open.id : (libraryList[0]?.id ?? null)) : open.id;
  // Its own parameter tables and dataflows, the one shown in its Parameters.
  const own = useOwnObjects(table?.id ?? null);
  const ownShown = own.find((o) => o.id === param)?.id ?? own[0]?.id ?? null;
  const editorOn = (shows === 'dataflows' && !isLibraryItem(id)) || (shows === 'case' && view === 'parameters');
  const editorShows = shows === 'dataflows' ? id : shows === 'case' && view === 'parameters' ? ownShown : null;
  // The recipe and the parameters are kept in the page once seen (their place in a step, their edits), the rest made as asked.
  const [seen, setSeen] = useState<Set<'case' | 'params'>>(new Set());
  const keeps = shows === 'case' && view === 'recipe' ? 'case' : editorOn ? 'params' : null;
  useEffect(() => {
    if (keeps && !seen.has(keeps)) setSeen(new Set([...seen, keeps]));
  }, [keeps]);
  const caseShown = shows === 'case' ? (table?.id ?? null) : null;
  const box = useRef<HTMLDivElement>(null);
  // In a window of its own (decision 0109): its menus and lists open on its page, not the main window's.
  const popped = useSyncExternalStore(onItem, poppedNow);
  const [page, setPage] = useState<HTMLElement | null>(null);
  useEffect(() => {
    const frame = requestAnimationFrame(() => setPage(popped ? (box.current?.ownerDocument.body ?? null) : null));
    return () => cancelAnimationFrame(frame);
  }, [popped]);
  const windowButton = (
    <button
      type="button"
      className="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
      onClick={() => (popped ? popBack() : popOut())}
      title={popped ? 'Back into the main window' : 'Pop out into a window of its own, for a second monitor'}
      aria-label={popped ? 'Back into the main window' : 'Pop out'}
      data-slot="tables-pop"
      data-popped={popped ? 'yes' : 'no'}
    >
      {popped ? <PictureInPicture2 className="size-3.5" /> : <SquareArrowOutUpRight className="size-3.5" />}
    </button>
  );
  const back = <AllTables />;

  return (
    <PortalRoot.Provider value={page}>
      <div ref={box} className="flex h-full min-h-0 flex-col text-xs" data-tool-panel="tables-side" data-section={shows} data-item={id ?? ''}>
        {shows === 'home' && <TablesHome windowButton={windowButton} />}
        {shows === 'case' && table && <TableBar table={table} view={view} lead={back} tail={windowButton} />}
        {(shows === 'make' || shows === 'schedule') && <BackLine title={shows === 'make' ? 'Make a table from solids' : 'Schedule'} windowButton={windowButton} />}
        {shows === 'dataflows' && <BackLine title="Library" windowButton={windowButton} />}
        <div className="flex min-h-0 flex-1">
          {shows === 'dataflows' && (
            <nav className="flex w-56 shrink-0 flex-col overflow-auto border-r border-border bg-card py-1" aria-label="The library" data-slot="library-list">
              {libraryList.map((r) => (
                <ListItem key={`${r.section}:${r.id}`} row={r} lit={id === r.id} object={r.id ? byId.get(r.id) : undefined} />
              ))}
              <button type="button" className={cn('block w-full truncate py-0.5 pl-3 text-left text-muted-foreground hover:bg-accent hover:text-foreground', id === NEW_SCRIPT && 'bg-selection text-primary')} onClick={() => openItem('dataflows', NEW_SCRIPT)} data-slot="new-script">
                + New script
              </button>
              <LibraryFileLine />
              {library.error && <div className="px-3 text-[11px] text-destructive">{library.error}</div>}
            </nav>
          )}
          <main className="flex min-w-0 flex-1 flex-col" data-slot="tables-item-view">
            {shows === 'make' && <MakeTable />}
            {shows === 'case' && table && view === 'build' && <BuildView key={table.id} table={table} />}
            {shows === 'case' && table && view === 'grid' && <ReservesTable key={table.id} tableId={table.id} picker={null} onDeleted={openHome} />}
            {shows === 'case' && table && view === 'parameters' && <OwnObjects table={table.id} own={own} shown={ownShown} onShow={showParam} />}
            {shows === 'case' && table && view === 'ranges' && <RangesView table={table} />}
            {shows === 'dataflows' && isLibraryItem(id) && id && <LibraryItemView key={id} name={id.slice(LIBRARY_PREFIX.length)} />}
            {shows === 'schedule' && <Schedule />}
            {seen.has('case') && (
              <div className={cn('min-h-0 flex-1', !(shows === 'case' && view === 'recipe') && 'hidden')}>
                {cases.heads.length > 0 && <ReservesCasePanel caseTable={caseShown} />}
              </div>
            )}
            {seen.has('params') && (
              <div className={cn('min-h-0 flex-1', !editorOn && 'hidden')}>
                <Parameters shown={editorOn ? editorShows : null} list={false} />
              </div>
            )}
            {shows === 'case' && table && view === 'recipe' && !cases.heads.some((h) => h.table === table.id) && <Empty words="This table has no reserves dataflow, so no recipe to follow a step at a time." />}
            {shows === 'case' && table && view === 'parameters' && own.length === 0 && <Empty words="This table runs on nothing of its own yet: Add from library, or Make a table from solids." />}
          </main>
        </div>
      </div>
    </PortalRoot.Provider>
  );
}

/** ‹ All tables: back to the front screen. */
function AllTables() {
  return (
    <button type="button" className="shrink-0 rounded px-1 py-0.5 text-muted-foreground hover:bg-accent hover:text-foreground" onClick={openHome} title="Back to every table of the project" data-slot="tables-home">
      ‹ All tables
    </button>
  );
}

/** A page's top line over the front screen: back, its title, and the window button. */
function BackLine({ title, windowButton }: { title: string; windowButton: React.ReactNode }) {
  return (
    <div className="flex shrink-0 items-center gap-2 border-b border-border px-2 py-1.5" data-slot="tables-back-line">
      <AllTables />
      <span className="font-semibold">{title}</span>
      <span className="ml-auto">{windowButton}</span>
    </div>
  );
}

/** Every table, read again whenever an object changes. */
function useTablesList(): { tables: TableListed[] | null; error: string | null } {
  const { summary } = useWorkspace();
  const [tables, setTables] = useState<TableListed[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const changed = (summary?.objects ?? []).map((o) => `${o.id}:${o.revision}`).join(',');
  useEffect(() => {
    let current = true;
    void tablesList()
      .then((t) => current && (setTables(t), setError(null)))
      .catch((e) => current && setError(e instanceof Error ? e.message : String(e)));
    return () => {
      current = false;
    };
  }, [changed]);
  return { tables, error };
}

/**
 * The front screen (decision 0117, decision 3): the project's tables, a row each, and + New table at the top, which
 * makes an empty table and opens it with its name ready to type over (decision 1). Make a table from solids stays beside
 * it until it becomes the Reserves template (workstream 2c); the library is a page of its own (question 1).
 */
function TablesHome({ windowButton }: { windowButton: React.ReactNode }) {
  const { runRecord } = useWorkspace();
  const { tables, error } = useTablesList();
  const [said, setSaid] = useState<Said | null>(null);
  const [busy, setBusy] = useState(false);
  const newTable = async () => {
    setBusy(true);
    setSaid(null);
    try {
      const reply = await runRecord('table.new', {});
      const made = reply.record?.outputs.find((o) => o.change === 'created')?.id;
      if (reply.error || !made) throw new Error(reply.error ?? 'no table made');
      nameOnOpen(made);
      openItem('case', made);
    } catch (e) {
      setSaid(refused(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col" data-slot="tables-home-page">
      <div className="flex shrink-0 flex-wrap items-center gap-2 border-b border-border px-2 py-1.5">
        <span className="font-semibold">Tables</span>
        <PanelButton row variant="default" disabled={busy} onClick={() => void newTable()} title="An empty table, opened: add its fields, inputs and steps on it, in any order" data-slot="new-table">
          <Plus className="size-3" /> New table
        </PanelButton>
        <PanelButton row onClick={() => openItem('make')} title="Turn block solids into a reserves table, four questions in turn (decision 0116)" data-slot="make-table-open">
          Make a table from solids…
        </PanelButton>
        <span className="ml-auto flex items-center gap-1">
          <PanelButton row onClick={() => openItem('dataflows')} title="Standard parameter tables, dataflows and recipes to add to a table; the project's own not yet a table's; and the scripts formulas load" data-slot="library-open">
            <BookOpen className="size-3" /> Library
          </PanelButton>
          {windowButton}
        </span>
      </div>
      <SaidLine said={said} oneLine className="px-2 pt-1" slot="tables-home-said" />
      {error && <div className="px-3 py-2 text-destructive">{error}</div>}
      {tables && tables.length === 0 && (
        <div className="space-y-1 p-3 text-muted-foreground" data-slot="tables-none">
          <p className="font-semibold text-foreground">No tables yet.</p>
          <p>+ New table makes an empty one: its fields, inputs and steps are added on it, in any order. Make a table from solids asks four questions and makes a reserves table.</p>
        </div>
      )}
      {tables && tables.length > 0 && (
        <div className="min-h-0 flex-1 overflow-auto">
          <table className="w-full border-collapse" data-slot="tables-rows">
            <thead className="sticky top-0 bg-card text-left text-[11px] text-muted-foreground">
              <tr>
                <th className="px-3 py-1 font-semibold">Table</th>
                <th className="px-2 py-1 font-semibold">Levels</th>
                <th className="px-2 py-1 text-right font-semibold">Rows</th>
                <th className="px-2 py-1 font-semibold">Made from</th>
                <th className="px-2 py-1 font-semibold">Last run</th>
                <th className="px-2 py-1 font-semibold" title="Whether a schedule can map it: comes with the Build a table plan's workstream 5">
                  Schedule
                </th>
              </tr>
            </thead>
            <tbody>
              {tables.map((t) => (
                <tr key={t.id} className="cursor-pointer border-t border-border hover:bg-accent" onClick={() => openItem('case', t.id)} data-slot="tables-row" data-id={t.id} data-name={t.name} data-rows={t.rows} title={`Open ${t.name}`}>
                  <td className="px-3 py-1 font-semibold text-primary">{t.name}</td>
                  <td className="px-2 py-1 text-muted-foreground">{t.levels.length ? t.levels.join(' › ') : '–'}</td>
                  <td className="px-2 py-1 text-right tabular-nums">{t.rows.toLocaleString('en-AU')}</td>
                  <td className="px-2 py-1 text-muted-foreground">{madeFromWords(t)}</td>
                  <td className="px-2 py-1 text-muted-foreground">{lastRunWords(t.last_run_unix_ms)}</td>
                  <td className="px-2 py-1 text-muted-foreground">–</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

/** The figures a case carries on its row of the list, as its pill did: the case's headline, for a check to read. */
const FIGURES = ['insitu_coal', 'rom_coal', 'rom_waste', 'strip_ratio'] as const;

/** A row of the list: its name, and what it is beside it; the one open lit. */
function ListItem({ row, lit, head, object }: { row: ListRow; lit: boolean; head?: CaseHeadline; object?: ObjectSummary }) {
  const figures = head ? Object.fromEntries([['data-case', head.name], ['data-base', head.base ? 'yes' : 'no'], ...FIGURES.map((f) => [`data-${f}`, head[f] ?? ''])]) : {};
  const button = (
    <button
      {...figures}
      type="button"
      aria-current={lit ? 'true' : undefined}
      className={cn('flex w-full items-baseline gap-2 py-0.5 pr-2 pl-3 text-left hover:bg-accent', lit && 'bg-selection font-semibold text-primary')}
      onClick={() => openItem(row.section, row.id)}
      data-slot="tables-item"
      data-section={row.section}
      data-id={row.id ?? ''}
      data-name={row.name}
      title={row.name}
    >
      <span className="min-w-0 flex-1 truncate">{row.name}</span>
      {row.note && <span className="shrink-0 text-[10px] font-normal text-muted-foreground">{row.note}</span>}
    </button>
  );
  // A parameter table, dataflow or script lit: its menu beside it (rename, copy, delete), as the Parameters list had.
  if (!object || !lit) return button;
  return (
    <div className="flex items-center pr-1">
      {button}
      <ObjectMenu object={object} what={object.kind === 'dataflow' ? 'dataflow' : object.kind === 'script' ? 'script' : 'parameter table'} onDeleted={() => openItem(row.section, null)} />
    </div>
  );
}

/** The schedule's place on the Tables side, kept for the scheduler (0100). */
function Schedule() {
  return (
    <div className="flex min-h-0 flex-col" data-slot="tables-schedule">
      <PanelHead line="The schedule quantities a case's run gives, the last stop on the Tables side." />
      <div className="space-y-2 p-3 text-muted-foreground">
        <p>
          <span className="font-semibold text-foreground">Not built yet.</span> The scheduler (decision 0100) maps to a case's Scheduled folder: its quantities, never worked out again, so the scheduled totals equal the reserves. Its stage A waits for the Phase 4 gate.
        </p>
        <p>Until then, a case's Scheduled fields are in its reserves table under Results.</p>
      </div>
    </div>
  );
}

function Empty({ words }: { words: string }) {
  return <div className="p-3 text-muted-foreground">{words}</div>;
}
