// What the pit says of its rolling ramps at a step or a date (decision 0142), apart from the view so it's tested on its own.

export interface StripRamp {
  strip: string;
  from: number;
  /** None where some of it stays for good. */
  until: number | null;
}

const and = (words: readonly string[]) => (words.length > 1 ? `${words.slice(0, -1).join(', ')} and ${words.at(-1)}` : (words[0] ?? ''));

/** The strips with a ramp standing at a step or an hour. */
export const standingAt = (strips: readonly StripRamp[], at: number): string[] => strips.filter((s) => s.from <= at && (s.until === null || at < s.until)).map((s) => s.strip);

/** `Ramp standing in strips 1 and 2`: their names while they're few. */
export function standingWords(strips: readonly string[]): string {
  if (strips.length === 0) return 'No ramp standing yet';
  const named = [...new Set(strips)];
  return named.length === strips.length && named.length <= 4 ? `Ramp standing in ${named.length === 1 ? 'strip' : 'strips'} ${and(named)}` : `Ramp standing in ${strips.length.toLocaleString('en-AU')} strips`;
}

/** Whether what's being dug has a way out for trucks, in words. */
export function wayWords(digging: number, none: number): string {
  if (digging === 0) return 'nothing being dug beside a ramp';
  const n = (k: number) => k.toLocaleString('en-AU');
  if (digging === 1) return `the block being dug has ${none ? 'no' : 'a'} way out`;
  if (none === 0) return `all ${n(digging)} blocks being dug have a way out`;
  if (none === digging) return `none of the ${n(digging)} blocks being dug has a way out`;
  return `${n(none)} of ${n(digging)} blocks being dug ${none === 1 ? 'has' : 'have'} no way out`;
}
