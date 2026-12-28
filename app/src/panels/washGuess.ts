/**
 * Which of a seam model's grids is the yield and which the ash at each cut, guessed from their codes for a planner to
 * check: a code holding the cut's digits (`1.30`, `130`, `1.3`, `13`), and a `y` or an `a` in its letters. A guess only
 * fills the pickers in; nothing is read by it.
 */

export interface WashRow {
  density: number;
  yield: string;
  ash: string;
}

/** The cuts typed, lightest first; null where one isn't a density or they don't rise. */
export function cutsFrom(text: string): number[] | null {
  const cuts = text.split(/[\s,;]+/).filter(Boolean).map((w) => Number(w.replace(/^f/i, '')));
  const good = cuts.length > 0 && cuts.every((c, i) => Number.isFinite(c) && c > 1 && c < 3 && (i === 0 || c > cuts[i - 1]));
  return good ? cuts : null;
}

const digitsOf = (code: string) => (code.match(/\d+(\.\d+)?/g) ?? []).map((d) => (d.includes('.') ? Number(d) : Number(`${d[0]}.${d.slice(1) || '0'}`)));
const lettersOf = (code: string) => code.toLowerCase().replace(/[^a-z]/g, '');

/** The rows for these cuts, each grid guessed where one code alone fits, else left to pick. */
export function washRows(cuts: number[], codes: string[]): WashRow[] {
  return cuts.map((density) => {
    const at = codes.filter((c) => digitsOf(c).some((d) => Math.abs(d - density) < 1e-9));
    const yields = at.filter((c) => /y/.test(lettersOf(c)) && !/as/.test(lettersOf(c)));
    const ashes = at.filter((c) => /a/.test(lettersOf(c)) && !yields.includes(c));
    return { density, yield: yields.length === 1 ? yields[0] : '', ash: ashes.length === 1 ? ashes[0] : '' };
  });
}

/** The raw ash: a code with no density in it that reads as ash. */
export function rawAshOf(codes: string[]): string {
  const names = ['as', 'ash', 'raw_ash', 'rawash', 'ash_raw', 'ash_ad'];
  return names.map((n) => codes.find((c) => c.toLowerCase() === n)).find(Boolean) ?? '';
}

/** Picked in place of a raw ash grid: the heaviest cut floats nearly all the coal, so its ash is the raw coal's. */
export const NO_RAW_ASH = 'none';

/** What's still to pick, in words; empty when it can be added. */
export function washMissing(rows: WashRow[], raw: string): string {
  const row = rows.find((r) => !r.yield || !r.ash);
  if (row) return `F${row.density.toFixed(2)} needs its ${!row.yield ? 'yield' : 'ash'} grid`;
  if (!raw) return "pick the raw ash: the sinks' ash is worked out from it";
  const all = [...rows.flatMap((r) => [r.yield, r.ash]), ...(raw === NO_RAW_ASH ? [] : [raw])];
  const twice = all.find((c, i) => all.indexOf(c) !== i);
  return twice ? `${twice} is picked twice` : '';
}
