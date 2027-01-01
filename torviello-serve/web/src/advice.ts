// Copyright (c) 2026 Torviello.
// What to do about an answer that did not come.

/** The statuses that say the photo itself is at fault; every other leaves it fine. */
const PHOTO_AT_FAULT = [400, 413, 415, 422];
/** The statuses that loading the model again can clear, besides the server's own errors. */
const MODEL_GONE = [404, 409];

export function adviceFor(status: number | null): { advice: string; again: boolean } {
  if (status !== null && PHOTO_AT_FAULT.includes(status)) return { advice: "Try another photo.", again: false };
  const reload = status === null || status >= 500 || MODEL_GONE.includes(status);
  return { advice: reload ? "Try again, or load the model again." : "Try again.", again: true };
}
