// Copyright (c) 2026 Torviello.
// Numbers as the page writes them. An unknown value is said, never shown as 0.

const number = (value: number, digits = 0) => value.toLocaleString("en-US", { maximumFractionDigits: digits });

export function bytes(value: number | null): string {
  if (value === null) return "not known";
  if (value >= 1e9) return `${number(value / 1e9, value < 1e10 ? 1 : 0)} GB`;
  if (value >= 1e6) return `${number(value / 1e6, value < 1e7 ? 1 : 0)} MB`;
  return `${number(Math.max(1, value / 1e3))} KB`;
}

/** A confidence, as a whole percent. */
export const percent = (share: number): string => (share < 0.01 ? "under 1%" : `${Math.round(share * 100)}%`);

export const ms = (value: number): string => (value < 1 ? "under 1 ms" : `${number(value)} ms`);

/** A licence address is data; only http and https become links. */
export function webAddress(url: string): string | null {
  return /^https?:\/\//i.test(url) ? url : null;
}
