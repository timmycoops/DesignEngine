import type { ObjectSummary } from '@/bridge';

/** A scenario's output (an older one's event log), if it has been run. */
export const ranOf = (objects: readonly ObjectSummary[], name: string) => objects.find((o) => o.kind === 'table' && o.attributes.schedule === name && (o.attributes['schedule table'] === 'output' || o.attributes['schedule table'] === 'events'));
/** Whether one of a scenario's result tables, by its `schedule table`, is its blend's (0135) or its cases' (0137): not part of its run. */
export const besideRun = (what: unknown) => typeof what === 'string' && (what.startsWith('blend') || what.startsWith('case'));
