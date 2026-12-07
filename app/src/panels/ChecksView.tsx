import { Pencil, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { type AnalyseLists, type CheckResult, type MarkRows, reservesFilterRows, tableAnalyse, tableCheckRows, tableChecks } from '@/bridge';
import { CellInput, Choice, Field, FilterInput, IconButton, ok, PanelButton, refused, SAID_CLASS, type Said, SaidLine, Select } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { type CheckDraft, checkDraftOf, checkRowsWords, CHECK_KIND_HELP, CHECK_KIND_WORDS, CHECK_KINDS, newCheckDraft, OUTCOME, saveCheckParams } from './checks';
import { fmt } from './format';
import { withRanges } from './ranges';
import { RowsBox } from './RowsBox';

/**
 * A table's checks worked out (decision 0117, workstream 4), read again whenever anything in the project changes: a
 * total held against another table changes when that table does, so every revision counts, not only this table's.
 */
export function useTableChecks(table: string | null): { checks: CheckResult[] | null; error: string | null } {
  const { summary } = useWorkspace();
  const changed = (summary?.objects ?? []).map((o) => `${o.id}:${o.revision}`).join(',');
  const [checks, setChecks] = useState<CheckResult[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    if (!table) return setChecks(null);
    void tableChecks(table)
      .then((c) => live && (setChecks(c), setError(null)))
      .catch((e) => live && (setChecks(null), setError(String(e))));
    return () => {
      live = false;
    };
  }, [table, changed]);
  return { checks, error };
}

/** A check's mark: a tick, a cross or a question, in its tone's colour, its words in its tip. */
export function OutcomeMark({ outcome }: { outcome: CheckResult['outcome'] }) {
  const o = OUTCOME[outcome];
  return (
    <span className={cn('w-3 shrink-0 text-center font-semibold', SAID_CLASS[o.tone])} title={o.words} aria-label={o.words} data-slot="check-mark" data-outcome={outcome}>
      {o.mark}
    </span>
  );
}

/** A table's filter suggestions with its ranges, for a check's filter box. */
function useSuggestions(table: string, ranges: string[]) {
  const [rows, setRows] = useState<Record<string, boolean | number | string>[]>([]);
  useEffect(() => {
    let live = true;
    if (!table) return;
    void reservesFilterRows(table).then((r) => live && setRows(r));
    return () => {
      live = false;
    };
  }, [table]);
  return useMemo(() => withRanges(rows, ranges.map((name) => ({ id: name, name }))) as typeof rows, [rows, ranges.join()]);
}

/** A field a total may add up: one with a rule to add it up by. */
const addsUpByARule = (f: AnalyseLists['fields'][number]) => f.calculated || (f.rule !== 'no rule' && f.rule !== 'weighted by area');

/**
 * A check's short form (workstream 4b): its kind, then the filter, field, other table and tolerance, then its name.
 * Saved by `table.save_check`, one undo; a saved check changed keeps its id.
 */
export function CheckForm({ table, editing, onDone, onCancel }: { table: { id: string; name: string }; editing: CheckResult | null; onDone: (s: Said) => void; onCancel: () => void }) {
  const { summary, runRecord } = useWorkspace();
  const [draft, setDraft] = useState<CheckDraft>(() => (editing ? checkDraftOf(editing.check) : newCheckDraft('no_rows')));
  const set = (change: Partial<CheckDraft>) => setDraft((d) => ({ ...d, ...change }));
  const [lists, setLists] = useState<AnalyseLists | null>(null);
  const [theirs, setTheirs] = useState<AnalyseLists | null>(null);
  const [said, setSaid] = useState<Said | null>(null);
  useEffect(() => void tableAnalyse(table.id).then(setLists).catch(() => setLists(null)), [table.id]);
  useEffect(() => {
    if (!draft.other) return setTheirs(null);
    void tableAnalyse(draft.other).then(setTheirs).catch(() => setTheirs(null));
  }, [draft.other]);
  const suggest = useSuggestions(table.id, lists?.ranges ?? []);
  const theirSuggest = useSuggestions(draft.other, theirs?.ranges ?? []);
  const tables = (summary?.objects ?? []).filter((o) => o.kind === 'table' && !o.objects_own && o.id !== table.id);
  const fields = (lists?.fields ?? []).filter(addsUpByARule);
  const unit = fields.find((f) => f.name === draft.field)?.unit ?? '';
  const made = saveCheckParams(table.id, draft, editing?.check.id);
  const save = async () => {
    if (!('params' in made)) return setSaid(refused(made.wait));
    const reply = await runRecord('table.save_check', made.params);
    if (reply.error || !reply.record) return setSaid(refused(reply.error ?? 'not saved'));
    onDone(ok(reply.record.messages.join(' ') || 'saved'));
  };
  return (
    <div className="mb-2 flex flex-col gap-1 rounded border border-border p-2" data-slot="check-form" data-kind={draft.kind}>
      <Field label="Check" hint={CHECK_KIND_HELP[draft.kind]}>
        <Choice value={draft.kind} options={CHECK_KINDS} labels={CHECK_KIND_WORDS} onChange={(kind) => setDraft((d) => ({ ...newCheckDraft(kind), name: d.name && d.name !== newCheckDraft(d.kind).name ? d.name : newCheckDraft(kind).name }))} label="What the check tests" />
      </Field>
      {draft.kind !== 'balances' && (
        <Field label={draft.kind === 'no_rows' ? 'No rows' : 'Of'} hint={draft.kind === 'no_rows' ? 'The rows that should not be there, such as ash: >40 or range: East; thickness: <0.3' : 'The rows added up; empty for every row'}>
          <FilterInput rows={suggest} value={draft.when} onChange={(when) => set({ when })} label={draft.kind === 'no_rows' ? 'The rows it looks for' : 'The rows it adds up'} className="max-w-md flex-1" />
        </Field>
      )}
      {draft.kind === 'total' && (
        <>
          <Field label="Field">
            <Select className="h-7 w-64" aria-label="The field it adds up" value={draft.field} onChange={(e) => set({ field: e.target.value })} data-slot="check-field">
              <option value="">{fields.length ? 'Pick a field…' : 'No field with a rule to add it up by'}</option>
              {fields.map((f) => (
                <option key={f.name} value={f.name}>
                  {f.name}
                  {f.unit ? ` (${f.unit})` : ''} · {f.rule}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Against">
            <Choice value={draft.against} options={['number', 'table'] as const} labels={{ number: 'A number', table: 'Another table' }} onChange={(against) => set({ against })} label="What the total is held against" />
            {draft.against === 'number' ? (
              <>
                <CellInput className="w-32 border-input" numeric value={draft.number} label="The total it is held against" placeholder="such as 12,350,000" onChange={(number) => set({ number })} data-slot="check-number" />
                <span className="text-muted-foreground">{unit}</span>
              </>
            ) : (
              <Select className="h-7 w-56" aria-label="The table it is held against" value={draft.other} onChange={(e) => set({ other: e.target.value, otherField: '', otherWhen: {} })} data-slot="check-other">
                <option value="">{tables.length ? 'Pick a table…' : 'No other table in the project'}</option>
                {tables.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </Select>
            )}
          </Field>
          {draft.against === 'table' && draft.other && (
            <>
              <Field label="Its field">
                <Select className="h-7 w-64" aria-label="The other table's field" value={draft.otherField} onChange={(e) => set({ otherField: e.target.value })} data-slot="check-other-field">
                  <option value="">the same field</option>
                  {(theirs?.fields ?? []).filter(addsUpByARule).map((f) => (
                    <option key={f.name} value={f.name}>
                      {f.name}
                      {f.unit ? ` (${f.unit})` : ''}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Its rows" hint="The other table's rows added up; empty for every row">
                <FilterInput rows={theirSuggest} value={draft.otherWhen} onChange={(otherWhen) => set({ otherWhen })} label="The other table's rows added up" className="max-w-md flex-1" />
              </Field>
            </>
          )}
          <Field label="Within" hint="Empty: exactly">
            <CellInput className="w-20 border-input" numeric value={draft.within} label="The tolerance" placeholder="exactly" onChange={(within) => set({ within })} data-slot="check-within" />
            <Choice value={draft.percent ? 'percent' : 'unit'} options={['percent', 'unit'] as const} labels={{ percent: '%', unit: unit || 'its unit' }} onChange={(v) => set({ percent: v === 'percent' })} label="The tolerance in percent or the field's unit" />
          </Field>
        </>
      )}
      <Field label="Name">
        <CellInput className="w-56 border-input" value={draft.name} label="The check's name" placeholder="Name, such as No high ash coal" onChange={(name) => set({ name })} data-slot="check-name" />
        <PanelButton row variant="default" disabled={!('params' in made)} onClick={() => void save()} title={'wait' in made ? made.wait : 'Keeps the check on the table, one undo'} data-slot="check-save">
          {editing ? 'Save the check' : 'Save check'}
        </PanelButton>
        <PanelButton row onClick={onCancel} data-slot="check-cancel">
          Cancel
        </PanelButton>
        {'wait' in made && (
          <span className="text-muted-foreground" data-slot="check-wait">
            {made.wait}
          </span>
        )}
      </Field>
      <SaidLine said={said} oneLine slot="check-form-said" />
    </div>
  );
}

/** A check's line: its mark, its name, what it found; Change and Delete where it can be edited. */
export function CheckRow({ result, onEdit, onRemove, onOpen }: { result: CheckResult; onEdit?: () => void; onRemove?: () => void; onOpen?: () => void }) {
  return (
    <li className="flex items-center gap-2 border-t border-border py-1 first:border-t-0" data-slot="check-row" data-name={result.check.name} data-outcome={result.outcome}>
      <OutcomeMark outcome={result.outcome} />
      <span className="w-48 shrink-0 truncate font-semibold" title={CHECK_KIND_WORDS[result.check.kind]}>
        {result.check.name}
      </span>
      <span className="min-w-0 flex-1 truncate text-muted-foreground" title={result.said} data-slot="check-said">
        {result.said}
      </span>
      {onOpen && result.rows > 0 && (
        <PanelButton row onClick={onOpen} title="Its rows under the list, with Select its solids; again to close them" data-slot="check-open">
          {fmt(result.rows)} row{result.rows === 1 ? '' : 's'}
        </PanelButton>
      )}
      {onEdit && (
        <IconButton label={`Change ${result.check.name}`} onClick={onEdit} data-slot="check-edit">
          <Pencil className="size-3" />
        </IconButton>
      )}
      {onRemove && (
        <IconButton label={`Delete ${result.check.name}; one undo`} onClick={onRemove} data-slot="check-remove">
          <Trash2 className="size-3" />
        </IconButton>
      )}
    </li>
  );
}

/** A check picked on Analyse: what it found, and the rows behind it with Select its solids. */
export function CheckPane({ table, result, lists, said, onSelect, onChange }: { table: { id: string; name: string }; result: CheckResult; lists: AnalyseLists; said: Said | null; onSelect: (ids: string[]) => void; onChange: () => void }) {
  const [rows, setRows] = useState<MarkRows | null>(null);
  const [error, setError] = useState<string | null>(null);
  const key = `${result.check.id}:${result.outcome}:${result.rows}:${result.said}`;
  useEffect(() => {
    let live = true;
    setRows(null);
    if (result.rows === 0) return;
    void tableCheckRows(table.id, result.check.id)
      .then((r) => live && (setRows(r), setError(null)))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [table.id, key]);
  const unitOf = (name: string) => lists.fields.find((f) => f.name === name)?.unit ?? '';
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-auto p-2" data-slot="check-pane" data-name={result.check.name} data-outcome={result.outcome}>
      <div className="flex items-center gap-2">
        <OutcomeMark outcome={result.outcome} />
        <span className="font-semibold">{result.check.name}</span>
        <span className="text-muted-foreground">
          {CHECK_KIND_WORDS[result.check.kind]} · {OUTCOME[result.outcome].words}
        </span>
        <PanelButton row className="ml-auto" onClick={onChange} title="Change it on Build, under Checks" data-slot="check-pane-change">
          Change on Build
        </PanelButton>
      </div>
      <div className="mt-1" data-slot="check-pane-said">
        {result.said}
      </div>
      <SaidLine said={said} oneLine slot="analyse-said" />
      {error && <SaidLine said={refused(error)} slot="check-pane-error" />}
      {rows && <RowsBox rows={rows} words={checkRowsWords(rows, result.check.name)} unitOf={unitOf} onSelect={onSelect} slot="check-rows" />}
    </div>
  );
}
