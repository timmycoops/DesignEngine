import type { DockviewApi } from 'dockview-react';

/**
 * The Tables side's dock of tabs (decision 0117, decision 4): the Tables tab, and a tab a table named for it. Kept free
 * of React, for the tests.
 */
export const HOME_TAB = 'tables-home';
const TABLE_PREFIX = 'table:';
/** A table's tab. */
export const tabOf = (table: string) => `${TABLE_PREFIX}${table}`;
/** The table a tab holds; none for the Tables tab. */
export const tableOfTab = (tab: string): string | null => (tab.startsWith(TABLE_PREFIX) ? tab.slice(TABLE_PREFIX.length) || null : null);

/** The dock itself, once made: for the bench, to lay tabs out side by side as a drag would. */
let dock: DockviewApi | null = null;
export const setTablesDock = (api: DockviewApi | null) => {
  dock = api;
};
export const tablesDock = (): DockviewApi | null => dock;
