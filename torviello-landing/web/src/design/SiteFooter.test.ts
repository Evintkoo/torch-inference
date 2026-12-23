// Copyright (c) 2026 Torviello.
// Landing redesign (LP-08, ticket 0041 second amendment): the footer — brand
// block, Product / Resources / Community columns, oversized decorative
// wordmark, and the legal bar. Every link resolves to a designated host.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import { footer } from "../content/landing";
import SiteFooter from "@torviello/design/src/ui/organisms/SiteFooter.svelte";

test("the footer renders the brand, the legal line and one row of links", () => {
  const html = render(SiteFooter, { props: { id: "community", content: footer } }).html;
  expect(html).toContain('id="community"');
  expect(html).toContain('href="#top" aria-label="Torviello home"');
  expect(html).toContain('aria-label="Footer"');
  expect(html.match(/<a class="tv-footer__link/g)).toHaveLength(8);
});

test("same-site links stay in the tab and external ones open safely", () => {
  const html = render(SiteFooter, { props: { content: footer } }).html;
  expect(html).not.toContain("/discussions");
  for (const link of html.match(/<a class="tv-footer__link[^>]*>[\s\S]*?<\/a>/g) ?? []) {
    if (/href="\.\//.test(link)) {
      expect(link).not.toContain("target=");
      continue;
    }
    expect(link).toContain('rel="noopener noreferrer"');
    expect(link).toMatch(/https:\/\/github\.com\/Evintkoo\/torch-inference/);
  }
});

test("API resolves to the published OpenAPI contract (LP-11)", () => {
  const html = render(SiteFooter, { props: { content: footer } }).html;
  const link = html.match(/<a class="tv-footer__link[^>]*>API<\/a>/)?.[0] ?? "";
  expect(link).toContain(
    'href="https://github.com/Evintkoo/torch-inference/blob/main/torviello-engine/contracts/openapi.yaml"',
  );
});

test("the footer carries no decorative wordmark; the legal bar closes it (LP-20)", () => {
  const html = render(SiteFooter, { props: { content: footer } }).html;
  expect(html).not.toContain("tv-footer__mega");
  expect(html).toContain("© 2026 Torviello");
  expect(html).toContain("Source-available");
});

test("the footer credits no image: the landing page shows none (LP3-07)", () => {
  const html = render(SiteFooter, { props: { content: footer } }).html;
  expect(html).not.toContain("Image credit:");
  expect(html).not.toContain("tv-footer__credits");
});
