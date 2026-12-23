// The release logic's arithmetic on the app's side (decision 0134), apart from the page so it's tested on its own: the
// view read from its bytes, tasks done by a step, the bars of the clock, and what each dependency says it adds.
import type { ReleaseLine, ReleaseView } from '@/bridge';

/** The view from its bytes, as `ReleaseView::packed` writes them: four lists of u32s, the rest as JSON, five lengths. */
export function readRelease(buffer: ArrayBuffer): ReleaseView {
  const tail = new DataView(buffer, buffer.byteLength - 20);
  const lengths = [0, 1, 2, 3, 4].map((k) => tail.getUint32(4 * k, true));
  let at = 0;
  const list = (n: number) => {
    const out = new Uint32Array(buffer, at, n);
    at += 4 * n;
    return out;
  };
  const [leaf, leaf_from, step, process] = lengths.slice(0, 4).map(list);
  const head = JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, at, lengths[4])));
  return { ...head, leaf, leaf_from, step, process };
}

/** Each process's tasks done before each step, and after the last: one more than the steps. */
export const doneBefore = (released: readonly (readonly number[])[]): number[][] =>
  released.map((p) => {
    const sum = [0];
    for (const x of p) sum.push(sum[sum.length - 1] + x);
    return sum;
  });

/** What's released, done and still to be released on a step (from 0; past the last, all is done). */
export function standing(released: readonly (readonly number[])[], before: readonly (readonly number[])[], tasks: number, step: number) {
  const each = released.map((p) => p[step] ?? 0);
  const out = each.reduce((a, b) => a + b, 0);
  const done = before.reduce((a, s) => a + s[Math.min(step, s.length - 1)], 0);
  return { each, released: out, done, waiting: tasks - done - out };
}

/** Tasks released over the logic in at most `most` bars, as shares of the tallest. */
export function stepBars(released: readonly (readonly number[])[], steps: number, most = 160): number[] {
  const many = Math.max(1, Math.min(most, steps));
  const out = Array.from({ length: many }, () => 0);
  for (const p of released) p.forEach((x, k) => (out[Math.floor((k * many) / Math.max(1, steps))] += x));
  const top = Math.max(...out, 1);
  return out.map((x) => x / top);
}

const n = (x: number) => x.toLocaleString('en-AU');
const count = (x: number, one: string, many = `${one}s`) => `${n(x)} ${x === 1 ? one : many}`;

/** What a dependency adds, read with the rest: its links, how many are needed, and the lines that cover the others. */
export function lineAdds(line: ReleaseLine, lines: readonly ReleaseLine[]): string {
  if (!line.on) return 'switched off';
  if (line.left_out) return 'left out';
  if (!line.links) return line.name.startsWith('hold') ? 'a date, so it moves no step' : 'makes its tasks, so it is always read';
  if (line.made === 0) return 'makes no links';
  if (line.needed === line.made) return `${count(line.made, 'link')}, ${line.made === 1 ? 'needed' : 'all needed'}`;
  if (line.needed > 0) return `${count(line.made, 'link')}, ${n(line.needed)} needed`;
  const by = line.by.map((i) => lines[i]?.row ?? i + 1).sort((a, b) => a - b);
  const said = by.length > 1 ? `lines ${by.slice(0, -1).join(', ')} and ${by[by.length - 1]}` : by[0] === undefined ? 'the others' : `line ${by[0]}`;
  return `adds nothing: ${line.made === 1 ? 'its link is' : `its ${n(line.made)} links are`} covered by ${said}`;
}

/** The blocks a dependency filled a gap on, in words; empty for none. */
export const lineFilled = (filled: number) => (filled > 0 ? `${count(filled, 'block')} without that seam: the next one up stands for it` : '');
