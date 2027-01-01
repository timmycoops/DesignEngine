import { BarChart3, Bookmark, CircleAlert, ChevronDown, ChevronRight, Columns3, Download, FileText, FileUp, Filter, Focus, FolderInput, Footprints, GitCompare, Keyboard, Layers, ListChecks, ListTree, MousePointerSquareDashed, Plus, Scale, Settings2, Sigma, SlidersHorizontal, Table2, Undo2, Workflow, X } from 'lucide-react';
import { Fragment, type KeyboardEvent as ReactKeyboardEvent, type ReactNode, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { ReservesBalance } from './ReservesBalanceView';
import { type Breakdown, type ByPeriod, type CalculatedColumn, type ChangedSince, type ColourBy, type Grid, type GridColumn, type GridRow, reservesBreakdown, reservesChanged, reservesFilterRows, reservesNodeOf, reservesRerunParams, reservesSolids, reservesTree, type ReservesNode, tableGrid, type TableListed, tablesList, type TraceOn } from '@/bridge';
import { type When, whenText } from '@/filters';
import { CellInput, Check, Choice, FilterInput, GroupBy, type Menu, type MenuLine, ObjectMenu, PanelButton, refused, RightClickMenu, type Said, SaidLine, saidOfError, Select, TextButton, TextInput, ok, warning } from '@/design-system/kit';
import { Button } from '@/design-system/ui/button';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { asPutBack, breakdownCsv, cellText, childWords, nodeAt, nodeCalled, nodeLead, nodeSummary, plural, soleTop, columnsOnScreen, columnsShown, columnsSorted, fieldRows, fieldRowTsv, nodeKey, findNode, followSaid, type Isolation, isolation, nodeForLeaf, openedDownTo, openedTo, sameNodeIn, samePath, startsWith } from './reservesTable';
import { FrameGroups, FrameRight, FrameRun, FrameSaid, FrameTools, FrameTop } from '@/workspace/Frame';
import { onSideChange, sideNow } from '@/workspace/sideNow';
import { itemNow, onItem, onPickNode, openItem, pickedNodeNow, pickNode, poppedNow, setTableView, tableViewOf } from '@/workspace/tablesSide';
import { ColourDot, ColourThisButton, useColourThis, useColumnColours } from './ColourThis';
import { materialIn } from './colourSums';
import { fmt, numbered, unitName } from './format';
import { TableGrid } from './TableGridView';
import { UpdateRecords } from './UpdateRecords';
import { CalculatedEditor } from './CalculatedEditor';
import { FromSchedule } from './FromSchedule';
import { onFieldsAsk, takeFieldsAsk } from './fieldsAsk';
import { onGridAsk, onlyRange, rangeAlone, takeGridAsk, withRanges } from './ranges';
import { useTableRanges } from './RangesView';
import { AnalyseChart, useTableAnalyse } from './AnalyseView';
import { gridViewParams } from './analyse';
import { EVERY_WORDS, pathBelow, pickedOn } from './periodSplit';
import { useReadAgain, useScenarios } from './scriptNames';
import { WhenDug } from './WhenDug';
import { changedWords, type Entry, gridCsv, groupsKept, needsBasis, nextSort, readEntry, type Sort, toggleOpen as toggleGroup } from './tableGrid';
import { type Across, type Fields, lookOf, onLook, openSheet, type Sheet, type Show, setLook, toggleSheet } from './tableLook';
import { RibbonButton, RibbonGroup, RibbonRow, type RibbonTab, TABLE_GROUPS } from './TableRibbon';
import { askTableForm, TABLE_FORMS, type TableForm, useOwnObjects, useTableForm } from './TableItem';
import { TableSheets } from './TableSheets';
import { CaseRun } from './CaseRun';
import { Words } from './ScheduleTrucks';
import { runTableSteps } from './tableRun';
import { forgetRun, onRuns, runOf } from './tableRuns';
import { cellDiffs, changedNodes, diffText, leavesChanged, runLine as runChangedLine } from './runDiff';

/**
 * The reserves table (decision 0075, workstream 5a of 0070), read the way a Spry table reads (decision 0121, decision 4):
 * a node picked in the tree on the left, its fields down the page by folder (Imported, Insitu, Loss, Dilution, ROM,
 * Scheduled, …) and across its leaves or its children, then its total. Read down a column for one node from Imported to
 * Scheduled, across a row for a field broken down. Every value is the engine's add-up of the table's leaves by the
 * field's own rule.
 */

const FIELDS: readonly Fields[] = ['key', 'all'];
// Across a node: every leaf under it top of the stack to the bottom, no subtotals between (Tim, 16 November 2026), or its
// children, each opening to its own.
const ACROSS: readonly Across[] = ['leaves', 'children'];
const ACROSS_LABELS: Record<Across, string> = { leaves: 'Leaves', children: 'Children' };
// The node broken down, fields down the page (decision 0121, decision 4), the table as a grid of its leaves grouped
// (Tables and scripts plan, decision 1), or its balance of coal and waste (decision 0086).
const SHOW_LABELS: Record<Show, string> = { breakdown: 'Breakdown', grid: 'Grid', balance: 'Balance', chart: 'Chart' };
/** A column across is this wide, so only those on screen need drawing (decision 0121, question 1). */
const COLUMN_WIDTH = 104;
const FIELD_WIDTH = 224;
/** The tree's width beside the breakdown (`w-52`). */

const keyOf = (path: string[]) => path.join('\u0001');

/**
 * One table, the whole of its tab (decision 0121): its header line, its ribbon, and the table under them, the tree of
 * nodes on the left. `picker` is a Table list shown at the head of the tree, where the table is picked there; `head` and
 * `tail` start and end the header line (‹ All tables and the name; the window button); `forms` open under the ribbon;
 * `other` is what the tab shows in place of the table while Build, Parameters, Analyse, Ranges or the steps are open.
 * `onDeleted` says the table went from its menu.
 */
export function ReservesTable({
  tableId,
  picker,
  onDeleted,
  head,
  tail,
  forms,
  other,
}: {
  tableId: string;
  picker: ReactNode;
  onDeleted: () => void;
  head?: ReactNode;
  tail?: ReactNode;
  forms?: ReactNode;
  other?: ReactNode;
}) {
  const { summary, selection, setSelection, openNotebook, followInNotebook, zoomTo, setObjectsVisible, setLayersVisible, setReservesFilter, runRecord, undoTo } = useWorkspace();
  const last = selection[selection.length - 1] ?? null;
  const table = useMemo(() => (summary?.objects ?? []).find((o) => o.kind === 'table' && o.id === tableId) ?? null, [summary, tableId]);

  // The solids coloured by one of its fields (decision 0140), coal's or waste's its own half where the two are apart.
  const byField = (column: string): ColourBy => ({ from: 'field', table: tableId, column });
  const colourThis = useColourThis();
  const colourLine = (column: string) => colourThis(byField(column), materialIn(column)).line;
  const colours = useColumnColours(byField);

  const [tree, setTree] = useState<ReservesNode | null>(null);
  const [expanded, setExpanded] = useState<Set<string>>(new Set([keyOf([])]));
  // How the table looks, saved with the project (decision 0121, decision 12): what's shown, across, the total, the node.
  const look = useSyncExternalStore(onLook, () => lookOf(tableId));
  // A table of one pit opens on the pit, the tree with no "All" above it (Tim, 8 December, beside the prototype).
  const top = soleTop(tree);
  const node = look.node.length === 0 && top ? top.path : look.node;
  const formNow = useTableForm(tableId);
  const setNode = (path: string[]) => setLook(tableId, { node: path });
  const view = look.show;
  const across = look.across;
  const setAcross = (a: Across) => setLook(tableId, { across: a });
  const fields = look.fields;
  const setFields = (f: Fields) => setLook(tableId, { fields: f });
  const follow = look.follow;
  const folded = useMemo(() => new Set(look.folded), [look.folded]);
  const hidden = useMemo(() => new Set(look.hidden), [look.hidden]);
  /** Build, Parameters, Analyse, Ranges or the steps open in place of the table, till the ribbon's View goes back. */
  const tableView = useSyncExternalStore(onItem, () => tableViewOf(tableId));
  // Only a table's own tab shows something else in its place; the docked Reserves table panel always shows the table.
  const onTable = other === undefined || tableView === 'table';
  const setView = (v: Show) => {
    setLook(tableId, { show: v });
    setTableView('table', tableId);
  };
  const [ribbonTab, setRibbonTab] = useState<RibbonTab>('home');
  const side = useSyncExternalStore(onSideChange, sideNow);
  const popped = useSyncExternalStore(onItem, poppedNow);
  const front = useSyncExternalStore(onItem, itemNow);
  // Each table opens on Home (Tim, 8 December: a new table opened on the last one's Analyse, Pivot table and Chart for nothing).
  useEffect(() => setRibbonTab('home'), [tableId]);
  const [open, setOpen] = useState<string[][]>([]);
  const [leaf, setLeaf] = useState<string[] | null>(null);
  const [breakdown, setBreakdown] = useState<Breakdown | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [said, setSaid] = useState<Said | null>(null);
  /** The grid: grouped by (the table's levels but its last until picked), groups opened, the sort, and what came back. */
  const [group, setGroup] = useState<string[] | null>(null);
  const [gridOpen, setGridOpen] = useState<string[][]>([]);
  const [gridSort, setGridSort] = useState<Sort>(null);
  /** Its rows split by when a scenario's last run dug them (decision 0153), over the groups; null for all together. */
  const [by, setBy] = useState<ByPeriod | null>(null);
  const scenarios = useScenarios();
  /** A saved view's fields (0117, workstream 3b), in place of the Fields choice's until that's changed. */
  const [viewColumns, setViewColumns] = useState<string[] | null>(null);
  /** The saved view open, by name, and Save view… being named. */
  const [viewOpen, setViewOpen] = useState('');
  const [savingView, setSavingView] = useState<string | null>(null);
  const [grid, setGrid] = useState<Grid | null>(null);
  /** A new entered column being named (decision 2): its name and whether it holds words. */
  const [adding, setAdding] = useState<{ name: string; words: boolean } | null>(null);
  /** What the table was made from that has changed since its run (decision 4), and Run again going. */
  const [changed, setChanged] = useState<ChangedSince | null>(null);
  const [rerunning, setRerunning] = useState(false);
  /** Update records from a CSV into the table's entered columns, its strip open under the head (decision 5). */
  const [updating, setUpdating] = useState(false);
  /** A calculated column open in its editor (decision 6): the one changed, or a new one. */
  const [calcOpen, setCalcOpen] = useState<{ editing: CalculatedColumn | null } | null>(null);
  /** The form that puts on columns read from a scenario's last run (decision 0152), in the same place. */
  const [fromSchedule, setFromSchedule] = useState(false);
  // The table's Fields and Levels, sheets beside it (decision 0121, decision 7), and an ask for Fields from What opening
  // changed (decision 6). Edit schema… is the whole schema as one sheet in front of it.
  const needing = useMemo(() => (grid?.every ?? []).filter(needsBasis).length, [grid]);
  useEffect(() => {
    const take = () => {
      const ask = takeFieldsAsk(tableId);
      if (!ask) return;
      openSheet(tableId, 'fields', { needsOnly: ask.needs });
      if (head === undefined) openItem('case', tableId);
    };
    take();
    return onFieldsAsk(take);
  }, [tableId]);
  /** The row picked in the grid, a leaf or a group as it's filtered and grouped: what a calculated column's formula is
   * worked through on. */
  const [pickedRow, setPickedRow] = useState<{ on: TraceOn; label: string } | null>(null);
  /**
   * What's on screen alone, and what to put back: the table's layers (Show), or a node's solids (Isolate its solids) with
   * what it hid or showed. One at a time: a press of either puts the last back first.
   */
  const [alone, setAlone] = useState<{ key: string; layers: { id: string; visible: boolean }[]; changed: Isolation | null } | null>(null);
  /** The leaves the table adds up (decision 0088, workstream 4): levels to tick, fields typed. */
  const [when, setWhen] = useState<When>({});
  const [filterRows, setFilterRows] = useState<Record<string, boolean | number | string>[]>([]);
  const whenKey = whenText(when);
  /** The table's ranges (0113): picked into the filter, or the filter saved as one. */
  const ranges = useTableRanges(table?.id ?? null);
  const [savingRange, setSavingRange] = useState<string | null>(null);
  /** Isolate asked from the Ranges sheet, done once the table has the range's filter. */
  const [isolateAsked, setIsolateAsked] = useState<string | null>(null);
  /** The leaves filter carried to the view, and only the coal solids on the leaves kept (decision 0090). */
  const [inView, setInView] = useState(false);
  const [coalOnly, setCoalOnly] = useState(false);
  /** Every solid on the table's leaves: their layers are the table's. */
  const [tableSolids, setTableSolids] = useState<string[]>([]);

  const tableKey = table ? `${table.id}@${table.revision}` : '';
  useEffect(() => {
    let live = true;
    setFilterRows([]);
    if (table) void reservesFilterRows(table.id).then((rows) => live && setFilterRows(rows));
    return () => {
      live = false;
    };
  }, [tableKey]);
  useEffect(() => {
    let live = true;
    setTableSolids([]);
    if (table) void reservesSolids(table.id, []).then((ids) => live && setTableSolids(ids));
    return () => {
      live = false;
    };
  }, [tableKey]);
  // A table whose filter is in the view picks it up again: its leaves filter and its ticks.
  const viewFilter = summary?.display.reserves;
  useEffect(() => {
    const mine = !!table && viewFilter?.table === table.id;
    setInView(mine);
    setCoalOnly(mine && !!viewFilter?.coal_only);
    if (mine && viewFilter?.when) setWhen(viewFilter.when);
  }, [table?.id]);
  // The filter in the view follows the box as it's typed, a moment after the last change.
  useEffect(() => {
    if (!table) return;
    const mine = viewFilter?.table === table.id;
    if (!inView && !mine) return;
    const timer = setTimeout(() => void setReservesFilter(inView ? { table: table.id, when, coal_only: coalOnly } : null), 300);
    return () => clearTimeout(timer);
  }, [inView, coalOnly, whenKey, table?.id]);
  // Another table starts at All; the same one filtered keeps the node shown and what's open.
  const treeOf = useRef('');
  useEffect(() => {
    let live = true;
    const fresh = treeOf.current !== tableKey;
    treeOf.current = tableKey;
    if (fresh) {
      setTree(null);
      setOpen([]);
      setLeaf(null);
      setGridOpen([]);
    }
    if (!table) return;
    void reservesTree(table.id, when).then((t) => {
      if (!live) return;
      setTree(t);
      // The first level open, and its first node shown, so there's something to read.
      if (fresh) setExpanded(new Set([keyOf([]), ...t.children.slice(0, 1).map((c) => keyOf(c.path)), ...openedTo(lookOf(tableId).node, keyOf)]));
    });
    return () => {
      live = false;
    };
    // `tableKey` stands for the table and its revision, `whenKey` for the filter.
  }, [tableKey, whenKey]);

  const openKey = open.map(keyOf).join('|');
  // The last Run kept for this table (ws5): each new one reads the breakdown again, even where the table's revision
  // number reads the same as before it (numbers are used again after an undo).
  const ranStore = useSyncExternalStore(onRuns, () => runOf(tableId));
  useEffect(() => {
    let live = true;
    if (!table) return setBreakdown(null);
    void reservesBreakdown(table.id, node, open, across === 'leaves', when)
      .then((b) => {
        if (!live) return;
        setBreakdown(b);
        setError(null);
      })
      .catch((e) => {
        if (!live) return;
        // The node picked and saved may be gone since: the whole table, said so.
        if (node.length > 0) {
          setSaid(warning(`${node.join(' ')} isn't in the table now: the whole table shown`));
          return setNode([]);
        }
        setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [tableKey, keyOf(node), openKey, across, whenKey, ranStore?.n]);

  // What the last Run changed (decision 0121, decision 9; ws5), while the table is as that Run left it:
  // the node shown as it was before, read at the table's earlier revision, for each number's difference; and the whole
  // table before and after, for the line and Changed only.
  const ran = ranStore && table && table.revision === ranStore.after ? ranStore : null;
  const [before, setBefore] = useState<Breakdown | null>(null);
  const [ranSaid, setRanSaid] = useState<{ line: string; nodes: Set<string>; count: number } | null>(null);
  const [changedOnly, setChangedOnly] = useState(false);
  useEffect(() => {
    let live = true;
    if (!table || !ran) return setBefore(null);
    void reservesBreakdown(table.id, node, open, across === 'leaves', when, ran.before)
      .then((b) => live && setBefore(b))
      .catch(() => live && setBefore(null));
    return () => {
      live = false;
    };
  }, [tableKey, keyOf(node), openKey, across, whenKey, ran?.n]);
  useEffect(() => {
    let live = true;
    if (!table || !ran) {
      setRanSaid(null);
      setChangedOnly(false);
      return;
    }
    void Promise.all([reservesBreakdown(table.id, [], [], true, {}, ran.before), reservesBreakdown(table.id, [], [], true, {})])
      .then(([was, now]) => {
        if (!live) return;
        const leaves = leavesChanged(was, now);
        setRanSaid({ line: runChangedLine(was, now, leaves.length, was.hidden > 0 || now.hidden > 0), nodes: changedNodes(leaves), count: leaves.length });
      })
      .catch((e) => live && setRanSaid({ line: `What the Run changed can't be read: ${String(e)}`, nodes: new Set(), count: 0 }));
    return () => {
      live = false;
    };
  }, [tableKey, ran?.n]);
  const diffs = useMemo(() => cellDiffs(before, breakdown), [before, breakdown]);
  const onlyChanged = changedOnly && ranSaid ? ranSaid.nodes : null;

  // Across leaves, a line where the leaf's parent changes (one seam's benches from the next).
  const groupStarts = useMemo(() => {
    const starts = new Set<number>();
    if (!breakdown) return starts;
    breakdown.columns.forEach((c, i) => {
      if (c.depth !== 1) return;
      const before = breakdown.columns[i - 1];
      if (across === 'children' || !before || before.depth !== 1 || !samePath(before.path.slice(0, -1), c.path.slice(0, -1))) starts.add(i);
    });
    return starts;
  }, [breakdown, across]);

  // A solid picked in the view or the Objects table: its block, its seam opened, its leaf marked.
  useEffect(() => {
    if (!table || !breakdown || !follow || !last || last === table.id) return;
    let live = true;
    void reservesNodeOf(table.id, last).then((found) => {
      if (!live || !found) return;
      const at = nodeForLeaf(breakdown.levels, found, breakdown.seam);
      setNode(at.node);
      setOpen(at.open);
      setLeaf(found);
      setExpanded((e) => new Set([...e, ...at.node.map((_, i) => keyOf(at.node.slice(0, i + 1))), keyOf([])]));
    });
    return () => {
      live = false;
    };
    // Only a new pick moves the table; the breakdown it lands on doesn't.
  }, [last, follow, tableKey, breakdown !== null]);

  // A node picked in another open table: the same node here, by its levels' values (decision 0117, decision 4).
  const shared = useSyncExternalStore(onPickNode, pickedNodeNow);
  useEffect(() => {
    if (!table || !breakdown || !tree || !follow || !shared || shared.table === table.id) return;
    const found = sameNodeIn(tree, breakdown.levels, shared);
    const lacks = followSaid(breakdown.levels, shared, found);
    setSaid(lacks ? warning(lacks) : null);
    if (!found) return;
    if (found.length === breakdown.levels.length) {
      const at = nodeForLeaf(breakdown.levels, found, breakdown.seam);
      setNode(at.node);
      setOpen(at.open);
      setLeaf(found);
      setExpanded((e) => new Set([...e, ...at.node.map((_, i) => keyOf(at.node.slice(0, i + 1))), keyOf([])]));
    } else {
      setNode(found);
      setOpen([]);
      setLeaf(null);
      setExpanded((e) => new Set([...e, ...found.slice(0, -1).map((_, i) => keyOf(found.slice(0, i + 1))), keyOf([])]));
    }
    // Only a new pick moves the table.
  }, [shared?.at, follow, tree !== null, breakdown !== null]);

  const rows = useMemo(() => (breakdown ? fieldRows(breakdown, fields === 'all', folded, hidden) : []), [breakdown, fields, folded, hidden]);

  // The grid (Tables and scripts plan, decision 1): the fields the Breakdown shows, as columns, over every leaf the
  // filter keeps, grouped and added up in the engine by each field's own rule.
  // The entered columns follow the run's fields (decision 2): the grid's last answer lists them.
  const enteredKey = (grid?.every ?? []).filter((c) => c.kind === 'entered' || c.kind === 'calculated').map((c) => c.name).join('\u0001');
  const keyColumns = useMemo(() => [...rows.flatMap((r) => (r.kind === 'field' ? [r.key] : [])), ...(enteredKey ? enteredKey.split('\u0001') : [])], [rows, enteredKey]);
  const gridColumns = viewColumns ?? keyColumns;
  useEffect(() => setViewColumns(null), [fields]);
  const levelsNow = breakdown?.levels ?? [];
  const groupBy = group ?? levelsNow.slice(0, -1);
  const groupKey = groupBy.join('\u0001');
  const gridOpenKey = gridOpen.map(keyOf).join('|');
  const gridColumnsKey = gridColumns.join('\u0001');
  // Formulas read other tables and a schedule's last run: with any on the grid, it's asked again when one of those changes.
  const readKey = useReadAgain((grid?.every ?? []).some((c) => c.kind === 'calculated') || by !== null, tableId);
  const gridSortKey = gridSort ? `${gridSort.column}|${gridSort.descending}` : '';
  useEffect(() => {
    if (view !== 'grid' || !table || !breakdown) return;
    let live = true;
    void tableGrid({ of: 'table', table: table.id }, { when, group: groupBy, open: gridOpen, columns: gridColumns, sort: gridSort, by })
      .then((g) => {
        if (!live) return;
        setGrid(g);
        setError(null);
      })
      .catch(async (e) => {
        // A column shown or sorted by may have gone with an undo, and the last answer still lists it: dropped, and asked again.
        const now = await tableGrid({ of: 'table', table: table.id }, { group: [], columns: levelsNow.slice(0, 1), limit: 1 }).catch(() => null);
        if (!live) return;
        const gone = (name: string) => !!now && !now.every.some((c) => c.name === name);
        if (!gridColumns.some(gone) && !(gridSort && gone(gridSort.column))) return setError(String(e));
        setGrid((g) => g && now && { ...g, every: now.every });
        setViewColumns((v) => v && v.filter((name) => !gone(name)));
        setGridSort((s) => (s && gone(s.column) ? null : s));
      });
    return () => {
      live = false;
    };
    // The keys stand for the lists they're made from.
  }, [view, tableKey, whenKey, groupKey, gridOpenKey, gridSortKey, gridColumnsKey, by, readKey, breakdown !== null]);
  // Grouped by the table's levels from the top, a group's words are a node of the tree: picking it shows that node.
  const groupIsLevels = groupBy.every((g, i) => levelsNow[i] === g);
  const pickRow = (r: GridRow) => {
    setSaid(null);
    const path = pathBelow(r.path, by);
    const worked = pickedOn(r, when, groupBy, by);
    if (worked) setPickedRow(worked);
    if (table && breakdown) pickNode(table.id, breakdown.levels, r.kind === 'leaf' && r.words ? r.words : groupIsLevels ? path : []);
    if (r.kind === 'leaf' && r.words) {
      setNode(r.words);
      setOpen([]);
      setLeaf(r.words);
    } else if (groupIsLevels) {
      setNode(path);
      setOpen([]);
      setLeaf(null);
    }
  };
  // What's changed since the run, asked again whenever the project changes.
  useEffect(() => {
    let live = true;
    if (!table) return setChanged(null);
    void reservesChanged(table.id)
      .then((c) => live && setChanged(c))
      .catch(() => live && setChanged(null));
    return () => {
      live = false;
    };
  }, [tableKey, summary]);
  const runAgain = async () => {
    if (!table) return;
    setRerunning(true);
    try {
      const reply = await runRecord('reserves.run', await reservesRerunParams(table.id, []));
      setSaid(reply.error ? refused(reply.error) : ok('Every block run again into the table: one undo puts it back'));
    } catch (e) {
      setSaid(saidOfError(e));
    } finally {
      setRerunning(false);
    }
  };
  /** Values typed or pasted in an entered column, each read for it; one run enters them all. */
  const enter = async (c: GridColumn, cells: { row: GridRow; text: string }[]) => {
    if (!table) return;
    const read: { row: number; value: Entry }[] = [];
    for (const { row, text } of cells) {
      if (row.row === null) continue;
      const r = readEntry(text, !c.text);
      if ('error' in r) return setError(`${c.name}: ${r.error}`);
      read.push({ row: row.row, value: r.value });
    }
    const reply = await runRecord('table.enter', { table: table.id, column: c.name, cells: read });
    setError(reply.error ?? null);
  };
  const addColumn = async () => {
    if (!table || !adding) return;
    const name = adding.name.trim();
    setAdding(null);
    if (!name) return;
    const reply = await runRecord('table.enter', { table: table.id, column: name, words: adding.words, cells: [] });
    setError(reply.error ?? null);
  };
  const removeColumn = async (c: GridColumn) => {
    if (!table) return;
    const reply = await runRecord('table.remove_column', { table: table.id, column: c.name });
    setError(reply.error ?? null);
    if (!reply.error) setSaid(ok(`${c.name} taken out: one undo puts it back`));
  };
  const changedLine = changed ? changedWords(changed) : '';
  const rowLit = (r: GridRow) => (r.kind === 'leaf' ? !!r.words && samePath(r.words, node) : groupIsLevels && r.kind === 'group' && (!by || r.path.length > 1) && samePath(pathBelow(r.path, by), node));
  // The fields of numbers by their folders, offered as the filter's typed (`ROM\Coal\ash`): never ticked, each leaf's its own.
  const fieldColumns = (breakdown?.fields ?? []).filter((f) => !f.words).map((f) => `${f.column}\t${f.unit}`).join('\n');
  const fieldNames = useMemo(
    () =>
      fieldColumns === ''
        ? []
        : fieldColumns.split('\n').map((line) => {
            const [key, unit] = line.split('\t');
            return { key, detail: unit || 'field' };
          }),
    [fieldColumns],
  );

  // The Dataflow tab follows the block shown here, or the seam or bench of it marked, with no press of Open its column.
  const levels = breakdown?.levels;
  const seamLevel = breakdown?.seam ?? null;
  const followKey = table ? `${table.id}|${keyOf(node)}|${leaf ? keyOf(leaf) : ''}|${levels?.join('|') ?? ''}|${seamLevel ?? ''}` : '';
  useEffect(() => {
    if (!table || !levels) return;
    const seam = seamLevel === null ? -1 : levels.indexOf(seamLevel);
    if (seam > 0 && node.length >= seam) followInNotebook(table.id, leaf && startsWith(leaf, node) ? leaf : node);
  }, [followKey]);

  const show = (path: string[]) => {
    if (table && breakdown) pickNode(table.id, breakdown.levels, path);
    setNode(path);
    setOpen([]);
    setLeaf(null);
    setSaid(null);
  };
  const toggleOpen = (path: string[]) => setOpen((o) => (o.some((p) => samePath(p, path)) ? o.filter((p) => !startsWith(p, path)) : [...o, path]));
  const toggleFolded = (key: string) => setLook(tableId, { folded: folded.has(key) ? look.folded.filter((k) => k !== key) : [...look.folded, key] });
  const tableLayers = useMemo(() => {
    const ids = new Set(tableSolids);
    const on = new Set((summary?.objects ?? []).filter((o) => ids.has(o.id)).map((o) => o.layer));
    return (summary?.layers ?? []).filter((l) => on.has(l.id));
  }, [tableSolids, summary]);
  const selectSolids = async (path: string[] = node) => {
    if (!table) return;
    const ids = await reservesSolids(table.id, path, when);
    setSelection(ids);
    setSaid(ok(`${fmt(ids.length)} solid${ids.length === 1 ? '' : 's'} picked`));
  };
  const isolatedKeyOf = (path: string[]) => (table ? `node:${table.id}|${keyOf(path)}|${whenKey}` : '');
  const isolatedKey = isolatedKeyOf(node);
  const layersKey = table ? `layers:${table.id}` : '';
  /** Whatever is alone on screen put back: the layers as they were, and only what was hidden or shown changed back. */
  const putBack = async () => {
    if (!alone) return;
    const { layers, changed } = alone;
    setAlone(null);
    if (changed?.hide.length) await setObjectsVisible(changed.hide, true);
    if (changed?.unhide.length) await setObjectsVisible(changed.unhide, false);
    await setLayersVisible(
      layers.filter((l) => l.visible).map((l) => l.id),
      layers.filter((l) => !l.visible).map((l) => l.id),
    );
    setSaid(ok('Shown as it was'));
  };
  /** The layers and objects as they'll be once what's alone is put back: what the next Show or Isolate starts from. */
  const startFrom = () => asPutBack(summary?.objects ?? [], summary?.layers ?? [], alone);
  /** The node's solids (those on leaves the filter keeps) alone on screen, zoomed to; again, everything as it was. */
  const isolateSolids = async (path: string[] = node) => {
    if (!table || !summary) return;
    const was = alone?.key;
    const start = startFrom();
    await putBack();
    if (was === isolatedKeyOf(path)) return;
    const ids = await reservesSolids(table.id, path, when);
    if (ids.length === 0) return setSaid(refused('No solids to isolate'));
    const changed = isolation(ids, start.objects, start.layers);
    setAlone({ key: isolatedKeyOf(path), layers: start.layers.map((l) => ({ id: l.id, visible: l.visible })), changed });
    if (changed.unhide.length) await setObjectsVisible(changed.unhide, true);
    if (changed.hide.length) await setObjectsVisible(changed.hide, false);
    await setLayersVisible(changed.showLayers, changed.hideLayers);
    zoomTo(ids);
    setSaid(ok(`${fmt(ids.length)} solid${ids.length === 1 ? '' : 's'} alone on show`));
  };
  // Show or Isolate a range, asked from the Ranges sheet (0113; 0121 ws6): the leaves filtered by it at All, then the view filtered
  // too, or its solids isolated once the grid has the filter.
  useEffect(() => {
    const take = () => {
      if (!table) return;
      const ask = takeGridAsk(table.id);
      if (!ask) return;
      // Asked from a sheet under Analyse (a range shown, a saved view opened): Home in front, where its filter is.
      setRibbonTab('home');
      setWhen(ask.when);
      show([]);
      if (ask.then === 'open') {
        setView('grid');
        setGroup(ask.group && ask.group.length > 0 ? ask.group : null);
        setViewColumns(ask.columns && ask.columns.length > 0 ? ask.columns : null);
        setGridSort(ask.sort ? { column: ask.sort.column, descending: !!ask.sort.descending } : null);
        setBy(ask.by ?? null);
        setGridOpen([]);
        return;
      }
      if (ask.then === 'show') void filterTheView(true);
      else setIsolateAsked(whenText(ask.when));
    };
    take();
    return onGridAsk(take);
  }, [table?.id]);
  useEffect(() => {
    if (isolateAsked !== null && isolateAsked === whenKey && tree) {
      setIsolateAsked(null);
      void isolateSolids();
    }
  }, [isolateAsked, whenKey, tree]);
  /** The table's saved views (0117, workstream 3b), and one opened from the picker: its filter, grouping, fields, sort. */
  const analyse = useTableAnalyse(table?.id ?? null);
  const openView = (name: string) => {
    setViewOpen(name);
    const v = analyse?.views.find((x) => x.name === name);
    if (!v) return;
    setWhen(v.when ?? {});
    setGroup(v.group && v.group.length > 0 ? v.group : null);
    setViewColumns(v.columns && v.columns.length > 0 ? v.columns : null);
    setGridSort(v.sort ? { column: v.sort.column, descending: !!v.sort.descending } : null);
    setBy(v.by ?? null);
    setGridOpen([]);
  };
  /** What the grid shows kept by name: its filter, grouping, fields and sort; one of the name already is changed. */
  const saveView = async (name: string) => {
    if (!table) return;
    const was = analyse?.views.find((v) => v.name === name.trim());
    const reply = await runRecord('table.save_view', gridViewParams(table.id, name, { when, group: groupBy, columns: gridColumns, sort: gridSort, by }, was?.id));
    if (reply.error || !reply.record) return setSaid(refused(reply.error ?? 'not saved'));
    setSaid(ok(reply.record.messages.join(' ')));
    setSavingView(null);
    setViewOpen(name.trim());
  };
  /** The leaves filter saved as a range of the table (0113, decision 4): its words, ranges named by name. */
  const saveAsRange = async (name: string) => {
    if (!table) return;
    const reply = await runRecord('range.save', { table: table.id, name: name.trim(), words: when });
    if (reply.error || !reply.record) return setSaid(refused(reply.error ?? 'not saved'));
    setSaid(ok(reply.record.messages.join(' ')));
    setSavingRange(null);
    setWhen(onlyRange(name.trim()));
  };
  /** The table's solids' layers on and every other layer off; again, the layers as they were. */
  const showTableLayers = async () => {
    if (!table || tableLayers.length === 0) return;
    const was = alone?.key;
    const start = startFrom();
    await putBack();
    if (was === layersKey) return;
    const on = new Set(tableLayers.map((l) => l.id));
    setAlone({ key: layersKey, layers: start.layers.map((l) => ({ id: l.id, visible: l.visible })), changed: null });
    await setLayersVisible([...on], start.layers.filter((l) => l.visible && !on.has(l.id)).map((l) => l.id));
    setSaid(ok(`${tableLayers.map((l) => l.name).join(', ')} alone on show`));
  };
  /** The leaves filter in the view: on, the table's layers are turned on too, so what it keeps is on show. */
  const filterTheView = async (on: boolean) => {
    setInView(on);
    if (!on) return setCoalOnly(false);
    const off = tableLayers.filter((l) => !l.visible).map((l) => l.id);
    if (off.length) await setLayersVisible(off, []);
  };
  const saveCsv = () => {
    if (!breakdown || !table) return;
    const link = document.createElement('a');
    const byGrid = view === 'grid' && grid !== null;
    link.href = URL.createObjectURL(new Blob([byGrid ? gridCsv(grid) : breakdownCsv(breakdown)], { type: 'text/csv' }));
    link.download = `${table.name}${byGrid ? (by || groupBy.length ? ` by ${[...(by ? [EVERY_WORDS[by.every]] : []), ...groupBy].join(' ')}` : '') : node.length ? ` ${node.join(' ')}` : ''}${whenKey ? ` where ${whenKey.replace(/[\\/:*?"<>|]/g, ' ')}` : ''}.csv`;
    link.click();
    URL.revokeObjectURL(link.href);
  };

  /** What the tables list says of it (0117): its inputs and steps, when it last ran, and whether a schedule can map it. */
  const [listed, setListed] = useState<TableListed | null>(null);
  useEffect(() => {
    let live = true;
    void tablesList()
      .then((rows) => live && setListed(rows.find((r) => r.id === tableId) ?? null))
      .catch(() => live && setListed(null));
    return () => {
      live = false;
    };
  }, [tableKey]);
  const ownTables = useOwnObjects(table?.id ?? null).filter((o) => o.kind === 'parameter table');
  /** Run (decision 0117, decision 8): the table's steps one at a time, one undo, the step going said as it runs. */
  const [runLine, setRunLine] = useState<string | null>(null);
  const cancelRun = useRef(false);
  const runTable = async () => {
    if (!table || runLine !== null) return;
    cancelRun.current = false;
    setSaid(null);
    setRunLine('Starting…');
    try {
      setSaid(await runTableSteps(table, { runRecord, undoTo }, setRunLine, () => cancelRun.current));
    } finally {
      setRunLine(null);
    }
  };
  /** Put it back (decision 9): the last Run taken back, one undo. */
  const putRunBack = async () => {
    if (!ran) return;
    await undoTo(ran.mark);
    forgetRun(tableId);
    setSaid(ok('The last Run is taken back'));
  };
  /** Find a node by its words (`3 B7`), and Down to a level: the tree opened to it. */
  const [finding, setFinding] = useState('');
  const findIt = (words: string) => {
    const found = findNode(tree, words);
    if (!found) return setSaid(words.trim() ? warning(`No node is ${words.trim()}`) : null);
    show(found);
    setExpanded((e) => new Set([...e, ...openedTo(found, keyOf)]));
  };
  const downTo = (depth: number) => setExpanded(openedDownTo(tree, depth, keyOf));
  /** The columns across on screen (decision 0121, question 1): how far the table is scrolled and how wide it shows. */
  const scroller = useRef<HTMLDivElement>(null);
  const [scrolled, setScrolled] = useState({ left: 0, width: 1600 });
  useEffect(() => {
    const box = scroller.current;
    if (!box) return;
    const read = () => setScrolled({ left: box.scrollLeft, width: box.clientWidth });
    read();
    const sizes = new ResizeObserver(read);
    sizes.observe(box);
    return () => sizes.disconnect();
  }, [view, onTable, table?.id]);

  if (!table) return null;

  // A column is a block: the levels above the seam. A node at a block or below it opens its block's column.
  const seamAt = breakdown?.seam ? breakdown.levels.indexOf(breakdown.seam) : -1;
  const canOpenColumn = seamAt > 0 && node.length >= seamAt;
  const columnNode = leaf && startsWith(leaf, node) ? leaf : node;
  const nodeHere = nodeAt(tree, node);
  // Of the node the numbers on show are of, which a pick in the tree is a moment ahead of.
  const opens = breakdown ? nodeLead(breakdown, nodeAt(tree, breakdown.node)) : [];
  const crumbs: { label: string; path: string[] }[] = [...(top ? [] : [{ label: 'All', path: [] }]), ...node.map((w, i) => ({ label: w || '(none)', path: node.slice(0, i + 1) }))];
  const pickedWords = crumbs.map((c) => c.label).join(' › ');
  // The pick as filter words, level by level, for a chart drawn under it.
  const pickWords = useMemo(() => Object.fromEntries(node.flatMap((w, i) => (levelsNow[i] ? [[levelsNow[i], w]] : []))), [keyOf(node), levelsNow.join()]);
  // The nodes across, then the total last when it's on, only those on screen drawn.
  const sortField = look.sort && breakdown ? breakdown.fields.find((f) => f.column === look.sort?.field && !f.words) : undefined;
  const shownOrder = breakdown ? columnsShown(breakdown.columns, look.total) : [];
  const sortedOrder = breakdown && sortField && look.sort ? columnsSorted(breakdown.columns, shownOrder, sortField.values, look.sort.down) : shownOrder;
  // Changed only (ws5): the nodes across a changed leaf is under, and the total.
  const order = breakdown && onlyChanged ? sortedOrder.filter((i) => breakdown.columns[i].depth === 0 || onlyChanged.has(keyOf(breakdown.columns[i].path))) : sortedOrder;
  const shownSpan = columnsOnScreen(order.length, COLUMN_WIDTH, scrolled.left, scrolled.width - FIELD_WIDTH);
  const onScreen = order.slice(shownSpan.first, shownSpan.end);
  const spaceBefore = shownSpan.first * COLUMN_WIDTH;
  const spaceAfter = (order.length - shownSpan.end) * COLUMN_WIDTH;
  const filtered = Object.keys(when).length > 0;
  const fieldCount = breakdown ? breakdown.fields.length : null;
  const outOfDate = changedLine !== '';
  // A step only put on hasn't made its numbers wrong: it hasn't written any.
  const onlyWaiting = !!changed && changed.blocks === 0 && changed.others.length === 0 && changed.gone === 0;
  const until = onlyWaiting ? 'Run works out what it writes' : 'its numbers may not be theirs until it runs again';
  // Breakdown, Grid or Balance (decision 0121, decision 2), each a button as the prototype has them.
  const viewButton = (to: Show, icon: ReactNode, tip: string) => (
    <RibbonButton icon={icon} pressed={onTable && view === to} title={tip} onClick={() => setView(to)} slot={`view-${to}`}>
      {SHOW_LABELS[to]}
    </RibbonButton>
  );
  // A form under the ribbon (a template, take in again, copy, the library), pressed while it's open.
  const formButton = (form: TableForm) => {
    const { icon, words, tip } = TABLE_FORMS[form];
    return (
      <RibbonButton icon={icon} pressed={formNow === form} title={tip} onClick={() => askTableForm(tableId, form)} slot={`table-${form}`}>
        {words}
      </RibbonButton>
    );
  };
  // A set-up sheet (decision 7), beside the table on its own tab; the Reserves table docked on Design brings that tab
  // forward with it, the sheets being the tab's.
  const docked = head === undefined;
  // In the frame (decision 0144) while its tab is the one in front on the Tables side; docked on Design, or on the Tables
  // side in a window of its own, the same two bars where it stands.
  const framed = docked || popped;
  const inFrame = framed || (side === 'tables' && front.section === 'case' && front.id === tableId);
  const toSheet = (sheet: Sheet, ask: Parameters<typeof openSheet>[2] = {}) => {
    openSheet(tableId, sheet, ask);
    if (docked) openItem('case', tableId);
  };
  const flipSheet = (sheet: Sheet) => (docked ? toSheet(sheet) : toggleSheet(tableId, sheet));
  // Nothing in it yet, and no filter hiding its leaves (Tim, 7 December: a new table showed All, (none) and Total): the
  // table says how to fill it in place of the breakdown.
  const empty = tree !== null && tree.leaves === 0 && !filtered && (view === 'breakdown' || view === 'balance');
  // A set-up sheet's button (decision 7): pressed while its sheet is open beside the table, pressed again to close it.
  const sheetButton = (sheet: Sheet, icon: ReactNode, words: ReactNode, tip: string, slot: string, badge?: ReactNode) => (
    <RibbonButton icon={icon} pressed={look.sheet === sheet} title={tip} onClick={() => flipSheet(sheet)} slot={slot} badge={badge}>
      {words}
    </RibbonButton>
  );
  const levelsButton = sheetButton('levels', <Layers />, 'Levels', "The table's levels top down and each one's positions in order: the tree, breakdown and grid follow them", 'open-levels');
  const fieldsButton = sheetButton(
    'fields',
    <Columns3 />,
    'Fields',
    "How each field splits and adds, its basis and unit, set in one go; a header's right-click opens it at that field",
    'open-fields',
    needing > 0 ? (
      <span className="rounded border border-warning bg-background px-0.5 text-xs leading-3 text-warning" title={`${needing} tonnages or qualities with no basis`}>
        {needing}
      </span>
    ) : undefined,
  );
  const parametersButton = sheetButton('parameters', <SlidersHorizontal />, 'Parameters', "The table's own parameter tables, the values its dataflow reads, and Run", 'setup-parameters');
  const dataflowButton = sheetButton('dataflow', <Workflow />, 'Dataflow', 'What Run does to its rows in order, and its reserves dataflow: each step on or off, the parameter tables it reads', 'setup-dataflow');
  const inputsButton = sheetButton('inputs', <FolderInput />, 'Inputs', 'Where its rows come from: its solids, a CSV or rows typed in, each read again only on Refresh', 'setup-inputs');
  // Right-click on everything the table shows (decision 0121, decision 8): a node in the tree or a heading, a field, a
  // folder, a cell (its field, and its node under More). Each menu is made for what's under the pointer, from its data.
  const copied = async (text: string, what: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setSaid(ok(`${what} copied`));
    } catch (e) {
      setSaid(saidOfError(e));
    }
  };
  const pathLabel = (path: string[]) => (path.length === 0 ? 'All' : path.map((w) => w || '(none)').join(' › '));
  const nodeIn = (path: string[]): ReservesNode | null => {
    let at = tree;
    for (let k = 0; at && k < path.length; k++) at = at.children.find((c) => c.path[k] === path[k]) ?? null;
    return at;
  };
  const nodeLines = (path: string[]): MenuLine[] => {
    const level = breakdown && path.length > 0 ? breakdown.levels[path.length - 1] : null;
    const below = nodeIn(path)?.children.length ?? 0;
    const caseFits = seamAt > 0 && path.length >= seamAt;
    return [
      { label: 'Pick it', act: () => show(path), off: samePath(path, node) && view === 'breakdown' && 'It is the node picked' },
      { label: 'Its leaves across', act: () => (show(path), setAcross('leaves'), setView('breakdown')) },
      { label: 'Its children across', act: () => (show(path), setAcross('children'), setView('breakdown')), off: below === 0 && 'A leaf: nothing under it' },
      { label: 'Its balance', act: () => (show(path), setView('balance')), tip: 'Coal and waste from in situ to ROM for this node, Unaccounted 0 or the figure' },
      'line',
      { label: 'Select its solids', act: () => void selectSolids(path), tip: 'Pick the solids it was made from, on the leaves the filter keeps' },
      { label: alone?.key === isolatedKeyOf(path) ? 'Show what was shown' : 'Isolate its solids', act: () => void isolateSolids(path) },
      { label: 'A step at a time', act: () => openNotebook(tableId, path), off: !caseFits && 'Pick a block, or a seam or bench of one', tip: 'This block in the Reserves case tab, a step at a time' },
      { label: 'Copy its key', act: () => void copied(nodeKey(path), `${pathLabel(path)}'s key`), off: path.length === 0 && 'The whole table has no key', tip: 'Its level values in order, as Find reads them' },
      'line',
      { label: level ? `${level}'s positions in Levels…` : 'Levels…', act: () => toSheet('levels'), tip: 'Order, Fixed or Open, and the positions of each level' },
    ];
  };
  const fieldLines = (r: Extract<(typeof rows)[number], { kind: 'field' }>): MenuLine[] => {
    const words = r.field.words !== null;
    const sorted = look.sort?.field === r.key ? look.sort : null;
    return [
      { label: 'Sort the nodes across by it, largest first', act: () => setLook(tableId, { sort: { field: r.key, down: true } }), off: (words && 'A field of words') || (sorted?.down === true && 'Sorted so already') },
      { label: 'Sort the nodes across by it, smallest first', act: () => setLook(tableId, { sort: { field: r.key, down: false } }), off: (words && 'A field of words') || (sorted?.down === false && 'Sorted so already') },
      { label: "The nodes in the table's order", act: () => setLook(tableId, { sort: null }), off: look.sort === null && 'Not sorted' },
      'line',
      colourLine(r.key),
      {
        label: 'Copy its row',
        act: () => breakdown && void copied(fieldRowTsv(`${r.label} ${unitName(r.unit)}`.trim(), order.map((i) => (breakdown.columns[i].depth === 0 ? 'Total' : breakdown.columns[i].label)), order.map((i) => cellText(r.field, i))), `${r.label}'s row`),
        tip: 'Its value under every node across, with their headings, to paste into Excel',
      },
      'line',
      { label: 'Its rule and basis…', act: () => toSheet('fields', { focus: r.key }), tip: 'How it splits and adds, its basis and unit, in Fields' },
      { label: 'Hide it', act: () => setLook(tableId, { hidden: [...look.hidden, r.key] }), tip: "Off the table till its folder's right-click shows it again" },
      { label: 'A calculated field…', act: () => (setView('grid'), setCalcOpen({ editing: null })), tip: 'A column worked out from each leaf by a formula, in the Grid' },
      { label: 'The steps that write it…', act: () => toSheet('dataflow'), tip: 'What Run does to the rows in order, in Dataflow' },
    ];
  };
  const folderLines = (key: string): MenuLine[] => {
    if (!breakdown) return [];
    const depth = key.split('\\').length;
    const folders = fieldRows(breakdown, fields === 'all', new Set(), hidden).flatMap((r) => (r.kind === 'folder' && r.key.split('\\').length === depth ? [r.key] : []));
    const inIt = breakdown.fields.filter((f) => hidden.has(f.column) && `${f.folders.join('\\')}\\`.startsWith(`${key}\\`));
    return [
      { label: folded.has(key) ? 'Open it' : 'Fold it', act: () => toggleFolded(key) },
      { label: 'Fold the others', act: () => setLook(tableId, { folded: [...look.folded.filter((k) => !folders.includes(k)), ...folders.filter((k) => k !== key)] }), off: folders.length < 2 && 'No others beside it' },
      { label: 'Open every folder', act: () => setLook(tableId, { folded: [] }), off: look.folded.length === 0 && 'Every folder is open' },
      'line',
      { label: `Show its hidden fields${inIt.length ? ` (${inIt.length})` : ''}`, act: () => setLook(tableId, { hidden: look.hidden.filter((c) => !inIt.some((f) => f.column === c)) }), off: inIt.length === 0 && 'None hidden in it' },
      { label: `Show every hidden field${look.hidden.length ? ` (${look.hidden.length})` : ''}`, act: () => setLook(tableId, { hidden: [] }), off: look.hidden.length === 0 && 'None hidden' },
    ];
  };
  const pathOf = (el: Element | null): string[] | null => {
    const raw = el?.getAttribute('data-node');
    if (raw == null) return null;
    try {
      const p: unknown = JSON.parse(raw);
      return Array.isArray(p) && p.every((w) => typeof w === 'string') ? p : null;
    } catch {
      return null;
    }
  };
  const tableMenu = (target: HTMLElement): Menu | null => {
    if (!breakdown) return null;
    const heading = target.closest('th[data-node]');
    const headingPath = pathOf(heading);
    if (heading && headingPath) {
      if (heading.getAttribute('data-total') === 'yes')
        return { kind: 'total', title: `Total of ${pathLabel(node)}`, lines: [{ label: 'Hide the total column', act: () => setLook(tableId, { total: false }) }, 'line', ...nodeLines(node)] };
      return { kind: 'node', title: pathLabel(headingPath), lines: nodeLines(headingPath) };
    }
    const folder = target.closest('tr[data-folder]')?.getAttribute('data-folder');
    if (folder) return { kind: 'folder', title: folder.split('\\').join(' › '), lines: folderLines(folder) };
    const key = target.closest('tr[data-field]')?.getAttribute('data-field');
    const r = rows.find((x) => x.kind === 'field' && x.key === key);
    if (!r || r.kind !== 'field') return null;
    const cellPath = pathOf(target.closest('td[data-node]'));
    const more: MenuLine[] = cellPath ? ['line', { label: `Its node, ${pathLabel(cellPath.length ? cellPath : node)}`, lines: nodeLines(cellPath.length ? cellPath : node) }] : [];
    return { kind: 'field', title: `${r.label} ${unitName(r.unit)}`.trim(), lines: [...fieldLines(r), ...more] };
  };
  const treeMenu = (target: HTMLElement): Menu | null => {
    const path = pathOf(target.closest('[data-slot="reserves-node"]'));
    return path ? { kind: 'node', title: pathLabel(path), lines: nodeLines(path) } : null;
  };
  /** The tree by keyboard: up and down a row, right opens, left closes or goes to the parent, Enter picks. */
  const treeKeys = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    const items = [...e.currentTarget.querySelectorAll<HTMLElement>('[role="treeitem"]')];
    const at = items.indexOf(document.activeElement as HTMLElement);
    const here = items[at];
    const path = pathOf(here ?? null);
    const go = (el: HTMLElement | undefined) => {
      if (!el) return;
      e.preventDefault();
      items.forEach((i) => (i.tabIndex = -1));
      el.tabIndex = 0;
      el.focus();
    };
    if (e.key === 'ArrowDown') return go(items[at + 1] ?? (at < 0 ? items[0] : undefined));
    if (e.key === 'ArrowUp') return go(items[at - 1]);
    if (!here || !path) return;
    const k = keyOf(path);
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      show(path);
    } else if (e.key === 'ArrowRight' && here.getAttribute('aria-expanded') === 'false') {
      e.preventDefault();
      setExpanded((x) => new Set([...x, k]));
    } else if (e.key === 'ArrowLeft') {
      if (here.getAttribute('aria-expanded') === 'true') {
        e.preventDefault();
        setExpanded((x) => new Set([...x].filter((y) => y !== k)));
      } else go(items.find((i) => keyOf(pathOf(i) ?? []) === keyOf(path.slice(0, -1))));
    }
  };

  const wordsOf = (n: number, one: string, many: string) => `${fmt(n)} ${n === 1 ? one : many}`;
  const count = (words: string, tip: string, onClick: () => void, slot: string) => (
    <button type="button" className="shrink-0 rounded px-1 text-muted-foreground hover:bg-accent hover:text-foreground" title={tip} onClick={onClick} data-slot={slot}>
      {/* Its number in bold, as the prototype has it. */}
      <span className="font-semibold text-foreground">{words.split(' ')[0]}</span> {words.split(' ').slice(1).join(' ')}
    </button>
  );

  return (
    <div className="flex h-full min-h-0 flex-col text-xs" data-tool-panel="reserves-table" data-table={tableId} data-node={node.join(' > ')} data-leaf={leaf?.join(' > ') ?? ''} data-show={view}>
      {inFrame && (
        <FrameTop inline={framed} slot={docked ? 'table-panel-bar' : 'table-bar'} data={{ table: tableId, view: tableView }}>
          <FrameGroups groups={TABLE_GROUPS} on={ribbonTab} onPick={setRibbonTab} label="The table's groups" mark="data-ribbon-tab" />
          <FrameRight>
            <span
              className={cn('shrink-0 rounded border px-1.5', outOfDate ? 'border-warning text-warning' : listed?.last_run_unix_ms ? 'border-ok/50 text-ok' : 'border-border text-muted-foreground')}
              title={outOfDate ? `${changedLine}: ${until}` : listed?.last_run_unix_ms ? 'Nothing it reads has changed since it last ran' : 'Nothing has run on it yet'}
              data-slot="table-date"
            >
              {outOfDate ? 'Out of date' : listed?.last_run_unix_ms ? 'Up to date' : 'Not run yet'}
            </span>
            {listed && (
              <button
                type="button"
                className={cn('shrink-0 rounded border px-1.5 hover:bg-accent', listed.schedule_ready ? 'border-ok/50 text-ok' : 'border-border text-muted-foreground')}
                title={listed.schedule_said}
                onClick={() => flipSheet('ready')}
                data-slot="table-ready"
              >
                {listed.schedule_ready ? 'Ready for a schedule' : 'Not ready for a schedule'}
              </button>
            )}
            {runLine !== null && (
              <RibbonButton icon={<X />} onClick={() => (cancelRun.current = true)} title="Stops before the next step and takes back what this Run did" slot="table-cancel">
                Cancel
              </RibbonButton>
            )}
            {runLine === null && ran && (
              <RibbonButton icon={<Undo2 />} title="Takes back the last Run, one undo, and anything done after it" onClick={() => void putRunBack()} slot="table-put-back">
                Put it back
              </RibbonButton>
            )}
            <span className="flex items-center">
              <FrameRun disabled={runLine !== null} title="Runs the table's steps in order, one undo; never reads an input again (Refresh does)" onClick={() => void runTable()} slot="table-run">
                Run
              </FrameRun>
              <CaseRun of={tableId} compact onSaid={setSaid} />
            </span>
          </FrameRight>
          <FrameTools
            slot="table-ribbon"
            data={{ tab: ribbonTab }}
            start={
              <>
                {head}
                <ObjectMenu object={table} what="table" onDeleted={onDeleted} />
              </>
            }
            end={framed && tail}
          >
            {ribbonTab === 'home' && (
              <>
                <RibbonGroup name="View" className="flex-row items-center gap-0.5" slot="ribbon-view">
                  {viewButton('breakdown', <ListTree />, "The picked node's fields down the page, its leaves or children across")}
                  {viewButton('grid', <Table2 />, 'Every leaf a row, every field a column')}
                  {viewButton('balance', <Scale />, 'Coal and waste from in situ to ROM for the node picked, Unaccounted 0 or the figure')}
                </RibbonGroup>
                <RibbonGroup name="Nodes" slot="ribbon-nodes">
                  <RibbonRow>
                    <span className="text-muted-foreground">View nodes</span>
                    <Choice value={across} options={ACROSS} labels={ACROSS_LABELS} onChange={setAcross} label="Across the node picked: every leaf under it top of the stack to the bottom, or its children" />
                  </RibbonRow>
                  <RibbonRow>
                    <Check checked={look.total} onChange={(on) => setLook(tableId, { total: on })} label="The total column, last" slot="total-column">
                      Total column
                    </Check>
                    <Check checked={follow} onChange={(on) => setLook(tableId, { follow: on })} label="Follow a block picked in the view or in another open table" slot="follow-pick">
                      Follow the pick
                    </Check>
                  </RibbonRow>
                </RibbonGroup>
                <RibbonGroup name="Filter" slot="reserves-filter">
                  <RibbonRow>
                    <FilterInput rows={withRanges(filterRows, ranges) as typeof filterRows} value={when} onChange={setWhen} label="Filter the leaves" names={fieldNames} className="w-44" />
                    {ranges.length > 0 && (
                      <Select
                        className="h-6 w-32"
                        aria-label="Filter the leaves by a range"
                        value={ranges.find((r) => r.name === rangeAlone(when))?.name ?? ''}
                        onChange={(e) => setWhen(e.target.value ? onlyRange(e.target.value) : {})}
                        data-slot="reserves-range-pick"
                      >
                        <option value="">Range…</option>
                        {ranges.map((r) => (
                          <option key={r.id} value={r.name}>
                            {r.name}
                          </option>
                        ))}
                      </Select>
                    )}
                  </RibbonRow>
                  <RibbonRow>
                    {/* How many it keeps, when filtered: the header says the whole table's count. */}
                    {tree && filtered && (
                      <span className="shrink-0 text-primary tabular-nums" data-slot="reserves-filter-kept">
                        {`${fmt(tree.leaves)} of ${fmt(filterRows.length)} leaves`}
                      </span>
                    )}
                    {filtered && rangeAlone(when) === null && savingRange === null && (
                      <PanelButton row onClick={() => setSavingRange('')} title="Keep these words as a range of the table, used by name in its Input, row dataflows, steps and grid" data-slot="reserves-save-range">
                        Save as range…
                      </PanelButton>
                    )}
                    {savingRange !== null && (
                      <span className="flex items-center gap-1" data-slot="reserves-save-range-form">
                        <CellInput className="w-28 border-input" value={savingRange} label="The new range's name" placeholder="Range name" onChange={setSavingRange} />
                        <PanelButton row variant="default" disabled={!savingRange.trim()} onClick={() => void saveAsRange(savingRange)} data-slot="reserves-save-range-make">
                          Save
                        </PanelButton>
                        <PanelButton row onClick={() => setSavingRange(null)}>
                          Cancel
                        </PanelButton>
                      </span>
                    )}
                    <Check checked={inView} onChange={(c) => void filterTheView(c)} label="Filter the view too" slot="reserves-in-view" title="Draw only the solids on the leaves the filter keeps, on the table's layer, as a layer's filter does. Saved with the project; untick to draw them all again">
                      In the view too
                    </Check>
                    <Check checked={coalOnly} disabled={!inView} onChange={(c) => setCoalOnly(c)} label="Coal solids only" slot="reserves-coal-only" title="Only the coal solids on the leaves kept, by the material the seam cut gave them: a bench's waste isn't drawn">
                      Coal only
                    </Check>
                  </RibbonRow>
                </RibbonGroup>
                {view === 'grid' && (
                  <RibbonGroup name="Grid view">
                    <RibbonRow>
                      {(analyse?.views.length ?? 0) > 0 && (
                        <Select className="h-6 w-36" aria-label="Open a saved view of the grid" value={viewOpen} onChange={(e) => openView(e.target.value)} data-slot="grid-view-pick">
                          <option value="">View…</option>
                          {analyse?.views.map((v) => (
                            <option key={v.id} value={v.name}>
                              {v.name}
                            </option>
                          ))}
                        </Select>
                      )}
                      {savingView === null ? (
                        <PanelButton
                          row
                          onClick={() => setSavingView(viewOpen)}
                          title="Keep what the grid shows, its filter, grouping, fields and sort, as a view of the table by name; it opens again here and from Analyse › Saved views"
                          data-slot="grid-save-view"
                        >
                          Save view…
                        </PanelButton>
                      ) : (
                        <span className="flex items-center gap-1" data-slot="grid-save-view-form">
                          <CellInput className="w-32 border-input" value={savingView} label="The view's name" placeholder="View name" onChange={setSavingView} />
                          <PanelButton row variant="default" disabled={!savingView.trim()} onClick={() => void saveView(savingView)} data-slot="grid-save-view-make">
                            Save
                          </PanelButton>
                          <PanelButton row onClick={() => setSavingView(null)}>
                            Cancel
                          </PanelButton>
                        </span>
                      )}
                    </RibbonRow>
                  </RibbonGroup>
                )}
                <RibbonGroup name="Show">
                  <RibbonRow>
                    {view === 'grid' ? (
                      <Choice value={fields} options={FIELDS} labels={{ key: 'Main fields', all: 'Every field' }} onChange={setFields} label="Which fields: Main fields (in situ, ROM, scheduled and the ratios) or Every field" />
                    ) : (
                    <span className="flex items-center gap-1" role="group" aria-label="Open the tree down to a level" data-slot="down-to">
                      <span className="text-muted-foreground">Down to</span>
                      <span className="inline-flex h-7 overflow-hidden rounded-md border border-input">
                        {levelsNow.slice(0, -1).map((l, i) => (
                          <button key={l} type="button" className="border-l border-input px-2 first:border-l-0 hover:bg-accent disabled:opacity-50" disabled={!tree} onClick={() => downTo(i + 1)} data-level={l}>
                            {l}
                          </button>
                        ))}
                      </span>
                    </span>
                    )}
                  </RibbonRow>
                  <RibbonRow>
                    <TextInput
                      size="sm"
                      className="w-32"
                      label="Find a node by its words, top down: 3 B7"
                      placeholder="Find: 3 B7"
                      value={finding}
                      onChange={setFinding}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') findIt(finding);
                        if (e.key === 'Escape') setFinding('');
                      }}
                      data-slot="find-node"
                    />
                    <Check checked={changedOnly && !!ranSaid} disabled={!ranSaid || ranSaid.count === 0} onChange={setChangedOnly} label={ranSaid ? `Only the ${numbered(ranSaid.count, 'leaf', 'leaves')} the last Run changed, and the nodes above, in the tree and across` : 'After a Run: only what it changed'} slot="changed-only">
                      Changed only
                    </Check>
                  </RibbonRow>
                </RibbonGroup>
                <RibbonGroup name="Picked node" className="flex-row items-center gap-0.5">
                  <RibbonButton
                    icon={<Footprints />}
                    disabled={!canOpenColumn}
                    title={canOpenColumn ? 'This block in the Reserves case tab: the whole case a step at a time with this block on the map, its strip log and its units before and after each step' : 'Pick a block, or a seam or bench of one, to open it in the Reserves case tab'}
                    onClick={() => openNotebook(table.id, columnNode)}
                    slot="picked-open-case"
                  >
                    Open in the case
                  </RibbonButton>
                  <RibbonButton icon={<MousePointerSquareDashed />} title="Pick the solids this node was made from, on the leaves the filter keeps, in the view, the tree and Blocks" onClick={() => void selectSolids()} slot="picked-select">
                    Select its solids
                  </RibbonButton>
                  <RibbonButton
                    icon={<Focus />}
                    pressed={alone?.key === isolatedKey}
                    title={alone?.key === isolatedKey ? 'Put back the layers and objects that were showing before Isolate' : 'Show only the solids this node was made from, on the leaves the filter keeps, zoomed to. Pressed again, everything comes back as it was'}
                    onClick={() => void isolateSolids()}
                    slot="picked-isolate"
                  >
                    {alone?.key === isolatedKey ? 'Show what was shown' : 'Isolate its solids'}
                  </RibbonButton>
                  {tableLayers.length > 0 && (
                    <span className="flex items-center" data-slot="reserves-layers">
                      <RibbonButton
                        icon={<Layers />}
                        pressed={alone?.key === layersKey}
                        title={alone?.key === layersKey ? 'Put the layers back as they were' : `Turn the table's solids' layers on (${tableLayers.map((l) => l.name).join(', ')}) and every other layer off; again, the layers as they were`}
                        onClick={() => void showTableLayers()}
                      >
                        {alone?.key === layersKey ? 'Back' : 'Show'}
                      </RibbonButton>
                      {/* Its layers named, for a reader of the screen; the tip says them to the eye. */}
                      <span className="sr-only">{tableLayers.map((l) => l.name).join(', ')}</span>
                    </span>
                  )}
                </RibbonGroup>
              </>
            )}
            {ribbonTab === 'setup' && (
              <>
                <RibbonGroup name="Structure" className="flex-row items-center gap-0.5">
                  {levelsButton}
                  {fieldsButton}
                  {needing > 0 && (
                    <RibbonButton icon={<CircleAlert className="text-warning" />} title={`${needing} tonnages or qualities with no basis: Fields, showing only those`} onClick={() => toSheet('fields', { needsOnly: true })} slot="setup-needs-basis">
                      {needing} need a basis
                    </RibbonButton>
                  )}
                </RibbonGroup>
                <RibbonGroup name="Dataflow" className="flex-row items-center gap-0.5">
                  {parametersButton}
                  {dataflowButton}
                  <RibbonButton icon={<Footprints />} pressed={tableView === 'recipe'} title="A block followed through its reserves dataflow in place of the table: what each step read and did" onClick={() => setTableView(tableView === 'recipe' ? 'table' : 'recipe', tableId)} slot="setup-step-at-a-time">
                    A step at a time
                  </RibbonButton>
                  <RibbonButton icon={<Settings2 />} title="Its add-ons, settings tables in order and where each field comes from" onClick={() => toSheet('dataflow', { form: 'settings' })} slot="setup-settings">
                    All settings
                  </RibbonButton>
                </RibbonGroup>
                <RibbonGroup name="Inputs" className="flex-row items-center gap-0.5">
                  {inputsButton}
                  <RibbonButton icon={<Plus />} title="Block solids copied or moved onto a layer of its own, a row a solid" onClick={() => toSheet('inputs', { form: 'solids' })} slot="setup-add-solids">
                    From solids
                  </RibbonButton>
                  <RibbonButton icon={<Keyboard />} title="A row typed in, each field and its value" onClick={() => toSheet('inputs', { form: 'hand' })} slot="setup-add-hand">
                    By hand
                  </RibbonButton>
                  {forms && formButton('template')}
                  {forms && formButton('again')}
                  <RibbonButton
                    icon={<FileUp />}
                    pressed={updating}
                    title="Enter values on the table's leaves from a CSV, matched on its levels (block and seam, say), into columns of your own: what it matches and changes shown first. The run's own numbers are never written over"
                    onClick={() => setUpdating((u) => !u)}
                    slot="setup-update-records"
                  >
                    Update records…
                  </RibbonButton>
                </RibbonGroup>
                <RibbonGroup name="What it has">
                  <span className="flex items-center text-muted-foreground" data-slot="table-has">
                    {[
                      tree && count(filtered ? `${fmt(tree.leaves)} of ${wordsOf(filterRows.length, 'leaf', 'leaves')}` : wordsOf(tree.leaves, 'leaf', 'leaves'), 'Every leaf a row, in the Grid', () => setView('grid'), 'has-leaves'),
                      breakdown && count(`${wordsOf(breakdown.levels.length, 'level', 'levels')}${breakdown.levels.length > 0 ? `: ${breakdown.levels.join(' › ')}` : ''}`, 'Its levels top down and their positions, in Levels', () => flipSheet('levels'), 'has-levels'),
                      fieldCount !== null && count(wordsOf(fieldCount, 'field', 'fields'), 'How each field splits and adds, its basis and unit', () => flipSheet('fields'), 'has-fields'),
                      listed && count(wordsOf(listed.inputs.length, 'input', 'inputs'), listed.inputs.join(', ') || 'Nothing goes in yet', () => flipSheet('inputs'), 'has-inputs'),
                      listed && count(wordsOf(listed.steps.length, 'step', 'steps'), listed.steps.join(', ') || 'No steps yet', () => flipSheet('dataflow'), 'has-steps'),
                      count(wordsOf(ownTables.length, 'parameter table', 'parameter tables'), ownTables.map((o) => o.name).join(', ') || 'None of its own yet', () => flipSheet('parameters'), 'has-parameters'),
                    ]
                      .filter(Boolean)
                      .map((c, i) => (
                        <Fragment key={i}>
                          {i > 0 && <span aria-hidden="true">·</span>}
                          {c}
                        </Fragment>
                      ))}
                  </span>
                </RibbonGroup>
              </>
            )}
            {ribbonTab === 'analyse' && (
              <>
                <RibbonGroup name="Look across" className="flex-row items-center gap-0.5">
                  {/* In the table's place with the tree beside it; pressed again, Breakdown. */}
                  <RibbonButton
                    icon={<BarChart3 />}
                    pressed={onTable && view === 'chart'}
                    disabled={empty}
                    title="A field along the strips or any level, stacked by another, over the leaves under the node picked: the chart, then the same numbers as a pivot table"
                    onClick={() => setView(onTable && view === 'chart' ? 'breakdown' : 'chart')}
                    slot="analyse-open"
                  >
                    Chart and pivot
                  </RibbonButton>
                </RibbonGroup>
                <RibbonGroup name="Kept with the table" className="flex-row items-center gap-0.5">
                  {sheetButton('views', <Bookmark />, 'Saved views', 'Its saved views of the Grid: a filter, groups, fields and sort kept by name', 'analyse-views')}
                  {sheetButton('ranges', <Filter />, 'Ranges', 'Named filters of its leaves: made, changed, shown and isolated', 'ranges-open')}
                  {sheetButton('measures', <Sigma />, 'Measures', 'Numbers written once on this table, each worked on the totals of whatever it is shown for: the Schedule pages, cases and report read them from here', 'analyse-measures')}
                  {sheetButton('checks', <ListChecks />, 'Checks', 'Whether its numbers hold: no rows like these, a total within a tolerance, or every block balances', 'analyse-checks')}
                </RibbonGroup>
                <RibbonGroup name="Beside it" className="flex-row items-center gap-0.5">
                  {sheetButton('compare', <GitCompare />, 'Compare with…', "Another table set beside this one: its recipe's differences first, then the totals", 'analyse-compare')}
                  {sheetButton('report', <FileText />, 'Report', 'Every saved chart with its numbers, written beside the project and opened in your browser', 'analyse-report')}
                </RibbonGroup>
              </>
            )}
            {ribbonTab === 'share' && (
              <>
                <RibbonGroup name="Export" className="flex-row items-center gap-0.5">
                  <RibbonButton icon={<Download />} disabled={!breakdown || empty} title={view === 'grid' ? 'The grid as shown, its groups and the leaves opened, as CSV, exact values' : "This node's breakdown as CSV, exact values"} onClick={saveCsv} slot="share-csv">
                    CSV
                  </RibbonButton>
                </RibbonGroup>
                {forms && (
                  <RibbonGroup name="Table" className="flex-row items-center gap-0.5">
                    {formButton('copy')}
                  </RibbonGroup>
                )}
                {forms && (
                  <RibbonGroup name="Library" className="flex-row items-center gap-0.5">
                    {formButton('save')}
                    {formButton('add')}
                  </RibbonGroup>
                )}
              </>
            )}
          </FrameTools>
        </FrameTop>
      )}
      {forms}
      {updating && <UpdateRecords target={{ of: 'table', table: table.id }} keys={[...levelsNow, 'case']} what={['leaf', 'leaves']} onClose={() => setUpdating(false)} />}
      <div className="flex min-h-0 flex-1">
      <div className="flex min-h-0 min-w-0 flex-1 flex-col" data-slot="table-main">
      <div className={cn('flex min-h-0 flex-1 flex-col', onTable && 'hidden')} data-slot="table-other">
        {other}
      </div>
      <div className={cn('flex min-h-0 flex-1', !onTable && 'hidden')} data-slot="table-body">
        <div className={cn('flex w-52 shrink-0 flex-col border-r border-border', view === 'grid' && !picker && 'w-44', empty && 'hidden')}>
          {picker && <div className="flex items-center gap-1 border-b border-border px-2 py-1">{picker}</div>}
          {view === 'grid' ? (
            <div className="min-h-0 flex-1 overflow-auto p-2">
              <GroupBy
                vertical
                value={groupBy}
                options={(grid?.groups ?? levelsNow).filter((g) => g !== 'case')}
                onChange={(next) => {
                  setGroup(groupsKept(next, grid?.groups ?? levelsNow));
                  setGridOpen([]);
                }}
              />
              <WhenDug
                table={tableId}
                scenarios={scenarios ?? []}
                by={by}
                onChange={(next) => {
                  setBy(next);
                  setGridOpen([]);
                  setPickedRow(null);
                }}
              />
              <div className="mt-3 flex flex-col gap-1" data-slot="add-column">
                <button
                  type="button"
                  className="self-start text-muted-foreground hover:text-foreground hover:underline"
                  title="A column worked out from each leaf by a formula, as the dataflow's formulas are: a strip ratio, a value, a test on each leaf. Worked out when shown, never kept as numbers"
                  onClick={() => (setFromSchedule(false), setCalcOpen({ editing: null }))}
                >
                  + Calculated
                </button>
                <TextButton className="self-start" title="What a scenario's last run did on each row: when a process started and finished, its digger, how much was done. Read from the run where it stands, so they follow it" onClick={() => (setCalcOpen(null), setFromSchedule(true))}>
                  + From the schedule
                </TextButton>
                {adding === null ? (
                  <button
                    type="button"
                    className="self-start text-muted-foreground hover:text-foreground hover:underline"
                    title="A column of your own beside the run's: typed or pasted on each leaf, kept by the leaf when the table runs again. The run's own numbers are never typed over"
                    onClick={() => setAdding({ name: '', words: false })}
                  >
                    + Column
                  </button>
                ) : (
                  <>
                    <TextInput
                      size="sm"
                      autoFocus
                      label="The new column's name"
                      placeholder="name, Enter"
                      value={adding.name}
                      onChange={(value) => setAdding({ ...adding, name: value })}
                      onKeyDown={(e) => {
                        if (e.key === 'Escape') setAdding(null);
                        if (e.key === 'Enter') void addColumn();
                      }}
                    />
                    <Choice value={adding.words ? 'words' : 'numbers'} options={['numbers', 'words'] as const} labels={{ numbers: 'Numbers', words: 'Words' }} onChange={(v) => setAdding({ ...adding, words: v === 'words' })} label="What the new column holds" />
                  </>
                )}
              </div>
            </div>
          ) : (
            <>
            <div className="flex shrink-0 items-baseline gap-2 border-b border-border px-2 py-1" data-slot="tree-head">
              <span className="font-semibold">Nodes</span>
              {tree?.coal_of && <span className="ml-auto text-xs text-muted-foreground">{coalWords(tree.coal_of)}, kt</span>}
            </div>
            <RightClickMenu menuFor={treeMenu}>
              <div className="min-h-0 flex-1 overflow-auto py-1" role="tree" aria-label="Levels" onKeyDown={treeKeys}>
                {tree && <TreeRow n={top ?? tree} depth={0} node={node} leaf={leaf} expanded={expanded} setExpanded={setExpanded} show={show} only={onlyChanged} />}
              </div>
            </RightClickMenu>
            </>
          )}
        </div>
        <div className="flex min-w-0 flex-1 flex-col">
          <div className={cn('flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b border-border px-2 py-1', empty && (!framed || (!said && runLine === null && !ranSaid)) && 'hidden')} data-slot="table-pick-line">
            <span className={cn('flex items-center gap-1', empty && 'hidden')} aria-label="Node shown">
              {(view === 'breakdown' || view === 'balance') && <span className="font-semibold">{SHOW_LABELS[view]}:</span>}
              {crumbs.map((c, i) => (
                <Fragment key={keyOf(c.path)}>
                  {i > 0 && <span className="text-muted-foreground">›</span>}
                  <button type="button" className={cn('rounded px-1 hover:bg-accent', i === crumbs.length - 1 && 'font-semibold text-primary')} onClick={() => show(c.path)}>
                    {c.label}
                  </button>
                </Fragment>
              ))}
            </span>
            {!empty && (view === 'breakdown' || view === 'balance') && breakdown && (
              <span className="flex flex-wrap items-center gap-x-1.5 text-muted-foreground" data-slot="breakdown-summary">
                <span>{nodeSummary(breakdown, node, across, look.total)}</span>
                {nodeHere && nodeHere.children.length > 1 && nodeHere.children.length <= 20 && (
                  <>
                    <span>· its {plural(breakdown.levels[node.length] ?? 'node')}:</span>
                    {nodeHere.children.map((c) => (
                      <button key={keyOf(c.path)} type="button" className="rounded border border-border px-1.5 text-foreground hover:bg-accent" onClick={() => show(c.path)} data-slot="summary-child">
                        {childWords(breakdown.levels[node.length], c.label)}
                      </button>
                    ))}
                  </>
                )}
              </span>
            )}
            {inFrame && (said || runLine !== null || ranSaid) && (
              <FrameSaid inline={framed} slot="table-foot" data={{ table: tableId }}>
                <span className="flex flex-wrap items-center gap-x-3">
                  {runLine !== null && (
                    <span className="text-muted-foreground" data-slot="table-running">
                      {runLine}
                    </span>
                  )}
                  <SaidLine said={said} inline slot="reserves-said" />
                  {ranSaid && runLine === null && (
                    <span className="text-foreground" data-slot="table-run-changed" data-leaves={ranSaid.count}>
                      Last Run: {ranSaid.line}.
                    </span>
                  )}
                </span>
              </FrameSaid>
            )}
          </div>
          {error && <div className="px-2 py-1 text-destructive">{error}</div>}
          {changedLine && (
            <div className="flex items-center gap-2 px-2 py-1 text-warning" data-slot="table-changed">
              <span>{changedLine}: {until}.</span>
              <Button variant="outline" size="sm" className="h-6 px-2 text-xs" disabled={rerunning} title="Run the reserves dataflow again for every block into this table, on what's saved: the table's next revision, one undo" onClick={() => void runAgain()}>
                {rerunning ? 'Running…' : 'Run again'}
              </Button>
            </div>
          )}
          {(view === 'breakdown' || view === 'balance') && breakdown && breakdown.hidden > 0 && (
            <div className="px-2 py-1 text-warning">
              The first {fmt(breakdown.columns.length - 1)} of {fmt(breakdown.columns.length - 1 + breakdown.hidden)} leaves shown: pick a strip or block for the rest. The total holds them all.
            </div>
          )}
          {view === 'breakdown' && !empty && opens.length > 0 && (
            <p className="max-w-[82ch] shrink-0 px-2 py-2 text-base" data-slot="breakdown-lead" data-lead={opens.map((s) => s.words).join('')}>
              <Words said={opens} />
            </p>
          )}
          {view === 'grid' && calcOpen && (
            <CalculatedEditor
              key={calcOpen.editing?.name ?? '+'}
              table={table.id}
              numbers={(grid?.every ?? []).filter((c) => !c.text && (c.kind !== 'calculated' || c.rule?.by === 'sum')).map((c) => c.name)}
              levels={grid?.levels ?? []}
              editing={calcOpen.editing}
              picked={pickedRow}
              onClose={() => setCalcOpen(null)}
            />
          )}
          {view === 'grid' && fromSchedule && !calcOpen && <FromSchedule table={table.id} taken={(grid?.every ?? []).map((c) => c.name)} onClose={() => setFromSchedule(false)} />}
          {view === 'grid' && grid && grid.said.length > 0 && (
            <div className="px-2 py-1 text-warning" data-slot="grid-said">
              {grid.said.map((s) => (
                <div key={s}>{s}</div>
              ))}
            </div>
          )}
          {view === 'grid' && grid && (
            <div className="min-h-0 flex-1" data-slot="reserves-grid">
              <TableGrid
                grid={grid}
                sort={gridSort}
                onSort={(c) => setGridSort((s) => nextSort(s, c))}
                onToggle={(p) => setGridOpen((o) => toggleGroup(o, p))}
                onRow={pickRow}
                lit={rowLit}
                rowWords={['leaf', 'leaves']}
                editable={(r, c) => !by && r.kind === 'leaf' && c.kind === 'entered'}
                onEdit={(c, cells) => void enter(c, cells)}
                onRemove={(c) => void removeColumn(c)}
                onEditCalc={(c) => c.calculated && setCalcOpen({ editing: c.calculated })}
                colours={colours}
                groupedBy={grid.period ? [grid.period, ...groupBy] : groupBy}
                headLines={(c) => [
                  colourLine(c.name),
                  'line',
                  { label: "Sort each group's rows by it", act: () => setGridSort((s) => nextSort(s, c.name)) },
                  ...(c.calculated ? [{ label: 'Its formula…', act: () => setCalcOpen({ editing: c.calculated ?? null }) }] : []),
                  { label: 'Its rule and basis…', act: () => toSheet('fields', { focus: c.name }), tip: 'How it splits and adds, its basis and unit, in Fields' },
                ]}
              />
            </div>
          )}
          <RightClickMenu menuFor={tableMenu}>
          <div
            ref={scroller}
            className={cn('min-h-0 flex-1 overflow-auto', view !== 'breakdown' && view !== 'balance' && 'hidden')}
            onScroll={(e) => {
              const box = e.currentTarget;
              setScrolled({ left: box.scrollLeft, width: box.clientWidth });
            }}
          >
            {empty && (
              <div className="max-w-md space-y-2 p-4" data-slot="table-empty">
                <p className="font-semibold">{table.name} is empty.</p>
                <p className="text-muted-foreground">Fill it from block solids, rows typed in by hand, or a template that makes it a reserves table from block solids. Its levels and fields come with what goes in, or are added on Levels and Fields first.</p>
                <div className="flex flex-wrap items-center gap-1">
                  <PanelButton row onClick={() => toSheet('inputs', { form: 'solids' })} title="Block solids copied or moved onto a layer of its own, a row a solid" data-slot="empty-add-solids">
                    + From solids
                  </PanelButton>
                  <PanelButton row onClick={() => toSheet('inputs', { form: 'hand' })} title="A row typed in, each field and its value" data-slot="empty-add-hand">
                    + By hand
                  </PanelButton>
                  {forms && (
                    <PanelButton row onClick={() => askTableForm(tableId, 'template')} title="A reserves table from block solids: their coal interrogated, the reserves dataflow, a check, then run" data-slot="empty-template">
                      Use a template…
                    </PanelButton>
                  )}
                </div>
              </div>
            )}
            {breakdown && !empty && view === 'balance' && <ReservesBalance fields={breakdown.fields} node={nodeCalled(breakdown)} table={tableId} path={node} />}
            {breakdown && !empty && view === 'breakdown' && (
              <table className="table-fixed border-separate border-spacing-0 tabular-nums" style={{ width: FIELD_WIDTH + order.length * COLUMN_WIDTH }} data-slot="reserves-breakdown" data-columns={order.length}>
                <thead className="sticky top-0 z-10 bg-card">
                  <tr>
                    <th
                      className="sticky left-0 z-20 truncate border-b border-border bg-card px-2 py-1 text-left font-semibold"
                      style={{ width: FIELD_WIDTH }}
                      title={`The node picked: ${crumbs.map((c) => c.label).join(' › ')}`}
                    >
                      <span className="flex items-center gap-1.5">
                        <span className="min-w-0 flex-1 truncate" data-slot="breakdown-corner">
                          {crumbs.map((c) => c.label).join(' › ')}
                        </span>
                        <span className="font-normal">
                          <Choice value={fields} options={FIELDS} labels={{ key: 'Main', all: 'Every' }} onChange={setFields} label="Which fields: Main fields (in situ, ROM, scheduled and the ratios) or Every field" />
                        </span>
                      </span>
                    </th>
                    {spaceBefore > 0 && <th style={{ width: spaceBefore }} className="border-b border-border" />}
                    {onScreen.map((i) => {
                      const c = breakdown.columns[i];
                      const marked = leaf !== null && startsWith(leaf, c.path) && c.depth > 0;
                      return (
                        <th
                          key={keyOf(c.path)}
                          data-col={c.path.join(' > ')}
                          data-node={JSON.stringify(c.path)}
                          data-total={c.depth === 0 ? 'yes' : undefined}
                          style={{ width: COLUMN_WIDTH }}
                          className={cn(
                            'truncate border-b border-border px-2 py-1 text-right font-medium whitespace-nowrap',
                            c.depth === 0 && 'border-l bg-muted/50 font-semibold',
                            !sortField && groupStarts.has(i) && 'border-l border-border',
                            c.depth > 1 && 'font-normal text-muted-foreground',
                            marked && 'text-primary',
                          )}
                          title={c.depth === 0 ? `Total of ${crumbs.map((x) => x.label).join(' › ')}: ${fmt(c.leaves)} lea${c.leaves === 1 ? 'f' : 'ves'}` : `${c.path.join(' › ')}: ${fmt(c.leaves)} lea${c.leaves === 1 ? 'f' : 'ves'}. Click to pick it`}
                        >
                          {c.depth === 0 ? (
                            'Total'
                          ) : (
                            <span className="inline-flex max-w-full items-center gap-0.5">
                              {c.opens && (
                                <button type="button" className="shrink-0 text-muted-foreground hover:text-foreground" onClick={() => toggleOpen(c.path)} aria-label={`${c.open ? 'Close' : 'Open'} ${c.label}`}>
                                  {c.open ? <ChevronDown className="size-3" /> : <ChevronRight className="size-3" />}
                                </button>
                              )}
                              <button type="button" className="truncate hover:underline" onClick={() => show(c.path)} data-slot="column-pick">
                                {c.label}
                              </button>
                            </span>
                          )}
                        </th>
                      );
                    })}
                    {spaceAfter > 0 && <th style={{ width: spaceAfter }} className="border-b border-border" />}
                  </tr>
                </thead>
                <tbody>
                  {rows.map((r) =>
                    r.kind === 'folder' ? (
                      <tr key={`f:${r.key}`} data-folder={r.key}>
                        <td className={cn('sticky left-0 border-b border-border bg-card py-0.5 font-semibold', r.depth === 0 ? 'px-2 pt-1.5' : 'pl-5 text-muted-foreground')}>
                          <button type="button" className="inline-flex items-center gap-0.5" onClick={() => toggleFolded(r.key)} aria-label={`${folded.has(r.key) ? 'Open' : 'Fold'} ${r.key}`}>
                            {folded.has(r.key) ? <ChevronRight className="size-3" /> : <ChevronDown className="size-3" />}
                            {r.label}
                          </button>
                        </td>
                        <td colSpan={onScreen.length + (spaceBefore > 0 ? 1 : 0) + (spaceAfter > 0 ? 1 : 0)} className="border-b border-border" />
                      </tr>
                    ) : (
                      <tr key={r.key} data-field={r.key} className="group hover:bg-accent/40">
                        <td className={cn('sticky left-0 truncate bg-card py-px pr-2', r.depth === 1 ? 'pl-5' : 'pl-8')} title={`${r.key} ${unitName(r.unit)}`}>
                          {r.label} <span className="text-muted-foreground">{unitName(r.unit)}</span>
                          <ColourThisButton by={byField(r.key)} material={materialIn(r.key)} name={r.key} className={cn('ml-1 align-middle opacity-0 group-hover:opacity-100 focus:opacity-100', colours.on(r.key) && 'opacity-100')} />
                        </td>
                        {spaceBefore > 0 && <td />}
                        {onScreen.map((i) => {
                          const c = breakdown.columns[i];
                          const zero = !r.field.words && r.field.values[i] === 0;
                          return (
                            <td
                              key={keyOf(c.path)}
                              data-col={c.path.join(' > ')}
                              data-node={JSON.stringify(c.path)}
                              title={r.field.words ? (r.field.words[i] ?? undefined) : undefined}
                              className={cn(
                                'truncate px-2 py-px text-right whitespace-nowrap',
                                c.depth === 0 && 'border-l border-border bg-muted/50 font-semibold',
                                c.depth === 1 && 'font-medium',
                                !sortField && groupStarts.has(i) && 'border-l border-border',
                                c.depth > 1 && 'text-muted-foreground',
                                leaf !== null && c.depth > 0 && samePath(leaf.slice(0, c.path.length), c.path) && 'text-primary',
                              )}
                            >
                              <ColourDot colour={colours.dot(r.key, r.field.words ? r.field.words[i] : (r.field.values[i] ?? null), c.leaves === 1)} />
                              {/* A zero shows as a quiet dash (decision 0121, decision 4). */}
                              {zero ? <span className="text-muted-foreground/60">–</span> : cellText(r.field, i)}
                              {/* What the last Run changed, under the number (ws5). */}
                              {diffs.get(r.key)?.[i] != null && (
                                <div className="text-xs leading-none text-edited" data-slot="cell-diff">
                                  {diffText(diffs.get(r.key)?.[i] as number, r.field.unit)}
                                </div>
                              )}
                            </td>
                          );
                        })}
                        {spaceAfter > 0 && <td />}
                      </tr>
                    ),
                  )}
                </tbody>
              </table>
            )}
          </div>
          </RightClickMenu>
          {/* Analyse's chart and pivot, one page (decisions 0121 and 0149), in the table's place, the tree's pick setting what goes in. */}
          {view === 'chart' && table && breakdown && <AnalyseChart table={table} levels={breakdown.levels} seam={breakdown.seam} node={node} when={when} pick={pickWords} crumbs={pickedWords} />}
        </div>
      </div>
      </div>
      {!docked && <TableSheets table={table} onRun={() => void runTable()} running={runLine !== null} stale={outOfDate} />}
      </div>
    </div>
  );
}

/** The tree's tonnes in words, by the field they're of: ROM coal for the scheduled or ROM coal tonnes, else in situ coal. */
function coalWords(field: string): string {
  return field.startsWith('Insitu') ? 'in situ coal' : 'ROM coal';
}

function TreeRow({
  n,
  depth,
  node,
  leaf,
  expanded,
  setExpanded,
  show,
  only,
}: {
  n: ReservesNode;
  depth: number;
  node: string[];
  leaf: string[] | null;
  expanded: Set<string>;
  setExpanded: (f: (e: Set<string>) => Set<string>) => void;
  show: (path: string[]) => void;
  /** Changed only (ws5): the nodes kept, by key; null keeps them all. */
  only: Set<string> | null;
}) {
  const k = keyOf(n.path);
  const isOpen = expanded.has(k);
  const shown = samePath(n.path, node);
  const holdsLeaf = leaf !== null && n.path.length > 0 && startsWith(leaf, n.path);
  const toggle = () =>
    setExpanded((e) => {
      const next = new Set(e);
      if (next.has(k)) next.delete(k);
      else next.add(k);
      return next;
    });
  return (
    <>
      <div
        role="treeitem"
        aria-selected={shown}
        aria-expanded={n.children.length > 0 ? isOpen : undefined}
        data-slot="reserves-node"
        data-path={n.path.join(' > ')}
        data-node={JSON.stringify(n.path)}
        tabIndex={shown ? 0 : -1}
        className={cn('flex min-w-0 cursor-pointer items-center gap-0.5 py-px pr-2 whitespace-nowrap hover:bg-accent', shown && 'bg-selection text-primary', !shown && holdsLeaf && 'text-primary')}
        style={{ paddingLeft: 4 + depth * 12 }}
        onClick={() => show(n.path)}
        title={`${fmt(n.leaves)} lea${n.leaves === 1 ? 'f' : 'ves'}`}
      >
        {n.children.length > 0 ? (
          <button
            type="button"
            className="text-muted-foreground"
            aria-label={`${isOpen ? 'Close' : 'Open'} ${n.label}`}
            onClick={(e) => {
              e.stopPropagation();
              toggle();
            }}
          >
            {isOpen ? <ChevronDown className="size-3" /> : <ChevronRight className="size-3" />}
          </button>
        ) : (
          <span className="w-3" />
        )}
        <span className="min-w-0 truncate" data-slot="reserves-node-label">
          {n.label}
        </span>
        {n.coal != null && (
          <span className="ml-auto shrink-0 pl-2 text-xs text-muted-foreground tabular-nums" data-slot="reserves-node-coal">
            {fmt(Math.round(n.coal / 1000))} kt
          </span>
        )}
      </div>
      {isOpen && n.children.filter((c) => !only || only.has(keyOf(c.path))).map((c) => <TreeRow key={keyOf(c.path)} n={c} depth={depth + 1} node={node} leaf={leaf} expanded={expanded} setExpanded={setExpanded} show={show} only={only} />)}
    </>
  );
}
