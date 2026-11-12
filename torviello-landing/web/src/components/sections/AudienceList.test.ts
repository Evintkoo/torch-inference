// Copyright (c) 2026 Torviello.
// Landing redesign, fourth round (ticket 0052, LP-05 superseded, AC-LP-14).
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import AudienceList from "./AudienceList.svelte";

const rows = [
  { name: "For builders", statement: "From idea to impact.", body: "Notebooks to production.", action: { label: "Start building", href: "https://github.com/Evintkoo/torch-inference/blob/main/torviello-docs/docs/INSTALL.md", icon: "arrow-right" } },
  { name: "For AI teams", statement: "Build, deploy, scale together.", body: "One engine.", action: { label: "Read the docs", href: "https://github.com/Evintkoo/torch-inference/tree/main/torviello-docs", icon: "book-open", external: true } },
  { name: "For real-world AI", statement: "Models in motion.", body: "Ready for production.", action: { label: "See it on GitHub", href: "https://github.com/Evintkoo/torch-inference", icon: "github", external: true } },
];

test("the section is the use-cases anchor with exactly three rows and no images", () => {
  const html = render(AudienceList, { props: { rows } }).html;
  expect(html).toContain('id="use-cases"');
  expect(html).toContain(">Start where you are.</h2>");
  expect(html.match(/class="tv-audience"/g)).toHaveLength(3);
  expect(html).not.toContain("<img");
  expect(html).not.toContain("<h3");
});

test("each row keeps its statement, body, and action destination", () => {
  const html = render(AudienceList, { props: { rows } }).html;
  for (const row of rows) {
    expect(html).toContain(`>${row.statement}</p>`);
    expect(html).toContain(`href="${row.action.href}"`);
    expect(html).toContain(`>${row.action.label}</a>`);
  }
});

test("external actions open safely and every action pairs an icon", () => {
  const html = render(AudienceList, { props: { rows } }).html;
  const actions = html.match(/<a class="tv-button[^>]*>.*?<\/a>/gs) ?? [];
  expect(actions).toHaveLength(3);
  for (const a of actions) expect(a).toContain('class="tv-icon"');
  expect(actions.filter((a) => a.includes('rel="noopener noreferrer"'))).toHaveLength(2);
});
