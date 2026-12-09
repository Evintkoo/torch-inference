// Copyright (c) 2026 Torviello.
// Content contract: the typed data stays honest (LP-04 no numbers, LP-06 label
// source, every external destination routed through the links module).
import { expect, test } from "bun:test";

import { audiences, cta, footer, hero, installBand, ledgerRows, navItems, proofMetrics } from "./landing";
import { links } from "./site";
import type { NavItem } from "./types";

test("every destination is a link from the site module or an in-page anchor", () => {
  const known = new Set<string>(Object.values(links));
  const hrefs = [
    ...navItems.map((item) => item.href),
    hero.primary.href,
    hero.secondary.href,
    installBand.docs.href,
    cta.primary.href,
    cta.secondary.href,
    ...audiences.map((a) => a.action.href),
    ...footer.columns.flatMap((c) => c.links.map((l) => l.href)),
  ];
  for (const href of hrefs) expect(href.startsWith("#") || known.has(href)).toBe(true);
});

test("external destinations are flagged external, in-page and install links are not", () => {
  for (const item of navItems as readonly NavItem[]) {
    expect(item.external ?? false).toBe(item.href.startsWith("https://"));
  }
  expect(hero.primary.href).toBe(links.install);
  expect("external" in hero.primary).toBe(false);
});

test("the ledger separates implemented routes from specified ones", () => {
  expect(ledgerRows.filter((r) => r.status === "implemented")).toHaveLength(8);
  expect(ledgerRows.filter((r) => r.status === "specified").map((r) => r.route)).toEqual([
    "POST /v1/chat/completions",
  ]);
});

test("the proof metrics are labels only, with no figures (LP-04)", () => {
  for (const metric of proofMetrics) expect(Object.keys(metric)).toEqual(["label"]);
});

test("the install example keeps four steps ending in Ready.", () => {
  expect(installBand.example.steps).toHaveLength(4);
  expect(installBand.example.steps.at(-1)).toBe("Ready.");
});
