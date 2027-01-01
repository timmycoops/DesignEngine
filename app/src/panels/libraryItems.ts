import { useEffect, useState } from 'react';
import { type LibraryItem, libraryItems } from '@/bridge';
import { useLibraryFile } from '@/workspace/libraryFile';

/** The library file's items, read again whenever the file changes. */
export function useLibraryItems(): { items: LibraryItem[]; error: string | null } {
  const library = useLibraryFile();
  const [items, setItems] = useState<LibraryItem[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    const again = () => setTick((t) => t + 1);
    window.addEventListener(LIBRARY_CHANGED, again);
    return () => window.removeEventListener(LIBRARY_CHANGED, again);
  }, []);
  useEffect(() => {
    let current = true;
    setError(null);
    if (!library) {
      setItems([]);
      return;
    }
    void libraryItems(library)
      .then((i) => current && setItems(i))
      .catch((e) => current && (setItems([]), setError(String(e))));
    return () => {
      current = false;
    };
  }, [library, tick]);
  return { items, error };
}
/** Told when a save wrote the library file, so its lists read it again. */
export const LIBRARY_CHANGED = 'zd-library-changed';
