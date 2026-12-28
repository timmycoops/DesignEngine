/** Something a page has worked out beside the app, kept for the session (0136): what it was worked from, what came back, when it was asked. */
export interface Worked<T> {
  key: string;
  got: T | null;
  refused: string;
  since: number | null;
}
export class Kept<T> {
  private held = new Map<string, Worked<T>>();
  private listeners = new Set<() => void>();
  listen = (f: () => void) => {
    this.listeners.add(f);
    return () => void this.listeners.delete(f);
  };
  get = (of: string): Worked<T> | null => this.held.get(of) ?? null;
  /** Asked for once a key: the answer kept, the one before it on show till then. */
  async ask(of: string, key: string, work: () => Promise<T>) {
    const was = this.get(of);
    if (was?.since !== null && was?.since !== undefined) return;
    this.put(of, { key, got: was?.got ?? null, refused: '', since: Date.now() });
    try {
      this.put(of, { key, got: await work(), refused: '', since: null });
    } catch (e) {
      this.put(of, { key, got: null, refused: String(e), since: null });
    }
  }
  private put(of: string, next: Worked<T>) {
    this.held.set(of, next);
    this.listeners.forEach((f) => f());
  }
}
