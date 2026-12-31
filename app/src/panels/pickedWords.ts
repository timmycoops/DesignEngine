import type { MeshValidity, ObjectSummary } from '../bridge.ts';
import { fmt } from './format.ts';

/** A volume, area or length as a figure: whole from a thousand up, finer as it gets smaller. */
export const figure = (v: number) => fmt(v, Math.abs(v) >= 1000 ? 0 : Math.abs(v) >= 10 ? 1 : 3);

/**
 * What a mesh's checks come to, in a line: a solid closed with no faults, or each that doesn't hold. An open surface is no
 * fault, and a check never run is said, not passed over.
 */
export function checksSaid(v: MeshValidity, solid: boolean): { text: string; ok: boolean } {
  const faults = [
    solid && v.closed === false && 'not closed',
    v.manifold === false && 'not manifold',
    v.consistent_winding === false && 'winding not consistent',
    v.non_degenerate === false && 'degenerate triangles',
    v.non_self_intersecting === false && 'crosses itself',
  ].filter((w): w is string => !!w);
  const words = faults.length > 0 ? faults : [v.closed ? 'closed' : 'open', 'no faults'];
  if (v.non_self_intersecting === null) words.push('crossings not checked');
  const text = words.join(', ');
  return { text: text[0].toUpperCase() + text.slice(1), ok: faults.length === 0 && v.non_self_intersecting !== null };
}

/** Once each, where it was last: the last is the one a panel showing one takes. A whole mine is hundreds of thousands. */
export const onceEach = (ids: readonly string[]): string[] => [...new Set([...ids].reverse())].reverse();

/** Where several picked are: `solids on blocks`, `solids on 3 layers`, `objects on 2 layers`; `kind` where they're all of one. */
export function pickedOn(objects: Pick<ObjectSummary, 'layer' | 'kind'>[], kind: string | null, layerName: (id: string) => string): string {
  const layers = new Set(objects.map((o) => o.layer));
  const what = kind ? `${kind.toLowerCase()}${kind.endsWith('s') ? '' : 's'}` : 'objects';
  return `${what} on ${layers.size === 1 ? layerName(objects[0].layer) : `${layers.size} layers`}`;
}
