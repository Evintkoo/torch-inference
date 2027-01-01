// Copyright (c) 2026 Torviello.
// Roughly how long a download still takes, from how fast it has gone since it
// was first seen.

const first = new Map<string, { at: number; bytes: number }>();

export function timeLeft(id: string, done: number, total: number | null, now = Date.now()): string {
  const start = first.get(id);
  if (!start || done < start.bytes) first.set(id, { at: now, bytes: done });
  if (!start || total === null || done <= start.bytes || now <= start.at) return "time left not known yet";
  const seconds = ((total - done) / (done - start.bytes)) * ((now - start.at) / 1000);
  return seconds < 90 ? `about ${Math.max(1, Math.round(seconds))} s left` : `about ${Math.round(seconds / 60)} min left`;
}
