import { useSyncExternalStore } from 'react';
import { PanelButton } from '@/design-system/kit';
import { cardNow, cardShown, dockProperties, foldCard, onCard, openCard } from '@/workspace/propertiesCard';
import { useWorkspace } from '@/workspace/context';
import { fmt } from './format';
import { PickedProperties } from './PropertiesPanel';

/**
 * Properties over the top right of the view while something's picked (decision 0148): the view keeps its width whether
 * anything is picked or not. Folded, or with a tool open at the right, it's a tag with the pick's name; a click opens it.
 */
export function PropertiesCard() {
  const { summary, selection } = useWorkspace();
  const now = useSyncExternalStore(onCard, cardNow);
  const shown = cardShown(selection.length, now);
  if (shown === 'none') return null;
  if (shown === 'tag') {
    const name = selection.length > 1 ? `${fmt(selection.length)} picked` : (summary?.objects.find((o) => o.id === selection[0])?.name ?? '');
    return (
      <button
        type="button"
        data-slot="properties-tag"
        title={`${name}: open its properties over the view`}
        className="absolute top-2 right-2 z-10 flex h-8 max-w-60 items-center gap-1.5 rounded-md border bg-card px-3 text-xs shadow-md hover:bg-accent"
        onClick={openCard}
      >
        <span className="text-muted-foreground">Properties</span>
        <b className="min-w-0 truncate font-semibold">{name}</b>
      </button>
    );
  }
  return (
    // Down to the scale bar and the north arrow at the foot of the view, never over them.
    <section data-slot="properties-card" aria-label="Properties" className="absolute top-2 right-2 z-10 flex max-h-[calc(100%-84px)] w-80 flex-col overflow-hidden rounded-md border bg-card text-xs shadow-md">
      <PickedProperties
        buttons={
          <>
            {!now.tool && (
              <PanelButton row variant="ghost" data-slot="properties-dock" title="Keep Properties at the side, the view beside it" onClick={() => dockProperties(true)}>
                Dock
              </PanelButton>
            )}
            <PanelButton row variant="ghost" data-slot="properties-fold" title="Fold it to its name" onClick={foldCard}>
              Fold
            </PanelButton>
          </>
        }
      />
    </section>
  );
}
