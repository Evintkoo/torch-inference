// Copyright (c) 2026 Torviello.
// Content contract: the typed data stays honest (LP-04 no numbers, LP-06 label
// source, every external destination routed through the links module).
import { expect, test } from "bun:test";

import { audiences, cta, footer, hero, installBand, ledgerRows, licensing, navItems, proofMetrics } from "./landing";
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
    ...licensing.actions.map((a) => a.href),
    ...audiences.map((a) => a.action.href),
    ...footer.columns.flatMap((c) => c.links.map((l) => l.href)),
  ];
  for (const href of hrefs) expect(href.startsWith("#") || known.has(href)).toBe(true);
});

test("external destinations are flagged external, in-page and install links are not", () => {
  for (const item of navItems as readonly NavItem[]) {
    expect(item.external ?? false).toBe(item.href.startsWith("https://"));
  }
  // Get Started scrolls to the download band; the install page is a docs link.
  expect(hero.primary.href).toBe("#download");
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

test("the install example keeps four log steps ending when the engine has started", () => {
  expect(installBand.platforms[0].steps).toHaveLength(4);
  expect(installBand.platforms[0].steps.at(-1)).toBe("Engine started");
});

test("every download is the version-free asset of the latest release, one per platform", () => {
  const prefix = "https://github.com/Evintkoo/torch-inference/releases/latest/download/";
  expect(installBand.downloads.map((d) => d.href)).toEqual([
    `${prefix}torviello-engine-macos-arm64.tar.gz`,
    `${prefix}torviello-engine-linux-x86_64.tar.gz`,
    `${prefix}torviello-engine-windows-x86_64.msi`,
  ]);
  expect(links.checksums).toBe(`${prefix}checksums.txt`);
  expect(installBand.platforms[0].commands[0]).toBe(`curl -LO ${links.downloadMacos}`);
});

test("the install band no longer shows the invented pip example", () => {
  expect(JSON.stringify(installBand)).not.toContain("pip install");
});

test("the claims name what the download runs and which backend runs which task", () => {
  const copy = [hero.body, installBand.body].join(" ");
  expect(copy).toContain("runs ONNX models");
  expect(copy).toContain("TorchScript build with libtorch is optional");
  expect(hero.body).not.toContain("today");
  expect(installBand.body).not.toContain("The docs cover models, configuration and deployment");
});

test("each audience row names the benchmark tests it draws, never a figure or a picture (LP-20)", () => {
  for (const a of audiences) {
    expect("picture" in a).toBe(false);
    expect(JSON.stringify(a.mark)).not.toMatch(/\d\.\d/);
  }
});
