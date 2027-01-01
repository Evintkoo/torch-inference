// Copyright (c) 2026 Torviello.
// Numbers as the page writes them. An unknown value is said, never shown as 0.

const number = (value: number, digits = 0) => value.toLocaleString("en-US", { maximumFractionDigits: digits });

function amount(value: number | null, step: number): string {
  if (value === null) return "not known";
  const [mega, giga] = [step ** 2, step ** 3];
  if (value >= giga) return `${number(value / giga, value < 10 * giga ? 1 : 0)} GB`;
  if (value >= mega) return `${number(value / mega, value < 10 * mega ? 1 : 0)} MB`;
  return `${number(Math.max(1, value / step))} KB`;
}

/** A file's size or room on a disk: decimal, as the system writes them. */
export const bytes = (value: number | null): string => amount(value, 1000);

/** Memory: 1,024-based under the same names, as a computer is sold. */
export const memory = (value: number | null): string => amount(value, 1024);

/** The bytes in the megabyte that memory is counted in. */
export const MEMORY_MB = 1024 ** 2;

const DEVICES: Record<string, string> = {
  cpu: "Processor", coreml: "Neural Engine", metal: "Graphics processor", vulkan: "Graphics processor",
};

/** Where the engine runs, in plain words; a name not known here as it is. */
export const device = (name: string | null): string => (name === null ? "not known" : Object.hasOwn(DEVICES, name) ? DEVICES[name]! : name);

/** What the loaded models run on, or with none said, what a new one would. */
export function devices(loaded: readonly (string | null | undefined)[], chosen: string | null): string {
  const names = [...new Set(loaded.filter((name): name is string => !!name))];
  if (!names.length) return device(chosen);
  // the processor last, as the plain remainder
  names.sort((a, b) => Number(a === "cpu") - Number(b === "cpu"));
  return [...new Set(names.map((name, i) => (i && name === "cpu" ? "processor" : device(name))))].join(" and ");
}

/** A confidence, as a whole percent. */
export const percent = (share: number): string => (share < 0.01 ? "under 1%" : `${Math.round(share * 100)}%`);

export const ms = (value: number): string => (value < 1 ? "under 1 ms" : `${number(value)} ms`);

/** A licence address is data; only http and https become links. */
export function webAddress(url: string): string | null {
  return /^https?:\/\//i.test(url) ? url : null;
}
