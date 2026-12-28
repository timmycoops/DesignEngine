// What each pit stacks, drawn (decision 0134, DP4): a column a stretch that goes by its own words, top down, each bed in
// its shared name's colour and joined to the same name in the next column; one that wants a name dashed in red.
import type { SharedNameView, StackLevelView } from '@/bridge';
import { BED_GAP, bedsAt, nameColour, WANTS_NAME } from './nameLook';

const css = (hex: number) => `#${hex.toString(16).padStart(6, '0')}`;
const same = (a: string | null, b: string | null) => !!a && !!b && a.toLowerCase() === b.toLowerCase();
const [WIDE, BETWEEN, HEAD] = [132, 44, 34];
/** The most columns drawn; a mine with more goes by its lines and the pit. */
const MOST = 60;
/** Words cut to what a bed or a heading holds. */
const cut = (w: string, most: number) => (w.length > most ? `${w.slice(0, most - 1)}…` : w);

export interface PickedBed {
  stretch: number;
  word: number;
}

export function NameStacks({ level, names, picked, only, onPick }: { level: StackLevelView; names: readonly SharedNameView[]; picked: PickedBed | null; only: string | null; onPick: (b: PickedBed) => void }) {
  const columns = level.stretches.slice(0, MOST).map((s) => ({ s, beds: bedsAt(s.words, !level.seams) }));
  const high = HEAD + Math.max(0, ...columns.map(({ beds }) => (beds.length ? beds[beds.length - 1].y + beds[beds.length - 1].h : 0))) + BED_GAP;
  const wide = columns.length * (WIDE + BETWEEN) - BETWEEN;
  /** A name's run down a column, top to bottom. */
  const runOf = (c: (typeof columns)[number], name: string) => {
    const mine = c.beds.filter((_, k) => same(c.s.words[k].name, name));
    return mine.length ? [mine[0].y, mine[mine.length - 1].y + mine[mine.length - 1].h] : null;
  };
  const here = names.filter((x) => same(x.level, level.level));
  return (
    <div className="overflow-x-auto" data-slot="name-stacks" data-columns={columns.length}>
      <svg width={wide} height={high} role="group" aria-label={`Each pit's ${level.level.toLowerCase()} names, top down`} style={{ fontSize: 12 }}>
        {columns.slice(1).flatMap((right, i) =>
          here.map(({ name }) => {
            const a = runOf(columns[i], name), b = runOf(right, name);
            if (!a || !b) return null;
            const x = i * (WIDE + BETWEEN) + WIDE, end = x + BETWEEN, mid = x + BETWEEN / 2;
            const [a0, a1, b0, b1] = [a[0], a[1], b[0], b[1]].map((y) => y + HEAD);
            return <path key={`${i}|${name}`} d={`M${x},${a0} C${mid},${a0} ${mid},${b0} ${end},${b0} L${end},${b1} C${mid},${b1} ${mid},${a1} ${x},${a1} Z`} fill={css(nameColour(names, name))} opacity={only && !same(only, name) ? 0.06 : 0.22} />;
          }),
        )}
        {columns.map(({ s, beds }, i) => (
          <g key={`${s.at}|${i}`} transform={`translate(${i * (WIDE + BETWEEN)},0)`} data-slot="name-stack" data-at={s.at}>
            <text y={11} fontWeight={600} fill="var(--foreground)">
              <title>{`${s.at}: ${s.blocks.toLocaleString()} blocks`}</title>
              {cut(s.at.split(', ')[0], 20)}
            </text>
            <text y={25} fontSize={11} fill="var(--muted-foreground)">
              {/* Its strips where it's part of a pit, which is what tells it from the next column; else how big it is. */}
              {cut(s.at.includes(', ') ? s.at.slice(s.at.indexOf(', ') + 2) : `${s.blocks.toLocaleString()} block${s.blocks === 1 ? '' : 's'}`, 24)}
            </text>
            {s.words.map((w, k) => {
              const wants = w.unnamed > 0, colour = w.name ? css(nameColour(names, w.name)) : null, on = picked?.stretch === i && picked.word === k;
              const { y, h } = beds[k], can = wants || !!w.name || w.coal || !level.seams;
              const said = `${s.at}, ${w.word}: ${wants ? 'no shared name' : (w.name ?? 'needs none')}`;
              return (
                <g
                  key={w.word}
                  transform={`translate(0,${HEAD + y})`}
                  role={can ? 'button' : undefined}
                  tabIndex={can ? 0 : undefined}
                  aria-label={can ? said : undefined}
                  aria-pressed={can ? on : undefined}
                  className={can ? 'cursor-pointer outline-none' : undefined}
                  onClick={can ? () => onPick({ stretch: i, word: k }) : undefined}
                  onKeyDown={can ? (e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), onPick({ stretch: i, word: k })) : undefined}
                  opacity={only && w.name && !same(only, w.name) ? 0.4 : 1}
                  data-slot="name-bed"
                  data-word={w.word}
                  data-name={w.name ?? ''}
                  data-wants={wants ? 'yes' : 'no'}
                >
                  <title>{said}</title>
                  <rect x={0.75} y={0.75} width={WIDE - 1.5} height={h - 1.5} rx={3} fill={colour ?? 'var(--muted)'} fillOpacity={colour ? 0.35 : wants ? 0.2 : 1} stroke={on ? 'var(--foreground)' : wants ? css(WANTS_NAME) : (colour ?? 'transparent')} strokeWidth={on ? 1.75 : 1.25} strokeDasharray={wants && !on ? '4 3' : undefined} />
                  <text x={7} y={h / 2 + 4} fontWeight={w.coal ? 600 : 400} fontSize={h < 20 ? 11 : 12} fill={w.coal || !level.seams ? 'var(--foreground)' : 'var(--muted-foreground)'}>
                    {cut(w.word, 11)}
                  </text>
                  <text x={WIDE - 7} y={h / 2 + 4} textAnchor="end" fontSize={11} fill={wants ? css(WANTS_NAME) : 'var(--foreground)'}>
                    {wants ? 'name it' : w.name && !same(w.name, w.word) ? cut(w.name, 9) : ''}
                  </text>
                </g>
              );
            })}
          </g>
        ))}
      </svg>
      {level.stretches.length > MOST && <div className="text-muted-foreground">The first {MOST} of {level.stretches.length} stretches; the pit shows them all.</div>}
    </div>
  );
}
