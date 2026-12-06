import { type DockviewApi, DockviewDefaultTab, type DockviewReadyEvent, DockviewReact, type IDockviewPanelHeaderProps, type IDockviewPanelProps, type SerializedDockview, themeDark, themeLight } from 'dockview-react';
import { BookOpen, PictureInPicture2, Plus, SquareArrowOutUpRight } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { ObjectMenu, PanelButton, PanelHead, refused, SAID_CLASS, type Said, SaidLine } from '@/design-system/kit';
import { cn } from 'cn';
import { type CaseHeadline, type ObjectSummary, setTableTabs, type TableListed, tablesList, tableTabs } from '@/bridge';
import { useWorkspace } from '@/workspace/context';
import { useLook } from '@/workspace/useLook';
import { closeTab, forgetPick, homeNow, isLibraryItem, itemNow, lastRunWords, LIBRARY_PREFIX, libraryRows, type ListRow, madeFromWords, nameOnOpen, onItem, openHome, openHomeTab, openItem, paramOf, popBack, popOut, poppedNow, setTabs, showParam, tabsNow, tableViewOf } from '@/workspace/tablesSide';
import { PortalRoot } from '@/design-system/portalRoot';
import { useCases } from './CasesBar';
import { Parameters } from './ParametersPanel';
import { ReservesCasePanel } from './ReservesCasePanel';
import { ReservesTable } from './ReservesTablePanel';
import { LibraryFileLine, LibraryItemView, OwnObjects, TableForms, TableName, useLibraryItems, useOwnObjects } from './TableItem';
import { AnalyseView } from './AnalyseView';
import { RangesView } from './RangesView';
import { BuildView } from './BuildView';
import { listedChecksWords } from './checks';
import { listedScheduleWords } from './scheduleReady';
import { HOME_TAB, setTablesDock, tabOf, tableOfTab } from './tableTabs';
import { looksFrom, looksToKeep, onLook } from './tableLook';

/** A new script being written, as Parameters names it. */
const NEW_SCRIPT = 'new-script';

/**
 * The Tables side (decision 0108; decision 0117, decisions 3 and 4), one panel filling the window: a dock of tabs, as
 * Design's panels are (0076). The Tables tab holds the front screen (the project's tables, + New table at the top), the
 * library and the schedule; a table opened from the list opens in a tab of its own, and opening it again goes to its tab.
 * Tabs drag side by side, each keeping its own view, filter and step. The tabs and their layout are kept with the
 * project; the pop-out window holds them the same way.
 */
export function TablesSidePanel() {
  const open = useSyncExternalStore(onItem, itemNow);
  const box = useRef<HTMLDivElement>(null);
  // In a window of its own (decision 0109): its menus and lists open on its page, not the main window's.
  const popped = useSyncExternalStore(onItem, poppedNow);
  const [page, setPage] = useState<HTMLElement | null>(null);
  useEffect(() => {
    const frame = requestAnimationFrame(() => setPage(popped ? (box.current?.ownerDocument.body ?? null) : null));
    return () => cancelAnimationFrame(frame);
  }, [popped]);
  return (
    <PortalRoot.Provider value={page}>
      <div ref={box} className="flex h-full min-h-0 flex-col text-xs" data-tool-panel="tables-side" data-section={open.section} data-item={open.id ?? ''}>
        <TablesDock />
      </div>
    </PortalRoot.Provider>
  );
}

/** Pops the Tables side out into a window of its own, or back. */
function WindowButton() {
  const popped = useSyncExternalStore(onItem, poppedNow);
  return (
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
}

const dockComponents = { home: HomeTab, table: TableTab };
const dockTabs = { fixed: (props: IDockviewPanelHeaderProps) => <DockviewDefaultTab {...props} hideClose /> };
const addHome = (api: DockviewApi) => api.addPanel({ id: HOME_TAB, component: 'home', tabComponent: 'fixed', title: 'Tables' });

/**
 * The dock of tabs. What's open lives in `tablesSide` (the ribbon, Find a command and the bench open things there); the
 * dock follows it, and a tab picked, closed or dragged in the dock is told back. Its layout is written to the project a
 * moment after it changes, and read again when another project opens.
 */
function TablesDock() {
  const { summary } = useWorkspace();
  const look = useLook();
  const [api, setApi] = useState<DockviewApi | null>(null);
  const tabs = useSyncExternalStore(onItem, tabsNow);
  const open = useSyncExternalStore(onItem, itemNow);
  // While the dock is made to match what's open, or laid out from the project, what it says is its own doing.
  const syncing = useRef(false);
  const [restored, setRestored] = useState<number | null>(null);
  const session = summary?.log.session ?? null;
  const tables = useMemo(() => new Map((summary?.objects ?? []).filter((o) => o.kind === 'table').map((o) => [o.id, o.name])), [summary]);
  const namesKey = [...tables].map(([id, n]) => `${id}:${n}`).join('\u0001');

  const ready = (e: DockviewReadyEvent) => {
    const dock = e.api;
    addHome(dock);
    dock.onDidActivePanelChange(({ panel: p }) => {
      if (syncing.current || !p) return;
      const table = tableOfTab(p.id);
      if (table) {
        if (itemNow().section !== 'case' || itemNow().id !== table) openItem('case', table);
      } else if (itemNow().section === 'case') openHomeTab();
    });
    dock.onDidRemovePanel((p) => {
      const table = tableOfTab(p.id);
      if (!syncing.current && table) closeTab(table);
    });
    setTablesDock(dock);
    setApi(dock);
  };

  // Another project open: its tabs as it kept them, or only the Tables tab.
  useEffect(() => {
    if (!api || session === null) return;
    let live = true;
    void tableTabs()
      .catch(() => null)
      .then((layout) => {
        if (!live) return;
        forgetPick();
        // Each table's look as kept (decision 0121, decision 12), before its tab opens on it.
        looksFrom(layout && typeof layout === 'object' ? (layout as { looks?: unknown }).looks : null);
        syncing.current = true;
        try {
          if (layout) {
            try {
              api.fromJSON(layout as SerializedDockview);
            } catch {
              api.clear();
            }
          } else for (const p of [...api.panels]) if (p.id !== HOME_TAB) p.api.close();
          if (!api.getPanel(HOME_TAB)) addHome(api);
          const ids = api.panels.flatMap((p) => tableOfTab(p.id) ?? []);
          setTabs(ids, tableOfTab(api.activePanel?.id ?? ''));
        } finally {
          syncing.current = false;
        }
        setRestored(session);
      });
    return () => {
      live = false;
    };
  }, [api, session]);

  // A table deleted, or gone with an undo: its tab closes.
  useEffect(() => {
    if (restored === null || restored !== session) return;
    for (const t of tabsNow()) if (!tables.has(t)) closeTab(t);
  }, [namesKey, restored]);

  // The dock made to match what's open: a tab for each table, the one asked for in front, each titled by its table.
  useEffect(() => {
    if (!api || restored !== session) return;
    syncing.current = true;
    try {
      for (const t of tabs) if (!api.getPanel(tabOf(t))) api.addPanel({ id: tabOf(t), component: 'table', params: { table: t }, title: tables.get(t) ?? 'Table' });
      for (const p of [...api.panels]) {
        const t = tableOfTab(p.id);
        if (t && !tabs.includes(t)) p.api.close();
      }
      for (const p of api.panels) {
        const name = tables.get(tableOfTab(p.id) ?? '');
        if (name && p.title !== name) p.api.setTitle(name);
      }
      const want = open.section === 'case' && open.id ? tabOf(open.id) : HOME_TAB;
      if (api.activePanel?.id !== want) api.getPanel(want)?.api.setActive();
    } finally {
      syncing.current = false;
    }
  }, [api, tabs, open, namesKey, restored]);

  // Kept with the project a moment after the layout changes (display state: saved with it, never a revision).
  useEffect(() => {
    if (!api || restored !== session) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // The tables' looks go with the layout, kept when either changes.
    const kept = () => {
      clearTimeout(timer);
      timer = setTimeout(() => void setTableTabs({ ...api.toJSON(), looks: looksToKeep() }).catch(() => undefined), 400);
    };
    const keep = api.onDidLayoutChange(kept);
    const keepLooks = onLook(kept);
    return () => {
      clearTimeout(timer);
      keep.dispose();
      keepLooks();
    };
  }, [api, restored]);

  return (
    <div className="min-h-0 flex-1" data-slot="table-tabs" data-tabs={tabs.length}>
      <DockviewReact components={dockComponents} tabComponents={dockTabs} onReady={ready} theme={look === 'dark' ? themeDark : themeLight} className="h-full" />
    </div>
  );
}

/** The Tables tab: the front screen, the library or the schedule, as last asked for. */
function HomeTab() {
  const { summary } = useWorkspace();
  const home = useSyncExternalStore(onItem, homeNow);
  const library = useLibraryItems();
  const libraryList = useMemo(() => libraryRows(summary?.objects ?? [], library.items.map((i) => ({ name: i.name, kind: i.body.kind === 'parameter_table' ? 'parameter table' : i.body.kind, revision: i.revision }))), [summary, library.items]);
  const byId = new Map((summary?.objects ?? []).map((o) => [o.id, o]));
  const shows = home.section;
  const id = shows === 'dataflows' ? (home.id && (home.id === NEW_SCRIPT || libraryList.some((r) => r.id === home.id)) ? home.id : (libraryList[0]?.id ?? null)) : home.id;
  const editorOn = shows === 'dataflows' && !isLibraryItem(id);
  // The editor is kept in the page once seen (its edits not yet saved), the rest made as asked.
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    if (editorOn && !seen) setSeen(true);
  }, [editorOn]);
  return (
    <div className="flex h-full min-h-0 flex-col text-xs" data-slot="tables-home-tab" data-section={shows} data-item={id ?? ''}>
      {shows === 'home' && <TablesHome />}
      {shows === 'schedule' && <BackLine title="Schedule" />}
      {shows === 'dataflows' && <BackLine title="Library" />}
      <div className={cn('flex min-h-0 flex-1', shows === 'home' && 'hidden')}>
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
          {shows === 'dataflows' && isLibraryItem(id) && id && <LibraryItemView key={id} name={id.slice(LIBRARY_PREFIX.length)} />}
          {shows === 'schedule' && <Schedule />}
          {seen && (
            <div className={cn('min-h-0 flex-1', !editorOn && 'hidden')}>
              <Parameters shown={editorOn ? id : null} list={false} />
            </div>
          )}
        </main>
      </div>
    </div>
  );
}

/**
 * A table's tab: its bar, and the table shown its own way (Build, grid, parameters, ranges, or its steps), each kept as it
 * was while another tab is in front. Its steps and its parameters stay in the page once opened, as they hold where you
 * were and any edit not yet saved.
 */
function TableTab({ params }: IDockviewPanelProps<{ table: string }>) {
  const { summary } = useWorkspace();
  const cases = useCases();
  const tableId = params.table;
  const table = summary?.objects.find((o) => o.id === tableId);
  const view = useSyncExternalStore(onItem, () => tableViewOf(tableId));
  const param = useSyncExternalStore(onItem, () => paramOf(tableId));
  const own = useOwnObjects(table?.id ?? null);
  const ownShown = own.find((o) => o.id === param)?.id ?? own[0]?.id ?? null;
  const [seen, setSeen] = useState<Set<'case' | 'params'>>(new Set());
  const keeps = view === 'recipe' ? 'case' : view === 'parameters' ? 'params' : null;
  useEffect(() => {
    if (keeps && !seen.has(keeps)) setSeen(new Set([...seen, keeps]));
  }, [keeps]);
  if (!table) return <Empty words="This table is gone." />;
  // The table is the whole tab (decision 0121, decision 1): its header line and ribbon, then the table, or what the
  // ribbon's Set up and Analyse open in its place until each becomes a sheet beside the table.
  return (
    <main className="flex h-full min-h-0 min-w-0 flex-col text-xs" data-slot="tables-item-view" data-table={table.id} data-view={view}>
      <ReservesTable
        tableId={table.id}
        picker={null}
        onDeleted={openHome}
        head={
          <>
            <AllTables />
            <TableName table={table} />
          </>
        }
        tail={<WindowButton />}
        forms={<TableForms table={table} />}
        other={
          <div className="flex min-h-0 min-w-0 flex-1 flex-col" data-slot="table-tab" data-table={table.id} data-view={view}>
            {view === 'build' && <BuildView table={table} />}
            {view === 'parameters' && <OwnObjects table={table.id} own={own} shown={ownShown} onShow={(o) => showParam(o, table.id)} />}
            {view === 'analyse' && <AnalyseView table={table} />}
            {view === 'ranges' && <RangesView table={table} />}
            {seen.has('case') && (
              <div className={cn('min-h-0 flex-1', view !== 'recipe' && 'hidden')}>
                {cases.heads.length > 0 && <ReservesCasePanel caseTable={table.id} />}
              </div>
            )}
            {seen.has('params') && (
              <div className={cn('min-h-0 flex-1', view !== 'parameters' && 'hidden')}>
                <Parameters shown={view === 'parameters' ? ownShown : null} list={false} />
              </div>
            )}
            {view === 'recipe' && !cases.heads.some((h) => h.table === table.id) && <Empty words="This table has no reserves dataflow, so no recipe to follow a step at a time." />}
            {view === 'parameters' && own.length === 0 && <Empty words="This table runs on nothing of its own yet: Add from library, or Use a template…." />}
          </div>
        }
      />
    </main>
  );
}

/** ‹ All tables: the Tables tab in front, on the front screen. */
function AllTables() {
  return (
    <button type="button" className="shrink-0 rounded px-1 py-0.5 text-muted-foreground hover:bg-accent hover:text-foreground" onClick={openHome} title="The Tables tab: every table of the project" data-slot="tables-home">
      ‹ All tables
    </button>
  );
}

/** A page's top line over the front screen: back, its title, and the window button. */
function BackLine({ title }: { title: string }) {
  return (
    <div className="flex shrink-0 items-center gap-2 border-b border-border px-2 py-1.5" data-slot="tables-back-line">
      <AllTables />
      <span className="font-semibold">{title}</span>
      <span className="ml-auto">
        <WindowButton />
      </span>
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
 * makes an empty table and opens it with its name ready to type over (decision 1); Use a template… on its bar makes it a
 * reserves table (workstream 2c). The library is a page of its own (question 1).
 */
function TablesHome() {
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
        <span className="ml-auto flex items-center gap-1">
          <PanelButton row onClick={() => openItem('dataflows')} title="Standard parameter tables, dataflows and recipes to add to a table; the project's own not yet a table's; and the scripts formulas load" data-slot="library-open">
            <BookOpen className="size-3" /> Library
          </PanelButton>
          <WindowButton />
        </span>
      </div>
      <SaidLine said={said} oneLine className="px-2 pt-1" slot="tables-home-said" />
      {error && <div className="px-3 py-2 text-destructive">{error}</div>}
      {tables && tables.length === 0 && (
        <div className="space-y-1 p-3 text-muted-foreground" data-slot="tables-none">
          <p className="font-semibold text-foreground">No tables yet.</p>
          <p>+ New table makes an empty one: its fields, inputs and steps are added on it, in any order. Use a template… on it makes it a reserves table from block solids.</p>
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
                <th className="px-2 py-1 font-semibold" title="Its checks, worked out now: a cross where one fails">
                  Checks
                </th>
                <th className="px-2 py-1 font-semibold" title="Whether a schedule can map it: levels it can follow, every node named once, coal tonnes and waste BCM, qualities carried by tonnes. Build's last part says each line">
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
                  <ChecksCell table={t} />
                  <ScheduleCell table={t} />
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

/** A table's checks on the list (0117, workstream 4b): a cross naming those failing, a question, a tick, or none. */
function ChecksCell({ table }: { table: TableListed }) {
  const c = listedChecksWords(table);
  return (
    <td className="max-w-72 px-2 py-1" title={c.words} data-slot="tables-row-checks" data-tone={c.tone}>
      <span className="flex items-center gap-1.5">
        {c.mark && <span className={cn('font-semibold', c.tone !== 'none' && SAID_CLASS[c.tone])}>{c.mark}</span>}
        <span className={cn('truncate', c.tone === 'refused' ? SAID_CLASS.refused : 'text-muted-foreground')}>{c.words}</span>
      </span>
    </td>
  );
}

/** Whether a schedule can map a table, on the list (0117, workstream 5b): a tick and its words, or orange naming what's missing. */
function ScheduleCell({ table }: { table: TableListed }) {
  const c = listedScheduleWords(table);
  return (
    <td className="max-w-72 px-2 py-1" title={c.words} data-slot="tables-row-schedule" data-tone={c.tone}>
      <span className="flex items-center gap-1.5">
        {c.mark && <span className={cn('font-semibold', c.tone !== 'none' && SAID_CLASS[c.tone])}>{c.mark}</span>}
        <span className={cn('truncate', c.tone === 'warning' ? SAID_CLASS.warning : 'text-muted-foreground')}>{c.words}</span>
      </span>
    </td>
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
