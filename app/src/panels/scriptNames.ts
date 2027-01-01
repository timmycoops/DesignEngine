import { useEffect, useMemo, useRef, useState } from 'react';
import { objectDetails, type ScenarioToRead, scenariosToRead } from '@/bridge';
import type { ScriptName, ScriptNames } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';

/**
 * The names a script box offers as it's typed (decision 0099): the project's scripts for `load("…")`, a table's columns
 * for `t["…"]`, parameter tables' columns for `p.`, and a checked formula's own names. Names only, never a value.
 */

/** The project's scripts, by name, for `load("…")`. */
export function useProjectScripts(): string[] {
  const { summary } = useWorkspace();
  return useMemo(() => (summary?.objects ?? []).filter((o) => o.kind === 'script').map((o) => o.name), [summary]);
}

/** A table's columns with their units; none while it's read or when there's no table. */
export function useTableColumns(table: string | null | undefined): ScriptName[] {
  const [columns, setColumns] = useState<ScriptName[]>([]);
  useEffect(() => {
    if (!table) return setColumns([]);
    let live = true;
    void objectDetails(table)
      .then((d) => live && d.measures.kind === 'table' && setColumns(d.measures.columns.map((c) => ({ name: c.name, unit: c.unit }))))
      .catch(() => live && setColumns([]));
    return () => {
      live = false;
    };
  }, [table]);
  return columns;
}

/** The columns of parameter tables, each once, the first table's first. */
export function useParameterColumns(tables: string[]): ScriptName[] {
  const [columns, setColumns] = useState<ScriptName[]>([]);
  const key = tables.join(',');
  useEffect(() => {
    let live = true;
    void Promise.all(tables.map((t) => objectDetails(t).catch(() => null))).then((all) => {
      if (!live) return;
      const out: ScriptName[] = [];
      for (const d of all) {
        if (d?.measures.kind !== 'parameter_table') continue;
        for (const c of d.measures.parameters.columns) if (!out.some((o) => o.name === c.name)) out.push({ name: c.name, unit: c.text ? 'words' : c.unit });
      }
      setColumns(out);
    });
    return () => {
      live = false;
    };
  }, [key]);
  return columns;
}

/** The project's parameter tables, each with its columns and the keys its rows filter on, for `lookup("…")`. */
export function useParameterTables(): { name: string; columns: ScriptName[]; filters: string[] }[] {
  const { summary } = useWorkspace();
  const ids = useMemo(() => (summary?.objects ?? []).filter((o) => o.kind === 'parameter_table').map((o) => `${o.id}@${o.revision}`), [summary]);
  const [tables, setTables] = useState<{ name: string; columns: ScriptName[]; filters: string[] }[]>([]);
  const key = ids.join(',');
  useEffect(() => {
    let live = true;
    void Promise.all(ids.map((i) => objectDetails(i.split('@')[0]).catch(() => null))).then((all) => {
      if (!live) return;
      setTables(
        all.flatMap((d) =>
          d?.measures.kind === 'parameter_table' ? [{ name: d.name, columns: d.measures.parameters.columns.map((c) => ({ name: c.name, unit: c.text ? 'words' : c.unit })), filters: d.measures.parameters.filters }] : [],
        ),
      );
    });
    return () => {
      live = false;
    };
  }, [key]);
  return tables;
}

/** What a calculated column's formula may look up (decision 0150): the parameter tables, and every other table by its own
 * columns, matched on any of its words. `own` is the table the formula is on, which it reads by `row`. */
export function useLookupTables(own: string | null): { name: string; columns: ScriptName[]; filters: string[]; rows?: boolean }[] {
  const { summary } = useWorkspace();
  const parameters = useParameterTables();
  const [tables, setTables] = useState<{ name: string; columns: ScriptName[]; filters: string[]; rows: boolean }[]>([]);
  const ids = useMemo(() => (summary?.objects ?? []).filter((o) => o.kind === 'table' && !o.objects_own && o.id !== own).map((o) => `${o.id}@${o.revision}`), [summary, own]);
  const key = ids.join(',');
  useEffect(() => {
    let live = true;
    void Promise.all(ids.map((i) => objectDetails(i.split('@')[0]).catch(() => null))).then((all) => {
      if (!live) return;
      setTables(
        all.flatMap((d) =>
          d?.measures.kind === 'table' ? [{ name: d.name, columns: d.measures.columns.map((c) => ({ name: c.name, unit: c.text ? 'words' : (c.unit ?? '') })), filters: d.measures.columns.filter((c) => c.text && /^\w+$/.test(c.name)).map((c) => c.name), rows: true }] : [],
        ),
      );
    });
    return () => {
      live = false;
    };
  }, [key]);
  return useMemo(() => [...parameters, ...tables], [parameters, tables]);
}

/** What a formula may read, by revision: every table, scenario and its run, and script of the project but `own`. */
function useWhatFormulasRead(own: string | null = null): string {
  const { summary } = useWorkspace();
  return useMemo(() => (summary?.objects ?? []).filter((o) => o.id !== own && ['table', 'parameter_table', 'schedule', 'script'].includes(o.kind)).map((o) => `${o.id}@${o.revision}`).join(','), [summary, own]);
}

/**
 * A count that goes up whenever something a formula may read changes, for what shows worked out numbers to ask for them
 * again: a looked up table edited, a scenario run again. `reading` says whether any formula is shown; `own` is the table
 * shown, which is asked again for itself.
 */
export function useReadAgain(reading: boolean, own: string | null): number {
  const key = useWhatFormulasRead(own);
  const [again, setAgain] = useState(0);
  const was = useRef(key);
  const now = useRef(reading);
  now.current = reading;
  useEffect(() => {
    if (was.current === key) return;
    was.current = key;
    if (now.current) setAgain((n) => n + 1);
  }, [key]);
  return again;
}

/** The project's scenarios, for a formula to read the last run of (decision 0152); null while they're read. */
export function useScenarios(): ScenarioToRead[] | null {
  const key = useWhatFormulasRead();
  const [scenarios, setScenarios] = useState<ScenarioToRead[] | null>(null);
  useEffect(() => {
    let live = true;
    void scenariosToRead()
      .then((s) => live && setScenarios(s))
      .catch(() => live && setScenarios([]));
    return () => {
      live = false;
    };
  }, [key]);
  return scenarios;
}

export { allocationGuide, guideFor } from './scriptGuide';

/** A formula's names as its check gives them: fields with units, labels, parameters (words marked). */
export function formulaNames(names: { fields: [string, string][]; labels: string[]; parameters: [string, string, boolean][] } | null | undefined, scripts: string[]): Omit<ScriptNames, 'calls'> {
  return {
    kind: 'formula',
    fields: (names?.fields ?? []).map(([name, unit]) => ({ name, unit })),
    labels: names?.labels ?? [],
    parameters: (names?.parameters ?? []).map(([name, unit, text]) => ({ name, unit: text ? 'words' : unit })),
    scripts,
  };
}
