import type { ObjectSummary } from '@/bridge';

/** A scenario's output (an older one's event log), if it has been run. */
export const ranOf = (objects: readonly ObjectSummary[], name: string) => objects.find((o) => o.kind === 'table' && o.attributes.schedule === name && (o.attributes['schedule table'] === 'output' || o.attributes['schedule table'] === 'events'));
/** Whether a table is one a scenario's blend wrote: not part of its run (0135). */
export const isBlend = (o: ObjectSummary) => typeof o.attributes['schedule table'] === 'string' && o.attributes['schedule table'].startsWith('blend');
