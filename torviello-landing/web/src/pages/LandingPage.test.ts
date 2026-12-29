// Copyright (c) 2026 Torviello.
// The website design (ticket 0084, specifications/landing-torviello-design.md).
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../tests/fixtures/benchmark-results.fixture.json";
import real from "../content/benchmark-results.json";
import { parseReport } from "../content/benchmark-report";
import LandingPage from "./LandingPage.svelte";

const rps = (value: number): string => Math.round(value).toLocaleString("en-US");
const demo = real.verdicts.find((v) => v.workload.endsWith("classify-demo") && v.concurrency === 2)!;

const html = render(LandingPage, { props: {} }).html;
const between = (from: string, to: string, source = html): string => source.slice(source.indexOf(from), source.indexOf(to));

test("the page reads in the design's order and keeps #download (TD-01)", () => {
  const order = [
    'class="tv-topnav"', 'class="tv-hero', 'id="product"', 'id="performance"', 'id="download"', 'id="install"',
    'id="operations"', 'id="releases"', 'id="commercial"', 'id="community"',
  ].map((marker) => html.indexOf(marker));
  expect(order.every((position) => position > -1)).toBe(true);
  for (let i = 1; i < order.length; i += 1) expect(order[i - 1]).toBeLessThan(order[i]!);
});

test("the hero has the one h1 and four facts (TD-02)", () => {
  expect(html.match(/<h1/g)).toHaveLength(1);
  const h1 = between("<h1", "</h1>");
  for (const line of ["Run inference", "on your own", "hardware"]) expect(h1).toContain(line);
  expect(between('class="tv-facts', 'id="product"').match(/<dt/g)).toHaveLength(4);
  expect(html).not.toContain("<img ");
});

test("the bar names the site's pages and one install action (TD-06)", () => {
  const nav = between('class="tv-navbar', "</header>");
  for (const label of ["Engine", "Benchmark", "Documentation", "API reference", "Commercial"]) expect(nav).toContain(label);
  expect(nav).toContain('href="./docs/INSTALL.html"');
});

test("the three tab sets follow the tablist pattern (TD-04)", () => {
  expect(html.match(/role="tablist"/g)).toHaveLength(3);
  expect(html.match(/role="tab"/g)).toHaveLength(8);
  expect(html.match(/role="tabpanel"/g)).toHaveLength(8);
});

test("the ONNX tab keeps a direct download per platform and the checksums (TD-04)", () => {
  const install = between('id="install"', 'id="operations"');
  for (const asset of ["macos-arm64.tar.gz", "linux-x86_64.tar.gz", "windows-x86_64.msi"]) {
    expect(install).toContain(`releases/latest/download/torviello-engine-${asset}`);
  }
  expect(install).toContain(">Checksums</a>");
  expect(install).toContain("/health/ready");
});

test("without benchmark data no performance figure is shown (TD-03)", () => {
  const proof = between('id="performance"', 'id="download"');
  expect(proof).toContain("No performance figure is shown without a benchmark report.");
  expect(proof).not.toContain("tv-proof__row");
});

test("the figures and verdicts come from the report (TD-03)", () => {
  const page = render(LandingPage, { props: { benchmark: parseReport(structuredClone(real) as never) } }).html;
  const proof = between('id="performance"', 'id="download"', page);
  expect(proof).toContain(`Torviello ${rps(demo.engine_rps)}`);
  expect(proof).toContain(rps(demo.rival_rps));
  expect(proof).toContain(`${demo.ratio.toFixed(1)}×`);
  expect(proof).toContain("No clear difference");
  expect(proof).toContain("LOCAL-ONLY");
  expect(proof).toContain("TorchScript + libtorch");
  const engine = real.contenders.find((c) => c.role === "engine")!;
  expect(proof).toContain(`source build of version ${engine.version}.`);
  expect(proof).toContain('href="./benchmark/"');
});

test("the figures follow other data rather than the copy (TD-03)", () => {
  const page = render(LandingPage, { props: { benchmark: parseReport(structuredClone(fixture)) } }).html;
  expect(page).not.toContain(rps(demo.engine_rps));
});

test("outbound links stay in the public repository and the skip link works", () => {
  const hrefs = [...html.matchAll(/href="(https?:[^"]+)"/g)].map((m) => m[1]);
  expect(hrefs.length).toBeGreaterThan(0);
  for (const href of hrefs) expect(href).toMatch(/^https:\/\/github\.com\/Evintkoo\/torch-inference(\/|$)/);
  expect(html).toContain('class="tv-skip-link" href="#main"');
});
