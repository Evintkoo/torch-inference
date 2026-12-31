// Copyright (c) 2026 Torviello.
// Times of day as a tool writes them: 24 hours, the same everywhere.

const seconds = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
const minutes = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" });

export const clock = (at: number): string => seconds.format(at);
export const shortClock = (at: number): string => minutes.format(at);
