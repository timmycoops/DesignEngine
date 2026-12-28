import type { ObjectSummary, ProjectSummary } from '@/bridge';

/** A scenario's output (an older one's event log), if it has been run. */
export const ranOf = (objects: readonly ObjectSummary[], name: string) => objects.find((o) => o.kind === 'table' && o.attributes.schedule === name && (o.attributes['schedule table'] === 'output' || o.attributes['schedule table'] === 'events'));
/** Whether one of a scenario's result tables, by its `schedule table`, is its blend's (0135) or its cases' (0137): not part of its run. */
export const besideRun = (what: unknown) => typeof what === 'string' && (what.startsWith('blend') || what.startsWith('case'));

/** What a run's own tables are now: another once it's run again. */
export const runKeyOf = (objects: ProjectSummary['objects'], schedule: string) =>
  objects
    .filter((o) => o.kind === 'table' && o.attributes.schedule === schedule && !besideRun(o.attributes['schedule table']))
    .map((o) => `${o.id}:${o.revision}`)
    .join(',');
/** What the solids drawn are. */
export const solidsKeyOf = (summary: ProjectSummary | null) => (summary?.solid_layers ?? []).map((l) => JSON.stringify(l)).join(',');
/** What a run's mined-out topography was worked out from: its run and the solids it's drawn on. */
export const runBasis = (summary: ProjectSummary, schedule: string) => `${runKeyOf(summary.objects, schedule)}|${solidsKeyOf(summary)}`;
