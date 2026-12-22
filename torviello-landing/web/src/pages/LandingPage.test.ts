// Copyright (c) 2026 Torviello.
// Landing redesign specification (LP-01…LP-13, ticket 0041, amended by ticket 0052).
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import LandingPage from "./LandingPage.svelte";

const html = render(LandingPage, { props: {} }).html;

test("the nav renders once at the template level in a sticky wrapper (LP-01)", () => {
  expect(html).toContain('class="tv-topnav"');
  expect(html.match(/aria-label="Main"/g)).toHaveLength(1);
  // The hero renders no nested nav (AC-LP-1).
  const hero = html.slice(html.indexOf('class="tv-hero"'), html.indexOf('class="tv-session"'));
  expect(hero).not.toContain('aria-label="Main"');
});

test("the hero promises one line with a full-stop accent and no brand-name line (LP-02)", () => {
  const h1 = html.slice(html.indexOf("<h1"), html.indexOf("</h1>"));
  expect(h1).toContain("Built to");
  expect(h1).toContain('class="tv-hero__stop"');
  expect(h1).not.toContain("Torviello");
  expect(html.match(/<h1/g)).toHaveLength(1);
});

test("the hero carries the trust list and the request path, no artwork or icon rail (LP-02)", () => {
  const hero = html.slice(html.indexOf('class="tv-hero"'), html.indexOf('class="tv-session"'));
  expect(hero).toContain(">Source-available</li>");
  expect(hero).toContain(">Runs on your hardware</li>");
  expect(hero.match(/class="tv-path__stage"/g)).toHaveLength(4);
  expect(html).not.toContain("tv-artwork");
  expect(html).not.toContain("tv-hero__rail");
});

test("the verified session sits directly under the hero (LP-10)", () => {
  const session = html.slice(html.indexOf('class="tv-session"'), html.indexOf('id="product"'));
  expect(session).toContain(">A real session.</h2>");
  expect(session).toContain("Documented engine session");
  // The binary takes no flags: --help would start the server, so it is not shown.
  expect(session).not.toContain("--help");
  expect(session).toContain(">TORCH_PORT=8000 torviello-engine</span>");
  expect(session).toContain('"event":"startup"');
  expect(session).not.toContain("Illustrative example");
});

test("the ledger heads the product section with implemented and specified rows (LP-03)", () => {
  const ledger = html.slice(html.indexOf('id="product"'), html.indexOf('class="tv-proof"'));
  expect(ledger).toContain(">What it serves.</h2>");
  expect(ledger).toContain('data-status="implemented"');
  expect(ledger).toContain('data-status="specified"');
  expect(ledger).toContain(">POST /classify</code>");
  expect(ledger).toContain(">Read the contract</a>");
});

test("the guarantees state four contract facts (LP-13)", () => {
  const g = html.slice(html.indexOf('class="tv-guarantees"'), html.indexOf('class="tv-license"'));
  expect(g).toContain(">Local by default.</h2>");
  expect(g.match(/class="tv-guarantees__item"/g)).toHaveLength(4);
});

test("the proof band shows pending slots and claims no numbers (LP-04)", () => {
  const proof = html.slice(html.indexOf('class="tv-proof"'), html.indexOf('class="tv-terminal-band"'));
  expect(proof).toContain(">Numbers, not claims.</h2>");
  expect(proof.match(/tv-proof__slot"/g)).toHaveLength(3);
  expect(proof.match(/tv-proof__value" data-pending/g)).toHaveLength(3);
  const values = proof.match(/tv-proof__value" data-pending="true">([^<]*)</g) ?? [];
  expect(values).toHaveLength(3);
  for (const value of values) expect(value).toContain(">—<");
  expect(proof.match(/First benchmark pending/g)).toHaveLength(3);
  expect(proof).toContain("No performance number is claimed until the first benchmark run publishes");
});


test("the download band pairs the platform downloads with the real install session", () => {
  const band = html.slice(html.indexOf('class="tv-terminal-band"'), html.indexOf('class="tv-guarantees"'));
  expect(band).toContain(">Download. Unpack. Serve.</h2>");
  const copyAt = band.indexOf(">Download. Unpack. Serve.</h2>");
  const terminalAt = band.indexOf("macOS, Apple silicon</p>");
  expect(copyAt).toBeLessThan(terminalAt);
  expect(band).toContain("Linux x86_64</a>");
  expect(band).toContain("Windows .msi</a>");
  expect(band).toContain("releases/latest/download/torviello-engine-macos-arm64.tar.gz");
  expect(band).not.toContain("pip install");
  expect(band).not.toContain("Illustrative example");
  expect(band).toContain(">Read the docs</a>");
  expect(band).toContain('aria-label="Copy install command"');
});

test("the footer closes with its columns and legal bar, no decorative wordmark (LP-08, LP-20)", () => {
  const footer = html.slice(html.indexOf('class="tv-footer"'));
  expect(footer).not.toContain("tv-footer__mega");
  expect(footer).toContain(">Product</p>");
  expect(footer).toContain(">Resources</p>");
  expect(footer).toContain(">Community</p>");
  expect(footer).toContain("© 2026 Torviello");
  expect(footer).toContain("Source-available");
});

test("commercial licensing closes the page above the footer (LP3-01, LP3-13)", () => {
  const license = html.slice(html.indexOf('class="tv-license"'), html.indexOf('class="tv-template__footer"'));
  expect(license).toContain(">Shipping it commercially?</h2>");
  expect(license).toContain("COMMERCIAL_LICENSE.md");
});

test("the footer renders brand, product, and community columns (LP-08)", () => {
  const footer = html.slice(html.indexOf('class="tv-footer"'));
  expect(footer).toContain("The execution layer for AI.");
  expect(footer).toContain(">Product</p>");
  expect(footer).toContain(">Community</p>");
  expect(footer).toContain(">Install</a>");
  expect(footer).toContain(">Docs</a>");
  expect(footer).toContain(">GitHub</a>");
  expect(footer).toContain(">Issues</a>"); // LP-11: Discussions is disabled
  expect(footer).toContain("© 2026 Torviello");
});

test("the page reads as the seven-part story (LP3-01)", () => {
  const order = [
    'class="tv-topnav"', 'class="tv-hero"', 'class="tv-session"', 'id="product"', 'id="performance"',
    'id="download"', 'id="operations"', 'id="license"', 'class="tv-template__footer"',
  ].map((marker) => html.indexOf(marker));
  expect(order.every((position) => position > -1)).toBe(true);
  for (let i = 1; i < order.length; i += 1) expect(order[i - 1]).toBeLessThan(order[i]!);
});

test("the page keeps one h1, navigable h2 headings, and no h3 (LP-09)", () => {
  expect(html.match(/<h1/g)).toHaveLength(1);
  for (const heading of [
    ">A real session.</h2>",
    ">What it serves.</h2>",
    ">Local by default.</h2>",
    ">Numbers, not claims.</h2>",
    ">Download. Unpack. Serve.</h2>",
    ">Shipping it commercially?</h2>",
  ]) {
    expect(html).toContain(heading);
  }
  expect(html).not.toContain("</h3>");
});

test("nav anchors resolve to their sections (LP-01)", () => {
  expect(html).toContain('href="#how"');
  expect(html).toContain('id="how"');
  expect(html).toContain('href="#product"');
  expect(html).toContain('href="#license"');
  expect(html).toContain('id="product"');
  expect(html).toContain('id="license"');
  expect(html).toContain('id="community"');
});

test("the hero actions keep their destinations (LP-02)", () => {
  expect(html.match(/tv-button--primary"/g)).toHaveLength(3);
  expect(html).toContain('class="tv-button tv-button--primary" href="#download"');
});


test("every rendered action pairs an icon with its label per house rule 10", () => {
  const actions = html.match(/<a class="tv-button[^>]*>.*?<\/a>/gs) ?? [];
  expect(actions.length).toBeGreaterThanOrEqual(7);
  for (const action of actions) {
    expect(action).toContain('class="tv-icon"');
    expect(action).toContain('aria-hidden="true"');
  }
});

test("the page offers a skip link to the main landmark (LP-09)", () => {
  expect(html).toContain('class="tv-skip-link" href="#main"');
  expect(html).toContain('<main class="tv-template__main" id="main">');
});

test("the design-standard brand sheet stays off the site (BC-04, carried)", () => {
  expect(html).not.toContain('aria-label="Brand identity"');
  expect(html).not.toContain(">LOGO VARIATIONS</p>");
  expect(html).not.toContain(">COLOR PALETTE</p>");
});

// LP-11 (third amendment, ticket 0049): every outbound link resolves inside
// the public repository; the nonexistent github.com/torviello org (HTTP 404
// on 2026-11-10) and the disabled Discussions page are never linked.
test("every outbound link targets the public repository (LP-11)", () => {
  const hrefs = [...html.matchAll(/href="(https?:[^"]+)"/g)].map((m) => m[1]);
  expect(hrefs.length).toBeGreaterThan(0);
  for (const href of hrefs) {
    expect(href).toMatch(/^https:\/\/github\.com\/Evintkoo\/torch-inference(\/|$)/);
    expect(href).not.toContain("/discussions");
  }
  expect(html).not.toContain('href="https://github.com/torviello"');
});



test("the landing page ships no photograph: the hero is the drawn engine (LP3-07)", () => {
  expect(html).not.toContain("<img ");
  const hero = html.slice(html.indexOf('class="tv-hero"'), html.indexOf('class="tv-session"'));
  expect(hero.indexOf('class="tv-hero__visual"')).toBeGreaterThan(-1);
  expect(hero.indexOf('class="tv-hero__visual"')).toBeLessThan(hero.indexOf('class="tv-path'));
});


// LP-17: with benchmark data the page links to the report and shows the derived headline.
import fixture from "../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "../content/benchmark-report";

test("with benchmark data the proof band links to the report page (LP-17)", () => {
  const withData = render(LandingPage, { props: { benchmark: parseReport(structuredClone(fixture)) } }).html;
  const proof = withData.slice(withData.indexOf('class="tv-proof"'), withData.indexOf('id="use-cases"'));
  expect(proof).toContain('href="./benchmark/"');
  expect(proof).toContain("Faster in 2 of 6 comparisons, level in 2, slower in 2.");
  expect(proof).not.toContain("data-pending");
  expect(proof).toContain("TorchScript build with libtorch, not the download");
});


// Claims must be true of what a visitor downloads: since 1.1.0 the release file links ONNX Runtime
// and runs ONNX models; TorchScript models need the optional build with libtorch.
test("the hero and the download band say what the download does and which backend runs which task", () => {
  const hero = html.slice(html.indexOf('class="tv-hero"'), html.indexOf('class="tv-session"'));
  expect(hero).toContain("One self-contained file serves the API and runs ONNX models for images, objects and speech");
  expect(hero).toContain("the TorchScript build with libtorch is optional");
  expect(hero).not.toContain("arriving");
  expect(hero).not.toContain("today;");
  const band = html.slice(html.indexOf('class="tv-terminal-band"'), html.indexOf('class="tv-guarantees"'));
  expect(band).toContain("runs the ONNX models you register");
  expect(band).toContain("TorchScript build with libtorch is optional");
});
