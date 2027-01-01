import { Plus } from 'lucide-react';
import { useEffect, useState } from 'react';
import { parametersSplitSuggestion, type SplitSuggestion } from '@/bridge';
import { Card, IconButton, PanelButton, refused, type Said, SaidLine, saidOfError, Select, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { paramLabel } from './parameterRows';

type Part = SplitSuggestion['parts'][number];

/**
 * One big table of parameters split into parameters of their own columns (decision 0157): the parts suggested, each named
 * and its columns moved between them, then made in one run and one undo. The engine checks every block still takes the
 * value it takes now, and refuses a split that would change one.
 */
export function ParameterSplit({ id, name, units, onDone }: { id: string; name: string; units: Record<string, string>; onDone: (made: string | null) => void }) {
  const { runRecord } = useWorkspace();
  const [parts, setParts] = useState<Part[] | null>(null);
  const [byName, setByName] = useState<Record<string, string[]>>({});
  const [said, setSaid] = useState<Said | null>(null);
  const [running, setRunning] = useState(false);
  useEffect(() => {
    let live = true;
    void parametersSplitSuggestion(id)
      .then((s) => {
        if (!live) return;
        setParts(s.parts);
        setByName(s.by_name);
      })
      .catch((e) => live && setSaid(saidOfError(e)));
    return () => {
      live = false;
    };
  }, [id]);
  const move = (column: string, to: number) =>
    setParts((all) => (all ?? []).map((p, k) => ({ ...p, columns: k === to ? [...p.columns.filter((c) => c !== column), column] : p.columns.filter((c) => c !== column) })));
  const held = (parts ?? []).filter((p) => p.columns.length > 0);
  const unnamed = held.some((p) => !p.name.trim());
  const split = async () => {
    setRunning(true);
    const reply = await runRecord('parameters.split', { table: id, parts: held.map((p) => ({ name: p.name.trim(), columns: p.columns })) });
    setRunning(false);
    if (reply.error) return setSaid(refused(reply.error));
    onDone(reply.record?.messages[0] ?? null);
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2 overflow-auto p-3" data-slot="parameter-split">
      <p>
        {name} becomes a parameter for each group below, each with its own columns and only the rows that say something in them. Every block keeps the value it has now, checked before it's saved. One undo puts it back.
      </p>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] gap-2">
        {(parts ?? []).map((p, k) => (
          <Card key={k} slot="split-part" data-name={p.name} tight>
            <TextInput value={p.name} onChange={(name) => setParts((all) => (all ?? []).map((x, j) => (j === k ? { ...x, name } : x)))} label={`Name of part ${k + 1}`} className="w-full font-semibold" />
            {p.columns.length === 0 && <p className="mt-1 text-muted-foreground">No columns: left out</p>}
            {p.columns.map((c) => (
              <div key={c} className="mt-1 flex items-center gap-1" data-split-column={c}>
                <span className="min-w-0 flex-1 truncate" title={byName[c] ? `${c}, read from ${name} by ${byName[c].join(', ')}` : c}>
                  {paramLabel(c)}
                  {units[c] ? <span className="text-muted-foreground">, {units[c]}</span> : null}
                </span>
                {byName[c] ? (
                  <span className="shrink-0 text-muted-foreground" title={`${byName[c].join(', ')} asks for it from ${name} by name, so it stays there`}>
                    stays
                  </span>
                ) : (
                  <Select className="h-6 w-32 shrink-0" aria-label={`Part for ${paramLabel(c)}`} value={k} onChange={(e) => move(c, Number(e.target.value))}>
                    {(parts ?? []).map((x, j) => (
                      <option key={j} value={j}>
                        {x.name || `part ${j + 1}`}
                      </option>
                    ))}
                  </Select>
                )}
              </div>
            ))}
          </Card>
        ))}
        {parts && (
          <IconButton label="Another part" className="size-7" onClick={() => setParts([...parts, { name: '', columns: [] }])}>
            <Plus />
          </IconButton>
        )}
      </div>
      <SaidLine said={said} slot="split-said" />
      <div className="flex gap-2">
        <PanelButton variant="default" disabled={running || unnamed || held.length < 2} onClick={() => void split()} data-slot="split-make" title={unnamed ? 'Name every part that holds a column' : held.length < 2 ? 'A split needs two parts that hold a column' : undefined}>
          {held.length < 2 ? 'Split' : `Split into ${held.length}`}
        </PanelButton>
        <PanelButton onClick={() => onDone(null)}>Not now</PanelButton>
      </div>
    </div>
  );
}
