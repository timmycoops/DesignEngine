import { KitDialog, PanelButton, TextButton } from '@/design-system/kit';
import { openingLine } from './tableFields';

/**
 * What opening changed (the Build Plan's "Fields and levels in the app plan", decision 6): each table saved before this
 * build, converted as the project opened, said on its own, not with the geology links. A table with fields needing a
 * basis has Set them…, which opens its Fields filtered to them. Nothing is saved in the new form until Save.
 */
export function OpeningChanged({ lines, onSet, onClose }: { lines: string[] | null; onSet: (table: string) => void; onClose: () => void }) {
  if (!lines || lines.length === 0) return null;
  return (
    <KitDialog open onClose={onClose} title="What opening changed" line="Each table saved before this build, converted as it opened. It's saved this way only when you save." foot={<PanelButton variant="default" onClick={onClose}>OK</PanelButton>}>
      <div className="flex flex-col gap-2 text-xs" data-slot="opening-changed">
        {lines.map((line) => {
          const { table, needs } = openingLine(line);
          return (
            <div key={line}>
              {line}
              {needs > 0 && (
                <TextButton tone="primary" className="ml-1" onClick={() => onSet(table)}>
                  Set them…
                </TextButton>
              )}
            </div>
          );
        })}
      </div>
    </KitDialog>
  );
}
