import { useState } from 'react';
import { Field, PanelButton, refused, type Said, SaidLine, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { firstRow } from './parameterRows';

/**
 * New parameter (decision 0157): its name, first column and unit, and a folder if it has one. Made as the table's own and
 * read after its others, so it changes no number until it holds a value nothing else gives; opened on its Everywhere row,
 * ready to type. One undo takes it off.
 */
export function ParameterNew({ table, onDone }: { table: string; onDone: () => void }) {
  const { runRecord, openTool } = useWorkspace();
  const [name, setName] = useState('');
  const [column, setColumn] = useState('');
  const [unit, setUnit] = useState('');
  const [folder, setFolder] = useState('');
  const [said, setSaid] = useState<Said | null>(null);
  const [running, setRunning] = useState(false);
  const why = !name.trim() ? 'Give it a name' : !column.trim() ? 'Name its first column' : null;
  const add = async () => {
    if (why || running) return;
    setRunning(true);
    const reply = await runRecord('parameters.save', { name: name.trim(), content: firstRow(column, unit), belongs_to: table, ...(folder.trim() ? { folder: folder.trim() } : {}) });
    setRunning(false);
    const made = reply.record?.outputs.find((o) => o.change === 'created')?.id;
    if (!made) return setSaid(refused(reply.error ?? 'not made'));
    onDone();
    openTool('params', `cell:${made}:0:${column.trim()}`);
  };
  return (
    <form
      className="flex min-h-0 flex-1 flex-col gap-1.5 overflow-auto p-3 text-xs"
      data-slot="parameter-new-form"
      onSubmit={(e) => {
        e.preventDefault();
        void add();
      }}
    >
      <div className="text-sm font-semibold">New parameter</div>
      <Field label="Name">
        <TextInput value={name} onChange={(v) => (setName(v), setSaid(null))} label="Name of the new parameter" placeholder="Haul distance" className="w-56" autoFocus />
      </Field>
      <Field label="First column" hint="What a formula reads it by. More columns can be added once it's made.">
        <TextInput value={column} onChange={setColumn} label="Its first column" placeholder="distance" className="w-40" />
        <TextInput value={unit} onChange={setUnit} label="Unit of its first column" placeholder="unit" className="w-16" />
      </Field>
      <Field label="Folder">
        <TextInput value={folder} onChange={setFolder} label="Folder for the new parameter" placeholder="none" className="w-40" />
      </Field>
      <p className="mt-1 max-w-prose text-muted-foreground">It's read after this table's other parameters, so a column one of them gives is still theirs.</p>
      <SaidLine said={said} slot="parameter-new-said" />
      <div className="mt-1 flex gap-2">
        <PanelButton type="submit" variant="default" disabled={!!why || running} title={why ?? 'Make it, and type its value for everywhere; one undo takes it off'} data-slot="parameter-new-make">
          Add parameter
        </PanelButton>
        <PanelButton type="button" onClick={onDone}>
          Not now
        </PanelButton>
      </div>
    </form>
  );
}
