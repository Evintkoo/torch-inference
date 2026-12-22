// Copyright (c) 2026 Torviello.
// LP3-13: licensing says what the two license files say and links only to them.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { render } from "svelte/server";

import { licensing } from "../../content/landing";
import LicenseBand from "./LicenseBand.svelte";

const html = render(LicenseBand, { props: { content: licensing } }).html;
const root = join(import.meta.dir, "..", "..", "..", "..", "..");

test("the section is the #license region with the free and the licensed side", () => {
  expect(html).toContain('id="license"');
  expect(html).toContain(">Shipping it commercially?</h2>");
  expect(html.match(/class="tv-license__side"/g)).toHaveLength(2);
});

test("every commercial term named on the page is in COMMERCIAL_LICENSE.md", () => {
  const source = readFileSync(join(root, "COMMERCIAL_LICENSE.md"), "utf8").replace(/\s+/g, " ").toLowerCase();
  for (const term of ["hosted inference", "resale", "managed distribution", "commercial product", "support", "warranty", "indemnity", "redistribution", "service-level"]) {
    expect(source).toContain(term);
    expect(html.toLowerCase()).toContain(term);
  }
});

test("the only destinations are the two license files and the security process; no address, price or quote", () => {
  const hrefs = [...html.matchAll(/href="([^"]+)"/g)].map((match) => match[1]!);
  const repo = "https://github.com/Evintkoo/torch-inference/blob/main/";
  expect(hrefs.sort()).toEqual([`${repo}COMMERCIAL_LICENSE.md`, `${repo}LICENSE`, `${repo}SECURITY.md`]);
  expect(html).not.toMatch(/mailto:|@|\$\d/);
  expect(html).not.toContain("<blockquote");
});
