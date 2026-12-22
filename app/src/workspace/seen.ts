/**
 * What a panel out of sight goes by: the project as it was last seen there. Kept free of React.
 */
export interface Seen<T> {
  value: T;
  /** The project open when it was seen: its session, null before one is open. */
  session: number | null;
}

/**
 * What a panel shows now: the latest while it's in sight; out of sight, what it last saw, so nothing in it is read again
 * until it's shown; and nothing at all before it's first shown, or once another project has opened since.
 */
export function seenNow<T>(was: Seen<T> | null, now: Seen<T>, shown: boolean): Seen<T> | null {
  if (shown) return now;
  return was && was.session === now.session ? was : null;
}
