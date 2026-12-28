// Copyright (c) 2026 Torviello.
// LP-17: the report page composes the header, the view switch and both views.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "../content/benchmark-report";
import BenchmarkPage from "./BenchmarkPage.svelte";

const report = parseReport(structuredClone(fixture));
const sha256 = "cd".repeat(32);
const plain = render(BenchmarkPage, { props: { report, sha256 } }).html;
const technical = render(BenchmarkPage, { props: { report, sha256, initialView: "technical" } }).html;

test("one h1, one main landmark and a skip link", () => {
  expect(plain.match(/<h1/g)).toHaveLength(1);
  expect(plain.match(/<main/g)).toHaveLength(1);
  expect(plain).toContain('href="#main"');
});

test("both views are in the document; only the active one is visible", () => {
  expect(plain).toMatch(/id="view-panel-plain"[^>]*role="tabpanel"[^>]*aria-labelledby="view-tab-plain"(?![^>]*hidden)/);
  expect(plain).toMatch(/id="view-panel-technical"[^>]*hidden/);
  expect(technical).toMatch(/id="view-panel-plain"[^>]*hidden/);
  expect(technical).not.toMatch(/id="view-panel-technical"[^>]*hidden/);
});

test("the plain panel is the story deck; the technical panel holds method, results and stats", () => {
  expect(plain).toContain("How fast can AI answer?");
  expect(plain).toContain('aria-label="Benchmark story"');
  expect(plain).not.toContain("The short version");
  expect(plain).toContain(">Method<");
  expect(plain).toContain(">Same models, same Mac. How many answers?<");
  expect(plain).toContain(">Statistical verdicts<");
});

test("the nav links back to the landing page and the footer is present", () => {
  expect(plain).toContain('href="../"');
  expect(plain).toContain("tv-footer");
});

test("same-site links climb one level: this page is served from /benchmark/", () => {
  const hrefs = [...plain.matchAll(/href="([^"]+)"/g)].map((match) => match[1]!);
  // "./docs/x" would resolve to /benchmark/docs/x, which does not exist.
  expect(hrefs.filter((href) => href.startsWith("./"))).toEqual([]);
  // The landing page's in-page "#download" anchor does not exist here.
  expect(hrefs).not.toContain("#download");
  expect(hrefs).toContain("../docs/");
  expect(hrefs).toContain("../docs/INSTALL.html");
  expect(hrefs).toContain("../#download");
});

test("the top of the page is a snap point beside the slides, so the page opens on its heading", async () => {
  const source = await Bun.file(new URL("./BenchmarkPage.svelte", import.meta.url)).text();
  expect(source).toMatch(/\.tv-benchpage__top:has\(\+ #view-panel-plain:not\(\[hidden\]\)\) \{\s*scroll-snap-align: start;/);
});
