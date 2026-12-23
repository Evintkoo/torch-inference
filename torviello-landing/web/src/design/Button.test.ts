// Copyright (c) 2026 Torviello.
// Sheet A1/A2 — ported from the 0020 React suite to the Svelte stack.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import Button from "@torviello/design/src/ui/atoms/Button.svelte";

test("button exposes idle loading and disabled semantics", () => {
  const idle = render(Button, { props: { label: "Run" } }).html;
  expect(idle).toContain('data-state="idle"');
  expect(idle).toContain('aria-busy="false"');
  expect(idle).toContain("tv-button--primary");

  const loading = render(Button, { props: { label: "Run", state: "loading" } }).html;
  expect(loading).toContain('data-state="loading"');
  expect(loading).toContain('aria-busy="true"');
  expect(loading).toContain('aria-disabled="true"');
});

test("button renders the ghost variant for secondary actions", () => {
  const ghost = render(Button, {
    props: { label: "View on GitHub", variant: "ghost" },
  }).html;
  expect(ghost).toContain("tv-button--ghost");
  expect(ghost).not.toContain("tv-button--primary");

  const primary = render(Button, { props: { label: "Get Started" } }).html;
  expect(primary).toContain("tv-button--primary");
  expect(primary).not.toContain("tv-button--ghost");
});

test("button renders its label as real text", () => {
  const html = render(Button, { props: { label: "Run" } }).html;
  expect(html).toContain(">Run</button>");
});

test("button pairs an icon with its label per house rule 10", () => {
  const html = render(Button, {
    props: { label: "Get Started", icon: "arrow-right" },
  }).html;
  const before = html.indexOf('class="tv-icon"');
  expect(before).toBeGreaterThan(-1);
  expect(before).toBeLessThan(html.indexOf(">Get Started</button>"));
  expect(html).toContain('aria-hidden="true"');
});

test("button with an href renders a link, not a button, and carries no button state", () => {
  const html = render(Button, { props: { label: "Docs", href: "#docs" } }).html;
  expect(html).toContain('<a class="tv-button tv-button--primary" href="#docs"');
  expect(html).toContain(">Docs</a>");
  expect(html).not.toContain("<button");
  expect(html).not.toContain("data-state");
  expect(html).not.toContain("target=");
});

test("external links get target and rel from the one helper", () => {
  const html = render(Button, {
    props: { label: "GitHub", href: "https://github.com/x", external: true, variant: "ghost" },
  }).html;
  expect(html).toContain('target="_blank"');
  expect(html).toContain('rel="noopener noreferrer"');
});

test("the inverse variant is available for the closing band", () => {
  const html = render(Button, { props: { label: "Go", href: "#x", variant: "inverse" } }).html;
  expect(html).toContain("tv-button--inverse");
});
