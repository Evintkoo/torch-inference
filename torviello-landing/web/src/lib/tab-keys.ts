// Copyright (c) 2026 Torviello.
// Roving-tabindex key handling for a WAI-ARIA tablist (automatic activation).

/** The id a key press moves to, or null when the key is not a tab key. */
export function nextView(ids: readonly string[], current: string, key: string): string | null {
  const i = ids.indexOf(current);
  if (key === "ArrowRight") return ids[(i + 1) % ids.length] ?? null;
  if (key === "ArrowLeft") return ids[(i - 1 + ids.length) % ids.length] ?? null;
  if (key === "Home") return ids[0] ?? null;
  if (key === "End") return ids[ids.length - 1] ?? null;
  return null;
}
