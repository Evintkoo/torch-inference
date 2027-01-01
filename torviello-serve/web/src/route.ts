// Copyright (c) 2026 Torviello.
// One address per screen, in the hash, so back, reload and links work.

export const TABS = [
  { id: "playground", label: "Playground", words: "try photo run" },
  { id: "models", label: "Models", words: "download catalog library memory" },
  { id: "activity", label: "Activity", words: "metrics statistics stats charts latency performance monitor requests errors queue" },
  { id: "logs", label: "Logs", words: "console log messages output errors journal events" },
  { id: "api", label: "API", words: "curl python javascript code call developer endpoint address http rest" },
  { id: "settings", label: "Settings", words: "preferences options configuration config port folder neural engine threads sessions limits" },
] as const;

export type Tab = (typeof TABS)[number]["id"];

/** A model is chosen on the Playground, shown on Models and counted on Activity. */
export const address = (tab: Tab, model = ""): string => `#/${tab}${model ? `/${encodeURIComponent(model)}` : ""}`;

export function parse(hash: string): { tab: Tab; model: string } {
  const [, name, model = ""] = /^#\/([a-z]+)(?:\/(.*))?$/.exec(hash) ?? [];
  const tab = TABS.find((t) => t.id === name)?.id;
  try {
    if (tab) return { tab, model: decodeURIComponent(model) };
  } catch {
    // a hand-typed address with a broken escape
  }
  return { tab: "playground", model: "" };
}
