import { useEffect, useState } from 'react';
import { type PlantOn, tablePlants, type TableModelView } from '../bridge';
import { ok, PanelButton, refused, type Said, Select, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { CLEAN, densitiesFrom, FEED, plantMissing, setAt, USUAL_DENSITIES, usualOf } from './plantSums';
import { revisionsOf } from './objectsOnce';

/** The plants on a table, in its steps' order, read again whenever the project changes. */
export function usePlants(table: string): PlantOn[] {
  const { summary } = useWorkspace();
  const changed = revisionsOf(summary?.objects);
  const [plants, setPlants] = useState<PlantOn[]>([]);
  useEffect(() => {
    let live = true;
    void tablePlants(table)
      .then((p) => live && setPlants(p))
      .catch(() => live && setPlants([]));
    return () => {
      live = false;
    };
  }, [table, changed]);
  return plants;
}

/**
 * + Plant (Plant step plan, 0135): the densities it can be set to, the washability it washes and the coal it's fed. Adding it
 * puts a formula after the table's steps and a parameter table of the plant's numbers beside them; Run works its yields out.
 */
export function PlantForm({ table, model, onDone }: { table: { id: string; name: string }; model: TableModelView; onDone: (said: Said) => void }) {
  const { addPlant } = useWorkspace();
  const plants = usePlants(table.id);
  const numbers = model.fields.filter((f) => !f.text).map((f) => f.name);
  const sets = model.fraction_sets.map((s) => s.name);
  const [text, setText] = useState(USUAL_DENSITIES);
  const [picked, setPicked] = useState<{ name?: string; wash?: string; feed?: string; clean?: string }>({});
  const [busy, setBusy] = useState(false);
  const name = picked.name ?? (plants.length ? `Plant ${plants.length + 1}` : 'Plant');
  const wash = picked.wash ?? sets[0] ?? '';
  const feed = picked.feed ?? usualOf(FEED, numbers);
  const clean = picked.clean ?? usualOf(CLEAN, numbers);
  const densities = densitiesFrom(text);
  const missing = plantMissing({ densities, wash, feed, clean, name });
  const add = async () => {
    if (!densities) return;
    setBusy(true);
    const reply = await addPlant(table.id, { name: name.trim(), densities, wash, feed, clean });
    setBusy(false);
    onDone(reply.error ? refused(reply.error) : ok(`${name.trim()} added at ${densities.length} densities. Its numbers are starting values to change to your plant’s; Run works out its yields.`));
  };
  const pick = (key: 'wash' | 'feed' | 'clean', label: string, value: string, choices: string[]) => (
    <Select className="h-7 w-64" aria-label={label} value={value} onChange={(e) => setPicked((p) => ({ ...p, [key]: e.target.value }))}>
      <option value="">{key === 'wash' ? 'no washability yet' : 'pick a column'}</option>
      {choices.map((c) => (
        <option key={c} value={c}>
          {c}
        </option>
      ))}
    </Select>
  );
  const row = 'grid grid-cols-[9rem_1fr] items-center gap-2';
  return (
    <div className="mb-2 flex flex-col gap-2 rounded border border-border p-2" data-slot="build-plant-form">
      <div className={row}>
        <span className="text-muted-foreground">Densities it can run</span>
        <TextInput className="h-7 w-64" label="The densities the plant can be set to" value={text} onChange={setText} />
      </div>
      <div className={row}>
        <span className="text-muted-foreground">Washability</span>
        {pick('wash', 'The washability it washes', wash, sets)}
      </div>
      <div className={row}>
        <span className="text-muted-foreground">ROM coal fed</span>
        {pick('feed', 'The ROM coal fed, air-dried tonnes', feed, numbers)}
      </div>
      <div className={row}>
        <span className="text-muted-foreground">Without its stone</span>
        {pick('clean', 'The coal in it without its stone, air-dried tonnes', clean, numbers)}
      </div>
      <div className={row}>
        <span className="text-muted-foreground">Name</span>
        <TextInput className="h-7 w-64" label="The plant's name, its columns' folder" value={name} onChange={(v) => setPicked((p) => ({ ...p, name: v }))} />
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <PanelButton row variant="default" disabled={!!missing || busy} onClick={() => void add()} data-slot="build-plant-add">
          Add the plant
        </PanelButton>
        <span className="min-w-0 flex-1 text-muted-foreground" data-slot="build-plant-missing">
          {missing || 'A yield, ash and product at each density on every record, from numbers you can change.'}
        </span>
      </div>
    </div>
  );
}

/** A plant's densities changed (Plant step plan, 0135): put on or taken off, one undo, a site's own changes to its formula kept. */
export function DensitiesForm({ table, plant, onDone, onClose }: { table: string; plant: PlantOn; onDone: (said: Said) => void; onClose: () => void }) {
  const { runRecord } = useWorkspace();
  const now = plant.densities.map(setAt).join(' ');
  const [text, setText] = useState(now);
  useEffect(() => setText(now), [now]);
  const densities = densitiesFrom(text);
  const same = densities?.map(setAt).join(' ') === now;
  const off = plant.densities.filter((d) => densities && !densities.includes(d));
  const change = async () => {
    const reply = await runRecord('table.plant_densities', { table, dataflow: plant.dataflow, densities });
    onDone(reply.error ? refused(reply.error) : ok(reply.record?.messages.at(-1) ?? 'changed'));
  };
  return (
    <div className="flex w-full flex-wrap items-center gap-2 rounded border border-border p-2" data-slot="plant-densities-form">
      <TextInput className="h-7 w-72" label={`The densities ${plant.name} can be set to`} value={text} onChange={setText} />
      <PanelButton row variant="default" disabled={!densities || same} onClick={() => void change()} data-slot="plant-densities-change">
        Change densities
      </PanelButton>
      <PanelButton row onClick={onClose}>
        Cancel
      </PanelButton>
      <span className="w-full text-muted-foreground" data-slot="plant-densities-said">
        {!densities ? 'Numbers from 1 to 3, such as 1.35 1.40 1.45' : off.length ? `Takes ${off.map(setAt).join(', ')} off the table, its columns with it.` : 'A density put on is worked out by the next Run.'}
      </span>
    </div>
  );
}
