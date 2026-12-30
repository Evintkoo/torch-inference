// Copyright (c) 2026 Torviello.
// One address per screen, in the hash, so back, reload and links work.

export const TABS = [
  { id: "playground", label: "Playground" },
  { id: "models", label: "Models" },
] as const;

export type Tab = (typeof TABS)[number]["id"];

export const address = (tab: Tab, model = ""): string => `#/${tab}${model ? `/${encodeURIComponent(model)}` : ""}`;

export function parse(hash: string): { tab: Tab; model: string } {
  const [, tab, model = ""] = /^#\/([a-z]+)(?:\/(.*))?$/.exec(hash) ?? [];
  try {
    if (tab === "models" || tab === "playground") return { tab, model: decodeURIComponent(model) };
  } catch {
    // a hand-typed address with a broken escape
  }
  return { tab: "playground", model: "" };
}
