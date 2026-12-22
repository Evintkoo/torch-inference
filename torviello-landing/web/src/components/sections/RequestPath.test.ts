// Copyright (c) 2026 Torviello.
// Ticket 0052 (AC-LP-10): the request path, the page's one idea.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import { pathStages } from "../../content/landing";
import RequestPath from "./RequestPath.svelte";

test("the path is a figure captioned as the contract's path with an ordered stage list", () => {
  const html = render(RequestPath, { props: { stages: pathStages } }).html;
  expect(html).toContain('<figure class="tv-path">');
  expect(html).toContain("as the engine contract specifies it");
  expect(html).toContain('<ol class="tv-path__stages"');
  expect(html.match(/class="tv-path__stage"/g)).toHaveLength(4);
});

test("nodes and the travelling signal are decorative", () => {
  const html = render(RequestPath, { props: { stages: pathStages } }).html;
  expect(html.match(/class="tv-path__node" aria-hidden="true"/g)).toHaveLength(4);
  expect(html).toContain('class="tv-path__signal" aria-hidden="true"');
});

test("an attached path marks itself and captions after the stages (LP-18)", () => {
  const plain = render(RequestPath, { props: { stages: pathStages } }).html;
  const html = render(RequestPath, { props: { stages: pathStages, attached: true } }).html;
  expect(plain).not.toContain("tv-path--attached");
  expect(html).toContain('<figure class="tv-path tv-path--attached">');
  expect(html.indexOf("</ol>")).toBeLessThan(html.indexOf("<figcaption"));
});

test("each stage is a button and exactly one is selected (LP3-03)", () => {
  const html = render(RequestPath, { props: { stages: pathStages, selected: 2 } }).html;
  expect(html.match(/<button type="button" class="tv-path__select"/g)).toHaveLength(4);
  expect(html.match(/aria-pressed="true"/g)).toHaveLength(1);
  expect(html.match(/aria-pressed="false"/g)).toHaveLength(3);
  expect(html.slice(html.indexOf('aria-pressed="true"'))).toStartWith('aria-pressed="true"><span class="tv-path__name">Model<');
});
