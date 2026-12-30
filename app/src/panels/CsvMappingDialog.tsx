import { ArrowLeft, ArrowRight } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { type ColumnAs, type CsvColumnSeen, type CsvMapping, type CsvPreview, type FieldRule, tableCsvPreview } from '@/bridge';
import { IconButton, KitDialog, ok, PanelButton, type Said, Select, TextButton, TextInput } from '@/design-system/kit';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { numbered } from './format';

/**
 * The mapping step (CSV mapping plan, decision 0124, decisions 1 to 7): before a CSV is read into a table, every column
 * shows what it becomes (a level that groups the rows, a field, each row's name, or left out) with the guess and why;
 * the levels top down with their node counts and checks; the tree of nodes; and the first rows as they'll read in. A
 * change is shown again at once from the engine's preview, nothing written. Read it in runs `table.add_input` with the
 * mapping, or `table.csv_mapping` for an input already read (Its mapping…). The mapping is kept with the input.
 *
 * With no table it's Import a table (ws3): the file read into a new table, named in the step, by `table.import` with the
 * mapping.
 */
export function CsvMappingDialog({ table, source, onClose }: { table: { id: string; name: string } | null; source: { path: string; file: string } | { at: number; file: string }; onClose: (s: Said | null) => void }) {
  const { runRecord } = useWorkspace();
  const [mapping, setMapping] = useState<CsvMapping | null>(null);
  const [preview, setPreview] = useState<CsvPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [name, setName] = useState(() => source.file.replace(/\.csv$/i, ''));
  const asked = useRef(0);
  const at = 'at' in source ? { at: source.at } : { path: source.path };
  const key = JSON.stringify(mapping);
  useEffect(() => {
    const n = ++asked.current;
    const ask = () =>
      void tableCsvPreview(table?.id ?? null, at, mapping)
        .then((p) => n === asked.current && (setPreview(p), setError(null), mapping === null && setMapping(p.mapping)))
        .catch((e) => n === asked.current && setError(String(e)));
    // The first look at once; a change after a pause, so typing a name doesn't read a large file a key at a time.
    if (mapping === null) return ask();
    const wait = setTimeout(ask, 250);
    return () => clearTimeout(wait);
  }, [table?.id, key]);

  const change = (f: (m: CsvMapping) => CsvMapping) => setMapping((m) => (m ? f(structuredClone(m)) : m));
  const setColumn = (column: string, becomes: ColumnAs) =>
    change((m) => {
      const columns = m.columns.map((c) => (c.column === column ? { column, ...becomes } : c));
      // One row name: the column it was before becomes a field of words.
      if (becomes.as === 'row_name') for (const [k, c] of columns.entries()) if (c.column !== column && c.as === 'row_name') columns[k] = { column: c.column, as: 'field', name: c.column, words: true };
      return { ...m, columns };
    });
  const stops = preview?.checks.some((c) => c.stops) ?? true;
  const go = async () => {
    if (!mapping) return;
    setBusy(true);
    const reply = !table
      ? await runRecord('table.import', { path: 'path' in source ? source.path : '', name: name.trim(), mapping })
      : 'at' in source
        ? await runRecord('table.csv_mapping', { table: table.id, at: source.at, mapping })
        : await runRecord('table.add_input', { table: table.id, input: { kind: 'csv', path: source.path, mapping } });
    setBusy(false);
    if (reply.error) return setError(reply.error);
    onClose(ok(reply.record?.messages.join(' ') || 'the CSV read in'));
  };
  const counted = (as: ColumnAs['as']) => preview?.columns.filter((c) => c.becomes.as === as).length ?? 0;
  return (
    <KitDialog
      open
      onClose={() => onClose(null)}
      width={1240}
      title={table ? `Read ${source.file} into ${table.name}` : `Import ${source.file} as a new table`}
      tools={
        !table && (
          <>
            <span className="text-muted-foreground">Its name</span>
            <TextInput className="w-56" label="The new table's name" value={name} onChange={setName} data-slot="csv-map-table-name" />
          </>
        )
      }
      line={preview ? `${numbered(preview.rows, 'row')} · ${numbered(preview.columns.length, 'column')}. Each column, what it becomes: the levels group the rows, top down; the fields are what each row carries.` : 'Reading the file…'}
      aside={'at' in source ? 'Read again through this mapping, and kept for Read it again.' : 'Kept with the input: Read it again maps the same way. Its mapping…, on the input’s right-click, opens this again.'}
      foot={
        <>
          <PanelButton onClick={() => onClose(null)}>Cancel</PanelButton>
          <PanelButton variant="default" disabled={!preview || stops || busy || (!table && !name.trim())} onClick={() => void go()} title={stops ? 'Something marked ✕ stops it: change the mapping first' : undefined} data-slot="csv-map-go">
            {'at' in source ? 'Read it again' : 'Read it in'}
          </PanelButton>
        </>
      }
    >
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(360px,500px)_minmax(0,1fr)] gap-3" style={{ height: '70vh' }} data-slot="csv-map">
        <div className="flex min-h-0 flex-col gap-2">
          {preview && mapping && <Chain preview={preview} mapping={mapping} change={change} />}
          <div className="min-h-0 flex-1 space-y-1.5 overflow-auto pr-1" data-slot="csv-map-columns">
            {preview && mapping && preview.columns.map((c) => <ColumnCard key={c.column} seen={c} preview={preview} onAs={(b) => setColumn(c.column, b)} />)}
          </div>
          {error && <div className="text-xs text-destructive" data-slot="csv-map-error">{error}</div>}
        </div>
        <div className="flex min-h-0 flex-col gap-2">
          {preview && (
            <div className="text-xs text-muted-foreground" data-slot="csv-map-facts">
              <b className="text-foreground">{preview.rows.toLocaleString('en-AU')}</b> rows to read · <b className="text-foreground">{preview.levels.filter((l) => l.filled_by).length}</b> levels filled · <b className="text-foreground">{counted('field')}</b> fields · <b className="text-foreground">{counted('leave_out')}</b> left out
            </div>
          )}
          <div className="grid min-h-0 flex-1 grid-cols-[minmax(180px,240px)_minmax(0,1fr)] gap-3">
            {preview && <Tree preview={preview} />}
            {preview && <FirstRows preview={preview} />}
          </div>
        </div>
      </div>
    </KitDialog>
  );
}

/** The levels top down: what fills each, its nodes, a word for one the file hasn't got, new ones moved up or down; then the checks. */
function Chain({ preview, mapping, change }: { preview: CsvPreview; mapping: CsvMapping; change: (f: (m: CsvMapping) => CsvMapping) => void }) {
  const [adding, setAdding] = useState({ level: '', word: '' });
  const order = preview.levels.map((l) => l.level);
  const move = (i: number, by: number) =>
    change((m) => {
      const next = [...order];
      [next[i], next[i + by]] = [next[i + by], next[i]];
      return { ...m, levels: next };
    });
  const setWord = (level: string, word: string) =>
    change((m) => {
      const words = { ...(m.words ?? {}) };
      if (word) words[level] = word;
      else delete words[level];
      return { ...m, words };
    });
  const add = () => {
    const level = adding.level.trim();
    if (!level || !adding.word.trim()) return;
    change((m) => ({ ...m, levels: [...order, level], words: { ...(m.words ?? {}), [level]: adding.word.trim() } }));
    setAdding({ level: '', word: '' });
  };
  return (
    <div className="rounded border border-border bg-muted/40 p-2 text-xs" data-slot="csv-map-chain">
      <div className="mb-1 font-semibold">{preview.levels.some((l) => !l.new) ? 'Levels, the table’s and any new' : 'Levels, top down'}</div>
      <div className="flex flex-wrap items-center gap-1">
        {preview.levels.length === 0 && <span className="text-muted-foreground">none yet: every row sits under the table itself</span>}
        {preview.levels.map((l, i) => {
          const filled = l.filled_by;
          const canMove = (j: number) => j >= 0 && j < order.length && l.new && preview.levels[j].new;
          return (
            <span key={l.level} className="inline-flex items-center gap-1">
              {i > 0 && <span className="text-muted-foreground">›</span>}
              <span className={cn('inline-flex items-center gap-1 rounded border px-1.5 py-0.5', filled ? 'border-primary/40 bg-primary/10' : 'border-warning/60 bg-warning/10')} data-slot="csv-map-level" data-level={l.level} data-nodes={l.nodes} data-new={l.new ? '' : undefined}>
                <b>{l.level}</b>
                <span className="text-muted-foreground">
                  {filled?.by === 'column' ? (filled.column.toLowerCase() === l.level ? '' : `← ${filled.column}`) : filled?.by === 'word' ? `= ${filled.word}` : 'not in the file'}
                  {l.new ? ' · new' : ''}
                </span>
                {(!filled || filled.by === 'word') && <TextInput size="sm" className="w-20" label={`One word for every row's ${l.level}`} placeholder="a word…" value={mapping.words?.[l.level] ?? ''} onChange={(w) => setWord(l.level, w)} data-slot="csv-map-word" />}
                {l.new && order.length > 1 && (
                  <>
                    <IconButton label={`Move ${l.level} up`} disabled={!canMove(i - 1)} onClick={() => move(i, -1)}>
                      <ArrowLeft className="size-3" />
                    </IconButton>
                    <IconButton label={`Move ${l.level} down`} disabled={!canMove(i + 1)} onClick={() => move(i, 1)}>
                      <ArrowRight className="size-3" />
                    </IconButton>
                  </>
                )}
              </span>
            </span>
          );
        })}
      </div>
      <div className="mt-1" data-slot="csv-map-counts">
        {preview.levels
          .filter((l) => l.filled_by)
          .map((l) => `${l.nodes.toLocaleString('en-AU')} ${l.level}`)
          .join(' · ')}
        {preview.levels.length > 0 && ` → ${numbered(preview.leaves, 'leaf', 'leaves')}`}
      </div>
      <ul className="mt-1 space-y-0.5" data-slot="csv-map-checks">
        {preview.checks.map((c) => (
          <li key={c.words} className={cn('flex gap-1.5', c.stops ? 'text-destructive' : 'text-warning')} data-slot="csv-map-check" data-stops={c.stops ? '' : undefined}>
            <span className="font-bold">{c.stops ? '✕' : '!'}</span>
            {c.words}
          </li>
        ))}
        {preview.checks.length === 0 && <li className="text-primary">✓ every row has a word at every level and a leaf of its own</li>}
      </ul>
      <div className="mt-1.5 flex flex-wrap items-center gap-1">
        <span className="text-muted-foreground">+ a level the file hasn’t got:</span>
        <TextInput size="sm" className="w-20" label="The new level's name" placeholder="level" value={adding.level} onChange={(level) => setAdding({ ...adding, level })} />
        <span className="text-muted-foreground">=</span>
        <TextInput size="sm" className="w-20" label="Its word for every row" placeholder="word" value={adding.word} onChange={(word) => setAdding({ ...adding, word })} />
        <TextButton tone="primary" disabled={!adding.level.trim() || !adding.word.trim()} onClick={add}>
          Add
        </TextButton>
      </div>
    </div>
  );
}

const AS: [ColumnAs['as'], string][] = [
  ['level', 'Level'],
  ['field', 'Field'],
  ['row_name', 'Row name'],
  ['leave_out', 'Leave out'],
];

/** A column of the file: what it holds, what it becomes, its detail, and the guess and why (or Back to the guess). */
function ColumnCard({ seen, preview, onAs }: { seen: CsvColumnSeen; preview: CsvPreview; onAs: (b: ColumnAs) => void }) {
  const b = seen.becomes;
  const to = (as: ColumnAs['as']): ColumnAs => {
    if (seen.guess.as === as) return seen.guess;
    if (as === 'level') return { as, level: seen.column.toLowerCase().replace(/\s+/g, '_') };
    if (as === 'field') return { as, name: seen.column, unit: seen.unit, rule: seen.numbers ? { by: 'sum' } : null, words: !seen.numbers };
    return { as } as ColumnAs;
  };
  return (
    <div className={cn('space-y-1 rounded border border-border p-2 text-xs', b.as === 'leave_out' && 'bg-muted/40 text-muted-foreground')} data-slot="csv-map-column" data-column={seen.column} data-as={b.as}>
      <div className="flex flex-wrap items-baseline gap-1.5">
        <b className="text-sm">{seen.column}</b>
        {seen.unit && <Tag>{seen.unit}</Tag>}
        <Tag>{seen.numbers ? 'numbers' : 'words'}</Tag>
        <span className="min-w-0 flex-1 truncate text-muted-foreground" title={seen.first.join(', ')}>
          {seen.first.join(', ')}
        </span>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-muted-foreground">becomes</span>
        <span className="inline-flex overflow-hidden rounded border border-border" role="group" aria-label={`What ${seen.column} becomes`}>
          {AS.map(([as, words]) => (
            <button key={as} type="button" aria-pressed={b.as === as} className={cn('px-2 py-0.5', b.as === as ? 'bg-primary font-semibold text-primary-foreground' : 'hover:bg-muted')} onClick={() => b.as !== as && onAs(to(as))} data-slot="csv-map-as" data-as={as}>
              {words}
            </button>
          ))}
        </span>
      </div>
      <Detail seen={seen} preview={preview} onAs={onAs} />
      <div className="text-muted-foreground" data-slot="csv-map-why">
        {seen.by_you ? (
          <>
            Set by you.{' '}
            <TextButton tone="primary" onClick={() => onAs(seen.guess)} data-slot="csv-map-back">
              Back to the guess
            </TextButton>
          </>
        ) : (
          `Guessed: ${seen.reason}`
        )}
      </div>
    </div>
  );
}

function Tag({ children }: { children: string }) {
  return <span className="rounded border border-border px-1 text-[11px] text-muted-foreground">{children}</span>;
}

/** What it becomes, in detail: the level it fills; the field's name, folders, unit and rule; or a line on the row's name. */
function Detail({ seen, preview, onAs }: { seen: CsvColumnSeen; preview: CsvPreview; onAs: (b: ColumnAs) => void }) {
  const b = seen.becomes;
  const levels = preview.levels.map((l) => l.level);
  // The fields a rule can weigh by: the file's numbers read in, by the names they're read in as.
  const weights = useMemo(() => preview.columns.flatMap((c) => (c.becomes.as === 'field' && c.numbers && c.column !== seen.column ? [c.becomes.name] : [])), [preview, seen.column]);
  if (b.as === 'level') {
    const level = levels.find((l) => l === b.level);
    const nodes = preview.levels.find((l) => l.level === level)?.nodes;
    return (
      <div className="flex flex-wrap items-center gap-1.5">
        fills the level
        <TextInput size="sm" className="w-28" label={`The level ${seen.column} fills`} list={`csv-map-levels`} value={b.level} onChange={(v) => onAs({ as: 'level', level: v })} data-slot="csv-map-level-name" />
        <datalist id="csv-map-levels">
          {levels.map((l) => (
            <option key={l} value={l} />
          ))}
        </datalist>
        <span className="text-muted-foreground">
          {nodes !== undefined ? `${nodes.toLocaleString('en-AU')} node${nodes === 1 ? '' : 's'}` : ''}
          {seen.filled < preview.rows ? `, ${numbered(preview.rows - seen.filled, 'row')} blank` : ''}
        </span>
      </div>
    );
  }
  if (b.as === 'field') {
    const rule = b.rule ?? null;
    const kind = rule?.by ?? 'none';
    const setRule = (r: FieldRule | null) => onAs({ ...b, rule: r });
    const weighted = rule && (rule.by === 'weighted_by' || rule.by === 'approximate') ? rule : null;
    const ruleOf = (by: string): FieldRule | null => {
      const field = weighted?.field ?? weights[0] ?? '';
      if (by === 'sum') return { by: 'sum' };
      if (by === 'same') return { by: 'same' };
      if (by === 'weighted_by' || by === 'approximate') return { by, field, times: weighted?.times };
      return null;
    };
    return (
      <div className="flex flex-wrap items-center gap-1.5">
        a field
        <TextInput size="sm" className="w-40" label={`The field ${seen.column} is read into, its folders split by \\`} value={b.name} onChange={(name) => onAs({ ...b, name })} data-slot="csv-map-field-name" />
        {seen.numbers && (
          <>
            <TextInput size="sm" className="w-14" label="Its unit" placeholder="unit" value={b.unit ?? ''} onChange={(unit) => onAs({ ...b, unit })} />
            <Select className="h-6 w-36" aria-label={`How ${seen.column} adds up`} value={kind} onChange={(e) => setRule(ruleOf(e.target.value))} data-slot="csv-map-rule">
              <option value="sum">adds up</option>
              <option value="weighted_by" disabled={weights.length === 0}>
                weighted by…
              </option>
              <option value="approximate" disabled={weights.length === 0}>
                approximate, weighted by…
              </option>
              <option value="same">the same throughout</option>
              <option value="none">no rule yet</option>
            </Select>
            {weighted && (
              <>
                <Select className="h-6 w-32" aria-label={`What ${seen.column} is weighted by`} value={weighted.field} onChange={(e) => setRule({ ...weighted, field: e.target.value })} data-slot="csv-map-weight">
                  {[...new Set([...weights, weighted.field])].map((w) => (
                    <option key={w} value={w}>
                      {w.replaceAll('\\', ' › ')}
                    </option>
                  ))}
                </Select>
                ×
                <Select className="h-6 w-28" aria-label={`What ${weighted.field} is multiplied by`} value={weighted.times ?? ''} onChange={(e) => setRule({ ...weighted, times: e.target.value || undefined })} data-slot="csv-map-times">
                  <option value="">nothing</option>
                  {[...new Set([...weights.filter((w) => w !== weighted.field), ...(weighted.times ? [weighted.times] : [])])].map((w) => (
                    <option key={w} value={w}>
                      {w.replaceAll('\\', ' › ')}
                    </option>
                  ))}
                </Select>
              </>
            )}
            {kind === 'none' && <span className="rounded border border-warning/60 bg-warning/10 px-1 text-warning">basis?</span>}
          </>
        )}
        {!seen.numbers && <span className="text-muted-foreground">of words</span>}
      </div>
    );
  }
  if (b.as === 'row_name') return <div className="text-muted-foreground">each row’s name, kept when it’s read again; {seen.different.toLocaleString('en-AU')} of {preview.rows.toLocaleString('en-AU')} different</div>;
  return <div className="text-muted-foreground">not read in</div>;
}

/** The nodes the levels make, the first of each open, each with its total of the field the tree adds up. */
function Tree({ preview }: { preview: CsvPreview }) {
  const [of, unit] = preview.total_of ?? ['', ''];
  return (
    <div className="flex min-h-0 flex-col rounded border border-border text-xs" data-slot="csv-map-tree">
      <div className="flex justify-between gap-2 border-b border-border px-2 py-1 font-semibold">
        <span>Nodes</span>
        <span className="truncate font-normal text-muted-foreground">{of ? `${of.split('\\').pop()}${unit ? ` (${unit})` : ''}` : 'rows'}</span>
      </div>
      <div className="min-h-0 flex-1 overflow-auto py-1">
        {preview.tree.length === 0 && <div className="px-2 text-muted-foreground">No levels yet: every row sits under the table itself. Make a column a level to see nodes.</div>}
        {preview.tree.map((n, i) => (
          <div key={i} className={cn('flex justify-between gap-2 whitespace-nowrap px-2', n.depth === 0 && 'bg-primary/10')} style={{ paddingLeft: 8 + n.depth * 12 }} data-slot="csv-map-node" data-depth={n.depth}>
            <span className={cn('truncate', !n.word && 'text-warning')}>{n.word || '(none)'}</span>
            <span className="tabular-nums text-muted-foreground">{n.total !== null ? n.total.toLocaleString('en-AU', { maximumFractionDigits: 0 }) : numbered(n.rows, 'row')}</span>
          </div>
        ))}
        {preview.more_nodes > 0 && <div className="px-2 text-muted-foreground">… {preview.more_nodes.toLocaleString('en-AU')} more</div>}
      </div>
    </div>
  );
}

/** The first rows as they'll read in: the levels first, then the row's name, then each field. */
function FirstRows({ preview }: { preview: CsvPreview }) {
  return (
    <div className="flex min-h-0 flex-col gap-1 text-xs" data-slot="csv-map-rows">
      <div className="font-semibold">
        What the table gets <span className="font-normal text-muted-foreground">· the first {Math.min(preview.first_rows.length, preview.rows)} of {preview.rows.toLocaleString('en-AU')} rows</span>
      </div>
      <div className="min-h-0 flex-1 overflow-auto rounded border border-border">
        <table className="w-full border-collapse">
          <thead>
            <tr>
              {preview.headers.map((h) => (
                <th key={h} className={cn('sticky top-0 border-b border-border bg-muted px-2 py-1 text-left font-semibold whitespace-nowrap', preview.levels.some((l) => l.level === h) && 'bg-primary/15')}>
                  {h.replaceAll('\\', ' › ')}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {preview.first_rows.map((r, i) => (
              <tr key={i}>
                {r.map((v, k) => (
                  <td key={k} className={cn('border-b border-border px-2 py-0.5 whitespace-nowrap', v !== null && v !== '' && !Number.isNaN(Number(v)) && 'text-right tabular-nums')}>
                    {v ?? ''}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
