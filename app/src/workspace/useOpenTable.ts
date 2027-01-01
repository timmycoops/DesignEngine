import { useCallback } from 'react';
import { useWorkspace } from './context';
import { openItem } from './tablesSide';

/** A table in a tab of its own, its side brought to the front: `openItem` alone picks it, and a page on another side stays over it. */
export function useOpenTable(): (table: string) => void {
  const { openTool } = useWorkspace();
  return useCallback(
    (table) => {
      openItem('case', table);
      openTool('case');
    },
    [openTool],
  );
}
