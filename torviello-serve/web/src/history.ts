// Copyright (c) 2026 Torviello.
// The photos and answers of this page's requests, in memory only: the newest
// ones are kept, and a picture's address is released when nothing shows it.

export const KEPT = 50;

export function createHistory<P extends { url: string }, E extends { photo: P }>(release = (url: string) => URL.revokeObjectURL(url)) {
  const entries = new Map<string, E>();
  const released = new WeakSet<P>();
  let current: P | null = null;

  function drop(photo: P | null): void {
    if (!photo || photo === current || [...entries.values()].some((e) => e.photo === photo)) return;
    released.add(photo);
    release(photo.url);
  }

  return {
    /** The photo on view. */
    show(photo: P | null): void {
      const old = current;
      current = photo;
      if (old !== photo) drop(old);
    },
    add(id: string, entry: E): void {
      // an answer can arrive after its photo is gone
      if (released.has(entry.photo)) return;
      entries.delete(id);
      entries.set(id, entry);
      while (entries.size > KEPT) {
        const [first, oldest] = entries.entries().next().value!;
        entries.delete(first);
        drop(oldest.photo);
      }
    },
    get: (id: string): E | undefined => entries.get(id),
  };
}
