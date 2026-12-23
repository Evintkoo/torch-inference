// Copyright (c) 2026 Torviello.
// Content contract: every destination is real and every download is the
// latest release's version-free asset.
import { expect, test } from "bun:test";

import { siteNav } from "./home";
import { cta, downloads, footer } from "./landing";
import { links } from "./site";
import { fromRoot } from "../lib/site-links";

test("every destination is a link from the site module or an in-page anchor", () => {
  // The site root writes its own links without the leading "./".
  const known = new Set<string>([...Object.values(links), ...Object.values(links).map((href) => fromRoot(href, 0))]);
  const hrefs = [cta.primary.href, cta.secondary.href, ...footer.links.map((l) => l.href), ...siteNav(0).map((l) => l.href)];
  for (const href of hrefs) expect(href.startsWith("#") || href === "./" || known.has(href)).toBe(true);
});

test("every download is the version-free asset of the latest release, one per platform", () => {
  const prefix = "https://github.com/Evintkoo/torch-inference/releases/latest/download/";
  expect(downloads.map((d) => d.href)).toEqual([
    `${prefix}torviello-engine-macos-arm64.tar.gz`,
    `${prefix}torviello-engine-linux-x86_64.tar.gz`,
    `${prefix}torviello-engine-windows-x86_64.msi`,
  ]);
  expect(links.checksums).toBe(`${prefix}checksums.txt`);
});
