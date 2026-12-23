// Copyright (c) 2026 Torviello.
// LP-17: the view switch is a real ARIA tablist with a roving tabindex.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import ViewTabs from "@torviello/design/src/ui/molecules/ViewTabs.svelte";

const views = [
  { id: "plain", label: "Plain language" },
  { id: "technical", label: "Technical" },
] as const;

test("renders a labelled tablist with one selected tab wired to its panel", () => {
  const html = render(ViewTabs, { props: { views, active: "plain", label: "Report view", onselect: () => {} } }).html;
  expect(html).toContain('role="tablist"');
  expect(html).toContain('aria-label="Report view"');
  expect(html.match(/role="tab"/g)).toHaveLength(2);
  expect(html).toContain('id="view-tab-plain"');
  expect(html).toContain('aria-controls="view-panel-plain"');
  expect(html).toMatch(/id="view-tab-plain"[^>]*aria-selected="true"/);
  expect(html).toMatch(/id="view-tab-technical"[^>]*aria-selected="false"/);
});

test("only the selected tab is in the tab order", () => {
  const html = render(ViewTabs, { props: { views, active: "technical", label: "x", onselect: () => {} } }).html;
  expect(html).toMatch(/id="view-tab-technical"[^>]*tabindex="0"/);
  expect(html).toMatch(/id="view-tab-plain"[^>]*tabindex="-1"/);
});
