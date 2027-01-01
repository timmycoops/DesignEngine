import { save } from '@tauri-apps/plugin-dialog';
import { BookDown, BookUp, Copy, LayoutTemplate, RefreshCw } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { type AddPreview, libraryAddPreview, type LibraryChanges, libraryChanges, type LibraryItem, libraryItems, libraryKind, librarySave, objectsAttributes, type OwnObject, type TableComparison, tableCompare, tableRecipe, type TemplateAdded, type TemplateHolds, templateHolds, type TemplatePart } from '@/bridge';
import { CellInput, Check, Disclosure, ObjectMenu, ok, PanelButton, refused, type Said, SaidLine, Select, TextButton } from '@/design-system/kit';
import { inFolders, sizeWords } from './parameterRows';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { fileName, setLibraryFile, useLibraryFile } from '@/workspace/libraryFile';
import { openItem, takeNaming } from '@/workspace/tablesSide';
import { numbered } from './format';
import { freeName } from './newCase';
import { useTableRanges } from './RangesView';
import { UseTemplate } from './ReservesTemplate';
import { TakeInAgain } from './TakeInAgain';
import { revisionsOf } from './objectsOnce';

/**
 * What's done to a table whole (decision 0112): Use a template… (decision 0117, decision 1), Take in again (decision
 * 0114), Copy table, Save to library and Add from library (Recipe and library plan, decisions 5, 7 and 8). Each is a form
 * asked from the table's ribbon (decision 0121, decision 3) that opens under it, one at a time; Compare with… is a sheet
 * beside the table (decision 10).
 */
export type TableForm = 'template' | 'again' | 'copy' | 'save' | 'add';

export const TABLE_FORMS: Record<TableForm, { icon: ReactNode; words: string; tip: string }> = {
  template: { icon: <LayoutTemplate className="size-3" />, words: 'Use a template…', tip: 'Reserves: its blocks, seam model and recipe asked, and its solids, Interrogate and reserves dataflow added as steps, one undo' },
  again: { icon: <RefreshCw className="size-3" />, words: 'Take in again…', tip: "Its own solids set beside the design as it is now, block by block by name: what's added, gone or changed, ticked to take in" },
  copy: { icon: <Copy className="size-3" />, words: 'Copy table…', tip: 'A copy with its own solids and its own recipe, to change one and compare' },
  save: { icon: <BookUp className="size-3" />, words: 'Save to library…', tip: 'The table as a template (its dataflow, formulas, measures, views and scenarios), or one of its parameter tables or dataflows, into the library: a new name or the next revision' },
  add: { icon: <BookDown className="size-3" />, words: 'Add from library…', tip: "A library item copied into this table: a template's fields matched to this table's, the keys of a parameter table to its levels" },
};

const forms = new Map<string, TableForm | null>();
const formListeners = new Set<() => void>();
const onForm = (f: () => void) => {
  formListeners.add(f);
  return () => void formListeners.delete(f);
};
const formOf = (table: string) => forms.get(table) ?? null;

/** A form opened under the table's ribbon, or closed when it's the one open; null closes whatever is. */
export function askTableForm(table: string, form: TableForm | null) {
  forms.set(table, form !== null && formOf(table) === form ? null : form);
  formListeners.forEach((f) => f());
}

export const useTableForm = (table: string) => useSyncExternalStore(onForm, () => formOf(table));

/** A form's button on the ribbon, pressed while its form is open. */
export function TableFormButton({ table, form }: { table: string; form: TableForm }) {
  const open = useTableForm(table) === form;
  const { icon, words, tip } = TABLE_FORMS[form];
  return (
    <PanelButton row variant={open ? 'default' : 'outline'} onClick={() => askTableForm(table, form)} title={tip} data-slot={`table-${form}`}>
      {icon} {words}
    </PanelButton>
  );
}

/** The table's name in its header line, typed over in place (decision 0117, decision 1); a table just made opens with it ready. */
export function TableName({ table }: { table: { id: string; name: string } }) {
  const { runRecord } = useWorkspace();
  const [said, setSaid] = useState<Said | null>(null);
  const [naming, setNaming] = useState<string | null>(null);
  // When its name opened to type over: a table just made opens in a new tab, and the dock may take the focus as it puts
  // the tab in front, a moment after; the name keeps it.
  const namingSince = useRef(0);
  useEffect(() => {
    setSaid(null);
    const fresh = takeNaming(table.id);
    namingSince.current = fresh ? performance.now() : 0;
    setNaming(fresh ? table.name : null);
  }, [table.id]);
  const rename = async () => {
    const name = naming?.trim() ?? '';
    setNaming(null);
    if (!name || name === table.name) return;
    const reply = await runRecord('object.rename', { object: table.id, name });
    setSaid(reply.error ? refused(reply.error) : ok(`renamed ${name}`));
  };
  return (
    <>
      {naming === null ? (
        <button type="button" className="max-w-80 shrink-0 truncate rounded px-1 text-base font-semibold hover:bg-accent" title={`${table.name}: click to rename`} onClick={() => setNaming(table.name)} data-slot="table-name">
          {table.name}
        </button>
      ) : (
        <CellInput
          className="w-56 border-input font-semibold"
          value={naming}
          label="The table's name"
          autoFocus
          onFocus={(e) => e.currentTarget.select()}
          onChange={setNaming}
          onBlur={(e) => {
            const box = e.currentTarget;
            if (performance.now() - namingSince.current < 500 && naming === table.name) return void setTimeout(() => (box.focus(), box.select()));
            void rename();
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter') e.currentTarget.blur();
            if (e.key === 'Escape') setNaming(null);
          }}
          data-slot="table-name-input"
        />
      )}
      <SaidLine said={said} inline />
    </>
  );
}

/** The form asked from the ribbon, open under it, and what the last one did. */
export function TableForms({ table }: { table: { id: string; name: string } }) {
  const form = useTableForm(table.id);
  const [said, setSaid] = useState<Said | null>(null);
  // A form opened clears what the last one said; one closed as it finishes keeps it.
  useEffect(() => setSaid(null), [table.id]);
  useEffect(() => {
    if (form !== null) setSaid(null);
  }, [form]);
  const done = (s: Said) => {
    setSaid(s);
    if (s.tone === 'ok') askTableForm(table.id, null);
  };
  return (
    <div className="shrink-0" data-slot="table-forms" data-form={form ?? ''}>
      <SaidLine said={said} oneLine className="px-2 py-1" slot="table-said" />
      {form === 'template' && <UseTemplate table={table} onDone={done} />}
      {form === 'again' && <TakeInAgain table={table} onDone={done} />}
      {form === 'copy' && <CopyTable table={table} onDone={done} />}
      {form === 'save' && <SaveToLibrary table={table} onDone={done} />}
      {form === 'add' && <AddFromLibrary table={table.id} onDone={done} />}
    </div>
  );
}

const FORM = 'mx-2 mb-1.5 flex flex-wrap items-center gap-2 rounded border border-border p-1.5';

/** Copy table (decision 8): a name; the copy opened. */
function CopyTable({ table, onDone }: { table: { id: string; name: string }; onDone: (s: Said) => void }) {
  const { summary, runRecord } = useWorkspace();
  const names = (summary?.objects ?? []).map((o) => o.name);
  const [name, setName] = useState(() => freeName(`${table.name} copy`, names));
  const [busy, setBusy] = useState(false);
  const make = async () => {
    setBusy(true);
    try {
      const reply = await runRecord('table.copy', { table: table.id, name: name.trim() });
      if (reply.error || !reply.record) throw new Error(reply.error ?? 'no copy made');
      const made = reply.record.outputs.filter((o) => o.change === 'created');
      const id = made[made.length - 1]?.id;
      if (id) openItem('case', id);
      onDone(ok(reply.record.messages.join(' ') || `${name} made`));
    } catch (e) {
      onDone(refused(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className={FORM} data-slot="copy-table-form">
      <span className="text-muted-foreground">{table.name} as</span>
      <CellInput className="w-56 border-input" value={name} label="The copy's name" onChange={setName} />
      <span className="text-muted-foreground">with its own solids and recipe</span>
      <PanelButton row variant="default" disabled={busy || !name.trim()} onClick={() => void make()} data-slot="copy-table-make">
        {busy ? 'Copying…' : 'Copy the table'}
      </PanelButton>
    </div>
  );
}

const number = (v: number | null) => (v === null ? '–' : v.toLocaleString('en-AU', { maximumFractionDigits: 2 }));

/** Compare (decision 8): another table, then the recipe's differences and the totals that differ. */
export function CompareTables({ table }: { table: { id: string; name: string } }) {
  const { summary } = useWorkspace();
  const others = (summary?.objects ?? []).filter((o) => o.kind === 'table' && !o.objects_own && o.id !== table.id);
  const [other, setOther] = useState(() => {
    const from = (summary?.objects ?? []).find((o) => o.id === table.id)?.attributes.copied_from;
    return others.find((o) => o.id === from)?.id ?? others[0]?.id ?? '';
  });
  const [got, setGot] = useState<TableComparison | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    setGot(null);
    setError(null);
    if (other)
      void tableCompare(table.id, other)
        .then((c) => current && setGot(c))
        .catch((e) => current && setError(String(e)));
    return () => {
      current = false;
    };
  }, [table.id, other]);
  const otherName = others.find((o) => o.id === other)?.name ?? 'the other';
  return (
    <div className="rounded border border-border p-1.5" data-slot="compare-form">
      <div className="flex items-center gap-2">
        <span className="text-muted-foreground">{table.name} against</span>
        <Select className="h-6 w-56" aria-label="The table to compare with" value={other} onChange={(e) => setOther(e.target.value)}>
          {others.map((o) => (
            <option key={o.id} value={o.id}>
              {o.name}
            </option>
          ))}
        </Select>
      </div>
      {others.length === 0 && <div className="mt-1 text-muted-foreground">No other table to compare with.</div>}
      {error && <div className="mt-1 text-destructive">{error}</div>}
      {got && got.recipe.length === 0 && got.totals.length === 0 && (
        <div className="mt-1 text-ok" data-slot="compare-same">
          The same recipe and the same totals.
        </div>
      )}
      {got && got.recipe.length > 0 && (
        <ul className="mt-1 list-disc pl-5" data-slot="compare-recipe">
          {got.recipe.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      )}
      {got && got.totals.length > 0 && (
        <table className="mt-1 border-collapse tabular-nums" data-slot="compare-totals">
          <thead>
            <tr className="text-muted-foreground">
              <th className="pr-3 text-left font-normal">Total that differs</th>
              <th className="px-2 text-right font-normal">{table.name}</th>
              <th className="px-2 text-right font-normal">{otherName}</th>
              <th className="px-2 text-right font-normal">Difference</th>
            </tr>
          </thead>
          <tbody>
            {got.totals.map((t) => (
              <tr key={t.field} data-field={t.field}>
                <td className="pr-3">{t.field}</td>
                <td className="px-2 text-right">{number(t.a)}</td>
                <td className="px-2 text-right">{number(t.b)}</td>
                <td className="px-2 text-right">{t.a !== null && t.b !== null ? number(t.a - t.b) : '–'}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}

/** The library file, asked for where none is set yet: a new or existing `.zdlib`, remembered on this machine. */
export async function chooseLibraryFile(): Promise<string | null> {
  const path = await save({ title: 'The library file every project points at', filters: [{ name: 'Library', extensions: ['zdlib'] }] });
  if (!path) return null;
  setLibraryFile(path);
  return path;
}

/** Save to library (decision 7): the table as a template (decision 0158), said what it keeps and what it doesn't, or one of the
 * table's own objects; a name and what it's for. */
function SaveToLibrary({ table, onDone }: { table: { id: string; name: string }; onDone: (s: Said) => void }) {
  const library = useLibraryFile();
  const own = useOwnObjects(table.id).filter((o) => o.owned);
  // Its ranges too (0113): one saved alone, its words naming other ranges by name.
  const ranges = useTableRanges(table.id);
  const [object, setObject] = useState('');
  const picked = own.find((o) => o.id === object);
  const pickedRange = ranges.find((r) => r.id === object);
  const plain = (n: string) => n.replace(` (${table.name})`, '');
  const [name, setName] = useState(table.name);
  useEffect(() => setName(picked ? (picked.library_item ?? plain(picked.name)) : pickedRange ? pickedRange.name : table.name), [object]);
  const [note, setNote] = useState('');
  // What a template of it keeps, read again as the table changes under the form.
  const { summary } = useWorkspace();
  const changed = revisionsOf(summary?.objects);
  const [holds, setHolds] = useState<TemplateHolds | null>(null);
  const [none, setNone] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    void templateHolds(table.id)
      .then((h) => current && (setHolds(h), setNone(null)))
      .catch((e) => current && (setHolds(null), setNone(String(e))));
    return () => {
      current = false;
    };
  }, [table.id, changed]);
  const [busy, setBusy] = useState(false);
  const write = async () => {
    setBusy(true);
    try {
      const path = library ?? (await chooseLibraryFile());
      if (!path) throw new Error('No library file: pick one to save into');
      const revision = await librarySave(path, table.id, object || null, name.trim(), note.trim());
      window.dispatchEvent(new Event(LIBRARY_CHANGED));
      onDone(ok(`${name.trim()} saved to ${fileName(path)}, revision ${revision}.`));
    } catch (e) {
      onDone(refused(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className={FORM} data-slot="save-library-form">
      <Select className="h-6 w-56" aria-label="What to save" value={object} onChange={(e) => setObject(e.target.value)}>
        <option value="">The table as a template</option>
        {own.map((o) => (
          <option key={o.id} value={o.id}>
            {o.name} ({o.kind})
          </option>
        ))}
        {ranges.map((r) => (
          <option key={r.id} value={r.id}>
            {r.name} (range)
          </option>
        ))}
      </Select>
      <span className="text-muted-foreground">as</span>
      <CellInput className="w-48 border-input" value={name} label="Its name in the library: a new name, or one there already for its next revision" onChange={setName} />
      <CellInput className="w-64 border-input" value={note} label="What it's for" onChange={setNote} />
      <span className="text-muted-foreground" data-slot="save-library-file">
        into {library ? fileName(library) : 'a library file to pick'}
      </span>
      <PanelButton row variant="default" disabled={busy || !name.trim() || (!object && !holds)} onClick={() => void write()} data-slot="save-library-make">
        {busy ? 'Saving…' : 'Save to library'}
      </PanelButton>
      {!object && none && <div className="basis-full text-muted-foreground">{none}</div>}
      {!object && holds && (
        <div className="basis-full" data-slot="save-library-holds" data-holds={holds.holds.length} data-left={holds.left.length}>
          <div className="text-muted-foreground">Keeps {holds.holds.join('; ')}</div>
          {holds.left.map((line) => (
            <div key={line} className="text-warning">
              Not kept: {line}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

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

/** A table's recipe objects, read again whenever anything moves. */
export function useOwnObjects(table: string | null): OwnObject[] {
  const { summary } = useWorkspace();
  const [own, setOwn] = useState<OwnObject[]>([]);
  const changed = revisionsOf(summary?.objects);
  useEffect(() => {
    let current = true;
    if (!table) return setOwn([]);
    void tableRecipe(table)
      .then((o) => current && setOwn(o))
      .catch(() => current && setOwn([]));
    return () => {
      current = false;
    };
  }, [table, changed]);
  return own;
}

const PART_WORDS: Record<TemplatePart, string> = { dataflow: 'Its dataflow', formulas: 'Formulas and measures', analysis: 'Ranges, views, charts and checks', scenarios: 'Scenarios' };

/** The templates noted on a table (decision 0158), read again whenever anything moves. */
function useTemplatesOn(table: string): TemplateAdded[] {
  const { summary } = useWorkspace();
  const [on, setOn] = useState<TemplateAdded[]>([]);
  const changed = revisionsOf(summary?.objects);
  useEffect(() => {
    let current = true;
    void objectsAttributes([table])
      .then(([a]) => current && setOn(typeof a?.templates === 'string' ? (JSON.parse(a.templates) as TemplateAdded[]) : []))
      .catch(() => current && setOn([]));
    return () => {
      current = false;
    };
  }, [table, changed]);
  // One put on twice is there once, as it was last.
  return on.filter((t, k) => !on.slice(k + 1).some((u) => u.item === t.item));
}

/**
 * Add from library (decision 5): an item, then its keys mapped to the table's levels or fields, each previewed (the rows
 * that come in, and those keyed by something this table hasn't, left out and listed), then added, one undo. A template
 * (decision 0158) has its parts ticked, and each field it reads matched to one of this table's.
 */
export function AddFromLibrary({ table, item: fixed, onDone }: { table: string; item?: string; onDone: (s: Said) => void }) {
  const { runRecord } = useWorkspace();
  const library = useLibraryFile();
  const { items, error } = useLibraryItems();
  const [item, setItem] = useState(fixed ?? '');
  useEffect(() => {
    if (!item && items[0]) setItem(items[0].name);
  }, [items]);
  const [map, setMap] = useState<Record<string, string | null>>({});
  // A template's parts not taken.
  const [without, setWithout] = useState<TemplatePart[]>([]);
  useEffect(() => (setMap({}), setWithout([])), [item, table]);
  const [preview, setPreview] = useState<AddPreview | null>(null);
  const has = preview?.parts ?? [];
  // None named is all of them; with every one unticked there's nothing to add.
  const taken = without.length === 0 ? [] : has.filter((p) => !without.includes(p));
  const nothing = without.length > 0 && taken.length === 0;
  useEffect(() => setPreview(null), [library, item, table]);
  const [previewError, setPreviewError] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    setPreviewError(null);
    if (library && item)
      void libraryAddPreview(table, library, item, map, taken)
        .then((p) => current && setPreview(p))
        .catch((e) => current && setPreviewError(String(e)));
    return () => {
      current = false;
    };
  }, [library, item, table, JSON.stringify(map), without.join()]);
  const [busy, setBusy] = useState(false);
  const add = async () => {
    if (!library || !preview) return;
    setBusy(true);
    try {
      const keys = Object.fromEntries([...preview.keys.map((k) => [k.key, k.to]), ...(preview.fields ?? []).map((f) => [f.name, f.to])]);
      const reply = await runRecord('library.add', { table, library, item, map: keys, parts: taken });
      if (reply.error || !reply.record) throw new Error(reply.error ?? 'nothing added');
      onDone(ok(reply.record.messages.join(' ') || `${item} added`));
    } catch (e) {
      onDone(refused(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusy(false);
    }
  };
  if (!library)
    return (
      <div className={FORM} data-slot="add-library-form">
        <span className="text-muted-foreground">No library file set on this machine.</span>
        <TextButton tone="primary" onClick={() => void chooseLibraryFile()}>
          Choose one…
        </TextButton>
      </div>
    );
  return (
    <div className="mx-2 mb-1.5 rounded border border-border p-1.5" data-slot="add-library-form">
      <div className="flex flex-wrap items-center gap-2">
        {!fixed && (
          <Select className="h-6 w-64" aria-label="The library item" value={item} onChange={(e) => setItem(e.target.value)}>
            {items.map((i) => (
              <option key={i.name} value={i.name}>
                {i.name} ({libraryKind(i)} r{i.revision})
              </option>
            ))}
          </Select>
        )}
        {items.length === 0 && !error && <span className="text-muted-foreground">{fileName(library)} holds nothing yet: Save to library puts a table there as a template, or one of its parameter tables.</span>}
        {(error || previewError) && <span className="text-destructive">{error ?? previewError}</span>}
        {preview?.note && <span className="text-muted-foreground">{preview.note}</span>}
      </div>
      {preview?.holds && <div className="mt-1 text-muted-foreground">Holds {preview.holds.join('; ')}</div>}
      {has.length > 1 && (
        <div className="mt-1 flex flex-wrap items-center gap-x-3" data-slot="add-library-parts">
          {has.map((p) => (
            <Check key={p} checked={!without.includes(p)} onChange={(on) => setWithout(on ? without.filter((w) => w !== p) : [...without, p])} label={PART_WORDS[p]}>
              {PART_WORDS[p]}
            </Check>
          ))}
        </div>
      )}
      {preview && preview.keys.length > 0 && (
        <table className="mt-1 border-collapse" data-slot="add-library-keys">
          <thead>
            <tr className="text-muted-foreground">
              <th className="pr-3 text-left font-normal">Its key</th>
              <th className="text-left font-normal">This table's level or field</th>
            </tr>
          </thead>
          <tbody>
            {preview.keys.map((k) => (
              <tr key={k.key} data-key={k.key}>
                <td className="pr-3">{k.key}</td>
                <td>
                  <Select className="h-6 w-48" aria-label={`Where ${k.key} goes`} value={k.to ?? ''} onChange={(e) => setMap({ ...map, [k.key]: e.target.value || null })}>
                    <option value="">Not in this table: rows left out</option>
                    {preview.choices.map((c) => (
                      <option key={c} value={c}>
                        {c}
                      </option>
                    ))}
                  </Select>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {preview?.fields && preview.fields.length > 0 && <FieldMatches preview={preview} onMatch={(name, to) => setMap({ ...map, [name]: to })} />}
      {preview && (
        <div className="mt-1 flex flex-wrap items-center gap-2">
          {(preview.rows_in > 0 || preview.rows_left.length > 0 || !preview.holds) && (
            <span data-slot="add-library-rows" data-in={preview.rows_in} data-left={preview.rows_left.length}>
              {numbered(preview.rows_in, 'parameter row comes', 'parameter rows come')} in
              {preview.rows_left.length > 0 && <span className="text-warning">, {preview.rows_left.length} left out: {preview.rows_left.join('; ')}</span>}
            </span>
          )}
          <PanelButton row variant="default" disabled={busy || nothing} onClick={() => void add()} data-slot="add-library-make">
            {busy ? 'Adding…' : `Add ${preview.item} r${preview.revision}`}
          </PanelButton>
        </div>
      )}
      <TemplatesOn table={table} library={library} onDone={onDone} />
    </div>
  );
}

/**
 * A template's fields, each with the one of this table's it goes to (decision 0158): numbers to numbers, words to words. One
 * with none is left as it's written, and what reads it says so.
 */
function FieldMatches({ preview, onMatch }: { preview: AddPreview; onMatch: (name: string, to: string | null) => void }) {
  const fields = preview.fields ?? [];
  const without = fields.filter((f) => !f.to).length;
  return (
    <div className="mt-1" data-slot="add-library-fields" data-fields={fields.length} data-without={without}>
      <div className={without > 0 ? 'text-warning' : 'text-muted-foreground'}>{without > 0 ? `${numbered(without, 'field it reads isn’t', 'fields it reads aren’t')} matched to one of this table's` : `Every field it reads is matched to one of this table's`}</div>
      <div className="max-h-56 overflow-auto">
        <table className="border-collapse">
          <thead>
            <tr className="text-muted-foreground">
              <th className="pr-3 text-left font-normal">Its field</th>
              <th className="pr-3 text-left font-normal">This table's</th>
              <th className="text-left font-normal">Read by</th>
            </tr>
          </thead>
          <tbody>
            {fields.map((f) => (
              <tr key={f.name} data-field={f.name} data-to={f.to ?? ''}>
                <td className="pr-3 whitespace-nowrap">
                  {f.name}
                  {f.unit && <span className="text-muted-foreground"> {f.unit}</span>}
                </td>
                <td className="pr-3">
                  <Select className="h-6 w-56" aria-label={`The field for ${f.name}`} value={f.to ?? ''} onChange={(e) => onMatch(f.name, e.target.value || null)}>
                    <option value="">None: left as it's written</option>
                    {(preview.field_choices ?? [])
                      .filter((c) => c.words === !!f.words || c.name === f.to)
                      .map((c) => (
                        <option key={c.name} value={c.name}>
                          {c.name}
                          {c.unit && ` (${c.unit})`}
                        </option>
                      ))}
                  </Select>
                </td>
                <td className="max-w-64 truncate text-muted-foreground" title={f.read_by.join(', ')}>
                  {f.read_by.join(', ')}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

/**
 * The table's Parameters (decisions 0112, 0157): its own parameters, each with its rows and columns, in their folders, then
 * its dataflows; the one picked opens beside the list. One that came from the library is brought up to date row by row
 * (decision 6).
 */
export function OwnObjects({ table, own, shown, onShow, head }: { table: string; own: OwnObject[]; shown: string | null; onShow: (id: string) => void; /** Above the list, in sight as it scrolls. */ head?: ReactNode }) {
  const { runRecord } = useWorkspace();
  const library = useLibraryFile();
  const [updating, setUpdating] = useState<string | null>(null);
  const [changes, setChanges] = useState<LibraryChanges | null>(null);
  const [said, setSaid] = useState<Said | null>(null);
  useEffect(() => {
    let current = true;
    setChanges(null);
    if (updating && library)
      void libraryChanges(updating, library)
        .then((c) => current && setChanges(c))
        .catch((e) => current && setSaid(refused(String(e))));
    return () => {
      current = false;
    };
  }, [updating, library]);
  const update = async () => {
    if (!updating || !library) return;
    const reply = await runRecord('library.update', { object: updating, library });
    setSaid(reply.error || !reply.record ? refused(reply.error ?? 'not updated') : ok(reply.record.messages.join(' ') || 'updated'));
    setUpdating(null);
  };
  const [shut, setShut] = useState<Set<string>>(new Set());
  const parameters = inFolders(own.filter((o) => o.kind === 'parameter table'));
  const others = own.filter((o) => o.kind !== 'parameter table');
  // The one open, in sight in the list however it was opened.
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // Nothing given back: a newer browser's scroll gives a promise, which an effect can't take.
    box.current?.querySelector('[aria-pressed="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [shown, own.length]);
  const line = (o: OwnObject, inside: boolean) => (
    <div key={o.id} className={cn('group/own flex items-center gap-1 rounded pr-1 hover:bg-accent', inside && 'ml-3', o.id === shown && 'bg-selection')}>
      <button
        type="button"
        className="min-w-0 flex-1 px-2 py-1 text-left"
        onClick={() => onShow(o.id)}
        title={`${o.name}, a ${o.kind === 'parameter table' ? 'parameter' : o.kind}${o.owned ? ', its own' : ', shared with other tables'}${o.library_item ? `; from the library's ${o.library_item}, revision ${o.library_revision}` : ''}`}
        data-slot="own-object"
        data-id={o.id}
        data-name={o.name}
        data-owned={o.owned ? 'yes' : 'no'}
        data-folder={o.folder ?? undefined}
        aria-pressed={o.id === shown}
      >
        <span className={cn('block truncate', o.id === shown && 'font-semibold text-primary')}>{o.name}</span>
        <span className="block truncate text-muted-foreground">
          {o.rows !== null && o.columns !== null ? sizeWords(o.rows, o.columns) : o.kind}
          {o.library_item && ` · r${o.library_revision}`}
          {!o.owned && <span className="text-warning"> · shared</span>}
        </span>
      </button>
      {o.library_item && o.kind === 'parameter table' && (
        <TextButton disabled={!library} onClick={() => setUpdating(updating === o.id ? null : o.id)} title={library ? `What the library's latest ${o.library_item} changes` : 'Set a library file first'} data-slot="own-object-update">
          Update…
        </TextButton>
      )}
      {o.id === shown && <ObjectMenu object={o} what={o.kind === 'parameter table' ? 'parameter' : o.kind} />}
    </div>
  );
  return (
    <div ref={box} className="grid max-h-56 w-full shrink-0 grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] content-start overflow-auto border-b border-border p-1 text-xs @2xl:block @2xl:max-h-none @2xl:w-56 @2xl:border-r @2xl:border-b-0" data-slot="own-objects" data-table={table}>
      {head && <div className="sticky top-0 z-10 col-span-full bg-card pb-1">{head}</div>}
      {parameters.map(({ folder, items }) =>
        folder === '' ? (
          items.map((o) => line(o, false))
        ) : (
          <div key={folder} className="col-span-full grid grid-cols-subgrid content-start @2xl:block" data-slot="own-folder" data-name={folder}>
            <Disclosure
              open={!shut.has(folder)}
              className="col-span-full w-full px-1 py-1"
              onToggle={() =>
                setShut((s) => {
                  const next = new Set(s);
                  if (!next.delete(folder)) next.add(folder);
                  return next;
                })
              }
            >
              {folder} <span className="tabular-nums">· {items.length}</span>
            </Disclosure>
            {!shut.has(folder) && items.map((o) => line(o, true))}
          </div>
        ),
      )}
      {others.length > 0 && parameters.length > 0 && <div className="col-span-full mx-2 mt-2 border-t border-border pt-1 text-muted-foreground">Dataflows and scripts</div>}
      {others.map((o) => line(o, false))}
      <SaidLine said={said} oneLine slot="own-objects-said" />
      {changes && <LibraryChangesCard changes={changes} onTake={() => void update()} onClose={() => setUpdating(null)} />}
    </div>
  );
}

/** What Update from library would do, to one of a table's parameter tables or to a template on it, and the way to take it. */
function LibraryChangesCard({ changes, onTake, onClose }: { changes: LibraryChanges; onTake: () => void; onClose: () => void }) {
  // The library has nothing this table hasn't: its revision the one taken and nothing in it changed since.
  const nothing = changes.from === changes.to && changes.library.length === 0 && changes.both.length === 0;
  return (
    <div className="col-span-full mt-1 rounded border border-border p-1.5" data-slot="library-changes">
      <div data-slot="library-changes-head" data-nothing={nothing ? 'yes' : 'no'}>
        {nothing ? `${changes.item}: up to date with the library's revision ${changes.to}, nothing to take` : `${changes.item}: revision ${changes.from} to ${changes.to}`}
      </div>
      <Changed words="The library changed, taken" rows={changes.library} />
      <Changed words="This table changed, kept" rows={changes.local} />
      <Changed words="Both changed, kept as this table has them" rows={changes.both} tone="text-warning" />
      {!nothing && <Changed words="Also" rows={changes.said ?? []} />}
      <div className="mt-1 flex gap-2">
        {!nothing && (
          <PanelButton row variant="default" onClick={onTake} data-slot="library-update-make">
            Take the library's
          </PanelButton>
        )}
        <PanelButton row onClick={onClose}>
          {nothing ? 'Close' : 'Not now'}
        </PanelButton>
      </div>
    </div>
  );
}

/**
 * The templates put on a table (decision 0158), each with its revision, and Update…: what the library changed since taken,
 * what was changed here kept.
 */
function TemplatesOn({ table, library, onDone }: { table: string; library: string; onDone: (s: Said) => void }) {
  const { runRecord } = useWorkspace();
  const templates = useTemplatesOn(table);
  const [updating, setUpdating] = useState<string | null>(null);
  const [changes, setChanges] = useState<LibraryChanges | null>(null);
  useEffect(() => {
    let current = true;
    setChanges(null);
    if (updating)
      void libraryChanges(table, library, updating)
        .then((c) => current && setChanges(c))
        .catch((e) => current && (setUpdating(null), onDone(refused(String(e)))));
    return () => {
      current = false;
    };
  }, [updating, library, table]);
  const take = async () => {
    const reply = await runRecord('library.update', { object: table, library, item: updating });
    setUpdating(null);
    onDone(reply.error || !reply.record ? refused(reply.error ?? 'not updated') : ok(reply.record.messages.join(' ') || 'updated'));
  };
  if (templates.length === 0) return null;
  return (
    <div className="mt-1.5 border-t border-border pt-1.5" data-slot="templates-on">
      <div className="flex flex-wrap items-center gap-x-3">
        <span className="text-muted-foreground">On this table already</span>
        {templates.map((t) => (
          <span key={t.item} className="flex items-center gap-1.5" data-slot="template-on" data-name={t.item} data-revision={t.revision}>
            {t.item} <span className="text-muted-foreground">r{t.revision}</span>
            <TextButton onClick={() => setUpdating(updating === t.item ? null : t.item)} title={`What the library's latest ${t.item} changes here`} data-slot="template-update">
              Update…
            </TextButton>
          </span>
        ))}
      </div>
      {changes && <LibraryChangesCard changes={changes} onTake={() => void take()} onClose={() => setUpdating(null)} />}
    </div>
  );
}

function Changed({ words, rows, tone }: { words: string; rows: string[]; tone?: string }) {
  if (rows.length === 0) return null;
  return (
    <div className={tone}>
      {words}: {rows.join('; ')}
    </div>
  );
}

/** A library file's item opened from the Library (decision 0112): what it holds, and Add to a table. */
export function LibraryItemView({ name }: { name: string }) {
  const { summary } = useWorkspace();
  const { items, error } = useLibraryItems();
  const library = useLibraryFile();
  const item = items.find((i) => i.name === name);
  const tables = (summary?.objects ?? []).filter((o) => o.kind === 'table' && !o.objects_own);
  const [table, setTable] = useState(tables[0]?.id ?? '');
  const [said, setSaid] = useState<Said | null>(null);
  if (!item) return <div className="p-3 text-muted-foreground">{error ?? `${library ? fileName(library) : 'The library'} has no ${name}.`}</div>;
  const body = item.body as { kind: LibraryItem['body']['kind']; table?: { name?: string }; flow?: { name: string; tables: { name: string }[] }; tables?: { name: string }[]; levels?: string[] };
  const holds = [
    body.flow && `the dataflow ${body.flow.name}`,
    ...(body.flow?.tables ?? []).map((t) => `${t.name}`),
    ...(body.tables ?? []).map((t) => `${t.name}`),
  ].filter(Boolean);
  return (
    <div className="flex min-h-0 flex-col overflow-auto" data-slot="library-item" data-name={item.name}>
      <div className="border-b border-border px-3 py-2">
        <div className="font-semibold">
          {item.name} <span className="font-normal text-muted-foreground">
            {libraryKind(item)}, revision {item.revision}
            {item.saved ? `, saved ${item.saved}` : ''}
          </span>
        </div>
        {item.note && <div className="mt-0.5">{item.note}</div>}
        {body.kind !== 'recipe' && holds.length > 0 && <div className="mt-0.5 text-muted-foreground">Holds {holds.join(', ')}</div>}
        {body.levels && body.levels.length > 0 && <div className="mt-0.5 text-muted-foreground">Expects levels {body.levels.join(', ')}</div>}
      </div>
      <div className="flex items-center gap-2 px-3 pt-2">
        <span className="text-muted-foreground">Add to</span>
        <Select className="h-6 w-56" aria-label="The table to add it to" value={table} onChange={(e) => setTable(e.target.value)}>
          {tables.map((t) => (
            <option key={t.id} value={t.id}>
              {t.name}
            </option>
          ))}
        </Select>
      </div>
      <SaidLine said={said} oneLine className="px-3" slot="library-item-said" />
      {table && <AddFromLibrary key={table} table={table} item={item.name} onDone={setSaid} />}
    </div>
  );
}

/** The library file under the Library's rows: which it is, and the way to set or change it. */
export function LibraryFileLine() {
  const library = useLibraryFile();
  return (
    <div className="flex items-center gap-1 py-0.5 pr-2 pl-3 text-xs text-muted-foreground" data-slot="library-file" data-file={library ?? ''}>
      <span className="min-w-0 flex-1 truncate" title={library ?? 'No library file: the Library is this project’s own'}>
        {library ? fileName(library) : 'No library file set'}
      </span>
      <button type="button" className="shrink-0 hover:text-foreground hover:underline" onClick={() => void chooseLibraryFile()}>
        {library ? 'Change…' : 'Choose…'}
      </button>
    </div>
  );
}
