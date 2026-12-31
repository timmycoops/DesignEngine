/**
 * The panels that can be closed and reopened, and the dock each opens in (decision 0076): the tree on the left, a tool
 * as a tab in the tool dock on the right, in the place of Properties where that's docked (0148; else it's a card over the
 * view), and a table as a tab in the results dock under the view.
 * Kept free of React, so the tool list and the tests can read it.
 */
export type PanelId = 'layers' | 'properties' | 'strings' | 'from_surfaces' | 'surfaces' | 'move' | 'builder' | 'cut' | 'reserves' | 'workflow' | 'runlog' | 'restable' | 'tables' | 'case' | 'dataflows' | 'params' | 'results' | 'schedule' | 'face' | 'licence' | 'viewcontrols';

/**
 * Where a panel opens (decisions 0076, 0108): the tree on the left; the one tool slot on the right, a tool at a time;
 * the inspector (Properties, docked) in the same place while no tool is open; the tables under the view; or a document over the view, as a tab beside it. An
 * `item` is no dock of its own: it's an item of the Tables side's list, shown in the Tables panel's middle.
 */
export type Dock = 'left' | 'tools' | 'inspector' | 'results' | 'document' | 'item';

/**
 * The side of the app a panel is on (decisions 0108, 0123): Design for the view's work, Tables for the table work, Schedule
 * for a schedule played in the view.
 */
export type PanelSide = 'design' | 'tables' | 'schedule';

/** The tool dock's width: one width, so the view is as wide with every tool open as with one. */
export const TOOL_DOCK_WIDTH = 400;

/**
 * A dock at a time, with the room each panel asks for there: a width on the left and in the tool dock, and in the
 * results dock the height a table needs, which the dock grows to when it opens.
 */
export const PANELS: readonly { id: PanelId; title: string; dock: Dock; size: number; side?: PanelSide }[] = [
  { id: 'layers', title: 'Layers', dock: 'left', size: 280 },
  { id: 'properties', title: 'Properties', dock: 'inspector', size: TOOL_DOCK_WIDTH },
  { id: 'strings', title: 'Strings', dock: 'tools', size: TOOL_DOCK_WIDTH },
  { id: 'from_surfaces', title: 'Strings from surfaces', dock: 'tools', size: TOOL_DOCK_WIDTH },
  { id: 'surfaces', title: 'Surfaces', dock: 'tools', size: TOOL_DOCK_WIDTH },
  { id: 'move', title: 'Move and copy', dock: 'tools', size: TOOL_DOCK_WIDTH },
  { id: 'builder', title: 'Builder', dock: 'tools', size: TOOL_DOCK_WIDTH },
  { id: 'cut', title: 'Cut solids', dock: 'tools', size: TOOL_DOCK_WIDTH },
  { id: 'reserves', title: 'Reserves', dock: 'tools', size: TOOL_DOCK_WIDTH },
  // The workflow and its canvas, one document over the view (decision 0108, decision 7).
  { id: 'workflow', title: 'Workflow', dock: 'document', size: 0 },
  { id: 'licence', title: 'Licence', dock: 'tools', size: TOOL_DOCK_WIDTH },
  { id: 'viewcontrols', title: 'View controls', dock: 'tools', size: TOOL_DOCK_WIDTH },
  { id: 'runlog', title: 'Run log', dock: 'results', size: 200 },
  // The Objects table under the view, and any other table picked at its head (Tables and scripts plan, decision 1). Kept
  // the Reserves table's id, so a saved layout finds it.
  { id: 'restable', title: 'Tables', dock: 'results', size: 400 },
  // The Tables side (decision 0108, workstream 4): one panel filling the window, its list down the left, the item picked
  // in the middle, and its items, each one tool for Find a command.
  { id: 'tables', title: 'Tables side', dock: 'results', size: 520, side: 'tables' },
  // The Schedule side (decision 0123): one panel filling the window, as the Tables side's does, its schedules down the
  // left, the view (lent by Design) with the timeline under it, and the schedule's setup and results under that.
  { id: 'schedule', title: 'Schedule side', dock: 'results', size: 520, side: 'schedule' },
  // The tables, each its grid, its recipe a step at a time and its own parameters (decision 0112), and the library.
  { id: 'case', title: 'Table', dock: 'item', size: 0, side: 'tables' },
  { id: 'dataflows', title: 'Library', dock: 'item', size: 0, side: 'tables' },
  // Not listed: asked for, they open in the table open (its Parameters, its grid), else the Library.
  { id: 'params', title: 'Parameters', dock: 'item', size: 0, side: 'tables' },
  { id: 'results', title: 'Results', dock: 'item', size: 0, side: 'tables' },
  // Block solids made a reserves table by four questions (decision 0116): opened from the list's + or the Solids row.
  // A design editor, not a result: a document over the view (decision 0108).
  { id: 'face', title: 'Face design', dock: 'document', size: 0 },
];

/** The side a panel is on: Design unless the list says otherwise. */
export const panelSide = (id: string): PanelSide => PANELS.find((p) => p.id === id)?.side ?? 'design';

/** An item of the Tables side's list rather than a panel of its own: it opens in the Tables panel. */
export const isItem = (id: string): boolean => PANELS.find((p) => p.id === id)?.dock === 'item';
