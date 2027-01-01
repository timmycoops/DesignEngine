import { Play, Trash2, X } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { type CalcCheck, type CalculatedColumn, calcCheck, calcParameters, calcTrace, type FieldRule, type FormulaTrace, type TraceOn } from '@/bridge';
import { Check, Choice, Field, refused, type Said, SaidLine, ScriptEditor, Select, TextInput } from '@/design-system/kit';
import { Button } from '@/design-system/ui/button';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { type FormulaExample, isOneLine, rowsExamples, shownFormula } from './calcFormula';
import { formulaNames, useLookupTables, useProjectScripts, useScenarios } from './scriptNames';
import { CopyForAi } from './CopyForAi';

type By = 'from_inputs' | 'sum' | 'max' | 'min' | 'weighted_by' | 'last' | 'nothing';

/** The editor's choice for a column's rule: the largest or smallest of one the same for all of it. */
const byOf = (rule: FieldRule | undefined): By => {
  if (!rule) return 'from_inputs';
  if (rule.by === 'same') return rule.total === 'nothing' ? 'nothing' : rule.total === 'last' ? 'last' : rule.total === 'smallest' ? 'min' : 'max';
  if (rule.by === 'approximate') return 'weighted_by';
  if (rule.by === 'ratio' || rule.by === 'block') return 'from_inputs';
  return rule.by;
};
const BYS: readonly By[] = ['from_inputs', 'sum', 'max', 'min', 'weighted_by', 'last', 'nothing'];
const BY_LABELS: Record<By, string> = { from_inputs: 'From its inputs', sum: 'Sum', max: 'Largest', min: 'Smallest', weighted_by: 'Weighted by', last: 'Last row', nothing: 'Nothing' };
/** Words don't add up: a group shows one its rows all share, the formula on its own inputs, its last row's, or nothing. */
const WORD_BYS: readonly By[] = ['max', 'from_inputs', 'last', 'nothing'];
const WORD_LABELS: Record<By, string> = { ...BY_LABELS, max: 'Where all the same' };

/**
 * A calculated column edited (Tables and scripts plan, decision 6): its name and unit, how a group adds it up, its
 * formula in the script box, one line or written out, with each problem on its line as it's typed, how the picked row
 * or group was worked out with what it read (decision 0150), and Copy for AI and Explain, which hand an AI the table's names and this formula, never a value. Save puts it on
 * the table, one `table.calculate` run; the grid works it out when it's shown.
 */
export function CalculatedEditor({
  table,
  numbers,
  levels = [],
  editing,
  picked,
  measures = null,
  onClose,
}: {
  /** The reserves table; null, the Objects table (Table setup plan, decision 9): a formula on each solid's row. */
  table: string | null;
  /** The table's number columns, for Weighted by, and its formulas that are summed. */
  numbers: string[];
  /** Its levels, top down, for the formulas to start from. */
  levels?: readonly string[];
  /** The column changed, or none for a new one. */
  editing: CalculatedColumn | null;
  /** The row or group to work it through on, and its words; on the Objects table, the solid. */
  picked: { on: TraceOn; label: string; solid?: string } | null;
  /** Opened from the table's measures, by the name a new one starts with: it's always one. */
  measures?: string | null;
  onClose: () => void;
}) {
  const { runRecord, summary } = useWorkspace();
  const scripts = useProjectScripts();
  const lookupTables = useLookupTables(table);
  const scenarios = useScenarios();
  const first = measures !== null ? measures : table ? 'strip_ratio' : 'coal_tonnes';
  const [name, setName] = useState(editing?.name ?? first);
  const [unit, setUnit] = useState(editing?.unit ?? '');
  const [by, setBy] = useState<By>(byOf(editing?.rule));
  const [measure, setMeasure] = useState(measures !== null || !!editing?.measure);
  const [weight, setWeight] = useState<string>(editing?.rule.by === 'weighted_by' ? editing.rule.field : (numbers[0] ?? ''));
  const [script, setScript] = useState(editing ? shownFormula(editing.name, editing.script) : table ? '0' : 'row.volume * row.rd');
  /** Whether it gives words, as the check found by trying it. */
  const [words, setWords] = useState(editing?.words ?? false);
  const [parameters, setParameters] = useState<string[]>(editing?.parameters ?? []);
  const [check, setCheck] = useState<CalcCheck | null>(null);
  const [trace, setTrace] = useState<FormulaTrace | null>(null);
  const [said, setSaid] = useState<Said | null>(null);

  useEffect(() => {
    // A new column reads the parameter tables its table's dataflow reads.
    if (!editing) void calcParameters(table).then((list) => setParameters(list.map(([id]) => id)));
  }, []);

  const rule: FieldRule =
    by === 'weighted_by' ? { by, field: weight } : by === 'max' ? { by: 'same', total: 'largest' } : by === 'min' ? { by: 'same', total: 'smallest' } : by === 'last' || by === 'nothing' ? { by: 'same', total: by } : { by };
  const column: CalculatedColumn = useMemo(() => ({ name: name.trim(), unit: words ? '' : unit.trim(), script, words, rule: measure ? { by: 'from_inputs' } : rule, parameters, ...(measure ? { measure } : {}) }), [name, unit, script, words, by, weight, parameters, measure]);
  const replaces = editing && editing.name !== column.name ? editing.name : null;
  // Checked as it's typed: each problem on its line.
  useEffect(() => {
    let live = true;
    const t = setTimeout(() => {
      void calcCheck(table, column, editing?.name ?? null)
        .then((c) => {
          if (!live) return;
          // What it gives is found by trying it, never asked: checked again as that.
          if (c.gives_words !== null && c.gives_words !== words) {
            setWords(c.gives_words);
            if (c.gives_words && measures === null) setMeasure(false);
            if (c.gives_words && !WORD_BYS.includes(by)) setBy('max');
            return;
          }
          setCheck(c);
        })
        .catch((e) => live && setSaid(refused(String(e))));
    }, 200);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [table, column]);

  // How one row was worked out says nothing of the next picked, or of the formula once it's changed.
  useEffect(() => setTrace(null), [picked, column]);

  const run = async () => {
    if (!picked) return setSaid(refused(table ? 'Pick a row of the grid to see how it was worked out' : 'Pick a solid in the grid to see how it was worked out'));
    try {
      setTrace(await calcTrace(table, column, picked.on, picked.label, picked.solid ?? null, editing?.name ?? null));
      setSaid(null);
    } catch (e) {
      setTrace(null);
      setSaid(refused(String(e)));
    }
  };
  const save = async () => {
    const outcome = await runRecord('table.calculate', table ? { table, column, replaces } : { objects: true, column, replaces });
    if (outcome.error) return setSaid(refused(outcome.error));
    onClose();
  };
  const remove = async () => {
    if (!editing) return;
    // The Objects table's columns are kept in its own table (decision 9).
    const holder = table ?? summary?.objects.find((o) => o.objects_own)?.id;
    if (!holder) return;
    const outcome = await runRecord('table.remove_column', { table: holder, column: editing.name });
    if (outcome.error) return setSaid(refused(outcome.error));
    onClose();
  };

  const examples = useMemo(() => measure ? [] : rowsExamples(numbers.filter((n) => n !== column.name), levels), [numbers.join('|'), levels.join('|'), column.name, measure]);
  const startFrom = (e: FormulaExample) => {
    setScript(e.script);
    setWords(false);
    setBy(e.by);
  };

  const problems = check?.problems ?? [];
  // A formula typed as one line runs as the second of the one it's written out as.
  const down = isOneLine(script) ? 1 : 0;
  const ran = trace?.lines.map((l) => l.line - down) ?? [];
  const formulas = new Set(check?.names.calculated ?? []);
  return (
    <div className="flex min-h-0 flex-col gap-2 border-b border-border bg-muted/20 p-2" data-slot="calculated-editor">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <Field label={measures !== null ? 'Measure' : 'Column'}>
          <TextInput className="w-40" value={name} label="The calculated column's name" onChange={(value) => setName(value)} />
        </Field>
        <Field label="Unit">
          {words ? <span className="text-muted-foreground" data-slot="calculated-words">words or a date</span> : <TextInput className="w-20" value={unit} label="Its unit" placeholder="m3/t" onChange={(value) => setUnit(value)} />}
        </Field>
        {measure ? (
          <span className="text-muted-foreground" data-slot="calculated-measure-said">worked on the totals, never averaged</span>
        ) : (
          <Field label="A group">
            <Choice value={by} options={words ? WORD_BYS : BYS} labels={words ? WORD_LABELS : BY_LABELS} onChange={setBy} label="What a strip, a pit or any group shows: worked again on the group's own inputs (a ratio's way), each row's value summed, the largest, the smallest, averaged by a column, its last row in the table's own order, or nothing" />
          </Field>
        )}
        {!measure && by === 'weighted_by' && (
          <Select value={weight} aria-label="The column it's weighted by" onChange={(e) => setWeight(e.target.value)}>
            {numbers.filter((n) => n !== editing?.name && n !== column.name).map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </Select>
        )}
        {table && measures === null && !words && (
          <Check checked={measure} onChange={setMeasure} label="One of the table's measures: worked on the totals of whatever it's shown for, and read from here by the Schedule pages, the cases and the report" slot="calculated-measure">
            A measure
          </Check>
        )}
        <span className="ml-auto flex items-center gap-1">
          <CopyForAi brief={{ kind: 'calculated', table: table ?? undefined, objects: table === null, source: script, name: column.name }} problems={problems} />
          <button type="button" className="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground" aria-label="Close the calculated column" onClick={onClose}>
            <X className="size-3.5" />
          </button>
        </span>
      </div>
      <ScriptEditor value={script} onChange={setScript} problems={problems} ran={ran} label="The calculated column's formula" className="max-h-56 min-h-28" names={{ ...formulaNames(check?.names, scripts), tables: lookupTables, scenarios: scenarios ?? [], row: 'row' }} />
      {examples.length > 0 && (
        <div className="flex flex-wrap items-center gap-1" data-slot="calculated-examples">
          <span className="text-muted-foreground">Other rows, start from</span>
          {examples.map((e) => (
            <Button key={e.label} variant="outline" size="sm" className="h-6 px-2 text-xs" onClick={() => startFrom(e)} title={`${e.what}: ${e.script}`}>
              {e.label}
            </Button>
          ))}
        </div>
      )}
      {problems.length > 0 && (
        <div className="text-destructive" data-slot="calculated-problems">
          {problems.map((p, i) => (
            <div key={i}>{p.line ? `Line ${p.line}: ${p.message}` : p.message}</div>
          ))}
        </div>
      )}
      {trace && (
        <div className="flex flex-col gap-0.5 font-mono text-xs" data-slot="calculated-trace">
          <span className="font-sans text-muted-foreground">On {trace.block}:</span>
          {trace.said.map((s, i) => (
            <span key={i} className="font-sans">
              {s}
            </span>
          ))}
          {trace.reads.length > 0 && (
            <ul data-slot="calculated-reads">
              {trace.reads.map(([k, v], i) => (
                <li key={i}>
                  <span className="text-muted-foreground">{formulas.has(k) ? 'ƒ ' : ''}{k}</span> {v}
                </li>
              ))}
            </ul>
          )}
          {trace.lines.map((l, i) => (
            <span key={i}>
              <span className="text-muted-foreground">{l.line - down}</span> {l.text}
              {l.values.length > 0 && <span className="text-edited"> {l.values.map(([k, v]) => `${k} = ${v}`).join(', ')}</span>}
            </span>
          ))}
          {trace.sets.map(([k, v]) => (
            <span key={k} className="text-ok">
              {k} = {v}
            </span>
          ))}
          {trace.stopped && <span className="text-destructive">{trace.stopped.line ? `Stopped at line ${trace.stopped.line - down}: ` : 'Stopped: '}{trace.stopped.message}</span>}
        </div>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="outline" size="sm" className="h-6 px-2 text-xs" disabled={problems.length > 0} onClick={() => void run()} title={picked ? `How ${picked.label} was worked out: what the formula read, its lines and what it gave, nothing kept` : 'Pick a row of the grid to see how it was worked out'}>
          <Play className="size-3.5" /> Show how {picked ? picked.label : 'the picked row'} was worked out
        </Button>
        {parameters.length > 0 && <span className="text-muted-foreground">p reads {parameters.length} parameter table{parameters.length === 1 ? '' : 's'}</span>}
        <span className="ml-auto flex items-center gap-1">
          <SaidLine said={said} inline />
          {editing && (
            <Button variant="outline" size="sm" className="h-6 px-2 text-xs" onClick={() => void remove()} title="Take this calculated column off the table (one undo puts it back)">
              <Trash2 className="size-3.5" /> Take it out
            </Button>
          )}
          <Button size="sm" className={cn('h-6 px-2 text-xs')} disabled={problems.length > 0 || !column.name} onClick={() => void save()} title="Put it on the table, one run: the grid works it out when it's shown">
            {editing ? 'Save' : 'Put on the table'}
          </Button>
        </span>
      </div>
    </div>
  );
}
