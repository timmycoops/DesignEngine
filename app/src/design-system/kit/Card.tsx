import { Info } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from 'cn';

/**
 * A page's card (decision 0146), the only box a page draws round a part of itself: what it is and a few quieter words over
 * a line, then the part. A card sits on the page, never in another. `flush` for a table that runs to its edges, `tight` for
 * a small one with no title; `end` for its buttons, at the right of its head; `tip` for how it's read, behind a mark by its
 * title (0149). What else it's given goes on its box, as `data-` marks.
 */
export function Card({ title, small, tip, end, slot, children, flush = false, tight = false, className, bodyClassName, ...rest }: { title?: ReactNode; small?: ReactNode; tip?: string; end?: ReactNode; slot: string; children: ReactNode; flush?: boolean; tight?: boolean; className?: string; bodyClassName?: string } & { [mark: `data-${string}`]: string | number | undefined }) {
  return (
    <section className={cn('min-w-0 rounded-md border border-border', className)} data-slot={slot} data-card="" {...rest}>
      {title !== undefined && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-border px-3 py-2 font-semibold">
          {title}
          {tip && <Tip words={tip} />}
          {small && <span className="font-normal text-muted-foreground">{small}</span>}
          {end && <span className="ml-auto flex flex-wrap items-center gap-1 font-normal">{end}</span>}
        </div>
      )}
      <div className={cn(flush ? 'overflow-x-auto' : tight ? 'p-2' : 'p-3', bodyClassName)}>{children}</div>
    </section>
  );
}

/** Help kept out of the way (decision 0149): a mark that shows it where it's pointed at, and has it read out where it's tabbed to. */
export const Tip = ({ words }: { words: string }) => (
  <span role="img" tabIndex={0} title={words} aria-label={words} className="-ml-1.5 inline-flex cursor-help rounded text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring" data-slot="tip">
    <Info className="size-3.5" aria-hidden />
  </span>
);

/** A key figure (decision 0146): the number big, what it is small, beside it or, with `under`, below it. */
export function Figure({ value, children, under = false }: { value: ReactNode; children?: ReactNode; under?: boolean }) {
  const number = <span className="text-lg font-semibold tabular-nums">{value}</span>;
  return under ? (
    <div>
      <div>{number}</div>
      <div className="text-muted-foreground">{children}</div>
    </div>
  ) : (
    <>
      {number} {children}
    </>
  );
}

/** A page's head (decision 0146): its name and, beside it, what it's for in a line; `tip` for how it's used (0149). */
export function PageHead({ title, line, tip }: { title: string; line: ReactNode; tip?: string }) {
  return (
    <div className="flex flex-wrap items-baseline gap-x-3">
      <h2 className="text-base font-bold">{title}</h2>
      {tip && <Tip words={tip} />}
      <p className="text-muted-foreground">{line}</p>
    </div>
  );
}
