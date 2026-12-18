// Copyright (c) 2026 Torviello.
// LP-06: the illustrative install example beside its explanatory copy.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import { installBand } from "../../content/landing";
import InstallBand from "./InstallBand.svelte";

const html = render(InstallBand, { props: { content: installBand } }).html;

test("the band is a labelled region with its heading and docs action", () => {
  expect(html).toContain('<section class="tv-terminal-band" aria-labelledby="tv-install-title">');
  expect(html).toContain('id="tv-install-title">Up and running in minutes.</h2>');
  expect(html).toContain(">Read the docs</a>");
  // The rendered docs are part of this site: same tab.
  expect(html).toContain('href="./docs/"');
  expect(html).not.toContain('target="_blank"');
});

test("the example stays visibly illustrative and is never labelled as the real session", () => {
  expect(html).toContain("Illustrative example");
  expect(html).not.toContain("Documented engine session");
  expect(html).toContain(">pip install torviello</span>");
  expect(html).toContain("tv-showcase-card--bare");
});
